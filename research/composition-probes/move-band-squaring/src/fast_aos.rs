//! Fast AoS move-structure band squaring (`V4`/`V5` rescue engine, `#![forbid(unsafe_code)]`):
//! - Direct 16-byte `PackedBand` AoS from `M_1` through `M_8` (1 cache line per band)
//! - `square_aos`: zero `tmp_band`/`tmp_off`, zero `fill_starts`, `hi - lo == 1` zero-load bypass
//! - `balance_aos_1pass`: single-pass `d`-split with `hi - lo == 1` bypass (eliminating passes 2..15)
//! - `emit_aos_fast`: zero `pack_aos8`, zero `fill_starts`, 1-load-per-step register-carried `entry`

use crate::emit::{AnchorPlan, EmitScratch};
use crate::move_table::{MoveError, PackedBand8, FLAG_SENTINEL};

const MASK_20: u64 = (1u64 << 20) - 1;
const SLAB_BYTES: usize = 16384;

#[inline(always)]
fn pack_meta(db: u32, doff: u32, len: u32) -> u64 {
    (db as u64) | ((doff as u64) << 20) | ((len as u64) << 40)
}

#[inline(always)]
fn band_db(meta: u64) -> usize {
    (meta & MASK_20) as usize
}

#[inline(always)]
fn band_doff(meta: u64) -> u32 {
    ((meta >> 20) & MASK_20) as u32
}

#[inline(always)]
fn band_len(meta: u64) -> u32 {
    ((meta >> 40) & MASK_20) as u32
}

/// 32-byte AoS band for `k = 16` (`u128` inline word + packed meta in 1 cache line).
#[derive(Debug, Clone, Copy, Default)]
#[repr(C)]
pub struct PackedBand16 {
    pub meta: u64,
    pub _pad: u64,
    pub word: u128,
}

/// Reusable scratch for fast AoS pipeline.
#[derive(Debug, Default)]
pub struct FastAosScratch {
    pub ping: Vec<PackedBand8>,
    pub pong: Vec<PackedBand8>,
    pub b16: Vec<PackedBand16>,
    pub b16_tmp: Vec<PackedBand16>,
    pub split_start: Vec<u32>,
    pub run_bytes: Vec<u8>,
    pub run_lens: Vec<u32>,
    pub run_starts: Vec<u32>,
    pub starts_tmp: Vec<u32>,
    pub slabs_u64: Vec<u64>,
    pub used_slabs_u64: usize,
    pub peak_bytes: usize,
}

impl FastAosScratch {
    pub fn record_peak(&mut self) {
        let cur = self.ping.capacity() * 16
            + self.pong.capacity() * 16
            + self.b16.capacity() * 32
            + self.b16_tmp.capacity() * 32
            + self.split_start.capacity() * 4
            + self.run_bytes.capacity()
            + self.run_lens.capacity() * 4
            + self.run_starts.capacity() * 4
            + self.starts_tmp.capacity() * 4
            + self.slabs_u64.capacity() * 8;
        if cur > self.peak_bytes {
            self.peak_bytes = cur;
        }
    }
}

/// Configuration for fast AoS arms.
#[derive(Debug, Clone, Copy)]
pub struct FastAosConfig {
    /// Step width `k` in `{2, 4, 8, 16}`.
    pub k: usize,
    /// `d` for 1-pass final balancing (`0` = skip balancing; `>= 2` = 1-pass split at `>= 2*d`).
    pub d_1pass: usize,
    /// Number of parallel walk lanes (`4`, `8`, or `16`).
    pub lanes: usize,
    /// Number of sampled anchors (`16` or `32`).
    pub anchors: usize,
}

/// Build `M_1` directly into `scratch.ping` (`Vec<PackedBand8>`) from `Runs::records()` in O(r),
/// and simultaneously plan `AnchorPlan` using `run_starts`.
pub fn build_m1_aos_from_records(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    cfg: FastAosConfig,
    scratch: &mut FastAosScratch,
    plan: &mut AnchorPlan,
) -> Result<(), MoveError> {
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    if (orig_ptr as usize) >= n {
        return Err(MoveError::OrigPtrOutOfRange { orig_ptr, n });
    }
    if n >= (1 << 20) {
        return Err(MoveError::TooManyBands(n));
    }

    scratch.run_bytes.clear();
    scratch.run_lens.clear();
    scratch.run_starts.clear();
    let mut counts = [0u32; 256];
    let mut pos = 0u32;

    for &rec in records {
        let len = (rec & 0xFF) as u32;
        if len == 0 {
            return Err(MoveError::InvalidRunRecord(rec));
        }
        let byte = (rec >> 8) as u8;
        counts[byte as usize] += len;
        if let Some(&prev_b) = scratch.run_bytes.last() {
            if prev_b == byte {
                *scratch.run_lens.last_mut().unwrap() += len;
                pos += len;
                continue;
            }
        }
        scratch.run_bytes.push(byte);
        scratch.run_lens.push(len);
        scratch.run_starts.push(pos);
        pos += len;
    }
    if pos as usize != n {
        return Err(MoveError::RunLengthMismatch {
            expected: n,
            got: pos as usize,
        });
    }
    let r = scratch.run_bytes.len();
    scratch.run_starts.push(pos);

    finish_m1_aos(&counts, n, r, orig_ptr, cfg, scratch, plan)
}

/// Same from raw last-column slice `ll` (tests & dense blocks).
pub fn build_m1_aos_from_l(
    ll: &[u8],
    orig_ptr: u32,
    cfg: FastAosConfig,
    scratch: &mut FastAosScratch,
    plan: &mut AnchorPlan,
) -> Result<(), MoveError> {
    let n = ll.len();
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    if (orig_ptr as usize) >= n {
        return Err(MoveError::OrigPtrOutOfRange { orig_ptr, n });
    }
    if n >= (1 << 20) {
        return Err(MoveError::TooManyBands(n));
    }
    scratch.run_bytes.clear();
    scratch.run_lens.clear();
    scratch.run_starts.clear();
    let mut counts = [0u32; 256];
    let mut i = 0usize;
    while i < n {
        let c = ll[i];
        let start = i;
        i += 1;
        while i < n && ll[i] == c {
            i += 1;
        }
        let len = (i - start) as u32;
        counts[c as usize] += len;
        scratch.run_bytes.push(c);
        scratch.run_lens.push(len);
        scratch.run_starts.push(start as u32);
    }
    let r = scratch.run_bytes.len();
    scratch.run_starts.push(n as u32);

    finish_m1_aos(&counts, n, r, orig_ptr, cfg, scratch, plan)
}

fn finish_m1_aos(
    counts: &[u32; 256],
    n: usize,
    r: usize,
    orig_ptr: u32,
    cfg: FastAosConfig,
    scratch: &mut FastAosScratch,
    plan: &mut AnchorPlan,
) -> Result<(), MoveError> {
    let mut f_cur = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        f_cur[c] = acc;
        acc += counts[c];
    }

    let mut j_cur = [0u32; 256];
    let mut run_idx = 0usize;
    for c in 0..256 {
        if counts[c] == 0 {
            continue;
        }
        let target = f_cur[c];
        while run_idx + 1 < r && scratch.run_starts[run_idx + 1] <= target {
            run_idx += 1;
        }
        j_cur[c] = run_idx as u32;
    }

    scratch.ping.clear();
    scratch.ping.reserve(r);
    for i in 0..r {
        let c = scratch.run_bytes[i] as usize;
        let len = scratch.run_lens[i];
        let q = f_cur[c];
        f_cur[c] = q + len;

        let mut j = j_cur[c] as usize;
        while scratch.run_starts[j + 1] <= q {
            j += 1;
        }
        j_cur[c] = j as u32;
        let off = q - scratch.run_starts[j];
        scratch.ping.push(PackedBand8 {
            meta: pack_meta(j as u32, off, len),
            word: c as u64,
        });
    }

    // Plan anchors directly on M_1 AoS using run_starts.
    plan_anchors_aos(&scratch.ping, &scratch.run_starts, n, orig_ptr, cfg.k, cfg.anchors, plan);
    Ok(())
}

#[inline]
fn step_m1_aos(m1: &[PackedBand8], starts: &[u32], mut b: usize, mut off: u32) -> (usize, u32, u32) {
    let meta = m1[b].meta;
    b = band_db(meta);
    off += band_doff(meta);
    loop {
        let l = band_len(m1[b].meta);
        if off < l {
            break;
        }
        off -= l;
        b += 1;
    }
    (b, off, starts[b] + off)
}

