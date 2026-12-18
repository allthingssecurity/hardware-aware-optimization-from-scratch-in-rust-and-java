//! Guessing branches (chapter 4): loops that keep a branch, or choose
//! without one, and a parser that asks no question it would have to guess.
//!
//! An `if` compiles to a conditional branch: an instruction that jumps or
//! does not, depending on a value. The core guesses which way each branch
//! goes before the value is known; on data with no pattern half its guesses
//! are wrong, and each wrong guess throws work away.
//!
//! - `kept_sum`, `select_sum`, `plain_sum`: one `if` over a slice of
//!   numbers, three ways: a branch the compiler must keep, a conditional
//!   select (no branch), and the compiler's own choice;
//! - `sym_of`, `KIND`, `parse_tick`: the chapter 3 parser's two searches
//!   (which instrument? which kind of tick?) replaced by lookups;
//! - `apply`, `replay`, `load`: the pass, with the book's bid-or-ask choice
//!   made by a select.
//!
//! The replay built from these (`brisk replay --lookup`) prints the naive
//! replay's digest.

use crate::store::{Ledger, Store, parse_time, tick_lines};
use crate::ticks::{SYMBOLS, Side, Tick};
use std::hint::select_unpredictable;

/// An empty piece of inline assembly. It emits no instruction, but the
/// compiler cannot see inside it, so it may not move it, merge it with
/// another, or remove the branch around it.
#[inline(always)]
fn opaque() {
    // SAFETY: the template is empty: no instruction runs, no register,
    // flag or memory changes (nomem, nostack, preserves_flags say so).
    unsafe { std::arch::asm!("", options(nomem, nostack, preserves_flags)) }
}

/// Add up the numbers that are at least `limit`, with a branch: the empty
/// asm in the taken arm stops the compiler from turning the `if` into
/// anything else.
#[inline(never)]
pub fn kept_sum(v: &[u32], limit: u32) -> u64 {
    let mut s = 0;
    for &x in v {
        if x >= limit {
            opaque();
            s += x as u64;
        }
    }
    s
}

/// The same sum with no branch: both answers are ready (x and 0), and a
/// select picks one. The empty asm keeps the loop one number at a time.
#[inline(never)]
pub fn select_sum(v: &[u32], limit: u32) -> u64 {
    let mut s = 0;
    for &x in v {
        s += select_unpredictable(x >= limit, x as u64, 0);
        opaque();
    }
    s
}

/// The same sum as anyone would write it: the compiler chooses.
#[inline(never)]
pub fn plain_sum(v: &[u32], limit: u32) -> u64 {
    let mut s = 0;
    for &x in v {
        if x >= limit {
            s += x as u64;
        }
    }
    s
}

/// The instrument's number, from its first letter: the eight names start
/// with A to H, so the letter is the number, and one comparison (true on
/// every good line) checks the rest of the name. No search, no guess.
pub fn sym_of(name: &str) -> Option<u8> {
    let i = name.as_bytes().first()?.wrapping_sub(b'A') as usize;
    (i < SYMBOLS.len() && SYMBOLS[i] == name).then_some(i as u8)
}

/// The kind of tick for each of the 256 values of a byte: B, A and T, and
/// None for the rest. One load instead of a chain of comparisons.
pub const KIND: [Option<Side>; 256] = {
    let mut t = [None; 256];
    t[b'B' as usize] = Some(Side::Bid);
    t[b'A' as usize] = Some(Side::Ask);
    t[b'T' as usize] = Some(Side::Trade);
    t
};

/// Chapter 3's `parse_tick` with its two searches replaced by lookups:
/// the instrument by `sym_of`, the kind by `KIND`. The rest is the same.
pub fn parse_tick(line: &str) -> Result<Tick, String> {
    let mut f = [""; 6];
    let mut fields = line.split(',');
    for slot in f.iter_mut() {
        *slot = fields.next().ok_or("fewer than 6 fields")?;
    }
    if fields.next().is_some() {
        return Err("more than 6 fields".into());
    }
    parse_fields(&f)
}

/// The six fields of a line, already cut at its commas, as a Tick
/// (chapter 5 split this out of `parse_tick`, so the scan of `simd.rs`
/// can hand it fields it cut itself).
pub fn parse_fields(f: &[&str; 6]) -> Result<Tick, String> {
    let num = |s: &str, what: &str| {
        s.parse::<u64>()
            .map_err(|_| format!("{what} {s:?} is not a number"))
    };
    let sym =
        sym_of(f[2]).ok_or_else(|| format!("unknown symbol {:?}", f[2]))?;
    let side = match f[3].as_bytes() {
        [c] => KIND[*c as usize],
        _ => None,
    }
    .ok_or_else(|| format!("side {:?} is not B, A or T", f[3]))?;
    let (pence, tenths) = f[4]
        .split_once('.')
        .ok_or_else(|| format!("price {:?} has no decimal point", f[4]))?;
    Ok(Tick {
        seq: num(f[0], "sequence number")? as u32,
        ts_ns: parse_time(f[1])?,
        sym: sym as u16,
        side,
        price: (num(pence, "price")? * 10 + num(tenths, "price")?) as u32,
        qty: num(f[5], "quantity")? as u32,
    })
}

