//! Start menu icons extracted off the UI thread and cached by path.
//!
//! WinRust #3860: names must appear immediately. Icon extraction never runs
//! on the paint path. One COM worker extracts icons so first paint stays cheap.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, DeleteObject, GetObjectW, BITMAP, HBITMAP, HGDIOBJ,
};
#[cfg(test)]
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, GetDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    STGM_READ,
};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellItemImageFactory, IShellLinkW, SHCreateItemFromParsingName,
    SHGetFileInfoW, ShellLink, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON,
    SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SLR_NOUPDATE, SLR_NO_UI,
};
#[cfg(test)]
use windows::Win32::UI::WindowsAndMessaging::GetIconInfo;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, PostMessageW, HICON, ICONINFO,
};

pub const WM_START_ICONS: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 7;

struct IconJob {
    path: PathBuf,
    large: bool,
    hwnd: isize,
}

pub struct IconCache {
    icons: HashMap<(PathBuf, bool), isize>,
    pending: HashMap<(PathBuf, bool), ()>,
    jobs: Option<Sender<IconJob>>,
    tx: Sender<(PathBuf, bool, isize)>,
    rx: Receiver<(PathBuf, bool, isize)>,
}

impl Default for IconCache {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            icons: HashMap::new(),
            pending: HashMap::new(),
            jobs: None,
            tx,
            rx,
        }
    }
}

impl IconCache {
    pub fn get_sized(&self, path: &Path, large: bool) -> Option<isize> {
        self.icons
            .get(&(path.to_path_buf(), large))
            .copied()
            .filter(|handle| *handle != 0)
    }

    pub fn snapshot(&self, large: bool) -> HashMap<PathBuf, isize> {
        self.icons
            .keys()
            .filter(|(_, is_large)| *is_large == large)
            .filter_map(|(path, _)| {
                self.get_sized(path, large)
                    .map(|handle| (path.clone(), handle))
            })
            .collect()
    }

    pub fn request(&mut self, path: PathBuf, hwnd: isize) {
        self.request_sized(path, hwnd, true);
    }

    pub fn request_sized(&mut self, path: PathBuf, hwnd: isize, large: bool) {
        let key = (path.clone(), large);
        if self.icons.contains_key(&key) || self.pending.contains_key(&key) {
            return;
        }
        self.pending.insert(key, ());
        let jobs = self.ensure_worker();
        let _ = jobs.send(IconJob { path, large, hwnd });
    }

    pub fn drain(&mut self) -> bool {
        let mut changed = false;
        while let Ok((path, large, handle)) = self.rx.try_recv() {
            let key = (path, large);
            self.pending.remove(&key);
            if let Some(old) = self.icons.insert(key, handle) {
                destroy_icon(old);
            }
            changed = true;
        }
        changed
    }

    fn ensure_worker(&mut self) -> Sender<IconJob> {
        if let Some(jobs) = self.jobs.as_ref() {
            return jobs.clone();
        }
        let (jobs_tx, jobs_rx) = mpsc::channel::<IconJob>();
        let tx = self.tx.clone();
        thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            while let Ok(job) = jobs_rx.recv() {
                let handle = extract_icon(&job.path, job.large).unwrap_or(0);
                let _ = tx.send((job.path, job.large, handle));
                if job.hwnd != 0 {
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(job.hwnd as *mut _)),
                            WM_START_ICONS,
                            Default::default(),
                            Default::default(),
                        );
                    }
                }
            }
        });
        self.jobs = Some(jobs_tx.clone());
        jobs_tx
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        self.jobs.take();
        for handle in self.icons.values().copied() {
            destroy_icon(handle);
        }
    }
}

fn extract_icon(path: &Path, large: bool) -> Option<isize> {
    if is_shortcut_ext(path, "lnk") {
        if let Some(target) = shortcut_target(path) {
            if let Some(icon) =
                extract_shell_image(&target, large).or_else(|| extract_file_icon(&target, large))
            {
                return Some(icon);
            }
        }
        return extract_shortcut_icon_location(path, large);
    }
    if is_shortcut_ext(path, "url") {
        return None;
    }
    extract_shell_image(path, large).or_else(|| extract_file_icon(path, large))
}

