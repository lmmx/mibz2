#![forbid(unsafe_code)]
//! CLI harness for `decoder-composition--zero-handover-header-routed-nonopen`:
//! - `census <name>=<path> ...`        Stage 0 pre-Huffman header feature census
//! - `verify <name>=<path> ...`        SHA-256 exactness across all arms (1T + 2T)
//! - `anatomy <name>=<path> ...`       Per-stage routing & worker heap anatomy
//! - `bench1t <name>=<path> <rounds> <cold_mb> [policy]`
//! - `benchpar <name>=<path> <threads> <rounds> <cold_mb> [policy]`
//! - `rss <arm> <path> <threads>`      Isolated-process VmHWM measurement
//! - `callgrind-arm <arm> <path>`      Single-arm decode for Valgrind Callgrind

use std::hint::black_box;
use std::io::{self, Read};
use std::sync::Arc;
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool::open_core::open_cap;
use denser_anchor_quadspell_cycle_pool::pipeline::{
    decode_seq_sink as da_decode_seq_sink, BlockEngine,
};
use denser_anchor_quadspell_cycle_pool::pool::decode_overlapping_sink;
use mibz2::bits::Bits;
use mibz2::block::{self, Item, ScanScratch};
use mibz2::bwt::OpenCells;
use mibz2::runs::{self, Runs};
use mibz2::{mtf, BzReader, Kernels};
use zero_handover_header_routed_nonopen::header_route::{
    classify_block_header, peek_header_features, HeaderRoute, RoutePolicy,
};
use zero_handover_header_routed_nonopen::pool::{decode_dual_pool_sink, decode_seq_sink};
use zero_handover_header_routed_nonopen::worker::DualWorkerConfig;
use zero_handover_high_concurrency_pipeline::stream_pool::{
    check_end_magic, decode_l3_pool_sink, decode_seq_sink as decode_2436_seq_sink,
    parse_stream_header, PoolConfig,
};
use zero_handover_high_concurrency_pipeline::worker::WorkerConfig as W2436Config;

/// Minimal pure-Rust SHA-256 hasher (zero external dependencies, `#![forbid(unsafe_code)]`).
struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bytes: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_bytes: 0,
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for (i, &wi) in w.iter().enumerate() {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(wi);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
        self.h[5] = self.h[5].wrapping_add(f);
        self.h[6] = self.h[6].wrapping_add(g);
        self.h[7] = self.h[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bytes += data.len() as u64;
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                self.compress(&blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: [u8; 64] = data[..64].try_into().unwrap();
            self.compress(&blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finish_hex(mut self) -> String {
        let total_bits = self.total_bytes * 8;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            for b in &mut self.buf[self.buf_len..64] {
                *b = 0;
            }
            let blk = self.buf;
            self.compress(&blk);
            self.buf_len = 0;
        }
        for b in &mut self.buf[self.buf_len..56] {
            *b = 0;
        }
        self.buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        let blk = self.buf;
        self.compress(&blk);
        let mut s = String::with_capacity(64);
        for word in self.h {
            s.push_str(&format!("{word:08x}"));
        }
        s
    }
}

fn thread_cpu_ns() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(v) = first.parse::<u64>() {
                return v;
            }
        }
    }
    0
}

fn process_cpu_ticks() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(rparen) = s.rfind(')') {
            let rest: Vec<&str> = s[rparen + 2..].split_whitespace().collect();
            // After ')': field 3 is index 0; utime is field 14 (idx 11), stime is field 15 (idx 12).
            if rest.len() > 12 {
                let utime: u64 = rest[11].parse().unwrap_or(0);
                let stime: u64 = rest[12].parse().unwrap_or(0);
                return utime + stime;
            }
        }
    }
    0
}

