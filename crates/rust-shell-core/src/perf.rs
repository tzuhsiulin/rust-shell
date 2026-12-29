//! Host-side budgets for hot-path policy. Windows process metrics live in CI.

/// Maximum microseconds allowed for filtering 10_000 window snapshots.
/// The budget catches accidental quadratic work. It is not a microbenchmark.
pub const FILTER_10K_BUDGET_US: u128 = 20_000;

/// Idle shell private working set target, in bytes.
pub const IDLE_WORKING_SET_BUDGET: u64 = 30 * 1024 * 1024;

/// Cold start to visible taskbar budget, in milliseconds.
pub const COLD_START_BUDGET_MS: u64 = 1_500;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{is_taskbar_window, WindowSnapshot};
    use std::time::Instant;

    fn sample() -> WindowSnapshot {
        WindowSnapshot {
            visible: true,
            tool_window: false,
            app_window: false,
            owned: false,
            cloaked: false,
            no_activate: false,
            is_root: true,
            title_len: 8,
            is_shell_window: false,
        }
    }

    #[test]
    fn filter_ten_thousand_snapshots_stays_inside_budget() {
        let windows = vec![sample(); 10_000];
        let started = Instant::now();
        let kept = windows
            .iter()
            .copied()
            .filter(|window| is_taskbar_window(*window))
            .count();
        let elapsed = started.elapsed().as_micros();
        assert_eq!(kept, 10_000);
        assert!(
            elapsed <= FILTER_10K_BUDGET_US,
            "filter took {elapsed} us, budget {FILTER_10K_BUDGET_US} us"
        );
    }
}
