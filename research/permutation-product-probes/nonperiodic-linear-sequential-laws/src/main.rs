#![forbid(unsafe_code)]
//! CLI runner for `permutation-product-discovery--nonperiodic-linear-sequential-laws`:
//! - `stage0`: Verify Section 5 Theorem, positive controls, unit checks, and benchmark Section 6
//!   LFSR observability-matrix kernel against `mibz2::bwt::OpenCells` & `bwt::walk`.
//! - `screen <wikidata.bz2> [flags]`: Screen `--split train|heldout|all|nonadmitted` and/or
//!   `--guards` with all frozen Class A/B/C1/C2 models and full linear-complexity profiles.

use mibz2::bwt::{ForcedOpenCells, InverseBwt, OpenCells};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use nonperiodic_linear_sequential_laws::algebra::{
    bm_f2, check_mod256_diff, classify_window, eval_class_a, eval_class_c2_sparse_exception, Gf256,
    PeriodicityClass,
};
use nonperiodic_linear_sequential_laws::lfsr_witness::{
    verify_detector_positive_controls, verify_theorem_5, LfsrBatchEmitter16, LfsrColumnSpec,
};
use nonperiodic_linear_sequential_laws::open_oracle::{partition_edge_windows, trace_open_walk};
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;

/// Read Linux thread CPU time in nanoseconds from `/proc/thread-self/schedstat` field 0.
fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

#[derive(Clone, Copy)]
struct Rng(u64);

impl Rng {
    #[inline(always)]
    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 ^ (self.0 >> 31)
    }
}

/// Forward BWT of a text (for deterministic guard corpora).
fn forward_bwt(text: &[u8]) -> (Vec<u8>, u32) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    // Suffix-doubling / direct comparison for synthetic guards (n <= 40,000 -> O(n log n) via doubling)
    let mut rank: Vec<u32> = text.iter().map(|&b| u32::from(b)).collect();
    let mut tmp = vec![0u32; n];
    let mut k = 1usize;
    while k < n {
        let key = |i: usize| -> (u32, u32) { (rank[i], rank[(i + k) % n]) };
        rots.sort_unstable_by_key(|&i| key(i));
        tmp[rots[0]] = 0;
        let mut classes = 0u32;
        for w in rots.windows(2) {
            if key(w[0]) != key(w[1]) {
                classes += 1;
            }
            tmp[w[1]] = classes;
        }
        rank.copy_from_slice(&tmp);
        if classes as usize + 1 == n {
            break;
        }
        k <<= 1;
    }
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0u32;
    for (idx, &rot) in rots.iter().enumerate() {
        if rot == 0 {
            orig_ptr = idx as u32;
        }
        l.push(text[(rot + n - 1) % n]);
    }
    (l, orig_ptr)
}

fn encode_l_to_records_count(l: &[u8]) -> usize {
    let mut recs = 0usize;
    let mut i = 0usize;
    while i < l.len() {
        let c = l[i];
        let mut run = 0usize;
        while i < l.len() && l[i] == c && run < 127 {
            i += 1;
            run += 1;
        }
        recs += 1;
    }
    recs
}

struct BlockInput {
    name: String,
    l_col: Vec<u8>,
    orig_ptr: u32,
    admitted: bool,
    expected_bwt: Vec<u8>,
}

fn load_wikidata_blocks(path: &Path) -> Vec<BlockInput> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut prod_open = OpenCells::default();

    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut blk_idx = 0usize;
    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan block")
    {
        let mut r_buf = Runs::default();
        let n = runs::front(&blk, &mut r_buf, kernels).expect("runs::front");
        let n2 = mibz2::mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        assert_eq!(n, n2);
        let rec_len = encode_l_to_records_count(&l_buf);
        let admitted = rec_len * 64 >= n && rec_len * 100 < n * 21 && n <= 900_000;

        let mut expected_bwt = Vec::with_capacity(n + 64);
        assert!(
            prod_open.invert_runs(&r_buf, n, blk.orig_ptr, &mut expected_bwt, kernels),
            "prod OpenCells invert_runs failed"
        );
        let mut expected_final = Vec::with_capacity(n + 64);
        mibz2::rle::unrle(&expected_bwt, &mut expected_final, kernels).expect("unrle");
        let computed_crc = mibz2::crc::crc32(&expected_final, kernels);
        assert_eq!(computed_crc, blk.crc, "stored CRC mismatch on load");

        blocks.push(BlockInput {
            name: format!("wiki_{blk_idx:03}"),
            l_col: l_buf.clone(),
            orig_ptr: blk.orig_ptr,
            admitted,
            expected_bwt,
        });
        blk_idx += 1;
        syms = blk.syms;
    }
    blocks
}

