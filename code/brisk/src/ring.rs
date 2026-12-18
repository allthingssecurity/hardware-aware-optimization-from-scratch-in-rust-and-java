//! A ring between two threads (chapter 7): one thread puts messages in,
//! another takes them out, in order, through a fixed array of slots used
//! in a circle.
//!
//! - `Ring`: the slots and the two counters. `tail` counts the messages
//!   put in (only the producer writes it), `head` the messages taken out
//!   (only the consumer writes it). Message number `n` lives in slot
//!   `n & mask`; the ring holds `tail - head` messages.
//! - `Producer` and `Consumer`: the two ends. `Ring::split` hands out one
//!   of each, and only once, so there is one producer and one consumer.
//! - The chapter's three steps: `push_naive` and `pop_naive` read the
//!   other side's counter for every message and publish their own after
//!   every message; `push` and `pop` keep a copy of the other side's
//!   counter and read it again only when the copy says full or empty
//!   ("cached indices", `batch` 1), and with a larger `batch` publish
//!   their own counter once every `batch` messages ("batched").
//! - The two counters sit `gap` bytes apart (8: side by side; 128: each
//!   on a 128-byte block of its own), so the chapter can measure both.
//! - Chapter 8: `wait_with` gives an end a wait strategy (`seq::Wait`)
//!   and the other end's thread, to wake when it publishes. Without it an
//!   end waits as in chapter 7, reading the counter again at once.
//!
//! The counters use release and acquire: a `Release` store of `tail` makes
//! the slots written before it visible to the thread whose `Acquire` load
//! reads that tail, and the same for `head` and the slots freed before it.
//!
//! The slots hold `Copy` values only, so a message left in the ring when
//! it is dropped needs no clean-up. Learning code: measured and tested,
//! not hardened; a production ring does more (the text says what).

use crate::seq::Wait;
use crate::share::Padded;
use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::{Acquire, Release};
use std::thread::Thread;

/// The counters' block: 32 × 8 = 256 bytes, on a 128-byte boundary.
const COUNTERS: usize = 32;

/// A ring of `capacity` slots for messages of type `T`, between one
/// producer thread and one consumer thread.
pub struct Ring<T> {
    slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    /// capacity - 1: `n & mask` is `n % capacity` for a power of two.
    mask: usize,
    /// head is `counters[0]`; tail is `counters[tail_at]`.
    counters: Padded<[AtomicUsize; COUNTERS]>,
    tail_at: usize,
    /// Set when either end is dropped, so the other stops waiting.
    closed: AtomicBool,
    split: bool,
}

// SAFETY: a Ring is shared by two threads, the producer and the consumer.
// The slots are the only part they both touch that is not an atomic, and
// they never touch the same slot at the same time: the producer writes
// only slots the consumer has given back (message numbers from head +
// capacity down to tail, which the consumer does not read), the consumer
// reads only slots the producer has published (from head up to tail).
// `split` hands out one producer and one consumer per ring, and the
// release and acquire pair on each counter makes the slot's bytes reach
// the other thread before the counter that says they are there. `T: Send`
// because each message moves from one thread to the other. If this were
// false, two threads could touch one slot at once, and the consumer could
// read a message half written or one the producer had not written yet.
unsafe impl<T: Send> Sync for Ring<T> {}

impl<T: Copy + Send> Ring<T> {
    /// A ring of `capacity` slots (a power of two), its counters `gap`
    /// bytes apart (8 to 128, by 8).
    pub fn new(capacity: usize, gap: usize) -> Ring<T> {
        assert!(capacity.is_power_of_two(), "a power of two slots");
        assert!(
            gap.is_multiple_of(8) && (8..=128).contains(&gap),
            "gap 8 to 128"
        );
        let slots = (0..capacity)
            .map(|_| UnsafeCell::new(MaybeUninit::uninit()))
            .collect();
        Ring {
            slots,
            mask: capacity - 1,
            counters: Padded(std::array::from_fn(|_| AtomicUsize::new(0))),
            tail_at: gap / 8,
            closed: AtomicBool::new(false),
            split: false,
        }
    }

