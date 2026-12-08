//! Benchmark, Track A/B/C ablation, census, verification, heap-accounting, and Callgrind driver
//! for `decoder-composition--packed-word-direct-slab-open`.
//! The entire decoder library (`lib.rs`, `open_core/*`, `stream_open.rs`, `pipeline.rs`,
//! `fast_seg.rs`) is `#![forbid(unsafe_code)]`; `main.rs` calls `clock_gettime` only for
//! nanosecond steal-free thread CPU timing.

use fused_scan_mtf::corpora::{build_corpora, sha256_hex};
use mibz2::{BzReader, Kernels};
use packed_word_direct_slab_open::open_core::{CycleWalkMode, Kernel, OpenConfig};
use packed_word_direct_slab_open::pipeline::{
    decode_parallel_sink, decode_seq_sink, prepare_open_blocks, BlockEngine, MagicFinder,
};
use packed_word_direct_slab_open::{
    build_rle_dense_open_corpus, find_arm, REGISTERED_ARMS, TRACK_A_ARMS,
};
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
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot for `clock_gettime`.
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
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
    // Add adversarial RLE1-dense Open guard corpus (4.5 MiB raw, ~5 Open blocks)
    let (rle_raw, rle_bz2) = build_rle_dense_open_corpus(4_500_000);
    out.push(NamedCorpus {
        name: "rle_dense_open".to_string(),
        raw_len: rle_raw.len(),
        raw_sha256: sha256_hex(&rle_raw),
        bz2_sha256: sha256_hex(&rle_bz2),
        bz2: Arc::from(rle_bz2.into_boxed_slice()),
        is_primary: false,
    });
    out
}

fn decode_bzreader_sink(bz2: &Arc<[u8]>, threads: usize, scratch: &mut [u8]) -> usize {
    let cur = std::io::Cursor::new(Arc::clone(bz2));
    let mut r = if threads <= 1 {
        BzReader::new(cur)
    } else {
        BzReader::parallel(cur, threads)
    };
    let mut total = 0usize;
    loop {
        let k = r.read(scratch).expect("BzReader read");
        if k == 0 {
            break;
        }
        total += k;
        black_box(scratch[0]);
    }
    total
}

fn run_arm_1t(arm: &str, bz2: &Arc<[u8]>, scratch: &mut [u8]) -> (usize, usize) {
    if arm == "C0_ship" {
        let n = decode_bzreader_sink(bz2, 1, scratch);
        return (n, 0);
    }
    let cfg = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
    let mut total = 0usize;
    let st = decode_seq_sink(bz2, BlockEngine::FusedStream(cfg), |c| {
        total += c.len();
        if !c.is_empty() {
            black_box(c[0]);
        }
    })
    .expect("decode_seq_sink");
    (total, st.routes.blocks_open_streamed)
}

fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let m = s.len();
    if m % 2 == 1 {
        s[m / 2]
    } else {
        0.5 * (s[m / 2 - 1] + s[m / 2])
    }
}

fn iqr_over_med(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let m = s.len();
    let q1 = s[m / 4];
    let q3 = s[(3 * m) / 4];
    let med = median(&s);
    if med <= 0.0 {
        0.0
    } else {
        (q3 - q1) / med
    }
}

