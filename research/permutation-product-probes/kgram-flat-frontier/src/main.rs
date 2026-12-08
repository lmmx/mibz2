//! 1-lane FlatCsr32 / 32-byte chunk Pareto frontier, k=4 interval boundary,
//! and cross-corpus generality falsifier for single-interval k-gram BWT
//! first-return maps.
//!
//! Frozen pre-data registration: registration.md beside this crate (commit 2b02bc31).
//! Standalone probe: `#![forbid(unsafe_code)]`, zero edits to `src/`.

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::hint::black_box;
use std::time::Instant;

const INLINE16: usize = 16;
const INLINE32: usize = 32;
const LONG: u8 = u8::MAX;
const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;

const NEXT_BITS: u32 = 24;
const SPAN_BITS: u32 = 20;
const NEXT_MASK: u64 = (1u64 << NEXT_BITS) - 1;
const SPAN_MASK: u64 = (1u64 << SPAN_BITS) - 1;

// ---------------------------------------------------------------------------
// Block geometry and anchor-set builders
// ---------------------------------------------------------------------------

struct BlockGeom {
    fl: Vec<u32>,
    f_byte: Vec<u8>,
    l_runs: Vec<(usize, usize)>,
    top1_1gram: (usize, usize),
    top1_2gram: (usize, usize),
    top1_3gram: (usize, usize),
    top1_4gram: (usize, usize),
}

fn find_top_kgram_interval(fl: &[u32], f_byte: &[u8], k: usize) -> (usize, usize) {
    let n = f_byte.len();
    if n == 0 {
        return (0, 0);
    }
    let mut best = (0usize, 0usize);
    let mut best_len = 0usize;
    let mut prev: Option<[u8; 4]> = None;
    let mut run_lo = 0usize;
    for x in 0..=n {
        let key = if x < n {
            let mut buf = [0u8; 4];
            let mut y = x;
            for slot in buf.iter_mut().take(k) {
                *slot = f_byte[y];
                y = fl[y] as usize;
            }
            Some(buf)
        } else {
            None
        };
        if key != prev {
            if prev.is_some() {
                let len = x - run_lo;
                if len > best_len {
                    best_len = len;
                    best = (run_lo, x);
                }
            }
            run_lo = x;
            prev = key;
        }
    }
    best
}

fn build_geom(l: &[u8]) -> BlockGeom {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        let s = starts[c];
        let e = s + counts[c];
        f_byte[s..e].fill(c as u8);
    }
    let mut fl = vec![0u32; n];
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[b as usize];
        fl[x] = y as u32;
        pos[b as usize] = x + 1;
    }
    let mut l_runs = Vec::new();
    let mut i = 0usize;
    while i < n {
        let mut j = i + 1;
        while j < n && l[j] == l[i] {
            j += 1;
        }
        l_runs.push((i, j));
        i = j;
    }
    let top1_1gram = find_top_kgram_interval(&fl, &f_byte, 1);
    let top1_2gram = find_top_kgram_interval(&fl, &f_byte, 2);
    let top1_3gram = find_top_kgram_interval(&fl, &f_byte, 3);
    let top1_4gram = find_top_kgram_interval(&fl, &f_byte, 4);
    BlockGeom {
        fl,
        f_byte,
        l_runs,
        top1_1gram,
        top1_2gram,
        top1_3gram,
        top1_4gram,
    }
}

fn build_l_le_16_mask(geom: &BlockGeom, n: usize, orig_ptr: usize) -> Vec<bool> {
    let mut mask = vec![false; n];
    for &(s, e) in &geom.l_runs {
        if e - s <= 16 {
            mask[s..e].fill(true);
        }
    }
    mask[orig_ptr] = true;
    mask
}

fn build_interval_mask(interval: (usize, usize), n: usize, orig_ptr: usize) -> Vec<bool> {
    let mut mask = vec![false; n];
    mask[interval.0..interval.1].fill(true);
    mask[orig_ptr] = true;
    mask
}

/// Exact RePair phrase contraction over `l_le_16` anchors (matching kgram-4lane-consumer-bench).
fn build_repair_mask(
    geom: &BlockGeom,
    n: usize,
    orig_ptr: usize,
    tau: u32,
    max_word_len: usize,
) -> Vec<bool> {
    const NONE: u32 = u32::MAX;
    let base_mask = build_l_le_16_mask(geom, n, orig_ptr);

    let mut anchors: Vec<usize> = Vec::new();
    let mut row_to_u = vec![NONE; n];
    for (x, &keep) in base_mask.iter().enumerate() {
        if keep {
            row_to_u[x] = anchors.len() as u32;
            anchors.push(x);
        }
    }
    let m = anchors.len();
    let mark = row_to_u[orig_ptr];
    assert_ne!(mark, NONE);

    let mut next = vec![0u32; m];
    let mut prev = vec![0u32; m];
    let mut sym = vec![0u32; m];
    let mut sym_len: Vec<usize> = Vec::new();
    let mut word_to_sym: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut tmp = Vec::new();

    for (u, &x) in anchors.iter().enumerate() {
        tmp.clear();
        let mut y = x;
        loop {
            tmp.push(geom.f_byte[y]);
            y = geom.fl[y] as usize;
            if base_mask[y] {
                break;
            }
        }
        let v = row_to_u[y];
        next[u] = v;
        prev[v as usize] = u as u32;
        let sid = if let Some(&id) = word_to_sym.get(&tmp) {
            id
        } else {
            let id = sym_len.len() as u32;
            sym_len.push(tmp.len());
            word_to_sym.insert(tmp.clone(), id);
            id
        };
        sym[u] = sid;
    }

    let mut alive = vec![true; m];
    let mut pair_nodes: HashMap<u64, HashSet<u32>> = HashMap::new();
    let mut heap: BinaryHeap<(u32, u64)> = BinaryHeap::new();

    let pair_key = |a: u32, b: u32| -> u64 { (u64::from(a) << 32) | u64::from(b) };
    let eligible = |u: u32, next: &[u32], sym: &[u32], sym_len: &[usize], alive: &[bool]| -> bool {
        let ui = u as usize;
        if !alive[ui] {
            return false;
        }
        let v = next[ui];
        if v == u || v == mark || !alive[v as usize] {
            return false;
        }
        sym_len[sym[ui] as usize] + sym_len[sym[v as usize] as usize] <= max_word_len
    };

    for u in 0..m as u32 {
        if eligible(u, &next, &sym, &sym_len, &alive) {
            let k = pair_key(sym[u as usize], sym[next[u as usize] as usize]);
            pair_nodes.entry(k).or_default().insert(u);
        }
    }
    for (&k, set) in &pair_nodes {
        let c = set.len() as u32;
        if c >= tau {
            heap.push((c, k));
        }
    }

    let remove_pair = |u: u32,
                       a: u32,
                       b: u32,
                       pair_nodes: &mut HashMap<u64, HashSet<u32>>,
                       heap: &mut BinaryHeap<(u32, u64)>| {
        let k = pair_key(a, b);
        if let Some(set) = pair_nodes.get_mut(&k) {
            if set.remove(&u) {
                let c = set.len() as u32;
                if c >= tau {
                    heap.push((c, k));
                }
            }
        }
    };

    let add_pair = |u: u32,
                    next: &[u32],
                    sym: &[u32],
                    sym_len: &[usize],
                    alive: &[bool],
                    pair_nodes: &mut HashMap<u64, HashSet<u32>>,
                    heap: &mut BinaryHeap<(u32, u64)>| {
        if eligible(u, next, sym, sym_len, alive) {
            let k = pair_key(sym[u as usize], sym[next[u as usize] as usize]);
            let set = pair_nodes.entry(k).or_default();
            if set.insert(u) {
                let c = set.len() as u32;
                if c >= tau {
                    heap.push((c, k));
                }
            }
        }
    };

    while let Some((cnt, k)) = heap.pop() {
        let cur_len = pair_nodes.get(&k).map_or(0, HashSet::len) as u32;
        if cur_len != cnt || cur_len < tau {
            continue;
        }
        let a = (k >> 32) as u32;
        let b = (k & 0xffff_ffff) as u32;
        if sym_len[a as usize] + sym_len[b as usize] > max_word_len {
            pair_nodes.remove(&k);
            continue;
        }
        let mut occs: Vec<u32> = pair_nodes
            .remove(&k)
            .map_or_else(Vec::new, |s| s.into_iter().collect());
        occs.sort_unstable();
        let new_sid = sym_len.len() as u32;
        sym_len.push(sym_len[a as usize] + sym_len[b as usize]);

        for u in occs {
            let ui = u as usize;
            if !alive[ui] || sym[ui] != a {
                continue;
            }
            let v = next[ui];
            let vi = v as usize;
            if v == u || v == mark || !alive[vi] || sym[vi] != b {
                continue;
            }
            let p = prev[ui];
            let w = next[vi];

            if p != u && p != v && alive[p as usize] {
                remove_pair(p, sym[p as usize], a, &mut pair_nodes, &mut heap);
            }
            if w != u && w != v && alive[w as usize] {
                remove_pair(v, b, sym[w as usize], &mut pair_nodes, &mut heap);
            }

            alive[vi] = false;
            sym[ui] = new_sid;
            next[ui] = w;
            prev[w as usize] = u;

            if p != u && alive[p as usize] {
                add_pair(p, &next, &sym, &sym_len, &alive, &mut pair_nodes, &mut heap);
            }
            add_pair(u, &next, &sym, &sym_len, &alive, &mut pair_nodes, &mut heap);
        }
    }

    let mut mask = vec![false; n];
    for (u, &keep) in alive.iter().enumerate() {
        if keep {
            mask[anchors[u]] = true;
        }
    }
    mask[orig_ptr] = true;
    mask
}

// ---------------------------------------------------------------------------
// Low-level safe chunk copies and periodic repeat
// ---------------------------------------------------------------------------

