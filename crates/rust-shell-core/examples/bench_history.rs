use rust_shell_core::{history_exceeds_budget, prune_start_history};
use std::time::Instant;

fn main() {
    let starts: Vec<u64> = (0..10_000).collect();
    let mut times = Vec::new();
    for _ in 0..7 {
        let started = Instant::now();
        let kept = prune_start_history(&starts, 10_000, 120);
        let _ = history_exceeds_budget(&kept, 10_000, 120, 3);
        times.push(started.elapsed().as_micros());
    }
    times.sort_unstable();
    println!(
        "history_10k_us median={} min={} max={} runs={}",
        times[3],
        times[0],
        times[6],
        times.len()
    );
}
