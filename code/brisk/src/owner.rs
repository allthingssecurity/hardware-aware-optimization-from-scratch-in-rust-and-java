//! One owner for the book (chapter 8).
//!
//! - `one_writer` and `shared`: the pass over the day's ticks (from a
//!   store, parsed first), done by one thread, the single writer, and by
//!   several threads sharing one ledger, behind a `Mutex` or as atomics
//!   changed with compare-and-swap. The ticks are dealt to the threads in
//!   chunks, like cards; with `in_turn` each thread waits until every
//!   earlier chunk has been applied, so the book sees the day's order.
//!   Without it the threads apply whenever they get there.
//! - `replay_shared`: the whole replay with chapter 7's deal, every lane
//!   parsing its slices and then applying them, in turn, to one shared
//!   ledger: the same parse threads as `pipe::replay_rings`, with the
//!   book shared instead of owned.
//! - `replay_owner`: chapter 8's replay. Chapter 7's deal and rings, with
//!   the work that needs the day's order kept by one owner and the work
//!   that does not split: each helper keeps the statistics of its own
//!   trades and sends only quotes through its ring; the statistics are
//!   added up at the end. Both ends of each ring wait with `wait`.
//!
//! Learning code: measured and tested, not hardened.

use crate::branch::apply;
use crate::pipe::{GAP, Item, SLICE, SLOTS, bad_day, consume, deal};
use crate::replay::{Book, SymbolStats};
use crate::ring::Ring;
use crate::seq::Wait;
use crate::share::Padded;
use crate::simd;
use crate::store::{Ledger, Store};
use crate::ticks::Side;
use std::sync::Mutex;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};

/// This thread's slices in `replay_owner`, as a share of a helper's.
pub const MINE: f64 = 0.75;

/// Ticks in one chunk of the deal.
pub const CHUNK: usize = 1024;

/// How the threads share the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared {
    /// One `Mutex<Ledger>`, locked for every tick.
    Mutex,
    /// Every field an atomic; a quote's bid and ask live in one `u64` and
    /// change together with compare-and-swap.
    Cas,
}

impl Shared {
    pub fn name(self) -> &'static str {
        match self {
            Shared::Mutex => "Mutex",
            Shared::Cas => "compare-and-swap",
        }
    }
}

/// One instrument's book and statistics as atomics.
#[derive(Default)]
struct AtomicSym {
    /// bid in the high 32 bits, ask in the low 32.
    book: AtomicU64,
    trades: AtomicU64,
    volume: AtomicU64,
    notional: AtomicU64,
    /// u32::MAX until the first trade.
    low: AtomicU32,
    high: AtomicU32,
}

/// The ledger as atomics, shared by every thread.
#[derive(Default)]
struct AtomicLedger {
    ticks: AtomicU64,
    quotes: AtomicU64,
    crossed: AtomicU64,
    syms: [AtomicSym; 8],
}

impl AtomicLedger {
    fn new() -> AtomicLedger {
        let l = AtomicLedger::default();
        for s in &l.syms {
            s.low.store(u32::MAX, Relaxed);
        }
        l
    }

    /// Apply one tick; returns the compare-and-swaps that had to retry.
    #[inline]
    fn apply(&self, sym: u8, side: Side, price: u32, qty: u32) -> u64 {
        self.ticks.fetch_add(1, Relaxed);
        let s = &self.syms[sym as usize];
        if side == Side::Trade {
            s.trades.fetch_add(1, Relaxed);
            s.volume.fetch_add(qty as u64, Relaxed);
            s.notional.fetch_add(price as u64 * qty as u64, Relaxed);
            s.low.fetch_min(price, Relaxed);
            s.high.fetch_max(price, Relaxed);
            return 0;
        }
        self.quotes.fetch_add(1, Relaxed);
        let mut retries = 0;
        let mut old = s.book.load(Acquire);
        let new = loop {
            let new = if side == Side::Bid {
                (price as u64) << 32 | (old & 0xffff_ffff)
            } else {
                (old & !0xffff_ffff) | price as u64
            };
            // write `new` only if the book still holds `old`
            match s.book.compare_exchange_weak(old, new, AcqRel, Acquire) {
                Ok(_) => break new,
                Err(now) => {
                    old = now;
                    retries += 1;
                }
            }
        };
        let (bid, ask) = ((new >> 32) as u32, new as u32);
        if bid > 0 && ask > 0 && bid >= ask {
            self.crossed.fetch_add(1, Relaxed);
        }
        retries
    }

