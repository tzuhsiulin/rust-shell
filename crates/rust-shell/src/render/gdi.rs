use crate::start_menu::StartItem;
use crate::theme::{rgb, Theme};
use crate::window_list::TaskWindow;
use rust_shell_core::{
    active_pip, scale_px, start_scene, taskbar_scene, Rect, StartFocus, TaskbarLayout,
};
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
    Search,
    LogOff,
    Restart,
    ShutDown,
    LaunchExplorer,
    Clock,
}

pub struct StartPaint<'a> {
    pub theme: Theme,
    pub dpi: u32,
    pub items: &'a [StartItem],
    pub visible: &'a [usize],
    pub query: &'a str,
    pub focus: StartFocus,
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

pub fn paint_start(hwnd: HWND, paint: &StartPaint<'_>) -> Vec<(RECT, HitTarget)> {
    let mut hits = Vec::new();
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        fill(hdc, &rect, paint.theme.background);
        let font = ui_font(paint.dpi);
        let old = SelectObject(hdc, font.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(paint.theme.foreground));

        let scene = start_scene(
            rect.right - rect.left,
            rect.bottom - rect.top,
            paint.dpi,
            paint.visible.len(),
        );
        let search = to_win(scene.search);
        fill_round(
            hdc,
            &search,
            if paint.focus == StartFocus::Search {
                paint.theme.hover
            } else {
                paint.theme.muted
            },
            paint.dpi,
        );
        let mut search_label = search;
        search_label.left += scale_px(12, paint.dpi);
        let placeholder = if paint.query.is_empty() {
            "搜尋應用程式"
        } else {
            paint.query
        };
        draw_label(hdc, search_label, placeholder, false);
        hits.push((search, HitTarget::Search));

        for (visible_index, (slot, item_index)) in
            scene.items.iter().zip(paint.visible.iter()).enumerate()
        {
            let Some(item) = paint.items.get(*item_index) else {
                continue;
            };
            let row = to_win(*slot);
            fill_round(
                hdc,
                &row,
                if paint.focus == StartFocus::Item(visible_index) {
                    paint.theme.hover
                } else {
                    paint.theme.muted
                },
                paint.dpi,
            );
            let mut label = row;
            label.left += scale_px(12, paint.dpi);
            draw_label(hdc, label, &item.name, false);
            hits.push((row, HitTarget::StartItem(*item_index)));
        }

        let actions = [
            (scene.log_off, "登出", HitTarget::LogOff, StartFocus::LogOff),
            (
                scene.restart,
                "重新啟動",
                HitTarget::Restart,
                StartFocus::Restart,
            ),
            (
                scene.shut_down,
                "關機",
                HitTarget::ShutDown,
                StartFocus::ShutDown,
            ),
            (
                scene.explorer,
                "開啟檔案總管",
                HitTarget::LaunchExplorer,
                StartFocus::LaunchExplorer,
            ),
        ];
        for (slot, label_text, target, focus) in actions {
            let row = to_win(slot);
            fill_round(
                hdc,
                &row,
                if paint.focus == focus {
                    paint.theme.hover
                } else {
                    paint.theme.muted
                },
                paint.dpi,
            );
            let mut label = row;
            label.left += scale_px(12, paint.dpi);
            draw_label(hdc, label, label_text, false);
            hits.push((row, target));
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
