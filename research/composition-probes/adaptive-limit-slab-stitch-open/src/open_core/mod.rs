#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` OpenCells kernel built atop `#2360`'s
//! `V2b_L16_S8_E2a_W4` (`Slot4` `OutQ16` + zero-heap `OverlaidAos6` endpoint + `W4` bounded-slab
//! walk), adding:
//! - **M1 (`per-byte-adaptive-open-limit`):** sub-16 uniform `LIMIT` (`L <= 16`) and per-byte
//!   adaptive `LIMIT[c] <= 16` (`[u8; 256]` L1d table), using the zero-overflow `FOLD_CHUNK = 1008`
//!   `Slot4` fast path.
//! - **M2 (`unpermuted-slab-rle1-crc-assembly`):** `EmitMode::FusedSlabRleCrc` bypassing both
//!   `lanes.rs` full-block `copy_within` stitch passes via `SliceRleCrcAssembler`.

#[allow(dead_code)]
mod endpoint;
pub mod lanes;
#[allow(
    dead_code,
    clippy::chunks_exact_to_as_chunks,
    clippy::manual_is_multiple_of
)]
mod outq;

pub use lanes::EmitMode;
use mibz2::{crc, rle, ErrorKind, Kernels};

pub const INLINE: usize = 16;
const LONG: u8 = u8::MAX;

const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M_16: u32 = 256_000;
const DENSE_STRIPS: usize = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdaptiveRule {
    /// Lower `L[c]` to `lo` for bytes whose chunk-0 medium-run share `(lo+1..=hi)` exceeds
    /// threshold; otherwise `hi`. Zero hardcoded byte identities.
    MediumLeverage { lo: u8, hi: u8, min_med_rows: u32 },
    /// Per-byte greedy leverage: pick `L[c] in {lo, mid, hi}` minimizing `retained + alpha * strips`
    /// estimated from chunk 0's run-width histogram (`alpha` = strip weight in rows).
    CostModel { lo: u8, mid: u8, hi: u8, alpha: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum LimitPolicy {
    Uniform(u8),
    PerByte([u8; 256]),
    AdaptiveChunk0(AdaptiveRule),
}

impl LimitPolicy {
    #[inline]
    pub fn max_limit(self) -> u32 {
        match self {
            LimitPolicy::Uniform(l) => u32::from(l),
            LimitPolicy::PerByte(t) => u32::from(t.into_iter().max().unwrap_or(16)),
            LimitPolicy::AdaptiveChunk0(AdaptiveRule::MediumLeverage { hi, .. }) => u32::from(hi),
            LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel { hi, .. }) => u32::from(hi),
        }
    }

    #[inline]
    pub fn min_limit(self) -> u32 {
        match self {
            LimitPolicy::Uniform(l) => u32::from(l),
            LimitPolicy::PerByte(t) => u32::from(t.into_iter().min().unwrap_or(1)),
            LimitPolicy::AdaptiveChunk0(AdaptiveRule::MediumLeverage { lo, .. }) => u32::from(lo),
            LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel { lo, .. }) => u32::from(lo),
        }
    }

    pub fn label(self) -> String {
        match self {
            LimitPolicy::Uniform(l) => format!("U{l}"),
            LimitPolicy::PerByte(_) => "PB".to_string(),
            LimitPolicy::AdaptiveChunk0(AdaptiveRule::MediumLeverage {
                lo,
                hi,
                min_med_rows,
            }) => format!("A_ML_{lo}_{hi}_m{min_med_rows}"),
            LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel { lo, mid, hi, alpha }) => {
                format!("A_CM_{lo}_{mid}_{hi}_a{alpha}")
            }
        }
    }
}

