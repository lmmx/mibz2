//! Benchmark, Track A/B/C ablation, anchor-straggler diagnostic, verification, heap-accounting,
//! and Callgrind driver for `decoder-composition--denser-anchor-quadspell-cycle-pool`.
//!
//! The entire decoder library (`lib.rs`, `open_core/*`, `stream_open.rs`, `pipeline.rs`,
//! `fast_seg.rs`, `pool.rs`) is `#![forbid(unsafe_code)]`; `main.rs` uses `clock_gettime` only
//! for nanosecond steal-free thread/process CPU timing.

use denser_anchor_quadspell_cycle_pool::open_core::{
    AnchorDiag, CycleWalkMode, Kernel, OpenConfig,
};
use denser_anchor_quadspell_cycle_pool::pipeline::{
    decode_parallel_vec, decode_seq_sink, prepare_open_blocks, BlockEngine, MagicFinder,
};
use denser_anchor_quadspell_cycle_pool::pool::decode_overlapping_vec;
use denser_anchor_quadspell_cycle_pool::{find_arm, REGISTERED_ARMS, TRACK_A_ARMS};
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
    bz2_sha256: String,
    is_primary: bool,
}

#[cfg(target_os = "linux")]
fn clock_ns(clk_id: i32) -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot for `clock_gettime`.
    let rc = unsafe { clock_gettime(clk_id, &mut ts) };
    assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    clock_ns(CLOCK_THREAD_CPUTIME_ID)
}

#[cfg(target_os = "linux")]
fn process_cpu_ns() -> u64 {
    const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
    clock_ns(CLOCK_PROCESS_CPUTIME_ID)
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

fn decode_bzreader_vec(bz2: &Arc<[u8]>, threads: usize) -> Vec<u8> {
    let cur = std::io::Cursor::new(Arc::clone(bz2));
    let mut r = if threads <= 1 {
        BzReader::new(cur)
    } else {
        BzReader::parallel(cur, threads)
    };
    let mut out = Vec::with_capacity(bz2.len().saturating_mul(4));
    r.read_to_end(&mut out).expect("BzReader read_to_end");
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

fn run_arm_1t(arm: &str, bz2: &Arc<[u8]>, scratch: &mut [u8]) -> usize {
    if arm == "P0_ship" {
        return decode_bzreader_sink(bz2, 1, scratch);
    }
    let cfg = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
    let mut total = 0usize;
    decode_seq_sink(bz2, BlockEngine::FusedStream(cfg), |chunk| {
        total += chunk.len();
        if !chunk.is_empty() {
            black_box(chunk[0]);
        }
    })
    .expect("decode_seq_sink");
    total
}

fn median(xs: &[f64]) -> f64 {
    let mut v = xs.to_vec();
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

fn iqr_ratio(xs: &[f64]) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n < 4 {
        return 0.0;
    }
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    let m = median(&v);
    if m <= 0.0 {
        0.0
    } else {
        (q3 - q1) / m
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len().min(base.len());
    let mut ratios = Vec::with_capacity(n);
    let mut wins = 0usize;
    for i in 0..n {
        let r = cand[i] / base[i];
        ratios.push(r);
        if cand[i] < base[i] {
            wins += 1;
        }
    }
    let med = median(&ratios);
    let mut st = 0x9e37_79b9_7f4a_7c15u64;
    let b_iters = 2000usize;
    let mut meds = Vec::with_capacity(b_iters);
    let mut sample = Vec::with_capacity(n);
    for _ in 0..b_iters {
        sample.clear();
        for _ in 0..n {
            st = st
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((st >> 33) as usize) % n;
            sample.push(ratios[idx]);
        }
        meds.push(median(&sample));
    }
    meds.sort_by(|a, b| a.total_cmp(b));
    let lo = meds[(b_iters as f64 * 0.025) as usize];
    let hi = meds[(b_iters as f64 * 0.975) as usize];
    (med, lo, hi, wins)
}

fn run_verify(corpora: &[NamedCorpus]) {
    let kernels = Kernels::detect();
    let mut kernel = Kernel::default();
    let mut bwt_scratch = Vec::new();
    let mut out = Vec::new();
    let mut total_checks = 0usize;
    for c in corpora {
        let mut arm_ok = 0usize;
        for &(arm_name, cfg) in REGISTERED_ARMS {
            let mut buf = Vec::with_capacity(c.raw_len);
            decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), |ch| {
                buf.extend_from_slice(ch);
            })
            .unwrap_or_else(|e| panic!("verify {} {arm_name}: {e:?}", c.name));
            assert_eq!(buf.len(), c.raw_len, "len mismatch {} {arm_name}", c.name);
            assert_eq!(
                sha256_hex(&buf),
                c.raw_sha256,
                "sha mismatch {} {arm_name}",
                c.name
            );
            arm_ok += 1;
            total_checks += 1;
        }
        // Verify M3 overlapping pool (t=2) on key configs
        for cfg in [
            OpenConfig::P1_V2B_W4,
            OpenConfig::with_cycle_walk(CycleWalkMode::C2_CO16_K12),
            OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A64_K12_QUAD4),
            OpenConfig::with_cycle_walk(CycleWalkMode::COMP_A128_K16_QUAD4),
        ] {
            let (ov_out, _) = decode_overlapping_vec(&c.bz2, 2, cfg)
                .unwrap_or_else(|e| panic!("verify M3 {} {}: {e:?}", c.name, cfg.label()));
            assert_eq!(
                sha256_hex(&ov_out),
                c.raw_sha256,
                "M3 sha mismatch {} {}",
                c.name,
                cfg.label()
            );
            total_checks += 1;
        }
        // Track A verification on primary corpora
        let mut ta_ok = 0usize;
        if c.is_primary {
            let blocks = prepare_open_blocks(&c.bz2).expect("prepare_open_blocks");
            for mut blk in blocks {
                for &(aname, cm) in TRACK_A_ARMS {
                    let crc = kernel
                        .run_prepared_ablation(&mut blk, cm, &mut bwt_scratch, &mut out, kernels)
                        .unwrap_or_else(|e| panic!("trackA {} {aname}: {e:?}", c.name));
                    assert_eq!(crc, blk.stored_crc, "trackA {} {aname} crc", c.name);
                    ta_ok += 1;
                    total_checks += 1;
                }
            }
        }
        println!(
            "VERIFY {:18} {:7} raw={:10} bz2={:8} sha={} arms={}/{} trackA={} M3=4/4 PASS",
            c.name,
            if c.is_primary { "primary" } else { "guard" },
            c.raw_len,
            c.bz2.len(),
            &c.raw_sha256[..16],
            arm_ok,
            REGISTERED_ARMS.len(),
            ta_ok
        );
    }
    println!("ALL VERIFY CHECKS PASSED ({total_checks}/{total_checks})");
}

