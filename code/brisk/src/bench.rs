//! The bench harness: warm up, run the work N times (7 by default), and
//! report the median with the fastest and slowest run, per operation.
//!
//! ```no_run
//! use brisk::bench::{Bench, black_box};
//! let v: Vec<u64> = (0..1_000_000).collect();
//! let r = Bench::new().run("sum", v.len() as u64, || {
//!     black_box(&v).iter().sum::<u64>()
//! });
//! println!("{r}");
//! ```
//!
//! Three habits from the lab probe (research/lab-probe.md, section 1):
//! - one run misleads: the first run pays for page faults, cold caches and
//!   a clock that has not yet ramped up, so `warmup` runs are thrown away;
//! - the median of 7 or more is steady to a percent or two on a quiet Mac;
//!   min and max show how far apart the runs were;
//! - on a Mac, each benchmark thread asks for the fast cores
//!   (`prefer_fast_cores`), and a run whose cycles were not all on P cores
//!   is flagged: it measured a slower CPU.

pub use std::hint::black_box;

use crate::meter::{Meter, Reading, fmt_ns};
use std::fmt;

/// Ask the scheduler to run the calling thread on the fast cores: on macOS
/// the QoS class USER_INTERACTIVE (there is no pinning on macOS: this is a
/// request, and the P-core share check catches a run where it was not
/// granted). Elsewhere it does nothing and returns false.
pub fn prefer_fast_cores() -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::sys::mac::set_qos_user_interactive()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// The opposite request: run the calling thread as background work (QoS
/// BACKGROUND), which macOS places on the efficient cores. Only for
/// showing what a run there looks like; never for a measurement the book
/// quotes as brisk's time.
pub fn prefer_efficient_cores() -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::sys::mac::set_qos_background()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Median, minimum and maximum of a set of samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub median: f64,
    pub min: f64,
    pub max: f64,
    pub n: usize,
}

impl Stats {
    /// None for an empty set. NaN samples are not allowed.
    pub fn of(samples: &[f64]) -> Option<Stats> {
        if samples.is_empty() {
            return None;
        }
        let mut v = samples.to_vec();
        v.sort_by(|a, b| a.total_cmp(b));
        let n = v.len();
        let median = if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2.0
        };
        Some(Stats {
            median,
            min: v[0],
            max: v[n - 1],
            n,
        })
    }

    /// (max - min) / median: 0.05 means the runs were within 5 % of the
    /// median's size of each other.
    pub fn spread(&self) -> f64 {
        if self.median == 0.0 {
            0.0
        } else {
            (self.max - self.min) / self.median
        }
    }
}

/// How to run a benchmark.
#[derive(Clone, Copy, Debug)]
pub struct Bench {
    pub warmup: usize,
    pub runs: usize,
}

impl Default for Bench {
    fn default() -> Self {
        Bench { warmup: 1, runs: 7 }
    }
}

/// What a benchmark measured: every timed run, and the work each did.
#[derive(Clone, Debug)]
pub struct Report {
    pub name: String,
    /// Operations in one run (elements summed, messages passed, ...), so
    /// the report can say "per operation".
    pub ops: u64,
    pub runs: Vec<Reading>,
}

impl Bench {
    /// 1 warm-up run and 7 timed runs.
    pub fn new() -> Bench {
        Bench::default()
    }

    /// The defaults, overridden by BRISK_RUNS and BRISK_WARMUP when set
    /// (code/lab/env.sh passes RUNS through).
    pub fn from_env() -> Bench {
        let get = |k: &str, d: usize| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        let d = Bench::default();
        Bench {
            warmup: get("BRISK_WARMUP", d.warmup),
            runs: get("BRISK_RUNS", d.runs).max(1),
        }
    }

    pub fn runs(mut self, n: usize) -> Bench {
        self.runs = n.max(1);
        self
    }

    pub fn warmup(mut self, n: usize) -> Bench {
        self.warmup = n;
        self
    }

