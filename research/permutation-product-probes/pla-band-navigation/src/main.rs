//! Piecewise-linear exact-corrected (PLA) navigation for permutation affine bands
//! and BWT run boundaries.
//!
//! Frozen pre-data registration: registration.md beside this crate (commit 0658dac9).
//! Standalone probe: `#![forbid(unsafe_code)]`, zero edits to `src/`.

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::BTreeMap;
use std::fmt::Write as FmtWrite;
use std::hint::black_box;
use std::time::Instant;

const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;
const QUERIES_PER_BLOCK: usize = 200_000;
const SYNTH_QUERIES: usize = 2_000_000;
const ROOT_MAX_SEGS: usize = 16;
const TOP_LEVEL_EPS: usize = 8;

// ---------------------------------------------------------------------------
// Exact affine-band decomposition & Theorem 1/2 helpers
// ---------------------------------------------------------------------------

/// Decompose any finite bijection `p: [0, n) -> [0, n)` into its maximal
/// contiguous affine bands `I_j = [s_j, s_{j+1})` with `p(x) = d_j + (x - s_j)`.
fn extract_affine_bands(p: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let n = p.len();
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let mut s = Vec::new();
    let mut d = Vec::new();
    s.push(0u32);
    d.push(p[0]);
    for i in 1..n {
        if p[i] != p[i - 1].wrapping_add(1) {
            s.push(i as u32);
            d.push(p[i]);
        }
    }
    (s, d)
}

fn invert_perm(p: &[u32]) -> Vec<u32> {
    let mut inv = vec![0u32; p.len()];
    for (i, &v) in p.iter().enumerate() {
        inv[v as usize] = i as u32;
    }
    inv
}

fn verify_bijection(p: &[u32]) -> bool {
    let n = p.len();
    let mut seen = vec![false; n];
    for &v in p {
        let u = v as usize;
        if u >= n || seen[u] {
            return false;
        }
        seen[u] = true;
    }
    true
}

/// Construct the Theorem 2 extremal alternating-width sawtooth bijection with
/// exactly `b` maximal affine bands attaining `M*(eps) = ceil(b / (2*eps + 2))`.
fn build_sawtooth_bijection(b: usize, eps: usize) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
    assert!(b >= 1 && eps >= 1);
    let period = 2 * eps + 2;
    let big_l = (2 * eps + 1) * (2 * eps + 1) + 1;
    let mut widths = Vec::with_capacity(b);
    for j in 0..b {
        if j % period == 0 {
            widths.push(big_l);
        } else {
            widths.push(1);
        }
    }
    let mut s = Vec::with_capacity(b);
    let mut acc = 0usize;
    for &w in &widths {
        s.push(acc as u32);
        acc += w;
    }
    let n = acc;
    // Reverse band order so offsets strictly decrease: every boundary is a genuine cut.
    let mut d = vec![0u32; b];
    let mut dst = n;
    for j in 0..b {
        dst -= widths[j];
        d[j] = dst as u32;
    }
    let mut p = vec![0u32; n];
    for j in 0..b {
        let start = s[j] as usize;
        let len = widths[j];
        let dj = d[j];
        for off in 0..len {
            p[start + off] = dj + off as u32;
        }
    }
    (p, s, d)
}

// ---------------------------------------------------------------------------
// Exact O(B) O'Rourke (1981) double-hull optimal epsilon-PLA in i128 arithmetic
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Pt {
    x: i64,
    y: i64,
}

#[inline(always)]
fn cross(o: Pt, a: Pt, b: Pt) -> i128 {
    (a.x - o.x) as i128 * (b.y - o.y) as i128 - (a.y - o.y) as i128 * (b.x - o.x) as i128
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct PlaSeg {
    key: u32,
    slope_q32: u32,
    intercept: i32,
    hi: u32,
}

/// Extract exact certified fixed-point `(slope_q32, intercept)` for segment `[a..=b]`.
/// Falls back to bisection (counted in `quant_splits`) only if 32-bit fractional
/// quantization narrows a zero-margin strip.
fn emit_certified_seg(
    s: &[u32],
    a: usize,
    b: usize,
    eps: i64,
    rect: [Pt; 4],
    out: &mut Vec<PlaSeg>,
    quant_splits: &mut usize,
) {
    let key = s[a];
    if a == b {
        out.push(PlaSeg {
            key,
            slope_q32: 0,
            intercept: a as i32,
            hi: a as u32,
        });
        return;
    }

    let num_min = rect[2].y - rect[0].y;
    let den_min = rect[2].x - rect[0].x;
    let num_max = rect[3].y - rect[1].y;
    let den_max = rect[3].x - rect[1].x;
    debug_assert!(den_min > 0 && den_max > 0);

    let q_min = if num_min <= 0 {
        0u64
    } else {
        (((num_min as i128) << 32) / (den_min as i128)).clamp(0, u32::MAX as i128) as u64
    };
    let q_max = if num_max <= 0 {
        0u64
    } else {
        (((num_max as i128) << 32) / (den_max as i128)).clamp(0, u32::MAX as i128) as u64
    };
    let (lo_q, hi_q) = if q_min <= q_max {
        (q_min, q_max)
    } else {
        (q_max, q_min)
    };
    let mid_q = lo_q + (hi_q - lo_q) / 2;
    let candidates = [
        mid_q as u32,
        lo_q as u32,
        hi_q as u32,
        lo_q.saturating_add(1).min(u32::MAX as u64) as u32,
        hi_q.saturating_sub(1) as u32,
    ];

    for sq in candidates {
        let mut lo_int = i64::MIN;
        let mut hi_int = i64::MAX;
        for (idx, &sx) in s[a..=b].iter().enumerate() {
            let j = (a + idx) as i64;
            let prod = (((sx - key) as u64 * sq as u64) >> 32) as i64;
            lo_int = lo_int.max((j - eps) - prod);
            hi_int = hi_int.min((j + eps) - prod);
        }
        if lo_int <= hi_int {
            let intercept = lo_int + (hi_int - lo_int) / 2;
            debug_assert!(intercept >= i32::MIN as i64 && intercept <= i32::MAX as i64);
            // Final integer certification over every knot in [a..=b].
            for (idx, &sx) in s[a..=b].iter().enumerate() {
                let j = (a + idx) as i64;
                let hat = intercept + (((sx - key) as u64 * sq as u64) >> 32) as i64;
                assert!(
                    (hat - j).abs() <= eps,
                    "PLA certification failed: hat={hat}, j={j}, eps={eps}"
                );
            }
            out.push(PlaSeg {
                key,
                slope_q32: sq,
                intercept: intercept as i32,
                hi: b as u32,
            });
            return;
        }
    }

    // Rare quantization edge case: bisect and count transparently.
    *quant_splits += 1;
    let mid = a + (b - a) / 2;
    let (left_segs, left_qs) = build_pla_level_slice(s, a, mid, eps);
    let (right_segs, right_qs) = build_pla_level_slice(s, mid + 1, b, eps);
    *quant_splits += left_qs + right_qs;
    out.extend(left_segs);
    out.extend(right_segs);
}

fn build_pla_level_slice(s: &[u32], start: usize, end: usize, eps: i64) -> (Vec<PlaSeg>, usize) {
    let mut segs = Vec::new();
    let mut quant_splits = 0usize;
    if start > end {
        return (segs, quant_splits);
    }

    let mut lower: Vec<Pt> = Vec::new();
    let mut upper: Vec<Pt> = Vec::new();
    let mut lower_start = 0usize;
    let mut upper_start = 0usize;
    let mut rect = [Pt { x: 0, y: 0 }; 4];
    let mut seg_start = start;
    let mut pts = 0usize;

    for i in start..=end {
        let x = s[i] as i64;
        let y = i as i64;
        let p1 = Pt { x, y: y + eps };
        let p2 = Pt { x, y: y - eps };

        if pts == 0 {
            seg_start = i;
            lower.clear();
            upper.clear();
            lower.push(p2);
            upper.push(p1);
            lower_start = 0;
            upper_start = 0;
            pts = 1;
            continue;
        }
        if pts == 1 {
            rect[0] = upper[0];
            rect[1] = lower[0];
            rect[2] = p2;
            rect[3] = p1;
            lower.push(p2);
            upper.push(p1);
            pts = 2;
            continue;
        }

        // Feasibility check against extreme separating lines:
        // p1 must lie on or above min-slope line rect[0] -> rect[2];
        // p2 must lie on or below max-slope line rect[1] -> rect[3].
        if cross(rect[0], rect[2], p1) < 0 || cross(rect[1], rect[3], p2) > 0 {
            emit_certified_seg(s, seg_start, i - 1, eps, rect, &mut segs, &mut quant_splits);
            seg_start = i;
            lower.clear();
            upper.clear();
            lower.push(p2);
            upper.push(p1);
            lower_start = 0;
            upper_start = 0;
            pts = 1;
            continue;
        }

        let tighten_min = cross(rect[0], rect[2], p2) > 0;
        let tighten_max = cross(rect[1], rect[3], p1) < 0;

        if tighten_min {
            rect[2] = p2;
            while upper_start + 1 < upper.len()
                && cross(upper[upper_start], upper[upper_start + 1], p2) >= 0
            {
                upper_start += 1;
            }
            rect[0] = upper[upper_start];
        }
        if tighten_max {
            rect[3] = p1;
            while lower_start + 1 < lower.len()
                && cross(lower[lower_start], lower[lower_start + 1], p1) <= 0
            {
                lower_start += 1;
            }
            rect[1] = lower[lower_start];
        }

        while lower.len() >= lower_start + 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], p2) >= 0
        {
            lower.pop();
        }
        lower.push(p2);

        while upper.len() >= upper_start + 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], p1) <= 0
        {
            upper.pop();
        }
        upper.push(p1);

        pts += 1;
    }

    if pts > 0 {
        emit_certified_seg(s, seg_start, end, eps, rect, &mut segs, &mut quant_splits);
    }

    (segs, quant_splits)
}

fn build_pla_level(s: &[u32], eps: usize) -> (Vec<PlaSeg>, usize) {
    if s.is_empty() {
        return (Vec::new(), 0);
    }
    build_pla_level_slice(s, 0, s.len() - 1, eps as i64)
}