fn is_shortcut_ext(path: &Path, ext: &str) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case(ext))
}

fn extract_shortcut_icon_location(path: &Path, large: bool) -> Option<isize> {
    let (icon_path, index) = shortcut_icon_location(path)?;
    if icon_path == path || is_shortcut_ext(&icon_path, "lnk") {
        return None;
    }
    extract_indexed_icon(&icon_path, index, large)
        .or_else(|| extract_shell_image(&icon_path, large))
        .or_else(|| extract_file_icon(&icon_path, large))
}

fn shortcut_icon_location(path: &Path) -> Option<(PathBuf, i32)> {
    unsafe {
        let link = load_shortcut(path)?;
        let mut buf = [0u16; 260];
        let mut index = 0i32;
        link.GetIconLocation(&mut buf, &mut index).ok()?;
        let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        if len == 0 {
            return None;
        }
        let raw = String::from_utf16_lossy(&buf[..len]);
        Some((expand_env_path(&raw), index))
    }
}

fn expand_env_path(raw: &str) -> PathBuf {
    let wide: Vec<u16> = raw.encode_utf16().chain(std::iter::once(0)).collect();
    let mut expanded = [0u16; 260];
    let written = unsafe { ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), Some(&mut expanded)) };
    if written == 0 || written as usize > expanded.len() {
        return PathBuf::from(raw);
    }
    let len = expanded
        .iter()
        .position(|c| *c == 0)
        .unwrap_or(expanded.len());
    PathBuf::from(String::from_utf16_lossy(&expanded[..len]))
}

fn extract_indexed_icon(path: &Path, index: i32, large: bool) -> Option<isize> {
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut icon = HICON::default();
    let extracted = unsafe {
        if large {
            ExtractIconExW(PCWSTR(wide.as_ptr()), index, Some(&mut icon), None, 1)
        } else {
            ExtractIconExW(PCWSTR(wide.as_ptr()), index, None, Some(&mut icon), 1)
        }
    };
    if extracted == 0 || icon.is_invalid() {
        None
    } else {
        Some(icon.0 as isize)
    }
}

fn load_shortcut(path: &Path) -> Option<IShellLinkW> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        let wide: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        persist.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
        let _ = link.Resolve(HWND::default(), (SLR_NO_UI | SLR_NOUPDATE).0 as u32);
        Some(link)
    }
}

fn extract_shell_image(path: &Path, large: bool) -> Option<isize> {
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let edge = if large { 48 } else { 16 };
        let bitmap = factory
            .GetImage(
                SIZE { cx: edge, cy: edge },
                SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
            )
            .ok()?;
        icon_from_bitmap(bitmap)
    }
}

fn icon_from_bitmap(color: HBITMAP) -> Option<isize> {
    if color.is_invalid() {
        return None;
    }
    unsafe {
        let mut bitmap = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(color.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bitmap as *mut _ as *mut _),
        );
        if got == 0 || bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 {
            let _ = DeleteObject(HGDIOBJ(color.0));
            return None;
        }
        let mask = CreateBitmap(bitmap.bmWidth, bitmap.bmHeight, 1, 1, None);
        let info = ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        };
        let icon = CreateIconIndirect(&info).ok();
        if !mask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(mask.0));
        }
        let _ = DeleteObject(HGDIOBJ(color.0));
        icon.filter(|handle| !handle.is_invalid())
            .map(|handle| handle.0 as isize)
    }
}

fn extract_file_icon(path: &Path, large: bool) -> Option<isize> {
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut info = SHFILEINFOW::default();
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            Default::default(),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON
                | if large {
                    SHGFI_LARGEICON
                } else {
                    SHGFI_SMALLICON
                },
        )
    };
    if ok == 0 || info.hIcon.is_invalid() {
        None
    } else {
        Some(info.hIcon.0 as isize)
    }
}

