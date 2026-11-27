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
#[cold]
#[inline(never)]
/// Commits `cur_len` initialized bytes to `out`, reserves at least `need` additional bytes,
/// and returns the refreshed `(as_mut_ptr, capacity)` pair.
///
/// # Safety
/// - `cur_len <= out.capacity()`, and every byte in `out.as_ptr()..out.as_ptr().add(cur_len)`
///   must already be initialized.
unsafe fn grow_out(out: &mut Vec<u8>, cur_len: usize, need: usize) -> (*mut u8, usize) {
    // SAFETY: caller guarantees `out[..cur_len]` is initialized and `cur_len <= out.capacity()`.
    out.set_len(cur_len);
    out.reserve(need);
    (out.as_mut_ptr(), out.capacity())
}

#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "avx2")]
/// Writes `run` copies of `c` starting at `dst` using unaligned AVX2 stores (no `memset` /
/// `vzeroupper` transition). For `run < 32`, writes 32 bytes (overshooting into caller's
/// spare headroom).
///
/// # Safety
/// - CPU supports AVX2 (guaranteed by `#[target_feature(enable = "avx2")]`).
/// - `4 <= run <= 259`.
/// - `dst` must be valid for writes of `run.max(32)` contiguous bytes.
unsafe fn avx2_fill_run(dst: *mut u8, c: u8, run: usize) {
    use std::arch::x86_64::*;
    let vc = _mm256_set1_epi8(c as i8);
    if run <= 32 {
        // SAFETY: caller guarantees at least `run.max(32) == 32` writable bytes at `dst`.
        _mm256_storeu_si256(dst as *mut __m256i, vc);
        return;
    }
    let mut k = 0usize;
    while k + 32 <= run {
        // SAFETY: `k + 32 <= run`, within caller's writable `run`-byte range.
        _mm256_storeu_si256(dst.add(k) as *mut __m256i, vc);
        k += 32;
    }
    if k < run {
        // SAFETY: `run > 32`, so `run - 32 >= 1` and `(run - 32) + 32 == run`, within caller's range.
        _mm256_storeu_si256(dst.add(run - 32) as *mut __m256i, vc);
    }
}

