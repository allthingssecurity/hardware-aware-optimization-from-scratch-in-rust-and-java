//! Chapter 8: one owner for the ledger, against several threads sharing
//! it. The day is parsed into a store first (chapter 5's load, outside
//! the timer); then the pass over its ticks, the book and the statistics,
//! is done by one thread, the single writer, and by 4 threads sharing one
//! ledger behind a `Mutex` or as atomics changed with compare-and-swap.
//! The ticks go to the threads in chunks of 1,024, dealt like cards. "In
//! turn": a thread waits until every earlier chunk is in the ledger, so
//! the book sees the day's order. "Free": each applies whenever it gets
//! there. Each line: the digest, the time a tick, the cycles and
//! instructions of all the threads together, and the cores busy.
//!
//!   cargo run -q --release --example ch08_owner -- day.txt   (in code/)

use brisk::bench::{Bench, Report};
use brisk::owner::{Shared, one_writer, shared};
use std::hint::black_box;

const THREADS: usize = 4;

fn print(r: &Report, extra: &str) {
    let cores = r.cores_busy().map(|c| c.median).unwrap_or(f64::NAN);
    println!("{r}\n  {cores:.2} cores busy{extra}");
}

fn main() -> Result<(), String> {
    let usage = "usage: ch08_owner FILE (a text file from brisk gen --text)";
    let path = std::env::args().nth(1).ok_or(usage)?;
    let day = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    let want = brisk::replay::replay_text(&day[..])?;
    let store = brisk::simd::load(&day)?;
    let n = store.len() as u64;
    println!("{n} ticks; digest {:016x} (naive replay)", want.digest());
    let mine = one_writer(&store).summary();
    println!("digest {:016x} (one writer)", mine.digest());
    let bench = Bench::from_env();
    let r = bench
        .run_unflagged("one writer", n, || one_writer(black_box(&store)).ticks);
    print(&r, "");
    for in_turn in [true, false] {
        for how in [Shared::Mutex, Shared::Cas] {
            let order = if in_turn { "in turn" } else { "free" };
            let name = format!("{THREADS} threads, {}, {order}", how.name());
            let (l, retries) = shared(&store, THREADS, how, in_turn);
            let s = l.summary();
            let same = if s == want { "the same" } else { "DIFFERENT" };
            println!(
                "digest {:016x} ({name}): {same} answer; {} crossed (naive {})",
                s.digest(),
                s.crossed,
                want.crossed
            );
            let r = bench.run_unflagged(&name, n, || {
                shared(black_box(&store), THREADS, how, in_turn).0.ticks
            });
            let extra = if how == Shared::Cas {
                format!(
                    "; compare-and-swaps retried: {retries} in the check run"
                )
            } else {
                String::new()
            };
            print(&r, &extra);
        }
    }
    Ok(())
}
