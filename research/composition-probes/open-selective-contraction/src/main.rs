#![forbid(unsafe_code)]
//! CLI runner for `decoder-composition--open-selective-contraction`:
//!   - `stage0 <wikidata.bz2>`
//!   - `census-train <wikidata.bz2>`
//!   - `bench-q1 <wikidata.bz2> [--repeats N] [--cold]`
//!   - `bench-q2 <wikidata.bz2> [--repeats N] [--cold] [--guards]`

use mibz2::bwt::{ForcedOpenCells, InverseBwt, OpenCells};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use open_selective_contraction::open_core::{
    emit_fwd_4lane_hybrid, emit_fwd_4lane_online, emit_fwd_hybrid_counted, OpenCore, INLINE,
    PROD_LIMIT,
};
use open_selective_contraction::run_trie::{
    construct_hybrid_open_top3, encode_l_to_records, HybridBuildStats, RunTrieScratch,
};
use open_selective_contraction::{
    check_column_exact, forward_bwt, reference_walk, run_stage0_verification, Rng,
};
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;

struct RealBlock {
    runs: Option<Runs>,
    records: Vec<u16>,
    l_col: Vec<u8>,
    counts: [u32; 256],
    n: usize,
    orig_ptr: u32,
    admitted: bool,
    expected_bwt: Vec<u8>,
    expected_final_crc: u32,
    expected_final_len: usize,
}

fn load_wikidata_blocks(path: &Path) -> Vec<RealBlock> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut prod_open = OpenCells::default();

    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan block")
    {
        let mut r_buf = Runs::default();
        let n = runs::front(&blk, &mut r_buf, kernels).expect("runs::front");
        let n2 = mibz2::mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        assert_eq!(n, n2);
        let records = encode_l_to_records(&l_buf);
        let rec_len = records.len();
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

        blocks.push(RealBlock {
            runs: Some(r_buf),
            records,
            l_col: Vec::new(),
            counts: [0; 256],
            n,
            orig_ptr: blk.orig_ptr,
            admitted,
            expected_bwt,
            expected_final_crc: computed_crc,
            expected_final_len: expected_final.len(),
        });
        syms = blk.syms;
    }
    blocks
}

fn block_from_column(l: &[u8], orig_ptr: u32, kernels: Kernels) -> RealBlock {
    let expected_bwt = reference_walk(l, orig_ptr);
    let records = encode_l_to_records(l);
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut expected_final = Vec::new();
    let (crc, final_len) = match mibz2::rle::unrle(&expected_bwt, &mut expected_final, kernels) {
        Ok(()) => (
            mibz2::crc::crc32(&expected_final, kernels),
            expected_final.len(),
        ),
        Err(_) => (
            mibz2::crc::crc32(&expected_bwt, kernels),
            expected_bwt.len(),
        ),
    };
    RealBlock {
        runs: None,
        records,
        l_col: l.to_vec(),
        counts,
        n: l.len(),
        orig_ptr,
        admitted: true,
        expected_bwt,
        expected_final_crc: crc,
        expected_final_len: final_len,
    }
}

fn make_guard_corpora(kernels: Kernels) -> (Vec<RealBlock>, Vec<RealBlock>, Vec<RealBlock>) {
    let mut rng = Rng(0x1111_2222_3333_4444);
    let mut runs_blocks = Vec::new();
    for b in 0..8 {
        let mut l = Vec::with_capacity(200_000);
        while l.len() < 200_000 {
            let c = (rng.next_u64() % 32) as u8 + b'A';
            let w = if (rng.next_u64() % 10) < 8 {
                20 + (rng.next_u64() % 120) as usize
            } else {
                1 + (rng.next_u64() % 8) as usize
            };
            let take = w.min(200_000 - l.len());
            l.extend(std::iter::repeat_n(c, take));
        }
        runs_blocks.push(block_from_column(&l, (b * 1337 + 17) as u32, kernels));
    }

    let mut text_blocks = Vec::new();
    let words = [
        "the ",
        "quick ",
        "brown ",
        "fox ",
        "jumps ",
        "over ",
        "lazy ",
        "dog ",
        "value ",
        "claim ",
        "entity ",
        "property ",
        "label ",
        "description ",
        "language ",
        "reference ",
    ];
    for _ in 0..8 {
        let mut t = Vec::with_capacity(40_000);
        while t.len() < 40_000 {
            let idx = (rng.next_u64() as usize) % words.len();
            let id = rng.next_u64() % 500;
            let chunk = format!("{{\"k\":\"{}\",\"v\":{}}}, ", words[idx].trim(), id);
            t.extend_from_slice(chunk.as_bytes());
        }
        t.truncate(40_000);
        let (l, p) = forward_bwt(&t);
        text_blocks.push(block_from_column(&l, p, kernels));
    }

    let mut rand_blocks = Vec::new();
    for b in 0..8 {
        let l: Vec<u8> = (0..100_000)
            .map(|_| (rng.next_u64() & 0xFF) as u8)
            .collect();
        rand_blocks.push(block_from_column(&l, (b * 997 + 11) as u32, kernels));
    }

    (runs_blocks, text_blocks, rand_blocks)
}

fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn flush_caches(buf: &mut [u8], round: usize) {
    let tag = (round as u8).wrapping_mul(37).wrapping_add(11);
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(tag);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    black_box(acc);
}

fn median_sorted(xs: &[f64]) -> f64 {
    let n = xs.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn summarize(raw: &[f64]) -> (f64, f64, f64, f64) {
    let mut s = raw.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let med = median_sorted(&s);
    let min = s[0];
    let max = *s.last().unwrap();
    let spread = if min > 0.0 { max / min } else { f64::INFINITY };
    (med, min, max, spread)
}

fn overlap_flag(cand: &[f64], ctrl: &[f64]) -> &'static str {
    let (_, cmin, cmax, _) = summarize(cand);
    let (_, rmin, rmax, _) = summarize(ctrl);
    if cmax < rmin {
        "DISJOINT_FASTER"
    } else if cmin > rmax {
        "DISJOINT_SLOWER"
    } else {
        "OVERLAP"
    }
}

