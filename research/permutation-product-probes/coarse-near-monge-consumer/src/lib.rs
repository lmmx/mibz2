//! Coarsened near-Monge contiguous partitioning and paid BWT walk consumers.
//!
//! Frozen pre-data registration: `registration.md` (commit `b8c7dbb4`).
//! Standalone research crate: `#![forbid(unsafe_code)]`, zero edits to `src/`.

#![forbid(unsafe_code)]

pub mod consumers;

use near_monge_partitions::{AffineBands, MongeOracle};

// ---------------------------------------------------------------------------
// 1. Theorem 5: Penalized Squared-Span Monge Oracle (`gamma * span^2 + alpha`)
// ---------------------------------------------------------------------------

/// Squared-span convex Monge oracle with fixed per-slab penalty `alpha >= 0`:
/// `C(u, v) = gamma * (s[v] - s[u])^2 + alpha` for `0 <= u < v <= N`, `0` for `u == v`.
///
/// Theorem 5: in `KineticMongeSweep::pull`, every crossing comparison `g(v)` evaluates
/// strictly non-empty spans (`u_l < u_r < cur_v <= v`), so `alpha` cancels identically in
/// `g(v + 1) - g(v) = -2 * gamma * (s[u_r] - s[u_l]) * (s[v + 1] - s[v]) < 0`, leaving
/// `KineticMongeSweep` 100% bit-exact for every `alpha >= 0`.
pub struct PenalizedSqSpanOracle<'a> {
    pub s: &'a [u32],
    pub gamma: i128,
    pub alpha: i128,
}

