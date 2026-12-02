//! Exact child-specific transport refinement (`m(cu) = r_c(I(u)) + h_c(u)`),
//! single-arena non-materialising pre-scored Weiner constructors, executable
//! permutation-construction DSL, and training oracle feature dumper.
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`), exact periodic/multicycle/marked-row semantics.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

use transport_geometry::constructors::{
    build_ctrl_fl_online, build_v4_weiner_runspace, BuildScratch,
};
use transport_geometry::lf_transport::{
    build_ctrl_lf_online, build_v6b_lf2_runopt, consume_lf_multilane, LfBuildScratch,
    LfConsumerScratch, OnlineLfUnified16, LF_LANES_8,
};
use transport_geometry::{
    consume_online_4lane, CompactSeg, LRun, OnlineConsumerScratch, OnlineUnified16, Slot16,
    MAX_ONLINE_DICT, MAX_UNIFIED_N, NUM_ONLINE_LANES, ROW_MASK_20, STOP_BIT,
};

#[inline]
pub fn prefix_starts(counts: &[u32; 256]) -> [u32; 256] {
    let mut starts = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    starts
}

#[inline]
pub fn init_literal_dict(dict: &mut Vec<Slot16>) {
    dict.clear();
    dict.reserve(MAX_ONLINE_DICT);
    for b in 0..256usize {
        let mut slot = Slot16::default();
        slot.bytes[0] = b as u8;
        slot.len = 1;
        dict.push(slot);
    }
}

/// Atomic symbolic predicate evaluated on exact non-materialised child features
/// `(occ, r_c, h_c, m_c = r_c + h_c, k, parent_occ, m_parent, r_u, n, r)` BEFORE
/// allocating or writing any child `CompactSeg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateAtom {
    Always,
    OccGte(u32),
    /// Exact integer transport compressibility: `occ * den >= m_c * num`.
    KappaGte(u64, u64),
    /// Corollary 1 zero-interior-split certificate: `h_c == 0`.
    HcEqZero,
    /// Bounded interior boundary intrusion: `h_c * den <= r_c * num`.
    HcLteRcRatio(u64, u64),
    /// Bounded interior boundary intrusion fraction: `h_c * den <= m_c * num`.
    HcLteMcRatio(u64, u64),
    HcLte(u32),
    McLte(u32),
    /// Net work gain above linear materialisation cost: `occ * (k - 1) >= alpha * m_c + thresh`.
    GainMinusSegGte(u64, u64),
    /// Relative share of parent interval: `occ * den >= parent_occ * num`.
    OccShareGte(u64, u64),
    /// Causal ablation: uses `r_c` ONLY (ignores `h_c`): `occ * den >= r_c * num`.
    RcKappaGte(u64, u64),
    /// Depth-conditional kappa gate: if `k >= min_k`, require `occ * den >= m_c * num`.
    /// Protects Corollary 5 non-monotone parents at shallow depths while pruning deep subtrees.
    DepthKappaGte(u8, u64, u64),
    /// Depth-conditional occ gate: if `k >= min_k`, require `occ >= thresh`.
    DepthOccGte(u8, u32),
    /// Depth-conditional net gain gate: if `k >= min_k`, require `occ * (k - 1) >= alpha * m_c`.
    DepthGainMinusSegGte(u8, u64),
    /// Causal ablation: depth-conditional `r_c`-only kappa gate (ignores `h_c`).
    DepthRcKappaGte(u8, u64, u64),
    /// Depth-conditional interior-split fraction gate: if `k >= min_k`, require `h_c * den <= m_c * num`.
    DepthHcLteMcRatio(u8, u64, u64),
    /// Scale-invariant block-length ratio (AlexNot scene_prop_coincidence of OccGte): `occ * den >= n * num`.
    OccPerNRatio(u64, u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildFeatures {
    pub k: u8,
    pub occ: u32,
    pub r_c: u32,
    pub h_c: u32,
    pub m_c: u32,
    pub parent_occ: u32,
    pub m_parent: u32,
    pub r_u: u32,
    pub n: u32,
    pub r_total: u32,
}

impl GateAtom {
    #[inline(always)]
    pub fn eval(self, f: &ChildFeatures) -> bool {
        match self {
            GateAtom::Always => true,
            GateAtom::OccGte(v) => f.occ >= v,
            GateAtom::KappaGte(num, den) => u64::from(f.occ) * den >= u64::from(f.m_c) * num,
            GateAtom::HcEqZero => f.h_c == 0,
            GateAtom::HcLteRcRatio(num, den) => u64::from(f.h_c) * den <= u64::from(f.r_c) * num,
            GateAtom::HcLteMcRatio(num, den) => u64::from(f.h_c) * den <= u64::from(f.m_c) * num,
            GateAtom::HcLte(v) => f.h_c <= v,
            GateAtom::McLte(v) => f.m_c <= v,
            GateAtom::GainMinusSegGte(alpha, thresh) => {
                let gain = u64::from(f.occ) * u64::from(f.k.saturating_sub(1));
                gain >= alpha * u64::from(f.m_c) + thresh
            }
            GateAtom::OccShareGte(num, den) => {
                u64::from(f.occ) * den >= u64::from(f.parent_occ) * num
            }
            GateAtom::RcKappaGte(num, den) => u64::from(f.occ) * den >= u64::from(f.r_c) * num,
            GateAtom::DepthKappaGte(min_k, num, den) => {
                f.k < min_k || u64::from(f.occ) * den >= u64::from(f.m_c) * num
            }
            GateAtom::DepthOccGte(min_k, thresh) => f.k < min_k || f.occ >= thresh,
            GateAtom::DepthGainMinusSegGte(min_k, alpha) => {
                if f.k < min_k {
                    true
                } else {
                    let gain = u64::from(f.occ) * u64::from(f.k.saturating_sub(1));
                    gain >= alpha * u64::from(f.m_c)
                }
            }
            GateAtom::DepthRcKappaGte(min_k, num, den) => {
                f.k < min_k || u64::from(f.occ) * den >= u64::from(f.r_c) * num
            }
            GateAtom::DepthHcLteMcRatio(min_k, num, den) => {
                f.k < min_k || u64::from(f.h_c) * den <= u64::from(f.m_c) * num
            }
            GateAtom::OccPerNRatio(num, den) => u64::from(f.occ) * den >= u64::from(f.n) * num,
        }
    }
}

/// Bongard-style 1- or 2-clause conjunction gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpandGate {
    pub c1: GateAtom,
    pub c2: GateAtom,
}

impl ExpandGate {
    pub const ALWAYS: Self = Self {
        c1: GateAtom::Always,
        c2: GateAtom::Always,
    };

    #[inline(always)]
    pub fn eval(self, f: &ChildFeatures) -> bool {
        self.c1.eval(f) && self.c2.eval(f)
    }
}

/// Symbolic dictionary scoring rule ranking surviving candidates for the `D`-slot unified table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictScore {
    /// `occ * (k - 1)`
    GainOnly,
    /// `(occ * (k - 1) * 1024) / (m_c + 4)`
    GainPerSeg,
    /// `max(0, occ * (k - 1) - alpha * m_c)`
    GainMinusAlphaSeg(u64),
    /// Smooth regime-invariant blend: `occ * (k - 1) * occ / (occ + beta * m_c)`
    GainKappaBlend(u64),
    /// Explicit interior-boundary penalty: `occ * (k - 1) * 64 / (64 + gamma * h_c)`
    GainHcPenalty(u64),
    /// Linearly penalizes `h_c` vs `r_c`: `max(0, occ * (k - 1) - alpha_r * r_c - alpha_h * h_c)`
    GainSplitPenalty(u64, u64),
}

