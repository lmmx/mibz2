//! Benchmark, Track A/B ablation, census, M4 scanner-worker coupling, verification,
//! and Callgrind driver for `decoder-composition--direct-mtf-rolling-slab-open`.

use direct_mtf_rolling_slab_open::open_core::Kernel;
use direct_mtf_rolling_slab_open::pipeline::{
    decode_parallel_sink, decode_pipelined_chunked_sink, decode_seq_sink, prepare_open_blocks,
    BlockEngine, MagicFinder, DEFAULT_CHUNK0_BYTES, DEFAULT_CHUNK_BYTES,
};
use direct_mtf_rolling_slab_open::{find_arm, REGISTERED_ARMS, TRACK_A_ARMS};
use fused_scan_mtf::corpora::{build_corpora, sha256_hex};
use mibz2::{BzReader, Kernels};
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

struct NamedCorpus {
    name: String,
    bz2: Arc<[u8]>,
    raw_len: usize,
    raw_sha256: String,
    #[allow(dead_code)]
    bz2_sha256: String,
    is_primary: bool,
}

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot.
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(target_os = "linux")]
fn process_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot.
    let rc = unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
    0
}

#[cfg(not(target_os = "linux"))]
fn process_cpu_ns() -> u64 {
    0
}

fn read_vmhwm_kib() -> u64 {
    let Ok(text) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(num) = rest.split_whitespace().next() {
                return num.parse().unwrap_or(0);
            }
        }
    }
    0
}

fn evict_l3(buf: &mut [u8], round: usize) {
    let mut acc = round as u64;
    let add = ((round & 0xff) as u8).wrapping_add(1);
    for i in (0..buf.len()).step_by(64) {
        buf[i] = buf[i].wrapping_add(add);
        acc = acc.wrapping_add(buf[i] as u64);
    }
    black_box(acc);
}

fn load_all_corpora(extra_dir: Option<&str>) -> Vec<NamedCorpus> {
    let mut out = Vec::new();
    for c in build_corpora() {
        let is_primary = matches!(c.name, "keyed_r08" | "keyed_r13");
        out.push(NamedCorpus {
            name: c.name.to_string(),
            bz2: Arc::from(c.bz2.into_boxed_slice()),
            raw_len: c.raw.len(),
            raw_sha256: c.raw_sha256,
            bz2_sha256: c.bz2_sha256,
            is_primary,
        });
    }
    if let Some(dir) = extra_dir {
        for (fname, cname, is_primary) in [
            ("open_low_rn.bz2", "open_low_rn", true),
            ("open_mid_rn.bz2", "open_mid_rn", true),
            ("open_low_rn_runts.bz2", "open_low_rn_runts", false),
            ("wikidata.bz2", "wikidata", true),
        ] {
            let p = Path::new(dir).join(fname);
            if p.exists() {
                let bz2 = fs::read(&p).expect("read extra bz2");
                let raw = mibz2::decode(&bz2).expect("decode extra bz2");
                let bz2_sha = sha256_hex(&bz2);
                let raw_sha = sha256_hex(&raw);
                out.push(NamedCorpus {
                    name: cname.to_string(),
                    bz2: Arc::from(bz2.into_boxed_slice()),
                    raw_len: raw.len(),
                    raw_sha256: raw_sha,
                    bz2_sha256: bz2_sha,
                    is_primary,
                });
            }
        }
    }
    out
}

fn decode_bzreader_sink(bz2: &Arc<[u8]>, threads: usize, scratch: &mut [u8]) -> usize {
    let cur = std::io::Cursor::new(Arc::clone(bz2));
    let mut rdr = if threads <= 1 {
        BzReader::new(cur)
    } else {
        BzReader::parallel(cur, threads)
    };
    let mut total = 0usize;
    loop {
        let n = rdr.read(scratch).expect("BzReader read");
        if n == 0 {
            break;
        }
        total += n;
        black_box(&scratch[..n]);
    }
    total
}

