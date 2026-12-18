//! Chapter 6's numbers, worked a second time: every sum the chapter does by
//! hand, in the order it does them, each line labelled with its section.
//! The standard library only, never the brisk library, so a mistake in
//! brisk cannot both make a number and confirm it. Running it is optional.
//!
//!   cargo run -q --release --example ch06_byhand               (in code/)
//!   cargo run -q --release --example ch06_byhand -- --answers  (and the
//!                     answers to Guess first, Your turn and the Part III
//!                     review)
//!
//! A line that starts from a measurement names its results file and copies
//! the number in below as a constant (an M4 Pro Mac; yours will differ).

// --- copied from the results files (an M4 Pro Mac; yours will differ) ---
// results/raw/ch06-replay.txt: ns/op of the naive replay, the scan replay,
// and 4 threads with the counters side by side, padded, counted locally;
// cycles/op of the scan replay, side by side and padded; instructions/op
// of the scan replay and of 4 threads side by side
const REPLAY_NS: [f64; 5] = [182.0, 48.6, 40.7, 14.5, 14.5];
const REPLAY_CYC: [f64; 3] = [197.0, 515.0, 200.0];
const REPLAY_INS: [f64; 2] = [1186.0, 1217.0];
// results/raw/ch06-replay-more.txt, the two of three runs with no flag
// (runs 2 and 4): ns/op of the scan replay, then of 4 threads with the
// counters side by side
const MORE_NS: [[f64; 2]; 2] = [[50.3, 67.6], [51.7, 70.3]];
// results/raw/ch06-share.txt: ns/op, cycles/op and instructions/op of 1
// thread alone; ns/op of 2 threads 8 and 128 bytes apart, cycles/op and
// instructions/op of 2 threads 8 bytes apart; ns/op of 4 threads 8 and 128
// bytes apart, cycles/op of 4 threads 8 bytes apart
const ALONE: [f64; 3] = [1.75, 7.03, 3.03];
const TWO_NS: [f64; 2] = [7.23, 1.75];
const TWO_8: [f64; 2] = [53.5, 6.06];
const FOUR_NS: [f64; 2] = [24.5, 1.79];
const FOUR_8_CYC: f64 = 369.0;
// results/raw/ch06-share-yourturn.txt: 2 threads 32 and 96 bytes apart
const YOURTURN_NS: [f64; 2] = [6.82, 1.70];
// results/raw/ch06-java-share.txt (no -XX:-RestrictContended): ns/op of the
// array slots 8 and 128 bytes apart, padded by hand, @Contended
const JAVA_SHARE: [f64; 4] = [6.33, 1.79, 1.60, 6.49];
// results/raw/ch06-java-contended.txt (with it): padded by hand, @Contended
const JAVA_CONTENDED: [f64; 2] = [1.82, 1.79];
// results/raw/ch06-java-replay.txt: ns/op of the naive replay, 1 thread,
// and 4 threads side by side, padded, counted locally
const JAVA_REPLAY: [f64; 5] = [190.0, 80.3, 47.3, 21.9, 21.6];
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

