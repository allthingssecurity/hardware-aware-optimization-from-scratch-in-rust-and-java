# Chapter 2: what surprised us while writing it

## Skipping 15 numbers in 16 made the pass slower

What happened: over a 256 MiB array, one load every 128 bytes (2,097,152 loads) took longer as a whole pass than one
load every 8 bytes (33,554,432 loads).

Evidence: `results/raw/ch02-lines.txt`, "stride 8 B over 256 MiB" and "stride 128 B over 256 MiB": about 0.11 ns
and 2.4 ns a load on an M4 Pro Mac, so about 3.8 ms against about 5.0 ms a pass (`ch02_byhand`, §2.5).

Cause: both passes bring in every 128-byte line once; the line is the cost. At stride 8 the 16 loads of a line
overlap with the next lines' misses and the prefetcher streams ahead; at stride 128 every load is a new line, and
there are fewer loads in flight per line to hide each wait behind. Shown by the stride table itself: the time per
load stops growing at 128 bytes from main memory (64 from L2).

## The sysctl everyone quotes reports the slow cores

What happened: `sysctl hw.l1dcachesize hw.l2cachesize` printed 65536 and 4194304 on an M4 Pro Mac, while the chase's
first step ended at 128 KiB and its second near 16 MiB.

Evidence: `sysctl hw.perflevel0.l1dcachesize hw.perflevel0.l2cachesize` prints 131072 and 16777216
(`results/raw/ch02-sysctl.txt`); `hw.perflevel1.*` prints the plain keys' values.

Cause: on this machine the plain keys give the E cores' (perflevel1) sizes. The chapter names the perflevel0 keys.

## The P core that ran at a third of its clock

What happened: in one full run of `run.sh` the stride test over 8 MiB took 0.376 ns a load at stride 8 and 1.33 at
stride 64, three times the times of every other run, with no flag from the bench.

Evidence: cycles / ns in those lines was about 1.5 (cycles a nanosecond), against the meter's 4.5 GHz; the next two
runs of the same program gave 0.10 and 0.53 ns at 4 cycles a nanosecond. The Mac was running another program at 100 %
of a core the whole time.

Cause: the cycles were on a P core (no flag), but the core ran slow. `run.sh` now warns when a timed line's cycles a
nanosecond fall under three quarters of the meter's clock, and the book quotes only a run with no warning.

## A run in which every program was flagged, and a run that was not

What happened: between 8:20 and 8:50 on 18 December, nine full runs of `run.sh` in a row each had some lines flagged
off the P cores (a few runs of 7 with cycles on an E core), and in two of them DRAM latency rose from 122 to 145 ns and
the meter's clock fell from 4.50 to 4.04 GHz.

Evidence: the runs' saved copies (not kept in the repository); the lines that were flagged moved from file to file.

Cause: another program kept a core busy for the whole half hour. The quoted results are from the one run whose files
were all unflagged but one (`ch02-lines.txt`), plus `ch02-lines.txt` from an earlier run of the same half hour with no
flagged line; each file's header has its own run's date. The stride test also got longer passes (1 GiB a timed run)
after its 8 MiB half caught the clock still rising in two runs.

## A day 16 times bigger cost the same per tick

What happened: we expected the 70,605,962-byte day (1,600,000 ticks) to cost more per tick than the 4,290,693-byte day,
because it is past the L2, the SLC and the TLB's reach.

Evidence: `results/raw/ch02-replay-big.txt` against `results/raw/ch02-replay.txt`: the same ns a tick within a few
percent, the same instructions and IPC.

Cause: the reader reads the day from first byte to last, and the prefetcher streams it; the replay spends its cycles
on about 4,100 instructions a tick (IPC about 5.5), not on waiting for memory.

## The gain is as big as the noise

What happened: reading the day in place removed 9 % of the replay's instructions (4,140 to 3,761 a tick), but the
time ratio over the full runs of `run.sh` ranged from 1.02 to 1.13 (the quoted run: 1.03), while another program kept one core busy.

Cause: the change is small because the replay does not wait for memory; the busy Mac moves a median by a few percent.
`run.sh` checks the instructions (at least 5 % fewer) and that the in-place reader is not slower, not a fixed gain.

## Java: one String a line either way

What happened: Tom's in-place reader (decode the day once, `substring` each line) was no faster than `readLine`.

Evidence: `results/raw/ch02-java-replay.txt`; the allocated bytes a tick went up (1,081 to 1,179), not down.

Cause: `String.split` needs a `String`, so each line is still copied out; the whole-day `String` is one more copy of
the day each replay (about 98 bytes a tick more).
