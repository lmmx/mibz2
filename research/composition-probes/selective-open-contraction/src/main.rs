//! Benchmark and verification CLI for `decoder-composition--selective-open-contraction`.
//!
//! Usage:
//!   selective-open-contraction exact <WIKIDATA.bz2>
//!   selective-open-contraction census <WIKIDATA.bz2> [--split train|heldout]
//!   selective-open-contraction prebuilt <WIKIDATA.bz2> [--split train|heldout] [--repeats N] [--evict] [--raw-tsv PATH]
//!   selective-open-contraction paid <WIKIDATA.bz2> [--split train|heldout] [--repeats N] [--evict] [--raw-tsv PATH]
//!   selective-open-contraction guards [--text-bz2 PATH ...] [--repeats N]

#![forbid(unsafe_code)]

use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{crc, mtf, rle, Kernels};
use selective_open_contraction::open_base::{LaneArena, OpenRKernel, PROD_LIMIT};
use selective_open_contraction::trie::TrieScratch;
use selective_open_contraction::{
    build_prebuilt, records_of, reference_bwt_inverse, thread_cpu_ns, PrebuiltOverlay,
    SelectiveConfig, SelectiveOpenDecoder,
};
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

struct LoadedBlock {
    records: Vec<u16>,
    runs: Runs,
    n: usize,
    orig_ptr: u32,
    expected_crc: u32,
    admitted_open: bool,
    ref_bwt: Vec<u8>,
    ref_decoded_len: usize,
}

fn load_bz2(path: &str, keep_ref_bwt: bool) -> Vec<LoadedBlock> {
    let data = std::fs::read(path).expect("read bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut open_probe = OpenCells::default();
    let mut out_bwt = Vec::new();
    let mut decoded = Vec::new();
    let mut blocks = Vec::new();

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let mut r = Runs::default();
        let n = if runs::takes_runs(&b) {
            runs::front(&b, &mut r, k).expect("runs::front")
        } else {
            mtf::mtf(&b, &mut ll, &mut counts, k).expect("mtf");
            ll.len()
        };
        mtf::mtf(&b, &mut ll, &mut counts, k).expect("mtf for records");
        debug_assert_eq!(ll.len(), n);
        let records = records_of(&ll);
        let p = b.orig_ptr;
        let admitted_open = n >= 90_000 && records.len() * 100 < n * 21 && runs::takes_runs(&b);

        if admitted_open {
            open_probe.invert_runs(&r, n, p, &mut out_bwt, k);
        } else if runs::takes_runs(&b) {
            let mut seg = Segmented::default();
            seg.invert_runs(&r, n, p, &mut out_bwt, k);
        } else {
            let mut seg = Segmented::default();
            seg.invert(&ll, &counts, p, &mut out_bwt);
        }
        decoded.clear();
        rle::unrle(&out_bwt, &mut decoded, k).expect("unrle ref");
        let got_crc = crc::crc32(&decoded, k);
        assert_eq!(got_crc, b.crc, "reference CRC mismatch on loaded block");

        blocks.push(LoadedBlock {
            records,
            runs: r,
            n,
            orig_ptr: p,
            expected_crc: b.crc,
            admitted_open,
            ref_bwt: if keep_ref_bwt {
                out_bwt.clone()
            } else {
                Vec::new()
            },
            ref_decoded_len: decoded.len(),
        });
        syms = b.syms;
    }
    blocks
}

fn evict_cache(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    black_box(acc);
}

fn select_open_blocks<'a>(blocks: &'a [LoadedBlock], split: &str) -> Vec<&'a LoadedBlock> {
    let open: Vec<&LoadedBlock> = blocks.iter().filter(|b| b.admitted_open).collect();
    match split {
        "train" => open[..TRAIN_SPLIT_BLOCKS.min(open.len())].to_vec(),
        "heldout" => {
            if open.len() > TRAIN_SPLIT_BLOCKS {
                open[TRAIN_SPLIT_BLOCKS..].to_vec()
            } else {
                open
            }
        }
        "all" => open,
        other => panic!("unknown split: {other}"),
    }
}

