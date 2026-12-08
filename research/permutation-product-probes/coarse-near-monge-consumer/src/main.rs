//! Executable driver for coarsened near-Monge partitioning and paid BWT walk consumers.
//!
//! Stages:
//!   --stage verify   Theorem 5 exhaustive+seeded checks, run-space matrix exactness, consumer exactness
//!   --stage q1       Core-and-dust suppression via per-slab penalty alpha on 24-block exact-oracle panel
//!   --stage q2       Exact oracle vs run-space alphabet/sub-bucket/grid DP accuracy, speed & scratch
//!   --stage q3       Causal locality-to-consumption & construction-consumption-memory frontier (WARM & L3-COLD)
//!   --stage all      Run verify -> q1 -> q2 -> q3

#![forbid(unsafe_code)]

use coarse_near_monge_consumer::consumers::{
    build_lf_table, select_hotcore_window, select_slab_u16_dp_cuts, walk_ctrl_u32_1l,
    walk_ctrl_u32_4l, walk_full_lf2_4l_prepared, walk_hotcore_lf2_1l, walk_hotcore_lf2_4l_prepared,
    walk_slab_u16_1l, walk_slab_u16_4l, HotCoreLf2Table, SegmentPlan, SlabU16Table,
    SLAB_U16_MAX_WIDTH,
};
use coarse_near_monge_consumer::{
    band_cuts_to_row_cuts, build_transition_matrix_from_fl, build_transition_matrix_from_runs,
    eval_row_partition, exact_window_retention, extract_runs, fixed_width_cuts,
    measure_lf2_utilization, select_fixed_width_core, solve_coarse_dp, uniform_row_cuts,
    CoarseAtomGrid, PenalizedSqSpanOracle, Run,
};
use mibz2::bwt::{InverseBwt, Plain, Segmented};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use near_monge_partitions::{
    build_band_overlap_graph, dp_naive, AffineBands, BandOverlapGraph, KineticMongeSweep,
};
use std::fmt::Write as FmtWrite;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const Q2_TIMING_REPEATS: usize = 7;
const Q3_REPEATS: usize = 9;
/// 48 MiB eviction buffer (exceeds 45 MiB Haswell L3) for L3-COLD runs.
const L3_FLUSH_BYTES: usize = 48 * 1024 * 1024;

/// Exact nanosecond thread CPU time (`field 0` of `/proc/thread-self/schedstat`),
/// 100% safe (`#![forbid(unsafe_code)]`), immune to shared-VM runqueue wait.
fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_ascii_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

struct Timer {
    cpu0: u64,
    wall0: Instant,
}

impl Timer {
    fn start() -> Self {
        Self {
            cpu0: thread_cpu_ns(),
            wall0: Instant::now(),
        }
    }

    /// Returns `(cpu_ms, wall_ms)`.
    fn elapsed_ms(&self) -> (f64, f64) {
        let cpu_ns = thread_cpu_ns().saturating_sub(self.cpu0);
        let wall_ms = self.wall0.elapsed().as_secs_f64() * 1e3;
        (cpu_ns as f64 * 1e-6, wall_ms)
    }
}

// ---------------------------------------------------------------------------
// Deterministic xorshift64* PRNG
// ---------------------------------------------------------------------------

struct Rng64(u64);

impl Rng64 {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        })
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

fn next_permutation(a: &mut [u32]) -> bool {
    let n = a.len();
    if n < 2 {
        return false;
    }
    let mut i = n - 2;
    while a[i] >= a[i + 1] {
        if i == 0 {
            return false;
        }
        i -= 1;
    }
    let mut j = n - 1;
    while a[j] <= a[i] {
        j -= 1;
    }
    a.swap(i, j);
    a[i + 1..].reverse();
    true
}

// ---------------------------------------------------------------------------
// Corpus loading
// ---------------------------------------------------------------------------

struct RealBlock {
    ll: Vec<u8>,
    counts: [u32; 256],
    orig_ptr: u32,
    runs: Vec<Run>,
    fl: Vec<u32>,
    bands: AffineBands,
    expected_out: Vec<u8>,
}

fn load_corpus_blocks(path: &Path, wikidata_heldout: bool) -> Vec<RealBlock> {
    let raw =
        std::fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut all: Vec<(Vec<u8>, [u32; 256], u32)> = Vec::new();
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
                all.push((l_buf.clone(), counts, blk.orig_ptr));
            }
        } else if n >= 1024 {
            all.push((l_buf.clone(), counts, blk.orig_ptr));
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

    let mut plain = Plain::default();
    selected
        .into_iter()
        .map(|(ll, counts, orig_ptr)| {
            let n = ll.len();
            let runs = extract_runs(&ll);
            let mut starts = [0usize; 256];
            let mut acc = 0usize;
            for c in 0..256 {
                starts[c] = acc;
                acc += counts[c] as usize;
            }
            let mut fl = vec![0u32; n];
            let mut pos = starts;
            for (y, &b) in ll.iter().enumerate() {
                let x = pos[b as usize];
                fl[x] = y as u32;
                pos[b as usize] = x + 1;
            }
            let bands = AffineBands::from_perm(&fl);
            let mut expected_out = Vec::new();
            plain.invert(&ll, &counts, orig_ptr, &mut expected_out);
            RealBlock {
                ll,
                counts,
                orig_ptr,
                runs,
                fl,
                bands,
                expected_out,
            }
        })
        .collect()
}

fn oracle_panel_indices(name: &str, len: usize) -> Vec<usize> {
    match name {
        "wikidata" => (0..12).map(|k| k * 10).filter(|&i| i < len).collect(),
        "docs_md" => vec![0, 4, 8, 12].into_iter().filter(|&i| i < len).collect(),
        "src_rs" => vec![0, 3, 6, 9].into_iter().filter(|&i| i < len).collect(),
        "repo_json" => vec![0, 3, 6, 10].into_iter().filter(|&i| i < len).collect(),
        _ => (0..len.min(4)).collect(),
    }
}

