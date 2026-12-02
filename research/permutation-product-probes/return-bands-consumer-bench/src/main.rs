//! Matched prebuilt consumer benchmark for sparse k-gram BWT intervals,
//! d-balanced labelled return bands (original vs rank coordinates), and
//! RePair references (F1a/F1b/F4a) on held-out Wikidata blocks.
//!
//! Frozen registration: registration.md beside this crate (commit 62c5a350).
//! Standalone probe: `#![forbid(unsafe_code)]`, zero edits to `src/`.
//!
//! Usage:
//!   return-bands-consumer-bench <wikidata.bz2> [--repeats 7] [--build-tag baseline|native]

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
use std::hint::black_box;
use std::ops::Bound::Excluded;
use std::time::Instant;

const INLINE: usize = 16;
const LONG: u8 = u8::MAX;
const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;

// ---------------------------------------------------------------------------
// Block geometry and anchor-set builders (matching return-bands-sparse-limits)
// ---------------------------------------------------------------------------

struct BlockGeom {
    fl: Vec<u32>,
    f_byte: Vec<u8>,
    l_runs: Vec<(usize, usize)>,
    top1_bucket: (usize, usize),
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
    let mut top1_c = 0usize;
    let mut top1_cnt = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        if counts[c] > top1_cnt {
            top1_cnt = counts[c];
            top1_c = c;
        }
        acc += counts[c];
    }
    let top1_bucket = (starts[top1_c], starts[top1_c] + counts[top1_c]);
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
        top1_bucket,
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

/// Exact RePair phrase contraction over `l_le_16` anchors (matching return-bands-sparse-limits).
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
// Shared word dictionary (exact match to ideal_permutation_structures.rs)
// ---------------------------------------------------------------------------

struct WordDict {
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
    payload_bytes: usize,
    distinct_multibyte: usize,
}

impl WordDict {
    fn new() -> Self {
        let mut inline16 = Vec::with_capacity(256);
        for c in 0..=255u8 {
            let mut slot = [0u8; INLINE];
            slot[0] = c;
            inline16.push(slot);
        }
        let lens = vec![1u8; 256];
        Self {
            inline16,
            lens,
            spelling: Vec::new(),
            payload_bytes: 0,
            distinct_multibyte: 0,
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
        if word.len() <= INLINE {
            let mut slot = [0u8; INLINE];
            slot[..word.len()].copy_from_slice(word);
            self.inline16.push(slot);
            self.lens.push(word.len() as u8);
        } else {
            let start = self.spelling.len() as u32;
            self.spelling.extend_from_slice(word);
            let end = self.spelling.len() as u32;
            let mut slot = [0u8; INLINE];
            slot[..4].copy_from_slice(&start.to_le_bytes());
            slot[4..8].copy_from_slice(&end.to_le_bytes());
            self.inline16.push(slot);
            self.lens.push(LONG);
        }
        self.payload_bytes += word.len();
        self.distinct_multibyte += 1;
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
        self.inline16.len() * INLINE + self.lens.len() + self.spelling.len()
    }
}

#[inline(always)]
fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
    let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
    &spelling[start..end]
}

#[inline(always)]
fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn emit_word_bounded(
    code: usize,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    at: &mut usize,
    end: usize,
    out: &mut [u8],
) {
    let len = lens[code];
    if len != LONG && *at + INLINE <= end {
        out[*at..*at + INLINE].copy_from_slice(&inline16[code]);
        *at += usize::from(len);
    } else {
        let word = if len == LONG {
            long_word(&inline16[code], spelling)
        } else {
            &inline16[code][..usize::from(len)]
        };
        let take = word.len().min(end - *at);
        out[*at..*at + take].copy_from_slice(&word[..take]);
        *at += take;
    }
}

// ---------------------------------------------------------------------------
// 1. Direct row-indexed edge return map (DictReturnMap) + 1-lane & 4-lane
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Lane4 {
    starts: [u32; 4],
    byte_offs: [usize; 4],
    ends: [usize; 4],
    steps: [usize; 4],
}

struct DictReturnMap {
    n: usize,
    mark: u32,
    bits: u32,
    edges: Vec<u32>,
    extra: Vec<u32>,
    dict: WordDict,
    lanes: Option<Lane4>,
    visits: u64,
    lit_visits: u64,
    u1_bytes: u64,
    u1_visits: u64,
}

impl DictReturnMap {
    fn from_mask(
        geom: &BlockGeom,
        n: usize,
        orig_ptr: usize,
        mask: &[bool],
        with_lanes: bool,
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
        let mut dict = WordDict::new();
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

        // Compute cycle visit stats and optional 4-lane split.
        let mask_bits = (1u32 << bits) - 1;
        let mut cycle_verts = Vec::with_capacity(m);
        let mut cycle_offs = Vec::with_capacity(m);
        let mut freq = vec![0u32; dict.inline16.len()];
        let mut j = mark;
        let mut at = 0usize;
        let mut lit_visits = 0u64;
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
            if wl == 1 {
                lit_visits += 1;
            }
            freq[code] += 1;
            at += wl;
            j = edge & mask_bits;
            if j == mark || at >= n {
                break;
            }
        }
        let visits = cycle_verts.len() as u64;
        let mut u1_bytes = 0u64;
        let mut u1_visits = 0u64;
        for (code, &cnt) in freq.iter().enumerate().skip(256) {
            if cnt == 1 {
                u1_visits += 1;
                u1_bytes += dict.word_len(code) as u64;
            }
        }

