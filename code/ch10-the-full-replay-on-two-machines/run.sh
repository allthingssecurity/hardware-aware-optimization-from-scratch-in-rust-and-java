#!/bin/sh
# Chapter 10, "The full replay, on two machines": every run the chapter
# quotes, then the checks. Two halves, by the machine it runs on:
#   - on macOS (the book's M4 Pro Mac), or Linux on arm64: every row of
#     the running table in one process, Rust and Java, chapter 10's scan and the store-then-load
#     test, into results/raw/ch10-*.txt; then the checks on those and on
#     the x86 results already in results/raw/ch10-x86-*.txt;
#   - on Linux on x86-64 (the book's Google Cloud VM, or your own): the
#     same rows and the x86 checks (64-byte lines, AVX2, perf stat, 4 KiB
#     and huge pages, pinning with taskset, the two ordering tests) into
#     results/raw/ch10-x86-*.txt, then the same checks on them.
# The fixed facts exactly, the shapes with room to spare (never a time
# against a fixed number of nanoseconds). For verifiers: the chapter itself
# never asks the reader to run this script.
#   sh code/ch10-the-full-replay-on-two-machines/run.sh
#   MACHINE_NOTE='Google Cloud c4-standard-4, ...' sh code/ch10-.../run.sh
# (MACHINE_NOTE, on Linux: a line about the machine that the system cannot
# tell, put at the front of each x86 file's machine line.)
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch10
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"
EX=$CARGO_TARGET_DIR/release/examples
DAY=$OUT/$CH/day.txt
JDAY=code/lab/out/$CH/day.txt
JV="--add-modules jdk.incubator.vector"

# med FILE NAME: the median of the report line "NAME: X ..."
med() { nsop "$1" "$2"; }
# atleast A B MIN WHAT: A / B >= MIN, or say WHAT and fail
atleast() {
  awk -v a="$1" -v b="$2" -v m="$3" 'BEGIN { exit !(a != "" && b > 0 && a / b >= m) }' ||
    { echo "$4: $1 / $2, want at least $3 times" >&2; exit 1; }
}
# count FILE REGEX: the first number after REGEX on its line, commas dropped
count() {
  grep -E -e "$2" "$1" | head -n 1 | sed -E "s/^.*$2[^0-9]*([0-9][0-9,]*).*$/\1/" | tr -d ,
}
# zero FILE REGEX WHAT / nonzero FILE REGEX WHAT: that count is 0, or not
zero() {
  [ "$(count "$1" "$2")" = 0 ] || { echo "$(rel "$1"): $3: want 0, got $(count "$1" "$2")" >&2; exit 1; }
}
nonzero() {
  _c=$(count "$1" "$2")
  [ -n "$_c" ] && [ "$_c" -gt 0 ] || { echo "$(rel "$1"): $3: want more than 0, got '$_c'" >&2; exit 1; }
}

# pc FILE NAME WHICH: ns of WHICH (p50, p99, p99.9, max) on chapter 9's
# line "NAME: p50 125 ns, p99 295 ns, ..." (ns, µs or ms)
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

# timer_irqs: each CPU's count of local timer interrupts so far (Linux,
# the LOC line of /proc/interrupts); irq_diff BEFORE AFTER prints how many
# each CPU took in between
timer_irqs() {
  awk '/^ *LOC:/ { for (i = 2; $i ~ /^[0-9]+$/; i++) printf "%s ", $i }' /proc/interrupts
}
irq_diff() {
  echo "$1|$2" | awk -F'|' '{ n = split($1, a, " "); split($2, b, " ")
      s = "  timer interrupts meanwhile, CPU 0 to " n - 1 ":"
      for (i = 1; i <= n; i++) s = s " " b[i] - a[i]
      print s }'
}

# asm_of BIN FUNCTION...: each function as the disassembler prints it,
# addresses dropped (objdump -M intel on x86-64, for Intel's own syntax)
asm_of() {
  _b=$1
  shift
  _m=""
  [ "$(uname -m)" = x86_64 ] && _m="-M intel"
  for _fn in "$@"; do
    # shellcheck disable=SC2086
    objdump -d -C $_m --no-show-raw-insn "$_b" | sed -n "/<$_fn>:\$/,/ret\$/p" |
      sed -E 's/^ *[0-9a-f]+:[[:space:]]+/    /; s/^[0-9a-f]+ </</; s/[[:space:]]+; =[0-9]+$//; s/[[:space:]]+# [0-9a-f]+ <.*$//'
  done
}

