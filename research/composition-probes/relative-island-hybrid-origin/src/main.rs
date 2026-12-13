#![forbid(unsafe_code)]

use mibz2::Kernels;
use relative_island_hybrid_origin::{
    corpus::{fold, scan_stream},
    open_param::OpenParam,
    part1_factorial::{Cursor, Lap, SuppliedArm, TapeKind},
    part2_origins::{
        run_c1_ephemeral_open_island, run_c2_joint_zerotape, run_c3_reldest_2pass,
        run_c4_reldest_4lane, run_ctrl_mibz2, run_ctrl_ref_island, PaidLedger,
    },
};
use std::time::Instant;

fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

fn min_f64(vals: &[f64]) -> f64 {
    vals.iter().copied().fold(f64::INFINITY, f64::min)
}

fn max_f64(vals: &[f64]) -> f64 {
    vals.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

fn run_part1(bz2_path: &str, rounds: usize) {
    let k = Kernels::detect();
    let data = std::fs::read(bz2_path).expect("read bz2");
    let raw = mibz2::decode(&data).expect("mibz2 decode oracle");
    assert_eq!(raw.len(), 209_700_196, "expected pinned Wikidata x1 length");
    let blocks = scan_stream(&data);
    assert_eq!(blocks.len(), 431, "expected 431 blocks");

    // Verify exact x4 fold matches PR #3053 constant.
    let mut expected_fold_x1 = 0u64;
    let mut pos = 0usize;
    let mut laps = Vec::with_capacity(blocks.len());
    let t_prep = Instant::now();
    let mut dense_ms = 0.0f64;
    let mut classify_ms = 0.0f64;
    for blk in &blocks {
        let t0 = Instant::now();
        let lap = Lap::from_symbols(&blk.syms, k);
        dense_ms += t0.elapsed().as_secs_f64() * 1e3;
        let t1 = Instant::now();
        let cuts = Cursor::classify(&lap.bytes);
        classify_ms += t1.elapsed().as_secs_f64() * 1e3;

        let mut dec = Vec::new();
        mibz2::rle::unrle(&lap.bytes, &mut dec, k).unwrap();
        assert_eq!(&dec[..], &raw[pos..pos + dec.len()]);
        expected_fold_x1 = fold(expected_fold_x1, &dec);
        pos += dec.len();
        laps.push((lap, blk.syms.crc, blk.stream_end_crc, cuts));
    }
    assert_eq!(pos, raw.len());
    assert_eq!(
        expected_fold_x1.wrapping_mul(4),
        2_207_528_678_264_994_632,
        "x4 fold must match PR #3053"
    );
    eprintln!(
        "part1_prep_done blocks={} dense_lap_ms={:.2} classify_ms={:.2} total_prep_ms={:.2}",
        laps.len(),
        dense_ms,
        classify_ms,
        t_prep.elapsed().as_secs_f64() * 1e3
    );

    // 2x3 obligation factorial grid (x1 = 209,700,196 B, 1T).
    let arm_specs: Vec<(&str, TapeKind, bool)> = vec![
        ("B_dense", TapeKind::Raw, false),
        ("B_sparse", TapeKind::Raw, true),
        ("R_dense", TapeKind::Returns { h: 16 }, false),
        ("R_sparse", TapeKind::Returns { h: 16 }, true),
        ("I_dense", TapeKind::Islands { h: 8, min: 8 }, false),
        ("C_sparse", TapeKind::Islands { h: 8, min: 8 }, true),
    ];

    let arms: Vec<SuppliedArm> = arm_specs
        .iter()
        .map(|&(name, kind, sparse)| SuppliedArm::build(name, &laps, kind, sparse))
        .collect();

    // Parity + warmup pass
    for arm in &arms {
        let (nb, f, _, _, _) = arm.eval(1, k, Some(&raw));
        assert_eq!(nb, raw.len());
        assert_eq!(f, expected_fold_x1);
        let _ = arm.eval(1, k, None);
    }

    // Interleaved rounds
    let mut totals: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut evals: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut crcs: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        for idx in 0..arms.len() {
            let i = (idx + r) % arms.len();
            let (nb, f, tot, ev, cr) = arms[i].eval(1, k, None);
            assert_eq!((nb, f), (raw.len(), expected_fold_x1));
            totals[i].push(tot);
            evals[i].push(ev);
            crcs[i].push(cr);
        }
    }

    println!("# PART1_FACTORIAL (Wikidata x1, 431 blocks, 209700196 B, 1T, {rounds} interleaved rounds)");
    println!("arm\tsparse\tpairs\tops\tpool_B\tlit_B\twide_B\tstops\tprog_B\tmed_ms\tmin_ms\tmax_ms\teval_ms\tcrc_ms");
    for (i, arm) in arms.iter().enumerate() {
        let st = arm.stats();
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
            arm.name,
            arm.sparse,
            st.pairs,
            st.ops,
            st.pool_bytes,
            st.literal_bytes,
            st.distinct_wide_bytes,
            st.stops,
            st.logical_prog_bytes,
            median(&totals[i]),
            min_f64(&totals[i]),
            max_f64(&totals[i]),
            median(&evals[i]),
            median(&crcs[i]),
        );
    }

    // Paired ratios on total_ms and eval_ms
    let idx_of = |name: &str| arms.iter().position(|a| a.name == name).unwrap();
    println!("\n# PART1_PAIRED_RATIOS");
    println!("contrast\ttotal_med_ratio\teval_med_ratio\ttotal_min_ratio\ttotal_max_ratio");
    for (num, den) in [
        ("B_sparse", "B_dense"),
        ("R_sparse", "R_dense"),
        ("C_sparse", "I_dense"),
        ("I_dense", "R_dense"),
        ("C_sparse", "R_sparse"),
        ("C_sparse", "B_sparse"),
        ("R_sparse", "B_sparse"),
    ] {
        let a = idx_of(num);
        let b = idx_of(den);
        let rt: Vec<f64> = (0..rounds).map(|r| totals[a][r] / totals[b][r]).collect();
        let re: Vec<f64> = (0..rounds).map(|r| evals[a][r] / evals[b][r]).collect();
        println!(
            "{num}/{den}\t{:.5}\t{:.5}\t{:.5}\t{:.5}",
            median(&rt),
            median(&re),
            min_f64(&rt),
            max_f64(&rt)
        );
    }

    // Drop the 6 factorial arms before building the (h, min) sweep to keep RAM small.
    drop(arms);

    // (h, min) coalescing & memory frontier (sparse vs dense).
    println!("\n# PART1_THRESHOLD_FRONTIER (Wikidata x1, 1T, 3 rounds per config)");
    println!("h\tmin\tmode\tpairs\tops\tlit_B\twide_B\tpool_B\tprog_B\tmed_ms\teval_ms\tcrc_ms");
    let grid = [
        (4u32, 4usize),
        (8, 4),
        (8, 8),
        (8, 16),
        (16, 8),
        (16, 16),
        (16, 32),
        (32, 8),
    ];
    for &(h, min_len) in &grid {
        let kind = TapeKind::Islands { h, min: min_len };
        for sparse in [false, true] {
            let arm = SuppliedArm::build("sweep", &laps, kind, sparse);
            let st = arm.stats();
            // Parity + warmup
            let (nb, f, _, _, _) = arm.eval(1, k, Some(&raw));
            assert_eq!((nb, f), (raw.len(), expected_fold_x1));
            let mut ts = Vec::new();
            let mut es = Vec::new();
            let mut cs = Vec::new();
            for _ in 0..3 {
                let (nb, f, t, e, c) = arm.eval(1, k, None);
                assert_eq!((nb, f), (raw.len(), expected_fold_x1));
                ts.push(t);
                es.push(e);
                cs.push(c);
            }
            println!(
                "{h}\t{min_len}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}",
                if sparse { "sparse" } else { "dense" },
                st.pairs,
                st.ops,
                st.literal_bytes,
                st.distinct_wide_bytes,
                st.pool_bytes,
                st.logical_prog_bytes,
                median(&ts),
                median(&es),
                median(&cs),
            );
        }
    }
}

