//! Windows.UI.Composition from Win32.
//!
//! DirectComposition is the older API; Microsoft recommends the Visual layer
//! (`Windows.UI.Composition`) on Windows 10+. This backend creates a
//! DispatcherQueue, a Compositor, and a DesktopWindowTarget per functional
//! HWND, then paints a host-backdrop sprite. Gaussian blur graphs, dock
//! magnify, popover springs, and hover glow are stubbed behind the trait.

use rust_shell_core::{EffectSettings, EffectsLayer, MaterialSurface};
use windows::core::Interface;
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::TimeSpan;
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{Compositor, SpriteVisual};
use windows::UI::Color;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
};

pub struct CompositionEffects {
    settings: EffectSettings,
    _queue: DispatcherQueueController,
    compositor: Compositor,
    targets: Vec<DesktopWindowTarget>,
    _visuals: Vec<SpriteVisual>,
    jump_visual: Option<SpriteVisual>,
}

impl CompositionEffects {
    pub fn try_new(settings: EffectSettings) -> Result<Self, String> {
        unsafe {
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            })
            .map_err(|e| e.to_string())?;
            let compositor = Compositor::new().map_err(|e| e.to_string())?;
            Ok(Self {
                settings,
                _queue: queue,
                compositor,
                targets: Vec::new(),
                _visuals: Vec::new(),
                jump_visual: None,
            })
        }
    }
}

impl EffectsLayer for CompositionEffects {
    fn settings(&self) -> EffectSettings {
        self.settings
    }

    fn attach_functional_window(&mut self, hwnd_bits: isize) -> Result<(), String> {
        if !self.settings.allow_backdrop(MaterialSurface::Functional) {
            return Ok(());
        }
        let hwnd = HWND(hwnd_bits as *mut _);
        unsafe {
            let interop: ICompositorDesktopInterop =
                self.compositor.cast().map_err(|e| e.to_string())?;
            // Topmost visual tree so the taskbar backdrop composites above the desktop.
            let target = interop
                .CreateDesktopWindowTarget(hwnd, true)
                .map_err(|e| e.to_string())?;
            let visual = self
                .compositor
                .CreateSpriteVisual()
                .map_err(|e| e.to_string())?;
            visual
                .SetRelativeSizeAdjustment(Vector2 { x: 1.0, y: 1.0 })
                .map_err(|e| e.to_string())?;
            // Host backdrop is the working MVP path. A full Gaussian blur effect
            // graph is intentionally stubbed until a later effects thread.
            let brush = self
                .compositor
                .CreateHostBackdropBrush()
                .map_err(|e| e.to_string())?;
            visual.SetBrush(&brush).map_err(|e| e.to_string())?;
            visual.SetOpacity(0.72).map_err(|e| e.to_string())?;
            target.SetRoot(&visual).map_err(|e| e.to_string())?;
            let _ = Color {
                A: 180,
                R: 32,
                G: 32,
                B: 32,
            };
            self.targets.push(target);
            self._visuals.push(visual);
        }
        Ok(())
    }

    fn play_popover_open(&mut self) -> Result<(), String> {
        if !self.settings.allow_animation() {
            return Ok(());
        }
        // Stub: ScalarKeyFrameAnimation on the Start popup visual.
        Ok(())
    }

    fn play_jump_grid(&mut self, opening: bool) -> Result<(), String> {
        if !self.settings.allow_animation() {
            return Ok(());
        }
        let visual = if let Some(visual) = self.jump_visual.clone() {
            visual
        } else {
            let visual = self
                .compositor
                .CreateSpriteVisual()
                .map_err(|e| e.to_string())?;
            visual
                .SetSize(Vector2 { x: 1.0, y: 1.0 })
                .map_err(|e| e.to_string())?;
            self.jump_visual = Some(visual.clone());
            visual
        };
        let duration = TimeSpan {
            duration: 150 * 10_000,
        };
        let fade = self
            .compositor
            .CreateScalarKeyFrameAnimation()
            .map_err(|e| e.to_string())?;
        fade.SetDuration(duration).map_err(|e| e.to_string())?;
        let scale = self
            .compositor
            .CreateVector3KeyFrameAnimation()
            .map_err(|e| e.to_string())?;
        scale.SetDuration(duration).map_err(|e| e.to_string())?;
        if opening {
            fade.InsertKeyFrame(0.0, 0.0).map_err(|e| e.to_string())?;
            fade.InsertKeyFrame(1.0, 1.0).map_err(|e| e.to_string())?;
            scale
                .InsertKeyFrame(
                    0.0,
                    Vector3 {
                        x: 0.96,
                        y: 0.96,
                        z: 1.0,
                    },
                )
                .map_err(|e| e.to_string())?;
            scale
                .InsertKeyFrame(
                    1.0,
                    Vector3 {
                        x: 1.0,
                        y: 1.0,
                        z: 1.0,
                    },
                )
                .map_err(|e| e.to_string())?;
        } else {
            fade.InsertKeyFrame(0.0, 1.0).map_err(|e| e.to_string())?;
            fade.InsertKeyFrame(1.0, 0.0).map_err(|e| e.to_string())?;
            scale
                .InsertKeyFrame(
                    0.0,
                    Vector3 {
                        x: 1.0,
                        y: 1.0,
                        z: 1.0,
                    },
                )
                .map_err(|e| e.to_string())?;
            scale
                .InsertKeyFrame(
                    1.0,
                    Vector3 {
                        x: 0.96,
                        y: 0.96,
                        z: 1.0,
                    },
                )
                .map_err(|e| e.to_string())?;
        }
        visual
            .StartAnimation(&windows::core::HSTRING::from("Opacity"), &fade)
            .map_err(|e| e.to_string())?;
        visual
            .StartAnimation(&windows::core::HSTRING::from("Scale"), &scale)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn play_hover_glow(&mut self) -> Result<(), String> {
        if !self.settings.allow_animation() {
            return Ok(());
        }
        // Stub: hover glow on taskbar buttons.
        Ok(())
    }

    fn play_dock_magnify(&mut self) -> Result<(), String> {
        if !self.settings.allow_animation() {
            return Ok(());
        }
        // Stub: dock-style magnify. MVP taskbar uses fixed button sizes.
        Ok(())
    }
}
