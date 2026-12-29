//! Start menu icons extracted off the UI thread and cached by path.
//!
//! WinRust #3860: names must appear immediately. Icon extraction never runs
//! on the paint path.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, PostMessageW, HICON};

pub const WM_START_ICONS: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 7;

pub struct IconCache {
    icons: HashMap<(PathBuf, bool), isize>,
    pending: HashMap<(PathBuf, bool), ()>,
    tx: Sender<(PathBuf, bool, isize)>,
    rx: Receiver<(PathBuf, bool, isize)>,
}

impl Default for IconCache {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            icons: HashMap::new(),
            pending: HashMap::new(),
            tx,
            rx,
        }
    }
}

impl IconCache {
    pub fn get(&self, path: &Path) -> Option<isize> {
        self.get_sized(path, true)
    }

    pub fn get_sized(&self, path: &Path, large: bool) -> Option<isize> {
        self.icons
            .get(&(path.to_path_buf(), large))
            .copied()
            .filter(|handle| *handle != 0)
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
        let tx = self.tx.clone();
        thread::spawn(move || {
            let handle = extract_icon(&path, large).unwrap_or(0);
            let _ = tx.send((path, large, handle));
            if hwnd != 0 {
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd as *mut _)),
                        WM_START_ICONS,
                        Default::default(),
                        Default::default(),
                    );
                }
            }
        });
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
}

impl Drop for IconCache {
    fn drop(&mut self) {
        for handle in self.icons.values().copied() {
            destroy_icon(handle);
        }
    }
}

fn extract_icon(path: &Path, large: bool) -> Option<isize> {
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

fn destroy_icon(handle: isize) {
    if handle != 0 {
        unsafe {
            let _ = DestroyIcon(HICON(handle as *mut _));
        }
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
