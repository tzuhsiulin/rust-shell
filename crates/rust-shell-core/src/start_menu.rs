//! Start Menu shortcut helpers. Directory walking lives in the Windows binary.

use std::path::{Path, PathBuf};

/// Well-known Start Menu roots used by the MVP popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartMenuRoot {
    pub label: &'static str,
    pub path: PathBuf,
}

impl StartMenuRoot {
    pub fn user(appdata: impl Into<PathBuf>) -> Self {
        Self {
            label: "user",
            path: appdata
                .into()
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        }
    }

    pub fn machine(program_data: impl Into<PathBuf>) -> Self {
        Self {
            label: "machine",
            path: program_data
                .into()
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        }
    }
}

pub fn is_shortcut_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url"))
        .unwrap_or(false)
}

pub fn shortcut_display_name(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Shortcut")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_standard_start_menu_roots() {
        let user = StartMenuRoot::user(r"C:\Users\Test\AppData\Roaming");
        assert!(user
            .path
            .ends_with(r"Microsoft\Windows\Start Menu\Programs")
            || user.path.ends_with("Microsoft/Windows/Start Menu/Programs"));
        let machine = StartMenuRoot::machine(r"C:\ProgramData");
        assert!(machine.path.ends_with("Programs"));
    }

    #[test]
    fn detects_lnk_and_url_shortcuts() {
        assert!(is_shortcut_file(Path::new("Notepad.lnk")));
        assert!(is_shortcut_file(Path::new("Site.URL")));
        assert!(!is_shortcut_file(Path::new("readme.txt")));
        assert_eq!(shortcut_display_name(Path::new("Calculator.lnk")), "Calculator");
    }
}
