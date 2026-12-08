#![forbid(unsafe_code)]

//! In-place `START`-guarded `LF^2`/`LF^k` contraction fused with 32-lane `room_segments`
//! (`decoder-composition--segmented-inplace-lfk`).
//!
//! All code is strictly `#![forbid(unsafe_code)]` with zero external dependencies beyond `mibz2`.

use std::time::Instant;

use mibz2::bwt::InverseBwt;
use mibz2::runs::Runs;
use mibz2::Kernels;

pub mod v4;

pub const MAX_UNIFIED_N: usize = 1 << 20;
pub const ROW_MASK: u32 = 0xF_FFFF;
pub const START: u32 = 1 << 31;
pub const ID_SHIFT: u32 = 20;
pub const ID_MASK: u32 = 0x7FF;

pub const LANES: usize = 32;
pub const SEGMENTS: usize = 512;
pub const MIN_SEGMENTED: usize = 4096;
const TILE_BYTES: usize = 256;
const TILE_BUF_U32: usize = TILE_BYTES + 2;
const TILE_BUF_U64: usize = TILE_BYTES + 8;

/// Detailed per-block timing and structural statistics collected when instrumented.
#[derive(Default, Clone, Debug)]
pub struct BlockStats {
    pub blocks: usize,
    pub total_rows: u64,
    pub bailed_blocks: usize,
    pub contracted_rows: u64,
    pub cascade_rows: u64,
    pub walk_steps: u64,
    pub dict_shortcuts: u64,
    pub cascade_slots_used: u64,
    pub rank_ns: u64,
    pub pass1_ns: u64,
    pub mark_ns: u64,
    pub pass2_ns: u64,
    pub walk_ns: u64,
    pub asm_ns: u64,
    pub peak_scratch_bytes: usize,
}

impl BlockStats {
    pub fn merge(&mut self, other: &BlockStats) {
        self.blocks += other.blocks;
        self.total_rows += other.total_rows;
        self.bailed_blocks += other.bailed_blocks;
        self.contracted_rows += other.contracted_rows;
        self.cascade_rows += other.cascade_rows;
        self.walk_steps += other.walk_steps;
        self.dict_shortcuts += other.dict_shortcuts;
        self.cascade_slots_used += other.cascade_slots_used;
        self.rank_ns += other.rank_ns;
        self.pass1_ns += other.pass1_ns;
        self.mark_ns += other.mark_ns;
        self.pass2_ns += other.pass2_ns;
        self.walk_ns += other.walk_ns;
        self.asm_ns += other.asm_ns;
        self.peak_scratch_bytes = self.peak_scratch_bytes.max(other.peak_scratch_bytes);
    }
}

/// Reusable segment scratch for safe 32-lane `room_segments` + reverse assembly.
#[derive(Default)]
pub struct SafeSegScratch {
    pub starts: Vec<u32>,
    pub bufs: Vec<Vec<u8>>,
    pub next: Vec<usize>,
    pub order: Vec<(usize, usize)>,
}

impl SafeSegScratch {
    pub fn bytes_allocated(&self) -> usize {
        self.starts.capacity() * 4
            + self.next.capacity() * std::mem::size_of::<usize>()
            + self.order.capacity() * std::mem::size_of::<(usize, usize)>()
            + self.bufs.capacity() * std::mem::size_of::<Vec<u8>>()
            + self.bufs.iter().map(Vec::capacity).sum::<usize>()
    }

    pub(crate) fn prepare_starts_pub(&mut self, n: usize, orig_ptr: u32, segments: usize) -> usize {
        self.prepare_starts(n, orig_ptr, segments)
    }

    pub(crate) fn prepare_bufs_pub(&mut self, n: usize, ns: usize) {
        self.prepare_bufs(n, ns)
    }

    pub(crate) fn assemble_reversed_pub(&mut self, n: usize, orig_ptr: u32, out: &mut Vec<u8>) {
        self.assemble_reversed(n, orig_ptr, out)
    }

    fn prepare_starts(&mut self, n: usize, orig_ptr: u32, segments: usize) -> usize {
        self.starts.clear();
        let target = segments.saturating_sub(1).min(n);
        let mut x: u64 = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xBF58_476D_1CE4_E5B9;
        let nu = n as u64;
        for _ in 0..target {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            self.starts.push((z % nu) as u32);
        }
        self.starts.push(orig_ptr);
        self.starts.sort_unstable();
        self.starts.dedup();
        self.starts.len()
    }

    fn prepare_bufs(&mut self, n: usize, ns: usize) {
        let cap = (2 * n / ns).max(64) + 64;
        if self.bufs.len() < ns {
            self.bufs.resize_with(ns, Vec::new);
        }
        for b in &mut self.bufs[..ns] {
            b.clear();
            if b.capacity() < cap {
                b.reserve(cap - b.capacity());
            }
        }
        self.next.clear();
        self.next.resize(ns, usize::MAX);
    }

    fn assemble_reversed(&mut self, n: usize, orig_ptr: u32, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(n);
        let start_seg = self
            .starts
            .binary_search(&orig_ptr)
            .expect("orig_ptr must be in starts");
        self.order.clear();
        let mut rem = n;
        let mut seg = start_seg;
        while rem > 0 {
            let len = self.bufs[seg].len().min(rem);
            debug_assert!(len > 0, "empty segment in reverse assembly");
            self.order.push((seg, len));
            rem -= len;
            seg = self.next[seg];
        }
        for &(s, take) in self.order.iter().rev() {
            let src = &self.bufs[s][..take];
            reverse_extend(src, out);
        }
    }
}

