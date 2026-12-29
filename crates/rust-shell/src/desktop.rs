use crate::ime::desktop_ex_style;
use crate::theme::{apply_fluent_chrome, Theme};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetSystemMetrics, LoadCursorW, RegisterClassW, SetWindowPos,
    ShowWindow, HWND_BOTTOM, IDC_ARROW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, WINDOWPOS, WM_PAINT,
    WM_SETTINGCHANGE, WM_WINDOWPOSCHANGING, WNDCLASSW, WS_POPUP,
};

pub const CLASS_NAME: windows::core::PCWSTR = w!("RustShellDesktop");

pub fn register() -> windows::core::Result<()> {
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

pub fn create(theme: Theme) -> windows::core::Result<HWND> {
    unsafe {
        let instance = crate::win::module_instance()?;
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let cx = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let cy = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let hwnd = CreateWindowExW(
            desktop_ex_style(),
            CLASS_NAME,
            w!("rust-shell desktop"),
            WS_POPUP,
            x,
            y,
            cx,
            cy,
            None,
            None,
            Some(instance),
            None,
        )?;
        apply_fluent_chrome(hwnd, theme.dark);
        SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            x,
            y,
            cx,
            cy,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )?;
        // ShowWindow returns the previous visibility, not success.
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Ok(hwnd)
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            crate::app::paint_desktop(hwnd);
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
            LRESULT(0)
        }
        WM_WINDOWPOSCHANGING => {
            // Keep the desktop at the bottom so app windows and IME popups stay above it.
            let pos = lparam.0 as *mut WINDOWPOS;
            if !pos.is_null() {
                (*pos).hwndInsertAfter = HWND_BOTTOM;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
