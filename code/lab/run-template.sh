#!/bin/sh
# The pattern every chapter's run.sh follows. Copy it to
# code/chNN-slug/run.sh, set CH, and replace the runs in the middle with the
# chapter's own. Each run.sh:
#   - builds brisk (release, niced, 2 jobs, this checkout's own target/) so
#     the Mac stays responsive;
#   - makes its input with `brisk gen` from the book's seed (env.sh:
#     BRISK_SEED), so every checksum and digest it prints is the book's;
#   - reruns the chapter's by-hand example (cargo run --example
#     chNN_byhand -- --answers) and every run the chapter quotes, Rust and
#     then Java, each into results/raw/chNN-NAME.txt under the header
#     (env.sh, header): the command as the chapter writes it, the machine,
#     Rust, the build, the JDK, the seed, each input with its size and hash,
#     the date; a run that measures time adds the runs line and the timing
#     warning (env.sh, timed_header);
#   - checks the fixed facts (env.sh, fixed: a count, a size, a checksum,
#     instructions of a fixed loop, bytes per object) exactly, and the
#     shapes (env.sh, shape and between: "random is at least 5 times slower
#     than sorted") with generous thresholds, never a time against a fixed
#     number of nanoseconds;
#   - warns when a benchmark ran partly off the P cores (env.sh, flagged);
#   - scrubs its results and refuses any that still name the home folder,
#     the login or the host (env.sh, scrub and check_private).
# As written here it is a smoke test of the lab:
#   sh code/lab/run-template.sh          (writes results/raw/ch00-*.txt)
#   RESULTS=/some/scratch sh code/lab/run-template.sh
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=${CH:-ch00}
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"

nice -n "$NICE" cargo build -q --release -j "$JOBS"

# --- the chapter's runs (replace these) ---
{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo test -q (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:' | head -n 1
} >"$RAW/$CH-test.txt"

# The meter on a loop of known counts: instructions are a fixed fact (10
# an iteration on arm64 and x86-64), cycles nearly so (8), time is not.
{ header "cargo run -q --release -- meter (in code/)"
  nice -n "$NICE" "$BRISK" meter; } >"$RAW/$CH-meter.txt"

# The book's day, 100,000 ticks: its size and the replay's digest are fixed.
TICKS=$OUT/$CH/day-100k.txt
{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$TICKS" | sed "s#$TICKS#day.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release -- replay day.txt (in code/)" "$TICKS"
  timed_header
  nice -n "$NICE" "$BRISK" replay "$TICKS"
} >"$RAW/$CH-replay.txt"

# Java, the same way: the source launcher, Bench beside the program.
{ header "java java/FirstLoop.java (in the book's folder)"
  timed_header
  jrun FirstLoop.java; } >"$RAW/$CH-java.txt"
( header "java -XX:+UseCompactObjectHeaders java/FirstLoop.java (in the book's folder)"
  timed_header
  JAVA_OPTS=-XX:+UseCompactObjectHeaders jrun FirstLoop.java ) >"$RAW/$CH-java-compact.txt"

# A whole program's wall time, the median of 3 (most chapters let brisk's
# bench report its own runs instead).
{ header "cargo run -q --release -- replay day.txt, timed (in code/)" "$TICKS"
  timed_header
  timeit 3 "$BRISK" replay "$TICKS" | tail -n 1
} >"$RAW/$CH-wall.txt"

# --- the checks: the facts the chapter quotes are still there ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
fixed "$RAW/$CH-replay.txt" '^digest a66bc139e9923bdb$'
fixed "$RAW/$CH-replay.txt" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
if grep -q '^counters: ' "$RAW/$CH-meter.txt"; then
  between "$RAW/$CH-meter.txt" 'per iteration:' 9.9 10.5
  between "$RAW/$CH-meter.txt" 'per iteration: [0-9.]* instructions, ' 7.8 9.0
fi
fixed "$RAW/$CH-java.txt" '^sum of long\[\]: .* 0\.000 bytes allocated/op$'
fixed "$RAW/$CH-java.txt" '^box into Long\[\]: .* 24\.0 bytes allocated/op$'
fixed "$RAW/$CH-java-compact.txt" '^box into Long\[\]: .* 16\.0 bytes allocated/op$'
shape "$RAW/$CH-java.txt" 'box into Long[]' 'sum of long[]' 2
fixed "$RAW/$CH-wall.txt" '^# wall: median'
flagged "$RAW/$CH"-*.txt
# tick files are made again on every run: never left on the disk (WRITERS.md, The lab)
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
