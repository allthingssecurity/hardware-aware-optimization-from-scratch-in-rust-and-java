# Chapter 10: The full replay, on two machines

What this folder holds:

- `run.sh`: every run chapter 10 quotes, each into `results/raw/` under a header (the machine, Rust, the JDK, the
  seed, the input), then the checks. It has two halves, by the machine it runs on.
  - **On macOS** (the book's M4 Pro Mac): every row of the running table in one process, in Rust and in Java; Tom's
    row 8 in five more JVMs and in five with `-Xbatch` (`ch10-java-row8.txt`); the live replay of chapter 9;
    chapter 10's scan and its store-then-load test; the meter; into `results/raw/ch10-*.txt`.
    Then the running table (`ch10-table.txt`) and the two machines side by side (`ch10-machines.txt`, which reads the
    x86 files already in `results/raw/`), and the checks on both machines' files.
  - **On Linux on x86-64** (the book's Google Cloud c4-standard-4, or your own): the machine's description, brisk's
    tests and `brisk-check.sh`, the meter, every row in Rust and Java, the AVX2 scan and its instructions, the false
    sharing test pinned with `taskset` to two cores and to one core's two hardware threads, chapter 2's staircase,
    the TLB walk in 4 KiB and huge pages, `perf stat` on the replay, the live replay pinned and not, with each CPU's
    timer interrupts, and both ordering tests; into `results/raw/ch10-x86-*.txt`, scrubbed of the login, host and home
    folder; then the x86 checks.
  - The checks: the fixed facts exactly (the digest `a66bc139e9923bdb` from every row on both machines, in Rust and
    in Java, played live too; brisk 0.10.0; 64-byte lines, 4 KiB pages and AVX2 on the server; `vpcmpeqb` on a `ymm`
    register in the scan; an `xchg` in the `SeqCst` test; no message-passing reordering on x86; 10 instructions an
    iteration from the meter), and the shapes with room to spare (the store of arrays at least 1.5 times and row 8 at
    least 6 times (Java 3) faster than naive; on the Mac row 10 within 0.8 to 1.25 of row 8; the AVX2 scan at least
    1.3 times faster than the `u64` scan; on two cores, 8 bytes apart at least 2 times slower than 64; 8,192 pages
    spread at least 1.5 times slower than packed, and 16,384 in 4 KiB pages at least 1.8 times slower than in huge
    pages; store then load seen with `Relaxed` on both machines and with `Release`/`Acquire` on x86, never with
    `SeqCst`). For verifiers: the chapter never asks a reader to run it. The Mac half takes about 4 minutes once
    built, the Linux half about 10 on the c4-standard-4; the programs use at most 4 threads; each half makes a tick
    file of about 4 MB in `code/lab/out/ch10/` and deletes it at the end. The Linux half needs `perf` and
    `kernel.perf_event_paranoid` at 2 or lower (chapter 0), and a machine with the `lscpu`, `taskset` and `objdump`
    every distribution has.

The programs it runs are elsewhere: every row in one process (`brisk replay --bench --all`, `code/brisk/src/replay.rs`);
the AVX2 scan, its run-time check and the widest scan's name (`code/brisk/src/simd.rs`); huge pages asked for with
`madvise` and counted from `/proc/self/smaps_rollup` (`code/brisk/src/sys.rs`), and the walk spread in them
(`Walk::pages_huge`, `code/brisk/src/memory.rs`); the examples `code/brisk/examples/ch10_scan.rs`, `ch10_pages.rs`
and `ch10_sb.rs`; the by-hand numbers (`code/brisk/examples/ch10_byhand.rs`); and Tom's `java/FullReplay.java`, with
`java/ScanReplay.java` now asking for the JVM's widest byte species under `-Dbrisk.scan=widest`.

The runs, in the order the chapter shows them. Commands that start with `cargo`, `taskset` or `perf` are run from
`code/`; commands that start with `java` or `objdump` from the book's folder. Every timed run is the median of 7 after
a warm-up; your times will differ, the shapes should not.

# Step 1 (§10.1 to §10.12): the second calculator

    cargo run -q --release --example ch10_byhand -- --answers

Every sum the chapter works by hand, labelled with its section; the answers to Guess first, Your turn and the quiz's
by-hand questions after the line `-- answers --`.

# Step 2 (§10.1, §10.3): every row in one process

    cargo run -q --release -- gen --ticks 100000 --text day.txt
    cargo run -q --release -- replay --bench --all day.txt

Checks every row's digest against the naive replay, then times rows 1 to 8 and 10. On x86-64 rows 5 to 8 use chapter
5's 8-byte scan (there is no NEON) and row 10 the AVX2 scan; on the Mac row 10 is row 8.

# Step 3 (§10.2, Linux): the machine

    lscpu -e=CPU,CORE,SOCKET,NODE
    getconf LEVEL1_DCACHE_LINESIZE; getconf PAGESIZE
    cat /sys/kernel/mm/transparent_hugepage/enabled
    cargo run -q --release -- meter

# Step 4 (§10.4, Linux): 64-byte lines, pinned

    taskset -c 0,1 ../target/release/examples/ch06_share 2 8
    taskset -c 0,2 ../target/release/examples/ch06_share 2 8

Use `lscpu -e` to pick two CPUs on different cores, then two on one core. Also 64, 128 and 256 bytes apart.

# Step 5 (§10.5): the scan three ways, and AVX2's instructions

    cargo run -q --release --example ch10_scan
    objdump -d -C -M intel --no-show-raw-insn target/release/examples/ch10_scan | sed -n '/avx2::seps>:$/,/ret$/p' | grep -E 'vmovdqu|vpcmpeqb|vpor|vpmovmskb'

# Step 6 (§10.6, Linux): pages of 4 KiB and huge pages

    cargo run -q --release --example ch10_pages

About 260 MiB at once; the walks are all made before any is timed. On a Mac it prints a note and stops: chapter 2's
`ch02_pages` is the Mac's staircase.

# Step 7 (§10.7, Linux): what the counters say

    perf stat -e cycles,instructions,branch-misses,cache-misses,L1-dcache-load-misses,dTLB-load-misses ../target/release/brisk replay day.txt
    perf stat -e cycles,instructions,branch-misses,cache-misses,L1-dcache-load-misses,dTLB-load-misses ../target/release/brisk replay --owner yield day.txt

# Step 8 (§10.8, Linux): the day live, pinned, and on CPUs left alone

    cargo run -q --release -- live --bench day.txt
    grep LOC: /proc/interrupts
    taskset -c 1,3 ../target/release/brisk live --wait spin day.txt
    grep LOC: /proc/interrupts

`run.sh` reads each CPU's timer interrupts (the `LOC:` line of `/proc/interrupts`) before and after each pinned run
and prints the difference. On the book's server, with `kernel.perf_event_paranoid` at 2, `perf stat`'s
`context-switches` and `cpu-migrations` count only the program's own side and read 0, so the chapter counts timer
interrupts instead.

`quiet.sh`, beside `run.sh`, is the second half of §10.8. It needs a reboot with `nohz_full=1,3 rcu_nocbs=1,3` (or
the CPUs of one core of yours, from `lscpu -e`, as a list) on the kernel's command line, and then plays the day
pinned to the CPUs set aside and to the others, into `results/raw/ch10-x86-quiet.txt`. On Ubuntu or Debian, as the
chapter's On Linux box gives it (the file's name sorts after a cloud image's `50-cloudimg-settings.cfg`, which sets
the same line):

    echo 'GRUB_CMDLINE_LINUX_DEFAULT="$GRUB_CMDLINE_LINUX_DEFAULT nohz_full=1,3 rcu_nocbs=1,3"' | sudo tee /etc/default/grub.d/99-brisk.cfg
    sudo update-grub
    sudo reboot
    cat /proc/cmdline
    sudo sysctl kernel.perf_event_paranoid=2

(the reboot puts `perf_event_paranoid` back). Take the options out again afterwards: `sudo rm
/etc/default/grub.d/99-brisk.cfg`, `sudo update-grub`, `sudo reboot`. Not `isolcpus=`: under it `taskset -c 1,3`
left both of the replay's threads on one CPU.

# Step 9 (§10.9): the order of memory

    cargo run -q --release --example ch07_litmus
    cargo run -q --release --example ch10_sb

and, from the book's folder, each test's instructions (`relaxed`, `release_acquire` or `seq_cst`):

    objdump -d -C -M intel --no-show-raw-insn target/release/examples/ch10_sb | sed -n '/<ch10_sb::seq_cst>:$/,/ret$/p'

(on a Mac, without `-M intel`).

# Step 10 (§10.1, §10.5, §10.10): Tom's version

    java --add-modules jdk.incubator.vector java/FullReplay.java code/day.txt
    java --add-modules jdk.incubator.vector java/FullReplay.java --wide code/day.txt

Row 8 (one owner) runs near row 7's time in some JVMs and well above it in others, a JVM at a time; `java -Xbatch
--add-modules jdk.incubator.vector ...` steadied it in every JVM we tried (`results/raw/ch10-java-row8.txt`, which
`run.sh` makes on the Mac; `results/raw/warstories-ch10.md`).
