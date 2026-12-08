#![forbid(unsafe_code)]
//! CLI harness for `zero-memset-clamped-direct-open`:
//! - `verify <corpus> [--edges]` — exact SHA-256 + route parity across all arms (`1T` + `par2`)
//! - `bench-1t <corpus> --rounds N [--cold16] [--arms a,b,...]` — paired interleaved `COLD64M`
//! - `bench-par <corpus> --threads T --rounds N [--arms a,b,...]` — paired interleaved parallel
//! - `one <arm> <corpus> [--threads T] [--cold16]` — single-arm run for Callgrind / `VmHWM`

use std::fs;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use zero_memset_clamped_direct_open::{
    decode_arm_sink, decode_arm_sink_arc, find_arm, verify_edges_differential, ArmSpec, Sha256,
    ARMS,
};

fn read_proc_cpu_ns() -> u64 {
    // Parse `/proc/self/stat` utime + stime (clock ticks) AND `/proc/self/schedstat` sum_exec_runtime (ns).
    if let Ok(s) = fs::read_to_string("/proc/self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(ns) = first.parse::<u64>() {
                if ns > 0 {
                    return ns;
                }
            }
        }
    }
    0
}

fn read_thread_cpu_ns() -> u64 {
    if let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(ns) = first.parse::<u64>() {
                if ns > 0 {
                    return ns;
                }
            }
        }
    }
    read_proc_cpu_ns()
}

