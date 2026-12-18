# Chapter 2: How far away is memory?

What this folder holds:

- `run.sh`: every run chapter 2 quotes, each into `results/raw/ch02-*.txt` under a header (the machine, Rust, the JDK,
  the seed, the input), then the checks: the fixed facts exactly (the 8-node walk's order, the sizes of both days, the
  digest `a66bc139e9923bdb` from both readers, about five instructions a chase step on arm64, 5.00 to 5.05, since a busy
  Mac adds a little to the count), the shapes with room to spare (DRAM at least 50 times L1 in the chase, a shuffled
  walk at least 6 times one in address order, stride 128 at least 1.8 times stride 64 from DRAM, one node a page at
  least 2 times the packed walk at 256 pages, the in-place reader at least 5 % fewer instructions and not slower, the
  big day within a quarter of the small day per tick). It warns when a run was flagged off the P cores or ran at under
  three quarters of the clock. For verifiers: the chapter never asks a reader to run it. About 2 minutes on an M4 Pro
  Mac; it makes a 70 MB tick file in `code/lab/out/ch02/` and deletes it at the end.

The programs it runs are elsewhere: the walks in brisk's new module (`code/brisk/src/memory.rs`), one example for
each effect (`code/brisk/examples/ch02_chase.rs`, `ch02_lines.rs`, `ch02_prefetch.rs`, `ch02_pages.rs`), the
by-hand numbers (`code/brisk/examples/ch02_byhand.rs`), the in-place reader (`replay_in_place` in
`code/brisk/src/replay.rs`, `brisk replay --in-place`), and the Java programs (`java/Chase.java`, and
`java/NaiveReplay.java` with `--in-place`, with `java/Bench.java` beside them).

The runs, in the order the chapter shows them. Commands that start with `cargo` are run from `code/`; commands that
start with `java`, `objdump` or `sysctl` from the book's folder. Every timed run is the median of 7 after a warm-up;
your times will differ, the shapes should not.

# Step 1 (§2.2 to §2.9): the second calculator

    cargo run -q --release --example ch02_byhand -- --answers

Every sum the chapter works by hand, labelled with its section; the answers to Guess first and Your turn after the
line `-- answers --`.

# Step 2 (§2.2 to §2.4): the staircase

    cargo run -q --release --example ch02_chase

Add `-- 64` to stop at 64 MiB. The chase's loop as the disassembler prints it (from the book's folder, after the
build), kept to the one function by `grep` (the whole program is more than 60,000 lines):

    objdump -d -C --no-show-raw-insn target/release/examples/ch02_chase | grep -A 9 'brisk::memory::chase>:'

Your caches, line and page:

    sysctl hw.perflevel0.l1dcachesize hw.perflevel0.l2cachesize hw.perflevel0.cpusperl2 hw.cachelinesize hw.pagesize

on a Mac with P and E cores (`sysctl hw.l1dcachesize hw.l2cachesize` on a Mac with one kind), or
`getconf -a | grep CACHE` and `getconf PAGESIZE` on Linux.

# Step 3 (§2.5): memory moves in lines

    cargo run -q --release --example ch02_lines

# Step 4 (§2.6): the runner who reads ahead

    cargo run -q --release --example ch02_prefetch

# Step 5 (§2.7): pages and the TLB

    cargo run -q --release --example ch02_pages

# Step 6 (§2.8): brisk, on the book's day and on a day 16 times bigger

    cargo run -q --release -- gen --ticks 100000 --text day.txt
    cargo run -q --release -- gen --ticks 1600000 --text bigday.txt
    cargo run -q --release -- replay --bench --in-place day.txt
    cargo run -q --release -- replay --bench --in-place bigday.txt

`bigday.txt` is 70,605,962 bytes: delete it when you are done (`rm bigday.txt`, in `code/`).

# Step 7 (§2.9): the same in Java

    java java/Chase.java
    java java/NaiveReplay.java --in-place code/day.txt
