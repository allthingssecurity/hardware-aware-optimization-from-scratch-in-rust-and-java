#!/bin/sh
# Chapter 5, "Many numbers at once": every run the chapter quotes, into
# results/raw/ch05-*.txt, then the checks: the fixed facts exactly (the
# sums, the float that stops counting, the commas and line ends of the day,
# the digests, the instructions of the loops on arm64), the shapes with
# room to spare (never a time against a fixed number of nanoseconds). For
# verifiers: the chapter itself never asks the reader to run this script.
#   sh code/ch05-many-numbers-at-once/run.sh        (about 1 minute, once built)
# The steps are the ones code/ch05-many-numbers-at-once/README.md lists.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch05
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk \
  --example ch05_byhand --example ch05_chains --example ch05_sums \
  --example ch05_float --example ch05_scan
EX=$CARGO_TARGET_DIR/release/examples

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch05_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch05_byhand" --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

# Step 1 (§5.1, §5.2): one running total, then 2, 4, 8 and 16, over 4,096
# f64s inside L1.
{ header "cargo run -q --release --example ch05_chains (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch05_chains"
} >"$RAW/$CH-chains.txt"
# The same with 100 warm-up runs instead of 1: the first line's clock
# (cycles / ns) has come up to the others', and its cycles have not moved.
{ header "BRISK_WARMUP=100 cargo run -q --release --example ch05_chains (in code/)"
  echo "# runs: $RUNS after 100 warm-up runs (the median, and the fastest and slowest; BRISK_RUNS, BRISK_WARMUP)"
  echo "# timing: $TIMING_WARNING"
  BRISK_WARMUP=100 nice -n "$NICE" "$EX/ch05_chains"
} >"$RAW/$CH-chains-warm.txt"

# Step 2 (§5.3, §5.4): an f32 sum in order, with sixteen running totals,
# with NEON (one vector total and four); a u32 sum.
{ header "cargo run -q --release --example ch05_sums (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch05_sums"
} >"$RAW/$CH-sums.txt"

# Step 3 (§5.4): the two f32 sums as the disassembler prints them with -C
# (names written as Rust writes them), each function whole (the loops the
# chapter shows are inside), the addresses left out.
{ header "objdump -d -C --no-show-raw-insn target/release/examples/ch05_sums | sed -n '/simd::sum_in_order>:\$/,/^\$/p'; the same with '/simd::sum_16>:\$/,/^\$/p' (in the book's folder; README step 3's grep -A 16 shows sum_16's first 16 lines), the addresses left out"
  for f in sum_in_order sum_16; do
    objdump -d -C --no-show-raw-insn "$EX/ch05_sums" |
      awk -v f="$f" '$0 ~ "^[0-9a-f]+ <brisk::simd::" f ">:$" { on = 1; print "<brisk::simd::" f ">:"; next }
           on && /^[0-9a-f]+ </ { exit }
           on && /^ *[0-9a-f]+:[[:space:]]/ { sub(/^ *[0-9a-f]+:[[:space:]]+/, "    "); sub(/[[:space:]]+<[^>]*>$/, "");
                if ($1 ~ /^(b|b\..*|cbz|cbnz|bl)$/) sub(/0x[0-9a-f]+$/, "(address)");
                sub(/[[:space:]]+; =0$/, ""); print }'
  done
} >"$RAW/$CH-asm.txt"

# Step 4 (§5.4): where an f32 stops counting.
{ header "cargo run -q --release --example ch05_float (in code/)"
  nice -n "$NICE" "$EX/ch05_float"
} >"$RAW/$CH-float.txt"

# Step 5 (§5.5): every comma and line end of the day, three ways.
{ header "cargo run -q --release --example ch05_scan (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch05_scan"
} >"$RAW/$CH-scan.txt"

# Step 6 (§5.5): brisk's new replay, after the naive and chapter 4's, in
# one process.
DAY=$OUT/$CH/day.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release -- replay --bench --scan day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --scan "$DAY"
} >"$RAW/$CH-replay.txt"