impl DictScore {
    #[inline(always)]
    pub fn score(self, occ: u32, k: u8, r_c: u32, h_c: u32, m_c: u32) -> u64 {
        let gain = u64::from(occ) * u64::from(k.saturating_sub(1));
        match self {
            DictScore::GainOnly => gain,
            DictScore::GainPerSeg => (gain * 1024) / (u64::from(m_c) + 4),
            DictScore::GainMinusAlphaSeg(alpha) => gain.saturating_sub(alpha * u64::from(m_c)),
            DictScore::GainKappaBlend(beta) => {
                let o = u64::from(occ);
                let denom = o + beta * u64::from(m_c);
                (gain * o).checked_div(denom).unwrap_or(0)
            }
            DictScore::GainHcPenalty(gamma) => (gain * 64) / (64 + gamma * u64::from(h_c)),
            DictScore::GainSplitPenalty(ar, ah) => {
                gain.saturating_sub(ar * u64::from(r_c) + ah * u64::from(h_c))
            }
        }
    }
}

/// Representation / factorization choice in the small permutation-construction DSL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepMode {
    /// Forward `FL` single-arena pre-scored Weiner (`m(cu) = r_c + h_c`).
    FlPrescoreWeiner,
    /// Backward-gather `LF^2` with Hot-42 `8 KiB` `dict_u32` (`#2264` Thm 8).
    LfHot2,
    /// Representation selection by block transformation simplicity (`search_parse` principle):
    /// dispatches `FlPrescoreWeiner` if sampled `r * 1000 <= r_over_n_milli * sample_n`, else `LfHot2`.
    AdaptiveDispatch { r_over_n_milli: u32 },
}

/// Full executable program in the small permutation-construction DSL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DslProgram {
    pub rep: RepMode,
    pub gate: ExpandGate,
    pub score: DictScore,
    pub max_k: usize,
    pub tau: u32,
    pub dict_budget: usize,
    /// Bail to depth-1 / LfHot2 if `r * 1000 > bail_r_milli * n` (entropy guard).
    pub bail_r_milli: u32,
}

/// Per-block exact structural & phase-timing telemetry (zero uncharged work).
#[derive(Clone, Copy, Debug, Default)]
pub struct BuildStats {
    pub runs_count: u64,
    pub nodes_expanded: u64,
    pub prescore_ops: u64,
    pub children_seen: u64,
    pub children_kept: u64,
    pub children_pruned: u64,
    pub segs_pruned: u64,
    pub segs_materialized: u64,
    pub dict_words_selected: u64,
    pub base_ramp_writes: u64,
    pub peak_scratch_bytes: usize,
    pub bailed_entropy: bool,
    pub used_lf_rep: bool,
    pub t_runs_ns: u64,
    pub t_d1_ns: u64,
    pub t_weiner_ns: u64,
    pub t_select_fill_ns: u64,
    pub t_stitch_ns: u64,
}

impl BuildStats {
    pub fn add_assign(&mut self, o: &BuildStats) {
        self.runs_count += o.runs_count;
        self.nodes_expanded += o.nodes_expanded;
        self.prescore_ops += o.prescore_ops;
        self.children_seen += o.children_seen;
        self.children_kept += o.children_kept;
        self.children_pruned += o.children_pruned;
        self.segs_pruned += o.segs_pruned;
        self.segs_materialized += o.segs_materialized;
        self.dict_words_selected += o.dict_words_selected;
        self.base_ramp_writes += o.base_ramp_writes;
        self.peak_scratch_bytes = self.peak_scratch_bytes.max(o.peak_scratch_bytes);
        self.bailed_entropy |= o.bailed_entropy;
        self.t_runs_ns += o.t_runs_ns;
        self.t_d1_ns += o.t_d1_ns;
        self.t_weiner_ns += o.t_weiner_ns;
        self.t_select_fill_ns += o.t_select_fill_ns;
        self.t_stitch_ns += o.t_stitch_ns;
    }
}

#[derive(Clone, Copy)]
struct ActiveWord {
    lo: u32,
    len_occ: u32,
    word: [u8; 15],
    seg_start: u32,
    seg_cnt: u32,
}

#[derive(Clone, Copy)]
struct Cand {
    lo: u32,
    len_occ: u32,
    word: [u8; 15],
    word_len: u8,
    seg_start: u32,
    seg_cnt: u32,
    r_c: u32,
    h_c: u32,
}

/// Reusable scratch for single-arena pre-scored Weiner construction.
pub struct PrescoreScratch {
    pub runs: Vec<LRun>,
    pub segs_arena: Vec<CompactSeg>,
    cur_words: Vec<ActiveWord>,
    b_words: Vec<Vec<ActiveWord>>,
    cands: Vec<Cand>,
    d1_counts: [u32; 256],
    d1_offsets: [u32; 256],
    pub lf_scratch: LfBuildScratch,
    pub v4_scratch: BuildScratch,
}

impl Default for PrescoreScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl PrescoreScratch {
    pub fn new() -> Self {
        Self {
            runs: Vec::new(),
            segs_arena: Vec::new(),
            cur_words: Vec::new(),
            b_words: vec![Vec::new(); 256],
            cands: Vec::new(),
            d1_counts: [0u32; 256],
            d1_offsets: [0u32; 256],
            lf_scratch: LfBuildScratch::default(),
            v4_scratch: BuildScratch::default(),
        }
    }
}

/// Unified representation wrapper supporting both `FL` (`OnlineUnified16`) and `LF` (`OnlineLfUnified16`).
#[derive(Default)]
pub struct HybridRep {
    pub fl: OnlineUnified16,
    pub lf: OnlineLfUnified16,
    pub use_lf: bool,
}