    fn ledger(&self) -> Ledger {
        let mut l = Ledger {
            ticks: self.ticks.load(Acquire),
            quotes: self.quotes.load(Acquire),
            crossed: self.crossed.load(Acquire),
            ..Ledger::default()
        };
        for (i, s) in self.syms.iter().enumerate() {
            let b = s.book.load(Acquire);
            l.books[i] = Book {
                bid: (b >> 32) as u32,
                ask: b as u32,
            };
            let st = &mut l.stats[i];
            st.trades = s.trades.load(Acquire);
            st.volume = s.volume.load(Acquire);
            st.notional = s.notional.load(Acquire);
            st.low = if st.trades > 0 {
                s.low.load(Acquire)
            } else {
                0
            };
            st.high = s.high.load(Acquire);
        }
        l
    }
}

/// One ledger that several threads write: behind a lock, or as atomics.
struct SharedLedger {
    how: Shared,
    locked: Mutex<Ledger>,
    atomic: AtomicLedger,
}

impl SharedLedger {
    fn new(how: Shared) -> SharedLedger {
        SharedLedger {
            how,
            locked: Mutex::new(Ledger::default()),
            atomic: AtomicLedger::new(),
        }
    }

    /// Apply one tick from any thread; returns the retries.
    #[inline]
    fn apply(&self, sym: u8, side: Side, price: u32, qty: u32) -> u64 {
        match self.how {
            Shared::Mutex => {
                // a thread that panicked while holding the lock leaves it
                // "poisoned"; the ledger inside is still whole
                let mut l =
                    self.locked.lock().unwrap_or_else(|e| e.into_inner());
                apply(&mut l, sym, side, price, qty);
                0
            }
            Shared::Cas => self.atomic.apply(sym, side, price, qty),
        }
    }

    fn into_ledger(self) -> Ledger {
        match self.how {
            Shared::Mutex => {
                self.locked.into_inner().unwrap_or_else(|e| e.into_inner())
            }
            Shared::Cas => self.atomic.ledger(),
        }
    }
}

/// The pass by one thread: the single writer.
pub fn one_writer(store: &Store) -> Ledger {
    crate::branch::replay(store)
}

/// The pass by `threads` threads sharing one ledger. Returns the ledger
/// and the compare-and-swaps that retried (0 for the Mutex).
pub fn shared(
    store: &Store,
    threads: usize,
    how: Shared,
    in_turn: bool,
) -> (Ledger, u64) {
    let h = &store.hot;
    let chunks = store.len().div_ceil(CHUNK);
    let ledger = SharedLedger::new(how);
    // the number of chunks applied so far: the turn
    let turn: Padded<AtomicU64> = Padded::default();
    let retries: u64 = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|k| {
                let (ledger, turn) = (&ledger, &turn);
                s.spawn(move || {
                    crate::bench::prefer_fast_cores();
                    let mut retries = 0;
                    for j in (k..chunks).step_by(threads) {
                        while in_turn && turn.0.load(Acquire) != j as u64 {
                            std::hint::spin_loop();
                        }
                        let end = ((j + 1) * CHUNK).min(h.sym.len());
                        for i in j * CHUNK..end {
                            let (sym, side) = (h.sym[i], h.side[i]);
                            retries +=
                                ledger.apply(sym, side, h.price[i], h.qty[i]);
                        }
                        if in_turn {
                            turn.0.store(j as u64 + 1, Release);
                        }
                    }
                    retries
                })
            })
            .collect();
        handles.into_iter().map(|t| t.join().unwrap_or(0)).sum()
    });
    (ledger.into_ledger(), retries)
}

