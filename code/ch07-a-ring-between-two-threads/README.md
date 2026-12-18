# Chapter 7: A ring between two threads

What this folder holds:

- `run.sh`: every run chapter 7 quotes, each into `results/raw/ch07-*.txt` under a header (the machine, Rust, the
  JDK, the seed, the input), then the checks: the fixed facts exactly (no message lost, the sum
  49,999,995,000,000 in every run of every ring and queue, in Rust and in Java; the digest `a66bc139e9923bdb` from
  every replay of the chapter, in Rust and in Java; on arm64, `str` for a Relaxed store and `ldr` for a Relaxed
  load, `stlur` for the Release store and `ldapur` for the Acquire load; and on arm64, no hand-off seen out of order
  with Release and Acquire in each of three runs, and some seen with Relaxed on both sides, in Rust and in Java), and
  the shapes with room to spare (the naive ring at least 8 times slower than the batched one and 5 times slower than
  the cached one; the cached ring with its counters 128 bytes apart at least 2 times slower than the batched;
  `sync_channel` at least 1.5 times slower than the batched ring; the batched ring within the spread of its two
  speeds with the counters 8 or 128 bytes apart; Tom's naive ring and `ArrayBlockingQueue` at least 5 times slower
  than his batched ring; brisk on two threads at least 2 times slower than chapter 6's split on four; the rings at
  least 1.05 times faster than the split with the same parsing threads, 3 and 4, and 8 times faster than the naive
  replay; Tom's ring replay at least 4 times faster than his naive replay). It warns when a run was flagged off the
  P cores. For verifiers: the chapter never asks a reader to run it. About half a minute on an M4 Pro Mac, once
  built; the programs use at most 4 threads; it makes one tick file of about 4 MB in `code/lab/out/ch07/` and
  deletes it at the end.

The programs it runs are elsewhere: the ring in brisk's new module (`code/brisk/src/ring.rs`); the replay joined by
rings (`code/brisk/src/pipe.rs`), with a hook in chapter 5's (`each_tick` in `code/brisk/src/simd.rs`, which
`load_each` now uses); the examples `code/brisk/examples/ch07_litmus.rs` and `ch07_ring.rs`; the by-hand numbers
(`code/brisk/examples/ch07_byhand.rs`); the new replay (`brisk replay --rings`); and the Java programs
(`java/Litmus.java`, `java/RingQueue.java` and `java/RingReplay.java`, with `java/Bench.java`, `java/NaiveReplay.java`,
`java/FlatReplay.java`, `java/LookupReplay.java`, `java/ScanReplay.java` and `java/SplitReplay.java` beside them).

The runs, in the order the chapter shows them. Commands that start with `cargo` are run from `code/`; commands that
start with `java` or `objdump` from the book's folder. Every timed run is the median of 7 after a warm-up; your times
will differ, the shapes should not.

# Step 1 (§7.1 to §7.10): the second calculator

    cargo run -q --release --example ch07_byhand -- --answers

Every sum the chapter works by hand, labelled with its section; the answers to Guess first, Your turn and the
quiz's by-hand questions after the line `-- answers --`.

# Step 2 (§7.1, §7.2): the hand-off test

    cargo run -q --release --example ch07_litmus

One thread writes 1, 2, 3, ... up to ten million into DATA and then FLAG; another reads FLAG and then DATA and counts
the reads where DATA was older. Four runs: Relaxed or Release on the FLAG store, Relaxed or Acquire on the FLAG
load. The counts change from run to run; run it three times. A first argument sets how many hand-offs.

# Step 3 (§7.2): the four loops as the disassembler prints them

    objdump -d -C --no-show-raw-insn target/release/examples/ch07_litmus | sed -n '/litmus::writer::<true>>:$/,/ret$/p'

and the same with `writer::<false>`, `reader::<false>` and `reader::<true>`. On a machine that is not 64-bit Arm
every store is a plain `mov` (x86-64 keeps stores in order and loads in order, so Release and Acquire cost no
instruction there).

# Step 4 (§7.3 to §7.7): ten million numbers through the ring

    cargo run -q --release --example ch07_ring

The ring in each of its steps (naive, cached, batch 64), each with its two counters 8 and then 128 bytes apart, and
then std's `sync_channel` of 1024 messages; ten million messages a run, two million for the naive step. Each line:
the time a message, every run's time in order, and how often each side read the other's counter, a message. Given a batch and a distance (`-- 64 128`) it times only that one;
`BRISK_RUNS=15` gives 15 runs.

# Step 5 (§7.8): brisk joined by rings

    cargo run -q --release -- gen --ticks 100000 --text day.txt
    cargo run -q --release -- replay --bench --rings day.txt

The naive replay, chapter 6's split on 3 and 4 threads, the replay on two threads joined by one ring (publishing
every tick, then every 64), and the replay with three helpers and a ring each, this thread's slices 0, 1, 0.75 and
0.6 times a helper's, timed one after another in one process. The cycles and instructions are the whole program's,
every thread together. `brisk replay --rings day.txt` (no `--bench`) is the replay with 0.75.

# Step 6 (§7.9): Tom's ring

    java java/Litmus.java
    java java/RingQueue.java
    java --add-modules jdk.incubator.vector java/RingReplay.java code/day.txt

The hand-off test with `VarHandle` modes (opaque, release, acquire); his ring of `long`s against
`ArrayBlockingQueue`; his ring replay after his naive replay and his split on 3 and 4 threads, with how often his
helpers found their ring full and his main thread found one empty.

# Step 7 (§7.11, Your turn 2): two more batches

    cargo run -q --release --example ch07_ring -- 8 128
    cargo run -q --release --example ch07_ring -- 512 128
