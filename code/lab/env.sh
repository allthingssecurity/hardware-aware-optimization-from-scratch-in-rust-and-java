# Settings and helpers shared by the chapters' run.sh files and the tools.
# Every value can be overridden from the environment, so you never need to
# edit this file:
#   RUNS=9 sh code/ch02-how-far-away-is-memory/run.sh
# Nothing here is secret. Scripts source this file; a reader never does:
# every command the book shows names its tool by its path in the checkout.

# The book's root, whichever folder a script is called from (code/lab/,
# code/tools/ or code/chNN-slug/: all two levels below the root). bash sets
# BASH_SOURCE when sourced; zsh and dash set $0 to the script that sources
# this file, which lives two levels below the root too.
_env_here=${BASH_SOURCE:-$0}
BOOK=${BOOK:-$(cd "$(dirname "$_env_here")/../.." && pwd)}
CODE=${CODE:-$BOOK/code}
JAVA_DIR=${JAVA_DIR:-$BOOK/java}         # the single-file Java programs
RESULTS=${RESULTS:-$BOOK/results}
OUT=${OUT:-$CODE/lab/out}                # scratch files a run.sh makes (not in git)
# The build folder of this checkout (code/.cargo/config.toml names the same
# place). Each writer's git worktree builds into its own target/, so two
# chapters built side by side never overwrite each other's brisk.
CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$BOOK/target}
export CARGO_TARGET_DIR
BRISK=${BRISK:-$CARGO_TARGET_DIR/release/brisk}

# --- Pinned versions (research/lab-probe.md, run 2026-12-18) ---
RUST=${RUST:-1.100.1}                    # same as code/rust-toolchain.toml
JAVA_MAJOR=${JAVA_MAJOR:-25}             # JDK 25 LTS (Temurin), `java File.java`

# --- cargo: rustup's, wherever the shell's PATH has lost it ---
if ! command -v cargo >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
  PATH=$HOME/.cargo/bin:$PATH
  export PATH
fi

# --- The JDK ---
# find_java: print the path of a `java` of major version JAVA_MAJOR or
# newer, or nothing. In order: $JAVA_HOME; a JDK unpacked under ~/.jdks
# (the tarball route "Before you start" gives); macOS's java_home (the
# installer route); `java` on the PATH.
java_major() {
  # the major version of the java at $1 ("25" from 'openjdk version "25.0.5.1"')
  "$1" -version 2>&1 | sed -n 's/.*version "\([0-9][0-9]*\).*/\1/p' | head -n 1
}
find_java() {
  for _j in \
    ${JAVA_HOME:+"$JAVA_HOME/bin/java"} \
    "$HOME"/.jdks/*/Contents/Home/bin/java "$HOME"/.jdks/*/bin/java \
    $( [ -x /usr/libexec/java_home ] && /usr/libexec/java_home -v "$JAVA_MAJOR+" 2>/dev/null | sed 's#$#/bin/java#' ) \
    "$(command -v java 2>/dev/null)"; do
    [ -n "$_j" ] && [ -x "$_j" ] || continue
    _m=$(java_major "$_j")
    if [ -n "$_m" ] && [ "$_m" -ge "$JAVA_MAJOR" ]; then
      echo "$_j"
      return 0
    fi
  done
  return 1
}
JAVA=${JAVA:-$(find_java || true)}

# --- Keep the Mac responsive (WRITERS.md, The lab) ---
# Every build and run is niced; cargo builds with 2 jobs; a program that
# uses threads uses at most THREADS of them.
NICE=${NICE:-10}
JOBS=${JOBS:-2}
THREADS=${THREADS:-4}

# --- Deterministic inputs (WRITERS.md) ---
# The book's day of ticks: brisk's generator seeded with this word. Every
# tick file, checksum and digest the book prints comes from it.
BRISK_SEED=${BRISK_SEED:-fennick}
export BRISK_SEED

# --- Timing (STYLE.md, Numbers) ---
# A benchmark is the median of RUNS timed runs after a warm-up (brisk's
# bench and java/Bench.java both read BRISK_RUNS), with the fastest and
# slowest, and its results file carries this warning.
RUNS=${RUNS:-7}
BRISK_RUNS=$RUNS
export BRISK_RUNS
TIMING_WARNING=${TIMING_WARNING:-"measured on one machine with other programs running; a reader's numbers will differ, the shape should not"}

# --- The book's public repository (build.py's REPO; chapter headers link it) ---
REPO=${REPO:-}

# ---------------------------------------------------------------------------
# Helpers for run.sh (code/lab/run-template.sh shows each in use).