# The digests every row prints, in Rust and in Java (both halves).
check_rows() {
  _r=$1 _j=$2 _w=$3
  fixed "$_r" '^100,000 ticks: 80,186 quotes, 19,814 trades, 1,480 crossed$'
  for n in 1 2 3 4 5 6 7 8 10; do
    fixed "$_r" "^digest row $n a66bc139e9923bdb\$"
  done
  for n in 1 2 3 4 5 6 7 8; do
    fixed "$_j" "^digest row $n a66bc139e9923bdb\$"
  done
  fixed "$_w" '^digest row 10 a66bc139e9923bdb$'
  # the shape of the table: the struct of arrays (row 3) at least 1.5
  # times the naive replay, and the threads (rows 6 to 8) at least 6 times
  # (Java 3 times) on a machine with 4 threads
  atleast "$(med "$_r" "row 1, naive replay")" "$(med "$_r" "row 3, soa replay")" 1.5 "$(rel "$_r"): row 3"
  atleast "$(med "$_r" "row 1, naive replay")" "$(med "$_r" "row 8, owner replay")" 6 "$(rel "$_r"): row 8"
  atleast "$(med "$_j" "row 1, naive replay")" "$(med "$_j" "row 8, one owner, yield")" 3 "$(rel "$_j"): row 8"
}

# The x86 checks, on the files the Linux half wrote.
check_x86() {
  X=$RAW/$CH-x86
  fixed "$X-machine.txt" '^line size \(getconf LEVEL1_DCACHE_LINESIZE\): 64$'
  fixed "$X-machine.txt" '^page size \(getconf PAGESIZE\): 4096$'
  fixed "$X-machine.txt" '^flags: .*avx2'
  fixed "$X-version.txt" '^brisk 0\.10\.0$'
  fixed "$X-test.txt" '^test result: ok\.'
  if grep '^test result:' "$X-test.txt" | grep -q -v '^test result: ok\.'; then
    echo "$CH-x86-test.txt: a test binary did not pass" >&2
    exit 1
  fi
  fixed "$X-check.txt" '^brisk 0\.10\.0: builds clean, std only, [0-9]+ tests pass .*Java files compile'
  fixed "$X-meter.txt" '^counters: perf_event_open'
  between "$X-meter.txt" 'per iteration:' 9.99 10.01
  check_rows "$X-replay.txt" "$X-java-replay.txt" "$X-java-replay-wide.txt"
  # AVX2: the same answer from every scan; 32 bytes at a time at least 1.3
  # times as fast as 8 in a u64 (the book's run: 2.3); and row 10 (row 8
  # with AVX2) no slower than row 8 within the spread
  fixed "$X-scan.txt" 'the same from every scan: yes$'
  fixed "$X-scan.txt" '^32 bytes, AVX2: '
  shape "$X-scan.txt" "8 bytes in a u64" "32 bytes, AVX2" 1.3
  grep -q 'vpcmpeqb.*ymm' "$X-asm.txt" || { echo "$CH-x86-asm.txt: no vpcmpeqb on a ymm register" >&2; exit 1; }
  # 64-byte lines: two threads on two cores, 8 bytes apart at least 2
  # times slower than 64 apart; on one core's two threads, much less
  shape "$X-share.txt" "two cores, 8 bytes apart" "two cores, 64 bytes apart" 2
  # pages: 8,192 nodes spread one to a 4 KiB page at least 1.5 times
  # slower than packed (the book's run: 2.5); 16,384 at least 1.8 times
  # slower in 4 KiB pages than in huge pages (the book's run: 3.7)
  shape "$X-pages.txt" "8192 pages spread, 4 KiB pages" "8192 pages packed" 1.5
  shape "$X-pages.txt" "16384 pages spread, 4 KiB pages" "16384 pages spread, huge pages" 1.8
  # SeqCst's store is an xchg on x86-64; Relaxed and Release are a mov
  grep -q 'xchg' "$X-sb-asm.txt" || { echo "$CH-x86-sb-asm.txt: no xchg in seq_cst" >&2; exit 1; }
  # the ordering tests: message passing never reordered on x86, store
  # then load seen with Relaxed and with Release/Acquire, never with SeqCst
  for o in "store Relaxed, load Relaxed" "store Release, load Relaxed" \
    "store Relaxed, load Acquire" "store Release, load Acquire"; do
    zero "$X-litmus.txt" "$o: [0-9,]+ reads, " "message passing, $o"
  done
  nonzero "$X-sb.txt" 'stores Relaxed, loads Relaxed: both read 0 in' "store then load, Relaxed"
  nonzero "$X-sb.txt" 'stores Release, loads Acquire: both read 0 in' "store then load, Release/Acquire"
  zero "$X-sb.txt" 'stores SeqCst, loads SeqCst: both read 0 in' "store then load, SeqCst"
  fixed "$X-perf.txt" 'branch-misses'
  fixed "$X-perf.txt" 'cycles'
  # live: every way's book is the naive replay's, pinned or not, in Rust
  # and in Java; and perf stat counted the operating system's moves
  fixed "$X-live.txt" '^digest a66bc139e9923bdb \(published at once, spin\)$'
  [ "$(grep -c '^this run: p50 ' "$X-live.txt")" -ge 3 ] || { echo "$CH-x86-live.txt: want three runs or more" >&2; exit 1; }
  fixed "$X-live.txt" '^  timer interrupts meanwhile, CPU 0 to [0-9]+:( [0-9]+)+$'
  fixed "$X-java-live.txt" '^digest a66bc139e9923bdb \(published at once, scan\)$'
}

