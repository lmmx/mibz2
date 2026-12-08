//! CLI dissection, Callgrind target, isolated `VmHWM` probe, and paired benchmark harness
//! for `decoder-composition--packed32-limit-l2-overlay-open`.
//!
//! `unsafe` is strictly restricted to POSIX `clock_gettime(CLOCK_THREAD_CPUTIME_ID /
//! CLOCK_PROCESS_CPUTIME_ID)` for steal-free CPU measurement. All decoder library code under
//! `src/lib.rs` enforces `#![forbid(unsafe_code)]`.

use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool as da;
use fused_scan_mtf::corpora::sha256_hex;
use mibz2::ErrorKind;
use packed32_limit_l2_overlay_open::{
    decode_l3_pool_sink, decode_seq_cold16_sink, decode_seq_sink, m1_cfg, resolve_arm, OpenConfig,
    OutqMode, PoolConfig, PoolStats,
};
use zero_handover_high_concurrency_pipeline as zh;

#[cfg(target_os = "linux")]
#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

#[cfg(target_os = "linux")]
const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
#[cfg(target_os = "linux")]
const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

#[cfg(target_os = "linux")]
fn clock_ns(clk: i32) -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let rc = unsafe { clock_gettime(clk, &mut ts) };
    if rc == 0 {
        (ts.tv_sec as u64)
            .saturating_mul(1_000_000_000)
            .saturating_add(ts.tv_nsec as u64)
    } else {
        0
    }
}

#[cfg(not(target_os = "linux"))]
fn clock_ns(_clk: i32) -> u64 {
    0
}

fn read_proc_status_kib(key: &str) -> usize {
    let Ok(txt) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in txt.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            if let Some(tok) = rest.split_whitespace().next() {
                return tok.parse::<usize>().unwrap_or(0);
            }
        }
    }
    0
}

fn scrub_cache(buf: &mut [u8]) -> u64 {
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    std::hint::black_box(acc)
}

#[derive(Clone, Copy, Debug)]
enum ArmKind {
    Ship,
    C12391Orig,
    C2436VPool,
    Probe(OpenConfig),
}

