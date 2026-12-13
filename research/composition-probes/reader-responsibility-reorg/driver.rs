//! Unified exactness, malformed-input parity, timed benchmark, and traced diagnostic driver
//! for `reader-responsibility-reorg`. Zero unsafe code.
#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block, pooled,
    reorg::{decode_reorg, ReorgMetrics, ReorgMode},
    stream::{Event, Scanner, SliceSource},
    BzReader, Error, ErrorKind, Kernels, Scratch,
};
use std::{
    fs,
    io::{self, BufRead, Cursor, Read},
    sync::Arc,
    time::Instant,
};

#[derive(Default, PartialEq, Debug)]
struct Delivery {
    bytes: usize,
    blocks: usize,
    sum: u64,
}

impl Delivery {
    #[inline(never)]
    fn feed(&mut self, x: &[u8], check: Option<&[u8]>) {
        let bytes = std::hint::black_box(x);
        if let Some(raw) = check {
            let start = self.bytes % raw.len();
            assert_eq!(
                bytes,
                &raw[start..start + bytes.len()],
                "byte mismatch at offset {}",
                self.bytes
            );
        }
        self.blocks += 1;
        self.bytes += bytes.len();
        let mut words = bytes.chunks_exact(8);
        let mut sum = self.sum;
        for w in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        for &b in words.remainder() {
            sum = sum.wrapping_add(u64::from(b));
        }
        self.sum = sum;
    }
}

#[derive(Clone)]
struct SharedBytes(Arc<Vec<u8>>);
impl AsRef<[u8]> for SharedBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

/// Hostile streaming `Read` wrapper returning at most `chunk_cap` bytes per `read()` call.
struct ShortReader {
    data: SharedBytes,
    pos: usize,
    chunk_cap: usize,
}

impl Read for ShortReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let rem = &self.data.0[self.pos..];
        if rem.is_empty() {
            return Ok(0);
        }
        let n = rem.len().min(buf.len()).min(self.chunk_cap);
        buf[..n].copy_from_slice(&rem[..n]);
        self.pos += n;
        Ok(n)
    }
}

fn configure_mode(mode: &str) {
    #[cfg(flat_mode)]
    {
        assert_eq!(mode, "FT", "flat binary accepts FT only, got {mode}");
        mibz2::configure(true);
    }
    #[cfg(not(flat_mode))]
    {
        assert_eq!(mode, "C", "expr binary accepts C only, got {mode}");
        mibz2::configure(false);
    }
}

