//! Registered shell supervisor.
//!
//! Launches `rust-shell.exe`, falls back to `C:\Windows\explorer.exe` on early
//! exit or repeated crashes, honours a disable marker and a recovery hotkey,
//! and logs under `%LOCALAPPDATA%\rust-shell\logs`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("rust-shell-guard runs on Windows.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    if let Err(error) = run() {
        log_line(&format!("guard failed: {error}"));
        let _ = launch_explorer();
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn run() -> Result<(), String> {
    use rust_shell_core::paths::{disable_marker_path, start_history_path};
    use rust_shell_core::{CrashDecision, CrashPolicy, CrashTracker};
    use std::time::Instant;

    sanitize_stdio();
    log_line("guard start");
    if let Err(error) = refuse_if_elevated() {
        log_line(&error);
        return launch_explorer();
    }

    if disable_requested() {
        log_line("disable marker or env set; launching Explorer");
        return launch_explorer();
    }

    let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    if disable_marker_path(&local).exists() {
        log_line("disable marker file present; launching Explorer");
        return launch_explorer();
    }

    spawn_hotkey_thread();

    let policy = CrashPolicy::from_env_or_default();
    let mut tracker = CrashTracker::new(policy, Instant::now());
    let history_path = start_history_path(&local);
    if persisted_budget_exhausted(&history_path, policy) {
        log_line("persisted crash budget exhausted; falling back to Explorer");
        return launch_explorer();
    }

    loop {
        if disable_requested() || disable_marker_path(&local).exists() {
            log_line("disable requested during supervise loop");
            return launch_explorer();
        }
        match tracker.on_start(Instant::now()) {
            CrashDecision::FallbackExplorer => {
                log_line("crash threshold reached; falling back to Explorer");
                return launch_explorer();
            }
            CrashDecision::Allow => {}
        }
        record_start(&history_path, policy);

        let shell = sibling_exe("rust-shell.exe")?;
        log_line(&format!("launch {}", shell.display()));
        let started = Instant::now();
        let mut child = quiet_command(&shell)
            .spawn()
            .map_err(|e| format!("spawn rust-shell: {e}"))?;
        let status = child.wait().map_err(|e| format!("wait rust-shell: {e}"))?;
        let ran_for = started.elapsed();
        log_line(&format!(
            "rust-shell exited status={status} ran_for={}ms",
            ran_for.as_millis()
        ));
        if ran_for >= policy.early_exit && status.success() {
            log_line("rust-shell exited cleanly");
            return Ok(());
        }
        if tracker.on_exit(ran_for, Instant::now()) == CrashDecision::FallbackExplorer {
            log_line("early crash budget exhausted; falling back to Explorer");
            return launch_explorer();
        }
        log_liveness_after_exit();
    }
}

#[cfg(windows)]
fn log_liveness_after_exit() {
    use rust_shell_core::{judge_liveness, LivenessSample};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

    let name: Vec<u16> = "Local\\rust-shell-single"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mutex_held = unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(name.as_ptr())) {
            Ok(handle) => {
                if let Err(error) = CloseHandle(handle) {
                    log_line(&format!("CloseHandle mutex failed: {error}"));
                }
                true
            }
            Err(_) => false,
        }
    };
    let sample = LivenessSample {
        process_running: false,
        mutex_held,
        window_present: false,
    };
    log_line(&format!("post-exit liveness={:?}", judge_liveness(sample)));
}

#[cfg(windows)]
fn disable_requested() -> bool {
    std::env::var("RUST_SHELL_DISABLE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

#[cfg(windows)]
fn sibling_exe(name: &str) -> Result<std::path::PathBuf, String> {
    let mut path = std::env::current_exe().map_err(|e| e.to_string())?;
    path.set_file_name(name);
    if path.exists() {
        Ok(path)
    } else {
        Err(format!("{} not found next to guard", path.display()))
    }
}

#[cfg(windows)]
fn launch_explorer() -> Result<(), String> {
    log_line("launch C:\\Windows\\explorer.exe");
    quiet_command(r"C:\Windows\explorer.exe")
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("spawn explorer: {e}"))
}

#[cfg(windows)]
fn quiet_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000);
    command
}