fn shortcut_target(path: &Path) -> Option<PathBuf> {
    if !is_shortcut_ext(path, "lnk") {
        return None;
    }
    unsafe {
        let link = load_shortcut(path)?;
        let mut buf = [0u16; 260];
        if link.GetPath(&mut buf, std::ptr::null_mut(), 0).is_ok() {
            let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            if len > 0 {
                return Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])));
            }
        }
        None
    }
}

fn destroy_icon(handle: isize) {
    if handle != 0 {
        unsafe {
            let _ = DestroyIcon(HICON(handle as *mut _));
        }
    }
}

#[cfg(test)]
struct IconBitmap {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

#[cfg(test)]
impl IconBitmap {
    fn is_nonempty(&self) -> bool {
        if self.width <= 0 || self.height <= 0 || self.pixels.len() < 4 {
            return false;
        }
        let mut colors = std::collections::HashSet::new();
        let mut painted = 0usize;
        for chunk in self.pixels.chunks_exact(4) {
            let blue = chunk[0];
            let green = chunk[1];
            let red = chunk[2];
            let alpha = chunk[3];
            if alpha == 0 && blue == 0 && green == 0 && red == 0 {
                continue;
            }
            painted += 1;
            colors.insert([blue, green, red, alpha]);
            if painted >= 8 && colors.len() >= 2 {
                return true;
            }
        }
        false
    }

    fn similar_to(&self, other: &Self) -> bool {
        if self.width != other.width || self.height != other.height {
            return false;
        }
        if self.pixels.len() != other.pixels.len() || self.pixels.is_empty() {
            return false;
        }
        let mut delta = 0u64;
        for (left, right) in self.pixels.iter().zip(other.pixels.iter()) {
            delta += u64::from(left.abs_diff(*right));
        }
        let mean = delta / self.pixels.len() as u64;
        mean <= 12
    }

    fn write_bmp(&self, path: &Path) -> std::io::Result<()> {
        let width = self.width as u32;
        let height = self.height as u32;
        let pixel_bytes = width * height * 4;
        let file_size = 14 + 40 + pixel_bytes;
        let mut out = Vec::with_capacity(file_size as usize);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&file_size.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(self.width).to_le_bytes());
        out.extend_from_slice(&(-self.height).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&pixel_bytes.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&self.pixels);
        std::fs::write(path, out)
    }
}

#[cfg(test)]
fn icon_bitmap(handle: isize) -> Option<IconBitmap> {
    if handle == 0 {
        return None;
    }
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(HICON(handle as *mut _), &mut info).ok()?;
        let color = info.hbmColor;
        let mask = info.hbmMask;
        let source = if color.is_invalid() { mask } else { color };
        let bitmap = bitmap_from_handle(source);
        if !color.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(color.0));
        }
        if !mask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(mask.0));
        }
        bitmap
    }
}

#[cfg(test)]
fn bitmap_from_handle(handle: windows::Win32::Graphics::Gdi::HBITMAP) -> Option<IconBitmap> {
    if handle.is_invalid() {
        return None;
    }
    unsafe {
        let mut bitmap = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(handle.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bitmap as *mut _ as *mut _),
        );
        if got == 0 || bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 {
            return None;
        }
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bitmap.bmWidth,
                biHeight: -bitmap.bmHeight,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (bitmap.bmWidth * bitmap.bmHeight * 4) as usize];
        let lines = GetDIBits(
            hdc,
            handle,
            0,
            bitmap.bmHeight as u32,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(hdc);
        if lines == 0 {
            return None;
        }
        Some(IconBitmap {
            width: bitmap.bmWidth,
            height: bitmap.bmHeight,
            pixels,
        })
    }
}