/// The whole replay with the book shared: the day dealt round `lanes`
/// threads in equal slices (chapter 7's `deal`); each parses a slice into
/// a buffer of its own, waits until every earlier slice is in the shared
/// ledger, applies its ticks there, and passes the turn on.
pub fn replay_shared(
    day: &[u8],
    lanes: usize,
    how: Shared,
) -> Result<Ledger, String> {
    if !(1..=4).contains(&lanes) {
        return Err(format!("{lanes} lanes: 1 to 4"));
    }
    let slices = deal(day, lanes, 1.0);
    let ledger = SharedLedger::new(how);
    let turn: Padded<AtomicU64> = Padded::default();
    let bad = AtomicBool::new(false);
    std::thread::scope(|s| {
        for k in 0..lanes {
            let (slices, ledger, turn, bad) = (&slices, &ledger, &turn, &bad);
            s.spawn(move || {
                crate::bench::prefer_fast_cores();
                let mut seps = Vec::with_capacity(SLICE / 4);
                let mut ticks = Vec::with_capacity(SLICE / 16);
                for j in (k..slices.len()).step_by(lanes) {
                    ticks.clear();
                    let parsed = simd::each_tick(slices[j], &mut seps, |t| {
                        ticks.push((t.sym as u8, t.side, t.price, t.qty));
                        true
                    });
                    if parsed.is_err() {
                        bad.store(true, Relaxed);
                    }
                    while turn.0.load(Acquire) != j as u64 {
                        std::hint::spin_loop();
                    }
                    for &(sym, side, price, qty) in &ticks {
                        ledger.apply(sym, side, price, qty);
                    }
                    turn.0.store(j as u64 + 1, Release);
                }
            });
        }
    });
    if bad.load(Relaxed) {
        return Err(bad_day(day));
    }
    Ok(ledger.into_ledger())
}

/// Add one lane's trade statistics into the ledger: sums and counts add,
/// the low is the lowest, the high the highest. The order does not matter.
fn merge(ledger: &mut Ledger, lane: &[SymbolStats; 8]) {
    for (l, s) in ledger.stats.iter_mut().zip(lane) {
        if s.trades == 0 {
            continue;
        }
        if l.trades == 0 || s.low < l.low {
            l.low = s.low;
        }
        l.high = l.high.max(s.high);
        l.trades += s.trades;
        l.volume += s.volume;
        l.notional += s.notional;
        ledger.ticks += s.trades;
    }
}

