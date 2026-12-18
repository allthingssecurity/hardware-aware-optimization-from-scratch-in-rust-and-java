//! Chapter 4's numbers, worked a second time: every sum the chapter does by
//! hand, in the order it does them, each line labelled with its section.
//! The standard library only, never the brisk library, so a mistake in
//! brisk cannot both make a number and confirm it. Running it is optional.
//!
//!   cargo run -q --release --example ch04_byhand               (in code/)
//!   cargo run -q --release --example ch04_byhand -- --answers  (and the
//!                                     answers to Guess first and Your turn)
//!
//! A line that starts from a measurement names its results file and copies
//! the number in below as a constant (an M4 Pro Mac; yours will differ).
//! The answers to Guess first, Your turn, the Part II review and the quiz's
//! by-hand questions print only with --answers.

// --- copied from the results files (an M4 Pro Mac; yours will differ) ---
// results/raw/ch04-sorted.txt: cycles/op of the pass and of chapter 3's
// replay, the day as it came and sorted; instructions/op of the replay
const PASS_CYC: [f64; 2] = [11.1, 4.28];
const SOA_CYC: [f64; 2] = [310.0, 262.0];
const SOA_INS: [f64; 2] = [1534.0, 1535.0];
// results/raw/ch04-sorted.txt: the pass with a select, as it came and
// sorted; the lookup replay as it came, sorted and padded (cycles/op);
// the lookup replay's instructions/op as it came and padded
const SELECT_PASS_CYC: [f64; 2] = [5.53, 4.21];
const LOOKUP_CYC: [f64; 3] = [269.0, 260.0, 238.0];
const LOOKUP_INS: [f64; 2] = [1546.0, 1565.0];
// results/raw/ch04-branch.txt: cycles/op of the branch, sorted and
// shuffled; patterns of 16, 256, 4096 and 65536; the select, shuffled
const SORTED_CYC: f64 = 1.02;
const SHUFFLED_CYC: f64 = 10.7;
const PATTERN_CYC: [(u32, f64); 4] =
    [(16, 1.19), (256, 1.65), (4096, 2.62), (65536, 9.76)];
const SELECT_CYC: f64 = 1.02;
// results/raw/ch04-branch-192.txt: the branch, shuffled, limit 192
const LIMIT192_CYC: f64 = 6.50;
// results/raw/ch04-meter.txt (clock: ... GHz)
const GHZ: f64 = 4.49;
// results/raw/ch04-replay.txt: ns/op of the naive, soa and lookup replays
const REPLAY_NS: [f64; 3] = [185.0, 74.6, 65.7];
// results/raw/ch04-java-branch.txt: if sorted, shuffled; ? : sorted,
// shuffled (ns/op); ch04-java-branch-nosel.txt: ? : sorted, shuffled
const JAVA_IF_NS: [f64; 2] = [0.258, 2.22];
const JAVA_SEL_NS: [f64; 2] = [0.254, 0.252];
const JAVA_NOSEL_NS: [f64; 2] = [0.246, 1.99];
// results/raw/ch04-java-replay.txt: naive, store and lookup (ns/op);
// ch04-java-sorted.txt: store and lookup, the sorted day
const JAVA_REPLAY_NS: [f64; 3] = [195.0, 83.1, 79.3];
const JAVA_SORTED_NS: [f64; 2] = [73.9, 72.6];
// --- end of the copied numbers ---

/// The guesser of section 4.2: guess that the branch goes the way it went
/// last time (the first guess: not taken). Returns the wrong guesses.
fn same_as_last(taken: &[bool]) -> usize {
    let mut last = false;
    let mut wrong = 0;
    for &t in taken {
        if t != last {
            wrong += 1;
        }
        last = t;
    }
    wrong
}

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

fn line(v: &[u32]) -> String {
    let s: Vec<String> = v.iter().map(|x| x.to_string()).collect();
    s.join(", ")
}

