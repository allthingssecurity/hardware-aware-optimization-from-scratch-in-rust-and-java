# Chapter 6: Two cores, one line

What this folder holds:

- `run.sh`: every run chapter 6 quotes, each into `results/raw/ch06-*.txt` under a header (the machine, Rust, the
  JDK, the seed, the input), then the checks: the fixed facts exactly (every add counted, at every distance and in
  Java; the digest `a66bc139e9923bdb` from every layout of the split replay, in Rust and in Java; each of the four
  workers' ticks, quotes and trades; Java's counter objects of 24, 144 and 24 bytes, and 280 for `@Contended` with
  `-XX:-RestrictContended`; on arm64, `ldadd` in the add loop and its 3 instructions an add on one thread, with 6 to 6.4 a round on two threads and 12
  to 13.8 on four, where the rounds that share a line count a little more), and the shapes with room to spare (two threads 8 bytes apart at least 2 times slower than 128 apart, four
  threads at least 5 times; one shared counter about as slow as two counters 8 bytes apart; 128 bytes apart about as
  fast as one thread alone, and 256 about as fast as 128; 32 bytes apart at least 2 times slower than 96; brisk's
  parse on four threads with padded counters at least 1.8 times faster than the one-thread scan replay and than the
  counters side by side; with the counters side by side, in each of four runs, never more than 1.5 times faster than
  the scan replay and never more than 1.67 times slower (scan / side by side 0.6 to 1.5: from run to run it went
  anywhere from about a third faster to a third slower); about as fast as counting locally, with about the scan's cycles a tick, and at least 6
  times faster than the naive replay; in Java, two slots of one array 8 bytes apart at least 1.8 times slower than
  128 apart, `@Contended` with the flag about as fast as padding by hand, the split replay on four threads at least
  1.8 times faster than on one and 1.5 times faster than with its counters side by side, and about as fast as
  counting locally). It warns when a run was flagged off the P cores. For verifiers: the chapter never asks a
  reader to run it. About two minutes on an M4 Pro Mac, once built; the programs use at most 4 threads; it makes one
  tick file of about 4 MB in `code/lab/out/ch06/` and deletes it at the end.

The programs it runs are elsewhere: the counters and the split replay in brisk's new module
(`code/brisk/src/share.rs`), with a hook in chapter 5's (`load_each` in `code/brisk/src/simd.rs`); the example
`code/brisk/examples/ch06_share.rs`; the by-hand numbers (`code/brisk/examples/ch06_byhand.rs`); the new replay
(`brisk replay --threads N`); and the Java programs (`java/FalseShare.java` and `java/SplitReplay.java`, with
`java/Bench.java`, `java/NaiveReplay.java`, `java/FlatReplay.java`, `java/LookupReplay.java` and
`java/ScanReplay.java` beside them).

The runs, in the order the chapter shows them. Commands that start with `cargo` are run from `code/`; commands that
start with `java` or `objdump` from the book's folder. Every timed run is the median of 7 after a warm-up; your times
will differ, the shapes should not.

# Step 1 (§6.1 to §6.6): the second calculator

    cargo run -q --release --example ch06_byhand -- --answers

Every sum the chapter works by hand, labelled with its section; the answers to Guess first, Your turn, the quiz's
by-hand questions and the Part III review after the line `-- answers --`.

# Step 2 (§6.1, §6.5): brisk's parse on four threads

    cargo run -q --release -- gen --ticks 100000 --text day.txt
    cargo run -q --release -- replay --bench --threads 4 day.txt

The naive replay, chapter 5's scan replay, then the parse on four threads with the workers' counters side by side,
padded to 128 bytes each, and counted locally, timed one after another in one process. The cycles and instructions
are the whole program's, every thread together.

A second command reruns the same replay three more times and keeps two lines of each, the scan replay and the four
threads with their counters side by side (`results/raw/ch06-replay-more.txt`); with the counters side by side, four
threads were anywhere from about a third faster than one to a third slower, from run to run.

# Step 3 (§6.2 to §6.4): counters of their own, 0 to 256 bytes apart

    cargo run -q --release --example ch06_share

One thread alone, then two and four threads, each adding 1 to its own counter 5,000,000 times. One line per
distance; "ns/op" is the time for one add by every thread.

The add loop as the disassembler prints it (from the book's folder, after the build):

    objdump -d -C --no-show-raw-insn target/release/examples/ch06_share | grep -A 6 'share::add_n>:$'

On a machine that is not 64-bit Arm the instructions have other names (on x86-64, an add with a `lock` prefix).

# Step 4 (§6.4): fifteen runs at 64 and at 128 bytes

    BRISK_RUNS=15 cargo run -q --release --example ch06_share -- 4 64
    BRISK_RUNS=15 cargo run -q --release --example ch06_share -- 4 128

Given a number of threads and a distance, the example times only that pair and prints every run's time in order.

# Step 5 (§6.6): Tom's counters

    java --add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED java/FalseShare.java
    java --add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED -XX:-RestrictContended java/FalseShare.java

`@Contended` lives in a package the JDK does not export: without `--add-exports` the program does not compile.
Without `-XX:-RestrictContended` the JVM ignores the annotation on classes outside the JDK.

# Step 6 (§6.6): Tom's split replay

    java --add-modules jdk.incubator.vector java/SplitReplay.java code/day.txt

The naive replay first, in a JVM that has run nothing else; then the split replay on one thread, and on four with
the three layouts. A second argument sets the threads (4 by default).

# Step 7 (§6.8, Your turn 2): two more distances

    cargo run -q --release --example ch06_share -- 2 32
    cargo run -q --release --example ch06_share -- 2 96