fn cmd_exact(path: &str) {
    let blocks = load_bz2(path, true);
    let open_blocks: Vec<&LoadedBlock> = blocks.iter().filter(|b| b.admitted_open).collect();
    let k = Kernels::detect();
    let mut out = Vec::new();
    let mut decoded = Vec::new();

    println!(
        "Loaded {} total blocks ({} Open blocks) from {}",
        blocks.len(),
        open_blocks.len(),
        path
    );

    let configs = [
        (
            "openr_l16_4l",
            SelectiveConfig::new(0, 16, true, true, false),
        ),
        (
            "v1_t2_l16_1l",
            SelectiveConfig::new(2, 16, false, false, true),
        ),
        (
            "v1_t2_l16_4l",
            SelectiveConfig::new(2, 16, false, true, true),
        ),
        (
            "v2_t2_l16_4l",
            SelectiveConfig::new(2, 16, true, true, true),
        ),
        (
            "v2_t4_l16_4l",
            SelectiveConfig::new(4, 16, true, true, true),
        ),
        (
            "v2_t8_l16_4l",
            SelectiveConfig::new(8, 16, true, true, true),
        ),
        (
            "v2_t16_l16_4l",
            SelectiveConfig::new(16, 16, true, true, true),
        ),
        (
            "v2_t8_l32_4l",
            SelectiveConfig::new(8, 32, true, true, true),
        ),
        (
            "v2_t16_l32_4l",
            SelectiveConfig::new(16, 32, true, true, true),
        ),
    ];

    for (name, cfg) in configs {
        let mut dec = SelectiveOpenDecoder::new(cfg);
        let mut lanes4_used = 0usize;
        let mut wide_used = 0usize;
        let mut declined = 0usize;
        for (bi, blk) in open_blocks.iter().enumerate() {
            let bm = dec
                .invert_block_paid(
                    &blk.records,
                    Some(&blk.runs),
                    blk.n,
                    blk.orig_ptr,
                    &mut out,
                    k,
                    false,
                    false,
                )
                .expect("invert_block_paid");
            assert_eq!(
                out, blk.ref_bwt,
                "BWT mismatch on arm {} block {} (n={} p={})",
                name, bi, blk.n, blk.orig_ptr
            );
            let (got_crc, _) = SelectiveOpenDecoder::finish_rle_crc(
                &out,
                blk.expected_crc,
                k,
                &mut decoded,
                false,
            )
            .expect("RLE+CRC exact");
            assert_eq!(got_crc, blk.expected_crc);
            assert_eq!(decoded.len(), blk.ref_decoded_len);
            if bm.used_lanes4 {
                lanes4_used += 1;
            }
            if bm.wide_edges {
                wide_used += 1;
            }
            if bm.declined {
                declined += 1;
            }
        }
        println!(
            "EXACT PASS: {:<15} {}/{} Open blocks byte+CRC exact (lanes4={} wide={} declined={})",
            name,
            open_blocks.len(),
            open_blocks.len(),
            lanes4_used,
            wide_used,
            declined
        );
    }

    let mut dec = SelectiveOpenDecoder::new(SelectiveConfig::new(4, 16, true, true, true));
    let b0 = open_blocks[0];
    assert!(dec
        .invert_block_paid(
            &b0.records,
            None,
            b0.n,
            b0.n as u32,
            &mut out,
            k,
            true,
            false
        )
        .is_err());
    assert!(dec
        .invert_block_paid(&b0.records, None, 0, 0, &mut out, k, true, false)
        .is_err());
    assert!(SelectiveOpenDecoder::finish_rle_crc(
        &b0.ref_bwt,
        b0.expected_crc ^ 1,
        k,
        &mut decoded,
        false
    )
    .is_err());
    println!("MALFORMED PASS: bad orig_ptr, empty block, and corrupt CRC rejected cleanly");
}