fn run_arm(
    data: SharedBytes,
    arm: &str,
    workers: usize,
    check: Option<&[u8]>,
) -> Result<(Delivery, ReorgMetrics), io::Error> {
    let k = Kernels::detect();
    let mut d = Delivery::default();
    let mut metrics = ReorgMetrics::default();

    match arm {
        "BZ_4W" | "BZ_2W" => {
            #[cfg(reorg_trace)]
            {
                mibz2::thread_stats::reset();
            }
            #[cfg(reorg_trace)]
            let cl0 = mibz2::thread_stats::read_thread_self();
            let slots = if arm == "BZ_4W" {
                4 * workers
            } else {
                2 * workers
            };
            {
                let mut rdr =
                    BzReader::parallel_workers(Cursor::new(data), workers, slots, k, true);
                loop {
                    let x = rdr.fill_buf()?;
                    if x.is_empty() {
                        break;
                    }
                    d.feed(x, check);
                    let n = x.len();
                    rdr.consume(n);
                }
            }
            #[cfg(reorg_trace)]
            {
                let cl1 = mibz2::thread_stats::read_thread_self();
                metrics.caller_exec_ns = cl1.0.saturating_sub(cl0.0);
                metrics.caller_delay_ns = cl1.1.saturating_sub(cl0.1);
                metrics.caller_nvcsw = cl1.3.saturating_sub(cl0.3);
                let st = mibz2::thread_stats::stage_totals();
                metrics.scan_work_ns = st[0];
                metrics.scan_wait_ns = st[1];
                metrics.work_decode_ns = st[2];
                metrics.work_wait_ns = st[3];
                for rec in mibz2::thread_stats::take_records() {
                    match rec.role {
                        "scanner" => {
                            metrics.scanner_exec_ns += rec.exec_ns;
                            metrics.scanner_delay_ns += rec.run_delay_ns;
                            metrics.scanner_nvcsw += rec.nvcsw;
                        }
                        "worker" => {
                            metrics.workers_exec_ns += rec.exec_ns;
                            metrics.workers_delay_ns += rec.run_delay_ns;
                            metrics.workers_nvcsw += rec.nvcsw;
                        }
                        "feeder" => {
                            metrics.caller_help_ns += rec.exec_ns;
                        }
                        _ => {}
                    }
                }
            }
        }
        "POOL" => {
            #[cfg(reorg_trace)]
            {
                mibz2::thread_stats::reset();
            }
            #[cfg(reorg_trace)]
            let cl0 = mibz2::thread_stats::read_thread_self();
            pooled::decode_pooled_with(data.as_ref(), workers + 1, workers, |b| d.feed(b, check))
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            #[cfg(reorg_trace)]
            {
                let cl1 = mibz2::thread_stats::read_thread_self();
                metrics.caller_exec_ns = cl1.0.saturating_sub(cl0.0);
                metrics.caller_delay_ns = cl1.1.saturating_sub(cl0.1);
                metrics.caller_nvcsw = cl1.3.saturating_sub(cl0.3);
                let st = mibz2::thread_stats::stage_totals();
                metrics.scan_work_ns = st[4];
                metrics.work_decode_ns = st[5];
                metrics.work_wait_ns = st[6];
                metrics.scan_wait_ns = st[7]; // finder_ns for POOL
                for rec in mibz2::thread_stats::take_records() {
                    if rec.role == "pool-worker" {
                        metrics.workers_exec_ns += rec.exec_ns;
                        metrics.workers_delay_ns += rec.run_delay_ns;
                        metrics.workers_nvcsw += rec.nvcsw;
                    }
                }
            }
        }
        "REORG_LEAN" | "REORG_HELP" | "REORG_CSCAN" => {
            let rmode = match arm {
                "REORG_LEAN" => ReorgMode::Lean,
                "REORG_HELP" => ReorgMode::CallerHelp,
                "REORG_CSCAN" => ReorgMode::CallerScan,
                _ => unreachable!(),
            };
            let slots = (2 * workers).max(workers + 2);
            metrics = decode_reorg(Cursor::new(data), workers, slots, rmode, k, |b| {
                d.feed(b, check)
            })?;
        }
        "REORG_LEAN_SHORT" | "REORG_HELP_SHORT" | "REORG_CSCAN_SHORT" => {
            let rmode = match arm {
                "REORG_LEAN_SHORT" => ReorgMode::Lean,
                "REORG_HELP_SHORT" => ReorgMode::CallerHelp,
                "REORG_CSCAN_SHORT" => ReorgMode::CallerScan,
                _ => unreachable!(),
            };
            let slots = (2 * workers).max(workers + 2);
            let sr = ShortReader {
                data,
                pos: 0,
                chunk_cap: 137,
            };
            metrics = decode_reorg(sr, workers, slots, rmode, k, |b| d.feed(b, check))?;
        }
        _ => panic!("unknown arm: {arm}"),
    }
    Ok((d, metrics))
}

fn load_repeated(path: &str, copies: usize) -> SharedBytes {
    let one = fs::read(path).expect("read corpus");
    let mut v = Vec::with_capacity(one.len() * copies);
    for _ in 0..copies {
        v.extend_from_slice(&one);
    }
    SharedBytes(Arc::new(v))
}

fn read_proc_ticks_and_rss() -> (u64, u64, u64) {
    let stat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let end = stat.rfind(')').unwrap_or(0);
    let fields: Vec<&str> = stat[end + 2..].split_whitespace().collect();
    let utime: u64 = fields.get(11).and_then(|s| s.parse().ok()).unwrap_or(0);
    let stime: u64 = fields.get(12).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut hwm = 0u64;
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                hwm = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                break;
            }
        }
    }
    (utime, stime, hwm)
}

fn extract_err(res: Result<(Delivery, ReorgMetrics), io::Error>) -> (usize, u64, Option<Error>) {
    match res {
        Ok((d, _)) => (d.bytes, d.sum, None),
        Err(e) => {
            let inner = e.into_inner().and_then(|b| b.downcast::<Error>().ok()).map(|b| *b);
            (0, 0, inner)
        }
    }
}

