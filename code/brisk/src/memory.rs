//! How far away memory is (chapter 2): walks through memory whose time per
//! step is the time one load takes.
//!
//! A **pointer chase** stores, in each node, the place of the next node, so
//! the core cannot start a load before the one before it has answered: the
//! time per step is the latency of one load. Where the nodes sit, and in
//! what order the walk visits them, decide which level of memory answers.
//!
//! - `Walk::lines`: one node per 128-byte piece of memory, visited in a
//!   random order (one single loop through all of them) or in order;
//! - `Walk::pages`: one node per page, against the same nodes packed into
//!   neighbouring lines (the TLB's staircase);
//! - `strided_sum`: one 8-byte load every `stride` bytes, loads that do not
//!   wait for each other (how memory moves in lines).

use crate::ticks::Rng;

/// The spacing of the chase's nodes: one node per 128 bytes, so every step
/// lands on a new line at every level of memory (64-byte lines in L1, 128
/// beyond, on Apple silicon; 64 on most x86).
pub const NODE_SPACING: usize = 128;

/// The order a walk visits its nodes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Node 0, 1, 2, ... in address order, then back to 0.
    InOrder,
    /// A shuffled order (from the seed), still one loop through every node.
    Random,
}

/// A pointer chase: `words[i]` holds the index of the next node's word.
pub struct Walk {
    words: Vec<u32>,
    first: u32,
    nodes: usize,
}

/// The word index in `words` whose address is a multiple of `boundary` bytes
/// (the buffer is allocated with `boundary` bytes to spare).
fn first_on_boundary(words: &[u32], boundary: usize) -> usize {
    let addr = words.as_ptr() as usize;
    (boundary - addr % boundary) % boundary / 4
}

/// The visiting order of `n` nodes: 0 first, then the rest in address
/// order or shuffled (Fisher-Yates, from the seed). Linking each node to
/// the next and the last back to the first makes one single loop.
pub fn visit_order(n: usize, order: Order, seed: &str) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    if order == Order::Random {
        let mut rng = Rng::from_seed(seed);
        for i in (2..n).rev() {
            // shuffle positions 1..n, keep node 0 first
            let j = 1 + rng.below(i as u64) as usize;
            v.swap(i, j);
        }
    }
    v
}

impl Walk {
    /// `nodes` nodes, node k at the word `place(k)` (counted from an
    /// `boundary`-byte boundary), inside a buffer of `span` bytes.
    pub fn with_places(
        nodes: usize,
        span: usize,
        boundary: usize,
        place: impl Fn(usize) -> usize,
        order: Order,
        seed: &str,
    ) -> Walk {
        Walk::advised(nodes, span, boundary, place, order, seed, |_| ())
    }

    /// `with_places`, with `advise` called on the walk's memory after it
    /// is allocated and before anything is written to it (chapter 10: the
    /// moment to ask Linux for huge pages, or for none).
    pub fn advised(
        nodes: usize,
        span: usize,
        boundary: usize,
        place: impl Fn(usize) -> usize,
        order: Order,
        seed: &str,
        advise: impl FnOnce(&[u32]),
    ) -> Walk {
        assert!(nodes > 0 && span >= 4 && boundary >= 4);
        let mut words = vec![0u32; (span + boundary) / 4];
        advise(&words);
        let base = first_on_boundary(&words, boundary);
        let at = |k: usize| base + place(k);
        let v = visit_order(nodes, order, seed);
        for i in 0..nodes {
            let next = v[(i + 1) % nodes];
            words[at(v[i])] = at(next) as u32;
        }
        let first = at(v[0]) as u32;
        Walk {
            words,
            first,
            nodes,
        }
    }

    /// A chase over `bytes` of memory: one node every NODE_SPACING bytes.
    pub fn lines(bytes: usize, order: Order, seed: &str) -> Walk {
        let nodes = (bytes / NODE_SPACING).max(1);
        Walk::with_places(
            nodes,
            nodes * NODE_SPACING,
            NODE_SPACING,
            |k| k * NODE_SPACING / 4,
            order,
            seed,
        )
    }

    /// `pages` nodes, one in each page of `page` bytes (spread), or the
    /// same number of nodes in neighbouring 128-byte pieces (packed). In
    /// the spread walk the node's place inside its page moves along by one
    /// line from page to page, so the nodes do not all fall in the same
    /// corner of the caches.
    pub fn pages(pages: usize, page: usize, spread: bool, seed: &str) -> Walk {
        let lines_per_page = (page / NODE_SPACING).max(1);
        if spread {
            Walk::with_places(
                pages,
                pages * page,
                page,
                |k| (k * page + (k % lines_per_page) * NODE_SPACING) / 4,
                Order::Random,
                seed,
            )
        } else {
            Walk::with_places(
                pages,
                pages * NODE_SPACING,
                page,
                |k| k * NODE_SPACING / 4,
                Order::Random,
                seed,
            )
        }
    }