#[inline]
fn reverse_extend(src: &[u8], out: &mut Vec<u8>) {
    let mut rem = src;
    while rem.len() >= 8 {
        let (head, tail) = rem.split_at(rem.len() - 8);
        let chunk: [u8; 8] = tail.try_into().unwrap();
        let rev = u64::from_le_bytes(chunk).swap_bytes().to_le_bytes();
        out.extend_from_slice(&rev);
        rem = head;
    }
    for &b in rem.iter().rev() {
        out.push(b);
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

/// Build `tt[i] = ((c as u32) << 20) | LF(i)` sequentially from `ll` with 8-byte run-skipping.
pub fn build_lf_packed_safe(ll: &[u8], counts: &[u32; 256], tt: &mut Vec<u32>) -> bool {
    let n = ll.len();
    if n >= MAX_UNIFIED_N || counts.iter().map(|&c| c as usize).sum::<usize>() != n {
        return false;
    }
    let mut bpos = prefix_starts(counts);
    let mut lim = [0u32; 256];
    for b in 0..256 {
        lim[b] = bpos[b].wrapping_add(counts[b]);
    }
    tt.clear();
    tt.resize(n, 0);
    let mut i = 0usize;
    while i + 8 <= n {
        let chunk: [u8; 8] = ll[i..i + 8].try_into().unwrap();
        let w = u64::from_le_bytes(chunk);
        if w == w.rotate_left(8) {
            let c = chunk[0] as usize;
            let s = bpos[c];
            bpos[c] = s.wrapping_add(8);
            let bv = ((c as u32) << ID_SHIFT) | s;
            let dst = &mut tt[i..i + 8];
            dst[0] = bv;
            dst[1] = bv + 1;
            dst[2] = bv + 2;
            dst[3] = bv + 3;
            dst[4] = bv + 4;
            dst[5] = bv + 5;
            dst[6] = bv + 6;
            dst[7] = bv + 7;
        } else {
            let dst = &mut tt[i..i + 8];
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
        tt[i] = ((c as u32) << ID_SHIFT) | s;
        i += 1;
    }
    bpos == lim
}

/// Build `tt[i] = ((c as u32) << 20) | LF(i)` and `counts` directly from `Runs::records()`.
pub fn build_lf_packed_from_runs(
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
    tt.clear();
    tt.resize(n, 0);
    let mut pos = 0usize;
    for &rec in records {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xFF) as usize;
        let s = bpos[c];
        bpos[c] = s + len as u32;
        let base = ((c as u32) << ID_SHIFT) | s;
        let dst = &mut tt[pos..pos + len];
        for (k, slot) in dst.iter_mut().enumerate() {
            *slot = base + k as u32;
        }
        pos += len;
    }
    pos == n
}

/// Plain 1-step backward walk on `tt[i] = ((c as u32) << 20) | LF(i)` (for short blocks `< MIN_SEGMENTED`).
pub fn walk_back_plain_packed(tt: &[u32], orig_ptr: u32, out: &mut Vec<u8>) {
    let n = tt.len();
    out.clear();
    out.resize(n, 0);
    let mut row = orig_ptr as usize;
    for pos in (0..n).rev() {
        let q = tt[row];
        out[pos] = ((q >> ID_SHIFT) & 0xFF) as u8;
        row = (q & ROW_MASK) as usize;
    }
}

/// Safe 32-lane 1-byte `room_segments` on `tt[i] = (START?) | ((c as u32) << 20) | LF(i)`.
fn walk_32lane_1byte(
    tt: &[u32],
    orig_ptr: u32,
    seg: &mut SafeSegScratch,
    out: &mut Vec<u8>,
) -> (u64, u64, u64) {
    let t_walk = Instant::now();
    let n = tt.len();
    let ns = seg.starts.len();
    seg.prepare_bufs(n, ns);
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

    let walk_ns = t_walk.elapsed().as_nanos() as u64;
    let t_asm = Instant::now();
    seg.assemble_reversed(n, orig_ptr, out);
    let asm_ns = t_asm.elapsed().as_nanos() as u64;
    (steps_total, walk_ns, asm_ns)
}

/// Safe 32-lane branchless `dict_u32` (`len in {1, 2}`) `room_segments`.
/// `dict_u32[id] = (len << 16) | (b1 << 8) | b0`.
fn walk_32lane_u32(
    tt: &[u32],
    dict_u32: &[u32; 2048],
    orig_ptr: u32,
    seg: &mut SafeSegScratch,
    out: &mut Vec<u8>,
) -> (u64, u64, u64) {
    let t_walk = Instant::now();
    let n = tt.len();
    let ns = seg.starts.len();
    seg.prepare_bufs(n, ns);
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
        const BATCH_STEPS: usize = TILE_BYTES / 2; // 128 steps -> max 256 bytes <= TILE_BUF_U32 - 2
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
                        tile[k][o] = w as u8;
                        tile[k][o + 1] = (w >> 8) as u8;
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

    let walk_ns = t_walk.elapsed().as_nanos() as u64;
    let t_asm = Instant::now();
    seg.assemble_reversed(n, orig_ptr, out);
    let asm_ns = t_asm.elapsed().as_nanos() as u64;
    (steps_total, walk_ns, asm_ns)
}

/// Safe 32-lane branchless `dict_u64` (`len in 1..=7`) `room_segments`.
/// `dict_u64[id] = (len << 56) | bytes_le_56`.
fn walk_32lane_u64<const WMAX: usize>(
    tt: &[u32],
    dict_u64: &[u64; 2048],
    orig_ptr: u32,
    seg: &mut SafeSegScratch,
    out: &mut Vec<u8>,
) -> (u64, u64, u64) {
    const { assert!(WMAX >= 2 && WMAX <= 7) };
    let t_walk = Instant::now();
    let n = tt.len();
    let ns = seg.starts.len();
    seg.prepare_bufs(n, ns);
    let mut rows = [0u32; LANES];
    let mut lane_seg = [usize::MAX; LANES];
    let mut queued = 0usize;
    let mut active = 0usize;
    let mut steps_total = 0u64;

    let emit_start = |q: u32, buf: &mut Vec<u8>| {
        let id = ((q >> ID_SHIFT) & ID_MASK) as usize;
        let w = dict_u64[id];
        let len = (w >> 56) as usize;
        let bytes = w.to_le_bytes();
        buf.extend_from_slice(&bytes[..len]);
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
                let bytes = w.to_le_bytes();
                seg.bufs[s_id].extend_from_slice(&bytes[..len]);
                rows[k] = q & ROW_MASK;
                steps_total += 1;
            }
        }
    }

    let walk_ns = t_walk.elapsed().as_nanos() as u64;
    let t_asm = Instant::now();
    seg.assemble_reversed(n, orig_ptr, out);
    let asm_ns = t_asm.elapsed().as_nanos() as u64;
    (steps_total, walk_ns, asm_ns)
}

struct AsymRanks<const K1: usize, const K2: usize> {
    hot1_cnt: usize,
    hot2_cnt: usize,
    hot1_sum: u64,
    rank1: [u8; 256],
    rank2: [u8; 256],
    hot1_bytes: [u8; K1],
    hot2_bytes: [u8; K2],
}

/// Select top `K1` first-byte and top `K2` second-byte rankings from `counts`.
fn select_asym_ranks<const K1: usize, const K2: usize>(counts: &[u32; 256]) -> AsymRanks<K1, K2> {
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
    AsymRanks {
        hot1_cnt,
        hot2_cnt,
        hot1_sum,
        rank1,
        rank2,
        hot1_bytes,
        hot2_bytes,
    }
}

