//! A synthetic trading day of price ticks: the input of every replay in the
//! book. No real market data: eight invented instruments, prices that wander
//! from a seeded generator, the same day on every machine.
//!
//! A tick is one event in the day: a new best bid (someone will buy at this
//! price), a new best ask (someone will sell at this price), or a trade.
//!
//! Two file formats, holding the same ticks:
//! - **text**, one tick a line, the way a feed handler logs it:
//!   `17,08:00:01.234567890,ALDR,T,1234.5,300` (sequence number, time of
//!   day, symbol, side B/A/T, price in pence with one decimal, quantity);
//!   the first line is a `#` comment naming the seed;
//! - **binary**: a 16-byte header (`BRSK`, version, record size, count) and
//!   then one 24-byte little-endian record per tick (`encode`).
//!
//! The day is a pure function of (seed, count): `Day::new("fennick", n)`
//! gives the same n ticks everywhere, so a replay's answer is a fixed fact.

use std::io::{self, BufWriter, Write};
use std::path::Path;

/// The book's seed (code/lab/env.sh, BRISK_SEED).
pub const SEED: &str = "fennick";

/// The invented instruments. None is a real company's ticker.
pub const SYMBOLS: [&str; 8] = [
    "ALDR", "BRKH", "CAVN", "DUNM", "ELMS", "FROW", "GLEN", "HTHR",
];

/// The opening prices, in tenths of a penny (12,345 = 1234.5p).
const OPEN_PRICES: [u32; 8] =
    [12_345, 4_820, 31_570, 960, 7_415, 22_080, 1_655, 5_390];

/// The day runs from 08:00 to 16:30 (the London market's hours).
pub const OPEN_NS: u64 = 8 * 3_600 * 1_000_000_000;
pub const SPAN_NS: u64 = 8 * 3_600 * 1_000_000_000 + 30 * 60 * 1_000_000_000;

pub const MAGIC: [u8; 4] = *b"BRSK";
pub const VERSION: u16 = 1;
pub const HEADER: usize = 16;
pub const RECORD: usize = 24;

/// Which kind of event a tick is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// A new best bid: the highest price a buyer is offering.
    Bid,
    /// A new best ask: the lowest price a seller is asking.
    Ask,
    /// A trade at this price and quantity.
    Trade,
}

impl Side {
    pub fn letter(self) -> u8 {
        match self {
            Side::Bid => b'B',
            Side::Ask => b'A',
            Side::Trade => b'T',
        }
    }

    pub fn from_letter(b: u8) -> Option<Side> {
        match b {
            b'B' => Some(Side::Bid),
            b'A' => Some(Side::Ask),
            b'T' => Some(Side::Trade),
            _ => None,
        }
    }
}

/// One tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    /// Position in the day, from 0.
    pub seq: u32,
    /// Nanoseconds since midnight.
    pub ts_ns: u64,
    /// Index into SYMBOLS.
    pub sym: u16,
    pub side: Side,
    /// Tenths of a penny.
    pub price: u32,
    /// Shares.
    pub qty: u32,
}

/// FNV-1a, 64 bits: the book's fingerprint for seeds and checksums (not a
/// cryptographic hash; fast, simple and the same everywhere).
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// SplitMix64, seeded from a word: small, fast, and the same sequence on
/// every machine.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn from_seed(seed: &str) -> Rng {
        Rng(fnv1a64(seed.as_bytes()))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number from 0 to n - 1 (n > 0), without the bias of `% n`.
    pub fn below(&mut self, n: u64) -> u64 {
        ((self.next_u64() as u128 * n as u128) >> 64) as u64
    }
}

/// The day's ticks, in order: an iterator.
#[derive(Clone, Debug)]
pub struct Day {
    rng: Rng,
    n: u32,
    i: u32,
    mid: [u32; 8],
}

impl Day {
    /// The first `n` ticks of the day for `seed`, spread evenly over the
    /// trading hours.
    pub fn new(seed: &str, n: u32) -> Day {
        Day {
            rng: Rng::from_seed(seed),
            n,
            i: 0,
            mid: OPEN_PRICES,
        }
    }
}