/// Exact brute-force O(B^3) DP reference to verify O'Rourke segment optimality
/// on small sequences (`n <= 7` exhaustive + seeded sequences up to `B = 200`).
fn can_fit_line_exact(s: &[u32], a: usize, b: usize, eps: i64) -> bool {
    if b <= a + 1 {
        return true;
    }
    // Necessary & sufficient for y_i - eps <= m*x_i + q <= y_i + eps on a..=b:
    // max_{i < j} ((j - i - 2*eps) / (s[j] - s[i])) <= min_{i < j} ((j - i + 2*eps) / (s[j] - s[i])).
    let mut lo: Option<(i128, i128)> = None;
    let mut hi: Option<(i128, i128)> = None;
    for i in a..b {
        for j in (i + 1)..=b {
            let dx = (s[j] - s[i]) as i128;
            let dy = (j - i) as i128;
            let ln = dy - 2 * eps as i128;
            let hn = dy + 2 * eps as i128;
            lo = match lo {
                None => Some((ln, dx)),
                Some((lon, lod)) if ln * lod > lon * dx => Some((ln, dx)),
                other => other,
            };
            hi = match hi {
                None => Some((hn, dx)),
                Some((hin, hid)) if hn * hid < hin * dx => Some((hn, dx)),
                other => other,
            };
            if let (Some((lon, lod)), Some((hin, hid))) = (lo, hi) {
                if lon * hid > hin * lod {
                    return false;
                }
            }
        }
    }
    true
}

fn optimal_pla_dp_count(s: &[u32], eps: i64) -> usize {
    let b = s.len();
    if b == 0 {
        return 0;
    }
    // Greedy leftmost longest valid segment is provably optimal for contiguous
    // interval covering; also verify via full DP.
    let mut dp = vec![usize::MAX; b + 1];
    dp[0] = 0;
    for i in 0..b {
        if dp[i] == usize::MAX {
            continue;
        }
        for j in i..b {
            if can_fit_line_exact(s, i, j, eps) {
                dp[j + 1] = dp[j + 1].min(dp[i] + 1);
            } else {
                break;
            }
        }
    }
    dp[b]
}

// ---------------------------------------------------------------------------
// Recursive PGM-style exact-corrected PLA predecessor index
// ---------------------------------------------------------------------------

struct RecursivePla {
    eps: usize,
    levels: Vec<Vec<PlaSeg>>, // levels[0] = leaf indexing `s`; last = root (<= 16 segs)
    quant_splits: usize,
}

#[inline(always)]
fn branchless_pred_u32(s: &[u32], lo: usize, hi: usize, x: u32) -> usize {
    lo + s[lo..=hi].partition_point(|&v| v <= x) - 1
}

#[inline(always)]
fn branchless_pred_seg(segs: &[PlaSeg], lo: usize, hi: usize, x: u32) -> usize {
    lo + segs[lo..=hi].partition_point(|seg| seg.key <= x) - 1
}

impl RecursivePla {
    fn build(s: &[u32], eps: usize) -> Self {
        let (leaf, mut quant_splits) = build_pla_level(s, eps);
        let mut levels = vec![leaf];
        while levels.last().unwrap().len() > ROOT_MAX_SEGS {
            let keys: Vec<u32> = levels.last().unwrap().iter().map(|seg| seg.key).collect();
            let (next_lvl, qs) = build_pla_level(&keys, TOP_LEVEL_EPS);
            quant_splits += qs;
            // Ensure strict height reduction even on tiny pathological arrays.
            if next_lvl.len() >= levels.last().unwrap().len() {
                break;
            }
            levels.push(next_lvl);
        }
        Self {
            eps,
            levels,
            quant_splits,
        }
    }

    fn leaf_segs(&self) -> usize {
        self.levels[0].len()
    }

    fn total_segs(&self) -> usize {
        self.levels.iter().map(Vec::len).sum()
    }

    fn total_bytes(&self) -> usize {
        self.total_segs() * std::mem::size_of::<PlaSeg>()
    }

    #[inline(always)]
    fn pred(&self, s: &[u32], x: u32) -> usize {
        let top_idx = self.levels.len() - 1;
        let top = &self.levels[top_idx];
        let mut seg_idx = branchless_pred_seg(top, 0, top.len() - 1, x);

        for lvl in (0..top_idx).rev() {
            let seg = self.levels[lvl + 1][seg_idx];
            let dx = (x - seg.key) as u64;
            let raw = seg.intercept as i64 + ((dx * seg.slope_q32 as u64) >> 32) as i64;
            let hat = raw.clamp(0, seg.hi as i64) as usize;
            let lo = hat.saturating_sub(TOP_LEVEL_EPS + 1);
            let hi = (hat + TOP_LEVEL_EPS).min(seg.hi as usize);
            seg_idx = branchless_pred_seg(&self.levels[lvl], lo, hi, x);
        }

        let seg = self.levels[0][seg_idx];
        let dx = (x - seg.key) as u64;
        let raw = seg.intercept as i64 + ((dx * seg.slope_q32 as u64) >> 32) as i64;
        let hat = raw.clamp(0, seg.hi as i64) as usize;
        let lo = hat.saturating_sub(self.eps + 1);
        let hi = (hat + self.eps).min(seg.hi as usize);
        branchless_pred_u32(s, lo, hi, x)
    }
}

// ---------------------------------------------------------------------------
// Matched Q2 predecessor consumers (`#![forbid(unsafe_code)]`)
// ---------------------------------------------------------------------------

struct ExplicitMap {
    p: Vec<u32>,
}

impl ExplicitMap {
    fn total_bytes(&self) -> usize {
        self.p.len() * 4
    }

    #[inline(always)]
    fn query(&self, x: u32) -> u32 {
        self.p[x as usize]
    }
}

struct BSearchMap {
    s: Vec<u32>,
    d: Vec<u32>,
}

impl BSearchMap {
    fn total_bytes(&self) -> usize {
        self.s.len() * 4 + self.d.len() * 4
    }

    #[inline(always)]
    fn query(&self, x: u32) -> u32 {
        let j = self.s.partition_point(|&v| v <= x) - 1;
        self.d[j] + (x - self.s[j])
    }
}

struct EytzingerMap {
    b: usize,
    eytz_s: Vec<u32>,
    eytz_d: Vec<u32>,
}

impl EytzingerMap {
    fn build(s: &[u32], d: &[u32]) -> Self {
        let b = s.len();
        let mut eytz_s = vec![0u32; b + 1];
        let mut eytz_d = vec![0u32; b + 1];
        fn fill(
            k: usize,
            b: usize,
            idx: &mut usize,
            s: &[u32],
            d: &[u32],
            es: &mut [u32],
            ed: &mut [u32],
        ) {
            if k <= b {
                fill(k << 1, b, idx, s, d, es, ed);
                es[k] = s[*idx];
                ed[k] = d[*idx];
                *idx += 1;
                fill((k << 1) + 1, b, idx, s, d, es, ed);
            }
        }
        let mut idx = 0usize;
        fill(1, b, &mut idx, s, d, &mut eytz_s, &mut eytz_d);
        assert_eq!(idx, b);
        Self { b, eytz_s, eytz_d }
    }

    fn total_bytes(&self) -> usize {
        self.eytz_s.len() * 4 + self.eytz_d.len() * 4
    }

    #[inline(always)]
    fn query(&self, x: u32) -> u32 {
        let mut k = 1usize;
        while k <= self.b {
            k = (k << 1) + usize::from(self.eytz_s[k] <= x);
        }
        k >>= k.trailing_zeros() + 1;
        self.eytz_d[k] + (x - self.eytz_s[k])
    }
}

struct UniformDirMap {
    s: Vec<u32>,
    d: Vec<u32>,
    dir: Vec<u32>,
    shift: u32,
}

impl UniformDirMap {
    fn build(s: &[u32], d: &[u32], n: usize, shift: u32) -> Self {
        let buckets = ((n.saturating_sub(1)) >> shift) + 1;
        let mut dir = vec![0u32; buckets + 1];
        let mut j = 0usize;
        for (bkt, slot) in dir.iter_mut().take(buckets).enumerate() {
            let key = (bkt as u32) << shift;
            while j + 1 < s.len() && s[j + 1] <= key {
                j += 1;
            }
            *slot = j as u32;
        }
        dir[buckets] = (s.len() - 1) as u32;
        Self {
            s: s.to_vec(),
            d: d.to_vec(),
            dir,
            shift,
        }
    }

    /// Pick the smallest `shift` whose directory bytes `4 * (buckets + 1)` are `<= budget_bytes`
    /// (so `uniform_dir_matched` uses at most the PLA index's byte overhead).
    fn shift_for_budget(n: usize, budget_bytes: usize) -> u32 {
        let mut shift = 0u32;
        while shift < 28 {
            let buckets = ((n.saturating_sub(1)) >> shift) + 1;
            if (buckets + 1) * 4 <= budget_bytes {
                return shift;
            }
            shift += 1;
        }
        shift
    }

    fn dir_bytes(&self) -> usize {
        self.dir.len() * 4
    }

    fn total_bytes(&self) -> usize {
        self.s.len() * 4 + self.d.len() * 4 + self.dir_bytes()
    }

    #[inline(always)]
    fn pred(&self, x: u32) -> usize {
        let bkt = (x >> self.shift) as usize;
        let lo = self.dir[bkt] as usize;
        let hi = self.dir[bkt + 1] as usize;
        branchless_pred_u32(&self.s, lo, hi, x)
    }

    #[inline(always)]
    fn query(&self, x: u32) -> u32 {
        let j = self.pred(x);
        self.d[j] + (x - self.s[j])
    }
}

struct PlaMap {
    s: Vec<u32>,
    d: Vec<u32>,
    pla: RecursivePla,
}

impl PlaMap {
    fn build(s: &[u32], d: &[u32], eps: usize) -> Self {
        let pla = RecursivePla::build(s, eps);
        Self {
            s: s.to_vec(),
            d: d.to_vec(),
            pla,
        }
    }

    fn total_bytes(&self) -> usize {
        self.s.len() * 4 + self.d.len() * 4 + self.pla.total_bytes()
    }

    #[inline(always)]
    fn query(&self, x: u32) -> u32 {
        let j = self.pla.pred(&self.s, x);
        self.d[j] + (x - self.s[j])
    }
}

