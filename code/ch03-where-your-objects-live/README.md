# Chapter 3: Where your objects live

What this folder holds:

- `run.sh`: every run chapter 3 quotes, each into `results/raw/ch03-*.txt`
  under a header (the machine, Rust, the JDK, the seed, the input), then the
  checks: the fixed facts exactly (the sizes and field offsets; the bytes a
  `long[]` slot, a `Long[]` slot, an `Object` and a `Long` take in Java, with
  and without compact object headers; the digest `a66bc139e9923bdb` from
  every replay; the bytes a tick both Java stores allocate), the shapes with
  room to spare (shuffled boxes at least 4 times slower than boxes in order;
  the store replays at least 1.5 times faster than the naive ones; the two
  store shapes within 1.5 times of each other on the pass, and at least 3
  times apart on the one-field question). For verifiers: the chapter never
  asks a reader to run it. About 15 seconds on an M4 Pro Mac, once built.

The programs it runs are elsewhere: brisk itself (`code/brisk/`, the new
store in `code/brisk/src/store.rs`), the examples
`code/brisk/examples/ch03_boxes.rs`, `ch03_layout.rs`, `ch03_store.rs` and
`ch03_byhand.rs`, and the two Java programs (`java/Boxes.java`,
`java/FlatReplay.java`, with `java/Bench.java` and `java/NaiveReplay.java`
beside them).

The runs, in the order the chapter shows them. Commands that start with
`cargo` are run from `code/`; commands that start with `java` from the
book's folder.

# Step 1 (§3.1): the same prices, in place and boxed

    cargo run -q --release --example ch03_boxes

4,000,000 prices summed from a `Vec<u64>`, from a `Vec<Box<u64>>` in the
order the boxes were made, and from the same boxes shuffled. The gap between
neighbouring boxes is the allocator's choice and may differ on Linux.

# Step 2 (§3.2): sizes, alignments, field offsets

    cargo run -q --release --example ch03_layout

# Step 3 (§3.3): the same prices in Java

    java java/Boxes.java

The bytes allocated a slot or an object are fixed for JDK 25 with its
default settings; the times are not.

# Step 4 (§3.4): compact object headers

    java -XX:+UseCompactObjectHeaders java/Boxes.java

# Step 5 (§3.3): escape analysis turned off

    java -XX:-DoEscapeAnalysis java/Boxes.java

`box and drop` now allocates a `Long` a price, 24 bytes.

# Step 6 (§3.5): the replay from the store

    cargo run -q --release -- gen --ticks 100000 --text day.txt
    cargo run -q --release -- replay --bench --store soa day.txt
    cargo run -q --release -- replay --bench --store aos day.txt

Each times the naive replay first, in the same process, as the control;
every digest is `a66bc139e9923bdb`.

# Step 7 (§3.5): the pass alone, and a one-field question

    cargo run -q --release --example ch03_store

# Step 8 (§3.6): Tom's store in Java

    java java/FlatReplay.java code/day.txt

The program checks four digests (naive, in place, `Tick[]`, store) before it
times anything.

# Step 9 (§3.6): the naive replay's bytes, with escape analysis off

    java -XX:-DoEscapeAnalysis java/NaiveReplay.java code/day.txt
    java -XX:-DoEscapeAnalysis java/FlatReplay.java code/day.txt

The naive replay allocates 1,081 bytes a tick in the first program and
1,137 in the second; with escape analysis off, both report the same.

# Step 10 (§3.6): the naive replay's bytes, six runs of each program

    java java/NaiveReplay.java code/day.txt
    java java/FlatReplay.java code/day.txt

`run.sh` runs each six times and keeps the naive replay's line
(`results/raw/ch03-java-naive-bytes.txt`). In the book's runs NaiveReplay
printed 1,081 every time and FlatReplay 1,137 every time; the check asks
only that each line is one of the two, since escape analysis's proof is
made anew in every run.

# Your turn

Exercise 3 adds a question to `code/brisk/examples/ch03_store.rs`; put it
back afterwards with `git checkout code/brisk/examples/ch03_store.rs` from
the book's folder.
