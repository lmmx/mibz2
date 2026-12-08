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

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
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

/// Compact open-addressed table mapping short-word pairs `(c1, c2)` to dense sequential `pair_id`s
/// so v4's 4-byte interval replay resolves `pair_fused[pid]` in O(1) with zero re-hashing.
/// Packs `(count << 32) | pid` into a single `vals: Vec<u64>` so hits touch one cache line.
struct PairIdTable {
    keys: Vec<u64>,
    vals: Vec<u64>,
    touched: Vec<usize>,
    fused: Vec<u32>,
    mask: usize,
}

impl Default for PairIdTable {
    fn default() -> Self {
        Self::with_pow2(14)
    }
}

impl PairIdTable {
    fn with_pow2(pow2: u32) -> Self {
        let cap = 1usize << pow2;
        Self {
            keys: vec![u64::MAX; cap],
            vals: vec![0; cap],
            touched: Vec::with_capacity(2048),
            fused: Vec::with_capacity(2048),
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
        let mut new_vals = vec![0u64; new_cap];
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
    fn add_count(&mut self, c1: u32, c2: u32, add: u32) -> u32 {
        if self.touched.len() * 2 >= self.keys.len() {
            self.grow();
        }
        let k = (u64::from(c1) << 32) | u64::from(c2);
        let mut slot = Self::hash(k) & self.mask;
        loop {
            let cur = self.keys[slot];
            if cur == k {
                let nv = self.vals[slot] + (u64::from(add) << 32);
                self.vals[slot] = nv;
                return (nv & 0xFFFF_FFFF) as u32;
            }
            if cur == u64::MAX {
                let pid = self.touched.len() as u32;
                self.keys[slot] = k;
                self.vals[slot] = (u64::from(add) << 32) | u64::from(pid);
                self.touched.push(slot);
                return pid;
            }
            slot = (slot + 1) & self.mask;
        }
    }

    fn clear(&mut self) {
        for &idx in &self.touched {
            self.keys[idx] = u64::MAX;
        }
        self.touched.clear();
        self.fused.clear();
    }

    fn alloc_bytes(&self) -> usize {
        self.keys.capacity() * 8
            + self.vals.capacity() * 8
            + self.touched.capacity() * 8
            + self.fused.capacity() * 4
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
    // v4: 4-byte interval stream (reused in-place as row_map), pre-indexed bands, bipartite wire roles
    iv_rec4: Vec<u32>,
    elim_spans: Vec<(u32, u32)>,
    band_dense_row: Vec<u16>,
    dst_dense_col: Vec<u16>,
    wire_role: Vec<u8>,
    digram_pid: Vec<u32>,
    pair_id_ht: PairIdTable,
    // v5: compact packed rank tables (32-row u64 for HW popcnt, 8-row u32 for LUT) + 4B elim_spans32
    #[cfg(target_feature = "popcnt")]
    rank_tbl64: Vec<u64>,
    #[cfg(not(target_feature = "popcnt"))]
    rank_tbl32: Vec<u32>,
    elim_spans32: Vec<u32>,
    // v6: 64-row dst directory, L1d A×B fused table, and compact sampled/minted short-word tables (zero iv_rec4)
    dst_dir: Vec<u32>,
    code_to_aid: Vec<u16>,
    code_to_bid: Vec<u16>,
    ab_fused: Vec<u32>,
    v6_minted: Vec<(u32, u32, u32)>,
    v6_sample_ht: PairTable,
    v6_fused_ht: PairTable,
    // v8: 16-bit B×A row-major L1d fused table and 16-bit per-eliminated-row fused index
    ab_fused16: Vec<u16>,
    elim_fc16: Vec<u16>,
    // v9: 1-bit B×A bitset and pre-shifted A×B u32 table (reuses rank_tbl64/rank_tbl32 identically to v8)
    ab_bits: Vec<u64>,
    ab_pack32: Vec<u32>,
    // v10: direct literal code by destination row; 256 marks nonliteral.
    literal_dst: Vec<u16>,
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
            iv_rec4: Vec::new(),
            elim_spans: Vec::new(),
            band_dense_row: Vec::new(),
            dst_dense_col: Vec::new(),
            wire_role: Vec::new(),
            digram_pid: Vec::new(),
            pair_id_ht: PairIdTable::default(),
            #[cfg(target_feature = "popcnt")]
            rank_tbl64: Vec::new(),
            #[cfg(not(target_feature = "popcnt"))]
            rank_tbl32: Vec::new(),
            elim_spans32: Vec::new(),
            dst_dir: Vec::new(),
            code_to_aid: Vec::new(),
            code_to_bid: Vec::new(),
            ab_fused: Vec::new(),
            v6_minted: Vec::new(),
            v6_sample_ht: PairTable::with_pow2(11),
            v6_fused_ht: PairTable::with_pow2(11),
            ab_fused16: Vec::new(),
            elim_fc16: Vec::new(),
            ab_bits: Vec::new(),
            ab_pack32: Vec::new(),
            literal_dst: Vec::new(),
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

    fn peak_bytes_v4(
        &self,
        core: &OpenCore,
        m: usize,
        iv_len: usize,
        k_bytes: usize,
        orig_dict_len: usize,
        full_short: bool,
        fallback: bool,
        used_elim_code: bool,
    ) -> u64 {
        let mut total = 0usize;
        total += self.thin_runs.len() * 2;
        total += self.bands_by_dst.len() * std::mem::size_of::<DstBand>();
        total += self.tmp_bands.len() * std::mem::size_of::<DstBand>();
        total += self.band_dense_row.len() * 2;
        total += self.dst_dense_col.len() * 2;
        total += 1024 * 4;
        total += k_bytes * k_bytes * 4; // single dense_counts reused as dense_fused
        if full_short {
            total += self.pair_id_ht.alloc_bytes();
            total += self.digram_pid.len() * 4;
        }
        total += self.digrams.len() * 12;
        if fallback {
            total += iv_len * 4;
        } else {
            // iv_rec4 is reused in-place as row_map once replay finishes
            total += iv_len.max(m) * 4;
            total += core.q_ranks.len().min(m) * 4;
            total += orig_dict_len; // wire_role
            total += self.kept_bits.len() * 8 + self.prefix.len() * 4;
            total += self.elim_v.len() * 4;
            total += self.elim_spans.len() * 8;
            if used_elim_code {
                total += self.elim_code.len() * 4;
            }
        }
        total as u64
    }

    #[allow(clippy::too_many_arguments)]
    fn peak_bytes_v5(
        &self,
        core: &OpenCore,
        m: usize,
        iv_len: usize,
        k_bytes: usize,
        orig_dict_len: usize,
        full_short: bool,
        early_fallback: bool,
        fallback: bool,
        used_elim_code: bool,
    ) -> u64 {
        let mut total = self.thin_runs.len() * 2;
        if early_fallback {
            return total as u64;
        }
        total += self.bands_by_dst.len() * std::mem::size_of::<DstBand>();
        total += self.tmp_bands.len() * std::mem::size_of::<DstBand>();
        total += 1024 * 4;
        total += k_bytes * k_bytes * 4;
        if full_short {
            total += self.pair_id_ht.alloc_bytes();
            total += self.digram_pid.len() * 4;
        }
        total += self.digrams.len() * 12;
        total += iv_len * 4; // never expanded to row_map[0..m]
        if !fallback {
            total += core.q_ranks.len().min(m) * 4;
            total += orig_dict_len; // wire_role
            total += self.kept_bits.len() * 8;
            #[cfg(target_feature = "popcnt")]
            {
                total += self.rank_tbl64.len() * 8;
            }
            #[cfg(not(target_feature = "popcnt"))]
            {
                total += self.rank_tbl32.len() * 4;
            }
            total += self.elim_v.len() * 4;
            total += self.elim_spans32.len() * 4;
            if used_elim_code {
                total += self.elim_code.len() * 4;
            }
        }
        total as u64
    }

    #[allow(clippy::too_many_arguments)]
    fn peak_bytes_v6(
        &self,
        core: &OpenCore,
        m: usize,
        k_bytes: usize,
        orig_dict_len: usize,
        full_short: bool,
        early_fallback: bool,
        fallback: bool,
        used_fused_ht: bool,
        used_elim_code: bool,
    ) -> u64 {
        let mut total = self.thin_runs.len() * 2;
        if early_fallback {
            return total as u64;
        }
        total += self.bands_by_dst.len() * std::mem::size_of::<DstBand>();
        total += self.tmp_bands.len() * std::mem::size_of::<DstBand>();
        total += 1024 * 4; // radix_cnt
        total += self.dst_dir.len() * 4;
        total += core.q_ranks.len().min(m) * 4;
        total += k_bytes * k_bytes * 4; // dense_counts used during sampled census
        if full_short {
            total += self.v6_sample_ht.alloc_bytes();
        }
        total += self.digrams.len() * 12;
        // Zero iv_rec4 allocation!
        if !fallback {
            total += orig_dict_len; // wire_role
            total += orig_dict_len * 4; // code_to_aid + code_to_bid
            total += self.ab_fused.len() * 4;
            total += self.v6_minted.len() * 12;
            if used_fused_ht {
                total += self.v6_fused_ht.alloc_bytes();
            }
            total += self.kept_bits.len() * 8;
            #[cfg(target_feature = "popcnt")]
            {
                total += self.rank_tbl64.len() * 8;
            }
            #[cfg(not(target_feature = "popcnt"))]
            {
                total += self.rank_tbl32.len() * 4;
            }
            total += self.elim_v.len() * 4;
            total += self.elim_spans32.len() * 4;
            if used_elim_code {
                total += self.elim_code.len() * 4;
            }
        }
        total as u64
    }

    #[allow(clippy::too_many_arguments)]
    fn peak_bytes_v8(
        &self,
        core: &OpenCore,
        m: usize,
        k_bytes: usize,
        orig_dict_len: usize,
        full_short: bool,
        early_fallback: bool,
        fallback: bool,
        used_fused_ht: bool,
        used_elim_code: bool,
        elim_aux_bytes: usize,
    ) -> u64 {
        let mut total = self.thin_runs.len() * 2;
        if early_fallback {
            return total as u64;
        }
        total += self.bands_by_dst.len() * std::mem::size_of::<DstBand>();
        total += self.tmp_bands.len() * std::mem::size_of::<DstBand>();
        total += 1024 * 4; // radix_cnt
        total += self.dst_dir.len() * 4;
        total += core.q_ranks.len().min(m) * 4;
        total += k_bytes * k_bytes * 4; // dense_counts used during sampled census
        if full_short {
            total += self.v6_sample_ht.alloc_bytes();
        }
        total += self.digrams.len() * 12;
        if !fallback {
            total += orig_dict_len; // wire_role
            total += orig_dict_len * 4; // code_to_aid + code_to_bid
            total += self.ab_fused16.len() * 2;
            total += self.v6_minted.len() * 12;
            if used_fused_ht {
                total += self.v6_fused_ht.alloc_bytes();
            }
            total += self.kept_bits.len() * 8;
            #[cfg(target_feature = "popcnt")]
            {
                total += self.rank_tbl64.len() * 8;
            }
            #[cfg(not(target_feature = "popcnt"))]
            {
                total += self.rank_tbl32.len() * 4;
            }
            total += self.elim_v.len() * 4;
            total += elim_aux_bytes;
            if used_elim_code {
                total += self.elim_code.len() * 4;
            }
        }
        total as u64
    }

    #[allow(clippy::too_many_arguments)]
    fn peak_bytes_v9(
        &self,
        core: &OpenCore,
        m: usize,
        k_bytes: usize,
        orig_dict_len: usize,
        full_short: bool,
        early_fallback: bool,
        fallback: bool,
        use_v9_bitmask: bool,
        used_fused_ht: bool,
        used_elim_code: bool,
        elim_aux_bytes: usize,
        rank_tbl_bytes: usize,
    ) -> u64 {
        let mut total = self.thin_runs.len() * 2;
        if early_fallback {
            return total as u64;
        }
        total += self.bands_by_dst.len() * std::mem::size_of::<DstBand>();
        total += self.tmp_bands.len() * std::mem::size_of::<DstBand>();
        total += 1024 * 4; // radix_cnt
        total += self.dst_dir.len() * 4;
        total += core.q_ranks.len().min(m) * 4;
        total += k_bytes * k_bytes * 4; // dense_counts used during sampled census
        if full_short {
            total += self.v6_sample_ht.alloc_bytes();
        }
        total += self.digrams.len() * 12;
        if !fallback {
            total += orig_dict_len; // wire_role
            total += orig_dict_len * 4; // code_to_aid + code_to_bid
            if use_v9_bitmask {
                total += self.ab_bits.len() * 8;
                total += self.ab_pack32.len() * 4;
            } else {
                total += self.ab_fused16.len() * 2;
                if used_fused_ht {
                    total += self.v6_fused_ht.alloc_bytes();
                }
            }
            total += self.v6_minted.len() * 12;
            total += self.kept_bits.len() * 8;
            total += rank_tbl_bytes;
            total += self.elim_v.len() * 4;
            total += elim_aux_bytes;
            if used_elim_code {
                total += self.elim_code.len() * 4;
            }
        }
        total as u64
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
fn solve_max_directed_cut_with_pairs(num_codes: usize, scratch: &mut BandBipScratch) -> (u32, u32) {
    if scratch.digrams.is_empty() {
        return (0, 0);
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
    let mut cut_pairs = 0u32;
    for &(c1, c2, w) in &scratch.digrams {
        let u = scratch.code_to_local[c1 as usize] as usize;
        let v = scratch.code_to_local[c2 as usize] as usize;
        if scratch.side[u] == 0 && scratch.side[v] == 1 {
            elim_total += w;
            cut_pairs += 1;
        }
    }
    (elim_total, cut_pairs)
}

fn solve_max_directed_cut(num_codes: usize, scratch: &mut BandBipScratch) -> u32 {
    solve_max_directed_cut_with_pairs(num_codes, scratch).0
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

/// v4: Band-space disjoint-class contraction with:
/// 1. Pre-indexed band dense codes + register-cached DstBand + single-shot `mark` guard in census;
/// 2. 4-byte interval stream (`iv_rec4`, pre-reserved, no `zp0`, O(1) `pair_id` lookup without
///    `iv_pairs` or replay re-hashing), reused in-place as `row_map` after replay;
/// 3. L1d-resident `kept_bits`+`prefix` replay and `elim_v` rank lookup, plus flat sequential
///    `row_map` materialisation eliminating `rank1`/`popcnt` from `wire`;
/// 4. `DstBand`-order branchless bipartite side-partitioned wiring (`Role 0 / Role 1 / Role 2`);
/// 5. Mean reuse-per-code guard (`elim_total >= min_mean_reuse * cut_pairs`) fixing `guard_random`.
#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v4(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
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
            bm.peak_scratch_bytes =
                scratch.peak_bytes_v4(core, m as usize, 0, 1, orig_dict_len, false, true, false);
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Active-byte remapping so dense_counts stays L1d/L2-resident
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
    let stride_u16 = stride as u16;
    let diag_step = stride_u16 + 1;

    // Phase 1: Sort B bands by dst + pre-index band dense rows/cols (O(B))
    let ts0 = Instant::now();
    sort_bands_by_dst(core, scratch);
    let nb = core.bands.len();
    scratch.band_dense_row.clear();
    scratch.band_dense_row.reserve(nb);
    for &b in &core.bands {
        let c = b.code();
        if c < 256 {
            scratch
                .band_dense_row
                .push(u16::from(byte_to_dense[c as usize]) * stride_u16);
        } else {
            scratch.band_dense_row.push(u16::MAX);
        }
    }
    scratch.dst_dense_col.clear();
    scratch.dst_dense_col.reserve(nb);
    for bp in &scratch.bands_by_dst {
        let c = bp.code;
        if c < 256 {
            scratch
                .dst_dense_col
                .push(u16::from(byte_to_dense[c as usize]));
        } else {
            scratch.dst_dense_col.push(u16::MAX);
        }
    }
    tm.band_sort_ns = ts0.elapsed().as_nanos() as u64;

    // Phase 2: Sequential band-intersection census + 4-byte interval stream + Max-Directed-Cut
    let tc0 = Instant::now();
    let q_starts = starts(f.thin);
    let mut stream = q_starts;
    let mut b_cur = cursors;
    let mut di = 0usize;
    let mut j = 0u32;
    let mut isect_intervals = 0u64;
    let full_short = cfg.mode == DigramMode::FullShort;
    scratch.iv_rec4.clear();
    scratch
        .iv_rec4
        .reserve(scratch.thin_runs.len() + nb.saturating_mul(2));
    let mut mark_guard = mark;

    if !full_short {
        let mut bp_end = scratch.bands_by_dst[0].end_dst;
        let mut bp_d2 = scratch.dst_dense_col[0];
        let mut bp_diag = bp_d2.wrapping_mul(diag_step);

        for &tr in &scratch.thin_runs {
            let a = (tr >> 8) as usize;
            let mut rem = u32::from(tr & 0xFF);
            let mut z = stream[a];
            let mut ci = b_cur[a];
            let mut bend = core.bands[ci].end();
            let mut d1_row = scratch.band_dense_row[ci];

            while rem > 0 {
                let span = rem.min(bend - z).min(bp_end - j);
                isect_intervals += 1;
                let cnt = if j + span > mark_guard {
                    mark_guard = u32::MAX;
                    span - 1
                } else {
                    span
                };

                let mut rec = 0x8000_0000 | span;
                if cnt > 0 && d1_row != u16::MAX && bp_d2 != u16::MAX {
                    let idx = d1_row + bp_d2;
                    if idx != bp_diag {
                        scratch.dense_counts[idx as usize] += cnt;
                        rec = (span << 16) | u32::from(idx);
                    }
                }
                scratch.iv_rec4.push(rec);

                j += span;
                z += span;
                rem -= span;
                if z == bend {
                    ci += 1;
                    if ci < nb {
                        bend = core.bands[ci].end();
                        d1_row = scratch.band_dense_row[ci];
                    }
                }
                if j == bp_end {
                    di += 1;
                    if di < nb {
                        bp_end = scratch.bands_by_dst[di].end_dst;
                        bp_d2 = scratch.dst_dense_col[di];
                        bp_diag = bp_d2.wrapping_mul(diag_step);
                    }
                }
            }
            stream[a] = z;
            b_cur[a] = ci;
        }
    } else {
        let mut bp = scratch.bands_by_dst[0];
        let mut bp_end = bp.end_dst;
        let mut bp_code = bp.code;
        let mut bp_d2 = scratch.dst_dense_col[0];
        let mut bp_len = core.lens[bp_code as usize];

        for &tr in &scratch.thin_runs {
            let a = (tr >> 8) as usize;
            let mut rem = u32::from(tr & 0xFF);
            let mut z = stream[a];
            let mut ci = b_cur[a];
            let mut b = core.bands[ci];
            let mut bend = b.end();
            let mut c1 = b.code();
            let mut d1_row = scratch.band_dense_row[ci];
            let mut l1 = core.lens[c1 as usize];

            while rem > 0 {
                let span = rem.min(bend - z).min(bp_end - j);
                isect_intervals += 1;
                let cnt = if j + span > mark_guard {
                    mark_guard = u32::MAX;
                    span - 1
                } else {
                    span
                };

                let mut rec = 0x8000_0000 | span;
                if cnt > 0 && c1 != bp_code {
                    if d1_row != u16::MAX && bp_d2 != u16::MAX {
                        let idx = d1_row + bp_d2;
                        scratch.dense_counts[idx as usize] += cnt;
                        rec = (span << 16) | u32::from(idx);
                    } else if l1 != LONG
                        && bp_len != LONG
                        && usize::from(l1) + usize::from(bp_len) <= INLINE
                    {
                        let pid = scratch.pair_id_ht.add_count(c1, bp_code, cnt);
                        debug_assert!(pid < (1 << 22));
                        rec = 0xC000_0000 | (span << 22) | pid;
                    }
                }
                scratch.iv_rec4.push(rec);

                j += span;
                z += span;
                rem -= span;
                if z == bend {
                    ci += 1;
                    if ci < nb {
                        b = core.bands[ci];
                        bend = b.end();
                        c1 = b.code();
                        d1_row = scratch.band_dense_row[ci];
                        l1 = core.lens[c1 as usize];
                    }
                }
                if j == bp_end {
                    di += 1;
                    if di < nb {
                        bp = scratch.bands_by_dst[di];
                        bp_end = bp.end_dst;
                        bp_code = bp.code;
                        bp_d2 = scratch.dst_dense_col[di];
                        bp_len = core.lens[bp_code as usize];
                    }
                }
            }
            stream[a] = z;
            b_cur[a] = ci;
        }
    }
    let iv_len = scratch.iv_rec4.len();
    debug_assert_eq!(j, m);
    debug_assert_eq!(di, scratch.bands_by_dst.len());

    scratch.digrams.clear();
    if full_short {
        scratch.digram_pid.clear();
    }
    let table_len = stride * stride;
    for idx in 0..table_len {
        let w = scratch.dense_counts[idx];
        if w != 0 {
            scratch.dense_counts[idx] = 0;
            if w >= 2 {
                let d1 = idx / stride;
                let d2 = idx % stride;
                scratch.digrams.push((
                    u32::from(dense_to_byte[d1]),
                    u32::from(dense_to_byte[d2]),
                    w,
                ));
                if full_short {
                    scratch.digram_pid.push(u32::MAX);
                }
            }
        }
    }
    if full_short {
        for &slot in &scratch.pair_id_ht.touched {
            let v = scratch.pair_id_ht.vals[slot];
            let w = (v >> 32) as u32;
            if w >= 2 {
                let pid = (v & 0xFFFF_FFFF) as u32;
                let k = scratch.pair_id_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
                scratch.digram_pid.push(pid);
            }
        }
    }

    let (elim_total, cut_pairs) = solve_max_directed_cut_with_pairs(orig_dict_len, scratch);
    tm.census_cut_ns = tc0.elapsed().as_nanos() as u64;

    // Gate check: minimum cut fraction + mean reuse-per-code guard (fixes guard_random)
    let fail_gate = elim_total == 0
        || (elim_total as f64) < cfg.min_cut_frac * (m as f64)
        || (min_mean_reuse > 0
            && u64::from(elim_total) < u64::from(min_mean_reuse) * u64::from(cut_pairs));

    if fail_gate {
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
        }
        if full_short {
            scratch.pair_id_ht.clear();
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
            bm.peak_scratch_bytes = scratch.peak_bytes_v4(
                core,
                m as usize,
                iv_len,
                k_bytes,
                orig_dict_len,
                full_short,
                true,
                false,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 2b: Dictionary materialisation (reuses zeroed dense_counts as u32 dense_fused)
    let td0 = Instant::now();
    if scratch.wire_role.len() < orig_dict_len {
        scratch.wire_role.resize(orig_dict_len, 0);
    }
    if full_short {
        scratch.pair_id_ht.fused.clear();
        scratch
            .pair_id_ht
            .fused
            .resize(scratch.pair_id_ht.touched.len(), 0);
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
            scratch.wire_role[c1 as usize] = 1;
            scratch.wire_role[c2 as usize] = 2;
            if c1 < 256 && c2 < 256 {
                let d1 = usize::from(byte_to_dense[c1 as usize]);
                let d2 = usize::from(byte_to_dense[c2 as usize]);
                scratch.dense_counts[d1 * stride + d2] = new_code;
            } else {
                let pid = scratch.digram_pid[i] as usize;
                scratch.pair_id_ht.fused[pid] = new_code;
            }
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }
    tm.dict_mat_ns = td0.elapsed().as_nanos() as u64;

    // Phase 3a: qdec + L1d kept_bits replay + flat in-place row_map build + L1d rank1 elim patch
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

    let m_final = if cfg.compact { m - elim_total } else { m };
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    let inline_ok = cfg.compact
        && !wide
        && bits < 31
        && (core.lens.len() - 1) < (1usize << (31 - bits))
        && m < (1 << 24);

    scratch.elim_v.clear();
    scratch.elim_v.reserve(elim_total as usize);
    scratch.elim_spans.clear();

    let mut iv_buf = std::mem::take(&mut scratch.iv_rec4);
    let mut j_cur = 0u32;
    let mut di_cur = 0usize;
    let mut bp_cur = scratch.bands_by_dst[0];
    let mut bp_end_cur = bp_cur.end_dst;
    let mut mark_guard_r = mark;

    for &rec in &iv_buf {
        let tag = rec >> 30;
        if tag == 2 {
            let skip = rec & 0xFF;
            if j_cur + skip > mark_guard_r {
                mark_guard_r = u32::MAX;
            }
            j_cur += skip;
            continue;
        }

        let (span, fused) = if tag == 0 {
            (
                (rec >> 16) & 0xFF,
                scratch.dense_counts[(rec & 0xFFFF) as usize],
            )
        } else {
            (
                (rec >> 22) & 0xFF,
                scratch.pair_id_ht.fused[(rec & 0x003F_FFFF) as usize],
            )
        };

        if fused != 0 {
            while j_cur >= bp_end_cur {
                di_cur += 1;
                bp_cur = scratch.bands_by_dst[di_cur];
                bp_end_cur = bp_cur.end_dst;
            }
            let zp0 = (bp_cur.z_start + (j_cur - bp_cur.dst)) as usize;
            if j_cur + span <= mark_guard_r {
                clear_range(&mut scratch.kept_bits[..nwords], j_cur, span);
                scratch
                    .elim_v
                    .extend_from_slice(&core.q_ranks[zp0..zp0 + span as usize]);
                scratch.elim_spans.push(((j_cur << 8) | span, fused));
            } else {
                mark_guard_r = u32::MAX;
                let prefix_len = mark - j_cur;
                if prefix_len > 0 {
                    clear_range(&mut scratch.kept_bits[..nwords], j_cur, prefix_len);
                    scratch
                        .elim_v
                        .extend_from_slice(&core.q_ranks[zp0..zp0 + prefix_len as usize]);
                    scratch.elim_spans.push(((j_cur << 8) | prefix_len, fused));
                }
                let suffix_start = mark + 1;
                let suffix_len = (j_cur + span) - suffix_start;
                if suffix_len > 0 {
                    let zp_s = zp0 + (suffix_start - j_cur) as usize;
                    clear_range(&mut scratch.kept_bits[..nwords], suffix_start, suffix_len);
                    scratch
                        .elim_v
                        .extend_from_slice(&core.q_ranks[zp_s..zp_s + suffix_len as usize]);
                    scratch
                        .elim_spans
                        .push(((suffix_start << 8) | suffix_len, fused));
                }
            }
        } else if j_cur + span > mark_guard_r {
            mark_guard_r = u32::MAX;
        }
        j_cur += span;
    }
    debug_assert_eq!(j_cur, m);
    debug_assert_eq!(scratch.elim_v.len(), elim_total as usize);

    // Clear minted literal slots in dense_counts and clear pair_id_ht
    for &(c1, c2, _) in &scratch.digrams {
        if c1 < 256 && c2 < 256 {
            let d1 = usize::from(byte_to_dense[c1 as usize]);
            let d2 = usize::from(byte_to_dense[c2 as usize]);
            scratch.dense_counts[d1 * stride + d2] = 0;
        }
    }
    if full_short {
        scratch.pair_id_ht.clear();
    }

    // Build L1d prefix table (7 KiB)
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

    // Reuse iv_buf in-place as row_map[0..m] (eliminates separate row_map peak allocation)
    iv_buf.resize(m as usize, 0);
    if cfg.compact {
        for w in 0..nwords {
            let base = w * 64;
            let end = (base + 64).min(m as usize);
            let mut r = scratch.prefix[w];
            let mut kb = scratch.kept_bits[w];
            if kb == !0u64 {
                for slot in &mut iv_buf[base..end] {
                    *slot = r;
                    r += 1;
                }
            } else {
                for slot in &mut iv_buf[base..end] {
                    *slot = r;
                    r += (kb & 1) as u32;
                    kb >>= 1;
                }
            }
        }
    } else {
        for (idx, slot) in iv_buf[..m as usize].iter_mut().enumerate() {
            *slot = idx as u32;
        }
    }

    // Patch eliminated rows in row_map using L1d-resident kept_bits+prefix (zero L3 misses on elim_v!)
    let kept_bits = &scratch.kept_bits[..nwords];
    let prefix = &scratch.prefix;
    if inline_ok {
        let mut ei = 0usize;
        for &(js_span, fc) in &scratch.elim_spans {
            let js = (js_span >> 8) as usize;
            let sp = (js_span & 0xFF) as usize;
            let pack_fc = 0x8000_0000 | (fc << bits);
            for t in 0..sp {
                let rv = rank1(kept_bits, prefix, scratch.elim_v[ei]);
                iv_buf[js + t] = pack_fc | rv;
                ei += 1;
            }
        }
        debug_assert_eq!(ei, elim_total as usize);
    } else {
        scratch.elim_code.clear();
        scratch.elim_code.reserve(elim_total as usize);
        let mut ei = 0u32;
        for &(js_span, fc) in &scratch.elim_spans {
            let js = (js_span >> 8) as usize;
            let sp = (js_span & 0xFF) as usize;
            for t in 0..sp {
                iv_buf[js + t] = 0x8000_0000 | ei;
                scratch.elim_code.push(fc);
                ei += 1;
            }
        }
        debug_assert_eq!(ei, elim_total);
    }

    let mark_final = iv_buf[mark as usize];
    debug_assert!((mark_final as i32) >= 0);
    tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;

    // Phase 3b: DstBand-Order Branchless Bipartite Side-Partitioned Wiring
    let tw0 = Instant::now();
    let need_edges = m_final as usize + 1; // +1 sentinel slot for branchless Role 2
    if core.edges.len() < need_edges {
        core.edges.resize(need_edges, 0);
    }
    core.extra.clear();
    if wide {
        core.extra.resize(m_final as usize, 0);
    }

    let row_map = &iv_buf[..m as usize];
    let q_ranks = &core.q_ranks;
    let wire_role = &scratch.wire_role;

    if inline_ok {
        let mut ru = 0usize;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let pack_c1 = bp.code << bits;
            match wire_role[bp.code as usize] {
                0 => {
                    let out_e = &mut core.edges[ru..ru + span];
                    for t in 0..span {
                        out_e[t] = pack_c1 | row_map[qs[t] as usize];
                    }
                    ru += span;
                }
                1 => {
                    let out_e = &mut core.edges[ru..ru + span];
                    for t in 0..span {
                        let rm = row_map[qs[t] as usize];
                        let kept_mask = !((rm as i32 >> 31) as u32);
                        out_e[t] = (pack_c1 & kept_mask) | (rm & 0x7FFF_FFFF);
                    }
                    ru += span;
                }
                _ => {
                    let u_map = &row_map[bp.dst as usize..bp.end_dst as usize];
                    for t in 0..span {
                        let keep = ((u_map[t] as i32) >= 0) as usize;
                        core.edges[ru] = pack_c1 | row_map[qs[t] as usize];
                        ru += keep;
                    }
                }
            }
        }
        debug_assert_eq!(ru, m_final as usize);
    } else if cfg.compact {
        let elim_v = &scratch.elim_v;
        let elim_code = &scratch.elim_code;
        let mut ru = 0usize;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let c1 = bp.code;
            let pack_c1 = if wide { 0 } else { c1 << bits };
            let u_map = &row_map[bp.dst as usize..bp.end_dst as usize];
            for t in 0..span {
                if (u_map[t] as i32) < 0 {
                    continue;
                }
                let rm = row_map[qs[t] as usize];
                if (rm as i32) >= 0 {
                    core.edges[ru] = if wide { rm } else { pack_c1 | rm };
                    if wide {
                        core.extra[ru] = c1;
                    }
                } else {
                    let ei = (rm & 0x7FFF_FFFF) as usize;
                    let rv = row_map[elim_v[ei] as usize];
                    let fc = elim_code[ei];
                    core.edges[ru] = if wide { rv } else { (fc << bits) | rv };
                    if wide {
                        core.extra[ru] = fc;
                    }
                }
                ru += 1;
            }
        }
        debug_assert_eq!(ru, m_final as usize);
    } else {
        let elim_v = &scratch.elim_v;
        let elim_code = &scratch.elim_code;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let c1 = bp.code;
            let pack_c1 = if wide { 0 } else { c1 << bits };
            let u0 = bp.dst as usize;
            let u_map = &row_map[u0..u0 + span];
            for t in 0..span {
                if (u_map[t] as i32) < 0 {
                    continue;
                }
                let ut = u0 + t;
                let rm = row_map[qs[t] as usize];
                if (rm as i32) >= 0 {
                    core.edges[ut] = if wide { rm } else { pack_c1 | rm };
                    if wide {
                        core.extra[ut] = c1;
                    }
                } else {
                    let ei = (rm & 0x7FFF_FFFF) as usize;
                    let v = elim_v[ei];
                    let fc = elim_code[ei];
                    core.edges[ut] = if wide { v } else { (fc << bits) | v };
                    if wide {
                        core.extra[ut] = fc;
                    }
                }
            }
        }
    }

    scratch.iv_rec4 = iv_buf;
    for &c in &scratch.touched_codes {
        scratch.wire_role[c as usize] = 0;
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
        bm.peak_scratch_bytes = scratch.peak_bytes_v4(
            core,
            m as usize,
            iv_len,
            k_bytes,
            orig_dict_len,
            full_short,
            false,
            !inline_ok,
        );
        Some(bm)
    } else {
        None
    };

    (tm, met)
}

#[cfg(not(target_feature = "popcnt"))]
const fn make_pop8() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        t[i] = (i as u32).count_ones() as u8;
        i += 1;
    }
    t
}

#[cfg(not(target_feature = "popcnt"))]
const fn make_pop7() -> [u8; 128] {
    let mut t = [0u8; 128];
    let mut i = 0usize;
    while i < 128 {
        t[i] = (i as u32).count_ones() as u8;
        i += 1;
    }
    t
}

#[cfg(not(target_feature = "popcnt"))]
const POP8: [u8; 256] = make_pop8();

#[cfg(not(target_feature = "popcnt"))]
const POP7: [u8; 128] = make_pop7();

#[cfg(target_feature = "popcnt")]
#[inline(always)]
fn rank1_v5(tbl: &[u64], x: u32) -> u32 {
    let e = tbl[(x >> 5) as usize];
    let bits32 = e as u32;
    let b = x & 31;
    (e >> 32) as u32 + (bits32 & ((1u32 << b) - 1)).count_ones()
}

#[cfg(target_feature = "popcnt")]
#[inline(always)]
fn rank1_and_kept_v5(tbl: &[u64], x: u32) -> (u32, bool) {
    let e = tbl[(x >> 5) as usize];
    let bits32 = e as u32;
    let b = x & 31;
    let r = (e >> 32) as u32 + (bits32 & ((1u32 << b) - 1)).count_ones();
    (r, ((bits32 >> b) & 1) != 0)
}

#[cfg(not(target_feature = "popcnt"))]
#[inline(always)]
fn rank1_v5(tbl: &[u32], x: u32) -> u32 {
    let e = tbl[(x >> 3) as usize];
    let b = x & 7;
    let mask = (1u32 << b) - 1;
    (e >> 8) + u32::from(POP7[(e & mask) as usize])
}

#[cfg(not(target_feature = "popcnt"))]
#[inline(always)]
fn rank1_and_kept_v5(tbl: &[u32], x: u32) -> (u32, bool) {
    let e = tbl[(x >> 3) as usize];
    let b = x & 7;
    let mask = (1u32 << b) - 1;
    let r = (e >> 8) + u32::from(POP7[(e & mask) as usize]);
    (r, ((e >> b) & 1) != 0)
}

/// 1- or 2-pass 10-bit radix sort of `bands_by_dst` by `dst` (`dst < 1_048_576`), skipping pass 2 when `m <= 1024`.
fn sort_bands_by_dst_v5(core: &OpenCore, scratch: &mut BandBipScratch, m: u32) {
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
    if m <= 1024 {
        std::mem::swap(&mut scratch.bands_by_dst, &mut scratch.tmp_bands);
        return;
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

/// v5: Band-space disjoint-class contraction with:
/// 1. Early thin-row gate (`m / n < 1/32` when `min_cut_frac > 0`) before `bsort`/`census`, fixing `guard_runs`;
/// 2. Zero-extra-pass `bsort` + L1d-resident 256-entry band-cursor cache + pre-sized `iv_rec4` in `census`,
///    with diagonal `idx = 0` skip sentinel eliminating the skip branch in `LitOnly` replay;
/// 3. Elimination of `row_map[0..m]` via single-load packed rank table (32-row `u64` under HW `popcnt`,
///    8-row `u32` + 128 B `POP7` LUT on baseline x86-64) and in-place `elim_v -> elim_packed` with 4 B `elim_spans32`;
/// 4. `DstBand`-order bipartite side-partitioned wiring (`Role 0` direct, `Role 1` branchless `cmov` over
///    `elim_packed`, `Role 2` word-chunk all-zero/all-one fast paths + branchless shift fallback);
/// 5. Mean reuse-per-code guard (`elim_total >= min_mean_reuse * cut_pairs`) preserving `guard_random` repair.
#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v5(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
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

    // Early thin-row gate: skip bsort/census on thick-run-dominated blocks (fixes guard_runs)
    // and guard against >24-bit row counts (impossible in bzip2, kept for safe rank_tbl32 packing).
    if m <= 2 || m >= (1 << 24) || (cfg.min_cut_frac > 0.0 && u64::from(m) * 32 < n as u64) {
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
            let mut bm = audit_block(core, scratch, m, m, mark, bits, orig_dict_len, 0, true, n);
            bm.peak_scratch_bytes = scratch.peak_bytes_v5(
                core,
                m as usize,
                0,
                1,
                orig_dict_len,
                false,
                true,
                true,
                false,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Active-byte remapping so dense_counts stays L1d/L2-resident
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
    let stride_u16 = stride as u16;
    let diag_step = stride_u16 + 1;

    // Phase 1: Sort B bands by dst (zero extra band_dense_row/dst_dense_col passes)
    let ts0 = Instant::now();
    sort_bands_by_dst_v5(core, scratch, m);
    let nb = core.bands.len();
    tm.band_sort_ns = ts0.elapsed().as_nanos() as u64;

    // Phase 2: Sequential band-intersection census with L1d 256-entry band-cursor cache
    let tc0 = Instant::now();
    let q_starts = starts(f.thin);
    let mut stream = q_starts;
    let mut b_cur = cursors;
    let mut b_end = [0u32; 256];
    let mut b_d1 = [u16::MAX; 256];
    let mut b_code = [0u32; 256];
    let mut b_len = [0u8; 256];
    let full_short = cfg.mode == DigramMode::FullShort;

    for a in 0..256 {
        if f.thin[a] > 0 {
            let b = core.bands[cursors[a]];
            b_end[a] = b.end();
            let c1 = b.code();
            b_d1[a] = if c1 < 256 {
                u16::from(byte_to_dense[c1 as usize]) * stride_u16
            } else {
                u16::MAX
            };
            if full_short {
                b_code[a] = c1;
                b_len[a] = core.lens[c1 as usize];
            }
        }
    }

    let max_iv = scratch.thin_runs.len() + nb.saturating_mul(2) + 1;
    if scratch.iv_rec4.len() < max_iv {
        scratch.iv_rec4.resize(max_iv, 0);
    }
    let mut iv_len = 0usize;
    let mut di = 0usize;
    let mut j = 0u32;
    let mut mark_guard = mark;

    if !full_short {
        let mut bp = scratch.bands_by_dst[0];
        let mut bp_end = bp.end_dst;
        let mut bp_d2 = if bp.code < 256 {
            u16::from(byte_to_dense[bp.code as usize])
        } else {
            u16::MAX
        };
        let mut bp_diag = bp_d2.wrapping_mul(diag_step);

        let bands = &core.bands;
        let bands_by_dst = &scratch.bands_by_dst;
        let dense_counts = &mut scratch.dense_counts;
        let iv_out = &mut scratch.iv_rec4[..max_iv];

        for &tr in &scratch.thin_runs {
            let a = (tr >> 8) as usize;
            let mut rem = u32::from(tr & 0xFF);
            let mut z = stream[a];
            let mut bend = b_end[a];
            let mut d1_row = b_d1[a];

            while rem > 0 {
                let span = rem.min(bend - z).min(bp_end - j);
                let cnt = if j + span > mark_guard {
                    mark_guard = u32::MAX;
                    span - 1
                } else {
                    span
                };

                // idx = 0 is the (0, 0) self-loop diagonal, so dense_counts[0] is always 0:
                // skips use (span << 16) | 0, eliminating the skip branch in LitOnly replay.
                let mut rec = span << 16;
                if cnt > 0 && d1_row != u16::MAX && bp_d2 != u16::MAX {
                    let idx = d1_row + bp_d2;
                    if idx != bp_diag {
                        dense_counts[idx as usize] += cnt;
                        rec |= u32::from(idx);
                    }
                }
                iv_out[iv_len] = rec;
                iv_len += 1;

                j += span;
                z += span;
                rem -= span;
                if z == bend {
                    let ci = b_cur[a] + 1;
                    b_cur[a] = ci;
                    if ci < nb {
                        let b = bands[ci];
                        bend = b.end();
                        let c1 = b.code();
                        d1_row = if c1 < 256 {
                            u16::from(byte_to_dense[c1 as usize]) * stride_u16
                        } else {
                            u16::MAX
                        };
                        b_end[a] = bend;
                        b_d1[a] = d1_row;
                    }
                }
                if j == bp_end {
                    di += 1;
                    if di < nb {
                        bp = bands_by_dst[di];
                        bp_end = bp.end_dst;
                        bp_d2 = if bp.code < 256 {
                            u16::from(byte_to_dense[bp.code as usize])
                        } else {
                            u16::MAX
                        };
                        bp_diag = bp_d2.wrapping_mul(diag_step);
                    }
                }
            }
            stream[a] = z;
        }
    } else {
        let mut bp = scratch.bands_by_dst[0];
        let mut bp_end = bp.end_dst;
        let mut bp_code = bp.code;
        let mut bp_d2 = if bp_code < 256 {
            u16::from(byte_to_dense[bp_code as usize])
        } else {
            u16::MAX
        };
        let mut bp_len = core.lens[bp_code as usize];

        let bands = &core.bands;
        let bands_by_dst = &scratch.bands_by_dst;
        let dense_counts = &mut scratch.dense_counts;
        let pair_id_ht = &mut scratch.pair_id_ht;
        let iv_out = &mut scratch.iv_rec4[..max_iv];

        for &tr in &scratch.thin_runs {
            let a = (tr >> 8) as usize;
            let mut rem = u32::from(tr & 0xFF);
            let mut z = stream[a];
            let mut bend = b_end[a];
            let mut d1_row = b_d1[a];
            let mut c1 = b_code[a];
            let mut l1 = b_len[a];

            while rem > 0 {
                let span = rem.min(bend - z).min(bp_end - j);
                let cnt = if j + span > mark_guard {
                    mark_guard = u32::MAX;
                    span - 1
                } else {
                    span
                };

                let mut rec = 0x8000_0000 | span;
                if cnt > 0 && c1 != bp_code {
                    if d1_row != u16::MAX && bp_d2 != u16::MAX {
                        let idx = d1_row + bp_d2;
                        dense_counts[idx as usize] += cnt;
                        rec = (span << 16) | u32::from(idx);
                    } else if l1 != LONG
                        && bp_len != LONG
                        && usize::from(l1) + usize::from(bp_len) <= INLINE
                    {
                        let pid = pair_id_ht.add_count(c1, bp_code, cnt);
                        debug_assert!(pid < (1 << 22));
                        rec = 0xC000_0000 | (span << 22) | pid;
                    }
                }
                iv_out[iv_len] = rec;
                iv_len += 1;

                j += span;
                z += span;
                rem -= span;
                if z == bend {
                    let ci = b_cur[a] + 1;
                    b_cur[a] = ci;
                    if ci < nb {
                        let b = bands[ci];
                        bend = b.end();
                        c1 = b.code();
                        d1_row = if c1 < 256 {
                            u16::from(byte_to_dense[c1 as usize]) * stride_u16
                        } else {
                            u16::MAX
                        };
                        l1 = core.lens[c1 as usize];
                        b_end[a] = bend;
                        b_d1[a] = d1_row;
                        b_code[a] = c1;
                        b_len[a] = l1;
                    }
                }
                if j == bp_end {
                    di += 1;
                    if di < nb {
                        bp = bands_by_dst[di];
                        bp_end = bp.end_dst;
                        bp_code = bp.code;
                        bp_d2 = if bp_code < 256 {
                            u16::from(byte_to_dense[bp_code as usize])
                        } else {
                            u16::MAX
                        };
                        bp_len = core.lens[bp_code as usize];
                    }
                }
            }
            stream[a] = z;
        }
    }
    let isect_intervals = iv_len as u64;
    debug_assert_eq!(j, m);
    debug_assert_eq!(di, scratch.bands_by_dst.len());

    scratch.digrams.clear();
    if full_short {
        scratch.digram_pid.clear();
    }
    let table_len = stride * stride;
    for idx in 0..table_len {
        let w = scratch.dense_counts[idx];
        if w != 0 {
            scratch.dense_counts[idx] = 0;
            if w >= 2 {
                let d1 = idx / stride;
                let d2 = idx % stride;
                scratch.digrams.push((
                    u32::from(dense_to_byte[d1]),
                    u32::from(dense_to_byte[d2]),
                    w,
                ));
                if full_short {
                    scratch.digram_pid.push(u32::MAX);
                }
            }
        }
    }
    if full_short {
        for &slot in &scratch.pair_id_ht.touched {
            let v = scratch.pair_id_ht.vals[slot];
            let w = (v >> 32) as u32;
            if w >= 2 {
                let pid = (v & 0xFFFF_FFFF) as u32;
                let k = scratch.pair_id_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
                scratch.digram_pid.push(pid);
            }
        }
    }

    let (elim_total, cut_pairs) = solve_max_directed_cut_with_pairs(orig_dict_len, scratch);
    tm.census_cut_ns = tc0.elapsed().as_nanos() as u64;

    // Gate check: minimum cut fraction + mean reuse-per-code guard (fixes guard_random)
    let fail_gate = elim_total == 0
        || (elim_total as f64) < cfg.min_cut_frac * (m as f64)
        || (min_mean_reuse > 0
            && u64::from(elim_total) < u64::from(min_mean_reuse) * u64::from(cut_pairs));

    if fail_gate {
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
        }
        if full_short {
            scratch.pair_id_ht.clear();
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
            bm.peak_scratch_bytes = scratch.peak_bytes_v5(
                core,
                m as usize,
                iv_len,
                k_bytes,
                orig_dict_len,
                full_short,
                false,
                true,
                false,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 2b: Dictionary materialisation (reuses zeroed dense_counts as u32 dense_fused)
    let td0 = Instant::now();
    if scratch.wire_role.len() < orig_dict_len {
        scratch.wire_role.resize(orig_dict_len, 0);
    }
    if full_short {
        scratch.pair_id_ht.fused.clear();
        scratch
            .pair_id_ht
            .fused
            .resize(scratch.pair_id_ht.touched.len(), 0);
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
            scratch.wire_role[c1 as usize] = 1;
            scratch.wire_role[c2 as usize] = 2;
            if c1 < 256 && c2 < 256 {
                let d1 = usize::from(byte_to_dense[c1 as usize]);
                let d2 = usize::from(byte_to_dense[c2 as usize]);
                scratch.dense_counts[d1 * stride + d2] = new_code;
            } else {
                let pid = scratch.digram_pid[i] as usize;
                scratch.pair_id_ht.fused[pid] = new_code;
            }
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }
    debug_assert!(core.lens.len() < (1 << 24));
    debug_assert_eq!(scratch.dense_counts[0], 0);
    tm.dict_mat_ns = td0.elapsed().as_nanos() as u64;

    // Phase 3a: qdec + L1d kept_bits replay + compact packed rank_tbl + in-place elim_packed (NO row_map!)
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

    let m_final = if cfg.compact { m - elim_total } else { m };
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    let inline_ok = cfg.compact && !wide;

    let need_elim = elim_total as usize + 1; // +1 sentinel for branchless Role 1
    if scratch.elim_v.len() < need_elim {
        scratch.elim_v.resize(need_elim, 0);
    }
    scratch.elim_spans32.clear();

    let mut ei_write = 0usize;
    let mut j_cur = 0u32;
    let mut di_cur = 0usize;
    let mut bp_cur = scratch.bands_by_dst[0];
    let mut bp_end_cur = bp_cur.end_dst;

    {
        let iv_slice = &scratch.iv_rec4[..iv_len];
        let bands_by_dst = &scratch.bands_by_dst;
        let dense_counts = &scratch.dense_counts;
        let kept_bits = &mut scratch.kept_bits[..nwords];
        let elim_v = &mut scratch.elim_v[..need_elim];
        let elim_spans32 = &mut scratch.elim_spans32;
        let q_ranks = &core.q_ranks;

        if !full_short {
            for &rec in iv_slice {
                let fused = dense_counts[(rec & 0xFFFF) as usize];
                let span = rec >> 16;
                if fused != 0 {
                    while j_cur >= bp_end_cur {
                        di_cur += 1;
                        bp_cur = bands_by_dst[di_cur];
                        bp_end_cur = bp_cur.end_dst;
                    }
                    let zp0 = (bp_cur.z_start + (j_cur - bp_cur.dst)) as usize;
                    if mark.wrapping_sub(j_cur) >= span {
                        let lo = j_cur & 63;
                        if lo + span <= 64 {
                            let mask = if span == 64 {
                                !0u64
                            } else {
                                ((1u64 << span) - 1) << lo
                            };
                            kept_bits[(j_cur >> 6) as usize] &= !mask;
                        } else {
                            clear_range(kept_bits, j_cur, span);
                        }
                        let sp = span as usize;
                        for k in 0..sp {
                            elim_v[ei_write + k] = q_ranks[zp0 + k];
                        }
                        ei_write += sp;
                        elim_spans32.push((span << 24) | fused);
                    } else {
                        let prefix_len = mark - j_cur;
                        if prefix_len > 0 {
                            clear_range(kept_bits, j_cur, prefix_len);
                            let sp = prefix_len as usize;
                            for k in 0..sp {
                                elim_v[ei_write + k] = q_ranks[zp0 + k];
                            }
                            ei_write += sp;
                            elim_spans32.push((prefix_len << 24) | fused);
                        }
                        let suffix_start = mark + 1;
                        let suffix_len = (j_cur + span) - suffix_start;
                        if suffix_len > 0 {
                            let zp_s = zp0 + (suffix_start - j_cur) as usize;
                            clear_range(kept_bits, suffix_start, suffix_len);
                            let sp = suffix_len as usize;
                            for k in 0..sp {
                                elim_v[ei_write + k] = q_ranks[zp_s + k];
                            }
                            ei_write += sp;
                            elim_spans32.push((suffix_len << 24) | fused);
                        }
                    }
                }
                j_cur += span;
            }
        } else {
            let pair_fused = &scratch.pair_id_ht.fused;
            for &rec in iv_slice {
                let tag = rec >> 30;
                if tag == 2 {
                    j_cur += rec & 0xFF;
                    continue;
                }
                let (span, fused) = if tag == 0 {
                    ((rec >> 16) & 0xFF, dense_counts[(rec & 0xFFFF) as usize])
                } else {
                    ((rec >> 22) & 0xFF, pair_fused[(rec & 0x003F_FFFF) as usize])
                };
                if fused != 0 {
                    while j_cur >= bp_end_cur {
                        di_cur += 1;
                        bp_cur = bands_by_dst[di_cur];
                        bp_end_cur = bp_cur.end_dst;
                    }
                    let zp0 = (bp_cur.z_start + (j_cur - bp_cur.dst)) as usize;
                    if mark.wrapping_sub(j_cur) >= span {
                        let lo = j_cur & 63;
                        if lo + span <= 64 {
                            let mask = if span == 64 {
                                !0u64
                            } else {
                                ((1u64 << span) - 1) << lo
                            };
                            kept_bits[(j_cur >> 6) as usize] &= !mask;
                        } else {
                            clear_range(kept_bits, j_cur, span);
                        }
                        let sp = span as usize;
                        for k in 0..sp {
                            elim_v[ei_write + k] = q_ranks[zp0 + k];
                        }
                        ei_write += sp;
                        elim_spans32.push((span << 24) | fused);
                    } else {
                        let prefix_len = mark - j_cur;
                        if prefix_len > 0 {
                            clear_range(kept_bits, j_cur, prefix_len);
                            let sp = prefix_len as usize;
                            for k in 0..sp {
                                elim_v[ei_write + k] = q_ranks[zp0 + k];
                            }
                            ei_write += sp;
                            elim_spans32.push((prefix_len << 24) | fused);
                        }
                        let suffix_start = mark + 1;
                        let suffix_len = (j_cur + span) - suffix_start;
                        if suffix_len > 0 {
                            let zp_s = zp0 + (suffix_start - j_cur) as usize;
                            clear_range(kept_bits, suffix_start, suffix_len);
                            let sp = suffix_len as usize;
                            for k in 0..sp {
                                elim_v[ei_write + k] = q_ranks[zp_s + k];
                            }
                            ei_write += sp;
                            elim_spans32.push((suffix_len << 24) | fused);
                        }
                    }
                }
                j_cur += span;
            }
        }
    }
    debug_assert_eq!(j_cur, m);
    debug_assert_eq!(ei_write, elim_total as usize);
    scratch.elim_v.truncate(need_elim);
    scratch.elim_v[elim_total as usize] = 0;

    // Clear minted literal slots in dense_counts and clear pair_id_ht
    for &(c1, c2, _) in &scratch.digrams {
        if c1 < 256 && c2 < 256 {
            let d1 = usize::from(byte_to_dense[c1 as usize]);
            let d2 = usize::from(byte_to_dense[c2 as usize]);
            scratch.dense_counts[d1 * stride + d2] = 0;
        }
    }
    if full_short {
        scratch.pair_id_ht.clear();
    }

    // Build compact single-load packed rank table directly from kept_bits (NO row_map[0..m]!)
    #[cfg(target_feature = "popcnt")]
    {
        let n32 = nwords * 2;
        if scratch.rank_tbl64.len() < n32 {
            scratch.rank_tbl64.resize(n32, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let kw = scratch.kept_bits[w];
            let lo = kw as u32;
            scratch.rank_tbl64[2 * w] = (u64::from(acc) << 32) | u64::from(lo);
            acc += lo.count_ones();
            let hi = (kw >> 32) as u32;
            scratch.rank_tbl64[2 * w + 1] = (u64::from(acc) << 32) | u64::from(hi);
            acc += hi.count_ones();
        }
        debug_assert_eq!(acc, m - elim_total);
    }
    #[cfg(not(target_feature = "popcnt"))]
    {
        let n8 = nwords * 8;
        if scratch.rank_tbl32.len() < n8 {
            scratch.rank_tbl32.resize(n8, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let mut kw = scratch.kept_bits[w];
            let base = w * 8;
            for s in 0..8 {
                let b = (kw & 0xFF) as u32;
                scratch.rank_tbl32[base + s] = (acc << 8) | b;
                acc += u32::from(POP8[b as usize]);
                kw >>= 8;
            }
        }
        debug_assert_eq!(acc, m - elim_total);
    }

    #[cfg(target_feature = "popcnt")]
    let rank_tbl = &scratch.rank_tbl64[..nwords * 2];
    #[cfg(not(target_feature = "popcnt"))]
    let rank_tbl = &scratch.rank_tbl32[..nwords * 8];

    // Pre-pack elim_v in-place as elim_packed[ei] = (fc << bits) | rank1(v) (zero elim_code, zero row_map!)
    if inline_ok {
        let mut ei = 0usize;
        for &sp_fc in &scratch.elim_spans32 {
            let sp = (sp_fc >> 24) as usize;
            let pack_fc = (sp_fc & 0x00FF_FFFF) << bits;
            for slot in &mut scratch.elim_v[ei..ei + sp] {
                *slot = pack_fc | rank1_v5(rank_tbl, *slot);
            }
            ei += sp;
        }
        debug_assert_eq!(ei, elim_total as usize);
    } else {
        scratch.elim_code.clear();
        scratch.elim_code.reserve(elim_total as usize);
        for &sp_fc in &scratch.elim_spans32 {
            let sp = (sp_fc >> 24) as usize;
            let fc = sp_fc & 0x00FF_FFFF;
            scratch.elim_code.resize(scratch.elim_code.len() + sp, fc);
        }
        debug_assert_eq!(scratch.elim_code.len(), elim_total as usize);
    }

    let mark_final = if cfg.compact {
        rank1_v5(rank_tbl, mark)
    } else {
        mark
    };
    tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;

    // Phase 3b: DstBand-Order Bipartite Side-Partitioned Wiring directly over packed rank_tbl + elim_packed
    let tw0 = Instant::now();
    let need_edges = m_final as usize + 1;
    if core.edges.len() < need_edges {
        core.edges.resize(need_edges, 0);
    }
    core.extra.clear();
    if wide {
        core.extra.resize(m_final as usize, 0);
    }

    let kept_bits = &scratch.kept_bits[..nwords];
    let elim_packed = &scratch.elim_v[..need_elim];
    let q_ranks = &core.q_ranks;
    let wire_role = &scratch.wire_role;

    if inline_ok {
        let mut ru = 0usize;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let pack_c1 = bp.code << bits;
            match wire_role[bp.code as usize] {
                0 => {
                    let out_e = &mut core.edges[ru..ru + span];
                    for t in 0..span {
                        out_e[t] = pack_c1 | rank1_v5(rank_tbl, qs[t]);
                    }
                    ru += span;
                }
                1 => {
                    let out_e = &mut core.edges[ru..ru + span];
                    for t in 0..span {
                        let jt = qs[t];
                        let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                        let kept_edge = pack_c1 | rj;
                        let elim_edge = elim_packed[(jt - rj) as usize];
                        out_e[t] = if kept { kept_edge } else { elim_edge };
                    }
                    ru += span;
                }
                _ => {
                    let mut u = bp.dst;
                    let end_u = bp.end_dst;
                    let mut t = 0usize;
                    while u < end_u {
                        let w = (u >> 6) as usize;
                        let bit = u & 63;
                        let chunk = (64 - bit).min(end_u - u) as usize;
                        let mask = if chunk == 64 {
                            !0u64
                        } else {
                            (1u64 << chunk) - 1
                        };
                        let mut kb = (kept_bits[w] >> bit) & mask;
                        if kb == 0 {
                            // entire chunk eliminated
                        } else if kb == mask {
                            let out_e = &mut core.edges[ru..ru + chunk];
                            let qs_chunk = &qs[t..t + chunk];
                            for k in 0..chunk {
                                out_e[k] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                            }
                            ru += chunk;
                        } else {
                            let qs_chunk = &qs[t..t + chunk];
                            for k in 0..chunk {
                                let keep = (kb & 1) as usize;
                                core.edges[ru] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                                ru += keep;
                                kb >>= 1;
                            }
                        }
                        u += chunk as u32;
                        t += chunk;
                    }
                }
            }
        }
        debug_assert_eq!(ru, m_final as usize);
    } else if cfg.compact {
        let elim_code = &scratch.elim_code;
        let mut ru = 0usize;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let c1 = bp.code;
            let pack_c1 = if wide { 0 } else { c1 << bits };
            let u0 = bp.dst;
            for t in 0..span {
                if !is_kept(kept_bits, u0 + t as u32) {
                    continue;
                }
                let jt = qs[t];
                let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                if kept {
                    core.edges[ru] = if wide { rj } else { pack_c1 | rj };
                    if wide {
                        core.extra[ru] = c1;
                    }
                } else {
                    let ei = (jt - rj) as usize;
                    let rv = rank1_v5(rank_tbl, elim_packed[ei]);
                    let fc = elim_code[ei];
                    core.edges[ru] = if wide { rv } else { (fc << bits) | rv };
                    if wide {
                        core.extra[ru] = fc;
                    }
                }
                ru += 1;
            }
        }
        debug_assert_eq!(ru, m_final as usize);
    } else {
        let elim_code = &scratch.elim_code;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let c1 = bp.code;
            let pack_c1 = if wide { 0 } else { c1 << bits };
            let u0 = bp.dst;
            for t in 0..span {
                let ut = u0 + t as u32;
                if !is_kept(kept_bits, ut) {
                    continue;
                }
                let jt = qs[t];
                let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                if kept {
                    core.edges[ut as usize] = if wide { jt } else { pack_c1 | jt };
                    if wide {
                        core.extra[ut as usize] = c1;
                    }
                } else {
                    let ei = (jt - rj) as usize;
                    let v = elim_packed[ei];
                    let fc = elim_code[ei];
                    core.edges[ut as usize] = if wide { v } else { (fc << bits) | v };
                    if wide {
                        core.extra[ut as usize] = fc;
                    }
                }
            }
        }
    }

    for &c in &scratch.touched_codes {
        scratch.wire_role[c as usize] = 0;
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
        bm.peak_scratch_bytes = scratch.peak_bytes_v5(
            core,
            m as usize,
            iv_len,
            k_bytes,
            orig_dict_len,
            full_short,
            false,
            false,
            !inline_ok,
        );
        Some(bm)
    } else {
        None
    };

    (tm, met)
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn record_elim_span_v6(
    j: u32,
    span: u32,
    mark: u32,
    zp0: usize,
    fused: u32,
    kept_bits: &mut [u64],
    q_ranks: &[u32],
    elim_v: &mut Vec<u32>,
    elim_spans32: &mut Vec<u32>,
) {
    if mark.wrapping_sub(j) >= span {
        let lo = j & 63;
        if lo + span <= 64 {
            let mask = if span == 64 {
                !0u64
            } else {
                ((1u64 << span) - 1) << lo
            };
            kept_bits[(j >> 6) as usize] &= !mask;
        } else {
            clear_range(kept_bits, j, span);
        }
        let sp = span as usize;
        if sp == 1 {
            elim_v.push(q_ranks[zp0]);
        } else {
            elim_v.extend_from_slice(&q_ranks[zp0..zp0 + sp]);
        }
        elim_spans32.push((span << 24) | fused);
    } else {
        let prefix_len = mark - j;
        if prefix_len > 0 {
            clear_range(kept_bits, j, prefix_len);
            let sp = prefix_len as usize;
            elim_v.extend_from_slice(&q_ranks[zp0..zp0 + sp]);
            elim_spans32.push((prefix_len << 24) | fused);
        }
        let suffix_start = mark + 1;
        let suffix_len = (j + span) - suffix_start;
        if suffix_len > 0 {
            let zp_s = zp0 + (suffix_start - j) as usize;
            clear_range(kept_bits, suffix_start, suffix_len);
            let sp = suffix_len as usize;
            elim_v.extend_from_slice(&q_ranks[zp_s..zp_s + sp]);
            elim_spans32.push((suffix_len << 24) | fused);
        }
    }
}

// Bands partition [0, m) in destination order. Each directory entry is a
// lower bound on the containing band; correction never skips the true band.
fn fill_dst_directory<const SHIFT: u32>(bands: &[DstBand], directory: &mut [u32]) {
    let mut di = 0usize;
    for (bucket, slot) in directory.iter_mut().enumerate() {
        let target = (bucket as u32) << SHIFT;
        while di + 1 < bands.len() && bands[di].end_dst <= target {
            di += 1;
        }
        *slot = di as u32;
    }
}

#[inline(always)]
fn find_dst_band<const SHIFT: u32>(bands: &[DstBand], directory: &[u32], row: u32) -> usize {
    let mut di = directory[(row >> SHIFT) as usize] as usize;
    while bands[di].end_dst <= row {
        di += 1;
    }
    di
}

/// v6: Sampled `q_ranks` digram cut + single-pass non-`B`-skip direct elimination (zero `iv_rec4`)
/// + L1d-resident `|A|×|B|` fused table + sparse-chunk `trailing_zeros` Role 2 wiring:
/// 1. Early thin-row gate (`m / n < 1/32` when `min_cut_frac > 0`) before `bsort`/`qdec`/`census`;
/// 2. `bsort` + 64-row `dst_dir` O(1) band directory + upfront `qdec` (timed inside `census_cut_ns`
///    so `total_c_ns()` accounts for 100% of constructor time);
/// 3. Uniform strided `core.bands` × `q_ranks` sampled census (exact 100% when `m <= 8192` or
///    `sample_stride <= 1`), guaranteeing `exact_count >= sample_count >= 2` (0 one-use inline words
///    on single-cycle BWTs) without touching `thin_runs` or materialising `iv_rec4`;
/// 4. Single-pass L-order elimination over `thin_runs` with coalesced non-`B`-band fast-skip
///    (`stream[a] += rem; j += rem; continue;`), lazy `b_cur[a]` catch-up, and L1d `ab_fused` lookup;
/// 5. Compact single-load packed rank table + in-place `elim_packed` + `DstBand`-order wiring with
///    guarded `if kept` Role 1 lookup (skipping `elim_packed` L2 loads on kept rows) and
///    `trailing_zeros()` bit-iteration on mixed Role 2 chunks (skipping eliminated rows).
#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v6(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
    sample_stride: u32,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    run_band_bipartite_directory::<5>(
        core,
        scratch,
        records,
        n,
        p,
        limit,
        cfg,
        min_mean_reuse,
        sample_stride,
        collect_metrics,
        out,
    )
}

/// v7 changes only the destination-directory granularity to 128 rows.
#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v7(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
    sample_stride: u32,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    run_band_bipartite_directory::<7>(
        core,
        scratch,
        records,
        n,
        p,
        limit,
        cfg,
        min_mean_reuse,
        sample_stride,
        collect_metrics,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_band_bipartite_directory<const DIR_SHIFT: u32>(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
    sample_stride: u32,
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

    // Early thin-row gate (same as v5; fixes guard_runs before bsort/qdec/census).
    if m <= 2 || m >= (1 << 24) || (cfg.min_cut_frac > 0.0 && u64::from(m) * 32 < n as u64) {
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
            let mut bm = audit_block(core, scratch, m, m, mark, bits, orig_dict_len, 0, true, n);
            bm.peak_scratch_bytes = scratch.peak_bytes_v6(
                core,
                m as usize,
                1,
                orig_dict_len,
                false,
                true,
                true,
                false,
                false,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Active-byte remapping for L1d/L2 sampled literal histogram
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
    let stride_u16 = stride as u16;
    let full_short = cfg.mode == DigramMode::FullShort;

    // Phase 1: Sort B bands by dst + build fixed-granularity bucket directory with exact forward correction
    let ts0 = Instant::now();
    sort_bands_by_dst_v5(core, scratch, m);
    let nb = core.bands.len();
    let n_bkt = ((m as usize) >> DIR_SHIFT) + 1;
    if scratch.dst_dir.len() < n_bkt {
        scratch.dst_dir.resize(n_bkt, 0);
    }
    fill_dst_directory::<DIR_SHIFT>(&scratch.bands_by_dst, &mut scratch.dst_dir[..n_bkt]);
    tm.band_sort_ns = ts0.elapsed().as_nanos() as u64;

    // Phase 2: qdec + uniform strided core.bands × q_ranks sampled census + max-directed-cut
    // Note: qdec_ns is recorded as a sub-phase of census_cut_ns (total_c_ns() includes census_cut_ns, not qdec_ns).
    let tc0 = Instant::now();
    core.decode_outq_to_flat_q(m as usize, &heads, &f.thin, out);
    tm.qdec_ns = tc0.elapsed().as_nanos() as u64;

    let s_step = if m <= 8192 || sample_stride <= 1 {
        1u32
    } else {
        sample_stride
    };
    let mut sample_total = 0u32;
    let mut z_next = 0u32;
    let mut sampled_rows = 0u64;

    {
        let q_ranks = &core.q_ranks;
        let bands_by_dst = &scratch.bands_by_dst;
        let dst_dir = &scratch.dst_dir[..n_bkt];
        let dense_counts = &mut scratch.dense_counts;
        let lens = &core.lens;
        let mut prev_dst = u32::MAX;
        let mut prev_end = 0u32;
        let mut prev_code = 0u32;

        if !full_short {
            for &b in &core.bands {
                let z_end = b.end();
                if z_next >= z_end {
                    continue;
                }
                let c1 = b.code();
                if c1 < 256 {
                    let d1_row = u16::from(byte_to_dense[c1 as usize]) * stride_u16;
                    let mut z = z_next;
                    while z < z_end {
                        let j = q_ranks[z as usize];
                        if j != mark {
                            let c2 = if j >= prev_dst && j < prev_end {
                                prev_code
                            } else {
                                let di = find_dst_band::<DIR_SHIFT>(bands_by_dst, dst_dir, j);
                                let bp = bands_by_dst[di];
                                prev_dst = bp.dst;
                                prev_end = bp.end_dst;
                                prev_code = bp.code;
                                prev_code
                            };
                            if c2 < 256 && c2 != c1 {
                                let d2 = u16::from(byte_to_dense[c2 as usize]);
                                dense_counts[(d1_row + d2) as usize] += 1;
                            }
                        }
                        sample_total += 1;
                        sampled_rows += 1;
                        z += s_step;
                    }
                    z_next = z;
                } else {
                    let skipped = (z_end - 1 - z_next) / s_step + 1;
                    sample_total += skipped;
                    z_next += skipped * s_step;
                }
            }
        } else {
            let pair_ht = &mut scratch.v6_sample_ht;
            for &b in &core.bands {
                let z_end = b.end();
                if z_next >= z_end {
                    continue;
                }
                let c1 = b.code();
                let l1 = lens[c1 as usize];
                if l1 != LONG && usize::from(l1) < INLINE {
                    let d1_row = if c1 < 256 {
                        u16::from(byte_to_dense[c1 as usize]) * stride_u16
                    } else {
                        u16::MAX
                    };
                    let mut z = z_next;
                    while z < z_end {
                        let j = q_ranks[z as usize];
                        if j != mark {
                            let c2 = if j >= prev_dst && j < prev_end {
                                prev_code
                            } else {
                                let di = find_dst_band::<DIR_SHIFT>(bands_by_dst, dst_dir, j);
                                let bp = bands_by_dst[di];
                                prev_dst = bp.dst;
                                prev_end = bp.end_dst;
                                prev_code = bp.code;
                                prev_code
                            };
                            if c2 != c1 {
                                if d1_row != u16::MAX && c2 < 256 {
                                    let d2 = u16::from(byte_to_dense[c2 as usize]);
                                    dense_counts[(d1_row + d2) as usize] += 1;
                                } else {
                                    let l2 = lens[c2 as usize];
                                    if l2 != LONG && usize::from(l1) + usize::from(l2) <= INLINE {
                                        pair_ht.add_count(c1, c2, 1);
                                    }
                                }
                            }
                        }
                        sample_total += 1;
                        sampled_rows += 1;
                        z += s_step;
                    }
                    z_next = z;
                } else {
                    let skipped = (z_end - 1 - z_next) / s_step + 1;
                    sample_total += skipped;
                    z_next += skipped * s_step;
                }
            }
        }
    }

    scratch.digrams.clear();
    let table_len = stride * stride;
    for idx in 0..table_len {
        let w = scratch.dense_counts[idx];
        if w != 0 {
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
    }
    if full_short {
        for &slot in &scratch.v6_sample_ht.touched {
            let w = scratch.v6_sample_ht.vals[slot];
            if w >= 2 {
                let k = scratch.v6_sample_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
            }
        }
        scratch.v6_sample_ht.clear();
    }

    let (sample_elim, cut_pairs) = solve_max_directed_cut_with_pairs(orig_dict_len, scratch);
    tm.census_cut_ns = tc0.elapsed().as_nanos() as u64;

    // Conservative pre-gate before dict_mat and single-pass elimination (exact gate also checked after Phase 3a).
    let fail_pre_gate = sample_elim == 0
        || (cfg.min_cut_frac > 0.0
            && (sample_elim as f64) < cfg.min_cut_frac * 0.85 * (sample_total as f64))
        || (min_mean_reuse > 0
            && s_step == 1
            && u64::from(sample_elim) < u64::from(min_mean_reuse) * u64::from(cut_pairs));

    if fail_pre_gate {
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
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
                sampled_rows,
                true,
                n,
            );
            bm.peak_scratch_bytes = scratch.peak_bytes_v6(
                core,
                m as usize,
                k_bytes,
                orig_dict_len,
                full_short,
                false,
                true,
                false,
                false,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 2b: Dictionary materialisation + compact L1d |A|×|B| fused lookup table
    let td0 = Instant::now();
    if scratch.wire_role.len() < orig_dict_len {
        scratch.wire_role.resize(orig_dict_len, 0);
    }
    if scratch.code_to_aid.len() < orig_dict_len {
        scratch.code_to_aid.resize(orig_dict_len, u16::MAX);
    }
    if scratch.code_to_bid.len() < orig_dict_len {
        scratch.code_to_bid.resize(orig_dict_len, u16::MAX);
    }

    scratch.v6_minted.clear();
    let mut num_a = 0usize;
    let mut num_b = 0usize;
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

            scratch.wire_role[c1 as usize] = 1;
            scratch.wire_role[c2 as usize] = 2;
            if scratch.code_to_aid[c1 as usize] == u16::MAX {
                scratch.code_to_aid[c1 as usize] = num_a as u16;
                num_a += 1;
            }
            if scratch.code_to_bid[c2 as usize] == u16::MAX {
                scratch.code_to_bid[c2 as usize] = num_b as u16;
                num_b += 1;
            }
            scratch.v6_minted.push((c1, c2, new_code));
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }

    let flat_ab = (num_a + 1).saturating_mul(num_b) <= 16_384;
    let sentinel_row = if flat_ab {
        (num_a * num_b) as u16
    } else {
        u16::MAX
    };
    if flat_ab {
        let ab_len = (num_a + 1) * num_b;
        scratch.ab_fused.resize(ab_len, 0);
        scratch.ab_fused[..ab_len].fill(0);
        let nb_u16 = num_b as u16;
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            let aid = scratch.code_to_aid[ci];
            if aid != u16::MAX {
                scratch.code_to_aid[ci] = aid * nb_u16;
            }
        }
        for &(c1, c2, fc) in &scratch.v6_minted {
            let idx = usize::from(scratch.code_to_aid[c1 as usize])
                + usize::from(scratch.code_to_bid[c2 as usize]);
            scratch.ab_fused[idx] = fc;
        }
    } else {
        // Hybrid: flat L1d table for literal-literal pairs, compact PairTable for minted short-word pairs.
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            scratch.code_to_aid[ci] = u16::MAX;
            scratch.code_to_bid[ci] = u16::MAX;
        }
        let mut num_a_lit = 0usize;
        let mut num_b_lit = 0usize;
        for &(c1, c2, _) in &scratch.v6_minted {
            if c1 < 256 {
                if scratch.code_to_aid[c1 as usize] == u16::MAX {
                    scratch.code_to_aid[c1 as usize] = num_a_lit as u16;
                    num_a_lit += 1;
                }
            } else {
                scratch.code_to_aid[c1 as usize] = 0xFFFE;
            }
            if c2 < 256 {
                if scratch.code_to_bid[c2 as usize] == u16::MAX {
                    scratch.code_to_bid[c2 as usize] = num_b_lit as u16;
                    num_b_lit += 1;
                }
            } else {
                scratch.code_to_bid[c2 as usize] = 0xFFFE;
            }
        }
        let ab_len = num_a_lit * num_b_lit;
        scratch.ab_fused.resize(ab_len, 0);
        scratch.ab_fused[..ab_len].fill(0);
        let nb_lit_u16 = num_b_lit as u16;
        for &c in &scratch.touched_codes {
            if c < 256 {
                let ci = c as usize;
                let aid = scratch.code_to_aid[ci];
                if aid < 0xFFFE {
                    scratch.code_to_aid[ci] = aid * nb_lit_u16;
                }
            }
        }
        for &(c1, c2, fc) in &scratch.v6_minted {
            if c1 < 256 && c2 < 256 {
                let idx = usize::from(scratch.code_to_aid[c1 as usize])
                    + usize::from(scratch.code_to_bid[c2 as usize]);
                scratch.ab_fused[idx] = fc;
            } else {
                scratch.v6_fused_ht.add_count(c1, c2, fc);
            }
        }
    }
    debug_assert!(core.lens.len() < (1 << 24));
    tm.dict_mat_ns = td0.elapsed().as_nanos() as u64;

    // Phase 3a: Single-pass L-order direct elimination (non-B-band coalesced fast-skip, ZERO iv_rec4!)
    let tr0 = Instant::now();
    let nwords = ((m as usize) + 63) >> 6;
    if scratch.kept_bits.len() < nwords {
        scratch.kept_bits.resize(nwords, !0u64);
    }
    scratch.kept_bits[..nwords].fill(!0u64);
    if (m & 63) != 0 {
        scratch.kept_bits[nwords - 1] = (1u64 << (m & 63)) - 1;
    }

    let est_elim = ((u64::from(sample_elim) * u64::from(s_step)) as usize).min(m as usize);
    scratch.elim_v.clear();
    let need_cap = est_elim + est_elim / 4 + 64;
    if scratch.elim_v.capacity() < need_cap {
        scratch.elim_v.reserve(need_cap - scratch.elim_v.capacity());
    }
    scratch.elim_spans32.clear();

    let q_starts = starts(f.thin);
    let mut stream = q_starts;
    let mut b_cur = cursors;
    let mut b_end = [0u32; 256];
    let mut b_aid = [sentinel_row; 256];
    let mut b_code = [0u32; 256];

    for a in 0..256 {
        if f.thin[a] > 0 {
            let b = core.bands[cursors[a]];
            b_end[a] = b.end();
            let c1 = b.code();
            let raw = scratch.code_to_aid[c1 as usize];
            b_aid[a] = if flat_ab && raw == u16::MAX {
                sentinel_row
            } else {
                raw
            };
            if !flat_ab {
                b_code[a] = c1;
            }
        }
    }

    {
        let bands = &core.bands;
        let bands_by_dst = &scratch.bands_by_dst;
        let wire_role = &scratch.wire_role;
        let code_to_aid = &scratch.code_to_aid;
        let code_to_bid = &scratch.code_to_bid;
        let ab_fused = &scratch.ab_fused;
        let v6_fused_ht = &scratch.v6_fused_ht;
        let kept_bits = &mut scratch.kept_bits[..nwords];
        let elim_v = &mut scratch.elim_v;
        let elim_spans32 = &mut scratch.elim_spans32;
        let q_ranks = &core.q_ranks;

        let mut j = 0u32;
        let mut di = 0usize;
        let mut skip_end = 0u32;
        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
            skip_end = bands_by_dst[di].end_dst;
            di += 1;
        }
        let mut bp = if di < nb {
            bands_by_dst[di]
        } else {
            DstBand::default()
        };
        let mut bp_end = bp.end_dst;
        let mut bp_bid = if di < nb {
            code_to_bid[bp.code as usize]
        } else {
            u16::MAX
        };

        if flat_ab {
            for &tr in &scratch.thin_runs {
                let a = (tr >> 8) as usize;
                let mut rem = u32::from(tr & 0xFF);
                if j + rem <= skip_end {
                    stream[a] += rem;
                    j += rem;
                    continue;
                }
                if j < skip_end {
                    let take = skip_end - j;
                    stream[a] += take;
                    j = skip_end;
                    rem -= take;
                }
                let mut z = stream[a];
                let mut bend = b_end[a];
                let mut aid = b_aid[a];
                if z >= bend {
                    let mut ci = b_cur[a] + 1;
                    while bands[ci].end() <= z {
                        ci += 1;
                    }
                    b_cur[a] = ci;
                    let b = bands[ci];
                    bend = b.end();
                    let raw = code_to_aid[b.code() as usize];
                    aid = if raw == u16::MAX { sentinel_row } else { raw };
                    b_end[a] = bend;
                    b_aid[a] = aid;
                }
                while rem > 0 {
                    let span = rem.min(bend - z).min(bp_end - j);
                    let fused = ab_fused[(aid + bp_bid) as usize];
                    if fused != 0 {
                        let zp0 = (bp.z_start + (j - bp.dst)) as usize;
                        record_elim_span_v6(
                            j,
                            span,
                            mark,
                            zp0,
                            fused,
                            kept_bits,
                            q_ranks,
                            elim_v,
                            elim_spans32,
                        );
                    }
                    j += span;
                    z += span;
                    rem -= span;
                    if z == bend {
                        let ci = b_cur[a] + 1;
                        b_cur[a] = ci;
                        if ci < nb {
                            let b = bands[ci];
                            bend = b.end();
                            let raw = code_to_aid[b.code() as usize];
                            aid = if raw == u16::MAX { sentinel_row } else { raw };
                            b_end[a] = bend;
                            b_aid[a] = aid;
                        }
                    }
                    if j == bp_end {
                        di += 1;
                        skip_end = j;
                        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
                            skip_end = bands_by_dst[di].end_dst;
                            di += 1;
                        }
                        if di < nb {
                            bp = bands_by_dst[di];
                            bp_end = bp.end_dst;
                            bp_bid = code_to_bid[bp.code as usize];
                        }
                        if rem > 0 && j < skip_end {
                            let take = rem.min(skip_end - j);
                            z += take;
                            j += take;
                            rem -= take;
                            if rem > 0 && z >= bend {
                                let mut ci = b_cur[a] + 1;
                                while bands[ci].end() <= z {
                                    ci += 1;
                                }
                                b_cur[a] = ci;
                                let b = bands[ci];
                                bend = b.end();
                                let raw = code_to_aid[b.code() as usize];
                                aid = if raw == u16::MAX { sentinel_row } else { raw };
                                b_end[a] = bend;
                                b_aid[a] = aid;
                            }
                        }
                    }
                }
                stream[a] = z;
            }
        } else {
            for &tr in &scratch.thin_runs {
                let a = (tr >> 8) as usize;
                let mut rem = u32::from(tr & 0xFF);
                if j + rem <= skip_end {
                    stream[a] += rem;
                    j += rem;
                    continue;
                }
                if j < skip_end {
                    let take = skip_end - j;
                    stream[a] += take;
                    j = skip_end;
                    rem -= take;
                }
                let mut z = stream[a];
                let mut bend = b_end[a];
                let mut aid = b_aid[a];
                let mut c1 = b_code[a];
                if z >= bend {
                    let mut ci = b_cur[a] + 1;
                    while bands[ci].end() <= z {
                        ci += 1;
                    }
                    b_cur[a] = ci;
                    let b = bands[ci];
                    bend = b.end();
                    c1 = b.code();
                    aid = code_to_aid[c1 as usize];
                    b_end[a] = bend;
                    b_aid[a] = aid;
                    b_code[a] = c1;
                }
                while rem > 0 {
                    let span = rem.min(bend - z).min(bp_end - j);
                    if aid != u16::MAX {
                        let fused = if aid != 0xFFFE && bp_bid != 0xFFFE {
                            ab_fused[(aid + bp_bid) as usize]
                        } else {
                            v6_fused_ht.get(c1, bp.code)
                        };
                        if fused != 0 {
                            let zp0 = (bp.z_start + (j - bp.dst)) as usize;
                            record_elim_span_v6(
                                j,
                                span,
                                mark,
                                zp0,
                                fused,
                                kept_bits,
                                q_ranks,
                                elim_v,
                                elim_spans32,
                            );
                        }
                    }
                    j += span;
                    z += span;
                    rem -= span;
                    if z == bend {
                        let ci = b_cur[a] + 1;
                        b_cur[a] = ci;
                        if ci < nb {
                            let b = bands[ci];
                            bend = b.end();
                            c1 = b.code();
                            aid = code_to_aid[c1 as usize];
                            b_end[a] = bend;
                            b_aid[a] = aid;
                            b_code[a] = c1;
                        }
                    }
                    if j == bp_end {
                        di += 1;
                        skip_end = j;
                        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
                            skip_end = bands_by_dst[di].end_dst;
                            di += 1;
                        }
                        if di < nb {
                            bp = bands_by_dst[di];
                            bp_end = bp.end_dst;
                            bp_bid = code_to_bid[bp.code as usize];
                        }
                        if rem > 0 && j < skip_end {
                            let take = rem.min(skip_end - j);
                            z += take;
                            j += take;
                            rem -= take;
                            if rem > 0 && z >= bend {
                                let mut ci = b_cur[a] + 1;
                                while bands[ci].end() <= z {
                                    ci += 1;
                                }
                                b_cur[a] = ci;
                                let b = bands[ci];
                                bend = b.end();
                                c1 = b.code();
                                aid = code_to_aid[c1 as usize];
                                b_end[a] = bend;
                                b_aid[a] = aid;
                                b_code[a] = c1;
                            }
                        }
                    }
                }
                stream[a] = z;
            }
        }
        debug_assert_eq!(j, m);
    }

    if !flat_ab {
        scratch.v6_fused_ht.clear();
    }

    let elim_total = scratch.elim_v.len() as u32;
    let fail_exact = elim_total == 0
        || (cfg.min_cut_frac > 0.0 && (elim_total as f64) < cfg.min_cut_frac * (m as f64))
        || (min_mean_reuse > 0
            && u64::from(elim_total) < u64::from(min_mean_reuse) * u64::from(fused_minted));

    if fail_exact {
        core.inline16.truncate(orig_dict_len);
        core.lens.truncate(orig_dict_len);
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            scratch.wire_role[ci] = 0;
            scratch.code_to_aid[ci] = u16::MAX;
            scratch.code_to_bid[ci] = u16::MAX;
        }
        tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;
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
                sampled_rows,
                true,
                n,
            );
            bm.peak_scratch_bytes = scratch.peak_bytes_v6(
                core,
                m as usize,
                k_bytes,
                orig_dict_len,
                full_short,
                false,
                false,
                !flat_ab,
                false,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Sentinel slot for branchless Role 1 lookup
    scratch.elim_v.push(0);
    let need_elim = elim_total as usize + 1;

    let m_final = if cfg.compact { m - elim_total } else { m };
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    let inline_ok = cfg.compact && !wide;

    // Build compact single-load packed rank table directly from kept_bits
    #[cfg(target_feature = "popcnt")]
    {
        let n32 = nwords * 2;
        if scratch.rank_tbl64.len() < n32 {
            scratch.rank_tbl64.resize(n32, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let kw = scratch.kept_bits[w];
            let lo = kw as u32;
            scratch.rank_tbl64[2 * w] = (u64::from(acc) << 32) | u64::from(lo);
            acc += lo.count_ones();
            let hi = (kw >> 32) as u32;
            scratch.rank_tbl64[2 * w + 1] = (u64::from(acc) << 32) | u64::from(hi);
            acc += hi.count_ones();
        }
        debug_assert_eq!(acc, m - elim_total);
    }
    #[cfg(not(target_feature = "popcnt"))]
    {
        let n8 = nwords * 8;
        if scratch.rank_tbl32.len() < n8 {
            scratch.rank_tbl32.resize(n8, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let mut kw = scratch.kept_bits[w];
            let base = w * 8;
            for s in 0..8 {
                let b = (kw & 0xFF) as u32;
                scratch.rank_tbl32[base + s] = (acc << 8) | b;
                acc += u32::from(POP8[b as usize]);
                kw >>= 8;
            }
        }
        debug_assert_eq!(acc, m - elim_total);
    }

    #[cfg(target_feature = "popcnt")]
    let rank_tbl = &scratch.rank_tbl64[..nwords * 2];
    #[cfg(not(target_feature = "popcnt"))]
    let rank_tbl = &scratch.rank_tbl32[..nwords * 8];

    // Pre-pack elim_v in-place as elim_packed[ei] = (fc << bits) | rank1(v)
    if inline_ok {
        let mut ei = 0usize;
        for &sp_fc in &scratch.elim_spans32 {
            let sp = (sp_fc >> 24) as usize;
            let pack_fc = (sp_fc & 0x00FF_FFFF) << bits;
            for slot in &mut scratch.elim_v[ei..ei + sp] {
                *slot = pack_fc | rank1_v5(rank_tbl, *slot);
            }
            ei += sp;
        }
        debug_assert_eq!(ei, elim_total as usize);
    } else {
        scratch.elim_code.clear();
        scratch.elim_code.reserve(elim_total as usize);
        for &sp_fc in &scratch.elim_spans32 {
            let sp = (sp_fc >> 24) as usize;
            let fc = sp_fc & 0x00FF_FFFF;
            scratch.elim_code.resize(scratch.elim_code.len() + sp, fc);
        }
        debug_assert_eq!(scratch.elim_code.len(), elim_total as usize);
    }

    let mark_final = if cfg.compact {
        rank1_v5(rank_tbl, mark)
    } else {
        mark
    };
    tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;

    // Phase 3b: DstBand-order bipartite wiring over packed rank_tbl + elim_packed + sparse-chunk Role 2
    let tw0 = Instant::now();
    let need_edges = m_final as usize + 1;
    if core.edges.len() < need_edges {
        core.edges.resize(need_edges, 0);
    }
    core.extra.clear();
    if wide {
        core.extra.resize(m_final as usize, 0);
    }

    let kept_bits = &scratch.kept_bits[..nwords];
    let elim_packed = &scratch.elim_v[..need_elim];
    let q_ranks = &core.q_ranks;
    let wire_role = &scratch.wire_role;

    if inline_ok {
        let mut ru = 0usize;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let pack_c1 = bp.code << bits;
            match wire_role[bp.code as usize] {
                0 => {
                    let out_e = &mut core.edges[ru..ru + span];
                    for t in 0..span {
                        out_e[t] = pack_c1 | rank1_v5(rank_tbl, qs[t]);
                    }
                    ru += span;
                }
                1 => {
                    let out_e = &mut core.edges[ru..ru + span];
                    for t in 0..span {
                        let jt = qs[t];
                        let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                        out_e[t] = if kept {
                            pack_c1 | rj
                        } else {
                            elim_packed[(jt - rj) as usize]
                        };
                    }
                    ru += span;
                }
                _ => {
                    let mut u = bp.dst;
                    let end_u = bp.end_dst;
                    let mut t = 0usize;
                    while u < end_u {
                        let w = (u >> 6) as usize;
                        let bit = u & 63;
                        let chunk = (64 - bit).min(end_u - u) as usize;
                        let mask = if chunk == 64 {
                            !0u64
                        } else {
                            (1u64 << chunk) - 1
                        };
                        let mut kb = (kept_bits[w] >> bit) & mask;
                        if kb == 0 {
                            // entire chunk eliminated
                        } else if kb == mask {
                            let out_e = &mut core.edges[ru..ru + chunk];
                            let qs_chunk = &qs[t..t + chunk];
                            for k in 0..chunk {
                                out_e[k] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                            }
                            ru += chunk;
                        } else {
                            let qs_chunk = &qs[t..t + chunk];
                            while kb != 0 {
                                let k = kb.trailing_zeros() as usize;
                                kb &= kb - 1;
                                core.edges[ru] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                                ru += 1;
                            }
                        }
                        u += chunk as u32;
                        t += chunk;
                    }
                }
            }
        }
        debug_assert_eq!(ru, m_final as usize);
    } else if cfg.compact {
        let elim_code = &scratch.elim_code;
        let mut ru = 0usize;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let c1 = bp.code;
            let pack_c1 = if wide { 0 } else { c1 << bits };
            let u0 = bp.dst;
            for t in 0..span {
                if !is_kept(kept_bits, u0 + t as u32) {
                    continue;
                }
                let jt = qs[t];
                let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                if kept {
                    core.edges[ru] = if wide { rj } else { pack_c1 | rj };
                    if wide {
                        core.extra[ru] = c1;
                    }
                } else {
                    let ei = (jt - rj) as usize;
                    let rv = rank1_v5(rank_tbl, elim_packed[ei]);
                    let fc = elim_code[ei];
                    core.edges[ru] = if wide { rv } else { (fc << bits) | rv };
                    if wide {
                        core.extra[ru] = fc;
                    }
                }
                ru += 1;
            }
        }
        debug_assert_eq!(ru, m_final as usize);
    } else {
        let elim_code = &scratch.elim_code;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let c1 = bp.code;
            let pack_c1 = if wide { 0 } else { c1 << bits };
            let u0 = bp.dst;
            for t in 0..span {
                let ut = u0 + t as u32;
                if !is_kept(kept_bits, ut) {
                    continue;
                }
                let jt = qs[t];
                let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                if kept {
                    core.edges[ut as usize] = if wide { jt } else { pack_c1 | jt };
                    if wide {
                        core.extra[ut as usize] = c1;
                    }
                } else {
                    let ei = (jt - rj) as usize;
                    let v = elim_packed[ei];
                    let fc = elim_code[ei];
                    core.edges[ut as usize] = if wide { v } else { (fc << bits) | v };
                    if wide {
                        core.extra[ut as usize] = fc;
                    }
                }
            }
        }
    }

    for &c in &scratch.touched_codes {
        let ci = c as usize;
        scratch.wire_role[ci] = 0;
        scratch.code_to_aid[ci] = u16::MAX;
        scratch.code_to_bid[ci] = u16::MAX;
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
            sampled_rows,
            false,
            n,
        );
        bm.fused_codes_minted = u64::from(fused_minted);
        bm.peak_scratch_bytes = scratch.peak_bytes_v6(
            core,
            m as usize,
            k_bytes,
            orig_dict_len,
            full_short,
            false,
            false,
            !flat_ab,
            !inline_ok,
        );
        Some(bm)
    } else {
        None
    };

    (tm, met)
}

#[derive(Clone, Copy, Default, Debug)]
pub struct RankProfile {
    pub kept_init_ns: u64,
    pub elim_walk_ns: u64,
    pub rank_tbl_ns: u64,
    pub elim_pack_ns: u64,
    pub wire_r0_ns: u64,
    pub wire_r1_ns: u64,
    pub wire_r2_ns: u64,
    pub m_total: u64,
    pub thin_runs_total: u64,
    pub thin_runs_skip: u64,
    pub inner_iters: u64,
    pub band_advances: u64,
    pub elim_spans: u64,
    pub elim_total: u64,
    pub bands_r0: u64,
    pub bands_r1: u64,
    pub bands_r2: u64,
    pub rows_r0: u64,
    pub rows_r1: u64,
    pub rows_r2: u64,
    pub flat_ab_blocks: u64,
    pub hybrid_ab_blocks: u64,
    pub elim_v_reallocs: u64,
}

impl RankProfile {
    pub fn add(&mut self, o: RankProfile) {
        self.kept_init_ns += o.kept_init_ns;
        self.elim_walk_ns += o.elim_walk_ns;
        self.rank_tbl_ns += o.rank_tbl_ns;
        self.elim_pack_ns += o.elim_pack_ns;
        self.wire_r0_ns += o.wire_r0_ns;
        self.wire_r1_ns += o.wire_r1_ns;
        self.wire_r2_ns += o.wire_r2_ns;
        self.m_total += o.m_total;
        self.thin_runs_total += o.thin_runs_total;
        self.thin_runs_skip += o.thin_runs_skip;
        self.inner_iters += o.inner_iters;
        self.band_advances += o.band_advances;
        self.elim_spans += o.elim_spans;
        self.elim_total += o.elim_total;
        self.bands_r0 += o.bands_r0;
        self.bands_r1 += o.bands_r1;
        self.bands_r2 += o.bands_r2;
        self.rows_r0 += o.rows_r0;
        self.rows_r1 += o.rows_r1;
        self.rows_r2 += o.rows_r2;
        self.flat_ab_blocks += o.flat_ab_blocks;
        self.hybrid_ab_blocks += o.hybrid_ab_blocks;
        self.elim_v_reallocs += o.elim_v_reallocs;
    }
}

/// Separate the sub-phase costs of v6's `rank_build_ns` and `wire_ns` on dev-split blocks.
#[allow(clippy::too_many_arguments)]
pub fn profile_v6_rank_dev(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
    sample_stride: u32,
    out: &mut Vec<u8>,
) -> RankProfile {
    let mut prof = RankProfile::default();
    let (_a6a_ns, _a6b_ns, f, heads, cursors) =
        core.run_a6a_a6b_outq_thin(&mut scratch.thin_runs, records, n as u32, p, limit, out);
    let m = f.m;
    let mark = f.mark;
    let orig_dict_len = core.lens.len();
    if m <= 2 || m >= (1 << 24) || (cfg.min_cut_frac > 0.0 && u64::from(m) * 32 < n as u64) {
        return prof;
    }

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
    let stride_u16 = stride as u16;
    let full_short = cfg.mode == DigramMode::FullShort;

    sort_bands_by_dst_v5(core, scratch, m);
    let nb = core.bands.len();
    let n_bkt = ((m as usize) >> 5) + 1;
    if scratch.dst_dir.len() < n_bkt {
        scratch.dst_dir.resize(n_bkt, 0);
    }
    fill_dst_directory::<5>(&scratch.bands_by_dst, &mut scratch.dst_dir[..n_bkt]);
    core.decode_outq_to_flat_q(m as usize, &heads, &f.thin, out);

    let s_step = if m <= 8192 || sample_stride <= 1 {
        1u32
    } else {
        sample_stride
    };
    let mut sample_total = 0u32;
    let mut z_next = 0u32;
    {
        let q_ranks = &core.q_ranks;
        let bands_by_dst = &scratch.bands_by_dst;
        let dst_dir = &scratch.dst_dir[..n_bkt];
        let dense_counts = &mut scratch.dense_counts;
        let lens = &core.lens;
        let mut prev_dst = u32::MAX;
        let mut prev_end = 0u32;
        let mut prev_code = 0u32;
        if !full_short {
            for &b in &core.bands {
                let z_end = b.end();
                if z_next >= z_end {
                    continue;
                }
                let c1 = b.code();
                if c1 < 256 {
                    let d1_row = u16::from(byte_to_dense[c1 as usize]) * stride_u16;
                    let mut z = z_next;
                    while z < z_end {
                        let j = q_ranks[z as usize];
                        if j != mark {
                            let c2 = if j >= prev_dst && j < prev_end {
                                prev_code
                            } else {
                                let di = find_dst_band::<5>(bands_by_dst, dst_dir, j);
                                let bp = bands_by_dst[di];
                                prev_dst = bp.dst;
                                prev_end = bp.end_dst;
                                prev_code = bp.code;
                                prev_code
                            };
                            if c2 < 256 && c2 != c1 {
                                let d2 = u16::from(byte_to_dense[c2 as usize]);
                                dense_counts[(d1_row + d2) as usize] += 1;
                            }
                        }
                        sample_total += 1;
                        z += s_step;
                    }
                    z_next = z;
                } else {
                    let skipped = (z_end - 1 - z_next) / s_step + 1;
                    sample_total += skipped;
                    z_next += skipped * s_step;
                }
            }
        } else {
            let pair_ht = &mut scratch.v6_sample_ht;
            for &b in &core.bands {
                let z_end = b.end();
                if z_next >= z_end {
                    continue;
                }
                let c1 = b.code();
                let l1 = lens[c1 as usize];
                if l1 != LONG && usize::from(l1) < INLINE {
                    let d1_row = if c1 < 256 {
                        u16::from(byte_to_dense[c1 as usize]) * stride_u16
                    } else {
                        u16::MAX
                    };
                    let mut z = z_next;
                    while z < z_end {
                        let j = q_ranks[z as usize];
                        if j != mark {
                            let c2 = if j >= prev_dst && j < prev_end {
                                prev_code
                            } else {
                                let di = find_dst_band::<5>(bands_by_dst, dst_dir, j);
                                let bp = bands_by_dst[di];
                                prev_dst = bp.dst;
                                prev_end = bp.end_dst;
                                prev_code = bp.code;
                                prev_code
                            };
                            if c2 != c1 {
                                if d1_row != u16::MAX && c2 < 256 {
                                    let d2 = u16::from(byte_to_dense[c2 as usize]);
                                    dense_counts[(d1_row + d2) as usize] += 1;
                                } else {
                                    let l2 = lens[c2 as usize];
                                    if l2 != LONG && usize::from(l1) + usize::from(l2) <= INLINE {
                                        pair_ht.add_count(c1, c2, 1);
                                    }
                                }
                            }
                        }
                        sample_total += 1;
                        z += s_step;
                    }
                    z_next = z;
                } else {
                    let skipped = (z_end - 1 - z_next) / s_step + 1;
                    sample_total += skipped;
                    z_next += skipped * s_step;
                }
            }
        }
    }
    scratch.digrams.clear();
    let table_len = stride * stride;
    for idx in 0..table_len {
        let w = scratch.dense_counts[idx];
        if w != 0 {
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
    }
    if full_short {
        for &slot in &scratch.v6_sample_ht.touched {
            let w = scratch.v6_sample_ht.vals[slot];
            if w >= 2 {
                let k = scratch.v6_sample_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
            }
        }
        scratch.v6_sample_ht.clear();
    }
    let (sample_elim, cut_pairs) = solve_max_directed_cut_with_pairs(orig_dict_len, scratch);
    let fail_pre_gate = sample_elim == 0
        || (cfg.min_cut_frac > 0.0
            && (sample_elim as f64) < cfg.min_cut_frac * 0.85 * (sample_total as f64))
        || (min_mean_reuse > 0
            && s_step == 1
            && u64::from(sample_elim) < u64::from(min_mean_reuse) * u64::from(cut_pairs));
    if fail_pre_gate {
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
        }
        return prof;
    }

    if scratch.wire_role.len() < orig_dict_len {
        scratch.wire_role.resize(orig_dict_len, 0);
    }
    if scratch.code_to_aid.len() < orig_dict_len {
        scratch.code_to_aid.resize(orig_dict_len, u16::MAX);
    }
    if scratch.code_to_bid.len() < orig_dict_len {
        scratch.code_to_bid.resize(orig_dict_len, u16::MAX);
    }
    scratch.v6_minted.clear();
    let mut num_a = 0usize;
    let mut num_b = 0usize;
    let mut fused_minted = 0u32;
    for i in 0..scratch.digrams.len() {
        let (c1, c2, _w) = scratch.digrams[i];
        let u = scratch.code_to_local[c1 as usize] as usize;
        let v = scratch.code_to_local[c2 as usize] as usize;
        if scratch.side[u] == 0 && scratch.side[v] == 1 {
            let l1 = usize::from(core.lens[c1 as usize]);
            let l2 = usize::from(core.lens[c2 as usize]);
            let new_len = l1 + l2;
            let mut slot = [0u8; INLINE];
            slot[..l1].copy_from_slice(&core.inline16[c1 as usize][..l1]);
            slot[l1..new_len].copy_from_slice(&core.inline16[c2 as usize][..l2]);
            let new_code = core.lens.len() as u32;
            core.inline16.push(slot);
            core.lens.push(new_len as u8);
            fused_minted += 1;
            scratch.wire_role[c1 as usize] = 1;
            scratch.wire_role[c2 as usize] = 2;
            if scratch.code_to_aid[c1 as usize] == u16::MAX {
                scratch.code_to_aid[c1 as usize] = num_a as u16;
                num_a += 1;
            }
            if scratch.code_to_bid[c2 as usize] == u16::MAX {
                scratch.code_to_bid[c2 as usize] = num_b as u16;
                num_b += 1;
            }
            scratch.v6_minted.push((c1, c2, new_code));
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }
    let flat_ab = (num_a + 1).saturating_mul(num_b) <= 16_384;
    if flat_ab {
        prof.flat_ab_blocks += 1;
    } else {
        prof.hybrid_ab_blocks += 1;
    }
    let sentinel_row = if flat_ab {
        (num_a * num_b) as u16
    } else {
        u16::MAX
    };
    if flat_ab {
        let ab_len = (num_a + 1) * num_b;
        scratch.ab_fused.resize(ab_len, 0);
        scratch.ab_fused[..ab_len].fill(0);
        let nb_u16 = num_b as u16;
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            let aid = scratch.code_to_aid[ci];
            if aid != u16::MAX {
                scratch.code_to_aid[ci] = aid * nb_u16;
            }
        }
        for &(c1, c2, fc) in &scratch.v6_minted {
            let idx = usize::from(scratch.code_to_aid[c1 as usize])
                + usize::from(scratch.code_to_bid[c2 as usize]);
            scratch.ab_fused[idx] = fc;
        }
    } else {
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            scratch.code_to_aid[ci] = u16::MAX;
            scratch.code_to_bid[ci] = u16::MAX;
        }
        let mut num_a_lit = 0usize;
        let mut num_b_lit = 0usize;
        for &(c1, c2, _) in &scratch.v6_minted {
            if c1 < 256 {
                if scratch.code_to_aid[c1 as usize] == u16::MAX {
                    scratch.code_to_aid[c1 as usize] = num_a_lit as u16;
                    num_a_lit += 1;
                }
            } else {
                scratch.code_to_aid[c1 as usize] = 0xFFFE;
            }
            if c2 < 256 {
                if scratch.code_to_bid[c2 as usize] == u16::MAX {
                    scratch.code_to_bid[c2 as usize] = num_b_lit as u16;
                    num_b_lit += 1;
                }
            } else {
                scratch.code_to_bid[c2 as usize] = 0xFFFE;
            }
        }
        let ab_len = num_a_lit * num_b_lit;
        scratch.ab_fused.resize(ab_len, 0);
        scratch.ab_fused[..ab_len].fill(0);
        let nb_lit_u16 = num_b_lit as u16;
        for &c in &scratch.touched_codes {
            if c < 256 {
                let ci = c as usize;
                let aid = scratch.code_to_aid[ci];
                if aid < 0xFFFE {
                    scratch.code_to_aid[ci] = aid * nb_lit_u16;
                }
            }
        }
        for &(c1, c2, fc) in &scratch.v6_minted {
            if c1 < 256 && c2 < 256 {
                let idx = usize::from(scratch.code_to_aid[c1 as usize])
                    + usize::from(scratch.code_to_bid[c2 as usize]);
                scratch.ab_fused[idx] = fc;
            } else {
                scratch.v6_fused_ht.add_count(c1, c2, fc);
            }
        }
    }

    // Sub-phase 1: kept_bits init + elim_v reserve + cursor init
    let t0 = Instant::now();
    let nwords = ((m as usize) + 63) >> 6;
    if scratch.kept_bits.len() < nwords {
        scratch.kept_bits.resize(nwords, !0u64);
    }
    scratch.kept_bits[..nwords].fill(!0u64);
    if (m & 63) != 0 {
        scratch.kept_bits[nwords - 1] = (1u64 << (m & 63)) - 1;
    }
    let est_elim = ((u64::from(sample_elim) * u64::from(s_step)) as usize).min(m as usize);
    let cap_before = scratch.elim_v.capacity();
    scratch.elim_v.clear();
    let need_cap = est_elim + est_elim / 4 + 64;
    if scratch.elim_v.capacity() < need_cap {
        scratch.elim_v.reserve(need_cap - scratch.elim_v.capacity());
    }
    if scratch.elim_v.capacity() > cap_before {
        prof.elim_v_reallocs += 1;
    }
    scratch.elim_spans32.clear();
    let q_starts = starts(f.thin);
    let mut stream = q_starts;
    let mut b_cur = cursors;
    let mut b_end = [0u32; 256];
    let mut b_aid = [sentinel_row; 256];
    let mut b_code = [0u32; 256];
    for a in 0..256 {
        if f.thin[a] > 0 {
            let b = core.bands[cursors[a]];
            b_end[a] = b.end();
            let c1 = b.code();
            let raw = scratch.code_to_aid[c1 as usize];
            b_aid[a] = if flat_ab && raw == u16::MAX {
                sentinel_row
            } else {
                raw
            };
            if !flat_ab {
                b_code[a] = c1;
            }
        }
    }
    prof.kept_init_ns = t0.elapsed().as_nanos() as u64;

    // Sub-phase 2: L-order thin_runs elimination walk
    let t1 = Instant::now();
    prof.m_total = u64::from(m);
    prof.thin_runs_total = scratch.thin_runs.len() as u64;
    {
        let bands = &core.bands;
        let bands_by_dst = &scratch.bands_by_dst;
        let wire_role = &scratch.wire_role;
        let code_to_aid = &scratch.code_to_aid;
        let code_to_bid = &scratch.code_to_bid;
        let ab_fused = &scratch.ab_fused;
        let v6_fused_ht = &scratch.v6_fused_ht;
        let kept_bits = &mut scratch.kept_bits[..nwords];
        let elim_v = &mut scratch.elim_v;
        let elim_spans32 = &mut scratch.elim_spans32;
        let q_ranks = &core.q_ranks;

        let mut j = 0u32;
        let mut di = 0usize;
        let mut skip_end = 0u32;
        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
            skip_end = bands_by_dst[di].end_dst;
            di += 1;
        }
        let mut bp = if di < nb {
            bands_by_dst[di]
        } else {
            DstBand::default()
        };
        let mut bp_end = bp.end_dst;
        let mut bp_bid = if di < nb {
            code_to_bid[bp.code as usize]
        } else {
            u16::MAX
        };

        if flat_ab {
            for &tr in &scratch.thin_runs {
                let a = (tr >> 8) as usize;
                let mut rem = u32::from(tr & 0xFF);
                if j + rem <= skip_end {
                    stream[a] += rem;
                    j += rem;
                    prof.thin_runs_skip += 1;
                    continue;
                }
                if j < skip_end {
                    let take = skip_end - j;
                    stream[a] += take;
                    j = skip_end;
                    rem -= take;
                }
                let mut z = stream[a];
                let mut bend = b_end[a];
                let mut aid = b_aid[a];
                if z >= bend {
                    let mut ci = b_cur[a] + 1;
                    while bands[ci].end() <= z {
                        ci += 1;
                        prof.band_advances += 1;
                    }
                    b_cur[a] = ci;
                    prof.band_advances += 1;
                    let b = bands[ci];
                    bend = b.end();
                    let raw = code_to_aid[b.code() as usize];
                    aid = if raw == u16::MAX { sentinel_row } else { raw };
                    b_end[a] = bend;
                    b_aid[a] = aid;
                }
                while rem > 0 {
                    prof.inner_iters += 1;
                    let span = rem.min(bend - z).min(bp_end - j);
                    let fused = ab_fused[(aid + bp_bid) as usize];
                    if fused != 0 {
                        let zp0 = (bp.z_start + (j - bp.dst)) as usize;
                        record_elim_span_v6(
                            j,
                            span,
                            mark,
                            zp0,
                            fused,
                            kept_bits,
                            q_ranks,
                            elim_v,
                            elim_spans32,
                        );
                    }
                    j += span;
                    z += span;
                    rem -= span;
                    if z == bend {
                        let ci = b_cur[a] + 1;
                        b_cur[a] = ci;
                        prof.band_advances += 1;
                        if ci < nb {
                            let b = bands[ci];
                            bend = b.end();
                            let raw = code_to_aid[b.code() as usize];
                            aid = if raw == u16::MAX { sentinel_row } else { raw };
                            b_end[a] = bend;
                            b_aid[a] = aid;
                        }
                    }
                    if j == bp_end {
                        di += 1;
                        skip_end = j;
                        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
                            skip_end = bands_by_dst[di].end_dst;
                            di += 1;
                        }
                        if di < nb {
                            bp = bands_by_dst[di];
                            bp_end = bp.end_dst;
                            bp_bid = code_to_bid[bp.code as usize];
                        }
                        if rem > 0 && j < skip_end {
                            let take = rem.min(skip_end - j);
                            z += take;
                            j += take;
                            rem -= take;
                            if rem > 0 && z >= bend {
                                let mut ci = b_cur[a] + 1;
                                while bands[ci].end() <= z {
                                    ci += 1;
                                    prof.band_advances += 1;
                                }
                                b_cur[a] = ci;
                                prof.band_advances += 1;
                                let b = bands[ci];
                                bend = b.end();
                                let raw = code_to_aid[b.code() as usize];
                                aid = if raw == u16::MAX { sentinel_row } else { raw };
                                b_end[a] = bend;
                                b_aid[a] = aid;
                            }
                        }
                    }
                }
                stream[a] = z;
            }
        } else {
            for &tr in &scratch.thin_runs {
                let a = (tr >> 8) as usize;
                let mut rem = u32::from(tr & 0xFF);
                if j + rem <= skip_end {
                    stream[a] += rem;
                    j += rem;
                    prof.thin_runs_skip += 1;
                    continue;
                }
                if j < skip_end {
                    let take = skip_end - j;
                    stream[a] += take;
                    j = skip_end;
                    rem -= take;
                }
                let mut z = stream[a];
                let mut bend = b_end[a];
                let mut aid = b_aid[a];
                let mut c1 = b_code[a];
                if z >= bend {
                    let mut ci = b_cur[a] + 1;
                    while bands[ci].end() <= z {
                        ci += 1;
                        prof.band_advances += 1;
                    }
                    b_cur[a] = ci;
                    prof.band_advances += 1;
                    let b = bands[ci];
                    bend = b.end();
                    c1 = b.code();
                    aid = code_to_aid[c1 as usize];
                    b_end[a] = bend;
                    b_aid[a] = aid;
                    b_code[a] = c1;
                }
                while rem > 0 {
                    prof.inner_iters += 1;
                    let span = rem.min(bend - z).min(bp_end - j);
                    if aid != u16::MAX {
                        let fused = if aid != 0xFFFE && bp_bid != 0xFFFE {
                            ab_fused[(aid + bp_bid) as usize]
                        } else {
                            v6_fused_ht.get(c1, bp.code)
                        };
                        if fused != 0 {
                            let zp0 = (bp.z_start + (j - bp.dst)) as usize;
                            record_elim_span_v6(
                                j,
                                span,
                                mark,
                                zp0,
                                fused,
                                kept_bits,
                                q_ranks,
                                elim_v,
                                elim_spans32,
                            );
                        }
                    }
                    j += span;
                    z += span;
                    rem -= span;
                    if z == bend {
                        let ci = b_cur[a] + 1;
                        b_cur[a] = ci;
                        prof.band_advances += 1;
                        if ci < nb {
                            let b = bands[ci];
                            bend = b.end();
                            c1 = b.code();
                            aid = code_to_aid[c1 as usize];
                            b_end[a] = bend;
                            b_aid[a] = aid;
                            b_code[a] = c1;
                        }
                    }
                    if j == bp_end {
                        di += 1;
                        skip_end = j;
                        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
                            skip_end = bands_by_dst[di].end_dst;
                            di += 1;
                        }
                        if di < nb {
                            bp = bands_by_dst[di];
                            bp_end = bp.end_dst;
                            bp_bid = code_to_bid[bp.code as usize];
                        }
                        if rem > 0 && j < skip_end {
                            let take = rem.min(skip_end - j);
                            z += take;
                            j += take;
                            rem -= take;
                            if rem > 0 && z >= bend {
                                let mut ci = b_cur[a] + 1;
                                while bands[ci].end() <= z {
                                    ci += 1;
                                    prof.band_advances += 1;
                                }
                                b_cur[a] = ci;
                                prof.band_advances += 1;
                                let b = bands[ci];
                                bend = b.end();
                                c1 = b.code();
                                aid = code_to_aid[c1 as usize];
                                b_end[a] = bend;
                                b_aid[a] = aid;
                                b_code[a] = c1;
                            }
                        }
                    }
                }
                stream[a] = z;
            }
        }
    }
    if !flat_ab {
        scratch.v6_fused_ht.clear();
    }
    prof.elim_walk_ns = t1.elapsed().as_nanos() as u64;
    let elim_total = scratch.elim_v.len() as u32;
    prof.elim_total = u64::from(elim_total);
    prof.elim_spans = scratch.elim_spans32.len() as u64;

