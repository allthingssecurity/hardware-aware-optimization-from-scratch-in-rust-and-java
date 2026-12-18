//! Chapter 7: the hand-off test. One thread writes a number into DATA and
//! then the same number into FLAG, for 1, 2, 3, ... up to N. Another
//! thread reads FLAG and then DATA, again and again. Because DATA is
//! written first, a reader that sees FLAG = k should see DATA at least k.
//! It counts every read where DATA was older than FLAG: a hand-off seen
//! out of order. Four runs, one for each choice of ordering on the
//! writer's FLAG store and the reader's FLAG load.
//!
//!   cargo run -q --release --example ch07_litmus             (in code/)
//!   cargo run -q --release --example ch07_litmus -- 1000000  (N)

use brisk::bench::prefer_fast_cores;
use brisk::meter::group;
use brisk::share::Padded;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};

/// The two numbers, each on a 128-byte block of its own (chapter 6), so
/// the test measures the order of the two writes, not one shared block.
static DATA: Padded<AtomicU64> = Padded(AtomicU64::new(0));
static FLAG: Padded<AtomicU64> = Padded(AtomicU64::new(0));

/// The writer: DATA first, then FLAG; FLAG's store with Release if
/// `RELEASE`, else Relaxed.
#[inline(never)]
fn writer<const RELEASE: bool>(n: u64) {
    for k in 1..=n {
        DATA.0.store(k, Relaxed);
        if RELEASE {
            FLAG.0.store(k, Release);
        } else {
            FLAG.0.store(k, Relaxed);
        }
    }
}

/// The reader: FLAG first, then DATA, until FLAG reaches n. Returns the
/// reads, and the reads where DATA was older than FLAG.
#[inline(never)]
fn reader<const ACQUIRE: bool>(n: u64) -> (u64, u64) {
    let (mut reads, mut older) = (0, 0);
    loop {
        let f = if ACQUIRE {
            FLAG.0.load(Acquire)
        } else {
            FLAG.0.load(Relaxed)
        };
        let d = DATA.0.load(Relaxed);
        reads += 1;
        if d < f {
            older += 1;
        }
        if f == n {
            return (reads, older);
        }
    }
}

/// One run: (reads, reads that saw FLAG ahead of DATA).
type Run = fn(u64) -> (u64, u64);

fn run<const RELEASE: bool, const ACQUIRE: bool>(n: u64) -> (u64, u64) {
    DATA.0.store(0, Relaxed);
    FLAG.0.store(0, Relaxed);
    std::thread::scope(|s| {
        let r = s.spawn(move || {
            prefer_fast_cores();
            reader::<ACQUIRE>(n)
        });
        s.spawn(move || {
            prefer_fast_cores();
            writer::<RELEASE>(n)
        });
        r.join().expect("the reader panicked")
    })
}

fn main() {
    let n: u64 = match std::env::args().nth(1) {
        Some(a) => a.parse().expect("N: a number"),
        None => 10_000_000,
    };
    println!(
        "{} hand-offs a run; each run is one writer and one reader",
        group(n)
    );
    let runs: [(&str, Run); 4] = [
        ("store Relaxed, load Relaxed", run::<false, false>),
        ("store Release, load Relaxed", run::<true, false>),
        ("store Relaxed, load Acquire", run::<false, true>),
        ("store Release, load Acquire", run::<true, true>),
    ];
    for (name, f) in runs {
        let (reads, older) = f(n);
        println!(
            "{name}: {} reads, {} saw FLAG ahead of DATA ({:.4} %)",
            group(reads),
            group(older),
            100.0 * older as f64 / reads.max(1) as f64
        );
    }
}
