//! Rendering abstraction.
//!
//! MVP paints with GDI using Fluent 2 tokens. The composition backend attaches
//! a Windows.UI.Composition visual tree to functional HWNDs so blur/acrylic and
//! GPU animations can grow without rewriting the taskbar.

mod composition;
pub(crate) mod fluent_glyphs;
mod gdi;
mod stroke;

pub use composition::CompositionEffects;
pub use gdi::{
    paint_desktop, paint_search_edit, paint_start, paint_taskbar, HitTarget, StartPaint,
    TaskbarPaint,
};

use rust_shell_core::{EffectSettings, EffectsLayer, NullEffects};

pub enum ShellEffects {
    Composition(CompositionEffects),
    Null(NullEffects),
}

impl ShellEffects {
    pub fn create(settings: EffectSettings) -> Self {
        match CompositionEffects::try_new(settings) {
            Ok(engine) => Self::Composition(engine),
            Err(_) => Self::Null(NullEffects::new(settings)),
        }
    }
}

impl EffectsLayer for ShellEffects {
    fn settings(&self) -> EffectSettings {
        match self {
            Self::Composition(engine) => engine.settings(),
            Self::Null(engine) => engine.settings(),
        }
    }

    fn attach_functional_window(&mut self, hwnd_bits: isize) -> Result<(), String> {
        match self {
            Self::Composition(engine) => engine.attach_functional_window(hwnd_bits),
            Self::Null(engine) => engine.attach_functional_window(hwnd_bits),
        }
    }

    fn play_popover_open(&mut self) -> Result<(), String> {
        match self {
            Self::Composition(engine) => engine.play_popover_open(),
            Self::Null(engine) => engine.play_popover_open(),
        }
    }

    fn play_jump_grid(&mut self, opening: bool) -> Result<(), String> {
        match self {
            Self::Composition(engine) => engine.play_jump_grid(opening),
            Self::Null(engine) => engine.play_jump_grid(opening),
        }
    }

    fn play_hover_glow(&mut self) -> Result<(), String> {
        match self {
            Self::Composition(engine) => engine.play_hover_glow(),
            Self::Null(engine) => engine.play_hover_glow(),
        }
    }

    fn play_dock_magnify(&mut self) -> Result<(), String> {
        match self {
            Self::Composition(engine) => engine.play_dock_magnify(),
            Self::Null(engine) => engine.play_dock_magnify(),
        }
    }
}