impl HybridRep {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn persistent_bytes(&self) -> usize {
        if self.use_lf {
            self.lf.persistent_bytes()
        } else {
            self.fl.persistent_bytes()
        }
    }
}

/// Pre-saved Theorem 7 guard plan computed directly from depth-1 `base_d1` (`< 2 us`),
/// matching `transport_geometry::install_guarded_sentinels` semantics identically.
struct GuardPlan {
    prefix_bytes: [u8; 16],
    prefix_len: usize,
    prefix_period: usize,
    num_kept: usize,
    kept_starts: [usize; NUM_ONLINE_LANES],
    kept_tails: [[(usize, u32); 15]; NUM_ONLINE_LANES],
    max_k: usize,
}

fn plan_stitch_from_depth1(
    base_d1: &[u32],
    orig_ptr: usize,
    max_k: usize,
    min_multilane_n: usize,
) -> Option<GuardPlan> {
    let n = base_d1.len();
    if n < min_multilane_n || max_k == 0 || n <= max_k + 2 {
        return None;
    }
    debug_assert!(max_k <= 15);
    let mut plan = GuardPlan {
        prefix_bytes: [0u8; 16],
        prefix_len: 0,
        prefix_period: 0,
        num_kept: 0,
        kept_starts: [0usize; NUM_ONLINE_LANES],
        kept_tails: [[(0usize, 0u32); 15]; NUM_ONLINE_LANES],
        max_k,
    };

    let mut cur = orig_ptr;
    for t in 0..max_k {
        let entry = base_d1[cur];
        let fb = (entry >> 20) as u8;
        let nxt = (entry & ROW_MASK_20) as usize;
        plan.prefix_bytes[t] = fb;
        plan.kept_tails[0][t] = (cur, entry);
        cur = nxt;
        if cur == orig_ptr {
            plan.prefix_len = t + 1;
            plan.prefix_period = t + 1;
            return Some(plan);
        }
    }
    plan.prefix_len = max_k;
    plan.kept_starts[0] = cur;
    let mut num_kept = 1usize;

    let mut rng = 0x9E37_79B9_7F4A_7C15u64 ^ (n as u64);
    for _ in 1..NUM_ONLINE_LANES {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let r_j = (rng as usize) % n;
        let mut c = r_j;
        for t in 0..max_k {
            let entry = base_d1[c];
            plan.kept_tails[num_kept][t] = (c, entry);
            c = (entry & ROW_MASK_20) as usize;
        }
        if !plan.kept_starts[..num_kept].contains(&c) {
            plan.kept_starts[num_kept] = c;
            num_kept += 1;
        }
    }
    plan.num_kept = num_kept;
    Some(plan)
}

fn apply_stitch_plan(rep: &mut OnlineUnified16, plan: Option<GuardPlan>) {
    rep.use_multilane = false;
    rep.prefix_len = 0;
    rep.prefix_period = 0;
    rep.num_starts = 0;
    let Some(p) = plan else {
        return;
    };
    rep.prefix_bytes = p.prefix_bytes;
    rep.prefix_len = p.prefix_len;
    rep.prefix_period = p.prefix_period;
    if p.prefix_period > 0 {
        rep.use_multilane = true;
        return;
    }
    for j in 0..p.num_kept {
        for t in 0..p.max_k {
            let (row, lit_entry) = p.kept_tails[j][t];
            rep.base[row] = lit_entry;
        }
    }
    for j in 0..p.num_kept {
        let s = p.kept_starts[j];
        rep.orig_entries[j] = rep.base[s];
    }
    for j in 0..p.num_kept {
        let s = p.kept_starts[j];
        rep.base[s] = STOP_BIT | (j as u32);
    }
    rep.num_starts = p.num_kept;
    rep.use_multilane = true;
}