fn run_stage0(wikidata_path: &Path) {
    let t0 = Instant::now();
    let s0 = run_stage0_verification();
    println!(
        "STAGE0_FINITE: binary_bwts={} binary_checks={} ternary_bwts={} ternary_checks={} multicycle_cols={} multicycle_checks={} large_seeded={} invalid_rej={} corrupt_parity={} ({:.2}s)",
        s0.binary_bwts,
        s0.binary_checks,
        s0.ternary_bwts,
        s0.ternary_checks,
        s0.multicycle_bijections,
        s0.multicycle_checks,
        s0.large_seeded_checks,
        s0.invalid_rejections,
        s0.corrupt_stream_parity,
        t0.elapsed().as_secs_f64()
    );

    let kernels = Kernels::detect();
    let blocks = load_wikidata_blocks(wikidata_path);
    let mut core = OpenCore::default();
    let mut scratch = RunTrieScratch::default();
    let mut out1 = Vec::new();
    let mut out4 = Vec::new();
    let mut final_out = Vec::new();

    let mut admitted_cnt = 0usize;
    let mut non_admitted_cnt = 0usize;
    for (idx, blk) in blocks.iter().enumerate() {
        if blk.admitted {
            admitted_cnt += 1;
        } else {
            non_admitted_cnt += 1;
        }
        for &tau in &[2u32, 4, 8] {
            let (mark, bits, _wide, a_open_lo, m_a, short_start, stats) =
                construct_hybrid_open_top3(
                    &mut core,
                    &mut scratch,
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    PROD_LIMIT,
                    tau,
                    u32::MAX,
                    true,
                    &mut out1,
                )
                .unwrap_or_else(|e| panic!("wikidata[{idx}] tau={tau} err: {e}"));
            assert_eq!(stats.u1_bytes, 0, "U_1 != 0 on wikidata[{idx}] tau={tau}");

            emit_fwd_hybrid_counted(
                &core.edges[..stats.m_open as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                blk.n,
                mark,
                bits,
                short_start,
                &mut out1,
            );
            assert_eq!(
                out1, blk.expected_bwt,
                "1-lane mismatch wikidata[{idx}] tau={tau}"
            );

            if stats.declined {
                emit_fwd_4lane_online(
                    &mut core.edges[..stats.m_open as usize],
                    &core.extra,
                    &core.spelling,
                    &core.inline16,
                    &core.lens,
                    blk.n,
                    mark,
                    bits,
                    &mut core.lane_bufs,
                    &mut out4,
                );
            } else {
                emit_fwd_4lane_hybrid(
                    &mut core.edges[..stats.m_open as usize],
                    &core.extra,
                    &core.spelling,
                    &core.inline16,
                    &core.lens,
                    blk.n,
                    mark,
                    bits,
                    a_open_lo,
                    m_a,
                    &mut core.lane_bufs,
                    &mut out4,
                );
            }
            assert_eq!(
                out4, blk.expected_bwt,
                "4-lane mismatch wikidata[{idx}] tau={tau}"
            );

            final_out.clear();
            mibz2::rle::unrle(&out4, &mut final_out, kernels).expect("unrle");
            let crc = mibz2::crc::crc32(&final_out, kernels);
            assert_eq!(
                crc, blk.expected_final_crc,
                "CRC mismatch wikidata[{idx}] tau={tau}"
            );
            assert_eq!(final_out.len(), blk.expected_final_len);
        }
    }
    println!(
        "STAGE0_WIKIDATA: {}/{} PASS (admitted={}, non_admitted={}, 3 taus x 1L+4L+RLE1+CRC = {} checks)",
        blocks.len(),
        blocks.len(),
        admitted_cnt,
        non_admitted_cnt,
        blocks.len() * 3
    );

    let (g_runs, g_text, g_rand) = make_guard_corpora(kernels);
    for (name, gblks) in [
        ("guard_runs", &g_runs),
        ("guard_text", &g_text),
        ("guard_random", &g_rand),
    ] {
        for (i, blk) in gblks.iter().enumerate() {
            for &tau in &[2u32, 4, 8] {
                let (mark, bits, _wide, a_open_lo, m_a, short_start, stats) =
                    construct_hybrid_open_top3(
                        &mut core,
                        &mut scratch,
                        &blk.records,
                        blk.n,
                        blk.orig_ptr,
                        PROD_LIMIT,
                        tau,
                        u32::MAX,
                        true,
                        &mut out1,
                    )
                    .unwrap();
                assert_eq!(stats.u1_bytes, 0);
                emit_fwd_hybrid_counted(
                    &core.edges[..stats.m_open as usize],
                    &core.extra,
                    &core.spelling,
                    &core.inline16,
                    &core.lens,
                    blk.n,
                    mark,
                    bits,
                    short_start,
                    &mut out1,
                );
                assert_eq!(out1, blk.expected_bwt, "{name}[{i}] 1L mismatch");
                if stats.declined {
                    emit_fwd_4lane_online(
                        &mut core.edges[..stats.m_open as usize],
                        &core.extra,
                        &core.spelling,
                        &core.inline16,
                        &core.lens,
                        blk.n,
                        mark,
                        bits,
                        &mut core.lane_bufs,
                        &mut out4,
                    );
                } else {
                    emit_fwd_4lane_hybrid(
                        &mut core.edges[..stats.m_open as usize],
                        &core.extra,
                        &core.spelling,
                        &core.inline16,
                        &core.lens,
                        blk.n,
                        mark,
                        bits,
                        a_open_lo,
                        m_a,
                        &mut core.lane_bufs,
                        &mut out4,
                    );
                }
                assert_eq!(out4, blk.expected_bwt, "{name}[{i}] 4L mismatch");
            }
        }
        println!("STAGE0_GUARD_{name}: {}/{} PASS", gblks.len(), gblks.len());
    }
    let _ = check_column_exact;
}

/// Prebuilt snapshot for Q1 consumer benchmark (identical `OpenCore` edge/dictionary layout).
struct PrebuiltBlock {
    edges: Vec<u32>,
    extra: Vec<u32>,
    spelling: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    n: usize,
    mark: u32,
    bits: u32,
    a_open_lo: u32,
    m_a: u32,
    is_hybrid: bool,
    declined: bool,
}

fn run_census_train(wikidata_path: &Path) {
    let kernels = Kernels::detect();
    let all = load_wikidata_blocks(wikidata_path);
    let open_all: Vec<&RealBlock> = all.iter().filter(|b| b.admitted).collect();
    let train = &open_all[..TRAIN_SPLIT_BLOCKS];
    let total_bytes: u64 = train.iter().map(|b| b.n as u64).sum();
    println!(
        "TRAIN_SPLIT: {} Open blocks, {} bytes ({:.2} MB)",
        train.len(),
        total_bytes,
        total_bytes as f64 / 1e6
    );

    let mut core = OpenCore::default();
    let mut scratch = RunTrieScratch::default();
    let mut out = Vec::new();
    let mut final_out = Vec::new();

    // 0. Real production `mibz2::open::OpenCells` + RLE1 + CRC
    let mut prod = OpenCells::default();
    let c0 = thread_cpu_ns();
    let mut prod_crc_xor = 0u32;
    for blk in train {
        out.clear();
        assert!(prod.invert_runs(
            blk.runs.as_ref().unwrap(),
            blk.n,
            blk.orig_ptr,
            &mut out,
            kernels
        ));
        final_out.clear();
        mibz2::rle::unrle(&out, &mut final_out, kernels).unwrap();
        let crc = mibz2::crc::crc32(&final_out, kernels);
        assert_eq!(crc, blk.expected_final_crc);
        prod_crc_xor ^= crc;
    }
    let prod_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
    black_box(prod_crc_xor);
    println!("PROD_MIBZ2_OPEN_RLE_CRC: total_cpu_ms={prod_ms:.2}");

    // 1. OpenCore control across limits L in {16, 8, 4, 2}
    println!("\n--- Selective-Width OpenCore Baseline (L in {{16, 8, 4, 2}}) ---");
    println!(
        "arm\tm_M\twords\tpersist_MB\ta6a_ms\ta6b_ms\ta6c_ms\tC_ms\tE4_ms\tR_ms\tCER_ms\tCER/prod"
    );
    for &lim in &[16u32, 8, 4, 2] {
        let mut tot_m = 0u64;
        let mut tot_words = 0u64;
        let mut tot_persist = 0usize;
        let mut a6a_ns = 0u64;
        let mut a6b_ns = 0u64;
        let mut a6c_ns = 0u64;
        let mut e4_ns = 0u64;
        let mut r_ns = 0u64;
        let cpu_start = thread_cpu_ns();
        for blk in train {
            let (ta, tb, f, heads, cursors) =
                core.run_a6a_a6b_outq(&blk.records, blk.n as u32, blk.orig_ptr, lim, &mut out);
            let tc0 = Instant::now();
            let (bits, _wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, &out);
            let tc = tc0.elapsed().as_nanos() as u64;
            a6a_ns += ta;
            a6b_ns += tb;
            a6c_ns += tc;
            tot_m += f.m as u64;
            tot_words += core.lens.len() as u64;
            tot_persist += core.persistent_bytes(f.m as usize);

            let te0 = Instant::now();
            emit_fwd_4lane_online(
                &mut core.edges[..f.m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                blk.n,
                f.mark,
                bits,
                &mut core.lane_bufs,
                &mut out,
            );
            e4_ns += te0.elapsed().as_nanos() as u64;
            assert_eq!(out, blk.expected_bwt);

            let tr0 = Instant::now();
            final_out.clear();
            mibz2::rle::unrle(&out, &mut final_out, kernels).unwrap();
            let crc = mibz2::crc::crc32(&final_out, kernels);
            r_ns += tr0.elapsed().as_nanos() as u64;
            assert_eq!(crc, blk.expected_final_crc);
        }
        let cpu_ms = (thread_cpu_ns() - cpu_start) as f64 / 1e6;
        let c_ms = (a6a_ns + a6b_ns + a6c_ns) as f64 / 1e6;
        println!(
            "open_L{lim}\t{:.2}\t{}\t{:.2}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.3}x (cpu={:.1})",
            tot_m as f64 / 1e6,
            tot_words,
            tot_persist as f64 / 1e6,
            a6a_ns as f64 / 1e6,
            a6b_ns as f64 / 1e6,
            a6c_ns as f64 / 1e6,
            c_ms,
            e4_ns as f64 / 1e6,
            r_ns as f64 / 1e6,
            c_ms + (e4_ns + r_ns) as f64 / 1e6,
            cpu_ms / prod_ms,
            cpu_ms
        );
    }

    // 2. HybridOpenTop3 across tau in {2, 4, 8, 16, 32} (and depth caps)
    println!("\n--- HybridOpenTop3 (V = Ret_A, L=16) across tau in {{2, 4, 8, 16, 32}} ---");
    println!("arm\tvisits_M\tshort_M\topenfb_M\tcov%\ttrie_steps_M\tfast1run%\tsh_words\tcap_hits\tu1_B\tpersist_MB\tscr_KiB\tdisc_ms\topenC_ms\ttrie_ms\tE4_ms\tR_ms\tCER_cpu_ms\tCER/prod");
    for &(label, tau, max_depth) in &[
        ("hyb_t2", 2u32, u32::MAX),
        ("hyb_t4", 4, u32::MAX),
        ("hyb_t8", 8, u32::MAX),
        ("hyb_t16", 16, u32::MAX),
        ("hyb_t32", 32, u32::MAX),
        ("hyb_t8_d64", 8, 64),
        ("hyb_t16_d64", 16, 64),
    ] {
        let mut tot_steps = 0u64;
        let mut tot_short_steps = 0u64;
        let mut tot_short_bytes = 0u64;
        let mut agg = HybridBuildStats::default();
        let mut tot_persist = 0usize;
        let mut max_scr = 0usize;

        // First structural pass (1-lane counted for exact step/coverage accounting).
        for blk in train {
            let (mark, bits, _wide, _a_open_lo, _m_a, short_start, st) =
                construct_hybrid_open_top3(
                    &mut core,
                    &mut scratch,
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    PROD_LIMIT,
                    tau,
                    max_depth,
                    true,
                    &mut out,
                )
                .unwrap();
            let (ts, ss, sb) = emit_fwd_hybrid_counted(
                &core.edges[..st.m_open as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                blk.n,
                mark,
                bits,
                short_start,
                &mut out,
            );
            assert_eq!(out, blk.expected_bwt);
            tot_steps += ts;
            tot_short_steps += ss;
            tot_short_bytes += sb;
            agg.trie_steps += st.trie_steps;
            agg.expanded_nodes += st.expanded_nodes;
            agg.single_run_fast += st.single_run_fast;
            agg.shortcut_words += st.shortcut_words;
            agg.code_cap_hits += st.code_cap_hits;
            agg.u1_bytes += st.u1_bytes;
            tot_persist += core.persistent_bytes(st.m_open as usize);
            max_scr = max_scr.max(scratch.scratch_len_bytes());
        }

        // Second timed pass (paid C + 4-lane E + RLE1 + CRC) using thread CPU ns.
        let mut disc_ns = 0u64;
        let mut openc_ns = 0u64;
        let mut trie_ns = 0u64;
        let mut e4_cpu_ns = 0u64;
        let mut r_cpu_ns = 0u64;
        let cpu0 = thread_cpu_ns();
        for blk in train {
            let t0 = thread_cpu_ns();
            let (mark, bits, _wide, a_open_lo, m_a, _short_start, st) = construct_hybrid_open_top3(
                &mut core,
                &mut scratch,
                &blk.records,
                blk.n,
                blk.orig_ptr,
                PROD_LIMIT,
                tau,
                max_depth,
                true,
                &mut out,
            )
            .unwrap();
            let t1 = thread_cpu_ns();
            let c_wall_tot =
                st.disc_ns + st.open_a6a_ns + st.open_a6b_ns + st.open_a6c_ns + st.trie_ns;
            let c_cpu = t1 - t0;
            if c_wall_tot > 0 {
                disc_ns += (c_cpu as u128 * st.disc_ns as u128 / c_wall_tot as u128) as u64;
                openc_ns += (c_cpu as u128
                    * (st.open_a6a_ns + st.open_a6b_ns + st.open_a6c_ns) as u128
                    / c_wall_tot as u128) as u64;
                trie_ns += (c_cpu as u128 * st.trie_ns as u128 / c_wall_tot as u128) as u64;
            }

            let te0 = thread_cpu_ns();
            if st.declined {
                emit_fwd_4lane_online(
                    &mut core.edges[..st.m_open as usize],
                    &core.extra,
                    &core.spelling,
                    &core.inline16,
                    &core.lens,
                    blk.n,
                    mark,
                    bits,
                    &mut core.lane_bufs,
                    &mut out,
                );
            } else {
                emit_fwd_4lane_hybrid(
                    &mut core.edges[..st.m_open as usize],
                    &core.extra,
                    &core.spelling,
                    &core.inline16,
                    &core.lens,
                    blk.n,
                    mark,
                    bits,
                    a_open_lo,
                    m_a,
                    &mut core.lane_bufs,
                    &mut out,
                );
            }
            e4_cpu_ns += thread_cpu_ns() - te0;
            assert_eq!(out, blk.expected_bwt);

            let tr0 = thread_cpu_ns();
            final_out.clear();
            mibz2::rle::unrle(&out, &mut final_out, kernels).unwrap();
            let crc = mibz2::crc::crc32(&final_out, kernels);
            r_cpu_ns += thread_cpu_ns() - tr0;
            assert_eq!(crc, blk.expected_final_crc);
        }
        let cpu_ms = (thread_cpu_ns() - cpu0) as f64 / 1e6;
        let fast_pct = if agg.expanded_nodes > 0 {
            100.0 * agg.single_run_fast as f64 / agg.expanded_nodes as f64
        } else {
            0.0
        };
        println!(
            "{label}\t{:.2}\t{:.2}\t{:.2}\t{:.1}\t{:.2}\t{:.1}\t{}\t{}\t{}\t{:.2}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.3}x",
            tot_steps as f64 / 1e6,
            tot_short_steps as f64 / 1e6,
            (tot_steps - tot_short_steps) as f64 / 1e6,
            100.0 * tot_short_bytes as f64 / total_bytes as f64,
            agg.trie_steps as f64 / 1e6,
            fast_pct,
            agg.shortcut_words,
            agg.code_cap_hits,
            agg.u1_bytes,
            tot_persist as f64 / 1e6,
            max_scr as f64 / 1024.0,
            disc_ns as f64 / 1e6,
            openc_ns as f64 / 1e6,
            trie_ns as f64 / 1e6,
            e4_cpu_ns as f64 / 1e6,
            r_cpu_ns as f64 / 1e6,
            cpu_ms,
            cpu_ms / prod_ms
        );
    }

    // 3. EXACT CAUSAL ANATOMY OF THE OPEN-FALLBACK VISIT FLOOR (Zero-Split Bound vs Ret_A):
    //    Partition `open_L16`'s exact retained-row visits into:
    //      (a) bytes inside `S_tau` shortcut arcs vs
    //      (b) bytes inside skipped `A \ S_tau` arcs (U_1 for tau=2),
    //    WITHOUT any Ret_A thick-strip splitting!
    println!("\n--- Exact Causal Anatomy: OpenCells Visits Partitioned by S_tau Coverage (Zero-Split Lower Bound) ---");
    println!("tau\topenL16_m_M\tretA_m_M\tsplit_added_M\topen_visits_in_S_M\topen_visits_in_skip_M\tshort_hits_M\tzero_split_floor_M\tfloor/openL16\tB_per_visit_in_S\tB_per_visit_in_skip\tskip_bytes_M");
    for &tau in &[2u32, 4, 8, 16, 32] {
        let mut tot_open_m = 0u64;
        let mut tot_ret_a_m = 0u64;
        let mut tot_open_in_s = 0u64;
        let mut tot_open_in_skip = 0u64;
        let mut tot_short_hits = 0u64;
        let mut tot_s_bytes = 0u64;
        let mut tot_skip_bytes = 0u64;

        for blk in train {
            // (i) Pure unmodified OpenCells (L=16): mark which byte positions `0..n` start an Open step!
            let (_, _, f0, heads0, cursors0) = core.run_a6a_a6b_outq(
                &blk.records,
                blk.n as u32,
                blk.orig_ptr,
                PROD_LIMIT,
                &mut out,
            );
            let (bits0, _wide0) = core.wire_forward_outq(f0.m as usize, &heads0, &cursors0, &out);
            let mut open_step_at = vec![0u8; blk.n];
            {
                let mask0 = (1u32 << bits0) - 1;
                let wide0 = !core.extra.is_empty();
                let mut j = f0.mark;
                let mut at = 0usize;
                while at < blk.n {
                    open_step_at[at] = 1;
                    let e = core.edges[j as usize];
                    let code = if wide0 {
                        core.extra[j as usize]
                    } else {
                        e >> bits0
                    } as usize;
                    let len = core.lens[code];
                    let wlen = if len != 255 {
                        usize::from(len)
                    } else {
                        let slot = &core.inline16[code];
                        let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
                        let e_pos =
                            u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
                        e_pos - s
                    };
                    at += wlen;
                    j = e & mask0;
                    if j == f0.mark {
                        break;
                    }
                }
            }
            tot_open_m += f0.m as u64;

            // (ii) Hybrid on V = Ret_A: trace which byte ranges `[at..at+wlen)` are covered by S_tau!
            let (mark, bits, _wide, _a_open_lo, _m_a, short_start, st) =
                construct_hybrid_open_top3(
                    &mut core,
                    &mut scratch,
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    PROD_LIMIT,
                    tau,
                    u32::MAX,
                    true,
                    &mut out,
                )
                .unwrap();
            tot_ret_a_m += st.m_open as u64;

            let mask = (1u32 << bits) - 1;
            let wide = !core.extra.is_empty();
            let mut j = mark;
            let mut at = 0usize;
            while at < blk.n {
                let e = core.edges[j as usize];
                let code = if wide {
                    core.extra[j as usize]
                } else {
                    e >> bits
                };
                let c = code as usize;
                let len = core.lens[c];
                let wlen = if len != 255 {
                    usize::from(len)
                } else {
                    let slot = &core.inline16[c];
                    let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
                    let e_pos = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
                    e_pos - s
                };
                let end = (at + wlen).min(blk.n);
                let mut cnt_open_here = 0u64;
                for &flag in &open_step_at[at..end] {
                    cnt_open_here += u64::from(flag);
                }
                if code >= short_start {
                    tot_short_hits += 1;
                    tot_open_in_s += cnt_open_here;
                    tot_s_bytes += (end - at) as u64;
                } else {
                    tot_open_in_skip += cnt_open_here;
                    tot_skip_bytes += (end - at) as u64;
                }
                at += wlen;
                j = e & mask;
                if j == mark {
                    break;
                }
            }
        }
        let floor = tot_short_hits + tot_open_in_skip;
        println!(
            "{tau}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.3}x\t{:.2}\t{:.2}\t{:.2}",
            tot_open_m as f64 / 1e6,
            tot_ret_a_m as f64 / 1e6,
            (tot_ret_a_m - tot_open_m) as f64 / 1e6,
            tot_open_in_s as f64 / 1e6,
            tot_open_in_skip as f64 / 1e6,
            tot_short_hits as f64 / 1e6,
            floor as f64 / 1e6,
            floor as f64 / tot_open_m as f64,
            tot_s_bytes as f64 / tot_open_in_s.max(1) as f64,
            tot_skip_bytes as f64 / tot_open_in_skip.max(1) as f64,
            tot_skip_bytes as f64 / 1e6
        );
    }
}

fn run_bench_q1(wikidata_path: &Path, repeats: usize, cold: bool) {
    let all = load_wikidata_blocks(wikidata_path);
    let open_all: Vec<&RealBlock> = all.iter().filter(|b| b.admitted).collect();
    let ho = &open_all[TRAIN_SPLIT_BLOCKS..];
    println!(
        "BENCH_Q1_HELDOUT: {} blocks, {} bytes, repeats={}, cache={}",
        ho.len(),
        ho.iter().map(|b| b.n).sum::<usize>(),
        repeats,
        if cold { "EVICT64" } else { "WARM" }
    );

    let configs: &[(&str, Option<u32>)] = &[
        ("ctrl_open_4lane", None),
        ("hyb_open_t2_4lane", Some(2)),
        ("hyb_open_t4_4lane", Some(4)),
        ("hyb_open_t8_4lane", Some(8)),
        ("hyb_open_t16_4lane", Some(16)),
    ];

    let mut core = OpenCore::default();
    let mut scratch = RunTrieScratch::default();
    let mut tmp = Vec::new();
    let mut prebuilt: Vec<Vec<PrebuiltBlock>> = Vec::with_capacity(configs.len());

    for &(name, tau_opt) in configs {
        let mut list = Vec::with_capacity(ho.len());
        let mut total_bytes = 0usize;
        let mut total_u1 = 0usize;
        for blk in ho {
            if let Some(tau) = tau_opt {
                let (mark, bits, _wide, a_open_lo, m_a, _short_start, st) =
                    construct_hybrid_open_top3(
                        &mut core,
                        &mut scratch,
                        &blk.records,
                        blk.n,
                        blk.orig_ptr,
                        PROD_LIMIT,
                        tau,
                        u32::MAX,
                        true,
                        &mut tmp,
                    )
                    .unwrap();
                total_u1 += st.u1_bytes;
                total_bytes += core.persistent_bytes(st.m_open as usize);
                list.push(PrebuiltBlock {
                    edges: core.edges[..st.m_open as usize].to_vec(),
                    extra: core.extra.clone(),
                    spelling: core.spelling.clone(),
                    inline16: core.inline16.clone(),
                    lens: core.lens.clone(),
                    n: blk.n,
                    mark,
                    bits,
                    a_open_lo,
                    m_a,
                    is_hybrid: !st.declined,
                    declined: st.declined,
                });
            } else {
                let (_, _, f, heads, cursors) = core.run_a6a_a6b_outq(
                    &blk.records,
                    blk.n as u32,
                    blk.orig_ptr,
                    PROD_LIMIT,
                    &mut tmp,
                );
                let (bits, _wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, &tmp);
                total_bytes += core.persistent_bytes(f.m as usize);
                list.push(PrebuiltBlock {
                    edges: core.edges[..f.m as usize].to_vec(),
                    extra: core.extra.clone(),
                    spelling: core.spelling.clone(),
                    inline16: core.inline16.clone(),
                    lens: core.lens.clone(),
                    n: blk.n,
                    mark: f.mark,
                    bits,
                    a_open_lo: 0,
                    m_a: 0,
                    is_hybrid: false,
                    declined: false,
                });
            }
        }
        println!(
            "PREBUILT_{name}: persist_MB={:.2} u1_B={total_u1}",
            total_bytes as f64 / 1e6
        );
        prebuilt.push(list);
    }

    // Also benchmark Flat32Dict on ctrl_open_4lane and hyb_open_t2_4lane (interleaved with main arms
    // or directly paired against ctrl_open_4lane) to confirm LONG-branch isolation on held-out.
    let flat_configs: &[(&str, usize)] = &[("ctrl_open_flat32", 0), ("hyb_open_t2_flat32", 1)];
    let mut flat_dicts: Vec<Vec<open_selective_contraction::open_core::Flat32Dict>> = Vec::new();
    for &(_, src_idx) in flat_configs {
        let mut ds = Vec::with_capacity(ho.len());
        for pb in &prebuilt[src_idx] {
            ds.push(
                open_selective_contraction::open_core::Flat32Dict::from_open(
                    &pb.inline16,
                    &pb.lens,
                    &pb.spelling,
                ),
            );
        }
        flat_dicts.push(ds);
    }

    let total_arms = configs.len() + flat_configs.len();
    let mut flush_buf = if cold {
        vec![1u8; COLD_FLUSH_BYTES]
    } else {
        Vec::new()
    };
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut out = Vec::new();
    let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); total_arms];
    let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); total_arms];

    for r in 0..repeats {
        for offset in 0..total_arms {
            let ai = (r + offset) % total_arms;
            if cold {
                flush_caches(&mut flush_buf, r * total_arms + offset);
            }
            let w0 = Instant::now();
            let c0 = thread_cpu_ns();
            let mut hash_acc = 0u64;
            if ai < configs.len() {
                for (bi, pb) in prebuilt[ai].iter_mut().enumerate() {
                    if pb.is_hybrid && !pb.declined {
                        emit_fwd_4lane_hybrid(
                            &mut pb.edges,
                            &pb.extra,
                            &pb.spelling,
                            &pb.inline16,
                            &pb.lens,
                            pb.n,
                            pb.mark,
                            pb.bits,
                            pb.a_open_lo,
                            pb.m_a,
                            &mut lane_bufs,
                            &mut out,
                        );
                    } else {
                        emit_fwd_4lane_online(
                            &mut pb.edges,
                            &pb.extra,
                            &pb.spelling,
                            &pb.inline16,
                            &pb.lens,
                            pb.n,
                            pb.mark,
                            pb.bits,
                            &mut lane_bufs,
                            &mut out,
                        );
                    }
                    if r == 0 {
                        assert_eq!(
                            out, ho[bi].expected_bwt,
                            "Q1 exactness fail {} blk {bi}",
                            configs[ai].0
                        );
                    }
                    hash_acc = hash_acc.wrapping_add(u64::from(out[0]) + out.len() as u64);
                }
            } else {
                let fi = ai - configs.len();
                let src_idx = flat_configs[fi].1;
                for (bi, pb) in prebuilt[src_idx].iter_mut().enumerate() {
                    let ok = open_selective_contraction::open_core::emit_fwd_4lane_flat32(
                        &mut pb.edges,
                        &flat_dicts[fi][bi],
                        pb.n,
                        pb.mark,
                        pb.bits,
                        pb.a_open_lo,
                        pb.m_a,
                        pb.is_hybrid && !pb.declined,
                        &mut lane_bufs,
                        &mut out,
                    );
                    assert!(ok);
                    if r == 0 {
                        assert_eq!(
                            out, ho[bi].expected_bwt,
                            "Q1 flat32 exactness fail {} blk {bi}",
                            flat_configs[fi].0
                        );
                    }
                    hash_acc = hash_acc.wrapping_add(u64::from(out[0]) + out.len() as u64);
                }
            }
            let cpu_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
            let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
            black_box(hash_acc);
            cpu_samples[ai].push(cpu_ms);
            wall_samples[ai].push(wall_ms);
        }
    }

    let (ctrl_med, ctrl_min, ctrl_max, ctrl_sp) = summarize(&cpu_samples[0]);
    println!(
        "\nQ1_SUMMARY\tarm\tcpu_med_ms\tcpu_min\tcpu_max\tspread\tratio_vs_ctrl\toverlap\twall_med_ms\tvalid={}",
        ctrl_sp <= 1.25
    );
    for ai in 0..total_arms {
        let name = if ai < configs.len() {
            configs[ai].0
        } else {
            flat_configs[ai - configs.len()].0
        };
        let (med, mn, mx, sp) = summarize(&cpu_samples[ai]);
        let (wmed, _, _, _) = summarize(&wall_samples[ai]);
        let ov = if ai == 0 {
            "CTRL"
        } else {
            overlap_flag(&cpu_samples[ai], &cpu_samples[0])
        };
        println!(
            "Q1_ROW\t{name}\t{med:.2}\t{mn:.2}\t{mx:.2}\t{sp:.4}\t{:.4}x\t{ov}\t{wmed:.2}",
            med / ctrl_med
        );
    }
    let _ = (ctrl_min, ctrl_max);
}

