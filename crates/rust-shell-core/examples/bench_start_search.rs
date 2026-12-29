use rust_shell_core::filter_start_indices;
use std::time::Instant;

fn main() {
    let names: Vec<String> = (0..2_000)
        .map(|index| format!("App {index} 記事本"))
        .collect();
    let mut times = Vec::new();
    for _ in 0..7 {
        let started = Instant::now();
        let hits = filter_start_indices(&names, "記事");
        assert_eq!(hits.len(), 2_000);
        times.push(started.elapsed().as_micros());
    }
    times.sort_unstable();
    println!(
        "start_search_2k_us median={} min={} max={} runs={}",
        times[3], times[0], times[6], times.len()
    );
}
