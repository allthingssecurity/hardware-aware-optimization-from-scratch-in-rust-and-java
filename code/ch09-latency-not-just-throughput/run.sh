#!/bin/sh
# Chapter 9, "Latency, not just throughput": every run the chapter quotes,
# into results/raw/ch09-*.txt, then the checks: the fixed facts exactly
# (the digests of every live run, the histogram's buckets, the scan's 0
# bytes a tick in Java, G1's pauses in its log), the shapes with room to
# spare (ratios of percentiles, never a time against a fixed number of
# nanoseconds). For verifiers: the chapter itself never asks the reader to
# run this script.
#   sh code/ch09-latency-not-just-throughput/run.sh   (about 2 minutes, once built)
# The steps are the ones code/ch09-latency-not-just-throughput/README.md
# lists. The programs use 2 threads (the feed and the book), and Java's
# collector its own.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch09
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk --example ch09_byhand
EX=$CARGO_TARGET_DIR/release/examples

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch09_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch09_byhand" --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

DAY=$OUT/$CH/day.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
} >"$RAW/$CH-gen.txt"

# Step 2 (§9.4 to §9.7): the day played live, seven ways, each 7 runs
# after a warm-up: published every 64 as chapters 7 and 8 do; published at
# once with spin, yield and park; spin with chapter 1's parser; a 1 ms
# stall timed from due and from sent.
{ header "cargo run -q --release -- live --bench day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" live --bench "$DAY"
} >"$RAW/$CH-live.txt"

# Step 3 (§9.10, Your turn 2): published at once, the book's thread
# yielding, twice.
{ header "cargo run -q --release -- live --wait yield day.txt (in code/), twice" "$DAY"
  timed_header
  for i in 1 2; do
    echo "# run $i"
    nice -n "$NICE" "$BRISK" live --wait yield "$DAY"
  done
} >"$RAW/$CH-live-yourturn.txt"