fn cmd_census(path: &str, split: &str) {
    let blocks = load_bz2(path, true);
    let sel = select_open_blocks(&blocks, split);
    let total_bytes: u64 = sel.iter().map(|b| b.n as u64).sum();
    println!(
        "=== Stage 0 Structural & Correlation Census: {} ({} blocks, {} B) ===",
        split,
        sel.len(),
        total_bytes
    );
    println!(
        "{:<16} {:>10} {:>10} {:>9} {:>9} {:>7} {:>6} {:>6} {:>7} {:>7} {:>8} {:>9} {:>5}",
        "arm",
        "tot_vis",
        "short_hit",
        "a_fb_vis",
        "ropen_fb",
        "cov%",
        "fb_B/v",
        "in_B/v",
        "open_w",
        "shrt_w",
        "rep_MB",
        "trie_nod",
        "wide"
    );

    let grid = [
        ("openr_t0_l4", 0u32, 4u32),
        ("openr_t0_l8", 0, 8),
        ("openr_t0_l12", 0, 12),
        ("openr_t0_l16", 0, 16),
        ("openr_t0_l24", 0, 24),
        ("openr_t0_l32", 0, 32),
        ("openr_t0_l64", 0, 64),
        ("sel_t2_l16", 2, 16),
        ("sel_t4_l16", 4, 16),
        ("sel_t8_l16", 8, 16),
        ("sel_t16_l16", 16, 16),
        ("sel_t32_l16", 32, 16),
        ("sel_t2_l32", 2, 32),
        ("sel_t8_l32", 8, 32),
        ("sel_t16_l32", 16, 32),
    ];

    let mut scratch = TrieScratch::default();
    let mut kernel = OpenRKernel::default();
    let mut arena = LaneArena::default();
    let mut out = Vec::new();
    let mut base_open_vis_l16 = 0u64;

    for (name, tau, limit) in grid {
        let cfg = SelectiveConfig::new(tau, limit, true, true, true);
        let (mut tot_vis, mut short_hit, mut a_fb, mut ropen_fb) = (0u64, 0u64, 0u64, 0u64);
        let (mut short_b, mut fb_b) = (0u64, 0u64);
        let (mut open_w, mut short_w, mut rep_b) = (0u64, 0u64, 0u64);
        let (mut trie_nod, mut wide_cnt) = (0u64, 0usize);
        for blk in &sel {
            let mut pb = build_prebuilt(
                &blk.records,
                blk.n,
                blk.orig_ptr,
                cfg,
                &mut scratch,
                &mut kernel,
            )
            .expect("build_prebuilt");
            let vb = pb.count_visits();
            pb.emit_into(true, &mut arena, &mut out);
            assert_eq!(out, blk.ref_bwt, "census exact mismatch on {}", name);
            tot_vis += vb.total_visits;
            short_hit += vb.short_hits;
            a_fb += vb.a_fallback_visits;
            ropen_fb += vb.r_open_fallback_visits;
            short_b += vb.short_bytes;
            fb_b += vb.open_fallback_bytes;
            open_w += pb.open_word_limit as u64 - 256;
            short_w += pb.shortcut_words;
            rep_b += pb.rep_bytes as u64;
            trie_nod += pb.trie_nodes;
            if pb.meta.wide_edges {
                wide_cnt += 1;
            }
        }
        if name == "openr_t0_l16" {
            base_open_vis_l16 = tot_vis;
        }
        let fb_vis = a_fb + ropen_fb;
        let fb_bpv = if fb_vis > 0 {
            fb_b as f64 / fb_vis as f64
        } else {
            0.0
        };
        let bypassed_open = if limit == 16 && tau >= 2 && base_open_vis_l16 > ropen_fb {
            base_open_vis_l16 - ropen_fb
        } else {
            0
        };
        let in_bpv = if bypassed_open > 0 {
            short_b as f64 / bypassed_open as f64
        } else {
            0.0
        };
        println!(
            "{:<16} {:>10} {:>10} {:>9} {:>9} {:>6.2}% {:>6.2} {:>6.2} {:>7} {:>7} {:>8.2} {:>9} {:>5}",
            name,
            tot_vis,
            short_hit,
            a_fb,
            ropen_fb,
            100.0 * (short_b as f64) / (total_bytes as f64),
            fb_bpv,
            in_bpv,
            open_w / sel.len() as u64,
            short_w / sel.len() as u64,
            rep_b as f64 / (1024.0 * 1024.0),
            trie_nod,
            wide_cnt
        );
    }
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let m = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals[m]
    } else {
        0.5 * (vals[m - 1] + vals[m])
    }
}