/// Core Theorem 1 constructor: Single-Arena Non-Materialising Pre-Scored Weiner (`m(cu) = r_c + h_c`).
pub fn build_prescore_weiner(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    prog: DslProgram,
    scratch: &mut PrescoreScratch,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
    measure_phases: bool,
) -> BuildStats {
    let mut stats = BuildStats::default();
    let n = l.len();
    assert!(n < MAX_UNIFIED_N);
    let starts = prefix_starts(counts);
    rep.n = n;
    rep.orig_ptr = orig_ptr;
    rep.base.resize(n, 0);
    init_literal_dict(&mut rep.dict);

    let t0 = if measure_phases {
        Some(std::time::Instant::now())
    } else {
        None
    };

    // Step 1: Extract maximal L-runs in one sequential scan over `l`
    scratch.runs.clear();
    scratch.d1_counts = [0u32; 256];
    {
        let mut bpos = starts;
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            let len = (j - i) as u32;
            let v_lo = bpos[b as usize];
            bpos[b as usize] += len;
            scratch.d1_counts[b as usize] += 1;
            scratch.runs.push(LRun {
                u_lo: i as u32,
                len,
                v_lo,
                byte: b,
            });
            i = j;
        }
    }
    let runs_len = scratch.runs.len();
    stats.runs_count = runs_len as u64;

    if let Some(ts) = t0 {
        stats.t_runs_ns = ts.elapsed().as_nanos() as u64;
    }
    let t1 = if measure_phases {
        Some(std::time::Instant::now())
    } else {
        None
    };

    // Step 2: Initialize `base` from depth-1 runs as linear ramps
    for &r in &scratch.runs {
        let tag = u32::from(r.byte) << 20;
        let s0 = r.v_lo as usize;
        let d0 = r.u_lo;
        for j in 0..r.len as usize {
            rep.base[s0 + j] = tag | (d0 + j as u32);
        }
    }
    stats.base_ramp_writes += n as u64;

    let stitch_plan = plan_stitch_from_depth1(&rep.base, orig_ptr, prog.max_k, min_multilane_n);

    if let Some(ts) = t1 {
        stats.t_d1_ns = ts.elapsed().as_nanos() as u64;
    }

    // Entropy guard: bail before Weiner expansion on high-entropy random blocks
    if (runs_len as u64) * 1000 > u64::from(prog.bail_r_milli) * (n as u64) || prog.max_k < 2 {
        stats.bailed_entropy = true;
        let t_st = if measure_phases {
            Some(std::time::Instant::now())
        } else {
            None
        };
        apply_stitch_plan(rep, stitch_plan);
        if let Some(ts) = t_st {
            stats.t_stitch_ns = ts.elapsed().as_nanos() as u64;
        }
        stats.peak_scratch_bytes = runs_len * std::mem::size_of::<LRun>();
        return stats;
    }

    let t2 = if measure_phases {
        Some(std::time::Instant::now())
    } else {
        None
    };

    // Step 3: Populate depth-1 segments directly into single flat `segs_arena`
    scratch.segs_arena.clear();
    scratch
        .segs_arena
        .resize(runs_len, CompactSeg { dst_lo: 0, len: 0 });
    let mut off = 0u32;
    for c in 0..256 {
        scratch.d1_offsets[c] = off;
        off += scratch.d1_counts[c];
    }
    let mut d1_cur = scratch.d1_offsets;
    for &r in &scratch.runs {
        let idx = d1_cur[r.byte as usize] as usize;
        d1_cur[r.byte as usize] += 1;
        scratch.segs_arena[idx] = CompactSeg {
            dst_lo: r.u_lo,
            len: r.len,
        };
    }

    scratch.cur_words.clear();
    for c in 0..256 {
        let cnt = counts[c];
        if cnt >= prog.tau {
            let mut word = [0u8; 15];
            word[0] = c as u8;
            scratch.cur_words.push(ActiveWord {
                lo: starts[c],
                len_occ: cnt,
                word,
                seg_start: scratch.d1_offsets[c],
                seg_cnt: scratch.d1_counts[c],
            });
        }
    }

    scratch.cands.clear();
    let mut touched = Vec::with_capacity(256);
    let mut touched_flag = [false; 256];
    let mut keep_flag = [false; 256];
    let mut child_occ = [0u32; 256];
    let mut child_rc = [0u32; 256];
    let mut child_hc = [0u32; 256];
    let mut child_src_lo = [0u32; 256];
    let mut write_cursor = [0usize; 256];

    let n_u32 = n as u32;
    let r_total_u32 = runs_len as u32;

    for depth in 2..=prog.max_k {
        if scratch.cur_words.is_empty() {
            break;
        }
        for c in 0..256 {
            scratch.b_words[c].clear();
        }
        let mut r_idx = 0usize;
        let cur_len = scratch.cur_words.len();

        for wi in 0..cur_len {
            let aw = scratch.cur_words[wi];
            stats.nodes_expanded += 1;
            let i_lo = aw.lo;
            let i_hi = i_lo + aw.len_occ;
            let runs = &scratch.runs;

            if r_idx < runs_len && runs[r_idx].u_lo + runs[r_idx].len <= i_lo {
                let mut step = 1usize;
                while r_idx + step < runs_len
                    && runs[r_idx + step].u_lo + runs[r_idx + step].len <= i_lo
                {
                    r_idx += step;
                    step <<= 1;
                }
                let mut lo_b = r_idx;
                let mut hi_b = (r_idx + step).min(runs_len);
                while lo_b < hi_b {
                    let mid = lo_b + (hi_b - lo_b) / 2;
                    if runs[mid].u_lo + runs[mid].len <= i_lo {
                        lo_b = mid + 1;
                    } else {
                        hi_b = mid;
                    }
                }
                r_idx = lo_b;
            }

            // PASS A (Theorem 1 Non-Materialising Pre-Score): 4 KiB L1d arrays, ZERO CompactSeg writes
            touched.clear();
            let seg_base = aw.seg_start as usize;
            let num_segs = aw.seg_cnt as usize;
            let mut si = 0usize;
            let mut cur_bp = if num_segs > 1 {
                i_lo + scratch.segs_arena[seg_base].len
            } else {
                i_hi
            };
            let mut ri = r_idx;
            let mut r_u = 0u32;

            while ri < runs_len {
                let r = runs[ri];
                if r.u_lo >= i_hi {
                    break;
                }
                let clip_lo = r.u_lo.max(i_lo);
                let r_end_full = r.u_lo + r.len;
                let clip_hi = r_end_full.min(i_hi);
                if clip_lo < clip_hi {
                    r_u += 1;
                    let c = r.byte as usize;
                    if !touched_flag[c] {
                        touched_flag[c] = true;
                        touched.push(c);
                        child_occ[c] = 0;
                        child_rc[c] = 0;
                        child_hc[c] = 0;
                        child_src_lo[c] = r.v_lo + (clip_lo - r.u_lo);
                    }
                    child_occ[c] += clip_hi - clip_lo;
                    child_rc[c] += 1;

                    while si + 1 < num_segs && cur_bp < clip_hi {
                        child_hc[c] += 1;
                        si += 1;
                        cur_bp += scratch.segs_arena[seg_base + si].len;
                    }
                    if si + 1 < num_segs && cur_bp == clip_hi {
                        si += 1;
                        cur_bp += scratch.segs_arena[seg_base + si].len;
                    }
                }
                ri += 1;
            }
            let r_end_idx = ri;
            stats.prescore_ops += u64::from(r_u) + (num_segs as u64);

            // Evaluate symbolic ExpandGate BEFORE allocating or writing any CompactSeg
            let mut kept_segs_total = 0usize;
            let mut any_kept = false;
            for &c in &touched {
                stats.children_seen += 1;
                let occ = child_occ[c];
                let rc = child_rc[c];
                let hc = child_hc[c];
                let mc = rc + hc; // Theorem 1 exact segment count
                let feat = ChildFeatures {
                    k: depth as u8,
                    occ,
                    r_c: rc,
                    h_c: hc,
                    m_c: mc,
                    parent_occ: aw.len_occ,
                    m_parent: aw.seg_cnt,
                    r_u,
                    n: n_u32,
                    r_total: r_total_u32,
                };
                if occ >= prog.tau && prog.gate.eval(&feat) {
                    keep_flag[c] = true;
                    any_kept = true;
                    kept_segs_total += mc as usize;
                    stats.children_kept += 1;
                } else {
                    keep_flag[c] = false;
                    stats.children_pruned += 1;
                    stats.segs_pruned += u64::from(mc);
                }
            }

            // PASS B (Exact Zero-Copy Single-Arena Materialisation for kept children only)
            if any_kept {
                let arena_base = scratch.segs_arena.len();
                scratch.segs_arena.resize(
                    arena_base + kept_segs_total,
                    CompactSeg { dst_lo: 0, len: 0 },
                );
                let mut cur_off = arena_base;
                for &c in &touched {
                    if keep_flag[c] {
                        let mc = child_rc[c] + child_hc[c];
                        write_cursor[c] = cur_off;
                        let mut nw = [0u8; 15];
                        nw[0] = c as u8;
                        nw[1..depth].copy_from_slice(&aw.word[..depth - 1]);
                        let cand = Cand {
                            lo: child_src_lo[c],
                            len_occ: child_occ[c],
                            word: nw,
                            word_len: depth as u8,
                            seg_start: cur_off as u32,
                            seg_cnt: mc,
                            r_c: child_rc[c],
                            h_c: child_hc[c],
                        };
                        scratch.cands.push(cand);
                        if depth < prog.max_k {
                            scratch.b_words[c].push(ActiveWord {
                                lo: cand.lo,
                                len_occ: cand.len_occ,
                                word: cand.word,
                                seg_start: cand.seg_start,
                                seg_cnt: cand.seg_cnt,
                            });
                        }
                        cur_off += mc as usize;
                    }
                }
                stats.segs_materialized += kept_segs_total as u64;

                let mut s_i = seg_base;
                let mut cur_s_lo = i_lo;
                let mut x = i_lo;
                let mut r_j = r_idx;
                while x < i_hi {
                    let s = scratch.segs_arena[s_i];
                    let s_hi = cur_s_lo + s.len;
                    let r = scratch.runs[r_j];
                    let r_hi = r.u_lo + r.len;
                    let x_end = s_hi.min(r_hi).min(i_hi);
                    let c = r.byte as usize;
                    if keep_flag[c] {
                        let piece_len = x_end - x;
                        let dst_idx = write_cursor[c];
                        scratch.segs_arena[dst_idx] = CompactSeg {
                            dst_lo: s.dst_lo + (x - cur_s_lo),
                            len: piece_len,
                        };
                        write_cursor[c] = dst_idx + 1;
                    }
                    x = x_end;
                    if x == s_hi {
                        cur_s_lo = s_hi;
                        s_i += 1;
                    }
                    if x == r_hi {
                        r_j += 1;
                    }
                }
            }

            for &c in &touched {
                touched_flag[c] = false;
                keep_flag[c] = false;
            }
            if r_end_idx > r_idx {
                r_idx = r_end_idx - 1;
            }
        }

        scratch.cur_words.clear();
        if depth < prog.max_k {
            for c in 0..256 {
                scratch.cur_words.extend_from_slice(&scratch.b_words[c]);
            }
        }
    }

    if let Some(ts) = t2 {
        stats.t_weiner_ns = ts.elapsed().as_nanos() as u64;
    }
    let t3 = if measure_phases {
        Some(std::time::Instant::now())
    } else {
        None
    };

    // Step 4: Select top `dict_budget` words using symbolic `DictScore` & monotone ramp fill (Thm 6)
    let max_shortcuts = prog.dict_budget.min(MAX_ONLINE_DICT - 256);
    let mut order: Vec<(u64, usize)> = scratch
        .cands
        .iter()
        .enumerate()
        .map(|(idx, c)| {
            (
                prog.score
                    .score(c.len_occ, c.word_len, c.r_c, c.h_c, c.seg_cnt),
                idx,
            )
        })
        .collect();
    if order.len() > max_shortcuts {
        order.select_nth_unstable_by(max_shortcuts, |a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        order.truncate(max_shortcuts);
    }
    order.sort_unstable_by(|a, b| {
        scratch.cands[a.1]
            .word_len
            .cmp(&scratch.cands[b.1].word_len)
            .then(b.0.cmp(&a.0))
    });

    for &(_, ci) in &order {
        if rep.dict.len() >= MAX_ONLINE_DICT {
            break;
        }
        let wid = rep.dict.len();
        let c = scratch.cands[ci];
        let mut slot = Slot16 {
            len: c.word_len,
            bytes: [0u8; 15],
        };
        slot.bytes[..c.word_len as usize].copy_from_slice(&c.word[..c.word_len as usize]);
        rep.dict.push(slot);
        let tag = (wid as u32) << 20;
        let segs = &scratch.segs_arena[c.seg_start as usize..(c.seg_start + c.seg_cnt) as usize];
        let mut s_cur = c.lo as usize;
        for &seg in segs {
            let d0 = seg.dst_lo;
            let len = seg.len as usize;
            for j in 0..len {
                rep.base[s_cur + j] = tag | (d0 + j as u32);
            }
            s_cur += len;
        }
        stats.base_ramp_writes += u64::from(c.len_occ);
    }
    stats.dict_words_selected = (rep.dict.len() - 256) as u64;

    if let Some(ts) = t3 {
        stats.t_select_fill_ns = ts.elapsed().as_nanos() as u64;
    }
    let t4 = if measure_phases {
        Some(std::time::Instant::now())
    } else {
        None
    };

    // Step 5: Apply Theorem 7 predecessor-guarded multi-lane stitching
    apply_stitch_plan(rep, stitch_plan);

    if let Some(ts) = t4 {
        stats.t_stitch_ns = ts.elapsed().as_nanos() as u64;
    }

    stats.peak_scratch_bytes = scratch.runs.len() * std::mem::size_of::<LRun>()
        + scratch.segs_arena.len() * std::mem::size_of::<CompactSeg>()
        + scratch.cands.len() * std::mem::size_of::<Cand>()
        + scratch.cur_words.len() * std::mem::size_of::<ActiveWord>()
        + order.len() * std::mem::size_of::<(u64, usize)>();

    stats
}

