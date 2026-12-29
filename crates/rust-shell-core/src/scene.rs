//! Layout of the taskbar controls. GDI and the host preview share this math.

use crate::layout::{scale_px, TaskbarLayout};
use crate::tokens::{
    ACTIVE_PIP_HEIGHT, ACTIVE_PIP_WIDTH, TASKBAR_CLOCK_WIDTH, TASKBAR_START_WIDTH,
    TASKBAR_WINDOW_WIDTH,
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
    pub windows: Vec<Rect>,
    pub clock: Rect,
    pub overflow: usize,
}

pub fn taskbar_scene(width: i32, height: i32, dpi: u32, window_count: usize) -> TaskbarScene {
    let layout = TaskbarLayout::for_dpi(dpi);
    let y = (height - layout.button) / 2;
    let start = Rect {
        left: layout.padding,
        top: y,
        right: layout.padding + scale_px(TASKBAR_START_WIDTH, dpi),
        bottom: y + layout.button,
    };
    let clock = Rect {
        left: width - layout.padding - scale_px(TASKBAR_CLOCK_WIDTH, dpi),
        top: y,
        right: width - layout.padding,
        bottom: y + layout.button,
    };
    let mut windows = Vec::new();
    let mut x = start.right + layout.gap;
    let button_w = scale_px(TASKBAR_WINDOW_WIDTH, dpi);
    for _ in 0..window_count {
        if x + button_w + layout.gap > clock.left {
            break;
        }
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
        overflow: window_count.saturating_sub(windows.len()),
        windows,
        clock,
    }
}

/// Start popup geometry at the given client size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartScene {
    pub search: Rect,
    pub search_icon: Rect,
    pub pinned_label: Rect,
    pub pinned: Vec<Rect>,
    pub list_label: Rect,
    pub items: Vec<Rect>,
    pub footer: Rect,
    pub user: Rect,
    pub power: Rect,
    pub power_menu: Rect,
    pub log_off: Rect,
    pub restart: Rect,
    pub shut_down: Rect,
    pub explorer: Rect,
}

pub fn start_scene(
    width: i32,
    height: i32,
    dpi: u32,
    pinned_count: usize,
    list_count: usize,
    power_open: bool,
) -> StartScene {
    use crate::tokens::{
        START_FOOTER, START_LIST_ROW, START_PINNED_COLS, START_TILE, TYPE_CAPTION,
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
    let user = Rect {
        left: pad,
        top: footer.top + scale_px(8, dpi),
        right: width / 2,
        bottom: footer.bottom - scale_px(8, dpi),
    };
    let power = Rect {
        left: width - pad - scale_px(40, dpi),
        top: footer.top + scale_px(8, dpi),
        right: width - pad,
        bottom: footer.bottom - scale_px(8, dpi),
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
    let tile = scale_px(START_TILE, dpi);
    let cols = START_PINNED_COLS;
    let grid_w = width - pad * 2;
    let cell_w = grid_w / cols;
    let mut pinned = Vec::new();
    for index in 0..pinned_count {
        let col = (index as i32) % cols;
        let row = (index as i32) / cols;
        let left = pad + col * cell_w + (cell_w - tile) / 2;
        let top = y + row * (tile + gap);
        if top + tile > footer.top - gap {
            break;
        }
        pinned.push(Rect {
            left,
            top,
            right: left + tile,
            bottom: top + tile,
        });
    }
    if !pinned.is_empty() {
        let rows = ((pinned.len() as i32) + cols - 1) / cols;
        y += rows * (tile + gap) + scale_px(8, dpi);
    } else if pinned_count == 0 {
        y = search.bottom + scale_px(12, dpi);
    }
    let list_label = Rect {
        left: pad,
        top: y,
        right: width - pad,
        bottom: y + scale_px(TYPE_CAPTION + 8, dpi),
    };
    if list_count > 0 {
        y = list_label.bottom + scale_px(4, dpi);
    }
    let row_h = scale_px(START_LIST_ROW, dpi);
    let mut items = Vec::new();
    for _ in 0..list_count {
        if y + row_h > footer.top - gap {
            break;
        }
        items.push(Rect {
            left: pad,
            top: y,
            right: width - pad,
            bottom: y + row_h,
        });
        y += row_h;
    }
    StartScene {
        search,
        search_icon,
        pinned_label,
        pinned,
        list_label,
        items,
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
    let width = scale_px(ACTIVE_PIP_WIDTH, dpi);
    let height = scale_px(ACTIVE_PIP_HEIGHT, dpi).max(2);
    let left = button.left + (button.width() - width) / 2;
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
        let scene = taskbar_scene(1920, 48, 96, 2);
        assert_eq!(scene.start.left, 12);
        assert_eq!(scene.clock.right, 1920 - 12);
        assert_eq!(scene.windows.len(), 2);
        assert!(scene.windows[0].left >= scene.start.right + 8);
        assert!(scene.windows[1].right + 8 <= scene.clock.left);
    }

    #[test]
    fn extra_windows_become_overflow() {
        let scene = taskbar_scene(400, 48, 96, 8);
        assert!(scene.windows.len() < 8);
        assert_eq!(scene.overflow, 8 - scene.windows.len());
    }

    #[test]
    fn active_pip_is_centered_under_the_button() {
        let button = Rect {
            left: 100,
            top: 4,
            right: 228,
            bottom: 44,
        };
        let pip = active_pip(button, 96);
        assert_eq!(pip.width(), 16);
        assert_eq!(pip.left + pip.right, button.left + button.right);
    }

    #[test]
    fn start_search_sits_above_the_list_and_power_row() {
        let scene = start_scene(480, 640, 96, 8, 4, false);
        assert_eq!(scene.search.top, 16);
        assert_eq!(scene.pinned.len(), 8);
        assert_eq!(scene.items.len(), 4);
        assert!(scene.pinned[0].top >= scene.search.bottom + 16);
        assert!(scene.items[0].top > scene.pinned.last().unwrap().bottom);
        assert!(scene.footer.top > scene.items.last().unwrap().bottom);
        assert_eq!(scene.power_menu.height(), 0);
        let open = start_scene(480, 640, 96, 8, 4, true);
        assert!(open.power_menu.height() > 0);
        assert!(open.log_off.top >= open.power_menu.top);
        assert!(open.explorer.bottom <= open.power_menu.bottom);
    }

    #[test]
    fn search_results_skip_the_pinned_grid() {
        let scene = start_scene(480, 640, 96, 0, 5, false);
        assert!(scene.pinned.is_empty());
        assert_eq!(scene.items.len(), 5);
        assert!(scene.items[0].top >= scene.search.bottom + 12);
    }
}