fn plan_anchors_aos(
    m1: &[PackedBand8],
    starts: &[u32],
    n: usize,
    orig_ptr: u32,
    k: usize,
    max_anchors: usize,
    plan: &mut AnchorPlan,
) {
    plan.k = k;
    plan.short_cycle_bytes.clear();
    plan.anchor_pos.clear();
    plan.tagged_pos.clear();

    let locate = |pos: u32| -> (usize, u32) {
        let idx = starts.partition_point(|&s| s <= pos) - 1;
        (idx, pos - starts[idx])
    };

    let (mut b, mut off) = locate(orig_ptr);
    let mut win = Vec::with_capacity(k);
    let mut rev_bytes = Vec::with_capacity(k);
    let mut cur_pos = orig_ptr;
    for phase in 0..k {
        if phase > 0 && cur_pos == orig_ptr {
            rev_bytes.reverse();
            plan.short_cycle_bytes = rev_bytes;
            return;
        }
        rev_bytes.push((m1[b].word & 0xFF) as u8);
        win.push((cur_pos, 0u16, phase as u8));
        if phase + 1 < k {
            let (nb, noff, npos) = step_m1_aos(m1, starts, b, off);
            b = nb;
            off = noff;
            cur_pos = npos;
        }
    }
    plan.anchor_pos.push(orig_ptr);
    plan.tagged_pos.extend_from_slice(&win);

    if max_anchors <= 1 || n < 4 * k * max_anchors.max(2) {
        return;
    }

    let mut used_positions: Vec<u32> = plan.tagged_pos.iter().map(|&(p, _, _)| p).collect();
    used_positions.sort_unstable();

    let step = ((n as u64).wrapping_mul(0x9E37_79B9) >> 32).max(1) as usize;
    let mut cand = ((orig_ptr as usize) + n / max_anchors.max(1)) % n;

    let mut attempts = 0usize;
    let max_attempts = max_anchors * 3;
    while plan.anchor_pos.len() < max_anchors && attempts < max_attempts {
        attempts += 1;
        let start_pos = cand as u32;
        cand = (cand + step.max(n / max_anchors).max(1)) % n;
        if used_positions.binary_search(&start_pos).is_ok() {
            continue;
        }

        win.clear();
        let (mut cb, mut coff) = locate(start_pos);
        let mut cpos = start_pos;
        let mut ok = true;
        let aid = plan.anchor_pos.len() as u16;
        for phase in 0..k {
            if used_positions.binary_search(&cpos).is_ok()
                || win.iter().any(|&(wp, _, _)| wp == cpos)
            {
                ok = false;
                break;
            }
            win.push((cpos, aid, phase as u8));
            if phase + 1 < k {
                let (nb, noff, npos) = step_m1_aos(m1, starts, cb, coff);
                cb = nb;
                coff = noff;
                cpos = npos;
            }
        }
        if ok {
            plan.anchor_pos.push(start_pos);
            for &(p, a, ph) in &win {
                plan.tagged_pos.push((p, a, ph));
                let ins = used_positions.partition_point(|&x| x < p);
                used_positions.insert(ins, p);
            }
        }
    }
}

/// Fast AoS band squaring `M_k -> M_{2k}` (`k in {1, 2, 4}`):
/// - 1 cache-line load per `src[j]` in Phase A
/// - Resolves `off > 0` in Phase A (using lazy `starts_tmp` only if `steps >= 4`)
/// - Stores `(tb, toff, take)` directly in `dst[u].meta` (zero `tmp_band`/`tmp_off`)
/// - Phase B skips `dst[lo]` completely on the >75% of bands where `hi - lo == 1`!
pub fn square_aos_64(
    src: &[PackedBand8],
    k: usize,
    dst: &mut Vec<PackedBand8>,
    split_start: &mut Vec<u32>,
    starts_tmp: &mut Vec<u32>,
) -> Result<(), MoveError> {
    let shift = 8 * k;
    let b_cnt = src.len();
    dst.clear();
    dst.reserve(b_cnt + b_cnt / 2 + 16);
    split_start.clear();
    split_start.reserve(b_cnt + 1);
    starts_tmp.clear();
    let mut src_starts_built = false;

    for i in 0..b_cnt {
        split_start.push(dst.len() as u32);
        let ei = src[i];
        let wi_shifted = ei.word << shift;
        let mut rem = band_len(ei.meta);
        let mut j = band_db(ei.meta);
        let off = band_doff(ei.meta);

        // First sub-band (may have off > 0).
        {
            let ej = src[j];
            let len_j = band_len(ej.meta);
            let avail = len_j - off;
            let take = rem.min(avail);
            let mut tb = band_db(ej.meta);
            let mut toff = band_doff(ej.meta) + off;
            if off > 0 {
                let mut steps = 0usize;
                let mut l_tb = band_len(src[tb].meta);
                while toff >= l_tb && steps < 4 {
                    toff -= l_tb;
                    tb += 1;
                    steps += 1;
                    l_tb = band_len(src[tb].meta);
                }
                if toff >= l_tb {
                    if !src_starts_built {
                        starts_tmp.clear();
                        starts_tmp.reserve(b_cnt + 1);
                        let mut a = 0u32;
                        for e in src {
                            starts_tmp.push(a);
                            a += band_len(e.meta);
                        }
                        starts_tmp.push(a);
                        src_starts_built = true;
                    }
                    let target = starts_tmp[tb] + toff;
                    let idx = starts_tmp.partition_point(|&s| s <= target) - 1;
                    tb = idx;
                    toff = target - starts_tmp[idx];
                }
            }
            dst.push(PackedBand8 {
                meta: pack_meta(tb as u32, toff, take),
                word: wi_shifted | ej.word,
            });
            rem -= take;
            j += 1;
        }

        // Remaining sub-bands ALWAYS have off == 0 -> toff < len[tb] guaranteed!
        while rem > 0 {
            let ej = src[j];
            let len_j = band_len(ej.meta);
            let take = rem.min(len_j);
            let tb = band_db(ej.meta) as u32;
            let toff = band_doff(ej.meta);
            dst.push(PackedBand8 {
                meta: pack_meta(tb, toff, take),
                word: wi_shifted | ej.word,
            });
            rem -= take;
            j += 1;
        }
    }
    split_start.push(dst.len() as u32);
    let out_b = dst.len();
    if out_b >= (1 << 20) {
        return Err(MoveError::TooManyBands(out_b));
    }

    // Phase B: Remap (tb, toff) via split_start.
    // On >75% of bands, `hi - lo == 1` -> zero load from `dst[lo]`!
    let mut dst_starts_built = false;
    for u in 0..out_b {
        let meta = dst[u].meta;
        let tb = band_db(meta);
        let lo = split_start[tb] as usize;
        let hi = split_start[tb + 1] as usize;
        let len_u = band_len(meta);
        let mut off = band_doff(meta);
        if hi - lo == 1 {
            dst[u].meta = pack_meta(lo as u32, off, len_u);
        } else if hi - lo <= 8 {
            let mut cur = lo;
            loop {
                let cl = band_len(dst[cur].meta);
                if off < cl {
                    break;
                }
                off -= cl;
                cur += 1;
            }
            dst[u].meta = pack_meta(cur as u32, off, len_u);
        } else {
            if !dst_starts_built {
                starts_tmp.clear();
                starts_tmp.reserve(out_b + 1);
                let mut a = 0u32;
                for e in dst.iter() {
                    starts_tmp.push(a);
                    a += band_len(e.meta);
                }
                starts_tmp.push(a);
                dst_starts_built = true;
            }
            let target = starts_tmp[lo] + off;
            let rel = starts_tmp[lo..hi].partition_point(|&s| s <= target) - 1;
            let cur = lo + rel;
            off = target - starts_tmp[cur];
            dst[u].meta = pack_meta(cur as u32, off, len_u);
        }
    }
    Ok(())
}

