//! Fluent 2 spacing, type, and color tokens used by the shell UI.
//!
//! Sizes are 96-DPI pixels. Callers scale with [`crate::scale_px`].

use crate::scale_px;

/// 4-pixel spacing grid.
pub const SPACE_1: i32 = 4;
pub const SPACE_2: i32 = 8;
pub const SPACE_3: i32 = 12;
pub const SPACE_4: i32 = 16;

/// Control and overlay corner radii.
pub const RADIUS_CONTROL: i32 = 4;
pub const RADIUS_OVERLAY: i32 = 8;

/// Type ramp at 96 DPI.
pub const TYPE_CAPTION: i32 = 12;
pub const TYPE_BODY: i32 = 14;
pub const TYPE_BODY_STRONG: i32 = 14;
pub const TYPE_JUMP: i32 = 24;
pub const TYPE_SUBTITLE: i32 = 20;

/// Start popup metrics at 96 DPI.
pub const START_WIDTH: i32 = 480;
pub const START_HEIGHT: i32 = 640;
pub const START_PINNED_COUNT: usize = 12;
pub const START_RECOMMENDED_COUNT: usize = 4;
pub const START_PINNED_COLS: i32 = 4;
pub const START_TILE: i32 = 96;
pub const START_TILE_HEIGHT: i32 = 96;
pub const START_LIST_ROW: i32 = 40;
pub const START_FOOTER: i32 = 56;
pub const START_ICON: i32 = 24;
pub const START_TILE_ICON: i32 = 40;
pub const START_FOOTER_HIT: i32 = 40;
pub const JUMP_KEY_HEIGHT: i32 = 40;

/// Taskbar metrics at 96 DPI.
pub const TASKBAR_HEIGHT: i32 = 48;
pub const TASKBAR_BUTTON: i32 = 40;
pub const TASKBAR_CLOCK_WIDTH: i32 = 96;
pub const TASKBAR_CLOCK_PAD: i32 = 12;
pub const TASKBAR_ICON: i32 = 24;
pub const START_GLYPH_STROKE: i32 = 2;
pub const TASKBAR_GLYPH_STROKE: f32 = 1.5;
pub const ACTIVE_PIP_WIDTH: i32 = 16;
pub const RUNNING_PIP_WIDTH: i32 = 8;
pub const ACTIVE_PIP_HEIGHT: i32 = 3;
pub const TASKBAR_START_MARK: i32 = 20;
pub const TASKBAR_SHOW_DESKTOP: i32 = 8;