fn build_guard_corpora() -> Vec<(&'static str, Vec<BlockInput>)> {
    let mut out = Vec::new();
    let mut rng = Rng(0x2026_1206_CAFE_BABEu64);

    // 1. guard_runs: 8 x 200,000 B high-run columns
    let mut runs_blocks = Vec::new();
    for b in 0..8usize {
        let n = 200_000usize;
        let mut l = Vec::with_capacity(n);
        let mut cur = b'a';
        while l.len() < n {
            let rlen = ((rng.next_u64() % 48) + 1) as usize;
            let take = rlen.min(n - l.len());
            l.extend(std::iter::repeat_n(cur, take));
            cur = b'a' + ((cur - b'a' + 1 + (rng.next_u64() % 25) as u8) % 26);
        }
        let orig_ptr = (rng.next_u64() % n as u64) as u32;
        let trace = trace_open_walk(&l, orig_ptr);
        runs_blocks.push(BlockInput {
            name: format!("guard_runs_{b}"),
            l_col: l,
            orig_ptr,
            admitted: true,
            expected_bwt: trace.out,
        });
    }
    out.push(("guard_runs", runs_blocks));

    // 2. guard_text: 8 x 40,000 B synthetic JSON/text-like BWT blocks
    let mut text_blocks = Vec::new();
    for b in 0..8usize {
        let mut text = Vec::with_capacity(40_000);
        let mut id = 1_000_000u64 + (b as u64) * 100_000;
        while text.len() < 40_000 {
            let line = format!(
                "{{\"id\":\"Q{}\",\"type\":\"item\",\"modified\":\"2026-10-{:02}T{:02}:{:02}:{:02}Z\",\"val\":{}}}\n",
                id,
                (rng.next_u64() % 28) + 1,
                rng.next_u64() % 24,
                rng.next_u64() % 60,
                rng.next_u64() % 60,
                rng.next_u64() % 999_999,
            );
            text.extend_from_slice(line.as_bytes());
            id += 1 + (rng.next_u64() % 7);
        }
        text.truncate(40_000);
        let (l, orig_ptr) = forward_bwt(&text);
        text_blocks.push(BlockInput {
            name: format!("guard_text_{b}"),
            l_col: l,
            orig_ptr,
            admitted: true,
            expected_bwt: text,
        });
    }
    out.push(("guard_text", text_blocks));

    // 3. guard_random: 8 x 100,000 B PRNG columns
    let mut rand_blocks = Vec::new();
    for b in 0..8usize {
        let n = 100_000usize;
        let mut l = Vec::with_capacity(n);
        for _ in 0..n {
            l.push((rng.next_u64() & 0xFF) as u8);
        }
        let orig_ptr = (rng.next_u64() % n as u64) as u32;
        let trace = trace_open_walk(&l, orig_ptr);
        rand_blocks.push(BlockInput {
            name: format!("guard_random_{b}"),
            l_col: l,
            orig_ptr,
            admitted: true,
            expected_bwt: trace.out,
        });
    }
    out.push(("guard_random", rand_blocks));

    out
}

#[derive(Default, Clone)]
struct RegimeStats {
    windows_total: u64,
    bytes_total: u64,
    edges_total: u64,

    // Breakdown by periodicity class across ALL windows
    p_absorbed: u64,
    p_periodic_short: u64,
    p_eventually_periodic: u64,
    p_multi_period: u64,
    p_nonperiodic: u64,

    // Algebraic survivors (verified exact on full window) broken down by periodicity class
    surv_absorbed_win: u64,
    surv_absorbed_edges: u64,
    surv_periodic_win: u64,
    surv_periodic_edges: u64,
    surv_ev_periodic_win: u64,
    surv_ev_periodic_edges: u64,
    surv_multi_period_win: u64,
    surv_multi_period_edges: u64,
    surv_nonperiodic_win: u64,
    surv_nonperiodic_bytes: u64,
    surv_nonperiodic_edges: u64,
    // Ho-Kalman d_min <= budget count among nonperiodic survivors
    surv_nonperiodic_hokalman_win: u64,
    surv_nonperiodic_hokalman_edges: u64,
}

impl RegimeStats {
    fn record(
        &mut self,
        win_bytes: usize,
        win_edges: usize,
        pclass: PeriodicityClass,
        survived: bool,
        hokalman_ok: bool,
    ) {
        self.windows_total += 1;
        self.bytes_total += win_bytes as u64;
        self.edges_total += win_edges as u64;
        match pclass {
            PeriodicityClass::AlreadyAbsorbedOpen => {
                self.p_absorbed += 1;
                if survived {
                    self.surv_absorbed_win += 1;
                    self.surv_absorbed_edges += win_edges as u64;
                }
            }
            PeriodicityClass::PeriodicShort { .. } => {
                self.p_periodic_short += 1;
                if survived {
                    self.surv_periodic_win += 1;
                    self.surv_periodic_edges += win_edges as u64;
                }
            }
            PeriodicityClass::EventuallyPeriodicShort { .. } => {
                self.p_eventually_periodic += 1;
                if survived {
                    self.surv_ev_periodic_win += 1;
                    self.surv_ev_periodic_edges += win_edges as u64;
                }
            }
            PeriodicityClass::MultiPeriodSuperposition { .. } => {
                self.p_multi_period += 1;
                if survived {
                    self.surv_multi_period_win += 1;
                    self.surv_multi_period_edges += win_edges as u64;
                }
            }
            PeriodicityClass::GenuinelyNonperiodic => {
                self.p_nonperiodic += 1;
                if survived {
                    self.surv_nonperiodic_win += 1;
                    self.surv_nonperiodic_bytes += win_bytes as u64;
                    self.surv_nonperiodic_edges += win_edges as u64;
                    if hokalman_ok {
                        self.surv_nonperiodic_hokalman_win += 1;
                        self.surv_nonperiodic_hokalman_edges += win_edges as u64;
                    }
                }
            }
        }
    }

