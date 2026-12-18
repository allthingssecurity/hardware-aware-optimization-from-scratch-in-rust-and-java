//! Chapter 10: the second ordering test, "store, then load". Two threads,
//! each in one round: thread A writes 1 into X and then reads Y; thread B
//! writes 1 into Y and then reads X. Whichever goes first, the second
//! should find the first one's 1, so at least one of the two reads should
//! be 1. A round where both read 0 means a load was answered before the
//! same thread's earlier store reached the other core. The main thread
//! sets X and Y back to 0 and starts each round; three runs, one for each
//! choice of ordering on the two stores and the two loads.
//!
//!   cargo run -q --release --example ch10_sb               (in code/)
//!   cargo run -q --release --example ch10_sb -- 1000000    (rounds)

use brisk::bench::prefer_fast_cores;
use brisk::meter::group;
use brisk::share::Padded;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release, SeqCst};

/// The two numbers each thread writes, and the round counters, each on a
/// 128-byte block of its own (chapter 6).
static X: Padded<AtomicU64> = Padded(AtomicU64::new(0));
static Y: Padded<AtomicU64> = Padded(AtomicU64::new(0));
static GO: Padded<AtomicU64> = Padded(AtomicU64::new(0));
static DONE_A: Padded<AtomicU64> = Padded(AtomicU64::new(0));
static DONE_B: Padded<AtomicU64> = Padded(AtomicU64::new(0));

/// The test itself: store 1 to `mine`, then load `theirs`; one function
/// for each choice of ordering, so the disassembler shows each.
#[inline(never)]
fn relaxed(mine: &AtomicU64, theirs: &AtomicU64) -> u64 {
    mine.store(1, Relaxed);
    theirs.load(Relaxed)
}

#[inline(never)]
fn release_acquire(mine: &AtomicU64, theirs: &AtomicU64) -> u64 {
    mine.store(1, Release);
    theirs.load(Acquire)
}

#[inline(never)]
fn seq_cst(mine: &AtomicU64, theirs: &AtomicU64) -> u64 {
    mine.store(1, SeqCst);
    theirs.load(SeqCst)
}

/// One way to run the test: store to the first, load from the second.
type Test = fn(&AtomicU64, &AtomicU64) -> u64;

/// One of the two threads: wait for each round to start, run the test,
/// then publish what it read and that it is done (as round number r).
fn worker(
    me: (&AtomicU64, &AtomicU64, &AtomicU64),
    rounds: u64,
    test: Test,
    seen: &mut Vec<bool>,
) {
    let (mine, theirs, done) = me;
    prefer_fast_cores();
    for r in 1..=rounds {
        while GO.0.load(Acquire) != r {
            std::hint::spin_loop();
        }
        seen.push(test(mine, theirs) == 0);
        done.store(r, Release);
    }
}

/// `rounds` rounds of this test; the rounds where both read 0.
fn run(rounds: u64, test: Test) -> u64 {
    GO.0.store(0, Relaxed);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    std::thread::scope(|s| {
        s.spawn(|| worker((&X.0, &Y.0, &DONE_A.0), rounds, test, &mut a));
        s.spawn(|| worker((&Y.0, &X.0, &DONE_B.0), rounds, test, &mut b));
        prefer_fast_cores();
        for r in 1..=rounds {
            X.0.store(0, Relaxed);
            Y.0.store(0, Relaxed);
            GO.0.store(r, Release);
            while DONE_A.0.load(Acquire) != r || DONE_B.0.load(Acquire) != r {
                std::hint::spin_loop();
            }
        }
    });
    DONE_A.0.store(0, Relaxed);
    DONE_B.0.store(0, Relaxed);
    a.iter().zip(&b).filter(|(x, y)| **x && **y).count() as u64
}

fn main() {
    let rounds: u64 = match std::env::args().nth(1) {
        Some(a) => a.parse().expect("rounds: a number"),
        None => 1_000_000,
    };
    println!(
        "{} rounds a run; each round, both threads read 0?",
        group(rounds)
    );
    let runs: [(&str, Test); 3] = [
        ("stores Relaxed, loads Relaxed", relaxed),
        ("stores Release, loads Acquire", release_acquire),
        ("stores SeqCst, loads SeqCst", seq_cst),
    ];
    for (name, test) in runs {
        let both = run(rounds, test);
        println!(
            "{name}: both read 0 in {} rounds ({:.4} %)",
            group(both),
            100.0 * both as f64 / rounds as f64
        );
    }
}
