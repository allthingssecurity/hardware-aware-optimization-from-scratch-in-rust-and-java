# Hardware-Aware Optimization from Scratch in Rust and Java — the code

This is the code for the book **[Hardware-Aware Optimization from Scratch in Rust and Java: Caches, Branches, SIMD and
Lock-Free Queues](https://leanpub.com/hardwareawareoptimization)**. The book is set in London. Fennick & Rowe, a small trading firm, replays each day's price ticks
overnight to check its trading rules, and the replay has become too slow. Hannah, a junior
engineer, rebuilds it in Rust; Tom, the firm's senior Java developer, ports each step to Java and says "the JIT will
sort it out"; Margaret, Hannah's aunt, designed processors for thirty years and explains the hardware at her kitchen
table. Every chapter finds one reason the replay is slow, explains it from the hardware up, fixes it and measures the
difference, in Rust first and then in Java. Every faster version prints the same fingerprint of the answer as the
first: the digest `a66bc139e9923bdb`.

The program the book builds is **brisk**: Fennick & Rowe's tick replay (reader, parser, order book, statistics),
written from scratch with Rust's standard library and no crates, with a meter that counts instructions and cycles, a
bench that reports the median of 7 runs after a warm-up, and, from chapter 7, a ring buffer between threads. Beside
it, `java/` holds Tom's ports, one file per program, each run with `java File.java`.

The ten chapters cover:

1. **The slow replay:** one timed run is one sample (173 to 186 ns a tick on the P cores, 697 on an E core); the
   meter, with instructions, cycles and IPC from `proc_pid_rusage`; a loop the JIT removed; the naive replay at
   178 ns a tick in Rust and 190 in Java.
2. **How far away is memory?:** a pointer chase draws the latency staircase (about 4 cycles from L1, 27 from L2, over
   500 from DRAM on an M4 Pro Mac); cache lines of 64 and 128 bytes, the prefetcher, pages and the TLB.
3. **Where your objects live:** `Vec<Box<u64>>` against `Vec<u64>`, Java's `Long` at 24 bytes and 16 with compact
   object headers, escape analysis, and a store of hot and cold arrays: 2.4 times the naive replay in both languages.
4. **Guessing branches:** one `if` ran 10.5 times as many cycles on shuffled data as on sorted; a wrong guess costs
   19.4 cycles on an M4 Pro; a conditional select picks with no jump.
5. **Many numbers at once:** dependency chains and several running totals, NEON through `std::arch` (four vector
   totals 12.3 times the plain loop), the `f32` sum that stops at 2^26, Java's Vector API, and a scan that finds the
   day's commas sixteen bytes at a time.
6. **Two cores, one line:** false sharing (two threads 4.1 times slower per add, four threads 14 times), padding to
   128 bytes in Rust and `@Contended` in Java; the parse on four threads at 14.5 ns a tick.
7. **A ring between two threads:** acquire and release on Arm, and a single-producer single-consumer ring built in
   steps, from 46.2 ns a message to 0.911, 5.0 times faster than `sync_channel`; Tom's batched ring 59 times
   `ArrayBlockingQueue`.
8. **The single writer:** sequences and gates, one owner for shared state, and the cost of each wait strategy (spin,
   yield and park), in Rust and in Java.
9. **Latency, not just throughput:** percentiles and a histogram, a batch that never waits for what has not arrived
   (p99 from 63.49 µs to 167 ns), coordinated omission, and G1's pauses against ZGC.
10. **The full replay, on two machines:** every technique in one program, then the same replay on an x86 Linux
    server: hardware threads, 64-byte lines, AVX2 behind a run-time check, 4 KiB and huge pages, `perf stat`, CPUs
    set aside from the kernel's timer (p99.9 from 7.93 µs to 415 ns), and x86's memory order.

## How the code is laid out

- `code/brisk`: the library and the `brisk` command, std-only Rust, with `examples/` (each chapter's small programs,
  and `chNN_byhand.rs`, every number the chapter works out by hand, worked again with the standard library only) and
  `tests/`.
- `code/chNN-*`: one folder per chapter, each with:
  - a README listing the chapter's runs as numbered steps;
  - `run.sh`, which rebuilds brisk, repeats the chapter's runs and checks the results.
- `java/`: Tom's programs, one file each, for `java File.java`; `Bench.java` is the harness they share.
- `code/quiz`: each chapter's questions for `brisk quiz chNN`, an offline quiz in your own terminal, with hints; no
  AI needed.
- `code/lab`: the settings and helpers the chapters' `run.sh` files share.
- `code/tools`: `brisk-check.sh` (format, warnings, clippy, tests, no crate but brisk, the question banks, and every
  Java file compiling with JDK 25) and the chapter checkers.
- `results/raw/`: the outputs the book quotes, from the Mac, the Linux check's runs (`chNN-linux-check.txt`), the x86
  server's runs (`ch10-x86-*.txt`), and each chapter's notes on what surprised us (`warstories-chNN.md`).

## Tags

Each chapter's code is a git tag, `ch01` to `ch10`. `git checkout chNN` gives brisk and the Java programs as that
chapter leaves them.

## Getting started

You need a terminal, git, a C linker, Rust and a JDK. The linker comes with the build tools:
- on macOS, the Command Line Tools (`xcode-select --install`);
- on Debian or Ubuntu, `sudo apt install build-essential git curl`; on Fedora, `sudo dnf install gcc git curl`.

Install Rust through rustup (https://rustup.rs). `code/rust-toolchain.toml` names Rust 1.100.1, and rustup fetches
it the first time you run `cargo` in `code/`. Install JDK 25: the book uses Eclipse Temurin
(https://adoptium.net/temurin/releases/?version=25), and any JDK 25 works. Then open a new terminal and run:

```
git clone https://github.com/allthingssecurity/hardware-aware-optimization-from-scratch-in-rust-and-java hw-aware
cd hw-aware
git checkout ch01
cd code
cargo run -q --release -- meter
cd ..
java java/FirstLoop.java
```

`brisk meter` checks itself on a loop whose cost is known in advance: about 10 instructions and 8 cycles an
iteration. The book's "Before you start" chapter walks through each step, with what it printed on the author's Mac.
Everything runs on the CPU of your own machine: no GPU and no paid service.

## Mac and Linux

The book runs on a Mac with Apple silicon and on Linux, arm64 or x86-64. On a Mac, brisk reads instructions and
cycles through `proc_pid_rusage`, which needs no root; on Linux, through the kernel's performance counters. A Linux
virtual machine runs every command but cannot read the counters; for counts, use the Mac itself or a Linux machine
that runs directly on its hardware.

## What it was run on

- **The Mac:** an Apple M4 Pro (12 cores: 8 performance and 4 efficiency, 48 GiB) with macOS 27.2.1, Rust 1.100.1
  and Temurin 25.0.5.1. Every chapter was written and run there.
- **Linux:** Ubuntu 26.04 LTS (arm64, kernel 7.0.0-28) in a local virtual machine on that Mac, with 4 CPUs and
  3 GiB, and no counters. Every chapter's checks were run there at its tag; those runs are in
  `results/raw/chNN-linux-check.txt`.
- **x86:** chapter 10's x86 results came from a cloud virtual machine, a Google Cloud c4-standard-4 (Intel Xeon
  Platinum 8581C, Emerald Rapids, 2 cores and 4 hardware threads, 14 GiB) with Ubuntu 26.04.1 LTS, Rust 1.100.1 and
  Temurin 25.0.5.1; they are in `results/raw/ch10-x86-*.txt`.

Times come from those machines, with other programs running; yours will differ. The digest every version of the
replay prints came out the same on the Mac and on the x86 server.

brisk is learning code. It is not audited and not hardened, and it is not a trading system.

## Trademarks

Apple, Mac, macOS and Apple silicon are trademarks of Apple Inc., registered in the United States and other
countries. Arm and NEON are registered trademarks or trademarks of Arm Limited (or its subsidiaries). Intel, Xeon and
AVX are trademarks of Intel Corporation or its subsidiaries. Oracle and Java are registered trademarks of Oracle
and/or its affiliates; OpenJDK is a trademark of Oracle America, Inc. Eclipse Temurin and Adoptium are trademarks of
the Eclipse Foundation. Linux is the registered trademark of Linus Torvalds in the United States and other countries.
Ubuntu is a registered trademark of Canonical Ltd. Google Cloud is a trademark of Google LLC. Rust is a trademark of
the Rust Foundation. GitHub is a trademark of GitHub, Inc. LMAX Disruptor is the name of LMAX's open-source library.
Other product names are trademarks of their owners. This book and brisk are not affiliated with, sponsored by or
endorsed by any of the companies, foundations or projects named here. Where the book says that one machine or one
language ran faster, that is a measured result on that machine and that workload, not a claim about the product.

Fennick & Rowe and every person in the story are invented.

## License

MIT; see `LICENSE`.
