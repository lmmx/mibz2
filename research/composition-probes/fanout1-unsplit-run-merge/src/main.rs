//! CLI for `decoder-composition--fanout1-unsplit-run-merge`.
//!
//! Usage:
//!   fanout1-unsplit-run-merge exact <CORPUS.bz2>
//!   fanout1-unsplit-run-merge census <CORPUS.bz2> [--open-only] [--max-blocks N]
//!   fanout1-unsplit-run-merge bench <CORPUS.bz2> [--open-only] [--max-blocks N] [--repeats N] [--fresh]

#![forbid(unsafe_code)]

use fanout1_unsplit_run_merge::engine::{BlockMetrics, LinkLayout, OpenMergeEngine};
use fanout1_unsplit_run_merge::premerge::{MergeMode, PROD_LIMIT};
use fanout1_unsplit_run_merge::{records_of, thread_cpu_ns};
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{crc, mtf, rle, Kernels};
use std::hint::black_box;

struct LoadedBlock {
    records: Vec<u16>,
    runs: Runs,
    n: usize,
    orig_ptr: u32,
    expected_crc: u32,
    admitted_open: bool,
    ref_decoded_len: usize,
    ref_bwt: Vec<u8>,
}

fn load_bz2(path: &str, open_only: bool, max_blocks: usize, keep_ref: bool) -> Vec<LoadedBlock> {
    let data = std::fs::read(path).expect("read bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut open_probe = OpenCells::default();
    let mut seg_probe = Segmented::default();
    let mut out_bwt = Vec::new();
    let mut decoded = Vec::new();
    let mut blocks = Vec::new();

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let takes = runs::takes_runs(&b);
        let mut r = Runs::default();
        let n = if takes {
            runs::front(&b, &mut r, k).expect("runs::front")
        } else {
            mtf::mtf(&b, &mut ll, &mut counts, k).expect("mtf");
            ll.len()
        };
        mtf::mtf(&b, &mut ll, &mut counts, k).expect("mtf for records");
        let records = records_of(&ll);
        let p = b.orig_ptr;
        let admitted_open = n >= 90_000 && records.len() * 100 < n * 21 && takes;

        if open_only && !admitted_open {
            syms = b.syms;
            continue;
        }
        if n < 90_000 {
            syms = b.syms;
            continue;
        }

        if admitted_open {
            open_probe.invert_runs(&r, n, p, &mut out_bwt, k);
        } else if takes {
            seg_probe.invert_runs(&r, n, p, &mut out_bwt, k);
        } else {
            seg_probe.invert(&ll, &counts, p, &mut out_bwt);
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
            ref_decoded_len: decoded.len(),
            ref_bwt: if keep_ref { out_bwt.clone() } else { Vec::new() },
        });
        syms = b.syms;
        if max_blocks > 0 && blocks.len() >= max_blocks {
            break;
        }
    }
    blocks
}

fn arms_for_corpus(is_wikidata: bool) -> Vec<(String, MergeMode, LinkLayout)> {
    let mut arms = vec![
        (
            "M0_base_L16_p32".to_string(),
            MergeMode::Baseline { limit: PROD_LIMIT },
            LinkLayout::Packed32,
        ),
        (
            "M1a_f1_w1_r1_p32".to_string(),
            MergeMode::Fanout1 {
                limit: PROD_LIMIT,
                min_w: 1,
                rounds: 1,
                max_strips: 0,
            },
            LinkLayout::Packed32,
        ),
        (
            "M1b_f1_w1_r1_u16".to_string(),
            MergeMode::Fanout1 {
                limit: PROD_LIMIT,
                min_w: 1,
                rounds: 1,
                max_strips: 0,
            },
            LinkLayout::Split16,
        ),
        (
            "M1c_f1_w2_r1_u16".to_string(),
            MergeMode::Fanout1 {
                limit: PROD_LIMIT,
                min_w: 2,
                rounds: 1,
                max_strips: 0,
            },
            LinkLayout::Split16,
        ),
        (
            "M1d_f1_w4_r1_p32".to_string(),
            MergeMode::Fanout1 {
                limit: PROD_LIMIT,
                min_w: 4,
                rounds: 1,
                max_strips: 0,
            },
            LinkLayout::Packed32,
        ),
        (
            "M2a_w11_w2_p32".to_string(),
            MergeMode::Weld1to1 {
                limit: PROD_LIMIT,
                min_w: 2,
            },
            LinkLayout::Packed32,
        ),
        (
            "M2b_w11_w2_u16".to_string(),
            MergeMode::Weld1to1 {
                limit: PROD_LIMIT,
                min_w: 2,
            },
            LinkLayout::Split16,
        ),
        (
            "M2c_w11_w1_u16".to_string(),
            MergeMode::Weld1to1 {
                limit: PROD_LIMIT,
                min_w: 1,
            },
            LinkLayout::Split16,
        ),
        (
            "M3a_comb_w2_f2_u16".to_string(),
            MergeMode::Combined {
                limit: PROD_LIMIT,
                weld_min_w: 2,
                fanout_min_w: 2,
                max_strips: 0,
            },
            LinkLayout::Split16,
        ),
        (
            "M3b_comb_w2_f4_u16".to_string(),
            MergeMode::Combined {
                limit: PROD_LIMIT,
                weld_min_w: 2,
                fanout_min_w: 4,
                max_strips: 0,
            },
            LinkLayout::Split16,
        ),
    ];
    if !is_wikidata {
        arms.push((
            "M4a_unsplit_w2_u16".to_string(),
            MergeMode::UnsplitDense {
                limit: PROD_LIMIT,
                min_w: 2,
                max_strips: 20_000,
            },
            LinkLayout::Split16,
        ));
        arms.push((
            "M4b_unsplit_w3_u16".to_string(),
            MergeMode::UnsplitDense {
                limit: PROD_LIMIT,
                min_w: 3,
                max_strips: 20_000,
            },
            LinkLayout::Split16,
        ));
    }
    arms
}

