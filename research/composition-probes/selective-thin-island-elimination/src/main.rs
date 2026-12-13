#![forbid(unsafe_code)]

use mibz2::{
    crc::crc32,
    rle::unrle,
    runs::{front, Runs},
    Kernels,
};
use selective_thin_island_elimination::{
    fold_u64,
    open_engine::{EngineStats, Policy, SelectiveOpenEngine},
    scan_streams, thread_cpu_ns, CpuClock, IslandTape,
};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

struct PreparedBlock {
    records: Vec<u16>,
    n: usize,
    orig_ptr: u32,
    crc: u32,
    stream_end: Option<u32>,
    is_large_open: bool,
    has_rle1_quartet: bool,
}

fn all_policies() -> Vec<Policy> {
    vec![
        Policy::Uniform(32),
        Policy::Uniform(16),
        Policy::Uniform(8),
        Policy::Uniform(4),
        Policy::Uniform(2),
        Policy::Uniform(1),
        Policy::FThin { base: 32, min_w: 17 },
        Policy::Iso { base: 32, min_w: 17 },
        Policy::FThin { base: 32, min_w: 8 },
        Policy::FThin { base: 16, min_w: 8 },
        Policy::Iso { base: 16, min_w: 8 },
        Policy::FThin { base: 16, min_w: 4 },
        Policy::Iso { base: 16, min_w: 4 },
        Policy::FThin { base: 16, min_w: 2 },
        Policy::NonShatter {
            base: 16,
            min_w: 2,
            max_thick_w: 64,
        },
        Policy::SplitBudget {
            base: 16,
            min_w: 2,
            max_splits: 1,
        },
        Policy::Iso { base: 16, min_w: 1 },
        Policy::FThin { base: 16, min_w: 1 },
        Policy::LThin { base: 16, min_w: 1 },
        Policy::FThin { base: 8, min_w: 1 },
    ]
}

fn timed_policies() -> Vec<Policy> {
    vec![
        Policy::Uniform(32),
        Policy::Uniform(16),
        Policy::Uniform(8),
        Policy::Uniform(4),
        Policy::Uniform(2),
        Policy::Uniform(1),
        Policy::FThin { base: 32, min_w: 17 },
        Policy::Iso { base: 32, min_w: 17 },
        Policy::FThin { base: 32, min_w: 8 },
        Policy::FThin { base: 16, min_w: 8 },
        Policy::FThin { base: 16, min_w: 4 },
        Policy::Iso { base: 16, min_w: 4 },
        Policy::FThin { base: 16, min_w: 2 },
        Policy::Iso { base: 16, min_w: 1 },
        Policy::FThin { base: 16, min_w: 1 },
        Policy::LThin { base: 16, min_w: 1 },
        Policy::FThin { base: 8, min_w: 1 },
    ]
}

#[derive(Default)]
struct AggStats {
    blocks: usize,
    n_sum: usize,
    runs: usize,
    base_thick: usize,
    promoted_runs: usize,
    promoted_rows: usize,
    strips: usize,
    retained: usize,
    open_nodes: usize,
    steps: usize,
    rules: usize,
    bands: usize,
    dict_words: usize,
    non_literal_bands: usize,
    one_use_bands: usize,
    unit_work: usize,
    thick_area: usize,
    spelling_bytes: usize,
    longest_word: usize,
    wide_blocks: usize,
    used_4lane_blocks: usize,
    promoted_f_splits: usize,
    promoted_l_overlaps: usize,
    select_ns: u64,
    endpoint_ns: u64,
    wire_ns: u64,
    walk_ns: u64,
    unrle_ns: u64,
    crc_ns: u64,
    fold_ns: u64,
}