# machine: the computer in one line: model, CPU, cores (P and E on Apple
# silicon), memory, page size and line size, operating system. Never the
# login name or the host name.
machine() {
  if command -v sw_vers >/dev/null 2>&1; then
    _mem=$(( $(sysctl -n hw.memsize) / 1073741824 ))
    _pe=""
    if sysctl -n hw.perflevel1.physicalcpu >/dev/null 2>&1; then
      _pe=" ($(sysctl -n hw.perflevel0.physicalcpu) P + $(sysctl -n hw.perflevel1.physicalcpu) E)"
    fi
    echo "$(sysctl -n machdep.cpu.brand_string), $(sysctl -n hw.ncpu) cores$_pe, ${_mem} GiB," \
      "page $(sysctl -n hw.pagesize) B, line $(sysctl -n hw.cachelinesize) B," \
      "macOS $(sw_vers -productVersion) ($(uname -m)), model $(sysctl -n hw.model)"
  else
    _cpu=$(sed -n 's/^model name[[:space:]]*: //p' /proc/cpuinfo 2>/dev/null | head -n 1)
    [ -n "$_cpu" ] || _cpu=$(uname -m)
    _mem=$(awk '/^MemTotal:/ { printf "%d", $2 / 1048576 }' /proc/meminfo 2>/dev/null)
    echo "$_cpu, $(getconf _NPROCESSORS_ONLN) cores, ${_mem} GiB," \
      "page $(getconf PAGESIZE) B, line $(getconf LEVEL1_DCACHE_LINESIZE 2>/dev/null || echo '?') B," \
      "$(. /etc/os-release 2>/dev/null && echo "$PRETTY_NAME"), Linux $(uname -r) ($(uname -m))"
  fi
}

# rel PATH: the path relative to the book's root (results never name the
# home folder).
rel() {
  case $1 in
    "$BOOK"/*) echo "${1#"$BOOK"/}" ;;
    *) echo "$1" ;;
  esac
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

# java_version: the JDK in one line ("Temurin-25.0.5.1+2"), no path.
java_version() {
  [ -n "$JAVA" ] || { echo "none found"; return 0; }
  "$JAVA" -version 2>&1 | sed -n '2s/^.*Runtime Environment //p' | sed 's/ *(build.*//'
}

# header COMMAND [INPUT...]: the lines every results file starts with: the
# command as the chapter writes it, the machine, the Rust used and the
# build, the JDK, the seed, each input file with its size and hash, and the
# date.
header() {
  echo "# command: $1"
  shift
  echo "# machine: $(machine)"
  echo "# rust: $(cd "$CODE" && rustc --version)"
  echo "# build: cargo build --release -j $JOBS, profile release (opt-level 3, codegen-units 1)${RUSTFLAGS:+, RUSTFLAGS=$RUSTFLAGS}"
  echo "# java: $(java_version)"
  echo "# seed: BRISK_SEED=$BRISK_SEED"
  for _f in "$@"; do
    _s=$(sha256 "$_f")
    echo "# input: $(rel "$_f") ($(wc -c <"$_f" | tr -d ' ') bytes, sha256 $(echo "$_s" | cut -c 1-12))"
  done
  echo "# date: $(date -u +%Y-%m-%d)"
}

# timed_header: the two lines a results file with times in it adds.
timed_header() {
  echo "# runs: $RUNS after a warm-up (the median, and the fastest and slowest; BRISK_RUNS)"
  echo "# timing: $TIMING_WARNING"
}

# jrun FILE.java [ARGS...]: run one of the book's Java programs the way a
# reader does (`java java/FILE.java`), niced, from the book's root. Java
# options go in JAVA_OPTS (-XX:+UseCompactObjectHeaders, ...). Under /bin/sh a
# prefix assignment before a function call stays set afterwards, so give each
# run its own subshell: ( JAVA_OPTS=-Xint jrun DeadLoop.java ) >out.txt
jrun() {
  if [ -z "$JAVA" ]; then
    echo "no JDK $JAVA_MAJOR found: set JAVA_HOME (ch00-setup.md)" >&2
    return 1
  fi
  _f=$1
  shift
  # shellcheck disable=SC2086
  (cd "$BOOK" && nice -n "$NICE" "$JAVA" ${JAVA_OPTS:-} "java/$_f" "$@")
}

# --- Checks on results (STYLE.md, Numbers: fixed facts and shapes) ---

# fixed FILE REGEX: a fixed fact (a count, a checksum, a size) is in FILE.
fixed() {
  if ! grep -q -E -e "$2" "$1"; then
    echo "$(rel "$1"): the fixed fact /$2/ is missing" >&2
    return 1
  fi
}

# nsop FILE NAME: the median ns/op of the report line "NAME: ... ns/op"
# (brisk's bench and java/Bench.java print the same shape).
nsop() {
  awk -v n="$2: " 'index($0, n) == 1 { $0 = substr($0, length(n) + 1); print $1; exit }' "$1"
}

# shape FILE SLOW FAST MIN: the report SLOW is at least MIN times slower
# than the report FAST (a ratio, never a fixed number of nanoseconds; MIN is
# generous: about half the ratio the book's run saw).
shape() {
  _s=$(nsop "$1" "$2")
  _f=$(nsop "$1" "$3")
  if [ -z "$_s" ] || [ -z "$_f" ]; then
    echo "$(rel "$1"): no report line for '$2' or '$3'" >&2
    return 1
  fi
  if ! awk -v s="$_s" -v f="$_f" -v m="$4" 'BEGIN { exit !(f > 0 && s / f >= m) }'; then
    echo "$(rel "$1"): '$2' / '$3' = $_s / $_f, want at least $4 times (STYLE.md, Numbers)" >&2
    return 1
  fi
}

