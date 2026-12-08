//! Benchmark, census, verification, and Callgrind driver for
//! `decoder-composition--rle-certified-packed-direct-out`.
//!
//! All decoder library code is `#![forbid(unsafe_code)]`; `unsafe` here is confined strictly to
//! POSIX `clock_gettime(CLOCK_THREAD_CPUTIME_ID / CLOCK_PROCESS_CPUTIME_ID)` timing syscalls.

use std::fs;
use std::path::Path;
use std::time::Instant;

use mibz2::Kernels;
use rle_certified_packed_direct_out::open_core::{self, CycleWalkMode, OpenConfig, RleCertCensus};
use rle_certified_packed_direct_out::pipeline::{
    decode_seq, decode_seq_sink, prepare_open_blocks, BlockEngine,
};
use rle_certified_packed_direct_out::pool::{decode_overlapping_sink, decode_overlapping_vec};
use rle_certified_packed_direct_out::{find_arm, REGISTERED_ARMS, TRACK_A_ARMS};

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

#[inline]
fn thread_cpu_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned `Timespec` for `clock_gettime`.
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime(CLOCK_THREAD_CPUTIME_ID) failed");
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[inline]
fn process_cpu_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned `Timespec` for `clock_gettime`.
    let rc = unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime(CLOCK_PROCESS_CPUTIME_ID) failed");
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn thrash_llc(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    std::hint::black_box(acc);
}

fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

