//! The tick store (chapter 3): the day held in memory with no heap object
//! per tick, and the book and the statistics kept by instrument number
//! instead of by name.
//!
//! The naive replay (`replay.rs`) makes several small heap objects for
//! every line: a `String` for the line, a `Vec` for its fields, a `String`
//! for the symbol, a `Vec` for the parts of the time, and one more `String`
//! for each lookup in the book's and the statistics' `HashMap`. Here a line
//! is read in place (each field is a `&str` into the day's text), the
//! symbol becomes its number in `SYMBOLS`, and the eight instruments' books
//! and statistics are two arrays of eight.
//!
//! Two shapes of store, holding the same ticks:
//! - **an array of structs**, `Vec<Tick>`: one 24-byte record a tick, all
//!   six fields together;
//! - **a struct of arrays**, `Store`: one array a field, the four the
//!   replay reads for every tick (hot) apart from the two it does not
//!   read (cold).
//!
//! Both replays print the naive replay's digest.

use crate::replay::{Book, Summary, SymbolStats};
use crate::ticks::{SYMBOLS, Side, Tick};

/// The fields the replay reads for every tick: 10 bytes a tick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hot {
    /// The instrument's number in SYMBOLS.
    pub sym: Vec<u8>,
    pub side: Vec<Side>,
    /// Tenths of a penny.
    pub price: Vec<u32>,
    pub qty: Vec<u32>,
}

/// The fields the replay does not read: 12 bytes a tick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cold {
    pub seq: Vec<u32>,
    pub ts_ns: Vec<u64>,
}

/// The day as a struct of arrays, hot fields apart from cold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Store {
    pub hot: Hot,
    pub cold: Cold,
}

impl Store {
    pub fn push(&mut self, t: &Tick) {
        self.hot.sym.push(t.sym as u8);
        self.hot.side.push(t.side);
        self.hot.price.push(t.price);
        self.hot.qty.push(t.qty);
        self.cold.seq.push(t.seq);
        self.cold.ts_ns.push(t.ts_ns);
    }

    pub fn len(&self) -> usize {
        self.hot.sym.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Tick i, put back together from its six arrays.
    pub fn get(&self, i: usize) -> Option<Tick> {
        Some(Tick {
            seq: *self.cold.seq.get(i)?,
            ts_ns: self.cold.ts_ns[i],
            sym: self.hot.sym[i] as u16,
            side: self.hot.side[i],
            price: self.hot.price[i],
            qty: self.hot.qty[i],
        })
    }
}

/// Parse "17,08:00:01.234567890,ALDR,T,1234.5,300" into a Tick, reading
/// every field where it lies in the line: no heap object at all.
pub fn parse_tick(line: &str) -> Result<Tick, String> {
    let mut f = [""; 6];
    let mut fields = line.split(',');
    for slot in f.iter_mut() {
        *slot = fields.next().ok_or("fewer than 6 fields")?;
    }
    if fields.next().is_some() {
        return Err("more than 6 fields".into());
    }
    let num = |s: &str, what: &str| {
        s.parse::<u64>()
            .map_err(|_| format!("{what} {s:?} is not a number"))
    };
    let sym = SYMBOLS
        .iter()
        .position(|&s| s == f[2])
        .ok_or_else(|| format!("unknown symbol {:?}", f[2]))?;
    let side = match f[3] {
        "B" => Side::Bid,
        "A" => Side::Ask,
        "T" => Side::Trade,
        s => return Err(format!("side {s:?} is not B, A or T")),
    };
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

/// "08:00:01.234567890" as nanoseconds since midnight, without the naive
/// parser's Vec for the hours, minutes and seconds.
pub fn parse_time(s: &str) -> Result<u64, String> {
    let bad = || format!("time {s:?} is not HH:MM:SS.nnnnnnnnn");
    let (hms, frac) = s.split_once('.').ok_or_else(bad)?;
    let mut parts = hms.split(':').map(|p| p.parse::<u64>().ok());
    let (Some(Some(h)), Some(Some(m)), Some(Some(sec)), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(bad());
    };
    if frac.len() != 9 {
        return Err(bad());
    }
    let ns: u64 = frac.parse().map_err(|_| bad())?;
    Ok(((h * 60 + m) * 60 + sec) * 1_000_000_000 + ns)
}

/// Every tick line of a text file (comments and blank lines skipped), with
/// its line number for error messages.
pub(crate) fn tick_lines(
    text: &[u8],
) -> Result<impl Iterator<Item = (usize, &str)>, String> {
    let text =
        std::str::from_utf8(text).map_err(|e| format!("not text: {e}"))?;
    Ok(text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(i, l)| (i + 1, l)))
}

/// Read a text tick file into an array of structs.
pub fn load_aos(text: &[u8]) -> Result<Vec<Tick>, String> {
    tick_lines(text)?
        .map(|(n, l)| parse_tick(l).map_err(|e| format!("line {n}: {e}")))
        .collect()
}

/// Read a text tick file into a struct of arrays.
pub fn load_soa(text: &[u8]) -> Result<Store, String> {
    let mut store = Store::default();
    for (n, l) in tick_lines(text)? {
        store.push(&parse_tick(l).map_err(|e| format!("line {n}: {e}"))?);
    }
    Ok(store)
}

/// The book and the statistics of the eight instruments, by number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    pub ticks: u64,
    pub quotes: u64,
    pub crossed: u64,
    pub books: [Book; 8],
    pub stats: [SymbolStats; 8],
}

