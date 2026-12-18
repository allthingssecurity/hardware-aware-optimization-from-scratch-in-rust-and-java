//! Chapter 5: where an f32 stops counting. First 1.0 added 20,000,000
//! times; then 67,108,864 (2^26) numbers 0, 0.5, 1.0, ... 3.0, again and
//! again, summed in order, with sixteen running totals, with NEON, and in
//! f64 for the exact answer.
//!
//!   cargo run -q --release --example ch05_float      (in code/)

use brisk::bench::black_box;
use brisk::meter::group;
use brisk::simd::{sum_16, sum_in_order, sum_neon4};

fn main() {
    let mut count = 0.0f32;
    for _ in 0..20_000_000 {
        count = black_box(count) + 1.0;
    }
    println!("1.0 added 20,000,000 times: {count:.0}");
    let n = 1usize << 26;
    let xs: Vec<f32> = (0..n).map(|i| (i % 7) as f32 * 0.5).collect();
    let exact: f64 = xs.iter().map(|&x| x as f64).sum();
    println!("{} numbers from 0 to 3 in steps of 0.5", group(n as u64));
    println!("f64, in order (exact): {exact:.0}");
    // {:.0}: the float's exact value as a whole number (plain {} would
    // print the shortest digits that read back as the same float)
    println!("f32, in order: {:.0}", sum_in_order(&xs));
    println!("f32, 16 running totals: {:.0}", sum_16(&xs));
    println!("f32, NEON, 4 vector totals: {:.0}", sum_neon4(&xs));
}
