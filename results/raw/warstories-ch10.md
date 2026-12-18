# Chapter 10: what surprised us while writing it

## Chapter 1's add chain ran 4 times too fast on Emerald Rapids

What happened: `meter::add_chain`, the loop chapter 1 uses to show that the meter tells the truth (10 instructions and
8 cycles an iteration: 8 dependent adds, an add to the counter and a branch), ran in 2.001 cycles an iteration on the
c4-standard-4's Intel Xeon. `brisk meter` printed 10.000 instructions, as it should, and a quarter of the cycles
chapter 0 and chapter 1 promise.

Evidence: the first x86 run, `brisk meter`: "10.000 instructions, 2.001 cycles" an iteration at 3.20 GHz. The chain
was `add {a}, 1` eight times. Recent Intel cores can fold a chain of adds of a small constant into one operation while
they rename registers, so eight dependent adds of 1 no longer wait for each other. We did not find Intel's own
description of the feature for this core and do not name it in the text. Changing the eight adds to adds of a
register that holds 1 (`add {a}, {one}`) brought the loop back to 8.003 cycles, with 10.000 instructions still. The
fix is a side commit (`ch01:`) so that chapters 0 and 1 hold on x86 Linux too; the Mac's numbers did not move
(`code/brisk/tests/meter.rs` passes on both).

## Huge pages made the walk slower, twice, for two reasons

What happened: the first `ch10_pages` asked for huge pages with `madvise` and found the walk spread one node to a 4
KiB page no faster in huge pages, and at 4,096 and 8,192 pages slower (18.5 against 14.7 ns; 25.8 against 15.9).

Evidence and causes, both measured in scratch runs on the VM:

1. Too late. The walks were made one after another and freed; the allocator handed later walks memory that the
   earlier walks had already written, and Linux had already given it 4 KiB pages. `madvise` before the first write
   counts only for memory never touched. The smaps count of huge-page memory confirmed it: 2,048 KiB in huge pages
   for a walk of 64 MiB. The fix: make every walk before timing any (about 260 MiB at once), each in fresh memory.
