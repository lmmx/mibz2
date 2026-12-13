#![deny(unsafe_op_in_unsafe_fn)]

mod kernels;
mod metrics;

#[allow(dead_code, unused_variables, unexpected_cfgs, clippy::all)]
mod open_mirror {
    include!(concat!(env!("OUT_DIR"), "/open/mod.rs"));
}

#[allow(dead_code, unused_variables, clippy::all)]
mod proto_2953 {
    include!(concat!(env!("OUT_DIR"), "/proto_2953.rs"));
}

use std::fs::File;
use std::io::Read;
use std::time::{Duration, Instant};

use mibz2::BzReader;

use crate::kernels::{Cells2946, Cells2953};

/// Fast 4-lane 64-bit word fold matching `examples/ab.rs`, with optional untimed SHA-256.
struct StreamHash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
    sha: Option<Sha256>,
}

impl StreamHash {
    fn new(with_sha256: bool) -> Self {
        Self {
            h: [1, 2, 3, 4],
            tail: [0; 32],
            nt: 0,
            n: 0,
            sha: with_sha256.then(Sha256::new),
        }
    }

    #[inline]
    fn block(&mut self, b: &[u8]) {
        for (i, w) in b.chunks_exact(8).enumerate() {
            let w = u64::from_le_bytes(w.try_into().unwrap());
            self.h[i] = (self.h[i] ^ w)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left(31);
        }
    }

    fn update(&mut self, mut b: &[u8]) {
        if let Some(s) = &mut self.sha {
            s.update(b);
        }
        self.n += b.len() as u64;
        if self.nt > 0 {
            let k = (32 - self.nt).min(b.len());
            self.tail[self.nt..self.nt + k].copy_from_slice(&b[..k]);
            self.nt += k;
            b = &b[k..];
            if self.nt < 32 {
                return;
            }
            let t = self.tail;
            self.block(&t);
            self.nt = 0;
        }
        let mut c = b.chunks_exact(32);
        for x in &mut c {
            self.block(x);
        }
        let r = c.remainder();
        self.tail[..r.len()].copy_from_slice(r);
        self.nt = r.len();
    }

    fn finish_u64(&self) -> String {
        let mut x = self.n;
        for (i, h) in self.h.iter().enumerate() {
            x = (x ^ h.rotate_left(i as u32 * 16)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        }
        for &b in &self.tail[..self.nt] {
            x = (x ^ b as u64).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        }
        format!("{x:016x}")
    }

    fn finish_sha256(self) -> Option<String> {
        self.sha.map(|s| s.finish())
    }
}

struct Sha256 {
    st: [u32; 8],
    buf: [u8; 64],
    nb: usize,
    bits: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            st: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            nb: 0,
            bits: 0,
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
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
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(block[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = self.st;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for i in 0..8 {
            self.st[i] = self.st[i].wrapping_add(v[i]);
        }
    }

    fn update(&mut self, mut b: &[u8]) {
        self.bits = self.bits.wrapping_add((b.len() as u64) * 8);
        if self.nb > 0 {
            let k = (64 - self.nb).min(b.len());
            self.buf[self.nb..self.nb + k].copy_from_slice(&b[..k]);
            self.nb += k;
            b = &b[k..];
            if self.nb == 64 {
                let blk = self.buf;
                self.compress(&blk);
                self.nb = 0;
            }
        }
        let mut chunks = b.chunks_exact(64);
        for c in &mut chunks {
            let blk: &[u8; 64] = c.try_into().unwrap();
            self.compress(blk);
        }
        let rem = chunks.remainder();
        self.buf[..rem.len()].copy_from_slice(rem);
        self.nb = rem.len();
    }

    fn finish(mut self) -> String {
        let bits = self.bits;
        self.buf[self.nb] = 0x80;
        self.nb += 1;
        if self.nb > 56 {
            self.buf[self.nb..64].fill(0);
            let blk = self.buf;
            self.compress(&blk);
            self.nb = 0;
        }
        self.buf[self.nb..56].fill(0);
        self.buf[56..64].copy_from_slice(&bits.to_be_bytes());
        let blk = self.buf;
        self.compress(&blk);
        self.st.iter().map(|x| format!("{x:08x}")).collect()
    }
}

fn prespin(ms: u64) {
    if ms == 0 {
        return;
    }
    let end = Instant::now() + Duration::from_millis(ms);
    let mut x = 1u64;
    while Instant::now() < end {
        for _ in 0..1024 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        }
        std::hint::black_box(x);
    }
}

fn vm_hwm_kb() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(num) = rest.split_whitespace().next() {
                if let Ok(v) = num.parse::<u64>() {
                    return v;
                }
            }
        }
    }
    0
}

