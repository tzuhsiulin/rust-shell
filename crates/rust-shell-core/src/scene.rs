//! Layout of the taskbar controls. GDI and the host preview share this math.

use crate::layout::{scale_px, TaskbarLayout};
use crate::tokens::{
    ACTIVE_PIP_HEIGHT, ACTIVE_PIP_WIDTH, RUNNING_PIP_WIDTH, TASKBAR_BUTTON, TASKBAR_CLOCK_PAD,
    TASKBAR_CLOCK_WIDTH, TASKBAR_SHOW_DESKTOP,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(self) -> i32 {
        self.right - self.left
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskbarScene {
    pub start: Rect,
    pub search: Rect,
    pub task_view: Rect,
    pub windows: Vec<Rect>,
    pub clock: Rect,
    pub show_desktop: Rect,
    pub tray: Vec<Rect>,
    pub system_pill: Rect,
    pub system_icons: Vec<Rect>,
    pub tray_overflow: Rect,
    pub overflow: usize,
}

/// Visible notification-area slots. Empty specs collapse to zero width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TraySpec {
    pub apps: usize,
    pub system: usize,
    pub overflow: bool,
}

pub const TRAY_VISIBLE_APPS: usize = 6;
pub const TRAY_SYSTEM_ICONS: usize = 3;
pub const TRAY_SYSTEM_ICON: i32 = 16;

impl TraySpec {
    pub fn live(app_count: usize) -> Self {
        let hidden = app_count.saturating_sub(TRAY_VISIBLE_APPS);
        Self {
            apps: app_count.min(TRAY_VISIBLE_APPS),
            system: TRAY_SYSTEM_ICONS,
            overflow: hidden > 0,
        }
    }

    pub fn preview() -> Self {
        Self {
            apps: 0,
            system: TRAY_SYSTEM_ICONS,
            overflow: true,
        }
    }

    pub fn slot_count(self) -> usize {
        self.apps + self.system + usize::from(self.overflow)
    }
}

pub fn taskbar_button_width(_title: &str, dpi: u32) -> i32 {
    scale_px(TASKBAR_BUTTON, dpi)
}

pub fn start_popup_left(taskbar_width: i32, start: Rect, popup_width: i32, pad: i32) -> i32 {
    let center = (start.left + start.right) / 2;
    let mut left = center - popup_width / 2;
    if left < pad {
        left = pad;
    }
    if left + popup_width > taskbar_width - pad {
        left = (taskbar_width - pad - popup_width).max(pad);
    }
    left
}

pub fn taskbar_scene(
    width: i32,
    height: i32,
    dpi: u32,
    titles: &[&str],
    tray: TraySpec,
) -> TaskbarScene {
    let layout = TaskbarLayout::for_dpi(dpi);
    let y = (height - layout.button) / 2;
    let button = layout.button;
    let clock_pad = scale_px(TASKBAR_CLOCK_PAD, dpi);
    let show_desktop = Rect {
        left: width - scale_px(TASKBAR_SHOW_DESKTOP, dpi),
        top: 0,
        right: width,
        bottom: height,
    };
    let clock = Rect {
        left: show_desktop.left - clock_pad - scale_px(TASKBAR_CLOCK_WIDTH, dpi),
        top: y,
        right: show_desktop.left - clock_pad,
        bottom: y + layout.button,
    };
    let tray_size = scale_px(24, dpi);
    let tray_gap = scale_px(4, dpi);
    let mut tray_slots = Vec::new();
    let mut tray_overflow = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let mut system_pill = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let mut system_icons = Vec::new();
    let mut tray_left = clock.left - layout.gap;
    if tray.system > 0 {
        let icon = scale_px(TRAY_SYSTEM_ICON, dpi);
        let pad = scale_px(8, dpi);
        let gap = scale_px(8, dpi);
        let pill_w = pad * 2 + tray.system as i32 * icon + (tray.system as i32 - 1).max(0) * gap;
        let pill_h = scale_px(32, dpi);
        tray_left -= pill_w;
        if tray_left >= layout.padding {
            system_pill = Rect {
                left: tray_left,
                top: y + (layout.button - pill_h) / 2,
                right: tray_left + pill_w,
                bottom: y + (layout.button - pill_h) / 2 + pill_h,
            };
            for index in 0..tray.system {
                let left = system_pill.left + pad + index as i32 * (icon + gap);
                let top = system_pill.top + (system_pill.height() - icon) / 2;
                system_icons.push(Rect {
                    left,
                    top,
                    right: left + icon,
                    bottom: top + icon,
                });
            }
            tray_left -= tray_gap;
        }
    }
    for _ in 0..tray.apps {
        tray_left -= tray_size;
        if tray_left < layout.padding {
            break;
        }
        tray_slots.push(Rect {
            left: tray_left,
            top: y + (layout.button - tray_size) / 2,
            right: tray_left + tray_size,
            bottom: y + (layout.button - tray_size) / 2 + tray_size,
        });
        tray_left -= tray_gap;
    }
    tray_slots.reverse();
    if tray.overflow {
        tray_left -= tray_size;
        if tray_left >= layout.padding {
            tray_overflow = Rect {
                left: tray_left,
                top: y + (layout.button - tray_size) / 2,
                right: tray_left + tray_size,
                bottom: y + (layout.button - tray_size) / 2 + tray_size,
            };
        }
    }
    let windows_right = if tray_overflow.width() > 0 {
        tray_overflow.left - layout.gap
    } else if let Some(first) = tray_slots.first() {
        first.left - layout.gap
    } else if system_pill.width() > 0 {
        system_pill.left - layout.gap
    } else {
        clock.left - layout.gap
    };
    let mut visible = 0usize;
    let mut group_w = button + layout.gap + button + layout.gap + button;
    for title in titles {
        let next = group_w + layout.gap + taskbar_button_width(title, dpi);
        if layout.padding + next > windows_right {
            break;
        }
        group_w = next;
        visible += 1;
    }
    let mut group_left = (width - group_w) / 2;
    if group_left + group_w > windows_right {
        group_left = windows_right - group_w;
    }
    if group_left < layout.padding {
        group_left = layout.padding;
    }
    let start = Rect {
        left: group_left,
        top: y,
        right: group_left + button,
        bottom: y + layout.button,
    };
    let search = Rect {
        left: start.right + layout.gap,
        top: y,
        right: start.right + layout.gap + button,
        bottom: y + layout.button,
    };
    let task_view = Rect {
        left: search.right + layout.gap,
        top: y,
        right: search.right + layout.gap + button,
        bottom: y + layout.button,
    };
    let mut windows = Vec::new();
    let mut x = task_view.right + layout.gap;
    for title in titles.iter().take(visible) {
        let button_w = taskbar_button_width(title, dpi);
        windows.push(Rect {
            left: x,
            top: y,
            right: x + button_w,
            bottom: y + layout.button,
        });
        x += button_w + layout.gap;
    }
    TaskbarScene {
        start,
        search,
        task_view,
        overflow: titles.len().saturating_sub(windows.len()),
        windows,
        clock,
        show_desktop,
        tray: tray_slots,
        system_pill,
        system_icons,
        tray_overflow,
    }
}

pub fn tray_overflow_panel(
    anchor: Rect,
    hidden: usize,
    dpi: u32,
    bounds_right: i32,
) -> (Rect, Vec<Rect>) {
    let slot = scale_px(32, dpi);
    let pad = scale_px(8, dpi);
    let gap = scale_px(4, dpi);
    let cols = hidden.clamp(1, 4) as i32;
    let rows = ((hidden as i32) + cols - 1) / cols;
    let width = pad * 2 + cols * slot + (cols - 1).max(0) * gap;
    let height = pad * 2 + rows.max(1) * slot + (rows - 1).max(0) * gap;
    let center = (anchor.left + anchor.right) / 2;
    let mut left = center - width / 2;
    if left < 0 {
        left = 0;
    }
    if bounds_right > 0 && left + width > bounds_right {
        left = (bounds_right - width).max(0);
    }
    let panel = Rect {
        left,
        top: anchor.top - height - scale_px(8, dpi),
        right: left + width,
        bottom: anchor.top - scale_px(8, dpi),
    };
    let mut icons = Vec::new();
    for index in 0..hidden {
        let col = (index as i32) % cols;
        let row = (index as i32) / cols;
        let left = panel.left + pad + col * (slot + gap);
        let top = panel.top + pad + row * (slot + gap);
        icons.push(Rect {
            left,
            top,
            right: left + slot,
            bottom: top + slot,
        });
    }
    (panel, icons)
}

/// Start popup geometry at the given client size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartScene {
    pub search: Rect,
    pub search_icon: Rect,
    pub pinned_label: Rect,
    pub pinned: Vec<Rect>,
    pub recommended_label: Rect,
    pub recommended: Vec<Rect>,
    pub list_label: Rect,
    pub items: Vec<Rect>,
    pub all_apps: Rect,
    pub back: Rect,
    pub groups: Vec<Rect>,
    pub scrollbar_track: Rect,
    pub scrollbar_thumb: Rect,
    pub jump_panel: Rect,
    pub jump_divider: Rect,
    pub jump_keys: Vec<Rect>,
    pub footer: Rect,
    pub user: Rect,
    pub power: Rect,
    pub power_menu: Rect,
    pub log_off: Rect,
    pub restart: Rect,
    pub shut_down: Rect,
    pub explorer: Rect,
}