fn cmd_prebuilt(path: &str, split: &str, repeats: usize, evict: bool, raw_tsv: Option<&str>) {
    let blocks = load_bz2(path, true);
    let sel = select_open_blocks(&blocks, split);
    let total_bytes: u64 = sel.iter().map(|b| b.n as u64).sum();

    let arm_specs = [
        (
            "ctrl_openr_l16_4l",
            SelectiveConfig::new(0, 16, true, true, true),
        ),
        (
            "ov_t2_l16_4l",
            SelectiveConfig::new(2, 16, true, true, true),
        ),
        (
            "ov_t4_l16_4l",
            SelectiveConfig::new(4, 16, true, true, true),
        ),
        (
            "ov_t8_l16_4l",
            SelectiveConfig::new(8, 16, true, true, true),
        ),
        (
            "ov_t16_l16_4l",
            SelectiveConfig::new(16, 16, true, true, true),
        ),
        (
            "ov_t2_l16_1l",
            SelectiveConfig::new(2, 16, true, false, true),
        ),
    ];

    let mut scratch = TrieScratch::default();
    let mut kernel = OpenRKernel::default();
    let mut prebuilt: Vec<(&str, bool, Vec<PrebuiltOverlay>, u64)> = Vec::new();
    for (name, cfg) in arm_specs {
        let mut pbs = Vec::with_capacity(sel.len());
        let mut rep_bytes = 0u64;
        for blk in &sel {
            let pb = build_prebuilt(
                &blk.records,
                blk.n,
                blk.orig_ptr,
                cfg,
                &mut scratch,
                &mut kernel,
            )
            .expect("build_prebuilt");
            rep_bytes += pb.rep_bytes as u64;
            pbs.push(pb);
        }
        prebuilt.push((name, cfg.use_lanes4, pbs, rep_bytes));
    }

    let mut flush_buf = if evict {
        vec![0u8; FLUSH_BYTES]
    } else {
        Vec::new()
    };
    let mut arena = LaneArena::default();
    let mut out = Vec::with_capacity(900_032);
    let n_arms = prebuilt.len();
    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); n_arms];
    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); n_arms];

    let mut tsv = raw_tsv.map(|p| {
        let mut f = File::create(p).expect("create raw_tsv");
        writeln!(f, "repeat\tarm\tmode\tcpu_ms\twall_ms\trep_mb").unwrap();
        f
    });

    for (name, use_l4, pbs, _) in &mut prebuilt {
        for (bi, pb) in pbs.iter_mut().enumerate() {
            pb.emit_into(*use_l4, &mut arena, &mut out);
            assert_eq!(
                out, sel[bi].ref_bwt,
                "prebuilt mismatch {} blk {}",
                name, bi
            );
        }
    }

    for rep in 0..repeats {
        for step in 0..n_arms {
            let ai = (rep + step) % n_arms;
            if evict {
                evict_cache(&mut flush_buf);
            }
            let (name, use_l4, pbs, rep_b) = &mut prebuilt[ai];
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            let mut chk = 0usize;
            for pb in pbs.iter_mut() {
                pb.emit_into(*use_l4, &mut arena, &mut out);
                chk ^= out.len() ^ usize::from(out[0]) ^ usize::from(out[out.len() - 1]);
            }
            let w_ms = w0.elapsed().as_secs_f64() * 1000.0;
            let c_ms = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
            black_box(chk);
            cpu_ms[ai].push(c_ms);
            wall_ms[ai].push(w_ms);
            if let Some(f) = &mut tsv {
                writeln!(
                    f,
                    "{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}",
                    rep,
                    name,
                    if evict { "EVICT64" } else { "WARM" },
                    c_ms,
                    w_ms,
                    *rep_b as f64 / (1024.0 * 1024.0)
                )
                .unwrap();
            }
        }
    }

    println!(
        "=== Stage 1 Prebuilt Consumer ({}, {}, {} blocks, {} B, n={}) ===",
        split,
        if evict { "EVICT64" } else { "WARM" },
        sel.len(),
        total_bytes,
        repeats
    );
    println!(
        "{:<20} {:>10} {:>22} {:>8} {:>8} {:>8} {:>8}",
        "arm", "cpu_med", "[min..max]", "spread", "vs_ctrl", "wall_med", "rep_MB"
    );
    let mut ctrl_sorted = cpu_ms[0].clone();
    let ctrl_med = median(&mut ctrl_sorted);
    let ctrl_min = ctrl_sorted[0];
    let ctrl_max = ctrl_sorted[ctrl_sorted.len() - 1];
    for ai in 0..n_arms {
        let mut cs = cpu_ms[ai].clone();
        let cmed = median(&mut cs);
        let cmin = cs[0];
        let cmax = cs[cs.len() - 1];
        let mut ws = wall_ms[ai].clone();
        let wmed = median(&mut ws);
        let spread = if cmin > 0.0 { cmax / cmin } else { 0.0 };
        let zo = if ai == 0 {
            if spread <= 1.25 {
                "VALID"
            } else {
                "VOID"
            }
        } else if cmax < ctrl_min {
            "ZO_FAST"
        } else if cmin > ctrl_max {
            "ZO_SLOW"
        } else {
            "ovlp"
        };
        println!(
            "{:<20} {:>10.2} [{:>8.2}..{:>8.2}] {:>7.3} {:>7.4}x {:>8.2} {:>8.2}  {}",
            prebuilt[ai].0,
            cmed,
            cmin,
            cmax,
            spread,
            cmed / ctrl_med,
            wmed,
            prebuilt[ai].3 as f64 / (1024.0 * 1024.0),
            zo
        );
    }
}