    /// The two ends, each publishing its counter once every `batch`
    /// messages. A ring splits once: a second call panics.
    pub fn split(
        &mut self,
        batch: usize,
    ) -> (Producer<'_, T>, Consumer<'_, T>) {
        assert!(!self.split, "a ring has one producer and one consumer");
        assert!(
            batch >= 1 && batch <= self.capacity(),
            "batch 1 to capacity"
        );
        self.split = true;
        let ring = &*self;
        let p = Producer {
            ring,
            tail: 0,
            published: 0,
            head: 0,
            batch,
            looks: 0,
            wait: None,
        };
        let c = Consumer {
            ring,
            head: 0,
            published: 0,
            tail: 0,
            batch,
            looks: 0,
            wait: None,
        };
        (p, c)
    }
}

impl<T> Ring<T> {
    pub fn capacity(&self) -> usize {
        self.mask + 1
    }

    fn head(&self) -> &AtomicUsize {
        &self.counters.0[0]
    }

    fn tail(&self) -> &AtomicUsize {
        &self.counters.0[self.tail_at]
    }

    /// The slot of message number `n`.
    fn slot(&self, n: usize) -> *mut MaybeUninit<T> {
        self.slots[n & self.mask].get()
    }
}

/// The producer's end: it writes messages and moves the tail.
pub struct Producer<'r, T> {
    ring: &'r Ring<T>,
    /// The next message number to write: this thread's own count.
    tail: usize,
    /// The tail the consumer has been told about.
    published: usize,
    /// This thread's copy of the consumer's head.
    head: usize,
    batch: usize,
    /// How many times this end read the other end's counter.
    looks: u64,
    /// Chapter 8: how to wait, and the consumer's thread, to wake.
    wait: Option<(Wait, Thread)>,
}

impl<T: Copy + Send> Producer<'_, T> {
    /// Wait for room with `wait`, and wake `consumer` (the consumer's
    /// thread) after every publish, in case it parked.
    pub fn wait_with(&mut self, wait: Wait, consumer: Thread) {
        self.wait = Some((wait, consumer));
    }

    /// Step 1: read the consumer's head before every message, and publish
    /// the tail after every message. Err(x) if the consumer has gone.
    pub fn push_naive(&mut self, x: T) -> Result<(), T> {
        let cap = self.ring.capacity();
        loop {
            self.looks += 1;
            if self.tail - self.ring.head().load(Acquire) < cap {
                break;
            }
            if self.ring.closed.load(Acquire) {
                return Err(x);
            }
        }
        self.write(x);
        self.publish();
        Ok(())
    }

    /// Steps 2 and 3: read the consumer's head only when the copy says the
    /// ring is full, and publish the tail once every `batch` messages.
    #[inline]
    pub fn push(&mut self, x: T) -> Result<(), T> {
        if self.tail - self.head == self.ring.capacity() {
            self.publish(); // the consumer must see all we wrote
            if !self.wait_for_room() {
                return Err(x);
            }
        }
        self.write(x);
        if self.tail - self.published >= self.batch {
            self.publish();
        }
        Ok(())
    }

    /// How many times this end has read the consumer's head.
    pub fn looks(&self) -> u64 {
        self.looks
    }

    /// Tell the consumer about every message written so far.
    #[inline]
    pub fn publish(&mut self) {
        self.ring.tail().store(self.tail, Release);
        self.published = self.tail;
        if let Some((w, consumer)) = &self.wait {
            w.wake(consumer);
        }
    }

    #[inline]
    fn write(&mut self, x: T) {
        // SAFETY: slot `tail` is the producer's. The consumer has given
        // back every message before `head`, and tail - head < capacity,
        // so this slot holds no message the consumer still has to read;
        // the consumer reads only below the published tail, which is at
        // most `tail`. One producer per ring (`split`), so no other
        // thread writes here. The Acquire load that read `head` ordered
        // the consumer's last read of this slot before this write. If this
        // were false, the write would overwrite a message the consumer had
        // not read yet: lost, or read half old and half new.
        unsafe { self.ring.slot(self.tail).write(MaybeUninit::new(x)) };
        self.tail += 1;
    }

    /// Read the consumer's head until there is room; false if the
    /// consumer has gone.
    #[cold]
    fn wait_for_room(&mut self) -> bool {
        let cap = self.ring.capacity();
        let mut reads = 0;
        loop {
            self.looks += 1;
            self.head = self.ring.head().load(Acquire);
            if self.tail - self.head < cap {
                return true;
            }
            if self.ring.closed.load(Acquire) {
                return false;
            }
            if let Some((w, _)) = &self.wait {
                w.pause(&mut reads);
            }
        }
    }
}