fn run_diag_anchors(corpora: &[NamedCorpus]) {
    let kernels = Kernels::detect();
    let mut kernel = Kernel::default();
    let mut out = Vec::new();
    let configs = [
        ("A16_K12", CycleWalkMode::C2_CO16_K12),
        ("A32_K12", CycleWalkMode::M1_A32_K12_ORIG),
        ("A64_K12", CycleWalkMode::M1_A64_K12_ORIG),
        ("A128_K12", CycleWalkMode::M1_A128_K12_ORIG),
        ("A64_K16", CycleWalkMode::M1_A64_K16_ORIG),
        ("A128_K16", CycleWalkMode::M1_A128_K16_ORIG),
    ];
    println!(
        "corpus\tcfg\tblks\ttotal_steps\tfull_k_pct\tlt8_pct\tlt4_pct\tk1_pct\tmean_max_seg_pct\tlong_pct\tdual_fast_pct\tquad_fast_pct"
    );
    for c in corpora.iter().filter(|c| c.is_primary) {
        let blocks = prepare_open_blocks(&c.bz2).expect("prepare_open_blocks");
        for &(cname, cm) in &configs {
            let mut d = AnchorDiag::default();
            for blk in &blocks {
                let mut b = blk.clone();
                let crc = kernel
                    .run_prepared_diag(&mut b, cm, &mut out, kernels, &mut d)
                    .expect("diag");
                assert_eq!(crc, blk.stored_crc);
            }
            let ts = d.total_steps.max(1) as f64;
            let quad_tot = (d.quad_fast_chunks + d.quad_slow_chunks).max(1) as f64;
            let dual_tot = (d.dual_fast_chunks + d.dual_slow_chunks).max(1) as f64;
            let max_seg_pct = if d.blocks > 0 {
                100.0 * d.sum_max_seg_frac / d.blocks as f64
            } else {
                0.0
            };
            println!(
                "{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
                c.name,
                cname,
                d.blocks,
                d.total_steps,
                100.0 * d.steps_full_k as f64 / ts,
                100.0 * d.steps_lt8 as f64 / ts,
                100.0 * d.steps_lt4 as f64 / ts,
                100.0 * d.steps_k1 as f64 / ts,
                max_seg_pct,
                100.0 * d.long_words as f64 / ts,
                100.0 * d.dual_fast_chunks as f64 / dual_tot,
                100.0 * d.quad_fast_chunks as f64 / quad_tot,
            );
        }
    }
}

