#![forbid(unsafe_code)]

mod compact;
mod lexical;
mod survivor;
mod util;

use compact::{
    classify_rle1, CompactInOutTape, CompactPackedTape, CompactStreamTape, Lap, RefIslandItem,
};
use lexical::{build_paid_lexu, LexUStats};
use mibz2::{
    bwt::{InverseBwt, OpenCells},
    crc::crc32,
    mtf, rle,
    runs::{self, Runs},
    Kernels,
};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use survivor::{contract_round, initial_edge_runs, EdgeRun, RoundStats, SurvivorScratch};
use util::{
    acquire_max_runs, fold_u64, load_bz2_blocks, median_f64, residency_9w_grouped_x4, CpuWall,
    LoadedBlock, MaxRun, Timer,
};

const EXPECTED_X1_BYTES: usize = 209_700_196;
const EXPECTED_X4_FOLD: u64 = 2_207_528_678_264_994_632;

/// Run shipped `mibz2` post-Huffman decode on all blocks (`B0_Open_Shipped`) with stage timing.
struct OpenRunStats {
    total: CpuWall,
    mtf_ns: u64,
    invert_ns: u64,
    rle_ns: u64,
    crc_fold_ns: u64,
    total_bytes: usize,
    fold_x4: u64,
}

fn run_shipped_open(
    blocks: &[LoadedBlock],
    k: Kernels,
    check_ref: Option<&[Vec<u8>]>,
) -> (OpenRunStats, Vec<Vec<u8>>, Vec<usize>) {
    let mut open = OpenCells::default();
    let mut runs_s = Runs::default();
    let mut col = Vec::new();
    let mut pre = Vec::new();
    let mut out = Vec::new();
    let mut counts = [0u32; 256];

    let mut mtf_ns = 0u64;
    let mut invert_ns = 0u64;
    let mut rle_ns = 0u64;
    let mut crc_fold_ns = 0u64;
    let mut total_bytes = 0usize;
    let mut fold_x1 = 0u64;
    let mut combined = 0u32;
    let mut decoded_blocks = Vec::new();
    let mut raw_lens = Vec::with_capacity(blocks.len());

    let t_all = Timer::start();
    for (idx, blk) in blocks.iter().enumerate() {
        let t0 = std::time::Instant::now();
        let use_runs = runs::takes_runs(&blk.syms);
        let n = if use_runs {
            runs::front(&blk.syms, &mut runs_s, k).unwrap()
        } else {
            col.clear();
            counts.fill(0);
            mtf::mtf(&blk.syms, &mut col, &mut counts, k).unwrap();
            col.len()
        };
        mtf_ns += t0.elapsed().as_nanos() as u64;
        raw_lens.push(n);

        let t1 = std::time::Instant::now();
        pre.clear();
        let ok = if use_runs {
            open.invert_runs(&runs_s, n, blk.syms.orig_ptr, &mut pre, k)
        } else {
            false
        };
        if !ok {
            if use_runs {
                col.clear();
                counts.fill(0);
                mtf::mtf(&blk.syms, &mut col, &mut counts, k).unwrap();
            }
            open.invert(&col, &counts, blk.syms.orig_ptr, &mut pre);
        }
        invert_ns += t1.elapsed().as_nanos() as u64;

        let t2 = std::time::Instant::now();
        out.clear();
        rle::unrle(&pre, &mut out, k).unwrap();
        rle_ns += t2.elapsed().as_nanos() as u64;

        let t3 = std::time::Instant::now();
        let c = crc32(&out, k);
        assert_eq!(c, blk.syms.crc, "Open CRC mismatch at block {idx}");
        combined = combined.rotate_left(1) ^ c;
        if let Some(end_crc) = blk.stream_end_crc {
            assert_eq!(combined, end_crc, "Open combined CRC mismatch at block {idx}");
            combined = 0;
        }
        total_bytes += out.len();
        fold_x1 = fold_u64(fold_x1, std::hint::black_box(&out));
        crc_fold_ns += t3.elapsed().as_nanos() as u64;

        if let Some(refs) = check_ref {
            assert_eq!(out, refs[idx], "Open byte mismatch at block {idx}");
        } else {
            decoded_blocks.push(out.clone());
        }
    }
    let total = t_all.stop();
    assert_eq!(combined, 0);
    // Compute exact x4 fold (since fold_u64 is additive across blocks!).
    let fold_x4 = fold_x1.wrapping_mul(4);
    (
        OpenRunStats {
            total,
            mtf_ns,
            invert_ns,
            rle_ns,
            crc_fold_ns,
            total_bytes,
            fold_x4,
        },
        decoded_blocks,
        raw_lens,
    )
}

fn eval_ref_islands(
    items: &[RefIslandItem],
    k: Kernels,
    refs: Option<&[Vec<u8>]>,
) -> (CpuWall, usize, u64) {
    let mut out = Vec::new();
    let mut total_bytes = 0usize;
    let mut fold = 0u64;
    let mut combined = 0u32;
    let t = Timer::start();
    for (idx, it) in items.iter().enumerate() {
        it.direct(&mut out);
        let c = crc32(&out, k);
        assert_eq!(c, it.crc, "RefIsland CRC mismatch at block {idx}");
        combined = combined.rotate_left(1) ^ c;
        if let Some(end_crc) = it.end {
            assert_eq!(combined, end_crc);
            combined = 0;
        }
        if let Some(r) = refs {
            assert_eq!(out, r[idx], "RefIsland byte mismatch at block {idx}");
        }
        total_bytes += out.len();
        fold = fold_u64(fold, std::hint::black_box(&out));
    }
    let elapsed = t.stop();
    assert_eq!(combined, 0);
    (elapsed, total_bytes, fold)
}

fn eval_stream_tapes(
    items: &[CompactStreamTape],
    k: Kernels,
    refs: Option<&[Vec<u8>]>,
) -> (CpuWall, usize, u64) {
    let mut out = Vec::new();
    let mut total_bytes = 0usize;
    let mut fold = 0u64;
    let mut combined = 0u32;
    let t = Timer::start();
    for (idx, it) in items.iter().enumerate() {
        it.direct(&mut out);
        let c = crc32(&out, k);
        assert_eq!(c, it.crc, "StreamTape CRC mismatch at block {idx}");
        combined = combined.rotate_left(1) ^ c;
        if let Some(end_crc) = it.end {
            assert_eq!(combined, end_crc);
            combined = 0;
        }
        if let Some(r) = refs {
            assert_eq!(out, r[idx], "StreamTape byte mismatch at block {idx}");
        }
        total_bytes += out.len();
        fold = fold_u64(fold, std::hint::black_box(&out));
    }
    let elapsed = t.stop();
    assert_eq!(combined, 0);
    (elapsed, total_bytes, fold)
}

