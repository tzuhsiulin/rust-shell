//! All apps grouping for the Start popup.
//!
//! Latin names group under A-Z. CJK names group under the Zhuyin initial of
//! the first character, which is the zh-TW All apps order.

use crate::start_menu::sort_start_indices;
use std::cmp::Ordering;

const ZHUYIN_START: u32 = 0x4E00;
const ZHUYIN_TABLE: &[u8] = include_bytes!("zhuyin.bin");

/// Bopomofo initials and medial/rhyme fallbacks used as group keys.
pub const ZHUYIN_GROUPS: &[char] = &[
    'ㄅ', 'ㄆ', 'ㄇ', 'ㄈ', 'ㄉ', 'ㄊ', 'ㄋ', 'ㄌ', 'ㄍ', 'ㄎ', 'ㄏ', 'ㄐ', 'ㄑ', 'ㄒ', 'ㄓ', 'ㄔ',
    'ㄕ', 'ㄖ', 'ㄗ', 'ㄘ', 'ㄙ', 'ㄧ', 'ㄨ', 'ㄩ', 'ㄚ', 'ㄛ', 'ㄜ', 'ㄝ', 'ㄞ', 'ㄟ', 'ㄠ', 'ㄡ',
    'ㄢ', 'ㄣ', 'ㄤ', 'ㄥ', 'ㄦ',
];

/// Jump-grid Bopomofo keys: 21 initials plus the zero-initial medials.
pub const ZHUYIN_JUMP: &[char] = &[
    'ㄅ', 'ㄆ', 'ㄇ', 'ㄈ', 'ㄉ', 'ㄊ', 'ㄋ', 'ㄌ', 'ㄍ', 'ㄎ', 'ㄏ', 'ㄐ', 'ㄑ', 'ㄒ', 'ㄓ', 'ㄔ',
    'ㄕ', 'ㄖ', 'ㄗ', 'ㄘ', 'ㄙ', 'ㄧ', 'ㄨ', 'ㄩ',
];

pub const JUMP_LATIN_COUNT: usize = 26;
pub const JUMP_LATIN_BLOCK: usize = JUMP_LATIN_COUNT + 1;
pub const JUMP_EMPTY_ALPHA: u32 = 97;
pub const JUMP_ENABLED_ALPHA: u32 = 230;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllAppsGroup {
    Other,
    Latin(char),
    Zhuyin(char),
}

impl AllAppsGroup {
    fn sort_key(self) -> (u8, u8) {
        match self {
            Self::Latin(letter) => (0, letter as u8),
            Self::Zhuyin(initial) => (
                1,
                ZHUYIN_GROUPS
                    .iter()
                    .position(|group| *group == initial)
                    .unwrap_or(u8::MAX as usize) as u8,
            ),
            Self::Other => (2, 0),
        }
    }
}

