//! Executable driver for near-Monge contiguous partition investigation.
//!
//! Stages:
//!   --stage verify   Exhaustive theorem verification (Theorems 1-4, n=1..=7, 500 seeded DPs)
//!   --stage q1       Real BWT + synthetic adjacent Monge violation scaling census
//!   --stage q2       KineticMongeSweep exactness + O(N^2) vs O((N+r) log^3 N) scaling & full blocks
//!   --stage q3       Full-block real-BWT contiguous slab-locality evaluation (150 blocks)
//!   --stage all      Run verify -> q1 -> q2 -> q3

#![forbid(unsafe_code)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use near_monge_partitions::{
    build_band_overlap_graph, ceil_log2_plus_one, census_band_locality, census_distinct_labels,
    census_f64, census_i128, census_img_components, census_pla_linf_exact, dp_naive,
    equal_band_cuts, equal_row_cuts, eval_slab_partition, exact_pla_linf_width,
    theorem2b_exact_violations, AffineBands, BandOverlapGraph, KineticMongeSweep, L2Prefix,
    LinDirOracle, MongeStats, SqSpanOracle,
};
use std::collections::BTreeMap;
use std::fmt::Write as FmtWrite;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const Q2_REPEATS: usize = 7;

// ---------------------------------------------------------------------------
// Deterministic xorshift64* PRNG
// ---------------------------------------------------------------------------

struct Rng64(u64);

impl Rng64 {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9e3779b97f4a7c15 } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn gen_range(&mut self, hi: usize) -> usize {
        (self.next_u64() as usize) % hi
    }
}

// ---------------------------------------------------------------------------
// Synthetic permutation generators
// ---------------------------------------------------------------------------

fn build_sawtooth_bijection(b: usize, eps: usize) -> AffineBands {
    let period = 2 * eps + 2;
    let big_l = (2 * eps + 1) * (2 * eps + 1) + 1;
    let mut s = Vec::with_capacity(b + 1);
    let mut d = Vec::with_capacity(b);
    let mut widths = Vec::with_capacity(b);
    let mut pos = 0u32;
    s.push(0);
    for j in 0..b {
        let w = if j % period == 0 { big_l } else { 1 };
        widths.push(w as u32);
        pos += w as u32;
        s.push(pos);
    }
    let n = pos as usize;
    let mut dst_pos = 0u32;
    let mut rev_d = vec![0u32; b];
    for j in (0..b).rev() {
        rev_d[j] = dst_pos;
        dst_pos += widths[j];
    }
    d.extend_from_slice(&rev_d);
    AffineBands { n, s, d }
}

fn build_synthetic_bands(kind: &str, b: usize, seed: u64) -> AffineBands {
    let mut rng = Rng64::new(seed);
    let mut widths: Vec<u32> = Vec::with_capacity(b);
    match kind {
        "uniform" => {
            widths.resize(b, 15);
        }
        "zipf_clustered" => {
            for _ in 0..b {
                let u = (rng.next_u64() as f64) / (u64::MAX as f64);
                let w = ((1.0 / (1.0 - u * 0.985)).powf(1.35) as u32).clamp(1, 512);
                widths.push(w);
            }
        }
        "piecewise_regime" => {
            let regimes = [1u32, 4, 24, 2, 48, 3, 12, 64];
            for j in 0..b {
                let r = (j * regimes.len()) / b;
                let base = regimes[r];
                let jitter = (rng.next_u64() % 3) as u32;
                widths.push((base + jitter).max(1));
            }
        }
        "sawtooth_e16" => {
            return build_sawtooth_bijection(b, 16);
        }
        _ => panic!("unknown synthetic kind {kind}"),
    }

    let mut s = Vec::with_capacity(b + 1);
    let mut pos = 0u32;
    s.push(0);
    for &w in &widths {
        pos += w;
        s.push(pos);
    }
    let n = pos as usize;

    let mut order: Vec<usize> = (0..b).collect();
    for i in (1..b).rev() {
        let j = rng.gen_range(i + 1);
        order.swap(i, j);
    }
    let mut d = vec![0u32; b];
    let mut dst_pos = 0u32;
    for &band_idx in &order {
        d[band_idx] = dst_pos;
        dst_pos += widths[band_idx];
    }
    let bands = AffineBands { n, s, d };
    let perm = bands.to_perm();
    AffineBands::from_perm(&perm)
}

// ---------------------------------------------------------------------------
// Corpus loading via public `mibz2` API
// ---------------------------------------------------------------------------

struct RealBlock {
    fl: AffineBands,
    lf: AffineBands,
    f_counts: [usize; 256],
    top3_raw_s: Option<Vec<u32>>,
    open_admitted: bool,
}

fn load_corpus_blocks(path: &Path, wikidata_heldout: bool, compute_top3: bool) -> Vec<RealBlock> {
    let raw =
        std::fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut all: Vec<(Vec<u8>, usize, bool)> = Vec::new();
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
                all.push((l_buf.clone(), blk.orig_ptr as usize, open_admitted));
            }
        } else if n >= 1024 {
            all.push((l_buf.clone(), blk.orig_ptr as usize, open_admitted));
        }
        syms = blk.syms;
    }

    let selected = if wikidata_heldout {
        assert_eq!(total_blocks, 431, "expected 431 total wikidata blocks");
        assert_eq!(all.len(), 233, "expected 233 primary wikidata blocks");
        let heldout = all.split_off(TRAIN_SPLIT_BLOCKS);
        assert_eq!(heldout.len(), 116, "expected 116 held-out wikidata blocks");
        let total_bytes: usize = heldout.iter().map(|b| b.0.len()).sum();
        assert_eq!(total_bytes, 104_398_845, "held-out byte count mismatch");
        heldout
    } else {
        all
    };

    selected
        .into_iter()
        .map(|(l_bytes, orig_ptr, open_admitted)| {
            let n = l_bytes.len();
            let mut cnt = [0usize; 256];
            for &b in &l_bytes {
                cnt[b as usize] += 1;
            }
            let mut starts = [0usize; 256];
            let mut acc = 0usize;
            for c in 0..256 {
                starts[c] = acc;
                acc += cnt[c];
            }
            let mut fl_perm = vec![0u32; n];
            let mut pos = starts;
            for (y, &b) in l_bytes.iter().enumerate() {
                let x = pos[b as usize];
                fl_perm[x] = y as u32;
                pos[b as usize] = x + 1;
            }
            let mut lf_perm = vec![0u32; n];
            for (x, &y) in fl_perm.iter().enumerate() {
                lf_perm[y as usize] = x as u32;
            }
            let fl = AffineBands::from_perm(&fl_perm);
            let lf = AffineBands::from_perm(&lf_perm);
            assert_eq!(fl.len(), lf.len(), "Theorem 1 B(FL)==B(LF) mismatch");

            let top3_raw_s = if compute_top3 {
                Some(extract_top3gram_return_band_starts(
                    &l_bytes, &fl_perm, orig_ptr,
                ))
            } else {
                None
            };
            RealBlock {
                fl,
                lf,
                f_counts: cnt,
                top3_raw_s,
                open_admitted,
            }
        })
        .collect()
}