impl Iterator for Day {
    type Item = Tick;

    fn next(&mut self) -> Option<Tick> {
        if self.i >= self.n {
            return None;
        }
        let (i, n) = (self.i as u64, self.n as u64);
        self.i += 1;
        let r = &mut self.rng;
        // the busy instruments come first: the smaller of two draws
        let sym = r.below(8).min(r.below(8)) as usize;
        // the mid price takes a step of -0.5p, 0 or +0.5p
        let step = r.below(3) as i64 - 1;
        let mid = (self.mid[sym] as i64 + 5 * step).max(100) as u32;
        self.mid[sym] = mid;
        let kind = r.below(10);
        let half_spread = 5 * (1 + r.below(3) as u32);
        let (side, price) = match kind {
            0..=3 => (Side::Bid, mid - half_spread.min(mid - 1)),
            4..=7 => (Side::Ask, mid + half_spread),
            _ => (Side::Trade, mid),
        };
        let qty = 100 * (1 + r.below(20) as u32);
        let slot = SPAN_NS / n;
        let jitter = if slot > 0 { r.below(slot) } else { 0 };
        Some(Tick {
            seq: i as u32,
            ts_ns: OPEN_NS + i * SPAN_NS / n + jitter,
            sym: sym as u16,
            side,
            price,
            qty,
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = (self.n - self.i) as usize;
        (left, Some(left))
    }
}

/// A tick as its 24-byte binary record (little-endian): seq u32, ts_ns
/// u64, price u32, qty u32, sym u16, side u8 (B, A or T), one zero byte.
pub fn encode(t: &Tick) -> [u8; RECORD] {
    let mut b = [0u8; RECORD];
    b[0..4].copy_from_slice(&t.seq.to_le_bytes());
    b[4..12].copy_from_slice(&t.ts_ns.to_le_bytes());
    b[12..16].copy_from_slice(&t.price.to_le_bytes());
    b[16..20].copy_from_slice(&t.qty.to_le_bytes());
    b[20..22].copy_from_slice(&t.sym.to_le_bytes());
    b[22] = t.side.letter();
    b
}

/// The tick in a 24-byte record, or None if the record is malformed.
pub fn decode(b: &[u8]) -> Option<Tick> {
    if b.len() < RECORD || b[23] != 0 {
        return None;
    }
    let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let sym = u16::from_le_bytes([b[20], b[21]]);
    if sym as usize >= SYMBOLS.len() {
        return None;
    }
    Some(Tick {
        seq: u32_at(0),
        ts_ns: u64::from_le_bytes(b[4..12].try_into().unwrap()),
        price: u32_at(12),
        qty: u32_at(16),
        sym,
        side: Side::from_letter(b[22])?,
    })
}

/// The binary file's header: magic, version, record size, tick count.
pub fn header(count: u64) -> [u8; HEADER] {
    let mut h = [0u8; HEADER];
    h[0..4].copy_from_slice(&MAGIC);
    h[4..6].copy_from_slice(&VERSION.to_le_bytes());
    h[6..8].copy_from_slice(&(RECORD as u16).to_le_bytes());
    h[8..16].copy_from_slice(&count.to_le_bytes());
    h
}

/// The tick count in a binary file's header, or an error that says what
/// is wrong with it.
pub fn read_header(h: &[u8]) -> Result<u64, String> {
    if h.len() < HEADER || h[0..4] != MAGIC {
        return Err("not a brisk binary tick file (no BRSK header)".into());
    }
    let version = u16::from_le_bytes([h[4], h[5]]);
    let record = u16::from_le_bytes([h[6], h[7]]);
    if version != VERSION || record as usize != RECORD {
        return Err(format!(
            "tick file version {version}, record {record} bytes: \
             this brisk reads version {VERSION}, {RECORD} bytes"
        ));
    }
    Ok(u64::from_le_bytes(h[8..16].try_into().unwrap()))
}

/// Nanoseconds since midnight as HH:MM:SS.nnnnnnnnn.
pub fn fmt_time(ts_ns: u64) -> String {
    let s = ts_ns / 1_000_000_000;
    format!(
        "{:02}:{:02}:{:02}.{:09}",
        s / 3600,
        s / 60 % 60,
        s % 60,
        ts_ns % 1_000_000_000
    )
}

/// A tick as one line of the text format (no newline).
pub fn to_text(t: &Tick) -> String {
    format!(
        "{},{},{},{},{}.{},{}",
        t.seq,
        fmt_time(t.ts_ns),
        SYMBOLS[t.sym as usize],
        t.side.letter() as char,
        t.price / 10,
        t.price % 10,
        t.qty
    )
}

/// The first line of a text file.
pub fn text_header(seed: &str, count: u64) -> String {
    format!("# brisk ticks v{VERSION}, seed {seed}, {count} ticks")
}

/// The output format of `write_day`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Binary,
}

/// Write the first `n` ticks of `seed`'s day to `out`. Returns the bytes
/// written.
pub fn write_day(
    out: impl Write,
    seed: &str,
    n: u32,
    format: Format,
) -> io::Result<u64> {
    let mut w = BufWriter::with_capacity(1 << 16, out);
    let mut bytes = 0u64;
    match format {
        Format::Binary => {
            w.write_all(&header(n as u64))?;
            bytes += HEADER as u64;
            for t in Day::new(seed, n) {
                w.write_all(&encode(&t))?;
                bytes += RECORD as u64;
            }
        }
        Format::Text => {
            let h = text_header(seed, n as u64);
            writeln!(w, "{h}")?;
            bytes += h.len() as u64 + 1;
            for t in Day::new(seed, n) {
                let line = to_text(&t);
                writeln!(w, "{line}")?;
                bytes += line.len() as u64 + 1;
            }
        }
    }
    w.flush()?;
    Ok(bytes)
}

/// The tick count for a binary file of `bytes` bytes (the header, then
/// whole records). `brisk gen --size` uses it for both formats, so the same
/// size gives the same ticks whichever format is written.
pub fn ticks_for_size(bytes: u64) -> u32 {
    (bytes.saturating_sub(HEADER as u64) / RECORD as u64).min(u32::MAX as u64)
        as u32
}

/// Read "64M", "512K", "1G", "1000" (bytes; K, M and G are powers of 1024).
pub fn parse_size(s: &str) -> Result<u64, String> {
    let s = s.trim();
    let (num, mult) = match s.char_indices().last() {
        Some((i, 'K' | 'k')) => (&s[..i], 1u64 << 10),
        Some((i, 'M' | 'm')) => (&s[..i], 1 << 20),
        Some((i, 'G' | 'g')) => (&s[..i], 1 << 30),
        _ => (s, 1),
    };
    num.parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(mult))
        .ok_or_else(|| format!("{s:?} is not a size (try 64M, 512K, 1G)"))
}

