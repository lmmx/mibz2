//! Diagnosing the 4-lane consumer regression on sparse k-gram BWT first-return maps
//! and comparing zero-memcpy chunk16, inline32, flat-span, and direct-span64 layouts.
//!
//! Frozen pre-data registration: registration.md beside this crate (commit 9568ad07).
//! Standalone probe: `#![forbid(unsafe_code)]`, zero edits to `src/`.
//!
//! Usage:
//!   kgram-4lane-consumer-bench <wikidata.bz2> [--repeats 7] [--build-tag baseline|native]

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
// Block geometry and anchor-set builders (matching return-bands-consumer-bench)
// ---------------------------------------------------------------------------

struct BlockGeom {
    fl: Vec<u32>,
    f_byte: Vec<u8>,
    l_runs: Vec<(usize, usize)>,
    top1_2gram: (usize, usize),
    top1_3gram: (usize, usize),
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

    let mut top1_2gram = (0usize, 0usize);
    let mut top1_2_len = 0usize;
    {
        let mut prev_key: Option<(u8, u8)> = None;
        let mut run_lo = 0usize;
        for x in 0..=n {
            let key = if x < n {
                Some((f_byte[x], f_byte[fl[x] as usize]))
            } else {
                None
            };
            if key != prev_key {
                if prev_key.is_some() {
                    let len = x - run_lo;
                    if len > top1_2_len {
                        top1_2_len = len;
                        top1_2gram = (run_lo, x);
                    }
                }
                run_lo = x;
                prev_key = key;
            }
        }
    }

    let mut top1_3gram = (0usize, 0usize);
    let mut top1_3_len = 0usize;
    {
        let mut prev_key: Option<(u8, u8, u8)> = None;
        let mut run_lo = 0usize;
        for x in 0..=n {
            let key = if x < n {
                let y1 = fl[x] as usize;
                let y2 = fl[y1] as usize;
                Some((f_byte[x], f_byte[y1], f_byte[y2]))
            } else {
                None
            };
            if key != prev_key {
                if prev_key.is_some() {
                    let len = x - run_lo;
                    if len > top1_3_len {
                        top1_3_len = len;
                        top1_3gram = (run_lo, x);
                    }
                }
                run_lo = x;
                prev_key = key;
            }
        }
    }

    BlockGeom {
        fl,
        f_byte,
        l_runs,
        top1_2gram,
        top1_3gram,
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

/// Exact RePair phrase contraction over `l_le_16` anchors (matching return-bands-consumer-bench).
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
    let mut code = vec![0u32; m];
    let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut word_len: Vec<u32> = Vec::new();
    let mut tmp_w = Vec::new();

    for (u, &x) in anchors.iter().enumerate() {
        tmp_w.clear();
        let mut y = x;
        loop {
            tmp_w.push(geom.f_byte[y]);
            y = geom.fl[y] as usize;
            if base_mask[y] {
                break;
            }
        }
        let v = row_to_u[y];
        next[u] = v;
        prev[v as usize] = u as u32;
        let cid = if let Some(&c) = word_map.get(&tmp_w) {
            c
        } else {
            let c = word_len.len() as u32;
            word_len.push(tmp_w.len() as u32);
            word_map.insert(tmp_w.clone(), c);
            c
        };
        code[u] = cid;
    }

    struct PairRec {
        a: u32,
        b: u32,
        count: u32,
        head: u32,
    }

    let mut alive = vec![true; m];
    let mut pairs: Vec<PairRec> = Vec::new();
    let mut pair_map: HashMap<u64, u32> = HashMap::with_capacity(m / 2 + 64);
    let mut occ_pair = vec![NONE; m];
    let mut occ_prev = vec![NONE; m];
    let mut occ_next = vec![NONE; m];
    let mut heap: BinaryHeap<(u32, u32)> = BinaryHeap::new();

    let remove_occ = |u: u32,
                      pairs: &mut [PairRec],
                      occ_pair: &mut [u32],
                      occ_prev: &mut [u32],
                      occ_next: &mut [u32]| {
        let ui = u as usize;
        let pid = occ_pair[ui];
        if pid == NONE {
            return;
        }
        let p = occ_prev[ui];
        let nx = occ_next[ui];
        if p == NONE {
            pairs[pid as usize].head = nx;
        } else {
            occ_next[p as usize] = nx;
        }
        if nx != NONE {
            occ_prev[nx as usize] = p;
        }
        occ_pair[ui] = NONE;
        occ_prev[ui] = NONE;
        occ_next[ui] = NONE;
        pairs[pid as usize].count -= 1;
    };

    #[allow(clippy::too_many_arguments)]
    let add_occ = |u: u32,
                   alive: &[bool],
                   next: &[u32],
                   code: &[u32],
                   word_len: &[u32],
                   pairs: &mut Vec<PairRec>,
                   pair_map: &mut HashMap<u64, u32>,
                   occ_pair: &mut [u32],
                   occ_prev: &mut [u32],
                   occ_next: &mut [u32],
                   heap: &mut BinaryHeap<(u32, u32)>| {
        let ui = u as usize;
        if !alive[ui] {
            return;
        }
        let v = next[ui];
        if v == mark || v == u || !alive[v as usize] {
            return;
        }
        let ca = code[ui];
        let cb = code[v as usize];
        let combined = word_len[ca as usize] as usize + word_len[cb as usize] as usize;
        if max_word_len > 0 && combined > max_word_len {
            return;
        }
        let key = (u64::from(ca) << 32) | u64::from(cb);
        let pid = match pair_map.get(&key) {
            Some(&id) => id,
            None => {
                let id = pairs.len() as u32;
                pairs.push(PairRec {
                    a: ca,
                    b: cb,
                    count: 0,
                    head: NONE,
                });
                pair_map.insert(key, id);
                id
            }
        };
        let pr = &mut pairs[pid as usize];
        let old_head = pr.head;
        occ_pair[ui] = pid;
        occ_prev[ui] = NONE;
        occ_next[ui] = old_head;
        if old_head != NONE {
            occ_prev[old_head as usize] = u;
        }
        pr.head = u;
        pr.count += 1;
        if pr.count >= tau {
            heap.push((pr.count, u32::MAX - pid));
        }
    };

    for u in 0..m {
        add_occ(
            u as u32,
            &alive,
            &next,
            &code,
            &word_len,
            &mut pairs,
            &mut pair_map,
            &mut occ_pair,
            &mut occ_prev,
            &mut occ_next,
            &mut heap,
        );
    }

    let mut targets: Vec<u32> = Vec::new();
    while let Some((cnt, rev_pid)) = heap.pop() {
        let pid = u32::MAX - rev_pid;
        if cnt < tau {
            break;
        }
        let pr_cnt = pairs[pid as usize].count;
        if pr_cnt != cnt {
            if pr_cnt >= tau {
                heap.push((pr_cnt, rev_pid));
            }
            continue;
        }
        let ca = pairs[pid as usize].a;
        let cb = pairs[pid as usize].b;
        let new_len = word_len[ca as usize] + word_len[cb as usize];
        if max_word_len > 0 && new_len as usize > max_word_len {
            continue;
        }

        targets.clear();
        let mut cur = pairs[pid as usize].head;
        while cur != NONE {
            targets.push(cur);
            cur = occ_next[cur as usize];
        }
        if targets.len() < tau as usize {
            continue;
        }

        if ca == cb {
            let mut valid_count = 0usize;
            let mut blocked: HashSet<u32> = HashSet::new();
            for &u in &targets {
                let v = next[u as usize];
                if alive[u as usize]
                    && alive[v as usize]
                    && v != mark
                    && v != u
                    && code[u as usize] == ca
                    && code[v as usize] == cb
                    && !blocked.contains(&u)
                    && !blocked.contains(&v)
                {
                    blocked.insert(u);
                    blocked.insert(v);
                    valid_count += 1;
                }
            }
            if valid_count < tau as usize {
                continue;
            }
        }

        let new_code = word_len.len() as u32;
        word_len.push(new_len);

        for &u in &targets {
            let ui = u as usize;
            if !alive[ui] {
                continue;
            }
            let v = next[ui];
            let vi = v as usize;
            if !alive[vi] || v == mark || v == u || code[ui] != ca || code[vi] != cb {
                continue;
            }
            let pu = prev[ui];
            let w = next[vi];

            if pu != u && pu != v {
                remove_occ(pu, &mut pairs, &mut occ_pair, &mut occ_prev, &mut occ_next);
            }
            remove_occ(u, &mut pairs, &mut occ_pair, &mut occ_prev, &mut occ_next);
            remove_occ(v, &mut pairs, &mut occ_pair, &mut occ_prev, &mut occ_next);

            alive[vi] = false;
            code[ui] = new_code;
            next[ui] = w;
            prev[w as usize] = u;

            if pu != u && alive[pu as usize] {
                add_occ(
                    pu,
                    &alive,
                    &next,
                    &code,
                    &word_len,
                    &mut pairs,
                    &mut pair_map,
                    &mut occ_pair,
                    &mut occ_prev,
                    &mut occ_next,
                    &mut heap,
                );
            }
            add_occ(
                u,
                &alive,
                &next,
                &code,
                &word_len,
                &mut pairs,
                &mut pair_map,
                &mut occ_pair,
                &mut occ_prev,
                &mut occ_next,
                &mut heap,
            );
        }
    }

    let mut mask = vec![false; n];
    for (u, &x) in anchors.iter().enumerate() {
        if alive[u] {
            mask[x] = true;
        }
    }
    assert!(mask[orig_ptr]);
    mask
}

// ---------------------------------------------------------------------------
// Shared exact utilities & safe zero-memcpy chunk copy helpers
// ---------------------------------------------------------------------------

#[inline(always)]
fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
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
// Lane metadata structures (charged in full)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Lane4Orig {
    starts: [u32; 4],
    byte_offs: [usize; 4],
    ends: [usize; 4],
    steps: [usize; 4],
}