pub fn start_popup_height(
    dpi: u32,
    pinned_count: usize,
    recommended_count: usize,
    list_count: usize,
    all_apps: bool,
) -> i32 {
    if all_apps {
        return scale_px(crate::tokens::START_HEIGHT, dpi);
    }
    let scene = start_scene(
        scale_px(crate::tokens::START_WIDTH, dpi),
        scale_px(crate::tokens::START_HEIGHT, dpi),
        dpi,
        StartView {
            pinned_count,
            recommended_count,
            list_count,
            ..StartView::default()
        },
    );
    let content_bottom = scene
        .items
        .last()
        .map(|rect| rect.bottom)
        .or(scene.recommended.last().map(|rect| rect.bottom))
        .or(scene.pinned.last().map(|rect| rect.bottom))
        .unwrap_or(scene.search.bottom);
    let needed = content_bottom + scale_px(16, dpi) + scale_px(crate::tokens::START_FOOTER, dpi);
    needed
        .min(scale_px(crate::tokens::START_HEIGHT, dpi))
        .max(scale_px(192, dpi))
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StartView {
    pub pinned_count: usize,
    pub recommended_count: usize,
    pub list_count: usize,
    pub power_open: bool,
    pub all_apps: bool,
    pub scroll: i32,
    pub jump_open: bool,
    pub rows: Vec<crate::all_apps::AllAppsRow>,
}

pub fn pinned_icon_left(tile: Rect, dpi: u32) -> i32 {
    tile.left + (tile.width() - scale_px(crate::tokens::START_TILE_ICON, dpi)) / 2
}

pub fn recommended_icon_left(row: Rect, dpi: u32) -> i32 {
    row.left
        + (scale_px(crate::tokens::START_TILE, dpi) - scale_px(crate::tokens::START_TILE_ICON, dpi))
            / 2
}

pub fn start_scene(width: i32, height: i32, dpi: u32, view: StartView) -> StartScene {
    let StartView {
        pinned_count,
        recommended_count,
        list_count,
        power_open,
        all_apps,
        scroll,
        jump_open,
        rows,
    } = view;
    use crate::tokens::{
        START_FOOTER, START_FOOTER_HIT, START_LIST_ROW, START_PINNED_COLS, START_TILE,
        START_TILE_HEIGHT, TYPE_CAPTION,
    };
    let pad = scale_px(16, dpi);
    let gap = scale_px(8, dpi);
    let search = Rect {
        left: pad,
        top: pad,
        right: width - pad,
        bottom: pad + scale_px(40, dpi),
    };
    let search_icon = Rect {
        left: search.left + scale_px(12, dpi),
        top: search.top + scale_px(8, dpi),
        right: search.left + scale_px(32, dpi),
        bottom: search.bottom - scale_px(8, dpi),
    };
    let footer = Rect {
        left: 0,
        top: height - scale_px(START_FOOTER, dpi),
        right: width,
        bottom: height,
    };
    let hit = scale_px(START_FOOTER_HIT, dpi);
    let hit_top = footer.top + (footer.height() - hit) / 2;
    let user = Rect {
        left: pad,
        top: hit_top,
        right: width / 2,
        bottom: hit_top + hit,
    };
    let power = Rect {
        left: width - pad - hit,
        top: hit_top,
        right: width - pad,
        bottom: hit_top + hit,
    };
    let menu_row = scale_px(36, dpi);
    let menu_h = menu_row * 4 + scale_px(8, dpi);
    let power_menu = Rect {
        left: width - pad - scale_px(200, dpi),
        top: if power_open {
            footer.top - menu_h - scale_px(4, dpi)
        } else {
            footer.top
        },
        right: width - pad,
        bottom: if power_open {
            footer.top - scale_px(4, dpi)
        } else {
            footer.top
        },
    };
    let action = |index: i32| Rect {
        left: power_menu.left + scale_px(4, dpi),
        top: power_menu.top + scale_px(4, dpi) + index * menu_row,
        right: power_menu.right - scale_px(4, dpi),
        bottom: power_menu.top + scale_px(4, dpi) + index * menu_row + menu_row,
    };

    let mut y = search.bottom + scale_px(16, dpi);
    let pinned_label = Rect {
        left: pad,
        top: y,
        right: width - pad,
        bottom: y + scale_px(TYPE_CAPTION + 8, dpi),
    };
    if pinned_count > 0 {
        y = pinned_label.bottom + scale_px(8, dpi);
    }
    let tile_w = scale_px(START_TILE, dpi);
    let tile_h = scale_px(START_TILE_HEIGHT, dpi);
    let cols = START_PINNED_COLS;
    let grid_w = width - pad * 2;
    let cell_w = grid_w / cols;
    let mut pinned = Vec::new();
    for index in 0..pinned_count {
        let col = (index as i32) % cols;
        let row = (index as i32) / cols;
        let left = pad + col * cell_w + (cell_w - tile_w) / 2;
        let top = y + row * (tile_h + gap);
        if top + tile_h > footer.top - gap {
            break;
        }
        pinned.push(Rect {
            left,
            top,
            right: left + tile_w,
            bottom: top + tile_h,
        });
    }
    if !pinned.is_empty() {
        let rows = ((pinned.len() as i32) + cols - 1) / cols;
        y += rows * tile_h + (rows - 1).max(0) * gap + scale_px(16, dpi);
    } else if pinned_count == 0 {
        y = search.bottom + scale_px(12, dpi);
    }
    if all_apps {
        y = search.bottom + scale_px(12, dpi);
    }
    let recommended_label = Rect {
        left: pad,
        top: y,
        right: width - pad,
        bottom: y + scale_px(TYPE_CAPTION + 8, dpi),
    };
    if recommended_count > 0 {
        y = recommended_label.bottom + scale_px(4, dpi);
    }
    let row_h = scale_px(START_LIST_ROW, dpi);
    let rec_cols = 2;
    let rec_w = cell_w * 2 - (cell_w - tile_w);
    let mut recommended = Vec::new();
    if !all_apps {
        for index in 0..recommended_count {
            let col = (index as i32) % rec_cols;
            let row = (index as i32) / rec_cols;
            let top = y + row * row_h;
            if top + row_h > footer.top - gap {
                break;
            }
            let left = pad + (col * 2) * cell_w + (cell_w - tile_w) / 2;
            recommended.push(Rect {
                left,
                top,
                right: left + rec_w,
                bottom: top + row_h,
            });
        }
        if !recommended.is_empty() {
            let rows = ((recommended.len() as i32) + rec_cols - 1) / rec_cols;
            y += rows * row_h + scale_px(12, dpi);
        }
    } else {
        y = search.bottom + scale_px(12, dpi);
    }
    let back = Rect {
        left: pad,
        top: y,
        right: pad + scale_px(88, dpi),
        bottom: y + scale_px(32, dpi),
    };
    let list_label = Rect {
        left: if all_apps {
            back.right + scale_px(8, dpi)
        } else {
            pad
        },
        top: y,
        right: width - pad,
        bottom: y + scale_px(32, dpi),
    };
    let pill_w = scale_px(136, dpi);
    let pill_h = scale_px(32, dpi);
    let pill_anchor = if pinned_count > 0 {
        pinned_label
    } else {
        recommended_label
    };
    let all_apps_button = Rect {
        left: width - pad - pill_w,
        top: pill_anchor.top + (pill_anchor.height() - pill_h) / 2,
        right: width - pad,
        bottom: pill_anchor.top + (pill_anchor.height() - pill_h) / 2 + pill_h,
    };
    let show_all_apps_button = !all_apps && pinned_count + recommended_count > 0;
    if list_count > 0 || all_apps {
        y = list_label.bottom + scale_px(4, dpi);
    }
    let list_w = width - pad * 2 - scale_px(8, dpi);
    let mut items = Vec::new();
    let mut groups = Vec::new();
    let header_h = scale_px(28, dpi);
    let list_top = y;
    if all_apps && !rows.is_empty() {
        let mut cursor = y - scroll;
        for row in &rows {
            match row {
                crate::all_apps::AllAppsRow::Header(_) => {
                    groups.push(Rect {
                        left: pad,
                        top: cursor,
                        right: pad + list_w,
                        bottom: cursor + header_h,
                    });
                    cursor += header_h;
                }
                crate::all_apps::AllAppsRow::App(_) => {
                    items.push(Rect {
                        left: pad,
                        top: cursor,
                        right: pad + list_w,
                        bottom: cursor + row_h,
                    });
                    cursor += row_h;
                }
            }
        }
    } else if all_apps || pinned_count == 0 {
        for index in 0..list_count {
            let top = y + index as i32 * row_h - scroll;
            items.push(Rect {
                left: pad,
                top,
                right: pad + list_w,
                bottom: top + row_h,
            });
        }
    }
    let content_h = if all_apps && !rows.is_empty() {
        rows.iter()
            .map(|row| match row {
                crate::all_apps::AllAppsRow::Header(_) => header_h,
                crate::all_apps::AllAppsRow::App(_) => row_h,
            })
            .sum()
    } else {
        list_count as i32 * row_h
    };
    let viewport_h = (footer.top - list_top).max(1);
    let track = Rect {
        left: width - scale_px(16, dpi),
        top: list_top,
        right: width - scale_px(8, dpi),
        bottom: footer.top - scale_px(8, dpi),
    };
    let thumb_h = if content_h <= viewport_h {
        0
    } else {
        (track.height() * viewport_h / content_h).max(scale_px(24, dpi))
    };
    let max_scroll = (content_h - viewport_h).max(1);
    let thumb_top = if thumb_h == 0 {
        track.top
    } else {
        track.top + (track.height() - thumb_h) * scroll / max_scroll
    };
    let thumb = Rect {
        left: track.left,
        top: thumb_top,
        right: track.right,
        bottom: thumb_top + thumb_h,
    };
    let jump_keys_list = crate::all_apps::jump_keys(&crate::all_apps::all_apps_groups(&rows));
    let jump_cols = 8;
    let jump_key_h = scale_px(crate::tokens::JUMP_KEY_HEIGHT, dpi);
    let jump_inset = scale_px(8, dpi);
    let latin_rows = (crate::all_apps::JUMP_LATIN_BLOCK as i32 + jump_cols - 1) / jump_cols;
    let zhuyin_count = jump_keys_list
        .len()
        .saturating_sub(crate::all_apps::JUMP_LATIN_BLOCK) as i32;
    let zhuyin_rows = (zhuyin_count + jump_cols - 1) / jump_cols;
    let divider_h = scale_px(9, dpi);
    let jump_panel = Rect {
        left: pad,
        top: list_top,
        right: width - pad,
        bottom: list_top
            + jump_inset * 2
            + latin_rows * jump_key_h
            + divider_h
            + zhuyin_rows * jump_key_h,
    };
    let jump_divider = Rect {
        left: jump_panel.left + jump_inset,
        top: jump_panel.top + jump_inset + latin_rows * jump_key_h + scale_px(4, dpi),
        right: jump_panel.right - jump_inset,
        bottom: jump_panel.top + jump_inset + latin_rows * jump_key_h + scale_px(5, dpi),
    };
    let mut jump_key_rects = Vec::new();
    if jump_open {
        let cell_w = ((jump_panel.width() - jump_inset * 2) / jump_cols).max(1);
        for index in 0..jump_keys_list.len() {
            let latin = index < crate::all_apps::JUMP_LATIN_BLOCK;
            let local = if latin {
                index as i32
            } else {
                (index - crate::all_apps::JUMP_LATIN_BLOCK) as i32
            };
            let col = local % jump_cols;
            let row = local / jump_cols;
            let left = jump_panel.left + jump_inset + col * cell_w;
            let top = if latin {
                jump_panel.top + jump_inset + row * jump_key_h
            } else {
                jump_divider.bottom + scale_px(4, dpi) + row * jump_key_h
            };
            jump_key_rects.push(Rect {
                left,
                top,
                right: left + cell_w,
                bottom: top + jump_key_h,
            });
        }
    }
    StartScene {
        search,
        search_icon,
        pinned_label,
        pinned,
        recommended_label,
        recommended,
        list_label,
        items,
        all_apps: if show_all_apps_button {
            all_apps_button
        } else {
            Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            }
        },
        back: if all_apps {
            back
        } else {
            Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            }
        },
        groups,
        scrollbar_track: if all_apps && thumb_h > 0 {
            track
        } else {
            Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            }
        },
        scrollbar_thumb: if all_apps && thumb_h > 0 {
            thumb
        } else {
            Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            }
        },
        jump_panel: if jump_open {
            jump_panel
        } else {
            Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            }
        },
        jump_divider: if jump_open {
            jump_divider
        } else {
            Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            }
        },
        jump_keys: jump_key_rects,
        footer,
        user,
        power,
        power_menu,
        log_off: action(0),
        restart: action(1),
        shut_down: action(2),
        explorer: action(3),
    }
}