fn init_dict_u32_pairs<const K1: usize, const K2: usize>(
    ranks: &AsymRanks<K1, K2>,
    dict: &mut [u32; 2048],
) {
    for c in 0..256u32 {
        dict[c as usize] = (1u32 << 16) | c;
    }
    for (r1, &b0) in ranks.hot1_bytes.iter().enumerate().take(ranks.hot1_cnt) {
        let c0 = u32::from(b0);
        let base_id = 256 + r1 * ranks.hot2_cnt;
        for (r2, &b1) in ranks.hot2_bytes.iter().enumerate().take(ranks.hot2_cnt) {
            let c1 = u32::from(b1);
            // Backward walk emits c0 first, then c1!
            dict[base_id + r2] = (2u32 << 16) | (c1 << 8) | c0;
        }
    }
}

fn init_dict_u64_pairs<const K1: usize, const K2: usize>(
    ranks: &AsymRanks<K1, K2>,
    dict: &mut [u64; 2048],
) {
    for c in 0..256u64 {
        dict[c as usize] = (1u64 << 56) | c;
    }
    for (r1, &b0) in ranks.hot1_bytes.iter().enumerate().take(ranks.hot1_cnt) {
        let c0 = u64::from(b0);
        let base_id = 256 + r1 * ranks.hot2_cnt;
        for (r2, &b1) in ranks.hot2_bytes.iter().enumerate().take(ranks.hot2_cnt) {
            let c1 = u64::from(b1);
            dict[base_id + r2] = (2u64 << 56) | (c1 << 8) | c0;
        }
    }
}

/// Control 1: Matched `#![forbid(unsafe_code)]` 32-lane `Segmented` (`build_lf` + `room_segments`).
#[derive(Default)]
pub struct CtrlSafeSeg32 {
    pub tt: Vec<u32>,
    pub seg: SafeSegScratch,
    pub stats: BlockStats,
}

impl CtrlSafeSeg32 {
    pub fn invert_instrumented(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        let n = ll.len();
        let t1 = Instant::now();
        assert!(build_lf_packed_safe(ll, counts, &mut self.tt));
        let pass1_ns = t1.elapsed().as_nanos() as u64;
        self.finish_from_tt(n, orig_ptr, out, pass1_ns);
    }

    pub fn invert_runs_instrumented(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut counts = [0u32; 256];
        let t1 = Instant::now();
        if !build_lf_packed_from_runs(records, n, &mut counts, &mut self.tt) {
            return false;
        }
        let pass1_ns = t1.elapsed().as_nanos() as u64;
        self.finish_from_tt(n, orig_ptr, out, pass1_ns);
        true
    }

    fn finish_from_tt(&mut self, n: usize, orig_ptr: u32, out: &mut Vec<u8>, pass1_ns: u64) {
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        self.stats.pass1_ns += pass1_ns;
        if n < MIN_SEGMENTED {
            let tw = Instant::now();
            walk_back_plain_packed(&self.tt, orig_ptr, out);
            self.stats.walk_ns += tw.elapsed().as_nanos() as u64;
            self.stats.walk_steps += n as u64;
            return;
        }
        let tm = Instant::now();
        self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.tt[r as usize] |= START;
        }
        self.stats.mark_ns += tm.elapsed().as_nanos() as u64;
        let (steps, walk_ns, asm_ns) = walk_32lane_1byte(&self.tt, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        self.stats.walk_ns += walk_ns;
        self.stats.asm_ns += asm_ns;
        let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated();
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
    }
}

impl InverseBwt for CtrlSafeSeg32 {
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

/// Variant V1: Two-array (`lf1` + `base`) asymmetric `Hot-K1 x K2` `LF^2` + safe 32-lane walk.
pub struct V1TwoArrAsym<const K1: usize, const K2: usize> {
    pub lf1: Vec<u32>,
    pub base: Vec<u32>,
    pub dict: Box<[u32; 2048]>,
    pub seg: SafeSegScratch,
    pub stats: BlockStats,
}

impl<const K1: usize, const K2: usize> Default for V1TwoArrAsym<K1, K2> {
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

impl<const K1: usize, const K2: usize> V1TwoArrAsym<K1, K2> {
    pub fn invert_instrumented(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        let n = ll.len();
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        if !(MIN_SEGMENTED..MAX_UNIFIED_N).contains(&n) {
            let t1 = Instant::now();
            assert!(build_lf_packed_safe(ll, counts, &mut self.base));
            self.stats.pass1_ns += t1.elapsed().as_nanos() as u64;
            let tw = Instant::now();
            walk_back_plain_packed(&self.base, orig_ptr, out);
            self.stats.walk_ns += tw.elapsed().as_nanos() as u64;
            self.stats.walk_steps += n as u64;
            return;
        }

        let tr = Instant::now();
        let ranks = select_asym_ranks::<K1, K2>(counts);
        let (hot1_cnt, hot2_cnt, hot1_sum) = (ranks.hot1_cnt, ranks.hot2_cnt, ranks.hot1_sum);
        let (rank1, rank2) = (&ranks.rank1, &ranks.rank2);
        // Entropy bailout guard: require top-K1 bytes to cover >= 55% of block
        if hot1_cnt == 0 || hot2_cnt == 0 || hot1_sum * 100 < (n as u64) * 55 {
            self.stats.rank_ns += tr.elapsed().as_nanos() as u64;
            self.stats.bailed_blocks += 1;
            let t1 = Instant::now();
            assert!(build_lf_packed_safe(ll, counts, &mut self.base));
            self.stats.pass1_ns += t1.elapsed().as_nanos() as u64;
            let tm = Instant::now();
            self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.base[r as usize] |= START;
            }
            self.stats.mark_ns += tm.elapsed().as_nanos() as u64;
            let (steps, walk_ns, asm_ns) =
                walk_32lane_1byte(&self.base, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            self.stats.walk_ns += walk_ns;
            self.stats.asm_ns += asm_ns;
            let scratch = self.base.capacity() * 4 + self.seg.bytes_allocated() + 8192;
            self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
            return;
        }
        init_dict_u32_pairs::<K1, K2>(&ranks, &mut self.dict);
        self.stats.dict_shortcuts += (hot1_cnt * hot2_cnt) as u64;
        self.stats.rank_ns += tr.elapsed().as_nanos() as u64;

        // Pass 1: build lf1[i] = (rank2[c] << 20) | LF(i)
        let t1 = Instant::now();
        let starts = prefix_starts(counts);
        self.lf1.clear();
        self.lf1.resize(n, 0);
        {
            let mut bpos = starts;
            let lf1 = &mut self.lf1;
            let mut i = 0usize;
            while i + 8 <= n {
                let chunk: [u8; 8] = ll[i..i + 8].try_into().unwrap();
                let w = u64::from_le_bytes(chunk);
                if w == w.rotate_left(8) {
                    let c = chunk[0] as usize;
                    let s = bpos[c];
                    bpos[c] = s + 8;
                    let bv = (u32::from(rank2[c]) << ID_SHIFT) | s;
                    let dst = &mut lf1[i..i + 8];
                    dst[0] = bv;
                    dst[1] = bv + 1;
                    dst[2] = bv + 2;
                    dst[3] = bv + 3;
                    dst[4] = bv + 4;
                    dst[5] = bv + 5;
                    dst[6] = bv + 6;
                    dst[7] = bv + 7;
                } else {
                    let dst = &mut lf1[i..i + 8];
                    for k in 0..8 {
                        let c = chunk[k] as usize;
                        let s = bpos[c];
                        bpos[c] = s + 1;
                        dst[k] = (u32::from(rank2[c]) << ID_SHIFT) | s;
                    }
                }
                i += 8;
            }
            while i < n {
                let c = ll[i] as usize;
                let s = bpos[c];
                bpos[c] = s + 1;
                lf1[i] = (u32::from(rank2[c]) << ID_SHIFT) | s;
                i += 1;
            }
        }
        self.stats.pass1_ns += t1.elapsed().as_nanos() as u64;

        // Mark START on lf1 before Pass 2!
        let tm = Instant::now();
        self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.lf1[r as usize] |= START;
        }
        self.stats.mark_ns += tm.elapsed().as_nanos() as u64;

