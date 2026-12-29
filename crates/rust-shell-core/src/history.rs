//! Persisted shell start times so a guard restart cannot reset the crash budget.

/// Parse unix-second timestamps, one per line. Invalid lines are ignored.
pub fn parse_start_history(text: &str) -> Vec<u64> {
    text.lines()
        .filter_map(|line| line.trim().parse::<u64>().ok())
        .collect()
}

pub fn format_start_history(starts: &[u64]) -> String {
    let mut out = String::new();
    for stamp in starts {
        out.push_str(&stamp.to_string());
        out.push('\n');
    }
    out
}

/// Keep timestamps that still fall inside the crash window.
pub fn prune_start_history(starts: &[u64], now: u64, window_secs: u64) -> Vec<u64> {
    starts
        .iter()
        .copied()
        .filter(|stamp| now.saturating_sub(*stamp) <= window_secs)
        .collect()
}

pub fn history_exceeds_budget(starts: &[u64], now: u64, window_secs: u64, max_starts: u32) -> bool {
    prune_start_history(starts, now, window_secs).len() as u32 > max_starts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persisted_starts_inside_the_window_still_count_after_restart() {
        let starts = parse_start_history("100\n110\n120\nbad\n");
        assert_eq!(starts, vec![100, 110, 120]);
        assert!(!history_exceeds_budget(&starts, 130, 120, 3));
        let next = {
            let mut kept = prune_start_history(&starts, 130, 120);
            kept.push(130);
            kept
        };
        assert!(history_exceeds_budget(&next, 130, 120, 3));
    }

    #[test]
    fn old_starts_fall_out_of_the_window() {
        let starts = vec![1, 2, 3, 200];
        assert_eq!(prune_start_history(&starts, 200, 120), vec![200]);
        assert!(!history_exceeds_budget(&starts, 200, 120, 3));
    }
}
