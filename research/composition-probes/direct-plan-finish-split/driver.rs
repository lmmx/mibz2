use mibz2::split_probe::{self, FinishSched, SplitMode};
use std::env;
use std::fs;
use std::io::Write;
use std::time::Instant;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[derive(Default)]
struct Rusage {
    user_ms: f64,
    sys_ms: f64,
    minflt: i64,
    majflt: i64,
    maxrss_kb: i64,
}

fn rusage_self() -> Rusage {
    let mut r = Rusage::default();
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(after) = stat.rsplit_once(')') {
            let fields: Vec<&str> = after.1.split_whitespace().collect();
            if fields.len() > 14 {
                r.minflt = fields[7].parse().unwrap_or(0);
                r.majflt = fields[9].parse().unwrap_or(0);
                r.user_ms = fields[11].parse::<f64>().unwrap_or(0.0) * 10.0;
                r.sys_ms = fields[12].parse::<f64>().unwrap_or(0.0) * 10.0;
            }
        }
    }
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                r.maxrss_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            }
        }
    }
    r
}

fn dispatch_arm(data: &[u8], arm: &str, workers: usize, arg: usize) -> Option<Vec<u8>> {
    match arm {
        "base" => split_probe::decode_base(data, workers).map(|(v, _)| v),
        "fused" => split_probe::decode_fused_scan(data, workers).map(|(v, _)| v),
        "split_strict_3_1" => split_probe::decode_role_split(data, 3, 1, 4 * workers, SplitMode::Strict).map(|(v, _)| v),
        "split_elastic_3_1" => split_probe::decode_role_split(data, 3, 1, 4 * workers, SplitMode::Elastic).map(|(v, _)| v),
        "split_strict_2_2" => split_probe::decode_role_split(data, 2, 2, 4 * workers, SplitMode::Strict).map(|(v, _)| v),
        "split_elastic_2_2" => split_probe::decode_role_split(data, 2, 2, 4 * workers, SplitMode::Elastic).map(|(v, _)| v),
        "split_strict_p_f" => {
            let p = arg.max(1);
            let f = workers.saturating_sub(p).max(1);
            split_probe::decode_role_split(data, p, f, 4 * workers, SplitMode::Strict).map(|(v, _)| v)
        }
        "split_smt" => {
            let f = arg.max(1);
            split_probe::decode_role_split(data, workers, f, 4 * workers, SplitMode::Strict).map(|(v, _)| v)
        }
        "wave" => split_probe::decode_wave(data, workers, arg.max(workers)).map(|(v, _)| v),
        "tp_atomic_keep" => split_probe::decode_two_phase(data, workers, workers, false, FinishSched::Atomic, usize::MAX).map(|(v, _)| v),
        "tp_atomic_drop" => split_probe::decode_two_phase(data, workers, workers, true, FinishSched::Atomic, usize::MAX).map(|(v, _)| v),
        "tp_contig_keep" => split_probe::decode_two_phase(data, workers, workers, false, FinishSched::Contiguous, usize::MAX).map(|(v, _)| v),
        "tp_contig_drop" => split_probe::decode_two_phase(data, workers, workers, true, FinishSched::Contiguous, usize::MAX).map(|(v, _)| v),
        "tp_lpt_drop" => split_probe::decode_two_phase(data, workers, workers, true, FinishSched::Lpt, usize::MAX).map(|(v, _)| v),
        "tp_cap" => {
            let cap = arg.max(1) << 20;
            split_probe::decode_two_phase(data, workers, workers, true, FinishSched::Contiguous, cap).map(|(v, _)| v)
        }
        "public" => mibz2::decode_parallel(data, workers).ok(),
        _ => panic!("unknown arm: {arm}"),
    }
}

fn bzip2_encode(raw: &[u8], level: &str) -> Vec<u8> {
    let mut child = std::process::Command::new("bzip2")
        .arg(level)
        .arg("-c")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    let mut stdin = child.stdin.take().unwrap();
    let out = std::thread::scope(|s| {
        let w = s.spawn(move || stdin.write_all(raw).unwrap());
        let o = child.wait_with_output().unwrap();
        w.join().unwrap();
        o
    });
    assert!(out.status.success());
    out.stdout
}