#[cfg(windows)]
fn sanitize_stdio() {
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Console::{
        GetStdHandle, SetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };

    unsafe {
        let _ = windows::Win32::System::Console::FreeConsole();
        let nul = CreateFileW(
            windows::core::w!("NUL"),
            0x8000_0000 | 0x4000_0000,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        );
        let Ok(nul) = nul else {
            log_line("CreateFile NUL failed after FreeConsole");
            return;
        };
        for handle_id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let current = GetStdHandle(handle_id).unwrap_or_default();
            if current.is_invalid() {
                if let Err(error) = SetStdHandle(handle_id, nul) {
                    log_line(&format!("SetStdHandle failed: {error}"));
                }
            }
        }
    }
}

#[cfg(windows)]
fn refuse_if_elevated() -> Result<(), String> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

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
            log_line(&format!("CloseHandle token failed: {error}"));
        }
        result.map_err(|e| format!("GetTokenInformation: {e}"))?;
        if elevation.TokenIsElevated != 0 {
            Err("rust-shell-guard must not run elevated".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(windows)]
fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(windows)]
fn load_history(path: &std::path::Path) -> Vec<u64> {
    std::fs::read_to_string(path)
        .map(|text| rust_shell_core::parse_start_history(&text))
        .unwrap_or_default()
}

#[cfg(windows)]
fn persisted_budget_exhausted(
    path: &std::path::Path,
    policy: rust_shell_core::CrashPolicy,
) -> bool {
    rust_shell_core::history_exceeds_budget(
        &load_history(path),
        unix_now(),
        policy.window.as_secs(),
        policy.max_starts,
    )
}

#[cfg(windows)]
fn record_start(path: &std::path::Path, policy: rust_shell_core::CrashPolicy) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let now = unix_now();
    let mut starts =
        rust_shell_core::prune_start_history(&load_history(path), now, policy.window.as_secs());
    starts.push(now);
    let _ = std::fs::write(path, rust_shell_core::format_start_history(&starts));
}

#[cfg(windows)]
fn log_line(message: &str) {
    use rust_shell_core::guard_log_dir;
    use std::io::Write;
    let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    let dir = guard_log_dir(local);
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("guard.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(file, "[{secs}] {message}");
    }
}

#[cfg(windows)]
fn spawn_hotkey_thread() {
    std::thread::spawn(|| unsafe {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            RegisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
            TranslateMessage, HWND_MESSAGE, MSG, WM_HOTKEY, WNDCLASSW, WS_OVERLAPPED,
        };

        unsafe extern "system" fn proc(
            hwnd: HWND,
            msg: u32,
            wparam: windows::Win32::Foundation::WPARAM,
            lparam: windows::Win32::Foundation::LPARAM,
        ) -> windows::Win32::Foundation::LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        let class_name = windows::core::w!("RustShellGuardHotkey");
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            Default::default(),
            class_name,
            windows::core::w!("rust-shell-guard"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        );
        let Ok(hwnd) = hwnd else {
            log_line("hotkey window failed");
            return;
        };
        // Ctrl+Alt+Shift+F12 restores Explorer without touching the physical-PC
        // default unless this guard is the registered shell.
        let mods = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_SHIFT.0 | MOD_NOREPEAT.0);
        if RegisterHotKey(Some(hwnd), 1, mods, 0x7B).is_err() {
            log_line("RegisterHotKey failed");
        } else {
            log_line("recovery hotkey Ctrl+Alt+Shift+F12 registered");
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_HOTKEY {
                log_line("recovery hotkey pressed");
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let marker = rust_shell_core::paths::disable_marker_path(local);
                    if let Some(parent) = marker.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::write(marker, b"disabled by hotkey\n");
                }
                let _ = launch_explorer();
                std::process::exit(0);
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}
