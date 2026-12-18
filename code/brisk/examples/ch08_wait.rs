//! Chapter 8: two threads pass a count back and forth through two
//! sequences, each waiting for the other's with one of the three
//! strategies (spin, yield, park). Twice: back to back, the next message
//! sent the moment the answer arrives; and one message every 50 µs, the
//! sender asleep in between. For each, the time of one round trip and the
//! cores the whole program kept busy.
//!
//!   cargo run -q --release --example ch08_wait     (in code/)
//!   taskpolicy -b ../target/release/examples/ch08_wait
//!
//! The second runs the whole program as background work, on the E cores
//! (macOS). Its lines say "E cores" when every timed run's cycles were
//! there.

use brisk::bench::{Bench, Report, Stats, fmt_per_op, prefer_fast_cores};
use brisk::seq::{Sequence, Wait};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Round trips a run, back to back (park's are slower: fewer of them).
const BACK: u64 = 200_000;
const BACK_PARK: u64 = 20_000;
/// Round trips a run when the sender sleeps `GAP` before each.
const RARE: u64 = 2_000;
const GAP: Duration = Duration::from_micros(50);

/// One run of `n` round trips. Thread A publishes i on `ping` and waits
/// for `pong` to reach i; thread B waits for `ping` and answers on
/// `pong`. Each is the single writer of its own sequence. With a gap, A
/// sleeps before each message and times each round trip itself; the
/// result is the sum of those times in ns (0 without a gap).
fn ping_pong(n: u64, wait: Wait, gap: Option<Duration>) -> u64 {
    let (ping, pong) = (Sequence::default(), Sequence::default());
    let a_thread = OnceLock::new();
    let cores = prefer_fast_cores;
    std::thread::scope(|s| {
        let (ping, pong, a_thread) = (&ping, &pong, &a_thread);
        let b = s.spawn(move || {
            cores();
            for i in 1..=n {
                wait.until(ping, i);
                pong.set(i);
                wait.wake(a_thread.wait());
            }
        });
        let b_thread = b.thread().clone();
        let a = s.spawn(move || {
            cores();
            a_thread.get_or_init(std::thread::current);
            let mut total = Duration::ZERO;
            for i in 1..=n {
                if let Some(g) = gap {
                    std::thread::sleep(g);
                }
                let t = Instant::now();
                ping.set(i);
                wait.wake(&b_thread);
                wait.until(pong, i);
                total += t.elapsed();
            }
            total.as_nanos() as u64
        });
        let total = a.join().unwrap_or(0);
        if gap.is_some() { total } else { 0 }
    })
}

/// One line: the round trip (median, min, max), the cores busy and the
/// share of cycles on the P cores; "E cores" when every run's cycles were
/// on the E cores, and a flag when some runs strayed from the P cores.
fn line(name: &str, r: &Report, rt: Option<Vec<f64>>) -> String {
    let t = match rt {
        Some(v) => Stats::of(&v).expect("runs"),
        None => r.ns_per_op(),
    };
    let cores = r.cores_busy().map(|c| c.median).unwrap_or(f64::NAN);
    let p: Vec<f64> = r.runs.iter().filter_map(|x| x.p_share()).collect();
    let all_e = !p.is_empty() && p.iter().all(|&x| x < 0.01);
    let p = Stats::of(&p).map(|s| s.median * 100.0);
    let mut out = format!(
        "{name}: {} ns a round trip (min {}, max {}, {} runs), \
         {cores:.2} cores busy",
        fmt_per_op(t.median),
        fmt_per_op(t.min),
        fmt_per_op(t.max),
        t.n
    );
    if let Some(p) = p {
        out += &format!(", P-core share {p:.1} %");
    }
    // A thread that sleeps may wake on an E core for a moment before it
    // moves: flag a run only when more than 1 % of its cycles were there.
    let strayed = r
        .runs
        .iter()
        .filter(|x| x.p_share().is_some_and(|s| s < 0.99));
    let n = strayed.count();
    if all_e {
        out += " [E cores]";
    } else if n > 0 {
        out += &format!(" [flagged: {n} runs off the P cores]");
    }
    out
}

/// Spin until `seq` reaches `want`, kept out of line so the disassembler
/// can show the loop (`objdump`, in run.sh).
#[inline(never)]
fn spin_until(seq: &Sequence, want: u64) -> u64 {
    Wait::Spin.until(seq, want)
}

fn main() {
    let bench = Bench::from_env();
    let ready = Sequence::default();
    ready.set(1);
    assert_eq!(spin_until(&ready, std::hint::black_box(1)), 1);
    println!(
        "round trips a run: {BACK} back to back ({BACK_PARK} for park), \
         {RARE} with one message every {} µs",
        GAP.as_micros()
    );
    for w in Wait::ALL {
        let n = if w == Wait::Park { BACK_PARK } else { BACK };
        let name = format!("{}, back to back", w.name());
        let r = bench.run(&name, n, || ping_pong(n, w, None));
        println!("{}", line(&name, &r, None));
    }
    for w in Wait::ALL {
        let name = format!("{}, one every {} µs", w.name(), GAP.as_micros());
        let mut sums = Vec::new();
        let r = bench.run(&name, RARE, || {
            let s = ping_pong(RARE, w, Some(GAP));
            sums.push(s as f64 / RARE as f64);
            s
        });
        let timed = sums.split_off(bench.warmup.min(sums.len()));
        println!("{}", line(&name, &r, Some(timed)));
    }
}