fn synth_text(n: usize) -> Vec<u8> {
    let line = b"The quick brown fox jumps over the lazy dog 0123456789 while bzip2 transforms blocks cleanly.\n";
    let mut v = Vec::with_capacity(n);
    let mut i = 0usize;
    while v.len() < n {
        let mut s = line.to_vec();
        let tag = format!("rec={i:06} ");
        s.splice(0..0, tag.bytes());
        let take = (n - v.len()).min(s.len());
        v.extend_from_slice(&s[..take]);
        i += 1;
    }
    v
}

fn synth_random(n: usize) -> Vec<u8> {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    (0..n)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 33) as u8
        })
        .collect()
}

fn synth_records(n: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity(n);
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut i = 0u64;
    while v.len() < n {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let r = format!(
            "{{\"id\":\"Q{}\",\"type\":\"item\",\"val\":{},\"flag\":{}}}\n",
            (seed >> 24) % 50000,
            i % 997,
            seed & 1
        );
        let take = (n - v.len()).min(r.len());
        v.extend_from_slice(&r.as_bytes()[..take]);
        i += 1;
    }
    v
}

fn synth_pattern(n: usize) -> Vec<u8> {
    b"abcdefghij".iter().copied().cycle().take(n).collect()
}

fn synth_runs(n: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity(n);
    let mut b = 0u8;
    let mut len = 5usize;
    while v.len() < n {
        let take = (n - v.len()).min(len);
        v.extend(std::iter::repeat_n(b, take));
        b = b.wrapping_add(7);
        len = (len * 3 + 11) % 300 + 1;
    }
    v
}