/// Extract the exact raw return-band start positions for the single most frequent 3-gram interval
/// on `FL` (matching `2026-11-30-return-band-sparse-limits.md` and `2026-12-01-pla-band-navigation.md`).
fn extract_top3gram_return_band_starts(l_bytes: &[u8], fl: &[u32], orig_ptr: usize) -> Vec<u32> {
    let n = l_bytes.len();
    let mut counts = [0usize; 256];
    for &b in l_bytes {
        counts[b as usize] += 1;
    }
    let mut f_start = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        f_start[c] = acc;
        acc += counts[c];
    }
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        f_byte[f_start[c]..f_start[c] + counts[c]].fill(c as u8);
    }
    let mut freq: BTreeMap<u32, (usize, usize, usize)> = BTreeMap::new();
    for i in 0..n {
        let j = fl[i] as usize;
        let k = fl[j] as usize;
        let key = ((f_byte[i] as u32) << 16) | ((f_byte[j] as u32) << 8) | (f_byte[k] as u32);
        freq.entry(key)
            .and_modify(|e| {
                e.0 += 1;
                if i < e.1 {
                    e.1 = i;
                }
                if i + 1 > e.2 {
                    e.2 = i + 1;
                }
            })
            .or_insert((1, i, i + 1));
    }
    let (_, lo, hi) = freq
        .values()
        .copied()
        .max_by_key(|&(cnt, _, _)| cnt)
        .unwrap();

    let mut anchors: Vec<usize> = (lo..hi).collect();
    if orig_ptr < lo || orig_ptr >= hi {
        anchors.push(orig_ptr);
        anchors.sort_unstable();
    }
    let m = anchors.len();
    let mut is_anchor = vec![u32::MAX; n];
    for (rank, &row) in anchors.iter().enumerate() {
        is_anchor[row] = rank as u32;
    }
    let mut ret_next = vec![0u32; m];
    let mut ret_len = vec![0u32; m];
    for (rank, &row) in anchors.iter().enumerate() {
        let mut cur = fl[row] as usize;
        let mut steps = 1u32;
        while is_anchor[cur] == u32::MAX {
            cur = fl[cur] as usize;
            steps += 1;
        }
        ret_next[rank] = is_anchor[cur];
        ret_len[rank] = steps;
    }
    let mut raw_s = vec![0u32];
    for u in 1..m {
        if ret_next[u] != ret_next[u - 1].wrapping_add(1) || ret_len[u] != ret_len[u - 1] {
            raw_s.push(u as u32);
        }
    }
    raw_s.push(m as u32);
    raw_s
}

// ---------------------------------------------------------------------------
// Exhaustive permutation iterator (Heap's algorithm for n = 1..=7)
// ---------------------------------------------------------------------------

fn for_each_perm<F: FnMut(&[u32])>(n: usize, mut f: F) {
    let mut a: Vec<u32> = (0..n as u32).collect();
    let mut c = vec![0usize; n];
    f(&a);
    let mut i = 0usize;
    while i < n {
        if c[i] < i {
            if i.is_multiple_of(2) {
                a.swap(0, i);
            } else {
                a.swap(c[i], i);
            }
            f(&a);
            c[i] += 1;
            i = 0;
        } else {
            c[i] = 0;
            i += 1;
        }
    }
}

/// Independent brute-force `L_inf` strip width checker for small point sets (verifies `exact_pla_linf_width`).
fn brute_pla_linf_width_f64(s: &[u32], i: usize, j: usize) -> f64 {
    if j <= i + 2 {
        return 0.0;
    }
    // Optimal slope is attained by a pair of points `(p, q)` in `[i, j)`.
    let mut best = f64::INFINITY;
    for a in i..j {
        for b in (a + 1)..j {
            let slope = (b - a) as f64 / (s[b] - s[a]) as f64;
            let mut min_r = f64::INFINITY;
            let mut max_r = f64::NEG_INFINITY;
            for (t, &sx) in s.iter().enumerate().take(j).skip(i) {
                let r = t as f64 - slope * (sx as f64);
                if r < min_r {
                    min_r = r;
                }
                if r > max_r {
                    max_r = r;
                }
            }
            let w = max_r - min_r;
            if w < best {
                best = w;
            }
        }
    }
    best
}

// ---------------------------------------------------------------------------
// Stage 0: Exhaustive Theorem Verification & Smallest Counterexamples
// ---------------------------------------------------------------------------