    /// Run `f` warmup + runs times on this thread (after asking for the
    /// fast cores), timing and counting each timed run. `ops` is the
    /// number of operations one call of `f` does. `f`'s result goes
    /// through black_box, so the compiler cannot drop the work.
    pub fn run<R>(
        &self,
        name: &str,
        ops: u64,
        mut f: impl FnMut() -> R,
    ) -> Report {
        prefer_fast_cores();
        for _ in 0..self.warmup {
            black_box(f());
        }
        let runs = (0..self.runs)
            .map(|_| {
                let m = Meter::start();
                black_box(f());
                m.stop()
            })
            .collect();
        Report {
            name: name.to_string(),
            ops: ops.max(1),
            runs,
        }
    }
}

impl Bench {
    /// `run`, done again (up to 3 times in all) when some of its runs
    /// spent cycles off the P cores: the Mac was busy, and a flagged median
    /// is never quoted (STYLE.md). Returns the last report, which is still
    /// flagged if all three were.
    pub fn run_unflagged<R>(
        &self,
        name: &str,
        ops: u64,
        mut f: impl FnMut() -> R,
    ) -> Report {
        let mut report = self.run(name, ops, &mut f);
        for _ in 1..3 {
            if report.flagged().is_empty() {
                break;
            }
            report = self.run(name, ops, &mut f);
        }
        report
    }
}

impl Report {
    /// Nanoseconds per operation, over the runs.
    pub fn ns_per_op(&self) -> Stats {
        let v: Vec<f64> = self
            .runs
            .iter()
            .map(|r| r.ns as f64 / self.ops as f64)
            .collect();
        Stats::of(&v).expect("a report has at least one run")
    }

    /// Cycles per operation, when the machine gives counters.
    pub fn cycles_per_op(&self) -> Option<Stats> {
        let v: Option<Vec<f64>> = self
            .runs
            .iter()
            .map(|r| r.cycles().map(|c| c as f64 / self.ops as f64))
            .collect();
        Stats::of(&v?)
    }

    /// Instructions per operation (the median: for a fixed loop it is the
    /// same in every run).
    pub fn instructions_per_op(&self) -> Option<f64> {
        let v: Option<Vec<f64>> = self
            .runs
            .iter()
            .map(|r| r.instructions().map(|c| c as f64 / self.ops as f64))
            .collect();
        Stats::of(&v?).map(|s| s.median)
    }

    /// Instructions per cycle (the median of the runs).
    pub fn ipc(&self) -> Option<f64> {
        let v: Option<Vec<f64>> = self.runs.iter().map(Reading::ipc).collect();
        Stats::of(&v?).map(|s| s.median)
    }

    /// Cores busy (chapter 8): the median of the runs' CPU time over wall
    /// time, every thread of the process together.
    pub fn cores_busy(&self) -> Option<Stats> {
        let v: Option<Vec<f64>> =
            self.runs.iter().map(Reading::cores_busy).collect();
        Stats::of(&v?)
    }

    /// Operations per second, from the median time.
    pub fn ops_per_sec(&self) -> f64 {
        1e9 / self.ns_per_op().median
    }

    /// The runs (counted from 1) that spent cycles off the P cores (macOS).
    pub fn flagged(&self) -> Vec<usize> {
        self.runs
            .iter()
            .enumerate()
            .filter(|(_, r)| r.off_p_cores())
            .map(|(i, _)| i + 1)
            .collect()
    }
}

/// A per-operation figure with sensible digits: "0.257", "3.47", "41.2",
/// "512".
pub fn fmt_per_op(x: f64) -> String {
    if x < 1.0 {
        format!("{x:.3}")
    } else if x < 10.0 {
        format!("{x:.2}")
    } else if x < 100.0 {
        format!("{x:.1}")
    } else {
        format!("{x:.0}")
    }
}

