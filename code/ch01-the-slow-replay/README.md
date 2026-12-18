# Chapter 1: The slow replay

What this folder holds:

- `run.sh`: every run chapter 1 quotes, each into `results/raw/ch01-*.txt`
  under a header (the machine, Rust, the JDK, the seed, the input), then the
  checks: the fixed facts exactly (the day's size, the digest
  `a66bc139e9923bdb`, 10 instructions an iteration in the meter's loop), the
  shapes with room to spare (a run on the efficient cores at least 1.5 times
  slower than the bench; Java's first replay at least 1.3 times slower than
  its warmed-up median). For verifiers: the chapter never asks a reader to
  run it. About 30 seconds on an M4 Pro Mac.

The programs it runs are elsewhere: brisk itself (`code/brisk/`), the trap
in Rust (`code/brisk/examples/ch01_deadloop.rs`), the by-hand numbers
(`code/brisk/examples/ch01_byhand.rs`), and the two Java programs
(`java/DeadLoop.java`, `java/NaiveReplay.java`, with `java/Bench.java`
beside them).

The runs, in the order the chapter shows them. Commands that start with
`cargo` are run from `code/`; commands that start with `java` or `objdump`
from the book's folder.

# Step 1 (§1.1): the day's ticks, as text

    cargo run -q --release -- gen --ticks 100000 --text day.txt

`code/day.txt`: 100,000 ticks, 4,290,693 bytes, the same on every machine.

# Step 2 (§1.2): one replay, three times

    cargo run -q --release -- replay day.txt

Run it three times. The digest is the same every time; the time is not.

# Step 3 (§1.2): the same replay as background work

    cargo run -q --release -- replay --background day.txt

macOS runs background work on the efficient cores. The `P-core share` on
the time line says where it ran. On Linux brisk asks for nothing here, and
the run takes about as long as the others.

# Step 4 (§1.3): the meter on a loop of known counts

    cargo run -q --release -- meter

10 instructions and 8 cycles an iteration.

# Step 5 (§1.4): the bench

    cargo run -q --release -- replay --bench day.txt

A warm-up run, then 7 timed runs (`BRISK_RUNS=9` for 9), the median with the
fastest and slowest, and the runs in the order they ran.

# Step 6 (§1.5): two loops the compiler answers without running them

    cargo run -q --release --example ch01_deadloop

# Step 7 (§1.5): their instructions

    objdump -d -C --no-show-raw-insn target/release/examples/ch01_deadloop | grep -A 13 'deadloop::count.*>:$'

The two functions the chapter shows are `ch01_deadloop::count` and
`ch01_deadloop::count_kept`. Without the `grep`, objdump prints the whole
program, more than 60,000 lines; with it, the 13 lines after each name.

# Step 8 (§1.6): the same trap in Java

    java java/DeadLoop.java
    java -Xint java/DeadLoop.java
    java -XX:+PrintCompilation java/DeadLoop.java | grep -e countField -e 'count into'

The second runs the interpreter only (about 15 seconds). The third prints a
line for every method the JIT compiles, more than 2,000 lines; the `grep`
keeps the ones about the count, which the chapter shows (`sumLocal` in
place of `countField`, and `sum into` in place of `count into`, gives the
sum's).

# Step 9 (§1.7): the naive replay in Java

    java java/NaiveReplay.java code/day.txt
    java -Dbrisk.warmup=0 java/NaiveReplay.java code/day.txt

The second skips the warm-up, so its runs in order show the JIT at work.

# Step 10: the by-hand numbers (optional)

    cargo run -q --release --example ch01_byhand
    cargo run -q --release --example ch01_byhand -- --answers

`code/day.txt` is yours to delete when you are done (`rm day.txt` in
`code/`); every chapter's first step makes it again.