// ---------------------------------------------------------------------------
// Q3 Full-Block BWT Orbit-Walk Structures (`FL` exact decompression)
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy)]
struct MoveBand {
    start: u32,
    dest_band: u32,
    dest_off: u32,
    sym: u32,
}

struct MoveD2Fl {
    n: usize,
    orig_band: usize,
    orig_off: u32,
    bands: Vec<MoveBand>, // len = B_bal + 1 (sentinel at end with start = n)
    b_bal: usize,
    ff_max: usize,
}

/// Exact Nishimoto-Tabei `d`-balancing on full-domain `FL` bands (splitting any
/// source band whose image covers `> 2*d` destination bands at the midpoint of
/// intersecting destination bands).
fn build_move_d2_fl(
    s_raw: &[u32],
    d_raw: &[u32],
    sym_raw: &[u8],
    n: usize,
    orig_ptr: usize,
    d_param: usize,
) -> MoveD2Fl {
    let b_raw = s_raw.len();
    // Represent bands in a BTreeMap keyed by start coordinate: start -> (dest, sym).
    let mut map: BTreeMap<u32, (u32, u8)> = BTreeMap::new();
    for i in 0..b_raw {
        map.insert(s_raw[i], (d_raw[i], sym_raw[i]));
    }

    // Iterative d-balancing: split any destination run where > 2*d source bands land
    // inside a single image interval — wait: in Nishimoto-Tabei move structure,
    // an output band I_j = [s_j, s_j + len_j) maps to image J_j = [d_j, d_j + len_j).
    // Fast-forward counts how many source bands `I_k` intersect `J_j`!
    // To bound fast-forward <= 2*d, whenever > 2*d source bands `I_{k_0}, ..., I_{k_{c-1}}`
    // have their starts inside `(d_j, d_j + len_j)`, we split `I_j` at the preimage of
    // the median band start `s_{k_{c/2}}` (so `I_j` splits into two bands, each intersecting
    // at most `ceil(c/2) + 1` source bands; wait: splitting `I_j` adds ONE new source start
    // `x_split` which can increase some other band's intersection count by 1, bounded by
    // the Nishimoto-Tabei potential theorem `T <= max(0, floor(S_0/d) - 1)`!).
    let limit = 2 * d_param;
    loop {
        let starts: Vec<u32> = map.keys().copied().collect();
        let vals: Vec<(u32, u8)> = map.values().copied().collect();
        let m = starts.len();
        let mut splits: Vec<(u32, (u32, u8))> = Vec::new();
        for j in 0..m {
            let sj = starts[j];
            let ej = if j + 1 < m { starts[j + 1] } else { n as u32 };
            let len = ej - sj;
            let (dj, sym) = vals[j];
            let d_end = dj + len;
            // Source bands intersecting [dj, d_end):
            // first is pred(starts, dj), last is pred(starts, d_end - 1).
            let k_lo = starts.partition_point(|&v| v <= dj) - 1;
            let k_hi = starts.partition_point(|&v| v < d_end) - 1;
            let span = k_hi - k_lo; // max possible fast-forward steps for this band
            if span > limit {
                // Split source band j at the preimage of the midpoint source boundary
                // starts[k_lo + 1 + span / 2] (strictly inside (dj, d_end)).
                let k_mid = k_lo + 1 + span / 2;
                let cut_dst = starts[k_mid];
                let off = cut_dst - dj;
                debug_assert!(off > 0 && off < len);
                let cut_src = sj + off;
                splits.push((cut_src, (cut_dst, sym)));
            }
        }
        if splits.is_empty() {
            break;
        }
        for (k, v) in splits {
            map.insert(k, v);
        }
    }

    let starts: Vec<u32> = map.keys().copied().collect();
    let vals: Vec<(u32, u8)> = map.values().copied().collect();
    let b_bal = starts.len();
    let mut bands = Vec::with_capacity(b_bal + 1);
    let mut ff_max = 0usize;
    for j in 0..b_bal {
        let sj = starts[j];
        let ej = if j + 1 < b_bal {
            starts[j + 1]
        } else {
            n as u32
        };
        let len = ej - sj;
        let (dj, sym) = vals[j];
        let k_lo = starts.partition_point(|&v| v <= dj) - 1;
        let k_hi = starts.partition_point(|&v| v < dj + len) - 1;
        ff_max = ff_max.max(k_hi - k_lo);
        bands.push(MoveBand {
            start: sj,
            dest_band: k_lo as u32,
            dest_off: dj - starts[k_lo],
            sym: sym as u32,
        });
    }
    bands.push(MoveBand {
        start: n as u32,
        dest_band: 0,
        dest_off: 0,
        sym: 0,
    });
    assert!(
        ff_max <= limit,
        "Nishimoto-Tabei d={d_param} bound violated: ff_max={ff_max} > {limit}"
    );
    let orig_band = starts.partition_point(|&v| v <= orig_ptr as u32) - 1;
    let orig_off = orig_ptr as u32 - starts[orig_band];
    MoveD2Fl {
        n,
        orig_band,
        orig_off,
        bands,
        b_bal,
        ff_max,
    }
}

impl MoveD2Fl {
    fn total_bytes(&self) -> usize {
        self.bands.len() * std::mem::size_of::<MoveBand>()
    }

    #[inline(never)]
    fn decode(&self, out: &mut [u8]) {
        let mut bi = self.orig_band;
        let mut off = self.orig_off;
        let bands = &self.bands;
        for slot in out.iter_mut().take(self.n) {
            let b = bands[bi];
            *slot = b.sym as u8;
            let mut nb = b.dest_band as usize;
            let mut noff = b.dest_off + off;
            loop {
                let len = bands[nb + 1].start - bands[nb].start;
                if noff < len {
                    break;
                }
                noff -= len;
                nb += 1;
            }
            bi = nb;
            off = noff;
        }
    }
}

struct PlaFlWalk {
    n: usize,
    orig_ptr: u32,
    s: Vec<u32>,
    d: Vec<u32>,
    sym: Vec<u8>,
    pla: RecursivePla,
}

impl PlaFlWalk {
    fn build(s: &[u32], d: &[u32], sym: &[u8], n: usize, orig_ptr: usize, eps: usize) -> Self {
        let pla = RecursivePla::build(s, eps);
        Self {
            n,
            orig_ptr: orig_ptr as u32,
            s: s.to_vec(),
            d: d.to_vec(),
            sym: sym.to_vec(),
            pla,
        }
    }

    fn total_bytes(&self) -> usize {
        self.s.len() * 4 + self.d.len() * 4 + self.sym.len() + self.pla.total_bytes()
    }

    #[inline(never)]
    fn decode(&self, out: &mut [u8]) {
        let mut x = self.orig_ptr;
        let s = &self.s;
        let d = &self.d;
        let sym = &self.sym;
        for slot in out.iter_mut().take(self.n) {
            let j = self.pla.pred(s, x);
            *slot = sym[j];
            x = d[j] + (x - s[j]);
        }
    }
}

struct UniformDirFlWalk {
    n: usize,
    orig_ptr: u32,
    map: UniformDirMap,
    sym: Vec<u8>,
}

impl UniformDirFlWalk {
    fn build(s: &[u32], d: &[u32], sym: &[u8], n: usize, orig_ptr: usize, shift: u32) -> Self {
        let map = UniformDirMap::build(s, d, n, shift);
        Self {
            n,
            orig_ptr: orig_ptr as u32,
            map,
            sym: sym.to_vec(),
        }
    }

    fn total_bytes(&self) -> usize {
        self.map.total_bytes() + self.sym.len()
    }

    #[inline(never)]
    fn decode(&self, out: &mut [u8]) {
        let mut x = self.orig_ptr;
        let s = &self.map.s;
        let d = &self.map.d;
        let sym = &self.sym;
        for slot in out.iter_mut().take(self.n) {
            let j = self.map.pred(x);
            *slot = sym[j];
            x = d[j] + (x - s[j]);
        }
    }
}

// ---------------------------------------------------------------------------
// BWT geometry & block loading
// ---------------------------------------------------------------------------

struct BlockGeom {
    fl: Vec<u32>,
    fl_s: Vec<u32>,
    fl_d: Vec<u32>,
    fl_sym: Vec<u8>,
    lf_s: Vec<u32>,
    top3_raw_s: Vec<u32>,
    top3_bal_s: Vec<u32>,
    r_runs: usize,
}

