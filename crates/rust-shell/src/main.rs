//! rust-shell: desktop, AppBar taskbar, Start popup, window buttons, clock.
//!
//! `--dev` runs beside Explorer and does not claim the shell.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("rust-shell runs on Windows.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    if let Err(error) = windows_main() {
        let message = format!("rust-shell: {error}");
        eprintln!("{message}");
        write_error_log(&message);
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod backdrop_repro;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod dpi;
#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod ime;
#[cfg(windows)]
mod launch;
#[cfg(windows)]
mod render;
#[cfg(windows)]
mod runtime;
#[cfg(windows)]
mod start_menu;
#[cfg(windows)]
mod taskbar;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod tray_status;
#[cfg(windows)]
mod win;
#[cfg(windows)]
mod window_list;

#[cfg(windows)]
fn windows_main() -> windows::core::Result<()> {
    let dev = std::env::args().any(|arg| arg == "--dev");
    if std::env::args().any(|arg| arg == "--backdrop-repro") {
        return backdrop_repro::run();
    }
    app::run(dev)
}

#[cfg(windows)]
fn write_error_log(message: &str) {
    let Ok(local) = std::env::var("LOCALAPPDATA") else {
        return;
    };
    let dir = std::path::PathBuf::from(local)
        .join("rust-shell")
        .join("logs");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("shell.log"), format!("{message}\n"));
}