        // Pass 2: asymmetric Hot-K1 gather from lf1 into base
        let t2 = Instant::now();
        self.base.clear();
        self.base.resize(n, 0);
        let stride = hot2_cnt as u32;
        let mut r1_base = [u32::MAX; 256];
        for c in 0..256 {
            let r1 = u32::from(rank1[c]);
            if r1 < hot1_cnt as u32 {
                r1_base[c] = (256 + r1 * stride) << ID_SHIFT;
            }
        }
        let mut contracted = 0u64;
        {
            let mut bpos = starts;
            let lf1 = &self.lf1;
            let base = &mut self.base;
            let mut i = 0usize;
            while i + 8 <= n {
                let chunk: [u8; 8] = ll[i..i + 8].try_into().unwrap();
                let w = u64::from_le_bytes(chunk);
                if w == w.rotate_left(8) {
                    let c = chunk[0] as usize;
                    let x = bpos[c] as usize;
                    bpos[c] = (x + 8) as u32;
                    let rb = r1_base[c];
                    let dst = &mut base[i..i + 8];
                    let src_lf = &lf1[i..i + 8];
                    if rb != u32::MAX {
                        let gather = &lf1[x..x + 8];
                        let lit_hi = (c as u32) << ID_SHIFT;
                        for k in 0..8 {
                            let st = src_lf[k] & START;
                            let e2 = gather[k];
                            let r2 = e2 >> ID_SHIFT; // >= 2048 if START set, or == 255 if cold!
                            if (e2 & START) == 0 && r2 < stride && (x + k) != (i + k) {
                                dst[k] = st | (rb + (r2 << ID_SHIFT)) | (e2 & ROW_MASK);
                                contracted += 1;
                            } else {
                                dst[k] = st | lit_hi | ((x + k) as u32);
                            }
                        }
                    } else {
                        let lit_hi = (c as u32) << ID_SHIFT;
                        for k in 0..8 {
                            dst[k] = (src_lf[k] & START) | lit_hi | ((x + k) as u32);
                        }
                    }
                } else {
                    let dst = &mut base[i..i + 8];
                    let src_lf = &lf1[i..i + 8];
                    for k in 0..8 {
                        let c = chunk[k] as usize;
                        let x = bpos[c] as usize;
                        bpos[c] = (x + 1) as u32;
                        let st = src_lf[k] & START;
                        let rb = r1_base[c];
                        if rb != u32::MAX && x != (i + k) {
                            let e2 = lf1[x];
                            let r2 = e2 >> ID_SHIFT;
                            if (e2 & START) == 0 && r2 < stride {
                                dst[k] = st | (rb + (r2 << ID_SHIFT)) | (e2 & ROW_MASK);
                                contracted += 1;
                                continue;
                            }
                        }
                        dst[k] = st | ((c as u32) << ID_SHIFT) | (x as u32);
                    }
                }
                i += 8;
            }
            while i < n {
                let c = ll[i] as usize;
                let x = bpos[c] as usize;
                bpos[c] = (x + 1) as u32;
                let st = lf1[i] & START;
                let rb = r1_base[c];
                if rb != u32::MAX && x != i {
                    let e2 = lf1[x];
                    let r2 = e2 >> ID_SHIFT;
                    if (e2 & START) == 0 && r2 < stride {
                        base[i] = st | (rb + (r2 << ID_SHIFT)) | (e2 & ROW_MASK);
                        contracted += 1;
                        i += 1;
                        continue;
                    }
                }
                base[i] = st | ((c as u32) << ID_SHIFT) | (x as u32);
                i += 1;
            }
        }
        self.stats.contracted_rows += contracted;
        self.stats.pass2_ns += t2.elapsed().as_nanos() as u64;

        let (steps, walk_ns, asm_ns) =
            walk_32lane_u32(&self.base, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        self.stats.walk_ns += walk_ns;
        self.stats.asm_ns += asm_ns;
        let scratch =
            self.lf1.capacity() * 4 + self.base.capacity() * 4 + self.seg.bytes_allocated() + 8192;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
    }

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
        // Reuse ll-free runs pass by building lf1 directly from records then Pass 2 over records!
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        if n < MIN_SEGMENTED {
            let t1 = Instant::now();
            if !build_lf_packed_from_runs(records, n, &mut counts, &mut self.base) {
                return false;
            }
            self.stats.pass1_ns += t1.elapsed().as_nanos() as u64;
            let tw = Instant::now();
            walk_back_plain_packed(&self.base, orig_ptr, out);
            self.stats.walk_ns += tw.elapsed().as_nanos() as u64;
            self.stats.walk_steps += n as u64;
            return true;
        }

