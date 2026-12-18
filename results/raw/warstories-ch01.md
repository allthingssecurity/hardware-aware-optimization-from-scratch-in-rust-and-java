# War stories, chapter 1 (2026-12-18, an M4 Pro Mac, macOS 27.2.1, Rust 1.100.1, Temurin 25.0.5.1+2)

What surprised me while making chapter 1's runs, with the evidence. Numbers are from runs made under the shared
bench lock; the files named are in this folder.

## 1. The naive replay is not waiting: its IPC is about 5.7

The plan (OUTLINE.md, WRITERS.md) expected the wall "IPC is low". The meter says the opposite: the naive replay
retires 4,136 instructions a tick in 722 cycles, IPC 5.73 (`ch01-replay-bench.txt`); single runs read 5.32 to 5.76
(`ch01-replay-once.txt`). Each tick is a line of about 43 bytes, so that is about 96 instructions a byte. The core is
busy; the replay is slow because it asks for so many instructions. A private check (not in the book) split the work:
the reader alone was about 690 instructions a line, reader and parser about 3,650, the whole replay about 4,170, all
at IPC near 5. The chapter's wall says what was measured: slow, about 4,100 instructions a tick, IPC high, and
nobody yet knows where the instructions go.

## 2. A program starts on whichever core macOS chose

The first timed measurement in a process can land partly on an E core even after the thread asks for
USER_INTERACTIVE. `brisk meter` read "P-core share 94.5 %" on one run, and the trap example's first bench (a loop the
compiler had removed, so its warm-up took no time) was flagged in all 7 runs. An untimed run of about 30 ms first
fixed both: the meter now runs its loop once before measuring, and `ch01_deadloop` runs its kept loop once before
the benches.

## 3. QoS BACKGROUND did move the replay to the E cores

research/lab-probe.md §1 saw BACKGROUND QoS stay on the P cores on a lightly loaded machine. On this day, under
`nice -n 10`, `pthread_set_qos_class_self_np(QOS_CLASS_BACKGROUND)` put the meter's loop on the E cores at 0.98 to
1.03 GHz with a P-core share of 0.0 %, three runs out of three, and `brisk replay --background` ran with a P-core
share of 0.0 % in every run.sh pass (697 ns a tick against 178 on the P cores, `ch01-replay-background.txt`). The
E-core clock moved between passes (1.19 and 1.70 GHz), so the ratio did too (5.3 and 3.9 times). QoS is a request:
run.sh checks the shape only when the share is 0.0 %.

## 4. LLVM made `count` a single instruction

`fn count(n) { let mut c = 0; for _ in 0..n { c += 1 } c }` compiled to one instruction, `ret`: on arm64 the
argument and the answer live in the same register, x0, and the answer is n (`ch01-asm.txt`). `sum` became seven
instructions with a multiply (n × (n − 1) / 2) and no loop. Both read 0.000 ns and 0.000 instructions an iteration.
With `black_box` around the number added, the loops stayed: 5 and 6 instructions an iteration, 1.32 and 1.23
cycles (`ch01-deadloop.txt`).

## 5. C2 removed the field loop and kept the local sum

As research/notes-ch01.md found: `counter++` on a static field, 100 million times, read 0.000 ns an iteration after
the first runs; `s += i` into a local read 0.236 ns (`ch01-java-deadloop.txt`). With `-Xint` they were 5.90 and
4.15 ns (`ch01-java-deadloop-xint.txt`). The book states only this: the JIT removed one loop and not the other.

## 6. A variable set in front of a shell function stays set

In run.sh, `JAVA_OPTS=-Xint jrun DeadLoop.java` left `JAVA_OPTS=-Xint` set for every later `jrun` (macOS's `sh`
keeps an assignment made in front of a function call, as POSIX allows). The Java replay then ran interpreted at
17,298 ns a tick, about 90 times its JIT-compiled time, and its header line printed `flags [-Xint, ...]`. The fix:
each run with JAVA_OPTS is in a subshell `( ... )`, and run.sh checks that the main Java runs' flags are the
launcher's own. code/lab/run-template.sh uses the same pattern for its last Java run, where it does no harm.

## 7. Bench.java's 5 warm-up runs are too few for the Java replay

With `-Dbrisk.warmup=0 -Dbrisk.runs=60` the replay took 538, 374, 320, 305 ... ns a tick and settled near 195 only
after about a dozen replays. NaiveReplay.java asks Bench for 20 warm-up replays (about half a second) unless
`brisk.warmup` or BRISK_WARMUP says otherwise, and prints the count it used.

## 8. env.sh's `nsop` reads the wrong number from a flagged line

`nsop` strips everything up to the last ": " on the line; a report line that ends "[flagged: run 1 not all on P
cores]" yields "run". run.sh has its own `med`, which reads the number just after the report's name. Reported to
the lead; env.sh is not chapter 1's to change.