fn bootstrap_ratio_ci(cand: &[f64], ctrl: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len();
    let mut ratios: Vec<f64> = (0..n).map(|i| cand[i] / ctrl[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&ratios);
    let mut rng = 0x517c_c1b7_2722_0a95u64;
    let b = 2000usize;
    let mut boot = Vec::with_capacity(b);
    let mut sample = Vec::with_capacity(n);
    for _ in 0..b {
        sample.clear();
        for _ in 0..n {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((rng >> 33) as usize) % n;
            sample.push(ratios[idx]);
        }
        boot.push(median(&sample));
    }
    boot.sort_by(|a, b| a.total_cmp(b));
    let lo = boot[(b * 25) / 1000];
    let hi = boot[(b * 975) / 1000];
    ratios.sort_by(|a, b| a.total_cmp(b));
    (med, lo, hi, wins)
}

fn cmd_verify(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    let kernels = Kernels::detect();
    let mut checks = 0usize;
    let mut mismatches = 0usize;
    for c in &corpora {
        for &(arm, cfg) in REGISTERED_ARMS {
            let mut buf = Vec::with_capacity(c.raw_len);
            let res = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), |ch| {
                buf.extend_from_slice(ch)
            });
            checks += 1;
            match res {
                Ok(_) if buf.len() == c.raw_len && sha256_hex(&buf) == c.raw_sha256 => {}
                other => {
                    eprintln!("FAIL seq {}/{}: {:?}", c.name, arm, other.err());
                    mismatches += 1;
                }
            }
        }
        // Parallel t=2 check for key arms
        for &(arm, cfg) in &[
            (
                "C2_co12_s16_s8",
                OpenConfig::with_cycle_walk(CycleWalkMode::CoK12S16Slab8, false),
            ),
            (
                "P2_full_k12_s32_w8",
                OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W8, true),
            ),
            (
                "P3_full_k12_s32_w16",
                OpenConfig::with_cycle_walk(CycleWalkMode::FullK12S32W16, true),
            ),
        ] {
            let mut buf = Vec::with_capacity(c.raw_len);
            let res = decode_parallel_sink(
                &c.bz2,
                2,
                BlockEngine::FusedStream(cfg),
                MagicFinder::SafeF4,
                |ch| buf.extend_from_slice(ch),
            );
            checks += 1;
            match res {
                Ok(_) if buf.len() == c.raw_len && sha256_hex(&buf) == c.raw_sha256 => {}
                other => {
                    eprintln!("FAIL t2 {}/{}: {:?}", c.name, arm, other.err());
                    mismatches += 1;
                }
            }
        }
        if c.is_primary {
            let blks_u = prepare_open_blocks(&c.bz2, OpenConfig::C1_V2B_W4).unwrap();
            let blks_p = prepare_open_blocks(
                &c.bz2,
                OpenConfig::with_cycle_walk(CycleWalkMode::Pw16K12S16Slab8, false),
            )
            .unwrap();
            let mut kern = Kernel::default();
            let mut bwt = Vec::new();
            let mut out = Vec::new();
            for &(aname, mode) in TRACK_A_ARMS {
                let packed = matches!(mode, Some(cm) if cm.is_packed());
                let src = if packed { &blks_p } else { &blks_u };
                let mut ok = true;
                for blk in src {
                    let mut b = blk.clone();
                    match kern.run_prepared_ablation(&mut b, mode, &mut bwt, &mut out, kernels) {
                        Ok(crc) if crc == blk.stored_crc => {}
                        _ => ok = false,
                    }
                }
                checks += 1;
                if !ok {
                    eprintln!("FAIL track-a {}/{}", c.name, aname);
                    mismatches += 1;
                }
            }
        }
    }
    println!(
        "VERIFY_PASS: {} mismatches across {} corpora ({} checks)",
        mismatches,
        corpora.len(),
        checks
    );
    assert_eq!(mismatches, 0, "verification failed");
}

fn cmd_census(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    println!(
        "corpus\tarm\traw_mb\tbz2_sha8\twords\tlen16_spills\tspill_pct\teff_k\twin_tot\twin_qfree\tqfree_pct\twin_qhit\twin_stateful\tlens_kib\tinline_kib\ttape_arena_kib\tbwt_kib\ttotal_kib"
    );
    for c in &corpora {
        if !c.is_primary && c.name != "rle_dense_open" && c.name != "text" {
            continue;
        }
        for &(arm, cfg) in REGISTERED_ARMS {
            let st = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), |ch| {
                if !ch.is_empty() {
                    black_box(ch[0]);
                }
            })
            .expect("census decode");
            let t = st.telemetry;
            let h = st.peak_heap;
            let spill_pct = if t.words_total > 0 {
                100.0 * (t.words_len16_spill as f64) / (t.words_total as f64)
            } else {
                0.0
            };
            let qfree_pct = if t.windows_total > 0 {
                100.0 * (t.windows_quad_free as f64) / (t.windows_total as f64)
            } else {
                0.0
            };
            println!(
                "{}\t{}\t{:.2}\t{}\t{}\t{}\t{:.3}\t{:.2}\t{}\t{}\t{:.2}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                c.name,
                arm,
                c.raw_len as f64 / 1e6,
                &c.bz2_sha256[..8],
                t.words_total,
                t.words_len16_spill,
                spill_pct,
                t.eff_k(),
                t.windows_total,
                t.windows_quad_free,
                qfree_pct,
                t.windows_quad_hit,
                t.windows_stateful,
                h.lens_bytes as f64 / 1024.0,
                h.inline_bytes as f64 / 1024.0,
                h.tape_arena_bytes as f64 / 1024.0,
                h.bwt_out_bytes as f64 / 1024.0,
                h.total() as f64 / 1024.0
            );
        }
    }
}

