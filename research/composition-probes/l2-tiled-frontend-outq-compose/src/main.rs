//! CLI verification, heap audit, Callgrind target, and paired rotating benchmark harness
//! for `decoder-composition--l2-tiled-frontend-outq-compose`.
//! `unsafe` is strictly confined to Linux `clock_gettime` and `sched_setaffinity`.

use std::fs;
use std::path::Path;
use std::time::Instant;

use l2_tiled_frontend_outq_compose::pipeline::{verify_open_edges_parity, TiledWorker};
use l2_tiled_frontend_outq_compose::{
    decode_arm_1t, decode_arm_par, decode_ship_1t, find_arm, ArmKind,
};

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    fn sched_setaffinity(pid: i32, cpusetsize: usize, mask: *const usize) -> i32;
}

#[cfg(target_os = "linux")]
const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
#[cfg(target_os = "linux")]
const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime(THREAD) failed");
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(target_os = "linux")]
fn process_cpu_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let rc = unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime(PROCESS) failed");
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(target_os = "linux")]
fn pin_cpu0() {
    let mask: usize = 1;
    let _ = unsafe { sched_setaffinity(0, core::mem::size_of::<usize>(), &mask) };
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
    0
}
#[cfg(not(target_os = "linux"))]
fn process_cpu_ns() -> u64 {
    0
}
#[cfg(not(target_os = "linux"))]
fn pin_cpu0() {}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn scrub_64m(buf: &mut [u8]) {
    let mut acc: u8 = 0;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    std::hint::black_box(acc);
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

fn iqr_ratio(vals: &[f64]) -> f64 {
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
        (q3 - q1) / med
    } else {
        0.0
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len().min(base.len());
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&ratios);

    // Deterministic xorshift64* bootstrap (2000 resamples)
    let mut rng: u64 = 0x9e3779b97f4a7c15;
    let mut boot = Vec::with_capacity(2000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..2000 {
        for slot in &mut sample {
            rng ^= rng >> 12;
            rng ^= rng << 25;
            rng ^= rng >> 27;
            let idx = (rng.wrapping_mul(0x2545f4914f6cdd1d) as usize) % n;
            *slot = ratios[idx];
        }
        boot.push(median(&sample));
    }
    boot.sort_by(|a, b| a.total_cmp(b));
    let lo = boot[(0.025 * 2000.0) as usize];
    let hi = boot[(0.975 * 2000.0) as usize];
    (med, lo, hi, wins)
}

fn cmd_verify(args: &[String]) {
    let wiki_path = &args[0];
    let guards_dir = &args[1];
    let arms = [
        "C1_2391_orig",
        "C2_defoutq",
        "C2_defoutq_col42",
        "C3_priv_hot",
        "M1_t16_sub",
        "M1_t32_sub",
        "M1_t64_sub",
        "M1_t128_sub",
        "M1_whole_sub",
        "M2_t32_3ph",
        "M2_t64_3ph",
        "M2_t128_3ph",
        "M2_whole_3ph",
        "M2_v4l2_3ph",
        "M2_t32_3ph_priv",
        "M2_t64_3ph_priv",
        "M2_v4l2_3ph_priv",
        "M2_t64_3ph_nomem",
        "M2_v4l2_3ph_nomem",
        "M1_t32_sub_priv",
        "M1_t64_sub_priv",
        "M1_t32_sub_nomem",
        "M2_v4l2_opt_3ph",
        "M2_v4l2_opt_priv",
        "M2_v4l2_opt_nomem",
    ];
    let mut files: Vec<(String, std::sync::Arc<[u8]>)> = Vec::new();
    files.push((
        "wikidata".to_string(),
        std::sync::Arc::from(fs::read(wiki_path).expect("read wikidata.bz2")),
    ));
    for g in ["text", "records", "random", "runs", "pattern", "onebyte"] {
        let p = Path::new(guards_dir).join(format!("{g}.bz2"));
        files.push((
            g.to_string(),
            std::sync::Arc::from(fs::read(&p).expect("read guard bz2")),
        ));
    }

    let mut total_checks = 0usize;
    let mut ref_out = Vec::new();
    let mut cand_out = Vec::new();
    let mut worker = TiledWorker::default();

    for (fname, data) in &files {
        decode_ship_1t(data, &mut ref_out).expect("ship ref decode");
        let ref_hash = fnv1a_64(&ref_out);
        let ref_len = ref_out.len();
        println!("REF\t{fname}\tbytes={ref_len}\tfnv64={ref_hash:016x}");

        for &aname in &arms {
            let arm = find_arm(aname).expect("arm");
            decode_arm_1t(arm, data, &mut worker, &mut cand_out)
                .unwrap_or_else(|e| panic!("1T {aname} on {fname} failed: {e:?}"));
            assert_eq!(
                cand_out.len(),
                ref_len,
                "1T len mismatch {aname} on {fname}"
            );
            assert_eq!(
                fnv1a_64(&cand_out),
                ref_hash,
                "1T hash mismatch {aname} on {fname}"
            );
            assert_eq!(cand_out, ref_out, "1T byte mismatch {aname} on {fname}");
            total_checks += 1;

            decode_arm_par(arm, data, 2, &mut cand_out)
                .unwrap_or_else(|e| panic!("par2 {aname} on {fname} failed: {e:?}"));
            assert_eq!(cand_out, ref_out, "par2 byte mismatch {aname} on {fname}");
            total_checks += 1;

            if fname == "wikidata" {
                if let ArmKind::Tiled(tcfg) = arm {
                    let n_open = verify_open_edges_parity(data, tcfg)
                        .unwrap_or_else(|e| panic!("edges parity {aname}: {e}"));
                    assert_eq!(
                        n_open, 233,
                        "expected 233 Open blocks on wikidata for {aname}, got {n_open}"
                    );
                    total_checks += 1;
                }
            }
        }
    }
    println!(
        "VERIFY_PASS\tchecks={total_checks}\tfiles={}\tarms={}",
        files.len(),
        arms.len()
    );
}

fn cmd_heap(args: &[String]) {
    let file_path = &args[0];
    let arm_list: Vec<&str> = args[1].split(',').collect();
    let data = fs::read(file_path).expect("read corpus");
    let mut out = Vec::new();
    println!("arm\topen_stream\topen_max\tcol_init\tcol_bail\tsparse\tchim_rep\ttiles\tchunks\topen_core_kib\toutq_buf_kib\ttile_kib\tmax_kib\tv4_kib\ttotal_kib");
    for aname in arm_list {
        let arm = find_arm(aname).unwrap_or_else(|| panic!("unknown arm {aname}"));
        let mut worker = TiledWorker::default();
        let st = decode_arm_1t(arm, &data, &mut worker, &mut out).expect("decode");
        let h = st.peak_heap;
        println!(
            "{aname}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
            st.routes.blocks_open_streamed,
            st.routes.blocks_open_maxruns,
            st.routes.blocks_col_initial,
            st.routes.blocks_col_early_bailout,
            st.routes.blocks_sparse_segmented,
            st.routes.blocks_chimeric_replay,
            st.frontend.tiles_flushed,
            st.frontend.chunks_staged,
            h.open_core.total() as f64 / 1024.0,
            h.open_core.outq_buf_bytes as f64 / 1024.0,
            h.tile_arena_bytes as f64 / 1024.0,
            h.v2_maximal_bytes as f64 / 1024.0,
            h.v4_scratch_bytes as f64 / 1024.0,
            h.total_bytes() as f64 / 1024.0,
        );
    }
}

fn cmd_callgrind(args: &[String]) {
    let aname = &args[0];
    let file_path = &args[1];
    let arm = find_arm(aname).unwrap_or_else(|| panic!("unknown arm {aname}"));
    let data = fs::read(file_path).expect("read corpus");
    let mut worker = TiledWorker::default();
    let mut out = Vec::new();
    let st = decode_arm_1t(arm, &data, &mut worker, &mut out).expect("callgrind decode");
    println!(
        "CALLGRIND_OK\tarm={aname}\tbytes={}\tfnv64={:016x}\topen={}",
        out.len(),
        fnv1a_64(&out),
        st.routes.blocks_open_streamed + st.routes.blocks_open_maxruns
    );
}

fn cmd_bench(args: &[String]) {
    let mode = args[0].as_str();
    let rounds: usize = args[1].parse().expect("rounds");
    let file_path = &args[2];
    let arm_names: Vec<&str> = args[3].split(',').collect();
    let arms: Vec<ArmKind> = arm_names
        .iter()
        .map(|&n| find_arm(n).unwrap_or_else(|| panic!("unknown arm {n}")))
        .collect();

    let is_par2 = mode.starts_with("par2");
    let is_cold = mode.ends_with("cold64m");
    if !is_par2 {
        pin_cpu0();
    }

    let data: std::sync::Arc<[u8]> =
        std::sync::Arc::from(fs::read(file_path).expect("read corpus"));
    let mut ref_out = Vec::new();
    decode_ship_1t(&data, &mut ref_out).expect("ref");
    let ref_len = ref_out.len();
    let ref_hash = fnv1a_64(&ref_out);
    drop(ref_out);

    let mut scrub_buf = if is_cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let n_arms = arms.len();
    let mut workers: Vec<TiledWorker> = (0..n_arms).map(|_| TiledWorker::default()).collect();
    let mut outs: Vec<Vec<u8>> = (0..n_arms).map(|_| Vec::new()).collect();

    // 1 warmup round per arm (not recorded)
    for i in 0..n_arms {
        if is_par2 {
            decode_arm_par(arms[i], &data, 2, &mut outs[i]).expect("warmup par2");
        } else {
            decode_arm_1t(arms[i], &data, &mut workers[i], &mut outs[i]).expect("warmup 1t");
        }
        assert_eq!(outs[i].len(), ref_len);
        assert_eq!(fnv1a_64(&outs[i]), ref_hash);
    }

    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];

    println!("RAW_ROUND\tmode={mode}\tfile={file_path}\tbytes={ref_len}\trounds={rounds}");
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..n_arms).map(|k| (k + r) % n_arms).collect();
        if r % 2 == 1 {
            order.reverse();
        }
        for &idx in &order {
            if is_cold {
                scrub_64m(&mut scrub_buf);
            }
            let t0 = Instant::now();
            let c0 = if is_par2 {
                process_cpu_ns()
            } else {
                thread_cpu_ns()
            };
            if is_par2 {
                decode_arm_par(arms[idx], &data, 2, &mut outs[idx]).expect("bench par2");
            } else {
                decode_arm_1t(arms[idx], &data, &mut workers[idx], &mut outs[idx])
                    .expect("bench 1t");
            }
            let c1 = if is_par2 {
                process_cpu_ns()
            } else {
                thread_cpu_ns()
            };
            let w_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let c_ms = (c1.saturating_sub(c0)) as f64 / 1_000_000.0;
            assert_eq!(outs[idx].len(), ref_len);
            assert_eq!(fnv1a_64(&outs[idx]), ref_hash);
            cpu_ms[idx].push(c_ms);
            wall_ms[idx].push(w_ms);
            println!(
                "R{r}\t{}\tcpu_ms={c_ms:.3}\twall_ms={w_ms:.3}",
                arm_names[idx]
            );
        }
    }

    println!();
    println!("SUMMARY\tmode={mode}\tbase={}", arm_names[0]);
    println!("arm\tcpu_med_ms\tcpu_iqr\twall_med_ms\twall_iqr\tcpu_mb_s\tcpu_vs_base\tci_lo\tci_hi\twins\twall_vs_base");
    for i in 0..n_arms {
        let c_med = median(&cpu_ms[i]);
        let c_iqr = iqr_ratio(&cpu_ms[i]);
        let w_med = median(&wall_ms[i]);
        let w_iqr = iqr_ratio(&wall_ms[i]);
        let mb_s = (ref_len as f64 / (1024.0 * 1024.0)) / (c_med / 1000.0);
        let (r_med, lo, hi, wins) = bootstrap_ratio_ci(&cpu_ms[i], &cpu_ms[0]);
        let (wr_med, _, _, _) = bootstrap_ratio_ci(&wall_ms[i], &wall_ms[0]);
        println!(
            "{}\t{c_med:.3}\t{c_iqr:.4}\t{w_med:.3}\t{w_iqr:.4}\t{mb_s:.1}\t{r_med:.4}\t{lo:.4}\t{hi:.4}\t{wins}/{rounds}\t{wr_med:.4}",
            arm_names[i]
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: l2-tiled-frontend-outq-compose --verify|--heap|--bench|--callgrind ...");
        std::process::exit(2);
    }
    match args[0].as_str() {
        "--verify" => cmd_verify(&args[1..]),
        "--heap" => cmd_heap(&args[1..]),
        "--bench" => cmd_bench(&args[1..]),
        "--callgrind" => cmd_callgrind(&args[1..]),
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
