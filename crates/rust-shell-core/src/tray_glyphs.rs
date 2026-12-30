//! Fluent 2 tray glyph geometry at the taskbar stroke width.

use crate::layout::glyph_stroke_px;

const WIFI_SWEEP: (f32, f32) = (std::f32::consts::PI, std::f32::consts::TAU);
const VOLUME_SWEEP: (f32, f32) = (-0.72, 0.72);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WifiGlyph {
    pub cx: f32,
    pub cy: f32,
    pub radii: [f32; 3],
    pub sweep: (f32, f32),
    pub dot: f32,
    pub dot_cy: f32,
    pub stroke: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeGlyph {
    pub speaker: [(f32, f32); 7],
    pub origin: (f32, f32),
    pub radii: [f32; 3],
    pub waves: usize,
    pub sweep: (f32, f32),
    pub stroke: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatteryGlyph {
    pub body: (f32, f32, f32, f32),
    pub fill: (f32, f32, f32, f32),
    pub nub: (f32, f32, f32, f32),
    pub radius: f32,
    pub stroke: f32,
}

pub fn wifi_gap_px(dpi: u32) -> f32 {
    scale_f(1.0, dpi).max(1.0)
}

pub fn wifi_glyph(left: f32, top: f32, right: f32, bottom: f32, dpi: u32) -> WifiGlyph {
    let stroke = glyph_stroke_px(dpi);
    let gap = wifi_gap_px(dpi);
    let spacing = stroke + gap;
    let cx = (left + right) * 0.5;
    let dot = scale_f(1.15, dpi).max(1.05);
    let pad = scale_f(0.55, dpi);
    let dot_cy = bottom - pad - dot;
    let cy = dot_cy - dot - gap - stroke * 0.5;
    let outer = ((right - left) * 0.5 - stroke * 0.5 - 0.25).min(cy - top - stroke * 0.5 - 0.25);
    WifiGlyph {
        cx,
        cy,
        radii: [outer - 2.0 * spacing, outer - spacing, outer],
        sweep: WIFI_SWEEP,
        dot,
        dot_cy,
        stroke,
    }
}

pub fn volume_wave_count(percent: u8, muted: bool) -> usize {
    if muted || percent < 50 {
        2
    } else {
        3
    }
}

pub fn volume_glyph(
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    dpi: u32,
    waves: usize,
) -> VolumeGlyph {
    let stroke = glyph_stroke_px(dpi);
    let spacing = stroke + wifi_gap_px(dpi);
    let s = scale_f(1.0, dpi);
    let cx = (left + right) * 0.5 - 1.6 * s;
    let cy = (top + bottom) * 0.5;
    let origin = (cx + 1.6 * s, cy);
    let first = 2.4 * s;
    VolumeGlyph {
        speaker: [
            (cx - 4.6 * s, cy - 1.7 * s),
            (cx - 2.2 * s, cy - 1.7 * s),
            (cx + 0.8 * s, cy - 4.6 * s),
            (cx + 0.8 * s, cy + 4.6 * s),
            (cx - 2.2 * s, cy + 1.7 * s),
            (cx - 4.6 * s, cy + 1.7 * s),
            (cx - 4.6 * s, cy - 1.7 * s),
        ],
        origin,
        radii: [first, first + spacing, first + 2.0 * spacing],
        waves: waves.clamp(2, 3),
        sweep: VOLUME_SWEEP,
        stroke,
    }
}

pub fn battery_fill_ratio(percent: u8) -> f32 {
    if percent > 100 {
        1.0
    } else {
        percent as f32 / 100.0
    }
}

pub fn battery_glyph(
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    dpi: u32,
    level: f32,
) -> BatteryGlyph {
    let stroke = glyph_stroke_px(dpi);
    let s = scale_f(1.0, dpi);
    let body = (
        left + 0.5 * s,
        top + 3.4 * s,
        right - 2.8 * s,
        bottom - 3.4 * s,
    );
    let inset = stroke * 0.5 + 1.75 * s;
    let inner_l = body.0 + inset;
    let inner_t = body.1 + inset;
    let inner_r = body.2 - inset;
    let inner_b = body.3 - inset;
    let fill_r = inner_l + (inner_r - inner_l).max(0.0) * level.clamp(0.0, 1.0);
    let mid = (top + bottom) * 0.5;
    let nub_h = 3.4 * s;
    BatteryGlyph {
        body,
        fill: (inner_l, inner_t, fill_r.min(inner_r), inner_b),
        nub: (
            body.2 + 0.35 * s,
            mid - nub_h * 0.5,
            (right - 0.3 * s).min(body.2 + 1.9 * s),
            mid + nub_h * 0.5,
        ),
        radius: 1.3 * s,
        stroke,
    }
}

fn scale_f(px: f32, dpi: u32) -> f32 {
    let dpi = if dpi == 0 { 96 } else { dpi };
    px * dpi as f32 / 96.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc_gap(inner: f32, outer: f32, stroke: f32) -> f32 {
        (outer - inner) - stroke
    }

    #[test]
    fn wifi_arcs_keep_a_one_pixel_gap_at_100_percent() {
        let glyph = wifi_glyph(0.0, 0.0, 16.0, 16.0, 96);
        assert_eq!(glyph.stroke, 1.5);
        assert!(arc_gap(glyph.radii[0], glyph.radii[1], glyph.stroke) >= 1.0);
        assert!(arc_gap(glyph.radii[1], glyph.radii[2], glyph.stroke) >= 1.0);
        assert!(glyph.radii[0] > glyph.stroke * 0.5);
        assert_eq!(glyph.sweep, WIFI_SWEEP);
        assert!(glyph.dot_cy - glyph.dot >= glyph.cy + glyph.stroke * 0.5 + 1.0);
        assert!(glyph.cy - glyph.radii[2] - glyph.stroke * 0.5 >= 0.0);
        assert!(glyph.dot_cy + glyph.dot <= 16.0);
        assert!(glyph.cx - glyph.radii[2] - glyph.stroke * 0.5 >= 0.0);
        assert!(glyph.cx + glyph.radii[2] + glyph.stroke * 0.5 <= 16.0);
    }

    #[test]
    fn wifi_arcs_scale_the_gap_at_150_percent() {
        let glyph = wifi_glyph(0.0, 0.0, 24.0, 24.0, 144);
        assert_eq!(glyph.stroke, 2.25);
        assert!(arc_gap(glyph.radii[0], glyph.radii[1], glyph.stroke) >= 1.5);
        assert!(arc_gap(glyph.radii[1], glyph.radii[2], glyph.stroke) >= 1.5);
        assert!(glyph.dot_cy - glyph.dot >= glyph.cy + glyph.stroke * 0.5 + 1.5);
        assert!(glyph.cy - glyph.radii[2] - glyph.stroke * 0.5 >= 0.0);
        assert!(glyph.dot_cy + glyph.dot <= 24.0);
    }

    #[test]
    fn volume_waves_follow_level_and_keep_gaps() {
        assert_eq!(volume_wave_count(20, false), 2);
        assert_eq!(volume_wave_count(80, false), 3);
        assert_eq!(volume_wave_count(80, true), 2);
        let quiet = volume_glyph(0.0, 0.0, 16.0, 16.0, 96, 2);
        let loud = volume_glyph(0.0, 0.0, 16.0, 16.0, 96, 3);
        assert_eq!(quiet.waves, 2);
        assert_eq!(loud.waves, 3);
        assert!(arc_gap(loud.radii[0], loud.radii[1], loud.stroke) >= 1.0);
        assert!(arc_gap(loud.radii[1], loud.radii[2], loud.stroke) >= 1.0);
    }

    #[test]
    fn battery_fill_tracks_percent() {
        assert_eq!(battery_fill_ratio(255), 1.0);
        assert_eq!(battery_fill_ratio(50), 0.5);
        let half = battery_glyph(0.0, 0.0, 16.0, 16.0, 96, 0.5);
        let full = battery_glyph(0.0, 0.0, 16.0, 16.0, 96, 1.0);
        assert_eq!(half.stroke, 1.5);
        assert!(half.fill.2 > half.fill.0);
        assert!(full.fill.2 > half.fill.2);
        assert!(full.nub.0 >= full.body.2);
        assert!(full.nub.2 > full.nub.0);
        assert!(full.body.3 - full.body.1 >= 8.0);
        assert!(full.fill.1 >= full.body.1 + full.stroke * 0.5 + 1.0);
        assert!(full.fill.3 <= full.body.3 - full.stroke * 0.5 - 1.0);
        assert!(full.fill.0 >= full.body.0 + full.stroke * 0.5 + 1.0);
        assert!(full.fill.2 <= full.body.2 - full.stroke * 0.5 - 1.0);
    }
}