    let fail_exact = elim_total == 0
        || (cfg.min_cut_frac > 0.0 && (elim_total as f64) < cfg.min_cut_frac * (m as f64))
        || (min_mean_reuse > 0
            && u64::from(elim_total) < u64::from(min_mean_reuse) * u64::from(fused_minted));
    if fail_exact {
        core.inline16.truncate(orig_dict_len);
        core.lens.truncate(orig_dict_len);
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            scratch.wire_role[ci] = 0;
            scratch.code_to_aid[ci] = u16::MAX;
            scratch.code_to_bid[ci] = u16::MAX;
        }
        return prof;
    }

    scratch.elim_v.push(0);
    let need_elim = elim_total as usize + 1;
    let m_final = if cfg.compact { m - elim_total } else { m };
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    let inline_ok = cfg.compact && !wide;

    // Sub-phase 3: rank_tbl build
    let t2 = Instant::now();
    #[cfg(target_feature = "popcnt")]
    {
        let n32 = nwords * 2;
        if scratch.rank_tbl64.len() < n32 {
            scratch.rank_tbl64.resize(n32, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let kw = scratch.kept_bits[w];
            let lo = kw as u32;
            scratch.rank_tbl64[2 * w] = (u64::from(acc) << 32) | u64::from(lo);
            acc += lo.count_ones();
            let hi = (kw >> 32) as u32;
            scratch.rank_tbl64[2 * w + 1] = (u64::from(acc) << 32) | u64::from(hi);
            acc += hi.count_ones();
        }
    }
    #[cfg(not(target_feature = "popcnt"))]
    {
        let n8 = nwords * 8;
        if scratch.rank_tbl32.len() < n8 {
            scratch.rank_tbl32.resize(n8, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let mut kw = scratch.kept_bits[w];
            let base = w * 8;
            for s in 0..8 {
                let b = (kw & 0xFF) as u32;
                scratch.rank_tbl32[base + s] = (acc << 8) | b;
                acc += u32::from(POP8[b as usize]);
                kw >>= 8;
            }
        }
    }
    prof.rank_tbl_ns = t2.elapsed().as_nanos() as u64;

    #[cfg(target_feature = "popcnt")]
    let rank_tbl = &scratch.rank_tbl64[..nwords * 2];
    #[cfg(not(target_feature = "popcnt"))]
    let rank_tbl = &scratch.rank_tbl32[..nwords * 8];

    // Sub-phase 4: elim_v in-place packing
    let t3 = Instant::now();
    if inline_ok {
        let mut ei = 0usize;
        for &sp_fc in &scratch.elim_spans32 {
            let sp = (sp_fc >> 24) as usize;
            let pack_fc = (sp_fc & 0x00FF_FFFF) << bits;
            for slot in &mut scratch.elim_v[ei..ei + sp] {
                *slot = pack_fc | rank1_v5(rank_tbl, *slot);
            }
            ei += sp;
        }
    }
    prof.elim_pack_ns = t3.elapsed().as_nanos() as u64;

    // Sub-phase 5: wire by role
    let need_edges = m_final as usize + 1;
    if core.edges.len() < need_edges {
        core.edges.resize(need_edges, 0);
    }
    let kept_bits = &scratch.kept_bits[..nwords];
    let elim_packed = &scratch.elim_v[..need_elim];
    let q_ranks = &core.q_ranks;
    let wire_role = &scratch.wire_role;
    if inline_ok {
        let mut ru = 0usize;
        for &bp in &scratch.bands_by_dst {
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let pack_c1 = bp.code << bits;
            let tw = Instant::now();
            match wire_role[bp.code as usize] {
                0 => {
                    prof.bands_r0 += 1;
                    prof.rows_r0 += span as u64;
                    let out_e = &mut core.edges[ru..ru + span];
                    for t in 0..span {
                        out_e[t] = pack_c1 | rank1_v5(rank_tbl, qs[t]);
                    }
                    ru += span;
                    prof.wire_r0_ns += tw.elapsed().as_nanos() as u64;
                }
                1 => {
                    prof.bands_r1 += 1;
                    prof.rows_r1 += span as u64;
                    let out_e = &mut core.edges[ru..ru + span];
                    for t in 0..span {
                        let jt = qs[t];
                        let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                        out_e[t] = if kept {
                            pack_c1 | rj
                        } else {
                            elim_packed[(jt - rj) as usize]
                        };
                    }
                    ru += span;
                    prof.wire_r1_ns += tw.elapsed().as_nanos() as u64;
                }
                _ => {
                    prof.bands_r2 += 1;
                    prof.rows_r2 += span as u64;
                    let mut u = bp.dst;
                    let end_u = bp.end_dst;
                    let mut t = 0usize;
                    while u < end_u {
                        let w = (u >> 6) as usize;
                        let bit = u & 63;
                        let chunk = (64 - bit).min(end_u - u) as usize;
                        let mask = if chunk == 64 {
                            !0u64
                        } else {
                            (1u64 << chunk) - 1
                        };
                        let mut kb = (kept_bits[w] >> bit) & mask;
                        if kb == 0 {
                        } else if kb == mask {
                            let out_e = &mut core.edges[ru..ru + chunk];
                            let qs_chunk = &qs[t..t + chunk];
                            for k in 0..chunk {
                                out_e[k] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                            }
                            ru += chunk;
                        } else {
                            let qs_chunk = &qs[t..t + chunk];
                            while kb != 0 {
                                let k = kb.trailing_zeros() as usize;
                                kb &= kb - 1;
                                core.edges[ru] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                                ru += 1;
                            }
                        }
                        u += chunk as u32;
                        t += chunk;
                    }
                    prof.wire_r2_ns += tw.elapsed().as_nanos() as u64;
                }
            }
        }
    }
    for &c in &scratch.touched_codes {
        let ci = c as usize;
        scratch.wire_role[ci] = 0;
        scratch.code_to_aid[ci] = u16::MAX;
        scratch.code_to_bid[ci] = u16::MAX;
    }
    prof
}

#[cold]
#[inline(never)]
fn grow_elim_spans32(buf: &mut Vec<u32>) {
    let new_len = (buf.len() * 2).max(256);
    buf.resize(new_len, 0);
}

#[cold]
#[inline(never)]
fn grow_elim_fc16(buf: &mut Vec<u16>, need: usize) {
    let new_len = (buf.len() * 2).max(need + 64).max(256);
    buf.resize(new_len, 0);
}

#[inline(always)]
fn push_elim_span_v8(elim_spans32: &mut Vec<u32>, es_len: &mut usize, span: u32, fused: u32) {
    if *es_len == elim_spans32.len() {
        grow_elim_spans32(elim_spans32);
    }
    elim_spans32[*es_len] = (span << 24) | fused;
    *es_len += 1;
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn record_elim_fc16_general(
    j: u32,
    span: u32,
    mark: u32,
    fused_idx: u16,
    kept_bits: &mut [u64],
    elim_fc16: &mut Vec<u16>,
    ei_len: &mut usize,
) {
    if mark.wrapping_sub(j) >= span {
        clear_range(kept_bits, j, span);
        let sp = span as usize;
        if *ei_len + sp + 16 > elim_fc16.len() {
            grow_elim_fc16(elim_fc16, *ei_len + sp + 16);
        }
        elim_fc16[*ei_len..*ei_len + sp].fill(fused_idx);
        *ei_len += sp;
    } else {
        let prefix_len = mark - j;
        if prefix_len > 0 {
            clear_range(kept_bits, j, prefix_len);
            let sp = prefix_len as usize;
            if *ei_len + sp + 16 > elim_fc16.len() {
                grow_elim_fc16(elim_fc16, *ei_len + sp + 16);
            }
            elim_fc16[*ei_len..*ei_len + sp].fill(fused_idx);
            *ei_len += sp;
        }
        let suffix_start = mark + 1;
        let suffix_len = (j + span) - suffix_start;
        if suffix_len > 0 {
            clear_range(kept_bits, suffix_start, suffix_len);
            let sp = suffix_len as usize;
            if *ei_len + sp + 16 > elim_fc16.len() {
                grow_elim_fc16(elim_fc16, *ei_len + sp + 16);
            }
            elim_fc16[*ei_len..*ei_len + sp].fill(fused_idx);
            *ei_len += sp;
        }
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn record_elim_span_v8_general(
    j: u32,
    span: u32,
    mark: u32,
    fused: u32,
    kept_bits: &mut [u64],
    elim_spans32: &mut Vec<u32>,
    es_len: &mut usize,
    elim_total: &mut u32,
) {
    if mark.wrapping_sub(j) >= span {
        clear_range(kept_bits, j, span);
        push_elim_span_v8(elim_spans32, es_len, span, fused);
        *elim_total += span;
    } else {
        let prefix_len = mark - j;
        if prefix_len > 0 {
            clear_range(kept_bits, j, prefix_len);
            push_elim_span_v8(elim_spans32, es_len, prefix_len, fused);
            *elim_total += prefix_len;
        }
        let suffix_start = mark + 1;
        let suffix_len = (j + span) - suffix_start;
        if suffix_len > 0 {
            clear_range(kept_bits, suffix_start, suffix_len);
            push_elim_span_v8(elim_spans32, es_len, suffix_len, fused);
            *elim_total += suffix_len;
        }
    }
}

/// v8: Zero-`q_ranks`, zero-`elim_v` branchless Phase 3a elimination + 16-bit L1d `ab_fused16`
/// + packed 16-byte `ByteCursor` + fused Pass-1 `Role 2` / `elim_packed` materialisation.
/// Preserves the exact sampled-cut product, rollback and guard semantics of v6 bit-for-bit.
#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v8(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
    sample_stride: u32,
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

    if m <= 2 || m >= (1 << 24) || (cfg.min_cut_frac > 0.0 && u64::from(m) * 32 < n as u64) {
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
            let mut bm = audit_block(core, scratch, m, m, mark, bits, orig_dict_len, 0, true, n);
            bm.peak_scratch_bytes = scratch.peak_bytes_v8(
                core,
                m as usize,
                1,
                orig_dict_len,
                false,
                true,
                true,
                false,
                false,
                0,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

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
    let stride_u16 = stride as u16;
    let full_short = cfg.mode == DigramMode::FullShort;

    // Phase 1: Sort bands by dst + 32-row bucket directory (identical to v6)
    let ts0 = Instant::now();
    sort_bands_by_dst_v5(core, scratch, m);
    let nb = core.bands.len();
    let n_bkt = ((m as usize) >> 5) + 1;
    if scratch.dst_dir.len() < n_bkt {
        scratch.dst_dir.resize(n_bkt, 0);
    }
    fill_dst_directory::<5>(&scratch.bands_by_dst, &mut scratch.dst_dir[..n_bkt]);
    tm.band_sort_ns = ts0.elapsed().as_nanos() as u64;

    // Phase 2: qdec + uniform strided sampled census + max-directed-cut (identical to v6)
    let tc0 = Instant::now();
    core.decode_outq_to_flat_q(m as usize, &heads, &f.thin, out);
    tm.qdec_ns = tc0.elapsed().as_nanos() as u64;

    let s_step = if m <= 8192 || sample_stride <= 1 {
        1u32
    } else {
        sample_stride
    };
    let mut sample_total = 0u32;
    let mut z_next = 0u32;
    let mut sampled_rows = 0u64;

    {
        let q_ranks = &core.q_ranks;
        let bands_by_dst = &scratch.bands_by_dst;
        let dst_dir = &scratch.dst_dir[..n_bkt];
        let dense_counts = &mut scratch.dense_counts;
        let lens = &core.lens;
        let mut prev_dst = u32::MAX;
        let mut prev_end = 0u32;
        let mut prev_code = 0u32;

        if !full_short {
            for &b in &core.bands {
                let z_end = b.end();
                if z_next >= z_end {
                    continue;
                }
                let c1 = b.code();
                if c1 < 256 {
                    let d1_row = u16::from(byte_to_dense[c1 as usize]) * stride_u16;
                    let mut z = z_next;
                    while z < z_end {
                        let j = q_ranks[z as usize];
                        if j != mark {
                            let c2 = if j >= prev_dst && j < prev_end {
                                prev_code
                            } else {
                                let di = find_dst_band::<5>(bands_by_dst, dst_dir, j);
                                let bp = bands_by_dst[di];
                                prev_dst = bp.dst;
                                prev_end = bp.end_dst;
                                prev_code = bp.code;
                                prev_code
                            };
                            if c2 < 256 && c2 != c1 {
                                let d2 = u16::from(byte_to_dense[c2 as usize]);
                                dense_counts[(d1_row + d2) as usize] += 1;
                            }
                        }
                        sample_total += 1;
                        sampled_rows += 1;
                        z += s_step;
                    }
                    z_next = z;
                } else {
                    let skipped = (z_end - 1 - z_next) / s_step + 1;
                    sample_total += skipped;
                    z_next += skipped * s_step;
                }
            }
        } else {
            let pair_ht = &mut scratch.v6_sample_ht;
            for &b in &core.bands {
                let z_end = b.end();
                if z_next >= z_end {
                    continue;
                }
                let c1 = b.code();
                let l1 = lens[c1 as usize];
                if l1 != LONG && usize::from(l1) < INLINE {
                    let d1_row = if c1 < 256 {
                        u16::from(byte_to_dense[c1 as usize]) * stride_u16
                    } else {
                        u16::MAX
                    };
                    let mut z = z_next;
                    while z < z_end {
                        let j = q_ranks[z as usize];
                        if j != mark {
                            let c2 = if j >= prev_dst && j < prev_end {
                                prev_code
                            } else {
                                let di = find_dst_band::<5>(bands_by_dst, dst_dir, j);
                                let bp = bands_by_dst[di];
                                prev_dst = bp.dst;
                                prev_end = bp.end_dst;
                                prev_code = bp.code;
                                prev_code
                            };
                            if c2 != c1 {
                                if d1_row != u16::MAX && c2 < 256 {
                                    let d2 = u16::from(byte_to_dense[c2 as usize]);
                                    dense_counts[(d1_row + d2) as usize] += 1;
                                } else {
                                    let l2 = lens[c2 as usize];
                                    if l2 != LONG && usize::from(l1) + usize::from(l2) <= INLINE {
                                        pair_ht.add_count(c1, c2, 1);
                                    }
                                }
                            }
                        }
                        sample_total += 1;
                        sampled_rows += 1;
                        z += s_step;
                    }
                    z_next = z;
                } else {
                    let skipped = (z_end - 1 - z_next) / s_step + 1;
                    sample_total += skipped;
                    z_next += skipped * s_step;
                }
            }
        }
    }

    scratch.digrams.clear();
    let table_len = stride * stride;
    for idx in 0..table_len {
        let w = scratch.dense_counts[idx];
        if w != 0 {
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
    }
    if full_short {
        for &slot in &scratch.v6_sample_ht.touched {
            let w = scratch.v6_sample_ht.vals[slot];
            if w >= 2 {
                let k = scratch.v6_sample_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
            }
        }
        scratch.v6_sample_ht.clear();
    }

    let (sample_elim, cut_pairs) = solve_max_directed_cut_with_pairs(orig_dict_len, scratch);
    tm.census_cut_ns = tc0.elapsed().as_nanos() as u64;

    let fail_pre_gate = sample_elim == 0
        || (cfg.min_cut_frac > 0.0
            && (sample_elim as f64) < cfg.min_cut_frac * 0.85 * (sample_total as f64))
        || (min_mean_reuse > 0
            && s_step == 1
            && u64::from(sample_elim) < u64::from(min_mean_reuse) * u64::from(cut_pairs));

    if fail_pre_gate {
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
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
                sampled_rows,
                true,
                n,
            );
            bm.peak_scratch_bytes = scratch.peak_bytes_v8(
                core,
                m as usize,
                k_bytes,
                orig_dict_len,
                full_short,
                false,
                true,
                false,
                false,
                0,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 2b: Dictionary materialisation + compact 16-bit L1d |A|×|B| fused lookup table
    let td0 = Instant::now();
    if scratch.wire_role.len() < orig_dict_len {
        scratch.wire_role.resize(orig_dict_len, 0);
    }
    if scratch.code_to_aid.len() < orig_dict_len {
        scratch.code_to_aid.resize(orig_dict_len, u16::MAX);
    }
    if scratch.code_to_bid.len() < orig_dict_len {
        scratch.code_to_bid.resize(orig_dict_len, u16::MAX);
    }

    scratch.v6_minted.clear();
    let mut num_a = 0usize;
    let mut num_b = 0usize;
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

            scratch.wire_role[c1 as usize] = 1;
            scratch.wire_role[c2 as usize] = 2;
            if scratch.code_to_aid[c1 as usize] == u16::MAX {
                scratch.code_to_aid[c1 as usize] = num_a as u16;
                num_a += 1;
            }
            if scratch.code_to_bid[c2 as usize] == u16::MAX {
                scratch.code_to_bid[c2 as usize] = num_b as u16;
                num_b += 1;
            }
            scratch.v6_minted.push((c1, c2, new_code));
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }

    // In flat_ab, (num_a + 1) * num_b <= 16_384, so fused_minted <= 16_384 < u16::MAX always.
    // Store B×A row-major: each B-band's entire lookup row (num_a + 1 entries, trailing 0 sentinel)
    // occupies 2–4 contiguous L1d cache lines.
    let flat_ab = (num_a + 1).saturating_mul(num_b) <= 16_384;
    let row_stride = num_a + 1;
    let sentinel_aid = if flat_ab { num_a as u16 } else { u16::MAX };
    let orig_base = (orig_dict_len as u32).wrapping_sub(1);
    if flat_ab {
        let ab_len = num_b * row_stride;
        scratch.ab_fused16.resize(ab_len, 0);
        scratch.ab_fused16[..ab_len].fill(0);
        let rs_u16 = row_stride as u16;
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            let bid = scratch.code_to_bid[ci];
            if bid != u16::MAX {
                scratch.code_to_bid[ci] = bid * rs_u16;
            }
        }
        for &(c1, c2, fc) in &scratch.v6_minted {
            let idx = usize::from(scratch.code_to_bid[c2 as usize])
                + usize::from(scratch.code_to_aid[c1 as usize]);
            let local_p1 = (fc - orig_dict_len as u32 + 1) as u16;
            scratch.ab_fused16[idx] = local_p1;
        }
    } else {
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            scratch.code_to_aid[ci] = u16::MAX;
            scratch.code_to_bid[ci] = u16::MAX;
        }
        let mut num_a_lit = 0usize;
        let mut num_b_lit = 0usize;
        for &(c1, c2, _) in &scratch.v6_minted {
            if c1 < 256 {
                if scratch.code_to_aid[c1 as usize] == u16::MAX {
                    scratch.code_to_aid[c1 as usize] = num_a_lit as u16;
                    num_a_lit += 1;
                }
            } else {
                scratch.code_to_aid[c1 as usize] = 0xFFFE;
            }
            if c2 < 256 {
                if scratch.code_to_bid[c2 as usize] == u16::MAX {
                    scratch.code_to_bid[c2 as usize] = num_b_lit as u16;
                    num_b_lit += 1;
                }
            } else {
                scratch.code_to_bid[c2 as usize] = 0xFFFE;
            }
        }
        let ab_len = num_a_lit * num_b_lit;
        let use_lit_u16 = fused_minted < u16::MAX as u32;
        if use_lit_u16 {
            scratch.ab_fused16.resize(ab_len, 0);
            scratch.ab_fused16[..ab_len].fill(0);
        } else {
            scratch.ab_fused16.clear();
        }
        let nb_lit_u16 = num_b_lit as u16;
        for &c in &scratch.touched_codes {
            if c < 256 {
                let ci = c as usize;
                let aid = scratch.code_to_aid[ci];
                if aid < 0xFFFE {
                    scratch.code_to_aid[ci] = aid * nb_lit_u16;
                }
            }
        }
        for &(c1, c2, fc) in &scratch.v6_minted {
            if use_lit_u16 && c1 < 256 && c2 < 256 {
                let idx = usize::from(scratch.code_to_aid[c1 as usize])
                    + usize::from(scratch.code_to_bid[c2 as usize]);
                scratch.ab_fused16[idx] = (fc - orig_dict_len as u32 + 1) as u16;
            } else {
                scratch.v6_fused_ht.add_count(c1, c2, fc);
            }
        }
    }
    debug_assert!(core.lens.len() < (1 << 24));
    tm.dict_mat_ns = td0.elapsed().as_nanos() as u64;

    // Phase 3a: Zero-q_ranks, zero-elim_v branchless L-order elimination + rank_tbl build
    let tr0 = Instant::now();
    let nwords = ((m as usize) + 63) >> 6;
    if scratch.kept_bits.len() < nwords + 1 {
        scratch.kept_bits.resize(nwords + 1, !0u64);
    }
    scratch.kept_bits[..nwords].fill(!0u64);
    if (m & 63) != 0 {
        scratch.kept_bits[nwords - 1] = (1u64 << (m & 63)) - 1;
    }
    scratch.kept_bits[nwords] = 0;

    let est_elim = ((u64::from(sample_elim) * u64::from(s_step)) as usize).min(m as usize);
    let mut ei_len = 0usize;
    let mut es_len = 0usize;
    let mut elim_total = 0u32;
    let elim_aux_bytes: usize;

    if flat_ab {
        let init_ei = (est_elim + est_elim / 16 + 64).max(256);
        if scratch.elim_fc16.len() < init_ei {
            scratch.elim_fc16.resize(init_ei, 0);
        }
    } else {
        let init_es = ((est_elim * 3) / 4 + 256).max(256);
        if scratch.elim_spans32.len() < init_es {
            scratch.elim_spans32.resize(init_es, 0);
        }
    }

    let q_starts = starts(f.thin);
    let mut stream = q_starts;
    let mut b_cur = [0u32; 256];
    let mut b_end_aid = [u64::from(sentinel_aid) << 32; 256];
    let mut b_code = [0u32; 256];

    for a in 0..256 {
        if f.thin[a] > 0 {
            let ci = cursors[a];
            b_cur[a] = ci as u32;
            let b = core.bands[ci];
            let c1 = b.code();
            let raw = scratch.code_to_aid[c1 as usize];
            let aid = if flat_ab && raw == u16::MAX {
                sentinel_aid
            } else {
                raw
            };
            b_end_aid[a] = (u64::from(aid) << 32) | u64::from(b.end());
            if !flat_ab {
                b_code[a] = c1;
            }
        }
    }

    {
        let bands = &core.bands;
        let bands_by_dst = &scratch.bands_by_dst;
        let wire_role = &scratch.wire_role;
        let code_to_aid = &scratch.code_to_aid;
        let code_to_bid = &scratch.code_to_bid;
        let ab_fused16 = &scratch.ab_fused16;
        let v6_fused_ht = &scratch.v6_fused_ht;
        let kept_bits = &mut scratch.kept_bits[..nwords + 1];
        let elim_fc16 = &mut scratch.elim_fc16;
        let elim_spans32 = &mut scratch.elim_spans32;

        let mut j = 0u32;
        let mut di = 0usize;
        let mut skip_end = 0u32;
        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
            skip_end = bands_by_dst[di].end_dst;
            di += 1;
        }
        let mut bp = if di < nb {
            bands_by_dst[di]
        } else {
            DstBand::default()
        };
        let mut bp_end = bp.end_dst;
        let mut bp_bid = if di < nb {
            code_to_bid[bp.code as usize]
        } else {
            u16::MAX
        };
        let mut has_mark = di < nb && bp.dst <= mark && mark < bp_end;

        if flat_ab {
            let empty_row: &[u16] = &[];
            let mut bp_row: &[u16] = if di < nb {
                let off = usize::from(bp_bid);
                &ab_fused16[off..off + row_stride]
            } else {
                empty_row
            };
            if di < nb {
                let need = ei_len + (bp_end - bp.dst) as usize + 16;
                if elim_fc16.len() < need {
                    grow_elim_fc16(elim_fc16, need);
                }
            }
            for &tr in &scratch.thin_runs {
                let a = (tr >> 8) as usize;
                let mut rem = u32::from(tr & 0xFF);
                if j + rem <= skip_end {
                    stream[a] += rem;
                    j += rem;
                    continue;
                }
                if j < skip_end {
                    let take = skip_end - j;
                    stream[a] += take;
                    j = skip_end;
                    rem -= take;
                }
                let mut z = stream[a];
                let ea = b_end_aid[a];
                let mut bend = ea as u32;
                let mut aid = (ea >> 32) as usize;
                if !has_mark && rem <= 16 && j + rem < bp_end && z + rem < bend {
                    let fused_idx = bp_row[aid];
                    let is_elim = usize::from(fused_idx != 0);
                    let neg = (is_elim as u64).wrapping_neg();
                    let raw_mask = ((1u64 << rem) - 1) & neg;
                    let lo = j & 63;
                    let w = (j >> 6) as usize;
                    kept_bits[w] &= !(raw_mask << lo);
                    if lo + rem > 64 {
                        kept_bits[w + 1] &= !(raw_mask >> (64 - lo));
                    }
                    elim_fc16[ei_len] = fused_idx;
                    elim_fc16[ei_len + 1] = fused_idx;
                    if rem > 2 && fused_idx != 0 {
                        elim_fc16[ei_len + 2..ei_len + rem as usize].fill(fused_idx);
                    }
                    ei_len += (rem as usize) & is_elim.wrapping_neg();
                    stream[a] = z + rem;
                    j += rem;
                    continue;
                }
                if z >= bend {
                    let mut ci = b_cur[a] as usize + 1;
                    while bands[ci].end() <= z {
                        ci += 1;
                    }
                    b_cur[a] = ci as u32;
                    let b = bands[ci];
                    bend = b.end();
                    let raw = code_to_aid[b.code() as usize];
                    let aid_u16 = if raw == u16::MAX { sentinel_aid } else { raw };
                    aid = usize::from(aid_u16);
                    b_end_aid[a] = (u64::from(aid_u16) << 32) | u64::from(bend);
                }
                while rem > 0 {
                    let span = rem.min(bend - z).min(bp_end - j);
                    let fused_idx = bp_row[aid];
                    if !has_mark && span <= 16 {
                        let is_elim = usize::from(fused_idx != 0);
                        let neg = (is_elim as u64).wrapping_neg();
                        let raw_mask = ((1u64 << span) - 1) & neg;
                        let lo = j & 63;
                        let w = (j >> 6) as usize;
                        kept_bits[w] &= !(raw_mask << lo);
                        if lo + span > 64 {
                            kept_bits[w + 1] &= !(raw_mask >> (64 - lo));
                        }
                        elim_fc16[ei_len] = fused_idx;
                        elim_fc16[ei_len + 1] = fused_idx;
                        if span > 2 && fused_idx != 0 {
                            elim_fc16[ei_len + 2..ei_len + span as usize].fill(fused_idx);
                        }
                        ei_len += (span as usize) & is_elim.wrapping_neg();
                    } else if fused_idx != 0 {
                        record_elim_fc16_general(
                            j,
                            span,
                            mark,
                            fused_idx,
                            kept_bits,
                            elim_fc16,
                            &mut ei_len,
                        );
                    }
                    j += span;
                    z += span;
                    rem -= span;
                    if z == bend {
                        let ci = b_cur[a] as usize + 1;
                        b_cur[a] = ci as u32;
                        if ci < nb {
                            let b = bands[ci];
                            bend = b.end();
                            let raw = code_to_aid[b.code() as usize];
                            let aid_u16 = if raw == u16::MAX { sentinel_aid } else { raw };
                            aid = usize::from(aid_u16);
                            b_end_aid[a] = (u64::from(aid_u16) << 32) | u64::from(bend);
                        }
                    }
                    if j == bp_end {
                        di += 1;
                        skip_end = j;
                        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
                            skip_end = bands_by_dst[di].end_dst;
                            di += 1;
                        }
                        if di < nb {
                            bp = bands_by_dst[di];
                            bp_end = bp.end_dst;
                            let off = usize::from(code_to_bid[bp.code as usize]);
                            bp_row = &ab_fused16[off..off + row_stride];
                            has_mark = bp.dst <= mark && mark < bp_end;
                            let need = ei_len + (bp_end - bp.dst) as usize + 16;
                            if elim_fc16.len() < need {
                                grow_elim_fc16(elim_fc16, need);
                            }
                        } else {
                            bp_row = empty_row;
                            has_mark = false;
                        }
                        if rem > 0 && j < skip_end {
                            let take = rem.min(skip_end - j);
                            z += take;
                            j += take;
                            rem -= take;
                            if rem > 0 && z >= bend {
                                let mut ci = b_cur[a] as usize + 1;
                                while bands[ci].end() <= z {
                                    ci += 1;
                                }
                                b_cur[a] = ci as u32;
                                let b = bands[ci];
                                bend = b.end();
                                let raw = code_to_aid[b.code() as usize];
                                let aid_u16 = if raw == u16::MAX { sentinel_aid } else { raw };
                                aid = usize::from(aid_u16);
                                b_end_aid[a] = (u64::from(aid_u16) << 32) | u64::from(bend);
                            }
                        }
                    }
                }
                stream[a] = z;
            }
            elim_total = ei_len as u32;
            elim_aux_bytes = elim_fc16.len() * 2;
        } else {
            let use_lit_u16 = !ab_fused16.is_empty();
            for &tr in &scratch.thin_runs {
                let a = (tr >> 8) as usize;
                let mut rem = u32::from(tr & 0xFF);
                if j + rem <= skip_end {
                    stream[a] += rem;
                    j += rem;
                    continue;
                }
                if j < skip_end {
                    let take = skip_end - j;
                    stream[a] += take;
                    j = skip_end;
                    rem -= take;
                }
                let mut z = stream[a];
                let ea = b_end_aid[a];
                let mut bend = ea as u32;
                let mut aid = (ea >> 32) as u16;
                let mut c1 = b_code[a];
                if z >= bend {
                    let mut ci = b_cur[a] as usize + 1;
                    while bands[ci].end() <= z {
                        ci += 1;
                    }
                    b_cur[a] = ci as u32;
                    let b = bands[ci];
                    bend = b.end();
                    c1 = b.code();
                    aid = code_to_aid[c1 as usize];
                    b_end_aid[a] = (u64::from(aid) << 32) | u64::from(bend);
                    b_code[a] = c1;
                }
                while rem > 0 {
                    let span = rem.min(bend - z).min(bp_end - j);
                    if aid != u16::MAX {
                        let fused = if use_lit_u16 && aid != 0xFFFE && bp_bid != 0xFFFE {
                            let idx = u32::from(ab_fused16[(aid + bp_bid) as usize]);
                            if idx != 0 {
                                orig_base.wrapping_add(idx)
                            } else {
                                0
                            }
                        } else {
                            v6_fused_ht.get(c1, bp.code)
                        };
                        if fused != 0 {
                            record_elim_span_v8_general(
                                j,
                                span,
                                mark,
                                fused,
                                kept_bits,
                                elim_spans32,
                                &mut es_len,
                                &mut elim_total,
                            );
                        }
                    }
                    j += span;
                    z += span;
                    rem -= span;
                    if z == bend {
                        let ci = b_cur[a] as usize + 1;
                        b_cur[a] = ci as u32;
                        if ci < nb {
                            let b = bands[ci];
                            bend = b.end();
                            c1 = b.code();
                            aid = code_to_aid[c1 as usize];
                            b_end_aid[a] = (u64::from(aid) << 32) | u64::from(bend);
                            b_code[a] = c1;
                        }
                    }
                    if j == bp_end {
                        di += 1;
                        skip_end = j;
                        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
                            skip_end = bands_by_dst[di].end_dst;
                            di += 1;
                        }
                        if di < nb {
                            bp = bands_by_dst[di];
                            bp_end = bp.end_dst;
                            bp_bid = code_to_bid[bp.code as usize];
                        }
                        if rem > 0 && j < skip_end {
                            let take = rem.min(skip_end - j);
                            z += take;
                            j += take;
                            rem -= take;
                            if rem > 0 && z >= bend {
                                let mut ci = b_cur[a] as usize + 1;
                                while bands[ci].end() <= z {
                                    ci += 1;
                                }
                                b_cur[a] = ci as u32;
                                let b = bands[ci];
                                bend = b.end();
                                c1 = b.code();
                                aid = code_to_aid[c1 as usize];
                                b_end_aid[a] = (u64::from(aid) << 32) | u64::from(bend);
                                b_code[a] = c1;
                            }
                        }
                    }
                }
                stream[a] = z;
            }
            elim_aux_bytes = elim_spans32.len() * 4;
        }
        debug_assert_eq!(j, m);
    }

    if flat_ab {
        scratch.elim_fc16.truncate(ei_len);
    } else {
        scratch.v6_fused_ht.clear();
        scratch.elim_spans32.truncate(es_len);
    }

    let fail_exact = elim_total == 0
        || (cfg.min_cut_frac > 0.0 && (elim_total as f64) < cfg.min_cut_frac * (m as f64))
        || (min_mean_reuse > 0
            && u64::from(elim_total) < u64::from(min_mean_reuse) * u64::from(fused_minted));

    if fail_exact {
        core.inline16.truncate(orig_dict_len);
        core.lens.truncate(orig_dict_len);
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            scratch.wire_role[ci] = 0;
            scratch.code_to_aid[ci] = u16::MAX;
            scratch.code_to_bid[ci] = u16::MAX;
        }
        tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;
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
                sampled_rows,
                true,
                n,
            );
            bm.peak_scratch_bytes = scratch.peak_bytes_v8(
                core,
                m as usize,
                k_bytes,
                orig_dict_len,
                full_short,
                false,
                false,
                !flat_ab,
                false,
                elim_aux_bytes,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    let m_final = if cfg.compact { m - elim_total } else { m };
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    let inline_ok = cfg.compact && !wide;

    // Build compact single-load packed rank table directly from kept_bits
    #[cfg(target_feature = "popcnt")]
    {
        let n32 = nwords * 2;
        if scratch.rank_tbl64.len() < n32 {
            scratch.rank_tbl64.resize(n32, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let kw = scratch.kept_bits[w];
            let lo = kw as u32;
            scratch.rank_tbl64[2 * w] = (u64::from(acc) << 32) | u64::from(lo);
            acc += lo.count_ones();
            let hi = (kw >> 32) as u32;
            scratch.rank_tbl64[2 * w + 1] = (u64::from(acc) << 32) | u64::from(hi);
            acc += hi.count_ones();
        }
        debug_assert_eq!(acc, m - elim_total);
    }
    #[cfg(not(target_feature = "popcnt"))]
    {
        let n8 = nwords * 8;
        if scratch.rank_tbl32.len() < n8 {
            scratch.rank_tbl32.resize(n8, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let mut kw = scratch.kept_bits[w];
            let base = w * 8;
            for s in 0..8 {
                let b = (kw & 0xFF) as u32;
                scratch.rank_tbl32[base + s] = (acc << 8) | b;
                acc += u32::from(POP8[b as usize]);
                kw >>= 8;
            }
        }
        debug_assert_eq!(acc, m - elim_total);
    }

    #[cfg(target_feature = "popcnt")]
    let rank_tbl = &scratch.rank_tbl64[..nwords * 2];
    #[cfg(not(target_feature = "popcnt"))]
    let rank_tbl = &scratch.rank_tbl32[..nwords * 8];

    let mark_final = if cfg.compact {
        rank1_v5(rank_tbl, mark)
    } else {
        mark
    };
    tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;

    // Phase 3b: Fused Pass 1 (Role 2 + elim_packed materialisation) -> Pass 2 (Role 0 & Role 1)
    let tw0 = Instant::now();
    let need_edges = m_final as usize + 1;
    if core.edges.len() < need_edges {
        core.edges.resize(need_edges, 0);
    }
    core.extra.clear();
    if wide {
        core.extra.resize(m_final as usize, 0);
    }

    let need_elim = elim_total as usize + 1;
    if scratch.elim_v.len() < need_elim {
        scratch.elim_v.resize(need_elim, 0);
    }
    scratch.elim_v[elim_total as usize] = 0;

    let kept_bits = &scratch.kept_bits[..nwords];
    let q_ranks = &core.q_ranks;
    let wire_role = &scratch.wire_role;

    if inline_ok {
        let elim_packed = &mut scratch.elim_v[..need_elim];
        // Pass 1: Role 2 bands — single scan of B-band q_ranks with split trailing_zeros() loops
        if flat_ab {
            let elim_fc16 = &scratch.elim_fc16[..ei_len];
            let mut ei = 0usize;
            for &bp in &scratch.bands_by_dst {
                if wire_role[bp.code as usize] != 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let pack_c1 = bp.code << bits;
                let mut ru = rank1_v5(rank_tbl, bp.dst) as usize;
                let mut u = bp.dst;
                let end_u = bp.end_dst;
                let mut t = 0usize;
                while u < end_u {
                    let w = (u >> 6) as usize;
                    let bit = u & 63;
                    let chunk = (64 - bit).min(end_u - u) as usize;
                    let mask = if chunk == 64 {
                        !0u64
                    } else {
                        (1u64 << chunk) - 1
                    };
                    let kb = (kept_bits[w] >> bit) & mask;
                    let qs_chunk = &qs[t..t + chunk];
                    if kb == mask {
                        let out_e = &mut core.edges[ru..ru + chunk];
                        for k in 0..chunk {
                            out_e[k] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                        }
                        ru += chunk;
                    } else if kb == 0 {
                        let out_el = &mut elim_packed[ei..ei + chunk];
                        let fc_chunk = &elim_fc16[ei..ei + chunk];
                        for k in 0..chunk {
                            let fc = orig_base.wrapping_add(u32::from(fc_chunk[k]));
                            out_el[k] = (fc << bits) | rank1_v5(rank_tbl, qs_chunk[k]);
                        }
                        ei += chunk;
                    } else {
                        let mut kept = kb;
                        while kept != 0 {
                            let k = kept.trailing_zeros() as usize;
                            kept &= kept - 1;
                            core.edges[ru] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                            ru += 1;
                        }
                        let mut elim = (!kb) & mask;
                        while elim != 0 {
                            let k = elim.trailing_zeros() as usize;
                            elim &= elim - 1;
                            let fc = orig_base.wrapping_add(u32::from(elim_fc16[ei]));
                            elim_packed[ei] = (fc << bits) | rank1_v5(rank_tbl, qs_chunk[k]);
                            ei += 1;
                        }
                    }
                    u += chunk as u32;
                    t += chunk;
                }
            }
            debug_assert_eq!(ei, elim_total as usize);
        } else {
            let elim_spans32 = &scratch.elim_spans32[..es_len];
            let mut ei = 0usize;
            let mut span_idx = 0usize;
            let mut span_rem = 0usize;
            let mut span_pack_fc = 0u32;
            for &bp in &scratch.bands_by_dst {
                if wire_role[bp.code as usize] != 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let pack_c1 = bp.code << bits;
                let mut ru = rank1_v5(rank_tbl, bp.dst) as usize;
                let mut u = bp.dst;
                let end_u = bp.end_dst;
                let mut t = 0usize;
                while u < end_u {
                    let w = (u >> 6) as usize;
                    let bit = u & 63;
                    let chunk = (64 - bit).min(end_u - u) as usize;
                    let mask = if chunk == 64 {
                        !0u64
                    } else {
                        (1u64 << chunk) - 1
                    };
                    let kb = (kept_bits[w] >> bit) & mask;
                    let qs_chunk = &qs[t..t + chunk];
                    if kb == mask {
                        let out_e = &mut core.edges[ru..ru + chunk];
                        for k in 0..chunk {
                            out_e[k] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                        }
                        ru += chunk;
                    } else if kb == 0 {
                        let mut off = 0usize;
                        while off < chunk {
                            if span_rem == 0 {
                                let sp_fc = elim_spans32[span_idx];
                                span_idx += 1;
                                span_rem = (sp_fc >> 24) as usize;
                                span_pack_fc = (sp_fc & 0x00FF_FFFF) << bits;
                            }
                            let take = (chunk - off).min(span_rem);
                            let out_el = &mut elim_packed[ei..ei + take];
                            let qs_sub = &qs_chunk[off..off + take];
                            for k in 0..take {
                                out_el[k] = span_pack_fc | rank1_v5(rank_tbl, qs_sub[k]);
                            }
                            ei += take;
                            off += take;
                            span_rem -= take;
                        }
                    } else {
                        let mut kept = kb;
                        while kept != 0 {
                            let k = kept.trailing_zeros() as usize;
                            kept &= kept - 1;
                            core.edges[ru] = pack_c1 | rank1_v5(rank_tbl, qs_chunk[k]);
                            ru += 1;
                        }
                        let mut elim = (!kb) & mask;
                        while elim != 0 {
                            let k = elim.trailing_zeros() as usize;
                            elim &= elim - 1;
                            if span_rem == 0 {
                                let sp_fc = elim_spans32[span_idx];
                                span_idx += 1;
                                span_rem = (sp_fc >> 24) as usize;
                                span_pack_fc = (sp_fc & 0x00FF_FFFF) << bits;
                            }
                            elim_packed[ei] = span_pack_fc | rank1_v5(rank_tbl, qs_chunk[k]);
                            ei += 1;
                            span_rem -= 1;
                        }
                    }
                    u += chunk as u32;
                    t += chunk;
                }
            }
            debug_assert_eq!(ei, elim_total as usize);
            debug_assert_eq!(span_rem, 0);
            debug_assert_eq!(span_idx, es_len);
        }

        // Pass 2: Role 0 and Role 1 bands with elim_packed warm in cache
        let elim_packed = &scratch.elim_v[..need_elim];
        for &bp in &scratch.bands_by_dst {
            let role = wire_role[bp.code as usize];
            if role == 2 {
                continue;
            }
            let span = (bp.end_dst - bp.dst) as usize;
            let z0 = bp.z_start as usize;
            let qs = &q_ranks[z0..z0 + span];
            let pack_c1 = bp.code << bits;
            let ru = rank1_v5(rank_tbl, bp.dst) as usize;
            let out_e = &mut core.edges[ru..ru + span];
            if role == 0 {
                for t in 0..span {
                    out_e[t] = pack_c1 | rank1_v5(rank_tbl, qs[t]);
                }
            } else {
                for t in 0..span {
                    let jt = qs[t];
                    let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                    out_e[t] = if kept {
                        pack_c1 | rj
                    } else {
                        elim_packed[(jt - rj) as usize]
                    };
                }
            }
        }
    } else {
        // Non-inline fallback (wide or !cfg.compact)
        scratch.elim_code.clear();
        scratch.elim_code.reserve(elim_total as usize);
        let elim_raw = &mut scratch.elim_v[..need_elim];
        let mut ei = 0usize;
        if flat_ab {
            let elim_fc16 = &scratch.elim_fc16[..ei_len];
            for &bp in &scratch.bands_by_dst {
                if wire_role[bp.code as usize] != 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let u0 = bp.dst;
                for t in 0..span {
                    if !is_kept(kept_bits, u0 + t as u32) {
                        elim_raw[ei] = qs[t];
                        scratch
                            .elim_code
                            .push(orig_base.wrapping_add(u32::from(elim_fc16[ei])));
                        ei += 1;
                    }
                }
            }
        } else {
            let elim_spans32 = &scratch.elim_spans32[..es_len];
            let mut span_idx = 0usize;
            let mut span_rem = 0usize;
            let mut span_fc = 0u32;
            for &bp in &scratch.bands_by_dst {
                if wire_role[bp.code as usize] != 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let u0 = bp.dst;
                for t in 0..span {
                    if !is_kept(kept_bits, u0 + t as u32) {
                        if span_rem == 0 {
                            let sp_fc = elim_spans32[span_idx];
                            span_idx += 1;
                            span_rem = (sp_fc >> 24) as usize;
                            span_fc = sp_fc & 0x00FF_FFFF;
                        }
                        elim_raw[ei] = qs[t];
                        scratch.elim_code.push(span_fc);
                        ei += 1;
                        span_rem -= 1;
                    }
                }
            }
        }
        debug_assert_eq!(ei, elim_total as usize);
        let elim_packed = &scratch.elim_v[..need_elim];
        let elim_code = &scratch.elim_code;
        if cfg.compact {
            let mut ru = 0usize;
            for &bp in &scratch.bands_by_dst {
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let c1 = bp.code;
                let pack_c1 = if wide { 0 } else { c1 << bits };
                let u0 = bp.dst;
                for t in 0..span {
                    if !is_kept(kept_bits, u0 + t as u32) {
                        continue;
                    }
                    let jt = qs[t];
                    let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                    if kept {
                        core.edges[ru] = if wide { rj } else { pack_c1 | rj };
                        if wide {
                            core.extra[ru] = c1;
                        }
                    } else {
                        let ei = (jt - rj) as usize;
                        let rv = rank1_v5(rank_tbl, elim_packed[ei]);
                        let fc = elim_code[ei];
                        core.edges[ru] = if wide { rv } else { (fc << bits) | rv };
                        if wide {
                            core.extra[ru] = fc;
                        }
                    }
                    ru += 1;
                }
            }
            debug_assert_eq!(ru, m_final as usize);
        } else {
            for &bp in &scratch.bands_by_dst {
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let c1 = bp.code;
                let pack_c1 = if wide { 0 } else { c1 << bits };
                let u0 = bp.dst;
                for t in 0..span {
                    let ut = u0 + t as u32;
                    if !is_kept(kept_bits, ut) {
                        continue;
                    }
                    let jt = qs[t];
                    let (rj, kept) = rank1_and_kept_v5(rank_tbl, jt);
                    if kept {
                        core.edges[ut as usize] = if wide { jt } else { pack_c1 | jt };
                        if wide {
                            core.extra[ut as usize] = c1;
                        }
                    } else {
                        let ei = (jt - rj) as usize;
                        let v = elim_packed[ei];
                        let fc = elim_code[ei];
                        core.edges[ut as usize] = if wide { v } else { (fc << bits) | v };
                        if wide {
                            core.extra[ut as usize] = fc;
                        }
                    }
                }
            }
        }
    }

    for &c in &scratch.touched_codes {
        let ci = c as usize;
        scratch.wire_role[ci] = 0;
        scratch.code_to_aid[ci] = u16::MAX;
        scratch.code_to_bid[ci] = u16::MAX;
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
            sampled_rows,
            false,
            n,
        );
        bm.fused_codes_minted = u64::from(fused_minted);
        bm.peak_scratch_bytes = scratch.peak_bytes_v8(
            core,
            m as usize,
            k_bytes,
            orig_dict_len,
            full_short,
            false,
            false,
            !flat_ab,
            !inline_ok,
            elim_aux_bytes,
        );
        Some(bm)
    } else {
        None
    };

    (tm, met)
}

#[inline(never)]
fn clear_range_except_mark(kept_bits: &mut [u64], j: u32, span: u32, mark: u32) {
    if mark.wrapping_sub(j) >= span {
        clear_range(kept_bits, j, span);
    } else {
        let prefix_len = mark - j;
        if prefix_len > 0 {
            clear_range(kept_bits, j, prefix_len);
        }
        let suffix_start = mark + 1;
        let suffix_len = (j + span) - suffix_start;
        if suffix_len > 0 {
            clear_range(kept_bits, suffix_start, suffix_len);
        }
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn elim_v9_bitmask<const MODE: u8>(
    thin_runs: &[u16],
    bands: &[crate::open_core::Band],
    bands_by_dst: &[DstBand],
    wire_role: &[u8],
    code_to_aid: &[u16],
    code_to_bid: &[u16],
    ab_bits: &[u64],
    row_words: usize,
    sentinel_aid: u16,
    mark: u32,
    m: u32,
    stream: &mut [u32; 256],
    b_cur: &mut [u32; 256],
    b_end_aid: &mut [u64; 256],
    kept_bits: &mut [u64],
) {
    let nb = bands_by_dst.len();
    let empty_bits: &[u64] = &[];
    let mut j = 0u32;
    let mut di = 0usize;
    let mut skip_end = 0u32;
    while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
        skip_end = bands_by_dst[di].end_dst;
        di += 1;
    }
    let mut bp = if di < nb {
        bands_by_dst[di]
    } else {
        DstBand::default()
    };
    let mut bp_end = bp.end_dst;
    let mut has_mark = di < nb && bp.dst <= mark && mark < bp_end;
    let mut bp_m0 = 0u64;
    let mut bp_m1 = 0u64;
    let mut bp_bits: &[u64] = empty_bits;
    if di < nb {
        let off = usize::from(code_to_bid[bp.code as usize]) * row_words;
        if MODE == 1 {
            bp_m0 = ab_bits[off];
        } else if MODE == 2 {
            bp_m0 = ab_bits[off];
            bp_m1 = ab_bits[off + 1];
        } else {
            bp_bits = &ab_bits[off..off + row_words];
        }
    }
    let mut cur_w = if di < nb { (bp.dst >> 6) as usize } else { 0 };
    let mut cur_word = if di < nb { kept_bits[cur_w] } else { !0u64 };

    for &tr in thin_runs {
        let a = (tr >> 8) as usize;
        let mut rem = u32::from(tr & 0xFF);
        if j + rem <= skip_end {
            stream[a] += rem;
            j += rem;
            continue;
        }
        if j < skip_end {
            let take = skip_end - j;
            stream[a] += take;
            j = skip_end;
            rem -= take;
        }
        let mut z = stream[a];
        let ea = b_end_aid[a];
        let mut bend = ea as u32;
        let mut aid = (ea >> 32) as usize;
        if !has_mark && rem <= 16 && j + rem < bp_end && z + rem < bend {
            let is_elim = if MODE == 1 {
                (bp_m0 >> aid) & 1
            } else if MODE == 2 {
                let w = if aid < 64 { bp_m0 } else { bp_m1 };
                (w >> (aid & 63)) & 1
            } else {
                (bp_bits[aid >> 6] >> (aid & 63)) & 1
            };
            let raw_mask = ((1u64 << rem) - 1) & is_elim.wrapping_neg();
            let lo = j & 63;
            cur_word &= !(raw_mask << lo);
            if lo + rem >= 64 {
                kept_bits[cur_w] = cur_word;
                cur_w += 1;
                cur_word = if lo + rem > 64 {
                    !(raw_mask >> (64 - lo))
                } else {
                    !0u64
                };
            }
            stream[a] = z + rem;
            j += rem;
            continue;
        }
        if z >= bend {
            let mut ci = b_cur[a] as usize + 1;
            while bands[ci].end() <= z {
                ci += 1;
            }
            b_cur[a] = ci as u32;
            let b = bands[ci];
            bend = b.end();
            let raw = code_to_aid[b.code() as usize];
            let aid_u16 = if raw == u16::MAX { sentinel_aid } else { raw };
            aid = usize::from(aid_u16);
            b_end_aid[a] = (u64::from(aid_u16) << 32) | u64::from(bend);
        }
        while rem > 0 {
            let span = rem.min(bend - z).min(bp_end - j);
            let is_elim = if MODE == 1 {
                (bp_m0 >> aid) & 1
            } else if MODE == 2 {
                let w = if aid < 64 { bp_m0 } else { bp_m1 };
                (w >> (aid & 63)) & 1
            } else {
                (bp_bits[aid >> 6] >> (aid & 63)) & 1
            };
            if !has_mark && span <= 16 {
                let raw_mask = ((1u64 << span) - 1) & is_elim.wrapping_neg();
                let lo = j & 63;
                cur_word &= !(raw_mask << lo);
                if lo + span >= 64 {
                    kept_bits[cur_w] = cur_word;
                    cur_w += 1;
                    cur_word = if lo + span > 64 {
                        !(raw_mask >> (64 - lo))
                    } else {
                        !0u64
                    };
                }
            } else {
                kept_bits[cur_w] = cur_word;
                if is_elim != 0 {
                    clear_range_except_mark(kept_bits, j, span, mark);
                }
                let next_j = j + span;
                cur_w = (next_j >> 6) as usize;
                cur_word = kept_bits[cur_w];
            }
            j += span;
            z += span;
            rem -= span;
            if z == bend {
                let ci = b_cur[a] as usize + 1;
                b_cur[a] = ci as u32;
                if ci < nb {
                    let b = bands[ci];
                    bend = b.end();
                    let raw = code_to_aid[b.code() as usize];
                    let aid_u16 = if raw == u16::MAX { sentinel_aid } else { raw };
                    aid = usize::from(aid_u16);
                    b_end_aid[a] = (u64::from(aid_u16) << 32) | u64::from(bend);
                }
            }
            if j == bp_end {
                kept_bits[cur_w] = cur_word;
                di += 1;
                skip_end = j;
                while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
                    skip_end = bands_by_dst[di].end_dst;
                    di += 1;
                }
                if di < nb {
                    bp = bands_by_dst[di];
                    bp_end = bp.end_dst;
                    let off = usize::from(code_to_bid[bp.code as usize]) * row_words;
                    if MODE == 1 {
                        bp_m0 = ab_bits[off];
                    } else if MODE == 2 {
                        bp_m0 = ab_bits[off];
                        bp_m1 = ab_bits[off + 1];
                    } else {
                        bp_bits = &ab_bits[off..off + row_words];
                    }
                    has_mark = bp.dst <= mark && mark < bp_end;
                    cur_w = (bp.dst >> 6) as usize;
                    cur_word = kept_bits[cur_w];
                } else {
                    bp_m0 = 0;
                    bp_m1 = 0;
                    bp_bits = empty_bits;
                    has_mark = false;
                }
                if rem > 0 && j < skip_end {
                    let take = rem.min(skip_end - j);
                    z += take;
                    j += take;
                    rem -= take;
                    if rem > 0 && z >= bend {
                        let mut ci = b_cur[a] as usize + 1;
                        while bands[ci].end() <= z {
                            ci += 1;
                        }
                        b_cur[a] = ci as u32;
                        let b = bands[ci];
                        bend = b.end();
                        let raw = code_to_aid[b.code() as usize];
                        let aid_u16 = if raw == u16::MAX { sentinel_aid } else { raw };
                        aid = usize::from(aid_u16);
                        b_end_aid[a] = (u64::from(aid_u16) << 32) | u64::from(bend);
                    }
                }
            }
        }
        stream[a] = z;
    }
    debug_assert_eq!(j, m);
}

/// v9: Bitmask-only register-buffered bucket-pruned Phase 3a elimination (zero `elim_fc16`) +
/// zero-`elim_fc16` Pass-1 Role-2 (`pack_bid | rv`) + pre-shifted `A × B` `ab_pack32` Pass-2 wiring.
/// Preserves the exact sampled-cut product, contracted edge table, rank table, rollback and guard semantics of v6/v8 bit-for-bit.
#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v9(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
    sample_stride: u32,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    run_band_bipartite_census::<false>(
        core,
        scratch,
        records,
        n,
        p,
        limit,
        cfg,
        min_mean_reuse,
        sample_stride,
        collect_metrics,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn run_band_bipartite_v10(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
    sample_stride: u32,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    let (tm, mut met) = run_band_bipartite_census::<true>(
        core,
        scratch,
        records,
        n,
        p,
        limit,
        cfg,
        min_mean_reuse,
        sample_stride,
        collect_metrics,
        out,
    );
    if let Some(bm) = met.as_mut() {
        // Include retained capacity even after an early fallback on a later block.
        bm.peak_scratch_bytes += (scratch.literal_dst.capacity() * 2) as u64;
    }
    (tm, met)
}

fn fill_literal_dst(bands: &[DstBand], dst: &mut [u16]) {
    for b in bands {
        dst[b.dst as usize..b.end_dst as usize].fill(b.code.min(256) as u16);
    }
}

#[allow(clippy::too_many_arguments)]
fn run_band_bipartite_census<const DIRECT: bool>(
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    cfg: BandBipConfig,
    min_mean_reuse: u32,
    sample_stride: u32,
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

    if m <= 2 || m >= (1 << 24) || (cfg.min_cut_frac > 0.0 && u64::from(m) * 32 < n as u64) {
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
            let mut bm = audit_block(core, scratch, m, m, mark, bits, orig_dict_len, 0, true, n);
            bm.peak_scratch_bytes = scratch.peak_bytes_v9(
                core,
                m as usize,
                1,
                orig_dict_len,
                false,
                true,
                true,
                false,
                false,
                false,
                0,
                0,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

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
    let stride_u16 = stride as u16;
    let full_short = cfg.mode == DigramMode::FullShort;

    // Phase 1: Sort bands by dst + 32-row bucket directory (identical to v6/v8)
    let ts0 = Instant::now();
    sort_bands_by_dst_v5(core, scratch, m);
    let nb = core.bands.len();
    let n_bkt = ((m as usize) >> 5) + 1;
    if scratch.dst_dir.len() < n_bkt {
        scratch.dst_dir.resize(n_bkt, 0);
    }
    fill_dst_directory::<5>(&scratch.bands_by_dst, &mut scratch.dst_dir[..n_bkt]);
    tm.band_sort_ns = ts0.elapsed().as_nanos() as u64;

    // Phase 2: qdec + uniform strided sampled census + max-directed-cut (identical to v6/v8)
    let tc0 = Instant::now();
    core.decode_outq_to_flat_q(m as usize, &heads, &f.thin, out);
    tm.qdec_ns = tc0.elapsed().as_nanos() as u64;
    if DIRECT && !full_short {
        scratch.literal_dst.resize(m as usize, 256);
        fill_literal_dst(&scratch.bands_by_dst, &mut scratch.literal_dst);
    }

    let s_step = if m <= 8192 || sample_stride <= 1 {
        1u32
    } else {
        sample_stride
    };
    let mut sample_total = 0u32;
    let mut z_next = 0u32;
    let mut sampled_rows = 0u64;

    {
        let q_ranks = &core.q_ranks;
        let bands_by_dst = &scratch.bands_by_dst;
        let dst_dir = &scratch.dst_dir[..n_bkt];
        let dense_counts = &mut scratch.dense_counts;
        let lens = &core.lens;
        let mut prev_dst = u32::MAX;
        let mut prev_end = 0u32;
        let mut prev_code = 0u32;

        if !full_short {
            for &b in &core.bands {
                let z_end = b.end();
                if z_next >= z_end {
                    continue;
                }
                let c1 = b.code();
                if c1 < 256 {
                    let d1_row = u16::from(byte_to_dense[c1 as usize]) * stride_u16;
                    let mut z = z_next;
                    while z < z_end {
                        let j = q_ranks[z as usize];
                        if j != mark {
                            let c2 = if DIRECT {
                                u32::from(scratch.literal_dst[j as usize])
                            } else if j >= prev_dst && j < prev_end {
                                prev_code
                            } else {
                                let di = find_dst_band::<5>(bands_by_dst, dst_dir, j);
                                let bp = bands_by_dst[di];
                                prev_dst = bp.dst;
                                prev_end = bp.end_dst;
                                prev_code = bp.code;
                                prev_code
                            };
                            if c2 < 256 && c2 != c1 {
                                let d2 = u16::from(byte_to_dense[c2 as usize]);
                                dense_counts[(d1_row + d2) as usize] += 1;
                            }
                        }
                        sample_total += 1;
                        sampled_rows += 1;
                        z += s_step;
                    }
                    z_next = z;
                } else {
                    let skipped = (z_end - 1 - z_next) / s_step + 1;
                    sample_total += skipped;
                    z_next += skipped * s_step;
                }
            }
        } else {
            let pair_ht = &mut scratch.v6_sample_ht;
            for &b in &core.bands {
                let z_end = b.end();
                if z_next >= z_end {
                    continue;
                }
                let c1 = b.code();
                let l1 = lens[c1 as usize];
                if l1 != LONG && usize::from(l1) < INLINE {
                    let d1_row = if c1 < 256 {
                        u16::from(byte_to_dense[c1 as usize]) * stride_u16
                    } else {
                        u16::MAX
                    };
                    let mut z = z_next;
                    while z < z_end {
                        let j = q_ranks[z as usize];
                        if j != mark {
                            let c2 = if j >= prev_dst && j < prev_end {
                                prev_code
                            } else {
                                let di = find_dst_band::<5>(bands_by_dst, dst_dir, j);
                                let bp = bands_by_dst[di];
                                prev_dst = bp.dst;
                                prev_end = bp.end_dst;
                                prev_code = bp.code;
                                prev_code
                            };
                            if c2 != c1 {
                                if d1_row != u16::MAX && c2 < 256 {
                                    let d2 = u16::from(byte_to_dense[c2 as usize]);
                                    dense_counts[(d1_row + d2) as usize] += 1;
                                } else {
                                    let l2 = lens[c2 as usize];
                                    if l2 != LONG && usize::from(l1) + usize::from(l2) <= INLINE {
                                        pair_ht.add_count(c1, c2, 1);
                                    }
                                }
                            }
                        }
                        sample_total += 1;
                        sampled_rows += 1;
                        z += s_step;
                    }
                    z_next = z;
                } else {
                    let skipped = (z_end - 1 - z_next) / s_step + 1;
                    sample_total += skipped;
                    z_next += skipped * s_step;
                }
            }
        }
    }

    scratch.digrams.clear();
    let table_len = stride * stride;
    for idx in 0..table_len {
        let w = scratch.dense_counts[idx];
        if w != 0 {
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
    }
    if full_short {
        for &slot in &scratch.v6_sample_ht.touched {
            let w = scratch.v6_sample_ht.vals[slot];
            if w >= 2 {
                let k = scratch.v6_sample_ht.keys[slot];
                scratch
                    .digrams
                    .push(((k >> 32) as u32, (k & 0xFFFF_FFFF) as u32, w));
            }
        }
        scratch.v6_sample_ht.clear();
    }

    let (sample_elim, cut_pairs) = solve_max_directed_cut_with_pairs(orig_dict_len, scratch);
    tm.census_cut_ns = tc0.elapsed().as_nanos() as u64;

    let fail_pre_gate = sample_elim == 0
        || (cfg.min_cut_frac > 0.0
            && (sample_elim as f64) < cfg.min_cut_frac * 0.85 * (sample_total as f64))
        || (min_mean_reuse > 0
            && s_step == 1
            && u64::from(sample_elim) < u64::from(min_mean_reuse) * u64::from(cut_pairs));

    if fail_pre_gate {
        for &c in &scratch.touched_codes {
            scratch.code_to_local[c as usize] = u32::MAX;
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
                sampled_rows,
                true,
                n,
            );
            bm.peak_scratch_bytes = scratch.peak_bytes_v9(
                core,
                m as usize,
                k_bytes,
                orig_dict_len,
                full_short,
                false,
                true,
                false,
                false,
                false,
                0,
                0,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    // Phase 2b: Dictionary materialisation + 1-bit B×A bitset (ab_bits)
    let td0 = Instant::now();
    if scratch.wire_role.len() < orig_dict_len {
        scratch.wire_role.resize(orig_dict_len, 0);
    }
    if scratch.code_to_aid.len() < orig_dict_len {
        scratch.code_to_aid.resize(orig_dict_len, u16::MAX);
    }
    if scratch.code_to_bid.len() < orig_dict_len {
        scratch.code_to_bid.resize(orig_dict_len, u16::MAX);
    }

    scratch.v6_minted.clear();
    let mut num_a = 0usize;
    let mut num_b = 0usize;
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

            scratch.wire_role[c1 as usize] = 1;
            scratch.wire_role[c2 as usize] = 2;
            if scratch.code_to_aid[c1 as usize] == u16::MAX {
                scratch.code_to_aid[c1 as usize] = num_a as u16;
                num_a += 1;
            }
            if scratch.code_to_bid[c2 as usize] == u16::MAX {
                scratch.code_to_bid[c2 as usize] = num_b as u16;
                num_b += 1;
            }
            scratch.v6_minted.push((c1, c2, new_code));
        }
    }
    for &c in &scratch.touched_codes {
        scratch.code_to_local[c as usize] = u32::MAX;
    }

    let bits_max = (u32::BITS - (m.saturating_sub(1)).leading_zeros()).max(1);
    let flat_ab = (num_a + 1).saturating_mul(num_b) <= 16_384;
    let use_v9_bitmask = flat_ab && num_a > 0 && num_b > 0 && num_b < (1usize << (32 - bits_max));
    let row_words = if num_a <= 63 {
        1
    } else if num_a <= 127 {
        2
    } else {
        (num_a + 64) >> 6
    };
    let sentinel_aid: u16 = if !use_v9_bitmask {
        u16::MAX
    } else if row_words == 1 {
        63
    } else if row_words == 2 {
        127
    } else {
        num_a as u16
    };
    let orig_base = (orig_dict_len as u32).wrapping_sub(1);

    if use_v9_bitmask {
        let bits_len = num_b * row_words;
        scratch.ab_bits.resize(bits_len, 0);
        scratch.ab_bits[..bits_len].fill(0);
        for &(c1, c2, _fc) in &scratch.v6_minted {
            let aid = usize::from(scratch.code_to_aid[c1 as usize]);
            let bid = usize::from(scratch.code_to_bid[c2 as usize]);
            scratch.ab_bits[bid * row_words + (aid >> 6)] |= 1u64 << (aid & 63);
        }
    } else {
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            scratch.code_to_aid[ci] = u16::MAX;
            scratch.code_to_bid[ci] = u16::MAX;
        }
        let mut num_a_lit = 0usize;
        let mut num_b_lit = 0usize;
        for &(c1, c2, _) in &scratch.v6_minted {
            if c1 < 256 {
                if scratch.code_to_aid[c1 as usize] == u16::MAX {
                    scratch.code_to_aid[c1 as usize] = num_a_lit as u16;
                    num_a_lit += 1;
                }
            } else {
                scratch.code_to_aid[c1 as usize] = 0xFFFE;
            }
            if c2 < 256 {
                if scratch.code_to_bid[c2 as usize] == u16::MAX {
                    scratch.code_to_bid[c2 as usize] = num_b_lit as u16;
                    num_b_lit += 1;
                }
            } else {
                scratch.code_to_bid[c2 as usize] = 0xFFFE;
            }
        }
        let ab_len = num_a_lit * num_b_lit;
        let use_lit_u16 = fused_minted < u16::MAX as u32;
        if use_lit_u16 {
            scratch.ab_fused16.resize(ab_len, 0);
            scratch.ab_fused16[..ab_len].fill(0);
        } else {
            scratch.ab_fused16.clear();
        }
        let nb_lit_u16 = num_b_lit as u16;
        for &c in &scratch.touched_codes {
            if c < 256 {
                let ci = c as usize;
                let aid = scratch.code_to_aid[ci];
                if aid < 0xFFFE {
                    scratch.code_to_aid[ci] = aid * nb_lit_u16;
                }
            }
        }
        for &(c1, c2, fc) in &scratch.v6_minted {
            if use_lit_u16 && c1 < 256 && c2 < 256 {
                let idx = usize::from(scratch.code_to_aid[c1 as usize])
                    + usize::from(scratch.code_to_bid[c2 as usize]);
                scratch.ab_fused16[idx] = (fc - orig_dict_len as u32 + 1) as u16;
            } else {
                scratch.v6_fused_ht.add_count(c1, c2, fc);
            }
        }
    }
    debug_assert!(core.lens.len() < (1 << 24));
    tm.dict_mat_ns = td0.elapsed().as_nanos() as u64;

    // Phase 3a: Bitmask-only register-buffered bucket-pruned elimination + rank_tbl build
    let tr0 = Instant::now();
    let nwords = ((m as usize) + 63) >> 6;
    if scratch.kept_bits.len() < nwords + 1 {
        scratch.kept_bits.resize(nwords + 1, !0u64);
    }
    scratch.kept_bits[..nwords].fill(!0u64);
    scratch.kept_bits[nwords] = 0;

    let est_elim = ((u64::from(sample_elim) * u64::from(s_step)) as usize).min(m as usize);
    let mut es_len = 0usize;
    let mut elim_total = 0u32;
    let elim_aux_bytes: usize;

    let q_starts = starts(f.thin);
    let mut stream = q_starts;
    let mut b_cur = [0u32; 256];
    let mut b_end_aid = [u64::from(sentinel_aid) << 32; 256];
    let mut b_code = [0u32; 256];

    if use_v9_bitmask {
        // Bucket-constant pruning: any byte bucket whose bands all map to one aid
        // (including all non-A buckets -> sentinel_aid) gets bend = u32::MAX.
        for a in 0..256 {
            if f.thin[a] > 0 {
                let start_ci = cursors[a];
                let end_ci = cursors.get(a + 1).copied().unwrap_or(nb);
                b_cur[a] = start_ci as u32;
                let first_b = core.bands[start_ci];
                let first_raw = scratch.code_to_aid[first_b.code() as usize];
                let first_aid = if first_raw == u16::MAX {
                    sentinel_aid
                } else {
                    first_raw
                };
                let mut all_same = true;
                for &b in &core.bands[start_ci + 1..end_ci] {
                    let raw = scratch.code_to_aid[b.code() as usize];
                    let aid = if raw == u16::MAX { sentinel_aid } else { raw };
                    if aid != first_aid {
                        all_same = false;
                        break;
                    }
                }
                let bend = if all_same { u32::MAX } else { first_b.end() };
                b_end_aid[a] = (u64::from(first_aid) << 32) | u64::from(bend);
            }
        }

        let kept_bits = &mut scratch.kept_bits[..nwords + 1];
        if row_words == 1 {
            elim_v9_bitmask::<1>(
                &scratch.thin_runs,
                &core.bands,
                &scratch.bands_by_dst,
                &scratch.wire_role,
                &scratch.code_to_aid,
                &scratch.code_to_bid,
                &scratch.ab_bits,
                1,
                sentinel_aid,
                mark,
                m,
                &mut stream,
                &mut b_cur,
                &mut b_end_aid,
                kept_bits,
            );
        } else if row_words == 2 {
            elim_v9_bitmask::<2>(
                &scratch.thin_runs,
                &core.bands,
                &scratch.bands_by_dst,
                &scratch.wire_role,
                &scratch.code_to_aid,
                &scratch.code_to_bid,
                &scratch.ab_bits,
                2,
                sentinel_aid,
                mark,
                m,
                &mut stream,
                &mut b_cur,
                &mut b_end_aid,
                kept_bits,
            );
        } else {
            elim_v9_bitmask::<3>(
                &scratch.thin_runs,
                &core.bands,
                &scratch.bands_by_dst,
                &scratch.wire_role,
                &scratch.code_to_aid,
                &scratch.code_to_bid,
                &scratch.ab_bits,
                row_words,
                sentinel_aid,
                mark,
                m,
                &mut stream,
                &mut b_cur,
                &mut b_end_aid,
                kept_bits,
            );
        }
        if (m & 63) != 0 {
            kept_bits[nwords - 1] &= (1u64 << (m & 63)) - 1;
        }
        kept_bits[nwords] = 0;
        let mut kept_total = 0u32;
        for &kw in &kept_bits[..nwords] {
            kept_total += kw.count_ones();
        }
        elim_total = m - kept_total;
        elim_aux_bytes = 0;
    } else {
        if (m & 63) != 0 {
            scratch.kept_bits[nwords - 1] = (1u64 << (m & 63)) - 1;
        }
        let init_es = ((est_elim * 3) / 4 + 256).max(256);
        if scratch.elim_spans32.len() < init_es {
            scratch.elim_spans32.resize(init_es, 0);
        }
        for a in 0..256 {
            if f.thin[a] > 0 {
                let ci = cursors[a];
                b_cur[a] = ci as u32;
                let b = core.bands[ci];
                let c1 = b.code();
                let raw = scratch.code_to_aid[c1 as usize];
                b_end_aid[a] = (u64::from(raw) << 32) | u64::from(b.end());
                b_code[a] = c1;
            }
        }
        let bands = &core.bands;
        let bands_by_dst = &scratch.bands_by_dst;
        let wire_role = &scratch.wire_role;
        let code_to_aid = &scratch.code_to_aid;
        let code_to_bid = &scratch.code_to_bid;
        let ab_fused16 = &scratch.ab_fused16;
        let v6_fused_ht = &scratch.v6_fused_ht;
        let kept_bits = &mut scratch.kept_bits[..nwords + 1];
        let elim_spans32 = &mut scratch.elim_spans32;
        let use_lit_u16 = !ab_fused16.is_empty();

        let mut j = 0u32;
        let mut di = 0usize;
        let mut skip_end = 0u32;
        while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
            skip_end = bands_by_dst[di].end_dst;
            di += 1;
        }
        let mut bp = if di < nb {
            bands_by_dst[di]
        } else {
            DstBand::default()
        };
        let mut bp_end = bp.end_dst;
        let mut bp_bid = if di < nb {
            code_to_bid[bp.code as usize]
        } else {
            u16::MAX
        };
        for &tr in &scratch.thin_runs {
            let a = (tr >> 8) as usize;
            let mut rem = u32::from(tr & 0xFF);
            if j + rem <= skip_end {
                stream[a] += rem;
                j += rem;
                continue;
            }
            if j < skip_end {
                let take = skip_end - j;
                stream[a] += take;
                j = skip_end;
                rem -= take;
            }
            let mut z = stream[a];
            let ea = b_end_aid[a];
            let mut bend = ea as u32;
            let mut aid = (ea >> 32) as u16;
            let mut c1 = b_code[a];
            if z >= bend {
                let mut ci = b_cur[a] as usize + 1;
                while bands[ci].end() <= z {
                    ci += 1;
                }
                b_cur[a] = ci as u32;
                let b = bands[ci];
                bend = b.end();
                c1 = b.code();
                aid = code_to_aid[c1 as usize];
                b_end_aid[a] = (u64::from(aid) << 32) | u64::from(bend);
                b_code[a] = c1;
            }
            while rem > 0 {
                let span = rem.min(bend - z).min(bp_end - j);
                if aid != u16::MAX {
                    let fused = if use_lit_u16 && aid != 0xFFFE && bp_bid != 0xFFFE {
                        let idx = u32::from(ab_fused16[(aid + bp_bid) as usize]);
                        if idx != 0 {
                            orig_base.wrapping_add(idx)
                        } else {
                            0
                        }
                    } else {
                        v6_fused_ht.get(c1, bp.code)
                    };
                    if fused != 0 {
                        record_elim_span_v8_general(
                            j,
                            span,
                            mark,
                            fused,
                            kept_bits,
                            elim_spans32,
                            &mut es_len,
                            &mut elim_total,
                        );
                    }
                }
                j += span;
                z += span;
                rem -= span;
                if z == bend {
                    let ci = b_cur[a] as usize + 1;
                    b_cur[a] = ci as u32;
                    if ci < nb {
                        let b = bands[ci];
                        bend = b.end();
                        c1 = b.code();
                        aid = code_to_aid[c1 as usize];
                        b_end_aid[a] = (u64::from(aid) << 32) | u64::from(bend);
                        b_code[a] = c1;
                    }
                }
                if j == bp_end {
                    di += 1;
                    skip_end = j;
                    while di < nb && wire_role[bands_by_dst[di].code as usize] != 2 {
                        skip_end = bands_by_dst[di].end_dst;
                        di += 1;
                    }
                    if di < nb {
                        bp = bands_by_dst[di];
                        bp_end = bp.end_dst;
                        bp_bid = code_to_bid[bp.code as usize];
                    }
                    if rem > 0 && j < skip_end {
                        let take = rem.min(skip_end - j);
                        z += take;
                        j += take;
                        rem -= take;
                        if rem > 0 && z >= bend {
                            let mut ci = b_cur[a] as usize + 1;
                            while bands[ci].end() <= z {
                                ci += 1;
                            }
                            b_cur[a] = ci as u32;
                            let b = bands[ci];
                            bend = b.end();
                            c1 = b.code();
                            aid = code_to_aid[c1 as usize];
                            b_end_aid[a] = (u64::from(aid) << 32) | u64::from(bend);
                            b_code[a] = c1;
                        }
                    }
                }
            }
            stream[a] = z;
        }
        debug_assert_eq!(j, m);
        scratch.v6_fused_ht.clear();
        scratch.elim_spans32.truncate(es_len);
        elim_aux_bytes = scratch.elim_spans32.len() * 4;
    }

    let fail_exact = elim_total == 0
        || (cfg.min_cut_frac > 0.0 && (elim_total as f64) < cfg.min_cut_frac * (m as f64))
        || (min_mean_reuse > 0
            && u64::from(elim_total) < u64::from(min_mean_reuse) * u64::from(fused_minted));

    if fail_exact {
        core.inline16.truncate(orig_dict_len);
        core.lens.truncate(orig_dict_len);
        for &c in &scratch.touched_codes {
            let ci = c as usize;
            scratch.wire_role[ci] = 0;
            scratch.code_to_aid[ci] = u16::MAX;
            scratch.code_to_bid[ci] = u16::MAX;
        }
        tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;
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
                sampled_rows,
                true,
                n,
            );
            bm.peak_scratch_bytes = scratch.peak_bytes_v9(
                core,
                m as usize,
                k_bytes,
                orig_dict_len,
                full_short,
                false,
                false,
                use_v9_bitmask,
                !use_v9_bitmask,
                false,
                elim_aux_bytes,
                0,
            );
            Some(bm)
        } else {
            None
        };
        return (tm, met);
    }

    let m_final = if cfg.compact { m - elim_total } else { m };
    let bits = (u32::BITS - (m_final.saturating_sub(1)).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    let inline_ok = cfg.compact && !wide;

    // Build compact single-load packed rank table directly from kept_bits (identical to v8)
    let rank_tbl_bytes: usize;
    #[cfg(target_feature = "popcnt")]
    {
        let n32 = nwords * 2;
        if scratch.rank_tbl64.len() < n32 {
            scratch.rank_tbl64.resize(n32, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let kw = scratch.kept_bits[w];
            let lo = kw as u32;
            scratch.rank_tbl64[2 * w] = (u64::from(acc) << 32) | u64::from(lo);
            acc += lo.count_ones();
            let hi = (kw >> 32) as u32;
            scratch.rank_tbl64[2 * w + 1] = (u64::from(acc) << 32) | u64::from(hi);
            acc += hi.count_ones();
        }
        debug_assert_eq!(acc, m - elim_total);
        rank_tbl_bytes = scratch.rank_tbl64.len() * 8;
    }
    #[cfg(not(target_feature = "popcnt"))]
    {
        let n8 = nwords * 8;
        if scratch.rank_tbl32.len() < n8 {
            scratch.rank_tbl32.resize(n8, 0);
        }
        let mut acc = 0u32;
        for w in 0..nwords {
            let mut kw = scratch.kept_bits[w];
            let base = w * 8;
            for s in 0..8 {
                let b = (kw & 0xFF) as u32;
                scratch.rank_tbl32[base + s] = (acc << 8) | b;
                acc += u32::from(POP8[b as usize]);
                kw >>= 8;
            }
        }
        debug_assert_eq!(acc, m - elim_total);
        rank_tbl_bytes = scratch.rank_tbl32.len() * 4;
    }

    #[cfg(target_feature = "popcnt")]
    let rank_tbl = &scratch.rank_tbl64[..nwords * 2];
    #[cfg(not(target_feature = "popcnt"))]
    let rank_tbl = &scratch.rank_tbl32[..nwords * 8];

    let mark_final = if cfg.compact {
        rank1_v5(rank_tbl, mark)
    } else {
        mark
    };
    tm.rank_build_ns = tr0.elapsed().as_nanos() as u64;

    // Phase 3b: Zero-elim_fc16 Pass 1 (Role 2) + pre-shifted A×B Pass 2 (Role 0/1)
    let tw0 = Instant::now();
    let need_edges = m_final as usize + 1;
    if core.edges.len() < need_edges {
        core.edges.resize(need_edges, 0);
    }
    core.extra.clear();
    if wide {
        core.extra.resize(m_final as usize, 0);
    }

    let need_elim = elim_total as usize + 1;
    if scratch.elim_v.len() < need_elim {
        scratch.elim_v.resize(need_elim, 0);
    }
    scratch.elim_v[elim_total as usize] = 0;

    if use_v9_bitmask {
        let pack_len = num_a * num_b;
        scratch.ab_pack32.resize(pack_len, 0);
        scratch.ab_pack32[..pack_len].fill(0);
        if inline_ok {
            for &(c1, c2, fc) in &scratch.v6_minted {
                let aid = usize::from(scratch.code_to_aid[c1 as usize]);
                let bid = usize::from(scratch.code_to_bid[c2 as usize]);
                scratch.ab_pack32[aid * num_b + bid] = fc << bits;
            }
        } else {
            for &(c1, c2, fc) in &scratch.v6_minted {
                let aid = usize::from(scratch.code_to_aid[c1 as usize]);
                let bid = usize::from(scratch.code_to_bid[c2 as usize]);
                scratch.ab_pack32[aid * num_b + bid] = fc;
            }
        }
    }

    let kept_bits = &scratch.kept_bits[..nwords];
    let q_ranks = &core.q_ranks;
    let wire_role = &scratch.wire_role;
    let code_to_aid = &scratch.code_to_aid;
    let code_to_bid = &scratch.code_to_bid;
    let idx_mask = (1u32 << bits) - 1;
    #[cfg(target_feature = "popcnt")]
    let rank_tbl = &scratch.rank_tbl64[..nwords * 2];
    #[cfg(not(target_feature = "popcnt"))]
    let rank_tbl = &scratch.rank_tbl32[..nwords * 8];

    macro_rules! run_rank1 {
        ($x:expr) => {
            rank1_v5(rank_tbl, $x)
        };
    }
    macro_rules! run_rank1_kept {
        ($x:expr) => {
            rank1_and_kept_v5(rank_tbl, $x)
        };
    }

    if inline_ok {
        let elim_packed = &mut scratch.elim_v[..need_elim];
        if use_v9_bitmask {
            let mut ei = 0usize;
            for &bp in &scratch.bands_by_dst {
                if wire_role[bp.code as usize] != 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let pack_c1 = bp.code << bits;
                let pack_bid = u32::from(code_to_bid[bp.code as usize]) << bits;
                let mut ru = run_rank1!(bp.dst) as usize;
                let mut u = bp.dst;
                let end_u = bp.end_dst;
                let mut t = 0usize;
                while u < end_u {
                    let w = (u >> 6) as usize;
                    let bit = u & 63;
                    let chunk = (64 - bit).min(end_u - u) as usize;
                    let mask = if chunk == 64 {
                        !0u64
                    } else {
                        (1u64 << chunk) - 1
                    };
                    let kb = (kept_bits[w] >> bit) & mask;
                    let qs_chunk = &qs[t..t + chunk];
                    if kb == mask {
                        let out_e = &mut core.edges[ru..ru + chunk];
                        for k in 0..chunk {
                            out_e[k] = pack_c1 | run_rank1!(qs_chunk[k]);
                        }
                        ru += chunk;
                    } else if kb == 0 {
                        let out_el = &mut elim_packed[ei..ei + chunk];
                        for k in 0..chunk {
                            out_el[k] = pack_bid | run_rank1!(qs_chunk[k]);
                        }
                        ei += chunk;
                    } else {
                        let mut kept = kb;
                        while kept != 0 {
                            let k = kept.trailing_zeros() as usize;
                            kept &= kept - 1;
                            core.edges[ru] = pack_c1 | run_rank1!(qs_chunk[k]);
                            ru += 1;
                        }
                        let mut elim = (!kb) & mask;
                        while elim != 0 {
                            let k = elim.trailing_zeros() as usize;
                            elim &= elim - 1;
                            elim_packed[ei] = pack_bid | run_rank1!(qs_chunk[k]);
                            ei += 1;
                        }
                    }
                    u += chunk as u32;
                    t += chunk;
                }
            }
            debug_assert_eq!(ei, elim_total as usize);

            // Pass 2: dst-order Role 0 and guarded Role 1 using pre-shifted A×B ab_pack32
            let elim_packed = &scratch.elim_v[..need_elim];
            let ab_pack32 = &scratch.ab_pack32[..num_a * num_b];
            for &bp in &scratch.bands_by_dst {
                let role = wire_role[bp.code as usize];
                if role == 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let pack_c1 = bp.code << bits;
                let ru = run_rank1!(bp.dst) as usize;
                let out_e = &mut core.edges[ru..ru + span];
                if role == 0 {
                    for t in 0..span {
                        out_e[t] = pack_c1 | run_rank1!(qs[t]);
                    }
                } else {
                    let aid = usize::from(code_to_aid[bp.code as usize]);
                    let a_row = &ab_pack32[aid * num_b..(aid + 1) * num_b];
                    for t in 0..span {
                        let jt = qs[t];
                        let (rj, kept) = run_rank1_kept!(jt);
                        out_e[t] = if kept {
                            pack_c1 | rj
                        } else {
                            let ep = elim_packed[(jt - rj) as usize];
                            a_row[(ep >> bits) as usize] | (ep & idx_mask)
                        };
                    }
                }
            }
        } else {
            let elim_spans32 = &scratch.elim_spans32[..es_len];
            let mut ei = 0usize;
            let mut span_idx = 0usize;
            let mut span_rem = 0usize;
            let mut span_pack_fc = 0u32;
            for &bp in &scratch.bands_by_dst {
                if wire_role[bp.code as usize] != 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let pack_c1 = bp.code << bits;
                let mut ru = run_rank1!(bp.dst) as usize;
                let mut u = bp.dst;
                let end_u = bp.end_dst;
                let mut t = 0usize;
                while u < end_u {
                    let w = (u >> 6) as usize;
                    let bit = u & 63;
                    let chunk = (64 - bit).min(end_u - u) as usize;
                    let mask = if chunk == 64 {
                        !0u64
                    } else {
                        (1u64 << chunk) - 1
                    };
                    let kb = (kept_bits[w] >> bit) & mask;
                    let qs_chunk = &qs[t..t + chunk];
                    if kb == mask {
                        let out_e = &mut core.edges[ru..ru + chunk];
                        for k in 0..chunk {
                            out_e[k] = pack_c1 | run_rank1!(qs_chunk[k]);
                        }
                        ru += chunk;
                    } else if kb == 0 {
                        let mut off = 0usize;
                        while off < chunk {
                            if span_rem == 0 {
                                let sp_fc = elim_spans32[span_idx];
                                span_idx += 1;
                                span_rem = (sp_fc >> 24) as usize;
                                span_pack_fc = (sp_fc & 0x00FF_FFFF) << bits;
                            }
                            let take = (chunk - off).min(span_rem);
                            let out_el = &mut elim_packed[ei..ei + take];
                            let qs_sub = &qs_chunk[off..off + take];
                            for k in 0..take {
                                out_el[k] = span_pack_fc | run_rank1!(qs_sub[k]);
                            }
                            ei += take;
                            off += take;
                            span_rem -= take;
                        }
                    } else {
                        let mut kept = kb;
                        while kept != 0 {
                            let k = kept.trailing_zeros() as usize;
                            kept &= kept - 1;
                            core.edges[ru] = pack_c1 | run_rank1!(qs_chunk[k]);
                            ru += 1;
                        }
                        let mut elim = (!kb) & mask;
                        while elim != 0 {
                            let k = elim.trailing_zeros() as usize;
                            elim &= elim - 1;
                            if span_rem == 0 {
                                let sp_fc = elim_spans32[span_idx];
                                span_idx += 1;
                                span_rem = (sp_fc >> 24) as usize;
                                span_pack_fc = (sp_fc & 0x00FF_FFFF) << bits;
                            }
                            elim_packed[ei] = span_pack_fc | run_rank1!(qs_chunk[k]);
                            ei += 1;
                            span_rem -= 1;
                        }
                    }
                    u += chunk as u32;
                    t += chunk;
                }
            }
            debug_assert_eq!(ei, elim_total as usize);
            debug_assert_eq!(span_rem, 0);
            debug_assert_eq!(span_idx, es_len);

            let elim_packed = &scratch.elim_v[..need_elim];
            for &bp in &scratch.bands_by_dst {
                let role = wire_role[bp.code as usize];
                if role == 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let pack_c1 = bp.code << bits;
                let ru = run_rank1!(bp.dst) as usize;
                let out_e = &mut core.edges[ru..ru + span];
                if role == 0 {
                    for t in 0..span {
                        out_e[t] = pack_c1 | run_rank1!(qs[t]);
                    }
                } else {
                    for t in 0..span {
                        let jt = qs[t];
                        let (rj, kept) = run_rank1_kept!(jt);
                        let keep_edge = pack_c1 | rj;
                        let elim_edge = elim_packed[(jt - rj) as usize];
                        out_e[t] = if kept { keep_edge } else { elim_edge };
                    }
                }
            }
        }
    } else {
        // Non-inline fallback (wide or !cfg.compact)
        scratch.elim_code.clear();
        scratch.elim_code.reserve(elim_total as usize);
        let elim_raw = &mut scratch.elim_v[..need_elim];
        let mut ei = 0usize;
        if use_v9_bitmask {
            for &bp in &scratch.bands_by_dst {
                if wire_role[bp.code as usize] != 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let bid = u32::from(code_to_bid[bp.code as usize]);
                let u0 = bp.dst;
                for t in 0..span {
                    if !is_kept(kept_bits, u0 + t as u32) {
                        elim_raw[ei] = qs[t];
                        scratch.elim_code.push(bid);
                        ei += 1;
                    }
                }
            }
        } else {
            let elim_spans32 = &scratch.elim_spans32[..es_len];
            let mut span_idx = 0usize;
            let mut span_rem = 0usize;
            let mut span_fc = 0u32;
            for &bp in &scratch.bands_by_dst {
                if wire_role[bp.code as usize] != 2 {
                    continue;
                }
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let u0 = bp.dst;
                for t in 0..span {
                    if !is_kept(kept_bits, u0 + t as u32) {
                        if span_rem == 0 {
                            let sp_fc = elim_spans32[span_idx];
                            span_idx += 1;
                            span_rem = (sp_fc >> 24) as usize;
                            span_fc = sp_fc & 0x00FF_FFFF;
                        }
                        elim_raw[ei] = qs[t];
                        scratch.elim_code.push(span_fc);
                        ei += 1;
                        span_rem -= 1;
                    }
                }
            }
        }
        debug_assert_eq!(ei, elim_total as usize);
        let elim_packed = &scratch.elim_v[..need_elim];
        let elim_code = &scratch.elim_code;
        let ab_pack32 = &scratch.ab_pack32;
        if cfg.compact {
            let mut ru = 0usize;
            for &bp in &scratch.bands_by_dst {
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let c1 = bp.code;
                let pack_c1 = if wide { 0 } else { c1 << bits };
                let u0 = bp.dst;
                for t in 0..span {
                    if !is_kept(kept_bits, u0 + t as u32) {
                        continue;
                    }
                    let jt = qs[t];
                    let (rj, kept) = run_rank1_kept!(jt);
                    if kept {
                        core.edges[ru] = if wide { rj } else { pack_c1 | rj };
                        if wide {
                            core.extra[ru] = c1;
                        }
                    } else {
                        let ei = (jt - rj) as usize;
                        let rv = run_rank1!(elim_packed[ei]);
                        let fc = if use_v9_bitmask {
                            let aid = usize::from(code_to_aid[c1 as usize]);
                            let bid = elim_code[ei] as usize;
                            ab_pack32[aid * num_b + bid]
                        } else {
                            elim_code[ei]
                        };
                        core.edges[ru] = if wide { rv } else { (fc << bits) | rv };
                        if wide {
                            core.extra[ru] = fc;
                        }
                    }
                    ru += 1;
                }
            }
            debug_assert_eq!(ru, m_final as usize);
        } else {
            for &bp in &scratch.bands_by_dst {
                let span = (bp.end_dst - bp.dst) as usize;
                let z0 = bp.z_start as usize;
                let qs = &q_ranks[z0..z0 + span];
                let c1 = bp.code;
                let pack_c1 = if wide { 0 } else { c1 << bits };
                let u0 = bp.dst;
                for t in 0..span {
                    let ut = u0 + t as u32;
                    if !is_kept(kept_bits, ut) {
                        continue;
                    }
                    let jt = qs[t];
                    let (rj, kept) = run_rank1_kept!(jt);
                    if kept {
                        core.edges[ut as usize] = if wide { jt } else { pack_c1 | jt };
                        if wide {
                            core.extra[ut as usize] = c1;
                        }
                    } else {
                        let ei = (jt - rj) as usize;
                        let v = elim_packed[ei];
                        let fc = if use_v9_bitmask {
                            let aid = usize::from(code_to_aid[c1 as usize]);
                            let bid = elim_code[ei] as usize;
                            ab_pack32[aid * num_b + bid]
                        } else {
                            elim_code[ei]
                        };
                        core.edges[ut as usize] = if wide { v } else { (fc << bits) | v };
                        if wide {
                            core.extra[ut as usize] = fc;
                        }
                    }
                }
            }
        }
    }

    for &c in &scratch.touched_codes {
        let ci = c as usize;
        scratch.wire_role[ci] = 0;
        scratch.code_to_aid[ci] = u16::MAX;
        scratch.code_to_bid[ci] = u16::MAX;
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
            sampled_rows,
            false,
            n,
        );
        bm.fused_codes_minted = u64::from(fused_minted);
        bm.peak_scratch_bytes = scratch.peak_bytes_v9(
            core,
            m as usize,
            k_bytes,
            orig_dict_len,
            full_short,
            false,
            false,
            use_v9_bitmask,
            !use_v9_bitmask,
            !inline_ok,
            elim_aux_bytes,
            rank_tbl_bytes,
        );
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

#[cfg(test)]
mod directory_tests {
    use super::*;

    fn check<const SHIFT: u32>(bands: &[DstBand], m: u32) {
        let mut directory = vec![0; (m as usize >> SHIFT) + 1];
        fill_dst_directory::<SHIFT>(bands, &mut directory);
        let mut expected = 0;
        for row in 0..m {
            while bands[expected].end_dst <= row {
                expected += 1;
            }
            assert_eq!(find_dst_band::<SHIFT>(bands, &directory, row), expected);
        }
    }

    #[test]
    fn direct_literal_map_exhaustive_partitions() {
        fill_literal_dst(&[], &mut []);
        for n in 1u32..=12 {
            for cuts in 0u32..1 << (n - 1) {
                let mut bands = Vec::new();
                let mut lo = 0;
                for end in 1..=n {
                    if end == n || cuts & (1 << (end - 1)) != 0 {
                        let code = [0, 255, 256, u32::MAX][bands.len() % 4];
                        bands.push(DstBand {
                            dst: lo,
                            end_dst: end,
                            code,
                            ..DstBand::default()
                        });
                        lo = end;
                    }
                }
                let mut direct = vec![999; n as usize];
                fill_literal_dst(&bands, &mut direct);
                for row in 0..n {
                    let band = bands
                        .iter()
                        .find(|b| b.dst <= row && row < b.end_dst)
                        .unwrap();
                    assert_eq!(u32::from(direct[row as usize]), band.code.min(256));
                }
            }
        }
    }

    #[test]
    fn exhaustive_partitions_and_bucket_boundaries() {
        for n in 1u32..=12 {
            for cuts in 0u32..1 << (n - 1) {
                for scale in [1, 7, 33] {
                    let mut bands = Vec::new();
                    let mut lo = 0;
                    for end in 1..=n {
                        if end == n || cuts & (1 << (end - 1)) != 0 {
                            bands.push(DstBand {
                                dst: lo * scale,
                                end_dst: end * scale,
                                ..DstBand::default()
                            });
                            lo = end;
                        }
                    }
                    check::<5>(&bands, n * scale);
                    check::<7>(&bands, n * scale);
                }
            }
        }
        let singletons: Vec<_> = (0..513)
            .map(|row| DstBand {
                dst: row,
                end_dst: row + 1,
                ..DstBand::default()
            })
            .collect();
        check::<5>(&singletons, 513);
        check::<7>(&singletons, 513);
    }
}
