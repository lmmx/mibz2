//! Near-Monge contiguous partition structure of permutation and BWT objectives.
//!
//! Frozen pre-data registration: `registration.md` (commit `becf6122`).
//! Standalone research crate: `#![forbid(unsafe_code)]`, zero edits to `src/`.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// 1. Exact affine-band decomposition & Theorem 4 band-overlap graph
// ---------------------------------------------------------------------------

/// Maximal contiguous affine-band representation of a finite bijection `p: [0, n) -> [0, n)`.
/// Band `t` covers `[s[t], s[t+1])` with `p(x) = d[t] + (x - s[t])`.
#[derive(Clone, Debug)]
pub struct AffineBands {
    pub n: usize,
    /// Length `B + 1`: `s[0] = 0 < s[1] < ... < s[B] = n`.
    pub s: Vec<u32>,
    /// Length `B`: destination starts `d[t] = p(s[t])`.
    pub d: Vec<u32>,
}

impl AffineBands {
    pub fn len(&self) -> usize {
        self.d.len()
    }

    pub fn is_empty(&self) -> bool {
        self.d.is_empty()
    }

    pub fn width(&self, t: usize) -> usize {
        (self.s[t + 1] - self.s[t]) as usize
    }

    /// Extract maximal contiguous affine bands from an explicit bijection `p`.
    pub fn from_perm(p: &[u32]) -> Self {
        let n = p.len();
        if n == 0 {
            return Self {
                n: 0,
                s: vec![0],
                d: Vec::new(),
            };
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
        s.push(n as u32);
        Self { n, s, d }
    }

    /// Reconstruct explicit permutation (for exhaustive verification on small `n`).
    pub fn to_perm(&self) -> Vec<u32> {
        let mut p = vec![0u32; self.n];
        for t in 0..self.len() {
            let start = self.s[t] as usize;
            let end = self.s[t + 1] as usize;
            let dst = self.d[t];
            for (off, x) in (start..end).enumerate() {
                p[x] = dst + off as u32;
            }
        }
        p
    }
}

/// Directed band-overlap graph `G_band(p)` (Theorem 4).
#[derive(Clone, Debug)]
pub struct BandOverlapGraph {
    pub b: usize,
    pub n: usize,
    /// Directed overlap edges `(src_band, dst_band, overlap_rows)`.
    pub edges: Vec<(usize, usize, u32)>,
    /// Interior cut coincidences `|{d_a > 0} ∩ {s_b : 1 <= b < B}|`.
    pub coinc_interior_cuts: usize,
    /// Off-diagonal unordered pairs `(a, b, combined_rows)` with `a < b`, sorted by `(b, a)`.
    pub rects: Vec<(usize, usize, i128)>,
    /// Total self-loop rows `sum_a |p(I_a) ∩ I_a|`.
    pub self_loop_rows: u64,
}

/// Build the exact band-overlap graph `G_band(p)` in `O(B log B)` time by merging
/// the sorted source cuts and sorted image intervals (Theorem 4).
pub fn build_band_overlap_graph(bands: &AffineBands) -> BandOverlapGraph {
    let b = bands.len();
    let n = bands.n;
    if b == 0 {
        return BandOverlapGraph {
            b: 0,
            n: 0,
            edges: Vec::new(),
            coinc_interior_cuts: 0,
            rects: Vec::new(),
            self_loop_rows: 0,
        };
    }
    // Sort bands by image start `d[a]` so image intervals partition `[0, n)` in order.
    let mut img_order: Vec<usize> = (0..b).collect();
    img_order.sort_unstable_by_key(|&a| bands.d[a]);

    let mut edges = Vec::with_capacity(2 * b);
    let mut coinc_interior_cuts = 0usize;
    let mut i_img = 0usize; // index into img_order
    let mut i_src = 0usize; // index into source bands 0..b
    let mut pos = 0u32;

    while pos < n as u32 {
        let a = img_order[i_img];
        let img_end = bands.d[a] + (bands.s[a + 1] - bands.s[a]);
        let src_end = bands.s[i_src + 1];
        let next_pos = img_end.min(src_end);
        let ov = next_pos - pos;
        debug_assert!(ov > 0);
        edges.push((a, i_src, ov));
        pos = next_pos;
        let adv_img = pos == img_end;
        let adv_src = pos == src_end;
        if adv_img && adv_src && pos < n as u32 {
            coinc_interior_cuts += 1;
        }
        if adv_img {
            i_img += 1;
        }
        if adv_src {
            i_src += 1;
        }
    }

    // Theorem 4 exact identities.
    assert_eq!(
        edges.len(),
        2 * b - 1 - coinc_interior_cuts,
        "Theorem 4 edge-count identity violated"
    );
    let total_ov: u64 = edges.iter().map(|&(_, _, w)| w as u64).sum();
    assert_eq!(
        total_ov, n as u64,
        "Theorem 4 total-weight conservation violated"
    );

    // Aggregate off-diagonal undirected pairs `(min(a,b), max(a,b))` and self-loops.
    let mut self_loop_rows = 0u64;
    let mut pair_map: BTreeMap<(usize, usize), i128> = BTreeMap::new();
    for &(a, dst, w) in &edges {
        if a == dst {
            self_loop_rows += w as u64;
        } else {
            let (lo, hi) = if a < dst { (a, dst) } else { (dst, a) };
            *pair_map.entry((lo, hi)).or_insert(0) += w as i128;
        }
    }
    let mut rects: Vec<(usize, usize, i128)> = pair_map
        .into_iter()
        .map(|((lo, hi), w)| (lo, hi, w))
        .collect();
    rects.sort_unstable_by_key(|&(lo, hi, _)| (hi, lo));

    BandOverlapGraph {
        b,
        n,
        edges,
        coinc_interior_cuts,
        rects,
        self_loop_rows,
    }
}

// ---------------------------------------------------------------------------
// 2. Exact adjacent mixed difference census (`D_B(i, j)`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct MongeStats {
    pub n: usize,
    pub m_int: usize,
    pub m_all: usize,
    pub s_int: usize,
    pub s_all: usize,
    pub s_int_raw: usize,
    pub s_all_raw: usize,
    pub pos_int: usize,
    pub zero_int: usize,
    pub min_d: f64,
    pub max_d: f64,
}

