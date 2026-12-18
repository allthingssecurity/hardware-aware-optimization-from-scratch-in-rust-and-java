//! Chapter 7: ten million numbers handed from one thread to another,
//! through brisk's ring in each of its steps and through std's
//! `sync_channel`. One operation is one message, sent and received; the
//! cycles and instructions are the whole program's, both threads together.
//! Every run checks the sum of what arrived. The naive steps send two
//! million a run, the others ten million.
//!
//!   cargo run -q --release --example ch07_ring              (in code/)
//!   cargo run -q --release --example ch07_ring -- 64 128    (batch, gap)

use brisk::bench::{Bench, black_box, fmt_per_op, prefer_fast_cores};
use brisk::meter::group;
use brisk::ring::Ring;
use std::sync::mpsc::sync_channel;

const N: u64 = 10_000_000;
/// The naive ring's runs are shorter: at about 45 ns a message, ten
/// million take half a second a run, long enough for macOS to move a
/// thread off the P cores now and then.
const N_NAIVE: u64 = 2_000_000;
const SLOTS: usize = 1024;

/// How the two ends use the ring.
#[derive(Clone, Copy)]
enum Step {
    /// read the other counter and publish every message
    Naive,
    /// keep a copy of the other counter; publish every `batch` messages
    Batch(usize),
}

/// Send 0..n through a ring of SLOTS slots, its counters `gap` bytes
/// apart; return the sum the consumer read, and how many times the
/// producer read the head and the consumer the tail.
fn through_ring(n: u64, step: Step, gap: usize) -> (u64, u64, u64) {
    let batch = match step {
        Step::Naive => 1,
        Step::Batch(b) => b,
    };
    let mut ring = Ring::new(SLOTS, gap);
    let (mut tx, mut rx) = ring.split(batch);
    std::thread::scope(|s| {
        let producer = s.spawn(move || {
            prefer_fast_cores();
            match step {
                Step::Naive => {
                    for i in 0..n {
                        tx.push_naive(i).expect("the consumer left early");
                    }
                }
                Step::Batch(_) => {
                    for i in 0..n {
                        tx.push(i).expect("the consumer left early");
                    }
                }
            }
            tx.looks()
        });
        let mut sum = 0;
        match step {
            Step::Naive => {
                while let Some(x) = rx.pop_naive() {
                    sum += x;
                }
            }
            Step::Batch(_) => {
                while let Some(x) = rx.pop() {
                    sum += x;
                }
            }
        }
        let looks = producer.join().expect("the producer panicked");
        (sum, looks, rx.looks())
    })
}

/// The same through std's bounded channel of SLOTS messages.
fn through_channel(n: u64) -> u64 {
    let (tx, rx) = sync_channel(SLOTS);
    std::thread::scope(|s| {
        s.spawn(move || {
            prefer_fast_cores();
            for i in 0..n {
                tx.send(i).expect("the receiver left early");
            }
        });
        rx.iter().sum()
    })
}

/// Each run's ns a message, in the order they ran: two threads land on
/// whichever cores macOS gives them, and the runs show it.
fn print_runs(r: &brisk::bench::Report) {
    let runs: Vec<String> = r
        .runs
        .iter()
        .map(|x| fmt_per_op(x.ns as f64 / r.ops as f64))
        .collect();
    println!("  runs in order, ns a message: {}", runs.join(" "));
}

/// `run_unflagged`, and once more if all three of its tries were flagged:
/// a thread that waits on the other one is the one macOS moves most.
fn twice_unflagged<R>(
    b: &Bench,
    name: &str,
    ops: u64,
    mut f: impl FnMut() -> R,
) -> brisk::bench::Report {
    let r = b.run_unflagged(name, ops, &mut f);
    if r.flagged().is_empty() {
        r
    } else {
        b.run_unflagged(name, ops, &mut f)
    }
}

fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let runs: Vec<(String, Step, usize)> = match args[..] {
        [b, gap] if (1..=SLOTS).contains(&b) && gap.is_multiple_of(8) => {
            vec![(format!("batch {b}, {gap} bytes apart"), Step::Batch(b), gap)]
        }
        _ => vec![
            ("naive, 8 bytes apart".into(), Step::Naive, 8),
            ("naive, 128 bytes apart".into(), Step::Naive, 128),
            ("cached, 8 bytes apart".into(), Step::Batch(1), 8),
            ("cached, 128 bytes apart".into(), Step::Batch(1), 128),
            ("batch 64, 8 bytes apart".into(), Step::Batch(64), 8),
            ("batch 64, 128 bytes apart".into(), Step::Batch(64), 128),
        ],
    };
    let sum_to = |n: u64| n * (n - 1) / 2;
    // one untimed pass first: the program starts on whichever core macOS
    // chose, at whatever clock it had
    black_box(through_ring(N, Step::Batch(64), 128));
    let b = Bench::from_env();
    for (name, step, gap) in runs {
        let mut last = (0, 0, 0);
        let n = match step {
            Step::Naive => N_NAIVE,
            Step::Batch(_) => N,
        };
        let r = twice_unflagged(&b, &name, n, || {
            last = through_ring(black_box(n), step, gap);
            assert_eq!(last.0, sum_to(n), "{name}: a message was lost");
            last.0
        });
        println!("{r}");
        print_runs(&r);
        let per = |x: u64| x as f64 / n as f64;
        println!(
            "  last run: the producer read the head {:.3} times a message, \
             the consumer read the tail {:.3}",
            per(last.1),
            per(last.2)
        );
    }
    if args.is_empty() {
        let mut sum = 0;
        let r = twice_unflagged(&b, "std sync_channel", N, || {
            sum = through_channel(black_box(N));
            assert_eq!(sum, sum_to(N), "sync_channel: a message was lost");
            sum
        });
        println!("{r}");
        print_runs(&r);
    }
    println!(
        "{} messages a run ({} for naive), {SLOTS} slots; every run's sum checked \
         ({} and {}): none lost",
        group(N),
        group(N_NAIVE),
        group(sum_to(N)),
        group(sum_to(N_NAIVE))
    );
}
