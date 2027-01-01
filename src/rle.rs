//! Phase 5's RLE1 undone: 4 equal bytes, then a byte counting 0-255 more of them. Scalar,
//! or (AVX2) the test for 4 equal bytes made at 62 positions at once from two adjacent-byte
//! compares, the stretches between runs copied and the runs filled by AVX2 stores.

use super::{ErrorKind, Kernels};

/// A block is left compact only if it expands to this much (and past twice its length)
const HIGH_EXP_MIN_BYTES: usize = 256 << 10;

/// and only if it gives this many bytes for each of its runs: each is read twice, for the CRC and
/// for the bytes, which many short runs don't repay (runs of 11 to 22 bytes took 1.36 of the time)
const BYTES_PER_RUN: usize = 64;

/// Whether a block of `raw_len` inverted bytes that `runs` runs expand to `expanded_len` is left
/// compact (`DeferredRle`) until its bytes are asked for
fn is_high_expansion(raw_len: usize, expanded_len: usize, runs: usize) -> bool {
    expanded_len > raw_len.saturating_mul(2)
        && expanded_len >= HIGH_EXP_MIN_BYTES
        && expanded_len / BYTES_PER_RUN >= runs
}

/// `rle` with its runs undone, appended to `out`. Err if it ends with a run's 4 bytes and
/// no count: libbzip2 then reads a count past the block's end and refuses the block.
///
/// `out` is never reallocated when its spare capacity already holds the output, so a caller's
/// buffer of exactly the decoded size is filled where it is. The kernels ask for `n + 64` spare
/// bytes at entry, which the last block of such a buffer need not have: it goes to
/// `unrle_fitting`.
pub fn unrle(rle: &[u8], out: &mut Vec<u8>, k: Kernels) -> Result<(), ErrorKind> {
    let (n, spare) = (rle.len(), out.capacity() - out.len());
    // (the output is at least `n - n / 5` bytes: a 5-byte run gives 4 or more, a literal 1)
    if spare < n + 64 && spare >= n - n / 5 && unrle_fitting(rle, out, k)? {
        return Ok(());
    }
    #[cfg(target_arch = "x86_64")]
    {
        if k.avx2 {
            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant)
            return unsafe { unrle_avx2_2load(rle, out) };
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

/// `unrle` where its output fits `out`'s spare capacity, which it then fills without growing;
/// false, with `out` untouched, where it doesn't fit
#[cold]
#[inline(never)]
fn unrle_fitting(rle: &[u8], out: &mut Vec<u8>, k: Kernels) -> Result<bool, ErrorKind> {
    if rle.len() > u32::MAX as usize {
        // (no block is this long: `Run`'s offsets are 32 bits)
        return Ok(false);
    }
    let mut runs = Vec::new();
    if plan(rle, &mut runs, k)? > out.capacity() - out.len() {
        return Ok(false);
    }
    let mut src = 0;
    for &(j, c, extra) in &runs {
        let j = j as usize;
        out.extend_from_slice(&rle[src..j]);
        out.resize(out.len() + 4 + extra as usize, c);
        src = j + 5;
    }
    out.extend_from_slice(&rle[src..]);
    Ok(true)
}

/// The length of `unrle_scalar`'s output for `rle[i..]` (a run with no count, which it
/// refuses, taken as its 4 bytes)
fn expanded_len(rle: &[u8], mut i: usize) -> usize {
    let (n, mut len) = (rle.len(), 0);
    while i < n {
        let c = rle[i];
        if i + 3 < n && rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c {
            len += 4 + rle.get(i + 4).map_or(0, |&extra| extra as usize);
            i += 5;
        } else {
            len += 1;
            i += 1;
        }
    }
    len
}

/// From `rle[i..]` (i at a run's start or a literal, never inside a run). `out` grows only if
/// the output needs it: what is left of `rle` can be longer than its output (a run of 4 takes
/// 5 bytes), and reserving for it would double a buffer that the output exactly fills
pub fn unrle_scalar(rle: &[u8], out: &mut Vec<u8>, mut i: usize) -> Result<(), ErrorKind> {
    let n = rle.len();
    let (left, spare) = (n - i.min(n), out.capacity() - out.len());
    if spare < left && spare < expanded_len(rle, i) {
        out.reserve(left);
    }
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
/// Commits `cur_len` initialized bytes to `out`, reserves at least `need` additional bytes
/// (with `Vec`'s amortised growth, as the shipped `extend_from_slice` grew), and returns the
/// refreshed `(as_mut_ptr, capacity)` pair.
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
unsafe fn unrle_avx2_2load(rle: &[u8], out: &mut Vec<u8>) -> Result<(), ErrorKind> {
    use std::arch::x86_64::*;
    let n = rle.len();
    // The same reservation as the 4-load kernel this replaced: the output never holds a byte
    // more than it did (the worker ledger in `trace.rs` counts `n + 64`). The loop's stores
    // overshoot the committed length by up to 64 bytes, so it keeps `HEAD` bytes spare; when
    // less is spare it grows only if the output must outgrow the buffer anyway, and otherwise
    // finishes in `unrle_scalar` (fewer than 480 input bytes then remain: see `room`).
    out.reserve(n + 64);
    let p = rle.as_ptr();
    let mut out_ptr = out.as_mut_ptr();
    let mut out_cap = out.capacity();
    let mut out_len = out.len();
    let mut i = 0usize;
    const HEAD: usize = 384;
    // Ensures `$need` spare bytes at input position `$at` (a clean position: everything
    // before it is committed). The `r` input bytes left produce at least `r - r / 5` output
    // bytes (a 5-byte run gives 4 or more, a literal 1), so when `out_len + r - r / 5`
    // exceeds the capacity any `Vec` would reallocate: grow. Otherwise less than `$need` is
    // spare while the rest fits, so `r - r / 5 < $need <= HEAD`, `r < 480`: commit and
    // finish in the scalar loop, which grows only if the output needs it.
    macro_rules! room {
        ($need:expr, $at:expr) => {
            if out_cap - out_len < $need {
                let r = n - $at;
                if out_len + (r - r / 5) > out_cap {
                    // SAFETY: `out_ptr[..out_len]` is initialized and `out_len <= out_cap`.
                    let (np, nc) = grow_out(out, out_len, HEAD);
                    out_ptr = np;
                    out_cap = nc;
                } else {
                    // SAFETY: `out_ptr[..out_len]` is initialized and `out_len <= out_cap`.
                    out.set_len(out_len);
                    return unrle_scalar(rle, out, $at);
                }
            }
        };
    }
    // Stride 62 bytes while 96 bytes remain (`i + 96 <= n`):
    // - Filter loads reach `p[i + 64]` (`i + 65 <= n`).
    // - Literal copies inside the hit-drain loop load 32B from `cur <= i + 61` (reaching
    //   `p[i + 92]`) and, when `lit > 32`, 32B from `cur + 32` with `cur <= i + 29` (also
    //   reaching `p[i + 92]`).
    // - Every run start `j = i + tz <= i + 61` satisfies `j + 4 <= i + 65 < n`, so no run
    //   found in this loop can be unfinished (`RunUnfinished` is caught in the scalar tail).
    while i + 96 <= n {
        room!(HEAD, i);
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
            // SAFETY: `out_cap - out_len >= HEAD >= 64`, so 64 writable bytes exist at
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
            room!(HEAD, cur);
            let tz = mask.trailing_zeros() as usize;
            let j = i + tz;
            let lit = j - cur;
            if lit > 0 {
                // SAFETY: `cur <= j - 1 <= i + 60`, so `cur + 32 <= i + 92 < n`; and
                // `out_cap - out_len >= HEAD >= 64`.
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
            // spare capacity is at least `HEAD - 61 = 323 >= run.max(32)`.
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
            room!(64, cur);
            let lit = next_i - cur;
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

/// ARMv8 NEON counterpart of `unrle_avx2_2load` (same output, same `n + 64` reservation;
/// a 5-load `vextq_u8` scan with `extend_from_slice` copies, not that kernel's direct
/// stores): tests 64 positions at once via 5 contiguous 16-byte loads,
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
#[cfg_attr(
    not(any(
        test,
        feature = "mtf-fold",
        feature = "split-flatq",
        feature = "ideal-rle1"
    )),
    allow(dead_code)
)]
pub(crate) fn unrle_in_place(
    buf: &mut Vec<u8>,
    runs: &mut Vec<Run>,
    stage: &mut Vec<u8>,
    k: Kernels,
) -> Result<u32, ErrorKind> {
    unrle_in_place_if(buf, runs, stage, k, false).map(|(crc, _)| crc)
}

fn unrle_in_place_if(
    buf: &mut Vec<u8>,
    runs: &mut Vec<Run>,
    stage: &mut Vec<u8>,
    k: Kernels,
    defer: bool,
) -> Result<(u32, Option<usize>), ErrorKind> {
    let n = buf.len();
    if n > u32::MAX as usize {
        // (no block is this long: `Run`'s offsets are 32 bits)
        std::mem::swap(buf, stage);
        buf.clear();
        unrle(stage, buf, k)?;
        return Ok((super::crc::crc32(buf, k), None));
    }
    find_runs(buf, runs, k)?;
    let Some(&(first, _, _)) = runs.first() else {
        return Ok((super::crc::crc32(buf, k), None));
    };
    // the output's growth over the input after each run, its most, and in all
    let (mut grown, mut shift) = (0isize, 0isize);
    for &(_, _, extra) in runs.iter() {
        grown += extra as isize - 1;
        shift = shift.max(grown);
    }
    let (shift, len) = (shift as usize, (n as isize + grown) as usize);
    if defer && is_high_expansion(n, len, runs.len()) {
        return Ok((crc_from_runs(buf, runs, k), Some(len)));
    }
    if shift > n {
        std::mem::swap(buf, stage);
        buf.clear();
        unrle(stage, buf, k)?;
        return Ok((super::crc::crc32(buf, k), None));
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
    Ok((!s, None))
}

/// `unrle_in_place`, but a block that expands far (`is_high_expansion`) is left as it is, with its
/// runs in `runs`: its output's CRC, and then also its output's length
pub(crate) fn unrle_in_place_or_defer(
    buf: &mut Vec<u8>,
    runs: &mut Vec<Run>,
    stage: &mut Vec<u8>,
    k: Kernels,
) -> Result<(u32, Option<usize>), ErrorKind> {
    unrle_in_place_if(buf, runs, stage, k, DEFERS)
}

/// The `ideal-rle1` oracle replays and times what the expansion does, so it leaves none for later
const DEFERS: bool = cfg!(not(feature = "ideal-rle1"));

/// The length of `unrle`'s output for
/// `rle`, its runs found into `runs` (`find_runs`); Err where `unrle` errs
pub(crate) fn plan(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<usize, ErrorKind> {
    if rle.len() > u32::MAX as usize {
        // (no block is this long: `Run`'s offsets are 32 bits)
        return Err(ErrorKind::Internal("block longer than a run offset".into()));
    }
    find_runs(rle, runs, k)?;
    let grown: usize = runs.iter().map(|&(_, _, extra)| extra as usize).sum();
    // each run reads 5 bytes and writes 4 + extra
    Ok(rle.len() - runs.len() + grown)
}

/// `unrle`'s output for `rle`, given its runs (`plan`),
/// written out of place into consecutive destination pieces (`into`), so that a block can be
/// expanded straight into its final place
pub(crate) struct Expand<'a> {
    rle: &'a [u8],
    runs: &'a [Run],
    /// the next input byte, and the next run
    src: usize,
    r: usize,
    /// a run's byte and the copies of it still to write
    fill: u8,
    left: usize,
}

impl<'a> Expand<'a> {
    pub(crate) fn new(rle: &'a [u8], runs: &'a [Run]) -> Self {
        Expand {
            rle,
            runs,
            src: 0,
            r: 0,
            fill: 0,
            left: 0,
        }
    }

    /// The next `dst.len()` output bytes into `dst`; false if the output ends first
    pub(crate) fn fill_next(&mut self, dst: &mut [u8]) -> bool {
        let mut d = 0;
        while d < dst.len() {
            if self.left > 0 {
                let m = self.left.min(dst.len() - d);
                dst[d..d + m].fill(self.fill);
                d += m;
                self.left -= m;
                continue;
            }
            let next = self
                .runs
                .get(self.r)
                .map_or(self.rle.len(), |&(j, _, _)| j as usize);
            if self.src < next {
                let m = (next - self.src).min(dst.len() - d);
                dst[d..d + m].copy_from_slice(&self.rle[self.src..self.src + m]);
                d += m;
                self.src += m;
                continue;
            }
            let Some(&(j, c, extra)) = self.runs.get(self.r) else {
                return false;
            };
            self.fill = c;
            self.left = 4 + extra as usize;
            self.src = j as usize + 5;
            self.r += 1;
        }
        true
    }
}

/// Whether `rle` is worth a pass over its runs before `unrle`: its length allows a high
/// expansion, and 16 pieces of it, evenly spread, grow by half or more, by long enough runs. The
/// runs must be no shorter here than in `is_high_expansion`: a block that passes here and fails
/// there has paid for the pass and takes `unrle` all the same. A guess only (a piece can start
/// inside a run, and the pieces can miss the runs): `plan_high` decides from all the runs, and a
/// block this misses takes `unrle`, as every block once did
fn may_expand_high(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> bool {
    const PIECES: usize = 16;
    const PIECE: usize = 256;
    // (5 bytes give at most 259)
    if rle.len().saturating_mul(259) / 5 < HIGH_EXP_MIN_BYTES {
        return false;
    }
    let (mut grown, mut found) = (0, 0);
    for i in 0..PIECES {
        // (every fourth piece first: where those hardly grow, as in most files, no more are read)
        if i == PIECES / 4 && grown < PIECES / 4 * PIECE / 8 {
            return false;
        }
        let at = (rle.len() - PIECE) / (PIECES - 1) * (i % 4 * 4 + i / 4);
        // (a piece that ends inside a run is an error to `find_runs`, and its runs are kept)
        let _ = find_runs(&rle[at..at + PIECE], runs, k);
        grown += runs.iter().map(|r| usize::from(r.2)).sum::<usize>();
        found += runs.len();
    }
    grown >= PIECES * PIECE / 2 && grown >= found * BYTES_PER_RUN
}

/// For a block that expands far (`is_high_expansion`), the length and the CRC of `unrle`'s
/// output, without writing it, and its runs in `runs`; `None` for any other, which takes `unrle`.
/// Err where `unrle` errs
pub(crate) fn plan_high(
    rle: &[u8],
    runs: &mut Vec<Run>,
    k: Kernels,
) -> Result<Option<(usize, u32)>, ErrorKind> {
    if !DEFERS || rle.len() > u32::MAX as usize || !may_expand_high(rle, runs, k) {
        return Ok(None);
    }
    let len = plan(rle, runs, k)?;
    Ok(is_high_expansion(rle.len(), len, runs.len()).then(|| (len, crc_from_runs(rle, runs, k))))
}

/// The run at `runs[*r]` and every run of the same byte that follows it with nothing between:
/// the byte, the copies in all, and the input's next byte. `*r` is left past them
fn joined_run(runs: &[Run], r: &mut usize) -> Option<(u8, usize, usize)> {
    let &(j, c, extra) = runs.get(*r)?;
    let (mut len, mut end) = (4 + extra as usize, j as usize + 5);
    *r += 1;
    while let Some(&(j, d, extra)) = runs.get(*r) {
        if j as usize != end || d != c {
            break;
        }
        len += 4 + extra as usize;
        end += 5;
        *r += 1;
    }
    Some((c, len, end))
}

/// The CRC of `unrle`'s output for `rle`, whose runs are `runs`. A long run's is computed from
/// its length (`crc::update_repeat`); everything shorter is written to an 8 KiB tile, which stays
/// in the core's L1, and the tile's is taken
fn crc_from_runs(rle: &[u8], runs: &[Run], k: Kernels) -> u32 {
    use super::crc::{update_repeat, update_with};
    const TILE: usize = 8 << 10;
    let (mut tile, mut t) = ([0u8; TILE], 0);
    let (mut s, mut src, mut r) = (!0u32, 0, 0);
    loop {
        let next = runs.get(r).map_or(rle.len(), |run| run.0 as usize);
        let lit = &rle[src..next];
        if lit.len() > TILE - t {
            s = update_with(s, &tile[..t], k);
            t = 0;
        }
        if lit.len() > TILE {
            s = update_with(s, lit, k);
        } else {
            tile[t..t + lit.len()].copy_from_slice(lit);
            t += lit.len();
        }
        let Some((c, len, end)) = joined_run(runs, &mut r) else {
            break;
        };
        if len >= LONG_RUN || len > TILE - t {
            s = update_with(s, &tile[..t], k);
            t = 0;
        }
        if len >= LONG_RUN {
            s = update_repeat(s, c, len);
        } else {
            tile[t..t + len].fill(c);
            t += len;
        }
        src = end;
    }
    !update_with(s, &tile[..t], k)
}

/// `unrle`'s output for `rle`, whose runs are `runs` and whose output's length is `len`, appended
/// to `out`, which grows at most once
pub(crate) fn expand_into(rle: &[u8], runs: &[Run], out: &mut Vec<u8>, len: usize) {
    out.reserve(len);
    let (mut src, mut r) = (0, 0);
    loop {
        let next = runs.get(r).map_or(rle.len(), |run| run.0 as usize);
        out.extend_from_slice(&rle[src..next]);
        let Some((c, n, end)) = joined_run(runs, &mut r) else {
            break;
        };
        out.resize(out.len() + n, c);
        src = end;
    }
}

/// The run length from which `crc_from_runs` computes a run's CRC from its length
const LONG_RUN: usize = 1 << 10;

/// A block's inverted bytes, its CRC checked and its runs found, whose RLE1 is undone only as
/// its bytes are asked for, straight into their place
#[cfg_attr(test, derive(Clone, Debug, PartialEq, Eq))]
pub(crate) struct DeferredRle {
    rle: Vec<u8>,
    runs: Vec<Run>,
    /// the output bytes not yet given
    remaining: usize,
    /// the next input byte, and the next run
    src: usize,
    r: usize,
    /// a run's byte and the copies of it still to give
    fill: u8,
    left: usize,
}

impl DeferredRle {
    /// `runs` are `rle`'s (`find_runs`) and `len` its output's length (`plan`)
    pub(crate) fn new(rle: Vec<u8>, runs: Vec<Run>, len: usize) -> Self {
        DeferredRle {
            rle,
            runs,
            remaining: len,
            src: 0,
            r: 0,
            fill: 0,
            left: 0,
        }
    }

    pub(crate) fn remaining(&self) -> usize {
        self.remaining
    }

    /// The bytes held: what the decoder's bound on decoded blocks counts
    pub(crate) fn mem_bytes(&self) -> usize {
        self.rle.len() + std::mem::size_of_val(&self.runs[..])
    }

    /// The next run taken into `fill` and `left`; false if there is none
    fn take_run(&mut self) -> bool {
        let Some((c, len, end)) = joined_run(&self.runs, &mut self.r) else {
            return false;
        };
        (self.fill, self.left, self.src) = (c, len, end);
        true
    }

    /// The literals before the next run, at most `most` of them
    fn literals(&mut self, most: usize) -> &[u8] {
        let next = self
            .runs
            .get(self.r)
            .map_or(self.rle.len(), |r| r.0 as usize);
        let at = self.src;
        self.src = next.min(at.saturating_add(most));
        &self.rle[at..self.src]
    }

    /// The next bytes into `dst`, as many as it holds or are left; how many
    pub(crate) fn expand_into_slice(&mut self, dst: &mut [u8]) -> usize {
        let mut d = 0;
        loop {
            let m = self.left.min(dst.len() - d);
            dst[d..d + m].fill(self.fill);
            d += m;
            self.left -= m;
            let lit = self.literals(if self.left > 0 { 0 } else { dst.len() - d });
            dst[d..d + lit.len()].copy_from_slice(lit);
            d += lit.len();
            if d == dst.len() || !self.take_run() {
                break;
            }
        }
        self.remaining -= d;
        d
    }

    /// All the bytes left, appended to `out`, which grows at most once
    pub(crate) fn expand_rest_into(&mut self, out: &mut Vec<u8>) {
        out.reserve(self.remaining);
        loop {
            out.resize(out.len() + self.left, self.fill);
            self.left = 0;
            out.extend_from_slice(self.literals(usize::MAX));
            if !self.take_run() {
                break;
            }
        }
        self.remaining = 0;
    }

    /// The two buffers, for reuse
    pub(crate) fn into_parts(self) -> (Vec<u8>, Vec<Run>) {
        (self.rle, self.runs)
    }
}

/// The runs of `rle`, in order, as `unrle` reads them (from the start, a run's 5 bytes taken
/// whole), into `runs`; Err where `unrle` errs (a run's 4 bytes at the end, with no count)
pub(crate) fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {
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

/// `find_runs` with a test for 4 equal bytes at 62 positions at once: `unrle_avx2_2load`'s
/// bitmap of the bytes that equal their next, its runs of 3 the places where 4 are equal. Every
/// run that starts in a window is taken from that window's bitmap, so close runs cost no reload.
///
/// # Safety
///
/// AVX2 and BMI1 must be available.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn find_runs_avx2(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), ErrorKind> {
    use std::arch::x86_64::*;
    let n = rle.len();
    let p = rle.as_ptr();
    let mut i = 0;
    while i + 65 <= n {
        // SAFETY: the furthest load ends at `i + 65 <= n`
        let equal = |at: usize| {
            let v = _mm256_loadu_si256(p.add(at) as *const __m256i);
            let next = _mm256_loadu_si256(p.add(at + 1) as *const __m256i);
            u64::from(_mm256_movemask_epi8(_mm256_cmpeq_epi8(v, next)) as u32)
        };
        let m = equal(i) | equal(i + 32) << 32;
        // bit k (below 62): the bytes i + k .. i + k + 4 are equal
        let mut starts = m & (m >> 1) & (m >> 2);
        i += 62;
        while starts != 0 {
            let k = starts.trailing_zeros() as usize;
            let j = i - 62 + k;
            let Some(&extra) = rle.get(j + 4) else {
                return Err(ErrorKind::RunUnfinished);
            };
            runs.push((j as u32, rle[j], extra));
            // the run's five bytes are taken whole
            if k + 5 >= 62 {
                i = j + 5;
                break;
            }
            starts &= u64::MAX << (k + 5);
        }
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

            // Into a buffer with room to spare, so AVX2's expansion loop runs from offset 0
            // whatever the length (a fresh buffer of `n + 64` leaves under 384 spare below
            // 320 bytes, and `room!` hands such a block to the scalar loop at once)
            let mut roomy = Vec::with_capacity(512 + 260 * rle.len());
            assert_eq!(
                unrle(rle, &mut roomy, k),
                ref_res,
                "roomy len {} {k:?}",
                rle.len()
            );
            if ref_res.is_ok() {
                assert!(roomy == ref_out, "roomy bytes len {} {k:?}", rle.len());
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

    /// A block left compact against `unrle`: its CRC from its runs, and its bytes by every way they
    /// are given, in pieces of every size and the rest at once from any point. Runs of one byte
    /// end to end, runs about the tile's and the long run's sizes, literals longer than the tile
    #[test]
    fn miri_deferred_bytes_and_crc_are_unrle_s() {
        let mut x = Rng(7);
        let (cases, parts) = if cfg!(miri) { (3, 12) } else { (400, 60) };
        for case in 0..cases {
            let mut v: Vec<u8> = Vec::new();
            for _ in 0..1 + x.below(parts) {
                let c = b'A' + x.below(3) as u8;
                match x.below(5) {
                    0 => v.extend([c + 9, c, c + 12]),
                    1 if case % 7 == 0 => v.extend((0..9000).map(|i| (i % 251) as u8)),
                    _ => {
                        let extra = [0, 1, 200, 255][x.below(4) as usize];
                        for _ in 0..1 + x.below(6) {
                            v.extend([c, c, c, c, extra]);
                        }
                    }
                }
            }
            let (mut want, mut runs) = (Vec::new(), Vec::new());
            unrle(&v, &mut want, Kernels::scalar()).unwrap();
            for k in kernels() {
                assert_eq!(plan(&v, &mut runs, k), Ok(want.len()));
                let crc = crate::crc::crc32(&want, k);
                assert_eq!(crc_from_runs(&v, &runs, k), crc, "case {case} {k:?}");
            }
            let mut all = vec![1, 2, 3];
            expand_into(&v, &runs, &mut all, want.len());
            assert!(all[..3] == [1, 2, 3] && all[3..] == want[..], "case {case}");
            for step in [0, 1, 7, 300, 5000] {
                if cfg!(miri) && step == 1 {
                    continue;
                }
                let mut d = DeferredRle::new(v.clone(), runs.clone(), want.len());
                let (mut out, mut buf) = (Vec::new(), vec![0; step]);
                let stop = x.below(want.len() as u64 + 1) as usize;
                while step > 0 && out.len() < stop {
                    let n = d.expand_into_slice(&mut buf);
                    assert_eq!(n, step.min(want.len() - out.len()));
                    out.extend_from_slice(&buf[..n]);
                    assert_eq!(d.remaining(), want.len() - out.len());
                }
                d.expand_rest_into(&mut out);
                assert!(out == want && d.remaining() == 0, "case {case} step {step}");
                assert_eq!(d.expand_into_slice(&mut [0; 9]), 0);
            }
        }
    }

    /// Which blocks are left compact: by length, by growth and by bytes a run; and the guess from
    /// a few pieces sends the rest to `unrle`, whose error for an unfinished run is the same
    #[test]
    fn a_block_is_left_compact_only_where_it_pays() {
        let n = HIGH_EXP_MIN_BYTES;
        assert!(!is_high_expansion(n, 2 * n, 1));
        assert!(is_high_expansion(n, 2 * n + 1, 1));
        assert!(!is_high_expansion(10, n - 1, 1));
        assert!(is_high_expansion(10, n, n / BYTES_PER_RUN));
        assert!(!is_high_expansion(10, n, n / BYTES_PER_RUN + 1));
        let (mut runs, k) = (Vec::new(), Kernels::detect());
        let mut high = |rle: &[u8]| plan_high(rle, &mut runs, k).map(|h| h.map(|h| h.0));
        assert_eq!(high(&[]), Ok(None));
        let long = b"aaaa\xff".repeat(1013);
        assert_eq!(high(&long), Ok(Some(259 * 1013)));
        assert_eq!(high(&long[..5 * 1012]), Ok(None));
        assert_eq!(
            high(&[&long[..], b"bbbb"].concat()),
            Err(ErrorKind::RunUnfinished)
        );
        assert_eq!(high(&b"aaaa\x0c".repeat(99_999)), Ok(None));
        assert_eq!(high(&b"abcdefg".repeat(99_999)), Ok(None));
        // half a block of long runs, before or after as much without any, is enough
        let plain = b"abcdefg".repeat(20_000);
        let half = b"aaaa\xffb".repeat(20_000);
        assert!(high(&[&half[..], &plain[..]].concat()).unwrap().is_some());
        assert!(high(&[&plain[..], &half[..]].concat()).unwrap().is_some());
        // a block that `is_high_expansion` would refuse is refused before its runs are all read
        for extra in 0..BYTES_PER_RUN as u8 {
            let block = [b'a', b'a', b'a', b'a', extra, b'b'].repeat(99_999);
            assert!(!may_expand_high(&block, &mut runs, k), "{extra}");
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

    /// A buffer whose spare capacity holds the output is filled where it is, whatever the
    /// room: exactly the output, and up to past the `n + 64` bytes the kernels ask for. With
    /// one byte less it grows, and the bytes are the same.
    #[test]
    fn miri_fitting_output_never_reallocates() {
        let lits = |len: usize| -> Vec<u8> { (0..len).map(|i| b'a' + (i % 7) as u8).collect() };
        let contracting = b"####\0$$$$\0".repeat(12);
        let cases: Vec<Vec<u8>> = vec![
            vec![],
            b"a".to_vec(),
            b"aaaa\0".to_vec(),
            contracting.clone(),
            lits(300),
            [lits(200), contracting.clone()].concat(),
            // growth first, so that the tail starts with less room than it has input
            [b"!!!!\xf6".to_vec(), lits(300), contracting.clone()].concat(),
            [contracting, lits(200), b"!!!!\xff".to_vec()].concat(),
        ];
        for rle in &cases {
            let mut want = Vec::new();
            unrle_scalar(rle, &mut want, 0).unwrap();
            for k in kernels() {
                for prefix in [0, 5] {
                    for room in [0, 1, 31, 63, 64, 95, 96, 383, 384, 480] {
                        let size = prefix + want.len() + room;
                        let mut out = Vec::with_capacity(size);
                        out.resize(prefix, b'p');
                        let (at, cap) = (out.as_ptr(), out.capacity());
                        unrle(rle, &mut out, k).unwrap();
                        assert_eq!(out[prefix..], want[..], "room {room} {k:?}");
                        assert_eq!((out.as_ptr(), out.capacity()), (at, cap), "{room} {k:?}");
                    }
                    if !want.is_empty() {
                        let mut out = Vec::with_capacity(prefix + want.len() - 1);
                        out.resize(prefix, b'p');
                        unrle(rle, &mut out, k).unwrap();
                        assert_eq!(out[prefix..], want[..], "one short {k:?}");
                    }
                }
            }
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

    /// Two runs at every start offset `0..=130` (each 32/62/64/96/128/129-byte seam of both
    /// AVX2 filters) and every gap `0..=70` after the first, with run bodies of 4..=9 equal
    /// bytes (so a count may equal the run byte, and the second run's byte may equal the
    /// first's), padded both to reach the 128-byte loop and to end in the 32-byte tail
    #[test]
    fn two_runs_at_every_seam_offset() {
        let lits = |len: usize, k: usize| -> Vec<u8> {
            (0..len).map(|i| b'a' + ((i + k) % 7) as u8).collect()
        };
        for a in 0..=130usize {
            for gap in 0..=70usize {
                for (len1, c1, c2) in [(4usize, b'#', b'$'), (5, b'#', b'#'), (9, b'#', b'#')] {
                    for pad in [0usize, 40, 300] {
                        let mut v = lits(a, 0);
                        v.extend(std::iter::repeat(c1).take(len1));
                        if len1 == 4 {
                            v.push(3); // explicit count
                        }
                        v.extend(lits(gap, 3));
                        v.extend([c2; 4]);
                        v.push(c2); // the count equals the run byte
                        v.extend(lits(pad, 5));
                        same(&v);
                    }
                }
            }
        }
    }

    /// Blocks over 2- and 3-letter alphabets: dense, overlapping candidate runs whose
    /// greedy resolution (a count byte ends a run and starts nothing) every filter must
    /// match, with lengths across every loop and tail boundary
    #[test]
    fn low_alphabet_interference() {
        let mut r = Rng(0x2545_f491_4f6c_dd1d);
        for round in 0..3000 {
            let len = r.below(600) as usize;
            let k = 2 + (round % 2) as u64;
            let v: Vec<u8> = (0..len).map(|_| r.below(k) as u8).collect();
            same(&v);
        }
    }

    /// The AVX2 expansion's buffer: exactly the scalar's `n + 64` reservation whenever the
    /// output fits it (the worker ledger's figure), and grown past it, correctly, when runs
    /// expand the block (both `room!` branches, at every length across its 480-byte tail)
    #[test]
    fn unrle_capacity_matches_the_ledger() {
        let mut r = Rng(0x0bad_cafe_f00d_d00d);
        for round in 0..600 {
            let len = 96 + r.below(2_000) as usize;
            let max_extra = [0u64, 1, 2, 40, 255][round % 5];
            let mut v = Vec::with_capacity(len + 8);
            while v.len() < len {
                if r.below(12) == 0 {
                    let c = r.below(3) as u8;
                    v.extend([c; 4]);
                    v.push(r.below(max_extra + 1) as u8);
                } else {
                    v.push(r.below(256) as u8);
                }
            }
            let mut want = Vec::new();
            unrle_scalar(&v, &mut want, 0).unwrap();
            for k in kernels() {
                let mut got = Vec::new();
                unrle(&v, &mut got, k).unwrap();
                assert!(got == want, "bytes, len {len} {k:?}");
                // (the scalar kernel reserves `n`, AVX2's `n + 64`: trace.rs's `pad`)
                if k.avx2 && want.len() <= v.len() + 64 {
                    assert_eq!(got.capacity(), v.len() + 64, "len {len} {k:?}");
                }
            }
        }
    }

    /// `room!`'s two branches under Miri with AVX2 on (`-Ctarget-feature=+avx2,+bmi1`):
    /// expanding blocks that grow the buffer mid-loop, and blocks that fit and so finish in
    /// the scalar loop, each from a fresh buffer and onto a non-empty one
    #[test]
    fn miri_unrle_grow_and_scalar_finish() {
        let lits = |len: usize| -> Vec<u8> { (0..len).map(|i| b'a' + (i % 7) as u8).collect() };
        let mut cases = Vec::new();
        for extra in [0u8, 1, 2, 255] {
            // runs every 9 bytes: grows past `n + 64` when `extra >= 2`
            let mut v = Vec::new();
            while v.len() < 700 {
                v.extend(lits(4));
                v.extend([b'#'; 4]);
                v.push(extra);
            }
            cases.push(v);
        }
        cases.push(lits(700)); // literals only: fits, finishes in the scalar loop
        for v in &cases {
            let mut want = Vec::new();
            unrle_scalar(v, &mut want, 0).unwrap();
            for k in kernels() {
                for prefix in [&b""[..], b"prefix"] {
                    let mut got = prefix.to_vec();
                    unrle(v, &mut got, k).unwrap();
                    assert!(got[..prefix.len()] == *prefix && got[prefix.len()..] == want[..]);
                }
            }
        }
    }
}
