use crate::start_menu::StartItem;
use crate::theme::{rgb, Theme};
use crate::window_list::TaskWindow;
use rust_shell_core::{
    active_pip, scale_px, split_start_browse, start_scene, taskbar_scene, Rect, StartFocus,
    TaskbarLayout, TYPE_BODY, TYPE_CAPTION,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetStockObject, RoundRect, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, HDC, NULL_BRUSH, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{DrawIconEx, GetClientRect, DI_NORMAL, HICON};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitTarget {
    Start,
    Window(isize),
    StartItem(usize),
    Search,
    User,
    Power,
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
    pub hover: Option<HitTarget>,
    pub pressed: Option<HitTarget>,
    pub power_open: bool,
    pub user_name: &'a str,
    pub icon_for: &'a dyn Fn(&std::path::Path) -> Option<isize>,
}

pub struct TaskbarPaint<'a> {
    pub layout: TaskbarLayout,
    pub theme: Theme,
    pub windows: &'a [TaskWindow],
    pub clock: &'a str,
    pub date: &'a str,
    pub hover: Option<HitTarget>,
    pub pressed: Option<HitTarget>,
    pub icon_for: &'a dyn Fn(&std::path::Path) -> Option<isize>,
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
        let hairline = RECT {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.top + 1,
        };
        fill(hdc, &hairline, paint.theme.subtle);
        let font = ui_font(
            paint.layout.dpi,
            TYPE_BODY,
            FW_NORMAL.0 as i32,
            "Segoe UI Variable Text",
        );
        let caption = ui_font(
            paint.layout.dpi,
            TYPE_CAPTION,
            FW_NORMAL.0 as i32,
            "Segoe UI Variable Text",
        );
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
            paint.theme.background
        };
        if start_fill != paint.theme.background {
            fill_round(hdc, &start, start_fill, paint.layout.dpi);
        }
        paint_start_mark(hdc, start, paint.theme.accent, paint.layout.dpi);
        hits.push((start, HitTarget::Start));

        for (window, slot) in paint.windows.iter().zip(scene.windows.iter()) {
            let button = to_win(*slot);
            let hovered = paint.hover == Some(HitTarget::Window(window.hwnd));
            let pressed = paint.pressed == Some(HitTarget::Window(window.hwnd));
            if pressed || hovered || window.active {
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
            }
            paint_task_icon(hdc, paint, window, button);
            let mut label = button;
            label.left += scale_px(32, paint.layout.dpi);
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
        if paint.hover == Some(HitTarget::Clock) || paint.pressed == Some(HitTarget::Clock) {
            fill_round(
                hdc,
                &clock,
                if paint.pressed == Some(HitTarget::Clock) {
                    paint.theme.pressed
                } else {
                    paint.theme.hover
                },
                paint.layout.dpi,
            );
        }
        let mut time = clock;
        time.bottom = clock.top + (clock.bottom - clock.top) / 2 + scale_px(2, paint.layout.dpi);
        draw_label(hdc, time, paint.clock, true);
        SelectObject(hdc, caption.into());
        SetTextColor(hdc, COLORREF(paint.theme.subtle));
        let mut date = clock;
        date.top = time.bottom - scale_px(2, paint.layout.dpi);
        draw_label(hdc, date, paint.date, true);
        SelectObject(hdc, font.into());
        SetTextColor(hdc, COLORREF(paint.theme.foreground));
        hits.push((clock, HitTarget::Clock));

        SelectObject(hdc, old);
        let _ = DeleteObject(font.into());
        let _ = DeleteObject(caption.into());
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
        stroke_round(hdc, &rect, paint.theme.subtle, paint.dpi);
        SetBkMode(hdc, TRANSPARENT);

        let searching = !paint.query.trim().is_empty();
        let (pinned_count, list_count) = split_start_browse(paint.visible.len(), searching);
        let scene = start_scene(
            rect.right - rect.left,
            rect.bottom - rect.top,
            paint.dpi,
            pinned_count,
            list_count,
            paint.power_open,
        );

        let body = ui_font(
            paint.dpi,
            TYPE_BODY,
            FW_NORMAL.0 as i32,
            "Segoe UI Variable Text",
        );
        let caption = ui_font(
            paint.dpi,
            TYPE_CAPTION,
            FW_SEMIBOLD.0 as i32,
            "Segoe UI Variable Text",
        );
        let icon_font = ui_font(paint.dpi, 16, FW_NORMAL.0 as i32, "Segoe MDL2 Assets");
        let old = SelectObject(hdc, body.into());

        let search = to_win(scene.search);
        fill_round(hdc, &search, paint.theme.muted, paint.dpi);
        if paint.focus == StartFocus::Search {
            stroke_round_rect(hdc, &search, paint.theme.accent, paint.dpi, 4);
        }
        SetTextColor(hdc, COLORREF(paint.theme.subtle));
        SelectObject(hdc, icon_font.into());
        draw_label(hdc, to_win(scene.search_icon), "\u{E721}", true);
        SelectObject(hdc, body.into());
        hits.push((search, HitTarget::Search));

        if !searching && !scene.pinned.is_empty() {
            SelectObject(hdc, caption.into());
            SetTextColor(hdc, COLORREF(paint.theme.subtle));
            draw_label(hdc, to_win(scene.pinned_label), "已釘選", false);
            SelectObject(hdc, body.into());
            SetTextColor(hdc, COLORREF(paint.theme.foreground));
            for (visible_index, slot) in scene.pinned.iter().enumerate() {
                let Some(item_index) = paint.visible.get(visible_index) else {
                    continue;
                };
                let Some(item) = paint.items.get(*item_index) else {
                    continue;
                };
                let tile = to_win(*slot);
                let target = HitTarget::StartItem(*item_index);
                fill_round(
                    hdc,
                    &tile,
                    row_fill(paint, StartFocus::Item(visible_index), &target),
                    paint.dpi,
                );
                paint_item_icon(hdc, paint, item, tile, paint.dpi, true);
                let mut label = tile;
                label.top = tile.bottom - scale_px(28, paint.dpi);
                draw_label(hdc, label, &item.name, true);
                hits.push((tile, target));
            }
        }

        if !scene.items.is_empty() {
            SelectObject(hdc, caption.into());
            SetTextColor(hdc, COLORREF(paint.theme.subtle));
            draw_label(
                hdc,
                to_win(scene.list_label),
                if searching {
                    "搜尋結果"
                } else {
                    "所有應用程式"
                },
                false,
            );
            SelectObject(hdc, body.into());
            SetTextColor(hdc, COLORREF(paint.theme.foreground));
            for (list_index, slot) in scene.items.iter().enumerate() {
                let visible_index = pinned_count + list_index;
                let Some(item_index) = paint.visible.get(visible_index) else {
                    continue;
                };
                let Some(item) = paint.items.get(*item_index) else {
                    continue;
                };
                let row = to_win(*slot);
                let target = HitTarget::StartItem(*item_index);
                fill_round(
                    hdc,
                    &row,
                    row_fill(paint, StartFocus::Item(visible_index), &target),
                    paint.dpi,
                );
                paint_item_icon(hdc, paint, item, row, paint.dpi, false);
                let mut label = row;
                label.left += scale_px(44, paint.dpi);
                draw_label(hdc, label, &item.name, false);
                hits.push((row, target));
            }
        }

        fill(hdc, &to_win(scene.footer), paint.theme.muted);
        let user = to_win(scene.user);
        fill_round(
            hdc,
            &user,
            row_fill(paint, StartFocus::User, &HitTarget::User),
            paint.dpi,
        );
        let avatar = RECT {
            left: user.left + scale_px(4, paint.dpi),
            top: user.top + scale_px(4, paint.dpi),
            right: user.left + scale_px(32, paint.dpi),
            bottom: user.bottom - scale_px(4, paint.dpi),
        };
        fill_round(hdc, &avatar, paint.theme.accent, paint.dpi);
        SetTextColor(hdc, COLORREF(paint.theme.background));
        let initial = paint.user_name.chars().next().unwrap_or('U').to_string();
        draw_label(hdc, avatar, &initial, true);
        SetTextColor(hdc, COLORREF(paint.theme.foreground));
        let mut user_label = user;
        user_label.left += scale_px(40, paint.dpi);
        draw_label(hdc, user_label, paint.user_name, false);
        hits.push((user, HitTarget::User));

        let power = to_win(scene.power);
        fill_round(
            hdc,
            &power,
            row_fill(paint, StartFocus::Power, &HitTarget::Power),
            paint.dpi,
        );
        SelectObject(hdc, icon_font.into());
        draw_label(hdc, power, "\u{E7E8}", true);
        SelectObject(hdc, body.into());
        hits.push((power, HitTarget::Power));

        if paint.power_open {
            let menu = to_win(scene.power_menu);
            fill_round(hdc, &menu, paint.theme.background, paint.dpi);
            stroke_round_rect(hdc, &menu, paint.theme.subtle, paint.dpi, 8);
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
                fill_round(hdc, &row, row_fill(paint, focus, &target), paint.dpi);
                let mut label = row;
                label.left += scale_px(12, paint.dpi);
                draw_label(hdc, label, label_text, false);
                hits.push((row, target));
            }
        }

        SelectObject(hdc, old);
        let _ = DeleteObject(body.into());
        let _ = DeleteObject(caption.into());
        let _ = DeleteObject(icon_font.into());
        let _ = EndPaint(hwnd, &ps);
    }
    hits
}

