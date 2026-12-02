//! Benchmark, Track A/B ablation, verification, heap-accounting, and Callgrind driver for
//! `decoder-composition--cycle-ordered-slab-simd-open`.
//! Note: the entire decoder library (`lib.rs`, `open_core/*`, `stream_open.rs`, `pipeline.rs`,
//! `fast_seg.rs`) is `#![forbid(unsafe_code)]`; `main.rs` calls `clock_gettime` only for
//! nanosecond steal-free thread CPU timing (avoiding Linux `HZ=250` 4 ms `schedstat` quantization).

use cycle_ordered_slab_simd_open::open_core::Kernel;
use cycle_ordered_slab_simd_open::pipeline::{
    decode_parallel_sink, decode_seq_sink, prepare_open_blocks, BlockEngine, MagicFinder,
};
use cycle_ordered_slab_simd_open::{find_arm, REGISTERED_ARMS, TRACK_A_ARMS};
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
    if arm == "P0_ship" {
        let n = decode_bzreader_sink(bz2, 1, scratch);
        return (n, 0);
    }
    let engine = if arm == "C0_unfused" {
        BlockEngine::UnfusedOpen
    } else {
        let cfg = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
        BlockEngine::FusedStream(cfg)
    };
    let mut total = 0usize;
    let st = decode_seq_sink(bz2, engine, |c| {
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
    let n = s.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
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
    if m <= 0.0 {
        0.0
    } else {
        (q3 - q1) / m
    }
}

fn t_crit_95(df: usize) -> f64 {
    match df {
        1 => 12.706,
        2 => 4.303,
        3 => 3.182,
        4 => 2.776,
        5 => 2.571,
        6 => 2.447,
        7 => 2.365,
        8 => 2.306,
        9 => 2.262,
        10 => 2.228,
        11 => 2.201,
        12 => 2.179,
        14 => 2.145,
        15 => 2.131,
        _ => 2.045,
    }
}

fn paired_gm_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    assert_eq!(cand.len(), base.len());
    let n = cand.len();
    let mut logs = Vec::with_capacity(n);
    let mut wins = 0usize;
    for (&c, &b) in cand.iter().zip(base.iter()) {
        if c < b {
            wins += 1;
        }
        logs.push((c / b).ln());
    }
    let mean = logs.iter().sum::<f64>() / (n as f64);
    let var = if n > 1 {
        logs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / ((n - 1) as f64)
    } else {
        0.0
    };
    let se = (var / (n as f64)).sqrt();
    let half = t_crit_95(n.saturating_sub(1)) * se;
    (mean.exp(), (mean - half).exp(), (mean + half).exp(), wins)
}

fn run_verify(corpora: &[NamedCorpus]) {
    let kernels = Kernels::detect();
    let mut checks = 0usize;
    for c in corpora {
        for &(arm, cfg) in REGISTERED_ARMS {
            let mut out = Vec::with_capacity(c.raw_len);
            let st = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), |chunk| {
                out.extend_from_slice(chunk);
            })
            .unwrap_or_else(|e| panic!("verify failed: {} {arm}: {e:?}", c.name));
            assert_eq!(out.len(), c.raw_len, "{} {arm} len mismatch", c.name);
            assert_eq!(
                sha256_hex(&out),
                c.raw_sha256,
                "{} {arm} sha256 mismatch",
                c.name
            );
            if cfg.is_cycle_fused() {
                assert_eq!(st.peak_heap.lanes_bytes, 0);
            }
            checks += 1;
        }
        if c.is_primary {
            let blocks = prepare_open_blocks(&c.bz2).expect("prepare_open_blocks");
            let mut k = Kernel::default();
            let mut bwt = Vec::new();
            let mut out = Vec::new();
            for blk in &blocks {
                for &(aname, cm) in TRACK_A_ARMS {
                    let mut bc = blk.clone();
                    let crc = k
                        .run_prepared_ablation(&mut bc, cm, &mut bwt, &mut out, kernels)
                        .unwrap_or_else(|e| panic!("trackA {} {aname}: {e:?}", c.name));
                    assert_eq!(crc, blk.stored_crc, "trackA {} {aname} crc", c.name);
                    checks += 1;
                }
            }
        }
    }
    println!(
        "VERIFY_PASS: 0 mismatches across {} corpora ({checks} checks)",
        corpora.len()
    );
    for c in corpora {
        println!(
            "CORPUS\t{}\t{}\t{}\t{}\t{}",
            c.name,
            if c.is_primary { "primary" } else { "guard" },
            c.raw_len,
            c.bz2_sha256,
            c.raw_sha256
        );
    }
}

