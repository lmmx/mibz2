//! Benchmark, verification, heap-accounting, and Callgrind driver for
//! `decoder-composition--wide-overlaid-pipelined-open`.

use fused_scan_mtf::corpora::{build_corpora, sha256_hex};
use mibz2::BzReader;
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use wide_overlaid_pipelined_open::pipeline::{
    decode_parallel_sink, decode_seq_sink, BlockEngine, MagicFinder,
};
use wide_overlaid_pipelined_open::{find_arm, REGISTERED_ARMS};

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
    if m <= 0.0 {
        0.0
    } else {
        (q3 - q1) / m
    }
}

fn paired_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len().min(base.len());
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&ratios);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut boots = Vec::with_capacity(10_000);
    let mut sample = Vec::with_capacity(n);
    for _ in 0..10_000 {
        sample.clear();
        for _ in 0..n {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            sample.push(ratios[(x as usize) % n]);
        }
        boots.push(median(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[250], boots[9750], wins)
}

fn cmd_verify(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    println!("# Verifying {} corpora x {} arms", corpora.len(), REGISTERED_ARMS.len());
    for c in &corpora {
        println!(
            "  corpus={:18} raw={:9} ({}) bz2={:7} ({}) primary={}",
            c.name,
            c.raw_len,
            &c.raw_sha256[..16],
            c.bz2.len(),
            &c.bz2_sha256[..16],
            c.is_primary
        );
        for &(arm, cfg) in REGISTERED_ARMS {
            let mut out = Vec::with_capacity(c.raw_len);
            let st = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), |chunk| {
                out.extend_from_slice(chunk);
            })
            .unwrap_or_else(|e| panic!("verify {} {}: {e:?}", c.name, arm));
            assert_eq!(out.len(), c.raw_len, "{} {} len mismatch", c.name, arm);
            assert_eq!(
                sha256_hex(&out),
                c.raw_sha256,
                "{} {} sha256 mismatch",
                c.name,
                arm
            );
            assert!(
                st.peak_heap.lanes_bytes <= 88 * 1024,
                "{} {} lanes_bytes={} > 88 KiB",
                c.name,
                arm,
                st.peak_heap.lanes_bytes
            );
        }
    }
    println!("VERIFY_PASS: 0 mismatches across {}x{}", corpora.len(), REGISTERED_ARMS.len());
}

fn cmd_peakmem(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    println!("corpus\tarm\tstreamed\tchimeric\tedges_kib\tbands_kib\tspelling_kib\tinline_kib\tspill_kib\tendpoint_kib\tlanes_kib\ttotal_kib");
    for c in corpora.iter().filter(|c| c.is_primary || c.name == "open_low_rn_runts") {
        for &(arm, cfg) in REGISTERED_ARMS {
            let st = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(cfg), |chunk| {
                if !chunk.is_empty() {
                    black_box(chunk[0]);
                }
            })
            .expect("peakmem decode");
            let h = st.peak_heap;
            println!(
                "{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                c.name,
                arm,
                st.routes.blocks_open_streamed,
                st.routes.blocks_chimeric_fallback,
                h.edges_bytes as f64 / 1024.0,
                h.bands_bytes as f64 / 1024.0,
                h.spelling_bytes as f64 / 1024.0,
                h.inline_bytes as f64 / 1024.0,
                h.spill_bytes as f64 / 1024.0,
                h.endpoint_bytes as f64 / 1024.0,
                h.lanes_bytes as f64 / 1024.0,
                h.total() as f64 / 1024.0,
            );
        }
    }
}

fn cmd_dump_corpora(extra_dir: &str) {
    fs::create_dir_all(extra_dir).expect("mkdir extra_dir");
    for c in build_corpora() {
        let p = Path::new(extra_dir).join(format!("{}.bz2", c.name));
        fs::write(&p, &c.bz2).expect("write bz2");
        println!(
            "dumped {:18} bz2={:7} ({}) raw={:9} ({})",
            c.name,
            c.bz2.len(),
            &c.bz2_sha256[..16],
            c.raw.len(),
            &c.raw_sha256[..16]
        );
    }
}