impl PartialOrd for AllAppsGroup {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AllAppsGroup {
    fn cmp(&self, other: &Self) -> Ordering {
        self.sort_key().cmp(&other.sort_key())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllAppsRow {
    Header(AllAppsGroup),
    App(usize),
}

impl AllAppsGroup {
    pub fn label(self) -> String {
        match self {
            Self::Other => "#".to_string(),
            Self::Latin(letter) | Self::Zhuyin(letter) => letter.to_string(),
        }
    }
}

pub fn all_apps_group(name: &str) -> AllAppsGroup {
    let Some(first) = name.chars().find(|ch| !ch.is_whitespace()) else {
        return AllAppsGroup::Other;
    };
    if first.is_ascii_alphabetic() {
        return AllAppsGroup::Latin(first.to_ascii_uppercase());
    }
    if let Some(initial) = zhuyin_initial(first) {
        return AllAppsGroup::Zhuyin(initial);
    }
    AllAppsGroup::Other
}

pub fn zhuyin_initial(ch: char) -> Option<char> {
    let cp = ch as u32;
    if !(ZHUYIN_START..=0x9FFF).contains(&cp) {
        return None;
    }
    let index = ZHUYIN_TABLE[(cp - ZHUYIN_START) as usize];
    ZHUYIN_GROUPS.get(index as usize).copied()
}

pub fn sort_all_apps_indices(names: &[impl AsRef<str>], indices: &mut [usize]) {
    indices.sort_by(|left, right| {
        all_apps_group(names[*left].as_ref())
            .cmp(&all_apps_group(names[*right].as_ref()))
            .then_with(|| {
                names[*left]
                    .as_ref()
                    .to_lowercase()
                    .cmp(&names[*right].as_ref().to_lowercase())
            })
            .then(left.cmp(right))
    });
}

pub fn all_apps_rows(names: &[impl AsRef<str>], visible: &[usize]) -> Vec<AllAppsRow> {
    let mut rows = Vec::new();
    let mut last = None;
    for (visible_index, item_index) in visible.iter().enumerate() {
        let Some(name) = names.get(*item_index) else {
            continue;
        };
        let group = all_apps_group(name.as_ref());
        if last != Some(group) {
            rows.push(AllAppsRow::Header(group));
            last = Some(group);
        }
        rows.push(AllAppsRow::App(visible_index));
    }
    rows
}

pub fn all_apps_groups(rows: &[AllAppsRow]) -> Vec<AllAppsGroup> {
    rows.iter()
        .filter_map(|row| match row {
            AllAppsRow::Header(group) => Some(*group),
            AllAppsRow::App(_) => None,
        })
        .collect()
}

pub fn jump_keys(present: &[AllAppsGroup]) -> Vec<AllAppsGroup> {
    let mut keys: Vec<AllAppsGroup> = ('A'..='Z').map(AllAppsGroup::Latin).collect();
    keys.push(AllAppsGroup::Other);
    for initial in ZHUYIN_JUMP {
        keys.push(AllAppsGroup::Zhuyin(*initial));
    }
    for group in present {
        if let AllAppsGroup::Zhuyin(initial) = group {
            if !ZHUYIN_JUMP.contains(initial) {
                keys.push(*group);
            }
        }
    }
    keys
}

pub fn jump_key_enabled(keys: &[AllAppsGroup], present: &[AllAppsGroup], index: usize) -> bool {
    keys.get(index).is_some_and(|group| present.contains(group))
}

pub fn next_enabled_jump_key(
    keys: &[AllAppsGroup],
    present: &[AllAppsGroup],
    current: Option<usize>,
    forward: bool,
) -> Option<usize> {
    if keys.is_empty() {
        return None;
    }
    let len = keys.len();
    let start = match current {
        Some(index) => index % len,
        None if forward => len - 1,
        None => 0,
    };
    for step in 1..=len {
        let index = if forward {
            (start + step) % len
        } else {
            (start + len - (step % len)) % len
        };
        if jump_key_enabled(keys, present, index) {
            return Some(index);
        }
    }
    None
}

/// Keep the existing A-Z helper available for search results.
pub fn sort_search_indices(names: &[impl AsRef<str>], indices: &mut [usize]) {
    sort_start_indices(names, indices);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_and_zhuyin_groups_cover_preview_names() {
        assert_eq!(all_apps_group("Microsoft Store"), AllAppsGroup::Latin('M'));
        assert_eq!(all_apps_group("記事本"), AllAppsGroup::Zhuyin('ㄐ'));
        assert_eq!(all_apps_group("設定"), AllAppsGroup::Zhuyin('ㄕ'));
        assert_eq!(all_apps_group("檔案總管"), AllAppsGroup::Zhuyin('ㄉ'));
        assert_eq!(all_apps_group("郵件"), AllAppsGroup::Zhuyin('ㄧ'));
        assert_eq!(all_apps_group("123"), AllAppsGroup::Other);
    }

    #[test]
    fn zhuyin_groups_follow_bopomofo_order() {
        let names = [
            "剪取工具",
            "命令提示字元",
            "記事本",
            "字元對應表",
            "Microsoft Store",
        ];
        let mut visible = vec![0, 1, 2, 3, 4];
        sort_all_apps_indices(&names, &mut visible);
        let rows = all_apps_rows(&names, &visible);
        let groups = all_apps_groups(&rows);
        assert_eq!(
            groups,
            vec![
                AllAppsGroup::Latin('M'),
                AllAppsGroup::Zhuyin('ㄇ'),
                AllAppsGroup::Zhuyin('ㄐ'),
                AllAppsGroup::Zhuyin('ㄗ'),
            ]
        );
        assert!(AllAppsGroup::Zhuyin('ㄇ') < AllAppsGroup::Zhuyin('ㄐ'));
        assert!(AllAppsGroup::Zhuyin('ㄐ') < AllAppsGroup::Zhuyin('ㄗ'));
        assert_eq!(names[visible[1]], "命令提示字元");
        assert_eq!(names[visible[2]], "剪取工具");
        assert_eq!(names[visible[3]], "記事本");
        assert_eq!(names[visible[4]], "字元對應表");
    }

    #[test]
    fn jump_keys_keep_empty_bopomofo_and_latin() {
        let keys = jump_keys(&[AllAppsGroup::Latin('M'), AllAppsGroup::Zhuyin('ㄇ')]);
        assert_eq!(
            keys.iter()
                .filter(|key| matches!(key, AllAppsGroup::Latin(_)))
                .count(),
            26
        );
        for initial in ZHUYIN_JUMP {
            assert!(keys.contains(&AllAppsGroup::Zhuyin(*initial)));
        }
        assert!(keys.contains(&AllAppsGroup::Zhuyin('ㄆ')));
        assert!(keys.contains(&AllAppsGroup::Other));
        assert_eq!(
            &keys[..JUMP_LATIN_COUNT],
            &('A'..='Z').map(AllAppsGroup::Latin).collect::<Vec<_>>()
        );
        assert_eq!(keys[JUMP_LATIN_COUNT], AllAppsGroup::Other);
        assert_eq!(JUMP_LATIN_BLOCK, 27);
        assert_eq!(keys[JUMP_LATIN_BLOCK], AllAppsGroup::Zhuyin('ㄅ'));
        let zhuyin: Vec<char> = keys
            .iter()
            .filter_map(|key| match key {
                AllAppsGroup::Zhuyin(initial) => Some(*initial),
                _ => None,
            })
            .collect();
        assert_eq!(&zhuyin[..ZHUYIN_JUMP.len()], ZHUYIN_JUMP);
    }

    #[test]
    fn jump_focus_skips_empty_keys() {
        let present = [
            AllAppsGroup::Latin('M'),
            AllAppsGroup::Latin('S'),
            AllAppsGroup::Latin('W'),
        ];
        let keys = jump_keys(&present);
        assert!(!jump_key_enabled(&keys, &present, 0));
        assert!(jump_key_enabled(&keys, &present, 12));
        assert_eq!(next_enabled_jump_key(&keys, &present, None, true), Some(12));
        assert_eq!(
            next_enabled_jump_key(&keys, &present, Some(12), true),
            Some(18)
        );
        assert_eq!(
            next_enabled_jump_key(&keys, &present, Some(18), true),
            Some(22)
        );
        assert_eq!(
            next_enabled_jump_key(&keys, &present, Some(22), true),
            Some(12)
        );
        assert_eq!(
            next_enabled_jump_key(&keys, &present, Some(12), false),
            Some(22)
        );
    }

    #[test]
    fn all_apps_rows_insert_headers_when_the_group_changes() {
        let names = ["WordPad", "記事本", "Microsoft Store", "設定"];
        let mut visible = vec![0, 1, 2, 3];
        sort_all_apps_indices(&names, &mut visible);
        let rows = all_apps_rows(&names, &visible);
        assert_eq!(
            rows,
            vec![
                AllAppsRow::Header(AllAppsGroup::Latin('M')),
                AllAppsRow::App(0),
                AllAppsRow::Header(AllAppsGroup::Latin('W')),
                AllAppsRow::App(1),
                AllAppsRow::Header(AllAppsGroup::Zhuyin('ㄐ')),
                AllAppsRow::App(2),
                AllAppsRow::Header(AllAppsGroup::Zhuyin('ㄕ')),
                AllAppsRow::App(3),
            ]
        );
    }
}