impl MongeStats {
    pub fn density_int(&self) -> f64 {
        if self.m_int == 0 {
            0.0
        } else {
            self.s_int as f64 / self.m_int as f64
        }
    }

    pub fn density_all(&self) -> f64 {
        if self.m_all == 0 {
            0.0
        } else {
            self.s_all as f64 / self.m_all as f64
        }
    }
}

/// Evaluate adjacent mixed differences `D(i, j) = B[i,j+1] + B[i+1,j] - B[i,j] - B[i+1,j+1]`
/// for exact integer (`i128`) block costs `cost(i, j)` with `cost(k, k) == 0`.
pub fn census_i128<F>(n: usize, cost: F) -> MongeStats
where
    F: Fn(usize, usize) -> i128,
{
    let stride = n + 1;
    let mut mat = vec![0i128; stride * stride];
    for i in 0..n {
        for j in (i + 1)..=n {
            mat[i * stride + j] = cost(i, j);
        }
    }
    let mut st = MongeStats {
        n,
        m_int: if n >= 3 { (n - 1) * (n - 2) / 2 } else { 0 },
        m_all: if n >= 2 { n * (n - 1) / 2 } else { 0 },
        min_d: f64::INFINITY,
        max_d: f64::NEG_INFINITY,
        ..Default::default()
    };
    for i in 0..n.saturating_sub(1) {
        for j in (i + 1)..n {
            let d = mat[i * stride + (j + 1)] + mat[(i + 1) * stride + j]
                - mat[i * stride + j]
                - mat[(i + 1) * stride + (j + 1)];
            let df = d as f64;
            if df < st.min_d {
                st.min_d = df;
            }
            if df > st.max_d {
                st.max_d = df;
            }
            let is_int = j > i + 1;
            if d < 0 {
                st.s_all += 1;
                st.s_all_raw += 1;
                if is_int {
                    st.s_int += 1;
                    st.s_int_raw += 1;
                }
            } else if is_int {
                if d > 0 {
                    st.pos_int += 1;
                } else {
                    st.zero_int += 1;
                }
            }
        }
    }
    if st.m_all == 0 {
        st.min_d = 0.0;
        st.max_d = 0.0;
    }
    st
}

/// Evaluate adjacent mixed differences for floating-point (`f64`) block costs,
/// reporting both tolerance-guarded (`< -1e-12 * scale`) and raw (`< 0.0`) counts.
pub fn census_f64<F>(n: usize, cost: F) -> MongeStats
where
    F: Fn(usize, usize) -> f64,
{
    let stride = n + 1;
    let mut mat = vec![0.0f64; stride * stride];
    for i in 0..n {
        for j in (i + 1)..=n {
            mat[i * stride + j] = cost(i, j);
        }
    }
    let mut st = MongeStats {
        n,
        m_int: if n >= 3 { (n - 1) * (n - 2) / 2 } else { 0 },
        m_all: if n >= 2 { n * (n - 1) / 2 } else { 0 },
        min_d: f64::INFINITY,
        max_d: f64::NEG_INFINITY,
        ..Default::default()
    };
    for i in 0..n.saturating_sub(1) {
        for j in (i + 1)..n {
            let a = mat[i * stride + (j + 1)];
            let b = mat[(i + 1) * stride + j];
            let c = mat[i * stride + j];
            let e = mat[(i + 1) * stride + (j + 1)];
            let d = (a + b) - (c + e);
            let scale = a.abs().max(b.abs()).max(c.abs()).max(e.abs()).max(1.0);
            let tol = 1e-12 * scale;
            if d < st.min_d {
                st.min_d = d;
            }
            if d > st.max_d {
                st.max_d = d;
            }
            let is_int = j > i + 1;
            if d < 0.0 {
                st.s_all_raw += 1;
                if is_int {
                    st.s_int_raw += 1;
                }
            }
            if d < -tol {
                st.s_all += 1;
                if is_int {
                    st.s_int += 1;
                }
            } else if is_int {
                if d > tol {
                    st.pos_int += 1;
                } else {
                    st.zero_int += 1;
                }
            }
        }
    }
    if st.m_all == 0 {
        st.min_d = 0.0;
        st.max_d = 0.0;
    }
    st
}

