//! Band-space disjoint-class contraction (`BandBipartite`) targeting atlas product `f1a`
//! (`tau = 2`, inline words `<= 16 B`, 0% one-use inline words, exact production forward `emit`).
//!
//! Operates between `Open`'s `A6b` (`bands`) and `A6c`, replacing `A6c` edge wiring with
//! zero reads from `edges[0..m]` and zero row-graph pointer chasing.

use crate::open_core::{maximal, split, starts, First, OpenCore, INLINE, LONG};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DigramMode {
    LitOnly,
    FullShort,
}

#[derive(Clone, Copy, Debug)]
pub struct BandBipConfig {
    pub mode: DigramMode,
    pub compact: bool,
    pub four_lane: bool,
    pub min_cut_frac: f64,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct BuildTimings {
    pub a6a_ns: u64,
    pub a6b_ns: u64,
    pub band_sort_ns: u64,
    pub census_cut_ns: u64,
    pub dict_mat_ns: u64,
    pub rank_build_ns: u64,
    pub wire_ns: u64,
    pub emit_ns: u64,
    /// Part of `rank_build_ns` (outq -> q_ranks decode); reported, not added to totals.
    pub qdec_ns: u64,
}

impl BuildTimings {
    pub fn add(&mut self, o: BuildTimings) {
        self.a6a_ns += o.a6a_ns;
        self.a6b_ns += o.a6b_ns;
        self.band_sort_ns += o.band_sort_ns;
        self.census_cut_ns += o.census_cut_ns;
        self.dict_mat_ns += o.dict_mat_ns;
        self.rank_build_ns += o.rank_build_ns;
        self.wire_ns += o.wire_ns;
        self.emit_ns += o.emit_ns;
        self.qdec_ns += o.qdec_ns;
    }

    pub fn total_c_ns(&self) -> u64 {
        self.a6a_ns
            + self.a6b_ns
            + self.band_sort_ns
            + self.census_cut_ns
            + self.dict_mat_ns
            + self.rank_build_ns
            + self.wire_ns
    }

