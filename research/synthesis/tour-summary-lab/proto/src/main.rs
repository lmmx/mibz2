//! Independent VM screening harness for Iteration 7 (`research/tour-summary-synthesis-lab`).
//!
//! Uses persistent `SpinBarrier` worker teams (zero OS `thread::spawn` inside timed regions,
//! matching `src/coop.rs`'s persistent `Pool`) to screen:
//!   1. Isolated Rust x86-64 monoid microbenchmark: `Hybrid(QF4|2T)` vs `TwoTrackNF` vs `FiveCase`
//!      under BOTH (a) sequential left-to-right segment folding AND (b) balanced binary tree
//!      reduction (exposing the sequential promotion trap!).
//!   2. Open-route intra-block parallel screen against exact 0.5.40 `out_tail_tour` (1T).
//!   3. Non-Open intra-block parallel screen against exact 0.5.40 `Segmented` (1T) and
//!      `Cooperative<2>` / `Cooperative<4>` on real `text`, `runs`, `pattern`, `records`, `random`.
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

mod coop_nonopen;
mod monoid;
mod open_par;

use std::env;
use std::fs;
use std::hint::black_box;
use std::time::Instant;

use mibz2::bwt::{Cooperative, InverseBwt, Segmented};
use mibz2::tour_lab_snapshot::{
    extract_nonopen_blocks, extract_open_blocks, run_shipped_out_tail_tour, NonOpenBlockData,
    ShippedTourArena,
};
use mibz2::{crc, rle, Kernels};

use crate::coop_nonopen::bench_org5_persistent;
use crate::monoid::{
    qf4_from_qf_slice, FiveCase, HybridSummary, TwoTrackNF, PROMOTED_TAG,
};
use crate::open_par::{
    bench_open_arm_persistent, dissect_org3_substage, measure_spin_barrier_us, OpenArm,
};

fn median_u64(vals: &mut [u64]) -> u64 {
    vals.sort_unstable();
    vals[vals.len() / 2]
}

