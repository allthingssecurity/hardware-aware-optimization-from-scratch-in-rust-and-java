#!/bin/sh
# Chapter 7, "A ring between two threads": every run the chapter quotes,
# into results/raw/ch07-*.txt, then the checks: the fixed facts exactly (no
# message lost, the digests, on arm64 the stlur and ldapur that Release and
# Acquire become, and no hand-off seen out of order with Release and Acquire
# in three runs of three), the shapes with room to spare (never a time
# against a fixed number of nanoseconds). For verifiers: the chapter itself
# never asks the reader to run this script.
#   sh code/ch07-a-ring-between-two-threads/run.sh   (about 2 minutes, once built)
# The steps are the ones code/ch07-a-ring-between-two-threads/README.md
# lists. The programs use up to 4 threads (env.sh, THREADS).
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch07
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk \
  --example ch07_byhand --example ch07_litmus --example ch07_ring
EX=$CARGO_TARGET_DIR/release/examples

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch07_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch07_byhand" --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

# Step 2 (§7.1, §7.2): the hand-off test, three times: its counts change
# from run to run; what repeats is which lines are 0.
{ header "cargo run -q --release --example ch07_litmus (in code/), three times"
  for i in 1 2 3; do
    echo "# run $i"
    nice -n "$NICE" "$EX/ch07_litmus"
  done
} >"$RAW/$CH-litmus.txt"

# Step 3 (§7.2): the writer's and the reader's loops as the disassembler
# prints them, each up to its ret.
{ header "objdump -d -C --no-show-raw-insn target/release/examples/ch07_litmus | sed -n '/litmus::writer::<false>>:\$/,/ret\$/p' (and writer::<true>, reader::<false>, reader::<true>; in the book's folder)"
  for f in 'writer::<false>' 'writer::<true>' 'reader::<false>' 'reader::<true>'; do
    objdump -d -C --no-show-raw-insn "$EX/ch07_litmus" | sed -n "/litmus::$f>:\$/,/ret\$/p" |
      sed -E 's/^ *[0-9a-f]+:[[:space:]]+/    /; s/^[0-9a-f]+ </</; s/0x[0-9a-f]+ <.*>$/(address)/; s/[[:space:]]+; =[0-9]+$//'
  done
} >"$RAW/$CH-asm.txt"

# Step 4 (§7.4 to §7.7): ten million numbers through the ring, step by
# step (two million for the naive step), then through std's sync_channel;
# each run's time in order.
{ header "cargo run -q --release --example ch07_ring (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch07_ring"
} >"$RAW/$CH-ring.txt"

# Step 4b (§7.6): the batched ring, counters 128 bytes apart, 15 runs.
( RUNS=15
  BRISK_RUNS=15
  export BRISK_RUNS
  header "BRISK_RUNS=15 cargo run -q --release --example ch07_ring -- 64 128 (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch07_ring" 64 128
) >"$RAW/$CH-ring-15.txt"

# Your turn 2 (§7.11): batches of 8 and of 512.
{ header "cargo run -q --release --example ch07_ring -- 8 128, then -- 512 128 (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch07_ring" 8 128
  nice -n "$NICE" "$EX/ch07_ring" 512 128
} >"$RAW/$CH-ring-yourturn.txt"

# Step 5 (§7.8): brisk joined by rings, after the naive replay and
# chapter 6's split, in one process.
DAY=$OUT/$CH/day.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release -- replay --bench --rings day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --rings "$DAY"
} >"$RAW/$CH-replay.txt"

# Step 6 (§7.9): Tom's hand-off test, his ring against ArrayBlockingQueue,
# and his ring replay. A run with JAVA_OPTS is in a subshell (env.sh, jrun).
( header "java java/Litmus.java (in the book's folder)"
  jrun Litmus.java ) >"$RAW/$CH-java-litmus.txt"
( header "java java/RingQueue.java (in the book's folder)"
  timed_header
  jrun RingQueue.java ) >"$RAW/$CH-java-ring.txt"
