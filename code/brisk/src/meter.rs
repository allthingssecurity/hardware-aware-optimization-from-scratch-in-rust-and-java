//! The meter: wall time, and the CPU's own counts of instructions and
//! cycles, around a piece of work.
//!
//! ```
//! let m = brisk::meter::Meter::start();
//! let s: u64 = (0..1_000_000u64).map(std::hint::black_box).sum();
//! let r = m.stop();
//! assert!(s > 0 && r.ns > 0);
//! println!("{r}");
//! ```
//!
//! Where the counts come from:
//! - **macOS**: `proc_pid_rusage(RUSAGE_INFO_V6)`, a public call that needs
//!   no root. It counts the whole process (every thread), and says how many
//!   of the cycles ran on the P cores, so a run that strayed to the E cores
//!   can be spotted (`Reading::p_share`).
//! - **Linux**: `perf_event_open` for cycles and instructions in user space,
//!   when `kernel.perf_event_paranoid` allows it (2 or lower) and the
//!   machine has the counters (most VMs do not). Otherwise the meter gives
//!   time only and `availability()` says why.
//! - Anything else: time only.
//!
//! The counts include every thread of the process, so measure with nothing
//! else running in it (one benchmark at a time, never inside `cargo test`'s
//! parallel test threads).

use std::fmt;
use std::time::Instant;

/// The counters at one moment (or the difference between two moments).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub instructions: u64,
    pub cycles: u64,
    /// Cycles on the P (performance) cores: macOS only.
    pub p_cycles: Option<u64>,
}

/// What one `Meter` measured.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// Wall time in nanoseconds (std::time::Instant).
    pub ns: u64,
    /// None when the machine gives no counters (see `availability`).
    pub counts: Option<Counts>,
    /// CPU time of the whole process over the same span, every thread
    /// together (chapter 8; `sys::cpu_time_ns`).
    pub cpu_ns: Option<u64>,
}

impl Reading {
    pub fn instructions(&self) -> Option<u64> {
        self.counts.map(|c| c.instructions)
    }

    pub fn cycles(&self) -> Option<u64> {
        self.counts.map(|c| c.cycles)
    }

    /// Instructions per cycle.
    pub fn ipc(&self) -> Option<f64> {
        let c = self.counts?;
        (c.cycles > 0).then(|| c.instructions as f64 / c.cycles as f64)
    }

    /// The share of cycles that ran on P cores, from 0.0 to 1.0 (macOS).
    pub fn p_share(&self) -> Option<f64> {
        let c = self.counts?;
        let p = c.p_cycles?;
        (c.cycles > 0).then(|| p as f64 / c.cycles as f64)
    }

    /// true when some cycles ran on an E core (macOS only; elsewhere
    /// false). Such a run measured a slower CPU: bench flags it.
    pub fn off_p_cores(&self) -> bool {
        self.counts
            .and_then(|c| c.p_cycles.map(|p| p < c.cycles))
            .unwrap_or(false)
    }

    /// Cores busy: CPU time over wall time. 2.0 means that, on average,
    /// two cores ran this process's threads for the whole span.
    pub fn cores_busy(&self) -> Option<f64> {
        let cpu = self.cpu_ns?;
        (self.ns > 0).then(|| cpu as f64 / self.ns as f64)
    }

    /// GHz: cycles per nanosecond of wall time (an average over the run).
    pub fn ghz(&self) -> Option<f64> {
        let c = self.cycles()?;
        (self.ns > 0).then(|| c as f64 / self.ns as f64)
    }
}

impl fmt::Display for Reading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", fmt_ns(self.ns as f64))?;
        match self.counts {
            Some(c) => {
                write!(
                    f,
                    ", {} instructions, {} cycles",
                    group(c.instructions),
                    group(c.cycles)
                )?;
                if let Some(ipc) = self.ipc() {
                    write!(f, ", IPC {ipc:.2}")?;
                }
                if let Some(p) = self.p_share() {
                    write!(f, ", P-core share {:.1} %", p * 100.0)?;
                }
                Ok(())
            }
            None => write!(f, " (counters unavailable)"),
        }
    }
}