/// Unified DSL builder dispatching by `prog.rep`.
pub fn build_dsl_program(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    prog: DslProgram,
    scratch: &mut PrescoreScratch,
    rep: &mut HybridRep,
    min_multilane_n: usize,
    measure_phases: bool,
) -> BuildStats {
    let n = l.len();
    match prog.rep {
        RepMode::FlPrescoreWeiner => {
            rep.use_lf = false;
            build_prescore_weiner(
                l,
                counts,
                orig_ptr,
                prog,
                scratch,
                &mut rep.fl,
                min_multilane_n,
                measure_phases,
            )
        }
        RepMode::LfHot2 => {
            rep.use_lf = true;
            build_v6b_lf2_runopt(
                l,
                counts,
                orig_ptr,
                LF_LANES_8,
                &mut scratch.lf_scratch,
                &mut rep.lf,
                min_multilane_n,
            );
            BuildStats {
                used_lf_rep: true,
                peak_scratch_bytes: scratch.lf_scratch.last_peak_scratch,
                dict_words_selected: scratch.lf_scratch.last_dict_shortcuts as u64,
                bailed_entropy: scratch.lf_scratch.last_bailed_guard,
                ..Default::default()
            }
        }
        RepMode::AdaptiveDispatch { r_over_n_milli } => {
            let mut r_est = if n > 0 { 1u64 } else { 0 };
            let sample_len = n.min(32_768);
            for i in 1..sample_len {
                if l[i] != l[i - 1] {
                    r_est += 1;
                }
            }
            if r_est * 1000 <= u64::from(r_over_n_milli) * (sample_len as u64) {
                rep.use_lf = false;
                build_prescore_weiner(
                    l,
                    counts,
                    orig_ptr,
                    prog,
                    scratch,
                    &mut rep.fl,
                    min_multilane_n,
                    measure_phases,
                )
            } else {
                rep.use_lf = true;
                build_v6b_lf2_runopt(
                    l,
                    counts,
                    orig_ptr,
                    LF_LANES_8,
                    &mut scratch.lf_scratch,
                    &mut rep.lf,
                    min_multilane_n,
                );
                BuildStats {
                    used_lf_rep: true,
                    peak_scratch_bytes: scratch.lf_scratch.last_peak_scratch,
                    dict_words_selected: scratch.lf_scratch.last_dict_shortcuts as u64,
                    bailed_entropy: scratch.lf_scratch.last_bailed_guard,
                    ..Default::default()
                }
            }
        }
    }
}