fn cmd_track_a(extra_dir: Option<&str>, rounds: usize, cold: bool, tsv_path: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    let kernels = Kernels::detect();
    let mut evict = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut tsv = tsv_path.map(|p| File::create(p).expect("create tsv"));
    if let Some(f) = tsv.as_mut() {
        writeln!(
            f,
            "corpus\tarm\tregime\trounds\tmed_ms\tiqr_med\tvalid\tratio_vs_c1\tci_lo_c1\tci_hi_c1\twins_c1\tratio_vs_c2\tci_lo_c2\tci_hi_c2\twins_c2"
        )
        .unwrap();
    }
    let regime = if cold { "COLD64M" } else { "WARM" };
    println!("=== TRACK A (Isolated Walk+RLE1+CRC32, {regime}, n={rounds}) ===");

    for c in corpora.iter().filter(|c| c.is_primary) {
        let blks_u = prepare_open_blocks(&c.bz2, OpenConfig::C1_V2B_W4).unwrap();
        let blks_p = prepare_open_blocks(
            &c.bz2,
            OpenConfig::with_cycle_walk(CycleWalkMode::Pw16K12S16Slab8, false),
        )
        .unwrap();
        let n_arms = TRACK_A_ARMS.len();
        let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
        let mut kerns: Vec<Kernel> = (0..n_arms).map(|_| Kernel::default()).collect();
        let mut bwt = Vec::with_capacity(1_000_000);
        let mut out = Vec::with_capacity(1_000_000);

        // Warmup 1 pass per arm
        for (ai, &(_, mode)) in TRACK_A_ARMS.iter().enumerate() {
            let packed = matches!(mode, Some(cm) if cm.is_packed());
            let src = if packed { &blks_p } else { &blks_u };
            for blk in src {
                let mut b = blk.clone();
                let crc = kerns[ai]
                    .run_prepared_ablation(&mut b, mode, &mut bwt, &mut out, kernels)
                    .unwrap();
                assert_eq!(crc, blk.stored_crc);
            }
        }

        // Prepare reusable clones per round outside clock
        for r in 0..rounds {
            for step in 0..n_arms {
                let ai = (r + step) % n_arms;
                let (_, mode) = TRACK_A_ARMS[ai];
                let packed = matches!(mode, Some(cm) if cm.is_packed());
                let src = if packed { &blks_p } else { &blks_u };
                let mut work: Vec<_> = src.to_vec();
                if cold {
                    evict_l3(&mut evict, r * n_arms + ai);
                }
                let t0 = thread_cpu_ns();
                for blk in &mut work {
                    let crc = kerns[ai]
                        .run_prepared_ablation(blk, mode, &mut bwt, &mut out, kernels)
                        .unwrap();
                    black_box(crc);
                }
                let dt_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
                times[ai].push(dt_ms);
            }
        }

        println!("\n--- {} ({} blocks) ---", c.name, blks_u.len());
        println!(
            "{:<22} {:>8} {:>7} {:>5} | {:>24} | {:>24}",
            "arm", "med_ms", "IQR/m", "VAL", "vs C1_v2b_w4 [CI] w/n", "vs C2_co12_s16 [CI] w/n"
        );
        let c1_iqr = iqr_over_med(&times[0]);
        let c2_iqr = iqr_over_med(&times[1]);
        for (ai, &(aname, _)) in TRACK_A_ARMS.iter().enumerate() {
            let med = median(&times[ai]);
            let iqr = iqr_over_med(&times[ai]);
            let valid = iqr <= 0.10 && c1_iqr <= 0.10 && c2_iqr <= 0.10;
            let (r1, lo1, hi1, w1) = bootstrap_ratio_ci(&times[ai], &times[0]);
            let (r2, lo2, hi2, w2) = bootstrap_ratio_ci(&times[ai], &times[1]);
            println!(
                "{:<22} {:>8.3} {:>7.4} {:>5} | {:.4} [{:.4},{:.4}] {:>2}/{} | {:.4} [{:.4},{:.4}] {:>2}/{}",
                aname,
                med,
                iqr,
                if valid { "VALID" } else { "NOISY" },
                r1,
                lo1,
                hi1,
                w1,
                rounds,
                r2,
                lo2,
                hi2,
                w2,
                rounds
            );
            if let Some(f) = tsv.as_mut() {
                writeln!(
                    f,
                    "{}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}",
                    c.name,
                    aname,
                    regime,
                    rounds,
                    med,
                    iqr,
                    if valid { "VALID" } else { "NOISY" },
                    r1,
                    lo1,
                    hi1,
                    w1,
                    r2,
                    lo2,
                    hi2,
                    w2
                )
                .unwrap();
            }
        }
    }
}

