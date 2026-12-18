# Chapter 5: what surprised us while writing it

## Two running totals became one vector register

What happened: the first sum with several running totals, written plainly (`acc[j] += c[j]`), ran faster than the
number of totals could explain: 16 totals of f64 at 0.19 cycles a number against 0.27 with each total kept apart.

Evidence: the probe's table in research/notes-ch05.md ("compiler's choice" against "scalar"); the objdump of the plain
loop showed `fadd.2d`, two f64s an instruction.

Cause: LLVM saw the totals were independent and packed them two (f64) or four (f32) to a NEON register, which is the
next section's subject. `simd::keep` hands each total to an empty `asm!` after every add, so each total stays alone in
its own register and the chain lengths are the ones the source shows (`results/raw/ch05-chains.txt`: 4.00 instructions a number for one
total: a load, the add, and the loop's count and branch). The f32 sum with sixteen totals is left unguarded on
purpose: there the packing is the point (`results/raw/ch05-asm.txt`, four `fadd.4s`).

## Rust printed a float sum that it never held

What happened: the first version of `ch05_float` printed 100663290 for sixteen running totals and 100663300 for NEON,
neither of which is an f32 (f32 values there are 8 apart).

Cause: Rust's `{}` prints the shortest digits that read back as the same float. The values were 100,663,288 and
100,663,296. `ch05_float` prints `{:.0}`, the exact value, and `run.sh` checks both exactly.

## Java's four running totals overshot by 2.9 million

What happened: `SumVector.java` summed the 2^26 numbers with four scalar running totals and printed 103539376.0,
2,876,083 more than the exact 100,663,293, while one total stuck at 67108864.0 and four vector totals (16 lanes) gave
100663296.0, the nearest f32.

Evidence: `results/raw/ch05-java-sums.txt`, the last line.

Cause: each of the four totals ends near 25 million, past 2^24, where f32 values are 2 apart and then more; the
input repeats 0, 0.5, ... 3.0, so the halves are rounded the same way (to even) again and again and the error
accumulates upward. Sixteen totals stay under 2^24 each. The chapter uses it to show that more totals change the
answer, not only the time.

## C2 kept the int sum as one chain

What happened: the `int` sum in `SumVector.java` ran at 0.223 ns a number, 6.8 times slower than Rust's u32 sum
(0.033 ns), which LLVM had turned into NEON adds.

Evidence: `results/raw/ch05-java-sums.txt` and `ch05-sums.txt`.

Cause: C2 did not vectorise this reduction in JDK 25 on this machine (about one cycle a number: one scalar chain).
The chapter says "in this loop" and does not promise which loops C2 vectorises.

## The naive Java replay slowed down after the scan had run

What happened: in the first `ScanReplay.java`, the naive replay timed after the scan code took 335 to 391 ns a tick
and allocated 1,193 bytes a tick, against 195 ns and 1,137 bytes in chapter 4's run.

Evidence: a run kept in research/notes-ch05.md; a fresh JVM running only `NaiveReplay.java` with the same flag gave
198 ns, and with `-Xlog:gc` the slow run showed 9 short young pauses (about 2 ms each), not the cause on its own.

Cause not proved: the naive replay's code compiled after the scan code (another JIT profile, another inlining) is
the likeliest. The fix is the measurement order: the naive replay is timed first, in a JVM that has run nothing else
(`ScanReplay.java` says so in a comment), and it then gave 185 to 204 ns, as in chapter 4.
