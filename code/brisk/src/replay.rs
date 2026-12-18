//! The replay, as Fennick & Rowe first wrote it: the naive pipeline that
//! chapter 1 times. Four stages, one after the other on one thread:
//!
//! 1. **reader**: the text file, one line at a time (a new String a line);
//! 2. **parser**: split the line at its commas and turn each field into a
//!    number (a new Vec a line, the symbol as a new String);
//! 3. **book**: the best bid and best ask of each instrument, in a HashMap
//!    keyed by the symbol's name;
//! 4. **stats**: trades, volume and the volume-weighted average price
//!    (VWAP) of each instrument, in another HashMap.
//!
//! Every later chapter makes one of these stages faster, and keeps the
//! answer: `Summary::digest` fingerprints what the replay computed (not how),
//! so the fast replay of chapter 10 must print the same digest as this one.

use crate::bench::{Bench, black_box, fmt_per_op};
use crate::meter::group;
use crate::ticks::{SYMBOLS, Side, fnv1a64};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, BufRead, BufReader};

/// One parsed line, as the naive parser makes it.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedTick {
    pub seq: u32,
    pub ts_ns: u64,
    pub symbol: String,
    pub side: Side,
    /// Tenths of a penny.
    pub price: u32,
    pub qty: u32,
}

/// Parse "17,08:00:01.234567890,ALDR,T,1234.5,300".
pub fn parse_line(line: &str) -> Result<ParsedTick, String> {
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() != 6 {
        return Err(format!("{} fields, want 6", fields.len()));
    }
    let num = |s: &str, what: &str| {
        s.parse::<u64>()
            .map_err(|_| format!("{what} {s:?} is not a number"))
    };
    let seq = num(fields[0], "sequence number")? as u32;
    let ts_ns = parse_time(fields[1])?;
    let side = match fields[3] {
        "B" => Side::Bid,
        "A" => Side::Ask,
        "T" => Side::Trade,
        s => return Err(format!("side {s:?} is not B, A or T")),
    };
    let (pence, tenths) = fields[4]
        .split_once('.')
        .ok_or_else(|| format!("price {:?} has no decimal point", fields[4]))?;
    let price = num(pence, "price")? * 10 + num(tenths, "price")?;
    let qty = num(fields[5], "quantity")? as u32;
    Ok(ParsedTick {
        seq,
        ts_ns,
        symbol: fields[2].to_string(),
        side,
        price: price as u32,
        qty,
    })
}

/// "08:00:01.234567890" as nanoseconds since midnight.
pub fn parse_time(s: &str) -> Result<u64, String> {
    let bad = || format!("time {s:?} is not HH:MM:SS.nnnnnnnnn");
    let (hms, frac) = s.split_once('.').ok_or_else(bad)?;
    let parts: Vec<u64> = hms
        .split(':')
        .map(|p| p.parse::<u64>().map_err(|_| bad()))
        .collect::<Result<_, _>>()?;
    if parts.len() != 3 || frac.len() != 9 {
        return Err(bad());
    }
    let ns: u64 = frac.parse().map_err(|_| bad())?;
    Ok(((parts[0] * 60 + parts[1]) * 60 + parts[2]) * 1_000_000_000 + ns)
}

/// The best prices of one instrument (0: none seen yet).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub bid: u32,
    pub ask: u32,
}

/// The trading statistics of one instrument.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SymbolStats {
    pub trades: u64,
    pub volume: u64,
    /// The sum of price × quantity, in tenths of a penny.
    pub notional: u64,
    pub low: u32,
    pub high: u32,
}

impl SymbolStats {
    /// The volume-weighted average price, in tenths of a penny, rounded
    /// down (0 with no trades).
    pub fn vwap(&self) -> u64 {
        self.notional.checked_div(self.volume).unwrap_or(0)
    }
}

/// What a replay computed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub ticks: u64,
    pub quotes: u64,
    /// Quotes that left the book crossed or locked (bid at or above ask).
    pub crossed: u64,
    pub books: HashMap<String, Book>,
    pub stats: HashMap<String, SymbolStats>,
}

impl Summary {
    /// Apply one tick: the book stage, then the stats stage.
    pub fn apply(&mut self, t: &ParsedTick) {
        self.ticks += 1;
        match t.side {
            Side::Bid | Side::Ask => {
                self.quotes += 1;
                let book = self.books.entry(t.symbol.clone()).or_default();
                if t.side == Side::Bid {
                    book.bid = t.price;
                } else {
                    book.ask = t.price;
                }
                if book.bid > 0 && book.ask > 0 && book.bid >= book.ask {
                    self.crossed += 1;
                }
            }
            Side::Trade => {
                let s = self.stats.entry(t.symbol.clone()).or_default();
                if s.trades == 0 || t.price < s.low {
                    s.low = t.price;
                }
                s.high = s.high.max(t.price);
                s.trades += 1;
                s.volume += t.qty as u64;
                s.notional += t.price as u64 * t.qty as u64;
            }
        }
    }