/// Chapter 8's replay: this thread owns the book (and parses its own
/// slices, `mine` × a helper's); `helpers` helpers each keep the
/// statistics of their own trades and send only quotes. `wait`: how both
/// ends of each ring wait (None: chapter 7's loop, which reads again at
/// once).
pub fn replay_owner(
    day: &[u8],
    helpers: usize,
    mine: f64,
    wait: Option<Wait>,
) -> Result<Ledger, String> {
    if !(1..=3).contains(&helpers) {
        return Err(format!("{helpers} helpers: 1 to 3"));
    }
    let lanes = helpers + 1;
    let slices = deal(day, lanes, mine);
    let mut rings: Vec<Ring<Item>> =
        (0..helpers).map(|_| Ring::new(SLOTS, GAP)).collect();
    let (producers, consumers): (Vec<_>, Vec<_>) =
        rings.iter_mut().map(|r| r.split(64)).unzip();
    let me = std::thread::current();
    let ok = std::thread::scope(|s| {
        let mut consumers = consumers;
        let mut lanes_stats = Vec::with_capacity(helpers);
        for (k, mut p) in producers.into_iter().enumerate() {
            if let Some(w) = wait {
                p.wait_with(w, me.clone());
            }
            let slices = &slices;
            let h = s.spawn(move || {
                crate::bench::prefer_fast_cores();
                let mut seps = Vec::with_capacity(SLICE / 4);
                let mut stats = [SymbolStats::default(); 8];
                for piece in slices.iter().skip(k + 1).step_by(lanes) {
                    let mut open = true;
                    let parsed = simd::each_tick(piece, &mut seps, |t| {
                        if t.side != Side::Trade {
                            open = p.push(Item::of(t)).is_ok();
                            return open;
                        }
                        let s = &mut stats[t.sym as usize];
                        if s.trades == 0 || t.price < s.low {
                            s.low = t.price;
                        }
                        s.high = s.high.max(t.price);
                        s.trades += 1;
                        s.volume += t.qty as u64;
                        s.notional += t.price as u64 * t.qty as u64;
                        true
                    });
                    let last =
                        if parsed.is_ok() { Item::End } else { Item::Bad };
                    if !(open && p.push(last).is_ok() && parsed.is_ok()) {
                        return None;
                    }
                }
                Some(stats)
            });
            if let Some(w) = wait {
                consumers[k].wait_with(w, h.thread().clone());
            }
            lanes_stats.push(h);
        }
        let mut ledger = Ledger::default();
        let mut seps = Vec::with_capacity(SLICE / 4);
        for (j, piece) in slices.iter().enumerate() {
            let ok = match j % lanes {
                0 => simd::each_tick(piece, &mut seps, |t| {
                    apply(&mut ledger, t.sym as u8, t.side, t.price, t.qty);
                    true
                })
                .is_ok(),
                k => consume(&mut consumers[k - 1], &mut ledger),
            };
            if !ok {
                return None; // dropping the consumers stops the helpers
            }
        }
        drop(consumers);
        for h in lanes_stats {
            merge(&mut ledger, &h.join().ok()??);
        }
        Some(ledger)
    });
    ok.ok_or_else(|| bad_day(day))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::replay_text;
    use crate::ticks::{Format, SEED, write_day};

    #[test]
    fn in_turn_the_shared_ledgers_give_the_digest() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 20_000, Format::Text).unwrap();
        let naive = replay_text(&text[..]).unwrap();
        let store = simd::load(&text).unwrap();
        assert_eq!(one_writer(&store).summary(), naive);
        for how in [Shared::Mutex, Shared::Cas] {
            for threads in [1, 2, 4] {
                let (l, retries) = shared(&store, threads, how, true);
                assert_eq!(l.summary(), naive, "{how:?} {threads}");
                assert_eq!(retries, 0);
            }
        }
    }

    #[test]
    fn one_thread_needs_no_turn() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 5_000, Format::Text).unwrap();
        let store = simd::load(&text).unwrap();
        let want = one_writer(&store).summary();
        for how in [Shared::Mutex, Shared::Cas] {
            assert_eq!(shared(&store, 1, how, false).0.summary(), want);
        }
    }

    #[test]
    fn the_fennick_digest_with_one_owner_and_shared() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        let naive = replay_text(&text[..]).unwrap();
        for wait in
            [None, Some(Wait::Spin), Some(Wait::Yield), Some(Wait::Park)]
        {
            for (helpers, mine) in [(1, 1.0), (3, 0.0), (3, 0.75)] {
                let s =
                    replay_owner(&text, helpers, mine, wait).unwrap().summary();
                assert_eq!(s, naive, "{wait:?} {helpers} {mine}");
            }
        }
        for how in [Shared::Mutex, Shared::Cas] {
            for lanes in [1, 4] {
                let s = replay_shared(&text, lanes, how).unwrap().summary();
                assert_eq!(s, naive, "{how:?} {lanes}");
                assert_eq!(s.digest(), 0xa66b_c139_e992_3bdb);
            }
        }
    }

    #[test]
    fn a_bad_line_names_its_line_in_the_day() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 20_000, Format::Text).unwrap();
        for at in [text.len() / 2, text.len() - 50] {
            let mut bad = text.clone();
            let nl = at + bad[at..].iter().position(|&b| b == b'\n').unwrap();
            bad[nl + 3] = b'x';
            let want = simd::load(&bad).unwrap_err();
            for wait in [None, Some(Wait::Park)] {
                assert_eq!(
                    replay_owner(&bad, 3, 0.75, wait).unwrap_err(),
                    want
                );
            }
            assert_eq!(
                replay_shared(&bad, 4, Shared::Mutex).unwrap_err(),
                want
            );
        }
    }
}
