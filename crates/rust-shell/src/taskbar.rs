use crate::dpi::dpi_for_window;
use crate::ime::taskbar_ex_style;
use crate::theme::{apply_fluent_chrome, Theme};
use rust_shell_core::{
    shell_hook_needs_window_refresh, win_event_needs_window_refresh, TaskbarLayout,
};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABN_FULLSCREENAPP,
    ABN_POSCHANGED, ABN_WINDOWARRANGE, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DeregisterShellHookWindow, KillTimer, LoadCursorW,
    RegisterClassW, RegisterShellHookWindow, RegisterWindowMessageW, SetTimer, ShowWindow, HMENU,
    IDC_ARROW, SW_SHOWNOACTIVATE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

pub const CLASS_NAME: windows::core::PCWSTR = w!("RustShellTaskbar");
pub const TIMER_CLOCK: usize = 1;
pub const WM_APPBAR: u32 = WM_APP + 2;

static SHELLHOOK_MSG: AtomicU32 = AtomicU32::new(0);
static WIN_EVENT_HOOK: AtomicIsize = AtomicIsize::new(0);

pub fn register() -> windows::core::Result<()> {
    unsafe {
        SHELLHOOK_MSG.store(RegisterWindowMessageW(w!("SHELLHOOK")), Ordering::SeqCst);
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
        install_win_event_hook();
        if SetTimer(Some(hwnd), TIMER_CLOCK, 30_000, None) == 0 {
            return Err(crate::win::last_error());
        }
        // ShowWindow returns the previous visibility, not success. A new window
        // is hidden, so FALSE is the expected result here.
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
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
        uCallbackMessage: WM_APPBAR,
        ..Default::default()
    }
}

fn install_win_event_hook() {
    unsafe {
        let hook = SetWinEventHook(
            0x0003,
            0x8018,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        WIN_EVENT_HOOK.store(hook.0 as isize, Ordering::SeqCst);
    }
}

fn remove_win_event_hook() {
    unsafe {
        let bits = WIN_EVENT_HOOK.swap(0, Ordering::SeqCst);
        if bits != 0 {
            let hook = HWINEVENTHOOK(bits as *mut _);
            if !hook.is_invalid() {
                let _ = UnhookWinEvent(hook);
            }
        }
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    _hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if win_event_needs_window_refresh(event, id_object) {
        crate::app::refresh_taskbar();
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let shellhook = SHELLHOOK_MSG.load(Ordering::SeqCst);
    if msg == shellhook && shellhook != 0 {
        if shell_hook_needs_window_refresh(wparam.0 as u32) {
            crate::app::refresh_taskbar();
        }
        return LRESULT(0);
    }
    match msg {
        WM_PAINT => {
            crate::app::paint_taskbar(hwnd);
            LRESULT(0)
        }
        WM_APPBAR => {
            match wparam.0 as u32 {
                ABN_POSCHANGED | ABN_FULLSCREENAPP | ABN_WINDOWARRANGE => {
                    crate::app::refresh_taskbar();
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER => {
            crate::app::refresh_clock();
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            crate::app::refresh_taskbar();
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::taskbar_press(hwnd, x, y);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::taskbar_click(x, y);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            crate::app::taskbar_hover(hwnd, x, y);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            crate::app::taskbar_hover_clear();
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
            let _ = KillTimer(Some(hwnd), TIMER_CLOCK);
            let _ = DeregisterShellHookWindow(hwnd);
            remove_win_event_hook();
            unregister_appbar(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
