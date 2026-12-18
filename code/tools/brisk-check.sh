#!/bin/sh
# Builds brisk the way every chapter must leave it: formatted, no warnings,
# clippy clean (every unsafe block with its SAFETY comment), tests passing,
# `brisk --version` answering, no crate but brisk itself (std only,
# OUTLINE.md), every question bank parsing, and every Java program in java/
# compiling with JDK 25. Niced, 2 jobs, this checkout's build folder
# (target/), so the Mac stays responsive and the disk holds one build.
#   sh code/tools/brisk-check.sh
set -e
CODE=$(cd "$(dirname "$0")/.." && pwd)
. "$CODE/lab/env.sh"
cd "$CODE"
nice -n "$NICE" cargo fmt --check
# one set of flags for every step, so cargo builds once, not once a step
export RUSTFLAGS="${RUSTFLAGS:-} -D warnings"
nice -n "$NICE" cargo build -q -j "$JOBS" --release --all-targets
if cargo clippy --version >/dev/null 2>&1; then
  nice -n "$NICE" cargo clippy -q -j "$JOBS" --release --all-targets -- -D warnings
else
  echo "brisk-check: clippy not installed, skipped (rustup component add clippy)"
fi
if ! TESTS=$(nice -n "$NICE" cargo test -q -j "$JOBS" --release 2>&1); then
  echo "$TESTS" >&2
  echo "brisk-check: tests failed" >&2
  exit 1
fi
# the sum of every test binary's passes (the library, the meter's own
# binary, the doc tests, and any a chapter adds)
PASSED=$(echo "$TESTS" | sed -n 's/^test result: ok\. \([0-9]*\) passed.*/\1/p' |
  awk '{ s += $1 } END { print s + 0 }')
echo "tests: $PASSED passed"
VERSION=$(nice -n "$NICE" cargo run -q -j "$JOBS" --release -- --version)
case $VERSION in
  "brisk "*) ;;
  *) echo "brisk-check: brisk --version printed '$VERSION'" >&2; exit 1 ;;
esac
# From scratch: the standard library only. No dependency of any kind.
if sed -n '/^\[\(build-\|dev-\)\{0,1\}dependencies\]/,/^\[/p' brisk/Cargo.toml |
  grep -E '^[A-Za-z0-9_-]+[[:space:]]*=' >/dev/null; then
  echo "brisk-check: brisk/Cargo.toml names a dependency (std only)" >&2
  exit 1
fi
OTHERS=$(grep '^name = ' Cargo.lock | sed 's/name = "\(.*\)"/\1/' | grep -v -x brisk || true)
if [ -n "$OTHERS" ]; then
  echo "brisk-check: Cargo.lock names crates the book does not allow: $OTHERS" >&2
  exit 1
fi
# Unsafe code: only with a SAFETY comment (the lint below makes clippy
# check every block), and never `unsafe impl Send/Sync` without one either.
if ! grep -q '^#!\[warn(clippy::undocumented_unsafe_blocks)\]' brisk/src/lib.rs; then
  echo "brisk-check: brisk/src/lib.rs lost #![warn(clippy::undocumented_unsafe_blocks)]" >&2
  exit 1
fi
# By-hand examples: std only, never the brisk library (a second calculator,
# STYLE.md, Every number by hand).
for f in brisk/examples/ch*_byhand.rs; do
  [ -f "$f" ] || continue
  if grep -q -E '(^|[^a-z_])brisk::|use brisk' "$f"; then
    echo "brisk-check: $f uses the brisk library; a by-hand example is std only" >&2
    exit 1
  fi
done
# Every question bank parses.
for b in quiz/*.txt; do
  [ -f "$b" ] || continue
  name=$(basename "$b" .txt)
  BRISK_QUIZ="$CODE/quiz" nice -n "$NICE" cargo run -q --release -- quiz "$name" --list >/dev/null
done
# Every Java program compiles with the book's JDK (the source launcher
# compiles the same way; the flags let chapter 5's Vector API and chapter
# 6's @Contended compile too).
if [ -n "$JAVA" ]; then
  JAVAC=$(dirname "$JAVA")/javac
  J=$OUT/javac
  rm -rf "$J"
  mkdir -p "$J"
  if ! nice -n "$NICE" "$JAVAC" -d "$J" -proc:none -nowarn \
    --add-modules jdk.incubator.vector \
    --add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED \
    "$BOOK"/java/*.java >"$J/javac.log" 2>&1; then
    cat "$J/javac.log" >&2
    echo "brisk-check: the Java programs in java/ did not compile" >&2
    exit 1
  fi
  NJ=$(ls "$BOOK"/java/*.java | wc -l | tr -d ' ')
  rm -rf "$J"
  JAVA_NOTE=", $NJ Java files compile ($(java_version))"
else
  JAVA_NOTE=", Java not checked (no JDK $JAVA_MAJOR: set JAVA_HOME)"
fi
echo "$VERSION: builds clean, std only, $PASSED tests pass ($(rustc --version | cut -d ' ' -f 1-2))$JAVA_NOTE"
