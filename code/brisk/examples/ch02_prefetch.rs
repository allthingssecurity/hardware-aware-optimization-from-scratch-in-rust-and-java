//! The runner who reads ahead: the same chase over 256 MiB, the same nodes
//! and the same code, visited in address order and in a shuffled order.
//!
//!   cargo run -q --release --example ch02_prefetch     (in code/)
use brisk::bench::Bench;
use brisk::memory::{Order, Walk};

fn main() {
    let steps: u64 = 2 << 20;
    let bench = Bench::from_env();
    for (name, order) in
        [("in order", Order::InOrder), ("random", Order::Random)]
    {
        let mut w = Walk::lines(256 << 20, order, "fennick");
        w.touch();
        let r = bench.run_unflagged(
            &format!("chase 256 MiB {name}"),
            steps,
            || w.chase(steps),
        );
        println!("{r}");
    }
}
