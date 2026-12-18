//! Chapter 10's numbers, worked a second time: every sum the chapter does
//! by hand, in the order it does them, each line labelled with its section.
//! The standard library only, never the brisk library, so a mistake in
//! brisk cannot both make a number and confirm it. Running it is optional.
//!
//!   cargo run -q --release --example ch10_byhand               (in code/)
//!   cargo run -q --release --example ch10_byhand -- --answers  (and the
//!                     answers to Guess first, Your turn and the quiz)
//!
//! A line that starts from a measurement names its results file and copies
//! the number in below as a constant (an M4 Pro Mac, or the book's x86
//! Linux server; yours will differ).

// --- copied from the results files (yours will differ) ---
// results/raw/ch10-replay.txt (the Mac): ns a tick and cycles a tick of
// row 1, and ns a tick of row 8
const MAC_NAIVE: [f64; 2] = [185.0, 775.0];
const MAC_ROW8: f64 = 13.3;
// the same file: ns a tick of rows 2, 3 and 4; instructions a tick of
// rows 1 and 2
const MAC_ROWS: [f64; 3] = [161.0, 72.3, 61.4];
const MAC_INSTR: [f64; 2] = [4140.0, 3761.0];
// results/raw/ch02-replay-big.txt: the naive and in-place replays of the
// larger day, ns a tick
const CH02_BIG: [f64; 2] = [185.0, 166.0];
// results/raw/ch10-java-replay-wide.txt: Java's naive replay and row 10
// in the --wide run, ns a tick; ch10-java-replay.txt: its naive replay
const JAVA_WIDE: [f64; 2] = [198.0, 24.8];
const JAVA_NAIVE: f64 = 191.0;
// results/raw/ch10-x86-replay.txt: ns a tick and cycles a tick of row 1;
// ns a tick of rows 3, 4 and 8; instructions a tick of rows 8 and 10; ns
// a tick of row 10; cores busy of row 8
const X86_NAIVE: [f64; 2] = [296.0, 956.0];
const X86_ROWS: [f64; 3] = [147.0, 113.0, 44.3];
const X86_INSTR: [f64; 2] = [1422.0, 1315.0];
const X86_ROW10: f64 = 41.5;
// the same file: IPC of row 1 and of row 8, and the CPUs row 8 kept busy
const X86_IPC: [f64; 2] = [3.84, 2.57];
const X86_BUSY: f64 = 3.95;
// results/raw/ch10-x86-share.txt: one thread alone; two cores 8 and 64
// bytes apart; one core's two threads 8 and 64 bytes apart (ns a round)
const SHARE: [f64; 5] = [5.58, 33.1, 5.66, 14.9, 15.5];
// results/raw/ch10-x86-scan.txt: ns a tick and instructions a tick of the
// u64 scan and the AVX2 scan
const SCAN_NS: [f64; 2] = [13.9, 7.71];
const SCAN_INSTR: [f64; 2] = [198.0, 90.8];
// results/raw/ch10-x86-pages.txt: 16,384 pages spread, 4 KiB and huge
// pages (ns a step), and the KiB Linux gave in huge pages
const PAGES_NS: [f64; 2] = [25.7, 6.96];
const HUGE_KIB: f64 = 63488.0;
// results/raw/ch10-x86-perf.txt: the naive replay's cycles, instructions,
// branch misses and L1 misses; row 8's instructions
const PERF: [f64; 4] = [90_766_886.0, 360_240_367.0, 306_230.0, 34_840.0];
const PERF_OWNER_INSTR: f64 = 131_923_269.0;
// results/raw/ch10-x86-sb.txt and ch10-sb.txt: rounds of a million where
// both read 0: Relaxed, Release/Acquire, SeqCst; x86 then the Mac
const SB_X86: [f64; 3] = [53_402.0, 56_519.0, 0.0];
const SB_MAC: [f64; 3] = [442_435.0, 0.0, 0.0];
// results/raw/ch10-x86-live.txt (an ordinary boot) and ch10-x86-quiet.txt
// (CPUs 1 and 3 set aside at boot): the live replay pinned to CPUs 1 and
// 3, its p99.9 in ns, and the timer interrupts CPU 1 took meanwhile
const LIVE_P999: [f64; 2] = [7930.0, 415.0];
const LIVE_IRQS: [f64; 2] = [822.0, 0.0];
// results/raw/ch10-x86-pages.txt: the walk packed, 8,192 and 16,384
// nodes (ns a step)
const PACKED_NS: [f64; 2] = [6.25, 13.8];
// --- end of the copied numbers ---

