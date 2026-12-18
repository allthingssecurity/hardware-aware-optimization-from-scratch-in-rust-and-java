#!/bin/sh
# Chapter 10, section 10.8: the day played live on CPUs that Linux was
# asked, when it started, to leave alone. Linux on x86-64 only, and only
# after a reboot with the kernel options that set those CPUs aside (on the
# book's server, the two hardware threads of its second core):
#   nohz_full=1,3 rcu_nocbs=1,3
# (not isolcpus=: under it, taskset -c 1,3 left both of the replay's
# threads on one CPU; results/raw/warstories-ch10.md).
# It plays the day with chapter 9's live replay (spin, published at once)
# on the set-aside CPUs, then on the other two, counting each CPU's timer
# interrupts meanwhile, into results/raw/ch10-x86-quiet.txt. run.sh, on an
# ordinary boot, makes every other ch10-x86 file; this script changes none
# of them. For verifiers: the chapter never asks a reader to run it.
#   MACHINE_NOTE='Google Cloud c4-standard-4, ...' sh code/ch10-.../quiet.sh
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lab/env.sh"
CH=ch10
RAW=$RESULTS/raw
mkdir -p "$RAW" "$OUT/$CH"
cd "$CODE"
[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || { echo "$CH: quiet.sh is for Linux on x86-64" >&2; exit 1; }
SET_ASIDE=$(cat /sys/devices/system/cpu/nohz_full 2>/dev/null | grep -v null || true)
[ -n "$SET_ASIDE" ] || { echo "$CH: no CPUs set aside (boot with nohz_full=...)" >&2; exit 1; }
# nohz_full= takes ranges (1-3) too; quiet.sh wants a list: 1,3
case $SET_ASIDE in *-*) echo "$CH: give nohz_full= a list of CPUs, not a range" >&2; exit 1 ;; esac
nice -n "$NICE" cargo build -q --release -j "$JOBS" --bin brisk
DAY=$OUT/$CH/day.txt
"$BRISK" gen --ticks 100000 --text "$DAY" >/dev/null
timer_irqs() {
  awk '/^ *LOC:/ { for (i = 2; $i ~ /^[0-9]+$/; i++) printf "%s ", $i }' /proc/interrupts
}
irq_diff() {
  echo "$1|$2" | awk -F'|' '{ n = split($1, a, " "); split($2, b, " ")
      s = "  timer interrupts meanwhile, CPU 0 to " n - 1 ":"
      for (i = 1; i <= n; i++) s = s " " b[i] - a[i]
      print s }'
}
REST=$(lscpu -p=CPU | grep -v '^#' | awk -v s=",$SET_ASIDE," 'index(s, "," $1 ",") == 0' | paste -s -d, -)
{ header "cargo run -q --release -- live --wait spin day.txt under taskset, on the CPUs set aside at boot and on the others, with each CPU's timer interrupts from /proc/interrupts (in code/)" "$DAY" |
    sed "s|^# machine: |# machine: ${MACHINE_NOTE:+$MACHINE_NOTE; }|"
  timed_header
  echo "kernel options: $(grep -o -E '(nohz_full|isolcpus|rcu_nocbs)=[^ ]+' /proc/cmdline | paste -s -d' ' -)"
  echo "CPUs set aside (/sys/devices/system/cpu/nohz_full): $SET_ASIDE; the others: $REST"
  for cpus in "$SET_ASIDE" "$REST"; do
    if [ "$cpus" = "$SET_ASIDE" ]; then echo "# taskset -c $cpus (set aside)"; else echo "# taskset -c $cpus (the others)"; fi
    before=$(timer_irqs)
    nice -n "$NICE" taskset -c "$cpus" "$BRISK" live --wait spin "$DAY" | grep -E '^(this run|digest|  max of each run)'
    irq_diff "$before" "$(timer_irqs)"
  done
} >"$RAW/$CH-x86-quiet.txt"
scrub "$RAW/$CH-x86-quiet.txt"
check_private "$RAW/$CH-x86-quiet.txt"
fixed "$RAW/$CH-x86-quiet.txt" '^digest a66bc139e9923bdb \(this run\)$'
rm -rf "${OUT:?}/${CH:?}"
echo "$CH: the set-aside runs are in $(rel "$RAW")/$CH-x86-quiet.txt"