fn read_vm_hwm_kib() -> usize {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

fn flush_cache(buf: &mut [u8], step: u8) {
    if buf.is_empty() {
        return;
    }
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(step);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    black_box(acc);
}

fn parse_policy(spec: Option<&str>) -> RoutePolicy {
    match spec {
        None | Some("default") => RoutePolicy::CALIBRATED_DEFAULT,
        Some("disabled") => RoutePolicy::DISABLED,
        Some(other) => {
            // Format: fast_hi,fast_lo,rn_permille[,max_prun_q16,min_syms_pct]
            let parts: Vec<usize> = other
                .split(',')
                .map(|p| p.parse().expect("policy int"))
                .collect();
            assert!(parts.len() >= 3, "policy format: hi,lo,rn[,prun,minsyms]");
            RoutePolicy {
                enabled: true,
                fast_nonopen_est_syms_pct: parts[0],
                fast_open_est_syms_pct: parts[1],
                rn_permille_thresh: parts[2] as u32,
                max_prun_q16: parts.get(3).copied().unwrap_or(0) as u32,
                min_syms_pct_for_prun: parts.get(4).copied().unwrap_or(usize::MAX),
            }
        }
    }
}

fn decode_ship_1t(data: &[u8], mut sink: impl FnMut(&[u8])) -> io::Result<usize> {
    let mut r = BzReader::new(data);
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0usize;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sink(&buf[..n]);
        total += n;
    }
    Ok(total)
}

fn decode_ship_open1t(data: &Arc<[u8]>, mut sink: impl FnMut(&[u8])) -> io::Result<usize> {
    let mut r = BzReader::parallel_workers_with::<OpenCells>(
        io::Cursor::new(Arc::clone(data)),
        1,
        4,
        Kernels::detect(),
    );
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0usize;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sink(&buf[..n]);
        total += n;
    }
    Ok(total)
}

fn decode_ship_par(
    data: &Arc<[u8]>,
    threads: usize,
    mut sink: impl FnMut(&[u8]),
) -> io::Result<(usize, usize)> {
    let mut r = BzReader::parallel(io::Cursor::new(Arc::clone(data)), threads);
    let workers = r.parallel_decoder().map_or(1, |d| d.threads());
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0usize;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sink(&buf[..n]);
        total += n;
    }
    Ok((total, workers))
}

fn run_arm_1t(
    arm: &str,
    data: &Arc<[u8]>,
    policy: RoutePolicy,
    mut sink: impl FnMut(&[u8]),
) -> usize {
    let mut total = 0usize;
    match arm {
        "C0_ship" => {
            total = decode_ship_1t(data, &mut sink).expect("C0_ship");
        }
        "C0_ship_open1t" => {
            total = decode_ship_open1t(data, &mut sink).expect("C0_ship_open1t");
        }
        "C1_2391" => {
            let cfg = denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_inllong").unwrap();
            let eng = BlockEngine::FusedStream(cfg);
            da_decode_seq_sink(data, eng, |c| {
                total += c.len();
                sink(c);
            })
            .expect("C1_2391");
        }
        "C2_2436" => {
            decode_2436_seq_sink(data, W2436Config::m1_inllong(), false, |c| {
                total += c.len();
                sink(c);
            })
            .expect("C2_2436");
        }
        "V1_hdr_runs" => {
            decode_seq_sink(
                data,
                DualWorkerConfig::v1_hdr_runs_inllong(policy),
                false,
                |c| {
                    total += c.len();
                    sink(c);
                },
            )
            .expect("V1_hdr_runs");
        }
        "V2_hdr_inllong_nm" => {
            decode_seq_sink(
                data,
                DualWorkerConfig::v2_hdr_inllong_nomemset(policy),
                false,
                |c| {
                    total += c.len();
                    sink(c);
                },
            )
            .expect("V2_hdr_inllong_nm");
        }
        "V2_hdr_dual_nm" => {
            decode_seq_sink(
                data,
                DualWorkerConfig::v2_hdr_dual_nomemset(policy),
                false,
                |c| {
                    total += c.len();
                    sink(c);
                },
            )
            .expect("V2_hdr_dual_nm");
        }
        other => panic!("unknown 1T arm: {other}"),
    }
    total
}

