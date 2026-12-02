#![forbid(unsafe_code)]

//! V4 rescues for `decoder-composition--segmented-inplace-lfk`:
//! - `V4aCtrlSafe`: reuse `tt` without zero-filling `3.6 MB` per block;
//! - `V4bInPlaceBranchless`: branchless `rank2_lut[2048]` + `cmov` + run-chunked Pass 2 (zero extra `4n` array);
//! - `V4cTwoArrBranchless`: branchless run-chunked two-array `LF^2` across `K1 in {8, 12, 16, 24, 28, 32, 42}`
//!   (reusing both `lf1` and `base` without zero-filling);
//! - `V4dCascade1280`: `512` 2-byte slots (`16x32`) + `1,280` seen-gated cascade slots (`WMAX=6`) + run-chunked Pass 2.

use std::fs;

use mibz2::bwt::InverseBwt;
use mibz2::runs::Runs;
use mibz2::Kernels;

use crate::{
    walk_back_plain_packed, BlockStats, SafeSegScratch, ID_MASK, ID_SHIFT, LANES, MAX_UNIFIED_N,
    MIN_SEGMENTED, ROW_MASK, SEGMENTS, START,
};

const TILE_BYTES: usize = 256;
const TILE_BUF_U32: usize = TILE_BYTES + 2;
const TILE_BUF_U64: usize = TILE_BYTES + 8;

#[inline]
pub fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    s.split_whitespace()
        .next()
        .and_then(|t| t.parse::<u64>().ok())
        .unwrap_or(0)
}

#[inline]
fn ensure_len(v: &mut Vec<u32>, n: usize) {
    if v.len() < n {
        v.resize(n, 0);
    } else {
        v.truncate(n);
    }
}

#[inline]
fn prefix_starts(counts: &[u32; 256]) -> [u32; 256] {
    let mut starts = [0u32; 256];
    let mut cum = 0u32;
    for b in 0..256 {
        starts[b] = cum;
        cum = cum.wrapping_add(counts[b]);
    }
    starts
}

/// Build `tt[i] = ((c as u32) << 20) | LF(i)` reusing existing `tt` capacity without zero-filling.
fn build_lf_reuse_ll(ll: &[u8], counts: &[u32; 256], tt: &mut Vec<u32>) -> bool {
    let n = ll.len();
    if n >= MAX_UNIFIED_N || counts.iter().map(|&c| c as usize).sum::<usize>() != n {
        return false;
    }
    let mut bpos = prefix_starts(counts);
    let mut lim = [0u32; 256];
    for b in 0..256 {
        lim[b] = bpos[b].wrapping_add(counts[b]);
    }
    ensure_len(tt, n);
    let dst_all = &mut tt[..n];
    let mut i = 0usize;
    while i + 8 <= n {
        let chunk: [u8; 8] = ll[i..i + 8].try_into().unwrap();
        let w = u64::from_le_bytes(chunk);
        if w == w.rotate_left(8) {
            let c = chunk[0] as usize;
            let s = bpos[c];
            bpos[c] = s.wrapping_add(8);
            let bv = ((c as u32) << ID_SHIFT) | s;
            let dst = &mut dst_all[i..i + 8];
            dst[0] = bv;
            dst[1] = bv + 1;
            dst[2] = bv + 2;
            dst[3] = bv + 3;
            dst[4] = bv + 4;
            dst[5] = bv + 5;
            dst[6] = bv + 6;
            dst[7] = bv + 7;
        } else {
            let dst = &mut dst_all[i..i + 8];
            for k in 0..8 {
                let c = chunk[k] as usize;
                let s = bpos[c];
                bpos[c] = s.wrapping_add(1);
                dst[k] = ((c as u32) << ID_SHIFT) | s;
            }
        }
        i += 8;
    }
    while i < n {
        let c = ll[i] as usize;
        let s = bpos[c];
        bpos[c] = s.wrapping_add(1);
        dst_all[i] = ((c as u32) << ID_SHIFT) | s;
        i += 1;
    }
    bpos == lim
}

fn build_lf_reuse_runs(
    records: &[u16],
    n: usize,
    counts: &mut [u32; 256],
    tt: &mut Vec<u32>,
) -> bool {
    if n >= MAX_UNIFIED_N {
        return false;
    }
    *counts = [0u32; 256];
    let mut total = 0usize;
    for &rec in records {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xFF) as usize;
        counts[c] += len as u32;
        total += len;
    }
    if total != n {
        return false;
    }
    let mut bpos = prefix_starts(counts);
    ensure_len(tt, n);
    let dst_all = &mut tt[..n];
    let mut pos = 0usize;
    for &rec in records {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xFF) as usize;
        let s = bpos[c];
        bpos[c] = s + len as u32;
        let base = ((c as u32) << ID_SHIFT) | s;
        let dst = &mut dst_all[pos..pos + len];
        let mut k = 0usize;
        while k + 4 <= len {
            let bv = base + k as u32;
            dst[k] = bv;
            dst[k + 1] = bv + 1;
            dst[k + 2] = bv + 2;
            dst[k + 3] = bv + 3;
            k += 4;
        }
        while k < len {
            dst[k] = base + k as u32;
            k += 1;
        }
        pos += len;
    }
    pos == n
}

struct Ranks<const K1: usize, const K2: usize> {
    hot1_cnt: usize,
    hot2_cnt: usize,
    hot1_sum: u64,
    rank1: [u8; 256],
    rank2: [u8; 256],
    hot1_bytes: [u8; K1],
    hot2_bytes: [u8; K2],
}

fn select_ranks<const K1: usize, const K2: usize>(counts: &[u32; 256]) -> Ranks<K1, K2> {
    let mut order: [(u32, u8); 256] = [(0, 0); 256];
    for c in 0..256 {
        order[c] = (counts[c], c as u8);
    }
    let kmax = K1.max(K2);
    if kmax < 256 {
        order.select_nth_unstable_by(kmax, |a, b| b.0.cmp(&a.0));
    }
    order[..kmax].sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    let mut rank1 = [255u8; 256];
    let mut rank2 = [255u8; 256];
    let mut hot1_bytes = [0u8; K1];
    let mut hot2_bytes = [0u8; K2];
    let mut hot1_cnt = 0usize;
    let mut hot2_cnt = 0usize;
    let mut hot1_sum = 0u64;

    for &(cnt, b) in &order[..kmax] {
        if cnt == 0 {
            break;
        }
        if hot1_cnt < K1 {
            rank1[b as usize] = hot1_cnt as u8;
            hot1_bytes[hot1_cnt] = b;
            hot1_cnt += 1;
            hot1_sum += u64::from(cnt);
        }
        if hot2_cnt < K2 {
            rank2[b as usize] = hot2_cnt as u8;
            hot2_bytes[hot2_cnt] = b;
            hot2_cnt += 1;
        }
    }
    Ranks {
        hot1_cnt,
        hot2_cnt,
        hot1_sum,
        rank1,
        rank2,
        hot1_bytes,
        hot2_bytes,
    }
}