/// Where the counts come from on this machine, or why there are none.
pub fn availability() -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        match crate::sys::mac::rusage_counts() {
            Some(_) => Ok("proc_pid_rusage (whole process, no root)".into()),
            None => Err("counters unavailable: proc_pid_rusage failed".into()),
        }
    }
    #[cfg(target_os = "linux")]
    {
        use crate::sys::linux::{Counter, PERF_COUNT_HW_CPU_CYCLES};
        match Counter::open(PERF_COUNT_HW_CPU_CYCLES) {
            Ok(_) => Ok("perf_event_open (user space, this process)".into()),
            Err(e) => {
                let p = crate::sys::linux::paranoid()
                    .map(|p| format!("; kernel.perf_event_paranoid is {p}"))
                    .unwrap_or_default();
                Err(format!(
                    "counters unavailable: perf_event_open: {e}{p} \
                     (time only)"
                ))
            }
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Err("counters unavailable on this system (time only)".into())
    }
}

/// A running measurement: `Meter::start()`, the work, then `stop()`.
pub struct Meter {
    t0: Instant,
    cpu0: Option<u64>,
    #[cfg(target_os = "macos")]
    c0: Option<(u64, u64, u64, u64)>,
    #[cfg(target_os = "linux")]
    perf: Option<(crate::sys::linux::Counter, crate::sys::linux::Counter)>,
}