    /// The summary as the table `brisk replay` prints, one instrument a
    /// line in SYMBOLS order.
    pub fn table(&self) -> String {
        let mut s = String::from(
            "symbol   trades     volume      vwap       low      high       bid       ask\n",
        );
        for sym in SYMBOLS {
            let st = self.stats.get(sym).copied().unwrap_or_default();
            let b = self.books.get(sym).copied().unwrap_or_default();
            let _ = writeln!(
                s,
                "{sym:<6} {:>8} {:>10} {:>9} {:>9} {:>9} {:>9} {:>9}",
                st.trades,
                st.volume,
                pence(st.vwap()),
                pence(st.low as u64),
                pence(st.high as u64),
                pence(b.bid as u64),
                pence(b.ask as u64),
            );
        }
        s
    }

    /// A fingerprint of the answer (FNV-1a of the counts and the table):
    /// the same for every replay that computes the same thing, however
    /// fast.
    pub fn digest(&self) -> u64 {
        let text = format!(
            "{} {} {}\n{}",
            self.ticks,
            self.quotes,
            self.crossed,
            self.table()
        );
        fnv1a64(text.as_bytes())
    }
}

/// Tenths of a penny as pence with one decimal: 12345 -> "1234.5".
pub fn pence(tenths: u64) -> String {
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// The naive replay of a text tick file: reader, parser, book, stats.
pub fn replay_text(input: impl io::Read) -> Result<Summary, String> {
    let mut summary = Summary::default();
    for (i, line) in BufReader::new(input).lines().enumerate() {
        let line = line.map_err(|e| format!("line {}: {e}", i + 1))?;
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let tick =
            parse_line(&line).map_err(|e| format!("line {}: {e}", i + 1))?;
        summary.apply(&tick);
    }
    Ok(summary)
}

/// Chapter 2's reader: the same replay, reading the day where it lies.
/// The naive reader copies every line twice before the parser sees it
/// (BufReader's buffer, then a new String a line); here the whole day is
/// checked once to be text, and each line is a `&str` pointing into it.
pub fn replay_in_place(day: &[u8]) -> Result<Summary, String> {
    let text =
        std::str::from_utf8(day).map_err(|e| format!("not text: {e}"))?;
    let mut summary = Summary::default();
    for (i, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let tick =
            parse_line(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        summary.apply(&tick);
    }
    Ok(summary)
}

/// The replays `brisk replay` can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Chapter 1's: a `String` a line through `BufReader`.
    Naive,
    /// Chapter 2's: each line read where it lies in the day.
    InPlace,
    /// Chapter 3's: the day parsed into a `Vec<Tick>`, an array of structs
    /// (`store.rs`), then replayed from it.
    Aos,
    /// Chapter 3's: the day parsed into a struct of arrays, the hot fields
    /// apart from the cold (`store.rs`), then replayed from it.
    Soa,
    /// Chapter 4's: the struct of arrays again, parsed with lookups
    /// instead of searches and replayed with a select for the book
    /// (`branch.rs`).
    Lookup,
    /// Chapter 5's: every comma and line end of the day found first,
    /// sixteen bytes at a time with NEON (`simd.rs`), then each line's
    /// fields parsed as chapter 4's are, and the same pass.
    Scan,
    /// Chapter 6's: the day cut into one piece a thread, each piece
    /// scanned and parsed by chapter 5's code on its own thread, which
    /// counts its ticks on a padded counter (`share.rs`); then the pass.
    Split(usize),
    /// Chapter 7's: the day dealt in slices to this thread and three
    /// helpers, each helper joined to this thread by a ring; this thread
    /// parses its own smaller slices and keeps the book (`pipe.rs`).
    Rings,
    /// Chapter 8's: chapter 7's deal, with one owner for the book: each
    /// helper keeps the statistics of its own trades and sends only
    /// quotes; both ends of each ring wait with the strategy given
    /// (`owner.rs`).
    Owner(Option<crate::seq::Wait>),
}

impl Kind {
    /// The name the bench prints.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Naive => "naive replay",
            Kind::InPlace => "in-place replay",
            Kind::Aos => "aos replay",
            Kind::Soa => "soa replay",
            Kind::Lookup => "lookup replay",
            Kind::Scan => "scan replay",
            Kind::Split(_) => "split replay",
            Kind::Rings => "ring replay",
            Kind::Owner(_) => "owner replay",
        }
    }

    /// Replay the day, held in memory, this way: from its bytes to its
    /// answer, the parsing included.
    pub fn run(self, day: &[u8]) -> Result<Summary, String> {
        use crate::store;
        match self {
            Kind::Naive => replay_text(day),
            Kind::InPlace => replay_in_place(day),
            Kind::Aos => {
                Ok(store::replay_aos(&store::load_aos(day)?).summary())
            }
            Kind::Soa => {
                Ok(store::replay_soa(&store::load_soa(day)?).summary())
            }
            Kind::Lookup => {
                use crate::branch;
                Ok(branch::replay(&branch::load(day)?).summary())
            }
            Kind::Scan => {
                use crate::{branch, simd};
                Ok(branch::replay(&simd::load(day)?).summary())
            }
            Kind::Split(n) => {
                use crate::share::{Layout, replay_split};
                Ok(replay_split(day, n, Layout::Padded)?.0.summary())
            }
            Kind::Rings => {
                use crate::pipe::{MINE, replay_rings};
                Ok(replay_rings(day, 3, MINE)?.summary())
            }
            Kind::Owner(wait) => {
                use crate::owner::{MINE, replay_owner};
                Ok(replay_owner(day, 3, MINE, wait)?.summary())
            }
        }
    }
}