impl<T> Drop for Producer<'_, T> {
    /// The producer has gone: publish what it wrote, and say so.
    fn drop(&mut self) {
        self.ring.tail().store(self.tail, Release);
        self.ring.closed.store(true, Release);
        if let Some((w, consumer)) = &self.wait {
            w.wake(consumer);
        }
    }
}

/// The consumer's end: it reads messages and moves the head.
pub struct Consumer<'r, T> {
    ring: &'r Ring<T>,
    /// The next message number to read: this thread's own count.
    head: usize,
    /// The head the producer has been told about.
    published: usize,
    /// This thread's copy of the producer's tail.
    tail: usize,
    batch: usize,
    /// How many times this end read the other end's counter.
    looks: u64,
    /// Chapter 8: how to wait, and the producer's thread, to wake.
    wait: Option<(Wait, Thread)>,
}

impl<T: Copy + Send> Consumer<'_, T> {
    /// Wait for messages with `wait`, and wake `producer` (the producer's
    /// thread) after every publish, in case it parked.
    pub fn wait_with(&mut self, wait: Wait, producer: Thread) {
        self.wait = Some((wait, producer));
    }

    /// Step 1: read the producer's tail before every message, and publish
    /// the head after every message. None once the producer has gone and
    /// every message is read.
    pub fn pop_naive(&mut self) -> Option<T> {
        loop {
            self.looks += 1;
            if self.ring.tail().load(Acquire) != self.head {
                break;
            }
            if self.ring.closed.load(Acquire)
                && self.ring.tail().load(Acquire) == self.head
            {
                return None;
            }
        }
        let x = self.read();
        self.publish();
        Some(x)
    }

    /// Steps 2 and 3: read the producer's tail only when the copy says the
    /// ring is empty, and publish the head once every `batch` messages
    /// (and always before waiting, so the producer never waits for room
    /// the consumer has already made).
    #[inline]
    pub fn pop(&mut self) -> Option<T> {
        if self.head == self.tail {
            self.publish();
            if !self.wait_for_messages() {
                return None;
            }
        }
        let x = self.read();
        if self.head - self.published >= self.batch {
            self.publish();
        }
        Some(x)
    }

    /// How many times this end has read the producer's tail.
    pub fn looks(&self) -> u64 {
        self.looks
    }

    /// Tell the producer about every slot read so far.
    #[inline]
    pub fn publish(&mut self) {
        self.ring.head().store(self.head, Release);
        self.published = self.head;
        if let Some((w, producer)) = &self.wait {
            w.wake(producer);
        }
    }

    #[inline]
    fn read(&mut self) -> T {
        // SAFETY: head < tail, and the producer published a tail above
        // `head` with a Release store that this thread read with Acquire,
        // so the producer's write of this slot happened before this read,
        // and the producer will not write it again until the head passes
        // it. One consumer per ring (`split`). If this were false, the read
        // would return bytes never written (MaybeUninit's slot as it was
        // made: undefined behaviour) or an old message a second time.
        let x = unsafe { (*self.ring.slot(self.head)).assume_init() };
        self.head += 1;
        x
    }

    /// Read the producer's tail until a message is there; false if the
    /// producer has gone and left nothing more.
    #[cold]
    fn wait_for_messages(&mut self) -> bool {
        let mut reads = 0;
        loop {
            self.looks += 1;
            self.tail = self.ring.tail().load(Acquire);
            if self.tail != self.head {
                return true;
            }
            if self.ring.closed.load(Acquire) {
                // the producer published its last tail before closing
                self.tail = self.ring.tail().load(Acquire);
                return self.tail != self.head;
            }
            if let Some((w, _)) = &self.wait {
                w.pause(&mut reads);
            }
        }
    }
}

