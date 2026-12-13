#![forbid(unsafe_code)]

//! Complete-decode evaluation of thick-span disclosure (`7f0f274b` / `aa2eacc9`) against
//! shipped `Open` on pinned `wikidata.bz2` (431 blocks; 233 large Open blocks timed).

mod corpora;
mod disclose;
mod guards;
mod open_kernel;

use corpora::{
    extract_blocks, load_or_build_wikidata_bz2, sha256_hex, time_s0_frontend, BlockCase,
};
use disclose::{DiscloseStats, InterfaceAudit, TsLinkedState, TsRefState};
use mibz2::Kernels;
use open_kernel::{Counts, Kernel, StageTimings};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Arm {
    Open16,
    TsRef16,
    TsFast16,
    TsLinked16,
    TsBTree16,
    Open4,
    TsLinked4,
    Open1,
    TsLinked1,
    Open0,
    TsLinked0Dfs,
    TsLinked0Memo,
}

impl Arm {
    const ALL: &'static [Arm] = &[
        Arm::Open16,
        Arm::TsRef16,
        Arm::TsFast16,
        Arm::TsLinked16,
        Arm::TsBTree16,
        Arm::Open4,
        Arm::TsLinked4,
        Arm::Open1,
        Arm::TsLinked1,
        Arm::Open0,
        Arm::TsLinked0Dfs,
        Arm::TsLinked0Memo,
    ];

    fn name(self) -> &'static str {
        match self {
            Arm::Open16 => "Open-16",
            Arm::TsRef16 => "TS-Ref-16",
            Arm::TsFast16 => "TS-Fast-16",
            Arm::TsLinked16 => "TS-Linked-16",
            Arm::TsBTree16 => "TS-BTree-16",
            Arm::Open4 => "Open-4",
            Arm::TsLinked4 => "TS-Linked-4",
            Arm::Open1 => "Open-1",
            Arm::TsLinked1 => "TS-Linked-1",
            Arm::Open0 => "Open-0",
            Arm::TsLinked0Dfs => "TS-Linked-0-DFS",
            Arm::TsLinked0Memo => "TS-Linked-0-Memo",
        }
    }

    fn limit(self) -> u32 {
        match self {
            Arm::Open16 | Arm::TsRef16 | Arm::TsFast16 | Arm::TsLinked16 | Arm::TsBTree16 => 16,
            Arm::Open4 | Arm::TsLinked4 => 4,
            Arm::Open1 | Arm::TsLinked1 => 1,
            Arm::Open0 | Arm::TsLinked0Dfs | Arm::TsLinked0Memo => 0,
        }
    }
}

struct BenchScratch {
    kernel: Kernel,
    ts_ref: TsRefState,
    ts_link: TsLinkedState,
    out: Vec<u8>,
    decoded: Vec<u8>,
}

impl Default for BenchScratch {
    fn default() -> Self {
        Self {
            kernel: Kernel::default(),
            ts_ref: TsRefState::default(),
            ts_link: TsLinkedState::default(),
            out: Vec::new(),
            decoded: Vec::new(),
        }
    }
}