fn print_ledger_row(list: &[PaidLedger], scan_med_ms: f64) {
    let tot: Vec<f64> = list.iter().map(|x| x.total_ms).collect();
    let mtf: Vec<f64> = list.iter().map(|x| x.mtf_ms).collect();
    let con: Vec<f64> = list.iter().map(|x| x.construct_ms).collect();
    let acq: Vec<f64> = list.iter().map(|x| x.acquire_ms).collect();
    let ev: Vec<f64> = list.iter().map(|x| x.eval_rle_ms).collect();
    let pl: Vec<f64> = list.iter().map(|x| x.place_ms).collect();
    let cr: Vec<f64> = list.iter().map(|x| x.crc_fold_ms).collect();
    let last = &list[0];
    let med_tot = median(&tot);
    println!(
        "{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}",
        last.arm,
        last.open_blocks,
        last.fallback_blocks,
        med_tot,
        min_f64(&tot),
        max_f64(&tot),
        med_tot + scan_med_ms,
        median(&mtf),
        median(&con),
        median(&acq),
        median(&ev),
        median(&pl),
        median(&cr),
        last.persistent_bytes,
        last.peak_worker_bytes,
        last.logical_intermediate_writes,
        last.sparse_stops,
        last.seam_events,
    );
}

fn load_and_verify_scan(bz2_path: &str) -> (Vec<u8>, Vec<relative_island_hybrid_origin::corpus::ScannedBlock>, f64, u64) {
    let k = Kernels::detect();
    let data = std::fs::read(bz2_path).expect("read bz2");
    let raw = mibz2::decode(&data).expect("mibz2 decode oracle");
    assert_eq!(raw.len(), 209_700_196);

    let mut scan_times = Vec::new();
    let mut blocks = Vec::new();
    for _ in 0..3 {
        let ts = Instant::now();
        blocks = scan_stream(&data);
        scan_times.push(ts.elapsed().as_secs_f64() * 1e3);
    }
    let scan_med_ms = median(&scan_times);
    assert_eq!(blocks.len(), 431);

    let mut expected_fold_x1 = 0u64;
    let mut pos = 0usize;
    let mut open = mibz2::bwt::OpenCells::default();
    let mut ll = Vec::new();
    let mut pre = Vec::new();
    let mut dec = Vec::new();
    for blk in &blocks {
        let mut counts = [0u32; 256];
        ll.clear();
        mibz2::mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
        mibz2::bwt::InverseBwt::invert(&mut open, &ll, &counts, blk.syms.orig_ptr, &mut pre);
        dec.clear();
        mibz2::rle::unrle(&pre, &mut dec, k).unwrap();
        assert_eq!(&dec[..], &raw[pos..pos + dec.len()]);
        expected_fold_x1 = fold(expected_fold_x1, &dec);
        pos += dec.len();
    }
    assert_eq!(pos, raw.len());
    assert_eq!(expected_fold_x1.wrapping_mul(4), 2_207_528_678_264_994_632);
    (raw, blocks, scan_med_ms, expected_fold_x1)
}

