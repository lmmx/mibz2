//! Benchmark, verification, census, peak-memory, and Callgrind driver for
//! `decoder-composition--blockpair-fused-open-scan`.

use blockpair_fused_open_scan::pipeline::{
    census_stream, decode_parallel_sink, decode_seq_sink, Arm, DecodeStats, MagicFinder,
};
use blockpair_fused_open_scan::{parse_arm, ALL_NEW_ARMS};
use fused_scan_mtf::corpora::{build_corpora, sha256_hex};
use mibz2::BzReader;
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use wide_overlaid_pipelined_open::pipeline::{
    decode_parallel_sink as v2b_decode_parallel_sink, decode_seq_sink as v2b_decode_seq_sink,
    BlockEngine as V2bEngine, MagicFinder as V2bFinder,
};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BenchArm {
    C0Ship,
    C0V2b,
    New(Arm),
}

impl BenchArm {
    fn name(self) -> &'static str {
        match self {
            BenchArm::C0Ship => "C0_ship",
            BenchArm::C0V2b => "C0_v2b",
            BenchArm::New(a) => a.name(),
        }
    }
}

const ALL_BENCH_ARMS: &[BenchArm] = &[
    BenchArm::C0Ship,
    BenchArm::C0V2b,
    BenchArm::New(Arm::A1StreamFix),
    BenchArm::New(Arm::A2BpU32Stream),
    BenchArm::New(Arm::A3BpHybridU16),
    BenchArm::New(Arm::A4BpU8Staged),
];

fn parse_bench_arm(name: &str) -> Option<BenchArm> {
    match name {
        "C0_ship" => Some(BenchArm::C0Ship),
        "C0_v2b" => Some(BenchArm::C0V2b),
        other => parse_arm(other).map(BenchArm::New),
    }
}

fn run_arm_seq(
    arm: BenchArm,
    bz2: &[u8],
    l1_gate: u8,
    finder: MagicFinder,
    sink: &mut impl FnMut(&[u8]),
) -> Result<Option<DecodeStats>, mibz2::ErrorKind> {
    match arm {
        BenchArm::C0Ship => {
            let mut rdr = BzReader::new(bz2);
            let mut buf = [0u8; 64 * 1024];
            loop {
                let n = rdr
                    .read(&mut buf)
                    .map_err(|_| mibz2::ErrorKind::Truncated)?;
                if n == 0 {
                    break;
                }
                sink(&buf[..n]);
            }
            Ok(None)
        }
        BenchArm::C0V2b => {
            let cfg = wide_overlaid_pipelined_open::find_arm("V2b_L16_S8_E2a_W4").unwrap();
            let _ = v2b_decode_seq_sink(bz2, V2bEngine::FusedStream(cfg), |blk| sink(blk))?;
            Ok(None)
        }
        BenchArm::New(a) => {
            let st = decode_seq_sink(bz2, a, l1_gate, finder, |blk| sink(blk))?;
            Ok(Some(st))
        }
    }
}

fn run_arm_par2(
    arm: BenchArm,
    bz2: &Arc<[u8]>,
    l1_gate: u8,
    finder: MagicFinder,
    sink: &mut impl FnMut(&[u8]),
) -> Result<Option<DecodeStats>, mibz2::ErrorKind> {
    match arm {
        BenchArm::C0Ship => {
            let mut rdr = BzReader::parallel(std::io::Cursor::new(Arc::clone(bz2)), 2);
            let mut buf = [0u8; 64 * 1024];
            loop {
                let n = rdr
                    .read(&mut buf)
                    .map_err(|_| mibz2::ErrorKind::Truncated)?;
                if n == 0 {
                    break;
                }
                sink(&buf[..n]);
            }
            Ok(None)
        }
        BenchArm::C0V2b => {
            let cfg = wide_overlaid_pipelined_open::find_arm("V2b_L16_S8_E2a_W4").unwrap();
            let vf = match finder {
                MagicFinder::SafeF4 => V2bFinder::SafeF4,
                MagicFinder::Avx2 => V2bFinder::Avx2,
            };
            let _ =
                v2b_decode_parallel_sink(bz2, 2, V2bEngine::FusedStream(cfg), vf, |blk| sink(blk))?;
            Ok(None)
        }
        BenchArm::New(a) => {
            let st = decode_parallel_sink(bz2, 2, a, l1_gate, finder, |blk| sink(blk))?;
            Ok(Some(st))
        }
    }
}