/// Fast AoS squaring `M_8 -> M_{16}` (`PackedBand8` -> `PackedBand16`).
pub fn square_aos_8_to_16(
    src: &[PackedBand8],
    dst: &mut Vec<PackedBand16>,
    split_start: &mut Vec<u32>,
    starts_tmp: &mut Vec<u32>,
) -> Result<(), MoveError> {
    let b_cnt = src.len();
    dst.clear();
    dst.reserve(b_cnt + b_cnt / 2 + 16);
    split_start.clear();
    split_start.reserve(b_cnt + 1);
    starts_tmp.clear();
    let mut src_starts_built = false;

    for i in 0..b_cnt {
        split_start.push(dst.len() as u32);
        let ei = src[i];
        let wi_shifted = (ei.word as u128) << 64;
        let mut rem = band_len(ei.meta);
        let mut j = band_db(ei.meta);
        let off = band_doff(ei.meta);

        {
            let ej = src[j];
            let len_j = band_len(ej.meta);
            let avail = len_j - off;
            let take = rem.min(avail);
            let mut tb = band_db(ej.meta);
            let mut toff = band_doff(ej.meta) + off;
            if off > 0 {
                let mut steps = 0usize;
                let mut l_tb = band_len(src[tb].meta);
                while toff >= l_tb && steps < 4 {
                    toff -= l_tb;
                    tb += 1;
                    steps += 1;
                    l_tb = band_len(src[tb].meta);
                }
                if toff >= l_tb {
                    if !src_starts_built {
                        starts_tmp.clear();
                        starts_tmp.reserve(b_cnt + 1);
                        let mut a = 0u32;
                        for e in src {
                            starts_tmp.push(a);
                            a += band_len(e.meta);
                        }
                        starts_tmp.push(a);
                        src_starts_built = true;
                    }
                    let target = starts_tmp[tb] + toff;
                    let idx = starts_tmp.partition_point(|&s| s <= target) - 1;
                    tb = idx;
                    toff = target - starts_tmp[idx];
                }
            }
            dst.push(PackedBand16 {
                meta: pack_meta(tb as u32, toff, take),
                _pad: 0,
                word: wi_shifted | (ej.word as u128),
            });
            rem -= take;
            j += 1;
        }

        while rem > 0 {
            let ej = src[j];
            let len_j = band_len(ej.meta);
            let take = rem.min(len_j);
            let tb = band_db(ej.meta) as u32;
            let toff = band_doff(ej.meta);
            dst.push(PackedBand16 {
                meta: pack_meta(tb, toff, take),
                _pad: 0,
                word: wi_shifted | (ej.word as u128),
            });
            rem -= take;
            j += 1;
        }
    }
    split_start.push(dst.len() as u32);
    let out_b = dst.len();
    if out_b >= (1 << 20) {
        return Err(MoveError::TooManyBands(out_b));
    }

    let mut dst_starts_built = false;
    for u in 0..out_b {
        let meta = dst[u].meta;
        let tb = band_db(meta);
        let lo = split_start[tb] as usize;
        let hi = split_start[tb + 1] as usize;
        let len_u = band_len(meta);
        let mut off = band_doff(meta);
        if hi - lo == 1 {
            dst[u].meta = pack_meta(lo as u32, off, len_u);
        } else if hi - lo <= 8 {
            let mut cur = lo;
            loop {
                let cl = band_len(dst[cur].meta);
                if off < cl {
                    break;
                }
                off -= cl;
                cur += 1;
            }
            dst[u].meta = pack_meta(cur as u32, off, len_u);
        } else {
            if !dst_starts_built {
                starts_tmp.clear();
                starts_tmp.reserve(out_b + 1);
                let mut a = 0u32;
                for e in dst.iter() {
                    starts_tmp.push(a);
                    a += band_len(e.meta);
                }
                starts_tmp.push(a);
                dst_starts_built = true;
            }
            let target = starts_tmp[lo] + off;
            let rel = starts_tmp[lo..hi].partition_point(|&s| s <= target) - 1;
            let cur = lo + rel;
            off = target - starts_tmp[cur];
            dst[u].meta = pack_meta(cur as u32, off, len_u);
        }
    }
    Ok(())
}

/// Single-pass `d`-split on `PackedBand8` (`max_passes = 1`, eliminating passes 2..15).
/// Exact bijection preserved; >98% of bands hit the `hi - lo == 1` zero-load remap bypass.
pub fn balance_aos_1pass(
    src: &mut Vec<PackedBand8>,
    dst: &mut Vec<PackedBand8>,
    split_start: &mut Vec<u32>,
    starts_tmp: &mut Vec<u32>,
    d: usize,
) -> Result<(), MoveError> {
    if d < 2 || src.len() <= 2 * d {
        return Ok(());
    }
    let threshold = 2 * d;
    let b_cnt = src.len();
    dst.clear();
    dst.reserve(b_cnt + b_cnt / 4);
    split_start.clear();
    split_start.reserve(b_cnt + 1);

    let mut any_split = false;
    for i in 0..b_cnt {
        split_start.push(dst.len() as u32);
        let ei = src[i];
        let len = band_len(ei.meta);
        let db0 = band_db(ei.meta);
        let doff0 = band_doff(ei.meta);

        // Quick 1-load check for the ~90% of bands whose span == 0!
        let l0 = band_len(src[db0].meta);
        if doff0 + len <= l0 {
            dst.push(ei);
            continue;
        }

        let mut b = db0;
        let mut rem = doff0 + len;
        let mut span = 0usize;
        while rem > band_len(src[b].meta) {
            rem -= band_len(src[b].meta);
            b += 1;
            span += 1;
            if span >= threshold {
                break;
            }
        }
        if span < threshold {
            dst.push(ei);
        } else {
            any_split = true;
            let mut cur_b = db0;
            let mut cur_off = doff0;
            let mut cur_rem = len;
            loop {
                let mut tb = cur_b;
                let mut trem = cur_off + cur_rem;
                let mut tspan = 0usize;
                while trem > band_len(src[tb].meta) {
                    trem -= band_len(src[tb].meta);
                    tb += 1;
                    tspan += 1;
                    if tspan >= threshold {
                        break;
                    }
                }
                if tspan < threshold {
                    dst.push(PackedBand8 {
                        meta: pack_meta(cur_b as u32, cur_off, cur_rem),
                        word: ei.word,
                    });
                    break;
                }
                let mut piece_len = band_len(src[cur_b].meta) - cur_off;
                for step in 1..d {
                    piece_len += band_len(src[cur_b + step].meta);
                }
                dst.push(PackedBand8 {
                    meta: pack_meta(cur_b as u32, cur_off, piece_len),
                    word: ei.word,
                });
                cur_b += d;
                cur_off = 0;
                cur_rem -= piece_len;
            }
        }
    }
    split_start.push(dst.len() as u32);
    if !any_split {
        return Ok(());
    }
    let out_b = dst.len();
    if out_b >= (1 << 20) {
        return Err(MoveError::TooManyBands(out_b));
    }

    let mut dst_starts_built = false;
    for u in 0..out_b {
        let meta = dst[u].meta;
        let old_b = band_db(meta);
        let lo = split_start[old_b] as usize;
        let hi = split_start[old_b + 1] as usize;
        let len_u = band_len(meta);
        let mut off = band_doff(meta);
        if hi - lo == 1 {
            dst[u].meta = pack_meta(lo as u32, off, len_u);
        } else if hi - lo <= 8 {
            let mut cur = lo;
            loop {
                let cl = band_len(dst[cur].meta);
                if off < cl {
                    break;
                }
                off -= cl;
                cur += 1;
            }
            dst[u].meta = pack_meta(cur as u32, off, len_u);
        } else {
            if !dst_starts_built {
                starts_tmp.clear();
                starts_tmp.reserve(out_b + 1);
                let mut a = 0u32;
                for e in dst.iter() {
                    starts_tmp.push(a);
                    a += band_len(e.meta);
                }
                starts_tmp.push(a);
                dst_starts_built = true;
            }
            let target = starts_tmp[lo] + off;
            let rel = starts_tmp[lo..hi].partition_point(|&s| s <= target) - 1;
            let cur = lo + rel;
            off = target - starts_tmp[cur];
            dst[u].meta = pack_meta(cur as u32, off, len_u);
        }
    }
    std::mem::swap(src, dst);
    Ok(())
}