JDAY=code/lab/out/$CH/day.txt
( header "java --add-modules jdk.incubator.vector java/RingReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS="--add-modules jdk.incubator.vector" jrun RingReplay.java "$JDAY" 2>&1 ) >"$RAW/$CH-java-replay.txt"

# med FILE NAME: the median ns/op of the report line "NAME: X ns/op ..."
med() { nsop "$1" "$2"; }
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

# The running table (STYLE.md, The promise): the rows so far as chapter 6
# left them, and chapter 7's row from this run, its "× naive" the naive
# replay's median divided by the ring replay's (this thread's slices 0.75
# of a helper's), both timed in one process.
R_NAIVE=$(med "$RAW/$CH-replay.txt" "naive replay")
R_SPLIT=$(med "$RAW/$CH-replay.txt" "4 threads, counters padded")
R_FAST=$(med "$RAW/$CH-replay.txt" "rings, mine 0.75")
J_NAIVE=$(med "$RAW/$CH-java-replay.txt" "naive replay")
J_SPLIT=$(med "$RAW/$CH-java-replay.txt" "4 threads, counters padded")
J_FAST=$(med "$RAW/$CH-java-replay.txt" "rings, mine 0.75")
R_X=$(awk -v a="$R_NAIVE" -v b="$R_FAST" 'BEGIN { printf "%.1f", a / b }')
J_X=$(awk -v a="$J_NAIVE" -v b="$J_FAST" 'BEGIN { printf "%.1f", a / b }')
{ header "the running table after chapter 7, from ch06-table.txt, $CH-replay.txt and $CH-java-replay.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: rows 1 to 6 as chapter 6 left them; row 7's is this run's naive median divided by its ring replay's (mine 0.75)"
  echo "# (Rust: naive $R_NAIVE, 4 threads padded $R_SPLIT, rings $R_FAST;"
  echo "#  Java: naive $J_NAIVE, 4 threads padded $J_SPLIT, rings $J_FAST)"
  grep '^|' "$RAW/ch06-table.txt"
  echo "| 7 | the day dealt to 4 threads in slices, three joined to the book by rings | $R_FAST | $R_X | $J_FAST | $J_X |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.7\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch07-test.txt: a test binary did not pass" >&2
  exit 1
fi
fixed "$RAW/$CH-byhand.txt" '^§7\.3 a ring of 4: message 5 in slot 5 & 3 = 1, 6 in 2, 7 in 3, 8 in 0$'
# no message lost, through every ring and queue
RLOST="^10,000,000 messages a run \\(2,000,000 for naive\\), 1024 slots; every run's sum checked \\(49,999,995,000,000 and 1,999,999,000,000\\): none lost\$"
for f in ring ring-15 ring-yourturn; do
  fixed "$RAW/$CH-$f.txt" "$RLOST"
done
fixed "$RAW/$CH-java-ring.txt" "^10,000,000 messages a run, 1024 slots; every run's sum 49,999,995,000,000: none lost\$"
# the day and the digests
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
fixed "$RAW/$CH-replay.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
fixed "$RAW/$CH-replay.txt" '^digest a66bc139e9923bdb$'
for r in "two threads, batch 1" "two threads, batch 64" "rings, mine 0" "rings, mine 1" "rings, mine 0.75" "rings, mine 0.6"; do
  fixed "$RAW/$CH-replay.txt" "^digest $r a66bc139e9923bdb\$"
done
fixed "$RAW/$CH-java-replay.txt" '^digest a66bc139e9923bdb \(naive\)$'
fixed "$RAW/$CH-java-replay.txt" '^digest a66bc139e9923bdb \(4 threads\)$'
fixed "$RAW/$CH-java-replay.txt" '^digest a66bc139e9923bdb \(rings, mine 0\.0\)$'
fixed "$RAW/$CH-java-replay.txt" '^digest a66bc139e9923bdb \(rings, mine 0\.75\)$'
L=$RAW/$CH-litmus.txt
JL=$RAW/$CH-java-litmus.txt
fixed "$L" '^10,000,000 hand-offs a run; each run is one writer and one reader$'
if [ "$(uname -m)" = arm64 ] || [ "$(uname -m)" = aarch64 ]; then
  # Release and Acquire as one instruction each: stlur (store-release) and
  # ldapur (load-acquire); Relaxed as plain str and ldr
  A=$RAW/$CH-asm.txt
  # (GNU objdump, on Linux, writes #0x80 as #128)
  sed -n '/writer::<false>>:$/,/ret$/p' "$A" | grep -q -E '^    str[[:space:]]+x9, \[x8, #(0x80|128)\]' ||
    { echo "ch07-asm.txt: writer::<false> stores FLAG without a plain str" >&2; exit 1; }
  sed -n '/writer::<true>>:$/,/ret$/p' "$A" | grep -q -E '^    stl(u)?r[[:space:]]' ||
    { echo "ch07-asm.txt: writer::<true> has no stlur" >&2; exit 1; }
  sed -n '/reader::<false>>:$/,/ret$/p' "$A" | grep -q -E '^    lda' &&
    { echo "ch07-asm.txt: reader::<false> has an acquire load" >&2; exit 1; }
  # (Rust's Linux build for arm64 assumes no RCpc and uses ldar, the
  # older and stronger acquire load, where the Mac's uses ldapur)
  sed -n '/reader::<true>>:$/,/ret$/p' "$A" | grep -q -E '^    (ldap(u)?r|ldar)[[:space:]]' ||
    { echo "ch07-asm.txt: reader::<true> has no ldapur" >&2; exit 1; }
  # Release with Acquire: no hand-off out of order in any of three runs (0
  # seen is not a proof; the book says so); Relaxed with Relaxed: some, in
  # at least one run. Java the same.
  [ "$(grep -c '^store Release, load Acquire: [0-9,]* reads, 0 saw FLAG ahead of DATA' "$L")" = 3 ] ||
    { echo "ch07-litmus.txt: Release with Acquire saw a hand-off out of order" >&2; exit 1; }
  grep -q -E '^store Relaxed, load Relaxed: [0-9,]+ reads, [1-9][0-9,]* saw' "$L" ||
    { echo "ch07-litmus.txt: Relaxed with Relaxed never saw one out of order" >&2; exit 1; }
  fixed "$JL" '^store release, load acquire: [0-9,]+ reads, 0 saw FLAG ahead of DATA'
  grep -q -E '^store opaque, load opaque: [0-9,]+ reads, [1-9][0-9,]* saw' "$JL" ||
    { echo "ch07-java-litmus.txt: opaque with opaque never saw one out of order" >&2; exit 1; }
fi
# the ring's shapes (the book's runs: naive 51 times slower than batched
# and 21 times slower than cached; cached with the counters 128 bytes apart
# 14 times slower than batched; sync_channel 5.0 times; batched the same
# with the counters 8 or 128 bytes apart, 1.01)
G=$RAW/$CH-ring.txt
atleast "$(med "$G" "naive, 128 bytes apart")" "$(med "$G" "batch 64, 128 bytes apart")" 8 "ch07-ring.txt: naive against batched"
atleast "$(med "$G" "naive, 128 bytes apart")" "$(med "$G" "cached, 8 bytes apart")" 5 "ch07-ring.txt: naive against cached"
atleast "$(med "$G" "cached, 128 bytes apart")" "$(med "$G" "batch 64, 128 bytes apart")" 2 "ch07-ring.txt: cached 128 apart against batched"
atleast "$(med "$G" "std sync_channel")" "$(med "$G" "batch 64, 128 bytes apart")" 1.5 "ch07-ring.txt: sync_channel against batched"
within "$(med "$G" "batch 64, 8 bytes apart")" "$(med "$G" "batch 64, 128 bytes apart")" 0.4 2.5 "ch07-ring.txt: batched, 8 against 128 bytes apart"
# Tom's ring: naive and ArrayBlockingQueue well behind his batched ring
# (the book's run: 28 and 59 times)
JG=$RAW/$CH-java-ring.txt
atleast "$(med "$JG" "naive")" "$(med "$JG" "batch 64")" 5 "ch07-java-ring.txt: naive against batch 64"
atleast "$(med "$JG" "ArrayBlockingQueue")" "$(med "$JG" "batch 64")" 5 "ch07-java-ring.txt: ArrayBlockingQueue against batch 64"
# brisk: two threads in a pipeline about as slow as one (the book's run:
# 45.1 ns, 3.2 times the 4-thread split); the rings ahead of the split with
# the same parsing threads, 3 and 4 (the book's runs: 1.17 to 1.18 and 1.08
# to 1.13 times), and 15 times the naive replay
R=$RAW/$CH-replay.txt
atleast "$(med "$R" "two threads, batch 64")" "$R_SPLIT" 2 "ch07-replay.txt: two threads against the 4-thread split"
atleast "$(med "$R" "3 threads, counters padded")" "$(med "$R" "rings, mine 0")" 1.05 "ch07-replay.txt: 3-thread split against rings, mine 0"
atleast "$R_SPLIT" "$R_FAST" 1.05 "ch07-replay.txt: 4-thread split against rings, mine 0.75"
atleast "$R_NAIVE" "$R_FAST" 8 "ch07-replay.txt: naive against rings"
# Tom's ring replay: reported, checked only against his naive replay (the
# book's run: 8.2 times); it loses to his split, which the book says
atleast "$J_NAIVE" "$J_FAST" 4 "ch07-java-replay.txt: naive against rings"
fixed "$RAW/$CH-table.txt" '^\| 7 \| the day dealt to 4 threads in slices, three joined to the book by rings \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \|$'
flagged "$RAW/$CH"-*.txt
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
