#![allow(dead_code)]
//! First exact online constructors for `top_3gram_flat_c32_1lane`:
//!   - Shared O(r) run-space exact top-3-gram discovery (zero FL, zero F_byte)
//!   - `v0_fl_chase`: direct packed-FL online baseline with flat open-addressing WordTable
//!   - `v1_back_trie`: zero-FL, zero-HashMap packed-u64 L-run backward-LF affine-segment trie
//!   - `v2_back_trie_mlp4`: `v1_back_trie` + 4-way software-pipelined singleton MLP chase
//!   - `v3_level_bwt`: level-synchronous backward trie in BWT order (protocol-v3.md)
//!
//! Standalone probe: `#![forbid(unsafe_code)]`, zero edits to `src/`.

use crate::open_core::maximal;
use std::time::Instant;

pub const INLINE32: usize = 32;
pub const MAX_BLOCK_N: usize = 0xF_FFFF; // 20-bit row index (bzip2 max is 900,000)
const ROW_MASK: u32 = 0xF_FFFF;
const BUCKET_SHIFT: u32 = 5; // 32-row coarse stride (~112 KiB for 900k block, L2-hot)
const MLP4_BATCH: usize = 32;

// ---------------------------------------------------------------------------
// Exact FlatSpanMap representation and 1-lane c32 consumer (matching #2109)
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct FlatSpanMap {
    pub n: usize,
    pub mark: u32,
    pub bits: u32,
    pub l3: u32,
    pub r3: u32,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
}

impl FlatSpanMap {
    pub fn clear(&mut self) {
        self.n = 0;
        self.mark = 0;
        self.bits = 1;
        self.l3 = 0;
        self.r3 = 0;
        self.edges.clear();
        self.extra.clear();
        self.spans.clear();
        self.spelling.clear();
    }

    pub fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4
    }

    pub fn dict_bytes(&self) -> usize {
        self.spans.len() * 8 + self.spelling.len()
    }

    pub fn total_bytes(&self) -> usize {
        self.struct_bytes() + self.dict_bytes()
    }

    /// Walks the marked orbit to collect structural metrics (visits, distinct used words, U_1).
    pub fn orbit_metrics(&self) -> (u64, u64, u64, u64) {
        let m = self.edges.len();
        if m == 0 || self.n == 0 {
            return (0, 0, 0, 0);
        }
        let mask = (1u32 << self.bits) - 1;
        let mut freq = vec![0u32; self.spans.len()];
        let mut j = self.mark;
        let mut at = 0usize;
        let mut visits = 0u64;
        for _ in 0..m {
            let edge = self.edges[j as usize];
            let code = if self.extra.is_empty() {
                (edge >> self.bits) as usize
            } else {
                self.extra[j as usize] as usize
            };
            let wl = (self.spans[code] >> 32) as usize;
            freq[code] += 1;
            visits += 1;
            at += wl;
            j = edge & mask;
            if j == self.mark || at >= self.n {
                break;
            }
        }
        let mut distinct = 0u64;
        let mut u1_vis = 0u64;
        let mut u1_bytes = 0u64;
        for (code, &cnt) in freq.iter().enumerate() {
            if cnt == 0 {
                continue;
            }
            distinct += 1;
            let wl = self.spans[code] >> 32;
            if cnt == 1 && wl > 1 {
                u1_vis += 1;
                u1_bytes += wl;
            }
        }
        (visits, distinct, u1_vis, u1_bytes)
    }

    /// Returns `(next_anchor, word_slice)` for anchor `u`.
    pub fn edge_at(&self, u: usize) -> (u32, &[u8]) {
        let mask = (1u32 << self.bits) - 1;
        let edge = self.edges[u];
        let code = if self.extra.is_empty() {
            (edge >> self.bits) as usize
        } else {
            self.extra[u] as usize
        };
        let sp = self.spans[code];
        let start = sp as u32 as usize;
        let len = (sp >> 32) as usize;
        (edge & mask, &self.spelling[start..start + len])
    }
}