fn run_bench_q2(wikidata_path: &Path, repeats: usize, cold: bool, include_guards: bool) {
    let kernels = Kernels::detect();
    let all = load_wikidata_blocks(wikidata_path);
    let open_all: Vec<&RealBlock> = all.iter().filter(|b| b.admitted).collect();
    let ho: Vec<&RealBlock> = open_all[TRAIN_SPLIT_BLOCKS..].to_vec();

    let (g_runs, g_text, g_rand) = if include_guards {
        make_guard_corpora(kernels)
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };

    let mut suites: Vec<(&str, Vec<&RealBlock>, bool)> = vec![("wikidata_ho", ho, true)];
    if include_guards {
        suites.push(("guard_runs", g_runs.iter().collect(), false));
        suites.push(("guard_text", g_text.iter().collect(), false));
        suites.push(("guard_random", g_rand.iter().collect(), false));
    }

    // Arms: 0=prod_mibz2_open, 1=open_core_L16, 2=hyb_t4, 3=hyb_t8, 4=hyb_t16
    let arm_names = [
        "prod_mibz2_open",
        "open_core_L16",
        "hyb_open_t4",
        "hyb_open_t8",
        "hyb_open_t16",
    ];
    let mut flush_buf = if cold {
        vec![1u8; COLD_FLUSH_BYTES]
    } else {
        Vec::new()
    };

    for (sname, blocks, do_rle) in suites {
        let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arm_names.len()];
        let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arm_names.len()];
        let mut prod = OpenCells::default();
        let mut core = OpenCore::default();
        let mut scratch = RunTrieScratch::default();
        let mut out = Vec::new();
        let mut final_out = Vec::new();

        for r in 0..repeats {
            for offset in 0..arm_names.len() {
                let ai = (r + offset) % arm_names.len();
                if cold {
                    flush_caches(&mut flush_buf, r * arm_names.len() + offset);
                }
                let w0 = Instant::now();
                let c0 = thread_cpu_ns();
                let mut crc_acc = 0u32;

                for blk in &blocks {
                    match ai {
                        0 => {
                            out.clear();
                            if let Some(ref r_buf) = blk.runs {
                                assert!(prod.invert_runs(
                                    r_buf,
                                    blk.n,
                                    blk.orig_ptr,
                                    &mut out,
                                    kernels
                                ));
                            } else {
                                let mut fo = ForcedOpenCells::default();
                                fo.invert(&blk.l_col, &blk.counts, blk.orig_ptr, &mut out);
                            }
                        }
                        1 => {
                            let (_, _, f, heads, cursors) = core.run_a6a_a6b_outq(
                                &blk.records,
                                blk.n as u32,
                                blk.orig_ptr,
                                PROD_LIMIT,
                                &mut out,
                            );
                            let (bits, _wide) =
                                core.wire_forward_outq(f.m as usize, &heads, &cursors, &out);
                            emit_fwd_4lane_online(
                                &mut core.edges[..f.m as usize],
                                &core.extra,
                                &core.spelling,
                                &core.inline16,
                                &core.lens,
                                blk.n,
                                f.mark,
                                bits,
                                &mut core.lane_bufs,
                                &mut out,
                            );
                        }
                        2..=4 => {
                            let tau = match ai {
                                2 => 4u32,
                                3 => 8u32,
                                _ => 16u32,
                            };
                            let (mark, bits, _wide, a_open_lo, m_a, _short_start, st) =
                                construct_hybrid_open_top3(
                                    &mut core,
                                    &mut scratch,
                                    &blk.records,
                                    blk.n,
                                    blk.orig_ptr,
                                    PROD_LIMIT,
                                    tau,
                                    u32::MAX,
                                    true,
                                    &mut out,
                                )
                                .unwrap();
                            if st.declined {
                                emit_fwd_4lane_online(
                                    &mut core.edges[..st.m_open as usize],
                                    &core.extra,
                                    &core.spelling,
                                    &core.inline16,
                                    &core.lens,
                                    blk.n,
                                    mark,
                                    bits,
                                    &mut core.lane_bufs,
                                    &mut out,
                                );
                            } else {
                                emit_fwd_4lane_hybrid(
                                    &mut core.edges[..st.m_open as usize],
                                    &core.extra,
                                    &core.spelling,
                                    &core.inline16,
                                    &core.lens,
                                    blk.n,
                                    mark,
                                    bits,
                                    a_open_lo,
                                    m_a,
                                    &mut core.lane_bufs,
                                    &mut out,
                                );
                            }
                        }
                        _ => unreachable!(),
                    }

                    if do_rle {
                        final_out.clear();
                        mibz2::rle::unrle(&out, &mut final_out, kernels).unwrap();
                        let crc = mibz2::crc::crc32(&final_out, kernels);
                        if r == 0 {
                            assert_eq!(crc, blk.expected_final_crc);
                        }
                        crc_acc ^= crc;
                    } else {
                        if r == 0 {
                            assert_eq!(out, blk.expected_bwt);
                        }
                        crc_acc ^= u32::from(out[0]);
                    }
                }
                let cpu_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
                let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
                black_box(crc_acc);
                cpu_samples[ai].push(cpu_ms);
                wall_samples[ai].push(wall_ms);
            }
        }

        let (prod_med, _, _, prod_sp) = summarize(&cpu_samples[0]);
        let (oc_med, _, _, _) = summarize(&cpu_samples[1]);
        println!(
            "\nQ2_SUMMARY\tsuite={sname}\tcache={}\trepeats={repeats}\tprod_spread={prod_sp:.4}\tvalid={}",
            if cold { "EVICT64" } else { "WARM" },
            prod_sp <= 1.25
        );
        for (ai, &name) in arm_names.iter().enumerate() {
            let (med, mn, mx, sp) = summarize(&cpu_samples[ai]);
            let (wmed, _, _, _) = summarize(&wall_samples[ai]);
            let ov_prod = if ai == 0 {
                "CTRL"
            } else {
                overlap_flag(&cpu_samples[ai], &cpu_samples[0])
            };
            let ov_oc = if ai == 1 {
                "OC_CTRL"
            } else {
                overlap_flag(&cpu_samples[ai], &cpu_samples[1])
            };
            println!(
                "Q2_ROW\t{sname}\t{name}\t{med:.2}\t{mn:.2}\t{mx:.2}\t{sp:.4}\t{:.4}x_prod({ov_prod})\t{:.4}x_oc({ov_oc})\twall={wmed:.2}",
                med / prod_med,
                med / oc_med
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <stage0|census-train|bench-q1|bench-q2> <wikidata.bz2> [--repeats N] [--cold] [--guards]", args[0]);
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let wiki = Path::new(&args[2]);
    let mut repeats = 7usize;
    let mut cold = false;
    let mut guards = false;
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--repeats" => {
                repeats = args[i + 1].parse().expect("repeats");
                i += 2;
            }
            "--cold" => {
                cold = true;
                i += 1;
            }
            "--guards" => {
                guards = true;
                i += 1;
            }
            other => {
                eprintln!("Unknown arg: {other}");
                std::process::exit(2);
            }
        }
    }

    match mode {
        "stage0" => run_stage0(wiki),
        "census-train" => run_census_train(wiki),
        "diag-train" => run_diag_train(wiki, repeats),
        "anatomy-heldout" => run_anatomy_heldout(wiki),
        "bench-q1" => run_bench_q1(wiki, repeats, cold),
        "bench-q2" => run_bench_q2(wiki, repeats, cold, guards),
        _ => {
            eprintln!("Unknown mode: {mode}");
            std::process::exit(2);
        }
    }
}

