#!/bin/sh
# Chapter 6, "Two cores, one line": every run the chapter quotes, into
# results/raw/ch06-*.txt, then the checks: the fixed facts exactly (no add
# lost, the digests, each worker's counts, the bytes of Java's counter
# objects, ldadd in the add loop on arm64), the shapes with room to spare
# (never a time against a fixed number of nanoseconds). For verifiers: the
# chapter itself never asks the reader to run this script.
#   sh code/ch06-two-cores-one-line/run.sh        (about 1 minute, once built)
# The steps are the ones code/ch06-two-cores-one-line/README.md lists. The
# programs use up to 4 threads (env.sh, THREADS).
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch06
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk \
  --example ch06_byhand --example ch06_share
EX=$CARGO_TARGET_DIR/release/examples

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch06_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch06_byhand" --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

# The clock, for turning cycles into nanoseconds by hand (§6.3).
{ header "cargo run -q --release -- meter (in code/)"
  nice -n "$NICE" "$BRISK" meter; } >"$RAW/$CH-meter.txt"

# Step 2 (§6.2, §6.4): threads adding to counters of their own, 0 to 256
# bytes apart; one thread alone.
{ header "cargo run -q --release --example ch06_share (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch06_share"
} >"$RAW/$CH-share.txt"

# Step 3 (§6.2): the add loop as the disassembler prints it, up to its ret.
{ header "objdump -d -C --no-show-raw-insn target/release/examples/ch06_share | grep -A 6 'share::add_n>:\$' (in the book's folder)"
  objdump -d -C --no-show-raw-insn "$EX/ch06_share" | grep -A 6 'share::add_n>:$' |
    sed -E 's/^ *[0-9a-f]+:[[:space:]]+/    /; s/^[0-9a-f]+ </</; s/0x[0-9a-f]+ <[^>]*>/(address)/; s/[[:space:]]+; =[0-9]+$//'
} >"$RAW/$CH-asm.txt"

# Step 3b (§6.4): 4 threads 64 and 128 bytes apart, 15 runs each, every
# run's time in order.
( RUNS=15
  BRISK_RUNS=15
  export BRISK_RUNS
  header "BRISK_RUNS=15 cargo run -q --release --example ch06_share -- 4 64, then -- 4 128 (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch06_share" 4 64
  nice -n "$NICE" "$EX/ch06_share" 4 128
) >"$RAW/$CH-share-15.txt"

# Your turn 2 (§6.8): two threads 32 and 96 bytes apart.
{ header "cargo run -q --release --example ch06_share -- 2 32, then -- 2 96 (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch06_share" 2 32
  nice -n "$NICE" "$EX/ch06_share" 2 96
} >"$RAW/$CH-share-yourturn.txt"

# Step 4 (§6.1, §6.5): brisk's parse on 4 threads, after the naive replay
# and chapter 5's, in one process.
DAY=$OUT/$CH/day.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release -- replay --bench --threads 4 day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --threads 4 "$DAY"
} >"$RAW/$CH-replay.txt"
# Step 4b (§6.1): the same replay three more times, the one-thread scan and
# the counters side by side only: side by side ran from about a third
# faster than one thread to about a third slower, from run to run.
{ header "cargo run -q --release -- replay --bench --threads 4 day.txt, three more times (in code/), trimmed to two lines a run" "$DAY"
  timed_header
  for k in 2 3 4; do
    echo "# run $k"
    nice -n "$NICE" "$BRISK" replay --bench --threads 4 "$DAY" |
      grep -E '^(scan replay|4 threads, counters side by side):'
  done
} >"$RAW/$CH-replay-more.txt"

# Step 5 (§6.6): Tom's counters, without and with -XX:-RestrictContended.
# A run with JAVA_OPTS is in a subshell (env.sh, jrun).
XP="--add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED"
( header "java $XP java/FalseShare.java (in the book's folder)"
  timed_header
  JAVA_OPTS="$XP" jrun FalseShare.java ) >"$RAW/$CH-java-share.txt"
( header "java $XP -XX:-RestrictContended java/FalseShare.java (in the book's folder)"
  timed_header
  JAVA_OPTS="$XP -XX:-RestrictContended" jrun FalseShare.java ) >"$RAW/$CH-java-contended.txt"

