//! Recently launched Start apps, stored as one path per line.

pub const RECENT_APP_LIMIT: usize = 8;

pub fn parse_recent_apps(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let path = line.trim();
        if path.is_empty() || out.iter().any(|seen| seen == path) {
            continue;
        }
        out.push(path.to_string());
        if out.len() == RECENT_APP_LIMIT {
            break;
        }
    }
    out
}

pub fn format_recent_apps(paths: &[String]) -> String {
    let mut out = String::new();
    for path in paths.iter().take(RECENT_APP_LIMIT) {
        out.push_str(path);
        out.push('\n');
    }
    out
}

pub fn record_recent_app(paths: &[String], launched: &str) -> Vec<String> {
    let mut out = vec![launched.to_string()];
    for path in paths {
        if path != launched {
            out.push(path.clone());
        }
        if out.len() == RECENT_APP_LIMIT {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_apps_keep_launch_order_and_drop_duplicates() {
        let parsed = parse_recent_apps("C:\\a.lnk\n\nC:\\b.lnk\nC:\\a.lnk\n");
        assert_eq!(parsed, vec!["C:\\a.lnk", "C:\\b.lnk"]);
        let next = record_recent_app(&parsed, "C:\\b.lnk");
        assert_eq!(next, vec!["C:\\b.lnk", "C:\\a.lnk"]);
        assert_eq!(format_recent_apps(&next), "C:\\b.lnk\nC:\\a.lnk\n");
    }
}