fn init_dict_u32<const K1: usize, const K2: usize>(r: &Ranks<K1, K2>, dict: &mut [u32; 2048]) {
    for c in 0..256u32 {
        dict[c as usize] = (1u32 << 16) | c;
    }
    for (r1, &b0) in r.hot1_bytes.iter().enumerate().take(r.hot1_cnt) {
        let c0 = u32::from(b0);
        let base_id = 256 + r1 * r.hot2_cnt;
        for (r2, &b1) in r.hot2_bytes.iter().enumerate().take(r.hot2_cnt) {
            let c1 = u32::from(b1);
            dict[base_id + r2] = (2u32 << 16) | (c1 << 8) | c0;
        }
    }
}

fn init_dict_u64<const K1: usize, const K2: usize>(r: &Ranks<K1, K2>, dict: &mut [u64; 2048]) {
    for c in 0..256u64 {
        dict[c as usize] = (1u64 << 56) | c;
    }
    for (r1, &b0) in r.hot1_bytes.iter().enumerate().take(r.hot1_cnt) {
        let c0 = u64::from(b0);
        let base_id = 256 + r1 * r.hot2_cnt;
        for (r2, &b1) in r.hot2_bytes.iter().enumerate().take(r.hot2_cnt) {
            let c1 = u64::from(b1);
            dict[base_id + r2] = (2u64 << 56) | (c1 << 8) | c0;
        }
    }
}

/// Faster safe 32-lane 1-byte walk with `tile` indexed directly without nested bounds overhead.
fn walk_32lane_1byte_fast(
    tt: &[u32],
    orig_ptr: u32,
    seg: &mut SafeSegScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let n = tt.len();
    let ns = seg.starts.len();
    seg.prepare_bufs_pub(n, ns);
    let mut rows = [0u32; LANES];
    let mut lane_seg = [usize::MAX; LANES];
    let mut queued = 0usize;
    let mut active = 0usize;
    let mut steps_total = 0u64;

    while active < LANES && queued < ns {
        let q = tt[seg.starts[queued] as usize];
        seg.bufs[queued].push(((q >> ID_SHIFT) & ID_MASK) as u8);
        rows[active] = q & ROW_MASK;
        lane_seg[active] = queued;
        steps_total += 1;
        queued += 1;
        active += 1;
    }

    if active == LANES {
        let mut tile = [[0u8; TILE_BYTES]; LANES];
        let mut offs = [0usize; LANES];
        'full: loop {
            for _ in 0..TILE_BYTES {
                let mut marked: u32 = 0;
                for k in 0..LANES {
                    let q = tt[rows[k] as usize];
                    if q & START != 0 {
                        marked |= 1u32 << k;
                    } else {
                        let o = offs[k];
                        tile[k][o] = (q >> ID_SHIFT) as u8;
                        offs[k] = o + 1;
                        rows[k] = q & ROW_MASK;
                    }
                }
                steps_total += (LANES as u64) - u64::from(marked.count_ones());
                if marked != 0 {
                    let mut m = marked;
                    let mut dropped = false;
                    while m != 0 {
                        let k = m.trailing_zeros() as usize;
                        m &= m - 1;
                        let s_id = lane_seg[k];
                        if offs[k] > 0 {
                            seg.bufs[s_id].extend_from_slice(&tile[k][..offs[k]]);
                            offs[k] = 0;
                        }
                        seg.next[s_id] = seg.starts.binary_search(&rows[k]).unwrap();
                        if queued < ns {
                            let q = tt[seg.starts[queued] as usize];
                            seg.bufs[queued].push(((q >> ID_SHIFT) & ID_MASK) as u8);
                            rows[k] = q & ROW_MASK;
                            lane_seg[k] = queued;
                            steps_total += 1;
                            queued += 1;
                        } else {
                            lane_seg[k] = usize::MAX;
                            active -= 1;
                            dropped = true;
                        }
                    }
                    if dropped {
                        for k in 0..LANES {
                            if lane_seg[k] != usize::MAX && offs[k] > 0 {
                                seg.bufs[lane_seg[k]].extend_from_slice(&tile[k][..offs[k]]);
                                offs[k] = 0;
                            }
                        }
                        break 'full;
                    }
                }
            }
            for k in 0..LANES {
                if offs[k] > 0 {
                    seg.bufs[lane_seg[k]].extend_from_slice(&tile[k][..offs[k]]);
                    offs[k] = 0;
                }
            }
        }
    }

    while active > 0 {
        for k in 0..LANES {
            let s_id = lane_seg[k];
            if s_id == usize::MAX {
                continue;
            }
            let q = tt[rows[k] as usize];
            if q & START != 0 {
                seg.next[s_id] = seg.starts.binary_search(&rows[k]).unwrap();
                if queued < ns {
                    let q2 = tt[seg.starts[queued] as usize];
                    seg.bufs[queued].push(((q2 >> ID_SHIFT) & ID_MASK) as u8);
                    rows[k] = q2 & ROW_MASK;
                    lane_seg[k] = queued;
                    steps_total += 1;
                    queued += 1;
                } else {
                    lane_seg[k] = usize::MAX;
                    active -= 1;
                }
            } else {
                seg.bufs[s_id].push((q >> ID_SHIFT) as u8);
                rows[k] = q & ROW_MASK;
                steps_total += 1;
            }
        }
    }
    seg.assemble_reversed_pub(n, orig_ptr, out);
    steps_total
}

