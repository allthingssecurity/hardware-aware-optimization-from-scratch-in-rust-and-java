# Chapter 8: The single writer

What this folder holds:

- `run.sh`: every run chapter 8 quotes, each into `results/raw/ch08-*.txt` under a header (the machine, Rust, the
  JDK, the seed, the input), then the checks: the fixed facts exactly (the digest `a66bc139e9923bdb` from every replay
  of the chapter and from every pass that keeps the day's order, in Rust and in Java; a different answer from every
  pass with no turn; on arm64, the `isb` of Rust's spin loop and JDK 25's `OnSpinWaitInst = yield`; on macOS, every
  line of the E-core runs marked `[E cores]`), and the shapes with room to spare (park at least 5 times slower than
  spin back to back, in Rust and in Java; with one message every 50 µs, spin keeping at least 3 times the cores busy
  that park does; spin back to back keeping at least 1.6 cores busy; the 4-thread shared passes at least 2 times
  slower than one writer in turn and 10 times with compare-and-swap free; Tom's `synchronized` in turn at least 1.2
  times and his `compareAndSet` free 5 times slower than his one writer; the one-owner replay within 0.8 to 1.15 of
  chapter 7's rings on macOS and 0.7 to 1.4 elsewhere, and at least 8 times (Java 4 times) faster than the naive replay). It warns when a P-core run was
  flagged off the P cores. The E-core runs (macOS only, `taskpolicy -b`) go to `ch08-*-ecores.txt` and are checked
  only for their digests and their `[E cores]` mark: on a Mac doing other work their times change from run to run.
  For verifiers: the chapter never asks a reader to run it. About 4 minutes on an M4 Pro Mac, once built; the
  programs use at most 4 threads; it makes one tick file of about 4 MB in `code/lab/out/ch08/` and deletes it at the
  end.

The programs it runs are elsewhere: sequences and wait strategies in brisk's new module (`code/brisk/src/seq.rs`), the
ring's ends with a wait strategy (`wait_with` in `code/brisk/src/ring.rs`), the shared ledgers and the one-owner
replay (`code/brisk/src/owner.rs`), the CPU time for "cores busy" (`cpu_time_ns` in `code/brisk/src/sys.rs`, used by
`meter.rs` and `bench.rs`); the examples `code/brisk/examples/ch08_owner.rs` and `ch08_wait.rs`; the by-hand numbers
(`code/brisk/examples/ch08_byhand.rs`); the new replay (`brisk replay --owner [spin|yield|park]`); and the Java
programs (`java/Waits.java`, `java/OneOwner.java` and `java/OwnerReplay.java`, with `java/Bench.java`,
`java/NaiveReplay.java`, `java/FlatReplay.java`, `java/LookupReplay.java`, `java/ScanReplay.java`,
`java/SplitReplay.java` and `java/RingReplay.java` beside them).

The runs, in the order the chapter shows them. Commands that start with `cargo` or `taskpolicy` are run from `code/`;
commands that start with `java` or `objdump` from the book's folder. Every timed run is the median of 7 after a
warm-up; your times will differ, the shapes should not.

# Step 1 (§8.1 to §8.8): the second calculator

    cargo run -q --release --example ch08_byhand -- --answers

Every sum the chapter works by hand, labelled with its section; the answers to Guess first, Your turn and the quiz's
by-hand questions after the line `-- answers --`.

# Step 2 (§8.5): what a waiting thread does

    cargo run -q --release --example ch08_wait

Two threads pass a count back and forth through two sequences, each waiting for the other's with spin, yield (100
spins, then `yield_now`) or park: 200,000 round trips back to back (20,000 for park), then 2,000 with one message
every 50 µs. Each line: the round trip, the cores busy, the share of cycles on the P cores.

# Step 3 (§8.5): the spin loop as the disassembler prints it

    objdump -d -C --no-show-raw-insn target/release/examples/ch08_wait | sed -n '/ch08_wait::spin_until>:$/,/ret$/p'

On 64-bit Arm the loop holds `isb`; on x86-64 the spin hint is `pause`.

# Step 4 (§8.3): one writer against four threads sharing the ledger

    cargo run -q --release -- gen --ticks 100000 --text day.txt
    cargo run -q --release --example ch08_owner -- day.txt

The pass over the day's ticks (parsed first, outside the timer) by one thread, then by 4 threads sharing one ledger
behind a `Mutex` or with compare-and-swap, in turn (the day's order) and free. The free lines say DIFFERENT: the
answer is wrong.

# Step 5 (§8.4, §8.5): brisk with one owner for the book

    cargo run -q --release -- replay --bench --owner day.txt

The naive replay, chapter 7's rings, the replay with 4 lanes sharing the ledger (Mutex, compare-and-swap), and the
one-owner replay with chapter 7's wait loop, then spin, yield and park; each line followed by the cores busy.
`brisk replay --owner yield day.txt` runs it once.

# Step 6 (§8.6): on the E cores (macOS)

    taskpolicy -b ../target/release/brisk replay --bench --owner day.txt
    taskpolicy -b ../target/release/examples/ch08_wait

The same two programs as background work: every thread on the E cores. `run.sh` runs the replay twice.

# Step 7 (§8.7): Tom's version

    java -XX:+UnlockDiagnosticVMOptions -XX:+PrintFlagsFinal -version | grep OnSpinWait
    java java/Waits.java
    java java/OneOwner.java code/day.txt
    java --add-modules jdk.incubator.vector java/OwnerReplay.java code/day.txt

(from the book's folder; `taskpolicy -b java java/Waits.java` for the E cores). The JDK's spin instruction, the three
waits, the shared ledgers (`synchronized`, `ReentrantLock`, `compareAndSet`) against one writer, and the owner replay
after his rings.

# Step 8 (§8.8): the running table

`run.sh` writes `results/raw/ch08-table.txt`: chapter 7's rows and the eighth, from the runs of steps 5 and 7.
