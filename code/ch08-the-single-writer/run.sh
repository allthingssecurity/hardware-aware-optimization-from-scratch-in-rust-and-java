#!/bin/sh
# Chapter 8, "The single writer": every run the chapter quotes, into
# results/raw/ch08-*.txt, then the checks: the fixed facts exactly (the
# digests, and the wrong answers of the threads that share the ledger with
# no turn; on arm64 the isb of Rust's spin hint and JDK 25's yield for
# Thread.onSpinWait), the shapes with room to spare (never a time against a
# fixed number of nanoseconds). The runs on the E cores (macOS's taskpolicy
# -b) go to files of their own, ch08-*-ecores.txt. For verifiers: the
# chapter itself never asks the reader to run this script.
#   sh code/ch08-the-single-writer/run.sh   (about 3 minutes, once built)
# The steps are the ones code/ch08-the-single-writer/README.md lists. The
# programs use up to 4 threads (env.sh, THREADS).
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch08
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk \
  --example ch08_byhand --example ch08_wait --example ch08_owner
EX=$CARGO_TARGET_DIR/release/examples
# background work, on the E cores: macOS only
BG=""
if command -v taskpolicy >/dev/null 2>&1; then
  BG="taskpolicy -b"
fi

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch08_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch08_byhand" --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

# Step 2 (§8.4, §8.5): two threads pass a count back and forth, waiting
# with each strategy; back to back, then one message every 50 µs. On the
# P cores, then the whole program as background work (the E cores).
{ header "cargo run -q --release --example ch08_wait (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch08_wait"
} >"$RAW/$CH-wait.txt"
if [ -n "$BG" ]; then
  { header "taskpolicy -b ../target/release/examples/ch08_wait (in code/)"
    timed_header
    $BG nice -n "$NICE" "$EX/ch08_wait"
  } >"$RAW/$CH-wait-ecores.txt"
fi

# Step 3 (§8.4): the spin loop as the disassembler prints it.
{ header "objdump -d -C --no-show-raw-insn target/release/examples/ch08_wait | sed -n '/ch08_wait::spin_until>:\$/,/ret\$/p' (in the book's folder)"
  objdump -d -C --no-show-raw-insn "$EX/ch08_wait" | sed -n '/ch08_wait::spin_until>:$/,/ret$/p' |
    sed -E 's/^ *[0-9a-f]+:[[:space:]]+/    /; s/^[0-9a-f]+ </</; s/0x[0-9a-f]+ <[^>]*>/(address)/; s/[[:space:]]+; =[0-9]+$//'
} >"$RAW/$CH-asm.txt"

# Step 4 (§8.6, §8.7): the pass by one writer, and by 4 threads sharing
# the ledger behind a Mutex or with compare-and-swap, in turn and free.
DAY=$OUT/$CH/day.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release --example ch08_owner -- day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$EX/ch08_owner" "$DAY"
} >"$RAW/$CH-owner.txt"

# Step 5 (§8.8): brisk with one owner for the book, after the naive replay,
# chapter 7's rings and the replays that share the ledger, in one process;
# then the same on the E cores.
{ header "cargo run -q --release -- replay --bench --owner day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --owner "$DAY"
} >"$RAW/$CH-replay.txt"
if [ -n "$BG" ]; then
  # twice: on a Mac doing other work the E cores are shared with it, and
  # the order of the strategies changes from run to run
  { header "taskpolicy -b ../target/release/brisk replay --bench --owner day.txt (in code/), twice" "$DAY"
    timed_header
    for i in 1 2; do
      echo "# run $i"
      $BG nice -n "$NICE" "$BRISK" replay --bench --owner "$DAY"
    done
  } >"$RAW/$CH-replay-ecores.txt"
fi

# Step 6 (§8.9): Tom's waits, his shared ledgers and his owner replay. A
# run with JAVA_OPTS is in a subshell (env.sh, jrun).
( header "java -XX:+UnlockDiagnosticVMOptions -XX:+PrintFlagsFinal -version | grep OnSpinWait (in the book's folder)"
  cd "$BOOK" && "$JAVA" -XX:+UnlockDiagnosticVMOptions -XX:+PrintFlagsFinal -version 2>/dev/null |
    grep OnSpinWait | sed -E 's/[[:space:]]+/ /g; s/^ //' ) >"$RAW/$CH-java-flags.txt"
( header "java java/Waits.java (in the book's folder)"
  timed_header
  jrun Waits.java ) >"$RAW/$CH-java-wait.txt"
if [ -n "$BG" ]; then
  ( header "taskpolicy -b java java/Waits.java (in the book's folder)"
    timed_header
    cd "$BOOK" && $BG nice -n "$NICE" "$JAVA" java/Waits.java ) >"$RAW/$CH-java-wait-ecores.txt"