fn iqr_over_med(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n < 4 {
        return 0.0;
    }
    let q1 = s[n / 4];
    let q3 = s[(3 * n) / 4];
    let m = median(&s);
    if m > 0.0 {
        (q3 - q1) / m
    } else {
        0.0
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64], seed: u64) -> (f64, f64, f64, usize) {
    let n = cand.len().min(base.len());
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&ratios);
    let mut rng = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut boots = Vec::with_capacity(2000);
    let mut sample = vec![0.0; n];
    for _ in 0..2000 {
        for slot in &mut sample {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            *slot = ratios[(rng as usize) % n];
        }
        boots.push(median(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    let lo = boots[50];
    let hi = boots[1950];
    (med, lo, hi, wins)
}

fn corpus_label(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

fn cmd_census(paths: &[String]) {
    println!(
        "corpus\tblocks\tdict_nw\tdict_p1s2%\tdict_p2s1%\temit_words\temit_bytes\tp1s2_inl%\tp1s2_long%\tp1s2_clean_bytes%\tp1s2_1b_words%\tp1s2_dirty_multi%\tp2s1_clean_bytes%\tcert_us"
    );
    let cfg = OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W16, false);
    for p in paths {
        let data = fs::read(p).expect("read corpus");
        let mut blks = prepare_open_blocks(&data, cfg).expect("prepare packed blocks");
        let mut k = open_core::Kernel::default();
        let mut c = RleCertCensus::default();
        for b in &mut blks {
            k.census_prepared_block(b, &mut c);
        }
        let nw = c.dict_words_total.max(1) as f64;
        let ew = c.emit_words_total.max(1) as f64;
        let eb = c.emit_bytes_total.max(1) as f64;
        let clean_b = (c.p1s2_clean_inl_bytes + c.p1s2_clean_long_bytes) as f64;
        println!(
            "{}\t{}\t{}\t{:.2}\t{:.2}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.1}",
            corpus_label(p),
            c.blocks,
            c.dict_words_total,
            100.0 * c.dict_words_clean_p1s2 as f64 / nw,
            100.0 * c.dict_words_clean_p2s1 as f64 / nw,
            c.emit_words_total,
            c.emit_bytes_total,
            100.0 * c.p1s2_clean_inl_words as f64 / ew,
            100.0 * c.p1s2_clean_long_words as f64 / ew,
            100.0 * clean_b / eb,
            100.0 * c.p1s2_dirty_1b_words as f64 / ew,
            100.0 * c.p1s2_dirty_multi_words as f64 / ew,
            100.0 * c.p2s1_clean_bytes as f64 / eb,
            c.cert_ns as f64 / 1000.0,
        );
    }
}

fn cmd_verify(paths: &[String]) {
    let mut total_checks = 0usize;
    for p in paths {
        let data = fs::read(p).expect("read corpus");
        let expected = mibz2::decode(&data).expect("mibz2 decode");
        let label = corpus_label(p);
        for &(name, cfg) in REGISTERED_ARMS {
            let (got, _) = decode_seq(&data, BlockEngine::FusedStream(cfg))
                .unwrap_or_else(|e| panic!("verify seq {label} {name}: {e:?}"));
            assert_eq!(got, expected, "verify seq mismatch on {label} {name}");
            total_checks += 1;

            let (got_par, _) = decode_overlapping_vec(&data, 2, cfg)
                .unwrap_or_else(|e| panic!("verify overlap {label} {name}: {e:?}"));
            assert_eq!(
                got_par, expected,
                "verify overlap mismatch on {label} {name}"
            );
            total_checks += 1;
        }
        println!(
            "OK\t{label}\t{} bytes\t{} checks",
            expected.len(),
            REGISTERED_ARMS.len() * 2
        );
    }
    println!("VERIFY_PASS\ttotal_checks={total_checks}\tmismatches=0");
}

fn cmd_heap(paths: &[String]) {
    println!("corpus\tarm\tinline_kib\tlens_kib\ttape_arena_kib\tbwt_out_kib\ttotal_kib");
    for p in paths {
        let data = fs::read(p).expect("read corpus");
        let label = corpus_label(p);
        for &(name, cfg) in REGISTERED_ARMS {
            let (_, stats) = decode_seq(&data, BlockEngine::FusedStream(cfg)).expect("decode");
            let h = stats.peak_heap;
            println!(
                "{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
                label,
                name,
                h.inline_bytes as f64 / 1024.0,
                h.lens_bytes as f64 / 1024.0,
                h.tape_arena_bytes as f64 / 1024.0,
                h.bwt_out_bytes as f64 / 1024.0,
                h.total() as f64 / 1024.0,
            );
        }
    }
}

fn cmd_track_a(path: &str, rounds: usize, cold64m: bool) {
    let data = fs::read(path).expect("read corpus");
    let label = corpus_label(path);
    let mut blks_unpacked =
        prepare_open_blocks(&data, OpenConfig::C1_V2B_W4).expect("prep unpacked");
    let mut blks_packed = prepare_open_blocks(
        &data,
        OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W16, false),
    )
    .expect("prep packed");
    let mut blks_cert = prepare_open_blocks(
        &data,
        OpenConfig::with_cycle_walk(CycleWalkMode::V2BRleCertDirectLitLeaf, false),
    )
    .expect("prep cert");

    let n_blks = blks_unpacked.len();
    assert_eq!(n_blks, blks_packed.len());
    assert_eq!(n_blks, blks_cert.len());
    let total_bwt_bytes: usize = blks_unpacked.iter().map(|b| b.n).sum();
    let kernels = Kernels::detect();
    let mut k = open_core::Kernel::default();
    let mut bwt_scratch = Vec::new();
    let mut out = Vec::new();
    let mut thrash = if cold64m {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let n_arms = TRACK_A_ARMS.len();
    let mut cpu_ms = vec![vec![0.0f64; rounds]; n_arms];
    let mut wall_ms = vec![vec![0.0f64; rounds]; n_arms];

    // Warmup + parity check
    for &(_, mode) in TRACK_A_ARMS {
        let blks = match mode {
            None => &mut blks_unpacked,
            Some(m) if !m.is_packed() => &mut blks_unpacked,
            Some(m) if !m.is_rle_certified() => &mut blks_packed,
            Some(_) => &mut blks_cert,
        };
        for blk in blks.iter_mut() {
            let c = k
                .run_prepared_ablation(blk, mode, &mut bwt_scratch, &mut out, kernels)
                .expect("warmup track A");
            assert_eq!(c, blk.stored_crc, "Track A CRC mismatch");
        }
    }

    for r in 0..rounds {
        for off in 0..n_arms {
            let ai = (r + off) % n_arms;
            let (_, mode) = TRACK_A_ARMS[ai];
            if cold64m {
                thrash_llc(&mut thrash);
            }
            let blks = match mode {
                None => &mut blks_unpacked,
                Some(m) if !m.is_packed() => &mut blks_unpacked,
                Some(m) if !m.is_rle_certified() => &mut blks_packed,
                Some(_) => &mut blks_cert,
            };
            let t0 = Instant::now();
            let c0 = thread_cpu_ns();
            let mut sum_bytes = 0usize;
            for blk in blks.iter_mut() {
                let c = k
                    .run_prepared_ablation(blk, mode, &mut bwt_scratch, &mut out, kernels)
                    .expect("track A");
                debug_assert_eq!(c, blk.stored_crc);
                sum_bytes += out.len();
            }
            let c_el = thread_cpu_ns() - c0;
            let w_el = t0.elapsed().as_nanos() as u64;
            std::hint::black_box(sum_bytes);
            cpu_ms[ai][r] = c_el as f64 / 1e6;
            wall_ms[ai][r] = w_el as f64 / 1e6;
        }
    }

    let c3_idx = TRACK_A_ARMS
        .iter()
        .position(|&(n, _)| n == "C3_v2_dual2inl")
        .unwrap();
    let c4_idx = TRACK_A_ARMS
        .iter()
        .position(|&(n, _)| n == "C4_p3_packed_slab")
        .unwrap();

    println!(
        "# TRACK_A corpus={label} blocks={n_blks} bwt_bytes={total_bwt_bytes} rounds={rounds} cold64m={cold64m}"
    );
    println!(
        "arm\tcpu_med_ms\tcpu_iqr\twall_med_ms\twall_iqr\tcpu_vs_C3\tcpu_vs_C3_ci\twins_C3\tcpu_vs_C4\tcpu_vs_C4_ci\twall_vs_C3"
    );
    for (ai, &(name, _)) in TRACK_A_ARMS.iter().enumerate() {
        let cm = median(&cpu_ms[ai]);
        let ciqr = iqr_over_med(&cpu_ms[ai]);
        let wm = median(&wall_ms[ai]);
        let wiqr = iqr_over_med(&wall_ms[ai]);
        let (r3, lo3, hi3, w3) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[c3_idx], 101 + ai as u64);
        let (r4, lo4, hi4, _) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[c4_idx], 201 + ai as u64);
        let (wr3, _, _, _) = bootstrap_ratio_ci(&wall_ms[ai], &wall_ms[c3_idx], 301 + ai as u64);
        println!(
            "{name}\t{cm:.3}\t{ciqr:.4}\t{wm:.3}\t{wiqr:.4}\t{r3:.4}\t[{lo3:.4},{hi3:.4}]\t{w3}/{rounds}\t{r4:.4}\t[{lo4:.4},{hi4:.4}]\t{wr3:.4}"
        );
    }
}

