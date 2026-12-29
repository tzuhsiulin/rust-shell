//! Crash-loop policy used by `rust-shell-guard`.
//!
//! Default: more than 3 starts in 120 seconds falls back to Explorer, matching
//! the public WinRust supervisor threshold. Both values are configurable.

use std::time::{Duration, Instant};

/// How the guard should treat the next `rust-shell.exe` start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashDecision {
    /// Launch or relaunch the shell.
    Allow,
    /// Too many starts in the window, or the process died immediately.
    FallbackExplorer,
}

/// Configurable restart budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrashPolicy {
    /// Starts allowed inside [`Self::window`]. A further start falls back.
    pub max_starts: u32,
    /// Sliding window for counting starts.
    pub window: Duration,
    /// If the shell exits before this duration, count it as an early crash.
    pub early_exit: Duration,
}

impl Default for CrashPolicy {
    fn default() -> Self {
        Self {
            max_starts: 3,
            window: Duration::from_secs(120),
            early_exit: Duration::from_secs(8),
        }
    }
}

impl CrashPolicy {
    pub fn from_env_or_default() -> Self {
        let mut policy = Self::default();
        if let Ok(value) = std::env::var("RUST_SHELL_MAX_STARTS") {
            if let Ok(parsed) = value.parse::<u32>() {
                if parsed > 0 {
                    policy.max_starts = parsed;
                }
            }
        }
        if let Ok(value) = std::env::var("RUST_SHELL_WINDOW_SECS") {
            if let Ok(parsed) = value.parse::<u64>() {
                if parsed > 0 {
                    policy.window = Duration::from_secs(parsed);
                }
            }
        }
        if let Ok(value) = std::env::var("RUST_SHELL_EARLY_EXIT_SECS") {
            if let Ok(parsed) = value.parse::<u64>() {
                policy.early_exit = Duration::from_secs(parsed);
            }
        }
        policy
    }
}

/// Counts starts and classifies exits.
#[derive(Debug, Clone)]
pub struct CrashTracker {
    policy: CrashPolicy,
    starts: u32,
    window_start: Instant,
}

impl CrashTracker {
    pub fn new(policy: CrashPolicy, now: Instant) -> Self {
        Self {
            policy,
            starts: 0,
            window_start: now,
        }
    }

    pub fn policy(&self) -> CrashPolicy {
        self.policy
    }

    /// Record an attempted start. Returns whether the guard may launch.
    pub fn on_start(&mut self, now: Instant) -> CrashDecision {
        if now.saturating_duration_since(self.window_start) > self.policy.window {
            self.starts = 0;
            self.window_start = now;
        }
        self.starts = self.starts.saturating_add(1);
        if self.starts > self.policy.max_starts {
            CrashDecision::FallbackExplorer
        } else {
            CrashDecision::Allow
        }
    }

    /// Classify a process exit. Early exits consume the budget immediately.
    pub fn on_exit(&mut self, ran_for: Duration, now: Instant) -> CrashDecision {
        if ran_for < self.policy.early_exit {
            return self.on_start(now);
        }
        CrashDecision::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_than_three_starts_in_two_minutes_falls_back() {
        let t0 = Instant::now();
        let mut tracker = CrashTracker::new(CrashPolicy::default(), t0);
        assert_eq!(tracker.on_start(t0), CrashDecision::Allow);
        assert_eq!(
            tracker.on_start(t0 + Duration::from_secs(10)),
            CrashDecision::Allow
        );
        assert_eq!(
            tracker.on_start(t0 + Duration::from_secs(20)),
            CrashDecision::Allow
        );
        assert_eq!(
            tracker.on_start(t0 + Duration::from_secs(30)),
            CrashDecision::FallbackExplorer
        );
    }

    #[test]
    fn window_reset_allows_starts_again() {
        let t0 = Instant::now();
        let mut tracker = CrashTracker::new(CrashPolicy::default(), t0);
        for offset in [0, 5, 10] {
            assert_eq!(
                tracker.on_start(t0 + Duration::from_secs(offset)),
                CrashDecision::Allow
            );
        }
        assert_eq!(
            tracker.on_start(t0 + Duration::from_secs(121)),
            CrashDecision::Allow
        );
    }

    #[test]
    fn early_exit_counts_as_another_start() {
        let t0 = Instant::now();
        let mut tracker = CrashTracker::new(CrashPolicy::default(), t0);
        assert_eq!(tracker.on_start(t0), CrashDecision::Allow);
        assert_eq!(
            tracker.on_exit(Duration::from_secs(1), t0 + Duration::from_secs(1)),
            CrashDecision::Allow
        );
        assert_eq!(
            tracker.on_exit(Duration::from_secs(1), t0 + Duration::from_secs(2)),
            CrashDecision::Allow
        );
        assert_eq!(
            tracker.on_exit(Duration::from_secs(1), t0 + Duration::from_secs(3)),
            CrashDecision::FallbackExplorer
        );
    }

    #[test]
    fn healthy_exit_does_not_consume_budget() {
        let t0 = Instant::now();
        let mut tracker = CrashTracker::new(CrashPolicy::default(), t0);
        assert_eq!(tracker.on_start(t0), CrashDecision::Allow);
        assert_eq!(
            tracker.on_exit(Duration::from_secs(30), t0 + Duration::from_secs(30)),
            CrashDecision::Allow
        );
    }
}