fn median(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn iqr_over_med(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n < 4 {
        return 0.0;
    }
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    let med = median(&v);
    if med == 0.0 {
        0.0
    } else {
        (q3 - q1) / med
    }
}

/// 95% distribution-free order-statistic CI for paired ratio medians (`n = 11`: indices `[1, 9]`).
fn paired_ratio_summary(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let mut ratios: Vec<f64> = cand.iter().zip(base.iter()).map(|(c, b)| c / b).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    ratios.sort_by(|a, b| a.total_cmp(b));
    let med = median(&ratios);
    let n = ratios.len();
    let (lo, hi) = if n >= 11 {
        (ratios[1], ratios[n - 2])
    } else if n >= 5 {
        (ratios[0], ratios[n - 1])
    } else {
        (med, med)
    };
    (med, lo, hi, wins)
}

#[inline(never)]
fn callgrind_decode_region(bz2: &[u8], arm_name: &str) -> (usize, u64) {
    let cfg = find_arm(arm_name).unwrap_or_else(|| panic!("unknown arm {arm_name}"));
    let mut total = 0usize;
    let mut checksum = 0u64;
    let _ = decode_seq_sink(bz2, BlockEngine::FusedStream(cfg), false, |chunk| {
        total += chunk.len();
        if let Some(&b) = chunk.first() {
            checksum = checksum.wrapping_add(u64::from(b));
        }
        black_box(chunk);
    })
    .expect("callgrind decode failed");
    (total, checksum)
}

fn cmd_verify(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    let mut checks = 0usize;
    for c in &corpora {
        for &(arm, cfg) in REGISTERED_ARMS {
            let mut out = Vec::with_capacity(c.raw_len);
            let _ = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), false, |chunk| {
                out.extend_from_slice(chunk);
            })
            .unwrap_or_else(|e| panic!("{}/{arm} seq failed: {e:?}", c.name));
            assert_eq!(out.len(), c.raw_len, "{}/{arm} len mismatch", c.name);
            assert_eq!(
                sha256_hex(&out),
                c.raw_sha256,
                "{}/{arm} sha mismatch",
                c.name
            );
            checks += 1;

            if cfg.direct_mtf {
                let mut out_sc = Vec::with_capacity(c.raw_len);
                let _ = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), true, |chunk| {
                    out_sc.extend_from_slice(chunk);
                })
                .unwrap_or_else(|e| panic!("{}/{arm} scalar failed: {e:?}", c.name));
                assert_eq!(
                    sha256_hex(&out_sc),
                    c.raw_sha256,
                    "{}/{arm} scalar sha mismatch",
                    c.name
                );
                checks += 1;
            }
        }
        // Also verify M4 chunked pipelined pool (t=1 and t=2) on T4 and T5.
        for arm in ["T4_full_zcp_s64_k8", "T5_full_rd_s64_k8"] {
            let cfg = find_arm(arm).unwrap();
            for t in [1usize, 2usize] {
                let mut out = Vec::with_capacity(c.raw_len);
                let _ = decode_pipelined_chunked_sink(
                    &c.bz2,
                    t,
                    BlockEngine::FusedStream(cfg),
                    MagicFinder::SafeF4,
                    DEFAULT_CHUNK0_BYTES,
                    DEFAULT_CHUNK_BYTES,
                    |chunk| out.extend_from_slice(chunk),
                )
                .unwrap_or_else(|e| panic!("{}/{arm} pipe t={t} failed: {e:?}", c.name));
                assert_eq!(
                    sha256_hex(&out),
                    c.raw_sha256,
                    "{}/{arm} pipe t={t} sha mismatch",
                    c.name
                );
                checks += 1;
            }
        }
    }
    println!(
        "VERIFY_PASS: 0 mismatches across {} corpora ({} checks)",
        corpora.len(),
        checks
    );
}

