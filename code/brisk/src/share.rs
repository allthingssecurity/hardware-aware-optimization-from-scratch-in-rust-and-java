//! Two cores, one line (chapter 6): counters that several threads add to,
//! side by side in memory or each on a block of its own, and the replay's
//! parse split across threads.
//!
//! A counter several threads add to must be an atomic (`AtomicU64`): its
//! `fetch_add` reads, adds and writes as one step that no other core can
//! cut in half. Two threads that each add to their own counter share
//! nothing, yet when the two counters sit in one 128-byte block of memory
//! the block has to travel between the two cores on every add.
//!
//! - `Padded`: a value alone on a 128-byte block (`#[repr(align(128))]`);
//! - `count_apart`: threads adding to their own counters, a given number
//!   of bytes apart (`examples/ch06_share.rs`);
//! - `Counts`, `Layout`, `replay_split`: the day cut into one piece a
//!   thread, each piece parsed by chapter 5's scan on its own thread while
//!   the thread counts its ticks, then chapter 4's pass over the pieces in
//!   order (`brisk replay --threads N`).
//!
//! The split replay prints the naive replay's digest.

use crate::bench::prefer_fast_cores;
use crate::branch;
use crate::simd;
use crate::store::{Ledger, Store};
use crate::ticks::{Side, Tick};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// A value on a 128-byte block of its own: its address is a multiple of
/// 128, and so is its size, so nothing else shares its block. 128 bytes is
/// the block that moves between cores on Apple silicon (chapter 6
/// measures it); 64 would do on most other chips, and 128 does no harm
/// there.
#[repr(align(128))]
#[derive(Debug, Default)]
pub struct Padded<T>(pub T);

/// How many threads `count_apart` and `replay_split` will run at most.
pub const MAX_THREADS: usize = 8;

/// `threads` threads each add 1 to a counter of their own `n` times. The
/// counters are `gap` bytes apart in one block of memory that starts on a
/// 128-byte boundary (gap 0: every thread adds to the same counter).
/// Returns the total, which is `threads × n`.
pub fn count_apart(threads: usize, gap: usize, n: u64) -> u64 {
    assert!((1..=MAX_THREADS).contains(&threads), "1 to 8 threads");
    assert!(
        gap.is_multiple_of(8) && gap <= 256,
        "a gap of 0 to 256 bytes, by 8"
    );
    // 8 threads × 256 bytes = 2 KiB of counters
    let block: Padded<[AtomicU64; 256]> =
        Padded(std::array::from_fn(|_| AtomicU64::new(0)));
    let slots = &block.0;
    std::thread::scope(|s| {
        for t in 0..threads {
            let counter = &slots[t * gap / 8];
            s.spawn(move || {
                prefer_fast_cores();
                add_n(counter, n);
            });
        }
    });
    slots.iter().map(|c| c.load(Relaxed)).sum()
}

/// Add 1 to `counter`, `n` times, each add a read, an add and a write
/// that no other core can come between.
#[inline(never)]
pub fn add_n(counter: &AtomicU64, n: u64) {
    for _ in 0..n {
        counter.fetch_add(1, Relaxed);
    }
}

/// One worker's counts, which another thread may read while the replay
/// runs (Fennick & Rowe's night screen): 3 × 8 = 24 bytes.
#[derive(Debug, Default)]
pub struct Counts {
    pub ticks: AtomicU64,
    pub quotes: AtomicU64,
    pub trades: AtomicU64,
}

impl Counts {
    /// Count one tick.
    #[inline]
    pub fn add(&self, t: &Tick) {
        self.ticks.fetch_add(1, Relaxed);
        if t.side == Side::Trade {
            self.trades.fetch_add(1, Relaxed);
        } else {
            self.quotes.fetch_add(1, Relaxed);
        }
    }

    /// (ticks, quotes, trades) as they stand.
    pub fn get(&self) -> [u64; 3] {
        [&self.ticks, &self.quotes, &self.trades].map(|c| c.load(Relaxed))
    }
}