/// Exact `ceil(log2(m + 1))` for `m >= 0`.
#[inline]
pub fn ceil_log2_plus_one(m: usize) -> i128 {
    if m == 0 {
        return 0;
    }
    let v = m + 1;
    (usize::BITS - (v - 1).leading_zeros()) as i128
}

/// Exact Theorem 2b closed-form violation count for `bsearch_ceil`.
pub fn theorem2b_exact_violations(n: usize) -> usize {
    if n < 3 {
        return 0;
    }
    let mut total = 0usize;
    let mut p = 2usize;
    while p < n {
        total += n - p;
        p <<= 1;
    }
    total
}

/// Exact `i128` prefix-sum helper for `O(1)` `L2` constant variance and `L2` affine regression SSE,
/// eliminating `f64` catastrophic cancellation on collinear / near-collinear sequences.
pub struct L2Prefix {
    px: Vec<i128>,
    px2: Vec<i128>,
    py: Vec<i128>,
    py2: Vec<i128>,
    pxy: Vec<i128>,
}

impl L2Prefix {
    /// Build exact `i128` prefix sums for `x_t = (s[t] - s[0])` and `y_t = t` (`0 <= t < N`).
    pub fn new(s: &[u32]) -> Self {
        let n = s.len() - 1;
        let x0 = s[0] as i128;
        let mut px = vec![0i128; n + 1];
        let mut px2 = vec![0i128; n + 1];
        let mut py = vec![0i128; n + 1];
        let mut py2 = vec![0i128; n + 1];
        let mut pxy = vec![0i128; n + 1];
        for t in 0..n {
            let x = s[t] as i128 - x0;
            let y = t as i128;
            px[t + 1] = px[t] + x;
            px2[t + 1] = px2[t] + x * x;
            py[t + 1] = py[t] + y;
            py2[t + 1] = py2[t] + y * y;
            pxy[t + 1] = pxy[t] + x * y;
        }
        Self {
            px,
            px2,
            py,
            py2,
            pxy,
        }
    }

    /// Constant-mean variance `sum_{t=i}^{j-1} (x_t - mean_x)^2` (Theorem 1 control, zero cancellation).
    #[inline]
    pub fn var_const_x(&self, i: usize, j: usize) -> f64 {
        if j <= i + 1 {
            return 0.0;
        }
        let m = (j - i) as i128;
        let sx = self.px[j] - self.px[i];
        let sx2 = self.px2[j] - self.px2[i];
        let m_sxx = m * sx2 - sx * sx;
        (m_sxx as f64) / (m as f64)
    }

    /// Optimal `L2` linear regression SSE `min_{a,b} sum_{t=i}^{j-1} (y_t - a*x_t - b)^2`,
    /// computed from exact `i128` numerator `(m*S_yy)*(m*S_xx) - (m*S_xy)^2` (identically `0` when collinear).
    #[inline]
    pub fn pla_l2_sse(&self, i: usize, j: usize) -> f64 {
        if j <= i + 2 {
            return 0.0;
        }
        let m = (j - i) as i128;
        let sx = self.px[j] - self.px[i];
        let sx2 = self.px2[j] - self.px2[i];
        let sy = self.py[j] - self.py[i];
        let sy2 = self.py2[j] - self.py2[i];
        let sxy = self.pxy[j] - self.pxy[i];
        let m_sxx = m * sx2 - sx * sx;
        let m_syy = m * sy2 - sy * sy;
        if m_sxx <= 0 {
            return (m_syy as f64) / (m as f64);
        }
        let m_sxy = m * sxy - sx * sy;
        let num = m_syy * m_sxx - m_sxy * m_sxy;
        if num <= 0 {
            0.0
        } else {
            (num as f64) / ((m as f64) * (m_sxx as f64))
        }
    }
}

/// Exact rational number `num / den` (`den > 0`) for exact `L_inf` Chebyshev PLA width.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rat {
    pub num: i128,
    pub den: i128,
}

impl Rat {
    #[inline]
    pub fn new(num: i128, den: i128) -> Self {
        assert!(den > 0);
        Self { num, den }
    }

    #[inline]
    pub fn zero() -> Self {
        Self { num: 0, den: 1 }
    }

    #[inline]
    pub fn cmp_gt(self, other: Self) -> bool {
        self.num * other.den > other.num * self.den
    }

