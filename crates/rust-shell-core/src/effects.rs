//! Toggleable visual-effects policy.
//!
//! The Windows binary owns the compositor. This module decides *whether* an
//! effect may run, including reduced motion. Translucent material is allowed
//! only on the functional layer (taskbar, menus, popovers).

/// Surfaces the shell paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialSurface {
    /// Desktop and other content: always opaque.
    Content,
    /// Taskbar, Start menu, popovers.
    Functional,
}

/// User and system settings that gate GPU effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectSettings {
    pub effects_enabled: bool,
    pub reduced_motion: bool,
    pub transparency: bool,
}

impl Default for EffectSettings {
    fn default() -> Self {
        Self {
            effects_enabled: true,
            reduced_motion: false,
            transparency: true,
        }
    }
}

impl EffectSettings {
    pub fn from_env_or_default() -> Self {
        let mut settings = Self::default();
        if env_flag_off("RUST_SHELL_EFFECTS") {
            settings.effects_enabled = false;
        }
        if env_flag_on("RUST_SHELL_REDUCED_MOTION") {
            settings.reduced_motion = true;
        }
        if env_flag_off("RUST_SHELL_TRANSPARENCY") {
            settings.transparency = false;
        }
        settings
    }

    pub fn allow_backdrop(self, surface: MaterialSurface) -> bool {
        self.effects_enabled
            && self.transparency
            && matches!(surface, MaterialSurface::Functional)
    }

    pub fn allow_animation(self) -> bool {
        self.effects_enabled && !self.reduced_motion
    }
}

fn env_flag_on(name: &str) -> bool {
    matches!(
        std::env::var(name).ok().as_deref(),
        Some("1" | "true" | "TRUE" | "yes" | "on")
    )
}

fn env_flag_off(name: &str) -> bool {
    matches!(
        std::env::var(name).ok().as_deref(),
        Some("0" | "false" | "FALSE" | "no" | "off")
    )
}

/// Abstraction the UI talks to. Full dock magnify / hover glow can land later
/// without changing call sites.
pub trait EffectsLayer {
    fn settings(&self) -> EffectSettings;
    fn attach_functional_window(&mut self, hwnd_bits: isize) -> Result<(), String>;
    fn play_popover_open(&mut self) -> Result<(), String>;
    fn play_jump_grid(&mut self, opening: bool) -> Result<(), String>;
    fn play_hover_glow(&mut self) -> Result<(), String>;
    fn play_dock_magnify(&mut self) -> Result<(), String>;
}

/// No-op implementation used when composition is unavailable.
#[derive(Debug, Default)]
pub struct NullEffects {
    settings: EffectSettings,
}

impl NullEffects {
    pub fn new(settings: EffectSettings) -> Self {
        Self { settings }
    }
}

impl EffectsLayer for NullEffects {
    fn settings(&self) -> EffectSettings {
        self.settings
    }

    fn attach_functional_window(&mut self, _hwnd_bits: isize) -> Result<(), String> {
        Ok(())
    }

    fn play_popover_open(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn play_jump_grid(&mut self, _opening: bool) -> Result<(), String> {
        Ok(())
    }

    fn play_hover_glow(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn play_dock_magnify(&mut self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_never_gets_translucent_material() {
        let settings = EffectSettings::default();
        assert!(!settings.allow_backdrop(MaterialSurface::Content));
        assert!(settings.allow_backdrop(MaterialSurface::Functional));
    }

    #[test]
    fn reduced_motion_blocks_animation_but_not_policy_object() {
        let settings = EffectSettings {
            reduced_motion: true,
            ..EffectSettings::default()
        };
        assert!(!settings.allow_animation());
        assert!(settings.allow_backdrop(MaterialSurface::Functional));
    }

    #[test]
    fn disabling_effects_blocks_backdrop_and_animation() {
        let settings = EffectSettings {
            effects_enabled: false,
            ..EffectSettings::default()
        };
        assert!(!settings.allow_backdrop(MaterialSurface::Functional));
        assert!(!settings.allow_animation());
    }
}
