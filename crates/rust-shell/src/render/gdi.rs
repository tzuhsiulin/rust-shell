use crate::start_menu::StartItem;
use crate::theme::{rgb, Theme};
use crate::window_list::TaskWindow;
use rust_shell_core::{
    apply_start_acrylic_alpha, apply_taskbar_mica_alpha, client_alpha_counts, make_search_tile_opaque,
    running_pip, scale_px, split_start_browse, start_scene, taskbar_scene, wrap_tile_label, Rect,
    StartFocus, StartView, TaskbarLayout, START_GLYPH_STROKE, START_TILE_ICON, TASKBAR_ICON,
    TASKBAR_START_MARK, TYPE_BODY, TYPE_CAPTION, TYPE_JUMP,
};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AlphaBlend, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetStockObject,
    LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, FF_DONTCARE, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HDC, HGDIOBJ, NULL_BRUSH,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::Ole::{IPicture, OleLoadPicturePath};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DrawIconEx, GetClientRect, GetSystemMetrics, GetWindowTextLengthW,
    SendMessageW, SystemParametersInfoW, DI_NORMAL, HICON, SM_CXBORDER, SPI_GETDESKWALLPAPER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WNDPROC,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitTarget {
    Start,
    TaskView,
    ShowDesktop,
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
    AllApps,
    Back,
    TrayApp(usize),
    TrayOverflow,
    TraySystemPill,
    GroupHeader(usize),
    JumpKey(usize),
    Scrollbar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayGlyph {
    Network,
    Volume,
    Battery,
}

pub struct StartPaint<'a> {
    pub theme: Theme,
    pub dpi: u32,
    pub items: &'a [StartItem],
    pub visible: &'a [usize],
    pub recommended_count: usize,
    pub query: &'a str,
    pub focus: StartFocus,
    pub hover: Option<HitTarget>,
    pub pressed: Option<HitTarget>,
    pub power_open: bool,
    pub all_apps: bool,
    pub scroll: i32,
    pub jump_open: bool,
    pub jump_progress: f32,
    pub scrollbar_visible: bool,
    pub rows: &'a [rust_shell_core::AllAppsRow],
    pub user_name: &'a str,
    pub icon_for: &'a dyn Fn(&std::path::Path) -> Option<isize>,
    pub acrylic: bool,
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
    pub tray: rust_shell_core::TraySpec,
    pub overflow_open: bool,
    pub mica: bool,
}

pub fn paint_desktop(hwnd: HWND, theme: Theme) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        fill(hdc, &rect, theme.background);
        paint_wallpaper(hdc, rect);
        let _ = EndPaint(hwnd, &ps);
    }
}