fn run_arm_par(
    arm: &str,
    data: &Arc<[u8]>,
    threads: usize,
    policy: RoutePolicy,
    mut sink: impl FnMut(&[u8]),
) -> (usize, usize, usize) {
    let mut total = 0usize;
    let pcfg = PoolConfig::default();
    match arm {
        "C0_ship" => {
            let (n, w) = decode_ship_par(data, threads, &mut sink).expect("C0_ship par");
            (n, w, 0)
        }
        "C1_2391" => {
            let cfg = denser_anchor_quadspell_cycle_pool::find_arm("V2_a32_k12_inllong").unwrap();
            let eng = BlockEngine::FusedStream(cfg);
            let _ = decode_overlapping_sink(data, threads, eng, |c| {
                total += c.len();
                sink(c);
            })
            .expect("C1_2391 par");
            (total, threads, 0)
        }
        "C2_2436" => {
            let st = decode_l3_pool_sink(data, threads, W2436Config::m1_inllong(), pcfg, |c| {
                total += c.len();
                sink(c);
            })
            .expect("C2_2436 par");
            (total, st.workers_spawned, st.peak_ready_bytes)
        }
        "V1_hdr_runs" => {
            let st = decode_dual_pool_sink(
                data,
                threads,
                DualWorkerConfig::v1_hdr_runs_inllong(policy),
                pcfg,
                |c| {
                    total += c.len();
                    sink(c);
                },
            )
            .expect("V1_hdr_runs par");
            (total, st.workers_spawned, st.peak_ready_bytes)
        }
        "V2_hdr_inllong_nm" => {
            let st = decode_dual_pool_sink(
                data,
                threads,
                DualWorkerConfig::v2_hdr_inllong_nomemset(policy),
                pcfg,
                |c| {
                    total += c.len();
                    sink(c);
                },
            )
            .expect("V2_hdr_inllong_nm par");
            (total, st.workers_spawned, st.peak_ready_bytes)
        }
        "V2_hdr_dual_nm" => {
            let st = decode_dual_pool_sink(
                data,
                threads,
                DualWorkerConfig::v2_hdr_dual_nomemset(policy),
                pcfg,
                |c| {
                    total += c.len();
                    sink(c);
                },
            )
            .expect("V2_hdr_dual_nm par");
            (total, st.workers_spawned, st.peak_ready_bytes)
        }
        other => panic!("unknown par arm: {other}"),
    }
}

fn cmd_census(args: &[String]) {
    println!(
        "corpus\tblk\tlevel\tmax_len\tn_rows\tn_in_use\tn_groups\tn_sel\test_syms_pct\tp_run_q16\test_rn_pm\tactual_rn_pm\topen_cap_admit\ttakes_runs\tdefault_route"
    );
    let k = Kernels::detect();
    let mut scan = Box::new(ScanScratch::default());
    let mut syms = Vec::new();
    let mut runs_buf = Runs::default();
    let mut ll = Vec::new();

    for spec in args {
        let (name, path) = spec.split_once('=').expect("corpus spec name=path");
        let data = std::fs::read(path).expect("read corpus");
        let mut byte_pos = 0usize;
        let mut blk_idx = 0usize;

        while byte_pos < data.len() {
            let level = parse_stream_header(&data, byte_pos).expect("header");
            let mut bit_pos = ((byte_pos as u64) + 4) * 8;
            loop {
                if let Some(next_byte) = {
                    let mut br = Bits::at(&data, bit_pos);
                    let hi = u64::from(br.bits(24));
                    let lo = u64::from(br.bits(24));
                    let magic = (hi << 24) | lo;
                    if magic == mibz2::block::END_MAGIC {
                        let _ = br.bits(32);
                        Some(br.bit_pos().div_ceil(8) as usize)
                    } else {
                        None
                    }
                } {
                    byte_pos = next_byte;
                    break;
                }

                let feat = peek_header_features(&data, bit_pos, level).expect("valid block header");
                let route =
                    classify_block_header(&data, bit_pos, level, RoutePolicy::CALIBRATED_DEFAULT);

                let mut br = Bits::at(&data, bit_pos);
                let block = match block::read_item_with_scratch(&mut br, level, syms, &mut scan) {
                    Ok(Item::Block(b)) => b,
                    other => panic!("unexpected item in census: {}", other.is_ok()),
                };
                bit_pos = br.bit_pos();
                let takes = runs::takes_runs(&block);
                let (n_rows, actual_recs) = if takes {
                    let n = runs::front(&block, &mut runs_buf, k).expect("runs::front");
                    (n, runs_buf.records().len())
                } else {
                    let mut counts = [0u32; 256];
                    let n = mtf::mtf(&block, &mut ll, &mut counts, k).expect("mtf");
                    // Count exact maximal runs on ll (capped at 127 like Runs)
                    let mut recs = 0usize;
                    let mut i = 0;
                    while i < n {
                        let b = ll[i];
                        let mut rlen = 1usize;
                        while i + rlen < n && ll[i + rlen] == b && rlen < 127 {
                            rlen += 1;
                        }
                        recs += 1;
                        i += rlen;
                    }
                    (n, recs)
                };
                syms = block.syms;

                let actual_rn_pm = if n_rows > 0 {
                    ((actual_recs as u64 * 1000) / n_rows as u64).min(1000)
                } else {
                    0
                };
                let open_ok = open_cap(actual_recs, n_rows, block.orig_ptr, 16).is_some();
                let est_syms_pct = (feat.est_syms * 100) / feat.max_len.max(1);
                let rstr = match route {
                    HeaderRoute::OpenCandidate => "Open",
                    HeaderRoute::NonOpenRuns => "NonOpen",
                    HeaderRoute::Uncertain => "Uncertain",
                };
                println!(
                    "{name}\t{blk_idx}\t{level}\t{}\t{n_rows}\t{}\t{}\t{}\t{est_syms_pct}\t{}\t{}\t{actual_rn_pm}\t{}\t{}\t{rstr}",
                    feat.max_len,
                    feat.n_in_use,
                    feat.n_groups,
                    feat.n_sel,
                    feat.p_run_q16,
                    feat.est_rn_permille,
                    usize::from(open_ok),
                    usize::from(takes),
                );
                blk_idx += 1;
            }
        }
    }
}