    #[inline]
    pub fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

/// Exact cross product `(b - a) x (c - a)` in `i128`.
#[inline]
fn cross(a: (i128, i128), b: (i128, i128), c: (i128, i128)) -> i128 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// Exact minimum vertical Chebyshev strip width `2 * eps*(i, j) = max_x (U(x) - L(x))`
/// over points `{(s[t], t) : i <= t < j}` (strictly increasing `s[t]`), returned as exact `Rat`.
///
/// By Chebyshev / LP duality, `2 * eps*` equals the maximum vertical gap between the
/// upper convex hull `U` and lower convex hull `L`, attained at a vertex of `U` or `L`.
pub fn exact_pla_linf_width(s: &[u32], i: usize, j: usize) -> Rat {
    if j <= i + 2 {
        return Rat::zero();
    }
    let m = j - i;
    let x0 = s[i] as i128;
    let y0 = i as i128;
    let mut upper: Vec<(i128, i128)> = Vec::with_capacity(m);
    let mut lower: Vec<(i128, i128)> = Vec::with_capacity(m);
    for (t, &sx) in s.iter().enumerate().take(j).skip(i) {
        let pt = (sx as i128 - x0, t as i128 - y0);
        // Upper hull: clockwise turns only (cross >= 0 pops).
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], pt) >= 0 {
            upper.pop();
        }
        upper.push(pt);
        // Lower hull: counter-clockwise turns only (cross <= 0 pops).
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], pt) <= 0 {
            lower.pop();
        }
        lower.push(pt);
    }

    let mut best = Rat::zero();
    // Evaluate `U(x) - L(x)` at every interior vertex of `U` and `L` via two pointers.
    let mut li = 0usize;
    for &(ux, uy) in &upper {
        while li + 1 < lower.len() && lower[li + 1].0 < ux {
            li += 1;
        }
        let gap = if lower[li].0 == ux {
            Rat::new(uy - lower[li].1, 1)
        } else {
            let (x1, y1) = lower[li];
            let (x2, y2) = lower[li + 1];
            let dx = x2 - x1;
            let num = uy * dx - (y1 * dx + (y2 - y1) * (ux - x1));
            Rat::new(num, dx)
        };
        if gap.cmp_gt(best) {
            best = gap;
        }
    }
    let mut ui = 0usize;
    for &(lx, ly) in &lower {
        while ui + 1 < upper.len() && upper[ui + 1].0 < lx {
            ui += 1;
        }
        let gap = if upper[ui].0 == lx {
            Rat::new(upper[ui].1 - ly, 1)
        } else {
            let (x1, y1) = upper[ui];
            let (x2, y2) = upper[ui + 1];
            let dx = x2 - x1;
            let num = (y1 * dx + (y2 - y1) * (lx - x1)) - ly * dx;
            Rat::new(num, dx)
        };
        if gap.cmp_gt(best) {
            best = gap;
        }
    }
    best
}

/// Exact rational census of `pla_linf` (`D(i,j) < 0` checked via exact `i128` cross-multiplication).
pub fn census_pla_linf_exact(s: &[u32], n: usize) -> MongeStats {
    let stride = n + 1;
    let mut mat = vec![Rat::zero(); stride * stride];
    for i in 0..n {
        for j in (i + 1)..=n {
            mat[i * stride + j] = exact_pla_linf_width(s, i, j);
        }
    }
    let mut st = MongeStats {
        n,
        m_int: if n >= 3 { (n - 1) * (n - 2) / 2 } else { 0 },
        m_all: if n >= 2 { n * (n - 1) / 2 } else { 0 },
        min_d: f64::INFINITY,
        max_d: f64::NEG_INFINITY,
        ..Default::default()
    };
    for i in 0..n.saturating_sub(1) {
        for j in (i + 1)..n {
            // Compare a + b vs c + e exactly using reduced common denominator.
            let a = mat[i * stride + (j + 1)];
            let b = mat[(i + 1) * stride + j];
            let c = mat[i * stride + j];
            let e = mat[(i + 1) * stride + (j + 1)];
            let (lhs_n, lhs_d) = add_rat(a, b);
            let (rhs_n, rhs_d) = add_rat(c, e);
            // Cross-multiply in f64 only for min/max reporting; exact sign via i128 with gcd reduction.
            let g = gcd_i128(lhs_d, rhs_d);
            let sign_diff = lhs_n
                .checked_mul(rhs_d / g)
                .and_then(|x| rhs_n.checked_mul(lhs_d / g).map(|y| x - y));
            let cmp_neg = match sign_diff {
                Some(v) => v < 0,
                None => (a.to_f64() + b.to_f64()) < (c.to_f64() + e.to_f64()),
            };
            let cmp_pos = match sign_diff {
                Some(v) => v > 0,
                None => (a.to_f64() + b.to_f64()) > (c.to_f64() + e.to_f64()),
            };
            let df = (a.to_f64() + b.to_f64()) - (c.to_f64() + e.to_f64());
            if df < st.min_d {
                st.min_d = df;
            }
            if df > st.max_d {
                st.max_d = df;
            }
            let is_int = j > i + 1;
            if cmp_neg {
                st.s_all += 1;
                st.s_all_raw += 1;
                if is_int {
                    st.s_int += 1;
                    st.s_int_raw += 1;
                }
            } else if is_int {
                if cmp_pos {
                    st.pos_int += 1;
                } else {
                    st.zero_int += 1;
                }
            }
        }
    }
    if st.m_all == 0 {
        st.min_d = 0.0;
        st.max_d = 0.0;
    }
    st
}