    pub fn total_ce_ns(&self) -> u64 {
        self.total_c_ns() + self.emit_ns
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct BlockMetrics {
    pub m_orig: u64,
    pub m_final: u64,
    pub visits: u64,
    pub lit_visits: u64,
    pub long_visits: u64,
    pub bands: u64,
    pub thin_runs: u64,
    pub isect_intervals: u64,
    pub fused_codes_minted: u64,
    pub one_use_fused_visits: u64,
    pub fallback_blocks: u64,
    pub wide_blocks: u64,
    pub edges_bytes: u64,
    pub dict_bytes: u64,
    pub peak_scratch_bytes: u64,
}

impl BlockMetrics {
    pub fn add(&mut self, o: BlockMetrics) {
        self.m_orig += o.m_orig;
        self.m_final += o.m_final;
        self.visits += o.visits;
        self.lit_visits += o.lit_visits;
        self.long_visits += o.long_visits;
        self.bands += o.bands;
        self.thin_runs += o.thin_runs;
        self.isect_intervals += o.isect_intervals;
        self.fused_codes_minted += o.fused_codes_minted;
        self.one_use_fused_visits += o.one_use_fused_visits;
        self.fallback_blocks += o.fallback_blocks;
        self.wide_blocks += o.wide_blocks;
        self.edges_bytes += o.edges_bytes;
        self.dict_bytes += o.dict_bytes;
        self.peak_scratch_bytes = self.peak_scratch_bytes.max(o.peak_scratch_bytes);
    }
}

#[derive(Clone, Copy, Default)]
struct DstBand {
    dst: u32,
    end_dst: u32,
    z_start: u32,
    code: u32,
}

/// Compact open-addressed hash table for mixed/short-word pairs `(c1, c2)`.
/// Reset in O(#touched) via `touched` list.
struct PairTable {
    keys: Vec<u64>,
    vals: Vec<u32>,
    touched: Vec<usize>,
    mask: usize,
}

impl Default for PairTable {
    fn default() -> Self {
        Self::with_pow2(14) // 16,384 slots
    }
}

impl PairTable {
    fn with_pow2(pow2: u32) -> Self {
        let cap = 1usize << pow2;
        Self {
            keys: vec![u64::MAX; cap],
            vals: vec![0; cap],
            touched: Vec::with_capacity(2048),
            mask: cap - 1,
        }
    }

    #[inline(always)]
    fn hash(k: u64) -> usize {
        let mut x = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        x ^= x >> 32;
        x.wrapping_mul(0xBF58_476D_1CE4_E5B9) as usize
    }

    fn grow(&mut self) {
        let new_cap = self.keys.len() * 2;
        let new_mask = new_cap - 1;
        let mut new_keys = vec![u64::MAX; new_cap];
        let mut new_vals = vec![0u32; new_cap];
        let mut new_touched = Vec::with_capacity(self.touched.len() * 2);
        for &idx in &self.touched {
            let k = self.keys[idx];
            let v = self.vals[idx];
            let mut slot = Self::hash(k) & new_mask;
            while new_keys[slot] != u64::MAX {
                slot = (slot + 1) & new_mask;
            }
            new_keys[slot] = k;
            new_vals[slot] = v;
            new_touched.push(slot);
        }
        self.keys = new_keys;
        self.vals = new_vals;
        self.touched = new_touched;
        self.mask = new_mask;
    }

    #[inline(always)]
    fn add_count(&mut self, c1: u32, c2: u32, add: u32) {
        if self.touched.len() * 2 >= self.keys.len() {
            self.grow();
        }
        let k = (u64::from(c1) << 32) | u64::from(c2);
        let mut slot = Self::hash(k) & self.mask;
        loop {
            let cur = self.keys[slot];
            if cur == k {
                self.vals[slot] += add;
                return;
            }
            if cur == u64::MAX {
                self.keys[slot] = k;
                self.vals[slot] = add;
                self.touched.push(slot);
                return;
            }
            slot = (slot + 1) & self.mask;
        }
    }

    #[inline(always)]
    fn get(&self, c1: u32, c2: u32) -> u32 {
        let k = (u64::from(c1) << 32) | u64::from(c2);
        let mut slot = Self::hash(k) & self.mask;
        loop {
            let cur = self.keys[slot];
            if cur == k {
                return self.vals[slot];
            }
            if cur == u64::MAX {
                return 0;
            }
            slot = (slot + 1) & self.mask;
        }
    }

    #[inline(always)]
    fn set_existing(&mut self, c1: u32, c2: u32, val: u32) {
        let k = (u64::from(c1) << 32) | u64::from(c2);
        let mut slot = Self::hash(k) & self.mask;
        loop {
            let cur = self.keys[slot];
            if cur == k {
                self.vals[slot] = val;
                return;
            }
            debug_assert_ne!(cur, u64::MAX);
            slot = (slot + 1) & self.mask;
        }
    }

    fn clear_vals_keep_keys(&mut self) {
        for &idx in &self.touched {
            self.vals[idx] = 0;
        }
    }

    fn clear(&mut self) {
        for &idx in &self.touched {
            self.keys[idx] = u64::MAX;
            self.vals[idx] = 0;
        }
        self.touched.clear();
    }

    fn alloc_bytes(&self) -> usize {
        self.keys.capacity() * 8 + self.vals.capacity() * 4 + self.touched.capacity() * 8
    }
}

pub struct BandBipScratch {
    thin_runs: Vec<u16>,
    bands_by_dst: Vec<DstBand>,
    tmp_bands: Vec<DstBand>,
    radix_cnt: Vec<u32>,
    lit_counts: Vec<u32>,
    lit_fused: Vec<u32>,
    lit_touched: Vec<u16>,
    pair_ht: PairTable,
    // Sparse cut graph buffers
    digrams: Vec<(u32, u32, u32)>,
    code_to_local: Vec<u32>,
    touched_codes: Vec<u32>,
    local_weight: Vec<u64>,
    order: Vec<u32>,
    out_off: Vec<u32>,
    out_edges: Vec<(u32, u32)>,
    in_off: Vec<u32>,
    in_edges: Vec<(u32, u32)>,
    side: Vec<u8>,
    placed: Vec<u8>,
    // Bitvector + rank table
    kept_bits: Vec<u64>,
    prefix: Vec<u32>,
    // v2 L1d active-byte remapping + band-order wire buffers
    dense_counts: Vec<u32>,
    dense_fused: Vec<u16>,
    dense_touched: Vec<u16>,
    elim_v: Vec<u32>,
    elim_code: Vec<u32>,
    // v3 census-recorded intersection intervals (8 B each) + short-word pairs in order
    iv_rec: Vec<u64>,
    iv_pairs: Vec<(u32, u32)>,
}

impl Default for BandBipScratch {
    fn default() -> Self {
        Self {
            thin_runs: Vec::new(),
            bands_by_dst: Vec::new(),
            tmp_bands: Vec::new(),
            radix_cnt: vec![0u32; 1024],
            lit_counts: vec![0u32; 65_536],
            lit_fused: vec![0u32; 65_536],
            lit_touched: Vec::with_capacity(4096),
            pair_ht: PairTable::default(),
            digrams: Vec::new(),
            code_to_local: Vec::new(),
            touched_codes: Vec::new(),
            local_weight: Vec::new(),
            order: Vec::new(),
            out_off: Vec::new(),
            out_edges: Vec::new(),
            in_off: Vec::new(),
            in_edges: Vec::new(),
            side: Vec::new(),
            placed: Vec::new(),
            kept_bits: Vec::new(),
            prefix: Vec::new(),
            dense_counts: vec![0u32; 65_536],
            dense_fused: vec![0u16; 65_536],
            dense_touched: Vec::with_capacity(4096),
            elim_v: Vec::new(),
            elim_code: Vec::new(),
            iv_rec: Vec::new(),
            iv_pairs: Vec::new(),
        }
    }
}

impl BandBipScratch {
    fn peak_bytes(&self, core: &OpenCore, m: usize) -> u64 {
        let mut total = 0usize;
        total += core.q_ranks.len().min(m) * 4;
        total += self.thin_runs.len() * 2;
        total += self.bands_by_dst.len() * std::mem::size_of::<DstBand>();
        total += self.tmp_bands.len() * std::mem::size_of::<DstBand>();
        total += 1024 * 4; // radix_cnt
        total += 65_536 * 4 * 2; // lit_counts + lit_fused (512 KiB reusable)
        total += self.lit_touched.len() * 2;
        total += self.pair_ht.alloc_bytes();
        total += self.digrams.len() * 12;
        total += self.kept_bits.len() * 8 + self.prefix.len() * 4;
        total as u64
    }

    fn peak_bytes_v2(&self, core: &OpenCore, m: usize, k_bytes: usize, full_short: bool) -> u64 {
        let mut total = 0usize;
        total += core.q_ranks.len().min(m) * 4;
        total += self.thin_runs.len() * 2;
        total += self.bands_by_dst.len() * std::mem::size_of::<DstBand>();
        total += self.tmp_bands.len() * std::mem::size_of::<DstBand>();
        total += 1024 * 4;
        total += k_bytes * k_bytes * (4 + 2); // L1d/L2 dense_counts + dense_fused
        total += self.dense_touched.len() * 2;
        if full_short {
            total += self.pair_ht.alloc_bytes();
        }
        total += self.digrams.len() * 12;
        total += self.kept_bits.len() * 8 + self.prefix.len() * 4;
        total += self.elim_v.len() * 4 + self.elim_code.len() * 4;
        total as u64
    }

    fn peak_bytes_v3(&self, core: &OpenCore, m: usize, k_bytes: usize, full_short: bool) -> u64 {
        self.peak_bytes_v2(core, m, k_bytes, full_short)
            + (self.iv_rec.len() * 8 + self.iv_pairs.len() * 8) as u64
    }
}

#[inline(always)]
fn clear_range(bits: &mut [u64], start: u32, len: u32) {
    if len == 0 {
        return;
    }
    let end = start + len;
    let w0 = (start >> 6) as usize;
    let w1 = ((end - 1) >> 6) as usize;
    let lo = start & 63;
    let hi = (end - 1) & 63;
    if w0 == w1 {
        let mask = if hi == 63 {
            !0u64 << lo
        } else {
            ((1u64 << (hi + 1)) - 1) & (!0u64 << lo)
        };
        bits[w0] &= !mask;
    } else {
        bits[w0] &= !(!0u64 << lo);
        for b in &mut bits[(w0 + 1)..w1] {
            *b = 0;
        }
        let end_mask = if hi == 63 {
            !0u64
        } else {
            (1u64 << (hi + 1)) - 1
        };
        bits[w1] &= !end_mask;
    }
}

#[inline(always)]
fn is_kept(bits: &[u64], x: u32) -> bool {
    ((bits[(x >> 6) as usize] >> (x & 63)) & 1) != 0
}

#[inline(always)]
fn rank1(bits: &[u64], prefix: &[u32], x: u32) -> u32 {
    let w = (x >> 6) as usize;
    let b = x & 63;
    let mask = (1u64 << b) - 1;
    prefix[w] + (bits[w] & mask).count_ones()
}

/// 2-pass 10-bit radix sort of `bands_by_dst` by `dst` (`dst < 1_048_576`).
fn sort_bands_by_dst(core: &OpenCore, scratch: &mut BandBipScratch) {
    let nb = core.bands.len();
    scratch.bands_by_dst.clear();
    scratch.bands_by_dst.reserve(nb);
    let mut k = 0u32;
    for &b in &core.bands {
        let bend = b.end();
        let w = bend - k;
        let dst = b.dst();
        scratch.bands_by_dst.push(DstBand {
            dst,
            end_dst: dst + w,
            z_start: k,
            code: b.code(),
        });
        k = bend;
    }
    if nb <= 1 {
        return;
    }
    scratch.tmp_bands.resize(nb, DstBand::default());

    // Pass 1: low 10 bits
    scratch.radix_cnt.fill(0);
    for b in &scratch.bands_by_dst {
        scratch.radix_cnt[(b.dst & 0x3FF) as usize] += 1;
    }
    let mut sum = 0u32;
    for c in &mut scratch.radix_cnt {
        let v = *c;
        *c = sum;
        sum += v;
    }
    for &b in &scratch.bands_by_dst {
        let key = (b.dst & 0x3FF) as usize;
        let pos = scratch.radix_cnt[key] as usize;
        scratch.radix_cnt[key] += 1;
        scratch.tmp_bands[pos] = b;
    }

    // Pass 2: high 10 bits (dst <= 900_000 < 2^20)
    scratch.radix_cnt.fill(0);
    for b in &scratch.tmp_bands {
        scratch.radix_cnt[((b.dst >> 10) & 0x3FF) as usize] += 1;
    }
    sum = 0;
    for c in &mut scratch.radix_cnt {
        let v = *c;
        *c = sum;
        sum += v;
    }
    for &b in &scratch.tmp_bands {
        let key = ((b.dst >> 10) & 0x3FF) as usize;
        let pos = scratch.radix_cnt[key] as usize;
        scratch.radix_cnt[key] += 1;
        scratch.bands_by_dst[pos] = b;
    }
}

/// Flat-Q A6a that also records compact `thin_runs` (`(byte << 8) | width`) + A6b.
pub fn run_a6a_thin_a6b(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: u32,
    p: u32,
    limit: u32,
) -> (u64, u64, First, [u32; 256], [usize; 256]) {
    let t0 = Instant::now();
    let mut f = First::default();
    let mut ns = 0usize;
    let mut n_thin_runs = 0usize;
    maximal(records, |c, pos, width| {
        f.runs += 1;
        split(c, pos, width, p, limit, |byte, x, w, keep| {
            let a = usize::from(byte);
            if keep {
                if p.wrapping_sub(x) < w {
                    f.mark = f.m + (p - x);
                }
                f.m += w;
                f.thin[a] += w;
                n_thin_runs += 1;
            } else {
                ns += 1;
                f.thick[a] += 1;
                f.thick_rows[a] += w;
            }
        });
    });
    let q_starts = starts(f.thin);
    let mut wq = q_starts;
    if core.q_ranks.len() < f.m as usize {
        core.q_ranks.resize(f.m as usize, 0);
    }
    scratch.thin_runs.clear();
    scratch.thin_runs.reserve(n_thin_runs);
    let need_strips = 3 * ns;
    if core.edges.len() < need_strips {
        core.edges.resize(need_strips, 0);
    }
    let mut j = 0u32;
    let mut si = 0usize;
    let mut thick_seen = [0u32; 256];
    let mut thin_seen = [0u32; 256];
    maximal(records, |c, pos, width| {
        split(c, pos, width, p, limit, |byte, x, w, keep| {
            let a = usize::from(byte);
            if keep {
                debug_assert!(w <= 255);
                scratch.thin_runs.push((u16::from(byte) << 8) | (w as u16));
                let dst = wq[a] as usize;
                let q = &mut core.q_ranks[dst..dst + w as usize];
                let mut val = j;
                for slot in q.iter_mut() {
                    *slot = val;
                    val += 1;
                }
                wq[a] += w;
                thin_seen[a] += w;
                j += w;
            } else {
                let off = thin_seen[a] + thick_seen[a];
                core.edges[3 * si] = x;
                core.edges[3 * si + 1] = off;
                core.edges[3 * si + 2] = (w << 8) | u32::from(byte);
                si += 1;
                thick_seen[a] += w;
            }
        });
    });
    debug_assert_eq!(j, f.m);
    debug_assert_eq!(si, ns);
    let t1 = Instant::now();
    // Run exact same A6b as OpenCore
    let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
    let first = starts(all);
    let mut write = starts(f.thick);
    let most = OpenCore::nodes_most(ns);
    let wide_links = most > crate::open_core::NARROW_NODES;
    let stride = if wide_links { 5usize } else { 3usize };
    let need = (4 * ns + (stride + crate::open_core::RULE) * most).max(f.m as usize);
    if core.edges.len() < need {
        let add = need - core.edges.len();
        core.edges.reserve_exact(add);
        core.edges.resize(need, 0);
    }
    let (strips_raw, rest_edges) = core.edges.split_at_mut(3 * ns);
    let image_order = &mut rest_edges[..ns];
    for i in 0..ns {
        let sw = &mut strips_raw[3 * i..3 * i + 3];
        let byte = (sw[2] & 0xFF) as u8;
        let a = usize::from(byte);
        sw[1] += first[a];
        image_order[write[a] as usize] = i as u32;
        write[a] += 1;
    }
    core.bands.clear();
    core.spelling.clear();
    if n >= 65_536 {
        core.spelling.reserve_exact(48 * 1024);
    }
    let cursors = if wide_links {
        core.induced_with::<crate::open_core::Wide>(ns, n, f.m, &f.thin)
    } else {
        core.induced_with::<crate::open_core::Narrow>(ns, n, f.m, &f.thin)
    };
    let t2 = Instant::now();
    (
        t1.duration_since(t0).as_nanos() as u64,
        t2.duration_since(t1).as_nanos() as u64,
        f,
        q_starts,
        cursors,
    )
}

/// Deterministic greedy weighted Max-Directed-Cut over `digrams` `(c1, c2, weight)` with `c1 != c2`.
/// Returns total eliminated vertex count (`sum_{side[c1]==0 && side[c2]==1} weight`).
fn solve_max_directed_cut(num_codes: usize, scratch: &mut BandBipScratch) -> u32 {
    if scratch.digrams.is_empty() {
        return 0;
    }
    if scratch.code_to_local.len() < num_codes {
        scratch.code_to_local.resize(num_codes, u32::MAX);
    }
    scratch.touched_codes.clear();
    scratch.local_weight.clear();

    for &(c1, c2, w) in &scratch.digrams {
        for c in [c1, c2] {
            let ci = c as usize;
            let lid = if scratch.code_to_local[ci] == u32::MAX {
                let id = scratch.touched_codes.len() as u32;
                scratch.code_to_local[ci] = id;
                scratch.touched_codes.push(c);
                scratch.local_weight.push(0);
                id
            } else {
                scratch.code_to_local[ci]
            };
            scratch.local_weight[lid as usize] += u64::from(w);
        }
    }

    let nv = scratch.touched_codes.len();
    let ne = scratch.digrams.len();
    scratch.out_off.clear();
    scratch.out_off.resize(nv + 1, 0);
    scratch.in_off.clear();
    scratch.in_off.resize(nv + 1, 0);

    for &(c1, c2, _) in &scratch.digrams {
        let u = scratch.code_to_local[c1 as usize] as usize;
        let v = scratch.code_to_local[c2 as usize] as usize;
        scratch.out_off[u + 1] += 1;
        scratch.in_off[v + 1] += 1;
    }
    for i in 0..nv {
        scratch.out_off[i + 1] += scratch.out_off[i];
        scratch.in_off[i + 1] += scratch.in_off[i];
    }
    scratch.out_edges.resize(ne, (0, 0));
    scratch.in_edges.resize(ne, (0, 0));
    let mut out_cur = scratch.out_off[..nv].to_vec();
    let mut in_cur = scratch.in_off[..nv].to_vec();
    for &(c1, c2, w) in &scratch.digrams {
        let u = scratch.code_to_local[c1 as usize] as usize;
        let v = scratch.code_to_local[c2 as usize] as usize;
        scratch.out_edges[out_cur[u] as usize] = (v as u32, w);
        out_cur[u] += 1;
        scratch.in_edges[in_cur[v] as usize] = (u as u32, w);
        in_cur[v] += 1;
    }

    scratch.order.clear();
    scratch.order.extend(0..nv as u32);
    scratch.order.sort_unstable_by(|&a, &b| {
        scratch.local_weight[b as usize]
            .cmp(&scratch.local_weight[a as usize])
            .then_with(|| a.cmp(&b))
    });

    scratch.side.clear();
    scratch.side.resize(nv, 0);
    scratch.placed.clear();
    scratch.placed.resize(nv, 0);

    // Greedy placement in decreasing total incident weight
    for idx in 0..nv {
        let u = scratch.order[idx] as usize;
        let mut gain_a = 0i64; // if u in A (0): outgoing to already-placed B
        let mut gain_b = 0i64; // if u in B (1): incoming from already-placed A
        let os = scratch.out_off[u] as usize;
        let oe = scratch.out_off[u + 1] as usize;
        for &(v, w) in &scratch.out_edges[os..oe] {
            if scratch.placed[v as usize] != 0 && scratch.side[v as usize] == 1 {
                gain_a += i64::from(w);
            }
        }
        let is = scratch.in_off[u] as usize;
        let ie = scratch.in_off[u + 1] as usize;
        for &(x, w) in &scratch.in_edges[is..ie] {
            if scratch.placed[x as usize] != 0 && scratch.side[x as usize] == 0 {
                gain_b += i64::from(w);
            }
        }
        scratch.side[u] = if gain_b > gain_a { 1 } else { 0 };
        scratch.placed[u] = 1;
    }

    // Up to 3 local-search refinement passes
    for _ in 0..3 {
        let mut flipped = false;
        for idx in 0..nv {
            let u = scratch.order[idx] as usize;
            let cur_side = scratch.side[u];
            let mut out_to_b = 0i64;
            let os = scratch.out_off[u] as usize;
            let oe = scratch.out_off[u + 1] as usize;
            for &(v, w) in &scratch.out_edges[os..oe] {
                if scratch.side[v as usize] == 1 {
                    out_to_b += i64::from(w);
                }
            }
            let mut in_from_a = 0i64;
            let is = scratch.in_off[u] as usize;
            let ie = scratch.in_off[u + 1] as usize;
            for &(x, w) in &scratch.in_edges[is..ie] {
                if scratch.side[x as usize] == 0 {
                    in_from_a += i64::from(w);
                }
            }
            let gain = if cur_side == 0 {
                in_from_a - out_to_b
            } else {
                out_to_b - in_from_a
            };
            if gain > 0 {
                scratch.side[u] = 1 - cur_side;
                flipped = true;
            }
        }
        if !flipped {
            break;
        }
    }

    let mut elim_total = 0u32;
    for &(c1, c2, w) in &scratch.digrams {
        let u = scratch.code_to_local[c1 as usize] as usize;
        let v = scratch.code_to_local[c2 as usize] as usize;
        if scratch.side[u] == 0 && scratch.side[v] == 1 {
            elim_total += w;
        }
    }
    elim_total
}

/// Build and emit one block with `BandBipartite` (returns exact timings, final `(m, mark, bits)`, and optional metrics).
#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    let mut tm = BuildTimings::default();
    let (a6a_ns, a6b_ns, f, q_starts, cursors) =
        run_a6a_thin_a6b(core, scratch, records, n as u32, p, limit);
    tm.a6a_ns = a6a_ns;
    tm.a6b_ns = a6b_ns;

    let m = f.m;
    let mark = f.mark;
    let orig_dict_len = core.lens.len();

    // Small block guard: nothing meaningful to contract if m <= 2
    if m <= 2 {
        let tw0 = Instant::now();
        let (bits, _wide) = core.wire_forward_flat_q(m as usize, &cursors);
        tm.wire_ns = tw0.elapsed().as_nanos() as u64;
        let te0 = Instant::now();
        crate::open_core::emit_fwd(
            &core.edges[..m as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark,
            bits,
            out,
        );
        tm.emit_ns = te0.elapsed().as_nanos() as u64;
        let met = if collect_metrics {
            Some(audit_block(
                core,
                scratch,
                m,
                m,
                mark,
                bits,
                orig_dict_len,
                0,
                true,
                n,
            ))
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 1: Sort B bands by dst
    let ts0 = Instant::now();
    sort_bands_by_dst(core, scratch);
    tm.band_sort_ns = ts0.elapsed().as_nanos() as u64;

    // Phase 2: Sequential O(R_thin + B) band-intersection digram census + Max-Directed-Cut
    let tc0 = Instant::now();
    let mut stream = q_starts;
    let mut b_cur = cursors;
    let mut di = 0usize;
    let mut j = 0u32;
    let mut isect_intervals = 0u64;
    let full_short = cfg.mode == DigramMode::FullShort;

    for &tr in &scratch.thin_runs {
        let a = (tr >> 8) as usize;
        let mut rem = u32::from(tr & 0xFF);
        let mut z = stream[a];
        while rem > 0 {
            let ci = b_cur[a];
            let b = core.bands[ci];
            let bend = b.end();
            let bp = scratch.bands_by_dst[di];
            let span = rem.min(bend - z).min(bp.end_dst - j);
            isect_intervals += 1;

            let cnt = span - u32::from(j <= mark && mark < j + span);
            if cnt > 0 {
                let c1 = b.code();
                let c2 = bp.code;
                if c1 != c2 {
                    if c1 < 256 && c2 < 256 {
                        let idx = ((c1 as usize) << 8) | (c2 as usize);
                        let cur = scratch.lit_counts[idx];
                        if cur == 0 {
                            scratch.lit_touched.push(idx as u16);
                        }
                        scratch.lit_counts[idx] = cur + cnt;
                    } else if full_short {
                        let l1 = core.lens[c1 as usize];
                        let l2 = core.lens[c2 as usize];
                        if l1 != LONG && l2 != LONG && usize::from(l1) + usize::from(l2) <= INLINE {
                            scratch.pair_ht.add_count(c1, c2, cnt);
                        }
                    }
                }
            }

            j += span;
            z += span;
            rem -= span;
            if z == bend {
                b_cur[a] = ci + 1;
            }
            if j == bp.end_dst {
                di += 1;
            }
        }
        stream[a] = z;
    }
    debug_assert_eq!(j, m);
    debug_assert_eq!(di, scratch.bands_by_dst.len());

    // Collect count >= 2 digrams (strictly enforcing tau = 2, 0% one-use!)
    scratch.digrams.clear();
    for &idx16 in &scratch.lit_touched {
        let idx = usize::from(idx16);
        let w = scratch.lit_counts[idx];
        scratch.lit_counts[idx] = 0;
        if w >= 2 {
            scratch
                .digrams
                .push(((idx >> 8) as u32, (idx & 0xFF) as u32, w));
        }
    }
    if full_short {
        for &slot in &scratch.pair_ht.touched {
            let w = scratch.pair_ht.vals[slot];
            if w >= 2 {
                let k = scratch.pair_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
            }
        }
    }

    let elim_total = solve_max_directed_cut(orig_dict_len, scratch);
    tm.census_cut_ns = tc0.elapsed().as_nanos() as u64;

    // Gate check: fall back cleanly to plain flat-Q wiring if below min_cut_frac
    if elim_total == 0 || (elim_total as f64) < cfg.min_cut_frac * (m as f64) {
        // Clean up touched scratch
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
        }
        scratch.lit_touched.clear();
        if full_short {
            scratch.pair_ht.clear();
        }
        let tw0 = Instant::now();
        let (bits, _wide) = core.wire_forward_flat_q(m as usize, &cursors);
        tm.wire_ns = tw0.elapsed().as_nanos() as u64;

        let te0 = Instant::now();
        if cfg.four_lane {
            crate::open_core::emit_fwd_4lane_online(
                &mut core.edges[..m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                n,
                mark,
                bits,
                &mut core.lane_bufs,
                out,
            );
        } else {
            crate::open_core::emit_fwd(
                &core.edges[..m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                n,
                mark,
                bits,
                out,
            );
        }
        tm.emit_ns = te0.elapsed().as_nanos() as u64;

        let met = if collect_metrics {
            Some(audit_block(
                core,
                scratch,
                m,
                m,
                mark,
                bits,
                orig_dict_len,
                isect_intervals,
                true,
                n,
            ))
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 2b: Dictionary materialisation for selected digrams (side[c1]==0 && side[c2]==1)
    let td0 = Instant::now();
    if full_short {
        scratch.pair_ht.clear_vals_keep_keys();
    }
    let mut fused_minted = 0u32;
    for i in 0..scratch.digrams.len() {
        let (c1, c2, _w) = scratch.digrams[i];
        let u = scratch.code_to_local[c1 as usize] as usize;
        let v = scratch.code_to_local[c2 as usize] as usize;
        if scratch.side[u] == 0 && scratch.side[v] == 1 {
            let l1 = usize::from(core.lens[c1 as usize]);
            let l2 = usize::from(core.lens[c2 as usize]);
            let new_len = l1 + l2;
            debug_assert!(new_len <= INLINE);
            let mut slot = [0u8; INLINE];
            slot[..l1].copy_from_slice(&core.inline16[c1 as usize][..l1]);
            slot[l1..new_len].copy_from_slice(&core.inline16[c2 as usize][..l2]);
            let new_code = core.lens.len() as u32;
            core.inline16.push(slot);
            core.lens.push(new_len as u8);
            fused_minted += 1;
            if c1 < 256 && c2 < 256 {
                let idx = ((c1 as usize) << 8) | (c2 as usize);
                scratch.lit_fused[idx] = new_code;
            } else {
                scratch.pair_ht.set_existing(c1, c2, new_code);
            }
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }
    tm.dict_mat_ns = td0.elapsed().as_nanos() as u64;

    // Phase 3a: Build kept_bits (14.5 KiB L1d) and optional prefix-sum rank1 table (7.2 KiB L1d)
    let tr0 = Instant::now();
    let nwords = ((m as usize) + 63) >> 6;
    if scratch.kept_bits.len() < nwords {
        scratch.kept_bits.resize(nwords, !0u64);
    }
    scratch.kept_bits[..nwords].fill(!0u64);
    if (m & 63) != 0 {
        scratch.kept_bits[nwords - 1] = (1u64 << (m & 63)) - 1;
    }

    stream = q_starts;
    b_cur = cursors;
    di = 0;
    j = 0;
    for &tr in &scratch.thin_runs {
        let a = (tr >> 8) as usize;
        let mut rem = u32::from(tr & 0xFF);
        let mut z = stream[a];
        while rem > 0 {
            let ci = b_cur[a];
            let b = core.bands[ci];
            let bend = b.end();
            let bp = scratch.bands_by_dst[di];
            let span = rem.min(bend - z).min(bp.end_dst - j);

            let c1 = b.code();
            let c2 = bp.code;
            let fused = if c1 < 256 && c2 < 256 {
                scratch.lit_fused[((c1 as usize) << 8) | (c2 as usize)]
            } else if full_short && c1 != c2 {
                scratch.pair_ht.get(c1, c2)
            } else {
                0
            };
            if fused != 0 {
                clear_range(&mut scratch.kept_bits[..nwords], j, span);
            }

            j += span;
            z += span;
            rem -= span;
            if z == bend {
                b_cur[a] = ci + 1;
            }
            if j == bp.end_dst {
                di += 1;
            }
        }
        stream[a] = z;
    }
    // Always preserve mark
    scratch.kept_bits[(mark >> 6) as usize] |= 1u64 << (mark & 63);

    let (m_final, mark_final) = if cfg.compact {
        if scratch.prefix.len() < nwords + 1 {
            scratch.prefix.resize(nwords + 1, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            scratch.prefix[w] = acc;
            acc += scratch.kept_bits[w].count_ones();
        }
        scratch.prefix[nwords] = acc;
        debug_assert_eq!(acc, m - elim_total);
        let mf = rank1(&scratch.kept_bits, &scratch.prefix, mark);
        (acc, mf)
    } else {
        (m, mark)
    };
    tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;

    // Phase 3b: Direct fused wiring (ZERO reads from edges, sequential q_ranks reads!)
    let tw0 = Instant::now();
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    if core.edges.len() < m_final as usize {
        core.edges.resize(m_final as usize, 0);
    }
    core.extra.clear();
    if wide {
        core.extra.resize(m_final as usize, 0);
    }

    stream = q_starts;
    b_cur = cursors;
    di = 0;
    j = 0;
    let kept_bits = &scratch.kept_bits[..nwords];
    let prefix = &scratch.prefix;
    let q_ranks = &core.q_ranks;

    if cfg.compact {
        for &tr in &scratch.thin_runs {
            let a = (tr >> 8) as usize;
            let mut rem = u32::from(tr & 0xFF);
            let mut z = stream[a];
            while rem > 0 {
                let ci = b_cur[a];
                let b = core.bands[ci];
                let bend = b.end();
                let bstart = if ci == 0 { 0 } else { core.bands[ci - 1].end() };
                let bp = scratch.bands_by_dst[di];
                let span = rem.min(bend - z).min(bp.end_dst - j);

                let c1 = b.code();
                let c2 = bp.code;
                let fused = if c1 < 256 && c2 < 256 {
                    scratch.lit_fused[((c1 as usize) << 8) | (c2 as usize)]
                } else if full_short && c1 != c2 {
                    scratch.pair_ht.get(c1, c2)
                } else {
                    0
                };
                let u0 = b.dst() + (z - bstart);
                let mut ru = rank1(kept_bits, prefix, u0);

                if fused != 0 {
                    let zp0 = (bp.z_start + (j - bp.dst)) as usize;
                    let pack_fused = if wide { 0 } else { fused << bits };
                    let has_mark = j <= mark && mark < j + span;
                    if !has_mark {
                        let v_slice = &q_ranks[zp0..zp0 + span as usize];
                        let dst_e = &mut core.edges[ru as usize..ru as usize + span as usize];
                        if wide {
                            core.extra[ru as usize..ru as usize + span as usize].fill(fused);
                        }
                        for (e_slot, &v) in dst_e.iter_mut().zip(v_slice.iter()) {
                            let rv = rank1(kept_bits, prefix, v);
                            *e_slot = pack_fused | rv;
                        }
                    } else {
                        let pack_c1 = if wide { 0 } else { c1 << bits };
                        for t in 0..span {
                            let jt = j + t;
                            let ut = u0 + t;
                            if jt == mark {
                                if is_kept(kept_bits, ut) {
                                    core.edges[ru as usize] = pack_c1 | mark_final;
                                    if wide {
                                        core.extra[ru as usize] = c1;
                                    }
                                    ru += 1;
                                }
                            } else {
                                debug_assert!(is_kept(kept_bits, ut));
                                let v = q_ranks[zp0 + t as usize];
                                let rv = rank1(kept_bits, prefix, v);
                                core.edges[ru as usize] = pack_fused | rv;
                                if wide {
                                    core.extra[ru as usize] = fused;
                                }
                                ru += 1;
                            }
                        }
                    }
                } else {
                    let rj0 = rank1(kept_bits, prefix, j);
                    let pack_c1 = if wide { 0 } else { c1 << bits };
                    for t in 0..span {
                        let ut = u0 + t;
                        if is_kept(kept_bits, ut) {
                            core.edges[ru as usize] = pack_c1 | (rj0 + t);
                            if wide {
                                core.extra[ru as usize] = c1;
                            }
                            ru += 1;
                        }
                    }
                }

                j += span;
                z += span;
                rem -= span;
                if z == bend {
                    b_cur[a] = ci + 1;
                }
                if j == bp.end_dst {
                    di += 1;
                }
            }
            stream[a] = z;
        }
    } else {
        // Uncompacted: write directly to edges[u0 + t]
        for &tr in &scratch.thin_runs {
            let a = (tr >> 8) as usize;
            let mut rem = u32::from(tr & 0xFF);
            let mut z = stream[a];
            while rem > 0 {
                let ci = b_cur[a];
                let b = core.bands[ci];
                let bend = b.end();
                let bstart = if ci == 0 { 0 } else { core.bands[ci - 1].end() };
                let bp = scratch.bands_by_dst[di];
                let span = rem.min(bend - z).min(bp.end_dst - j);

                let c1 = b.code();
                let c2 = bp.code;
                let fused = if c1 < 256 && c2 < 256 {
                    scratch.lit_fused[((c1 as usize) << 8) | (c2 as usize)]
                } else if full_short && c1 != c2 {
                    scratch.pair_ht.get(c1, c2)
                } else {
                    0
                };
                let u0 = b.dst() + (z - bstart);

                if fused != 0 {
                    let zp0 = (bp.z_start + (j - bp.dst)) as usize;
                    let pack_fused = if wide { 0 } else { fused << bits };
                    let has_mark = j <= mark && mark < j + span;
                    if !has_mark {
                        let v_slice = &q_ranks[zp0..zp0 + span as usize];
                        let dst_e = &mut core.edges[u0 as usize..u0 as usize + span as usize];
                        if wide {
                            core.extra[u0 as usize..u0 as usize + span as usize].fill(fused);
                        }
                        for (e_slot, &v) in dst_e.iter_mut().zip(v_slice.iter()) {
                            *e_slot = pack_fused | v;
                        }
                    } else {
                        let pack_c1 = if wide { 0 } else { c1 << bits };
                        for t in 0..span {
                            let jt = j + t;
                            let ut = u0 + t;
                            if jt == mark {
                                if is_kept(kept_bits, ut) {
                                    core.edges[ut as usize] = pack_c1 | mark;
                                    if wide {
                                        core.extra[ut as usize] = c1;
                                    }
                                }
                            } else {
                                let v = q_ranks[zp0 + t as usize];
                                core.edges[ut as usize] = pack_fused | v;
                                if wide {
                                    core.extra[ut as usize] = fused;
                                }
                            }
                        }
                    }
                } else {
                    let pack_c1 = if wide { 0 } else { c1 << bits };
                    for t in 0..span {
                        let ut = u0 + t;
                        if is_kept(kept_bits, ut) {
                            core.edges[ut as usize] = pack_c1 | (j + t);
                            if wide {
                                core.extra[ut as usize] = c1;
                            }
                        }
                    }
                }

                j += span;
                z += span;
                rem -= span;
                if z == bend {
                    b_cur[a] = ci + 1;
                }
                if j == bp.end_dst {
                    di += 1;
                }
            }
            stream[a] = z;
        }
    }

    // Reset touched tables for next block (charged inside wire_ns!)
    for &idx16 in &scratch.lit_touched {
        scratch.lit_fused[usize::from(idx16)] = 0;
    }
    scratch.lit_touched.clear();
    if full_short {
        scratch.pair_ht.clear();
    }
    tm.wire_ns = tw0.elapsed().as_nanos() as u64;

    // Emit using exact production forward consumer (1-lane or 4-lane)
    let te0 = Instant::now();
    if cfg.four_lane {
        crate::open_core::emit_fwd_4lane_online(
            &mut core.edges[..m_final as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark_final,
            bits,
            &mut core.lane_bufs,
            out,
        );
    } else {
        crate::open_core::emit_fwd(
            &core.edges[..m_final as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark_final,
            bits,
            out,
        );
    }
    tm.emit_ns = te0.elapsed().as_nanos() as u64;

    let met = if collect_metrics {
        let mut bm = audit_block(
            core,
            scratch,
            m,
            m_final,
            mark_final,
            bits,
            orig_dict_len,
            isect_intervals,
            false,
            n,
        );
        bm.fused_codes_minted = u64::from(fused_minted);
        Some(bm)
    } else {
        None
    };

    (tm, met)
}

/// v2 constructor-golf optimisation of `BandBipartite`:
/// 1. Production 1-pass `outq` A6a + compact `thin_runs` (eliminates 2-pass flat-Q scatter);
///    post-gate sequential `Reader::wire` decode into `q_ranks` (skipped entirely on fallback).
/// 2. Active-byte remapping into L1d-resident `dense_counts` (`u32`) and `dense_fused` (`u16`).
/// 3. Sequential `elim_v`/`elim_code` capture in Pass 3a + Band-Order sequential `edges` wiring
///    in Pass 3b (eliminates 256-way `L`-order scatter writes to `edges`).
#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v2(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    let mut tm = BuildTimings::default();
    let (a6a_ns, a6b_ns, f, heads, cursors) =
        core.run_a6a_a6b_outq_thin(&mut scratch.thin_runs, records, n as u32, p, limit, out);
    tm.a6a_ns = a6a_ns;
    tm.a6b_ns = a6b_ns;

    let m = f.m;
    let mark = f.mark;
    let orig_dict_len = core.lens.len();

    if m <= 2 {
        let tw0 = Instant::now();
        let (bits, _wide) = core.wire_forward_outq(m as usize, &heads, &cursors, out);
        tm.wire_ns = tw0.elapsed().as_nanos() as u64;
        let te0 = Instant::now();
        crate::open_core::emit_fwd(
            &core.edges[..m as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark,
            bits,
            out,
        );
        tm.emit_ns = te0.elapsed().as_nanos() as u64;
        let met = if collect_metrics {
            let mut bm = audit_block(core, scratch, m, m, mark, bits, orig_dict_len, 0, true, n);
            bm.peak_scratch_bytes = scratch.peak_bytes_v2(core, m as usize, 1, false);
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Active-byte remapping so lit tables stay L1d/L2-resident
    let mut byte_to_dense = [255u8; 256];
    let mut dense_to_byte = [0u8; 256];
    let mut k_bytes = 0usize;
    for a in 0..256 {
        if f.thin[a] > 0 || f.thick_rows[a] > 0 {
            byte_to_dense[a] = k_bytes as u8;
            dense_to_byte[k_bytes] = a as u8;
            k_bytes += 1;
        }
    }
    let stride = k_bytes.max(1);

    // Phase 1: Sort B bands by dst
    let ts0 = Instant::now();
    sort_bands_by_dst(core, scratch);
    tm.band_sort_ns = ts0.elapsed().as_nanos() as u64;

    // Phase 2: Sequential band-intersection census + greedy Max-Directed-Cut
    let tc0 = Instant::now();
    let q_starts = starts(f.thin);
    let mut stream = q_starts;
    let mut b_cur = cursors;
    let mut di = 0usize;
    let mut j = 0u32;
    let mut isect_intervals = 0u64;
    let full_short = cfg.mode == DigramMode::FullShort;

    for &tr in &scratch.thin_runs {
        let a = (tr >> 8) as usize;
        let mut rem = u32::from(tr & 0xFF);
        let mut z = stream[a];
        while rem > 0 {
            let ci = b_cur[a];
            let b = core.bands[ci];
            let bend = b.end();
            let bp = scratch.bands_by_dst[di];
            let span = rem.min(bend - z).min(bp.end_dst - j);
            isect_intervals += 1;

            let cnt = span - u32::from(j <= mark && mark < j + span);
            if cnt > 0 {
                let c1 = b.code();
                let c2 = bp.code;
                if c1 != c2 {
                    if c1 < 256 && c2 < 256 {
                        let d1 = usize::from(byte_to_dense[c1 as usize]);
                        let d2 = usize::from(byte_to_dense[c2 as usize]);
                        let idx = d1 * stride + d2;
                        let cur = scratch.dense_counts[idx];
                        if cur == 0 {
                            scratch.dense_touched.push(idx as u16);
                        }
                        scratch.dense_counts[idx] = cur + cnt;
                    } else if full_short {
                        let l1 = core.lens[c1 as usize];
                        let l2 = core.lens[c2 as usize];
                        if l1 != LONG && l2 != LONG && usize::from(l1) + usize::from(l2) <= INLINE {
                            scratch.pair_ht.add_count(c1, c2, cnt);
                        }
                    }
                }
            }

            j += span;
            z += span;
            rem -= span;
            if z == bend {
                b_cur[a] = ci + 1;
            }
            if j == bp.end_dst {
                di += 1;
            }
        }
        stream[a] = z;
    }
    debug_assert_eq!(j, m);
    debug_assert_eq!(di, scratch.bands_by_dst.len());

    scratch.digrams.clear();
    for &idx16 in &scratch.dense_touched {
        let idx = usize::from(idx16);
        let w = scratch.dense_counts[idx];
        scratch.dense_counts[idx] = 0;
        if w >= 2 {
            let d1 = idx / stride;
            let d2 = idx % stride;
            scratch.digrams.push((
                u32::from(dense_to_byte[d1]),
                u32::from(dense_to_byte[d2]),
                w,
            ));
        }
    }
    if full_short {
        for &slot in &scratch.pair_ht.touched {
            let w = scratch.pair_ht.vals[slot];
            if w >= 2 {
                let k = scratch.pair_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
            }
        }
    }

    let elim_total = solve_max_directed_cut(orig_dict_len, scratch);
    tm.census_cut_ns = tc0.elapsed().as_nanos() as u64;

    // Gate check: fall back directly to production wire_forward_outq (skips q_ranks decode!)
    if elim_total == 0 || (elim_total as f64) < cfg.min_cut_frac * (m as f64) {
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
        }
        scratch.dense_touched.clear();
        if full_short {
            scratch.pair_ht.clear();
        }
        let tw0 = Instant::now();
        let (bits, _wide) = core.wire_forward_outq(m as usize, &heads, &cursors, out);
        tm.wire_ns = tw0.elapsed().as_nanos() as u64;

        let te0 = Instant::now();
        if cfg.four_lane {
            crate::open_core::emit_fwd_4lane_online(
                &mut core.edges[..m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                n,
                mark,
                bits,
                &mut core.lane_bufs,
                out,
            );
        } else {
            crate::open_core::emit_fwd(
                &core.edges[..m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                n,
                mark,
                bits,
                out,
            );
        }
        tm.emit_ns = te0.elapsed().as_nanos() as u64;

        let met = if collect_metrics {
            let mut bm = audit_block(
                core,
                scratch,
                m,
                m,
                mark,
                bits,
                orig_dict_len,
                isect_intervals,
                true,
                n,
            );
            bm.peak_scratch_bytes = scratch.peak_bytes_v2(core, m as usize, k_bytes, full_short);
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 2b: Dictionary materialisation into L1d dense_fused (u16) + optional pair_ht
    let td0 = Instant::now();
    if full_short {
        scratch.pair_ht.clear_vals_keep_keys();
    }
    let mut fused_minted = 0u32;
    let mut lit_overflow = false;
    for i in 0..scratch.digrams.len() {
        let (c1, c2, _w) = scratch.digrams[i];
        let u = scratch.code_to_local[c1 as usize] as usize;
        let v = scratch.code_to_local[c2 as usize] as usize;
        if scratch.side[u] == 0 && scratch.side[v] == 1 {
            let l1 = usize::from(core.lens[c1 as usize]);
            let l2 = usize::from(core.lens[c2 as usize]);
            let new_len = l1 + l2;
            debug_assert!(new_len <= INLINE);
            let mut slot = [0u8; INLINE];
            slot[..l1].copy_from_slice(&core.inline16[c1 as usize][..l1]);
            slot[l1..new_len].copy_from_slice(&core.inline16[c2 as usize][..l2]);
            let new_code = core.lens.len() as u32;
            core.inline16.push(slot);
            core.lens.push(new_len as u8);
            fused_minted += 1;
            if c1 < 256 && c2 < 256 {
                let d1 = usize::from(byte_to_dense[c1 as usize]);
                let d2 = usize::from(byte_to_dense[c2 as usize]);
                let idx = d1 * stride + d2;
                if new_code < u32::from(u16::MAX) {
                    scratch.dense_fused[idx] = new_code as u16;
                } else {
                    scratch.dense_fused[idx] = u16::MAX;
                    scratch.pair_ht.add_count(c1, c2, new_code);
                    lit_overflow = true;
                }
            } else {
                scratch.pair_ht.set_existing(c1, c2, new_code);
            }
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }
    tm.dict_mat_ns = td0.elapsed().as_nanos() as u64;

    // Phase 3a: Sequential outq -> q_ranks decode + kept_bits + sequential elim_v/elim_code + prefix
    let tr0 = Instant::now();
    core.decode_outq_to_flat_q(m as usize, &heads, &f.thin, out);
    tm.qdec_ns = tr0.elapsed().as_nanos() as u64;

    let nwords = ((m as usize) + 63) >> 6;
    if scratch.kept_bits.len() < nwords {
        scratch.kept_bits.resize(nwords, !0u64);
    }
    scratch.kept_bits[..nwords].fill(!0u64);
    if (m & 63) != 0 {
        scratch.kept_bits[nwords - 1] = (1u64 << (m & 63)) - 1;
    }
    scratch.elim_v.clear();
    scratch.elim_v.reserve(elim_total as usize);
    scratch.elim_code.clear();
    scratch.elim_code.reserve(elim_total as usize);

    stream = q_starts;
    b_cur = cursors;
    di = 0;
    j = 0;
    for &tr in &scratch.thin_runs {
        let a = (tr >> 8) as usize;
        let mut rem = u32::from(tr & 0xFF);
        let mut z = stream[a];
        while rem > 0 {
            let ci = b_cur[a];
            let b = core.bands[ci];
            let bend = b.end();
            let bp = scratch.bands_by_dst[di];
            let span = rem.min(bend - z).min(bp.end_dst - j);

            let c1 = b.code();
            let c2 = bp.code;
            let fused = if c1 < 256 && c2 < 256 {
                let d1 = usize::from(byte_to_dense[c1 as usize]);
                let d2 = usize::from(byte_to_dense[c2 as usize]);
                let fv = scratch.dense_fused[d1 * stride + d2];
                if fv == u16::MAX && lit_overflow {
                    scratch.pair_ht.get(c1, c2)
                } else {
                    u32::from(fv)
                }
            } else if full_short && c1 != c2 {
                scratch.pair_ht.get(c1, c2)
            } else {
                0
            };

            if fused != 0 {
                let zp0 = (bp.z_start + (j - bp.dst)) as usize;
                let has_mark = j <= mark && mark < j + span;
                if !has_mark {
                    clear_range(&mut scratch.kept_bits[..nwords], j, span);
                    scratch
                        .elim_v
                        .extend_from_slice(&core.q_ranks[zp0..zp0 + span as usize]);
                    scratch
                        .elim_code
                        .resize(scratch.elim_code.len() + span as usize, fused);
                } else {
                    for t in 0..span {
                        let jt = j + t;
                        if jt != mark {
                            scratch.kept_bits[(jt >> 6) as usize] &= !(1u64 << (jt & 63));
                            scratch.elim_v.push(core.q_ranks[zp0 + t as usize]);
                            scratch.elim_code.push(fused);
                        }
                    }
                }
            }

            j += span;
            z += span;
            rem -= span;
            if z == bend {
                b_cur[a] = ci + 1;
            }
            if j == bp.end_dst {
                di += 1;
            }
        }
        stream[a] = z;
    }
    debug_assert_eq!(scratch.elim_v.len(), elim_total as usize);

    // Reset dense_fused and pair_ht immediately (no longer needed in Pass 3b!)
    for &idx16 in &scratch.dense_touched {
        scratch.dense_fused[usize::from(idx16)] = 0;
    }
    scratch.dense_touched.clear();
    if full_short || lit_overflow {
        scratch.pair_ht.clear();
    }

    // Build prefix-sum rank1 table (always needed for elim_idx = j - rank1(j)!)
    if scratch.prefix.len() < nwords + 1 {
        scratch.prefix.resize(nwords + 1, 0);
    }
    let mut acc = 0u32;
    for w in 0..nwords {
        scratch.prefix[w] = acc;
        acc += scratch.kept_bits[w].count_ones();
    }
    scratch.prefix[nwords] = acc;
    debug_assert_eq!(acc, m - elim_total);

    let (m_final, mark_final) = if cfg.compact {
        (acc, rank1(&scratch.kept_bits, &scratch.prefix, mark))
    } else {
        (m, mark)
    };
    tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;

    // Phase 3b: Band-Order Sequential Wiring (ZERO thin_runs, ZERO bands_by_dst, ZERO 256-way scatter!)
    let tw0 = Instant::now();
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    if core.edges.len() < m_final as usize {
        core.edges.resize(m_final as usize, 0);
    }
    core.extra.clear();
    if wide {
        core.extra.resize(m_final as usize, 0);
    }

    let kept_bits = &scratch.kept_bits[..nwords];
    let prefix = &scratch.prefix;
    let elim_v = &scratch.elim_v;
    let elim_code = &scratch.elim_code;
    let q_ranks = &core.q_ranks;

    let mut k = 0usize;
    if cfg.compact && !wide {
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
            for &b in &core.bands[cursors[a]..end] {
                let bend = b.end() as usize;
                let span = bend - k;
                let u0 = b.dst();
                let pack_c1 = b.code() << bits;
                let mut ru = rank1(kept_bits, prefix, u0) as usize;
                let qs = &q_ranks[k..bend];
                for t in 0..span {
                    let jt = qs[t];
                    if is_kept(kept_bits, jt) {
                        if is_kept(kept_bits, u0 + t as u32) {
                            let rj = rank1(kept_bits, prefix, jt);
                            core.edges[ru] = pack_c1 | rj;
                            ru += 1;
                        }
                    } else {
                        let rj = rank1(kept_bits, prefix, jt);
                        let ei = (jt - rj) as usize;
                        let v = elim_v[ei];
                        let fc = elim_code[ei];
                        let rv = rank1(kept_bits, prefix, v);
                        core.edges[ru] = (fc << bits) | rv;
                        ru += 1;
                    }
                }
                k = bend;
            }
        }
    } else if cfg.compact {
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
            for &b in &core.bands[cursors[a]..end] {
                let bend = b.end() as usize;
                let span = bend - k;
                let u0 = b.dst();
                let c1 = b.code();
                let mut ru = rank1(kept_bits, prefix, u0) as usize;
                let qs = &q_ranks[k..bend];
                for t in 0..span {
                    let jt = qs[t];
                    if is_kept(kept_bits, jt) {
                        if is_kept(kept_bits, u0 + t as u32) {
                            let rj = rank1(kept_bits, prefix, jt);
                            core.edges[ru] = rj;
                            core.extra[ru] = c1;
                            ru += 1;
                        }
                    } else {
                        let rj = rank1(kept_bits, prefix, jt);
                        let ei = (jt - rj) as usize;
                        let v = elim_v[ei];
                        let fc = elim_code[ei];
                        let rv = rank1(kept_bits, prefix, v);
                        core.edges[ru] = rv;
                        core.extra[ru] = fc;
                        ru += 1;
                    }
                }
                k = bend;
            }
        }
    } else {
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
            for &b in &core.bands[cursors[a]..end] {
                let bend = b.end() as usize;
                let span = bend - k;
                let u0 = b.dst();
                let c1 = b.code();
                let pack_c1 = if wide { 0 } else { c1 << bits };
                let qs = &q_ranks[k..bend];
                for t in 0..span {
                    let jt = qs[t];
                    let ut = u0 + t as u32;
                    if is_kept(kept_bits, jt) {
                        if is_kept(kept_bits, ut) {
                            core.edges[ut as usize] = pack_c1 | jt;
                            if wide {
                                core.extra[ut as usize] = c1;
                            }
                        }
                    } else {
                        let rj = rank1(kept_bits, prefix, jt);
                        let ei = (jt - rj) as usize;
                        let v = elim_v[ei];
                        let fc = elim_code[ei];
                        core.edges[ut as usize] = if wide { v } else { (fc << bits) | v };
                        if wide {
                            core.extra[ut as usize] = fc;
                        }
                    }
                }
                k = bend;
            }
        }
    }
    tm.wire_ns = tw0.elapsed().as_nanos() as u64;

    // Emit using exact production forward consumer
    let te0 = Instant::now();
    if cfg.four_lane {
        crate::open_core::emit_fwd_4lane_online(
            &mut core.edges[..m_final as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark_final,
            bits,
            &mut core.lane_bufs,
            out,
        );
    } else {
        crate::open_core::emit_fwd(
            &core.edges[..m_final as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark_final,
            bits,
            out,
        );
    }
    tm.emit_ns = te0.elapsed().as_nanos() as u64;

    let met = if collect_metrics {
        let mut bm = audit_block(
            core,
            scratch,
            m,
            m_final,
            mark_final,
            bits,
            orig_dict_len,
            isect_intervals,
            false,
            n,
        );
        bm.fused_codes_minted = u64::from(fused_minted);
        bm.peak_scratch_bytes = scratch.peak_bytes_v2(core, m as usize, k_bytes, full_short);
        Some(bm)
    } else {
        None
    };

    (tm, met)
}

#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v3(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    let mut tm = BuildTimings::default();
    let (a6a_ns, a6b_ns, f, heads, cursors) =
        core.run_a6a_a6b_outq_thin(&mut scratch.thin_runs, records, n as u32, p, limit, out);
    tm.a6a_ns = a6a_ns;
    tm.a6b_ns = a6b_ns;

    let m = f.m;
    let mark = f.mark;
    let orig_dict_len = core.lens.len();

    if m <= 2 {
        let tw0 = Instant::now();
        let (bits, _wide) = core.wire_forward_outq(m as usize, &heads, &cursors, out);
        tm.wire_ns = tw0.elapsed().as_nanos() as u64;
        let te0 = Instant::now();
        crate::open_core::emit_fwd(
            &core.edges[..m as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark,
            bits,
            out,
        );
        tm.emit_ns = te0.elapsed().as_nanos() as u64;
        let met = if collect_metrics {
            let mut bm = audit_block(core, scratch, m, m, mark, bits, orig_dict_len, 0, true, n);
            bm.peak_scratch_bytes = scratch.peak_bytes_v2(core, m as usize, 1, false);
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Active-byte remapping so lit tables stay L1d/L2-resident
    let mut byte_to_dense = [255u8; 256];
    let mut dense_to_byte = [0u8; 256];
    let mut k_bytes = 0usize;
    for a in 0..256 {
        if f.thin[a] > 0 || f.thick_rows[a] > 0 {
            byte_to_dense[a] = k_bytes as u8;
            dense_to_byte[k_bytes] = a as u8;
            k_bytes += 1;
        }
    }
    let stride = k_bytes.max(1);

    // Phase 1: Sort B bands by dst
    let ts0 = Instant::now();
    sort_bands_by_dst(core, scratch);
    tm.band_sort_ns = ts0.elapsed().as_nanos() as u64;

    // Phase 2: Sequential band-intersection census + greedy Max-Directed-Cut
    let tc0 = Instant::now();
    let q_starts = starts(f.thin);
    let mut stream = q_starts;
    let mut b_cur = cursors;
    let mut di = 0usize;
    let mut j = 0u32;
    let mut isect_intervals = 0u64;
    let full_short = cfg.mode == DigramMode::FullShort;
    scratch.iv_rec.clear();
    scratch.iv_pairs.clear();

    for &tr in &scratch.thin_runs {
        let a = (tr >> 8) as usize;
        let mut rem = u32::from(tr & 0xFF);
        let mut z = stream[a];
        while rem > 0 {
            let ci = b_cur[a];
            let b = core.bands[ci];
            let bend = b.end();
            let bp = scratch.bands_by_dst[di];
            let span = rem.min(bend - z).min(bp.end_dst - j);
            isect_intervals += 1;

            let cnt = span - u32::from(j <= mark && mark < j + span);
            let c1 = b.code();
            let c2 = bp.code;
            // Record: zp0 (32) | key (16) << 32 | span (8) << 48 | kind (8) << 56.
            // kind 0: never fused; 1: literal digram, key = dense index; 2: short-word pair,
            // (c1, c2) appended to iv_pairs in interval order.
            let zp0 = u64::from(bp.z_start + (j - bp.dst));
            let mut rec = zp0 | (u64::from(span) << 48);
            if c1 != c2 {
                if c1 < 256 && c2 < 256 {
                    let d1 = usize::from(byte_to_dense[c1 as usize]);
                    let d2 = usize::from(byte_to_dense[c2 as usize]);
                    let idx = d1 * stride + d2;
                    rec |= ((idx as u64) << 32) | (1u64 << 56);
                    if cnt > 0 {
                        let cur = scratch.dense_counts[idx];
                        if cur == 0 {
                            scratch.dense_touched.push(idx as u16);
                        }
                        scratch.dense_counts[idx] = cur + cnt;
                    }
                } else if full_short {
                    let l1 = core.lens[c1 as usize];
                    let l2 = core.lens[c2 as usize];
                    if l1 != LONG && l2 != LONG && usize::from(l1) + usize::from(l2) <= INLINE {
                        rec |= 2u64 << 56;
                        scratch.iv_pairs.push((c1, c2));
                        if cnt > 0 {
                            scratch.pair_ht.add_count(c1, c2, cnt);
                        }
                    }
                }
            }
            scratch.iv_rec.push(rec);

            j += span;
            z += span;
            rem -= span;
            if z == bend {
                b_cur[a] = ci + 1;
            }
            if j == bp.end_dst {
                di += 1;
            }
        }
        stream[a] = z;
    }
    debug_assert_eq!(j, m);
    debug_assert_eq!(di, scratch.bands_by_dst.len());

    scratch.digrams.clear();
    for &idx16 in &scratch.dense_touched {
        let idx = usize::from(idx16);
        let w = scratch.dense_counts[idx];
        scratch.dense_counts[idx] = 0;
        if w >= 2 {
            let d1 = idx / stride;
            let d2 = idx % stride;
            scratch.digrams.push((
                u32::from(dense_to_byte[d1]),
                u32::from(dense_to_byte[d2]),
                w,
            ));
        }
    }
    if full_short {
        for &slot in &scratch.pair_ht.touched {
            let w = scratch.pair_ht.vals[slot];
            if w >= 2 {
                let k = scratch.pair_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
            }
        }
    }

    let elim_total = solve_max_directed_cut(orig_dict_len, scratch);
    tm.census_cut_ns = tc0.elapsed().as_nanos() as u64;

    // Gate check: fall back directly to production wire_forward_outq (skips q_ranks decode!)
    if elim_total == 0 || (elim_total as f64) < cfg.min_cut_frac * (m as f64) {
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
        }
        scratch.dense_touched.clear();
        if full_short {
            scratch.pair_ht.clear();
        }
        let tw0 = Instant::now();
        let (bits, _wide) = core.wire_forward_outq(m as usize, &heads, &cursors, out);
        tm.wire_ns = tw0.elapsed().as_nanos() as u64;

        let te0 = Instant::now();
        if cfg.four_lane {
            crate::open_core::emit_fwd_4lane_online(
                &mut core.edges[..m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                n,
                mark,
                bits,
                &mut core.lane_bufs,
                out,
            );
        } else {
            crate::open_core::emit_fwd(
                &core.edges[..m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                n,
                mark,
                bits,
                out,
            );
        }
        tm.emit_ns = te0.elapsed().as_nanos() as u64;

        let met = if collect_metrics {
            let mut bm = audit_block(
                core,
                scratch,
                m,
                m,
                mark,
                bits,
                orig_dict_len,
                isect_intervals,
                true,
                n,
            );
            bm.peak_scratch_bytes = scratch.peak_bytes_v3(core, m as usize, k_bytes, full_short);
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 2b: Dictionary materialisation into L1d dense_fused (u16) + optional pair_ht
    let td0 = Instant::now();
    if full_short {
        scratch.pair_ht.clear_vals_keep_keys();
    }
    let mut fused_minted = 0u32;
    let mut lit_overflow = false;
    for i in 0..scratch.digrams.len() {
        let (c1, c2, _w) = scratch.digrams[i];
        let u = scratch.code_to_local[c1 as usize] as usize;
        let v = scratch.code_to_local[c2 as usize] as usize;
        if scratch.side[u] == 0 && scratch.side[v] == 1 {
            let l1 = usize::from(core.lens[c1 as usize]);
            let l2 = usize::from(core.lens[c2 as usize]);
            let new_len = l1 + l2;
            debug_assert!(new_len <= INLINE);
            let mut slot = [0u8; INLINE];
            slot[..l1].copy_from_slice(&core.inline16[c1 as usize][..l1]);
            slot[l1..new_len].copy_from_slice(&core.inline16[c2 as usize][..l2]);
            let new_code = core.lens.len() as u32;
            core.inline16.push(slot);
            core.lens.push(new_len as u8);
            fused_minted += 1;
            if c1 < 256 && c2 < 256 {
                let d1 = usize::from(byte_to_dense[c1 as usize]);
                let d2 = usize::from(byte_to_dense[c2 as usize]);
                let idx = d1 * stride + d2;
                if new_code < u32::from(u16::MAX) {
                    scratch.dense_fused[idx] = new_code as u16;
                } else {
                    scratch.dense_fused[idx] = u16::MAX;
                    scratch.pair_ht.add_count(c1, c2, new_code);
                    lit_overflow = true;
                }
            } else {
                scratch.pair_ht.set_existing(c1, c2, new_code);
            }
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }
    tm.dict_mat_ns = td0.elapsed().as_nanos() as u64;

    // Phase 3a: Sequential outq -> q_ranks decode + kept_bits + sequential elim_v/elim_code + prefix
    let tr0 = Instant::now();
    core.decode_outq_to_flat_q(m as usize, &heads, &f.thin, out);
    tm.qdec_ns = tr0.elapsed().as_nanos() as u64;

    let nwords = ((m as usize) + 63) >> 6;
    if scratch.kept_bits.len() < nwords {
        scratch.kept_bits.resize(nwords, !0u64);
    }
    scratch.kept_bits[..nwords].fill(!0u64);
    if (m & 63) != 0 {
        scratch.kept_bits[nwords - 1] = (1u64 << (m & 63)) - 1;
    }
    scratch.elim_v.clear();
    scratch.elim_v.reserve(elim_total as usize);
    scratch.elim_code.clear();
    scratch.elim_code.reserve(elim_total as usize);

    let iv_rec = std::mem::take(&mut scratch.iv_rec);
    let iv_pairs = std::mem::take(&mut scratch.iv_pairs);
    let mut pi = 0usize;
    j = 0;
    for &r in &iv_rec {
        let zp0 = (r & 0xFFFF_FFFF) as usize;
        let key = ((r >> 32) & 0xFFFF) as usize;
        let span = ((r >> 48) & 0xFF) as u32;
        let kind = (r >> 56) as u8;
        let fused = match kind {
            1 => {
                let fv = scratch.dense_fused[key];
                if fv == u16::MAX && lit_overflow {
                    let c1 = u32::from(dense_to_byte[key / stride]);
                    let c2 = u32::from(dense_to_byte[key % stride]);
                    scratch.pair_ht.get(c1, c2)
                } else {
                    u32::from(fv)
                }
            }
            2 => {
                let (c1, c2) = iv_pairs[pi];
                pi += 1;
                scratch.pair_ht.get(c1, c2)
            }
            _ => 0,
        };

        if fused != 0 {
            let has_mark = j <= mark && mark < j + span;
            if !has_mark {
                clear_range(&mut scratch.kept_bits[..nwords], j, span);
                scratch
                    .elim_v
                    .extend_from_slice(&core.q_ranks[zp0..zp0 + span as usize]);
                scratch
                    .elim_code
                    .resize(scratch.elim_code.len() + span as usize, fused);
            } else {
                for t in 0..span {
                    let jt = j + t;
                    if jt != mark {
                        scratch.kept_bits[(jt >> 6) as usize] &= !(1u64 << (jt & 63));
                        scratch.elim_v.push(core.q_ranks[zp0 + t as usize]);
                        scratch.elim_code.push(fused);
                    }
                }
            }
        }
        j += span;
    }
    debug_assert_eq!(j, m);
    debug_assert_eq!(pi, iv_pairs.len());
    scratch.iv_rec = iv_rec;
    scratch.iv_pairs = iv_pairs;
    debug_assert_eq!(scratch.elim_v.len(), elim_total as usize);

    // Reset dense_fused and pair_ht immediately (no longer needed in Pass 3b!)
    for &idx16 in &scratch.dense_touched {
        scratch.dense_fused[usize::from(idx16)] = 0;
    }
    scratch.dense_touched.clear();
    if full_short || lit_overflow {
        scratch.pair_ht.clear();
    }

    // Build prefix-sum rank1 table (always needed for elim_idx = j - rank1(j)!)
    if scratch.prefix.len() < nwords + 1 {
        scratch.prefix.resize(nwords + 1, 0);
    }
    let mut acc = 0u32;
    for w in 0..nwords {
        scratch.prefix[w] = acc;
        acc += scratch.kept_bits[w].count_ones();
    }
    scratch.prefix[nwords] = acc;
    debug_assert_eq!(acc, m - elim_total);

    let (m_final, mark_final) = if cfg.compact {
        (acc, rank1(&scratch.kept_bits, &scratch.prefix, mark))
    } else {
        (m, mark)
    };
    tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;

    // Phase 3b: Band-Order Sequential Wiring (ZERO thin_runs, ZERO bands_by_dst, ZERO 256-way scatter!)
    let tw0 = Instant::now();
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    if core.edges.len() < m_final as usize {
        core.edges.resize(m_final as usize, 0);
    }
    core.extra.clear();
    if wide {
        core.extra.resize(m_final as usize, 0);
    }

    let kept_bits = &scratch.kept_bits[..nwords];
    let prefix = &scratch.prefix;
    let elim_v = &scratch.elim_v;
    let elim_code = &scratch.elim_code;
    let q_ranks = &core.q_ranks;

    let mut k = 0usize;
    if cfg.compact && !wide {
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
            for &b in &core.bands[cursors[a]..end] {
                let bend = b.end() as usize;
                let span = bend - k;
                let u0 = b.dst();
                let pack_c1 = b.code() << bits;
                let mut ru = rank1(kept_bits, prefix, u0) as usize;
                let qs = &q_ranks[k..bend];
                for t in 0..span {
                    let jt = qs[t];
                    if is_kept(kept_bits, jt) {
                        if is_kept(kept_bits, u0 + t as u32) {
                            let rj = rank1(kept_bits, prefix, jt);
                            core.edges[ru] = pack_c1 | rj;
                            ru += 1;
                        }
                    } else {
                        let rj = rank1(kept_bits, prefix, jt);
                        let ei = (jt - rj) as usize;
                        let v = elim_v[ei];
                        let fc = elim_code[ei];
                        let rv = rank1(kept_bits, prefix, v);
                        core.edges[ru] = (fc << bits) | rv;
                        ru += 1;
                    }
                }
                k = bend;
            }
        }
    } else if cfg.compact {
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
            for &b in &core.bands[cursors[a]..end] {
                let bend = b.end() as usize;
                let span = bend - k;
                let u0 = b.dst();
                let c1 = b.code();
                let mut ru = rank1(kept_bits, prefix, u0) as usize;
                let qs = &q_ranks[k..bend];
                for t in 0..span {
                    let jt = qs[t];
                    if is_kept(kept_bits, jt) {
                        if is_kept(kept_bits, u0 + t as u32) {
                            let rj = rank1(kept_bits, prefix, jt);
                            core.edges[ru] = rj;
                            core.extra[ru] = c1;
                            ru += 1;
                        }
                    } else {
                        let rj = rank1(kept_bits, prefix, jt);
                        let ei = (jt - rj) as usize;
                        let v = elim_v[ei];
                        let fc = elim_code[ei];
                        let rv = rank1(kept_bits, prefix, v);
                        core.edges[ru] = rv;
                        core.extra[ru] = fc;
                        ru += 1;
                    }
                }
                k = bend;
            }
        }
    } else {
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
            for &b in &core.bands[cursors[a]..end] {
                let bend = b.end() as usize;
                let span = bend - k;
                let u0 = b.dst();
                let c1 = b.code();
                let pack_c1 = if wide { 0 } else { c1 << bits };
                let qs = &q_ranks[k..bend];
                for t in 0..span {
                    let jt = qs[t];
                    let ut = u0 + t as u32;
                    if is_kept(kept_bits, jt) {
                        if is_kept(kept_bits, ut) {
                            core.edges[ut as usize] = pack_c1 | jt;
                            if wide {
                                core.extra[ut as usize] = c1;
                            }
                        }
                    } else {
                        let rj = rank1(kept_bits, prefix, jt);
                        let ei = (jt - rj) as usize;
                        let v = elim_v[ei];
                        let fc = elim_code[ei];
                        core.edges[ut as usize] = if wide { v } else { (fc << bits) | v };
                        if wide {
                            core.extra[ut as usize] = fc;
                        }
                    }
                }
                k = bend;
            }
        }
    }
    tm.wire_ns = tw0.elapsed().as_nanos() as u64;

    // Emit using exact production forward consumer
    let te0 = Instant::now();
    if cfg.four_lane {
        crate::open_core::emit_fwd_4lane_online(
            &mut core.edges[..m_final as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark_final,
            bits,
            &mut core.lane_bufs,
            out,
        );
    } else {
        crate::open_core::emit_fwd(
            &core.edges[..m_final as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark_final,
            bits,
            out,
        );
    }
    tm.emit_ns = te0.elapsed().as_nanos() as u64;

    let met = if collect_metrics {
        let mut bm = audit_block(
            core,
            scratch,
            m,
            m_final,
            mark_final,
            bits,
            orig_dict_len,
            isect_intervals,
            false,
            n,
        );
        bm.fused_codes_minted = u64::from(fused_minted);
        bm.peak_scratch_bytes = scratch.peak_bytes_v3(core, m as usize, k_bytes, full_short);
        Some(bm)
    } else {
        None
    };

    (tm, met)
}

#[allow(clippy::too_many_arguments)]
fn audit_block(
    core: &OpenCore,
    scratch: &BandBipScratch,
    m_orig: u32,
    m_final: u32,
    mark: u32,
    bits: u32,
    orig_dict_len: usize,
    isect_intervals: u64,
    fallback: bool,
    n: usize,
) -> BlockMetrics {
    let edges = &core.edges[..m_final as usize];
    let mask = (1u32 << bits) - 1;
    let wide = !core.extra.is_empty();
    let mut visits = 0u64;
    let mut lit_visits = 0u64;
    let mut long_visits = 0u64;
    let mut code_use = vec![0u32; core.lens.len()];

    let mut cur = mark;
    let mut emitted = 0usize;
    for _ in 0..edges.len() {
        let e = edges[cur as usize];
        let code = if wide {
            core.extra[cur as usize] as usize
        } else {
            (e >> bits) as usize
        };
        cur = e & mask;
        visits += 1;
        code_use[code] += 1;
        let len = core.lens[code];
        if len == 1 {
            lit_visits += 1;
            emitted += 1;
        } else if len == LONG {
            long_visits += 1;
            emitted += crate::open_core::long_word(&core.inline16[code], &core.spelling).len();
        } else {
            emitted += usize::from(len);
        }
        if cur == mark || emitted >= n {
            break;
        }
    }

    let mut one_use_fused = 0u64;
    for &u in &code_use[orig_dict_len..] {
        if u == 1 {
            one_use_fused += 1;
        }
    }

    let edges_bytes = (edges.len() + core.extra.len()) as u64 * 4;
    // Dictionary bytes: inline16 + lens + spelling (matching #992's rep accounting)
    let dict_bytes = (core.inline16.len() * (INLINE + 1) + core.spelling.len()) as u64;

    BlockMetrics {
        m_orig: u64::from(m_orig),
        m_final: u64::from(m_final),
        visits,
        lit_visits,
        long_visits,
        bands: core.bands.len() as u64,
        thin_runs: scratch.thin_runs.len() as u64,
        isect_intervals,
        fused_codes_minted: (core.lens.len() - orig_dict_len) as u64,
        one_use_fused_visits: one_use_fused,
        fallback_blocks: u64::from(fallback),
        wide_blocks: u64::from(wide),
        edges_bytes,
        dict_bytes,
        peak_scratch_bytes: scratch.peak_bytes(core, m_orig as usize),
    }
}

/// Generic finite-bijection validator & disjoint-class contraction checker for exhaustive `n <= 6`
/// and invalid-input tests (operates directly on any bijection `next: [0, n) -> [0, n)` with byte labels).
pub fn contract_generic_bijection(
    next: &[u32],
    labels: &[u8],
    mark: u32,
) -> Result<(Vec<u32>, Vec<Vec<u8>>, u32), &'static str> {
    let n = next.len();
    if n == 0 {
        return Err("empty permutation");
    }
    if labels.len() != n {
        return Err("label length mismatch");
    }
    if mark as usize >= n {
        return Err("mark out of range");
    }
    let mut seen = vec![false; n];
    let mut prev = vec![0u32; n];
    for (u, &v) in next.iter().enumerate() {
        if v as usize >= n {
            return Err("target out of range");
        }
        if seen[v as usize] {
            return Err("not a bijection: duplicate image");
        }
        seen[v as usize] = true;
        prev[v as usize] = u as u32;
    }

    // Disjoint-class theorem on arbitrary labelled bijection:
    // w_in(j) = labels[prev[j]], w_out(j) = labels[j], side[b] = b & 1 (or any partition A ∩ B = ∅).
    let mut elim = vec![false; n];
    for j in 0..n {
        if j as u32 == mark {
            continue;
        }
        let c1 = labels[prev[j] as usize];
        let c2 = labels[j];
        if (c1 & 1) == 0 && (c2 & 1) == 1 {
            elim[j] = true;
        }
    }
    // Verify independent set invariant directly
    for j in 0..n {
        if elim[j] {
            assert!(!elim[prev[j] as usize], "independent set violated on prev");
            assert!(!elim[next[j] as usize], "independent set violated on next");
        }
    }

    let mut new_id = vec![u32::MAX; n];
    let mut m_new = 0u32;
    for j in 0..n {
        if !elim[j] {
            new_id[j] = m_new;
            m_new += 1;
        }
    }
    let mut c_next = vec![0u32; m_new as usize];
    let mut c_words = vec![Vec::new(); m_new as usize];
    for u in 0..n {
        if elim[u] {
            continue;
        }
        let nu = new_id[u] as usize;
        let j = next[u] as usize;
        if elim[j] {
            let v = next[j] as usize;
            debug_assert!(!elim[v]);
            c_next[nu] = new_id[v];
            c_words[nu] = vec![labels[u], labels[j]];
        } else {
            c_next[nu] = new_id[j];
            c_words[nu] = vec![labels[u]];
        }
    }
    Ok((c_next, c_words, new_id[mark as usize]))
}