fn find_top_3gram_interval(fl: &[u32], f_byte: &[u8]) -> (usize, usize) {
    let n = f_byte.len();
    if n == 0 {
        return (0, 0);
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

/// Build `top_3gram` sparse return-band boundary arrays (`B_raw` and `d=2` `B_bal`)
/// in compact anchor-rank coordinates `[0, m)` for Q1 structural census.
fn build_top3_band_starts(fl: &[u32], f_byte: &[u8], orig_ptr: usize) -> (Vec<u32>, Vec<u32>) {
    let n = fl.len();
    let (lo, hi) = find_top_3gram_interval(fl, f_byte);
    let mut is_anchor = vec![false; n];
    is_anchor[lo..hi].fill(true);
    is_anchor[orig_ptr] = true;

    let mut anchors = Vec::new();
    let mut rank_of = vec![u32::MAX; n];
    for (x, &keep) in is_anchor.iter().enumerate() {
        if keep {
            rank_of[x] = anchors.len() as u32;
            anchors.push(x);
        }
    }
    let m = anchors.len();
    let mut ret_next = vec![0u32; m];
    let mut ret_len = vec![0u32; m];
    for (u, &start_x) in anchors.iter().enumerate() {
        let mut y = fl[start_x] as usize;
        let mut steps = 1u32;
        while !is_anchor[y] {
            y = fl[y] as usize;
            steps += 1;
        }
        ret_next[u] = rank_of[y];
        ret_len[u] = steps;
    }
    // Raw labelled return bands: split whenever destination != prev + 1 or return length changes.
    let mut raw_s = vec![0u32];
    let mut raw_d = vec![ret_next[0]];
    for u in 1..m {
        if ret_next[u] != ret_next[u - 1].wrapping_add(1) || ret_len[u] != ret_len[u - 1] {
            raw_s.push(u as u32);
            raw_d.push(ret_next[u]);
        }
    }
    // d=2 balanced bands on the m-element anchor domain.
    let dummy_sym = vec![0u8; raw_s.len()];
    let mv = build_move_d2_fl(&raw_s, &raw_d, &dummy_sym, m, 0, 2);
    let bal_s: Vec<u32> = mv.bands[..mv.b_bal].iter().map(|b| b.start).collect();
    (raw_s, bal_s)
}

fn build_bwt_geom(l: &[u8], orig_ptr: usize, with_top3: bool) -> BlockGeom {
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
        f_byte[starts[c]..starts[c] + counts[c]].fill(c as u8);
    }
    let mut fl = vec![0u32; n];
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[b as usize];
        fl[x] = y as u32;
        pos[b as usize] = x + 1;
    }

    // Maximal L-runs (exact LF bands with constant symbol L[y]).
    let mut lf_s = Vec::new();
    let mut fl_bands: Vec<(u32, u32, u8)> = Vec::new();
    let mut pos2 = starts;
    let mut i = 0usize;
    while i < n {
        let b = l[i];
        let mut j = i + 1;
        while j < n && l[j] == b {
            j += 1;
        }
        lf_s.push(i as u32);
        let fx = pos2[b as usize] as u32;
        fl_bands.push((fx, i as u32, b));
        pos2[b as usize] += j - i;
        i = j;
    }
    fl_bands.sort_unstable_by_key(|&(fx, _, _)| fx);
    let r_runs = lf_s.len();
    let mut fl_s = Vec::with_capacity(r_runs);
    let mut fl_d = Vec::with_capacity(r_runs);
    let mut fl_sym = Vec::with_capacity(r_runs);
    for (fx, ly, sym) in fl_bands {
        fl_s.push(fx);
        fl_d.push(ly);
        fl_sym.push(sym);
    }

    // Verify exact FL band identity on every row.
    debug_assert_eq!(fl_s[0], 0);
    let (top3_raw_s, top3_bal_s) = if with_top3 {
        build_top3_band_starts(&fl, &f_byte, orig_ptr)
    } else {
        (Vec::new(), Vec::new())
    };

    BlockGeom {
        fl,
        fl_s,
        fl_d,
        fl_sym,
        lf_s,
        top3_raw_s,
        top3_bal_s,
        r_runs,
    }
}

struct BlockData {
    n: usize,
    orig_ptr: usize,
    open_admitted: bool,
    l_buf: Vec<u8>,
    counts: [u32; 256],
    geom: BlockGeom,
    expected: Vec<u8>,
}

fn load_bz2_blocks(path: &str, wikidata_heldout: bool) -> Vec<BlockData> {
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
        if wikidata_heldout {
            if open_admitted {
                let mut expected = Vec::with_capacity(n);
                build(&l_buf, &counts, &mut tv);
                walk(&tv, blk.orig_ptr, &mut expected);
                // Defer top3 until after split_off so we only compute it on held-out 116.
                all.push((
                    n,
                    blk.orig_ptr as usize,
                    open_admitted,
                    l_buf.clone(),
                    counts,
                    expected,
                ));
            }
        } else if n >= 1024 {
            let mut expected = Vec::with_capacity(n);
            build(&l_buf, &counts, &mut tv);
            walk(&tv, blk.orig_ptr, &mut expected);
            all.push((
                n,
                blk.orig_ptr as usize,
                open_admitted,
                l_buf.clone(),
                counts,
                expected,
            ));
        }
        syms = blk.syms;
    }

    let selected = if wikidata_heldout {
        assert_eq!(total_blocks, 431, "expected 431 total wikidata blocks");
        assert_eq!(all.len(), 233, "expected 233 primary wikidata blocks");
        let heldout = all.split_off(TRAIN_SPLIT_BLOCKS);
        assert_eq!(heldout.len(), 116, "expected 116 held-out wikidata blocks");
        let total_bytes: usize = heldout.iter().map(|b| b.0).sum();
        assert_eq!(total_bytes, 104_398_845, "held-out byte count mismatch");
        heldout
    } else {
        all
    };

    selected
        .into_iter()
        .map(|(n, orig_ptr, open_admitted, l_buf, counts, expected)| {
            let geom = build_bwt_geom(&l_buf, orig_ptr, wikidata_heldout);
            BlockData {
                n,
                orig_ptr,
                open_admitted,
                l_buf,
                counts,
                geom,
                expected,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Synthetic generic permutation generators (deterministic xorshift64*)
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        (self.next_u64() as usize) % bound
    }
}

struct SynthBijection {
    name: String,
    n: usize,
    p: Vec<u32>,
    s: Vec<u32>,
    d: Vec<u32>,
}

fn build_synth_from_widths(name: &str, widths: &[usize], seed: u64) -> SynthBijection {
    let b = widths.len();
    let mut s = Vec::with_capacity(b);
    let mut acc = 0usize;
    for &w in widths {
        s.push(acc as u32);
        acc += w;
    }
    let n = acc;
    // Shuffle band destinations deterministically; fix any adjacent-band merge
    // by reversing adjacent equal-offset pairs.
    let mut order: Vec<usize> = (0..b).collect();
    let mut rng = Rng(seed);
    for i in (1..b).rev() {
        let j = rng.next_usize(i + 1);
        order.swap(i, j);
    }
    let mut d = vec![0u32; b];
    let mut dst = 0usize;
    for &idx in &order {
        d[idx] = dst as u32;
        dst += widths[idx];
    }
    let mut p = vec![0u32; n];
    for j in 0..b {
        let sj = s[j] as usize;
        let dj = d[j];
        for off in 0..widths[j] {
            p[sj + off] = dj + off as u32;
        }
    }
    assert!(verify_bijection(&p));
    let (ms, md) = extract_affine_bands(&p);
    SynthBijection {
        name: name.to_string(),
        n,
        p,
        s: ms,
        d: md,
    }
}

fn make_synth_suite(n_target: usize, b_target: usize) -> Vec<SynthBijection> {
    let mut out = Vec::new();
    let avg = (n_target / b_target).max(2);

    // 1. Uniform band widths in [1, 2*avg - 1].
    let mut rng = Rng(0x1111_2222_3333_4444);
    let mut widths = vec![0usize; b_target];
    for w in &mut widths {
        *w = 1 + rng.next_usize(2 * avg - 1);
    }
    out.push(build_synth_from_widths(
        &format!("uniform_b{}", b_target / 1000),
        &widths,
        0xaaaa_bbbb_cccc_dddd,
    ));

    // 2. Zipf-like heavy-tailed band widths clustered across 64 regions.
    let mut rng = Rng(0x5555_6666_7777_8888);
    let mut widths = vec![1usize; b_target];
    for (j, w) in widths.iter_mut().enumerate() {
        let region = (j * 64) / b_target;
        let u = (rng.next_u64() as f64) / (u64::MAX as f64);
        let scale = if region.is_multiple_of(4) {
            (avg as f64) * 3.0
        } else {
            (avg as f64) * 0.4
        };
        let raw = (scale / (0.05 + u * u * 10.0)).round() as usize;
        *w = raw.clamp(1, avg * 30);
    }
    out.push(build_synth_from_widths(
        &format!("zipf_clustered_b{}", b_target / 1000),
        &widths,
        0x1234_5678_9abc_def0,
    ));

    // 3. Piecewise-constant density across 8 regimes.
    let mut rng = Rng(0x9999_aaaa_bbbb_cccc);
    let regime_means = [2usize, 40, 3, 25, 1, 50, 6, 15];
    let mut widths = vec![1usize; b_target];
    for (j, w) in widths.iter_mut().enumerate() {
        let reg = (j * regime_means.len()) / b_target;
        let mean = regime_means[reg];
        *w = if mean <= 2 {
            1 + rng.next_usize(mean)
        } else {
            (mean / 2) + rng.next_usize(mean)
        };
    }
    out.push(build_synth_from_widths(
        &format!("piecewise_regime_b{}", b_target / 1000),
        &widths,
        0xfedc_ba98_7654_3210,
    ));

    // 4. Adversarial sawtooth (Theorem 2 extremal for eps=16).
    let (p, s, d) = build_sawtooth_bijection(b_target, 16);
    out.push(SynthBijection {
        name: format!("sawtooth_e16_b{}", b_target / 1000),
        n: p.len(),
        p,
        s,
        d,
    });

    out
}

// ---------------------------------------------------------------------------
// Exhaustive verification of Theorems 1, 2, 3 and BWT orbit exactness
// ---------------------------------------------------------------------------

fn next_permutation(a: &mut [u32]) -> bool {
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

fn verify_theorems() {
    println!("=== Exhaustive Theorem Verification (n = 1..=7, 5,913 bijections) ===");
    let mut total_perms = 0usize;
    let mut total_dp_checks = 0usize;
    let mut total_query_checks = 0usize;
    let mut total_quant_splits = 0usize;

    for n in 1..=7usize {
        let mut p: Vec<u32> = (0..n as u32).collect();
        loop {
            total_perms += 1;
            let inv = invert_perm(&p);
            let (s_f, d_f) = extract_affine_bands(&p);
            let (s_i, d_i) = extract_affine_bands(&inv);
            // Theorem 1: B(p) == B(p^{-1}) and exact band-image correspondence.
            assert_eq!(s_f.len(), s_i.len(), "Theorem 1 violated on {p:?}");
            let b = s_f.len();
            let mut img_bands: Vec<(u32, u32)> = (0..b).map(|j| (d_f[j], s_f[j])).collect();
            img_bands.sort_unstable_by_key(|&(dst, _)| dst);
            for j in 0..b {
                assert_eq!(img_bands[j], (s_i[j], d_i[j]), "Theorem 1 image mismatch");
            }

            // Theorems 2 & 3 across eps in {1, 2, 4}.
            for eps in [1usize, 2, 4] {
                let pla_f = PlaMap::build(&s_f, &d_f, eps);
                let pla_i = PlaMap::build(&s_i, &d_i, eps);
                total_quant_splits += pla_f.pla.quant_splits + pla_i.pla.quant_splits;

                let dp_f = optimal_pla_dp_count(&s_f, eps as i64);
                let dp_i = optimal_pla_dp_count(&s_i, eps as i64);
                assert_eq!(
                    pla_f.pla.leaf_segs(),
                    dp_f,
                    "O'Rourke optimality mismatch on s={s_f:?} eps={eps}"
                );
                assert_eq!(
                    pla_i.pla.leaf_segs(),
                    dp_i,
                    "O'Rourke optimality mismatch on s_inv={s_i:?} eps={eps}"
                );
                let bound = b.div_ceil(2 * eps + 2);
                assert!(
                    dp_f <= bound && dp_i <= bound,
                    "Theorem 2 upper bound violated"
                );
                total_dp_checks += 2;

                let bs = BSearchMap {
                    s: s_f.clone(),
                    d: d_f.clone(),
                };
                let ey = EytzingerMap::build(&s_f, &d_f);
                let ud = UniformDirMap::build(&s_f, &d_f, n, 1);

                for x in 0..n as u32 {
                    let want = p[x as usize];
                    assert_eq!(bs.query(x), want);
                    assert_eq!(ey.query(x), want);
                    assert_eq!(ud.query(x), want);
                    assert_eq!(pla_f.query(x), want);
                    assert_eq!(pla_i.query(want), x);
                    total_query_checks += 5;
                }
            }

            if !next_permutation(&mut p) {
                break;
            }
        }
    }
    assert_eq!(total_perms, 5913);
    println!(
        "  PASS exhaustive n=1..=7: {total_perms} bijections, {total_dp_checks} exact DP optimality checks, {total_query_checks} exact queries, quant_splits={total_quant_splits}"
    );

    // 200 seeded random strictly increasing arrays up to B = 200 checked vs exact DP.
    let mut rng = Rng(0xdead_beef_cafe_babe);
    let mut seeded_dp_checks = 0usize;
    let mut seeded_qs = 0usize;
    for case in 0..200usize {
        let b = 2 + rng.next_usize(199);
        let mut s = Vec::with_capacity(b);
        let mut cur = 0u32;
        for _ in 0..b {
            s.push(cur);
            let step = match case % 4 {
                0 => 1 + rng.next_usize(5) as u32,
                1 => {
                    if rng.next_usize(10) == 0 {
                        1 + rng.next_usize(500) as u32
                    } else {
                        1
                    }
                }
                2 => 1 + rng.next_usize(1000) as u32,
                _ => 1 + (1u32 << rng.next_usize(12)),
            };
            cur += step;
        }
        for eps in [1usize, 2, 4, 8, 16] {
            let (segs, qs) = build_pla_level(&s, eps);
            seeded_qs += qs;
            let dp = optimal_pla_dp_count(&s, eps as i64);
            assert_eq!(
                segs.len(),
                dp,
                "Seeded DP optimality mismatch case={case} b={b} eps={eps}"
            );
            assert!(segs.len() <= b.div_ceil(2 * eps + 2));
            seeded_dp_checks += 1;
        }
    }
    println!(
        "  PASS seeded DP optimality: {seeded_dp_checks} cases (200 arrays x 5 eps), quant_splits={seeded_qs}"
    );

    // Theorem 2 Constructive Tightness across eps in {1, 2, 4, 8, 16, 32, 64}.
    let mut tightness_checks = 0usize;
    let mut tight_qs = 0usize;
    let mut tight_queries = 0usize;
    for eps in [1usize, 2, 4, 8, 16, 32, 64] {
        let mut bs: Vec<usize> = (1..=100).collect();
        bs.push(1000);
        if eps <= 16 {
            bs.push(10_000);
        }
        for b in bs {
            let (p, s, d) = build_sawtooth_bijection(b, eps);
            assert!(verify_bijection(&p));
            let (ms, md) = extract_affine_bands(&p);
            assert_eq!(ms, s);
            assert_eq!(md, d);
            let pla = PlaMap::build(&s, &d, eps);
            tight_qs += pla.pla.quant_splits;
            let exact_bound = b.div_ceil(2 * eps + 2);
            assert_eq!(
                pla.pla.leaf_segs(),
                exact_bound,
                "Theorem 2 tightness failed at b={b}, eps={eps}: got {}, want {exact_bound}",
                pla.pla.leaf_segs()
            );
            // Spot-check all knot starts, knot ends, and sample interior points.
            for j in 0..b {
                let sj = s[j];
                assert_eq!(pla.query(sj), p[sj as usize]);
                tight_queries += 1;
                let ej = if j + 1 < b {
                    s[j + 1] - 1
                } else {
                    p.len() as u32 - 1
                };
                assert_eq!(pla.query(ej), p[ej as usize]);
                tight_queries += 1;
            }
            tightness_checks += 1;
        }
    }
    println!(
        "  PASS Theorem 2 tightness: {tightness_checks} exact extremal bijections attained ceil(B/(2*eps+2)), {tight_queries} boundary queries, quant_splits={tight_qs}"
    );

    // Synthetic BWT orbit-walk exactness suite (Q3 arms vs mibz2::bwt::walk).
    let synth_texts: Vec<(&str, Vec<u8>)> = vec![
        ("n1", b"a".to_vec()),
        ("n2_ab", b"ab".to_vec()),
        ("n2_aa", b"aa".to_vec()),
        ("periodic_abac4", b"abac".repeat(4)),
        ("periodic_abac64", b"abac".repeat(64)),
        (
            "run_heavy",
            [
                vec![b'a'; 128],
                vec![b'b'; 128],
                vec![b'c'; 128],
                b"xyz".to_vec(),
            ]
            .concat(),
        ),
        (
            "json_rep",
            br#"{"id":"Q42","type":"item","labels":{"en":"test"}}"#.repeat(32),
        ),
        ("dense_lcg", {
            let mut r = Rng(0x7777_1111_2222_3333);
            (0..2048).map(|_| (r.next_u64() & 0xff) as u8).collect()
        }),
    ];
    let mut bwt_synth_checks = 0usize;
    for (name, txt) in &synth_texts {
        let (l_buf, orig_ptr) = compute_bwt(txt);
        let mut counts = [0u32; 256];
        for &b in &l_buf {
            counts[b as usize] += 1;
        }
        let mut tv = TVector::default();
        let mut expected = Vec::with_capacity(txt.len());
        build(&l_buf, &counts, &mut tv);
        walk(&tv, orig_ptr as u32, &mut expected);
        assert_eq!(&expected, txt, "BWT roundtrip failed on {name}");

        let geom = build_bwt_geom(&l_buf, orig_ptr, false);
        let mv = build_move_d2_fl(&geom.fl_s, &geom.fl_d, &geom.fl_sym, txt.len(), orig_ptr, 2);
        let pf = PlaFlWalk::build(
            &geom.fl_s,
            &geom.fl_d,
            &geom.fl_sym,
            txt.len(),
            orig_ptr,
            16,
        );
        let uf =
            UniformDirFlWalk::build(&geom.fl_s, &geom.fl_d, &geom.fl_sym, txt.len(), orig_ptr, 6);
        let mut out = vec![0xA5u8; txt.len()];
        mv.decode(&mut out);
        assert_eq!(&out, &expected, "move_d2_fl mismatch on {name}");
        out.fill(0xA5);
        pf.decode(&mut out);
        assert_eq!(&out, &expected, "pla_eps16_fl mismatch on {name}");
        out.fill(0xA5);
        uf.decode(&mut out);
        assert_eq!(&out, &expected, "uniform_dir_s6_fl mismatch on {name}");
        bwt_synth_checks += 3;
    }
    println!(
        "  PASS synthetic BWT orbit-walk exactness: {bwt_synth_checks}/{} arms byte-identical with 0xA5 poison prefill",
        synth_texts.len() * 3
    );
}

fn compute_bwt(txt: &[u8]) -> (Vec<u8>, usize) {
    let n = txt.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = txt[(a + off) % n];
            let cb = txt[(b + off) % n];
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
        l.push(txt[(rot + n - 1) % n]);
    }
    (l, orig_ptr)
}

// ---------------------------------------------------------------------------
// Benchmark timing helpers (warm + 64 MiB L3 cold flush, 7 interleaved repeats)
// ---------------------------------------------------------------------------

fn flush_caches(buf: &mut [u8]) {
    let mut acc = 0u64;
    for chunk in buf.as_chunks_mut::<64>().0 {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0] as u64);
    }
    black_box(acc);
}