    /// `pages` nodes spread one to a page of `page` bytes, in memory for
    /// which Linux was asked, before its first write, to use huge pages
    /// of 2 MiB (`huge`) or never to (chapter 10); elsewhere the advice is
    /// a no-op. The node's line inside its page moves along with the page
    /// number and again every `page / 128` pages: in a huge page, whose
    /// 4 KiB pieces sit side by side in the chip's memory, `Walk::pages`'s
    /// spread would put every node in one of only 32 corners of the caches.
    pub fn pages_huge(
        pages: usize,
        page: usize,
        huge: bool,
        seed: &str,
    ) -> Walk {
        let lines = (page / NODE_SPACING).max(1);
        Walk::advised(
            pages,
            pages * page,
            page,
            |k| (k * page + ((k + k / lines) % lines) * NODE_SPACING) / 4,
            Order::Random,
            seed,
            |words| {
                crate::sys::huge_pages(words, huge);
            },
        )
    }

    pub fn nodes(&self) -> usize {
        self.nodes
    }

    /// Bytes of memory the walk was given (its buffer).
    pub fn buffer_bytes(&self) -> usize {
        self.words.len() * 4
    }

    /// Write every word once, so the operating system has given the walk
    /// all its memory before anything is timed.
    pub fn touch(&mut self) {
        for w in self.words.iter_mut() {
            *w = std::hint::black_box(*w);
        }
    }

    /// Take `steps` steps; the answer is where the walk ended.
    pub fn chase(&self, steps: u64) -> u32 {
        chase(&self.words, self.first, steps)
    }
}

/// The chase itself: each load's address is the answer of the load
/// before, so no two loads overlap.
#[inline(never)]
pub fn chase(words: &[u32], start: u32, steps: u64) -> u32 {
    let mut i = start;
    for _ in 0..steps {
        i = words[i as usize];
    }
    i
}

/// Add one 8-byte number every `stride` bytes of `data`: loads that do
/// not depend on each other, so many can be on their way at once.
#[inline(never)]
pub fn strided_sum(data: &[u64], stride: usize) -> u64 {
    let step = (stride / 8).max(1);
    let mut s = 0u64;
    let mut i = 0;
    while i < data.len() {
        s = s.wrapping_add(data[i]);
        i += step;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Follow a walk from its first node: it must come back after exactly
    /// `nodes` steps, having seen every node once.
    fn loop_len(w: &Walk) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut i = w.first;
        loop {
            assert!(seen.insert(i), "a node visited twice before the loop");
            i = w.words[i as usize];
            if i == w.first {
                return seen.len();
            }
        }
    }

    #[test]
    fn eight_nodes_in_order() {
        // 1 KiB: 8 nodes, 128 bytes (32 words) apart, visited 0, 1, ..., 7
        let w = Walk::lines(1024, Order::InOrder, "fennick");
        assert_eq!(w.nodes(), 8);
        let a = w.first as usize;
        for k in 0..7 {
            assert_eq!(w.words[a + 32 * k] as usize, a + 32 * (k + 1));
        }
        assert_eq!(w.words[a + 32 * 7] as usize, a);
        assert_eq!(w.chase(8), w.first);
    }

    #[test]
    fn random_walks_are_one_loop() {
        for bytes in [128, 256, 1024, 64 << 10] {
            let w = Walk::lines(bytes, Order::Random, "fennick");
            assert_eq!(loop_len(&w), bytes / 128);
        }
        let w = Walk::pages(64, 16384, true, "fennick");
        assert_eq!(loop_len(&w), 64);
        let w = Walk::pages(64, 16384, false, "fennick");
        assert_eq!(loop_len(&w), 64);
    }

    #[test]
    fn nodes_sit_on_line_and_page_boundaries() {
        let w = Walk::lines(4096, Order::Random, "fennick");
        let addr = |i: u32| w.words.as_ptr() as usize + 4 * i as usize;
        assert_eq!(addr(w.first) % 128, 0);
        let p = Walk::pages(8, 16384, true, "fennick");
        let start =
            p.words.as_ptr() as usize + 4 * first_on_boundary(&p.words, 16384);
        let mut i = p.first;
        for _ in 0..8 {
            let off = p.words.as_ptr() as usize + 4 * i as usize - start;
            // page k holds its node at line k (mod 128) of the page
            assert_eq!(off % 16384, (off / 16384 % 128) * 128);
            i = p.words[i as usize];
        }
    }

    #[test]
    fn strided_sum_counts_every_stride() {
        let v: Vec<u64> = (0..16).collect();
        assert_eq!(strided_sum(&v, 8), 120);
        assert_eq!(strided_sum(&v, 64), 8);
        assert_eq!(strided_sum(&v, 128), 0);
        assert_eq!(strided_sum(&v, 32), 24);
    }
}
