//! Chapter 7's numbers, worked a second time: every sum the chapter does by
//! hand, in the order it does them, each line labelled with its section.
//! The standard library only, never the brisk library, so a mistake in
//! brisk cannot both make a number and confirm it. Running it is optional.
//!
//!   cargo run -q --release --example ch07_byhand               (in code/)
//!   cargo run -q --release --example ch07_byhand -- --answers  (and the
//!                     answers to Guess first, Your turn and the quiz)
//!
//! A line that starts from a measurement names its results file and copies
//! the number in below as a constant (an M4 Pro Mac; yours will differ).

// --- copied from the results files (an M4 Pro Mac; yours will differ) ---
// results/raw/ch07-litmus.txt, run 1: reads and reads out of order with
// Relaxed and Relaxed, and with Release and Acquire
const LITMUS_RELAXED: [u64; 2] = [30_382_360, 11_326_052];
const LITMUS_BOTH: [u64; 2] = [168_079_870, 0];
// results/raw/ch07-ring.txt: ns a message of naive, cached and batch 64
// (each 8 and 128 bytes apart), then std's sync_channel
const RING_NS: [f64; 7] = [57.6, 46.2, 2.21, 12.9, 0.898, 0.911, 4.58];
// the same file: the consumer's reads of the tail a message, naive 128
// apart, cached 8 and 128 apart
const LOOKS: [f64; 3] = [15.759, 0.007, 0.491];
// results/raw/ch07-ring-15.txt: the fastest and slowest of 15 runs, batch
// 64, 128 bytes apart
const RING_15: [f64; 2] = [0.872, 0.908];
// results/raw/ch07-ring-yourturn.txt: batch 8 and batch 512, 128 apart
#[allow(clippy::approx_constant)] // a time that happens to be 3.14 ns
const YOURTURN_NS: [f64; 2] = [3.14, 0.980];
// results/raw/ch07-replay.txt: ns a tick of the naive replay, chapter 6's
// split on 3 and 4 threads, two threads (batch 1, batch 64), and the rings
// with this thread's share 0, 1, 0.75, 0.6
const REPLAY_NS: [f64; 9] =
    [186.0, 18.6, 14.1, 51.8, 45.1, 15.7, 14.2, 12.5, 13.1];
// the same file: instructions a tick of the split on 4 and the rings, 0.75
const REPLAY_INS: [u64; 2] = [1217, 1168];
// results/raw/ch06-replay.txt: the scan replay on one thread
const SCAN_NS: f64 = 48.6;
// results/raw/ch04-sorted.txt: the pass with a select, the ticks as they came
const BOOK_NS: f64 = 1.40;
// results/raw/ch07-java-ring.txt: naive, cached, batch 64, batch 64
// volatile, ArrayBlockingQueue
const JAVA_RING: [f64; 5] = [26.2, 11.2, 0.929, 0.802, 55.0];
// results/raw/ch07-java-replay.txt: naive, split 3 and 4, rings 0 and 0.75
const JAVA_REPLAY: [f64; 5] = [220.0, 28.9, 22.8, 34.7, 26.7];
// --- end of the copied numbers ---

/// 89753 -> "89,753"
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

