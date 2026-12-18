# Chapter 8: what surprised us while writing it

## Background QoS asked from inside the program did not stay on the E cores

What happened: the first `ch08_wait` had a `--background` mode in which each of its two spawned threads asked for the
background QoS class itself (chapter 1's `prefer_efficient_cores`). The meter said 64 % of those runs' cycles were on
the P cores.

Evidence: scratch runs of the ping-pong, P-core share 64 % with `--background`, against 0.0 % for the same binary
started as `taskpolicy -b`. The main thread, which joins the two, keeps its own (user interactive) class; our best
explanation is that macOS raises a background thread's class while a more urgent thread waits on it, which a join is.
We did not find Apple documentation that says so for `pthread_join`, so the book does not claim the cause. The chapter
uses `taskpolicy -b`, which puts the whole process in the background class, and the examples mark a run whose every
cycle was on the E cores `[E cores]` instead of flagging it.

## Threads kept alive across replays: faster, and the meter could not count them

What happened: a prototype in the style of the Disruptor's event processors kept the three helper threads alive
across the bench's replays, each waiting for the next day with a wait strategy, instead of spawning them for each
replay. It saved about the 33 µs that spawning three threads costs, about 2.5 % of a 1.3 ms replay.

Evidence: scratch runs only. The cycles and instructions the meter printed for it were far too low: the meter reads
`proc_pid_rusage`, whose per-thread counts are added to the process's when the thread is switched off its core, and a
helper that spins between replays is never switched off. The prototype was not adopted: a row whose counters are
wrong would break the book's rule that every row is measured the same way, and 2.5 % is within the spread of a busy
Mac. Chapter 10 may come back to it.

## The parked replay wakes on the E cores

What happened: the one-owner replay with `park` was flagged in some runs ("not all on P cores") although every
thread asks for the user interactive class.

Evidence: `results/raw/ch08-replay.txt` in two of four full runs; the P-core share of the flagged runs was 97 to 99 %.
A parked thread gives up its core, and macOS chooses a core again when it wakes; sometimes that was an E core for a
moment. The chapter quotes only unflagged runs, and says what the flag means.

## Back-to-back park costs a core of the kernel's time

What happened: we expected two parked threads that sleep for most of each round trip to keep well under one core
busy. They kept about 1.05 cores busy, back to back, in Rust and in Java.

Evidence: `results/raw/ch08-wait.txt` and `ch08-java-wait.txt`. `getrusage` counts system time (the kernel running
on the thread's behalf) as well as user time; the sleeps and wakes of 300,000 parks and unparks a second are kernel
work. With one message every 50 µs, park's cores busy fell to 0.09.

## Java's cores busy over a short benchmark counted the JIT

What happened: Tom's `OneOwner` first printed 4.2 cores busy for the one-writer pass, a single thread.

Evidence: the cores busy was the process's CPU time over the 7 timed runs of a pass that takes 0.25 ms; the JIT's
compiler threads, still compiling other methods, ran in that window. Measuring the cores over 200 ms more of the same
work after the timed runs gave 1.0 to 1.3. The Java programs now measure cores busy that way.

## The E cores, shared with other work, change the order of the strategies

What happened: two runs of the E-core replay a minute apart put the four wait strategies in different orders.

Evidence: `results/raw/ch08-replay-ecores.txt` (two runs), and scratch runs earlier in the day in which yield, then
chapter 7's loop, then park came out fastest. The Mac was running other work at the time (load average 4 to 5). The
chapter shows two runs and says no strategy won in every one; it does not rank them.