fn run_part2_ref(bz2_path: &str) {
    let k = Kernels::detect();
    let (raw, blocks, scan_med_ms, expected_fold_x1) = load_and_verify_scan(bz2_path);
    println!("# PART2_REF_CONTROL (Wikidata x1, 431 blocks, 209700196 B, 1T, 1 verified round; scan_med_ms={scan_med_ms:.3})");
    println!("arm\topen_blk\tfb_blk\tmed_ms\tmin_ms\tmax_ms\te2e_ms\tmtf_ms\tcon_ms\tacq_ms\teval_ms\tplace_ms\tcrc_ms\tpersist_B\tpeak_wkr_B\tinterm_W_B\tstops\tseams");
    let ref_parity = run_ctrl_ref_island(&blocks, 1, k, Some(&raw));
    assert_eq!((ref_parity.total_bytes, ref_parity.fold), (raw.len(), expected_fold_x1));
    print_ledger_row(&[ref_parity], scan_med_ms);
}

fn run_part2_fast(bz2_path: &str, rounds: usize) {
    let k = Kernels::detect();
    let (raw, blocks, scan_med_ms, expected_fold_x1) = load_and_verify_scan(bz2_path);

    println!("# PART2_UPSTREAM_SCAN (Wikidata x1, 431 blocks, 11854933 B compressed)");
    println!("scan_med_ms\t{:.3}", scan_med_ms);

    type ArmFn<'a> = Box<dyn Fn(Option<&[u8]>) -> PaidLedger + 'a>;
    let arm_fns: Vec<(&str, ArmFn<'_>)> = vec![
        ("CTRL_MIBZ2", Box::new(|r| run_ctrl_mibz2(&blocks, 1, k, r))),
        (
            "C1_EPHEM_ISLAND_h8_m8",
            Box::new(|r| run_c1_ephemeral_open_island(&blocks, 1, 8, 8, k, r)),
        ),
        (
            "C1_EPHEM_ISLAND_h16_m8",
            Box::new(|r| run_c1_ephemeral_open_island(&blocks, 1, 16, 8, k, r)),
        ),
        (
            "C1_EPHEM_ISLAND_h16_m32",
            Box::new(|r| run_c1_ephemeral_open_island(&blocks, 1, 16, 32, k, r)),
        ),
        (
            "C2a_ZEROTAPE_INLINE_RLE_h16",
            Box::new(|r| run_c2_joint_zerotape(&blocks, 1, 16, true, k, r)),
        ),
        (
            "C2b_ZEROTAPE_AVX2_RLE_h16",
            Box::new(|r| run_c2_joint_zerotape(&blocks, 1, 16, false, k, r)),
        ),
        (
            "C3_RELDEST_2PASS_h16",
            Box::new(|r| run_c3_reldest_2pass(&blocks, 1, 16, k, r)),
        ),
        (
            "C4a_RELDEST_4L_SETTLED_h16",
            Box::new(|r| run_c4_reldest_4lane(&blocks, 1, 16, true, k, r)),
        ),
        (
            "C4b_RELDEST_4L_UNPLACED_h16",
            Box::new(|r| run_c4_reldest_4lane(&blocks, 1, 16, false, k, r)),
        ),
        (
            "C4a_RELDEST_4L_SETTLED_h8",
            Box::new(|r| run_c4_reldest_4lane(&blocks, 1, 8, true, k, r)),
        ),
        (
            "C4b_RELDEST_4L_UNPLACED_h8",
            Box::new(|r| run_c4_reldest_4lane(&blocks, 1, 8, false, k, r)),
        ),
    ];

    // Parity pass (all 11 arms verified byte-for-byte against libbzip2/mibz2 oracle)
    for (name, f) in &arm_fns {
        let p = f(Some(&raw));
        assert_eq!(
            (p.total_bytes, p.fold),
            (raw.len(), expected_fold_x1),
            "parity failed for {name}"
        );
        eprintln!("parity_ok {name} total_ms={:.1} open={} fb={}", p.total_ms, p.open_blocks, p.fallback_blocks);
    }

    // Interleaved timed rounds
    let mut runs: Vec<Vec<PaidLedger>> = vec![Vec::with_capacity(rounds); arm_fns.len()];
    for r in 0..rounds {
        for idx in 0..arm_fns.len() {
            let i = (idx + r) % arm_fns.len();
            let l = arm_fns[i].1(None);
            assert_eq!((l.total_bytes, l.fold), (raw.len(), expected_fold_x1));
            runs[i].push(l);
        }
        eprintln!("round {}/{rounds} done", r + 1);
    }

    println!("\n# PART2_PAID_LEDGER (Wikidata x1, 431 blocks, 209700196 B, 1T, {rounds} interleaved rounds; scan_med_ms={scan_med_ms:.3} excluded from total_ms, included in e2e_ms)");
    println!("arm\topen_blk\tfb_blk\tmed_ms\tmin_ms\tmax_ms\te2e_ms\tmtf_ms\tcon_ms\tacq_ms\teval_ms\tplace_ms\tcrc_ms\tpersist_B\tpeak_wkr_B\tinterm_W_B\tstops\tseams");
    for list in &runs {
        print_ledger_row(list, scan_med_ms);
    }

    println!("\n# PART2_PAIRED_VS_CTRL_MIBZ2 (post-scan total_ms)");
    println!("arm\tmed_ratio\tmin_ratio\tmax_ratio");
    for i in 1..runs.len() {
        let ratios: Vec<f64> = (0..rounds)
            .map(|r| runs[i][r].total_ms / runs[0][r].total_ms)
            .collect();
        println!(
            "{}\t{:.5}\t{:.5}\t{:.5}",
            runs[i][0].arm,
            median(&ratios),
            min_f64(&ratios),
            max_f64(&ratios),
        );
    }
}