        let tr = Instant::now();
        let ranks = select_asym_ranks::<K1, K2>(&counts);
        let (hot1_cnt, hot2_cnt, hot1_sum) = (ranks.hot1_cnt, ranks.hot2_cnt, ranks.hot1_sum);
        let (rank1, rank2) = (&ranks.rank1, &ranks.rank2);
        if hot1_cnt == 0 || hot2_cnt == 0 || hot1_sum * 100 < (n as u64) * 55 {
            self.stats.rank_ns += tr.elapsed().as_nanos() as u64;
            self.stats.bailed_blocks += 1;
            let t1 = Instant::now();
            assert!(build_lf_packed_from_runs(
                records,
                n,
                &mut counts,
                &mut self.base
            ));
            self.stats.pass1_ns += t1.elapsed().as_nanos() as u64;
            let tm = Instant::now();
            self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.base[r as usize] |= START;
            }
            self.stats.mark_ns += tm.elapsed().as_nanos() as u64;
            let (steps, walk_ns, asm_ns) =
                walk_32lane_1byte(&self.base, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            self.stats.walk_ns += walk_ns;
            self.stats.asm_ns += asm_ns;
            return true;
        }
        init_dict_u32_pairs::<K1, K2>(&ranks, &mut self.dict);
        self.stats.dict_shortcuts += (hot1_cnt * hot2_cnt) as u64;
        self.stats.rank_ns += tr.elapsed().as_nanos() as u64;

        let t1 = Instant::now();
        let starts = prefix_starts(&counts);
        self.lf1.clear();
        self.lf1.resize(n, 0);
        {
            let mut bpos = starts;
            let mut pos = 0usize;
            for &rec in records {
                let c = (rec >> 8) as usize;
                let len = (rec & 0xFF) as usize;
                let s = bpos[c];
                bpos[c] = s + len as u32;
                let base_v = (u32::from(rank2[c]) << ID_SHIFT) | s;
                let dst = &mut self.lf1[pos..pos + len];
                for (k, slot) in dst.iter_mut().enumerate() {
                    *slot = base_v + k as u32;
                }
                pos += len;
            }
        }
        self.stats.pass1_ns += t1.elapsed().as_nanos() as u64;

        let tm = Instant::now();
        self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.lf1[r as usize] |= START;
        }
        self.stats.mark_ns += tm.elapsed().as_nanos() as u64;

        let t2 = Instant::now();
        self.base.clear();
        self.base.resize(n, 0);
        let stride = hot2_cnt as u32;
        let mut r1_base = [u32::MAX; 256];
        for c in 0..256 {
            let r1 = u32::from(rank1[c]);
            if r1 < hot1_cnt as u32 {
                r1_base[c] = (256 + r1 * stride) << ID_SHIFT;
            }
        }
        let mut contracted = 0u64;
        {
            let mut bpos = starts;
            let lf1 = &self.lf1;
            let base = &mut self.base;
            let mut pos = 0usize;
            for &rec in records {
                let c = (rec >> 8) as usize;
                let len = (rec & 0xFF) as usize;
                let x = bpos[c] as usize;
                bpos[c] = (x + len) as u32;
                let rb = r1_base[c];
                let lit_hi = (c as u32) << ID_SHIFT;
                let dst = &mut base[pos..pos + len];
                let src_lf = &lf1[pos..pos + len];
                if rb != u32::MAX {
                    let gather = &lf1[x..x + len];
                    for k in 0..len {
                        let st = src_lf[k] & START;
                        let e2 = gather[k];
                        let r2 = e2 >> ID_SHIFT;
                        if (e2 & START) == 0 && r2 < stride && (x + k) != (pos + k) {
                            dst[k] = st | (rb + (r2 << ID_SHIFT)) | (e2 & ROW_MASK);
                            contracted += 1;
                        } else {
                            dst[k] = st | lit_hi | ((x + k) as u32);
                        }
                    }
                } else {
                    for k in 0..len {
                        dst[k] = (src_lf[k] & START) | lit_hi | ((x + k) as u32);
                    }
                }
                pos += len;
            }
        }
        self.stats.contracted_rows += contracted;
        self.stats.pass2_ns += t2.elapsed().as_nanos() as u64;

        let (steps, walk_ns, asm_ns) =
            walk_32lane_u32(&self.base, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        self.stats.walk_ns += walk_ns;
        self.stats.asm_ns += asm_ns;
        let scratch =
            self.lf1.capacity() * 4 + self.base.capacity() * 4 + self.seg.bytes_allocated() + 8192;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
        true
    }
}

impl<const K1: usize, const K2: usize> InverseBwt for V1TwoArrAsym<K1, K2> {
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

/// Variant V2: Zero-extra-array (`+0 B` on `tt`) in-place `START`-guarded `LF^2` + safe 32-lane walk.
pub struct V2InPlaceLf2<const K1: usize, const K2: usize> {
    pub tt: Vec<u32>,
    pub dict: Box<[u32; 2048]>,
    pub seg: SafeSegScratch,
    pub stats: BlockStats,
}

impl<const K1: usize, const K2: usize> Default for V2InPlaceLf2<K1, K2> {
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

impl<const K1: usize, const K2: usize> V2InPlaceLf2<K1, K2> {
    fn run_after_pass1(
        &mut self,
        counts: &[u32; 256],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        pass1_ns: u64,
    ) {
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        self.stats.pass1_ns += pass1_ns;
        if n < MIN_SEGMENTED {
            let tw = Instant::now();
            walk_back_plain_packed(&self.tt, orig_ptr, out);
            self.stats.walk_ns += tw.elapsed().as_nanos() as u64;
            self.stats.walk_steps += n as u64;
            return;
        }

        let tr = Instant::now();
        let ranks = select_asym_ranks::<K1, K2>(counts);
        let (hot1_cnt, hot2_cnt, hot1_sum) = (ranks.hot1_cnt, ranks.hot2_cnt, ranks.hot1_sum);
        let (rank1, rank2) = (&ranks.rank1, &ranks.rank2);
        if hot1_cnt == 0 || hot2_cnt == 0 || hot1_sum * 100 < (n as u64) * 55 {
            self.stats.rank_ns += tr.elapsed().as_nanos() as u64;
            self.stats.bailed_blocks += 1;
            let tm = Instant::now();
            self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.tt[r as usize] |= START;
            }
            self.stats.mark_ns += tm.elapsed().as_nanos() as u64;
            let (steps, walk_ns, asm_ns) =
                walk_32lane_1byte(&self.tt, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            self.stats.walk_ns += walk_ns;
            self.stats.asm_ns += asm_ns;
            let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated() + 8192;
            self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
            return;
        }
        init_dict_u32_pairs::<K1, K2>(&ranks, &mut self.dict);
        self.stats.dict_shortcuts += (hot1_cnt * hot2_cnt) as u64;
        self.stats.rank_ns += tr.elapsed().as_nanos() as u64;

        let tm = Instant::now();
        self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.tt[r as usize] |= START;
        }
        self.stats.mark_ns += tm.elapsed().as_nanos() as u64;

