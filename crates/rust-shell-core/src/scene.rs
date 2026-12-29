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
    pub items: Vec<Rect>,
    pub log_off: Rect,
    pub restart: Rect,
    pub shut_down: Rect,
    pub explorer: Rect,
}

pub fn start_scene(width: i32, height: i32, dpi: u32, visible_items: usize) -> StartScene {
    let pad = scale_px(16, dpi);
    let row = scale_px(36, dpi);
    let gap = scale_px(4, dpi);
    let search = Rect {
        left: pad,
        top: pad,
        right: width - pad,
        bottom: pad + scale_px(40, dpi),
    };
    let actions_top = height - pad - (row + gap) * 4;
    let mut items = Vec::new();
    let mut y = search.bottom + scale_px(12, dpi);
    for _ in 0..visible_items {
        if y + row > actions_top - gap {
            break;
        }
        items.push(Rect {
            left: pad,
            top: y,
            right: width - pad,
            bottom: y + row,
        });
        y += row + gap;
    }
    let action = |index: i32| Rect {
        left: pad,
        top: actions_top + index * (row + gap),
        right: width - pad,
        bottom: actions_top + index * (row + gap) + row,
    };
    StartScene {
        search,
        items,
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
        let scene = start_scene(360, 520, 96, 6);
        assert_eq!(scene.search.top, 16);
        assert_eq!(scene.items.len(), 6);
        assert!(scene.items[0].top >= scene.search.bottom + 12);
        assert!(scene.explorer.bottom <= 520 - 16);
        assert!(scene.log_off.top > scene.items.last().unwrap().bottom);
    }
}