fn cmd_callgrind_one(extra_dir: Option<&str>, corpus: &str, arm: &str) {
    let dir = extra_dir.expect("--extra-dir required for callgrind-one");
    let p = Path::new(dir).join(format!("{corpus}.bz2"));
    let bz2: Arc<[u8]> = Arc::from(
        fs::read(&p)
            .unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
            .into_boxed_slice(),
    );
    let mut scratch = vec![0u8; 1024 * 1024];
    let (n, streamed) = run_arm_1t(arm, &bz2, &mut scratch);
    eprintln!(
        "callgrind_done corpus={} arm={} bytes={} streamed={}",
        corpus, arm, n, streamed
    );
}

#[allow(clippy::too_many_arguments)]
fn cmd_bench(
    extra_dir: Option<&str>,
    build_tag: &str,
    rounds: usize,
    warmup: usize,
    out_tsv: Option<&str>,
    arms_filter: Option<&str>,
    corpus_filter: Option<&str>,
    part: &str,
) {
    let corpora = load_all_corpora(extra_dir);
    let arms: Vec<String> = match arms_filter {
        Some(s) => s.split(',').map(|x| x.trim().to_string()).collect(),
        None => {
            let mut v = vec!["C0_ship".to_string(), "C0_unfused".to_string()];
            for &(name, _) in REGISTERED_ARMS {
                v.push(name.to_string());
            }
            v
        }
    };
    let selected_corpora: Vec<&NamedCorpus> = match corpus_filter {
        Some("primary") => corpora.iter().filter(|c| c.is_primary).collect(),
        Some("guards") => corpora.iter().filter(|c| !c.is_primary).collect(),
        Some(list) => {
            let wanted: Vec<&str> = list.split(',').map(|x| x.trim()).collect();
            corpora
                .iter()
                .filter(|c| wanted.contains(&c.name.as_str()))
                .collect()
        }
        None => corpora.iter().collect(),
    };

    let mut l3_buf = vec![0x5au8; 64 * 1024 * 1024];
    let mut scratch = vec![0u8; 1024 * 1024];

    let mut tsv = out_tsv.map(|p| {
        if let Some(parent) = Path::new(p).parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut f = File::create(p).expect("create tsv");
        writeln!(
            f,
            "build\tpart\tcorpus\tcache\tarm\tround\tcpu_ms\twall_ms\tbytes\tvmhwm_kib"
        )
        .unwrap();
        f
    });

    println!(
        "# wide-overlaid-pipelined-open bench | build={build_tag} | rounds={rounds} | warmup={warmup} | part={part}"
    );
    for c in &selected_corpora {
        println!(
            "#   {:18} raw={:9} ({}) bz2={:7} ({})",
            c.name,
            c.raw_len,
            &c.raw_sha256[..16],
            c.bz2.len(),
            &c.bz2_sha256[..16]
        );
    }

    if part == "1" || part == "all" {
        for cache in ["warm", "cold64m"] {
            println!("\n=== PART 1 (t=1 steal-free CPU) | build={build_tag} | cache={cache} ===");
            for c in &selected_corpora {
                // Warmup
                for w in 0..warmup {
                    for arm in &arms {
                        if cache == "cold64m" {
                            evict_l3(&mut l3_buf, w);
                        }
                        let (n, _) = run_arm_1t(arm, &c.bz2, &mut scratch);
                        assert_eq!(n, c.raw_len);
                    }
                }
                let k = arms.len();
                let mut cpu_by_arm: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); k];
                for r in 0..rounds {
                    for step in 0..k {
                        let idx = (r + step) % k;
                        let arm = &arms[idx];
                        if cache == "cold64m" {
                            evict_l3(&mut l3_buf, r * 31 + step);
                        }
                        let c0 = thread_cpu_ns();
                        let t0 = Instant::now();
                        let (n, _) = run_arm_1t(arm, &c.bz2, &mut scratch);
                        let wall_ms = t0.elapsed().as_nanos() as f64 / 1e6;
                        let cpu_ms = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
                        assert_eq!(n, c.raw_len);
                        cpu_by_arm[idx].push(cpu_ms);
                        if let Some(f) = tsv.as_mut() {
                            writeln!(
                                f,
                                "{build_tag}\t1T\t{}\t{cache}\t{arm}\t{r}\t{cpu_ms:.4}\t{wall_ms:.4}\t{n}\t{}",
                                c.name,
                                read_vmhwm_kib()
                            )
                            .unwrap();
                        }
                    }
                }
                let base_idx = arms
                    .iter()
                    .position(|a| a == "C1_L16_E0_W4")
                    .unwrap_or(0);
                let ship_idx = arms.iter().position(|a| a == "C0_ship");
                let base_med = median(&cpu_by_arm[base_idx]);
                let base_iqr = iqr_over_med(&cpu_by_arm[base_idx]);
                println!(
                    "\n  [{}] base={} med={:.2}ms (IQR/med={:.3})",
                    c.name, arms[base_idx], base_med, base_iqr
                );
                for (idx, arm) in arms.iter().enumerate() {
                    let m = median(&cpu_by_arm[idx]);
                    let iqr = iqr_over_med(&cpu_by_arm[idx]);
                    let valid = if iqr <= 0.08 && base_iqr <= 0.08 {
                        "VALID"
                    } else {
                        "VOID"
                    };
                    let (r_c1, lo_c1, hi_c1, wins_c1) =
                        paired_ratio_ci(&cpu_by_arm[idx], &cpu_by_arm[base_idx]);
                    let ship_str = if let Some(si) = ship_idx {
                        let (rs, los, his, _) = paired_ratio_ci(&cpu_by_arm[idx], &cpu_by_arm[si]);
                        format!(" | vsC0={rs:.4} [{los:.4},{his:.4}]")
                    } else {
                        String::new()
                    };
                    println!(
                        "    {:14} {:7.2}ms  vsC1={:.4} [{:.4},{:.4}] ({:2}/{}) iqr={:.3} {}{}",
                        arm, m, r_c1, lo_c1, hi_c1, wins_c1, rounds, iqr, valid, ship_str
                    );
                }
            }
        }
    }

    if part == "2" || part == "all" {
        let p2_arms: Vec<String> = arms
            .iter()
            .filter(|a| *a != "C0_unfused")
            .cloned()
            .collect();
        println!("\n=== PART 2 (t=2 parallel SafeF4 wall-clock) | build={build_tag} ===");
        for c in &selected_corpora {
            for arm in &p2_arms {
                for _ in 0..warmup.min(1) {
                    if arm == "C0_ship" {
                        let n = decode_bzreader_sink(&c.bz2, 2, &mut scratch);
                        assert_eq!(n, c.raw_len);
                    } else {
                        let cfg = find_arm(arm).expect("p2 arm");
                        let mut total = 0usize;
                        decode_parallel_sink(
                            &c.bz2,
                            2,
                            BlockEngine::FusedStream(cfg),
                            MagicFinder::SafeF4,
                            |ch| total += ch.len(),
                        )
                        .expect("p2 warmup");
                        assert_eq!(total, c.raw_len);
                    }
                }
            }
            let k = p2_arms.len();
            let mut wall_by_arm: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); k];
            for r in 0..rounds {
                for step in 0..k {
                    let idx = (r + step) % k;
                    let arm = &p2_arms[idx];
                    let t0 = Instant::now();
                    let n = if arm == "C0_ship" {
                        decode_bzreader_sink(&c.bz2, 2, &mut scratch)
                    } else {
                        let cfg = find_arm(arm).expect("p2 arm");
                        let mut total = 0usize;
                        decode_parallel_sink(
                            &c.bz2,
                            2,
                            BlockEngine::FusedStream(cfg),
                            MagicFinder::SafeF4,
                            |ch| {
                                total += ch.len();
                                if !ch.is_empty() {
                                    black_box(ch[0]);
                                }
                            },
                        )
                        .expect("p2 decode");
                        total
                    };
                    let wall_ms = t0.elapsed().as_nanos() as f64 / 1e6;
                    assert_eq!(n, c.raw_len);
                    wall_by_arm[idx].push(wall_ms);
                    if let Some(f) = tsv.as_mut() {
                        writeln!(
                            f,
                            "{build_tag}\t2T\t{}\twarm\t{arm}\t{r}\t0.0000\t{wall_ms:.4}\t{n}\t{}",
                            c.name,
                            read_vmhwm_kib()
                        )
                        .unwrap();
                    }
                }
            }
            let c1_idx = p2_arms
                .iter()
                .position(|a| a == "C1_L16_E0_W4")
                .unwrap_or(0);
            let ship_idx = p2_arms.iter().position(|a| a == "C0_ship");
            println!("\n  [{} 2T]", c.name);
            for (idx, arm) in p2_arms.iter().enumerate() {
                let m = median(&wall_by_arm[idx]);
                let iqr = iqr_over_med(&wall_by_arm[idx]);
                let (rc1, loc1, hic1, wins) =
                    paired_ratio_ci(&wall_by_arm[idx], &wall_by_arm[c1_idx]);
                let ship_str = if let Some(si) = ship_idx {
                    let (rs, los, his, _) = paired_ratio_ci(&wall_by_arm[idx], &wall_by_arm[si]);
                    format!(" | vsC0={rs:.4} [{los:.4},{his:.4}]")
                } else {
                    String::new()
                };
                println!(
                    "    {:14} {:7.2}ms  vsC1={:.4} [{:.4},{:.4}] ({:2}/{}) iqr={:.3}{}",
                    arm, m, rc1, loc1, hic1, wins, rounds, iqr, ship_str
                );
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: wide-overlaid-pipelined-open <verify|peakmem|callgrind-one|bench> ...");
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let mut extra_dir: Option<String> = None;
    let mut build_tag = String::from("default");
    let mut rounds = 11usize;
    let mut warmup = 2usize;
    let mut out_tsv: Option<String> = None;
    let mut arms_filter: Option<String> = None;
    let mut corpus_filter: Option<String> = None;
    let mut part = String::from("all");
    let mut cg_corpus = String::from("keyed_r08");
    let mut cg_arm = String::from("C1_L16_E0_W4");

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--extra-dir" => {
                i += 1;
                extra_dir = Some(args[i].clone());
            }
            "--build" => {
                i += 1;
                build_tag = args[i].clone();
            }
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("rounds");
            }
            "--warmup" => {
                i += 1;
                warmup = args[i].parse().expect("warmup");
            }
            "--tsv" => {
                i += 1;
                out_tsv = Some(args[i].clone());
            }
            "--arms" => {
                i += 1;
                arms_filter = Some(args[i].clone());
            }
            "--corpora" => {
                i += 1;
                corpus_filter = Some(args[i].clone());
            }
            "--part" => {
                i += 1;
                part = args[i].clone();
            }
            "--corpus" => {
                i += 1;
                cg_corpus = args[i].clone();
            }
            "--arm" => {
                i += 1;
                cg_arm = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    match cmd {
        "verify" => cmd_verify(extra_dir.as_deref()),
        "peakmem" => cmd_peakmem(extra_dir.as_deref()),
        "dump-corpora" => cmd_dump_corpora(extra_dir.as_deref().expect("--extra-dir required")),
        "callgrind-one" => cmd_callgrind_one(extra_dir.as_deref(), &cg_corpus, &cg_arm),
        "bench" => cmd_bench(
            extra_dir.as_deref(),
            &build_tag,
            rounds,
            warmup,
            out_tsv.as_deref(),
            arms_filter.as_deref(),
            corpus_filter.as_deref(),
            &part,
        ),
        other => panic!("unknown subcommand: {other}"),
    }
}