#[inline(always)]
fn repeat(n: usize, out: &mut Vec<u8>) {
    let d = out.len();
    if d == 0 || d >= n {
        return;
    }
    out.resize(n, 0);
    let mut filled = d;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

#[inline(always)]
fn copy_chunks_16(src: &[u8], mut s: usize, len: usize, dst: &mut [u8], at: &mut usize) {
    let mut p = *at;
    let end = p + len;
    dst[p..p + 16].copy_from_slice(&src[s..s + 16]);
    p += 16;
    s += 16;
    while p < end {
        dst[p..p + 16].copy_from_slice(&src[s..s + 16]);
        p += 16;
        s += 16;
    }
    *at = end;
}

#[inline(always)]
fn copy_chunks_32(src: &[u8], mut s: usize, len: usize, dst: &mut [u8], at: &mut usize) {
    let mut p = *at;
    let end = p + len;
    dst[p..p + 32].copy_from_slice(&src[s..s + 32]);
    p += 32;
    s += 32;
    while p < end {
        dst[p..p + 32].copy_from_slice(&src[s..s + 32]);
        p += 32;
        s += 32;
    }
    *at = end;
}

// ---------------------------------------------------------------------------
// Lane metadata (charged in full)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Lane4Orig {
    starts: [u32; 4],
    byte_offs: [usize; 4],
    ends: [usize; 4],
    steps: [usize; 4],
}

#[derive(Clone, Copy)]
struct Lane4Chunk {
    starts: [u32; 4],
    byte_offs: [usize; 4],
    steps: [usize; 4],
    min_safe: usize,
}

#[derive(Clone, Copy)]
enum LanePlan {
    One,
    Orig4(Lane4Orig),
    Chunk4(Lane4Chunk),
}