fn cmd_verify(args: &[String], policy: RoutePolicy) {
    let arms_1t = [
        "C0_ship",
        "C0_ship_open1t",
        "C1_2391",
        "C2_2436",
        "V1_hdr_runs",
        "V2_hdr_inllong_nm",
        "V2_hdr_dual_nm",
    ];
    let arms_par = [
        "C0_ship",
        "C1_2391",
        "C2_2436",
        "V1_hdr_runs",
        "V2_hdr_inllong_nm",
        "V2_hdr_dual_nm",
    ];
    let mut checks = 0usize;
    for spec in args {
        let (name, path) = spec.split_once('=').expect("name=path");
        let data: Arc<[u8]> = std::fs::read(path).expect("read").into();
        let mut ref_sha = Sha256::new();
        let ref_bytes = decode_ship_1t(&data, |c| ref_sha.update(c)).expect("ref");
        let ref_hex = ref_sha.finish_hex();

        for arm in arms_1t {
            let mut h = Sha256::new();
            let got_bytes = run_arm_1t(arm, &data, policy, |c| h.update(c));
            let got_hex = h.finish_hex();
            assert_eq!(
                (got_bytes, &got_hex),
                (ref_bytes, &ref_hex),
                "1T mismatch corpus={name} arm={arm}"
            );
            checks += 1;
        }
        for arm in arms_par {
            let mut h = Sha256::new();
            let (got_bytes, _, _) = run_arm_par(arm, &data, 2, policy, |c| h.update(c));
            let got_hex = h.finish_hex();
            assert_eq!(
                (got_bytes, &got_hex),
                (ref_bytes, &ref_hex),
                "2T mismatch corpus={name} arm={arm}"
            );
            checks += 1;
        }
        println!("PASS\t{name}\tbytes={ref_bytes}\tsha256={ref_hex}\tchecks=13");
    }
    println!("ALL_VERIFY_PASS\ttotal_checks={checks}");
}