fn run_heap(corpora: &[NamedCorpus], arms: &[String]) {
    println!(
        "corpus\tarm\topen_blks\ttotal_kib\twalk_bwt_kib\tlanes_kib\ttape_arena_kib\ttape_only_kib\tbwt_out_kib\tedges_kib\tspill_kib\tvmhwm_kib"
    );
    for c in corpora.iter().filter(|c| c.is_primary) {
        for arm in arms {
            let cfg = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
            let st = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), |ch| {
                if !ch.is_empty() {
                    black_box(ch[0]);
                }
            })
            .expect("heap run");
            let h = st.peak_heap;
            let open_blks = st.routes.blocks_open_streamed;
            println!(
                "{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}",
                c.name,
                arm,
                open_blks,
                h.total() as f64 / 1024.0,
                h.walk_and_bwt_bytes() as f64 / 1024.0,
                h.lanes_bytes as f64 / 1024.0,
                h.tape_arena_bytes as f64 / 1024.0,
                h.tape_only_bytes as f64 / 1024.0,
                h.bwt_out_bytes as f64 / 1024.0,
                h.edges_bytes as f64 / 1024.0,
                h.spill_bytes as f64 / 1024.0,
                read_vmhwm_kib()
            );
        }
    }
}

fn run_track_a(
    corpora: &[NamedCorpus],
    arms: &[String],
    rounds: usize,
    cold_mb: usize,
    tsv_path: Option<&str>,
) {
    let kernels = Kernels::detect();
    let mut evict = vec![0u8; cold_mb * 1024 * 1024];
    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create tsv");
        writeln!(f, "corpus\tarm\tround\tcpu_ms\twall_ms\tbytes").unwrap();
        f
    });

    let selected: Vec<(&str, Option<CycleWalkMode>)> = if arms.is_empty() {
        TRACK_A_ARMS.to_vec()
    } else {
        arms.iter()
            .map(|a| {
                TRACK_A_ARMS
                    .iter()
                    .copied()
                    .find(|(n, _)| *n == a.as_str())
                    .unwrap_or_else(|| panic!("unknown track-a arm {a}"))
            })
            .collect()
    };

    for c in corpora.iter().filter(|c| c.is_primary) {
        let mut blocks = prepare_open_blocks(&c.bz2).expect("prepare_open_blocks");
        let n_blks = blocks.len();
        let raw_bytes: usize = blocks.iter().map(|b| b.n).sum();
        let mut kernels_per_arm: Vec<Kernel> =
            (0..selected.len()).map(|_| Kernel::default()).collect();
        let mut bwt_scratch = Vec::with_capacity(960_000);
        let mut out = Vec::with_capacity(960_000);

        // Warmup
        for (ai, &(_, cm)) in selected.iter().enumerate() {
            for blk in &mut blocks {
                let crc = kernels_per_arm[ai]
                    .run_prepared_ablation(blk, cm, &mut bwt_scratch, &mut out, kernels)
                    .expect("warmup");
                assert_eq!(crc, blk.stored_crc);
            }
        }

        let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); selected.len()];
        for r in 0..rounds {
            for step in 0..selected.len() {
                let ai = (r + step) % selected.len();
                let (aname, cm) = selected[ai];
                if !evict.is_empty() {
                    evict_l3(&mut evict, r * selected.len() + step);
                }
                let t0 = Instant::now();
                let c0 = thread_cpu_ns();
                for blk in &mut blocks {
                    let crc = kernels_per_arm[ai]
                        .run_prepared_ablation(blk, cm, &mut bwt_scratch, &mut out, kernels)
                        .expect("trackA");
                    black_box(crc);
                }
                let dc = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
                let dw = t0.elapsed().as_nanos() as f64 / 1e6;
                cpu_ms[ai].push(dc);
                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{}\t{}\t{}\t{:.4}\t{:.4}\t{}",
                        c.name, aname, r, dc, dw, raw_bytes
                    )
                    .unwrap();
                }
            }
        }

        let idx_a0 = selected.iter().position(|(n, _)| *n == "A0_w4_stitch");
        let idx_c2 = selected.iter().position(|(n, _)| *n == "C2_co16_k12");
        println!(
            "\n=== TRACK A [{}] (blks={}, raw={} B, rounds={}, cold={} MiB) ===",
            c.name, n_blks, raw_bytes, rounds, cold_mb
        );
        for (ai, &(aname, _)) in selected.iter().enumerate() {
            let m = median(&cpu_ms[ai]);
            let q = iqr_ratio(&cpu_ms[ai]);
            let v_flag = if q <= 0.08 { "V" } else { "X" };
            let vs_a0 = if let Some(bi) = idx_a0 {
                let (rm, lo, hi, w) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[bi]);
                format!("vsA0={rm:.4}x [{lo:.4},{hi:.4}] ({w}/{rounds})")
            } else {
                String::new()
            };
            let vs_c2 = if let Some(bi) = idx_c2 {
                let (rm, lo, hi, w) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[bi]);
                format!("vsC2={rm:.4}x [{lo:.4},{hi:.4}] ({w}/{rounds})")
            } else {
                String::new()
            };
            println!(
                "  {:20} med={:7.3}ms IQR={:.3} {}  {}  {}",
                aname, m, q, v_flag, vs_a0, vs_c2
            );
        }
    }
}