const TICKS: f64 = 100_000.0;
const DAY_BYTES: u64 = 4_290_693;

/// A ratio to one decimal place, or two below 2.
fn x(a: f64, b: f64) -> String {
    let r = a / b;
    if r < 2.0 {
        format!("{r:.2}")
    } else {
        format!("{r:.1}")
    }
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");

    // §10.1 every row in one program, the Mac
    let [mn, mc] = MAC_NAIVE;
    let [m2, m3, m4] = MAC_ROWS;
    println!("§10.1 row 1 / row 2 = {mn} / {m2} = {}×", x(mn, m2));
    let [b1, b2] = CH02_BIG;
    println!("§10.1 chapter 2's larger day: {b1} / {b2} = {}×", x(b1, b2));
    let [in1, in2] = MAC_INSTR;
    println!(
        "§10.1 instructions: ({in1} - {in2}) / {in1} = {:.0} % fewer",
        100.0 * (in1 - in2) / in1
    );
    println!("§10.1 row 3 / row 4 = {m3} / {m4} = {}×", x(m3, m4));

    // §10.2 the second machine
    println!("§10.2 2 cores × 2 hardware threads = {} CPUs", 2 * 2);

    // §10.3 the replay on x86
    let [xn, xc] = X86_NAIVE;
    println!("§10.3 naive, x86 / Mac = {xn} / {mn} = {}×", x(xn, mn));
    println!(
        "§10.3 naive cycles a tick, x86 / Mac = {xc} / {mc} = {}×",
        x(xc, mc)
    );
    let (ghz_x, ghz_m) = (xc / xn, mc / mn);
    println!(
        "§10.3 clock: x86 {xc} / {xn} = {ghz_x:.2} GHz, Mac {mc} / {mn} = {ghz_m:.2} GHz, {:.2}×",
        ghz_m / ghz_x
    );
    println!(
        "§10.3 {:.2} × {:.2} = {:.2}× the time",
        xc / mc,
        ghz_m / ghz_x,
        (xc / mc) * (ghz_m / ghz_x)
    );
    let [r3, r4, r8] = X86_ROWS;
    println!("§10.3 x86: naive / row 3 = {xn} / {r3} = {}×", x(xn, r3));
    println!("§10.3 x86: naive / row 4 = {xn} / {r4} = {}×", x(xn, r4));
    println!("§10.3 x86: naive / row 8 = {xn} / {r8} = {}×", x(xn, r8));
    println!(
        "§10.3 Mac: naive / row 8 = {mn} / {MAC_ROW8} = {}×",
        x(mn, MAC_ROW8)
    );
    let [ipc1, ipc8] = X86_IPC;
    let together = X86_BUSY * ipc8;
    println!(
        "§10.3 row 8: {X86_BUSY} CPUs × {ipc8} = {together:.1} instructions a cycle; / {ipc1} = {:.1} threads' worth",
        together / ipc1
    );

    // §10.4 64-byte lines and pinning
    println!(
        "§10.4 64-byte line / 8-byte counter = {} counters a line",
        64 / 8
    );
    let [alone, c8, c64, t8, t64] = SHARE;
    println!(
        "§10.4 two cores: 8 / 64 bytes apart = {c8} / {c64} = {}×",
        x(c8, c64)
    );
    println!(
        "§10.4 one core, two threads: 64 / 8 bytes apart = {t64} / {t8} = {}×",
        x(t64, t8)
    );
    println!(
        "§10.4 one core, two threads / alone = {t8} / {alone} = {}×",
        x(t8, alone)
    );

    // §10.5 AVX2
    let steps = DAY_BYTES / 32;
    println!(
        "§10.5 {DAY_BYTES} bytes / 32 = {steps} steps, {} bytes, and {} left for the tail",
        steps * 32,
        DAY_BYTES - steps * 32
    );
    println!(
        "§10.5 bytes a tick: {DAY_BYTES} / 100,000 = {:.1}",
        DAY_BYTES as f64 / TICKS
    );
    let [su, sa] = SCAN_NS;
    println!("§10.5 scan: u64 / AVX2 = {su} / {sa} = {}×", x(su, sa));
    let [iu, ia] = SCAN_INSTR;
    println!(
        "§10.5 scan: {iu} - {ia} = {:.0} fewer instructions a tick",
        iu - ia
    );
    let [i8, i10] = X86_INSTR;
    println!(
        "§10.5 replay: {i8} - {i10} = {:.0} fewer instructions a tick",
        i8 - i10
    );
    println!(
        "§10.5 the scan's share of row 8 = {iu} / {i8} = {:.0} %",
        100.0 * iu / i8
    );
    println!(
        "§10.5 the rest: {i8} - {iu} = {}; a free scan at most {i8} / {} = {}×",
        i8 - iu,
        i8 - iu,
        x(i8, i8 - iu)
    );
    println!(
        "§10.5 the scan's saving / row 8 = {:.0} / {i8} = {:.1} %",
        iu - ia,
        100.0 * (iu - ia) / i8
    );
    println!(
        "§10.5 instructions, row 8 / row 10 = {i8} / {i10} = {}×",
        x(i8, i10)
    );
    println!(
        "§10.5 row 8 / row 10 = {r8} / {X86_ROW10} = {}×",
        x(r8, X86_ROW10)
    );

    // §10.6 pages
    for pages in [64u64, 128, 2048, 4096] {
        println!("§10.6 {pages} pages × 4 KiB = {} KiB", pages * 4);
    }
    println!("§10.6 the Mac: 128 pages × 16 KiB = {} KiB", 128 * 16);
    println!(
        "§10.6 16,384 pages × 4 KiB = {} MiB = {} huge pages of 2 MiB",
        16384 * 4 / 1024,
        16384 * 4 / 1024 / 2
    );
    println!(
        "§10.6 one huge page = 2 MiB / 4 KiB = {} pages of 4 KiB",
        2 * 1024 / 4
    );
    let [p4, ph] = PAGES_NS;
    println!("§10.6 4 KiB / huge pages = {p4} / {ph} = {}×", x(p4, ph));
    println!(
        "§10.6 packed: 16,384 nodes × 128 bytes = {} KiB = 2 MiB; {} ns at 8,192, {} at 16,384",
        16384 * 128 / 1024,
        PACKED_NS[0],
        PACKED_NS[1]
    );
    println!(
        "§10.6 in huge pages: {HUGE_KIB} KiB of 65536 = {:.1} %",
        100.0 * HUGE_KIB / 65536.0
    );

    // §10.7 perf stat
    let [cyc, ins, br, l1] = PERF;
    println!(
        "§10.7 instructions a tick: {ins} / 100,000 = {:.0}",
        ins / TICKS
    );
    println!("§10.7 cycles a tick: {cyc} / 100,000 = {:.0}", cyc / TICKS);
    println!("§10.7 IPC = {ins} / {cyc} = {:.2}", ins / cyc);
    println!(
        "§10.7 branch misses a tick: {br} / 100,000 = {:.2}",
        br / TICKS
    );
    println!("§10.7 L1 misses a tick: {l1} / 100,000 = {:.2}", l1 / TICKS);
    println!(
        "§10.7 instructions, naive / row 8 = {ins} / {PERF_OWNER_INSTR} = {}×",
        x(ins, PERF_OWNER_INSTR)
    );

    // §10.8 the day live, on CPUs left alone
    println!(
        "§10.8 a warm-up and 7 runs of 100,000 ticks, 1 µs apart: 8 × 0.1 s = {:.1} s",
        8.0 * 0.1
    );
    println!(
        "§10.8 {} timer interrupts in 0.8 s = {:.0} a second: one a millisecond",
        LIVE_IRQS[0],
        LIVE_IRQS[0] / 0.8
    );
    println!(
        "§10.8 a timer interrupt every 1 ms = 1,000 µs: one every 1,000 ticks due 1 µs apart"
    );
    println!(
        "§10.8 a run of 100,000 ticks = 100 ms: 100 interrupts on each of 2 CPUs = 200 = 0.2 % of its ticks"
    );
    println!(
        "§10.8 timer interrupts on CPU 1: {} on an ordinary boot, {} set aside",
        LIVE_IRQS[0], LIVE_IRQS[1]
    );
    let [p_ord, p_quiet] = LIVE_P999;
    println!(
        "§10.8 p99.9, ordinary / set aside = {p_ord} / {p_quiet} = {}×",
        x(p_ord, p_quiet)
    );

    // §10.9 store then load
    for (name, k) in [("Relaxed", 0), ("Release/Acquire", 1), ("SeqCst", 2)] {
        println!(
            "§10.9 {name}: x86 {} / 1,000,000 = {:.2} %, Mac {} / 1,000,000 = {:.2} %",
            SB_X86[k],
            100.0 * SB_X86[k] / 1e6,
            SB_MAC[k],
            100.0 * SB_MAC[k] / 1e6
        );
    }

    // §10.11 the running table's row 10
    println!(
        "§10.11 Rust: {mn} / {MAC_ROW8} = {:.1}; Java: {} / {} = {:.1} (the --wide run's naive, not {JAVA_NAIVE})",
        mn / MAC_ROW8,
        JAVA_WIDE[0],
        JAVA_WIDE[1],
        JAVA_WIDE[0] / JAVA_WIDE[1]
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    println!(
        "G10.1 x86: naive / row 8 = {}× on 2 cores × 2 threads; the Mac {}× on 4 cores",
        x(xn, r8),
        x(mn, MAC_ROW8)
    );
    println!(
        "G10.2 one core, two threads: 8 bytes {t8}, 64 bytes {t64}, {}× apart; two cores {}×",
        x(t64, t8),
        x(c8, c64)
    );
    println!(
        "G10.3 scan alone {}×, replay {}×: the scan {:.0} % of row 8's instructions, its saving {:.1} %",
        x(su, sa),
        x(r8, X86_ROW10),
        100.0 * iu / i8,
        100.0 * (iu - ia) / i8
    );
    println!(
        "G10.4 x86 both read 0: Relaxed {:.2} %, Release/Acquire {:.2} %, SeqCst {}",
        100.0 * SB_X86[0] / 1e6,
        100.0 * SB_X86[1] / 1e6,
        SB_X86[2]
    );
    // 10.Y1: a machine with 64-byte lines and 2 MiB of L2 per core, 4 KiB
    // pages and a first TLB level of 64 entries
    println!(
        "10.Y1 counters 64 bytes apart: 64 / 8 = {} counters a line, use 1",
        64 / 8
    );
    println!(
        "10.Y1 TLB reach: 64 entries × 4 KiB = {} KiB; × 2 MiB = {} MiB",
        64 * 4,
        64 * 2
    );
    println!(
        "ch10-4 {DAY_BYTES} / 32 = {steps} steps, {} bytes left",
        DAY_BYTES - steps * 32
    );
    println!(
        "ch10-8 64 MiB / 2 MiB = {} huge pages; / 4 KiB = {} pages",
        64 / 2,
        64 * 1024 / 4
    );
    println!("ch10-9 IPC = {ins} / {cyc} = {:.2}", ins / cyc);
}