fn run_heap(corpora: &[NamedCorpus], arms: &[String]) {
    println!("corpus\tarm\topen_blks\ttotal_kib\twalk_bwt_kib\tlanes_kib\ttape_arena_kib\ttape_only_kib\tbwt_out_kib\tedges_kib\tspill_kib\tvmhwm_kib");
    for c in corpora.iter().filter(|c| c.is_primary) {
        for arm in arms {
            let cfg = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
            let mut total = 0usize;
            let st = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), |chunk| {
                total += chunk.len();
                if !chunk.is_empty() {
                    black_box(chunk[0]);
                }
            })
            .expect("heap run");
            assert_eq!(total, c.raw_len);
            let h = st.peak_heap;
            println!(
                "{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}",
                c.name,
                arm,
                st.routes.blocks_open_streamed + st.routes.blocks_open_maxruns,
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

fn run_track_a(corpora: &[NamedCorpus], rounds: usize, cold_mb: usize, tsv_path: Option<&str>) {
    let kernels = Kernels::detect();
    let mut thrash = if cold_mb > 0 {
        vec![1u8; cold_mb * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create tsv");
        writeln!(f, "corpus\tregime\tarm\tround\tcpu_ms\tblocks\traw_bytes").unwrap();
        f
    });
    let regime = if cold_mb > 0 {
        format!("COLD{cold_mb}M")
    } else {
        "WARM".to_string()
    };

    println!("\n=== TRACK A: ISOLATED WALK + RLE1 + CRC32 ABLATION ({regime}, n={rounds}) ===");
    println!("corpus\tarm\tmed_ms\tiqr_med\tvalid\tgm_vs_A0\tci_lo\tci_hi\twins\tgm_vs_A1");

    for c in corpora.iter().filter(|c| c.is_primary) {
        let mut blocks = prepare_open_blocks(&c.bz2).expect("prepare_open_blocks");
        let n_blks = blocks.len();
        let total_raw: usize = blocks.iter().map(|b| b.n).sum();
        let n_arms = TRACK_A_ARMS.len();
        let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];

        // Warmup 1 pass per arm.
        let mut k = Kernel::default();
        let mut bwt = Vec::new();
        let mut out = Vec::new();
        for &(_, cm) in TRACK_A_ARMS {
            for blk in &mut blocks {
                let crc = k
                    .run_prepared_ablation(blk, cm, &mut bwt, &mut out, kernels)
                    .expect("warmup");
                assert_eq!(crc, blk.stored_crc);
            }
        }

        for r in 0..rounds {
            for step in 0..n_arms {
                let idx = (step + r) % n_arms;
                let (aname, cm) = TRACK_A_ARMS[idx];
                if !thrash.is_empty() {
                    evict_l3(&mut thrash, r * n_arms + step);
                }
                let t0 = thread_cpu_ns();
                let mut acc = 0u64;
                for blk in &mut blocks {
                    let crc = k
                        .run_prepared_ablation(blk, cm, &mut bwt, &mut out, kernels)
                        .expect("trackA");
                    debug_assert_eq!(crc, blk.stored_crc);
                    acc ^= u64::from(crc) ^ (out.len() as u64);
                }
                let dt_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
                black_box(acc);
                times[idx].push(dt_ms);
                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{}\t{}\t{}\t{}\t{:.6}\t{}\t{}",
                        c.name, regime, aname, r, dt_ms, n_blks, total_raw
                    )
                    .unwrap();
                }
            }
        }

        let base_a0 = &times[0];
        let base_a1 = &times[1];
        for (idx, &(aname, _)) in TRACK_A_ARMS.iter().enumerate() {
            let med = median(&times[idx]);
            let iqr = iqr_over_med(&times[idx]);
            let valid = if iqr <= 0.08 { "V" } else { "X" };
            let (gm0, lo0, hi0, w0) = paired_gm_ci(&times[idx], base_a0);
            let (gm1, _, _, _) = paired_gm_ci(&times[idx], base_a1);
            println!(
                "{}\t{}\t{:.3}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}",
                c.name, aname, med, iqr, valid, gm0, lo0, hi0, w0, rounds, gm1
            );
        }
    }
}

