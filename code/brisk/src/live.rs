//! The day as it happens (chapter 9): ticks released one at a time on a
//! schedule, as the market's feed would deliver them, and the time each
//! tick waited, from the moment it was due to the moment the book had it.
//!
//! - The feed: tick `i` is due `i × every` nanoseconds after the start.
//!   The parser thread waits for that moment (it reads the clock until
//!   it comes), parses the tick's line and pushes it into chapter 7's
//!   ring. The owner thread (chapter 8's single writer, this thread)
//!   pops it, applies it to the book and the statistics, reads the clock
//!   again, and records how long the tick took in a `Histogram`.
//! - `Publish`: when the parser publishes the ring's tail. `Every64`, as
//!   chapters 7 and 8 do, once every 64 ticks; `AtOnce`, also whenever it
//!   is about to wait for the feed, so a tick never waits for the next.
//! - `Measure`: `Due`, from the moment the schedule said the tick was due;
//!   or `Sent`, the way a tester that waits for each answer measures: the
//!   next tick is sent only once the book has the last one, and each is
//!   timed from the moment it was sent.
//! - `stall`: the owner stops for this long at one tick, on purpose, to
//!   show what each way of measuring does with a stall.
//!
//! Every run checks the book's answer against the naive replay's digest.
//! Learning code: measured and tested, not hardened.

use crate::bench::prefer_fast_cores;
use crate::branch::{apply, sym_of};
use crate::latency::Histogram;
use crate::meter::{fmt_ns, measure};
use crate::pipe::{GAP, Item, SLOTS};
use crate::ring::Ring;
use crate::seq::{Sequence, Wait};
use crate::simd;
use crate::store::Ledger;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{Acquire, Release};
use std::time::Instant;

/// When the parser publishes the ring's tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publish {
    /// Once every 64 ticks, as the overnight replay does.
    Every64,
    /// Once every 64 ticks, and also before every wait for the feed.
    AtOnce,
}

/// Where a tick's time starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// When the schedule said the tick was due.
    Due,
    /// When it was sent, the next tick being sent only once the book has
    /// the last one.
    Sent,
}

/// How the parser turns a line into a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parse {
    /// Chapter 5's scan: no allocation.
    Scan,
    /// Chapter 1's parser: the line, its fields and its symbol each a new
    /// allocation, freed when the tick has been pushed.
    Naive,
}

/// One way of playing the day live.
#[derive(Clone, Copy, Debug)]
pub struct Live {
    /// Nanoseconds between two ticks of the feed.
    pub every: u64,
    pub publish: Publish,
    pub wait: Wait,
    pub measure: Measure,
    pub parse: Parse,
    /// Stop the owner for this long before this tick: (tick, ns).
    pub stall: Option<(usize, u64)>,
}

impl Live {
    /// One tick a microsecond, published at once, spinning, timed from
    /// when each tick was due, chapter 5's parse, no stall.
    pub fn new() -> Live {
        Live {
            every: 1_000,
            publish: Publish::AtOnce,
            wait: Wait::Spin,
            measure: Measure::Due,
            parse: Parse::Scan,
            stall: None,
        }
    }
}

impl Default for Live {
    fn default() -> Self {
        Live::new()
    }
}

/// Where each tick's line starts and ends in the day (comment lines
/// left out): the feed's lines, found before the clock starts.
pub fn lines(day: &[u8]) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(day.len() / 40);
    let mut start = 0;
    for (i, &b) in day.iter().enumerate() {
        if b == b'\n' {
            if i > start && day[start] != b'#' {
                out.push((start, i + 1));
            }
            start = i + 1;
        }
    }
    if start < day.len() && day[start] != b'#' {
        out.push((start, day.len()));
    }
    out
}

/// Nanoseconds since `t0`.
#[inline]
fn since(t0: Instant) -> u64 {
    t0.elapsed().as_nanos() as u64
}

/// Read the clock until `t` ns after `t0`.
#[inline]
fn until(t0: Instant, t: u64) {
    while since(t0) < t {
        std::hint::spin_loop();
    }
}

