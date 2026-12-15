//! Stage C — End-to-End Whole-Decode Composition (PROTOCOL.md §2 & §4.3).
//! Measures full paid decode (Scanner + Front + Inverse + RLE1/CRC) with byte-for-byte
//! output verification against `mibz2::decode`, process CPU (`getrusage`), wall clock,
//! `VmHWM`, and per-stage nanosecond attribution.

use crate::kernels::{run_c1_ctrl, run_v2_pair16, FrontOut, SymU8};
use crate::rescue::{run_r1_u8_2p_steps32, TwoChainPool};
use mibz2::bwt::{self, SegScratch, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{crc, mtf, rle, runs, Kernels};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

#[cfg(target_os = "linux")]
pub fn proc_cpu_us() -> (u64, u64) {
    #[repr(C)]
    #[derive(Default)]
    struct Timeval {
        tv_sec: i64,
        tv_usec: i64,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Rusage {
        ru_utime: Timeval,
        ru_stime: Timeval,
        _rest: [i64; 14],
    }
    extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    }
    let mut r = Rusage::default();
    unsafe {
        getrusage(0 /* RUSAGE_SELF */, &mut r);
    }
    let u = (r.ru_utime.tv_sec as u64) * 1_000_000 + (r.ru_utime.tv_usec as u64);
    let s = (r.ru_stime.tv_sec as u64) * 1_000_000 + (r.ru_stime.tv_usec as u64);
    (u, s)
}

#[cfg(not(target_os = "linux"))]
pub fn proc_cpu_us() -> (u64, u64) {
    (0, 0)
}

pub fn read_vm_hwm_kib() -> u64 {
    if let Ok(txt) = std::fs::read_to_string("/proc/self/status") {
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

#[derive(Clone, Copy)]
enum PipeMode {
    C1Ctrl,
    V2Pair16,
    R1U8Paid,
    R3TwoThreadPool,
}

#[derive(Default)]
struct StageBreakdown {
    scan_ns: u64,
    front_ns: u64,
    inv_ns: u64,
    finish_ns: u64,
    bytes: usize,
}

fn expand_runs_to_ll(runs: &[u16], n: usize, ll: &mut Vec<u8>) {
    ll.clear();
    ll.reserve(n);
    unsafe {
        let mut p = ll.as_mut_ptr();
        for &rec in runs {
            let c = (rec >> 8) as u8;
            let len = (rec & 0xff) as usize;
            std::ptr::write_bytes(p, c, len);
            p = p.add(len);
        }
        ll.set_len(n);
    }
}

fn decode_pipeline(
    data: &[u8],
    mode: PipeMode,
    pool: &mut TwoChainPool,
    k: Kernels,
) -> (Vec<u8>, StageBreakdown) {
    let mut sc = Scanner::new(SliceSource(data));
    let mut syms_buf = Vec::new();
    let mut front_out = FrontOut::default();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = TVector::new();
    let mut seg = SegScratch::default();
    let mut rle_buf = Vec::new();
    let mut out = Vec::with_capacity(data.len() * 8);
    let mut st = StageBreakdown::default();

    loop {
        let t0 = Instant::now();
        let ev = sc.next(syms_buf).expect("scan");
        st.scan_ns += t0.elapsed().as_nanos() as u64;
        match ev {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let t1 = Instant::now();
                let n = if runs::takes_runs(&symbols) {
                    let n = match mode {
                        PipeMode::C1Ctrl => run_c1_ctrl(&symbols, &mut front_out).expect("c1"),
                        PipeMode::V2Pair16 => run_v2_pair16(&symbols, &mut front_out).expect("v2"),
                        PipeMode::R1U8Paid => {
                            let u = SymU8::from_symbols(&symbols);
                            run_r1_u8_2p_steps32(&u, &symbols, &mut front_out).expect("r1")
                        }
                        PipeMode::R3TwoThreadPool => {
                            pool.run(&symbols, &mut front_out, 2048).expect("r3")
                        }
                    };
                    st.front_ns += t1.elapsed().as_nanos() as u64;

                    let t2 = Instant::now();
                    expand_runs_to_ll(&front_out.runs, n, &mut ll);
                    bwt::build(&ll, &front_out.counts, &mut tt);
                    rle_buf.clear();
                    bwt::walk_segments_room(&mut tt, symbols.orig_ptr, &mut rle_buf, &mut seg);
                    st.inv_ns += t2.elapsed().as_nanos() as u64;
                    n
                } else {
                    let n = mtf::mtf(&symbols, &mut ll, &mut counts, k).expect("mtf");
                    st.front_ns += t1.elapsed().as_nanos() as u64;

                    let t2 = Instant::now();
                    bwt::build(&ll, &counts, &mut tt);
                    rle_buf.clear();
                    bwt::walk_segments_room(&mut tt, symbols.orig_ptr, &mut rle_buf, &mut seg);
                    st.inv_ns += t2.elapsed().as_nanos() as u64;
                    n
                };
                let _ = n;

                let t3 = Instant::now();
                let before = out.len();
                rle::unrle(&rle_buf, &mut out, k).expect("unrle");
                let got_crc = crc::crc32(&out[before..], k);
                assert_eq!(got_crc, symbols.crc, "block CRC mismatch");
                st.finish_ns += t3.elapsed().as_nanos() as u64;

                syms_buf = symbols.syms;
                syms_buf.clear();
            }
        }
    }
    st.bytes = out.len();
    (out, st)
}

fn median_and_ci95(ratios: &[f64]) -> (f64, f64, f64) {
    let mut v = ratios.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let med = if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    };
    let (lo, hi) = match n {
        0..=5 => (0, n.saturating_sub(1)),
        6..=8 => (0, n - 1),
        9..=11 => (1, n - 2),
        _ => (2, n - 3),
    };
    (med, v[lo], v[hi])
}

pub fn cmd_stage_c(dir: &Path, repeats: usize) {
    let k = Kernels::detect();
    let mut pool = TwoChainPool::new();
    let corpora = ["wikidata.bz2", "text.bz2"];

    println!("=== STAGE C: End-to-End Whole-Decode Composition (n={repeats}) ===");
    println!("corpus\tarm\twall_ms\tcpu_ms\tuser_ms\tsys_ms\twall_vs_ref\tci95_lo\tci95_hi\twins\tscan_ms\tfront_ms\tinv_ms\tfinish_ms\tvm_hwm_kib");

    for name in corpora {
        let p = dir.join(name);
        if !p.exists() {
            continue;
        }
        let data = std::fs::read(&p).expect("read corpus");

        // Mandatory exactness gate: byte-for-byte parity against `mibz2::decode`!
        let expected = mibz2::decode(&data).expect("shipped decode");
        let par2 = mibz2::decode_parallel(&data, 2).expect("shipped decode_parallel 2");
        assert_eq!(par2, expected, "{name}: decode_parallel(2) mismatch");
        for (tag, mode) in [
            ("S1_pipe_c1", PipeMode::C1Ctrl),
            ("S2_pipe_v2_pair16", PipeMode::V2Pair16),
            ("S3_pipe_r1_u8_paid", PipeMode::R1U8Paid),
            ("S4_pipe_r3_2t_pool", PipeMode::R3TwoThreadPool),
        ] {
            let (got, _) = decode_pipeline(&data, mode, &mut pool, k);
            assert_eq!(got.len(), expected.len(), "{name} {tag}: len mismatch");
            assert_eq!(got, expected, "{name} {tag}: byte-for-byte mismatch");
        }
        eprintln!(
            "STAGE C EXACTNESS PASS: {name} ({} decoded bytes, 6/6 arms byte-identical to mibz2::decode)",
            expected.len()
        );
        drop(expected);
        drop(par2);

        let arm_names = [
            "S0_shipped_1t",
            "S0_shipped_2t",
            "S1_pipe_c1_1t",
            "S2_pipe_v2_pair16_1t",
            "S3_pipe_r1_u8_paid_1t",
            "S4_pipe_r3_2t_pool",
        ];
        let n_arms = arm_names.len();
        let mut wall_ns = vec![vec![0u64; repeats]; n_arms];
        let mut cpu_us = vec![vec![0u64; repeats]; n_arms];
        let mut user_us = vec![vec![0u64; repeats]; n_arms];
        let mut sys_us = vec![vec![0u64; repeats]; n_arms];
        let mut scan_ns = vec![vec![0u64; repeats]; n_arms];
        let mut front_ns = vec![vec![0u64; repeats]; n_arms];
        let mut inv_ns = vec![vec![0u64; repeats]; n_arms];
        let mut fin_ns = vec![vec![0u64; repeats]; n_arms];

        for rep in 0..repeats {
            for step in 0..n_arms {
                let ai = (rep + step) % n_arms;
                let (u0, s0) = proc_cpu_us();
                let t0 = Instant::now();
                match ai {
                    0 => {
                        let out = mibz2::decode(&data).unwrap();
                        black_box(out.len());
                    }
                    1 => {
                        let out = mibz2::decode_parallel(&data, 2).unwrap();
                        black_box(out.len());
                    }
                    2 => {
                        let (out, st) = decode_pipeline(&data, PipeMode::C1Ctrl, &mut pool, k);
                        black_box(out.len());
                        scan_ns[ai][rep] = st.scan_ns;
                        front_ns[ai][rep] = st.front_ns;
                        inv_ns[ai][rep] = st.inv_ns;
                        fin_ns[ai][rep] = st.finish_ns;
                    }
                    3 => {
                        let (out, st) = decode_pipeline(&data, PipeMode::V2Pair16, &mut pool, k);
                        black_box(out.len());
                        scan_ns[ai][rep] = st.scan_ns;
                        front_ns[ai][rep] = st.front_ns;
                        inv_ns[ai][rep] = st.inv_ns;
                        fin_ns[ai][rep] = st.finish_ns;
                    }
                    4 => {
                        let (out, st) = decode_pipeline(&data, PipeMode::R1U8Paid, &mut pool, k);
                        black_box(out.len());
                        scan_ns[ai][rep] = st.scan_ns;
                        front_ns[ai][rep] = st.front_ns;
                        inv_ns[ai][rep] = st.inv_ns;
                        fin_ns[ai][rep] = st.finish_ns;
                    }
                    5 => {
                        let (out, st) =
                            decode_pipeline(&data, PipeMode::R3TwoThreadPool, &mut pool, k);
                        black_box(out.len());
                        scan_ns[ai][rep] = st.scan_ns;
                        front_ns[ai][rep] = st.front_ns;
                        inv_ns[ai][rep] = st.inv_ns;
                        fin_ns[ai][rep] = st.finish_ns;
                    }
                    _ => unreachable!(),
                }
                let dt_w = t0.elapsed().as_nanos() as u64;
                let (u1, s1) = proc_cpu_us();
                wall_ns[ai][rep] = dt_w;
                user_us[ai][rep] = u1.saturating_sub(u0);
                sys_us[ai][rep] = s1.saturating_sub(s0);
                cpu_us[ai][rep] = user_us[ai][rep] + sys_us[ai][rep];
            }
        }

        let hwm = read_vm_hwm_kib();
        for ai in 0..n_arms {
            // Compare S0_* against S0_shipped_1t (idx 0); compare S1..S4 against S1_pipe_c1_1t (idx 2).
            let ref_idx = if ai <= 1 { 0 } else { 2 };
            let ratios: Vec<f64> = (0..repeats)
                .map(|r| wall_ns[ai][r] as f64 / wall_ns[ref_idx][r] as f64)
                .collect();
            let (med_r, lo_r, hi_r) = median_and_ci95(&ratios);
            let wins = ratios.iter().filter(|&&x| x < 1.0).count();
            let med = |v: &[u64]| -> f64 {
                let mut s = v.to_vec();
                s.sort_unstable();
                s[repeats / 2] as f64
            };
            println!(
                "{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{}",
                name,
                arm_names[ai],
                med(&wall_ns[ai]) / 1e6,
                med(&cpu_us[ai]) / 1e3,
                med(&user_us[ai]) / 1e3,
                med(&sys_us[ai]) / 1e3,
                med_r,
                lo_r,
                hi_r,
                wins,
                repeats,
                med(&scan_ns[ai]) / 1e6,
                med(&front_ns[ai]) / 1e6,
                med(&inv_ns[ai]) / 1e6,
                med(&fin_ns[ai]) / 1e6,
                hwm
            );
        }
    }
}
