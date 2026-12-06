//! Branchless balanced move structures on the derived run-coded column of the
//! trigram return map `A = I(top_3gram) U {orig_ptr}`, against packed edges and
//! `derived_select_rle_u8` (copied unchanged from `derived-column-routing`).
//!
//! Frozen pre-data registration: `registration.md` beside this crate.
//! Standalone probe: `#![forbid(unsafe_code)]`, public `mibz2` API only.

#![forbid(unsafe_code)]
#![allow(dead_code)]

mod ff1_arms;
mod move_arms;
mod part_a_runner;
use ff1_arms::*;
use move_arms::*;

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

const INLINE16: usize = 16;
const INLINE32: usize = 32;
const LONG: u8 = u8::MAX;
const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;

// ---------------------------------------------------------------------------
// Block geometry and anchor-set builders (matching kgram-flat-frontier)
// ---------------------------------------------------------------------------

struct BlockGeom {
    fl: Vec<u32>,
    lf: Vec<u32>,
    f_byte: Vec<u8>,
    l_runs: Vec<(usize, usize)>,
    top1_3gram: (usize, usize),
    num_cycles: usize,
    is_primitive: bool,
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
    let mut lf = vec![0u32; n];
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[b as usize];
        fl[x] = y as u32;
        lf[y] = x as u32;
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
    let top1_3gram = find_top_kgram_interval(&fl, &f_byte, 3);

    let mut vis = vec![false; n];
    let mut num_cycles = 0usize;
    let mut max_cycle_len = 0usize;
    for s in 0..n {
        if vis[s] {
            continue;
        }
        num_cycles += 1;
        let mut x = s;
        let mut len = 0usize;
        while !vis[x] {
            vis[x] = true;
            x = fl[x] as usize;
            len += 1;
        }
        max_cycle_len = max_cycle_len.max(len);
    }
    let is_primitive = num_cycles == 1 && max_cycle_len == n;

