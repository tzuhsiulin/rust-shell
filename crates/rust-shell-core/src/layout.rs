//! Per-monitor DPI helpers and taskbar metrics.
//!
//! Mixed-DPI icon layout is a known failure mode (WinRust #4605). Every size
//! that is painted or hit-tested goes through [`scale_px`] with the monitor DPI
//! of the window being laid out.

/// Scale a 96-DPI pixel value to the given monitor DPI.
pub fn scale_px(px: i32, dpi: u32) -> i32 {
    let dpi = if dpi == 0 { 96 } else { dpi };
    ((px as i64 * dpi as i64 + 48) / 96) as i32
}

pub fn glyph_stroke_px(dpi: u32) -> f32 {
    let dpi = if dpi == 0 { 96 } else { dpi };
    crate::tokens::TASKBAR_GLYPH_STROKE * dpi as f32 / 96.0
}

/// Bottom taskbar geometry in 96-DPI units, scaled per monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskbarLayout {
    pub dpi: u32,
    pub height: i32,
    pub padding: i32,
    pub button: i32,
    pub gap: i32,
    pub clock_width: i32,
}

impl TaskbarLayout {
    pub fn for_dpi(dpi: u32) -> Self {
        use crate::tokens::{
            SPACE_2, SPACE_3, TASKBAR_BUTTON, TASKBAR_CLOCK_WIDTH, TASKBAR_HEIGHT,
        };
        Self {
            dpi: if dpi == 0 { 96 } else { dpi },
            height: scale_px(TASKBAR_HEIGHT, dpi),
            padding: scale_px(SPACE_3, dpi),
            button: scale_px(TASKBAR_BUTTON, dpi),
            gap: scale_px(SPACE_2, dpi),
            clock_width: scale_px(TASKBAR_CLOCK_WIDTH, dpi),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_at_96_dpi() {
        assert_eq!(scale_px(48, 96), 48);
        let layout = TaskbarLayout::for_dpi(96);
        assert_eq!(layout.height, 48);
        assert_eq!(layout.padding, 12);
    }

    #[test]
    fn scales_for_150_percent() {
        assert_eq!(scale_px(48, 144), 72);
        let layout = TaskbarLayout::for_dpi(144);
        assert_eq!(layout.height, 72);
        assert_eq!(layout.button, 60);
    }

    #[test]
    fn zero_dpi_falls_back_to_96() {
        assert_eq!(scale_px(10, 0), 10);
        assert_eq!(glyph_stroke_px(0), 1.5);
    }

    #[test]
    fn taskbar_glyph_stroke_is_fluent_regular() {
        assert_eq!(glyph_stroke_px(96), 1.5);
        assert_eq!(glyph_stroke_px(144), 2.25);
    }
}