fn walk_32lane_u32_fast(
    tt: &[u32],
    dict_u32: &[u32; 2048],
    orig_ptr: u32,
    seg: &mut SafeSegScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let n = tt.len();
    let ns = seg.starts.len();
    seg.prepare_bufs_pub(n, ns);
    let mut rows = [0u32; LANES];
    let mut lane_seg = [usize::MAX; LANES];
    let mut queued = 0usize;
    let mut active = 0usize;
    let mut steps_total = 0u64;

    let emit_start = |q: u32, buf: &mut Vec<u8>| {
        let id = ((q >> ID_SHIFT) & ID_MASK) as usize;
        let w = dict_u32[id];
        buf.push(w as u8);
        if (w >> 16) == 2 {
            buf.push((w >> 8) as u8);
        }
    };

    while active < LANES && queued < ns {
        let q = tt[seg.starts[queued] as usize];
        emit_start(q, &mut seg.bufs[queued]);
        rows[active] = q & ROW_MASK;
        lane_seg[active] = queued;
        steps_total += 1;
        queued += 1;
        active += 1;
    }

    if active == LANES {
        let mut tile = [[0u8; TILE_BUF_U32]; LANES];
        let mut offs = [0usize; LANES];
        const BATCH_STEPS: usize = TILE_BYTES / 2;
        'full: loop {
            for _ in 0..BATCH_STEPS {
                let mut marked: u32 = 0;
                for k in 0..LANES {
                    let q = tt[rows[k] as usize];
                    if q & START != 0 {
                        marked |= 1u32 << k;
                    } else {
                        let w = dict_u32[(q >> ID_SHIFT) as usize];
                        let o = offs[k];
                        let dst = &mut tile[k][o..o + 2];
                        dst[0] = w as u8;
                        dst[1] = (w >> 8) as u8;
                        offs[k] = o + ((w >> 16) as usize);
                        rows[k] = q & ROW_MASK;
                    }
                }
                steps_total += (LANES as u64) - u64::from(marked.count_ones());
                if marked != 0 {
                    let mut m = marked;
                    let mut dropped = false;
                    while m != 0 {
                        let k = m.trailing_zeros() as usize;
                        m &= m - 1;
                        let s_id = lane_seg[k];
                        if offs[k] > 0 {
                            seg.bufs[s_id].extend_from_slice(&tile[k][..offs[k]]);
                            offs[k] = 0;
                        }
                        seg.next[s_id] = seg.starts.binary_search(&rows[k]).unwrap();
                        if queued < ns {
                            let q = tt[seg.starts[queued] as usize];
                            emit_start(q, &mut seg.bufs[queued]);
                            rows[k] = q & ROW_MASK;
                            lane_seg[k] = queued;
                            steps_total += 1;
                            queued += 1;
                        } else {
                            lane_seg[k] = usize::MAX;
                            active -= 1;
                            dropped = true;
                        }
                    }
                    if dropped {
                        for k in 0..LANES {
                            if lane_seg[k] != usize::MAX && offs[k] > 0 {
                                seg.bufs[lane_seg[k]].extend_from_slice(&tile[k][..offs[k]]);
                                offs[k] = 0;
                            }
                        }
                        break 'full;
                    }
                }
            }
            for k in 0..LANES {
                if offs[k] > 0 {
                    seg.bufs[lane_seg[k]].extend_from_slice(&tile[k][..offs[k]]);
                    offs[k] = 0;
                }
            }
        }
    }

    while active > 0 {
        for k in 0..LANES {
            let s_id = lane_seg[k];
            if s_id == usize::MAX {
                continue;
            }
            let q = tt[rows[k] as usize];
            if q & START != 0 {
                seg.next[s_id] = seg.starts.binary_search(&rows[k]).unwrap();
                if queued < ns {
                    let q2 = tt[seg.starts[queued] as usize];
                    emit_start(q2, &mut seg.bufs[queued]);
                    rows[k] = q2 & ROW_MASK;
                    lane_seg[k] = queued;
                    steps_total += 1;
                    queued += 1;
                } else {
                    lane_seg[k] = usize::MAX;
                    active -= 1;
                }
            } else {
                let w = dict_u32[(q >> ID_SHIFT) as usize];
                let b = &mut seg.bufs[s_id];
                b.push(w as u8);
                if (w >> 16) == 2 {
                    b.push((w >> 8) as u8);
                }
                rows[k] = q & ROW_MASK;
                steps_total += 1;
            }
        }
    }
    seg.assemble_reversed_pub(n, orig_ptr, out);
    steps_total
}

fn walk_32lane_u64_fast<const WMAX: usize>(
    tt: &[u32],
    dict_u64: &[u64; 2048],
    orig_ptr: u32,
    seg: &mut SafeSegScratch,
    out: &mut Vec<u8>,
) -> u64 {
    const { assert!(WMAX >= 2 && WMAX <= 7) };
    let n = tt.len();
    let ns = seg.starts.len();
    seg.prepare_bufs_pub(n, ns);
    let mut rows = [0u32; LANES];
    let mut lane_seg = [usize::MAX; LANES];
    let mut queued = 0usize;
    let mut active = 0usize;
    let mut steps_total = 0u64;

    let emit_start = |q: u32, buf: &mut Vec<u8>| {
        let id = ((q >> ID_SHIFT) & ID_MASK) as usize;
        let w = dict_u64[id];
        let len = (w >> 56) as usize;
        buf.extend_from_slice(&w.to_le_bytes()[..len]);
    };

    while active < LANES && queued < ns {
        let q = tt[seg.starts[queued] as usize];
        emit_start(q, &mut seg.bufs[queued]);
        rows[active] = q & ROW_MASK;
        lane_seg[active] = queued;
        steps_total += 1;
        queued += 1;
        active += 1;
    }

    if active == LANES {
        let mut tile = [[0u8; TILE_BUF_U64]; LANES];
        let mut offs = [0usize; LANES];
        let batch_steps = TILE_BYTES / WMAX;
        'full: loop {
            for _ in 0..batch_steps {
                let mut marked: u32 = 0;
                for k in 0..LANES {
                    let q = tt[rows[k] as usize];
                    if q & START != 0 {
                        marked |= 1u32 << k;
                    } else {
                        let w = dict_u64[(q >> ID_SHIFT) as usize];
                        let o = offs[k];
                        tile[k][o..o + 8].copy_from_slice(&w.to_le_bytes());
                        offs[k] = o + ((w >> 56) as usize);
                        rows[k] = q & ROW_MASK;
                    }
                }
                steps_total += (LANES as u64) - u64::from(marked.count_ones());
                if marked != 0 {
                    let mut m = marked;
                    let mut dropped = false;
                    while m != 0 {
                        let k = m.trailing_zeros() as usize;
                        m &= m - 1;
                        let s_id = lane_seg[k];
                        if offs[k] > 0 {
                            seg.bufs[s_id].extend_from_slice(&tile[k][..offs[k]]);
                            offs[k] = 0;
                        }
                        seg.next[s_id] = seg.starts.binary_search(&rows[k]).unwrap();
                        if queued < ns {
                            let q = tt[seg.starts[queued] as usize];
                            emit_start(q, &mut seg.bufs[queued]);
                            rows[k] = q & ROW_MASK;
                            lane_seg[k] = queued;
                            steps_total += 1;
                            queued += 1;
                        } else {
                            lane_seg[k] = usize::MAX;
                            active -= 1;
                            dropped = true;
                        }
                    }
                    if dropped {
                        for k in 0..LANES {
                            if lane_seg[k] != usize::MAX && offs[k] > 0 {
                                seg.bufs[lane_seg[k]].extend_from_slice(&tile[k][..offs[k]]);
                                offs[k] = 0;
                            }
                        }
                        break 'full;
                    }
                }
            }
            for k in 0..LANES {
                if offs[k] > 0 {
                    seg.bufs[lane_seg[k]].extend_from_slice(&tile[k][..offs[k]]);
                    offs[k] = 0;
                }
            }
        }
    }

    while active > 0 {
        for k in 0..LANES {
            let s_id = lane_seg[k];
            if s_id == usize::MAX {
                continue;
            }
            let q = tt[rows[k] as usize];
            if q & START != 0 {
                seg.next[s_id] = seg.starts.binary_search(&rows[k]).unwrap();
                if queued < ns {
                    let q2 = tt[seg.starts[queued] as usize];
                    emit_start(q2, &mut seg.bufs[queued]);
                    rows[k] = q2 & ROW_MASK;
                    lane_seg[k] = queued;
                    steps_total += 1;
                    queued += 1;
                } else {
                    lane_seg[k] = usize::MAX;
                    active -= 1;
                }
            } else {
                let w = dict_u64[(q >> ID_SHIFT) as usize];
                let len = (w >> 56) as usize;
                seg.bufs[s_id].extend_from_slice(&w.to_le_bytes()[..len]);
                rows[k] = q & ROW_MASK;
                steps_total += 1;
            }
        }
    }
    seg.assemble_reversed_pub(n, orig_ptr, out);
    steps_total
}

