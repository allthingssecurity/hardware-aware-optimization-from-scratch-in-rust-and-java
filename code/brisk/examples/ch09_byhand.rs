//! Chapter 9's numbers, worked a second time: every sum the chapter does by
//! hand, in the order it does them, each line labelled with its section.
//! The standard library only, never the brisk library, so a mistake in
//! brisk cannot both make a number and confirm it. Running it is optional.
//!
//!   cargo run -q --release --example ch09_byhand               (in code/)
//!   cargo run -q --release --example ch09_byhand -- --answers  (and the
//!                     answers to Guess first, Your turn and the quiz)
//!
//! A line that starts from a measurement names its results file and copies
//! the number in below as a constant (an M4 Pro Mac; yours will differ).

// --- copied from the results files (an M4 Pro Mac; yours will differ) ---
// results/raw/ch09-live.txt, all 7 runs together, ns: p50, p99, p99.9, max
// published every 64 (spin), then published at once with spin, yield and
// park, then spin with the naive parse
const LIVE: [[f64; 4]; 5] = [
    [32770.0, 63490.0, 63490.0, 71580.0],
    [125.0, 167.0, 335.0, 20250.0],
    [167.0, 423.0, 11780.0, 50540.0],
    [1180.0, 7170.0, 434180.0, 1018000.0],
    [251.0, 375.0, 4610.0, 30540.0],
];
// the same file: the 1 ms stall, timed from due and timed from sent:
// p50, p99, p99.9, max
const STALL: [[f64; 4]; 2] = [
    [125.0, 27650.0, 917500.0, 1000000.0],
    [125.0, 375.0, 463.0, 1000000.0],
];
// results/raw/ch09-java-g1.txt and ch09-java-zgc.txt, the naive parse:
// p50, p99, p99.9, max; bytes a tick
const JAVA_G1: [f64; 4] = [423.0, 208900.0, 2032000.0, 2410000.0];
const JAVA_ZGC: [f64; 4] = [375.0, 2940.0, 39940.0, 146080.0];
const JAVA_BYTES: [f64; 2] = [1080.0, 1528.0];
// results/raw/ch09-java-g1.txt: G1's young pauses during the timed runs, ms
const G1_PAUSE_MS: [f64; 3] = [2.289, 2.049, 1.253];
// results/raw/ch09-live-yourturn.txt: p99.9 of the two runs with yield
const YIELD_P999: [f64; 2] = [4090.0, 7290.0];
// results/raw/ch08-owner.txt: ns a tick of one writer, and of 4 threads
// in turn behind a Mutex (the review before Part IV)
const OWNER_NS: [f64; 2] = [1.79, 7.29];
// --- end of the copied numbers ---

/// The rank of pN among n sorted times: n × p / 100, rounded up.
fn rank(n: u64, p: f64) -> u64 {
    ((n as f64 * p / 100.0).ceil() as u64).clamp(1, n)
}

/// A ratio to one decimal place, or two below 2.
fn x(a: f64, b: f64) -> String {
    let r = a / b;
    if r < 2.0 {
        format!("{r:.2}")
    } else {
        format!("{r:.1}")
    }
}

/// A time in ns as the chapter prints it.
fn ns(v: f64) -> String {
    if v < 1e3 {
        format!("{v:.0} ns")
    } else if v < 1e6 {
        format!("{:.2} µs", v / 1e3)
    } else {
        format!("{:.3} ms", v / 1e6)
    }
}

/// Section 9.3's bucket, worked the long way: the power of two the value is
/// in, the width of its 32 slices, which slice, and where that slice starts
/// and ends.
fn bucket_by_hand(v: u64) -> (u64, u64, u64, u64, u64) {
    let mut low = 1u64;
    while low * 2 <= v {
        low *= 2;
    }
    let width = (low / 32).max(1);
    let slice = (v - low) / width;
    let start = low + slice * width;
    (low, width, slice, start, start + width - 1)
}

