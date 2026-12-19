//! Research (`split-flatq`): zero-branch AVX2 flat per-byte rank queues (`FlatQ16`) laid out
//! directly inside the front of the block's output buffer `out[..used_bytes]`, paired with
//! contiguous AVX2 forward wiring (`wire_fwd_flatq_u16`).
//!
//! Because `runs::split16` already classified maximal runs at `LIMIT = 16`, separated thick strips,
//! handled `orig_ptr`, and accumulated exact `thin_cnt[256]`, `FlatQ16` allocates each active byte
//! `a` an exact contiguous slice `thin_cnt[a] + 16` `u16` slots (`230.7 KiB` mean across the 233
//! Open Wikidata blocks, fitting inside a `256 KiB` L2 on `185/233` blocks vs `1/233` for
//! `OutQ16`'s `346.0 KiB`), leaving `out[used_bytes..]` as a larger dead tail for
//! `induced_out_scratch_flat`.

use super::{interval_rle, Band, LIMIT};
use crate::runs::split16::SplitRuns;

const EPOCH: u32 = 1 << 16;
/// Up to 16 epochs covers `m <= 1_048_576 > 900_000` with zero heap allocation.
const MAX_EPOCHS: usize = 16;

/// Flat contiguous per-byte `u16` queue layout inside `out[..used_bytes]`.
pub(super) struct FlatQ16 {
    /// Start index (in `u16` ranks; byte offset is `2 * bases[a]`) of byte `a`'s contiguous slice.
    bases: [u32; 256],
    /// Epoch boundary rank positions (`u16` index into `out`) snapshotted every `65,536` retained
    /// rows (`<= 3` epochs on every Wikidata Open block).
    ep_pos: [[u32; MAX_EPOCHS]; 256],
    /// Number of 64k epoch crossings recorded in the current block.
    ep_count: usize,
    /// 64B-aligned byte offset in `out` past every active `FlatQ16` slot (`out[used_bytes..]` is
    /// dead tail available to `induced_out_scratch_flat`).
    pub(super) used_bytes: usize,
}

impl Default for FlatQ16 {
    fn default() -> Self {
        Self {
            bases: [0; 256],
            ep_pos: [[u32::MAX; MAX_EPOCHS]; 256],
            ep_count: 0,
            used_bytes: 0,
        }
    }
}