/// V4a: Clean safe 32-lane control reusing `tt` without per-block 3.6 MB zero-fill.
#[derive(Default)]
pub struct V4aCtrlSafe {
    pub tt: Vec<u32>,
    pub seg: SafeSegScratch,
    pub stats: BlockStats,
}

impl V4aCtrlSafe {
    pub fn invert_instrumented(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        assert!(build_lf_reuse_ll(ll, counts, &mut self.tt));
        self.finish(ll.len(), orig_ptr, out);
    }

    pub fn invert_runs_instrumented(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut counts = [0u32; 256];
        if !build_lf_reuse_runs(records, n, &mut counts, &mut self.tt) {
            return false;
        }
        self.finish(n, orig_ptr, out);
        true
    }

    fn finish(&mut self, n: usize, orig_ptr: u32, out: &mut Vec<u8>) {
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        if n < MIN_SEGMENTED {
            walk_back_plain_packed(&self.tt, orig_ptr, out);
            self.stats.walk_steps += n as u64;
            return;
        }
        self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.tt[r as usize] |= START;
        }
        let steps = walk_32lane_1byte_fast(&self.tt, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated();
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
    }
}

impl InverseBwt for V4aCtrlSafe {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.invert_instrumented(ll, counts, orig_ptr, out);
    }
    fn reads_runs(&self) -> bool {
        true
    }
    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        _k: Kernels,
    ) -> bool {
        self.invert_runs_instrumented(r.records(), n, orig_ptr, out)
    }
}

/// V4b: Zero-extra-array (`+0 B` on `tt`) branchless `cmov` + run-chunked in-place `LF^2`.
pub struct V4bInPlaceBranchless<const K1: usize, const K2: usize> {
    pub tt: Vec<u32>,
    pub dict: Box<[u32; 2048]>,
    pub seg: SafeSegScratch,
    pub stats: BlockStats,
}

impl<const K1: usize, const K2: usize> Default for V4bInPlaceBranchless<K1, K2> {
    fn default() -> Self {
        const { assert!(K1 * K2 <= 1792) };
        Self {
            tt: Vec::new(),
            dict: Box::new([0u32; 2048]),
            seg: SafeSegScratch::default(),
            stats: BlockStats::default(),
        }
    }
}

impl<const K1: usize, const K2: usize> V4bInPlaceBranchless<K1, K2> {
    /// Branchless in-place Pass 2 over `RunRecords` (`r.records()`):
    /// checks `r1_base[c0]` ONCE per run; skips cold runs in O(1); uses `rank2_lut[2048]` + `cmov` inside hot runs!
    pub fn invert_runs_instrumented(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut counts = [0u32; 256];
        if !build_lf_reuse_runs(records, n, &mut counts, &mut self.tt) {
            return false;
        }
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        if n < MIN_SEGMENTED {
            walk_back_plain_packed(&self.tt, orig_ptr, out);
            self.stats.walk_steps += n as u64;
            return true;
        }
        let ranks = select_ranks::<K1, K2>(&counts);
        if ranks.hot1_cnt == 0 || ranks.hot2_cnt == 0 || ranks.hot1_sum * 100 < (n as u64) * 55 {
            self.stats.bailed_blocks += 1;
            self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.tt[r as usize] |= START;
            }
            let steps = walk_32lane_1byte_fast(&self.tt, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            return true;
        }
        init_dict_u32::<K1, K2>(&ranks, &mut self.dict);
        self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.tt[r as usize] |= START;
        }

        // Build branchless rank2_lut[4096]: index = (e2 >> 20) (0..4096, bit 11 = START!)
        // Valid ONLY when START == 0 (idx < 256) and rank2[idx] < stride!
        let stride = ranks.hot2_cnt as u32;
        let mut r2_lut = [u32::MAX; 4096];
        for (c, slot) in r2_lut.iter_mut().enumerate().take(256) {
            let r2 = u32::from(ranks.rank2[c]);
            if r2 < stride {
                *slot = r2 << ID_SHIFT;
            }
        }
        let mut r1_base = [u32::MAX; 256];
        for (c, slot) in r1_base.iter_mut().enumerate() {
            let r1 = u32::from(ranks.rank1[c]);
            if r1 < ranks.hot1_cnt as u32 {
                *slot = (256 + r1 * stride) << ID_SHIFT;
            }
        }

        let mut bpos = prefix_starts(&counts);
        let tt = &mut self.tt;
        let mut pos = 0usize;
        let mut contracted = 0u64;
        for &rec in records {
            let c = (rec >> 8) as usize;
            let len = (rec & 0xFF) as usize;
            let x = bpos[c] as usize;
            bpos[c] = (x + len) as u32;
            let rb = r1_base[c];
            if rb != u32::MAX {
                for k in 0..len {
                    let i = pos + k;
                    let j = x + k;
                    let e = tt[i];
                    let e2 = tt[j];
                    let r2_hi = r2_lut[(e2 >> ID_SHIFT) as usize];
                    let ok = (r2_hi != u32::MAX) & (j != i);
                    let cand = (e & START) | (rb.wrapping_add(r2_hi)) | (e2 & ROW_MASK);
                    tt[i] = if ok { cand } else { e };
                    contracted += u64::from(ok);
                }
            }
            pos += len;
        }
        self.stats.contracted_rows += contracted;
        let steps = walk_32lane_u32_fast(&self.tt, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated() + 8192 + 16384;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
        true
    }

    pub fn invert_instrumented(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        let n = ll.len();
        assert!(build_lf_reuse_ll(ll, counts, &mut self.tt));
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        if n < MIN_SEGMENTED {
            walk_back_plain_packed(&self.tt, orig_ptr, out);
            self.stats.walk_steps += n as u64;
            return;
        }
        let ranks = select_ranks::<K1, K2>(counts);
        if ranks.hot1_cnt == 0 || ranks.hot2_cnt == 0 || ranks.hot1_sum * 100 < (n as u64) * 55 {
            self.stats.bailed_blocks += 1;
            self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.tt[r as usize] |= START;
            }
            let steps = walk_32lane_1byte_fast(&self.tt, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            return;
        }
        init_dict_u32::<K1, K2>(&ranks, &mut self.dict);
        self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.tt[r as usize] |= START;
        }