fn run_arm_on_block(
    arm: Arm,
    blk: &BlockCase,
    sc: &mut BenchScratch,
    kernels: Kernels,
    check_exact: bool,
) -> (StageTimings, usize, disclose::A6bSubStage) {
    let limit = arm.limit();
    let (tm, crc, peak_bytes, sub) = match arm {
        Arm::Open16 | Arm::Open4 | Arm::Open1 | Arm::Open0 => {
            let (_st, tm, crc) = sc.kernel.run_open_timed(
                &blk.records,
                blk.injective,
                blk.n,
                blk.orig_ptr,
                limit,
                &mut sc.out,
                &mut sc.decoded,
                kernels,
            );
            let (prep, elim, emit) = sc.kernel.last_a6b_substage();
            let sub = disclose::A6bSubStage {
                sort_ns: prep,
                reset_ns: 0,
                loop_ns: elim,
                table_sort_ns: 0,
                emit_ns: emit,
            };
            (tm, crc, sc.kernel.allocated_bytes(), sub)
        }
        Arm::TsRef16 | Arm::TsFast16 => {
            let mut tm = StageTimings::default();
            let t0 = Instant::now();
            let (f, ns, heads, _first) = sc.kernel.pass1_for_disclose(
                &blk.records,
                blk.injective,
                blk.n as u32,
                blk.orig_ptr,
                16,
                &mut sc.out,
            );
            tm.a6a_ns = t0.elapsed().as_nanos() as u64;

            let t1 = Instant::now();
            let (cursors, _dst) = if arm == Arm::TsFast16 {
                sc.ts_ref
                    .run_fast_into_kernel(&mut sc.kernel, &f, ns, blk.n as u32)
                    .expect("ts_fast valid block")
            } else {
                sc.ts_ref
                    .run_into_kernel(&mut sc.kernel, &f, ns, blk.n as u32, false)
                    .expect("ts_ref valid block")
            };
            tm.a6b_ns = t1.elapsed().as_nanos() as u64;

            let mut cnt = Counts::default();
            let (a6c, a7, a8, crc) = sc.kernel.wire_and_walk_timed(
                &f,
                blk.n,
                &cursors,
                &heads,
                &mut sc.out,
                &mut sc.decoded,
                kernels,
                &mut cnt,
            );
            tm.a6c_ns = a6c;
            tm.a7_ns = a7;
            tm.a8_ns = a8;
            let mem = sc.kernel.allocated_bytes() + sc.ts_ref.allocated_bytes();
            (tm, crc, mem, sc.ts_ref.last_sub)
        }
        Arm::TsLinked16 | Arm::TsLinked4 | Arm::TsLinked1 => {
            let mut tm = StageTimings::default();
            let t0 = Instant::now();
            let (f, ns, heads, _first) = sc.kernel.pass1_for_disclose(
                &blk.records,
                blk.injective,
                blk.n as u32,
                blk.orig_ptr,
                limit,
                &mut sc.out,
            );
            tm.a6a_ns = t0.elapsed().as_nanos() as u64;

            let t1 = Instant::now();
            let (cursors, _dst) = sc
                .ts_link
                .run_linked_dense_into_kernel(&mut sc.kernel, &f, ns, blk.n as u32, false)
                .expect("ts_linked valid block");
            tm.a6b_ns = t1.elapsed().as_nanos() as u64;

            let mut cnt = Counts::default();
            let (a6c, a7, a8, crc) = sc.kernel.wire_and_walk_timed(
                &f,
                blk.n,
                &cursors,
                &heads,
                &mut sc.out,
                &mut sc.decoded,
                kernels,
                &mut cnt,
            );
            tm.a6c_ns = a6c;
            tm.a7_ns = a7;
            tm.a8_ns = a8;
            let mem = sc.kernel.allocated_bytes() + sc.ts_link.allocated_bytes_dense();
            (tm, crc, mem, sc.ts_link.last_sub)
        }
        Arm::TsBTree16 => {
            let mut tm = StageTimings::default();
            let t0 = Instant::now();
            let (f, ns, heads, _first) = sc.kernel.pass1_for_disclose(
                &blk.records,
                blk.injective,
                blk.n as u32,
                blk.orig_ptr,
                16,
                &mut sc.out,
            );
            tm.a6a_ns = t0.elapsed().as_nanos() as u64;

            let t1 = Instant::now();
            let (cursors, _dst) = sc
                .ts_link
                .run_linked_btree_into_kernel(&mut sc.kernel, &f, ns, blk.n as u32)
                .expect("ts_btree valid block");
            tm.a6b_ns = t1.elapsed().as_nanos() as u64;

            let mut cnt = Counts::default();
            let (a6c, a7, a8, crc) = sc.kernel.wire_and_walk_timed(
                &f,
                blk.n,
                &cursors,
                &heads,
                &mut sc.out,
                &mut sc.decoded,
                kernels,
                &mut cnt,
            );
            tm.a6c_ns = a6c;
            tm.a7_ns = a7;
            tm.a8_ns = a8;
            let mem = sc.kernel.allocated_bytes() + sc.ts_link.allocated_bytes_btree();
            (tm, crc, mem, sc.ts_link.last_sub)
        }
        Arm::TsLinked0Dfs | Arm::TsLinked0Memo => {
            let memo = arm == Arm::TsLinked0Memo;
            let (_dst, tm, crc) = sc
                .ts_link
                .run_limit0_timed(
                    &mut sc.kernel,
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    memo,
                    &mut sc.out,
                    &mut sc.decoded,
                    kernels,
                )
                .expect("ts_linked limit0 valid block");
            let mem = sc.kernel.allocated_bytes() + sc.ts_link.allocated_bytes_limit0();
            (tm, crc, mem, disclose::A6bSubStage::default())
        }
    };

    if check_exact {
        assert_eq!(
            crc,
            Some(blk.crc),
            "CRC mismatch on block {} arm {}",
            blk.index,
            arm.name()
        );
        let digest = sha256_hex(&sc.out);
        assert_eq!(
            digest,
            blk.expected_ibwt_sha256,
            "BWT byte digest mismatch on block {} arm {}",
            blk.index,
            arm.name()
        );
    }
    (tm, peak_bytes, sub)
}

