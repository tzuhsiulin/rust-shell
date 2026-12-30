use rust_shell_core::{EffectSettings, MaterialSurface, Palette};
use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMSBT_NONE,
    DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWM_SYSTEMBACKDROP_TYPE,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SystemParametersInfoW, GWL_EXSTYLE, SPI_GETCLIENTAREAANIMATION,
    SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WS_EX_LAYERED,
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

pub fn apply_fluent_chrome(hwnd: HWND, dark: bool) {
    unsafe {
        let dark_flag: i32 = if dark { 1 } else { 0 };
        match DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_flag as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        ) {
            Ok(()) => eprintln!("immersive_dark_mode=ok dark={dark}"),
            Err(error) => eprintln!("immersive_dark_mode=err {error}"),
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

pub fn apply_start_backdrop(hwnd: HWND, dark: bool) -> bool {
    apply_system_backdrop(hwnd, dark, DWMSBT_TRANSIENTWINDOW, "start_backdrop", "acrylic")
}

pub fn apply_taskbar_backdrop(hwnd: HWND, dark: bool) -> bool {
    apply_system_backdrop(hwnd, dark, DWMSBT_MAINWINDOW, "taskbar_backdrop", "mica")
}

fn apply_system_backdrop(
    hwnd: HWND,
    dark: bool,
    backdrop: DWM_SYSTEMBACKDROP_TYPE,
    label: &str,
    path: &str,
) -> bool {
    apply_fluent_chrome(hwnd, dark);
    let (transparency_ok, transparency) = transparency_reading();
    let contrast = high_contrast();
    let allowed = backdrop_allowed();
    eprintln!(
        "{label} enable_transparency_read_ok={transparency_ok} enable_transparency={transparency} high_contrast={contrast} allowed={allowed}"
    );
    if !allowed {
        clear_backdrop(hwnd);
        eprintln!("{label} path=fallback reason=policy");
        return false;
    }
    unsafe {
        match DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const DWM_SYSTEMBACKDROP_TYPE as *const _,
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        ) {
            Ok(()) => eprintln!("{label} dwm_set_window_attribute=ok"),
            Err(error) => {
                eprintln!("{label} dwm_set_window_attribute=err {error}");
                clear_backdrop(hwnd);
                eprintln!("{label} path=fallback reason=dwm_set_window_attribute");
                return false;
            }
        }
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        match DwmExtendFrameIntoClientArea(hwnd, &margins) {
            Ok(()) => eprintln!("{label} dwm_extend_frame=ok"),
            Err(error) => {
                eprintln!("{label} dwm_extend_frame=err {error}");
                clear_backdrop(hwnd);
                eprintln!("{label} path=fallback reason=dwm_extend_frame");
                return false;
            }
        }
    }
    eprintln!("{label} path={path}");
    true
}

pub fn log_start_window_chrome(hwnd: HWND, before_show: bool) {
    log_window_chrome(hwnd, "start_backdrop", before_show);
}

pub fn log_taskbar_window_chrome(hwnd: HWND, before_show: bool) {
    log_window_chrome(hwnd, "taskbar_backdrop", before_show);
}

fn log_window_chrome(hwnd: HWND, label: &str, before_show: bool) {
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    let layered = ex_style & WS_EX_LAYERED.0 != 0;
    eprintln!("{label} before_show={before_show} ex_style={ex_style:#x} ws_ex_layered={layered}");
}

fn backdrop_allowed() -> bool {
    effect_settings().allow_backdrop(MaterialSurface::Functional)
        && transparency_enabled()
        && !high_contrast()
}

fn clear_backdrop(hwnd: HWND) {
    unsafe {
        let backdrop = DWMSBT_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const DWM_SYSTEMBACKDROP_TYPE as *const _,
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
    }
}

fn transparency_reading() -> (bool, u32) {
    let mut data: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    (status.is_ok(), data)
}

fn transparency_enabled() -> bool {
    let (read_ok, data) = transparency_reading();
    !read_ok || data != 0
}

fn high_contrast() -> bool {
    let mut contrast = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some(&mut contrast as *mut HIGHCONTRASTW as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && contrast.dwFlags.contains(HCF_HIGHCONTRASTON)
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
