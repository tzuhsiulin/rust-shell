use windows::Win32::Foundation::HWND;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

pub fn enable_per_monitor_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn dpi_for_monitor(monitor: windows::Win32::Graphics::Gdi::HMONITOR) -> u32 {
    if let Some(dpi) = dpi_override() {
        return dpi;
    }
    let mut dpi_x = 96u32;
    let mut dpi_y = 96u32;
    let ok = unsafe {
        windows::Win32::UI::HiDpi::GetDpiForMonitor(
            monitor,
            windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,
            &mut dpi_x,
            &mut dpi_y,
        )
    };
    if ok.is_ok() && dpi_x != 0 {
        dpi_x
    } else {
        96
    }
}

pub fn dpi_for_window(hwnd: HWND) -> u32 {
    if let Some(dpi) = dpi_override() {
        return dpi;
    }
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

fn dpi_override() -> Option<u32> {
    let value = std::env::var("RUST_SHELL_DPI").ok()?;
    let dpi = value.parse::<u32>().ok()?;
    if dpi == 0 {
        None
    } else {
        Some(dpi)
    }
}