pub fn paint_taskbar(hwnd: HWND, paint: &TaskbarPaint<'_>) -> Vec<(RECT, HitTarget)> {
    let mut hits = Vec::new();
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let window_hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);
        let buffer = if paint.mica {
            StartBuffer::create(window_hdc, width, height)
        } else {
            None
        };
        let hdc = buffer
            .as_ref()
            .map(|buffer| buffer.memory)
            .unwrap_or(window_hdc);
        fill(hdc, &rect, paint.theme.background);
        let hairline = RECT {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.top + 1,
        };
        fill(hdc, &hairline, hairline_color(paint.theme));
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

        let titles: Vec<&str> = paint
            .windows
            .iter()
            .map(|window| window.title.as_str())
            .collect();
        let scene = taskbar_scene(
            rect.right - rect.left,
            rect.bottom - rect.top,
            paint.layout.dpi,
            &titles,
            paint.tray,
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

        let search = to_win(scene.search);
        let search_fill = if paint.pressed == Some(HitTarget::Search) {
            paint.theme.pressed
        } else if paint.hover == Some(HitTarget::Search) {
            paint.theme.hover
        } else {
            paint.theme.background
        };
        if search_fill != paint.theme.background {
            fill_round(hdc, &search, search_fill, paint.layout.dpi);
        }
        draw_search_glyph(
            hdc,
            search,
            paint.theme.foreground,
            paint.layout.dpi,
            crate::render::stroke::stroke_px(paint.layout.dpi),
        );
        hits.push((search, HitTarget::Search));

        let task_view = to_win(scene.task_view);
        let task_view_fill = if paint.pressed == Some(HitTarget::TaskView) {
            paint.theme.pressed
        } else if paint.hover == Some(HitTarget::TaskView) {
            paint.theme.hover
        } else {
            paint.theme.background
        };
        if task_view_fill != paint.theme.background {
            fill_round(hdc, &task_view, task_view_fill, paint.layout.dpi);
        }
        draw_task_view_glyph(hdc, task_view, paint.theme.foreground, paint.layout.dpi);
        hits.push((task_view, HitTarget::TaskView));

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
            fill_round_radius(
                hdc,
                &to_win(running_pip(*slot, paint.layout.dpi, window.active)),
                if window.active {
                    paint.theme.accent
                } else {
                    paint.theme.subtle
                },
                paint.layout.dpi,
                2,
            );
            hits.push((button, HitTarget::Window(window.hwnd)));
        }

        if scene.tray_overflow.width() > 0 {
            let overflow = to_win(scene.tray_overflow);
            if paint.overflow_open
                || paint.hover == Some(HitTarget::TrayOverflow)
                || paint.pressed == Some(HitTarget::TrayOverflow)
            {
                fill_round(
                    hdc,
                    &overflow,
                    if paint.pressed == Some(HitTarget::TrayOverflow) {
                        paint.theme.pressed
                    } else {
                        paint.theme.hover
                    },
                    paint.layout.dpi,
                );
            }
            draw_overflow_glyph(
                hdc,
                overflow,
                paint.theme.foreground,
                paint.layout.dpi,
                paint.overflow_open,
            );
            hits.push((overflow, HitTarget::TrayOverflow));
        }
        if scene.system_pill.width() > 0 {
            let pill = to_win(scene.system_pill);
            if paint.hover == Some(HitTarget::TraySystemPill)
                || paint.pressed == Some(HitTarget::TraySystemPill)
            {
                fill_round(hdc, &pill, paint.theme.hover, paint.layout.dpi);
            }
            let glyphs = [TrayGlyph::Network, TrayGlyph::Volume, TrayGlyph::Battery];
            for (index, slot) in scene.system_icons.iter().enumerate() {
                if let Some(glyph) = glyphs.get(index) {
                    draw_system_tray_glyph(
                        hdc,
                        to_win(*slot),
                        *glyph,
                        paint.theme.foreground,
                        paint.layout.dpi,
                    );
                }
            }
            hits.push((pill, HitTarget::TraySystemPill));
        }
        let tray_icons = crate::tray::visible_icons();
        for (index, slot) in scene.tray.iter().enumerate() {
            let tray = to_win(*slot);
            let Some(entry) = tray_icons.get(index) else {
                continue;
            };
            if entry.icon == 0 {
                continue;
            }
            let target = HitTarget::TrayApp(index);
            if paint.hover == Some(target.clone()) || paint.pressed == Some(target.clone()) {
                fill_round(hdc, &tray, paint.theme.hover, paint.layout.dpi);
            }
            let _ = DrawIconEx(
                hdc,
                tray.left,
                tray.top,
                HICON(entry.icon as *mut _),
                tray.right - tray.left,
                tray.bottom - tray.top,
                0,
                None,
                DI_NORMAL,
            );
            hits.push((tray, target));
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
        let stack = scale_px(28, paint.layout.dpi);
        let stack_top = clock.top + (clock.bottom - clock.top - stack) / 2;
        let mut time = clock;
        time.top = stack_top;
        time.bottom = stack_top + scale_px(16, paint.layout.dpi);
        draw_label_right(hdc, time, paint.clock);
        SelectObject(hdc, caption.into());
        SetTextColor(hdc, COLORREF(paint.theme.subtle));
        let mut date = clock;
        date.top = time.bottom;
        date.bottom = stack_top + stack;
        draw_label_right(hdc, date, paint.date);
        SelectObject(hdc, font.into());
        SetTextColor(hdc, COLORREF(paint.theme.foreground));
        hits.push((clock, HitTarget::Clock));

        let show_desktop = to_win(scene.show_desktop);
        if paint.hover == Some(HitTarget::ShowDesktop)
            || paint.pressed == Some(HitTarget::ShowDesktop)
        {
            fill(
                hdc,
                &show_desktop,
                if paint.pressed == Some(HitTarget::ShowDesktop) {
                    paint.theme.pressed
                } else {
                    paint.theme.hover
                },
            );
        }
        let peek = RECT {
            left: show_desktop.left,
            top: show_desktop.top + scale_px(8, paint.layout.dpi),
            right: show_desktop.left + 1,
            bottom: show_desktop.bottom - scale_px(8, paint.layout.dpi),
        };
        fill(hdc, &peek, paint.theme.foreground);
        hits.push((show_desktop, HitTarget::ShowDesktop));

        SelectObject(hdc, old);
        let _ = DeleteObject(font.into());
        let _ = DeleteObject(caption.into());
        if let Some(buffer) = buffer {
            buffer.blit_mica(window_hdc, paint.theme);
        }
        let _ = EndPaint(hwnd, &ps);
    }
    hits
}