fn main() {
    let answers = std::env::args().any(|a| a == "--answers");

    // §9.2 ten customers at the counter, minutes
    let waits = [3u64, 2, 4, 3, 74, 2, 3, 4, 2, 3];
    let total: u64 = waits.iter().sum();
    let n = waits.len() as u64;
    println!(
        "§9.2 the ten waits add up to {total}; the average is {total} / {n} = {}",
        total / n
    );
    let mut sorted = waits;
    sorted.sort();
    println!("§9.2 sorted: {sorted:?}");
    for p in [50.0, 90.0, 99.0] {
        let r = rank(n, p);
        println!(
            "§9.2 p{p}: rank 10 × {p} / 100 = {} rounded up = {r}, the {r}th: {}",
            n as f64 * p / 100.0,
            sorted[r as usize - 1]
        );
    }
    println!(
        "§9.2 100,000 ticks: p99 is rank {}, p99.9 rank {}",
        rank(100_000, 99.0),
        rank(100_000, 99.9)
    );

    // §9.3 the histogram
    println!(
        "§9.3 keeping every time: 700,000 × 8 = {} bytes, {:.1} MiB",
        700_000 * 8,
        700_000.0 * 8.0 / 1048576.0
    );
    let (low, width, slice, start, end) = bucket_by_hand(1_000);
    println!(
        "§9.3 1,000 ns: between {low} and {}, slices of {low} / 32 = {width} ns",
        2 * low - 1
    );
    println!(
        "§9.3 ({} - {low}) / {width} = slice {slice}: from {start} to {end} ns",
        1_000
    );
    let ranges = 63 - 6 + 1;
    println!("§9.3 ranges from 2^6 = 64 to 2^63: 63 - 6 + 1 = {ranges}");
    let counters = 64 + ranges * 32;
    println!(
        "§9.3 counters: 64 + {ranges} × 32 = {counters}; × 8 bytes = {} bytes",
        counters * 8
    );
    // the ranges from 64, 128 and 256 come before the range from 512
    let mut before = 0;
    let mut r = 64u64;
    while r < low {
        before += 1;
        r *= 2;
    }
    let counter = 64 + before * 32 + slice;
    println!(
        "§9.3 counter for 1,000: 64 + {before} × 32 + {slice} = {counter}, counting from 0"
    );
    // the same counter the way latency.rs's bucket() finds it, by bits
    let v = 1_000u64;
    let lz = v.leading_zeros();
    let top = 63 - lz;
    let shift = top.saturating_sub(5);
    println!(
        "§9.3 in code: {v} = {v:b}, {lz} leading zeros, top = 63 - {lz} = {top}; shift = {top} - 5 = {shift}"
    );
    println!(
        "§9.3 {v} >> {shift} = {} = {:b}; {} - 32 = slice {}; {shift} × 32 + {} = {}",
        v >> shift,
        v >> shift,
        v >> shift,
        (v >> shift) - 32,
        v >> shift,
        ((shift as u64) << 5) + (v >> shift)
    );

    // §9.4 a batch of 64 at one tick a microsecond
    println!(
        "§9.4 the first tick of a batch of 64 waits for 63 more: 63 × 1 µs = 63 µs"
    );
    println!("§9.4 the middle tick waits for about 32 more: about 32 µs");
    let l = LIVE;
    println!(
        "§9.4 measured (every 64): p50 {}, p99 {}",
        ns(l[0][0]),
        ns(l[0][1])
    );

    // §9.5 publish when the feed goes quiet; the waits
    let r = |name: &str, a: f64, b: f64| {
        println!("§9.5 {name} = {a} / {b} = {}×", x(a, b));
    };
    r("p50: every 64 / at once", l[0][0], l[1][0]);
    r("p99: every 64 / at once", l[0][1], l[1][1]);
    r("p99.9: yield / spin", l[2][2], l[1][2]);
    println!(
        "§9.5 clock steps of 41.67 ns: 125 ns is {:.0}, 167 ns is {:.0}",
        125.0 / 41.67,
        167.0 / 41.67
    );

    // §9.6 a 1 ms stall, the two testers
    let (stall_us, every_us) = (1_000u64, 1u64);
    let late = stall_us / every_us;
    println!(
        "§9.6 1 ms = {stall_us} µs; one tick due every {every_us} µs: {late} ticks fall due in the stall"
    );
    println!(
        "§9.6 {late} of 100,000 ticks = {} %",
        late as f64 * 100.0 / 100_000.0
    );
    let slower = 100_000 - rank(100_000, 99.9);
    println!(
        "§9.6 p99.9 has {slower} ticks slower than it; the {slower}th of the stall's ticks waits about {} - {slower} = {} µs",
        stall_us,
        stall_us - slower
    );
    println!(
        "§9.6 the tester that waits: 1 slow tick of 100,000 = {} %",
        100.0 / 100_000.0
    );
    let s = STALL;
    println!(
        "§9.6 measured p99.9: from due {}, from sent {}",
        ns(s[0][2]),
        ns(s[1][2])
    );

    // §9.7 allocating in Rust
    println!(
        "§9.7 p50: naive parse - scan = {} - {} = {} ns",
        l[4][0],
        l[1][0],
        l[4][0] - l[1][0]
    );

    // §9.8 Java: G1 and ZGC
    let (b_g1, b_z) = (JAVA_BYTES[0], JAVA_BYTES[1]);
    println!(
        "§9.8 {b_g1} bytes a tick × 1,000,000 ticks a second = {:.2} GB a second",
        b_g1 * 1e6 / 1e9
    );
    println!("§9.8 ZGC: {b_z} bytes a tick");
    for ms in G1_PAUSE_MS {
        println!(
            "§9.8 a {ms} ms pause: about {:.0} ticks fall due in it, the first waits {}",
            ms * 1000.0 / every_us as f64,
            ns(ms * 1e6)
        );
    }
    let due: f64 = G1_PAUSE_MS.iter().map(|ms| ms * 1000.0).sum();
    println!(
        "§9.8 the three pauses: about {due:.0} ticks of 700,000 = {:.2} %, more than the 0.1 % above p99.9",
        due / 700_000.0 * 100.0
    );
    let (g, z) = (JAVA_G1, JAVA_ZGC);
    println!(
        "§9.8 p99.9: G1 {} against ZGC {}: {}×",
        ns(g[2]),
        ns(z[2]),
        x(g[2], z[2])
    );
    println!("§9.8 max: G1 {} against ZGC {}", ns(g[3]), ns(z[3]));

    // §9.9 the running table
    println!(
        "§9.9 × for the row: p99 every 64 / p99 at once = {:.0}",
        l[0][1] / l[1][1]
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    println!("9.G1 chapter 8's ring played live: p50 {}", ns(l[0][0]));
    println!(
        "9.G2 p99.9 yield {} against spin {}: {}×",
        ns(l[2][2]),
        ns(l[1][2]),
        x(l[2][2], l[1][2])
    );
    println!(
        "9.G3 p99.9 from due {}, from sent {}: only the schedule shows the stall",
        ns(s[0][2]),
        ns(s[1][2])
    );
    println!(
        "9.G4 p99.9 G1 {} against ZGC {}: {}×",
        ns(g[2]),
        ns(z[2]),
        x(g[2], z[2])
    );
    // Your turn 1: a 5 ms pause, one tick every 10 µs
    let (p_us, i_us) = (5_000u64, 10u64);
    println!(
        "9.Y1 a 5 ms pause, a tick every 10 µs: {} ticks wait; the first {p_us} µs, the 100th about {} µs",
        p_us / i_us,
        p_us - 100 * i_us
    );
    // Your turn 2: yield, twice, against spin
    let [y1, y2] = YIELD_P999;
    println!(
        "9.Y2 p99.9 with yield {} and {}: {}× and {}× spin's {}",
        ns(y1),
        ns(y2),
        x(y1, l[1][2]),
        x(y2, l[1][2]),
        ns(l[1][2])
    );
    // quiz: twenty waits, p90
    let mut q: Vec<u64> = (1..=20).collect();
    q[19] = 200;
    println!(
        "ch09-2 twenty waits, p90: rank {} -> {}",
        rank(20, 90.0),
        q[rank(20, 90.0) as usize - 1]
    );
    let (_, w, sl, a, b) = bucket_by_hand(3_000);
    println!("ch09-3 3,000 ns: slices of {w} ns, slice {sl}, from {a} to {b}");
    // the review before Part IV
    println!(
        "P4.R1 message 5,000 in a ring of 1,024: 5000 & 1023 = {}",
        5000 & 1023
    );
    println!(
        "P4.R2 8-byte counters in one 128-byte line: 128 / 8 = {}",
        128 / 8
    );
    let runs = [10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 55.0f64];
    println!(
        "P4.R3 the average of seven runs: {} / 7 = {:.1} ms; the median 10 ms",
        runs.iter().sum::<f64>(),
        runs.iter().sum::<f64>() / 7.0
    );
    let [one, mutex] = OWNER_NS;
    println!(
        "P4.R4 Mutex in turn / one writer = {mutex} / {one} = {}×",
        x(mutex, one)
    );
}