/// Zero-branch AVX2 Pass 1 over `sr.thin_runs` into `out[..fq.used_bytes]`.
///
/// Returns `false` if `out` is too short to hold the contiguous `FlatQ16` layout (can happen only
/// on tiny `< 8 KiB` blocks where `2 * (m + 16 * active_bytes) > n + 16`), in which case the
/// caller falls back cleanly to the shipped `OutQ16` path.
///
/// # Safety (B5)
/// - Caller verified AVX2 (`k.avx2`).
/// - For every byte `a` with `sr.thin_cnt[a] > 0`, we reserve `sr.thin_cnt[a] + 16` `u16` slots
///   starting at `bases[a]`, and verify `used_bytes <= out.len()` before any write.
/// - Every record in `sr.thin_runs` was emitted by `runs::split16` with `1 <= w <= LIMIT = 16`
///   and per-byte widths summing identically to `sr.thin_cnt[a]`. Therefore at every store for
///   byte `a`, `bases[a] <= cur[a] < bases[a] + sr.thin_cnt[a]`, so the 32-byte (16-`u16`) store
///   writes `u16` slots `[cur[a], cur[a] + 16)` which lie strictly inside
///   `[bases[a], bases[a] + sr.thin_cnt[a] + 16) <= [0, acc)` and `2 * acc <= used_bytes <= out.len()`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub(super) unsafe fn pass1_branchless_u16_avx2(
    sr: &SplitRuns,
    out: &mut [u8],
    fq: &mut FlatQ16,
) -> bool {
    use std::arch::x86_64 as arch;

    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for ((base, c), &tc) in fq
        .bases
        .iter_mut()
        .zip(cur.iter_mut())
        .zip(sr.thin_cnt.iter())
    {
        *base = acc;
        *c = acc;
        if tc > 0 {
            acc += tc + 16;
        }
    }
    let used_bytes = ((acc as usize).saturating_mul(2) + 63) & !63;
    if used_bytes > out.len() || (sr.m as usize) > MAX_EPOCHS * (EPOCH as usize) {
        return false;
    }
    fq.used_bytes = used_bytes;
    fq.ep_count = 0;

    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let recs = &sr.thin_runs;
    let total = recs.len();
    let mut i = 0usize;
    let mut m = 0u32;
    let mut next_ep_m = EPOCH;
    let base_ptr = out.as_mut_ptr() as *mut u16;

    while i < total {
        let safe_recs = ((next_ep_m - m) / LIMIT) as usize;
        if safe_recs >= 16 {
            let end_i = (i + safe_recs).min(total);
            while i < end_i {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                let c = *cur.get_unchecked(a);
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, v);
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
                i += 1;
            }
        } else {
            let rec = *recs.get_unchecked(i);
            let w = u32::from(rec & 0xFF);
            let a = usize::from(rec >> 8);
            let c = *cur.get_unchecked(a);
            if m + w <= next_ep_m {
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, v);
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
                if m == next_ep_m {
                    let ec = fq.ep_count;
                    for (ep, &pos) in fq.ep_pos.iter_mut().zip(cur.iter()) {
                        ep[ec] = pos;
                    }
                    fq.ep_count = ec + 1;
                    next_ep_m += EPOCH;
                }
            } else {
                let pre = next_ep_m - m;
                for d in 0..pre {
                    base_ptr
                        .add((c + d) as usize)
                        .write_unaligned((m + d) as u16);
                }
                *cur.get_unchecked_mut(a) = c + pre;
                let ec = fq.ep_count;
                for (ep, &pos) in fq.ep_pos.iter_mut().zip(cur.iter()) {
                    ep[ec] = pos;
                }
                fq.ep_count = ec + 1;
                next_ep_m += EPOCH;
                let post = w - pre;
                for d in 0..post {
                    base_ptr
                        .add((c + pre + d) as usize)
                        .write_unaligned((m + pre + d) as u16);
                }
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
            }
            i += 1;
        }
    }
    debug_assert_eq!(m, sr.m);
    true
}

/// Overlapping `8/4/2/1` AVX2 `u16 -> u32 | hi` fill for contiguous `FlatQ16` slices.
///
/// # Safety (B5)
/// - Caller verified AVX2 (`k.avx2`) and `src_bytes.len() == 2 * dst.len()`.
/// - All loads/stores stay strictly within `src_bytes` and `dst`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn fill_fwd_u16_avx2(dst: &mut [u32], src_bytes: &[u8], hi: u32) {
    use std::arch::x86_64::*;
    let n = dst.len();
    debug_assert_eq!(src_bytes.len(), n * 2);
    let dp = dst.as_mut_ptr();
    let sp = src_bytes.as_ptr() as *const u16;
    if n >= 8 {
        let vhi = _mm256_set1_epi32(hi as i32);
        let mut i = 0usize;
        let limit = n - 8;
        while i < limit {
            let v16 = _mm_loadu_si128(sp.add(i) as *const __m128i);
            let v32 = _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi);
            _mm256_storeu_si256(dp.add(i) as *mut __m256i, v32);
            i += 8;
        }
        let v16 = _mm_loadu_si128(sp.add(limit) as *const __m128i);
        let v32 = _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi);
        _mm256_storeu_si256(dp.add(limit) as *mut __m256i, v32);
    } else if n >= 4 {
        let vhi = _mm_set1_epi32(hi as i32);
        let v0 = _mm_or_si128(
            _mm_cvtepu16_epi32(_mm_loadl_epi64(sp as *const __m128i)),
            vhi,
        );
        _mm_storeu_si128(dp as *mut __m128i, v0);
        let tail = n - 4;
        let v1 = _mm_or_si128(
            _mm_cvtepu16_epi32(_mm_loadl_epi64(sp.add(tail) as *const __m128i)),
            vhi,
        );
        _mm_storeu_si128(dp.add(tail) as *mut __m128i, v1);
    } else {
        for i in 0..n {
            *dp.add(i) = hi | u32::from(sp.add(i).read_unaligned());
        }
    }
}

