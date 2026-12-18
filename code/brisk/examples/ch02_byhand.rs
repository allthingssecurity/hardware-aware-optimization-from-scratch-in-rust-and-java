//! Chapter 2's numbers, worked a second time: every sum the chapter does by
//! hand, in the order it does them, each line labelled with its section.
//! The standard library only, never the brisk library, so a mistake in
//! brisk cannot both make a number and confirm it. Running it is optional.
//!
//!   cargo run -q --release --example ch02_byhand               (in code/)
//!   cargo run -q --release --example ch02_byhand -- --answers  (and the
//!                                     answers to Guess first and Your turn)
//!
//! A line that starts from a measurement names its results file and copies
//! the number in below as a constant (an M4 Pro Mac; yours will differ).

// --- copied from the results files (an M4 Pro Mac; yours will differ) ---
// results/raw/ch02-chase.txt: chase 64 KiB, 512 KiB, 256 MiB (ns/op)
const L1_NS: f64 = 0.888;
const L2_NS: f64 = 5.98;
const DRAM_NS: f64 = 122.0;
// results/raw/ch02-chase.txt: chase 160 KiB, chase 16 MiB (ns/op)
const C160_NS: f64 = 4.70;
const C16M_NS: f64 = 21.8;
// results/raw/ch02-meter.txt (clock: ... GHz)
const GHZ: f64 = 4.29;
// results/raw/ch02-lines.txt: stride 8 B and 128 B over 256 MiB (ns/op)
const STRIDE8_NS: f64 = 0.113;
const STRIDE128_NS: f64 = 2.41;
// results/raw/ch02-prefetch.txt: chase 256 MiB in order, random (ns/op)
const IN_ORDER_NS: f64 = 8.86;
const RANDOM_NS: f64 = 122.0;
// results/raw/ch02-pages.txt: 192, 1024, 3072 and 4096 pages, packed and
// spread
const PAGES_192: [f64; 2] = [0.888, 3.41];
const PAGES_1024: [f64; 2] = [0.890, 3.99];
const PAGES_3072: [f64; 2] = [6.00, 7.72];
const PAGES_4096: [f64; 2] = [6.02, 14.8];
// results/raw/ch02-replay.txt, ch02-replay-big.txt: naive, in place
const DAY_NS: [f64; 2] = [190.0, 184.0];
const BIG_NS: [f64; 2] = [185.0, 166.0];
// results/raw/ch02-replay.txt: instructions/op, naive, in place
const DAY_INSTR: [f64; 2] = [4140.0, 3761.0];
// results/raw/ch02-java-chase.txt: chase 256 MiB, in order
const JAVA_NS: [f64; 2] = [122.0, 8.77];
// results/raw/ch02-java-replay.txt: naive, in place
const JAVA_DAY_NS: [f64; 2] = [204.0, 193.0];
// --- end of the copied numbers ---

const KIB: u64 = 1024;
const MIB: u64 = 1024 * 1024;

/// 1234567 -> "1,234,567"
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

/// brisk's seed generator, written again: FNV-1a of the seed word, then
/// SplitMix64 (code/brisk/src/ticks.rs does the same).
struct Rng(u64);

impl Rng {
    fn new(seed: &str) -> Rng {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in seed.as_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Rng(h)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        ((self.next() as u128 * n as u128) >> 64) as u64
    }
}

/// "x / y = r times" with r to `d` decimals
/// A measured time as the results file prints it, 3 significant figures:
/// 0.890, 6.00, 14.8.
fn sig3(x: f64) -> String {
    let d = if x < 1.0 {
        3
    } else if x < 10.0 {
        2
    } else {
        1
    };
    format!("{x:.d$}")
}