pub fn current_user_name() -> String {
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        windows::Win32::System::WindowsProgramming::GetUserNameW(
            Some(windows::core::PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    };
    if ok.is_err() || len <= 1 {
        return "使用者".into();
    }
    String::from_utf16_lossy(&buf[..(len as usize - 1)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    fn init_com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
    }

    fn notepad_exe() -> PathBuf {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let system32 = PathBuf::from(&root).join("System32").join("notepad.exe");
        if system32.exists() {
            return system32;
        }
        PathBuf::from(root).join("notepad.exe")
    }

    fn write_shortcut(lnk: &Path, target: &Path) {
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).expect("ShellLink");
            let target_wide: Vec<u16> = target
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            link.SetPath(PCWSTR(target_wide.as_ptr())).expect("SetPath");
            let persist: IPersistFile = link.cast().expect("IPersistFile");
            let lnk_wide: Vec<u16> = lnk
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            persist
                .Save(PCWSTR(lnk_wide.as_ptr()), true)
                .expect("save shortcut");
        }
    }

    fn wait_for_cached_icon(cache: &mut IconCache, path: &Path) -> isize {
        cache.request(path.to_path_buf(), 0);
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            cache.drain();
            if let Some(handle) = cache.get_sized(path, true) {
                return handle;
            }
            thread::sleep(Duration::from_millis(40));
        }
        panic!("icon worker did not cache {}", path.display());
    }

    fn dump_proof(name: &str, bitmap: &IconBitmap) {
        let Ok(dir) = std::env::var("RUST_SHELL_ICON_PROOF") else {
            return;
        };
        let dir = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        bitmap
            .write_bmp(&dir.join(name))
            .unwrap_or_else(|error| panic!("write {name}: {error}"));
    }

    fn first_start_menu_shortcut() -> Option<PathBuf> {
        let mut roots = Vec::new();
        if let Ok(appdata) = std::env::var("APPDATA") {
            roots.push(
                PathBuf::from(appdata)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs"),
            );
        }
        if let Ok(program_data) = std::env::var("ProgramData") {
            roots.push(
                PathBuf::from(program_data)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs"),
            );
        }
        for root in roots {
            if let Some(path) = find_lnk(&root) {
                return Some(path);
            }
        }
        None
    }

    fn find_lnk(root: &Path) -> Option<PathBuf> {
        let entries = std::fs::read_dir(root).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find_lnk(&path) {
                    return Some(found);
                }
            } else if path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
            {
                return Some(path);
            }
        }
        None
    }

    #[test]
    fn known_shortcut_extracts_nonempty_bitmap() {
        init_com();
        let target = notepad_exe();
        assert!(target.exists(), "missing {}", target.display());
        let dir = std::env::temp_dir().join(format!("rust-shell-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let lnk = dir.join("Notepad.lnk");
        write_shortcut(&lnk, &target);
        assert_eq!(
            shortcut_target(&lnk).as_deref(),
            Some(target.as_path()),
            "shortcut should resolve to notepad"
        );

        let mut cache = IconCache::default();
        let handle = wait_for_cached_icon(&mut cache, &lnk);
        let bitmap = icon_bitmap(handle).expect("icon bitmap");
        assert!(
            bitmap.is_nonempty(),
            "extracted shortcut icon was empty ({}x{})",
            bitmap.width,
            bitmap.height
        );
        dump_proof("notepad-shortcut.bmp", &bitmap);

        let exe_handle = extract_icon(&target, true).expect("notepad icon");
        let exe_bitmap = icon_bitmap(exe_handle).expect("notepad bitmap");
        destroy_icon(exe_handle);
        assert!(exe_bitmap.is_nonempty(), "notepad.exe icon was empty");
        dump_proof("notepad-exe.bmp", &exe_bitmap);
        assert!(
            bitmap.similar_to(&exe_bitmap),
            "shortcut icon still differs from the target icon; a link overlay may remain"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn start_menu_shortcut_extracts_nonempty_bitmap() {
        init_com();
        let lnk =
            first_start_menu_shortcut().expect("windows-latest should have a Start Menu .lnk");
        let mut cache = IconCache::default();
        let handle = wait_for_cached_icon(&mut cache, &lnk);
        let bitmap = icon_bitmap(handle).expect("start menu icon bitmap");
        assert!(
            bitmap.is_nonempty(),
            "Start Menu shortcut {} produced an empty bitmap",
            lnk.display()
        );
        dump_proof("start-menu-shortcut.bmp", &bitmap);
        println!("start_menu_shortcut={}", lnk.display());
        println!(
            "start_menu_icon={}x{} nonempty=true",
            bitmap.width, bitmap.height
        );
    }
}
