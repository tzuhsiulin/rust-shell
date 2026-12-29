use crate::launch::quiet_command;
use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken};

pub const SHELL_MUTEX: &str = "Local\\rust-shell-single";

pub fn claim_single_instance() -> windows::core::Result<HANDLE> {
    let name = crate::launch::wide_null(SHELL_MUTEX);
    unsafe { CreateMutexW(None, true, windows::core::PCWSTR(name.as_ptr())) }
}

pub fn refuse_if_elevated() -> Result<(), String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
            .map_err(|e| format!("OpenProcessToken: {e}"))?;
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        let result = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut TOKEN_ELEVATION as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        if let Err(error) = CloseHandle(token) {
            eprintln!("CloseHandle token failed: {error}");
        }
        result.map_err(|e| format!("GetTokenInformation: {e}"))?;
        if elevation.TokenIsElevated != 0 {
            Err("rust-shell must not run elevated".into())
        } else {
            Ok(())
        }
    }
}

pub fn start_shell_app_runtime() {
    let Some(root) = std::env::var_os("SystemRoot") else {
        eprintln!("SystemRoot is missing; Store apps may fail");
        return;
    };
    let path = PathBuf::from(root).join(r"System32\ShellAppRuntime.exe");
    if !path.exists() {
        eprintln!("ShellAppRuntime.exe is missing at {}", path.display());
        return;
    }
    match quiet_command(&path).spawn() {
        Ok(_) => {}
        Err(error) => eprintln!("ShellAppRuntime spawn failed: {error}"),
    }
}