impl Ledger {
    /// Apply one tick: the book stage, then the stats stage (the same rules
    /// as `Summary::apply`).
    #[inline]
    pub fn apply(&mut self, sym: u8, side: Side, price: u32, qty: u32) {
        self.ticks += 1;
        match side {
            Side::Bid | Side::Ask => {
                self.quotes += 1;
                let book = &mut self.books[sym as usize];
                if side == Side::Bid {
                    book.bid = price;
                } else {
                    book.ask = price;
                }
                if book.bid > 0 && book.ask > 0 && book.bid >= book.ask {
                    self.crossed += 1;
                }
            }
            Side::Trade => {
                let s = &mut self.stats[sym as usize];
                if s.trades == 0 || price < s.low {
                    s.low = price;
                }
                s.high = s.high.max(price);
                s.trades += 1;
                s.volume += qty as u64;
                s.notional += price as u64 * qty as u64;
            }
        }
    }

    /// The answer in the naive replay's form, with an entry for each
    /// instrument the day mentioned, so it has the same digest.
    pub fn summary(&self) -> Summary {
        let mut s = Summary {
            ticks: self.ticks,
            quotes: self.quotes,
            crossed: self.crossed,
            ..Summary::default()
        };
        for (i, name) in SYMBOLS.iter().enumerate() {
            if self.books[i] != Book::default() {
                s.books.insert(name.to_string(), self.books[i]);
            }
            if self.stats[i].trades > 0 {
                s.stats.insert(name.to_string(), self.stats[i]);
            }
        }
        s
    }
}

/// Replay an array of structs.
pub fn replay_aos(ticks: &[Tick]) -> Ledger {
    let mut ledger = Ledger::default();
    for t in ticks {
        ledger.apply(t.sym as u8, t.side, t.price, t.qty);
    }
    ledger
}