struct RunMeta {
    resolved_workers: usize,
    resolved_window: u64,
    is_service: bool,
    is_pipelined: bool,
}

fn drain_reader(mut reader: BzReader<File>, hash: &mut StreamHash) -> std::io::Result<RunMeta> {
    let meta = match reader.parallel_decoder() {
        Some(dec) => RunMeta {
            resolved_workers: dec.threads(),
            resolved_window: dec.window(),
            is_service: dec.is_service(),
            is_pipelined: dec.is_pipelined(),
        },
        None => RunMeta {
            resolved_workers: 1,
            resolved_window: 0,
            is_service: false,
            is_pipelined: false,
        },
    };
    let mut buf = vec![0u8; 4 << 20];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hash.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    drop(reader);
    Ok(meta)
}

fn run_arm(
    arm: &str,
    path: &str,
    threads: usize,
    hash: &mut StreamHash,
) -> std::io::Result<RunMeta> {
    let file = File::open(path)?;
    #[cfg(not(feature = "profile"))]
    let reader = match arm {
        "shipped_open" => BzReader::parallel(file, threads),
        "diag_lazy_base" => BzReader::parallel_lazy_as::<mibz2::bwt::LazyCells>(file, threads),
        "diag_lazy_2946" => {
            BzReader::parallel_lazy_as::<Cells2946<true, true, false>>(file, threads)
        }
        "diag_lazy_2953" => BzReader::parallel_lazy_as::<Cells2953<true, false>>(file, threads),
        "diag_eager_base" => BzReader::parallel_lazy_as::<mibz2::bwt::Cells>(file, threads),
        "diag_eager_2946" => {
            BzReader::parallel_lazy_as::<Cells2946<false, true, false>>(file, threads)
        }
        "diag_eager_2953" => BzReader::parallel_lazy_as::<Cells2953<false, false>>(file, threads),
        other => panic!("unknown arm: {other}"),
    };
    #[cfg(feature = "profile")]
    let reader = match arm {
        "shipped_open" => BzReader::parallel_lazy_as::<open_mirror::OpenCells>(file, threads),
        "diag_lazy_base" => {
            BzReader::parallel_lazy_as::<Cells2946<true, false, true>>(file, threads)
        }
        "diag_lazy_2946" => {
            BzReader::parallel_lazy_as::<Cells2946<true, true, true>>(file, threads)
        }
        "diag_lazy_2953" => BzReader::parallel_lazy_as::<Cells2953<true, true>>(file, threads),
        "diag_eager_base" => {
            BzReader::parallel_lazy_as::<Cells2946<false, false, true>>(file, threads)
        }
        "diag_eager_2946" => {
            BzReader::parallel_lazy_as::<Cells2946<false, true, true>>(file, threads)
        }
        "diag_eager_2953" => BzReader::parallel_lazy_as::<Cells2953<false, true>>(file, threads),
        other => panic!("unknown arm: {other}"),
    };
    drain_reader(reader, hash)
}