        let lanes = if with_lanes && j == mark && at == n && cycle_verts.len() >= 64 {
            let total_steps = cycle_verts.len();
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
            let ends = [byte_offs[1], byte_offs[2], byte_offs[3], n + INLINE];
            let steps = [s1, s2 - s1, s3 - s2, total_steps - s3];
            Some(Lane4 {
                starts,
                byte_offs,
                ends,
                steps,
            })
        } else {
            None
        };

        Self {
            n,
            mark,
            bits,
            edges,
            extra,
            dict,
            lanes,
            visits,
            lit_visits,
            u1_bytes,
            u1_visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges.len() * 4
            + self.extra.len() * 4
            + if self.lanes.is_some() {
                std::mem::size_of::<Lane4>()
            } else {
                0
            }
    }

    fn total_bytes(&self) -> usize {
        self.struct_bytes() + self.dict.total_bytes()
    }
}

#[inline(never)]
fn consume_dict_fwd(rep: &DictReturnMap, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE, 0);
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
        emit_word_bounded(code, inline16, lens, spelling, &mut at, n + INLINE, out);
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
fn consume_dict_4lane(rep: &DictReturnMap, out: &mut Vec<u8>) {
    let Some(l4) = rep.lanes else {
        consume_dict_fwd(rep, out);
        return;
    };
    let n = rep.n;
    out.resize(n + INLINE, 0);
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

        emit_word_bounded(c0, inline16, lens, spelling, &mut a0, e0, out);
        emit_word_bounded(c1, inline16, lens, spelling, &mut a1, e1, out);
        emit_word_bounded(c2, inline16, lens, spelling, &mut a2, e2, out);
        emit_word_bounded(c3, inline16, lens, spelling, &mut a3, e3, out);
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
            emit_word_bounded(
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
// 2. d-balanced return bands (original and rank coordinates) + 1-lane & 4-lane
// ---------------------------------------------------------------------------

#[derive(Copy, Clone)]
struct RawBand {
    lo: u32,
    width: u32,
    shift: i32,
    word_code: u32,
}

#[derive(Copy, Clone)]
#[repr(C)]
struct BandBody {
    shift: i32,
    dst_band: u32,
    word_code: u32,
}

#[derive(Clone, Copy)]
struct BandLane4 {
    starts_x: [u32; 4],
    starts_b: [u32; 4],
    byte_offs: [usize; 4],
    ends: [usize; 4],
    steps: [usize; 4],
}

#[derive(Copy, Clone)]
#[repr(C)]
struct Component {
    lo: u32,
    hi: u32,
    start_rank: u32,
}

fn build_base_bands_with_dict(
    geom: &BlockGeom,
    n: usize,
    mask: &[bool],
) -> (Vec<RawBand>, WordDict, usize, Vec<Component>) {
    let mut comps = Vec::new();
    let mut rank_acc = 0u32;
    let mut i = 0usize;
    while i < n {
        if mask[i] {
            let lo = i;
            while i < n && mask[i] {
                i += 1;
            }
            comps.push(Component {
                lo: lo as u32,
                hi: i as u32,
                start_rank: rank_acc,
            });
            rank_acc += (i - lo) as u32;
        } else {
            i += 1;
        }
    }
    let m = rank_acc as usize;

    let mut dict = WordDict::new();
    let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut bands: Vec<RawBand> = Vec::new();
    let mut tmp = Vec::new();
    let mut prev: Option<usize> = None;

    for x in 0..n {
        if !mask[x] {
            continue;
        }
        tmp.clear();
        let mut y = x;
        loop {
            tmp.push(geom.f_byte[y]);
            y = geom.fl[y] as usize;
            if mask[y] {
                break;
            }
        }
        let code = dict.intern(&tmp, &mut word_map);
        let sx = (y as i64 - x as i64) as i32;
        let joins = if let (Some(p), Some(last)) = (prev, bands.last()) {
            p + 1 == x && last.shift == sx && last.word_code == code
        } else {
            false
        };
        if joins {
            bands.last_mut().unwrap().width += 1;
        } else {
            bands.push(RawBand {
                lo: x as u32,
                width: 1,
                shift: sx,
                word_code: code,
            });
        }
        prev = Some(x);
    }
    (bands, dict, m, comps)
}

fn compress_bands_to_rank(orig: &[RawBand], comps: &[Component]) -> Vec<RawBand> {
    let rank_of = |x: u32| -> u32 {
        let ci = comps.partition_point(|c| c.lo <= x) - 1;
        debug_assert!(x >= comps[ci].lo && x < comps[ci].hi);
        comps[ci].start_rank + (x - comps[ci].lo)
    };
    let mut rank_bands: Vec<RawBand> = Vec::with_capacity(orig.len());
    for b in orig {
        let lo_r = rank_of(b.lo);
        let img_lo = (b.lo as i64 + b.shift as i64) as u32;
        let img_r = rank_of(img_lo);
        let shift_r = (img_r as i64 - lo_r as i64) as i32;
        if let Some(last) = rank_bands.last_mut() {
            if last.lo + last.width == lo_r
                && last.shift == shift_r
                && last.word_code == b.word_code
            {
                last.width += b.width;
                continue;
            }
        }
        rank_bands.push(RawBand {
            lo: lo_r,
            width: b.width,
            shift: shift_r,
            word_code: b.word_code,
        });
    }
    rank_bands
}

#[derive(Copy, Clone)]
struct OutBand {
    in_lo: u32,
    width: u32,
    shift: i32,
    word_code: u32,
}

fn d_balance_raw(base: &[RawBand], d: usize) -> Vec<RawBand> {
    let thresh = 2 * d + 1;
    let mut in_starts: BTreeSet<u32> = BTreeSet::new();
    let mut out_map: BTreeMap<u32, OutBand> = BTreeMap::new();
    for b in base {
        assert!(in_starts.insert(b.lo));
        let out_lo = (b.lo as i64 + b.shift as i64) as u32;
        assert!(out_map
            .insert(
                out_lo,
                OutBand {
                    in_lo: b.lo,
                    width: b.width,
                    shift: b.shift,
                    word_code: b.word_code,
                },
            )
            .is_none());
    }

    let mut worklist: VecDeque<u32> = VecDeque::new();
    let mut in_queue: HashSet<u32> = HashSet::new();
    for (&out_lo, ob) in &out_map {
        let out_hi = out_lo + ob.width;
        if in_starts
            .range((Excluded(out_lo), Excluded(out_hi)))
            .take(thresh)
            .count()
            >= thresh
        {
            worklist.push_back(out_lo);
            in_queue.insert(out_lo);
        }
    }

    let mut buf: Vec<u32> = Vec::with_capacity(thresh);
    while let Some(out_lo) = worklist.pop_front() {
        in_queue.remove(&out_lo);
        let Some(&ob) = out_map.get(&out_lo) else {
            continue;
        };
        let out_hi = out_lo + ob.width;
        buf.clear();
        buf.extend(
            in_starts
                .range((Excluded(out_lo), Excluded(out_hi)))
                .take(thresh)
                .copied(),
        );
        if buf.len() < thresh {
            continue;
        }
        let q_split = buf[d];
        let len_left = q_split - out_lo;
        let len_right = ob.width - len_left;
        let p_split = ob.in_lo + len_left;

        out_map.insert(
            out_lo,
            OutBand {
                in_lo: ob.in_lo,
                width: len_left,
                shift: ob.shift,
                word_code: ob.word_code,
            },
        );
        assert!(out_map
            .insert(
                q_split,
                OutBand {
                    in_lo: p_split,
                    width: len_right,
                    shift: ob.shift,
                    word_code: ob.word_code,
                },
            )
            .is_none());
        assert!(in_starts.insert(p_split));

        if in_starts
            .range((Excluded(q_split), Excluded(q_split + len_right)))
            .take(thresh)
            .count()
            >= thresh
            && in_queue.insert(q_split)
        {
            worklist.push_back(q_split);
        }
        if let Some((&m_lo, &m_ob)) = out_map.range(..=p_split).next_back() {
            if m_lo < p_split
                && p_split < m_lo + m_ob.width
                && in_starts
                    .range((Excluded(m_lo), Excluded(m_lo + m_ob.width)))
                    .take(thresh)
                    .count()
                    >= thresh
                && in_queue.insert(m_lo)
            {
                worklist.push_back(m_lo);
            }
        }
    }

    let mut final_bands: Vec<RawBand> = out_map
        .values()
        .map(|ob| RawBand {
            lo: ob.in_lo,
            width: ob.width,
            shift: ob.shift,
            word_code: ob.word_code,
        })
        .collect();
    final_bands.sort_unstable_by_key(|b| b.lo);
    final_bands
}

struct BandReturnMap {
    n: usize,
    m: usize,
    start_x: u32,
    band_lo: Vec<u32>,
    band_body: Vec<BandBody>,
    comps: Vec<Component>, // non-empty iff rank-coordinate mode
    dict: WordDict,
    lanes: Option<BandLane4>,
    base_bands_count: usize,
    visits: u64,
    lit_visits: u64,
    ff_steps: u64,
    ff_max: u64,
    u1_bytes: u64,
    u1_visits: u64,
}

impl BandReturnMap {
    fn build_from_mask(
        geom: &BlockGeom,
        n: usize,
        orig_ptr: usize,
        mask: &[bool],
        d: usize,
        rank_mode: bool,
        with_lanes: bool,
    ) -> Self {
        let (orig_base, dict, m, comps) = build_base_bands_with_dict(geom, n, mask);
        let base_bands = if rank_mode {
            let rb = compress_bands_to_rank(&orig_base, &comps);
            let a = comps.len();
            assert!(
                orig_base.len() <= rb.len() + 2 * (a.saturating_sub(1)),
                "sparse-labelled-coordinates bound violated: B_orig={} > B_rank={} + 2({})",
                orig_base.len(),
                rb.len(),
                a.saturating_sub(1)
            );
            rb
        } else {
            orig_base
        };
        let base_bands_count = base_bands.len();
        let balanced = d_balance_raw(&base_bands, d);
        let nb = balanced.len();
        let mut band_lo = Vec::with_capacity(nb + 1);
        for b in &balanced {
            band_lo.push(b.lo);
        }
        band_lo.push(u32::MAX);

        let mut band_body = Vec::with_capacity(nb);
        for b in &balanced {
            let dst_lo = (b.lo as i64 + b.shift as i64) as u32;
            let dst_b = band_lo[..nb].partition_point(|&s| s <= dst_lo) - 1;
            band_body.push(BandBody {
                shift: b.shift,
                dst_band: dst_b as u32,
                word_code: b.word_code,
            });
        }

        let start_coord = if rank_mode {
            let x = orig_ptr as u32;
            let ci = comps.partition_point(|c| c.lo <= x) - 1;
            comps[ci].start_rank + (x - comps[ci].lo)
        } else {
            orig_ptr as u32
        };

        // Trace cycle to verify ff_max <= 2d, count visits/u1, and build optional 4 lanes.
        let mut cycle_x = Vec::with_capacity(m);
        let mut cycle_b = Vec::with_capacity(m);
        let mut cycle_offs = Vec::with_capacity(m);
        let mut freq = vec![0u32; dict.inline16.len()];
        let mut x = start_coord;
        let mut b_idx = band_lo[..nb].partition_point(|&s| s <= x) - 1;
        let mut at = 0usize;
        let mut lit_visits = 0u64;
        let mut ff_steps = 0u64;
        let mut ff_max = 0u64;
        for _ in 0..m {
            cycle_x.push(x);
            cycle_b.push(b_idx as u32);
            cycle_offs.push(at);
            let b = band_body[b_idx];
            let code = b.word_code as usize;
            let wl = dict.word_len(code);
            if wl == 1 {
                lit_visits += 1;
            }
            freq[code] += 1;
            at += wl;
            let next_x = x.wrapping_add(b.shift as u32);
            let mut nb_idx = b.dst_band as usize;
            let mut ff = 0u64;
            while band_lo[nb_idx + 1] <= next_x {
                nb_idx += 1;
                ff += 1;
            }
            ff_steps += ff;
            if ff > ff_max {
                ff_max = ff;
            }
            x = next_x;
            b_idx = nb_idx;
            if x == start_coord || at >= n {
                break;
            }
        }
        assert!(
            ff_max <= 2 * d as u64,
            "ff_max {} > 2d={} on band map",
            ff_max,
            2 * d
        );

        let visits = cycle_x.len() as u64;
        let mut u1_bytes = 0u64;
        let mut u1_visits = 0u64;
        for (code, &cnt) in freq.iter().enumerate().skip(256) {
            if cnt == 1 {
                u1_visits += 1;
                u1_bytes += dict.word_len(code) as u64;
            }
        }

        let lanes = if with_lanes && x == start_coord && at == n && cycle_x.len() >= 64 {
            let total_steps = cycle_x.len();
            let s1 = total_steps / 4;
            let s2 = total_steps / 2;
            let s3 = (3 * total_steps) / 4;
            let starts_x = [cycle_x[0], cycle_x[s1], cycle_x[s2], cycle_x[s3]];
            let starts_b = [cycle_b[0], cycle_b[s1], cycle_b[s2], cycle_b[s3]];
            let byte_offs = [
                cycle_offs[0],
                cycle_offs[s1],
                cycle_offs[s2],
                cycle_offs[s3],
            ];
            let ends = [byte_offs[1], byte_offs[2], byte_offs[3], n + INLINE];
            let steps = [s1, s2 - s1, s3 - s2, total_steps - s3];
            Some(BandLane4 {
                starts_x,
                starts_b,
                byte_offs,
                ends,
                steps,
            })
        } else {
            None
        };

        Self {
            n,
            m,
            start_x: orig_ptr as u32,
            band_lo,
            band_body,
            comps: if rank_mode { comps } else { Vec::new() },
            dict,
            lanes,
            base_bands_count,
            visits,
            lit_visits,
            ff_steps,
            ff_max,
            u1_bytes,
            u1_visits,
        }
    }

    fn struct_bytes(&self) -> usize {
        self.band_lo.len() * 4
            + self.band_body.len() * std::mem::size_of::<BandBody>()
            + self.comps.len() * std::mem::size_of::<Component>()
            + if self.lanes.is_some() {
                std::mem::size_of::<BandLane4>()
            } else {
                0
            }
    }

    fn total_bytes(&self) -> usize {
        self.struct_bytes() + self.dict.total_bytes()
    }
}

#[inline(never)]
fn consume_band_fwd(rep: &BandReturnMap, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE, 0);
    let nb = rep.band_body.len();
    let band_lo = &rep.band_lo;
    let band_body = &rep.band_body;
    let inline16 = &rep.dict.inline16;
    let lens = &rep.dict.lens;
    let spelling = &rep.dict.spelling;

    let start_coord = if rep.comps.is_empty() {
        rep.start_x
    } else {
        let sx = rep.start_x;
        let ci = rep.comps.partition_point(|c| c.lo <= sx) - 1;
        rep.comps[ci].start_rank + (sx - rep.comps[ci].lo)
    };

    let mut x = start_coord;
    let mut b_idx = band_lo[..nb].partition_point(|&s| s <= x) - 1;
    let mut at = 0usize;

    for _ in 0..rep.m {
        let b = band_body[b_idx];
        let code = b.word_code as usize;
        emit_word_bounded(code, inline16, lens, spelling, &mut at, n + INLINE, out);
        let next_x = x.wrapping_add(b.shift as u32);
        let mut nb_idx = b.dst_band as usize;
        while band_lo[nb_idx + 1] <= next_x {
            nb_idx += 1;
        }
        x = next_x;
        b_idx = nb_idx;
        if x == start_coord || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
fn consume_band_4lane(rep: &BandReturnMap, out: &mut Vec<u8>) {
    let Some(l4) = rep.lanes else {
        consume_band_fwd(rep, out);
        return;
    };
    let n = rep.n;
    out.resize(n + INLINE, 0);
    let band_lo = &rep.band_lo;
    let band_body = &rep.band_body;
    let inline16 = &rep.dict.inline16;
    let lens = &rep.dict.lens;
    let spelling = &rep.dict.spelling;

    let (mut x0, mut x1, mut x2, mut x3) = (
        l4.starts_x[0],
        l4.starts_x[1],
        l4.starts_x[2],
        l4.starts_x[3],
    );
    let (mut b0, mut b1, mut b2, mut b3) = (
        l4.starts_b[0] as usize,
        l4.starts_b[1] as usize,
        l4.starts_b[2] as usize,
        l4.starts_b[3] as usize,
    );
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
        let bd0 = band_body[b0];
        let bd1 = band_body[b1];
        let bd2 = band_body[b2];
        let bd3 = band_body[b3];

        let nx0 = x0.wrapping_add(bd0.shift as u32);
        let nx1 = x1.wrapping_add(bd1.shift as u32);
        let nx2 = x2.wrapping_add(bd2.shift as u32);
        let nx3 = x3.wrapping_add(bd3.shift as u32);

        let mut nb0 = bd0.dst_band as usize;
        let mut nb1 = bd1.dst_band as usize;
        let mut nb2 = bd2.dst_band as usize;
        let mut nb3 = bd3.dst_band as usize;

        while band_lo[nb0 + 1] <= nx0 {
            nb0 += 1;
        }
        while band_lo[nb1 + 1] <= nx1 {
            nb1 += 1;
        }
        while band_lo[nb2 + 1] <= nx2 {
            nb2 += 1;
        }
        while band_lo[nb3 + 1] <= nx3 {
            nb3 += 1;
        }

        x0 = nx0;
        x1 = nx1;
        x2 = nx2;
        x3 = nx3;
        b0 = nb0;
        b1 = nb1;
        b2 = nb2;
        b3 = nb3;

        emit_word_bounded(
            bd0.word_code as usize,
            inline16,
            lens,
            spelling,
            &mut a0,
            e0,
            out,
        );
        emit_word_bounded(
            bd1.word_code as usize,
            inline16,
            lens,
            spelling,
            &mut a1,
            e1,
            out,
        );
        emit_word_bounded(
            bd2.word_code as usize,
            inline16,
            lens,
            spelling,
            &mut a2,
            e2,
            out,
        );
        emit_word_bounded(
            bd3.word_code as usize,
            inline16,
            lens,
            spelling,
            &mut a3,
            e3,
            out,
        );
    }

    let mut rem_x = [x0, x1, x2, x3];
    let mut rem_b = [b0, b1, b2, b3];
    let mut rem_a = [a0, a1, a2, a3];
    for lane in 0..4 {
        for _ in min_steps..l4.steps[lane] {
            let bd = band_body[rem_b[lane]];
            let nx = rem_x[lane].wrapping_add(bd.shift as u32);
            let mut nb_idx = bd.dst_band as usize;
            while band_lo[nb_idx + 1] <= nx {
                nb_idx += 1;
            }
            rem_x[lane] = nx;
            rem_b[lane] = nb_idx;
            emit_word_bounded(
                bd.word_code as usize,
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
// Arm abstraction & harness
// ---------------------------------------------------------------------------

enum ArmData {
    Dict1(Vec<DictReturnMap>),
    Dict4(Vec<DictReturnMap>),
    Band1(Vec<BandReturnMap>),
    Band4(Vec<BandReturnMap>),
}

struct ArmBundle {
    name: &'static str,
    data: ArmData,
    build_ms: f64,
}

impl ArmBundle {
    fn len(&self) -> usize {
        match &self.data {
            ArmData::Dict1(v) | ArmData::Dict4(v) => v.len(),
            ArmData::Band1(v) | ArmData::Band4(v) => v.len(),
        }
    }

    fn consume_one(&self, i: usize, out: &mut Vec<u8>) {
        match &self.data {
            ArmData::Dict1(v) => consume_dict_fwd(&v[i], out),
            ArmData::Dict4(v) => consume_dict_4lane(&v[i], out),
            ArmData::Band1(v) => consume_band_fwd(&v[i], out),
            ArmData::Band4(v) => consume_band_4lane(&v[i], out),
        }
    }
}

struct ArmStats {
    visits: u64,
    lit_visits: u64,
    bands_total: u64,
    base_bands_total: u64,
    comps_total: u64,
    wide_blocks: u64,
    struct_bytes: u64,
    dict_total_bytes: u64,
    dict_payload_bytes: u64,
    total_bytes: u64,
    u1_bytes: u64,
    u1_visits: u64,
    ff_steps: u64,
    ff_max: u64,
}

fn collect_stats(arm: &ArmBundle) -> ArmStats {
    let mut s = ArmStats {
        visits: 0,
        lit_visits: 0,
        bands_total: 0,
        base_bands_total: 0,
        comps_total: 0,
        wide_blocks: 0,
        struct_bytes: 0,
        dict_total_bytes: 0,
        dict_payload_bytes: 0,
        total_bytes: 0,
        u1_bytes: 0,
        u1_visits: 0,
        ff_steps: 0,
        ff_max: 0,
    };
    match &arm.data {
        ArmData::Dict1(v) | ArmData::Dict4(v) => {
            for r in v {
                s.visits += r.visits;
                s.lit_visits += r.lit_visits;
                if !r.extra.is_empty() {
                    s.wide_blocks += 1;
                }
                s.struct_bytes += r.struct_bytes() as u64;
                s.dict_total_bytes += r.dict.total_bytes() as u64;
                s.dict_payload_bytes += r.dict.payload_bytes as u64;
                s.total_bytes += r.total_bytes() as u64;
                s.u1_bytes += r.u1_bytes;
                s.u1_visits += r.u1_visits;
            }
        }
        ArmData::Band1(v) | ArmData::Band4(v) => {
            for r in v {
                s.visits += r.visits;
                s.lit_visits += r.lit_visits;
                s.bands_total += r.band_body.len() as u64;
                s.base_bands_total += r.base_bands_count as u64;
                s.comps_total += r.comps.len() as u64;
                s.struct_bytes += r.struct_bytes() as u64;
                s.dict_total_bytes += r.dict.total_bytes() as u64;
                s.dict_payload_bytes += r.dict.payload_bytes as u64;
                s.total_bytes += r.total_bytes() as u64;
                s.u1_bytes += r.u1_bytes;
                s.u1_visits += r.u1_visits;
                s.ff_steps += r.ff_steps;
                if r.ff_max > s.ff_max {
                    s.ff_max = r.ff_max;
                }
            }
        }
    }
    s
}

// ---------------------------------------------------------------------------
// Synthetic exactness test suite (run before any Wikidata timing)
// ---------------------------------------------------------------------------

fn bwt_encode_small(text: &[u8]) -> (Vec<u8>, usize) {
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
    for (i, &rot) in rots.iter().enumerate() {
        if rot == 0 {
            orig_ptr = i;
        }
        l.push(text[(rot + n - 1) % n]);
    }
    (l, orig_ptr)
}

fn run_synthetic_exactness() {
    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("n1", b"a".to_vec()),
        ("n2_ab", b"ab".to_vec()),
        ("n2_aa", b"aa".to_vec()),
        ("periodic_abac4", b"abac".repeat(4)),
        ("periodic_abac64", b"abac".repeat(64)),
        ("run_heavy", {
            let mut v = Vec::new();
            for b in *b"abcde" {
                v.extend(std::iter::repeat_n(b, 40));
            }
            v.push(b'z');
            v
        }),
        (
            "json_rep",
            br#"{"P31":"Q5","P31":"Q5","P31":"Q42","P21":"Q6581097","P31":"Q5"}"#.repeat(8),
        ),
        ("dense_lcg", {
            let mut x = 0x1234_5678u32;
            (0..2048)
                .map(|_| {
                    x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                    (x >> 24) as u8
                })
                .collect()
        }),
    ];

    let mut out = Vec::new();
    let mut checked = 0usize;
    for (name, text) in cases.drain(..) {
        let (l, orig_ptr) = bwt_encode_small(&text);
        let n = l.len();
        let geom = build_geom(&l);
        let mut counts = [0u32; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let mut expected = Vec::with_capacity(n);
        let mut tv = TVector::default();
        build(&l, &counts, &mut tv);
        walk(&tv, orig_ptr as u32, &mut expected);
        assert_eq!(expected, text, "bwt_encode_small sanity failed on {}", name);

        let masks: Vec<(&str, Vec<bool>)> = vec![
            ("l_le_16", build_l_le_16_mask(&geom, n, orig_ptr)),
            ("f1a", build_repair_mask(&geom, n, orig_ptr, 2, 16)),
            ("f1b", build_repair_mask(&geom, n, orig_ptr, 2, 0)),
            (
                "fbucket_top1",
                build_interval_mask(geom.top1_bucket, n, orig_ptr),
            ),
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
            let d1 = DictReturnMap::from_mask(&geom, n, orig_ptr, mask, false);
            consume_dict_fwd(&d1, &mut out);
            assert_eq!(out, expected, "dict1 mismatch on {} / {}", name, mname);
            checked += 1;

            let d4 = DictReturnMap::from_mask(&geom, n, orig_ptr, mask, true);
            consume_dict_4lane(&d4, &mut out);
            assert_eq!(out, expected, "dict4 mismatch on {} / {}", name, mname);
            checked += 1;

            let b1 = BandReturnMap::build_from_mask(&geom, n, orig_ptr, mask, 2, false, false);
            consume_band_fwd(&b1, &mut out);
            assert_eq!(out, expected, "band1 mismatch on {} / {}", name, mname);
            checked += 1;

            let b4 = BandReturnMap::build_from_mask(&geom, n, orig_ptr, mask, 2, false, true);
            consume_band_4lane(&b4, &mut out);
            assert_eq!(out, expected, "band4 mismatch on {} / {}", name, mname);
            checked += 1;

            let rb1 = BandReturnMap::build_from_mask(&geom, n, orig_ptr, mask, 2, true, false);
            consume_band_fwd(&rb1, &mut out);
            assert_eq!(out, expected, "rank_band1 mismatch on {} / {}", name, mname);
            checked += 1;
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
        // Primary population: 1/64 <= r/n < 0.21 (233 blocks on wikidata.bz2)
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
            "Usage: return-bands-consumer-bench <wikidata.bz2> [--repeats N] [--build-tag TAG]"
        );
        std::process::exit(2);
    }
    let path = &args[1];
    let mut repeats = 7usize;
    let mut build_tag = "baseline".to_string();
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
            other => {
                eprintln!("unknown arg: {}", other);
                std::process::exit(2);
            }
        }
    }

    eprintln!(
        "=== return-bands-consumer-bench [build={}] repeats={} ===",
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

    // Precompute masks once per family (timed per arm below so build_ms includes full offline build).
    let mut arms: Vec<ArmBundle> = Vec::new();

    // 1-2: Production Open (l_le_16) 1-lane & 4-lane
    {
        let t0 = Instant::now();
        let reps: Vec<DictReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_l_le_16_mask(&b.geom, b.n, b.orig_ptr);
                DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask, false)
            })
            .collect();
        arms.push(ArmBundle {
            name: "ctrl_open_fwd_1lane",
            data: ArmData::Dict1(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }
    {
        let t0 = Instant::now();
        let reps: Vec<DictReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_l_le_16_mask(&b.geom, b.n, b.orig_ptr);
                DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask, true)
            })
            .collect();
        arms.push(ArmBundle {
            name: "ctrl_open_fwd_4lane",
            data: ArmData::Dict4(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }

    // 3: F1a_repair_inl16 (1-lane)
    {
        let t0 = Instant::now();
        let reps: Vec<DictReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_repair_mask(&b.geom, b.n, b.orig_ptr, 2, 16);
                DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask, false)
            })
            .collect();
        arms.push(ArmBundle {
            name: "ref_f1a_1lane",
            data: ArmData::Dict1(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }

    // 4-5: F1b_repair_unb (1-lane) & F4a (4-lane)
    {
        let t0 = Instant::now();
        let masks_f1b: Vec<Vec<bool>> = blocks
            .iter()
            .map(|b| build_repair_mask(&b.geom, b.n, b.orig_ptr, 2, 0))
            .collect();
        let mask_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t1 = Instant::now();
        let reps1: Vec<DictReturnMap> = blocks
            .iter()
            .zip(masks_f1b.iter())
            .map(|(b, m)| DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, m, false))
            .collect();
        let r1_ms = t1.elapsed().as_secs_f64() * 1e3;
        arms.push(ArmBundle {
            name: "ref_f1b_1lane",
            data: ArmData::Dict1(reps1),
            build_ms: mask_ms + r1_ms,
        });

        let t4 = Instant::now();
        let reps4: Vec<DictReturnMap> = blocks
            .iter()
            .zip(masks_f1b.iter())
            .map(|(b, m)| DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, m, true))
            .collect();
        let r4_ms = t4.elapsed().as_secs_f64() * 1e3;
        arms.push(ArmBundle {
            name: "ref_f4a_4lane",
            data: ArmData::Dict4(reps4),
            build_ms: mask_ms + r4_ms,
        });
    }

    // 6-7: top_2gram direct edge (1-lane & 4-lane)
    {
        let t0 = Instant::now();
        let reps: Vec<DictReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_2gram, b.n, b.orig_ptr);
                DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask, false)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_2gram_edge_1lane",
            data: ArmData::Dict1(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }
    {
        let t0 = Instant::now();
        let reps: Vec<DictReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_2gram, b.n, b.orig_ptr);
                DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask, true)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_2gram_edge_4lane",
            data: ArmData::Dict4(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }

    // 8-9: top_3gram direct edge (1-lane & 4-lane)
    {
        let t0 = Instant::now();
        let reps: Vec<DictReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr);
                DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask, false)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_3gram_edge_1lane",
            data: ArmData::Dict1(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }
    {
        let t0 = Instant::now();
        let reps: Vec<DictReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr);
                DictReturnMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask, true)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_3gram_edge_4lane",
            data: ArmData::Dict4(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }

    // 10: fbucket_top1 d=2 balanced bands (1-lane)
    {
        let t0 = Instant::now();
        let reps: Vec<BandReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_bucket, b.n, b.orig_ptr);
                BandReturnMap::build_from_mask(&b.geom, b.n, b.orig_ptr, &mask, 2, false, false)
            })
            .collect();
        arms.push(ArmBundle {
            name: "fbucket_top1_band_1lane",
            data: ArmData::Band1(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }

    // 11-13: top_2gram d=2 balanced bands (orig 1-lane, rank 1-lane, orig 4-lane)
    {
        let t0 = Instant::now();
        let reps: Vec<BandReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_2gram, b.n, b.orig_ptr);
                BandReturnMap::build_from_mask(&b.geom, b.n, b.orig_ptr, &mask, 2, false, false)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_2gram_band_1lane",
            data: ArmData::Band1(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }
    {
        let t0 = Instant::now();
        let reps: Vec<BandReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_2gram, b.n, b.orig_ptr);
                BandReturnMap::build_from_mask(&b.geom, b.n, b.orig_ptr, &mask, 2, true, false)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_2gram_rank_band_1lane",
            data: ArmData::Band1(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }
    {
        let t0 = Instant::now();
        let reps: Vec<BandReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_2gram, b.n, b.orig_ptr);
                BandReturnMap::build_from_mask(&b.geom, b.n, b.orig_ptr, &mask, 2, false, true)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_2gram_band_4lane",
            data: ArmData::Band4(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }

    // 14-15: top_3gram d=2 balanced bands (orig 1-lane & 4-lane)
    {
        let t0 = Instant::now();
        let reps: Vec<BandReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr);
                BandReturnMap::build_from_mask(&b.geom, b.n, b.orig_ptr, &mask, 2, false, false)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_3gram_band_1lane",
            data: ArmData::Band1(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }
    {
        let t0 = Instant::now();
        let reps: Vec<BandReturnMap> = blocks
            .iter()
            .map(|b| {
                let mask = build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr);
                BandReturnMap::build_from_mask(&b.geom, b.n, b.orig_ptr, &mask, 2, false, true)
            })
            .collect();
        arms.push(ArmBundle {
            name: "top_3gram_band_4lane",
            data: ArmData::Band4(reps),
            build_ms: t0.elapsed().as_secs_f64() * 1e3,
        });
    }

    // Exactness check across all 15 arms x 116 held-out blocks BEFORE timing.
    let mut out = Vec::with_capacity(900_000 + INLINE);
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

    // Emit TSV header and rows.
    println!(
        "build\tarm\tvisits\tlit_pct\tbands_bal\tbase_bands\tcomps\twide_blks\tstruct_B\tdict_B\tpayload_B\ttotal_B\tu1_B\tu1_vis_pct\tff_per_vis\tff_max\tbuild_ms\twarm_med_ms\twarm_min_ms\twarm_max_ms\tcold_med_ms\tcold_min_ms\tcold_max_ms\twarm_vs_ctrl4\tcold_vs_ctrl4"
    );

    let (ctrl4_warm_med, ctrl4_warm_min, ctrl4_warm_max) = median_min_max(&warm_times[1]);
    let (ctrl4_cold_med, ctrl4_cold_min, ctrl4_cold_max) = median_min_max(&cold_times[1]);
    let warm_spread = ctrl4_warm_max / ctrl4_warm_min;
    let cold_spread = ctrl4_cold_max / ctrl4_cold_min;
    eprintln!(
        "validity ctrl_open_fwd_4lane: warm spread={:.3}x ({:.2}..{:.2} ms), cold spread={:.3}x ({:.2}..{:.2} ms)",
        warm_spread, ctrl4_warm_min, ctrl4_warm_max, cold_spread, ctrl4_cold_min, ctrl4_cold_max
    );

    for (ai, arm) in arms.iter().enumerate() {
        let st = collect_stats(arm);
        let (wm, wmin, wmax) = median_min_max(&warm_times[ai]);
        let (cm, cmin, cmax) = median_min_max(&cold_times[ai]);
        let lit_pct = 100.0 * st.lit_visits as f64 / st.visits as f64;
        let u1_vis_pct = 100.0 * st.u1_visits as f64 / st.visits as f64;
        let ff_pv = st.ff_steps as f64 / st.visits as f64;
        println!(
            "{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.4}\t{}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}",
            build_tag,
            arm.name,
            st.visits,
            lit_pct,
            st.bands_total,
            st.base_bands_total,
            st.comps_total,
            st.wide_blocks,
            st.struct_bytes,
            st.dict_total_bytes,
            st.dict_payload_bytes,
            st.total_bytes,
            st.u1_bytes,
            u1_vis_pct,
            ff_pv,
            st.ff_max,
            arm.build_ms,
            wm,
            wmin,
            wmax,
            cm,
            cmin,
            cmax,
            wm / ctrl4_warm_med,
            cm / ctrl4_cold_med
        );
    }
}