pub fn paint_start(hwnd: HWND, paint: &StartPaint<'_>) -> Vec<(RECT, HitTarget)> {
    let mut hits = Vec::new();
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let window_hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);
        let buffer = if paint.acrylic {
            StartBuffer::create(window_hdc, width, height)
        } else {
            None
        };
        let hdc = buffer
            .as_ref()
            .map(|buffer| buffer.memory)
            .unwrap_or(window_hdc);
        fill(hdc, &rect, paint.theme.background);
        stroke_round(hdc, &rect, hairline_color(paint.theme), paint.dpi);
        SetBkMode(hdc, TRANSPARENT);

        let searching = !paint.query.trim().is_empty();
        let all_apps = paint.all_apps && !searching;
        let (pinned_count, _, list_count) = if all_apps {
            (0, 0, paint.visible.len())
        } else {
            split_start_browse(paint.visible.len(), searching)
        };
        let recommended_count = if searching || all_apps {
            0
        } else {
            paint.recommended_count
        };
        let scene = start_scene(
            rect.right - rect.left,
            rect.bottom - rect.top,
            paint.dpi,
            StartView {
                pinned_count,
                recommended_count,
                list_count,
                power_open: paint.power_open,
                all_apps,
                scroll: paint.scroll,
                jump_open: paint.jump_open,
                rows: paint.rows.to_vec(),
            },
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
        let tile_label = ui_font(
            paint.dpi,
            TYPE_CAPTION,
            FW_NORMAL.0 as i32,
            "Segoe UI Variable Text",
        );
        let old = SelectObject(hdc, body.into());

        let search = to_win(scene.search);
        fill_round(hdc, &search, paint.theme.muted, paint.dpi);
        stroke_round_rect(hdc, &search, paint.theme.stroke, paint.dpi, 4);
        if paint.focus == StartFocus::Search {
            let underline = RECT {
                left: search.left + scale_px(4, paint.dpi),
                top: search.bottom - scale_px(2, paint.dpi),
                right: search.right - scale_px(4, paint.dpi),
                bottom: search.bottom,
            };
            fill(hdc, &underline, paint.theme.accent);
        }
        draw_search_glyph(
            hdc,
            to_win(scene.search_icon),
            paint.theme.subtle,
            paint.dpi,
            scale_px(START_GLYPH_STROKE, paint.dpi).max(2) as f32,
        );
        if paint.query.trim().is_empty() {
            let mut cue = search;
            cue.left += scale_px(36, paint.dpi);
            SetTextColor(hdc, COLORREF(paint.theme.placeholder));
            draw_label(hdc, cue, "搜尋應用程式", false);
            SetTextColor(hdc, COLORREF(paint.theme.foreground));
        }
        hits.push((search, HitTarget::Search));

        if all_apps {
            let back = to_win(scene.back);
            let back_fill = if paint.pressed.as_ref() == Some(&HitTarget::Back) {
                paint.theme.pressed
            } else if paint.focus == StartFocus::Back
                || paint.hover.as_ref() == Some(&HitTarget::Back)
            {
                paint.theme.hover
            } else {
                paint.theme.muted
            };
            fill_round(hdc, &back, back_fill, paint.dpi);
            draw_back_chevron(hdc, back, paint.theme.foreground, paint.dpi);
            let mut back_label = back;
            back_label.left += scale_px(20, paint.dpi);
            SetTextColor(hdc, COLORREF(paint.theme.foreground));
            draw_label(hdc, back_label, "返回", false);
            hits.push((back, HitTarget::Back));
            SelectObject(hdc, body.into());
            SetTextColor(hdc, COLORREF(paint.theme.foreground));
            if paint.jump_open {
                let jump_font = ui_font(
                    paint.dpi,
                    TYPE_JUMP,
                    FW_NORMAL.0 as i32,
                    "Microsoft JhengHei UI",
                );
                let jump_latin_strong = ui_font(
                    paint.dpi,
                    TYPE_JUMP,
                    FW_SEMIBOLD.0 as i32,
                    "Segoe UI Semibold",
                );
                let jump_zhuyin_strong = ui_font(
                    paint.dpi,
                    TYPE_JUMP,
                    FW_BOLD.0 as i32,
                    "Microsoft JhengHei UI",
                );
                SelectObject(hdc, jump_font.into());
                let progress = paint.jump_progress.clamp(0.0, 1.0);
                let panel = scale_rect_center(to_win(scene.jump_panel), 0.96 + 0.04 * progress);
                fill_round_radius(hdc, &panel, paint.theme.muted, paint.dpi, 8);
                stroke_round_rect(hdc, &panel, hairline_color(paint.theme), paint.dpi, 8);
                let keys =
                    rust_shell_core::jump_keys(&rust_shell_core::all_apps_groups(paint.rows));
                let present_groups = rust_shell_core::all_apps_groups(paint.rows);
                if scene.jump_divider.height() > 0 {
                    fill(
                        hdc,
                        &scale_rect_center(to_win(scene.jump_divider), 0.96 + 0.04 * progress),
                        hairline_color(paint.theme),
                    );
                }
                for (index, slot) in scene.jump_keys.iter().enumerate() {
                    let key = scale_rect_center(to_win(*slot), 0.96 + 0.04 * progress);
                    let present = keys
                        .get(index)
                        .map(|group| present_groups.contains(group))
                        .unwrap_or(false);
                    let focused = paint.focus == StartFocus::JumpKey(index);
                    if present
                        && (focused
                            || paint.hover == Some(HitTarget::JumpKey(index))
                            || paint.pressed == Some(HitTarget::JumpKey(index)))
                    {
                        fill_round(
                            hdc,
                            &key,
                            if paint.pressed == Some(HitTarget::JumpKey(index)) {
                                paint.theme.pressed
                            } else {
                                paint.theme.hover
                            },
                            paint.dpi,
                        );
                    }
                    let latin_key = keys.get(index).is_some_and(|group| {
                        matches!(
                            group,
                            rust_shell_core::AllAppsGroup::Latin(_)
                                | rust_shell_core::AllAppsGroup::Other
                        )
                    });
                    SelectObject(
                        hdc,
                        if present && latin_key {
                            jump_latin_strong.into()
                        } else if present {
                            jump_zhuyin_strong.into()
                        } else {
                            jump_font.into()
                        },
                    );
                    let color = if present {
                        mix(
                            paint.theme.muted,
                            paint.theme.foreground,
                            rust_shell_core::JUMP_ENABLED_ALPHA,
                        )
                    } else {
                        mix(
                            paint.theme.muted,
                            paint.theme.foreground,
                            rust_shell_core::JUMP_EMPTY_ALPHA,
                        )
                    };
                    SetTextColor(
                        hdc,
                        COLORREF(mix(paint.theme.muted, color, (progress * 255.0) as u32)),
                    );
                    if let Some(group) = keys.get(index) {
                        draw_label(hdc, key, &group.label(), true);
                    }
                    if present {
                        hits.push((key, HitTarget::JumpKey(index)));
                    }
                }
                SelectObject(hdc, body.into());
                let _ = DeleteObject(jump_font.into());
                let _ = DeleteObject(jump_latin_strong.into());
                let _ = DeleteObject(jump_zhuyin_strong.into());
            } else {
                let mut header_index = 0usize;
                let mut item_index = 0usize;
                for row in paint.rows {
                    match row {
                        rust_shell_core::AllAppsRow::Header(group) => {
                            if let Some(slot) = scene.groups.get(header_index) {
                                if slot.bottom >= scene.search.bottom
                                    && slot.top <= scene.footer.top
                                {
                                    let header = to_win(*slot);
                                    if paint.hover == Some(HitTarget::GroupHeader(header_index))
                                        || paint.pressed
                                            == Some(HitTarget::GroupHeader(header_index))
                                    {
                                        fill_round(hdc, &header, paint.theme.hover, paint.dpi);
                                    }
                                    SelectObject(hdc, caption.into());
                                    SetTextColor(hdc, COLORREF(paint.theme.subtle));
                                    let mut label = header;
                                    label.left += scale_px(8, paint.dpi);
                                    draw_label(hdc, label, &group.label(), false);
                                    hits.push((header, HitTarget::GroupHeader(header_index)));
                                }
                            }
                            header_index += 1;
                        }
                        rust_shell_core::AllAppsRow::App(visible_index) => {
                            if let Some(slot) = scene.items.get(item_index) {
                                if slot.bottom >= scene.search.bottom
                                    && slot.top <= scene.footer.top
                                {
                                    paint_start_row(
                                        hdc,
                                        paint,
                                        &mut hits,
                                        *slot,
                                        *visible_index,
                                        paint.dpi,
                                    );
                                }
                            }
                            item_index += 1;
                        }
                    }
                }
                let scrollbar_hover = paint.hover == Some(HitTarget::Scrollbar)
                    || paint.pressed == Some(HitTarget::Scrollbar);
                if scene.scrollbar_thumb.height() > 0 {
                    hits.push((to_win(scene.scrollbar_track), HitTarget::Scrollbar));
                    if paint.scrollbar_visible || scrollbar_hover {
                        let mut thumb = to_win(scene.scrollbar_thumb);
                        let width = scale_px(if scrollbar_hover { 6 } else { 2 }, paint.dpi).max(2);
                        thumb.left = thumb.right - width;
                        if scrollbar_hover {
                            fill_round(
                                hdc,
                                &thumb,
                                mix(paint.theme.background, paint.theme.subtle, 96),
                                paint.dpi,
                            );
                        } else {
                            fill(
                                hdc,
                                &thumb,
                                mix(paint.theme.background, paint.theme.subtle, 96),
                            );
                        }
                    }
                }
            }
        }

        if !searching && !all_apps && !scene.pinned.is_empty() {
            SelectObject(hdc, caption.into());
            SetTextColor(hdc, COLORREF(paint.theme.subtle));
            draw_label(hdc, to_win(scene.pinned_label), "已釘選", false);
            SelectObject(hdc, tile_label.into());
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
                label.left += scale_px(4, paint.dpi);
                label.right -= scale_px(4, paint.dpi);
                label.top = tile.top
                    + scale_px(8, paint.dpi)
                    + scale_px(START_TILE_ICON, paint.dpi)
                    + scale_px(4, paint.dpi);
                label.bottom = tile.bottom - scale_px(4, paint.dpi);
                draw_tile_label(hdc, label, &item.name);
                hits.push((tile, target));
            }
        }

        if !all_apps && !scene.recommended.is_empty() {
            SelectObject(hdc, caption.into());
            SetTextColor(hdc, COLORREF(paint.theme.subtle));
            draw_label(hdc, to_win(scene.recommended_label), "推薦", false);
            SelectObject(hdc, body.into());
            SetTextColor(hdc, COLORREF(paint.theme.foreground));
            for (rec_index, slot) in scene.recommended.iter().enumerate() {
                let visible_index = pinned_count + rec_index;
                paint_start_row_aligned(
                    hdc,
                    paint,
                    &mut hits,
                    *slot,
                    visible_index,
                    paint.dpi,
                    true,
                );
            }
        }

        if !all_apps && scene.all_apps.height() > 0 {
            let button = to_win(scene.all_apps);
            fill_round(
                hdc,
                &button,
                row_fill(paint, StartFocus::AllApps, &HitTarget::AllApps),
                paint.dpi,
            );
            SetTextColor(hdc, COLORREF(paint.theme.foreground));
            let mut label = button;
            label.left += scale_px(12, paint.dpi);
            label.right -= scale_px(20, paint.dpi);
            draw_label(hdc, label, "所有應用程式", false);
            draw_forward_chevron(hdc, button, paint.theme.foreground, paint.dpi);
            hits.push((button, HitTarget::AllApps));
        }

        if !all_apps && !scene.items.is_empty() {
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
                let visible_index = pinned_count + scene.recommended.len() + list_index;
                paint_start_row(hdc, paint, &mut hits, *slot, visible_index, paint.dpi);
            }
        }

        let footer = to_win(scene.footer);
        fill(hdc, &footer, paint.theme.footer);
        let footer_line = RECT {
            left: 0,
            top: to_win(scene.footer).top,
            right: rect.right,
            bottom: to_win(scene.footer).top + 1,
        };
        fill(hdc, &footer_line, paint.theme.stroke);
        let user = to_win(scene.user);
        let user_fill = if paint.pressed.as_ref() == Some(&HitTarget::User) {
            paint.theme.pressed
        } else if paint.focus == StartFocus::User || paint.hover.as_ref() == Some(&HitTarget::User)
        {
            paint.theme.hover
        } else {
            paint.theme.footer
        };
        fill_round(hdc, &user, user_fill, paint.dpi);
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
        let power_fill = if paint.pressed.as_ref() == Some(&HitTarget::Power) {
            paint.theme.pressed
        } else if paint.focus == StartFocus::Power
            || paint.hover.as_ref() == Some(&HitTarget::Power)
            || paint.power_open
        {
            paint.theme.hover
        } else {
            paint.theme.footer
        };
        fill_round(hdc, &power, power_fill, paint.dpi);
        draw_power_glyph(hdc, power, paint.theme.foreground, paint.dpi);
        hits.push((power, HitTarget::Power));

        if paint.power_open {
            let menu = to_win(scene.power_menu);
            fill_round(hdc, &menu, paint.theme.background, paint.dpi);
            stroke_round_rect(hdc, &menu, hairline_color(paint.theme), paint.dpi, 8);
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
        let _ = DeleteObject(tile_label.into());
        if let Some(buffer) = buffer {
            buffer.blit_acrylic(window_hdc, paint.theme);
        }
        let _ = EndPaint(hwnd, &ps);
    }
    hits
}

