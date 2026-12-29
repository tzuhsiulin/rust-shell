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

/// Case-insensitive A-Z order for the All apps page.
pub fn sort_start_indices(names: &[impl AsRef<str>], indices: &mut [usize]) {
    indices.sort_by(|left, right| {
        names[*left]
            .as_ref()
            .to_lowercase()
            .cmp(&names[*right].as_ref().to_lowercase())
            .then(left.cmp(right))
    });
}

/// Split a browse list into pinned tiles, a recommended band, and the rest.
pub fn split_start_browse(visible: usize, searching: bool) -> (usize, usize, usize) {
    if searching {
        (0, 0, visible)
    } else {
        let pinned = visible.min(crate::tokens::START_PINNED_COUNT);
        let rest = visible.saturating_sub(pinned);
        let recommended = rest.min(crate::tokens::START_RECOMMENDED_COUNT);
        (pinned, recommended, rest.saturating_sub(recommended))
    }
}

/// Keyboard focus inside the Start popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartFocus {
    #[default]
    Search,
    Item(usize),
    AllApps,
    Back,
    User,
    Power,
    LogOff,
    Restart,
    ShutDown,
    LaunchExplorer,
    JumpKey(usize),
}

impl StartFocus {
    pub fn next(self, visible_items: usize, power_open: bool) -> Self {
        match self {
            Self::Search if visible_items > 0 => Self::Item(0),
            Self::Search => Self::AllApps,
            Self::Item(index) if index + 1 < visible_items => Self::Item(index + 1),
            Self::Item(_) => Self::AllApps,
            Self::AllApps => Self::User,
            Self::Back => Self::Item(0),
            Self::User => Self::Power,
            Self::Power if power_open => Self::LogOff,
            Self::Power => Self::Search,
            Self::LogOff => Self::Restart,
            Self::Restart => Self::ShutDown,
            Self::ShutDown => Self::LaunchExplorer,
            Self::LaunchExplorer => Self::Search,
            Self::JumpKey(_) => Self::Back,
        }
    }

    pub fn prev(self, visible_items: usize, power_open: bool) -> Self {
        match self {
            Self::Search if power_open => Self::LaunchExplorer,
            Self::Search => Self::Power,
            Self::Item(0) => Self::Search,
            Self::Item(index) => Self::Item(index - 1),
            Self::AllApps => {
                if visible_items > 0 {
                    Self::Item(visible_items - 1)
                } else {
                    Self::Search
                }
            }
            Self::Back => Self::Search,
            Self::User => Self::AllApps,
            Self::Power => Self::User,
            Self::LogOff => Self::Power,
            Self::Restart => Self::LogOff,
            Self::ShutDown => Self::Restart,
            Self::LaunchExplorer => Self::ShutDown,
            Self::JumpKey(_) => Self::Back,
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
        assert_eq!(StartFocus::Search.next(2, false), StartFocus::Item(0));
        assert_eq!(StartFocus::Item(1).next(2, false), StartFocus::AllApps);
        assert_eq!(StartFocus::AllApps.next(2, false), StartFocus::User);
        assert_eq!(StartFocus::User.next(2, false), StartFocus::Power);
        assert_eq!(StartFocus::Power.next(2, false), StartFocus::Search);
        assert_eq!(StartFocus::Power.next(2, true), StartFocus::LogOff);
        assert_eq!(StartFocus::LaunchExplorer.next(2, true), StartFocus::Search);
        assert_eq!(StartFocus::Search.prev(2, false), StartFocus::Power);
        assert_eq!(StartFocus::Item(0).prev(2, false), StartFocus::Search);
        assert_eq!(StartFocus::User.prev(2, false), StartFocus::AllApps);
    }

    #[test]
    fn all_apps_sort_is_case_insensitive() {
        let names = ["WordPad", "記事本", "calculator"];
        let mut indices = vec![0, 1, 2];
        sort_start_indices(&names, &mut indices);
        assert_eq!(indices, vec![2, 0, 1]);
    }

    #[test]
    fn browse_splits_into_pinned_grid_and_list() {
        assert_eq!(split_start_browse(20, false), (12, 4, 4));
        assert_eq!(split_start_browse(14, false), (12, 2, 0));
        assert_eq!(split_start_browse(3, false), (3, 0, 0));
        assert_eq!(split_start_browse(12, true), (0, 0, 12));
    }
}