impl<'a> MongeOracle for PenalizedSqSpanOracle<'a> {
    #[inline]
    fn cost(&self, u: usize, v: usize) -> i128 {
        if u == v {
            0
        } else {
            let span = (self.s[v] - self.s[u]) as i128;
            self.gamma * span * span + self.alpha
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Exact row-level partition evaluator (common objective across all solvers)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct RowPartitionMetrics {
    pub num_slabs: usize,
    pub total_rows: u64,
    pub in_slab_rows: u64,
    pub hhi_null: f64,
    pub min_slab_rows: u32,
    pub median_slab_rows: u32,
    pub p95_slab_rows: u32,
    pub max_slab_rows: u32,
    /// Exact row-level objective:
    /// `sum_k (gamma * |S_k|^2 + alpha) - lambda * in_slab_rows`.
    pub objective: i128,
}

impl RowPartitionMetrics {
    pub fn in_slab_frac(&self) -> f64 {
        self.in_slab_rows as f64 / self.total_rows.max(1) as f64
    }

    pub fn lift(&self) -> f64 {
        if self.hhi_null > 0.0 {
            self.in_slab_frac() / self.hhi_null
        } else {
            0.0
        }
    }
}

/// Evaluate exact row-level `FL` (equivalently `LF`) in-slab transitions and exact `i128`
/// objective for any contiguous row partition `0 = cuts[0] < cuts[1] < ... < cuts[K] = n`.
pub fn eval_row_partition(
    fl: &[u32],
    cuts: &[u32],
    gamma: i128,
    alpha: i128,
    lambda: i128,
) -> RowPartitionMetrics {
    let n = fl.len();
    assert!(
        cuts.len() >= 2 && cuts[0] == 0 && *cuts.last().unwrap() as usize == n,
        "invalid row cuts"
    );
    let k = cuts.len() - 1;
    let mut widths: Vec<u32> = Vec::with_capacity(k);
    let mut convex_cost = 0i128;
    let mut sum_sq_frac = 0.0f64;
    let nf = n.max(1) as f64;
    let mut in_slab_rows = 0u64;

    for w in cuts.windows(2) {
        let a = w[0];
        let b = w[1];
        assert!(a < b, "non-increasing row cuts");
        let span = b - a;
        widths.push(span);
        convex_cost += gamma * (span as i128) * (span as i128) + alpha;
        let frac = span as f64 / nf;
        sum_sq_frac += frac * frac;
        for &dst in &fl[a as usize..b as usize] {
            if dst >= a && dst < b {
                in_slab_rows += 1;
            }
        }
    }
    let objective = convex_cost - lambda * (in_slab_rows as i128);
    widths.sort_unstable();
    let min_slab_rows = *widths.first().unwrap_or(&0);
    let max_slab_rows = *widths.last().unwrap_or(&0);
    let median_slab_rows = widths[widths.len() / 2];
    let p95_slab_rows = widths[((widths.len() - 1) * 95) / 100];

    RowPartitionMetrics {
        num_slabs: k,
        total_rows: n as u64,
        in_slab_rows,
        hhi_null: sum_sq_frac,
        min_slab_rows,
        median_slab_rows,
        p95_slab_rows,
        max_slab_rows,
        objective,
    }
}

/// Convert band-index cuts `0 = b_0 < ... < b_K = B` into row cuts `0 = s[b_0] < ... < s[b_K] = n`.
pub fn band_cuts_to_row_cuts(bands: &AffineBands, band_cuts: &[usize]) -> Vec<u32> {
    band_cuts.iter().map(|&idx| bands.s[idx]).collect()
}

/// Build `k` uniform row-width cuts `0 = c_0 < ... < c_k = n`.
pub fn uniform_row_cuts(n: usize, k: usize) -> Vec<u32> {
    if n == 0 {
        return vec![0];
    }
    let k_eff = k.clamp(1, n);
    let mut cuts = Vec::with_capacity(k_eff + 1);
    cuts.push(0u32);
    for t in 1..k_eff {
        let pos = ((n as u64 * t as u64) / k_eff as u64) as u32;
        let prev = *cuts.last().unwrap();
        let max_pos = (n - (k_eff - t)) as u32;
        cuts.push(pos.clamp(prev + 1, max_pos));
    }
    cuts.push(n as u32);
    cuts
}

/// Build fixed-width uniform slabs of width `<= max_width` (`ceil(n / max_width)` slabs).
pub fn fixed_width_cuts(n: usize, max_width: u32) -> Vec<u32> {
    if n == 0 {
        return vec![0];
    }
    let k = (n as u32).div_ceil(max_width) as usize;
    uniform_row_cuts(n, k)
}

// ---------------------------------------------------------------------------
// 3. Direct run-space coarsened grids & O(r + M) transition-matrix aggregator
// ---------------------------------------------------------------------------

/// Maximal run `(byte, len)` of the BWT last column `L`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub byte: u8,
    pub len: u32,
}

/// Extract maximal runs of `ll` in one linear pass (`O(n)`).
pub fn extract_runs(ll: &[u8]) -> Vec<Run> {
    if ll.is_empty() {
        return Vec::new();
    }
    let mut runs = Vec::with_capacity(ll.len() / 8 + 16);
    let mut cur = ll[0];
    let mut len = 1u32;
    for &b in &ll[1..] {
        if b == cur {
            len += 1;
        } else {
            runs.push(Run { byte: cur, len });
            cur = b;
            len = 1;
        }
    }
    runs.push(Run { byte: cur, len });
    runs
}

/// Coarsened candidate cut grid `0 = cuts[0] < cuts[1] < ... < cuts[M] = n`.
#[derive(Clone, Debug)]
pub struct CoarseAtomGrid {
    pub n: usize,
    pub cuts: Vec<u32>,
}

impl CoarseAtomGrid {
    pub fn num_atoms(&self) -> usize {
        self.cuts.len().saturating_sub(1)
    }

    /// Active alphabet boundaries only (`M <= 256`, one atom per present byte value).
    pub fn alphabet(counts: &[u32; 256]) -> Self {
        let mut cuts = Vec::with_capacity(257);
        cuts.push(0u32);
        let mut acc = 0u32;
        for &c in counts {
            if c > 0 {
                acc += c;
                cuts.push(acc);
            }
        }
        Self {
            n: acc as usize,
            cuts,
        }
    }

    /// Alphabet boundaries with any bucket larger than `max_atom` split evenly into
    /// `ceil(cnt / max_atom)` sub-buckets (so every atom has width `<= max_atom`).
    pub fn alphabet_split(counts: &[u32; 256], max_atom: u32) -> Self {
        assert!(max_atom >= 1);
        let mut cuts = Vec::with_capacity(384);
        cuts.push(0u32);
        let mut acc = 0u32;
        for &c in counts {
            if c > 0 {
                let start = acc;
                let parts = c.div_ceil(max_atom);
                for p in 1..parts {
                    let sub = start + ((c as u64 * p as u64) / parts as u64) as u32;
                    if sub > *cuts.last().unwrap() {
                        cuts.push(sub);
                    }
                }
                acc += c;
                cuts.push(acc);
            }
        }
        Self {
            n: acc as usize,
            cuts,
        }
    }

    /// Uniform row grid of `g` equal-width atoms.
    pub fn uniform_grid(n: usize, g: usize) -> Self {
        Self {
            n,
            cuts: uniform_row_cuts(n, g),
        }
    }
}

/// Exact `M x M` coarse atom transition matrix `w_fl[q * m + p] = |{x in A_q : FL(x) in A_p}|`
/// plus its `(M+1) x (M+1)` 2D prefix-sum table `pref` for `O(1)` rectangular interval sums.
#[derive(Clone, Debug)]
pub struct CoarseTransitionMatrix {
    pub m: usize,
    pub w_fl: Vec<u32>,
    pub pref: Vec<u64>,
    pub scratch_bytes: usize,
}

impl CoarseTransitionMatrix {
    /// Exact total `FL` transitions staying inside `[cuts[u], cuts[v])` in `O(1)`.
    #[inline]
    pub fn in_slab(&self, u: usize, v: usize) -> u64 {
        let stride = self.m + 1;
        self.pref[v * stride + v] + self.pref[u * stride + u]
            - self.pref[u * stride + v]
            - self.pref[v * stride + u]
    }
}

/// Build the exact `M x M` `FL` atom-to-atom transition matrix directly from `Runs` and
/// `counts[256]` in `O(r + M)` time with ZERO `T`-vector and ZERO band-overlap graph.
///
/// Works for ANY strictly increasing candidate cut array `grid.cuts` (`alphabet`,
/// `alphabet_split`, or `uniform_grid`).
pub fn build_transition_matrix_from_runs(
    runs: &[Run],
    counts: &[u32; 256],
    grid: &CoarseAtomGrid,
) -> CoarseTransitionMatrix {
    let m = grid.num_atoms();
    if m == 0 || grid.n == 0 {
        return CoarseTransitionMatrix {
            m: 0,
            w_fl: Vec::new(),
            pref: vec![0],
            scratch_bytes: 0,
        };
    }

    let mut f_start = [0u32; 256];
    let mut dst_atom = [0usize; 256];
    let mut acc = 0u32;
    let mut cur_atom = 0usize;
    for b in 0..256 {
        f_start[b] = acc;
        while cur_atom + 1 < m && grid.cuts[cur_atom + 1] <= acc {
            cur_atom += 1;
        }
        dst_atom[b] = cur_atom;
        acc += counts[b];
    }
    debug_assert_eq!(acc as usize, grid.n);

    let mut occ = [0u32; 256];
    let mut w_fl = vec![0u32; m * m];
    let cuts = &grid.cuts;
    let mut y = 0u32;
    let mut p = 0usize;

    for &run in runs {
        let b = run.byte as usize;
        let mut rem = run.len;
        let mut dst = f_start[b] + occ[b];
        let mut q = dst_atom[b];
        while rem > 0 {
            let src_room = cuts[p + 1] - y;
            let dst_room = cuts[q + 1] - dst;
            let take = rem.min(src_room).min(dst_room);
            // LF maps source row y (atom p) -> dst (atom q), so FL maps atom q -> atom p.
            w_fl[q * m + p] += take;
            y += take;
            dst += take;
            rem -= take;
            if y == cuts[p + 1] && p + 1 < m {
                p += 1;
            }
            if dst == cuts[q + 1] && q + 1 < m {
                q += 1;
            }
        }
        dst_atom[b] = q;
        occ[b] += run.len;
    }

    // Build `(m + 1) x (m + 1)` 2D prefix sums for O(1) in-slab queries.
    let stride = m + 1;
    let mut pref = vec![0u64; stride * stride];
    for r in 0..m {
        let mut row_sum = 0u64;
        let src_row = &w_fl[r * m..(r + 1) * m];
        for c in 0..m {
            row_sum += src_row[c] as u64;
            pref[(r + 1) * stride + (c + 1)] = pref[r * stride + (c + 1)] + row_sum;
        }
    }

    let scratch_bytes = w_fl.len() * std::mem::size_of::<u32>()
        + pref.len() * std::mem::size_of::<u64>()
        + grid.cuts.len() * std::mem::size_of::<u32>()
        + 256 * (std::mem::size_of::<u32>() * 2 + std::mem::size_of::<usize>());

    CoarseTransitionMatrix {
        m,
        w_fl,
        pref,
        scratch_bytes,
    }
}

/// Reference `M x M` matrix computed directly from explicit `FL` (for bit-exact verification).
pub fn build_transition_matrix_from_fl(fl: &[u32], grid: &CoarseAtomGrid) -> Vec<u32> {
    let m = grid.num_atoms();
    let mut w_fl = vec![0u32; m * m];
    let cuts = &grid.cuts;
    for q in 0..m {
        let lo = cuts[q] as usize;
        let hi = cuts[q + 1] as usize;
        for &dst in &fl[lo..hi] {
            let p = cuts.partition_point(|&c| c <= dst) - 1;
            w_fl[q * m + p] += 1;
        }
    }
    w_fl
}

// ---------------------------------------------------------------------------
// 4. Exact O(M^2) Coarsened DP Solver & Exact Contiguous Hot-Core Selector
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct CoarseDpSolution {
    pub cuts: Vec<u32>,
    pub objective: i128,
    pub in_slab_rows: u64,
    pub scratch_bytes: usize,
}

/// Solve the exact contiguous partition DP over `grid` in `O(M^2)` time:
/// `min_{P} sum_{S in P} (gamma * |S|^2 + alpha - lambda * W_in(S))`
/// subject to optional hard maximum slab width `max_width` (`None` = unconstrained).
pub fn solve_coarse_dp(
    grid: &CoarseAtomGrid,
    mat: &CoarseTransitionMatrix,
    gamma: i128,
    alpha: i128,
    lambda: i128,
    max_width: Option<u32>,
) -> CoarseDpSolution {
    let m = grid.num_atoms();
    if m == 0 {
        return CoarseDpSolution {
            cuts: vec![0],
            objective: 0,
            in_slab_rows: 0,
            scratch_bytes: mat.scratch_bytes,
        };
    }
    let cuts = &grid.cuts;
    let mut dp = vec![i128::MAX / 4; m + 1];
    let mut parent = vec![0usize; m + 1];
    dp[0] = 0;

    for v in 1..=m {
        let rv = cuts[v];
        let mut best_val = i128::MAX / 4;
        let mut best_u = v - 1;
        for u in (0..v).rev() {
            let span = rv - cuts[u];
            if let Some(lim) = max_width {
                if span > lim && u < v - 1 {
                    break;
                }
            }
            let base = dp[u];
            if base >= i128::MAX / 8 {
                continue;
            }
            let w_in = mat.in_slab(u, v) as i128;
            let cost = gamma * (span as i128) * (span as i128) + alpha - lambda * w_in;
            let val = base + cost;
            if val <= best_val {
                best_val = val;
                best_u = u;
            }
        }
        dp[v] = best_val;
        parent[v] = best_u;
    }

    let mut rev_idx = Vec::new();
    let mut cur = m;
    rev_idx.push(cur);
    while cur > 0 {
        cur = parent[cur];
        rev_idx.push(cur);
    }
    rev_idx.reverse();

    let mut in_slab_rows = 0u64;
    for w in rev_idx.windows(2) {
        in_slab_rows += mat.in_slab(w[0], w[1]);
    }
    let row_cuts: Vec<u32> = rev_idx.iter().map(|&idx| cuts[idx]).collect();
    let dp_bytes =
        dp.len() * std::mem::size_of::<i128>() + parent.len() * std::mem::size_of::<usize>();

    CoarseDpSolution {
        cuts: row_cuts,
        objective: dp[m],
        in_slab_rows,
        scratch_bytes: mat.scratch_bytes + dp_bytes,
    }
}

/// Selected contiguous hot-core window `[start, start + width)` of exact width `width`
/// (clamped to `n`), plus its approximate atom-level retention estimate.
#[derive(Clone, Copy, Debug)]
pub struct CoreWindow {
    pub start: u32,
    pub end: u32,
    pub approx_in_core: u64,
}

/// Select the maximum-retention (`maximize = true`) or minimum-retention (`maximize = false`)
/// contiguous window of exact width `target_width` (clamped to `n`) from `grid` and `mat` in `O(M)`.
///
/// For every atom start `u`, finds the largest `v` with `cuts[v] - cuts[u] <= target_width`
/// (snapping the exact returned window to `[a, a + w)` with `a = cuts[u].min(n - w)`), so all
/// selected windows (`opt`, `mid`, `low`) have **identical width `w`**, identical memory bytes,
/// and identical visit count `w / n`.
pub fn select_fixed_width_core(
    grid: &CoarseAtomGrid,
    mat: &CoarseTransitionMatrix,
    target_width: u32,
    maximize: bool,
) -> CoreWindow {
    let n = grid.n as u32;
    let w = target_width.min(n);
    if w == n || grid.num_atoms() == 0 {
        return CoreWindow {
            start: 0,
            end: n,
            approx_in_core: n as u64,
        };
    }
    let m = grid.num_atoms();
    let cuts = &grid.cuts;
    let mut best_start = 0u32;
    let mut best_score = if maximize { 0u64 } else { u64::MAX };
    let mut v = 0usize;

    for u in 0..m {
        let a = cuts[u];
        if a + w > n {
            break;
        }
        let target_end = a + w;
        while v < m && cuts[v + 1] <= target_end {
            v += 1;
        }
        if v <= u {
            continue;
        }
        let covered_span = cuts[v] - a;
        // Scale to exact width `w` when the last partial atom is slightly short of `a + w`
        // (avoids biasing against windows whose atom grid ends just shy of `target_end`).
        let raw_in = mat.in_slab(u, v);
        let scaled = if covered_span > 0 {
            (raw_in as u128 * w as u128 / covered_span as u128) as u64
        } else {
            0
        };
        let better = if maximize {
            scaled > best_score
        } else {
            scaled < best_score
        };
        if better {
            best_score = scaled;
            best_start = a;
        }
    }

    CoreWindow {
        start: best_start,
        end: best_start + w,
        approx_in_core: best_score,
    }
}

/// Exact retention probability `p_stay(H) = |{x in H : LF(x) in H}| / |H|` (equal for `FL` and `LF`).
pub fn exact_window_retention(fl: &[u32], start: u32, end: u32) -> (u64, f64) {
    let mut inside = 0u64;
    for &dst in &fl[start as usize..end as usize] {
        if dst >= start && dst < end {
            inside += 1;
        }
    }
    let len = (end - start).max(1) as f64;
    (inside, inside as f64 / len)
}

// ---------------------------------------------------------------------------
// 5. Theorem 6: Exact Shortcut Utilization Law for Selective 2-Step LF^2
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutUtilization {
    pub width: usize,
    pub internal_edges: usize,
    pub orbit_runs: usize,
    pub odd_orbit_runs: usize,
    /// Exact executed 2-step jumps on one full single-cycle traversal starting at `orig_ptr`.
    pub executed_jumps: usize,
    /// Exact formula `(W + O(H)) / 2` (equals `executed_jumps` on any single-cycle traversal
    /// whenever `orig_ptr` does not split an interior orbit run of `H`; differs by at most 1 otherwise).
    pub formula_jumps: usize,
    /// Exact upper bound `W - floor(E(H) / 2)`.
    pub upper_bound_jumps: usize,
    /// Wasted table entries `W - executed_jumps` (rows in `H` jumped over by their predecessor in `H`).
    pub wasted_entries: usize,
}

/// Compute exact `LF^2` shortcut utilization on a single-cycle `LF` permutation (`tt[p] >> 8`)
/// for a contiguous hot core `H = [start, end)`.
///
/// Theorem 6: decomposing `H` along the cycle into maximal contiguous orbit runs of lengths
/// `L_1, ..., L_C` (`sum L_j = W`, `C = W - E(H)`), the number of executed 2-step jumps is
/// `sum ceil(L_j / 2) = (W + O(H)) / 2` (exact whenever `orig_ptr` does not lie strictly inside
/// an orbit run of `H`, and within `+/- 1` otherwise). Thus `J(H) = W` (100% utilization) holds
/// iff `E(H) = 0` (`p_stay = 0`, independent set), while maximizing `p_stay` drives `J(H) -> W/2`.
pub fn measure_lf2_utilization(
    lf_next: &[u32],
    orig_ptr: u32,
    start: usize,
    end: usize,
) -> ShortcutUtilization {
    let n = lf_next.len();
    let width = end - start;
    if n == 0 || width == 0 {
        return ShortcutUtilization {
            width: 0,
            internal_edges: 0,
            orbit_runs: 0,
            odd_orbit_runs: 0,
            executed_jumps: 0,
            formula_jumps: 0,
            upper_bound_jumps: 0,
            wasted_entries: 0,
        };
    }

    // 1. Exact simulation of 1-lane selective LF^2 traversal starting at `orig_ptr`.
    let mut executed_jumps = 0usize;
    let mut p = orig_ptr as usize;
    let mut rem = n;
    while rem >= 2 {
        if p >= start && p < end {
            executed_jumps += 1;
            let p1 = lf_next[p] as usize;
            p = lf_next[p1] as usize;
            rem -= 2;
        } else {
            p = lf_next[p] as usize;
            rem -= 1;
        }
    }

    // 2. Exact cycle-run decomposition along the traversal order starting at `orig_ptr`
    //    (linearizing the cycle at `orig_ptr` gives the exact run lengths seen by the walker).
    let mut internal_edges = 0usize;
    let mut orbit_runs = 0usize;
    let mut odd_orbit_runs = 0usize;
    let mut cur_run = 0usize;
    let mut cur = orig_ptr as usize;
    for _ in 0..n {
        let in_h = cur >= start && cur < end;
        let nxt = lf_next[cur] as usize;
        if in_h {
            if nxt >= start && nxt < end {
                internal_edges += 1;
            }
            cur_run += 1;
        } else if cur_run > 0 {
            orbit_runs += 1;
            if cur_run & 1 == 1 {
                odd_orbit_runs += 1;
            }
            cur_run = 0;
        }
        cur = nxt;
    }
    if cur_run > 0 {
        orbit_runs += 1;
        if cur_run & 1 == 1 {
            odd_orbit_runs += 1;
        }
    }

    let formula_jumps = (width + odd_orbit_runs) / 2;
    let upper_bound_jumps = width - (internal_edges / 2);
    let wasted_entries = width.saturating_sub(executed_jumps);

    ShortcutUtilization {
        width,
        internal_edges,
        orbit_runs,
        odd_orbit_runs,
        executed_jumps,
        formula_jumps,
        upper_bound_jumps,
        wasted_entries,
    }
}