pub fn consume_hybrid_rep(
    rep: &HybridRep,
    fl_scratch: &mut OnlineConsumerScratch,
    lf_scratch: &mut LfConsumerScratch,
    out: &mut Vec<u8>,
) {
    if rep.use_lf {
        consume_lf_multilane::<8>(&rep.lf, lf_scratch, out);
    } else {
        consume_online_4lane(&rep.fl, fl_scratch, out);
    }
}

/// Exact structural visit counter (runs 1-lane walk on the built rep without modifying timing hot loops).
pub fn count_rep_visits(rep: &HybridRep) -> (u64, u64) {
    if rep.use_lf {
        let n = rep.lf.n;
        let base = &rep.lf.base;
        let dict = &rep.lf.dict_u32;
        let mut x = rep.lf.orig_ptr;
        let mut emitted = 0usize;
        let mut visits = 0u64;
        let mut short_bytes = 0u64;
        while emitted < n {
            let mut e = base[x];
            if (e & STOP_BIT) != 0 {
                let idx = (e & ROW_MASK_20) as usize;
                e = rep.lf.orig_entries[idx];
            }
            let wid = ((e >> 20) & 0x7FF) as usize;
            x = (e & ROW_MASK_20) as usize;
            let raw_len = if rep.lf.is_k2_only {
                ((dict[wid] >> 16) & 0xFF) as usize
            } else {
                rep.lf.dict[wid].len as usize
            };
            debug_assert!(raw_len >= 1);
            let len = raw_len.min(n - emitted);
            emitted += len;
            visits += 1;
            if len > 1 {
                short_bytes += len as u64;
            }
        }
        (visits, short_bytes)
    } else {
        let n = rep.fl.n;
        let base = &rep.fl.base;
        let dict = &rep.fl.dict;
        let mut x = rep.fl.orig_ptr;
        let mut emitted = 0usize;
        let mut visits = 0u64;
        let mut short_bytes = 0u64;
        while emitted < n {
            let mut e = base[x];
            if (e & STOP_BIT) != 0 {
                let idx = (e & ROW_MASK_20) as usize;
                e = rep.fl.orig_entries[idx];
            }
            let wid = ((e >> 20) & 0x7FF) as usize;
            x = (e & ROW_MASK_20) as usize;
            let len = (dict[wid].len as usize).min(n - emitted);
            emitted += len;
            visits += 1;
            if len > 1 {
                short_bytes += len as u64;
            }
        }
        (visits, short_bytes)
    }
}

/// Oracle record for one Weiner child `cu` on a training block, used by Bongard selector induction.
#[derive(Clone, Debug)]
pub struct TrainChildRecord {
    pub blk_idx: usize,
    pub n: u32,
    pub r_total: u32,
    pub k: u8,
    pub occ: u32,
    pub r_c: u32,
    pub h_c: u32,
    pub m_c: u32,
    pub parent_occ: u32,
    pub m_parent: u32,
    pub r_u: u32,
    pub in_top_d: bool,
    pub subtree_in_top_d: bool,
    pub subtree_segs: u32,
    pub subtree_gain: u64,
}

