//! Benchmark, verifier, route-census, and Valgrind Callgrind driver for
//! `decoder-composition--rle2-collapsed-huff-mtf-compose`.
//!
//! `unsafe` is confined strictly to POSIX `clock_gettime` for thread/process CPU accounting;
//! the entire decoder library crate is `#![forbid(unsafe_code)]`.

use rle2_collapsed_huff_mtf_compose::pipeline::{
    decode_seq_sink, lookup_arm, ArmKind, REGISTERED_ARMS,
};
use rle2_collapsed_huff_mtf_compose::pool::decode_parallel_sink;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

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
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot.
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
    // SAFETY: `ts` is a valid aligned `Timespec` stack slot.
    let rc = unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime(CLOCK_PROCESS_CPUTIME_ID) failed");
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn thrash_llc(buf: &mut [u8], seed: u8) {
    let mut i = 0usize;
    let n = buf.len();
    while i < n {
        buf[i] = buf[i].wrapping_add(seed).wrapping_add(1);
        i += 64;
    }
    std::hint::black_box(&*buf);
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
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
    let q1 = s[n / 4];
    let q3 = s[(3 * n) / 4];
    let m = median(&s);
    if m == 0.0 {
        0.0
    } else {
        (q3 - q1) / m
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64], seed: u64) -> (f64, f64, f64, usize) {
    let n = cand.len();
    let ratios: Vec<f64> = cand.iter().zip(base).map(|(c, b)| c / b).collect();
    let med = median(&ratios);
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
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
    (med, boots[50], boots[1950], wins)
}

fn decode_once(data: &[u8], arm: ArmKind, threads: usize, out: &mut Vec<u8>) -> (u64, u64) {
    out.clear();
    let t0 = Instant::now();
    let c0 = if threads == 1 {
        thread_cpu_ns()
    } else {
        process_cpu_ns()
    };
    if threads == 1 {
        decode_seq_sink(data, arm, |s| out.extend_from_slice(s)).expect("decode_seq_sink");
    } else {
        decode_parallel_sink(data, threads, arm, |s| out.extend_from_slice(s))
            .expect("decode_parallel_sink");
    }
    let c1 = if threads == 1 {
        thread_cpu_ns()
    } else {
        process_cpu_ns()
    };
    let wall_ns = t0.elapsed().as_nanos() as u64;
    (wall_ns, c1.saturating_sub(c0))
}