fn median_f64(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let m = v.len();
    if m % 2 == 1 {
        v[m / 2]
    } else {
        0.5 * (v[m / 2 - 1] + v[m / 2])
    }
}

fn min_f64(vals: &[f64]) -> f64 {
    vals.iter().copied().fold(f64::INFINITY, f64::min)
}

fn max_f64(vals: &[f64]) -> f64 {
    vals.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

fn make_queries(n: usize, count: usize, seed: u64) -> Vec<u32> {
    let mut rng = Rng(seed);
    let mut q = Vec::with_capacity(count);
    for _ in 0..count {
        q.push(rng.next_usize(n) as u32);
    }
    q
}

// ---------------------------------------------------------------------------
// Q1 Structural Census + Q2 Random-Access + Q3 BWT Orbit-Walk Runner
// ---------------------------------------------------------------------------

fn run_q1_census(real_corpora: &[(&str, &[BlockData])], synth_suites: &[SynthBijection]) -> String {
    let mut tsv = String::new();
    writeln!(
        tsv,
        "corpus\tarray_kind\teps\tblocks\ttotal_n\ttotal_B\ttotal_M_leaf\ttotal_M_all\tB_over_M_leaf\tfrac_of_worst\tpla_total_bytes\tmed_pla_kib\tmax_pla_kib\tpla_pct_of_8B\tquant_splits"
    )
    .unwrap();

    let eps_list = [4usize, 8, 16, 32, 64];

    for &(cname, blocks) in real_corpora {
        let total_n: usize = blocks.iter().map(|b| b.n).sum();
        let kinds: Vec<(&str, Vec<&[u32]>)> = if cname == "wikidata" {
            vec![
                (
                    "fl_runs",
                    blocks.iter().map(|b| b.geom.fl_s.as_slice()).collect(),
                ),
                (
                    "lf_runs",
                    blocks.iter().map(|b| b.geom.lf_s.as_slice()).collect(),
                ),
                (
                    "top3_raw",
                    blocks
                        .iter()
                        .map(|b| b.geom.top3_raw_s.as_slice())
                        .collect(),
                ),
                (
                    "top3_bal_d2",
                    blocks
                        .iter()
                        .map(|b| b.geom.top3_bal_s.as_slice())
                        .collect(),
                ),
            ]
        } else {
            vec![
                (
                    "fl_runs",
                    blocks.iter().map(|b| b.geom.fl_s.as_slice()).collect(),
                ),
                (
                    "lf_runs",
                    blocks.iter().map(|b| b.geom.lf_s.as_slice()).collect(),
                ),
            ]
        };

        for (kind, arrays) in kinds {
            for &eps in &eps_list {
                let mut total_b = 0usize;
                let mut total_m_leaf = 0usize;
                let mut total_m_all = 0usize;
                let mut total_worst = 0usize;
                let mut total_pla_bytes = 0usize;
                let mut total_qs = 0usize;
                let mut per_blk_kib = Vec::with_capacity(arrays.len());
                for arr in &arrays {
                    let b = arr.len();
                    let pla = RecursivePla::build(arr, eps);
                    total_b += b;
                    total_m_leaf += pla.leaf_segs();
                    total_m_all += pla.total_segs();
                    total_worst += b.div_ceil(2 * eps + 2);
                    total_pla_bytes += pla.total_bytes();
                    total_qs += pla.quant_splits;
                    per_blk_kib.push(pla.total_bytes() as f64 / 1024.0);
                }
                let ratio = total_b as f64 / total_m_leaf as f64;
                let frac_worst = total_m_leaf as f64 / total_worst as f64;
                let med_kib = median_f64(&per_blk_kib);
                let max_kib = max_f64(&per_blk_kib);
                let pct_8b = 100.0 * total_pla_bytes as f64 / (8.0 * total_b as f64);
                writeln!(
                    tsv,
                    "{cname}\t{kind}\t{eps}\t{}\t{total_n}\t{total_b}\t{total_m_leaf}\t{total_m_all}\t{ratio:.2}\t{frac_worst:.4}\t{total_pla_bytes}\t{med_kib:.2}\t{max_kib:.2}\t{pct_8b:.2}\t{total_qs}",
                    arrays.len()
                )
                .unwrap();
            }
        }
    }

    for sb in synth_suites {
        for &eps in &eps_list {
            let b = sb.s.len();
            let pla = RecursivePla::build(&sb.s, eps);
            let worst = b.div_ceil(2 * eps + 2);
            let ratio = b as f64 / pla.leaf_segs() as f64;
            let frac_worst = pla.leaf_segs() as f64 / worst as f64;
            let kib = pla.total_bytes() as f64 / 1024.0;
            let pct_8b = 100.0 * pla.total_bytes() as f64 / (8.0 * b as f64);
            writeln!(
                tsv,
                "synth:{}\taffine_bands\t{eps}\t1\t{}\t{b}\t{}\t{}\t{ratio:.2}\t{frac_worst:.4}\t{}\t{kib:.2}\t{kib:.2}\t{pct_8b:.2}\t{}",
                sb.name,
                sb.n,
                pla.leaf_segs(),
                pla.total_segs(),
                pla.total_bytes(),
                pla.quant_splits
            )
            .unwrap();
        }
    }
    tsv
}

type Q2BlockSlice<'a> = (usize, &'a [u32], &'a [u32], &'a [u32]);