fn run_track_b(
    corpora: &[NamedCorpus],
    arms: &[String],
    rounds: usize,
    cold_mb: usize,
    guards_only: bool,
    tsv_path: Option<&str>,
) {
    let mut evict = vec![0u8; cold_mb * 1024 * 1024];
    let mut scratch = vec![0u8; 64 * 1024];
    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create tsv");
        writeln!(f, "corpus\tarm\tround\tcpu_ms\twall_ms\tbytes").unwrap();
        f
    });

    for c in corpora.iter().filter(|c| {
        if guards_only {
            !c.is_primary
        } else {
            c.is_primary
        }
    }) {
        for arm in arms {
            let n = run_arm_1t(arm, &c.bz2, &mut scratch);
            assert_eq!(n, c.raw_len);
        }
        let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        for r in 0..rounds {
            for step in 0..arms.len() {
                let ai = (r + step) % arms.len();
                let arm = &arms[ai];
                if !evict.is_empty() {
                    evict_l3(&mut evict, r * arms.len() + step);
                }
                let t0 = Instant::now();
                let c0 = thread_cpu_ns();
                let n = run_arm_1t(arm, &c.bz2, &mut scratch);
                let dc = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
                let dw = t0.elapsed().as_nanos() as f64 / 1e6;
                black_box(n);
                cpu_ms[ai].push(dc);
                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{}\t{}\t{}\t{:.4}\t{:.4}\t{}",
                        c.name, arm, r, dc, dw, c.raw_len
                    )
                    .unwrap();
                }
            }
        }
        let idx_c1 = arms.iter().position(|a| a == "C1_v2b");
        let idx_c2 = arms.iter().position(|a| a == "C2_co16_k12");
        println!(
            "\n=== TRACK B [{}] (raw={} B, rounds={}, cold={} MiB) ===",
            c.name, c.raw_len, rounds, cold_mb
        );
        for (ai, arm) in arms.iter().enumerate() {
            let m = median(&cpu_ms[ai]);
            let q = iqr_ratio(&cpu_ms[ai]);
            let v_flag = if q <= 0.08 { "V" } else { "X" };
            let mbs = (c.raw_len as f64 / 1e6) / (m / 1e3);
            let vs_c1 = if let Some(bi) = idx_c1 {
                let (rm, lo, hi, w) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[bi]);
                format!("vsC1={rm:.4}x [{lo:.4},{hi:.4}] ({w}/{rounds})")
            } else {
                String::new()
            };
            let vs_c2 = if let Some(bi) = idx_c2 {
                let (rm, lo, hi, w) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[bi]);
                format!("vsC2={rm:.4}x [{lo:.4},{hi:.4}] ({w}/{rounds})")
            } else {
                String::new()
            };
            println!(
                "  {:20} med={:7.3}ms ({:6.1} MB/s) IQR={:.3} {}  {}  {}",
                arm, m, mbs, q, v_flag, vs_c1, vs_c2
            );
        }
    }
}

