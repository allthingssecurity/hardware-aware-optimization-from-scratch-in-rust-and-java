# Chapter 3: what surprised us while writing it

## Turning the store on its side made the replay no faster

What happened: the outline planned the chapter's speed-up as the change from an array of structs (24-byte `Tick`s)
to a struct of arrays with the hot fields apart (10 bytes a tick). The replay from the struct of arrays took 75.6 ns a
tick; from the array of structs, 74.7. The pass alone, with no parsing, was 1.15 times slower from the struct of
arrays over 2.8 million ticks (4.12 against 3.57 ns a tick).

Evidence: `results/raw/ch03-replay.txt`, `ch03-replay-aos.txt`, `ch03-store.txt` ("pass, aos" and "pass, soa").

Cause: the pass is not short of bytes. 24 bytes a tick in 3.57 ns is 6.7 bytes a nanosecond, against the 94 that a
one-field question over the same structs moved. It runs about 26 instructions a tick in 15 to 17 cycles (IPC 1.5 to
1.8) and makes a choice per tick (bid, ask or trade; crossed or not) on data with no pattern: that is chapter 4's
subject. The one-field question, which is short of bytes, was 5.9 times faster from the column (24 / 4 = 6). The
chapter's measured speed-up, 2.4 times in Rust and in Java, comes from removing the heap objects (five a tick in
the naive replay) and the hashing, and the text says so.

## The flat sum ran one instruction a price

What happened: summing a `Vec<u64>` showed 1.00 instructions an element, the boxed sum 3.00.

Evidence: `results/raw/ch03-boxes.txt`.

Cause: the compiler handled several prices per instruction in the flat loop (chapter 5's subject). The chapter
explains the flat/boxed gap by bytes (8 against 24 a price), which holds whatever the instruction count, and does not
lean on the instruction counts of that pair.

## The pass's time moved with the order of the runs

What happened: in prototypes the same pass took 2.5 to 3.7 ns a tick depending on which runs came before it in the
process; in the book's run, 3.58 (100,000 ticks) and 3.57 (2.8 million).

Evidence: scratch prototypes; `results/raw/ch03-store.txt`.

Cause: a loop that makes an unpredictable choice per tick is sensitive to what ran before it. The chapter quotes
only ratios measured in one process, and the check in `run.sh` allows the two shapes to sit within 1.5 times of each
other.

## Java's naive replay allocates a different amount from run to run

What happened: the naive Java replay allocated 1,081 bytes a tick in chapter 1's run and 1,137 in this chapter's.

Evidence: `results/raw/ch01-java-replay.txt`, `ch03-java-replay.txt`.

Cause: not settled. The JIT's escape analysis removes some of the short-lived objects and not others, and which it
removes depends on how the code was compiled in that process. The fixed-fact checks in `run.sh` are on the two stores
(64.9 and 86.9 bytes a tick, worked by hand), never on the naive replay.
