#!/bin/sh
# Chapter 4, "Guessing branches": every run the chapter quotes, into
# results/raw/ch04-*.txt, then the checks: the fixed facts exactly (the
# sums, the digests, the crossed counts, the instructions of the loops on
# arm64), the shapes with room to spare (never a time against a fixed
# number of nanoseconds). For verifiers: the chapter itself never asks the
# reader to run this script.
#   sh code/ch04-guessing-branches/run.sh        (about 1 minute, once built)
# The steps are the ones code/ch04-guessing-branches/README.md lists.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch04
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk \
  --example ch04_byhand --example ch04_branch --example ch04_sorted
EX=$CARGO_TARGET_DIR/release/examples

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch04_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch04_byhand" --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

# The clock, for turning cycles into nanoseconds by hand (§4.3).
{ header "cargo run -q --release -- meter (in code/)"
  nice -n "$NICE" "$BRISK" meter; } >"$RAW/$CH-meter.txt"

# Step 2 (§4.2, §4.5): the loop with a branch and the loop with a select,
# as the disassembler prints them with -C (names written as Rust writes
# them), each up to its ret: what README step 2's grep shows, the
# addresses left out.
{ header "objdump -d -C --no-show-raw-insn target/release/examples/ch04_branch | grep -A 14 'branch::kept_sum>:\$'; the same with grep -A 11 'branch::select_sum>:\$' (in the book's folder), the addresses left out"
  for f in kept_sum select_sum; do
    objdump -d -C --no-show-raw-insn "$EX/ch04_branch" |
      awk -v f="$f" '$0 ~ "^[0-9a-f]+ <brisk::branch::" f ">:$" { on = 1; print "<brisk::branch::" f ">:"; next }
           on { sub(/^ *[0-9a-f]+:[[:space:]]+/, "    "); sub(/[[:space:]]+<[^>]*>$/, "");
                if ($1 ~ /^(b|b\..*|cbz|cbnz|bl)$/) sub(/0x[0-9a-f]+$/, "(address)");
                sub(/[[:space:]]+; =0$/, "");
                print; if ($1 == "ret") exit }'
  done
} >"$RAW/$CH-asm.txt"

# Step 2 (§4.2 to §4.5): one if over a million numbers: sorted, shuffled,
# patterns; the branch, the select, the plain if.
{ header "cargo run -q --release --example ch04_branch (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch04_branch"
} >"$RAW/$CH-branch.txt"
# Your turn 2 (§4.10): the same with the limit at 192, a quarter taken.
{ header "cargo run -q --release --example ch04_branch -- 192 (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch04_branch" 192
} >"$RAW/$CH-branch-192.txt"

# Step 3 (§4.1, §4.6): the day as it came and sorted by instrument and
# kind, replayed by chapter 3's pass and replay and by this chapter's.
DAY=$OUT/$CH/day.txt
SORTED=$OUT/$CH/sorted.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release --example ch04_sorted -- day.txt --write sorted.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$EX/ch04_sorted" "$DAY" --write "$SORTED"
} >"$RAW/$CH-sorted.txt"

# Step 4 (§4.7): brisk's new replay, after the naive and chapter 3's, in
# one process.
{ header "cargo run -q --release -- replay --bench --lookup day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --lookup "$DAY"
} >"$RAW/$CH-replay.txt"

# Step 5 (§4.8): the same if in Java, and the JIT's selects turned off. A
# run with JAVA_OPTS is in a subshell (env.sh, jrun).
{ header "java java/Branch.java (in the book's folder)"
  timed_header
  jrun Branch.java; } >"$RAW/$CH-java-branch.txt"
( header "java -XX:ConditionalMoveLimit=0 java/Branch.java (in the book's folder)"
  timed_header
  JAVA_OPTS=-XX:ConditionalMoveLimit=0 jrun Branch.java ) >"$RAW/$CH-java-branch-nosel.txt"

