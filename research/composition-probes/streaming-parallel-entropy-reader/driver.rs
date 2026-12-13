#![forbid(unsafe_code)]
//! Unified `#![forbid(unsafe_code)]` benchmark & verification driver for Grids 1–4.
//! Supports `bz`, `ms`, `sf`, `sfg`, and `p` (`pooled.rs`), plus Grid 1 `finder` micro-benchmark.

use mibz2::multi_scan::{decode_multi_scan, MultiScanConfig};
use mibz2::pooled::decode_pooled_with;
use mibz2::stream_discovery::{find_blocks_block_only, find_blocks_pooled64};
use mibz2::stream_fused::{decode_stream_fused, FusedConfig};
use mibz2::thread_stats::TelemetrySnapshot;
use mibz2::{BzReader, Kernels};
use std::fs::File;
use std::io::{BufRead, Cursor};
use std::time::Instant;

/// Exact ordered little-endian u64 fold (matches PR #3070 / #3072 verification contract).
struct Fold {
    acc: u64,
    rem: [u8; 8],
    rem_len: usize,
    total_bytes: u64,
}

impl Fold {
    fn new() -> Self {
        Self {
            acc: 0,
            rem: [0; 8],
            rem_len: 0,
            total_bytes: 0,
        }
    }

    #[inline]
    fn update(&mut self, mut bytes: &[u8]) {
        self.total_bytes += bytes.len() as u64;
        if self.rem_len > 0 {
            let take = (8 - self.rem_len).min(bytes.len());
            self.rem[self.rem_len..self.rem_len + take].copy_from_slice(&bytes[..take]);
            self.rem_len += take;
            bytes = &bytes[take..];
            if self.rem_len == 8 {
                let w = u64::from_le_bytes(self.rem);
                self.acc = self.acc.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(w);
                self.rem_len = 0;
            }
        }
        let (chunks, tail) = bytes.as_chunks::<8>();
        for c in chunks {
            let w = u64::from_le_bytes(*c);
            self.acc = self.acc.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(w);
        }
        if !tail.is_empty() {
            self.rem[..tail.len()].copy_from_slice(tail);
            self.rem_len = tail.len();
        }
    }

    fn finish(mut self) -> (u64, u64) {
        if self.rem_len > 0 {
            for b in &mut self.rem[self.rem_len..] {
                *b = 0;
            }
            let w = u64::from_le_bytes(self.rem);
            self.acc = self.acc.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(w);
            self.rem_len = 0;
        }
        (self.total_bytes, self.acc)
    }
}

/// Simple byte-sum + FNV-1a-64 hash for independent corpus verification.
struct Hasher64 {
    h: u64,
    total: u64,
}

impl Hasher64 {
    fn new() -> Self {
        Self {
            h: 0xcbf29ce484222325,
            total: 0,
        }
    }

    #[inline]
    fn update(&mut self, bytes: &[u8]) {
        self.total += bytes.len() as u64;
        // Fast 8-byte stride mix for low-overhead ordered verification.
        let (chunks, tail) = bytes.as_chunks::<8>();
        let mut h = self.h;
        for c in chunks {
            h ^= u64::from_le_bytes(*c);
            h = h.wrapping_mul(0x100000001b3);
        }
        for &b in tail {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        self.h = h;
    }
}

#[derive(Default, Clone, Copy)]
struct ProcMetrics {
    utime_ticks: u64,
    stime_ticks: u64,
    minflt: u64,
    vmhwm_kib: u64,
    nvcsw: u64,
    nivcsw: u64,
}

fn read_proc_metrics() -> ProcMetrics {
    let mut m = ProcMetrics::default();
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(rparen) = stat.rfind(')') {
            let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
            // After comm+state: index 7 = minflt (field 10), 11 = utime (14), 12 = stime (15).
            if fields.len() > 13 {
                m.minflt = fields[7].parse().unwrap_or(0);
                m.utime_ticks = fields[11].parse().unwrap_or(0);
                m.stime_ticks = fields[12].parse().unwrap_or(0);
            }
        }
    }
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(v) = line.strip_prefix("VmHWM:") {
                m.vmhwm_kib = v
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("voluntary_ctxt_switches:") {
                m.nvcsw = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
                m.nivcsw = v.trim().parse().unwrap_or(0);
            }
        }
    }
    m
}

