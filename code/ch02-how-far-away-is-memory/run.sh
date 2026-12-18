#!/bin/sh
# Chapter 2, "How far away is memory?": every run the chapter quotes, into
# results/raw/ch02-*.txt, then the checks: the fixed facts exactly (sizes,
# the five instructions of a chase step on arm64, the digest), the shapes
# with room to spare (never a time against a fixed number of nanoseconds).
#   sh code/ch02-how-far-away-is-memory/run.sh      (about 2 minutes)
# The steps are the ones code/ch02-how-far-away-is-memory/README.md lists.
# It makes a 70 MB tick file in code/lab/out/ch02/ and deletes it at the end.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch02
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk \
  --example ch02_byhand --example ch02_chase --example ch02_lines \
  --example ch02_prefetch --example ch02_pages
EX=$CARGO_TARGET_DIR/release/examples

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch02_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch02_byhand" --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

# The clock, for turning nanoseconds into cycles by hand (§2.4).
{ header "cargo run -q --release -- meter (in code/)"
  nice -n "$NICE" "$BRISK" meter; } >"$RAW/$CH-meter.txt"

# Step 2 (§2.3): the machine's own sizes, as the operating system reports
# them (machine-dependent facts).
{ header "sysctl (macOS) or getconf (Linux): the caches, the line, the page"
  if command -v sysctl >/dev/null 2>&1 && sysctl -n hw.cachelinesize >/dev/null 2>&1; then
    sysctl hw.perflevel0.l1dcachesize hw.perflevel0.l2cachesize \
      hw.perflevel0.cpusperl2 hw.cachelinesize hw.pagesize 2>/dev/null || true
  else
    getconf -a | grep -E 'LEVEL[123]_DCACHE_(SIZE|LINESIZE)|^PAGESIZE' || true
  fi
} >"$RAW/$CH-sysctl.txt"

# Step 2 (§2.2): the chase's loop, as the disassembler prints it, up to
# its ret (what follows is the out-of-range message's path).
{ header "objdump -d -C --no-show-raw-insn target/release/examples/ch02_chase | grep -A 9 'brisk::memory::chase>:' (in the book's folder), the addresses left out"
  objdump -d -C --no-show-raw-insn "$EX/ch02_chase" |
    awk '/^[0-9a-f]+ <brisk::memory::chase>:$/ { on = 1; print "<brisk::memory::chase>:"; next }
         on { sub(/^ *[0-9a-f]+:[[:space:]]+/, "    "); sub(/[[:space:]]+<[^>]*>$/, "");
              if ($1 ~ /^(b|b\..*|cbz|cbnz|bl)$/) sub(/0x[0-9a-f]+$/, "(address)");
              print; if ($1 == "ret") exit }'
} >"$RAW/$CH-asm.txt"

# Step 2 (§2.3, §2.4): the staircase.
{ header "cargo run -q --release --example ch02_chase (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch02_chase"
} >"$RAW/$CH-chase.txt"

# Step 3 (§2.5): one load every STRIDE bytes, from L2 and from DRAM.
{ header "cargo run -q --release --example ch02_lines (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch02_lines"
} >"$RAW/$CH-lines.txt"

# Step 4 (§2.6): the same chase, in address order and shuffled.
{ header "cargo run -q --release --example ch02_prefetch (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch02_prefetch"
} >"$RAW/$CH-prefetch.txt"

# Step 5 (§2.7): one node per page against the same nodes packed.
{ header "cargo run -q --release --example ch02_pages (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch02_pages"
} >"$RAW/$CH-pages.txt"

# Step 6 (§2.8): brisk on the book's day and on a day 16 times bigger,
# naive and in place, each pair timed in one process.
DAY=$OUT/$CH/day.txt
BIG=$OUT/$CH/bigday.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt; ... --ticks 1600000 --text bigday.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
  nice -n "$NICE" "$BRISK" gen --ticks 1600000 --text "$BIG" | sed "s#$BIG#bigday.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release -- replay --bench --in-place day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --in-place "$DAY"
} >"$RAW/$CH-replay.txt"
{ header "cargo run -q --release -- replay --bench --in-place bigday.txt (in code/)" "$BIG"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --in-place "$BIG"
} >"$RAW/$CH-replay-big.txt"

