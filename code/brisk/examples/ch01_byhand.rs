//! Chapter 1, every number the chapter works by hand, worked again by a
//! second calculator: the standard library only, never the brisk library,
//! so a bug in brisk cannot both make a number and confirm it.
//!
//!   cargo run -q --release --example ch01_byhand              (in code/)
//!   cargo run -q --release --example ch01_byhand -- --answers
//!
//! One line per step, in the order the chapter shows them, each labelled
//! with its section. A number that starts from a measurement is copied
//! here from the results file named beside it (an M4 Pro Mac; yours will
//! differ). The answers to Guess first, Your turn, the quiz's by-hand
//! questions and the Part I review print only with --answers.

// results/raw/ch01-gen.txt (fixed: the same on every machine)
const DAY_BYTES: f64 = 4_290_693.0;
const TICKS: f64 = 100_000.0;

// results/raw/ch01-replay-once.txt: three runs, each a new process
const ONCE_NS: [f64; 3] = [17_705_000.0, 17_286_000.0, 18_595_000.0];
const ONCE_PER_TICK: [f64; 3] = [177.0, 173.0, 186.0];
const ONCE_CYCLES: [f64; 3] = [76_070_483.0, 74_826_370.0, 80_997_137.0];
const ONCE_INSTR_PER_TICK: [f64; 3] = [4_309.0, 4_309.0, 4_309.0];

// results/raw/ch01-replay-background.txt
const BG_NS: f64 = 69_720_000.0;
const BG_PER_TICK: f64 = 697.0;
const BG_CYCLES: f64 = 118_434_409.0;
const BG_INSTR_PER_TICK: f64 = 4_360.0;
const BG_CYCLES_PER_TICK: f64 = 1_184.0;

// results/raw/ch01-meter.txt
const METER_ITER: f64 = 100_000_000.0;
const METER_NS: f64 = 177_562_000.0;
const METER_CYCLES: f64 = 800_302_568.0;

// results/raw/ch01-replay-bench.txt
const BENCH_RUNS: [f64; 7] = [178.0, 182.0, 179.0, 180.0, 176.0, 177.0, 177.0];
const BENCH_CYCLES: f64 = 722.0;
const BENCH_INSTR: f64 = 4_136.0;

// results/raw/ch01-deadloop.txt
const KEPT_INSTR: f64 = 5.0;
const KEPT_CYCLES: f64 = 1.32;
const N: u64 = 100_000_000;

// results/raw/ch01-java-deadloop.txt and ch01-java-deadloop-xint.txt
const JAVA_CALLS: u64 = 5 + 7;
const JAVA_SUM_JIT: f64 = 0.236;
const JAVA_SUM_XINT: f64 = 4.15;

// results/raw/ch01-java-replay.txt and ch01-java-replay-cold.txt
const JAVA_NS: f64 = 190.0;
const JAVA_RUNS: [f64; 7] = [203.0, 190.0, 188.0, 188.0, 202.0, 190.0, 191.0];
const JAVA_BYTES_PER_TICK: f64 = 1_081.0;
const JAVA_COLD_FIRST: f64 = 521.0;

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

/// A whole number with its thousands commas: 4136.0 -> "4,136".
fn g(x: f64) -> String {
    group(x.round() as u64)
}

fn sorted(v: &[f64]) -> Vec<f64> {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s
}