/// Single-pass `d`-split on `PackedBand16`.
pub fn balance_aos16_1pass(
    src: &mut Vec<PackedBand16>,
    dst: &mut Vec<PackedBand16>,
    split_start: &mut Vec<u32>,
    starts_tmp: &mut Vec<u32>,
    d: usize,
) -> Result<(), MoveError> {
    if d < 2 || src.len() <= 2 * d {
        return Ok(());
    }
    let threshold = 2 * d;
    let b_cnt = src.len();
    dst.clear();
    dst.reserve(b_cnt + b_cnt / 4);
    split_start.clear();
    split_start.reserve(b_cnt + 1);

    let mut any_split = false;
    for i in 0..b_cnt {
        split_start.push(dst.len() as u32);
        let ei = src[i];
        let len = band_len(ei.meta);
        let db0 = band_db(ei.meta);
        let doff0 = band_doff(ei.meta);

        let l0 = band_len(src[db0].meta);
        if doff0 + len <= l0 {
            dst.push(ei);
            continue;
        }
        let mut b = db0;
        let mut rem = doff0 + len;
        let mut span = 0usize;
        while rem > band_len(src[b].meta) {
            rem -= band_len(src[b].meta);
            b += 1;
            span += 1;
            if span >= threshold {
                break;
            }
        }
        if span < threshold {
            dst.push(ei);
        } else {
            any_split = true;
            let mut cur_b = db0;
            let mut cur_off = doff0;
            let mut cur_rem = len;
            loop {
                let mut tb = cur_b;
                let mut trem = cur_off + cur_rem;
                let mut tspan = 0usize;
                while trem > band_len(src[tb].meta) {
                    trem -= band_len(src[tb].meta);
                    tb += 1;
                    tspan += 1;
                    if tspan >= threshold {
                        break;
                    }
                }
                if tspan < threshold {
                    dst.push(PackedBand16 {
                        meta: pack_meta(cur_b as u32, cur_off, cur_rem),
                        _pad: 0,
                        word: ei.word,
                    });
                    break;
                }
                let mut piece_len = band_len(src[cur_b].meta) - cur_off;
                for step in 1..d {
                    piece_len += band_len(src[cur_b + step].meta);
                }
                dst.push(PackedBand16 {
                    meta: pack_meta(cur_b as u32, cur_off, piece_len),
                    _pad: 0,
                    word: ei.word,
                });
                cur_b += d;
                cur_off = 0;
                cur_rem -= piece_len;
            }
        }
    }
    split_start.push(dst.len() as u32);
    if !any_split {
        return Ok(());
    }
    let out_b = dst.len();
    if out_b >= (1 << 20) {
        return Err(MoveError::TooManyBands(out_b));
    }

    let mut dst_starts_built = false;
    for u in 0..out_b {
        let meta = dst[u].meta;
        let old_b = band_db(meta);
        let lo = split_start[old_b] as usize;
        let hi = split_start[old_b + 1] as usize;
        let len_u = band_len(meta);
        let mut off = band_doff(meta);
        if hi - lo == 1 {
            dst[u].meta = pack_meta(lo as u32, off, len_u);
        } else if hi - lo <= 8 {
            let mut cur = lo;
            loop {
                let cl = band_len(dst[cur].meta);
                if off < cl {
                    break;
                }
                off -= cl;
                cur += 1;
            }
            dst[u].meta = pack_meta(cur as u32, off, len_u);
        } else {
            if !dst_starts_built {
                starts_tmp.clear();
                starts_tmp.reserve(out_b + 1);
                let mut a = 0u32;
                for e in dst.iter() {
                    starts_tmp.push(a);
                    a += band_len(e.meta);
                }
                starts_tmp.push(a);
                dst_starts_built = true;
            }
            let target = starts_tmp[lo] + off;
            let rel = starts_tmp[lo..hi].partition_point(|&s| s <= target) - 1;
            let cur = lo + rel;
            off = target - starts_tmp[cur];
            dst[u].meta = pack_meta(cur as u32, off, len_u);
        }
    }
    std::mem::swap(src, dst);
    Ok(())
}

/// Construct complete fast-AoS table in `scratch.ping` (for `k <= 8`) or `scratch.b16` (`k == 16`).
/// Returns `(persist_bytes, num_bands)`.
pub fn construct_fast_aos_records(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    cfg: FastAosConfig,
    scratch: &mut FastAosScratch,
    plan: &mut AnchorPlan,
) -> Result<(usize, usize), MoveError> {
    build_m1_aos_from_records(records, n, orig_ptr, cfg, scratch, plan)?;
    finish_fast_aos_square(cfg, scratch)
}

pub fn construct_fast_aos_l(
    ll: &[u8],
    orig_ptr: u32,
    cfg: FastAosConfig,
    scratch: &mut FastAosScratch,
    plan: &mut AnchorPlan,
) -> Result<(usize, usize), MoveError> {
    build_m1_aos_from_l(ll, orig_ptr, cfg, scratch, plan)?;
    finish_fast_aos_square(cfg, scratch)
}

fn finish_fast_aos_square(
    cfg: FastAosConfig,
    scratch: &mut FastAosScratch,
) -> Result<(usize, usize), MoveError> {
    let mut cur_k = 1usize;
    let target_64 = cfg.k.min(8);
    while cur_k < target_64 {
        square_aos_64(
            &scratch.ping,
            cur_k,
            &mut scratch.pong,
            &mut scratch.split_start,
            &mut scratch.starts_tmp,
        )?;
        std::mem::swap(&mut scratch.ping, &mut scratch.pong);
        cur_k *= 2;
    }

    if cfg.k <= 8 {
        if cfg.d_1pass >= 2 {
            balance_aos_1pass(
                &mut scratch.ping,
                &mut scratch.pong,
                &mut scratch.split_start,
                &mut scratch.starts_tmp,
                cfg.d_1pass,
            )?;
        }
        scratch.record_peak();
        let nb = scratch.ping.len();
        return Ok((nb * 16, nb));
    }

    square_aos_8_to_16(
        &scratch.ping,
        &mut scratch.b16,
        &mut scratch.split_start,
        &mut scratch.starts_tmp,
    )?;
    if cfg.d_1pass >= 2 {
        balance_aos16_1pass(
            &mut scratch.b16,
            &mut scratch.b16_tmp,
            &mut scratch.split_start,
            &mut scratch.starts_tmp,
            cfg.d_1pass,
        )?;
    }
    scratch.record_peak();
    let nb = scratch.b16.len();
    Ok((nb * 32, nb))
}

#[derive(Clone, Copy)]
struct BandSentinel {
    band: u32,
    off: u32,
    anchor: u16,
    phase: u8,
}

#[inline]
fn lookup_sentinel(sentinels: &[BandSentinel], band: u32, off: u32) -> Option<(u16, u8)> {
    let mut idx = sentinels.partition_point(|s| s.band < band);
    while idx < sentinels.len() && sentinels[idx].band == band {
        if sentinels[idx].off == off {
            return Some((sentinels[idx].anchor, sentinels[idx].phase));
        }
        idx += 1;
    }
    None
}

fn tile_period_forward(period: &[u8], n: usize, out: &mut Vec<u8>) {
    out.resize(n, 0);
    let m = period.len();
    let mut pos = 0usize;
    while pos + m <= n {
        out[pos..pos + m].copy_from_slice(period);
        pos += m;
    }
    if pos < n {
        out[pos..n].copy_from_slice(&period[..n - pos]);
    }
}

/// Locate a sorted list of positions in ONE sequential scan of `bands` (no `starts` allocation!).
fn locate_sorted_aos8(bands: &[PackedBand8], sorted_pos: &[(u32, usize)]) -> Vec<(usize, u32, usize)> {
    let mut out = Vec::with_capacity(sorted_pos.len());
    let mut b = 0usize;
    let mut acc = 0u32;
    for &(pos, idx) in sorted_pos {
        while b + 1 < bands.len() {
            let l = band_len(bands[b].meta);
            if acc + l > pos {
                break;
            }
            acc += l;
            b += 1;
        }
        out.push((b, pos - acc, idx));
    }
    out
}

fn locate_sorted_aos16(bands: &[PackedBand16], sorted_pos: &[(u32, usize)]) -> Vec<(usize, u32, usize)> {
    let mut out = Vec::with_capacity(sorted_pos.len());
    let mut b = 0usize;
    let mut acc = 0u32;
    for &(pos, idx) in sorted_pos {
        while b + 1 < bands.len() {
            let l = band_len(bands[b].meta);
            if acc + l > pos {
                break;
            }
            acc += l;
            b += 1;
        }
        out.push((b, pos - acc, idx));
    }
    out
}