fn main() {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("blocks") => {
            let data = fs::read(&args[2]).expect("read bz2");
            let out_csv = &args[3];
            let (stats, scan_ns, cap) = split_probe::measure_blocks(&data, 4).expect("measure_blocks");
            let mut csv = String::from(
                "index,bit,level,in_bytes,out_bytes,is_program,is_settled,plan_ns,finish_warm_ns,finish_fresh_ns,pre_len,pre_cap,runs_len,prog_heap_bytes,slots_bytes,widths_bytes,long_bytes,segs_bytes,arena_bytes,tape_bytes\n",
            );
            for s in &stats {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    s.index, s.bit, s.level, s.in_bytes, s.out_bytes, s.is_program as u8, s.is_settled as u8,
                    s.plan_ns, s.finish_warm_ns, s.finish_fresh_ns, s.pre_len, s.pre_cap, s.runs_len,
                    s.prog_heap_bytes, s.slots_bytes, s.widths_bytes, s.long_bytes, s.segs_bytes, s.arena_bytes, s.tape_bytes
                ));
            }
            fs::write(out_csv, csv).expect("write csv");
            let plan_ms: f64 = stats.iter().map(|s| s.plan_ns as f64).sum::<f64>() / 1e6;
            let fw_ms: f64 = stats.iter().map(|s| s.finish_warm_ns as f64).sum::<f64>() / 1e6;
            let ff_ms: f64 = stats.iter().map(|s| s.finish_fresh_ns as f64).sum::<f64>() / 1e6;
            let tot_out: usize = stats.iter().map(|s| s.out_bytes).sum();
            let tot_prog: usize = stats.iter().map(|s| s.prog_heap_bytes).sum();
            let tot_tape: usize = stats.iter().map(|s| s.tape_bytes).sum();
            let n_prog = stats.iter().filter(|s| s.is_program).count();
            println!(
                "blocks={} open_prog={} out={}B budget_cap={}B scan={:.2}ms plan={:.2}ms finish_warm={:.2}ms finish_fresh={:.2}ms prog_heap={:.2}MiB tape={:.2}MiB total_pending={:.2}MiB",
                stats.len(), n_prog, tot_out, cap, scan_ns as f64 / 1e6, plan_ms, fw_ms, ff_ms,
                tot_prog as f64 / 1048576.0, tot_tape as f64 / 1048576.0,
                (tot_prog + tot_tape) as f64 / 1048576.0
            );
        }
        Some("handoff") => {
            let data = fs::read(&args[2]).expect("read bz2");
            let workers: usize = args[3].parse().unwrap();
            let (out, same, cross, peak, count) =
                split_probe::decode_base_traced(&data, workers).expect("decode_base_traced");
            let exp = mibz2::decode_parallel(&data, workers).expect("ref");
            assert_eq!(out, exp);
            println!(
                "workers={workers} blocks={count} same={same} cross={cross} cross_pct={:.2}% peak_pending={peak}",
                100.0 * cross as f64 / count.max(1) as f64
            );
        }
        Some("run") => {
            let data = fs::read(&args[2]).expect("read bz2");
            let arm = &args[3];
            let workers: usize = args[4].parse().unwrap();
            let arg: usize = args.get(5).map(|s| s.parse().unwrap()).unwrap_or(0);
            let r0 = rusage_self();
            let t0 = Instant::now();
            let out = dispatch_arm(&data, arm, workers, arg);
            let api_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let r1 = rusage_self();
            let ok = out.is_some();
            let (len, h) = match &out {
                Some(v) => (v.len(), fnv1a64(v)),
                None => (0, 0),
            };
            let td = Instant::now();
            drop(out);
            let drop_ms = td.elapsed().as_secs_f64() * 1000.0;
            let r2 = rusage_self();
            let user_ms = r1.user_ms - r0.user_ms;
            let sys_ms = r1.sys_ms - r0.sys_ms;
            println!(
                "{{\"arm\":\"{arm}\",\"workers\":{workers},\"arg\":{arg},\"ok\":{ok},\"api_ms\":{api_ms:.4},\"user_ms\":{user_ms:.4},\"sys_ms\":{sys_ms:.4},\"cpu_ms\":{:.4},\"minflt\":{},\"majflt\":{},\"rss_kb\":{},\"drop_ms\":{drop_ms:.4},\"out_len\":{len},\"fnv64\":\"{h:016x}\"}}",
                user_ms + sys_ms,
                r1.minflt - r0.minflt,
                r1.majflt - r0.majflt,
                r2.maxrss_kb,
            );
        }
        Some("verify") => {
            let data = fs::read(&args[2]).expect("read bz2");
            let exp = mibz2::decode_parallel(&data, 4).expect("ref");
            let exp_h = fnv1a64(&exp);
            let arms: &[(&str, usize, usize)] = &[
                ("base", 4, 0),
                ("fused", 4, 0),
                ("split_strict_3_1", 4, 0),
                ("split_elastic_3_1", 4, 0),
                ("split_strict_2_2", 4, 0),
                ("split_elastic_2_2", 4, 0),
                ("split_smt", 4, 2),
                ("wave", 4, 16),
                ("wave", 4, 32),
                ("wave", 4, 64),
                ("tp_atomic_keep", 4, 0),
                ("tp_atomic_drop", 4, 0),
                ("tp_contig_keep", 4, 0),
                ("tp_contig_drop", 4, 0),
                ("tp_lpt_drop", 4, 0),
            ];
            for &(arm, w, arg) in arms {
                let got = dispatch_arm(&data, arm, w, arg).unwrap_or_else(|| panic!("{arm} returned None"));
                assert_eq!(got.len(), exp.len(), "{arm} len mismatch");
                assert_eq!(fnv1a64(&got), exp_h, "{arm} hash mismatch");
                assert_eq!(got, exp, "{arm} byte mismatch");
            }
            println!("verify OK: {} bytes hash={exp_h:016x} across {} arms", exp.len(), arms.len());
        }
        Some("stress") => {
            let out_dir = args.get(2).map(String::as_str);
            let cases: Vec<(&str, Vec<u8>)> = vec![
                ("text_2m_9", bzip2_encode(&synth_text(2 << 20), "-9")),
                ("text_2m_1", bzip2_encode(&synth_text(2 << 20), "-1")),
                ("records_2m_9", bzip2_encode(&synth_records(2 << 20), "-9")),
                ("random_1m_9", bzip2_encode(&synth_random(1 << 20), "-9")),
                ("runs_2m_9", bzip2_encode(&synth_runs(2 << 20), "-9")),
                ("pattern_2m_1", bzip2_encode(&synth_pattern(2 << 20), "-1")),
                ("multistream", {
                    let mut v = bzip2_encode(&synth_text(400_000), "-1");
                    v.extend(bzip2_encode(&synth_records(300_000), "-5"));
                    v.extend(bzip2_encode(&synth_runs(200_000), "-9"));
                    v
                }),
            ];
            let arms: &[(&str, usize, usize)] = &[
                ("base", 4, 0),
                ("fused", 4, 0),
                ("split_strict_3_1", 4, 0),
                ("split_elastic_3_1", 4, 0),
                ("wave", 4, 8),
                ("wave", 4, 32),
                ("tp_contig_drop", 4, 0),
                ("tp_atomic_drop", 4, 0),
                ("tp_lpt_drop", 4, 0),
            ];
            for (name, enc) in &cases {
                if let Some(d) = out_dir {
                    fs::write(format!("{d}/{name}.bz2"), enc).unwrap();
                }
                let exp = mibz2::decode_parallel(enc, 4).expect("ref");
                for &(arm, w, arg) in arms {
                    let got = dispatch_arm(enc, arm, w, arg);
                    match got {
                        Some(v) => assert_eq!(v, exp, "stress {name} arm {arm}"),
                        None => {
                            // Refusal is valid only when fallback matches production (e.g., fused/pattern growth)
                            assert!(arm == "fused" || arm == "wave" || arm == "tp_contig_drop" || arm == "tp_atomic_drop" || arm == "tp_lpt_drop" || arm == "split_strict_3_1" || arm == "split_elastic_3_1");
                        }
                    }
                }
                println!("stress {name}: enc={}B dec={}B OK", enc.len(), exp.len());
            }
            // Malformed / edge inputs must refuse cleanly (None) on every arm.
            let sample = &cases[0].1;
            let mut bad_cases: Vec<(&str, Vec<u8>)> = vec![
                ("empty", vec![]),
                ("header_only", b"BZh9".to_vec()),
                ("trunc_1", sample[..sample.len() - 1].to_vec()),
                ("trunc_half", sample[..sample.len() / 2].to_vec()),
            ];
            for at in [10, sample.len() / 3, sample.len() - 6] {
                let mut b = sample.clone();
                b[at] ^= 0x10;
                bad_cases.push(("corrupt", b));
            }
            for (name, bad) in &bad_cases {
                for &(arm, w, arg) in arms {
                    let got = dispatch_arm(bad, arm, w, arg);
                    if let Some(v) = got {
                        let exp = mibz2::decode_parallel(bad, 4).expect("ref accepted");
                        assert_eq!(v, exp, "bad {name} arm {arm}");
                    }
                }
            }
            // Memory-cap refusal check for two_phase (cap=1 byte refuses cleanly).
            let r = split_probe::decode_two_phase(&cases[0].1, 4, 4, true, FinishSched::Contiguous, 1);
            assert!(r.is_none(), "expected mem_cap refusal");
            println!("stress malformed + mem_cap OK");
        }
        Some("cache") => {
            let data = fs::read(&args[2]).expect("read bz2");
            let mode = &args[3];
            let p: usize = args[4].parse().unwrap();
            let wk: usize = args[5].parse().unwrap();
            let mb: usize = args[6].parse().unwrap();
            let (cnt, tot) = split_probe::cache_model_run(&data, mode, p, wk, mb).expect("cache");
            println!("cache mode={mode} p={p} wave_k={wk} blocks={cnt} out={tot}");
        }
        _ => {
            eprintln!("usage: split_driver <blocks|handoff|run|verify|stress|cache> ...");
            std::process::exit(2);
        }
    }
}
