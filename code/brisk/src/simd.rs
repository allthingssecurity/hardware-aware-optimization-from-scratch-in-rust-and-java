//! Many numbers at once (chapter 5): sums that wait for themselves, sums
//! that do not, NEON's four-lane adds, and a scan of the day that finds
//! its commas sixteen bytes at a time.
//!
//! - `sum_chain`, `sum_accs`: one running total, then several, kept one
//!   number to a register (`keep`) so the compiler measures what we wrote;
//! - `sum_in_order`, `sum_16`, `sum_neon1`, `sum_neon4`: an `f32` sum in
//!   the order written, with sixteen running totals (the compiler packs
//!   them four to a register), and with NEON's intrinsics;
//! - `seps_bytes`, `seps_words`, `seps_neon`, `separators`: where every
//!   comma and line end of the day is: one byte at a time, eight in a
//!   `u64`, sixteen in a NEON register; `seps_avx2` (chapter 10):
//!   thirty-two in an AVX2 register on x86-64;
//! - `load`: the struct of arrays, from those positions and chapter 4's
//!   field parser (`brisk replay --scan`).
//!
//! The NEON code is built only on 64-bit Arm (`target_arch = "aarch64"`),
//! the AVX2 code only on x86-64, and used only when the core has AVX2;
//! everywhere else `separators` uses `seps_words` and the sums the plain
//! loops, so every function here has an answer on every machine.

use crate::branch::{parse_fields, parse_tick};
use crate::store::Store;
use crate::ticks::Tick;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;

/// Hand `x` to an empty piece of inline assembly that says it may have
/// changed it, and take it back. No instruction runs, but the compiler can
/// no longer see what the value is, so it keeps it alone in a register of
/// its own: it cannot pack two running totals into one wide register
/// (section 5.4), nor reorder the adds around it.
#[inline(always)]
pub fn keep(mut x: f64) -> f64 {
    #[cfg(target_arch = "aarch64")]
    // SAFETY: the template is a comment: no instruction runs, no memory
    // is touched, and the register holds the same value afterwards.
    unsafe {
        std::arch::asm!("/* {0:d} */", inout(vreg) x,
            options(pure, nomem, nostack, preserves_flags));
    }
    #[cfg(target_arch = "x86_64")]
    // SAFETY: as above, on an x86-64 register.
    unsafe {
        std::arch::asm!("/* {0} */", inout(xmm_reg) x,
            options(pure, nomem, nostack, preserves_flags));
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        x = std::hint::black_box(x);
    }
    x
}

/// One running total: every add waits for the one before.
#[inline(never)]
pub fn sum_chain(xs: &[f64]) -> f64 {
    let mut total = 0.0;
    for &x in xs {
        total = keep(total + x);
    }
    total
}

/// K running totals, one for each of K neighbouring numbers, added
/// together at the end. The K chains do not wait for each other.
#[inline(never)]
pub fn sum_accs<const K: usize>(xs: &[f64]) -> f64 {
    let mut acc = [0.0; K];
    let (chunks, rest) = xs.as_chunks::<K>();
    for c in chunks {
        for j in 0..K {
            acc[j] = keep(acc[j] + c[j]);
        }
    }
    acc.iter().sum::<f64>() + rest.iter().sum::<f64>()
}

/// An f32 sum in the order written: the compiler keeps that order.
#[inline(never)]
pub fn sum_in_order(xs: &[f32]) -> f32 {
    xs.iter().sum()
}

/// Sixteen running totals, with no `keep`: the source now says in which
/// order to add, and the compiler packs the totals four to a register.
#[inline(never)]
pub fn sum_16(xs: &[f32]) -> f32 {
    let mut acc = [0.0f32; 16];
    let (chunks, rest) = xs.as_chunks::<16>();
    for c in chunks {
        for j in 0..16 {
            acc[j] += c[j];
        }
    }
    acc.iter().sum::<f32>() + rest.iter().sum::<f32>()
}

/// A u32 sum, wrapping: whole numbers, which the compiler may reorder.
#[inline(never)]
pub fn sum_u32(xs: &[u32]) -> u32 {
    xs.iter().fold(0, |a, &x| a.wrapping_add(x))
}

#[cfg(target_arch = "aarch64")]
mod neon {
    use std::arch::aarch64::*;

    /// One vector running total: four lanes, one add of four a time.
    #[target_feature(enable = "neon")]
    pub fn sum1(xs: &[f32]) -> f32 {
        let mut acc = vdupq_n_f32(0.0);
        let (chunks, rest) = xs.as_chunks::<4>();
        for c in chunks {
            // SAFETY: c is an array of 4 f32s: the 16 bytes vld1q_f32
            // reads are all inside it.
            let v = unsafe { vld1q_f32(c.as_ptr()) };
            acc = vaddq_f32(acc, v);
        }
        vaddvq_f32(acc) + rest.iter().sum::<f32>()
    }