/// Exact oracle dumper for Bongard induction on training blocks ONLY.
pub fn extract_train_child_oracle(
    l: &[u8],
    counts: &[u32; 256],
    blk_idx: usize,
    max_k: usize,
    tau: u32,
    dict_budget: usize,
) -> Vec<TrainChildRecord> {
    let n = l.len();
    let starts = prefix_starts(counts);
    let mut runs: Vec<LRun> = Vec::new();
    let mut d1_counts = [0u32; 256];
    {
        let mut bpos = starts;
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            let len = (j - i) as u32;
            let v_lo = bpos[b as usize];
            bpos[b as usize] += len;
            d1_counts[b as usize] += 1;
            runs.push(LRun {
                u_lo: i as u32,
                len,
                v_lo,
                byte: b,
            });
            i = j;
        }
    }
    let runs_len = runs.len();
    let mut segs_arena = vec![CompactSeg { dst_lo: 0, len: 0 }; runs_len];
    let mut d1_offsets = [0u32; 256];
    let mut off = 0u32;
    for c in 0..256 {
        d1_offsets[c] = off;
        off += d1_counts[c];
    }
    let mut d1_cur = d1_offsets;
    for &r in &runs {
        let idx = d1_cur[r.byte as usize] as usize;
        d1_cur[r.byte as usize] += 1;
        segs_arena[idx] = CompactSeg {
            dst_lo: r.u_lo,
            len: r.len,
        };
    }

    struct NodeMeta {
        parent_node: Option<usize>,
        lo: u32,
        occ: u32,
        k: u8,
        seg_start: u32,
        m_c: u32,
        r_c: u32,
        h_c: u32,
        parent_occ: u32,
        m_parent: u32,
        r_u: u32,
    }

    let mut nodes: Vec<NodeMeta> = Vec::new();
    let mut cur_ids: Vec<usize> = Vec::new();
    for c in 0..256 {
        if counts[c] >= tau {
            let id = nodes.len();
            nodes.push(NodeMeta {
                parent_node: None,
                lo: starts[c],
                occ: counts[c],
                k: 1,
                seg_start: d1_offsets[c],
                m_c: d1_counts[c],
                r_c: d1_counts[c],
                h_c: 0,
                parent_occ: n as u32,
                m_parent: 1,
                r_u: runs_len as u32,
            });
            cur_ids.push(id);
        }
    }

    let mut b_ids: Vec<Vec<usize>> = vec![Vec::new(); 256];
    let mut touched = Vec::with_capacity(256);
    let mut touched_flag = [false; 256];
    let mut child_occ = [0u32; 256];
    let mut child_rc = [0u32; 256];
    let mut child_hc = [0u32; 256];
    let mut child_src_lo = [0u32; 256];
    let mut write_cursor = [0usize; 256];

    for depth in 2..=max_k {
        if cur_ids.is_empty() {
            break;
        }
        for c in 0..256 {
            b_ids[c].clear();
        }
        let mut r_idx = 0usize;
        for &pid in &cur_ids {
            let i_lo = nodes[pid].lo;
            let p_occ = nodes[pid].occ;
            let i_hi = i_lo + p_occ;
            let seg_base = nodes[pid].seg_start as usize;
            let num_segs = nodes[pid].m_c as usize;

            if r_idx < runs_len && runs[r_idx].u_lo + runs[r_idx].len <= i_lo {
                let mut step = 1usize;
                while r_idx + step < runs_len
                    && runs[r_idx + step].u_lo + runs[r_idx + step].len <= i_lo
                {
                    r_idx += step;
                    step <<= 1;
                }
                let mut lo_b = r_idx;
                let mut hi_b = (r_idx + step).min(runs_len);
                while lo_b < hi_b {
                    let mid = lo_b + (hi_b - lo_b) / 2;
                    if runs[mid].u_lo + runs[mid].len <= i_lo {
                        lo_b = mid + 1;
                    } else {
                        hi_b = mid;
                    }
                }
                r_idx = lo_b;
            }

            touched.clear();
            let mut si = 0usize;
            let mut cur_bp = if num_segs > 1 {
                i_lo + segs_arena[seg_base].len
            } else {
                i_hi
            };
            let mut ri = r_idx;
            let mut r_u = 0u32;
            while ri < runs_len {
                let r = runs[ri];
                if r.u_lo >= i_hi {
                    break;
                }
                let clip_lo = r.u_lo.max(i_lo);
                let clip_hi = (r.u_lo + r.len).min(i_hi);
                if clip_lo < clip_hi {
                    r_u += 1;
                    let c = r.byte as usize;
                    if !touched_flag[c] {
                        touched_flag[c] = true;
                        touched.push(c);
                        child_occ[c] = 0;
                        child_rc[c] = 0;
                        child_hc[c] = 0;
                        child_src_lo[c] = r.v_lo + (clip_lo - r.u_lo);
                    }
                    child_occ[c] += clip_hi - clip_lo;
                    child_rc[c] += 1;
                    while si + 1 < num_segs && cur_bp < clip_hi {
                        child_hc[c] += 1;
                        si += 1;
                        cur_bp += segs_arena[seg_base + si].len;
                    }
                    if si + 1 < num_segs && cur_bp == clip_hi {
                        si += 1;
                        cur_bp += segs_arena[seg_base + si].len;
                    }
                }
                ri += 1;
            }
            let r_end_idx = ri;

            let mut kept_segs = 0usize;
            let mut any_kept = false;
            for &c in &touched {
                if child_occ[c] >= tau {
                    kept_segs += (child_rc[c] + child_hc[c]) as usize;
                    any_kept = true;
                }
            }
            if any_kept {
                let arena_base = segs_arena.len();
                segs_arena.resize(arena_base + kept_segs, CompactSeg { dst_lo: 0, len: 0 });
                let mut cur_off = arena_base;
                for &c in &touched {
                    if child_occ[c] >= tau {
                        let mc = child_rc[c] + child_hc[c];
                        write_cursor[c] = cur_off;
                        let cid = nodes.len();
                        nodes.push(NodeMeta {
                            parent_node: Some(pid),
                            lo: child_src_lo[c],
                            occ: child_occ[c],
                            k: depth as u8,
                            seg_start: cur_off as u32,
                            m_c: mc,
                            r_c: child_rc[c],
                            h_c: child_hc[c],
                            parent_occ: p_occ,
                            m_parent: num_segs as u32,
                            r_u,
                        });
                        if depth < max_k {
                            b_ids[c].push(cid);
                        }
                        cur_off += mc as usize;
                    }
                }
                let mut s_i = seg_base;
                let mut cur_s_lo = i_lo;
                let mut x = i_lo;
                let mut r_j = r_idx;
                while x < i_hi {
                    let s = segs_arena[s_i];
                    let s_hi = cur_s_lo + s.len;
                    let r = runs[r_j];
                    let r_hi = r.u_lo + r.len;
                    let x_end = s_hi.min(r_hi).min(i_hi);
                    let c = r.byte as usize;
                    if child_occ[c] >= tau {
                        let dst_idx = write_cursor[c];
                        segs_arena[dst_idx] = CompactSeg {
                            dst_lo: s.dst_lo + (x - cur_s_lo),
                            len: x_end - x,
                        };
                        write_cursor[c] = dst_idx + 1;
                    }
                    x = x_end;
                    if x == s_hi {
                        cur_s_lo = s_hi;
                        s_i += 1;
                    }
                    if x == r_hi {
                        r_j += 1;
                    }
                }
            }
            for &c in &touched {
                touched_flag[c] = false;
            }
            if r_end_idx > r_idx {
                r_idx = r_end_idx - 1;
            }
        }
        cur_ids.clear();
        if depth < max_k {
            for c in 0..256 {
                cur_ids.extend_from_slice(&b_ids[c]);
            }
        }
    }

    let mut cand_scores: Vec<(u64, usize)> = nodes
        .iter()
        .enumerate()
        .filter(|(_, nd)| nd.k >= 2)
        .map(|(idx, nd)| (u64::from(nd.occ) * u64::from(nd.k - 1), idx))
        .collect();
    let cap = dict_budget.min(MAX_ONLINE_DICT - 256);
    if cand_scores.len() > cap {
        cand_scores.select_nth_unstable_by(cap, |a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        cand_scores.truncate(cap);
    }
    let mut in_top = vec![false; nodes.len()];
    for &(_, idx) in &cand_scores {
        in_top[idx] = true;
    }

    let mut sub_in = in_top.clone();
    let mut sub_segs: Vec<u32> = nodes.iter().map(|nd| nd.m_c).collect();
    let mut sub_gain: Vec<u64> = nodes
        .iter()
        .enumerate()
        .map(|(i, nd)| {
            if in_top[i] {
                u64::from(nd.occ) * u64::from(nd.k.saturating_sub(1))
            } else {
                0
            }
        })
        .collect();
    for i in (0..nodes.len()).rev() {
        if let Some(p) = nodes[i].parent_node {
            sub_in[p] |= sub_in[i];
            sub_segs[p] = sub_segs[p].saturating_add(sub_segs[i]);
            sub_gain[p] = sub_gain[p].saturating_add(sub_gain[i]);
        }
    }

    nodes
        .iter()
        .enumerate()
        .filter(|(_, nd)| nd.k >= 2)
        .map(|(i, nd)| TrainChildRecord {
            blk_idx,
            n: n as u32,
            r_total: runs_len as u32,
            k: nd.k,
            occ: nd.occ,
            r_c: nd.r_c,
            h_c: nd.h_c,
            m_c: nd.m_c,
            parent_occ: nd.parent_occ,
            m_parent: nd.m_parent,
            r_u: nd.r_u,
            in_top_d: in_top[i],
            subtree_in_top_d: sub_in[i],
            subtree_segs: sub_segs[i],
            subtree_gain: sub_gain[i],
        })
        .collect()
}