/// Read a text tick file into the struct of arrays, with `parse_tick`.
pub fn load(text: &[u8]) -> Result<Store, String> {
    let mut store = Store::default();
    for (n, l) in tick_lines(text)? {
        store.push(&parse_tick(l).map_err(|e| format!("line {n}: {e}"))?);
    }
    Ok(store)
}

/// `Ledger::apply` with the book's choice made by a select: a quote's
/// price goes to the bid or the ask through a pointer picked with no
/// branch. Trade or quote is still a branch (four ticks in five are
/// quotes), and so is the rare crossed book.
#[inline]
pub fn apply(l: &mut Ledger, sym: u8, side: Side, price: u32, qty: u32) {
    l.ticks += 1;
    if side == Side::Trade {
        let s = &mut l.stats[sym as usize];
        if s.trades == 0 || price < s.low {
            s.low = price;
        }
        s.high = s.high.max(price);
        s.trades += 1;
        s.volume += qty as u64;
        s.notional += price as u64 * qty as u64;
    } else {
        l.quotes += 1;
        let book = &mut l.books[sym as usize];
        let (bid, ask) = (&mut book.bid, &mut book.ask);
        *select_unpredictable(side == Side::Bid, bid, ask) = price;
        if book.bid > 0 && book.ask > 0 && book.bid >= book.ask {
            l.crossed += 1;
        }
    }
}

/// The pass over the hot arrays, with `apply`.
pub fn replay(store: &Store) -> Ledger {
    let h = &store.hot;
    let mut ledger = Ledger::default();
    let fields = h.sym.iter().zip(&h.side).zip(&h.price).zip(&h.qty);
    for (((&sym, &side), &price), &qty) in fields {
        apply(&mut ledger, sym, side, price, qty);
    }
    ledger
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::replay_text;
    use crate::store::{load_soa, replay_soa};
    use crate::ticks::{Day, Format, SEED, to_text, write_day};

    #[test]
    fn three_sums_one_answer() {
        // 8 numbers by hand: 200 + 130 + 255 = 585 are at least 128
        let v = [3, 200, 127, 130, 0, 255, 64, 100];
        for f in [kept_sum, select_sum, plain_sum] {
            assert_eq!(f(&v, 128), 585);
            assert_eq!(f(&[], 128), 0);
        }
    }

    #[test]
    fn lookups_by_hand() {
        assert_eq!(sym_of("ALDR"), Some(0));
        assert_eq!(sym_of("HTHR"), Some(7));
        assert_eq!(sym_of("AXXX"), None);
        assert_eq!(sym_of("IVY"), None);
        assert_eq!(sym_of(""), None);
        assert_eq!(KIND[b'B' as usize], Some(Side::Bid));
        assert_eq!(KIND[b'T' as usize], Some(Side::Trade));
        assert_eq!(KIND[b'b' as usize], None);
        assert_eq!(KIND.iter().filter(|k| k.is_some()).count(), 3);
    }

    #[test]
    fn same_ticks_as_chapter_3s_parser() {
        for t in Day::new(SEED, 3000) {
            let line = to_text(&t);
            assert_eq!(parse_tick(&line), crate::store::parse_tick(&line));
        }
        for bad in [
            "17,08:00:01.234567890,ALDR,X,1234.5,300",
            "17,08:00:01.234567890,ALDR,BB,1234.5,300",
            "17,08:00:01.234567890,ZZZZ,T,1234.5,300",
            "17,08:00:01.234567890,ALDRX,T,1234.5,300",
            "17,08:00:01.234567890,ALDR,T,1234.5,300,9",
            "a,b",
        ] {
            assert_eq!(parse_tick(bad), crate::store::parse_tick(bad), "{bad}");
        }
    }

    #[test]
    fn the_fennick_digest_from_the_lookup_replay() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        let store = load(&text).unwrap();
        assert_eq!(store, load_soa(&text).unwrap());
        assert_eq!(replay(&store), replay_soa(&store));
        let s = replay(&store).summary();
        assert_eq!(s, replay_text(&text[..]).unwrap());
        assert_eq!(s.digest(), 0xa66b_c139_e992_3bdb);
    }

    #[test]
    fn bad_input_is_an_error_with_its_line() {
        let text = b"# day\n0,08:00:00.000000001,ALDR,B,100.0,100\nx,y\n";
        assert_eq!(load(text).unwrap_err(), load_soa(text).unwrap_err());
        assert!(load(&[0xff, 0xfe]).is_err());
    }
}