2. The spread itself. `Walk::pages` puts node k at line (k mod 32) of page k. In 4 KiB pages the pages lie anywhere
   in the chip's memory; in one 2 MiB huge page they lie side by side, and that pattern sends every node to the same
   32 corners of the caches (the address bits that pick a line's place in the cache repeat with the page number). The
   fix, `Walk::pages_huge`: the line moves on by one every 32 pages, (k + k / 32) mod 32.

After both fixes, 16,384 pages spread took 25.7 ns a step in 4 KiB pages and 6.96 in huge pages, with 63,488 KiB of
the 64 MiB in huge pages (`results/raw/ch10-x86-pages.txt`).

## Ubuntu 26.04 forbids the counters to ordinary users

What happened: `perf stat` on the fresh VM printed no counts for a normal user. `kernel.perf_event_paranoid` was 4,
above the kernel's own default of 2. `sudo sysctl kernel.perf_event_paranoid=2`, as chapter 0's Linux steps say,
fixed it until the next reboot; the setting came back as 4 after the VM was stopped and started again.

## No cache-misses on a 4-vCPU C4

What happened: `perf stat -e cache-misses` printed `<not supported>` with the PMU set to "standard". Google's page
gives the L3 events only to the "enhanced" PMU, which needs a C4 with 144 or 288 vCPUs. `L1-dcache-load-misses` and
`dTLB-load-misses` were counted. The chapter says which counters a reader's machine may lack and reads the ones there.

## Java picked 64-byte vectors, and the replay hardly noticed

What happened: with `-Dbrisk.scan=widest` the JVM's preferred byte species on the Xeon is 64 lanes (AVX-512), four
times NEON's 16. In a scratch run Java's row 10 on x86 was no faster than its row 8 (59.6 against 59.9 ns a tick); in
the final run 58.9 against 60.4. The scan alone went from 9.16 ns a tick at 16 bytes to 6.43 at 64, and the scan is a
small part of Tom's tick, as of Rust's.

Evidence: `results/raw/ch10-x86-java-replay*.txt` and `ch10-x86-java-scan.txt` (the scan alone at 16 and 64 bytes).

## `perf stat` counted no context switches

What happened: the first plan for section 10.8 was `perf stat -e context-switches,cpu-migrations` around the live
replay, pinned and not, to show the kernel taking the replay's CPUs away. Every count was 0, pinned or not. With
`kernel.perf_event_paranoid` at 2, perf counts only the program's own side (`:u`), and these two software events
happen in the kernel, so they read 0 there whatever happens.

The fix: `run.sh` reads the `LOC:` line of `/proc/interrupts` (each CPU's local timer interrupts, readable by any
user) before and after each pinned run and prints the difference. On an ordinary boot a busy CPU took about 822 in a
run of 0.8 s, one a millisecond (`results/raw/ch10-x86-live.txt`).

## p99.9 and the timer tick

What happened: on the server, pinned or not, the live replay's p99.9 sat near 8 µs while p99 stayed under 600 ns. A
timer interrupt comes once a millisecond on each busy CPU, once in every 1,000 ticks due a microsecond apart; with
two CPUs about 0.2 % of the ticks meet one. Rebooted with `nohz_full=1,3 rcu_nocbs=1,3`, CPUs 1 and 3 took 0 and 2
timer interrupts in a run, and p99.9 pinned there fell to 415 ns (`results/raw/ch10-x86-quiet.txt`). The numbers
match; we did not trace each slow tick to its interrupt, and the text says so.

## isolcpus put both threads on one CPU

What happened: the first quiet boot used `isolcpus=1,3` as well. Under it, `taskset -c 1,3` left both of the live
replay's threads on CPU 1, taking turns: the median wait went to about 247 ms, the spinning book's thread holding the
CPU while the feed's thread waited for its turn. `isolcpus` takes the CPUs out of the scheduler's balancing, so a
thread stays on the first CPU of its set unless the program places it itself. The final boot used only `nohz_full`
and `rcu_nocbs`, which leave balancing alone.

## Keeping systemd's services off the set-aside CPUs made it worse

What happened: on the `nohz_full` boot, a run that also restricted systemd's services to CPUs 0 and 2 (`systemctl
set-property --runtime ... AllowedCPUs=0,2`) had stalls of about 200 µs in every run; without that step the slowest
tick was 65.89 µs. We did not find the cause and dropped the step from `quiet.sh`. On an ordinary boot the same step
changed nothing measurable (p99.9 8.06 against 7.93 µs, `results/raw/ch10-x86-live.txt`).


## Tom's row 8 changed from one JVM to the next

What happened: the Part IV follow-along reader ran `FullReplay.java` three times and got 34.3 to 34.9 ns a tick for
Tom's row 8, one owner with yield, against the book's 25.8, while the same code took 26.3 in the `--wide` run and about
24.5 in chapter 8's `OwnerReplay`. Rerun by the fixer on the M4 Pro Mac, under the bench lock, row 8 came out either
near 25 ns or near 34 to 35 (some runs higher), a JVM at a time, while row 7 stayed near 25.

Evidence: `results/raw/ch10-java-row8.txt`, five JVMs of `FullReplay.java`: row 8 25.2, 44.3, 25.2, 34.4 and 47.1 ns,
row 7 24.6 to 25.6; then five JVMs with `-Xbatch`: row 8 24.5 to 25.0. In scratch runs (not kept), a row 8 that started
slow stayed slow when timed three times in the same JVM; with `-Xbatch` it was near 25 in eleven JVMs of eleven,
after rows 1 and 6 or after all the rows; row 8 after row 1 alone was slow in one JVM of four, and with
`-XX:-UseOnStackReplacement` slow in five of five. Moving the main thread's loop over each ring into a method of its
own made row 8 slow in six JVMs of six, and moving the producer's wait for a full ring out of `push` as well, in six of
six. Compiling only `push` in the foreground
(`-XX:CompileCommand=BackgroundCompilation,OwnerReplay$Producer::push,false`) left `FullReplay`'s row 8 near 25 in one
JVM of four. Spinning instead of yielding (`Wait.SPIN`) showed the same two speeds, so it is not `Thread.yield`.

The cause we could prove: the speed depends on the code the JIT made, and that code depends on what the threads did
while it compiled in the background (`-Xbatch` removes the race and the slow mode). Which compiled method makes the
difference we did not find. `-Xbatch` is not a fix for the whole table: with it, Tom's row 4 ran 86 to 88 ns in four of
five JVMs instead of about 77. The program is unchanged; §10.1 says what holds: the book's 25.8, the slow JVMs, and
`-Xbatch` as the way to steady row 8.