# Step 7 (§2.9): the same in Java.
JDAY=code/lab/out/$CH/day.txt
{ header "java java/Chase.java (in the book's folder)"
  timed_header
  jrun Chase.java; } >"$RAW/$CH-java-chase.txt"
{ header "java java/NaiveReplay.java --in-place code/day.txt (in the book's folder)" "$DAY"
  timed_header
  jrun NaiveReplay.java --in-place "$JDAY"; } >"$RAW/$CH-java-replay.txt"

# med FILE NAME: the median ns/op of the report line "NAME: X ns/op ...",
# read just after the name (a flagged line has a second ": ")
med() {
  awk -v n="$2: " 'index($0, n) == 1 { split(substr($0, length(n) + 1), a, " "); print a[1]; exit }' "$1"
}
# ratio FILE SLOW FAST MIN: the report SLOW is at least MIN times the report
# FAST (STYLE.md, Numbers: about half the ratio the book's run saw)
ratio() {
  _s=$(med "$1" "$2")
  _f=$(med "$1" "$3")
  awk -v s="$_s" -v f="$_f" -v m="$4" 'BEGIN { exit !(s != "" && f > 0 && s / f >= m) }' ||
    { echo "$(rel "$1"): '$2' / '$3' = $_s / $_f, want at least $4 times" >&2; return 1; }
}