fn run_with_prefix_and_err(
    data: SharedBytes,
    arm: &str,
    workers: usize,
) -> (Vec<u8>, Option<Error>) {
    let k = Kernels::detect();
    let mut out = Vec::new();
    let res: Result<(), io::Error> = match arm {
        "BZ_4W" => {
            let mut rdr = BzReader::parallel_workers(Cursor::new(data), workers, 4 * workers, k, true);
            loop {
                match rdr.fill_buf() {
                    Ok([]) => break Ok(()),
                    Ok(x) => {
                        out.extend_from_slice(x);
                        let n = x.len();
                        rdr.consume(n);
                    }
                    Err(e) => break Err(e),
                }
            }
        }
        "REORG_LEAN" | "REORG_HELP" | "REORG_CSCAN" => {
            let rmode = match arm {
                "REORG_LEAN" => ReorgMode::Lean,
                "REORG_HELP" => ReorgMode::CallerHelp,
                "REORG_CSCAN" => ReorgMode::CallerScan,
                _ => unreachable!(),
            };
            decode_reorg(Cursor::new(data), workers, (2 * workers).max(workers + 2), rmode, k, |b| {
                out.extend_from_slice(b)
            })
            .map(|_| ())
        }
        _ => panic!("unsupported err-check arm {arm}"),
    };
    let err = res
        .err()
        .and_then(|e| e.into_inner())
        .and_then(|b| b.downcast::<Error>().ok())
        .map(|b| *b);
    (out, err)
}