fn run_verify() {
    println!("=== Stage verify: Exhaustive Verification of Theorems 1-4 (n = 1..=7, 5,913 bijections) ===");
    let mut total_bijections = 0usize;
    let mut total_dp_checks = 0usize;
    let mut total_linf_checks = 0usize;
    let mut total_edges_checked = 0u64;

    let mut min_pla_l2_ce: Option<(usize, Vec<u32>, f64)> = None;
    let mut min_pla_linf_ce: Option<(usize, Vec<u32>, f64)> = None;

    for n in 1..=7 {
        for_each_perm(n, |p| {
            total_bijections += 1;
            let bands = AffineBands::from_perm(p);
            assert_eq!(bands.to_perm(), p);
            let b = bands.len();

            // Theorem 1: lin_dir, sq_span, var_const exact Monge (`s_all == 0`).
            let st_lin = census_i128(b, |i, j| {
                (bands.s[j] - bands.s[i]) as i128 * (j - i) as i128
            });
            assert_eq!(st_lin.s_all, 0, "Theorem 1 violated for lin_dir");
            let st_sq = census_i128(b, |i, j| {
                let span = (bands.s[j] - bands.s[i]) as i128;
                span * span
            });
            assert_eq!(st_sq.s_all, 0, "Theorem 1 violated for sq_span");
            let l2 = L2Prefix::new(&bands.s);
            let st_var = census_f64(b, |i, j| l2.var_const_x(i, j));
            assert_eq!(st_var.s_all, 0, "Theorem 1 violated for var_const");

            // Theorem 2b: bsearch_ceil exact closed-form count.
            let st_ceil = census_i128(b, |i, j| {
                (bands.s[j] - bands.s[i]) as i128 * ceil_log2_plus_one(j - i)
            });
            let expected_ceil = theorem2b_exact_violations(b);
            assert_eq!(st_ceil.s_all, expected_ceil, "Theorem 2b s_all mismatch");
            assert_eq!(st_ceil.s_int, expected_ceil, "Theorem 2b s_int mismatch");

            // Theorem 2a: verify exact algebraic formula against direct evaluation.
            for i in 0..b.saturating_sub(1) {
                for j in (i + 1)..b {
                    let cost = |u: usize, v: usize| -> f64 {
                        if u == v {
                            0.0
                        } else {
                            (bands.s[v] - bands.s[u]) as f64 * ((v - u + 1) as f64).log2()
                        }
                    };
                    let d_dir =
                        (cost(i, j + 1) + cost(i + 1, j)) - (cost(i, j) + cost(i + 1, j + 1));
                    let a = (bands.s[i + 1] - bands.s[i]) as f64;
                    let bw = (bands.s[j + 1] - bands.s[j]) as f64;
                    let smid = (bands.s[j] - bands.s[i + 1]) as f64;
                    let m = (j - i) as f64;
                    let d1 = (m + 2.0).log2() - (m + 1.0).log2();
                    let d2 = (m + 2.0).log2() - 2.0 * (m + 1.0).log2() + m.log2();
                    let d_alg = (a + bw) * d1 + smid * d2;
                    assert!(
                        (d_dir - d_alg).abs() < 1e-11,
                        "Theorem 2 algebraic mismatch"
                    );
                }
            }

            // Theorem 3: distinct_dest & image_diam exact anti-Monge (0 positive cells);
            // img_components also exact anti-Monge with `s_all <= B - 1`.
            let labels: Vec<u32> = bands.d.iter().map(|&x| x / 2).collect();
            let st_dist = census_distinct_labels(&labels);
            assert_eq!(st_dist.pos_int, 0, "Theorem 3 violated for distinct_dest");
            let st_diam = census_i128(b, |i, j| {
                let mut mn = u32::MAX;
                let mut mx = 0u32;
                for t in i..j {
                    mn = mn.min(bands.d[t]);
                    mx = mx.max(bands.d[t] + (bands.s[t + 1] - bands.s[t]) - 1);
                }
                (mx - mn) as i128
            });
            assert_eq!(st_diam.pos_int, 0, "Theorem 3 violated for img_diam");
            let st_comp = census_img_components(&bands, b);
            assert_eq!(
                st_comp.pos_int, 0,
                "img_components must be exact anti-Monge"
            );
            assert!(st_comp.s_all <= b.saturating_sub(1));

            // Check exact_pla_linf_width vs brute force on all intervals.
            if n <= 6 {
                for i in 0..b {
                    for j in (i + 3)..=b {
                        let fast = exact_pla_linf_width(&bands.s, i, j).to_f64();
                        let brute = brute_pla_linf_width_f64(&bands.s, i, j);
                        assert!(
                            (fast - brute).abs() < 1e-9,
                            "PLA L_inf mismatch: fast={fast} brute={brute}"
                        );
                        total_linf_checks += 1;
                    }
                }
            }

            // Track smallest counterexample for pla_l2 and pla_linf.
            if b >= 4 {
                let st_l2 = census_f64(b, |i, j| l2.pla_l2_sse(i, j));
                if st_l2.s_int > 0 && min_pla_l2_ce.as_ref().is_none_or(|&(mb, _, _)| b < mb) {
                    min_pla_l2_ce = Some((b, bands.s.clone(), st_l2.min_d));
                }
                let st_linf = census_pla_linf_exact(&bands.s, b);
                if st_linf.s_int > 0 && min_pla_linf_ce.as_ref().is_none_or(|&(mb, _, _)| b < mb) {
                    min_pla_linf_ce = Some((b, bands.s.clone(), st_linf.min_d));
                }
            }

            // Theorem 4: band overlap graph + exact near-Monge certificate + KineticMongeSweep exactness.
            let graph = build_band_overlap_graph(&bands);
            total_edges_checked += graph.edges.len() as u64;
            assert!(graph.rects.len() < 2 * b);
            for &scale in &[1i128, 8, 64] {
                let (st_loc, r_cnt) = census_band_locality(&bands.s, &graph.rects, b, 1, scale, 1);
                assert!(
                    st_loc.s_all <= r_cnt && r_cnt < 2 * b,
                    "Theorem 4 bound violated"
                );
                let scaled_rects: Vec<(usize, usize, i128)> = graph
                    .rects
                    .iter()
                    .map(|&(a, hi, w)| (a, hi, w * scale))
                    .collect();
                let oracle = SqSpanOracle {
                    s: &bands.s,
                    gamma: 1,
                };
                let ref_res = dp_naive(b, &oracle, &scaled_rects);
                let fast_res = KineticMongeSweep::solve(b, &oracle, &scaled_rects);
                assert_eq!(fast_res.dp, ref_res.dp, "KineticMongeSweep dp mismatch");
                assert_eq!(
                    fast_res.parent, ref_res.parent,
                    "KineticMongeSweep parent mismatch"
                );
                total_dp_checks += 1;
            }
        });
    }

    // Corollary 2a minimal counterexample check: (1, 5, 1) violates, (1, 4, 1) does not.
    let s_141 = [0u32, 1, 5, 6];
    let s_151 = [0u32, 1, 6, 7];
    let st_141 = census_f64(3, |i, j| {
        (s_141[j] - s_141[i]) as f64 * ((j - i + 1) as f64).log2()
    });
    let st_151 = census_f64(3, |i, j| {
        (s_151[j] - s_151[i]) as f64 * ((j - i + 1) as f64).log2()
    });
    assert_eq!(st_141.s_all, 0, "(1,4,1) must satisfy Monge");
    assert_eq!(st_151.s_all, 1, "(1,5,1) must be exact minimal violation");
    assert_eq!(st_151.s_int, 1);

    // Uniform bands control: bsearch_log and exact-i128 pla_l2 have 0 violations for N = 64.
    let s_unif: Vec<u32> = (0..=64).map(|k| k * 10).collect();
    let st_unif_log = census_f64(64, |i, j| {
        (s_unif[j] - s_unif[i]) as f64 * ((j - i + 1) as f64).log2()
    });
    assert_eq!(
        st_unif_log.s_all, 0,
        "Uniform bands must have 0 bsearch_log violations"
    );
    let l2_unif = L2Prefix::new(&s_unif);
    let st_unif_l2 = census_f64(64, |i, j| l2_unif.pla_l2_sse(i, j));
    assert_eq!(
        st_unif_l2.s_all_raw, 0,
        "Uniform collinear bands must have 0 raw pla_l2 violations"
    );

    // Exhaustive search for minimal B=4 / B=5 counterexamples of pla_l2 and pla_linf on small integer widths 1..=8.
    let mut ce_l2_width: Option<(Vec<u32>, f64)> = None;
    let mut ce_linf_width: Option<(Vec<u32>, f64)> = None;
    'outer4: for w0 in 1u32..=8 {
        for w1 in 1u32..=8 {
            for w2 in 1u32..=8 {
                for w3 in 1u32..=8 {
                    let s = [0, w0, w0 + w1, w0 + w1 + w2, w0 + w1 + w2 + w3];
                    let l2 = L2Prefix::new(&s);
                    let st_l2 = census_f64(4, |i, j| l2.pla_l2_sse(i, j));
                    if ce_l2_width.is_none() && st_l2.s_int > 0 {
                        ce_l2_width = Some((vec![w0, w1, w2, w3], st_l2.min_d));
                    }
                    let st_linf = census_pla_linf_exact(&s, 4);
                    if ce_linf_width.is_none() && st_linf.s_int > 0 {
                        ce_linf_width = Some((vec![w0, w1, w2, w3], st_linf.min_d));
                    }
                    if ce_l2_width.is_some() && ce_linf_width.is_some() {
                        break 'outer4;
                    }
                }
            }
        }
    }
    if ce_l2_width.is_none() || ce_linf_width.is_none() {
        'outer5: for w0 in 1u32..=6 {
            for w1 in 1u32..=6 {
                for w2 in 1u32..=6 {
                    for w3 in 1u32..=6 {
                        for w4 in 1u32..=6 {
                            let s = [
                                0,
                                w0,
                                w0 + w1,
                                w0 + w1 + w2,
                                w0 + w1 + w2 + w3,
                                w0 + w1 + w2 + w3 + w4,
                            ];
                            let l2 = L2Prefix::new(&s);
                            let st_l2 = census_f64(5, |i, j| l2.pla_l2_sse(i, j));
                            if ce_l2_width.is_none() && st_l2.s_int > 0 {
                                ce_l2_width = Some((vec![w0, w1, w2, w3, w4], st_l2.min_d));
                            }
                            let st_linf = census_pla_linf_exact(&s, 5);
                            if ce_linf_width.is_none() && st_linf.s_int > 0 {
                                ce_linf_width = Some((vec![w0, w1, w2, w3, w4], st_linf.min_d));
                            }
                            if ce_l2_width.is_some() && ce_linf_width.is_some() {
                                break 'outer5;
                            }
                        }
                    }
                }
            }
        }
    }

    // 500 seeded stress tests for KineticMongeSweep (both SqSpanOracle and LinDirOracle, adversarial spikes/ties).
    let mut rng = Rng64::new(20261202);
    let mut seeded_checks = 0usize;
    for case in 0..500usize {
        let n = 8 + rng.gen_range(249); // N in [8, 256]
        let mut s = Vec::with_capacity(n + 1);
        let mut pos = 0u32;
        s.push(0);
        for _ in 0..n {
            pos += 1 + (rng.gen_range(32) as u32);
            s.push(pos);
        }
        let r_cnt = rng.gen_range(4 * n + 1);
        let mut rects = Vec::with_capacity(r_cnt);
        for _ in 0..r_cnt {
            let u = rng.gen_range(n - 1);
            let v = u + 1 + rng.gen_range(n - 1 - u);
            let w = match case % 4 {
                0 => 1 + (rng.gen_range(1000) as i128),
                1 => (rng.gen_range(500_000) as i128) * 100, // heavy negative spikes
                2 => 0,                                      // zero-weight ties
                _ => 1 + (rng.gen_range(50) as i128),
            };
            rects.push((u, v, w));
        }
        if case % 2 == 0 {
            let oracle = SqSpanOracle { s: &s, gamma: 1 };
            let r_ref = dp_naive(n, &oracle, &rects);
            let r_fast = KineticMongeSweep::solve(n, &oracle, &rects);
            assert_eq!(r_fast.dp, r_ref.dp, "seeded SqSpan dp mismatch case {case}");
            assert_eq!(
                r_fast.parent, r_ref.parent,
                "seeded SqSpan parent mismatch case {case}"
            );
        } else {
            let oracle = LinDirOracle { s: &s, gamma: 3 };
            let r_ref = dp_naive(n, &oracle, &rects);
            let r_fast = KineticMongeSweep::solve(n, &oracle, &rects);
            assert_eq!(r_fast.dp, r_ref.dp, "seeded LinDir dp mismatch case {case}");
            assert_eq!(
                r_fast.parent, r_ref.parent,
                "seeded LinDir parent mismatch case {case}"
            );
        }
        seeded_checks += 1;
    }

    println!(
        "  PASS exhaustive n=1..=7: {total_bijections} bijections, {total_dp_checks} exact DP checks, {total_linf_checks} L_inf checks, {total_edges_checked} overlap edges verified"
    );
    println!("  PASS Theorem 2a minimal counterexample: (1,4,1) s_all={} vs (1,5,1) s_all={} (min_d={:.6})", st_141.s_all, st_151.s_all, st_151.min_d);
    println!("  PASS seeded KineticMongeSweep stress tests: {seeded_checks}/500 exact (dp + parent bit-identical)");
    println!("  Smallest B<=7 permutation counterexample: pla_l2={min_pla_l2_ce:?}, pla_linf={min_pla_linf_ce:?}");
    println!("  Smallest integer-width counterexample: pla_l2={ce_l2_width:?}, pla_linf={ce_linf_width:?}");
}