#[derive(Clone, Copy)]
struct Lane2Chunk {
    starts: [u32; 2],
    byte_offs: [usize; 2],
    steps: [usize; 2],
    min_safe: usize,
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
    Chunk2(Lane2Chunk),
    Chunk4(Lane4Chunk),
}

impl LanePlan {
    fn meta_bytes(&self) -> usize {
        match self {
            LanePlan::One => 0,
            LanePlan::Orig4(_) => std::mem::size_of::<Lane4Orig>(),
            LanePlan::Chunk2(_) => std::mem::size_of::<Lane2Chunk>(),
            LanePlan::Chunk4(_) => std::mem::size_of::<Lane4Chunk>(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LaneMode {
    One,
    Orig4,
    Chunk2,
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
        LaneMode::One => LanePlan::One,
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
        LaneMode::Chunk2 => {
            let s1 = total_steps / 2;
            let split = [0, s1, total_steps];
            let starts = [cycle_verts[0], cycle_verts[s1]];
            let byte_offs = [cycle_offs[0], cycle_offs[s1]];
            let limits = [byte_offs[1], n + chunk_k];
            let steps = [s1, total_steps - s1];
            let mut safe = [0usize; 2];
            for k in 0..2 {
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
            let min_safe = safe[0].min(safe[1]);
            LanePlan::Chunk2(Lane2Chunk {
                starts,
                byte_offs,
                steps,
                min_safe,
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
// Structural word-length histogram (Q1 diagnosis)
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
    dist_1: u64,
    dist_2_16: u64,
    dist_17_32: u64,
    dist_33_64: u64,
    dist_gt64: u64,
    u1_visits: u64,
    u1_bytes: u64,
}

fn bin_entropy(p: f64) -> f64 {
    if p <= 0.0 || p >= 1.0 {
        0.0
    } else {
        -(p * p.log2() + (1.0 - p) * (1.0 - p).log2())
    }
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
            let wl = word_lens[wid];
            h.distinct_words += 1;
            match wl {
                1 => h.dist_1 += 1,
                2..=16 => h.dist_2_16 += 1,
                17..=32 => h.dist_17_32 += 1,
                33..=64 => h.dist_33_64 += 1,
                _ => h.dist_gt64 += 1,
            }
            if cnt == 1 && wl > 1 {
                h.u1_visits += 1;
                h.u1_bytes += wl as u64;
            }
        }
    }
    h
}

// ---------------------------------------------------------------------------
// Layout 1: Inline16Map (supports both orig memcpy and zero-memcpy chunk16)
// ---------------------------------------------------------------------------

struct WordDict16 {
    inline16: Vec<[u8; INLINE16]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
    payload_bytes: usize,
}

impl WordDict16 {
    fn new() -> Self {
        let mut inline16 = Vec::with_capacity(256);
        for c in 0..=255u8 {
            let mut slot = [0u8; INLINE16];
            slot[0] = c;
            inline16.push(slot);
        }
        let lens = vec![1u8; 256];
        Self {
            inline16,
            lens,
            spelling: Vec::new(),
            payload_bytes: 0,
        }
    }

    fn intern(&mut self, word: &[u8], map: &mut HashMap<Vec<u8>, u32>) -> u32 {
        debug_assert!(!word.is_empty());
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
            slot[..4].copy_from_slice(&start.to_le_bytes());
            slot[4..8].copy_from_slice(&end.to_le_bytes());
            self.inline16.push(slot);
            self.lens.push(LONG);
        }
        self.payload_bytes += word.len();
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

    fn finish_pad(&mut self, pad: usize) {
        if pad > 0 {
            self.spelling.resize(self.spelling.len() + pad, 0);
        }
    }

    fn total_bytes(&self) -> usize {
        self.inline16.len() * INLINE16 + self.lens.len() + self.spelling.len()
    }
}

#[inline(always)]
fn long_word_16<'a>(slot: &[u8; INLINE16], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &spelling[start..end]
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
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
            long_word_16(&inline16[code], spelling)
        } else {
            &inline16[code][..usize::from(len)]
        };
        let take = word.len().min(end - *at);
        out[*at..*at + take].copy_from_slice(&word[..take]);
        *at += take;
    }
}

#[inline(always)]
fn emit_word16_chunk(
    code: usize,
    inline16: &[[u8; INLINE16]],
    lens: &[u8],
    spelling: &[u8],
    at: &mut usize,
    out: &mut [u8],
) {
    let len = lens[code];
    if len != LONG {
        let p = *at;
        out[p..p + INLINE16].copy_from_slice(&inline16[code]);
        *at = p + usize::from(len);
    } else {
        let slot = &inline16[code];
        let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
        let end_s = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
        copy_chunks_16(spelling, start, end_s - start, out, at);
    }
}

#[inline(always)]
fn emit_word16_exact(
    code: usize,
    inline16: &[[u8; INLINE16]],
    lens: &[u8],
    spelling: &[u8],
    at: &mut usize,
    out: &mut [u8],
) {
    let len = lens[code];
    let word = if len == LONG {
        long_word_16(&inline16[code], spelling)
    } else {
        &inline16[code][..usize::from(len)]
    };
    let p = *at;
    out[p..p + word.len()].copy_from_slice(word);
    *at = p + word.len();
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
        pad_spelling: bool,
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
        assert_ne!(mark, u32::MAX);

        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut dict = WordDict16::new();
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
            let c = dict.intern(&tmp, &mut word_map);
            raw_next.push(v);
            raw_code.push(c);
        }
        if pad_spelling {
            dict.finish_pad(INLINE16);
        }

        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if dict.inline16.len() <= code_cap {
            let e: Vec<u32> = raw_next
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

    fn total_bytes(&self) -> usize {
        self.struct_bytes() + self.dict.total_bytes()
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

#[inline(never)]
fn consume_inline16_chunk_1lane(rep: &Inline16Map, out: &mut Vec<u8>) {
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
    if extra.is_empty() {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = (edge >> bits) as usize;
            j = edge & mask;
            emit_word16_chunk(code, inline16, lens, spelling, &mut at, out);
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let code = extra[j as usize] as usize;
            j = edge & mask;
            emit_word16_chunk(code, inline16, lens, spelling, &mut at, out);
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
fn consume_inline16_chunk_2lane(rep: &Inline16Map, out: &mut Vec<u8>) {
    let LanePlan::Chunk2(l2) = rep.plan else {
        consume_inline16_chunk_1lane(rep, out);
        return;
    };
    if !rep.extra.is_empty() {
        consume_inline16_chunk_1lane(rep, out);
        return;
    }
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &rep.edges;
    let inline16 = &rep.dict.inline16;
    let lens = &rep.dict.lens;
    let spelling = &rep.dict.spelling;

    let (mut j0, mut j1) = (l2.starts[0], l2.starts[1]);
    let (mut a0, mut a1) = (l2.byte_offs[0], l2.byte_offs[1]);

    for _ in 0..l2.min_safe {
        let ed0 = edges[j0 as usize];
        let ed1 = edges[j1 as usize];
        j0 = ed0 & mask;
        j1 = ed1 & mask;
        emit_word16_chunk(
            (ed0 >> bits) as usize,
            inline16,
            lens,
            spelling,
            &mut a0,
            out,
        );
        emit_word16_chunk(
            (ed1 >> bits) as usize,
            inline16,
            lens,
            spelling,
            &mut a1,
            out,
        );
    }

    let mut rem_j = [j0, j1];
    let mut rem_a = [a0, a1];
    for lane in 0..2 {
        for _ in l2.min_safe..l2.steps[lane] {
            let ed = edges[rem_j[lane] as usize];
            rem_j[lane] = ed & mask;
            emit_word16_exact(
                (ed >> bits) as usize,
                inline16,
                lens,
                spelling,
                &mut rem_a[lane],
                out,
            );
        }
    }
    out.truncate(n);
}

#[inline(never)]
fn consume_inline16_chunk_4lane(rep: &Inline16Map, out: &mut Vec<u8>) {
    let LanePlan::Chunk4(l4) = rep.plan else {
        consume_inline16_chunk_1lane(rep, out);
        return;
    };
    if !rep.extra.is_empty() {
        consume_inline16_chunk_1lane(rep, out);
        return;
    }
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &rep.edges;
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

    for _ in 0..l4.min_safe {
        let ed0 = edges[j0 as usize];
        let ed1 = edges[j1 as usize];
        let ed2 = edges[j2 as usize];
        let ed3 = edges[j3 as usize];
        j0 = ed0 & mask;
        j1 = ed1 & mask;
        j2 = ed2 & mask;
        j3 = ed3 & mask;
        emit_word16_chunk(
            (ed0 >> bits) as usize,
            inline16,
            lens,
            spelling,
            &mut a0,
            out,
        );
        emit_word16_chunk(
            (ed1 >> bits) as usize,
            inline16,
            lens,
            spelling,
            &mut a1,
            out,
        );
        emit_word16_chunk(
            (ed2 >> bits) as usize,
            inline16,
            lens,
            spelling,
            &mut a2,
            out,
        );
        emit_word16_chunk(
            (ed3 >> bits) as usize,
            inline16,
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
            emit_word16_exact(
                (ed >> bits) as usize,
                inline16,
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
// Layout 2: Inline32Map (32B inline slots + zero-memcpy chunk32 for >32B)
// ---------------------------------------------------------------------------

struct WordDict32 {
    inline32: Vec<[u8; INLINE32]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
    payload_bytes: usize,
}

impl WordDict32 {
    fn new() -> Self {
        let mut inline32 = Vec::with_capacity(256);
        for c in 0..=255u8 {
            let mut slot = [0u8; INLINE32];
            slot[0] = c;
            inline32.push(slot);
        }
        let lens = vec![1u8; 256];
        Self {
            inline32,
            lens,
            spelling: Vec::new(),
            payload_bytes: 0,
        }
    }

    fn intern(&mut self, word: &[u8], map: &mut HashMap<Vec<u8>, u32>) -> u32 {
        debug_assert!(!word.is_empty());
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
            slot[..4].copy_from_slice(&start.to_le_bytes());
            slot[4..8].copy_from_slice(&end.to_le_bytes());
            self.inline32.push(slot);
            self.lens.push(LONG);
        }
        self.payload_bytes += word.len();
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
        let end_s = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
        copy_chunks_32(spelling, start, end_s - start, out, at);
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
        let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
        &spelling[start..end]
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
        assert_ne!(mark, u32::MAX);

        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut dict = WordDict32::new();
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
            let c = dict.intern(&tmp, &mut word_map);
            raw_next.push(v);
            raw_code.push(c);
        }
        dict.finish_pad();

        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if dict.inline32.len() <= code_cap {
            let e: Vec<u32> = raw_next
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

    fn total_bytes(&self) -> usize {
        self.struct_bytes() + self.dict.total_bytes()
    }
}

#[inline(never)]
fn consume_inline32_1lane(rep: &Inline32Map, out: &mut Vec<u8>) {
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
fn consume_inline32_2lane(rep: &Inline32Map, out: &mut Vec<u8>) {
    let LanePlan::Chunk2(l2) = rep.plan else {
        consume_inline32_1lane(rep, out);
        return;
    };
    if !rep.extra.is_empty() {
        consume_inline32_1lane(rep, out);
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

    let (mut j0, mut j1) = (l2.starts[0], l2.starts[1]);
    let (mut a0, mut a1) = (l2.byte_offs[0], l2.byte_offs[1]);

    for _ in 0..l2.min_safe {
        let ed0 = edges[j0 as usize];
        let ed1 = edges[j1 as usize];
        j0 = ed0 & mask;
        j1 = ed1 & mask;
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
    }

    let mut rem_j = [j0, j1];
    let mut rem_a = [a0, a1];
    for lane in 0..2 {
        for _ in l2.min_safe..l2.steps[lane] {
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

#[inline(never)]
fn consume_inline32_4lane(rep: &Inline32Map, out: &mut Vec<u8>) {
    let LanePlan::Chunk4(l4) = rep.plan else {
        consume_inline32_1lane(rep, out);
        return;
    };
    if !rep.extra.is_empty() {
        consume_inline32_1lane(rep, out);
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
    payload_bytes: usize,
    plan: LanePlan,
    visits: u64,
}

impl FlatSpanMap {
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
        assert_ne!(mark, u32::MAX);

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
        let mut payload_bytes = 0usize;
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
                if tmp.len() > 1 {
                    payload_bytes += tmp.len();
                }
                word_map.insert(tmp.clone(), id);
                id
            };
            raw_next.push(v);
            raw_code.push(c);
        }
        spelling.resize(spelling.len() + INLINE16, 0);

        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if spans.len() <= code_cap {
            let e: Vec<u32> = raw_next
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
            let wl = (spans[code] >> 32) as usize;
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
            spans,
            spelling,
            payload_bytes,
            plan,
            visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4 + self.plan.meta_bytes()
    }

    fn dict_bytes(&self) -> usize {
        self.spans.len() * 8 + self.spelling.len()
    }

    fn total_bytes(&self) -> usize {
        self.struct_bytes() + self.dict_bytes()
    }
}

#[inline(never)]
fn consume_flat_1lane(rep: &FlatSpanMap, out: &mut Vec<u8>) {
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
fn consume_flat_2lane(rep: &FlatSpanMap, out: &mut Vec<u8>) {
    let LanePlan::Chunk2(l2) = rep.plan else {
        consume_flat_1lane(rep, out);
        return;
    };
    if !rep.extra.is_empty() {
        consume_flat_1lane(rep, out);
        return;
    }
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &rep.edges;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    let (mut j0, mut j1) = (l2.starts[0], l2.starts[1]);
    let (mut a0, mut a1) = (l2.byte_offs[0], l2.byte_offs[1]);

    for _ in 0..l2.min_safe {
        let ed0 = edges[j0 as usize];
        let ed1 = edges[j1 as usize];
        j0 = ed0 & mask;
        j1 = ed1 & mask;
        let sp0 = spans[(ed0 >> bits) as usize];
        let sp1 = spans[(ed1 >> bits) as usize];
        copy_chunks_16(
            spelling,
            sp0 as u32 as usize,
            (sp0 >> 32) as usize,
            out,
            &mut a0,
        );
        copy_chunks_16(
            spelling,
            sp1 as u32 as usize,
            (sp1 >> 32) as usize,
            out,
            &mut a1,
        );
    }

    let mut rem_j = [j0, j1];
    let mut rem_a = [a0, a1];
    for lane in 0..2 {
        for _ in l2.min_safe..l2.steps[lane] {
            let ed = edges[rem_j[lane] as usize];
            rem_j[lane] = ed & mask;
            let sp = spans[(ed >> bits) as usize];
            let s = sp as u32 as usize;
            let len = (sp >> 32) as usize;
            let p = rem_a[lane];
            out[p..p + len].copy_from_slice(&spelling[s..s + len]);
            rem_a[lane] = p + len;
        }
    }
    out.truncate(n);
}

#[inline(never)]
fn consume_flat_4lane(rep: &FlatSpanMap, out: &mut Vec<u8>) {
    let LanePlan::Chunk4(l4) = rep.plan else {
        consume_flat_1lane(rep, out);
        return;
    };
    if !rep.extra.is_empty() {
        consume_flat_1lane(rep, out);
        return;
    }
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &rep.edges;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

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
        let sp0 = spans[(ed0 >> bits) as usize];
        let sp1 = spans[(ed1 >> bits) as usize];
        let sp2 = spans[(ed2 >> bits) as usize];
        let sp3 = spans[(ed3 >> bits) as usize];
        copy_chunks_16(
            spelling,
            sp0 as u32 as usize,
            (sp0 >> 32) as usize,
            out,
            &mut a0,
        );
        copy_chunks_16(
            spelling,
            sp1 as u32 as usize,
            (sp1 >> 32) as usize,
            out,
            &mut a1,
        );
        copy_chunks_16(
            spelling,
            sp2 as u32 as usize,
            (sp2 >> 32) as usize,
            out,
            &mut a2,
        );
        copy_chunks_16(
            spelling,
            sp3 as u32 as usize,
            (sp3 >> 32) as usize,
            out,
            &mut a3,
        );
    }

    let mut rem_j = [j0, j1, j2, j3];
    let mut rem_a = [a0, a1, a2, a3];
    for lane in 0..4 {
        for _ in l4.min_safe..l4.steps[lane] {
            let ed = edges[rem_j[lane] as usize];
            rem_j[lane] = ed & mask;
            let sp = spans[(ed >> bits) as usize];
            let s = sp as u32 as usize;
            let len = (sp >> 32) as usize;
            let p = rem_a[lane];
            out[p..p + len].copy_from_slice(&spelling[s..s + len]);
            rem_a[lane] = p + len;
        }
    }
    out.truncate(n);
}

// ---------------------------------------------------------------------------
// Layout 4: DirectSpan64Map (8B packed edge -> direct padded spelling, 2 hops)
// ---------------------------------------------------------------------------

struct DirectSpan64Map {
    n: usize,
    mark: u32,
    edges64: Vec<u64>,
    fallback: Vec<(u32, u32, u32)>,
    spelling: Vec<u8>,
    payload_bytes: usize,
    plan: LanePlan,
    visits: u64,
}

impl DirectSpan64Map {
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
        assert_ne!(mark, u32::MAX);

        let mut spelling: Vec<u8> = Vec::new();
        let mut word_map: HashMap<Vec<u8>, (u32, u32)> = HashMap::new();
        let mut raw: Vec<(u32, u32, u32)> = Vec::with_capacity(m);
        let mut payload_bytes = 0usize;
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
                if tmp.len() > 1 {
                    payload_bytes += tmp.len();
                }
                word_map.insert(tmp.clone(), (s, l));
                (s, l)
            };
            max_len = max_len.max(len as usize);
            raw.push((v, start, len));
        }
        let raw_spelling_len = spelling.len();
        spelling.resize(raw_spelling_len + INLINE16, 0);

        let fits_u64 = m < (1 << NEXT_BITS)
            && raw_spelling_len < (1 << SPAN_BITS)
            && max_len < (1 << SPAN_BITS);
        let (edges64, fallback) = if fits_u64 {
            let e: Vec<u64> = raw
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

        let mut cycle_verts = Vec::with_capacity(m);
        let mut cycle_offs = Vec::with_capacity(m);
        let mut cycle_lens = Vec::with_capacity(m);
        let mut j = mark;
        let mut at = 0usize;
        for _ in 0..m {
            cycle_verts.push(j);
            cycle_offs.push(at);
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
            cycle_lens.push(wl);
            at += wl;
            j = nx;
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
            edges64,
            fallback,
            spelling,
            payload_bytes,
            plan,
            visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges64.len() * 8 + self.fallback.len() * 12 + self.plan.meta_bytes()
    }

    fn dict_bytes(&self) -> usize {
        self.spelling.len()
    }

    fn total_bytes(&self) -> usize {
        self.struct_bytes() + self.dict_bytes()
    }
}

#[inline(never)]
fn consume_direct64_1lane(rep: &DirectSpan64Map, out: &mut Vec<u8>) {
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
fn consume_direct64_2lane(rep: &DirectSpan64Map, out: &mut Vec<u8>) {
    let LanePlan::Chunk2(l2) = rep.plan else {
        consume_direct64_1lane(rep, out);
        return;
    };
    if !rep.fallback.is_empty() {
        consume_direct64_1lane(rep, out);
        return;
    }
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let edges64 = &rep.edges64;
    let spelling = &rep.spelling;

    let (mut j0, mut j1) = (l2.starts[0], l2.starts[1]);
    let (mut a0, mut a1) = (l2.byte_offs[0], l2.byte_offs[1]);

    for _ in 0..l2.min_safe {
        let e0 = edges64[j0 as usize];
        let e1 = edges64[j1 as usize];
        j0 = (e0 & NEXT_MASK) as u32;
        j1 = (e1 & NEXT_MASK) as u32;
        copy_chunks_16(
            spelling,
            ((e0 >> NEXT_BITS) & SPAN_MASK) as usize,
            (e0 >> (NEXT_BITS + SPAN_BITS)) as usize,
            out,
            &mut a0,
        );
        copy_chunks_16(
            spelling,
            ((e1 >> NEXT_BITS) & SPAN_MASK) as usize,
            (e1 >> (NEXT_BITS + SPAN_BITS)) as usize,
            out,
            &mut a1,
        );
    }

    let mut rem_j = [j0, j1];
    let mut rem_a = [a0, a1];
    for lane in 0..2 {
        for _ in l2.min_safe..l2.steps[lane] {
            let e = edges64[rem_j[lane] as usize];
            rem_j[lane] = (e & NEXT_MASK) as u32;
            let s = ((e >> NEXT_BITS) & SPAN_MASK) as usize;
            let len = (e >> (NEXT_BITS + SPAN_BITS)) as usize;
            let p = rem_a[lane];
            out[p..p + len].copy_from_slice(&spelling[s..s + len]);
            rem_a[lane] = p + len;
        }
    }
    out.truncate(n);
}

#[inline(never)]
fn consume_direct64_4lane(rep: &DirectSpan64Map, out: &mut Vec<u8>) {
    let LanePlan::Chunk4(l4) = rep.plan else {
        consume_direct64_1lane(rep, out);
        return;
    };
    if !rep.fallback.is_empty() {
        consume_direct64_1lane(rep, out);
        return;
    }
    let n = rep.n;
    out.resize(n + INLINE16, 0);
    let edges64 = &rep.edges64;
    let spelling = &rep.spelling;

    let (mut j0, mut j1, mut j2, mut j3) = (l4.starts[0], l4.starts[1], l4.starts[2], l4.starts[3]);
    let (mut a0, mut a1, mut a2, mut a3) = (
        l4.byte_offs[0],
        l4.byte_offs[1],
        l4.byte_offs[2],
        l4.byte_offs[3],
    );

    for _ in 0..l4.min_safe {
        let e0 = edges64[j0 as usize];
        let e1 = edges64[j1 as usize];
        let e2 = edges64[j2 as usize];
        let e3 = edges64[j3 as usize];
        j0 = (e0 & NEXT_MASK) as u32;
        j1 = (e1 & NEXT_MASK) as u32;
        j2 = (e2 & NEXT_MASK) as u32;
        j3 = (e3 & NEXT_MASK) as u32;
        copy_chunks_16(
            spelling,
            ((e0 >> NEXT_BITS) & SPAN_MASK) as usize,
            (e0 >> (NEXT_BITS + SPAN_BITS)) as usize,
            out,
            &mut a0,
        );
        copy_chunks_16(
            spelling,
            ((e1 >> NEXT_BITS) & SPAN_MASK) as usize,
            (e1 >> (NEXT_BITS + SPAN_BITS)) as usize,
            out,
            &mut a1,
        );
        copy_chunks_16(
            spelling,
            ((e2 >> NEXT_BITS) & SPAN_MASK) as usize,
            (e2 >> (NEXT_BITS + SPAN_BITS)) as usize,
            out,
            &mut a2,
        );
        copy_chunks_16(
            spelling,
            ((e3 >> NEXT_BITS) & SPAN_MASK) as usize,
            (e3 >> (NEXT_BITS + SPAN_BITS)) as usize,
            out,
            &mut a3,
        );
    }

    let mut rem_j = [j0, j1, j2, j3];
    let mut rem_a = [a0, a1, a2, a3];
    for lane in 0..4 {
        for _ in l4.min_safe..l4.steps[lane] {
            let e = edges64[rem_j[lane] as usize];
            rem_j[lane] = (e & NEXT_MASK) as u32;
            let s = ((e >> NEXT_BITS) & SPAN_MASK) as usize;
            let len = (e >> (NEXT_BITS + SPAN_BITS)) as usize;
            let p = rem_a[lane];
            out[p..p + len].copy_from_slice(&spelling[s..s + len]);
            rem_a[lane] = p + len;
        }
    }
    out.truncate(n);
}

// ---------------------------------------------------------------------------
// Arm bundle & stats
// ---------------------------------------------------------------------------

enum ArmData {
    Inl16Orig1(Vec<Inline16Map>),
    Inl16Orig4(Vec<Inline16Map>),
    Inl16Chunk1(Vec<Inline16Map>),
    Inl16Chunk2(Vec<Inline16Map>),
    Inl16Chunk4(Vec<Inline16Map>),
    Inl32Chunk1(Vec<Inline32Map>),
    Inl32Chunk2(Vec<Inline32Map>),
    Inl32Chunk4(Vec<Inline32Map>),
    Flat1(Vec<FlatSpanMap>),
    Flat2(Vec<FlatSpanMap>),
    Flat4(Vec<FlatSpanMap>),
    Direct64_1(Vec<DirectSpan64Map>),
    Direct64_2(Vec<DirectSpan64Map>),
    Direct64_4(Vec<DirectSpan64Map>),
}

struct ArmBundle {
    name: &'static str,
    data: ArmData,
    build_ms: f64,
}

impl ArmBundle {
    fn len(&self) -> usize {
        match &self.data {
            ArmData::Inl16Orig1(v)
            | ArmData::Inl16Orig4(v)
            | ArmData::Inl16Chunk1(v)
            | ArmData::Inl16Chunk2(v)
            | ArmData::Inl16Chunk4(v) => v.len(),
            ArmData::Inl32Chunk1(v) | ArmData::Inl32Chunk2(v) | ArmData::Inl32Chunk4(v) => v.len(),
            ArmData::Flat1(v) | ArmData::Flat2(v) | ArmData::Flat4(v) => v.len(),
            ArmData::Direct64_1(v) | ArmData::Direct64_2(v) | ArmData::Direct64_4(v) => v.len(),
        }
    }

    fn consume_one(&self, i: usize, out: &mut Vec<u8>) {
        match &self.data {
            ArmData::Inl16Orig1(v) => consume_inline16_orig_1lane(&v[i], out),
            ArmData::Inl16Orig4(v) => consume_inline16_orig_4lane(&v[i], out),
            ArmData::Inl16Chunk1(v) => consume_inline16_chunk_1lane(&v[i], out),
            ArmData::Inl16Chunk2(v) => consume_inline16_chunk_2lane(&v[i], out),
            ArmData::Inl16Chunk4(v) => consume_inline16_chunk_4lane(&v[i], out),
            ArmData::Inl32Chunk1(v) => consume_inline32_1lane(&v[i], out),
            ArmData::Inl32Chunk2(v) => consume_inline32_2lane(&v[i], out),
            ArmData::Inl32Chunk4(v) => consume_inline32_4lane(&v[i], out),
            ArmData::Flat1(v) => consume_flat_1lane(&v[i], out),
            ArmData::Flat2(v) => consume_flat_2lane(&v[i], out),
            ArmData::Flat4(v) => consume_flat_4lane(&v[i], out),
            ArmData::Direct64_1(v) => consume_direct64_1lane(&v[i], out),
            ArmData::Direct64_2(v) => consume_direct64_2lane(&v[i], out),
            ArmData::Direct64_4(v) => consume_direct64_4lane(&v[i], out),
        }
    }
}

struct ArmStats {
    visits: u64,
    wide_blks: usize,
    struct_bytes: usize,
    dict_bytes: usize,
    payload_bytes: usize,
    total_bytes: usize,
}

fn collect_stats(arm: &ArmBundle) -> ArmStats {
    let mut s = ArmStats {
        visits: 0,
        wide_blks: 0,
        struct_bytes: 0,
        dict_bytes: 0,
        payload_bytes: 0,
        total_bytes: 0,
    };
    match &arm.data {
        ArmData::Inl16Orig1(v)
        | ArmData::Inl16Orig4(v)
        | ArmData::Inl16Chunk1(v)
        | ArmData::Inl16Chunk2(v)
        | ArmData::Inl16Chunk4(v) => {
            for r in v {
                s.visits += r.visits;
                if !r.extra.is_empty() {
                    s.wide_blks += 1;
                }
                s.struct_bytes += r.struct_bytes();
                s.dict_bytes += r.dict.total_bytes();
                s.payload_bytes += r.dict.payload_bytes;
                s.total_bytes += r.total_bytes();
            }
        }
        ArmData::Inl32Chunk1(v) | ArmData::Inl32Chunk2(v) | ArmData::Inl32Chunk4(v) => {
            for r in v {
                s.visits += r.visits;
                if !r.extra.is_empty() {
                    s.wide_blks += 1;
                }
                s.struct_bytes += r.struct_bytes();
                s.dict_bytes += r.dict.total_bytes();
                s.payload_bytes += r.dict.payload_bytes;
                s.total_bytes += r.total_bytes();
            }
        }
        ArmData::Flat1(v) | ArmData::Flat2(v) | ArmData::Flat4(v) => {
            for r in v {
                s.visits += r.visits;
                if !r.extra.is_empty() {
                    s.wide_blks += 1;
                }
                s.struct_bytes += r.struct_bytes();
                s.dict_bytes += r.dict_bytes();
                s.payload_bytes += r.payload_bytes;
                s.total_bytes += r.total_bytes();
            }
        }
        ArmData::Direct64_1(v) | ArmData::Direct64_2(v) | ArmData::Direct64_4(v) => {
            for r in v {
                s.visits += r.visits;
                if !r.fallback.is_empty() {
                    s.wide_blks += 1;
                }
                s.struct_bytes += r.struct_bytes();
                s.dict_bytes += r.dict_bytes();
                s.payload_bytes += r.payload_bytes;
                s.total_bytes += r.total_bytes();
            }
        }
    }
    s
}

// ---------------------------------------------------------------------------
// Synthetic exactness suite (covering edge cases, long words, lane boundaries)
// ---------------------------------------------------------------------------

fn bwt_encode_naive(text: &[u8]) -> (Vec<u8>, usize) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = text[(a + k) % n];
            let cb = text[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0usize;
    for (i, &r) in rots.iter().enumerate() {
        if r == 0 {
            orig_ptr = i;
        }
        l.push(text[(r + n - 1) % n]);
    }
    (l, orig_ptr)
}

fn run_synthetic_exactness() {
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    cases.push(("n1", b"a".to_vec()));
    cases.push(("n2", b"ab".to_vec()));
    cases.push(("periodic_16", b"abac".repeat(4)));
    cases.push(("periodic_256", b"abac".repeat(64)));
    cases.push(("run_heavy", {
        let mut v = Vec::new();
        for i in 0..40u8 {
            v.extend(std::iter::repeat_n(b'a' + (i % 4), 25));
            v.push(b'x' + (i % 3));
        }
        v
    }));
    cases.push(("json_rep", {
        let mut v = Vec::new();
        for i in 0..120u32 {
            v.extend_from_slice(
                format!(
                    "{{\"id\":\"Q{}\",\"type\":\"item\",\"claims\":{{\"P31\":\"Q5\"}}}}\n",
                    i % 19
                )
                .as_bytes(),
            );
        }
        v
    }));
    cases.push(("dense_lcg", {
        let mut x = 0x1234_5678u32;
        (0..2500)
            .map(|_| {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                ((x >> 24) as u8) % 37 + b' '
            })
            .collect()
    }));
    // Explicit multi-chunk long-word + tight lane-boundary stress fixture (words 1..96 B).
    cases.push(("long_boundary", {
        let mut v = Vec::new();
        for i in 0..140usize {
            v.extend_from_slice(b"###");
            let wlen = (i * 17) % 93;
            for k in 0..wlen {
                v.push(b'a' + ((i + k * 7) % 26) as u8);
            }
        }
        v
    }));

    let mut out = Vec::new();
    let mut checked = 0usize;
    for (name, text) in &cases {
        let (l, orig_ptr) = bwt_encode_naive(text);
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let mut tv = TVector::default();
        let mut expected = Vec::new();
        build(&l, &counts, &mut tv);
        walk(&tv, orig_ptr as u32, &mut expected);
        assert_eq!(expected, *text, "bwt sanity failed on {}", name);

        let geom = build_geom(&l);
        let masks: Vec<(&str, Vec<bool>)> = vec![
            ("l_le_16", build_l_le_16_mask(&geom, n, orig_ptr)),
            ("repair_unb", build_repair_mask(&geom, n, orig_ptr, 2, 0)),
            (
                "top_2gram",
                build_interval_mask(geom.top1_2gram, n, orig_ptr),
            ),
            (
                "top_3gram",
                build_interval_mask(geom.top1_3gram, n, orig_ptr),
            ),
        ];

        for (mname, mask) in &masks {
            let checks: [(&str, ArmData); 14] = [
                (
                    "inl16_orig_1",
                    ArmData::Inl16Orig1(vec![Inline16Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::One,
                        false,
                    )]),
                ),
                (
                    "inl16_orig_4",
                    ArmData::Inl16Orig4(vec![Inline16Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Orig4,
                        false,
                    )]),
                ),
                (
                    "inl16_chunk_1",
                    ArmData::Inl16Chunk1(vec![Inline16Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::One,
                        true,
                    )]),
                ),
                (
                    "inl16_chunk_2",
                    ArmData::Inl16Chunk2(vec![Inline16Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Chunk2,
                        true,
                    )]),
                ),
                (
                    "inl16_chunk_4",
                    ArmData::Inl16Chunk4(vec![Inline16Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Chunk4,
                        true,
                    )]),
                ),
                (
                    "inl32_1",
                    ArmData::Inl32Chunk1(vec![Inline32Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::One,
                    )]),
                ),
                (
                    "inl32_2",
                    ArmData::Inl32Chunk2(vec![Inline32Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Chunk2,
                    )]),
                ),
                (
                    "inl32_4",
                    ArmData::Inl32Chunk4(vec![Inline32Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Chunk4,
                    )]),
                ),
                (
                    "flat_1",
                    ArmData::Flat1(vec![FlatSpanMap::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::One,
                    )]),
                ),
                (
                    "flat_2",
                    ArmData::Flat2(vec![FlatSpanMap::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Chunk2,
                    )]),
                ),
                (
                    "flat_4",
                    ArmData::Flat4(vec![FlatSpanMap::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Chunk4,
                    )]),
                ),
                (
                    "direct64_1",
                    ArmData::Direct64_1(vec![DirectSpan64Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::One,
                    )]),
                ),
                (
                    "direct64_2",
                    ArmData::Direct64_2(vec![DirectSpan64Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Chunk2,
                    )]),
                ),
                (
                    "direct64_4",
                    ArmData::Direct64_4(vec![DirectSpan64Map::from_mask(
                        &geom,
                        n,
                        orig_ptr,
                        mask,
                        LaneMode::Chunk4,
                    )]),
                ),
            ];
            for (cname, data) in checks {
                let b = ArmBundle {
                    name: cname,
                    data,
                    build_ms: 0.0,
                };
                // Fill output with poison byte before each test to catch missed writes.
                out.clear();
                out.resize(n + INLINE32, 0xA5);
                b.consume_one(0, &mut out);
                assert_eq!(
                    out, expected,
                    "synthetic mismatch on case={} mask={} consumer={}",
                    name, mname, cname
                );
                checked += 1;
            }
        }
    }
    eprintln!("synthetic exactness: {}/{} PASS", checked, checked);
}

// ---------------------------------------------------------------------------
// Corpus loading, cache flush, and interleaved timing
// ---------------------------------------------------------------------------

struct BlockData {
    n: usize,
    orig_ptr: usize,
    geom: BlockGeom,
    expected: Vec<u8>,
}

fn load_heldout_wikidata(path: &str) -> Vec<BlockData> {
    let raw = std::fs::read(path).expect("read wikidata.bz2");
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut primary = Vec::new();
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
        if r * 64 >= n && r * 100 < n * 21 {
            let mut expected = Vec::with_capacity(n);
            build(&l_buf, &counts, &mut tv);
            walk(&tv, blk.orig_ptr, &mut expected);
            let geom = build_geom(&l_buf);
            primary.push(BlockData {
                n,
                orig_ptr: blk.orig_ptr as usize,
                geom,
                expected,
            });
        }
        syms = blk.syms;
    }
    assert_eq!(total_blocks, 431, "expected 431 total wikidata blocks");
    assert_eq!(primary.len(), 233, "expected 233 primary wikidata blocks");
    let heldout = primary.split_off(TRAIN_SPLIT_BLOCKS);
    assert_eq!(heldout.len(), 116, "expected 116 held-out wikidata blocks");
    let total_bytes: usize = heldout.iter().map(|b| b.n).sum();
    assert_eq!(total_bytes, 104_398_845, "held-out byte count mismatch");
    heldout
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
        black_box(&*out);
        let t0 = Instant::now();
        arm.consume_one(i, out);
        total_ns += t0.elapsed().as_nanos() as u64;
        black_box(&*out);
    }
    total_ns as f64 / 1e6
}

