//! Start Menu shortcut helpers and search. Directory walking lives in the Windows binary.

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

/// Case-insensitive substring match. An empty query keeps the browsable list.
pub fn start_item_matches(name: &str, query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    name.to_lowercase().contains(&query.to_lowercase())
}

pub fn filter_start_indices(names: &[impl AsRef<str>], query: &str) -> Vec<usize> {
    names
        .iter()
        .enumerate()
        .filter(|(_, name)| start_item_matches(name.as_ref(), query))
        .map(|(index, _)| index)
        .collect()
}

/// Keyboard focus inside the Start popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartFocus {
    #[default]
    Search,
    Item(usize),
    LogOff,
    Restart,
    ShutDown,
    LaunchExplorer,
}

impl StartFocus {
    pub fn next(self, visible_items: usize) -> Self {
        match self {
            Self::Search if visible_items > 0 => Self::Item(0),
            Self::Search => Self::LogOff,
            Self::Item(index) if index + 1 < visible_items => Self::Item(index + 1),
            Self::Item(_) => Self::LogOff,
            Self::LogOff => Self::Restart,
            Self::Restart => Self::ShutDown,
            Self::ShutDown => Self::LaunchExplorer,
            Self::LaunchExplorer => Self::Search,
        }
    }

    pub fn prev(self, visible_items: usize) -> Self {
        match self {
            Self::Search => Self::LaunchExplorer,
            Self::Item(0) => Self::Search,
            Self::Item(index) => Self::Item(index - 1),
            Self::LogOff if visible_items > 0 => Self::Item(visible_items - 1),
            Self::LogOff => Self::Search,
            Self::Restart => Self::LogOff,
            Self::ShutDown => Self::Restart,
            Self::LaunchExplorer => Self::ShutDown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_standard_start_menu_roots() {
        let user = StartMenuRoot::user(r"C:\Users\Test\AppData\Roaming");
        assert!(
            user.path
                .ends_with(r"Microsoft\Windows\Start Menu\Programs")
                || user.path.ends_with("Microsoft/Windows/Start Menu/Programs")
        );
        let machine = StartMenuRoot::machine(r"C:\ProgramData");
        assert!(machine.path.ends_with("Programs"));
    }

    #[test]
    fn detects_lnk_and_url_shortcuts() {
        assert!(is_shortcut_file(Path::new("Notepad.lnk")));
        assert!(is_shortcut_file(Path::new("Site.URL")));
        assert!(!is_shortcut_file(Path::new("readme.txt")));
        assert_eq!(
            shortcut_display_name(Path::new("Calculator.lnk")),
            "Calculator"
        );
    }

    #[test]
    fn empty_query_keeps_the_browse_list() {
        let names = ["記事本", "設定", "檔案總管"];
        assert_eq!(filter_start_indices(&names, "  "), vec![0, 1, 2]);
    }

    #[test]
    fn search_matches_ascii_and_cjk_substrings() {
        let names = ["Notepad", "記事本", "Settings"];
        assert_eq!(filter_start_indices(&names, "note"), vec![0]);
        assert_eq!(filter_start_indices(&names, "事"), vec![1]);
        assert!(filter_start_indices(&names, "xyz").is_empty());
    }

    #[test]
    fn keyboard_focus_walks_search_list_and_power_actions() {
        assert_eq!(StartFocus::Search.next(2), StartFocus::Item(0));
        assert_eq!(StartFocus::Item(1).next(2), StartFocus::LogOff);
        assert_eq!(StartFocus::LaunchExplorer.next(2), StartFocus::Search);
        assert_eq!(StartFocus::Search.prev(2), StartFocus::LaunchExplorer);
        assert_eq!(StartFocus::Item(0).prev(2), StartFocus::Search);
    }
}