        // Pass 2: IN-PLACE scan over tt[0..n] (zero second 4n array!)
        let t2 = Instant::now();
        let stride = hot2_cnt as u32;
        let mut r1_base = [u32::MAX; 256];
        for c in 0..256 {
            let r1 = u32::from(rank1[c]);
            if r1 < hot1_cnt as u32 {
                r1_base[c] = (256 + r1 * stride) << ID_SHIFT;
            }
        }
        let mut contracted = 0u64;
        let tt = &mut self.tt;
        for i in 0..n {
            let e = tt[i];
            let c0 = ((e >> ID_SHIFT) & ID_MASK) as usize;
            let rb = r1_base[c0];
            if rb == u32::MAX {
                continue;
            }
            let j = (e & ROW_MASK) as usize;
            if j == i {
                continue;
            }
            let e2 = tt[j];
            if (e2 & START) != 0 {
                continue;
            }
            let id1 = (e2 >> ID_SHIFT) as usize;
            if id1 < 256 {
                let r2 = u32::from(rank2[id1]);
                if r2 < stride {
                    tt[i] = (e & START) | (rb + (r2 << ID_SHIFT)) | (e2 & ROW_MASK);
                    contracted += 1;
                }
            }
        }
        self.stats.contracted_rows += contracted;
        self.stats.pass2_ns += t2.elapsed().as_nanos() as u64;

        let (steps, walk_ns, asm_ns) =
            walk_32lane_u32(&self.tt, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        self.stats.walk_ns += walk_ns;
        self.stats.asm_ns += asm_ns;
        let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated() + 8192;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
    }

    pub fn invert_instrumented(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        let t1 = Instant::now();
        assert!(build_lf_packed_safe(ll, counts, &mut self.tt));
        let pass1_ns = t1.elapsed().as_nanos() as u64;
        self.run_after_pass1(counts, ll.len(), orig_ptr, out, pass1_ns);
    }