fn verify_malformed(base_bz2: &[u8], runs_bz2: &[u8]) {
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    cases.push(("empty", Vec::new()));
    cases.push(("not_bz2", b"hello world not bzip2".to_vec()));
    cases.push(("short_hdr", b"BZh".to_vec()));
    cases.push(("bad_level", b"BZh0abc".to_vec()));

    // Truncations at 10 offsets across the stream
    for &(name, frac_num, frac_den) in &[
        ("trunc_4", 4usize, 0usize),
        ("trunc_10", 10, 0),
        ("trunc_64", 64, 0),
        ("trunc_1024", 1024, 0),
        ("trunc_1_16", 1, 16),
        ("trunc_1_4", 1, 4),
        ("trunc_1_2", 1, 2),
        ("trunc_3_4", 3, 4),
        ("trunc_m5", 5, 999999),
        ("trunc_m1", 1, 999999),
    ] {
        let cut = if frac_den == 0 {
            frac_num.min(base_bz2.len())
        } else if frac_den == 999999 {
            base_bz2.len().saturating_sub(frac_num)
        } else {
            (base_bz2.len() * frac_num) / frac_den
        };
        cases.push((name, base_bz2[..cut].to_vec()));
    }

    // Corrupt block CRC (byte 10 is inside block 0's 32-bit CRC at bytes 10..14)
    if base_bz2.len() > 20 {
        let mut c = base_bz2.to_vec();
        c[10] ^= 0x80;
        cases.push(("bad_blk0_crc", c));
    }
    // Corrupt stream combined CRC (last 4 bytes)
    if base_bz2.len() > 16 {
        let mut c = base_bz2.to_vec();
        let n = c.len();
        c[n - 2] ^= 0x01;
        cases.push(("bad_stream_crc", c));
    }
    // Corrupt mid-stream payload byte
    if base_bz2.len() > 4000 {
        let mut c = base_bz2.to_vec();
        c[3000] ^= 0xff;
        cases.push(("corrupt_payload", c));
    }
    // Trailing garbage after valid stream
    {
        let mut c = base_bz2.to_vec();
        c.extend_from_slice(b"GARBAGE!");
        cases.push(("trailing_garbage", c));
    }
    // Empty valid stream (BZh9 + END_MAGIC + CRC 0) concatenated with valid stream
    {
        let empty_stream: [u8; 14] = [
            b'B', b'Z', b'h', b'9', 0x17, 0x72, 0x45, 0x38, 0x50, 0x90, 0x00, 0x00, 0x00, 0x00,
        ];
        let mut c = empty_stream.to_vec();
        c.extend_from_slice(runs_bz2);
        cases.push(("empty_plus_runs", c));
    }

    let mut total_checks = 0usize;
    for (name, bytes) in &cases {
        let sb = SharedBytes(Arc::new(bytes.clone()));
        let (ref_out, ref_err) = run_with_prefix_and_err(sb.clone(), "BZ_4W", 3);
        for arm in ["REORG_LEAN", "REORG_HELP", "REORG_CSCAN"] {
            for &w in &[1usize, 3usize] {
                let (got_out, got_err) = run_with_prefix_and_err(sb.clone(), arm, w);
                assert_eq!(
                    got_err, ref_err,
                    "Error mismatch on case {name} arm {arm} w={w}: got {got_err:?} vs ref {ref_err:?}"
                );
                assert_eq!(
                    got_out, ref_out,
                    "Pre-error byte prefix mismatch on case {name} arm {arm} w={w}: len {} vs {}",
                    got_out.len(),
                    ref_out.len()
                );
                total_checks += 1;
            }
        }
    }

    // Run-bomb safety check on runs.bz2 (every block has huge expanded rows -> must NOT be runts!)
    let runs_sb = SharedBytes(Arc::new(runs_bz2.to_vec()));
    let (runs_ref_d, _) = run_arm(runs_sb.clone(), "BZ_4W", 2, None).expect("runs ref");
    for arm in ["REORG_LEAN", "REORG_HELP", "REORG_CSCAN"] {
        let (d, m) = run_arm(runs_sb.clone(), arm, 2, None).expect("runs reorg");
        assert_eq!(d.bytes, runs_ref_d.bytes, "runs byte mismatch on {arm}");
        assert_eq!(d.sum, runs_ref_d.sum, "runs sum mismatch on {arm}");
        // In traced build, verify run-bomb blocks were NOT offloaded as ReaderRunts
        #[cfg(reorg_trace)]
        assert_eq!(
            m.runts_offloaded, 0,
            "run-bomb safety violated on {arm}: {} runts offloaded on runs.bz2!",
            m.runts_offloaded
        );
        let _ = m;
        total_checks += 1;
    }

    // Also verify exact ErrorKind::BadBlockCrc on a tiny single-block stream (tests ReaderRunt error path!)
    // Construct minimal valid 1-block stream from runs or slice? Use sequential reference on a tiny valid bz2!
    let tiny_valid: &[u8] = &[
        0x42, 0x5a, 0x68, 0x39, 0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0x2e, 0x29, 0x70, 0x71, 0x00,
        0x00, 0x00, 0x81, 0x80, 0x40, 0x00, 0x00, 0x00, 0x08, 0x00, 0x20, 0x00, 0x21, 0x9a, 0x68,
        0x33, 0x4d, 0x07, 0x33, 0x8b, 0xb9, 0x22, 0x9c, 0x28, 0x48, 0x17, 0x14, 0xb8, 0x38, 0x80,
    ];
    let mut tiny_bad_crc = tiny_valid.to_vec();
    tiny_bad_crc[10] ^= 0x01;
    for (name, bytes) in [("tiny_valid", tiny_valid.to_vec()), ("tiny_bad_crc", tiny_bad_crc)] {
        let sb = SharedBytes(Arc::new(bytes));
        let (ref_out, ref_err) = run_with_prefix_and_err(sb.clone(), "BZ_4W", 2);
        for arm in ["REORG_LEAN", "REORG_HELP", "REORG_CSCAN"] {
            let (got_out, got_err) = run_with_prefix_and_err(sb.clone(), arm, 2);
            assert_eq!(got_err, ref_err, "tiny case {name} arm {arm}");
            assert_eq!(got_out, ref_out, "tiny prefix {name} arm {arm}");
            total_checks += 1;
        }
    }

    let _ = (extract_err, ErrorKind::Empty);
    println!("MALFORMED_OK checks={total_checks}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        args.len() >= 2,
        "usage: driver <verify|malformed|time|trace> ..."
    );
    match args[1].as_str() {
        "verify" => {
            // driver verify <mode> <corpus> <copies> <arm> <workers>
            let mode = &args[2];
            let corpus = &args[3];
            let copies: usize = args[4].parse().unwrap();
            let arm = &args[5];
            let workers: usize = args[6].parse().unwrap();
            configure_mode(mode);
            let data = load_repeated(corpus, copies);
            // Reference sequential decode for exact byte-for-byte check on 1 copy
            let mut ref_raw = Vec::new();
            {
                let one = fs::read(corpus).expect("read one");
                let mut sc = Scanner::new(SliceSource(&one));
                let mut scratch = Scratch::<OpenCells>::default();
                let mut syms = Vec::new();
                let mut out = Vec::new();
                let k = Kernels::detect();
                while let Event::Block { symbols, .. } = sc.next(syms).unwrap() {
                    out.clear();
                    decode_block(&symbols, k, &mut scratch, &mut out).unwrap();
                    ref_raw.extend_from_slice(&out);
                    syms = symbols.syms;
                }
            }
            let (d, m) = run_arm(data, arm, workers, Some(&ref_raw)).expect("verify run");
            assert_eq!(d.bytes, ref_raw.len() * copies, "total bytes mismatch");
            println!(
                "VERIFY_OK mode={mode} arm={arm} w={workers} copies={copies} bytes={} blocks={} sum={} jobs={} runts={} helped={}",
                d.bytes, d.blocks, d.sum, m.jobs_pushed, m.runts_offloaded, m.caller_helped_jobs
            );
        }
        "malformed" => {
            // driver malformed <mode> <base_bz2> <runs_bz2>
            let mode = &args[2];
            let base = fs::read(&args[3]).expect("read base");
            let runs = fs::read(&args[4]).expect("read runs");
            configure_mode(mode);
            verify_malformed(&base, &runs);
        }
        "time" => {
            // driver time <mode> <corpus> <copies> <arm> <workers>
            let mode = &args[2];
            let corpus = &args[3];
            let copies: usize = args[4].parse().unwrap();
            let arm = &args[5];
            let workers: usize = args[6].parse().unwrap();
            configure_mode(mode);
            let data = load_repeated(corpus, copies);
            let (u0, s0, _) = read_proc_ticks_and_rss();
            let t0 = Instant::now();
            let (d, m) = run_arm(data, arm, workers, None).expect("timed run");
            let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let (u1, s1, hwm_kb) = read_proc_ticks_and_rss();
            let [open_blks, tours, visits, _peak, flat_fb] = mibz2::stats();
            println!(
                "TIME mode={mode} arm={arm} w={workers} copies={copies} wall_ms={wall_ms:.3} uticks={} sticks={} hwm_kb={hwm_kb} bytes={} blocks={} sum={} open_blks={open_blks} tours={tours} visits={visits} flat_fb={flat_fb} jobs={} runts={} helped={} wakes={} max_sym_cap={} scan_work_ms={:.3} scan_wait_ms={:.3} work_dec_ms={:.3} work_wait_ms={:.3} caller_wait_ms={:.3} caller_runt_ms={:.3} caller_help_ms={:.3} sc_exec_ms={:.3} sc_delay_ms={:.3} sc_nvcsw={} wk_exec_ms={:.3} wk_delay_ms={:.3} wk_nvcsw={} cl_exec_ms={:.3} cl_delay_ms={:.3} cl_nvcsw={}",
                u1.saturating_sub(u0),
                s1.saturating_sub(s0),
                d.bytes,
                d.blocks,
                d.sum,
                m.jobs_pushed,
                m.runts_offloaded,
                m.caller_helped_jobs,
                m.worker_wakeups,
                m.max_sym_cap,
                m.scan_work_ns as f64 / 1e6,
                m.scan_wait_ns as f64 / 1e6,
                m.work_decode_ns as f64 / 1e6,
                m.work_wait_ns as f64 / 1e6,
                m.caller_wait_ns as f64 / 1e6,
                m.caller_runt_ns as f64 / 1e6,
                m.caller_help_ns as f64 / 1e6,
                m.scanner_exec_ns as f64 / 1e6,
                m.scanner_delay_ns as f64 / 1e6,
                m.scanner_nvcsw,
                m.workers_exec_ns as f64 / 1e6,
                m.workers_delay_ns as f64 / 1e6,
                m.workers_nvcsw,
                m.caller_exec_ns as f64 / 1e6,
                m.caller_delay_ns as f64 / 1e6,
                m.caller_nvcsw,
            );
        }
        other => panic!("unknown command: {other}"),
    }
}