# Step 6 (§4.8): Tom's lookups, on the day as it came and sorted.
JDAY=code/lab/out/$CH/day.txt
JSORTED=code/lab/out/$CH/sorted.txt
{ header "java java/LookupReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  jrun LookupReplay.java "$JDAY"; } >"$RAW/$CH-java-replay.txt"
{ header "java java/LookupReplay.java code/sorted.txt (in the book's folder)" "$SORTED"
  timed_header
  jrun LookupReplay.java "$JSORTED"; } >"$RAW/$CH-java-sorted.txt"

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

# The running table (STYLE.md, The promise): the rows so far as chapter 3
# left them, and chapter 4's row from this run, its "× naive" the naive
# replay's median divided by the lookup replay's, both timed in one process.
R_NAIVE=$(med "$RAW/$CH-replay.txt" "naive replay")
R_SOA=$(med "$RAW/$CH-replay.txt" "soa replay")
R_FAST=$(med "$RAW/$CH-replay.txt" "lookup replay")
J_NAIVE=$(med "$RAW/$CH-java-replay.txt" "naive replay")
J_SOA=$(med "$RAW/$CH-java-replay.txt" "store replay")
J_FAST=$(med "$RAW/$CH-java-replay.txt" "lookup replay")
R_X=$(awk -v a="$R_NAIVE" -v b="$R_FAST" 'BEGIN { printf "%.1f", a / b }')
J_X=$(awk -v a="$J_NAIVE" -v b="$J_FAST" 'BEGIN { printf "%.1f", a / b }')
{ header "the running table after chapter 4, from ch03-table.txt, $CH-replay.txt and $CH-java-replay.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: rows 1 to 3 as chapter 3 left them; row 4's is this run's naive median divided by its lookup median"
  echo "# (Rust: naive $R_NAIVE, soa $R_SOA, lookup $R_FAST; Java: naive $J_NAIVE, store $J_SOA, lookup $J_FAST)"
  grep '^|' "$RAW/ch03-table.txt"
  echo "| 4 | instrument and kind looked up, the book's side a select | $R_FAST | $R_X | $J_FAST | $J_X |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.4\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch04-test.txt: a test binary did not pass" >&2
  exit 1
fi
fixed "$RAW/$CH-byhand.txt" '^§4\.2 8 numbers, as they came: 6 wrong guesses of 8$'
fixed "$RAW/$CH-byhand.txt" '^§4\.2 8 numbers, sorted: 1 wrong guess of 8$'
# the numbers and their sum: fixed by the seed, the same in Rust and Java
fixed "$RAW/$CH-branch.txt" '^1,048,576 numbers from 0 to 255, 524,456 of them at least 128, sum 100422736, the same from every loop: yes$'
fixed "$RAW/$CH-java-branch.txt" '^1,048,576 numbers from 0 to 255, sum 100422736, the same from both loops: yes$'
fixed "$RAW/$CH-java-branch-nosel.txt" '^1,048,576 numbers from 0 to 255, sum 100422736, the same from both loops: yes$'
fixed "$RAW/$CH-java-branch.txt" 'flags \[--add-modules=ALL-DEFAULT\]$'
fixed "$RAW/$CH-java-branch-nosel.txt" 'ConditionalMoveLimit=0'
# the day, and the sorted day's different answer
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
fixed "$RAW/$CH-sorted.txt" '^as it came: 100,000 ticks, 80,186 quotes, 19,814 trades, 1,480 crossed, digest a66bc139e9923bdb$'
fixed "$RAW/$CH-sorted.txt" '^sorted: 100,000 ticks, 80,186 quotes, 19,814 trades, 16,718 crossed, digest 0a1616da6959dfa9$'
fixed "$RAW/$CH-sorted.txt" '^padded: 100,000 ticks, 1,480 crossed, digest a66bc139e9923bdb, 4,400,045 bytes$'
fixed "$RAW/$CH-replay.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
fixed "$RAW/$CH-replay.txt" '^digest a66bc139e9923bdb$'
fixed "$RAW/$CH-replay.txt" '^digest lookup a66bc139e9923bdb$'
for d in naive store lookup; do
  fixed "$RAW/$CH-java-replay.txt" "^digest a66bc139e9923bdb \($d\)$"
done
fixed "$RAW/$CH-java-sorted.txt" '^digest 0a1616da6959dfa9 \(naive\)$'
fixed "$RAW/$CH-java-sorted.txt" '^digest 0a1616da6959dfa9 \(lookup\)$'
if [ "$(uname -m)" = arm64 ] || [ "$(uname -m)" = aarch64 ]; then
  # the loops' instructions: fixed counts of this build on arm64
  if counters; then
    for n in "branch, sorted" "branch, shuffled" "select, shuffled"; do
      within "$(ins "$RAW/$CH-branch.txt" "$n")" 6 0.99 1.01 "ch04-branch.txt: $n, instructions a number"
    done
  fi
  # b.lo is b.cc to GNU's objdump (Linux), the same instruction
  grep -q -E '^    b\.(lo|cc)[[:space:]]' "$RAW/$CH-asm.txt" ||
    { echo "ch04-asm.txt: kept_sum has no b.lo" >&2; exit 1; }
  grep -q -E '^    csel' "$RAW/$CH-asm.txt" ||
    { echo "ch04-asm.txt: select_sum has no csel" >&2; exit 1; }
fi
B=$RAW/$CH-branch.txt
counters || true
# the shapes (cycles, steadier than ns; the book's run saw about 10, 1.0,
# 1.1, 9.8 times, and about 1.0 for the plain if and the select)
atleast "$(cyc "$B" "branch, shuffled")" "$(cyc "$B" "branch, sorted")" 5 "ch04-branch.txt: shuffled against sorted"
atleast "$(cyc "$B" "branch, shuffled")" "$(cyc "$B" "branch, a pattern of 16")" 4 "ch04-branch.txt: shuffled against a pattern of 16"
atleast "$(cyc "$B" "branch, a pattern of 65536")" "$(cyc "$B" "branch, a pattern of 256")" 2.5 "ch04-branch.txt: a pattern of 65536 against 256"
within "$(cyc "$B" "select, shuffled")" "$(cyc "$B" "select, sorted")" 0.8 1.25 "ch04-branch.txt: the select, shuffled against sorted"
within "$(cyc "$B" "plain if, shuffled")" "$(cyc "$B" "plain if, sorted")" 0.8 1.25 "ch04-branch.txt: the plain if, shuffled against sorted"
atleast "$(cyc "$B" "branch, shuffled")" "$(cyc "$B" "select, shuffled")" 5 "ch04-branch.txt: the branch against the select, shuffled"
# a quarter taken: fewer wrong guesses than half taken, more than none (the
# book's run: 6.5 cycles, between 1.0 and 10.6)
B2=$RAW/$CH-branch-192.txt
fixed "$B2" '^1,048,576 numbers from 0 to 255, 262,285 of them at least 192, sum 58607987, the same from every loop: yes$'
atleast "$(cyc "$B2" "branch, shuffled")" "$(cyc "$B2" "branch, sorted")" 2.5 "ch04-branch-192.txt: shuffled against sorted"
atleast "$(cyc "$B" "branch, shuffled")" "$(cyc "$B2" "branch, shuffled")" 1.2 "ch04-branch*.txt: half taken against a quarter"
S=$RAW/$CH-sorted.txt
# the sorted day: the same instructions (within 2 %), fewer cycles (the
# book's run: 308 against 259, 1.19 times; the pass 3 times)
if counters; then
  within "$(ins "$S" "soa replay, as it came")" "$(ins "$S" "soa replay, sorted")" 0.98 1.02 "ch04-sorted.txt: instructions, as it came against sorted"
fi
atleast "$(cyc "$S" "soa replay, as it came")" "$(cyc "$S" "soa replay, sorted")" 1.08 "ch04-sorted.txt: soa replay, as it came against sorted"
atleast "$(cyc "$S" "pass, as it came")" "$(cyc "$S" "pass, sorted")" 1.6 "ch04-sorted.txt: the pass, as it came against sorted"
# the lookup replay costs about what the sorted day cost chapter 3's (the
# book's run: 262 against 259)
within "$(cyc "$S" "lookup replay, as it came")" "$(cyc "$S" "soa replay, sorted")" 0.9 1.1 "ch04-sorted.txt: lookup as it came against soa sorted"
atleast "$(cyc "$S" "soa replay, as it came")" "$(cyc "$S" "lookup replay, as it came")" 1.08 "ch04-sorted.txt: soa against lookup, as it came"
# the padded day: the same answer, fewer cycles still (the book's run: 269
# against 238; this line moves most from run to run, 1.03 to 1.16 times in
# the writer's runs, so the check asks only for fewer)
atleast "$(cyc "$S" "lookup replay, as it came")" "$(cyc "$S" "lookup replay, padded")" 1.01 "ch04-sorted.txt: lookup, as it came against padded"
# brisk: the lookup replay faster than chapter 3's in one process (the
# book's run: about 1.17 times), and far faster than the naive one
atleast "$R_SOA" "$R_FAST" 1.06 "ch04-replay.txt: soa against lookup"
atleast "$R_NAIVE" "$R_FAST" 2 "ch04-replay.txt: naive against lookup"
# Java: C2 kept the if's branch, made the ? : a select; with no selects
# allowed the ? : is a branch again (the book's run: 8.8, 1.0, 8.6 times)
JB=$RAW/$CH-java-branch.txt
JN=$RAW/$CH-java-branch-nosel.txt
atleast "$(med "$JB" "if, shuffled")" "$(med "$JB" "if, sorted")" 4 "ch04-java-branch.txt: the if, shuffled against sorted"
within "$(med "$JB" "? :, shuffled")" "$(med "$JB" "? :, sorted")" 0.7 1.4 "ch04-java-branch.txt: ? :, shuffled against sorted"
atleast "$(med "$JN" "? :, shuffled")" "$(med "$JN" "? :, sorted")" 4 "ch04-java-branch-nosel.txt: ? :, shuffled against sorted"
# Java's lookups: not slower than the store replay (the book's runs: 1.04
# to 1.09 times faster), and the sorted day faster for the store replay
atleast "$J_SOA" "$J_FAST" 1.0 "ch04-java-replay.txt: store against lookup"
atleast "$J_NAIVE" "$J_FAST" 2 "ch04-java-replay.txt: naive against lookup"
atleast "$J_SOA" "$(med "$RAW/$CH-java-sorted.txt" "store replay")" 1.03 "ch04-java-*.txt: store replay, as it came against sorted"
fixed "$RAW/$CH-table.txt" '^\| 4 \| instrument and kind looked up, the book.s side a select \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \|$'
flagged "$RAW/$CH"-*.txt
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
