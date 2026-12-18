# Chapter 4: what surprised us while writing it

## The plain `if` had no branch to guess

What happened: the sum written as anyone would write it (`if x >= limit { s += x as u64 }`) took 0.25 cycles a number
on sorted and on shuffled numbers alike, faster than the kept branch even on sorted numbers.

Evidence: `results/raw/ch04-branch.txt`, "plain if, sorted" and "plain if, shuffled": 0.253 cycles and 1.26
instructions a number each, against 6.01 instructions for the loop with the branch kept.

Cause: LLVM removed the branch and rewrote the loop to handle several numbers with each instruction (chapter 5's
subject). There was no branch left to guess, so the order of the data did not matter. The chapter keeps its branch
with an empty `asm!` in the taken arm, which LLVM cannot see into, and says so; `select_unpredictable` alone was
rewritten the same way in the probe (research/notes-ch04.md), so the select loop has the empty `asm!` too. The
objdump listing (`results/raw/ch04-asm.txt`) shows `b.lo` in one loop and `csel` in the other.

## A parser with no branches at all was slower

What happened: a prototype that parsed every number in a fixed eight steps, with no branch on the number's length,
ran slower than the parser with its branches: about 293 cycles a tick against 259, with about 318 more instructions a
tick, on the same day and the same digest (scratch prototype, not in the book's code).

Evidence: the prototype's bench lines, kept in research/notes-ch04.md; the padded day in `results/raw/ch04-sorted.txt`
shows what the number lengths cost the lookup replay (269 cycles as it came against 238 padded).

Cause: branchless code pays for both sides every time. The day's numbers are mostly short, and a fixed eight steps
did far more work than the few wrong guesses it saved. The chapter keeps the lookups (which do less work and guess
less) and the select at the book, and leaves the numbers' lengths as the guesses still left.

## Java's `? :` and `if` were compiled differently

What happened: in `java/Branch.java` the sum with `if` was about 8 times slower shuffled than sorted, and the same sum
with `? :` was the same speed both ways.

Evidence: `results/raw/ch04-java-branch.txt` (if 0.258 and 2.22 ns a number; `? :` 0.254 and 0.252), and
`results/raw/ch04-java-branch-nosel.txt` with `-XX:ConditionalMoveLimit=0` (`? :` 0.246 and 1.99).

Cause: C2 turned the `? :` into a conditional select and kept the `if` as a branch. With conditional moves turned off
the `? :` behaves like the `if`. `-XX:+UseCMoveUnconditionally` did not change the `if` loop in this program. The text
says "in this loop" and asks the reader to measure, not to rely on either form.

## Sorting the day changed the answer

What happened: the day sorted by instrument and kind replayed 1.2 times faster with chapter 3's replay, and printed
another digest: 16,718 crossed books against 1,480, digest `0a1616da6959dfa9` against `a66bc139e9923bdb`.

Evidence: `results/raw/ch04-sorted.txt`, the lines "as it came:" and "sorted:".

Cause: a book is the latest bid and latest ask in time; sorted, all of an instrument's asks come before all its bids,
so the comparisons happen against the wrong partners. The sorted day measures what the guesses cost; it is not a fix.
`LookupReplay.java` on the sorted day prints the same sorted digest, which checks the Java parser against it.

## The probe JDK was not in the worktree

What happened: in the chapter's git worktree `run.sh` found no `java`, because the author's probe JDK lives in the
main checkout only (never committed).

Cause and fix: `env.sh` looks at `$JAVA_HOME` first; the runs were made with `JAVA_HOME` set to that JDK. The results'
headers name only its version (Temurin 25.0.5.1+2), never its path.
