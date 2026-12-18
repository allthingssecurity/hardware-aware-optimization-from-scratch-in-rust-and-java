# Chapter 5: Many numbers at once

What this folder holds:

- `run.sh`: every run chapter 5 quotes, each into `results/raw/ch05-*.txt` under a header (the machine, Rust, the
  JDK, the seed, the input), then the checks: the fixed facts exactly (the sums 6142.5, 24573.0 and 49146 from every
  loop; 1.0 added 20,000,000 times in an f32 stopping at 16777216; the 2^26 numbers' exact sum 100663293, 67108864 in
  order and 100663288 with sixteen running totals, in Rust, and 67108864.0 and 103539376.0 in Java; the day's 600,003
  commas and line ends from every scan; the digest `a66bc139e9923bdb` from the scan replay in Rust and in Java; on
  arm64, NEON's 100663296, the instructions a number of the loops, `fadd.4s` in the sixteen-total loop and Java's
  4-lane species), and the shapes with room to spare (2, 4, 8 and 16 running totals at least 1, 2, 4 and 4 times
  fewer cycles than one; the f32 sum in order at least 5 times the cycles of sixteen totals and of the u32 sum; on
  arm64, NEON with one vector total at least 2 times fewer cycles than in order, and four at least 2 times fewer
  than one; the NEON scan at least 1.5 times faster than one byte at a time; the scan replay at least 1.12 times
  faster than chapter 4's in one process; in Java, four vector totals at least 5 times faster than in order and 1.8
  times faster than one, the vector scan at least 1.5 times faster, on macOS, the scan replay at least 1.05 times faster
  than the lookup replay; one running total's cycles within 10 % with 100 warm-ups and with one; each of six runs of Tom's
  naive replay at 1,081 or 1,137 bytes a tick). It warns when a run was flagged off the P cores. For verifiers: the chapter never asks a reader
  to run it. About a minute on an M4 Pro Mac, once built; it makes one tick file of about 4 MB in
  `code/lab/out/ch05/` and deletes it at the end.

The programs it runs are elsewhere: the sums and the scan in brisk's new module (`code/brisk/src/simd.rs`), the
examples `code/brisk/examples/ch05_chains.rs`, `ch05_sums.rs`, `ch05_float.rs` and `ch05_scan.rs`, the by-hand
numbers (`code/brisk/examples/ch05_byhand.rs`), the new replay (`brisk replay --scan`), and the Java programs
(`java/SumVector.java` and `java/ScanReplay.java`, with `java/Bench.java`, `java/NaiveReplay.java`,
`java/FlatReplay.java` and `java/LookupReplay.java` beside them).

The runs, in the order the chapter shows them. Commands that start with `cargo` are run from `code/`; commands that
start with `java` or `objdump` from the book's folder. Every timed run is the median of 7 after a warm-up; your times
will differ, the shapes should not.

# Step 1 (§5.1 to §5.6): the second calculator

    cargo run -q --release --example ch05_byhand -- --answers

Every sum the chapter works by hand, labelled with its section; the answers to Guess first, Your turn and the quiz's
by-hand questions after the line `-- answers --`.

# Step 2 (§5.1, §5.2): one running total, then several

    cargo run -q --release --example ch05_chains
    BRISK_WARMUP=100 cargo run -q --release --example ch05_chains

The second run throws away 100 warm-up runs of each loop instead of 1 (`results/raw/ch05-chains-warm.txt`). The
first line's nanoseconds come down to the clock of the other lines; its cycles stay the same.

# Step 3 (§5.3, §5.4): an f32 sum four ways, and a u32 sum

    cargo run -q --release --example ch05_sums

The two f32 loops as the disassembler prints them (from the book's folder, after the build), each kept to its own
lines (the whole program is more than 60,000 lines). `-C` writes the names as Rust does, `brisk::simd::sum_16`. The
first command shows `sum_16` from its name to the end of its loop, the first `b.ne`; the second prints all of
`sum_in_order`, whose loop is further down: `sed -n '/A/,/^$/p'` prints from the line that matches A to the next
blank line, which `objdump` puts after every function.

    objdump -d -C --no-show-raw-insn target/release/examples/ch05_sums | grep -A 16 'simd::sum_16>:$'
    objdump -d -C --no-show-raw-insn target/release/examples/ch05_sums | sed -n '/simd::sum_in_order>:$/,/^$/p'

`results/raw/ch05-asm.txt` holds both functions whole, with the addresses left out. On a machine that is not 64-bit
Arm the NEON lines fall back to the plain loops (the in-order sum and sixteen totals), and the instructions have other
names.

# Step 4 (§5.4): where an f32 stops counting

    cargo run -q --release --example ch05_float

# Step 5 (§5.5): the day's commas and line ends, three ways

    cargo run -q --release --example ch05_scan

# Step 6 (§5.5): brisk's new replay

    cargo run -q --release -- gen --ticks 100000 --text day.txt
    cargo run -q --release -- replay --bench --scan day.txt

The naive replay, chapter 4's (`--lookup`) and the scan replay, timed one after another in one process.

# Step 7 (§5.6): Tom's sums with the Vector API

    java --add-modules jdk.incubator.vector java/SumVector.java

The Vector API is an incubator module in JDK 25: the flag names it, and the JVM prints a warning saying so.

# Step 8 (§5.6): Tom's scan replay

    java --add-modules jdk.incubator.vector java/ScanReplay.java code/day.txt

# Step 9 (§5.6): the naive replay's bytes, run after run

Run step 8 a few times and read the naive replay's bytes allocated a tick. `run.sh` runs it six times and keeps that
line (`results/raw/ch05-java-naive-bytes.txt`): chapter 3's 1,081 or 1,137, and which one can change from run to
run.