impl<T> Drop for Consumer<'_, T> {
    /// The consumer has gone: a producer waiting for room stops waiting.
    fn drop(&mut self) {
        self.ring.closed.store(true, Release);
        if let Some((w, producer)) = &self.wait {
            w.wake(producer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Send 0..n through a ring and add them up on the other side.
    fn sum_through(
        n: u64,
        cap: usize,
        gap: usize,
        batch: usize,
        naive: bool,
    ) -> u64 {
        let mut ring = Ring::new(cap, gap);
        let (mut p, mut c) = ring.split(batch);
        std::thread::scope(|s| {
            s.spawn(move || {
                for i in 0..n {
                    let sent = if naive { p.push_naive(i) } else { p.push(i) };
                    assert!(sent.is_ok());
                }
            });
            let mut sum = 0;
            loop {
                let got = if naive { c.pop_naive() } else { c.pop() };
                match got {
                    Some(x) => sum += x,
                    None => break sum,
                }
            }
        })
    }

    #[test]
    fn every_message_arrives_once_in_order_by_sum() {
        // 0 + 1 + ... + 99,999 = 99,999 × 100,000 / 2
        let n = 100_000;
        for (cap, gap, batch, naive) in [
            (4, 8, 1, true),
            (1024, 128, 1, true),
            (4, 8, 1, false),
            (1024, 8, 1, false),
            (1024, 128, 64, false),
            (64, 128, 64, false),
            (8, 16, 3, false),
        ] {
            assert_eq!(sum_through(n, cap, gap, batch, naive), n * (n - 1) / 2);
        }
    }

    /// Chapter 8: every wait strategy, on a small ring so both ends wait
    /// often, and an end that parks is always woken.
    #[test]
    fn every_wait_strategy_delivers_every_message() {
        let n = 50_000u64;
        for w in Wait::ALL {
            for (cap, batch) in [(4, 1), (64, 16)] {
                let mut ring = Ring::new(cap, 128);
                let (mut p, mut c) = ring.split(batch);
                let sum = std::thread::scope(|s| {
                    p.wait_with(w, std::thread::current());
                    let h = s.spawn(move || {
                        for i in 0..n {
                            p.push(i).unwrap();
                        }
                    });
                    c.wait_with(w, h.thread().clone());
                    let mut sum = 0;
                    while let Some(x) = c.pop() {
                        sum += x;
                    }
                    sum
                });
                assert_eq!(sum, n * (n - 1) / 2, "{w:?} {cap} {batch}");
            }
        }
    }

    #[test]
    fn messages_come_out_in_the_order_they_went_in() {
        let mut ring = Ring::new(8, 128);
        let (mut p, mut c) = ring.split(3);
        std::thread::scope(|s| {
            s.spawn(move || {
                for i in 0..10_000u32 {
                    p.push(i).unwrap();
                }
            });
            let mut want = 0;
            while let Some(x) = c.pop() {
                assert_eq!(x, want);
                want += 1;
            }
            assert_eq!(want, 10_000);
        });
    }

    #[test]
    fn a_ring_of_four_by_hand() {
        // message numbers 5, 6, 7, 8 go to slots 1, 2, 3, 0
        let ring: Ring<u8> = Ring::new(4, 8);
        assert_eq!(ring.mask, 3);
        assert_eq!([5, 6, 7, 8].map(|n| n & ring.mask), [1, 2, 3, 0]);
        let mut ring = Ring::new(4, 8);
        let (mut p, mut c) = ring.split(1);
        for x in [10u8, 11, 12, 13] {
            p.push(x).unwrap();
        }
        assert_eq!((p.tail, p.head), (4, 0)); // full: tail - head = 4
        assert_eq!(c.pop(), Some(10));
        assert_eq!(c.pop(), Some(11));
        p.push(14).unwrap(); // slot 4 & 3 = 0, freed by the first pop
        drop(p);
        let rest: Vec<u8> = std::iter::from_fn(|| c.pop()).collect();
        assert_eq!(rest, [12, 13, 14]);
    }

    #[test]
    fn the_producer_stops_when_the_consumer_goes() {
        let mut ring = Ring::new(4, 8);
        let (mut p, c) = ring.split(1);
        for x in 0..4u8 {
            p.push(x).unwrap();
        }
        drop(c);
        assert_eq!(p.push(9), Err(9)); // full, and nobody will read
        assert_eq!(p.push_naive(9), Err(9));
    }

    #[test]
    fn the_counters_sit_where_the_gap_says() {
        let ring: Ring<u64> = Ring::new(16, 8);
        let far: Ring<u64> = Ring::new(16, 128);
        let at = |r: &Ring<u64>| {
            r.tail() as *const _ as usize - r.head() as *const _ as usize
        };
        assert_eq!((at(&ring), at(&far)), (8, 128));
        assert_eq!(ring.head() as *const _ as usize % 128, 0);
    }

    #[test]
    #[should_panic(expected = "one producer and one consumer")]
    fn a_ring_splits_once() {
        let mut ring: Ring<u8> = Ring::new(4, 8);
        drop(ring.split(1));
        let _ = ring.split(1);
    }
}
