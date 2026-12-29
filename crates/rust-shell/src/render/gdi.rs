use crate::start_menu::StartItem;
use crate::theme::{rgb, Theme};
use crate::window_list::TaskWindow;
use rust_shell_core::{active_pip, scale_px, taskbar_scene, Rect, TaskbarLayout};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, RoundRect, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, FF_DONTCARE, FW_NORMAL, HDC, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID,
    TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitTarget {
    Start,
    Window(isize),
    StartItem(usize),
    LogOff,
    Restart,
    ShutDown,
    LaunchExplorer,
    Clock,
}

pub struct TaskbarPaint<'a> {
    pub layout: TaskbarLayout,
    pub theme: Theme,
    pub windows: &'a [TaskWindow],
    pub clock: &'a str,
    pub hover: Option<HitTarget>,
    pub pressed: Option<HitTarget>,
}

pub fn paint_desktop(hwnd: HWND, theme: Theme) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        // Content layer: opaque fill, never acrylic.
        fill(hdc, &rect, theme.background);
        let _ = EndPaint(hwnd, &ps);
    }
}

pub fn paint_taskbar(hwnd: HWND, paint: &TaskbarPaint<'_>) -> Vec<(RECT, HitTarget)> {
    let mut hits = Vec::new();
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        fill(hdc, &rect, paint.theme.background);
        let font = ui_font(paint.layout.dpi);
        let old = SelectObject(hdc, font.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(paint.theme.foreground));

        let scene = taskbar_scene(
            rect.right - rect.left,
            rect.bottom - rect.top,
            paint.layout.dpi,
            paint.windows.len(),
        );
        let start = to_win(scene.start);
        let start_fill = if paint.pressed == Some(HitTarget::Start) {
            paint.theme.pressed
        } else if paint.hover == Some(HitTarget::Start) {
            paint.theme.hover
        } else {
            paint.theme.muted
        };
        fill_round(hdc, &start, start_fill, paint.layout.dpi);
        draw_label(hdc, start, "開始", true);
        hits.push((start, HitTarget::Start));

        for (window, slot) in paint.windows.iter().zip(scene.windows.iter()) {
            let button = to_win(*slot);
            let hovered = paint.hover == Some(HitTarget::Window(window.hwnd));
            let pressed = paint.pressed == Some(HitTarget::Window(window.hwnd));
            fill_round(
                hdc,
                &button,
                if pressed {
                    paint.theme.pressed
                } else if hovered {
                    paint.theme.hover
                } else {
                    paint.theme.muted
                },
                paint.layout.dpi,
            );
            let mut label = button;
            label.left += scale_px(8, paint.layout.dpi);
            label.right -= scale_px(8, paint.layout.dpi);
            draw_label(hdc, label, &window.title, false);
            if window.active {
                fill(
                    hdc,
                    &to_win(active_pip(*slot, paint.layout.dpi)),
                    paint.theme.accent,
                );
            }
            hits.push((button, HitTarget::Window(window.hwnd)));
        }

        let clock = to_win(scene.clock);
        draw_label(hdc, clock, paint.clock, true);
        hits.push((clock, HitTarget::Clock));

        SelectObject(hdc, old);
        let _ = DeleteObject(font.into());
        let _ = EndPaint(hwnd, &ps);
    }
    hits
}

pub fn paint_start(
    hwnd: HWND,
    theme: Theme,
    dpi: u32,
    items: &[StartItem],
) -> Vec<(RECT, HitTarget)> {
    let mut hits = Vec::new();
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        fill(hdc, &rect, theme.background);
        let font = ui_font(dpi);
        let old = SelectObject(hdc, font.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(theme.foreground));

        let pad = scale_px(16, dpi);
        let row = scale_px(32, dpi);
        let mut y = pad;
        let header = RECT {
            left: pad,
            top: y,
            right: rect.right - pad,
            bottom: y + row,
        };
        draw_label(hdc, header, "開始功能表", false);
        y += row + scale_px(8, dpi);

        let max_items = 12usize;
        for (index, item) in items.iter().take(max_items).enumerate() {
            let row_rect = RECT {
                left: pad,
                top: y,
                right: rect.right - pad,
                bottom: y + row,
            };
            fill(hdc, &row_rect, theme.muted);
            draw_label(hdc, row_rect, &item.name, false);
            hits.push((row_rect, HitTarget::StartItem(index)));
            y += row + scale_px(4, dpi);
        }

        let actions = [
            ("登出", HitTarget::LogOff),
            ("重新啟動", HitTarget::Restart),
            ("關機", HitTarget::ShutDown),
            ("開啟檔案總管", HitTarget::LaunchExplorer),
        ];
        y += scale_px(8, dpi);
        for (label, target) in actions {
            let row_rect = RECT {
                left: pad,
                top: y,
                right: rect.right - pad,
                bottom: y + row,
            };
            fill(hdc, &row_rect, theme.muted);
            draw_label(hdc, row_rect, label, false);
            hits.push((row_rect, target));
            y += row + scale_px(4, dpi);
        }

        SelectObject(hdc, old);
        let _ = DeleteObject(font.into());
        let _ = EndPaint(hwnd, &ps);
    }
    hits
}

fn to_win(rect: Rect) -> RECT {
    RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

fn fill(hdc: HDC, rect: &RECT, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(color));
        FillRect(hdc, rect, brush);
        let _ = DeleteObject(brush.into());
    }
}

fn fill_round(hdc: HDC, rect: &RECT, color: u32, dpi: u32) {
    let radius = scale_px(4, dpi);
    unsafe {
        let brush = CreateSolidBrush(COLORREF(color));
        let pen = CreatePen(PS_SOLID, 1, COLORREF(color));
        let old_brush = SelectObject(hdc, brush.into());
        let old_pen = SelectObject(hdc, pen.into());
        let _ = RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius * 2,
            radius * 2,
        );
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(pen.into());
    }
}

fn draw_label(hdc: HDC, mut rect: RECT, text: &str, center: bool) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let format = if center {
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS
    } else {
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS
    };
    unsafe {
        DrawTextW(hdc, &mut wide, &mut rect, format);
    }
}

fn ui_font(dpi: u32) -> windows::Win32::Graphics::Gdi::HFONT {
    let face: Vec<u16> = "Segoe UI Variable Text"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        CreateFontW(
            -scale_px(14, dpi),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            FF_DONTCARE.0 as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

#[allow(dead_code)]
fn _keep_rgb() {
    let _ = rgb(0, 0, 0);
}
