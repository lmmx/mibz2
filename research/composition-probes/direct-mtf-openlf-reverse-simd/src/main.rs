//! Verification, census, heap-accounting, 1T/2T paired benchmark, and Callgrind driver for
//! `decoder-composition--direct-mtf-openlf-reverse-simd`.
//!
//! Safety note: `open_core/*`, `pipeline.rs`, and `fast_seg.rs` are `#![forbid(unsafe_code)]`;
//! `direct_mtf.rs` uses `#![deny(unsafe_op_in_unsafe_fn)]`; `main.rs` calls `clock_gettime`
//! strictly for nanosecond steal-free `CLOCK_THREAD_CPUTIME_ID` timing.

use direct_mtf_openlf_reverse_simd::open_core::{CycleSpec, LfBackend};
use direct_mtf_openlf_reverse_simd::pipeline::{
    decode_parallel_sink, decode_seq, decode_seq_sink, BlockEngine, MagicFinder,
};
use direct_mtf_openlf_reverse_simd::{find_arm, REGISTERED_ARMS};
use fused_scan_mtf::corpora::{build_corpora, sha256_hex};
use mibz2::BzReader;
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
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot.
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
    if arm == "C0_ship" {
        return decode_bzreader_sink(bz2, 1, scratch);
    }
    let engine = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
    let mut total = 0usize;
    decode_seq_sink(bz2, engine, |c| {
        total += c.len();
        if !c.is_empty() {
            black_box(c[0]);
        }
    })
    .expect("decode_seq_sink");
    total
}

fn run_arm_par(
    arm: &str,
    threads: usize,
    finder: MagicFinder,
    bz2: &Arc<[u8]>,
    scratch: &mut [u8],
) -> usize {
    if arm == "C0_ship" {
        return decode_bzreader_sink(bz2, threads, scratch);
    }
    let engine = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
    let mut total = 0usize;
    decode_parallel_sink(bz2, threads, engine, finder, |c| {
        total += c.len();
        if !c.is_empty() {
            black_box(c[0]);
        }
    })
    .expect("decode_parallel_sink");
    total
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
    let med = median(&s);
    if med <= 0.0 {
        0.0
    } else {
        (q3 - q1) / med
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64], seed: u64) -> (f64, f64, f64, usize) {
    assert_eq!(cand.len(), base.len());
    let n = cand.len();
    let ratios: Vec<f64> = cand.iter().zip(base).map(|(&c, &b)| c / b).collect();
    let med = median(&ratios);
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut meds = Vec::with_capacity(2000);
    let mut samp = vec![0.0; n];
    for _ in 0..2000 {
        for s in &mut samp {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((rng >> 33) as usize) % n;
            *s = ratios[idx];
        }
        meds.push(median(&samp));
    }
    meds.sort_by(|a, b| a.total_cmp(b));
    (med, meds[50], meds[1950], wins)
}

fn cmd_dump_bz2(extra_dir: Option<&str>, out_dir: &str) {
    fs::create_dir_all(out_dir).expect("mkdir dump dir");
    let corpora = load_all_corpora(extra_dir);
    for c in &corpora {
        let p = Path::new(out_dir).join(format!("{}.bz2", c.name));
        let mut f = File::create(&p).expect("create bz2");
        f.write_all(&c.bz2).expect("write bz2");
        println!(
            "DUMP\t{}\t{}\t{}\t{}",
            c.name,
            c.bz2.len(),
            c.raw_len,
            &c.bz2_sha256[..16]
        );
    }
}

