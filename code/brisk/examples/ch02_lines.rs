//! Memory moves in lines: add one 8-byte number every STRIDE bytes of an
//! array, over 8 MiB (in L2 on an M4 Pro) and over 256 MiB (main memory).
//! The loads do not wait for each other, so the time per load says how
//! many lines each one brings in. Each timed run makes passes over 1 GiB
//! in all (128 passes over 8 MiB, 4 over 256 MiB), long enough for the
//! core's clock to settle.
//!
//!   cargo run -q --release --example ch02_lines        (in code/)
use brisk::bench::{Bench, black_box};
use brisk::memory::strided_sum;

fn main() {
    let bench = Bench::from_env();
    for (size, bytes) in [("8 MiB", 8usize << 20), ("256 MiB", 256 << 20)] {
        let data: Vec<u64> = (0..bytes as u64 / 8).collect();
        let passes = (1usize << 30) / bytes;
        for stride in [8, 16, 32, 64, 128, 256, 512, 1024] {
            let loads = (passes * bytes / stride) as u64;
            let name = format!("stride {stride} B over {size}");
            let r = bench.run_unflagged(&name, loads, || {
                (0..passes).fold(0u64, |s, _| {
                    s ^ strided_sum(black_box(&data), black_box(stride))
                })
            });
            println!("{r}");
        }
    }
}