#[inline(always)]
pub(crate) fn repeat(n: usize, out: &mut Vec<u8>) {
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
pub(crate) fn copy_chunks_32(src: &[u8], mut s: usize, len: usize, dst: &mut [u8], at: &mut usize) {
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

/// Exact 1-lane 32-byte chunk consumer matching `kgram-flat-frontier/src/main.rs`.
#[inline(never)]
pub fn consume_flat_c32_1lane(rep: &FlatSpanMap, out: &mut Vec<u8>) {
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
// Phase timings and reusable scratch (full cost accounting)
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
pub struct PhaseTimings {
    pub discover_ns: u64,
    pub table_ns: u64,
    pub prop_ns: u64,
    pub pad_ns: u64,
    pub emit_ns: u64,
}

impl PhaseTimings {
    pub fn add(&mut self, o: PhaseTimings) {
        self.discover_ns += o.discover_ns;
        self.table_ns += o.table_ns;
        self.prop_ns += o.prop_ns;
        self.pad_ns += o.pad_ns;
        self.emit_ns += o.emit_ns;
    }
    pub fn total_c_ns(&self) -> u64 {
        self.discover_ns + self.table_ns + self.prop_ns + self.pad_ns
    }
}

#[derive(Default, Clone, Copy)]
pub struct ConstructStats {
    pub timings: PhaseTimings,
    pub peak_scratch_bytes: usize,
    pub declined: bool,
    pub singleton_steps: u64,
    pub multi_nodes: u64,
    pub pieces: u64,
    pub levels: u64,
}

#[derive(Clone, Copy)]
struct Seg {
    lo: u32,
    hi: u32,
    dst: u32,
}

#[derive(Clone, Copy)]
struct ChildNode {
    seg: Seg,
    next: u32,
}

#[derive(Clone, Copy)]
struct DfsFrame {
    byte: u8,
    has_byte: bool,
    depth: u32,
    seg_start: u32,
    seg_end: u32,
}

#[derive(Clone, Copy)]
struct PendingSingleton {
    x: u32,
    dst: u32,
    suf_start: u32,
    suf_len: u32,
}

#[derive(Default)]
struct MlpLane {
    active: bool,
    x: u32,
    dst: u32,
    suf_start: u32,
    suf_len: u32,
    walked: Vec<u8>,
}

pub struct ConstructScratch {
    // Shared Phase-1 run buffers
    pub(crate) run_pos: Vec<u32>,
    pub(crate) run_byte: Vec<u8>,
    two_grams: Vec<Vec<u32>>,
    touched: Vec<u8>,
    // v0_fl_chase buffers
    fl_packed: Vec<u32>,
    word_tmp: Vec<u8>,
    word_ht: Vec<u32>,
    word_ht_hashes: Vec<u64>,
    // v1/v2 run-space buffers
    runs: Vec<u64>,
    bucket_run: Vec<u32>,
    word_stack: Vec<u8>,
    seg_pool: Vec<Seg>,
    child_nodes: Vec<ChildNode>,
    dfs_frames: Vec<DfsFrame>,
    byte_head: [u32; 256],
    byte_tail: [u32; 256],
    byte_width: [u32; 256],
    byte_touched: Vec<u8>,
    // v2 MLP4 singleton batch buffers
    pending_singletons: Vec<PendingSingleton>,
    suffix_arena: Vec<u8>,
    mlp_lanes: [MlpLane; 4],
    // v3 level-synchronous scratch
    lvl: LevelScratch,
    // v4 endpoint interval-exchange induction scratch
    pub(crate) ep: crate::endpoint_ind::EndpointScratch,
    pub(crate) v4b: crate::endpoint_v4b::V4bScratch,
    pub(crate) rle: crate::rle::RleU8Map,
    pub(crate) mv: crate::move_online::MoveOnlineScratch,
    pub(crate) v4c: crate::endpoint_v4c::V4cScratch,
}

impl Default for ConstructScratch {
    fn default() -> Self {
        Self {
            run_pos: Vec::new(),
            run_byte: Vec::new(),
            two_grams: vec![Vec::new(); 256],
            touched: Vec::with_capacity(256),
            fl_packed: Vec::new(),
            word_tmp: Vec::new(),
            word_ht: Vec::new(),
            word_ht_hashes: Vec::new(),
            runs: Vec::new(),
            bucket_run: Vec::new(),
            word_stack: Vec::new(),
            seg_pool: Vec::new(),
            child_nodes: Vec::new(),
            dfs_frames: Vec::new(),
            byte_head: [u32::MAX; 256],
            byte_tail: [u32::MAX; 256],
            byte_width: [0; 256],
            byte_touched: Vec::with_capacity(256),
            pending_singletons: Vec::with_capacity(MLP4_BATCH + 8),
            suffix_arena: Vec::with_capacity(4096),
            mlp_lanes: [
                MlpLane::default(),
                MlpLane::default(),
                MlpLane::default(),
                MlpLane::default(),
            ],
            lvl: LevelScratch::default(),
            ep: crate::endpoint_ind::EndpointScratch::default(),
            v4b: crate::endpoint_v4b::V4bScratch::default(),
            rle: crate::rle::RleU8Map::default(),
            mv: crate::move_online::MoveOnlineScratch::default(),
            v4c: crate::endpoint_v4c::V4cScratch::default(),
        }
    }
}

impl ConstructScratch {
    fn phase1_bytes(&self) -> usize {
        let tg: usize = self.two_grams.iter().map(|v| v.len() * 4).sum();
        self.run_pos.len() * 4 + self.run_byte.len() + tg + self.touched.len()
    }

    pub(crate) fn phase1_bytes_pub(&self) -> usize {
        self.phase1_bytes()
    }

    fn v0_scratch_bytes(&self) -> usize {
        self.phase1_bytes()
            + self.fl_packed.len() * 4
            + self.word_tmp.len()
            + self.word_ht.len() * 4
            + self.word_ht_hashes.len() * 8
    }

    fn v1_scratch_bytes(&self) -> usize {
        self.runs.len() * 8
            + self.bucket_run.len() * 4
            + self.word_stack.len()
            + self.seg_pool.len() * std::mem::size_of::<Seg>()
            + self.child_nodes.len() * std::mem::size_of::<ChildNode>()
            + self.dfs_frames.len() * std::mem::size_of::<DfsFrame>()
            + 256 * 12
    }

    fn v2_scratch_bytes(&self) -> usize {
        let lanes_b: usize = self.mlp_lanes.iter().map(|l| l.walked.len()).sum();
        self.v1_scratch_bytes()
            + self.pending_singletons.len() * std::mem::size_of::<PendingSingleton>()
            + self.suffix_arena.len()
            + lanes_b
    }
}

// ---------------------------------------------------------------------------
// Shared Phase 1: Exact O(r) run-space top-3-gram interval discovery
// ---------------------------------------------------------------------------

pub struct Discovery {
    pub r: usize,
    pub starts: [u32; 256],
    pub l3: u32,
    pub r3: u32,
}

pub fn discover_top_3gram_from_runs(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    scratch: &mut ConstructScratch,
) -> Result<Discovery, &'static str> {
    if n == 0 || n > MAX_BLOCK_N {
        return Err("invalid block length n");
    }
    if orig_ptr as usize >= n {
        return Err("orig_ptr out of range");
    }

    // Pass 1a: merge maximal L-runs and count bytes
    scratch.run_pos.clear();
    scratch.run_byte.clear();
    let mut counts = [0u32; 256];
    let mut total_pos = 0u32;
    maximal(records, |c, pos, width| {
        scratch.run_pos.push(pos);
        scratch.run_byte.push(c);
        counts[usize::from(c)] += width;
        total_pos = pos + width;
    });
    if total_pos as usize != n {
        return Err("records total width != n");
    }
    scratch.run_pos.push(total_pos);
    let r = scratch.run_byte.len();

    let mut starts = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }

    // Pass 1b: collect non-empty 2-gram interval lengths in exact lexicographic (c1, c2) order
    for v in &mut scratch.two_grams {
        v.clear();
    }
    let mut in_bkt = [0u32; 256];
    scratch.touched.clear();
    let mut j = 0usize;
    let mut y = 0u32;
    for c2 in 0..256 {
        let c2_end = starts[c2] + counts[c2];
        while y < c2_end {
            let r_end = scratch.run_pos[j + 1];
            let step_end = r_end.min(c2_end);
            let ov = step_end - y;
            let c1 = scratch.run_byte[j] as usize;
            if in_bkt[c1] == 0 {
                scratch.touched.push(c1 as u8);
            }
            in_bkt[c1] += ov;
            y = step_end;
            if y == r_end {
                j += 1;
            }
        }
        for &c1b in &scratch.touched {
            let c1 = usize::from(c1b);
            scratch.two_grams[c1].push(in_bkt[c1]);
            in_bkt[c1] = 0;
        }
        scratch.touched.clear();
    }

    // Pass 1c: sweep L-runs across 2-gram intervals to find exact top 3-gram interval (l3, r3)
    let mut cur_dst = starts;
    let mut best_len = 0u32;
    let mut best_lo = 0u32;
    j = 0;
    y = 0;
    for c1 in 0..256 {
        let tg_len = scratch.two_grams[c1].len();
        for ti in 0..tg_len {
            let len2 = scratch.two_grams[c1][ti];
            let end2 = y + len2;
            while y < end2 {
                let r_end = scratch.run_pos[j + 1];
                let step_end = r_end.min(end2);
                let ov = step_end - y;
                let c0 = scratch.run_byte[j] as usize;
                if in_bkt[c0] == 0 {
                    scratch.touched.push(c0 as u8);
                }
                in_bkt[c0] += ov;
                cur_dst[c0] += ov;
                y = step_end;
                if y == r_end {
                    j += 1;
                }
            }
            for &c0b in &scratch.touched {
                let c0 = usize::from(c0b);
                let len3 = in_bkt[c0];
                let hi3 = cur_dst[c0];
                let lo3 = hi3 - len3;
                if len3 > best_len || (len3 == best_len && lo3 < best_lo) {
                    best_len = len3;
                    best_lo = lo3;
                }
                in_bkt[c0] = 0;
            }
            scratch.touched.clear();
        }
    }

    Ok(Discovery {
        r,
        starts,
        l3: best_lo,
        r3: best_lo + best_len,
    })
}

/// Brute-force reference top-3-gram finder on explicit `fl` and `f_byte` (for exactness tests).
pub fn reference_top_3gram_from_column(l: &[u8]) -> (usize, usize) {
    let n = l.len();
    if n == 0 {
        return (0, 0);
    }
    let mut counts = [0usize; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        f_byte[starts[c]..starts[c] + counts[c]].fill(c as u8);
    }
    let mut fl = vec![0u32; n];
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[usize::from(b)];
        fl[x] = y as u32;
        pos[usize::from(b)] = x + 1;
    }
    let mut best = (0usize, 0usize);
    let mut best_len = 0usize;
    let mut prev: Option<[u8; 3]> = None;
    let mut run_lo = 0usize;
    for x in 0..=n {
        let key = if x < n {
            let y1 = fl[x] as usize;
            let y2 = fl[y1] as usize;
            Some([f_byte[x], f_byte[y1], f_byte[y2]])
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

// ---------------------------------------------------------------------------
// Anchor geometry helper for A = [l3, r3) U {orig_ptr}
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct AnchorGeom {
    pub(crate) l3: u32,
    pub(crate) r3: u32,
    pub(crate) orig_ptr: u32,
    pub(crate) orig_outside: bool,
    anc_off: u32, // offset added to (x - l3) for x in [l3, r3)
    pub(crate) mark: u32,
    pub(crate) m: usize,
    pub(crate) bits: u32,
    pub(crate) code_cap: usize,
}

impl AnchorGeom {
    pub(crate) fn new(l3: u32, r3: u32, orig_ptr: u32) -> Self {
        let orig_outside = orig_ptr < l3 || orig_ptr >= r3;
        let len3 = r3 - l3;
        let (anc_off, mark, m) = if !orig_outside {
            (0, orig_ptr - l3, len3 as usize)
        } else if orig_ptr < l3 {
            (1, 0, (len3 + 1) as usize)
        } else {
            (0, len3, (len3 + 1) as usize)
        };
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let code_cap = 1usize << (32 - bits);
        Self {
            l3,
            r3,
            orig_ptr,
            orig_outside,
            anc_off,
            mark,
            m,
            bits,
            code_cap,
        }
    }

    #[inline(always)]
    fn anchor_of(&self, row: u32) -> u32 {
        if row >= self.l3 && row < self.r3 {
            (row - self.l3) + self.anc_off
        } else {
            debug_assert_eq!(row, self.orig_ptr);
            self.mark
        }
    }

    #[inline(always)]
    pub(crate) fn is_anchor(&self, row: u32) -> bool {
        (row >= self.l3 && row < self.r3) || row == self.orig_ptr
    }

    #[inline(always)]
    fn row_of_anchor(&self, u: usize) -> u32 {
        let u32_u = u as u32;
        if !self.orig_outside {
            self.l3 + u32_u
        } else if self.orig_ptr < self.l3 {
            if u32_u == 0 {
                self.orig_ptr
            } else {
                self.l3 + (u32_u - 1)
            }
        } else if u32_u < self.r3 - self.l3 {
            self.l3 + u32_u
        } else {
            self.orig_ptr
        }
    }
}

/// Checks the post-discovery density guard (`m * 200 >= n`).
#[inline(always)]
pub(crate) fn passes_density_guard(l3: u32, r3: u32, n: usize, enforce_guard: bool) -> bool {
    if !enforce_guard {
        return true;
    }
    let m3 = (r3 - l3) as usize;
    m3 * 200 >= n
}

// ---------------------------------------------------------------------------
// Arm v0_fl_chase: Direct Packed-FL Online Baseline + Flat Open-Addressing WordTable
// ---------------------------------------------------------------------------

#[inline(always)]
fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^ (h >> 33)
}

fn word_table_intern(
    word: &[u8],
    spans: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
    ht: &mut Vec<u32>,
    ht_hashes: &mut Vec<u64>,
) -> u32 {
    let h = hash_bytes(word);
    if spans.len() * 2 >= ht.len() {
        let new_cap = (ht.len() * 2).max(1024);
        let mut new_ht = vec![0u32; new_cap];
        let mut new_hashes = vec![0u64; new_cap];
        let mask = new_cap - 1;
        for (old_slot, &entry) in ht.iter().enumerate() {
            if entry != 0 {
                let eh = ht_hashes[old_slot];
                let mut idx = (eh as usize) & mask;
                while new_ht[idx] != 0 {
                    idx = (idx + 1) & mask;
                }
                new_ht[idx] = entry;
                new_hashes[idx] = eh;
            }
        }
        *ht = new_ht;
        *ht_hashes = new_hashes;
    }
    let mask = ht.len() - 1;
    let mut idx = (h as usize) & mask;
    let wlen = word.len();
    loop {
        let entry = ht[idx];
        if entry == 0 {
            let id = spans.len() as u32;
            let start = spelling.len() as u32;
            spelling.extend_from_slice(word);
            spans.push((u64::from(wlen as u32) << 32) | u64::from(start));
            ht[idx] = id + 1;
            ht_hashes[idx] = h;
            return id;
        }
        if ht_hashes[idx] == h {
            let id = (entry - 1) as usize;
            let sp = spans[id];
            let slen = (sp >> 32) as usize;
            if slen == wlen {
                let sstart = sp as u32 as usize;
                if &spelling[sstart..sstart + slen] == word {
                    return id as u32;
                }
            }
        }
        idx = (idx + 1) & mask;
    }
}

pub fn construct_v0_fl_chase(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    out_map: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    let mut stats = ConstructStats::default();
    let t0 = Instant::now();
    let disc = discover_top_3gram_from_runs(records, n, orig_ptr, scratch)?;
    let t1 = Instant::now();
    stats.timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        stats.declined = true;
        stats.peak_scratch_bytes = scratch.phase1_bytes();
        return Ok(stats);
    }

    // Phase 2: build packed FL directly from maximal runs (no separate l_buf or f_byte)
    scratch.fl_packed.resize(n, 0);
    let mut cur_dst = disc.starts;
    for j in 0..disc.r {
        let c = scratch.run_byte[j];
        let c_hi = u32::from(c) << 20;
        let pos = scratch.run_pos[j];
        let end = scratch.run_pos[j + 1];
        let x0 = cur_dst[usize::from(c)] as usize;
        cur_dst[usize::from(c)] += end - pos;
        for (slot, y) in scratch.fl_packed[x0..x0 + (end - pos) as usize]
            .iter_mut()
            .zip(pos..end)
        {
            *slot = c_hi | y;
        }
    }
    let t2 = Instant::now();
    stats.timings.table_ns = t2.duration_since(t1).as_nanos() as u64;

    // Phase 3: chase every anchor forward through fl_packed + flat WordTable
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    out_map.n = n;
    out_map.mark = geom.mark;
    out_map.bits = geom.bits;
    out_map.l3 = disc.l3;
    out_map.r3 = disc.r3;
    out_map.edges.clear();
    out_map.edges.resize(geom.m, 0);
    out_map.extra.clear();
    out_map.spans.clear();
    out_map.spelling.clear();

    let init_cap = (geom.m / 2).next_power_of_two().max(1024);
    scratch.word_ht.clear();
    scratch.word_ht.resize(init_cap, 0);
    scratch.word_ht_hashes.clear();
    scratch.word_ht_hashes.resize(init_cap, 0);

    let mut wide = false;
    let mask_bits = (1u32 << geom.bits) - 1;
    let fl = &scratch.fl_packed;

    for u in 0..geom.m {
        scratch.word_tmp.clear();
        let mut y = geom.row_of_anchor(u);
        loop {
            let entry = fl[y as usize];
            scratch.word_tmp.push((entry >> 20) as u8);
            y = entry & ROW_MASK;
            if geom.is_anchor(y) {
                break;
            }
        }
        let next_u = geom.anchor_of(y);
        let code = word_table_intern(
            &scratch.word_tmp,
            &mut out_map.spans,
            &mut out_map.spelling,
            &mut scratch.word_ht,
            &mut scratch.word_ht_hashes,
        );
        if !wide && (code as usize) >= geom.code_cap {
            out_map.extra.resize(geom.m, 0);
            for k in 0..u {
                let e = out_map.edges[k];
                out_map.extra[k] = e >> geom.bits;
                out_map.edges[k] = e & mask_bits;
            }
            wide = true;
        }
        if !wide {
            out_map.edges[u] = (code << geom.bits) | next_u;
        } else {
            out_map.edges[u] = next_u;
            out_map.extra[u] = code;
        }
    }
    let t3 = Instant::now();
    stats.timings.prop_ns = t3.duration_since(t2).as_nanos() as u64;

    out_map
        .spelling
        .resize(out_map.spelling.len() + INLINE32, 0);
    let t4 = Instant::now();
    stats.timings.pad_ns = t4.duration_since(t3).as_nanos() as u64;
    stats.peak_scratch_bytes = scratch.v0_scratch_bytes();
    Ok(stats)
}

// ---------------------------------------------------------------------------
// Shared helper for v1 & v2: build packed u64 L-runs and L2-hot bucket_run[x >> 5]
// ---------------------------------------------------------------------------

fn build_packed_runs(n: usize, disc: &Discovery, scratch: &mut ConstructScratch) {
    let r = disc.r;
    scratch.runs.clear();
    scratch.runs.reserve(r);
    let num_buckets = (n >> BUCKET_SHIFT) + 2;
    scratch.bucket_run.resize(num_buckets, 0);

    let mut cur_dst = disc.starts;
    let mut next_b = 0usize;
    for j in 0..r {
        let pos = scratch.run_pos[j];
        let end = scratch.run_pos[j + 1];
        let c = scratch.run_byte[j];
        let dst = cur_dst[usize::from(c)];
        cur_dst[usize::from(c)] = dst + (end - pos);
        let delta = dst.wrapping_sub(pos) & ROW_MASK;
        let packed = u64::from(end) | (u64::from(delta) << 20) | (u64::from(c) << 40);
        scratch.runs.push(packed);
        while (next_b << BUCKET_SHIFT) < end as usize {
            scratch.bucket_run[next_b] = j as u32;
            next_b += 1;
        }
    }
    while next_b < num_buckets {
        scratch.bucket_run[next_b] = (r.saturating_sub(1)) as u32;
        next_b += 1;
    }
}

/// Ensures `wide` mode if `code >= code_cap`, unpacking previously written `edges` once.
#[inline(always)]
fn ensure_wide_if_needed(
    code: u32,
    geom: &AnchorGeom,
    wide: &mut bool,
    out_map: &mut FlatSpanMap,
    filled_mask: &mut [bool],
) {
    if !*wide && (code as usize) >= geom.code_cap {
        let mask_bits = (1u32 << geom.bits) - 1;
        out_map.extra.resize(geom.m, 0);
        for (u, &filled) in filled_mask.iter().enumerate().take(geom.m) {
            if filled {
                let e = out_map.edges[u];
                out_map.extra[u] = e >> geom.bits;
                out_map.edges[u] = e & mask_bits;
            }
        }
        *wide = true;
    }
}

#[inline(always)]
fn write_single_edge(
    u: usize,
    next_u: u32,
    code: u32,
    geom: &AnchorGeom,
    wide: &mut bool,
    out_map: &mut FlatSpanMap,
    filled_mask: &mut [bool],
) {
    if !*wide && (code as usize) >= geom.code_cap {
        ensure_wide_if_needed(code, geom, wide, out_map, filled_mask);
    }
    if !*wide {
        out_map.edges[u] = (code << geom.bits) | next_u;
    } else {
        out_map.edges[u] = next_u;
        out_map.extra[u] = code;
    }
    if !filled_mask.is_empty() {
        filled_mask[u] = true;
    }
}

#[inline(always)]
fn mint_word_rev(
    first_byte: Option<u8>,
    rev_tail: &[u8],
    spans: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let code = spans.len() as u32;
    let start = spelling.len() as u32;
    if let Some(b) = first_byte {
        spelling.push(b);
    }
    for &b in rev_tail.iter().rev() {
        spelling.push(b);
    }
    let len = spelling.len() as u32 - start;
    spans.push((u64::from(len) << 32) | u64::from(start));
    code
}

#[inline(always)]
fn mint_word_walked_and_suffix(
    walked_rev: &[u8],
    suffix_fwd: &[u8],
    spans: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let code = spans.len() as u32;
    let start = spelling.len() as u32;
    for &b in walked_rev.iter().rev() {
        spelling.push(b);
    }
    spelling.extend_from_slice(suffix_fwd);
    let len = spelling.len() as u32 - start;
    spans.push((u64::from(len) << 32) | u64::from(start));
    code
}

/// Scalar zero-allocation singleton backward chase from `(x_start, dst)` with `word_stack` prefix.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn chase_singleton_scalar(
    x_start: u32,
    dst: u32,
    geom: &AnchorGeom,
    runs: &[u64],
    bucket_run: &[u32],
    word_stack: &mut Vec<u8>,
    wide: &mut bool,
    out_map: &mut FlatSpanMap,
    filled_mask: &mut [bool],
) -> u64 {
    let mut x = x_start;
    let base_depth = word_stack.len();
    let mut steps = 0u64;
    loop {
        let mut j = bucket_run[(x >> BUCKET_SHIFT) as usize] as usize;
        let mut r = runs[j];
        while (r & ROW_MASK as u64) as u32 <= x {
            j += 1;
            r = runs[j];
        }
        let delta = ((r >> 20) & ROW_MASK as u64) as u32;
        let c = (r >> 40) as u8;
        let nx = x.wrapping_add(delta) & ROW_MASK;
        steps += 1;
        if geom.is_anchor(nx) {
            let code = mint_word_rev(
                Some(c),
                word_stack,
                &mut out_map.spans,
                &mut out_map.spelling,
            );
            let u = geom.anchor_of(nx) as usize;
            write_single_edge(u, dst, code, geom, wide, out_map, filled_mask);
            break;
        }
        word_stack.push(c);
        x = nx;
    }
    word_stack.truncate(base_depth);
    steps
}