/// `brisk gen [--size 64M | --ticks N] [--text | --binary] FILE`
pub fn gen_main(args: &[String]) -> Result<(), String> {
    let mut size = None;
    let mut count = None;
    let mut format = Format::Binary;
    let mut path = None;
    let mut seed = std::env::var("BRISK_SEED").unwrap_or_else(|_| SEED.into());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--size" => {
                let v = it.next().ok_or("--size needs a value (64M)")?;
                size = Some(parse_size(v)?);
            }
            "--ticks" => {
                let v = it.next().ok_or("--ticks needs a number")?;
                count = Some(
                    v.parse::<u32>()
                        .map_err(|_| format!("--ticks {v:?}: not a number"))?,
                );
            }
            "--seed" => seed = it.next().ok_or("--seed needs a word")?.clone(),
            "--text" => format = Format::Text,
            "--binary" => format = Format::Binary,
            s if s.starts_with("--") => {
                return Err(format!("unknown option {s}"));
            }
            s => path = Some(s.to_string()),
        }
    }
    let path = path.ok_or(
        "usage: brisk gen [--size 64M | --ticks N] [--text | --binary] FILE",
    )?;
    let n = match (count, size) {
        (Some(n), _) => n,
        (None, Some(b)) => ticks_for_size(b),
        (None, None) => ticks_for_size(64 << 20),
    };
    let file = std::fs::File::create(Path::new(&path))
        .map_err(|e| format!("{path}: {e}"))?;
    let bytes = write_day(file, &seed, n, format)
        .map_err(|e| format!("{path}: {e}"))?;
    let kind = match format {
        Format::Text => "text",
        Format::Binary => "binary",
    };
    println!(
        "{path}: {} ticks, seed {seed}, {kind}, {} bytes",
        crate::meter::group(n as u64),
        crate::meter::group(bytes)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_day() {
        let a: Vec<Tick> = Day::new(SEED, 1000).collect();
        let b: Vec<Tick> = Day::new(SEED, 1000).collect();
        assert_eq!(a, b);
        let c: Vec<Tick> = Day::new("rowe", 1000).collect();
        assert_ne!(a, c);
    }

    #[test]
    fn the_fennick_day_is_fixed() {
        // The book's day: these values are printed in the text, so a change
        // to the generator must change the book too.
        let mut bin = Vec::new();
        write_day(&mut bin, SEED, 100_000, Format::Binary).unwrap();
        assert_eq!(bin.len(), HEADER + 100_000 * RECORD);
        assert_eq!(fnv1a64(&bin), FENNICK_100K_BIN);
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        assert_eq!(fnv1a64(&text), FENNICK_100K_TEXT);
        let first = Day::new(SEED, 100_000).next().unwrap();
        assert_eq!(to_text(&first), FENNICK_FIRST_LINE);
    }

    // The fingerprints of the fennick day, 100,000 ticks.
    const FENNICK_100K_BIN: u64 = 0x18ac_6a9c_f586_69f8;
    const FENNICK_100K_TEXT: u64 = 0xde86_5f45_8446_52bb;
    const FENNICK_FIRST_LINE: &str = "0,08:00:00.228303053,FROW,A,2209.5,100";

    #[test]
    fn records_round_trip() {
        for t in Day::new(SEED, 5000) {
            assert_eq!(decode(&encode(&t)), Some(t));
        }
        let mut bad = encode(&Day::new(SEED, 1).next().unwrap());
        bad[22] = b'X';
        assert_eq!(decode(&bad), None);
        assert_eq!(read_header(&header(42)), Ok(42));
        assert!(read_header(b"not a tick file!").is_err());
    }

    #[test]
    fn the_day_is_in_order_and_in_hours() {
        let ticks: Vec<Tick> = Day::new(SEED, 20_000).collect();
        assert!(ticks.windows(2).all(|w| w[0].ts_ns <= w[1].ts_ns));
        assert!(ticks[0].ts_ns >= OPEN_NS);
        assert!(ticks.last().unwrap().ts_ns < OPEN_NS + SPAN_NS);
        assert!(ticks.iter().all(|t| t.price >= 1 && t.qty >= 100));
        // a prefix of a longer day is not the shorter day (the ticks
        // spread over the whole session), but the symbols and prices are
        let short: Vec<Tick> = Day::new(SEED, 10).collect();
        for (s, l) in short.iter().zip(&ticks) {
            assert_eq!(
                (s.sym, s.side, s.price, s.qty),
                (l.sym, l.side, l.price, l.qty)
            );
            assert_ne!(s.ts_ns, l.ts_ns);
        }
    }

    #[test]
    fn sizes_and_times() {
        assert_eq!(parse_size("64M"), Ok(64 << 20));
        assert_eq!(parse_size("512k"), Ok(512 << 10));
        assert_eq!(parse_size("1000"), Ok(1000));
        assert!(parse_size("lots").is_err());
        assert_eq!(ticks_for_size(16 + 24 * 10 + 5), 10);
        assert_eq!(fmt_time(OPEN_NS + 1_234_567_890), "08:00:01.234567890");
    }
}