/// Where the workers keep their counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// One array of `Counts`, 24 bytes each: four workers' counts fill
    /// 96 bytes of one 128-byte block.
    SideBySide,
    /// Each worker's `Counts` on a 128-byte block of its own.
    Padded,
    /// Each worker counts in its own variables and adds them to its
    /// `Counts` once, at the end: nothing to read while it runs.
    Local,
}

impl Layout {
    pub fn name(self) -> &'static str {
        match self {
            Layout::SideBySide => "counters side by side",
            Layout::Padded => "counters padded",
            Layout::Local => "counted locally",
        }
    }
}

/// Cut the day into `n` pieces of about the same size, each ending just
/// after a line end (the last at the day's end), so no line is cut.
pub fn pieces(day: &[u8], n: usize) -> Vec<&[u8]> {
    let n = n.max(1);
    let mut out = Vec::with_capacity(n);
    let mut start = 0;
    for k in 1..n {
        let mut cut = (day.len() * k / n).max(start);
        while cut > 0 && cut < day.len() && day[cut - 1] != b'\n' {
            cut += 1;
        }
        out.push(&day[start..cut]);
        start = cut;
    }
    out.push(&day[start..]);
    out
}

/// One worker: chapter 5's scan and parse of its piece, counting each
/// tick as it is stored.
fn work(piece: &[u8], c: &Counts, layout: Layout) -> Result<Store, String> {
    if layout == Layout::Local {
        let (mut ticks, mut trades) = (0, 0);
        let store = simd::load_each(piece, |t| {
            ticks += 1;
            trades += (t.side == Side::Trade) as u64;
        })?;
        c.ticks.fetch_add(ticks, Relaxed);
        c.quotes.fetch_add(ticks - trades, Relaxed);
        c.trades.fetch_add(trades, Relaxed);
        Ok(store)
    } else {
        simd::load_each(piece, |t| c.add(t))
    }
}