impl LanePlan {
    fn meta_bytes(&self) -> usize {
        match self {
            LanePlan::One => 0,
            LanePlan::Orig4(_) => std::mem::size_of::<Lane4Orig>(),
            LanePlan::Chunk4(_) => std::mem::size_of::<Lane4Chunk>(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LaneMode {
    Orig4,
    Chunk4,
}

fn build_lane_plan(
    mode: LaneMode,
    chunk_k: usize,
    n: usize,
    cycle_verts: &[u32],
    cycle_offs: &[usize],
    cycle_lens: &[usize],
    full_cycle: bool,
) -> LanePlan {
    let total_steps = cycle_verts.len();
    if !full_cycle || total_steps < 64 {
        return LanePlan::One;
    }
    match mode {
        LaneMode::Orig4 => {
            let s1 = total_steps / 4;
            let s2 = total_steps / 2;
            let s3 = (3 * total_steps) / 4;
            let starts = [
                cycle_verts[0],
                cycle_verts[s1],
                cycle_verts[s2],
                cycle_verts[s3],
            ];
            let byte_offs = [
                cycle_offs[0],
                cycle_offs[s1],
                cycle_offs[s2],
                cycle_offs[s3],
            ];
            let ends = [byte_offs[1], byte_offs[2], byte_offs[3], n + INLINE16];
            let steps = [s1, s2 - s1, s3 - s2, total_steps - s3];
            LanePlan::Orig4(Lane4Orig {
                starts,
                byte_offs,
                ends,
                steps,
            })
        }
        LaneMode::Chunk4 => {
            let s1 = total_steps / 4;
            let s2 = total_steps / 2;
            let s3 = (3 * total_steps) / 4;
            let split = [0, s1, s2, s3, total_steps];
            let starts = [
                cycle_verts[0],
                cycle_verts[s1],
                cycle_verts[s2],
                cycle_verts[s3],
            ];
            let byte_offs = [
                cycle_offs[0],
                cycle_offs[s1],
                cycle_offs[s2],
                cycle_offs[s3],
            ];
            let limits = [byte_offs[1], byte_offs[2], byte_offs[3], n + chunk_k];
            let steps = [s1, s2 - s1, s3 - s2, total_steps - s3];
            let mut safe = [0usize; 4];
            for k in 0..4 {
                let mut s = steps[k];
                while s > 0 {
                    let idx = split[k] + s - 1;
                    let end_off = cycle_offs[idx] + cycle_lens[idx];
                    if end_off + (chunk_k - 1) <= limits[k] {
                        break;
                    }
                    s -= 1;
                }
                safe[k] = s;
            }
            let min_safe = safe[0].min(safe[1]).min(safe[2]).min(safe[3]);
            LanePlan::Chunk4(Lane4Chunk {
                starts,
                byte_offs,
                steps,
                min_safe,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Structural histogram & U_1 accounting
// ---------------------------------------------------------------------------

#[derive(Default, Clone)]
struct HistStats {
    visits: u64,
    total_bytes: u64,
    distinct_words: u64,
    vis_1: u64,
    vis_2_16: u64,
    vis_17_32: u64,
    vis_33_64: u64,
    vis_gt64: u64,
    u1_visits: u64,
    u1_bytes: u64,
}

fn collect_hist(blocks: &[BlockData], masks: &[Vec<bool>]) -> HistStats {
    let mut h = HistStats::default();
    for (b, mask) in blocks.iter().zip(masks.iter()) {
        let mut row_to_u = vec![u32::MAX; b.n];
        let mut anchors = Vec::new();
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let mark = row_to_u[b.orig_ptr];
        let mut next = vec![0u32; m];
        let mut word_id = vec![0u32; m];
        let mut word_lens: Vec<usize> = Vec::new();
        let mut wmap: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut tmp = Vec::new();
        for (u, &x) in anchors.iter().enumerate() {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(b.geom.f_byte[y]);
                y = b.geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            next[u] = row_to_u[y];
            let wid = if let Some(&id) = wmap.get(&tmp) {
                id
            } else {
                let id = word_lens.len() as u32;
                word_lens.push(tmp.len());
                wmap.insert(tmp.clone(), id);
                id
            };
            word_id[u] = wid;
        }
        let mut freq = vec![0u32; word_lens.len()];
        let mut j = mark;
        let mut at = 0usize;
        for _ in 0..m {
            let wid = word_id[j as usize] as usize;
            let wl = word_lens[wid];
            h.visits += 1;
            h.total_bytes += wl as u64;
            freq[wid] += 1;
            match wl {
                1 => h.vis_1 += 1,
                2..=16 => h.vis_2_16 += 1,
                17..=32 => h.vis_17_32 += 1,
                33..=64 => h.vis_33_64 += 1,
                _ => h.vis_gt64 += 1,
            }
            at += wl;
            j = next[j as usize];
            if j == mark || at >= b.n {
                break;
            }
        }
        for (wid, &cnt) in freq.iter().enumerate() {
            if cnt == 0 {
                continue;
            }
            h.distinct_words += 1;
            let wl = word_lens[wid];
            if cnt == 1 && wl > 1 {
                h.u1_visits += 1;
                h.u1_bytes += wl as u64;
            }
        }
    }
    h
}

// ---------------------------------------------------------------------------
// Layout 0: DenseBwtMap (mibz2::bwt::walk, 4*n bytes)
// ---------------------------------------------------------------------------

struct DenseBwtMap {
    n: usize,
    orig_ptr: u32,
    tv: TVector,
}

impl DenseBwtMap {
    fn from_block(b: &BlockData) -> Self {
        let mut tv = TVector::default();
        build(&b.l_buf, &b.counts, &mut tv);
        Self {
            n: b.n,
            orig_ptr: b.orig_ptr as u32,
            tv,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.n * 4
    }
}

#[inline(never)]
fn consume_dense_bwt(rep: &DenseBwtMap, out: &mut Vec<u8>) {
    walk(&rep.tv, rep.orig_ptr, out);
}

// ---------------------------------------------------------------------------
// Layout 1: Inline16Map (continuity control for ctrl_open_fwd_4lane / ref_f4a)
// ---------------------------------------------------------------------------

struct WordDict16 {
    inline16: Vec<[u8; INLINE16]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
}

impl WordDict16 {
    fn new() -> Self {
        let mut inline16 = Vec::with_capacity(256);
        let mut lens = Vec::with_capacity(256);
        for b in 0..=255u8 {
            let mut slot = [0u8; INLINE16];
            slot[0] = b;
            inline16.push(slot);
            lens.push(1);
        }
        Self {
            inline16,
            lens,
            spelling: Vec::new(),
        }
    }

    fn intern(&mut self, word: &[u8], map: &mut HashMap<Vec<u8>, u32>) -> u32 {
        if word.len() == 1 {
            return u32::from(word[0]);
        }
        if let Some(&id) = map.get(word) {
            return id;
        }
        let id = self.inline16.len() as u32;
        if word.len() <= INLINE16 {
            let mut slot = [0u8; INLINE16];
            slot[..word.len()].copy_from_slice(word);
            self.inline16.push(slot);
            self.lens.push(word.len() as u8);
        } else {
            let start = self.spelling.len() as u32;
            self.spelling.extend_from_slice(word);
            let end = self.spelling.len() as u32;
            let mut slot = [0u8; INLINE16];
            slot[0..4].copy_from_slice(&start.to_le_bytes());
            slot[4..8].copy_from_slice(&end.to_le_bytes());
            self.inline16.push(slot);
            self.lens.push(LONG);
        }
        map.insert(word.to_vec(), id);
        id
    }

    #[inline(always)]
    fn word_len(&self, code: usize) -> usize {
        let l = self.lens[code];
        if l != LONG {
            usize::from(l)
        } else {
            let slot = &self.inline16[code];
            let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
            let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
            end - start
        }
    }

    fn total_bytes(&self) -> usize {
        self.inline16.len() * INLINE16 + self.lens.len() + self.spelling.len()
    }
}

#[inline(always)]
fn emit_word16_orig(
    code: usize,
    inline16: &[[u8; INLINE16]],
    lens: &[u8],
    spelling: &[u8],
    at: &mut usize,
    end: usize,
    out: &mut [u8],
) {
    let len = lens[code];
    if len != LONG && *at + INLINE16 <= end {
        out[*at..*at + INLINE16].copy_from_slice(&inline16[code]);
        *at += usize::from(len);
    } else {
        let word = if len == LONG {
            let slot = &inline16[code];
            let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
            let stop = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
            &spelling[start..stop]
        } else {
            &inline16[code][..usize::from(len)]
        };
        let take = word.len().min(end - *at);
        out[*at..*at + take].copy_from_slice(&word[..take]);
        *at += take;
    }
}

struct Inline16Map {
    n: usize,
    mark: u32,
    bits: u32,
    edges: Vec<u32>,
    extra: Vec<u32>,
    dict: WordDict16,
    plan: LanePlan,
    visits: u64,
}

impl Inline16Map {
    fn from_mask(
        geom: &BlockGeom,
        n: usize,
        orig_ptr: usize,
        mask: &[bool],
        lane_mode: LaneMode,
    ) -> Self {
        let mut anchors = Vec::new();
        let mut row_to_u = vec![u32::MAX; n];
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let mark = row_to_u[orig_ptr];
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut dict = WordDict16::new();
        let mut word_map = HashMap::new();
        let mut raw_next = Vec::with_capacity(m);
        let mut raw_code = Vec::with_capacity(m);
        let mut tmp = Vec::new();
        for &x in &anchors {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            raw_next.push(row_to_u[y]);
            raw_code.push(dict.intern(&tmp, &mut word_map));
        }
        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if dict.inline16.len() <= code_cap {
            let e = raw_next
                .iter()
                .zip(raw_code.iter())
                .map(|(&nx, &c)| (c << bits) | nx)
                .collect();
            (e, Vec::new())
        } else {
            (raw_next, raw_code)
        };
        let mask_bits = (1u32 << bits) - 1;
        let mut cycle_verts = Vec::with_capacity(m);
        let mut cycle_offs = Vec::with_capacity(m);
        let mut cycle_lens = Vec::with_capacity(m);
        let mut j = mark;
        let mut at = 0usize;
        for _ in 0..m {
            cycle_verts.push(j);
            cycle_offs.push(at);
            let edge = edges[j as usize];
            let code = if extra.is_empty() {
                edge >> bits
            } else {
                extra[j as usize]
            } as usize;
            let wl = dict.word_len(code);
            cycle_lens.push(wl);
            at += wl;
            j = edge & mask_bits;
            if j == mark || at >= n {
                break;
            }
        }
        let visits = cycle_verts.len() as u64;
        let plan = build_lane_plan(
            lane_mode,
            INLINE16,
            n,
            &cycle_verts,
            &cycle_offs,
            &cycle_lens,
            j == mark && at == n,
        );
        Self {
            n,
            mark,
            bits,
            edges,
            extra,
            dict,
            plan,
            visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4 + self.plan.meta_bytes()
    }

    fn dict_bytes(&self) -> usize {
        self.dict.total_bytes()
    }
}

#[inline(never)]
fn consume_inline16_orig_1lane(rep: &Inline16Map, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let mut at = 0usize;
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let mark = rep.mark;
    let mut j = mark;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let inline16 = &rep.dict.inline16;
    let lens = &rep.dict.lens;
    let spelling = &rep.dict.spelling;
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        } as usize;
        j = edge & mask;
        emit_word16_orig(code, inline16, lens, spelling, &mut at, n + INLINE16, out);
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
fn consume_inline16_orig_4lane(rep: &Inline16Map, out: &mut Vec<u8>) {
    let LanePlan::Orig4(l4) = rep.plan else {
        consume_inline16_orig_1lane(rep, out);
        return;
    };
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let inline16 = &rep.dict.inline16;
    let lens = &rep.dict.lens;
    let spelling = &rep.dict.spelling;

    let (mut j0, mut j1, mut j2, mut j3) = (l4.starts[0], l4.starts[1], l4.starts[2], l4.starts[3]);
    let (mut a0, mut a1, mut a2, mut a3) = (
        l4.byte_offs[0],
        l4.byte_offs[1],
        l4.byte_offs[2],
        l4.byte_offs[3],
    );
    let (e0, e1, e2, e3) = (l4.ends[0], l4.ends[1], l4.ends[2], l4.ends[3]);
    let min_steps = l4.steps[0]
        .min(l4.steps[1])
        .min(l4.steps[2])
        .min(l4.steps[3]);

    for _ in 0..min_steps {
        let ed0 = edges[j0 as usize];
        let ed1 = edges[j1 as usize];
        let ed2 = edges[j2 as usize];
        let ed3 = edges[j3 as usize];
        let (oj0, oj1, oj2, oj3) = (j0, j1, j2, j3);
        j0 = ed0 & mask;
        j1 = ed1 & mask;
        j2 = ed2 & mask;
        j3 = ed3 & mask;

        let c0 = if extra.is_empty() {
            ed0 >> bits
        } else {
            extra[oj0 as usize]
        } as usize;
        let c1 = if extra.is_empty() {
            ed1 >> bits
        } else {
            extra[oj1 as usize]
        } as usize;
        let c2 = if extra.is_empty() {
            ed2 >> bits
        } else {
            extra[oj2 as usize]
        } as usize;
        let c3 = if extra.is_empty() {
            ed3 >> bits
        } else {
            extra[oj3 as usize]
        } as usize;

        emit_word16_orig(c0, inline16, lens, spelling, &mut a0, e0, out);
        emit_word16_orig(c1, inline16, lens, spelling, &mut a1, e1, out);
        emit_word16_orig(c2, inline16, lens, spelling, &mut a2, e2, out);
        emit_word16_orig(c3, inline16, lens, spelling, &mut a3, e3, out);
    }

    let mut rem_j = [j0, j1, j2, j3];
    let mut rem_a = [a0, a1, a2, a3];
    for lane in 0..4 {
        for _ in min_steps..l4.steps[lane] {
            let cur = rem_j[lane];
            let ed = edges[cur as usize];
            rem_j[lane] = ed & mask;
            let c = if extra.is_empty() {
                ed >> bits
            } else {
                extra[cur as usize]
            } as usize;
            emit_word16_orig(
                c,
                inline16,
                lens,
                spelling,
                &mut rem_a[lane],
                l4.ends[lane],
                out,
            );
        }
    }
    out.truncate(n);
}

// ---------------------------------------------------------------------------
// Layout 2: Inline32Map (4-lane winner for shorter-word top_2gram regime)
// ---------------------------------------------------------------------------

struct WordDict32 {
    inline32: Vec<[u8; INLINE32]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
}

impl WordDict32 {
    fn new() -> Self {
        let mut inline32 = Vec::with_capacity(256);
        let mut lens = Vec::with_capacity(256);
        for b in 0..=255u8 {
            let mut slot = [0u8; INLINE32];
            slot[0] = b;
            inline32.push(slot);
            lens.push(1);
        }
        Self {
            inline32,
            lens,
            spelling: Vec::new(),
        }
    }

    fn intern(&mut self, word: &[u8], map: &mut HashMap<Vec<u8>, u32>) -> u32 {
        if word.len() == 1 {
            return u32::from(word[0]);
        }
        if let Some(&id) = map.get(word) {
            return id;
        }
        let id = self.inline32.len() as u32;
        if word.len() <= INLINE32 {
            let mut slot = [0u8; INLINE32];
            slot[..word.len()].copy_from_slice(word);
            self.inline32.push(slot);
            self.lens.push(word.len() as u8);
        } else {
            let start = self.spelling.len() as u32;
            self.spelling.extend_from_slice(word);
            let end = self.spelling.len() as u32;
            let mut slot = [0u8; INLINE32];
            slot[0..4].copy_from_slice(&start.to_le_bytes());
            slot[4..8].copy_from_slice(&end.to_le_bytes());
            self.inline32.push(slot);
            self.lens.push(LONG);
        }
        map.insert(word.to_vec(), id);
        id
    }

    #[inline(always)]
    fn word_len(&self, code: usize) -> usize {
        let l = self.lens[code];
        if l != LONG {
            usize::from(l)
        } else {
            let slot = &self.inline32[code];
            let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
            let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
            end - start
        }
    }

    fn finish_pad(&mut self) {
        self.spelling.resize(self.spelling.len() + INLINE32, 0);
    }

    fn total_bytes(&self) -> usize {
        self.inline32.len() * INLINE32 + self.lens.len() + self.spelling.len()
    }
}

#[inline(always)]
fn emit_word32_chunk(
    code: usize,
    inline32: &[[u8; INLINE32]],
    lens: &[u8],
    spelling: &[u8],
    at: &mut usize,
    out: &mut [u8],
) {
    let len = lens[code];
    if len != LONG {
        let p = *at;
        out[p..p + INLINE32].copy_from_slice(&inline32[code]);
        *at = p + usize::from(len);
    } else {
        let slot = &inline32[code];
        let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
        let stop = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
        copy_chunks_32(spelling, start, stop - start, out, at);
    }
}

#[inline(always)]
fn emit_word32_exact(
    code: usize,
    inline32: &[[u8; INLINE32]],
    lens: &[u8],
    spelling: &[u8],
    at: &mut usize,
    out: &mut [u8],
) {
    let len = lens[code];
    let word = if len == LONG {
        let slot = &inline32[code];
        let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
        let stop = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
        &spelling[start..stop]
    } else {
        &inline32[code][..usize::from(len)]
    };
    let p = *at;
    out[p..p + word.len()].copy_from_slice(word);
    *at = p + word.len();
}

struct Inline32Map {
    n: usize,
    mark: u32,
    bits: u32,
    edges: Vec<u32>,
    extra: Vec<u32>,
    dict: WordDict32,
    plan: LanePlan,
    visits: u64,
}

impl Inline32Map {
    fn from_mask(
        geom: &BlockGeom,
        n: usize,
        orig_ptr: usize,
        mask: &[bool],
        lane_mode: LaneMode,
    ) -> Self {
        let mut anchors = Vec::new();
        let mut row_to_u = vec![u32::MAX; n];
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let mark = row_to_u[orig_ptr];
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut dict = WordDict32::new();
        let mut word_map = HashMap::new();
        let mut raw_next = Vec::with_capacity(m);
        let mut raw_code = Vec::with_capacity(m);
        let mut tmp = Vec::new();
        for &x in &anchors {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            raw_next.push(row_to_u[y]);
            raw_code.push(dict.intern(&tmp, &mut word_map));
        }
        dict.finish_pad();
        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if dict.inline32.len() <= code_cap {
            let e = raw_next
                .iter()
                .zip(raw_code.iter())
                .map(|(&nx, &c)| (c << bits) | nx)
                .collect();
            (e, Vec::new())
        } else {
            (raw_next, raw_code)
        };
        let mask_bits = (1u32 << bits) - 1;
        let mut cycle_verts = Vec::with_capacity(m);
        let mut cycle_offs = Vec::with_capacity(m);
        let mut cycle_lens = Vec::with_capacity(m);
        let mut j = mark;
        let mut at = 0usize;
        for _ in 0..m {
            cycle_verts.push(j);
            cycle_offs.push(at);
            let edge = edges[j as usize];
            let code = if extra.is_empty() {
                edge >> bits
            } else {
                extra[j as usize]
            } as usize;
            let wl = dict.word_len(code);
            cycle_lens.push(wl);
            at += wl;
            j = edge & mask_bits;
            if j == mark || at >= n {
                break;
            }
        }
        let visits = cycle_verts.len() as u64;
        let plan = build_lane_plan(
            lane_mode,
            INLINE32,
            n,
            &cycle_verts,
            &cycle_offs,
            &cycle_lens,
            j == mark && at == n,
        );
        Self {
            n,
            mark,
            bits,
            edges,
            extra,
            dict,
            plan,
            visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4 + self.plan.meta_bytes()
    }

    fn dict_bytes(&self) -> usize {
        self.dict.total_bytes()
    }
}

#[inline(never)]
fn consume_inline32_chunk_1lane(rep: &Inline32Map, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let mark = rep.mark;
    let mut j = mark;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let inline32 = &rep.dict.inline32;
    let lens = &rep.dict.lens;
    let spelling = &rep.dict.spelling;
    if extra.is_empty() {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = (edge >> bits) as usize;
            j = edge & mask;
            emit_word32_chunk(code, inline32, lens, spelling, &mut at, out);
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = extra[j as usize] as usize;
            j = edge & mask;
            emit_word32_chunk(code, inline32, lens, spelling, &mut at, out);
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
fn consume_inline32_chunk_4lane(rep: &Inline32Map, out: &mut Vec<u8>) {
    let LanePlan::Chunk4(l4) = rep.plan else {
        consume_inline32_chunk_1lane(rep, out);
        return;
    };
    if !rep.extra.is_empty() {
        consume_inline32_chunk_1lane(rep, out);
        return;
    }
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &rep.edges;
    let inline32 = &rep.dict.inline32;
    let lens = &rep.dict.lens;
    let spelling = &rep.dict.spelling;

    let (mut j0, mut j1, mut j2, mut j3) = (l4.starts[0], l4.starts[1], l4.starts[2], l4.starts[3]);
    let (mut a0, mut a1, mut a2, mut a3) = (
        l4.byte_offs[0],
        l4.byte_offs[1],
        l4.byte_offs[2],
        l4.byte_offs[3],
    );

    for _ in 0..l4.min_safe {
        let ed0 = edges[j0 as usize];
        let ed1 = edges[j1 as usize];
        let ed2 = edges[j2 as usize];
        let ed3 = edges[j3 as usize];
        j0 = ed0 & mask;
        j1 = ed1 & mask;
        j2 = ed2 & mask;
        j3 = ed3 & mask;
        emit_word32_chunk(
            (ed0 >> bits) as usize,
            inline32,
            lens,
            spelling,
            &mut a0,
            out,
        );
        emit_word32_chunk(
            (ed1 >> bits) as usize,
            inline32,
            lens,
            spelling,
            &mut a1,
            out,
        );
        emit_word32_chunk(
            (ed2 >> bits) as usize,
            inline32,
            lens,
            spelling,
            &mut a2,
            out,
        );
        emit_word32_chunk(
            (ed3 >> bits) as usize,
            inline32,
            lens,
            spelling,
            &mut a3,
            out,
        );
    }

    let mut rem_j = [j0, j1, j2, j3];
    let mut rem_a = [a0, a1, a2, a3];
    for lane in 0..4 {
        for _ in l4.min_safe..l4.steps[lane] {
            let ed = edges[rem_j[lane] as usize];
            rem_j[lane] = ed & mask;
            emit_word32_exact(
                (ed >> bits) as usize,
                inline32,
                lens,
                spelling,
                &mut rem_a[lane],
                out,
            );
        }
    }
    out.truncate(n);
}

// ---------------------------------------------------------------------------
// Layout 3: FlatSpanMap (4B edge -> 8B (len,start) span -> padded spelling)
// ---------------------------------------------------------------------------

struct FlatSpanMap {
    n: usize,
    mark: u32,
    bits: u32,
    edges: Vec<u32>,
    extra: Vec<u32>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    visits: u64,
}

impl FlatSpanMap {
    fn from_mask(geom: &BlockGeom, n: usize, orig_ptr: usize, mask: &[bool], pad: usize) -> Self {
        let mut anchors = Vec::new();
        let mut row_to_u = vec![u32::MAX; n];
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let mark = row_to_u[orig_ptr];
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut spans: Vec<u64> = Vec::new();
        let mut spelling: Vec<u8> = Vec::new();
        let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut raw_next = Vec::with_capacity(m);
        let mut raw_code = Vec::with_capacity(m);
        let mut tmp = Vec::new();

        for &x in &anchors {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            let v = row_to_u[y];
            let c = if let Some(&id) = word_map.get(&tmp) {
                id
            } else {
                let id = spans.len() as u32;
                let start = spelling.len() as u32;
                let len = tmp.len() as u32;
                spelling.extend_from_slice(&tmp);
                spans.push((u64::from(len) << 32) | u64::from(start));
                word_map.insert(tmp.clone(), id);
                id
            };
            raw_next.push(v);
            raw_code.push(c);
        }
        spelling.resize(spelling.len() + pad, 0);

        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if spans.len() <= code_cap {
            let e = raw_next
                .iter()
                .zip(raw_code.iter())
                .map(|(&nx, &c)| (c << bits) | nx)
                .collect();
            (e, Vec::new())
        } else {
            (raw_next, raw_code)
        };

        let mask_bits = (1u32 << bits) - 1;
        let mut j = mark;
        let mut at = 0usize;
        let mut visits = 0u64;
        for _ in 0..m {
            let edge = edges[j as usize];
            let code = if extra.is_empty() {
                edge >> bits
            } else {
                extra[j as usize]
            } as usize;
            at += (spans[code] >> 32) as usize;
            visits += 1;
            j = edge & mask_bits;
            if j == mark || at >= n {
                break;
            }
        }
        Self {
            n,
            mark,
            bits,
            edges,
            extra,
            spans,
            spelling,
            visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4
    }

    fn dict_bytes(&self) -> usize {
        self.spans.len() * 8 + self.spelling.len()
    }
}

#[inline(never)]
fn consume_flat_c16_1lane(rep: &FlatSpanMap, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let mut at = 0usize;
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let mark = rep.mark;
    let mut j = mark;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let spans = &rep.spans;
    let spelling = &rep.spelling;
    if extra.is_empty() {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let sp = spans[(edge >> bits) as usize];
            j = edge & mask;
            copy_chunks_16(
                spelling,
                sp as u32 as usize,
                (sp >> 32) as usize,
                out,
                &mut at,
            );
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let sp = spans[extra[j as usize] as usize];
            j = edge & mask;
            copy_chunks_16(
                spelling,
                sp as u32 as usize,
                (sp >> 32) as usize,
                out,
                &mut at,
            );
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
fn consume_flat_c32_1lane(rep: &FlatSpanMap, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let mark = rep.mark;
    let mut j = mark;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let spans = &rep.spans;
    let spelling = &rep.spelling;
    if extra.is_empty() {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let sp = spans[(edge >> bits) as usize];
            j = edge & mask;
            copy_chunks_32(
                spelling,
                sp as u32 as usize,
                (sp >> 32) as usize,
                out,
                &mut at,
            );
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let sp = spans[extra[j as usize] as usize];
            j = edge & mask;
            copy_chunks_32(
                spelling,
                sp as u32 as usize,
                (sp >> 32) as usize,
                out,
                &mut at,
            );
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Layout 4: FlatCsr32Map (4B edge -> 4B CSR u32 offsets -> padded spelling)
// ---------------------------------------------------------------------------

struct FlatCsr32Map {
    n: usize,
    mark: u32,
    bits: u32,
    edges: Vec<u32>,
    extra: Vec<u32>,
    offsets: Vec<u32>,
    spelling: Vec<u8>,
    distinct_words: usize,
    visits: u64,
}

impl FlatCsr32Map {
    fn from_mask(geom: &BlockGeom, n: usize, orig_ptr: usize, mask: &[bool], pad: usize) -> Self {
        let mut anchors = Vec::new();
        let mut row_to_u = vec![u32::MAX; n];
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let mark = row_to_u[orig_ptr];
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut offsets: Vec<u32> = vec![0];
        let mut spelling: Vec<u8> = Vec::new();
        let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut raw_next = Vec::with_capacity(m);
        let mut raw_code = Vec::with_capacity(m);
        let mut tmp = Vec::new();

        for &x in &anchors {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            let v = row_to_u[y];
            let c = if let Some(&id) = word_map.get(&tmp) {
                id
            } else {
                let id = (offsets.len() - 1) as u32;
                spelling.extend_from_slice(&tmp);
                offsets.push(spelling.len() as u32);
                word_map.insert(tmp.clone(), id);
                id
            };
            raw_next.push(v);
            raw_code.push(c);
        }
        let distinct_words = offsets.len() - 1;
        spelling.resize(spelling.len() + pad, 0);

        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if distinct_words <= code_cap {
            let e = raw_next
                .iter()
                .zip(raw_code.iter())
                .map(|(&nx, &c)| (c << bits) | nx)
                .collect();
            (e, Vec::new())
        } else {
            (raw_next, raw_code)
        };

        let mask_bits = (1u32 << bits) - 1;
        let mut j = mark;
        let mut at = 0usize;
        let mut visits = 0u64;
        for _ in 0..m {
            let edge = edges[j as usize];
            let code = if extra.is_empty() {
                edge >> bits
            } else {
                extra[j as usize]
            } as usize;
            at += (offsets[code + 1] - offsets[code]) as usize;
            visits += 1;
            j = edge & mask_bits;
            if j == mark || at >= n {
                break;
            }
        }
        Self {
            n,
            mark,
            bits,
            edges,
            extra,
            offsets,
            spelling,
            distinct_words,
            visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4
    }

    fn dict_bytes(&self) -> usize {
        self.offsets.len() * 4 + self.spelling.len()
    }
}

#[inline(never)]
fn consume_csr32_c16_1lane(rep: &FlatCsr32Map, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let mut at = 0usize;
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let mark = rep.mark;
    let mut j = mark;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let offsets = &rep.offsets;
    let spelling = &rep.spelling;
    if extra.is_empty() {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = (edge >> bits) as usize;
            j = edge & mask;
            let s = offsets[code] as usize;
            let e = offsets[code + 1] as usize;
            copy_chunks_16(spelling, s, e - s, out, &mut at);
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = extra[j as usize] as usize;
            j = edge & mask;
            let s = offsets[code] as usize;
            let e = offsets[code + 1] as usize;
            copy_chunks_16(spelling, s, e - s, out, &mut at);
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
fn consume_csr32_c32_1lane(rep: &FlatCsr32Map, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let mark = rep.mark;
    let mut j = mark;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let offsets = &rep.offsets;
    let spelling = &rep.spelling;
    if extra.is_empty() {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = (edge >> bits) as usize;
            j = edge & mask;
            let s = offsets[code] as usize;
            let e = offsets[code + 1] as usize;
            copy_chunks_32(spelling, s, e - s, out, &mut at);
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = extra[j as usize] as usize;
            j = edge & mask;
            let s = offsets[code] as usize;
            let e = offsets[code + 1] as usize;
            copy_chunks_32(spelling, s, e - s, out, &mut at);
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Layout 5: DirectSpan64Map (8B packed u64 edge -> padded spelling)
// ---------------------------------------------------------------------------

struct DirectSpan64Map {
    n: usize,
    mark: u32,
    edges64: Vec<u64>,
    fallback: Vec<(u32, u32, u32)>,
    spelling: Vec<u8>,
    visits: u64,
}

impl DirectSpan64Map {
    fn from_mask(geom: &BlockGeom, n: usize, orig_ptr: usize, mask: &[bool], pad: usize) -> Self {
        let mut anchors = Vec::new();
        let mut row_to_u = vec![u32::MAX; n];
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let mark = row_to_u[orig_ptr];
        let mut spelling: Vec<u8> = Vec::new();
        let mut word_map: HashMap<Vec<u8>, (u32, u32)> = HashMap::new();
        let mut raw: Vec<(u32, u32, u32)> = Vec::with_capacity(m);
        let mut max_len = 0usize;
        let mut tmp = Vec::new();

        for &x in &anchors {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            let v = row_to_u[y];
            let (start, len) = if let Some(&sl) = word_map.get(&tmp) {
                sl
            } else {
                let s = spelling.len() as u32;
                let l = tmp.len() as u32;
                spelling.extend_from_slice(&tmp);
                word_map.insert(tmp.clone(), (s, l));
                (s, l)
            };
            max_len = max_len.max(len as usize);
            raw.push((v, start, len));
        }
        let raw_spelling_len = spelling.len();
        spelling.resize(raw_spelling_len + pad, 0);

        let fits_u64 = m < (1 << NEXT_BITS)
            && raw_spelling_len < (1 << SPAN_BITS)
            && max_len < (1 << SPAN_BITS);
        let (edges64, fallback) = if fits_u64 {
            let e = raw
                .iter()
                .map(|&(nx, s, l)| {
                    (u64::from(l) << (NEXT_BITS + SPAN_BITS))
                        | (u64::from(s) << NEXT_BITS)
                        | u64::from(nx)
                })
                .collect();
            (e, Vec::new())
        } else {
            (Vec::new(), raw)
        };

        let mut j = mark;
        let mut at = 0usize;
        let mut visits = 0u64;
        for _ in 0..m {
            let (nx, wl) = if fallback.is_empty() {
                let e = edges64[j as usize];
                (
                    (e & NEXT_MASK) as u32,
                    (e >> (NEXT_BITS + SPAN_BITS)) as usize,
                )
            } else {
                let (nx, _, l) = fallback[j as usize];
                (nx, l as usize)
            };
            at += wl;
            visits += 1;
            j = nx;
            if j == mark || at >= n {
                break;
            }
        }
        Self {
            n,
            mark,
            edges64,
            fallback,
            spelling,
            visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges64.len() * 8 + self.fallback.len() * 12
    }

    fn dict_bytes(&self) -> usize {
        self.spelling.len()
    }
}

#[inline(never)]
fn consume_direct64_c16_1lane(rep: &DirectSpan64Map, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let mut at = 0usize;
    let mark = rep.mark;
    let mut j = mark;
    let spelling = &rep.spelling;
    if rep.fallback.is_empty() {
        let edges64 = &rep.edges64;
        for _ in 0..edges64.len() {
            let e = edges64[j as usize];
            j = (e & NEXT_MASK) as u32;
            let s = ((e >> NEXT_BITS) & SPAN_MASK) as usize;
            let len = (e >> (NEXT_BITS + SPAN_BITS)) as usize;
            copy_chunks_16(spelling, s, len, out, &mut at);
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        let fb = &rep.fallback;
        for _ in 0..fb.len() {
            let (nx, s, l) = fb[j as usize];
            j = nx;
            copy_chunks_16(spelling, s as usize, l as usize, out, &mut at);
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
fn consume_direct64_c32_1lane(rep: &DirectSpan64Map, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let mark = rep.mark;
    let mut j = mark;
    let spelling = &rep.spelling;
    if rep.fallback.is_empty() {
        let edges64 = &rep.edges64;
        for _ in 0..edges64.len() {
            let e = edges64[j as usize];
            j = (e & NEXT_MASK) as u32;
            let s = ((e >> NEXT_BITS) & SPAN_MASK) as usize;
            let len = (e >> (NEXT_BITS + SPAN_BITS)) as usize;
            copy_chunks_32(spelling, s, len, out, &mut at);
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        let fb = &rep.fallback;
        for _ in 0..fb.len() {
            let (nx, s, l) = fb[j as usize];
            j = nx;
            copy_chunks_32(spelling, s as usize, l as usize, out, &mut at);
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Arm bundle & dispatch
// ---------------------------------------------------------------------------

enum ArmData {
    DenseBwt(Vec<DenseBwtMap>),
    Inline16Orig4(Vec<Inline16Map>),
    Inline32Chunk4(Vec<Inline32Map>),
    FlatC16(Vec<FlatSpanMap>),
    FlatC32(Vec<FlatSpanMap>),
    Csr32C16(Vec<FlatCsr32Map>),
    Csr32C32(Vec<FlatCsr32Map>),
    Direct64C16(Vec<DirectSpan64Map>),
    Direct64C32(Vec<DirectSpan64Map>),
}

struct ArmBundle {
    name: &'static str,
    data: ArmData,
    build_ms: f64,
    struct_bytes: usize,
    dict_bytes: usize,
    visits: u64,
    wide_blks: usize,
}

impl ArmBundle {
    fn len(&self) -> usize {
        match &self.data {
            ArmData::DenseBwt(v) => v.len(),
            ArmData::Inline16Orig4(v) => v.len(),
            ArmData::Inline32Chunk4(v) => v.len(),
            ArmData::FlatC16(v) | ArmData::FlatC32(v) => v.len(),
            ArmData::Csr32C16(v) | ArmData::Csr32C32(v) => v.len(),
            ArmData::Direct64C16(v) | ArmData::Direct64C32(v) => v.len(),
        }
    }

    fn consume_one(&self, idx: usize, out: &mut Vec<u8>) {
        match &self.data {
            ArmData::DenseBwt(v) => consume_dense_bwt(&v[idx], out),
            ArmData::Inline16Orig4(v) => consume_inline16_orig_4lane(&v[idx], out),
            ArmData::Inline32Chunk4(v) => consume_inline32_chunk_4lane(&v[idx], out),
            ArmData::FlatC16(v) => consume_flat_c16_1lane(&v[idx], out),
            ArmData::FlatC32(v) => consume_flat_c32_1lane(&v[idx], out),
            ArmData::Csr32C16(v) => consume_csr32_c16_1lane(&v[idx], out),
            ArmData::Csr32C32(v) => consume_csr32_c32_1lane(&v[idx], out),
            ArmData::Direct64C16(v) => consume_direct64_c16_1lane(&v[idx], out),
            ArmData::Direct64C32(v) => consume_direct64_c32_1lane(&v[idx], out),
        }
    }

    fn total_bytes(&self) -> usize {
        self.struct_bytes + self.dict_bytes
    }
}

// ---------------------------------------------------------------------------
// Synthetic exactness suite + Q3 CSR byte identity
// ---------------------------------------------------------------------------

fn bwt_forward_text(text: &[u8]) -> (Vec<u8>, usize) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = text[(a + off) % n];
            let cb = text[(b + off) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0usize;
    for (idx, &rot) in rots.iter().enumerate() {
        if rot == 0 {
            orig_ptr = idx;
        }
        l.push(text[(rot + n - 1) % n]);
    }
    (l, orig_ptr)
}

fn run_synthetic_exactness() {
    let mut fixtures: Vec<(&str, Vec<u8>)> = vec![
        ("n1", b"a".to_vec()),
        ("n2", b"ab".to_vec()),
        ("periodic_16", b"abacabacabacabac".to_vec()),
        ("periodic_256", b"abac".repeat(64)),
        (
            "run_heavy",
            [
                vec![b'a'; 128],
                vec![b'b'; 96],
                vec![b'c'; 64],
                b"xyz".to_vec(),
            ]
            .concat(),
        ),
        (
            "json_rep",
            br#"{"id":"Q42","claims":{"P31":"Q5","P106":"Q36180"}}"#.repeat(16),
        ),
    ];
    let mut dense = Vec::with_capacity(2048);
    let mut st = 0x1234_5678u32;
    for _ in 0..2048 {
        st = st.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        dense.push((st >> 24) as u8);
    }
    fixtures.push(("dense_lcg", dense));
    let mut lb = Vec::new();
    for len in 1..=96usize {
        lb.extend_from_slice(b"###");
        for k in 0..len {
            lb.push(b'a' + ((len + k) % 26) as u8);
        }
    }
    fixtures.push(("long_boundary", lb));

    let mut checked = 0usize;
    let mut csr_checks = 0usize;
    let mut out = Vec::new();
    for (fname, text) in &fixtures {
        let (l, orig_ptr) = bwt_forward_text(text);
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let mut tv = TVector::default();
        build(&l, &counts, &mut tv);
        let mut ref_out = Vec::new();
        walk(&tv, orig_ptr as u32, &mut ref_out);
        assert_eq!(&ref_out, text, "bwt::walk mismatch on {fname}");

        let geom = build_geom(&l);
        let masks: Vec<(&str, Vec<bool>)> = vec![
            ("l_le_16", build_l_le_16_mask(&geom, n, orig_ptr)),
            ("top1", build_interval_mask(geom.top1_1gram, n, orig_ptr)),
            ("top2", build_interval_mask(geom.top1_2gram, n, orig_ptr)),
            ("top3", build_interval_mask(geom.top1_3gram, n, orig_ptr)),
            ("top4", build_interval_mask(geom.top1_4gram, n, orig_ptr)),
        ];

        for (mname, mask) in &masks {
            let i16m = Inline16Map::from_mask(&geom, n, orig_ptr, mask, LaneMode::Orig4);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_inline16_orig_4lane(&i16m, &mut out);
            assert_eq!(&out, text, "{fname}/{mname}/inline16_orig_4lane");
            checked += 1;

            let i32m = Inline32Map::from_mask(&geom, n, orig_ptr, mask, LaneMode::Chunk4);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_inline32_chunk_4lane(&i32m, &mut out);
            assert_eq!(&out, text, "{fname}/{mname}/inline32_chunk_4lane");
            checked += 1;

            let f16 = FlatSpanMap::from_mask(&geom, n, orig_ptr, mask, INLINE16);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_flat_c16_1lane(&f16, &mut out);
            assert_eq!(&out, text, "{fname}/{mname}/flat_c16");
            checked += 1;

            let f32 = FlatSpanMap::from_mask(&geom, n, orig_ptr, mask, INLINE32);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_flat_c32_1lane(&f32, &mut out);
            assert_eq!(&out, text, "{fname}/{mname}/flat_c32");
            checked += 1;

            let c16 = FlatCsr32Map::from_mask(&geom, n, orig_ptr, mask, INLINE16);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_csr32_c16_1lane(&c16, &mut out);
            assert_eq!(&out, text, "{fname}/{mname}/csr32_c16");
            checked += 1;

            let c32 = FlatCsr32Map::from_mask(&geom, n, orig_ptr, mask, INLINE32);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_csr32_c32_1lane(&c32, &mut out);
            assert_eq!(&out, text, "{fname}/{mname}/csr32_c32");
            checked += 1;

            // Q3 exact CSR byte identity
            assert_eq!(
                f16.dict_bytes() - c16.dict_bytes(),
                4 * (c16.distinct_words - 1),
                "Q3 c16 identity violated on {fname}/{mname}"
            );
            assert_eq!(
                f32.dict_bytes() - c32.dict_bytes(),
                4 * (c32.distinct_words - 1),
                "Q3 c32 identity violated on {fname}/{mname}"
            );
            assert_eq!(f32.dict_bytes() - f16.dict_bytes(), 16);
            csr_checks += 2;

            let d16 = DirectSpan64Map::from_mask(&geom, n, orig_ptr, mask, INLINE16);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_direct64_c16_1lane(&d16, &mut out);
            assert_eq!(&out, text, "{fname}/{mname}/direct64_c16");
            checked += 1;

            let d32 = DirectSpan64Map::from_mask(&geom, n, orig_ptr, mask, INLINE32);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_direct64_c32_1lane(&d32, &mut out);
            assert_eq!(&out, text, "{fname}/{mname}/direct64_c32");
            checked += 1;
        }
    }
    eprintln!("synthetic exactness: {checked}/{checked} PASS; Q3 CSR identity: {csr_checks}/{csr_checks} PASS");
}

// ---------------------------------------------------------------------------
// Corpus loading & timing helpers
// ---------------------------------------------------------------------------

struct BlockData {
    n: usize,
    orig_ptr: usize,
    open_admitted: bool,
    l_buf: Vec<u8>,
    counts: [u32; 256],
    geom: BlockGeom,
    expected: Vec<u8>,
}

fn load_bz2_blocks(path: &str, wikidata_heldout: bool) -> (Vec<BlockData>, Vec<BlockData>) {
    let raw = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut all = Vec::new();
    let mut runts = Vec::new();
    let mut total_blocks = 0usize;

    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan block")
    {
        total_blocks += 1;
        mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        let n = l_buf.len();
        let mut r = 0usize;
        if n > 0 {
            r = 1;
            for i in 1..n {
                if l_buf[i] != l_buf[i - 1] {
                    r += 1;
                }
            }
        }
        let open_admitted = r * 64 >= n && r * 100 < n * 21;
        if wikidata_heldout {
            if open_admitted {
                let mut expected = Vec::with_capacity(n);
                build(&l_buf, &counts, &mut tv);
                walk(&tv, blk.orig_ptr, &mut expected);
                let geom = build_geom(&l_buf);
                all.push(BlockData {
                    n,
                    orig_ptr: blk.orig_ptr as usize,
                    open_admitted,
                    l_buf: l_buf.clone(),
                    counts,
                    geom,
                    expected,
                });
            }
        } else {
            let mut expected = Vec::with_capacity(n);
            build(&l_buf, &counts, &mut tv);
            walk(&tv, blk.orig_ptr, &mut expected);
            let geom = build_geom(&l_buf);
            let bd = BlockData {
                n,
                orig_ptr: blk.orig_ptr as usize,
                open_admitted,
                l_buf: l_buf.clone(),
                counts,
                geom,
                expected,
            };
            if n >= 1024 {
                all.push(bd);
            } else {
                runts.push(bd);
            }
        }
        syms = blk.syms;
    }

    if wikidata_heldout {
        assert_eq!(total_blocks, 431, "expected 431 total wikidata blocks");
        assert_eq!(all.len(), 233, "expected 233 primary wikidata blocks");
        let heldout = all.split_off(TRAIN_SPLIT_BLOCKS);
        assert_eq!(heldout.len(), 116, "expected 116 held-out wikidata blocks");
        let total_bytes: usize = heldout.iter().map(|b| b.n).sum();
        assert_eq!(total_bytes, 104_398_845, "held-out byte count mismatch");
        (heldout, Vec::new())
    } else {
        (all, runts)
    }
}

fn read_loadavg() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string())
}

fn flush_caches(buf: &mut [u8]) {
    let mut sum = 0u64;
    for chunk in buf.as_chunks_mut::<64>().0 {
        chunk[0] = chunk[0].wrapping_add(1);
        sum = sum.wrapping_add(u64::from(chunk[0]));
    }
    black_box(sum);
}

fn measure_warm_pass(arm: &ArmBundle, out: &mut Vec<u8>) -> f64 {
    let mut total_ns = 0u64;
    for i in 0..arm.len() {
        arm.consume_one(i, out);
        black_box(out.as_slice());
        let t0 = Instant::now();
        arm.consume_one(i, out);
        total_ns += t0.elapsed().as_nanos() as u64;
        black_box(out.as_slice());
    }
    total_ns as f64 / 1_000_000.0
}

fn measure_cold_pass(arm: &ArmBundle, out: &mut Vec<u8>, flush_buf: &mut [u8]) -> f64 {
    flush_caches(flush_buf);
    let t0 = Instant::now();
    for i in 0..arm.len() {
        arm.consume_one(i, out);
        black_box(out.as_slice());
    }
    t0.elapsed().as_nanos() as f64 / 1_000_000.0
}

fn median_min_max(samples: &[f64]) -> (f64, f64, f64) {
    let mut s = samples.to_vec();
    s.sort_by(f64::total_cmp);
    let med = if s.len() % 2 == 1 {
        s[s.len() / 2]
    } else {
        0.5 * (s[s.len() / 2 - 1] + s[s.len() / 2])
    };
    (med, s[0], *s.last().unwrap())
}

// ---------------------------------------------------------------------------
// Arm builders
// ---------------------------------------------------------------------------

fn build_dense_arm(name: &'static str, blocks: &[BlockData]) -> ArmBundle {
    let t0 = Instant::now();
    let items: Vec<DenseBwtMap> = blocks.iter().map(DenseBwtMap::from_block).collect();
    let build_ms = t0.elapsed().as_nanos() as f64 / 1_000_000.0;
    let struct_bytes = items.iter().map(DenseBwtMap::struct_bytes).sum();
    let visits = items.iter().map(|m| m.n as u64).sum();
    ArmBundle {
        name,
        data: ArmData::DenseBwt(items),
        build_ms,
        struct_bytes,
        dict_bytes: 0,
        visits,
        wide_blks: 0,
    }
}

fn build_inline16_orig4_arm(
    name: &'static str,
    blocks: &[BlockData],
    masks: &[Vec<bool>],
) -> ArmBundle {
    let t0 = Instant::now();
    let items: Vec<Inline16Map> = blocks
        .iter()
        .zip(masks.iter())
        .map(|(b, m)| Inline16Map::from_mask(&b.geom, b.n, b.orig_ptr, m, LaneMode::Orig4))
        .collect();
    let build_ms = t0.elapsed().as_nanos() as f64 / 1_000_000.0;
    let struct_bytes = items.iter().map(Inline16Map::struct_bytes).sum();
    let dict_bytes = items.iter().map(Inline16Map::dict_bytes).sum();
    let visits = items.iter().map(|m| m.visits).sum();
    let wide_blks = items.iter().filter(|m| !m.extra.is_empty()).count();
    ArmBundle {
        name,
        data: ArmData::Inline16Orig4(items),
        build_ms,
        struct_bytes,
        dict_bytes,
        visits,
        wide_blks,
    }
}

fn build_inline32_chunk4_arm(
    name: &'static str,
    blocks: &[BlockData],
    masks: &[Vec<bool>],
) -> ArmBundle {
    let t0 = Instant::now();
    let items: Vec<Inline32Map> = blocks
        .iter()
        .zip(masks.iter())
        .map(|(b, m)| Inline32Map::from_mask(&b.geom, b.n, b.orig_ptr, m, LaneMode::Chunk4))
        .collect();
    let build_ms = t0.elapsed().as_nanos() as f64 / 1_000_000.0;
    let struct_bytes = items.iter().map(Inline32Map::struct_bytes).sum();
    let dict_bytes = items.iter().map(Inline32Map::dict_bytes).sum();
    let visits = items.iter().map(|m| m.visits).sum();
    let wide_blks = items.iter().filter(|m| !m.extra.is_empty()).count();
    ArmBundle {
        name,
        data: ArmData::Inline32Chunk4(items),
        build_ms,
        struct_bytes,
        dict_bytes,
        visits,
        wide_blks,
    }
}

fn build_flat_arm(
    name: &'static str,
    blocks: &[BlockData],
    masks: &[Vec<bool>],
    c32: bool,
) -> ArmBundle {
    let pad = if c32 { INLINE32 } else { INLINE16 };
    let t0 = Instant::now();
    let items: Vec<FlatSpanMap> = blocks
        .iter()
        .zip(masks.iter())
        .map(|(b, m)| FlatSpanMap::from_mask(&b.geom, b.n, b.orig_ptr, m, pad))
        .collect();
    let build_ms = t0.elapsed().as_nanos() as f64 / 1_000_000.0;
    let struct_bytes = items.iter().map(FlatSpanMap::struct_bytes).sum();
    let dict_bytes = items.iter().map(FlatSpanMap::dict_bytes).sum();
    let visits = items.iter().map(|m| m.visits).sum();
    let wide_blks = items.iter().filter(|m| !m.extra.is_empty()).count();
    ArmBundle {
        name,
        data: if c32 {
            ArmData::FlatC32(items)
        } else {
            ArmData::FlatC16(items)
        },
        build_ms,
        struct_bytes,
        dict_bytes,
        visits,
        wide_blks,
    }
}

fn build_csr32_arm(
    name: &'static str,
    blocks: &[BlockData],
    masks: &[Vec<bool>],
    c32: bool,
) -> ArmBundle {
    let pad = if c32 { INLINE32 } else { INLINE16 };
    let t0 = Instant::now();
    let items: Vec<FlatCsr32Map> = blocks
        .iter()
        .zip(masks.iter())
        .map(|(b, m)| FlatCsr32Map::from_mask(&b.geom, b.n, b.orig_ptr, m, pad))
        .collect();
    let build_ms = t0.elapsed().as_nanos() as f64 / 1_000_000.0;
    let struct_bytes = items.iter().map(FlatCsr32Map::struct_bytes).sum();
    let dict_bytes = items.iter().map(FlatCsr32Map::dict_bytes).sum();
    let visits = items.iter().map(|m| m.visits).sum();
    let wide_blks = items.iter().filter(|m| !m.extra.is_empty()).count();
    ArmBundle {
        name,
        data: if c32 {
            ArmData::Csr32C32(items)
        } else {
            ArmData::Csr32C16(items)
        },
        build_ms,
        struct_bytes,
        dict_bytes,
        visits,
        wide_blks,
    }
}

fn build_direct64_arm(
    name: &'static str,
    blocks: &[BlockData],
    masks: &[Vec<bool>],
    c32: bool,
) -> ArmBundle {
    let pad = if c32 { INLINE32 } else { INLINE16 };
    let t0 = Instant::now();
    let items: Vec<DirectSpan64Map> = blocks
        .iter()
        .zip(masks.iter())
        .map(|(b, m)| DirectSpan64Map::from_mask(&b.geom, b.n, b.orig_ptr, m, pad))
        .collect();
    let build_ms = t0.elapsed().as_nanos() as f64 / 1_000_000.0;
    let struct_bytes = items.iter().map(DirectSpan64Map::struct_bytes).sum();
    let dict_bytes = items.iter().map(DirectSpan64Map::dict_bytes).sum();
    let visits = items.iter().map(|m| m.visits).sum();
    let wide_blks = items.iter().filter(|m| !m.fallback.is_empty()).count();
    ArmBundle {
        name,
        data: if c32 {
            ArmData::Direct64C32(items)
        } else {
            ArmData::Direct64C16(items)
        },
        build_ms,
        struct_bytes,
        dict_bytes,
        visits,
        wide_blks,
    }
}

fn verify_corpus_exactness(corpus: &str, blocks: &[BlockData], arms: &[ArmBundle]) -> usize {
    let mut out = Vec::new();
    let mut checked = 0usize;
    for arm in arms {
        for (i, b) in blocks.iter().enumerate() {
            out.clear();
            out.resize(b.n + INLINE32, 0xA5);
            arm.consume_one(i, &mut out);
            assert_eq!(
                out, b.expected,
                "exactness failure on {corpus} arm {} block {i}",
                arm.name
            );
            checked += 1;
        }
    }
    checked
}

fn verify_q3_csr_identity(
    corpus: &str,
    family: &str,
    blocks: &[BlockData],
    masks: &[Vec<bool>],
) -> usize {
    let mut count = 0usize;
    for (i, (b, mask)) in blocks.iter().zip(masks.iter()).enumerate() {
        let f32 = FlatSpanMap::from_mask(&b.geom, b.n, b.orig_ptr, mask, INLINE32);
        let c32 = FlatCsr32Map::from_mask(&b.geom, b.n, b.orig_ptr, mask, INLINE32);
        assert_eq!(
            f32.dict_bytes() - c32.dict_bytes(),
            4 * (c32.distinct_words - 1),
            "Q3 identity mismatch on {corpus}/{family} block {i}"
        );
        count += 1;
    }
    count
}

fn print_hist_row(corpus: &str, family: &str, blocks: &[BlockData], h: &HistStats) {
    let n_tot: u64 = blocks.iter().map(|b| b.n as u64).sum();
    let open_cnt = blocks.iter().filter(|b| b.open_admitted).count();
    let v = h.visits.max(1) as f64;
    let mean_len = h.total_bytes as f64 / v;
    let long16 = (h.vis_17_32 + h.vis_33_64 + h.vis_gt64) as f64 / v * 100.0;
    let gt32 = (h.vis_33_64 + h.vis_gt64) as f64 / v * 100.0;
    let u1_pct_vis = h.u1_visits as f64 / v * 100.0;
    let u1_pct_n = h.u1_bytes as f64 / (n_tot.max(1) as f64) * 100.0;
    eprintln!(
        "HIST\t{}\t{}\tblks={}\topen={}\tn={}\tvis={}\tvis_n={:.4}%\tdist={}\tmean={:.2}\t1B={:.2}%\t2_16={:.2}%\t17_32={:.2}%\t33_64={:.2}%\tgt64={:.2}%\tlong16={:.2}%\tgt32={:.2}%\tu1_vis={:.2}%\tu1_B={}\tu1_n={:.2}%",
        corpus,
        family,
        blocks.len(),
        open_cnt,
        n_tot,
        h.visits,
        h.visits as f64 / (n_tot.max(1) as f64) * 100.0,
        h.distinct_words,
        mean_len,
        h.vis_1 as f64 / v * 100.0,
        h.vis_2_16 as f64 / v * 100.0,
        h.vis_17_32 as f64 / v * 100.0,
        h.vis_33_64 as f64 / v * 100.0,
        h.vis_gt64 as f64 / v * 100.0,
        long16,
        gt32,
        u1_pct_vis,
        h.u1_bytes,
        u1_pct_n,
    );
}

#[allow(clippy::too_many_arguments)]
fn run_corpus_bench(
    corpus: &str,
    build_tag: &str,
    repeats: usize,
    blocks: &[BlockData],
    arms: &[ArmBundle],
    ctrl_idx: usize,
    flush_buf: &mut [u8],
    raw_lines: &mut Vec<String>,
) {
    let n_tot: usize = blocks.iter().map(|b| b.n).sum();
    let max_n = blocks.iter().map(|b| b.n).max().unwrap_or(0);
    let mut out = Vec::with_capacity(max_n + INLINE32);

    let mut warm_samples = vec![vec![0.0f64; repeats]; arms.len()];
    let mut cold_samples = vec![vec![0.0f64; repeats]; arms.len()];

    eprintln!(
        "[{corpus}] start timing ({} arms, {} blocks, {} B, {} repeats), loadavg: {}",
        arms.len(),
        blocks.len(),
        n_tot,
        repeats,
        read_loadavg()
    );

    for r in 0..repeats {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for &idx in &order {
            let w = measure_warm_pass(&arms[idx], &mut out);
            warm_samples[idx][r] = w;
            raw_lines.push(format!(
                "{build_tag}\t{corpus}\twarm\t{}\t{}\t{w:.4}",
                r + 1,
                arms[idx].name
            ));
        }
        for &idx in &order {
            let c = measure_cold_pass(&arms[idx], &mut out, flush_buf);
            cold_samples[idx][r] = c;
            raw_lines.push(format!(
                "{build_tag}\t{corpus}\tcold\t{}\t{}\t{c:.4}",
                r + 1,
                arms[idx].name
            ));
        }
        eprintln!(
            "[{corpus}] repeat {}/{repeats} done, loadavg: {}",
            r + 1,
            read_loadavg()
        );
    }

    let (_, cw_min, cw_max) = median_min_max(&warm_samples[ctrl_idx]);
    let (_, cc_min, cc_max) = median_min_max(&cold_samples[ctrl_idx]);
    let warm_spread = cw_max / cw_min;
    let cold_spread = cc_max / cc_min;
    let valid = warm_spread <= 1.25 && cold_spread <= 1.25;
    eprintln!(
        "[{corpus}] validity ({}): warm_spread={warm_spread:.4} ({cw_min:.2}..{cw_max:.2}), cold_spread={cold_spread:.4} ({cc_min:.2}..{cc_max:.2}), valid={valid}",
        arms[ctrl_idx].name
    );

    for (idx, arm) in arms.iter().enumerate() {
        let (wm, wmin, wmax) = median_min_max(&warm_samples[idx]);
        let (cm, cmin, cmax) = median_min_max(&cold_samples[idx]);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}",
            build_tag,
            corpus,
            arm.name,
            n_tot,
            arm.visits,
            arm.struct_bytes,
            arm.dict_bytes,
            arm.total_bytes(),
            arm.wide_blks,
            arm.build_ms,
            wm,
            wmin,
            wmax,
            cm,
            cmin,
            cmax,
            if valid { "VALID" } else { "VOID" }
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut wikidata_path = String::new();
    let mut docs_md_path = String::new();
    let mut src_rs_path = String::new();
    let mut repo_json_path = String::new();
    let mut repeats = 7usize;
    let mut build_tag = "baseline".to_string();
    let mut raw_out_path = String::new();

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--wikidata" => {
                i += 1;
                wikidata_path = args[i].clone();
            }
            "--docs-md" => {
                i += 1;
                docs_md_path = args[i].clone();
            }
            "--src-rs" => {
                i += 1;
                src_rs_path = args[i].clone();
            }
            "--repo-json" => {
                i += 1;
                repo_json_path = args[i].clone();
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse().expect("repeats");
            }
            "--build-tag" => {
                i += 1;
                build_tag = args[i].clone();
            }
            "--raw-out" => {
                i += 1;
                raw_out_path = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    run_synthetic_exactness();

    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];
    let mut raw_lines = vec!["build\tcorpus\tmode\trepeat\tarm\tms".to_string()];

    println!("build\tcorpus\tarm\tn_bytes\tvisits\tstruct_B\tdict_B\ttotal_B\twide_blks\tbuild_ms\twarm_med_ms\twarm_min_ms\twarm_max_ms\tcold_med_ms\tcold_min_ms\tcold_max_ms\tvalidity");

    // -----------------------------------------------------------------------
    // Part 1: Held-out Wikidata (116 blocks, 13 arms)
    // -----------------------------------------------------------------------
    if !wikidata_path.is_empty() {
        let (blocks, _) = load_bz2_blocks(&wikidata_path, true);
        let m_open: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_l_le_16_mask(&b.geom, b.n, b.orig_ptr))
            .collect();
        let t_rep = Instant::now();
        let m_f4a: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_repair_mask(&b.geom, b.n, b.orig_ptr, 2, usize::MAX))
            .collect();
        let repair_ms = t_rep.elapsed().as_nanos() as f64 / 1_000_000.0;
        let m_top2: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_interval_mask(b.geom.top1_2gram, b.n, b.orig_ptr))
            .collect();
        let m_top3: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr))
            .collect();
        let m_top4: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_interval_mask(b.geom.top1_4gram, b.n, b.orig_ptr))
            .collect();

        print_hist_row(
            "wikidata",
            "ctrl_open",
            &blocks,
            &collect_hist(&blocks, &m_open),
        );
        print_hist_row(
            "wikidata",
            "ref_f4a",
            &blocks,
            &collect_hist(&blocks, &m_f4a),
        );
        print_hist_row(
            "wikidata",
            "top_2gram",
            &blocks,
            &collect_hist(&blocks, &m_top2),
        );
        print_hist_row(
            "wikidata",
            "top_3gram",
            &blocks,
            &collect_hist(&blocks, &m_top3),
        );
        print_hist_row(
            "wikidata",
            "top_4gram",
            &blocks,
            &collect_hist(&blocks, &m_top4),
        );

        let mut q3_ok = 0usize;
        q3_ok += verify_q3_csr_identity("wikidata", "top_2gram", &blocks, &m_top2);
        q3_ok += verify_q3_csr_identity("wikidata", "top_3gram", &blocks, &m_top3);
        q3_ok += verify_q3_csr_identity("wikidata", "top_4gram", &blocks, &m_top4);
        eprintln!("[wikidata] Q3 CSR identity: {q3_ok}/{q3_ok} PASS");

        let mut f4a_arm = build_inline16_orig4_arm("ref_f4a_orig_4lane", &blocks, &m_f4a);
        f4a_arm.build_ms += repair_ms;

        let arms = vec![
            build_inline16_orig4_arm("ctrl_open_fwd_4lane", &blocks, &m_open),
            f4a_arm,
            build_flat_arm("top_3gram_flat_c16_1lane", &blocks, &m_top3, false),
            build_flat_arm("top_3gram_flat_c32_1lane", &blocks, &m_top3, true),
            build_csr32_arm("top_3gram_csr32_c16_1lane", &blocks, &m_top3, false),
            build_csr32_arm("top_3gram_csr32_c32_1lane", &blocks, &m_top3, true),
            build_direct64_arm("top_3gram_direct64_c16_1lane", &blocks, &m_top3, false),
            build_direct64_arm("top_3gram_direct64_c32_1lane", &blocks, &m_top3, true),
            build_flat_arm("top_4gram_flat_c16_1lane", &blocks, &m_top4, false),
            build_csr32_arm("top_4gram_csr32_c32_1lane", &blocks, &m_top4, true),
            build_direct64_arm("top_4gram_direct64_c32_1lane", &blocks, &m_top4, true),
            build_csr32_arm("top_2gram_csr32_c32_1lane", &blocks, &m_top2, true),
            build_inline32_chunk4_arm("top_2gram_inline32_4lane", &blocks, &m_top2),
        ];

        let checked = verify_corpus_exactness("wikidata", &blocks, &arms);
        eprintln!("[wikidata] exactness: {checked}/{checked} PASS");
        run_corpus_bench(
            "wikidata",
            &build_tag,
            repeats,
            &blocks,
            &arms,
            0,
            &mut flush_buf,
            &mut raw_lines,
        );
    }

    // -----------------------------------------------------------------------
    // Part 2: Cross-corpus panel (docs_md, src_rs, repo_json; 8 arms each)
    // -----------------------------------------------------------------------
    let panel = [
        ("docs_md", docs_md_path),
        ("src_rs", src_rs_path),
        ("repo_json", repo_json_path),
    ];
    for (cname, cpath) in panel {
        if cpath.is_empty() {
            continue;
        }
        let (blocks, runts) = load_bz2_blocks(&cpath, false);
        eprintln!(
            "[{cname}] loaded {} blocks (n>=1024, {} B, open_admitted={}) + {} runt blocks (<1024 B)",
            blocks.len(),
            blocks.iter().map(|b| b.n).sum::<usize>(),
            blocks.iter().filter(|b| b.open_admitted).count(),
            runts.len()
        );
        // Verify exactness on any trailing runt block too
        if !runts.is_empty() {
            let rm1: Vec<Vec<bool>> = runts
                .iter()
                .map(|b| build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr))
                .collect();
            let rarm = vec![build_csr32_arm("runt_top3_csr32_c32", &runts, &rm1, true)];
            let rc = verify_corpus_exactness(cname, &runts, &rarm);
            eprintln!("[{cname}] runt exactness: {rc}/{rc} PASS");
        }

        let m_open: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_l_le_16_mask(&b.geom, b.n, b.orig_ptr))
            .collect();
        let m_top1: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_interval_mask(b.geom.top1_1gram, b.n, b.orig_ptr))
            .collect();
        let m_top2: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_interval_mask(b.geom.top1_2gram, b.n, b.orig_ptr))
            .collect();
        let m_top3: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr))
            .collect();
        let m_top4: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_interval_mask(b.geom.top1_4gram, b.n, b.orig_ptr))
            .collect();

        print_hist_row(cname, "ctrl_open", &blocks, &collect_hist(&blocks, &m_open));
        print_hist_row(cname, "top_1gram", &blocks, &collect_hist(&blocks, &m_top1));
        print_hist_row(cname, "top_2gram", &blocks, &collect_hist(&blocks, &m_top2));
        print_hist_row(cname, "top_3gram", &blocks, &collect_hist(&blocks, &m_top3));
        print_hist_row(cname, "top_4gram", &blocks, &collect_hist(&blocks, &m_top4));

        let mut q3_ok = 0usize;
        q3_ok += verify_q3_csr_identity(cname, "top_1gram", &blocks, &m_top1);
        q3_ok += verify_q3_csr_identity(cname, "top_2gram", &blocks, &m_top2);
        q3_ok += verify_q3_csr_identity(cname, "top_3gram", &blocks, &m_top3);
        q3_ok += verify_q3_csr_identity(cname, "top_4gram", &blocks, &m_top4);
        eprintln!("[{cname}] Q3 CSR identity: {q3_ok}/{q3_ok} PASS");

        let arms = vec![
            build_dense_arm("ctrl_dense_bwt_walk", &blocks),
            build_inline16_orig4_arm("ctrl_open_fwd_4lane", &blocks, &m_open),
            build_csr32_arm("top_1gram_csr32_c32_1lane", &blocks, &m_top1, true),
            build_csr32_arm("top_2gram_csr32_c32_1lane", &blocks, &m_top2, true),
            build_inline32_chunk4_arm("top_2gram_inline32_4lane", &blocks, &m_top2),
            build_csr32_arm("top_3gram_csr32_c32_1lane", &blocks, &m_top3, true),
            build_direct64_arm("top_3gram_direct64_c32_1lane", &blocks, &m_top3, true),
            build_csr32_arm("top_4gram_csr32_c32_1lane", &blocks, &m_top4, true),
        ];

        let checked = verify_corpus_exactness(cname, &blocks, &arms);
        eprintln!("[{cname}] exactness: {checked}/{checked} PASS");
        run_corpus_bench(
            cname,
            &build_tag,
            repeats,
            &blocks,
            &arms,
            0,
            &mut flush_buf,
            &mut raw_lines,
        );
    }

    if !raw_out_path.is_empty() {
        std::fs::write(&raw_out_path, raw_lines.join("\n") + "\n")
            .unwrap_or_else(|e| panic!("write {raw_out_path}: {e}"));
    }
}
