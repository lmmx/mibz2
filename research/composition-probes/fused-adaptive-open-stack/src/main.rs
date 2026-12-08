//! Benchmark, verification, heap-accounting, and Callgrind driver for
//! `decoder-composition--fused-adaptive-open-stack`.

use fused_adaptive_open_stack::pipeline::{
    decode_parallel_sink, decode_seq_sink, BlockEngine, MagicFinder,
};
use fused_adaptive_open_stack::{find_arm, REGISTERED_ARMS};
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
                out.push(NamedCorpus {
                    name: cname.to_string(),
                    bz2: Arc::from(bz2.into_boxed_slice()),
                    raw_len: raw.len(),
                    raw_sha256: sha256_hex(&raw),
                    bz2_sha256: sha256_hex(&fs::read(&p).unwrap()),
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

fn run_one_arm_1t(arm: &str, c: &NamedCorpus, bz_scratch: &mut [u8]) -> u64 {
    let t0 = thread_cpu_ns();
    match arm {
        "C0_ship" => {
            let n = decode_bzreader_sink(&c.bz2, 1, bz_scratch);
            assert_eq!(n, c.raw_len);
        }
        "C0_unfused" => {
            let mut n = 0usize;
            decode_seq_sink(&c.bz2, BlockEngine::UnfusedOpen, |ch| {
                n += ch.len();
                if let Some(&b) = ch.first() {
                    black_box(b);
                }
            })
            .expect("C0_unfused");
            assert_eq!(n, c.raw_len);
        }
        other => {
            let scfg = find_arm(other).unwrap_or_else(|| panic!("unknown arm {other}"));
            let mut n = 0usize;
            decode_seq_sink(&c.bz2, BlockEngine::Stack(scfg), |ch| {
                n += ch.len();
                if let Some(&b) = ch.first() {
                    black_box(b);
                }
            })
            .expect(other);
            assert_eq!(n, c.raw_len);
        }
    }
    thread_cpu_ns() - t0
}

fn run_one_arm_par(arm: &str, threads: usize, c: &NamedCorpus, bz_scratch: &mut [u8]) -> u64 {
    let t0 = Instant::now();
    match arm {
        "C0_ship" => {
            let n = decode_bzreader_sink(&c.bz2, threads, bz_scratch);
            assert_eq!(n, c.raw_len);
        }
        "C0_unfused" => {
            let mut n = 0usize;
            decode_parallel_sink(
                &c.bz2,
                threads,
                BlockEngine::UnfusedOpen,
                MagicFinder::SafeF4,
                |ch| {
                    n += ch.len();
                    if let Some(&b) = ch.first() {
                        black_box(b);
                    }
                },
            )
            .expect("C0_unfused par");
            assert_eq!(n, c.raw_len);
        }
        other => {
            let scfg = find_arm(other).unwrap_or_else(|| panic!("unknown arm {other}"));
            let mut n = 0usize;
            decode_parallel_sink(
                &c.bz2,
                threads,
                BlockEngine::Stack(scfg),
                MagicFinder::SafeF4,
                |ch| {
                    n += ch.len();
                    if let Some(&b) = ch.first() {
                        black_box(b);
                    }
                },
            )
            .expect(other);
            assert_eq!(n, c.raw_len);
        }
    }
    t0.elapsed().as_nanos() as u64
}

fn median_f64(xs: &[f64]) -> f64 {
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

fn iqr_over_med(xs: &[f64]) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n < 4 {
        return 0.0;
    }
    let med = median_f64(&v);
    if med == 0.0 {
        return 0.0;
    }
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    (q3 - q1) / med
}

fn bootstrap_ratio_ci(arm_ns: &[f64], ref_ns: &[f64]) -> (f64, f64, f64, usize) {
    let n = arm_ns.len();
    let mut ratios: Vec<f64> = (0..n).map(|i| arm_ns[i] / ref_ns[i]).collect();
    let med = median_f64(&ratios);
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let mut rng: u64 = 0x9e37_79b9_7f4a_7c15;
    let boots = 2000usize;
    let mut boot_meds = Vec::with_capacity(boots);
    let mut sample = vec![0.0f64; n];
    for _ in 0..boots {
        for s in sample.iter_mut() {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((rng >> 33) as usize) % n;
            *s = ratios[idx];
        }
        boot_meds.push(median_f64(&sample));
    }
    boot_meds.sort_by(|a, b| a.total_cmp(b));
    ratios.sort_by(|a, b| a.total_cmp(b));
    (med, boot_meds[boots * 25 / 1000], boot_meds[boots * 975 / 1000], wins)
}

fn cmd_verify(extra_dir: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    let mut mismatches = 0usize;
    let mut total = 0usize;
    for c in &corpora {
        println!(
            "CORPUS {:18} raw={:10} bz2={:9} bz2_sha={} raw_sha={}",
            c.name,
            c.raw_len,
            c.bz2.len(),
            &c.bz2_sha256[..16],
            &c.raw_sha256[..16]
        );
        for &(arm, scfg) in REGISTERED_ARMS {
            total += 1;
            let mut out = Vec::with_capacity(c.raw_len);
            let st = decode_seq_sink(&c.bz2, BlockEngine::Stack(scfg), |ch| {
                out.extend_from_slice(ch)
            })
            .unwrap_or_else(|e| panic!("{} {}: {:?}", c.name, arm, e));
            let got = sha256_hex(&out);
            if got != c.raw_sha256 {
                eprintln!("MISMATCH {} {}: got {} want {}", c.name, arm, got, c.raw_sha256);
                mismatches += 1;
            }
            if st.peak_heap.endpoint_bytes > 1024 {
                eprintln!(
                    "HEAP_FAIL {} {}: endpoint_bytes={}",
                    c.name, arm, st.peak_heap.endpoint_bytes
                );
                mismatches += 1;
            }
            if st.peak_heap.lanes_bytes > 82 * 1024 {
                eprintln!(
                    "LANES_FAIL {} {}: lanes_bytes={}",
                    c.name, arm, st.peak_heap.lanes_bytes
                );
                mismatches += 1;
            }
        }
    }
    println!(
        "VERIFY_PASS: {} mismatches across {}x{} ({})",
        mismatches,
        corpora.len(),
        REGISTERED_ARMS.len(),
        total
    );
    assert_eq!(mismatches, 0);
}

fn cmd_peakmem(extra_dir: Option<&str>, out_tsv: Option<&str>) {
    let corpora = load_all_corpora(extra_dir);
    let mut buf = String::from(
        "corpus\tarm\ttotal_kib\tedges_kib\tbands_kib\tspelling_kib\tinline_kib\tspill_kib\tendpoint_kib\tlanes_kib\taux_2l_kib\tpairs_2l\tsolo_2l\n",
    );
    let arms = [
        "C1_v2b",
        "M1_H2L_T8",
        "M2_DMTF",
        "M3_DW8_B128_L16",
        "M3_DW12_B128_L16",
        "M3_DW12_B128_L24",
        "M3_DW12_B128_L32",
        "S_DMTF_DW12_L16",
        "S_FULL_T8_DW12_L16",
        "S_FULL_T8_DW12_L32",
    ];
    for c in corpora.iter().filter(|c| c.is_primary || c.name == "text") {
        for &arm in &arms {
            let scfg = find_arm(arm).unwrap();
            let st = decode_seq_sink(&c.bz2, BlockEngine::Stack(scfg), |_| {}).unwrap();
            let h = st.peak_heap;
            buf.push_str(&format!(
                "{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\n",
                c.name,
                arm,
                h.total() as f64 / 1024.0,
                h.edges_bytes as f64 / 1024.0,
                h.bands_bytes as f64 / 1024.0,
                h.spelling_bytes as f64 / 1024.0,
                h.inline_bytes as f64 / 1024.0,
                h.spill_bytes as f64 / 1024.0,
                h.endpoint_bytes as f64 / 1024.0,
                h.lanes_bytes as f64 / 1024.0,
                st.aux_pass_bytes as f64 / 1024.0,
                st.pairs_interleaved,
                st.blocks_solo_2l,
            ));
        }
    }
    print!("{buf}");
    if let Some(path) = out_tsv {
        let mut f = File::create(path).expect("create peakmem tsv");
        f.write_all(buf.as_bytes()).unwrap();
    }
}

fn cmd_callgrind(extra_dir: Option<&str>, corpus_name: &str, arm: &str) {
    let corpora = load_all_corpora(extra_dir);
    let c = corpora
        .iter()
        .find(|x| x.name == corpus_name)
        .unwrap_or_else(|| panic!("corpus {corpus_name} not found"));
    let mut bz_scratch = vec![0u8; 256 * 1024];
    let ns = run_one_arm_1t(arm, c, &mut bz_scratch);
    println!("CG_DONE corpus={} arm={} raw={} cpu_ms={:.3}", c.name, arm, c.raw_len, ns as f64 / 1e6);
}

#[allow(clippy::too_many_arguments)]
fn run_bench_1t(
    corpora: &[NamedCorpus],
    arms: &[&str],
    rounds: usize,
    cold_mb: usize,
    out_tsv: Option<&str>,
) {
    let mut evict_buf = if cold_mb > 0 {
        vec![0u8; cold_mb * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut bz_scratch = vec![0u8; 256 * 1024];
    let mut tsv = String::from(
        "corpus\tcache\tarm\tmed_ms\tiqr_med\tvalid\tratio_vs_c1\tci_lo\tci_hi\twins\tn\tgbps\n",
    );
    let cache_tag = if cold_mb > 0 {
        format!("COLD{}M", cold_mb)
    } else {
        "WARM".to_string()
    };

    for c in corpora {
        // Warmup 1 pass per arm
        for &arm in arms {
            let _ = run_one_arm_1t(arm, c, &mut bz_scratch);
        }
        let mut times: Vec<Vec<f64>> = vec![vec![0.0; rounds]; arms.len()];
        #[allow(clippy::needless_range_loop)]
        for r in 0..rounds {
            // Interleaved rotation across rounds
            for k in 0..arms.len() {
                let idx = (k + r) % arms.len();
                if !evict_buf.is_empty() {
                    evict_l3(&mut evict_buf, r * arms.len() + k);
                }
                let ns = run_one_arm_1t(arms[idx], c, &mut bz_scratch);
                times[idx][r] = ns as f64;
            }
        }
        let c1_idx = arms.iter().position(|&a| a == "C1_v2b").unwrap_or(0);
        println!("=== {} ({}, n={}) ===", c.name, cache_tag, rounds);
        for (i, &arm) in arms.iter().enumerate() {
            let med_ms = median_f64(&times[i]) / 1e6;
            let iqr = iqr_over_med(&times[i]);
            let valid = if iqr <= 0.08 { "V" } else { "X" };
            let (rat, lo, hi, wins) = bootstrap_ratio_ci(&times[i], &times[c1_idx]);
            let gbps = (c.raw_len as f64) / (med_ms * 1e6);
            println!(
                "  {:22} {:7.3}ms  iqr={:.3}({})  vs_C1={:.4} [{:.4},{:.4}] ({:2}/{})  {:.3} GB/s",
                arm, med_ms, iqr, valid, rat, lo, hi, wins, rounds, gbps
            );
            tsv.push_str(&format!(
                "{}\t{}\t{}\t{:.4}\t{:.4}\t{}\t{:.5}\t{:.5}\t{:.5}\t{}\t{}\t{:.4}\n",
                c.name, cache_tag, arm, med_ms, iqr, valid, rat, lo, hi, wins, rounds, gbps
            ));
        }
    }
    if let Some(path) = out_tsv {
        let mut f = File::create(path).expect("create bench tsv");
        f.write_all(tsv.as_bytes()).unwrap();
    }
}

fn run_bench_par2(
    corpora: &[NamedCorpus],
    arms: &[&str],
    rounds: usize,
    out_tsv: Option<&str>,
) {
    let mut bz_scratch = vec![0u8; 256 * 1024];
    let mut tsv = String::from(
        "corpus\tthreads\tarm\tmed_ms\tiqr_med\tvalid\tratio_vs_c1\tci_lo\tci_hi\twins\tn\tgbps\n",
    );
    for c in corpora {
        for &arm in arms {
            let _ = run_one_arm_par(arm, 2, c, &mut bz_scratch);
        }
        let mut times: Vec<Vec<f64>> = vec![vec![0.0; rounds]; arms.len()];
        #[allow(clippy::needless_range_loop)]
        for r in 0..rounds {
            for k in 0..arms.len() {
                let idx = (k + r) % arms.len();
                let ns = run_one_arm_par(arms[idx], 2, c, &mut bz_scratch);
                times[idx][r] = ns as f64;
            }
        }
        let c1_idx = arms.iter().position(|&a| a == "C1_v2b").unwrap_or(0);
        println!("=== {} (PAR t=2, n={}) ===", c.name, rounds);
        for (i, &arm) in arms.iter().enumerate() {
            let med_ms = median_f64(&times[i]) / 1e6;
            let iqr = iqr_over_med(&times[i]);
            let valid = if iqr <= 0.08 { "V" } else { "X" };
            let (rat, lo, hi, wins) = bootstrap_ratio_ci(&times[i], &times[c1_idx]);
            let gbps = (c.raw_len as f64) / (med_ms * 1e6);
            println!(
                "  {:22} {:7.3}ms  iqr={:.3}({})  vs_C1={:.4} [{:.4},{:.4}] ({:2}/{})  {:.3} GB/s",
                arm, med_ms, iqr, valid, rat, lo, hi, wins, rounds, gbps
            );
            tsv.push_str(&format!(
                "{}\t2\t{}\t{:.4}\t{:.4}\t{}\t{:.5}\t{:.5}\t{:.5}\t{}\t{}\t{:.4}\n",
                c.name, arm, med_ms, iqr, valid, rat, lo, hi, wins, rounds, gbps
            ));
        }
    }
    if let Some(path) = out_tsv {
        let mut f = File::create(path).expect("create par2 tsv");
        f.write_all(tsv.as_bytes()).unwrap();
    }
}

fn cmd_dump_corpora(extra_dir: Option<&str>, out_dir: &str) {
    fs::create_dir_all(out_dir).expect("create dump dir");
    for c in load_all_corpora(extra_dir) {
        let p = Path::new(out_dir).join(format!("{}.bz2", c.name));
        fs::write(&p, &*c.bz2).expect("write bz2");
        println!("DUMP {}\t{}\t{}", c.name, c.raw_len, c.bz2.len());
    }
}

fn cmd_callgrind_file(bz2_path: &str, arm: &str) {
    let bz2: Arc<[u8]> = Arc::from(fs::read(bz2_path).expect("read bz2").into_boxed_slice());
    let mut bz_scratch = vec![0u8; 256 * 1024];
    let t0 = thread_cpu_ns();
    let mut n = 0usize;
    match arm {
        "C0_ship" => {
            n = decode_bzreader_sink(&bz2, 1, &mut bz_scratch);
        }
        "C0_unfused" => {
            decode_seq_sink(&bz2, BlockEngine::UnfusedOpen, |ch| {
                n += ch.len();
                if let Some(&b) = ch.first() {
                    black_box(b);
                }
            })
            .expect("C0_unfused");
        }
        other => {
            let scfg = find_arm(other).unwrap_or_else(|| panic!("unknown arm {other}"));
            decode_seq_sink(&bz2, BlockEngine::Stack(scfg), |ch| {
                n += ch.len();
                if let Some(&b) = ch.first() {
                    black_box(b);
                }
            })
            .expect(other);
        }
    }
    let ns = thread_cpu_ns() - t0;
    println!(
        "CG_DONE file={} arm={} raw={} cpu_ms={:.3}",
        bz2_path,
        arm,
        n,
        ns as f64 / 1e6
    );
}

fn cmd_tables(extra_dir: Option<&str>) {
    use fused_adaptive_open_stack::huff_2l::{parse_block_header_2l, LaneScratch};
    use fused_scan_mtf::magic::{find_magics, MagicKind};

    let mut sc = LaneScratch::default();
    println!("corpus\tblocks\tmin_used\tmax_used\tmean_used\tpairs_le6\tpairs_le8\tpairs_uniform\ttotal_pairs");
    for c in load_all_corpora(extra_dir) {
        let hits = find_magics(&c.bz2);
        let mut blks: Vec<(u32, bool)> = Vec::new();
        for h in hits {
            if h.kind != MagicKind::Block || h.bit < 32 {
                continue;
            }
            if let Ok(hdr) = parse_block_header_2l(&c.bz2, h.bit, 9, &mut sc) {
                blks.push((hdr.used_tables, hdr.any_multi));
            }
        }
        let n = blks.len();
        let min_u = blks.iter().map(|x| x.0).min().unwrap_or(0);
        let max_u = blks.iter().map(|x| x.0).max().unwrap_or(0);
        let mean_u = if n > 0 {
            blks.iter().map(|x| x.0 as f64).sum::<f64>() / (n as f64)
        } else {
            0.0
        };
        let mut le6 = 0usize;
        let mut le8 = 0usize;
        let mut unif = 0usize;
        let pairs = n / 2;
        for i in 0..pairs {
            let sum = blks[2 * i].0 + blks[2 * i + 1].0;
            if sum <= 6 {
                le6 += 1;
            }
            if sum <= 8 {
                le8 += 1;
            }
            if !blks[2 * i].1 && !blks[2 * i + 1].1 {
                unif += 1;
            }
        }
        println!(
            "{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}",
            c.name, n, min_u, max_u, mean_u, le6, le8, unif, pairs
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage: {} <verify|peakmem|tables|dump-corpora|callgrind|callgrind-file|bench1t|bench-guards|bench-par2> ...",
            args[0]
        );
        std::process::exit(1);
    }
    let cmd = args[1].as_str();
    match cmd {
        "verify" => {
            let extra = args.get(2).map(|s| s.as_str());
            cmd_verify(extra);
        }
        "peakmem" => {
            let extra = args.get(2).map(|s| s.as_str());
            let out = args.get(3).map(|s| s.as_str());
            cmd_peakmem(extra, out);
        }
        "tables" => {
            let extra = args.get(2).map(|s| s.as_str());
            cmd_tables(extra);
        }
        "dump-corpora" => {
            let extra = args.get(2).map(|s| s.as_str());
            let out_dir = args.get(3).expect("out dir");
            cmd_dump_corpora(extra, out_dir);
        }
        "callgrind" => {
            let extra = args.get(2).map(|s| s.as_str());
            let corpus = args.get(3).expect("corpus name");
            let arm = args.get(4).expect("arm name");
            cmd_callgrind(extra, corpus, arm);
        }
        "callgrind-file" => {
            let path = args.get(2).expect("bz2 path");
            let arm = args.get(3).expect("arm name");
            cmd_callgrind_file(path, arm);
        }
        "bench1t" => {
            let extra = args.get(2).map(|s| s.as_str());
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
            let cold_mb: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(64);
            let arms_csv = args.get(5).expect("comma-separated arms");
            let out = args.get(6).map(|s| s.as_str());
            let arms: Vec<&str> = arms_csv.split(',').collect();
            let all = load_all_corpora(extra);
            let primary: Vec<NamedCorpus> = all.into_iter().filter(|c| c.is_primary).collect();
            run_bench_1t(&primary, &arms, rounds, cold_mb, out);
        }
        "bench-guards" => {
            let extra = args.get(2).map(|s| s.as_str());
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
            let cold_mb: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(64);
            let arms_csv = args.get(5).expect("comma-separated arms");
            let out = args.get(6).map(|s| s.as_str());
            let arms: Vec<&str> = arms_csv.split(',').collect();
            let all = load_all_corpora(extra);
            let guards: Vec<NamedCorpus> = all.into_iter().filter(|c| !c.is_primary).collect();
            run_bench_1t(&guards, &arms, rounds, cold_mb, out);
        }
        "bench-par2" => {
            let extra = args.get(2).map(|s| s.as_str());
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
            let arms_csv = args.get(4).expect("comma-separated arms");
            let out = args.get(5).map(|s| s.as_str());
            let arms: Vec<&str> = arms_csv.split(',').collect();
            let all = load_all_corpora(extra);
            let primary: Vec<NamedCorpus> = all.into_iter().filter(|c| c.is_primary).collect();
            run_bench_par2(&primary, &arms, rounds, out);
        }
        other => panic!("unknown command {other}"),
    }
}