fn cmd_track_b(
    extra_dir: Option<&str>,
    rounds: usize,
    cold: bool,
    primary_only: bool,
    guards_only: bool,
    arms_filter: Option<&str>,
    tsv_path: Option<&str>,
) {
    let corpora = load_all_corpora(extra_dir);
    let mut evict = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let arm_names: Vec<String> = if let Some(list) = arms_filter {
        list.split(',').map(|s| s.to_string()).collect()
    } else {
        let mut v = vec!["C0_ship".to_string()];
        for &(n, _) in REGISTERED_ARMS {
            v.push(n.to_string());
        }
        v
    };
    let c1_idx = arm_names.iter().position(|s| s == "C1_v2b_w4").unwrap_or(0);
    let c2_idx = arm_names
        .iter()
        .position(|s| s == "C2_co12_s16_s8")
        .unwrap_or(c1_idx);

    let mut tsv = tsv_path.map(|p| File::create(p).expect("create tsv"));
    if let Some(f) = tsv.as_mut() {
        writeln!(
            f,
            "corpus\tarm\tregime\trounds\tmed_ms\tgb_s\tiqr_med\tvalid\tratio_vs_c1\tci_lo_c1\tci_hi_c1\twins_c1\tratio_vs_c2\tci_lo_c2\tci_hi_c2\twins_c2"
        )
        .unwrap();
    }
    let regime = if cold { "COLD64M" } else { "WARM" };
    println!("=== TRACK B (Full End-to-End 1T CPU, {regime}, n={rounds}) ===");
    let mut scratch = vec![0u8; 64 * 1024];

    for c in &corpora {
        if primary_only && !c.is_primary {
            continue;
        }
        if guards_only && c.is_primary {
            continue;
        }
        let n_arms = arm_names.len();
        let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];

        // 1 warmup round
        for arm in &arm_names {
            let (n, _) = run_arm_1t(arm, &c.bz2, &mut scratch);
            assert_eq!(n, c.raw_len);
        }

        for r in 0..rounds {
            for step in 0..n_arms {
                let ai = (r + step) % n_arms;
                if cold {
                    evict_l3(&mut evict, r * n_arms + ai);
                }
                let t0 = thread_cpu_ns();
                let (n, _) = run_arm_1t(&arm_names[ai], &c.bz2, &mut scratch);
                let dt_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
                assert_eq!(n, c.raw_len);
                times[ai].push(dt_ms);
            }
        }

        println!("\n--- {} ({:.2} MB) ---", c.name, c.raw_len as f64 / 1e6);
        println!(
            "{:<22} {:>8} {:>6} {:>7} {:>5} | {:>24} | {:>24}",
            "arm",
            "med_ms",
            "GB/s",
            "IQR/m",
            "VAL",
            "vs C1_v2b_w4 [CI] w/n",
            "vs C2_co12_s16 [CI] w/n"
        );
        let c1_iqr = iqr_over_med(&times[c1_idx]);
        let c2_iqr = iqr_over_med(&times[c2_idx]);
        for (ai, aname) in arm_names.iter().enumerate() {
            let med = median(&times[ai]);
            let gb_s = (c.raw_len as f64 / 1e9) / (med / 1e3);
            let iqr = iqr_over_med(&times[ai]);
            let valid = iqr <= 0.10 && c1_iqr <= 0.10 && c2_iqr <= 0.10;
            let (r1, lo1, hi1, w1) = bootstrap_ratio_ci(&times[ai], &times[c1_idx]);
            let (r2, lo2, hi2, w2) = bootstrap_ratio_ci(&times[ai], &times[c2_idx]);
            println!(
                "{:<22} {:>8.3} {:>6.3} {:>7.4} {:>5} | {:.4} [{:.4},{:.4}] {:>2}/{} | {:.4} [{:.4},{:.4}] {:>2}/{}",
                aname,
                med,
                gb_s,
                iqr,
                if valid { "VALID" } else { "NOISY" },
                r1,
                lo1,
                hi1,
                w1,
                rounds,
                r2,
                lo2,
                hi2,
                w2,
                rounds
            );
            if let Some(f) = tsv.as_mut() {
                writeln!(
                    f,
                    "{}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}",
                    c.name,
                    aname,
                    regime,
                    rounds,
                    med,
                    gb_s,
                    iqr,
                    if valid { "VALID" } else { "NOISY" },
                    r1,
                    lo1,
                    hi1,
                    w1,
                    r2,
                    lo2,
                    hi2,
                    w2
                )
                .unwrap();
            }
        }
    }
}