fn cmd_verify(dir: &str) {
    let mut files: Vec<_> = fs::read_dir(dir)
        .expect("read_dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
        .collect();
    files.sort();

    let mut checks = 0usize;
    let mut out = Vec::new();
    for path in &files {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let data = fs::read(path).expect("read bz2");
        out.clear();
        decode_seq_sink(&data, ArmKind::Shipped, |s| out.extend_from_slice(s))
            .expect("shipped decode");
        let want_len = out.len();
        let want_hash = fnv1a64(&out);

        for &(arm_name, arm) in REGISTERED_ARMS {
            for &threads in &[1usize, 2usize] {
                out.clear();
                let res = if threads == 1 {
                    decode_seq_sink(&data, arm, |s| out.extend_from_slice(s))
                } else {
                    decode_parallel_sink(&data, threads, arm, |s| out.extend_from_slice(s))
                };
                res.unwrap_or_else(|e| panic!("VERIFY FAIL {name} {arm_name} t={threads}: {e:?}"));
                assert_eq!(
                    out.len(),
                    want_len,
                    "LEN MISMATCH {name} {arm_name} t={threads}"
                );
                assert_eq!(
                    fnv1a64(&out),
                    want_hash,
                    "HASH MISMATCH {name} {arm_name} t={threads}"
                );
                checks += 1;
            }
        }
        println!("OK  {name:20} bytes={want_len:10} fnv64={want_hash:016x}");
    }
    println!(
        "VERIFY_PASS: 0 mismatches across {} corpora ({} checks)",
        files.len(),
        checks
    );
}

fn cmd_stats(file: &str, arm_name: &str) {
    let arm = lookup_arm(arm_name).expect("unknown arm");
    let data = fs::read(file).expect("read file");
    let mut out = Vec::new();
    let stats = decode_seq_sink(&data, arm, |s| out.extend_from_slice(s)).expect("decode");
    let r = stats.routes;
    let h = stats.peak_heap;
    println!(
        "arm={} bytes={} blocks={} open_stream={} open_maxruns={} col_init={} col_bail={} sparse_seg={} chimeric={} total_heap_kib={:.1} edges_kib={:.1} walk_bwt_kib={:.1}",
        arm_name,
        out.len(),
        stats.real_blocks,
        r.blocks_open_streamed,
        r.blocks_open_maxruns,
        r.blocks_col_initial,
        r.blocks_col_early_bailout,
        r.blocks_sparse_segmented,
        r.blocks_chimeric_fallback,
        h.total() as f64 / 1024.0,
        h.edges_bytes as f64 / 1024.0,
        h.walk_and_bwt_bytes() as f64 / 1024.0,
    );
}

fn cmd_callgrind(file: &str, arm_name: &str) {
    let arm = lookup_arm(arm_name).expect("unknown arm");
    let data = fs::read(file).expect("read file");
    let mut out = Vec::with_capacity(16 * 1024 * 1024);
    let stats = decode_seq_sink(&data, arm, |s| out.extend_from_slice(s)).expect("decode");
    let h = fnv1a64(&out);
    println!(
        "CALLGRIND_OK arm={arm_name} bytes={} blocks={} fnv64={h:016x}",
        out.len(),
        stats.real_blocks
    );
}

fn cmd_gen(dir: &str) {
    fs::create_dir_all(dir).expect("create_dir_all");
    let corpora = fused_scan_mtf::corpora::build_corpora();
    let mut keyed13_bz2 = Vec::new();
    let mut text_bz2 = Vec::new();
    for c in &corpora {
        let p = Path::new(dir).join(format!("{}.bz2", c.name));
        fs::write(&p, &c.bz2).expect("write bz2");
        println!(
            "GEN {:18} raw={:10} bz2={:10} raw_sha256={}",
            c.name,
            c.raw.len(),
            c.bz2.len(),
            &c.raw_sha256[..16]
        );
        if c.name == "keyed_r13" {
            keyed13_bz2 = c.bz2.clone();
        }
        if c.name == "text" {
            text_bz2 = c.bz2.clone();
        }
    }
    // Generate `rle_dense_open` (4.5 MB Open corpus with dense RLE1 quads).
    let mut rle_raw = Vec::with_capacity(4_500_000);
    let mut i = 0usize;
    while rle_raw.len() < 4_500_000 {
        let line = format!(
            "{{\"k\":\"K{:04}\",\"pad\":\"aaaaaa\",\"tag\":\"bbbb{}\"}}\n",
            i % 127,
            if i.is_multiple_of(3) { "bb" } else { "" }
        );
        rle_raw.extend_from_slice(line.as_bytes());
        i += 1;
    }
    rle_raw.truncate(4_500_000);
    let rle_bz2 = fused_scan_mtf::corpora::bzip2_compress(&rle_raw, 9);
    fs::write(Path::new(dir).join("rle_dense_open.bz2"), &rle_bz2).expect("write rle_dense_open");
    println!(
        "GEN {:18} raw={:10} bz2={:10}",
        "rle_dense_open",
        rle_raw.len(),
        rle_bz2.len()
    );

    // Generate `mixed_open_text` (concatenated Open + text multi-stream simulating Wikidata mix).
    let mut mixed_bz2 = Vec::with_capacity(keyed13_bz2.len() + text_bz2.len());
    mixed_bz2.extend_from_slice(&keyed13_bz2);
    mixed_bz2.extend_from_slice(&text_bz2);
    fs::write(Path::new(dir).join("mixed_open_text.bz2"), &mixed_bz2).expect("write mixed");
    println!("GEN {:18} bz2={:10}", "mixed_open_text", mixed_bz2.len());
}

fn cmd_bench(args: &[String], threads: usize) {
    let dir = &args[0];
    let mut rounds = 11usize;
    let mut cold = true;
    let mut arm_names: Vec<String> = vec![
        "C0_ship".into(),
        "C1_v2_base".into(),
        "C2_v2_inllong".into(),
        "A1_m1_huff_only".into(),
        "V1_m1_m2_dual2inl".into(),
        "V2_m1_m2_inllong".into(),
        "V3_m1_m2_direct_outq".into(),
        "V4_m1_m2_direct_inllong".into(),
    ];
    let mut corpora: Vec<String> = Vec::new();
    let mut tsv_path: Option<String> = None;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--rounds" => {
                rounds = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--cold" => {
                cold = args[i + 1] != "0";
                i += 2;
            }
            "--arms" => {
                arm_names = args[i + 1].split(',').map(|s| s.to_string()).collect();
                i += 2;
            }
            "--corpora" => {
                corpora = args[i + 1].split(',').map(|s| s.to_string()).collect();
                i += 2;
            }
            "--tsv" => {
                tsv_path = Some(args[i + 1].clone());
                i += 2;
            }
            other => panic!("unknown arg: {other}"),
        }
    }

    let arms: Vec<(&str, ArmKind)> = arm_names
        .iter()
        .map(|n| (n.as_str(), lookup_arm(n).expect("unknown arm")))
        .collect();

    if corpora.is_empty() {
        let mut files: Vec<_> = fs::read_dir(dir)
            .expect("read_dir")
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
            .collect();
        files.sort();
        corpora = files
            .iter()
            .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
            .collect();
    }

    let mut tsv_out = tsv_path.map(|p| {
        let mut w = BufWriter::new(File::create(p).expect("create tsv"));
        writeln!(
            w,
            "corpus\tthreads\tregime\tround\tarm\tout_bytes\twall_ms\tcpu_ms\twall_mb_s\tcpu_mb_s"
        )
        .unwrap();
        w
    });

    let mut llc = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let regime = if cold { "COLD64M" } else { "WARM" };
    let mut out = Vec::with_capacity(20 * 1024 * 1024);

    for corpus in &corpora {
        let path = Path::new(dir).join(format!("{corpus}.bz2"));
        let data = fs::read(&path).unwrap_or_else(|e| panic!("read {:?}: {e}", path));

        // Untimed warmup & parity check.
        let mut want_len = 0usize;
        let mut want_hash = 0u64;
        for (idx, &(aname, arm)) in arms.iter().enumerate() {
            let _ = decode_once(&data, arm, threads, &mut out);
            if idx == 0 {
                want_len = out.len();
                want_hash = fnv1a64(&out);
            } else {
                assert_eq!(out.len(), want_len, "warmup len mismatch {corpus} {aname}");
                assert_eq!(
                    fnv1a64(&out),
                    want_hash,
                    "warmup hash mismatch {corpus} {aname}"
                );
            }
        }

        let mut wall_map: HashMap<&str, Vec<f64>> = HashMap::new();
        let mut cpu_map: HashMap<&str, Vec<f64>> = HashMap::new();
        for &(aname, _) in &arms {
            wall_map.insert(aname, Vec::with_capacity(rounds));
            cpu_map.insert(aname, Vec::with_capacity(rounds));
        }

        for r in 0..rounds {
            // Rotate starting arm each round to eliminate order bias.
            let rot = r % arms.len();
            for step in 0..arms.len() {
                let (aname, arm) = arms[(rot + step) % arms.len()];
                if cold {
                    thrash_llc(&mut llc, (r * 31 + step) as u8);
                }
                let (w_ns, c_ns) = decode_once(&data, arm, threads, &mut out);
                assert_eq!(out.len(), want_len);
                let w_ms = w_ns as f64 / 1e6;
                let c_ms = c_ns as f64 / 1e6;
                let w_mbs = (want_len as f64 / 1e6) / (w_ns as f64 / 1e9);
                let c_mbs = (want_len as f64 / 1e6) / (c_ns as f64 / 1e9);
                wall_map.get_mut(aname).unwrap().push(w_ms);
                cpu_map.get_mut(aname).unwrap().push(c_ms);
                if let Some(w) = tsv_out.as_mut() {
                    writeln!(
                        w,
                        "{corpus}\t{threads}\t{regime}\t{r}\t{aname}\t{want_len}\t{w_ms:.4}\t{c_ms:.4}\t{w_mbs:.2}\t{c_mbs:.2}"
                    )
                    .unwrap();
                }
            }
        }

        println!(
            "\n=== {corpus} (t={threads}, {regime}, n={rounds}, out={:.2} MB) ===",
            want_len as f64 / 1e6
        );
        let base_key = if cpu_map.contains_key("C1_v2_base") {
            "C1_v2_base"
        } else {
            arms[0].0
        };
        let base_cpu = cpu_map[base_key].clone();
        let base_wall = wall_map[base_key].clone();
        println!(
            "{:<24} {:>9} {:>6} {:>9} {:>6} {:>24} {:>24}",
            "arm",
            "cpu_ms",
            "cIQR",
            "wall_ms",
            "wIQR",
            "cpu_ratio_vs_C1 [CI]",
            "wall_ratio_vs_C1 [CI]"
        );
        for &(aname, _) in &arms {
            let cs = &cpu_map[aname];
            let ws = &wall_map[aname];
            let cm = median(cs);
            let wm = median(ws);
            let ciqr = iqr_over_med(cs);
            let wiqr = iqr_over_med(ws);
            let (crm, crl, crh, cw) = bootstrap_ratio_ci(cs, &base_cpu, 42);
            let (wrm, wrl, wrh, ww) = bootstrap_ratio_ci(ws, &base_wall, 99);
            println!(
                "{:<24} {:>9.3} {:>6.3} {:>9.3} {:>6.3} {:>6.4} [{:.4},{:.4}] {:>2}/{:<2} {:>6.4} [{:.4},{:.4}] {:>2}/{:<2}",
                aname, cm, ciqr, wm, wiqr, crm, crl, crh, cw, rounds, wrm, wrl, wrh, ww, rounds
            );
        }
    }
    if let Some(mut w) = tsv_out {
        w.flush().unwrap();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage:\n  {} verify <dir>\n  {} stats <file.bz2> <arm>\n  {} callgrind <file.bz2> <arm>\n  {} bench1t <dir> [--rounds N] [--cold 0|1] [--arms ...] [--corpora ...] [--tsv FILE]\n  {} bench2t <dir> [--rounds N] [--cold 0|1] [--arms ...] [--corpora ...] [--tsv FILE]",
            args[0], args[0], args[0], args[0], args[0]
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "gen" => cmd_gen(&args[2]),
        "verify" => cmd_verify(&args[2]),
        "stats" => cmd_stats(&args[2], &args[3]),
        "callgrind" => cmd_callgrind(&args[2], &args[3]),
        "bench1t" => cmd_bench(&args[2..], 1),
        "bench2t" => cmd_bench(&args[2..], 2),
        other => panic!("unknown subcommand: {other}"),
    }
}