impl AggStats {
    fn add(&mut self, s: &EngineStats, unrle_ns: u64, crc_ns: u64, fold_ns: u64) {
        self.blocks += 1;
        self.n_sum += s.n;
        self.runs += s.runs;
        self.base_thick += s.base_thick;
        self.promoted_runs += s.promoted_runs;
        self.promoted_rows += s.promoted_rows;
        self.strips += s.strips;
        self.retained += s.retained;
        self.open_nodes += s.open_nodes;
        self.steps += s.steps;
        self.rules += s.rules;
        self.bands += s.bands;
        self.dict_words += s.dict_words;
        self.non_literal_bands += s.non_literal_bands;
        self.one_use_bands += s.one_use_bands;
        self.unit_work += s.unit_work;
        self.thick_area += s.thick_area;
        self.spelling_bytes += s.spelling_bytes;
        self.longest_word = self.longest_word.max(s.longest_word);
        self.wide_blocks += usize::from(s.wide_edges);
        self.used_4lane_blocks += usize::from(s.used_4lane);
        self.promoted_f_splits += s.promoted_f_splits;
        self.promoted_l_overlaps += s.promoted_l_overlaps;
        self.select_ns += s.select_ns;
        self.endpoint_ns += s.endpoint_ns;
        self.wire_ns += s.wire_ns;
        self.walk_ns += s.walk_ns;
        self.unrle_ns += unrle_ns;
        self.crc_ns += crc_ns;
        self.fold_ns += fold_ns;
    }
}

fn eval_policy_pass(
    blocks: &[PreparedBlock],
    policy: Policy,
    eng: &mut SelectiveOpenEngine,
    kernels: Kernels,
    reference: Option<&[u8]>,
    mut stage_clock: Option<&mut CpuClock>,
    skip_zero_quartet_rle: bool,
    pre_buf: &mut Vec<u8>,
    post_buf: &mut Vec<u8>,
) -> (u64, u64, usize, u64, AggStats, AggStats) {
    let cpu0 = thread_cpu_ns();
    let wall0 = Instant::now();
    let mut agg_all = AggStats::default();
    let mut agg_233 = AggStats::default();
    let mut total_bytes = 0usize;
    let mut fold = 0u64;
    let mut combined = 0u32;

    for blk in blocks {
        let st = eng.invert_records_timed(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            policy,
            pre_buf,
            stage_clock.as_deref_mut(),
        );
        let t_u0 = stage_clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);
        let final_slice: &[u8] = if skip_zero_quartet_rle && !blk.has_rle1_quartet {
            pre_buf.as_slice()
        } else {
            post_buf.clear();
            unrle(pre_buf, post_buf, kernels).unwrap();
            post_buf.as_slice()
        };
        let t_c0 = stage_clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);
        let c = crc32(final_slice, kernels);
        assert_eq!(c, blk.crc, "CRC mismatch under policy {:?}", policy);
        let t_f0 = stage_clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);

        combined = combined.rotate_left(1) ^ c;
        if let Some(end_crc) = blk.stream_end {
            assert_eq!(combined, end_crc, "combined stream CRC mismatch");
            combined = 0;
        }
        if let Some(ref_raw) = reference {
            assert_eq!(
                final_slice,
                &ref_raw[total_bytes..total_bytes + final_slice.len()],
                "byte mismatch at offset {total_bytes} under policy {:?}",
                policy
            );
        }
        fold = fold_u64(fold, std::hint::black_box(final_slice));
        let t_f1 = stage_clock.as_deref_mut().map(CpuClock::now_ns).unwrap_or(0);
        total_bytes += final_slice.len();

        let unrle_ns = t_c0.saturating_sub(t_u0);
        let crc_ns = t_f0.saturating_sub(t_c0);
        let fold_ns = t_f1.saturating_sub(t_f0);
        agg_all.add(&st, unrle_ns, crc_ns, fold_ns);
        if blk.is_large_open {
            agg_233.add(&st, unrle_ns, crc_ns, fold_ns);
        }
    }
    assert_eq!(combined, 0);
    let wall_ns = wall0.elapsed().as_nanos() as u64;
    let cpu_ns = thread_cpu_ns() - cpu0;
    (cpu_ns, wall_ns, total_bytes, fold, agg_all, agg_233)
}