/// `brisk replay [--bench | --background] [--in-place | --store aos|soa |
/// --lookup | --scan | --threads N | --rings] FILE`: replay a text tick file and
/// print what it found, then the time and the meter's counts.
///
/// The file is read into memory first, outside the timer, so the time is
/// the replay's work and not the disk's. One timed run by default;
/// `--bench` warms up and times BRISK_RUNS runs (7) for the median;
/// `--background` asks macOS for the efficient cores instead of the fast
/// ones, to show what a run there looks like. `--in-place` (chapter 2)
/// uses `replay_in_place`; `--store` (chapter 3) parses the day into one
/// of the stores of `store.rs` and replays from it; `--lookup` (chapter 4)
/// parses into the struct of arrays with `branch.rs`'s lookups; `--scan`
/// (chapter 5) finds every comma and line end first with `simd.rs`. With
/// `--bench`, each is timed after the naive replay, in the same process;
/// `--lookup` after chapter 3's `--store soa` as well, and `--scan` after
/// chapter 4's `--lookup`. `--threads N` (chapter 6) splits the parse
/// across N threads (1 to 8); with `--bench` it is timed after chapter
/// 5's `--scan`, with the workers' counters in each of the three layouts
/// of `share.rs`. `--rings` (chapter 7) deals the day in slices to this
/// thread and three helpers joined to it by rings (`pipe.rs`); with
/// `--bench` it is timed after chapter 6's `--threads 4`. `--owner
/// [spin|yield|park]` (chapter 8) is chapter 7's deal with one owner for
/// the book and the statistics split (`owner.rs`), its rings waiting with
/// the strategy named (none: chapter 7's loop); with `--bench`, every
/// strategy is timed after chapter 7's `--rings` and the replays that
/// share the ledger, each with the cores it kept busy. `--bench --all`
/// (chapter 10) times every row of the running table in one process.
pub fn main(args: &[String]) -> Result<(), String> {
    let usage = "usage: brisk replay [--bench | --background] \
                 [--in-place | --store aos|soa | --lookup | --scan | \
                 --threads N | --rings | --owner [spin|yield|park]] FILE \
                 (a text file from brisk gen --text), or \
                 brisk replay --bench --all FILE";
    let (mut mode, mut kind, mut path) = ("once", Kind::Naive, None);
    let mut all = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--bench" | "--background" if mode == "once" => mode = a,
            "--in-place" if kind == Kind::Naive => kind = Kind::InPlace,
            "--store" if kind == Kind::Naive => {
                kind = match it.next().map(String::as_str) {
                    Some("aos") => Kind::Aos,
                    Some("soa") => Kind::Soa,
                    _ => return Err("--store takes aos or soa".into()),
                }
            }
            "--all" if kind == Kind::Naive && !all => all = true,
            "--lookup" if kind == Kind::Naive => kind = Kind::Lookup,
            "--scan" if kind == Kind::Naive => kind = Kind::Scan,
            "--rings" if kind == Kind::Naive => kind = Kind::Rings,
            "--owner" if kind == Kind::Naive => kind = Kind::Owner(None),
            w if matches!(kind, Kind::Owner(None))
                && crate::seq::Wait::parse(w).is_some() =>
            {
                kind = Kind::Owner(crate::seq::Wait::parse(w))
            }
            "--threads" if kind == Kind::Naive => {
                let max = crate::share::MAX_THREADS;
                kind = match it.next().and_then(|n| n.parse().ok()) {
                    Some(n) if (1..=max).contains(&n) => Kind::Split(n),
                    _ => return Err(format!("--threads takes 1 to {max}")),
                }
            }
            p if !p.starts_with("--") && path.is_none() => path = Some(p),
            _ => return Err(usage.into()),
        }
    }
    if all && (mode != "--bench" || kind != Kind::Naive) {
        return Err(usage.into());
    }
    let Some(path) = path else {
        return Err(usage.into());
    };
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if bytes.starts_with(&crate::ticks::MAGIC) {
        return Err(format!(
            "{path} is a binary tick file; this replay reads the text \
             format (brisk gen --text)"
        ));
    }
    if all {
        return bench_all(path, &bytes);
    }
    if mode == "--bench" {
        return bench(path, &bytes, kind);
    }
    if mode == "--background" {
        crate::bench::prefer_efficient_cores();
    } else {
        crate::bench::prefer_fast_cores();
    }
    if let Kind::Split(n) = kind {
        return once_split(path, &bytes, n);
    }
    let (summary, reading) = crate::meter::measure(|| kind.run(&bytes));
    let summary = summary.map_err(|e| format!("{path}: {e}"))?;
    print_counts(&summary);
    print!("{}", summary.table());
    println!("digest {:016x}", summary.digest());
    print_time(&reading, summary.ticks);
    Ok(())
}

