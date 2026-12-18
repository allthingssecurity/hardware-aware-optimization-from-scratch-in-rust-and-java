# Chapter 9: Latency, not just throughput

What this folder holds:

- `run.sh`: every run chapter 9 quotes, each into `results/raw/ch09-*.txt` under a header (the machine, Rust, the
  JDK, the seed, the input), then the checks: the fixed facts exactly (the digest `a66bc139e9923bdb` from every live
  run, in Rust and in Java; the histogram's 1,920 counters and the bucket of 992 to 1,007 ns for 1,000; 0 bytes a
  tick for Tom's scan; G1's "Pause Young" lines in its log and none in ZGC's), and the shapes with room to spare
  (published every 64 against published at once, at least 20 times the p50 and the p99, in Rust and in Java;
  yield's p99.9 (on macOS only: a virtual machine's tail is its host's) and park's p99 at least 3 times spin's; with the 1 ms stall, p99.9 timed from due at least 50 times the one
  timed from sent and 20 times the one with no stall; with chapter 1's parser in Java, G1's p99.9 at least 3 times
  ZGC's). It warns when a spin run was flagged off the P cores; the yield and park lines are often flagged, because a
  thread that gives its core back may wake on an E core, and the chapter says so. For verifiers: the chapter never asks a reader to run it.
  About 2 minutes on an M4 Pro Mac, once built; the programs use 2 threads, and Java's collector its own; it makes one
  tick file of about 4 MB in `code/lab/out/ch09/` and deletes it at the end.

The programs it runs are elsewhere: the histogram (`code/brisk/src/latency.rs`), the live replay
(`code/brisk/src/live.rs`, `brisk live`), the by-hand numbers (`code/brisk/examples/ch09_byhand.rs`), and Tom's live
replay (`java/LiveReplay.java`, with `java/Bench.java`, `java/NaiveReplay.java`, `java/FlatReplay.java`,
`java/LookupReplay.java` and `java/RingQueue.java` beside it).

The runs, in the order the chapter shows them. Commands that start with `cargo` are run from `code/`; commands that
start with `java` from the book's folder. Each live way is 7 runs after a warm-up, all their ticks in one histogram;
your times will differ, the shapes should not.

# Step 1 (§9.2 to §9.9): the second calculator

    cargo run -q --release --example ch09_byhand -- --answers

Every sum the chapter works by hand, labelled with its section; the answers to Guess first, Your turn and the quiz's
by-hand questions after the line `-- answers --`.

# Step 2 (§9.4 to §9.7): the day played live (in code/)

    cargo run -q --release -- live --every64 day.txt
    cargo run -q --release -- live --bench day.txt

The first plays one way, chapter 8's ring publishing every 64 (§9.4); the second, after section 9.6's guess, all seven.

Seven ways, each with its digest, its percentiles over 700,000 ticks, and each run's p99.9 and slowest tick: published
every 64, as chapters 7 and 8 publish; published at once with spin, yield and park; spin with chapter 1's parser; a 1
ms stall at tick 50,000, timed from due and timed from sent. A way whose runs left the P cores is played again, up to 3
times in all, as brisk's bench does.

# Step 3 (§9.10, Your turn 2): one way at a time (in code/), twice

    cargo run -q --release -- live --wait yield day.txt

`brisk live` alone plays one way: `--every64`, `--wait spin|yield|park`, `--naive`, `--stall` and `--sent` choose it.

# Step 4 (§9.8): Tom's live replay under G1 and ZGC (in the book's folder)

    java -XX:+UseG1GC -Xmx512m '-Xlog:gc,safepoint' java/LiveReplay.java code/day.txt
    java -XX:+UseZGC -Xmx512m '-Xlog:gc,safepoint' java/LiveReplay.java code/day.txt

Three ways each (published every 64; at once with his scan; at once with chapter 1's parser), the collector's log
lines among them, and the JVM's uptime over each way's timed runs to set beside the log's times.
