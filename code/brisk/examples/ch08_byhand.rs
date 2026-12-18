//! Chapter 8's numbers, worked a second time: every sum the chapter does by
//! hand, in the order it does them, each line labelled with its section.
//! The standard library only, never the brisk library, so a mistake in
//! brisk cannot both make a number and confirm it. Running it is optional.
//!
//!   cargo run -q --release --example ch08_byhand               (in code/)
//!   cargo run -q --release --example ch08_byhand -- --answers  (and the
//!                     answers to Guess first, Your turn and the quiz)
//!
//! A line that starts from a measurement names its results file and copies
//! the number in below as a constant (an M4 Pro Mac; yours will differ).

// --- copied from the results files (an M4 Pro Mac; yours will differ) ---
// results/raw/ch08-owner.txt: ns a tick, cycles a tick and cores busy of
// one writer; 4 threads in turn (Mutex, compare-and-swap); 4 threads free
// (Mutex, compare-and-swap)
const OWNER_NS: [f64; 5] = [1.79, 7.29, 4.92, 20.6, 53.7];
const OWNER_CYCLES: [f64; 5] = [5.17, 103.0, 72.7, 227.0, 838.0];
const OWNER_BUSY: [f64; 5] = [1.01, 3.87, 3.83, 2.83, 3.98];
// the same file: the crossed count of the two free runs, and the naive one
const FREE_CROSSED: [u64; 3] = [4982, 22463, 1480];
// results/raw/ch08-replay.txt: ns a tick of the naive replay, chapter 7's
// rings, 4 lanes sharing the ledger (Mutex, compare-and-swap), one owner
// (chapter 7's loop, spin, yield, park)
const REPLAY_NS: [f64; 8] = [179.0, 13.0, 13.9, 13.4, 13.4, 13.2, 13.3, 13.6];
// the same file: cores busy of one owner with spin, yield and park, and
// with chapter 7's loop
const REPLAY_BUSY: [f64; 3] = [3.92, 3.91, 3.82];
const LOOP_BUSY: f64 = 3.91;
// results/raw/ch07-replay.txt and ch04-sorted.txt: chapter 5's one-thread
// scan replay and the pass with a select, ns a tick
const SCAN_NS: f64 = 48.6;
const BOOK_NS: f64 = 1.40;
// results/raw/ch08-wait.txt: ns a round trip and cores busy: spin, yield,
// park back to back, then spin and park with one message every 50 µs
const WAIT_NS: [f64; 5] = [101.0, 100.0, 3353.0, 73.7, 3236.0];
const WAIT_BUSY: [f64; 5] = [2.00, 2.00, 1.05, 1.04, 0.09];
// results/raw/ch08-replay-ecores.txt, run 1 and run 2: the naive replay,
// then one owner with chapter 7's loop, spin, yield, park
const ECORE_RUN1: [f64; 5] = [1028.0, 100.0, 137.0, 86.2, 117.0];
const ECORE_RUN2: [f64; 5] = [1122.0, 101.0, 95.9, 103.0, 87.6];
// results/raw/ch08-wait-ecores.txt: spin and park with one message every
// 50 µs, ns a round trip and cores busy
const ECORE_WAIT_NS: [f64; 2] = [34833.0, 32881.0];
const ECORE_WAIT_BUSY: [f64; 2] = [0.89, 0.02];
// results/raw/ch08-java-wait.txt: spin and park back to back, and yield
const JAVA_WAIT_NS: [f64; 2] = [102.0, 5686.0];
const JAVA_YIELD_NS: f64 = 185.0;
// results/raw/ch08-java-owner.txt: one writer; synchronized in turn;
// compareAndSet free
const JAVA_OWNER_NS: [f64; 3] = [2.78, 6.88, 110.0];
// results/raw/ch08-java-replay.txt: naive, his rings, his owner replay
// (yield); results/raw/ch07-table.txt: his split, row 6
const JAVA_REPLAY_NS: [f64; 3] = [210.0, 32.0, 26.1];
const JAVA_SPLIT_ROW: f64 = 21.9;
// --- end of the copied numbers ---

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

    // §8.1 sequences and the gate
    let gate = [6u64, 4].into_iter().min().unwrap();
    println!("§8.1 the gate: the slowest of the readers, min(6, 4) = {gate}");
    println!(
        "§8.1 8 slots: the parser may write up to message {gate} + 8 - 1 = {}",
        gate + 8 - 1
    );

    // §8.2 compare-and-swap on a book packed in one u64
    let book = 1000u64 << 32 | 1002;
    println!(
        "§8.2 2^32 = {}; × 1000 = {}; + 1002 = {}",
        1u64 << 32,
        1000u64 << 32,
        (1000u64 << 32) + 1002
    );
    println!("§8.2 bid 1000, ask 1002: 1000 × 2^32 + 1002 = {book}");
    let new = 1001u64 << 32 | (book & 0xffff_ffff);
    println!("§8.2 a new bid of 1001: 1001 × 2^32 + 1002 = {new}");

    // §8.3 one writer against four threads sharing the ledger
    let [one, mutex, cas, mfree, cfree] = OWNER_NS;
    for (name, t) in [
        ("Mutex in turn", mutex),
        ("compare-and-swap in turn", cas),
        ("Mutex free", mfree),
        ("compare-and-swap free", cfree),
    ] {
        println!("§8.3 {name} / one writer = {t} / {one} = {}×", x(t, one));
    }
    let c = OWNER_CYCLES;
    println!(
        "§8.3 cycles a tick: Mutex in turn {} / {} = {}×",
        c[1],
        c[0],
        x(c[1], c[0])
    );
    println!(
        "§8.3 cycles a tick: compare-and-swap free {} / {} = {}×",
        c[4],
        c[0],
        x(c[4], c[0])
    );
    println!(
        "§8.3 cores busy: one writer {}, in turn {} and {}",
        OWNER_BUSY[0], OWNER_BUSY[1], OWNER_BUSY[2]
    );
    let [m, cc, naive] = FREE_CROSSED;
    println!(
        "§8.3 crossed with no turn: {m} / {naive} = {}×, {cc} / {naive} = {}×",
        x(m as f64, naive as f64),
        x(cc as f64, naive as f64)
    );

    // §8.4 brisk: one owner for the book
    let r = REPLAY_NS;
    println!(
        "§8.4 the trades kept by their lane: 19,814 / 100,000 = {:.1} %",
        100.0 * 19_814.0 / 100_000.0
    );
    println!(
        "§8.4 one owner (chapter 7's loop) / rings = {} / {} = {}×",
        r[4],
        r[1],
        x(r[4], r[1])
    );
    println!(
        "§8.4 4 lanes, compare-and-swap / one owner (chapter 7's loop) = {} / {} = {}×",
        r[3],
        r[4],
        x(r[3], r[4])
    );
    println!(
        "§8.4 4 lanes, Mutex / rings = {} / {} = {}×",
        r[2],
        r[1],
        x(r[2], r[1])
    );
    println!(
        "§8.4 the book's share of a tick on one core: {BOOK_NS} / {SCAN_NS} \
         = {:.1} %",
        100.0 * BOOK_NS / SCAN_NS
    );
    println!(
        "§8.4 core time a tick, the four cores together: {} ns × {LOOP_BUSY} cores = {:.0} ns",
        r[4],
        r[4] * LOOP_BUSY
    );

    // §8.5 what a waiting thread does
    let w = WAIT_NS;
    let b = WAIT_BUSY;
    println!(
        "§8.5 park / spin, back to back = {} / {} = {}×",
        w[2],
        w[0],
        x(w[2], w[0])
    );
    println!("§8.5 one message every 50 µs = 1,000,000 / 50 = 20,000 a second");
    println!(
        "§8.5 one every 50 µs: park / spin = {} / {} = {}×",
        w[4],
        w[3],
        x(w[4], w[3])
    );
    println!(
        "§8.5 one every 50 µs: cores busy, spin / park = {} / {} = {}×",
        b[3],
        b[4],
        x(b[3], b[4])
    );
    println!(
        "§8.5 the replay's cores busy: spin {}, yield {}, park {}",
        REPLAY_BUSY[0], REPLAY_BUSY[1], REPLAY_BUSY[2]
    );
    println!(
        "§8.5 the replay: park / yield = {} / {} = {}×",
        r[7],
        r[6],
        x(r[7], r[6])
    );

    // §8.6 on the E cores
    let (e1, e2) = (ECORE_RUN1, ECORE_RUN2);
    println!(
        "§8.6 naive replay, E / P cores = {} / {} = {}×",
        e1[0],
        r[0],
        x(e1[0], r[0])
    );
    for (run, e) in [(1, e1), (2, e2)] {
        let names = ["chapter 7's loop", "spin", "yield", "park"];
        let (mut best, mut worst) = (1, 1);
        for k in 1..5 {
            if e[k] < e[best] {
                best = k;
            }
            if e[k] > e[worst] {
                worst = k;
            }
        }
        println!(
            "§8.6 E cores, run {run}: fastest {} ({}), slowest {} ({}), \
             {}× apart",
            names[best - 1],
            e[best],
            names[worst - 1],
            e[worst],
            x(e[worst], e[best])
        );
    }
    let [es, ep] = ECORE_WAIT_NS;
    let [bs, bp] = ECORE_WAIT_BUSY;
    println!(
        "§8.6 E cores, one every 50 µs: spin / park = {es} / {ep} = {}×",
        x(es, ep)
    );
    println!(
        "§8.6 E cores, one every 50 µs: cores busy {bs} / {bp} = {}×",
        x(bs, bp)
    );

    // §8.7 the same in Java
    let jw = JAVA_WAIT_NS;
    println!(
        "§8.7 Java park / spin, back to back = {} / {} = {}×",
        jw[1],
        jw[0],
        x(jw[1], jw[0])
    );
    println!(
        "§8.7 Java yield / spin, back to back = {JAVA_YIELD_NS} / {} = {}×",
        jw[0],
        x(JAVA_YIELD_NS, jw[0])
    );
    let jo = JAVA_OWNER_NS;
    println!(
        "§8.7 Java synchronized in turn / one writer = {} / {} = {}×",
        jo[1],
        jo[0],
        x(jo[1], jo[0])
    );
    println!(
        "§8.7 Java compareAndSet free / one writer = {} / {} = {}×",
        jo[2],
        jo[0],
        x(jo[2], jo[0])
    );
    let j = JAVA_REPLAY_NS;
    println!(
        "§8.7 Java rings / one owner = {} / {} = {}×",
        j[1],
        j[2],
        x(j[1], j[2])
    );
    println!(
        "§8.7 Java one owner / row 6's split = {} / {JAVA_SPLIT_ROW} = {}×",
        j[2],
        x(j[2], JAVA_SPLIT_ROW)
    );

    // §8.8 the running table
    println!(
        "§8.8 Rust × naive = {} / {} = {:.1}",
        r[0],
        r[6],
        r[0] / r[6]
    );
    println!(
        "§8.8 Java × naive = {} / {} = {:.1}",
        j[0],
        j[2],
        j[0] / j[2]
    );

    if !answers {
        return;
    }
    println!("-- answers --");
    println!(
        "8.G1 one writer {one} ns a tick; Mutex in turn {mutex}, {}× slower; \
         free {mfree}, {}× slower and a different answer",
        x(mutex, one),
        x(mfree, one)
    );
    println!(
        "8.G2 one owner (chapter 7's loop) {} against the rings' {}: {}×, no faster; with yield {}: {}×",
        r[4],
        r[1],
        x(r[4], r[1]),
        r[6],
        x(r[6], r[1])
    );
    println!(
        "8.G2 sharing in turn: compare-and-swap {} / one owner {} = {}×; Mutex {} / rings {} = {}×",
        r[3],
        r[4],
        x(r[3], r[4]),
        r[2],
        r[1],
        x(r[2], r[1])
    );
    println!(
        "8.G3 park {} ns against spin {}, back to back: {}×; spin, one \
         every 50 µs: {} cores busy",
        w[2],
        w[0],
        x(w[2], w[0]),
        b[3]
    );
    // Your turn 1: readers at 12, 9 and 15, a ring of 4 slots
    let g = [12u64, 9, 11].into_iter().min().unwrap();
    println!(
        "8.Y1 the gate: min(12, 9, 11) = {g}; 4 slots: up to message {g} + 4 \
         - 1 = {}",
        g + 4 - 1
    );
    println!(
        "8.Y1 the second reader, gated by the first's 12: up to message 11"
    );
    println!(
        "ch08-1 min(6, 4) = 4; 4 + 8 - 1 = {}",
        [6u64, 4].into_iter().min().unwrap() + 8 - 1
    );
    println!("ch08-5 {} / {} = {:.0}", c[4], c[0], c[4] / c[0]);
    println!("ch08-6 {} - {} = {:.2} cores", b[3], b[4], b[3] - b[4]);
}