fn load_all_corpora(
    corpus_dir: &Path,
    corpus_filter: Option<&str>,
) -> Vec<(&'static str, Vec<RealBlock>)> {
    let specs: &[(&'static str, &str, bool)] = &[
        ("wikidata", "wikidata.bz2", true),
        ("docs_md", "docs_md-base.bz2", false),
        ("src_rs", "src_rs-base.bz2", false),
        ("repo_json", "repo_json-base.bz2", false),
    ];
    let mut out = Vec::new();
    for &(name, file, wiki) in specs {
        if let Some(only) = corpus_filter {
            if name != only {
                continue;
            }
        }
        out.push((name, load_corpus_blocks(&corpus_dir.join(file), wiki)));
    }
    assert!(
        !out.is_empty(),
        "unknown corpus filter: {:?}",
        corpus_filter
    );
    out
}

// ---------------------------------------------------------------------------
// Stage 0: Exhaustive Theorem 5, Run-Space Matrix, and Consumer Verification
// ---------------------------------------------------------------------------

fn verify_synthetic_consumer(ll: &[u8], orig_ptr: u32, label: &str) {
    let n = ll.len();
    let mut counts = [0u32; 256];
    for &b in ll {
        counts[b as usize] += 1;
    }

    let mut tt = Vec::new();
    build_lf_table(ll, &counts, &mut tt);

    // Reference 1: exact LF 1-lane walk (matches mibz2::bwt::Segmented on all columns, and
    // matches mibz2::bwt::Plain identically whenever orig_ptr's cycle length divides n, including
    // 100% of single-cycle BWTs).
    let mut expected_lf = Vec::new();
    walk_ctrl_u32_1l(&tt, orig_ptr, &mut expected_lf);

    if n > 0 {
        let mut cyc = 0usize;
        let mut cur = orig_ptr as usize;
        loop {
            cur = (tt[cur] >> 8) as usize;
            cyc += 1;
            if cur == orig_ptr as usize || cyc > n {
                break;
            }
        }
        if n.is_multiple_of(cyc) {
            let mut plain = Plain::default();
            let mut expected_plain = Vec::new();
            plain.invert(ll, &counts, orig_ptr, &mut expected_plain);
            assert_eq!(
                expected_lf, expected_plain,
                "{label}: LF vs Plain mismatch on cycle-dividing column (cyc={cyc}, n={n})"
            );
        }
    }

    let mut plan = SegmentPlan::new();
    let mut out = Vec::new();

    walk_ctrl_u32_4l(&tt, orig_ptr, &mut plan, &mut out);
    assert_eq!(out, expected_lf, "{label}: ctrl_u32_4l mismatch");

    let runs = extract_runs(ll);
    let cuts_dp = select_slab_u16_dp_cuts(&runs, &counts, n);
    let slab_dp = SlabU16Table::build_from_lf(&tt, cuts_dp);
    walk_slab_u16_1l(&slab_dp, ll, &tt, orig_ptr, &mut out);
    assert_eq!(out, expected_lf, "{label}: slab_u16_dp_1l mismatch");
    walk_slab_u16_4l(&slab_dp, ll, &tt, orig_ptr, &mut plan, &mut out);
    assert_eq!(out, expected_lf, "{label}: slab_u16_dp_4l mismatch");

    let cuts_eq = fixed_width_cuts(n, SLAB_U16_MAX_WIDTH);
    let slab_eq = SlabU16Table::build_from_lf(&tt, cuts_eq);
    walk_slab_u16_4l(&slab_eq, ll, &tt, orig_ptr, &mut plan, &mut out);
    assert_eq!(out, expected_lf, "{label}: slab_u16_eq64k_4l mismatch");

    if n > 0 {
        for &w_target in &[1usize, 4, 64, 65_536] {
            let (s_opt, e_opt) = select_hotcore_window(&runs, &counts, w_target as u32, true);
            let hot1 = HotCoreLf2Table::from_1l(&tt, s_opt, e_opt);
            walk_hotcore_lf2_1l(&tt, &hot1, orig_ptr, &mut out);
            assert_eq!(
                out, expected_lf,
                "{label}: hotcore_lf2_1l(w={w_target}) mismatch"
            );

            let num_segs = plan.prepare(n, orig_ptr);
            let hot4 = HotCoreLf2Table::from_4l(&tt, s_opt, e_opt, &plan.stop_bits);
            walk_hotcore_lf2_4l_prepared(&tt, &hot4, orig_ptr, num_segs, &mut plan, &mut out);
            assert_eq!(
                out, expected_lf,
                "{label}: hotcore_lf2_4l(w={w_target}) mismatch"
            );

            let full4 = HotCoreLf2Table::from_4l(&tt, 0, n, &plan.stop_bits);
            walk_full_lf2_4l_prepared(&tt, &full4.entries, orig_ptr, num_segs, &mut plan, &mut out);
            assert_eq!(out, expected_lf, "{label}: full_lf2_4l mismatch");
        }
    }
}

fn run_verify(corpora: &[(&'static str, Vec<RealBlock>)]) {
    println!("=== STAGE VERIFY: Theorem 5, Run-Space Matrix, and Consumer Exactness ===");

    // 1. Exhaustive Theorem 5 check over all 5,913 bijections (n = 1..=7) x 3 (gamma, alpha) pairs.
    let mut total_bijections = 0usize;
    let mut total_dp_checks = 0usize;
    for n in 1..=7usize {
        let mut p: Vec<u32> = (0..n as u32).collect();
        loop {
            total_bijections += 1;
            let bands = AffineBands::from_perm(&p);
            let g = build_band_overlap_graph(&bands);
            let b = bands.len();
            for &(gamma, alpha, scale) in &[(1i128, 0i128, 4i128), (1, 15, 6), (1, 200, 10)] {
                let scaled_rects: Vec<(usize, usize, i128)> = g
                    .rects
                    .iter()
                    .map(|&(a, bb, w)| (a, bb, w * scale))
                    .collect();
                let oracle = PenalizedSqSpanOracle {
                    s: &bands.s,
                    gamma,
                    alpha,
                };
                let naive = dp_naive(b, &oracle, &scaled_rects);
                let fast = KineticMongeSweep::solve(b, &oracle, &scaled_rects);
                assert_eq!(
                    fast.dp, naive.dp,
                    "Theorem 5 DP mismatch n={n} gamma={gamma} alpha={alpha} p={p:?}"
                );
                assert_eq!(
                    fast.parent, naive.parent,
                    "Theorem 5 parent mismatch n={n} gamma={gamma} alpha={alpha} p={p:?}"
                );
                // Also verify row-level evaluator matches DP objective identically.
                let row_cuts = band_cuts_to_row_cuts(&bands, &fast.cuts());
                let eval = eval_row_partition(&p, &row_cuts, gamma, alpha, scale);
                let expected_obj = fast.dp[b] - scale * (g.self_loop_rows as i128);
                assert_eq!(
                    eval.objective, expected_obj,
                    "Row-level objective mismatch n={n} p={p:?}"
                );
                total_dp_checks += 1;
            }
            if !next_permutation(&mut p) {
                break;
            }
        }
    }
    assert_eq!(total_bijections, 5_913);
    println!(
        "PASS Theorem 5 exhaustive: {total_bijections} bijections (n=1..=7), {total_dp_checks} DP checks, 0 mismatches"
    );

    // 2. Seeded Theorem 5 stress: 300 random instances N in [8, 128], alpha forcing K=1..N.
    let mut rng = Rng64::new(0x2026_1202_c0a5_e001);
    for trial in 0..300usize {
        let n = 8 + rng.gen_range(121);
        let mut s = Vec::with_capacity(n + 1);
        let mut acc = 0u32;
        s.push(0);
        for _ in 0..n {
            acc += 1 + rng.gen_range(40) as u32;
            s.push(acc);
        }
        let r_cnt = rng.gen_range(4 * n + 1);
        let mut rects = Vec::with_capacity(r_cnt);
        for _ in 0..r_cnt {
            let a = rng.gen_range(n - 1);
            let b = a + 1 + rng.gen_range(n - 1 - a);
            let w = 1 + rng.gen_range(500) as i128;
            rects.push((a, b, w));
        }
        let alpha = match trial % 4 {
            0 => 0,
            1 => 100,
            2 => 50_000,
            _ => 5_000_000_000, // forces K=1
        };
        let oracle = PenalizedSqSpanOracle {
            s: &s,
            gamma: 1,
            alpha,
        };
        let naive = dp_naive(n, &oracle, &rects);
        let fast = KineticMongeSweep::solve(n, &oracle, &rects);
        assert_eq!(fast.dp, naive.dp, "seeded trial {trial} dp mismatch");
        assert_eq!(
            fast.parent, naive.parent,
            "seeded trial {trial} parent mismatch"
        );
    }
    println!("PASS Theorem 5 seeded stress: 300/300 random instances (N in [8,128]), 0 mismatches");

    // 3. Synthetic & adversarial consumer checks (including edge lengths, 0%/100% escape, multi-cycle).
    verify_synthetic_consumer(&[], 0, "empty");
    verify_synthetic_consumer(b"a", 0, "len1");
    verify_synthetic_consumer(b"ba", 0, "len2_0");
    verify_synthetic_consumer(b"ba", 1, "len2_1");
    verify_synthetic_consumer(b"nnbaaa", 3, "banana");
    verify_synthetic_consumer(&vec![b'x'; 70_000], 12_345, "const_70k_0pct_escape");
    let alt: Vec<u8> = (0..70_000).map(|i| (i % 251) as u8).collect();
    verify_synthetic_consumer(&alt, 65_535, "alt_70k_high_escape");
    verify_synthetic_consumer(&alt[..65_535], 0, "boundary_65535");
    verify_synthetic_consumer(&alt[..65_536], 65_535, "boundary_65536");
    verify_synthetic_consumer(&alt[..65_537], 32_768, "boundary_65537");
    // Multi-cycle synthetic byte columns (arbitrary strings whose BWT LF has >1 cycle).
    let mut rng_syn = Rng64::new(0xdead_beef_cafe_1234);
    for t in 0..20usize {
        let len = 50 + rng_syn.gen_range(200);
        let ll: Vec<u8> = (0..len).map(|_| (rng_syn.gen_range(16)) as u8).collect();
        let orig = rng_syn.gen_range(len) as u32;
        verify_synthetic_consumer(&ll, orig, &format!("multicycle_{t}"));
    }
    println!("PASS synthetic & adversarial consumer suite (0/100% escape, 65535/65536/65537, 20 multi-cycle)");

    // 4. All 150 real BWT blocks: run-space matrix exactness + ALL consumers bit-exactness.
    let mut blocks_checked = 0usize;
    let mut tt = Vec::new();
    let mut plan = SegmentPlan::new();
    let mut out = Vec::new();

    for (cname, blocks) in corpora {
        for (bi, blk) in blocks.iter().enumerate() {
            let n = blk.ll.len();
            // Run-space matrix bit-exactness across all 3 grids.
            for (gname, grid) in [
                ("alpha", CoarseAtomGrid::alphabet(&blk.counts)),
                (
                    "alpha_split",
                    CoarseAtomGrid::alphabet_split(&blk.counts, 32_768),
                ),
                ("grid256", CoarseAtomGrid::uniform_grid(n, 256)),
            ] {
                let mat_runs = build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid);
                let mat_ref = build_transition_matrix_from_fl(&blk.fl, &grid);
                assert_eq!(
                    mat_runs.w_fl, mat_ref,
                    "run-space matrix mismatch {cname}[{bi}] {gname}"
                );
            }

            // Consumer exactness.
            build_lf_table(&blk.ll, &blk.counts, &mut tt);
            walk_ctrl_u32_1l(&tt, blk.orig_ptr, &mut out);
            assert_eq!(out, blk.expected_out, "{cname}[{bi}] ctrl_u32_1l");

            walk_ctrl_u32_4l(&tt, blk.orig_ptr, &mut plan, &mut out);
            assert_eq!(out, blk.expected_out, "{cname}[{bi}] ctrl_u32_4l");

            let cuts_dp = select_slab_u16_dp_cuts(&blk.runs, &blk.counts, n);
            let slab_dp = SlabU16Table::build_from_lf(&tt, cuts_dp);
            walk_slab_u16_1l(&slab_dp, &blk.ll, &tt, blk.orig_ptr, &mut out);
            assert_eq!(out, blk.expected_out, "{cname}[{bi}] slab_u16_dp_1l");
            walk_slab_u16_4l(&slab_dp, &blk.ll, &tt, blk.orig_ptr, &mut plan, &mut out);
            assert_eq!(out, blk.expected_out, "{cname}[{bi}] slab_u16_dp_4l");

            let cuts_eq = fixed_width_cuts(n, SLAB_U16_MAX_WIDTH);
            let slab_eq = SlabU16Table::build_from_lf(&tt, cuts_eq);
            walk_slab_u16_4l(&slab_eq, &blk.ll, &tt, blk.orig_ptr, &mut plan, &mut out);
            assert_eq!(out, blk.expected_out, "{cname}[{bi}] slab_u16_eq64k_4l");

            let (s_opt, e_opt) = select_hotcore_window(&blk.runs, &blk.counts, 65_536, true);
            let (s_low, e_low) = select_hotcore_window(&blk.runs, &blk.counts, 65_536, false);
            let w_eff = 65_536usize.min(n);
            let s_mid = (n / 2).saturating_sub(w_eff / 2).min(n - w_eff);
            let e_mid = s_mid + w_eff;
            assert_eq!(e_opt - s_opt, w_eff);
            assert_eq!(e_low - s_low, w_eff);
            assert_eq!(e_mid - s_mid, w_eff);

            let num_segs = plan.prepare(n, blk.orig_ptr);
            for (tag, st, en) in [
                ("opt", s_opt, e_opt),
                ("mid", s_mid, e_mid),
                ("low", s_low, e_low),
            ] {
                let h1 = HotCoreLf2Table::from_1l(&tt, st, en);
                walk_hotcore_lf2_1l(&tt, &h1, blk.orig_ptr, &mut out);
                assert_eq!(out, blk.expected_out, "{cname}[{bi}] hotcore_lf2_1l_{tag}");

                let h4 = HotCoreLf2Table::from_4l(&tt, st, en, &plan.stop_bits);
                walk_hotcore_lf2_4l_prepared(&tt, &h4, blk.orig_ptr, num_segs, &mut plan, &mut out);
                assert_eq!(out, blk.expected_out, "{cname}[{bi}] hotcore_lf2_4l_{tag}");
            }

            let full4 = HotCoreLf2Table::from_4l(&tt, 0, n, &plan.stop_bits);
            walk_full_lf2_4l_prepared(
                &tt,
                &full4.entries,
                blk.orig_ptr,
                num_segs,
                &mut plan,
                &mut out,
            );
            assert_eq!(out, blk.expected_out, "{cname}[{bi}] full_lf2_4l");

            blocks_checked += 1;
        }
    }
    println!(
        "PASS real-BWT exactness: {blocks_checked}/150 blocks, 450/450 run-space matrices & all consumers 100% bit-exact"
    );
}

// ---------------------------------------------------------------------------
// Stage Q1: Core-and-dust suppression via per-slab penalty alpha
// ---------------------------------------------------------------------------

fn run_q1(corpora: &[(&'static str, Vec<RealBlock>)], data_dir: &Path) {
    println!("=== STAGE Q1: Core-and-dust suppression via per-slab penalty alpha ===");
    let alpha_fracs: &[(f64, &str)] = &[
        (0.0, "0.000"),
        (0.002, "0.002"),
        (0.005, "0.005"),
        (0.01, "0.010"),
        (0.02, "0.020"),
        (0.05, "0.050"),
    ];
    let scales: &[(&str, i128, i128)] = &[("n/2", 1, 2), ("1n", 1, 1)];

    let mut tsv = String::new();
    writeln!(
        tsv,
        "corpus\tpanel_blocks\tscale\talpha_frac\tmean_K\tmed_K\tmean_in_frac\trel_in_vs_a0\tmean_hhi\tmean_lift\tmed_slab_kib\tmax_slab_kib\tmean_solve_ms"
    )
    .unwrap();

    for (cname, blocks) in corpora {
        let idxs = oracle_panel_indices(cname, blocks.len());
        let graphs: Vec<(usize, BandOverlapGraph)> = idxs
            .iter()
            .map(|&i| (i, build_band_overlap_graph(&blocks[i].bands)))
            .collect();

        for &(sname, num, den) in scales {
            let mut baseline_in = 0.0f64;
            for &(af, af_lbl) in alpha_fracs {
                let mut ks = Vec::new();
                let mut med_slabs = Vec::new();
                let mut max_slabs = Vec::new();
                let mut in_sum = 0.0f64;
                let mut hhi_sum = 0.0f64;
                let mut solve_ms_sum = 0.0f64;

                for &(bi, ref g) in &graphs {
                    let blk = &blocks[bi];
                    let n = blk.ll.len() as i128;
                    let lambda = (n * num) / den;
                    let alpha = ((lambda as f64) * (n as f64) * af).round() as i128;
                    let scaled_rects: Vec<(usize, usize, i128)> = g
                        .rects
                        .iter()
                        .map(|&(a, b, w)| (a, b, w * lambda))
                        .collect();
                    let oracle = PenalizedSqSpanOracle {
                        s: &blk.bands.s,
                        gamma: 1,
                        alpha,
                    };
                    let t0 = Instant::now();
                    let sol = KineticMongeSweep::solve(blk.bands.len(), &oracle, &scaled_rects);
                    solve_ms_sum += t0.elapsed().as_secs_f64() * 1e3;

                    let row_cuts = band_cuts_to_row_cuts(&blk.bands, &sol.cuts());
                    let m = eval_row_partition(&blk.fl, &row_cuts, 1, alpha, lambda);
                    ks.push(m.num_slabs);
                    med_slabs.push(m.median_slab_rows);
                    max_slabs.push(m.max_slab_rows);
                    in_sum += m.in_slab_frac();
                    hhi_sum += m.hhi_null;
                }
                let nb = graphs.len() as f64;
                let mean_k = ks.iter().sum::<usize>() as f64 / nb;
                ks.sort_unstable();
                let med_k = ks[ks.len() / 2];
                med_slabs.sort_unstable();
                let med_slab_kib = med_slabs[med_slabs.len() / 2] as f64 / 1024.0;
                let max_slab_kib = *max_slabs.iter().max().unwrap_or(&0) as f64 / 1024.0;
                let mean_in = in_sum / nb;
                let mean_hhi = hhi_sum / nb;
                let mean_lift = if mean_hhi > 0.0 {
                    mean_in / mean_hhi
                } else {
                    0.0
                };
                if af == 0.0 {
                    baseline_in = mean_in;
                }
                let rel_in = if baseline_in > 0.0 {
                    mean_in / baseline_in
                } else {
                    1.0
                };
                let mean_ms = solve_ms_sum / nb;
                writeln!(
                    tsv,
                    "{cname}\t{}\t{sname}\t{af_lbl}\t{mean_k:.2}\t{med_k}\t{mean_in:.6}\t{rel_in:.6}\t{mean_hhi:.6}\t{mean_lift:.4}\t{med_slab_kib:.2}\t{max_slab_kib:.2}\t{mean_ms:.2}",
                    graphs.len()
                )
                .unwrap();
                println!(
                    "Q1 {cname:9} {sname:3} alpha={af_lbl}: med_K={med_k:6} mean_K={mean_k:8.1} in={mean_in:.4} (rel={rel_in:.4}) lift={mean_lift:.2}x med_slab={med_slab_kib:6.1}KiB max={max_slab_kib:5.1}KiB ({mean_ms:.1} ms/blk)"
                );
            }
        }
    }
    std::fs::write(data_dir.join("q1_alpha_sweep.tsv"), tsv).unwrap();
}

// ---------------------------------------------------------------------------
// Stage Q2: Coarsening Frontier (Exact Oracle vs Run-Space Alphabet / Grid DP)
// ---------------------------------------------------------------------------

fn run_q2(corpora: &[(&'static str, Vec<RealBlock>)], data_dir: &Path) {
    println!("=== STAGE Q2: Exact Oracle vs Run-Space Coarsened DP Frontier ===");
    // Evaluate both dust-free penalized regime (alpha = 0.01 * lambda * n) and unconstrained (alpha = 0)
    // across both L2-core scale (n/2) and half-block scale (1n).
    let regimes: &[(&str, i128, i128, f64)] = &[
        ("n/2_a0.010", 1, 2, 0.010),
        ("1n_a0.010", 1, 1, 0.010),
        ("1n_a0.000", 1, 1, 0.000),
    ];

    let mut tsv_oracle = String::new();
    writeln!(
        tsv_oracle,
        "corpus\tregime\tmethod\tmean_M\tmean_K\tmean_in\trel_vs_oracle\tobj_gap_pct\tmean_hhi\tmean_lift\tmed_slab_kib\tmax_slab_kib\tmean_ms_per_blk\tspeedup_vs_oracle\tscratch_kib"
    )
    .unwrap();

    for (cname, blocks) in corpora {
        let idxs = oracle_panel_indices(cname, blocks.len());
        let nb = idxs.len() as f64;

        for &(rname, num, den, af) in regimes {
            // 1. Exact band-level oracle (KineticMongeSweep).
            let mut oracle_ins = Vec::new();
            let mut oracle_objs = Vec::new();
            let mut oracle_ks = Vec::new();
            let mut oracle_meds = Vec::new();
            let mut oracle_maxs = Vec::new();
            let mut oracle_hhis = Vec::new();
            let mut oracle_ms_total = 0.0f64;
            let mut oracle_scratch_max = 0usize;

            for &bi in &idxs {
                let blk = &blocks[bi];
                let n = blk.ll.len() as i128;
                let lambda = (n * num) / den;
                let alpha = ((lambda as f64) * (n as f64) * af).round() as i128;
                let t0 = Timer::start();
                let g = build_band_overlap_graph(&blk.bands);
                let scaled_rects: Vec<(usize, usize, i128)> = g
                    .rects
                    .iter()
                    .map(|&(a, b, w)| (a, b, w * lambda))
                    .collect();
                let oracle = PenalizedSqSpanOracle {
                    s: &blk.bands.s,
                    gamma: 1,
                    alpha,
                };
                let sol = KineticMongeSweep::solve(blk.bands.len(), &oracle, &scaled_rects);
                oracle_ms_total += t0.elapsed_ms().0;
                oracle_scratch_max = oracle_scratch_max.max(sol.peak_tree_bytes);

                let row_cuts = band_cuts_to_row_cuts(&blk.bands, &sol.cuts());
                let m = eval_row_partition(&blk.fl, &row_cuts, 1, alpha, lambda);
                oracle_ins.push(m.in_slab_frac());
                oracle_objs.push(m.objective);
                oracle_ks.push(m.num_slabs);
                oracle_meds.push(m.median_slab_rows);
                oracle_maxs.push(m.max_slab_rows);
                oracle_hhis.push(m.hhi_null);
            }
            let oracle_mean_in = oracle_ins.iter().sum::<f64>() / nb;
            let oracle_mean_hhi = oracle_hhis.iter().sum::<f64>() / nb;
            let oracle_mean_ms = oracle_ms_total / nb;
            let oracle_mean_b =
                idxs.iter().map(|&i| blocks[i].bands.len()).sum::<usize>() as f64 / nb;
            let oracle_mean_k = oracle_ks.iter().sum::<usize>() as f64 / nb;
            let mut om = oracle_meds.clone();
            om.sort_unstable();
            writeln!(
                tsv_oracle,
                "{cname}\t{rname}\toracle_kinetic\t{oracle_mean_b:.1}\t{oracle_mean_k:.2}\t{oracle_mean_in:.6}\t1.000000\t0.0000\t{oracle_mean_hhi:.6}\t{:.4}\t{:.2}\t{:.2}\t{oracle_mean_ms:.3}\t1.00\t{:.1}",
                oracle_mean_in / oracle_mean_hhi.max(1e-12),
                om[om.len() / 2] as f64 / 1024.0,
                *oracle_maxs.iter().max().unwrap_or(&0) as f64 / 1024.0,
                oracle_scratch_max as f64 / 1024.0
            )
            .unwrap();

            // 2. Fast coarsened DP methods + matched-K eq_row.
            let methods: &[&str] = &[
                "alpha_dp",
                "alpha_split_dp",
                "grid256_dp",
                "grid512_dp",
                "eq_row_matchedK",
            ];
            for &mname in methods {
                let mut m_sum = 0usize;
                let mut k_sum = 0usize;
                let mut in_sum = 0.0f64;
                let mut hhi_sum = 0.0f64;
                let mut obj_gap_sum = 0.0f64;
                let mut meds = Vec::new();
                let mut maxs = Vec::new();
                let mut scratch_max = 0usize;

                // Evaluate quality once.
                for (pos_i, &bi) in idxs.iter().enumerate() {
                    let blk = &blocks[bi];
                    let n = blk.ll.len();
                    let lambda = (n as i128 * num) / den;
                    let alpha = ((lambda as f64) * (n as f64) * af).round() as i128;

                    let (cuts, m_atoms, scratch) = match mname {
                        "alpha_dp" => {
                            let grid = CoarseAtomGrid::alphabet(&blk.counts);
                            let mat =
                                build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid);
                            let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                            (sol.cuts, grid.num_atoms(), sol.scratch_bytes)
                        }
                        "alpha_split_dp" => {
                            let grid = CoarseAtomGrid::alphabet_split(&blk.counts, 32_768);
                            let mat =
                                build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid);
                            let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                            (sol.cuts, grid.num_atoms(), sol.scratch_bytes)
                        }
                        "grid256_dp" => {
                            let grid = CoarseAtomGrid::uniform_grid(n, 256);
                            let mat =
                                build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid);
                            let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                            (sol.cuts, grid.num_atoms(), sol.scratch_bytes)
                        }
                        "grid512_dp" => {
                            let grid = CoarseAtomGrid::uniform_grid(n, 512);
                            let mat =
                                build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid);
                            let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                            (sol.cuts, grid.num_atoms(), sol.scratch_bytes)
                        }
                        "eq_row_matchedK" => {
                            let k = oracle_ks[pos_i];
                            (uniform_row_cuts(n, k), k, k * 4)
                        }
                        _ => unreachable!(),
                    };
                    let ev = eval_row_partition(&blk.fl, &cuts, 1, alpha, lambda);
                    m_sum += m_atoms;
                    k_sum += ev.num_slabs;
                    in_sum += ev.in_slab_frac();
                    hhi_sum += ev.hhi_null;
                    let denom = oracle_objs[pos_i].abs().max(1) as f64;
                    obj_gap_sum += ((ev.objective - oracle_objs[pos_i]) as f64 / denom) * 100.0;
                    meds.push(ev.median_slab_rows);
                    maxs.push(ev.max_slab_rows);
                    scratch_max = scratch_max.max(scratch);
                }

                // Pinned CPU timing over Q2_TIMING_REPEATS repeats (median per-block CPU ms).
                let mut rep_ms = Vec::with_capacity(Q2_TIMING_REPEATS);
                for _ in 0..Q2_TIMING_REPEATS {
                    let t0 = Timer::start();
                    for (pos_i, &bi) in idxs.iter().enumerate() {
                        let blk = &blocks[bi];
                        let n = blk.ll.len();
                        let lambda = (n as i128 * num) / den;
                        let alpha = ((lambda as f64) * (n as f64) * af).round() as i128;
                        match mname {
                            "alpha_dp" => {
                                let grid = CoarseAtomGrid::alphabet(&blk.counts);
                                let mat = build_transition_matrix_from_runs(
                                    &blk.runs,
                                    &blk.counts,
                                    &grid,
                                );
                                let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                                black_box(sol.objective);
                            }
                            "alpha_split_dp" => {
                                let grid = CoarseAtomGrid::alphabet_split(&blk.counts, 32_768);
                                let mat = build_transition_matrix_from_runs(
                                    &blk.runs,
                                    &blk.counts,
                                    &grid,
                                );
                                let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                                black_box(sol.objective);
                            }
                            "grid256_dp" => {
                                let grid = CoarseAtomGrid::uniform_grid(n, 256);
                                let mat = build_transition_matrix_from_runs(
                                    &blk.runs,
                                    &blk.counts,
                                    &grid,
                                );
                                let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                                black_box(sol.objective);
                            }
                            "grid512_dp" => {
                                let grid = CoarseAtomGrid::uniform_grid(n, 512);
                                let mat = build_transition_matrix_from_runs(
                                    &blk.runs,
                                    &blk.counts,
                                    &grid,
                                );
                                let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                                black_box(sol.objective);
                            }
                            "eq_row_matchedK" => {
                                let cuts = uniform_row_cuts(n, oracle_ks[pos_i]);
                                black_box(cuts.len());
                            }
                            _ => unreachable!(),
                        }
                    }
                    rep_ms.push(t0.elapsed_ms().0 / nb);
                }
                rep_ms.sort_by(|a, b| a.total_cmp(b));
                let med_ms = rep_ms[rep_ms.len() / 2];
                let mean_in = in_sum / nb;
                let mean_hhi = hhi_sum / nb;
                let rel_in = mean_in / oracle_mean_in.max(1e-12);
                let speedup = oracle_mean_ms / med_ms.max(1e-9);
                meds.sort_unstable();
                writeln!(
                    tsv_oracle,
                    "{cname}\t{rname}\t{mname}\t{:.1}\t{:.2}\t{mean_in:.6}\t{rel_in:.6}\t{:.4}\t{mean_hhi:.6}\t{:.4}\t{:.2}\t{:.2}\t{med_ms:.4}\t{speedup:.1}\t{:.1}",
                    m_sum as f64 / nb,
                    k_sum as f64 / nb,
                    obj_gap_sum / nb,
                    mean_in / mean_hhi.max(1e-12),
                    meds[meds.len() / 2] as f64 / 1024.0,
                    *maxs.iter().max().unwrap_or(&0) as f64 / 1024.0,
                    scratch_max as f64 / 1024.0
                )
                .unwrap();
                println!(
                    "Q2 {cname:9} {rname:10} {mname:15}: M={:5.1} K={:5.1} in={mean_in:.4} (rel={rel_in:.4} gap={:+.2}%) {med_ms:6.3}ms ({speedup:7.1}x) scratch={:.0}KiB",
                    m_sum as f64 / nb,
                    k_sum as f64 / nb,
                    obj_gap_sum / nb,
                    scratch_max as f64 / 1024.0
                );
            }
        }
    }
    std::fs::write(data_dir.join("q2_coarsening_oracle.tsv"), tsv_oracle).unwrap();

    // Full 150-block census for fast coarsened methods (including width-capped <= 65,535 for Consumer A
    // and fixed-width hot cores W=32K/64K/128K for Consumer B).
    let mut tsv_all = String::new();
    writeln!(
        tsv_all,
        "corpus\tblocks\tmethod\tmean_M\tmean_K\tmean_in\tmean_hhi\tmean_lift\tmed_slab_kib\tmax_slab_kib\tmean_ms_per_blk\tscratch_kib"
    )
    .unwrap();

    for (cname, blocks) in corpora {
        let nb = blocks.len() as f64;
        for &mname in &[
            "alpha_dp_1n_a0.01",
            "alpha_split_dp_1n_a0.01",
            "alpha_split_cap64k",
            "eq_64k",
        ] {
            let mut m_sum = 0usize;
            let mut k_sum = 0usize;
            let mut in_sum = 0.0f64;
            let mut hhi_sum = 0.0f64;
            let mut meds = Vec::new();
            let mut maxs = Vec::new();
            let mut scratch_max = 0usize;
            let t0 = Instant::now();
            for blk in blocks {
                let n = blk.ll.len();
                let lambda = n as i128;
                let alpha = ((lambda as f64) * (n as f64) * 0.01).round() as i128;
                let (cuts, m_atoms, scratch) = match mname {
                    "alpha_dp_1n_a0.01" => {
                        let grid = CoarseAtomGrid::alphabet(&blk.counts);
                        let mat = build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid);
                        let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                        (sol.cuts, grid.num_atoms(), sol.scratch_bytes)
                    }
                    "alpha_split_dp_1n_a0.01" => {
                        let grid = CoarseAtomGrid::alphabet_split(&blk.counts, 32_768);
                        let mat = build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid);
                        let sol = solve_coarse_dp(&grid, &mat, 1, alpha, lambda, None);
                        (sol.cuts, grid.num_atoms(), sol.scratch_bytes)
                    }
                    "alpha_split_cap64k" => {
                        let grid = CoarseAtomGrid::alphabet_split(&blk.counts, 32_768);
                        let mat = build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid);
                        let sol =
                            solve_coarse_dp(&grid, &mat, 1, 0, lambda, Some(SLAB_U16_MAX_WIDTH));
                        (sol.cuts, grid.num_atoms(), sol.scratch_bytes)
                    }
                    "eq_64k" => {
                        let cuts = fixed_width_cuts(n, SLAB_U16_MAX_WIDTH);
                        let k = cuts.len() - 1;
                        (cuts, k, k * 4)
                    }
                    _ => unreachable!(),
                };
                let ev = eval_row_partition(&blk.fl, &cuts, 1, alpha, lambda);
                m_sum += m_atoms;
                k_sum += ev.num_slabs;
                in_sum += ev.in_slab_frac();
                hhi_sum += ev.hhi_null;
                meds.push(ev.median_slab_rows);
                maxs.push(ev.max_slab_rows);
                scratch_max = scratch_max.max(scratch);
            }
            let ms = t0.elapsed().as_secs_f64() * 1e3 / nb;
            let mean_in = in_sum / nb;
            let mean_hhi = hhi_sum / nb;
            meds.sort_unstable();
            writeln!(
                tsv_all,
                "{cname}\t{}\t{mname}\t{:.1}\t{:.2}\t{mean_in:.6}\t{mean_hhi:.6}\t{:.4}\t{:.2}\t{:.2}\t{ms:.4}\t{:.1}",
                blocks.len(),
                m_sum as f64 / nb,
                k_sum as f64 / nb,
                mean_in / mean_hhi.max(1e-12),
                meds[meds.len() / 2] as f64 / 1024.0,
                *maxs.iter().max().unwrap_or(&0) as f64 / 1024.0,
                scratch_max as f64 / 1024.0
            )
            .unwrap();
            println!(
                "Q2-all150 {cname:9} ({:3} blks) {mname:24}: K={:5.1} in={mean_in:.4} lift={:.2}x max={:.1}KiB ({ms:.3} ms/blk)",
                blocks.len(),
                k_sum as f64 / nb,
                mean_in / mean_hhi.max(1e-12),
                *maxs.iter().max().unwrap_or(&0) as f64 / 1024.0
            );
        }
    }
    std::fs::write(data_dir.join("q2_coarsening_all150.tsv"), tsv_all).unwrap();
}

