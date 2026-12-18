//! Chapter 5: 16,384 f32s (64 KiB, inside L1) summed four ways: in the
//! order written, with sixteen running totals the compiler packs four to a
//! register, and with NEON's intrinsics, one vector total and four. Then a
//! u32 sum the compiler may reorder by itself.
//!
//!   cargo run -q --release --example ch05_sums      (in code/)

use brisk::bench::{Bench, black_box};
use brisk::meter::group;
use brisk::simd::{sum_16, sum_in_order, sum_neon1, sum_neon4, sum_u32};

const N: usize = 16_384;
const ROUNDS: usize = 4000;

fn main() {
    let xs: Vec<f32> = (0..N).map(|i| (i % 7) as f32 * 0.5).collect();
    let us: Vec<u32> = (0..N as u32).map(|i| i % 7).collect();
    type Sum = fn(&[f32]) -> f32;
    let sums: [(&str, Sum); 4] = [
        ("f32, in order", sum_in_order),
        ("f32, 16 running totals", sum_16),
        ("f32, NEON, 1 vector total", sum_neon1),
        ("f32, NEON, 4 vector totals", sum_neon4),
    ];
    let answers: Vec<f32> = sums.iter().map(|(_, f)| f(&xs)).collect();
    println!(
        "{} numbers, {} bytes, sums {:?}, u32 sum {}",
        group(N as u64),
        group((N * size_of::<f32>()) as u64),
        answers,
        sum_u32(&us)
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
    let r = b.run_unflagged("u32, in order", ops, || {
        let mut s = 0u32;
        for _ in 0..ROUNDS {
            s = s.wrapping_add(sum_u32(black_box(&us)));
        }
        s
    });
    println!("{r}");
}