/// AVX2+BMI1 RLE1 expansion: 2-load, 1-`vpcmpeqb` `m1` filter over 62-byte strides with
/// direct unaligned AVX2 literal copies and inline AVX2 run fills (zero hot-loop `memcpy`,
/// `memset`, or `vzeroupper`).
///
/// # Safety
/// - CPU supports AVX2 and BMI1 (enforced by `Kernels::avx2`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn unrle_avx2(rle: &[u8], out: &mut Vec<u8>) -> Result<(), ErrorKind> {
    use std::arch::x86_64::*;
    let n = rle.len();
    out.reserve(n + 512);
    let p = rle.as_ptr();
    let mut out_ptr = out.as_mut_ptr();
    let mut out_cap = out.capacity();
    let mut out_len = out.len();
    let mut i = 0usize;
    // Stride 62 bytes while 96 bytes remain (`i + 96 <= n`):
    // - Filter loads reach `p[i + 64]` (`i + 65 <= n`).
    // - Literal copies inside the hit-drain loop load 32B from `cur <= i + 61` (reaching
    //   `p[i + 92]`) and, when `lit > 32`, 32B from `cur + 32` with `cur <= i + 29` (also
    //   reaching `p[i + 92]`).
    // - Every run start `j = i + tz <= i + 61` satisfies `j + 4 <= i + 65 < n`, so no run
    //   found in this loop can be unfinished (`RunUnfinished` is caught in the scalar tail).
    while i + 96 <= n {
        if out_cap - out_len < 384 {
            // SAFETY: `out_ptr[..out_len]` is initialized and `out_len <= out_cap`.
            let (np, nc) = grow_out(out, out_len, (n - i) + 512);
            out_ptr = np;
            out_cap = nc;
        }
        // SAFETY: `i + 96 <= n`, so `i + 65 <= n`; all four 32B loads are within `rle[..n]`.
        let v0 = _mm256_loadu_si256(p.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(p.add(i + 1) as *const __m256i);
        let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v0, v1)) as u32 as u64;
        let v2 = _mm256_loadu_si256(p.add(i + 32) as *const __m256i);
        let v3 = _mm256_loadu_si256(p.add(i + 33) as *const __m256i);
        let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v2, v3)) as u32 as u64;
        let m = m0 | (m1 << 32);
        // Bit `k` (`0..62`) of `tri` is 1 iff `rle[i+k] == rle[i+k+1] == rle[i+k+2] == rle[i+k+3]`.
        // Bits 62..64 are always 0 because `m >> 2` shifts in zeros.
        let tri = m & (m >> 1) & (m >> 2);
        if tri == 0 {
            // SAFETY: `out_cap - out_len >= 384 >= 64`, so 64 writable bytes exist at
            // `out_ptr.add(out_len)`. Advancing `out_len += 62` initializes all 62 bytes.
            _mm256_storeu_si256(out_ptr.add(out_len) as *mut __m256i, v0);
            _mm256_storeu_si256(out_ptr.add(out_len + 32) as *mut __m256i, v2);
            out_len += 62;
            i += 62;
            continue;
        }
        // Drain every run starting in `[i .. i + 62)`.
        let mut mask = tri;
        let mut cur = i;
        let mut next_i = i + 62;
        while mask != 0 {
            if out_cap - out_len < 384 {
                // SAFETY: `out_ptr[..out_len]` is initialized and `out_len <= out_cap`.
                let (np, nc) = grow_out(out, out_len, (n - cur) + 512);
                out_ptr = np;
                out_cap = nc;
            }
            let tz = mask.trailing_zeros() as usize;
            let j = i + tz;
            let lit = j - cur;
            if lit > 0 {
                // SAFETY: `cur <= j - 1 <= i + 60`, so `cur + 32 <= i + 92 < n`; and
                // `out_cap - out_len >= 384 >= 64`.
                let a = _mm256_loadu_si256(p.add(cur) as *const __m256i);
                _mm256_storeu_si256(out_ptr.add(out_len) as *mut __m256i, a);
                if lit > 32 {
                    // SAFETY: `cur = j - lit <= i + 61 - 33 = i + 28`, so `cur + 64 <= i + 92 < n`.
                    let b = _mm256_loadu_si256(p.add(cur + 32) as *const __m256i);
                    _mm256_storeu_si256(out_ptr.add(out_len + 32) as *mut __m256i, b);
                }
                out_len += lit;
            }
            // SAFETY: `j <= i + 61`, so `j + 4 <= i + 65 < i + 96 <= n`.
            let c = *p.add(j);
            let extra = *p.add(j + 4);
            let run = 4 + extra as usize;
            // SAFETY: `4 <= run <= 259`, and after `out_len += lit` (`lit <= 61`) remaining
            // spare capacity is at least `384 - 61 = 323 >= run.max(32)`.
            avx2_fill_run(out_ptr.add(out_len), c, run);
            out_len += run;
            cur = j + 5;
            let skip = tz + 5;
            if skip >= 62 {
                next_i = cur;
                break;
            }
            mask &= !((1u64 << skip) - 1);
        }
        if cur < next_i {
            let lit = next_i - cur;
            if out_cap - out_len < 64 {
                // SAFETY: `out_ptr[..out_len]` is initialized and `out_len <= out_cap`.
                let (np, nc) = grow_out(out, out_len, (n - cur) + 512);
                out_ptr = np;
                out_cap = nc;
            }
            // SAFETY: `cur <= next_i - 1 == i + 61`, so `cur + 32 <= i + 93 < i + 96 <= n`,
            // and `out_cap - out_len >= 64`.
            let a = _mm256_loadu_si256(p.add(cur) as *const __m256i);
            _mm256_storeu_si256(out_ptr.add(out_len) as *mut __m256i, a);
            if lit > 32 {
                // SAFETY: `cur = next_i - lit <= i + 62 - 33 = i + 29`, so `cur + 64 <= i + 93 < n`.
                let b = _mm256_loadu_si256(p.add(cur + 32) as *const __m256i);
                _mm256_storeu_si256(out_ptr.add(out_len + 32) as *mut __m256i, b);
            }
            out_len += lit;
        }
        i = next_i;
    }
    // SAFETY: `out_ptr[..out_len]` is initialized and `out_len <= out_cap`.
    out.set_len(out_len);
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

