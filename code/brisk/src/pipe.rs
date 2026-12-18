//! The replay joined by rings (chapter 7).
//!
//! - `replay_two`: two threads. A parser thread scans and parses the day
//!   and pushes each tick into a ring; this thread pops them and keeps
//!   the book and the statistics. The two stages run at the same time.
//! - `replay_rings`: the day cut into slices of about 16 KiB, dealt round
//!   the lanes like cards. Lane 0 is this thread, which parses its own
//!   slices (each `mine` times a helper's size) and keeps the book for
//!   every tick; lanes 1 to `helpers` are helper threads, each joined to
//!   this thread by a ring of its own. Slice j belongs to lane j % lanes,
//!   so reading the lanes in turn gives the ticks in the day's order.
//!
//! Both print the naive replay's digest.

use crate::branch::apply;
use crate::ring::{Consumer, Producer, Ring};
use crate::simd;
use crate::store::Ledger;
use crate::ticks::{Side, Tick};

/// What travels in the rings: a tick's four hot fields (12 bytes), or
/// the end of a slice, or "this slice has a bad line".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Tick {
        sym: u8,
        side: Side,
        price: u32,
        qty: u32,
    },
    End,
    Bad,
}

impl Item {
    pub(crate) fn of(t: &Tick) -> Item {
        Item::Tick {
            sym: t.sym as u8,
            side: t.side,
            price: t.price,
            qty: t.qty,
        }
    }
}

/// Slots in each ring, and the bytes between its two counters.
pub const SLOTS: usize = 1024;
pub const GAP: usize = 128;
/// A helper's slice of the day, in bytes (each slice then runs on to the
/// end of its last line).
pub const SLICE: usize = 16 * 1024;
/// This thread's slices, as a share of a helper's: smaller, because this
/// thread also keeps the book for every tick (`brisk replay --rings`).
pub const MINE: f64 = 0.75;

/// The error of a bad day, with its line number in the whole day: the
/// one-thread load finds it (a slice knows only its own lines).
pub(crate) fn bad_day(day: &[u8]) -> String {
    simd::load(day)
        .err()
        .unwrap_or_else(|| "a slice failed".into())
}

/// Parse `piece` and push every tick, then End (or Bad). False if this
/// end must stop: a bad line, or a consumer that has gone.
fn produce(piece: &[u8], seps: &mut Vec<u32>, p: &mut Producer<Item>) -> bool {
    let mut open = true;
    let parsed = simd::each_tick(piece, seps, |t| {
        open = p.push(Item::of(t)).is_ok();
        open
    });
    let last = if parsed.is_ok() { Item::End } else { Item::Bad };
    open && p.push(last).is_ok() && parsed.is_ok()
}

/// Pop items until the end of one slice, applying each tick. False on
/// Bad, or if the producer went before the slice ended.
pub(crate) fn consume(c: &mut Consumer<Item>, ledger: &mut Ledger) -> bool {
    loop {
        match c.pop() {
            Some(Item::Tick {
                sym,
                side,
                price,
                qty,
            }) => apply(ledger, sym, side, price, qty),
            Some(Item::End) => return true,
            Some(Item::Bad) | None => return false,
        }
    }
}

/// Two threads: the parser on a thread of its own, the book on this one,
/// joined by one ring whose ends publish once every `batch` items.
pub fn replay_two(day: &[u8], batch: usize) -> Result<Ledger, String> {
    let mut ring = Ring::new(SLOTS, GAP);
    let (mut p, c) = ring.split(batch);
    let ok = std::thread::scope(|s| {
        let mut c = c;
        s.spawn(move || {
            crate::bench::prefer_fast_cores();
            let mut seps = Vec::with_capacity(day.len() / 6);
            produce(day, &mut seps, &mut p);
        });
        let mut ledger = Ledger::default();
        consume(&mut c, &mut ledger).then_some(ledger)
    });
    ok.ok_or_else(|| bad_day(day))
}

/// Cut the day into slices dealt round `lanes` lanes: lane 0's slices are
/// `mine` × SLICE bytes (0: lane 0 parses nothing), the others' SLICE,
/// each running on to just after a line end.
pub fn deal(day: &[u8], lanes: usize, mine: f64) -> Vec<&[u8]> {
    let mut out = Vec::with_capacity(day.len() / SLICE * 2 + lanes);
    let mut start = 0;
    while start < day.len() {
        let size = if out.len() % lanes == 0 {
            (SLICE as f64 * mine) as usize
        } else {
            SLICE
        };
        let mut cut = (start + size).min(day.len());
        while cut > start && cut < day.len() && day[cut - 1] != b'\n' {
            cut += 1;
        }
        out.push(&day[start..cut]);
        start = cut;
    }
    out
}

/// This thread and `helpers` helper threads, the day dealt round them in
/// slices; this thread keeps the book for every tick.
pub fn replay_rings(
    day: &[u8],
    helpers: usize,
    mine: f64,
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
    let ok = std::thread::scope(|s| {
        // the consumers live inside the scope: when this thread stops
        // early they are dropped, and a helper waiting for room stops
        let mut consumers = consumers;
        for (k, mut p) in producers.into_iter().enumerate() {
            let slices = &slices;
            s.spawn(move || {
                crate::bench::prefer_fast_cores();
                let mut seps = Vec::with_capacity(SLICE / 4);
                for piece in slices.iter().skip(k + 1).step_by(lanes) {
                    if !produce(piece, &mut seps, &mut p) {
                        return;
                    }
                }
            });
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
    fn an_item_is_twelve_bytes() {
        assert_eq!(size_of::<Item>(), 12);
    }

    #[test]
    fn slices_cover_the_day_and_end_at_line_ends() {
        let mut day = Vec::new();
        write_day(&mut day, SEED, 5000, Format::Text).unwrap();
        for (lanes, mine) in [(2, 1.0), (4, 0.0), (4, 0.75)] {
            let s = deal(&day, lanes, mine);
            assert_eq!(s.concat(), day);
            assert!(s.iter().all(|x| x.is_empty() || x.ends_with(b"\n")));
            if mine == 0.0 {
                assert!(s.iter().step_by(lanes).all(|x| x.is_empty()));
            }
        }
    }

    #[test]
    fn the_fennick_digest_through_the_rings() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        let naive = replay_text(&text[..]).unwrap();
        for batch in [1, 64] {
            let s = replay_two(&text, batch).unwrap().summary();
            assert_eq!(s, naive);
        }
        for (helpers, mine) in [(1, 1.0), (3, 0.0), (3, 0.75), (2, 0.5)] {
            let s = replay_rings(&text, helpers, mine).unwrap().summary();
            assert_eq!(s, naive);
            assert_eq!(s.digest(), 0xa66b_c139_e992_3bdb);
        }
    }

    #[test]
    fn a_bad_line_names_its_line_in_the_day() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 20_000, Format::Text).unwrap();
        // break a line in the middle of the day, and one near the end
        for at in [text.len() / 2, text.len() - 50] {
            let mut bad = text.clone();
            let nl = at + bad[at..].iter().position(|&b| b == b'\n').unwrap();
            bad[nl + 3] = b'x';
            let want = simd::load(&bad).unwrap_err();
            assert!(want.starts_with("line "), "{want}");
            assert_eq!(replay_two(&bad, 64).unwrap_err(), want);
            for mine in [0.0, 0.75] {
                assert_eq!(replay_rings(&bad, 3, mine).unwrap_err(), want);
            }
        }
    }
}