fn yn(v: &[u32], limit: u32) -> String {
    let s: Vec<&str> = v
        .iter()
        .map(|&x| if x >= limit { "Y" } else { "N" })
        .collect();
    s.join(" ")
}

fn guesses(label: &str, v: &[u32], limit: u32) -> usize {
    let taken: Vec<bool> = v.iter().map(|&x| x >= limit).collect();
    let wrong = same_as_last(&taken);
    println!(
        "§4.2 8 numbers, {label}: {}; at least {limit}? {}",
        line(v),
        yn(v, limit)
    );
    let plural = if wrong == 1 { "guess" } else { "guesses" };
    println!("§4.2 8 numbers, {label}: {wrong} wrong {plural} of 8");
    wrong
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");

    // §4.1 the pass and the replay, the day as it came and sorted
    println!(
        "§4.1 the pass: {} / {} = {:.1} times the cycles as it came",
        PASS_CYC[0],
        PASS_CYC[1],
        PASS_CYC[0] / PASS_CYC[1]
    );
    println!(
        "§4.1 the replay: {} − {} = {} cycles a tick saved, instructions {} and {}",
        SOA_CYC[0],
        SOA_CYC[1],
        SOA_CYC[0] - SOA_CYC[1],
        SOA_INS[0],
        SOA_INS[1]
    );

    // §4.2 eight numbers by hand
    let v = [3u32, 200, 127, 130, 0, 255, 64, 100];
    let sum: u32 = v.iter().filter(|&&x| x >= 128).sum();
    println!("§4.2 at least 128: 200 + 130 + 255 = {sum}");
    guesses("as they came", &v, 128);
    let mut s = v;
    s.sort();
    guesses("sorted", &s, 128);
    println!(
        "§4.2 shuffled / sorted: {SHUFFLED_CYC} / {SORTED_CYC} = {:.1} times the cycles",
        SHUFFLED_CYC / SORTED_CYC
    );

    // §4.3 the cost of one wrong guess
    let big = 524_456.0;
    let n = 1_048_576.0;
    println!("§4.3 at least 128: 524,456 / 1,048,576 = {:.3}", big / n);
    let cost = (SHUFFLED_CYC - SORTED_CYC) / 0.5;
    println!(
        "§4.3 cost of a wrong guess: ({SHUFFLED_CYC} − {SORTED_CYC}) / 0.5 = {cost:.1} cycles"
    );
    println!(
        "§4.3 in plain words: {SHUFFLED_CYC} − {SORTED_CYC} = {:.2} cycles more a number, twice that a wrong guess",
        SHUFFLED_CYC - SORTED_CYC
    );
    println!(
        "§4.3 at {GHZ} GHz: {cost:.1} / {GHZ} = {:.1} ns",
        cost / GHZ
    );

    // §4.4 patterns
    println!(
        "§4.4 a yes runs 7 instructions, a no 5: 6.38 a number is {:.0} % yeses, 5.90 is {:.0} %",
        (6.38 - 5.0) / 2.0 * 100.0,
        (5.90 - 5.0) / 2.0 * 100.0
    );
    for (p, c) in PATTERN_CYC {
        let w = (c - SORTED_CYC) / cost;
        println!(
            "§4.4 a pattern of {p}: ({c} − {SORTED_CYC}) / {cost:.1} = {w:.2} wrong guesses a number, 1 in {:.0}",
            1.0 / w
        );
    }

    // §4.5 the select
    println!(
        "§4.5 shuffled, branch / select: {SHUFFLED_CYC} / {SELECT_CYC} = {:.1} times",
        SHUFFLED_CYC / SELECT_CYC
    );

    // §4.6 brisk's wrong guesses
    let saved = SOA_CYC[0] - SOA_CYC[1];
    println!(
        "§4.6 the replay: {saved} / {cost:.1} = {:.1} wrong guesses a tick",
        saved / cost
    );
    println!(
        "§4.6 the pass: ({} − {}) / {cost:.1} = {:.2} wrong guesses a tick",
        PASS_CYC[0],
        PASS_CYC[1],
        (PASS_CYC[0] - PASS_CYC[1]) / cost
    );
    println!(
        "§4.6 a quote is a bid or an ask, 80,186 quotes in 100,000 ticks: 0.80 × 0.5 = 0.40 wrong guesses a tick, close to the {:.2} measured",
        (PASS_CYC[0] - PASS_CYC[1]) / cost
    );
    println!(
        "§4.6 the search stops at the first name on 15 ticks in 64 ({:.0} %), at the last on 1 in 64",
        15.0 / 64.0 * 100.0
    );
    let c = b'C';
    println!(
        "§4.6 CAVN: 'C' − 'A' = {c} − {} = {}, the third name",
        b'A',
        c - b'A'
    );
    println!(
        "§4.6 the pass with a select: {} − {} = {:.2} cycles as it came against sorted",
        SELECT_PASS_CYC[0],
        SELECT_PASS_CYC[1],
        SELECT_PASS_CYC[0] - SELECT_PASS_CYC[1]
    );
    println!(
        "§4.6 the lookup replay: {} cycles as it came, {} sorted; chapter 3's sorted: {}",
        LOOKUP_CYC[0], LOOKUP_CYC[1], SOA_CYC[1]
    );
    println!(
        "§4.6 chapter 3's replay against the lookup replay, as it came: {} − {} = {} cycles a tick; {} / {cost:.1} = {:.1} wrong guesses a tick",
        SOA_CYC[0],
        LOOKUP_CYC[0],
        SOA_CYC[0] - LOOKUP_CYC[0],
        SOA_CYC[0] - LOOKUP_CYC[0],
        (SOA_CYC[0] - LOOKUP_CYC[0]) / cost
    );
    println!(
        "§4.6 padded: {} − {} = {} cycles fewer, {} − {} = {} instructions more; {} / {cost:.1} = {:.1} wrong guesses a tick",
        LOOKUP_CYC[0],
        LOOKUP_CYC[2],
        LOOKUP_CYC[0] - LOOKUP_CYC[2],
        LOOKUP_INS[1],
        LOOKUP_INS[0],
        LOOKUP_INS[1] - LOOKUP_INS[0],
        LOOKUP_CYC[0] - LOOKUP_CYC[2],
        (LOOKUP_CYC[0] - LOOKUP_CYC[2]) / cost
    );

    println!(
        "§4.6 the pass sorted, as a table row: {} − {} = {:.2} cycles, {:.2} / {cost:.1} = {:.2} wrong guesses a tick",
        PASS_CYC[0],
        PASS_CYC[1],
        PASS_CYC[0] - PASS_CYC[1],
        PASS_CYC[0] - PASS_CYC[1],
        (PASS_CYC[0] - PASS_CYC[1]) / cost
    );

    // §4.7 the row
    let [naive, soa, lookup] = REPLAY_NS;
    println!(
        "§4.7 × naive: {naive} / {lookup} = {:.1}; over chapter 3's: {soa} / {lookup} = {:.2}",
        naive / lookup,
        soa / lookup
    );

    // §4.8 Java
    println!(
        "§4.8 Java if: {} / {} = {:.1} times; ? : {} / {} = {:.1}; ? : with no selects {} / {} = {:.1}",
        JAVA_IF_NS[1],
        JAVA_IF_NS[0],
        JAVA_IF_NS[1] / JAVA_IF_NS[0],
        JAVA_SEL_NS[1],
        JAVA_SEL_NS[0],
        JAVA_SEL_NS[1] / JAVA_SEL_NS[0],
        JAVA_NOSEL_NS[1],
        JAVA_NOSEL_NS[0],
        JAVA_NOSEL_NS[1] / JAVA_NOSEL_NS[0]
    );
    let [jn, js, jl] = JAVA_REPLAY_NS;
    println!(
        "§4.8 Java sorted day: store {js} − {} = {:.1} ns a tick; lookup {jl} − {} = {:.1} ns; Rust's store: ({} − {}) / {GHZ} = {:.1} ns",
        JAVA_SORTED_NS[0],
        js - JAVA_SORTED_NS[0],
        JAVA_SORTED_NS[1],
        jl - JAVA_SORTED_NS[1],
        SOA_CYC[0],
        SOA_CYC[1],
        (SOA_CYC[0] - SOA_CYC[1]) / GHZ
    );
    println!(
        "§4.8 Java × naive: {jn} / {jl} = {:.1}; over the store: {js} / {jl} = {:.2}",
        jn / jl,
        js / jl
    );
    println!(
        "§4.9 row 1's 178 / {lookup} = {:.1}, not the table's {:.1}: × naive uses this run's naive {naive}",
        178.0 / lookup,
        naive / lookup
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    println!(
        "G4.1 the pass sorted: {} / {} = {:.1} times faster in cycles",
        PASS_CYC[0],
        PASS_CYC[1],
        PASS_CYC[0] / PASS_CYC[1]
    );
    println!(
        "G4.2 shuffled / sorted: {:.0} times",
        SHUFFLED_CYC / SORTED_CYC
    );
    println!(
        "G4.3 a pattern of 4096: {} cycles, sorted {SORTED_CYC}, shuffled {SHUFFLED_CYC}",
        PATTERN_CYC[2].1
    );
    println!(
        "G4.4 Java ? : shuffled / sorted: {:.1}",
        JAVA_SEL_NS[1] / JAVA_SEL_NS[0]
    );
    // Your turn 1: the guesser on 8 numbers that alternate in pairs
    let y1 = [0u32, 1, 200, 201, 2, 3, 202, 203];
    let taken: Vec<bool> = y1.iter().map(|&x| x >= 128).collect();
    println!(
        "4.Y1 {}: {}; same as last time: {} wrong of 8",
        line(&y1),
        yn(&y1, 128),
        same_as_last(&taken)
    );
    // Your turn 2: limit 192, a quarter of the numbers at least the limit
    let p = 64.0 / 256.0;
    println!(
        "4.Y2 limit 192: 64 / 256 = {p} at least 192; the best guess (no, every time) is wrong {p} of the time; {SORTED_CYC} + {p} × {cost:.1} = {:.1} cycles a number; measured {LIMIT192_CYC}",
        SORTED_CYC + p * cost
    );
    // Your turn 3: from cycles to wrong guesses
    let p4096 = PATTERN_CYC[2].1;
    let w = (p4096 - SORTED_CYC) / cost;
    println!(
        "4.Y3 a pattern of 4096: ({p4096} − {SORTED_CYC}) / {cost:.1} = {w:.3}, about 1 in {:.0}; of 1,048,576 numbers about {}",
        1.0 / w,
        group((w * n).round() as u64)
    );
    // the quiz's by-hand questions
    let q3 = [200u32, 201, 3, 4, 5, 202, 6, 203];
    let taken: Vec<bool> = q3.iter().map(|&x| x >= 128).collect();
    println!(
        "ch04-3 {}: {}; same as last time: {} wrong of 8",
        line(&q3),
        yn(&q3, 128),
        same_as_last(&taken)
    );
    println!("ch04-2 ({SHUFFLED_CYC} − {SORTED_CYC}) / 0.5 = {cost:.1} cycles");
    println!(
        "ch04-8 ({} − {}) / {cost:.1} = {:.1} wrong guesses a tick",
        SOA_CYC[0],
        SOA_CYC[1],
        (SOA_CYC[0] - SOA_CYC[1]) / cost
    );
    // Part II review
    println!(
        "P2.R1 a 128-byte line of u32 prices: 128 / 4 = {} ticks' prices",
        128 / 4
    );
    println!(
        "P2.R2 the count as written: 0.000 instructions an add, with black_box 5.00: the loop was removed"
    );
    println!(
        "P2.R3 a chase step at 160 KiB against 64 KiB: 21.2 / 4.00 = {:.1} times the cycles",
        21.2 / 4.0
    );
}
