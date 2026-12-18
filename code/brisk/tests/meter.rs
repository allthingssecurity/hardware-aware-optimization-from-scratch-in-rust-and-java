//! The meter tells the truth: on a loop whose instructions and cycles are
//! known in advance (meter::add_chain: 10 instructions and 8 cycles an
//! iteration), the counts it reports are within a few percent.
//!
//! This is the only test in its binary, on purpose: the counters count the
//! whole process, and cargo runs a binary's tests on parallel threads.

use brisk::meter::{ADD_CHAIN_EXACT, add_chain, availability, measure};

#[test]
fn meter_counts_a_known_loop() {
    brisk::bench::prefer_fast_cores();
    let n = 20_000_000u64;
    let (sum, r) = measure(|| add_chain(n));
    assert_eq!(sum, 8 * n);
    assert!(r.ns > 0, "no time measured");
    // 160 M dependent adds take at least 160 M cycles: over 20 ms below
    // 8 GHz, and well under 10 s on any machine
    assert!(r.ns > 20_000_000 && r.ns < 10_000_000_000, "{r}");
    if availability().is_err() {
        eprintln!("counters unavailable here; checked time only");
        assert!(r.counts.is_none());
        return;
    }
    let i = r.instructions().expect("instructions") as f64 / n as f64;
    let c = r.cycles().expect("cycles") as f64 / n as f64;
    if ADD_CHAIN_EXACT {
        assert!((9.9..10.5).contains(&i), "instructions/iteration {i}");
        assert!((7.8..9.0).contains(&c), "cycles/iteration {c}");
    }
    let ipc = r.ipc().unwrap();
    assert!(ipc > 0.5 && ipc < 8.0, "IPC {ipc}");
    if let Some(p) = r.p_share() {
        assert!((0.0..=1.0).contains(&p), "P-core share {p}");
    }
}