    pub fn invert_runs_instrumented(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut counts = [0u32; 256];
        let t1 = Instant::now();
        if !build_lf_packed_from_runs(records, n, &mut counts, &mut self.tt) {
            return false;
        }
        let pass1_ns = t1.elapsed().as_nanos() as u64;
        self.run_after_pass1(&counts, n, orig_ptr, out, pass1_ns);
        true
    }
}

impl<const K1: usize, const K2: usize> InverseBwt for V2InPlaceLf2<K1, K2> {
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

const CACHE_SIZE: usize = 2048;
const CACHE_MASK: usize = CACHE_SIZE - 1;
const SEEN_WORDS: usize = 64; // 64 * 64 = 4096 bits = 512 B L1d seen filter

/// Variant V3: Zero-extra-array (`+0 B` on `tt`) in-place `START`-guarded `LF^2..LF^WMAX` cascade
/// into `16 KiB` L1d `dict_u64` + `8 KiB` direct-mapped `(r1, id1)` cache.
pub struct V3InPlaceCascade<
    const K1: usize,
    const K2: usize,
    const WMAX: usize,
    const SEEN_GATE: bool,
> {
    pub tt: Vec<u32>,
    pub dict: Box<[u64; 2048]>,
    pub cache: Box<[u32; CACHE_SIZE]>,
    pub seg: SafeSegScratch,
    pub stats: BlockStats,
}

impl<const K1: usize, const K2: usize, const WMAX: usize, const SEEN_GATE: bool> Default
    for V3InPlaceCascade<K1, K2, WMAX, SEEN_GATE>
{
    fn default() -> Self {
        const { assert!(WMAX >= 3 && WMAX <= 7) };
        const { assert!(256 + K1 * K2 < 2048) };
        Self {
            tt: Vec::new(),
            dict: Box::new([0u64; 2048]),
            cache: Box::new([0u32; CACHE_SIZE]),
            seg: SafeSegScratch::default(),
            stats: BlockStats::default(),
        }
    }
}

impl<const K1: usize, const K2: usize, const WMAX: usize, const SEEN_GATE: bool>
    V3InPlaceCascade<K1, K2, WMAX, SEEN_GATE>
{
    fn run_after_pass1(
        &mut self,
        counts: &[u32; 256],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        pass1_ns: u64,
    ) {
        self.stats.blocks += 1;
        self.stats.total_rows += n as u64;
        self.stats.pass1_ns += pass1_ns;
        if n < MIN_SEGMENTED {
            let tw = Instant::now();
            walk_back_plain_packed(&self.tt, orig_ptr, out);
            self.stats.walk_ns += tw.elapsed().as_nanos() as u64;
            self.stats.walk_steps += n as u64;
            return;
        }

        let tr = Instant::now();
        let ranks = select_asym_ranks::<K1, K2>(counts);
        let (hot1_cnt, hot2_cnt, hot1_sum) = (ranks.hot1_cnt, ranks.hot2_cnt, ranks.hot1_sum);
        let (rank1, rank2) = (&ranks.rank1, &ranks.rank2);
        if hot1_cnt == 0 || hot2_cnt == 0 || hot1_sum * 100 < (n as u64) * 55 {
            self.stats.rank_ns += tr.elapsed().as_nanos() as u64;
            self.stats.bailed_blocks += 1;
            let tm = Instant::now();
            self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
            for &r in &self.seg.starts {
                self.tt[r as usize] |= START;
            }
            self.stats.mark_ns += tm.elapsed().as_nanos() as u64;
            let (steps, walk_ns, asm_ns) =
                walk_32lane_1byte(&self.tt, orig_ptr, &mut self.seg, out);
            self.stats.walk_steps += steps;
            self.stats.walk_ns += walk_ns;
            self.stats.asm_ns += asm_ns;
            let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated() + 16384 + 8192;
            self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
            return;
        }
        init_dict_u64_pairs::<K1, K2>(&ranks, &mut self.dict);
        let pair_end = 256 + hot1_cnt * hot2_cnt;
        self.cache.fill(0);
        self.stats.rank_ns += tr.elapsed().as_nanos() as u64;

        let tm = Instant::now();
        self.seg.prepare_starts(n, orig_ptr, SEGMENTS);
        for &r in &self.seg.starts {
            self.tt[r as usize] |= START;
        }
        self.stats.mark_ns += tm.elapsed().as_nanos() as u64;

        let t2 = Instant::now();
        let stride = hot2_cnt as u32;
        let mut r1_base = [u32::MAX; 256];
        for c in 0..256 {
            let r1 = u32::from(rank1[c]);
            if r1 < hot1_cnt as u32 {
                r1_base[c] = (256 + r1 * stride) << ID_SHIFT;
            }
        }
        let mut next_id = pair_end;
        let mut seen = [0u64; SEEN_WORDS];
        let mut contracted = 0u64;
        let mut cascaded = 0u64;
        let tt = &mut self.tt;
        let dict = &mut self.dict;
        let cache = &mut self.cache;

        for i in 0..n {
            let e = tt[i];
            let c0 = ((e >> ID_SHIFT) & ID_MASK) as usize;
            let rb = r1_base[c0];
            if rb == u32::MAX {
                continue;
            }
            let j = (e & ROW_MASK) as usize;
            if j == i {
                continue;
            }
            let e2 = tt[j];
            if (e2 & START) != 0 {
                continue;
            }
            let id1 = (e2 >> ID_SHIFT) as usize;
            if id1 < 256 {
                let r2 = u32::from(rank2[id1]);
                if r2 < stride {
                    tt[i] = (e & START) | (rb + (r2 << ID_SHIFT)) | (e2 & ROW_MASK);
                    contracted += 1;
                }
            } else {
                // Cascade: tt[j] was already contracted (len >= 2)!
                let w1 = dict[id1];
                let len1 = (w1 >> 56) as usize;
                if len1 < WMAX {
                    let r1 = u32::from(rank1[c0]);
                    // key fits in 16 bits: (r1: 5 bits) << 11 | (id1: 11 bits)
                    let key = (r1 << 11) | (id1 as u32);
                    let h = ((key.wrapping_mul(0x9E37_79B1)) >> 21) as usize & CACHE_MASK;
                    let slot = cache[h];
                    if (slot >> 16) == key && (slot & 0xFFFF) != 0 {
                        let new_id = slot & 0xFFFF;
                        tt[i] = (e & START) | (new_id << ID_SHIFT) | (e2 & ROW_MASK);
                        contracted += 1;
                        cascaded += 1;
                    } else if next_id < 2048 {
                        let allow = if SEEN_GATE {
                            let sb = ((key.wrapping_mul(0x85EB_CA6B)) >> 20) as usize & 4095;
                            let word = sb >> 6;
                            let bit = 1u64 << (sb & 63);
                            let was_seen = (seen[word] & bit) != 0;
                            seen[word] |= bit;
                            was_seen
                        } else {
                            true
                        };
                        if allow {
                            let new_id = next_id;
                            next_id += 1;
                            let new_bytes = (c0 as u64) | ((w1 & 0x00FF_FFFF_FFFF_FFFF) << 8);
                            let new_len = (len1 + 1) as u64;
                            dict[new_id] = (new_len << 56) | new_bytes;
                            cache[h] = (key << 16) | (new_id as u32);
                            tt[i] = (e & START) | ((new_id as u32) << ID_SHIFT) | (e2 & ROW_MASK);
                            contracted += 1;
                            cascaded += 1;
                        }
                    }
                }
            }
        }
        self.stats.contracted_rows += contracted;
        self.stats.cascade_rows += cascaded;
        self.stats.dict_shortcuts += (next_id - 256) as u64;
        self.stats.cascade_slots_used += (next_id - pair_end) as u64;
        self.stats.pass2_ns += t2.elapsed().as_nanos() as u64;

        let (steps, walk_ns, asm_ns) =
            walk_32lane_u64::<WMAX>(&self.tt, &self.dict, orig_ptr, &mut self.seg, out);
        self.stats.walk_steps += steps;
        self.stats.walk_ns += walk_ns;
        self.stats.asm_ns += asm_ns;
        let scratch = self.tt.capacity() * 4 + self.seg.bytes_allocated() + 16384 + 8192;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
    }

    pub fn invert_instrumented(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        let t1 = Instant::now();
        assert!(build_lf_packed_safe(ll, counts, &mut self.tt));
        let pass1_ns = t1.elapsed().as_nanos() as u64;
        self.run_after_pass1(counts, ll.len(), orig_ptr, out, pass1_ns);
    }

    pub fn invert_runs_instrumented(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut counts = [0u32; 256];
        let t1 = Instant::now();
        if !build_lf_packed_from_runs(records, n, &mut counts, &mut self.tt) {
            return false;
        }
        let pass1_ns = t1.elapsed().as_nanos() as u64;
        self.run_after_pass1(&counts, n, orig_ptr, out, pass1_ns);
        true
    }
}

impl<const K1: usize, const K2: usize, const WMAX: usize, const SEEN_GATE: bool> InverseBwt
    for V3InPlaceCascade<K1, K2, WMAX, SEEN_GATE>
{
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

/// Stage 0 Theorem 1 exhaustive + seeded verifier over finite bijections (including multi-cycle,
/// periodic, fixed-point, adjacent-START, forward & backward in-place cascading).
pub fn verify_theorem1_bijections() -> (usize, usize) {
    let mut exhaustive_checks = 0usize;
    let mut perm = Vec::new();
    for n in 1..=7usize {
        perm.clear();
        perm.extend(0..n);
        loop {
            // Deterministic labels L[x] in 0..=3 (small alphabet to force repeats)
            let labels: Vec<u8> = (0..n).map(|x| ((x * 3 + perm[x]) & 3) as u8).collect();
            // Ground truth 1-step walk_back for every orig_ptr
            for orig_ptr in 0..n {
                let mut truth = vec![0u8; n];
                let mut r = orig_ptr;
                for pos in (0..n).rev() {
                    truth[pos] = labels[r];
                    r = perm[r];
                }
                // Test 4 distinct START masks containing orig_ptr:
                // 0: singleton {orig_ptr}
                // 1: {orig_ptr, (orig_ptr+1)%n} (adjacent starts)
                // 2: alternating bits + orig_ptr
                // 3: all rows marked
                let masks = [
                    1u32 << orig_ptr,
                    (1u32 << orig_ptr) | (1u32 << ((orig_ptr + 1) % n)),
                    (0x55u32 & ((1u32 << n) - 1)) | (1u32 << orig_ptr),
                    (1u32 << n) - 1,
                ];
                for &mask in &masks {
                    for &reverse_order in &[false, true] {
                        let out = run_inplace_contract_model(
                            &perm,
                            &labels,
                            orig_ptr,
                            mask,
                            7,
                            reverse_order,
                        );
                        assert_eq!(
                            out, truth,
                            "Theorem 1 mismatch n={n} perm={perm:?} p={orig_ptr} mask={mask:#x} rev={reverse_order}"
                        );
                        exhaustive_checks += 1;
                    }
                }
            }
            if !next_permutation(&mut perm) {
                break;
            }
        }
    }

    // 2,000 seeded random multi-cycle / periodic bijections n in 8..=128
    let mut seeded_checks = 0usize;
    let mut rng: u64 = 0xD1B5_4A32_D192_ED03;
    let next_u64 = |s: &mut u64| {
        *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    for case in 0..2000usize {
        let n = 8 + (next_u64(&mut rng) as usize % 121);
        let mut p: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = (next_u64(&mut rng) as usize) % (i + 1);
            p.swap(i, j);
        }
        let labels: Vec<u8> = (0..n).map(|_| (next_u64(&mut rng) & 15) as u8).collect();
        let orig_ptr = (next_u64(&mut rng) as usize) % n;
        let mut truth = vec![0u8; n];
        let mut r = orig_ptr;
        for pos in (0..n).rev() {
            truth[pos] = labels[r];
            r = p[r];
        }
        let num_starts = 1 + ((next_u64(&mut rng) as usize) % n.min(16));
        let mut is_start = vec![false; n];
        is_start[orig_ptr] = true;
        for _ in 0..num_starts {
            is_start[(next_u64(&mut rng) as usize) % n] = true;
        }
        let out =
            run_inplace_contract_model_large(&p, &labels, orig_ptr, &is_start, 7, case & 1 == 1);
        assert_eq!(out, truth, "Theorem 1 seeded mismatch case={case} n={n}");
        seeded_checks += 1;
    }

    (exhaustive_checks, seeded_checks)
}

fn run_inplace_contract_model(
    perm: &[usize],
    labels: &[u8],
    orig_ptr: usize,
    start_mask: u32,
    wmax: usize,
    reverse_order: bool,
) -> Vec<u8> {
    let n = perm.len();
    let is_start: Vec<bool> = (0..n).map(|i| (start_mask >> i) & 1 != 0).collect();
    run_inplace_contract_model_large(perm, labels, orig_ptr, &is_start, wmax, reverse_order)
}

fn run_inplace_contract_model_large(
    perm: &[usize],
    labels: &[u8],
    orig_ptr: usize,
    is_start: &[bool],
    wmax: usize,
    reverse_order: bool,
) -> Vec<u8> {
    let n = perm.len();
    let mut next: Vec<usize> = perm.to_vec();
    let mut words: Vec<Vec<u8>> = labels.iter().map(|&b| vec![b]).collect();

    let indices: Box<dyn Iterator<Item = usize>> = if reverse_order {
        Box::new((0..n).rev())
    } else {
        Box::new(0..n)
    };
    for i in indices {
        let j = next[i];
        if j == i || is_start[j] {
            continue;
        }
        if words[i].len() + words[j].len() <= wmax {
            let wj = words[j].clone();
            let nj = next[j];
            words[i].extend_from_slice(&wj);
            next[i] = nj;
        }
    }

    // Segmented walk & reverse assembly
    let starts: Vec<usize> = (0..n).filter(|&i| is_start[i]).collect();
    let mut seg_bufs: Vec<Vec<u8>> = vec![Vec::new(); starts.len()];
    let mut seg_next: Vec<usize> = vec![usize::MAX; starts.len()];
    for (si, &s) in starts.iter().enumerate() {
        seg_bufs[si].extend_from_slice(&words[s]);
        let mut r = next[s];
        while !is_start[r] {
            seg_bufs[si].extend_from_slice(&words[r]);
            r = next[r];
        }
        seg_next[si] = starts.binary_search(&r).unwrap();
    }

    let mut back_concat = Vec::with_capacity(n);
    let mut seg = starts.binary_search(&orig_ptr).unwrap();
    while back_concat.len() < n {
        let take = seg_bufs[seg].len().min(n - back_concat.len());
        back_concat.extend_from_slice(&seg_bufs[seg][..take]);
        seg = seg_next[seg];
    }
    back_concat.reverse();
    back_concat
}

fn next_permutation(a: &mut [usize]) -> bool {
    if a.len() < 2 {
        return false;
    }
    let mut i = a.len() - 2;
    while a[i] >= a[i + 1] {
        if i == 0 {
            return false;
        }
        i -= 1;
    }
    let mut j = a.len() - 1;
    while a[j] <= a[i] {
        j -= 1;
    }
    a.swap(i, j);
    a[i + 1..].reverse();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theorem1_exhaustive_and_seeded() {
        let (ex, sd) = verify_theorem1_bijections();
        assert!(ex > 40_000);
        assert_eq!(sd, 2000);
    }

    #[test]
    fn small_block_roundtrip_all_variants() {
        // Build a synthetic 8192-byte repetitive text block and verify all variants match Segmented.
        let mut raw = Vec::with_capacity(8192);
        let pat = b"the quick brown fox jumps over the lazy dog 0123456789 \n";
        while raw.len() < 8192 {
            raw.extend_from_slice(pat);
        }
        raw.truncate(8192);
        // Compute a valid BWT via direct sorting of rotations (n = 4096 + 100)
        let n = 4500usize;
        let s = &raw[..n];
        let mut sa: Vec<usize> = (0..n).collect();
        sa.sort_by(|&a, &b| {
            let mut k = 0;
            while k < n {
                let ca = s[(a + k) % n];
                let cb = s[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
                k += 1;
            }
            a.cmp(&b)
        });
        let orig_ptr = sa.iter().position(|&r| r == 0).unwrap() as u32;
        let ll: Vec<u8> = sa.iter().map(|&r| s[(r + n - 1) % n]).collect();
        let mut counts = [0u32; 256];
        for &b in &ll {
            counts[b as usize] += 1;
        }

        let mut out_ctrl = Vec::new();
        let mut out_v1 = Vec::new();
        let mut out_v2 = Vec::new();
        let mut out_v3 = Vec::new();
        let mut out_v3s = Vec::new();

        CtrlSafeSeg32::default().invert(&ll, &counts, orig_ptr, &mut out_ctrl);
        V1TwoArrAsym::<28, 64>::default().invert(&ll, &counts, orig_ptr, &mut out_v1);
        V2InPlaceLf2::<28, 64>::default().invert(&ll, &counts, orig_ptr, &mut out_v2);
        V3InPlaceCascade::<16, 64, 7, false>::default().invert(&ll, &counts, orig_ptr, &mut out_v3);
        V3InPlaceCascade::<16, 64, 7, true>::default().invert(&ll, &counts, orig_ptr, &mut out_v3s);

        assert_eq!(out_ctrl, s);
        assert_eq!(out_v1, s);
        assert_eq!(out_v2, s);
        assert_eq!(out_v3, s);
        assert_eq!(out_v3s, s);
    }
}