# The running table (STYLE.md, The promise): chapter 1's rows as chapter 1
# left them, and chapter 2's row from this run, its "× naive" the naive
# replay's median divided by the in-place one's, both timed in one process.
R_NAIVE=$(med "$RAW/$CH-replay.txt" "naive replay")
R_FAST=$(med "$RAW/$CH-replay.txt" "in-place replay")
J_NAIVE=$(med "$RAW/$CH-java-replay.txt" "naive replay")
J_FAST=$(med "$RAW/$CH-java-replay.txt" "in-place replay")
R_X=$(awk -v a="$R_NAIVE" -v b="$R_FAST" 'BEGIN { printf "%.2f", a / b }')
J_X=$(awk -v a="$J_NAIVE" -v b="$J_FAST" 'BEGIN { printf "%.2f", a / b }')
{ header "the running table after chapter 2, from ch01-table.txt, $CH-replay.txt and $CH-java-replay.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: row 1 is chapter 1's; row 2's is this run's naive median divided by its in-place median"
  echo "# (Rust: naive $R_NAIVE, in place $R_FAST; Java: naive $J_NAIVE, in place $J_FAST)"
  grep '^|' "$RAW/ch01-table.txt"
  echo "| 2 | the reader reads the day in place | $R_FAST | $R_X | $J_FAST | $J_X |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.2\.0$'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch02-test.txt: a test binary did not pass" >&2
  exit 1
fi
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
fixed "$RAW/$CH-byhand.txt" '^§2\.2 visiting order \(seed fennick\): 0 -> 2 -> 1 -> 6 -> 3 -> 4 -> 5 -> 7 -> 0$'
fixed "$RAW/$CH-byhand.txt" '^§2\.5 131,072 B / 64 B = 2,048 lines$'
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
fixed "$RAW/$CH-gen.txt" '^bigday.txt: 1,600,000 ticks, seed fennick, text, 70,605,962 bytes$'
for f in replay java-replay; do
  fixed "$RAW/$CH-$f.txt" '^digest a66bc139e9923bdb$'
  fixed "$RAW/$CH-$f.txt" '^digest in place a66bc139e9923bdb$'
  fixed "$RAW/$CH-$f.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
done
fixed "$RAW/$CH-replay-big.txt" '^1,600,000 ticks: '
# the big day's two digests agree with each other (its answer is its own)
[ "$(sed -n 's/^digest \([0-9a-f]*\)$/\1/p' "$RAW/$CH-replay-big.txt")" = \
  "$(sed -n 's/^digest in place \([0-9a-f]*\)$/\1/p' "$RAW/$CH-replay-big.txt")" ] ||
  { echo "ch02-replay-big.txt: the two readers disagree" >&2; exit 1; }
if [ "$(uname -m)" = arm64 ] || [ "$(uname -m)" = aarch64 ]; then
  # five instructions a step, on every working set (a fixed count of this
  # build); the process-wide counter adds a little when the Mac is busy (5.01
  # once in the re-measure), so about 5: 5.00 to 5.05
  if counters; then
    between "$RAW/$CH-chase.txt" 'chase 64 KiB: .* cycles.op,' 5.00 5.05
  fi
  [ "$(grep -c -E '^    (cmp|b\.ls|ldr|subs|b\.ne)' "$RAW/$CH-asm.txt")" -ge 5 ] ||
    { echo "ch02-asm.txt: the chase loop is no longer cmp, b.ls, ldr, subs, b.ne" >&2; exit 1; }
fi
# (the examples and the replay bench rerun a benchmark whose runs left
# the P cores, up to 3 times: Bench::run_unflagged)
# the shapes (the book's run saw about 6.1, 124, 3.8, 5.1, 13.6, 4.5, 2.7, 89 and 13.8 times)
ratio "$RAW/$CH-chase.txt" "chase 512 KiB" "chase 64 KiB" 3
ratio "$RAW/$CH-chase.txt" "chase 256 MiB" "chase 64 KiB" 50
ratio "$RAW/$CH-lines.txt" "stride 128 B over 256 MiB" "stride 64 B over 256 MiB" 1.8
ratio "$RAW/$CH-lines.txt" "stride 64 B over 8 MiB" "stride 8 B over 8 MiB" 2.5
ratio "$RAW/$CH-prefetch.txt" "chase 256 MiB random" "chase 256 MiB in order" 6
ratio "$RAW/$CH-pages.txt" "256 pages spread" "256 pages packed" 2
# with 4 KiB pages (Linux) the packed walk of 8,192 nodes spans 256 pages
# itself, past the TLB's first level; there the same check is made where
# the packed walk spans 32 pages and the spread one 1,024
if grep -q '^page size: 16384 bytes$' "$RAW/$CH-pages.txt"; then
  ratio "$RAW/$CH-pages.txt" "8192 pages spread" "8192 pages packed" 1.5
else
  ratio "$RAW/$CH-pages.txt" "1024 pages spread" "1024 pages packed" 1.5
fi
ratio "$RAW/$CH-java-chase.txt" "chase 256 MiB" "chase 64 KiB" 30
ratio "$RAW/$CH-java-chase.txt" "chase 256 MiB" "chase 256 MiB in order" 6
# the in-place reader does less work (the book's run: 4,140 instructions a
# tick against 3,761, 1.10 times) and is not slower (the book's runs: 1.02 to
# 1.13 times faster; eight reruns 1.03 to 1.11, results/raw/ch02-reps-rust.txt,
# small but steady); a day 16
# times bigger costs about the same per tick (within a quarter)
ratio "$RAW/$CH-replay.txt" "naive replay" "in-place replay" 1.0
ins() {
  awk -v n="$2: " 'index($0, n) == 1 { sub(/ instructions\/op.*/, ""); sub(/.* /, ""); print; exit }' "$1"
}
if counters; then
  awk -v a="$(ins "$RAW/$CH-replay.txt" "naive replay")" -v b="$(ins "$RAW/$CH-replay.txt" "in-place replay")" \
    'BEGIN { exit !(b > 0 && a / b >= 1.05) }' ||
    { echo "ch02-replay.txt: the in-place reader no longer saves 5 % of the instructions" >&2; exit 1; }
fi
BIG_NS=$(med "$RAW/$CH-replay-big.txt" "in-place replay")
awk -v b="$BIG_NS" -v s="$R_FAST" 'BEGIN { exit !(b / s >= 0.8 && b / s <= 1.25) }' ||
  { echo "ch02-replay-big.txt: $BIG_NS ns per tick against $R_FAST on the small day: want within a quarter" >&2; exit 1; }
fixed "$RAW/$CH-table.txt" '^\| 2 \| the reader reads the day in place \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \|$'
flagged "$RAW/$CH"-*.txt
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