/// Parse one line into the ring's item.
fn parse(line: &[u8], how: Parse, seps: &mut Vec<u32>) -> Result<Item, String> {
    match how {
        Parse::Scan => {
            let mut item = None;
            simd::each_tick(line, seps, |t| {
                item = Some(Item::of(t));
                true
            })?;
            item.ok_or_else(|| "an empty line".to_string())
        }
        Parse::Naive => {
            let text = String::from_utf8(line.to_vec())
                .map_err(|e| format!("not text: {e}"))?;
            let t = crate::replay::parse_line(text.trim_end())?;
            let sym = sym_of(&t.symbol)
                .ok_or_else(|| format!("unknown symbol {:?}", t.symbol))?;
            Ok(Item::Tick {
                sym,
                side: t.side,
                price: t.price,
                qty: t.qty,
            })
        }
    }
}

/// Play the day once. The ledger, and every tick's time in a histogram.
pub fn run(
    day: &[u8],
    lines: &[(usize, usize)],
    live: &Live,
) -> Result<(Ledger, Histogram), String> {
    let mut ring = Ring::new(SLOTS, GAP);
    let (mut p, mut c) = ring.split(64);
    let done = Sequence::default(); // ticks the book has (Measure::Sent)
    let sent = AtomicU64::new(0); // when the last tick was sent
    let t0 = Instant::now();
    let start = 1_000_000; // 1 ms for both threads to start
    let live = *live;
    let due = move |i: usize| start + i as u64 * live.every;
    let (done, sent) = (&done, &sent);
    std::thread::scope(|s| {
        let owner = std::thread::current();
        // the parser owns the producer: when it returns, the producer is
        // dropped, its last ticks published, and the ring closed
        let parser = s.spawn(move || -> Result<(), String> {
            prefer_fast_cores();
            p.wait_with(live.wait, owner);
            let mut seps = Vec::with_capacity(64);
            for (i, &(a, b)) in lines.iter().enumerate() {
                if live.publish == Publish::AtOnce && since(t0) < due(i) {
                    p.publish(); // about to wait: hand over what we have
                }
                until(t0, due(i));
                if live.measure == Measure::Sent {
                    // the tester: the next tick only once the book has
                    // the last one, timed from now
                    p.publish();
                    Wait::Spin.until(done, i as u64);
                    sent.store(since(t0), Release);
                }
                match parse(&day[a..b], live.parse, &mut seps) {
                    Ok(item) if p.push(item).is_ok() => {}
                    Ok(_) => return Ok(()), // the owner has gone
                    Err(e) => {
                        let _ = p.push(Item::Bad);
                        return Err(format!("tick {}: {e}", i + 1));
                    }
                }
            }
            Ok(())
        });
        c.wait_with(live.wait, parser.thread().clone());
        let mut ledger = Ledger::default();
        let mut times = Histogram::new();
        let mut i = 0;
        while let Some(Item::Tick {
            sym,
            side,
            price,
            qty,
        }) = c.pop()
        {
            if live.stall.is_some_and(|(k, _)| k == i) {
                let (_, ns) = live.stall.unwrap_or_default();
                until(t0, since(t0) + ns);
            }
            apply(&mut ledger, sym, side, price, qty);
            let now = since(t0);
            let from = match live.measure {
                Measure::Due => due(i),
                Measure::Sent => sent.load(Acquire),
            };
            times.record(now.saturating_sub(from));
            i += 1;
            done.set(i as u64);
        }
        drop(c); // a parser still waiting for room stops
        parser.join().unwrap_or(Err("the parser panicked".into()))?;
        if i != lines.len() {
            return Err(format!(
                "{i} of {} ticks reached the book",
                lines.len()
            ));
        }
        Ok((ledger, times))
    })
}

/// What `bench` measured: the warm-up's ledger (every run's book is
/// checked against it), each run's histogram in order, and the runs
/// (counted from 1) whose cycles were not all on the P cores.
pub struct Runs {
    pub ledger: Ledger,
    pub each: Vec<Histogram>,
    pub flagged: Vec<usize>,
}