        let stride = ranks.hot2_cnt as u32;
        let mut r2_lut = [u32::MAX; 4096];
        for (c, slot) in r2_lut.iter_mut().enumerate().take(256) {
            let r2 = u32::from(ranks.rank2[c]);
            if r2 < stride {
                *slot = r2 << ID_SHIFT;
            }
        }
        let mut r1_base = [u32::MAX; 256];
        for (c, slot) in r1_base.iter_mut().enumerate() {
            let r1 = u32::from(ranks.rank1[c]);
            if r1 < ranks.hot1_cnt as u32 {
                *slot = (256 + r1 * stride) << ID_SHIFT;
            }
        }

        let tt = &mut self.tt;
        let mut contracted = 0u64;
        for i in 0..n {
            let e = tt[i];
            let rb = r1_base[((e >> ID_SHIFT) & ID_MASK) as usize];
            if rb != u32::MAX {
                let j = (e & ROW_MASK) as usize;
                let e2 = tt[j];
                let r2_hi = r2_lut[(e2 >> ID_SHIFT) as usize];
                let ok = (r2_hi != u32::MAX) & (j != i);
                let cand = (e & START) | (rb.wrapping_add(r2_hi)) | (e2 & ROW_MASK);
                tt[i] = if ok { cand } else { e };
                contracted += u64::from(ok);
            }
        }
        self.stats.contracted_rows += contracted;
        let steps = walk_32lane_u32_fast(&self.tt, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated() + 8192 + 16384;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
    }
}

impl<const K1: usize, const K2: usize> InverseBwt for V4bInPlaceBranchless<K1, K2> {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.invert_instrumented(ll, counts, orig_ptr, out);
    }
    fn reads_runs(&self) -> bool {
        true
    }
    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        _k: Kernels,
    ) -> bool {
        self.invert_runs_instrumented(r.records(), n, orig_ptr, out)
    }
}

/// V4c: Branchless two-array (`lf1` + `base` reused without zero-fill) + run-chunked Pass 2
/// across `K1 in {8, 12, 16, 24, 28, 32, 42}`.
pub struct V4cTwoArrBranchless<const K1: usize, const K2: usize> {
    pub lf1: Vec<u32>,
    pub base: Vec<u32>,
    pub dict: Box<[u32; 2048]>,
    pub seg: SafeSegScratch,
    pub stats: BlockStats,
}

impl<const K1: usize, const K2: usize> Default for V4cTwoArrBranchless<K1, K2> {
    fn default() -> Self {
        const { assert!(K1 * K2 <= 1792) };
        Self {
            lf1: Vec::new(),
            base: Vec::new(),
            dict: Box::new([0u32; 2048]),
            seg: SafeSegScratch::default(),
            stats: BlockStats::default(),
        }
    }
}

impl<const K1: usize, const K2: usize> V4cTwoArrBranchless<K1, K2> {
    pub fn invert_runs_instrumented(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut counts = [0u32; 256];
        let mut total = 0usize;
        for &rec in records {
            counts[(rec >> 8) as usize] += u32::from(rec & 0xFF);
            total += (rec & 0xFF) as usize;
        }
        if total != n || n >= MAX_UNIFIED_N {
            return false;
        }
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        if n < MIN_SEGMENTED {
            assert!(build_lf_reuse_runs(records, n, &mut counts, &mut self.base));
            walk_back_plain_packed(&self.base, orig_ptr, out);
            self.stats.walk_steps += n as u64;
            return true;
        }
        let ranks = select_ranks::<K1, K2>(&counts);
        if ranks.hot1_cnt == 0 || ranks.hot2_cnt == 0 || ranks.hot1_sum * 100 < (n as u64) * 40 {
            self.stats.bailed_blocks += 1;
            assert!(build_lf_reuse_runs(records, n, &mut counts, &mut self.base));
            self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.base[r as usize] |= START;
            }
            let steps = walk_32lane_1byte_fast(&self.base, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            return true;
        }
        init_dict_u32::<K1, K2>(&ranks, &mut self.dict);

        // Pass 1: lf1[i] = (rank2[c] << 20) | LF(i), reused without zero-fill
        let starts = prefix_starts(&counts);
        ensure_len(&mut self.lf1, n);
        {
            let mut bpos = starts;
            let dst_all = &mut self.lf1[..n];
            let mut pos = 0usize;
            for &rec in records {
                let c = (rec >> 8) as usize;
                let len = (rec & 0xFF) as usize;
                let s = bpos[c];
                bpos[c] = s + len as u32;
                let bv = (u32::from(ranks.rank2[c]) << ID_SHIFT) | s;
                let dst = &mut dst_all[pos..pos + len];
                for (k, slot) in dst.iter_mut().enumerate() {
                    *slot = bv + k as u32;
                }
                pos += len;
            }
        }
        self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.lf1[r as usize] |= START;
        }

        // Pass 2: branchless run-chunked gather into reused `base`
        ensure_len(&mut self.base, n);
        let stride = ranks.hot2_cnt as u32;
        let mut r1_base = [u32::MAX; 256];
        for (c, slot) in r1_base.iter_mut().enumerate() {
            let r1 = u32::from(ranks.rank1[c]);
            if r1 < ranks.hot1_cnt as u32 {
                *slot = (256 + r1 * stride) << ID_SHIFT;
            }
        }
        let mut contracted = 0u64;
        {
            let mut bpos = starts;
            let lf1 = &self.lf1[..n];
            let base = &mut self.base[..n];
            let mut pos = 0usize;
            for &rec in records {
                let c = (rec >> 8) as usize;
                let len = (rec & 0xFF) as usize;
                let x = bpos[c] as usize;
                bpos[c] = (x + len) as u32;
                let rb = r1_base[c];
                let lit_hi = (c as u32) << ID_SHIFT;
                let dst = &mut base[pos..pos + len];
                let src_st = &lf1[pos..pos + len];
                if rb != u32::MAX {
                    let gather = &lf1[x..x + len];
                    for k in 0..len {
                        let st = src_st[k] & START;
                        let e2 = gather[k];
                        // Since START is bit 31, (e2 >> 20) >= 2048 when START is set,
                        // and == 255 when cold! So (e2 >> 20) < stride tests BOTH!
                        let r2 = e2 >> ID_SHIFT;
                        let ok = (r2 < stride) & ((x + k) != (pos + k));
                        let lit = st | lit_hi | ((x + k) as u32);
                        let pair = st | (rb.wrapping_add(r2 << ID_SHIFT)) | (e2 & ROW_MASK);
                        dst[k] = if ok { pair } else { lit };
                        contracted += u64::from(ok);
                    }
                } else {
                    for k in 0..len {
                        dst[k] = (src_st[k] & START) | lit_hi | ((x + k) as u32);
                    }
                }
                pos += len;
            }
        }
        self.stats.contracted_rows += contracted;
        let steps = walk_32lane_u32_fast(&self.base, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        let scratch =
            self.lf1.capacity() * 4 + self.base.capacity() * 4 + self.seg.bytes_allocated() + 8192;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
        true
    }