fn cmd_track_c(extra_dir: Option<&str>, rounds: usize, cold: bool, tsv_path: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    let mut evict = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let arms = [
        "C0_ship_t2",
        "C2_co12_s16_s8",
        "P2_full_k12_s32_w8",
        "P3_full_k12_s32_w16",
    ];
    let mut tsv = tsv_path.map(|p| File::create(p).expect("create tsv"));
    if let Some(f) = tsv.as_mut() {
        writeln!(
            f,
            "corpus\tarm\tregime\trounds\tmed_wall_ms\tgb_s\tiqr_med\tratio_vs_ship\tci_lo_ship\tci_hi_ship\tratio_vs_c2\tci_lo_c2\tci_hi_c2"
        )
        .unwrap();
    }
    let regime = if cold { "COLD64M" } else { "WARM" };
    println!("=== TRACK C (2-Thread Parallel SafeF4 Wall, {regime}, n={rounds}) ===");
    let mut scratch = vec![0u8; 64 * 1024];

    for c in corpora.iter().filter(|c| c.is_primary) {
        let n_arms = arms.len();
        let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
        for r in 0..rounds {
            for step in 0..n_arms {
                let ai = (r + step) % n_arms;
                if cold {
                    evict_l3(&mut evict, r * n_arms + ai);
                }
                let t0 = Instant::now();
                let total = if arms[ai] == "C0_ship_t2" {
                    decode_bzreader_sink(&c.bz2, 2, &mut scratch)
                } else {
                    let cfg = find_arm(arms[ai]).unwrap();
                    let mut n = 0usize;
                    decode_parallel_sink(
                        &c.bz2,
                        2,
                        BlockEngine::FusedStream(cfg),
                        MagicFinder::SafeF4,
                        |ch| {
                            n += ch.len();
                            if !ch.is_empty() {
                                black_box(ch[0]);
                            }
                        },
                    )
                    .unwrap();
                    n
                };
                let dt_ms = t0.elapsed().as_nanos() as f64 / 1e6;
                assert_eq!(total, c.raw_len);
                times[ai].push(dt_ms);
            }
        }
        println!("\n--- {} ({:.2} MB) ---", c.name, c.raw_len as f64 / 1e6);
        for (ai, &aname) in arms.iter().enumerate() {
            let med = median(&times[ai]);
            let gb_s = (c.raw_len as f64 / 1e9) / (med / 1e3);
            let iqr = iqr_over_med(&times[ai]);
            let (rs, los, his, ws) = bootstrap_ratio_ci(&times[ai], &times[0]);
            let (rc, loc, hic, wc) = bootstrap_ratio_ci(&times[ai], &times[1]);
            println!(
                "{:<22} {:>8.3} ms ({:.3} GB/s, IQR/m={:.3}) | vs ship {:.4} [{:.4},{:.4}] {}/{} | vs C2 {:.4} [{:.4},{:.4}] {}/{}",
                aname, med, gb_s, iqr, rs, los, his, ws, rounds, rc, loc, hic, wc, rounds
            );
            if let Some(f) = tsv.as_mut() {
                writeln!(
                    f,
                    "{}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
                    c.name, aname, regime, rounds, med, gb_s, iqr, rs, los, his, rc, loc, hic
                )
                .unwrap();
            }
        }
    }
}

