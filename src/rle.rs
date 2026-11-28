//! Phase 5's RLE1 undone: 4 equal bytes, then a byte counting 0-255 more of them. Scalar,
//! or (AVX2) the test for 4 equal bytes made at 32 positions at once, the stretches
//! between runs copied whole.

use super::{ErrorKind, Kernels};

/// `rle` with its runs undone, appended to `out`. Err if it ends with a run's 4 bytes and
/// no count: libbzip2 then reads a count past the block's end and refuses the block
pub fn unrle(rle: &[u8], out: &mut Vec<u8>, k: Kernels) -> Result<(), ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    {
        if k.avx2 {
            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant)
            return unsafe { unrle_avx2(rle, out) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        if k.neon {
            // SAFETY: `k.neon` is set only when ARMv8 NEON was detected (a `Kernels` invariant)
            return unsafe { unrle_neon(rle, out) };
        }
    }
    let _ = k;
    unrle_scalar(rle, out, 0)
}

/// From `rle[i..]` (i at a run's start or a literal, never inside a run)
pub fn unrle_scalar(rle: &[u8], out: &mut Vec<u8>, mut i: usize) -> Result<(), ErrorKind> {
    let n = rle.len();
    out.reserve(n - i.min(n));
    while i < n {
        let c = rle[i];
        if i + 3 < n && rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c {
            let Some(&extra) = rle.get(i + 4) else {
                return Err(ErrorKind::RunUnfinished);
            };
            out.extend_from_slice(&[c, c, c, c]);
            out.resize(out.len() + extra as usize, c);
            i += 5;
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(())
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn unrle_avx2(rle: &[u8], out: &mut Vec<u8>) -> Result<(), ErrorKind> {
    use std::arch::x86_64::*;
    let n = rle.len();
    out.reserve(n + 64);
    let p = rle.as_ptr();
    let mut i = 0;
    // whole 32-position windows while 35 bytes remain (SAFETY: every load is below i + 35)
    while i + 35 <= n {
        let v0 = _mm256_loadu_si256(p.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(p.add(i + 1) as *const __m256i);
        let v2 = _mm256_loadu_si256(p.add(i + 2) as *const __m256i);
        let v3 = _mm256_loadu_si256(p.add(i + 3) as *const __m256i);
        let eq = _mm256_and_si256(
            _mm256_cmpeq_epi8(v0, v1),
            _mm256_and_si256(_mm256_cmpeq_epi8(v0, v2), _mm256_cmpeq_epi8(v0, v3)),
        );
        let m = _mm256_movemask_epi8(eq) as u32;
        if m == 0 {
            out.extend_from_slice(&rle[i..i + 32]);
            i += 32;
            continue;
        }
        let j = i + m.trailing_zeros() as usize; // the first run's start
        out.extend_from_slice(&rle[i..j]);
        let c = rle[j];
        let Some(&extra) = rle.get(j + 4) else {
            return Err(ErrorKind::RunUnfinished);
        };
        out.extend_from_slice(&[c, c, c, c]);
        out.resize(out.len() + extra as usize, c);
        i = j + 5;
    }
    unrle_scalar(rle, out, i)
}

/// ARMv8 NEON twin of `unrle_avx2`: tests 64 positions at once via 5 contiguous 16-byte loads,
/// `vextq_u8` shifts, `vceqq_u8` compares, and a single `vmaxvq_u32` fast-skip, followed by
/// 16-position windows and the scalar tail.
///
/// # Safety
///
/// ARMv8 NEON must be available.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn unrle_neon(rle: &[u8], out: &mut Vec<u8>) -> Result<(), ErrorKind> {
    use std::arch::aarch64::*;
    let n = rle.len();
    out.reserve(n + 64);
    let p = rle.as_ptr();
    let mut i = 0;
    const BIT_W: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    let wbits = vld1q_u8(BIT_W.as_ptr());

    let eq16 = |a: uint8x16_t, b: uint8x16_t| -> uint8x16_t {
        let v1 = vextq_u8::<1>(a, b);
        let v2 = vextq_u8::<2>(a, b);
        let v3 = vextq_u8::<3>(a, b);
        vandq_u8(vceqq_u8(a, v1), vandq_u8(vceqq_u8(a, v2), vceqq_u8(a, v3)))
    };

    // 64-position stride: needs `i + 64 + 16 <= n` (80 bytes) so the 5th 16-byte load is in bounds.
    while i + 80 <= n {
        // SAFETY: `i + 80 <= n`, so loads at `i + 0..64` (each 16 bytes) are all within `rle`.
        let q = p.add(i);
        let w0 = vld1q_u8(q);
        let w1 = vld1q_u8(q.add(16));
        let w2 = vld1q_u8(q.add(32));
        let w3 = vld1q_u8(q.add(48));
        let w4 = vld1q_u8(q.add(64));
        let e0 = eq16(w0, w1);
        let e1 = eq16(w1, w2);
        let e2 = eq16(w2, w3);
        let e3 = eq16(w3, w4);
        let any = vorrq_u8(vorrq_u8(e0, e1), vorrq_u8(e2, e3));
        if vmaxvq_u32(vreinterpretq_u32_u8(any)) == 0 {
            out.extend_from_slice(&rle[i..i + 64]);
            i += 64;
            continue;
        }
        let p01 = vpaddq_u8(vandq_u8(e0, wbits), vandq_u8(e1, wbits));
        let p23 = vpaddq_u8(vandq_u8(e2, wbits), vandq_u8(e3, wbits));
        let p0123 = vpaddq_u8(p01, p23);
        let m = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(p0123, p0123)));
        let j = i + m.trailing_zeros() as usize;
        out.extend_from_slice(&rle[i..j]);
        let c = rle[j];
        let Some(&extra) = rle.get(j + 4) else {
            return Err(ErrorKind::RunUnfinished);
        };
        out.extend_from_slice(&[c, c, c, c]);
        out.resize(out.len() + extra as usize, c);
        i = j + 5;
    }

    // 16-position windows while 19 bytes remain (`i + 19 <= n`).
    while i + 19 <= n {
        // SAFETY: `i + 19 <= n`, so unaligned 16-byte loads at `i..i+3` stay within `rle`.
        let q = p.add(i);
        let v0 = vld1q_u8(q);
        let v1 = vld1q_u8(q.add(1));
        let v2 = vld1q_u8(q.add(2));
        let v3 = vld1q_u8(q.add(3));
        let eq = vandq_u8(
            vceqq_u8(v0, v1),
            vandq_u8(vceqq_u8(v0, v2), vceqq_u8(v0, v3)),
        );
        if vmaxvq_u32(vreinterpretq_u32_u8(eq)) == 0 {
            out.extend_from_slice(&rle[i..i + 16]);
            i += 16;
            continue;
        }
        let b = vandq_u8(eq, wbits);
        let p1 = vpaddq_u8(b, b);
        let p2 = vpaddq_u8(p1, p1);
        let m = vgetq_lane_u16::<0>(vreinterpretq_u16_u8(vpaddq_u8(p2, p2)));
        let j = i + m.trailing_zeros() as usize;
        out.extend_from_slice(&rle[i..j]);
        let c = rle[j];
        let Some(&extra) = rle.get(j + 4) else {
            return Err(ErrorKind::RunUnfinished);
        };
        out.extend_from_slice(&[c, c, c, c]);
        out.resize(out.len() + extra as usize, c);
        i = j + 5;
    }
    unrle_scalar(rle, out, i)
}

/// A run in a block's inverted bytes, as `unrle` reads them: its first byte's offset, the
/// byte, and its count (0-255 more of it)
pub(crate) type Run = (u32, u8, u8);

/// The bytes the in-place RLE1 takes its CRC in as it writes them (`unrle_in_place`): a
/// tile written is read again while it is still in the core's L2
const TILE: usize = 64 << 10;

/// RLE1 undone in place: `buf` holds a block's inverted bytes (`unrle`'s `rle`) and is left
/// holding exactly `unrle`'s output for them. Returns that output's CRC (`crc::crc32`'s),
/// taken a 64 KiB tile at a time as the tiles are written. Err as `unrle` errs (then `buf`'s
/// contents are unspecified).
///
/// `runs` is scratch (the runs found, `Run`); `stage` takes the inverted bytes where the runs
/// grow the block past twice its length (a block of runs only, such as one of a single
/// byte), which `unrle` then reads into `buf` from there: shifting them in place would write
/// the growth twice. The two buffers are swapped for it, so nothing is copied, and `buf`
/// ends with `stage`'s old allocation.
///
/// In place: the bytes from the first run on are moved up by the most the output gets ahead
/// of the input at any run (`shift`), then the runs are undone forward from there. After each
/// run the output's end is at most the input's next byte (the prefix's growth is at most
/// `shift`), so no byte is written before it is read, and the bytes below the output's end
/// are final.
pub(crate) fn unrle_in_place(
    buf: &mut Vec<u8>,
    runs: &mut Vec<Run>,
    stage: &mut Vec<u8>,
    k: Kernels,
) -> Result<u32, ErrorKind> {
    let n = buf.len();
    if n > u32::MAX as usize {
        // (no block is this long: `Run`'s offsets are 32 bits)
        std::mem::swap(buf, stage);
        buf.clear();
        unrle(stage, buf, k)?;
        return Ok(super::crc::crc32(buf, k));
    }
    find_runs(buf, runs, k)?;
    let Some(&(first, _, _)) = runs.first() else {
        return Ok(super::crc::crc32(buf, k));
    };
    // the output's growth over the input after each run, its most, and in all
    let (mut grown, mut shift) = (0isize, 0isize);
    for &(_, _, extra) in runs.iter() {
        grown += extra as isize - 1;
        shift = shift.max(grown);
    }
    let (shift, len) = (shift as usize, (n as isize + grown) as usize);
    if shift > n {
        std::mem::swap(buf, stage);
        buf.clear();
        unrle(stage, buf, k)?;
        return Ok(super::crc::crc32(buf, k));
    }
    let first = first as usize;
    if shift > 0 {
        buf.reserve_exact(shift);
        buf.resize(n + shift, 0);
        buf.copy_within(first..n, first + shift);
    }
    // the CRC register over buf[..at], whole tiles of the final bytes
    let (mut s, mut at) = (!0u32, 0usize);
    let tiles = |s: &mut u32, at: &mut usize, buf: &[u8], end: usize| {
        while end - *at >= TILE {
            *s = super::crc::update_with(*s, &buf[*at..*at + TILE], k);
            *at += TILE;
        }
    };
    tiles(&mut s, &mut at, buf, first);
    let (mut src, mut dst) = (first + shift, first);
    for &(j, c, extra) in runs.iter() {
        let from = j as usize + shift;
        if from > src {
            if dst != src {
                buf.copy_within(src..from, dst);
            }
            dst += from - src;
        }
        let run = 4 + extra as usize;
        buf[dst..dst + run].fill(c);
        dst += run;
        src = from + 5;
        tiles(&mut s, &mut at, buf, dst);
    }
    if n + shift > src && dst != src {
        buf.copy_within(src..n + shift, dst);
    }
    buf.truncate(len);
    s = super::crc::update_with(s, &buf[at..], k);
    Ok(!s)
}

/// The runs of `rle`, in order, as `unrle` reads them (from the start, a run's 5 bytes taken
/// whole), into `runs`; Err where `unrle` errs (a run's 4 bytes at the end, with no count)
fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {
    runs.clear();
    #[cfg(target_arch = "x86_64")]
    {
        if k.avx2 {
            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant)
            return unsafe { find_runs_avx2(rle, runs) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        if k.neon {
            // SAFETY: `k.neon` is set only when ARMv8 NEON was detected (a `Kernels` invariant)
            return unsafe { find_runs_neon(rle, runs) };
        }
    }
    let _ = k;
    find_runs_scalar(rle, runs, 0)
}

/// `find_runs` from `rle[i..]` (i at a run's start or a literal, never inside a run)
fn find_runs_scalar(rle: &[u8], runs: &mut Vec<Run>, mut i: usize) -> Result<(), ErrorKind> {
    let n = rle.len();
    while i + 3 < n {
        let c = rle[i];
        if rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c {
            let Some(&extra) = rle.get(i + 4) else {
                return Err(ErrorKind::RunUnfinished);
            };
            runs.push((i as u32, c, extra));
            i += 5;
        } else {
            i += 1;
        }
    }
    Ok(())
}

/// `find_runs` with `unrle_avx2`'s test for 4 equal bytes at 32 positions at once
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn find_runs_avx2(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), ErrorKind> {
    use std::arch::x86_64::*;
    let n = rle.len();
    let p = rle.as_ptr();
    let mut i = 0;
    // whole 32-position windows while 35 bytes remain (SAFETY: every load is below i + 35)
    while i + 35 <= n {
        let v0 = _mm256_loadu_si256(p.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(p.add(i + 1) as *const __m256i);
        let v2 = _mm256_loadu_si256(p.add(i + 2) as *const __m256i);
        let v3 = _mm256_loadu_si256(p.add(i + 3) as *const __m256i);
        let eq = _mm256_and_si256(
            _mm256_cmpeq_epi8(v0, v1),
            _mm256_and_si256(_mm256_cmpeq_epi8(v0, v2), _mm256_cmpeq_epi8(v0, v3)),
        );
        let m = _mm256_movemask_epi8(eq) as u32;
        if m == 0 {
            i += 32;
            continue;
        }
        let j = i + m.trailing_zeros() as usize; // the first run's start
        let Some(&extra) = rle.get(j + 4) else {
            return Err(ErrorKind::RunUnfinished);
        };
        runs.push((j as u32, rle[j], extra));
        i = j + 5;
    }
    find_runs_scalar(rle, runs, i)
}

/// ARMv8 NEON twin of `find_runs_avx2`: tests 64 positions at once via 5 contiguous 16-byte
/// loads, `vextq_u8` shifts, `vceqq_u8` compares, and a single `vmaxvq_u32` fast-skip, then
/// 16-position windows and the scalar tail.
///
/// # Safety
///
/// ARMv8 NEON must be available.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn find_runs_neon(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), ErrorKind> {
    use std::arch::aarch64::*;
    let n = rle.len();
    let p = rle.as_ptr();
    let mut i = 0;
    const BIT_W: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    let wbits = vld1q_u8(BIT_W.as_ptr());

    let eq16 = |a: uint8x16_t, b: uint8x16_t| -> uint8x16_t {
        let v1 = vextq_u8::<1>(a, b);
        let v2 = vextq_u8::<2>(a, b);
        let v3 = vextq_u8::<3>(a, b);
        vandq_u8(vceqq_u8(a, v1), vandq_u8(vceqq_u8(a, v2), vceqq_u8(a, v3)))
    };

    // 64-position stride while 80 bytes remain (`i + 80 <= n`).
    while i + 80 <= n {
        // SAFETY: `i + 80 <= n`, so loads at `i + 0, 16, 32, 48, 64` (16B each) stay in `rle`.
        let q = p.add(i);
        let w0 = vld1q_u8(q);
        let w1 = vld1q_u8(q.add(16));
        let w2 = vld1q_u8(q.add(32));
        let w3 = vld1q_u8(q.add(48));
        let w4 = vld1q_u8(q.add(64));
        let e0 = eq16(w0, w1);
        let e1 = eq16(w1, w2);
        let e2 = eq16(w2, w3);
        let e3 = eq16(w3, w4);
        let any = vorrq_u8(vorrq_u8(e0, e1), vorrq_u8(e2, e3));
        if vmaxvq_u32(vreinterpretq_u32_u8(any)) == 0 {
            i += 64;
            continue;
        }
        let p01 = vpaddq_u8(vandq_u8(e0, wbits), vandq_u8(e1, wbits));
        let p23 = vpaddq_u8(vandq_u8(e2, wbits), vandq_u8(e3, wbits));
        let p0123 = vpaddq_u8(p01, p23);
        let m = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(p0123, p0123)));
        let j = i + m.trailing_zeros() as usize;
        let Some(&extra) = rle.get(j + 4) else {
            return Err(ErrorKind::RunUnfinished);
        };
        runs.push((j as u32, rle[j], extra));
        i = j + 5;
    }

    // 16-position windows while 19 bytes remain (`i + 19 <= n`).
    while i + 19 <= n {
        // SAFETY: `i + 19 <= n`, so unaligned 16-byte loads at `i..i+3` stay within `rle`.
        let q = p.add(i);
        let v0 = vld1q_u8(q);
        let v1 = vld1q_u8(q.add(1));
        let v2 = vld1q_u8(q.add(2));
        let v3 = vld1q_u8(q.add(3));
        let eq = vandq_u8(
            vceqq_u8(v0, v1),
            vandq_u8(vceqq_u8(v0, v2), vceqq_u8(v0, v3)),
        );
        if vmaxvq_u32(vreinterpretq_u32_u8(eq)) == 0 {
            i += 16;
            continue;
        }
        let b = vandq_u8(eq, wbits);
        let p1 = vpaddq_u8(b, b);
        let p2 = vpaddq_u8(p1, p1);
        let m = vgetq_lane_u16::<0>(vreinterpretq_u16_u8(vpaddq_u8(p2, p2)));
        let j = i + m.trailing_zeros() as usize;
        let Some(&extra) = rle.get(j + 4) else {
            return Err(ErrorKind::RunUnfinished);
        };
        runs.push((j as u32, rle[j], extra));
        i = j + 5;
    }
    find_runs_scalar(rle, runs, i)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn kernels() -> Vec<Kernels> {
        let mut v = vec![Kernels::scalar()];
        if Kernels::detect() != Kernels::scalar() {
            v.push(Kernels::detect());
        }
        v
    }

    /// `unrle_in_place` against `unrle` and `crc32` on `rle`, by every kernel: the same bytes
    /// and CRC, or the same error
    fn same(rle: &[u8]) {
        for k in kernels() {
            let mut want = Vec::new();
            let w = unrle(rle, &mut want, k);
            let (mut buf, mut runs, mut stage) = (rle.to_vec(), Vec::new(), Vec::new());
            let got = unrle_in_place(&mut buf, &mut runs, &mut stage, k);
            match w {
                Ok(()) => {
                    assert_eq!(
                        got,
                        Ok(crate::crc::crc32(&want, k)),
                        "len {} {k:?}",
                        rle.len()
                    );
                    assert!(buf == want, "len {} {k:?}", rle.len());
                }
                Err(e) => assert_eq!(got, Err(e), "len {} {k:?}", rle.len()),
            }
        }
    }

    /// Runs at the start, at the end, back to back, of counts 0 (the block shrinks), 1 (the
    /// same length) and 255; 4 equal bytes at the very end with no count (the error); runs
    /// across the AVX2 scan's 32-position windows; and 5 or more equal bytes, of which the
    /// fifth is the count
    #[test]
    fn miri_edge_runs() {
        let cases: Vec<Vec<u8>> = vec![
            vec![],
            b"a".to_vec(),
            b"aaa".to_vec(),
            b"aaaa".to_vec(),
            b"aaaa\0".to_vec(),
            b"aaaa\x01".to_vec(),
            b"aaaa\xff".to_vec(),
            b"xaaaa".to_vec(),
            b"aaaa\0bbbb\0cccc\0".to_vec(),
            b"aaaa\xffbbbb\0cccc\x07z".to_vec(),
            b"aaaaa".to_vec(),
            b"aaaaaaaaa".to_vec(),
            b"aaaaaaaaaa".to_vec(),
            [b"q".repeat(31), b"aaaa\x05".to_vec(), b"q".repeat(40)].concat(),
            [b"q".repeat(30), b"rrrr\0".to_vec(), b"s".repeat(3)].concat(),
            [b"0123".repeat(100), b"zzzz".to_vec()].concat(),
            [b"0123".repeat(100), b"zzzz\0".to_vec()].concat(),
        ];
        for c in &cases {
            same(c);
        }
    }

    /// `miri_edge_runs`'s runs at every offset: every run length 4..=40 of one byte, at
    /// every offset in a 64-byte window (across the AVX2 scan's windows)
    #[test]
    fn edge_runs_at_every_offset() {
        for len in 4..=40 {
            for at in 0..64 {
                let mut v: Vec<u8> = (0..at).map(|i| (i % 7) as u8 + b'a').collect();
                v.extend(std::iter::repeat(b'#').take(len));
                v.extend((0..50).map(|i| (i % 5) as u8 + b'A'));
                same(&v);
            }
        }
    }

    /// Random blocks of literals and runs, shrinking, growing and growing past twice their
    /// length (the staged path), up to 3 tiles long and across the tiles' edges
    #[test]
    fn random_blocks() {
        let mut r = Rng(0x9e37_79b9_7f4a_7c15);
        for round in 0..400 {
            let target = match round % 4 {
                0 => r.below(300) as usize,
                1 => r.below(70_000) as usize,
                2 => (1 << 16) * (1 + r.below(3) as usize) + r.below(64) as usize - 32,
                _ => r.below(3 * TILE as u64) as usize,
            };
            let density = 1 + r.below(200);
            let max_extra = [0u64, 1, 2, 8, 255][r.below(5) as usize];
            let mut v = Vec::with_capacity(target + 8);
            while v.len() < target {
                if r.below(density) == 0 {
                    let c = r.below(4) as u8;
                    v.extend([c; 4]);
                    v.push(r.below(max_extra + 1) as u8);
                } else {
                    v.push(r.below(256) as u8);
                }
            }
            same(&v);
        }
    }

    /// The tiles' edges exactly: a final length of each 64 KiB multiple and its neighbours,
    /// reached by runs that grow and runs that shrink
    #[test]
    fn tile_boundaries() {
        for tiles in 1..=3usize {
            for d in [-2isize, -1, 0, 1, 2] {
                let want = (tiles * TILE) as isize + d;
                for extra in [0u8, 1, 3] {
                    // literals, then runs of `extra` from 10 KiB on, each 4 + extra out
                    let mut v: Vec<u8> = (0..10_240).map(|i| (i % 251) as u8).collect();
                    let mut out_len = v.len() as isize;
                    while out_len + 4 + (extra as isize) < want {
                        v.extend([b'r'; 4]);
                        v.push(extra);
                        out_len += 4 + extra as isize;
                        v.push(b'.');
                        out_len += 1;
                    }
                    while out_len < want {
                        v.push(b'.');
                        out_len += 1;
                    }
                    same(&v);
                }
            }
        }
    }
}