// ---------------------------------------------------------------------------
// Stage Q3: Causal Locality-to-Consumption & Paid Trade-Off Frontier
// ---------------------------------------------------------------------------

fn flush_l3(buf: &mut [u8]) {
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0] as u64);
    }
    black_box(acc);
}

fn stats_ratio(arm_ms: &[f64], ctrl_ms: &[f64]) -> (f64, f64, f64, usize, f64) {
    let mut ratios: Vec<f64> = arm_ms
        .iter()
        .zip(ctrl_ms.iter())
        .map(|(&a, &c)| a / c)
        .collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    ratios.sort_by(|a, b| a.total_cmp(b));
    let n = ratios.len();
    let med = ratios[n / 2];
    // For n = 9: exact 96.1% two-sided binomial order-statistic CI is [sorted[1], sorted[7]].
    let lo = ratios[1.min(n - 1)];
    let hi = ratios[n.saturating_sub(2)];
    let mut arm_s = arm_ms.to_vec();
    arm_s.sort_by(|a, b| a.total_cmp(b));
    let arm_med = arm_s[n / 2];
    (med, lo, hi, wins, arm_med)
}

struct PrebuiltBlock {
    tt: Vec<u32>,
    slab_dp: SlabU16Table,
    slab_eq: SlabU16Table,
    hot64_opt_1l: HotCoreLf2Table,
    hot64_mid_1l: HotCoreLf2Table,
    hot64_low_1l: HotCoreLf2Table,
    hot64_opt_4l: HotCoreLf2Table,
    hot64_mid_4l: HotCoreLf2Table,
    hot64_low_4l: HotCoreLf2Table,
    hot32_opt_4l: HotCoreLf2Table,
    hot32_low_4l: HotCoreLf2Table,
    hot128_opt_4l: HotCoreLf2Table,
    hot128_low_4l: HotCoreLf2Table,
    full_lf2_4l: HotCoreLf2Table,
    num_segs: usize,
    stop_bits: Vec<u64>,
    starts: Vec<u32>,
    seg_of_row: Vec<(u32, u16)>,
    p_stay_64_opt: f64,
    p_stay_64_mid: f64,
    p_stay_64_low: f64,
    p_stay_32_opt: f64,
    p_stay_32_low: f64,
    p_stay_128_opt: f64,
    p_stay_128_low: f64,
}

