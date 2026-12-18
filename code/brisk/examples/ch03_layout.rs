//! Chapter 3, layout: how many bytes a value takes, and where each field
//! sits inside it, as the compiler laid them out.
//!
//!   cargo run -q --release --example ch03_layout      (in code/)
//!
//! `size_of` is a value's size in bytes, `align_of` the number its address
//! must be a multiple of, `offset_of!` where a field starts. The same three
//! fields in the order written (`#[repr(C)]`) and in the order Rust picks.

use brisk::ticks::Tick;
use std::mem::{align_of, offset_of, size_of};

/// Three fields in the order written: C's rule, field by field.
#[repr(C)]
#[allow(dead_code)]
struct QuoteC {
    side: u8,
    price: u64,
    qty: u32,
}

/// The same three fields; Rust may put them in any order.
#[allow(dead_code)]
struct Quote {
    side: u8,
    price: u64,
    qty: u32,
}

fn main() {
    for (name, size, align) in [
        ("u8", size_of::<u8>(), align_of::<u8>()),
        ("u32", size_of::<u32>(), align_of::<u32>()),
        ("u64", size_of::<u64>(), align_of::<u64>()),
        ("Box<u64>", size_of::<Box<u64>>(), align_of::<Box<u64>>()),
        ("String", size_of::<String>(), align_of::<String>()),
    ] {
        println!("{name:<9} size {size:>2} bytes, align {align}");
    }
    println!(
        "QuoteC  (repr(C)): size {} bytes; side at {}, price at {}, qty at {}",
        size_of::<QuoteC>(),
        offset_of!(QuoteC, side),
        offset_of!(QuoteC, price),
        offset_of!(QuoteC, qty)
    );
    println!(
        "Quote   (Rust):    size {} bytes; side at {}, price at {}, qty at {}",
        size_of::<Quote>(),
        offset_of!(Quote, side),
        offset_of!(Quote, price),
        offset_of!(Quote, qty)
    );
    println!(
        "brisk's Tick:      size {} bytes; ts_ns at {}, seq at {}, price at {}, \
         qty at {}, sym at {}, side at {}",
        size_of::<Tick>(),
        offset_of!(Tick, ts_ns),
        offset_of!(Tick, seq),
        offset_of!(Tick, price),
        offset_of!(Tick, qty),
        offset_of!(Tick, sym),
        offset_of!(Tick, side)
    );
}