fn run_track_b(
    corpora: &[NamedCorpus],
    arms: &[String],
    rounds: usize,
    cold_mb: usize,
    only_primary: bool,
    only_guards: bool,
    tsv_path: Option<&str>,
) {
    let mut thrash = if cold_mb > 0 {
        vec![1u8; cold_mb * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut scratch = vec![0u8; 64 * 1024];
    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create tsv");
        writeln!(f, "corpus\tregime\tarm\tround\tcpu_ms\traw_bytes").unwrap();
        f
    });
    let regime = if cold_mb > 0 {
        format!("COLD{cold_mb}M")
    } else {
        "WARM".to_string()
    };

    let base_idx = arms.iter().position(|a| a == "P1_v2b_w4").unwrap_or(0);

    println!(
        "\n=== TRACK B: FULL END-TO-END 1T STEAL-FREE CPU ({regime}, n={rounds}, base={}) ===",
        arms[base_idx]
    );
    println!("corpus\tarm\tmed_ms\tmb_s\tiqr_med\tvalid\tgm_vs_base\tci_lo\tci_hi\twins");

    for c in corpora {
        if only_primary && !c.is_primary {
            continue;
        }
        if only_guards && c.is_primary {
            continue;
        }
        let n_arms = arms.len();
        let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];

        // Warmup 1 pass per arm.
        for arm in arms {
            let (n, _) = run_arm_1t(arm, &c.bz2, &mut scratch);
            assert_eq!(n, c.raw_len);
        }

        for r in 0..rounds {
            for step in 0..n_arms {
                let idx = (step + r) % n_arms;
                let arm = &arms[idx];
                if !thrash.is_empty() {
                    evict_l3(&mut thrash, r * n_arms + step);
                }
                let t0 = thread_cpu_ns();
                let (n, _) = run_arm_1t(arm, &c.bz2, &mut scratch);
                let dt_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
                assert_eq!(n, c.raw_len);
                times[idx].push(dt_ms);
                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{}\t{}\t{}\t{}\t{:.6}\t{}",
                        c.name, regime, arm, r, dt_ms, c.raw_len
                    )
                    .unwrap();
                }
            }
        }

        let base = &times[base_idx];
        for (idx, arm) in arms.iter().enumerate() {
            let med = median(&times[idx]);
            let mb_s = (c.raw_len as f64 / 1e6) / (med / 1000.0);
            let iqr = iqr_over_med(&times[idx]);
            let valid = if iqr <= 0.08 { "V" } else { "X" };
            let (gm, lo, hi, wins) = paired_gm_ci(&times[idx], base);
            println!(
                "{}\t{}\t{:.3}\t{:.1}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}/{}",
                c.name, arm, med, mb_s, iqr, valid, gm, lo, hi, wins, rounds
            );
        }
    }
}