#[inline]
fn gcd_i128(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

#[inline]
fn add_rat(a: Rat, b: Rat) -> (i128, i128) {
    let ga = gcd_i128(a.num, a.den);
    let (an, ad) = (a.num / ga, a.den / ga);
    let gb = gcd_i128(b.num, b.den);
    let (bn, bd) = (b.num / gb, b.den / gb);
    let g = gcd_i128(ad, bd);
    let num = an * (bd / g) + bn * (ad / g);
    let den = (ad / g) * bd;
    let g2 = gcd_i128(num, den);
    (num / g2, den / g2)
}

/// Exact image-component count `kappa(i, j)` of `union_{t=i}^{j-1} p(I_t)` on a prefix window `0..N`.
/// Since image intervals are pairwise disjoint, `kappa(i, j) = (j - i) - |{t in [i,j) : succ[t] in [i,j)}|`.
pub fn census_img_components(bands: &AffineBands, win_n: usize) -> MongeStats {
    let n = win_n.min(bands.len());
    // Map image left endpoint -> band index within 0..n.
    let mut left_to_band: BTreeMap<u32, usize> = BTreeMap::new();
    for (t, &dt) in bands.d.iter().enumerate().take(n) {
        left_to_band.insert(dt, t);
    }
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for t in 0..n {
        let right = bands.d[t] + (bands.s[t + 1] - bands.s[t]);
        if let Some(&u) = left_to_band.get(&right) {
            let (lo, hi) = if t < u { (t, u) } else { (u, t) };
            pairs.push((lo, hi));
        }
    }
    // 2D prefix sums for `count(i <= lo < hi < j)`.
    let stride = n + 1;
    let mut grid = vec![0i128; stride * stride];
    for &(lo, hi) in &pairs {
        grid[(lo + 1) * stride + (hi + 1)] += 1;
    }
    for r in 1..=n {
        for c in 1..=n {
            grid[r * stride + c] += grid[(r - 1) * stride + c] + grid[r * stride + (c - 1)]
                - grid[(r - 1) * stride + (c - 1)];
        }
    }
    let rect_sum = |i: usize, j: usize| -> i128 {
        grid[j * stride + j] - grid[i * stride + j] - grid[j * stride + i] + grid[i * stride + i]
    };
    census_i128(n, |i, j| (j - i) as i128 - rect_sum(i, j))
}

/// Exact distinct-destination-label count `B_dist(i, j)` (Theorem 3 exact anti-Monge).
pub fn census_distinct_labels(labels: &[u32]) -> MongeStats {
    let n = labels.len();
    let mut mat = vec![0i128; (n + 1) * (n + 1)];
    let stride = n + 1;
    let mut last_seen: BTreeMap<u32, usize> = BTreeMap::new();
    let mut prev = vec![None::<usize>; n];
    for (t, &c) in labels.iter().enumerate() {
        prev[t] = last_seen.insert(c, t);
    }
    for i in 0..n {
        let mut cnt = 0i128;
        for j in (i + 1)..=n {
            let is_new = match prev[j - 1] {
                Some(p) => p < i,
                None => true,
            };
            if is_new {
                cnt += 1;
            }
            mat[i * stride + j] = cnt;
        }
    }
    census_i128(n, |i, j| mat[i * stride + j])
}

/// Exact `band_locality` census on prefix window `0..win_n` using exact 2D prefix sums of
/// internal band-overlap weights `rects` falling inside `[0, win_n)`.
pub fn census_band_locality(
    s: &[u32],
    rects: &[(usize, usize, i128)],
    win_n: usize,
    gamma_num: i128,
    gamma_den: i128,
    lambda: i128,
) -> (MongeStats, usize) {
    let n = win_n;
    let stride = n + 1;
    let mut grid = vec![0i128; stride * stride];
    let mut active_rects = 0usize;
    for &(lo, hi, w) in rects {
        if hi < n {
            grid[(lo + 1) * stride + (hi + 1)] += w;
            active_rects += 1;
        }
    }
    for r in 1..=n {
        for c in 1..=n {
            grid[r * stride + c] += grid[(r - 1) * stride + c] + grid[r * stride + (c - 1)]
                - grid[(r - 1) * stride + (c - 1)];
        }
    }
    let rect_sum = |i: usize, j: usize| -> i128 {
        grid[j * stride + j] - grid[i * stride + j] - grid[j * stride + i] + grid[i * stride + i]
    };
    let stats = census_i128(n, |i, j| {
        let span = (s[j] - s[i]) as i128;
        // Scale by `gamma_den` so arithmetic stays 100% exact in `i128`.
        gamma_num * span * span - lambda * gamma_den * rect_sum(i, j)
    });
    (stats, active_rects)
}

// ---------------------------------------------------------------------------
// 3. Exact Kinetic Monge Tournament-Tree Solver (`O((N + r) log^3 N)`)
// ---------------------------------------------------------------------------

/// Constant-time convex Monge block-cost oracle `C(u, v)` (`0 <= u < v <= N`).
/// Must satisfy `C(i, j+1) + C(i+1, j) >= C(i, j) + C(i+1, j+1)` for all `0 <= i < j < N`.
pub trait MongeOracle {
    fn cost(&self, u: usize, v: usize) -> i128;
}

/// Squared-span Monge oracle `C(u, v) = gamma * (s[v] - s[u])^2`.
pub struct SqSpanOracle<'a> {
    pub s: &'a [u32],
    pub gamma: i128,
}

impl<'a> MongeOracle for SqSpanOracle<'a> {
    #[inline]
    fn cost(&self, u: usize, v: usize) -> i128 {
        let span = (self.s[v] - self.s[u]) as i128;
        self.gamma * span * span
    }
}

/// Linear-scan directory Monge oracle `C(u, v) = gamma * (s[v] - s[u]) * (v - u)`.
pub struct LinDirOracle<'a> {
    pub s: &'a [u32],
    pub gamma: i128,
}