fi
JDAY=code/lab/out/$CH/day.txt
( header "java java/OneOwner.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  jrun OneOwner.java "$JDAY" ) >"$RAW/$CH-java-owner.txt"
( header "java --add-modules jdk.incubator.vector java/OwnerReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS="--add-modules jdk.incubator.vector" jrun OwnerReplay.java "$JDAY" 2>&1 ) >"$RAW/$CH-java-replay.txt"

# med FILE NAME: the median of the report line "NAME: X ..."
med() { nsop "$1" "$2"; }
# busy FILE NAME: the cores busy of report NAME (on its line, or the next)
busy() {
  awk -v n="$2: " 'index($0, n) == 1 { f = 1 } f && / cores busy/ {
      sub(/ cores busy.*/, ""); sub(/.* /, ""); print; exit }' "$1"
}
# atleast A B MIN WHAT: A / B >= MIN, or say WHAT and fail
atleast() {
  awk -v a="$1" -v b="$2" -v m="$3" 'BEGIN { exit !(a != "" && b > 0 && a / b >= m) }' ||
    { echo "$4: $1 / $2, want at least $3 times" >&2; exit 1; }
}
# within A B LOW HIGH WHAT: LOW <= A / B <= HIGH
within() {
  awk -v a="$1" -v b="$2" -v lo="$3" -v hi="$4" 'BEGIN { r = a / b; exit !(b > 0 && r >= lo && r <= hi) }' ||
    { echo "$5: $1 / $2, want $3 to $4" >&2; exit 1; }
}

# The running table (STYLE.md, The promise): the rows so far as chapter 7
# left them, and chapter 8's row from this run, its "× naive" the naive
# replay's median divided by the owner replay's (waits: spin, then yield),
# both timed in one process.
R_NAIVE=$(med "$RAW/$CH-replay.txt" "naive replay")
R_RINGS=$(med "$RAW/$CH-replay.txt" "rings, mine 0.75")
R_FAST=$(med "$RAW/$CH-replay.txt" "one owner, yield")
R_BUSY=$(busy "$RAW/$CH-replay.txt" "one owner, yield")
J_NAIVE=$(med "$RAW/$CH-java-replay.txt" "naive replay")
J_RINGS=$(med "$RAW/$CH-java-replay.txt" "rings, mine 0.75")
J_FAST=$(med "$RAW/$CH-java-replay.txt" "one owner, yield")
J_BUSY=$(busy "$RAW/$CH-java-replay.txt" "one owner, yield")
R_X=$(awk -v a="$R_NAIVE" -v b="$R_FAST" 'BEGIN { printf "%.1f", a / b }')
J_X=$(awk -v a="$J_NAIVE" -v b="$J_FAST" 'BEGIN { printf "%.1f", a / b }')
{ header "the running table after chapter 8, from ch07-table.txt, $CH-replay.txt and $CH-java-replay.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: rows 1 to 7 as chapter 7 left them; row 8's is this run's naive median divided by its owner replay's (waits: spin, then yield)"
  echo "# (Rust: naive $R_NAIVE, rings $R_RINGS, one owner $R_FAST at $R_BUSY cores busy;"
  echo "#  Java: naive $J_NAIVE, rings $J_RINGS, one owner $J_FAST at $J_BUSY cores busy)"
  grep '^|' "$RAW/ch07-table.txt"
  echo "| 8 | one owner for the book, the statistics kept by each lane; waits spin, then yield | $R_FAST | $R_X | $J_FAST | $J_X |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.8\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch08-test.txt: a test binary did not pass" >&2
  exit 1
fi
fixed "$RAW/$CH-byhand.txt" '^§8\.1 the gate: the slowest of the readers, min\(6, 4\) = 4$'
# the day and the digests
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
O=$RAW/$CH-owner.txt
fixed "$O" '^100000 ticks; digest a66bc139e9923bdb \(naive replay\)$'
fixed "$O" '^digest a66bc139e9923bdb \(one writer\)$'
for h in "Mutex" "compare-and-swap"; do
  fixed "$O" "^digest a66bc139e9923bdb \\(4 threads, $h, in turn\\): the same answer; 1480 crossed"
  # with no turn the threads put the day out of order: a different answer
  fixed "$O" "^digest [0-9a-f]{16} \\(4 threads, $h, free\\): DIFFERENT answer"
done
R=$RAW/$CH-replay.txt
fixed "$R" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
fixed "$R" '^digest a66bc139e9923bdb$'
for r in "4 lanes, one ledger, Mutex" "4 lanes, one ledger, compare-and-swap" "one owner, chapter 7's loop" \
  "one owner, spin" "one owner, yield" "one owner, park"; do
  fixed "$R" "^digest $r a66bc139e9923bdb\$"
done
JO=$RAW/$CH-java-owner.txt
fixed "$JO" '^digest a66bc139e9923bdb \(one writer; naive a66bc139e9923bdb\)$'
for h in synchronized ReentrantLock compareAndSet; do
  fixed "$JO" "^digest a66bc139e9923bdb \\(4 threads, $h, in turn\\): the same answer; 1480 crossed"
  fixed "$JO" "^digest [0-9a-f]{16} \\(4 threads, $h, free\\): DIFFERENT answer"
done
JR=$RAW/$CH-java-replay.txt
fixed "$JR" '^digest a66bc139e9923bdb \(naive\)$'
fixed "$JR" '^digest a66bc139e9923bdb \(rings, mine 0\.75\)$'
for w in loop spin yield park; do
  fixed "$JR" "^digest a66bc139e9923bdb \\(one owner, $w\\)\$"
done
if [ "$(uname -m)" = arm64 ] || [ "$(uname -m)" = aarch64 ]; then
  # Rust's spin hint is isb on arm64; JDK 25 makes onSpinWait a yield there
  grep -q -E '^    isb' "$RAW/$CH-asm.txt" ||
    { echo "ch08-asm.txt: spin_until has no isb" >&2; exit 1; }
  fixed "$RAW/$CH-java-flags.txt" '^ccstr OnSpinWaitInst = yield '
fi
if [ -n "$BG" ]; then
  for f in wait replay; do
    fixed "$RAW/$CH-$f-ecores.txt" '\[E cores\]$'
  done
  fixed "$RAW/$CH-replay-ecores.txt" '^digest one owner, yield a66bc139e9923bdb$'
fi
# the waits (the book's run, P cores): park back to back about 28 times
# slower than spin and about 1 core busy; with a message every 50 µs park
# kept 0.09 cores busy and spin about 1; spin back to back 2 cores
W=$RAW/$CH-wait.txt
atleast "$(med "$W" "park, back to back")" "$(med "$W" "spin, back to back")" 5 "ch08-wait.txt: park against spin, back to back"
atleast "$(busy "$W" "spin, one every 50 µs")" "$(busy "$W" "park, one every 50 µs")" 3 "ch08-wait.txt: cores busy, spin against park, one every 50 µs"
atleast "$(busy "$W" "spin, back to back")" 1 1.6 "ch08-wait.txt: cores busy, spin back to back"
JW=$RAW/$CH-java-wait.txt
atleast "$(med "$JW" "park, back to back")" "$(med "$JW" "spin, back to back")" 5 "ch08-java-wait.txt: park against spin, back to back"
atleast "$(busy "$JW" "spin, one every 50 µs")" "$(busy "$JW" "park, one every 50 µs")" 3 "ch08-java-wait.txt: cores busy, spin against park, one every 50 µs"
# one owner against the threads that share it (the book's run: the Mutex
# in turn 5.1 times slower than one writer, compare-and-swap with no turn
# 67 times)
atleast "$(med "$O" "4 threads, Mutex, in turn")" "$(med "$O" "one writer")" 2 "ch08-owner.txt: Mutex in turn against one writer"
atleast "$(med "$O" "4 threads, compare-and-swap, in turn")" "$(med "$O" "one writer")" 2 "ch08-owner.txt: compare-and-swap in turn against one writer"
atleast "$(med "$O" "4 threads, compare-and-swap, free")" "$(med "$O" "one writer")" 10 "ch08-owner.txt: compare-and-swap free against one writer"
atleast "$(med "$JO" "4 threads, synchronized, in turn")" "$(med "$JO" "one writer")" 1.2 "ch08-java-owner.txt: synchronized in turn against one writer"
atleast "$(med "$JO" "4 threads, compareAndSet, free")" "$(med "$JO" "one writer")" 5 "ch08-java-owner.txt: compareAndSet free against one writer"
# brisk: the owner replay as fast as chapter 7's rings, within the spread
# of a busy Mac (the book's run: 1.01), and 8 times the naive replay.
# Elsewhere the band is wider, 0.7 to 1.4: on Linux arm64 in a virtual
# machine with 4 cores, all busy, yield was 1.25 to 1.3 times slower than
# the rings in 3 runs of 3 (results/raw/ch08-linux-check.txt)
if [ "$(uname -s)" = Darwin ]; then
  within "$R_FAST" "$R_RINGS" 0.8 1.15 "ch08-replay.txt: one owner (yield) against the rings"
else
  within "$R_FAST" "$R_RINGS" 0.7 1.4 "ch08-replay.txt: one owner (yield) against the rings (not macOS: 0.7 to 1.4)"
fi
atleast "$R_NAIVE" "$R_FAST" 8 "ch08-replay.txt: naive against one owner"
atleast "$J_NAIVE" "$J_FAST" 4 "ch08-java-replay.txt: naive against one owner"
fixed "$RAW/$CH-table.txt" '^\| 8 \| one owner for the book, the statistics kept by each lane; waits spin, then yield \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \|$'
flagged "$RAW/$CH-wait.txt" "$RAW/$CH-owner.txt" "$RAW/$CH-replay.txt"
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