/// Microbenchmark 1: Exact Rust x86-64 combine cost of Hybrid(QF4|2T) vs TwoTrackNF vs FiveCase
/// at Wikidata's band-dictionary size (W = 3,553 words), measuring BOTH:
///   (a) sequential left-to-right fold across 1,188-word segments (exposing early promotion!), and
///   (b) balanced binary tree reduction (where 97%+ of bottom-level pairs stay QF4!).
fn run_monoid_microbench(build_tag: &str) -> String {
    let n_words = 3553usize;
    let n_steps = 114_024usize;
    let reps = 15usize;

    let mut seq = Vec::with_capacity(n_steps);
    let mut x = 0x1234_5678_9abc_def0u64;
    for _ in 0..n_steps {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        seq.push(((x >> 33) as usize) % n_words);
    }

    let qf_rates = [1.000f64, 0.99955, 0.9855, 0.9469, 0.674, 0.232, 0.000];
    let mut rows_json = Vec::new();

    for &p_qf in &qf_rates {
        let mut hyb_tags = Vec::with_capacity(n_words);
        let mut hyb_raw_lens = Vec::with_capacity(n_words);
        let mut hyb_cold = Vec::new();
        let mut tt_table = Vec::with_capacity(n_words);
        let mut fc_table = Vec::with_capacity(n_words);

        let qf_cutoff = (p_qf * n_words as f64).round() as usize;
        for w in 0..n_words {
            let b0 = b'a' + (w % 23) as u8;
            let b1 = b'a' + ((w / 23 + 1) % 23) as u8;
            let b2 = b'a' + ((w / 529 + 2) % 23) as u8;
            let bytes: Vec<u8> = if w < qf_cutoff {
                vec![b0, b1, b2, b0, b1, b2, b0, b1]
            } else {
                vec![b0, b0, b0, b0, 3, b1, b2, b1]
            };
            let nf = TwoTrackNF::from_bytes_with_sigma(&bytes).0;
            let fc = FiveCase::from_twotrack(&nf);
            tt_table.push(nf);
            fc_table.push(fc);
            hyb_raw_lens.push(bytes.len() as u32);
            if w < qf_cutoff {
                hyb_tags.push(qf4_from_qf_slice(&bytes));
            } else {
                let idx = hyb_cold.len() as u32;
                hyb_cold.push(nf);
                hyb_tags.push(PROMOTED_TAG | idx);
            }
        }

        // (a) Sequential left-to-right fold across 96 segments (1,188 words each)
        let seg_len = n_steps / 96;
        let mut hyb_seq_t = Vec::with_capacity(reps);
        let mut tt_seq_t = Vec::with_capacity(reps);
        let mut fc_seq_t = Vec::with_capacity(reps);

        // (b) Short-span / bottom-up pair reduction (groups of 4 words -> stays QF4 on p_QF^4 = 94.3%!)
        let mut hyb_tree_t = Vec::with_capacity(reps);
        let mut tt_tree_t = Vec::with_capacity(reps);
        let mut fc_tree_t = Vec::with_capacity(reps);

        for _ in 0..reps {
            // Sequential Hybrid
            let t0 = Instant::now();
            let mut cs = 0u64;
            for chunk in seq.chunks(seg_len) {
                let mut acc_qf4 = true;
                let mut acc_bits = 0u32;
                let mut acc_raw = 0u32;
                let mut acc_nf = TwoTrackNF::EMPTY;
                for &ci in chunk {
                    HybridSummary::compose_into_acc(
                        &mut acc_qf4,
                        &mut acc_bits,
                        &mut acc_raw,
                        &mut acc_nf,
                        hyb_tags[ci],
                        hyb_raw_lens[ci],
                        &hyb_cold,
                    );
                }
                cs ^= (acc_bits as u64) ^ (acc_raw as u64) ^ (acc_nf.n_len as u64);
            }
            black_box(cs);
            hyb_seq_t.push(t0.elapsed().as_nanos() as u64);

            // Sequential TwoTrack
            let t1 = Instant::now();
            let mut cs2 = 0u64;
            for chunk in seq.chunks(seg_len) {
                let mut acc = TwoTrackNF::EMPTY;
                for &ci in chunk {
                    acc = acc.compose(&tt_table[ci]);
                }
                cs2 ^= (acc.n_len as u64) ^ (acc.d_delta as u64);
            }
            black_box(cs2);
            tt_seq_t.push(t1.elapsed().as_nanos() as u64);

            // Sequential FiveCase
            let t2 = Instant::now();
            let mut cs3 = 0u64;
            for chunk in seq.chunks(seg_len) {
                let mut acc = FiveCase::EMPTY;
                for &ci in chunk {
                    acc = acc.compose(&fc_table[ci]);
                }
                cs3 ^= acc.lens[0] as u64;
            }
            black_box(cs3);
            fc_seq_t.push(t2.elapsed().as_nanos() as u64);

            // Short-span (4-word leaf reduction, modeling bottom-up band puts / binary tree leaves)
            let t3 = Instant::now();
            let mut cs4 = 0u64;
            for chunk in seq.chunks_exact(4) {
                let mut acc_qf4 = true;
                let mut acc_bits = 0u32;
                let mut acc_raw = 0u32;
                let mut acc_nf = TwoTrackNF::EMPTY;
                for &ci in chunk {
                    HybridSummary::compose_into_acc(
                        &mut acc_qf4,
                        &mut acc_bits,
                        &mut acc_raw,
                        &mut acc_nf,
                        hyb_tags[ci],
                        hyb_raw_lens[ci],
                        &hyb_cold,
                    );
                }
                cs4 ^= (acc_bits as u64) ^ (acc_raw as u64) ^ (acc_nf.n_len as u64);
            }
            black_box(cs4);
            hyb_tree_t.push(t3.elapsed().as_nanos() as u64);

            let t4 = Instant::now();
            let mut cs5 = 0u64;
            for chunk in seq.chunks_exact(4) {
                let mut acc = tt_table[chunk[0]];
                acc = acc.compose(&tt_table[chunk[1]]);
                acc = acc.compose(&tt_table[chunk[2]]);
                acc = acc.compose(&tt_table[chunk[3]]);
                cs5 ^= (acc.n_len as u64) ^ (acc.d_delta as u64);
            }
            black_box(cs5);
            tt_tree_t.push(t4.elapsed().as_nanos() as u64);

            let t5 = Instant::now();
            let mut cs6 = 0u64;
            for chunk in seq.chunks_exact(4) {
                let mut acc = fc_table[chunk[0]];
                acc = acc.compose(&fc_table[chunk[1]]);
                acc = acc.compose(&fc_table[chunk[2]]);
                acc = acc.compose(&fc_table[chunk[3]]);
                cs6 ^= acc.lens[0] as u64;
            }
            black_box(cs6);
            fc_tree_t.push(t5.elapsed().as_nanos() as u64);
        }

        let hyb_s = median_u64(&mut hyb_seq_t) as f64 / n_steps as f64;
        let tt_s = median_u64(&mut tt_seq_t) as f64 / n_steps as f64;
        let fc_s = median_u64(&mut fc_seq_t) as f64 / n_steps as f64;
        let hyb_tr = median_u64(&mut hyb_tree_t) as f64 / n_steps as f64;
        let tt_tr = median_u64(&mut tt_tree_t) as f64 / n_steps as f64;
        let fc_tr = median_u64(&mut fc_tree_t) as f64 / n_steps as f64;
        let hyb_kib = (hyb_tags.len() * 4 + hyb_cold.len() * 16) as f64 / 1024.0;

        eprintln!(
            "  [micro {build_tag}] p_QF={:5.1}% ({:5.1} KiB) | SEQ(1188): Hyb={:5.2} 2T={:5.2} 5C={:5.2} ns | TREE4: Hyb={:5.2} 2T={:5.2} 5C={:5.2} ns",
            p_qf * 100.0, hyb_kib, hyb_s, tt_s, fc_s, hyb_tr, tt_tr, fc_tr
        );
        rows_json.push(format!(
            "    {{\"p_qf\": {:.4}, \"hybrid_table_kib\": {:.2}, \"seq_1188\": {{\"hybrid_ns\": {:.3}, \"twotrack_ns\": {:.3}, \"fivecase_ns\": {:.3}, \"hyb_vs_2t\": {:.3}, \"hyb_vs_5c\": {:.3}}}, \"tree4\": {{\"hybrid_ns\": {:.3}, \"twotrack_ns\": {:.3}, \"fivecase_ns\": {:.3}, \"hyb_vs_2t\": {:.3}, \"hyb_vs_5c\": {:.3}}}}}",
            p_qf, hyb_kib,
            hyb_s, tt_s, fc_s, tt_s / hyb_s, fc_s / hyb_s,
            hyb_tr, tt_tr, fc_tr, tt_tr / hyb_tr, fc_tr / hyb_tr
        ));
    }
    format!("[\n{}\n  ]", rows_json.join(",\n"))
}