fn list(v: &[f64]) -> String {
    v.iter()
        .map(|x| format!("{x:.0}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");

    // §1.1 the day
    let per_line = DAY_BYTES / TICKS;
    println!(
        "§1.1 {} bytes / {} ticks = {per_line:.1} bytes a tick",
        group(DAY_BYTES as u64),
        group(TICKS as u64)
    );
    // VWAP: 200 shares at 100.0p and 100 shares at 101.0p
    let notional = 200.0 * 100.0 + 100.0 * 101.0;
    println!(
        "§1.1 VWAP: (200 × 100.0p + 100 × 101.0p) / (200 + 100) \
         = ({} + {}) / 300 = {} / 300 = {:.2}p",
        g(200.0 * 100.0),
        g(100.0 * 101.0),
        g(notional),
        notional / 300.0
    );
    let tenths = (200 * 1_000 + 100 * 1_010) / 300;
    println!("§1.1 in tenths: 100.0p = 1,000 tenths, 101.0p = 1,010 tenths");
    println!(
        "§1.1 in tenths of a penny: (200 × 1,000 + 100 × 1,010) / 300 \
         = 301,000 / 300 = {} (rounded down) = {}.{}p",
        g(tenths as f64),
        tenths / 10,
        tenths % 10
    );

    // §1.2 one run
    println!(
        "§1.2 run 1: {} ns / {} ticks = {:.1} ns a tick",
        group(ONCE_NS[0] as u64),
        group(TICKS as u64),
        ONCE_NS[0] / TICKS
    );
    let once = sorted(&ONCE_PER_TICK);
    let (lo, hi) = (once[0], once[2]);
    println!(
        "§1.2 three runs {}: {hi:.0} − {lo:.0} = {:.0} ns; {:.0} / {lo:.0} \
         = {:.3}; × 100 = {:.1} %, about {:.0} %",
        list(&ONCE_PER_TICK),
        hi - lo,
        hi - lo,
        (hi - lo) / lo,
        (hi - lo) / lo * 100.0,
        (hi - lo) / lo * 100.0
    );
    println!(
        "§1.2 background: {BG_PER_TICK:.0} / {:.0} = {:.1} times run 1",
        ONCE_PER_TICK[0],
        BG_PER_TICK / ONCE_PER_TICK[0]
    );

    // §1.3 the meter
    println!("§1.3 one cycle at 4.5 GHz = 1 / 4.5 = {:.3} ns", 1.0 / 4.5);
    println!("§1.3 IPC = 10 instructions / 8 cycles = {:.2}", 10.0 / 8.0);
    println!("§1.3 the buffer: 64 numbers × 8 bytes = {} bytes", 64 * 8);
    let meter_cycles = METER_ITER * 8.0;
    println!(
        "§1.3 {} iterations × 8 cycles = {} cycles; at 4.5 GHz \
         {} cycles / 4.5 cycles a ns = {} ns = {:.1} ms",
        group(METER_ITER as u64),
        group(meter_cycles as u64),
        group(meter_cycles as u64),
        g(meter_cycles / 4.5),
        meter_cycles / 4.5 / 1e6
    );
    println!(
        "§1.3 meter clock: {} cycles / {} ns = {:.2} GHz",
        group(METER_CYCLES as u64),
        group(METER_NS as u64),
        METER_CYCLES / METER_NS
    );
    for i in 0..3 {
        println!(
            "§1.3 run {}: {} cycles / {} ns = {:.2} GHz; \
             {} cycles / {} ticks = {:.0} cycles a tick; IPC {} / {:.0} = {:.2}",
            i + 1,
            group(ONCE_CYCLES[i] as u64),
            group(ONCE_NS[i] as u64),
            ONCE_CYCLES[i] / ONCE_NS[i],
            group(ONCE_CYCLES[i] as u64),
            group(TICKS as u64),
            ONCE_CYCLES[i] / TICKS,
            g(ONCE_INSTR_PER_TICK[i]),
            ONCE_CYCLES[i] / TICKS,
            ONCE_INSTR_PER_TICK[i] / (ONCE_CYCLES[i] / TICKS)
        );
    }
    println!(
        "§1.3 background: {} cycles / {} ns = {:.2} GHz; IPC {} / {} = {:.2}",
        group(BG_CYCLES as u64),
        group(BG_NS as u64),
        BG_CYCLES / BG_NS,
        g(BG_INSTR_PER_TICK),
        g(BG_CYCLES_PER_TICK),
        BG_INSTR_PER_TICK / BG_CYCLES_PER_TICK
    );

    // §1.4 the bench
    let s = sorted(&BENCH_RUNS);
    let median = s[3];
    println!(
        "§1.4 runs {} sorted: {}; the 4th of 7 is the median: {median:.0} ns",
        list(&BENCH_RUNS),
        list(&s)
    );
    let disturbed = [10.0, 10.0, 10.0, 55.0, 10.0, 10.0, 10.0];
    let total: f64 = disturbed.iter().sum();
    println!(
        "§1.4 six runs of 10 ms and one of 55 ms: average (6 × 10 + 55) / 7 \
         = {total:.0} / 7 = {:.1} ms; sorted {}, the 4th is {:.0} ms",
        total / 7.0,
        list(&sorted(&disturbed)),
        sorted(&disturbed)[3]
    );
    println!(
        "§1.4 spread: ({:.0} − {:.0}) / {median:.0} = {:.1} %",
        s[6],
        s[0],
        (s[6] - s[0]) / median * 100.0
    );
    println!(
        "§1.4 IPC = {} / {BENCH_CYCLES:.0} = {:.2}",
        g(BENCH_INSTR),
        BENCH_INSTR / BENCH_CYCLES
    );
    println!(
        "§1.4 {} instructions / {per_line:.1} bytes = {:.0} \
         instructions a byte of input",
        g(BENCH_INSTR),
        BENCH_INSTR / per_line
    );
    println!(
        "§1.4 1,000,000,000 ns / {median:.0} ns = {:.2} million ticks a second",
        1e9 / median / 1e6
    );
    println!(
        "§1.4 first run in a process: {} − {} = {:.0} more \
         instructions a tick",
        g(ONCE_INSTR_PER_TICK[0]),
        g(BENCH_INSTR),
        ONCE_INSTR_PER_TICK[0] - BENCH_INSTR
    );

    // §1.5 the trap, in Rust
    println!(
        "§1.5 {} iterations × {KEPT_INSTR:.0} instructions = {} instructions; \
         × {KEPT_CYCLES} cycles = {} cycles",
        group(N),
        group(N * KEPT_INSTR as u64),
        group((N as f64 * KEPT_CYCLES) as u64)
    );
    println!("§1.5 sum of 0..4 = 0 + 1 + 2 + 3 = 6 = 4 × 3 / 2");
    println!(
        "§1.5 sum of 0..{} = {} × {} / 2 = {}",
        group(N),
        group(N),
        group(N - 1),
        group(N * (N - 1) / 2)
    );

    // §1.6 the trap, in Java
    println!(
        "§1.6 counter: ({} calls) × {} = {}",
        JAVA_CALLS,
        group(N),
        group(JAVA_CALLS * N)
    );
    println!(
        "§1.6 interpreted / compiled sum: {JAVA_SUM_XINT} / {JAVA_SUM_JIT} = \
         {:.1} times",
        JAVA_SUM_XINT / JAVA_SUM_JIT
    );

    // §1.7 the replay, in Java
    println!(
        "§1.7 Java / Rust: {JAVA_NS:.0} / {median:.0} = {:.2}",
        JAVA_NS / median
    );
    println!(
        "§1.7 cold first run / warm median: {JAVA_COLD_FIRST:.0} / \
         {JAVA_NS:.0} = {:.1} times",
        JAVA_COLD_FIRST / JAVA_NS
    );
    let bytes = JAVA_BYTES_PER_TICK * TICKS;
    println!(
        "§1.7 {} bytes a tick × {} ticks = {} bytes; {} / 1,048,576 \
         = {:.0} MiB a replay",
        g(JAVA_BYTES_PER_TICK),
        group(TICKS as u64),
        group(bytes as u64),
        group(bytes as u64),
        bytes / 1_048_576.0
    );

    // §1.8 the running table: each column against its own naive row,
    // which for chapter 1 is this row
    let (rust_naive, java_naive) = (median, JAVA_NS);
    println!(
        "§1.8 × naive: Rust {rust_naive:.0} / {median:.0} = {:.1}; Java \
         {java_naive:.0} / {JAVA_NS:.0} = {:.1}",
        rust_naive / median,
        java_naive / JAVA_NS
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    // Guess first
    println!(
        "G1.1 about 4,000: {} instructions a tick in a single run, {} in \
         the bench",
        g(ONCE_INSTR_PER_TICK[0]),
        g(BENCH_INSTR)
    );
    println!(
        "G1.2 the three runs: {} ns a tick, {:.0} % apart",
        list(&ONCE_PER_TICK),
        (hi - lo) / lo * 100.0
    );
    println!(
        "G1.3 no time at all: 0.000 ns and 0.000 instructions an iteration"
    );
    println!(
        "G1.4 about the same: Java {JAVA_NS:.0}, Rust {median:.0} ns a tick, \
         {:.2} times",
        JAVA_NS / median
    );
    // Your turn
    let j = sorted(&JAVA_RUNS);
    println!(
        "1.Y1 {} sorted: {}; median {:.0}; spread ({:.0} − {:.0}) / {:.0} \
         = {:.0} %",
        list(&JAVA_RUNS),
        list(&j),
        j[3],
        j[6],
        j[0],
        j[3],
        (j[6] - j[0]) / j[3] * 100.0
    );
    let ghz = BENCH_CYCLES / median;
    println!(
        "1.Y2 {BENCH_CYCLES:.0} cycles / {median:.0} ns = {ghz:.2} GHz; \
         {BENCH_CYCLES:.0} cycles / {:.2} GHz = {:.0} ns; measured on the \
         E core: {BG_PER_TICK:.0} ns and {} cycles",
        BG_CYCLES / BG_NS,
        BENCH_CYCLES / (BG_CYCLES / BG_NS),
        g(BG_CYCLES_PER_TICK)
    );
    println!(
        "1.Y3 without black_box the sum is a formula again: 0.000 ns and \
         0.000 instructions an iteration"
    );
    // the quiz's by-hand questions
    let q1 = [752.0, 750.0, 751.0, 775.0, 750.0, 749.0, 751.0];
    println!(
        "ch01-1 {} sorted: {}; median {:.0} cycles",
        list(&q1),
        list(&sorted(&q1)),
        sorted(&q1)[3]
    );
    println!("ch01-2 IPC = 10 / 8 = {:.2}", 10.0 / 8.0);
    println!(
        "ch01-3 {BENCH_CYCLES:.0} cycles / {median:.0} ns = {:.2} GHz",
        BENCH_CYCLES / median
    );
    println!(
        "ch01-8 Java / Rust = {JAVA_NS:.0} / {median:.0} = {:.2}",
        JAVA_NS / median
    );
    // the Part I review
    println!("p1-1 4 KiB = 4 × 1,024 = {} bytes", g(4.0 * 1024.0));
    println!("p1-2 2 threads × 1,000 adds = {}", g(2.0 * 1000.0));
    println!(
        "p1-3 4 GHz = 4,000,000,000 ticks / 1,000,000,000 ns = {} ticks a ns",
        4_000_000_000u64 / 1_000_000_000
    );
    let (a, b, c) = (3, 5, 100);
    println!(
        "p1-4 average of {a}, {b}, {c} = {} / 3 = {} ms; the middle value \
         {b} ms",
        a + b + c,
        (a + b + c) / 3
    );
}