/// Drains `pending_singletons` using 4-way software-pipelined MLP on `runs`.
#[allow(clippy::too_many_arguments)]
fn drain_singletons_mlp4(
    geom: &AnchorGeom,
    runs: &[u64],
    bucket_run: &[u32],
    pending: &mut Vec<PendingSingleton>,
    suffix_arena: &mut Vec<u8>,
    lanes: &mut [MlpLane; 4],
    wide: &mut bool,
    out_map: &mut FlatSpanMap,
    filled_mask: &mut [bool],
) -> u64 {
    let mut steps = 0u64;
    let mut next_idx = 0usize;
    let total = pending.len();

    let mut active_cnt = 0usize;
    for lane in lanes.iter_mut() {
        lane.walked.clear();
        if next_idx < total {
            let ps = pending[next_idx];
            next_idx += 1;
            lane.active = true;
            lane.x = ps.x;
            lane.dst = ps.dst;
            lane.suf_start = ps.suf_start;
            lane.suf_len = ps.suf_len;
            active_cnt += 1;
        } else {
            lane.active = false;
        }
    }

    // Fast 4-way parallel loop while all 4 lanes are active
    while active_cnt == 4 {
        let x0 = lanes[0].x;
        let x1 = lanes[1].x;
        let x2 = lanes[2].x;
        let x3 = lanes[3].x;

        let mut j0 = bucket_run[(x0 >> BUCKET_SHIFT) as usize] as usize;
        let mut j1 = bucket_run[(x1 >> BUCKET_SHIFT) as usize] as usize;
        let mut j2 = bucket_run[(x2 >> BUCKET_SHIFT) as usize] as usize;
        let mut j3 = bucket_run[(x3 >> BUCKET_SHIFT) as usize] as usize;

        let mut r0 = runs[j0];
        let mut r1 = runs[j1];
        let mut r2 = runs[j2];
        let mut r3 = runs[j3];

        while (r0 & ROW_MASK as u64) as u32 <= x0 {
            j0 += 1;
            r0 = runs[j0];
        }
        while (r1 & ROW_MASK as u64) as u32 <= x1 {
            j1 += 1;
            r1 = runs[j1];
        }
        while (r2 & ROW_MASK as u64) as u32 <= x2 {
            j2 += 1;
            r2 = runs[j2];
        }
        while (r3 & ROW_MASK as u64) as u32 <= x3 {
            j3 += 1;
            r3 = runs[j3];
        }

        steps += 4;
        let res = [
            (
                x0.wrapping_add(((r0 >> 20) & ROW_MASK as u64) as u32) & ROW_MASK,
                (r0 >> 40) as u8,
            ),
            (
                x1.wrapping_add(((r1 >> 20) & ROW_MASK as u64) as u32) & ROW_MASK,
                (r1 >> 40) as u8,
            ),
            (
                x2.wrapping_add(((r2 >> 20) & ROW_MASK as u64) as u32) & ROW_MASK,
                (r2 >> 40) as u8,
            ),
            (
                x3.wrapping_add(((r3 >> 20) & ROW_MASK as u64) as u32) & ROW_MASK,
                (r3 >> 40) as u8,
            ),
        ];

        for k in 0..4 {
            let (nx, c) = res[k];
            lanes[k].walked.push(c);
            if geom.is_anchor(nx) {
                let s0 = lanes[k].suf_start as usize;
                let s1 = s0 + lanes[k].suf_len as usize;
                let code = mint_word_walked_and_suffix(
                    &lanes[k].walked,
                    &suffix_arena[s0..s1],
                    &mut out_map.spans,
                    &mut out_map.spelling,
                );
                let u = geom.anchor_of(nx) as usize;
                let dst = lanes[k].dst;
                write_single_edge(u, dst, code, geom, wide, out_map, filled_mask);
                lanes[k].walked.clear();
                if next_idx < total {
                    let ps = pending[next_idx];
                    next_idx += 1;
                    lanes[k].x = ps.x;
                    lanes[k].dst = ps.dst;
                    lanes[k].suf_start = ps.suf_start;
                    lanes[k].suf_len = ps.suf_len;
                } else {
                    lanes[k].active = false;
                    active_cnt -= 1;
                }
            } else {
                lanes[k].x = nx;
            }
        }
    }

    // Drain remaining 1..3 active lanes
    for lane in lanes.iter_mut() {
        if !lane.active {
            continue;
        }
        let mut x = lane.x;
        loop {
            let mut j = bucket_run[(x >> BUCKET_SHIFT) as usize] as usize;
            let mut r = runs[j];
            while (r & ROW_MASK as u64) as u32 <= x {
                j += 1;
                r = runs[j];
            }
            let delta = ((r >> 20) & ROW_MASK as u64) as u32;
            let c = (r >> 40) as u8;
            let nx = x.wrapping_add(delta) & ROW_MASK;
            steps += 1;
            lane.walked.push(c);
            if geom.is_anchor(nx) {
                let s0 = lane.suf_start as usize;
                let s1 = s0 + lane.suf_len as usize;
                let code = mint_word_walked_and_suffix(
                    &lane.walked,
                    &suffix_arena[s0..s1],
                    &mut out_map.spans,
                    &mut out_map.spelling,
                );
                let u = geom.anchor_of(nx) as usize;
                write_single_edge(u, lane.dst, code, geom, wide, out_map, filled_mask);
                lane.walked.clear();
                lane.active = false;
                break;
            }
            x = nx;
        }
    }

    pending.clear();
    suffix_arena.clear();
    steps
}