fn cmd_exact(path: &str, open_only: bool, max_blocks: usize) {
    let blocks = load_bz2(path, open_only, max_blocks, true);
    let is_wiki = path.contains("wikidata");
    let arms = arms_for_corpus(is_wiki);
    let k = Kernels::detect();
    let mut eng = OpenMergeEngine::default();
    let mut out_bwt = Vec::new();
    let mut decoded = Vec::new();

    for (name, mode, layout) in &arms {
        for (bi, blk) in blocks.iter().enumerate() {
            eng.decode_block(&blk.records, blk.n, blk.orig_ptr, *mode, *layout, &mut out_bwt, false);
            assert_eq!(
                out_bwt, blk.ref_bwt,
                "BWT mismatch arm={name} block={bi} n={} p={}",
                blk.n, blk.orig_ptr
            );
            decoded.clear();
            rle::unrle(&out_bwt, &mut decoded, k).expect("unrle");
            let c = crc::crc32(&decoded, k);
            assert_eq!(c, blk.expected_crc, "CRC mismatch arm={name} block={bi}");
            assert_eq!(decoded.len(), blk.ref_decoded_len);
        }
        println!("EXACT_OK\t{name}\tblocks={}", blocks.len());
    }
}

fn cmd_census(path: &str, open_only: bool, max_blocks: usize) {
    let blocks = load_bz2(path, open_only, max_blocks, false);
    let is_wiki = path.contains("wikidata");
    let arms = arms_for_corpus(is_wiki);
    let mut eng = OpenMergeEngine::default();
    let mut out_bwt = Vec::new();

    println!(
        "arm\tblocks\tmean_m\tm_pct_n\tpct_m_lt_64k\tmean_ns\tmean_nodes\tmean_steps\tmean_bands\tmean_words\twide_node_blks\tmean_next16_KiB\tmean_edges_KiB\tmean_dict_KiB\tmean_hot_KiB\tmean_arena_KiB\tfits_l2_256k_pct"
    );

    for (name, mode, layout) in &arms {
        let mut ms: Vec<BlockMetrics> = Vec::with_capacity(blocks.len());
        for blk in &blocks {
            let m = eng.decode_block(
                &blk.records,
                blk.n,
                blk.orig_ptr,
                *mode,
                *layout,
                &mut out_bwt,
                false,
            );
            ms.push(m);
        }
        let nb = ms.len() as f64;
        let mean_m = ms.iter().map(|x| x.m as f64).sum::<f64>() / nb;
        let mean_n = ms.iter().map(|x| x.n as f64).sum::<f64>() / nb;
        let pct_lt_64k = 100.0 * ms.iter().filter(|x| x.m <= 65_536).count() as f64 / nb;
        let mean_ns = ms.iter().map(|x| x.ns as f64).sum::<f64>() / nb;
        let mean_nodes = ms.iter().map(|x| x.open_nodes as f64).sum::<f64>() / nb;
        let mean_steps = ms.iter().map(|x| x.steps as f64).sum::<f64>() / nb;
        let mean_bands = ms.iter().map(|x| x.bands as f64).sum::<f64>() / nb;
        let mean_words = ms.iter().map(|x| x.words as f64).sum::<f64>() / nb;
        let wide_blks = ms.iter().filter(|x| x.used_wide_nodes).count();
        let mean_next16 = ms.iter().map(|x| x.next16_bytes as f64).sum::<f64>() / nb / 1024.0;
        let mean_edges = ms.iter().map(|x| x.edges_bytes as f64).sum::<f64>() / nb / 1024.0;
        let mean_dict = ms.iter().map(|x| x.dict_bytes as f64).sum::<f64>() / nb / 1024.0;
        let mean_hot = ms.iter().map(|x| x.hot_walk_bytes as f64).sum::<f64>() / nb / 1024.0;
        let mean_arena = ms.iter().map(|x| x.arena_peak_bytes as f64).sum::<f64>() / nb / 1024.0;
        let fits_l2 = 100.0 * ms.iter().filter(|x| x.hot_walk_bytes <= 256 * 1024).count() as f64 / nb;

        println!(
            "{name}\t{}\t{mean_m:.0}\t{:.2}%\t{pct_lt_64k:.1}%\t{mean_ns:.0}\t{mean_nodes:.0}\t{mean_steps:.0}\t{mean_bands:.0}\t{mean_words:.0}\t{wide_blks}\t{mean_next16:.1}\t{mean_edges:.1}\t{mean_dict:.1}\t{mean_hot:.1}\t{mean_arena:.1}\t{fits_l2:.1}%",
            ms.len(),
            100.0 * mean_m / mean_n
        );
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn cmd_bench(path: &str, open_only: bool, max_blocks: usize, repeats: usize, fresh: bool) {
    let blocks = load_bz2(path, open_only, max_blocks, false);
    let is_wiki = path.contains("wikidata");
    let arms = arms_for_corpus(is_wiki);
    let k = Kernels::detect();
    let total_bytes: usize = blocks.iter().map(|b| b.n).sum();
    eprintln!(
        "Loaded {} blocks ({:.2} MB) from {} (fresh={fresh}, repeats={repeats})",
        blocks.len(),
        total_bytes as f64 / 1e6,
        path
    );

    // Measure shipped mibz2 baseline (OpenCells on open-admitted, Segmented on non-open)
    let mut ship_open_ms = Vec::with_capacity(repeats);
    let mut ship_seg_ms = Vec::with_capacity(repeats);
    let mut arm_total_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
    let mut arm_pre_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
    let mut arm_elim_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
    let mut arm_wire_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
    let mut arm_walk_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
    let mut arm_rle_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];

    let mut open_ship = OpenCells::default();
    let mut seg_ship = Segmented::default();
    let mut eng = OpenMergeEngine::default();
    let mut out_bwt = Vec::new();
    let mut decoded = Vec::new();

    for rep in 0..repeats {
        // Alternate order on odd repeats to cancel drift
        let ship_first = rep % 2 == 0;
        let run_ship = |open_ship: &mut OpenCells,
                        seg_ship: &mut Segmented,
                        out_bwt: &mut Vec<u8>,
                        decoded: &mut Vec<u8>|
         -> (f64, f64) {
            // Shipped default route (OpenCells for admitted, Segmented otherwise)
            let t0 = thread_cpu_ns();
            let mut crc_xor = 0u32;
            for blk in &blocks {
                if fresh {
                    *out_bwt = Vec::new();
                    *decoded = Vec::new();
                }
                if blk.admitted_open {
                    open_ship.invert_runs(&blk.runs, blk.n, blk.orig_ptr, out_bwt, k);
                } else {
                    seg_ship.invert_runs(&blk.runs, blk.n, blk.orig_ptr, out_bwt, k);
                }
                decoded.clear();
                rle::unrle(out_bwt, decoded, k).unwrap();
                let c = crc::crc32(decoded, k);
                assert_eq!(c, blk.expected_crc);
                crc_xor ^= c;
            }
            black_box(crc_xor);
            let t1 = thread_cpu_ns();

            // Shipped Segmented on all blocks (for non-Wikidata / reference)
            let t2 = thread_cpu_ns();
            let mut crc_xor2 = 0u32;
            for blk in &blocks {
                if fresh {
                    *out_bwt = Vec::new();
                    *decoded = Vec::new();
                }
                seg_ship.invert_runs(&blk.runs, blk.n, blk.orig_ptr, out_bwt, k);
                decoded.clear();
                rle::unrle(out_bwt, decoded, k).unwrap();
                let c = crc::crc32(decoded, k);
                assert_eq!(c, blk.expected_crc);
                crc_xor2 ^= c;
            }
            black_box(crc_xor2);
            let t3 = thread_cpu_ns();
            ((t1 - t0) as f64 / 1e6, (t3 - t2) as f64 / 1e6)
        };

        if ship_first {
            let (s_def, s_seg) = run_ship(&mut open_ship, &mut seg_ship, &mut out_bwt, &mut decoded);
            ship_open_ms.push(s_def);
            ship_seg_ms.push(s_seg);
        }

        for (ai, (_name, mode, layout)) in arms.iter().enumerate() {
            let mut pre_ns = 0u64;
            let mut elim_ns = 0u64;
            let mut wire_ns = 0u64;
            let mut walk_ns = 0u64;
            let mut rle_ns = 0u64;
            let t_start = thread_cpu_ns();
            let mut crc_xor = 0u32;
            for blk in &blocks {
                if fresh {
                    eng = OpenMergeEngine::default();
                    out_bwt = Vec::new();
                    decoded = Vec::new();
                }
                let bm = eng.decode_block(
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    *mode,
                    *layout,
                    &mut out_bwt,
                    true,
                );
                let tr0 = thread_cpu_ns();
                decoded.clear();
                rle::unrle(&out_bwt, &mut decoded, k).unwrap();
                let c = crc::crc32(&decoded, k);
                assert_eq!(c, blk.expected_crc);
                crc_xor ^= c;
                let tr1 = thread_cpu_ns();
                pre_ns += bm.premerge_ns;
                elim_ns += bm.elim_ns;
                wire_ns += bm.wire_ns;
                walk_ns += bm.walk_ns;
                rle_ns += tr1.saturating_sub(tr0);
            }
            black_box(crc_xor);
            let t_end = thread_cpu_ns();
            arm_total_ms[ai].push((t_end - t_start) as f64 / 1e6);
            arm_pre_ms[ai].push(pre_ns as f64 / 1e6);
            arm_elim_ms[ai].push(elim_ns as f64 / 1e6);
            arm_wire_ms[ai].push(wire_ns as f64 / 1e6);
            arm_walk_ms[ai].push(walk_ns as f64 / 1e6);
            arm_rle_ms[ai].push(rle_ns as f64 / 1e6);
        }

        if !ship_first {
            let (s_def, s_seg) = run_ship(&mut open_ship, &mut seg_ship, &mut out_bwt, &mut decoded);
            ship_open_ms.push(s_def);
            ship_seg_ms.push(s_seg);
        }
    }

    let med_ship_def = median(ship_open_ms);
    let med_ship_seg = median(ship_seg_ms);
    let med_m0 = median(arm_total_ms[0].clone());

    println!(
        "arm\tmed_total_ms\tns_per_B\tvs_ship_def\tvs_ship_seg\tvs_M0\tpre_ms\telim_ms\twire_ms\twalk_ms\trle_crc_ms"
    );
    println!(
        "SHIP_DEFAULT\t{med_ship_def:.2}\t{:.3}\t1.000\t{:.3}\t{:.3}\t-\t-\t-\t-\t-",
        med_ship_def * 1e6 / total_bytes as f64,
        med_ship_def / med_ship_seg,
        med_ship_def / med_m0
    );
    println!(
        "SHIP_SEGMENTED\t{med_ship_seg:.2}\t{:.3}\t{:.3}\t1.000\t{:.3}\t-\t-\t-\t-\t-",
        med_ship_seg * 1e6 / total_bytes as f64,
        med_ship_seg / med_ship_def,
        med_ship_seg / med_m0
    );
    for (ai, (name, _, _)) in arms.iter().enumerate() {
        let tot = median(arm_total_ms[ai].clone());
        let pre = median(arm_pre_ms[ai].clone());
        let elm = median(arm_elim_ms[ai].clone());
        let wir = median(arm_wire_ms[ai].clone());
        let wlk = median(arm_walk_ms[ai].clone());
        let rlc = median(arm_rle_ms[ai].clone());
        println!(
            "{name}\t{tot:.2}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{pre:.2}\t{elm:.2}\t{wir:.2}\t{wlk:.2}\t{rlc:.2}",
            tot * 1e6 / total_bytes as f64,
            tot / med_ship_def,
            tot / med_ship_seg,
            tot / med_m0
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <exact|census|bench> <CORPUS.bz2> [--open-only] [--max-blocks N] [--repeats N] [--fresh]", args[0]);
        std::process::exit(1);
    }
    let cmd = &args[1];
    let path = &args[2];
    let mut open_only = false;
    let mut max_blocks = 0usize;
    let mut repeats = 5usize;
    let mut fresh = false;
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--open-only" => open_only = true,
            "--fresh" => fresh = true,
            "--max-blocks" => {
                i += 1;
                max_blocks = args[i].parse().unwrap();
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse().unwrap();
            }
            other => {
                eprintln!("Unknown flag: {other}");
                std::process::exit(1);
            }
        }
        i += 1;
    }
    match cmd.as_str() {
        "exact" => cmd_exact(path, open_only, max_blocks),
        "census" => cmd_census(path, open_only, max_blocks),
        "bench" => cmd_bench(path, open_only, max_blocks, repeats, fresh),
        _ => {
            eprintln!("Unknown command: {cmd}");
            std::process::exit(1);
        }
    }
}