fn screen_open_corpus(name: &str, path: &str, build_tag: &str, k: Kernels) -> String {
    let data = fs::read(path).expect("read open corpus");
    let all_graphs = extract_open_blocks(&data, k);

    // Filter to full-size blocks where shipped 0.5.40 `out_tail_tour` engages cleanly
    let mut arena = ShippedTourArena::default();
    let mut edges_scratch = Vec::new();
    let mut out_buf = Vec::new();
    let mut rle_runs = Vec::new();
    let graphs: Vec<_> = all_graphs
        .into_iter()
        .filter(|g| {
            run_shipped_out_tail_tour(g, &mut arena, &mut edges_scratch, &mut out_buf, &mut rle_runs, k)
                .is_some()
        })
        .collect();
    assert!(!graphs.is_empty(), "No out_tail_tour-eligible Open blocks in {path}");

    let n_blks = graphs.len();
    let reps = 15usize;
    let total_n: usize = graphs.iter().map(|g| g.n).sum();
    let total_m: usize = graphs.iter().map(|g| g.m).sum();
    let total_bands: usize = graphs.iter().map(|g| g.bands).sum();
    let total_front_us: f64 = graphs
        .iter()
        .map(|g| (g.huff_ns + g.mtf_runs_ns + g.construct_wire_ns) as f64 / 1000.0)
        .sum();

    eprintln!(
        "\n=== [Open Screen {build_tag}] {name}: {n_blks} full Open blks, n={total_n}, m={total_m} (m/n={:.3}), bands={total_bands}, front={:.1} us ===",
        total_m as f64 / total_n as f64,
        total_front_us
    );

    // Baseline: exact shipped 0.5.40 `out_tail_tour` (1T)
    let mut base_times = Vec::with_capacity(reps);
    for r in 0..=reps {
        let t0 = Instant::now();
        for g in &graphs {
            let c = run_shipped_out_tail_tour(
                g,
                &mut arena,
                &mut edges_scratch,
                &mut out_buf,
                &mut rle_runs,
                k,
            )
            .expect("shipped out_tail_tour");
            assert_eq!(c, g.expected_crc);
            assert_eq!(out_buf, g.expected_out);
        }
        if r > 0 {
            base_times.push(t0.elapsed().as_nanos() as u64);
        }
    }
    let base_back_us = median_u64(&mut base_times) as f64 / 1000.0;
    let base_e2e_us = total_front_us + base_back_us;
    eprintln!(
        "  Baseline 0.5.40 out_tail_tour (1T): back={:.1} us | E2E={:.1} us",
        base_back_us, base_e2e_us
    );

    let arms = [
        OpenArm::Org2Hybrid,
        OpenArm::Org2TwoTrack,
        OpenArm::Org3AContigHybrid,
        OpenArm::Org3AContigTwoTrack,
        OpenArm::Org3BVectoredHybrid,
    ];
    let mut arm_json = Vec::new();
    for &arm in &arms {
        for &threads in &[1usize, 2, 4] {
            let st = bench_open_arm_persistent(&graphs, threads, arm, reps, k);
            let e2e_us = total_front_us + st.median_us;
            let back_ratio = st.median_us / base_back_us;
            let e2e_ratio = e2e_us / base_e2e_us;
            eprintln!(
                "  {:33} K={}: back={:7.1} us ({:.3}x, [{:.0}..{:.0}]) | E2E={:7.1} us ({:.3}x, {:+.1}%) | scr={:6.1} KiB | QF4={}/{} ({:.0}%) | rep={}",
                arm.name(),
                threads,
                st.median_us,
                back_ratio,
                st.min_us,
                st.max_us,
                e2e_us,
                e2e_ratio,
                (e2e_ratio - 1.0) * 100.0,
                st.peak_scratch_bytes as f64 / 1024.0,
                st.qf4_segments,
                st.total_segments,
                100.0 * st.qf4_segments as f64 / st.total_segments.max(1) as f64,
                st.repaired_seams,
            );
            arm_json.push(format!(
                "      {{\"arm\": \"{}\", \"threads\": {threads}, \"back_median_us\": {:.2}, \"back_min_us\": {:.2}, \"back_max_us\": {:.2}, \"back_ratio_vs_0540\": {:.4}, \"e2e_us\": {:.2}, \"e2e_ratio_vs_0540\": {:.4}, \"peak_scratch_kib\": {:.2}, \"qf4_segs\": {}, \"total_segs\": {}, \"repaired_seams\": {}}}",
                arm.name(), st.median_us, st.min_us, st.max_us, back_ratio, e2e_us, e2e_ratio,
                st.peak_scratch_bytes as f64 / 1024.0, st.qf4_segments, st.total_segments, st.repaired_seams
            ));
        }
    }

    format!(
        "    {{\"corpus\": \"{name}\", \"blocks\": {n_blks}, \"n_bytes\": {total_n}, \"m_rows\": {total_m}, \"bands\": {total_bands}, \"front_us\": {:.2}, \"baseline_0540_back_us\": {:.2}, \"baseline_0540_e2e_us\": {:.2}, \"arms\": [\n{}\n    ]}}",
        total_front_us, base_back_us, base_e2e_us, arm_json.join(",\n")
    )
}

