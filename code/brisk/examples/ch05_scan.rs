//! Chapter 5: every comma and line end of the book's day, found three
//! ways: one byte at a time, eight bytes in a u64, sixteen in a NEON
//! register. The day is made in memory by brisk's generator.
//!
//!   cargo run -q --release --example ch05_scan      (in code/)

use brisk::bench::{Bench, black_box};
use brisk::meter::group;
use brisk::simd::{seps_bytes, seps_neon, seps_words};
use brisk::ticks::{Format, SEED, write_day};

fn main() {
    let ticks = 100_000u32;
    let mut day = Vec::new();
    write_day(&mut day, SEED, ticks, Format::Text).expect("a day in memory");
    type Scan = fn(&[u8], &mut Vec<u32>);
    let scans: [(&str, Scan); 3] = [
        ("one byte at a time", seps_bytes),
        ("8 bytes in a u64", seps_words),
        ("16 bytes, NEON", seps_neon),
    ];
    let mut want = Vec::new();
    seps_bytes(&day, &mut want);
    let same = scans.iter().all(|(_, f)| {
        let mut v = Vec::new();
        f(&day, &mut v);
        v == want
    });
    println!(
        "{} ticks, {} bytes: {} commas and line ends, the same from every \
         scan: {}",
        group(ticks as u64),
        group(day.len() as u64),
        group(want.len() as u64),
        if same { "yes" } else { "NO" }
    );
    let b = Bench::from_env();
    let mut out = Vec::with_capacity(want.len());
    for (name, f) in scans {
        let r = b.run_unflagged(name, ticks as u64, || {
            f(black_box(&day), &mut out);
            out.len()
        });
        println!("{r}");
    }
}