/// Fast 1-load-per-step K-lane emission for `PackedBand8` (`STEP` in `{2, 4, 8}`).
/// Carries `entry: PackedBand8` directly in each Lane register across iterations.
pub fn emit_fast_aos8<const K: usize, const STEP: usize>(
    bands: &mut [PackedBand8],
    n: usize,
    plan: &AnchorPlan,
    emit_s: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    if !plan.short_cycle_bytes.is_empty() {
        tile_period_forward(&plan.short_cycle_bytes, n, out);
        return Ok(());
    }

    // Locate all tagged positions (and anchor starts) in one sequential scan without `starts` Vec.
    let num_anchors = plan.anchor_pos.len();
    let mut queries: Vec<(u32, usize)> = plan
        .tagged_pos
        .iter()
        .enumerate()
        .map(|(i, &(p, _, _))| (p, i))
        .collect();
    queries.sort_unstable_by_key(|&(p, _)| p);
    let located = locate_sorted_aos8(bands, &queries);

    let mut sentinels = Vec::with_capacity(located.len());
    let mut start_coords = vec![(0usize, 0u32); num_anchors];
    for &(b, off, qi) in &located {
        let (_, anchor, phase) = plan.tagged_pos[qi];
        bands[b].meta |= FLAG_SENTINEL;
        sentinels.push(BandSentinel {
            band: b as u32,
            off,
            anchor,
            phase,
        });
        if phase == 0 {
            start_coords[anchor as usize] = (b, off);
        }
    }
    sentinels.sort_unstable_by_key(|s| (s.band, s.off));

    if num_anchors < 2 {
        // Exact 1-lane walk for small blocks.
        let (mut b, mut off) = start_coords[0];
        let mut entry = bands[b];
        out.resize(n, 0);
        let mut pos = n;
        let mut emitted = 0usize;
        let mut hit_phase: Option<u8> = None;
        while pos >= STEP {
            pos -= STEP;
            let w = entry.word.to_le_bytes();
            out[pos..pos + STEP].copy_from_slice(&w[..STEP]);
            emitted += STEP;
            let mut nb = band_db(entry.meta);
            let mut noff = off + band_doff(entry.meta);
            let mut next_e = bands[nb];
            while noff >= band_len(next_e.meta) {
                noff -= band_len(next_e.meta);
                nb += 1;
                next_e = bands[nb];
            }
            b = nb;
            off = noff;
            entry = next_e;
            if (entry.meta & FLAG_SENTINEL) != 0 {
                if let Some((_, ph)) = lookup_sentinel(&sentinels, b as u32, off) {
                    hit_phase = Some(ph);
                    break;
                }
            }
        }
        let mut final_w = [0u8; 8];
        let mut took_extra = false;
        if hit_phase.is_none() && pos > 0 {
            took_extra = true;
            final_w = entry.word.to_le_bytes();
            emitted += STEP;
            let mut nb = band_db(entry.meta);
            let mut noff = off + band_doff(entry.meta);
            let mut next_e = bands[nb];
            while noff >= band_len(next_e.meta) {
                noff -= band_len(next_e.meta);
                nb += 1;
                next_e = bands[nb];
            }
            if (next_e.meta & FLAG_SENTINEL) != 0 {
                if let Some((_, ph)) = lookup_sentinel(&sentinels, nb as u32, noff) {
                    hit_phase = Some(ph);
                }
            }
        }
        for s in &sentinels {
            bands[s.band as usize].meta &= !FLAG_SENTINEL;
        }
        if let Some(ph) = hit_phase {
            let cycle_len = emitted - (ph as usize);
            if cycle_len == n {
                if pos > 0 {
                    out[0..pos].copy_from_slice(&final_w[STEP - pos..STEP]);
                }
            } else if !took_extra {
                let period = out[pos + (ph as usize)..n].to_vec();
                tile_period_forward(&period, n, out);
            } else {
                let extra = STEP - (ph as usize);
                let mut period = Vec::with_capacity(cycle_len);
                period.extend_from_slice(&final_w[STEP - extra..STEP]);
                period.extend_from_slice(&out[pos..n]);
                tile_period_forward(&period, n, out);
            }
        } else if pos > 0 {
            out[0..pos].copy_from_slice(&final_w[STEP - pos..STEP]);
        }
        return Ok(());
    }

    // Multi-lane slab pool.
    emit_s.used_slabs = 0;
    let alloc_slab = |s: &mut EmitScratch| -> usize {
        let idx = s.used_slabs;
        s.used_slabs += 1;
        let need = s.used_slabs * SLAB_BYTES;
        if s.slabs.len() < need {
            s.slabs.resize(need, 0);
        }
        idx
    };

    let mut anchor_chunks: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); num_anchors];
    let mut anchor_next: Vec<(u16, u8, usize)> = vec![(0, 0, 0); num_anchors];

    #[derive(Clone, Copy)]
    struct Lane {
        active: bool,
        anchor: usize,
        band: usize,
        off: u32,
        entry: PackedBand8,
        slab: usize,
        cursor: usize,
        emitted: usize,
    }

    let mut lanes = [Lane {
        active: false,
        anchor: 0,
        band: 0,
        off: 0,
        entry: PackedBand8::default(),
        slab: 0,
        cursor: SLAB_BYTES,
        emitted: 0,
    }; K];

    let mut next_anchor = 0usize;
    let mut active_count = 0usize;
    for lane in &mut lanes {
        if next_anchor < num_anchors {
            let aid = next_anchor;
            next_anchor += 1;
            let (b, o) = start_coords[aid];
            let slab = alloc_slab(emit_s);
            *lane = Lane {
                active: true,
                anchor: aid,
                band: b,
                off: o,
                entry: bands[b],
                slab,
                cursor: SLAB_BYTES,
                emitted: 0,
            };
            active_count += 1;
        }
    }

    let bslice: &[PackedBand8] = bands;

    while active_count == K {
        let mut any_event = false;
        for lane in &mut lanes {
            let e = lane.entry;
            let w = e.word.to_le_bytes();
            lane.cursor -= STEP;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            emit_s.slabs[base..base + STEP].copy_from_slice(&w[..STEP]);
            lane.emitted += STEP;

            let mut nb = band_db(e.meta);
            let mut noff = lane.off + band_doff(e.meta);
            let mut ne = bslice[nb];
            let mut nlen = band_len(ne.meta);
            while noff >= nlen {
                noff -= nlen;
                nb += 1;
                ne = bslice[nb];
                nlen = band_len(ne.meta);
            }
            lane.band = nb;
            lane.off = noff;
            lane.entry = ne;
            if ((ne.meta & FLAG_SENTINEL) != 0) || lane.cursor < STEP {
                any_event = true;
            }
        }

        if any_event {
            for lane in &mut lanes {
                let hit = if (lane.entry.meta & FLAG_SENTINEL) != 0 {
                    lookup_sentinel(&sentinels, lane.band as u32, lane.off)
                } else {
                    None
                };
                if let Some((target_anchor, phase)) = hit {
                    if lane.cursor < SLAB_BYTES {
                        anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                    }
                    anchor_next[lane.anchor] =
                        (target_anchor, phase, lane.emitted - (phase as usize));
                    if next_anchor < num_anchors {
                        let aid = next_anchor;
                        next_anchor += 1;
                        let (b, o) = start_coords[aid];
                        let slab = alloc_slab(emit_s);
                        *lane = Lane {
                            active: true,
                            anchor: aid,
                            band: b,
                            off: o,
                            entry: bslice[b],
                            slab,
                            cursor: SLAB_BYTES,
                            emitted: 0,
                        };
                    } else {
                        lane.active = false;
                        active_count -= 1;
                    }
                } else if lane.cursor < STEP {
                    anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                    lane.slab = alloc_slab(emit_s);
                    lane.cursor = SLAB_BYTES;
                }
            }
        }
    }

    while active_count > 0 {
        for lane in &mut lanes {
            if !lane.active {
                continue;
            }
            let e = lane.entry;
            let w = e.word.to_le_bytes();
            lane.cursor -= STEP;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            emit_s.slabs[base..base + STEP].copy_from_slice(&w[..STEP]);
            lane.emitted += STEP;

            let mut nb = band_db(e.meta);
            let mut noff = lane.off + band_doff(e.meta);
            let mut ne = bslice[nb];
            let mut nlen = band_len(ne.meta);
            while noff >= nlen {
                noff -= nlen;
                nb += 1;
                ne = bslice[nb];
                nlen = band_len(ne.meta);
            }
            lane.band = nb;
            lane.off = noff;
            lane.entry = ne;

            let hit = if (ne.meta & FLAG_SENTINEL) != 0 {
                lookup_sentinel(&sentinels, nb as u32, noff)
            } else {
                None
            };
            if let Some((target_anchor, phase)) = hit {
                if lane.cursor < SLAB_BYTES {
                    anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                }
                anchor_next[lane.anchor] =
                    (target_anchor, phase, lane.emitted - (phase as usize));
                lane.active = false;
                active_count -= 1;
            } else if lane.cursor < STEP {
                anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                lane.slab = alloc_slab(emit_s);
                lane.cursor = SLAB_BYTES;
            }
        }
    }

    for s in &sentinels {
        bands[s.band as usize].meta &= !FLAG_SENTINEL;
    }

    // Stitch cycle from anchor 0.
    let mut chain = Vec::with_capacity(num_anchors);
    let mut cur = 0usize;
    let mut cycle_len = 0usize;
    loop {
        chain.push(cur);
        let (next_a, _, net) = anchor_next[cur];
        cycle_len += net;
        cur = next_a as usize;
        if cur == 0 {
            break;
        }
    }

    if cycle_len == n {
        out.resize(n, 0);
        let mut write_end = n;
        for &aid in &chain {
            let (_, trim_t, _) = anchor_next[aid];
            let chunks = &anchor_chunks[aid];
            let last_idx = chunks.len() - 1;
            for (ci, &(slab_idx, s_start, s_end)) in chunks.iter().enumerate() {
                let adj_start = if ci == last_idx {
                    s_start + (trim_t as usize)
                } else {
                    s_start
                };
                let len = s_end - adj_start;
                if len > 0 {
                    write_end -= len;
                    let base = slab_idx * SLAB_BYTES;
                    out[write_end..write_end + len]
                        .copy_from_slice(&emit_s.slabs[base + adj_start..base + s_end]);
                }
            }
        }
    } else {
        let mut cycle_buf = vec![0u8; cycle_len];
        let mut write_end = cycle_len;
        for &aid in &chain {
            let (_, trim_t, _) = anchor_next[aid];
            let chunks = &anchor_chunks[aid];
            let last_idx = chunks.len() - 1;
            for (ci, &(slab_idx, s_start, s_end)) in chunks.iter().enumerate() {
                let adj_start = if ci == last_idx {
                    s_start + (trim_t as usize)
                } else {
                    s_start
                };
                let len = s_end - adj_start;
                if len > 0 {
                    write_end -= len;
                    let base = slab_idx * SLAB_BYTES;
                    cycle_buf[write_end..write_end + len]
                        .copy_from_slice(&emit_s.slabs[base + adj_start..base + s_end]);
                }
            }
        }
        tile_period_forward(&cycle_buf, n, out);
    }
    emit_s.record_peak();
    Ok(())
}