impl Meter {
    /// Read the counters, then the clock (so the clock read is the last
    /// thing before the work).
    pub fn start() -> Meter {
        #[cfg(target_os = "macos")]
        {
            let c0 = crate::sys::mac::rusage_counts();
            Meter {
                c0,
                cpu0: crate::sys::cpu_time_ns(),
                t0: Instant::now(),
            }
        }
        #[cfg(target_os = "linux")]
        {
            use crate::sys::linux::{
                Counter, PERF_COUNT_HW_CPU_CYCLES, PERF_COUNT_HW_INSTRUCTIONS,
            };
            let perf = Counter::open(PERF_COUNT_HW_INSTRUCTIONS)
                .and_then(|i| Ok((i, Counter::open(PERF_COUNT_HW_CPU_CYCLES)?)))
                .ok();
            if let Some((i, c)) = &perf {
                i.start();
                c.start();
            }
            Meter {
                perf,
                cpu0: crate::sys::cpu_time_ns(),
                t0: Instant::now(),
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            Meter {
                cpu0: crate::sys::cpu_time_ns(),
                t0: Instant::now(),
            }
        }
    }

    /// Read the clock, then the counters, and give the difference.
    #[allow(unused_mut)]
    pub fn stop(mut self) -> Reading {
        let ns = self.t0.elapsed().as_nanos() as u64;
        #[cfg(target_os = "macos")]
        let counts = match (self.c0, crate::sys::mac::rusage_counts()) {
            (Some(a), Some(b)) => Some(Counts {
                instructions: b.0.wrapping_sub(a.0),
                cycles: b.1.wrapping_sub(a.1),
                p_cycles: Some(b.3.wrapping_sub(a.3)),
            }),
            _ => None,
        };
        #[cfg(target_os = "linux")]
        let counts = match self.perf.as_mut() {
            Some((i, c)) => match (i.stop(), c.stop()) {
                (Some(instructions), Some(cycles)) => Some(Counts {
                    instructions,
                    cycles,
                    p_cycles: None,
                }),
                _ => None,
            },
            None => None,
        };
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let counts = None;
        let cpu_ns = match (self.cpu0, crate::sys::cpu_time_ns()) {
            (Some(a), Some(b)) => Some(b.saturating_sub(a)),
            _ => None,
        };
        Reading { ns, counts, cpu_ns }
    }
}

/// Measure one call of `f`.
pub fn measure<R>(f: impl FnOnce() -> R) -> (R, Reading) {
    let m = Meter::start();
    let r = std::hint::black_box(f());
    (r, m.stop())
}

/// A loop whose instructions and cycles are known in advance: each
/// iteration is 8 dependent adds, a decrement and a branch, so 10
/// instructions, and 8 cycles (each add waits for the one before it, and
/// an add takes one cycle). `brisk meter` and the meter's test use it to
/// check that the counters tell the truth. On another architecture it is
/// a plain loop with no fixed count.
#[inline(never)]
pub fn add_chain(iterations: u64) -> u64 {
    if iterations == 0 {
        return 0;
    }
    let mut a: u64 = 0;
    #[cfg(target_arch = "aarch64")]
    {
        let mut n = iterations;
        // SAFETY: the assembly touches only the two registers given to it
        // and the flags; it reads and writes no memory and n > 0, so the
        // loop ends.
        unsafe {
            std::arch::asm!(
                "2:",
                "add {a}, {a}, #1", "add {a}, {a}, #1",
                "add {a}, {a}, #1", "add {a}, {a}, #1",
                "add {a}, {a}, #1", "add {a}, {a}, #1",
                "add {a}, {a}, #1", "add {a}, {a}, #1",
                "subs {n}, {n}, #1",
                "b.ne 2b",
                a = inout(reg) a,
                n = inout(reg) n,
                options(nomem, nostack),
            );
        }
        let _ = n;
    }
    #[cfg(target_arch = "x86_64")]
    {
        let mut n = iterations;
        // Adds of a register holding 1, not `add {a}, 1`: recent Intel
        // cores fold a chain of adds of a constant while they rename it,
        // and ran the 8 in about 2 cycles (Emerald Rapids, chapter 10).
        let one: u64 = 1;
        // SAFETY: as above: three registers and the flags, no memory,
        // n > 0.
        unsafe {
            std::arch::asm!(
                "2:",
                "add {a}, {one}", "add {a}, {one}",
                "add {a}, {one}", "add {a}, {one}",
                "add {a}, {one}", "add {a}, {one}",
                "add {a}, {one}", "add {a}, {one}",
                "dec {n}",
                "jnz 2b",
                a = inout(reg) a,
                n = inout(reg) n,
                one = in(reg) one,
                options(nomem, nostack),
            );
        }
        let _ = n;
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        for _ in 0..iterations {
            a = std::hint::black_box(a + 8);
        }
    }
    a
}

/// true where `add_chain`'s counts are fixed (10 instructions and 8 cycles
/// an iteration).
pub const ADD_CHAIN_EXACT: bool =
    cfg!(any(target_arch = "aarch64", target_arch = "x86_64"));

/// A time with a sensible unit: "812 ns", "3.41 µs", "1.207 ms", "2.513 s".
pub fn fmt_ns(ns: f64) -> String {
    if ns < 1_000.0 {
        format!("{ns:.0} ns")
    } else if ns < 1_000_000.0 {
        format!("{:.2} µs", ns / 1e3)
    } else if ns < 1_000_000_000.0 {
        format!("{:.3} ms", ns / 1e6)
    } else {
        format!("{:.3} s", ns / 1e9)
    }
}

/// 1234567 -> "1,234,567".
pub fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_digits() {
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(1000), "1,000");
        assert_eq!(group(1_234_567), "1,234,567");
    }

    #[test]
    fn formats_times() {
        assert_eq!(fmt_ns(812.0), "812 ns");
        assert_eq!(fmt_ns(3_410.0), "3.41 µs");
        assert_eq!(fmt_ns(1_207_000.0), "1.207 ms");
        assert_eq!(fmt_ns(2_513_000_000.0), "2.513 s");
    }

    #[test]
    fn add_chain_adds_eight_an_iteration() {
        assert_eq!(add_chain(0), 0);
        assert_eq!(add_chain(1000), 8000);
    }

    #[test]
    fn reading_ratios() {
        let r = Reading {
            ns: 1000,
            counts: Some(Counts {
                instructions: 3000,
                cycles: 4000,
                p_cycles: Some(3000),
            }),
            cpu_ns: Some(2000),
        };
        assert_eq!(r.ipc(), Some(0.75));
        assert_eq!(r.p_share(), Some(0.75));
        assert!(r.off_p_cores());
        assert_eq!(r.ghz(), Some(4.0));
        assert_eq!(r.cores_busy(), Some(2.0));
        let none = Reading {
            ns: 5,
            counts: None,
            cpu_ns: None,
        };
        assert_eq!(none.ipc(), None);
        assert!(!none.off_p_cores());
        assert_eq!(none.to_string(), "5 ns (counters unavailable)");
    }
}