/// Millions of messages a second at `ns` nanoseconds a message: a second
/// is 1,000,000,000 ns.
fn millions(ns: f64) -> f64 {
    1_000_000_000.0 / ns / 1e6
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");

    // §7.1 the hand-off test
    let [reads, older] = LITMUS_RELAXED;
    println!(
        "§7.1 Relaxed: {} of {} reads out of order = {:.2} %",
        group(older),
        group(reads),
        100.0 * older as f64 / reads as f64
    );
    println!(
        "§7.1 Release and Acquire: {} of {} reads",
        LITMUS_BOTH[1],
        group(LITMUS_BOTH[0])
    );

    // §7.2 the padding in the disassembly
    println!(
        "§7.2 FLAG at #0x80 after DATA: 0x80 = 8 × 16 = {} bytes",
        0x80
    );

    // §7.3 a ring of slots
    let cap = 4u64;
    let holes: Vec<String> =
        (0..=5u64).map(|m| format!("{m} in {}", m % cap)).collect();
    println!(
        "§7.3 four holes, forms from 0: form {}",
        holes.join(", form ")
    );
    let slots: Vec<String> = (5..=8u64)
        .map(|m| format!("{m} in {}", m & (cap - 1)))
        .collect();
    println!(
        "§7.3 a ring of 4: message 5 in slot 5 & 3 = {}, {}, {}, {}",
        5 & (cap - 1),
        slots[1],
        slots[2],
        slots[3]
    );
    println!(
        "§7.3 5 in binary is {:03b}, 3 is {:03b}: 5 & 3 = {:03b} = {}",
        5,
        3,
        5 & 3,
        5 & 3
    );
    let (tail4, head4) = (9u64, 5u64);
    println!(
        "§7.3 a ring of 4, tail {tail4} (messages 0 to {}), head {head4} (messages 0 to {} read): {} waiting, {} to {} = 4 slots: full; next message 9 would go in slot {}, where 5 still is",
        tail4 - 1,
        head4 - 1,
        tail4 - head4,
        head4,
        tail4 - 1,
        9 & (cap - 1)
    );
    let seconds = u64::MAX / 1_000_000_000;
    let year = 365.25 * 86_400.0;
    println!(
        "§7.3 2^64 − 1 = {} ns; / 1,000,000,000 = {} s; / {} s a year = {:.0} years",
        group(u64::MAX),
        group(seconds),
        group(year as u64),
        seconds as f64 / year
    );

    // §7.4 to §7.6 the four steps
    let [_n8, n128, c8, c128, b8, b128, chan] = RING_NS;
    println!(
        "§7.4 naive, 128 apart: 1,000,000,000 / {n128} = {} million messages a second",
        group(millions(n128).round() as u64)
    );
    println!(
        "§7.4 naive (128 apart) / sync_channel: {n128} / {chan} = {:.0} times",
        n128 / chan
    );
    println!(
        "§7.4 naive, 128 apart: the consumer read the tail {} times a message",
        LOOKS[0]
    );
    println!(
        "§7.5 naive (128 apart) / cached (8 apart): {n128} / {c8} = {:.0} times",
        n128 / c8
    );
    println!(
        "§7.5 cached, 8 apart: 1,000,000,000 / {c8} = {} million messages a second",
        group(millions(c8).round() as u64)
    );
    println!(
        "§7.5 sync_channel / cached (8 apart): {chan} / {c8} = {:.1} times",
        chan / c8
    );
    println!(
        "§7.5 cached, the consumer's reads of the tail a message: 8 apart {}, 128 apart {}",
        LOOKS[1], LOOKS[2]
    );
    println!(
        "§7.6 batch 64: 10,000,000 / 64 = {} publishes a side, not 10,000,000",
        group(10_000_000 / 64)
    );
    println!(
        "§7.6 batch 64, 128 apart: 1,000,000,000 / {b128} = {} million messages a second",
        group(millions(b128).round() as u64)
    );
    println!(
        "§7.6 cached (8 apart) / batch 64 (128 apart): {c8} / {b128} = {:.1} times",
        c8 / b128
    );
    println!(
        "§7.6 sync_channel / batch 64 (128 apart): {chan} / {b128} = {:.1} times",
        chan / b128
    );
    println!(
        "§7.6 naive (128 apart) / batch 64 (128 apart): {n128} / {b128} = {:.0} times",
        n128 / b128
    );
    let [fast, slow] = RING_15;
    println!(
        "§7.6 15 runs: {fast} to {slow} ns, {:.0} % apart",
        100.0 * (slow / fast - 1.0)
    );
    println!(
        "§7.7 cached, 128 apart / 8 apart: {c128} / {c8} = {:.1} times slower",
        c128 / c8
    );
    println!(
        "§7.7 batch 64, 128 apart / 8 apart: {b128} / {b8} = {:.2}",
        b128 / b8
    );

    // §7.8 brisk
    let [
        naive,
        split3,
        split4,
        two1,
        two64,
        mine0,
        mine1,
        mine75,
        mine60,
    ] = REPLAY_NS;
    let book = BOOK_NS;
    println!(
        "§7.8 the book is {book} of the scan's {SCAN_NS} ns a tick: at best {SCAN_NS} / ({SCAN_NS} − {book}) = {:.2} times",
        SCAN_NS / (SCAN_NS - book)
    );
    println!(
        "§7.8 two threads: batch 1 {two1}, batch 64 {two64} ns a tick; the split on 4: {split4}"
    );
    println!(
        "§7.8 shares in one round of the deal: 1 + 1 + 1 + 0.75 = {}",
        1.0 + 1.0 + 1.0 + 0.75
    );
    for (share, name) in [(0.0, "0"), (1.0, "1"), (0.75, "0.75")] {
        let whole = 3.0 + share;
        println!(
            "§7.8 mine {name}: this thread parses {share} / {whole} = {:.1} % of the day, each helper 1 / {whole} = {:.1} %",
            100.0 * share / whole,
            100.0 / whole
        );
    }
    println!(
        "§7.8 rings, mine 0, against the split on 3: {split3} / {mine0} = {:.2} times",
        split3 / mine0
    );
    println!(
        "§7.8 rings, mine 0.75, against the split on 4: {split4} / {mine75} = {:.2} times",
        split4 / mine75
    );
    println!("§7.8 mine 1: {mine1}, mine 0.6: {mine60} ns a tick");
    let [split_ins, rings_ins] = REPLAY_INS;
    println!(
        "§7.8 instructions a tick, split on 4 against rings 0.75: {split_ins} − {rings_ins} = {}",
        split_ins - rings_ins
    );

    // §7.9 Java
    let [jn, jc, jb, jv, abq] = JAVA_RING;
    println!(
        "§7.9 Tom's ring: naive {jn}, cached {jc}, batch 64 {jb} (volatile {jv}); ArrayBlockingQueue {abq} = {:.0} times batch 64",
        abq / jb
    );
    let (lmax, abq_2011) = (25_998_336.0, 5_339_256.0);
    println!(
        "§7.9 the Disruptor paper (2011): {} / {} = {:.1} times the messages a second",
        group(lmax as u64),
        group(abq_2011 as u64),
        lmax / abq_2011
    );
    let [jnaive, js3, js4, jr0, jr75] = JAVA_REPLAY;
    println!(
        "§7.9 Tom's rings, mine 0, against his split on 3: {jr0} / {js3} = {:.2}",
        jr0 / js3
    );
    println!(
        "§7.9 Tom's rings, mine 0.75, against his split on 4: {jr75} / {js4} = {:.2}",
        jr75 / js4
    );
    println!("§7.10 × naive: {naive} / {mine75} = {:.1}", naive / mine75);
    println!(
        "§7.10 Java × naive: {jnaive} / {jr75} = {:.1}",
        jnaive / jr75
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    // Guess first, §7.1: out of order with Relaxed
    println!(
        "7.G1 Relaxed: {} of {} reads out of order in run 1, {:.0} %",
        group(older),
        group(reads),
        100.0 * older as f64 / reads as f64
    );
    println!(
        "7.G2 naive ring (128 apart) against sync_channel: {n128} / {chan} = {:.0} times slower",
        n128 / chan
    );
    println!(
        "7.G3 padding, cached: {c128} against {c8} ns, {:.1} times slower; batch 64: {b128} against {b8}",
        c128 / c8
    );
    println!(
        "7.G4 two threads (batch 64) against the split on 4: {two64} / {split4} = {:.1} times slower",
        two64 / split4
    );
    // Your turn 1: a ring of 8
    let cap = 8u64;
    println!(
        "7.Y1 a ring of 8: message 13 in slot 13 & 7 = {}; message 21 in slot {}",
        13 & (cap - 1),
        21 & (cap - 1)
    );
    let (tail, head) = (21u64, 13u64);
    println!(
        "7.Y1 tail {tail}, head {head}: {} waiting, full (tail − head = 8): the producer waits",
        tail - head
    );
    println!(
        "7.Y1 slots 0..8 of 12 bytes: {} bytes, {:.2} blocks of 128",
        8 * 12,
        8.0 * 12.0 / 128.0
    );
    // Your turn 2: batch 8 and 512
    let [y8, y512] = YOURTURN_NS;
    println!(
        "7.Y2 batch 8: {y8} ns, batch 512: {y512} ns; batch 64 {b128}, cached {c128} (128 apart)"
    );
    // the quiz
    println!(
        "7.Q ring of 1024: message 2050 in slot 2050 & 1023 = {}",
        2050 & 1023
    );
    println!(
        "7.Q 16 KiB slices, mine 0.75: this thread's slice {} bytes",
        (16.0 * 1024.0 * 0.75) as u64
    );
    println!(
        "7.Q the book's share of a one-thread tick: {BOOK_NS} / {SCAN_NS} = {:.1} %",
        100.0 * BOOK_NS / SCAN_NS
    );
}
