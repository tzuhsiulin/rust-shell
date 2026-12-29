//! Notification area host.
//!
//! Apps find the tray with `FindWindow("Shell_TrayWnd")` and send
//! `WM_COPYDATA`. Payloads shorter than the documented header are dropped.

use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, LoadCursorW, RegisterClassW, HMENU, IDC_ARROW, WM_COPYDATA,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};

const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;

#[derive(Clone)]
pub struct TrayIcon {
    pub hwnd: isize,
    pub id: u32,
    pub icon: isize,
    pub tip: String,
}

static ICONS: Mutex<Vec<TrayIcon>> = Mutex::new(Vec::new());

pub fn icons() -> Vec<TrayIcon> {
    ICONS.lock().map(|guard| guard.clone()).unwrap_or_default()
}

pub fn register() -> windows::core::Result<()> {
    unsafe {
        let instance = crate::win::module_instance()?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("Shell_TrayWnd"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(crate::win::last_error());
        }
    }
    Ok(())
}

pub fn create() -> windows::core::Result<HWND> {
    unsafe {
        let instance = crate::win::module_instance()?;
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("Shell_TrayWnd"),
            w!("rust-shell tray"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None::<HMENU>,
            Some(instance),
            None,
        )
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_COPYDATA {
        let _ = apply_copydata(lparam);
        if let Some(bar) = crate::app::primary_taskbar() {
            crate::app::invalidate(HWND(bar as *mut _));
        }
        return LRESULT(1);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn apply_copydata(lparam: LPARAM) -> bool {
    let cds = lparam.0 as *const CopyData;
    if cds.is_null() {
        return false;
    }
    let cds = unsafe { &*cds };
    if cds.cb_data < 16 || cds.lp_data.is_null() {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(cds.lp_data, cds.cb_data as usize) };
    let message = u32::from_le_bytes(bytes[4..8].try_into().unwrap_or([0; 4]));
    let hwnd = isize::from_le_bytes({
        let mut buf = [0u8; 8];
        let take = bytes.len().min(16).saturating_sub(8);
        buf[..take].copy_from_slice(&bytes[8..8 + take]);
        buf
    });
    let id = if bytes.len() >= 20 {
        u32::from_le_bytes(bytes[16..20].try_into().unwrap_or([0; 4]))
    } else {
        0
    };
    let icon = if bytes.len() >= 32 {
        isize::from_le_bytes(bytes[24..32].try_into().unwrap_or([0; 8]))
    } else {
        0
    };
    let Ok(mut icons) = ICONS.lock() else {
        return false;
    };
    match message {
        NIM_DELETE => {
            icons.retain(|icon| !(icon.hwnd == hwnd && icon.id == id));
            true
        }
        NIM_ADD | NIM_MODIFY => {
            if let Some(existing) = icons
                .iter_mut()
                .find(|entry| entry.hwnd == hwnd && entry.id == id)
            {
                existing.tip = "tray".into();
                if icon != 0 {
                    existing.icon = icon;
                }
            } else if message == NIM_ADD {
                icons.push(TrayIcon {
                    hwnd,
                    id,
                    icon,
                    tip: "tray".into(),
                });
            }
            true
        }
        _ => false,
    }
}

#[repr(C)]
struct CopyData {
    dw_data: usize,
    cb_data: u32,
    lp_data: *const u8,
}