fn paint_start_row(
    hdc: HDC,
    paint: &StartPaint<'_>,
    hits: &mut Vec<(RECT, HitTarget)>,
    slot: Rect,
    visible_index: usize,
    dpi: u32,
) {
    paint_start_row_aligned(hdc, paint, hits, slot, visible_index, dpi, false);
}

fn paint_start_row_aligned(
    hdc: HDC,
    paint: &StartPaint<'_>,
    hits: &mut Vec<(RECT, HitTarget)>,
    slot: Rect,
    visible_index: usize,
    dpi: u32,
    align_pinned: bool,
) {
    let Some(item_index) = paint.visible.get(visible_index) else {
        return;
    };
    let Some(item) = paint.items.get(*item_index) else {
        return;
    };
    let row = to_win(slot);
    let target = HitTarget::StartItem(*item_index);
    fill_round(
        hdc,
        &row,
        row_fill(paint, StartFocus::Item(visible_index), &target),
        dpi,
    );
    paint_item_icon_ex(hdc, paint, item, row, dpi, false, align_pinned);
    let mut label = row;
    label.left += if align_pinned {
        (scale_px(96, dpi) - scale_px(START_TILE_ICON, dpi)) / 2
            + scale_px(24, dpi)
            + scale_px(8, dpi)
    } else {
        scale_px(44, dpi)
    };
    unsafe {
        SetTextColor(hdc, COLORREF(paint.theme.foreground));
    }
    draw_label(hdc, label, &item.name, false);
    hits.push((row, target));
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
    paint_item_icon_ex(hdc, paint, item, slot, dpi, tile, false);
}