/// Track C (M3): Apples-to-apples parallel pool benchmark (`t = threads`, identical `Vec<u8>`
/// output delivery + exact stream CRC32) measuring BOTH wall time and total process CPU time.
fn run_track_c(
    corpora: &[NamedCorpus],
    threads: usize,
    comp_arm: &str,
    rounds: usize,
    cold_mb: usize,
    tsv_path: Option<&str>,
) {
    let comp_cfg = find_arm(comp_arm).unwrap_or_else(|| panic!("unknown comp arm {comp_arm}"));
    let c1_cfg = OpenConfig::P1_V2B_W4;
    let c2_cfg = OpenConfig::with_cycle_walk(CycleWalkMode::C2_CO16_K12);

    let pool_arms: Vec<(&str, u8)> = vec![
        ("C0_ship_par", 0),
        ("B1_bar_v2b", 1),
        ("B2_bar_co16", 2),
        ("M3_ov_v2b", 3),
        ("M3_ov_co16", 4),
        ("M3_ov_comp", 5),
    ];

    let mut evict = vec![0u8; cold_mb * 1024 * 1024];
    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create tsv");
        writeln!(
            f,
            "corpus\tarm\tthreads\tround\twall_ms\tproc_cpu_ms\tbytes"
        )
        .unwrap();
        f
    });

    let exec_arm = |kind: u8, bz2: &Arc<[u8]>| -> usize {
        match kind {
            0 => {
                let out = decode_bzreader_vec(bz2, threads);
                let n = out.len();
                black_box(out);
                n
            }
            1 => {
                let (out, _) = decode_parallel_vec(
                    bz2,
                    threads,
                    BlockEngine::FusedStream(c1_cfg),
                    MagicFinder::SafeF4,
                )
                .expect("B1");
                let n = out.len();
                black_box(out);
                n
            }
            2 => {
                let (out, _) = decode_parallel_vec(
                    bz2,
                    threads,
                    BlockEngine::FusedStream(c2_cfg),
                    MagicFinder::SafeF4,
                )
                .expect("B2");
                let n = out.len();
                black_box(out);
                n
            }
            3 => {
                let (out, _) = decode_overlapping_vec(bz2, threads, c1_cfg).expect("M3 v2b");
                let n = out.len();
                black_box(out);
                n
            }
            4 => {
                let (out, _) = decode_overlapping_vec(bz2, threads, c2_cfg).expect("M3 co16");
                let n = out.len();
                black_box(out);
                n
            }
            _ => {
                let (out, _) = decode_overlapping_vec(bz2, threads, comp_cfg).expect("M3 comp");
                let n = out.len();
                black_box(out);
                n
            }
        }
    };

    for c in corpora.iter().filter(|c| c.is_primary) {
        for &(_, kind) in &pool_arms {
            assert_eq!(exec_arm(kind, &c.bz2), c.raw_len);
        }
        let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); pool_arms.len()];
        let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); pool_arms.len()];

        for r in 0..rounds {
            for step in 0..pool_arms.len() {
                let ai = (r + step) % pool_arms.len();
                let (aname, kind) = pool_arms[ai];
                if !evict.is_empty() {
                    evict_l3(&mut evict, r * pool_arms.len() + step);
                }
                let t0 = Instant::now();
                let p0 = process_cpu_ns();
                let n = exec_arm(kind, &c.bz2);
                let dp = process_cpu_ns().saturating_sub(p0) as f64 / 1e6;
                let dw = t0.elapsed().as_nanos() as f64 / 1e6;
                black_box(n);
                wall_ms[ai].push(dw);
                cpu_ms[ai].push(dp);
                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{}",
                        c.name, aname, threads, r, dw, dp, c.raw_len
                    )
                    .unwrap();
                }
            }
        }

        println!(
            "\n=== TRACK C [{}] (t={}, comp={}, raw={} B, rounds={}, cold={} MiB) ===",
            c.name, threads, comp_arm, c.raw_len, rounds, cold_mb
        );
        for (ai, &(aname, _)) in pool_arms.iter().enumerate() {
            let wm = median(&wall_ms[ai]);
            let wq = iqr_ratio(&wall_ms[ai]);
            let cm = median(&cpu_ms[ai]);
            let cq = iqr_ratio(&cpu_ms[ai]);
            let mbs = (c.raw_len as f64 / 1e6) / (wm / 1e3);
            let (rw_s, _, _, ww_s) = bootstrap_ratio_ci(&wall_ms[ai], &wall_ms[0]);
            let (rw_b1, _, _, ww_b1) = bootstrap_ratio_ci(&wall_ms[ai], &wall_ms[1]);
            let (rc_b1, _, _, wc_b1) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[1]);
            println!(
                "  {:14} wall={:6.2}ms ({:6.1} MB/s IQR={:.2}) cpu={:6.2}ms (IQR={:.2})  w/ship={:.3}x({}/{}) w/B1={:.3}x({}/{}) c/B1={:.3}x({}/{})",
                aname, wm, mbs, wq, cm, cq, rw_s, ww_s, rounds, rw_b1, ww_b1, rounds, rc_b1, wc_b1, rounds
            );
        }
    }
}

