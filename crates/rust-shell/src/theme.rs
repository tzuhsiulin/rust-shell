use rust_shell_core::{EffectSettings, Palette};
use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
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

impl Theme {
    pub fn current() -> Self {
        Self::from_palette(Palette::current(!apps_use_light_theme()))
    }

    pub fn flyout() -> Self {
        Self::from_palette(Palette::flyout(!apps_use_light_theme()))
    }

    pub fn from_palette(palette: Palette) -> Self {
        Self {
            dark: palette.dark,
            background: palette.background,
            foreground: palette.foreground,
            accent: palette.accent,
            muted: palette.muted,
            hover: palette.hover,
            pressed: palette.pressed,
            subtle: palette.subtle,
            placeholder: palette.placeholder,
            footer: palette.footer,
            stroke: palette.stroke,
        }
    }
}

pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn effect_settings() -> EffectSettings {
    let mut settings = EffectSettings::from_env_or_default();
    if !client_area_animation_enabled() {
        settings.reduced_motion = true;
    }
    settings
}

#[derive(Clone, Copy)]
pub enum Backdrop {
    MicaLike,
}

pub fn apply_fluent_chrome(hwnd: HWND, dark: bool) {
    unsafe {
        let dark_flag: i32 = if dark { 1 } else { 0 };
        if let Err(error) = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_flag as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        ) {
            eprintln!("dark mode attribute failed: {error}");
        }
        let corner = DWMWCP_ROUND;
        if let Err(error) = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const DWM_WINDOW_CORNER_PREFERENCE as *const _,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        ) {
            eprintln!("corner preference failed: {error}");
        }
    }
}

pub fn apply_backdrop(hwnd: HWND, backdrop: Backdrop) {
    let value: DWM_SYSTEMBACKDROP_TYPE = match backdrop {
        Backdrop::MicaLike => DWMSBT_MAINWINDOW,
    };
    unsafe {
        if let Err(error) = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &value as *const DWM_SYSTEMBACKDROP_TYPE as *const _,
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        ) {
            eprintln!("system backdrop failed: {error}");
        }
    }
}

fn apps_use_light_theme() -> bool {
    if let Ok(value) = std::env::var("RUST_SHELL_THEME") {
        return !value.eq_ignore_ascii_case("dark");
    }
    let mut data: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    status.is_ok() && data != 0
}

fn client_area_animation_enabled() -> bool {
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut i32 as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && enabled != 0
}