fn prepare_prebuilt_blocks(blocks: &[RealBlock]) -> Vec<PrebuiltBlock> {
    let mut plan = SegmentPlan::new();
    blocks
        .iter()
        .map(|blk| {
            let n = blk.ll.len();
            let mut tt = Vec::new();
            build_lf_table(&blk.ll, &blk.counts, &mut tt);
            let cuts_dp = select_slab_u16_dp_cuts(&blk.runs, &blk.counts, n);
            let slab_dp = SlabU16Table::build_from_lf(&tt, cuts_dp);
            let cuts_eq = fixed_width_cuts(n, SLAB_U16_MAX_WIDTH);
            let slab_eq = SlabU16Table::build_from_lf(&tt, cuts_eq);

            let grid16 = CoarseAtomGrid::alphabet_split(&blk.counts, 16_384);
            let mat16 = build_transition_matrix_from_runs(&blk.runs, &blk.counts, &grid16);

            type WindowSpec = (usize, usize, f64);
            type WindowTriple = (WindowSpec, WindowSpec, WindowSpec);
            let pick = |w_target: u32| -> WindowTriple {
                let w_eff = (w_target as usize).min(n);
                let opt = select_fixed_width_core(&grid16, &mat16, w_target, true);
                let low = select_fixed_width_core(&grid16, &mat16, w_target, false);
                let mid_s = (n / 2).saturating_sub(w_eff / 2).min(n - w_eff) as u32;
                let mid_e = mid_s + w_eff as u32;
                let (_, p_opt) = exact_window_retention(&blk.fl, opt.start, opt.end);
                let (_, p_mid) = exact_window_retention(&blk.fl, mid_s, mid_e);
                let (_, p_low) = exact_window_retention(&blk.fl, low.start, low.end);
                (
                    (opt.start as usize, opt.end as usize, p_opt),
                    (mid_s as usize, mid_e as usize, p_mid),
                    (low.start as usize, low.end as usize, p_low),
                )
            };

            let ((o64s, o64e, p64o), (m64s, m64e, p64m), (l64s, l64e, p64l)) = pick(65_536);
            let ((o32s, o32e, p32o), _, (l32s, l32e, p32l)) = pick(32_768);
            let ((o128s, o128e, p128o), _, (l128s, l128e, p128l)) = pick(131_072);

            let num_segs = plan.prepare(n, blk.orig_ptr);
            let hot64_opt_1l = HotCoreLf2Table::from_1l(&tt, o64s, o64e);
            let hot64_mid_1l = HotCoreLf2Table::from_1l(&tt, m64s, m64e);
            let hot64_low_1l = HotCoreLf2Table::from_1l(&tt, l64s, l64e);

            let hot64_opt_4l = HotCoreLf2Table::from_4l(&tt, o64s, o64e, &plan.stop_bits);
            let hot64_mid_4l = HotCoreLf2Table::from_4l(&tt, m64s, m64e, &plan.stop_bits);
            let hot64_low_4l = HotCoreLf2Table::from_4l(&tt, l64s, l64e, &plan.stop_bits);
            let hot32_opt_4l = HotCoreLf2Table::from_4l(&tt, o32s, o32e, &plan.stop_bits);
            let hot32_low_4l = HotCoreLf2Table::from_4l(&tt, l32s, l32e, &plan.stop_bits);
            let hot128_opt_4l = HotCoreLf2Table::from_4l(&tt, o128s, o128e, &plan.stop_bits);
            let hot128_low_4l = HotCoreLf2Table::from_4l(&tt, l128s, l128e, &plan.stop_bits);
            let full_lf2_4l = HotCoreLf2Table::from_4l(&tt, 0, n, &plan.stop_bits);

            PrebuiltBlock {
                tt,
                slab_dp,
                slab_eq,
                hot64_opt_1l,
                hot64_mid_1l,
                hot64_low_1l,
                hot64_opt_4l,
                hot64_mid_4l,
                hot64_low_4l,
                hot32_opt_4l,
                hot32_low_4l,
                hot128_opt_4l,
                hot128_low_4l,
                full_lf2_4l,
                num_segs,
                stop_bits: plan.stop_bits.clone(),
                starts: plan.starts.clone(),
                seg_of_row: plan.seg_of_row.clone(),
                p_stay_64_opt: p64o,
                p_stay_64_mid: p64m,
                p_stay_64_low: p64l,
                p_stay_32_opt: p32o,
                p_stay_32_low: p32l,
                p_stay_128_opt: p128o,
                p_stay_128_low: p128l,
            }
        })
        .collect()
}