fn screen_nonopen_corpus(
    name: &str,
    path: &str,
    max_blocks: usize,
    build_tag: &str,
    k: Kernels,
) -> String {
    let data = fs::read(path).expect("read nonopen corpus");
    let blks = extract_nonopen_blocks(&data, max_blocks, k);
    assert!(!blks.is_empty(), "No blocks in {path}");
    let n_blks = blks.len();
    let reps = 11usize;

    let total_n: usize = blks.iter().map(|b| b.n).sum();
    let total_out: usize = blks.iter().map(|b| b.expected_out.len()).sum();
    let total_front_us: f64 = blks
        .iter()
        .map(|b| (b.huff_ns + b.mtf_ns) as f64 / 1000.0)
        .sum();

    eprintln!(
        "\n=== [Non-Open Screen {build_tag}] {name}: {n_blks} blks, raw_n={total_n}, out={total_out}, front(huff+mtf)={:.1} us ===",
        total_front_us
    );

    let mut seg_inv = Segmented::default();
    let mut coop2_inv = Cooperative::<2>::default();
    let mut coop4_inv = Cooperative::<4>::default();
    let mut raw_buf = Vec::new();
    let mut out_buf = Vec::new();

    fn bench_shipped_inv<I: InverseBwt>(
        blks: &[NonOpenBlockData],
        inv: &mut I,
        use_cp: bool,
        raw_buf: &mut Vec<u8>,
        out_buf: &mut Vec<u8>,
        k: Kernels,
        reps: usize,
    ) -> f64 {
        let mut times = Vec::with_capacity(reps);
        for r in 0..=reps {
            let t0 = Instant::now();
            for b in blks {
                raw_buf.clear();
                if use_cp {
                    inv.invert_checkpointed(&b.ll, &b.counts, &b.checkpoints, b.orig_ptr, raw_buf);
                } else {
                    inv.invert(&b.ll, &b.counts, b.orig_ptr, raw_buf);
                }
                out_buf.clear();
                rle::unrle(raw_buf, out_buf, k).expect("unrle");
                let c = crc::crc32(out_buf, k);
                assert_eq!(c, b.expected_crc);
                assert_eq!(*out_buf, b.expected_out);
            }
            if r > 0 {
                times.push(t0.elapsed().as_nanos() as u64);
            }
        }
        median_u64(&mut times) as f64 / 1000.0
    }

    let seg1_back = bench_shipped_inv(&blks, &mut seg_inv, false, &mut raw_buf, &mut out_buf, k, reps);
    let coop2_back = bench_shipped_inv(&blks, &mut coop2_inv, true, &mut raw_buf, &mut out_buf, k, reps);
    let coop4_back = bench_shipped_inv(&blks, &mut coop4_inv, true, &mut raw_buf, &mut out_buf, k, reps);
    // Measure exact serial RLE1+CRC share alone (the ceiling Org5 can touch without beating Coop4's walk!)
    let mut raw_blocks: Vec<Vec<u8>> = Vec::with_capacity(n_blks);
    for b in &blks {
        let mut rb = Vec::new();
        seg_inv.invert(&b.ll, &b.counts, b.orig_ptr, &mut rb);
        raw_blocks.push(rb);
    }
    let mut rle_crc_times = Vec::with_capacity(reps);
    for r in 0..=reps {
        let t0 = Instant::now();
        for (b, rb) in blks.iter().zip(raw_blocks.iter()) {
            out_buf.clear();
            rle::unrle(rb, &mut out_buf, k).expect("unrle");
            let c = crc::crc32(&out_buf, k);
            assert_eq!(c, b.expected_crc);
        }
        if r > 0 {
            rle_crc_times.push(t0.elapsed().as_nanos() as u64);
        }
    }
    let rle_crc_us = median_u64(&mut rle_crc_times) as f64 / 1000.0;
    let best_base_back = seg1_back.min(coop2_back).min(coop4_back);
    eprintln!(
        "  0.5.40 Baselines (inv+rle+crc): Seg1T={:.1} us (E2E {:.1}) | Coop2={:.1} us (E2E {:.1}) | Coop4={:.1} us (E2E {:.1}) | serial RLE1+CRC alone={:.1} us ({:.1}% of Coop4 back, {:.1}% of E2E)",
        seg1_back, total_front_us + seg1_back,
        coop2_back, total_front_us + coop2_back,
        coop4_back, total_front_us + coop4_back,
        rle_crc_us, 100.0 * rle_crc_us / coop4_back, 100.0 * rle_crc_us / (total_front_us + best_base_back),
    );

    let mut arm_json = Vec::new();
    for &(aname, use_hyb, contig) in &[
        ("Org5_CoopCutCocycle_Contig_Hybrid", true, true),
        ("Org5_CoopCutCocycle_Contig_TwoTrack", false, true),
        ("Org5_CoopCutCocycle_Vectored_Hybrid", true, false),
    ] {
        for &threads in &[2usize, 4] {
            let st = bench_org5_persistent(&blks, threads, use_hyb, contig, reps, k);
            let e2e_us = total_front_us + st.median_us;
            let best_base_e2e = total_front_us + best_base_back;
            let matched_coop_back = if threads == 2 { coop2_back } else { coop4_back };
            eprintln!(
                "  {:36} K={}: back={:7.1} us ({:.3}x Coop{}, {:.3}x Seg1T) | E2E={:7.1} us ({:.3}x best, {:+.1}%) | QF4={}/{} ({:.0}%) | rep={}",
                aname,
                threads,
                st.median_us,
                st.median_us / matched_coop_back,
                threads,
                st.median_us / seg1_back,
                e2e_us,
                e2e_us / best_base_e2e,
                (e2e_us / best_base_e2e - 1.0) * 100.0,
                st.qf4_segments,
                st.total_segments,
                100.0 * st.qf4_segments as f64 / st.total_segments.max(1) as f64,
                st.repaired_seams,
            );
            arm_json.push(format!(
                "      {{\"arm\": \"{aname}\", \"threads\": {threads}, \"back_median_us\": {:.2}, \"back_min_us\": {:.2}, \"back_max_us\": {:.2}, \"ratio_vs_matched_coop\": {:.4}, \"ratio_vs_seg1t\": {:.4}, \"e2e_us\": {:.2}, \"e2e_ratio_vs_best_base\": {:.4}, \"peak_scratch_kib\": {:.2}, \"qf4_segs\": {}, \"total_segs\": {}, \"repaired_seams\": {}}}",
                st.median_us, st.min_us, st.max_us,
                st.median_us / matched_coop_back,
                st.median_us / seg1_back,
                e2e_us,
                e2e_us / best_base_e2e,
                st.peak_scratch_bytes as f64 / 1024.0,
                st.qf4_segments, st.total_segments, st.repaired_seams
            ));
        }
    }

    format!(
        "    {{\"corpus\": \"{name}\", \"blocks\": {n_blks}, \"raw_n\": {total_n}, \"out_bytes\": {total_out}, \"front_us\": {:.2}, \"seg1t_back_us\": {:.2}, \"coop2_back_us\": {:.2}, \"coop4_back_us\": {:.2}, \"serial_rle_crc_us\": {:.2}, \"arms\": [\n{}\n    ]}}",
        total_front_us, seg1_back, coop2_back, coop4_back, rle_crc_us, arm_json.join(",\n")
    )
}