# Step 4 (§9.8): Tom's live replay under G1 and under ZGC, the same heap
# for both, with the collector's and the safepoints' log. A run with
# JAVA_OPTS is in a subshell (env.sh, jrun).
JDAY=code/lab/out/$CH/day.txt
( header "java -XX:+UseG1GC -Xmx512m '-Xlog:gc,safepoint' java/LiveReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS="-XX:+UseG1GC -Xmx512m -Xlog:gc,safepoint" jrun LiveReplay.java "$JDAY" 2>&1 ) >"$RAW/$CH-java-g1.txt"
( header "java -XX:+UseZGC -Xmx512m '-Xlog:gc,safepoint' java/LiveReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS="-XX:+UseZGC -Xmx512m -Xlog:gc,safepoint" jrun LiveReplay.java "$JDAY" 2>&1 ) >"$RAW/$CH-java-zgc.txt"

# pc FILE NAME WHICH: ns of WHICH (p50, p99, p99.9, max) on the line
# "NAME: p50 125 ns, p99 295 ns, ..." (ns, µs or ms)
pc() {
  awk -v n="$2: p50 " -v w="$3" 'index($0, n) == 1 {
      $0 = substr($0, length(n) - 3)
      k = split($0, f, ", ")
      for (i = 1; i <= k; i++) {
        split(f[i], p, " ")
        if (p[1] == w) {
          m = (p[3] == "ms") ? 1e6 : (p[3] == "ns") ? 1 : 1e3
          printf "%.0f\n", p[2] * m
          exit
        }
      }
    }' "$1"
}
# atleast A B MIN WHAT: A / B >= MIN, or say WHAT and fail
atleast() {
  awk -v a="$1" -v b="$2" -v m="$3" 'BEGIN { exit !(a != "" && b > 0 && a / b >= m) }' ||
    { echo "$4: $1 / $2, want at least $3 times" >&2; exit 1; }
}

# The running table (STYLE.md, The promise): the rows so far as chapter 8
# left them, and chapter 9's row from this run. Row 9 is latency: the p99
# of 700,000 ticks' waits from due to booked, played live with a tick due
# every µs, published whenever the feed's thread is about to wait, the
# book's thread spinning. Its "× naive" is the p99 of the same live replay
# published every 64, as chapters 7 and 8 publish, divided by row 9's, in
# one process (Java: under G1, the default collector).
L=$RAW/$CH-live.txt
G=$RAW/$CH-java-g1.txt
Z=$RAW/$CH-java-zgc.txt
R64=$(pc "$L" "published every 64, spin" p99)
R1=$(pc "$L" "published at once, spin" p99)
J64=$(pc "$G" "published every 64, scan" p99)
J1=$(pc "$G" "published at once, scan" p99)
R_X=$(awk -v a="$R64" -v b="$R1" 'BEGIN { printf "%.0f", a / b }')
J_X=$(awk -v a="$J64" -v b="$J1" 'BEGIN { printf "%.0f", a / b }')
{ header "the running table after chapter 9, from ch08-table.txt, $CH-live.txt and $CH-java-g1.txt"
  timed_header
  echo "# rows 1 to 8: ns per tick, the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes), as chapter 8 left them"
  echo "# row 9: latency, not ns per tick: the p99 wait in ns from due to booked of 700,000 ticks (7 runs), one due every µs"
  echo "# x naive for row 9: the p99 published every 64 divided by row 9's p99, in one process"
  echo "# (Rust: every 64 $R64, at once $R1;"
  echo "#  Java under G1: every 64 $J64, at once $J1)"
  grep '^|' "$RAW/ch08-table.txt"
  echo "| 9 | live, a tick due every µs: published when the feed goes quiet, the book's thread spinning (p99 wait, ns) | $R1 | $R_X | $J1 | $J_X |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.9\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch09-test.txt: a test binary did not pass" >&2
  exit 1
fi
B=$RAW/$CH-byhand.txt
fixed "$B" '^§9\.2 the ten waits add up to 100; the average is 100 / 10 = 10$'
fixed "$B" '^§9\.3 \(1000 - 512\) / 16 = slice 30: from 992 to 1007 ns$'
fixed "$B" '^§9\.3 counters: 64 \+ 58 × 32 = 1920; × 8 bytes = 15360 bytes$'
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
# every live run's book is the naive replay's
fixed "$L" '^100,000 ticks, one due every 1,000 ns; each line: 7 runs after a warm-up'
for w in "published every 64, spin" "published at once, spin" "published at once, yield" \
  "published at once, park" "at once, spin, naive parse" "a 1 ms stall, timed from due" \
  "a 1 ms stall, timed from sent"; do
  fixed "$L" "^digest a66bc139e9923bdb \\($w\\)\$"
done
fixed "$RAW/$CH-live-yourturn.txt" '^digest a66bc139e9923bdb \(this run\)$'
for f in "$G" "$Z"; do
  for w in "published every 64, scan" "published at once, scan" "published at once, naive parse"; do
    fixed "$f" "^digest a66bc139e9923bdb \\($w\\)\$"
  done
  # Tom's scan allocates nothing
  fixed "$f" '^  timed runs from .* the parser allocated 0 bytes a tick$'
done
# G1 paused during the run; ZGC's log has collections and no G1 pause
fixed "$G" 'Pause Young \(Normal\) \(G1 Evacuation Pause\)'
fixed "$Z" 'Collection'
if grep -q 'Pause Young' "$Z"; then
  echo "ch09-java-zgc.txt: a G1 pause in ZGC's log" >&2
  exit 1
fi
# the shapes (the book's run: every 64 against at once, p50, 270 times;
# yield's p99.9 7 to 35 times spin's, park's p99 about 18 times; the stall's p99.9 timed
# from due about 1,400 times the one timed from sent; G1's p99.9 with the
# naive parse 25 times ZGC's)
atleast "$(pc "$L" "published every 64, spin" p50)" "$(pc "$L" "published at once, spin" p50)" 20 \
  "ch09-live.txt: p50, every 64 against at once"
# yield's tail against spin's on macOS only: in a virtual machine spin's own
# p99.9 is the host's interruptions (3.7 to 12.5 µs on Linux arm64 in a
# Lima VM, results/raw/ch09-linux-check.txt), no lower than yield's
if [ "$(uname -s)" = Darwin ]; then
  atleast "$(pc "$L" "published at once, yield" p99.9)" "$(pc "$L" "published at once, spin" p99.9)" 3 \
    "ch09-live.txt: p99.9, yield against spin"
else
  echo "note: yield's p99.9 against spin's not checked off macOS: a virtual machine's tail is its host's and cannot be judged" >&2
fi
atleast "$(pc "$L" "published at once, park" p99)" "$R1" 3 "ch09-live.txt: p99, park against spin"
atleast "$(pc "$L" "a 1 ms stall, timed from due" p99.9)" "$(pc "$L" "a 1 ms stall, timed from sent" p99.9)" 50 \
  "ch09-live.txt: p99.9 with the stall, from due against from sent"
atleast "$(pc "$L" "a 1 ms stall, timed from due" p99.9)" "$(pc "$L" "published at once, spin" p99.9)" 20 \
  "ch09-live.txt: p99.9, the stall timed from due against no stall"
atleast "$(pc "$G" "published every 64, scan" p50)" "$(pc "$G" "published at once, scan" p50)" 20 \
  "ch09-java-g1.txt: p50, every 64 against at once"
atleast "$(pc "$G" "published at once, naive parse" p99.9)" "$(pc "$Z" "published at once, naive parse" p99.9)" 3 \
  "ch09-java: p99.9 with the naive parse, G1 against ZGC"
atleast "$R64" "$R1" 20 "ch09-table.txt: Rust p99, every 64 against at once"
atleast "$J64" "$J1" 20 "ch09-table.txt: Java p99, every 64 against at once"
fixed "$RAW/$CH-table.txt" "^\\| 9 \\| live, a tick due every µs: published when the feed goes quiet, the book's thread spinning \\(p99 wait, ns\\) \\| [0-9]+ \\| [0-9]+ \\| [0-9]+ \\| [0-9]+ \\|\$"
# yield and park give their core back while they wait, and macOS may run
# them on an E core when they wake: their lines are often flagged, and the
# chapter says so; the other ways' lines are quoted only unflagged
if grep '\[flagged' "$L" | grep -v -e ', yield: ' -e ', park: ' | grep -q .; then
  echo "warning: $(rel "$L") has spin runs flagged off the P cores; rerun when the Mac is quieter" >&2
fi
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