if [ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ]; then
  # ------------------------------------------------------------------
  # The Linux half (x86-64): results/raw/ch10-x86-*.txt
  X=$RAW/$CH-x86
  # each file's machine line: the note, then what the system says
  xheader() {
    header "$@" | sed "s|^# machine: |# machine: ${MACHINE_NOTE:+$MACHINE_NOTE; }|"
  }
  nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk --examples
  { xheader "the machine: lscpu, getconf, the kernel's settings (in code/)"
    lscpu | grep -E '^(Architecture|Model name|Thread\(s\) per core|Core\(s\) per socket|Socket\(s\)|L1d cache|L1i cache|L2 cache|L3 cache|NUMA node\(s\)|Hypervisor vendor):' |
      sed -E 's/[[:space:]]+/ /g'
    echo "lscpu -e=CPU,CORE,SOCKET,NODE:"
    lscpu -e=CPU,CORE,SOCKET,NODE
    echo "flags: $(grep -o -w -E 'avx2|avx512f|avx512bw|amx_tile' /proc/cpuinfo | sort -u | tr '\n' ' ')"
    echo "line size (getconf LEVEL1_DCACHE_LINESIZE): $(getconf LEVEL1_DCACHE_LINESIZE)"
    echo "page size (getconf PAGESIZE): $(getconf PAGESIZE)"
    echo "transparent huge pages: $(cat /sys/kernel/mm/transparent_hugepage/enabled)"
    echo "kernel.perf_event_paranoid: $(cat /proc/sys/kernel/perf_event_paranoid)"
    echo "performance counters (/sys/bus/event_source/devices): $(ls /sys/bus/event_source/devices | tr '\n' ' ')"
    echo "java -XX:+PrintFlagsFinal -version | grep -E 'UseAVX|MaxVectorSize|OnSpinWaitInst':"
    "$JAVA" -XX:+UnlockDiagnosticVMOptions -XX:+PrintFlagsFinal -version 2>/dev/null |
      grep -E ' (UseAVX|MaxVectorSize|OnSpinWaitInst) ' | sed -E 's/[[:space:]]+/ /g; s/^ //'
  } >"$X-machine.txt"
  { xheader "brisk --version"
    "$BRISK" --version; } >"$X-version.txt"
  { xheader "cargo test -q --release (in code/)"
    nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
  } >"$X-test.txt"
  { xheader "sh code/tools/brisk-check.sh (in the book's folder)"
    (cd "$BOOK" && sh code/tools/brisk-check.sh 2>&1) | tail -n 3
  } >"$X-check.txt"
  { xheader "cargo run -q --release -- meter (in code/)"
    nice -n "$NICE" "$BRISK" meter; } >"$X-meter.txt"

  # The day, every row of the table in one process, Rust then Java.
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" >/dev/null
  { xheader "cargo run -q --release -- replay --bench --all day.txt (in code/)" "$DAY"
    timed_header
    nice -n "$NICE" "$BRISK" replay --bench --all "$DAY"
  } >"$X-replay.txt"
  ( xheader "java --add-modules jdk.incubator.vector java/FullReplay.java code/day.txt (in the book's folder)" "$DAY"
    timed_header
    JAVA_OPTS=$JV jrun FullReplay.java "$JDAY" 2>&1 | grep -v '^WARNING: Using incubator' ) >"$X-java-replay.txt"
  ( xheader "java --add-modules jdk.incubator.vector java/FullReplay.java --wide code/day.txt (in the book's folder)" "$DAY"
    timed_header
    JAVA_OPTS=$JV jrun FullReplay.java --wide "$JDAY" 2>&1 | grep -v '^WARNING: Using incubator' ) >"$X-java-replay-wide.txt"

  # AVX2: the scan three ways, and the AVX2 loop as the disassembler
  # prints it.
  { xheader "cargo run -q --release --example ch10_scan (in code/)"
    timed_header
    nice -n "$NICE" "$EX/ch10_scan"
  } >"$X-scan.txt"
  { xheader "objdump -d -C -M intel --no-show-raw-insn target/release/examples/ch10_scan | sed -n '/avx2::seps>:\$/,/ret\$/p' | grep -E 'vmovdqu|vpcmpeqb|vpor|vpmovmskb' (in the book's folder)"
    objdump -d -C -M intel --no-show-raw-insn "$EX/ch10_scan" | sed -n '/avx2::seps>:$/,/ret$/p' |
      grep -E 'vmovdqu|vpcmpeqb|vpor|vpmovmskb' |
      sed -E 's/^ *[0-9a-f]+:[[:space:]]+/    /; s/[[:space:]]+#.*$//; s/\[rip[^]]*\]/[rip+(address)]/'
  } >"$X-asm.txt"
  ( xheader "java --add-modules jdk.incubator.vector java/ScanReplay.java code/day.txt, then with -Dbrisk.scan=widest (in the book's folder)" "$DAY"
    timed_header
    JAVA_OPTS=$JV jrun ScanReplay.java "$JDAY" 2>&1 | grep -E '^scan'
    JAVA_OPTS="$JV -Dbrisk.scan=widest" jrun ScanReplay.java "$JDAY" 2>&1 |
      grep -E '^scan, [0-9]+ bytes' ) >"$X-java-scan.txt"
  ( xheader "java --add-modules jdk.incubator.vector java/SumVector.java (in the book's folder)"
    timed_header
    JAVA_OPTS=$JV jrun SumVector.java 2>&1 | grep -v '^WARNING: Using incubator' ) >"$X-java-sums.txt"

  # 64-byte lines and pinning: two threads, each adding to its own
  # counter, pinned with taskset to two threads of different cores, then to
  # the two threads of one core.
  C0=$(lscpu -p=CPU,CORE | grep -v '^#' | awk -F, 'NR == 1 { print $2 }')
  SIB=$(lscpu -p=CPU,CORE | grep -v '^#' | awk -F, -v c="$C0" '$1 != 0 && $2 == c { print $1; exit }')
  OTHER=$(lscpu -p=CPU,CORE | grep -v '^#' | awk -F, -v c="$C0" '$2 != c { print $1; exit }')
  { xheader "taskset -c 0,$OTHER ../target/release/examples/ch06_share 2 GAP, and taskset -c 0,$SIB; then with no taskset (in code/)"
    timed_header
    echo "# CPUs 0 and $OTHER: two cores; CPUs 0 and $SIB: the two threads of one core"
    nice -n "$NICE" taskset -c 0 "$EX/ch06_share" 1 8 | sed -E "/^each thread/d"
    for gap in 8 64 128 256; do
      nice -n "$NICE" taskset -c "0,$OTHER" "$EX/ch06_share" 2 "$gap" |
        sed -E "s/^2 threads, /two cores, /; /^each thread/d"
    done
    for gap in 8 64; do
      nice -n "$NICE" taskset -c "0,$SIB" "$EX/ch06_share" 2 "$gap" |
        sed -E "s/^2 threads, /one core, two threads, /; /^each thread/d"
    done
    # no pinning: Linux places the two threads where it likes, run by run
    for i in 1 2 3; do
      nice -n "$NICE" "$EX/ch06_share" 2 8 |
        sed -E "s/^2 threads, /not pinned (try $i), /; /^each thread/d"
    done
  } >"$X-share.txt"
  CONTENDED="--add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED -XX:-RestrictContended"
  ( xheader "java $CONTENDED java/FalseShare.java, with no taskset, then under taskset -c 0,$OTHER (in the book's folder)"
    timed_header
    echo "# not pinned"
    JAVA_OPTS=$CONTENDED jrun FalseShare.java 2>&1
    echo "# taskset -c 0,$OTHER: the JVM, all its threads, on two cores"
    cd "$BOOK" && nice -n "$NICE" taskset -c "0,$OTHER" "$JAVA" $CONTENDED java/FalseShare.java 2>&1 ) >"$X-java-share.txt"

  # Live (chapter 9): the day played live on this machine; then one way of
  # it, not pinned and pinned, with the timer interrupts each CPU took
  # meanwhile (from /proc/interrupts, which any user may read)
  { xheader "cargo run -q --release -- live --bench day.txt; then live --wait spin day.txt, not pinned and under taskset, with the timer interrupts of each CPU from /proc/interrupts (in code/)" "$DAY"
    timed_header
    nice -n "$NICE" "$BRISK" live --bench "$DAY"
    for how in "not pinned" "taskset -c 0,$OTHER (two cores)" "taskset -c 0,$SIB (one core, two threads)"; do
      echo "# $how"
      pin=""
      case $how in taskset*) pin="taskset -c ${how#taskset -c }"; pin=${pin%% (*} ;; esac
      before=$(timer_irqs)
      # shellcheck disable=SC2086
      nice -n "$NICE" $pin "$BRISK" live --wait spin "$DAY" | grep -E '^(this run|digest|  max of each run)'
      irq_diff "$before" "$(timer_irqs)"
    done
    # The operating system asked to leave a core alone: systemd's services
    # (system.slice, init.scope) kept to core 0's two CPUs until the next
    # reboot, and the live replay pinned to the other core's two. Needs
    # sudo (skipped without it); put back at the end.
    OSIB=$(lscpu -p=CPU,CORE | grep -v '^#' |
      awk -F, -v o="$OTHER" '{ core[$1] = $2 } END { for (c in core) if (c != o && core[c] == core[o]) print c }')
    if [ -n "$OSIB" ] && sudo -n true 2>/dev/null; then
      for keep in "0,$SIB" ""; do
        for u in system.slice init.scope; do
          sudo systemctl set-property --runtime "$u" AllowedCPUs="$keep"
        done
        if [ -n "$keep" ]; then
          echo "# taskset -c $OTHER,$OSIB (one core, two threads), with systemd's services kept to CPUs $keep"
        else
          echo "# taskset -c $OTHER,$OSIB (one core, two threads), with nothing kept off it"
        fi
        before=$(timer_irqs)
        nice -n "$NICE" taskset -c "$OTHER,$OSIB" "$BRISK" live --wait spin "$DAY" |
          grep -E '^(this run|digest|  max of each run)'
        irq_diff "$before" "$(timer_irqs)"
      done
    fi
  } >"$X-live.txt"
  ( xheader "java -XX:+UseG1GC -Xmx512m java/LiveReplay.java code/day.txt (in the book's folder)" "$DAY"
    timed_header
    JAVA_OPTS="-XX:+UseG1GC -Xmx512m" jrun LiveReplay.java "$JDAY" 2>&1 ) >"$X-java-live.txt"

  # Pages: chapter 2's staircase with 4 KiB pages and with huge pages; and
  # chapter 2's chase, for the caches.
  { xheader "cargo run -q --release --example ch10_pages (in code/)"
    timed_header
    nice -n "$NICE" "$EX/ch10_pages"
  } >"$X-pages.txt"
  { xheader "cargo run -q --release --example ch02_chase (in code/)"
    timed_header
    nice -n "$NICE" "$EX/ch02_chase"
  } >"$X-chase.txt"

  # perf stat: the naive replay and row 8's, the counters Linux adds.
  { xheader "perf stat -e cycles,instructions,branch-misses,cache-misses,L1-dcache-load-misses,dTLB-load-misses ../target/release/brisk replay [--owner yield] day.txt (in code/)" "$DAY"
    timed_header
    for k in "" "--owner yield"; do
      echo "# brisk replay $k day.txt"
      # shellcheck disable=SC2086
      nice -n "$NICE" perf stat -e cycles,instructions,branch-misses,cache-misses,L1-dcache-load-misses,dTLB-load-misses \
        "$BRISK" replay $k "$DAY" 2>&1 >/dev/null | sed -E "s#$DAY#day.txt#" | grep -v '^ *$'
    done
  } >"$X-perf.txt"

  # The two ordering tests: chapter 7's message passing, and store then load.
  { xheader "cargo run -q --release --example ch07_litmus (in code/)"
    nice -n "$NICE" "$EX/ch07_litmus"
  } >"$X-litmus.txt"
  { xheader "cargo run -q --release --example ch10_sb (in code/)"
    nice -n "$NICE" "$EX/ch10_sb"
  } >"$X-sb.txt"
  { xheader "objdump -d -C -M intel --no-show-raw-insn of ch10_sb's three tests and ch07_litmus's writer and reader (in the book's folder)"
    asm_of "$EX/ch10_sb" "ch10_sb::relaxed" "ch10_sb::release_acquire" "ch10_sb::seq_cst"
    asm_of "$EX/ch07_litmus" "ch07_litmus::writer::<false>" "ch07_litmus::reader::<false>"
  } >"$X-sb-asm.txt"
  ( xheader "java java/Litmus.java (in the book's folder)"
    jrun Litmus.java 2>&1 ) >"$X-java-litmus.txt"

  scrub "$X"-*.txt
  check_private "$X"-*.txt
  check_x86
  rm -rf "${OUT:?}/${CH:?}"
  echo "$CH: the x86 runs match the book ($(rel "$RAW")/$CH-x86-*.txt)"
  exit 0