    fn print_row(&self, label: &str, total_corpus_edges: u64) {
        let pct_np_edges = if total_corpus_edges > 0 {
            100.0 * (self.surv_nonperiodic_edges as f64) / (total_corpus_edges as f64)
        } else {
            0.0
        };
        let pct_false_per_edges = if total_corpus_edges > 0 {
            100.0
                * ((self.surv_periodic_edges
                    + self.surv_ev_periodic_edges
                    + self.surv_multi_period_edges
                    + self.surv_absorbed_edges) as f64)
                / (total_corpus_edges as f64)
        } else {
            0.0
        };
        println!(
            "{:<22} | win={:>7} edges={:>10} | false_pos(abs/per/evp/mul)={}/{}/{}/{} ({:.4}% E) | NONPER_SURV: win={:>5} edges={:>8} ({:.5}% E) HK_ok={:>5} ({:>8} E)",
            label,
            self.windows_total,
            self.edges_total,
            self.surv_absorbed_win,
            self.surv_periodic_win,
            self.surv_ev_periodic_win,
            self.surv_multi_period_win,
            pct_false_per_edges,
            self.surv_nonperiodic_win,
            self.surv_nonperiodic_edges,
            pct_np_edges,
            self.surv_nonperiodic_hokalman_win,
            self.surv_nonperiodic_hokalman_edges,
        );
    }
}

struct SurvivorSample {
    class_label: String,
    block_name: String,
    out_start: usize,
    len: usize,
    edges: usize,
    detail: String,
    ascii_preview: String,
}

fn ascii_preview(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(64)
        .map(|&b| {
            if (0x20..=0x7e).contains(&b) {
                b as char
            } else {
                '.'
            }
        })
        .collect()
}