impl<'a> MongeOracle for LinDirOracle<'a> {
    #[inline]
    fn cost(&self, u: usize, v: usize) -> i128 {
        let span = (self.s[v] - self.s[u]) as i128;
        self.gamma * span * (v - u) as i128
    }
}

/// Result of an exact contiguous partition DP.
#[derive(Clone, Debug)]
pub struct PartitionResult {
    pub dp: Vec<i128>,
    pub parent: Vec<usize>,
    pub melts: u64,
    pub bsearches: u64,
    pub range_updates: u64,
    pub peak_tree_bytes: usize,
}

impl PartitionResult {
    /// Reconstruct contiguous slab boundaries `0 = c_0 < c_1 < ... < c_K = N`.
    pub fn cuts(&self) -> Vec<usize> {
        let mut rev = Vec::new();
        let mut cur = self.dp.len() - 1;
        rev.push(cur);
        while cur > 0 {
            cur = self.parent[cur];
            rev.push(cur);
        }
        rev.reverse();
        rev
    }
}

/// Exact `O(N^2)` reference DP for verification and scaling comparison.
/// `rects` must contain `(a, b, w)` with `0 <= a < b < n`, `w >= 0` (positive reward subtracted).
pub fn dp_naive<O: MongeOracle>(
    n: usize,
    oracle: &O,
    rects: &[(usize, usize, i128)],
) -> PartitionResult {
    let mut by_b: Vec<Vec<(usize, i128)>> = vec![Vec::new(); n];
    for &(a, b, w) in rects {
        if b < n && a < b && w != 0 {
            by_b[b].push((a, w));
        }
    }
    let mut dp = vec![0i128; n + 1];
    let mut parent = vec![0usize; n + 1];
    let mut row_off = vec![0i128; n];

    for v in 1..=n {
        // Activate row u = v - 1.
        row_off[v - 1] = dp[v - 1];
        // Apply all rectangle rewards ending at b = v - 1: subtract w from all u <= a.
        for &(a, w) in &by_b[v - 1] {
            for r in &mut row_off[..=a] {
                *r -= w;
            }
        }
        let mut best_val = i128::MAX;
        let mut best_u = 0usize;
        for (u, &off) in row_off.iter().enumerate().take(v) {
            let val = off + oracle.cost(u, v);
            if val < best_val {
                best_val = val;
                best_u = u;
            }
        }
        dp[v] = best_val;
        parent[v] = best_u;
    }

    PartitionResult {
        dp,
        parent,
        melts: 0,
        bsearches: 0,
        range_updates: 0,
        peak_tree_bytes: n * std::mem::size_of::<i128>(),
    }
}

const INF_ROW: usize = usize::MAX;

#[derive(Clone, Copy, Debug)]
struct KtNode {
    lazy: i128,
    winner: usize,
    winner_off: i128,
    sub_cert_v: usize,
}

impl KtNode {
    fn empty(never: usize) -> Self {
        Self {
            lazy: 0,
            winner: INF_ROW,
            winner_off: 0,
            sub_cert_v: never,
        }
    }
}

/// Exact `O((N + r) log^3 N)` Kinetic Monge Tournament-Tree sweep implementing
/// Yanqiao Chen (`arXiv:2611.34733v1`) contiguous-partition DP with signed rectangle rewards.
pub struct KineticMongeSweep {
    n: usize,
    never: usize,
    cur_v: usize,
    nodes: Vec<KtNode>,
    melts: u64,
    bsearches: u64,
    range_updates: u64,
}

impl KineticMongeSweep {
    pub fn solve<O: MongeOracle>(
        n: usize,
        oracle: &O,
        rects: &[(usize, usize, i128)],
    ) -> PartitionResult {
        if n == 0 {
            return PartitionResult {
                dp: vec![0],
                parent: vec![0],
                melts: 0,
                bsearches: 0,
                range_updates: 0,
                peak_tree_bytes: 0,
            };
        }
        // Bucket rectangles by right endpoint `b` using CSR layout (`O(N + r)` memory).
        let mut counts = vec![0usize; n + 1];
        let mut total_r = 0usize;
        for &(a, b, w) in rects {
            if b < n && a < b && w != 0 {
                counts[b + 1] += 1;
                total_r += 1;
            }
        }
        for i in 1..=n {
            counts[i] += counts[i - 1];
        }
        let mut cursor = counts[..n].to_vec();
        let mut rect_a = vec![0usize; total_r];
        let mut rect_w = vec![0i128; total_r];
        for &(a, b, w) in rects {
            if b < n && a < b && w != 0 {
                let idx = cursor[b];
                rect_a[idx] = a;
                rect_w[idx] = w;
                cursor[b] += 1;
            }
        }

        let never = n + 1;
        let tree_len = 4 * n + 4;
        let mut solver = Self {
            n,
            never,
            cur_v: 1,
            nodes: vec![KtNode::empty(never); tree_len],
            melts: 0,
            bsearches: 0,
            range_updates: 0,
        };
        let mut dp = vec![0i128; n + 1];
        let mut parent = vec![0usize; n + 1];

        for v in 1..=n {
            solver.cur_v = v;
            // 1. Melt any certificates expiring at or before column `v`.
            if solver.nodes[1].sub_cert_v <= v {
                solver.melt(1, 0, n - 1, oracle);
            }
            // 2. Activate row `u = v - 1` with offset `dp[v - 1]`.
            solver.activate(1, 0, n - 1, v - 1, dp[v - 1], oracle);
            // 3. Apply all rectangles `(a, v - 1, w)` as prefix update `add(0..=a, -w)`.
            for idx in counts[v - 1]..counts[v] {
                let a = rect_a[idx];
                let w = rect_w[idx];
                solver.range_updates += 1;
                solver.prefix_add(1, 0, n - 1, a, -w, oracle);
            }
            // 4. Query global optimum at column `v` in `O(1)`.
            let root = solver.nodes[1];
            debug_assert!(root.winner < v);
            dp[v] = root.winner_off + oracle.cost(root.winner, v);
            parent[v] = root.winner;
        }

        let peak_tree_bytes = solver.nodes.len() * std::mem::size_of::<KtNode>()
            + counts.len() * std::mem::size_of::<usize>()
            + rect_a.len() * (std::mem::size_of::<usize>() + std::mem::size_of::<i128>());

        PartitionResult {
            dp,
            parent,
            melts: solver.melts,
            bsearches: solver.bsearches,
            range_updates: solver.range_updates,
            peak_tree_bytes,
        }
    }

