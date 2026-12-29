//! Start Menu shortcut helpers and search. Directory walking lives in the Windows binary.

use std::path::{Path, PathBuf};

/// Wrap a pinned-tile label onto at most two lines.
///
/// Line 1 takes as many whole words as fit. A single word wider than the cell
/// falls back to a character break. Callers ellipsize line 2.
pub fn wrap_tile_label(
    text: &str,
    width: i32,
    mut measure: impl FnMut(&str) -> i32,
) -> (String, Option<String>) {
    let text = text.trim();
    if text.is_empty() {
        return (String::new(), None);
    }
    if measure(text) <= width {
        return (text.to_string(), None);
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= 1 {
        return split_wide_word(text, width, &mut measure);
    }
    let mut first = String::new();
    let mut consumed = 0usize;
    for (index, word) in words.iter().enumerate() {
        let candidate = if first.is_empty() {
            (*word).to_string()
        } else {
            format!("{first} {word}")
        };
        if measure(&candidate) <= width {
            first = candidate;
            consumed = index + 1;
        } else {
            break;
        }
    }
    if consumed == 0 {
        let (head, tail) = split_wide_word(words[0], width, &mut measure);
        let mut rest = tail.unwrap_or_default();
        let remain = words[1..].join(" ");
        if !remain.is_empty() {
            if !rest.is_empty() {
                rest.push(' ');
            }
            rest.push_str(&remain);
        }
        return if rest.is_empty() {
            (head, None)
        } else {
            (head, Some(rest))
        };
    }
    let rest = words[consumed..].join(" ");
    if rest.is_empty() {
        (first, None)
    } else {
        (first, Some(rest))
    }
}

fn split_wide_word(
    word: &str,
    width: i32,
    measure: &mut impl FnMut(&str) -> i32,
) -> (String, Option<String>) {
    let chars: Vec<char> = word.chars().collect();
    if chars.is_empty() {
        return (String::new(), None);
    }
    let mut take = 1usize;
    for index in 1..=chars.len() {
        let candidate: String = chars[..index].iter().collect();
        if measure(&candidate) > width {
            break;
        }
        take = index;
    }
    let first: String = chars[..take].iter().collect();
    let rest: String = chars[take..].iter().collect();
    if rest.is_empty() {
        (first, None)
    } else {
        (first, Some(rest))
    }
}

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
        (pinned, 0, rest)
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
        assert_eq!(split_start_browse(20, false), (12, 0, 8));
        assert_eq!(split_start_browse(14, false), (12, 0, 2));
        assert_eq!(split_start_browse(3, false), (3, 0, 0));
        assert_eq!(split_start_browse(12, true), (0, 0, 12));
    }

    fn tile_measure(text: &str) -> i32 {
        text.chars()
            .map(|ch| if ch.is_ascii() { 7 } else { 12 })
            .sum()
    }

    #[test]
    fn pinned_labels_wrap_on_word_or_readable_character_bounds() {
        let width = 88;
        let (admin_first, admin_rest) =
            wrap_tile_label("Administrative Tools", width, tile_measure);
        assert_ne!(admin_first, "A");
        assert!(admin_first.chars().count() > 1);
        assert!(!admin_first.contains("dministrativ"));
        assert!(admin_rest.is_some());

        let (cosmos_first, cosmos_rest) =
            wrap_tile_label("Azure Cosmos DB Emulator", width, tile_measure);
        assert!(cosmos_first.contains(' '));
        assert_ne!(cosmos_first, "Azure");
        assert_eq!(cosmos_rest.as_deref(), Some("DB Emulator"));

        let (anaconda_first, anaconda_rest) =
            wrap_tile_label("Anaconda PowerShell Prompt", width, tile_measure);
        assert_eq!(anaconda_first, "Anaconda");
        assert_eq!(anaconda_rest.as_deref(), Some("PowerShell Prompt"));

        let (cjk_first, cjk_rest) = wrap_tile_label("系統管理工具與進階設定", width, tile_measure);
        assert!(cjk_first.chars().count() > 1);
        assert!(cjk_rest.is_some());
        assert_eq!(
            format!("{cjk_first}{}", cjk_rest.unwrap()),
            "系統管理工具與進階設定"
        );
    }
}