fn cmd_verify(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    let mut checks = 0usize;
    let mut mismatches = 0usize;
    for c in &corpora {
        for arm in REGISTERED_ARMS {
            let (got, st) = decode_seq(&c.bz2, arm.engine).unwrap_or_else(|e| {
                panic!("1T failed on {} / {}: {:?}", c.name, arm.name, e);
            });
            let h = sha256_hex(&got);
            checks += 1;
            if got.len() != c.raw_len || h != c.raw_sha256 {
                eprintln!("MISMATCH 1T {} / {}", c.name, arm.name);
                mismatches += 1;
            }
            // Check zero-OutQ16 / zero-bwt_out invariant for CO-L1RC-LF on Open-only corpora
            let is_col1rc_lf = arm.name.starts_with("V2_")
                || arm.name.starts_with("V3_")
                || arm.name.starts_with("V4_")
                || arm.name.starts_with("V5_")
                || arm.name.starts_with("V6_");
            if c.is_primary
                && is_col1rc_lf
                && (st.peak_heap.outq_bytes != 0 || st.peak_heap.bwt_out_bytes != 0)
            {
                eprintln!(
                    "HEAP_INVARIANT_FAIL {} / {}: outq={} bwt={}",
                    c.name, arm.name, st.peak_heap.outq_bytes, st.peak_heap.bwt_out_bytes
                );
                mismatches += 1;
            }
        }
        // Differential AVX2 vs safe scalar MTF
        let (got_sc, _) = decode_seq(
            &c.bz2,
            BlockEngine::LfDirect {
                backend: LfBackend::CycleReverse(CycleSpec::K12_S32_16K),
                force_scalar: true,
            },
        )
        .expect("scalar LfDirect");
        checks += 1;
        if got_sc.len() != c.raw_len || sha256_hex(&got_sc) != c.raw_sha256 {
            eprintln!("MISMATCH SCALAR {}", c.name);
            mismatches += 1;
        }
        // Parallel 2T SafeF4 & Avx2 on key arms
        for arm_name in [
            "C1_fwd_v2b",
            "C3_fwd_dmtf_col1rc",
            "V4_lf_dmtf_co_k12_s32",
            "V5_lf_dmtf_co_k12_s64",
        ] {
            let eng = find_arm(arm_name).unwrap();
            for finder in [MagicFinder::SafeF4, MagicFinder::Avx2] {
                let mut par_out = Vec::with_capacity(c.raw_len);
                decode_parallel_sink(&c.bz2, 2, eng, finder, |ch| par_out.extend_from_slice(ch))
                    .unwrap_or_else(|e| {
                        panic!(
                            "2T failed {} / {} / {:?}: {:?}",
                            c.name, arm_name, finder, e
                        )
                    });
                checks += 1;
                if par_out.len() != c.raw_len || sha256_hex(&par_out) != c.raw_sha256 {
                    eprintln!("MISMATCH 2T {} / {} / {:?}", c.name, arm_name, finder);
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
    assert_eq!(mismatches, 0);
}

fn cmd_census(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    println!(
        "corpus\tarm\traw_bytes\tblocks\topen_dir\tcol_init\tcol_merge\tcol_replay\teff_K\tedges_KiB\tu16_KiB\toutq_KiB\twords_KiB\tarena_KiB\tbwt_KiB\ttotal_open_KiB"
    );
    let arms = [
        "C1_fwd_v2b",
        "C2_fwd_col1rc",
        "C3_fwd_dmtf_col1rc",
        "V0_lf_v2_backra",
        "V1_lf_dmtf_backra",
        "V2_lf_dmtf_co_k8_s16",
        "V3_lf_dmtf_co_k8_s32",
        "V4_lf_dmtf_co_k12_s32",
        "V5_lf_dmtf_co_k12_s64",
        "V6_lf_dmtf_co_k12_s32_s8",
    ];
    for c in &corpora {
        for arm_name in arms {
            let eng = find_arm(arm_name).unwrap();
            let st = decode_seq_sink(&c.bz2, eng, |ch| {
                if !ch.is_empty() {
                    black_box(ch[0]);
                }
            })
            .expect("census decode");
            let h = st.peak_heap;
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                c.name,
                arm_name,
                c.raw_len,
                st.real_blocks,
                st.routes.blocks_open_direct + st.routes.blocks_open_maxruns,
                st.routes.blocks_col_initial,
                st.routes.blocks_col_chimeric_merge,
                st.routes.blocks_col_replay,
                st.cycle_tel.eff_k(),
                h.edges_bytes as f64 / 1024.0,
                h.u16_buf_bytes as f64 / 1024.0,
                h.outq_bytes as f64 / 1024.0,
                h.words_bytes as f64 / 1024.0,
                h.walk_arena_bytes as f64 / 1024.0,
                h.bwt_out_bytes as f64 / 1024.0,
                h.total_bytes() as f64 / 1024.0,
            );
        }
    }
}

fn cmd_bench_1t(
    extra_dir: Option<&str>,
    rounds: usize,
    cold_mb: usize,
    only_guards: bool,
    arms_csv: &str,
) {
    let corpora = load_all_corpora(extra_dir);
    let arms: Vec<&str> = arms_csv
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let mut evict = vec![0u8; cold_mb * 1024 * 1024];
    let mut scratch = vec![0u8; 64 * 1024];

    println!(
        "corpus\tarm\traw_bytes\tmed_ms\tiqr_med\tvalid\tgbps\tvs_C1\tci_C1_lo\tci_C1_hi\twins_C1\tvs_C2\tci_C2_lo\tci_C2_hi\twins_C2\tvs_C3\tci_C3_lo\tci_C3_hi\twins_C3"
    );
    for c in &corpora {
        if only_guards && c.is_primary {
            continue;
        }
        if !only_guards && !c.is_primary {
            continue;
        }
        // Warmup
        for &a in &arms {
            let n = run_arm_1t(a, &c.bz2, &mut scratch);
            assert_eq!(n, c.raw_len);
        }
        let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        for r in 0..rounds {
            for step in 0..arms.len() {
                let idx = (r + step) % arms.len();
                if cold_mb > 0 {
                    evict_l3(&mut evict, r * 31 + idx);
                }
                let t0 = thread_cpu_ns();
                let n = run_arm_1t(arms[idx], &c.bz2, &mut scratch);
                let dt = thread_cpu_ns().saturating_sub(t0) as f64 / 1e6;
                assert_eq!(n, c.raw_len);
                times[idx].push(dt);
            }
        }
        let idx_c1 = arms.iter().position(|&a| a == "C1_fwd_v2b");
        let idx_c2 = arms.iter().position(|&a| a == "C2_fwd_col1rc");
        let idx_c3 = arms.iter().position(|&a| a == "C3_fwd_dmtf_col1rc");
        for (i, &arm) in arms.iter().enumerate() {
            let med = median(&times[i]);
            let iqr = iqr_over_med(&times[i]);
            let valid = if iqr <= 0.08 { "V" } else { "X" };
            let gbps = (c.raw_len as f64) / (med * 1e6);
            let (r1, l1, h1, w1) = idx_c1
                .map(|b| bootstrap_ratio_ci(&times[i], &times[b], 101 + i as u64))
                .unwrap_or((1.0, 1.0, 1.0, 0));
            let (r2, l2, h2, w2) = idx_c2
                .map(|b| bootstrap_ratio_ci(&times[i], &times[b], 202 + i as u64))
                .unwrap_or((1.0, 1.0, 1.0, 0));
            let (r3, l3, h3, w3) = idx_c3
                .map(|b| bootstrap_ratio_ci(&times[i], &times[b], 303 + i as u64))
                .unwrap_or((1.0, 1.0, 1.0, 0));
            println!(
                "{}\t{}\t{}\t{:.3}\t{:.4}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{:.4}\t{:.4}\t{}/{}",
                c.name, arm, c.raw_len, med, iqr, valid, gbps,
                r1, l1, h1, w1, rounds,
                r2, l2, h2, w2, rounds,
                r3, l3, h3, w3, rounds,
            );
        }
    }
}

fn cmd_bench_par2(extra_dir: Option<&str>, rounds: usize, cold_mb: usize, arms_csv: &str) {
    let corpora = load_all_corpora(extra_dir);
    let arms: Vec<&str> = arms_csv
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let mut evict = vec![0u8; cold_mb * 1024 * 1024];
    let mut scratch = vec![0u8; 64 * 1024];

    println!("corpus\tfinder\tarm\traw_bytes\tmed_wall_ms\tiqr_med\tgbps\tvs_ship\tvs_C1\tvs_C3");
    for finder in [MagicFinder::SafeF4, MagicFinder::Avx2] {
        let fname = match finder {
            MagicFinder::SafeF4 => "SafeF4",
            MagicFinder::Avx2 => "Avx2",
        };
        for c in &corpora {
            if !c.is_primary {
                continue;
            }
            for &a in &arms {
                let n = run_arm_par(a, 2, finder, &c.bz2, &mut scratch);
                assert_eq!(n, c.raw_len);
            }
            let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            for r in 0..rounds {
                for step in 0..arms.len() {
                    let idx = (r + step) % arms.len();
                    if cold_mb > 0 {
                        evict_l3(&mut evict, r * 37 + idx);
                    }
                    let t0 = Instant::now();
                    let n = run_arm_par(arms[idx], 2, finder, &c.bz2, &mut scratch);
                    let dt = t0.elapsed().as_nanos() as f64 / 1e6;
                    assert_eq!(n, c.raw_len);
                    times[idx].push(dt);
                }
            }
            let idx_ship = arms.iter().position(|&a| a == "C0_ship");
            let idx_c1 = arms.iter().position(|&a| a == "C1_fwd_v2b");
            let idx_c3 = arms.iter().position(|&a| a == "C3_fwd_dmtf_col1rc");
            for (i, &arm) in arms.iter().enumerate() {
                let med = median(&times[i]);
                let iqr = iqr_over_med(&times[i]);
                let gbps = (c.raw_len as f64) / (med * 1e6);
                let rs = idx_ship
                    .map(|b| {
                        median(
                            &times[i]
                                .iter()
                                .zip(&times[b])
                                .map(|(&x, &y)| x / y)
                                .collect::<Vec<_>>(),
                        )
                    })
                    .unwrap_or(1.0);
                let r1 = idx_c1
                    .map(|b| {
                        median(
                            &times[i]
                                .iter()
                                .zip(&times[b])
                                .map(|(&x, &y)| x / y)
                                .collect::<Vec<_>>(),
                        )
                    })
                    .unwrap_or(1.0);
                let r3 = idx_c3
                    .map(|b| {
                        median(
                            &times[i]
                                .iter()
                                .zip(&times[b])
                                .map(|(&x, &y)| x / y)
                                .collect::<Vec<_>>(),
                        )
                    })
                    .unwrap_or(1.0);
                println!(
                    "{}\t{}\t{}\t{}\t{:.3}\t{:.4}\t{:.3}\t{:.4}\t{:.4}\t{:.4}",
                    c.name, fname, arm, c.raw_len, med, iqr, gbps, rs, r1, r3
                );
            }
        }
    }
}

fn cmd_callgrind_file(path: &str, arm: &str) {
    let bz2 = fs::read(path).expect("read bz2");
    let mut scratch = vec![0u8; 64 * 1024];
    let n = run_arm_1t(arm, &Arc::from(bz2.into_boxed_slice()), &mut scratch);
    black_box(n);
}

/// Physical transfer screen (composition-i9-transfer-screen): one corpus file, one thread count,
/// the named arms interleaved in a rotating order per round, one TSV row per decode. `threads == 1`
/// runs the 1T sink arms (`run_arm_1t`); `threads > 1` runs `run_arm_par` with the SafeF4 finder
/// (the #2392 2T default). `parity` decodes each arm once, untimed, and prints its output SHA-256.
fn screen_decode(arm: &str, bz2: &Arc<[u8]>, threads: usize, scratch: &mut [u8]) -> usize {
    if threads <= 1 {
        run_arm_1t(arm, bz2, scratch)
    } else {
        run_arm_par(arm, threads, MagicFinder::SafeF4, bz2, scratch)
    }
}

fn screen_collect(arm: &str, bz2: &Arc<[u8]>, threads: usize) -> Vec<u8> {
    if arm == "C0_ship" {
        let cur = std::io::Cursor::new(Arc::clone(bz2));
        let mut r = if threads <= 1 {
            BzReader::new(cur)
        } else {
            BzReader::parallel(cur, threads)
        };
        let mut v = Vec::new();
        r.read_to_end(&mut v).expect("BzReader read_to_end");
        return v;
    }
    let engine = find_arm(arm).unwrap_or_else(|| panic!("unknown arm {arm}"));
    let mut v = Vec::new();
    if threads <= 1 {
        decode_seq_sink(bz2, engine, |c| v.extend_from_slice(c)).expect("decode_seq_sink");
    } else {
        decode_parallel_sink(bz2, threads, engine, MagicFinder::SafeF4, |c| {
            v.extend_from_slice(c)
        })
        .expect("decode_parallel_sink");
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn cmd_screen(
    corpus_file: &str,
    corpus_name: &str,
    threads: usize,
    arms_csv: &str,
    rounds: usize,
    cold_mb: usize,
    parity: bool,
    tsv_path: Option<&str>,
) {
    let arms: Vec<&str> = arms_csv
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let bz2: Arc<[u8]> = Arc::from(
        fs::read(corpus_file)
            .expect("read corpus")
            .into_boxed_slice(),
    );
    let mut scratch = vec![0u8; 64 * 1024];
    if parity {
        for &a in &arms {
            let out = screen_collect(a, &bz2, threads);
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
    let mut expect = None;
    for &a in &arms {
        let n = screen_decode(a, &bz2, threads, &mut scratch);
        assert_eq!(*expect.get_or_insert(n), n, "arm {a} length differs");
    }
    for r in 0..rounds {
        for step in 0..arms.len() {
            let ai = (r + step) % arms.len();
            let a = arms[ai];
            if cold_mb > 0 {
                evict_l3(&mut evict, r * arms.len() + step);
            }
            let t0 = Instant::now();
            let n = screen_decode(a, &bz2, threads, &mut scratch);
            let dw = t0.elapsed().as_nanos() as f64 / 1e6;
            assert_eq!(Some(n), expect, "arm {a} length differs");
            // Process CPU is not sampled by this probe (no clock in its safe main path): NaN.
            writeln!(
                tsv,
                "{corpus_name}\t{a}\t{threads}\t{r}\t{step}\t{dw:.4}\tnan\t{n}"
            )
            .unwrap();
        }
    }
    tsv.flush().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut extra_dir: Option<String> = None;
    let mut rounds = 11usize;
    let mut cold_mb = 64usize;
    let mut arms_csv = String::from(
        "C0_ship,C1_fwd_v2b,C2_fwd_col1rc,C3_fwd_dmtf_col1rc,V0_lf_v2_backra,V1_lf_dmtf_backra,V2_lf_dmtf_co_k8_s16,V3_lf_dmtf_co_k8_s32,V4_lf_dmtf_co_k12_s32,V5_lf_dmtf_co_k12_s64,V6_lf_dmtf_co_k12_s32_s8",
    );
    let mut mode = String::from("verify");
    let mut cg_file = String::new();
    let mut cg_arm = String::from("V4_lf_dmtf_co_k12_s32");
    let mut dump_dir = String::new();
    let mut corpus_file = String::new();
    let mut corpus_name = String::from("corpus");
    let mut threads = 2usize;
    let mut parity = false;
    let mut tsv_out: Option<String> = None;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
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
            "--arms" => {
                i += 1;
                arms_csv = args[i].clone();
            }
            "--verify" => mode = "verify".into(),
            "--census" => mode = "census".into(),
            "--bench-1t" => mode = "bench-1t".into(),
            "--bench-guards" => mode = "bench-guards".into(),
            "--bench-par2" => mode = "bench-par2".into(),
            "--screen" => mode = "screen".into(),
            "--parity" => parity = true,
            "--corpus-file" => {
                i += 1;
                corpus_file = args[i].clone();
            }
            "--corpus-name" => {
                i += 1;
                corpus_name = args[i].clone();
            }
            "--threads" => {
                i += 1;
                threads = args[i].parse().expect("threads");
            }
            "--tsv" => {
                i += 1;
                tsv_out = Some(args[i].clone());
            }
            "--dump-bz2" => {
                mode = "dump-bz2".into();
                i += 1;
                dump_dir = args[i].clone();
            }
            "--callgrind-file" => {
                mode = "callgrind".into();
                i += 1;
                cg_file = args[i].clone();
            }
            "--arm" => {
                i += 1;
                cg_arm = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    match mode.as_str() {
        "verify" => cmd_verify(extra_dir.as_deref()),
        "census" => cmd_census(extra_dir.as_deref()),
        "bench-1t" => cmd_bench_1t(extra_dir.as_deref(), rounds, cold_mb, false, &arms_csv),
        "bench-guards" => cmd_bench_1t(extra_dir.as_deref(), rounds, cold_mb, true, &arms_csv),
        "bench-par2" => cmd_bench_par2(extra_dir.as_deref(), rounds, cold_mb, &arms_csv),
        "dump-bz2" => cmd_dump_bz2(extra_dir.as_deref(), &dump_dir),
        "callgrind" => cmd_callgrind_file(&cg_file, &cg_arm),
        "screen" => cmd_screen(
            &corpus_file,
            &corpus_name,
            threads,
            &arms_csv,
            rounds,
            cold_mb,
            parity,
            tsv_out.as_deref(),
        ),
        _ => unreachable!(),
    }
}