fn run_anatomy_heldout(wikidata_path: &Path) {
    let all = load_wikidata_blocks(wikidata_path);
    let open_all: Vec<&RealBlock> = all.iter().filter(|b| b.admitted).collect();
    let ho = &open_all[TRAIN_SPLIT_BLOCKS..];
    let total_bytes: u64 = ho.iter().map(|b| b.n as u64).sum();
    println!(
        "HELDOUT_ANATOMY: {} Open blocks, {} bytes ({:.2} MB)",
        ho.len(),
        total_bytes,
        total_bytes as f64 / 1e6
    );
    println!("tau\topenL16_m_M\tretA_m_M\tactual_visits_M\tshort_hits_M\topen_in_S_M\topen_in_skip_M\tzero_split_floor_M\tfloor/openL16\tB/vis_S\tB/vis_skip\tskip_MB\tlong_steps_M\tlong%\tpersist_MB\tscr_KiB\tu1_B");

    let mut core = OpenCore::default();
    let mut scratch = RunTrieScratch::default();
    let mut out = Vec::new();

    for &tau in &[2u32, 4, 8, 16, 32] {
        let mut tot_open_m = 0u64;
        let mut tot_ret_a_m = 0u64;
        let mut tot_actual = 0u64;
        let mut tot_short_hits = 0u64;
        let mut tot_open_in_s = 0u64;
        let mut tot_open_in_skip = 0u64;
        let mut tot_s_bytes = 0u64;
        let mut tot_skip_bytes = 0u64;
        let mut tot_long = 0u64;
        let mut tot_persist = 0usize;
        let mut max_scr = 0usize;
        let mut tot_u1 = 0usize;

        for blk in ho {
            let (_, _, f0, heads0, cursors0) = core.run_a6a_a6b_outq(
                &blk.records,
                blk.n as u32,
                blk.orig_ptr,
                PROD_LIMIT,
                &mut out,
            );
            let (bits0, _wide0) = core.wire_forward_outq(f0.m as usize, &heads0, &cursors0, &out);
            let mut open_step_at = vec![0u8; blk.n];
            {
                let mask0 = (1u32 << bits0) - 1;
                let wide0 = !core.extra.is_empty();
                let mut j = f0.mark;
                let mut at = 0usize;
                while at < blk.n {
                    open_step_at[at] = 1;
                    let e = core.edges[j as usize];
                    let code = if wide0 {
                        core.extra[j as usize]
                    } else {
                        e >> bits0
                    } as usize;
                    let len = core.lens[code];
                    let wlen = if len != 255 {
                        usize::from(len)
                    } else {
                        let slot = &core.inline16[code];
                        let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
                        let ep = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
                        ep - s
                    };
                    at += wlen;
                    j = e & mask0;
                    if j == f0.mark {
                        break;
                    }
                }
            }
            tot_open_m += f0.m as u64;

            let (mark, bits, _wide, _aol, _ma, short_start, st) = construct_hybrid_open_top3(
                &mut core,
                &mut scratch,
                &blk.records,
                blk.n,
                blk.orig_ptr,
                PROD_LIMIT,
                tau,
                u32::MAX,
                true,
                &mut out,
            )
            .unwrap();
            tot_ret_a_m += st.m_open as u64;
            tot_persist += core.persistent_bytes(st.m_open as usize);
            max_scr = max_scr.max(scratch.scratch_len_bytes());
            tot_u1 += st.u1_bytes;

            let mask = (1u32 << bits) - 1;
            let wide = !core.extra.is_empty();
            let mut j = mark;
            let mut at = 0usize;
            while at < blk.n {
                let e = core.edges[j as usize];
                let code = if wide {
                    core.extra[j as usize]
                } else {
                    e >> bits
                };
                let c = code as usize;
                let len = core.lens[c];
                let wlen = if len != 255 {
                    usize::from(len)
                } else {
                    tot_long += 1;
                    let slot = &core.inline16[c];
                    let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
                    let ep = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
                    ep - s
                };
                tot_actual += 1;
                let end = (at + wlen).min(blk.n);
                let mut cnt_open_here = 0u64;
                for &flag in &open_step_at[at..end] {
                    cnt_open_here += u64::from(flag);
                }
                if code >= short_start {
                    tot_short_hits += 1;
                    tot_open_in_s += cnt_open_here;
                    tot_s_bytes += (end - at) as u64;
                } else {
                    tot_open_in_skip += cnt_open_here;
                    tot_skip_bytes += (end - at) as u64;
                }
                at += wlen;
                j = e & mask;
                if j == mark {
                    break;
                }
            }
        }
        let floor = tot_short_hits + tot_open_in_skip;
        println!(
            "{tau}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.3}x\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.1}%\t{:.2}\t{:.1}\t{tot_u1}",
            tot_open_m as f64 / 1e6,
            tot_ret_a_m as f64 / 1e6,
            tot_actual as f64 / 1e6,
            tot_short_hits as f64 / 1e6,
            tot_open_in_s as f64 / 1e6,
            tot_open_in_skip as f64 / 1e6,
            floor as f64 / 1e6,
            floor as f64 / tot_open_m as f64,
            tot_s_bytes as f64 / tot_open_in_s.max(1) as f64,
            tot_skip_bytes as f64 / tot_open_in_skip.max(1) as f64,
            tot_skip_bytes as f64 / 1e6,
            tot_long as f64 / 1e6,
            100.0 * tot_long as f64 / tot_actual as f64,
            tot_persist as f64 / 1e6,
            max_scr as f64 / 1024.0
        );
    }
}