    /// Four vector running totals: sixteen numbers a time round.
    #[target_feature(enable = "neon")]
    pub fn sum4(xs: &[f32]) -> f32 {
        let mut acc = [vdupq_n_f32(0.0); 4];
        let (chunks, rest) = xs.as_chunks::<16>();
        for c in chunks {
            for (j, a) in acc.iter_mut().enumerate() {
                // SAFETY: c is an array of 16 f32s and j is 0 to 3, so the
                // 4 f32s from c[4 * j] on are all inside it.
                let v = unsafe { vld1q_f32(c.as_ptr().add(4 * j)) };
                *a = vaddq_f32(*a, v);
            }
        }
        let a = vaddq_f32(vaddq_f32(acc[0], acc[1]), vaddq_f32(acc[2], acc[3]));
        vaddvq_f32(a) + rest.iter().sum::<f32>()
    }

    /// Every comma and line end, sixteen bytes at a time.
    #[target_feature(enable = "neon")]
    pub fn seps(text: &[u8], out: &mut Vec<u32>) {
        let (comma, nl) = (vdupq_n_u8(b','), vdupq_n_u8(b'\n'));
        let (chunks, rest) = text.as_chunks::<16>();
        let mut base = 0u32;
        for c in chunks {
            // SAFETY: c is an array of 16 bytes: all that vld1q_u8 reads.
            let v = unsafe { vld1q_u8(c.as_ptr()) };
            // 16 lanes: 0xff where the byte is ',' or '\n', else 0
            let hit = vorrq_u8(vceqq_u8(v, comma), vceqq_u8(v, nl));
            // shift each pair of lanes right by 4 and keep the low byte:
            // 4 bits a lane, the 16 lanes in one 64-bit number
            let nib = vshrn_n_u16(vreinterpretq_u16_u8(hit), 4);
            let mut m = vget_lane_u64(vreinterpret_u64_u8(nib), 0);
            m &= 0x8888_8888_8888_8888; // one bit a lane
            while m != 0 {
                out.push(base + m.trailing_zeros() / 4);
                m &= m - 1;
            }
            base += 16;
        }
        super::seps_tail(rest, base, out);
    }
}

/// The f32 sum with one NEON running total of four lanes. On a machine
/// without NEON, the plain sum.
pub fn sum_neon1(xs: &[f32]) -> f32 {
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("neon") {
        // SAFETY: the check above found NEON on this core, which is all
        // the #[target_feature] function asks of its caller.
        return unsafe { neon::sum1(xs) };
    }
    sum_in_order(xs)
}

/// The f32 sum with four NEON running totals. On a machine without NEON,
/// sixteen plain running totals.
pub fn sum_neon4(xs: &[f32]) -> f32 {
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("neon") {
        // SAFETY: as in sum_neon1.
        return unsafe { neon::sum4(xs) };
    }
    sum_16(xs)
}

/// The commas and line ends of the last few bytes, one at a time.
fn seps_tail(rest: &[u8], base: u32, out: &mut Vec<u32>) {
    for (i, &b) in rest.iter().enumerate() {
        if b == b',' || b == b'\n' {
            out.push(base + i as u32);
        }
    }
}

/// Where every comma and line end is, one byte at a time.
#[inline(never)]
pub fn seps_bytes(text: &[u8], out: &mut Vec<u32>) {
    out.clear();
    seps_tail(text, 0, out);
}

/// The high bit of each byte of `x` that is zero, and no other bit.
#[inline(always)]
fn zero_bytes(x: u64) -> u64 {
    const LOW7: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    !(((x & LOW7) + LOW7) | x | LOW7)
}

/// The same, eight bytes at a time in one u64: any machine.
#[inline(never)]
pub fn seps_words(text: &[u8], out: &mut Vec<u32>) {
    const ONES: u64 = 0x0101_0101_0101_0101;
    out.clear();
    let (chunks, rest) = text.as_chunks::<8>();
    let mut base = 0u32;
    for c in chunks {
        let x = u64::from_le_bytes(*c);
        let mut m = zero_bytes(x ^ (ONES * b',' as u64))
            | zero_bytes(x ^ (ONES * b'\n' as u64));
        while m != 0 {
            out.push(base + m.trailing_zeros() / 8);
            m &= m - 1;
        }
        base += 8;
    }
    seps_tail(rest, base, out);
}