fn run_verification(blocks: &[BlockCase], out_dir: &Path) {
    let kernels = Kernels::detect();
    let guard_summary = guards::run_all_guards();
    eprintln!("{guard_summary}");

    let mut sc_open = BenchScratch::default();
    let mut sc_arm = BenchScratch::default();

    // 1. Full 431-block exactness across ALL 11 arms
    for &arm in Arm::ALL {
        for blk in blocks {
            run_arm_on_block(arm, blk, &mut sc_arm, kernels, true);
        }
        eprintln!("PASS 431/431 exact BWT+CRC: {}", arm.name());
    }

    // 2. Band-for-band structural identity on all 431 blocks at LIMIT=16, 4, 1
    for &(open_arm, ts_arm) in &[
        (Arm::Open16, Arm::TsRef16),
        (Arm::Open16, Arm::TsFast16),
        (Arm::Open16, Arm::TsLinked16),
        (Arm::Open16, Arm::TsBTree16),
        (Arm::Open4, Arm::TsLinked4),
        (Arm::Open1, Arm::TsLinked1),
    ] {
        for blk in blocks {
            run_arm_on_block(open_arm, blk, &mut sc_open, kernels, false);
            run_arm_on_block(ts_arm, blk, &mut sc_arm, kernels, false);
            let b_open = sc_open.kernel.export_spelled_bands();
            let b_ts = sc_arm.kernel.export_spelled_bands();
            assert_eq!(
                b_open,
                b_ts,
                "band-for-band mismatch on block {} ({} vs {})",
                blk.index,
                open_arm.name(),
                ts_arm.name()
            );
        }
        eprintln!(
            "PASS 431/431 band-for-band identity: {} == {}",
            open_arm.name(),
            ts_arm.name()
        );
    }

    let report = format!(
        "{guard_summary}\nPASS 431/431 exact BWT+CRC on all {} arms\nPASS 431/431 band-for-band identity on TS-Ref-16, TS-Fast-16, TS-Linked-{{16,4,1}}, TS-BTree-16 vs matched Open\n",
        Arm::ALL.len()
    );
    fs::write(out_dir.join("guards.txt"), report).expect("write guards.txt");
}

