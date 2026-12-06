#![forbid(unsafe_code)]
//! Diagnostic anatomy, paired wall/CPU benchmark, Callgrind target, and isolated-process
//! VmHWM/footprint harness for `decoder-composition--zero-handover-high-concurrency-pipeline`.

use std::hint::black_box;
use std::io::{Cursor, Read};
use std::sync::Arc;
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool as da;
use fused_scan_mtf::corpora::sha256_hex;
use zero_handover_high_concurrency_pipeline::{
    decode_l3_pool_sink, decode_reader_l3_pool_sink, decode_seq_sink, PoolConfig, PoolStats,
    WorkerConfig,
};

const COLD_BYTES: usize = 64 * 1024 * 1024;

/// Steal-free nanosecond thread CPU time via Linux `/proc/thread-self/schedstat` (`se.sum_exec_runtime`),
/// keeping the entire binary `#![forbid(unsafe_code)]` and `mibz2` free of `feature = "trace"`.
fn thread_cpu_ns() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
        return 0;
    };
    s.split_whitespace()
        .next()
        .and_then(|t| t.parse::<u64>().ok())
        .unwrap_or(0)
}

fn flush_l3(buf: &mut [u8]) {
    let mut acc = 0u64;
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        acc = acc.wrapping_add(buf[i] as u64);
        i += 64;
    }
    black_box(acc);
}

fn read_vm_hwm_kib() -> usize {
    let Ok(s) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(tok) = rest.split_whitespace().next() {
                if let Ok(v) = tok.parse::<usize>() {
                    return v;
                }
            }
        }
    }
    0
}

fn read_proc_cpu_ticks() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/stat") else {
        return 0;
    };
    let Some(rparen) = s.rfind(')') else {
        return 0;
    };
    let fields: Vec<&str> = s[rparen + 2..].split_whitespace().collect();
    // fields[11] = utime, fields[12] = stime (after state=fields[0])
    let utime: u64 = fields.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
    let stime: u64 = fields.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
    utime + stime
}

#[derive(Clone, Copy, Debug)]
enum Arm {
    Ship,
    ShipOpen1t,
    DaBarDual2Inl,
    DaBarInlLong,
    DaOvDual2Inl,
    DaOvInlLong,
    M1Dual2Inl,
    M1InlLong,
    M1UnprefetchedInlLong,
    VPoolDual2Inl,
    VPoolInlLong,
    VPoolInlLongCap8,
    VPoolInlLongNoGate,
    VPoolReaderInlLong,
}

fn parse_arm(name: &str) -> Arm {
    match name {
        "ship" => Arm::Ship,
        "ship_open_1t" => Arm::ShipOpen1t,
        "da_bar_dual2inl" => Arm::DaBarDual2Inl,
        "da_bar_inllong" => Arm::DaBarInlLong,
        "da_ov_dual2inl" => Arm::DaOvDual2Inl,
        "da_ov_inllong" => Arm::DaOvInlLong,
        "m1_dual2inl" => Arm::M1Dual2Inl,
        "m1_inllong" => Arm::M1InlLong,
        "m1_unprefetched" => Arm::M1UnprefetchedInlLong,
        "v_pool_dual2inl" => Arm::VPoolDual2Inl,
        "v_pool_inllong" => Arm::VPoolInlLong,
        "v_pool_inllong_cap8" => Arm::VPoolInlLongCap8,
        "v_pool_inllong_nogate" => Arm::VPoolInlLongNoGate,
        "v_reader_inllong" => Arm::VPoolReaderInlLong,
        _ => panic!("unknown arm: {name}"),
    }
}