fn cmd_track_b(path: &str, rounds: usize, cold64m: bool) {
    let data = fs::read(path).expect("read corpus");
    let label = corpus_label(path);
    let expected = mibz2::decode(&data).expect("mibz2 decode");
    let out_bytes = expected.len();
    let mut thrash = if cold64m {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    // Arms: C0_ship + REGISTERED_ARMS
    let mut names: Vec<&str> = Vec::with_capacity(1 + REGISTERED_ARMS.len());
    names.push("C0_ship");
    for &(n, _) in REGISTERED_ARMS {
        names.push(n);
    }
    let n_arms = names.len();
    let mut cpu_ms = vec![vec![0.0f64; rounds]; n_arms];
    let mut wall_ms = vec![vec![0.0f64; rounds]; n_arms];
    let mut out_sink = Vec::with_capacity(out_bytes + 4096);

    // Warmup + exactness
    for (ai, &name) in names.iter().enumerate() {
        out_sink.clear();
        if ai == 0 {
            let dec = mibz2::decode(&data).expect("ship");
            assert_eq!(dec.len(), out_bytes);
        } else {
            let cfg = REGISTERED_ARMS[ai - 1].1;
            decode_seq_sink(&data, BlockEngine::FusedStream(cfg), |chunk| {
                out_sink.extend_from_slice(chunk);
            })
            .unwrap_or_else(|e| panic!("warmup {name}: {e:?}"));
            assert_eq!(out_sink, expected, "warmup mismatch on {name}");
        }
    }

    for r in 0..rounds {
        for off in 0..n_arms {
            let ai = (r + off) % n_arms;
            if cold64m {
                thrash_llc(&mut thrash);
            }
            out_sink.clear();
            let t0 = Instant::now();
            let c0 = thread_cpu_ns();
            if ai == 0 {
                let dec = mibz2::decode(&data).expect("ship");
                std::hint::black_box(dec.len());
            } else {
                let cfg = REGISTERED_ARMS[ai - 1].1;
                decode_seq_sink(&data, BlockEngine::FusedStream(cfg), |chunk| {
                    out_sink.extend_from_slice(chunk);
                })
                .expect("decode_seq_sink");
                debug_assert_eq!(out_sink.len(), out_bytes);
                std::hint::black_box(out_sink.len());
            }
            let c_el = thread_cpu_ns() - c0;
            let w_el = t0.elapsed().as_nanos() as u64;
            cpu_ms[ai][r] = c_el as f64 / 1e6;
            wall_ms[ai][r] = w_el as f64 / 1e6;
        }
    }

    let c3_idx = names.iter().position(|&n| n == "C3_v2_dual2inl").unwrap();
    let c4_idx = names
        .iter()
        .position(|&n| n == "C4_p3_packed_slab")
        .unwrap();
    let mb = out_bytes as f64 / 1e6;

    println!("# TRACK_B corpus={label} out_bytes={out_bytes} rounds={rounds} cold64m={cold64m}");
    println!(
        "arm\tcpu_med_ms\tcpu_mb_s\tcpu_iqr\twall_med_ms\twall_mb_s\twall_iqr\tcpu_vs_C3\tcpu_vs_C3_ci\twins_C3\tcpu_vs_C4\twall_vs_C3\twall_vs_C3_ci"
    );
    for (ai, &name) in names.iter().enumerate() {
        let cm = median(&cpu_ms[ai]);
        let ciqr = iqr_over_med(&cpu_ms[ai]);
        let wm = median(&wall_ms[ai]);
        let wiqr = iqr_over_med(&wall_ms[ai]);
        let (r3, lo3, hi3, w3) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[c3_idx], 401 + ai as u64);
        let (r4, _, _, _) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[c4_idx], 501 + ai as u64);
        let (wr3, wlo3, whi3, _) =
            bootstrap_ratio_ci(&wall_ms[ai], &wall_ms[c3_idx], 601 + ai as u64);
        println!(
            "{name}\t{cm:.3}\t{:.1}\t{ciqr:.4}\t{wm:.3}\t{:.1}\t{wiqr:.4}\t{r3:.4}\t[{lo3:.4},{hi3:.4}]\t{w3}/{rounds}\t{r4:.4}\t{wr3:.4}\t[{wlo3:.4},{whi3:.4}]",
            mb / (cm / 1e3),
            mb / (wm / 1e3),
        );
    }
}

