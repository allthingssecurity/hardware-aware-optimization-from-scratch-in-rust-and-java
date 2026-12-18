//! Chapter 4: one `if` over a million numbers from 0 to 255, "add up the
//! ones that are at least 128", on numbers sorted, shuffled and repeating
//! a pattern; with the branch kept, with a select instead, and as the
//! compiler chooses.
//!
//!   cargo run -q --release --example ch04_branch           (in code/)
//!   cargo run -q --release --example ch04_branch -- 192    (another limit)
//!
//! The numbers come from brisk's generator and the seed word, so every
//! reader adds up the same ones; each loop is in `brisk/src/branch.rs`.

use brisk::bench::{Bench, black_box};
use brisk::branch::{kept_sum, plain_sum, select_sum};
use brisk::meter::group;
use brisk::ticks::{Rng, SEED};

const N: usize = 1 << 20;

fn main() {
    let limit: u32 = match std::env::args().nth(1) {
        None => 128,
        Some(a) => match a.parse() {
            Ok(n) if n <= 256 => n,
            _ => {
                eprintln!("ch04_branch: the limit is a number from 0 to 256");
                std::process::exit(2);
            }
        },
    };
    let mut rng = Rng::from_seed(SEED);
    let random: Vec<u32> = (0..N).map(|_| rng.below(256) as u32).collect();
    let mut sorted = random.clone();
    sorted.sort_unstable();
    // the first `p` shuffled numbers, again and again
    let repeat = |p: usize| (0..N).map(|i| random[i % p]).collect::<Vec<u32>>();
    let big = random.iter().filter(|&&x| x >= limit).count();
    let sum = kept_sum(&random, limit);
    let same = [kept_sum, select_sum, plain_sum]
        .iter()
        .all(|f| f(&random, limit) == sum && f(&sorted, limit) == sum);
    println!(
        "{} numbers from 0 to 255, {} of them at least {limit}, sum {sum}, \
         the same from every loop: {}",
        group(N as u64),
        group(big as u64),
        if same { "yes" } else { "NO" }
    );
    let b = Bench::from_env();
    let n = N as u64;
    type Sum = fn(&[u32], u32) -> u64;
    let run = |name: &str, f: Sum, v: &[u32]| {
        let r = b.run_unflagged(name, n, || f(black_box(v), black_box(limit)));
        println!("{r}");
    };
    run("branch, sorted", kept_sum, &sorted);
    run("branch, shuffled", kept_sum, &random);
    for p in [16, 256, 4096, 65536] {
        run(&format!("branch, a pattern of {p}"), kept_sum, &repeat(p));
    }
    run("select, sorted", select_sum, &sorted);
    run("select, shuffled", select_sum, &random);
    run("plain if, sorted", plain_sum, &sorted);
    run("plain if, shuffled", plain_sum, &random);
}