fn print_time(reading: &crate::meter::Reading, ticks: u64) {
    println!("time {reading}");
    let per = |x: u64| fmt_per_op(x as f64 / ticks.max(1) as f64);
    print!("per tick {} ns", per(reading.ns));
    if let (Some(i), Some(c)) = (reading.instructions(), reading.cycles()) {
        print!(", {} instructions, {} cycles", per(i), per(c));
    }
    println!();
}

/// `brisk replay --threads N FILE`: one split replay, its answer, each
/// worker's counts, and the time.
fn once_split(path: &str, bytes: &[u8], n: usize) -> Result<(), String> {
    use crate::share::{Layout, replay_split};
    let (r, reading) =
        crate::meter::measure(|| replay_split(bytes, n, Layout::Padded));
    let (ledger, counts) = r.map_err(|e| format!("{path}: {e}"))?;
    let summary = ledger.summary();
    print_counts(&summary);
    print_workers(&counts);
    print!("{}", summary.table());
    println!("digest {:016x}", summary.digest());
    print_time(&reading, summary.ticks);
    Ok(())
}

fn print_workers(counts: &[[u64; 3]]) {
    for (k, c) in counts.iter().enumerate() {
        println!(
            "worker {}: {} ticks, {} quotes, {} trades",
            k + 1,
            group(c[0]),
            group(c[1]),
            group(c[2])
        );
    }
}

/// `brisk replay --bench --threads N FILE`: the naive replay and chapter
/// 5's scan replay, then the split replay with the workers' counters side
/// by side, padded, and kept locally, all in one process, each checked
/// against the naive replay's answer first.
fn bench_split(path: &str, bytes: &[u8], n: usize) -> Result<(), String> {
    use crate::share::{Layout, replay_split};
    let summary = replay_text(bytes).map_err(|e| format!("{path}: {e}"))?;
    print_counts(&summary);
    println!("digest {:016x}", summary.digest());
    let layouts = [Layout::SideBySide, Layout::Padded, Layout::Local];
    for layout in layouts {
        let (l, counts) = replay_split(bytes, n, layout)
            .map_err(|e| format!("{path}: {e}"))?;
        let d = l.summary().digest();
        println!("digest {n} threads, {} {d:016x}", layout.name());
        if l.summary() != summary {
            return Err(format!(
                "the split replay ({})'s answer differs",
                layout.name()
            ));
        }
        if layout == Layout::Padded {
            print_workers(&counts);
        }
    }
    let ticks = summary.ticks;
    let bench = Bench::from_env();
    let report = bench.run_unflagged("naive replay", ticks, || {
        replay_text(black_box(bytes)).map(|s| s.ticks)
    });
    print_report(&report, ticks);
    let report = bench.run_unflagged("scan replay", ticks, || {
        Kind::Scan.run(black_box(bytes)).map(|s| s.ticks)
    });
    print_report(&report, ticks);
    for layout in layouts {
        let name = format!("{n} threads, {}", layout.name());
        let report = bench.run_unflagged(&name, ticks, || {
            replay_split(black_box(bytes), n, layout).map(|r| r.0.ticks)
        });
        print_report(&report, ticks);
    }
    Ok(())
}