fn median_f64(vals: &[f64]) -> f64 {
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
    let med = median_f64(&s);
    if med <= 0.0 {
        0.0
    } else {
        (q3 - q1) / med
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len().min(base.len());
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median_f64(&ratios);
    let mut st: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut boots = Vec::with_capacity(2000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..2000 {
        for slot in &mut sample {
            st = st
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((st >> 33) as usize) % n;
            *slot = ratios[idx];
        }
        boots.push(median_f64(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[50], boots[1950], wins)
}

fn cmd_verify(extra_dir: Option<&str>, l1_gate: u8) {
    let corpora = load_all_corpora(extra_dir);
    let mut checks = 0usize;
    let mut mismatches = 0usize;
    for c in &corpora {
        for &arm in ALL_BENCH_ARMS {
            for is_par in [false, true] {
                let mut out = Vec::with_capacity(c.raw_len);
                let res = if is_par {
                    run_arm_par2(arm, &c.bz2, l1_gate, MagicFinder::SafeF4, &mut |blk| {
                        out.extend_from_slice(blk);
                    })
                } else {
                    run_arm_seq(arm, &c.bz2, l1_gate, MagicFinder::SafeF4, &mut |blk| {
                        out.extend_from_slice(blk);
                    })
                };
                checks += 1;
                match res {
                    Ok(_) => {
                        let got = sha256_hex(&out);
                        if got != c.raw_sha256 {
                            eprintln!(
                                "MISMATCH {} {} par={is_par}: got={got} want={}",
                                c.name,
                                arm.name(),
                                c.raw_sha256
                            );
                            mismatches += 1;
                        }
                    }
                    Err(e) => {
                        eprintln!("ERR {} {} par={is_par}: {e:?}", c.name, arm.name());
                        mismatches += 1;
                    }
                }
            }
        }
        println!(
            "[OK] {:18} raw={:10} bz2={:8} raw_sha={} bz2_sha={}",
            c.name,
            c.raw_len,
            c.bz2.len(),
            &c.raw_sha256[..16],
            &c.bz2_sha256[..16]
        );
    }
    println!(
        "VERIFY_PASS: {mismatches} mismatches across {} corpora x {} arms x 2 modes ({checks} checks)",
        corpora.len(),
        ALL_BENCH_ARMS.len()
    );
    assert_eq!(mismatches, 0);
}

fn cmd_census(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    println!(
        "{:<18} {:>6} {:>10} {:>8} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7}",
        "corpus", "blks", "syms", "avg_tbl", "max_t", "le4%", "u16%", "pairs", "p_u32", "p_u16"
    );
    for c in &corpora {
        let cs = census_stream(&c.bz2).expect("census");
        let avg_t = if cs.blocks > 0 {
            cs.sum_used_tables as f64 / cs.blocks as f64
        } else {
            0.0
        };
        let le4_pct = if cs.blocks > 0 {
            100.0 * cs.blocks_le4_tables as f64 / cs.blocks as f64
        } else {
            0.0
        };
        let u16_pct = if cs.blocks > 0 {
            100.0 * cs.blocks_all_single as f64 / cs.blocks as f64
        } else {
            0.0
        };
        println!(
            "{:<18} {:>6} {:>10} {:>8.2} {:>6} {:>6.1}% {:>6.1}% {:>7} {:>7} {:>7}",
            c.name,
            cs.blocks,
            cs.total_syms,
            avg_t,
            cs.max_used_tables,
            le4_pct,
            u16_pct,
            cs.pairs_total,
            cs.pairs_le8_u32,
            cs.pairs_u16
        );
    }
}

fn cmd_peakmem(extra_dir: Option<&str>, l1_gate: u8, tsv_path: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create peakmem tsv");
        writeln!(
            f,
            "corpus\tarm\topen_a_kib\topen_b_kib\thuff_kib\tsymbuf_kib\tbwt_out_kib\tv2_kib\ttotal_worker_kib\tvmhwm_kib\tpairs_u32\tpairs_u16\tsolo_gated\troutes"
        )
        .unwrap();
        f
    });
    println!(
        "{:<18} {:<18} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9} {:>9} {:>14}",
        "corpus",
        "arm",
        "open_a",
        "open_b",
        "huff",
        "symbuf",
        "bwt_out",
        "total_K",
        "vmhwm_K",
        "p32/p16/solo"
    );
    for c in &corpora {
        for &arm in ALL_NEW_ARMS {
            let mut total_bytes = 0usize;
            let st = decode_seq_sink(&c.bz2, arm, l1_gate, MagicFinder::SafeF4, |blk| {
                total_bytes += blk.len();
            })
            .expect("peakmem decode");
            assert_eq!(total_bytes, c.raw_len);
            let h = &st.heap;
            let hwm = read_vmhwm_kib();
            println!(
                "{:<18} {:<18} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>9.1} {:>9} {:>4}/{:>4}/{:>4}",
                c.name,
                arm.name(),
                h.open_a.total() as f64 / 1024.0,
                h.open_b.total() as f64 / 1024.0,
                h.huff_lanes_bytes as f64 / 1024.0,
                h.symbuf_bytes as f64 / 1024.0,
                h.bwt_out_bytes as f64 / 1024.0,
                h.total_bytes() as f64 / 1024.0,
                hwm,
                st.pairs_u32,
                st.pairs_u16,
                st.solo_gated
            );
            if let Some(f) = tsv.as_mut() {
                writeln!(
                    f,
                    "{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{}/{}/{}/{}/{}/{}",
                    c.name,
                    arm.name(),
                    h.open_a.total() as f64 / 1024.0,
                    h.open_b.total() as f64 / 1024.0,
                    h.huff_lanes_bytes as f64 / 1024.0,
                    h.symbuf_bytes as f64 / 1024.0,
                    h.bwt_out_bytes as f64 / 1024.0,
                    h.v2_bytes as f64 / 1024.0,
                    h.total_bytes() as f64 / 1024.0,
                    hwm,
                    st.pairs_u32,
                    st.pairs_u16,
                    st.solo_gated,
                    st.routes.blocks_open_streamed,
                    st.routes.blocks_open_maxruns,
                    st.routes.blocks_col_initial,
                    st.routes.blocks_col_early_bailout,
                    st.routes.blocks_sparse_segmented,
                    st.routes.blocks_chimeric_fallback
                )
                .unwrap();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn cmd_bench(
    extra_dir: Option<&str>,
    mode: &str,
    rounds_primary: usize,
    rounds_guard: usize,
    l1_gate: u8,
    finder: MagicFinder,
    build_label: &str,
    tsv_path: Option<&str>,
) {
    let corpora = load_all_corpora(extra_dir);
    let mut evict_buf = vec![0u8; 64 * 1024 * 1024];
    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create bench tsv");
        writeln!(
            f,
            "build\tmode\tcorpus\tcache\tarm\tround\tcpu_ms\twall_ms\tbytes"
        )
        .unwrap();
        f
    });

    let arms = ALL_BENCH_ARMS;
    let is_par = mode == "par2";

    let selected: Vec<&NamedCorpus> = corpora
        .iter()
        .filter(|c| match mode {
            "primary" | "par2" => c.is_primary,
            "guards" => !c.is_primary,
            _ => true,
        })
        .collect();

    for c in selected {
        let rounds = if c.is_primary {
            rounds_primary
        } else {
            rounds_guard
        };
        let caches: &[(&str, bool)] = if is_par {
            &[("COLD64M", true)]
        } else {
            &[("WARM", false), ("COLD64M", true)]
        };

        for &(cache_name, do_evict) in caches {
            // 2 warmup rounds discarded.
            for w in 0..2 {
                for &arm in arms {
                    if do_evict {
                        evict_l3(&mut evict_buf, w);
                    }
                    let mut acc = 0usize;
                    if is_par {
                        let _ = run_arm_par2(arm, &c.bz2, l1_gate, finder, &mut |blk| {
                            acc = acc.wrapping_add(blk.len());
                        })
                        .expect("warmup");
                    } else {
                        let _ = run_arm_seq(arm, &c.bz2, l1_gate, finder, &mut |blk| {
                            acc = acc.wrapping_add(blk.len());
                        })
                        .expect("warmup");
                    }
                    assert_eq!(acc, c.raw_len);
                }
            }

            let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];

            for r in 0..rounds {
                for step in 0..arms.len() {
                    let ai = (r + step) % arms.len();
                    let arm = arms[ai];
                    if do_evict {
                        evict_l3(&mut evict_buf, r * 17 + step);
                    }
                    let mut acc = 0usize;
                    let t0_w = Instant::now();
                    let t0_c = thread_cpu_ns();
                    if is_par {
                        let _ = run_arm_par2(arm, &c.bz2, l1_gate, finder, &mut |blk| {
                            acc = acc.wrapping_add(blk.len());
                        })
                        .expect("bench par2");
                    } else {
                        let _ = run_arm_seq(arm, &c.bz2, l1_gate, finder, &mut |blk| {
                            acc = acc.wrapping_add(blk.len());
                        })
                        .expect("bench seq");
                    }
                    let dt_c = (thread_cpu_ns().saturating_sub(t0_c)) as f64 / 1e6;
                    let dt_w = t0_w.elapsed().as_secs_f64() * 1e3;
                    assert_eq!(acc, c.raw_len);
                    cpu_samples[ai].push(dt_c);
                    wall_samples[ai].push(dt_w);
                    if let Some(f) = tsv.as_mut() {
                        writeln!(
                            f,
                            "{build_label}\t{mode}\t{}\t{cache_name}\t{}\t{r}\t{dt_c:.6}\t{dt_w:.6}\t{}",
                            c.name,
                            arm.name(),
                            c.raw_len
                        )
                        .unwrap();
                    }
                }
            }

            let metric_samples = if is_par { &wall_samples } else { &cpu_samples };
            let metric_lbl = if is_par { "wall_ms" } else { "cpu_ms" };
            let v2b_idx = 1usize; // C0_v2b
            let ship_idx = 0usize; // C0_ship
            let v2b_iqr = iqr_over_med(&metric_samples[v2b_idx]);
            println!(
                "\n=== {} | {} | {} | {} (n={rounds}, gate={l1_gate}, C0_v2b med={:.3} ms, IQR/med={:.3}) ===",
                build_label,
                c.name,
                cache_name,
                metric_lbl,
                median_f64(&metric_samples[v2b_idx]),
                v2b_iqr
            );
            for (ai, &arm) in arms.iter().enumerate() {
                let med = median_f64(&metric_samples[ai]);
                let iqr = iqr_over_med(&metric_samples[ai]);
                let valid = if iqr <= 0.08 && v2b_iqr <= 0.08 {
                    "V"
                } else {
                    "X"
                };
                let (r_v2b, lo, hi, wins) =
                    bootstrap_ratio_ci(&metric_samples[ai], &metric_samples[v2b_idx]);
                let (r_ship, _, _, _) =
                    bootstrap_ratio_ci(&metric_samples[ai], &metric_samples[ship_idx]);
                println!(
                    "  {:<18} med={:7.3} ms  IQR={:.3} {}  vs_v2b={:.4} [{:.4},{:.4}] ({:2}/{rounds})  vs_ship={:.4}",
                    arm.name(),
                    med,
                    iqr,
                    valid,
                    r_v2b,
                    lo,
                    hi,
                    wins,
                    r_ship
                );
            }
        }
    }
}

fn cmd_dump_corpora(extra_dir: Option<&str>) {
    let dir = extra_dir.expect("--extra-dir required for dump-corpora");
    fs::create_dir_all(dir).expect("create extra dir");
    for c in build_corpora() {
        let p = Path::new(dir).join(format!("{}.bz2", c.name));
        fs::write(&p, &c.bz2).expect("write bz2");
        println!("DUMP {} -> {} ({} B)", c.name, p.display(), c.bz2.len());
    }
}

fn cmd_cg(extra_dir: Option<&str>, corpus_name: &str, arm_name: &str, l1_gate: u8) {
    let dir = extra_dir.expect("--extra-dir required for cg (run dump-corpora first)");
    let p = Path::new(dir).join(format!("{corpus_name}.bz2"));
    let bz2 = fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    let arm = parse_bench_arm(arm_name).unwrap_or_else(|| panic!("unknown arm {arm_name}"));
    let mut bytes = 0usize;
    let _ = run_arm_seq(arm, &bz2, l1_gate, MagicFinder::SafeF4, &mut |blk| {
        bytes += blk.len();
    })
    .expect("cg decode");
    println!("CG_DONE {corpus_name} {} bytes={bytes}", arm.name());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage: blockpair-fused-open-scan <verify|census|peakmem|bench|cg|dump-corpora> [options]"
        );
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let mut extra_dir: Option<String> = None;
    let mut tsv_path: Option<String> = None;
    let mut mode = "all".to_string();
    let mut rounds_primary = 11usize;
    let mut rounds_guard = 7usize;
    let mut l1_gate = 8u8;
    let mut finder = MagicFinder::SafeF4;
    let mut build_label = "default".to_string();
    let mut corpus_name = String::new();
    let mut arm_name = String::new();

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--extra-dir" => {
                i += 1;
                extra_dir = Some(args[i].clone());
            }
            "--tsv" => {
                i += 1;
                tsv_path = Some(args[i].clone());
            }
            "--mode" => {
                i += 1;
                mode = args[i].clone();
            }
            "--rounds" => {
                i += 1;
                rounds_primary = args[i].parse().expect("rounds");
            }
            "--guard-rounds" => {
                i += 1;
                rounds_guard = args[i].parse().expect("guard-rounds");
            }
            "--l1-gate" => {
                i += 1;
                l1_gate = args[i].parse().expect("l1-gate");
            }
            "--finder" => {
                i += 1;
                finder = match args[i].as_str() {
                    "avx2" => MagicFinder::Avx2,
                    _ => MagicFinder::SafeF4,
                };
            }
            "--build" => {
                i += 1;
                build_label = args[i].clone();
            }
            "--corpus" => {
                i += 1;
                corpus_name = args[i].clone();
            }
            "--arm" => {
                i += 1;
                arm_name = args[i].clone();
            }
            other => {
                eprintln!("unknown arg: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    match cmd {
        "verify" => cmd_verify(extra_dir.as_deref(), l1_gate),
        "census" => cmd_census(extra_dir.as_deref()),
        "peakmem" => cmd_peakmem(extra_dir.as_deref(), l1_gate, tsv_path.as_deref()),
        "dump-corpora" => cmd_dump_corpora(extra_dir.as_deref()),
        "bench" => cmd_bench(
            extra_dir.as_deref(),
            &mode,
            rounds_primary,
            rounds_guard,
            l1_gate,
            finder,
            &build_label,
            tsv_path.as_deref(),
        ),
        "cg" => cmd_cg(extra_dir.as_deref(), &corpus_name, &arm_name, l1_gate),
        _ => {
            eprintln!("unknown command: {cmd}");
            std::process::exit(2);
        }
    }
}