    pub fn invert_instrumented(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        // Fallback to V4b-style safe path for column route
        let n = ll.len();
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        assert!(build_lf_reuse_ll(ll, counts, &mut self.base));
        if n < MIN_SEGMENTED {
            walk_back_plain_packed(&self.base, orig_ptr, out);
            self.stats.walk_steps += n as u64;
            return;
        }
        let ranks = select_ranks::<K1, K2>(counts);
        if ranks.hot1_cnt == 0 || ranks.hot2_cnt == 0 || ranks.hot1_sum * 100 < (n as u64) * 40 {
            self.stats.bailed_blocks += 1;
            self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.base[r as usize] |= START;
            }
            let steps = walk_32lane_1byte_fast(&self.base, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            return;
        }
        init_dict_u32::<K1, K2>(&ranks, &mut self.dict);
        self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.base[r as usize] |= START;
        }
        let stride = ranks.hot2_cnt as u32;
        let mut r2_lut = [u32::MAX; 4096];
        for (c, slot) in r2_lut.iter_mut().enumerate().take(256) {
            let r2 = u32::from(ranks.rank2[c]);
            if r2 < stride {
                *slot = r2 << ID_SHIFT;
            }
        }
        let mut r1_base = [u32::MAX; 256];
        for (c, slot) in r1_base.iter_mut().enumerate() {
            let r1 = u32::from(ranks.rank1[c]);
            if r1 < ranks.hot1_cnt as u32 {
                *slot = (256 + r1 * stride) << ID_SHIFT;
            }
        }
        let tt = &mut self.base;
        let mut contracted = 0u64;
        for i in 0..n {
            let e = tt[i];
            let rb = r1_base[((e >> ID_SHIFT) & ID_MASK) as usize];
            if rb != u32::MAX {
                let j = (e & ROW_MASK) as usize;
                let e2 = tt[j];
                let r2_hi = r2_lut[(e2 >> ID_SHIFT) as usize];
                let ok = (r2_hi != u32::MAX) & (j != i);
                let cand = (e & START) | (rb.wrapping_add(r2_hi)) | (e2 & ROW_MASK);
                tt[i] = if ok { cand } else { e };
                contracted += u64::from(ok);
            }
        }
        self.stats.contracted_rows += contracted;
        let steps = walk_32lane_u32_fast(&self.base, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
    }
}

impl<const K1: usize, const K2: usize> InverseBwt for V4cTwoArrBranchless<K1, K2> {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.invert_instrumented(ll, counts, orig_ptr, out);
    }
    fn reads_runs(&self) -> bool {
        true
    }
    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        _k: Kernels,
    ) -> bool {
        self.invert_runs_instrumented(r.records(), n, orig_ptr, out)
    }
}

/// V4d: Zero-extra-array (`+0 B` on `tt`) run-chunked in-place cascade with `16x32 = 512` 2-byte
/// slots + `1,280` seen-gated cascade slots (`WMAX=6`, `dict_u64` `16 KiB`).
pub struct V4dCascade1280 {
    pub tt: Vec<u32>,
    pub dict: Box<[u64; 2048]>,
    pub cache: Box<[u32; 4096]>,
    pub seg: SafeSegScratch,
    pub stats: BlockStats,
}

impl Default for V4dCascade1280 {
    fn default() -> Self {
        Self {
            tt: Vec::new(),
            dict: Box::new([0u64; 2048]),
            cache: Box::new([0u32; 4096]),
            seg: SafeSegScratch::default(),
            stats: BlockStats::default(),
        }
    }
}

impl V4dCascade1280 {
    pub fn invert_runs_instrumented(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut counts = [0u32; 256];
        if !build_lf_reuse_runs(records, n, &mut counts, &mut self.tt) {
            return false;
        }
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        if n < MIN_SEGMENTED {
            walk_back_plain_packed(&self.tt, orig_ptr, out);
            self.stats.walk_steps += n as u64;
            return true;
        }
        let ranks = select_ranks::<16, 32>(&counts);
        if ranks.hot1_cnt == 0 || ranks.hot2_cnt == 0 || ranks.hot1_sum * 100 < (n as u64) * 55 {
            self.stats.bailed_blocks += 1;
            self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.tt[r as usize] |= START;
            }
            let steps = walk_32lane_1byte_fast(&self.tt, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            return true;
        }
        init_dict_u64::<16, 32>(&ranks, &mut self.dict);
        let pair_end = 256 + ranks.hot1_cnt * ranks.hot2_cnt;
        self.cache.fill(0);
        self.seg.prepare_starts_pub(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.tt[r as usize] |= START;
        }

        let stride = ranks.hot2_cnt as u32;
        let mut r1_base = [u32::MAX; 256];
        for (c, slot) in r1_base.iter_mut().enumerate() {
            let r1 = u32::from(ranks.rank1[c]);
            if r1 < ranks.hot1_cnt as u32 {
                *slot = (256 + r1 * stride) << ID_SHIFT;
            }
        }
        let mut next_id = pair_end;
        let mut seen = [0u64; 128]; // 8192 bits = 1 KiB L1d
        let mut bpos = prefix_starts(&counts);
        let tt = &mut self.tt;
        let dict = &mut self.dict;
        let cache = &mut self.cache;
        let mut pos = 0usize;
        let mut contracted = 0u64;
        let mut cascaded = 0u64;

        for &rec in records {
            let c0 = (rec >> 8) as usize;
            let len = (rec & 0xFF) as usize;
            let x = bpos[c0] as usize;
            bpos[c0] = (x + len) as u32;
            let rb = r1_base[c0];
            if rb != u32::MAX {
                let r1 = u32::from(ranks.rank1[c0]);
                for k in 0..len {
                    let i = pos + k;
                    let j = x + k;
                    if j == i {
                        continue;
                    }
                    let e = tt[i];
                    let e2 = tt[j];
                    if (e2 & START) != 0 {
                        continue;
                    }
                    let id1 = (e2 >> ID_SHIFT) as usize;
                    if id1 < 256 {
                        let r2 = u32::from(ranks.rank2[id1]);
                        if r2 < stride {
                            tt[i] = (e & START) | (rb + (r2 << ID_SHIFT)) | (e2 & ROW_MASK);
                            contracted += 1;
                        }
                    } else {
                        let w1 = dict[id1];
                        let len1 = (w1 >> 56) as usize;
                        if len1 < 6 {
                            let key = (r1 << 11) | (id1 as u32);
                            let h = ((key.wrapping_mul(0x9E37_79B1)) >> 20) as usize & 4095;
                            let slot = cache[h];
                            if (slot >> 16) == key && (slot & 0xFFFF) != 0 {
                                let nid = slot & 0xFFFF;
                                tt[i] = (e & START) | (nid << ID_SHIFT) | (e2 & ROW_MASK);
                                contracted += 1;
                                cascaded += 1;
                            } else if next_id < 2048 {
                                let sb = ((key.wrapping_mul(0x85EB_CA6B)) >> 19) as usize & 8191;
                                let word = sb >> 6;
                                let bit = 1u64 << (sb & 63);
                                let was_seen = (seen[word] & bit) != 0;
                                seen[word] |= bit;
                                if was_seen {
                                    let nid = next_id;
                                    next_id += 1;
                                    let new_bytes =
                                        (c0 as u64) | ((w1 & 0x00FF_FFFF_FFFF_FFFF) << 8);
                                    let new_len = (len1 + 1) as u64;
                                    dict[nid] = (new_len << 56) | new_bytes;
                                    cache[h] = (key << 16) | (nid as u32);
                                    tt[i] =
                                        (e & START) | ((nid as u32) << ID_SHIFT) | (e2 & ROW_MASK);
                                    contracted += 1;
                                    cascaded += 1;
                                }
                            }
                        }
                    }
                }
            }
            pos += len;
        }
        self.stats.contracted_rows += contracted;
        self.stats.cascade_rows += cascaded;
        self.stats.cascade_slots_used += (next_id - pair_end) as u64;
        let steps = walk_32lane_u64_fast::<6>(&self.tt, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated() + 16384 + 16384;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
        true
    }

    pub fn invert_instrumented(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        let mut fallback = V4bInPlaceBranchless::<16, 64>::default();
        fallback.invert_instrumented(ll, counts, orig_ptr, out);
        self.stats.merge(&fallback.stats);
    }
}

impl InverseBwt for V4dCascade1280 {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.invert_instrumented(ll, counts, orig_ptr, out);
    }
    fn reads_runs(&self) -> bool {
        true
    }
    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        _k: Kernels,
    ) -> bool {
        self.invert_runs_instrumented(r.records(), n, orig_ptr, out)
    }
}