# between FILE REGEX LOW HIGH: the first number after the text REGEX on its
# line lies in [LOW, HIGH] (instructions per iteration, a ratio).
between() {
  _v=$(grep -E -e "$2" "$1" | head -n 1 | sed -E "s/^.*$2[^0-9]*([0-9][0-9.]*).*$/\1/")
  if [ -z "$_v" ] || ! awk -v v="$_v" -v lo="$3" -v hi="$4" 'BEGIN { exit !(v >= lo && v <= hi) }'; then
    echo "$(rel "$1"): /$2/ gave '$_v', want $3 to $4" >&2
    return 1
  fi
}

# counters: true when brisk's meter reads the chip's counts on this machine
# (a Mac; Linux on its own hardware with kernel.perf_event_paranoid at 2 or
# lower). A virtual machine on a Mac has none, and brisk then prints times
# alone: run.sh skips the checks on instructions and checks its shapes in
# nanoseconds where it would use cycles. Asks the meter once a run.
counters() {
  if [ -z "${_counters:-}" ]; then
    if [ -x "$BRISK" ] && "$BRISK" meter 2>/dev/null | grep -q '^counters: '; then
      _counters=yes
    else
      _counters=no
      echo "note: brisk's meter reads no counters here; the checks on counts are skipped" >&2
    fi
  fi
  [ "$_counters" = yes ]
}

# flagged FILE...: warn (do not fail) when a report says some runs left the
# P cores: the median may be off; rerun when the Mac is quieter.
flagged() {
  for _f in "$@"; do
    if grep -q '\[flagged' "$_f"; then
      echo "warning: $(rel "$_f") has runs flagged off the P cores; rerun when the Mac is quieter" >&2
    fi
  done
}

# --- Privacy: no login, host or home folder in any result ---

_me=$(id -un 2>/dev/null || true)
_host=$(hostname -s 2>/dev/null || hostname 2>/dev/null || true)

# scrub FILE...: rewrite each file in place: this checkout's path becomes
# ".", the home folder "~", the login "<user>" and the host name "<host>".
# Every run.sh scrubs its results before check_private.
scrub() {
  mkdir -p "$OUT"
  for _f in "$@"; do
    _t=$(mktemp "$OUT/scrub.XXXXXX")
    sed -e "s#$BOOK#.#g" -e "s#$HOME#~#g" "$_f" |
      { if [ -n "$_me" ] && [ ${#_me} -ge 3 ]; then sed "s/$_me/<user>/g"; else cat; fi; } |
      { if [ -n "$_host" ] && [ ${#_host} -ge 3 ]; then sed "s/$_host/<host>/g"; else cat; fi; } >"$_t"
    cat "$_t" >"$_f"
    rm -f "$_t"
  done
}

# check_private FILE...: stop if a results file names the home folder, a
# home path (the Mac's or Linux's users folder), the login or the host.
check_private() {
  for _f in "$@"; do
    if grep -q -e "$HOME" -e '/U[s]ers/' -e '/home/' "$_f" ||
      { [ ${#_me} -ge 3 ] && grep -q -e "$_me" "$_f"; } ||
      { [ ${#_host} -ge 3 ] && grep -q -e "$_host" "$_f"; }; then
      echo "$(rel "$_f") names the home folder, a home path, the login or the host" >&2
      return 1
    fi
  done
}

# timeit N COMMAND [ARGS...]: run the command N times (niced), print its
# output from the first run, then one line: "# wall: median 0.41 s, min
# 0.40 s, max 0.44 s, 5 runs". For a whole program's wall time; a
# benchmark inside brisk or Bench.java reports its own runs.
timeit() {
  _n=$1
  shift
  mkdir -p "$OUT"
  _times=$(mktemp "$OUT/timeit.XXXXXX")
  _i=0
  while [ "$_i" -lt "$_n" ]; do
    if [ "$_i" = 0 ]; then
      { /usr/bin/time -p nice -n "$NICE" sh -c 'exec "$@" 2>/dev/null' sh "$@"; } 2>>"$_times"
    else
      { /usr/bin/time -p nice -n "$NICE" sh -c 'exec "$@" 2>/dev/null' sh "$@" >/dev/null; } 2>>"$_times"
    fi
    _i=$((_i + 1))
  done
  awk '$1 == "real" { print $2 }' "$_times" | sort -n | awk '{ t[NR] = $1 }
    END { m = (NR % 2) ? t[(NR + 1) / 2] : (t[NR / 2] + t[NR / 2 + 1]) / 2
          printf "# wall: median %.2f s, min %.2f s, max %.2f s, %d runs\n", m, t[1], t[NR], NR }'
  rm -f "$_times"
}
