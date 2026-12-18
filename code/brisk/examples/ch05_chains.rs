//! Chapter 5: one running total, then 2, 4, 8 and 16, over 4,096 f64s
//! (32 KiB, inside L1), summed 1,000 times a run. Each total is kept alone
//! in a register (`brisk::simd::keep`), so the machine code is the one the
//! source shows: one add a number, in chains of the length we chose.
//!
//!   cargo run -q --release --example ch05_chains      (in code/)

use brisk::bench::{Bench, black_box};
use brisk::meter::group;
use brisk::simd::{sum_accs, sum_chain};

const N: usize = 4096;
const ROUNDS: usize = 1000;

fn main() {
    // 0.0, 0.5, ... 3.0, again and again: every sum is exact in f64
    let xs: Vec<f64> = (0..N).map(|i| (i % 7) as f64 * 0.5).collect();
    type Sum = fn(&[f64]) -> f64;
    let sums: [(&str, Sum); 5] = [
        ("1 running total", sum_chain),
        ("2 running totals", sum_accs::<2>),
        ("4 running totals", sum_accs::<4>),
        ("8 running totals", sum_accs::<8>),
        ("16 running totals", sum_accs::<16>),
    ];
    let answer = sum_chain(&xs);
    let same = sums.iter().all(|(_, f)| f(&xs) == answer);
    println!(
        "{} numbers, {} bytes, sum {answer}, the same from every loop: {}",
        group(N as u64),
        group((N * size_of::<f64>()) as u64),
        if same { "yes" } else { "NO" }
    );
    let b = Bench::from_env();
    let ops = (N * ROUNDS) as u64;
    for (name, f) in sums {
        let r = b.run_unflagged(name, ops, || {
            let mut s = 0.0;
            for _ in 0..ROUNDS {
                s += f(black_box(&xs));
            }
            s
        });
        println!("{r}");
    }
}
