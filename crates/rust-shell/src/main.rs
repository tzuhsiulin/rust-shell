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
        eprintln!("rust-shell: {error}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod dpi;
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
mod win;
#[cfg(windows)]
mod window_list;

#[cfg(windows)]
fn windows_main() -> windows::core::Result<()> {
    let dev = std::env::args().any(|arg| arg == "--dev");
    app::run(dev)
}
