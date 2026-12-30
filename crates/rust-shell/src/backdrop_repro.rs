use crate::dpi::enable_per_monitor_dpi;
use crate::ime::start_ex_style;
use crate::theme::{apply_start_backdrop, log_start_window_chrome, Theme};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, HBRUSH, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics, LoadCursorW,
    PostQuitMessage, RegisterClassW, ShowWindow, TranslateMessage, IDC_ARROW, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, WM_DESTROY, WM_ERASEBKGND, WM_PAINT, WNDCLASSW, WS_POPUP,
};

const CLASS_NAME: windows::core::PCWSTR = w!("RustShellBackdropRepro");

pub fn run() -> windows::core::Result<()> {
    enable_per_monitor_dpi();
    crate::desktop::register()?;
    register()?;
    let theme = Theme::current();
    let _desktop = crate::desktop::create(theme)?;
    unsafe {
        let instance = crate::win::module_instance()?;
        let dpi = dpi_override();
        let width = scale(480, dpi);
        let height = scale(280, dpi);
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let hwnd = CreateWindowExW(
            start_ex_style(),
            CLASS_NAME,
            w!("rust-shell backdrop repro"),
            WS_POPUP,
            40,
            (screen_h - height - 16).max(0),
            width.min(screen_w - 80).max(1),
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let _ = apply_start_backdrop(hwnd, theme.dark);
        log_start_window_chrome(hwnd, true);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

fn register() -> windows::core::Result<()> {
    unsafe {
        let instance = crate::win::module_instance()?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH::default(),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(crate::win::last_error());
        }
    }
    Ok(())
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn dpi_override() -> u32 {
    std::env::var("RUST_SHELL_DPI")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|dpi| *dpi != 0)
        .unwrap_or(96)
}

fn scale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * dpi as i64) / 96) as i32
}