fn run_census(bz2_path: &str) {
    let k = Kernels::detect();
    let data = std::fs::read(bz2_path).expect("read bz2");
    let blocks = scan_stream(&data);
    let mut open = OpenParam::new();
    let mut ll = Vec::new();

    println!("# CENSUS (431 blocks, OpenParam h=8 and h=16 structure + RLE1 quartet census)");
    let mut total_blocks = 0usize;
    let mut large_blocks = 0usize;
    let mut zero_quad_blocks = 0usize;
    let mut zero_quad_bytes = 0usize;
    let mut total_pre_bytes = 0usize;
    let mut total_quads = 0usize;
    let mut h8_m = 0usize;
    let mut h8_spell = 0usize;
    let mut h8_bands = 0usize;
    let mut h16_m = 0usize;
    let mut h16_spell = 0usize;
    let mut h16_bands = 0usize;
    let mut h16_le32_visits = 0usize;
    let mut h16_gt32_visits = 0usize;
    let mut h16_le32_bytes = 0usize;
    let mut h16_gt32_bytes = 0usize;

    for blk in &blocks {
        total_blocks += 1;
        let mut counts = [0u32; 256];
        ll.clear();
        mibz2::mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        total_pre_bytes += n;
        let lap = Lap::from_column(&ll, counts, blk.syms.orig_ptr as usize);
        let cuts = Cursor::classify(&lap.bytes);
        total_quads += cuts.len();
        if cuts.is_empty() {
            zero_quad_blocks += 1;
            zero_quad_bytes += n;
        }
        if n >= 4096 {
            large_blocks += 1;
            if open.construct(&ll, &counts, blk.syms.orig_ptr, 8, false).is_some() {
                h8_m += open.m as usize;
                h8_spell += open.spelling.len();
                h8_bands += open.num_bands;
            }
            if open.construct(&ll, &counts, blk.syms.orig_ptr, 16, false).is_some() {
                h16_m += open.m as usize;
                h16_spell += open.spelling.len();
                h16_bands += open.num_bands;
                // Count visit/byte split between <=32B irregular/short words vs >32B regular long excursions.
                let mut row = open.mark;
                for _ in 0..open.m {
                    let (next, code) = open.step(row);
                    row = next;
                    let wlen = open.meta[code as usize].len as usize;
                    if wlen <= 32 {
                        h16_le32_visits += 1;
                        h16_le32_bytes += wlen;
                    } else {
                        h16_gt32_visits += 1;
                        h16_gt32_bytes += wlen;
                    }
                }
            }
        }
    }

    println!("total_blocks\t{total_blocks}");
    println!("large_blocks_ge4096\t{large_blocks}");
    println!("total_pre_bytes\t{total_pre_bytes}");
    println!("total_rle1_quads\t{total_quads}");
    println!("zero_quad_blocks\t{zero_quad_blocks}");
    println!("zero_quad_bytes\t{zero_quad_bytes}");
    println!("h8_retained_m\t{h8_m}");
    println!("h8_spelling_B\t{h8_spell}");
    println!("h8_bands\t{h8_bands}");
    println!("h16_retained_m\t{h16_m}");
    println!("h16_spelling_B\t{h16_spell}");
    println!("h16_bands\t{h16_bands}");
    println!("h16_le32_visits\t{h16_le32_visits}");
    println!("h16_le32_bytes\t{h16_le32_bytes}");
    println!("h16_gt32_visits\t{h16_gt32_visits}");
    println!("h16_gt32_bytes\t{h16_gt32_bytes}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage: {} <part1|part2-ref|part2-fast|census> <wikidata.bz2> [rounds]",
            args[0]
        );
        std::process::exit(2);
    }
    let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
    match args[1].as_str() {
        "part1" => run_part1(&args[2], rounds),
        "part2-ref" => run_part2_ref(&args[2]),
        "part2-fast" => run_part2_fast(&args[2], rounds),
        "census" => run_census(&args[2]),
        other => {
            eprintln!("unknown mode: {other}");
            std::process::exit(2);
        }
    }
}