// ---------------------------------------------------------------------------
// Stage Q1: Adjacent Monge violation scaling census
// ---------------------------------------------------------------------------

struct Q1Row {
    dataset: String,
    array_kind: String,
    objective: String,
    n: usize,
    blocks: usize,
    sum_m_int: u64,
    sum_s_int: u64,
    sum_s_int_raw: u64,
    sum_m_all: u64,
    sum_s_all: u64,
    sum_pos_int: u64,
    sum_zero_int: u64,
    sum_active_rects: u64,
}

fn add_stats(acc: &mut Q1Row, st: &MongeStats, active_rects: usize) {
    acc.blocks += 1;
    acc.sum_m_int += st.m_int as u64;
    acc.sum_s_int += st.s_int as u64;
    acc.sum_s_int_raw += st.s_int_raw as u64;
    acc.sum_m_all += st.m_all as u64;
    acc.sum_s_all += st.s_all as u64;
    acc.sum_pos_int += st.pos_int as u64;
    acc.sum_zero_int += st.zero_int as u64;
    acc.sum_active_rects += active_rects as u64;
}

fn record_q1(
    rows: &mut BTreeMap<(String, String, String, usize), Q1Row>,
    ds: &str,
    kind: &str,
    obj: &str,
    n: usize,
    st: &MongeStats,
    rects: usize,
) {
    let key = (ds.to_string(), kind.to_string(), obj.to_string(), n);
    let entry = rows.entry(key).or_insert_with(|| Q1Row {
        dataset: ds.to_string(),
        array_kind: kind.to_string(),
        objective: obj.to_string(),
        n,
        blocks: 0,
        sum_m_int: 0,
        sum_s_int: 0,
        sum_s_int_raw: 0,
        sum_m_all: 0,
        sum_s_all: 0,
        sum_pos_int: 0,
        sum_zero_int: 0,
        sum_active_rects: 0,
    });
    add_stats(entry, st, rects);
}

fn eval_boundary_series(
    rows: &mut BTreeMap<(String, String, String, usize), Q1Row>,
    ds: &str,
    kind: &str,
    s_full: &[u32],
    fast_ns: &[usize],
    linf_ns: &[usize],
) {
    let b_max = s_full.len() - 1;
    for &n in fast_ns {
        if b_max < n {
            continue;
        }
        let s = &s_full[..=n];
        let l2 = L2Prefix::new(s);
        let st_lin = census_i128(n, |i, j| (s[j] - s[i]) as i128 * (j - i) as i128);
        record_q1(rows, ds, kind, "lin_dir", n, &st_lin, 0);
        let st_sq = census_i128(n, |i, j| {
            let span = (s[j] - s[i]) as i128;
            span * span
        });
        record_q1(rows, ds, kind, "sq_span", n, &st_sq, 0);
        let st_var = census_f64(n, |i, j| l2.var_const_x(i, j));
        record_q1(rows, ds, kind, "var_const", n, &st_var, 0);
        let st_log = census_f64(n, |i, j| (s[j] - s[i]) as f64 * ((j - i + 1) as f64).log2());
        record_q1(rows, ds, kind, "bsearch_log", n, &st_log, 0);
        let st_ceil = census_i128(n, |i, j| (s[j] - s[i]) as i128 * ceil_log2_plus_one(j - i));
        assert_eq!(st_ceil.s_int, theorem2b_exact_violations(n));
        record_q1(rows, ds, kind, "bsearch_ceil", n, &st_ceil, 0);
        let st_l2 = census_f64(n, |i, j| l2.pla_l2_sse(i, j));
        record_q1(rows, ds, kind, "pla_l2", n, &st_l2, 0);
    }
    for &n in linf_ns {
        if b_max < n {
            continue;
        }
        let s = &s_full[..=n];
        let st_linf = census_pla_linf_exact(s, n);
        record_q1(rows, ds, kind, "pla_linf", n, &st_linf, 0);
    }
}

fn eval_graph_series(
    rows: &mut BTreeMap<(String, String, String, usize), Q1Row>,
    ds: &str,
    kind: &str,
    bands: &AffineBands,
    fast_ns: &[usize],
) {
    let graph = build_band_overlap_graph(bands);
    let b_max = bands.len();
    for &n in fast_ns {
        if b_max < n {
            continue;
        }
        let win_span = (bands.s[n] - bands.s[0]) as i128;
        let scale = (win_span / 2).max(1);
        let (st_loc, active_r) = census_band_locality(&bands.s, &graph.rects, n, 1, scale, 1);
        assert!(st_loc.s_all <= active_r);
        record_q1(rows, ds, kind, "band_locality", n, &st_loc, active_r);

        let labels: Vec<u32> = bands.d[..n].iter().map(|&x| x >> 12).collect();
        let st_dist = census_distinct_labels(&labels);
        assert_eq!(st_dist.pos_int, 0);
        record_q1(rows, ds, kind, "distinct_dest", n, &st_dist, 0);

        let st_comp = census_img_components(bands, n);
        assert_eq!(st_comp.pos_int, 0);
        record_q1(rows, ds, kind, "img_components", n, &st_comp, 0);
    }
}