/// `brisk replay --bench --rings FILE`: the naive replay and chapter 6's
/// split replay (3 and 4 threads, counters padded), then chapter 7's: two
/// threads joined by one ring (publishing every item, then every 64), and
/// this thread with three helpers and a ring each, this thread's slices
/// 0, 1, 0.75 and 0.6 times a helper's. All in one process, each
/// checked against the naive replay's answer first.
fn bench_rings(path: &str, bytes: &[u8]) -> Result<(), String> {
    use crate::pipe::{replay_rings, replay_two};
    use crate::share::{Layout, replay_split};
    let summary = replay_text(bytes).map_err(|e| format!("{path}: {e}"))?;
    print_counts(&summary);
    println!("digest {:016x}", summary.digest());
    let two = [1, 64];
    let shares = [0.0, 1.0, 0.75, 0.6];
    let check = |name: &str, l: Result<crate::store::Ledger, String>| {
        let s = l.map_err(|e| format!("{path}: {e}"))?.summary();
        println!("digest {name} {:016x}", s.digest());
        if s == summary {
            Ok(())
        } else {
            Err(format!("the {name}'s answer differs"))
        }
    };
    for b in two {
        check(&format!("two threads, batch {b}"), replay_two(bytes, b))?;
    }
    for m in shares {
        check(&format!("rings, mine {m}"), replay_rings(bytes, 3, m))?;
    }
    let ticks = summary.ticks;
    let bench = Bench::from_env();
    let report = bench.run_unflagged("naive replay", ticks, || {
        replay_text(black_box(bytes)).map(|s| s.ticks)
    });
    print_report(&report, ticks);
    for n in [3, 4] {
        let name = format!("{n} threads, counters padded");
        let report = bench.run_unflagged(&name, ticks, || {
            replay_split(black_box(bytes), n, Layout::Padded).map(|r| r.0.ticks)
        });
        print_report(&report, ticks);
    }
    for b in two {
        let name = format!("two threads, batch {b}");
        let report = bench.run_unflagged(&name, ticks, || {
            replay_two(black_box(bytes), b).map(|l| l.ticks)
        });
        print_report(&report, ticks);
    }
    for m in shares {
        let name = format!("rings, mine {m}");
        let report = bench.run_unflagged(&name, ticks, || {
            replay_rings(black_box(bytes), 3, m).map(|l| l.ticks)
        });
        print_report(&report, ticks);
    }
    Ok(())
}

/// `brisk replay --bench --owner FILE`: the naive replay, chapter 7's
/// ring replay, the replay with the ledger shared by four lanes (behind a
/// Mutex, then with compare-and-swap), then chapter 8's with one owner,
/// its rings waiting as chapter 7's do and then with each strategy. All in
/// one process, each checked against the naive replay's answer first;
/// each line ends with the cores the run kept busy.
fn bench_owner(path: &str, bytes: &[u8]) -> Result<(), String> {
    use crate::owner::{MINE, Shared, replay_owner, replay_shared};
    use crate::pipe::replay_rings;
    use crate::seq::Wait;
    let summary = replay_text(bytes).map_err(|e| format!("{path}: {e}"))?;
    print_counts(&summary);
    println!("digest {:016x}", summary.digest());
    let check = |name: &str, l: Result<crate::store::Ledger, String>| {
        let s = l.map_err(|e| format!("{path}: {e}"))?.summary();
        println!("digest {name} {:016x}", s.digest());
        if s == summary {
            Ok(())
        } else {
            Err(format!("the {name}'s answer differs"))
        }
    };
    let shared = [Shared::Mutex, Shared::Cas];
    let waits = [None, Some(Wait::Spin), Some(Wait::Yield), Some(Wait::Park)];
    let wait_name = |w: Option<Wait>| w.map_or("chapter 7's loop", Wait::name);
    for how in shared {
        check(
            &format!("4 lanes, one ledger, {}", how.name()),
            replay_shared(bytes, 4, how),
        )?;
    }
    for w in waits {
        let name = format!("one owner, {}", wait_name(w));
        check(&name, replay_owner(bytes, 3, MINE, w))?;
    }
    let ticks = summary.ticks;
    let bench = Bench::from_env();
    let report = bench.run_unflagged("naive replay", ticks, || {
        replay_text(black_box(bytes)).map(|s| s.ticks)
    });
    print_busy(&report, ticks);
    let report = bench.run_unflagged("rings, mine 0.75", ticks, || {
        replay_rings(black_box(bytes), 3, crate::pipe::MINE).map(|l| l.ticks)
    });
    print_busy(&report, ticks);
    for how in shared {
        let name = format!("4 lanes, one ledger, {}", how.name());
        let report = bench.run_unflagged(&name, ticks, || {
            replay_shared(black_box(bytes), 4, how).map(|l| l.ticks)
        });
        print_busy(&report, ticks);
    }
    for w in waits {
        let name = format!("one owner, {}", wait_name(w));
        let report = bench.run_unflagged(&name, ticks, || {
            replay_owner(black_box(bytes), 3, MINE, w).map(|l| l.ticks)
        });
        print_busy(&report, ticks);
    }
    Ok(())
}