fn paint_item_icon_ex(
    hdc: HDC,
    paint: &StartPaint<'_>,
    item: &StartItem,
    slot: RECT,
    dpi: u32,
    tile: bool,
    align_pinned: bool,
) {
    let size = scale_px(if tile { START_TILE_ICON } else { 24 }, dpi);
    let left = if tile {
        slot.left + (slot.right - slot.left - size) / 2
    } else if align_pinned {
        slot.left + (scale_px(96, dpi) - scale_px(START_TILE_ICON, dpi)) / 2
    } else {
        slot.left + scale_px(12, dpi)
    };
    let top = if tile {
        slot.top + scale_px(8, dpi)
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
    let block = scale_px(TASKBAR_START_MARK, dpi);
    let gap = scale_px(2, dpi);
    let size = (block - gap) / 2;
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
            fill_round_radius(hdc, &cell, color, dpi, 2);
        }
    }
}

fn paint_task_icon(hdc: HDC, paint: &TaskbarPaint<'_>, window: &TaskWindow, button: RECT) {
    let size = scale_px(TASKBAR_ICON, paint.layout.dpi);
    let left = button.left + (button.right - button.left - size) / 2;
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

fn draw_back_chevron(hdc: HDC, rect: RECT, color: u32, dpi: u32) {
    let stroke = scale_px(START_GLYPH_STROKE, dpi).max(2);
    let cx = rect.left + scale_px(12, dpi);
    let cy = (rect.top + rect.bottom) / 2;
    let arm = scale_px(5, dpi);
    unsafe {
        let pen = CreatePen(PS_SOLID, stroke, COLORREF(color));
        let old = SelectObject(hdc, pen.into());
        let _ = MoveToEx(hdc, cx + arm / 2, cy - arm, None);
        let _ = LineTo(hdc, cx - arm / 2, cy);
        let _ = LineTo(hdc, cx + arm / 2, cy + arm);
        SelectObject(hdc, old);
        let _ = DeleteObject(pen.into());
    }
}

fn draw_forward_chevron(hdc: HDC, rect: RECT, color: u32, dpi: u32) {
    let stroke = scale_px(START_GLYPH_STROKE, dpi).max(2);
    let cx = rect.right - scale_px(14, dpi);
    let cy = (rect.top + rect.bottom) / 2;
    let arm = scale_px(5, dpi);
    unsafe {
        let pen = CreatePen(PS_SOLID, stroke, COLORREF(color));
        let old = SelectObject(hdc, pen.into());
        let _ = MoveToEx(hdc, cx - arm / 2, cy - arm, None);
        let _ = LineTo(hdc, cx + arm / 2, cy);
        let _ = LineTo(hdc, cx - arm / 2, cy + arm);
        SelectObject(hdc, old);
        let _ = DeleteObject(pen.into());
    }
}

fn draw_search_glyph(hdc: HDC, rect: RECT, color: u32, dpi: u32, stroke: f32) {
    let cx = ((rect.left + rect.right) / 2 - scale_px(1, dpi)) as f32;
    let cy = ((rect.top + rect.bottom) / 2 - scale_px(1, dpi)) as f32;
    let radius = scale_px(6, dpi) as f32;
    crate::render::stroke::ellipse(hdc, cx, cy, radius, stroke, color);
    crate::render::stroke::line(
        hdc,
        cx + radius - stroke,
        cy + radius - stroke,
        cx + radius + scale_px(4, dpi) as f32,
        cy + radius + scale_px(4, dpi) as f32,
        stroke,
        color,
    );
}

fn draw_task_view_glyph(hdc: HDC, rect: RECT, color: u32, dpi: u32) {
    let stroke = crate::render::stroke::stroke_px(dpi);
    let cx = (rect.left + rect.right) / 2;
    let cy = (rect.top + rect.bottom) / 2;
    let w = scale_px(12, dpi);
    let h = scale_px(10, dpi);
    let shift = scale_px(3, dpi);
    let radius = scale_px(2, dpi) as f32;
    crate::render::stroke::round_rect(
        hdc,
        RECT {
            left: cx - w / 2 - shift,
            top: cy - h / 2 - shift,
            right: cx + w / 2 - shift,
            bottom: cy + h / 2 - shift,
        },
        radius,
        stroke,
        color,
    );
    crate::render::stroke::round_rect(
        hdc,
        RECT {
            left: cx - w / 2 + shift,
            top: cy - h / 2 + shift,
            right: cx + w / 2 + shift,
            bottom: cy + h / 2 + shift,
        },
        radius,
        stroke,
        color,
    );
}

fn draw_overflow_glyph(hdc: HDC, rect: RECT, color: u32, dpi: u32, open: bool) {
    let stroke = crate::render::stroke::stroke_px(dpi);
    let cx = ((rect.left + rect.right) / 2) as f32;
    let cy = ((rect.top + rect.bottom) / 2) as f32;
    let arm = scale_px(6, dpi) as f32;
    if open {
        crate::render::stroke::polyline(
            hdc,
            &[
                (cx - arm, cy - arm / 2.0),
                (cx, cy + arm / 2.0),
                (cx + arm, cy - arm / 2.0),
            ],
            stroke,
            color,
        );
    } else {
        crate::render::stroke::polyline(
            hdc,
            &[
                (cx - arm, cy + arm / 2.0),
                (cx, cy - arm / 2.0),
                (cx + arm, cy + arm / 2.0),
            ],
            stroke,
            color,
        );
    }
}

fn draw_system_tray_glyph(hdc: HDC, rect: RECT, glyph: TrayGlyph, color: u32, dpi: u32) {
    match glyph {
        TrayGlyph::Network => draw_network_glyph(hdc, rect, color, dpi),
        TrayGlyph::Volume => draw_volume_glyph(hdc, rect, color, dpi),
        TrayGlyph::Battery => draw_battery_glyph(hdc, rect, color, dpi),
    }
}

fn draw_network_glyph(hdc: HDC, rect: RECT, color: u32, dpi: u32) {
    let glyph = rust_shell_core::wifi_glyph(
        rect.left as f32,
        rect.top as f32,
        rect.right as f32,
        rect.bottom as f32,
        dpi,
    );
    for radius in glyph.radii {
        crate::render::stroke::arc(
            hdc,
            (glyph.cx, glyph.cy),
            radius,
            glyph.sweep,
            glyph.stroke,
            color,
        );
    }
    crate::render::stroke::fill_circle(hdc, glyph.cx, glyph.dot_cy, glyph.dot, color);
}

fn draw_volume_glyph(hdc: HDC, rect: RECT, color: u32, dpi: u32) {
    let glyph = rust_shell_core::volume_glyph(
        rect.left as f32,
        rect.top as f32,
        rect.right as f32,
        rect.bottom as f32,
        dpi,
        rust_shell_core::volume_wave_count(100, false),
    );
    crate::render::stroke::polyline(hdc, &glyph.speaker, glyph.stroke, color);
    for radius in glyph.radii.iter().take(glyph.waves) {
        crate::render::stroke::arc(hdc, glyph.origin, *radius, glyph.sweep, glyph.stroke, color);
    }
}

fn battery_fill_color(color: u32) -> u32 {
    let red = color & 255;
    let green = (color >> 8) & 255;
    let blue = (color >> 16) & 255;
    if red < 80 && green < 80 && blue < 80 {
        0x006E6E6E
    } else {
        color
    }
}

fn draw_battery_glyph(hdc: HDC, rect: RECT, color: u32, dpi: u32) {
    let glyph = rust_shell_core::battery_glyph(
        rect.left as f32,
        rect.top as f32,
        rect.right as f32,
        rect.bottom as f32,
        dpi,
        crate::tray_status::battery_level(),
    );
    crate::render::stroke::round_rect_f(hdc, glyph.body, glyph.radius, glyph.stroke, color);
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    if glyph.fill.2 > glyph.fill.0 + 0.5 {
        crate::render::stroke::fill_round_rect_f(
            hdc,
            glyph.fill,
            0.45 * scale,
            battery_fill_color(color),
        );
    }
    crate::render::stroke::fill_round_rect_f(hdc, glyph.nub, 0.4 * scale, color);
}

fn draw_power_glyph(hdc: HDC, rect: RECT, color: u32, dpi: u32) {
    let inset = scale_px(10, dpi);
    let glyph = RECT {
        left: rect.left + inset,
        top: rect.top + inset,
        right: rect.right - inset,
        bottom: rect.bottom - inset,
    };
    let _ = crate::render::fluent_glyphs::draw_fluent_glyph(
        hdc,
        glyph,
        crate::render::fluent_glyphs::GLYPH_POWER,
        color,
        dpi,
    );
}

fn hairline_color(theme: Theme) -> u32 {
    mix(theme.background, theme.subtle, 48)
}

fn mix(base: u32, over: u32, alpha: u32) -> u32 {
    let blend = |shift: u32| {
        let b = (base >> shift) & 255;
        let o = (over >> shift) & 255;
        ((b * (255 - alpha) + o * alpha) / 255) & 255
    };
    blend(0) | (blend(8) << 8) | (blend(16) << 16)
}

fn desktop_wallpaper_path() -> Option<Vec<u16>> {
    let mut path = vec![0u16; 260];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            path.len() as u32,
            Some(path.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_err() || path[0] == 0 {
        None
    } else {
        Some(path)
    }
}

fn paint_wallpaper(hdc: HDC, rect: RECT) {
    let Some(path) = desktop_wallpaper_path() else {
        return;
    };
    unsafe {
        let mut raw = std::ptr::null_mut();
        if OleLoadPicturePath(
            PCWSTR(path.as_ptr()),
            None::<&windows::core::IUnknown>,
            None,
            0,
            &IPicture::IID,
            &mut raw,
        )
        .is_err()
            || raw.is_null()
        {
            return;
        }
        let picture = IPicture::from_raw(raw);
        let width = picture.Width().unwrap_or(0);
        let height = picture.Height().unwrap_or(0);
        if width <= 0 || height <= 0 {
            return;
        }
        let _ = picture.Render(
            hdc,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            0,
            height,
            width,
            -height,
            std::ptr::null(),
        );
    }
}

fn fill(hdc: HDC, rect: &RECT, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(color));
        FillRect(hdc, rect, brush);
        let _ = DeleteObject(brush.into());
    }
}