# Step 6 (§6.6): Tom's split replay (the Vector API's module is named on
# the command line; the JVM's warning goes to stderr, kept here).
JDAY=code/lab/out/$CH/day.txt
( header "java --add-modules jdk.incubator.vector java/SplitReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS="--add-modules jdk.incubator.vector" jrun SplitReplay.java "$JDAY" 2>&1 ) >"$RAW/$CH-java-replay.txt"

# med FILE NAME: the median ns/op of the report line "NAME: X ns/op ..."
med() { nsop "$1" "$2"; }
# cyc FILE NAME, ins FILE NAME: the cycles/op and instructions/op of a
# Rust report line
# (with no counters, cyc gives the median ns/op: on one machine at one
# clock the ratios are the same)
cyc() {
  counters || { nsop "$1" "$2"; return; }
  awk -v n="$2: " 'index($0, n) == 1 { sub(/ cycles\/op.*/, ""); sub(/.* /, ""); print; exit }' "$1"
}
ins() {
  awk -v n="$2: " 'index($0, n) == 1 { sub(/ instructions\/op.*/, ""); sub(/.* /, ""); print; exit }' "$1"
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

# The running table (STYLE.md, The promise): the rows so far as chapter 5
# left them, and chapter 6's row from this run, its "× naive" the naive
# replay's median divided by the padded 4-thread replay's, both timed in
# one process.
R_NAIVE=$(med "$RAW/$CH-replay.txt" "naive replay")
R_PREV=$(med "$RAW/$CH-replay.txt" "scan replay")
R_SIDE=$(med "$RAW/$CH-replay.txt" "4 threads, counters side by side")
R_FAST=$(med "$RAW/$CH-replay.txt" "4 threads, counters padded")
J_NAIVE=$(med "$RAW/$CH-java-replay.txt" "naive replay")
J_ONE=$(med "$RAW/$CH-java-replay.txt" "1 thread, counters padded")
J_SIDE=$(med "$RAW/$CH-java-replay.txt" "4 threads, counters side by side")
J_FAST=$(med "$RAW/$CH-java-replay.txt" "4 threads, counters padded")
R_X=$(awk -v a="$R_NAIVE" -v b="$R_FAST" 'BEGIN { printf "%.1f", a / b }')
J_X=$(awk -v a="$J_NAIVE" -v b="$J_FAST" 'BEGIN { printf "%.1f", a / b }')
{ header "the running table after chapter 6, from ch05-table.txt, $CH-replay.txt and $CH-java-replay.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: rows 1 to 5 as chapter 5 left them; row 6's is this run's naive median divided by its 4-thread padded median"
  echo "# (Rust: naive $R_NAIVE, scan $R_PREV, 4 threads side by side $R_SIDE, padded $R_FAST;"
  echo "#  Java: naive $J_NAIVE, 1 thread $J_ONE, 4 threads side by side $J_SIDE, padded $J_FAST)"
  grep '^|' "$RAW/ch05-table.txt"
  echo "| 6 | the parse on 4 threads, each counting on its own 128-byte block | $R_FAST | $R_X | $J_FAST | $J_X |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.6\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch06-test.txt: a test binary did not pass" >&2
  exit 1
fi
fixed "$RAW/$CH-byhand.txt" '^§6\.5 3 counters × 8 bytes = 24 bytes a worker; 4 workers × 24 = 96 bytes, inside one 128-byte block$'
# no add is ever lost, at any distance
fixed "$RAW/$CH-share.txt" '^each thread added 5,000,000 times; no add was lost$'
fixed "$RAW/$CH-share-yourturn.txt" '^each thread added 5,000,000 times; no add was lost$'
fixed "$RAW/$CH-java-share.txt" '^each thread added 10,000,000 times; no add was lost$'
fixed "$RAW/$CH-java-contended.txt" '^each thread added 10,000,000 times; no add was lost$'
# the day, the digests, and each worker's piece (fixed by the day and the cut)
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
fixed "$RAW/$CH-replay.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
fixed "$RAW/$CH-replay.txt" '^digest a66bc139e9923bdb$'
for l in "counters side by side" "counters padded" "counted locally"; do
  fixed "$RAW/$CH-replay.txt" "^digest 4 threads, $l a66bc139e9923bdb\$"
  fixed "$RAW/$CH-java-replay.txt" "^digest a66bc139e9923bdb \\(4 threads, $l\\)\$"
done
for f in "$RAW/$CH-replay.txt" "$RAW/$CH-java-replay.txt"; do
  fixed "$f" '^worker 1: 25,219 ticks, 20,255 quotes, 4,964 trades$'
  fixed "$f" '^worker 2: 24,929 ticks, 19,953 quotes, 4,976 trades$'
  fixed "$f" '^worker 3: 24,930 ticks, 19,986 quotes, 4,944 trades$'
  fixed "$f" '^worker 4: 24,922 ticks, 19,992 quotes, 4,930 trades$'
done
fixed "$RAW/$CH-java-replay.txt" '^digest a66bc139e9923bdb \(naive\)$'
# the bytes of Tom's counter objects (default headers): @Contended is
# ignored without the flag, and pads 128 bytes on each side with it
fixed "$RAW/$CH-java-share.txt" '^bytes an object: AtomicLong 24, padded by hand 144, @Contended 24$'
fixed "$RAW/$CH-java-contended.txt" '^bytes an object: AtomicLong 24, padded by hand 144, @Contended 280$'
fixed "$RAW/$CH-java-contended.txt" 'RestrictContended'
S=$RAW/$CH-share.txt
counters || true
if [ "$(uname -m)" = arm64 ] || [ "$(uname -m)" = aarch64 ]; then
  # the add loop: one ldadd, a subtract and a branch, on arm64
  # (Linux: Rust's default arm64 build does not assume LSE and calls the
  # helper __aarch64_ldadd8_relax, which runs the same ldadd; grep -A 6
  # stops before the call there, so look in the whole function)
  { grep -q -E '^    ldadd' "$RAW/$CH-asm.txt" ||
    objdump -d -C --no-show-raw-insn "$EX/ch06_share" | sed -n '/share::add_n>:$/,/ret$/p' |
      grep -q '__aarch64_ldadd8'; } ||
    { echo "ch06-asm.txt: add_n has no ldadd" >&2; exit 1; }
  # the instructions an add: fixed counts of the Mac's build (on Linux the
  # call to the helper makes about 10)
  if counters && [ "$(uname -s)" = Darwin ]; then
    within "$(ins "$S" "1 thread alone")" 3 0.99 1.02 "ch06-share.txt: 1 thread, instructions an add"
    # contended rounds count a little more (a reader's runs: 6.13 to 6.21
    # on two threads, 12.8 to 13.2 on four)
    within "$(ins "$S" "2 threads, 8 bytes apart")" 6 0.99 1.06 "ch06-share.txt: 2 threads, instructions a round"
    within "$(ins "$S" "4 threads, 8 bytes apart")" 12 0.99 1.15 "ch06-share.txt: 4 threads, instructions a round"
  fi
fi
# the shapes (the book's runs: 8 bytes apart 4.0 times slower than 128
# with 2 threads, 12 to 15 times with 4; one counter about the same as 8
# bytes apart; 128 apart as fast as one thread alone)
atleast "$(med "$S" "2 threads, 8 bytes apart")" "$(med "$S" "2 threads, 128 bytes apart")" 2 "ch06-share.txt: 2 threads, 8 against 128 bytes apart"
atleast "$(med "$S" "4 threads, 8 bytes apart")" "$(med "$S" "4 threads, 128 bytes apart")" 5 "ch06-share.txt: 4 threads, 8 against 128 bytes apart"
within "$(med "$S" "2 threads, one counter")" "$(med "$S" "2 threads, 8 bytes apart")" 0.6 1.6 "ch06-share.txt: one counter against 8 bytes apart"
within "$(med "$S" "2 threads, 128 bytes apart")" "$(med "$S" "1 thread alone")" 0.7 1.4 "ch06-share.txt: 128 bytes apart against one thread"
within "$(med "$S" "4 threads, 256 bytes apart")" "$(med "$S" "4 threads, 128 bytes apart")" 0.8 1.25 "ch06-share.txt: 256 against 128 bytes apart"
Y=$RAW/$CH-share-yourturn.txt
within "$(med "$RAW/$CH-share-15.txt" "4 threads, 128 bytes apart")" "$(med "$S" "4 threads, 128 bytes apart")" 0.7 1.4 "ch06-share-15.txt: 128 bytes apart, 15 runs against 7"
atleast "$(med "$Y" "2 threads, 32 bytes apart")" "$(med "$Y" "2 threads, 96 bytes apart")" 2 "ch06-share-yourturn.txt: 32 against 96 bytes apart"
# brisk: 4 threads with padded counters well ahead of one thread and of
# the counters side by side (the book's runs: 3.2 to 3.4 times and 2.9
# to 4.1 times); counting locally about the same as padded; the padded
# replay's cycles a tick about the one-thread replay's
R=$RAW/$CH-replay.txt
atleast "$R_PREV" "$R_FAST" 1.8 "ch06-replay.txt: scan against 4 threads padded"
atleast "$R_SIDE" "$R_FAST" 1.8 "ch06-replay.txt: side by side against padded"
# with the counters side by side, four threads anywhere from about a
# third faster than the one-thread scan to about a third slower, as the
# counters land and as the rest of the machine runs (the book's runs: 1.19
# times faster once, 1.34 and 1.36 times slower in others; a re-measure on
# a busier Mac, faster in four runs of four; Linux arm64 in a virtual
# machine, 1.18 to 1.35 times faster in eight runs of nine): a two-sided
# band, scan / side by side between 0.6 and 1.5
within "$R_PREV" "$R_SIDE" 0.6 1.5 "ch06-replay.txt: scan against 4 threads side by side"
M=$RAW/$CH-replay-more.txt
for k in 1 2 3; do
  within "$(grep '^scan replay: ' "$M" | sed -n "${k}p" | sed -E 's/^[^:]*: ([0-9.]+) .*/\1/')" \
    "$(grep '^4 threads, counters side by side: ' "$M" | sed -n "${k}p" | sed -E 's/^[^:]*: ([0-9.]+) .*/\1/')" \
    0.6 1.5 "ch06-replay-more.txt: run $((k + 1)), scan against 4 threads side by side"
done
within "$(med "$R" "4 threads, counted locally")" "$R_FAST" 0.8 1.25 "ch06-replay.txt: locally against padded"
# (the meter's cycles are every thread's added together: checks on cycles
# alone, which a time cannot stand in for)
if counters; then
  within "$(cyc "$R" "4 threads, counters padded")" "$(cyc "$R" "scan replay")" 0.8 1.3 "ch06-replay.txt: cycles a tick, padded against scan"
  atleast "$(cyc "$R" "4 threads, counters side by side")" "$(cyc "$R" "4 threads, counters padded")" 1.5 "ch06-replay.txt: cycles a tick, side by side against padded"
fi
atleast "$R_NAIVE" "$R_FAST" 6 "ch06-replay.txt: naive against 4 threads padded"
# Java: the JIT keeps the plain fields in registers (about 0 ns); two
# slots of one array 8 bytes apart slower than 128 apart; @Contended as
# fast as padding by hand with the flag (the book's runs: 4.0 to 4.3
# times, and 1.0). Two AtomicLongs made one after the other, and
# @Contended without the flag, land where the JVM puts them: their medians
# are reported, never checked.
JS=$RAW/$CH-java-share.txt
JC=$RAW/$CH-java-contended.txt
atleast "$(med "$JS" "AtomicLong, padded by hand")" "$(med "$JS" "plain long fields, side by side")" 20 "ch06-java-share.txt: plain fields (the JIT) against padded atomics"
for f in "$JS" "$JC"; do
  atleast "$(med "$f" "AtomicLongArray, 8 bytes apart")" "$(med "$f" "AtomicLongArray, 128 bytes apart")" 1.8 "$(basename "$f"): 8 against 128 bytes apart"
done
within "$(med "$JC" "AtomicLong, @Contended")" "$(med "$JC" "AtomicLong, padded by hand")" 0.7 1.4 "ch06-java-contended.txt: @Contended against padded by hand"
# Tom's split replay: 4 threads padded well ahead of 1 thread and of side
# by side (the book's runs: 3.4 to 3.6 and 2.4 to 3.8 times); counting
# locally about the same as padded
atleast "$J_ONE" "$J_FAST" 1.8 "ch06-java-replay.txt: 1 thread against 4 threads padded"
atleast "$J_SIDE" "$J_FAST" 1.5 "ch06-java-replay.txt: side by side against padded"
within "$(med "$RAW/$CH-java-replay.txt" "4 threads, counted locally")" "$J_FAST" 0.8 1.25 "ch06-java-replay.txt: locally against padded"
fixed "$RAW/$CH-table.txt" '^\| 6 \| the parse on 4 threads, each counting on its own 128-byte block \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \|$'
flagged "$RAW/$CH"-*.txt
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