fn cmd_census(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    println!(
        "corpus\tarm\traw_bytes\tblks\teff_K\tpeak_live_tape_kib\tavg_live_tape_kib\tavg_full_tape_kib\tlive_vs_full\twalk_bwt_kib\ttotal_heap_kib\topen_stream\tcol_init\tcol_bail\tchimeric\tfallbacks"
    );
    let arms = [
        "P1_v2b_w4",
        "C1_co16_k8",
        "C1_co16_k12",
        "T1_zcp_s64_k8",
        "T2_rd_s64_k8",
        "V2_cod32_k8",
        "V2_cod64_k8",
        "V2_cod32_k12",
        "V2_cod64_k12",
        "V2_rdd64_k8",
        "V2_rdd64_k12",
        "T3_dmtf_co16_k8",
        "V2_full_cod64_k8",
        "V2_full_cod64_k12",
        "V2_full_rdd64_k8",
        "V2_full_rdd64_k12",
    ];
    for c in corpora.iter().filter(|c| c.is_primary || c.name == "text") {
        for arm in arms {
            let cfg = find_arm(arm).unwrap();
            let stats = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), false, |chunk| {
                black_box(chunk);
            })
            .expect("census decode");
            let wc = stats.walk_census;
            let blks = wc.blocks.max(1);
            let avg_live = (wc.sum_peak_live_tape_bytes as f64) / (blks as f64 * 1024.0);
            let avg_full = (wc.sum_full_tape_bytes as f64) / (blks as f64 * 1024.0);
            let ratio = if wc.sum_full_tape_bytes > 0 {
                wc.sum_peak_live_tape_bytes as f64 / wc.sum_full_tape_bytes as f64
            } else {
                0.0
            };
            println!(
                "{}\t{}\t{}\t{}\t{:.3}\t{:.1}\t{:.1}\t{:.1}\t{:.4}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{}",
                c.name,
                arm,
                c.raw_len,
                wc.blocks,
                wc.eff_k(),
                wc.peak_live_tape_bytes as f64 / 1024.0,
                avg_live,
                avg_full,
                ratio,
                stats.peak_heap.walk_and_bwt_bytes() as f64 / 1024.0,
                stats.peak_heap.total() as f64 / 1024.0,
                stats.routes.blocks_open_streamed,
                stats.routes.blocks_col_initial,
                stats.routes.blocks_col_early_bailout,
                stats.routes.blocks_chimeric_fallback,
                wc.fallbacks,
            );
        }
    }
}

fn cmd_track_a(extra_dir: Option<&str>, rounds: usize, cold_mb: usize) {
    let corpora = load_all_corpora(extra_dir);
    let mut evict_buf = vec![0u8; cold_mb * 1024 * 1024];
    let kernels = Kernels::detect();
    let n_arms = TRACK_A_ARMS.len();

    println!(
        "# Track A: Isolated Walk + RLE1 + CRC32 (rounds={rounds}, cold_mb={cold_mb}, clock=CLOCK_THREAD_CPUTIME_ID)"
    );
    println!("corpus\tarm\tmed_ms\tiqr_med\tvalid\tratio_vs_co16_k8\tci_lo\tci_hi\twins\tratio_vs_w4\teff_K\tpeak_live_kib");

    for c in corpora.iter().filter(|c| c.is_primary) {
        let blocks = prepare_open_blocks(&c.bz2).expect("prepare");
        if blocks.is_empty() {
            continue;
        }
        let mut times: Vec<Vec<f64>> = vec![vec![0.0; rounds]; n_arms];
        let mut eff_ks = vec![0.0f64; n_arms];
        let mut peak_kibs = vec![0.0f64; n_arms];

        let mut kernels_per_arm: Vec<Kernel> = (0..n_arms).map(|_| Kernel::default()).collect();
        let mut bwt_scratch = Vec::with_capacity(1_000_000);
        let mut out = Vec::with_capacity(1_000_000);

        // Warmup 1 pass
        for (ai, &(_, cfg)) in TRACK_A_ARMS.iter().enumerate() {
            for blk in &blocks {
                let mut b = blk.clone();
                let _ = kernels_per_arm[ai]
                    .run_prepared_ablation(&mut b, cfg, &mut bwt_scratch, &mut out, kernels)
                    .unwrap();
            }
            kernels_per_arm[ai].reset_census();
        }

        #[allow(clippy::needless_range_loop)]
        for r in 0..rounds {
            for step in 0..n_arms {
                let ai = (r + step) % n_arms;
                let cfg = TRACK_A_ARMS[ai].1;
                if !evict_buf.is_empty() {
                    evict_l3(&mut evict_buf, r * 31 + ai);
                }
                let mut local_blocks = blocks.clone();
                let t0 = thread_cpu_ns();
                for blk in &mut local_blocks {
                    let crc = kernels_per_arm[ai]
                        .run_prepared_ablation(blk, cfg, &mut bwt_scratch, &mut out, kernels)
                        .unwrap();
                    assert_eq!(crc, blk.stored_crc);
                    black_box(&out);
                }
                let dt_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
                times[ai][r] = dt_ms;
            }
        }

        for ai in 0..n_arms {
            let wc = kernels_per_arm[ai].walk_census(TRACK_A_ARMS[ai].1);
            eff_ks[ai] = wc.eff_k();
            peak_kibs[ai] = wc.peak_live_tape_bytes as f64 / 1024.0;
        }

        let base_w4 = &times[0];
        let base_co16 = &times[1];
        for (ai, &(arm, _)) in TRACK_A_ARMS.iter().enumerate() {
            let med = median(&times[ai]);
            let iqr = iqr_over_med(&times[ai]);
            let valid = if iqr <= 0.08 { "V" } else { "X" };
            let (rco, lo, hi, wins) = paired_ratio_summary(&times[ai], base_co16);
            let (rw4, _, _, _) = paired_ratio_summary(&times[ai], base_w4);
            println!(
                "{}\t{}\t{:.3}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{:.3}\t{:.1}",
                c.name,
                arm,
                med,
                iqr,
                valid,
                rco,
                lo,
                hi,
                wins,
                rounds,
                rw4,
                eff_ks[ai],
                peak_kibs[ai]
            );
        }
    }
}

