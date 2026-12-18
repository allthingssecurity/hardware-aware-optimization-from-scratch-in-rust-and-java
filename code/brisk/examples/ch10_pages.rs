//! Chapter 10: chapter 2's TLB staircase on Linux, with and without huge
//! pages. The same number of nodes, one per 128-byte line, packed into
//! neighbouring lines, or spread one to a 4 KiB page; the spread walk's
//! memory asked for 4 KiB pages only, then for 2 MiB pages (Linux's
//! transparent huge pages, asked for with madvise before the memory is
//! first written). Every walk is made before any is timed, so each gets
//! memory fresh from the system, never written before (about 260 MiB in
//! all). Linux only: on a Mac, chapter 2's ch02_pages is the staircase.
//!
//!   cargo run -q --release --example ch10_pages        (in code/)
use brisk::bench::Bench;
use brisk::memory::Walk;
use brisk::sys::{huge_page_bytes, page_size};

fn main() {
    let page = page_size();
    println!("page size: {page} bytes");
    let Ok(thp) =
        std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/enabled")
    else {
        println!("no transparent huge pages here: see ch02_pages");
        return;
    };
    println!("transparent huge pages: {}", thp.trim());
    let sizes = [16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];
    // (name, walk, KiB of it in huge pages)
    let mut walks = Vec::new();
    for pages in sizes {
        let mut w = Walk::pages(pages, page, false, "fennick");
        w.touch();
        walks.push((format!("{pages} pages packed"), w, None));
        for huge in [false, true] {
            let before = huge_page_bytes().unwrap_or(0);
            let mut w = Walk::pages_huge(pages, page, huge, "fennick");
            w.touch();
            let got = huge_page_bytes().unwrap_or(0).saturating_sub(before);
            let kind = if huge { "huge pages" } else { "4 KiB pages" };
            walks.push((format!("{pages} pages spread, {kind}"), w, Some(got)));
        }
    }
    let bench = Bench::from_env();
    let steps: u64 = 4 << 20;
    for (name, w, got) in &walks {
        println!("{}", bench.run_unflagged(name, steps, || w.chase(steps)));
        if let Some(b) = got {
            println!("  in huge pages: {} KiB", b / 1024);
        }
    }
}
