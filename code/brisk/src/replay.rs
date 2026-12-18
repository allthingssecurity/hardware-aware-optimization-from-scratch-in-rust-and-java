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

/// `brisk replay [--bench | --background] [--in-place] FILE`: replay a
/// text tick file and print what it found, then the time and the meter's
/// counts.
///
/// The file is read into memory first, outside the timer, so the time is
/// the replay's work and not the disk's. One timed run by default;
/// `--bench` warms up and times BRISK_RUNS runs (7) for the median;
/// `--background` asks macOS for the efficient cores instead of the fast
/// ones, to show what a run there looks like. `--in-place` (chapter 2)
/// uses `replay_in_place`; with `--bench` it times the naive replay first
/// and then the in-place one, in the same process.
pub fn main(args: &[String]) -> Result<(), String> {
    let usage = "usage: brisk replay [--bench | --background] [--in-place] \
                 FILE (a text file from brisk gen --text)";
    let (mut mode, mut in_place, mut path) = ("once", false, None);
    for a in args {
        match a.as_str() {
            "--bench" | "--background" if mode == "once" => mode = a,
            "--in-place" => in_place = true,
            p if !p.starts_with("--") && path.is_none() => path = Some(p),
            _ => return Err(usage.into()),
        }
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
    if mode == "--bench" {
        return bench(path, &bytes, in_place);
    }
    if mode == "--background" {
        crate::bench::prefer_efficient_cores();
    } else {
        crate::bench::prefer_fast_cores();
    }
    let (summary, reading) = crate::meter::measure(|| {
        if in_place {
            replay_in_place(&bytes)
        } else {
            replay_text(&bytes[..])
        }
    });
    let summary = summary.map_err(|e| format!("{path}: {e}"))?;
    print_counts(&summary);
    print!("{}", summary.table());
    println!("digest {:016x}", summary.digest());
    println!("time {reading}");
    let per = |x: u64| fmt_per_op(x as f64 / summary.ticks.max(1) as f64);
    print!("per tick {} ns", per(reading.ns));
    if let (Some(i), Some(c)) = (reading.instructions(), reading.cycles()) {
        print!(", {} instructions, {} cycles", per(i), per(c));
    }
    println!();
    Ok(())
}

/// `brisk replay --bench FILE`: one replay to check the answer, then the
/// bench (a warm-up and 7 timed runs) on the same bytes. With `in_place`,
/// the in-place replay is checked against the same answer and timed
/// after the naive one.
fn bench(path: &str, bytes: &[u8], in_place: bool) -> Result<(), String> {
    let summary = replay_text(bytes).map_err(|e| format!("{path}: {e}"))?;
    print_counts(&summary);
    println!("digest {:016x}", summary.digest());
    if in_place {
        let fast =
            replay_in_place(bytes).map_err(|e| format!("{path}: {e}"))?;
        println!("digest in place {:016x}", fast.digest());
        if fast != summary {
            return Err("the in-place replay's answer differs".into());
        }
    }
    let ticks = summary.ticks;
    let bench = Bench::from_env();
    let report = bench.run_unflagged("naive replay", ticks, || {
        replay_text(black_box(bytes)).map(|s| s.ticks)
    });
    print_report(&report, ticks);
    if in_place {
        let report = bench.run_unflagged("in-place replay", ticks, || {
            replay_in_place(black_box(bytes)).map(|s| s.ticks)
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