/// Fast 1-load-per-step K-lane emission for `PackedBand16` (`k = 16`, 32 B/band).
pub fn emit_fast_aos16<const K: usize>(
    bands: &mut [PackedBand16],
    n: usize,
    plan: &AnchorPlan,
    emit_s: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    if !plan.short_cycle_bytes.is_empty() {
        tile_period_forward(&plan.short_cycle_bytes, n, out);
        return Ok(());
    }

    let num_anchors = plan.anchor_pos.len();
    let mut queries: Vec<(u32, usize)> = plan
        .tagged_pos
        .iter()
        .enumerate()
        .map(|(i, &(p, _, _))| (p, i))
        .collect();
    queries.sort_unstable_by_key(|&(p, _)| p);
    let located = locate_sorted_aos16(bands, &queries);

    let mut sentinels = Vec::with_capacity(located.len());
    let mut start_coords = vec![(0usize, 0u32); num_anchors];
    for &(b, off, qi) in &located {
        let (_, anchor, phase) = plan.tagged_pos[qi];
        bands[b].meta |= FLAG_SENTINEL;
        sentinels.push(BandSentinel {
            band: b as u32,
            off,
            anchor,
            phase,
        });
        if phase == 0 {
            start_coords[anchor as usize] = (b, off);
        }
    }
    sentinels.sort_unstable_by_key(|s| (s.band, s.off));

    if num_anchors < 2 {
        let (mut b, mut off) = start_coords[0];
        let mut entry = bands[b];
        out.resize(n, 0);
        let mut pos = n;
        let mut emitted = 0usize;
        let mut hit_phase: Option<u8> = None;
        while pos >= 16 {
            pos -= 16;
            let w = entry.word.to_le_bytes();
            out[pos..pos + 16].copy_from_slice(&w);
            emitted += 16;
            let mut nb = band_db(entry.meta);
            let mut noff = off + band_doff(entry.meta);
            let mut next_e = bands[nb];
            while noff >= band_len(next_e.meta) {
                noff -= band_len(next_e.meta);
                nb += 1;
                next_e = bands[nb];
            }
            b = nb;
            off = noff;
            entry = next_e;
            if (entry.meta & FLAG_SENTINEL) != 0 {
                if let Some((_, ph)) = lookup_sentinel(&sentinels, b as u32, off) {
                    hit_phase = Some(ph);
                    break;
                }
            }
        }
        let mut final_w = [0u8; 16];
        let mut took_extra = false;
        if hit_phase.is_none() && pos > 0 {
            took_extra = true;
            final_w = entry.word.to_le_bytes();
            emitted += 16;
            let mut nb = band_db(entry.meta);
            let mut noff = off + band_doff(entry.meta);
            let mut next_e = bands[nb];
            while noff >= band_len(next_e.meta) {
                noff -= band_len(next_e.meta);
                nb += 1;
                next_e = bands[nb];
            }
            if (next_e.meta & FLAG_SENTINEL) != 0 {
                if let Some((_, ph)) = lookup_sentinel(&sentinels, nb as u32, noff) {
                    hit_phase = Some(ph);
                }
            }
        }
        for s in &sentinels {
            bands[s.band as usize].meta &= !FLAG_SENTINEL;
        }
        if let Some(ph) = hit_phase {
            let cycle_len = emitted - (ph as usize);
            if cycle_len == n {
                if pos > 0 {
                    out[0..pos].copy_from_slice(&final_w[16 - pos..16]);
                }
            } else if !took_extra {
                let period = out[pos + (ph as usize)..n].to_vec();
                tile_period_forward(&period, n, out);
            } else {
                let extra = 16 - (ph as usize);
                let mut period = Vec::with_capacity(cycle_len);
                period.extend_from_slice(&final_w[16 - extra..16]);
                period.extend_from_slice(&out[pos..n]);
                tile_period_forward(&period, n, out);
            }
        } else if pos > 0 {
            out[0..pos].copy_from_slice(&final_w[16 - pos..16]);
        }
        return Ok(());
    }

    emit_s.used_slabs = 0;
    let alloc_slab = |s: &mut EmitScratch| -> usize {
        let idx = s.used_slabs;
        s.used_slabs += 1;
        let need = s.used_slabs * SLAB_BYTES;
        if s.slabs.len() < need {
            s.slabs.resize(need, 0);
        }
        idx
    };

    let mut anchor_chunks: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); num_anchors];
    let mut anchor_next: Vec<(u16, u8, usize)> = vec![(0, 0, 0); num_anchors];

    #[derive(Clone, Copy)]
    struct Lane {
        active: bool,
        anchor: usize,
        band: usize,
        off: u32,
        entry: PackedBand16,
        slab: usize,
        cursor: usize,
        emitted: usize,
    }

    let mut lanes = [Lane {
        active: false,
        anchor: 0,
        band: 0,
        off: 0,
        entry: PackedBand16::default(),
        slab: 0,
        cursor: SLAB_BYTES,
        emitted: 0,
    }; K];

    let mut next_anchor = 0usize;
    let mut active_count = 0usize;
    for lane in &mut lanes {
        if next_anchor < num_anchors {
            let aid = next_anchor;
            next_anchor += 1;
            let (b, o) = start_coords[aid];
            let slab = alloc_slab(emit_s);
            *lane = Lane {
                active: true,
                anchor: aid,
                band: b,
                off: o,
                entry: bands[b],
                slab,
                cursor: SLAB_BYTES,
                emitted: 0,
            };
            active_count += 1;
        }
    }

    let bslice: &[PackedBand16] = bands;

    while active_count == K {
        let mut any_event = false;
        for lane in &mut lanes {
            let e = lane.entry;
            let w = e.word.to_le_bytes();
            lane.cursor -= 16;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            emit_s.slabs[base..base + 16].copy_from_slice(&w);
            lane.emitted += 16;

            let mut nb = band_db(e.meta);
            let mut noff = lane.off + band_doff(e.meta);
            let mut ne = bslice[nb];
            let mut nlen = band_len(ne.meta);
            while noff >= nlen {
                noff -= nlen;
                nb += 1;
                ne = bslice[nb];
                nlen = band_len(ne.meta);
            }
            lane.band = nb;
            lane.off = noff;
            lane.entry = ne;
            if ((ne.meta & FLAG_SENTINEL) != 0) || lane.cursor < 16 {
                any_event = true;
            }
        }

        if any_event {
            for lane in &mut lanes {
                let hit = if (lane.entry.meta & FLAG_SENTINEL) != 0 {
                    lookup_sentinel(&sentinels, lane.band as u32, lane.off)
                } else {
                    None
                };
                if let Some((target_anchor, phase)) = hit {
                    if lane.cursor < SLAB_BYTES {
                        anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                    }
                    anchor_next[lane.anchor] =
                        (target_anchor, phase, lane.emitted - (phase as usize));
                    if next_anchor < num_anchors {
                        let aid = next_anchor;
                        next_anchor += 1;
                        let (b, o) = start_coords[aid];
                        let slab = alloc_slab(emit_s);
                        *lane = Lane {
                            active: true,
                            anchor: aid,
                            band: b,
                            off: o,
                            entry: bslice[b],
                            slab,
                            cursor: SLAB_BYTES,
                            emitted: 0,
                        };
                    } else {
                        lane.active = false;
                        active_count -= 1;
                    }
                } else if lane.cursor < 16 {
                    anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                    lane.slab = alloc_slab(emit_s);
                    lane.cursor = SLAB_BYTES;
                }
            }
        }
    }

    while active_count > 0 {
        for lane in &mut lanes {
            if !lane.active {
                continue;
            }
            let e = lane.entry;
            let w = e.word.to_le_bytes();
            lane.cursor -= 16;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            emit_s.slabs[base..base + 16].copy_from_slice(&w);
            lane.emitted += 16;

            let mut nb = band_db(e.meta);
            let mut noff = lane.off + band_doff(e.meta);
            let mut ne = bslice[nb];
            let mut nlen = band_len(ne.meta);
            while noff >= nlen {
                noff -= nlen;
                nb += 1;
                ne = bslice[nb];
                nlen = band_len(ne.meta);
            }
            lane.band = nb;
            lane.off = noff;
            lane.entry = ne;

            let hit = if (ne.meta & FLAG_SENTINEL) != 0 {
                lookup_sentinel(&sentinels, nb as u32, noff)
            } else {
                None
            };
            if let Some((target_anchor, phase)) = hit {
                if lane.cursor < SLAB_BYTES {
                    anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                }
                anchor_next[lane.anchor] =
                    (target_anchor, phase, lane.emitted - (phase as usize));
                lane.active = false;
                active_count -= 1;
            } else if lane.cursor < 16 {
                anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                lane.slab = alloc_slab(emit_s);
                lane.cursor = SLAB_BYTES;
            }
        }
    }

    for s in &sentinels {
        bands[s.band as usize].meta &= !FLAG_SENTINEL;
    }

    let mut chain = Vec::with_capacity(num_anchors);
    let mut cur = 0usize;
    let mut cycle_len = 0usize;
    loop {
        chain.push(cur);
        let (next_a, _, net) = anchor_next[cur];
        cycle_len += net;
        cur = next_a as usize;
        if cur == 0 {
            break;
        }
    }

    if cycle_len == n {
        out.resize(n, 0);
        let mut write_end = n;
        for &aid in &chain {
            let (_, trim_t, _) = anchor_next[aid];
            let chunks = &anchor_chunks[aid];
            let last_idx = chunks.len() - 1;
            for (ci, &(slab_idx, s_start, s_end)) in chunks.iter().enumerate() {
                let adj_start = if ci == last_idx {
                    s_start + (trim_t as usize)
                } else {
                    s_start
                };
                let len = s_end - adj_start;
                if len > 0 {
                    write_end -= len;
                    let base = slab_idx * SLAB_BYTES;
                    out[write_end..write_end + len]
                        .copy_from_slice(&emit_s.slabs[base + adj_start..base + s_end]);
                }
            }
        }
    } else {
        let mut cycle_buf = vec![0u8; cycle_len];
        let mut write_end = cycle_len;
        for &aid in &chain {
            let (_, trim_t, _) = anchor_next[aid];
            let chunks = &anchor_chunks[aid];
            let last_idx = chunks.len() - 1;
            for (ci, &(slab_idx, s_start, s_end)) in chunks.iter().enumerate() {
                let adj_start = if ci == last_idx {
                    s_start + (trim_t as usize)
                } else {
                    s_start
                };
                let len = s_end - adj_start;
                if len > 0 {
                    write_end -= len;
                    let base = slab_idx * SLAB_BYTES;
                    cycle_buf[write_end..write_end + len]
                        .copy_from_slice(&emit_s.slabs[base + adj_start..base + s_end]);
                }
            }
        }
        tile_period_forward(&cycle_buf, n, out);
    }
    emit_s.record_peak();
    Ok(())
}