fi

# --------------------------------------------------------------------
# The Mac half: results/raw/ch10-*.txt (not -x86-); Linux on arm64 runs
# it too, in place of the Mac's
nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk \
  --example ch10_byhand --example ch10_scan --example ch10_sb

{ header "cargo run -q --release --example ch10_byhand -- --answers (in code/)"
  nice -n "$NICE" "$EX/ch10_byhand" --answers
} >"$RAW/$CH-byhand.txt"
{ header "brisk --version"
  "$BRISK" --version; } >"$RAW/$CH-version.txt"
{ header "cargo run -q --release -- meter (in code/)"
  nice -n "$NICE" "$BRISK" meter
} >"$RAW/$CH-meter.txt"
{ header "cargo test -q --release (in code/)"
  nice -n "$NICE" cargo test -q --release -j "$JOBS" 2>&1 | grep '^test result:'
} >"$RAW/$CH-test.txt"

{ header "cargo run -q --release -- gen --ticks 100000 --text day.txt (in code/)"
  nice -n "$NICE" "$BRISK" gen --ticks 100000 --text "$DAY" | sed "s#$DAY#day.txt#"
} >"$RAW/$CH-gen.txt"
{ header "cargo run -q --release -- replay --bench --all day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" replay --bench --all "$DAY"
} >"$RAW/$CH-replay.txt"
{ header "cargo run -q --release --example ch10_scan (in code/)"
  timed_header
  nice -n "$NICE" "$EX/ch10_scan"
} >"$RAW/$CH-scan.txt"
{ header "cargo run -q --release --example ch10_sb (in code/)"
  nice -n "$NICE" "$EX/ch10_sb"
} >"$RAW/$CH-sb.txt"
{ header "objdump -d -C --no-show-raw-insn of ch10_sb's three tests (in the book's folder)"
  asm_of "$EX/ch10_sb" "ch10_sb::relaxed" "ch10_sb::release_acquire" "ch10_sb::seq_cst"
} >"$RAW/$CH-sb-asm.txt"
( header "java --add-modules jdk.incubator.vector java/FullReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS=$JV jrun FullReplay.java "$JDAY" 2>&1 | grep -v '^WARNING: Using incubator' ) >"$RAW/$CH-java-replay.txt"
( header "java --add-modules jdk.incubator.vector java/FullReplay.java --wide code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS=$JV jrun FullReplay.java --wide "$JDAY" 2>&1 | grep -v '^WARNING: Using incubator' ) >"$RAW/$CH-java-replay-wide.txt"
# Tom's row 8 in five JVMs, then in five with -Xbatch: without it, the
# code the JIT makes for row 8 depends on what the threads were doing
# while it compiled, and stays so for the JVM (warstories-ch10.md)
( header "java --add-modules jdk.incubator.vector java/FullReplay.java code/day.txt in 5 JVMs, then java -Xbatch ... in 5 more; rows 1, 7 and 8 of each (in the book's folder)" "$DAY"
  timed_header
  for opt in "" -Xbatch; do
    for i in 1 2 3 4 5; do
      echo "# JVM $i${opt:+, $opt}"
      JAVA_OPTS="$opt $JV" jrun FullReplay.java "$JDAY" 2>&1 | grep -E '^row (1|7|8),'
    done
  done ) >"$RAW/$CH-java-row8.txt"

{ header "cargo run -q --release -- live day.txt (in code/)" "$DAY"
  timed_header
  nice -n "$NICE" "$BRISK" live "$DAY"
} >"$RAW/$CH-live.txt"
( header "java -XX:+UseG1GC -Xmx512m java/LiveReplay.java code/day.txt (in the book's folder)" "$DAY"
  timed_header
  JAVA_OPTS="-XX:+UseG1GC -Xmx512m" jrun LiveReplay.java "$JDAY" 2>&1 ) >"$RAW/$CH-java-live.txt"

# The running table: rows 1 to 9 as their chapters left them, and row 10
# from this run, its "x naive" the naive replay's median divided by row
# 10's, both timed in one process.
R=$RAW/$CH-replay.txt
J=$RAW/$CH-java-replay.txt
JW=$RAW/$CH-java-replay-wide.txt
R_NAIVE=$(med "$R" "row 1, naive replay")
R_8=$(med "$R" "row 8, owner replay")
R_10=$(med "$R" "row 10, owner replay")
J_NAIVE=$(med "$JW" "row 1, naive replay")
J_8=$(med "$J" "row 8, one owner, yield")
J_10=$(med "$JW" "row 10, one owner, yield, widest scan")
R_X=$(awk -v a="$R_NAIVE" -v b="$R_10" 'BEGIN { printf "%.1f", a / b }')
J_X=$(awk -v a="$J_NAIVE" -v b="$J_10" 'BEGIN { printf "%.1f", a / b }')
{ header "the running table after chapter 10, from ch09-table.txt, $CH-replay.txt and $CH-java-replay-wide.txt"
  timed_header
  echo "# ns per tick: the median of the runs after a warm-up, 100,000 ticks of day.txt (4,290,693 bytes)"
  echo "# x naive: rows 1 to 9 as chapter 9 left them; row 10's is this run's naive median divided by its row 10 median"
  echo "# (Rust: naive $R_NAIVE, row 8 $R_8, row 10 $R_10; Java: naive $J_NAIVE, row 10 $J_10, and row 8 $J_8 in $CH-java-replay.txt)"
  grep '^|' "$RAW/ch09-table.txt"
  echo "| 10 | the scan 32 bytes at a time on x86 (AVX2); this Mac keeps NEON's 16 | $R_10 | $R_X | $J_10 | $J_X |"
} >"$RAW/$CH-table.txt"

# The two machines side by side: every row of this chapter's runs, the
# Mac's from results/raw/ch10-*.txt and the x86 server's from
# ch10-x86-*.txt (made on Linux, already in results/raw/).
X=$RAW/$CH-x86
{ header "the two machines, from $CH-replay.txt, $CH-java-replay*.txt, $CH-live.txt, $CH-java-live.txt and the same $CH-x86-*.txt"
  echo "# x86: $(grep '^# machine: ' "$X-replay.txt" | sed 's/^# machine: //')"
  echo "# rows 1 to 8 and 10: ns per tick, the median of 7 runs after a warm-up; row 9: the p99 wait in ns, played live"
  echo "# on x86 rows 5 to 8 use chapter 5's 8-byte scan (no NEON there) and row 10 the 32-byte AVX2 scan; Java's row 10 is -Dbrisk.scan=widest"
  echo "| Row | Mac, Rust | Mac, Java | x86, Rust | x86, Java |"
  echo "|---|---|---|---|---|"
  JROWS="naive replay|in-place replay|store replay|lookup replay|scan replay|4 threads, counters padded|rings, mine 0.75|one owner, yield"
  RROWS="naive replay|in-place replay|soa replay|lookup replay|scan replay|split replay|ring replay|owner replay"
  for k in 1 2 3 4 5 6 7 8; do
    rn=$(echo "$RROWS" | cut -d'|' -f"$k")
    jn=$(echo "$JROWS" | cut -d'|' -f"$k")
    echo "| $k | $(med "$R" "row $k, $rn") | $(med "$J" "row $k, $jn") | $(med "$X-replay.txt" "row $k, $rn") | $(med "$X-java-replay.txt" "row $k, $jn") |"
  done
  echo "| 9 | $(pc "$RAW/$CH-live.txt" "this run" p99) | $(pc "$RAW/$CH-java-live.txt" "published at once, scan" p99) | $(pc "$X-live.txt" "published at once, spin" p99) | $(pc "$X-java-live.txt" "published at once, scan" p99) |"
  echo "| 10 | $R_10 | $J_10 | $(med "$X-replay.txt" "row 10, owner replay") | $(med "$X-java-replay-wide.txt" "row 10, one owner, yield, widest scan") |"
} >"$RAW/$CH-machines.txt"

# --- the checks ---
scrub "$RAW/$CH"-*.txt
check_private "$RAW/$CH"-*.txt
fixed "$RAW/$CH-version.txt" '^brisk 0\.10\.0$'
fixed "$RAW/$CH-test.txt" '^test result: ok\.'
if grep '^test result:' "$RAW/$CH-test.txt" | grep -q -v '^test result: ok\.'; then
  echo "ch10-test.txt: a test binary did not pass" >&2
  exit 1
fi
fixed "$RAW/$CH-gen.txt" '^day.txt: 100,000 ticks, seed fennick, text, 4,290,693 bytes$'
check_rows "$R" "$J" "$JW"
# on this Mac row 10 runs row 8's code: within the spread of a busy Mac
atleast "$R_10" "$R_8" 0.8 "ch10-replay.txt: row 10 against row 8"
atleast "$R_8" "$R_10" 0.8 "ch10-replay.txt: row 8 against row 10"
fixed "$RAW/$CH-scan.txt" 'the same from every scan: yes$'
fixed "$RAW/$CH-scan.txt" '^16 bytes, NEON: '
shape "$RAW/$CH-scan.txt" "one byte at a time" "16 bytes, NEON" 2
nonzero "$RAW/$CH-sb.txt" 'stores Relaxed, loads Relaxed: both read 0 in' "store then load, Relaxed"
zero "$RAW/$CH-sb.txt" 'stores SeqCst, loads SeqCst: both read 0 in' "store then load, SeqCst"
fixed "$RAW/$CH-table.txt" '^\| 10 \| the scan 32 bytes at a time on x86 \(AVX2\); this Mac keeps NEON.s 16 \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \| [0-9.]+ \|$'
fixed "$RAW/$CH-live.txt" '^digest a66bc139e9923bdb \(this run\)$'
fixed "$RAW/$CH-java-live.txt" '^digest a66bc139e9923bdb \(published at once, scan\)$'
fixed "$RAW/$CH-java-row8.txt" '^# JVM 5, -Xbatch$'
if [ "$(grep -c '^row 8, one owner, yield: ' "$RAW/$CH-java-row8.txt")" != 10 ]; then
  echo "ch10-java-row8.txt: want row 8 from 10 JVMs" >&2
  exit 1
fi
if grep -E '^\| [0-9]+ \|' "$RAW/$CH-machines.txt" | grep -q -E '\|  \|'; then
  echo "ch10-machines.txt: a cell is empty" >&2
  exit 1
fi
flagged "$R" "$RAW/$CH-scan.txt"
# the x86 half's files, made on Linux (results/raw/ch10-x86-*.txt)
check_private "$RAW/$CH"-x86-*.txt
check_x86
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: all runs match the book ($(rel "$RAW")/$CH-*.txt)"
