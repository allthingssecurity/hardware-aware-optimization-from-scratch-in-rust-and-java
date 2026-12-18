//! Chapter 5's numbers, worked a second time: every sum the chapter does by
//! hand, in the order it does them, each line labelled with its section.
//! The standard library only, never the brisk library, so a mistake in
//! brisk cannot both make a number and confirm it. Running it is optional.
//!
//!   cargo run -q --release --example ch05_byhand               (in code/)
//!   cargo run -q --release --example ch05_byhand -- --answers  (and the
//!                                     answers to Guess first and Your turn)
//!
//! A line that starts from a measurement names its results file and copies
//! the number in below as a constant (an M4 Pro Mac; yours will differ).
//! The f32 lines are worked with f32 arithmetic itself, which is the same
//! on every machine.

// --- copied from the results files (an M4 Pro Mac; yours will differ) ---
// results/raw/ch05-chains.txt: cycles/op with 1, 2, 4, 8 and 16 running
// totals; instructions/op with 1
const CHAIN_CYC: [f64; 5] = [2.42, 1.16, 0.647, 0.349, 0.263];
const CHAIN_INS: f64 = 4.00;
// results/raw/ch05-chains.txt: ns/op with 1, 2, 4, 8 and 16 running totals
const CHAIN_NS: [f64; 5] = [0.616, 0.283, 0.147, 0.079, 0.059];
// results/raw/ch05-chains-warm.txt: 1 running total after 100 warm-ups
const WARM_NS: f64 = 0.549;
const WARM_CYC: f64 = 2.42;
// results/raw/ch05-sums.txt: cycles/op of the f32 sum in order, with 16
// running totals, NEON with 1 and with 4 vector totals; the u32 sum
const SUM_CYC: [f64; 5] = [2.11, 0.162, 0.607, 0.171, 0.123];
// results/raw/ch05-scan.txt: cycles/op and instructions/op of the scans,
// one byte at a time, a u64, NEON
const SCAN_CYC: [f64; 3] = [77.0, 28.1, 22.1];
const SCAN_INS: [f64; 3] = [342.0, 160.0, 112.0];
// results/raw/ch05-replay.txt: ns/op of the naive, lookup and scan
// replays; cycles/op and instructions/op of the lookup and scan replays
const REPLAY_NS: [f64; 3] = [183.0, 63.0, 48.0];
const REPLAY_CYC: [f64; 2] = [261.0, 195.0];
const REPLAY_INS: [f64; 2] = [1524.0, 1186.0];
// results/raw/ch05-java-sums.txt: float in order, 4 running totals, Vector
// API 1 and 4 vector totals, int in order (ns/op); ch05-sums.txt: u32
const JAVA_SUM_NS: [f64; 5] = [0.490, 0.167, 0.114, 0.040, 0.226];
const RUST_U32_NS: f64 = 0.028;
// results/raw/ch05-java-sums.txt: the four ordinary totals' answer
const JAVA_FOUR_TOTALS: u64 = 103_539_376;
// results/raw/ch05-java-replay.txt: ns/op of the scans (byte, vector) and
// of the naive, lookup and scan replays; bytes allocated a tick
const JAVA_SCAN_NS: [f64; 2] = [16.7, 7.50];
const JAVA_REPLAY_NS: [f64; 3] = [192.0, 79.0, 72.4];
const JAVA_BYTES: [f64; 2] = [64.9, 88.9];
// results/raw/ch05-java-naive-bytes.txt: the naive replay's bytes a tick
// in six runs of ScanReplay
const JAVA_NAIVE_BYTES: [u32; 6] = [1081, 1137, 1081, 1081, 1081, 1137];
// results/raw/ch04-replay.txt: the lookup replay's instructions/op at ch04;
// results/raw/ch04-table.txt: row 4's Rust ns/tick
const CH04_LOOKUP_INS: f64 = 1546.0;
const CH04_ROW_NS: f64 = 65.7;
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