/// Replay a struct of arrays: only the hot arrays are read.
pub fn replay_soa(store: &Store) -> Ledger {
    let h = &store.hot;
    let mut ledger = Ledger::default();
    let fields = h.sym.iter().zip(&h.side).zip(&h.price).zip(&h.qty);
    for (((&sym, &side), &price), &qty) in fields {
        ledger.apply(sym, side, price, qty);
    }
    ledger
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{parse_line, replay_text};
    use crate::ticks::{Day, Format, SEED, to_text, write_day};

    #[test]
    fn parses_a_line_in_place() {
        let t = parse_tick("17,08:00:01.234567890,ALDR,T,1234.5,300").unwrap();
        assert_eq!((t.seq, t.sym, t.side), (17, 0, Side::Trade));
        assert_eq!(t.ts_ns, 8 * 3_600_000_000_000 + 1_234_567_890);
        assert_eq!((t.price, t.qty), (12_345, 300));
        for bad in [
            "17,08:00:01.234567890,ALDR,X,1234.5,300",
            "17,08:00:01,ALDR,T,1234.5,300",
            "17,08:00:01.234567890,ZZZZ,T,1234.5,300",
            "17,08:00:01.234567890,ALDR,T,1234.5,300,9",
            "a,b",
        ] {
            assert!(parse_tick(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn same_ticks_as_the_naive_parser() {
        for t in Day::new(SEED, 3000) {
            let line = to_text(&t);
            assert_eq!(parse_tick(&line).unwrap(), t);
            let p = parse_line(&line).unwrap();
            assert_eq!(SYMBOLS[t.sym as usize], p.symbol);
        }
    }

    #[test]
    fn both_shapes_hold_the_same_ticks() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 5000, Format::Text).unwrap();
        let aos = load_aos(&text).unwrap();
        let soa = load_soa(&text).unwrap();
        assert_eq!(aos.len(), 5000);
        assert_eq!(soa.len(), 5000);
        for (i, t) in aos.iter().enumerate() {
            assert_eq!(soa.get(i), Some(*t));
        }
        assert_eq!(soa.get(5000), None);
    }

    #[test]
    fn a_tiny_day_by_hand() {
        // the five ticks of replay.rs's book_and_stats test
        let text = "# five ticks\n\
            0,08:00:00.000000001,ALDR,B,100.0,100\n\
            1,08:00:00.000000002,ALDR,A,100.5,100\n\
            2,08:00:00.000000003,ALDR,T,100.0,200\n\
            3,08:00:00.000000004,ALDR,T,101.0,100\n\
            4,08:00:00.000000005,ALDR,B,101.0,100\n";
        let l = replay_soa(&load_soa(text.as_bytes()).unwrap());
        assert_eq!((l.ticks, l.quotes, l.crossed), (5, 3, 1));
        assert_eq!(
            l.books[0],
            Book {
                bid: 1010,
                ask: 1005
            }
        );
        let st = l.stats[0];
        assert_eq!(
            (st.trades, st.volume, st.low, st.high),
            (2, 300, 1000, 1010)
        );
        // (1000 × 200 + 1010 × 100) / 300 = 1003.33... tenths
        assert_eq!(st.vwap(), 1003);
        assert_eq!(l, replay_aos(&load_aos(text.as_bytes()).unwrap()));
        assert_eq!(l.summary(), replay_text(text.as_bytes()).unwrap());
    }

    #[test]
    fn the_fennick_digest_from_both_stores() {
        // every faster replay prints the naive replay's digest
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        let naive = replay_text(&text[..]).unwrap();
        let aos = replay_aos(&load_aos(&text).unwrap()).summary();
        let soa = replay_soa(&load_soa(&text).unwrap()).summary();
        assert_eq!(aos, naive);
        assert_eq!(soa, naive);
        assert_eq!(soa.digest(), 0xa66b_c139_e992_3bdb);
    }

    #[test]
    fn bad_input_is_an_error_with_its_line() {
        let text =
            b"# day\n0,08:00:00.000000001,ALDR,B,100.0,100\nnot a tick\n";
        let e = load_soa(text).unwrap_err();
        assert!(e.starts_with("line 3: "), "{e}");
        assert!(load_aos(&[0xff, 0xfe]).is_err());
    }

    #[test]
    fn the_sizes_the_chapter_counts() {
        assert_eq!(size_of::<Tick>(), 24);
        assert_eq!(size_of::<Side>(), 1);
    }
}