/// The same, sixteen bytes at a time in a NEON register (64-bit Arm), or
/// `seps_words` on a machine without NEON.
#[inline(never)]
pub fn seps_neon(text: &[u8], out: &mut Vec<u32>) {
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("neon") {
        out.clear();
        // SAFETY: the check above found NEON on this core.
        unsafe { neon::seps(text, out) };
        return;
    }
    seps_words(text, out)
}

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use std::arch::x86_64::*;

    /// Every comma and line end, thirty-two bytes at a time.
    #[target_feature(enable = "avx2")]
    pub fn seps(text: &[u8], out: &mut Vec<u32>) {
        let comma = _mm256_set1_epi8(b',' as i8);
        let nl = _mm256_set1_epi8(b'\n' as i8);
        let (chunks, rest) = text.as_chunks::<32>();
        let mut base = 0u32;
        for c in chunks {
            // SAFETY: c is an array of 32 bytes: all that the load reads
            // (loadu: the address need not be a multiple of 32).
            let v = unsafe { _mm256_loadu_si256(c.as_ptr().cast()) };
            // 32 lanes: 0xff where the byte is ',' or '\n', else 0
            let hit = _mm256_or_si256(
                _mm256_cmpeq_epi8(v, comma),
                _mm256_cmpeq_epi8(v, nl),
            );
            // the top bit of each lane: one bit a lane, in a 32-bit number
            let mut m = _mm256_movemask_epi8(hit) as u32;
            while m != 0 {
                out.push(base + m.trailing_zeros());
                m &= m - 1;
            }
            base += 32;
        }
        super::seps_tail(rest, base, out);
    }
}

/// The same, thirty-two bytes at a time in an AVX2 register (x86-64, when
/// the core has AVX2), or `seps_words` on a machine without it.
#[inline(never)]
pub fn seps_avx2(text: &[u8], out: &mut Vec<u32>) {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        out.clear();
        // SAFETY: the check above found AVX2 on this core, which is all
        // the #[target_feature] function asks of its caller.
        unsafe { avx2::seps(text, out) };
        return;
    }
    seps_words(text, out)
}

/// Whether `separators` may use AVX2 on x86-64 (chapter 10). `brisk replay
/// --bench --all` turns it off to time rows 5 to 8 as those chapters ran
/// on x86-64, eight bytes at a time; it has no effect on 64-bit Arm.
pub static X86_WIDE: AtomicBool = AtomicBool::new(true);

/// The scan `separators` runs on this machine, by its width: what this
/// build and this core offer.
pub fn widest() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        return "32 bytes, AVX2";
    }
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("neon") {
        return "16 bytes, NEON";
    }
    "8 bytes in a u64"
}

/// The commas and line ends of the day, the widest way this machine has:
/// NEON's sixteen bytes on 64-bit Arm, AVX2's thirty-two on x86-64 with
/// AVX2, otherwise eight in a u64.
pub fn separators(text: &[u8], out: &mut Vec<u32>) {
    if cfg!(target_arch = "x86_64") && X86_WIDE.load(Relaxed) {
        seps_avx2(text, out)
    } else {
        seps_neon(text, out)
    }
}

/// Read a text tick file into the struct of arrays: first every comma and
/// line end of the day (`separators`), then each line's six fields cut at
/// its five commas and parsed by chapter 4's `parse_fields`. A line that
/// is not five commas and an end goes to chapter 4's `parse_tick`, so a
/// bad line gives the same error, with the same line number.
pub fn load(day: &[u8]) -> Result<Store, String> {
    load_each(day, |_| ())
}

/// `load`, calling `each` with every tick it stores (chapter 6: the
/// workers of `share.rs` count their ticks as they go).
pub fn load_each(
    day: &[u8],
    mut each: impl FnMut(&Tick),
) -> Result<Store, String> {
    let mut store = Store::default();
    let mut seps = Vec::with_capacity(day.len() / 6);
    each_tick(day, &mut seps, |tick| {
        store.push(tick);
        each(tick);
        true
    })?;
    Ok(store)
}