struct StartBuffer {
    memory: HDC,
    bitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl StartBuffer {
    fn create(hdc: HDC, width: i32, height: i32) -> Option<Self> {
        unsafe {
            let memory = CreateCompatibleDC(Some(hdc));
            if memory.is_invalid() {
                return None;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap =
                match CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                    Ok(bitmap) if !bits.is_null() => bitmap,
                    _ => {
                        let _ = DeleteDC(memory);
                        return None;
                    }
                };
            let old = SelectObject(memory, bitmap.into());
            Some(Self {
                memory,
                bitmap,
                old,
                bits: bits.cast(),
                width,
                height,
            })
        }
    }

    fn blit_acrylic(&self, hdc: HDC, theme: Theme) {
        self.apply_alpha(theme);
        self.blend_to(hdc);
    }

    fn blit_mica(&self, hdc: HDC, theme: Theme) {
        let count = (self.width * self.height) as usize;
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, count * 4) };
        apply_taskbar_mica_alpha(pixels, theme.background);
        let (zero, translucent, opaque) = client_alpha_counts(pixels);
        eprintln!(
            "taskbar_backdrop client_alpha zero={zero} translucent={translucent} opaque={opaque} width={} height={}",
            self.width, self.height
        );
        self.blend_to(hdc);
    }

    fn blend_to(&self, hdc: HDC) {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let blended = AlphaBlend(
                hdc,
                0,
                0,
                self.width,
                self.height,
                self.memory,
                0,
                0,
                self.width,
                self.height,
                blend,
            );
            if !blended.as_bool() {
                let _ = BitBlt(
                    hdc,
                    0,
                    0,
                    self.width,
                    self.height,
                    Some(self.memory),
                    0,
                    0,
                    SRCCOPY,
                );
            }
            SelectObject(self.memory, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.memory);
        }
    }

    fn apply_alpha(&self, theme: Theme) {
        let count = (self.width * self.height) as usize;
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, count * 4) };
        apply_start_acrylic_alpha(pixels, theme.background, theme.footer);
        let (zero, translucent, opaque) = client_alpha_counts(pixels);
        eprintln!(
            "start_backdrop client_alpha zero={zero} translucent={translucent} opaque={opaque} width={} height={}",
            self.width, self.height
        );
    }

    fn blit_opaque(&self, hdc: HDC) {
        let count = (self.width * self.height) as usize;
        let pixels = unsafe { std::slice::from_raw_parts_mut(self.bits, count * 4) };
        make_search_tile_opaque(pixels);
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let blended = AlphaBlend(
                hdc,
                0,
                0,
                self.width,
                self.height,
                self.memory,
                0,
                0,
                self.width,
                self.height,
                blend,
            );
            if !blended.as_bool() {
                let _ = BitBlt(
                    hdc,
                    0,
                    0,
                    self.width,
                    self.height,
                    Some(self.memory),
                    0,
                    0,
                    SRCCOPY,
                );
            }
            SelectObject(self.memory, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.memory);
        }
    }
}

