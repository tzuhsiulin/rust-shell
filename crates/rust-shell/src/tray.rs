//! Notification area host.
//!
//! Apps find the tray with `FindWindow("Shell_TrayWnd")` and send
//! `WM_COPYDATA`. Payloads shorter than the documented header are dropped.

use rust_shell_core::{
    parse_tray_copydata, tray_overflow_panel, TrayNotify, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    TRAY_VISIBLE_APPS,
};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, PAINTSTRUCT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DrawIconEx, GetClientRect, GetWindowRect, LoadCursorW,
    PostMessageW, RegisterClassW, ShowWindow, DI_NORMAL, HICON, HMENU, IDC_ARROW, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_COPYDATA, WM_LBUTTONUP, WM_PAINT, WM_RBUTTONUP, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

#[derive(Clone)]
pub struct TrayIcon {
    pub hwnd: isize,
    pub id: u32,
    pub callback: u32,
    pub icon: isize,
    pub tip: String,
}

static ICONS: Mutex<Vec<TrayIcon>> = Mutex::new(Vec::new());
static FLYOUT: Mutex<isize> = Mutex::new(0);

pub fn icons() -> Vec<TrayIcon> {
    ICONS.lock().map(|guard| guard.clone()).unwrap_or_default()
}

pub fn visible_icons() -> Vec<TrayIcon> {
    icons().into_iter().take(TRAY_VISIBLE_APPS).collect()
}

pub fn hidden_icons() -> Vec<TrayIcon> {
    icons().into_iter().skip(TRAY_VISIBLE_APPS).collect()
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
        let flyout = WNDCLASSW {
            lpfnWndProc: Some(flyout_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("RustShellTrayFlyout"),
            ..Default::default()
        };
        if RegisterClassW(&flyout) == 0 {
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

pub fn forward(index: usize, hidden: bool, message: u32) {
    let list = if hidden {
        hidden_icons()
    } else {
        visible_icons()
    };
    let Some(entry) = list.get(index) else {
        return;
    };
    if entry.hwnd == 0 || entry.callback == 0 {
        return;
    }
    unsafe {
        let _ = PostMessageW(
            Some(HWND(entry.hwnd as *mut _)),
            entry.callback,
            WPARAM(entry.id as usize),
            LPARAM(message as isize),
        );
    }
}

pub fn toggle_overflow(taskbar: HWND, anchor: rust_shell_core::Rect) {
    let hidden = hidden_icons();
    if hidden.is_empty() {
        hide_overflow();
        return;
    }
    let hwnd = ensure_flyout().unwrap_or_default();
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        if windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool() {
            hide_overflow();
            return;
        }
        let dpi = crate::dpi::dpi_for_window(taskbar);
        let mut bar = RECT::default();
        let _ = GetWindowRect(taskbar, &mut bar);
        let (panel, _) = tray_overflow_panel(anchor, hidden.len(), dpi, bar.right - bar.left);
        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
            hwnd,
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST),
            bar.left + panel.left,
            bar.top + panel.top,
            panel.width(),
            panel.height(),
            windows::Win32::UI::WindowsAndMessaging::SWP_SHOWWINDOW,
        );
        crate::theme::apply_fluent_chrome(hwnd, crate::theme::Theme::current().dark);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        crate::app::invalidate(taskbar);
    }
}

pub fn overflow_open() -> bool {
    let bits = FLYOUT.lock().map(|guard| *guard).unwrap_or(0);
    if bits == 0 {
        return false;
    }
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(HWND(bits as *mut _)).as_bool()
    }
}

pub fn hide_overflow() {
    let bits = FLYOUT.lock().map(|guard| *guard).unwrap_or(0);
    if bits != 0 {
        unsafe {
            let _ = ShowWindow(HWND(bits as *mut _), SW_HIDE);
        }
        if let Some(bar) = crate::app::primary_taskbar() {
            crate::app::invalidate(HWND(bar as *mut _));
        }
    }
}