fn cmd_track_b(extra_dir: Option<&str>, rounds: usize, cold_mb: usize, only_guards: bool) {
    let corpora = load_all_corpora(extra_dir);
    let mut evict_buf = vec![0u8; cold_mb * 1024 * 1024];
    let mut ship_scratch = vec![0u8; 256 * 1024];

    // Subset of focused arms to keep measurement crisp and steal-free:
    let selected: &[&str] = if only_guards {
        &[
            "P1_v2b_w4",
            "C1_co16_k8",
            "V2_cod32_k8",
            "V2_cod32_k12",
            "T3_dmtf_co16_k8",
            "V2_full_cod32_k12",
            "V2_full_cod64_k12",
            "V2_full_rdd64_k8",
        ]
    } else {
        &[
            "P1_v2b_w4",
            "C1_co16_k8",
            "C1_co16_k12",
            "T1_zcp_s64_k8",
            "T2_rd_s64_k8",
            "V2_cod32_k8",
            "V2_cod64_k8",
            "V2_cod32_k12",
            "V2_cod64_k12",
            "V2_rdd64_k8",
            "T3_dmtf_co16_k8",
            "T3_dmtf_co16_k12",
            "V2_full_cod32_k8",
            "V2_full_cod64_k8",
            "V2_full_cod32_k12",
            "V2_full_cod64_k12",
            "V2_full_rdd64_k8",
            "V2_full_rdd64_k12",
        ]
    };

    // Include P0_ship (BzReader 1T) and M4_pipe_1t (chunked SafeF4 1T overhead check on V2_cod32_k12)
    let mut arm_names: Vec<&str> = vec!["P0_ship"];
    arm_names.extend_from_slice(selected);
    if !only_guards {
        arm_names.push("M4_pipe1t_cod32");
    }
    let n_arms = arm_names.len();

    println!(
        "# Track B ({}): rounds={rounds}, cold_mb={cold_mb}, clock=CLOCK_THREAD_CPUTIME_ID",
        if only_guards { "GUARDS" } else { "PRIMARY" }
    );
    println!("corpus\tarm\tmed_ms\tmb_s\tiqr_med\tvalid\tratio_vs_co16_k8\tci_lo\tci_hi\twins\tratio_vs_ship");

    for c in corpora.iter().filter(|c| c.is_primary != only_guards) {
        let mut times: Vec<Vec<f64>> = vec![vec![0.0; rounds]; n_arms];

        // 1 warmup round
        for &aname in &arm_names {
            if aname == "P0_ship" {
                let got = decode_bzreader_sink(&c.bz2, 1, &mut ship_scratch);
                assert_eq!(got, c.raw_len);
            } else if aname == "M4_pipe1t_cod32" {
                let cfg = find_arm("V2_cod32_k12").unwrap();
                let mut got = 0usize;
                let _ = decode_pipelined_chunked_sink(
                    &c.bz2,
                    1,
                    BlockEngine::FusedStream(cfg),
                    MagicFinder::SafeF4,
                    DEFAULT_CHUNK0_BYTES,
                    DEFAULT_CHUNK_BYTES,
                    |ch| {
                        got += ch.len();
                        black_box(ch);
                    },
                )
                .unwrap();
                assert_eq!(got, c.raw_len);
            } else {
                let cfg = find_arm(aname).unwrap();
                let mut got = 0usize;
                let _ = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), false, |ch| {
                    got += ch.len();
                    black_box(ch);
                })
                .unwrap();
                assert_eq!(got, c.raw_len);
            }
        }

        #[allow(clippy::needless_range_loop)]
        for r in 0..rounds {
            for step in 0..n_arms {
                let ai = (r + step) % n_arms;
                let aname = arm_names[ai];
                if !evict_buf.is_empty() {
                    evict_l3(&mut evict_buf, r * 37 + ai);
                }
                let t0 = thread_cpu_ns();
                if aname == "P0_ship" {
                    let got = decode_bzreader_sink(&c.bz2, 1, &mut ship_scratch);
                    assert_eq!(got, c.raw_len);
                } else if aname == "M4_pipe1t_cod32" {
                    let cfg = find_arm("V2_cod32_k12").unwrap();
                    let mut got = 0usize;
                    let _ = decode_pipelined_chunked_sink(
                        &c.bz2,
                        1,
                        BlockEngine::FusedStream(cfg),
                        MagicFinder::SafeF4,
                        DEFAULT_CHUNK0_BYTES,
                        DEFAULT_CHUNK_BYTES,
                        |ch| {
                            got += ch.len();
                            black_box(ch);
                        },
                    )
                    .unwrap();
                    assert_eq!(got, c.raw_len);
                } else {
                    let cfg = find_arm(aname).unwrap();
                    let mut got = 0usize;
                    let _ = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), false, |ch| {
                        got += ch.len();
                        black_box(ch);
                    })
                    .unwrap();
                    assert_eq!(got, c.raw_len);
                }
                let dt_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
                times[ai][r] = dt_ms;
            }
        }

        let ship_idx = 0usize;
        let co16_idx = arm_names.iter().position(|&n| n == "C1_co16_k8").unwrap();
        for (ai, &aname) in arm_names.iter().enumerate() {
            let med = median(&times[ai]);
            let mb_s = (c.raw_len as f64 / 1e6) / (med / 1e3);
            let iqr = iqr_over_med(&times[ai]);
            let valid = if iqr <= 0.08 { "V" } else { "X" };
            let (rco, lo, hi, wins) = paired_ratio_summary(&times[ai], &times[co16_idx]);
            let (rship, _, _, _) = paired_ratio_summary(&times[ai], &times[ship_idx]);
            println!(
                "{}\t{}\t{:.3}\t{:.1}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}",
                c.name, aname, med, mb_s, iqr, valid, rco, lo, hi, wins, rounds, rship
            );
        }
    }
}