/// The loop of `load`, with no store: every comma and line end of `day`
/// found first (into `seps`, which the caller may reuse), then each line
/// parsed and handed to `each`, which returns false to stop early
/// (chapter 7: the ring's producers hand each tick on as they parse it).
pub fn each_tick(
    day: &[u8],
    seps: &mut Vec<u32>,
    mut each: impl FnMut(&Tick) -> bool,
) -> Result<(), String> {
    let text =
        std::str::from_utf8(day).map_err(|e| format!("not text: {e}"))?;
    separators(day, seps);
    if !day.ends_with(b"\n") {
        seps.push(day.len() as u32); // the last line, with no line end
    }
    let (mut start, mut line_no) = (0, 0);
    let (mut commas, mut n) = ([0usize; 5], 0);
    for &p in seps.iter() {
        let p = p as usize;
        if p < day.len() && day[p] == b',' {
            if n < 5 {
                commas[n] = p;
            }
            n += 1;
            continue;
        }
        // the line [start, p): drop a '\r' before its '\n', as lines() does
        line_no += 1;
        let end = if p < day.len() && p > start && day[p - 1] == b'\r' {
            p - 1
        } else {
            p
        };
        let line = &text[start..end];
        if !line.is_empty() && !line.starts_with('#') {
            let tick = if n == 5 && commas[4] < end {
                let c = commas;
                parse_fields(&[
                    &text[start..c[0]],
                    &text[c[0] + 1..c[1]],
                    &text[c[1] + 1..c[2]],
                    &text[c[2] + 1..c[3]],
                    &text[c[3] + 1..c[4]],
                    &text[c[4] + 1..end],
                ])
            } else {
                parse_tick(line)
            };
            let tick = tick.map_err(|e| format!("line {line_no}: {e}"))?;
            if !each(&tick) {
                return Ok(());
            }
        }
        (start, n) = (p + 1, 0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branch;
    use crate::replay::replay_text;
    use crate::ticks::{Format, SEED, write_day};

    #[test]
    fn every_sum_by_hand() {
        // 0.5 + 1.0 + ... + 4.5 = 22.5: halves, so every order is exact
        let xs: Vec<f64> = (1..=9).map(|i| i as f64 * 0.5).collect();
        assert_eq!(sum_chain(&xs), 22.5);
        assert_eq!(sum_accs::<2>(&xs), 22.5);
        assert_eq!(sum_accs::<4>(&xs), 22.5);
        assert_eq!(sum_accs::<16>(&xs), 22.5);
        assert_eq!(sum_chain(&[]), 0.0);
        let fs: Vec<f32> = (0..37).map(|i| (i % 7) as f32 * 0.5).collect();
        // 5 rounds of 0 + 0.5 + ... + 3.0 = 10.5, then 0 + 0.5
        for f in [sum_in_order, sum_16, sum_neon1, sum_neon4] {
            assert_eq!(f(&fs), 53.0);
            assert_eq!(f(&fs[..3]), 1.5);
        }
        assert_eq!(sum_u32(&[1, 2, 3, u32::MAX]), 5);
    }

    #[test]
    fn a_float_stops_counting_at_2_to_the_24() {
        let top = 16_777_216.0f32; // 2^24
        assert_eq!(top + 1.0, top);
        assert_eq!(top - 1.0 + 1.0, top);
        assert_eq!((1u32 << 26) as f32 + 3.0, (1u32 << 26) as f32);
    }

    #[test]
    fn three_scans_one_answer() {
        let line = b"17,08:00:01.234567890,ALDR,T,1234.5,300\n";
        let mut want = Vec::new();
        seps_bytes(line, &mut want);
        assert_eq!(want, [2, 21, 26, 28, 35, 39]);
        let mut day = Vec::new();
        write_day(&mut day, SEED, 5000, Format::Text).unwrap();
        seps_bytes(&day, &mut want);
        for n in [0, 1, 7, 8, 15, 16, 17, 31, 32, 33, 100, day.len()] {
            let (mut a, mut b, mut c) = (Vec::new(), Vec::new(), Vec::new());
            seps_bytes(&day[..n], &mut a);
            seps_words(&day[..n], &mut b);
            seps_neon(&day[..n], &mut c);
            assert_eq!((&a, &a), (&b, &c), "{n} bytes");
            seps_avx2(&day[..n], &mut c);
            assert_eq!(a, c, "{n} bytes, AVX2");
        }
    }

    #[test]
    fn the_fennick_digest_from_the_scan_replay() {
        let mut text = Vec::new();
        write_day(&mut text, SEED, 100_000, Format::Text).unwrap();
        let store = load(&text).unwrap();
        assert_eq!(store, branch::load(&text).unwrap());
        let s = branch::replay(&store).summary();
        assert_eq!(s, replay_text(&text[..]).unwrap());
        assert_eq!(s.digest(), 0xa66b_c139_e992_3bdb);
    }

    #[test]
    fn the_same_errors_and_lines_as_chapter_4() {
        for text in [
            &b"# day\n0,08:00:00.000000001,ALDR,B,100.0,100\nx,y\n"[..],
            b"0,08:00:00.000000001,ALDR,B,100.0,100\r\n1,08:00:00.0,A,1\n",
            b"\n\n0,08:00:00.000000001,ALDR,X,100.0,100",
            b"0,08:00:00.000000001,ALDR,B,100.0,100,7\n",
            b"0,08:00:00.000000001,ALDR,B,100.0,10x\n",
            &[0xff, 0xfe],
        ] {
            assert_eq!(load(text), branch::load(text));
        }
        // the last line may end without a line end, or with \r\n
        let ok = b"0,08:00:00.000000001,ALDR,B,100.0,100\r\n\
                   1,08:00:00.000000002,BRKH,T,99.5,200";
        assert_eq!(load(ok), branch::load(ok));
        assert_eq!(load(ok).unwrap().len(), 2);
    }
}