/// Compute an online per-byte `limits: [u8; 256]` table directly from chunk 0's `maximal` runs
/// (already in L1d during `StreamOpenSink::ProbePrefix`). Zero extra pass over the block.
pub fn compute_adaptive_limits(prefix_runs: &[u32], rule: AdaptiveRule) -> [u8; 256] {
    match rule {
        AdaptiveRule::MediumLeverage {
            lo,
            hi,
            min_med_rows,
        } => {
            let mut med_rows = [0u32; 256];
            let mut med_strips = [0u32; 256];
            for &packed in prefix_runs {
                let c = (packed >> 24) as usize;
                let w = packed & 0x00FF_FFFF;
                if w > u32::from(lo) && w <= u32::from(hi) {
                    med_rows[c] += w;
                    med_strips[c] += 1;
                }
            }
            let mut limits = [hi; 256];
            for c in 0..256 {
                if med_rows[c] >= min_med_rows && med_strips[c] > 0 {
                    limits[c] = lo;
                }
            }
            limits
        }
        AdaptiveRule::CostModel { lo, mid, hi, alpha } => {
            // For each byte c, compare `cost(L) = retained_rows(w <= L) + alpha * strips(w > L)`
            // across candidate cutoffs `lo <= mid <= hi`.
            let mut r_lo = [0u32; 256];
            let mut s_lo = [0u32; 256];
            let mut r_mid = [0u32; 256];
            let mut s_mid = [0u32; 256];
            let mut r_hi = [0u32; 256];
            let mut s_hi = [0u32; 256];
            let (lo32, mid32, hi32) = (u32::from(lo), u32::from(mid), u32::from(hi));
            for &packed in prefix_runs {
                let c = (packed >> 24) as usize;
                let w = packed & 0x00FF_FFFF;
                if w <= lo32 {
                    r_lo[c] += w;
                    r_mid[c] += w;
                    r_hi[c] += w;
                } else if w <= mid32 {
                    s_lo[c] += 1;
                    r_mid[c] += w;
                    r_hi[c] += w;
                } else if w <= hi32 {
                    s_lo[c] += 1;
                    s_mid[c] += 1;
                    r_hi[c] += w;
                } else {
                    s_lo[c] += 1;
                    s_mid[c] += 1;
                    s_hi[c] += 1;
                }
            }
            let mut limits = [hi; 256];
            for c in 0..256 {
                let c_hi = r_hi[c] + alpha * s_hi[c];
                let c_mid = r_mid[c] + alpha * s_mid[c];
                let c_lo = r_lo[c] + alpha * s_lo[c];
                let mut best = hi;
                let mut best_cost = c_hi;
                if c_mid < best_cost {
                    best_cost = c_mid;
                    best = mid;
                }
                if c_lo < best_cost {
                    best = lo;
                }
                limits[c] = best;
            }
            limits
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenConfig {
    pub limit_policy: LimitPolicy,
    pub emit: EmitMode,
}

impl OpenConfig {
    /// Matched `#2360` `V2b_L16_S8_E2a_W4` control.
    pub const C1_V2B: Self = Self {
        limit_policy: LimitPolicy::Uniform(16),
        emit: EmitMode::StandardStitch,
    };

    pub fn label(self) -> String {
        format!("{}_{}", self.limit_policy.label(), self.emit.name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    #[inline]
    pub fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M_16.min((n as u64 * 27 / 100) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

#[inline]
pub fn open_cap(cap127_recs: usize, n: usize, p: u32) -> Option<Cap> {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        None
    } else if cap127_recs * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        Some(Cap::NONE)
    } else if cap127_recs * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(Cap::dense(n))
    } else {
        None
    }
}

#[derive(Default, Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Counts {
    pub open_nodes: usize,
    pub steps: usize,
    pub rules: usize,
    pub n: usize,
    pub runs: usize,
    pub retained: usize,
    pub thick: usize,
    pub bands: usize,
    pub words: usize,
    pub copies: usize,
    pub traced: usize,
    pub thick_area: usize,
    pub unit_work: usize,
    pub longest: usize,
    pub table_bytes: usize,
    pub spirals: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BlockCensus {
    pub n: usize,
    pub m: usize,
    pub ns: usize,
    pub words: usize,
    pub bands: usize,
    pub spelling_bytes: usize,
    pub inline_bytes: usize,
    pub edges_bytes: usize,
    pub lit_edges: usize,
    pub short_edges: usize,
    pub long_edges: usize,
    pub wide_fallback: bool,
}

#[derive(Clone, Copy)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

impl Strip {
    #[inline(always)]
    fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy)]
struct Band(u64);

impl Band {
    #[inline(always)]
    fn new(end: u32, dst: u32, code: u32) -> Self {
        debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn dst(self) -> u32 {
        ((self.0 >> 20) & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn code(self) -> u32 {
        (self.0 >> 40) as u32
    }
}

#[derive(Clone, Copy)]
pub struct First {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub mark_byte: u8,
    pub runs: usize,
}

impl Default for First {
    fn default() -> Self {
        First {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            mark_byte: 0,
            runs: 0,
        }
    }
}

fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

#[inline(always)]
fn split(
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    mut visit: impl FnMut(u8, u32, u32, bool),
) {
    let end = pos + width;
    if width > limit && (pos..end).contains(&p) {
        if pos < p {
            visit(c, pos, p - pos, false);
        }
        visit(c, p, 1, true);
        if p + 1 < end {
            visit(c, p + 1, end - p - 1, false);
        }
    } else {
        visit(c, pos, width, width <= limit);
    }
}

#[derive(Clone, Copy)]
#[allow(clippy::large_enum_variant)]
enum ActiveLimits {
    Uniform(u8),
    PerByte([u8; 256]),
}

impl ActiveLimits {
    #[inline(always)]
    fn for_byte(&self, c: u8) -> u32 {
        match self {
            ActiveLimits::Uniform(l) => u32::from(*l),
            ActiveLimits::PerByte(t) => u32::from(t[usize::from(c)]),
        }
    }
}

pub struct StreamPass<'a> {
    queues: outq::QueuesOf<'a, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    limits: ActiveLimits,
    max_lim: u32,
    p: u32,
    c: u8,
    pos: u32,
    width: u32,
    pub f: First,
}

pub struct StreamPassDone {
    pub f: First,
    pub ns: usize,
    pub over: bool,
    heads: outq::Heads,
}

impl<'a> StreamPass<'a> {
    pub fn from_parts(
        parts: StreamParts<'a>,
        p: u32,
        max_m: u32,
        cap_strips: usize,
        resolved_limits: ResolvedLimits,
    ) -> Self {
        let (limits, max_lim) = match resolved_limits {
            ResolvedLimits::Uniform(l) => {
                debug_assert!(l <= 16);
                (ActiveLimits::Uniform(l), u32::from(l))
            }
            ResolvedLimits::PerByte(t) => {
                let mx = t.iter().copied().max().unwrap_or(16);
                debug_assert!(mx <= 16);
                (ActiveLimits::PerByte(t), u32::from(mx))
            }
        };
        StreamPass {
            queues: outq::QueuesOf::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>::new(
                parts.out,
                parts.spill,
                max_m,
            ),
            edges: parts.edges,
            ns: 0,
            cap_strips,
            limits,
            max_lim,
            p,
            c: 0,
            pos: 0,
            width: 0,
            f: First::default(),
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3));
        self.edges.reserve_exact(need - self.edges.len());
        self.edges.resize(need, 0);
    }

    #[inline(always)]
    fn piece_slot8(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            if p.wrapping_sub(x) < w {
                self.f.mark = self.f.m + (p - x);
                self.f.mark_byte = c;
            }
            self.queues.push_slot8(a, self.f.m, w);
            self.f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    self.grow_edges(at);
                }
                let thin_a = self.queues.exact_thin_a(a);
                self.edges[at..at + 3].copy_from_slice(&[
                    x,
                    thin_a + self.f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
            }
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked_slot8(&mut self, c: u8, pos: u32, width: u32, p: u32, lim: u32) {
        split(c, pos, width, p, lim, |c, x, w, keep| {
            self.piece_slot8(c, x, w, keep, p)
        });
    }

    #[inline(always)]
    fn take_slot8(&mut self, c: u8, pos: u32, width: u32) {
        self.f.runs += 1;
        let lim = self.limits.for_byte(c);
        if width <= lim {
            self.piece_slot8(c, pos, width, true, self.p);
            return;
        }
        if self.p.wrapping_sub(pos) >= width {
            self.piece_slot8(c, pos, width, false, self.p);
        } else {
            self.take_marked_slot8(c, pos, width, self.p, lim);
        }
    }

    #[inline(always)]
    fn flush_pending_slot8(&mut self) {
        if self.width != 0 {
            let (c, pos, w) = (self.c, self.pos, self.width);
            self.pos += w;
            self.width = 0;
            self.take_slot8(c, pos, w);
        }
    }

    #[inline(always)]
    pub fn push_batch(&mut self, runs: &[u32], injective: bool) {
        if runs.is_empty() {
            return;
        }
        if !injective {
            self.push_batch_merging_slot8(runs);
            return;
        }
        if self.width != 0 {
            self.flush_pending_slot8();
        }
        let no_epoch = (self.f.m & 0xFFFF) + (runs.len() as u32) * self.max_lim < (1 << 16);
        let no_mark = if self.p < self.pos {
            true
        } else {
            let mut span = 0u32;
            for &pk in runs {
                span = span.wrapping_add(pk & 0x00FF_FFFF);
            }
            self.p.wrapping_sub(self.pos) >= span
        };
        match self.limits {
            ActiveLimits::Uniform(16) => match (no_mark, no_epoch) {
                (true, true) => self.push_u_nm_ne::<16>(runs),
                (true, false) => self.push_u_nm_ep::<16>(runs),
                (false, true) => self.push_u_mk_ne::<16>(runs),
                (false, false) => self.push_u_mk_ep::<16>(runs),
            },
            ActiveLimits::Uniform(12) => match (no_mark, no_epoch) {
                (true, true) => self.push_u_nm_ne::<12>(runs),
                (true, false) => self.push_u_nm_ep::<12>(runs),
                (false, true) => self.push_u_mk_ne::<12>(runs),
                (false, false) => self.push_u_mk_ep::<12>(runs),
            },
            ActiveLimits::Uniform(10) => match (no_mark, no_epoch) {
                (true, true) => self.push_u_nm_ne::<10>(runs),
                (true, false) => self.push_u_nm_ep::<10>(runs),
                (false, true) => self.push_u_mk_ne::<10>(runs),
                (false, false) => self.push_u_mk_ep::<10>(runs),
            },
            ActiveLimits::Uniform(8) => match (no_mark, no_epoch) {
                (true, true) => self.push_u_nm_ne::<8>(runs),
                (true, false) => self.push_u_nm_ep::<8>(runs),
                (false, true) => self.push_u_mk_ne::<8>(runs),
                (false, false) => self.push_u_mk_ep::<8>(runs),
            },
            ActiveLimits::Uniform(6) => match (no_mark, no_epoch) {
                (true, true) => self.push_u_nm_ne::<6>(runs),
                (true, false) => self.push_u_nm_ep::<6>(runs),
                (false, true) => self.push_u_mk_ne::<6>(runs),
                (false, false) => self.push_u_mk_ep::<6>(runs),
            },
            ActiveLimits::Uniform(4) => match (no_mark, no_epoch) {
                (true, true) => self.push_u_nm_ne::<4>(runs),
                (true, false) => self.push_u_nm_ep::<4>(runs),
                (false, true) => self.push_u_mk_ne::<4>(runs),
                (false, false) => self.push_u_mk_ep::<4>(runs),
            },
            ActiveLimits::Uniform(l) => match (no_mark, no_epoch) {
                (true, true) => self.push_udyn_inner::<true, true>(runs, u32::from(l)),
                (true, false) => self.push_udyn_inner::<true, false>(runs, u32::from(l)),
                (false, true) => self.push_udyn_inner::<false, true>(runs, u32::from(l)),
                (false, false) => self.push_udyn_inner::<false, false>(runs, u32::from(l)),
            },
            ActiveLimits::PerByte(ref t) => {
                let tbl = *t;
                match (no_mark, no_epoch) {
                    (true, true) => self.push_pb_nm_ne(runs, &tbl),
                    (true, false) => self.push_pb_nm_ep(runs, &tbl),
                    (false, true) => self.push_pb_mk_ne(runs, &tbl),
                    (false, false) => self.push_pb_mk_ep(runs, &tbl),
                }
            }
        }
    }

    #[inline(never)]
    fn push_u_nm_ne<const L: u32>(&mut self, runs: &[u32]) {
        self.push_u_inner::<true, true, L>(runs);
    }
    #[inline(never)]
    fn push_u_nm_ep<const L: u32>(&mut self, runs: &[u32]) {
        self.push_u_inner::<true, false, L>(runs);
    }
    #[cold]
    #[inline(never)]
    fn push_u_mk_ne<const L: u32>(&mut self, runs: &[u32]) {
        self.push_u_inner::<false, true, L>(runs);
    }
    #[cold]
    #[inline(never)]
    fn push_u_mk_ep<const L: u32>(&mut self, runs: &[u32]) {
        self.push_u_inner::<false, false, L>(runs);
    }

    #[inline(always)]
    fn push_u_inner<const NO_MARK: bool, const NO_EPOCH: bool, const L: u32>(
        &mut self,
        runs: &[u32],
    ) {
        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        self.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if width <= L {
                let a = usize::from(c);
                if !NO_MARK && p.wrapping_sub(cur) < width {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                self.queues.push_thin_slot8::<NO_EPOCH>(a, m, width);
                m += width;
            } else if NO_MARK || p.wrapping_sub(cur) >= width {
                self.piece_slot8(c, cur, width, false, p);
            } else {
                self.f.m = m;
                self.take_marked_slot8(c, cur, width, p, L);
                m = self.f.m;
            }
            cur += width;
        }
        self.f.m = m;
        self.pos = cur;
    }

    #[inline(never)]
    fn push_udyn_inner<const NO_MARK: bool, const NO_EPOCH: bool>(
        &mut self,
        runs: &[u32],
        lim: u32,
    ) {
        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        self.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if width <= lim {
                let a = usize::from(c);
                if !NO_MARK && p.wrapping_sub(cur) < width {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                self.queues.push_thin_slot8::<NO_EPOCH>(a, m, width);
                m += width;
            } else if NO_MARK || p.wrapping_sub(cur) >= width {
                self.piece_slot8(c, cur, width, false, p);
            } else {
                self.f.m = m;
                self.take_marked_slot8(c, cur, width, p, lim);
                m = self.f.m;
            }
            cur += width;
        }
        self.f.m = m;
        self.pos = cur;
    }

    #[inline(never)]
    fn push_pb_nm_ne(&mut self, runs: &[u32], tbl: &[u8; 256]) {
        self.push_pb_inner::<true, true>(runs, tbl);
    }
    #[inline(never)]
    fn push_pb_nm_ep(&mut self, runs: &[u32], tbl: &[u8; 256]) {
        self.push_pb_inner::<true, false>(runs, tbl);
    }
    #[cold]
    #[inline(never)]
    fn push_pb_mk_ne(&mut self, runs: &[u32], tbl: &[u8; 256]) {
        self.push_pb_inner::<false, true>(runs, tbl);
    }
    #[cold]
    #[inline(never)]
    fn push_pb_mk_ep(&mut self, runs: &[u32], tbl: &[u8; 256]) {
        self.push_pb_inner::<false, false>(runs, tbl);
    }

    #[inline(always)]
    fn push_pb_inner<const NO_MARK: bool, const NO_EPOCH: bool>(
        &mut self,
        runs: &[u32],
        tbl: &[u8; 256],
    ) {
        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        self.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let a = usize::from(c);
            let width = packed & 0x00FF_FFFF;
            let lim = u32::from(tbl[a]);
            if width <= lim {
                if !NO_MARK && p.wrapping_sub(cur) < width {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                self.queues.push_thin_slot8::<NO_EPOCH>(a, m, width);
                m += width;
            } else if NO_MARK || p.wrapping_sub(cur) >= width {
                self.piece_slot8(c, cur, width, false, p);
            } else {
                self.f.m = m;
                self.take_marked_slot8(c, cur, width, p, lim);
                m = self.f.m;
            }
            cur += width;
        }
        self.f.m = m;
        self.pos = cur;
    }

    #[cold]
    #[inline(never)]
    fn push_batch_merging_slot8(&mut self, runs: &[u32]) {
        let mut cur = self.pos;
        let mut pc = self.c;
        let mut pw = self.width;
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if c == pc && pw != 0 {
                pw += width;
            } else {
                if pw != 0 {
                    self.take_slot8(pc, cur, pw);
                    cur += pw;
                }
                pc = c;
                pw = width;
            }
        }
        self.pos = cur;
        self.c = pc;
        self.width = pw;
    }

    #[inline]
    pub fn over(&self) -> bool {
        self.queues.over() || self.ns > self.cap_strips
    }

    pub fn finish(mut self) -> StreamPassDone {
        self.flush_pending_slot8();
        for a in 0..256 {
            self.f.thin[a] = self.queues.exact_thin_a(a);
        }
        let heads = self.queues.heads();
        let over = self.queues.over();
        StreamPassDone {
            f: self.f,
            ns: self.ns,
            over,
            heads,
        }
    }
}

#[derive(Clone, Copy)]
#[allow(clippy::large_enum_variant)]
pub enum ResolvedLimits {
    Uniform(u8),
    PerByte([u8; 256]),
}

impl ResolvedLimits {
    #[inline]
    pub fn min_limit(self) -> usize {
        match self {
            ResolvedLimits::Uniform(l) => usize::from(l),
            ResolvedLimits::PerByte(t) => usize::from(t.into_iter().min().unwrap_or(1)),
        }
    }
}

#[derive(Default)]
pub struct Kernel {
    endpoint: endpoint::Endpoint,
    predecessor: Option<u32>,
    spill: outq::Spill,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    lanes: lanes::Arena,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HeapBreakdown {
    pub edges_bytes: usize,
    pub bands_bytes: usize,
    pub spelling_bytes: usize,
    pub inline_bytes: usize,
    pub extra_bytes: usize,
    pub spill_bytes: usize,
    pub endpoint_bytes: usize,
    pub lanes_bytes: usize,
}

impl HeapBreakdown {
    pub fn total(self) -> usize {
        self.edges_bytes
            + self.bands_bytes
            + self.spelling_bytes
            + self.inline_bytes
            + self.extra_bytes
            + self.spill_bytes
            + self.endpoint_bytes
            + self.lanes_bytes
    }
}

pub struct StreamParts<'a> {
    out: &'a mut [u8],
    spill: &'a mut outq::Spill,
    edges: &'a mut Vec<u32>,
}

impl Kernel {
    pub fn heap_breakdown(&self) -> HeapBreakdown {
        HeapBreakdown {
            edges_bytes: self.edges.capacity() * 4,
            bands_bytes: self.bands.capacity() * 8,
            spelling_bytes: self.spelling.capacity(),
            inline_bytes: self.inline16.capacity() * INLINE + self.lens.capacity(),
            extra_bytes: self.extra.capacity() * 4,
            spill_bytes: self.spill.scratch_bytes(),
            endpoint_bytes: self.endpoint.scratch_bytes(),
            lanes_bytes: self.lanes.scratch_bytes(),
        }
    }

    pub fn stream_parts<'a>(&'a mut self, out: &'a mut Vec<u8>, bound: usize) -> StreamParts<'a> {
        let room = bound + bound / 16 + 64;
        if out.capacity() < room {
            out.reserve_exact(room - out.len());
        }
        out.resize(bound + INLINE, 0);
        StreamParts {
            out: &mut out[..],
            spill: &mut self.spill,
            edges: &mut self.edges,
        }
    }

    /// Finish a streamed Open Pass 1 through `OverlaidAos6` induction, edge wiring, and either:
    /// - `StandardStitch`: `lanes::walk` into `bwt_out` -> `rle::unrle` into `final_out` -> `crc32`
    /// - `FusedSlabRleCrc`: `lanes::walk_unpermuted_rle_crc` directly into `final_out` returning CRC
    ///
    /// Returns `Ok(Some(crc))` when Open succeeded, `Ok(None)` if block exceeded `Cap` (caller
    /// falls back to `Segmented`), or `Err(e)` on RLE1 error (`RunUnfinished`).
    #[allow(clippy::too_many_arguments)]
    pub fn finish_stream_emit(
        &mut self,
        done: StreamPassDone,
        n: usize,
        p: u32,
        cap127_recs: usize,
        emit_mode: EmitMode,
        bwt_out: &mut Vec<u8>,
        final_out: &mut Vec<u8>,
        kernels: Kernels,
        census: Option<&mut BlockCensus>,
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p) else {
            return Ok(None);
        };
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return Ok(None);
        }
        let (retained, mark, bits) =
            self.finish_induced(&done.f, done.ns, n as u32, &bwt_out[..], &done.heads);
        if let Some(c) = census {
            *c = self.collect_census(n, retained, done.ns, bits);
        }
        let crc = self.walk_and_emit(
            emit_mode, n, retained, mark, bits, bwt_out, final_out, kernels,
        )?;
        Ok(Some(crc))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn run_from_maxruns_emit(
        &mut self,
        runs: &[u32],
        injective: bool,
        cap127_recs: usize,
        n: usize,
        p: u32,
        resolved: ResolvedLimits,
        emit_mode: EmitMode,
        bwt_out: &mut Vec<u8>,
        final_out: &mut Vec<u8>,
        kernels: Kernels,
        census: Option<&mut BlockCensus>,
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p) else {
            return Ok(None);
        };
        let min_l = resolved.min_limit();
        let cap_strips = cap.strips.min(n / (min_l + 1) + 2);
        let max_m = cap.m.min(n as u32);
        let done = {
            let parts = self.stream_parts(bwt_out, n);
            let mut pass = StreamPass::from_parts(parts, p, max_m, cap_strips, resolved);
            for chunk in runs.chunks(256) {
                pass.push_batch(chunk, injective);
                if pass.over() {
                    return Ok(None);
                }
            }
            pass.finish()
        };
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return Ok(None);
        }
        let (retained, mark, bits) =
            self.finish_induced(&done.f, done.ns, n as u32, &bwt_out[..], &done.heads);
        if let Some(c) = census {
            *c = self.collect_census(n, retained, done.ns, bits);
        }
        let crc = self.walk_and_emit(
            emit_mode, n, retained, mark, bits, bwt_out, final_out, kernels,
        )?;
        Ok(Some(crc))
    }

    fn collect_census(&self, n: usize, m: usize, ns: usize, bits: u32) -> BlockCensus {
        let wide = !self.extra.is_empty();
        let mut lit_edges = 0usize;
        let mut short_edges = 0usize;
        let mut long_edges = 0usize;
        if self.predecessor.is_none() {
            for j in 0..m {
                let code = if wide {
                    self.extra[j] as usize
                } else {
                    (self.edges[j] >> bits) as usize
                };
                if code < 256 {
                    lit_edges += 1;
                } else if self.lens[code] == LONG {
                    long_edges += 1;
                } else {
                    short_edges += 1;
                }
            }
        }
        BlockCensus {
            n,
            m,
            ns,
            words: self.lens.len().saturating_sub(256),
            bands: self.bands.len(),
            spelling_bytes: self.spelling.len(),
            inline_bytes: self.inline16.len() * INLINE + self.lens.len(),
            edges_bytes: m * 4 + self.extra.len() * 4,
            lit_edges,
            short_edges,
            long_edges,
            wide_fallback: wide || self.predecessor.is_some(),
        }
    }

    fn finish_induced(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        out: &[u8],
        heads: &outq::Heads,
    ) -> (usize, u32, u32) {
        let First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            mark_byte,
            runs: _,
        } = *f;
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        debug_assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(thick);
        let need = self.arena_words_soa(ns, m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        let cursors = self.induced_aos6_overlay(ns, n, m, &thin);
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        self.predecessor = None;
        let xor = !lanes::fits(wide, self.lens.len(), m, bits);
        if !wide && m >= 65_536 && xor {
            self.predecessor = Some(
                wire_xor_edges::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                    out,
                    &self.spill,
                    heads,
                    &self.bands,
                    &cursors,
                    m as usize,
                    mark,
                    mark_byte,
                    bits,
                    &mut self.edges,
                ),
            );
        } else {
            wire_fwd_edges::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
            );
        }
        (m as usize, mark, bits)
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_and_emit(
        &mut self,
        emit_mode: EmitMode,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        bwt_out: &mut Vec<u8>,
        final_out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<u32, ErrorKind> {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            match emit_mode {
                EmitMode::StandardStitch => {
                    lanes::walk(
                        &mut self.edges[..m],
                        &self.spelling,
                        &self.inline16,
                        &self.lens,
                        n,
                        mark,
                        bits,
                        &mut self.lanes,
                        bwt_out,
                    );
                    rle::unrle(bwt_out, final_out, kernels)?;
                    Ok(crc::crc32(final_out, kernels))
                }
                EmitMode::FusedSlabRleCrc => lanes::walk_unpermuted_rle_crc(
                    &mut self.edges[..m],
                    &self.spelling,
                    &self.inline16,
                    &self.lens,
                    n,
                    mark,
                    bits,
                    &mut self.lanes,
                    bwt_out,
                    final_out,
                    kernels,
                ),
            }
        } else if let Some(before) = self.predecessor {
            emit_bidirectional(
                &self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                before,
                bits,
                bwt_out,
            );
            rle::unrle(bwt_out, final_out, kernels)?;
            Ok(crc::crc32(final_out, kernels))
        } else {
            emit(
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                bwt_out,
            );
            rle::unrle(bwt_out, final_out, kernels)?;
            Ok(crc::crc32(final_out, kernels))
        }
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_xor_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    m: usize,
    mark: u32,
    mark_byte: u8,
    bits: u32,
    edges: &mut [u32],
) -> u32 {
    edges[..m].fill(0);
    let cells = std::cell::Cell::from_mut(edges).as_slice_of_cells();
    let mut predecessor = mark;
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue =
            outq::XorReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a, cells, mark, mark_byte);
        for &band in bslice {
            let bend = band.end();
            queue.wire_xor(
                band.dst() as usize,
                (bend - k) as usize,
                band.code() << bits,
                &mut predecessor,
            );
            k = bend;
        }
    }
    predecessor
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            queue.wire(&mut edges[dst..dst + span], pack);
            k = bend;
        }
    }
}

fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    if inline16.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0; INLINE];
            v[0] = c;
            v
        }));
        lens.clear();
        lens.resize(256, 1);
    }
    inline16.truncate(256);
    lens.truncate(256);
    inline16.reserve_exact(words);
    lens.reserve_exact(words);
}

#[allow(clippy::too_many_arguments)]
fn emit(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mut at = 0;
    let mask = (1 << bits) - 1;
    let mut j = mark;
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        } as usize;
        j = edge & mask;
        let len = lens[code];
        if len != LONG {
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[allow(clippy::too_many_arguments)]
fn emit_bidirectional(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    before: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mask = (1 << bits) - 1;
    let (mut prev, mut front) = (before, mark);
    let (mut back, mut next) = (before, mark);
    let (mut lo, mut hi) = (0, n);
    for pair in 0..=edges.len() / 2 {
        if lo == hi || (pair != 0 && front == next) {
            break;
        }
        let ef = edges[front as usize];
        let cf = (ef >> bits) as usize;
        let single = front == back;
        let lf = lens[cf];
        if lf != LONG && hi - lo >= INLINE {
            out[lo..lo + INLINE].copy_from_slice(&inline[cf]);
            lo += usize::from(lf);
        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }
        if single {
            break;
        }
        let eb = edges[back as usize];
        let cb = (eb >> bits) as usize;
        let lb = lens[cb];
        if lb != LONG && hi - lo >= INLINE {
            let shifted = u128::from_le_bytes(inline[cb]) << (8 * (INLINE - usize::from(lb)));
            out[hi - INLINE..hi].copy_from_slice(&shifted.to_le_bytes());
            hi -= usize::from(lb);
        } else {
            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }
        (prev, front) = (front, (ef & mask) ^ prev);
        (next, back) = (back, (eb & mask) ^ next);
    }
    if lo < hi {
        out.copy_within(hi..n, lo);
        out.truncate(lo + (n - hi));
        repeat(n, out);
    } else {
        out.truncate(n);
    }
}

fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}
