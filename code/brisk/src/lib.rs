//! brisk: Fennick & Rowe's overnight tick replay, made fast one hardware
//! idea at a time.
//!
//! The library the book "Hardware-Aware Optimization from Scratch in Rust
//! and Java" builds, one chapter at a time. The scaffold holds the tools
//! every chapter measures with and the input every chapter replays:
//!
//! - `meter`: wall time, instructions, cycles and IPC around a piece of
//!   work (proc_pid_rusage on macOS, perf_event_open on Linux);
//! - `bench`: warm-up, 7 timed runs, the median and the spread, the fast
//!   cores asked for, runs off the P cores flagged;
//! - `ticks`: the synthetic trading day (seed "fennick") and its two file
//!   formats;
//! - `replay`: the naive pipeline (reader, parser, book, stats) that
//!   chapter 1 times;
//! - `memory` (chapter 2): walks through memory that time one load: the
//!   pointer chase, a strided sum, one node per page;
//! - `store`: the day held in memory with no heap object a tick, as an
//!   array of structs or a struct of arrays (chapter 3);
//! - `branch`: one `if` kept as a branch or made a select, and the parser
//!   with lookups instead of searches (chapter 4);
//! - `simd` (chapter 5): sums with one running total and with several,
//!   NEON's four-lane adds, and the scan that finds the day's commas and
//!   line ends sixteen bytes at a time;
//! - `share` (chapter 6): counters several threads add to, side by side
//!   or 128 bytes apart, and the replay's parse split across threads;
//! - `ring` (chapter 7): a ring of slots between one producer thread and
//!   one consumer thread, its counters published with release and read
//!   with acquire;
//! - `pipe` (chapter 7): the replay with its threads joined by rings;
//! - `seq` (chapter 8): sequences, each written by one stage and read by
//!   the others, and the wait strategies (spin, yield, park);
//! - `owner` (chapter 8): the ledger shared by several threads (a `Mutex`
//!   or compare-and-swap) against one owner, and the replay with one
//!   owner for the book;
//! - `quiz`: the offline tutor (`brisk quiz chNN`);
//! - `sys`: the C functions above, declared by hand (and, from chapter 8,
//!   `getrusage` for the CPU time behind "cores busy").
//!
//! Each chapter adds its own modules here. It is learning code: measured,
//! tested, and not hardened for production.

#![deny(unsafe_op_in_unsafe_fn)]
#![warn(clippy::undocumented_unsafe_blocks)]

pub mod bench;
pub mod branch;
pub mod latency;
pub mod live;
pub mod memory;
pub mod meter;
pub mod owner;
pub mod pipe;
pub mod quiz;
pub mod replay;
pub mod ring;
pub mod seq;
pub mod share;
pub mod simd;
pub mod store;
pub mod sys;
pub mod ticks;

/// The version `brisk --version` prints: 0.N.0 at tag chNN.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