fn load_prepared_plan(pb: &PrebuiltBlock, plan: &mut SegmentPlan) {
    plan.starts.clear();
    plan.starts.extend_from_slice(&pb.starts);
    plan.stop_bits.clear();
    plan.stop_bits.extend_from_slice(&pb.stop_bits);
    plan.seg_of_row.copy_from_slice(&pb.seg_of_row);
}

fn run_q3(
    corpora: &[(&'static str, Vec<RealBlock>)],
    build_tag: &str,
    q3_part: &str,
    data_dir: &Path,
) {
    println!("=== STAGE Q3 ({build_tag}, part={q3_part}): Causal Locality-to-Consumption & Paid Frontier ===");
    let do_breakdown = q3_part == "all" || q3_part == "breakdown";
    let do_walk_warm = q3_part == "all" || q3_part == "walk_warm";
    let do_walk_cold = q3_part == "all" || q3_part == "walk_cold";
    let do_paid_warm = q3_part == "all" || q3_part == "paid_warm";
    let do_paid_cold = q3_part == "all" || q3_part == "paid_cold";
    let mut flush_buf = if do_walk_cold || do_paid_cold {
        vec![0u8; L3_FLUSH_BYTES]
    } else {
        Vec::new()
    };
    let mut plan = SegmentPlan::new();
    let mut out = Vec::with_capacity(950_000);
    let mut seg_prod = Segmented::default();
    let mut scratch_tt = Vec::with_capacity(950_000);
    let mut scratch_hot = Vec::with_capacity(950_000);

    let mut summary_tsv = String::new();
    writeln!(
        summary_tsv,
        "build\tcorpus\tblocks\tcache\tmode\tarm\tarm_med_ms\tctrl_med_ms\tratio_med\tci_lo\tci_hi\twins\tp_stay_or_in\tpeak_kib_per_blk"
    )
    .unwrap();

    let mut repeats_tsv = String::new();
    writeln!(
        repeats_tsv,
        "build\tcorpus\tcache\tmode\tarm\trepeat\tcpu_ms\twall_ms"
    )
    .unwrap();

    let mut frontier_tsv = String::new();
    writeln!(
        frontier_tsv,
        "build\tcorpus\tblocks\tarm\tp_stay_or_in\tbase_build_ms\tselect_ms\textra_build_ms\twalk_4l_warm_ms\twalk_4l_cold_ms\ttotal_warm_ms\ttotal_cold_ms\tpeak_kib_per_blk"
    )
    .unwrap();

    // 1. Prebuilt walk arms (1-lane and 4-lane, WARM and L3-COLD).
    let walk_arms: &[(&str, &str)] = &[
        ("ctrl_u32_1l", "1l"),
        ("slab_u16_dp_1l", "1l"),
        ("slab_u16_eq64k_1l", "1l"),
        ("hot64_opt_1l", "1l"),
        ("hot64_mid_1l", "1l"),
        ("hot64_low_1l", "1l"),
        ("ctrl_u32_4l", "4l"),
        ("slab_u16_dp_4l", "4l"),
        ("slab_u16_eq64k_4l", "4l"),
        ("hot64_opt_4l", "4l"),
        ("hot64_mid_4l", "4l"),
        ("hot64_low_4l", "4l"),
        ("hot32_opt_4l", "4l"),
        ("hot32_low_4l", "4l"),
        ("hot128_opt_4l", "4l"),
        ("hot128_low_4l", "4l"),
        ("full_lf2_4l", "4l"),
    ];

    // 2. Paid 4-lane arms (full T_base_build + T_select + T_extra_build + T_walk).
    let paid_arms: &[&str] = &[
        "paid_ctrl_u32_4l",
        "paid_prod_segmented",
        "paid_slab_u16_dp_4l",
        "paid_slab_u16_eq64k_4l",
        "paid_hot64_opt_4l",
        "paid_hot64_mid_4l",
        "paid_hot64_low_4l",
        "paid_hot32_opt_4l",
        "paid_hot32_low_4l",
        "paid_hot128_opt_4l",
        "paid_hot128_low_4l",
        "paid_full_lf2_4l",
    ];

    for (cname, blocks) in corpora {
        let nb = blocks.len();
        let nbf = nb as f64;
        let prebuilt = prepare_prebuilt_blocks(blocks);

        // Compute locality stats & exact memory footprints per arm.
        let mean_n = blocks.iter().map(|b| b.ll.len()).sum::<usize>() as f64 / nbf;
        let in_slab_dp = prebuilt
            .iter()
            .map(|p| 1.0 - (p.slab_dp.escape_count as f64 / p.slab_dp.n.max(1) as f64))
            .sum::<f64>()
            / nbf;
        let in_slab_eq = prebuilt
            .iter()
            .map(|p| 1.0 - (p.slab_eq.escape_count as f64 / p.slab_eq.n.max(1) as f64))
            .sum::<f64>()
            / nbf;
        let p64_opt = prebuilt.iter().map(|p| p.p_stay_64_opt).sum::<f64>() / nbf;
        let p64_mid = prebuilt.iter().map(|p| p.p_stay_64_mid).sum::<f64>() / nbf;
        let p64_low = prebuilt.iter().map(|p| p.p_stay_64_low).sum::<f64>() / nbf;
        let p32_opt = prebuilt.iter().map(|p| p.p_stay_32_opt).sum::<f64>() / nbf;
        let p32_low = prebuilt.iter().map(|p| p.p_stay_32_low).sum::<f64>() / nbf;
        let p128_opt = prebuilt.iter().map(|p| p.p_stay_128_opt).sum::<f64>() / nbf;
        let p128_low = prebuilt.iter().map(|p| p.p_stay_128_low).sum::<f64>() / nbf;

        let arm_locality = |name: &str| -> f64 {
            match name {
                n if n.contains("slab_u16_dp") => in_slab_dp,
                n if n.contains("slab_u16_eq64k") => in_slab_eq,
                n if n.contains("hot64_opt") => p64_opt,
                n if n.contains("hot64_mid") => p64_mid,
                n if n.contains("hot64_low") => p64_low,
                n if n.contains("hot32_opt") => p32_opt,
                n if n.contains("hot32_low") => p32_low,
                n if n.contains("hot128_opt") => p128_opt,
                n if n.contains("hot128_low") => p128_low,
                n if n.contains("full_lf2") => 1.0,
                _ => 0.0,
            }
        };

        let arm_peak_kib = |name: &str| -> f64 {
            let base_t = mean_n * 4.0;
            let seg_s = mean_n * 1.05; // segment buffers + output
            let bytes = match name {
                n if n.contains("ctrl_u32_1l") => base_t + mean_n,
                n if n.contains("ctrl_u32_4l") || n.contains("prod_segmented") => base_t + seg_s,
                n if n.contains("slab_u16_dp") => {
                    prebuilt
                        .iter()
                        .map(|p| p.slab_dp.table_bytes_with_t_cold())
                        .sum::<usize>() as f64
                        / nbf
                        + seg_s
                }
                n if n.contains("slab_u16_eq64k") => {
                    prebuilt
                        .iter()
                        .map(|p| p.slab_eq.table_bytes_with_t_cold())
                        .sum::<usize>() as f64
                        / nbf
                        + seg_s
                }
                n if n.contains("hot32_") => base_t + 32_768.0 * 8.0 + seg_s,
                n if n.contains("hot64_") => base_t + 65_536.0 * 8.0 + seg_s,
                n if n.contains("hot128_") => base_t + 131_072.0 * 8.0 + seg_s,
                n if n.contains("full_lf2") => base_t + mean_n * 8.0 + seg_s,
                _ => base_t + seg_s,
            };
            bytes / 1024.0
        };

        // Measure stage breakdown (median of 5 passes, thread CPU ms): base_build, select, extra_build.
        let mut t_base_build = Vec::new();
        let mut t_sel_slab_dp = Vec::new();
        let mut t_sel_hot = Vec::new();
        let mut t_ext_slab_dp = Vec::new();
        let mut t_ext_slab_eq = Vec::new();
        let mut t_ext_hot64_opt = Vec::new();
        let mut t_ext_hot64_mid = Vec::new();
        let mut t_ext_hot64_low = Vec::new();
        let mut t_ext_hot32_opt = Vec::new();
        let mut t_ext_hot128_opt = Vec::new();
        let mut t_ext_full_lf2 = Vec::new();

        if do_breakdown {
            for _ in 0..5 {
                let t0 = Timer::start();
                for blk in blocks {
                    build_lf_table(&blk.ll, &blk.counts, &mut scratch_tt);
                    black_box(scratch_tt.len());
                }
                t_base_build.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for blk in blocks {
                    let c = select_slab_u16_dp_cuts(&blk.runs, &blk.counts, blk.ll.len());
                    black_box(c.len());
                }
                t_sel_slab_dp.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for blk in blocks {
                    let w = select_hotcore_window(&blk.runs, &blk.counts, 65_536, true);
                    black_box(w);
                }
                t_sel_hot.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for pb in &prebuilt {
                    let s = SlabU16Table::build_from_lf(&pb.tt, pb.slab_dp.cuts.clone());
                    black_box(s.escape_count);
                }
                t_ext_slab_dp.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for pb in &prebuilt {
                    let s = SlabU16Table::build_from_lf(&pb.tt, pb.slab_eq.cuts.clone());
                    black_box(s.escape_count);
                }
                t_ext_slab_eq.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for pb in &prebuilt {
                    HotCoreLf2Table::build_4l(
                        &pb.tt,
                        pb.hot64_opt_4l.start,
                        pb.hot64_opt_4l.end,
                        &pb.stop_bits,
                        &mut scratch_hot,
                    );
                    black_box(scratch_hot.len());
                }
                t_ext_hot64_opt.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for pb in &prebuilt {
                    HotCoreLf2Table::build_4l(
                        &pb.tt,
                        pb.hot64_mid_4l.start,
                        pb.hot64_mid_4l.end,
                        &pb.stop_bits,
                        &mut scratch_hot,
                    );
                    black_box(scratch_hot.len());
                }
                t_ext_hot64_mid.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for pb in &prebuilt {
                    HotCoreLf2Table::build_4l(
                        &pb.tt,
                        pb.hot64_low_4l.start,
                        pb.hot64_low_4l.end,
                        &pb.stop_bits,
                        &mut scratch_hot,
                    );
                    black_box(scratch_hot.len());
                }
                t_ext_hot64_low.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for pb in &prebuilt {
                    HotCoreLf2Table::build_4l(
                        &pb.tt,
                        pb.hot32_opt_4l.start,
                        pb.hot32_opt_4l.end,
                        &pb.stop_bits,
                        &mut scratch_hot,
                    );
                    black_box(scratch_hot.len());
                }
                t_ext_hot32_opt.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for pb in &prebuilt {
                    HotCoreLf2Table::build_4l(
                        &pb.tt,
                        pb.hot128_opt_4l.start,
                        pb.hot128_opt_4l.end,
                        &pb.stop_bits,
                        &mut scratch_hot,
                    );
                    black_box(scratch_hot.len());
                }
                t_ext_hot128_opt.push(t0.elapsed_ms().0);

                let t0 = Timer::start();
                for pb in &prebuilt {
                    HotCoreLf2Table::build_4l(
                        &pb.tt,
                        0,
                        pb.tt.len(),
                        &pb.stop_bits,
                        &mut scratch_hot,
                    );
                    black_box(scratch_hot.len());
                }
                t_ext_full_lf2.push(t0.elapsed_ms().0);
            }
        }

        let med5 = |v: &mut Vec<f64>| -> f64 {
            if v.is_empty() {
                return 0.0;
            }
            v.sort_by(|a, b| a.total_cmp(b));
            v[v.len() / 2]
        };
        let mb_base = med5(&mut t_base_build);
        let ms_slab = med5(&mut t_sel_slab_dp);
        let ms_hot = med5(&mut t_sel_hot);
        let me_slab_dp = med5(&mut t_ext_slab_dp);
        let me_slab_eq = med5(&mut t_ext_slab_eq);
        let me_hot64_opt = med5(&mut t_ext_hot64_opt);
        let me_hot64_mid = med5(&mut t_ext_hot64_mid);
        let me_hot64_low = med5(&mut t_ext_hot64_low);
        let me_hot32_opt = med5(&mut t_ext_hot32_opt);
        let me_hot128_opt = med5(&mut t_ext_hot128_opt);
        let me_full = med5(&mut t_ext_full_lf2);

        let mut walk_warm_meds: std::collections::BTreeMap<String, f64> = Default::default();
        let mut walk_cold_meds: std::collections::BTreeMap<String, f64> = Default::default();
        let mut paid_warm_meds: std::collections::BTreeMap<String, f64> = Default::default();
        let mut paid_cold_meds: std::collections::BTreeMap<String, f64> = Default::default();

        // Run prebuilt walk benchmarks (WARM and L3-COLD), n = Q3_REPEATS rotated.
        for &cache in &["warm", "cold"] {
            if (cache == "warm" && !do_walk_warm) || (cache == "cold" && !do_walk_cold) {
                continue;
            }
            let mut times: Vec<Vec<f64>> = vec![vec![0.0; Q3_REPEATS]; walk_arms.len()];
            #[allow(clippy::needless_range_loop)]
            for rep in 0..Q3_REPEATS {
                for step in 0..walk_arms.len() {
                    let ai = (step + rep) % walk_arms.len();
                    let (aname, _) = walk_arms[ai];
                    if cache == "cold" {
                        flush_l3(&mut flush_buf);
                    }
                    let t0 = Timer::start();
                    for (blk, pb) in blocks.iter().zip(prebuilt.iter()) {
                        match aname {
                            "ctrl_u32_1l" => walk_ctrl_u32_1l(&pb.tt, blk.orig_ptr, &mut out),
                            "slab_u16_dp_1l" => walk_slab_u16_1l(
                                &pb.slab_dp,
                                &blk.ll,
                                &pb.tt,
                                blk.orig_ptr,
                                &mut out,
                            ),
                            "slab_u16_eq64k_1l" => walk_slab_u16_1l(
                                &pb.slab_eq,
                                &blk.ll,
                                &pb.tt,
                                blk.orig_ptr,
                                &mut out,
                            ),
                            "hot64_opt_1l" => walk_hotcore_lf2_1l(
                                &pb.tt,
                                &pb.hot64_opt_1l,
                                blk.orig_ptr,
                                &mut out,
                            ),
                            "hot64_mid_1l" => walk_hotcore_lf2_1l(
                                &pb.tt,
                                &pb.hot64_mid_1l,
                                blk.orig_ptr,
                                &mut out,
                            ),
                            "hot64_low_1l" => walk_hotcore_lf2_1l(
                                &pb.tt,
                                &pb.hot64_low_1l,
                                blk.orig_ptr,
                                &mut out,
                            ),
                            "ctrl_u32_4l" => {
                                walk_ctrl_u32_4l(&pb.tt, blk.orig_ptr, &mut plan, &mut out)
                            }
                            "slab_u16_dp_4l" => walk_slab_u16_4l(
                                &pb.slab_dp,
                                &blk.ll,
                                &pb.tt,
                                blk.orig_ptr,
                                &mut plan,
                                &mut out,
                            ),
                            "slab_u16_eq64k_4l" => walk_slab_u16_4l(
                                &pb.slab_eq,
                                &blk.ll,
                                &pb.tt,
                                blk.orig_ptr,
                                &mut plan,
                                &mut out,
                            ),
                            "hot64_opt_4l" => {
                                load_prepared_plan(pb, &mut plan);
                                walk_hotcore_lf2_4l_prepared(
                                    &pb.tt,
                                    &pb.hot64_opt_4l,
                                    blk.orig_ptr,
                                    pb.num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "hot64_mid_4l" => {
                                load_prepared_plan(pb, &mut plan);
                                walk_hotcore_lf2_4l_prepared(
                                    &pb.tt,
                                    &pb.hot64_mid_4l,
                                    blk.orig_ptr,
                                    pb.num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "hot64_low_4l" => {
                                load_prepared_plan(pb, &mut plan);
                                walk_hotcore_lf2_4l_prepared(
                                    &pb.tt,
                                    &pb.hot64_low_4l,
                                    blk.orig_ptr,
                                    pb.num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "hot32_opt_4l" => {
                                load_prepared_plan(pb, &mut plan);
                                walk_hotcore_lf2_4l_prepared(
                                    &pb.tt,
                                    &pb.hot32_opt_4l,
                                    blk.orig_ptr,
                                    pb.num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "hot32_low_4l" => {
                                load_prepared_plan(pb, &mut plan);
                                walk_hotcore_lf2_4l_prepared(
                                    &pb.tt,
                                    &pb.hot32_low_4l,
                                    blk.orig_ptr,
                                    pb.num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "hot128_opt_4l" => {
                                load_prepared_plan(pb, &mut plan);
                                walk_hotcore_lf2_4l_prepared(
                                    &pb.tt,
                                    &pb.hot128_opt_4l,
                                    blk.orig_ptr,
                                    pb.num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "hot128_low_4l" => {
                                load_prepared_plan(pb, &mut plan);
                                walk_hotcore_lf2_4l_prepared(
                                    &pb.tt,
                                    &pb.hot128_low_4l,
                                    blk.orig_ptr,
                                    pb.num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "full_lf2_4l" => {
                                load_prepared_plan(pb, &mut plan);
                                walk_full_lf2_4l_prepared(
                                    &pb.tt,
                                    &pb.full_lf2_4l.entries,
                                    blk.orig_ptr,
                                    pb.num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            _ => unreachable!(),
                        }
                        black_box(out.len());
                    }
                    let (cpu_ms, wall_ms) = t0.elapsed_ms();
                    times[ai][rep] = cpu_ms;
                    writeln!(
                        repeats_tsv,
                        "{build_tag}\t{cname}\t{cache}\twalk\t{aname}\t{rep}\t{cpu_ms:.4}\t{wall_ms:.4}"
                    )
                    .unwrap();
                }
            }

            let idx_1l = walk_arms
                .iter()
                .position(|&(n, _)| n == "ctrl_u32_1l")
                .unwrap();
            let idx_4l = walk_arms
                .iter()
                .position(|&(n, _)| n == "ctrl_u32_4l")
                .unwrap();
            for (ai, &(aname, lane_tag)) in walk_arms.iter().enumerate() {
                let ctrl_idx = if lane_tag == "1l" { idx_1l } else { idx_4l };
                let (rmed, rlo, rhi, wins, amed) = stats_ratio(&times[ai], &times[ctrl_idx]);
                let (_, _, _, _, cmed) = stats_ratio(&times[ctrl_idx], &times[ctrl_idx]);
                let loc = arm_locality(aname);
                let pkib = arm_peak_kib(aname);
                writeln!(
                    summary_tsv,
                    "{build_tag}\t{cname}\t{nb}\t{cache}\twalk\t{aname}\t{amed:.3}\t{cmed:.3}\t{rmed:.4}\t{rlo:.4}\t{rhi:.4}\t{wins}\t{loc:.4}\t{pkib:.1}"
                )
                .unwrap();
                if cache == "warm" {
                    walk_warm_meds.insert(aname.to_string(), amed);
                } else {
                    walk_cold_meds.insert(aname.to_string(), amed);
                }
            }

            // Direct causal paired comparisons (opt vs low, slab_dp vs slab_eq64k).
            let causal_pairs = [
                ("hot64_opt_1l_vs_low", "hot64_opt_1l", "hot64_low_1l"),
                ("hot64_opt_4l_vs_low", "hot64_opt_4l", "hot64_low_4l"),
                ("hot32_opt_4l_vs_low", "hot32_opt_4l", "hot32_low_4l"),
                ("hot128_opt_4l_vs_low", "hot128_opt_4l", "hot128_low_4l"),
                ("slab_dp_1l_vs_eq64k", "slab_u16_dp_1l", "slab_u16_eq64k_1l"),
                ("slab_dp_4l_vs_eq64k", "slab_u16_dp_4l", "slab_u16_eq64k_4l"),
            ];
            for (pname, a_name, b_name) in causal_pairs {
                let ia = walk_arms.iter().position(|&(n, _)| n == a_name).unwrap();
                let ib = walk_arms.iter().position(|&(n, _)| n == b_name).unwrap();
                let (rmed, rlo, rhi, wins, amed) = stats_ratio(&times[ia], &times[ib]);
                let (_, _, _, _, bmed) = stats_ratio(&times[ib], &times[ib]);
                writeln!(
                    summary_tsv,
                    "{build_tag}\t{cname}\t{nb}\t{cache}\tcausal_walk\t{pname}\t{amed:.3}\t{bmed:.3}\t{rmed:.4}\t{rlo:.4}\t{rhi:.4}\t{wins}\t{:.4}\t{:.1}",
                    arm_locality(a_name) - arm_locality(b_name),
                    arm_peak_kib(a_name)
                )
                .unwrap();
            }
        }

        // Run fully paid 4-lane benchmarks (WARM and L3-COLD), n = Q3_REPEATS rotated.
        for &cache in &["warm", "cold"] {
            if (cache == "warm" && !do_paid_warm) || (cache == "cold" && !do_paid_cold) {
                continue;
            }
            let mut times: Vec<Vec<f64>> = vec![vec![0.0; Q3_REPEATS]; paid_arms.len()];
            #[allow(clippy::needless_range_loop)]
            for rep in 0..Q3_REPEATS {
                for step in 0..paid_arms.len() {
                    let ai = (step + rep) % paid_arms.len();
                    let aname = paid_arms[ai];
                    if cache == "cold" {
                        flush_l3(&mut flush_buf);
                    }
                    let t0 = Timer::start();
                    for blk in blocks {
                        let n = blk.ll.len();
                        match aname {
                            "paid_ctrl_u32_4l" => {
                                build_lf_table(&blk.ll, &blk.counts, &mut scratch_tt);
                                walk_ctrl_u32_4l(&scratch_tt, blk.orig_ptr, &mut plan, &mut out);
                            }
                            "paid_prod_segmented" => {
                                seg_prod.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                            }
                            "paid_slab_u16_dp_4l" => {
                                build_lf_table(&blk.ll, &blk.counts, &mut scratch_tt);
                                let cuts = select_slab_u16_dp_cuts(&blk.runs, &blk.counts, n);
                                let slab = SlabU16Table::build_from_lf(&scratch_tt, cuts);
                                walk_slab_u16_4l(
                                    &slab,
                                    &blk.ll,
                                    &scratch_tt,
                                    blk.orig_ptr,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "paid_slab_u16_eq64k_4l" => {
                                build_lf_table(&blk.ll, &blk.counts, &mut scratch_tt);
                                let cuts = fixed_width_cuts(n, SLAB_U16_MAX_WIDTH);
                                let slab = SlabU16Table::build_from_lf(&scratch_tt, cuts);
                                walk_slab_u16_4l(
                                    &slab,
                                    &blk.ll,
                                    &scratch_tt,
                                    blk.orig_ptr,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            "paid_hot64_opt_4l" | "paid_hot64_low_4l" | "paid_hot64_mid_4l"
                            | "paid_hot32_opt_4l" | "paid_hot32_low_4l" | "paid_hot128_opt_4l"
                            | "paid_hot128_low_4l" => {
                                build_lf_table(&blk.ll, &blk.counts, &mut scratch_tt);
                                let (w_t, mode) = match aname {
                                    "paid_hot64_opt_4l" => (65_536u32, 1),
                                    "paid_hot64_low_4l" => (65_536u32, 0),
                                    "paid_hot64_mid_4l" => (65_536u32, 2),
                                    "paid_hot32_opt_4l" => (32_768u32, 1),
                                    "paid_hot32_low_4l" => (32_768u32, 0),
                                    "paid_hot128_opt_4l" => (131_072u32, 1),
                                    "paid_hot128_low_4l" => (131_072u32, 0),
                                    _ => unreachable!(),
                                };
                                let (st, en) = if mode == 2 {
                                    let we = (w_t as usize).min(n);
                                    let s = (n / 2).saturating_sub(we / 2).min(n - we);
                                    (s, s + we)
                                } else {
                                    select_hotcore_window(&blk.runs, &blk.counts, w_t, mode == 1)
                                };
                                let num_segs = plan.prepare(n, blk.orig_ptr);
                                HotCoreLf2Table::build_4l(
                                    &scratch_tt,
                                    st,
                                    en,
                                    &plan.stop_bits,
                                    &mut scratch_hot,
                                );
                                let hot = HotCoreLf2Table {
                                    start: st,
                                    end: en,
                                    entries: std::mem::take(&mut scratch_hot),
                                };
                                walk_hotcore_lf2_4l_prepared(
                                    &scratch_tt,
                                    &hot,
                                    blk.orig_ptr,
                                    num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                                scratch_hot = hot.entries;
                            }
                            "paid_full_lf2_4l" => {
                                build_lf_table(&blk.ll, &blk.counts, &mut scratch_tt);
                                let num_segs = plan.prepare(n, blk.orig_ptr);
                                HotCoreLf2Table::build_4l(
                                    &scratch_tt,
                                    0,
                                    n,
                                    &plan.stop_bits,
                                    &mut scratch_hot,
                                );
                                walk_full_lf2_4l_prepared(
                                    &scratch_tt,
                                    &scratch_hot,
                                    blk.orig_ptr,
                                    num_segs,
                                    &mut plan,
                                    &mut out,
                                );
                            }
                            _ => unreachable!(),
                        }
                        black_box(out.len());
                    }
                    let (cpu_ms, wall_ms) = t0.elapsed_ms();
                    times[ai][rep] = cpu_ms;
                    writeln!(
                        repeats_tsv,
                        "{build_tag}\t{cname}\t{cache}\tpaid\t{aname}\t{rep}\t{cpu_ms:.4}\t{wall_ms:.4}"
                    )
                    .unwrap();
                }
            }

            let idx_ctrl = 0usize; // paid_ctrl_u32_4l
            for (ai, &aname) in paid_arms.iter().enumerate() {
                let (rmed, rlo, rhi, wins, amed) = stats_ratio(&times[ai], &times[idx_ctrl]);
                let (_, _, _, _, cmed) = stats_ratio(&times[idx_ctrl], &times[idx_ctrl]);
                let loc = arm_locality(aname);
                let pkib = arm_peak_kib(aname);
                writeln!(
                    summary_tsv,
                    "{build_tag}\t{cname}\t{nb}\t{cache}\tpaid\t{aname}\t{amed:.3}\t{cmed:.3}\t{rmed:.4}\t{rlo:.4}\t{rhi:.4}\t{wins}\t{loc:.4}\t{pkib:.1}"
                )
                .unwrap();
                if cache == "warm" {
                    paid_warm_meds.insert(aname.to_string(), amed);
                } else {
                    paid_cold_meds.insert(aname.to_string(), amed);
                }
            }

            let causal_paid = [
                (
                    "paid_hot64_opt_vs_low",
                    "paid_hot64_opt_4l",
                    "paid_hot64_low_4l",
                ),
                (
                    "paid_hot32_opt_vs_low",
                    "paid_hot32_opt_4l",
                    "paid_hot32_low_4l",
                ),
                (
                    "paid_hot128_opt_vs_low",
                    "paid_hot128_opt_4l",
                    "paid_hot128_low_4l",
                ),
                (
                    "paid_slab_dp_vs_eq64k",
                    "paid_slab_u16_dp_4l",
                    "paid_slab_u16_eq64k_4l",
                ),
            ];
            for (pname, a_name, b_name) in causal_paid {
                let ia = paid_arms.iter().position(|&n| n == a_name).unwrap();
                let ib = paid_arms.iter().position(|&n| n == b_name).unwrap();
                let (rmed, rlo, rhi, wins, amed) = stats_ratio(&times[ia], &times[ib]);
                let (_, _, _, _, bmed) = stats_ratio(&times[ib], &times[ib]);
                writeln!(
                    summary_tsv,
                    "{build_tag}\t{cname}\t{nb}\t{cache}\tcausal_paid\t{pname}\t{amed:.3}\t{bmed:.3}\t{rmed:.4}\t{rlo:.4}\t{rhi:.4}\t{wins}\t{:.4}\t{:.1}",
                    arm_locality(a_name) - arm_locality(b_name),
                    arm_peak_kib(a_name)
                )
                .unwrap();
            }
        }

        // Write clean construction-consumption-memory frontier table for this corpus.
        let frows = [
            ("ctrl_u32_4l", "paid_ctrl_u32_4l", 0.0, 0.0),
            ("slab_u16_dp_4l", "paid_slab_u16_dp_4l", ms_slab, me_slab_dp),
            (
                "slab_u16_eq64k_4l",
                "paid_slab_u16_eq64k_4l",
                0.0,
                me_slab_eq,
            ),
            ("hot32_opt_4l", "paid_hot32_opt_4l", ms_hot, me_hot32_opt),
            ("hot64_opt_4l", "paid_hot64_opt_4l", ms_hot, me_hot64_opt),
            ("hot64_mid_4l", "paid_hot64_mid_4l", 0.0, me_hot64_mid),
            ("hot64_low_4l", "paid_hot64_low_4l", ms_hot, me_hot64_low),
            ("hot128_opt_4l", "paid_hot128_opt_4l", ms_hot, me_hot128_opt),
            ("full_lf2_4l", "paid_full_lf2_4l", 0.0, me_full),
        ];
        for (wk, pk, sel_ms, ext_ms) in frows {
            let ww = *walk_warm_meds.get(wk).unwrap_or(&0.0);
            let wc = *walk_cold_meds.get(wk).unwrap_or(&0.0);
            let pw = *paid_warm_meds.get(pk).unwrap_or(&0.0);
            let pc = *paid_cold_meds.get(pk).unwrap_or(&0.0);
            writeln!(
                frontier_tsv,
                "{build_tag}\t{cname}\t{nb}\t{wk}\t{:.4}\t{mb_base:.3}\t{sel_ms:.3}\t{ext_ms:.3}\t{ww:.3}\t{wc:.3}\t{pw:.3}\t{pc:.3}\t{:.1}",
                arm_locality(wk),
                arm_peak_kib(wk)
            )
            .unwrap();
        }
        println!(
            "Q3 {build_tag} ({q3_part}) {cname:9}: p_stay64 opt={p64_opt:.3} mid={p64_mid:.3} low={p64_low:.3} | slab_in dp={in_slab_dp:.3} eq64k={in_slab_eq:.3}"
        );
    }

    let suffix = if q3_part == "all" {
        String::new()
    } else {
        format!("_{q3_part}")
    };
    std::fs::write(
        data_dir.join(format!("q3_{build_tag}{suffix}_summary.tsv")),
        summary_tsv,
    )
    .unwrap();
    std::fs::write(
        data_dir.join(format!("q3_{build_tag}{suffix}_repeats.tsv")),
        repeats_tsv,
    )
    .unwrap();
    std::fs::write(
        data_dir.join(format!("q3_{build_tag}{suffix}_frontier.tsv")),
        frontier_tsv,
    )
    .unwrap();
}

fn run_theorem6(corpora: &[(&'static str, Vec<RealBlock>)], data_dir: &Path) {
    println!("=== STAGE THEOREM 6: Exact Selective LF^2 Shortcut Utilization Law ===");
    // 1. Exhaustive verification over all single-cycle permutations for n = 2..=7 and all windows.
    let mut single_cycles = 0usize;
    let mut window_checks = 0usize;
    for n in 2..=7usize {
        let mut p: Vec<u32> = (0..n as u32).collect();
        loop {
            // Check single cycle.
            let mut cur = 0usize;
            let mut steps = 0usize;
            loop {
                cur = p[cur] as usize;
                steps += 1;
                if cur == 0 || steps > n {
                    break;
                }
            }
            if steps == n && cur == 0 {
                single_cycles += 1;
                for start in 0..n {
                    for end in (start + 1)..=n {
                        let u = measure_lf2_utilization(&p, 0, start, end);
                        let diff = u.executed_jumps.abs_diff(u.formula_jumps);
                        assert!(
                            diff <= 1,
                            "Theorem 6 formula diff > 1: n={n} p={p:?} [{start},{end}) {u:?}"
                        );
                        assert!(
                            u.executed_jumps <= u.upper_bound_jumps + 1,
                            "Theorem 6 upper bound violated: n={n} p={p:?} [{start},{end}) {u:?}"
                        );
                        // When E(H) == 0 and last visited row is not in H, utilization == W exactly.
                        if u.internal_edges == 0 && !(u.width == n) {
                            assert!(
                                u.executed_jumps + 1 >= u.width,
                                "Independent-set optimality violated: {u:?}"
                            );
                        }
                        window_checks += 1;
                    }
                }
            }
            if !next_permutation(&mut p) {
                break;
            }
        }
    }
    assert_eq!(single_cycles, 873);
    println!(
        "PASS Theorem 6 exhaustive: {single_cycles} single-cycle bijections (n=2..=7), {window_checks} window checks, 0 failures"
    );

    // 2. All 150 real BWT blocks: exact executed jumps J(H) vs formula (W + O(H))/2 for opt/mid/low.
    let mut tsv = String::new();
    writeln!(
        tsv,
        "corpus\tblocks\twidth\tarm\tmean_p_stay\tmean_util_pct\tmean_wasted_pct\tmean_formula_pct\tmean_upper_pct\tmax_formula_diff\tmean_orbit_runs\tmean_odd_runs"
    )
    .unwrap();

    for (cname, blocks) in corpora {
        let nb = blocks.len();
        let nbf = nb as f64;
        for &w_target in &[32_768u32, 65_536, 131_072] {
            for &arm in &["opt", "mid", "low"] {
                let mut p_stay_sum = 0.0f64;
                let mut util_sum = 0.0f64;
                let mut wasted_sum = 0.0f64;
                let mut form_sum = 0.0f64;
                let mut upper_sum = 0.0f64;
                let mut runs_sum = 0.0f64;
                let mut odd_sum = 0.0f64;
                let mut max_diff = 0usize;

                for blk in blocks {
                    let n = blk.ll.len();
                    let w_eff = (w_target as usize).min(n);
                    let mut lf_next = vec![0u32; n];
                    for (x, &y) in blk.fl.iter().enumerate() {
                        lf_next[y as usize] = x as u32;
                    }
                    let (st, en) = match arm {
                        "opt" => select_hotcore_window(&blk.runs, &blk.counts, w_target, true),
                        "low" => select_hotcore_window(&blk.runs, &blk.counts, w_target, false),
                        "mid" => {
                            let s = (n / 2).saturating_sub(w_eff / 2).min(n - w_eff);
                            (s, s + w_eff)
                        }
                        _ => unreachable!(),
                    };
                    let u = measure_lf2_utilization(&lf_next, blk.orig_ptr, st, en);
                    let diff = u.executed_jumps.abs_diff(u.formula_jumps);
                    assert!(
                        diff <= 1,
                        "Theorem 6 real-block diff > 1 on {cname} arm={arm} w={w_target}: {u:?}"
                    );
                    max_diff = max_diff.max(diff);
                    let wf = u.width.max(1) as f64;
                    p_stay_sum += u.internal_edges as f64 / wf;
                    util_sum += 100.0 * u.executed_jumps as f64 / wf;
                    wasted_sum += 100.0 * u.wasted_entries as f64 / wf;
                    form_sum += 100.0 * u.formula_jumps as f64 / wf;
                    upper_sum += 100.0 * u.upper_bound_jumps as f64 / wf;
                    runs_sum += u.orbit_runs as f64;
                    odd_sum += u.odd_orbit_runs as f64;
                }
                writeln!(
                    tsv,
                    "{cname}\t{nb}\t{w_target}\t{arm}\t{:.4}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{max_diff}\t{:.1}\t{:.1}",
                    p_stay_sum / nbf,
                    util_sum / nbf,
                    wasted_sum / nbf,
                    form_sum / nbf,
                    upper_sum / nbf,
                    runs_sum / nbf,
                    odd_sum / nbf
                )
                .unwrap();
                println!(
                    "Thm6 {cname:9} W={w_target:6} {arm:3}: p_stay={:.3} util={:5.2}% wasted={:5.2}% formula={:5.2}% upper={:5.2}% max_diff={max_diff}",
                    p_stay_sum / nbf,
                    util_sum / nbf,
                    wasted_sum / nbf,
                    form_sum / nbf,
                    upper_sum / nbf
                );
            }
        }
    }
    std::fs::write(data_dir.join("theorem6_jump_law.tsv"), tsv).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut stage = "all".to_string();
    let mut corpus_dir = PathBuf::from("/tmp/coarse-nm-corpora-dd16d2-9");
    let mut data_dir = PathBuf::from("data");
    let mut build_tag = "base".to_string();
    let mut corpus_filter: Option<String> = None;
    let mut q3_part = "all".to_string();
    let mut wikidata_panel = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--stage" => {
                i += 1;
                stage = args[i].clone();
            }
            "--corpus-dir" => {
                i += 1;
                corpus_dir = PathBuf::from(&args[i]);
            }
            "--data-dir" => {
                i += 1;
                data_dir = PathBuf::from(&args[i]);
            }
            "--build" => {
                i += 1;
                build_tag = args[i].clone();
            }
            "--corpus" => {
                i += 1;
                corpus_filter = Some(args[i].clone());
            }
            "--q3-part" => {
                i += 1;
                q3_part = args[i].clone();
            }
            "--wikidata-panel" => {
                wikidata_panel = true;
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    std::fs::create_dir_all(&data_dir).unwrap();
    let mut corpora = load_all_corpora(&corpus_dir, corpus_filter.as_deref());
    if wikidata_panel {
        for (name, blocks) in &mut corpora {
            if *name == "wikidata" {
                let idxs = oracle_panel_indices("wikidata", blocks.len());
                let mut picked = Vec::with_capacity(idxs.len());
                let mut old = std::mem::take(blocks);
                for &idx in idxs.iter().rev() {
                    picked.push(old.swap_remove(idx));
                }
                picked.reverse();
                *blocks = picked;
            }
        }
    }
    let total_blocks: usize = corpora.iter().map(|(_, b)| b.len()).sum();
    println!(
        "Loaded {total_blocks} real BWT blocks from {}",
        corpus_dir.display()
    );

    match stage.as_str() {
        "verify" => run_verify(&corpora),
        "theorem6" => run_theorem6(&corpora, &data_dir),
        "q1" => run_q1(&corpora, &data_dir),
        "q2" => run_q2(&corpora, &data_dir),
        "q3" => run_q3(&corpora, &build_tag, &q3_part, &data_dir),
        "all" => {
            run_verify(&corpora);
            run_theorem6(&corpora, &data_dir);
            run_q1(&corpora, &data_dir);
            run_q2(&corpora, &data_dir);
            run_q3(&corpora, &build_tag, &q3_part, &data_dir);
        }
        other => panic!("unknown stage: {other}"),
    }
}