/// COLORREF-style 0x00BBGGRR colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    pub background: u32,
    pub foreground: u32,
    pub accent: u32,
    pub muted: u32,
    pub hover: u32,
    pub pressed: u32,
    pub subtle: u32,
    pub placeholder: u32,
    pub footer: u32,
    pub stroke: u32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            dark: false,
            background: rgb(243, 243, 243),
            foreground: rgb(26, 26, 26),
            accent: rgb(0, 95, 184),
            muted: rgb(229, 229, 229),
            hover: rgb(218, 218, 218),
            pressed: rgb(204, 204, 204),
            subtle: rgb(96, 96, 96),
            placeholder: rgb(95, 95, 95),
            footer: rgb(238, 238, 238),
            stroke: rgb(229, 229, 229),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            background: rgb(32, 32, 32),
            foreground: rgb(243, 243, 243),
            accent: rgb(96, 165, 250),
            muted: rgb(45, 45, 45),
            hover: rgb(62, 62, 62),
            pressed: rgb(72, 72, 72),
            subtle: rgb(200, 200, 200),
            placeholder: rgb(158, 158, 158),
            footer: rgb(28, 28, 28),
            stroke: rgb(58, 58, 58),
        }
    }

    pub fn flyout_light() -> Self {
        let mut palette = Self::light();
        palette.muted = rgb(255, 255, 255);
        palette
    }

    pub fn flyout_dark() -> Self {
        Self {
            dark: true,
            background: rgb(44, 44, 44),
            foreground: rgb(243, 243, 243),
            accent: rgb(96, 165, 250),
            muted: rgb(50, 50, 50),
            hover: rgb(64, 64, 64),
            pressed: rgb(72, 72, 72),
            subtle: rgb(200, 200, 200),
            placeholder: rgb(158, 158, 158),
            footer: rgb(37, 37, 37),
            stroke: rgb(58, 58, 58),
        }
    }

    pub fn flyout(dark: bool) -> Self {
        if dark {
            Self::flyout_dark()
        } else {
            Self::flyout_light()
        }
    }

    pub fn current(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn scaled_radius(dpi: u32) -> i32 {
    scale_px(RADIUS_CONTROL, dpi)
}

pub fn contrast_ratio(foreground: u32, background: u32) -> f32 {
    let lighter = relative_luminance(foreground).max(relative_luminance(background));
    let darker = relative_luminance(foreground).min(relative_luminance(background));
    (lighter + 0.05) / (darker + 0.05)
}

fn relative_luminance(color: u32) -> f32 {
    let channel = |shift: u32| {
        let value = ((color >> shift) & 255) as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(0) + 0.7152 * channel(8) + 0.0722 * channel(16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_follows_the_four_pixel_grid() {
        for value in [
            SPACE_1,
            SPACE_2,
            SPACE_3,
            SPACE_4,
            TASKBAR_HEIGHT,
            TASKBAR_BUTTON,
            TASKBAR_CLOCK_WIDTH,
            TASKBAR_CLOCK_PAD,
            TASKBAR_ICON,
            TASKBAR_START_MARK,
            TASKBAR_SHOW_DESKTOP,
            ACTIVE_PIP_WIDTH,
            RUNNING_PIP_WIDTH,
            START_WIDTH,
            START_HEIGHT,
            START_TILE,
            START_TILE_HEIGHT,
            START_TILE_ICON,
            START_LIST_ROW,
            START_FOOTER_HIT,
            START_FOOTER,
            JUMP_KEY_HEIGHT,
            TYPE_JUMP,
            TYPE_SUBTITLE,
        ] {
            assert_eq!(value % 4, 0);
        }
    }

    #[test]
    fn light_and_dark_keep_readable_contrast_tokens() {
        let light = Palette::light();
        let dark = Palette::dark();
        assert_ne!(light.background, light.foreground);
        assert_ne!(dark.background, dark.foreground);
        assert_ne!(light.accent, dark.accent);
        assert!(contrast_ratio(light.subtle, light.background) >= 4.5);
        assert!(contrast_ratio(dark.subtle, dark.background) >= 4.5);
        assert!(contrast_ratio(light.foreground, light.background) >= 4.5);
        assert!(contrast_ratio(dark.foreground, dark.background) >= 4.5);
    }

    #[test]
    fn flyout_surfaces_match_fluent_and_keep_text_contrast() {
        let light = Palette::flyout_light();
        let dark = Palette::flyout_dark();
        assert_eq!(light.background, rgb(243, 243, 243));
        assert_eq!(dark.background, rgb(44, 44, 44));
        assert!(contrast_ratio(light.foreground, light.background) >= 4.5);
        assert!(contrast_ratio(dark.foreground, dark.background) >= 4.5);
        assert!(contrast_ratio(light.subtle, light.background) >= 4.5);
        assert!(contrast_ratio(dark.subtle, dark.background) >= 4.5);
        assert_eq!(light.placeholder, rgb(95, 95, 95));
        assert_eq!(dark.placeholder, rgb(158, 158, 158));
        assert!(contrast_ratio(light.placeholder, light.muted) >= 4.5);
        assert!(contrast_ratio(dark.placeholder, dark.muted) >= 4.5);
        assert!(
            contrast_ratio(light.placeholder, light.muted)
                < contrast_ratio(light.foreground, light.muted)
        );
        assert!(
            contrast_ratio(dark.placeholder, dark.muted)
                < contrast_ratio(dark.foreground, dark.muted)
        );
    }

    #[test]
    fn jump_enabled_keys_keep_contrast_against_the_panel() {
        let light = Palette::light();
        let dark = Palette::dark();
        let mix = |base: u32, over: u32, alpha: u32| {
            let blend = |shift: u32| {
                let b = (base >> shift) & 255;
                let o = (over >> shift) & 255;
                ((b * (255 - alpha) + o * alpha) / 255) & 255
            };
            blend(0) | (blend(8) << 8) | (blend(16) << 16)
        };
        let light_enabled = mix(
            light.muted,
            light.foreground,
            crate::all_apps::JUMP_ENABLED_ALPHA,
        );
        let dark_enabled = mix(
            dark.muted,
            dark.foreground,
            crate::all_apps::JUMP_ENABLED_ALPHA,
        );
        let light_empty = mix(
            light.muted,
            light.foreground,
            crate::all_apps::JUMP_EMPTY_ALPHA,
        );
        let dark_empty = mix(
            dark.muted,
            dark.foreground,
            crate::all_apps::JUMP_EMPTY_ALPHA,
        );
        assert!(contrast_ratio(light_enabled, light.muted) >= 4.5);
        assert!(contrast_ratio(dark_enabled, dark.muted) >= 4.5);
        assert_ne!(light_enabled, light_empty);
        assert_ne!(dark_enabled, dark_empty);
        assert!(contrast_ratio(light_enabled, light_empty) > 1.5);
        assert!(contrast_ratio(dark_enabled, dark_empty) > 1.5);
    }
}