fn ensure_flyout() -> windows::core::Result<HWND> {
    let existing = FLYOUT.lock().map(|guard| *guard).unwrap_or(0);
    if existing != 0 {
        return Ok(HWND(existing as *mut _));
    }
    unsafe {
        let instance = crate::win::module_instance()?;
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("RustShellTrayFlyout"),
            w!("rust-shell tray overflow"),
            WS_POPUP,
            0,
            0,
            160,
            48,
            None,
            None::<HMENU>,
            Some(instance),
            None,
        )?;
        if let Ok(mut slot) = FLYOUT.lock() {
            *slot = hwnd.0 as isize;
        }
        Ok(hwnd)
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

unsafe extern "system" fn flyout_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint_flyout(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            click_flyout(
                hwnd,
                x,
                y,
                if msg == WM_RBUTTONUP {
                    WM_RBUTTONUP
                } else {
                    WM_LBUTTONUP
                },
            );
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_flyout(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let theme = crate::theme::Theme::current();
        let brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(theme.background));
        FillRect(hdc, &rect, brush);
        let _ = DeleteObject(brush.into());
        let dpi = crate::dpi::dpi_for_window(hwnd);
        paint_flyout_chrome(hdc, rect, theme, dpi);
        let hidden = hidden_icons();
        let slots = flyout_slots(rect, hidden.len(), dpi);
        for (entry, slot) in hidden.iter().zip(slots.iter()) {
            if entry.icon == 0 {
                continue;
            }
            let _ = DrawIconEx(
                hdc,
                slot.left,
                slot.top,
                HICON(entry.icon as *mut _),
                slot.width(),
                slot.height(),
                0,
                None,
                DI_NORMAL,
            );
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn mix_color(base: u32, over: u32, alpha: u32) -> u32 {
    let blend = |shift: u32| {
        let b = (base >> shift) & 255;
        let o = (over >> shift) & 255;
        ((b * (255 - alpha) + o * alpha) / 255) & 255
    };
    blend(0) | (blend(8) << 8) | (blend(16) << 16)
}

fn paint_flyout_chrome(
    hdc: windows::Win32::Graphics::Gdi::HDC,
    rect: RECT,
    theme: crate::theme::Theme,
    dpi: u32,
) {
    let radius = rust_shell_core::scale_px(8, dpi);
    unsafe {
        let brush = windows::Win32::Graphics::Gdi::GetStockObject(
            windows::Win32::Graphics::Gdi::NULL_BRUSH,
        );
        let pen = windows::Win32::Graphics::Gdi::CreatePen(
            windows::Win32::Graphics::Gdi::PS_SOLID,
            1,
            windows::Win32::Foundation::COLORREF(mix_color(theme.background, theme.subtle, 48)),
        );
        let old_brush = windows::Win32::Graphics::Gdi::SelectObject(hdc, brush);
        let old_pen = windows::Win32::Graphics::Gdi::SelectObject(hdc, pen.into());
        let _ = windows::Win32::Graphics::Gdi::RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right - 1,
            rect.bottom - 1,
            radius * 2,
            radius * 2,
        );
        windows::Win32::Graphics::Gdi::SelectObject(hdc, old_brush);
        windows::Win32::Graphics::Gdi::SelectObject(hdc, old_pen);
        let _ = windows::Win32::Graphics::Gdi::DeleteObject(pen.into());
    }
}

fn flyout_slots(rect: RECT, hidden: usize, dpi: u32) -> Vec<rust_shell_core::Rect> {
    let (panel, slots) = tray_overflow_panel(
        rust_shell_core::Rect {
            left: 0,
            top: rect.bottom + rust_shell_core::scale_px(8, dpi),
            right: rect.right,
            bottom: rect.bottom + rust_shell_core::scale_px(8, dpi),
        },
        hidden,
        dpi,
        rect.right,
    );
    slots
        .into_iter()
        .map(|slot| rust_shell_core::Rect {
            left: slot.left - panel.left,
            top: slot.top - panel.top,
            right: slot.right - panel.left,
            bottom: slot.bottom - panel.top,
        })
        .collect()
}

fn click_flyout(hwnd: HWND, x: i32, y: i32, message: u32) {
    let dpi = crate::dpi::dpi_for_window(hwnd);
    let hidden = hidden_icons();
    let mut rect = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rect);
    }
    let slots = flyout_slots(rect, hidden.len(), dpi);
    if let Some(index) = slots
        .iter()
        .position(|slot| x >= slot.left && x < slot.right && y >= slot.top && y < slot.bottom)
    {
        forward(index, true, message);
        hide_overflow();
    }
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
    let Some(parsed) = parse_tray_copydata(bytes) else {
        return false;
    };
    apply_notify(parsed)
}

fn apply_notify(parsed: TrayNotify) -> bool {
    let Ok(mut icons) = ICONS.lock() else {
        return false;
    };
    match parsed.message {
        NIM_DELETE => {
            icons.retain(|entry| !(entry.hwnd == parsed.hwnd && entry.id == parsed.id));
            true
        }
        NIM_ADD | NIM_MODIFY => {
            if let Some(existing) = icons
                .iter_mut()
                .find(|entry| entry.hwnd == parsed.hwnd && entry.id == parsed.id)
            {
                if !parsed.tip.is_empty() {
                    existing.tip = parsed.tip;
                }
                if parsed.icon != 0 {
                    existing.icon = parsed.icon;
                }
                if parsed.callback != 0 {
                    existing.callback = parsed.callback;
                }
            } else if parsed.message == NIM_ADD {
                icons.push(TrayIcon {
                    hwnd: parsed.hwnd,
                    id: parsed.id,
                    callback: parsed.callback,
                    icon: parsed.icon,
                    tip: parsed.tip,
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
