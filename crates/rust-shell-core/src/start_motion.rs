//! Short Start flyout slide. The Windows binary moves the HWND; this module
//! only decides the offset for a given elapsed time.

pub const START_MOTION_MS: u32 = 150;
pub const START_MOTION_OFFSET_PX: i32 = 12;

pub fn start_motion_progress(elapsed_ms: u32) -> f32 {
    let t = (elapsed_ms.min(START_MOTION_MS) as f32) / (START_MOTION_MS as f32);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

pub fn start_motion_offset(elapsed_ms: u32, opening: bool, offset_px: i32) -> i32 {
    let progress = start_motion_progress(elapsed_ms);
    let hidden = if opening { 1.0 - progress } else { progress };
    ((offset_px as f32) * hidden).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_starts_below_and_ends_at_rest() {
        assert_eq!(start_motion_offset(0, true, 12), 12);
        assert_eq!(start_motion_offset(START_MOTION_MS, true, 12), 0);
        assert!(start_motion_offset(75, true, 12) < 12);
        assert!(start_motion_offset(75, true, 12) > 0);
    }

    #[test]
    fn close_starts_at_rest_and_ends_below() {
        assert_eq!(start_motion_offset(0, false, 12), 0);
        assert_eq!(start_motion_offset(START_MOTION_MS, false, 12), 12);
        assert!(start_motion_offset(75, false, 12) > 0);
        assert!(start_motion_offset(75, false, 12) < 12);
    }
}
