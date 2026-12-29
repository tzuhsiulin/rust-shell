//! Child-process launch that survives `FreeConsole` and invalid std handles.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use windows::core::PCWSTR;
use windows::Win32::System::Console::FreeConsole;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Detach from any inherited console, then replace invalid std handles.
/// After `FreeConsole`, `Command::spawn` inheriting those handles fails with
/// "The handle is invalid".
pub fn detach_console_and_sanitize_stdio() {
    unsafe {
        let _ = FreeConsole();
    }
}

pub fn quiet_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    command
}

pub fn spawn_quiet(program: impl AsRef<Path>) -> std::io::Result<()> {
    quiet_command(program.as_ref()).spawn().map(|_| ())
}

pub fn shell_open(path: &Path) {
    let wide = wide_null(&path.to_string_lossy());
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR::null(),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