/// The rows of the running table that time the whole replay, with the
/// replay each runs (row 9 times each tick's wait instead: `brisk live`).
/// Row 10 is row 8's replay with chapter 10's scan: on x86-64 with AVX2,
/// 32 bytes at a time; rows 5 to 8 run as their chapters did there, 8.
pub const ROWS: [(u32, Kind); 9] = [
    (1, Kind::Naive),
    (2, Kind::InPlace),
    (3, Kind::Soa),
    (4, Kind::Lookup),
    (5, Kind::Scan),
    (6, Kind::Split(4)),
    (7, Kind::Rings),
    (8, Kind::Owner(Some(crate::seq::Wait::Yield))),
    (10, Kind::Owner(Some(crate::seq::Wait::Yield))),
];

/// `brisk replay --bench --all FILE` (chapter 10): every row of the
/// running table, in order, in one process: each checked against the
/// naive replay's answer first, then each timed, with the cores it kept
/// busy.
fn bench_all(path: &str, bytes: &[u8]) -> Result<(), String> {
    use crate::simd::X86_WIDE;
    use std::sync::atomic::Ordering::Relaxed;
    let summary = replay_text(bytes).map_err(|e| format!("{path}: {e}"))?;
    print_counts(&summary);
    for (row, kind) in ROWS {
        X86_WIDE.store(row == 10, Relaxed);
        let s = kind.run(bytes).map_err(|e| format!("{path}: {e}"))?;
        println!("digest row {row} {:016x}", s.digest());
        if s != summary {
            return Err(format!("row {row}'s answer differs"));
        }
    }
    let ticks = summary.ticks;
    let bench = Bench::from_env();
    for (row, kind) in ROWS {
        X86_WIDE.store(row == 10, Relaxed);
        let name = format!("row {row}, {}", kind.name());
        let report = bench.run_unflagged(&name, ticks, || {
            kind.run(black_box(bytes)).map(|s| s.ticks)
        });
        print_busy(&report, ticks);
    }
    X86_WIDE.store(true, Relaxed);
    Ok(())
}

/// A report, and on the next line the cores it kept busy and its runs. A
/// run with every cycle on the E cores (the whole program run as
/// background work, `taskpolicy -b`) is marked "E cores", not flagged.
fn print_busy(report: &crate::bench::Report, ticks: u64) {
    let all_e = report
        .runs
        .iter()
        .all(|r| r.p_share().is_some_and(|p| p < 0.01));
    let line = report.to_string();
    match line.split_once(" [flagged") {
        Some((head, _)) if all_e => println!("{head} [E cores]"),
        _ => println!("{line}"),
    }
    if let Some(c) = report.cores_busy() {
        print!("  {:.2} cores busy;", c.median);
    }
    let runs: Vec<String> = report
        .runs
        .iter()
        .map(|r| fmt_per_op(r.ns as f64 / ticks.max(1) as f64))
        .collect();
    println!(" runs in order, ns per tick: {}", runs.join(" "));
}

