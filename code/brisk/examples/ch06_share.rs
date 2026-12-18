//! Chapter 6: threads that each add 1 to a counter of their own, again and
//! again, with the counters a given number of bytes apart. One operation
//! is one add by every thread; the cycles and instructions are the whole
//! program's, all its threads together.
//!
//!   cargo run -q --release --example ch06_share           (in code/)
//!   cargo run -q --release --example ch06_share -- 4 96   (4 threads, 96 B,
//!                                     and every run's time in order)

use brisk::bench::{Bench, black_box};
use brisk::meter::group;
use brisk::share::count_apart;

fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let n = 5_000_000u64;
    // (threads, bytes apart): one thread alone, then two and four threads
    // with their counters closer and further apart, and one counter shared
    let one = matches!(args[..], [_, _]);
    let runs: Vec<(usize, usize)> = match args[..] {
        [t, gap]
            if (1..=8).contains(&t) && gap.is_multiple_of(8) && gap <= 256 =>
        {
            vec![(t, gap)]
        }
        _ => vec![
            (1, 0),
            (2, 0),
            (2, 8),
            (2, 64),
            (2, 128),
            (2, 256),
            (4, 8),
            (4, 64),
            (4, 128),
            (4, 256),
        ],
    };
    // one untimed second of adding first: the program starts on whichever
    // core macOS chose, at whatever clock it had
    black_box(count_apart(1, 0, 200_000_000));
    let b = Bench::from_env();
    for (threads, gap) in runs {
        let name = match (threads, gap) {
            (1, _) => "1 thread alone".to_string(),
            (t, 0) => format!("{t} threads, one counter"),
            (t, g) => format!("{t} threads, {g} bytes apart"),
        };
        let mut total = 0;
        let r = b.run_unflagged(&name, n, || {
            total = count_apart(threads, gap, black_box(n));
            total
        });
        assert_eq!(total, threads as u64 * n, "an add was lost");
        println!("{r}");
        if one {
            let each: Vec<String> = r
                .runs
                .iter()
                .map(|x| format!("{:.2}", x.ns as f64 / n as f64))
                .collect();
            println!("runs in order, ns per add: {}", each.join(" "));
        }
    }
    println!("each thread added {} times; no add was lost", group(n));
}