fn run_finder_bench(path: &str, repeats: usize) {
    let data = std::fs::read(path).expect("read finder corpus");
    let len_gb = data.len() as f64 / 1e9;
    println!("round\tvariant\twall_ms\tgb_s\thits\tcold_hits");
    let mut out_bo = Vec::with_capacity(4096);
    let mut out_p64 = Vec::with_capacity(4096);
    for r in 1..=repeats {
        let order: [&str; 2] = if r % 2 == 1 {
            ["f4_block_only", "pooled64"]
        } else {
            ["pooled64", "f4_block_only"]
        };
        for var in order {
            if var == "f4_block_only" {
                out_bo.clear();
                let mut ch = 0u64;
                let t0 = Instant::now();
                find_blocks_block_only(&data, &mut out_bo, &mut ch);
                let dt_s = t0.elapsed().as_secs_f64();
                println!(
                    "{r}\tf4_block_only\t{:.4}\t{:.4}\t{}\t{ch}",
                    dt_s * 1e3,
                    len_gb / dt_s,
                    out_bo.len()
                );
            } else {
                out_p64.clear();
                let mut ch = 0u64;
                let t0 = Instant::now();
                find_blocks_pooled64(&data, &mut out_p64, &mut ch);
                let dt_s = t0.elapsed().as_secs_f64();
                println!(
                    "{r}\tpooled64\t{:.4}\t{:.4}\t{}\t{ch}",
                    dt_s * 1e3,
                    len_gb / dt_s,
                    out_p64.len()
                );
            }
        }
        assert_eq!(out_bo, out_p64, "finder mismatch on {path}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: driver finder <path> <repeats>");
        eprintln!("   or: driver run <arch> <io:mem|file> <workers> <slots> <scanners> <k_inv> <chunk_kb> <ready_mb> <tour:0|1> <path>");
        std::process::exit(2);
    }
    if args[1] == "finder" {
        let path = &args[2];
        let repeats: usize = args[3].parse().expect("repeats");
        run_finder_bench(path, repeats);
        return;
    }
    if args[1] != "run" || args.len() < 12 {
        eprintln!("invalid arguments: {args:?}");
        std::process::exit(2);
    }

    let arch = args[2].as_str();
    let io_mode = args[3].as_str();
    let workers: usize = args[4].parse().expect("workers");
    let slots: usize = args[5].parse().expect("slots");
    let scanners: usize = args[6].parse().expect("scanners");
    let k_inv: usize = args[7].parse().expect("k_inv");
    let chunk_kb: usize = args[8].parse().expect("chunk_kb");
    let ready_mb: usize = args[9].parse().expect("ready_mb");
    let tour_on: bool = args[10] == "1";
    let path = &args[11];

    mibz2::configure(tour_on);
    mibz2::reset_bz_diag();

    let preloaded: Option<Vec<u8>> = if io_mode == "mem" {
        Some(std::fs::read(path).expect("read input"))
    } else {
        None
    };

    let k = Kernels::detect();
    let mut fold = Fold::new();
    let mut h64 = Hasher64::new();

    let p0 = read_proc_metrics();
    let t0 = Instant::now();

    let tel: TelemetrySnapshot = match arch {
        "bz" => {
            fn drain_bz<R: std::io::Read>(
                mut r: BzReader<R>,
                fold: &mut Fold,
                h64: &mut Hasher64,
            ) {
                loop {
                    let slice = r.fill_buf().expect("bz fill_buf");
                    if slice.is_empty() {
                        break;
                    }
                    let n = slice.len();
                    fold.update(slice);
                    h64.update(slice);
                    r.consume(n);
                }
            }
            if let Some(buf) = preloaded {
                let r = BzReader::parallel_workers(Cursor::new(buf), workers, slots, k, true);
                drain_bz(r, &mut fold, &mut h64);
            } else {
                let f = File::open(path).expect("open input");
                let r = BzReader::parallel_workers(f, workers, slots, k, true);
                drain_bz(r, &mut fold, &mut h64);
            }
            mibz2::take_bz_diag()
        }
        "p" => {
            let buf = preloaded.unwrap_or_else(|| std::fs::read(path).expect("read input"));
            decode_pooled_with(&buf, workers + 1, workers, |slice| {
                fold.update(slice);
                h64.update(slice);
            })
            .expect("pooled decode");
            TelemetrySnapshot::default()
        }
        "ms" => {
            let cfg = MultiScanConfig {
                scanners,
                workers,
                slots,
                ready_bytes_cap: ready_mb << 20,
                chunk_bytes: chunk_kb << 10,
            };
            if let Some(buf) = preloaded {
                decode_multi_scan(Cursor::new(buf), cfg, k, |slice| {
                    fold.update(slice);
                    h64.update(slice);
                })
                .expect("ms decode")
            } else {
                let f = File::open(path).expect("open input");
                decode_multi_scan(f, cfg, k, |slice| {
                    fold.update(slice);
                    h64.update(slice);
                })
                .expect("ms decode")
            }
        }
        "sf" | "sfg" => {
            let cfg = FusedConfig {
                workers,
                slots,
                ready_bytes_cap: ready_mb << 20,
                chunk_bytes: chunk_kb << 10,
                invert_permits: if arch == "sfg" && k_inv > 0 {
                    Some(k_inv)
                } else {
                    None
                },
            };
            if let Some(buf) = preloaded {
                decode_stream_fused(Cursor::new(buf), cfg, k, |slice| {
                    fold.update(slice);
                    h64.update(slice);
                })
                .expect("sf decode")
            } else {
                let f = File::open(path).expect("open input");
                decode_stream_fused(f, cfg, k, |slice| {
                    fold.update(slice);
                    h64.update(slice);
                })
                .expect("sf decode")
            }
        }
        other => panic!("unknown arch: {other}"),
    };

    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    let p1 = read_proc_metrics();
    let (total_bytes, fold_val) = fold.finish();
    let tstats = mibz2::stats();

    let utime_ms = (p1.utime_ticks.saturating_sub(p0.utime_ticks) as f64) * 10.0;
    let stime_ms = (p1.stime_ticks.saturating_sub(p0.stime_ticks) as f64) * 10.0;
    let cpu_ms = utime_ms + stime_ms;
    let minflt = p1.minflt.saturating_sub(p0.minflt);
    let nvcsw = p1.nvcsw.saturating_sub(p0.nvcsw);
    let nivcsw = p1.nivcsw.saturating_sub(p0.nivcsw);

    println!(
        "RESULT\tarch={arch}\tio={io_mode}\tw={workers}\tslots={slots}\ts={scanners}\tkinv={k_inv}\tchunk_kb={chunk_kb}\tready_mb={ready_mb}\ttour={}\tbytes={total_bytes}\tfold={fold_val}\th64={:#018x}\twall_ms={wall_ms:.3}\tcpu_ms={cpu_ms:.1}\tutime_ms={utime_ms:.1}\tstime_ms={stime_ms:.1}\tvmhwm_kib={}\tminflt={minflt}\tnvcsw={nvcsw}\tnivcsw={nivcsw}\tmain_run_ms={:.3}\tfeeder_run_ms={:.3}\tscanner_run_ms={:.3}\tworker_run_ms={:.3}\tfinder_ms={:.3}\tread_ms={:.3}\treconcile_ms={:.3}\tworker_empty_ms={:.3}\tworker_cap_ms={:.3}\tscan_slot_ms={:.3}\tinv_gate_ms={:.3}\tchunks={}\tcands={}\tcold_hits={}\ttail_carry_b={}\tfp_pre={}\tfp_disc={}\tfallback={}\tblocks={}\tw_spawned={}\ts_spawned={}\ttour_calls={}\ttours={}\tvisits={}\tflat_fb={}",
        u8::from(tour_on),
        h64.h,
        p1.vmhwm_kib,
        tel.main_run_ns as f64 / 1e6,
        tel.feeder_run_ns as f64 / 1e6,
        tel.scanner_run_ns as f64 / 1e6,
        tel.worker_run_ns as f64 / 1e6,
        tel.finder_ns as f64 / 1e6,
        tel.read_ns as f64 / 1e6,
        tel.reconcile_ns as f64 / 1e6,
        tel.worker_empty_wait_ns as f64 / 1e6,
        tel.worker_cap_wait_ns as f64 / 1e6,
        tel.scan_slot_wait_ns as f64 / 1e6,
        tel.invert_gate_wait_ns as f64 / 1e6,
        tel.chunks_emitted,
        tel.cands_dispatched,
        tel.cold_hits,
        tel.tail_carry_bytes,
        tel.fp_prefiltered,
        tel.fp_discarded,
        tel.fallback_blocks,
        tel.blocks_decoded,
        tel.workers_spawned,
        tel.scanners_spawned,
        tstats[0],
        tstats[1],
        tstats[2],
        tstats[4],
    );
}