/// `brisk replay --bench FILE`: one replay to check the answer, then the
/// bench (a warm-up and 7 timed runs) on the same bytes. With another
/// `kind`, that replay is checked against the same answer and timed after
/// the naive one; the lookup replay after chapter 3's soa replay too, and
/// the scan replay after the lookup replay, so the step from one chapter
/// to the next is measured in one process.
fn bench(path: &str, bytes: &[u8], kind: Kind) -> Result<(), String> {
    if kind == Kind::Rings {
        return bench_rings(path, bytes);
    }
    if let Kind::Owner(_) = kind {
        return bench_owner(path, bytes);
    }
    if let Kind::Split(n) = kind {
        return bench_split(path, bytes, n);
    }
    let summary = replay_text(bytes).map_err(|e| format!("{path}: {e}"))?;
    print_counts(&summary);
    println!("digest {:016x}", summary.digest());
    if kind != Kind::Naive {
        let fast = kind.run(bytes).map_err(|e| format!("{path}: {e}"))?;
        let label = match kind {
            Kind::InPlace => "in place",
            Kind::Aos => "aos store",
            Kind::Lookup => "lookup",
            Kind::Scan => "scan",
            _ => "soa store",
        };
        println!("digest {label} {:016x}", fast.digest());
        if fast != summary {
            return Err(format!("the {}'s answer differs", kind.name()));
        }
    }
    let ticks = summary.ticks;
    let bench = Bench::from_env();
    let report = bench.run_unflagged("naive replay", ticks, || {
        replay_text(black_box(bytes)).map(|s| s.ticks)
    });
    print_report(&report, ticks);
    if kind == Kind::Lookup {
        let report = bench.run_unflagged("soa replay", ticks, || {
            Kind::Soa.run(black_box(bytes)).map(|s| s.ticks)
        });
        print_report(&report, ticks);
    }
    if kind == Kind::Scan {
        let report = bench.run_unflagged("lookup replay", ticks, || {
            Kind::Lookup.run(black_box(bytes)).map(|s| s.ticks)
        });
        print_report(&report, ticks);
    }
    if kind != Kind::Naive {
        let report = bench.run_unflagged(kind.name(), ticks, || {
            kind.run(black_box(bytes)).map(|s| s.ticks)
        });
        print_report(&report, ticks);
    }
    Ok(())
}

fn print_report(report: &crate::bench::Report, ticks: u64) {
    println!("{report}");
    let runs: Vec<String> = report
        .runs
        .iter()
        .map(|r| fmt_per_op(r.ns as f64 / ticks.max(1) as f64))
        .collect();
    println!("runs in order, ns per tick: {}", runs.join(" "));
}