fn ratio(x: f64, y: f64, d: usize) -> String {
    format!("{x} / {y} = {:.*} times", d, x / y)
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");

    // §2.2 the smallest chase
    let nodes = 1024 / 128;
    println!("§2.2 1,024 B / 128 B = {nodes} nodes");
    let mut order: Vec<usize> = (0..nodes).collect();
    let mut rng = Rng::new("fennick");
    for i in (2..nodes).rev() {
        let j = 1 + rng.below(i as u64) as usize;
        order.swap(i, j);
    }
    let names: Vec<String> = order.iter().map(|n| n.to_string()).collect();
    println!(
        "§2.2 visiting order (seed fennick): {} -> 0",
        names.join(" -> ")
    );
    let bytes: Vec<String> =
        order.iter().map(|n| (n * 128).to_string()).collect();
    println!("§2.2 their first bytes: {}", bytes.join(", "));
    println!("§2.2 16 MiB / 128 B = {} nodes", group(16 * MIB / 128));

    // §2.3 the first two steps
    println!(
        "§2.3 160 KiB: {C160_NS} / {L1_NS} = {:.0} times",
        C160_NS / L1_NS
    );
    println!("§2.3 131,072 B / 1,024 = {} KiB", 131_072 / KIB);
    println!("§2.3 128 KiB / 128 B = {} nodes", group(128 * KIB / 128));
    println!("§2.3 16,777,216 B / 1,048,576 = {} MiB", 16_777_216 / MIB);
    println!(
        "§2.3 16 MiB: {C16M_NS} / {L2_NS} = {:.0} times",
        C16M_NS / L2_NS
    );

    // §2.4 cycles from nanoseconds
    println!("§2.4 {L1_NS} ns × {GHZ} GHz = {:.1} cycles", L1_NS * GHZ);
    println!(
        "§2.4 {DRAM_NS} ns × {GHZ} GHz = {:.0} cycles",
        DRAM_NS * GHZ
    );
    println!("§2.4 {}", ratio(DRAM_NS, L1_NS, 0));

    // §2.5 lines and strides
    println!("§2.5 131,072 B / 64 B = {} lines", group(131_072 / 64));
    let array = 256 * MIB;
    let l8 = array / 8;
    let l128 = array / 128;
    println!("§2.5 256 MiB = {} B", group(array));
    println!("§2.5 {} / 8 = {} loads", group(array), group(l8));
    println!("§2.5 {} / 128 = {} loads", group(array), group(l128));
    let p8 = l8 as f64 * STRIDE8_NS / 1e6;
    let p128 = l128 as f64 * STRIDE128_NS / 1e6;
    println!(
        "§2.5 {} × {STRIDE8_NS} ns = {} ns = {p8:.2} ms",
        group(l8),
        group((l8 as f64 * STRIDE8_NS).round() as u64)
    );
    println!(
        "§2.5 {} × {STRIDE128_NS} ns = {} ns = {p128:.2} ms",
        group(l128),
        group((l128 as f64 * STRIDE128_NS).round() as u64)
    );
    let p8 = (p8 * 100.0).round() / 100.0;
    let rate = array as f64 / (p8 / 1e3);
    println!(
        "§2.5 {p8:.2} ms = {:.5} s; {} B / {:.5} s = {:.1} billion B a \
         second = {:.0} GB/s",
        p8 / 1e3,
        group(array),
        p8 / 1e3,
        rate / 1e9,
        rate / 1e9
    );

    // §2.6 the runner
    println!("§2.6 {}", ratio(RANDOM_NS, IN_ORDER_NS, 1));
    println!(
        "§2.6 {IN_ORDER_NS} / {RANDOM_NS} = {:.2} = {:.0} %; hidden \
         100 % − {:.0} % = {:.0} %",
        IN_ORDER_NS / RANDOM_NS,
        100.0 * IN_ORDER_NS / RANDOM_NS,
        100.0 * IN_ORDER_NS / RANDOM_NS,
        100.0 * (1.0 - IN_ORDER_NS / RANDOM_NS)
    );

    // §2.7 pages and reach
    println!("§2.7 16,384 B / 128 B = {} nodes a page", 16_384 / 128);
    println!(
        "§2.7 2,048 nodes × 128 B = {} B = {} KiB",
        group(2048 * 128),
        2048 * 128 / KIB
    );
    for (pages, [p, s]) in [
        ("192", PAGES_192),
        ("1,024", PAGES_1024),
        ("3,072", PAGES_3072),
        ("4,096", PAGES_4096),
    ] {
        println!(
            "§2.7 {pages} pages: {} − {} = {:.2} ns",
            sig3(s),
            sig3(p),
            s - p
        );
    }
    for (entries, page) in [(128u64, 16u64), (3072, 16), (128, 4), (3072, 4)] {
        let kib = entries * page;
        let mib = if kib >= 1024 && kib % 1024 == 0 {
            format!(" = {} MiB", kib / 1024)
        } else {
            String::new()
        };
        println!(
            "§2.7 {} entries × {page} KiB = {} KiB{mib}",
            group(entries),
            group(kib)
        );
    }

    // §2.8 brisk's day
    let day = 4_290_693u64;
    let big = 70_605_962u64;
    println!(
        "§2.8 {} B / 128 B = {} lines (rounded up)",
        group(day),
        group(day.div_ceil(128))
    );
    println!(
        "§2.8 {} B / 16,384 B = {} pages (rounded up)",
        group(day),
        group(day.div_ceil(16_384))
    );
    println!(
        "§2.8 {} B / {} B = {:.1} times the day",
        group(big),
        group(day),
        big as f64 / day as f64
    );
    println!(
        "§2.8 big day / day, naive: {}",
        ratio(BIG_NS[0], DAY_NS[0], 2)
    );
    println!(
        "§2.8 {} B / 1,048,576 = {:.0} MiB; {} B / 1,048,576 = {:.0} MiB",
        group(big),
        big as f64 / MIB as f64,
        group(day),
        day as f64 / MIB as f64
    );
    let [ni, fi] = DAY_INSTR;
    println!(
        "§2.8 1 − {fi} / {ni} = {:.0} % fewer instructions",
        100.0 * (1.0 - fi / ni)
    );
    println!("§2.8 naive / in place: {}", ratio(DAY_NS[0], DAY_NS[1], 2));

    // §2.9 Java
    println!("§2.9 {}", ratio(JAVA_NS[0], JAVA_NS[1], 1));
    println!(
        "§2.9 naive / in place: {}",
        ratio(JAVA_DAY_NS[0], JAVA_DAY_NS[1], 2)
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    println!("G2.1 {}", ratio(DRAM_NS, L1_NS, 0));
    println!("G2.2 stride 8: {p8:.2} ms, stride 128: {p128:.2} ms a pass");
    println!("G2.3 {}", ratio(RANDOM_NS, IN_ORDER_NS, 1));
    println!(
        "G2.4 naive, big day / day: {}",
        ratio(BIG_NS[0], DAY_NS[0], 2)
    );
    println!("2.Y1 65,536 B / 64 B = {} lines", group(65_536 / 64));
    println!("2.Y1 65,536 B / 128 B = {} nodes", group(65_536 / 128));
    println!("2.Y2 3,072 × 4 KiB = {} KiB = 12 MiB", group(3072 * 4));
    println!("2.Y2 3,072 × 2 MiB = {} MiB = 6 GiB", group(3072 * 2));
    println!("ch02-6 121 ns × 4.5 GHz = {:.1} cycles", 121.0 * 4.5);
    println!("ch02-7 3,072 × 16 KiB = {} KiB = 48 MiB", group(3072 * 16));
}