/// `runs` runs after one warm-up.
pub fn bench(day: &[u8], live: &Live, runs: usize) -> Result<Runs, String> {
    let lines = lines(day);
    prefer_fast_cores();
    let (ledger, _) = run(day, &lines, live)?;
    let want = ledger.summary();
    let mut out = Runs {
        ledger,
        each: Vec::with_capacity(runs),
        flagged: Vec::new(),
    };
    for k in 1..=runs.max(1) {
        let (result, reading) = measure(|| run(day, &lines, live));
        let (l, h) = result?;
        if l.summary() != want {
            return Err("a live run's book differs from the warm-up's".into());
        }
        if reading.off_p_cores() {
            out.flagged.push(k);
        }
        out.each.push(h);
    }
    Ok(out)
}

/// Every tick of every run in one histogram: a tail is made of the
/// slowest ticks, wherever they came, so the runs are put together
/// rather than given a median.
pub fn all(each: &[Histogram]) -> Histogram {
    let mut all = Histogram::new();
    for h in each {
        all.merge(h);
    }
    all
}

/// Three lines: every run's ticks together (and the runs that left the
/// P cores, if any); then each run's p99.9 and each run's slowest tick, in
/// order, to show which runs the tail came from.
pub fn report(name: &str, runs: &Runs) -> String {
    let list = |f: &dyn Fn(&Histogram) -> u64| {
        runs.each
            .iter()
            .map(|h| fmt_ns(f(h) as f64))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let flag = match runs.flagged.as_slice() {
        [] => String::new(),
        f => {
            let f: Vec<String> = f.iter().map(|k| k.to_string()).collect();
            format!(" [flagged: run {} not all on P cores]", f.join(", "))
        }
    };
    format!(
        "{name}: {}{flag}\n  p99.9 of each run: {}\n  max of each run: {}",
        all(&runs.each),
        list(&|h| h.percentile(99.9)),
        list(&Histogram::max),
    )
}

/// The chapter's ways of playing the day, in the order it measures them.
pub fn chapter_ways() -> Vec<(&'static str, Live)> {
    let at_once = Live::new();
    let stall = Some((STALL_AT, STALL_NS));
    vec![
        (
            "published every 64, spin",
            Live {
                publish: Publish::Every64,
                ..at_once
            },
        ),
        ("published at once, spin", at_once),
        (
            "published at once, yield",
            Live {
                wait: Wait::Yield,
                ..at_once
            },
        ),
        (
            "published at once, park",
            Live {
                wait: Wait::Park,
                ..at_once
            },
        ),
        (
            "at once, spin, naive parse",
            Live {
                parse: Parse::Naive,
                ..at_once
            },
        ),
        ("a 1 ms stall, timed from due", Live { stall, ..at_once }),
        (
            "a 1 ms stall, timed from sent",
            Live {
                stall,
                measure: Measure::Sent,
                ..at_once
            },
        ),
    ]
}

/// The tick the owner stops at, in `--stall`, and for how long.
pub const STALL_AT: usize = 50_000;
pub const STALL_NS: u64 = 1_000_000;
/// Timed runs, after one warm-up.
pub const RUNS: usize = 7;

/// `brisk live [--bench] [--every64] [--wait spin|yield|park] [--naive]
/// [--stall] [--sent] FILE`.
pub fn main(args: &[String]) -> Result<(), String> {
    let usage = "usage: brisk live [--bench | [--every64] [--wait spin|yield|park] \
                 [--naive] [--stall] [--sent]] FILE (a text file from brisk gen --text)";
    let (mut live, mut bench_all, mut path) = (Live::new(), false, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--bench" => bench_all = true,
            "--every64" => live.publish = Publish::Every64,
            "--wait" => {
                live.wait = it
                    .next()
                    .and_then(|w| Wait::parse(w))
                    .ok_or("--wait takes spin, yield or park")?
            }
            "--naive" => live.parse = Parse::Naive,
            "--stall" => live.stall = Some((STALL_AT, STALL_NS)),
            "--sent" => live.measure = Measure::Sent,
            p if !p.starts_with("--") && path.is_none() => path = Some(p),
            _ => return Err(usage.into()),
        }
    }
    let Some(path) = path else {
        return Err(usage.into());
    };
    let day = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if day.starts_with(&crate::ticks::MAGIC) {
        return Err(format!(
            "{path} is a binary tick file; brisk live reads the text format"
        ));
    }
    let n = lines(&day).len();
    println!(
        "{} ticks, one due every {} ns; each line: {RUNS} runs after a warm-up, \
         all their ticks in one histogram",
        crate::meter::group(n as u64),
        crate::meter::group(live.every)
    );
    let ways = if bench_all {
        chapter_ways()
    } else {
        vec![("this run", live)]
    };
    for (name, live) in ways {
        // as the bench does (`run_unflagged`): done again, up to 3 times in
        // all, when some runs left the P cores; still flagged if all were
        let mut runs = bench(&day, &live, RUNS)?;
        for _ in 1..3 {
            if runs.flagged.is_empty() {
                break;
            }
            runs = bench(&day, &live, RUNS)?;
        }
        println!("digest {:016x} ({name})", runs.ledger.summary().digest());
        println!("{}", report(name, &runs));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::replay_text;
    use crate::ticks::{Format, SEED, write_day};

    #[test]
    fn lines_skip_comments_and_keep_the_last() {
        let day = b"# a comment\n1,a\n2,b\n3,c";
        let l = lines(day);
        assert_eq!(l, vec![(12, 16), (16, 20), (20, 23)]);
        assert_eq!(&day[l[2].0..l[2].1], b"3,c");
    }

    #[test]
    fn every_way_live_gives_the_naive_book() {
        // a short day, a tick due every 2 µs: each way's book is the
        // naive replay's, and every tick has a wait
        let mut text = Vec::new();
        write_day(&mut text, SEED, 3_000, Format::Text).unwrap();
        let naive = replay_text(&text[..]).unwrap();
        let lines = lines(&text);
        for (name, live) in chapter_ways() {
            let live = Live {
                every: 2_000,
                stall: live.stall.map(|(_, ns)| (1_000, ns / 100)),
                ..live
            };
            let (ledger, times) = run(&text, &lines, &live).unwrap();
            assert_eq!(ledger.summary(), naive, "{name}");
            assert_eq!(times.count(), 3_000, "{name}");
        }
    }

    #[test]
    fn a_stall_timed_from_due_delays_the_ticks_behind_it() {
        // a 20 ms stall at tick 500, a tick due every 10 µs, 3,000 ticks.
        // From due, the 2,000 ticks due in the stall wait for it: tick
        // 500 + k waits at least 20 ms - k × 10 µs, so 1,900 of the 3,000
        // wait 1 ms or more and the median is about 5 ms. From sent, the
        // stall delays only the one tick in flight. The shape, with room
        // for a busy or virtual machine, which pauses a thread now and
        // then for a few ms: such a pause only adds to the waits from due,
        // and from sent it reaches the few ticks in flight when it comes,
        // never one in ten
        let mut text = Vec::new();
        write_day(&mut text, SEED, 3_000, Format::Text).unwrap();
        let lines = lines(&text);
        let base = Live {
            every: 10_000,
            stall: Some((500, 20_000_000)),
            ..Live::new()
        };
        let (_, due) = run(&text, &lines, &base).unwrap();
        assert!(due.max() >= 20_000_000, "{due}");
        assert!(due.percentile(50.0) >= 1_000_000, "{due}");
        let sent = Live {
            measure: Measure::Sent,
            ..base
        };
        let (_, sent) = run(&text, &lines, &sent).unwrap();
        assert!(sent.max() >= 20_000_000, "{sent}");
        assert!(sent.percentile(90.0) < 1_000_000, "{sent}");
        // the ticks behind the stall against the ticks without it
        assert!(
            sent.percentile(50.0) * 10 <= due.percentile(50.0),
            "from sent {sent}; from due {due}"
        );
    }
}