fn run_arm(arm: Arm, threads: usize, bz2: &Arc<[u8]>, out: &mut Vec<u8>) -> Option<PoolStats> {
    out.clear();
    let res = match arm {
        Arm::Ship => {
            let cur = Cursor::new(Arc::clone(bz2));
            if threads <= 1 {
                mibz2::BzReader::new(cur).read_to_end(out).expect("ship 1t");
            } else {
                mibz2::BzReader::parallel(cur, threads)
                    .read_to_end(out)
                    .expect("ship par");
            }
            None
        }
        Arm::ShipOpen1t => {
            let decoded =
                mibz2::decode_with::<mibz2::bwt::OpenCells>(bz2, mibz2::Kernels::detect())
                    .expect("ship open 1t");
            out.extend_from_slice(&decoded);
            None
        }
        Arm::DaBarDual2Inl => {
            let cfg = da::find_arm("V2_a32_k12_dual2inl").unwrap();
            let eng = da::pipeline::BlockEngine::FusedStream(cfg);
            if threads <= 1 {
                da::pipeline::decode_seq_sink(bz2, eng, |c| out.extend_from_slice(c)).unwrap();
            } else {
                da::pipeline::decode_parallel_sink(
                    bz2,
                    threads,
                    eng,
                    da::pipeline::MagicFinder::SafeF4,
                    |c| out.extend_from_slice(c),
                )
                .unwrap();
            }
            None
        }
        Arm::DaBarInlLong => {
            let cfg = da::find_arm("V2_a32_k12_inllong").unwrap();
            let eng = da::pipeline::BlockEngine::FusedStream(cfg);
            if threads <= 1 {
                da::pipeline::decode_seq_sink(bz2, eng, |c| out.extend_from_slice(c)).unwrap();
            } else {
                da::pipeline::decode_parallel_sink(
                    bz2,
                    threads,
                    eng,
                    da::pipeline::MagicFinder::SafeF4,
                    |c| out.extend_from_slice(c),
                )
                .unwrap();
            }
            None
        }
        Arm::DaOvDual2Inl => {
            let cfg = da::find_arm("V2_a32_k12_dual2inl").unwrap();
            let eng = da::pipeline::BlockEngine::FusedStream(cfg);
            if threads <= 1 {
                da::pipeline::decode_seq_sink(bz2, eng, |c| out.extend_from_slice(c)).unwrap();
            } else {
                da::pool::decode_overlapping_sink(bz2, threads, eng, |c| out.extend_from_slice(c))
                    .unwrap();
            }
            None
        }
        Arm::DaOvInlLong => {
            let cfg = da::find_arm("V2_a32_k12_inllong").unwrap();
            let eng = da::pipeline::BlockEngine::FusedStream(cfg);
            if threads <= 1 {
                da::pipeline::decode_seq_sink(bz2, eng, |c| out.extend_from_slice(c)).unwrap();
            } else {
                da::pool::decode_overlapping_sink(bz2, threads, eng, |c| out.extend_from_slice(c))
                    .unwrap();
            }
            None
        }
        Arm::M1Dual2Inl => Some(
            decode_seq_sink(bz2, WorkerConfig::m1_dual2inl(), false, |c| {
                out.extend_from_slice(c)
            })
            .unwrap(),
        ),
        Arm::M1InlLong => Some(
            decode_seq_sink(bz2, WorkerConfig::m1_inllong(), false, |c| {
                out.extend_from_slice(c)
            })
            .unwrap(),
        ),
        Arm::M1UnprefetchedInlLong => Some(
            decode_seq_sink(bz2, WorkerConfig::m1_unprefetched_inllong(), false, |c| {
                out.extend_from_slice(c)
            })
            .unwrap(),
        ),
        Arm::VPoolDual2Inl => Some(
            decode_l3_pool_sink(
                bz2,
                threads,
                WorkerConfig::m1_dual2inl(),
                PoolConfig::default(),
                |c| out.extend_from_slice(c),
            )
            .unwrap(),
        ),
        Arm::VPoolInlLong => Some(
            decode_l3_pool_sink(
                bz2,
                threads,
                WorkerConfig::m1_inllong(),
                PoolConfig::default(),
                |c| out.extend_from_slice(c),
            )
            .unwrap(),
        ),
        Arm::VPoolInlLongCap8 => Some(
            decode_l3_pool_sink(
                bz2,
                threads,
                WorkerConfig::m1_inllong(),
                PoolConfig {
                    max_workers: 8,
                    ..PoolConfig::default()
                },
                |c| out.extend_from_slice(c),
            )
            .unwrap(),
        ),
        Arm::VPoolInlLongNoGate => Some(
            decode_l3_pool_sink(
                bz2,
                threads,
                WorkerConfig::m1_inllong(),
                PoolConfig {
                    seg_concurrency_cap: 0,
                    ..PoolConfig::default()
                },
                |c| out.extend_from_slice(c),
            )
            .unwrap(),
        ),
        Arm::VPoolReaderInlLong => Some(
            decode_reader_l3_pool_sink(
                Cursor::new(bz2.as_ref()),
                threads,
                WorkerConfig::m1_inllong(),
                PoolConfig::default(),
                4 * 1024 * 1024,
                |c| out.extend_from_slice(c),
            )
            .unwrap(),
        ),
    };
    black_box(out.as_slice());
    res
}

