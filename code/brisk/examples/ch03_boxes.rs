//! Chapter 3, the first run: the same 4,000,000 prices summed three ways.
//!
//!   cargo run -q --release --example ch03_boxes      (in code/)
//!
//! 1. `Vec<u64>`: the prices themselves, side by side.
//! 2. `Vec<Box<u64>>`: one pointer per price, each price in its own small
//!    block on the heap, the blocks in the order they were made.
//! 3. The same boxes after a shuffle of the vector: no price moves, no
//!    block moves; only the order of the pointers changes.
//!
//! The sum is the same every time; the program checks it.

use brisk::bench::{Bench, black_box};
use brisk::ticks::Rng;

const N: usize = 4_000_000;

/// Add the prices up, reading each from where it sits in the vector.
#[inline(never)]
fn sum_flat(prices: &[u64]) -> u64 {
    prices.iter().sum()
}

/// Add the prices up, following each pointer to its block.
#[inline(never)]
fn sum_boxed(prices: &[Box<u64>]) -> u64 {
    prices.iter().map(|b| **b).sum()
}

/// The address of a box's block, as a number.
fn addr(b: &u64) -> usize {
    b as *const u64 as usize
}

/// The median distance in bytes between each box's block and the next
/// one's, forwards or backwards.
fn median_gap(boxes: &[Box<u64>]) -> usize {
    let mut gaps: Vec<usize> = boxes
        .windows(2)
        .map(|w| addr(&w[1]).abs_diff(addr(&w[0])))
        .collect();
    gaps.sort_unstable();
    gaps[gaps.len() / 2]
}

fn main() {
    let flat: Vec<u64> = (0..N as u64).map(|i| 1_000_000 + i).collect();
    let mut boxed: Vec<Box<u64>> = flat.iter().map(|&p| Box::new(p)).collect();
    println!(
        "{} prices; size_of u64 {} bytes, size_of Box<u64> {} bytes",
        brisk::meter::group(N as u64),
        size_of::<u64>(),
        size_of::<Box<u64>>()
    );
    println!(
        "boxes in the order they were made: the median gap between \
         neighbours' blocks is {} bytes",
        median_gap(&boxed)
    );
    let b = Bench::from_env();
    let want = sum_flat(&flat);
    let ops = N as u64;
    println!(
        "{}",
        b.run_unflagged("Vec<u64>", ops, || sum_flat(black_box(&flat)))
    );
    println!(
        "{}",
        b.run_unflagged("Vec<Box<u64>>, in order", ops, || {
            sum_boxed(black_box(&boxed))
        })
    );
    // Fisher-Yates with the book's seed: every order equally likely, and
    // the same shuffle on every machine.
    let mut rng = Rng::from_seed("fennick");
    for i in (1..N).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        boxed.swap(i, j);
    }
    println!(
        "after the shuffle, the median gap is {} bytes",
        brisk::meter::group(median_gap(&boxed) as u64)
    );
    println!(
        "{}",
        b.run_unflagged("Vec<Box<u64>>, shuffled", ops, || {
            sum_boxed(black_box(&boxed))
        })
    );
    let same = sum_boxed(&boxed) == want;
    println!("sum {want} every time: {}", if same { "yes" } else { "NO" });
}