fn cmd_anatomy(args: &[String], policy: RoutePolicy) {
    println!(
        "corpus\tarm\tblks\thdr_runs\thdr_mtf\thdr_small\topen_str\topen_mr\topen_fb\tchimeric\tcls_ms\tno_huff_ms\tno_inv_ms\top_huff_ms\top_fin_ms\theap_kib\tseg_alloc"
    );
    for spec in args {
        let (name, path) = spec.split_once('=').expect("name=path");
        let data = std::fs::read(path).expect("read");
        for (arm_name, wcfg) in [
            ("ctrl_no_hdr", DualWorkerConfig::ctrl_no_hdr_inllong()),
            ("V1_hdr_runs", DualWorkerConfig::v1_hdr_runs_inllong(policy)),
            (
                "V2_hdr_dual_nm",
                DualWorkerConfig::v2_hdr_dual_nomemset(policy),
            ),
        ] {
            let st = decode_seq_sink(&data, wcfg, true, |c| {
                black_box(c);
            })
            .expect("anatomy decode");
            let a = st.anatomy.unwrap();
            let h = st.peak_worker_heap;
            println!(
                "{name}\t{arm_name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.1}\t{}",
                a.blocks_total,
                a.blocks_hdr_nonopen_runs,
                a.blocks_hdr_nonopen_mtf,
                a.blocks_hdr_nonopen_small,
                a.blocks_hdr_open_streamed,
                a.blocks_hdr_open_maxruns,
                a.blocks_hdr_open_fallback_seg,
                a.blocks_hdr_open_chimeric,
                a.ns_hdr_classify as f64 / 1e6,
                a.ns_nonopen_huff as f64 / 1e6,
                a.ns_nonopen_invert_rle_crc as f64 / 1e6,
                a.ns_open_huff_p1 as f64 / 1e6,
                a.ns_open_finish as f64 / 1e6,
                h.total_bytes() as f64 / 1024.0,
                usize::from(h.seg_allocated),
            );
        }
    }
}

fn cmd_bench1t(spec: &str, rounds: usize, cold_mb: usize, policy: RoutePolicy) {
    let (name, path) = spec.split_once('=').expect("name=path");
    let data: Arc<[u8]> = std::fs::read(path).expect("read").into();
    let arms = [
        "C0_ship",
        "C0_ship_open1t",
        "C1_2391",
        "C2_2436",
        "V1_hdr_runs",
        "V2_hdr_inllong_nm",
        "V2_hdr_dual_nm",
    ];
    let mut cold_buf = vec![0u8; cold_mb * 1024 * 1024];

    // 1 warmup round across all arms
    for arm in arms {
        black_box(run_arm_1t(arm, &data, policy, |c| {
            black_box(c);
        }));
    }

    println!("corpus\tround\tarm\twall_ms\tcpu_ms\tbytes");
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        order.rotate_left(r % arms.len());
        if r % 2 == 1 {
            order.reverse();
        }
        for (idx, &ai) in order.iter().enumerate() {
            flush_cache(&mut cold_buf, (r * 13 + idx + 1) as u8);
            let arm = arms[ai];
            let c0 = thread_cpu_ns();
            let t0 = Instant::now();
            let bytes = run_arm_1t(arm, &data, policy, |c| {
                black_box(c);
            });
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let cpu_ms = (thread_cpu_ns().saturating_sub(c0)) as f64 / 1e6;
            println!("{name}\t{r}\t{arm}\t{wall_ms:.4}\t{cpu_ms:.4}\t{bytes}");
        }
    }
}

fn cmd_benchpar(spec: &str, threads: usize, rounds: usize, cold_mb: usize, policy: RoutePolicy) {
    let (name, path) = spec.split_once('=').expect("name=path");
    let data: Arc<[u8]> = std::fs::read(path).expect("read").into();
    let arms = [
        "C0_ship",
        "C1_2391",
        "C2_2436",
        "V1_hdr_runs",
        "V2_hdr_inllong_nm",
        "V2_hdr_dual_nm",
    ];
    let mut cold_buf = vec![0u8; cold_mb * 1024 * 1024];

    for arm in arms {
        black_box(run_arm_par(arm, &data, threads, policy, |c| {
            black_box(c);
        }));
    }

    println!("corpus\tthreads\tround\tarm\twall_ms\tproc_cpu_ms\tworkers\tpeak_ready_kib\tbytes");
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        order.rotate_left(r % arms.len());
        if r % 2 == 1 {
            order.reverse();
        }
        for (idx, &ai) in order.iter().enumerate() {
            flush_cache(&mut cold_buf, (r * 17 + idx + 1) as u8);
            let arm = arms[ai];
            let p0 = process_cpu_ticks();
            let t0 = Instant::now();
            let (bytes, workers, peak_ready) = run_arm_par(arm, &data, threads, policy, |c| {
                black_box(c);
            });
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            // Linux USER_HZ = 100 -> 10 ms per tick
            let proc_cpu_ms = (process_cpu_ticks().saturating_sub(p0)) as f64 * 10.0;
            println!(
                "{name}\t{threads}\t{r}\t{arm}\t{wall_ms:.4}\t{proc_cpu_ms:.1}\t{workers}\t{:.1}\t{bytes}",
                peak_ready as f64 / 1024.0
            );
        }
    }
}