fn run_q1(corpora: &[(&str, Vec<RealBlock>, Vec<usize>)], out_dir: &Path, tag: &str) {
    println!("=== Stage q1: Adjacent Monge Violation Scaling Census ===");
    let fast_ns = [64usize, 128, 256, 512, 1024];
    let linf_ns = [32usize, 64, 128, 256];

    let mut rows: BTreeMap<(String, String, String, usize), Q1Row> = BTreeMap::new();

    for (name, blocks, indices) in corpora {
        for &bi in indices {
            if bi >= blocks.len() {
                continue;
            }
            let blk = &blocks[bi];
            eval_boundary_series(&mut rows, name, "fl_runs", &blk.fl.s, &fast_ns, &linf_ns);
            eval_graph_series(&mut rows, name, "fl_runs", &blk.fl, &fast_ns);
            eval_boundary_series(&mut rows, name, "lf_runs", &blk.lf.s, &fast_ns, &linf_ns);
            eval_graph_series(&mut rows, name, "lf_runs", &blk.lf, &fast_ns);
            if let Some(ref top3_s) = blk.top3_raw_s {
                eval_boundary_series(&mut rows, name, "top3_raw", top3_s, &fast_ns, &linf_ns);
            }
        }
    }

    for &(kind, seed) in &[
        ("uniform", 101u64),
        ("zipf_clustered", 202),
        ("piecewise_regime", 303),
        ("sawtooth_e16", 404),
    ] {
        let bands = build_synthetic_bands(kind, 2048, seed);
        let ds = format!("synth:{kind}");
        eval_boundary_series(&mut rows, &ds, "affine_bands", &bands.s, &fast_ns, &linf_ns);
        eval_graph_series(&mut rows, &ds, "affine_bands", &bands, &fast_ns);
    }

    // Write detailed Q1 census TSV.
    let mut tsv = String::new();
    writeln!(
        tsv,
        "dataset\tarray_kind\tobjective\tn\tblocks\tm_int\ts_int\tdensity_int\ts_int_raw\tm_all\ts_all\tpos_int\tzero_int\tactive_rects"
    )
    .unwrap();
    for r in rows.values() {
        let dens = if r.sum_m_int == 0 {
            0.0
        } else {
            r.sum_s_int as f64 / r.sum_m_int as f64
        };
        writeln!(
            tsv,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.dataset,
            r.array_kind,
            r.objective,
            r.n,
            r.blocks,
            r.sum_m_int,
            r.sum_s_int,
            dens,
            r.sum_s_int_raw,
            r.sum_m_all,
            r.sum_s_all,
            r.sum_pos_int,
            r.sum_zero_int,
            r.sum_active_rects
        )
        .unwrap();
    }
    let census_path = out_dir.join(format!("{tag}_q1_census.tsv"));
    std::fs::write(&census_path, &tsv).unwrap();

    // Compute per-(dataset, array_kind, objective) scaling exponent alpha and frozen Q1 classification.
    let mut grouped: BTreeMap<(String, String, String), Vec<&Q1Row>> = BTreeMap::new();
    for r in rows.values() {
        grouped
            .entry((r.dataset.clone(), r.array_kind.clone(), r.objective.clone()))
            .or_default()
            .push(r);
    }
    let mut sum_tsv = String::new();
    writeln!(
        sum_tsv,
        "dataset\tarray_kind\tobjective\tn_max\tblocks\ts_int_nmax\tm_int_nmax\tdensity_nmax\talpha_loglog\ts_all_total\tclass"
    )
    .unwrap();
    for ((ds, kind, obj), mut list) in grouped {
        list.sort_by_key(|r| r.n);
        let last = list.last().unwrap();
        let s_all_total: u64 = list.iter().map(|r| r.sum_s_all).sum();
        let dens_max = if last.sum_m_int == 0 {
            0.0
        } else {
            last.sum_s_int as f64 / last.sum_m_int as f64
        };
        // Fit log-log slope alpha over all points with `sum_s_int > 0` (using mean s_int per block).
        let pts: Vec<(f64, f64)> = list
            .iter()
            .filter(|r| r.sum_s_int > 0 && r.blocks > 0)
            .map(|r| {
                (
                    (r.n as f64).ln(),
                    (r.sum_s_int as f64 / r.blocks as f64).ln(),
                )
            })
            .collect();
        let alpha = if pts.len() >= 2 {
            let mx = pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64;
            let my = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
            let num: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
            let den: f64 = pts.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
            if den > 0.0 {
                num / den
            } else {
                0.0
            }
        } else {
            0.0
        };
        let class = if s_all_total == 0 {
            "EXACT_MONGE"
        } else if dens_max > 0.05 || alpha >= 1.65 {
            "DENSE_NON_MONGE"
        } else if alpha <= 1.35 && dens_max <= 0.05 {
            "SPARSE_NEAR_MONGE"
        } else {
            "INTERMEDIATE"
        };
        writeln!(
            sum_tsv,
            "{ds}\t{kind}\t{obj}\t{}\t{}\t{}\t{}\t{:.6}\t{:.3}\t{s_all_total}\t{class}",
            last.n, last.blocks, last.sum_s_int, last.sum_m_int, dens_max, alpha
        )
        .unwrap();
    }
    let summary_path = out_dir.join(format!("{tag}_q1_summary.tsv"));
    std::fs::write(&summary_path, &sum_tsv).unwrap();
    println!(
        "  Wrote {} and {}",
        census_path.display(),
        summary_path.display()
    );
}

// ---------------------------------------------------------------------------
// Stage Q2: KineticMongeSweep Exactness & Scaling Benchmark + Full Blocks
// ---------------------------------------------------------------------------

fn median_f64(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    vals[vals.len() / 2]
}

