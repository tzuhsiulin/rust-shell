//! Guard liveness. A slow start is not a crash (WinRust #4162).

/// Observable facts the guard may use. Window presence is recorded for logs
/// and is never a restart trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LivenessSample {
    pub process_running: bool,
    pub mutex_held: bool,
    pub window_present: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    Alive,
    Starting,
    Dead,
}

/// Decide whether the shell is alive.
///
/// The process handle is authoritative. The single-instance mutex covers the
/// gap before the process handle is visible. A missing window does not mean
/// the process died.
pub fn judge_liveness(sample: LivenessSample) -> Liveness {
    if sample.process_running {
        Liveness::Alive
    } else if sample.mutex_held {
        Liveness::Starting
    } else {
        Liveness::Dead
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_start_without_a_window_is_still_alive_when_the_process_runs() {
        let sample = LivenessSample {
            process_running: true,
            mutex_held: true,
            window_present: false,
        };
        assert_eq!(judge_liveness(sample), Liveness::Alive);
    }

    #[test]
    fn mutex_without_a_process_handle_counts_as_starting() {
        let sample = LivenessSample {
            process_running: false,
            mutex_held: true,
            window_present: false,
        };
        assert_eq!(judge_liveness(sample), Liveness::Starting);
    }

    #[test]
    fn missing_window_alone_does_not_mark_the_shell_dead() {
        let still_up = LivenessSample {
            process_running: true,
            mutex_held: false,
            window_present: false,
        };
        assert_eq!(judge_liveness(still_up), Liveness::Alive);

        let gone = LivenessSample {
            process_running: false,
            mutex_held: false,
            window_present: true,
        };
        assert_eq!(judge_liveness(gone), Liveness::Dead);
    }
}