fn cmd_dump_corpora(out_dir: &str, extra_dir: Option<&str>) {
    fs::create_dir_all(out_dir).expect("mkdir out_dir");
    let corpora = load_all_corpora(extra_dir);
    for c in &corpora {
        let p = Path::new(out_dir).join(format!("{}.bz2", c.name));
        fs::write(&p, &c.bz2).expect("write bz2");
        println!(
            "dumped\t{}\t{}\t{}\t{}",
            c.name,
            c.raw_len,
            &c.bz2_sha256[..16],
            &c.raw_sha256[..16]
        );
    }
}

fn cmd_callgrind_one(corpus: &str, arm: &str, extra_dir: Option<&str>, bz2_file: Option<&str>) {
    let bz2: Arc<[u8]> = if let Some(path) = bz2_file {
        Arc::from(fs::read(path).expect("read bz2_file").into_boxed_slice())
    } else {
        let corpora = load_all_corpora(extra_dir);
        let c = corpora
            .iter()
            .find(|x| x.name == corpus)
            .unwrap_or_else(|| panic!("unknown corpus {corpus}"));
        Arc::clone(&c.bz2)
    };
    let mut scratch = vec![0u8; 64 * 1024];
    let (n, _) = run_arm_1t(arm, &bz2, &mut scratch);
    println!("callgrind_ok\t{corpus}\t{arm}\t{n}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: packed-word-direct-slab-open <verify|census|dump-corpora|track-a|track-b|track-c|callgrind-one> [opts]");
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let mut extra_dir: Option<String> = None;
    let mut bz2_file: Option<String> = None;
    let mut rounds = 11usize;
    let mut cold = false;
    let mut primary_only = false;
    let mut guards_only = false;
    let mut arms_filter: Option<String> = None;
    let mut tsv_path: Option<String> = None;

    let mut i = 2usize;
    let mut pos = Vec::new();
    while i < args.len() {
        match args[i].as_str() {
            "--extra-dir" => {
                extra_dir = Some(args[i + 1].clone());
                i += 2;
            }
            "--bz2-file" => {
                bz2_file = Some(args[i + 1].clone());
                i += 2;
            }
            "--rounds" => {
                rounds = args[i + 1].parse().expect("rounds");
                i += 2;
            }
            "--cold" => {
                cold = true;
                i += 1;
            }
            "--primary-only" => {
                primary_only = true;
                i += 1;
            }
            "--guards-only" => {
                guards_only = true;
                i += 1;
            }
            "--arms" => {
                arms_filter = Some(args[i + 1].clone());
                i += 2;
            }
            "--tsv" => {
                tsv_path = Some(args[i + 1].clone());
                i += 2;
            }
            other => {
                pos.push(other.to_string());
                i += 1;
            }
        }
    }

    match cmd {
        "verify" => cmd_verify(extra_dir.as_deref()),
        "census" => cmd_census(extra_dir.as_deref()),
        "dump-corpora" => {
            assert!(!pos.is_empty(), "dump-corpora <DIR>");
            cmd_dump_corpora(&pos[0], extra_dir.as_deref());
        }
        "track-a" => cmd_track_a(extra_dir.as_deref(), rounds, cold, tsv_path.as_deref()),
        "track-b" => cmd_track_b(
            extra_dir.as_deref(),
            rounds,
            cold,
            primary_only,
            guards_only,
            arms_filter.as_deref(),
            tsv_path.as_deref(),
        ),
        "track-c" => cmd_track_c(extra_dir.as_deref(), rounds, cold, tsv_path.as_deref()),
        "callgrind-one" => {
            assert!(pos.len() >= 2, "callgrind-one <CORPUS> <ARM>");
            cmd_callgrind_one(&pos[0], &pos[1], extra_dir.as_deref(), bz2_file.as_deref());
        }
        _ => panic!("unknown subcommand {cmd}"),
    }
}
