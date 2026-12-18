#!/bin/sh
# Chapter 1, "The slow replay": every run the chapter quotes, into
# results/raw/ch01-*.txt, then the checks. For verifiers: the chapter itself
# never asks the reader to run this script (WRITERS.md, Chapter 1).
#   sh code/ch01-the-slow-replay/run.sh            (about 1 to 2 minutes)
# The steps are the ones code/ch01-the-slow-replay/README.md lists.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch01
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk --example ch01_deadloop --example ch01_byhand

# --- the second calculator (STYLE.md, Every number by hand) ---
{ header "cargo run -q --release --example ch01_byhand -- --answers (in code/)"
  nice -n "$NICE" cargo run -q --release -j "$JOBS" --example ch01_byhand -- --answers
} >"$RAW/$CH-byhand.txt"

{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

# Step 1 (§1.3): the meter on a loop of known counts: 10 instructions and
# 8 cycles an iteration.
{ header "cargo run -q --release -- meter (in code/)"
  nice -n "$NICE" "$BRISK" meter; } >"$RAW/$CH-meter.txt"

# Step 2 (§1.1): the day, 100,000 ticks, as text. Its size is a fixed fact.
DAY=$OUT/$CH/day.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
  echo "# the first three lines of day.txt:"
  head -n 3 "$DAY"
} >"$RAW/$CH-gen.txt"

# Step 3 (§1.2): one replay, three times, each a new process: the first
# run is shown whole, the other two by their time lines.
{ header "cargo run -q --release -- replay day.txt, three times (in code/)" "$DAY"
  timed_header
  echo "# run 1 of 3"
  nice -n "$NICE" "$BRISK" replay "$DAY"
  for i in 2 3; do
    echo "# run $i of 3"
    nice -n "$NICE" "$BRISK" replay "$DAY" | grep -E '^(digest|time|per tick) '
  done
} >"$RAW/$CH-replay-once.txt"

# Step 4 (§1.2): the same replay, asked to run as background work (the
# efficient cores).
{ header "cargo run -q --release -- replay --background day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --background "$DAY" | grep -E '^(digest|time|per tick) '
} >"$RAW/$CH-replay-background.txt"

# Step 5 (§1.4): the bench: a warm-up, then 7 timed runs, the median.
{ header "cargo run -q --release -- replay --bench day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench "$DAY"
} >"$RAW/$CH-replay-bench.txt"

# Step 6 (§1.5): two loops the compiler answers without running them.
EX=$CARGO_TARGET_DIR/release/examples/ch01_deadloop
{ header "cargo run -q --release --example ch01_deadloop (in code/)"
  timed_header
  nice -n "$NICE" "$EX"
} >"$RAW/$CH-deadloop.txt"

# Step 7 (§1.5): their instructions, as the disassembler prints them.
{ header "objdump -d -C --no-show-raw-insn target/release/examples/ch01_deadloop (in the book's folder), the functions count and count_kept"
  objdump -d -C --no-show-raw-insn "$EX" |
    awk '/^[0-9a-f]+ <ch01_deadloop::count(_kept)?>:$/ { on = 1 } on { print } on && /^$/ { on = 0 }' |
    sed -E 's/^ *[0-9a-f]+:[[:space:]]+/    /'
} >"$RAW/$CH-asm.txt"

# Step 8 (§1.6): the same trap in Java, as written, interpreted only, and
# with the JIT's compile log (the lines about the two loops). A run with
# JAVA_OPTS is in a subshell ( ... ): sh keeps a variable set in front of
# a function call after the call, and the next jrun would inherit it.
{ header "java java/DeadLoop.java (in the book's folder)"
  timed_header
  jrun DeadLoop.java; } >"$RAW/$CH-java-deadloop.txt"
( header "java -Xint java/DeadLoop.java (in the book's folder)"
  timed_header
  JAVA_OPTS=-Xint jrun DeadLoop.java ) >"$RAW/$CH-java-deadloop-xint.txt"
( header "java -XX:+PrintCompilation java/DeadLoop.java (in the book's folder), the lines naming the two loops"
  timed_header
  JAVA_OPTS=-XX:+PrintCompilation jrun DeadLoop.java |
    grep -E 'DeadLoop::(countField|sumLocal)|^(count|sum) into'
) >"$RAW/$CH-java-compile.txt"