fn run_parallel_2t(corpora: &[NamedCorpus], arms: &[String], rounds: usize) {
    let mut scratch = vec![0u8; 64 * 1024];
    println!("\n=== TRACK B2: PARALLEL 2T SINK WALL (SafeF4, n={rounds}) ===");
    println!("corpus\tarm\tmed_ms\tmb_s\tiqr_med\tgm_vs_P1\tci_lo\tci_hi\twins");
    let p1_idx = arms.iter().position(|a| a == "P1_v2b_w4").unwrap_or(0);
    for c in corpora.iter().filter(|c| c.is_primary) {
        let n_arms = arms.len();
        let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
        for r in 0..rounds {
            for step in 0..n_arms {
                let idx = (step + r) % n_arms;
                let arm = &arms[idx];
                let t0 = Instant::now();
                if arm == "P0_ship" {
                    let n = decode_bzreader_sink(&c.bz2, 2, &mut scratch);
                    assert_eq!(n, c.raw_len);
                } else {
                    let cfg = find_arm(arm).expect("arm");
                    let mut tot = 0usize;
                    decode_parallel_sink(
                        &c.bz2,
                        2,
                        BlockEngine::FusedStream(cfg),
                        MagicFinder::SafeF4,
                        |chunk| {
                            tot += chunk.len();
                            if !chunk.is_empty() {
                                black_box(chunk[0]);
                            }
                        },
                    )
                    .expect("par2");
                    assert_eq!(tot, c.raw_len);
                }
                times[idx].push(t0.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let base = &times[p1_idx];
        for (idx, arm) in arms.iter().enumerate() {
            let med = median(&times[idx]);
            let mb_s = (c.raw_len as f64 / 1e6) / (med / 1000.0);
            let iqr = iqr_over_med(&times[idx]);
            let (gm, lo, hi, wins) = paired_gm_ci(&times[idx], base);
            println!(
                "{}\t{}\t{:.3}\t{:.1}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}/{}",
                c.name, arm, med, mb_s, iqr, gm, lo, hi, wins, rounds
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut mode = String::from("verify");
    let mut extra_dir: Option<String> = None;
    let mut dump_dir: Option<String> = None;
    let mut cg_file: Option<String> = None;
    let mut rounds = 11usize;
    let mut cold_mb = 64usize;
    let mut corpus_filter: Option<String> = None;
    let mut arm_filter: Option<String> = None;
    let mut arms_arg: Option<String> = None;
    let mut tsv_out: Option<String> = None;
    let mut only_primary = false;
    let mut only_guards = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--verify" => mode = "verify".into(),
            "--heap" => mode = "heap".into(),
            "--track-a" => mode = "track-a".into(),
            "--track-b" => mode = "track-b".into(),
            "--par2" => mode = "par2".into(),
            "--callgrind" => mode = "callgrind".into(),
            "--dump-bz2" => {
                mode = "dump-bz2".into();
                i += 1;
                dump_dir = Some(args[i].clone());
            }
            "--callgrind-file" => {
                mode = "callgrind-file".into();
                i += 1;
                cg_file = Some(args[i].clone());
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
            "--corpus" => {
                i += 1;
                corpus_filter = Some(args[i].clone());
            }
            "--arm" => {
                i += 1;
                arm_filter = Some(args[i].clone());
            }
            "--arms" => {
                i += 1;
                arms_arg = Some(args[i].clone());
            }
            "--tsv" => {
                i += 1;
                tsv_out = Some(args[i].clone());
            }
            "--primary" => only_primary = true,
            "--guards" => only_guards = true,
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    if mode == "callgrind-file" {
        let path = cg_file.expect("--callgrind-file path required");
        let aname = arm_filter.expect("--arm required");
        let bytes = fs::read(&path).expect("read bz2 file");
        let bz2: Arc<[u8]> = Arc::from(bytes.into_boxed_slice());
        let mut scratch = vec![0u8; 64 * 1024];
        let (n, _) = run_arm_1t(&aname, &bz2, &mut scratch);
        println!("CG_DONE\t{path}\t{aname}\t{n}");
        return;
    }

    let corpora = load_all_corpora(extra_dir.as_deref());
    if mode == "dump-bz2" {
        let dir = dump_dir.expect("--dump-bz2 dir required");
        fs::create_dir_all(&dir).expect("mkdir dump-bz2");
        for c in corpora.iter().filter(|c| c.is_primary) {
            let p = Path::new(&dir).join(format!("{}.bz2", c.name));
            if !p.exists() {
                fs::write(&p, &c.bz2).expect("write bz2");
            }
            println!("DUMPED\t{}\t{}\t{}", c.name, c.raw_len, p.display());
        }
        return;
    }
    let default_arms: Vec<String> = vec![
        "P0_ship".into(),
        "P1_v2b_w4".into(),
        "A1_d8_stitch".into(),
        "P2_co4_s8".into(),
        "P2_co8_s4".into(),
        "P2_co8_s8".into(),
        "P2_co8_s16".into(),
        "P2_co12_s8".into(),
        "P2_co12_s16".into(),
    ];
    let arms: Vec<String> = match arms_arg {
        Some(s) => s.split(',').map(|x| x.trim().to_string()).collect(),
        None => default_arms,
    };

    match mode.as_str() {
        "verify" => run_verify(&corpora),
        "heap" => {
            let h_arms: Vec<String> = arms
                .into_iter()
                .filter(|a| a != "P0_ship" && a != "C0_unfused")
                .collect();
            run_heap(&corpora, &h_arms);
        }
        "track-a" => run_track_a(&corpora, rounds, cold_mb, tsv_out.as_deref()),
        "track-b" => run_track_b(
            &corpora,
            &arms,
            rounds,
            cold_mb,
            only_primary,
            only_guards,
            tsv_out.as_deref(),
        ),
        "par2" => run_parallel_2t(&corpora, &arms, rounds),
        "callgrind" => {
            let cname = corpus_filter.expect("--corpus required");
            let aname = arm_filter.expect("--arm required");
            let c = corpora
                .iter()
                .find(|x| x.name == cname)
                .unwrap_or_else(|| panic!("corpus {cname} not found"));
            let mut scratch = vec![0u8; 64 * 1024];
            let (n, _) = run_arm_1t(&aname, &c.bz2, &mut scratch);
            assert_eq!(n, c.raw_len);
            println!("CG_DONE\t{cname}\t{aname}\t{n}");
        }
        _ => unreachable!(),
    }
}