fn has_quartet(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i + 3 < bytes.len() {
        let a = bytes[i];
        if bytes[i + 1] == a && bytes[i + 2] == a && bytes[i + 3] == a {
            return true;
        }
        i += 1;
    }
    false
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus_path = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("corpora/wikidata.bz2");
    let out_dir = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("research/composition-probes/selective-thin-island-elimination/results");
    let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
    let skip_refs = args.iter().any(|a| a == "--skip-refs");

    fs::create_dir_all(out_dir).expect("create results dir");
    let data = fs::read(corpus_path).expect("read corpus");
    let kernels = Kernels::detect();

    // Ground-truth reference decode via shipped `mibz2::decode`.
    let ref_raw = mibz2::decode(&data).expect("shipped mibz2::decode");
    assert_eq!(ref_raw.len(), 209_700_196);

    // Prepare blocks via paid Huffman + SIMD MTF-to-Runs (`block::read_item` + `runs::front`).
    let mut blocks = Vec::new();
    let mut ends = Vec::new();
    let mut runs_scratch = Runs::default();
    let mut clk = CpuClock::open();
    let mut read_item_cpu_ns = 0u64;
    let mut mtf_front_cpu_ns = 0u64;
    {
        let mut pos = 0usize;
        while pos < data.len() {
            assert_eq!(&data[pos..pos + 3], b"BZh");
            let level = u32::from(data[pos + 3] - b'0');
            let mut br = mibz2::bits::Bits::at(&data, 8 * (pos as u64 + 4));
            let mut syms = Vec::new();
            loop {
                let t0 = clk.now_ns();
                let item = mibz2::block::read_item(&mut br, level, syms).unwrap();
                let t1 = clk.now_ns();
                read_item_cpu_ns += t1 - t0;
                match item {
                    mibz2::block::Item::Block(b) => {
                        let n = front(&b, &mut runs_scratch, kernels).unwrap();
                        let t2 = clk.now_ns();
                        mtf_front_cpu_ns += t2 - t1;
                        let recs = runs_scratch.records().to_vec();
                        blocks.push(PreparedBlock {
                            records: recs,
                            n,
                            orig_ptr: b.orig_ptr,
                            crc: b.crc,
                            stream_end: None,
                            is_large_open: n > 500_000,
                            has_rle1_quartet: true, // set accurately during first parity pass
                        });
                        syms = b.syms;
                        syms.clear();
                    }
                    mibz2::block::Item::End(crc) => {
                        ends.push((blocks.len(), crc));
                        break;
                    }
                }
            }
            pos = br.bit_pos().div_ceil(8) as usize;
        }
    }
    for (idx, crc) in ends {
        blocks[idx - 1].stream_end = Some(crc);
    }
    assert_eq!(blocks.len(), 431);
    assert_eq!(blocks.iter().filter(|b| b.is_large_open).count(), 233);

    // Measure warm paid scan+MTF_front and shipped mibz2::decode.
    let mut scan_mtf_cpus = Vec::new();
    let mut shipped_cpus = Vec::new();
    for r in 0..=rounds {
        let c0 = thread_cpu_ns();
        scan_streams(
            &data,
            |b| {
                let n = front(b, &mut runs_scratch, kernels).unwrap();
                std::hint::black_box(n);
            },
            |crc| {
                std::hint::black_box(crc);
            },
        );
        let c_sm = thread_cpu_ns() - c0;

        let c1 = thread_cpu_ns();
        let dec = mibz2::decode(&data).unwrap();
        assert_eq!(dec.len(), 209_700_196);
        let c_ship = thread_cpu_ns() - c1;

        if r > 0 {
            scan_mtf_cpus.push(c_sm);
            shipped_cpus.push(c_ship);
        }
    }
    scan_mtf_cpus.sort_unstable();
    shipped_cpus.sort_unstable();
    let scan_mtf_med_ms = scan_mtf_cpus[rounds / 2] as f64 / 1e6;
    let shipped_med_ms = shipped_cpus[rounds / 2] as f64 / 1e6;
    eprintln!(
        "Paid warm medians (n={rounds}): scan+MTF={scan_mtf_med_ms:.2}ms (read_item={:.1}, front={:.1}) | shipped mibz2::decode={shipped_med_ms:.2}ms",
        read_item_cpu_ns as f64 / 1e6,
        mtf_front_cpu_ns as f64 / 1e6,
    );

    // Reference fold + exact quartet flags + optional Ref-Supplied-Island-C timing.
    let mut eng = SelectiveOpenEngine::new();
    let mut pre_buf = Vec::with_capacity(900_000 + 32);
    let mut post_buf = Vec::with_capacity(900_000 + 32);
    let mut ref_fold = 0u64;
    let mut zero_quartet_blocks = 0usize;
    let mut zero_quartet_bytes = 0usize;
    {
        let mut total = 0usize;
        for blk in &mut blocks {
            eng.invert_records(&blk.records, blk.n, blk.orig_ptr, Policy::Uniform(16), &mut pre_buf);
            blk.has_rle1_quartet = has_quartet(&pre_buf);
            if !blk.has_rle1_quartet {
                zero_quartet_blocks += 1;
                zero_quartet_bytes += pre_buf.len();
            }
            post_buf.clear();
            unrle(&pre_buf, &mut post_buf, kernels).unwrap();
            assert_eq!(
                post_buf.as_slice(),
                &ref_raw[total..total + post_buf.len()]
            );
            ref_fold = fold_u64(ref_fold, &post_buf);
            total += post_buf.len();
        }
        assert_eq!(total, 209_700_196);
    }
    eprintln!(
        "Zero-quartet blocks: {zero_quartet_blocks}/431 ({zero_quartet_bytes} B = {:.1}% of 209.7 MB), ref_fold={ref_fold}",
        100.0 * zero_quartet_bytes as f64 / 209_700_196.0
    );

    if !skip_refs {
        let (island_tapes, island_acq) = IslandTape::build_all(&data);
        let mut island_eval_cpus = Vec::new();
        let mut island_eval_walls = Vec::new();
        let mut island_out = Vec::new();
        for r in 0..=rounds {
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            let mut total = 0usize;
            let mut fold = 0u64;
            let mut combined = 0u32;
            for t in &island_tapes {
                t.eval_direct(&mut island_out);
                let c = crc32(&island_out, kernels);
                assert_eq!(c, t.crc);
                combined = combined.rotate_left(1) ^ c;
                if let Some(end_crc) = t.end {
                    assert_eq!(combined, end_crc);
                    combined = 0;
                }
                if r == 0 {
                    assert_eq!(
                        island_out.as_slice(),
                        &ref_raw[total..total + island_out.len()]
                    );
                }
                fold = fold_u64(fold, std::hint::black_box(&island_out));
                total += island_out.len();
            }
            assert_eq!((total, combined, fold), (209_700_196, 0, ref_fold));
            if r > 0 {
                island_eval_cpus.push(thread_cpu_ns() - c0);
                island_eval_walls.push(w0.elapsed().as_nanos() as u64);
            }
        }
        island_eval_cpus.sort_unstable();
        island_eval_walls.sort_unstable();
        let acq_cpu_total = island_acq.dense_cpu_ms
            + island_acq.tape_cpu_ms
            + island_acq.classify_cpu_ms
            + island_acq.split_cpu_ms;
        eprintln!(
            "Ref-Supplied-Island-C: acquire_cpu={acq_cpu_total:.2}ms (dense={:.1}, tape={:.1}, classify={:.1}, split={:.1}), prog={:.2}MB, eval_cpu={:.2}ms [{:.2},{:.2}]",
            island_acq.dense_cpu_ms,
            island_acq.tape_cpu_ms,
            island_acq.classify_cpu_ms,
            island_acq.split_cpu_ms,
            island_acq.total_logical_bytes as f64 / 1e6,
            island_eval_cpus[rounds / 2] as f64 / 1e6,
            island_eval_cpus[0] as f64 / 1e6,
            island_eval_cpus[rounds - 1] as f64 / 1e6,
        );
        let mut ref_file = File::create(Path::new(out_dir).join("references.tsv")).unwrap();
        writeln!(ref_file, "metric\tvalue").unwrap();
        writeln!(ref_file, "scan_mtf_cpu_med_ms\t{scan_mtf_med_ms:.3}").unwrap();
        writeln!(
            ref_file,
            "scan_read_item_cpu_ms\t{:.3}",
            read_item_cpu_ns as f64 / 1e6
        )
        .unwrap();
        writeln!(
            ref_file,
            "scan_mtf_front_cpu_ms\t{:.3}",
            mtf_front_cpu_ns as f64 / 1e6
        )
        .unwrap();
        writeln!(ref_file, "shipped_mibz2_cpu_med_ms\t{shipped_med_ms:.3}").unwrap();
        writeln!(ref_file, "zero_quartet_blocks\t{zero_quartet_blocks}").unwrap();
        writeln!(ref_file, "zero_quartet_bytes\t{zero_quartet_bytes}").unwrap();
        writeln!(ref_file, "island_c_acquire_cpu_total_ms\t{acq_cpu_total:.3}").unwrap();
        writeln!(
            ref_file,
            "island_c_acquire_dense_cpu_ms\t{:.3}",
            island_acq.dense_cpu_ms
        )
        .unwrap();
        writeln!(
            ref_file,
            "island_c_acquire_tape_cpu_ms\t{:.3}",
            island_acq.tape_cpu_ms
        )
        .unwrap();
        writeln!(
            ref_file,
            "island_c_acquire_classify_cpu_ms\t{:.3}",
            island_acq.classify_cpu_ms
        )
        .unwrap();
        writeln!(
            ref_file,
            "island_c_acquire_split_cpu_ms\t{:.3}",
            island_acq.split_cpu_ms
        )
        .unwrap();
        writeln!(
            ref_file,
            "island_c_prog_bytes\t{}",
            island_acq.total_logical_bytes
        )
        .unwrap();
        writeln!(ref_file, "island_c_pool_bytes\t{}", island_acq.pool_bytes).unwrap();
        writeln!(ref_file, "island_c_ops_count\t{}", island_acq.ops_count).unwrap();
        writeln!(ref_file, "island_c_stops_count\t{}", island_acq.stops_count).unwrap();
        writeln!(
            ref_file,
            "island_c_eval_cpu_med_ms\t{:.3}",
            island_eval_cpus[rounds / 2] as f64 / 1e6
        )
        .unwrap();
        writeln!(
            ref_file,
            "island_c_eval_cpu_min_ms\t{:.3}",
            island_eval_cpus[0] as f64 / 1e6
        )
        .unwrap();
        writeln!(
            ref_file,
            "island_c_eval_cpu_max_ms\t{:.3}",
            island_eval_cpus[rounds - 1] as f64 / 1e6
        )
        .unwrap();
        writeln!(ref_file, "ref_fold_u64\t{ref_fold}").unwrap();
    }

    if phase != "bench" {
    // Pass 1: Full exactness audit + complete census + exact thread-CPU per-stage dissection for all 20 policies.
    let policies_all = all_policies();
    let mut census_file = File::create(Path::new(out_dir).join("stage2_census.tsv")).unwrap();
    writeln!(
        census_file,
        "policy\tscope\tblocks\tbase_thick\tpromoted_runs\tpromoted_rows\tstrips\tretained_m\tsteps\trules\tbands\tdict_words\tnon_lit_bands\tone_use_bands\tunit_work\tthick_area\tspelling_bytes\tlongest_word\twide_blocks\tused_4lane\tf_splits\tl_overlaps"
    )
    .unwrap();
    let mut dissect_file = File::create(Path::new(out_dir).join("stage2_dissect.tsv")).unwrap();
    writeln!(
        dissect_file,
        "policy\tcpu_total_ms\tselect_cpu_ms\tendpoint_cpu_ms\twire_cpu_ms\twalk_cpu_ms\tunrle_cpu_ms\tcrc_cpu_ms\tfold_cpu_ms"
    )
    .unwrap();

    eprintln!("\n=== FULL PARITY + CENSUS + EXACT THREAD-CPU SUB-STAGE DISSECTION (20 policies, 431 blocks) ===");
    for &pol in &policies_all {
        let (cpu_ns, _, total, fold, agg_all, agg_233) = eval_policy_pass(
            &blocks,
            pol,
            &mut eng,
            kernels,
            Some(&ref_raw),
            Some(&mut clk),
            false,
            &mut pre_buf,
            &mut post_buf,
        );
        assert_eq!((total, fold), (209_700_196, ref_fold));
        for (scope, a) in [("all431", &agg_all), ("open233", &agg_233)] {
            writeln!(
                census_file,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                pol.name(),
                scope,
                a.blocks,
                a.base_thick,
                a.promoted_runs,
                a.promoted_rows,
                a.strips,
                a.retained,
                a.steps,
                a.rules,
                a.bands,
                a.dict_words,
                a.non_literal_bands,
                a.one_use_bands,
                a.unit_work,
                a.thick_area,
                a.spelling_bytes,
                a.longest_word,
                a.wide_blocks,
                a.used_4lane_blocks,
                a.promoted_f_splits,
                a.promoted_l_overlaps,
            )
            .unwrap();
        }
        writeln!(
            dissect_file,
            "{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
            pol.name(),
            cpu_ns as f64 / 1e6,
            agg_all.select_ns as f64 / 1e6,
            agg_all.endpoint_ns as f64 / 1e6,
            agg_all.wire_ns as f64 / 1e6,
            agg_all.walk_ns as f64 / 1e6,
            agg_all.unrle_ns as f64 / 1e6,
            agg_all.crc_ns as f64 / 1e6,
            agg_all.fold_ns as f64 / 1e6,
        )
        .unwrap();
        eprintln!(
            "{:<16} m={:>8} strips={:>8} steps={:>8} spell={:>6.2}MB | cpu={:>7.1}ms (sel={:>5.1} ep={:>6.1} wire={:>5.1} walk={:>5.1} unrle={:>4.1} crc={:>4.1} fold={:>4.1})",
            pol.name(),
            agg_233.retained,
            agg_233.strips,
            agg_233.steps,
            agg_233.spelling_bytes as f64 / 1e6,
            cpu_ns as f64 / 1e6,
            agg_all.select_ns as f64 / 1e6,
            agg_all.endpoint_ns as f64 / 1e6,
            agg_all.wire_ns as f64 / 1e6,
            agg_all.walk_ns as f64 / 1e6,
            agg_all.unrle_ns as f64 / 1e6,
            agg_all.crc_ns as f64 / 1e6,
            agg_all.fold_ns as f64 / 1e6,
        );
    }

    // Dissect rescue arms too.
    for (label, pol, nou1, zq) in [
        ("S_iso_nou1", Policy::Iso { base: 16, min_w: 1 }, true, false),
        ("S_fthin_w4_nou1", Policy::FThin { base: 16, min_w: 4 }, true, false),
        ("U16_zq_bypass", Policy::Uniform(16), false, true),
        ("S_fthin_L32_w17_zq", Policy::FThin { base: 32, min_w: 17 }, false, true),
    ] {
        eng.skip_u1_dedup = nou1;
        let (cpu_ns, _, total, fold, agg_all, _) = eval_policy_pass(
            &blocks,
            pol,
            &mut eng,
            kernels,
            Some(&ref_raw),
            Some(&mut clk),
            zq,
            &mut pre_buf,
            &mut post_buf,
        );
        assert_eq!((total, fold), (209_700_196, ref_fold));
        writeln!(
            dissect_file,
            "{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
            label,
            cpu_ns as f64 / 1e6,
            agg_all.select_ns as f64 / 1e6,
            agg_all.endpoint_ns as f64 / 1e6,
            agg_all.wire_ns as f64 / 1e6,
            agg_all.walk_ns as f64 / 1e6,
            agg_all.unrle_ns as f64 / 1e6,
            agg_all.crc_ns as f64 / 1e6,
            agg_all.fold_ns as f64 / 1e6,
        )
        .unwrap();
        eprintln!(
            "RESCUE PARITY PASS {:<20} cpu={:>7.1}ms (sel={:>5.1} ep={:>6.1} wire={:>5.1} walk={:>5.1} unrle={:>4.1} crc={:>4.1} fold={:>4.1})",
            label,
            cpu_ns as f64 / 1e6,
            agg_all.select_ns as f64 / 1e6,
            agg_all.endpoint_ns as f64 / 1e6,
            agg_all.wire_ns as f64 / 1e6,
            agg_all.walk_ns as f64 / 1e6,
            agg_all.unrle_ns as f64 / 1e6,
            agg_all.crc_ns as f64 / 1e6,
            agg_all.fold_ns as f64 / 1e6,
        );
    }
    if phase == "dissect" {
        return;
    }
    }

    // Pass 2: Clean zero-syscall interleaved thread-CPU timing rounds over the core policies + rescue arms.
    let mut arms: Vec<(String, Policy, bool, bool)> = timed_policies()
        .into_iter()
        .map(|p| (p.name(), p, false, false))
        .collect();
    for (label, pol, nou1, zq) in [
        ("S_iso_nou1", Policy::Iso { base: 16, min_w: 1 }, true, false),
        ("S_fthin_w4_nou1", Policy::FThin { base: 16, min_w: 4 }, true, false),
        ("U16_zq_bypass", Policy::Uniform(16), false, true),
        ("S_fthin_L32_w17_zq", Policy::FThin { base: 32, min_w: 17 }, false, true),
    ] {
        arms.push((label.to_string(), pol, nou1, zq));
    }

    // Interleaved clean zero-syscall thread-CPU rounds (`rounds` rounds, no extra warmup needed since Pass 1 warmed everything).
    let mut raw_file = File::create(Path::new(out_dir).join("stage2_rounds.tsv")).unwrap();
    writeln!(raw_file, "round\tarm\tcpu_ms\twall_ms").unwrap();

    let mut per_arm_cpu: Vec<Vec<u64>> = vec![Vec::new(); arms.len()];
    let mut per_arm_wall: Vec<Vec<u64>> = vec![Vec::new(); arms.len()];

    for r in 0..rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        let mut seed = 0x2026_1212_u64.wrapping_add((r as u64 + 1) * 0x9e37_79b9);
        for i in (1..order.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let j = (seed as usize) % (i + 1);
            order.swap(i, j);
        }
        for idx in order {
            let (ref label, pol, nou1, zq) = arms[idx];
            eng.skip_u1_dedup = nou1;
            let (cpu_ns, wall_ns, total, fold, _, _) = eval_policy_pass(
                &blocks,
                pol,
                &mut eng,
                kernels,
                None,
                None,
                zq,
                &mut pre_buf,
                &mut post_buf,
            );
            assert_eq!((total, fold), (209_700_196, ref_fold));
            per_arm_cpu[idx].push(cpu_ns);
            per_arm_wall[idx].push(wall_ns);
            writeln!(
                raw_file,
                "{}\t{}\t{:.3}\t{:.3}",
                r + 1,
                label,
                cpu_ns as f64 / 1e6,
                wall_ns as f64 / 1e6
            )
            .unwrap();
        }
    }

    let mut sum_file = File::create(Path::new(out_dir).join("stage2_summary.tsv")).unwrap();
    writeln!(
        sum_file,
        "arm\tcpu_med_ms\tcpu_min_ms\tcpu_max_ms\tcpu_spread\twall_med_ms\tfull_e2e_cpu_ms\tratio_vs_U16\te2e_ratio_vs_U16"
    )
    .unwrap();

    let u16_idx = arms.iter().position(|a| a.0 == "U16").unwrap();
    let mut u16_sorted = per_arm_cpu[u16_idx].clone();
    u16_sorted.sort_unstable();
    let u16_med = u16_sorted[rounds / 2] as f64 / 1e6;
    let u16_e2e = scan_mtf_med_ms + u16_med;

    eprintln!("\n=== STAGE 2 INTERLEAVED ZERO-SYSCALL SUMMARY (431 blocks, pinned CPU 0, n={rounds}, scan+MTF={scan_mtf_med_ms:.2}ms) ===");
    for (idx, (label, _, _, _)) in arms.iter().enumerate() {
        let mut cs = per_arm_cpu[idx].clone();
        cs.sort_unstable();
        let mut ws = per_arm_wall[idx].clone();
        ws.sort_unstable();
        let med = cs[rounds / 2] as f64 / 1e6;
        let min = cs[0] as f64 / 1e6;
        let max = cs[rounds - 1] as f64 / 1e6;
        let spr = max / min;
        let wmed = ws[rounds / 2] as f64 / 1e6;
        let e2e = scan_mtf_med_ms + med;
        let r_inv = med / u16_med;
        let r_e2e = e2e / u16_e2e;
        writeln!(
            sum_file,
            "{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.4}",
            label, med, min, max, spr, wmed, e2e, r_inv, r_e2e
        )
        .unwrap();
        eprintln!(
            "{:<20} cpu={:>7.2}ms [{:>6.2},{:>6.2}] spr={:.2} | e2e={:>7.2}ms vsU16={:.4}x (e2e {:.4}x)",
            label, med, min, max, spr, e2e, r_inv, r_e2e
        );
    }
}