fn parse_arm(name: &str) -> ArmKind {
    match name {
        "C0_ship" => ArmKind::Ship,
        "C1_2391_orig" => ArmKind::C12391Orig,
        "C_2436_vpool" => ArmKind::C2436VPool,
        other => {
            ArmKind::Probe(resolve_arm(other).unwrap_or_else(|| panic!("unknown arm '{other}'")))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunMode {
    Seq1T,
    Cold16,
    Par(usize),
}

fn parse_mode(s: &str) -> RunMode {
    match s {
        "1t" => RunMode::Seq1T,
        "1t_cold16" => RunMode::Cold16,
        _ if s.starts_with("par") => {
            let t: usize = s[3..].parse().expect("parN needs integer N");
            RunMode::Par(t.max(1))
        }
        other => panic!("unknown mode '{other}' (expected 1t | 1t_cold16 | parN)"),
    }
}

struct RunOutcome {
    wall_ms: f64,
    cpu_ms: f64,
    out_bytes: usize,
    out_hash: Option<String>,
    stats: Option<PoolStats>,
}

fn run_da_cold16<F: FnMut(&[u8])>(
    data: &[u8],
    cfg: da::open_core::OpenConfig,
    mut sink: F,
) -> Result<(), ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut worker = da::pipeline::FusedWorker::default();
    let mut ring: Vec<Vec<u8>> = (0..16).map(|_| Vec::new()).collect();
    let mut slot = 0usize;
    let mut routes = da::stream_open::RouteStats::default();
    let mut byte_pos = 0usize;
    while byte_pos < data.len() {
        let level = packed32_limit_l2_overlay_open::pool::parse_stream_header(data, byte_pos)?;
        let mut bit_pos = ((byte_pos as u64) + 4) * 8;
        let mut combined_crc = 0u32;
        loop {
            if let Some(nb) =
                packed32_limit_l2_overlay_open::pool::check_end_magic(data, bit_pos, combined_crc)?
            {
                byte_pos = nb;
                break;
            }
            let out = &mut ring[slot & 15];
            slot += 1;
            out.clear();
            let dm = worker.decode_block(data, bit_pos, level, cfg, out, &mut routes)?;
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(out);
            bit_pos = dm.end_bit;
        }
    }
    Ok(())
}

struct SharedBytes(std::sync::Arc<Vec<u8>>);

impl AsRef<[u8]> for SharedBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

fn run_once(
    data_arc: &std::sync::Arc<Vec<u8>>,
    arm: ArmKind,
    mode: RunMode,
    capture_sha: bool,
) -> Result<RunOutcome, ErrorKind> {
    let data: &[u8] = data_arc.as_slice();
    let clk = match mode {
        RunMode::Par(t) if t > 1 => CLOCK_PROCESS_CPUTIME_ID,
        _ => CLOCK_THREAD_CPUTIME_ID,
    };
    let mut out_bytes = 0usize;
    let mut captured: Vec<u8> = if capture_sha {
        Vec::with_capacity(data.len().saturating_mul(4))
    } else {
        Vec::new()
    };
    let mut stats_opt: Option<PoolStats> = None;

    let c0 = clock_ns(clk);
    let t0 = Instant::now();

    match arm {
        ArmKind::Ship => {
            let mut reader = match mode {
                RunMode::Par(t) if t > 1 => mibz2::BzReader::parallel(
                    Cursor::new(SharedBytes(std::sync::Arc::clone(data_arc))),
                    t,
                ),
                _ => {
                    mibz2::BzReader::new(Cursor::new(SharedBytes(std::sync::Arc::clone(data_arc))))
                }
            };
            if capture_sha {
                reader
                    .read_to_end(&mut captured)
                    .map_err(|_| ErrorKind::Truncated)?;
                out_bytes = captured.len();
            } else {
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    let n = reader.read(&mut buf).map_err(|_| ErrorKind::Truncated)?;
                    if n == 0 {
                        break;
                    }
                    out_bytes += n;
                    std::hint::black_box(&buf[..n]);
                }
            }
        }
        ArmKind::C12391Orig => {
            let da_cfg = da::find_arm("V2_a32_k12_dual2inl").expect("V2_a32_k12_dual2inl");
            let eng = da::pipeline::BlockEngine::FusedStream(da_cfg);
            let mut sink = |s: &[u8]| {
                out_bytes += s.len();
                if capture_sha {
                    captured.extend_from_slice(s);
                } else {
                    std::hint::black_box(s);
                }
            };
            match mode {
                RunMode::Seq1T => {
                    da::pipeline::decode_seq_sink(data, eng, &mut sink)?;
                }
                RunMode::Cold16 => {
                    run_da_cold16(data, da_cfg, &mut sink)?;
                }
                RunMode::Par(t) => {
                    da::pool::decode_overlapping_sink(data, t, eng, &mut sink)?;
                }
            }
        }
        ArmKind::C2436VPool => {
            let wcfg = zh::WorkerConfig::m1_dual2inl();
            let pcfg = zh::PoolConfig::default();
            let mut sink = |s: &[u8]| {
                out_bytes += s.len();
                if capture_sha {
                    captured.extend_from_slice(s);
                } else {
                    std::hint::black_box(s);
                }
            };
            match mode {
                RunMode::Seq1T | RunMode::Cold16 => {
                    zh::decode_seq_sink(data, wcfg, false, &mut sink)?;
                }
                RunMode::Par(t) => {
                    zh::decode_l3_pool_sink(data, t, wcfg, pcfg, &mut sink)?;
                }
            }
        }
        ArmKind::Probe(cfg) => {
            let pcfg = PoolConfig::default();
            let mut sink = |s: &[u8]| {
                out_bytes += s.len();
                if capture_sha {
                    captured.extend_from_slice(s);
                } else {
                    std::hint::black_box(s);
                }
            };
            let st = match mode {
                RunMode::Seq1T => decode_seq_sink(data, cfg, &mut sink)?,
                RunMode::Cold16 => decode_seq_cold16_sink(data, cfg, &mut sink)?,
                RunMode::Par(t) => decode_l3_pool_sink(data, t, cfg, pcfg, &mut sink)?,
            };
            stats_opt = Some(st);
        }
    }

    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let cpu_ms = (clock_ns(clk).saturating_sub(c0)) as f64 / 1e6;
    let out_hash = capture_sha.then(|| sha256_hex(&captured));

    Ok(RunOutcome {
        wall_ms,
        cpu_ms,
        out_bytes,
        out_hash,
        stats: stats_opt,
    })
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

fn iqr(xs: &[f64]) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n < 4 {
        return 0.0;
    }
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    q3 - q1
}

/// Deterministic bootstrap 95% CI for the median of paired ratios `cand[i] / base[i]`.
fn paired_ratio_ci(base: &[f64], cand: &[f64]) -> (f64, f64, f64, usize) {
    let n = base.len().min(cand.len());
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&ratios);
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut boots = Vec::with_capacity(2000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..2000 {
        for s in &mut sample {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((state >> 33) as usize) % n;
            *s = ratios[idx];
        }
        boots.push(median(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[50], boots[1950], wins)
}

fn cmd_stage0_limit(path: &str) {
    let data = std::sync::Arc::new(fs::read(path).expect("read corpus"));
    let ship = run_once(&data, ArmKind::Ship, RunMode::Seq1T, true).expect("C0_ship");
    let exp_sha = ship.out_hash.unwrap();
    println!(
        "=== STAGE 0: LIMIT LANDSCAPE & DIRECT PACKED32 DISSECTION ({}, {} raw B, sha256={}) ===",
        path, ship.out_bytes, exp_sha
    );
    println!(
        "{:<18} {:>5} {:>7} {:>6} {:>7} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>8}",
        "arm",
        "opnB",
        "avg_m",
        "avg_ns",
        "avg_wd",
        "lng%",
        "edgKB",
        "w32KB",
        "splKB",
        "p1_ms",
        "ind_ms",
        "b32_ms",
        "wir_ms",
        "phA_ms",
        "phB_ms",
        "tot_cpu"
    );

    let mut arms: Vec<(String, OpenConfig)> = vec![
        ("C2_defoutq_p32".into(), OpenConfig::C2_DEFOUTQ_P32),
        ("C3_v6_priv_p32".into(), OpenConfig::C3_V6_PRIV_P32),
    ];
    for &lim in &[4u32, 6, 8, 10, 12, 16, 20, 24, 32] {
        arms.push((
            format!("M1_def_L{lim}"),
            m1_cfg(lim, OutqMode::DeferredOut, false),
        ));
    }
    for &lim in &[8u32, 10, 12, 16, 20, 24] {
        arms.push((
            format!("M2_ovl512_L{lim}"),
            m1_cfg(lim, OutqMode::OverlayU16Chunk512, false),
        ));
    }

    for (name, mut cfg) in arms {
        cfg.collect_anatomy = true;
        // 1 warmup + 1 measured anatomy + SHA check
        let _ = run_once(&data, ArmKind::Probe(cfg), RunMode::Seq1T, false).expect("warmup");
        let res = run_once(&data, ArmKind::Probe(cfg), RunMode::Seq1T, true).expect("run");
        assert_eq!(
            res.out_hash.as_deref(),
            Some(exp_sha.as_str()),
            "SHA mismatch on {name}"
        );
        let st = res.stats.unwrap();
        let an = &st.anatomy.open;
        let ob = an.blocks.max(1) as f64;
        let avg_m = an.sum_m as f64 / ob;
        let avg_ns = an.sum_ns as f64 / ob;
        let avg_wd = an.sum_words as f64 / ob;
        let lng_pct = if an.sum_words > 0 {
            100.0 * an.sum_long_words as f64 / an.sum_words as f64
        } else {
            0.0
        };
        let edg_kb = an.sum_edges_bytes as f64 / ob / 1024.0;
        let w32_kb = an.sum_words32_bytes as f64 / ob / 1024.0;
        let spl_kb = an.sum_spelling_bytes as f64 / ob / 1024.0;
        println!(
            "{:<18} {:>5} {:>7.0} {:>6.0} {:>7.0} {:>5.1}% {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>8.1}  heap={:.0}KiB(ovf={})",
            name,
            an.blocks,
            avg_m,
            avg_ns,
            avg_wd,
            lng_pct,
            edg_kb,
            w32_kb,
            spl_kb,
            st.anatomy.scan_p1_open_ns as f64 / 1e6,
            an.induced_ns as f64 / 1e6,
            an.build_p32_ns as f64 / 1e6,
            an.pass2_wire_ns as f64 / 1e6,
            an.phase_a_ns as f64 / 1e6,
            an.phase_b_ns as f64 / 1e6,
            res.cpu_ms,
            st.peak_worker_heap.open.total_bytes as f64 / 1024.0,
            an.ovf_chunks,
        );
    }
}

fn cmd_heap_audit(path: &str, arm_names: &[String]) {
    let data = std::sync::Arc::new(fs::read(path).expect("read corpus"));
    println!(
        "{:<22} {:>7} {:>7} {:>7} {:>7} {:>6} {:>6} {:>6} {:>6} {:>7} {:>8}",
        "arm",
        "edges",
        "sh_u16",
        "tape",
        "outqB",
        "spill",
        "w32",
        "i16+l",
        "spell",
        "openKB",
        "totWrkKB"
    );
    for name in arm_names {
        let ArmKind::Probe(cfg) = parse_arm(name) else {
            continue;
        };
        let res = run_once(&data, ArmKind::Probe(cfg), RunMode::Cold16, false).expect(name);
        let st = res.stats.unwrap();
        let h = st.peak_worker_heap.open;
        println!(
            "{:<22} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>6.1} {:>6.1} {:>6.1} {:>6.1} {:>7.1} {:>8.1}",
            name,
            h.edges_bytes as f64 / 1024.0,
            h.shared_u16_bytes as f64 / 1024.0,
            h.own_tape_bytes as f64 / 1024.0,
            h.outq_buf_bytes as f64 / 1024.0,
            h.spill_bytes as f64 / 1024.0,
            h.words32_bytes as f64 / 1024.0,
            h.inline16_lens_bytes as f64 / 1024.0,
            h.spelling_bytes as f64 / 1024.0,
            h.total_bytes as f64 / 1024.0,
            st.peak_worker_heap.total_tracked_bytes as f64 / 1024.0,
        );
    }
}

fn cmd_bench(mode_str: &str, scrub_str: &str, rounds: usize, path: &str, arm_names: &[String]) {
    let mode = parse_mode(mode_str);
    let do_scrub = match scrub_str {
        "cold64m" => true,
        "warm" => false,
        other => panic!("unknown scrub '{other}' (expected warm | cold64m)"),
    };
    let data = std::sync::Arc::new(fs::read(path).expect("read corpus"));
    let arms: Vec<(String, ArmKind)> = arm_names
        .iter()
        .map(|n| (n.clone(), parse_arm(n)))
        .collect();

    // Verify exact SHA-256 parity across all arms once before timed rounds.
    let mut ref_sha: Option<String> = None;
    let mut ref_bytes = 0usize;
    for (name, kind) in &arms {
        let r = run_once(&data, *kind, mode, true).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let h = r.out_hash.unwrap();
        if let Some(exp) = &ref_sha {
            assert_eq!(exp, &h, "SHA-256 mismatch on arm {name}");
            assert_eq!(ref_bytes, r.out_bytes, "len mismatch on arm {name}");
        } else {
            ref_sha = Some(h);
            ref_bytes = r.out_bytes;
        }
    }

    let mut scrub_buf = if do_scrub {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let n_arms = arms.len();
    let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
    let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];

    for r in 0..rounds {
        for step in 0..n_arms {
            let idx = (r + step) % n_arms;
            if do_scrub {
                scrub_cache(&mut scrub_buf);
            }
            let out = run_once(&data, arms[idx].1, mode, false).expect("bench run");
            cpu_samples[idx].push(out.cpu_ms);
            wall_samples[idx].push(out.wall_ms);
        }
    }

    println!(
        "=== BENCH mode={} scrub={} rounds={} file={} raw={}B sha256={} ===",
        mode_str,
        scrub_str,
        rounds,
        path,
        ref_bytes,
        ref_sha.unwrap()
    );
    println!(
        "{:<22} {:>9} {:>6} {:>9} {:>6} {:>24} {:>24} {:>5}",
        "arm",
        "cpu_med",
        "iqr%",
        "wall_med",
        "iqr%",
        "cpu_ratio [95% CI]",
        "wall_ratio [95% CI]",
        "wins"
    );
    for (i, (name, _)) in arms.iter().enumerate() {
        let cm = median(&cpu_samples[i]);
        let ciq = if cm > 0.0 {
            100.0 * iqr(&cpu_samples[i]) / cm
        } else {
            0.0
        };
        let wm = median(&wall_samples[i]);
        let wiq = if wm > 0.0 {
            100.0 * iqr(&wall_samples[i]) / wm
        } else {
            0.0
        };
        if i == 0 {
            println!(
                "{:<22} {:>8.2}m {:>5.1}% {:>8.2}m {:>5.1}% {:>24} {:>24} {:>5}",
                name, cm, ciq, wm, wiq, "1.000x (ref)", "1.000x (ref)", "-"
            );
        } else {
            let (cr, clo, chi, cwins) = paired_ratio_ci(&cpu_samples[0], &cpu_samples[i]);
            let (wr, wlo, whi, _) = paired_ratio_ci(&wall_samples[0], &wall_samples[i]);
            println!(
                "{:<22} {:>8.2}m {:>5.1}% {:>8.2}m {:>5.1}% {:>6.4}x [{:.4}, {:.4}] {:>6.4}x [{:.4}, {:.4}] {:>2}/{}",
                name, cm, ciq, wm, wiq, cr, clo, chi, wr, wlo, whi, cwins, rounds
            );
        }
    }
}

fn cmd_callgrind_target(arm_name: &str, path: &str) {
    let data = std::sync::Arc::new(fs::read(path).expect("read w00"));
    let arm = parse_arm(arm_name);
    let r = run_once(&data, arm, RunMode::Cold16, false).expect("callgrind run");
    println!(
        "callgrind_done arm={} bytes={} wall_ms={:.2} cpu_ms={:.2}",
        arm_name, r.out_bytes, r.wall_ms, r.cpu_ms
    );
}

fn cmd_vmhwm_child(arm_name: &str, threads: usize, path: &str) {
    let data = std::sync::Arc::new(fs::read(path).expect("read corpus"));
    let arm = parse_arm(arm_name);
    let mode = if threads <= 1 {
        RunMode::Seq1T
    } else {
        RunMode::Par(threads)
    };
    let r = run_once(&data, arm, mode, false).expect("vmhwm run");
    let hwm = read_proc_status_kib("VmHWM:");
    let rss = read_proc_status_kib("VmRSS:");
    let (wrk_kb, rdy_kb, slots) = if let Some(st) = r.stats {
        (
            st.peak_worker_heap.open.total_bytes / 1024,
            st.peak_ready_bytes / 1024,
            st.peak_live_slots,
        )
    } else {
        (0, 0, 0)
    };
    println!(
        "vmhwm arm={} t={} file={} VmHWM_KiB={} VmRSS_KiB={} open_heap_KiB={} peak_ready_KiB={} peak_slots={} wall_ms={:.2} cpu_ms={:.2} out_bytes={}",
        arm_name,
        threads,
        path,
        hwm,
        rss,
        wrk_kb,
        rdy_kb,
        slots,
        r.wall_ms,
        r.cpu_ms,
        r.out_bytes
    );
}

fn cmd_verify_all(wikidata_path: &str, guards_dir: &str) {
    let mut files: Vec<String> = vec![wikidata_path.to_string()];
    for g in [
        "text.bz2",
        "records.bz2",
        "random.bz2",
        "runs.bz2",
        "pattern.bz2",
        "onebyte.bz2",
    ] {
        let p = Path::new(guards_dir).join(g);
        if p.exists() {
            files.push(p.to_string_lossy().into_owned());
        }
    }
    let test_arms = [
        "C1_2391_orig",
        "C2_defoutq_p32",
        "C3_v6_priv_p32",
        "M3_ovl512_L12_msk",
        "M3_ovl512_L16_msk",
        "M3_ovl512_L16_d2",
        "M3_ovl1024_L16_msk",
        "M3_noclear_L16_msk",
    ];
    for f in &files {
        let data = std::sync::Arc::new(fs::read(f).expect("read file"));
        let ship = run_once(&data, ArmKind::Ship, RunMode::Seq1T, true).expect("ship");
        let exp = ship.out_hash.unwrap();
        for a in &test_arms {
            let kind = parse_arm(a);
            for mode in [RunMode::Seq1T, RunMode::Cold16, RunMode::Par(2)] {
                let got = run_once(&data, kind, mode, true).expect(a);
                assert_eq!(
                    got.out_hash.as_deref(),
                    Some(exp.as_str()),
                    "VERIFY FAIL file={f} arm={a} mode={mode:?}"
                );
            }
        }
        println!(
            "VERIFY OK: {} ({} raw B, sha256={})",
            f, ship.out_bytes, exp
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage:\n  stage0-limit <wikidata.bz2>\n  heap-audit <wikidata.bz2> <arm1> ...\n  bench <1t|1t_cold16|parN> <warm|cold64m> <rounds> <file.bz2> <arm1> [arm2 ...]\n  callgrind-target <arm> <w00.bz2>\n  vmhwm-child <arm> <threads> <file.bz2>\n  verify-all <wikidata.bz2> <guards_dir>"
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "stage0-limit" => cmd_stage0_limit(&args[2]),
        "heap-audit" => cmd_heap_audit(&args[2], &args[3..]),
        "bench" => {
            let rounds: usize = args[4].parse().expect("rounds");
            cmd_bench(&args[2], &args[3], rounds, &args[5], &args[6..]);
        }
        "callgrind-target" => cmd_callgrind_target(&args[2], &args[3]),
        "vmhwm-child" => {
            let t: usize = args[3].parse().expect("threads");
            cmd_vmhwm_child(&args[2], t, &args[4]);
        }
        "verify-all" => cmd_verify_all(&args[2], &args[3]),
        other => panic!("unknown subcommand '{other}'"),
    }
}
