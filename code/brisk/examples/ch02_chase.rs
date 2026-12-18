//! The latency staircase: a pointer chase (one node every 128 bytes, one
//! shuffled loop through all of them) over working sets from 16 KiB to
//! 256 MiB. Each step waits for the one before, so ns/op is the time of
//! one load.
//!
//!   cargo run -q --release --example ch02_chase          (in code/)
//!   cargo run -q --release --example ch02_chase -- 64    (stop at 64 MiB)
use brisk::bench::Bench;
use brisk::memory::{Order, Walk};

fn label(bytes: usize) -> String {
    if bytes >= 1 << 20 {
        format!("{} MiB", bytes >> 20)
    } else {
        format!("{} KiB", bytes >> 10)
    }
}

fn main() {
    let max_mib: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(256);
    let kib = [16, 32, 64, 96, 128, 160, 192, 256, 512];
    let mib = [1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 128, 256];
    let sizes = kib
        .iter()
        .map(|k| k << 10)
        .chain(mib.iter().filter(|&&m| m <= max_mib).map(|m| m << 20));
    let bench = Bench::from_env();
    for bytes in sizes {
        let mut w = Walk::lines(bytes, Order::Random, "fennick");
        // write every word once: the memory is ours before the clock starts
        w.touch();
        let steps: u64 = if bytes > 16 << 20 { 2 << 20 } else { 8 << 20 };
        let r = bench.run_unflagged(
            &format!("chase {}", label(bytes)),
            steps,
            || w.chase(steps),
        );
        println!("{r}");
    }
}