fn run_audit(blocks: &[BlockCase], out_dir: &Path) {
    let kernels = Kernels::detect();
    let large: Vec<&BlockCase> = blocks.iter().filter(|b| b.is_large).collect();
    assert_eq!(large.len(), 233, "expected 233 large Wikidata blocks");

    let mut sc = BenchScratch::default();
    let mut tsv = String::from(
        "limit\tblocks\ttotal_n\topen_steps\topen_rules\tstrips\tretained\tbands\tempty_bands\tjoins\tbinary_rules\tlive_rules\tshared_rules\tsplits\ttrim_splits\tunit_joins\tsingle_join_strips\tfeedback_joins\tfeedback_strips\tmax_joins_strip\tref_prev_calls\tref_probes\tlinked_prev_calls\tlinked_probes\tdistinct_band_bytes\texpanded_thick_bytes\tband_dfs_visits\toutput_dfs_visits\tinline_bands\tlong_bands\tinline_band_bytes\tlong_band_bytes\n",
    );

    for &limit in &[16u32, 4u32, 1u32, 0u32] {
        let mut open_steps = 0usize;
        let mut open_rules = 0usize;
        let mut ref_prev = 0usize;
        let mut ref_probes = 0usize;
        let mut linked_st = DiscloseStats::default();
        let mut audit_tot = InterfaceAudit::default();
        let mut total_n = 0u64;

        for blk in &large {
            total_n += blk.n as u64;
            // Open counts
            let (oc, _, _) = sc.kernel.run_open_timed(
                &blk.records,
                blk.injective,
                blk.n,
                blk.orig_ptr,
                limit,
                &mut sc.out,
                &mut sc.decoded,
                kernels,
            );
            open_steps += oc.steps;
            open_rules += oc.rules;

            // TS-Ref probe counts (at LIMIT=16; also at 4/1/0 for completeness)
            let (f, ns, _heads, _first) = sc.kernel.pass1_for_disclose(
                &blk.records,
                blk.injective,
                blk.n as u32,
                blk.orig_ptr,
                limit,
                &mut sc.out,
            );
            if limit == 16 {
                let (_, rst) = sc
                    .ts_ref
                    .run_into_kernel(&mut sc.kernel, &f, ns, blk.n as u32, true)
                    .expect("ts_ref audit");
                ref_prev += rst.prev_calls;
                ref_probes += rst.bitmap_probes;
            }
            // Linked binary SLP + exact unexpanded interface audit
            let (_, lst) = sc
                .ts_link
                .build_binary_slp_linked(&sc.kernel.edges, ns, blk.n as u32, f.m, true)
                .expect("ts_linked audit");
            let ia = sc.ts_link.audit_current_interface(blk.n as u32, &lst);
            linked_st.strips += lst.strips;
            linked_st.retained += lst.retained;
            linked_st.bands += lst.bands;
            linked_st.empty_bands += lst.empty_bands;
            linked_st.joins += lst.joins;
            linked_st.binary_products += lst.binary_products;
            linked_st.splits += lst.splits;
            linked_st.trim_splits += lst.trim_splits;
            linked_st.unit_joins += lst.unit_joins;
            linked_st.single_join_strips += lst.single_join_strips;
            linked_st.feedback_joins += lst.feedback_joins;
            linked_st.feedback_strips += lst.feedback_strips;
            linked_st.max_joins_strip = linked_st.max_joins_strip.max(lst.max_joins_strip);
            linked_st.prev_calls += lst.prev_calls;
            linked_st.bitmap_probes += lst.bitmap_probes;
            audit_tot.add_assign(ia);
        }

        // Exact aa2eacc9 replication assertions!
        if limit == 16 {
            assert_eq!(linked_st.strips, 755_021);
            assert_eq!(linked_st.retained, 26_567_581);
            assert_eq!(linked_st.bands, 816_102);
            assert_eq!(linked_st.joins, 865_946);
            assert_eq!(linked_st.binary_products, 1_052_153);
            assert_eq!(linked_st.feedback_strips, 4);
            assert_eq!(ref_prev, 3_241_934);
            assert_eq!(ref_probes, 8_299_426);
            assert_eq!(linked_st.prev_calls, 2 * 755_021);
            assert_eq!(open_steps, 2_668_970);
            assert_eq!(open_rules, 1_647_746);
            eprintln!("PASS exact aa2eacc9 LIMIT=16 count replication (all 11 totals exact!)");
        } else if limit == 0 {
            assert_eq!(linked_st.strips, 15_141_385);
            assert_eq!(linked_st.retained, 233);
            assert_eq!(linked_st.bands, 233);
            assert_eq!(linked_st.joins, 15_886_785);
            assert_eq!(linked_st.binary_products, 19_387_720);
            assert_eq!(linked_st.feedback_strips, 79);
            eprintln!("PASS exact aa2eacc9 LIMIT=0 count replication (all 6 totals exact!)");
        }

        tsv.push_str(&format!(
            "{limit}\t{}\t{total_n}\t{open_steps}\t{open_rules}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{ref_prev}\t{ref_probes}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            large.len(),
            linked_st.strips,
            linked_st.retained,
            linked_st.bands,
            linked_st.empty_bands,
            linked_st.joins,
            linked_st.binary_products,
            audit_tot.live_binary_rules,
            audit_tot.shared_binary_rules,
            linked_st.splits,
            linked_st.trim_splits,
            linked_st.unit_joins,
            linked_st.single_join_strips,
            linked_st.feedback_joins,
            linked_st.feedback_strips,
            linked_st.max_joins_strip,
            linked_st.prev_calls,
            linked_st.bitmap_probes,
            audit_tot.distinct_band_bytes,
            audit_tot.total_expanded_thick_bytes,
            audit_tot.band_dfs_rule_visits,
            audit_tot.output_dfs_rule_visits,
            audit_tot.inline_bands,
            audit_tot.long_bands,
            audit_tot.inline_band_bytes,
            audit_tot.long_band_bytes,
        ));
    }

    fs::write(out_dir.join("audit.tsv"), tsv).expect("write audit.tsv");
    eprintln!("Wrote data/audit.tsv");
}

