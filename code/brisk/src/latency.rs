//! How long each tick waited (chapter 9), kept as a histogram.
//!
//! A live replay of 100,000 ticks gives 100,000 times. Keeping them all
//! and sorting them would work, but a histogram keeps only counts: how
//! many times fell between 992 and 1,007 ns, how many between 1,008 and
//! 1,023, and so on. The buckets grow with the values, 32 to each power of
//! two, so a bucket is never wider than 1/32 of the values it holds (about
//! 3 %), from 0 ns to centuries, in 1,920 counters: 15 KiB, however many
//! ticks. The idea is Gil Tene's HdrHistogram's; this is a small version
//! of it, written for this book.

use crate::meter::{fmt_ns, group};
use std::fmt;

/// Each power of two is cut into 2^SUB_BITS = 32 buckets.
pub const SUB_BITS: u32 = 5;
/// The counters: values 0 to 63 have one each, then 32 for each power of
/// two from 2^6 to 2^63: 64 + 58 × 32 = 1,920.
pub const BUCKETS: usize = (64 - SUB_BITS as usize + 1) << SUB_BITS;

/// The bucket a value goes in. Below 64 the bucket is the value itself.
/// Above, the value's highest bit says which power of two it is in, and
/// the 5 bits after it say which of that power's 32 slices.
#[inline]
pub fn bucket(v: u64) -> usize {
    let top = 63 - (v | 1).leading_zeros(); // the highest bit that is 1
    let shift = top.saturating_sub(SUB_BITS);
    ((shift as usize) << SUB_BITS) + (v >> shift) as usize
}

/// The smallest and the largest value bucket `i` holds.
pub fn bounds(i: usize) -> (u64, u64) {
    if i < 2 << SUB_BITS {
        return (i as u64, i as u64);
    }
    let shift = (i >> SUB_BITS) as u32 - 1;
    let low = ((i - ((shift as usize) << SUB_BITS)) as u64) << shift;
    (low, low + ((1u64 << shift) - 1))
}

/// Counts of values (nanoseconds, in this book) by bucket, with the exact
/// count, total, smallest and largest.
#[derive(Clone, Debug)]
pub struct Histogram {
    counts: Box<[u64]>,
    n: u64,
    total: u128,
    min: u64,
    max: u64,
}

impl Default for Histogram {
    fn default() -> Self {
        Histogram::new()
    }
}

impl Histogram {
    /// An empty histogram. Its 1,920 counters are allocated here, once:
    /// recording a value never allocates.
    pub fn new() -> Histogram {
        Histogram {
            counts: vec![0; BUCKETS].into_boxed_slice(),
            n: 0,
            total: 0,
            min: u64::MAX,
            max: 0,
        }
    }

    /// Count one value: one counter goes up by 1.
    #[inline]
    pub fn record(&mut self, v: u64) {
        self.counts[bucket(v)] += 1;
        self.n += 1;
        self.total += v as u128;
        self.min = self.min.min(v);
        self.max = self.max.max(v);
    }

    /// Add another histogram's counts to this one (several runs as one).
    pub fn merge(&mut self, other: &Histogram) {
        for (a, b) in self.counts.iter_mut().zip(other.counts.iter()) {
            *a += b;
        }
        self.n += other.n;
        self.total += other.total;
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }

    /// How many values were recorded.
    pub fn count(&self) -> u64 {
        self.n
    }

    /// The largest value recorded, exactly (0 if none).
    pub fn max(&self) -> u64 {
        self.max
    }

    /// The average: every value added up, divided by how many.
    pub fn mean(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.total as f64 / self.n as f64
        }
    }

    /// The value that `p` % of the values are at or below. Its rank, the
    /// place it would have in the sorted list, is n × p / 100 rounded up;
    /// walk the buckets from the smallest, adding up their counts, to the
    /// bucket that holds that rank, and give that bucket's largest value
    /// (never more than the largest recorded).
    pub fn percentile(&self, p: f64) -> u64 {
        if self.n == 0 {
            return 0;
        }
        let rank = ((self.n as f64 * p / 100.0).ceil() as u64).clamp(1, self.n);
        let mut seen = 0;
        for (i, &c) in self.counts.iter().enumerate() {
            seen += c;
            if seen >= rank {
                return bounds(i).1.min(self.max);
            }
        }
        self.max
    }
}

impl fmt::Display for Histogram {
    /// "p50 125 ns, p99 167 ns, p99.9 1.34 µs, max 10.33 µs, mean 145 ns
    /// (100,000 ticks)"
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let p = |q| fmt_ns(self.percentile(q) as f64);
        write!(
            f,
            "p50 {}, p99 {}, p99.9 {}, max {}, mean {} ({} ticks)",
            p(50.0),
            p(99.0),
            p(99.9),
            fmt_ns(self.max as f64),
            fmt_ns(self.mean()),
            group(self.n)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_by_hand() {
        // section 9.3: 1,000 ns lies between 512 and 1,023, cut into 32
        // buckets of 16 ns; it lands in the one from 992 to 1,007
        assert_eq!(bounds(bucket(1_000)), (992, 1_007));
        assert_eq!(bucket(1_000), 190);
        assert_eq!(BUCKETS, 1_920);
        assert_eq!(BUCKETS * 8, 15_360);
        for v in 0..64 {
            assert_eq!(bounds(bucket(v)), (v, v));
        }
        assert_eq!(bounds(bucket(64)), (64, 65));
        assert_eq!(bucket(u64::MAX), BUCKETS - 1);
    }

    #[test]
    fn buckets_cover_every_value_once() {
        assert_eq!(bounds(0).0, 0);
        for i in 1..BUCKETS {
            let (lo, hi) = bounds(i);
            assert_eq!(lo, bounds(i - 1).1 + 1, "bucket {i}");
            assert!(hi >= lo);
            assert_eq!(bucket(lo), i);
            assert_eq!(bucket(hi), i);
            // never wider than 1/32 of its smallest value
            assert!(hi - lo < lo / 32 + 1, "bucket {i}");
        }
        assert_eq!(bounds(BUCKETS - 1).1, u64::MAX);
    }

    #[test]
    fn ten_ticks_by_hand() {
        // section 9.2's ten ticks, in microseconds
        let mut h = Histogram::new();
        for v in [3, 2, 4, 3, 74, 2, 3, 4, 2, 3] {
            h.record(v);
        }
        assert_eq!(h.count(), 10);
        assert_eq!(h.mean(), 10.0);
        assert_eq!(h.percentile(50.0), 3);
        assert_eq!(h.percentile(90.0), 4);
        assert_eq!(h.percentile(99.0), 74);
        assert_eq!(h.max(), 74);
    }

    #[test]
    fn percentiles_of_a_thousand_and_a_merge() {
        // 1 to 1,000 ns once each: p99.9 is the 999th, p50 the 500th,
        // each within its bucket's width
        let mut a = Histogram::new();
        let mut b = Histogram::new();
        for v in 1..=1_000u64 {
            if v % 2 == 0 { a.record(v) } else { b.record(v) }
        }
        a.merge(&b);
        assert_eq!(a.count(), 1_000);
        assert_eq!(a.max(), 1_000);
        assert_eq!(a.percentile(50.0), 503); // 500 is in 496 to 503
        assert_eq!(a.percentile(99.9), 1_000); // 999 is in 992 to 1,007
        assert_eq!(a.percentile(100.0), 1_000);
        assert_eq!(Histogram::new().percentile(99.0), 0);
    }
}