fn run_q2(corpora: &[(&str, Vec<RealBlock>, Vec<usize>)], out_dir: &Path, tag: &str) {
    println!("=== Stage q2: KineticMongeSweep Exactness, Scaling & Full-Block Benchmark ===");
    let scale_ns = [512usize, 1024, 2048, 4096];

    let mut rep_tsv = String::new();
    writeln!(rep_tsv, "corpus\tn\tactive_rects\trepeat\tarm\tms").unwrap();
    let mut sum_tsv = String::new();
    writeln!(
        sum_tsv,
        "corpus\tn\tactive_rects\tnaive_med_ms\tnaive_min_ms\tnaive_max_ms\tnaive_spread\tkinetic_med_ms\tkinetic_min_ms\tkinetic_max_ms\tspeedup_x\tmelts\tbsearches\tpeak_bytes_per_b\tstatus"
    )
    .unwrap();

    for (name, blocks, _) in corpora {
        let blk = &blocks[0];
        let bands = &blk.fl;
        let graph = build_band_overlap_graph(bands);

        // First verify bit-exact equality on N=512 and N=2048 before timing.
        for &vn in &[512usize, 2048] {
            let n_use = vn.min(bands.len());
            let s = &bands.s[..=n_use];
            let scale = ((s[n_use] - s[0]) as i128 / 2).max(1);
            let sub_rects: Vec<(usize, usize, i128)> = graph
                .rects
                .iter()
                .filter(|&&(_, hi, _)| hi < n_use)
                .map(|&(lo, hi, w)| (lo, hi, w * scale))
                .collect();
            let oracle = SqSpanOracle { s, gamma: 1 };
            let r_ref = dp_naive(n_use, &oracle, &sub_rects);
            let r_fast = KineticMongeSweep::solve(n_use, &oracle, &sub_rects);
            assert_eq!(
                r_fast.dp, r_ref.dp,
                "Q2 real-BWT dp mismatch on {name} N={n_use}"
            );
            assert_eq!(
                r_fast.parent, r_ref.parent,
                "Q2 real-BWT parent mismatch on {name} N={n_use}"
            );
        }

        // Timed scaling comparison across N = 512, 1024, 2048, 4096 (7 interleaved repeats).
        for &vn in &scale_ns {
            let n_use = vn.min(bands.len());
            let s = &bands.s[..=n_use];
            let scale = ((s[n_use] - s[0]) as i128 / 2).max(1);
            let sub_rects: Vec<(usize, usize, i128)> = graph
                .rects
                .iter()
                .filter(|&&(_, hi, _)| hi < n_use)
                .map(|&(lo, hi, w)| (lo, hi, w * scale))
                .collect();
            let oracle = SqSpanOracle { s, gamma: 1 };

            // Exactness check on this N too.
            let check_ref = dp_naive(n_use, &oracle, &sub_rects);
            let check_fast = KineticMongeSweep::solve(n_use, &oracle, &sub_rects);
            assert_eq!(check_fast.dp, check_ref.dp);
            assert_eq!(check_fast.parent, check_ref.parent);

            let mut naive_times = Vec::with_capacity(Q2_REPEATS);
            let mut kinetic_times = Vec::with_capacity(Q2_REPEATS);

            for rep in 0..Q2_REPEATS {
                if rep % 2 == 0 {
                    let t0 = Instant::now();
                    let r1 = dp_naive(n_use, &oracle, &sub_rects);
                    let dt1 = t0.elapsed().as_secs_f64() * 1e3;
                    black_box(r1.dp[n_use]);
                    naive_times.push(dt1);
                    writeln!(
                        rep_tsv,
                        "{name}\t{n_use}\t{}\t{rep}\tdp_naive\t{dt1:.4}",
                        sub_rects.len()
                    )
                    .unwrap();

                    let t0 = Instant::now();
                    let r2 = KineticMongeSweep::solve(n_use, &oracle, &sub_rects);
                    let dt2 = t0.elapsed().as_secs_f64() * 1e3;
                    black_box(r2.dp[n_use]);
                    kinetic_times.push(dt2);
                    writeln!(
                        rep_tsv,
                        "{name}\t{n_use}\t{}\t{rep}\tkinetic_monge\t{dt2:.4}",
                        sub_rects.len()
                    )
                    .unwrap();
                } else {
                    let t0 = Instant::now();
                    let r2 = KineticMongeSweep::solve(n_use, &oracle, &sub_rects);
                    let dt2 = t0.elapsed().as_secs_f64() * 1e3;
                    black_box(r2.dp[n_use]);
                    kinetic_times.push(dt2);
                    writeln!(
                        rep_tsv,
                        "{name}\t{n_use}\t{}\t{rep}\tkinetic_monge\t{dt2:.4}",
                        sub_rects.len()
                    )
                    .unwrap();

                    let t0 = Instant::now();
                    let r1 = dp_naive(n_use, &oracle, &sub_rects);
                    let dt1 = t0.elapsed().as_secs_f64() * 1e3;
                    black_box(r1.dp[n_use]);
                    naive_times.push(dt1);
                    writeln!(
                        rep_tsv,
                        "{name}\t{n_use}\t{}\t{rep}\tdp_naive\t{dt1:.4}",
                        sub_rects.len()
                    )
                    .unwrap();
                }
            }

            let mut ns_sorted = naive_times.clone();
            let naive_med = median_f64(&mut ns_sorted);
            let naive_min = ns_sorted[0];
            let naive_max = *ns_sorted.last().unwrap();
            let spread = naive_max / naive_min.max(1e-9);
            let mut ks_sorted = kinetic_times.clone();
            let kin_med = median_f64(&mut ks_sorted);
            let kin_min = ks_sorted[0];
            let kin_max = *ks_sorted.last().unwrap();
            let speedup = naive_med / kin_med.max(1e-9);
            let status = if spread <= 1.25 { "VALID" } else { "VOID" };
            let bpb = check_fast.peak_tree_bytes as f64 / n_use as f64;
            writeln!(
                sum_tsv,
                "{name}\t{n_use}\t{}\t{naive_med:.3}\t{naive_min:.3}\t{naive_max:.3}\t{spread:.4}\t{kin_med:.3}\t{kin_min:.3}\t{kin_max:.3}\t{speedup:.2}\t{}\t{}\t{bpb:.1}\t{status}",
                sub_rects.len(),
                check_fast.melts,
                check_fast.bsearches
            )
            .unwrap();
            println!(
                "  [Q2 {name} N={n_use}] rects={} naive={naive_med:.2}ms kinetic={kin_med:.2}ms ({speedup:.2}x) spread={spread:.3} [{status}]",
                sub_rects.len()
            );
        }
    }

    // Full-block scaling benchmark (`B ~ 65k..330k`, where O(B^2) is impossible).
    let mut full_tsv = String::new();
    writeln!(
        full_tsv,
        "corpus\tblock_idx\tn_rows\tb_bands\tdir_edges\tcoinc_cuts\trects_offdiag\tsolve_med_ms\tsolve_min_ms\tsolve_max_ms\tmelts\tbsearches\tpeak_tree_mb\tbytes_per_band\tslabs_k"
    )
    .unwrap();
    for (name, blocks, _) in corpora {
        let blk = &blocks[0];
        let bands = &blk.fl;
        let graph = build_band_overlap_graph(bands);
        let scale = (bands.n as i128) / 2;
        let scaled_rects: Vec<(usize, usize, i128)> = graph
            .rects
            .iter()
            .map(|&(a, b, w)| (a, b, w * scale))
            .collect();
        let oracle = SqSpanOracle {
            s: &bands.s,
            gamma: 1,
        };
        let mut times = Vec::with_capacity(5);
        let mut last_res = None;
        for _ in 0..5 {
            let t0 = Instant::now();
            let res = KineticMongeSweep::solve(bands.len(), &oracle, &scaled_rects);
            let dt = t0.elapsed().as_secs_f64() * 1e3;
            black_box(res.dp[bands.len()]);
            times.push(dt);
            last_res = Some(res);
        }
        let res = last_res.unwrap();
        let med = median_f64(&mut times);
        let mn = times[0];
        let mx = *times.last().unwrap();
        let bpb = res.peak_tree_bytes as f64 / bands.len() as f64;
        let mb = res.peak_tree_bytes as f64 / 1e6;
        let k_slabs = res.cuts().len() - 1;
        writeln!(
            full_tsv,
            "{name}\t0\t{}\t{}\t{}\t{}\t{}\t{med:.2}\t{mn:.2}\t{mx:.2}\t{}\t{}\t{mb:.2}\t{bpb:.1}\t{k_slabs}",
            bands.n,
            bands.len(),
            graph.edges.len(),
            graph.coinc_interior_cuts,
            graph.rects.len(),
            res.melts,
            res.bsearches
        )
        .unwrap();
        println!(
            "  [Q2 FULL {name}] n={} B={} edges={} rects={} solve={med:.1}ms melts={} bsearches={} tree={mb:.2}MB ({bpb:.1}B/B) K={k_slabs}",
            bands.n,
            bands.len(),
            graph.edges.len(),
            graph.rects.len(),
            res.melts,
            res.bsearches
        );
    }

    std::fs::write(out_dir.join(format!("{tag}_q2_repeats.tsv")), &rep_tsv).unwrap();
    std::fs::write(out_dir.join(format!("{tag}_q2_summary.tsv")), &sum_tsv).unwrap();
    std::fs::write(out_dir.join(format!("{tag}_q2_fullblocks.tsv")), &full_tsv).unwrap();
}

// ---------------------------------------------------------------------------
// Stage Q3: Full-block Real-BWT Contiguous Slab Locality (150 blocks)
// ---------------------------------------------------------------------------