    #[inline]
    fn apply_lazy(&mut self, idx: usize, delta: i128) {
        let node = &mut self.nodes[idx];
        node.lazy += delta;
        if node.winner != INF_ROW {
            node.winner_off += delta;
        }
    }

    #[inline]
    fn push(&mut self, idx: usize) {
        let delta = self.nodes[idx].lazy;
        if delta != 0 {
            self.apply_lazy(idx << 1, delta);
            self.apply_lazy((idx << 1) | 1, delta);
            self.nodes[idx].lazy = 0;
        }
    }

    /// Recompute internal node `idx` from its two children at current column `self.cur_v`.
    /// Precondition: `self.nodes[idx].lazy == 0`.
    #[inline]
    fn pull<O: MongeOracle>(&mut self, idx: usize, oracle: &O) {
        let cur_v = self.cur_v;
        let left = self.nodes[idx << 1];
        let right = self.nodes[(idx << 1) | 1];
        let sub_child = left.sub_cert_v.min(right.sub_cert_v);

        if left.winner == INF_ROW && right.winner == INF_ROW {
            self.nodes[idx] = KtNode::empty(self.never);
            return;
        }
        if left.winner == INF_ROW {
            self.nodes[idx] = KtNode {
                lazy: 0,
                winner: right.winner,
                winner_off: right.winner_off,
                sub_cert_v: sub_child,
            };
            return;
        }
        if right.winner == INF_ROW {
            self.nodes[idx] = KtNode {
                lazy: 0,
                winner: left.winner,
                winner_off: left.winner_off,
                sub_cert_v: sub_child,
            };
            return;
        }

        // Both active; invariant: `left.winner < right.winner`.
        let ul = left.winner;
        let ur = right.winner;
        let ol = left.winner_off;
        let or = right.winner_off;
        let vl = ol + oracle.cost(ul, cur_v);
        let vr = or + oracle.cost(ur, cur_v);

        if vl <= vr {
            let cert_v = if cur_v >= self.n {
                self.never
            } else {
                let g_end = (or + oracle.cost(ur, self.n)) - (ol + oracle.cost(ul, self.n));
                if g_end >= 0 {
                    self.never
                } else {
                    self.bsearches += 1;
                    let mut lo = cur_v + 1;
                    let mut hi = self.n;
                    while lo < hi {
                        let mid = lo + ((hi - lo) >> 1);
                        let g_mid = (or + oracle.cost(ur, mid)) - (ol + oracle.cost(ul, mid));
                        if g_mid < 0 {
                            hi = mid;
                        } else {
                            lo = mid + 1;
                        }
                    }
                    lo
                }
            };
            self.nodes[idx] = KtNode {
                lazy: 0,
                winner: ul,
                winner_off: ol,
                sub_cert_v: cert_v.min(sub_child),
            };
        } else {
            self.nodes[idx] = KtNode {
                lazy: 0,
                winner: ur,
                winner_off: or,
                sub_cert_v: sub_child,
            };
        }
    }

    fn melt<O: MongeOracle>(&mut self, idx: usize, l: usize, r: usize, oracle: &O) {
        let cur_v = self.cur_v;
        if self.nodes[idx].sub_cert_v > cur_v || l == r {
            return;
        }
        self.melts += 1;
        self.push(idx);
        let mid = l + ((r - l) >> 1);
        if self.nodes[idx << 1].sub_cert_v <= cur_v {
            self.melt(idx << 1, l, mid, oracle);
        }
        if self.nodes[(idx << 1) | 1].sub_cert_v <= cur_v {
            self.melt((idx << 1) | 1, mid + 1, r, oracle);
        }
        self.pull(idx, oracle);
    }

    fn activate<O: MongeOracle>(
        &mut self,
        idx: usize,
        l: usize,
        r: usize,
        u: usize,
        off_u: i128,
        oracle: &O,
    ) {
        if l == r {
            self.nodes[idx] = KtNode {
                lazy: 0,
                winner: u,
                winner_off: off_u,
                sub_cert_v: self.never,
            };
            return;
        }
        self.push(idx);
        let mid = l + ((r - l) >> 1);
        if u <= mid {
            self.activate(idx << 1, l, mid, u, off_u, oracle);
        } else {
            self.activate((idx << 1) | 1, mid + 1, r, u, off_u, oracle);
        }
        self.pull(idx, oracle);
    }

