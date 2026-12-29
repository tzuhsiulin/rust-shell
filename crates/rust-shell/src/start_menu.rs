use rust_shell_core::{is_shortcut_file, shortcut_display_name, StartMenuRoot};
use std::path::{Path, PathBuf};
use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};

use crate::launch::{shell_open, wide_null};

#[derive(Debug, Clone)]
pub struct StartItem {
    pub name: String,
    pub path: PathBuf,
}

pub fn enumerate_start_menu() -> Vec<StartItem> {
    let mut items = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        collect_shortcuts(&StartMenuRoot::user(appdata).path, &mut items);
    }
    if let Ok(program_data) = std::env::var("ProgramData") {
        collect_shortcuts(&StartMenuRoot::machine(program_data).path, &mut items);
    }
    items.sort_by_key(|a| a.name.to_lowercase());
    items.dedup_by(|a, b| a.path == b.path);
    items
}

fn collect_shortcuts(root: &Path, items: &mut Vec<StartItem>) {
    let walker = match std::fs::read_dir(root) {
        Ok(walker) => walker,
        Err(_) => return,
    };
    for entry in walker.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_shortcuts(&path, items);
        } else if is_shortcut_file(&path) {
            items.push(StartItem {
                name: shortcut_display_name(&path),
                path,
            });
        }
    }
}

pub fn launch_start_item(item: &StartItem) {
    if let Some(target) = resolve_lnk(&item.path) {
        shell_open(&target);
    } else {
        shell_open(&item.path);
    }
}

fn resolve_lnk(path: &Path) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        let wide = wide_null(&path.to_string_lossy());
        persist.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 260];
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        if len == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
}