fn measure_cold_pass(arm: &ArmBundle, flush_buf: &mut [u8], out: &mut Vec<u8>) -> f64 {
    flush_caches(flush_buf);
    let t0 = Instant::now();
    for i in 0..arm.len() {
        arm.consume_one(i, out);
        black_box(&*out);
    }
    t0.elapsed().as_nanos() as f64 / 1e6
}

fn median_min_max(xs: &[f64]) -> (f64, f64, f64) {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let med = if v.len() % 2 == 1 {
        v[v.len() / 2]
    } else {
        0.5 * (v[v.len() / 2 - 1] + v[v.len() / 2])
    };
    (med, v[0], v[v.len() - 1])
}

fn read_loadavg() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .unwrap_or_else(|_| "unavailable".to_string())
        .trim()
        .to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage: kgram-4lane-consumer-bench <wikidata.bz2> [--repeats N] [--build-tag TAG] [--hist-only]"
        );
        std::process::exit(2);
    }
    let path = &args[1];
    let mut repeats = 7usize;
    let mut build_tag = "baseline".to_string();
    let mut hist_only = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--repeats" => {
                repeats = args[i + 1].parse().expect("repeats");
                i += 2;
            }
            "--build-tag" => {
                build_tag = args[i + 1].clone();
                i += 2;
            }
            "--hist-only" => {
                hist_only = true;
                i += 1;
            }
            other => {
                eprintln!("unknown arg: {}", other);
                std::process::exit(2);
            }
        }
    }

    eprintln!(
        "=== kgram-4lane-consumer-bench [build={}] repeats={} ===",
        build_tag, repeats
    );
    eprintln!("loadavg_start: {}", read_loadavg());
    run_synthetic_exactness();

    let t_load = Instant::now();
    let blocks = load_heldout_wikidata(path);
    eprintln!(
        "loaded {} held-out blocks (104,398,845 B) in {:.2} s",
        blocks.len(),
        t_load.elapsed().as_secs_f64()
    );

    // Build the 4 anchor mask families once (timing each mask family).
    let t_open = Instant::now();
    let masks_open: Vec<Vec<bool>> = blocks
        .iter()
        .map(|b| build_l_le_16_mask(&b.geom, b.n, b.orig_ptr))
        .collect();
    let open_mask_ms = t_open.elapsed().as_secs_f64() * 1e3;

    let t_f1b = Instant::now();
    let masks_f1b: Vec<Vec<bool>> = blocks
        .iter()
        .map(|b| build_repair_mask(&b.geom, b.n, b.orig_ptr, 2, 0))
        .collect();
    let f1b_mask_ms = t_f1b.elapsed().as_secs_f64() * 1e3;

    let t_3g = Instant::now();
    let masks_3g: Vec<Vec<bool>> = blocks
        .iter()
        .map(|b| build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr))
        .collect();
    let g3_mask_ms = t_3g.elapsed().as_secs_f64() * 1e3;

    let t_2g = Instant::now();
    let masks_2g: Vec<Vec<bool>> = blocks
        .iter()
        .map(|b| build_interval_mask(b.geom.top1_2gram, b.n, b.orig_ptr))
        .collect();
    let g2_mask_ms = t_2g.elapsed().as_secs_f64() * 1e3;

    // Emit Q1 structural word-length histogram to stderr (prefixed HIST\t).
    eprintln!("HIST\tfamily\tvisits\tdistinct\tmean_len\tvis_1_pct\tvis_2_16_pct\tvis_17_32_pct\tvis_33_64_pct\tvis_gt64_pct\tvis_gt16_pct\tvis_gt32_pct\tH_gt16_bits\tH_gt32_bits\tu1_vis_pct\tu1_B");
    for (fname, ms) in [
        ("ctrl_open", &masks_open),
        ("ref_f1b", &masks_f1b),
        ("top_2gram", &masks_2g),
        ("top_3gram", &masks_3g),
    ] {
        let h = collect_hist(&blocks, ms);
        let vf = h.visits as f64;
        let p16 = (h.vis_17_32 + h.vis_33_64 + h.vis_gt64) as f64 / vf;
        let p32 = (h.vis_33_64 + h.vis_gt64) as f64 / vf;
        eprintln!(
            "HIST\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.2}\t{}",
            fname,
            h.visits,
            h.distinct_words,
            h.total_bytes as f64 / vf,
            100.0 * h.vis_1 as f64 / vf,
            100.0 * h.vis_2_16 as f64 / vf,
            100.0 * h.vis_17_32 as f64 / vf,
            100.0 * h.vis_33_64 as f64 / vf,
            100.0 * h.vis_gt64 as f64 / vf,
            100.0 * p16,
            100.0 * p32,
            bin_entropy(p16),
            bin_entropy(p32),
            100.0 * h.u1_visits as f64 / vf,
            h.u1_bytes,
        );
    }
    if hist_only {
        return;
    }

    // Build all 25 frozen arms.
    let mut arms: Vec<ArmBundle> = Vec::with_capacity(25);

    let build_inl16 = |masks: &[Vec<bool>], mode: LaneMode, pad: bool| -> (Vec<Inline16Map>, f64) {
        let t = Instant::now();
        let v = blocks
            .iter()
            .zip(masks.iter())
            .map(|(b, m)| Inline16Map::from_mask(&b.geom, b.n, b.orig_ptr, m, mode, pad))
            .collect();
        (v, t.elapsed().as_secs_f64() * 1e3)
    };
    let build_inl32 = |masks: &[Vec<bool>], mode: LaneMode| -> (Vec<Inline32Map>, f64) {
        let t = Instant::now();
        let v = blocks
            .iter()
            .zip(masks.iter())
            .map(|(b, m)| Inline32Map::from_mask(&b.geom, b.n, b.orig_ptr, m, mode))
            .collect();
        (v, t.elapsed().as_secs_f64() * 1e3)
    };
    let build_flat = |masks: &[Vec<bool>], mode: LaneMode| -> (Vec<FlatSpanMap>, f64) {
        let t = Instant::now();
        let v = blocks
            .iter()
            .zip(masks.iter())
            .map(|(b, m)| FlatSpanMap::from_mask(&b.geom, b.n, b.orig_ptr, m, mode))
            .collect();
        (v, t.elapsed().as_secs_f64() * 1e3)
    };
    let build_direct64 = |masks: &[Vec<bool>], mode: LaneMode| -> (Vec<DirectSpan64Map>, f64) {
        let t = Instant::now();
        let v = blocks
            .iter()
            .zip(masks.iter())
            .map(|(b, m)| DirectSpan64Map::from_mask(&b.geom, b.n, b.orig_ptr, m, mode))
            .collect();
        (v, t.elapsed().as_secs_f64() * 1e3)
    };

    // 1. ctrl_open_fwd_4lane
    let (v, ms) = build_inl16(&masks_open, LaneMode::Orig4, false);
    arms.push(ArmBundle {
        name: "ctrl_open_fwd_4lane",
        data: ArmData::Inl16Orig4(v),
        build_ms: open_mask_ms + ms,
    });

    // 2-5. RePair F1b / F4a
    let (v, ms) = build_inl16(&masks_f1b, LaneMode::One, false);
    arms.push(ArmBundle {
        name: "ref_f1b_orig_1lane",
        data: ArmData::Inl16Orig1(v),
        build_ms: f1b_mask_ms + ms,
    });
    let (v, ms) = build_inl16(&masks_f1b, LaneMode::Orig4, false);
    arms.push(ArmBundle {
        name: "ref_f4a_orig_4lane",
        data: ArmData::Inl16Orig4(v),
        build_ms: f1b_mask_ms + ms,
    });
    let (v, ms) = build_inl16(&masks_f1b, LaneMode::Chunk4, true);
    arms.push(ArmBundle {
        name: "ref_f4a_chunk16_4lane",
        data: ArmData::Inl16Chunk4(v),
        build_ms: f1b_mask_ms + ms,
    });
    let (v, ms) = build_direct64(&masks_f1b, LaneMode::Chunk4);
    arms.push(ArmBundle {
        name: "ref_f4a_direct64_4lane",
        data: ArmData::Direct64_4(v),
        build_ms: f1b_mask_ms + ms,
    });

    // 6-19. top_3gram
    let (v, ms) = build_inl16(&masks_3g, LaneMode::One, false);
    arms.push(ArmBundle {
        name: "top_3gram_orig_1lane",
        data: ArmData::Inl16Orig1(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_inl16(&masks_3g, LaneMode::Orig4, false);
    arms.push(ArmBundle {
        name: "top_3gram_orig_4lane",
        data: ArmData::Inl16Orig4(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_inl16(&masks_3g, LaneMode::One, true);
    arms.push(ArmBundle {
        name: "top_3gram_chunk16_1lane",
        data: ArmData::Inl16Chunk1(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_inl16(&masks_3g, LaneMode::Chunk2, true);
    arms.push(ArmBundle {
        name: "top_3gram_chunk16_2lane",
        data: ArmData::Inl16Chunk2(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_inl16(&masks_3g, LaneMode::Chunk4, true);
    arms.push(ArmBundle {
        name: "top_3gram_chunk16_4lane",
        data: ArmData::Inl16Chunk4(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_inl32(&masks_3g, LaneMode::One);
    arms.push(ArmBundle {
        name: "top_3gram_inline32_1lane",
        data: ArmData::Inl32Chunk1(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_inl32(&masks_3g, LaneMode::Chunk2);
    arms.push(ArmBundle {
        name: "top_3gram_inline32_2lane",
        data: ArmData::Inl32Chunk2(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_inl32(&masks_3g, LaneMode::Chunk4);
    arms.push(ArmBundle {
        name: "top_3gram_inline32_4lane",
        data: ArmData::Inl32Chunk4(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_flat(&masks_3g, LaneMode::One);
    arms.push(ArmBundle {
        name: "top_3gram_flat_1lane",
        data: ArmData::Flat1(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_flat(&masks_3g, LaneMode::Chunk2);
    arms.push(ArmBundle {
        name: "top_3gram_flat_2lane",
        data: ArmData::Flat2(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_flat(&masks_3g, LaneMode::Chunk4);
    arms.push(ArmBundle {
        name: "top_3gram_flat_4lane",
        data: ArmData::Flat4(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_direct64(&masks_3g, LaneMode::One);
    arms.push(ArmBundle {
        name: "top_3gram_direct64_1lane",
        data: ArmData::Direct64_1(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_direct64(&masks_3g, LaneMode::Chunk2);
    arms.push(ArmBundle {
        name: "top_3gram_direct64_2lane",
        data: ArmData::Direct64_2(v),
        build_ms: g3_mask_ms + ms,
    });
    let (v, ms) = build_direct64(&masks_3g, LaneMode::Chunk4);
    arms.push(ArmBundle {
        name: "top_3gram_direct64_4lane",
        data: ArmData::Direct64_4(v),
        build_ms: g3_mask_ms + ms,
    });

    // 20-25. top_2gram
    let (v, ms) = build_inl16(&masks_2g, LaneMode::One, false);
    arms.push(ArmBundle {
        name: "top_2gram_orig_1lane",
        data: ArmData::Inl16Orig1(v),
        build_ms: g2_mask_ms + ms,
    });
    let (v, ms) = build_inl16(&masks_2g, LaneMode::Orig4, false);
    arms.push(ArmBundle {
        name: "top_2gram_orig_4lane",
        data: ArmData::Inl16Orig4(v),
        build_ms: g2_mask_ms + ms,
    });
    let (v, ms) = build_inl16(&masks_2g, LaneMode::Chunk4, true);
    arms.push(ArmBundle {
        name: "top_2gram_chunk16_4lane",
        data: ArmData::Inl16Chunk4(v),
        build_ms: g2_mask_ms + ms,
    });
    let (v, ms) = build_inl32(&masks_2g, LaneMode::Chunk4);
    arms.push(ArmBundle {
        name: "top_2gram_inline32_4lane",
        data: ArmData::Inl32Chunk4(v),
        build_ms: g2_mask_ms + ms,
    });
    let (v, ms) = build_flat(&masks_2g, LaneMode::Chunk4);
    arms.push(ArmBundle {
        name: "top_2gram_flat_4lane",
        data: ArmData::Flat4(v),
        build_ms: g2_mask_ms + ms,
    });
    let (v, ms) = build_direct64(&masks_2g, LaneMode::Chunk4);
    arms.push(ArmBundle {
        name: "top_2gram_direct64_4lane",
        data: ArmData::Direct64_4(v),
        build_ms: g2_mask_ms + ms,
    });
    assert_eq!(arms.len(), 25);

    // Exactness check across all 25 arms x 116 held-out blocks BEFORE timing.
    let mut out = Vec::with_capacity(900_000 + INLINE32);
    let mut exact_checks = 0usize;
    for arm in &arms {
        for (bi, blk) in blocks.iter().enumerate() {
            arm.consume_one(bi, &mut out);
            assert_eq!(
                out.as_slice(),
                blk.expected.as_slice(),
                "held-out exactness mismatch on arm {} block {}",
                arm.name,
                bi
            );
            exact_checks += 1;
        }
    }
    eprintln!(
        "held-out exactness: {}/{} PASS ({} arms x {} blocks)",
        exact_checks,
        exact_checks,
        arms.len(),
        blocks.len()
    );

    // Interleaved order-reversed warm & cold timing passes.
    let n_arms = arms.len();
    let mut warm_times: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); n_arms];
    let mut cold_times: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); n_arms];
    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];

    for r in 0..repeats {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..n_arms).collect()
        } else {
            (0..n_arms).rev().collect()
        };
        for &ai in &order {
            let wm = measure_warm_pass(&arms[ai], &mut out);
            warm_times[ai].push(wm);
        }
        for &ai in &order {
            let cm = measure_cold_pass(&arms[ai], &mut flush_buf, &mut out);
            cold_times[ai].push(cm);
        }
        eprintln!(
            "repeat {}/{} done (loadavg: {})",
            r + 1,
            repeats,
            read_loadavg()
        );
    }

    eprintln!("loadavg_end: {}", read_loadavg());

    let (ctrl4_warm_med, ctrl4_warm_min, ctrl4_warm_max) = median_min_max(&warm_times[0]);
    let (ctrl4_cold_med, ctrl4_cold_min, ctrl4_cold_max) = median_min_max(&cold_times[0]);
    let (f4a_warm_med, _, _) = median_min_max(&warm_times[2]);
    let (f4a_cold_med, _, _) = median_min_max(&cold_times[2]);
    let (g3_1l_warm_med, _, _) = median_min_max(&warm_times[5]);
    let (g3_1l_cold_med, _, _) = median_min_max(&cold_times[5]);

    let warm_spread = ctrl4_warm_max / ctrl4_warm_min;
    let cold_spread = ctrl4_cold_max / ctrl4_cold_min;
    eprintln!(
        "validity ctrl_open_fwd_4lane: warm spread={:.3}x ({:.2}..{:.2} ms), cold spread={:.3}x ({:.2}..{:.2} ms)",
        warm_spread, ctrl4_warm_min, ctrl4_warm_max, cold_spread, ctrl4_cold_min, ctrl4_cold_max
    );

    println!(
        "build\tarm\tvisits\twide_blks\tstruct_B\tdict_B\tpayload_B\ttotal_B\tbuild_ms\twarm_med_ms\twarm_min_ms\twarm_max_ms\tcold_med_ms\tcold_min_ms\tcold_max_ms\twarm_vs_ctrl4\tcold_vs_ctrl4\twarm_vs_f4a\tcold_vs_f4a\twarm_vs_3g1l\tcold_vs_3g1l"
    );

    for (ai, arm) in arms.iter().enumerate() {
        let st = collect_stats(arm);
        let (wm, wmin, wmax) = median_min_max(&warm_times[ai]);
        let (cm, cmin, cmax) = median_min_max(&cold_times[ai]);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
            build_tag,
            arm.name,
            st.visits,
            st.wide_blks,
            st.struct_bytes,
            st.dict_bytes,
            st.payload_bytes,
            st.total_bytes,
            arm.build_ms,
            wm,
            wmin,
            wmax,
            cm,
            cmin,
            cmax,
            wm / ctrl4_warm_med,
            cm / ctrl4_cold_med,
            wm / f4a_warm_med,
            cm / f4a_cold_med,
            wm / g3_1l_warm_med,
            cm / g3_1l_cold_med,
        );
    }
}