/// `find_runs` with a 128-byte-unrolled (2 × `u64`) 2-load, 1-`vpcmpeqb` `m1` filter:
/// tests 128 adjacent-equality positions per branch (zero `vpand`, zero bounds panics).
///
/// # Safety
/// - CPU supports AVX2 and BMI1 (enforced by `Kernels::avx2`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn find_runs_avx2(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), ErrorKind> {
    use std::arch::x86_64::*;
    let n = rle.len();
    let p = rle.as_ptr();
    let mut i = 0usize;
    // 2-bit carry from the prior chunk: bit 0 = (rle[i-2] == rle[i-1]), bit 1 = (rle[i-1] == rle[i]).
    // Invariant: `prev != 0` only when `i >= 32` and no prior emitted run consumed `i - 2` or `i - 1`.
    let mut prev = 0u64;
    while i + 129 <= n {
        // SAFETY: `i + 129 <= n`, so all 8 unaligned 32B loads (max byte `i + 128`) are in `rle[..n]`.
        let v0 = _mm256_loadu_si256(p.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(p.add(i + 1) as *const __m256i);
        let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v0, v1)) as u32 as u64;
        let v2 = _mm256_loadu_si256(p.add(i + 32) as *const __m256i);
        let v3 = _mm256_loadu_si256(p.add(i + 33) as *const __m256i);
        let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v2, v3)) as u32 as u64;
        let ma = m0 | (m1 << 32);
        // Bit `tz` of `tri_a` is 1 iff 4 equal bytes start at `i + tz - 2` (`tz` in `0..64`,
        // with bits 0..2 always 0 when `prev == 0`).
        let tri_a = ((ma << 2) | prev) & ((ma << 1) | (prev >> 1)) & ma;
        let mid = ma >> 62;

        let v4 = _mm256_loadu_si256(p.add(i + 64) as *const __m256i);
        let v5 = _mm256_loadu_si256(p.add(i + 65) as *const __m256i);
        let m2 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v4, v5)) as u32 as u64;
        let v6 = _mm256_loadu_si256(p.add(i + 96) as *const __m256i);
        let v7 = _mm256_loadu_si256(p.add(i + 97) as *const __m256i);
        let m3 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v6, v7)) as u32 as u64;
        let mb = m2 | (m3 << 32);
        let tri_b = ((mb << 2) | mid) & ((mb << 1) | (mid >> 1)) & mb;

        if (tri_a | tri_b) == 0 {
            prev = mb >> 62;
            i += 128;
            continue;
        }

        if tri_a != 0 {
            let base = i.wrapping_sub(2);
            let mut mask = tri_a;
            let mut broke = false;
            while mask != 0 {
                let tz = mask.trailing_zeros() as usize;
                // When `i == 0`, `prev == 0` forces `tz >= 2`, so `j = i + tz - 2` is in `[0..i+62)`.
                let j = base.wrapping_add(tz);
                // SAFETY: `j <= i + 61`, so `j + 4 <= i + 65 < i + 129 <= n`.
                runs.push((j as u32, *p.add(j), *p.add(j + 4)));
                let skip = tz + 5;
                if skip >= 64 {
                    // Run reached into or past `i + 62` (`mid` bytes); restart cleanly after it.
                    i = j + 5;
                    prev = 0;
                    broke = true;
                    break;
                }
                mask &= !((1u64 << skip) - 1);
            }
            if broke {
                continue;
            }
        }
        if tri_b != 0 {
            // Every run in `tri_a` had `tz <= 58`, so `j + 5 <= i + 61 < i + 62` and `mid` is valid.
            let base = i + 62;
            let mut mask = tri_b;
            let mut next_i = i + 128;
            let mut next_prev = mb >> 62;
            while mask != 0 {
                let tz = mask.trailing_zeros() as usize;
                let j = base + tz;
                if j + 4 >= n {
                    return Err(ErrorKind::RunUnfinished);
                }
                // SAFETY: `j < j + 4 < n`.
                runs.push((j as u32, *p.add(j), *p.add(j + 4)));
                let skip = tz + 5;
                if skip >= 64 {
                    next_i = j + 5;
                    next_prev = 0;
                    break;
                }
                mask &= !((1u64 << skip) - 1);
            }
            i = next_i;
            prev = next_prev;
        } else {
            prev = mb >> 62;
            i += 128;
        }
    }
    // 32-byte AVX2 tail for the final `< 129` bytes.
    while i + 33 <= n {
        // SAFETY: `i + 33 <= n`, so both 32B loads (max byte `i + 32`) are within `rle[..n]`.
        let v0 = _mm256_loadu_si256(p.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(p.add(i + 1) as *const __m256i);
        let m = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v0, v1)) as u32;
        let p32 = prev as u32;
        let tri = ((m << 2) | p32) & ((m << 1) | (p32 >> 1)) & m;
        if tri == 0 {
            prev = (m >> 30) as u64;
            i += 32;
            continue;
        }
        let base = i.wrapping_sub(2);
        let mut mask = tri;
        let mut next_i = i + 32;
        let mut next_prev = (m >> 30) as u64;
        while mask != 0 {
            let tz = mask.trailing_zeros() as usize;
            let j = base.wrapping_add(tz);
            if j + 4 >= n {
                return Err(ErrorKind::RunUnfinished);
            }
            // SAFETY: `j < j + 4 < n`.
            runs.push((j as u32, *p.add(j), *p.add(j + 4)));
            let skip = tz + 5;
            if skip >= 32 {
                next_i = j + 5;
                next_prev = 0;
                break;
            }
            mask &= !((1u32 << skip) - 1);
        }
        i = next_i;
        prev = next_prev;
    }
    // If `prev != 0`, `i >= 32` and a 4-byte run may start at `i - 2` or `i - 1`.
    let tail = if prev != 0 { i - 2 } else { i };
    find_runs_scalar(rle, runs, tail)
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

    /// `unrle_in_place` and `find_runs` against `unrle_scalar`, `find_runs_scalar` and `crc32`
    /// on `rle`, by every kernel: the same bytes, runs and CRC, or the same error.
    fn same(rle: &[u8]) {
        let mut ref_out = Vec::new();
        let ref_res = unrle_scalar(rle, &mut ref_out, 0);
        let mut ref_runs = Vec::new();
        let ref_fr = find_runs_scalar(rle, &mut ref_runs, 0);
        assert_eq!(
            ref_res,
            ref_fr,
            "scalar unrle vs find_runs len {}",
            rle.len()
        );

        for k in kernels() {
            let mut want = Vec::new();
            let w = unrle(rle, &mut want, k);
            assert_eq!(w, ref_res, "unrle status len {} {k:?}", rle.len());
            if w.is_ok() {
                assert!(want == ref_out, "unrle bytes len {} {k:?}", rle.len());
            }

            let mut got_runs = Vec::new();
            let fr = find_runs(rle, &mut got_runs, k);
            assert_eq!(fr, ref_fr, "find_runs status len {} {k:?}", rle.len());
            if fr.is_ok() {
                assert_eq!(got_runs, ref_runs, "find_runs vec len {} {k:?}", rle.len());
            }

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
    /// across the AVX2 scan's 32/62/64/96/128-byte windows; and 5 or more equal bytes, of
    /// which the fifth is the count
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

    /// Boundary, carry-seam, multi-hit, `RunUnfinished`, fill-length and non-empty-output
    /// invariants exercised under both Miri (scalar) and native AVX2.
    #[test]
    fn miri_rle_seams_carry_and_unfinished() {
        // Non-repeating literal base (period 7 -> never forms a 4-byte run accidentally)
        let lits = |len: usize| -> Vec<u8> { (0..len).map(|i| b'a' + (i % 7) as u8).collect() };

        // 1. Exact stride/window lengths with a single run placed right across every seam:
        //    32B, 62B, 64B, 96B, 128B, 129B, 160B, 256B.
        for total in [
            32, 33, 61, 62, 63, 64, 65, 95, 96, 97, 127, 128, 129, 130, 161, 256, 257,
        ] {
            same(&lits(total));
            // Trailing RunUnfinished at every critical total length
            if total >= 4 {
                let mut u = lits(total - 4);
                u.extend_from_slice(b"ZZZZ");
                same(&u);
            }
        }

        // 2. Carry-bit (`prev` / `mid`) transitions across 64B and 128B boundaries:
        //    starts at 60..66 and 124..130, plus `tz = 58` in `tri_a` immediately followed by
        //    a run straddling `i + 62` into `tri_b`.
        for at in [
            28, 29, 30, 31, 32, 58, 59, 60, 61, 62, 63, 64, 94, 95, 96, 124, 125, 126, 127, 128,
        ] {
            for extra in [0u8, 1, 28, 29, 60, 255] {
                let mut v = lits(at);
                v.extend_from_slice(&[b'#', b'#', b'#', b'#', extra]);
                v.extend(lits(140));
                same(&v);
            }
            // Also with `extra` equal to the run byte itself (5..=9 identical bytes)
            let mut v = lits(at);
            v.extend_from_slice(&[b'!'; 9]);
            v.extend(lits(140));
            same(&v);
        }

        // 3. `tri_a` tz = 58 (`j = 56`, ends at `61`) followed by a run at `62` (`mid` seam)
        //    and another at `126` (`prev` seam) in the same buffer.
        {
            let mut v = lits(56);
            v.extend_from_slice(b"####\x03"); // 56..61
            v.push(b'X'); // 61
            v.extend_from_slice(b"YYYY\x20"); // 62..67 (straddles 64B seam!)
            v.extend(lits(59)); // 67..126
            v.extend_from_slice(b"ZZZZ\x40"); // 126..131 (straddles 128B seam!)
            v.extend(lits(40));
            same(&v);
        }

        // 4. Dense back-to-back runs inside a single 62B/128B window (multi-hit drain) and
        //    mixed literal gaps > 32B and <= 32B inside a single 62B window.
        {
            let mut dense = Vec::new();
            for r in 0..30u8 {
                let c = b'A' + (r % 26);
                dense.extend_from_slice(&[c, c, c, c, r.wrapping_mul(9)]);
            }
            dense.extend(lits(100));
            same(&dense);

            // Literal of 33..61 bytes before a run inside a 62B window (triggers `lit > 32` copy)
            for gap in [1, 31, 32, 33, 55, 57, 60, 61] {
                let mut v = lits(gap);
                v.extend_from_slice(b"@@@@\x1f");
                v.extend(lits(100));
                same(&v);
            }
            // Literal of 33..57 bytes AFTER a run inside the same 62B window (`cur < next_i`, `lit > 32`)
            for lead in [0, 1, 5, 20, 24] {
                let mut v = lits(lead);
                v.extend_from_slice(b"$$$$@");
                v.extend(lits(160));
                same(&v);
            }
        }

        // 5. `unrle` appends cleanly onto a non-empty `out` buffer.
        let mut sample = lits(70);
        sample.extend_from_slice(b"%%%%\x30");
        sample.extend(lits(110));
        let prefix = b"existing-prefix-bytes:";
        for k in kernels() {
            let mut got = prefix.to_vec();
            unrle(&sample, &mut got, k).unwrap();
            let mut want = prefix.to_vec();
            unrle_scalar(&sample, &mut want, 0).unwrap();
            assert_eq!(got, want, "append to non-empty out {k:?}");
        }
    }

    /// `miri_edge_runs`'s runs at every offset: every run length 4..=40 of one byte, at
    /// every offset in a 140-byte window (across the AVX2 scan's 32/62/64/96/128-byte windows)
    #[test]
    fn edge_runs_at_every_offset() {
        for len in 4..=40 {
            for at in 0..140 {
                let mut v: Vec<u8> = (0..at).map(|i| (i % 7) as u8 + b'a').collect();
                v.extend(std::iter::repeat(b'#').take(len));
                v.extend((0..110).map(|i| (i % 5) as u8 + b'A'));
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