/// Replay the day with its parse split across `threads` threads: piece k
/// of the day is scanned and parsed by thread k, which keeps its counts
/// as `layout` says; then chapter 4's pass runs over the pieces' ticks in
/// the day's order, on this thread. Returns the ledger and each worker's
/// (ticks, quotes, trades).
pub fn replay_split(
    day: &[u8],
    threads: usize,
    layout: Layout,
) -> Result<(Ledger, Vec<[u64; 3]>), String> {
    if !(1..=MAX_THREADS).contains(&threads) {
        return Err(format!("{threads} threads: 1 to {MAX_THREADS}"));
    }
    let side_by_side: Padded<[Counts; MAX_THREADS]> = Padded::default();
    let padded: [Padded<Counts>; MAX_THREADS] = Default::default();
    let counts: Vec<&Counts> = (0..threads)
        .map(|k| match layout {
            Layout::SideBySide => &side_by_side.0[k],
            Layout::Padded | Layout::Local => &padded[k].0,
        })
        .collect();
    let stores: Vec<Result<Store, String>> = std::thread::scope(|s| {
        let handles: Vec<_> = pieces(day, threads)
            .into_iter()
            .zip(&counts)
            .map(|(piece, &c)| {
                s.spawn(move || {
                    prefer_fast_cores();
                    work(piece, c, layout)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or(Err("a worker panicked".into())))
            .collect()
    });
    let mut ledger = Ledger::default();
    for store in stores {
        // a bad line: the one-thread load names it with its line number
        // in the whole day, not in the piece
        let Ok(store) = store else {
            return Err(simd::load(day).err().unwrap_or_default());
        };
        let h = &store.hot;
        let fields = h.sym.iter().zip(&h.side).zip(&h.price).zip(&h.qty);
        for (((&sym, &side), &price), &qty) in fields {
            branch::apply(&mut ledger, sym, side, price, qty);
        }
    }
    Ok((ledger, counts.iter().map(|c| c.get()).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::replay_text;
    use crate::ticks::{Format, SEED, write_day};

    #[test]
    fn padded_is_a_block_of_its_own() {
        assert_eq!(align_of::<Padded<AtomicU64>>(), 128);
        assert_eq!(size_of::<Padded<AtomicU64>>(), 128);
        assert_eq!(size_of::<Counts>(), 24);
        assert_eq!(size_of::<Padded<Counts>>(), 128);
        assert_eq!(size_of::<[Counts; 4]>(), 96);
        assert_eq!(size_of::<[Padded<Counts>; 4]>(), 512);
    }

    #[test]
    fn every_add_is_counted() {
        for (threads, gap) in [(1, 8), (2, 0), (2, 8), (2, 128), (4, 64)] {
            assert_eq!(
                count_apart(threads, gap, 10_000),
                threads as u64 * 10_000
            );
        }
    }

    #[test]
    fn pieces_cut_at_line_ends() {
        let day = b"aa\nbbbb\nc\ndd\n";
        assert_eq!(pieces(day, 1), vec![&day[..]]);
        let p = pieces(day, 2);
        assert_eq!(p, vec![&b"aa\nbbbb\n"[..], &b"c\ndd\n"[..]]);
        let p = pieces(day, 4);
        assert_eq!(p.concat(), day.to_vec());
        assert!(p.iter().all(|x| x.is_empty() || x.ends_with(b"\n")));
        // more pieces than lines: some are empty, none is cut
        let p = pieces(b"x\n", 3);
        assert_eq!(p.concat(), b"x\n".to_vec());
        assert_eq!(pieces(b"", 2).concat(), Vec::<u8>::new());
    }

    #[test]
    fn a_tiny_day_in_two_pieces() {
        // the five ticks of store.rs's test: the split replay finds the
        // same book, statistics and crossed count
        let text = "# five ticks\n\
            0,08:00:00.000000001,ALDR,B,100.0,100\n\
            1,08:00:00.000000002,ALDR,A,100.5,100\n\
            2,08:00:00.000000003,ALDR,T,100.0,200\n\
            3,08:00:00.000000004,ALDR,T,101.0,100\n\
            4,08:00:00.000000005,ALDR,B,101.0,100\n";
        for layout in [Layout::SideBySide, Layout::Padded, Layout::Local] {
            let (l, counts) = replay_split(text.as_bytes(), 2, layout).unwrap();
            assert_eq!((l.ticks, l.quotes, l.crossed), (5, 3, 1));
            assert_eq!(l.summary(), replay_text(text.as_bytes()).unwrap());
            let total: u64 = counts.iter().map(|c| c[0]).sum();
            assert_eq!(total, 5);
            assert_eq!(counts.iter().map(|c| c[2]).sum::<u64>(), 2);
        }
    }

    #[test]
    fn the_fennick_digest_from_the_split_replay() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        let naive = replay_text(&text[..]).unwrap();
        for threads in [1, 2, 3, 4, 8] {
            for layout in [Layout::SideBySide, Layout::Padded, Layout::Local] {
                let (l, counts) = replay_split(&text, threads, layout).unwrap();
                assert_eq!(l.summary(), naive);
                assert_eq!(l.summary().digest(), 0xa66b_c139_e992_3bdb);
                let sum = |i: usize| counts.iter().map(|c| c[i]).sum::<u64>();
                assert_eq!((sum(0), sum(1), sum(2)), (100_000, 80_186, 19_814));
            }
        }
    }

    #[test]
    fn a_bad_line_names_its_line_in_the_day() {
        let text = b"# day\n0,08:00:00.000000001,ALDR,B,100.0,100\n\
            1,08:00:00.000000002,ALDR,A,100.5,100\nx,y\n";
        let e = replay_split(text, 2, Layout::Padded).unwrap_err();
        assert_eq!(e, simd::load(text).unwrap_err());
        assert!(e.starts_with("line 4: "), "{e}");
        assert!(replay_split(text, 0, Layout::Padded).is_err());
        assert!(replay_split(text, 9, Layout::Padded).is_err());
    }
}