fn cmd_track_c(path: &str, threads: usize, rounds: usize, cold64m: bool) {
    let data = fs::read(path).expect("read corpus");
    let label = corpus_label(path);
    let expected = mibz2::decode(&data).expect("mibz2 decode");
    let out_bytes = expected.len();
    let mut thrash = if cold64m {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let pool_arms: &[(&str, Option<OpenConfig>)] = &[
        ("C0_ship_par", None),
        (
            "C3_ov_v2_dual2inl",
            Some(find_arm("C3_v2_dual2inl").unwrap()),
        ),
        (
            "C4_ov_p3_packed",
            Some(find_arm("C4_p3_packed_slab").unwrap()),
        ),
        (
            "V3A_ov_p16_chunklong_s16",
            Some(find_arm("V3A_p16_chunklong_s16").unwrap()),
        ),
        (
            "V3B_ov_p32_chunklong_s16",
            Some(find_arm("V3B_p32_chunklong_s16").unwrap()),
        ),
        (
            "V3C_ov_p32_chunklong_s8",
            Some(find_arm("V3C_p32_chunklong_s8").unwrap()),
        ),
        (
            "V3D_ov_p32_dual2_s16",
            Some(find_arm("V3D_p32_dual2_s16").unwrap()),
        ),
    ];

    let n_arms = pool_arms.len();
    let mut cpu_ms = vec![vec![0.0f64; rounds]; n_arms];
    let mut wall_ms = vec![vec![0.0f64; rounds]; n_arms];
    let mut out_sink = Vec::with_capacity(out_bytes + 4096);

    for &(name, opt_cfg) in pool_arms {
        out_sink.clear();
        match opt_cfg {
            None => {
                let dec = mibz2::decode_parallel(&data, threads).expect("ship par");
                assert_eq!(dec, expected, "ship par mismatch");
            }
            Some(cfg) => {
                decode_overlapping_sink(&data, threads, BlockEngine::FusedStream(cfg), |chunk| {
                    out_sink.extend_from_slice(chunk);
                })
                .unwrap_or_else(|e| panic!("warmup {name}: {e:?}"));
                assert_eq!(out_sink, expected, "overlap warmup mismatch on {name}");
            }
        }
    }

    for r in 0..rounds {
        for off in 0..n_arms {
            let ai = (r + off) % n_arms;
            let (_, opt_cfg) = pool_arms[ai];
            if cold64m {
                thrash_llc(&mut thrash);
            }
            out_sink.clear();
            let t0 = Instant::now();
            let c0 = process_cpu_ns();
            match opt_cfg {
                None => {
                    let dec = mibz2::decode_parallel(&data, threads).expect("ship par");
                    std::hint::black_box(dec.len());
                }
                Some(cfg) => {
                    decode_overlapping_sink(
                        &data,
                        threads,
                        BlockEngine::FusedStream(cfg),
                        |chunk| {
                            out_sink.extend_from_slice(chunk);
                        },
                    )
                    .expect("overlap");
                    debug_assert_eq!(out_sink.len(), out_bytes);
                    std::hint::black_box(out_sink.len());
                }
            }
            let c_el = process_cpu_ns() - c0;
            let w_el = t0.elapsed().as_nanos() as u64;
            cpu_ms[ai][r] = c_el as f64 / 1e6;
            wall_ms[ai][r] = w_el as f64 / 1e6;
        }
    }

    let c3_idx = 1;
    let mb = out_bytes as f64 / 1e6;
    println!(
        "# TRACK_C corpus={label} threads={threads} out_bytes={out_bytes} rounds={rounds} cold64m={cold64m}"
    );
    println!(
        "arm\tcpu_med_ms\tcpu_iqr\twall_med_ms\twall_mb_s\twall_iqr\tcpu_vs_C3\tcpu_vs_C3_ci\twins_cpu\twall_vs_C3\twall_vs_C3_ci"
    );
    for (ai, &(name, _)) in pool_arms.iter().enumerate() {
        let cm = median(&cpu_ms[ai]);
        let ciqr = iqr_over_med(&cpu_ms[ai]);
        let wm = median(&wall_ms[ai]);
        let wiqr = iqr_over_med(&wall_ms[ai]);
        let (rc, loc, hic, wc) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[c3_idx], 701 + ai as u64);
        let (rw, low, hiw, _) = bootstrap_ratio_ci(&wall_ms[ai], &wall_ms[c3_idx], 801 + ai as u64);
        println!(
            "{name}\t{cm:.3}\t{ciqr:.4}\t{wm:.3}\t{:.1}\t{wiqr:.4}\t{rc:.4}\t[{loc:.4},{hic:.4}]\t{wc}/{rounds}\t{rw:.4}\t[{low:.4},{hiw:.4}]",
            mb / (wm / 1e3),
        );
    }
}