// ---------------------------------------------------------------------------
// Shared Backward-LF Affine-Segment Trie Engine (`USE_MLP4 = false` -> v1, `true` -> v2)
// ---------------------------------------------------------------------------

fn construct_back_trie_impl<const USE_MLP4: bool>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    out_map: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    let mut stats = ConstructStats::default();
    let t0 = Instant::now();
    let disc = discover_top_3gram_from_runs(records, n, orig_ptr, scratch)?;
    let t1 = Instant::now();
    stats.timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        stats.declined = true;
        stats.peak_scratch_bytes = scratch.phase1_bytes();
        return Ok(stats);
    }

    // Phase 2: pack L-runs into u64 + build L2-hot bucket_run[x >> 5]
    build_packed_runs(n, &disc, scratch);
    let t2 = Instant::now();
    stats.timings.table_ns = t2.duration_since(t1).as_nanos() as u64;

    // Phase 3: backward-LF affine-segment trie DFS (zero FL, zero HashMap!)
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    out_map.n = n;
    out_map.mark = geom.mark;
    out_map.bits = geom.bits;
    out_map.l3 = disc.l3;
    out_map.r3 = disc.r3;
    out_map.edges.clear();
    out_map.edges.resize(geom.m, 0);
    out_map.extra.clear();
    out_map.spans.clear();
    out_map.spelling.clear();

    // Only allocate filled_mask if wide mode could ever be reachable (code_cap < m)
    let mut filled_mask: Vec<bool> = if geom.code_cap <= geom.m {
        vec![false; geom.m]
    } else {
        Vec::new()
    };
    let mut wide = false;

    scratch.word_stack.clear();
    scratch.seg_pool.clear();
    scratch.dfs_frames.clear();
    scratch.pending_singletons.clear();
    scratch.suffix_arena.clear();

    // Root 2 (if orig_ptr outside [l3, r3)): width-1 singleton chased directly
    if geom.orig_outside {
        stats.singleton_steps += chase_singleton_scalar(
            orig_ptr,
            geom.mark,
            &geom,
            &scratch.runs,
            &scratch.bucket_run,
            &mut scratch.word_stack,
            &mut wide,
            out_map,
            &mut filled_mask,
        );
    }

    // Root 1: [l3, r3)
    let len3 = disc.r3 - disc.l3;
    if len3 == 1 {
        stats.singleton_steps += chase_singleton_scalar(
            disc.l3,
            geom.anc_off,
            &geom,
            &scratch.runs,
            &scratch.bucket_run,
            &mut scratch.word_stack,
            &mut wide,
            out_map,
            &mut filled_mask,
        );
    } else if len3 > 1 {
        scratch.seg_pool.push(Seg {
            lo: disc.l3,
            hi: disc.r3,
            dst: geom.anc_off,
        });
        scratch.dfs_frames.push(DfsFrame {
            byte: 0,
            has_byte: false,
            depth: 0,
            seg_start: 0,
            seg_end: 1,
        });
    }

    let mut peak_scratch = if USE_MLP4 {
        scratch.v2_scratch_bytes()
    } else {
        scratch.v1_scratch_bytes()
    };

    while let Some(frame) = scratch.dfs_frames.pop() {
        stats.multi_nodes += 1;
        scratch.word_stack.truncate(frame.depth as usize);
        if frame.has_byte {
            scratch.word_stack.push(frame.byte);
        }

        scratch.child_nodes.clear();
        scratch.byte_touched.clear();

        let s_start = frame.seg_start as usize;
        let s_end = frame.seg_end as usize;
        let mut j = 0usize;
        let mut cur_y = u32::MAX;

        for si in s_start..s_end {
            let seg = scratch.seg_pool[si];
            let mut a = seg.lo;
            if a != cur_y {
                j = scratch.bucket_run[(a >> BUCKET_SHIFT) as usize] as usize;
                while (scratch.runs[j] & ROW_MASK as u64) as u32 <= a {
                    j += 1;
                }
            }
            while a < seg.hi {
                let run = scratch.runs[j];
                let r_end = (run & ROW_MASK as u64) as u32;
                let b = seg.hi.min(r_end);
                let delta = ((run >> 20) & ROW_MASK as u64) as u32;
                let c = (run >> 40) as u8;
                let x0 = a.wrapping_add(delta) & ROW_MASK;
                let w = b - a;
                let x1 = x0 + w;
                let new_dst = seg.dst + (a - seg.lo);

                // Helper closure inlined: append segment to byte c's linked list
                let push_child = |lo: u32,
                                  hi: u32,
                                  dst: u32,
                                  c_idx: usize,
                                  child_nodes: &mut Vec<ChildNode>,
                                  byte_head: &mut [u32; 256],
                                  byte_tail: &mut [u32; 256],
                                  byte_width: &mut [u32; 256],
                                  byte_touched: &mut Vec<u8>| {
                    let idx = child_nodes.len() as u32;
                    child_nodes.push(ChildNode {
                        seg: Seg { lo, hi, dst },
                        next: u32::MAX,
                    });
                    if byte_head[c_idx] == u32::MAX {
                        byte_head[c_idx] = idx;
                        byte_tail[c_idx] = idx;
                        byte_width[c_idx] = hi - lo;
                        byte_touched.push(c_idx as u8);
                    } else {
                        let tail = byte_tail[c_idx] as usize;
                        child_nodes[tail].next = idx;
                        byte_tail[c_idx] = idx;
                        byte_width[c_idx] += hi - lo;
                    }
                };

                let c_idx = usize::from(c);
                if geom.orig_outside && x0 <= orig_ptr && orig_ptr < x1 {
                    // Single point orig_ptr lands as an immediate leaf!
                    let code = mint_word_rev(
                        Some(c),
                        &scratch.word_stack,
                        &mut out_map.spans,
                        &mut out_map.spelling,
                    );
                    let orig_dst = new_dst + (orig_ptr - x0);
                    write_single_edge(
                        geom.mark as usize,
                        orig_dst,
                        code,
                        &geom,
                        &mut wide,
                        out_map,
                        &mut filled_mask,
                    );
                    if x0 < orig_ptr {
                        push_child(
                            x0,
                            orig_ptr,
                            new_dst,
                            c_idx,
                            &mut scratch.child_nodes,
                            &mut scratch.byte_head,
                            &mut scratch.byte_tail,
                            &mut scratch.byte_width,
                            &mut scratch.byte_touched,
                        );
                    }
                    if orig_ptr + 1 < x1 {
                        push_child(
                            orig_ptr + 1,
                            x1,
                            orig_dst + 1,
                            c_idx,
                            &mut scratch.child_nodes,
                            &mut scratch.byte_head,
                            &mut scratch.byte_tail,
                            &mut scratch.byte_width,
                            &mut scratch.byte_touched,
                        );
                    }
                } else {
                    push_child(
                        x0,
                        x1,
                        new_dst,
                        c_idx,
                        &mut scratch.child_nodes,
                        &mut scratch.byte_head,
                        &mut scratch.byte_tail,
                        &mut scratch.byte_width,
                        &mut scratch.byte_touched,
                    );
                }

                a = b;
                if a == r_end {
                    j += 1;
                }
            }
            cur_y = seg.hi;
        }

        // Free popped frame's segment slice on the LIFO pool before pushing children
        scratch.seg_pool.truncate(s_start);

        let cur_depth = scratch.word_stack.len() as u32;
        let touched_len = scratch.byte_touched.len();
        for ti in 0..touched_len {
            let cb = scratch.byte_touched[ti];
            let c_idx = usize::from(cb);
            let head = scratch.byte_head[c_idx];
            let width = scratch.byte_width[c_idx];
            scratch.byte_head[c_idx] = u32::MAX;
            scratch.byte_tail[c_idx] = u32::MAX;
            scratch.byte_width[c_idx] = 0;

            let first_seg = scratch.child_nodes[head as usize].seg;
            // Dichotomy theorem: LF_c([u, v)) is either 100% inside [l3, r3) or 100% disjoint!
            if first_seg.lo >= geom.l3 && first_seg.lo < geom.r3 {
                // Provably unique leaf word (ZERO HashMap!)
                let code = mint_word_rev(
                    Some(cb),
                    &scratch.word_stack,
                    &mut out_map.spans,
                    &mut out_map.spelling,
                );
                if !wide && (code as usize) >= geom.code_cap {
                    ensure_wide_if_needed(code, &geom, &mut wide, out_map, &mut filled_mask);
                }
                let code_shifted = code << geom.bits;
                let mut cur = head;
                while cur != u32::MAX {
                    let node = scratch.child_nodes[cur as usize];
                    let seg = node.seg;
                    debug_assert!(seg.lo >= geom.l3 && seg.hi <= geom.r3);
                    let u_start = ((seg.lo - geom.l3) + geom.anc_off) as usize;
                    let w = (seg.hi - seg.lo) as usize;
                    let mut d = seg.dst;
                    if !wide {
                        for slot in &mut out_map.edges[u_start..u_start + w] {
                            *slot = code_shifted | d;
                            d += 1;
                        }
                    } else {
                        for k in 0..w {
                            out_map.edges[u_start + k] = d;
                            out_map.extra[u_start + k] = code;
                            d += 1;
                        }
                    }
                    if !filled_mask.is_empty() {
                        filled_mask[u_start..u_start + w].fill(true);
                    }
                    cur = node.next;
                }
            } else if width == 1 {
                // Width-1 singleton: zero-allocation scalar loop (v1) or 4-way MLP batch (v2)
                if USE_MLP4 {
                    let suf_start = scratch.suffix_arena.len() as u32;
                    scratch.suffix_arena.push(cb);
                    for &b in scratch.word_stack.iter().rev() {
                        scratch.suffix_arena.push(b);
                    }
                    let suf_len = scratch.suffix_arena.len() as u32 - suf_start;
                    scratch.pending_singletons.push(PendingSingleton {
                        x: first_seg.lo,
                        dst: first_seg.dst,
                        suf_start,
                        suf_len,
                    });
                    if scratch.pending_singletons.len() >= MLP4_BATCH {
                        stats.singleton_steps += drain_singletons_mlp4(
                            &geom,
                            &scratch.runs,
                            &scratch.bucket_run,
                            &mut scratch.pending_singletons,
                            &mut scratch.suffix_arena,
                            &mut scratch.mlp_lanes,
                            &mut wide,
                            out_map,
                            &mut filled_mask,
                        );
                    }
                } else {
                    scratch.word_stack.push(cb);
                    stats.singleton_steps += chase_singleton_scalar(
                        first_seg.lo,
                        first_seg.dst,
                        &geom,
                        &scratch.runs,
                        &scratch.bucket_run,
                        &mut scratch.word_stack,
                        &mut wide,
                        out_map,
                        &mut filled_mask,
                    );
                    scratch.word_stack.pop();
                }
            } else {
                // Multi-row internal node: push child segments onto seg_pool and frame onto DFS stack
                let child_start = scratch.seg_pool.len() as u32;
                let mut cur = head;
                while cur != u32::MAX {
                    let node = scratch.child_nodes[cur as usize];
                    scratch.seg_pool.push(node.seg);
                    cur = node.next;
                }
                let child_end = scratch.seg_pool.len() as u32;
                scratch.dfs_frames.push(DfsFrame {
                    byte: cb,
                    has_byte: true,
                    depth: cur_depth,
                    seg_start: child_start,
                    seg_end: child_end,
                });
            }
        }

        let cur_scr = if USE_MLP4 {
            scratch.v2_scratch_bytes()
        } else {
            scratch.v1_scratch_bytes()
        };
        if cur_scr > peak_scratch {
            peak_scratch = cur_scr;
        }
    }

    if USE_MLP4 && !scratch.pending_singletons.is_empty() {
        stats.singleton_steps += drain_singletons_mlp4(
            &geom,
            &scratch.runs,
            &scratch.bucket_run,
            &mut scratch.pending_singletons,
            &mut scratch.suffix_arena,
            &mut scratch.mlp_lanes,
            &mut wide,
            out_map,
            &mut filled_mask,
        );
    }

    let t3 = Instant::now();
    stats.timings.prop_ns = t3.duration_since(t2).as_nanos() as u64;

    out_map
        .spelling
        .resize(out_map.spelling.len() + INLINE32, 0);
    let t4 = Instant::now();
    stats.timings.pad_ns = t4.duration_since(t3).as_nanos() as u64;

    let final_scr = if USE_MLP4 {
        scratch.v2_scratch_bytes()
    } else {
        scratch.v1_scratch_bytes()
    };
    stats.peak_scratch_bytes = peak_scratch.max(final_scr);
    Ok(stats)
}