fn row_fill(paint: &StartPaint<'_>, focus: StartFocus, target: &HitTarget) -> u32 {
    if paint.pressed.as_ref() == Some(target) {
        paint.theme.pressed
    } else if paint.focus == focus || paint.hover.as_ref() == Some(target) {
        paint.theme.hover
    } else {
        paint.theme.background
    }
}

fn paint_item_icon(
    hdc: HDC,
    paint: &StartPaint<'_>,
    item: &StartItem,
    slot: RECT,
    dpi: u32,
    tile: bool,
) {
    let size = scale_px(if tile { 32 } else { 24 }, dpi);
    let left = if tile {
        slot.left + (slot.right - slot.left - size) / 2
    } else {
        slot.left + scale_px(12, dpi)
    };
    let top = if tile {
        slot.top + scale_px(12, dpi)
    } else {
        slot.top + (slot.bottom - slot.top - size) / 2
    };
    if let Some(handle) = (paint.icon_for)(&item.path) {
        unsafe {
            let _ = DrawIconEx(
                hdc,
                left,
                top,
                HICON(handle as *mut _),
                size,
                size,
                0,
                None,
                DI_NORMAL,
            );
        }
        return;
    }
    let badge = RECT {
        left,
        top,
        right: left + size,
        bottom: top + size,
    };
    fill_round(hdc, &badge, paint.theme.muted, dpi);
    let initial = item.name.chars().next().unwrap_or('?').to_string();
    unsafe {
        SetTextColor(hdc, COLORREF(paint.theme.foreground));
    }
    draw_label(hdc, badge, &initial, true);
}