fn cmd_callgrind_arm(arm: &str, path: &str) {
    let data = fs::read(path).expect("read corpus");
    let cfg = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    decode_seq_sink(&data, BlockEngine::FusedStream(cfg), |chunk| {
        out.extend_from_slice(chunk);
    })
    .expect("callgrind decode");
    println!("CG_OK\t{arm}\t{}\t{}", corpus_label(path), out.len());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: rle-certified-packed-direct-out [--census|--verify|--heap|--track-a|--track-b|--track-c|--callgrind-arm]");
        std::process::exit(2);
    }
    match args[0].as_str() {
        "--census" => cmd_census(&args[1..]),
        "--verify" => cmd_verify(&args[1..]),
        "--heap" => cmd_heap(&args[1..]),
        "--track-a" => {
            let mut rounds = 11usize;
            let mut cold64m = false;
            let mut path = String::new();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cold64m" => {
                        cold64m = true;
                        i += 1;
                    }
                    other => {
                        path = other.to_string();
                        i += 1;
                    }
                }
            }
            cmd_track_a(&path, rounds, cold64m);
        }
        "--track-b" => {
            let mut rounds = 11usize;
            let mut cold64m = false;
            let mut path = String::new();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cold64m" => {
                        cold64m = true;
                        i += 1;
                    }
                    other => {
                        path = other.to_string();
                        i += 1;
                    }
                }
            }
            cmd_track_b(&path, rounds, cold64m);
        }
        "--track-c" => {
            let mut rounds = 9usize;
            let mut threads = 2usize;
            let mut cold64m = false;
            let mut path = String::new();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--threads" => {
                        threads = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cold64m" => {
                        cold64m = true;
                        i += 1;
                    }
                    other => {
                        path = other.to_string();
                        i += 1;
                    }
                }
            }
            cmd_track_c(&path, threads, rounds, cold64m);
        }
        "--callgrind-arm" => cmd_callgrind_arm(&args[1], &args[2]),
        other => {
            eprintln!("Unknown command: {other}");
            std::process::exit(2);
        }
    }
}