fn get_arg(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = get_arg(&args, "--mode").expect("missing --mode");
    let file = get_arg(&args, "--file").expect("missing --file");
    let bz2: Arc<[u8]> = Arc::from(std::fs::read(&file).expect("read file").into_boxed_slice());

    match mode.as_str() {
        "anatomy" => {
            // Exact Stage 0 anatomy on real pinned corpora.
            let mut ref_out = Vec::new();
            mibz2::BzReader::new(Cursor::new(Arc::clone(&bz2)))
                .read_to_end(&mut ref_out)
                .expect("ship ref");
            let ref_sha = sha256_hex(&ref_out);
            let raw_len = ref_out.len();
            println!(
                "ANATOMY_CORPUS\tfile={file}\tcomp_bytes={}\traw_bytes={raw_len}\tsha256={ref_sha}",
                bz2.len()
            );

            // Also measure ship 1T (Cells) and ship OpenCells 1T CPU/wall once (warm).
            let mut out = Vec::with_capacity(raw_len + (1 << 20));
            for (name, arm) in [
                ("ship_cells_1t", Arm::Ship),
                ("ship_open_1t", Arm::ShipOpen1t),
            ] {
                let c0 = thread_cpu_ns();
                let w0 = Instant::now();
                run_arm(arm, 1, &bz2, &mut out);
                let wall_ms = w0.elapsed().as_nanos() as f64 / 1e6;
                let cpu_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
                assert_eq!(sha256_hex(&out), ref_sha, "sha mismatch {name}");
                println!("ANATOMY_REF\t{name}\twall_ms={wall_ms:.2}\tcpu_ms={cpu_ms:.2}");
            }

            for (name, wcfg) in [
                ("legacy_dual2inl", WorkerConfig::legacy_dual2inl()),
                ("legacy_inllong", WorkerConfig::legacy_inllong()),
                ("m1_dual2inl", WorkerConfig::m1_dual2inl()),
                ("m1_inllong", WorkerConfig::m1_inllong()),
                ("m1_unprefetched", WorkerConfig::m1_unprefetched_inllong()),
            ] {
                out.clear();
                let c0 = thread_cpu_ns();
                let w0 = Instant::now();
                let st = decode_seq_sink(&bz2, wcfg, true, |c| out.extend_from_slice(c)).unwrap();
                let wall_ms = w0.elapsed().as_nanos() as f64 / 1e6;
                let cpu_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
                assert_eq!(sha256_hex(&out), ref_sha, "sha mismatch {name}");
                let a = st.anatomy.unwrap();
                println!(
                    "ANATOMY_WORKER\t{name}\twall_ms={wall_ms:.2}\tcpu_ms={cpu_ms:.2}\tblocks={}\tsmall_lt64k={}\topen_str={}\topen_mr={}\tnonopen_runs_lg={}\tnonopen_runs_sm={}\tnonopen_col_lg={}\tnonopen_col_sm={}\tchimeric={}\thuff_open_ms={:.2}\topen_fin_ms={:.2}\thuff_non_ms={:.2}\tnon_fin_ms={:.2}\topen_mb={:.2}\tnon_mb={:.2}\theap_kib={}\topen_kib={}\tv2_mr_kib={}\tv2_ll_kib={}\tseg_kib={}\tbwt_kib={}",
                    a.blocks_total,
                    a.blocks_small_lt64k,
                    a.blocks_open_streamed,
                    a.blocks_open_maxruns,
                    a.blocks_nonopen_runs_large,
                    a.blocks_nonopen_runs_small,
                    a.blocks_nonopen_col_large,
                    a.blocks_nonopen_col_small,
                    a.blocks_chimeric,
                    a.ns_huff_mtf_open as f64 / 1e6,
                    a.ns_open_finish as f64 / 1e6,
                    a.ns_huff_mtf_nonopen as f64 / 1e6,
                    a.ns_nonopen_invert_rle_crc as f64 / 1e6,
                    a.bytes_open_out as f64 / 1e6,
                    a.bytes_nonopen_out as f64 / 1e6,
                    st.peak_worker_heap.total_bytes() / 1024,
                    st.peak_worker_heap.open_bytes / 1024,
                    st.peak_worker_heap.v2_maximal_bytes / 1024,
                    st.peak_worker_heap.v2_ll_bytes / 1024,
                    st.peak_worker_heap.seg_bytes / 1024,
                    st.peak_worker_heap.bwt_out_bytes / 1024,
                );
            }
        }
        "bench1t" | "benchpar" => {
            let threads: usize = get_arg(&args, "--threads")
                .map(|s| s.parse().unwrap())
                .unwrap_or(1);
            let rounds: usize = get_arg(&args, "--rounds")
                .map(|s| s.parse().unwrap())
                .unwrap_or(7);
            let cold: bool = get_arg(&args, "--cold")
                .map(|s| s == "1" || s == "true")
                .unwrap_or(false);
            let arm_names: Vec<String> = get_arg(&args, "--arms")
                .expect("missing --arms")
                .split(',')
                .map(str::to_string)
                .collect();
            let arms: Vec<Arm> = arm_names.iter().map(|s| parse_arm(s)).collect();
            let label = get_arg(&args, "--corpus").unwrap_or_else(|| file.clone());

            // Reference parity check via `ship`.
            let mut ref_out = Vec::new();
            mibz2::BzReader::new(Cursor::new(Arc::clone(&bz2)))
                .read_to_end(&mut ref_out)
                .expect("ship ref");
            let want_sha = sha256_hex(&ref_out);
            let want_len = ref_out.len();
            drop(ref_out);

            let mut out = Vec::with_capacity(want_len + (1 << 20));
            let mut cold_buf = if cold {
                vec![0u8; COLD_BYTES]
            } else {
                Vec::new()
            };

            for (name, &arm) in arm_names.iter().zip(&arms) {
                run_arm(arm, threads, &bz2, &mut out);
                let got_sha = sha256_hex(&out);
                assert_eq!(out.len(), want_len, "len mismatch on {label} {name}");
                assert_eq!(got_sha, want_sha, "sha mismatch on {label} {name}");
                println!("PARITY\t{label}\t{name}\t{threads}\tOK\t{want_len}\t{got_sha}");
            }

            let n = arms.len();
            for r in 0..rounds {
                for step in 0..n {
                    let ai = (r + step) % n;
                    if cold {
                        flush_l3(&mut cold_buf);
                    }
                    let cpu0 = thread_cpu_ns();
                    let ticks0 = read_proc_cpu_ticks();
                    let w0 = Instant::now();
                    let st = run_arm(arms[ai], threads, &bz2, &mut out);
                    let wall_ns = w0.elapsed().as_nanos() as u64;
                    let cpu_ns = thread_cpu_ns().saturating_sub(cpu0);
                    let proc_ticks = read_proc_cpu_ticks().saturating_sub(ticks0);
                    assert_eq!(out.len(), want_len);
                    let (spawned, peak_slots, peak_ready_kib, worker_heap_kib) = match st {
                        Some(s) => (
                            s.workers_spawned,
                            s.peak_live_slots,
                            s.peak_ready_bytes / 1024,
                            s.peak_worker_heap.total_bytes() / 1024,
                        ),
                        None => (threads, 0, 0, 0),
                    };
                    println!(
                        "RUN\t{label}\t{}\t{threads}\t{r}\t{step}\t{wall_ns}\t{cpu_ns}\t{proc_ticks}\t{spawned}\t{peak_slots}\t{peak_ready_kib}\t{worker_heap_kib}",
                        arm_names[ai]
                    );
                }
            }
        }
        "callgrind" => {
            let arm_name = get_arg(&args, "--arm").expect("missing --arm");
            let threads: usize = get_arg(&args, "--threads")
                .map(|s| s.parse().unwrap())
                .unwrap_or(1);
            let arm = parse_arm(&arm_name);
            let mut out = Vec::new();
            run_arm(arm, threads, &bz2, &mut out);
            println!(
                "CALLGRIND_DONE\t{arm_name}\tthreads={threads}\tbytes={}\tsha256={}",
                out.len(),
                sha256_hex(&out)
            );
        }
        "rss" => {
            let arm_name = get_arg(&args, "--arm").expect("missing --arm");
            let threads: usize = get_arg(&args, "--threads")
                .map(|s| s.parse().unwrap())
                .unwrap_or(1);
            let arm = parse_arm(&arm_name);
            let mut out = Vec::new();
            let t0 = Instant::now();
            let st = run_arm(arm, threads, &bz2, &mut out);
            let wall_ms = t0.elapsed().as_nanos() as f64 / 1e6;
            let hwm_kib = read_vm_hwm_kib();
            let (spawned, peak_slots, peak_ready_kib, peak_pool_kib, wheap_kib) = match st {
                Some(s) => (
                    s.workers_spawned,
                    s.peak_live_slots,
                    s.peak_ready_bytes / 1024,
                    s.peak_pool_buf_bytes / 1024,
                    s.peak_worker_heap.total_bytes() / 1024,
                ),
                None => (threads, 0, 0, 0, 0),
            };
            println!(
                "RSS\t{arm_name}\t{threads}\twall_ms={wall_ms:.2}\tvm_hwm_kib={hwm_kib}\tworkers={spawned}\tpeak_slots={peak_slots}\tpeak_ready_kib={peak_ready_kib}\tpeak_pool_kib={peak_pool_kib}\tworker_heap_kib={wheap_kib}\tbytes={}",
                out.len()
            );
        }
        other => panic!("unknown mode {other}"),
    }
}
