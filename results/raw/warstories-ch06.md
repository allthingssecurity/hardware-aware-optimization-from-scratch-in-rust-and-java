# Chapter 6: what surprised us while writing it

## Tom's padded counters were slower than counting locally

What happened: the first `SplitReplay.java` kept the workers' counts in one `AtomicLongArray`, worker k's three
counts at slot 16 × k, so 128 bytes apart. On four threads the padded layout took 34.7 to 39.3 ns a tick in most JVM
runs (once 22.5), while counting in local variables took 21 to 27, and brisk's padded layout in Rust was as fast as
its local one (14.3 against 14.2). Spacing the workers 256 or 512 bytes apart did not help; nor did the order in
which the layouts ran.

Evidence: the same program, with the workers' counts moved to start at slot 16 (128 bytes past the array's start),
gave 21.2 to 22.0 padded against 21.2 to 21.8 locally in three JVMs (`results/raw/ch06-java-replay.txt` is the
fixed program). `FalseShare.java` showed the same thing in small: two threads adding to slots 0 and 16 of one array
took 3.25 and 2.52 ns an add, against 1.60 for slots 16 and 32.

Cause: every `getAndIncrement(i)` checks `i` against the array's length, and the length sits in the array's first
bytes, in the same 128-byte block as slot 0. Worker 1 wrote slot 0 on every tick, and the other three read the
length on every tick, so the block moved between the cores although no two threads wrote the same counter. Rust's
`[Padded<Counts>; 8]` has no length in memory (the size is part of its type), so the trap does not arise there. The
chapter tells it in §6.6.

## A two-thread Java run that shared a line, and was fast

What happened: `FalseShare.java`'s "8 bytes apart" sometimes reported a fast run (1.61 to 1.76 ns) among seven slow
ones (6 to 9), and once its median was 2.69.

Cause, likely: a new Java thread can take a while to start on a busy machine, and a thread that finishes its 10
million adds (about 16 ms) before the other starts shares its line with nobody. The two threads now wait for each
other before they start adding (a `CountDownLatch` in `both`), which made the medians steady; a fast run still
appears now and then, and the chapter quotes the median and says why the spread is wide. Java threads get no QoS
class from the program, unlike brisk's (chapter 1), so the scheduler may also place them on the E cores.

## Two AtomicLongs made one after the other: shared or not, by luck

What happened: two `AtomicLong`s made one after the other ran at 1.6 ns an add in some JVMs and at 6 to 9 in
others, and the spread inside one JVM was 1.6 to 9.

Cause: each is 24 bytes, and the JVM places objects one after another, so the two values are 24 bytes apart. A
128-byte block holds five such objects and a bit; whether a pair lands in one block or straddles two depends on
where the JVM's allocation pointer happens to be, which changes from run to run. The chapter's Java section uses two
slots of one array for the shared-line case (fixed distances) and shows the objects' spread as the lesson.

## 64 bytes apart: usually fine, sometimes not

What happened: with four threads 64 bytes apart, most runs took 1.79 ns an add, the same as 128 apart, but some runs
took 2 to 3.7. One run of README step 4, fifteen runs in order, ns an add at 64 bytes apart: 1.79 1.80 1.79 1.79
1.79 1.79 3.47 1.79 3.00 1.80 3.65 1.79 2.11 1.79 2.58; at 128 bytes, all fifteen 1.78 to 1.80. The saved run
(`results/raw/ch06-share-15.txt`) had all fifteen at 1.79 or 1.80 at both distances. With two threads, 64 and 96 bytes apart were
clean in most runs of this chapter, while the lab probe of research/lab-probe.md saw 2.64 (64) and 3.01 (96) as
medians. 128 bytes apart never had a slow run.

Cause: not known. The L1 moves lines of 64 bytes (chapter 2), while `hw.cachelinesize` and the memory beyond L1 work
in 128; Apple does not document how its cores keep their copies the same. The chapter says what was measured and
pads to 128, the size at which no run was slow.

## Java's one-thread split replay was slower than chapter 5's scan replay

What happened: the first `SplitReplay.java` on one thread took about 92 ns a tick against `ScanReplay`'s 72 to 76.

Cause: it counted the lines in a pass of its own, compared characters of a `String` where `ScanReplay` compares
bytes of the array, and its scan loop's bound was worked out every step. With the piece copied to an array of its
own and scanned by `ScanReplay.sepsVector`, it took 74 to 85 ns. Also, a parser timed after another parser in the
same JVM ran slower than when timed first (as in chapter 5), so the program now times its one-thread run as the
control, right after the naive replay, and times no `ScanReplay` at all.

## Rust's counters cost nothing on one thread

What happened: with one thread, the split replay's three layouts all took 46.0 to 47.2 ns a tick, against 46.3 for
chapter 5's scan replay: an atomic add on a counter no other core touches costs a few cycles, out of about 200 a tick.
The replay's `Ordering::SeqCst` in place of `Relaxed` gave the same times (padded 14.6 on four threads); the chapter
keeps `Relaxed` and leaves the word to chapter 7.