/// Physical transfer screen (composition-i9-transfer-screen): one corpus file, one thread count,
/// the named arms interleaved in a rotating order per round, one TSV row per decode. `threads == 1`
/// runs the 1T sink arms (`run_arm_1t`); `threads > 1` runs the Track C pool arms with identical
/// `Vec<u8>` delivery. `parity` decodes each arm once, untimed, and prints its output SHA-256.
fn screen_pool_vec(arm: &str, comp_arm: &str, bz2: &Arc<[u8]>, threads: usize) -> Vec<u8> {
    let c1_cfg = OpenConfig::P1_V2B_W4;
    let c2_cfg = OpenConfig::with_cycle_walk(CycleWalkMode::C2_CO16_K12);
    match arm {
        "C0_ship_par" => decode_bzreader_vec(bz2, threads),
        "B1_bar_v2b" => {
            decode_parallel_vec(
                bz2,
                threads,
                BlockEngine::FusedStream(c1_cfg),
                MagicFinder::SafeF4,
            )
            .expect("B1")
            .0
        }
        "B2_bar_co16" => {
            decode_parallel_vec(
                bz2,
                threads,
                BlockEngine::FusedStream(c2_cfg),
                MagicFinder::SafeF4,
            )
            .expect("B2")
            .0
        }
        "M3_ov_v2b" => {
            decode_overlapping_vec(bz2, threads, c1_cfg)
                .expect("M3 v2b")
                .0
        }
        "M3_ov_co16" => {
            decode_overlapping_vec(bz2, threads, c2_cfg)
                .expect("M3 co16")
                .0
        }
        "M3_ov_comp" => {
            let cfg = find_arm(comp_arm).unwrap_or_else(|| panic!("unknown comp arm {comp_arm}"));
            decode_overlapping_vec(bz2, threads, cfg)
                .expect("M3 comp")
                .0
        }
        other => panic!("unknown pool arm {other}"),
    }
}

fn screen_decode(
    arm: &str,
    comp_arm: &str,
    bz2: &Arc<[u8]>,
    threads: usize,
    scratch: &mut [u8],
) -> usize {
    if threads <= 1 {
        run_arm_1t(arm, bz2, scratch)
    } else {
        let out = screen_pool_vec(arm, comp_arm, bz2, threads);
        let n = out.len();
        black_box(out);
        n
    }
}