fn cmd_par2(extra_dir: Option<&str>, rounds: usize) {
    let corpora = load_all_corpora(extra_dir);
    let mut ship_scratch = vec![0u8; 256 * 1024];
    let arms = [
        "P0_ship_2t",
        "C1_co16_upfront_2t",
        "V2_cod32_k12_upfront_2t",
        "V2_cod32_k12_pipe_2t",
        "V2_full_cod32_k12_upfront_2t",
        "V2_full_cod32_k12_pipe_2t",
        "V2_rdd64_k8_pipe_2t",
    ];
    let n_arms = arms.len();

    println!(
        "# M4 Parallel 2T Scanner-Worker Coupling (rounds={rounds}, wall + whole-process CPU)"
    );
    println!("corpus\tarm\twall_med_ms\twall_mb_s\twall_iqr\tcpu_med_ms\tcpu_ratio_vs_co16\twall_ratio_vs_co16\twall_ratio_vs_ship\tvmhwm_kib");

    for c in corpora.iter().filter(|c| c.is_primary || c.name == "text") {
        let mut wall_t: Vec<Vec<f64>> = vec![vec![0.0; rounds]; n_arms];
        let mut cpu_t: Vec<Vec<f64>> = vec![vec![0.0; rounds]; n_arms];

        for r in 0..rounds {
            for step in 0..n_arms {
                let ai = (r + step) % n_arms;
                let aname = arms[ai];
                let t_w = Instant::now();
                let t_c = process_cpu_ns();
                match aname {
                    "P0_ship_2t" => {
                        let got = decode_bzreader_sink(&c.bz2, 2, &mut ship_scratch);
                        assert_eq!(got, c.raw_len);
                    }
                    "C1_co16_upfront_2t" => {
                        let cfg = find_arm("C1_co16_k8").unwrap();
                        let mut got = 0usize;
                        let _ = decode_parallel_sink(
                            &c.bz2,
                            2,
                            BlockEngine::FusedStream(cfg),
                            MagicFinder::SafeF4,
                            |ch| {
                                got += ch.len();
                                black_box(ch);
                            },
                        )
                        .unwrap();
                        assert_eq!(got, c.raw_len);
                    }
                    "V2_cod32_k12_upfront_2t" => {
                        let cfg = find_arm("V2_cod32_k12").unwrap();
                        let mut got = 0usize;
                        let _ = decode_parallel_sink(
                            &c.bz2,
                            2,
                            BlockEngine::FusedStream(cfg),
                            MagicFinder::SafeF4,
                            |ch| {
                                got += ch.len();
                                black_box(ch);
                            },
                        )
                        .unwrap();
                        assert_eq!(got, c.raw_len);
                    }
                    "V2_cod32_k12_pipe_2t" => {
                        let cfg = find_arm("V2_cod32_k12").unwrap();
                        let mut got = 0usize;
                        let _ = decode_pipelined_chunked_sink(
                            &c.bz2,
                            2,
                            BlockEngine::FusedStream(cfg),
                            MagicFinder::SafeF4,
                            DEFAULT_CHUNK0_BYTES,
                            DEFAULT_CHUNK_BYTES,
                            |ch| {
                                got += ch.len();
                                black_box(ch);
                            },
                        )
                        .unwrap();
                        assert_eq!(got, c.raw_len);
                    }
                    "V2_full_cod32_k12_upfront_2t" => {
                        let cfg = find_arm("V2_full_cod32_k12").unwrap();
                        let mut got = 0usize;
                        let _ = decode_parallel_sink(
                            &c.bz2,
                            2,
                            BlockEngine::FusedStream(cfg),
                            MagicFinder::SafeF4,
                            |ch| {
                                got += ch.len();
                                black_box(ch);
                            },
                        )
                        .unwrap();
                        assert_eq!(got, c.raw_len);
                    }
                    "V2_full_cod32_k12_pipe_2t" => {
                        let cfg = find_arm("V2_full_cod32_k12").unwrap();
                        let mut got = 0usize;
                        let _ = decode_pipelined_chunked_sink(
                            &c.bz2,
                            2,
                            BlockEngine::FusedStream(cfg),
                            MagicFinder::SafeF4,
                            DEFAULT_CHUNK0_BYTES,
                            DEFAULT_CHUNK_BYTES,
                            |ch| {
                                got += ch.len();
                                black_box(ch);
                            },
                        )
                        .unwrap();
                        assert_eq!(got, c.raw_len);
                    }
                    "V2_rdd64_k8_pipe_2t" => {
                        let cfg = find_arm("V2_full_rdd64_k8").unwrap();
                        let mut got = 0usize;
                        let _ = decode_pipelined_chunked_sink(
                            &c.bz2,
                            2,
                            BlockEngine::FusedStream(cfg),
                            MagicFinder::SafeF4,
                            DEFAULT_CHUNK0_BYTES,
                            DEFAULT_CHUNK_BYTES,
                            |ch| {
                                got += ch.len();
                                black_box(ch);
                            },
                        )
                        .unwrap();
                        assert_eq!(got, c.raw_len);
                    }
                    _ => unreachable!(),
                }
                wall_t[ai][r] = t_w.elapsed().as_nanos() as f64 / 1e6;
                cpu_t[ai][r] = (process_cpu_ns() - t_c) as f64 / 1e6;
            }
        }

        let hwm = read_vmhwm_kib();
        for (ai, &aname) in arms.iter().enumerate() {
            let wm = median(&wall_t[ai]);
            let mb_s = (c.raw_len as f64 / 1e6) / (wm / 1e3);
            let wiqr = iqr_over_med(&wall_t[ai]);
            let cm = median(&cpu_t[ai]);
            let (rc, _, _, _) = paired_ratio_summary(&cpu_t[ai], &cpu_t[1]);
            let (rw, _, _, _) = paired_ratio_summary(&wall_t[ai], &wall_t[1]);
            let (rsh, _, _, _) = paired_ratio_summary(&wall_t[ai], &wall_t[0]);
            println!(
                "{}\t{}\t{:.3}\t{:.1}\t{:.4}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}",
                c.name, aname, wm, mb_s, wiqr, cm, rc, rw, rsh, hwm
            );
        }
    }
}

