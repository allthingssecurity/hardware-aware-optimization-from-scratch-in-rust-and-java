//! The single writer (chapter 8): the Disruptor's ideas on top of the
//! ring of chapter 7.
//!
//! - `Sequence`: how far one stage has got, the number of items it has
//!   finished. It only goes up, it sits on a 128-byte block of its own,
//!   and only its own stage writes it: one writer, any number of readers.
//! - `Wait`: what a stage does while a sequence it needs is behind: spin,
//!   spin and then yield the core, or park until another thread wakes it.
//! - `slowest`: the smallest of several sequences, the most a stage that
//!   depends on all of them may take.
//!
//! Learning code: measured and tested, not hardened.

use crate::share::Padded;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{Acquire, Release};
use std::thread::Thread;

/// One stage's count of finished items. Only the stage that owns it calls
/// `set`; every other thread only calls `get`.
#[derive(Debug, Default)]
pub struct Sequence(Padded<AtomicU64>);

impl Sequence {
    /// Read another stage's count (Acquire: the items it counts are
    /// visible to this thread once the count is).
    #[inline]
    pub fn get(&self) -> u64 {
        self.0.0.load(Acquire)
    }

    /// Publish this stage's count (Release: every item before it is
    /// visible to a thread that reads the count). A plain store: with one
    /// writer, no add can be lost.
    #[inline]
    pub fn set(&self, n: u64) {
        self.0.0.store(n, Release)
    }
}

/// The smallest of `seqs`: a stage that depends on all of them may take
/// items up to this number, and no further.
pub fn slowest(seqs: &[&Sequence]) -> u64 {
    seqs.iter().map(|s| s.get()).min().unwrap_or(u64::MAX)
}

/// How a stage waits for a sequence that is behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// Read it again at once, with the core's spin hint between reads.
    Spin,
    /// Spin `SPINS` times, then give the core back to the operating
    /// system after every read (`yield_now`).
    Yield,
    /// Sleep until another thread wakes this one (`unpark`), then read
    /// it again. Whoever moves the sequence must call `wake`.
    Park,
}

/// How many times `Wait::Yield` reads before it starts to yield.
pub const SPINS: u32 = 100;

impl Wait {
    pub const ALL: [Wait; 3] = [Wait::Spin, Wait::Yield, Wait::Park];

    pub fn name(self) -> &'static str {
        match self {
            Wait::Spin => "spin",
            Wait::Yield => "yield",
            Wait::Park => "park",
        }
    }

    pub fn parse(s: &str) -> Option<Wait> {
        Wait::ALL.into_iter().find(|w| w.name() == s)
    }

    /// Wait until `seq` reaches `want`; return the value read, which may
    /// be more.
    #[inline]
    pub fn until(self, seq: &Sequence, want: u64) -> u64 {
        let mut reads = 0;
        loop {
            let now = seq.get();
            if now >= want {
                return now;
            }
            self.pause(&mut reads);
        }
    }

    /// One step of a wait, between two reads of what the thread waits
    /// for; `reads` counts the steps so far.
    #[inline]
    pub fn pause(self, reads: &mut u32) {
        match self {
            Wait::Spin => std::hint::spin_loop(),
            Wait::Yield if *reads < SPINS => {
                *reads += 1;
                std::hint::spin_loop();
            }
            Wait::Yield => std::thread::yield_now(),
            // park may return early, with no wake: the caller reads again
            Wait::Park => std::thread::park(),
        }
    }

    /// After moving a sequence another thread may be parked on: wake it.
    /// Spin and Yield wait without sleeping, so they need no wake.
    #[inline]
    pub fn wake(self, waiter: &Thread) {
        if self == Wait::Park {
            waiter.unpark();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sequence_is_alone_on_its_block() {
        assert_eq!(size_of::<Sequence>(), 128);
        assert_eq!(align_of::<Sequence>(), 128);
        let s = Sequence::default();
        s.set(7);
        assert_eq!(s.get(), 7);
    }

    #[test]
    fn the_gate_is_the_slowest() {
        let [a, b, c]: [Sequence; 3] = Default::default();
        a.set(6);
        b.set(4);
        c.set(9);
        assert_eq!(slowest(&[&a, &b, &c]), 4);
        assert_eq!(slowest(&[]), u64::MAX);
    }

    #[test]
    fn names_round_trip() {
        for w in Wait::ALL {
            assert_eq!(Wait::parse(w.name()), Some(w));
        }
        assert_eq!(Wait::parse("sleep"), None);
    }

    /// Two threads count to n in turn, each waiting for the other's
    /// sequence, with each strategy.
    #[test]
    fn ping_pong_with_every_strategy() {
        for w in Wait::ALL {
            let (ping, pong) = (Sequence::default(), Sequence::default());
            let main = std::thread::current();
            std::thread::scope(|s| {
                let (ping, pong) = (&ping, &pong);
                let other = s.spawn(move || {
                    for i in 1..=1000 {
                        w.until(ping, i);
                        pong.set(i);
                        w.wake(&main);
                    }
                });
                let other = other.thread().clone();
                for i in 1..=1000 {
                    ping.set(i);
                    w.wake(&other);
                    w.until(pong, i);
                }
            });
            assert_eq!((ping.get(), pong.get()), (1000, 1000));
        }
    }
}