/// Dispatch `emit_fast_aos8` / `emit_fast_aos16` based on `cfg`.
pub fn emit_fast_aos(
    n: usize,
    cfg: FastAosConfig,
    scratch: &mut FastAosScratch,
    plan: &AnchorPlan,
    emit_s: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    match (cfg.k, cfg.lanes) {
        (2, 4) => emit_fast_aos8::<4, 2>(&mut scratch.ping, n, plan, emit_s, out),
        (2, 8) => emit_fast_aos8::<8, 2>(&mut scratch.ping, n, plan, emit_s, out),
        (4, 4) => emit_fast_aos8::<4, 4>(&mut scratch.ping, n, plan, emit_s, out),
        (4, 8) => emit_fast_aos8::<8, 4>(&mut scratch.ping, n, plan, emit_s, out),
        (4, 16) => emit_fast_aos8::<16, 4>(&mut scratch.ping, n, plan, emit_s, out),
        (8, 4) => emit_fast_aos8::<4, 8>(&mut scratch.ping, n, plan, emit_s, out),
        (8, 8) => emit_fast_aos8::<8, 8>(&mut scratch.ping, n, plan, emit_s, out),
        (8, 16) => emit_fast_aos8::<16, 8>(&mut scratch.ping, n, plan, emit_s, out),
        (16, 4) => emit_fast_aos16::<4>(&mut scratch.b16, n, plan, emit_s, out),
        (16, 8) => emit_fast_aos16::<8>(&mut scratch.b16, n, plan, emit_s, out),
        (16, 16) => emit_fast_aos16::<16>(&mut scratch.b16, n, plan, emit_s, out),
        _ => emit_fast_aos8::<8, 8>(&mut scratch.ping, n, plan, emit_s, out),
    }
}

const SLAB_U64: usize = 2048; // 16 KiB per slab

#[cold]
#[inline(never)]
fn lookup_sentinel_cold(sentinels: &[BandSentinel], band: u32, off: u32) -> Option<(u16, u8)> {
    lookup_sentinel(sentinels, band, off)
}