fn run_org3_dissection(build_tag: &str, open_json_path: &str, open_rle_path: &str, out_path: &str, k: Kernels) {
    let mut entries = Vec::new();
    for &(name, path) in &[("open_wikidata_like", open_json_path), ("open_rle_moderate", open_rle_path)] {
        let data = fs::read(path).expect("read fixture");
        let all_graphs = extract_open_blocks(&data, k);
        let mut arena = ShippedTourArena::default();
        let mut edges_scratch = Vec::new();
        let mut out_buf = Vec::new();
        let mut rle_runs = Vec::new();
        let graphs: Vec<_> = all_graphs
            .into_iter()
            .filter(|g| {
                run_shipped_out_tail_tour(g, &mut arena, &mut edges_scratch, &mut out_buf, &mut rle_runs, k)
                    .is_some()
            })
            .collect();
        let reps = 19usize;
        let mut base_times = Vec::with_capacity(reps);
        for r in 0..=reps {
            let t0 = Instant::now();
            for g in &graphs {
                let c = run_shipped_out_tail_tour(g, &mut arena, &mut edges_scratch, &mut out_buf, &mut rle_runs, k)
                    .expect("shipped");
                assert_eq!(c, g.expected_crc);
            }
            if r > 0 {
                base_times.push(t0.elapsed().as_nanos() as u64);
            }
        }
        let base_us = median_u64(&mut base_times) as f64 / 1000.0;
        let hyb = dissect_org3_substage(&graphs, true, reps, k);
        let tt = dissect_org3_substage(&graphs, false, reps, k);
        eprintln!(
            "\n=== [Org3 K=1 Dissection {build_tag}] {name} (0.5.40 out_tail_tour = {base_us:.1} us) ==="
        );
        for (label, d) in [("Hybrid(QF4|2T)", &hyb), ("TwoTrackNF", &tt)] {
            eprintln!(
                "  {:15}: prep={:5.1} chase={:6.1} spell={:5.1} settle={:5.1} glue={:4.1} copy={:5.1} | vectored={:6.1} contig={:6.1} us | QF4={}/{} rep={}",
                label,
                d.anchor_prep_us,
                d.chase_us,
                d.spell_us,
                d.settle_us,
                d.glue_us,
                d.copy_us,
                d.total_us - d.copy_us,
                d.total_us,
                d.qf4_segments,
                d.total_segments,
                d.repaired_seams,
            );
        }
        entries.push(format!(
            "    {{\"corpus\": \"{name}\", \"baseline_0540_back_us\": {:.2}, \"hybrid\": {{\"anchor_prep_us\": {:.2}, \"chase_us\": {:.2}, \"spell_us\": {:.2}, \"settle_us\": {:.2}, \"glue_us\": {:.2}, \"copy_us\": {:.2}, \"vectored_total_us\": {:.2}, \"contig_total_us\": {:.2}, \"qf4_segs\": {}, \"total_segs\": {}, \"repaired_seams\": {}}}, \"twotrack\": {{\"anchor_prep_us\": {:.2}, \"chase_us\": {:.2}, \"spell_us\": {:.2}, \"settle_us\": {:.2}, \"glue_us\": {:.2}, \"copy_us\": {:.2}, \"vectored_total_us\": {:.2}, \"contig_total_us\": {:.2}, \"qf4_segs\": {}, \"total_segs\": {}, \"repaired_seams\": {}}}}}",
            base_us,
            hyb.anchor_prep_us, hyb.chase_us, hyb.spell_us, hyb.settle_us, hyb.glue_us, hyb.copy_us, hyb.total_us - hyb.copy_us, hyb.total_us, hyb.qf4_segments, hyb.total_segments, hyb.repaired_seams,
            tt.anchor_prep_us, tt.chase_us, tt.spell_us, tt.settle_us, tt.glue_us, tt.copy_us, tt.total_us - tt.copy_us, tt.total_us, tt.qf4_segments, tt.total_segments, tt.repaired_seams,
        ));
    }
    let json = format!(
        "{{\n  \"build\": \"{build_tag}\",\n  \"dissections\": [\n{}\n  ]\n}}\n",
        entries.join(",\n")
    );
    fs::write(out_path, &json).expect("write dissection json");
    eprintln!("Wrote {out_path}");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.get(1).map(String::as_str) == Some("--dissect") {
        let build_tag = args.get(2).map(String::as_str).unwrap_or("default");
        let open_json_path = args.get(3).map(String::as_str).unwrap_or("../fixtures/open_wikidata_like.bz2");
        let open_rle_path = args.get(4).map(String::as_str).unwrap_or("../fixtures/open_rle_moderate.bz2");
        let out_path = args.get(5).map(String::as_str).unwrap_or("../results/iter7_screen/org3_dissection_default.json");
        run_org3_dissection(build_tag, open_json_path, open_rle_path, out_path, Kernels::detect());
        return;
    }
    let build_tag = args.get(1).map(String::as_str).unwrap_or("default");
    let open_json_path = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("../fixtures/open_wikidata_like.bz2");
    let open_rle_path = args
        .get(3)
        .map(String::as_str)
        .unwrap_or("../fixtures/open_rle_moderate.bz2");
    let out_json_path = args
        .get(4)
        .map(String::as_str)
        .unwrap_or("../results/iter7_screen/vm_screen_default.json");

    let k = Kernels::detect();
    eprintln!("=== tour-summary-proto Persistent-Team VM Screen (build={build_tag}) ===");
    let bar2 = measure_spin_barrier_us(2, 200);
    let bar4 = measure_spin_barrier_us(4, 200);
    eprintln!("  Persistent SpinBarrier latency: K=2: {bar2:.2} us, K=4: {bar4:.2} us");

    let micro_json = run_monoid_microbench(build_tag);

    let mut open_screens = Vec::new();
    if std::path::Path::new(open_json_path).exists() {
        open_screens.push(screen_open_corpus("open_wikidata_like", open_json_path, build_tag, k));
    }
    if std::path::Path::new(open_rle_path).exists() {
        open_screens.push(screen_open_corpus("open_rle_moderate", open_rle_path, build_tag, k));
    }

    let repo_root = "../../../../";
    let nonopen_corpora = [
        ("text", format!("{repo_root}research/composition-probes/zero-memset-u9u10-i9/corpora/text.bz2"), 2),
        ("runs", format!("{repo_root}research/composition-probes/zero-memset-u9u10-i9/corpora/runs.bz2"), 1),
        ("pattern", format!("{repo_root}research/composition-probes/forward-slot4-parity-rescue-i9/corpora/pattern.bz2"), 2),
        ("records", format!("{repo_root}research/pooled-division/corpora/records.bz2"), 2),
        ("random", format!("{repo_root}research/pooled-division/corpora/random.bz2"), 2),
    ];
    let mut nonopen_screens = Vec::new();
    for (name, p, max_b) in &nonopen_corpora {
        if std::path::Path::new(p).exists() {
            nonopen_screens.push(screen_nonopen_corpus(name, p, *max_b, build_tag, k));
        }
    }

    let full_json = format!(
        "{{\n  \"build\": \"{build_tag}\",\n  \"spin_barrier_us\": {{\"K2\": {bar2:.3}, \"K4\": {bar4:.3}}},\n  \"monoid_microbench\": {micro_json},\n  \"open_screens\": [\n{}\n  ],\n  \"nonopen_screens\": [\n{}\n  ]\n}}\n",
        open_screens.join(",\n"),
        nonopen_screens.join(",\n")
    );
    if let Some(parent) = std::path::Path::new(out_json_path).parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(out_json_path, &full_json).expect("write json");
    eprintln!("\nWrote {out_json_path}");
}