enum PaidArm {
    ShippedOpen,
    Selective {
        name: &'static str,
        cfg: SelectiveConfig,
    },
}

fn cmd_paid(path: &str, split: &str, repeats: usize, evict: bool, raw_tsv: Option<&str>) {
    let blocks = load_bz2(path, true);
    let sel = select_open_blocks(&blocks, split);
    let total_bytes: u64 = sel.iter().map(|b| b.n as u64).sum();
    let k = Kernels::detect();

    let arms = [
        PaidArm::ShippedOpen,
        PaidArm::Selective {
            name: "ctrl_openr_l16",
            cfg: SelectiveConfig::new(0, 16, true, true, true),
        },
        PaidArm::Selective {
            name: "v1_t8_l16",
            cfg: SelectiveConfig::new(8, 16, false, true, true),
        },
        PaidArm::Selective {
            name: "v2_t8_l16",
            cfg: SelectiveConfig::new(8, 16, true, true, true),
        },
        PaidArm::Selective {
            name: "v2_t16_l32",
            cfg: SelectiveConfig::new(16, 32, true, true, true),
        },
        PaidArm::Selective {
            name: "v3_openr_l32",
            cfg: SelectiveConfig::new(0, 32, true, true, true),
        },
        PaidArm::Selective {
            name: "v3_openr_l8",
            cfg: SelectiveConfig::new(0, 8, true, true, true),
        },
    ];

    let n_arms = arms.len();
    let mut flush_buf = if evict {
        vec![0u8; FLUSH_BYTES]
    } else {
        Vec::new()
    };
    let mut shipped_open = OpenCells::default();
    let mut decoders: Vec<Option<SelectiveOpenDecoder>> = arms
        .iter()
        .map(|a| match a {
            PaidArm::ShippedOpen => None,
            PaidArm::Selective { cfg, .. } => Some(SelectiveOpenDecoder::new(*cfg)),
        })
        .collect();

    let mut out = Vec::with_capacity(900_032);
    let mut decoded = Vec::with_capacity(1_000_000);

    let mut ce_cpu: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); n_arms];
    let mut full_cpu: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); n_arms];
    let mut full_wall: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); n_arms];
    let mut phase_cpu: Vec<[f64; 8]> = vec![[0.0; 8]; n_arms];
    let mut max_scratch_kib: Vec<f64> = vec![0.0; n_arms];

    let mut tsv = raw_tsv.map(|p| {
        let mut f = File::create(p).expect("create raw_tsv");
        writeln!(
            f,
            "repeat\tarm\tmode\tce_cpu_ms\tfull_cpu_ms\tfull_wall_ms\tpk_kib"
        )
        .unwrap();
        f
    });

    // Warmup + exact parity check on all blocks
    for ai in 0..n_arms {
        for (bi, blk) in sel.iter().enumerate() {
            match &arms[ai] {
                PaidArm::ShippedOpen => {
                    shipped_open.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                }
                PaidArm::Selective { .. } => {
                    let dec = decoders[ai].as_mut().unwrap();
                    dec.invert_block_paid(
                        &blk.records,
                        Some(&blk.runs),
                        blk.n,
                        blk.orig_ptr,
                        &mut out,
                        k,
                        false,
                        false,
                    )
                    .expect("paid warmup");
                }
            }
            assert_eq!(
                out, blk.ref_bwt,
                "paid warmup BWT mismatch arm {} blk {}",
                ai, bi
            );
            let (got_crc, _) = SelectiveOpenDecoder::finish_rle_crc(
                &out,
                blk.expected_crc,
                k,
                &mut decoded,
                false,
            )
            .expect("paid warmup CRC");
            assert_eq!(got_crc, blk.expected_crc);
        }
    }

    // Clean timed repeats (ZERO per-block phase syscalls inside timed loop!)
    for rep in 0..repeats {
        for step in 0..n_arms {
            let ai = (rep + step) % n_arms;
            if evict {
                evict_cache(&mut flush_buf);
            }
            let arm_name = match &arms[ai] {
                PaidArm::ShippedOpen => "ctrl_mibz2_open",
                PaidArm::Selective { name, .. } => name,
            };
            let mut pk_bytes = 0usize;
            let mut chk = 0u32;

            // Time C+E sweep first, then Full (C+E+RLE+CRC) via single pair of CPU timestamps per sweep
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            for blk in &sel {
                match &arms[ai] {
                    PaidArm::ShippedOpen => {
                        shipped_open.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                    }
                    PaidArm::Selective { .. } => {
                        let dec = decoders[ai].as_mut().unwrap();
                        let bm = dec
                            .invert_block_paid(
                                &blk.records,
                                Some(&blk.runs),
                                blk.n,
                                blk.orig_ptr,
                                &mut out,
                                k,
                                false,
                                false,
                            )
                            .expect("paid run");
                        pk_bytes = pk_bytes.max(bm.peak_scratch_bytes);
                    }
                }
                let (got_crc, _) = SelectiveOpenDecoder::finish_rle_crc(
                    &out,
                    blk.expected_crc,
                    k,
                    &mut decoded,
                    false,
                )
                .expect("rle+crc");
                chk ^= got_crc;
            }
            let w_ms = w0.elapsed().as_secs_f64() * 1000.0;
            let fl_ms = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
            black_box(chk);

            // Also measure pure BWT C+E sweep cleanly (2 syscalls total!)
            if evict {
                evict_cache(&mut flush_buf);
            }
            let c_ce0 = thread_cpu_ns();
            let mut chk_ce = 0usize;
            for blk in &sel {
                match &arms[ai] {
                    PaidArm::ShippedOpen => {
                        shipped_open.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                    }
                    PaidArm::Selective { .. } => {
                        let dec = decoders[ai].as_mut().unwrap();
                        let _ = dec
                            .invert_block_paid(
                                &blk.records,
                                Some(&blk.runs),
                                blk.n,
                                blk.orig_ptr,
                                &mut out,
                                k,
                                false,
                                false,
                            )
                            .expect("paid ce");
                    }
                }
                chk_ce ^= out.len() ^ usize::from(out[0]);
            }
            let ce_ms = thread_cpu_ns().saturating_sub(c_ce0) as f64 / 1e6;
            black_box(chk_ce);

            ce_cpu[ai].push(ce_ms);
            full_cpu[ai].push(fl_ms);
            full_wall[ai].push(w_ms);
            max_scratch_kib[ai] = max_scratch_kib[ai].max(pk_bytes as f64 / 1024.0);
            if let Some(f) = &mut tsv {
                writeln!(
                    f,
                    "{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.1}",
                    rep,
                    arm_name,
                    if evict { "EVICT64" } else { "WARM" },
                    ce_ms,
                    fl_ms,
                    w_ms,
                    pk_bytes as f64 / 1024.0
                )
                .unwrap();
            }
        }
    }

    // Separate dedicated steal-free CPU phase dissection sweep (1 pass, outside timed repeats)
    for ai in 0..n_arms {
        let mut ph = [0u64; 8];
        for blk in &sel {
            match &arms[ai] {
                PaidArm::ShippedOpen => {
                    let t0 = thread_cpu_ns();
                    shipped_open.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                    ph[6] += thread_cpu_ns().saturating_sub(t0);
                }
                PaidArm::Selective { .. } => {
                    let dec = decoders[ai].as_mut().unwrap();
                    let bm = dec
                        .invert_block_paid(
                            &blk.records,
                            Some(&blk.runs),
                            blk.n,
                            blk.orig_ptr,
                            &mut out,
                            k,
                            false,
                            true,
                        )
                        .expect("phase pass");
                    ph[0] += bm.disc_ns;
                    ph[1] += bm.open_pass1_ns;
                    ph[2] += bm.open_endpoint_ns;
                    ph[3] += bm.open_wire_ns;
                    ph[4] += bm.trie_table_ns;
                    ph[5] += bm.trie_ns;
                    ph[6] += bm.emit_ns;
                }
            }
            let (_, rle_ns) =
                SelectiveOpenDecoder::finish_rle_crc(&out, blk.expected_crc, k, &mut decoded, true)
                    .expect("phase rle");
            ph[7] += rle_ns;
        }
        for i in 0..8 {
            phase_cpu[ai][i] = ph[i] as f64 / 1e6;
        }
    }

    println!(
        "=== Stage 2/3 Paid Composition ({}, {}, {} blocks, {} B, n={}) ===",
        split,
        if evict { "EVICT64" } else { "WARM" },
        sel.len(),
        total_bytes,
        repeats
    );
    println!(
        "{:<18} {:>8} {:>8} {:>7} {:>8} {:>8} {:>7} | {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} | {:>7}",
        "arm",
        "CE_cpu",
        "vs_ship",
        "sprd",
        "Full_cpu",
        "vs_ship",
        "wall",
        "disc",
        "p1",
        "endpt",
        "wire",
        "tbl",
        "trie",
        "emit",
        "rle",
        "pkKiB"
    );

    let mut s_ce = ce_cpu[0].clone();
    let ship_ce_med = median(&mut s_ce);
    let mut s_fl = full_cpu[0].clone();
    let ship_fl_med = median(&mut s_fl);
    for ai in 0..n_arms {
        let arm_name = match &arms[ai] {
            PaidArm::ShippedOpen => "ctrl_mibz2_open",
            PaidArm::Selective { name, .. } => name,
        };
        let mut ces = ce_cpu[ai].clone();
        let ce_med = median(&mut ces);
        let spread = if ces[0] > 0.0 {
            ces[ces.len() - 1] / ces[0]
        } else {
            0.0
        };
        let mut fls = full_cpu[ai].clone();
        let fl_med = median(&mut fls);
        let mut ws = full_wall[ai].clone();
        let w_med = median(&mut ws);
        let p = phase_cpu[ai];
        println!(
            "{:<18} {:>8.2} {:>7.4}x {:>7.3} {:>8.2} {:>7.4}x {:>7.1} | {:>5.1} {:>5.1} {:>5.1} {:>5.1} {:>5.1} {:>5.1} {:>5.1} {:>5.1} | {:>7.1}",
            arm_name,
            ce_med,
            ce_med / ship_ce_med,
            spread,
            fl_med,
            fl_med / ship_fl_med,
            w_med,
            p[0],
            p[1],
            p[2],
            p[3],
            p[4],
            p[5],
            p[6],
            p[7],
            max_scratch_kib[ai]
        );
    }
}