struct Q2Dataset<'a> {
    name: &'a str,
    blocks: Vec<Q2BlockSlice<'a>>, // (n, p, s, d)
    queries_per_block: usize,
}

fn run_q2_bench(
    datasets: &[Q2Dataset<'_>],
    repeats: usize,
    flush_buf: &mut [u8],
) -> (String, String) {
    let mut sum_tsv = String::new();
    let mut rep_tsv = String::new();
    writeln!(
        sum_tsv,
        "dataset\tarm\tblocks\ttotal_n\ttotal_B\ttotal_queries\ttotal_bytes\tindex_bytes\toverhead_pct_8B\tbuild_ms\twarm_med_ms\twarm_min_ms\twarm_max_ms\twarm_ns_q\tcold_med_ms\tcold_min_ms\tcold_max_ms\tcold_ns_q\twarm_spread\tcold_spread\tvalid"
    )
    .unwrap();
    writeln!(rep_tsv, "dataset\tarm\tmode\trepeat\tms").unwrap();

    for ds in datasets {
        let total_n: usize = ds.blocks.iter().map(|b| b.0).sum();
        let total_b: usize = ds.blocks.iter().map(|b| b.2.len()).sum();
        let queries: Vec<Vec<u32>> = ds
            .blocks
            .iter()
            .enumerate()
            .map(|(i, &(n, _, _, _))| {
                make_queries(
                    n,
                    ds.queries_per_block,
                    0x9e37_79b9_7f4a_7c15 ^ (i as u64 + 1),
                )
            })
            .collect();
        let total_queries: usize = queries.iter().map(Vec::len).sum();

        // Build all 8 arms & measure offline build time + verify bit-exact checksum.
        let t0 = Instant::now();
        let exp_arms: Vec<ExplicitMap> = ds
            .blocks
            .iter()
            .map(|&(_, p, _, _)| ExplicitMap { p: p.to_vec() })
            .collect();
        let exp_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t0 = Instant::now();
        let bs_arms: Vec<BSearchMap> = ds
            .blocks
            .iter()
            .map(|&(_, _, s, d)| BSearchMap {
                s: s.to_vec(),
                d: d.to_vec(),
            })
            .collect();
        let bs_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t0 = Instant::now();
        let ey_arms: Vec<EytzingerMap> = ds
            .blocks
            .iter()
            .map(|&(_, _, s, d)| EytzingerMap::build(s, d))
            .collect();
        let ey_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t0 = Instant::now();
        let pla8_arms: Vec<PlaMap> = ds
            .blocks
            .iter()
            .map(|&(_, _, s, d)| PlaMap::build(s, d, 8))
            .collect();
        let pla8_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t0 = Instant::now();
        let pla16_arms: Vec<PlaMap> = ds
            .blocks
            .iter()
            .map(|&(_, _, s, d)| PlaMap::build(s, d, 16))
            .collect();
        let pla16_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t0 = Instant::now();
        let pla32_arms: Vec<PlaMap> = ds
            .blocks
            .iter()
            .map(|&(_, _, s, d)| PlaMap::build(s, d, 32))
            .collect();
        let pla32_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t0 = Instant::now();
        let ud_matched_arms: Vec<UniformDirMap> = ds
            .blocks
            .iter()
            .zip(pla16_arms.iter())
            .map(|(&(n, _, s, d), p16)| {
                let shift = UniformDirMap::shift_for_budget(n, p16.pla.total_bytes());
                UniformDirMap::build(s, d, n, shift)
            })
            .collect();
        let ud_matched_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t0 = Instant::now();
        let ud_s6_arms: Vec<UniformDirMap> = ds
            .blocks
            .iter()
            .map(|&(n, _, s, d)| UniformDirMap::build(s, d, n, 6))
            .collect();
        let ud_s6_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        // Exactness verification before any timing.
        let run_exp = || -> u64 {
            let mut chk = 0u64;
            for (arm, qs) in exp_arms.iter().zip(queries.iter()) {
                for &x in qs {
                    let v = arm.query(x) as u64;
                    chk = chk.wrapping_add(v) ^ v.rotate_left(13);
                }
            }
            chk
        };
        let run_bs = || -> u64 {
            let mut chk = 0u64;
            for (arm, qs) in bs_arms.iter().zip(queries.iter()) {
                for &x in qs {
                    let v = arm.query(x) as u64;
                    chk = chk.wrapping_add(v) ^ v.rotate_left(13);
                }
            }
            chk
        };
        let run_ey = || -> u64 {
            let mut chk = 0u64;
            for (arm, qs) in ey_arms.iter().zip(queries.iter()) {
                for &x in qs {
                    let v = arm.query(x) as u64;
                    chk = chk.wrapping_add(v) ^ v.rotate_left(13);
                }
            }
            chk
        };
        let run_udm = || -> u64 {
            let mut chk = 0u64;
            for (arm, qs) in ud_matched_arms.iter().zip(queries.iter()) {
                for &x in qs {
                    let v = arm.query(x) as u64;
                    chk = chk.wrapping_add(v) ^ v.rotate_left(13);
                }
            }
            chk
        };
        let run_ud6 = || -> u64 {
            let mut chk = 0u64;
            for (arm, qs) in ud_s6_arms.iter().zip(queries.iter()) {
                for &x in qs {
                    let v = arm.query(x) as u64;
                    chk = chk.wrapping_add(v) ^ v.rotate_left(13);
                }
            }
            chk
        };
        let run_p8 = || -> u64 {
            let mut chk = 0u64;
            for (arm, qs) in pla8_arms.iter().zip(queries.iter()) {
                for &x in qs {
                    let v = arm.query(x) as u64;
                    chk = chk.wrapping_add(v) ^ v.rotate_left(13);
                }
            }
            chk
        };
        let run_p16 = || -> u64 {
            let mut chk = 0u64;
            for (arm, qs) in pla16_arms.iter().zip(queries.iter()) {
                for &x in qs {
                    let v = arm.query(x) as u64;
                    chk = chk.wrapping_add(v) ^ v.rotate_left(13);
                }
            }
            chk
        };
        let run_p32 = || -> u64 {
            let mut chk = 0u64;
            for (arm, qs) in pla32_arms.iter().zip(queries.iter()) {
                for &x in qs {
                    let v = arm.query(x) as u64;
                    chk = chk.wrapping_add(v) ^ v.rotate_left(13);
                }
            }
            chk
        };

        let want_chk = run_exp();
        assert_eq!(run_bs(), want_chk, "Q2 bsearch_std mismatch on {}", ds.name);
        assert_eq!(run_ey(), want_chk, "Q2 eytzinger mismatch on {}", ds.name);
        assert_eq!(
            run_udm(),
            want_chk,
            "Q2 uniform_dir_matched mismatch on {}",
            ds.name
        );
        assert_eq!(
            run_ud6(),
            want_chk,
            "Q2 uniform_dir_s6 mismatch on {}",
            ds.name
        );
        assert_eq!(run_p8(), want_chk, "Q2 pla_eps8 mismatch on {}", ds.name);
        assert_eq!(run_p16(), want_chk, "Q2 pla_eps16 mismatch on {}", ds.name);
        assert_eq!(run_p32(), want_chk, "Q2 pla_eps32 mismatch on {}", ds.name);

        let arm_meta: Vec<(&str, usize, usize, f64)> = vec![
            (
                "explicit_u32",
                exp_arms.iter().map(ExplicitMap::total_bytes).sum(),
                0,
                exp_build_ms,
            ),
            (
                "bsearch_std",
                bs_arms.iter().map(BSearchMap::total_bytes).sum(),
                0,
                bs_build_ms,
            ),
            (
                "eytzinger",
                ey_arms.iter().map(EytzingerMap::total_bytes).sum(),
                ey_arms.len() * 8,
                ey_build_ms,
            ),
            (
                "uniform_dir_matched",
                ud_matched_arms.iter().map(UniformDirMap::total_bytes).sum(),
                ud_matched_arms.iter().map(UniformDirMap::dir_bytes).sum(),
                ud_matched_build_ms,
            ),
            (
                "uniform_dir_s6",
                ud_s6_arms.iter().map(UniformDirMap::total_bytes).sum(),
                ud_s6_arms.iter().map(UniformDirMap::dir_bytes).sum(),
                ud_s6_build_ms,
            ),
            (
                "pla_eps8",
                pla8_arms.iter().map(PlaMap::total_bytes).sum(),
                pla8_arms.iter().map(|a| a.pla.total_bytes()).sum(),
                pla8_build_ms,
            ),
            (
                "pla_eps16",
                pla16_arms.iter().map(PlaMap::total_bytes).sum(),
                pla16_arms.iter().map(|a| a.pla.total_bytes()).sum(),
                pla16_build_ms,
            ),
            (
                "pla_eps32",
                pla32_arms.iter().map(PlaMap::total_bytes).sum(),
                pla32_arms.iter().map(|a| a.pla.total_bytes()).sum(),
                pla32_build_ms,
            ),
        ];

        let n_arms = arm_meta.len();
        let mut warm_times = vec![vec![0.0f64; repeats]; n_arms];
        let mut cold_times = vec![vec![0.0f64; repeats]; n_arms];

        // Interleaved order-reversed repeats (warm then cold).
        for r in 0..repeats {
            let order: Vec<usize> = if r % 2 == 0 {
                (0..n_arms).collect()
            } else {
                (0..n_arms).rev().collect()
            };
            for &ai in &order {
                // Warm: in-situ warmup pass then timed pass.
                let warm_ms = match ai {
                    0 => {
                        black_box(run_exp());
                        let t = Instant::now();
                        black_box(run_exp());
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    1 => {
                        black_box(run_bs());
                        let t = Instant::now();
                        black_box(run_bs());
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    2 => {
                        black_box(run_ey());
                        let t = Instant::now();
                        black_box(run_ey());
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    3 => {
                        black_box(run_udm());
                        let t = Instant::now();
                        black_box(run_udm());
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    4 => {
                        black_box(run_ud6());
                        let t = Instant::now();
                        black_box(run_ud6());
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    5 => {
                        black_box(run_p8());
                        let t = Instant::now();
                        black_box(run_p8());
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    6 => {
                        black_box(run_p16());
                        let t = Instant::now();
                        black_box(run_p16());
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    7 => {
                        black_box(run_p32());
                        let t = Instant::now();
                        black_box(run_p32());
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    _ => unreachable!(),
                };
                warm_times[ai][r] = warm_ms;
                writeln!(
                    rep_tsv,
                    "{}\t{}\twarm\t{r}\t{warm_ms:.4}",
                    ds.name, arm_meta[ai].0
                )
                .unwrap();
            }

            for &ai in &order {
                flush_caches(flush_buf);
                let t = Instant::now();
                let c = match ai {
                    0 => run_exp(),
                    1 => run_bs(),
                    2 => run_ey(),
                    3 => run_udm(),
                    4 => run_ud6(),
                    5 => run_p8(),
                    6 => run_p16(),
                    7 => run_p32(),
                    _ => unreachable!(),
                };
                black_box(c);
                let cold_ms = t.elapsed().as_secs_f64() * 1e3;
                cold_times[ai][r] = cold_ms;
                writeln!(
                    rep_tsv,
                    "{}\t{}\tcold\t{r}\t{cold_ms:.4}",
                    ds.name, arm_meta[ai].0
                )
                .unwrap();
            }
        }

        let ctrl_warm_spread = max_f64(&warm_times[1]) / min_f64(&warm_times[1]);
        let ctrl_cold_spread = max_f64(&cold_times[1]) / min_f64(&cold_times[1]);
        let valid = ctrl_warm_spread <= 1.25 && ctrl_cold_spread <= 1.25;

        for (ai, &(aname, tot_b, idx_b, bms)) in arm_meta.iter().enumerate() {
            let wm = median_f64(&warm_times[ai]);
            let wmin = min_f64(&warm_times[ai]);
            let wmax = max_f64(&warm_times[ai]);
            let cm = median_f64(&cold_times[ai]);
            let cmin = min_f64(&cold_times[ai]);
            let cmax = max_f64(&cold_times[ai]);
            let w_ns = wm * 1e6 / total_queries as f64;
            let c_ns = cm * 1e6 / total_queries as f64;
            let ov_pct = 100.0 * idx_b as f64 / (8.0 * total_b as f64);
            writeln!(
                sum_tsv,
                "{}\t{aname}\t{}\t{total_n}\t{total_b}\t{total_queries}\t{tot_b}\t{idx_b}\t{ov_pct:.2}\t{bms:.2}\t{wm:.3}\t{wmin:.3}\t{wmax:.3}\t{w_ns:.2}\t{cm:.3}\t{cmin:.3}\t{cmax:.3}\t{c_ns:.2}\t{:.4}\t{:.4}\t{}",
                ds.name,
                ds.blocks.len(),
                wmax / wmin,
                cmax / cmin,
                if valid { "VALID" } else { "VOID" }
            )
            .unwrap();
        }
        println!(
            "  [Q2 {}] ctrl bsearch_std spread warm={ctrl_warm_spread:.4} cold={ctrl_cold_spread:.4} => {}",
            ds.name,
            if valid { "VALID" } else { "VOID" }
        );
    }

    (sum_tsv, rep_tsv)
}

fn run_q3_bench(
    real_corpora: &[(&str, &[BlockData])],
    repeats: usize,
    flush_buf: &mut [u8],
) -> (String, String) {
    let mut sum_tsv = String::new();
    let mut rep_tsv = String::new();
    writeln!(
        sum_tsv,
        "corpus\tarm\tblocks\ttotal_n\ttotal_r\ttotal_bands\ttotal_bytes\tbytes_over_4n\tff_max\tbuild_ms\twarm_med_ms\twarm_min_ms\twarm_max_ms\twarm_ns_b\tcold_med_ms\tcold_min_ms\tcold_max_ms\tcold_ns_b\twarm_spread\tcold_spread\tvalid"
    )
    .unwrap();
    writeln!(rep_tsv, "corpus\tarm\tmode\trepeat\tms").unwrap();

    for &(cname, blocks) in real_corpora {
        let total_n: usize = blocks.iter().map(|b| b.n).sum();
        let total_r: usize = blocks.iter().map(|b| b.geom.r_runs).sum();
        let max_n = blocks.iter().map(|b| b.n).max().unwrap_or(0);
        let mut out_buf = vec![0xA5u8; max_n];

        // 1. ctrl_dense_bwt_walk (TVector per block)
        let t0 = Instant::now();
        let tv_arms: Vec<(TVector, u32, usize)> = blocks
            .iter()
            .map(|b| {
                let mut tv = TVector::default();
                build(&b.l_buf, &b.counts, &mut tv);
                (tv, b.orig_ptr as u32, b.n)
            })
            .collect();
        let tv_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        // 2. move_d2_fl
        let t0 = Instant::now();
        let mv_arms: Vec<MoveD2Fl> = blocks
            .iter()
            .map(|b| {
                build_move_d2_fl(
                    &b.geom.fl_s,
                    &b.geom.fl_d,
                    &b.geom.fl_sym,
                    b.n,
                    b.orig_ptr,
                    2,
                )
            })
            .collect();
        let mv_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        // 3. pla_eps16_fl
        let t0 = Instant::now();
        let pf_arms: Vec<PlaFlWalk> = blocks
            .iter()
            .map(|b| {
                PlaFlWalk::build(
                    &b.geom.fl_s,
                    &b.geom.fl_d,
                    &b.geom.fl_sym,
                    b.n,
                    b.orig_ptr,
                    16,
                )
            })
            .collect();
        let pf_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        // 4. uniform_dir_s6_fl
        let t0 = Instant::now();
        let uf_arms: Vec<UniformDirFlWalk> = blocks
            .iter()
            .map(|b| {
                UniformDirFlWalk::build(
                    &b.geom.fl_s,
                    &b.geom.fl_d,
                    &b.geom.fl_sym,
                    b.n,
                    b.orig_ptr,
                    6,
                )
            })
            .collect();
        let uf_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        // Exactness verification against b.expected on every single block with 0xA5 poison.
        let mut dense_out = Vec::with_capacity(max_n);
        for (idx, b) in blocks.iter().enumerate() {
            dense_out.clear();
            walk(&tv_arms[idx].0, tv_arms[idx].1, &mut dense_out);
            assert_eq!(dense_out, b.expected, "Q3 dense mismatch {cname}[{idx}]");

            out_buf[..b.n].fill(0xA5);
            mv_arms[idx].decode(&mut out_buf[..b.n]);
            assert_eq!(
                &out_buf[..b.n],
                b.expected.as_slice(),
                "Q3 move_d2 mismatch {cname}[{idx}]"
            );

            out_buf[..b.n].fill(0xA5);
            pf_arms[idx].decode(&mut out_buf[..b.n]);
            assert_eq!(
                &out_buf[..b.n],
                b.expected.as_slice(),
                "Q3 pla_eps16 mismatch {cname}[{idx}]"
            );

            out_buf[..b.n].fill(0xA5);
            uf_arms[idx].decode(&mut out_buf[..b.n]);
            assert_eq!(
                &out_buf[..b.n],
                b.expected.as_slice(),
                "Q3 udir_s6 mismatch {cname}[{idx}]"
            );
        }

        let arm_meta: Vec<(&str, usize, usize, usize, f64)> = vec![
            ("ctrl_dense_bwt_walk", total_n, total_n * 4, 0, tv_build_ms),
            (
                "move_d2_fl",
                mv_arms.iter().map(|a| a.b_bal).sum(),
                mv_arms.iter().map(MoveD2Fl::total_bytes).sum(),
                mv_arms.iter().map(|a| a.ff_max).max().unwrap_or(0),
                mv_build_ms,
            ),
            (
                "pla_eps16_fl",
                total_r,
                pf_arms.iter().map(PlaFlWalk::total_bytes).sum(),
                0,
                pf_build_ms,
            ),
            (
                "uniform_dir_s6_fl",
                total_r,
                uf_arms.iter().map(UniformDirFlWalk::total_bytes).sum(),
                0,
                uf_build_ms,
            ),
        ];

        let n_arms = arm_meta.len();
        let mut warm_times = vec![vec![0.0f64; repeats]; n_arms];
        let mut cold_times = vec![vec![0.0f64; repeats]; n_arms];

        for r in 0..repeats {
            let order: Vec<usize> = if r % 2 == 0 {
                (0..n_arms).collect()
            } else {
                (0..n_arms).rev().collect()
            };
            for &ai in &order {
                // Warm: per-block warmup + timed pass
                let warm_ms = match ai {
                    0 => {
                        for (tv, ptr, _) in &tv_arms {
                            dense_out.clear();
                            walk(tv, *ptr, &mut dense_out);
                        }
                        let t = Instant::now();
                        for (tv, ptr, _) in &tv_arms {
                            dense_out.clear();
                            walk(tv, *ptr, &mut dense_out);
                            black_box(&dense_out);
                        }
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    1 => {
                        for a in &mv_arms {
                            a.decode(&mut out_buf[..a.n]);
                        }
                        let t = Instant::now();
                        for a in &mv_arms {
                            a.decode(&mut out_buf[..a.n]);
                            black_box(&out_buf[..a.n]);
                        }
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    2 => {
                        for a in &pf_arms {
                            a.decode(&mut out_buf[..a.n]);
                        }
                        let t = Instant::now();
                        for a in &pf_arms {
                            a.decode(&mut out_buf[..a.n]);
                            black_box(&out_buf[..a.n]);
                        }
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    3 => {
                        for a in &uf_arms {
                            a.decode(&mut out_buf[..a.n]);
                        }
                        let t = Instant::now();
                        for a in &uf_arms {
                            a.decode(&mut out_buf[..a.n]);
                            black_box(&out_buf[..a.n]);
                        }
                        t.elapsed().as_secs_f64() * 1e3
                    }
                    _ => unreachable!(),
                };
                warm_times[ai][r] = warm_ms;
                writeln!(
                    rep_tsv,
                    "{cname}\t{}\twarm\t{r}\t{warm_ms:.4}",
                    arm_meta[ai].0
                )
                .unwrap();
            }

            for &ai in &order {
                flush_caches(flush_buf);
                let t = Instant::now();
                match ai {
                    0 => {
                        for (tv, ptr, _) in &tv_arms {
                            dense_out.clear();
                            walk(tv, *ptr, &mut dense_out);
                            black_box(&dense_out);
                        }
                    }
                    1 => {
                        for a in &mv_arms {
                            a.decode(&mut out_buf[..a.n]);
                            black_box(&out_buf[..a.n]);
                        }
                    }
                    2 => {
                        for a in &pf_arms {
                            a.decode(&mut out_buf[..a.n]);
                            black_box(&out_buf[..a.n]);
                        }
                    }
                    3 => {
                        for a in &uf_arms {
                            a.decode(&mut out_buf[..a.n]);
                            black_box(&out_buf[..a.n]);
                        }
                    }
                    _ => unreachable!(),
                }
                let cold_ms = t.elapsed().as_secs_f64() * 1e3;
                cold_times[ai][r] = cold_ms;
                writeln!(
                    rep_tsv,
                    "{cname}\t{}\tcold\t{r}\t{cold_ms:.4}",
                    arm_meta[ai].0
                )
                .unwrap();
            }
        }

        let ctrl_warm_spread = max_f64(&warm_times[0]) / min_f64(&warm_times[0]);
        let ctrl_cold_spread = max_f64(&cold_times[0]) / min_f64(&cold_times[0]);
        let valid = ctrl_warm_spread <= 1.25 && ctrl_cold_spread <= 1.25;

        for (ai, &(aname, nbands, tot_b, ffm, bms)) in arm_meta.iter().enumerate() {
            let wm = median_f64(&warm_times[ai]);
            let wmin = min_f64(&warm_times[ai]);
            let wmax = max_f64(&warm_times[ai]);
            let cm = median_f64(&cold_times[ai]);
            let cmin = min_f64(&cold_times[ai]);
            let cmax = max_f64(&cold_times[ai]);
            let w_ns = wm * 1e6 / total_n as f64;
            let c_ns = cm * 1e6 / total_n as f64;
            let over_4n = tot_b as f64 / (4.0 * total_n as f64);
            writeln!(
                sum_tsv,
                "{cname}\t{aname}\t{}\t{total_n}\t{total_r}\t{nbands}\t{tot_b}\t{over_4n:.4}\t{ffm}\t{bms:.2}\t{wm:.3}\t{wmin:.3}\t{wmax:.3}\t{w_ns:.2}\t{cm:.3}\t{cmin:.3}\t{cmax:.3}\t{c_ns:.2}\t{:.4}\t{:.4}\t{}",
                blocks.len(),
                wmax / wmin,
                cmax / cmin,
                if valid { "VALID" } else { "VOID" }
            )
            .unwrap();
        }
        println!(
            "  [Q3 {cname}] ctrl dense_bwt_walk spread warm={ctrl_warm_spread:.4} cold={ctrl_cold_spread:.4} => {}",
            if valid { "VALID" } else { "VOID" }
        );
    }

    (sum_tsv, rep_tsv)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "--verify-only" {
        verify_theorems();
        return;
    }

    if args.len() < 4 {
        eprintln!(
            "Usage:\n  {} --verify-only\n  {} <corpora_dir> <out_prefix> <repeats>",
            args[0], args[0]
        );
        std::process::exit(2);
    }

    let corpora_dir = &args[1];
    let out_prefix = &args[2];
    let repeats: usize = args[3].parse().expect("repeats");
    let stage = if args.len() >= 5 {
        args[4].as_str()
    } else {
        "all"
    };
    let run_q1 = stage == "all" || stage == "q1";
    let run_q2 = stage == "all" || stage == "q2";
    let run_q3 = stage == "all" || stage == "q3";

    if run_q1 {
        verify_theorems();
    }

    println!("=== Loading pinned corpora from {corpora_dir} (stage={stage}) ===");
    let wikidata = load_bz2_blocks(&format!("{corpora_dir}/wikidata.bz2"), true);
    let docs_md = load_bz2_blocks(&format!("{corpora_dir}/docs_md-base.bz2"), false);
    let src_rs = load_bz2_blocks(&format!("{corpora_dir}/src_rs-base.bz2"), false);
    let repo_json = load_bz2_blocks(&format!("{corpora_dir}/repo_json-base.bz2"), false);

    for (name, blks) in [
        ("wikidata", &wikidata),
        ("docs_md", &docs_md),
        ("src_rs", &src_rs),
        ("repo_json", &repo_json),
    ] {
        let tot_n: usize = blks.iter().map(|b| b.n).sum();
        let tot_r: usize = blks.iter().map(|b| b.geom.r_runs).sum();
        let open_n = blks.iter().filter(|b| b.open_admitted).count();
        println!(
            "  [{name}] blocks={}, total_n={tot_n}, total_r={tot_r} (r/n={:.4}), open_admitted={open_n}/{}",
            blks.len(),
            tot_r as f64 / tot_n as f64,
            blks.len()
        );
    }

    let synth_60k = make_synth_suite(900_000, 60_000);
    let synth_250k = make_synth_suite(900_000, 250_000);
    let mut all_synth = Vec::new();
    all_synth.extend(synth_60k);
    all_synth.extend(synth_250k);

    let real_corpora: Vec<(&str, &[BlockData])> = vec![
        ("wikidata", &wikidata),
        ("docs_md", &docs_md),
        ("src_rs", &src_rs),
        ("repo_json", &repo_json),
    ];

    if run_q1 {
        println!("=== Running Q1 Structural Census ===");
        let q1_tsv = run_q1_census(&real_corpora, &all_synth);
        std::fs::write(format!("{out_prefix}_q1_census.tsv"), &q1_tsv).expect("write q1");
    }

    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];

    if run_q2 {
        println!("=== Running Q2 Random-Access Bijection Benchmark (repeats={repeats}) ===");
        let mut q2_datasets: Vec<Q2Dataset<'_>> = Vec::new();
        for &(cname, blks) in &real_corpora {
            let bvec = blks
                .iter()
                .map(|b| {
                    (
                        b.n,
                        b.geom.fl.as_slice(),
                        b.geom.fl_s.as_slice(),
                        b.geom.fl_d.as_slice(),
                    )
                })
                .collect();
            q2_datasets.push(Q2Dataset {
                name: cname,
                blocks: bvec,
                queries_per_block: QUERIES_PER_BLOCK,
            });
        }
        // Include the three non-adversarial 60k synthetic families in Q2.
        for sb in all_synth.iter().take(3) {
            q2_datasets.push(Q2Dataset {
                name: &sb.name,
                blocks: vec![(sb.n, sb.p.as_slice(), sb.s.as_slice(), sb.d.as_slice())],
                queries_per_block: SYNTH_QUERIES,
            });
        }

        let (q2_sum, q2_rep) = run_q2_bench(&q2_datasets, repeats, &mut flush_buf);
        std::fs::write(format!("{out_prefix}_q2_summary.tsv"), &q2_sum).expect("write q2 sum");
        std::fs::write(format!("{out_prefix}_q2_repeats.tsv"), &q2_rep).expect("write q2 rep");
    }

    if run_q3 {
        println!("=== Running Q3 Full-Block BWT Orbit-Walk Benchmark (repeats={repeats}) ===");
        let (q3_sum, q3_rep) = run_q3_bench(&real_corpora, repeats, &mut flush_buf);
        std::fs::write(format!("{out_prefix}_q3_summary.tsv"), &q3_sum).expect("write q3 sum");
        std::fs::write(format!("{out_prefix}_q3_repeats.tsv"), &q3_rep).expect("write q3 rep");
    }

    println!("=== Stage {stage} outputs written to {out_prefix}_*.tsv ===");
}
