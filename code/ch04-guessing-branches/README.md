# Chapter 4: Guessing branches

What this folder holds:

- `run.sh`: every run chapter 4 quotes, each into `results/raw/ch04-*.txt` under a header (the machine, Rust, the
  JDK, the seed, the input), then the checks: the fixed facts exactly (the million numbers' sum, 100422736, in Rust
  and in Java; the digest `a66bc139e9923bdb` from the day as it came and from the padded day, and `0a1616da6959dfa9`
  with 16,718 crossed books from the sorted day; 6 instructions a number for the loop with a branch and the loop with
  a select, `b.lo` and `csel` in their disassembly, on arm64), the shapes with room to spare (shuffled at least 5
  times the cycles of sorted with a branch, within a quarter with a select or a plain `if`; a pattern of 16 at least 4
  times cheaper than shuffled; the sorted day the same instructions and at least 1.08 times fewer cycles for chapter
  3's replay; the lookup replay at least 1.06 times faster than chapter 3's in one process; Java's `if` at least 4
  times slower shuffled, its `? :` within 1.4 times, and at least 4 times again with `-XX:ConditionalMoveLimit=0`).
  It warns when a run was flagged off the P cores. For verifiers: the chapter never asks a reader to run it. About a
  minute on an M4 Pro Mac, once built; it makes three tick files of about 4 MB in `code/lab/out/ch04/` and deletes
  them at the end.

The programs it runs are elsewhere: the loops and the lookups in brisk's new module (`code/brisk/src/branch.rs`),
the examples `code/brisk/examples/ch04_branch.rs` and `ch04_sorted.rs`, the by-hand numbers
(`code/brisk/examples/ch04_byhand.rs`), the new replay (`brisk replay --lookup`), and the Java programs
(`java/Branch.java` and `java/LookupReplay.java`, with `java/Bench.java`, `java/NaiveReplay.java` and
`java/FlatReplay.java` beside them).

The runs, in the order the chapter shows them. Commands that start with `cargo` are run from `code/`; commands that
start with `java` or `objdump` from the book's folder. Every timed run is the median of 7 after a warm-up; your times
will differ, the shapes should not.

# Step 1 (§4.1 to §4.8): the second calculator

    cargo run -q --release --example ch04_byhand -- --answers

Every sum the chapter works by hand, labelled with its section; the answers to Guess first, Your turn and the Part II
review after the line `-- answers --`.

# Step 2 (§4.2 to §4.5): one `if` over a million numbers

    cargo run -q --release --example ch04_branch

Sorted, shuffled and repeating patterns with the branch kept; sorted and shuffled with a select, and as the compiler
writes a plain `if`. The two loops as the disassembler prints them (from the book's folder, after the build), each
kept to its one function by `grep` (the whole program is more than 60,000 lines); `-C` writes the names as Rust does,
`brisk::branch::kept_sum`:

    objdump -d -C --no-show-raw-insn target/release/examples/ch04_branch | grep -A 14 'branch::kept_sum>:$'
    objdump -d -C --no-show-raw-insn target/release/examples/ch04_branch | grep -A 11 'branch::select_sum>:$'

`results/raw/ch04-asm.txt` holds the same lines with the addresses left out. On an x86 machine the instructions have
other names (`jb` for `b.lo`, `cmov` for `csel`), and the counts after `-A` may need to grow to reach the `ret`.

# Step 3 (§4.1, §4.6): the day as it came, sorted, and padded

    cargo run -q --release -- gen --ticks 100000 --text day.txt
    cargo run -q --release --example ch04_sorted -- day.txt --write sorted.txt

`sorted.txt` is the same ticks sorted by instrument and then by kind, for step 6. Delete it when you are done
(`rm sorted.txt`, in `code/`).

# Step 4 (§4.7): brisk's new replay

    cargo run -q --release -- replay --bench --lookup day.txt

The naive replay, chapter 3's (`--store soa`) and the lookup replay, timed one after another in one process.

# Step 5 (§4.8): the same `if` in Java, and the JIT's selects

    java java/Branch.java
    java -XX:ConditionalMoveLimit=0 java/Branch.java

# Step 6 (§4.8): Tom's lookups

    java java/LookupReplay.java code/day.txt
    java java/LookupReplay.java code/sorted.txt

# Your turn 2 (§4.10): another limit

    cargo run -q --release --example ch04_branch -- 192