/// The commas of 16 bytes as the NEON scan finds them, worked with plain
/// integers: 4 bits a lane, the top one kept, and trailing_zeros() / 4.
fn lanes_of(block: &[u8; 16]) -> (Vec<u32>, Vec<u32>) {
    let mut m = 0u64;
    for (i, &b) in block.iter().enumerate() {
        if b == b',' || b == b'\n' {
            m |= 0xf << (4 * i); // the lane's 4 bits after the narrowing
        }
    }
    m &= 0x8888_8888_8888_8888;
    let (mut bits, mut lanes) = (Vec::new(), Vec::new());
    while m != 0 {
        bits.push(m.trailing_zeros());
        lanes.push(m.trailing_zeros() / 4);
        m &= m - 1;
    }
    (bits, lanes)
}

fn list(v: &[u32]) -> String {
    let s: Vec<String> = v.iter().map(|x| x.to_string()).collect();
    s.join(", ")
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");

    // §5.1 one running total
    println!("§5.1 4,096 numbers × 8 bytes = {} bytes", group(4096 * 8));
    println!(
        "§5.1 4,096 numbers: 7 × {} = {}, {} over; {} × 10.5 = {:.1}, and the one over is 0: sum {:.1}",
        4096 / 7,
        group(7 * (4096 / 7)),
        4096 % 7,
        4096 / 7,
        (4096 / 7) as f64 * 10.5,
        (4096 / 7) as f64 * 10.5
    );
    let mut t = 0;
    let steps: Vec<String> = (1..=8)
        .map(|x| {
            t += x;
            t.to_string()
        })
        .collect();
    println!(
        "§5.1 1 to 8, one total: {}: 8 adds, each after the one before",
        steps.join(", ")
    );
    println!(
        "§5.1 one total: {} cycles and {CHAIN_INS:.2} instructions a number",
        CHAIN_CYC[0]
    );
    let ghz: Vec<String> = CHAIN_CYC
        .iter()
        .zip(CHAIN_NS)
        .map(|(c, n)| format!("{c} / {n} = {:.1}", c / n))
        .collect();
    println!("§5.1 the clock of each line, GHz: {}", ghz.join("; "));
    println!(
        "§5.1 with 100 warm-ups: {WARM_CYC} / {WARM_NS} = {:.1} GHz",
        WARM_CYC / WARM_NS
    );

    // §5.2 several running totals
    println!(
        "§5.2 two totals: 1 + 3 + 5 + 7 = {}, 2 + 4 + 6 + 8 = {}, {} + {} = {}: 4 adds in each chain, then 1",
        1 + 3 + 5 + 7,
        2 + 4 + 6 + 8,
        16,
        20,
        16 + 20
    );
    println!(
        "§5.2 four totals: 1 + 5 = {}, 2 + 6 = {}, 3 + 7 = {}, 4 + 8 = {}; {} + {} + {} + {} = {}: 2 adds in each chain, then 3",
        1 + 5,
        2 + 6,
        3 + 7,
        4 + 8,
        6,
        8,
        10,
        12,
        6 + 8 + 10 + 12
    );
    for (i, k) in [2, 4, 8, 16].iter().enumerate() {
        println!(
            "§5.2 {k} totals: {} / {} = {:.1} times fewer cycles than 1",
            CHAIN_CYC[0],
            CHAIN_CYC[i + 1],
            CHAIN_CYC[0] / CHAIN_CYC[i + 1]
        );
    }
    println!(
        "§5.2 16 totals: 1 / {} = {:.1} adds a cycle; 8 against 16: {} / {} = {:.1} times",
        CHAIN_CYC[4],
        1.0 / CHAIN_CYC[4],
        CHAIN_CYC[3],
        CHAIN_CYC[4],
        CHAIN_CYC[3] / CHAIN_CYC[4]
    );

    // §5.3 the stamp with four faces
    println!(
        "§5.3 4 lanes × 4 bytes = {} bytes = {} bits; 16 lanes × 1 byte = {} bytes",
        4 * 4,
        16 * 8,
        16
    );
    println!(
        "§5.3 16,384 numbers × 4 bytes = {} bytes; 16,384 = 7 × {} + {}; {} × 10.5 + 0 + 0.5 + 1.0 + 1.5 = {:.1}",
        group(16384 * 4),
        group(16384 / 7),
        16384 % 7,
        group(16384 / 7),
        (16384 / 7) as f64 * 10.5 + 3.0
    );
    let [in_order, sixteen, neon1, neon4, u32_cyc] = SUM_CYC;
    println!(
        "§5.3 NEON, 1 vector total: {in_order} / {neon1} = {:.1} times fewer cycles than in order; {neon1} × 4 = {:.2} cycles a vector add",
        in_order / neon1,
        neon1 * 4.0
    );
    println!(
        "§5.3 NEON, 4 vector totals: {neon1} / {neon4} = {:.1} times fewer than 1; {in_order} / {neon4} = {:.1} times fewer than in order",
        neon1 / neon4,
        in_order / neon4
    );

    // §5.4 why the compiler keeps your order
    let a = 16_777_216.0f32;
    println!(
        "§5.4 2^24 = {}; 16,777,216 + 1 = 16,777,217 is no f32: {} + 1.0 = {:.0}",
        group(1 << 24),
        group(1 << 24),
        a + 1.0
    );
    let g = 67_108_864.0f32;
    println!(
        "§5.4 2^26 = {}; the next f32 is {:.0}, {} apart; {} + 3.0 = {:.0}",
        group(1 << 26),
        g.next_up(),
        g.next_up() - g,
        group(1 << 26),
        g + 3.0
    );
    let t = a.next_up();
    println!(
        "§5.4 the tie: the last kept binary digit of {} is {}, of {} is {}",
        group(a as u64),
        a.to_bits() & 1,
        group(t as u64),
        t.to_bits() & 1
    );
    let n: u64 = 1 << 26;
    println!(
        "§5.4 {} numbers: 7 × {} = {}, {} over; {} × 10.5 = {}; + 0 + 0.5 + 1.0 + 1.5 = {}",
        group(n),
        group(n / 7),
        group(7 * (n / 7)),
        n % 7,
        group(n / 7),
        group((n / 7) * 21 / 2),
        group((n / 7) * 21 / 2 + 3)
    );
    let q = 33_554_432.0f32;
    println!(
        "§5.4 below 2^26 the gap is {} (at 2^25), and 3.0 is more than half of it; at 2^26 it is {}, and 3.0 is less than half",
        q.next_up() - q,
        g.next_up() - g
    );
    let exact = (n / 7) * 21 / 2 + 3;
    println!(
        "§5.4 in order: {} − {} = {} lost, {:.0} % of the sum",
        group(exact),
        group(n),
        group(exact - n),
        (exact - n) as f64 / exact as f64 * 100.0
    );
    let near = exact as f32;
    println!(
        "§5.4 the f32s either side of {}: {} and {}; the nearest is {}",
        group(exact),
        group(near.next_down() as u64),
        group(near as u64),
        group(near as u64)
    );
    println!(
        "§5.4 sixteen totals: {} / 16 = about {:.1} million each, under 2^24",
        group(exact),
        exact as f64 / 16.0 / 1e6
    );
    println!(
        "§5.4 u32: {in_order} / {u32_cyc} = {:.0} times fewer cycles; 16 totals written in the source: {in_order} / {sixteen} = {:.0} times",
        in_order / u32_cyc,
        in_order / sixteen
    );
    println!(
        "§5.4 the loops: in order 2 ldp + 12 mov + 16 fadd + subs + b.ne = {} instructions for 16 numbers = {:.2} a number; 16 totals 2 ldp + 4 fadd.4s + subs + b.ne = {} for 16 = {:.2}",
        2 + 12 + 16 + 2,
        32.0 / 16.0,
        2 + 4 + 2,
        8.0 / 16.0
    );

    // §5.5 brisk: sixteen bytes at a time
    println!(
        "§5.5 the lookup replay's instructions: chapter 4's build {} − this build's {} = {} fewer",
        CH04_LOOKUP_INS,
        REPLAY_INS[0],
        CH04_LOOKUP_INS - REPLAY_INS[0]
    );
    println!(
        "§5.5 4,290,693 bytes / 100,000 ticks = {:.1} bytes a tick",
        4_290_693.0 / 100_000.0
    );
    println!(
        "§5.5 6 a tick × 100,000 = {}, + 3 in the first line = {}",
        group(600_000),
        group(600_003)
    );
    println!(
        "§5.5 4,290,693 / 16 = {} blocks of 16 bytes and {} bytes left; {:.1} / 16 = {:.1} compares a tick",
        group(4_290_693 / 16),
        4_290_693 % 16,
        42.9,
        42.9 / 16.0
    );
    let line = b"17,08:00:01.234567890,ALDR,T,1234.5,300\n";
    let pos: Vec<u32> = line
        .iter()
        .enumerate()
        .filter(|&(_, &b)| b == b',' || b == b'\n')
        .map(|(i, _)| i as u32)
        .collect();
    println!(
        "§5.5 17,08:00:01.234567890,ALDR,T,1234.5,300: {} bytes and a line end; commas and line end at {}",
        line.len() - 1,
        list(&pos)
    );
    println!(
        "§5.5 hex: 0xff = {:08b}, 0x8 = {:04b}; lane k holds bits 4 × k to 4 × k + 3, lane 2 bits {} to {}",
        0xffu8,
        0x8u8,
        4 * 2,
        4 * 2 + 3
    );
    let mut b0 = [0u8; 16];
    b0.copy_from_slice(&line[..16]);
    let (bits, lanes) = lanes_of(&b0);
    println!(
        "§5.5 the first 16 bytes, 17,08:00:01.2345: bit {}, {} / 4 = lane {}",
        list(&bits),
        list(&bits),
        list(&lanes)
    );
    let [bytes, word, neon] = SCAN_CYC;
    println!(
        "§5.5 the scans: {bytes:.1} / {neon:.1} = {:.1} times fewer cycles, {} / {} = {:.1} times fewer instructions; a u64: {bytes:.1} / {word:.1} = {:.1}",
        bytes / neon,
        SCAN_INS[0],
        SCAN_INS[2],
        SCAN_INS[0] / SCAN_INS[2],
        bytes / word
    );
    let [naive, lookup, scan] = REPLAY_NS;
    println!(
        "§5.5 the replay: {lookup:.1} / {scan:.1} = {:.2} times faster; {} − {} = {} instructions and {} − {} = {} cycles fewer a tick",
        lookup / scan,
        REPLAY_INS[0],
        REPLAY_INS[1],
        REPLAY_INS[0] - REPLAY_INS[1],
        REPLAY_CYC[0],
        REPLAY_CYC[1],
        REPLAY_CYC[0] - REPLAY_CYC[1]
    );
    println!("§5.5 × naive: {naive:.0} / {scan:.1} = {:.1}", naive / scan);

    // §5.6 Java
    let [j_order, j_four, j_v1, j_v4, j_int] = JAVA_SUM_NS;
    println!(
        "§5.6 Java: in order / 1 vector total {j_order:.3} / {j_v1} = {:.1}; 1 / 4 vector totals {j_v1} / {j_v4:.3} = {:.1}; in order / 4 vector totals {j_order:.3} / {j_v4:.3} = {:.0}; 4 ordinary totals {j_order:.3} / {j_four} = {:.1}",
        j_order / j_v1,
        j_v1 / j_v4,
        j_order / j_v4,
        j_order / j_four
    );
    println!(
        "§5.6 Java's int sum against Rust's u32 sum: {j_int} / {RUST_U32_NS} = {:.1} times",
        j_int / RUST_U32_NS
    );
    println!(
        "§5.6 Java's int sum: {j_int} × 4.5 = {:.1} cycle a number; Rust's u32 sum 1 / {u32_cyc} = {:.1} numbers a cycle",
        j_int * 4.5,
        1.0 / u32_cyc
    );
    println!(
        "§5.6 four ordinary totals: {} − {} = {} too many; each total about {} / 4 = {:.1} million, past 2^24",
        group(JAVA_FOUR_TOTALS),
        group(exact),
        group(JAVA_FOUR_TOTALS - exact),
        group(exact),
        exact as f64 / 4.0 / 1e6
    );
    let [j_naive, j_lookup, j_scan] = JAVA_REPLAY_NS;
    println!(
        "§5.6 Java scans: {:.1} / {:.2} = {:.1} times; the replay: {j_lookup:.1} / {j_scan:.1} = {:.2} times; × naive {j_naive:.0} / {j_scan:.1} = {:.1}",
        JAVA_SCAN_NS[0],
        JAVA_SCAN_NS[1],
        JAVA_SCAN_NS[0] / JAVA_SCAN_NS[1],
        j_lookup / j_scan,
        j_naive / j_scan
    );
    println!(
        "§5.6 Java bytes a tick: {} − {} = {:.1} = 6 positions × 4 bytes",
        JAVA_BYTES[1],
        JAVA_BYTES[0],
        JAVA_BYTES[1] - JAVA_BYTES[0]
    );
    let count = |b: u32| JAVA_NAIVE_BYTES.iter().filter(|&&x| x == b).count();
    println!(
        "§5.6 the naive replay in six runs: 1,081 bytes {} times, 1,137 bytes {} times",
        count(1081),
        count(1137)
    );

    // §5.7 the running table
    println!(
        "§5.7 × naive: Rust {naive:.0} / {scan:.1} = {:.1}, Java {j_naive:.0} / {j_scan:.1} = {:.1}; row 4's {CH04_ROW_NS} / {scan:.1} = {:.2}, this run's {lookup:.1} / {scan:.1} = {:.2}",
        naive / scan,
        j_naive / j_scan,
        CH04_ROW_NS / scan,
        lookup / scan
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    println!(
        "G5.1 four totals: {} / {} = {:.1} times fewer cycles a number than one",
        CHAIN_CYC[0],
        CHAIN_CYC[2],
        CHAIN_CYC[0] / CHAIN_CYC[2]
    );
    println!(
        "G5.2 NEON with one vector total: {in_order} / {neon1} = {:.1} times fewer cycles than in order",
        in_order / neon1
    );
    let mut c = 0.0f32;
    for _ in 0..20_000_000 {
        c += 1.0;
    }
    println!("G5.3 1.0 added 20,000,000 times in an f32: {c:.0}");
    println!(
        "G5.4 C2's int sum against Rust's u32 sum: {j_int} / {RUST_U32_NS} = {:.1} times slower",
        j_int / RUST_U32_NS
    );
    // Your turn 1: at 2^25 neighbouring floats are 4 apart
    let h = 33_554_432.0f32;
    println!(
        "5.Y1 2^25 = {}, next f32 {:.0} ({} apart): + 1.5 = {:.0}; + 2.0 = {:.0}; + 3.0 = {:.0}",
        group(1 << 25),
        h.next_up(),
        h.next_up() - h,
        h + 1.5,
        h + 2.0,
        h + 3.0
    );
    // Your turn 2: where the halving stops
    println!(
        "5.Y2 the book's run: 8 against 16 totals {} / {} = {:.1} times (not 2); 1 / {} = {:.1} adds a cycle",
        CHAIN_CYC[3],
        CHAIN_CYC[4],
        CHAIN_CYC[3] / CHAIN_CYC[4],
        CHAIN_CYC[4],
        1.0 / CHAIN_CYC[4]
    );
    // Your turn 3: the mask of 16 bytes by pencil
    let (bits, lanes) = lanes_of(b",ALDR,T,1234.5,3");
    println!(
        "5.Y3 ,ALDR,T,1234.5,3: bits {}; / 4 = lanes {}",
        list(&bits),
        list(&lanes)
    );
    // the quiz's by-hand questions
    println!("ch05-2 128 bits / 32 bits = {} f32 lanes", 128 / 32);
    println!("ch05-4 {} + 3.0 = {:.0}", group(1 << 26), g + 3.0);
    println!(
        "ch05-7 100,000 × (5 + 1) + 2 + 1 = {}",
        group(100_000 * 6 + 3)
    );
    println!(
        "ch05-8 {lookup:.1} / {scan:.1} = {:.2} times faster",
        lookup / scan
    );
}