fn paint_start_mark(hdc: HDC, start: RECT, color: u32, dpi: u32) {
    let size = scale_px(6, dpi);
    let gap = scale_px(2, dpi);
    let block = size * 2 + gap;
    let left = start.left + (start.right - start.left - block) / 2;
    let top = start.top + (start.bottom - start.top - block) / 2;
    for row in 0..2 {
        for col in 0..2 {
            let cell = RECT {
                left: left + col * (size + gap),
                top: top + row * (size + gap),
                right: left + col * (size + gap) + size,
                bottom: top + row * (size + gap) + size,
            };
            fill_round(hdc, &cell, color, dpi);
        }
    }
}

fn paint_task_icon(hdc: HDC, paint: &TaskbarPaint<'_>, window: &TaskWindow, button: RECT) {
    let size = scale_px(20, paint.layout.dpi);
    let left = button.left + scale_px(8, paint.layout.dpi);
    let top = button.top + (button.bottom - button.top - size) / 2;
    if let Some(handle) = (paint.icon_for)(&window.exe) {
        unsafe {
            let _ = DrawIconEx(
                hdc,
                left,
                top,
                HICON(handle as *mut _),
                size,
                size,
                0,
                None,
                DI_NORMAL,
            );
        }
        return;
    }
    let badge = RECT {
        left,
        top,
        right: left + size,
        bottom: top + size,
    };
    fill_round(hdc, &badge, paint.theme.muted, paint.layout.dpi);
    let initial = window.title.chars().next().unwrap_or('?').to_string();
    draw_label(hdc, badge, &initial, true);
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

fn stroke_round(hdc: HDC, rect: &RECT, color: u32, dpi: u32) {
    stroke_round_rect(hdc, rect, color, dpi, 8);
}

fn stroke_round_rect(hdc: HDC, rect: &RECT, color: u32, dpi: u32, radius_px: i32) {
    let radius = scale_px(radius_px, dpi);
    unsafe {
        let brush = GetStockObject(NULL_BRUSH);
        let pen = CreatePen(PS_SOLID, scale_px(1, dpi).max(1), COLORREF(color));
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, pen.into());
        let _ = RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right - 1,
            rect.bottom - 1,
            radius * 2,
            radius * 2,
        );
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(pen.into());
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

fn ui_font(
    dpi: u32,
    size: i32,
    weight: i32,
    face_name: &str,
) -> windows::Win32::Graphics::Gdi::HFONT {
    let face: Vec<u16> = face_name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        CreateFontW(
            -scale_px(size, dpi),
            0,
            0,
            0,
            weight,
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