pub fn construct_v1_back_trie(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    out_map: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    construct_back_trie_impl::<false>(records, n, orig_ptr, enforce_guard, scratch, out_map)
}

pub fn construct_v2_back_trie_mlp4(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    out_map: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    construct_back_trie_impl::<true>(records, n, orig_ptr, enforce_guard, scratch, out_map)
}

// ---------------------------------------------------------------------------
// Arm v3_level_bwt: level-synchronous backward-LF trie in increasing BWT order
// (protocol-v3.md). Frontier pieces are kept sorted by `lo` via byte-radix
// per-byte lists (LF_c is order preserving), so the `runs` cursor is monotone
// within a level; node identity comes from adjacency; spellings come from
// parent pointers. No DFS stack, linked lists, word stack or suffix arena.
// ---------------------------------------------------------------------------

const NO_NODE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Piece {
    lo: u32,
    hi: u32,
    dst: u32,
    node: u32,
}

pub struct LevelScratch {
    cur: Vec<Vec<Piece>>,
    next: Vec<Vec<Piece>>,
    node_parent: Vec<u32>,
    node_byte: Vec<u8>,
    last_parent: [u32; 256],
    last_child: [u32; 256],
    last_leaf: [bool; 256],
}

impl Default for LevelScratch {
    fn default() -> Self {
        Self {
            cur: vec![Vec::new(); 256],
            next: vec![Vec::new(); 256],
            node_parent: Vec::new(),
            node_byte: Vec::new(),
            last_parent: [NO_NODE; 256],
            last_child: [0; 256],
            last_leaf: [false; 256],
        }
    }
}