fn cmd_dump_corpora(out_dir: &str) {
    fs::create_dir_all(out_dir).expect("mkdir");
    for c in build_corpora() {
        let p = Path::new(out_dir).join(format!("{}.bz2", c.name));
        let mut f = File::create(&p).expect("create");
        f.write_all(&c.bz2).expect("write");
        println!(
            "dumped {} ({} B bz2, {} B raw, sha256={})",
            p.display(),
            c.bz2.len(),
            c.raw.len(),
            c.raw_sha256
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: direct-mtf-rolling-slab-open <verify|census|track-a|track-b|guards|par2|dump-corpora|callgrind-file> [opts]");
        std::process::exit(2);
    }
    let mut extra_dir: Option<String> = None;
    let mut rounds = 11usize;
    let mut cold_mb = 64usize;
    let mut i = 2usize;
    while i < args.len() {
        match args[i].as_str() {
            "--extra-dir" => {
                extra_dir = Some(args[i + 1].clone());
                i += 2;
            }
            "--rounds" => {
                rounds = args[i + 1].parse().expect("rounds");
                i += 2;
            }
            "--cold-mb" => {
                cold_mb = args[i + 1].parse().expect("cold-mb");
                i += 2;
            }
            _ => i += 1,
        }
    }

    match args[1].as_str() {
        "verify" => cmd_verify(extra_dir.as_deref()),
        "census" => cmd_census(extra_dir.as_deref()),
        "track-a" => cmd_track_a(extra_dir.as_deref(), rounds, cold_mb),
        "track-b" => cmd_track_b(extra_dir.as_deref(), rounds, cold_mb, false),
        "guards" => cmd_track_b(extra_dir.as_deref(), rounds, cold_mb, true),
        "par2" => cmd_par2(extra_dir.as_deref(), rounds),
        "dump-corpora" => {
            let dir = args.get(2).expect("dump-corpora DIR");
            cmd_dump_corpora(dir);
        }
        "callgrind-file" => {
            let path = args.get(2).expect("callgrind-file PATH ARM");
            let arm = args.get(3).expect("callgrind-file PATH ARM");
            let bz2 = fs::read(path).expect("read bz2");
            let (total, cksum) = callgrind_decode_region(&bz2, arm);
            println!("CALLGRIND_OK arm={arm} bytes={total} cksum={cksum}");
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