pub fn active_pip(button: Rect, dpi: u32) -> Rect {
    running_pip(button, dpi, true)
}

pub fn running_pip(button: Rect, dpi: u32, active: bool) -> Rect {
    let width = scale_px(
        if active {
            ACTIVE_PIP_WIDTH
        } else {
            RUNNING_PIP_WIDTH
        },
        dpi,
    );
    let height = scale_px(ACTIVE_PIP_HEIGHT, dpi).max(2);
    let icon_center = (button.left + button.right) / 2;
    let left = icon_center - width / 2;
    Rect {
        left,
        top: button.bottom - height - scale_px(3, dpi),
        right: left + width,
        bottom: button.bottom - scale_px(3, dpi),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_and_clock_sit_on_the_padding_grid() {
        let scene = taskbar_scene(1920, 48, 96, &["記事本", "設定"], TraySpec::default());
        assert_eq!(scene.show_desktop.right, 1920);
        assert_eq!(scene.show_desktop.width(), 8);
        assert_eq!(scene.clock.right, scene.show_desktop.left - 12);
        assert_eq!(scene.windows.len(), 2);
        assert!(scene.tray.is_empty());
        assert_eq!(scene.tray_overflow.width(), 0);
        assert_eq!(scene.start.width(), 40);
        assert_eq!(scene.search.width(), 40);
        assert_eq!(scene.task_view.width(), 40);
        assert_eq!(scene.search.left, scene.start.right + 8);
        assert_eq!(scene.task_view.left, scene.search.right + 8);
        assert_eq!(scene.windows[0].width(), 40);
        assert_eq!(scene.windows[1].width(), 40);
        assert_eq!(scene.windows[0].left, scene.task_view.right + 8);
        assert!(scene.windows[1].right + 8 <= scene.clock.left);
        assert_eq!(scene.windows[1].left - scene.windows[0].right, 8);
        let group_left = scene.start.left;
        let group_right = scene.windows[1].right;
        assert_eq!(group_left + group_right, 1920);
        assert!(scene.start.left > 12);
    }

    #[test]
    fn start_popup_centers_on_the_start_button() {
        let scene = taskbar_scene(1920, 48, 96, &["記事本"], TraySpec::default());
        let left = start_popup_left(1920, scene.start, 480, 12);
        let start_center = (scene.start.left + scene.start.right) / 2;
        assert_eq!(left + 240, start_center);
        assert!(left >= 12);
        assert!(left + 480 <= 1920 - 12);
    }

    #[test]
    fn extra_windows_become_overflow() {
        let titles = ["A", "B", "C", "D", "E", "F", "G", "H"];
        let scene = taskbar_scene(400, 48, 96, &titles, TraySpec::default());
        assert!(scene.windows.len() < 8);
        assert_eq!(scene.overflow, 8 - scene.windows.len());
    }

    #[test]
    fn short_titles_keep_a_consistent_gap() {
        let scene = taskbar_scene(
            1280,
            48,
            96,
            &["記事本", "設定", "檔案總管"],
            TraySpec {
                apps: 2,
                system: 0,
                overflow: false,
            },
        );
        assert_eq!(scene.tray.len(), 2);
        assert!(scene.tray[1].right + 8 <= scene.clock.left);
        assert_eq!(scene.windows[1].left - scene.windows[0].right, 8);
        assert_eq!(scene.windows[2].left - scene.windows[1].right, 8);
        assert_eq!(scene.windows[1].width(), scene.windows[2].width());
        assert_eq!(scene.windows[0].width(), 40);
    }

    #[test]
    fn active_pip_is_centered_under_the_icon() {
        let button = Rect {
            left: 100,
            top: 4,
            right: 140,
            bottom: 44,
        };
        let pip = active_pip(button, 96);
        assert_eq!(pip.width(), 16);
        let icon_center = (button.left + button.right) / 2;
        assert_eq!(pip.left + pip.right, icon_center * 2);
        let running = running_pip(button, 96, false);
        assert_eq!(running.width(), 8);
        assert_eq!(running.left + running.right, icon_center * 2);
        assert_eq!(running.bottom, pip.bottom);
    }

    #[test]
    fn empty_tray_collapses_and_preview_keeps_system_icons() {
        let empty = taskbar_scene(1280, 48, 96, &["記事本"], TraySpec::default());
        assert!(empty.tray.is_empty());
        assert_eq!(empty.tray_overflow.width(), 0);
        assert!(empty.windows[0].right + 8 <= empty.clock.left);

        let preview = taskbar_scene(1280, 48, 96, &["記事本"], TraySpec::preview());
        assert!(preview.tray.is_empty());
        assert_eq!(preview.system_icons.len(), 3);
        assert_eq!(preview.system_icons[0].width(), 16);
        assert!(preview.system_pill.width() > 0);
        assert!(preview.tray_overflow.width() > 0);
        assert_eq!(preview.system_pill.left - preview.tray_overflow.right, 4);
        assert_eq!(preview.clock.left - preview.system_pill.right, 8);

        let live = TraySpec::live(8);
        assert_eq!(live.apps, 6);
        assert!(live.overflow);
        let (panel, icons) = tray_overflow_panel(preview.tray_overflow, 3, 96, 1280);
        assert_eq!(icons.len(), 3);
        assert_eq!(preview.tray_overflow.top - panel.bottom, 8);
        let chevron_center = (preview.tray_overflow.left + preview.tray_overflow.right) / 2;
        let panel_center = (panel.left + panel.right) / 2;
        assert_eq!(panel_center, chevron_center);
    }

    #[test]
    fn start_search_sits_above_the_list_and_power_row() {
        let scene = start_scene(
            480,
            640,
            96,
            StartView {
                pinned_count: 8,
                recommended_count: 4,
                list_count: 2,
                ..StartView::default()
            },
        );
        assert_eq!(scene.search.top, 16);
        assert_eq!(scene.pinned.len(), 8);
        assert_eq!(scene.recommended.len(), 4);
        assert_eq!(scene.recommended[0].top, scene.recommended[1].top);
        assert_eq!(scene.recommended[0].left, scene.pinned[0].left);
        assert_eq!(scene.recommended[1].left, scene.pinned[2].left);
        assert!(scene.recommended[1].left > scene.recommended[0].right);
        assert!(scene.items.is_empty());
        assert!(scene.all_apps.height() > 0);
        assert!(scene.all_apps.right <= 480 - 16);
        assert!(scene.all_apps.left > scene.pinned_label.left + 80);
        assert_eq!(
            recommended_icon_left(scene.recommended[0], 96),
            pinned_icon_left(scene.pinned[0], 96)
        );
        assert_eq!(scene.pinned[0].height(), crate::tokens::START_TILE_HEIGHT);
        assert!(scene.pinned[0].top >= scene.search.bottom + 16);
        assert!(scene.recommended[0].top > scene.pinned.last().unwrap().bottom);
        assert!(scene.all_apps.bottom <= scene.pinned[0].top);
        assert!(scene.footer.top > scene.recommended.last().unwrap().bottom);
        assert_eq!(scene.power.height(), 40);
        assert_eq!(scene.user.height(), 40);
        assert_eq!(scene.power_menu.height(), 0);
        let open = start_scene(
            480,
            640,
            96,
            StartView {
                pinned_count: 8,
                recommended_count: 4,
                list_count: 2,
                power_open: true,
                ..StartView::default()
            },
        );
        assert!(open.power_menu.height() > 0);
        assert!(open.log_off.top >= open.power_menu.top);
        assert!(open.explorer.bottom <= open.power_menu.bottom);
    }

    #[test]
    fn search_results_skip_the_pinned_grid() {
        let scene = start_scene(
            480,
            640,
            96,
            StartView {
                list_count: 5,
                ..StartView::default()
            },
        );
        assert!(scene.pinned.is_empty());
        assert!(scene.recommended.is_empty());
        assert_eq!(scene.items.len(), 5);
        assert!(scene.items[0].top >= scene.search.bottom + 12);
    }

    #[test]
    fn all_apps_page_scrolls_the_full_list() {
        let scene = start_scene(
            480,
            640,
            96,
            StartView {
                list_count: 20,
                all_apps: true,
                scroll: 40,
                ..StartView::default()
            },
        );
        assert!(scene.pinned.is_empty());
        assert!(scene.back.height() > 0);
        assert_eq!(scene.items.len(), 20);
        assert_eq!(scene.items[0].height(), 40);
        let unscrolled = start_scene(
            480,
            640,
            96,
            StartView {
                list_count: 20,
                all_apps: true,
                ..StartView::default()
            },
        );
        assert_eq!(unscrolled.items[0].top - scene.items[0].top, 40);
        assert!(scene
            .items
            .iter()
            .any(|item| item.bottom > scene.footer.top));
    }

    #[test]
    fn all_apps_groups_headers_and_jump_keys() {
        let names = ["Microsoft Store", "WordPad", "記事本", "設定"];
        let mut visible = vec![0, 1, 2, 3];
        crate::all_apps::sort_all_apps_indices(&names, &mut visible);
        let rows = crate::all_apps::all_apps_rows(&names, &visible);
        let scene = start_scene(
            480,
            640,
            96,
            StartView {
                list_count: 4,
                all_apps: true,
                jump_open: true,
                rows,
                ..StartView::default()
            },
        );
        assert_eq!(scene.groups.len(), 4);
        assert_eq!(scene.items.len(), 4);
        assert!(scene.back.height() >= 32);
        assert!(!scene.jump_keys.is_empty());
        assert_eq!(scene.jump_keys[0].height(), crate::tokens::JUMP_KEY_HEIGHT);
        assert!(scene.groups[0].top >= scene.back.bottom);
        assert!(scene.jump_panel.width() >= 480 - 32);
        assert_eq!(scene.jump_keys.len(), rust_shell_jump_key_count());
        let first = scene.jump_keys[0];
        let eighth = scene.jump_keys[7];
        assert_eq!(eighth.right - first.left, scene.jump_panel.width() - 16);
        assert_eq!(scene.jump_keys[24].top, scene.jump_keys[26].top);
        assert!(scene.jump_divider.top >= scene.jump_keys[26].bottom);
        assert!(scene.jump_keys[27].top >= scene.jump_divider.bottom);
        let last_zhuyin = scene.jump_keys[scene.jump_keys.len() - 1];
        assert!(last_zhuyin.bottom <= scene.jump_panel.bottom);
    }

    fn rust_shell_jump_key_count() -> usize {
        crate::all_apps::jump_keys(&[
            crate::all_apps::AllAppsGroup::Latin('M'),
            crate::all_apps::AllAppsGroup::Latin('W'),
            crate::all_apps::AllAppsGroup::Zhuyin('ㄐ'),
            crate::all_apps::AllAppsGroup::Zhuyin('ㄕ'),
        ])
        .len()
    }

    #[test]
    fn short_browse_lists_shrink_the_panel() {
        let tall = start_popup_height(96, 12, 4, 8, false);
        let short = start_popup_height(96, 8, 0, 0, false);
        assert!(tall <= 640);
        assert!(tall > short);
        assert!(short < 640);
        assert!(short >= 192);
        let scene = start_scene(
            480,
            short,
            96,
            StartView {
                pinned_count: 8,
                ..StartView::default()
            },
        );
        let gap = scene.footer.top - scene.pinned.last().unwrap().bottom;
        assert!(gap <= 32);
    }
}
