use rust_shell_core::{is_taskbar_window, WindowSnapshot};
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

fn main() {
    let windows = vec![sample(); 10_000];
    let mut times = Vec::new();
    for _ in 0..7 {
        let started = Instant::now();
        let kept = windows
            .iter()
            .copied()
            .filter(|window| is_taskbar_window(*window))
            .count();
        assert_eq!(kept, 10_000);
        times.push(started.elapsed().as_micros());
    }
    times.sort_unstable();
    println!(
        "filter_10k_us median={} min={} max={} runs={}",
        times[3],
        times[0],
        times[6],
        times.len()
    );
}