fn median_f64(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn run_bench(bz2: &[u8], blocks: &[BlockCase], repeats: usize, out_dir: &Path) {
    let kernels = Kernels::detect();
    let large: Vec<&BlockCase> = blocks.iter().filter(|b| b.is_large).collect();
    assert_eq!(large.len(), 233);

    // One independent scratch per arm so peak allocation is clean & measured per arm!
    let mut scratches: BTreeMap<Arm, BenchScratch> = Arm::ALL
        .iter()
        .map(|&a| (a, BenchScratch::default()))
        .collect();

    let mut tsv = String::from(
        "repeat\tarm\tlimit\ts0_ms\ta6a_ms\ta6b_ms\ta6c_ms\ta7_ms\ta8_ms\tce_ms\tcer_ms\tfull_ms\tpeak_scratch_bytes\n",
    );
    let mut dissect_tsv = String::from(
        "repeat\tarm\tlimit\tprep_or_sort_ms\tdir_reset_ms\telim_or_loop_ms\ttable_sort_ms\tband_emit_ms\ta6b_ms\n",
    );

    let mut by_arm: BTreeMap<Arm, Vec<(StageTimings, u64, usize, disclose::A6bSubStage)>> =
        BTreeMap::new();

    // Repeat 0 = warm-up; repeats 1..=repeats = timed interleaved
    for rep in 0..=repeats {
        let s0_ns = time_s0_frontend(bz2, &large);
        let order: Vec<Arm> = if rep % 2 == 0 {
            Arm::ALL.to_vec()
        } else {
            Arm::ALL.iter().rev().copied().collect()
        };
        for arm in order {
            let sc = scratches.get_mut(&arm).unwrap();
            let mut sum = StageTimings::default();
            let mut sub_sum = disclose::A6bSubStage::default();
            let mut peak = 0usize;
            for blk in &large {
                let (tm, mem, sub) = run_arm_on_block(arm, blk, sc, kernels, false);
                sum.add_assign(tm);
                sub_sum.add_assign(sub);
                peak = peak.max(mem);
            }
            if rep == 0 {
                continue;
            }
            let ms = |ns: u64| ns as f64 / 1e6;
            let s0_ms = ms(s0_ns);
            let a6a = ms(sum.a6a_ns);
            let a6b = ms(sum.a6b_ns);
            let a6c = ms(sum.a6c_ns);
            let a7 = ms(sum.a7_ns);
            let a8 = ms(sum.a8_ns);
            let ce = ms(sum.ce_ns());
            let cer = ms(sum.total_ns());
            let full = s0_ms + cer;
            tsv.push_str(&format!(
                "{rep}\t{}\t{}\t{s0_ms:.3}\t{a6a:.3}\t{a6b:.3}\t{a6c:.3}\t{a7:.3}\t{a8:.3}\t{ce:.3}\t{cer:.3}\t{full:.3}\t{peak}\n",
                arm.name(),
                arm.limit(),
            ));
            dissect_tsv.push_str(&format!(
                "{rep}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{a6b:.3}\n",
                arm.name(),
                arm.limit(),
                ms(sub_sum.sort_ns),
                ms(sub_sum.reset_ns),
                ms(sub_sum.loop_ns),
                ms(sub_sum.table_sort_ns),
                ms(sub_sum.emit_ns),
            ));
            by_arm
                .entry(arm)
                .or_default()
                .push((sum, s0_ns, peak, sub_sum));
        }
        if rep == 0 {
            eprintln!("Warm-up repeat complete");
        } else {
            eprintln!("Timed repeat {rep}/{repeats} complete");
        }
    }

    fs::write(out_dir.join("bench.tsv"), tsv).expect("write bench.tsv");
    fs::write(out_dir.join("dissect.tsv"), dissect_tsv).expect("write dissect.tsv");

    // Print and save concise median summary table
    let mut summary = String::new();
    let open16_rows = &by_arm[&Arm::Open16];
    let open16_a6b = median_f64(
        open16_rows
            .iter()
            .map(|r| r.0.a6b_ns as f64 / 1e6)
            .collect(),
    );
    let open16_ce = median_f64(
        open16_rows
            .iter()
            .map(|r| r.0.ce_ns() as f64 / 1e6)
            .collect(),
    );
    let open16_cer = median_f64(
        open16_rows
            .iter()
            .map(|r| r.0.total_ns() as f64 / 1e6)
            .collect(),
    );
    let s0_med = median_f64(open16_rows.iter().map(|r| r.1 as f64 / 1e6).collect());

    summary.push_str(&format!(
        "233 large Wikidata blocks (209,697,662 BWT rows), {repeats} interleaved repeats, shared S0 median = {s0_med:.2} ms\n\n"
    ));
    summary.push_str(&format!(
        "{:<18} {:>7} {:>7} {:>7} {:>7} {:>7} {:>8} {:>8} {:>7} {:>7} {:>7} {:>9}\n",
        "Arm",
        "A6a",
        "A6b",
        "A6c",
        "A7",
        "A8",
        "C+E",
        "C+E+R",
        "A6b/O16",
        "CE/O16",
        "spread",
        "ScratchKB"
    ));
    for &arm in Arm::ALL {
        let rows = &by_arm[&arm];
        let a6a = median_f64(rows.iter().map(|r| r.0.a6a_ns as f64 / 1e6).collect());
        let a6b = median_f64(rows.iter().map(|r| r.0.a6b_ns as f64 / 1e6).collect());
        let a6c = median_f64(rows.iter().map(|r| r.0.a6c_ns as f64 / 1e6).collect());
        let a7 = median_f64(rows.iter().map(|r| r.0.a7_ns as f64 / 1e6).collect());
        let a8 = median_f64(rows.iter().map(|r| r.0.a8_ns as f64 / 1e6).collect());
        let ces: Vec<f64> = rows.iter().map(|r| r.0.ce_ns() as f64 / 1e6).collect();
        let ce = median_f64(ces.clone());
        let cer = median_f64(rows.iter().map(|r| r.0.total_ns() as f64 / 1e6).collect());
        let min_ce = ces.iter().copied().fold(f64::INFINITY, f64::min);
        let max_ce = ces.iter().copied().fold(0.0f64, f64::max);
        let spread = max_ce / min_ce;
        let peak_kb = rows.iter().map(|r| r.2).max().unwrap_or(0) as f64 / 1024.0;
        summary.push_str(&format!(
            "{:<18} {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>8.2} {:>8.2} {:>6.2}x {:>6.2}x {:>7.3} {:>9.1}\n",
            arm.name(),
            a6a,
            a6b,
            a6c,
            a7,
            a8,
            ce,
            cer,
            a6b / open16_a6b,
            ce / open16_ce,
            spread,
            peak_kb
        ));
    }
    summary.push_str("\nA6b sub-stage medians (ms):\n");
    summary.push_str(&format!(
        "{:<18} {:>10} {:>10} {:>11} {:>10} {:>10} {:>8}\n",
        "Arm", "Prep/Sort", "DirReset", "Elim/Loop", "TableSort", "BandEmit", "A6b"
    ));
    for &arm in Arm::ALL {
        if matches!(arm, Arm::TsLinked0Dfs | Arm::TsLinked0Memo) {
            continue;
        }
        let rows = &by_arm[&arm];
        let s1 = median_f64(rows.iter().map(|r| r.3.sort_ns as f64 / 1e6).collect());
        let s2 = median_f64(rows.iter().map(|r| r.3.reset_ns as f64 / 1e6).collect());
        let s3 = median_f64(rows.iter().map(|r| r.3.loop_ns as f64 / 1e6).collect());
        let s4 = median_f64(
            rows.iter()
                .map(|r| r.3.table_sort_ns as f64 / 1e6)
                .collect(),
        );
        let s5 = median_f64(rows.iter().map(|r| r.3.emit_ns as f64 / 1e6).collect());
        let a6b = median_f64(rows.iter().map(|r| r.0.a6b_ns as f64 / 1e6).collect());
        summary.push_str(&format!(
            "{:<18} {:>10.2} {:>10.2} {:>11.2} {:>10.2} {:>10.2} {:>8.2}\n",
            arm.name(),
            s1,
            s2,
            s3,
            s4,
            s5,
            a6b
        ));
    }
    summary.push_str(&format!(
        "\nReference Open-16 medians: A6b={open16_a6b:.2} ms, C+E={open16_ce:.2} ms, C+E+R={open16_cer:.2} ms, Full(S0+C+E+R)={:.2} ms\n",
        s0_med + open16_cer
    ));
    eprintln!("\n{summary}");
    fs::write(out_dir.join("summary.txt"), summary).expect("write summary.txt");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("all");
    let windows_dir = PathBuf::from(
        args.get(2)
            .cloned()
            .unwrap_or_else(|| "../../../target/wikidata-windows".to_string()),
    );
    let cache_path = PathBuf::from(
        args.get(3)
            .cloned()
            .unwrap_or_else(|| "../../../target/wikidata.bz2".to_string()),
    );
    let out_dir = PathBuf::from("data");
    fs::create_dir_all(&out_dir).expect("mkdir data");

    let bz2 = load_or_build_wikidata_bz2(&windows_dir, &cache_path);
    let blocks = extract_blocks(&bz2);
    let n_large = blocks.iter().filter(|b| b.is_large).count();
    let n_open = blocks.iter().filter(|b| b.open_admitted).count();
    eprintln!(
        "Loaded {} wikidata blocks (large={}, open_admitted={}, total_n={})",
        blocks.len(),
        n_large,
        n_open,
        blocks.iter().map(|b| b.n).sum::<usize>()
    );

    match cmd {
        "verify" => run_verification(&blocks, &out_dir),
        "audit" => run_audit(&blocks, &out_dir),
        "bench" => run_bench(&bz2, &blocks, 5, &out_dir),
        "all" => {
            run_verification(&blocks, &out_dir);
            run_audit(&blocks, &out_dir);
            run_bench(&bz2, &blocks, 5, &out_dir);
        }
        _ => panic!("usage: thick-span-disclosure-complete-decode [verify|audit|bench|all] [windows_dir] [cache_bz2]"),
    }
}
