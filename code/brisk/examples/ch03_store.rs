//! Chapter 3, the store's two shapes: the replay's pass over the ticks,
//! and a question about one field (the day's volume), from an array of
//! structs and from a struct of arrays.
//!
//!   cargo run -q --release --example ch03_store      (in code/)
//!
//! The ticks come straight from the generator (no text to parse), so only
//! the pass is timed: the book's day of 100,000 ticks, and a busy day of
//! 2,796,202 (the ticks `brisk gen --size 64M` writes).

use brisk::bench::{Bench, black_box};
use brisk::meter::group;
use brisk::store::{Store, replay_aos, replay_soa};
use brisk::ticks::{Day, SEED, Side, Tick};

/// The day's volume: every tick's quantity, added up.
#[inline(never)]
fn volume_aos(ticks: &[Tick]) -> u64 {
    ticks.iter().map(|t| t.qty as u64).sum()
}

/// The same, from the quantity array alone.
#[inline(never)]
fn volume_soa(store: &Store) -> u64 {
    store.hot.qty.iter().map(|&q| q as u64).sum()
}

/// The bytes of one tick's hot fields: sym, side, price and qty.
const HOT: usize = size_of::<u8>() + size_of::<Side>() + 2 * size_of::<u32>();

fn main() {
    let b = Bench::from_env();
    for n in [100_000u32, 2_796_202] {
        let aos: Vec<Tick> = Day::new(SEED, n).collect();
        let mut soa = Store::default();
        for t in &aos {
            soa.push(t);
        }
        let ops = n as u64;
        let (a, s) = (replay_aos(&aos), replay_soa(&soa));
        println!(
            "{} ticks: array of structs {} bytes, hot arrays {} bytes, \
             same answer: {}",
            group(ops),
            group(ops * size_of::<Tick>() as u64),
            group(ops * HOT as u64),
            if a == s { "yes" } else { "NO" }
        );
        let day = group(ops);
        let run = |name: &str, f: &mut dyn FnMut() -> u64| {
            println!("{}", b.run_unflagged(&format!("{name}, {day}"), ops, f));
        };
        run("pass, aos", &mut || replay_aos(black_box(&aos)).ticks);
        run("pass, soa", &mut || replay_soa(black_box(&soa)).ticks);
        run("volume, aos", &mut || volume_aos(black_box(&aos)));
        run("volume, soa", &mut || volume_soa(black_box(&soa)));
        println!("volume {}", volume_aos(&aos));
    }
}
