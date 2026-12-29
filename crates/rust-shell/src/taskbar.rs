use crate::dpi::dpi_for_window;
use crate::ime::taskbar_ex_style;
use crate::theme::{apply_fluent_chrome, Theme};
use rust_shell_core::TaskbarLayout;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, LoadCursorW, RegisterClassW, RegisterShellHookWindow,
    RegisterWindowMessageW, SetTimer, ShowWindow, HMENU, IDC_ARROW, SW_SHOWNOACTIVATE, WM_APP,
    WM_DESTROY, WM_LBUTTONUP, WM_PAINT, WM_TIMER, WNDCLASSW, WS_POPUP,
};

pub const CLASS_NAME: windows::core::PCWSTR = w!("RustShellTaskbar");
pub const TIMER_REFRESH: usize = 1;
pub const WM_SHELLHOOK: u32 = WM_APP + 1;

static mut SHELLHOOK_MSG: u32 = 0;

pub fn register() -> windows::core::Result<()> {
    unsafe {
        SHELLHOOK_MSG = RegisterWindowMessageW(w!("SHELLHOOK"));
        let instance = crate::win::module_instance()?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(crate::win::last_error());
        }
    }
    Ok(())
}

pub fn create(theme: Theme) -> windows::core::Result<HWND> {
    unsafe {
        let instance = crate::win::module_instance()?;
        let hwnd = CreateWindowExW(
            taskbar_ex_style(),
            CLASS_NAME,
            w!("rust-shell taskbar"),
            WS_POPUP,
            0,
            0,
            100,
            48,
            None,
            None::<HMENU>,
            Some(instance),
            None,
        )?;
        apply_fluent_chrome(hwnd, theme.dark);
        crate::theme::apply_backdrop(hwnd, crate::theme::Backdrop::MicaLike);
        register_appbar(hwnd);
        if !RegisterShellHookWindow(hwnd).as_bool() {
            return Err(crate::win::last_error());
        }
        if SetTimer(Some(hwnd), TIMER_REFRESH, 1000, None) == 0 {
            return Err(crate::win::last_error());
        }
        if !ShowWindow(hwnd, SW_SHOWNOACTIVATE).as_bool() {
            return Err(crate::win::last_error());
        }
        Ok(hwnd)
    }
}

pub fn unregister_appbar(hwnd: HWND) {
    let mut data = appbar_data(hwnd);
    unsafe {
        SHAppBarMessage(ABM_REMOVE, &mut data);
    }
}

fn register_appbar(hwnd: HWND) {
    let mut data = appbar_data(hwnd);
    unsafe {
        SHAppBarMessage(ABM_NEW, &mut data);
    }
    position_appbar(hwnd);
}

pub fn position_appbar(hwnd: HWND) {
    let dpi = dpi_for_window(hwnd);
    let layout = TaskbarLayout::for_dpi(dpi);
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = GetMonitorInfoW(monitor, &mut info);
    }
    let mut data = appbar_data(hwnd);
    data.uEdge = ABE_BOTTOM;
    data.rc = RECT {
        left: info.rcMonitor.left,
        top: info.rcMonitor.bottom - layout.height,
        right: info.rcMonitor.right,
        bottom: info.rcMonitor.bottom,
    };
    unsafe {
        SHAppBarMessage(ABM_QUERYPOS, &mut data);
        data.rc.top = data.rc.bottom - layout.height;
        SHAppBarMessage(ABM_SETPOS, &mut data);
        let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
            hwnd,
            data.rc.left,
            data.rc.top,
            data.rc.right - data.rc.left,
            data.rc.bottom - data.rc.top,
            true,
        );
    }
}

fn appbar_data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: WM_SHELLHOOK,
        ..Default::default()
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == SHELLHOOK_MSG && SHELLHOOK_MSG != 0 {
        crate::app::refresh_taskbar();
        return LRESULT(0);
    }
    match msg {
        WM_PAINT => {
            crate::app::paint_taskbar(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            crate::app::refresh_taskbar();
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::taskbar_click(x, y);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN => {
            crate::app::taskbar_key(wparam.0 as u32);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_GETOBJECT => {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            unregister_appbar(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