# Step 9 (§1.7): the naive replay in Java, warmed up, and from cold.
JDAY=code/lab/out/$CH/day.txt
{ header "java java/NaiveReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  jrun NaiveReplay.java "$JDAY"; } >"$RAW/$CH-java-replay.txt"
( header "java -Dbrisk.warmup=0 java/NaiveReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS=-Dbrisk.warmup=0 jrun NaiveReplay.java "$JDAY" ) >"$RAW/$CH-java-replay-cold.txt"

# med FILE NAME: the median ns/op of the report line "NAME: X ns/op ...",
# read just after the name (env.sh's nsop reads after the last ": ", which
# on a flagged line is the flag's)
med() {
  awk -v n="$2: " 'index($0, n) == 1 { split(substr($0, length(n) + 1), a, " "); print a[1]; exit }' "$1"
}

# The running table (STYLE.md, The promise): chapter 1's row, the naive
# replay, from the two bench medians above.
RUST_NS=$(med "$RAW/$CH-replay-bench.txt" "naive replay")
JAVA_NS=$(med "$RAW/$CH-java-replay.txt" "naive replay")
{ header "the running table after chapter 1, from $CH-replay-bench.txt and $CH-java-replay.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: the naive row's ns per tick divided by this row's, Rust and Java each against its own"
  echo "| Ch | What changed | Rust ns/tick | × naive | Java ns/tick | × naive |"
  echo "|---|---|---|---|---|---|"
  echo "| 1 | the naive replay | $RUST_NS | 1.0 | $JAVA_NS | 1.0 |"
} >"$RAW/$CH-table.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.1\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch01-test.txt: a test binary did not pass" >&2
  exit 1
fi
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
fixed "$RAW/$CH-gen.txt" '^0,08:00:00\.228303053,FROW,A,2209\.5,100$'
for f in replay-once replay-bench java-replay java-replay-cold; do
  fixed "$RAW/$CH-$f.txt" '^digest a66bc139e9923bdb$'
done
[ "$(grep -c '^digest a66bc139e9923bdb$' "$RAW/$CH-replay-once.txt")" = 3 ] ||
  { echo "ch01-replay-once.txt: three runs, three digests wanted" >&2; exit 1; }
fixed "$RAW/$CH-replay-background.txt" '^digest a66bc139e9923bdb$'
fixed "$RAW/$CH-replay-bench.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
fixed "$RAW/$CH-java-replay.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
fixed "$RAW/$CH-replay-bench.txt" '^runs in order, ns per tick: '
if grep -q '^counters: ' "$RAW/$CH-meter.txt"; then
  between "$RAW/$CH-meter.txt" 'per iteration:' 9.9 10.5
  between "$RAW/$CH-meter.txt" 'per iteration: [0-9.]* instructions, ' 7.8 9.0
fi
# the trap: the plain loops take no time (the compiler removed them); the
# loops with black_box take some, and on arm64 retire 5 and 6 instructions
# an iteration (a fixed count of this build)
below() { # FILE NAME MAX: the report NAME's median ns/op is at most MAX
  _v=$(med "$1" "$2")
  awk -v v="$_v" -v m="$3" 'BEGIN { exit !(v != "" && v <= m) }' ||
    { echo "$(rel "$1"): '$2' = $_v ns/op, want at most $3" >&2; return 1; }
}
above() { # FILE NAME MIN: the report NAME's median ns/op is at least MIN
  _v=$(med "$1" "$2")
  awk -v v="$_v" -v m="$3" 'BEGIN { exit !(v != "" && v >= m) }' ||
    { echo "$(rel "$1"): '$2' = $_v ns/op, want at least $3" >&2; return 1; }
}
below "$RAW/$CH-deadloop.txt" "count, as written" 0.001
below "$RAW/$CH-deadloop.txt" "sum, as written" 0.001
above "$RAW/$CH-deadloop.txt" "count, black_box" 0.05
above "$RAW/$CH-deadloop.txt" "sum, black_box" 0.05
fixed "$RAW/$CH-deadloop.txt" '^count = 100000000, sum = 4999999950000000$'
if [ "$(uname -m)" = arm64 ] || [ "$(uname -m)" = aarch64 ]; then
  if counters; then
    fixed "$RAW/$CH-deadloop.txt" '^count, black_box: .* 5\.00 instructions/op'
    fixed "$RAW/$CH-deadloop.txt" '^sum, black_box: .* 6\.00 instructions/op'
  fi
  # the plain count is one instruction: return (its answer is its input)
  [ "$(awk '/<ch01_deadloop::count>:/ { getline; gsub(/[ \t]/, ""); print; exit }' "$RAW/$CH-asm.txt")" = ret ] ||
    { echo "ch01-asm.txt: count is no longer a lone ret" >&2; exit 1; }
fi
below "$RAW/$CH-java-deadloop.txt" "count into a field" 0.001
above "$RAW/$CH-java-deadloop.txt" "sum into a local" 0.05
above "$RAW/$CH-java-deadloop-xint.txt" "count into a field" 1
above "$RAW/$CH-java-deadloop-xint.txt" "sum into a local" 1
fixed "$RAW/$CH-java-deadloop.txt" '^counter = 1200000000, sum = 4999999950000000$'
fixed "$RAW/$CH-java-compile.txt" 'DeadLoop::countField @ [0-9]+ \(25 bytes\)'
fixed "$RAW/$CH-java-deadloop.txt" 'flags \[--add-modules=ALL-DEFAULT\]$'
fixed "$RAW/$CH-java-replay.txt" 'flags \[--add-modules=ALL-DEFAULT\]$'
# the shapes: background work runs slower than the bench (when macOS put it
# on the efficient cores: QoS is a request, never a promise); cold Java is
# slower than warm Java
if grep -q 'P-core share 0\.0 %' "$RAW/$CH-replay-background.txt"; then
  BG=$(sed -n 's/^per tick \([0-9.]*\) ns.*/\1/p' "$RAW/$CH-replay-background.txt")
  awk -v b="$BG" -v r="$RUST_NS" 'BEGIN { exit !(b / r >= 1.5) }' ||
    { echo "ch01-replay-background.txt: $BG ns per tick on the E cores, bench $RUST_NS: want at least 1.5 times" >&2; exit 1; }
elif [ "$(uname -s)" = Darwin ]; then
  echo "warning: the background replay was not all on the E cores (QoS is a request); rerun to see it" >&2
else
  echo "note: no background class off macOS; the background replay ran like the others" >&2
fi
COLD=$(sed -n 's/^runs in order, ns per tick: \([0-9.]*\).*/\1/p' "$RAW/$CH-java-replay-cold.txt")
awk -v c="$COLD" -v w="$JAVA_NS" 'BEGIN { exit !(c / w >= 1.3) }' ||
  { echo "ch01-java-replay-cold.txt: first run $COLD ns per tick, warm median $JAVA_NS: want at least 1.3 times" >&2; exit 1; }
fixed "$RAW/$CH-table.txt" '^\| 1 \| the naive replay \| [0-9.]+ \| 1\.0 \| [0-9.]+ \| 1\.0 \|$'
flagged "$RAW/$CH"-*.txt
# tick files are made again on every run: never left on the disk
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
