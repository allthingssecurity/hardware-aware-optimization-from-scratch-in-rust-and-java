#!/bin/sh
# Chapter 3, "Where your objects live": every run the chapter quotes, into
# results/raw/ch03-*.txt, then the checks. For verifiers: the chapter itself
# never asks the reader to run this script.
#   sh code/ch03-where-your-objects-live/run.sh        (about 15 seconds, once built)
# The steps are the ones code/ch03-where-your-objects-live/README.md lists.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch03
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk \
  --example ch03_byhand --example ch03_boxes --example ch03_layout --example ch03_store
EX=$CARGO_TARGET_DIR/release/examples

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch03_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch03_byhand" --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

# Step 1 (§3.1): the same prices in a Vec<u64> and in a Vec<Box<u64>>,
# summed in the order the boxes were made, then shuffled.
{ header "cargo run -q --release --example ch03_boxes (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch03_boxes"
} >"$RAW/$CH-boxes.txt"

# Step 2 (§3.2): sizes, alignments and where each field sits. Fixed facts
# of this compiler on a 64-bit machine.
{ header "cargo run -q --release --example ch03_layout (in code/)"
  nice -n "$NICE" "$EX/ch03_layout"
} >"$RAW/$CH-layout.txt"

# Step 3 (§3.3): the same prices in Java, as long[] and as Long[]; the
# bytes each object takes, from the thread's allocation counter.
{ header "java java/Boxes.java (in the book's folder)"
  timed_header
  jrun Boxes.java; } >"$RAW/$CH-java-boxes.txt"

# Step 4 (§3.4): the same, with compact object headers (JDK 25: off by
# default). A run with JAVA_OPTS is in a subshell (env.sh, jrun).
( header "java -XX:+UseCompactObjectHeaders java/Boxes.java (in the book's folder)"
  timed_header
  JAVA_OPTS=-XX:+UseCompactObjectHeaders jrun Boxes.java ) >"$RAW/$CH-java-boxes-compact.txt"

# Step 5 (§3.3): escape analysis turned off: the boxes that never leave
# their loop are allocated after all.
( header "java -XX:-DoEscapeAnalysis java/Boxes.java (in the book's folder)"
  timed_header
  JAVA_OPTS=-XX:-DoEscapeAnalysis jrun Boxes.java ) >"$RAW/$CH-java-noescape.txt"

# Step 6 (§3.5): the day, and the replay from the struct of arrays, with
# the naive replay timed first in the same process as the control; then
# the same from the array of structs.
DAY=$OUT/$CH/day.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release -- replay --bench --store soa day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --store soa "$DAY"
} >"$RAW/$CH-replay.txt"
{ header "cargo run -q --release -- replay --bench --store aos day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --store aos "$DAY"
} >"$RAW/$CH-replay-aos.txt"

# Step 7 (§3.5): the pass alone, and a one-field question, over the two
# shapes, for the book's day and a busy one.
{ header "cargo run -q --release --example ch03_store (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch03_store"
} >"$RAW/$CH-store.txt"