/// Outlined contiguous forward wiring from `FlatQ16` inside `out[..fq.used_bytes]`:
/// zero chunk lists, zero chunk-end checks, and at most `<= 3` epoch advances on Wikidata.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn wire_fwd_flatq_u16_avx2(
    out: &[u8],
    fq: &FlatQ16,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
    rle_meta: &mut interval_rle::RleMeta,
) {
    let collect_aa = rle_meta.enabled && rle_meta.valid && !wide;
    let mask = (1u32 << bits) - 1;
    let ep_n = fq.ep_count;
    let mut k = 0u32;
    for a in 0..256 {
        if collect_aa {
            rle_meta.aa_band_starts[a] = rle_meta.aa_bands.len() as u32;
        }
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut q = fq.bases[a] as usize;
        let mut ep_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_ep = if ep_i < ep_n {
            fq.ep_pos[a][ep_i] as usize
        } else {
            usize::MAX
        };
        let lo1 = rle_meta.ret_start[a];
        let hi1 = rle_meta.ret_start[a + 1];
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            if q + span <= next_ep {
                fill_fwd_u16_avx2(
                    &mut edges[dst..dst + span],
                    &out[2 * q..2 * (q + span)],
                    pack | ep_hi,
                );
                q += span;
            } else {
                let mut rem = span;
                let mut d = dst;
                while rem > 0 {
                    while q >= next_ep {
                        ep_i += 1;
                        ep_hi = (ep_i as u32) << 16;
                        next_ep = if ep_i < ep_n {
                            fq.ep_pos[a][ep_i] as usize
                        } else {
                            usize::MAX
                        };
                    }
                    let take = rem.min(next_ep - q);
                    fill_fwd_u16_avx2(
                        &mut edges[d..d + take],
                        &out[2 * q..2 * (q + take)],
                        pack | ep_hi,
                    );
                    q += take;
                    d += take;
                    rem -= take;
                }
            }
            if collect_aa && lo1 < hi1 {
                let y_first = edges[dst] & mask;
                let y_last = edges[dst + span - 1] & mask;
                if y_last >= lo1 && y_first < hi1 {
                    rle_meta.aa_bands.push(interval_rle::AaBand {
                        dst: dst as u32,
                        span: span as u32,
                        y_first,
                        y_last,
                    });
                }
            }
            k = bend;
        }
    }
    if collect_aa {
        rle_meta.aa_band_starts[256] = rle_meta.aa_bands.len() as u32;
    }
}

/// Safe fallback bidirectional XOR wiring from `FlatQ16` (used only when `!lanes::fits && m >= 65536`).
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn wire_xor_flatq_u16(
    out: &[u8],
    fq: &FlatQ16,
    bands: &[Band],
    cursors: &[usize; 256],
    m: usize,
    mark: u32,
    mark_byte: u8,
    bits: u32,
    edges: &mut [u32],
) -> u32 {
    edges[..m].fill(0);
    let ep_n = fq.ep_count;
    let mut predecessor = mark;
    let mut k = 0u32;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut q = fq.bases[a] as usize;
        let mut ep_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_ep = if ep_i < ep_n {
            fq.ep_pos[a][ep_i] as usize
        } else {
            usize::MAX
        };
        let is_mark_byte = a == usize::from(mark_byte);
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let pack = b.code() << bits;
            for offset in 0..span {
                while q >= next_ep {
                    ep_i += 1;
                    ep_hi = (ep_i as u32) << 16;
                    next_ep = if ep_i < ep_n {
                        fq.ep_pos[a][ep_i] as usize
                    } else {
                        usize::MAX
                    };
                }
                let lo = u16::from_le_bytes([out[2 * q], out[2 * q + 1]]);
                let y = ep_hi | u32::from(lo);
                let x = (dst + offset) as u32;
                edges[x as usize] ^= pack | y;
                edges[y as usize] ^= x;
                if is_mark_byte && y == mark {
                    predecessor = x;
                }
                q += 1;
            }
            k = bend;
        }
    }
    predecessor
}