#[allow(clippy::too_many_arguments)]
fn run_screen(
    corpus_file: &str,
    corpus_name: &str,
    threads: usize,
    arms: &[String],
    comp_arm: &str,
    rounds: usize,
    cold_mb: usize,
    parity: bool,
    tsv_path: Option<&str>,
) {
    assert!(!arms.is_empty(), "--arms required");
    let bz2: Arc<[u8]> = Arc::from(
        fs::read(corpus_file)
            .expect("read corpus")
            .into_boxed_slice(),
    );
    let mut scratch = vec![0u8; 64 * 1024];
    if parity {
        for a in arms {
            let out = if threads <= 1 {
                if a == "P0_ship" {
                    decode_bzreader_vec(&bz2, 1)
                } else {
                    let cfg = find_arm(a).unwrap_or_else(|| panic!("unknown arm {a}"));
                    let mut v = Vec::new();
                    decode_seq_sink(&bz2, BlockEngine::FusedStream(cfg), |c| {
                        v.extend_from_slice(c)
                    })
                    .expect("decode_seq_sink");
                    v
                }
            } else {
                screen_pool_vec(a, comp_arm, &bz2, threads)
            };
            println!(
                "parity\t{corpus_name}\t{a}\t{threads}\t{}\t{}",
                out.len(),
                sha256_hex(&out)
            );
        }
        return;
    }
    let mut evict = vec![0u8; cold_mb * 1024 * 1024];
    let mut tsv: Box<dyn Write> = match tsv_path {
        Some(p) => Box::new(File::create(p).expect("create tsv")),
        None => Box::new(std::io::stdout()),
    };
    writeln!(
        tsv,
        "corpus\tarm\tthreads\tround\tslot\twall_ms\tproc_cpu_ms\tbytes"
    )
    .unwrap();
    // One untimed warm-up decode per arm.
    let mut expect = None;
    for a in arms {
        let n = screen_decode(a, comp_arm, &bz2, threads, &mut scratch);
        assert_eq!(*expect.get_or_insert(n), n, "arm {a} length differs");
    }
    for r in 0..rounds {
        for step in 0..arms.len() {
            let ai = (r + step) % arms.len();
            let a = &arms[ai];
            if !evict.is_empty() {
                evict_l3(&mut evict, r * arms.len() + step);
            }
            let t0 = Instant::now();
            let p0 = process_cpu_ns();
            let n = screen_decode(a, comp_arm, &bz2, threads, &mut scratch);
            let dp = process_cpu_ns().saturating_sub(p0) as f64 / 1e6;
            let dw = t0.elapsed().as_nanos() as f64 / 1e6;
            assert_eq!(Some(n), expect, "arm {a} length differs");
            writeln!(
                tsv,
                "{corpus_name}\t{a}\t{threads}\t{r}\t{step}\t{dw:.4}\t{dp:.4}\t{n}"
            )
            .unwrap();
        }
    }
    tsv.flush().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = String::from("verify");
    let mut extra_dir: Option<String> = None;
    let mut rounds = 11usize;
    let mut cold_mb = 0usize;
    let mut threads = 2usize;
    let mut arms: Vec<String> = Vec::new();
    let mut comp_arm = String::from("V_a64_k12_quad4");
    let mut tsv_out: Option<String> = None;
    let mut cg_file: Option<String> = None;
    let mut cg_arm = String::from("C1_v2b");
    let mut dump_dir: Option<String> = None;
    let mut corpus_file: Option<String> = None;
    let mut corpus_name = String::from("corpus");
    let mut parity = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--verify" => mode = "verify".into(),
            "--diag-anchors" => mode = "diag-anchors".into(),
            "--heap" => mode = "heap".into(),
            "--track-a" => mode = "track-a".into(),
            "--track-b" => mode = "track-b".into(),
            "--guards" => mode = "guards".into(),
            "--track-c" => mode = "track-c".into(),
            "--screen" => mode = "screen".into(),
            "--parity" => parity = true,
            "--corpus-file" => {
                i += 1;
                corpus_file = Some(args[i].clone());
            }
            "--corpus-name" => {
                i += 1;
                corpus_name = args[i].clone();
            }
            "--extra-dir" => {
                i += 1;
                extra_dir = Some(args[i].clone());
            }
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("rounds");
            }
            "--cold-mb" => {
                i += 1;
                cold_mb = args[i].parse().expect("cold-mb");
            }
            "--threads" => {
                i += 1;
                threads = args[i].parse().expect("threads");
            }
            "--arms" => {
                i += 1;
                arms = args[i].split(',').map(|s| s.to_string()).collect();
            }
            "--comp-arm" => {
                i += 1;
                comp_arm = args[i].clone();
            }
            "--tsv" => {
                i += 1;
                tsv_out = Some(args[i].clone());
            }
            "--dump-corpora" => {
                i += 1;
                mode = "dump-corpora".into();
                dump_dir = Some(args[i].clone());
            }
            "--callgrind-file" => {
                i += 1;
                mode = "callgrind-file".into();
                cg_file = Some(args[i].clone());
            }
            "--arm" => {
                i += 1;
                cg_arm = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    if mode == "callgrind-file" {
        let path = cg_file.expect("--callgrind-file path");
        let bz2: Arc<[u8]> = Arc::from(fs::read(&path).expect("read bz2").into_boxed_slice());
        let mut scratch = vec![0u8; 64 * 1024];
        let n = run_arm_1t(&cg_arm, &bz2, &mut scratch);
        println!("callgrind_done arm={cg_arm} bytes={n}");
        return;
    }

    if mode == "screen" {
        let path = corpus_file.expect("--corpus-file path");
        run_screen(
            &path,
            &corpus_name,
            threads,
            &arms,
            &comp_arm,
            rounds,
            cold_mb,
            parity,
            tsv_out.as_deref(),
        );
        return;
    }

    let corpora = load_all_corpora(extra_dir.as_deref());
    match mode.as_str() {
        "verify" => run_verify(&corpora),
        "diag-anchors" => run_diag_anchors(&corpora),
        "dump-corpora" => {
            let dir = dump_dir.expect("dump dir");
            fs::create_dir_all(&dir).expect("mkdir");
            for c in &corpora {
                let p = Path::new(&dir).join(format!("{}.bz2", c.name));
                fs::write(&p, &c.bz2).expect("write bz2");
                println!(
                    "dumped {} ({} bz2 B -> {} raw B, bz2_sha={}, raw_sha={})",
                    p.display(),
                    c.bz2.len(),
                    c.raw_len,
                    &c.bz2_sha256[..16],
                    &c.raw_sha256[..16]
                );
            }
        }
        "heap" => {
            let sel = if arms.is_empty() {
                vec![
                    "C1_v2b".into(),
                    "C2_co16_k12".into(),
                    "V_a64_k12_quad4".into(),
                    "V_a128_k12_quad4".into(),
                    "V_a64_k16_quad4".into(),
                    "V_a128_k16_quad4".into(),
                ]
            } else {
                arms
            };
            run_heap(&corpora, &sel);
        }
        "track-a" => run_track_a(&corpora, &arms, rounds, cold_mb, tsv_out.as_deref()),
        "track-b" => {
            let sel = if arms.is_empty() {
                vec![
                    "P0_ship".into(),
                    "C1_v2b".into(),
                    "C2_co16_k12".into(),
                    "M1_a64_k12_orig".into(),
                    "M2_a16_k12_dual2".into(),
                    "M2_a16_k12_quad4".into(),
                    "V_a64_k12_dual2".into(),
                    "V_a64_k12_quad4".into(),
                    "V_a128_k12_quad4".into(),
                    "V_a64_k16_quad4".into(),
                ]
            } else {
                arms
            };
            run_track_b(&corpora, &sel, rounds, cold_mb, false, tsv_out.as_deref());
        }
        "guards" => {
            let sel = if arms.is_empty() {
                vec![
                    "C1_v2b".into(),
                    "C2_co16_k12".into(),
                    "V_a64_k12_quad4".into(),
                    "V_a128_k12_quad4".into(),
                ]
            } else {
                arms
            };
            run_track_b(&corpora, &sel, rounds, cold_mb, true, tsv_out.as_deref());
        }
        "track-c" => run_track_c(
            &corpora,
            threads,
            &comp_arm,
            rounds,
            cold_mb,
            tsv_out.as_deref(),
        ),
        other => panic!("unknown mode {other}"),
    }
}