# Step 8 (§3.6): Tom's store in Java, against his naive replay.
JDAY=code/lab/out/$CH/day.txt
{ header "java java/FlatReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  jrun FlatReplay.java "$JDAY"; } >"$RAW/$CH-java-replay.txt"

# Step 9 (§3.6): the same naive replay allocates 1,081 bytes a tick in
# NaiveReplay (chapter 1) and 1,137 in FlatReplay; with escape analysis
# turned off both programs allocate the same, so the difference is an
# object the JIT removed in one program and not in the other.
( header "java -XX:-DoEscapeAnalysis java/NaiveReplay.java code/day.txt; java -XX:-DoEscapeAnalysis java/FlatReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS=-XX:-DoEscapeAnalysis jrun NaiveReplay.java "$JDAY"
  JAVA_OPTS=-XX:-DoEscapeAnalysis jrun FlatReplay.java "$JDAY" ) >"$RAW/$CH-java-replay-noescape.txt"

# Step 10 (§3.6): is each program's figure the same in every run? Six runs
# of each, the naive replay's line only. Escape analysis's proof is made
# anew in every run, so the check asks only for one of the two figures.
{ header "java java/NaiveReplay.java code/day.txt; java java/FlatReplay.java code/day.txt (in the book's folder), six times each, the naive replay's line" "$DAY"
  timed_header
  for p in NaiveReplay FlatReplay; do
    for i in 1 2 3 4 5 6; do
      echo "$p, run $i: $(jrun "$p.java" "$JDAY" | grep '^naive replay: ')"
    done
  done
} >"$RAW/$CH-java-naive-bytes.txt"

# med FILE NAME: the median ns/op of the report line "NAME: X ns/op ..."
med() { nsop "$1" "$2"; }
# bytes FILE NAME: the bytes allocated/op of the Java report line NAME
bytes() {
  awk -v n="$2: " 'index($0, n) == 1 { sub(/ bytes allocated\/op.*/, ""); sub(/.*, /, ""); print; exit }' "$1"
}

# The running table (STYLE.md, The promise): the rows so far as chapter 2
# left them, and chapter 3's row from this run, its "× naive" the naive
# replay's median divided by the store replay's, both timed in one process.
R_NAIVE=$(med "$RAW/$CH-replay.txt" "naive replay")
R_FAST=$(med "$RAW/$CH-replay.txt" "soa replay")
J_NAIVE=$(med "$RAW/$CH-java-replay.txt" "naive replay")
J_FAST=$(med "$RAW/$CH-java-replay.txt" "store replay")
R_X=$(awk -v a="$R_NAIVE" -v b="$R_FAST" 'BEGIN { printf "%.1f", a / b }')
J_X=$(awk -v a="$J_NAIVE" -v b="$J_FAST" 'BEGIN { printf "%.1f", a / b }')
{ header "the running table after chapter 3, from ch02-table.txt, $CH-replay.txt and $CH-java-replay.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: rows 1 and 2 as chapter 2 left them; row 3's is this run's naive median divided by its store median"
  echo "# (Rust: naive $R_NAIVE, soa $R_FAST; Java: naive $J_NAIVE, store $J_FAST)"
  grep '^|' "$RAW/ch02-table.txt"
  echo "| 3 | no object per tick: a store of hot and cold arrays | $R_FAST | $R_X | $J_FAST | $J_X |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.3\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch03-test.txt: a test binary did not pass" >&2
  exit 1
fi
# sizes: fixed facts of a 64-bit target
fixed "$RAW/$CH-boxes.txt" '^4,000,000 prices; size_of u64 8 bytes, size_of Box<u64> 8 bytes$'
fixed "$RAW/$CH-boxes.txt" '^sum 11999998000000 every time: yes$'
fixed "$RAW/$CH-layout.txt" '^QuoteC +\(repr\(C\)\): size 24 bytes; side at 0, price at 8, qty at 16$'
fixed "$RAW/$CH-layout.txt" '^Quote +\(Rust\): +size 16 bytes'
fixed "$RAW/$CH-layout.txt" "^brisk's Tick: +size 24 bytes"
fixed "$RAW/$CH-layout.txt" '^String +size 24 bytes, align 8$'
# the box gap is the allocator's, not a fixed fact: report it, do not check it
# the shapes: boxes in order slower than flat; shuffled much slower again
shape "$RAW/$CH-boxes.txt" "Vec<Box<u64>>, in order" "Vec<u64>" 1.3
shape "$RAW/$CH-boxes.txt" "Vec<Box<u64>>, shuffled" "Vec<Box<u64>>, in order" 4
# Java: bytes per object (fixed with these JVM settings), escape analysis
for f in java-boxes java-boxes-compact java-noescape; do
  fixed "$RAW/$CH-$f.txt" '^sum 11999998000000 every time: yes$'
  fixed "$RAW/$CH-$f.txt" '^new long\[4,000,000\]: .* 8\.00 bytes allocated/op$'
  fixed "$RAW/$CH-$f.txt" '^new Long\[4,000,000\]: .* 4\.00 bytes allocated/op$'
  shape "$RAW/$CH-$f.txt" "sum Long[], shuffled" "sum Long[], in order" 4
done
fixed "$RAW/$CH-java-boxes.txt" '^new Object\(\): .* 16\.0 bytes allocated/op$'
fixed "$RAW/$CH-java-boxes.txt" '^box into Long\[\]: .* 24\.0 bytes allocated/op$'
fixed "$RAW/$CH-java-boxes.txt" '^box and drop: .* 0\.000 bytes allocated/op$'
fixed "$RAW/$CH-java-boxes-compact.txt" '^new Object\(\): .* 8\.00 bytes allocated/op$'
fixed "$RAW/$CH-java-boxes-compact.txt" '^box into Long\[\]: .* 16\.0 bytes allocated/op$'
fixed "$RAW/$CH-java-noescape.txt" '^box and drop: .* 24\.0 bytes allocated/op$'
fixed "$RAW/$CH-java-boxes.txt" 'flags \[--add-modules=ALL-DEFAULT\]$'
fixed "$RAW/$CH-java-boxes-compact.txt" 'UseCompactObjectHeaders'
# compact headers: the in-order Long[] sum is no slower (it reads fewer bytes)
shape "$RAW/$CH-java-noescape.txt" "box and drop" "sum long[]" 2
# the replays: the naive digest from every replay
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
for f in replay replay-aos; do
  fixed "$RAW/$CH-$f.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
  fixed "$RAW/$CH-$f.txt" '^digest a66bc139e9923bdb$'
done
fixed "$RAW/$CH-replay.txt" '^digest soa store a66bc139e9923bdb$'
fixed "$RAW/$CH-replay-aos.txt" '^digest aos store a66bc139e9923bdb$'
shape "$RAW/$CH-replay.txt" "naive replay" "soa replay" 1.5
shape "$RAW/$CH-replay-aos.txt" "naive replay" "aos replay" 1.5
fixed "$RAW/$CH-store.txt" '^100,000 ticks: array of structs 2,400,000 bytes, hot arrays 1,000,000 bytes, same answer: yes$'
fixed "$RAW/$CH-store.txt" '^2,796,202 ticks: array of structs 67,108,848 bytes, hot arrays 27,962,020 bytes, same answer: yes$'
fixed "$RAW/$CH-store.txt" '^volume 105018800$'
# the one-field question reads a sixth of the bytes from the struct of arrays
shape "$RAW/$CH-store.txt" "volume, aos, 2,796,202" "volume, soa, 2,796,202" 3
# the pass is not short of bytes: the two shapes within 1.5 times of each other
_a=$(med "$RAW/$CH-store.txt" "pass, aos, 2,796,202")
_s=$(med "$RAW/$CH-store.txt" "pass, soa, 2,796,202")
awk -v a="$_a" -v s="$_s" 'BEGIN { r = a / s; exit !(r > 0.67 && r < 1.5) }' ||
  { echo "ch03-store.txt: pass aos $_a, soa $_s: want within 1.5 times" >&2; exit 1; }
for d in naive "in place" "Tick\[\]" store; do
  fixed "$RAW/$CH-java-replay.txt" "^digest a66bc139e9923bdb \($d\)$"
done
shape "$RAW/$CH-java-replay.txt" "naive replay" "store replay" 1.5
# bytes a tick: the day as one String (42.9) plus 22 a tick for the store;
# plus a 40-byte Tick and its 4-byte reference for Tick[]
between "$RAW/$CH-java-replay.txt" '^store replay: .*, ' 64.8 65.0
between "$RAW/$CH-java-replay.txt" '^Tick\[\] replay: .*, ' 86.8 87.0
# escape analysis off: the naive replay allocates the same bytes a tick in
# NaiveReplay and in FlatReplay
_nb=$(grep '^naive replay: ' "$RAW/$CH-java-replay-noescape.txt" | sed 's/.*, //' | sort -u)
[ "$(grep -c '^naive replay: ' "$RAW/$CH-java-replay-noescape.txt")" = 2 ] && [ "$(echo "$_nb" | wc -l | tr -d ' ')" = 1 ] ||
  { echo "ch03-java-replay-noescape.txt: the two naive replays allocate different bytes: $_nb" >&2; exit 1; }
# six runs of each program: every naive line is one of the two figures
[ "$(grep -c -E ': naive replay: .*, (1081|1137) bytes allocated/op$' "$RAW/$CH-java-naive-bytes.txt")" = 12 ] ||
  { echo "ch03-java-naive-bytes.txt: a naive replay allocated neither 1,081 nor 1,137 bytes a tick" >&2; exit 1; }
fixed "$RAW/$CH-table.txt" '^\| 3 \| no object per tick: a store of hot and cold arrays \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \|$'
flagged "$RAW/$CH"-*.txt
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