    fn prefix_add<O: MongeOracle>(
        &mut self,
        idx: usize,
        l: usize,
        r: usize,
        a: usize,
        delta: i128,
        oracle: &O,
    ) {
        if r <= a {
            self.apply_lazy(idx, delta);
            return;
        }
        self.push(idx);
        let mid = l + ((r - l) >> 1);
        self.prefix_add(idx << 1, l, mid, a, delta, oracle);
        if a > mid {
            self.prefix_add((idx << 1) | 1, mid + 1, r, a, delta, oracle);
        }
        self.pull(idx, oracle);
    }
}

// ---------------------------------------------------------------------------
// 4. Slab locality evaluation (Q3)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SlabLocalityMetrics {
    pub num_slabs: usize,
    pub total_rows: u64,
    pub in_slab_rows: u64,
    pub in_slab_nonself_rows: u64,
    pub self_loop_rows: u64,
    pub max_slab_rows: u32,
    pub median_slab_rows: u32,
    pub p95_slab_rows: u32,
    pub objective: i128,
}

impl SlabLocalityMetrics {
    pub fn in_slab_frac(&self) -> f64 {
        self.in_slab_rows as f64 / self.total_rows.max(1) as f64
    }

    pub fn nonself_frac(&self) -> f64 {
        self.in_slab_nonself_rows as f64 / self.total_rows.max(1) as f64
    }
}

/// Evaluate exact in-slab `FL` transition fraction and objective value for any contiguous
/// band partition `0 = cuts[0] < cuts[1] < ... < cuts[K] = B`.
pub fn eval_slab_partition(
    bands: &AffineBands,
    graph: &BandOverlapGraph,
    cuts: &[usize],
    gamma: i128,
    scale: i128,
) -> SlabLocalityMetrics {
    let b = bands.len();
    assert!(cuts.len() >= 2 && cuts[0] == 0 && *cuts.last().unwrap() == b);
    let k = cuts.len() - 1;
    let mut slab_of = vec![0usize; b];
    let mut widths: Vec<u32> = Vec::with_capacity(k);
    let mut convex_cost = 0i128;
    for (si, w) in cuts.windows(2).enumerate() {
        let (u, v) = (w[0], w[1]);
        for s_id in &mut slab_of[u..v] {
            *s_id = si;
        }
        let span = bands.s[v] - bands.s[u];
        widths.push(span);
        convex_cost += gamma * (span as i128) * (span as i128);
    }
    let mut in_slab_rows = 0u64;
    let mut in_slab_nonself_rows = 0u64;
    for &(src, dst, w) in &graph.edges {
        if slab_of[src] == slab_of[dst] {
            in_slab_rows += w as u64;
            if src != dst {
                in_slab_nonself_rows += w as u64;
            }
        }
    }
    let objective = convex_cost - scale * (in_slab_nonself_rows as i128);
    widths.sort_unstable();
    let max_slab_rows = *widths.last().unwrap_or(&0);
    let median_slab_rows = widths[widths.len() / 2];
    let p95_slab_rows = widths[((widths.len() - 1) * 95) / 100];
    SlabLocalityMetrics {
        num_slabs: k,
        total_rows: bands.n as u64,
        in_slab_rows,
        in_slab_nonself_rows,
        self_loop_rows: graph.self_loop_rows,
        max_slab_rows,
        median_slab_rows,
        p95_slab_rows,
        objective,
    }
}

/// Build `k` equal-row-width contiguous slabs aligned to nearest band boundaries.
pub fn equal_row_cuts(bands: &AffineBands, k: usize) -> Vec<usize> {
    let b = bands.len();
    if k <= 1 || b <= 1 {
        return vec![0, b];
    }
    let mut cuts = Vec::with_capacity(k + 1);
    cuts.push(0);
    for t in 1..k {
        let target_row = ((bands.n as u64 * t as u64) / k as u64) as u32;
        let mut idx = bands.s.partition_point(|&x| x < target_row);
        if idx > 0 && idx < b {
            let d_lo = target_row.saturating_sub(bands.s[idx - 1]);
            let d_hi = bands.s[idx].saturating_sub(target_row);
            if d_lo <= d_hi {
                idx -= 1;
            }
        }
        let min_next = *cuts.last().unwrap() + 1;
        let max_next = b.saturating_sub(k - t);
        if min_next <= max_next {
            cuts.push(idx.clamp(min_next, max_next));
        }
    }
    if *cuts.last().unwrap() < b {
        cuts.push(b);
    }
    cuts
}

/// Build `k` equal-band-count contiguous slabs.
pub fn equal_band_cuts(b: usize, k: usize) -> Vec<usize> {
    if k <= 1 || b <= 1 {
        return vec![0, b];
    }
    let k_eff = k.min(b);
    let mut cuts = Vec::with_capacity(k_eff + 1);
    cuts.push(0);
    for t in 1..k_eff {
        let idx = (b * t) / k_eff;
        let prev = *cuts.last().unwrap();
        cuts.push(idx.max(prev + 1));
    }
    cuts.push(b);
    cuts
}