fn read_vmhwm_kib() -> usize {
    if let Ok(s) = fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<usize>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

/// 64 MiB cache-thrash buffer to flush L2/L3 cold before every timed arm.
struct ColdFlush {
    buf: Vec<u8>,
    acc: u64,
}

impl ColdFlush {
    fn new() -> Self {
        Self {
            buf: vec![0xA5u8; 64 * 1024 * 1024],
            acc: 0,
        }
    }

    #[inline(never)]
    fn flush(&mut self) {
        let mut s = self.acc;
        let len = self.buf.len();
        let mut i = 0usize;
        while i < len {
            let v = self.buf[i].wrapping_add(1);
            self.buf[i] = v;
            s = s.wrapping_add(u64::from(v));
            i += 64;
        }
        self.acc = black_box(s);
    }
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

fn iqr_pct(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n < 4 {
        return 0.0;
    }
    let q1 = s[n / 4];
    let q3 = s[(3 * n) / 4];
    let med = median(&s);
    if med > 0.0 {
        100.0 * (q3 - q1) / med
    } else {
        0.0
    }
}

/// Deterministic bootstrap 95% CI of paired ratio `median(a_i / b_i)`.
fn paired_ratio_ci(a: &[f64], b: &[f64]) -> (f64, f64, f64, usize) {
    let n = a.len().min(b.len());
    let ratios: Vec<f64> = (0..n).map(|i| a[i] / b[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&ratios);
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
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
    boots.sort_by(|x, y| x.total_cmp(y));
    (med, boots[50], boots[1950], wins)
}

fn select_arms(spec: Option<&str>) -> Vec<ArmSpec> {
    match spec {
        None => ARMS.to_vec(),
        Some(list) => list
            .split(',')
            .map(|name| find_arm(name.trim()).unwrap_or_else(|| panic!("unknown arm: {name}")))
            .collect(),
    }
}

fn cmd_verify(corpus: &str, check_edges: bool) {
    let data = fs::read(corpus).expect("read corpus");
    let mut ship_sha = Sha256::new();
    let ship_arm = find_arm("C0_ship").unwrap();
    let ship_st =
        decode_arm_sink(ship_arm, &data, 1, false, |s| ship_sha.update(s)).expect("C0_ship decode");
    let exp_hex = ship_sha.finalize_hex();
    println!(
        "verify {corpus}: {} B compressed -> {} B raw, sha256={exp_hex}",
        data.len(),
        ship_st.total_bytes
    );

    let mut checks = 0usize;
    for &arm in ARMS {
        for &(threads, cold16) in &[(1usize, false), (1usize, true), (2usize, false)] {
            if arm.is_shipped && cold16 {
                continue;
            }
            let mut h = Sha256::new();
            let st =
                decode_arm_sink(arm, &data, threads, cold16, |s| h.update(s)).unwrap_or_else(|e| {
                    panic!("FAIL arm={} t={threads} cold16={cold16}: {e:?}", arm.name)
                });
            let got_hex = h.finalize_hex();
            assert_eq!(
                st.total_bytes, ship_st.total_bytes,
                "len mismatch arm={} t={threads}",
                arm.name
            );
            assert_eq!(
                got_hex, exp_hex,
                "sha256 mismatch arm={} t={threads}",
                arm.name
            );
            checks += 1;
            if threads == 1 && !cold16 {
                println!(
                    "  PASS {:<26} open={}/{:<3} hdr_nonopen={:<3} seg={:<3} col={:<3} chim={} open_heap={:.1} KiB",
                    arm.name,
                    st.routes.blocks_open_streamed,
                    st.routes.blocks_open_maxruns,
                    st.blocks_hdr_nonopen,
                    st.routes.blocks_sparse_segmented,
                    st.routes.blocks_col_initial,
                    st.routes.blocks_chimeric_replay,
                    st.peak_open_heap.total_bytes as f64 / 1024.0
                );
            }
        }
    }
    if check_edges {
        let n_checked = verify_edges_differential(&data).expect("edge differential verify");
        println!("  EDGES_EXACT: {n_checked} streamed Open blocks bit-exact across Aos6/DirectP32/Aos6U128/Aos4U128");
    }
    println!("VERIFY_ALL_PASS checks={checks}");
}

fn cmd_bench_1t(corpus: &str, rounds: usize, cold16: bool, arms_arg: Option<&str>) {
    let data = fs::read(corpus).expect("read corpus");
    let arms = select_arms(arms_arg);
    let mut flusher = ColdFlush::new();
    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut heap_kib: Vec<f64> = vec![0.0; arms.len()];
    // Warm-up check on first arm to establish reference checksum.
    let mut ref_sha = Sha256::new();
    let st0 = decode_arm_sink(arms[0], &data, 1, cold16, |s| ref_sha.update(s)).expect("warmup");
    let raw_bytes = st0.total_bytes;
    let ref_hex = ref_sha.finalize_hex();

    println!(
        "=== BENCH-1T corpus={corpus} ({raw_bytes} B raw) rounds={rounds} cold16={cold16} COLD64M ==="
    );
    for r in 0..rounds {
        // Rotate order across rounds to cancel thermal/order drift.
        for step in 0..arms.len() {
            let idx = (step + r) % arms.len();
            let arm = arms[idx];
            flusher.flush();
            let c0 = read_thread_cpu_ns();
            let w0 = Instant::now();
            let mut sum = 0u64;
            let st = decode_arm_sink(arm, &data, 1, cold16, |s| {
                sum = sum.wrapping_add(s.len() as u64);
                if !s.is_empty() {
                    sum = sum.wrapping_add(u64::from(s[0]) ^ u64::from(s[s.len() - 1]));
                }
            })
            .expect("decode");
            let w_ms = w0.elapsed().as_secs_f64() * 1000.0;
            let c1 = read_thread_cpu_ns();
            let c_ms = if c1 > c0 {
                (c1 - c0) as f64 / 1e6
            } else {
                w_ms
            };
            black_box(sum);
            assert_eq!(st.total_bytes, raw_bytes);
            cpu_ms[idx].push(c_ms);
            wall_ms[idx].push(w_ms);
            heap_kib[idx] = st.peak_open_heap.total_bytes as f64 / 1024.0;
        }
    }

    // Reference arm is index 0 (or C4_2487_v7_smart / C1_2391 if present).
    let ref_idx = arms
        .iter()
        .position(|a| a.name == "C4_2487_v7_smart")
        .or_else(|| arms.iter().position(|a| a.name == "C1_2391"))
        .unwrap_or(0);
    println!("ref_sha256={ref_hex} ref_arm={}", arms[ref_idx].name);
    println!(
        "{:<26} {:>9} {:>7} {:>9} {:>24} {:>6} {:>9}",
        "arm", "cpu_ms", "iqr%", "wall_ms", "cpu_ratio_vs_ref[95%CI]", "wins", "heap_KiB"
    );
    for (i, arm) in arms.iter().enumerate() {
        let cm = median(&cpu_ms[i]);
        let wm = median(&wall_ms[i]);
        let iqr = iqr_pct(&cpu_ms[i]);
        let (rm, lo, hi, wins) = paired_ratio_ci(&cpu_ms[i], &cpu_ms[ref_idx]);
        println!(
            "{:<26} {:>9.2} {:>6.2}% {:>9.2}  {:>6.4} [{:>6.4}, {:>6.4}] {:>2}/{:<2}  {:>8.1}",
            arm.name, cm, iqr, wm, rm, lo, hi, wins, rounds, heap_kib[i]
        );
    }
    println!("# RAW_ROUNDS_CPU_MS");
    for (i, arm) in arms.iter().enumerate() {
        let vals: Vec<String> = cpu_ms[i].iter().map(|v| format!("{v:.3}")).collect();
        println!("{}\t{}", arm.name, vals.join("\t"));
    }
}

fn cmd_bench_par(corpus: &str, threads: usize, rounds: usize, arms_arg: Option<&str>) {
    let data: Arc<[u8]> = fs::read(corpus).expect("read corpus").into();
    let arms = select_arms(arms_arg);
    let mut flusher = ColdFlush::new();
    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];

    let st0 = decode_arm_sink_arc(arms[0], &data, threads, false, |_| {}).expect("warmup");
    let raw_bytes = st0.total_bytes;

    println!(
        "=== BENCH-PAR t={threads} corpus={corpus} ({raw_bytes} B raw) rounds={rounds} COLD64M ==="
    );
    for r in 0..rounds {
        for step in 0..arms.len() {
            let idx = (step + r) % arms.len();
            let arm = arms[idx];
            flusher.flush();
            let c0 = read_proc_cpu_ns();
            let w0 = Instant::now();
            let mut sum = 0u64;
            let st = decode_arm_sink_arc(arm, &data, threads, false, |s| {
                sum = sum.wrapping_add(s.len() as u64);
            })
            .expect("decode");
            let w_ms = w0.elapsed().as_secs_f64() * 1000.0;
            let c1 = read_proc_cpu_ns();
            let c_ms = if c1 > c0 {
                (c1 - c0) as f64 / 1e6
            } else {
                w_ms
            };
            black_box(sum);
            assert_eq!(st.total_bytes, raw_bytes);
            wall_ms[idx].push(w_ms);
            cpu_ms[idx].push(c_ms);
        }
    }

    let ref_idx = arms
        .iter()
        .position(|a| a.name == "C2_2483_hdr")
        .or_else(|| arms.iter().position(|a| a.name == "C1_2391"))
        .unwrap_or(0);
    println!("ref_arm={}", arms[ref_idx].name);
    println!(
        "{:<26} {:>9} {:>24} {:>6} {:>9} {:>24}",
        "arm", "wall_ms", "wall_ratio[95%CI]", "wins", "cpu_ms", "cpu_ratio[95%CI]"
    );
    for (i, arm) in arms.iter().enumerate() {
        let wm = median(&wall_ms[i]);
        let cm = median(&cpu_ms[i]);
        let (wrm, wlo, whi, wwins) = paired_ratio_ci(&wall_ms[i], &wall_ms[ref_idx]);
        let (crm, clo, chi, _) = paired_ratio_ci(&cpu_ms[i], &cpu_ms[ref_idx]);
        println!(
            "{:<26} {:>9.2}  {:>6.4} [{:>6.4}, {:>6.4}] {:>2}/{:<2}  {:>9.2}  {:>6.4} [{:>6.4}, {:>6.4}]",
            arm.name, wm, wrm, wlo, whi, wwins, rounds, cm, crm, clo, chi
        );
    }
}

fn cmd_one(arm_name: &str, corpus: &str, threads: usize, cold16: bool) {
    let arm = find_arm(arm_name).unwrap_or_else(|| panic!("unknown arm: {arm_name}"));
    let data: Arc<[u8]> = fs::read(corpus).expect("read corpus").into();
    let mut sum = 0u64;
    let w0 = Instant::now();
    let st = decode_arm_sink_arc(arm, &data, threads, cold16, |s| {
        sum = sum.wrapping_add(s.len() as u64);
    })
    .expect("decode");
    let w_ms = w0.elapsed().as_secs_f64() * 1000.0;
    black_box(sum);
    let vmhwm = read_vmhwm_kib();
    println!(
        "arm={} t={} cold16={} bytes={} wall_ms={:.2} vmhwm_kib={} open_heap_kib={:.1} edges_kib={:.1} own_tape_kib={:.1} shared_u16_kib={:.1} hdr_nonopen={}",
        arm.name,
        threads,
        cold16,
        st.total_bytes,
        w_ms,
        vmhwm,
        st.peak_open_heap.total_bytes as f64 / 1024.0,
        st.peak_open_heap.edges_bytes as f64 / 1024.0,
        st.peak_open_heap.own_tape_bytes as f64 / 1024.0,
        st.peak_open_heap.shared_u16_bytes as f64 / 1024.0,
        st.blocks_hdr_nonopen,
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: zmcd <verify|bench-1t|bench-par|one> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => {
            let corpus = &args[2];
            let edges = args.iter().any(|a| a == "--edges");
            cmd_verify(corpus, edges);
        }
        "bench-1t" => {
            let corpus = &args[2];
            let mut rounds = 7usize;
            let mut cold16 = false;
            let mut arms: Option<&str> = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cold16" => {
                        cold16 = true;
                        i += 1;
                    }
                    "--arms" => {
                        arms = Some(&args[i + 1]);
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            cmd_bench_1t(corpus, rounds, cold16, arms);
        }
        "bench-par" => {
            let corpus = &args[2];
            let mut threads = 2usize;
            let mut rounds = 7usize;
            let mut arms: Option<&str> = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--threads" => {
                        threads = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--arms" => {
                        arms = Some(&args[i + 1]);
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            cmd_bench_par(corpus, threads, rounds, arms);
        }
        "one" => {
            let arm = &args[2];
            let corpus = &args[3];
            let mut threads = 1usize;
            let mut cold16 = false;
            let mut i = 4;
            while i < args.len() {
                match args[i].as_str() {
                    "--threads" => {
                        threads = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cold16" => {
                        cold16 = true;
                        i += 1;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            cmd_one(arm, corpus, threads, cold16);
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