/// Re-export `#2264` controls for apples-to-apples confirmation runs.
pub fn run_ctrl_v4(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    scratch: &mut PrescoreScratch,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
) {
    build_v4_weiner_runspace(
        l,
        counts,
        orig_ptr,
        6,
        4,
        &mut scratch.v4_scratch,
        rep,
        min_multilane_n,
    );
}

pub fn run_ctrl_fl4(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    _scratch: &mut PrescoreScratch,
    rep: &mut OnlineUnified16,
    min_multilane_n: usize,
) {
    build_ctrl_fl_online(l, counts, orig_ptr, rep, min_multilane_n);
}

pub fn run_ctrl_lf8(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    _scratch: &mut PrescoreScratch,
    rep: &mut OnlineLfUnified16,
    min_multilane_n: usize,
) {
    build_ctrl_lf_online(l, counts, orig_ptr, LF_LANES_8, rep, min_multilane_n);
}

pub fn run_ctrl_v6b(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: usize,
    scratch: &mut PrescoreScratch,
    rep: &mut OnlineLfUnified16,
    min_multilane_n: usize,
) {
    build_v6b_lf2_runopt(
        l,
        counts,
        orig_ptr,
        LF_LANES_8,
        &mut scratch.lf_scratch,
        rep,
        min_multilane_n,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xorshift64(mut x: u64) -> u64 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }

    fn reference_walk(l: &[u8], orig_ptr: usize) -> Vec<u8> {
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        let mut starts = prefix_starts(&counts);
        let mut lf = vec![0usize; n];
        for (y, &b) in l.iter().enumerate() {
            lf[y] = starts[b as usize] as usize;
            starts[b as usize] += 1;
        }
        let mut fl = vec![0usize; n];
        for (y, &x) in lf.iter().enumerate() {
            fl[x] = y;
        }
        let mut out = vec![0u8; n];
        let mut cur = orig_ptr;
        for slot in &mut out {
            let nxt = fl[cur];
            *slot = l[nxt];
            cur = nxt;
        }
        out
    }

    #[test]
    fn test_exhaustive_binary_and_seeded_multicycle_exactness() {
        let mut scratch = PrescoreScratch::new();
        let mut rep = HybridRep::new();
        let mut fl_sc = OnlineConsumerScratch::default();
        let mut lf_sc = LfConsumerScratch::default();
        let mut out = Vec::new();

        let progs = [
            DslProgram {
                rep: RepMode::FlPrescoreWeiner,
                gate: ExpandGate::ALWAYS,
                score: DictScore::GainOnly,
                max_k: 6,
                tau: 2,
                dict_budget: 1792,
                bail_r_milli: 1001,
            },
            DslProgram {
                rep: RepMode::FlPrescoreWeiner,
                gate: ExpandGate {
                    c1: GateAtom::KappaGte(2, 1),
                    c2: GateAtom::HcLteRcRatio(1, 1),
                },
                score: DictScore::GainKappaBlend(4),
                max_k: 6,
                tau: 2,
                dict_budget: 1792,
                bail_r_milli: 1001,
            },
            DslProgram {
                rep: RepMode::AdaptiveDispatch {
                    r_over_n_milli: 200,
                },
                gate: ExpandGate {
                    c1: GateAtom::DepthKappaGte(3, 3, 1),
                    c2: GateAtom::Always,
                },
                score: DictScore::GainMinusAlphaSeg(4),
                max_k: 6,
                tau: 2,
                dict_budget: 1792,
                bail_r_milli: 1001,
            },
        ];

        // 1. All 510 binary L (n=1..8)
        for n in 1..=8usize {
            for mask in 0..(1usize << n) {
                let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                let mut counts = [0u32; 256];
                for &b in &l {
                    counts[b as usize] += 1;
                }
                let expected = reference_walk(&l, 0);
                for &p in &progs {
                    build_dsl_program(&l, &counts, 0, p, &mut scratch, &mut rep, 4, false);
                    consume_hybrid_rep(&rep, &mut fl_sc, &mut lf_sc, &mut out);
                    assert_eq!(out, expected, "binary fail n={n} mask={mask} prog={p:?}");
                }
            }
        }

        // 2. 300 seeded multicycle, periodic, fixed-point & run-heavy arrays up to n=4096
        let mut rng = 0x2026_1202_u64;
        for idx in 0..300usize {
            rng = xorshift64(rng);
            let n = if idx < 100 {
                16 + (rng as usize % 256)
            } else {
                2048 + (rng as usize % 2048)
            };
            rng = xorshift64(rng);
            let alpha = match idx % 5 {
                0 => 2,
                1 => 4,
                2 => 16,
                3 => 64,
                _ => 256,
            };
            let mut l = Vec::with_capacity(n);
            if idx % 4 == 0 {
                let per = 2 + (rng as usize % 17);
                let mut pat = Vec::with_capacity(per);
                for _ in 0..per {
                    rng = xorshift64(rng);
                    pat.push((rng as usize % alpha) as u8);
                }
                for i in 0..n {
                    l.push(pat[i % per]);
                }
            } else {
                while l.len() < n {
                    rng = xorshift64(rng);
                    let b = (rng as usize % alpha) as u8;
                    let rl = if idx % 3 == 0 {
                        1 + (rng as usize % 12)
                    } else {
                        1
                    };
                    for _ in 0..rl.min(n - l.len()) {
                        l.push(b);
                    }
                }
            }
            let mut counts = [0u32; 256];
            for &b in &l {
                counts[b as usize] += 1;
            }
            rng = xorshift64(rng);
            let orig_ptr = (rng as usize) % n;
            let expected = reference_walk(&l, orig_ptr);
            for &p in &progs {
                build_dsl_program(&l, &counts, orig_ptr, p, &mut scratch, &mut rep, 64, false);
                consume_hybrid_rep(&rep, &mut fl_sc, &mut lf_sc, &mut out);
                assert_eq!(out, expected, "seeded fail idx={idx} n={n} prog={p:?}");
            }
        }
    }
}