fn screen_corpus(label: &str, blocks: &[BlockInput], verify_oracle: bool) {
    let t0 = Instant::now();
    let gf256 = Gf256::new();

    let mut total_bytes: u64 = 0;
    let mut total_edges: u64 = 0;
    let mut total_retained: u64 = 0;

    // Class A regimes: (label, target_bytes, fit_len, budget)
    let class_a_specs: &[(&str, usize, usize, usize)] = &[
        ("A_W64_B16", 64, 32, 16),
        ("A_W128_B32", 128, 64, 32),
        ("A_W192_B64", 192, 128, 64),
        ("A_W256_B64", 256, 128, 64),
        ("A_W512_B64", 512, 128, 64),
        ("A_W1024_B64", 1024, 128, 64),
    ];
    let mut class_a_stats = vec![RegimeStats::default(); class_a_specs.len()];
    let mut class_a_w256_rev = RegimeStats::default();
    // Density stratification for A_W256_B64: [1,2), [2,4), [4,8), [8,inf) B/edge
    let mut density_stats = vec![RegimeStats::default(); 4];
    let density_labels = [
        "W256_BperE_[1,2)",
        "W256_BperE_[2,4)",
        "W256_BperE_[4,8)",
        "W256_BperE_[8,inf)",
    ];

    // Class B: GF(2^8), L_byte <= 8 (64 bits), fit=16 bytes
    let mut class_b_w128 = RegimeStats::default();
    let mut class_b_w256 = RegimeStats::default();

    // Class C1: Z/256Z Delta^r == 0 (r <= 4)
    let mut class_c1_w64 = RegimeStats::default();
    let mut class_c1_w256 = RegimeStats::default();

    // Class C2: Sparse-exception F_2 (L_lcm <= 16 on 64B sub-blocks in 256B window)
    let mut c2_windows_total: u64 = 0;
    let mut c2_seed_found_win: u64 = 0;
    let mut c2_exc_le_0: u64 = 0;
    let mut c2_exc_le_1: u64 = 0;
    let mut c2_exc_le_2: u64 = 0;
    let mut c2_exc_le_4: u64 = 0;
    let mut c2_exc_le_4_edges: u64 = 0;

    // Full untruncated linear-complexity profile on W256 (length 256 for F_2, length 128 for GF(2^8))
    // Store normalized ratios L / (N/2) per bit-plane and for GF(2^8).
    let mut f2_norm_sum = [0.0f64; 8];
    let mut f2_plane_min_l = [usize::MAX; 8];
    let mut f2_plane_np_surv = [0u64; 8];
    let mut f2_norm_samples: u64 = 0;
    let mut f2_hist_bins = [0u64; 11]; // bins 0..=10 for floor(10 * max_plane_L / 128)
    let mut f2_min_maxplane_l: usize = usize::MAX;
    let mut f2_norm_vals_sample: Vec<f64> = Vec::new();

    let mut gf256_norm_sum: f64 = 0.0;
    let mut gf256_norm_samples: u64 = 0;
    let mut gf256_min_l: usize = usize::MAX;
    let mut gf256_vals_sample: Vec<f64> = Vec::new();

    let mut unrle_w256_total: u64 = 0;
    let mut unrle_w256_np_surv: u64 = 0;
    let mut unrle_w256_per_fp: u64 = 0;
    let kernels = Kernels::detect();
    let mut unrle_buf = Vec::new();

    let mut samples: Vec<SurvivorSample> = Vec::new();
    let mut rev_buf = Vec::new();

    for blk in blocks {
        let trace = trace_open_walk(&blk.l_col, blk.orig_ptr);
        if verify_oracle {
            assert_eq!(
                trace.out, blk.expected_bwt,
                "Open oracle mismatch on block {}",
                blk.name
            );
        }
        total_bytes += trace.n as u64;
        total_edges += trace.edges.len() as u64;
        total_retained += trace.retained_rows as u64;

        unrle_buf.clear();
        if mibz2::rle::unrle(&trace.out, &mut unrle_buf, kernels).is_ok() {
            for chunk in unrle_buf.as_chunks::<256>().0 {
                unrle_w256_total += 1;
                let res_u = eval_class_a(chunk, 128, 64, false);
                if res_u.verified_exact {
                    match classify_window(chunk, 64, 64) {
                        PeriodicityClass::GenuinelyNonperiodic => unrle_w256_np_surv += 1,
                        _ => unrle_w256_per_fp += 1,
                    }
                }
            }
        }

        // 1. Class A across all 6 frozen window scales
        for (si, &(slabel, target_b, fit_len, budget)) in class_a_specs.iter().enumerate() {
            let wins = partition_edge_windows(&trace, target_b);
            for w in &wins {
                let slice = &trace.out[w.out_start..w.out_end];
                let res = eval_class_a(slice, fit_len, budget, false);
                let survived = res.verified_exact;
                let hokalman_ok = res.d_min.is_some_and(|d| d <= budget);
                let pclass = if survived || si == 3 {
                    classify_window(slice, w.edge_count, budget)
                } else {
                    // For non-survivors outside W256, periodicity class does not change survival counts;
                    // classify W256 fully below and classify all survivors strictly!
                    PeriodicityClass::GenuinelyNonperiodic
                };
                class_a_stats[si].record(slice.len(), w.edge_count, pclass, survived, hokalman_ok);

                if survived
                    && pclass == PeriodicityClass::GenuinelyNonperiodic
                    && samples.len() < 30
                {
                    samples.push(SurvivorSample {
                        class_label: slabel.to_string(),
                        block_name: blk.name.clone(),
                        out_start: w.out_start,
                        len: slice.len(),
                        edges: w.edge_count,
                        detail: format!(
                            "l_lcm={:?} d_min={:?} planes={:?}",
                            res.l_lcm, res.d_min, res.plane_complexities
                        ),
                        ascii_preview: ascii_preview(slice),
                    });
                }

                // Density stratification & reverse-order check & C1/C2/GF256 & full profile on W256
                if si == 3 {
                    let b_per_e = (slice.len() as f64) / (w.edge_count.max(1) as f64);
                    let bucket = if b_per_e < 2.0 {
                        0
                    } else if b_per_e < 4.0 {
                        1
                    } else if b_per_e < 8.0 {
                        2
                    } else {
                        3
                    };
                    density_stats[bucket].record(
                        slice.len(),
                        w.edge_count,
                        pclass,
                        survived,
                        hokalman_ok,
                    );

                    // Reverse-order (LF-order) check on W256
                    rev_buf.clear();
                    rev_buf.extend(slice.iter().rev().copied());
                    let res_rev = eval_class_a(&rev_buf, 128, 64, false);
                    let rev_surv = res_rev.verified_exact;
                    let rev_hk = res_rev.d_min.is_some_and(|d| d <= 64);
                    let rev_pclass = if rev_surv {
                        classify_window(&rev_buf, w.edge_count, 64)
                    } else {
                        pclass
                    };
                    class_a_w256_rev.record(
                        slice.len(),
                        w.edge_count,
                        rev_pclass,
                        rev_surv,
                        rev_hk,
                    );

                    // Class B: GF(2^8) on W256 (fit 16 B, budget 8 B = 64 bits)
                    let b_surv = match gf256.bm(&slice[..16], Some(8)) {
                        Some((l, c)) => gf256.verify_recurrence(slice, l, &c, 16),
                        None => false,
                    };
                    class_b_w256.record(slice.len(), w.edge_count, pclass, b_surv, b_surv);
                    if b_surv
                        && pclass == PeriodicityClass::GenuinelyNonperiodic
                        && samples.len() < 30
                    {
                        samples.push(SurvivorSample {
                            class_label: "B_GF256_W256".to_string(),
                            block_name: blk.name.clone(),
                            out_start: w.out_start,
                            len: slice.len(),
                            edges: w.edge_count,
                            detail: "gf256_L<=8".to_string(),
                            ascii_preview: ascii_preview(slice),
                        });
                    }

                    // Class C1: Z/256Z Delta^r == 0 (r <= 4) on W256
                    let c1_ord = check_mod256_diff(slice, 4);
                    let c1_surv = c1_ord.is_some();
                    class_c1_w256.record(slice.len(), w.edge_count, pclass, c1_surv, c1_surv);
                    if c1_surv
                        && pclass == PeriodicityClass::GenuinelyNonperiodic
                        && samples.len() < 30
                    {
                        samples.push(SurvivorSample {
                            class_label: "C1_MOD256_W256".to_string(),
                            block_name: blk.name.clone(),
                            out_start: w.out_start,
                            len: slice.len(),
                            edges: w.edge_count,
                            detail: format!("mod256_order={:?}", c1_ord),
                            ascii_preview: ascii_preview(slice),
                        });
                    }

                    // Class C2: Sparse-exception F_2 on nonperiodic W256 windows
                    if pclass == PeriodicityClass::GenuinelyNonperiodic {
                        c2_windows_total += 1;
                        if let Some(exc) = eval_class_c2_sparse_exception(slice, w.edge_count) {
                            c2_seed_found_win += 1;
                            if exc == 0 {
                                c2_exc_le_0 += 1;
                            }
                            if exc <= 1 {
                                c2_exc_le_1 += 1;
                            }
                            if exc <= 2 {
                                c2_exc_le_2 += 1;
                            }
                            if exc <= 4 {
                                c2_exc_le_4 += 1;
                                c2_exc_le_4_edges += w.edge_count as u64;
                                if samples.len() < 30 {
                                    samples.push(SurvivorSample {
                                        class_label: "C2_SPARSE_EXC_W256".to_string(),
                                        block_name: blk.name.clone(),
                                        out_start: w.out_start,
                                        len: slice.len(),
                                        edges: w.edge_count,
                                        detail: format!("exc_bytes={exc}"),
                                        ascii_preview: ascii_preview(slice),
                                    });
                                }
                            }
                        }

                        // Full untruncated linear complexity profile on nonperiodic W256:
                        // Run on first 256 bytes (F_2) and first 128 bytes (GF(2^8)) on every 4th
                        // nonperiodic window (or every window for small guard corpora) to keep
                        // total runtime well under 30s while measuring ~100,000+ windows!
                        let stride = if blocks.len() > 20 { 4 } else { 1 };
                        if c2_windows_total.is_multiple_of(stride) {
                            let mut plane_bits = [0u8; 256];
                            let mut max_l = 0usize;
                            for (plane, norm_slot) in f2_norm_sum.iter_mut().enumerate() {
                                for i in 0..256usize {
                                    plane_bits[i] = (slice[i] >> plane) & 1;
                                }
                                let (l, c) = bm_f2(&plane_bits, None).unwrap();
                                *norm_slot += (l as f64) / 128.0;
                                if l < f2_plane_min_l[plane] {
                                    f2_plane_min_l[plane] = l;
                                }
                                if l <= 64
                                    && nonperiodic_linear_sequential_laws::algebra::is_plane_eventually_periodic(&plane_bits, 64).is_none()
                                    && nonperiodic_linear_sequential_laws::algebra::verify_f2_recurrence(&plane_bits, l, &c, 128)
                                {
                                    f2_plane_np_surv[plane] += 1;
                                }
                                max_l = max_l.max(l);
                            }
                            f2_norm_samples += 1;
                            f2_min_maxplane_l = f2_min_maxplane_l.min(max_l);
                            let ratio = (max_l as f64) / 128.0;
                            let bin = ((ratio * 10.0).floor() as usize).min(10);
                            f2_hist_bins[bin] += 1;
                            f2_norm_vals_sample.push(ratio);

                            let (lgf, _) = gf256.bm(&slice[..128], None).unwrap();
                            gf256_norm_samples += 1;
                            gf256_min_l = gf256_min_l.min(lgf);
                            let gr = (lgf as f64) / 64.0;
                            gf256_norm_sum += gr;
                            gf256_vals_sample.push(gr);
                        }
                    }
                }

                // Class B on W128
                if si == 1 {
                    let b_surv = match gf256.bm(&slice[..16], Some(8)) {
                        Some((l, c)) => gf256.verify_recurrence(slice, l, &c, 16),
                        None => false,
                    };
                    let pc = if b_surv {
                        classify_window(slice, w.edge_count, 64)
                    } else {
                        PeriodicityClass::GenuinelyNonperiodic
                    };
                    class_b_w128.record(slice.len(), w.edge_count, pc, b_surv, b_surv);
                }

                // Class C1 on W64
                if si == 0 {
                    let c1_ord = check_mod256_diff(slice, 4);
                    let c1_surv = c1_ord.is_some();
                    let pc = if c1_surv {
                        classify_window(slice, w.edge_count, 16)
                    } else {
                        PeriodicityClass::GenuinelyNonperiodic
                    };
                    class_c1_w64.record(slice.len(), w.edge_count, pc, c1_surv, c1_surv);
                }
            }
        }
    }

    println!("\n================================================================================");
    println!(
        "CORPUS: {} | blocks={} | bytes={} | open_edges={} ({:.2} B/edge) | retained_rows={} | elapsed={:.2}s",
        label,
        blocks.len(),
        total_bytes,
        total_edges,
        (total_bytes as f64) / (total_edges.max(1) as f64),
        total_retained,
        t0.elapsed().as_secs_f64()
    );
    println!("================================================================================");

    for (si, &(slabel, _, _, _)) in class_a_specs.iter().enumerate() {
        class_a_stats[si].print_row(slabel, total_edges);
    }
    class_a_w256_rev.print_row("A_W256_B64_REV", total_edges);
    class_b_w128.print_row("B_GF256_W128", total_edges);
    class_b_w256.print_row("B_GF256_W256", total_edges);
    class_c1_w64.print_row("C1_MOD256_W64", total_edges);
    class_c1_w256.print_row("C1_MOD256_W256", total_edges);
    println!(
        "POST_RLE1_W256_B64     | win={:>7} | periodic_false_pos={} | NONPER_SURV={}",
        unrle_w256_total, unrle_w256_per_fp, unrle_w256_np_surv
    );

    println!("\n--- W256_B64 Stratified by Open Edge Density (B/Open-edge) ---");
    for i in 0..4 {
        density_stats[i].print_row(density_labels[i], total_edges);
    }
    let w256 = &class_a_stats[3];
    println!(
        "W256_B64 periodicity census (all {} windows): absorbed={} periodic_short={} ev_periodic={} multi_period={} nonperiodic={}",
        w256.windows_total,
        w256.p_absorbed,
        w256.p_periodic_short,
        w256.p_eventually_periodic,
        w256.p_multi_period,
        w256.p_nonperiodic,
    );

    println!("\n--- Class C2: Sparse-Exception F_2 (64B sub-block seed L_lcm<=16 in 256B nonperiodic window) ---");
    println!(
        "tested_nonper_w256={} | any_clean_subblock_seed={} | exc==0: {} | exc<=1: {} | exc<=2: {} | exc<=4: {} ({} edges, {:.5}% E)",
        c2_windows_total,
        c2_seed_found_win,
        c2_exc_le_0,
        c2_exc_le_1,
        c2_exc_le_2,
        c2_exc_le_4,
        c2_exc_le_4_edges,
        100.0 * (c2_exc_le_4_edges as f64) / (total_edges.max(1) as f64),
    );

    if f2_norm_samples > 0 {
        f2_norm_vals_sample.sort_by(|a, b| a.total_cmp(b));
        let q = |p: f64| -> f64 {
            let idx = ((f2_norm_vals_sample.len() as f64 - 1.0) * p).round() as usize;
            f2_norm_vals_sample[idx]
        };
        println!("\n--- Untruncated Linear Complexity Profile (Nonperiodic W256 windows, n={} sampled) ---", f2_norm_samples);
        print!("F2 mean L_k/128 per bit-plane [0..7]:");
        for (plane, &sum) in f2_norm_sum.iter().enumerate() {
            print!(" b{}={:.4}", plane, sum / (f2_norm_samples as f64));
        }
        println!();
        println!("F2 min L_k per bit-plane [0..7]     : {:?}", f2_plane_min_l);
        println!(
            "F2 single-plane nonperiodic L_k<=64 : {:?}",
            f2_plane_np_surv
        );
        println!(
            "F2 max_plane_L/128 quantiles: min={:.4} (L={}) p01={:.4} p10={:.4} p50={:.4} p90={:.4} max={:.4}",
            q(0.0),
            f2_min_maxplane_l,
            q(0.01),
            q(0.10),
            q(0.50),
            q(0.90),
            q(1.0)
        );
        println!(
            "F2 max_plane_L/128 decile histogram [0.0..1.0+]: {:?}",
            f2_hist_bins
        );
    }
    if gf256_norm_samples > 0 {
        gf256_vals_sample.sort_by(|a, b| a.total_cmp(b));
        let q = |p: f64| -> f64 {
            let idx = ((gf256_vals_sample.len() as f64 - 1.0) * p).round() as usize;
            gf256_vals_sample[idx]
        };
        println!(
            "GF(2^8) L/64 (len=128) quantiles (n={}): mean={:.4} min={:.4} (L={}) p01={:.4} p10={:.4} p50={:.4} p90={:.4} max={:.4}",
            gf256_norm_samples,
            gf256_norm_sum / (gf256_norm_samples as f64),
            q(0.0),
            gf256_min_l,
            q(0.01),
            q(0.10),
            q(0.50),
            q(0.90),
            q(1.0)
        );
    }

    if !samples.is_empty() {
        println!(
            "\n--- Nonperiodic Survivor Samples (showing {}) ---",
            samples.len()
        );
        for s in &samples {
            println!(
                "  [{}] {} off={} len={} edges={} {} | {:?}",
                s.class_label, s.block_name, s.out_start, s.len, s.edges, s.detail, s.ascii_preview
            );
        }
    } else {
        println!("\n--- Nonperiodic Survivor Samples: NONE (0 across all frozen classes) ---");
    }
}