# Step 7 (§5.6): Tom's sums, with the Vector API (an incubator module in
# JDK 25: named on the command line; the JVM's warning goes to stderr,
# kept here). A run with JAVA_OPTS is in a subshell (env.sh, jrun).
( header "java --add-modules jdk.incubator.vector java/SumVector.java (in the book's folder)"
  timed_header
  JAVA_OPTS="--add-modules jdk.incubator.vector" jrun SumVector.java 2>&1 ) >"$RAW/$CH-java-sums.txt"

# Step 8 (§5.6): Tom's scan replay, after his naive and chapter 4's.
JDAY=code/lab/out/$CH/day.txt
( header "java --add-modules jdk.incubator.vector java/ScanReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS="--add-modules jdk.incubator.vector" jrun ScanReplay.java "$JDAY" 2>&1 ) >"$RAW/$CH-java-replay.txt"
# Step 9 (§5.6): the naive replay's bytes a tick in six runs of the same
# program: chapter 3's 1,081 or 1,137, and which one can change from run
# to run (escape analysis's proof is made anew in every run).
( header "java --add-modules jdk.incubator.vector java/ScanReplay.java code/day.txt (in the book's folder), six times, the naive replay's line" "$DAY"
  timed_header
  for i in 1 2 3 4 5 6; do
    echo "run $i: $(JAVA_OPTS="--add-modules jdk.incubator.vector" jrun ScanReplay.java "$JDAY" 2>/dev/null | grep '^naive replay: ')"
  done ) >"$RAW/$CH-java-naive-bytes.txt"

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

# The running table (STYLE.md, The promise): the rows so far as chapter 4
# left them, and chapter 5's row from this run, its "× naive" the naive
# replay's median divided by the scan replay's, both timed in one process.
R_NAIVE=$(med "$RAW/$CH-replay.txt" "naive replay")
R_PREV=$(med "$RAW/$CH-replay.txt" "lookup replay")
R_FAST=$(med "$RAW/$CH-replay.txt" "scan replay")
J_NAIVE=$(med "$RAW/$CH-java-replay.txt" "naive replay")
J_PREV=$(med "$RAW/$CH-java-replay.txt" "lookup replay")
J_FAST=$(med "$RAW/$CH-java-replay.txt" "scan replay")
R_X=$(awk -v a="$R_NAIVE" -v b="$R_FAST" 'BEGIN { printf "%.1f", a / b }')
J_X=$(awk -v a="$J_NAIVE" -v b="$J_FAST" 'BEGIN { printf "%.1f", a / b }')
{ header "the running table after chapter 5, from ch04-table.txt, $CH-replay.txt and $CH-java-replay.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: rows 1 to 4 as chapter 4 left them; row 5's is this run's naive median divided by its scan median"
  echo "# (Rust: naive $R_NAIVE, lookup $R_PREV, scan $R_FAST; Java: naive $J_NAIVE, lookup $J_PREV, scan $J_FAST)"
  grep '^|' "$RAW/ch04-table.txt"
  echo "| 5 | commas and line ends found 16 bytes at a time | $R_FAST | $R_X | $J_FAST | $J_X |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.5\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch05-test.txt: a test binary did not pass" >&2
  exit 1
fi
# the sums: fixed by the numbers, the same from every loop
fixed "$RAW/$CH-chains.txt" '^4,096 numbers, 32,768 bytes, sum 6142\.5, the same from every loop: yes$'
fixed "$RAW/$CH-chains-warm.txt" '^4,096 numbers, 32,768 bytes, sum 6142\.5, the same from every loop: yes$'
fixed "$RAW/$CH-sums.txt" '^16,384 numbers, 65,536 bytes, sums \[24573\.0, 24573\.0, 24573\.0, 24573\.0\], u32 sum 49146$'
# the float that stops counting, and the 2^26 trap (IEEE 754 single
# precision: the same on every machine)
fixed "$RAW/$CH-float.txt" '^1\.0 added 20,000,000 times: 16777216$'
fixed "$RAW/$CH-float.txt" '^f64, in order \(exact\): 100663293$'
fixed "$RAW/$CH-float.txt" '^f32, in order: 67108864$'
fixed "$RAW/$CH-float.txt" '^f32, 16 running totals: 100663288$'
fixed "$RAW/$CH-java-sums.txt" '^67,108,864 floats: in order 67108864\.0, 4 running totals 103539376\.0, '
# the day's commas and line ends; the digests
fixed "$RAW/$CH-scan.txt" '^100,000 ticks, 4,290,693 bytes: 600,003 commas and line ends, the same from every scan: yes$'
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
fixed "$RAW/$CH-replay.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
fixed "$RAW/$CH-replay.txt" '^digest a66bc139e9923bdb$'
fixed "$RAW/$CH-replay.txt" '^digest scan a66bc139e9923bdb$'
fixed "$RAW/$CH-java-replay.txt" '^600,003 commas and line ends, the same from both scans: yes$'
for d in naive lookup scan; do
  fixed "$RAW/$CH-java-replay.txt" "^digest a66bc139e9923bdb \($d\)$"
done
fixed "$RAW/$CH-java-sums.txt" 'flags \[--add-modules=jdk\.incubator\.vector'
fixed "$RAW/$CH-java-sums.txt" '^WARNING: Using incubator modules: jdk\.incubator\.vector$'
fixed "$RAW/$CH-java-sums.txt" '^sums: 24573\.0 24573\.0 24573\.0 24573\.0, int sum 49146$'
# Java's bytes a tick: the day as one String (42.9), the store (22) and
# the positions of the commas and line ends (6 ints, 24): 88.9
between "$RAW/$CH-java-replay.txt" '^scan replay: .*, ' 88.8 89.0
C=$RAW/$CH-chains.txt
U=$RAW/$CH-sums.txt
counters || true
if [ "$(uname -m)" = arm64 ] || [ "$(uname -m)" = aarch64 ]; then
  fixed "$RAW/$CH-java-sums.txt" '^species: Species\[float, 4, S_128_BIT\]$'
  fixed "$RAW/$CH-float.txt" '^f32, NEON, 4 vector totals: 100663296$'
  fixed "$RAW/$CH-java-sums.txt" ', 4 vector totals 100663296\.0$'
  # the loops' instructions: fixed counts of the Mac's build (Linux's
  # arm64 build makes other loops: 2.25 a number in order, 0.56 with
  # sixteen totals, read from its disassembly)
  if counters && [ "$(uname -s)" = Darwin ]; then
    within "$(ins "$C" "1 running total")" 4 0.99 1.01 "ch05-chains.txt: 1 running total, instructions a number"
    within "$(ins "$U" "f32, in order")" 2 0.99 1.01 "ch05-sums.txt: in order, instructions a number"
    within "$(ins "$U" "f32, 16 running totals")" 0.5 0.98 1.02 "ch05-sums.txt: 16 totals, instructions a number"
    within "$(ins "$U" "f32, NEON, 1 vector total")" 1 0.99 1.01 "ch05-sums.txt: NEON 1 total, instructions a number"
  fi
  # fadd.4s v2, v7, v2 to the Mac's objdump; fadd v2.4s, v7.4s, v2.4s to GNU's
  grep -q -E '^    fadd(\.4s|[[:space:]]+v[0-9]+\.4s)' "$RAW/$CH-asm.txt" ||
    { echo "ch05-asm.txt: sum_16 has no fadd.4s" >&2; exit 1; }
  # the NEON shapes (the book's run: NEON 1 total 3.5 times the in-order
  # sum; 4 totals 3.5 times 1 total; the scan 3.7 times one byte at a time,
  # checked at 1.5: a Linux virtual machine gave 2.6, 2.2 and once 1.6)
  atleast "$(cyc "$U" "f32, in order")" "$(cyc "$U" "f32, NEON, 1 vector total")" 2 "ch05-sums.txt: in order against NEON 1"
  atleast "$(cyc "$U" "f32, NEON, 1 vector total")" "$(cyc "$U" "f32, NEON, 4 vector totals")" 2 "ch05-sums.txt: NEON 1 against NEON 4"
  atleast "$(med "$RAW/$CH-scan.txt" "one byte at a time")" "$(med "$RAW/$CH-scan.txt" "16 bytes, NEON")" 1.5 "ch05-scan.txt: bytes against NEON"
fi
# the shapes, in cycles (steadier than ns; the book's run saw 2.1, 3.7, 6.9
# and 9.2 times for 2, 4, 8 and 16 totals against 1, and 16 within 1.5
# times of 8)
for k in 2 4 8 16; do
  _min=$(awk -v k="$k" 'BEGIN { m = k / 2; if (m > 4) m = 4; print m }')
  atleast "$(cyc "$C" "1 running total")" "$(cyc "$C" "$k running totals")" "$_min" "ch05-chains.txt: 1 against $k totals"
done
within "$(cyc "$C" "8 running totals")" "$(cyc "$C" "16 running totals")" 0.9 2 "ch05-chains.txt: 8 against 16 totals"
# a longer warm-up moves the first line's nanoseconds, not its cycles (the
# book's run: 2.42 cycles both ways); a check on cycles alone
if counters; then
  within "$(cyc "$RAW/$CH-chains-warm.txt" "1 running total")" "$(cyc "$C" "1 running total")" 0.9 1.1 "ch05-chains*.txt: 1 running total's cycles, 100 warm-ups against 1"
fi
# six runs of Tom's naive replay: each line is chapter 3's 1,081 or 1,137
[ "$(grep -c -E '^run [1-6]: naive replay: .*, (1081|1137) bytes allocated/op$' "$RAW/$CH-java-naive-bytes.txt")" = 6 ] ||
  { echo "ch05-java-naive-bytes.txt: a naive replay allocated neither 1,081 nor 1,137 bytes a tick" >&2; exit 1; }
atleast "$(cyc "$U" "f32, in order")" "$(cyc "$U" "f32, 16 running totals")" 5 "ch05-sums.txt: in order against 16 totals"
atleast "$(cyc "$U" "f32, in order")" "$(cyc "$U" "u32, in order")" 5 "ch05-sums.txt: f32 against u32, in order"
atleast "$(med "$RAW/$CH-scan.txt" "one byte at a time")" "$(med "$RAW/$CH-scan.txt" "8 bytes in a u64")" 1.5 "ch05-scan.txt: bytes against a u64"
# brisk: the scan replay faster than chapter 4's in one process (the
# book's run: about 1.28 times), and far faster than the naive one
atleast "$R_PREV" "$R_FAST" 1.12 "ch05-replay.txt: lookup against scan"
atleast "$R_NAIVE" "$R_FAST" 2.5 "ch05-replay.txt: naive against scan"
# Java: four vector totals beat one; the vector scan beats the byte scan;
# on macOS, the scan replay faster than the lookup replay (the book's run:
# 1.09 times). On Linux arm64 in a virtual machine it was 1.3 times slower
# in all five runs (results/raw/ch05-linux-check.txt), so the check is the
# Mac's only
JS=$RAW/$CH-java-sums.txt
JR=$RAW/$CH-java-replay.txt
atleast "$(med "$JS" "float, in order")" "$(med "$JS" "float, Vector API, 4 vector totals")" 5 "ch05-java-sums.txt: in order against 4 vector totals"
atleast "$(med "$JS" "float, Vector API, 1 vector total")" "$(med "$JS" "float, Vector API, 4 vector totals")" 1.8 "ch05-java-sums.txt: 1 against 4 vector totals"
atleast "$(med "$JR" "scan, one byte at a time")" "$(med "$JR" "scan, 16 bytes, Vector API")" 1.5 "ch05-java-replay.txt: byte scan against vector scan"
if [ "$(uname -s)" = Darwin ]; then
  atleast "$J_PREV" "$J_FAST" 1.05 "ch05-java-replay.txt: lookup against scan"
fi
fixed "$RAW/$CH-table.txt" '^\| 5 \| commas and line ends found 16 bytes at a time \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \|$'
flagged "$RAW/$CH"-*.txt
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
