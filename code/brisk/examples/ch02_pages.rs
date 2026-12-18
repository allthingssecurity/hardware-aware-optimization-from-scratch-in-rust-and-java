//! The TLB's staircase: the same number of nodes, one per 128-byte line,
//! either packed into neighbouring lines (128 to a 16 KiB page) or spread
//! one to a page. Both walks touch the same lines; only the pages differ.
//!
//!   cargo run -q --release --example ch02_pages        (in code/)
use brisk::bench::Bench;
use brisk::memory::Walk;

fn main() {
    let page = brisk::sys::page_size();
    println!("page size: {page} bytes");
    let bench = Bench::from_env();
    for pages in [16, 64, 128, 160, 192, 256, 1024, 2048, 3072, 4096, 8192] {
        let steps: u64 = 4 << 20;
        for spread in [false, true] {
            let mut w = Walk::pages(pages, page, spread, "fennick");
            w.touch();
            let name = format!(
                "{pages} pages {}",
                if spread { "spread" } else { "packed" }
            );
            let r = bench.run_unflagged(&name, steps, || w.chase(steps));
            println!("{r}");
        }
    }
}