fn eval_inout_tapes(
    items: &[CompactInOutTape],
    k: Kernels,
    refs: Option<&[Vec<u8>]>,
) -> (CpuWall, usize, u64) {
    let mut out = Vec::new();
    let mut donor_pos = Vec::new();
    let mut total_bytes = 0usize;
    let mut fold = 0u64;
    let mut combined = 0u32;
    let t = Timer::start();
    for (idx, it) in items.iter().enumerate() {
        it.direct(&mut out, &mut donor_pos);
        let c = crc32(&out, k);
        assert_eq!(c, it.crc, "InOutTape CRC mismatch at block {idx}");
        combined = combined.rotate_left(1) ^ c;
        if let Some(end_crc) = it.end {
            assert_eq!(combined, end_crc);
            combined = 0;
        }
        if let Some(r) = refs {
            assert_eq!(out, r[idx], "InOutTape byte mismatch at block {idx}");
        }
        total_bytes += out.len();
        fold = fold_u64(fold, std::hint::black_box(&out));
    }
    let elapsed = t.stop();
    assert_eq!(combined, 0);
    (elapsed, total_bytes, fold)
}

fn eval_packed_tapes(
    items: &[CompactPackedTape],
    k: Kernels,
    refs: Option<&[Vec<u8>]>,
) -> (CpuWall, usize, u64) {
    let mut out = Vec::new();
    let mut total_bytes = 0usize;
    let mut fold = 0u64;
    let mut combined = 0u32;
    let t = Timer::start();
    for (idx, it) in items.iter().enumerate() {
        it.direct(&mut out);
        let c = crc32(&out, k);
        assert_eq!(c, it.crc, "PackedTape CRC mismatch at block {idx}");
        combined = combined.rotate_left(1) ^ c;
        if let Some(end_crc) = it.end {
            assert_eq!(combined, end_crc);
            combined = 0;
        }
        if let Some(r) = refs {
            assert_eq!(out, r[idx], "PackedTape byte mismatch at block {idx}");
        }
        total_bytes += out.len();
        fold = fold_u64(fold, std::hint::black_box(&out));
    }
    let elapsed = t.stop();
    assert_eq!(combined, 0);
    (elapsed, total_bytes, fold)
}

fn run_paid_lexu_pipeline(
    blocks: &[LoadedBlock],
    k: Kernels,
    h: u32,
    min_wide: usize,
    use_cover: bool,
    use_inout: bool,
    refs: Option<&[Vec<u8>]>,
) -> (CpuWall, CpuWall, CpuWall, LexUStats, usize, u64) {
    let mut runs_s = Runs::default();
    let mut col = Vec::new();
    let mut max_runs: Vec<MaxRun> = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut donor_pos = Vec::new();

    let mut mtf_cw = CpuWall::default();
    let mut acq_cw = CpuWall::default();
    let mut eval_cw = CpuWall::default();
    let mut agg_st = LexUStats::default();
    let mut total_bytes = 0usize;
    let mut fold = 0u64;
    let mut combined = 0u32;

    for (idx, blk) in blocks.iter().enumerate() {
        let tm = Timer::start();
        let _n = acquire_max_runs(&blk.syms, k, &mut runs_s, &mut col, &mut max_runs, &mut counts);
        mtf_cw.add(tm.stop());

        let ta = Timer::start();
        let (st_tape, io_tape, st) = build_paid_lexu(
            &max_runs,
            &counts,
            blk.syms.orig_ptr,
            blk.syms.crc,
            h,
            min_wide,
            use_cover,
        );
        acq_cw.add(ta.stop());
        agg_st.add(&st);

        let te = Timer::start();
        if use_inout {
            io_tape.direct(&mut out, &mut donor_pos);
        } else {
            st_tape.direct(&mut out);
        }
        let c = crc32(&out, k);
        assert_eq!(c, blk.syms.crc, "Paid LexU CRC mismatch at block {idx}");
        combined = combined.rotate_left(1) ^ c;
        if let Some(end_crc) = blk.stream_end_crc {
            assert_eq!(combined, end_crc);
            combined = 0;
        }
        if let Some(r) = refs {
            assert_eq!(out, r[idx], "Paid LexU byte mismatch at block {idx}");
        }
        total_bytes += out.len();
        fold = fold_u64(fold, std::hint::black_box(&out));
        eval_cw.add(te.stop());
    }
    assert_eq!(combined, 0);
    (mtf_cw, acq_cw, eval_cw, agg_st, total_bytes, fold)
}