/// Pure Pass-2 micro-dissection: runs ONLY Pass 1 (once outside) then times ONLY Pass 2 (thread CPU ns)
/// and ONLY Walk (thread CPU ns) over `reps` iterations to isolate exact `pass2_ns/B` and `walk_ns/B`!
pub struct StageBreakdown {
    pub pass1_ns_b: f64,
    pub pass2_ns_b: f64,
    pub walk_ns_b: f64,
    pub asm_ns_b: f64,
    pub bytes_per_step: f64,
    pub contract_pct: f64,
}

pub fn dissect_runs_stage_cpu<const K1: usize, const K2: usize>(
    blocks: &[(Vec<u16>, usize, u32)],
    reps: usize,
    in_place: bool,
) -> StageBreakdown {
    let mut tot_rows = 0u64;
    for (_, n, _) in blocks {
        tot_rows += (*n as u64) * (reps as u64);
    }
    let mut tt = Vec::new();
    let mut base = Vec::new();
    let mut dict = Box::new([0u32; 2048]);
    let mut seg = SafeSegScratch::default();
    let mut out = Vec::with_capacity(900_000);

    // 1. Measure Pass 1 (build_lf_reuse_runs) alone in thread CPU ns
    let c0 = thread_cpu_ns();
    for _ in 0..reps {
        for (recs, n, _) in blocks {
            let mut counts = [0u32; 256];
            assert!(build_lf_reuse_runs(recs, *n, &mut counts, &mut tt));
        }
    }
    let p1_ns = thread_cpu_ns().saturating_sub(c0);

    // 2. Measure Pass 1 + Pass 2 (and subtract Pass 1 -> exact Pass 2 thread CPU ns)
    let mut contracted_total = 0u64;
    let c1 = thread_cpu_ns();
    for _ in 0..reps {
        for (recs, n, orig_ptr) in blocks {
            let mut counts = [0u32; 256];
            assert!(build_lf_reuse_runs(recs, *n, &mut counts, &mut tt));
            let ranks = select_ranks::<K1, K2>(&counts);
            init_dict_u32::<K1, K2>(&ranks, &mut dict);
            seg.prepare_starts_pub(*n, *orig_ptr, SEGMENTS);
            for &r in &seg.starts {
                tt[r as usize] |= START;
            }
            let stride = ranks.hot2_cnt as u32;
            let mut r1_base = [u32::MAX; 256];
            for (c, slot) in r1_base.iter_mut().enumerate() {
                let r1 = u32::from(ranks.rank1[c]);
                if r1 < ranks.hot1_cnt as u32 {
                    *slot = (256 + r1 * stride) << ID_SHIFT;
                }
            }
            let mut bpos = prefix_starts(&counts);
            let mut pos = 0usize;
            if in_place {
                let mut r2_lut = [u32::MAX; 4096];
                for (c, slot) in r2_lut.iter_mut().enumerate().take(256) {
                    let r2 = u32::from(ranks.rank2[c]);
                    if r2 < stride {
                        *slot = r2 << ID_SHIFT;
                    }
                }
                for &rec in recs {
                    let c = (rec >> 8) as usize;
                    let len = (rec & 0xFF) as usize;
                    let x = bpos[c] as usize;
                    bpos[c] = (x + len) as u32;
                    let rb = r1_base[c];
                    if rb != u32::MAX {
                        for k in 0..len {
                            let i = pos + k;
                            let j = x + k;
                            let e = tt[i];
                            let e2 = tt[j];
                            let r2_hi = r2_lut[(e2 >> ID_SHIFT) as usize];
                            let ok = (r2_hi != u32::MAX) & (j != i);
                            let cand = (e & START) | (rb.wrapping_add(r2_hi)) | (e2 & ROW_MASK);
                            tt[i] = if ok { cand } else { e };
                            contracted_total += u64::from(ok);
                        }
                    }
                    pos += len;
                }
            } else {
                ensure_len(&mut base, *n);
                let mut r2_lut = [u32::MAX; 4096];
                for (c, slot) in r2_lut.iter_mut().enumerate().take(256) {
                    let r2 = u32::from(ranks.rank2[c]);
                    if r2 < stride {
                        *slot = r2 << ID_SHIFT;
                    }
                }
                for &rec in recs {
                    let c = (rec >> 8) as usize;
                    let len = (rec & 0xFF) as usize;
                    let x = bpos[c] as usize;
                    bpos[c] = (x + len) as u32;
                    let rb = r1_base[c];
                    let lit_hi = (c as u32) << ID_SHIFT;
                    let dst = &mut base[pos..pos + len];
                    let src_st = &tt[pos..pos + len];
                    if rb != u32::MAX {
                        let gather = &tt[x..x + len];
                        for k in 0..len {
                            let st = src_st[k] & START;
                            let e2 = gather[k];
                            let r2_hi = r2_lut[(e2 >> ID_SHIFT) as usize];
                            let ok = (r2_hi != u32::MAX) & ((x + k) != (pos + k));
                            let lit = st | lit_hi | ((x + k) as u32);
                            let pair = st | (rb.wrapping_add(r2_hi)) | (e2 & ROW_MASK);
                            dst[k] = if ok { pair } else { lit };
                            contracted_total += u64::from(ok);
                        }
                    } else {
                        for k in 0..len {
                            dst[k] = (src_st[k] & START) | lit_hi | ((x + k) as u32);
                        }
                    }
                    pos += len;
                }
            }
        }
    }
    let p12_ns = thread_cpu_ns().saturating_sub(c1);
    let p2_ns = p12_ns.saturating_sub(p1_ns);

    // 3. Measure Walk + Asm on prebuilt tables (exact thread CPU ns)
    type PrebuiltEntry = (Vec<u32>, Box<[u32; 2048]>, Vec<u32>, u32);
    let mut prebuilt: Vec<PrebuiltEntry> = Vec::new();
    for (recs, n, orig_ptr) in blocks {
        let mut counts = [0u32; 256];
        assert!(build_lf_reuse_runs(recs, *n, &mut counts, &mut tt));
        let ranks = select_ranks::<K1, K2>(&counts);
        let mut d = Box::new([0u32; 2048]);
        init_dict_u32::<K1, K2>(&ranks, &mut d);
        seg.prepare_starts_pub(*n, *orig_ptr, SEGMENTS);
        for &r in &seg.starts {
            tt[r as usize] |= START;
        }
        let stride = ranks.hot2_cnt as u32;
        let mut r1_base = [u32::MAX; 256];
        for (c, slot) in r1_base.iter_mut().enumerate() {
            let r1 = u32::from(ranks.rank1[c]);
            if r1 < ranks.hot1_cnt as u32 {
                *slot = (256 + r1 * stride) << ID_SHIFT;
            }
        }
        let mut r2_lut = [u32::MAX; 4096];
        for (c, slot) in r2_lut.iter_mut().enumerate().take(256) {
            let r2 = u32::from(ranks.rank2[c]);
            if r2 < stride {
                *slot = r2 << ID_SHIFT;
            }
        }
        let mut bpos = prefix_starts(&counts);
        let mut pos = 0usize;
        if in_place {
            for &rec in recs {
                let c = (rec >> 8) as usize;
                let len = (rec & 0xFF) as usize;
                let x = bpos[c] as usize;
                bpos[c] = (x + len) as u32;
                let rb = r1_base[c];
                if rb != u32::MAX {
                    for k in 0..len {
                        let i = pos + k;
                        let j = x + k;
                        let e = tt[i];
                        let e2 = tt[j];
                        let r2_hi = r2_lut[(e2 >> ID_SHIFT) as usize];
                        let ok = (r2_hi != u32::MAX) & (j != i);
                        let cand = (e & START) | (rb.wrapping_add(r2_hi)) | (e2 & ROW_MASK);
                        tt[i] = if ok { cand } else { e };
                    }
                }
                pos += len;
            }
            prebuilt.push((tt.clone(), d, seg.starts.clone(), *orig_ptr));
        } else {
            ensure_len(&mut base, *n);
            for &rec in recs {
                let c = (rec >> 8) as usize;
                let len = (rec & 0xFF) as usize;
                let x = bpos[c] as usize;
                bpos[c] = (x + len) as u32;
                let rb = r1_base[c];
                let lit_hi = (c as u32) << ID_SHIFT;
                let dst = &mut base[pos..pos + len];
                let src_st = &tt[pos..pos + len];
                if rb != u32::MAX {
                    let gather = &tt[x..x + len];
                    for k in 0..len {
                        let st = src_st[k] & START;
                        let e2 = gather[k];
                        let r2_hi = r2_lut[(e2 >> ID_SHIFT) as usize];
                        let ok = (r2_hi != u32::MAX) & ((x + k) != (pos + k));
                        let lit = st | lit_hi | ((x + k) as u32);
                        let pair = st | (rb.wrapping_add(r2_hi)) | (e2 & ROW_MASK);
                        dst[k] = if ok { pair } else { lit };
                    }
                } else {
                    for k in 0..len {
                        dst[k] = (src_st[k] & START) | lit_hi | ((x + k) as u32);
                    }
                }
                pos += len;
            }
            prebuilt.push((base.clone(), d, seg.starts.clone(), *orig_ptr));
        }
    }

    let mut steps_total = 0u64;
    let c2 = thread_cpu_ns();
    for _ in 0..reps {
        for (tbl, d, sts, orig_ptr) in &prebuilt {
            seg.starts.clear();
            seg.starts.extend_from_slice(sts);
            steps_total += walk_32lane_u32_fast(tbl, d, *orig_ptr, &mut seg, &mut out);
        }
    }
    let walk_asm_ns = thread_cpu_ns().saturating_sub(c2);

    StageBreakdown {
        pass1_ns_b: p1_ns as f64 / tot_rows as f64,
        pass2_ns_b: p2_ns as f64 / tot_rows as f64,
        walk_ns_b: walk_asm_ns as f64 / tot_rows as f64,
        asm_ns_b: 0.0,
        bytes_per_step: tot_rows as f64 / steps_total.max(1) as f64,
        contract_pct: 100.0 * contracted_total as f64 / tot_rows as f64,
    }
}

