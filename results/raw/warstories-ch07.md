# Chapter 7: what surprised us while writing it

## The same ring, twice as slow, because of the loop around it

What happened: the first `ch07_ring` example chose the step (naive or batched) with a `match` inside the loop, on
every message, in both threads. Its batched ring took 1.8 to 2.0 ns a message in three full runs, with 51 to 59
instructions and 15 to 16 cycles a message, and its consumer found the ring empty 0.6 to 0.9 times a message. In
scratch runs earlier the same day it sometimes took 0.88 ns, which looked like two speeds set by where macOS put the
two threads.

Evidence: a scratch program with one plain loop a side (`while let Some(x) = rx.pop()`) and the same `Ring` took 0.80
to 0.87 ns, 33 instructions and 6.4 cycles a message, with or without asking for the fast cores on the producer's
thread (so placement was not the cause). The example rewritten with one loop for each step gave 0.88 to 0.91 ns, and
its consumer then found the ring empty about 5 times in 1,000 messages.

Cause, as far as we got: the `match` made each side a few instructions slower, the consumer more than the producer
or less (we did not find which), and that was enough to change which side runs ahead. When the consumer keeps up, it
finds the ring empty, publishes its head and reads the tail for almost every message, and every message becomes a
hand-off of its own: the tail's line to the consumer, the head's line back. When the consumer runs behind, it finds
64 or more messages waiting each time it looks. The chapter teaches the two regimes (§7.7) with the committed
example's counts; it does not tell this history.

## Padding the counters made the cached ring slower

What happened: with `batch` 1 (a copy of the other counter, publishing every message), the counters 8 bytes apart
took about 2.0 to 2.4 ns a message, and 128 bytes apart 8 to 12 ns, in every run of the day. Chapter 6 had taught
that padding is the fix, and the outline expected a "padded" step to be the fastest.

Evidence: `results/raw/ch07-ring.txt`, the lines "the consumer read the tail": side by side the consumer read the
producer's tail about 0.005 to 0.04 times a message, padded 0.57 to 1.08 times. Padded, the consumer catches up and
waits on almost every message. With `batch` 64 the two layouts took the same time.

Cause: not settled. A likely part: side by side, each side's store of its own counter takes the line that also holds
the other's counter, which slows both, and the consumer more; padded, the consumer is fast enough to catch up, and
then every message is a hand-off. The chapter says what the counts show and that the cause is not settled.

## Two threads in a row were no faster than one

What happened: the first brisk plan was the outline's picture, a parser thread handing ticks to the book's thread.
It took 45 to 47 ns a tick batched (50 to 54 publishing every tick), about chapter 5's one-thread scan replay
(48), and three times chapter 6's four-thread split (14 to 15).

Cause: a pipeline goes at the pace of its slowest stage. The book's pass costs about 1.4 ns a tick (chapter 4's
"pass with a select", `results/raw/ch04-sorted.txt`), the parse the rest, so taking the pass off the parser's thread
saves at most 1.4 ns of about 48. The chapter shows this run first (§7.8), then the design that works: the parse
split as in chapter 6, three helpers joined to the book's thread by a ring each.

## How much the book's thread should parse

What happened: with the slices the same size for all four threads ("mine 1") the ring replay took 14.2 to 14.8 ns,
no better than the four-thread split; with the book's thread parsing nothing ("mine 0"), 15.7 to 16.1. Slices for
the book's thread at 0.75 of a helper's took 12.6 to 13.1, and 0.6 took 13.2 to 13.5; 0.85 (scratch only) about 13.3.

Cause: the book's thread does two jobs, its own parse and the book for every tick, so it must parse less than a
helper. The chapter prints 0, 1, 0.75 and 0.6 and keeps 0.75; we did not search finer.

## Tom's ring replay lost to his split

What happened: in Java the ring replay took 24 to 26 ns a tick against 21 to 22 for the four-thread split, in every
run, with the main thread's slices at 0.45, 0.6, 0.75 and 1.0 of a helper's, with the per-tick lambda replaced by
direct calls, with separate parse methods for the helpers and the main thread, and with larger rings (4,096 and
16,384 slots) or other slice sizes (4 and 64 KiB).

Evidence: with the book's thread parsing nothing, the ring replay took 30 to 34 ns against 27 to 28 for the split on
three threads, the same three parsing threads; in Rust the same pair was 15.7 to 16.1 against 18.5 to 18.9. The
counts `RingReplay.java` prints say who waited: with mine 0 the main thread found a ring empty 600 to 700 times a
replay (the helpers were the slow side); with 0.75, the helpers found their rings full 136 to 272 times and the main
thread found one empty 11 to 80 times.

Cause: not found. The helpers' parse plus the hand-off costs Java more than its parse into a store; why, we did not
measure. The chapter gives Tom's numbers as they are (§7.9), and his column of the running table goes up, not down.

## Relaxed's count changes from run to run

What happened: with Relaxed on both sides, the share of reads that saw FLAG ahead of DATA was 0.86 % in one run and
40 % in the next, on a quiet Mac; Java's opaque pair gave 2.8 % in one JVM and 0.0004 % (34 reads) in another.
Release with Acquire gave 0 in every run, Rust and Java.

Cause: the count depends on how far ahead the writer runs and on timing we do not control. The chapter calls the
zero a repeated fact (three runs, `results/raw/ch07-litmus.txt`) and the Relaxed counts "some, a different number
each run", and says that zero seen is not a proof.