fn print_counts(s: &Summary) {
    println!(
        "{} ticks: {} quotes, {} trades, {} crossed",
        group(s.ticks),
        group(s.quotes),
        group(s.ticks - s.quotes),
        group(s.crossed)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ticks::{Day, Format, SEED, to_text, write_day};

    #[test]
    fn parses_a_line() {
        let t = parse_line("17,08:00:01.234567890,ALDR,T,1234.5,300").unwrap();
        assert_eq!(t.seq, 17);
        assert_eq!(t.ts_ns, 8 * 3_600_000_000_000 + 1_234_567_890);
        assert_eq!(t.symbol, "ALDR");
        assert_eq!((t.side, t.price, t.qty), (Side::Trade, 12_345, 300));
        assert!(parse_line("17,08:00:01.234567890,ALDR,X,1234.5,300").is_err());
        assert!(parse_line("17,08:00:01,ALDR,T,1234.5,300").is_err());
        assert!(parse_line("a,b").is_err());
    }

    #[test]
    fn every_generated_line_parses_back() {
        for t in Day::new(SEED, 3000) {
            let p = parse_line(&to_text(&t)).unwrap();
            assert_eq!((p.seq, p.ts_ns, p.side), (t.seq, t.ts_ns, t.side));
            assert_eq!((p.price, p.qty), (t.price, t.qty));
            assert_eq!(p.symbol, SYMBOLS[t.sym as usize]);
        }
    }

    #[test]
    fn book_and_stats() {
        let mut s = Summary::default();
        for line in [
            "0,08:00:00.000000001,ALDR,B,100.0,100",
            "1,08:00:00.000000002,ALDR,A,100.5,100",
            "2,08:00:00.000000003,ALDR,T,100.0,200",
            "3,08:00:00.000000004,ALDR,T,101.0,100",
            "4,08:00:00.000000005,ALDR,B,101.0,100",
        ] {
            s.apply(&parse_line(line).unwrap());
        }
        let st = s.stats["ALDR"];
        assert_eq!(
            (st.trades, st.volume, st.low, st.high),
            (2, 300, 1000, 1010)
        );
        // (1000 × 200 + 1010 × 100) / 300 = 1003.33... tenths
        assert_eq!(st.vwap(), 1003);
        assert_eq!(
            s.books["ALDR"],
            Book {
                bid: 1010,
                ask: 1005
            }
        );
        assert_eq!((s.ticks, s.quotes, s.crossed), (5, 3, 1));
    }

    #[test]
    fn the_digest_is_about_the_answer() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 20_000, Format::Text).unwrap();
        let a = replay_text(&text[..]).unwrap();
        let b = replay_text(&text[..]).unwrap();
        assert_eq!(a.digest(), b.digest());
        assert_eq!(a.ticks, 20_000);
        let other = replay_text(&text[..text.len() / 2]);
        // half a file (cut in a line or not) never gives the same answer
        if let Ok(o) = other {
            assert_ne!(o.digest(), a.digest());
        }
    }

    #[test]
    fn the_command_refuses_what_it_cannot_read() {
        let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect();
        let v: Vec<String> = words(&[]);
        assert!(main(&v).unwrap_err().starts_with("usage"));
        let v: Vec<String> = words(&["--fast", "day.txt"]);
        assert!(main(&v).unwrap_err().starts_with("usage"));
        let v: Vec<String> = words(&["no-such-file.txt"]);
        assert!(main(&v).unwrap_err().starts_with("no-such-file.txt: "));
        // chapter 3: --store takes a shape, and only one replay at a time
        let v: Vec<String> = words(&["--store", "xyz", "day.txt"]);
        assert_eq!(main(&v).unwrap_err(), "--store takes aos or soa");
        let v: Vec<String> = words(&["--in-place", "--store", "soa", "d"]);
        assert!(main(&v).unwrap_err().starts_with("usage"));
        let v: Vec<String> = words(&["--store", "soa", "no-such-file.txt"]);
        assert!(main(&v).unwrap_err().starts_with("no-such-file.txt: "));
        // chapter 4: --lookup is one more replay, alone
        let v: Vec<String> = words(&["--lookup", "--store", "soa", "d"]);
        assert!(main(&v).unwrap_err().starts_with("usage"));
        let v: Vec<String> = words(&["--lookup", "no-such-file.txt"]);
        assert!(main(&v).unwrap_err().starts_with("no-such-file.txt: "));
        // chapter 5: --scan too
        let v: Vec<String> = words(&["--scan", "--lookup", "d"]);
        assert!(main(&v).unwrap_err().starts_with("usage"));
        let v: Vec<String> = words(&["--scan", "no-such-file.txt"]);
        assert!(main(&v).unwrap_err().starts_with("no-such-file.txt: "));
        // chapter 6: --threads N, 1 to 8
        for bad in [
            &["--threads", "0", "d"][..],
            &["--threads", "9", "d"],
            &["--threads", "x", "d"],
            &["--threads"],
        ] {
            let v: Vec<String> = words(bad);
            assert!(
                main(&v).unwrap_err().starts_with("--threads takes 1 to 8")
            );
        }
        let v: Vec<String> = words(&["--threads", "4", "--scan", "d"]);
        assert!(main(&v).unwrap_err().starts_with("usage"));
        let v: Vec<String> = words(&["--threads", "4", "no-such-file.txt"]);
        assert!(main(&v).unwrap_err().starts_with("no-such-file.txt: "));
        // chapter 7: --rings, alone
        let v: Vec<String> = words(&["--rings", "--threads", "4", "d"]);
        assert!(main(&v).unwrap_err().starts_with("usage"));
        let v: Vec<String> = words(&["--rings", "no-such-file.txt"]);
        assert!(main(&v).unwrap_err().starts_with("no-such-file.txt: "));
    }

    #[test]
    fn in_place_gives_the_naive_answer() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        let naive = replay_text(&text[..]).unwrap();
        let fast = replay_in_place(&text).unwrap();
        assert_eq!(fast, naive);
        assert_eq!(fast.digest(), 0xa66b_c139_e992_3bdb);
        // the same errors, with the same line numbers
        let bad = b"# day\n0,08:00:00.000000001,ALDR,B,100.0,100\nx,y\n";
        assert_eq!(
            replay_in_place(bad).unwrap_err(),
            replay_text(&bad[..]).unwrap_err()
        );
        assert!(replay_in_place(&[0xff, 0xfe]).is_err());
    }

    #[test]
    fn the_fennick_answer_is_fixed() {
        // The naive replay's answer for the book's 100,000-tick day: every
        // faster replay in the book must print the same digest.
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        let s = replay_text(&text[..]).unwrap();
        assert_eq!((s.ticks, s.quotes, s.crossed), (100_000, 80_186, 1_480));
        assert_eq!(s.digest(), 0xa66b_c139_e992_3bdb);
    }
}