/// V5 fast `k = 8` emission using direct `u64` aligned slabs (1 store/step, zero `to_le_bytes`
/// / `copy_from_slice` in hot loop) and inline `#[cold]` sentinel verification (zero false
/// cross-lane stalls when visiting long tagged bands).
pub fn emit_v5_aos8_u64<const K: usize>(
    scratch: &mut FastAosScratch,
    n: usize,
    plan: &AnchorPlan,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    if !plan.short_cycle_bytes.is_empty() {
        tile_period_forward(&plan.short_cycle_bytes, n, out);
        return Ok(());
    }

    let bands = &mut scratch.ping[..];
    let num_anchors = plan.anchor_pos.len();
    let mut queries: Vec<(u32, usize)> = plan
        .tagged_pos
        .iter()
        .enumerate()
        .map(|(i, &(p, _, _))| (p, i))
        .collect();
    queries.sort_unstable_by_key(|&(p, _)| p);
    let located = locate_sorted_aos8(bands, &queries);

    let mut sentinels = Vec::with_capacity(plan.tagged_pos.len());
    let mut start_coords = vec![(0usize, 0u32); num_anchors];
    for (b, off, orig_idx) in located {
        let (_, aid, phase) = plan.tagged_pos[orig_idx];
        if phase == 0 {
            start_coords[aid as usize] = (b, off);
        }
        sentinels.push(BandSentinel {
            band: b as u32,
            off,
            anchor: aid,
            phase,
        });
        bands[b].meta |= FLAG_SENTINEL;
    }
    sentinels.sort_unstable_by_key(|s| (s.band, s.off));

    let bslice: &[PackedBand8] = bands;

    // 1-lane fallback for tiny blocks or few anchors.
    if K == 1 || num_anchors < K || n < 64 {
        let (mut b, mut off) = start_coords[0];
        let mut entry = bslice[b];
        let mut words_rev: Vec<u64> = Vec::with_capacity(n / 8 + 4);
        let trim_t: usize;
        loop {
            words_rev.push(entry.word);
            let mut nb = band_db(entry.meta);
            let mut noff = off + band_doff(entry.meta);
            let mut ne = bslice[nb];
            let mut nlen = band_len(ne.meta);
            while noff >= nlen {
                noff -= nlen;
                nb += 1;
                ne = bslice[nb];
                nlen = band_len(ne.meta);
            }
            b = nb;
            off = noff;
            entry = ne;
            if (ne.meta & FLAG_SENTINEL) != 0 {
                if let Some((0, phase)) = lookup_sentinel_cold(&sentinels, b as u32, off) {
                    trim_t = phase as usize;
                    break;
                }
            }
        }
        for s in &sentinels {
            bands[s.band as usize].meta &= !FLAG_SENTINEL;
        }
        let total_emitted = words_rev.len() * 8;
        let cycle_len = total_emitted - trim_t;
        let mut cycle_buf = vec![0u8; cycle_len];
        let mut wp = 0usize;
        for (idx, &w) in words_rev.iter().rev().enumerate() {
            let bytes = w.to_le_bytes();
            let src = if idx == 0 { &bytes[trim_t..8] } else { &bytes[..] };
            cycle_buf[wp..wp + src.len()].copy_from_slice(src);
            wp += src.len();
        }
        if cycle_len == n {
            out.clear();
            out.extend_from_slice(&cycle_buf);
        } else {
            tile_period_forward(&cycle_buf, n, out);
        }
        return Ok(());
    }

    scratch.used_slabs_u64 = 0;
    let alloc_slab_u64 = |slabs: &mut Vec<u64>, used: &mut usize| -> usize {
        let idx = *used;
        *used += 1;
        let need = (*used) * SLAB_U64;
        if slabs.len() < need {
            slabs.resize(need, 0);
        }
        idx
    };

    #[derive(Clone, Copy)]
    struct LaneV5 {
        active: bool,
        anchor: usize,
        band: usize,
        off: u32,
        entry: PackedBand8,
        slab_lo: usize,
        slab_hi: usize,
        pos: usize,
        emitted: usize,
    }

    let mut anchor_chunks: Vec<Vec<(usize, usize)>> = vec![Vec::new(); num_anchors];
    let mut anchor_next: Vec<(u16, u8, usize)> = vec![(0, 0, 0); num_anchors];

    let mut lanes = [LaneV5 {
        active: false,
        anchor: 0,
        band: 0,
        off: 0,
        entry: PackedBand8::default(),
        slab_lo: 0,
        slab_hi: 0,
        pos: 0,
        emitted: 0,
    }; K];

    for (li, lane) in lanes.iter_mut().enumerate() {
        let (b, o) = start_coords[li];
        let slab = alloc_slab_u64(&mut scratch.slabs_u64, &mut scratch.used_slabs_u64);
        let lo = slab * SLAB_U64;
        let hi = lo + SLAB_U64;
        *lane = LaneV5 {
            active: true,
            anchor: li,
            band: b,
            off: o,
            entry: bslice[b],
            slab_lo: lo,
            slab_hi: hi,
            pos: hi,
            emitted: 0,
        };
    }
    let mut next_anchor = K;
    let mut active_count = K;

    while active_count == K {
        let mut any_hit = false;
        let slabs = &mut scratch.slabs_u64[..];
        for lane in &mut lanes {
            let e = lane.entry;
            lane.pos -= 1;
            slabs[lane.pos] = e.word;
            lane.emitted += 8;

            let mut nb = band_db(e.meta);
            let mut noff = lane.off + band_doff(e.meta);
            let mut ne = bslice[nb];
            let mut nlen = band_len(ne.meta);
            while noff >= nlen {
                noff -= nlen;
                nb += 1;
                ne = bslice[nb];
                nlen = band_len(ne.meta);
            }
            lane.band = nb;
            lane.off = noff;
            lane.entry = ne;

            if lane.pos == lane.slab_lo {
                any_hit = true;
            }
            if (ne.meta & FLAG_SENTINEL) != 0
                && lookup_sentinel_cold(&sentinels, nb as u32, noff).is_some()
            {
                any_hit = true;
            }
        }

        if any_hit {
            for lane in &mut lanes {
                let hit = if (lane.entry.meta & FLAG_SENTINEL) != 0 {
                    lookup_sentinel_cold(&sentinels, lane.band as u32, lane.off)
                } else {
                    None
                };
                if let Some((target_anchor, phase)) = hit {
                    if lane.pos < lane.slab_hi {
                        anchor_chunks[lane.anchor].push((lane.pos, lane.slab_hi));
                    }
                    anchor_next[lane.anchor] =
                        (target_anchor, phase, lane.emitted - (phase as usize));
                    if next_anchor < num_anchors {
                        let aid = next_anchor;
                        next_anchor += 1;
                        let (b, o) = start_coords[aid];
                        let slab =
                            alloc_slab_u64(&mut scratch.slabs_u64, &mut scratch.used_slabs_u64);
                        let lo = slab * SLAB_U64;
                        let hi = lo + SLAB_U64;
                        *lane = LaneV5 {
                            active: true,
                            anchor: aid,
                            band: b,
                            off: o,
                            entry: bslice[b],
                            slab_lo: lo,
                            slab_hi: hi,
                            pos: hi,
                            emitted: 0,
                        };
                    } else {
                        lane.active = false;
                        active_count -= 1;
                    }
                } else if lane.pos == lane.slab_lo {
                    anchor_chunks[lane.anchor].push((lane.pos, lane.slab_hi));
                    let slab = alloc_slab_u64(&mut scratch.slabs_u64, &mut scratch.used_slabs_u64);
                    lane.slab_lo = slab * SLAB_U64;
                    lane.slab_hi = lane.slab_lo + SLAB_U64;
                    lane.pos = lane.slab_hi;
                }
            }
        }
    }

    while active_count > 0 {
        for lane in &mut lanes {
            if !lane.active {
                continue;
            }
            let e = lane.entry;
            lane.pos -= 1;
            scratch.slabs_u64[lane.pos] = e.word;
            lane.emitted += 8;

            let mut nb = band_db(e.meta);
            let mut noff = lane.off + band_doff(e.meta);
            let mut ne = bslice[nb];
            let mut nlen = band_len(ne.meta);
            while noff >= nlen {
                noff -= nlen;
                nb += 1;
                ne = bslice[nb];
                nlen = band_len(ne.meta);
            }
            lane.band = nb;
            lane.off = noff;
            lane.entry = ne;

            let hit = if (ne.meta & FLAG_SENTINEL) != 0 {
                lookup_sentinel_cold(&sentinels, nb as u32, noff)
            } else {
                None
            };
            if let Some((target_anchor, phase)) = hit {
                if lane.pos < lane.slab_hi {
                    anchor_chunks[lane.anchor].push((lane.pos, lane.slab_hi));
                }
                anchor_next[lane.anchor] =
                    (target_anchor, phase, lane.emitted - (phase as usize));
                lane.active = false;
                active_count -= 1;
            } else if lane.pos == lane.slab_lo {
                anchor_chunks[lane.anchor].push((lane.pos, lane.slab_hi));
                let slab = alloc_slab_u64(&mut scratch.slabs_u64, &mut scratch.used_slabs_u64);
                lane.slab_lo = slab * SLAB_U64;
                lane.slab_hi = lane.slab_lo + SLAB_U64;
                lane.pos = lane.slab_hi;
            }
        }
    }

    for s in &sentinels {
        bands[s.band as usize].meta &= !FLAG_SENTINEL;
    }

    let mut chain = Vec::with_capacity(num_anchors);
    let mut cur = 0usize;
    let mut cycle_len = 0usize;
    loop {
        chain.push(cur);
        let (next_a, _, net) = anchor_next[cur];
        cycle_len += net;
        cur = next_a as usize;
        if cur == 0 {
            break;
        }
    }

    let slabs = &scratch.slabs_u64[..];
    let copy_chain = |dst: &mut [u8]| {
        let mut write_end = dst.len();
        for &aid in &chain {
            let (_, trim_t, _) = anchor_next[aid];
            let chunks = &anchor_chunks[aid];
            let last_idx = chunks.len() - 1;
            for (ci, &(u_start, u_end)) in chunks.iter().enumerate() {
                let trim = if ci == last_idx { trim_t as usize } else { 0 };
                let byte_len = (u_end - u_start) * 8 - trim;
                if byte_len == 0 {
                    continue;
                }
                write_end -= byte_len;
                let mut wp = write_end;
                let mut idx = u_start;
                if trim > 0 {
                    let b = slabs[idx].to_le_bytes();
                    let rem = 8 - trim;
                    dst[wp..wp + rem].copy_from_slice(&b[trim..8]);
                    wp += rem;
                    idx += 1;
                }
                for &w in &slabs[idx..u_end] {
                    dst[wp..wp + 8].copy_from_slice(&w.to_le_bytes());
                    wp += 8;
                }
            }
        }
    };

    if cycle_len == n {
        out.resize(n, 0);
        copy_chain(out);
    } else {
        let mut cycle_buf = vec![0u8; cycle_len];
        copy_chain(&mut cycle_buf);
        tile_period_forward(&cycle_buf, n, out);
    }
    scratch.record_peak();
    Ok(())
}