fn run_q3(corpora: &[(&str, Vec<RealBlock>, Vec<usize>)], out_dir: &Path, tag: &str) {
    println!(
        "=== Stage q3: Full-Block Real-BWT Contiguous Band-Locality Evaluation (150 blocks) ==="
    );
    // Sweep scale multipliers `scale = n * num / den` covering L1d (~32 KiB) through L2 (~256 KiB) and coarse slabs.
    let scale_grid: &[(&str, i128, i128)] = &[
        ("n/4", 1, 4),
        ("n/2", 1, 2),
        ("3n/4", 3, 4),
        ("1n", 1, 1),
        ("3n/2", 3, 2),
        ("2n", 2, 1),
    ];

    let mut blk_tsv = String::new();
    writeln!(
        blk_tsv,
        "corpus\tblock_idx\tscale_label\tn_rows\tb_bands\tk_slabs\topt_in_frac\topt_nonself_frac\tself_frac\teq_row_in_frac\teq_band_in_frac\tdelta_vs_row\tdelta_vs_band\topt_med_span\topt_p95_span\topt_max_span\topt_obj\teq_row_obj\teq_band_obj"
    )
    .unwrap();

    let mut sum_tsv = String::new();
    writeln!(
        sum_tsv,
        "corpus\tblocks\tscale_label\tmean_k\topt_in_frac\topt_nonself_frac\tself_frac\teq_row_in_frac\teq_band_in_frac\tdelta_vs_row\tdelta_vs_band\tmed_slab_kib\tmax_slab_kib\tobj_ratio_vs_row\tsolve_total_s"
    )
    .unwrap();

    for (name, blocks, _) in corpora {
        // Precompute overlap graphs once per block.
        let graphs: Vec<BandOverlapGraph> = blocks
            .iter()
            .map(|b| build_band_overlap_graph(&b.fl))
            .collect();

        for &(label, num, den) in scale_grid {
            let t0 = Instant::now();
            let mut sum_k = 0usize;
            let mut tot_rows = 0u64;
            let mut opt_in = 0u64;
            let mut opt_ns = 0u64;
            let mut self_in = 0u64;
            let mut eqr_in = 0u64;
            let mut eqb_in = 0u64;
            let mut all_med_spans = Vec::with_capacity(blocks.len());
            let mut max_span_overall = 0u32;
            let mut sum_opt_obj = 0i128;
            let mut sum_eqr_obj = 0i128;

            for (bi, (blk, graph)) in blocks.iter().zip(graphs.iter()).enumerate() {
                let bands = &blk.fl;
                let scale = ((bands.n as i128 * num) / den).max(1);
                let scaled_rects: Vec<(usize, usize, i128)> = graph
                    .rects
                    .iter()
                    .map(|&(a, b, w)| (a, b, w * scale))
                    .collect();
                let oracle = SqSpanOracle {
                    s: &bands.s,
                    gamma: 1,
                };
                let res = KineticMongeSweep::solve(bands.len(), &oracle, &scaled_rects);
                let opt_cuts = res.cuts();
                let k = opt_cuts.len() - 1;
                let eqr_cuts = equal_row_cuts(bands, k);
                let eqb_cuts = equal_band_cuts(bands.len(), k);

                let m_opt = eval_slab_partition(bands, graph, &opt_cuts, 1, scale);
                let m_eqr = eval_slab_partition(bands, graph, &eqr_cuts, 1, scale);
                let m_eqb = eval_slab_partition(bands, graph, &eqb_cuts, 1, scale);

                // Exact DP optimality certificate: optimal partition objective <= every feasible baseline!
                assert_eq!(
                    m_opt.objective,
                    res.dp[bands.len()],
                    "Q3 objective consistency failed on {name} blk {bi}"
                );
                assert!(
                    m_opt.objective <= m_eqr.objective && m_opt.objective <= m_eqb.objective,
                    "Q3 optimality certificate violated on {name} blk {bi}"
                );

                sum_k += k;
                tot_rows += m_opt.total_rows;
                opt_in += m_opt.in_slab_rows;
                opt_ns += m_opt.in_slab_nonself_rows;
                self_in += m_opt.self_loop_rows;
                eqr_in += m_eqr.in_slab_rows;
                eqb_in += m_eqb.in_slab_rows;
                all_med_spans.push(m_opt.median_slab_rows);
                max_span_overall = max_span_overall.max(m_opt.max_slab_rows);
                sum_opt_obj += m_opt.objective;
                sum_eqr_obj += m_eqr.objective;

                writeln!(
                    blk_tsv,
                    "{name}\t{bi}\t{label}\t{}\t{}\t{k}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:+.6}\t{:+.6}\t{}\t{}\t{}\t{}\t{}\t{}",
                    bands.n,
                    bands.len(),
                    m_opt.in_slab_frac(),
                    m_opt.nonself_frac(),
                    m_opt.self_loop_rows as f64 / m_opt.total_rows as f64,
                    m_eqr.in_slab_frac(),
                    m_eqb.in_slab_frac(),
                    m_opt.in_slab_frac() - m_eqr.in_slab_frac(),
                    m_opt.in_slab_frac() - m_eqb.in_slab_frac(),
                    m_opt.median_slab_rows,
                    m_opt.p95_slab_rows,
                    m_opt.max_slab_rows,
                    m_opt.objective,
                    m_eqr.objective,
                    m_eqb.objective
                )
                .unwrap();
            }
            let elapsed = t0.elapsed().as_secs_f64();
            all_med_spans.sort_unstable();
            let med_kib = all_med_spans[all_med_spans.len() / 2] as f64 / 1024.0;
            let max_kib = max_span_overall as f64 / 1024.0;
            let opt_f = opt_in as f64 / tot_rows as f64;
            let ns_f = opt_ns as f64 / tot_rows as f64;
            let self_f = self_in as f64 / tot_rows as f64;
            let eqr_f = eqr_in as f64 / tot_rows as f64;
            let eqb_f = eqb_in as f64 / tot_rows as f64;
            let mean_k = sum_k as f64 / blocks.len() as f64;
            let obj_ratio = if sum_eqr_obj != 0 {
                sum_opt_obj as f64 / sum_eqr_obj as f64
            } else {
                1.0
            };

            writeln!(
                sum_tsv,
                "{name}\t{}\t{label}\t{mean_k:.2}\t{opt_f:.4}\t{ns_f:.4}\t{self_f:.4}\t{eqr_f:.4}\t{eqb_f:.4}\t{:+.4}\t{:+.4}\t{med_kib:.1}\t{max_kib:.1}\t{obj_ratio:.4}\t{elapsed:.2}",
                blocks.len(),
                opt_f - eqr_f,
                opt_f - eqb_f
            )
            .unwrap();
            println!(
                "  [Q3 {name} scale={label}] K={mean_k:.1} opt_in={opt_f:.4} (eq_row={eqr_f:.4} {:+.4}, eq_band={eqb_f:.4} {:+.4}) med={med_kib:.1}KiB max={max_kib:.1}KiB ({elapsed:.2}s)",
                opt_f - eqr_f,
                opt_f - eqb_f
            );
        }
    }

    std::fs::write(out_dir.join(format!("{tag}_q3_blocks.tsv")), &blk_tsv).unwrap();
    std::fs::write(out_dir.join(format!("{tag}_q3_locality.tsv")), &sum_tsv).unwrap();
}

/// Map an F-column row index to its byte value via the block's exact byte histogram.
fn f_byte_at(f_counts: &[usize; 256], row: usize) -> u8 {
    let mut acc = 0usize;
    for (c, &cnt) in f_counts.iter().enumerate() {
        acc += cnt;
        if row < acc {
            return c as u8;
        }
    }
    255
}

fn fmt_byte(b: u8) -> String {
    if (0x20..=0x7e).contains(&b) {
        format!("0x{b:02x}('{}')", b as char)
    } else {
        format!("0x{b:02x}")
    }
}