fn cmd_rss(arm: &str, path: &str, threads: usize, policy: RoutePolicy) {
    let data: Arc<[u8]> = std::fs::read(path).expect("read").into();
    let t0 = Instant::now();
    let (bytes, workers, peak_ready) = if threads <= 1 {
        let b = run_arm_1t(arm, &data, policy, |c| {
            black_box(c);
        });
        (b, 1, 0)
    } else {
        run_arm_par(arm, &data, threads, policy, |c| {
            black_box(c);
        })
    };
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    let hwm_kib = read_vm_hwm_kib();
    println!(
        "{arm}\t{threads}\t{wall_ms:.3}\t{hwm_kib}\t{workers}\t{:.1}\t{bytes}",
        peak_ready as f64 / 1024.0
    );
}

fn cmd_callgrind_arm(arm: &str, path: &str, policy: RoutePolicy) {
    let data: Arc<[u8]> = std::fs::read(path).expect("read").into();
    let mut sum = 0u64;
    let bytes = run_arm_1t(arm, &data, policy, |c| {
        if let Some(&b) = c.first() {
            sum = sum.wrapping_add(u64::from(b));
        }
        black_box(c);
    });
    println!("callgrind\t{arm}\tbytes={bytes}\tcheck={sum}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage: zero-handover-header-routed-nonopen <census|verify|anatomy|bench1t|benchpar|rss|callgrind-arm> ..."
        );
        std::process::exit(2);
    }
    let _ = check_end_magic;
    match args[1].as_str() {
        "census" => cmd_census(&args[2..]),
        "verify" => {
            let (policy, rest) = if args.get(2).map(String::as_str) == Some("--policy") {
                (parse_policy(args.get(3).map(String::as_str)), &args[4..])
            } else {
                (RoutePolicy::CALIBRATED_DEFAULT, &args[2..])
            };
            cmd_verify(rest, policy);
        }
        "anatomy" => {
            let (policy, rest) = if args.get(2).map(String::as_str) == Some("--policy") {
                (parse_policy(args.get(3).map(String::as_str)), &args[4..])
            } else {
                (RoutePolicy::CALIBRATED_DEFAULT, &args[2..])
            };
            cmd_anatomy(rest, policy);
        }
        "bench1t" => {
            let spec = &args[2];
            let rounds: usize = args[3].parse().expect("rounds");
            let cold_mb: usize = args[4].parse().expect("cold_mb");
            let policy = parse_policy(args.get(5).map(String::as_str));
            cmd_bench1t(spec, rounds, cold_mb, policy);
        }
        "benchpar" => {
            let spec = &args[2];
            let threads: usize = args[3].parse().expect("threads");
            let rounds: usize = args[4].parse().expect("rounds");
            let cold_mb: usize = args[5].parse().expect("cold_mb");
            let policy = parse_policy(args.get(6).map(String::as_str));
            cmd_benchpar(spec, threads, rounds, cold_mb, policy);
        }
        "rss" => {
            let arm = &args[2];
            let path = &args[3];
            let threads: usize = args[4].parse().expect("threads");
            let policy = parse_policy(args.get(5).map(String::as_str));
            cmd_rss(arm, path, threads, policy);
        }
        "callgrind-arm" => {
            let arm = &args[2];
            let path = &args[3];
            let policy = parse_policy(args.get(4).map(String::as_str));
            cmd_callgrind_arm(arm, path, policy);
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