/// The 128-byte blocks that bytes [start, start + len) touch.
fn blocks(start: u64, len: u64) -> (u64, u64) {
    (start / 128, (start + len - 1) / 128)
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");
    let [naive, scan, side, padded, local] = REPLAY_NS;
    let [scan_cyc, side_cyc, padded_cyc] = REPLAY_CYC;

    // §6.1 four workers, one day
    let day = 4_290_693u64;
    println!(
        "§6.1 {} bytes / 4 = {} bytes a piece, about {:.2} MiB",
        group(day),
        group(day / 4),
        day as f64 / 4.0 / 1_048_576.0
    );
    let ticks = [25_219u64, 24_929, 24_930, 24_922];
    let quotes = [20_255u64, 19_953, 19_986, 19_992];
    let trades = [4_964u64, 4_976, 4_944, 4_930];
    println!(
        "§6.1 the workers' ticks: {} + {} + {} + {} = {}",
        group(ticks[0]),
        group(ticks[1]),
        group(ticks[2]),
        group(ticks[3]),
        group(ticks.iter().sum())
    );
    println!(
        "§6.1 quotes {} and trades {}; each worker's quotes + trades = its ticks: {}",
        group(quotes.iter().sum()),
        group(trades.iter().sum()),
        (0..4).all(|k| quotes[k] + trades[k] == ticks[k])
    );
    // two threads add 1 to a plain counter at 5: each reads, adds, writes
    let (read_a, read_b) = (5u64, 5u64);
    println!(
        "§6.1 two adds without an atomic: both read 5, both write {} and {}: one add lost (7 wanted)",
        read_a + 1,
        read_b + 1
    );
    println!(
        "§6.1 4 threads, counters side by side: {scan} / {side} = {:.2} times the one-thread scan replay",
        scan / side
    );
    for [m_scan, m_side] in MORE_NS {
        println!(
            "§6.1 a later run with no flag: side by side {m_side} / scan {m_scan} = {:.2} times slower than one thread",
            m_side / m_scan
        );
    }
    println!(
        "§6.1 cycles a tick, every thread together: {side_cyc} against {scan_cyc}: {:.1} times; {} more",
        side_cyc / scan_cyc,
        side_cyc - scan_cyc
    );
    println!(
        "§6.1 instructions a tick: {} against {}: {} more",
        REPLAY_INS[1],
        REPLAY_INS[0],
        REPLAY_INS[1] - REPLAY_INS[0]
    );

    // §6.2 two counters, nothing shared
    let [a_ns, a_cyc, a_ins] = ALONE;
    println!(
        "§6.2 one thread alone: {a_ns} ns, {a_cyc} cycles and {a_ins} instructions an add"
    );
    println!(
        "§6.2 2 threads 8 bytes apart: {} / {a_ns} = {:.1} times one thread alone",
        TWO_NS[0],
        TWO_NS[0] / a_ns
    );
    println!(
        "§6.2 instructions a round: {} = 2 × {a_ins} = {:.2}",
        TWO_8[1],
        2.0 * a_ins
    );
    println!(
        "§6.2 cycles: {} a round / 2 threads = {:.1} cycles an add each, {:.1} times {a_cyc}",
        TWO_8[0],
        TWO_8[0] / 2.0,
        TWO_8[0] / 2.0 / a_cyc
    );

    // §6.3 the line moves
    println!(
        "§6.3 4 threads 8 bytes apart: {} / {a_ns} = {:.1} times one thread alone (by time)",
        FOUR_NS[0],
        FOUR_NS[0] / a_ns
    );
    println!(
        "§6.3 cycles: {FOUR_8_CYC} a round / 4 threads = {:.0} cycles an add each; / {a_cyc} = {:.0} times one thread alone (by cycles)",
        FOUR_8_CYC / 4.0,
        FOUR_8_CYC / 4.0 / a_cyc
    );
    println!(
        "§6.3 4 threads 8 bytes apart: {} / {} = {:.1} times 128 bytes apart",
        FOUR_NS[0],
        FOUR_NS[1],
        FOUR_NS[0] / FOUR_NS[1]
    );
    println!(
        "§6.3 2 threads 8 bytes apart against 128: {} / {} = {:.1} times",
        TWO_NS[0],
        TWO_NS[1],
        TWO_NS[0] / TWO_NS[1]
    );
    println!(
        "§6.3 IPC 0.03: 1 / 0.03 = {:.0} cycles an instruction",
        1.0 / 0.03
    );

    // §6.4 how far apart is far enough
    println!(
        "§6.4 a 128-byte block holds 128 / 8 = {} counters of 8 bytes; a 64-byte L1 line {}",
        128 / 8,
        64 / 8
    );
    for gap in [8u64, 64, 128, 256] {
        let (b0, _) = blocks(0, 8);
        let (b1, _) = blocks(gap, 8);
        let (l0, l1) = (0, gap / 64);
        println!(
            "§6.4 counters at bytes 0 and {gap}: 128-byte blocks {b0} and {b1}{}; 64-byte lines {l0} and {l1}{}",
            if b0 == b1 { " (the same)" } else { "" },
            if l0 == l1 { " (the same)" } else { "" }
        );
    }
    println!(
        "§6.4 64 bytes and beyond: 14.0 cycles / 2 threads = {:.1}; 28.1 / 4 = {:.1} cycles an add each",
        14.0 / 2.0,
        28.1 / 4.0
    );
    println!(
        "§6.4 Padded<AtomicU64>: 128 bytes, 8 of them the counter, {} unused",
        128 - 8
    );

    // §6.5 brisk: counters on blocks of their own
    println!(
        "§6.5 3 counters × 8 bytes = {} bytes a worker; 4 workers × {} = {} bytes, inside one 128-byte block",
        3 * 8,
        24,
        4 * 24
    );
    println!(
        "§6.5 padded: 4 workers × 128 = {} bytes, {} more than side by side",
        4 * 128,
        4 * 128 - 4 * 24
    );
    println!(
        "§6.5 2 adds a tick × {} ticks = {} adds to the counters in one replay",
        group(100_000),
        group(200_000)
    );
    println!(
        "§6.5 padded: {scan} / {padded} = {:.2} times the scan replay; side by side / padded = {side} / {padded} = {:.1}",
        scan / padded,
        side / padded
    );
    println!(
        "§6.5 cycles a tick: padded {padded_cyc}, scan {scan_cyc}; locally {local} ns against padded {padded}"
    );
    println!("§6.5 × naive: {naive} / {padded} = {:.1}", naive / padded);

    // §6.6 the same counters in Java
    println!(
        "§6.6 an AtomicLong: 12 bytes of header + 8 = 20, rounded up to a multiple of 8: {}",
        20u64.div_ceil(8) * 8
    );
    println!(
        "§6.6 padded by hand: 24 + 15 longs × 8 = {} bytes; @Contended: 24 + 128 + 128 = {}",
        24 + 15 * 8,
        24 + 128 + 128
    );
    let [j8, j128, jhand, jcont] = JAVA_SHARE;
    println!(
        "§6.6 array slots 8 against 128 bytes apart: {j8} / {j128} = {:.1} times",
        j8 / j128
    );
    println!(
        "§6.6 slot 16 starts 16 + 16 × 8 = {} bytes into the array; slot 0 at 16, the length at 12",
        16 + 16 * 8
    );
    let [jnaive, jone, jside, jpad, jlocal] = JAVA_REPLAY;
    println!(
        "§6.6 split replay: 1 thread {jone} / 4 threads padded {jpad} = {:.1} times; side by side / padded = {:.1}",
        jone / jpad,
        jside / jpad
    );
    println!(
        "§6.6 counted locally {jlocal} against padded {jpad}; × naive: {jnaive} / {jpad} = {:.1}",
        jnaive / jpad
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    println!(
        "G6.1 4 threads, counters side by side: {scan} / {side} = {:.2} times faster than one thread in one run; {} / {} = {:.2} and {} / {} = {:.2} times slower in two others",
        scan / side,
        MORE_NS[0][1],
        MORE_NS[0][0],
        MORE_NS[0][1] / MORE_NS[0][0],
        MORE_NS[1][1],
        MORE_NS[1][0],
        MORE_NS[1][1] / MORE_NS[1][0]
    );
    println!(
        "G6.2 2 threads 8 bytes apart: {} / {a_ns} = {:.1} times one thread alone",
        TWO_NS[0],
        TWO_NS[0] / a_ns
    );
    println!(
        "G6.3 @Contended without the flag: {jcont} / padded by hand {jhand:.2} = {:.1} times; with it {} against {}",
        jcont / jhand,
        JAVA_CONTENDED[1],
        JAVA_CONTENDED[0]
    );
    // Your turn 1: five counters of 8 bytes a worker, side by side
    for w in 0..4u64 {
        let (first, last) = blocks(w * 40, 40);
        println!(
            "6.Y1 worker {}: bytes {} to {}, blocks {first} to {last}",
            w + 1,
            w * 40,
            w * 40 + 39
        );
    }
    println!(
        "6.Y1 padding to a block of its own: 128 − 40 = {} bytes a worker",
        128 - 40
    );
    // Your turn 2: 32 and 96 bytes apart
    for (gap, ns) in [(32u64, YOURTURN_NS[0]), (96, YOURTURN_NS[1])] {
        println!(
            "6.Y2 {gap} bytes apart: 128-byte block {} and {}, 64-byte line {} and {}: {ns:.2} ns an add",
            0,
            gap / 128,
            0,
            gap / 64
        );
    }
    println!(
        "6.Y2 32 against 96: {:.2} / {:.2} = {:.1} times",
        YOURTURN_NS[0],
        YOURTURN_NS[1],
        YOURTURN_NS[0] / YOURTURN_NS[1]
    );
    // the quiz's by-hand questions
    println!("ch06-2 128 bytes / 8 bytes = {} counters", 128 / 8);
    println!(
        "ch06-4 3 × 8 = {} bytes a worker; 4 × 24 = {} bytes",
        3 * 8,
        4 * 24
    );
    println!("ch06-7 24 + 128 + 128 = {} bytes", 24 + 128 + 128);
    // the Part III review (ch05-chains.txt, ch04-branch.txt)
    println!(
        "P3.R1 one running total 2.42 cycles a number, four 0.647: {:.1} times",
        2.42 / 0.647
    );
    println!(
        "P3.R2 a 128-byte line of 8-byte numbers: 128 / 8 = {}",
        128 / 8
    );
    println!(
        "P3.R3 shuffled against sorted: 10.7 / 1.02 = {:.1} times the cycles",
        10.7 / 1.02
    );
    println!(
        "P3.R4 a Long: 12 + 8 = 20 bytes, rounded up to a multiple of 8: {}",
        20u64.div_ceil(8) * 8
    );
}
