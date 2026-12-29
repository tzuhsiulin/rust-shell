//! Per-monitor taskbar placement. Each bar uses that monitor's DPI.

use crate::layout::TaskbarLayout;
use crate::scene::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorGeom {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub dpi: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskbarPlacement {
    pub bar: Rect,
    pub work: Rect,
    pub dpi: u32,
}

pub fn place_bottom_taskbar(monitor: MonitorGeom) -> TaskbarPlacement {
    let layout = TaskbarLayout::for_dpi(monitor.dpi);
    let bar = Rect {
        left: monitor.left,
        top: monitor.bottom - layout.height,
        right: monitor.right,
        bottom: monitor.bottom,
    };
    TaskbarPlacement {
        bar,
        work: Rect {
            left: monitor.left,
            top: monitor.top,
            right: monitor.right,
            bottom: bar.top,
        },
        dpi: layout.dpi,
    }
}

pub fn place_all(monitors: &[MonitorGeom]) -> Vec<TaskbarPlacement> {
    monitors.iter().copied().map(place_bottom_taskbar).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn primary() -> MonitorGeom {
        MonitorGeom {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
            dpi: 96,
            primary: true,
        }
    }

    fn secondary() -> MonitorGeom {
        MonitorGeom {
            left: 1920,
            top: 0,
            right: 3840,
            bottom: 1080,
            dpi: 144,
            primary: false,
        }
    }

    #[test]
    fn each_monitor_gets_a_bar_scaled_to_its_own_dpi() {
        let placed = place_all(&[primary(), secondary()]);
        assert_eq!(placed.len(), 2);
        assert_eq!(placed[0].bar.height(), 48);
        assert_eq!(placed[1].bar.height(), 72);
        assert_eq!(placed[0].bar.left, 0);
        assert_eq!(placed[1].bar.left, 1920);
        assert_eq!(placed[1].work.bottom, 1080 - 72);
    }

    #[test]
    fn mixed_dpi_does_not_reuse_the_primary_height() {
        let secondary = place_bottom_taskbar(secondary());
        assert_ne!(secondary.bar.height(), TaskbarLayout::for_dpi(96).height);
        assert_eq!(secondary.dpi, 144);
    }
}
