# Chapter 9: what surprised us while writing it

## A sleep is not a stall of known length

What happened: the first coordinated-omission prototype stopped the consumer with `thread::sleep` for 20 ms. The
slowest tick it recorded was 30 ms, not 20.

Evidence: scratch runs, 200,000 messages one a microsecond: max 30 ms with a 20 ms sleep. macOS wakes a sleeping
thread when it chooses, which may be well after the time asked for. The chapter's stall reads the clock in a loop
until 1 ms has passed (`live.rs`, `until`), and its max came out at 1.000 ms in every run.

## Tom's tester stopped dead on its first tick

What happened: the first version of the "timed from sent" mode waited for the book to finish each tick before sending
the next, with the ring still publishing every 64 ticks. The book never saw the first tick, the tester never saw it
finished, and both threads waited for ever.

Evidence: the prototype hung on its first run. A tester that waits for each answer must hand over each request at
once; `Measure::Sent` publishes before it waits (`live.rs`). The same lesson is the chapter's section 9.5, found the
hard way first.

## With the default heap, G1 against ZGC was noise

What happened: the first Java runs used the JVM's default heap, a quarter of the Mac's 48 GiB. With chapter 1's parser
at about 1,100 bytes a tick, G1 collected about every 0.4 s, so the 0.7 s of timed runs held 0 to 2 pauses; ZGC held
one "Major Collection (Warmup)" or none, and once that collection came with a 941 µs tick of its own. p99.9 under ZGC
ranged from 43 µs to 1.3 ms between runs, and G1's from 0.87 to 2.4 ms.

Evidence: scratch runs with 3 and 12 warm-up runs. The chapter gives both collectors the same heap, `-Xmx512m`, so
each collects 3 or 4 times during the timed runs; G1's pauses then set its p99.9 in every run we made, and ZGC's
p99.9 stayed tens of microseconds. `-Xmx` is the only collector setting the chapter uses (research/notes-ch09.md).

## Yield's tail, which chapter 8 could not see

What happened: chapter 8 kept "spin, then yield" for the replay, as fast as spin when the threads are busy. Played
live, the book's thread waits about 95 % of the time, and after 100 reads it yields; in some runs a tick then waited for
the thread to get its core back, up to 11 ms once.

Evidence: scratch runs of the live replay with yield: p99 5 to 9 µs against spin's 0.3 to 0.5 µs, and a slowest tick
per run from 22 µs to 11 ms. Spin's slowest ticks stayed in tens of microseconds. The chapter keeps spin for the live
replay and yield for the overnight one.

## A video call in the next window

What happened: the first full run of `run.sh` came during a video call on the same Mac. Almost every live run was
flagged "not all on P cores", Tom's scan under G1 had a 2.3 ms tick with no collection in the log, and Rust's p99
with chapter 1's parser was 71.68 µs.

Evidence: the first run's results, replaced; `uptime` gave a load of 6 to 7, and the call's process used most of a
core. The book's results are from a later run on a quieter Mac. A latency tail measures the whole machine, and on a
Mac with other programs it will always show some of them: the chapter says so, and chapter 10 measures on a Linux
machine with cores set aside.

## The flags that would not go away

What happened: the first plan kept yield as the batch-of-64 control, chapter 8's choice. In four full runs of
`run.sh`, the yield and park lines were flagged "not all on P cores" every time, even with the Mac's load under 3,
while the spin lines beside them were clean whenever the Mac was quiet.

Evidence: results of those runs, replaced. A thread that yields or parks gives its core back, and macOS may run it on
an E core when it wakes; the flag measures that choice, not a busy Mac. The chapter's control became "published every
64, spin", so the running-table row compares two spinning lines, and yield and park are read for their shape only.
`brisk live --bench` now plays a flagged way again, up to 3 times in all, as brisk's bench does; `run.sh` warns only
when a line other than yield's or park's stays flagged.