fn run_stage0() {
    println!("=== STAGE 0: Section 5 Theorem Exhaustive Verification & Section 6 Positive-Control Benchmark ===");
    let r12 = verify_theorem_5(&LfsrColumnSpec::primitive_d12(), 6, 3, 17);
    println!("Theorem 5 (d=12, e=6, f=3): {:?}", r12);
    let r16 = verify_theorem_5(&LfsrColumnSpec::primitive_d16(), 8, 4, 12345);
    println!("Theorem 5 (d=16, e=8, f=4): {:?}", r16);

    let (bin_ok, byte_ok) = verify_detector_positive_controls();
    println!(
        "Detector positive controls: binary_lfsr_256B={}/64 PASS, 8bitplane_lfsr_256B={}/64 PASS",
        bin_ok, byte_ok
    );

    // Sparse-exception positive control: take 8-bitplane LFSR 256B window and corrupt 2 bytes!
    let spec = LfsrColumnSpec::primitive_d16();
    let masks: [u32; 8] = [
        0x0001, 0x0006, 0x0018, 0x0060, 0x0180, 0x0600, 0x1800, 0xE000,
    ];
    let mut x = 0xACE1u32;
    let mut corrupted = Vec::with_capacity(256);
    for _ in 0..256 {
        let mut byte = 0u8;
        for (p, &m) in masks.iter().enumerate() {
            byte |= (((x & m).count_ones() & 1) as u8) << p;
        }
        corrupted.push(byte);
        x = spec.step_a(x);
    }
    corrupted[10] ^= 0xFF;
    corrupted[200] ^= 0x55;
    let c2_exc = eval_class_c2_sparse_exception(&corrupted, 128);
    assert_eq!(c2_exc, Some(2), "C2 positive control failed");
    println!(
        "Sparse-exception C2 positive control (2 corrupted bytes in 256B LFSR): exc={:?} PASS",
        c2_exc
    );

    // Benchmark Section 6 emitter vs production OpenCells & bwt::walk on d=16 LFSR BWT (N=65,535).
    let l = spec.build_column(b'0', b'1');
    let orig_ptr = 12345u32;
    let n = spec.n();
    let trace = trace_open_walk(&l, orig_ptr);
    println!(
        "\nLFSR d=16 BWT column anatomy: n={} runs={} retained_rows={} open_edges={} ({:.3} B/edge)",
        trace.n,
        trace.total_runs,
        trace.retained_rows,
        trace.edges.len(),
        (trace.n as f64) / (trace.edges.len() as f64)
    );

    let mut counts = [0u32; 256];
    for &b in &l {
        counts[usize::from(b)] += 1;
    }
    let mut open_forced = ForcedOpenCells::default();
    let mut expected = Vec::new();
    let mut tv = mibz2::bwt::TVector::default();
    mibz2::bwt::build(&l, &counts, &mut tv);
    mibz2::bwt::walk(&tv, orig_ptr, &mut expected);
    assert_eq!(trace.out, expected);

    // Verify ForcedOpenCells::invert exactness
    let mut out_open = Vec::new();
    open_forced.invert(&l, &counts, orig_ptr, &mut out_open);
    assert_eq!(out_open, expected, "ForcedOpenCells mismatch on LFSR d=16");

    let emitter = LfsrBatchEmitter16::compile(&spec, b'0', b'1');
    let mut out_m160 = Vec::new();
    let mut out_n640 = Vec::new();
    emitter.emit_matrix_160b(orig_ptr, n, &mut out_m160);
    emitter.emit_nibble_640b(orig_ptr, n, &mut out_n640);
    assert_eq!(out_m160, expected);
    assert_eq!(out_n640, expected);

    // Interleaved rotating timing: 7 repeats, 1024 iterations per repeat (= 67.11 MB emitted per repeat)
    let iters = 1024usize;
    let repeats = 7usize;
    let mut cpu_bwt_walk = Vec::new();
    let mut cpu_open_full = Vec::new();
    let mut cpu_lfsr_160 = Vec::new();
    let mut cpu_lfsr_640 = Vec::new();
    let mut cpu_lfsr_rec_and_640 = Vec::new();
    let mut wall_open_full = Vec::new();
    let mut wall_lfsr_640 = Vec::new();

    for r in 0..repeats {
        let order = [r % 5, (1 + r) % 5, (2 + r) % 5, (3 + r) % 5, (4 + r) % 5];
        for arm in order {
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            match arm {
                0 => {
                    // Prebuilt bwt::walk (TVector already built)
                    for _ in 0..iters {
                        mibz2::bwt::walk(black_box(&tv), black_box(orig_ptr), &mut out_open);
                        black_box(&out_open);
                    }
                    cpu_bwt_walk.push((thread_cpu_ns() - c0) as f64 / 1e6);
                }
                1 => {
                    // Paid ForcedOpenCells (build + emit)
                    for _ in 0..iters {
                        open_forced.invert(
                            black_box(&l),
                            black_box(&counts),
                            black_box(orig_ptr),
                            &mut out_open,
                        );
                        black_box(&out_open);
                    }
                    cpu_open_full.push((thread_cpu_ns() - c0) as f64 / 1e6);
                    wall_open_full.push(w0.elapsed().as_secs_f64() * 1e3);
                }
                2 => {
                    // Prebuilt Section 6 matrix-160B emitter
                    for _ in 0..iters {
                        emitter.emit_matrix_160b(black_box(orig_ptr), n, &mut out_m160);
                        black_box(&out_m160);
                    }
                    cpu_lfsr_160.push((thread_cpu_ns() - c0) as f64 / 1e6);
                }
                3 => {
                    // Prebuilt Section 6 nibble-640B emitter
                    for _ in 0..iters {
                        emitter.emit_nibble_640b(black_box(orig_ptr), n, &mut out_n640);
                        black_box(&out_n640);
                    }
                    cpu_lfsr_640.push((thread_cpu_ns() - c0) as f64 / 1e6);
                    wall_lfsr_640.push(w0.elapsed().as_secs_f64() * 1e3);
                }
                4 => {
                    // Paid Section 6 one-pass recogniser + compile + nibble-640B emit
                    for _ in 0..iters {
                        let (d, cm, z0, z1) =
                            LfsrColumnSpec::recognise_from_column(black_box(&l)).unwrap();
                        let sp = LfsrColumnSpec { d, c_mask: cm };
                        let em = LfsrBatchEmitter16::compile(&sp, z0, z1);
                        em.emit_nibble_640b(black_box(orig_ptr), n, &mut out_n640);
                        black_box(&out_n640);
                    }
                    cpu_lfsr_rec_and_640.push((thread_cpu_ns() - c0) as f64 / 1e6);
                }
                _ => unreachable!(),
            }
        }
    }

    let stats = |v: &mut Vec<f64>| -> (f64, f64, f64, f64) {
        v.sort_by(|a, b| a.total_cmp(b));
        let min = v[0];
        let med = v[v.len() / 2];
        let max = *v.last().unwrap();
        (med, min, max, max / min)
    };
    let s_walk = stats(&mut cpu_bwt_walk);
    let s_open = stats(&mut cpu_open_full);
    let s_m160 = stats(&mut cpu_lfsr_160);
    let s_n640 = stats(&mut cpu_lfsr_640);
    let s_paid = stats(&mut cpu_lfsr_rec_and_640);
    let sw_open = stats(&mut wall_open_full);
    let sw_n640 = stats(&mut wall_lfsr_640);

    let total_mb = (iters * n) as f64 / 1e6;
    println!("\n=== LFSR d=16 Positive-Control Witness Benchmark (256 x 65,535 B = {:.2} MB, n=7 repeats) ===", total_mb);
    println!("  prebuilt bwt::walk (TVector 262 KiB) : CPU med={:.2} ms [{:.2}..{:.2}] spread={:.3} ({:.0} MB/s)", s_walk.0, s_walk.1, s_walk.2, s_walk.3, total_mb / (s_walk.0 / 1e3));
    println!("  paid ForcedOpenCells (build+emit)    : CPU med={:.2} ms [{:.2}..{:.2}] spread={:.3} ({:.0} MB/s) | wall med={:.2} ms", s_open.0, s_open.1, s_open.2, s_open.3, total_mb / (s_open.0 / 1e3), sw_open.0);
    println!("  prebuilt Sec.6 matrix-160B (160 B)   : CPU med={:.2} ms [{:.2}..{:.2}] spread={:.3} ({:.0} MB/s) -> {:.2}x vs bwt::walk, {:.2}x vs Open", s_m160.0, s_m160.1, s_m160.2, s_m160.3, total_mb / (s_m160.0 / 1e3), s_walk.0 / s_m160.0, s_open.0 / s_m160.0);
    println!("  prebuilt Sec.6 nibble-640B (640 B)   : CPU med={:.2} ms [{:.2}..{:.2}] spread={:.3} ({:.0} MB/s) | wall med={:.2} ms -> {:.2}x vs bwt::walk, {:.2}x vs Open", s_n640.0, s_n640.1, s_n640.2, s_n640.3, total_mb / (s_n640.0 / 1e3), sw_n640.0, s_walk.0 / s_n640.0, s_open.0 / s_n640.0);
    println!("  paid Sec.6 recog+compile+nibble-640B : CPU med={:.2} ms [{:.2}..{:.2}] spread={:.3} ({:.0} MB/s) -> {:.2}x vs paid Open", s_paid.0, s_paid.1, s_paid.2, s_paid.3, total_mb / (s_paid.0 / 1e3), s_open.0 / s_paid.0);
    println!(
        "  Implied prebuilt emission cost floor : {:.2} ns/byte ({:.2} ns/64B batch) vs bwt::walk {:.2} ns/byte",
        (s_n640.0 * 1e6) / ((iters * n) as f64),
        (s_n640.0 * 1e6) / ((iters * n) as f64) * 64.0,
        (s_walk.0 * 1e6) / ((iters * n) as f64),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:");
        eprintln!("  {} stage0", args[0]);
        eprintln!(
            "  {} screen <wikidata.bz2> [--split train|heldout|all|nonadmitted] [--guards]",
            args[0]
        );
        std::process::exit(1);
    }

    match args[1].as_str() {
        "stage0" => run_stage0(),
        "screen" => {
            if args.len() < 3 {
                eprintln!("screen requires <wikidata.bz2>");
                std::process::exit(1);
            }
            let path = Path::new(&args[2]);
            let mut split = "train".to_string();
            let mut run_guards = false;
            let mut i = 3usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--split" => {
                        i += 1;
                        split = args[i].clone();
                    }
                    "--guards" => run_guards = true,
                    other => {
                        eprintln!("unknown flag: {other}");
                        std::process::exit(1);
                    }
                }
                i += 1;
            }

            let all_blocks = load_wikidata_blocks(path);
            let admitted: Vec<&BlockInput> = all_blocks.iter().filter(|b| b.admitted).collect();
            let nonadmitted: Vec<&BlockInput> = all_blocks.iter().filter(|b| !b.admitted).collect();
            println!(
                "Loaded {}: total={} admitted_open={} (train={}, heldout={}) nonadmitted={}",
                path.display(),
                all_blocks.len(),
                admitted.len(),
                TRAIN_SPLIT_BLOCKS,
                admitted.len() - TRAIN_SPLIT_BLOCKS,
                nonadmitted.len()
            );

            let owned = |refs: &[&BlockInput]| -> Vec<BlockInput> {
                refs.iter()
                    .map(|b| BlockInput {
                        name: b.name.clone(),
                        l_col: b.l_col.clone(),
                        orig_ptr: b.orig_ptr,
                        admitted: b.admitted,
                        expected_bwt: b.expected_bwt.clone(),
                    })
                    .collect()
            };

            match split.as_str() {
                "train" => {
                    let sub = owned(&admitted[..TRAIN_SPLIT_BLOCKS]);
                    screen_corpus("wikidata_train[0..117]", &sub, true);
                }
                "heldout" => {
                    let sub = owned(&admitted[TRAIN_SPLIT_BLOCKS..]);
                    screen_corpus("wikidata_heldout[117..233]", &sub, true);
                }
                "nonadmitted" => {
                    let sub = owned(&nonadmitted);
                    screen_corpus("wikidata_nonadmitted", &sub, true);
                }
                "all" => {
                    let sub_tr = owned(&admitted[..TRAIN_SPLIT_BLOCKS]);
                    screen_corpus("wikidata_train[0..117]", &sub_tr, true);
                    let sub_ho = owned(&admitted[TRAIN_SPLIT_BLOCKS..]);
                    screen_corpus("wikidata_heldout[117..233]", &sub_ho, true);
                    let sub_na = owned(&nonadmitted);
                    screen_corpus("wikidata_nonadmitted", &sub_na, true);
                }
                other => {
                    eprintln!("unknown split: {other}");
                    std::process::exit(1);
                }
            }

            if run_guards {
                for (gname, gblocks) in build_guard_corpora() {
                    screen_corpus(gname, &gblocks, true);
                }
            }
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}