pub fn dissect_ctrl_stage_cpu(blocks: &[(Vec<u16>, usize, u32)], reps: usize) -> StageBreakdown {
    let mut tot_rows = 0u64;
    for (_, n, _) in blocks {
        tot_rows += (*n as u64) * (reps as u64);
    }
    let mut tt = Vec::new();
    let mut seg = SafeSegScratch::default();
    let mut out = Vec::with_capacity(900_000);

    let c0 = thread_cpu_ns();
    for _ in 0..reps {
        for (recs, n, _) in blocks {
            let mut counts = [0u32; 256];
            assert!(build_lf_reuse_runs(recs, *n, &mut counts, &mut tt));
        }
    }
    let p1_ns = thread_cpu_ns().saturating_sub(c0);

    let mut prebuilt: Vec<(Vec<u32>, Vec<u32>, u32)> = Vec::new();
    for (recs, n, orig_ptr) in blocks {
        let mut counts = [0u32; 256];
        assert!(build_lf_reuse_runs(recs, *n, &mut counts, &mut tt));
        seg.prepare_starts_pub(*n, *orig_ptr, SEGMENTS);
        for &r in &seg.starts {
            tt[r as usize] |= START;
        }
        prebuilt.push((tt.clone(), seg.starts.clone(), *orig_ptr));
    }
    let mut steps_total = 0u64;
    let c2 = thread_cpu_ns();
    for _ in 0..reps {
        for (tbl, sts, orig_ptr) in &prebuilt {
            seg.starts.clear();
            seg.starts.extend_from_slice(sts);
            steps_total += walk_32lane_1byte_fast(tbl, *orig_ptr, &mut seg, &mut out);
        }
    }
    let walk_asm_ns = thread_cpu_ns().saturating_sub(c2);

    StageBreakdown {
        pass1_ns_b: p1_ns as f64 / tot_rows as f64,
        pass2_ns_b: 0.0,
        walk_ns_b: walk_asm_ns as f64 / tot_rows as f64,
        asm_ns_b: 0.0,
        bytes_per_step: tot_rows as f64 / steps_total.max(1) as f64,
        contract_pct: 0.0,
    }
}
