//! Install and log locations. Binaries belong in Program Files.

use std::path::{Path, PathBuf};

/// Marker file under `%LOCALAPPDATA%\rust-shell\` that forces Explorer.
pub const DISABLE_MARKER_NAME: &str = "disable";

/// `%ProgramFiles%\rust-shell`
pub fn install_dir(program_files: impl AsRef<Path>) -> PathBuf {
    program_files.as_ref().join("rust-shell")
}

/// `%LOCALAPPDATA%\rust-shell\logs`
pub fn guard_log_dir(local_app_data: impl AsRef<Path>) -> PathBuf {
    local_app_data.as_ref().join("rust-shell").join("logs")
}

pub fn disable_marker_path(local_app_data: impl AsRef<Path>) -> PathBuf {
    local_app_data
        .as_ref()
        .join("rust-shell")
        .join(DISABLE_MARKER_NAME)
}

pub fn recent_apps_path(local_app_data: impl AsRef<Path>) -> PathBuf {
    local_app_data
        .as_ref()
        .join("rust-shell")
        .join("recent-apps.txt")
}

pub fn start_history_path(local_app_data: impl AsRef<Path>) -> PathBuf {
    local_app_data
        .as_ref()
        .join("rust-shell")
        .join("guard-starts.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_dir_is_under_program_files() {
        let dir = install_dir(r"C:\Program Files");
        assert!(dir.ends_with("rust-shell"));
        assert!(dir.to_string_lossy().contains("Program Files"));
        assert!(!dir
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("appdata"));
    }

    #[test]
    fn logs_live_under_local_app_data() {
        let dir = guard_log_dir(r"C:\Users\Test\AppData\Local");
        assert!(dir.ends_with("logs"));
        assert!(dir.to_string_lossy().contains("rust-shell"));
    }

    #[test]
    fn disable_marker_lives_under_local_app_data() {
        let path = disable_marker_path(r"C:\Users\Test\AppData\Local");
        assert!(path.ends_with("disable"));
        assert!(path.to_string_lossy().contains("rust-shell"));
        assert!(!path.to_string_lossy().contains("Program Files"));
    }
}