fn cmd_guards(text_paths: &[String], repeats: usize) {
    let k = Kernels::detect();
    let mut out = Vec::new();
    let mut decoded = Vec::new();

    type SyntheticBlock = (Vec<u16>, usize, u32, Vec<u8>);
    let mut synthetics: Vec<(&str, Vec<SyntheticBlock>)> = Vec::new();
    {
        let mut runs_blks = Vec::new();
        for s in 0..8u32 {
            let n = 200_000usize;
            let mut l = vec![0u8; n];
            let mut pos = 0usize;
            let mut c = (s as u8).wrapping_mul(17);
            while pos < n {
                let len = (300 + ((pos as u32 ^ (s * 997)) % 700) as usize).min(n - pos);
                l[pos..pos + len].fill(c);
                pos += len;
                c = c.wrapping_add(1);
            }
            let p = (s * 12345 + 7) % n as u32;
            let ref_bwt = reference_bwt_inverse(&l, p as usize);
            runs_blks.push((records_of(&l), n, p, ref_bwt));
        }
        synthetics.push(("guard_runs_8x200k", runs_blks));

        let mut rand_blks = Vec::new();
        for s in 0..8u32 {
            let n = 100_000usize;
            let mut state = 0x1234_5678_9abc_def0u64 ^ u64::from(s + 1);
            let mut l = Vec::with_capacity(n);
            for _ in 0..n {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                l.push((state >> 56) as u8);
            }
            let p = (s * 777 + 3) % n as u32;
            let ref_bwt = reference_bwt_inverse(&l, p as usize);
            rand_blks.push((records_of(&l), n, p, ref_bwt));
        }
        synthetics.push(("guard_random_8x100k", rand_blks));

        let mut one_blks = Vec::new();
        for s in 0..4u32 {
            let n = 200_000usize;
            let l = vec![b'A' + s as u8; n];
            let ref_bwt = l.clone();
            one_blks.push((records_of(&l), n, 0, ref_bwt));
        }
        synthetics.push(("guard_onebyte_4x200k", one_blks));
    }

    println!("=== Guard Panel (n={}) ===", repeats);
    for (gname, blks) in &synthetics {
        let mut ctrl =
            SelectiveOpenDecoder::new(SelectiveConfig::new(0, PROD_LIMIT, true, true, true));
        let mut cand = SelectiveOpenDecoder::new(SelectiveConfig::new(16, 32, true, true, true));
        let mut ctrl_ms = Vec::new();
        let mut cand_ms = Vec::new();
        let mut declined_cnt = 0usize;

        for (recs, n, p, ref_bwt) in blks {
            let bm = cand
                .invert_block_paid(recs, None, *n, *p, &mut out, k, true, false)
                .expect("guard cand exact");
            assert_eq!(&out, ref_bwt, "guard exact mismatch {}", gname);
            if bm.declined {
                declined_cnt += 1;
            }
            ctrl.invert_block_paid(recs, None, *n, *p, &mut out, k, true, false)
                .expect("guard ctrl exact");
            assert_eq!(&out, ref_bwt);
        }

        for rep in 0..repeats {
            for turn in 0..2 {
                let run_cand = (rep + turn) % 2 == 1;
                let c0 = thread_cpu_ns();
                for (recs, n, p, _) in blks {
                    if run_cand {
                        let _ =
                            cand.invert_block_paid(recs, None, *n, *p, &mut out, k, true, false);
                    } else {
                        let _ =
                            ctrl.invert_block_paid(recs, None, *n, *p, &mut out, k, true, false);
                    }
                    black_box(out.len());
                }
                let ms = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
                if run_cand {
                    cand_ms.push(ms);
                } else {
                    ctrl_ms.push(ms);
                }
            }
        }
        let cm = median(&mut ctrl_ms);
        let xm = median(&mut cand_ms);
        println!(
            "GUARD {:<22} EXACT {}/{} declined={}/{} ctrl={:.2}ms cand={:.2}ms ratio={:.4}x",
            gname,
            blks.len(),
            blks.len(),
            declined_cnt,
            blks.len(),
            cm,
            xm,
            if cm > 0.0 { xm / cm } else { 1.0 }
        );
    }

    for tpath in text_paths {
        let blks = load_bz2(tpath, true);
        let mut ctrl_open = OpenCells::default();
        let mut cand = SelectiveOpenDecoder::new(SelectiveConfig::new(16, 32, true, true, true));
        let mut declined_cnt = 0usize;
        for blk in &blks {
            let bm = cand
                .invert_block_paid(
                    &blk.records,
                    Some(&blk.runs),
                    blk.n,
                    blk.orig_ptr,
                    &mut out,
                    k,
                    false,
                    false,
                )
                .expect("text cand");
            assert_eq!(out, blk.ref_bwt, "text exact mismatch {}", tpath);
            let _ = SelectiveOpenDecoder::finish_rle_crc(
                &out,
                blk.expected_crc,
                k,
                &mut decoded,
                false,
            )
            .expect("text CRC");
            if bm.declined {
                declined_cnt += 1;
            }
        }
        let mut ctrl_ms = Vec::new();
        let mut cand_ms = Vec::new();
        for rep in 0..repeats {
            for turn in 0..2 {
                let run_cand = (rep + turn) % 2 == 1;
                let c0 = thread_cpu_ns();
                for blk in &blks {
                    if run_cand {
                        let _ = cand.invert_block_paid(
                            &blk.records,
                            Some(&blk.runs),
                            blk.n,
                            blk.orig_ptr,
                            &mut out,
                            k,
                            false,
                            false,
                        );
                    } else {
                        ctrl_open.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                    }
                    let _ = SelectiveOpenDecoder::finish_rle_crc(
                        &out,
                        blk.expected_crc,
                        k,
                        &mut decoded,
                        false,
                    );
                }
                let ms = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
                if run_cand {
                    cand_ms.push(ms);
                } else {
                    ctrl_ms.push(ms);
                }
            }
        }
        let cm = median(&mut ctrl_ms);
        let xm = median(&mut cand_ms);
        println!(
            "TEXT  {:<22} EXACT {}/{} declined={}/{} ctrl={:.2}ms cand={:.2}ms ratio={:.4}x",
            tpath,
            blks.len(),
            blks.len(),
            declined_cnt,
            blks.len(),
            cm,
            xm,
            if cm > 0.0 { xm / cm } else { 1.0 }
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: selective-open-contraction <exact|census|prebuilt|paid|guards> ...");
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let mut split = "train".to_string();
    let mut repeats = 7usize;
    let mut evict = false;
    let mut raw_tsv: Option<String> = None;
    let mut text_paths: Vec<String> = Vec::new();

    let mut i = 2usize;
    let mut positional: Vec<String> = Vec::new();
    while i < args.len() {
        match args[i].as_str() {
            "--split" => {
                i += 1;
                split = args[i].clone();
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse().expect("repeats");
            }
            "--evict" => {
                evict = true;
            }
            "--raw-tsv" => {
                i += 1;
                raw_tsv = Some(args[i].clone());
            }
            "--text-bz2" => {
                i += 1;
                text_paths.push(args[i].clone());
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    match cmd {
        "exact" => cmd_exact(&positional[0]),
        "census" => cmd_census(&positional[0], &split),
        "prebuilt" => cmd_prebuilt(&positional[0], &split, repeats, evict, raw_tsv.as_deref()),
        "paid" => cmd_paid(&positional[0], &split, repeats, evict, raw_tsv.as_deref()),
        "guards" => cmd_guards(&text_paths, repeats),
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