pub fn paint_search_edit(hwnd: HWND, original_proc: isize, show_placeholder: bool) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let window_hdc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);
        if let Some(buffer) = StartBuffer::create(window_hdc, width, height) {
            fill(buffer.memory, &rect, Theme::flyout().muted);
            if original_proc != 0 {
                let proc: WNDPROC = std::mem::transmute(original_proc);
                let _ = CallWindowProcW(
                    proc,
                    hwnd,
                    0x0318,
                    WPARAM(buffer.memory.0 as usize),
                    LPARAM(4),
                );
            }
            if show_placeholder && GetWindowTextLengthW(hwnd) == 0 {
                draw_search_placeholder(buffer.memory, hwnd, rect);
            }
            buffer.blit_opaque(window_hdc);
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn draw_search_placeholder(hdc: HDC, hwnd: HWND, mut rect: RECT) {
    unsafe {
        let margins = SendMessageW(hwnd, 0x00D4, Some(WPARAM(0)), Some(LPARAM(0))).0 as u32;
        let left_margin = (margins & 0xFFFF) as i32;
        let caret_w = GetSystemMetrics(SM_CXBORDER).max(1);
        rect.left += left_margin + caret_w;
        let theme = Theme::flyout();
        let font = SendMessageW(hwnd, 0x0031, Some(WPARAM(0)), Some(LPARAM(0)));
        let old = if font.0 == 0 {
            HGDIOBJ::default()
        } else {
            SelectObject(hdc, HGDIOBJ(font.0 as *mut _))
        };
        let _ = SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(theme.placeholder));
        let mut cue: Vec<u16> = "搜尋應用程式".encode_utf16().collect();
        let _ = DrawTextW(
            hdc,
            &mut cue,
            &mut rect,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        if font.0 != 0 {
            SelectObject(hdc, old);
        }
    }
}

fn stroke_round(hdc: HDC, rect: &RECT, color: u32, dpi: u32) {
    stroke_round_rect(hdc, rect, color, dpi, 8);
}

fn stroke_round_rect(hdc: HDC, rect: &RECT, color: u32, dpi: u32, radius_px: i32) {
    stroke_round_rect_width(hdc, rect, color, dpi, radius_px, 1);
}

fn stroke_round_rect_width(
    hdc: HDC,
    rect: &RECT,
    color: u32,
    dpi: u32,
    radius_px: i32,
    stroke_px: i32,
) {
    let radius = scale_px(radius_px, dpi);
    unsafe {
        let brush = GetStockObject(NULL_BRUSH);
        let pen = CreatePen(PS_SOLID, scale_px(stroke_px, dpi).max(1), COLORREF(color));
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

fn scale_rect_center(rect: RECT, scale: f32) -> RECT {
    let cx = (rect.left + rect.right) as f32 / 2.0;
    let cy = (rect.top + rect.bottom) as f32 / 2.0;
    let hw = (rect.right - rect.left) as f32 * scale / 2.0;
    let hh = (rect.bottom - rect.top) as f32 * scale / 2.0;
    RECT {
        left: (cx - hw).round() as i32,
        top: (cy - hh).round() as i32,
        right: (cx + hw).round() as i32,
        bottom: (cy + hh).round() as i32,
    }
}

fn fill_round_radius(hdc: HDC, rect: &RECT, color: u32, dpi: u32, radius_px: i32) {
    let radius = scale_px(radius_px, dpi);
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

fn fill_round(hdc: HDC, rect: &RECT, color: u32, dpi: u32) {
    fill_round_radius(hdc, rect, color, dpi, 4);
}

fn draw_tile_label(hdc: HDC, rect: RECT, text: &str) {
    let width = (rect.right - rect.left).max(1);
    let (first, second) = wrap_tile_label(text, width, |value| text_width(hdc, value));
    let line_h = ((rect.bottom - rect.top) / 2).max(12);
    let mut line1 = rect;
    line1.bottom = rect.top + line_h;
    draw_label(hdc, line1, &first, true);
    if let Some(rest) = second {
        let mut line2 = rect;
        line2.top = line1.bottom;
        draw_label(hdc, line2, &rest, true);
    }
}

fn text_width(hdc: HDC, text: &str) -> i32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut size = windows::Win32::Foundation::SIZE::default();
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::GetTextExtentPoint32W(hdc, &wide, &mut size);
    }
    size.cx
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

fn draw_label_right(hdc: HDC, mut rect: RECT, text: &str) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        DrawTextW(
            hdc,
            &mut wide,
            &mut rect,
            windows::Win32::Graphics::Gdi::DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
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