impl LevelScratch {
    /// Retained capacities (monotone, so this is also the peak); conservative.
    fn retained_bytes(&self) -> usize {
        let lists: usize = self
            .cur
            .iter()
            .chain(self.next.iter())
            .map(|v| v.capacity() * std::mem::size_of::<Piece>())
            .sum();
        lists + self.node_parent.capacity() * 4 + self.node_byte.capacity() + 256 * 9
    }
}

/// Mints the word `c · bytes(parent) · bytes(grandparent) …` (forward order).
#[inline(always)]
fn mint_word_chain(
    c: u8,
    parent: u32,
    node_parent: &[u32],
    node_byte: &[u8],
    spans: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let code = spans.len() as u32;
    let start = spelling.len() as u32;
    spelling.push(c);
    let mut q = parent;
    loop {
        let pp = node_parent[q as usize];
        if pp == NO_NODE {
            break;
        }
        spelling.push(node_byte[q as usize]);
        q = pp;
    }
    let len = spelling.len() as u32 - start;
    spans.push((u64::from(len) << 32) | u64::from(start));
    code
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn write_leaf_piece(
    code: u32,
    lo: u32,
    hi: u32,
    dst: u32,
    geom: &AnchorGeom,
    wide: &mut bool,
    out_map: &mut FlatSpanMap,
    filled_mask: &mut [bool],
) {
    debug_assert!(lo >= geom.l3 && hi <= geom.r3);
    if !*wide && (code as usize) >= geom.code_cap {
        ensure_wide_if_needed(code, geom, wide, out_map, filled_mask);
    }
    let u_start = ((lo - geom.l3) + geom.anc_off) as usize;
    let w = (hi - lo) as usize;
    let mut d = dst;
    if !*wide {
        let code_shifted = code << geom.bits;
        for slot in &mut out_map.edges[u_start..u_start + w] {
            *slot = code_shifted | d;
            d += 1;
        }
    } else {
        for k in 0..w {
            out_map.edges[u_start + k] = d;
            out_map.extra[u_start + k] = code;
            d += 1;
        }
    }
    if !filled_mask.is_empty() {
        filled_mask[u_start..u_start + w].fill(true);
    }
}

pub fn construct_v3_level_bwt(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    out_map: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    let mut stats = ConstructStats::default();
    let t0 = Instant::now();
    let disc = discover_top_3gram_from_runs(records, n, orig_ptr, scratch)?;
    let t1 = Instant::now();
    stats.timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        stats.declined = true;
        stats.peak_scratch_bytes = scratch.phase1_bytes();
        return Ok(stats);
    }

    build_packed_runs(n, &disc, scratch);
    let t2 = Instant::now();
    stats.timings.table_ns = t2.duration_since(t1).as_nanos() as u64;

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    out_map.n = n;
    out_map.mark = geom.mark;
    out_map.bits = geom.bits;
    out_map.l3 = disc.l3;
    out_map.r3 = disc.r3;
    out_map.edges.clear();
    out_map.edges.resize(geom.m, 0);
    out_map.extra.clear();
    out_map.spans.clear();
    out_map.spelling.clear();

    let mut filled_mask: Vec<bool> = if geom.code_cap <= geom.m {
        vec![false; geom.m]
    } else {
        Vec::new()
    };
    let mut wide = false;

    let runs = &scratch.runs;
    let bucket_run = &scratch.bucket_run;
    let lv = &mut scratch.lvl;
    lv.node_parent.clear();
    lv.node_byte.clear();
    lv.last_parent = [NO_NODE; 256];
    for v in lv.cur.iter_mut().chain(lv.next.iter_mut()) {
        v.clear();
    }

    // Roots: node 0 = [l3, r3), node 1 = {orig_ptr} when outside.
    lv.node_parent.push(NO_NODE);
    lv.node_byte.push(0);
    lv.node_parent.push(NO_NODE);
    lv.node_byte.push(0);
    let mut cur_mask = [0u64; 4];
    {
        let root_list = &mut lv.cur[0];
        let len3 = disc.r3 - disc.l3;
        let root1 = Piece {
            lo: disc.l3,
            hi: disc.r3,
            dst: geom.anc_off,
            node: 0,
        };
        let root2 = Piece {
            lo: orig_ptr,
            hi: orig_ptr + 1,
            dst: geom.mark,
            node: 1,
        };
        if geom.orig_outside && orig_ptr < disc.l3 {
            root_list.push(root2);
        }
        if len3 >= 1 {
            root_list.push(root1);
        }
        if geom.orig_outside && orig_ptr >= disc.r3 {
            root_list.push(root2);
        }
        if !root_list.is_empty() {
            cur_mask[0] |= 1;
        }
    }

    let l3 = geom.l3;
    let r3 = geom.r3;
    let orig_outside = geom.orig_outside;

    while cur_mask != [0u64; 4] {
        stats.levels += 1;
        let mut next_mask = [0u64; 4];
        let mut j = 0usize;
        for (wi, &word) in cur_mask.iter().enumerate() {
            let mut bitsw = word;
            while bitsw != 0 {
                let c_list = (wi << 6) | bitsw.trailing_zeros() as usize;
                bitsw &= bitsw - 1;
                let list = std::mem::take(&mut lv.cur[c_list]);
                for p in list.iter() {
                    stats.pieces += 1;
                    if p.hi - p.lo == 1 {
                        stats.singleton_steps += 1;
                    }
                    let mut a = p.lo;
                    let bj = bucket_run[(a >> BUCKET_SHIFT) as usize] as usize;
                    if bj > j {
                        j = bj;
                    }
                    while (runs[j] & ROW_MASK as u64) as u32 <= a {
                        j += 1;
                    }
                    loop {
                        let run = runs[j];
                        let r_end = (run & ROW_MASK as u64) as u32;
                        let b = p.hi.min(r_end);
                        let delta = ((run >> 20) & ROW_MASK as u64) as u32;
                        let c = (run >> 40) as u8;
                        let ci = usize::from(c);
                        let x0 = a.wrapping_add(delta) & ROW_MASK;
                        let x1 = x0 + (b - a);
                        let nd = p.dst + (a - p.lo);

                        // Emit child segment(s) [x0, x1) for (p.node, c).
                        let mut segs: [(u32, u32, u32); 2] = [(x0, x1, nd), (0, 0, 0)];
                        let mut nseg = 1usize;
                        if orig_outside && x0 <= orig_ptr && orig_ptr < x1 {
                            let code = mint_word_chain(
                                c,
                                p.node,
                                &lv.node_parent,
                                &lv.node_byte,
                                &mut out_map.spans,
                                &mut out_map.spelling,
                            );
                            let orig_dst = nd + (orig_ptr - x0);
                            write_single_edge(
                                geom.mark as usize,
                                orig_dst,
                                code,
                                &geom,
                                &mut wide,
                                out_map,
                                &mut filled_mask,
                            );
                            nseg = 0;
                            if x0 < orig_ptr {
                                segs[nseg] = (x0, orig_ptr, nd);
                                nseg += 1;
                            }
                            if orig_ptr + 1 < x1 {
                                segs[nseg] = (orig_ptr + 1, x1, orig_dst + 1);
                                nseg += 1;
                            }
                        }
                        for &(lo, hi, dst) in &segs[..nseg] {
                            if lv.last_parent[ci] == p.node {
                                if lv.last_leaf[ci] {
                                    write_leaf_piece(
                                        lv.last_child[ci],
                                        lo,
                                        hi,
                                        dst,
                                        &geom,
                                        &mut wide,
                                        out_map,
                                        &mut filled_mask,
                                    );
                                } else {
                                    lv.next[ci].push(Piece {
                                        lo,
                                        hi,
                                        dst,
                                        node: lv.last_child[ci],
                                    });
                                }
                            } else {
                                lv.last_parent[ci] = p.node;
                                if lo >= l3 && lo < r3 {
                                    // Dichotomy: the whole child is a leaf word.
                                    let code = mint_word_chain(
                                        c,
                                        p.node,
                                        &lv.node_parent,
                                        &lv.node_byte,
                                        &mut out_map.spans,
                                        &mut out_map.spelling,
                                    );
                                    lv.last_leaf[ci] = true;
                                    lv.last_child[ci] = code;
                                    write_leaf_piece(
                                        code,
                                        lo,
                                        hi,
                                        dst,
                                        &geom,
                                        &mut wide,
                                        out_map,
                                        &mut filled_mask,
                                    );
                                } else {
                                    let id = lv.node_parent.len() as u32;
                                    lv.node_parent.push(p.node);
                                    lv.node_byte.push(c);
                                    stats.multi_nodes += 1;
                                    lv.last_leaf[ci] = false;
                                    lv.last_child[ci] = id;
                                    lv.next[ci].push(Piece {
                                        lo,
                                        hi,
                                        dst,
                                        node: id,
                                    });
                                    next_mask[ci >> 6] |= 1u64 << (ci & 63);
                                }
                            }
                        }

                        if b == p.hi {
                            break;
                        }
                        a = b;
                        j += 1;
                    }
                }
                let mut list = list;
                list.clear();
                lv.cur[c_list] = list;
            }
        }
        std::mem::swap(&mut lv.cur, &mut lv.next);
        cur_mask = next_mask;
    }

    let t3 = Instant::now();
    stats.timings.prop_ns = t3.duration_since(t2).as_nanos() as u64;

    out_map
        .spelling
        .resize(out_map.spelling.len() + INLINE32, 0);
    let t4 = Instant::now();
    stats.timings.pad_ns = t4.duration_since(t3).as_nanos() as u64;

    stats.peak_scratch_bytes =
        scratch.runs.len() * 8 + scratch.bucket_run.len() * 4 + scratch.lvl.retained_bytes();
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::bwt::{build, walk, TVector};

    fn recs_of(l: &[u8]) -> Vec<u16> {
        let mut recs: Vec<u16> = Vec::new();
        for &b in l {
            if let Some(rec) = recs.last_mut() {
                if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                    *rec += 1;
                    continue;
                }
            }
            recs.push((u16::from(b) << 8) | 1);
        }
        recs
    }

    fn check_column(l: &[u8], orig_ptr: u32) {
        let recs = recs_of(l);
        let n = l.len();
        let ref_iv = reference_top_3gram_from_column(l);

        let mut counts = [0u32; 256];
        for &b in l {
            counts[usize::from(b)] += 1;
        }
        let mut tv = TVector::default();
        let mut expected = Vec::new();
        build(l, &counts, &mut tv);
        walk(&tv, orig_ptr, &mut expected);

        let mut scr = ConstructScratch::default();
        let mut m0 = FlatSpanMap::default();
        let mut m1 = FlatSpanMap::default();
        let mut m2 = FlatSpanMap::default();
        let mut out = Vec::new();

        construct_v0_fl_chase(&recs, n, orig_ptr, false, &mut scr, &mut m0).unwrap();
        construct_v1_back_trie(&recs, n, orig_ptr, false, &mut scr, &mut m1).unwrap();
        construct_v2_back_trie_mlp4(&recs, n, orig_ptr, false, &mut scr, &mut m2).unwrap();

        assert_eq!((m0.l3 as usize, m0.r3 as usize), ref_iv);
        assert_eq!((m1.l3 as usize, m1.r3 as usize), ref_iv);
        assert_eq!((m2.l3 as usize, m2.r3 as usize), ref_iv);

        for m in [&m0, &m1, &m2] {
            assert_eq!(m.edges.len(), m0.edges.len());
            assert_eq!(m.mark, m0.mark);
            for u in 0..m.edges.len() {
                assert_eq!(m.edge_at(u), m0.edge_at(u), "anchor edge mismatch at u={u}");
            }
            out.clear();
            consume_flat_c32_1lane(m, &mut out);
            assert_eq!(out, expected);
        }
    }

    #[test]
    fn invalid_inputs_rejected() {
        let mut scr = ConstructScratch::default();
        let mut map = FlatSpanMap::default();
        assert!(construct_v0_fl_chase(&[], 0, 0, false, &mut scr, &mut map).is_err());
        assert!(construct_v1_back_trie(
            &[(u16::from(b'a') << 8) | 1],
            1,
            1,
            false,
            &mut scr,
            &mut map
        )
        .is_err());
        assert!(construct_v2_back_trie_mlp4(
            &[(u16::from(b'a') << 8) | 2],
            1,
            0,
            false,
            &mut scr,
            &mut map
        )
        .is_err());
    }

    #[test]
    fn exhaustive_small_permutations_n1_to_6() {
        fn next_perm(a: &mut [u8]) -> bool {
            let n = a.len();
            if n <= 1 {
                return false;
            }
            let mut i = n - 1;
            while i > 0 && a[i - 1] >= a[i] {
                i -= 1;
            }
            if i == 0 {
                return false;
            }
            let mut j = n - 1;
            while a[j] <= a[i - 1] {
                j -= 1;
            }
            a.swap(i - 1, j);
            a[i..].reverse();
            true
        }
        let mut total = 0usize;
        for n in 1..=6usize {
            let mut col: Vec<u8> = (0..n as u8).map(|i| b'a' + i).collect();
            loop {
                for p in 0..n as u32 {
                    check_column(&col, p);
                    total += 1;
                }
                if !next_perm(&mut col) {
                    break;
                }
            }
        }
        assert_eq!(total, 5039);
    }

    #[test]
    fn self_overlapping_and_repeated_alphabets() {
        for n in 1..=6usize {
            // Exhaustive binary strings over {'a', 'b'} (tests self-overlapping "aaa", "aba", etc.)
            for mask in 0..(1u32 << n) {
                let col: Vec<u8> = (0..n)
                    .map(|i| if ((mask >> i) & 1) == 0 { b'a' } else { b'b' })
                    .collect();
                for p in 0..n as u32 {
                    check_column(&col, p);
                }
            }
        }
    }
}