/// Post-hoc structural anatomy of Q3 optimal slabs (does not alter frozen Q3 criterion):
/// decomposes core-and-dust structure against the random-mixing HHI null `sum_i (|S_i|/n)^2`,
/// matched-width `eq2` (`K=2`) / `eq4` (`K=4`) equal-row partitions, and reports the actual
/// F-column ASCII byte range of the largest discovered hot slab.
fn run_q3_anatomy(corpora: &[(&str, Vec<RealBlock>, Vec<usize>)], out_dir: &Path, tag: &str) {
    println!("=== Post-hoc Q3 Core-and-Dust Structural Anatomy ===");
    let scale_grid: &[(&str, i128, i128)] =
        &[("n/2", 1, 2), ("3n/4", 3, 4), ("1n", 1, 1), ("3n/2", 3, 2)];

    let mut tsv = String::new();
    writeln!(
        tsv,
        "corpus\tblocks\tscale_label\topt_in\thhi_null\tlift_over_null\teq2_in\teq4_in\tmean_slabs_ge4k\tmean_top1_kib\tmean_top1_row_frac\tmean_top1_in_frac\tmean_top2_kib\tblk0_top1_f_range"
    )
    .unwrap();

    for (name, blocks, _) in corpora {
        let graphs: Vec<BandOverlapGraph> = blocks
            .iter()
            .map(|b| build_band_overlap_graph(&b.fl))
            .collect();
        for &(label, num, den) in scale_grid {
            let mut tot_rows = 0u64;
            let mut opt_in = 0u64;
            let mut eq2_in = 0u64;
            let mut eq4_in = 0u64;
            let mut sum_hhi = 0.0f64;
            let mut sum_ge4k = 0usize;
            let mut sum_top1_rows = 0u64;
            let mut sum_top2_rows = 0u64;
            let mut sum_top1_in = 0u64;
            let mut blk0_range = String::new();

            for (bi, (blk, graph)) in blocks.iter().zip(graphs.iter()).enumerate() {
                let bands = &blk.fl;
                let n = bands.n as u64;
                let scale = ((bands.n as i128 * num) / den).max(1);
                let scaled_rects: Vec<(usize, usize, i128)> = graph
                    .rects
                    .iter()
                    .map(|&(a, b, w)| (a, b, w * scale))
                    .collect();
                let oracle = SqSpanOracle {
                    s: &bands.s,
                    gamma: 1,
                };
                let res = KineticMongeSweep::solve(bands.len(), &oracle, &scaled_rects);
                let cuts = res.cuts();
                let m_opt = eval_slab_partition(bands, graph, &cuts, 1, scale);
                let m_eq2 = eval_slab_partition(bands, graph, &equal_row_cuts(bands, 2), 1, scale);
                let m_eq4 = eval_slab_partition(bands, graph, &equal_row_cuts(bands, 4), 1, scale);

                let mut slab_of = vec![0usize; bands.len()];
                let mut slab_spans: Vec<(u32, usize, usize, usize)> =
                    Vec::with_capacity(cuts.len() - 1);
                let mut hhi = 0.0f64;
                for (si, w) in cuts.windows(2).enumerate() {
                    let (u, v) = (w[0], w[1]);
                    for s_id in &mut slab_of[u..v] {
                        *s_id = si;
                    }
                    let span = bands.s[v] - bands.s[u];
                    let p = span as f64 / n as f64;
                    hhi += p * p;
                    if span >= 4096 {
                        sum_ge4k += 1;
                    }
                    slab_spans.push((span, si, bands.s[u] as usize, bands.s[v] as usize));
                }
                slab_spans.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
                let (top1_span, top1_id, top1_lo, top1_hi) = slab_spans[0];
                let top2_span = if slab_spans.len() > 1 {
                    slab_spans[1].0
                } else {
                    0
                };
                let mut top1_in = 0u64;
                for &(src, dst, w) in &graph.edges {
                    if slab_of[src] == top1_id && slab_of[dst] == top1_id {
                        top1_in += w as u64;
                    }
                }
                if bi == 0 {
                    let b_lo = f_byte_at(&blk.f_counts, top1_lo);
                    let b_hi = f_byte_at(&blk.f_counts, top1_hi.saturating_sub(1));
                    blk0_range = format!(
                        "{}..{} ({:.1} KiB)",
                        fmt_byte(b_lo),
                        fmt_byte(b_hi),
                        top1_span as f64 / 1024.0
                    );
                }

                tot_rows += n;
                opt_in += m_opt.in_slab_rows;
                eq2_in += m_eq2.in_slab_rows;
                eq4_in += m_eq4.in_slab_rows;
                sum_hhi += hhi * n as f64;
                sum_top1_rows += top1_span as u64;
                sum_top2_rows += top2_span as u64;
                sum_top1_in += top1_in;
            }

            let opt_f = opt_in as f64 / tot_rows as f64;
            let hhi_f = sum_hhi / tot_rows as f64;
            let lift = opt_f / hhi_f.max(1e-9);
            let eq2_f = eq2_in as f64 / tot_rows as f64;
            let eq4_f = eq4_in as f64 / tot_rows as f64;
            let mean_ge4k = sum_ge4k as f64 / blocks.len() as f64;
            let mean_top1_kib = (sum_top1_rows as f64 / blocks.len() as f64) / 1024.0;
            let mean_top2_kib = (sum_top2_rows as f64 / blocks.len() as f64) / 1024.0;
            let top1_row_frac = sum_top1_rows as f64 / tot_rows as f64;
            let top1_in_frac = sum_top1_in as f64 / tot_rows as f64;

            writeln!(
                tsv,
                "{name}\t{}\t{label}\t{opt_f:.4}\t{hhi_f:.4}\t{lift:.2}\t{eq2_f:.4}\t{eq4_f:.4}\t{mean_ge4k:.2}\t{mean_top1_kib:.1}\t{top1_row_frac:.4}\t{top1_in_frac:.4}\t{mean_top2_kib:.1}\t{blk0_range}",
                blocks.len()
            )
            .unwrap();
            println!(
                "  [ANATOMY {name} {label}] opt_in={opt_f:.4} vs HHI_null={hhi_f:.4} ({lift:.2}x lift!) | eq2={eq2_f:.4} eq4={eq4_f:.4} | >=4KiB={mean_ge4k:.1} top1={mean_top1_kib:.1}KiB ({:.1}% rows, {:.1}% trans) blk0={blk0_range}",
                top1_row_frac * 100.0,
                top1_in_frac * 100.0
            );
        }
    }
    std::fs::write(out_dir.join(format!("{tag}_q3_anatomy.tsv")), &tsv).unwrap();
}

// ---------------------------------------------------------------------------
// Main entry point
// ---------------------------------------------------------------------------

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut stage = "all".to_string();
    let mut corpus_dir = PathBuf::from("/tmp/near-monge-corpora");
    let mut out_dir = PathBuf::from("data");
    let mut tag = "baseline".to_string();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--stage" => {
                stage = args[i + 1].clone();
                i += 2;
            }
            "--corpora" => {
                corpus_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--out" => {
                out_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--tag" => {
                tag = args[i + 1].clone();
                i += 2;
            }
            other => panic!("unknown arg: {other}"),
        }
    }

    std::fs::create_dir_all(&out_dir).unwrap();

    if stage == "verify" || stage == "all" {
        run_verify();
        if stage == "verify" {
            return;
        }
    }

    println!(
        "=== Loading pinned corpora from {} (stage={stage}) ===",
        corpus_dir.display()
    );
    let need_top3 = stage == "q1" || stage == "all";
    let wiki = load_corpus_blocks(&corpus_dir.join("wikidata.bz2"), true, need_top3);
    let docs = load_corpus_blocks(&corpus_dir.join("docs_md-base.bz2"), false, false);
    let src = load_corpus_blocks(&corpus_dir.join("src_rs-base.bz2"), false, false);
    let json = load_corpus_blocks(&corpus_dir.join("repo_json-base.bz2"), false, false);

    let corpora: Vec<(&str, Vec<RealBlock>, Vec<usize>)> = vec![
        ("wikidata", wiki, vec![0, 19, 38, 57, 76, 95]),
        ("docs_md", docs, vec![0, 4, 8, 12]),
        ("src_rs", src, vec![0, 3, 6, 9]),
        ("repo_json", json, vec![0, 3, 6, 10]),
    ];

    for (name, blocks, _) in &corpora {
        let tot_n: usize = blocks.iter().map(|b| b.fl.n).sum();
        let tot_r: usize = blocks.iter().map(|b| b.fl.len()).sum();
        let open_cnt = blocks.iter().filter(|b| b.open_admitted).count();
        println!(
            "  [{name}] blocks={}, total_n={tot_n}, total_r={tot_r} (r/n={:.4}), open_admitted={open_cnt}/{}",
            blocks.len(),
            tot_r as f64 / tot_n.max(1) as f64,
            blocks.len()
        );
    }

    if stage == "q1" || stage == "all" {
        run_q1(&corpora, &out_dir, &tag);
    }
    if stage == "q2" || stage == "all" {
        run_q2(&corpora, &out_dir, &tag);
    }
    if stage == "q3" || stage == "all" {
        run_q3(&corpora, &out_dir, &tag);
    }
    if stage == "q3_anatomy" || stage == "all" {
        run_q3_anatomy(&corpora, &out_dir, &tag);
    }
}