fn arm_standing(arm: &str) -> &'static str {
    if arm == "shipped_open" {
        "shipped"
    } else {
        "diagnostic_forced_kernel"
    }
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut arm = String::from("shipped_open");
    let mut input = String::new();
    let mut threads: usize = 10;
    let mut prespin_ms: u64 = 100;
    let mut verify_sha256 = false;
    let mut expected_bytes: Option<u64> = None;
    let mut expected_hash: Option<String> = None;
    let mut expected_sha256: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--arm" => {
                i += 1;
                arm = args[i].clone();
            }
            "--input" => {
                i += 1;
                input = args[i].clone();
            }
            "--threads" => {
                i += 1;
                threads = args[i].parse().expect("valid --threads");
            }
            "--prespin-ms" => {
                i += 1;
                prespin_ms = args[i].parse().expect("valid --prespin-ms");
            }
            "--verify-sha256" => {
                verify_sha256 = true;
            }
            "--expected-bytes" => {
                i += 1;
                expected_bytes = Some(args[i].parse().expect("valid --expected-bytes"));
            }
            "--expected-hash" => {
                i += 1;
                expected_hash = Some(args[i].clone());
            }
            "--expected-sha256" => {
                i += 1;
                expected_sha256 = Some(args[i].clone());
            }
            other => panic!("unknown argument: {other}"),
        }
        i += 1;
    }
    assert!(!input.is_empty(), "--input PATH is required");

    prespin(prespin_ms);
    metrics::reset();
    #[cfg(feature = "profile")]
    mibz2::trace::set_level(2);

    let mut hash = StreamHash::new(verify_sha256);
    let t0 = Instant::now();
    let meta = run_arm(&arm, &input, threads, &mut hash)?;
    let wall_ns = t0.elapsed().as_nanos().min(u64::MAX as u128) as u64;

    let decoded_bytes = hash.n;
    let hash64 = hash.finish_u64();
    let sha256 = hash.finish_sha256();
    let rss_kb = vm_hwm_kb();

    if let Some(exp) = expected_bytes {
        assert_eq!(
            decoded_bytes, exp,
            "decoded byte count mismatch on {arm}: got {decoded_bytes}, want {exp}"
        );
    }
    if let Some(ref exp) = expected_hash {
        assert_eq!(
            &hash64, exp,
            "hash64 mismatch on {arm}: got {hash64}, want {exp}"
        );
    }
    if let (Some(ref exp), Some(ref got)) = (&expected_sha256, &sha256) {
        assert_eq!(got, exp, "sha256 mismatch on {arm}: got {got}, want {exp}");
    }

    let profile_mode = cfg!(feature = "profile");
    let sha_json = match &sha256 {
        Some(s) => format!("\"{s}\""),
        None => "null".to_string(),
    };

    #[cfg(feature = "profile")]
    let profile_json = {
        let traces = mibz2::trace::take();
        mibz2::trace::set_level(0);
        let blocks = metrics::take_blocks();
        let rep = metrics::analyze_profile(traces, blocks, wall_ns);
        let hist_str: Vec<String> = rep
            .active_workers_hist
            .iter()
            .map(|v| format!("{v:.6}"))
            .collect();
        let mut route_entries = Vec::new();
        for (name, r) in &rep.routes {
            let share = if rep.total_decoded_bytes > 0 {
                100.0 * (r.decoded_bytes as f64) / (rep.total_decoded_bytes as f64)
            } else {
                0.0
            };
            route_entries.push(format!(
                "\"{name}\":{{\"blocks\":{},\"n_rows\":{},\"decoded_bytes\":{},\"byte_share_pct\":{share:.6},\"slot_prep_ns\":{},\"induction_ns\":{},\"wire_ns\":{},\"emission_ns\":{},\"failed_attempt_ns\":{},\"fallback_invert_ns\":{}}}",
                r.blocks,
                r.n_rows,
                r.decoded_bytes,
                r.slot_prep_ns,
                r.induction_ns,
                r.wire_ns,
                r.emission_ns,
                r.failed_attempt_ns,
                r.fallback_invert_ns,
            ));
        }
        format!(
            "{{\"worker_threads_observed\":{},\"total_blocks\":{},\"total_decoded_bytes\":{},\"wall_trace_ns\":{},\"scan_huffman_ns\":{},\"scan_send_ns\":{},\"scan_wait_slot_ns\":{},\"scan_wait_input_ns\":{},\"scan_cpu_ns\":{},\"scan_run_ns\":{},\"scan_sched_wait_ns\":{},\"first_issue_ns\":{},\"last_issue_ns\":{},\"tail_after_last_issue_ns\":{},\"worker_wait_job_ns\":{},\"worker_starve_before_last_issue_ns\":{},\"worker_starve_while_scanner_scanning_ns\":{},\"worker_starve_while_scanner_waiting_ns\":{},\"worker_run_formation_ns\":{},\"worker_invert_total_ns\":{},\"worker_slot_prep_ns\":{},\"worker_induction_ns\":{},\"worker_wire_ns\":{},\"worker_emission_ns\":{},\"worker_failed_attempt_ns\":{},\"worker_fallback_invert_ns\":{},\"worker_rle1_crc_ns\":{},\"worker_ready_publish_ns\":{},\"worker_cpu_ns\":{},\"worker_run_ns\":{},\"worker_sched_wait_ns\":{},\"active_workers_mean\":{:.6},\"active_workers_hist\":[{}],\"median_issue_to_take_ns\":{},\"median_take_to_ready_ns\":{},\"median_ready_to_read_ns\":{},\"reader_wait_ns\":{},\"reader_consume_ns\":{},\"matched_blocks\":{},\"unmatched_blocks\":{},\"routes\":{{{}}}}}",
            rep.worker_threads_observed,
            rep.total_blocks,
            rep.total_decoded_bytes,
            rep.wall_trace_ns,
            rep.scan_huffman_ns,
            rep.scan_send_ns,
            rep.scan_wait_slot_ns,
            rep.scan_wait_input_ns,
            rep.scan_cpu_ns,
            rep.scan_run_ns,
            rep.scan_sched_wait_ns,
            rep.first_issue_ns,
            rep.last_issue_ns,
            rep.tail_after_last_issue_ns,
            rep.worker_wait_job_ns,
            rep.worker_starve_before_last_issue_ns,
            rep.worker_starve_while_scanner_scanning_ns,
            rep.worker_starve_while_scanner_waiting_ns,
            rep.worker_run_formation_ns,
            rep.worker_invert_total_ns,
            rep.worker_slot_prep_ns,
            rep.worker_induction_ns,
            rep.worker_wire_ns,
            rep.worker_emission_ns,
            rep.worker_failed_attempt_ns,
            rep.worker_fallback_invert_ns,
            rep.worker_rle1_crc_ns,
            rep.worker_ready_publish_ns,
            rep.worker_cpu_ns,
            rep.worker_run_ns,
            rep.worker_sched_wait_ns,
            rep.active_workers_mean,
            hist_str.join(","),
            rep.median_issue_to_take_ns,
            rep.median_take_to_ready_ns,
            rep.median_ready_to_read_ns,
            rep.reader_wait_ns,
            rep.reader_consume_ns,
            rep.matched_blocks,
            rep.unmatched_blocks,
            route_entries.join(","),
        )
    };
    #[cfg(not(feature = "profile"))]
    let profile_json = "null".to_string();

    println!(
        "{{\"arm\":\"{arm}\",\"standing\":\"{}\",\"profile_mode\":{profile_mode},\"requested_threads\":{threads},\"resolved_workers\":{},\"resolved_window\":{},\"is_service\":{},\"is_pipelined\":{},\"wall_ns\":{wall_ns},\"decoded_bytes\":{decoded_bytes},\"hash64\":\"{hash64}\",\"sha256\":{sha_json},\"rss_kb\":{rss_kb},\"profile\":{profile_json}}}",
        arm_standing(&arm),
        meta.resolved_workers,
        meta.resolved_window,
        meta.is_service,
        meta.is_pipelined,
    );
    Ok(())
}
