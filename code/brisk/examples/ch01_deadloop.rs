//! Chapter 1, the trap: two loops the compiler can answer without running
//! them, timed as written and again with `black_box` inside the loop.
//!
//!   cargo run -q --release --example ch01_deadloop      (in code/)
//!
//! `count` adds 1, N times; `sum` adds 0, 1, 2, ... N - 1. Written plainly,
//! the release build replaces each loop with its answer (N, and a formula
//! for the sum), so the bench reports almost no time and almost no
//! instructions per iteration. With `black_box` around the number added,
//! the compiler cannot know it in advance, and the loop stays.

use brisk::bench::{Bench, black_box};

const N: u64 = 100_000_000;

/// Add 1, n times.
#[inline(never)]
fn count(n: u64) -> u64 {
    let mut c = 0;
    for _ in 0..n {
        c += 1;
    }
    c
}

/// Add 0 + 1 + 2 + ... + (n - 1).
#[inline(never)]
fn sum(n: u64) -> u64 {
    let mut s: u64 = 0;
    for i in 0..n {
        s = s.wrapping_add(i);
    }
    s
}

/// The same count, but each 1 passes through black_box first.
#[inline(never)]
fn count_kept(n: u64) -> u64 {
    let mut c = 0;
    for _ in 0..n {
        c += black_box(1);
    }
    c
}

/// The same sum, each i through black_box.
#[inline(never)]
fn sum_kept(n: u64) -> u64 {
    let mut s: u64 = 0;
    for i in 0..n {
        s = s.wrapping_add(black_box(i));
    }
    s
}

fn main() {
    let b = Bench::from_env();
    // One untimed pass of a kept loop first (about 30 ms): the plain
    // loops' own warm-up takes no time at all, and a program starts on
    // whichever core macOS chose; this gives it time to move the thread
    // to a P core after the bench asks for one.
    brisk::bench::prefer_fast_cores();
    black_box(count_kept(black_box(N)));
    // the input through black_box too: N is not a constant inside the run
    for (name, f) in [
        ("count, as written", count as fn(u64) -> u64),
        ("count, black_box", count_kept),
        ("sum, as written", sum),
        ("sum, black_box", sum_kept),
    ] {
        let r = b.run(name, N, || f(black_box(N)));
        println!("{r}");
    }
    // the answers, so a reader can see the loops agree
    println!("count = {}, sum = {}", count(N), sum(N));
}
