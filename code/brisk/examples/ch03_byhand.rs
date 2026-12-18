//! Chapter 3, every number the chapter works by hand, worked again by a
//! second calculator: the standard library only, never the brisk library,
//! so a bug in brisk cannot both make a number and confirm it.
//!
//!   cargo run -q --release --example ch03_byhand              (in code/)
//!   cargo run -q --release --example ch03_byhand -- --answers
//!
//! One line per step, in the order the chapter shows them, each labelled
//! with its section. A number that starts from a measurement is copied
//! here from the results file named beside it (an M4 Pro Mac; yours will
//! differ). The answers to Guess first, Your turn and the quiz's by-hand
//! questions print only with --answers.

use std::mem::{align_of, size_of};

// results/raw/ch03-boxes.txt
const BOX_GAP: f64 = 16.0;
const FLAT_NS: f64 = 0.094;
const BOXED_NS: f64 = 0.229;
const SHUFFLED_NS: f64 = 2.33;
const FLAT_IPC: f64 = 2.82;
const BOXED_IPC: f64 = 3.22;
const SHUFFLED_IPC: f64 = 0.29;
const SHUFFLED_GAP: u64 = 18_753_728;

// results/raw/ch03-java-boxes.txt and ch03-java-boxes-compact.txt
const J_LONGS_IN_ORDER: f64 = 0.303;
const J_LONGS_SHUFFLED: f64 = 2.81;
const J_LONGS_IN_ORDER_COMPACT: f64 = 0.259;
const J_LONGS_SHUFFLED_COMPACT: f64 = 2.37;
// results/raw/ch03-java-noescape.txt
const J_DROP_NS: f64 = 0.249;
const J_DROP_NS_NOESCAPE: f64 = 1.25;

// results/raw/ch03-replay.txt
const NAIVE_NS: f64 = 182.0;
const SOA_NS: f64 = 75.6;
const NAIVE_INSTR: f64 = 4_141.0;
const SOA_INSTR: f64 = 1_534.0;
// results/raw/ch03-replay-aos.txt (soa: ch03-replay.txt again)
const AOS_REPLAY_NS: f64 = 74.7;
const SOA_REPLAY_NS_2: f64 = 75.6;

// results/raw/ch03-store.txt, the busy day of 2,796,202 ticks
const PASS_AOS_NS: f64 = 3.57;
const PASS_SOA_NS: f64 = 4.12;
const VOLUME_AOS_NS: f64 = 0.254;
const VOLUME_SOA_NS: f64 = 0.043;

// Your turn 3, measured once by hand (the notional added to ch03_store.rs),
// the busy day of 2,796,202 ticks
const NOTIONAL_AOS_NS: f64 = 0.268;
const NOTIONAL_SOA_NS: f64 = 0.092;

// results/raw/ch03-java-replay.txt
const J_NAIVE_NS: f64 = 212.0;
const J_NAIVE_BYTES: f64 = 1_137.0;
const J_STORE_NS: f64 = 89.4;
const J_TICKS_NS: f64 = 93.0;
// results/raw/ch01-java-replay.txt (NaiveReplay) and
// results/raw/ch03-java-replay-noescape.txt (both, escape analysis off)
const J_NAIVE_BYTES_CH01: f64 = 1_081.0;
const J_NAIVE_BYTES_NOESCAPE: f64 = 1_361.0;

// fixed: the day (results/raw/ch03-gen.txt)
const DAY_BYTES: f64 = 4_290_693.0;
const TICKS: f64 = 100_000.0;
const BUSY_TICKS: u64 = 2_796_202;
const MIB: f64 = 1_048_576.0;

// results/raw/ch03-table.txt: rows 1 and 2, as chapter 2 left them
const ROW1_RUST: f64 = 178.0;
const ROW1_JAVA: f64 = 190.0;

/// Round `n` up to a multiple of `to` (an object's size, HotSpot's 8).
fn round_up(n: u64, to: u64) -> u64 {
    n.div_ceil(to) * to
}

fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The layout C uses: each field at the next multiple of its alignment, the
/// whole a multiple of the largest. Returns (offsets, size).
fn c_layout(fields: &[(u64, u64)]) -> (Vec<u64>, u64) {
    let (mut at, mut max_align, mut offsets) = (0, 1, Vec::new());
    for &(size, align) in fields {
        at = round_up(at, align);
        offsets.push(at);
        at += size;
        max_align = max_align.max(align);
    }
    (offsets, round_up(at, max_align))
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");
    let n = 4_000_000u64;

    // §3.1 a drawer of slips
    let flat = 8;
    let boxed = 8 + BOX_GAP as u64;
    println!(
        "§3.1 four prices in place: 4 × 8 = {} bytes, of a 64-byte line",
        4 * 8
    );
    println!(
        "§3.1 a boxed price: 8 of pointer + {BOX_GAP:.0} of block = {boxed} \
         bytes; {boxed} / {flat} = {} times",
        boxed / flat
    );
    println!(
        "§3.1 {} prices: {} bytes in place, {} boxed",
        group(n),
        group(n * flat),
        group(n * boxed)
    );
    println!(
        "§3.1 in order / flat: {BOXED_NS} / {FLAT_NS} = {:.1}; shuffled / in \
         order: {SHUFFLED_NS} / {BOXED_NS} = {:.1}; shuffled / flat = {:.0}",
        BOXED_NS / FLAT_NS,
        SHUFFLED_NS / BOXED_NS,
        SHUFFLED_NS / FLAT_NS
    );
    println!(
        "§3.1 bytes a nanosecond: flat {flat} / {FLAT_NS} = {:.0}; boxed \
         {boxed} / {BOXED_NS} = {:.0}",
        flat as f64 / FLAT_NS,
        boxed as f64 / BOXED_NS
    );
    println!(
        "§3.1 shuffled gap: {} bytes / 1,048,576 = {:.0} MiB",
        group(SHUFFLED_GAP),
        SHUFFLED_GAP as f64 / MIB
    );
    println!("§3.1 IPC {FLAT_IPC}, {BOXED_IPC}, then {SHUFFLED_IPC} shuffled");

    // §3.2 how many bytes is a value
    println!(
        "§3.2 size and align: u8 {} {}, u32 {} {}, u64 {} {}",
        size_of::<u8>(),
        align_of::<u8>(),
        size_of::<u32>(),
        align_of::<u32>(),
        size_of::<u64>(),
        align_of::<u64>()
    );
    let (off, size) = c_layout(&[(1, 1), (8, 8), (4, 4)]);
    println!(
        "§3.2 QuoteC (side u8, price u64, qty u32) in order: offsets {:?}; \
         1 + 7 + 8 + 4 + 4 = {size} bytes, {} of data",
        off,
        1 + 8 + 4
    );
    let (off, size) = c_layout(&[(8, 8), (4, 4), (1, 1)]);
    println!(
        "§3.2 largest first (price, qty, side): offsets {off:?}; 8 + 4 + 1 + 3 = {size} bytes"
    );
    let tick_data = 8 + 4 + 4 + 4 + 2 + 1;
    println!(
        "§3.2 Tick: 8 + 4 + 4 + 4 + 2 + 1 = {tick_data} bytes of data, \
         rounded up to a multiple of 8: {}",
        round_up(tick_data, 8)
    );
    println!(
        "§3.2 String: pointer 8 + length 8 + capacity 8 = {}",
        8 + 8 + 8
    );

    // §3.3 the same prices in Java (12-byte header, 4-byte references)
    let long = round_up(12 + 8, 8);
    let object = round_up(12, 8);
    println!("§3.3 Long: header 12 + long 8 = 20, rounded up to {long}");
    println!("§3.3 Object: header 12, rounded up to {object}");
    println!(
        "§3.3 a price in a Long[]: 4 + {long} = {} bytes; against 8: {:.1} times",
        4 + long,
        (4 + long) as f64 / 8.0
    );
    println!(
        "§3.3 {} prices: long[] {} bytes, Long[] with its Longs {}",
        group(n),
        group(n * 8),
        group(n * (4 + long))
    );
    println!(
        "§3.3 shuffled / in order: {J_LONGS_SHUFFLED} / {J_LONGS_IN_ORDER} = {:.0}",
        J_LONGS_SHUFFLED / J_LONGS_IN_ORDER
    );
    println!(
        "§3.3 box and drop, escape analysis off / on: {J_DROP_NS_NOESCAPE} / \
         {J_DROP_NS} = {:.0} times",
        J_DROP_NS_NOESCAPE / J_DROP_NS
    );

    // §3.4 compact object headers (8-byte header)
    let long_c = round_up(8 + 8, 8);
    println!(
        "§3.4 Long: 8 + 8 = {long_c}; Object: {}; a price in a Long[]: 4 + \
         {long_c} = {}",
        round_up(8, 8),
        4 + long_c
    );
    println!(
        "§3.4 Longs a 64-byte line: 64 / {long} = {:.2}, 64 / {long_c} = {:.0}",
        64.0 / long as f64,
        64.0 / long_c as f64
    );
    println!(
        "§3.4 in order: {J_LONGS_IN_ORDER} / {J_LONGS_IN_ORDER_COMPACT} = {:.2} \
         times; shuffled: {J_LONGS_SHUFFLED} / {J_LONGS_SHUFFLED_COMPACT} = \
         {:.2}; shuffled / in order, compact: {:.0}",
        J_LONGS_IN_ORDER / J_LONGS_IN_ORDER_COMPACT,
        J_LONGS_SHUFFLED / J_LONGS_SHUFFLED_COMPACT,
        J_LONGS_SHUFFLED_COMPACT / J_LONGS_IN_ORDER_COMPACT
    );

    // §3.5 brisk's ticks, turned on their side
    let objects = 5;
    println!(
        "§3.5 naive heap objects: {objects} a tick × {} ticks = {}",
        group(TICKS as u64),
        group(objects * TICKS as u64)
    );
    let hot = 1 + 1 + 4 + 4;
    let cold = 4 + 8;
    println!(
        "§3.5 hot 1 + 1 + 4 + 4 = {hot}; cold 4 + 8 = {cold}; store {} a tick",
        hot + cold
    );
    println!(
        "§3.5 a pass over {} ticks: structs 24 × {} = {} bytes, hot {hot} × \
         {} = {} bytes; {:.1} times",
        group(TICKS as u64),
        group(TICKS as u64),
        group(24 * TICKS as u64),
        group(TICKS as u64),
        group(hot * TICKS as u64),
        24.0 / hot as f64
    );
    println!(
        "§3.5 naive / soa: {NAIVE_NS:.0} / {SOA_NS} = {:.1} times; \
         instructions {} − {} = {} fewer",
        NAIVE_NS / SOA_NS,
        group(NAIVE_INSTR as u64),
        group(SOA_INSTR as u64),
        group((NAIVE_INSTR - SOA_INSTR) as u64)
    );
    println!(
        "§3.5 aos / soa replay: {AOS_REPLAY_NS} / {SOA_REPLAY_NS_2} = {:.2}",
        AOS_REPLAY_NS / SOA_REPLAY_NS_2
    );
    println!(
        "§3.5 busy day: 64 × 1,048,576 = {} bytes; {} / 24 = {} ticks \
         (rounded down)",
        group(64 * 1_048_576),
        group(64 * 1_048_576),
        group(64 * 1_048_576 / 24)
    );
    println!(
        "§3.5 busy day: {} ticks × 24 = {} bytes; × {hot} = {}",
        group(BUSY_TICKS),
        group(BUSY_TICKS * 24),
        group(BUSY_TICKS * hot)
    );
    println!(
        "§3.5 {} / 1,048,576 = {:.0} MiB; {} / 1,048,576 = {:.0} MiB",
        group(BUSY_TICKS * 24),
        (BUSY_TICKS * 24) as f64 / MIB,
        group(BUSY_TICKS * hot),
        (BUSY_TICKS * hot) as f64 / MIB
    );
    println!(
        "§3.5 the pass: 24 / {PASS_AOS_NS} = {:.1} bytes a ns; {hot} / \
         {PASS_SOA_NS} = {:.1}; soa / aos = {PASS_SOA_NS} / {PASS_AOS_NS} \
         = {:.2}",
        24.0 / PASS_AOS_NS,
        hot as f64 / PASS_SOA_NS,
        PASS_SOA_NS / PASS_AOS_NS
    );
    println!(
        "§3.5 volume: {VOLUME_AOS_NS} / {VOLUME_SOA_NS} = {:.1} times; 24 / 4 \
         = 6; bytes a ns 24 / {VOLUME_AOS_NS} = {:.0}, 4 / {VOLUME_SOA_NS} = {:.0}",
        VOLUME_AOS_NS / VOLUME_SOA_NS,
        24.0 / VOLUME_AOS_NS,
        4.0 / VOLUME_SOA_NS
    );

    // §3.6 Tom's store in Java
    let text = DAY_BYTES / TICKS;
    let store = 1 + 1 + 4 + 4 + 4 + 8;
    let tick_fields = 4 + 8 + 1 + 1 + 4 + 4;
    let tick_obj = round_up(12 + tick_fields, 8);
    println!(
        "§3.6 the day as one String: {} / {} = {text:.1} bytes a tick",
        group(DAY_BYTES as u64),
        group(TICKS as u64)
    );
    println!(
        "§3.6 store: 1 + 1 + 4 + 4 + 4 + 8 = {store}; {text:.1} + {store} = {:.1}",
        text + store as f64
    );
    println!(
        "§3.6 Tick fields: seq 4 + tsNs 8 + sym 1 + side 1 + price 4 + qty 4 \
         = {tick_fields}"
    );
    println!(
        "§3.6 Tick: 12 + {tick_fields} = {}, rounded up to {tick_obj}; + 4 = \
         {}; {text:.1} + {} = {:.1}",
        12 + tick_fields,
        tick_obj + 4,
        tick_obj + 4,
        text + (tick_obj + 4) as f64
    );
    let naive_ea = J_NAIVE_BYTES_NOESCAPE - J_NAIVE_BYTES_CH01;
    let flat_ea = J_NAIVE_BYTES_NOESCAPE - J_NAIVE_BYTES;
    println!(
        "§3.6 escape analysis off: {} − {} = {naive_ea:.0} (NaiveReplay); \
         {} − {} = {flat_ea:.0} (FlatReplay); {naive_ea:.0} − {flat_ea:.0} \
         = {:.0} bytes a tick",
        group(J_NAIVE_BYTES_NOESCAPE as u64),
        group(J_NAIVE_BYTES_CH01 as u64),
        group(J_NAIVE_BYTES_NOESCAPE as u64),
        group(J_NAIVE_BYTES as u64),
        naive_ea - flat_ea
    );
    let naive_tick = 8 + 8 + 4 + 2 + 8 + 8;
    println!(
        "§3.6 naive Tick record: 12 + 8 + 8 + 4 + 2 + 8 + 8 = {}, rounded up \
         to {}",
        12 + naive_tick,
        round_up(12 + naive_tick, 8)
    );
    println!(
        "§3.6 allocation rate: {} bytes / {J_NAIVE_NS:.0} ns = {:.1} bytes a \
         ns = {:.1} GB a second",
        group(J_NAIVE_BYTES as u64),
        J_NAIVE_BYTES / J_NAIVE_NS,
        J_NAIVE_BYTES / J_NAIVE_NS
    );
    println!(
        "§3.6 naive / store: {J_NAIVE_NS:.0} / {J_STORE_NS} = {:.1}; naive / \
         Tick[]: {J_NAIVE_NS:.0} / {J_TICKS_NS} = {:.1}",
        J_NAIVE_NS / J_STORE_NS,
        J_NAIVE_NS / J_TICKS_NS
    );

    // §3.7 the running table: row 3 against this run's naive replays
    println!(
        "§3.7 × naive, row 3: Rust {NAIVE_NS:.0} / {SOA_NS} = {:.1}; Java \
         {J_NAIVE_NS:.0} / {J_STORE_NS} = {:.1}; against row 1: Rust \
         {ROW1_RUST:.0} / {SOA_NS} = {:.1}, Java {ROW1_JAVA:.0} / \
         {J_STORE_NS} = {:.1}",
        NAIVE_NS / SOA_NS,
        J_NAIVE_NS / J_STORE_NS,
        ROW1_RUST / SOA_NS,
        ROW1_JAVA / J_STORE_NS
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    println!(
        "G3.1 in order {:.1} times the flat sum; shuffled {:.0} times in order",
        BOXED_NS / FLAT_NS,
        SHUFFLED_NS / BOXED_NS
    );
    println!(
        "G3.2 long[] 8 bytes a price, Long[] 4 + {long} = {}: {:.1} times; \
         {} against {} bytes",
        4 + long,
        (4 + long) as f64 / 8.0,
        group(n * (4 + long)),
        group(n * 8)
    );
    println!(
        "G3.3 naive slowest ({NAIVE_NS:.0}); aos and soa within {:.0} %: \
         {AOS_REPLAY_NS} and {SOA_REPLAY_NS_2}",
        ((SOA_REPLAY_NS_2 / AOS_REPLAY_NS) - 1.0).abs() * 100.0
    );
    // Your turn
    let y1 = round_up(12 + 4 + 1, 8);
    let y1c = round_up(8 + 4 + 1, 8);
    println!(
        "3.Y1 int + byte: 12 + 4 + 1 = 17 → {y1}; compact 8 + 4 + 1 = 13 → \
         {y1c}; 1,000 with references: {} and {} bytes (+ the array's own header)",
        group(1000 * (y1 + 4)),
        group(1000 * (y1c + 4))
    );
    let (off, size) = c_layout(&[(8, 8), (4, 4), (1, 1)]);
    println!("3.Y2 price, qty, side: offsets {off:?}, {size} bytes");
    println!(
        "3.Y3 notional reads price and qty: 24 / (4 + 4) = {} times fewer \
         bytes; measured {NOTIONAL_AOS_NS} / {NOTIONAL_SOA_NS} = {:.1} times",
        24 / 8,
        NOTIONAL_AOS_NS / NOTIONAL_SOA_NS
    );
    // the quiz's by-hand questions
    let (_, q1) = c_layout(&[(1, 1), (8, 8), (4, 4)]);
    println!("ch03-1 {q1} bytes");
    println!("ch03-2 4 + {long} = {} bytes", 4 + long);
    println!(
        "ch03-5 Long {long_c}, a price 4 + {long_c} = {} bytes",
        4 + long_c
    );
    println!(
        "ch03-7 {hot} × {} = {} bytes",
        group(TICKS as u64),
        group(hot * TICKS as u64)
    );
    println!(
        "ch03-10 {} / {J_NAIVE_NS:.0} = {:.1} GB a second",
        group(J_NAIVE_BYTES as u64),
        J_NAIVE_BYTES / J_NAIVE_NS
    );
}