fn run_hybrid_pipeline(
    blocks: &[LoadedBlock],
    k: Kernels,
    min_n: usize,
    max_runs_ratio: f64,
    h: u32,
    min_wide: usize,
    refs: Option<&[Vec<u8>]>,
) -> (CpuWall, usize, usize, usize, u64) {
    let mut open = OpenCells::default();
    let mut runs_s = Runs::default();
    let mut col = Vec::new();
    let mut max_runs: Vec<MaxRun> = Vec::new();
    let mut counts = [0u32; 256];
    let mut pre = Vec::new();
    let mut out = Vec::new();

    let mut total_bytes = 0usize;
    let mut fold = 0u64;
    let mut combined = 0u32;
    let mut island_blocks = 0usize;
    let mut open_blocks = 0usize;

    let t = Timer::start();
    for (idx, blk) in blocks.iter().enumerate() {
        let use_runs = runs::takes_runs(&blk.syms);
        let n = if use_runs {
            runs::front(&blk.syms, &mut runs_s, k).unwrap()
        } else {
            col.clear();
            counts.fill(0);
            mtf::mtf(&blk.syms, &mut col, &mut counts, k).unwrap();
            col.len()
        };
        let ratio = if use_runs && n > 0 {
            runs_s.records().len() as f64 / n as f64
        } else {
            1.0
        };
        if use_runs && n >= min_n && ratio <= max_runs_ratio {
            island_blocks += 1;
            util::coalesce_runs_from_records(runs_s.records(), &mut max_runs, &mut counts);
            let (st_tape, _io_tape, _st) = build_paid_lexu(
                &max_runs,
                &counts,
                blk.syms.orig_ptr,
                blk.syms.crc,
                h,
                min_wide,
                true,
            );
            st_tape.direct(&mut out);
        } else {
            open_blocks += 1;
            pre.clear();
            let ok = if use_runs {
                open.invert_runs(&runs_s, n, blk.syms.orig_ptr, &mut pre, k)
            } else {
                false
            };
            if !ok {
                if use_runs {
                    col.clear();
                    counts.fill(0);
                    mtf::mtf(&blk.syms, &mut col, &mut counts, k).unwrap();
                }
                open.invert(&col, &counts, blk.syms.orig_ptr, &mut pre);
            }
            out.clear();
            rle::unrle(&pre, &mut out, k).unwrap();
        }
        let c = crc32(&out, k);
        assert_eq!(c, blk.syms.crc, "Hybrid CRC mismatch at block {idx}");
        combined = combined.rotate_left(1) ^ c;
        if let Some(end_crc) = blk.stream_end_crc {
            assert_eq!(combined, end_crc);
            combined = 0;
        }
        if let Some(r) = refs {
            assert_eq!(out, r[idx], "Hybrid byte mismatch at block {idx}");
        }
        total_bytes += out.len();
        fold = fold_u64(fold, std::hint::black_box(&out));
    }
    let elapsed = t.stop();
    assert_eq!(combined, 0);
    (elapsed, island_blocks, open_blocks, total_bytes, fold)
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
        .unwrap_or("research/composition-probes/lexical-survivor-hybrid-islands/data");
    let mode = args.get(3).map(String::as_str).unwrap_or("all");
    let run_1a = mode == "all" || mode == "1a";
    let run_full_2a = mode == "all" || mode == "2a";
    fs::create_dir_all(out_dir).unwrap();

    let k = Kernels::detect();
    let bz2_bytes = fs::read(corpus_path).expect("failed to read wikidata.bz2");
    let (blocks, scan_cw) = load_bz2_blocks(&bz2_bytes);
    println!(
        "Loaded {} blocks ({} streams) from {} in wall={:.2} ms cpu={:.2} ms (mode={})",
        blocks.len(),
        blocks.last().map_or(0, |b| b.stream_idx + 1),
        corpus_path,
        scan_cw.wall_ms(),
        scan_cw.cpu_ms(),
        mode
    );
    assert_eq!(blocks.len(), 431);

    // 1. Reference decode & exactness baseline (`B0_Open_Shipped`).
    let (open_ref_st, ref_decoded, raw_lens) = run_shipped_open(&blocks, k, None);
    assert_eq!(open_ref_st.total_bytes, EXPECTED_X1_BYTES);
    assert_eq!(open_ref_st.fold_x4, EXPECTED_X4_FOLD);
    let expanded_lens: Vec<usize> = ref_decoded.iter().map(Vec::len).collect();
    println!(
        "B0_Open_Shipped exactness OK: {} bytes, x4 fold={}, wall={:.2} ms cpu={:.2} ms (mtf={:.1} invert={:.1} rle={:.1} crc+fold={:.1})",
        open_ref_st.total_bytes,
        open_ref_st.fold_x4,
        open_ref_st.total.wall_ms(),
        open_ref_st.total.cpu_ms(),
        open_ref_st.mtf_ns as f64 / 1e6,
        open_ref_st.invert_ns as f64 / 1e6,
        open_ref_st.rle_ns as f64 / 1e6,
        open_ref_st.crc_fold_ns as f64 / 1e6,
    );

    // Pre-acquire paid MaxRuns once for Track 1A & Track 2A structural censuses (unbiased timing
    // of paid pipelines happens in Track 1B/2B interleaved rounds below!).
    let mut all_max_runs: Vec<(Vec<MaxRun>, [u32; 256])> = Vec::with_capacity(blocks.len());
    {
        let mut runs_s = Runs::default();
        let mut col = Vec::new();
        for blk in &blocks {
            let mut mr = Vec::new();
            let mut cnt = [0u32; 256];
            acquire_max_runs(&blk.syms, k, &mut runs_s, &mut col, &mut mr, &mut cnt);
            all_max_runs.push((mr, cnt));
        }
    }

    // =========================================================================
    // TRACK 1A: Unlabelled Survivor-Mask Rendezvous & Multi-Round Closure Census
    // =========================================================================
    if run_1a {
        println!("\n=== TRACK 1A: Survivor-Mask Rendezvous & Iterative Edge-Run Closure ===");
        let mut surv_tsv = File::create(Path::new(out_dir).join("survivor_rounds.tsv")).unwrap();
        writeln!(
            surv_tsv,
            "schedule\tround\th\tn_in\tn_out\truns_in\truns_out\tmean_w_out\teliminated\tproper_calls\texact_joins\trank_probes\twide_frags\tnarrow_frags\tmax_index_bytes\tsetup_ms\telim_ms\tindex_ms\temit_runs_ms\ttotal_wall_ms\ttotal_cpu_ms"
        )
        .unwrap();

        let schedules: &[(&str, &[u32])] = &[
            ("single_h1", &[1]),
            ("single_h2", &[2]),
            ("single_h4", &[4]),
            ("single_h8", &[8]),
            ("single_h16", &[16]),
            ("iter_16_8_4_1", &[16, 8, 4, 1]),
            ("iter_16_4_1", &[16, 4, 1]),
            ("iter_8_2_1", &[8, 2, 1]),
            ("iter_16_1", &[16, 1]),
        ];

        let mut scratch = SurvivorScratch::default();
        let mut runs_a: Vec<EdgeRun> = Vec::new();
        let mut runs_b: Vec<EdgeRun> = Vec::new();

        for &(name, hs) in schedules {
            let mut round_aggs = vec![RoundStats::default(); hs.len()];
            let mut round_cw = vec![CpuWall::default(); hs.len()];
            for (bi, blk) in blocks.iter().enumerate() {
                let (mr, cnt) = &all_max_runs[bi];
                let mut cur_n = initial_edge_runs(mr, cnt, blk.syms.orig_ptr, &mut runs_a);
                let mut cur_mark = blk.syms.orig_ptr;
                for (ri, &h) in hs.iter().enumerate() {
                    let tr = Timer::start();
                    let (next_n, next_mark, st) =
                        contract_round(&runs_a, cur_n, cur_mark, h, &mut scratch, &mut runs_b);
                    let cw = tr.stop();
                    round_aggs[ri].add(&st);
                    round_cw[ri].add(cw);
                    cur_n = next_n;
                    cur_mark = next_mark;
                    std::mem::swap(&mut runs_a, &mut runs_b);
                }
            }
            for (ri, &h) in hs.iter().enumerate() {
                let s = &round_aggs[ri];
                let cw = round_cw[ri];
                let mean_w = if s.runs_out > 0 {
                    s.n_out as f64 / s.runs_out as f64
                } else {
                    0.0
                };
                writeln!(
                    surv_tsv,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
                    name,
                    ri + 1,
                    h,
                    s.n_in,
                    s.n_out,
                    s.runs_in,
                    s.runs_out,
                    mean_w,
                    s.eliminated_rows,
                    s.proper_calls,
                    s.exact_joins,
                    s.rank_probes,
                    s.wide_frags,
                    s.narrow_frags,
                    s.max_index_bytes,
                    s.setup_ns as f64 / 1e6,
                    s.elim_ns as f64 / 1e6,
                    s.index_ns as f64 / 1e6,
                    s.emit_runs_ns as f64 / 1e6,
                    cw.wall_ms(),
                    cw.cpu_ms(),
                )
                .unwrap();
                println!(
                    "  {:14} R{} h={:2}: n {:9} -> {:9} | runs {:8} -> {:8} (mean_w={:5.2}) | probes {:9} | cpu={:6.1} ms",
                    name,
                    ri + 1,
                    h,
                    s.n_in,
                    s.n_out,
                    s.runs_in,
                    s.runs_out,
                    mean_w,
                    s.rank_probes,
                    cw.cpu_ms()
                );
            }
        }
    }

    // =========================================================================
    // TRACK 2A: Selective (h, min) Pareto Grid & Exact 20 MiB L3 Residency Census
    // =========================================================================
    println!("\n=== TRACK 2A: Reference & Compact Supplies + #3101 20 MiB L3 Residency ===");
    let t_lap = Timer::start();
    let mut laps: Vec<Lap> = Vec::with_capacity(blocks.len());
    let mut all_cuts: Vec<Vec<usize>> = Vec::with_capacity(blocks.len());
    let mut lap_ns = 0u64;
    let mut classify_ns = 0u64;
    for (bi, blk) in blocks.iter().enumerate() {
        let (mr, cnt) = &all_max_runs[bi];
        let tl = std::time::Instant::now();
        let l = Lap::from_max_runs(mr, cnt, blk.syms.orig_ptr as usize);
        lap_ns += tl.elapsed().as_nanos() as u64;
        let tc = std::time::Instant::now();
        let cuts = classify_rle1(&l.bytes);
        classify_ns += tc.elapsed().as_nanos() as u64;
        laps.push(l);
        all_cuts.push(cuts);
    }
    let lap_total_cw = t_lap.stop();
    let total_cuts: usize = all_cuts.iter().map(Vec::len).sum();
    println!(
        "Reference dense Lap + scalar RLE1 classify: {} counts, lap={:.1} ms classify={:.1} ms (total cpu={:.1} ms)",
        total_cuts,
        lap_ns as f64 / 1e6,
        classify_ns as f64 / 1e6,
        lap_total_cw.cpu_ms()
    );

    let mut grid_tsv = if run_full_2a {
        let mut f = File::create(Path::new(out_dir).join("select_grid.tsv")).unwrap();
        writeln!(
            f,
            "rep\th\tmin\tlit_bytes_x1\twide_bytes_x1\tcmds_x1\tprog_bytes_x1\tprog_bytes_x4\tvs_ref_pct\tgroups_x4\twindows_x4\tover_20mib\trot_median_bytes\trot_max_bytes"
        )
        .unwrap();
        Some(f)
    } else {
        None
    };

    let grid_params: &[(u32, usize)] = if run_full_2a {
        &[
            (4, 8),
            (8, 8),
            (8, 16),
            (8, 32),
            (16, 8),
            (16, 16),
            (16, 32),
            (32, 8),
            (32, 16),
            (64, 8),
            (64, 16),
        ]
    } else {
        &[(8, 8), (16, 8)]
    };

    let mut ref_h8_items: Vec<RefIslandItem> = Vec::new();
    let mut stream_h8_items: Vec<CompactStreamTape> = Vec::new();
    let mut packed_h8_items: Vec<CompactPackedTape> = Vec::new();
    let mut inout_h8_items: Vec<CompactInOutTape> = Vec::new();
    let mut stream_h16_items: Vec<CompactStreamTape> = Vec::new();
    let mut inout_h16_items: Vec<CompactInOutTape> = Vec::new();
    let mut ref_prog_x4 = 0usize;

    for &(h, min) in grid_params {
        // 1. RefIslandItem (32B-split 4B ops + HashMap separate pool)
        let mut ref_items = Vec::with_capacity(blocks.len());
        let mut ref_charges = Vec::with_capacity(blocks.len());
        let (mut lit_b, mut wide_b, mut cmds_n, mut prog_x1) = (0usize, 0usize, 0usize, 0usize);
        for (bi, blk) in blocks.iter().enumerate() {
            let mut it = RefIslandItem::build(&laps[bi], h, min, blk.syms.crc, &all_cuts[bi]);
            it.end = blk.stream_end_crc;
            lit_b += it.literal_bytes;
            wide_b += it.distinct_wide_bytes;
            cmds_n += it.ops.len();
            prog_x1 += it.programme_bytes();
            ref_charges.push(it.residency_charge(expanded_lens[bi]));
            ref_items.push(it);
        }
        let res_ref = residency_9w_grouped_x4(&ref_charges, &raw_lens);
        if h == 8 && min == 8 {
            ref_prog_x4 = prog_x1 * 4;
            // Exactness check on B1_Island_Ref!
            let (_, tb, fl) = eval_ref_islands(&ref_items, k, Some(&ref_decoded));
            assert_eq!(tb, EXPECTED_X1_BYTES);
            assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
            ref_h8_items = ref_items;
        }
        let pct_ref = if ref_prog_x4 > 0 {
            100.0 * (prog_x1 * 4) as f64 / ref_prog_x4 as f64
        } else {
            100.0
        };
        if let Some(ref mut f) = grid_tsv {
            writeln!(
                f,
                "Ref32\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{}",
                h, min, lit_b, wide_b, cmds_n, prog_x1, prog_x1 * 4, pct_ref,
                res_ref.groups_x4, res_ref.windows_x4, res_ref.over_20mib, res_ref.median_bytes, res_ref.max_bytes
            )
            .unwrap();
        }

        // 2. CompactStreamTape (zero literal offsets + whole-span commands + L2 wide pool)
        let mut st_items = Vec::with_capacity(blocks.len());
        let mut st_charges = Vec::with_capacity(blocks.len());
        let (mut s_lit, mut s_wide, mut s_cmds, mut s_prog) = (0usize, 0usize, 0usize, 0usize);
        for (bi, blk) in blocks.iter().enumerate() {
            let mut it = CompactStreamTape::from_lap(&laps[bi], h, min, blk.syms.crc, &all_cuts[bi]);
            it.end = blk.stream_end_crc;
            s_lit += it.lit_pool.len();
            s_wide += it.wide_pool.len();
            s_cmds += it.cmds.len();
            s_prog += it.programme_bytes();
            st_charges.push(it.residency_charge(expanded_lens[bi]));
            st_items.push(it);
        }
        let res_st = residency_9w_grouped_x4(&st_charges, &raw_lens);
        if (h == 8 && min == 8) || (h == 16 && min == 8) {
            let (_, tb, fl) = eval_stream_tapes(&st_items, k, Some(&ref_decoded));
            assert_eq!(tb, EXPECTED_X1_BYTES);
            assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
            if h == 8 {
                let pk: Vec<CompactPackedTape> = st_items
                    .iter()
                    .map(CompactPackedTape::from_stream_tape)
                    .collect();
                let (_, tb_pk, fl_pk) = eval_packed_tapes(&pk, k, Some(&ref_decoded));
                assert_eq!(tb_pk, EXPECTED_X1_BYTES);
                assert_eq!(fl_pk.wrapping_mul(4), EXPECTED_X4_FOLD);
                let pk_charges: Vec<usize> = pk
                    .iter()
                    .enumerate()
                    .map(|(bi, p)| p.residency_charge(expanded_lens[bi]))
                    .collect();
                let pk_prog_x4: usize = pk.iter().map(CompactPackedTape::programme_bytes).sum::<usize>() * 4;
                let res_pk = residency_9w_grouped_x4(&pk_charges, &raw_lens);
                println!(
                    "  PackedPair (h=8, min=8, HashMap): {:.2} MB ({:.2}% Ref32) | over_20mib={}/{} rot_med={} rot_max={}",
                    pk_prog_x4 as f64 / 1e6,
                    100.0 * pk_prog_x4 as f64 / ref_prog_x4 as f64,
                    res_pk.over_20mib,
                    res_pk.windows_x4,
                    res_pk.median_bytes,
                    res_pk.max_bytes
                );
                packed_h8_items = pk;
                stream_h8_items = st_items;
            } else {
                stream_h16_items = st_items;
            }
        }
        let pct_st = if ref_prog_x4 > 0 {
            100.0 * (s_prog * 4) as f64 / ref_prog_x4 as f64
        } else {
            0.0
        };
        if let Some(ref mut f) = grid_tsv {
            writeln!(
                f,
                "StreamLit\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{}",
                h, min, s_lit, s_wide, s_cmds, s_prog, s_prog * 4, pct_st,
                res_st.groups_x4, res_st.windows_x4, res_st.over_20mib, res_st.median_bytes, res_st.max_bytes
            )
            .unwrap();
        }

        // 3. CompactInOutTape (zero separate wide pool, in-output donor back-copies)
        let mut io_items = Vec::with_capacity(blocks.len());
        let mut io_charges = Vec::with_capacity(blocks.len());
        let (mut i_lit, mut i_cmds, mut i_prog) = (0usize, 0usize, 0usize);
        for (bi, blk) in blocks.iter().enumerate() {
            let mut it = CompactInOutTape::from_lap(&laps[bi], h, min, blk.syms.crc, &all_cuts[bi]);
            it.end = blk.stream_end_crc;
            i_lit += it.lit_pool.len();
            i_cmds += it.cmds.len();
            i_prog += it.programme_bytes();
            io_charges.push(it.residency_charge(expanded_lens[bi]));
            io_items.push(it);
        }
        let res_io = residency_9w_grouped_x4(&io_charges, &raw_lens);
        if (h == 8 && min == 8) || (h == 16 && min == 8) {
            let (_, tb, fl) = eval_inout_tapes(&io_items, k, Some(&ref_decoded));
            assert_eq!(tb, EXPECTED_X1_BYTES);
            assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
            if h == 8 {
                inout_h8_items = io_items;
            } else {
                inout_h16_items = io_items;
            }
        }
        let pct_io = if ref_prog_x4 > 0 {
            100.0 * (i_prog * 4) as f64 / ref_prog_x4 as f64
        } else {
            0.0
        };
        if let Some(ref mut f) = grid_tsv {
            writeln!(
                f,
                "InOutDonor\t{}\t{}\t{}\t0\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{}",
                h, min, i_lit, i_cmds, i_prog, i_prog * 4, pct_io,
                res_io.groups_x4, res_io.windows_x4, res_io.over_20mib, res_io.median_bytes, res_io.max_bytes
            )
            .unwrap();
        }

        println!(
            "  (h={:2}, min={:2}): Ref32={:6.2} MB ({:3}/{}) | StreamLit={:6.2} MB ({:3}/{}) | InOut={:6.2} MB ({:3}/{})",
            h,
            min,
            (prog_x1 * 4) as f64 / 1e6,
            res_ref.over_20mib,
            res_ref.windows_x4,
            (s_prog * 4) as f64 / 1e6,
            res_st.over_20mib,
            res_st.windows_x4,
            (i_prog * 4) as f64 / 1e6,
            res_io.over_20mib,
            res_io.windows_x4,
        );
    }

    // Free `laps` early before Track 1B so memory stays lean!
    drop(laps);
    drop(all_cuts);

    // =========================================================================
    // TRACK 1B: Paid Zero-HashMap LexU Exactness, Sub-stage Cost & Residency
    // =========================================================================
    println!("\n=== TRACK 1B: Paid Zero-HashMap LexU Exactness & Programme Residency ===");
    let mut lexu_tsv = File::create(Path::new(out_dir).join("lexu_residency.tsv")).unwrap();
    writeln!(
        lexu_tsv,
        "rep\th\tmin\tcover\tbands\tdistinct\teq_merges\tcovered\tfallbacks\tlit_bytes_x1\twide_bytes_x1\tcmds_x1\tprog_bytes_x1\tprog_bytes_x4\tvs_ref_pct\tover_20mib\twindows_x4\trot_median_bytes\trot_max_bytes\tstrips_ms\telim_ms\tlex_ms\tcover_ms\twalk_ms\tcount_ms"
    )
    .unwrap();

    let mut lexu_packed_h8_cov: Vec<CompactPackedTape> = Vec::new();
    for &(h, min, cover) in &[(8u32, 8usize, false), (8, 8, true), (16, 8, false), (16, 8, true)] {
        let mut st_items = Vec::with_capacity(blocks.len());
        let mut pk_items = Vec::with_capacity(blocks.len());
        let mut io_items = Vec::with_capacity(blocks.len());
        let mut st_charges = Vec::with_capacity(blocks.len());
        let mut pk_charges = Vec::with_capacity(blocks.len());
        let mut io_charges = Vec::with_capacity(blocks.len());
        let mut agg = LexUStats::default();
        for (bi, blk) in blocks.iter().enumerate() {
            let (mr, cnt) = &all_max_runs[bi];
            let (mut s_t, mut i_t, s) =
                build_paid_lexu(mr, cnt, blk.syms.orig_ptr, blk.syms.crc, h, min, cover);
            s_t.end = blk.stream_end_crc;
            i_t.end = blk.stream_end_crc;
            let p_t = CompactPackedTape::from_stream_tape(&s_t);
            st_charges.push(s_t.residency_charge(expanded_lens[bi]));
            pk_charges.push(p_t.residency_charge(expanded_lens[bi]));
            io_charges.push(i_t.residency_charge(expanded_lens[bi]));
            agg.add(&s);
            st_items.push(s_t);
            pk_items.push(p_t);
            io_items.push(i_t);
        }
        let (_, tb1, fl1) = eval_stream_tapes(&st_items, k, Some(&ref_decoded));
        let (_, tb_pk, fl_pk) = eval_packed_tapes(&pk_items, k, Some(&ref_decoded));
        let (_, tb2, fl2) = eval_inout_tapes(&io_items, k, Some(&ref_decoded));
        assert_eq!(tb1, EXPECTED_X1_BYTES);
        assert_eq!(tb_pk, EXPECTED_X1_BYTES);
        assert_eq!(tb2, EXPECTED_X1_BYTES);
        assert_eq!(fl1.wrapping_mul(4), EXPECTED_X4_FOLD);
        assert_eq!(fl_pk.wrapping_mul(4), EXPECTED_X4_FOLD);
        assert_eq!(fl2.wrapping_mul(4), EXPECTED_X4_FOLD);

        let st_prog_x4: usize = st_items.iter().map(CompactStreamTape::programme_bytes).sum::<usize>() * 4;
        let pk_prog_x4: usize = pk_items.iter().map(CompactPackedTape::programme_bytes).sum::<usize>() * 4;
        let io_prog_x4: usize = io_items.iter().map(CompactInOutTape::programme_bytes).sum::<usize>() * 4;
        let res_st = residency_9w_grouped_x4(&st_charges, &raw_lens);
        let res_pk = residency_9w_grouped_x4(&pk_charges, &raw_lens);
        let res_io = residency_9w_grouped_x4(&io_charges, &raw_lens);

        let st_lit: usize = st_items.iter().map(|t| t.lit_pool.len()).sum();
        let st_wide: usize = st_items.iter().map(|t| t.wide_pool.len()).sum();
        let st_cmds: usize = st_items.iter().map(|t| t.cmds.len()).sum();
        let pk_cmds: usize = pk_items.iter().map(|t| t.wide_cmds.len()).sum();
        let io_lit: usize = io_items.iter().map(|t| t.lit_pool.len()).sum();
        let io_cmds: usize = io_items.iter().map(|t| t.cmds.len()).sum();

        for (rname, lb, wb, cn, px4, res) in [
            ("LexU_StreamLit", st_lit, st_wide, st_cmds, st_prog_x4, res_st),
            ("LexU_PackedPair", st_lit, st_wide, pk_cmds, pk_prog_x4, res_pk),
            ("LexU_InOut", io_lit, 0, io_cmds, io_prog_x4, res_io),
        ] {
            writeln!(
                lexu_tsv,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                rname, h, min, u8::from(cover),
                agg.thick_bands, agg.distinct_words, agg.eq_merges, agg.covered_words, agg.fallback_blocks,
                lb, wb, cn, px4 / 4, px4, 100.0 * px4 as f64 / ref_prog_x4 as f64,
                res.over_20mib, res.windows_x4, res.median_bytes, res.max_bytes,
                agg.strips_ns as f64 / 1e6, agg.elim_ns as f64 / 1e6,
                agg.lex_name_ns as f64 / 1e6, agg.cover_ns as f64 / 1e6,
                agg.order_walk_ns as f64 / 1e6, agg.count_ns as f64 / 1e6
            )
            .unwrap();
        }

        println!(
            "  LexU h={:2} cov={}: bands={} distinct={} eq={} cov={} fb={} | Stream={:.2} MB ({}/{}) | Packed={:.2} MB ({}/{}, max={:.2} MB) | InOut={:.2} MB ({}/{})",
            h, u8::from(cover), agg.thick_bands, agg.distinct_words, agg.eq_merges, agg.covered_words, agg.fallback_blocks,
            st_prog_x4 as f64 / 1e6, res_st.over_20mib, res_st.windows_x4,
            pk_prog_x4 as f64 / 1e6, res_pk.over_20mib, res_pk.windows_x4, res_pk.max_bytes as f64 / 1e6,
            io_prog_x4 as f64 / 1e6, res_io.over_20mib, res_io.windows_x4,
        );
        if h == 8 && cover {
            lexu_packed_h8_cov = pk_items;
        }
    }

    // =========================================================================
    // HYBRID ROUTER TRAINING ON w00..w03 (blocks 0..152) -> FROZEN -> HELD-OUT w04..w11
    // =========================================================================
    let train_end = 152usize; // w00 (37) + w01 (26) + w02 (42) + w03 (47) = 152 blocks
    let train_blocks = &blocks[..train_end];
    let heldout_blocks = &blocks[train_end..];
    println!(
        "\n=== TRACK 2C: Hybrid Router Freeze (train w00..w03={} blks, heldout w04..w11={} blks) ===",
        train_blocks.len(),
        heldout_blocks.len()
    );
    let mut best_ratio = 0.0f64;
    let mut best_train_cpu = f64::MAX;
    for &cand_ratio in &[0.0, 0.05, 0.08, 0.12, 0.20, 1.0] {
        let (cw, n_isl, n_open, _, _) =
            run_hybrid_pipeline(train_blocks, k, 400_000, cand_ratio, 16, 8, None);
        println!(
            "  train ratio<={:.2}: island={} open={} cpu={:.1} ms wall={:.1} ms",
            cand_ratio,
            n_isl,
            n_open,
            cw.cpu_ms(),
            cw.wall_ms()
        );
        if cw.cpu_ms() < best_train_cpu {
            best_train_cpu = cw.cpu_ms();
            best_ratio = cand_ratio;
        }
    }
    println!(
        "  FROZEN hybrid rule on train: n >= 400_000 && runs/n <= {:.2} (train best cpu={:.1} ms)",
        best_ratio, best_train_cpu
    );

    let mut hybrid_tsv = File::create(Path::new(out_dir).join("hybrid_split.tsv")).unwrap();
    writeln!(
        hybrid_tsv,
        "split\tarm\tisland_blocks\topen_blocks\twall_ms\tcpu_ms\tdelay_ms"
    )
    .unwrap();
    for &(label, ratio) in &[
        ("pure_open", 0.0),
        ("frozen_train", best_ratio),
        ("selective_r08", 0.08),
        ("pure_lexu_h16", 1.0),
    ] {
        let (cw, ni, no, tb, _) = run_hybrid_pipeline(
            heldout_blocks,
            k,
            400_000,
            ratio,
            16,
            8,
            Some(&ref_decoded[train_end..]),
        );
        let expected_ho: usize = expanded_lens[train_end..].iter().sum();
        assert_eq!(tb, expected_ho);
        writeln!(
            hybrid_tsv,
            "heldout_w04_w11\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}",
            label,
            ni,
            no,
            cw.wall_ms(),
            cw.cpu_ms(),
            cw.delay_ms()
        )
        .unwrap();
        println!(
            "  heldout {:15}: island={:3} open={:3} cpu={:6.1} ms wall={:6.1} ms",
            label,
            ni,
            no,
            cw.cpu_ms(),
            cw.wall_ms()
        );
    }

    // =========================================================================
    // COMPLETE ACQUISITION-TO-DELIVERY 5-ROUND INTERLEAVED TIMING LEDGER
    // =========================================================================
    println!("\n=== 5-ROUND INTERLEAVED TIMING LEDGER (ALL 431 WIKIDATA BLOCKS, x1) ===");
    let arm_names = [
        "B0_Open_Shipped",
        "B1_Ref32_Supplied",
        "R_StreamLit_h8_Supplied",
        "R_PackedPair_h8_Supplied",
        "R_LexU_Packed_h8_cov_Sup",
        "R_InOut_h8_Supplied",
        "R_StreamLit_h16_Supplied",
        "R_InOut_h16_Supplied",
        "T1B_LexU_h8_Paid",
        "T1B_LexU_h16_Paid",
        "T1B_LexU_InOut_h16_Paid",
    ];
    let n_arms = arm_names.len();
    let n_rounds = 5usize;

    let mut rounds_tsv = File::create(Path::new(out_dir).join("ledger_rounds.tsv")).unwrap();
    writeln!(
        rounds_tsv,
        "round\tarm\twall_ms\tcpu_ms\tdelay_ms\tmtf_ms\tacq_ms\teval_ms"
    )
    .unwrap();

    let mut arm_walls = vec![Vec::new(); n_arms];
    let mut arm_cpus = vec![Vec::new(); n_arms];
    let mut arm_mtfs = vec![Vec::new(); n_arms];
    let mut arm_acqs = vec![Vec::new(); n_arms];
    let mut arm_evals = vec![Vec::new(); n_arms];

    for round in 0..=n_rounds {
        for slot in 0..n_arms {
            let aid = (slot + round * 3) % n_arms;
            let (total_cw, mtf_ms, acq_ms, eval_ms) = match aid {
                0 => {
                    let (st, _, _) = run_shipped_open(&blocks, k, Some(&ref_decoded));
                    (
                        st.total,
                        st.mtf_ns as f64 / 1e6,
                        st.invert_ns as f64 / 1e6,
                        (st.rle_ns + st.crc_fold_ns) as f64 / 1e6,
                    )
                }
                1 => {
                    let (cw, tb, fl) = eval_ref_islands(&ref_h8_items, k, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    (cw, 0.0, 0.0, cw.cpu_ms())
                }
                2 => {
                    let (cw, tb, fl) = eval_stream_tapes(&stream_h8_items, k, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    (cw, 0.0, 0.0, cw.cpu_ms())
                }
                3 => {
                    let (cw, tb, fl) = eval_packed_tapes(&packed_h8_items, k, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    (cw, 0.0, 0.0, cw.cpu_ms())
                }
                4 => {
                    let (cw, tb, fl) = eval_packed_tapes(&lexu_packed_h8_cov, k, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    (cw, 0.0, 0.0, cw.cpu_ms())
                }
                5 => {
                    let (cw, tb, fl) = eval_inout_tapes(&inout_h8_items, k, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    (cw, 0.0, 0.0, cw.cpu_ms())
                }
                6 => {
                    let (cw, tb, fl) = eval_stream_tapes(&stream_h16_items, k, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    (cw, 0.0, 0.0, cw.cpu_ms())
                }
                7 => {
                    let (cw, tb, fl) = eval_inout_tapes(&inout_h16_items, k, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    (cw, 0.0, 0.0, cw.cpu_ms())
                }
                8 => {
                    let (mcw, acw, ecw, _, tb, fl) =
                        run_paid_lexu_pipeline(&blocks, k, 8, 8, true, false, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    let mut tot = mcw;
                    tot.add(acw);
                    tot.add(ecw);
                    (tot, mcw.cpu_ms(), acw.cpu_ms(), ecw.cpu_ms())
                }
                9 => {
                    let (mcw, acw, ecw, _, tb, fl) =
                        run_paid_lexu_pipeline(&blocks, k, 16, 8, true, false, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    let mut tot = mcw;
                    tot.add(acw);
                    tot.add(ecw);
                    (tot, mcw.cpu_ms(), acw.cpu_ms(), ecw.cpu_ms())
                }
                10 => {
                    let (mcw, acw, ecw, _, tb, fl) =
                        run_paid_lexu_pipeline(&blocks, k, 16, 8, false, true, None);
                    assert_eq!(tb, EXPECTED_X1_BYTES);
                    assert_eq!(fl.wrapping_mul(4), EXPECTED_X4_FOLD);
                    let mut tot = mcw;
                    tot.add(acw);
                    tot.add(ecw);
                    (tot, mcw.cpu_ms(), acw.cpu_ms(), ecw.cpu_ms())
                }
                _ => unreachable!(),
            };

            if round > 0 {
                arm_walls[aid].push(total_cw.wall_ms());
                arm_cpus[aid].push(total_cw.cpu_ms());
                arm_mtfs[aid].push(mtf_ms);
                arm_acqs[aid].push(acq_ms);
                arm_evals[aid].push(eval_ms);
                writeln!(
                    rounds_tsv,
                    "{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
                    round,
                    arm_names[aid],
                    total_cw.wall_ms(),
                    total_cw.cpu_ms(),
                    total_cw.delay_ms(),
                    mtf_ms,
                    acq_ms,
                    eval_ms
                )
                .unwrap();
            }
        }
        if round == 0 {
            println!("  warmup round complete");
        } else {
            println!("  timed round {round}/{n_rounds} complete");
        }
    }

    let mut summary_tsv = File::create(Path::new(out_dir).join("ledger_summary.tsv")).unwrap();
    writeln!(
        summary_tsv,
        "arm\tmed_wall_ms\tmed_cpu_ms\tvs_B0_cpu\tvs_B1_sup_cpu\tmed_mtf_ms\tmed_acq_ms\tmed_eval_ms"
    )
    .unwrap();

    let b0_med_cpu = median_f64(&mut arm_cpus[0].clone());
    let b1_med_cpu = median_f64(&mut arm_cpus[1].clone());
    println!("\n=== SUMMARY (median of 5 interleaved rounds, x1 = 431 Wikidata blocks) ===");
    println!(
        "  (Shared Huffman scan context: wall={:.2} ms, cpu={:.2} ms)",
        scan_cw.wall_ms(),
        scan_cw.cpu_ms()
    );
    for aid in 0..n_arms {
        let mw = median_f64(&mut arm_walls[aid].clone());
        let mc = median_f64(&mut arm_cpus[aid].clone());
        let mm = median_f64(&mut arm_mtfs[aid].clone());
        let ma = median_f64(&mut arm_acqs[aid].clone());
        let me = median_f64(&mut arm_evals[aid].clone());
        writeln!(
            summary_tsv,
            "{}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.2}\t{:.2}\t{:.2}",
            arm_names[aid],
            mw,
            mc,
            mc / b0_med_cpu,
            mc / b1_med_cpu,
            mm,
            ma,
            me
        )
        .unwrap();
        println!(
            "  {:25}: wall={:7.2} ms  cpu={:7.2} ms  ({:.3}x B0, {:.3}x B1_sup) | mtf={:5.1} acq={:6.1} eval={:5.1}",
            arm_names[aid],
            mw,
            mc,
            mc / b0_med_cpu,
            mc / b1_med_cpu,
            mm,
            ma,
            me
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use util::coalesce_runs_from_bytes;

    /// Construct exact cyclic forward BWT `(L, counts, orig_ptr)` for any non-empty pre-RLE1 word `x`.
    fn make_bwt(x: &[u8]) -> (Vec<u8>, [u32; 256], u32) {
        let n = x.len();
        let mut rots: Vec<usize> = (0..n).collect();
        rots.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = x[(a + k) % n];
                let cb = x[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let mut l = Vec::with_capacity(n);
        let mut counts = [0u32; 256];
        let mut orig_ptr = 0u32;
        for (row, &start) in rots.iter().enumerate() {
            if start == 0 {
                orig_ptr = row as u32;
            }
            let b = x[(start + n - 1) % n];
            l.push(b);
            counts[b as usize] += 1;
        }
        (l, counts, orig_ptr)
    }

    fn rle1_encode_valid(raw_out: &[u8]) -> Vec<u8> {
        let mut enc = Vec::new();
        let mut i = 0usize;
        while i < raw_out.len() {
            let b = raw_out[i];
            let mut j = i + 1;
            while j < raw_out.len() && raw_out[j] == b && j - i < 259 {
                j += 1;
            }
            let len = j - i;
            if len >= 4 {
                enc.extend_from_slice(&[b, b, b, b, (len - 4) as u8]);
            } else {
                for _ in 0..len {
                    enc.push(b);
                }
            }
            i = j;
        }
        enc
    }

    fn verify_word_all_arms(decoded_expected: &[u8]) {
        let pre_rle = rle1_encode_valid(decoded_expected);
        let k = Kernels::detect();
        let mut unrle_chk = Vec::new();
        rle::unrle(&pre_rle, &mut unrle_chk, k).unwrap();
        assert_eq!(unrle_chk, decoded_expected);
        let crc = crc32(decoded_expected, k);

        let (l, counts, orig_ptr) = make_bwt(&pre_rle);
        let mut mr = Vec::new();
        let mut cnt2 = [0u32; 256];
        let n = coalesce_runs_from_bytes(&l, &mut mr, &mut cnt2);
        assert_eq!(n, pre_rle.len());
        assert_eq!(cnt2, counts);

        // 1. Verify dense Lap + RefIsland + CompactStream + CompactInOut across h in {1, 2, 4, 8}
        let lap = Lap::from_max_runs(&mr, &counts, orig_ptr as usize);
        assert_eq!(lap.bytes, pre_rle);
        let cuts = classify_rle1(&lap.bytes);

        let mut out = Vec::new();
        let mut donor_pos = Vec::new();
        for &h in &[1u32, 2, 4, 8] {
            for &min in &[1usize, 4, 8] {
                let ref_it = RefIslandItem::build(&lap, h, min, crc, &cuts);
                ref_it.direct(&mut out);
                assert_eq!(out, decoded_expected, "RefIsland mismatch h={h} min={min}");

                let st_it = CompactStreamTape::from_lap(&lap, h, min, crc, &cuts);
                st_it.direct(&mut out);
                assert_eq!(out, decoded_expected, "StreamLit mismatch h={h} min={min}");

                let pk_it = CompactPackedTape::from_stream_tape(&st_it);
                pk_it.direct(&mut out);
                assert_eq!(out, decoded_expected, "PackedPair mismatch h={h} min={min}");

                let io_it = CompactInOutTape::from_lap(&lap, h, min, crc, &cuts);
                io_it.direct(&mut out, &mut donor_pos);
                assert_eq!(out, decoded_expected, "InOutDonor mismatch h={h} min={min}");

                for &cover in &[false, true] {
                    let (lst, lio, _) = build_paid_lexu(&mr, &counts, orig_ptr, crc, h, min, cover);
                    lst.direct(&mut out);
                    assert_eq!(out, decoded_expected, "LexU StreamLit mismatch h={h} min={min} cov={cover}");
                    let lpk = CompactPackedTape::from_stream_tape(&lst);
                    lpk.direct(&mut out);
                    assert_eq!(out, decoded_expected, "LexU PackedPair mismatch h={h} min={min} cov={cover}");
                    lio.direct(&mut out, &mut donor_pos);
                    assert_eq!(out, decoded_expected, "LexU InOut mismatch h={h} min={min} cov={cover}");
                }
            }
        }

        // 2. Verify Survivor-Mask Round-1 & Round-2 bijections preserve exact single-cycle reachability!
        let mut runs0 = Vec::new();
        let n0 = initial_edge_runs(&mr, &counts, orig_ptr, &mut runs0);
        let perm0 = survivor::verify_bijection(&runs0, n0);
        assert_eq!(perm0.len(), n0);
        let mut sc = SurvivorScratch::default();
        let mut runs1 = Vec::new();
        let mut runs2 = Vec::new();
        let (n1, _m1, _) = contract_round(&runs0, n0, orig_ptr, 2, &mut sc, &mut runs1);
        let perm1 = survivor::verify_bijection(&runs1, n1);
        assert_eq!(perm1.len(), n1);
        let (n2, _m2, _) = contract_round(&runs1, n1, _m1, 1, &mut sc, &mut runs2);
        let perm2 = survivor::verify_bijection(&runs2, n2);
        assert_eq!(perm2.len(), n2);
    }

    #[test]
    fn test_slots_prefix_xor_and_rank() {
        let mut s = survivor::Slots::default();
        let n = 2000usize;
        s.prepare(n);
        let ranges = [(5u32, 13u32), (60, 100), (511, 2), (513, 520), (1990, 10)];
        let mut expected = vec![true; n];
        for &(a, w) in &ranges {
            s.take(a, w);
            for i in a..a + w {
                expected[i as usize] = false;
            }
        }
        s.index(n);
        let mut running = 0u32;
        for i in 0..n {
            assert_eq!(s.rank(i as u32), running, "rank mismatch at {i}");
            if expected[i] {
                running += 1;
            }
        }
        assert_eq!(s.mass, running);
    }

    #[test]
    fn test_edge_cases_all_arms() {
        // 1-byte, 2-byte, all-same-byte (n=500 -> dense RLE1!), periodic, overlapping RLE1,
        // repeated wide excursions containing RLE1 runs and adjacent to RLE1 counts!
        verify_word_all_arms(b"x");
        verify_word_all_arms(b"xy");
        verify_word_all_arms(&vec![b'A'; 500]);
        verify_word_all_arms(&b"abcabcabcabcabcabcabcabcabcabc".repeat(4));
        verify_word_all_arms(&b"aaaa".repeat(20));
        verify_word_all_arms(b"aaaaabbbbbcccccaaaaabbbbbccccc");
        // Repeated wide excursion containing an RLE1 run inside AND clean copies elsewhere:
        let mut tricky = Vec::new();
        for i in 0..25u8 {
            tricky.extend_from_slice(b"the_quick_brown_fox_jumps_over_aaaa");
            tricky.extend(std::iter::repeat_n(b'a', (i % 7) as usize));
            tricky.extend_from_slice(b"_lazy_dog_0123456789_");
            tricky.push(b'0' + (i % 10));
        }
        verify_word_all_arms(&tricky);
        // Pseudorandom high-entropy guard
        let mut rnd = Vec::with_capacity(4096);
        let mut state = 0x1234_5678_9abc_def0u64;
        for _ in 0..4096 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            rnd.push((state & 0xFF) as u8);
        }
        verify_word_all_arms(&rnd);
    }
}