fn run_diag_train(wikidata_path: &Path, repeats: usize) {
    let all = load_wikidata_blocks(wikidata_path);
    let open_all: Vec<&RealBlock> = all.iter().filter(|b| b.admitted).collect();
    let train = &open_all[..TRAIN_SPLIT_BLOCKS];

    let configs: &[(&str, Option<u32>)] = &[
        ("ctrl_open_L16", None),
        ("hyb_open_t2", Some(2)),
        ("hyb_open_t4", Some(4)),
        ("hyb_open_t8", Some(8)),
        ("hyb_open_t16", Some(16)),
    ];
    let mut core = OpenCore::default();
    let mut scratch = RunTrieScratch::default();
    let mut tmp = Vec::new();
    let mut prebuilt: Vec<Vec<PrebuiltBlock>> = Vec::with_capacity(configs.len());

    println!(
        "DIAG_TRAIN_PREBUILT_STATS\tarm\tpersist_MB\tsteps_M\tlong_steps_M\tlong%\tspelling_MB"
    );
    for &(name, tau_opt) in configs {
        let mut list = Vec::with_capacity(train.len());
        let mut tot_persist = 0usize;
        let mut tot_spell = 0usize;
        let mut tot_steps = 0u64;
        let mut long_steps = 0u64;
        for blk in train {
            let (mark, bits, a_open_lo, m_a, is_hyb, decl, m_open) = if let Some(tau) = tau_opt {
                let (mk, bi, _w, aol, ma, _ss, st) = construct_hybrid_open_top3(
                    &mut core,
                    &mut scratch,
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    PROD_LIMIT,
                    tau,
                    u32::MAX,
                    true,
                    &mut tmp,
                )
                .unwrap();
                (
                    mk,
                    bi,
                    aol,
                    ma,
                    !st.declined,
                    st.declined,
                    st.m_open as usize,
                )
            } else {
                let (_, _, f, heads, cursors) = core.run_a6a_a6b_outq(
                    &blk.records,
                    blk.n as u32,
                    blk.orig_ptr,
                    PROD_LIMIT,
                    &mut tmp,
                );
                let (bi, _w) = core.wire_forward_outq(f.m as usize, &heads, &cursors, &tmp);
                (f.mark, bi, 0, 0, false, false, f.m as usize)
            };
            tot_persist += core.persistent_bytes(m_open);
            tot_spell += core.spelling.len();
            // Count exact LONG steps in 1-lane walk
            let mask = (1u32 << bits) - 1;
            let wide = !core.extra.is_empty();
            let mut j = mark;
            let mut at = 0usize;
            while at < blk.n {
                let e = core.edges[j as usize];
                let code = if wide {
                    core.extra[j as usize]
                } else {
                    e >> bits
                } as usize;
                let len = core.lens[code];
                tot_steps += 1;
                if len == 255 {
                    long_steps += 1;
                    let slot = &core.inline16[code];
                    let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
                    let ep = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
                    at += ep - s;
                } else {
                    at += usize::from(len);
                }
                j = e & mask;
                if j == mark {
                    break;
                }
            }
            list.push(PrebuiltBlock {
                edges: core.edges[..m_open].to_vec(),
                extra: core.extra.clone(),
                spelling: core.spelling.clone(),
                inline16: core.inline16.clone(),
                lens: core.lens.clone(),
                n: blk.n,
                mark,
                bits,
                a_open_lo,
                m_a,
                is_hybrid: is_hyb,
                declined: decl,
            });
        }
        println!(
            "DIAG_STAT\t{name}\t{:.2}\t{:.2}\t{:.2}\t{:.1}%\t{:.2}",
            tot_persist as f64 / 1e6,
            tot_steps as f64 / 1e6,
            long_steps as f64 / 1e6,
            100.0 * long_steps as f64 / tot_steps as f64,
            tot_spell as f64 / 1e6
        );
        prebuilt.push(list);
    }

    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut out = Vec::new();
    let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); configs.len()];
    for r in 0..repeats {
        for offset in 0..configs.len() {
            let ai = (r + offset) % configs.len();
            let c0 = thread_cpu_ns();
            let mut acc = 0u64;
            for pb in prebuilt[ai].iter_mut() {
                if pb.is_hybrid && !pb.declined {
                    emit_fwd_4lane_hybrid(
                        &mut pb.edges,
                        &pb.extra,
                        &pb.spelling,
                        &pb.inline16,
                        &pb.lens,
                        pb.n,
                        pb.mark,
                        pb.bits,
                        pb.a_open_lo,
                        pb.m_a,
                        &mut lane_bufs,
                        &mut out,
                    );
                } else {
                    emit_fwd_4lane_online(
                        &mut pb.edges,
                        &pb.extra,
                        &pb.spelling,
                        &pb.inline16,
                        &pb.lens,
                        pb.n,
                        pb.mark,
                        pb.bits,
                        &mut lane_bufs,
                        &mut out,
                    );
                }
                acc = acc.wrapping_add(u64::from(out[0]));
            }
            let cpu_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
            black_box(acc);
            cpu_samples[ai].push(cpu_ms);
        }
    }
    // Also test Flat32Dict (branchless <=32B spelling) on ctrl_open_L16 and hyb_open_t2
    // to isolate LONG-branch overhead from the U_1 visit floor.
    let flat_arms: Vec<(&str, usize)> = vec![
        ("ctrl_open_L16_flat32", 0),
        ("hyb_open_t2_flat32", 1),
        ("hyb_open_t4_flat32", 2),
    ];
    let mut flat_dicts: Vec<Vec<open_selective_contraction::open_core::Flat32Dict>> = Vec::new();
    for &(_, src_idx) in &flat_arms {
        let mut dicts = Vec::with_capacity(train.len());
        for pb in &prebuilt[src_idx] {
            dicts.push(
                open_selective_contraction::open_core::Flat32Dict::from_open(
                    &pb.inline16,
                    &pb.lens,
                    &pb.spelling,
                ),
            );
        }
        flat_dicts.push(dicts);
    }
    let mut flat_cpu: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); flat_arms.len()];
    for r in 0..repeats {
        for offset in 0..flat_arms.len() {
            let fi = (r + offset) % flat_arms.len();
            let src_idx = flat_arms[fi].1;
            let c0 = thread_cpu_ns();
            let mut acc = 0u64;
            for (bi, pb) in prebuilt[src_idx].iter_mut().enumerate() {
                let ok = open_selective_contraction::open_core::emit_fwd_4lane_flat32(
                    &mut pb.edges,
                    &flat_dicts[fi][bi],
                    pb.n,
                    pb.mark,
                    pb.bits,
                    pb.a_open_lo,
                    pb.m_a,
                    pb.is_hybrid && !pb.declined,
                    &mut lane_bufs,
                    &mut out,
                );
                assert!(ok);
                if r == 0 {
                    assert_eq!(out, train[bi].expected_bwt, "flat32 mismatch");
                }
                acc = acc.wrapping_add(u64::from(out[0]));
            }
            let cpu_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
            black_box(acc);
            flat_cpu[fi].push(cpu_ms);
        }
    }
    let (ctrl_med, _, _, ctrl_sp) = summarize(&cpu_samples[0]);
    println!("\nDIAG_TRAIN_E4_CPU\trepeats={repeats}\tctrl_spread={ctrl_sp:.4}");
    for (ai, &(name, _)) in configs.iter().enumerate() {
        let (med, mn, mx, sp) = summarize(&cpu_samples[ai]);
        let ov = if ai == 0 {
            "CTRL"
        } else {
            overlap_flag(&cpu_samples[ai], &cpu_samples[0])
        };
        println!(
            "DIAG_E4\t{name}\t{med:.2}\t[{mn:.2}..{mx:.2}]\tsp={sp:.3}\t{:.4}x\t{ov}",
            med / ctrl_med
        );
    }
    for (fi, &(name, _)) in flat_arms.iter().enumerate() {
        let (med, mn, mx, sp) = summarize(&flat_cpu[fi]);
        let ov = overlap_flag(&flat_cpu[fi], &cpu_samples[0]);
        println!(
            "DIAG_E4_FLAT32\t{name}\t{med:.2}\t[{mn:.2}..{mx:.2}]\tsp={sp:.3}\t{:.4}x\t{ov}",
            med / ctrl_med
        );
    }
}