impl fmt::Display for Report {
    /// One line: name, ns per op (median, min, max), runs; then cycles,
    /// instructions and IPC where the machine counts them; then any runs
    /// flagged for leaving the P cores.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let t = self.ns_per_op();
        write!(
            f,
            "{}: {} ns/op (min {}, max {}, {} runs",
            self.name,
            fmt_per_op(t.median),
            fmt_per_op(t.min),
            fmt_per_op(t.max),
            t.n
        )?;
        if self.ops == 1 {
            write!(f, ", median {}", fmt_ns(t.median))?;
        }
        write!(f, ")")?;
        if let Some(c) = self.cycles_per_op() {
            write!(f, ", {} cycles/op", fmt_per_op(c.median))?;
        }
        if let Some(i) = self.instructions_per_op() {
            write!(f, ", {} instructions/op", fmt_per_op(i))?;
        }
        if let Some(ipc) = self.ipc() {
            write!(f, ", IPC {ipc:.2}")?;
        }
        let flagged = self.flagged();
        if !flagged.is_empty() {
            write!(
                f,
                " [flagged: run {} not all on P cores]",
                flagged
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meter::Counts;

    #[test]
    fn median_odd_and_even() {
        let s = Stats::of(&[5.0, 1.0, 3.0]).unwrap();
        assert_eq!((s.median, s.min, s.max, s.n), (3.0, 1.0, 5.0, 3));
        let s = Stats::of(&[4.0, 1.0, 3.0, 2.0]).unwrap();
        assert_eq!(s.median, 2.5);
        assert_eq!(Stats::of(&[]), None);
    }

    #[test]
    fn spread_is_relative() {
        let s = Stats::of(&[9.0, 10.0, 11.0]).unwrap();
        assert!((s.spread() - 0.2).abs() < 1e-12);
        assert_eq!(Stats::of(&[0.0, 0.0]).unwrap().spread(), 0.0);
    }

    #[test]
    fn median_ignores_one_outlier() {
        // seven runs, one of them disturbed: the median does not move
        let s = Stats::of(&[10.0, 10.1, 9.9, 10.0, 55.0, 10.2, 9.8]).unwrap();
        assert_eq!(s.median, 10.0);
        assert_eq!(s.max, 55.0);
    }

    fn reading(ns: u64, cycles: u64, p: u64) -> Reading {
        Reading {
            ns,
            counts: Some(Counts {
                instructions: 2 * cycles,
                cycles,
                p_cycles: Some(p),
            }),
            cpu_ns: Some(3 * ns),
        }
    }

    #[test]
    fn report_per_op_and_flags() {
        let r = Report {
            name: "t".into(),
            ops: 100,
            runs: vec![
                reading(1000, 400, 400),
                reading(1200, 480, 400),
                reading(1100, 440, 440),
            ],
        };
        let t = r.ns_per_op();
        assert_eq!((t.median, t.min, t.max), (11.0, 10.0, 12.0));
        assert_eq!(r.cycles_per_op().unwrap().median, 4.4);
        assert_eq!(r.instructions_per_op(), Some(8.8));
        assert_eq!(r.ipc(), Some(2.0));
        assert_eq!(r.flagged(), vec![2]);
        assert_eq!(r.cores_busy().unwrap().median, 3.0);
        assert!(
            r.to_string()
                .starts_with("t: 11.0 ns/op (min 10.0, max 12.0, 3 runs)")
        );
        assert!(
            r.to_string()
                .ends_with("[flagged: run 2 not all on P cores]")
        );
    }

    #[test]
    fn bench_runs_warmup_plus_runs() {
        let mut calls = 0;
        let r = Bench::new().warmup(2).runs(3).run("count", 1, || {
            calls += 1;
            calls
        });
        assert_eq!(calls, 5);
        assert_eq!(r.runs.len(), 3);
    }

    #[test]
    fn per_op_digits() {
        assert_eq!(fmt_per_op(0.2571), "0.257");
        assert_eq!(fmt_per_op(3.474), "3.47");
        assert_eq!(fmt_per_op(41.23), "41.2");
        assert_eq!(fmt_per_op(512.4), "512");
    }
}