    BlockGeom {
        fl,
        lf,
        f_byte,
        l_runs,
        top1_3gram,
        num_cycles,
        is_primitive,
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

// ---------------------------------------------------------------------------
// Low-level safe chunk copies, bit select, and periodic repeat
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

/// Reverse 32-byte chunk copy into `dst[at - len .. at]` without touching `dst[at..]`.
/// Requires `src` to have 32 bytes of leading pad (so `s >= 32`).
#[inline(always)]
fn copy_chunks_32_rev(src: &[u8], s: usize, len: usize, dst: &mut [u8], at: &mut usize) {
    let mut p = *at;
    let start = p - len;
    let mut q = s + len;
    if p >= 32 {
        p -= 32;
        q -= 32;
        dst[p..p + 32].copy_from_slice(&src[q..q + 32]);
        while p > start {
            if p >= 32 {
                p -= 32;
                q -= 32;
                dst[p..p + 32].copy_from_slice(&src[q..q + 32]);
            } else {
                let rem = p - start;
                dst[start..p].copy_from_slice(&src[s..s + rem]);
                break;
            }
        }
    } else {
        dst[start..p].copy_from_slice(&src[s..s + len]);
    }
    *at = start;
}

/// 0-indexed bit position of the `rem`-th set bit in `w` (requires `rem < w.count_ones()`).
#[inline(always)]
fn select_in_u64(w: u64, mut rem: u32) -> u32 {
    let mut pos = 0u32;
    let c32 = (w as u32).count_ones();
    if rem >= c32 {
        pos += 32;
        rem -= c32;
    }
    let c16 = ((w >> pos) as u16).count_ones();
    if rem >= c16 {
        pos += 16;
        rem -= c16;
    }
    let c8 = ((w >> pos) as u8).count_ones();
    if rem >= c8 {
        pos += 8;
        rem -= c8;
    }
    let mut b = (w >> pos) as u8;
    let c4 = (b & 0x0f).count_ones();
    if rem >= c4 {
        pos += 4;
        rem -= c4;
        b >>= 4;
    }
    while rem > 0 {
        b &= b - 1;
        rem -= 1;
    }
    pos + b.trailing_zeros()
}

fn verify_select_in_u64() {
    let tests = [
        1u64,
        u64::MAX,
        0x8000_0000_0000_0001,
        0x5555_5555_5555_5555,
        0xaaaa_aaaa_aaaa_aaaa,
        0x0123_4567_89ab_cdef,
        0xfedc_ba98_7654_3210,
    ];
    for w in tests {
        let mut occ = 0u32;
        for bit in 0..64u32 {
            if ((w >> bit) & 1) != 0 {
                assert_eq!(select_in_u64(w, occ), bit);
                occ += 1;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Reference Arm 4: Inline16Map (ctrl_open_fwd_4lane, matching kgram-flat-frontier)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Lane4Orig {
    starts: [u32; 4],
    byte_offs: [usize; 4],
    ends: [usize; 4],
    steps: [usize; 4],
}

#[derive(Clone, Copy)]
enum LanePlan {
    One,
    Orig4(Lane4Orig),
}

impl LanePlan {
    fn meta_bytes(&self) -> usize {
        match self {
            LanePlan::One => 0,
            LanePlan::Orig4(_) => std::mem::size_of::<Lane4Orig>(),
        }
    }
}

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
    fn from_mask(geom: &BlockGeom, n: usize, orig_ptr: usize, mask: &[bool]) -> Self {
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
            at += wl;
            j = edge & mask_bits;
            if j == mark || at >= n {
                break;
            }
        }
        let visits = cycle_verts.len() as u64;
        let total_steps = cycle_verts.len();
        let plan = if j == mark && at == n && total_steps >= 64 {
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
        } else {
            LanePlan::One
        };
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
// Control Arm 1: FlatSpanMap (packed_edges = top_3gram_flat_c32_1lane)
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
    cycle_len: usize,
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
            cycle_len: at.min(n),
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4
    }

    fn dict_bytes(&self) -> usize {
        self.spans.len() * 8 + self.spelling.len()
    }

    fn edge_next_code(&self, u: usize) -> (u32, u32) {
        let mask_bits = (1u32 << self.bits) - 1;
        let e = self.edges[u];
        let next = e & mask_bits;
        let code = if self.extra.is_empty() {
            e >> self.bits
        } else {
            self.extra[u]
        };
        (next, code)
    }

    fn word_bytes(&self, code: u32) -> &[u8] {
        let sp = self.spans[code as usize];
        let start = sp as u32 as usize;
        let len = (sp >> 32) as usize;
        &self.spelling[start..start + len]
    }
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
// Derived column on I(top_3gram) + primary-row rule exactness oracle
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PrimaryCase {
    Inside,
    OutsideMeeting,
    OutsideDisjoint,
}

#[derive(Clone, Copy)]
enum PrimaryRule {
    Inside {
        mark_r: u32,
    },
    OutsideMeeting {
        r_split: u32,
        r_dest: u32,
        s1_span: u64,
        s2_span: u64,
    },
    OutsideDisjoint {
        self_span: u64,
    },
}

struct DerivedModel {
    k: usize,
    sigma: usize,
    l_d: Vec<u32>,
    c_d: Vec<u32>,
    lf_d: Vec<u32>,
    fl_d: Vec<u32>,
    pcase: PrimaryCase,
    shift: usize,
    mark_u: u32,
    split_exc: Option<(usize, usize, u32, u32)>,
    disjoint_exc: Option<u32>,
    d_to_fixture_code: Vec<Option<u32>>,
    runs_l_d: usize,
}

impl DerivedModel {
    fn build(geom: &BlockGeom, n: usize, orig_ptr: usize, fixture: &FlatSpanMap) -> Self {
        let (lo, hi) = geom.top1_3gram;
        let k = hi - lo;
        assert!(k >= 1, "empty top_3gram interval");

        let mut w = [0u8; 3];
        {
            let mut y = lo;
            for slot in &mut w {
                *slot = geom.f_byte[y];
                y = geom.fl[y] as usize;
            }
        }

        let mut raw_l_words: Vec<Vec<u8>> = Vec::with_capacity(k);
        let mut true_lf_d: Vec<usize> = Vec::with_capacity(k);
        let mut rev_tmp: Vec<u8> = Vec::new();
        for r in 0..k {
            let x = lo + r;
            rev_tmp.clear();
            let mut y = x;
            loop {
                y = geom.lf[y] as usize;
                rev_tmp.push(geom.f_byte[y]);
                if y >= lo && y < hi {
                    break;
                }
            }
            rev_tmp.reverse();
            raw_l_words.push(rev_tmp.clone());
            true_lf_d.push(y - lo);
        }

        let mut uniq_words: Vec<Vec<u8>> = raw_l_words.clone();
        uniq_words.sort_by(|a, b| {
            let la = a.len();
            let lb = b.len();
            let total_a = la + 3;
            let total_b = lb + 3;
            let m = total_a.min(total_b);
            for i in 0..m {
                let ca = if i < la { a[i] } else { w[i - la] };
                let cb = if i < lb { b[i] } else { w[i - lb] };
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            total_a.cmp(&total_b)
        });
        uniq_words.dedup();
        let sigma = uniq_words.len();

        let mut word_to_d: HashMap<&[u8], u32> = HashMap::with_capacity(sigma);
        for (d, wd) in uniq_words.iter().enumerate() {
            word_to_d.insert(wd.as_slice(), d as u32);
        }

        let mut l_d: Vec<u32> = Vec::with_capacity(k);
        let mut sym_counts: Vec<u32> = vec![0; sigma];
        for wd in &raw_l_words {
            let d = word_to_d[wd.as_slice()];
            l_d.push(d);
            sym_counts[d as usize] += 1;
        }

        let mut c_d: Vec<u32> = Vec::with_capacity(sigma + 1);
        let mut acc = 0u32;
        for &cnt in &sym_counts {
            c_d.push(acc);
            acc += cnt;
        }
        c_d.push(acc);
        assert_eq!(acc as usize, k);

        let mut seen = vec![0u32; sigma];
        let mut lf_d = vec![0u32; k];
        let mut fl_d = vec![0u32; k];
        for r in 0..k {
            let d = l_d[r] as usize;
            let lf_pred = c_d[d] + seen[d];
            seen[d] += 1;
            assert_eq!(
                lf_pred as usize, true_lf_d[r],
                "Derived-BWT LF mismatch at r={r} (n={n}, cycles={}, prim={})",
                geom.num_cycles, geom.is_primitive
            );
            lf_d[r] = lf_pred;
            fl_d[lf_pred as usize] = r as u32;
        }

        let mut cur_d = 0usize;
        let mut fwd_tmp = Vec::new();
        for (r, &fl_expected) in fl_d.iter().enumerate() {
            while r >= c_d[cur_d + 1] as usize {
                cur_d += 1;
            }
            let x = lo + r;
            fwd_tmp.clear();
            let mut y = x;
            loop {
                fwd_tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if y >= lo && y < hi {
                    break;
                }
            }
            assert_eq!(
                y - lo,
                fl_expected as usize,
                "Derived-BWT FL mismatch at r={r}"
            );
            assert_eq!(
                fwd_tmp.as_slice(),
                uniq_words[cur_d].as_slice(),
                "Derived-BWT F_D word mismatch at r={r}"
            );
        }

        let mut fixture_word_to_code: HashMap<&[u8], u32> =
            HashMap::with_capacity(fixture.spans.len());
        for c in 0..fixture.spans.len() as u32 {
            fixture_word_to_code.insert(fixture.word_bytes(c), c);
        }

        let d_to_fixture_code: Vec<Option<u32>> = uniq_words
            .iter()
            .map(|wd| fixture_word_to_code.get(wd.as_slice()).copied())
            .collect();

        let (pcase, shift, mark_u, split_exc, disjoint_exc) = if orig_ptr >= lo && orig_ptr < hi {
            (
                PrimaryCase::Inside,
                0usize,
                (orig_ptr - lo) as u32,
                None,
                None,
            )
        } else {
            let shift = if orig_ptr < lo { 1usize } else { 0usize };
            let mark_u = if orig_ptr < lo { 0u32 } else { k as u32 };
            let mut s2 = Vec::new();
            let mut y = orig_ptr;
            let mut hit_interval = false;
            loop {
                s2.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if y >= lo && y < hi {
                    hit_interval = true;
                    break;
                }
                if y == orig_ptr {
                    break;
                }
            }
            if hit_interval {
                let r_dest = y - lo;
                let mut s1 = Vec::new();
                let mut z = orig_ptr;
                loop {
                    z = geom.lf[z] as usize;
                    s1.push(geom.f_byte[z]);
                    if z >= lo && z < hi {
                        break;
                    }
                }
                s1.reverse();
                let r_split = z - lo;
                assert_eq!(fl_d[r_split] as usize, r_dest);
                let s1_code = fixture_word_to_code[s1.as_slice()];
                let s2_code = fixture_word_to_code[s2.as_slice()];
                (
                    PrimaryCase::OutsideMeeting,
                    shift,
                    mark_u,
                    Some((r_split, r_dest, s1_code, s2_code)),
                    None,
                )
            } else {
                let self_code = fixture_word_to_code[s2.as_slice()];
                (
                    PrimaryCase::OutsideDisjoint,
                    shift,
                    mark_u,
                    None,
                    Some(self_code),
                )
            }
        };

        let mut runs_l_d = 1usize;
        for i in 1..k {
            if l_d[i] != l_d[i - 1] {
                runs_l_d += 1;
            }
        }

        Self {
            k,
            sigma,
            l_d,
            c_d,
            lf_d,
            fl_d,
            pcase,
            shift,
            mark_u,
            split_exc,
            disjoint_exc,
            d_to_fixture_code,
            runs_l_d,
        }
    }

    fn verify_against_fixture(&self, fixture: &FlatSpanMap) {
        let m = fixture.edges.len();
        let expected_m = match self.pcase {
            PrimaryCase::Inside => self.k,
            PrimaryCase::OutsideMeeting | PrimaryCase::OutsideDisjoint => self.k + 1,
        };
        assert_eq!(m, expected_m);
        assert_eq!(fixture.mark, self.mark_u);

        let mut cur_d = 0usize;
        for u in 0..m {
            let (fix_next, fix_code) = fixture.edge_next_code(u);
            let (pred_next, pred_code) = match self.pcase {
                PrimaryCase::Inside => {
                    let r = u;
                    while r >= self.c_d[cur_d + 1] as usize {
                        cur_d += 1;
                    }
                    (self.fl_d[r], self.d_to_fixture_code[cur_d].unwrap())
                }
                PrimaryCase::OutsideMeeting => {
                    let (r_split, r_dest, s1_code, s2_code) = self.split_exc.unwrap();
                    if u as u32 == self.mark_u {
                        ((r_dest + self.shift) as u32, s2_code)
                    } else {
                        let r = u - self.shift;
                        while r >= self.c_d[cur_d + 1] as usize {
                            cur_d += 1;
                        }
                        if r == r_split {
                            (self.mark_u, s1_code)
                        } else {
                            (
                                self.fl_d[r] + self.shift as u32,
                                self.d_to_fixture_code[cur_d].unwrap(),
                            )
                        }
                    }
                }
                PrimaryCase::OutsideDisjoint => {
                    let self_code = self.disjoint_exc.unwrap();
                    if u as u32 == self.mark_u {
                        (self.mark_u, self_code)
                    } else {
                        let r = u - self.shift;
                        while r >= self.c_d[cur_d + 1] as usize {
                            cur_d += 1;
                        }
                        (
                            self.fl_d[r] + self.shift as u32,
                            self.d_to_fixture_code[cur_d].unwrap(),
                        )
                    }
                }
            };
            assert_eq!(pred_next, fix_next, "successor mismatch at u={u}");
            assert_eq!(pred_code, fix_code, "word code mismatch at u={u}");
        }
    }

    /// Build forward PrimaryRule using `fixture.spans` (with trailing 32B pad spelling).
    fn forward_rule(&self, fixture: &FlatSpanMap) -> PrimaryRule {
        match self.pcase {
            PrimaryCase::Inside => PrimaryRule::Inside {
                mark_r: self.mark_u,
            },
            PrimaryCase::OutsideMeeting => {
                let (r_split, r_dest, s1_code, s2_code) = self.split_exc.unwrap();
                PrimaryRule::OutsideMeeting {
                    r_split: r_split as u32,
                    r_dest: r_dest as u32,
                    s1_span: fixture.spans[s1_code as usize],
                    s2_span: fixture.spans[s2_code as usize],
                }
            }
            PrimaryCase::OutsideDisjoint => {
                let self_code = self.disjoint_exc.unwrap();
                PrimaryRule::OutsideDisjoint {
                    self_span: fixture.spans[self_code as usize],
                }
            }
        }
    }

    /// Build reverse spelling (32-byte LEADING pad, identical length to `fixture.spelling`),
    /// reverse spans (same `fixture_code` indices, starts shifted +32), and reverse PrimaryRule.
    fn reverse_dict_fixture_order(
        &self,
        fixture: &FlatSpanMap,
    ) -> (Vec<u64>, Vec<u8>, PrimaryRule) {
        let raw_len = fixture.spelling.len() - INLINE32;
        let mut rev_spelling = vec![0u8; INLINE32 + raw_len];
        rev_spelling[INLINE32..].copy_from_slice(&fixture.spelling[..raw_len]);
        let rev_spans: Vec<u64> = fixture
            .spans
            .iter()
            .map(|&sp| {
                let start = (sp as u32) + INLINE32 as u32;
                let len = sp >> 32;
                (len << 32) | u64::from(start)
            })
            .collect();
        let rule = match self.pcase {
            PrimaryCase::Inside => PrimaryRule::Inside {
                mark_r: self.mark_u,
            },
            PrimaryCase::OutsideMeeting => {
                let (r_split, r_dest, s1_code, s2_code) = self.split_exc.unwrap();
                PrimaryRule::OutsideMeeting {
                    r_split: r_split as u32,
                    r_dest: r_dest as u32,
                    s1_span: rev_spans[s1_code as usize],
                    s2_span: rev_spans[s2_code as usize],
                }
            }
            PrimaryCase::OutsideDisjoint => {
                let self_code = self.disjoint_exc.unwrap();
                PrimaryRule::OutsideDisjoint {
                    self_span: rev_spans[self_code as usize],
                }
            }
        };
        (rev_spans, rev_spelling, rule)
    }

    /// Build derived-alphabet-ordered spans (indexed by `d in 0..sigma`) for Wavelet Matrix arms.
    /// Returns `(spans_d, spelling, rule, extra_dummy_bytes)` where `extra_dummy_bytes` is charged
    /// to routing exception bytes so `dict_bytes == fixture.dict_bytes()` exactly.
    fn derived_order_dict(
        &self,
        fixture: &FlatSpanMap,
        reverse_pad: bool,
    ) -> (Vec<u64>, Vec<u8>, PrimaryRule, usize) {
        let (base_spans, spelling, rule) = if reverse_pad {
            self.reverse_dict_fixture_order(fixture)
        } else {
            (
                fixture.spans.clone(),
                fixture.spelling.clone(),
                self.forward_rule(fixture),
            )
        };
        let mut spans_d = vec![0u64; self.sigma];
        for (d, opt_c) in self.d_to_fixture_code.iter().enumerate() {
            if let Some(c) = opt_c {
                spans_d[d] = base_spans[*c as usize];
            }
        }
        // Any excess slots over `fixture.spans.len()` (at most 1 dummy slot = 8 B) are charged
        // as routing exception bytes; total dict_bytes stays equal to `fixture.dict_bytes()`.
        let extra_dummy_bytes = spans_d.len().saturating_sub(fixture.spans.len()) * 8;
        (spans_d, spelling, rule, extra_dummy_bytes)
    }
}

// ---------------------------------------------------------------------------
// Byte-accounting breakdown for coded arms
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
struct RoutingBreakdown {
    code_bytes: usize,
    support_bytes: usize,
    exception_meta_bytes: usize,
}

impl RoutingBreakdown {
    fn total(&self) -> usize {
        self.code_bytes + self.support_bytes + self.exception_meta_bytes
    }

    fn add(&mut self, other: RoutingBreakdown) {
        self.code_bytes += other.code_bytes;
        self.support_bytes += other.support_bytes;
        self.exception_meta_bytes += other.exception_meta_bytes;
    }
}

// ---------------------------------------------------------------------------
// Bitvector with 64-bit word prefix rank (1.25 bits/anchor)
// ---------------------------------------------------------------------------

struct BitRank64 {
    bits: Vec<u64>,
    rank64: Vec<u16>,
}

impl BitRank64 {
    fn from_positions(len: usize, set_positions: &[usize]) -> Self {
        let nwords = len.div_ceil(64).max(1);
        let mut bits = vec![0u64; nwords];
        for &p in set_positions {
            if p < len {
                bits[p >> 6] |= 1u64 << (p & 63);
            }
        }
        let mut rank64 = Vec::with_capacity(nwords);
        let mut acc = 0u32;
        for &w in &bits {
            assert!(acc <= u16::MAX as u32);
            rank64.push(acc as u16);
            acc += w.count_ones();
        }
        Self { bits, rank64 }
    }

    /// Find `(c, q)` where `c = rank1_incl(pos) - 1` (assuming bit 0 is set) and
    /// `q = pos - prev_set_bit(pos)`.
    #[inline(always)]
    fn bucket_and_offset(&self, pos: usize) -> (usize, usize) {
        let mut wi = pos >> 6;
        let bit = pos & 63;
        let shifted = self.bits[wi] << (63 - bit);
        let cnt = shifted.count_ones() as usize;
        let c = usize::from(self.rank64[wi]) + cnt - 1;
        if shifted != 0 {
            let q = shifted.leading_zeros() as usize;
            (c, q)
        } else {
            let mut q = bit + 1;
            loop {
                wi -= 1;
                let w = self.bits[wi];
                if w != 0 {
                    q += w.leading_zeros() as usize;
                    return (c, q);
                }
                q += 64;
            }
        }
    }

    fn bits_bytes(&self) -> usize {
        self.bits.len() * 8
    }

    fn rank_bytes(&self) -> usize {
        self.rank64.len() * 2
    }
}

// ---------------------------------------------------------------------------
// Arm 2a: derived_select_rle (Forward band-run-coded derived column, 1-bit B_f_run)
// ---------------------------------------------------------------------------

struct DerivedSelectRle {
    n: usize,
    k: usize,
    rule: PrimaryRule,
    /// Marks `F`-band starts > 0 (`B_f_run[0] = 0`, 1 bit/anchor).
    bits: Vec<u64>,
    /// Unified table: `[0..nwords]` holds `rank64[wi] + nwords`; `[nwords..]` holds
    /// `(fixture_code << 16) | ((l_start - f_start) as u16)` per band (`r_D` entries).
    table: Vec<u32>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedSelectRle {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        assert!(dm.k <= u16::MAX as usize && fixture.spans.len() <= u16::MAX as usize);
        let nwords = dm.k.div_ceil(64).max(1);
        let mut bits = vec![0u64; nwords];
        let mut f_runs = Vec::new();
        let mut cur_d = 0usize;
        let mut prev_d = usize::MAX;
        let mut prev_fl = usize::MAX;
        for r in 0..dm.k {
            while r >= dm.c_d[cur_d + 1] as usize {
                cur_d += 1;
            }
            let fl = dm.fl_d[r] as usize;
            let same_band = cur_d == prev_d && fl == prev_fl + 1;
            if !same_band {
                if r > 0 {
                    bits[r >> 6] |= 1u64 << (r & 63);
                }
                let code = dm.d_to_fixture_code[cur_d].unwrap_or(0);
                let delta = (fl as u16).wrapping_sub(r as u16);
                f_runs.push((code << 16) | u32::from(delta));
            }
            prev_d = cur_d;
            prev_fl = fl;
        }
        assert_eq!(
            f_runs.len(),
            dm.runs_l_d,
            "F-band count must equal L_D run count"
        );

        let mut table = Vec::with_capacity(nwords + f_runs.len());
        let mut acc = nwords as u32;
        for &w in &bits {
            table.push(acc);
            acc += w.count_ones();
        }
        table.extend_from_slice(&f_runs);

        let rule = dm.forward_rule(fixture);
        let breakdown = RoutingBreakdown {
            // Code column: 1-bit band indicators + 16-bit word code per band
            code_bytes: bits.len() * 8 + f_runs.len() * 2,
            // Support: u32 rank64 prefix table + 16-bit band-head select checkpoint per band
            support_bytes: nwords * 4 + f_runs.len() * 2,
            exception_meta_bytes: std::mem::size_of::<PrimaryRule>() + 16,
        };
        Self {
            n: fixture.n,
            k: dm.k,
            rule,
            bits,
            table,
            spans: fixture.spans.clone(),
            spelling: fixture.spelling.clone(),
            breakdown,
        }
    }
}

#[inline(never)]
fn consume_derived_select_rle(rep: &DerivedSelectRle, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let bits = &rep.bits;
    let table = &rep.table;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let wi = r >> 6;
                let g = table[wi] as usize + (bits[wi] << (63 - (r & 63))).count_ones() as usize;
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at >= n {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32(
                spelling,
                s2_span as u32 as usize,
                (s2_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_dest as usize;
            let stop = r_split as usize;
            for _ in 0..rep.k {
                if r == stop || at >= n {
                    break;
                }
                let wi = r >> 6;
                let g = table[wi] as usize + (bits[wi] << (63 - (r & 63))).count_ones() as usize;
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
            if r == stop && at < n {
                copy_chunks_32(
                    spelling,
                    s1_span as u32 as usize,
                    (s1_span >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Arm 2d: derived_select_rle_u8 (Byte-aligned rank_1 on F-band starts)
// ---------------------------------------------------------------------------

struct DerivedSelectRleU8 {
    n: usize,
    k: usize,
    rule: PrimaryRule,
    /// `off_run[r]` = exact within-256-block `rank_1(B_f_run, r)` (`0..=255`).
    off_run: Vec<u8>,
    /// Unified table: `[0..nblocks]` holds `base_run256[blk] + nblocks`;
    /// `[nblocks..]` holds `(fixture_code << 16) | ((l_start - f_start) as u16)`.
    table: Vec<u32>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedSelectRleU8 {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        assert!(dm.k <= u16::MAX as usize && fixture.spans.len() <= u16::MAX as usize);
        let nblocks = dm.k.div_ceil(256).max(1);
        let mut base_run256 = vec![0u32; nblocks];
        let mut off_run = vec![0u8; dm.k];
        let mut f_runs = Vec::new();
        let mut cur_d = 0usize;
        let mut prev_d = usize::MAX;
        let mut prev_fl = usize::MAX;
        for (r, off_slot) in off_run.iter_mut().enumerate() {
            while r >= dm.c_d[cur_d + 1] as usize {
                cur_d += 1;
            }
            let fl = dm.fl_d[r] as usize;
            let same_band = cur_d == prev_d && fl == prev_fl + 1;
            if !same_band {
                let code = dm.d_to_fixture_code[cur_d].unwrap_or(0);
                let delta = (fl as u16).wrapping_sub(r as u16);
                f_runs.push((code << 16) | u32::from(delta));
            }
            let g = f_runs.len() - 1;
            let blk = r >> 8;
            if (r & 255) == 0 {
                base_run256[blk] = (g + nblocks) as u32;
            }
            *off_slot = (g + nblocks - base_run256[blk] as usize) as u8;
            prev_d = cur_d;
            prev_fl = fl;
        }
        assert_eq!(f_runs.len(), dm.runs_l_d);
        let mut table = Vec::with_capacity(nblocks + f_runs.len());
        table.extend_from_slice(&base_run256);
        table.extend_from_slice(&f_runs);
        let rule = dm.forward_rule(fixture);
        let breakdown = RoutingBreakdown {
            // Byte-aligned band rank column + 16-bit word code per band
            code_bytes: off_run.len() + f_runs.len() * 2,
            // u32 256-anchor block base + 16-bit band-head select checkpoint per band
            support_bytes: nblocks * 4 + f_runs.len() * 2,
            exception_meta_bytes: std::mem::size_of::<PrimaryRule>() + 16,
        };
        Self {
            n: fixture.n,
            k: dm.k,
            rule,
            off_run,
            table,
            spans: fixture.spans.clone(),
            spelling: fixture.spelling.clone(),
            breakdown,
        }
    }
}

#[inline(never)]
fn consume_derived_select_rle_u8(rep: &DerivedSelectRleU8, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let off_run = &rep.off_run;
    let table = &rep.table;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let g = table[r >> 8] as usize + usize::from(off_run[r]);
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at >= n {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32(
                spelling,
                s2_span as u32 as usize,
                (s2_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_dest as usize;
            let stop = r_split as usize;
            for _ in 0..rep.k {
                if r == stop || at >= n {
                    break;
                }
                let g = table[r >> 8] as usize + usize::from(off_run[r]);
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
            if r == stop && at < n {
                copy_chunks_32(
                    spelling,
                    s1_span as u32 as usize,
                    (s1_span >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Arm 3a: derived_rank_rev_rle (Reverse run-length-coded derived column, 1-bit B_run)
// ---------------------------------------------------------------------------

struct DerivedRankRevRle {
    n: usize,
    cycle_len: usize,
    k: usize,
    rule: PrimaryRule,
    bits: Vec<u64>,
    table: Vec<u32>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedRankRevRle {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        assert!(dm.k <= u16::MAX as usize && fixture.spans.len() <= u16::MAX as usize);
        let nwords = dm.k.div_ceil(64).max(1);
        let mut bits = vec![0u64; nwords];
        let mut runs = Vec::new();
        let mut prev_d = u32::MAX;
        for (r, &d) in dm.l_d.iter().enumerate() {
            if d != prev_d {
                if r > 0 {
                    bits[r >> 6] |= 1u64 << (r & 63);
                }
                let code = dm.d_to_fixture_code[d as usize].unwrap_or(0);
                let delta = (dm.lf_d[r] as u16).wrapping_sub(r as u16);
                runs.push((code << 16) | u32::from(delta));
                prev_d = d;
            }
        }
        assert_eq!(runs.len(), dm.runs_l_d);
        let mut table = Vec::with_capacity(nwords + runs.len());
        let mut acc = nwords as u32;
        for &w in &bits {
            table.push(acc);
            acc += w.count_ones();
        }
        table.extend_from_slice(&runs);

        let (spans, spelling, rule) = dm.reverse_dict_fixture_order(fixture);
        let breakdown = RoutingBreakdown {
            code_bytes: bits.len() * 8 + runs.len() * 2,
            support_bytes: nwords * 4 + runs.len() * 2,
            exception_meta_bytes: std::mem::size_of::<PrimaryRule>() + 24,
        };
        Self {
            n: fixture.n,
            cycle_len: fixture.cycle_len,
            k: dm.k,
            rule,
            bits,
            table,
            spans,
            spelling,
            breakdown,
        }
    }
}

#[inline(never)]
fn consume_derived_rank_rev_rle(rep: &DerivedRankRevRle, out: &mut Vec<u8>) {
    let n = rep.n;
    let cycle_len = rep.cycle_len;
    out.resize(cycle_len, 0);
    let mut at = cycle_len;
    let bits = &rep.bits;
    let table = &rep.table;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let wi = r >> 6;
                let g = table[wi] as usize + (bits[wi] << (63 - (r & 63))).count_ones() as usize;
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32_rev(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at == 0 {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32_rev(
                spelling,
                s1_span as u32 as usize,
                (s1_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_split as usize;
            let stop = r_dest as usize;
            for _ in 0..rep.k {
                if r == stop || at == 0 {
                    break;
                }
                let wi = r >> 6;
                let g = table[wi] as usize + (bits[wi] << (63 - (r & 63))).count_ones() as usize;
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32_rev(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
            if r == stop && at > 0 {
                copy_chunks_32_rev(
                    spelling,
                    s2_span as u32 as usize,
                    (s2_span >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32_rev(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    debug_assert_eq!(at, 0);
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Arm 3d: derived_rank_rev_rle_u8 (Byte-aligned rank_1 on L_D run starts)
// ---------------------------------------------------------------------------

struct DerivedRankRevRleU8 {
    n: usize,
    cycle_len: usize,
    k: usize,
    rule: PrimaryRule,
    off_run: Vec<u8>,
    table: Vec<u32>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedRankRevRleU8 {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        assert!(dm.k <= u16::MAX as usize && fixture.spans.len() <= u16::MAX as usize);
        let nblocks = dm.k.div_ceil(256).max(1);
        let mut base_run256 = vec![0u32; nblocks];
        let mut off_run = vec![0u8; dm.k];
        let mut runs = Vec::new();
        let mut prev_d = u32::MAX;
        for (r, off_slot) in off_run.iter_mut().enumerate() {
            let d = dm.l_d[r];
            if d != prev_d {
                let code = dm.d_to_fixture_code[d as usize].unwrap_or(0);
                let delta = (dm.lf_d[r] as u16).wrapping_sub(r as u16);
                runs.push((code << 16) | u32::from(delta));
                prev_d = d;
            }
            let g = runs.len() - 1;
            let blk = r >> 8;
            if (r & 255) == 0 {
                base_run256[blk] = (g + nblocks) as u32;
            }
            *off_slot = (g + nblocks - base_run256[blk] as usize) as u8;
        }
        assert_eq!(runs.len(), dm.runs_l_d);
        let mut table = Vec::with_capacity(nblocks + runs.len());
        table.extend_from_slice(&base_run256);
        table.extend_from_slice(&runs);
        let (spans, spelling, rule) = dm.reverse_dict_fixture_order(fixture);
        let breakdown = RoutingBreakdown {
            code_bytes: off_run.len() + runs.len() * 2,
            support_bytes: nblocks * 4 + runs.len() * 2,
            exception_meta_bytes: std::mem::size_of::<PrimaryRule>() + 24,
        };
        Self {
            n: fixture.n,
            cycle_len: fixture.cycle_len,
            k: dm.k,
            rule,
            off_run,
            table,
            spans,
            spelling,
            breakdown,
        }
    }
}

#[inline(never)]
fn consume_derived_rank_rev_rle_u8(rep: &DerivedRankRevRleU8, out: &mut Vec<u8>) {
    let n = rep.n;
    let cycle_len = rep.cycle_len;
    out.resize(cycle_len, 0);
    let mut at = cycle_len;
    let off_run = &rep.off_run;
    let table = &rep.table;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let g = table[r >> 8] as usize + usize::from(off_run[r]);
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32_rev(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at == 0 {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32_rev(
                spelling,
                s1_span as u32 as usize,
                (s1_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_split as usize;
            let stop = r_dest as usize;
            for _ in 0..rep.k {
                if r == stop || at == 0 {
                    break;
                }
                let g = table[r >> 8] as usize + usize::from(off_run[r]);
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32_rev(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
            if r == stop && at > 0 {
                copy_chunks_32_rev(
                    spelling,
                    s2_span as u32 as usize,
                    (s2_span >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32_rev(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    debug_assert_eq!(at, 0);
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Binary Wavelet Matrix core (used by Arm 2c & Arm 3c)
// ---------------------------------------------------------------------------

struct Wm2Level {
    zeros: u32,
    /// Bitplane of length `k` (`ceil(k/64)` words).
    bits: Vec<u64>,
    /// Exclusive rank_1 prefix per 256-bit block (`ceil(k/256) + 1` entries).
    rank256: Vec<u16>,
    /// Optional select samples (every 64 zeros / ones -> u8 block index) for forward select.
    sel0_blk: Vec<u8>,
    sel1_blk: Vec<u8>,
}

impl Wm2Level {
    fn build(seq: &[u32], shift: u32, with_select: bool) -> (Self, Vec<u32>) {
        let k = seq.len();
        let nwords = k.div_ceil(64).max(1);
        let nblocks = k.div_ceil(256).max(1);
        assert!(nblocks <= 255);
        let mut bits = vec![0u64; nwords];
        let mut zeros_seq = Vec::with_capacity(k);
        let mut ones_seq = Vec::new();
        for (i, &sym) in seq.iter().enumerate() {
            if ((sym >> shift) & 1) != 0 {
                bits[i >> 6] |= 1u64 << (i & 63);
                ones_seq.push(sym);
            } else {
                zeros_seq.push(sym);
            }
        }
        let zeros = zeros_seq.len() as u32;
        zeros_seq.extend_from_slice(&ones_seq);

        let mut rank256 = Vec::with_capacity(nblocks + 1);
        let mut acc = 0u32;
        for blk in 0..nblocks {
            rank256.push(acc as u16);
            let base = blk * 4;
            for j in 0..4 {
                if base + j < nwords {
                    acc += bits[base + j].count_ones();
                }
            }
        }
        rank256.push(acc as u16);

        let (sel0_blk, sel1_blk) = if with_select {
            let mut s0 = Vec::new();
            let mut s1 = Vec::new();
            let mut c0 = 0usize;
            let mut c1 = 0usize;
            for i in 0..k {
                let b = (bits[i >> 6] >> (i & 63)) & 1;
                if b == 0 {
                    if (c0 & 63) == 0 {
                        s0.push((i >> 8) as u8);
                    }
                    c0 += 1;
                } else {
                    if (c1 & 63) == 0 {
                        s1.push((i >> 8) as u8);
                    }
                    c1 += 1;
                }
            }
            (s0, s1)
        } else {
            (Vec::new(), Vec::new())
        };

        (
            Self {
                zeros,
                bits,
                rank256,
                sel0_blk,
                sel1_blk,
            },
            zeros_seq,
        )
    }

    /// Return `(bit, rank1_excl(pos))`.
    #[inline(always)]
    fn access_rank1(&self, pos: usize) -> (u32, usize) {
        let wi = pos >> 6;
        let blk = wi >> 2;
        let w_in_blk = wi & 3;
        let base_w = blk << 2;
        let mut r = usize::from(self.rank256[blk]);
        for j in 0..w_in_blk {
            r += self.bits[base_w + j].count_ones() as usize;
        }
        let w = self.bits[wi];
        let bit_idx = pos & 63;
        let mask = (1u64 << bit_idx) - 1;
        r += (w & mask).count_ones() as usize;
        (((w >> bit_idx) & 1) as u32, r)
    }

    #[inline(always)]
    fn select0(&self, target: usize) -> usize {
        let mut blk = usize::from(self.sel0_blk[target >> 6]);
        while blk + 1 < self.rank256.len() - 1 {
            let z_next = ((blk + 1) << 8) - usize::from(self.rank256[blk + 1]);
            if z_next > target {
                break;
            }
            blk += 1;
        }
        let z_before = (blk << 8) - usize::from(self.rank256[blk]);
        let mut rem = (target - z_before) as u32;
        let mut wi = blk << 2;
        loop {
            let w0 = !self.bits[wi];
            let c = w0.count_ones();
            if rem < c {
                return (wi << 6) + select_in_u64(w0, rem) as usize;
            }
            rem -= c;
            wi += 1;
        }
    }

    #[inline(always)]
    fn select1(&self, target: usize) -> usize {
        let mut blk = usize::from(self.sel1_blk[target >> 6]);
        while blk + 1 < self.rank256.len() - 1 {
            if usize::from(self.rank256[blk + 1]) > target {
                break;
            }
            blk += 1;
        }
        let mut rem = (target - usize::from(self.rank256[blk])) as u32;
        let mut wi = blk << 2;
        loop {
            let w = self.bits[wi];
            let c = w.count_ones();
            if rem < c {
                return (wi << 6) + select_in_u64(w, rem) as usize;
            }
            rem -= c;
            wi += 1;
        }
    }
}

struct DerivedRankRevWm2 {
    n: usize,
    cycle_len: usize,
    k: usize,
    rule: PrimaryRule,
    levels: Vec<Wm2Level>,
    /// `delta[d] = (C_D[d] - wm_start[d]) as u16`.
    delta: Vec<u16>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedRankRevWm2 {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        let h = if dm.sigma <= 1 {
            0
        } else {
            (dm.sigma - 1).ilog2() + 1
        };
        let mut cur = dm.l_d.clone();
        let mut levels = Vec::with_capacity(h as usize);
        for lv in 0..h {
            let shift = h - 1 - lv;
            let (level, next) = Wm2Level::build(&cur, shift, false);
            levels.push(level);
            cur = next;
        }
        let mut wm_start = vec![u16::MAX; dm.sigma];
        for (pos, &d) in cur.iter().enumerate() {
            if wm_start[d as usize] == u16::MAX {
                wm_start[d as usize] = pos as u16;
            }
        }
        let mut delta = vec![0u16; dm.sigma];
        for d in 0..dm.sigma {
            delta[d] = (dm.c_d[d] as u16).wrapping_sub(wm_start[d]);
        }
        let (spans, spelling, rule, extra_dummy_bytes) = dm.derived_order_dict(fixture, true);
        let code_bytes: usize = levels.iter().map(|l| l.bits.len() * 8).sum();
        let rank_bytes: usize = levels.iter().map(|l| l.rank256.len() * 2).sum();
        let support_bytes = rank_bytes + delta.len() * 2;
        let exception_meta_bytes =
            std::mem::size_of::<PrimaryRule>() + 24 + levels.len() * 4 + extra_dummy_bytes;
        Self {
            n: fixture.n,
            cycle_len: fixture.cycle_len,
            k: dm.k,
            rule,
            levels,
            delta,
            spans,
            spelling,
            breakdown: RoutingBreakdown {
                code_bytes,
                support_bytes,
                exception_meta_bytes,
            },
        }
    }

    #[inline(always)]
    fn step_lf(&self, mut pos: usize) -> (usize, usize) {
        let mut d = 0usize;
        for lv in &self.levels {
            let (b, r1) = lv.access_rank1(pos);
            d = (d << 1) | (b as usize);
            pos = if b == 0 {
                pos - r1
            } else {
                lv.zeros as usize + r1
            };
        }
        let next_r = (pos as u16).wrapping_add(self.delta[d]) as usize;
        (d, next_r)
    }
}

#[inline(never)]
fn consume_derived_rank_rev_wm2(rep: &DerivedRankRevWm2, out: &mut Vec<u8>) {
    let n = rep.n;
    let cycle_len = rep.cycle_len;
    out.resize(cycle_len, 0);
    let mut at = cycle_len;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let (d, next_r) = rep.step_lf(r);
                let sp = spans[d];
                r = next_r;
                copy_chunks_32_rev(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at == 0 {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32_rev(
                spelling,
                s1_span as u32 as usize,
                (s1_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_split as usize;
            let stop = r_dest as usize;
            for _ in 0..=rep.k {
                if at == 0 {
                    break;
                }
                if r == stop {
                    copy_chunks_32_rev(
                        spelling,
                        s2_span as u32 as usize,
                        (s2_span >> 32) as usize,
                        out,
                        &mut at,
                    );
                    break;
                }
                let (d, next_r) = rep.step_lf(r);
                let sp = spans[d];
                r = next_r;
                copy_chunks_32_rev(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32_rev(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    debug_assert_eq!(at, 0);
    repeat(n, out);
}

struct DerivedSelectWm2 {
    n: usize,
    k: usize,
    rule: PrimaryRule,
    /// Marks `F_D` bucket starts `C_D[c]` (`B_F[0] = 1`).
    b_f: BitRank64,
    levels: Vec<Wm2Level>,
    wm_start: Vec<u16>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedSelectWm2 {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        let h = if dm.sigma <= 1 {
            0
        } else {
            (dm.sigma - 1).ilog2() + 1
        };
        let mut cur = dm.l_d.clone();
        let mut levels = Vec::with_capacity(h as usize);
        for lv in 0..h {
            let shift = h - 1 - lv;
            let (level, next) = Wm2Level::build(&cur, shift, true);
            levels.push(level);
            cur = next;
        }
        let mut wm_start = vec![u16::MAX; dm.sigma];
        for (pos, &d) in cur.iter().enumerate() {
            if wm_start[d as usize] == u16::MAX {
                wm_start[d as usize] = pos as u16;
            }
        }
        let f_starts: Vec<usize> = dm.c_d[..dm.sigma].iter().map(|&v| v as usize).collect();
        let b_f = BitRank64::from_positions(dm.k, &f_starts);
        let (spans, spelling, rule, extra_dummy_bytes) = dm.derived_order_dict(fixture, false);
        let code_bytes: usize = levels.iter().map(|l| l.bits.len() * 8).sum();
        let support_bytes: usize = levels
            .iter()
            .map(|l| l.rank256.len() * 2 + l.sel0_blk.len() + l.sel1_blk.len())
            .sum::<usize>()
            + b_f.bits_bytes()
            + b_f.rank_bytes()
            + wm_start.len() * 2;
        let exception_meta_bytes =
            std::mem::size_of::<PrimaryRule>() + 24 + levels.len() * 4 + extra_dummy_bytes;
        Self {
            n: fixture.n,
            k: dm.k,
            rule,
            b_f,
            levels,
            wm_start,
            spans,
            spelling,
            breakdown: RoutingBreakdown {
                code_bytes,
                support_bytes,
                exception_meta_bytes,
            },
        }
    }

    #[inline(always)]
    fn step_fl(&self, r: usize) -> (usize, usize) {
        let (d, q) = self.b_f.bucket_and_offset(r);
        let mut pos = usize::from(self.wm_start[d]) + q;
        for lv in self.levels.iter().rev() {
            let z = lv.zeros as usize;
            if pos < z {
                pos = lv.select0(pos);
            } else {
                pos = lv.select1(pos - z);
            }
        }
        (d, pos)
    }
}

#[inline(never)]
fn consume_derived_select_wm2(rep: &DerivedSelectWm2, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let (d, next_r) = rep.step_fl(r);
                let sp = spans[d];
                r = next_r;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at >= n {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32(
                spelling,
                s2_span as u32 as usize,
                (s2_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_dest as usize;
            let stop = r_split as usize;
            for _ in 0..=rep.k {
                if at >= n {
                    break;
                }
                if r == stop {
                    copy_chunks_32(
                        spelling,
                        s1_span as u32 as usize,
                        (s1_span >> 32) as usize,
                        out,
                        &mut at,
                    );
                    break;
                }
                let (d, next_r) = rep.step_fl(r);
                let sp = spans[d];
                r = next_r;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// 16-ary (mixed 1/2/4-bit) Wavelet Matrix core (used by Arm 2b & Arm 3b)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Block4Bit {
    /// 4 chunks of 64 anchors, each with 4 bitplanes.
    w: [[u64; 4]; 4],
    /// Exclusive cumulative count of each nibble `0..16` before this 256-anchor block.
    bases: [u16; 16],
}

#[derive(Clone, Copy)]
struct Block2Bit {
    w: [[u64; 2]; 4],
    bases: [u16; 4],
}

enum Wm16LevelKind {
    Bits1 {
        level: Wm2Level,
    },
    Bits2 {
        bucket_starts: [u32; 4],
        blocks: Vec<Block2Bit>,
        sel_off: [u16; 5],
        sel_blk: Vec<u8>,
    },
    Bits4 {
        bucket_starts: [u32; 16],
        blocks: Vec<Block4Bit>,
        sel_off: [u16; 17],
        sel_blk: Vec<u8>,
    },
}

struct Wm16Level {
    width: u32,
    shift: u32,
    kind: Wm16LevelKind,
}

impl Wm16Level {
    fn build(seq: &[u32], shift: u32, width: u32, with_select: bool) -> (Self, Vec<u32>) {
        let k = seq.len();
        match width {
            1 => {
                let (lv, next) = Wm2Level::build(seq, shift, with_select);
                (
                    Self {
                        width,
                        shift,
                        kind: Wm16LevelKind::Bits1 { level: lv },
                    },
                    next,
                )
            }
            2 => {
                let nblocks = k.div_ceil(256).max(1);
                assert!(nblocks <= 255);
                let mut blocks = vec![
                    Block2Bit {
                        w: [[0u64; 2]; 4],
                        bases: [0u16; 4],
                    };
                    nblocks
                ];
                let mut counts = [0u32; 4];
                let mut buckets: [Vec<u32>; 4] = std::array::from_fn(|_| Vec::new());
                let mut per_sym_sel: [Vec<u8>; 4] = std::array::from_fn(|_| Vec::new());
                for (i, &sym) in seq.iter().enumerate() {
                    let blk = i >> 8;
                    if (i & 255) == 0 {
                        for (s, &cnt) in counts.iter().enumerate() {
                            blocks[blk].bases[s] = cnt as u16;
                        }
                    }
                    let d = ((sym >> shift) & 3) as usize;
                    let chunk = (i >> 6) & 3;
                    let bit = i & 63;
                    if (d & 1) != 0 {
                        blocks[blk].w[chunk][0] |= 1u64 << bit;
                    }
                    if (d & 2) != 0 {
                        blocks[blk].w[chunk][1] |= 1u64 << bit;
                    }
                    if with_select && (counts[d] & 63) == 0 {
                        per_sym_sel[d].push(blk as u8);
                    }
                    counts[d] += 1;
                    buckets[d].push(sym);
                }
                let mut bucket_starts = [0u32; 4];
                let mut acc = 0u32;
                let mut next = Vec::with_capacity(k);
                for s in 0..4 {
                    bucket_starts[s] = acc;
                    acc += counts[s];
                    next.extend_from_slice(&buckets[s]);
                }
                let mut sel_off = [0u16; 5];
                let mut sel_blk = Vec::new();
                if with_select {
                    for s in 0..4 {
                        sel_off[s] = sel_blk.len() as u16;
                        sel_blk.extend_from_slice(&per_sym_sel[s]);
                    }
                    sel_off[4] = sel_blk.len() as u16;
                }
                (
                    Self {
                        width,
                        shift,
                        kind: Wm16LevelKind::Bits2 {
                            bucket_starts,
                            blocks,
                            sel_off,
                            sel_blk,
                        },
                    },
                    next,
                )
            }
            4 => {
                let nblocks = k.div_ceil(256).max(1);
                assert!(nblocks <= 255);
                let mut blocks = vec![
                    Block4Bit {
                        w: [[0u64; 4]; 4],
                        bases: [0u16; 16],
                    };
                    nblocks
                ];
                let mut counts = [0u32; 16];
                let mut buckets: [Vec<u32>; 16] = std::array::from_fn(|_| Vec::new());
                let mut per_sym_sel: [Vec<u8>; 16] = std::array::from_fn(|_| Vec::new());
                for (i, &sym) in seq.iter().enumerate() {
                    let blk = i >> 8;
                    if (i & 255) == 0 {
                        for (s, &cnt) in counts.iter().enumerate() {
                            blocks[blk].bases[s] = cnt as u16;
                        }
                    }
                    let d = ((sym >> shift) & 15) as usize;
                    let chunk = (i >> 6) & 3;
                    let bit = i & 63;
                    let m = 1u64 << bit;
                    if (d & 1) != 0 {
                        blocks[blk].w[chunk][0] |= m;
                    }
                    if (d & 2) != 0 {
                        blocks[blk].w[chunk][1] |= m;
                    }
                    if (d & 4) != 0 {
                        blocks[blk].w[chunk][2] |= m;
                    }
                    if (d & 8) != 0 {
                        blocks[blk].w[chunk][3] |= m;
                    }
                    if with_select && (counts[d] & 63) == 0 {
                        per_sym_sel[d].push(blk as u8);
                    }
                    counts[d] += 1;
                    buckets[d].push(sym);
                }
                let mut bucket_starts = [0u32; 16];
                let mut acc = 0u32;
                let mut next = Vec::with_capacity(k);
                for s in 0..16 {
                    bucket_starts[s] = acc;
                    acc += counts[s];
                    next.extend_from_slice(&buckets[s]);
                }
                let mut sel_off = [0u16; 17];
                let mut sel_blk = Vec::new();
                if with_select {
                    for s in 0..16 {
                        sel_off[s] = sel_blk.len() as u16;
                        sel_blk.extend_from_slice(&per_sym_sel[s]);
                    }
                    sel_off[16] = sel_blk.len() as u16;
                }
                (
                    Self {
                        width,
                        shift,
                        kind: Wm16LevelKind::Bits4 {
                            bucket_starts,
                            blocks,
                            sel_off,
                            sel_blk,
                        },
                    },
                    next,
                )
            }
            _ => unreachable!(),
        }
    }

    /// Return `(digit, next_pos_in_next_level)`.
    #[inline(always)]
    fn step_down(&self, pos: usize) -> (usize, usize) {
        match &self.kind {
            Wm16LevelKind::Bits1 { level } => {
                let (b, r1) = level.access_rank1(pos);
                let next = if b == 0 {
                    pos - r1
                } else {
                    level.zeros as usize + r1
                };
                (b as usize, next)
            }
            Wm16LevelKind::Bits2 {
                bucket_starts,
                blocks,
                ..
            } => {
                let blk = &blocks[pos >> 8];
                let chunk = (pos >> 6) & 3;
                let bit = pos & 63;
                let cw = blk.w[chunk];
                let b0 = ((cw[0] >> bit) & 1) as usize;
                let b1 = ((cw[1] >> bit) & 1) as usize;
                let d = b0 | (b1 << 1);
                let x0 = 0u64.wrapping_sub(1 - b0 as u64);
                let x1 = 0u64.wrapping_sub(1 - b1 as u64);
                let mut r = usize::from(blk.bases[d]);
                for j in 0..chunk {
                    let wj = blk.w[j];
                    r += ((wj[0] ^ x0) & (wj[1] ^ x1)).count_ones() as usize;
                }
                let mask = (1u64 << bit) - 1;
                r += ((cw[0] ^ x0) & (cw[1] ^ x1) & mask).count_ones() as usize;
                (d, bucket_starts[d] as usize + r)
            }
            Wm16LevelKind::Bits4 {
                bucket_starts,
                blocks,
                ..
            } => {
                let blk = &blocks[pos >> 8];
                let chunk = (pos >> 6) & 3;
                let bit = pos & 63;
                let cw = blk.w[chunk];
                let b0 = ((cw[0] >> bit) & 1) as usize;
                let b1 = ((cw[1] >> bit) & 1) as usize;
                let b2 = ((cw[2] >> bit) & 1) as usize;
                let b3 = ((cw[3] >> bit) & 1) as usize;
                let d = b0 | (b1 << 1) | (b2 << 2) | (b3 << 3);
                let x0 = 0u64.wrapping_sub(1 - b0 as u64);
                let x1 = 0u64.wrapping_sub(1 - b1 as u64);
                let x2 = 0u64.wrapping_sub(1 - b2 as u64);
                let x3 = 0u64.wrapping_sub(1 - b3 as u64);
                let mut r = usize::from(blk.bases[d]);
                for j in 0..chunk {
                    let wj = blk.w[j];
                    r += ((wj[0] ^ x0) & (wj[1] ^ x1) & (wj[2] ^ x2) & (wj[3] ^ x3)).count_ones()
                        as usize;
                }
                let mask = (1u64 << bit) - 1;
                r += ((cw[0] ^ x0) & (cw[1] ^ x1) & (cw[2] ^ x2) & (cw[3] ^ x3) & mask).count_ones()
                    as usize;
                (d, bucket_starts[d] as usize + r)
            }
        }
    }

    /// Climb up from `pos` in next level, given full symbol `sym`.
    #[inline(always)]
    fn step_up(&self, pos: usize, sym: usize) -> usize {
        match &self.kind {
            Wm16LevelKind::Bits1 { level } => {
                let z = level.zeros as usize;
                if pos < z {
                    level.select0(pos)
                } else {
                    level.select1(pos - z)
                }
            }
            Wm16LevelKind::Bits2 {
                bucket_starts,
                blocks,
                sel_off,
                sel_blk,
            } => {
                let d = (sym >> self.shift) & 3;
                let target = pos - bucket_starts[d] as usize;
                let mut bi = usize::from(sel_blk[usize::from(sel_off[d]) + (target >> 6)]);
                while bi + 1 < blocks.len() && usize::from(blocks[bi + 1].bases[d]) <= target {
                    bi += 1;
                }
                let blk = &blocks[bi];
                let mut rem = (target - usize::from(blk.bases[d])) as u32;
                let x0 = 0u64.wrapping_sub(1 - (d & 1) as u64);
                let x1 = 0u64.wrapping_sub(1 - ((d >> 1) & 1) as u64);
                for ch in 0..4 {
                    let wj = blk.w[ch];
                    let m = (wj[0] ^ x0) & (wj[1] ^ x1);
                    let c = m.count_ones();
                    if rem < c {
                        return (bi << 8) + (ch << 6) + select_in_u64(m, rem) as usize;
                    }
                    rem -= c;
                }
                unreachable!("select2 out of bounds");
            }
            Wm16LevelKind::Bits4 {
                bucket_starts,
                blocks,
                sel_off,
                sel_blk,
            } => {
                let d = (sym >> self.shift) & 15;
                let target = pos - bucket_starts[d] as usize;
                let mut bi = usize::from(sel_blk[usize::from(sel_off[d]) + (target >> 6)]);
                while bi + 1 < blocks.len() && usize::from(blocks[bi + 1].bases[d]) <= target {
                    bi += 1;
                }
                let blk = &blocks[bi];
                let mut rem = (target - usize::from(blk.bases[d])) as u32;
                let x0 = 0u64.wrapping_sub(1 - (d & 1) as u64);
                let x1 = 0u64.wrapping_sub(1 - ((d >> 1) & 1) as u64);
                let x2 = 0u64.wrapping_sub(1 - ((d >> 2) & 1) as u64);
                let x3 = 0u64.wrapping_sub(1 - ((d >> 3) & 1) as u64);
                for ch in 0..4 {
                    let wj = blk.w[ch];
                    let m = (wj[0] ^ x0) & (wj[1] ^ x1) & (wj[2] ^ x2) & (wj[3] ^ x3);
                    let c = m.count_ones();
                    if rem < c {
                        return (bi << 8) + (ch << 6) + select_in_u64(m, rem) as usize;
                    }
                    rem -= c;
                }
                unreachable!("select4 out of bounds");
            }
        }
    }

    fn byte_parts(&self) -> (usize, usize, usize) {
        match &self.kind {
            Wm16LevelKind::Bits1 { level } => (
                level.bits.len() * 8,
                level.rank256.len() * 2 + level.sel0_blk.len() + level.sel1_blk.len(),
                8,
            ),
            Wm16LevelKind::Bits2 {
                blocks, sel_blk, ..
            } => (blocks.len() * 64, blocks.len() * 8 + sel_blk.len() + 10, 20),
            Wm16LevelKind::Bits4 {
                blocks, sel_blk, ..
            } => (
                blocks.len() * 128,
                blocks.len() * 32 + sel_blk.len() + 34,
                68,
            ),
        }
    }
}

fn plan_wm16_widths(total_bits: u32) -> Vec<(u32, u32)> {
    // Returns `(shift, width)` MSB-first, using widths in {1, 2, 4}.
    let mut plan = Vec::new();
    let mut rem = total_bits;
    while rem > 0 {
        let w = match rem % 4 {
            0 => 4,
            3 => 2,
            2 => 2,
            1 => 1,
            _ => unreachable!(),
        };
        rem -= w;
        plan.push((rem, w));
    }
    plan
}

struct DerivedRankRevWm16 {
    n: usize,
    cycle_len: usize,
    k: usize,
    rule: PrimaryRule,
    levels: Vec<Wm16Level>,
    delta: Vec<u16>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedRankRevWm16 {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        let h = if dm.sigma <= 1 {
            0
        } else {
            (dm.sigma - 1).ilog2() + 1
        };
        let plan = plan_wm16_widths(h);
        let mut cur = dm.l_d.clone();
        let mut levels = Vec::with_capacity(plan.len());
        for (shift, width) in plan {
            let (lv, next) = Wm16Level::build(&cur, shift, width, false);
            levels.push(lv);
            cur = next;
        }
        let mut wm_start = vec![u16::MAX; dm.sigma];
        for (pos, &d) in cur.iter().enumerate() {
            if wm_start[d as usize] == u16::MAX {
                wm_start[d as usize] = pos as u16;
            }
        }
        let mut delta = vec![0u16; dm.sigma];
        for d in 0..dm.sigma {
            delta[d] = (dm.c_d[d] as u16).wrapping_sub(wm_start[d]);
        }
        let (spans, spelling, rule, extra_dummy_bytes) = dm.derived_order_dict(fixture, true);
        let mut code_bytes = 0usize;
        let mut support_bytes = delta.len() * 2;
        let mut meta_bytes = std::mem::size_of::<PrimaryRule>() + 24 + extra_dummy_bytes;
        for lv in &levels {
            let (cb, sb, mb) = lv.byte_parts();
            code_bytes += cb;
            support_bytes += sb;
            meta_bytes += mb;
        }
        Self {
            n: fixture.n,
            cycle_len: fixture.cycle_len,
            k: dm.k,
            rule,
            levels,
            delta,
            spans,
            spelling,
            breakdown: RoutingBreakdown {
                code_bytes,
                support_bytes,
                exception_meta_bytes: meta_bytes,
            },
        }
    }

    #[inline(always)]
    fn step_lf(&self, mut pos: usize) -> (usize, usize) {
        let mut d = 0usize;
        for lv in &self.levels {
            let (digit, next) = lv.step_down(pos);
            d = (d << lv.width) | digit;
            pos = next;
        }
        let next_r = (pos as u16).wrapping_add(self.delta[d]) as usize;
        (d, next_r)
    }
}

#[inline(never)]
fn consume_derived_rank_rev_wm16(rep: &DerivedRankRevWm16, out: &mut Vec<u8>) {
    let n = rep.n;
    let cycle_len = rep.cycle_len;
    out.resize(cycle_len, 0);
    let mut at = cycle_len;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let (d, next_r) = rep.step_lf(r);
                let sp = spans[d];
                r = next_r;
                copy_chunks_32_rev(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at == 0 {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32_rev(
                spelling,
                s1_span as u32 as usize,
                (s1_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_split as usize;
            let stop = r_dest as usize;
            for _ in 0..=rep.k {
                if at == 0 {
                    break;
                }
                if r == stop {
                    copy_chunks_32_rev(
                        spelling,
                        s2_span as u32 as usize,
                        (s2_span >> 32) as usize,
                        out,
                        &mut at,
                    );
                    break;
                }
                let (d, next_r) = rep.step_lf(r);
                let sp = spans[d];
                r = next_r;
                copy_chunks_32_rev(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32_rev(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    debug_assert_eq!(at, 0);
    repeat(n, out);
}

struct DerivedSelectWm16 {
    n: usize,
    k: usize,
    rule: PrimaryRule,
    b_f: BitRank64,
    levels: Vec<Wm16Level>,
    wm_start: Vec<u16>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedSelectWm16 {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        let h = if dm.sigma <= 1 {
            0
        } else {
            (dm.sigma - 1).ilog2() + 1
        };
        let plan = plan_wm16_widths(h);
        let mut cur = dm.l_d.clone();
        let mut levels = Vec::with_capacity(plan.len());
        for (shift, width) in plan {
            let (lv, next) = Wm16Level::build(&cur, shift, width, true);
            levels.push(lv);
            cur = next;
        }
        let mut wm_start = vec![u16::MAX; dm.sigma];
        for (pos, &d) in cur.iter().enumerate() {
            if wm_start[d as usize] == u16::MAX {
                wm_start[d as usize] = pos as u16;
            }
        }
        let f_starts: Vec<usize> = dm.c_d[..dm.sigma].iter().map(|&v| v as usize).collect();
        let b_f = BitRank64::from_positions(dm.k, &f_starts);
        let (spans, spelling, rule, extra_dummy_bytes) = dm.derived_order_dict(fixture, false);
        let mut code_bytes = 0usize;
        let mut support_bytes = b_f.bits_bytes() + b_f.rank_bytes() + wm_start.len() * 2;
        let mut meta_bytes = std::mem::size_of::<PrimaryRule>() + 24 + extra_dummy_bytes;
        for lv in &levels {
            let (cb, sb, mb) = lv.byte_parts();
            code_bytes += cb;
            support_bytes += sb;
            meta_bytes += mb;
        }
        Self {
            n: fixture.n,
            k: dm.k,
            rule,
            b_f,
            levels,
            wm_start,
            spans,
            spelling,
            breakdown: RoutingBreakdown {
                code_bytes,
                support_bytes,
                exception_meta_bytes: meta_bytes,
            },
        }
    }

    #[inline(always)]
    fn step_fl(&self, r: usize) -> (usize, usize) {
        let (d, q) = self.b_f.bucket_and_offset(r);
        let mut pos = usize::from(self.wm_start[d]) + q;
        for lv in self.levels.iter().rev() {
            pos = lv.step_up(pos, d);
        }
        (d, pos)
    }
}

#[inline(never)]
fn consume_derived_select_wm16(rep: &DerivedSelectWm16, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let (d, next_r) = rep.step_fl(r);
                let sp = spans[d];
                r = next_r;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at >= n {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32(
                spelling,
                s2_span as u32 as usize,
                (s2_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_dest as usize;
            let stop = r_split as usize;
            for _ in 0..=rep.k {
                if at >= n {
                    break;
                }
                if r == stop {
                    copy_chunks_32(
                        spelling,
                        s1_span as u32 as usize,
                        (s1_span >> 32) as usize,
                        out,
                        &mut at,
                    );
                    break;
                }
                let (d, next_r) = rep.step_fl(r);
                let sp = spans[d];
                r = next_r;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Unified ArmBundle for interleaved same-run timing
// ---------------------------------------------------------------------------

enum ArmData {
    PackedEdges(Vec<FlatSpanMap>),
    DerivedSelectRle(Vec<DerivedSelectRle>),
    DerivedSelectRleU8(Vec<DerivedSelectRleU8>),
    DerivedSelectWm16(Vec<DerivedSelectWm16>),
    DerivedSelectWm2(Vec<DerivedSelectWm2>),
    DerivedRankRevRle(Vec<DerivedRankRevRle>),
    DerivedRankRevRleU8(Vec<DerivedRankRevRleU8>),
    DerivedRankRevWm16(Vec<DerivedRankRevWm16>),
    DerivedRankRevWm2(Vec<DerivedRankRevWm2>),
    CtrlOpen4(Vec<Inline16Map>),
    MoveSoa10(Vec<MoveD1Soa10>),
    MoveBr(Vec<MoveD1Soa10>),
    MoveP64(Vec<MoveD1P64>),
    MoveP64Src(Vec<MoveD1P64>),
    MoveUnbal(Vec<MoveUnbalLoop>),
    MoveFf1Dst(Vec<MoveFf1>),
    MoveFf1Src(Vec<MoveFf1>),
    MoveFf1StructSrc(Vec<MoveFf1>),
}

struct ArmBundle {
    name: &'static str,
    data: ArmData,
    routing_bytes: usize,
    dict_bytes: usize,
    breakdown: RoutingBreakdown,
    visits: u64,
    dep_loads_per_anchor: f64,
}

impl ArmBundle {
    fn len(&self) -> usize {
        match &self.data {
            ArmData::PackedEdges(v) => v.len(),
            ArmData::DerivedSelectRle(v) => v.len(),
            ArmData::DerivedSelectRleU8(v) => v.len(),
            ArmData::DerivedSelectWm16(v) => v.len(),
            ArmData::DerivedSelectWm2(v) => v.len(),
            ArmData::DerivedRankRevRle(v) => v.len(),
            ArmData::DerivedRankRevRleU8(v) => v.len(),
            ArmData::DerivedRankRevWm16(v) => v.len(),
            ArmData::DerivedRankRevWm2(v) => v.len(),
            ArmData::CtrlOpen4(v) => v.len(),
            ArmData::MoveSoa10(v) | ArmData::MoveBr(v) => v.len(),
            ArmData::MoveP64(v) | ArmData::MoveP64Src(v) => v.len(),
            ArmData::MoveUnbal(v) => v.len(),
            ArmData::MoveFf1Dst(v) | ArmData::MoveFf1Src(v) | ArmData::MoveFf1StructSrc(v) => {
                v.len()
            }
        }
    }

    fn consume_one(&self, idx: usize, out: &mut Vec<u8>) {
        match &self.data {
            ArmData::PackedEdges(v) => consume_flat_c32_1lane(&v[idx], out),
            ArmData::DerivedSelectRle(v) => consume_derived_select_rle(&v[idx], out),
            ArmData::DerivedSelectRleU8(v) => consume_derived_select_rle_u8(&v[idx], out),
            ArmData::DerivedSelectWm16(v) => consume_derived_select_wm16(&v[idx], out),
            ArmData::DerivedSelectWm2(v) => consume_derived_select_wm2(&v[idx], out),
            ArmData::DerivedRankRevRle(v) => consume_derived_rank_rev_rle(&v[idx], out),
            ArmData::DerivedRankRevRleU8(v) => consume_derived_rank_rev_rle_u8(&v[idx], out),
            ArmData::DerivedRankRevWm16(v) => consume_derived_rank_rev_wm16(&v[idx], out),
            ArmData::DerivedRankRevWm2(v) => consume_derived_rank_rev_wm2(&v[idx], out),
            ArmData::CtrlOpen4(v) => consume_inline16_orig_4lane(&v[idx], out),
            ArmData::MoveSoa10(v) => consume_move_d1_soa10(&v[idx], out),
            ArmData::MoveBr(v) => consume_move_d1_br(&v[idx], out),
            ArmData::MoveP64(v) => consume_move_d1_p64(&v[idx], out),
            ArmData::MoveP64Src(v) => consume_move_d1_p64src(&v[idx], out),
            ArmData::MoveUnbal(v) => consume_move_unbal_loop(&v[idx], out),
            ArmData::MoveFf1Dst(v) => consume_move_ff1_dst(&v[idx], out),
            ArmData::MoveFf1Src(v) => consume_move_ff1_src(&v[idx], out),
            ArmData::MoveFf1StructSrc(v) => consume_move_ff1_struct_src(&v[idx], out),
        }
    }
}

// ---------------------------------------------------------------------------
// Synthetic exactness suite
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

fn ebwt_multi_cycle(texts: &[&[u8]]) -> (Vec<u8>, Vec<usize>) {
    let mut rots: Vec<(usize, usize)> = Vec::new();
    for (ti, t) in texts.iter().enumerate() {
        for off in 0..t.len() {
            rots.push((ti, off));
        }
    }
    let max_cmp = texts.iter().map(|t| t.len()).max().unwrap_or(1) * 2 + 4;
    rots.sort_by(|&(ta, oa), &(tb, ob)| {
        let a = texts[ta];
        let b = texts[tb];
        for step in 0..max_cmp {
            let ca = a[(oa + step) % a.len()];
            let cb = b[(ob + step) % b.len()];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        (ta, oa).cmp(&(tb, ob))
    });
    let mut l = Vec::with_capacity(rots.len());
    let mut starts = vec![0usize; texts.len()];
    for (idx, &(ti, off)) in rots.iter().enumerate() {
        let t = texts[ti];
        if off == 0 {
            starts[ti] = idx;
        }
        l.push(t[(off + t.len() - 1) % t.len()]);
    }
    (l, starts)
}

fn run_synthetic_exactness() {
    verify_select_in_u64();

    let mut fixtures: Vec<(String, Vec<u8>, usize)> = Vec::new();
    let base_texts: Vec<(&str, Vec<u8>)> = vec![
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
        {
            let mut dense = Vec::with_capacity(2048);
            let mut st = 0x1234_5678u32;
            for _ in 0..2048 {
                st = st.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                dense.push((st >> 24) as u8);
            }
            ("dense_lcg", dense)
        },
        {
            let mut lb = Vec::new();
            for len in 1..=96usize {
                lb.extend_from_slice(b"###");
                for k in 0..len {
                    lb.push(b'a' + ((len + k) % 26) as u8);
                }
            }
            ("long_boundary", lb)
        },
    ];
    for (name, text) in base_texts {
        let (l, orig_ptr) = bwt_forward_text(&text);
        fixtures.push((name.to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"abc1abc2abc3abc4abc5abc6abc7abc8abc9");
        fixtures.push(("case1_inside".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"!zzzabc1abc2abc3abc4abc5abc6abc7abc8");
        fixtures.push(("case2_outside_before".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"~zzzabc1abc2abc3abc4abc5abc6abc7abc8");
        fixtures.push(("case2_outside_after".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"xyzabc");
        fixtures.push(("case2_single_hit".to_string(), l, orig_ptr));
    }
    {
        let (l, starts) =
            ebwt_multi_cycle(&[b"abc1abc2abc3abc4abc5abc6abc7abc8", b"defghijklmnop"]);
        fixtures.push((
            "case3_multicycle_disjoint".to_string(),
            l.clone(),
            starts[1],
        ));
        fixtures.push(("multicycle_meeting".to_string(), l, starts[0]));
    }
    {
        let (l, starts) = ebwt_multi_cycle(&[b"abc1abc2abc3abc4", b"abc5abc6abc7xyz"]);
        fixtures.push(("multicycle_both_hit".to_string(), l, starts[1]));
    }

    let mut case_counts = [0usize; 3];
    let mut checks = 0usize;
    let mut out = Vec::new();
    for (name, l, orig_ptr) in &fixtures {
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        let mut tv = TVector::default();
        build(l, &counts, &mut tv);
        let mut expected = Vec::new();
        walk(&tv, *orig_ptr as u32, &mut expected);

        let geom = build_geom(l);
        let mask = build_interval_mask(geom.top1_3gram, n, *orig_ptr);
        let mask_open = build_l_le_16_mask(&geom, n, *orig_ptr);
        let fixture = FlatSpanMap::from_mask(&geom, n, *orig_ptr, &mask, INLINE32);
        let open4 = Inline16Map::from_mask(&geom, n, *orig_ptr, &mask_open);
        let dm = DerivedModel::build(&geom, n, *orig_ptr, &fixture);
        dm.verify_against_fixture(&fixture);

        let sel_rle = DerivedSelectRle::build(&dm, &fixture);
        let sel_rle_u8 = DerivedSelectRleU8::build(&dm, &fixture);
        let sel_wm16 = DerivedSelectWm16::build(&dm, &fixture);
        let sel_wm2 = DerivedSelectWm2::build(&dm, &fixture);
        let rev_rle = DerivedRankRevRle::build(&dm, &fixture);
        let rev_rle_u8 = DerivedRankRevRleU8::build(&dm, &fixture);
        let rev_wm16 = DerivedRankRevWm16::build(&dm, &fixture);
        let rev_wm2 = DerivedRankRevWm2::build(&dm, &fixture);

        let mut check_arm = |arm_name: &str, f: &dyn Fn(&mut Vec<u8>)| {
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            f(&mut out);
            assert_eq!(out, expected, "synthetic mismatch on {name}/{arm_name}");
            checks += 1;
        };
        check_arm("packed_edges", &|o| consume_flat_c32_1lane(&fixture, o));
        check_arm("derived_select_rle", &|o| {
            consume_derived_select_rle(&sel_rle, o)
        });
        check_arm("derived_select_rle_u8", &|o| {
            consume_derived_select_rle_u8(&sel_rle_u8, o)
        });
        check_arm("derived_select_wm16", &|o| {
            consume_derived_select_wm16(&sel_wm16, o)
        });
        check_arm("derived_select_wm2", &|o| {
            consume_derived_select_wm2(&sel_wm2, o)
        });
        check_arm("derived_rank_rev_rle", &|o| {
            consume_derived_rank_rev_rle(&rev_rle, o)
        });
        check_arm("derived_rank_rev_rle_u8", &|o| {
            consume_derived_rank_rev_rle_u8(&rev_rle_u8, o)
        });
        check_arm("derived_rank_rev_wm16", &|o| {
            consume_derived_rank_rev_wm16(&rev_wm16, o)
        });
        check_arm("derived_rank_rev_wm2", &|o| {
            consume_derived_rank_rev_wm2(&rev_wm2, o)
        });
        check_arm("ctrl_open_fwd_4lane", &|o| {
            consume_inline16_orig_4lane(&open4, o)
        });
        let mv = MoveD1Soa10::build(&dm, &fixture);
        check_arm("move_d1_soa10", &|o| consume_move_d1_soa10(&mv, o));
        check_arm("move_d1_br", &|o| consume_move_d1_br(&mv, o));
        let mp = MoveD1P64::build(&dm, &fixture).expect("p64 constructible on synthetic");
        check_arm("move_d1_p64", &|o| consume_move_d1_p64(&mp, o));
        check_arm("move_d1_p64src", &|o| consume_move_d1_p64src(&mp, o));
        let mu = MoveUnbalLoop::build(&dm, &fixture);
        check_arm("move_unbal_loop", &|o| consume_move_unbal_loop(&mu, o));
        for &pol in &Ff1Policy::ALL {
            let mf = MoveFf1::build(&dm, &fixture, pol)
                .unwrap_or_else(|| panic!("ff1 {:?} constructible on synthetic {name}", pol));
            check_arm("move_ff1_dst", &|o| consume_move_ff1_dst(&mf, o));
            check_arm("move_ff1_src", &|o| consume_move_ff1_src(&mf, o));
            check_arm("move_ff1_struct_src", &|o| {
                consume_move_ff1_struct_src(&mf, o)
            });
        }

        match dm.pcase {
            PrimaryCase::Inside => case_counts[0] += 1,
            PrimaryCase::OutsideMeeting => case_counts[1] += 1,
            PrimaryCase::OutsideDisjoint => case_counts[2] += 1,
        }
    }
    assert!(case_counts[0] >= 1 && case_counts[1] >= 1 && case_counts[2] >= 1);
    eprintln!(
        "synthetic exactness: {checks}/{checks} PASS ({} fixtures x 27 arms; Inside={}, OutsideMeeting={}, OutsideDisjoint={})",
        fixtures.len(),
        case_counts[0],
        case_counts[1],
        case_counts[2]
    );
}

// ---------------------------------------------------------------------------
// Corpus loading and timing helpers
// ---------------------------------------------------------------------------

struct BlockData {
    n: usize,
    orig_ptr: usize,
    geom: BlockGeom,
    expected: Vec<u8>,
}

fn load_wikidata_heldout(path: &str) -> Vec<BlockData> {
    let raw = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut all = Vec::new();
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
        if open_admitted {
            let mut expected = Vec::with_capacity(n);
            build(&l_buf, &counts, &mut tv);
            walk(&tv, blk.orig_ptr, &mut expected);
            let geom = build_geom(&l_buf);
            all.push(BlockData {
                n,
                orig_ptr: blk.orig_ptr as usize,
                geom,
                expected,
            });
        }
        syms = blk.syms;
    }

    assert_eq!(total_blocks, 431, "expected 431 total wikidata blocks");
    assert_eq!(all.len(), 233, "expected 233 primary wikidata blocks");
    let heldout = all.split_off(TRAIN_SPLIT_BLOCKS);
    assert_eq!(heldout.len(), 116, "expected 116 held-out wikidata blocks");
    let total_bytes: usize = heldout.iter().map(|b| b.n).sum();
    assert_eq!(total_bytes, 104_398_845, "held-out byte count mismatch");
    heldout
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

fn main() {
    part_a_runner::run();
}

#[allow(dead_code)]
fn _legacy_main() {
    let args: Vec<String> = std::env::args().collect();
    let mut wikidata_path = String::new();
    let mut repeats = 7usize;
    let mut build_tag = "baseline".to_string();
    let mut raw_out_path = String::new();
    let mut census_out_path = String::new();

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--wikidata" => {
                i += 1;
                wikidata_path = args[i].clone();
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
            "--census-out" => {
                i += 1;
                census_out_path = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    run_synthetic_exactness();

    if wikidata_path.is_empty() {
        return;
    }

    let blocks = load_wikidata_heldout(&wikidata_path);
    let n_tot: usize = blocks.iter().map(|b| b.n).sum();

    let mut packed_items = Vec::with_capacity(blocks.len());
    let mut sel_rle_u8_items = Vec::with_capacity(blocks.len());
    let mut soa_items = Vec::with_capacity(blocks.len());
    let mut br_items = Vec::with_capacity(blocks.len());
    let mut p64_items: Vec<MoveD1P64> = Vec::with_capacity(blocks.len());
    let mut p64src_items: Vec<MoveD1P64> = Vec::with_capacity(blocks.len());
    let mut p64_ok = true;
    let mut unbal_items = Vec::with_capacity(blocks.len());
    let mut open4_items = Vec::with_capacity(blocks.len());

    let mut census_lines = vec![
        "block\tn\tpcase\tk\tsigma\truns_L_D\tB0\tB_d1\tsplits_d1\tpasses_d1\tB_p64\tsplits_p64\tpasses_p64\tunbal_ff_max\tff0\tff1\tff2\tpacked_B\tsel_rle_u8_B\tsoa10_B\tp64_B\tunbal_B\tdict_B".to_string()
    ];

    let mut case_counts = [0usize; 3];
    let mut tot_k = 0u64;
    let mut tot_runs = 0u64;
    let mut tot_b_d1 = 0u64;
    let mut tot_b_p64 = 0u64;
    let mut tot_ff = [0u64; 3];
    let mut unbal_ff_max = 0u32;

    for (bi, b) in blocks.iter().enumerate() {
        let mask_top3 = build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr);
        let mask_open = build_l_le_16_mask(&b.geom, b.n, b.orig_ptr);
        let fixture = FlatSpanMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask_top3, INLINE32);
        let open4 = Inline16Map::from_mask(&b.geom, b.n, b.orig_ptr, &mask_open);
        let dm = DerivedModel::build(&b.geom, b.n, b.orig_ptr, &fixture);
        dm.verify_against_fixture(&fixture);

        match dm.pcase {
            PrimaryCase::Inside => case_counts[0] += 1,
            PrimaryCase::OutsideMeeting => case_counts[1] += 1,
            PrimaryCase::OutsideDisjoint => case_counts[2] += 1,
        }

        let sel_rle_u8 = DerivedSelectRleU8::build(&dm, &fixture);
        let soa = MoveD1Soa10::build(&dm, &fixture);
        let br = MoveD1Soa10::build(&dm, &fixture);
        let p64 = MoveD1P64::build(&dm, &fixture);
        let p64src = MoveD1P64::build(&dm, &fixture);
        let unbal = MoveUnbalLoop::build(&dm, &fixture);
        let ff = soa.ff_histogram();
        for i in 0..3 {
            tot_ff[i] += ff[i];
        }
        unbal_ff_max = unbal_ff_max.max(unbal.ff_max);
        tot_k += dm.k as u64;
        tot_runs += dm.runs_l_d as u64;
        tot_b_d1 += soa.stats.b_bal as u64;
        let (pb, ps, pp, pbytes) = match &p64 {
            Some(m) => (
                m.stats.b_bal.to_string(),
                m.stats.splits.to_string(),
                m.stats.passes.to_string(),
                m.breakdown.total().to_string(),
            ),
            None => ("NC".into(), "NC".into(), "NC".into(), "NC".into()),
        };
        if let Some(m) = &p64 {
            tot_b_p64 += m.stats.b_bal as u64;
        }

        census_lines.push(format!(
            "{bi}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{pb}\t{ps}\t{pp}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{pbytes}\t{}\t{}",
            b.n,
            dm.pcase,
            dm.k,
            dm.sigma,
            dm.runs_l_d,
            soa.stats.b0,
            soa.stats.b_bal,
            soa.stats.splits,
            soa.stats.passes,
            unbal.ff_max,
            ff[0],
            ff[1],
            ff[2],
            fixture.struct_bytes(),
            sel_rle_u8.breakdown.total(),
            soa.breakdown.total(),
            unbal.breakdown.total(),
            fixture.dict_bytes(),
        ));

        packed_items.push(fixture);
        sel_rle_u8_items.push(sel_rle_u8);
        soa_items.push(soa);
        br_items.push(br);
        match (p64, p64src) {
            (Some(m), Some(ms)) => {
                p64_items.push(m);
                p64src_items.push(ms);
            }
            _ => p64_ok = false,
        }
        unbal_items.push(unbal);
        open4_items.push(open4);
    }

    if !census_out_path.is_empty() {
        std::fs::write(&census_out_path, census_lines.join("\n") + "\n")
            .unwrap_or_else(|e| panic!("write {census_out_path}: {e}"));
    }

    let ff_tot: u64 = tot_ff.iter().sum();
    eprintln!(
        "[wikidata] structure: Inside={}, OutsideMeeting={}, OutsideDisjoint={}; k={tot_k}, r_D={tot_runs}, B_d1={tot_b_d1} ({:.4}x r_D), B_p64={tot_b_p64} ({:.4}x r_D, constructible={p64_ok}), unbal_ff_max={unbal_ff_max}; d1 walk ff 0/1/2 = {}/{}/{} ({:.2}% / {:.2}% / {:.2}%)",
        case_counts[0],
        case_counts[1],
        case_counts[2],
        tot_b_d1 as f64 / tot_runs as f64,
        tot_b_p64 as f64 / tot_runs as f64,
        tot_ff[0],
        tot_ff[1],
        tot_ff[2],
        100.0 * tot_ff[0] as f64 / ff_tot as f64,
        100.0 * tot_ff[1] as f64 / ff_tot as f64,
        100.0 * tot_ff[2] as f64 / ff_tot as f64,
    );

    let sum_bd = |iter: Box<dyn Iterator<Item = RoutingBreakdown> + '_>| -> RoutingBreakdown {
        let mut tot = RoutingBreakdown::default();
        for x in iter {
            tot.add(x);
        }
        tot
    };

    let packed_struct: usize = packed_items.iter().map(FlatSpanMap::struct_bytes).sum();
    let packed_dict: usize = packed_items.iter().map(FlatSpanMap::dict_bytes).sum();
    let packed_visits: u64 = packed_items.iter().map(|x| x.visits).sum();
    let packed_bd = RoutingBreakdown::default();
    let sel_rle_u8_bd = sum_bd(Box::new(sel_rle_u8_items.iter().map(|x| x.breakdown)));
    let soa_bd = sum_bd(Box::new(soa_items.iter().map(|x| x.breakdown)));
    let p64_bd = sum_bd(Box::new(p64_items.iter().map(|x| x.breakdown)));
    let unbal_bd = sum_bd(Box::new(unbal_items.iter().map(|x| x.breakdown)));
    let open4_struct: usize = open4_items.iter().map(Inline16Map::struct_bytes).sum();
    let open4_dict: usize = open4_items.iter().map(Inline16Map::dict_bytes).sum();
    let open4_visits: u64 = open4_items.iter().map(|x| x.visits).sum();
    let ff_mean = (tot_ff[1] + 2 * tot_ff[2]) as f64 / ff_tot as f64;

    let mut arms = vec![
        ArmBundle {
            name: "packed_edges",
            routing_bytes: packed_struct,
            dict_bytes: packed_dict,
            breakdown: packed_bd,
            visits: packed_visits,
            dep_loads_per_anchor: 1.0,
            data: ArmData::PackedEdges(packed_items),
        },
        ArmBundle {
            name: "derived_select_rle_u8",
            routing_bytes: sel_rle_u8_bd.total(),
            dict_bytes: packed_dict,
            breakdown: sel_rle_u8_bd,
            visits: packed_visits,
            dep_loads_per_anchor: 2.0,
            data: ArmData::DerivedSelectRleU8(sel_rle_u8_items),
        },
        ArmBundle {
            name: "move_d1_soa10",
            routing_bytes: soa_bd.total(),
            dict_bytes: packed_dict,
            breakdown: soa_bd,
            visits: packed_visits,
            dep_loads_per_anchor: 1.0,
            data: ArmData::MoveSoa10(soa_items),
        },
        ArmBundle {
            name: "move_d1_br",
            routing_bytes: soa_bd.total(),
            dict_bytes: packed_dict,
            breakdown: soa_bd,
            visits: packed_visits,
            dep_loads_per_anchor: 1.0,
            data: ArmData::MoveBr(br_items),
        },
        ArmBundle {
            name: "move_unbal_loop",
            routing_bytes: unbal_bd.total(),
            dict_bytes: packed_dict,
            breakdown: unbal_bd,
            visits: packed_visits,
            dep_loads_per_anchor: 1.0 + ff_mean,
            data: ArmData::MoveUnbal(unbal_items),
        },
        ArmBundle {
            name: "ctrl_open_fwd_4lane",
            routing_bytes: open4_struct,
            dict_bytes: open4_dict,
            breakdown: RoutingBreakdown::default(),
            visits: open4_visits,
            dep_loads_per_anchor: 1.0,
            data: ArmData::CtrlOpen4(open4_items),
        },
    ];
    if p64_ok {
        arms.insert(
            4,
            ArmBundle {
                name: "move_d1_p64",
                routing_bytes: p64_bd.total(),
                dict_bytes: packed_dict,
                breakdown: p64_bd,
                visits: packed_visits,
                dep_loads_per_anchor: 1.0,
                data: ArmData::MoveP64(p64_items),
            },
        );
        arms.insert(
            5,
            ArmBundle {
                name: "move_d1_p64src",
                routing_bytes: p64_bd.total(),
                dict_bytes: packed_dict,
                breakdown: p64_bd,
                visits: packed_visits,
                dep_loads_per_anchor: 1.0,
                data: ArmData::MoveP64Src(p64src_items),
            },
        );
    } else {
        eprintln!(
            "[wikidata] move_d1_p64: NOT CONSTRUCTIBLE under registered field widths / pass cap"
        );
    }

    // Full byte-exact decode verification for EVERY arm on ALL 116 held-out blocks BEFORE timing.
    let max_n = blocks.iter().map(|b| b.n).max().unwrap_or(0);
    let mut out = Vec::with_capacity(max_n + INLINE32);
    let mut checked = 0usize;
    for arm in &arms {
        for (bi, b) in blocks.iter().enumerate() {
            out.clear();
            out.resize(b.n + INLINE32, 0xA5);
            arm.consume_one(bi, &mut out);
            assert_eq!(
                out, b.expected,
                "wikidata decode mismatch arm={} block={bi}",
                arm.name
            );
            checked += 1;
        }
    }
    eprintln!(
        "[wikidata] full decode exactness: {checked}/{checked} PASS (116 blocks x {} arms)",
        arms.len()
    );

    // Interleaved order-reversed timing: 7 repeats, warm and 64 MiB-evict (cold)
    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];
    let mut warm_samples = vec![vec![0.0f64; repeats]; arms.len()];
    let mut cold_samples = vec![vec![0.0f64; repeats]; arms.len()];
    let mut raw_lines = vec!["build\tmode\trepeat\tarm\tms".to_string()];

    eprintln!(
        "[wikidata] start timing (build={build_tag}, {} arms, 116 blocks, {n_tot} B, {repeats} repeats), loadavg: {}",
        arms.len(),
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
                "{build_tag}\twarm\t{}\t{}\t{w:.4}",
                r + 1,
                arms[idx].name
            ));
        }
        for &idx in &order {
            let c = measure_cold_pass(&arms[idx], &mut out, &mut flush_buf);
            cold_samples[idx][r] = c;
            raw_lines.push(format!(
                "{build_tag}\tcold\t{}\t{}\t{c:.4}",
                r + 1,
                arms[idx].name
            ));
        }
        eprintln!(
            "[wikidata] repeat {}/{repeats} done, loadavg: {}",
            r + 1,
            read_loadavg()
        );
    }

    if !raw_out_path.is_empty() {
        std::fs::write(&raw_out_path, raw_lines.join("\n") + "\n")
            .unwrap_or_else(|e| panic!("write {raw_out_path}: {e}"));
    }

    // Validity strictly on `packed_edges` (arm 0): max / min <= 1.25 per cell
    let (pw_med, pw_min, pw_max) = median_min_max(&warm_samples[0]);
    let (pc_med, pc_min, pc_max) = median_min_max(&cold_samples[0]);
    let warm_spread = pw_max / pw_min;
    let cold_spread = pc_max / pc_min;
    let warm_valid = warm_spread <= 1.25;
    let cold_valid = cold_spread <= 1.25;
    eprintln!(
        "[wikidata] validity (packed_edges): warm_spread={warm_spread:.4} ({pw_min:.3}..{pw_max:.3}, valid={warm_valid}), cold_spread={cold_spread:.4} ({pc_min:.3}..{pc_max:.3}, valid={cold_valid})"
    );

    println!(
        "build\tarm\tvisits\trouting_B\trouting_ratio\tcode_B\tsupport_B\texc_meta_B\tcode_bpa\tdict_B\tfull_B\tdep_loads\twarm_med_ms\twarm_min_ms\twarm_max_ms\twarm_ratio\twarm_valid\tcold_med_ms\tcold_min_ms\tcold_max_ms\tcold_ratio\tcold_valid\twarm_vs_u8\tcold_vs_u8\twarm_paired_vs_packed\tcold_paired_vs_packed\twarm_paired_vs_u8\tcold_paired_vs_u8"
    );
    let (uw_med, _, _) = median_min_max(&warm_samples[1]);
    let (uc_med, _, _) = median_min_max(&cold_samples[1]);
    let paired = |a: &[f64], b: &[f64]| -> f64 {
        let r: Vec<f64> = a.iter().zip(b).map(|(x, y)| x / y).collect();
        median_min_max(&r).0
    };

    for (idx, arm) in arms.iter().enumerate() {
        let (wm, wmin, wmax) = median_min_max(&warm_samples[idx]);
        let (cm, cmin, cmax) = median_min_max(&cold_samples[idx]);
        let routing_ratio = arm.routing_bytes as f64 / packed_struct as f64;
        let code_bpa = (arm.breakdown.code_bytes as f64 * 8.0) / tot_k as f64;
        println!(
            "{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{:.2}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
            build_tag,
            arm.name,
            arm.visits,
            arm.routing_bytes,
            routing_ratio,
            arm.breakdown.code_bytes,
            arm.breakdown.support_bytes,
            arm.breakdown.exception_meta_bytes,
            code_bpa,
            arm.dict_bytes,
            arm.routing_bytes + arm.dict_bytes,
            arm.dep_loads_per_anchor,
            wm,
            wmin,
            wmax,
            wm / pw_med,
            if warm_valid { "VALID" } else { "VOID" },
            cm,
            cmin,
            cmax,
            cm / pc_med,
            if cold_valid { "VALID" } else { "VOID" },
            wm / uw_med,
            cm / uc_med,
            paired(&warm_samples[idx], &warm_samples[0]),
            paired(&cold_samples[idx], &cold_samples[0]),
            paired(&warm_samples[idx], &warm_samples[1]),
            paired(&cold_samples[idx], &cold_samples[1]),
        );
    }
}
