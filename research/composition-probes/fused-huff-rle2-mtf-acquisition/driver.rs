//! Verification and benchmarking driver for `fused-huff-rle2-mtf-acquisition`.
//!
//! Modes:
//!   driver verify <corpora_dir>
//!   driver stage <s0|f1|f2a|f2b10|f2b11> <file> <iters>
//!   driver seq   <s0|f1|f2a|f2b10|f2b11|f3> <file> <iters>
//!   driver bz    <s0|f1|f2b10> <workers> <file> <iters>
//!   driver pool  <s0|f1|f2b10|f2b11|f3> <workers> <win_mult> <file> <iters>

use mibz2::fused_system::{
    decode_bz_fused_scanner, decode_pooled_fused, decode_seq_f1, decode_seq_f2a, decode_seq_f2b,
    decode_seq_f3_clean, decode_seq_s0, stage_f1, stage_f2a, stage_f2b, stage_s0, DecodeStats,
    PoolEntropyKind,
};
use mibz2::{BzReader, ErrorKind};
use std::io::Read;
use std::path::Path;
use std::time::Instant;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

fn proc_cpu_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let rc = unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
        if rc == 0 {
            return (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64);
        }
    }
    0
}

fn proc_self_cpu_and_rss() -> (f64, f64, usize) {
    // Read VmHWM in KiB from /proc/self/status, precise process CPU from CLOCK_PROCESS_CPUTIME_ID,
    // and coarse sys ticks from /proc/self/stat.
    let mut vmhwm_kib = 0usize;
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    vmhwm_kib = tok.parse().unwrap_or(0);
                }
            }
        }
    }
    let cpu_s = proc_cpu_ns() as f64 * 1e-9;
    let mut stime_s = 0.0f64;
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(rparen) = stat.rfind(')') {
            let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
            if fields.len() > 13 {
                let st: u64 = fields[12].parse().unwrap_or(0);
                stime_s = st as f64 / 100.0;
            }
        }
    }
    (cpu_s, stime_s, vmhwm_kib)
}

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    n: u32,
}
impl BitWriter {
    fn put(&mut self, v: u64, bits: u32) {
        if bits == 0 {
            return;
        }
        let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
        self.buf = (self.buf << bits) | (v & mask);
        self.n += bits;
        while self.n >= 8 {
            self.n -= 8;
            self.out.push((self.buf >> self.n) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.buf << (8 - self.n)) as u8);
        }
        self.out
    }
}

/// Build a valid single-block bzip2 stream with exact explicit MTF/RLE2 symbols
/// (using 2 identical fixed-length Huffman tables, e.g. 9-bit codes for alpha=258 or 3-bit for alpha=5),
/// allowing exact synthetic boundary tests (chunk-boundary runs, sym==256 at chunk edge, 22-digit RunTooLong,
/// compound RunTooLong+Truncated, BlockTooLong, etc.)!
fn build_synthetic_stream(
    level: u8,
    orig_ptr: u32,
    block_crc: u32,
    use_all_256: bool,
    syms: &[u16],
    truncate_bits: Option<usize>,
    bad_stream_crc: bool,
    extra_selectors_cut: bool,
) -> Vec<u8> {
    let mut w = BitWriter::default();
    for &b in b"BZh" {
        w.put(b as u64, 8);
    }
    w.put((b'0' + level) as u64, 8);
    // Block magic
    w.put(0x3141_5926_5359, 48);
    w.put(block_crc as u64, 32);
    w.put(0, 1); // not randomised
    w.put(orig_ptr as u64, 24);
    let (n_in_use, code_len) = if use_all_256 {
        // All 256 bytes in use -> alpha = 258, eob = 257, sym 256 is valid literal!
        w.put(0xffff, 16);
        for _ in 0..16 {
            w.put(0xffff, 16);
        }
        (256usize, 9u32)
    } else {
        // 4 bytes in use (0,1,2,3) -> alpha = 6, eob = 5
        w.put(0x8000, 16);
        w.put(0xf000, 16);
        (4usize, 3u32)
    };
    let alpha = n_in_use + 2;
    let eob = (alpha - 1) as u16;
    let n_groups = 2usize;
    w.put(n_groups as u64, 3);
    let mut total_syms = syms.len() + 1; // + EOB
    let mut n_sel = total_syms.div_ceil(50).max(1);
    if extra_selectors_cut && n_sel > 1 {
        n_sel -= 1;
    }
    let _ = &mut total_syms;
    w.put(n_sel as u64, 15);
    // All selectors = 0 (MTF index 0 => single '0' bit each)
    for _ in 0..n_sel {
        w.put(0, 1);
    }
    // 2 tables of uniform code_len (all symbols <= code_len, valid canonical prefix code:
    // for alpha=6, code_len=3 gives 6/8; for alpha=258, code_len=9 gives 258/512!)
    for _ in 0..n_groups {
        w.put(code_len as u64, 5);
        for _ in 0..alpha {
            w.put(0, 1);
        }
    }
    // Emit symbols (canonical codes = 0..alpha with width code_len!)
    for &s in syms {
        w.put(s as u64, code_len);
    }
    w.put(eob as u64, code_len);
    // Stream end magic + combined CRC
    w.put(0x1772_4538_5090, 48);
    let scrc = if bad_stream_crc { block_crc ^ 1 } else { block_crc };
    w.put(scrc as u64, 32);
    let mut out = w.finish();
    if let Some(tb) = truncate_bits {
        let keep_bytes = tb / 8;
        if keep_bytes < out.len() {
            out.truncate(keep_bytes);
        }
    }
    out
}

fn verify_all(corpora_dir: &str) {
    println!("=== 1. Real Corpora Byte-Exactness (S0 vs F1, F2a, F2b10, F2b11, F3, Pooled, BzFused) ===");
    for name in ["wikidata.bz2", "text.bz2", "runs.bz2", "random.bz2", "records.bz2"] {
        let path = Path::new(corpora_dir).join(name);
        let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));

        let mut ref_bytes = Vec::new();
        let s0 = decode_seq_s0(&data, |b| ref_bytes.extend_from_slice(b)).unwrap();

        let mut b_f1 = Vec::new();
        let f1 = decode_seq_f1(&data, |b| b_f1.extend_from_slice(b)).unwrap();
        assert_eq!(ref_bytes, b_f1, "{name}: F1 byte mismatch!");

        let mut b_f2a = Vec::new();
        let f2a = decode_seq_f2a(&data, |b| b_f2a.extend_from_slice(b)).unwrap();
        assert_eq!(ref_bytes, b_f2a, "{name}: F2a byte mismatch!");

        let mut b_f2b10 = Vec::new();
        let f2b10 = decode_seq_f2b::<10>(&data, |b| b_f2b10.extend_from_slice(b)).unwrap();
        assert_eq!(ref_bytes, b_f2b10, "{name}: F2b10 byte mismatch!");

        let mut b_f2b11 = Vec::new();
        let f2b11 = decode_seq_f2b::<11>(&data, |b| b_f2b11.extend_from_slice(b)).unwrap();
        assert_eq!(ref_bytes, b_f2b11, "{name}: F2b11 byte mismatch!");

        let mut b_f3 = Vec::new();
        let f3 = decode_seq_f3_clean(&data, |b| b_f3.extend_from_slice(b)).unwrap();
        assert_eq!(ref_bytes, b_f3, "{name}: F3 byte mismatch!");

        // Parallel pool checks (2 workers)
        for (label, kind) in [
            ("pool_s0", PoolEntropyKind::S0),
            ("pool_f1", PoolEntropyKind::F1),
            ("pool_f2b10", PoolEntropyKind::F2b10),
            ("pool_f2b11", PoolEntropyKind::F2b11),
            ("pool_f3", PoolEntropyKind::F3),
        ] {
            let mut bp = Vec::new();
            let _ = decode_pooled_fused(&data, 2, 2, kind, |b| bp.extend_from_slice(b)).unwrap();
            assert_eq!(ref_bytes, bp, "{name}: {label} byte mismatch!");
        }

        // BzReader Fused-Scanner checks (2 workers)
        for (label, use_f2b) in [("bz_f1", false), ("bz_f2b10", true)] {
            let mut bb = Vec::new();
            let _ = decode_bz_fused_scanner(&data, 2, use_f2b, |b| bb.extend_from_slice(b)).unwrap();
            assert_eq!(ref_bytes, bb, "{name}: {label} byte mismatch!");
        }

        println!(
            "  PASS {name:14} blocks={:3} bytes={:9} fold={:016x} | F1_steps={:8} F2a_steps={:8} F2b10_steps={:8} F2b11_steps={:8} | F3_fold={}/{} (fb={})",
            s0.blocks,
            s0.out_bytes,
            s0.fold_hash,
            f1.lut_steps,
            f2a.lut_steps,
            f2b10.lut_steps,
            f2b11.lut_steps,
            f3.open_folded_blocks,
            f3.blocks,
            f3.open_fallback_blocks
        );
    }

    println!("=== 2. Synthetic Edge-Case Parity (chunk-boundary runs, sym==256 at edges, opening runs) ===");
    let mut edge_cases: Vec<(&str, Vec<u8>)> = Vec::new();
    // Case A: Opening run spanning >1000-sym chunk? Max valid run is 21 digits; place 20 run digits at start + literal + 1005 syms with sym==256 at idx 0, 63, 64, 999, 1000, 1023, 1024
    {
        let mut syms = vec![0u16; 12]; // opening run of 12 RUNAs (4095 bytes!)
        syms.push(256); // sym==256 right after opening run
        while syms.len() < 998 {
            syms.push(2 + (syms.len() % 20) as u16);
        }
        // Split a 5-digit run right across the 1000-symbol chunk boundary!
        syms.push(1); // 998: RUNB
        syms.push(0); // 999: RUNA
        syms.push(1); // 1000: RUNB
        syms.push(0); // 1001: RUNA
        syms.push(1); // 1002: RUNB
        syms.push(256); // 1003: sym==256 right after cross-chunk run!
        while syms.len() < 1023 {
            syms.push(3);
        }
        syms.push(256); // 1023
        syms.push(256); // 1024
        syms.push(0); // trailing RUNA before EOB
        syms.push(1); // trailing RUNB before EOB
        // Note: CRC won't match random synthetic bytes; compute exact CRC via S0's BlockCrc error!
        let tmp = build_synthetic_stream(9, 0, 0, true, &syms, None, false, false);
        let crc = match decode_seq_s0(&tmp, |_| {}) {
            Err(e) => match e.kind {
                ErrorKind::BlockCrc { computed, .. } => computed,
                other => panic!("unexpected synthetic error: {other:?}"),
            },
            Ok(_) => 0,
        };
        edge_cases.push(("chunk_boundary_run_and_sym256", build_synthetic_stream(9, 0, crc, true, &syms, None, false, false)));
    }
    // Case B: Pure 1-byte repeated block (0 literals, only 10 RUNA/RUNB digits -> EOB, n=1177, 1177%5=2)
    {
        let syms = vec![0, 1, 0, 1, 1, 0, 0, 1, 0, 0];
        let tmp = build_synthetic_stream(1, 0, 0, false, &syms, None, false, false);
        let crc = match decode_seq_s0(&tmp, |_| {}) {
            Err(e) => match e.kind {
                ErrorKind::BlockCrc { computed, .. } => computed,
                other => panic!("unexpected synthetic error: {other:?}"),
            },
            Ok(_) => 0,
        };
        edge_cases.push(("zero_literal_opening_run_only", build_synthetic_stream(1, 0, crc, false, &syms, None, false, false)));
    }
    // Case C: Single literal, 1-byte block
    {
        let syms = vec![2u16];
        let tmp = build_synthetic_stream(1, 0, 0, false, &syms, None, false, false);
        let crc = match decode_seq_s0(&tmp, |_| {}) {
            Err(e) => match e.kind {
                ErrorKind::BlockCrc { computed, .. } => computed,
                other => panic!("unexpected synthetic error: {other:?}"),
            },
            Ok(_) => 0,
        };
        edge_cases.push(("single_byte_block", build_synthetic_stream(1, 0, crc, false, &syms, None, false, false)));
    }
    for (name, data) in &edge_cases {
        let mut r0 = Vec::new();
        decode_seq_s0(data, |b| r0.extend_from_slice(b)).unwrap();
        let mut r1 = Vec::new();
        decode_seq_f1(data, |b| r1.extend_from_slice(b)).unwrap();
        let mut r2a = Vec::new();
        decode_seq_f2a(data, |b| r2a.extend_from_slice(b)).unwrap();
        let mut r2b10 = Vec::new();
        decode_seq_f2b::<10>(data, |b| r2b10.extend_from_slice(b)).unwrap();
        let mut r2b11 = Vec::new();
        decode_seq_f2b::<11>(data, |b| r2b11.extend_from_slice(b)).unwrap();
        let mut r3 = Vec::new();
        decode_seq_f3_clean(data, |b| r3.extend_from_slice(b)).unwrap();
        assert_eq!(r0, r1, "edge {name}: F1");
        assert_eq!(r0, r2a, "edge {name}: F2a");
        assert_eq!(r0, r2b10, "edge {name}: F2b10");
        assert_eq!(r0, r2b11, "edge {name}: F2b11");
        assert_eq!(r0, r3, "edge {name}: F3");
        println!("  PASS edge {name} ({} B)", r0.len());
    }

    println!("=== 3. Malformed-Input ErrorKind Parity Suite (S0 vs F1, F2a, F2b10, F2b11, F3, Pooled) ===");
    let valid_text = std::fs::read(Path::new(corpora_dir).join("runs.bz2")).unwrap();
    let mut bad_cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("not_bz2_short", b"BZ".to_vec()),
        ("not_bz2_magic", b"BZh0hello".to_vec()),
        ("bad_block_magic", {
            let mut v = valid_text.clone();
            v[5] ^= 0xff;
            v
        }),
        ("randomised_bit", {
            let mut v = valid_text.clone();
            v[14] |= 0x80; // bit after 32-bit header + 48-bit magic + 32-bit crc = bit 112 = byte 14 bit 7
            v
        }),
        ("truncated_mid_header", valid_text[..12].to_vec()),
        ("truncated_mid_payload", valid_text[..valid_text.len() / 2].to_vec()),
        ("corrupt_block_crc", {
            let mut v = valid_text.clone();
            v[11] ^= 0x01;
            v
        }),
        ("corrupt_stream_crc", {
            let mut v = valid_text.clone();
            let n = v.len();
            v[n - 2] ^= 0x01;
            v
        }),
        ("empty_block_bad_orig_ptr", build_synthetic_stream(1, 0, 0, false, &[], None, false, false)),
        ("run_too_long_intra", build_synthetic_stream(9, 0, 0, false, &vec![0u16; 22], None, false, false)),
        ("run_too_long_cross_chunk", {
            let mut s = vec![2u16; 995];
            s.extend(std::iter::repeat(0u16).take(22));
            s.push(2);
            build_synthetic_stream(9, 0, 0, false, &s, None, false, false)
        }),
        ("block_too_long", {
            // level 1 => max_len = 100_000; 17 RUNBs = 2*(2^17 - 1) = 262,142 > 100,000!
            build_synthetic_stream(1, 0, 0, false, &vec![1u16; 17], None, false, false)
        }),
        ("selector_overrun", build_synthetic_stream(1, 0, 0, false, &vec![2u16; 120], None, false, true)),
        ("compound_run_too_long_then_truncated", {
            // 22 RUNAs followed by 200 literals, truncated before EOB -> S0 returns Truncated (Huffman precedes MTF)!
            let mut s = vec![0u16; 22];
            s.extend(std::iter::repeat(2u16).take(200));
            build_synthetic_stream(9, 0, 0, false, &s, Some(40), false, false)
        }),
        ("compound_block_too_long_then_selector_overrun", {
            let mut s = vec![1u16; 17];
            s.extend(std::iter::repeat(2u16).take(120));
            build_synthetic_stream(1, 0, 0, false, &s, None, false, true)
        }),
    ];
    let _ = &mut bad_cases;
    for (name, data) in &bad_cases {
        let e0 = decode_seq_s0(data, |_| {}).unwrap_err().kind.clone();
        let e1 = decode_seq_f1(data, |_| {}).unwrap_err().kind.clone();
        let e2a = decode_seq_f2a(data, |_| {}).unwrap_err().kind.clone();
        let e2b10 = decode_seq_f2b::<10>(data, |_| {}).unwrap_err().kind.clone();
        let e2b11 = decode_seq_f2b::<11>(data, |_| {}).unwrap_err().kind.clone();
        let e3 = decode_seq_f3_clean(data, |_| {}).unwrap_err().kind.clone();
        let ep = decode_pooled_fused(data, 2, 2, PoolEntropyKind::F1, |_| {})
            .unwrap_err()
            .kind
            .clone();
        assert_eq!(e0, e1, "malformed {name}: F1 got {e1:?} vs S0 {e0:?}");
        assert_eq!(e0, e2a, "malformed {name}: F2a got {e2a:?} vs S0 {e0:?}");
        assert_eq!(e0, e2b10, "malformed {name}: F2b10 got {e2b10:?} vs S0 {e0:?}");
        assert_eq!(e0, e2b11, "malformed {name}: F2b11 got {e2b11:?} vs S0 {e0:?}");
        assert_eq!(e0, e3, "malformed {name}: F3 got {e3:?} vs S0 {e0:?}");
        assert_eq!(e0, ep, "malformed {name}: Pool_F1 got {ep:?} vs S0 {e0:?}");
        println!("  PASS malformed {name:46} -> {e0:?}");
    }
    println!("ALL VERIFICATION CHECKS PASSED!");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: driver verify <dir> | stage <arm> <file> <iters> | seq <arm> <file> <iters> | bz <arm> <w> <file> <iters> | pool <arm> <w> <win> <file> <iters>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => verify_all(&args[2]),
        "stage" => {
            let arm = &args[2];
            let data = std::fs::read(&args[3]).unwrap();
            let iters: usize = args[4].parse().unwrap();
            let (u0, s0, _) = proc_self_cpu_and_rss();
            let t0 = Instant::now();
            let mut last = DecodeStats::default();
            for _ in 0..iters {
                last = match arm.as_str() {
                    "s0" => stage_s0(&data).unwrap(),
                    "f1" => stage_f1(&data).unwrap(),
                    "f2a" => stage_f2a(&data).unwrap(),
                    "f2b10" => stage_f2b::<10>(&data).unwrap(),
                    "f2b11" => stage_f2b::<11>(&data).unwrap(),
                    _ => panic!("unknown stage arm {arm}"),
                };
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3 / iters as f64;
            let (u1, s1, rss) = proc_self_cpu_and_rss();
            let cpu_ms = (u1 - u0) * 1e3 / iters as f64;
            let sys_ms = (s1 - s0) * 1e3 / iters as f64;
            println!(
                "mode=stage arm={arm} wall_ms={wall_ms:.3} cpu_ms={cpu_ms:.3} sys_ms={sys_ms:.3} rss_kib={rss} blocks={} syms={} steps={} handover_b={} fold={:016x}",
                last.blocks, last.syms_total, last.lut_steps, last.handover_bytes, last.fold_hash
            );
        }
        "seq" => {
            let arm = &args[2];
            let data = std::fs::read(&args[3]).unwrap();
            let iters: usize = args[4].parse().unwrap();
            let (u0, s0, _) = proc_self_cpu_and_rss();
            let t0 = Instant::now();
            let mut last = DecodeStats::default();
            for _ in 0..iters {
                last = match arm.as_str() {
                    "s0" => decode_seq_s0(&data, |_| {}).unwrap(),
                    "f1" => decode_seq_f1(&data, |_| {}).unwrap(),
                    "f2a" => decode_seq_f2a(&data, |_| {}).unwrap(),
                    "f2b10" => decode_seq_f2b::<10>(&data, |_| {}).unwrap(),
                    "f2b11" => decode_seq_f2b::<11>(&data, |_| {}).unwrap(),
                    "f3" => decode_seq_f3_clean(&data, |_| {}).unwrap(),
                    _ => panic!("unknown seq arm {arm}"),
                };
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3 / iters as f64;
            let (u1, s1, rss) = proc_self_cpu_and_rss();
            let cpu_ms = (u1 - u0) * 1e3 / iters as f64;
            let sys_ms = (s1 - s0) * 1e3 / iters as f64;
            println!(
                "mode=seq arm={arm} wall_ms={wall_ms:.3} cpu_ms={cpu_ms:.3} sys_ms={sys_ms:.3} rss_kib={rss} blocks={} out_b={} folded={} fb={} steps={} fold={:016x}",
                last.blocks, last.out_bytes, last.open_folded_blocks, last.open_fallback_blocks, last.lut_steps, last.fold_hash
            );
        }
        "bz" => {
            let arm = &args[2];
            let workers: usize = args[3].parse().unwrap();
            let data: &'static [u8] = Box::leak(std::fs::read(&args[4]).unwrap().into_boxed_slice());
            let iters: usize = args[5].parse().unwrap();
            let (u0, s0, _) = proc_self_cpu_and_rss();
            let t0 = Instant::now();
            let mut last = DecodeStats::default();
            let mut scan_ms_sum = 0.0f64;
            let mut work_ms_sum = 0.0f64;
            for _ in 0..iters {
                match arm.as_str() {
                    "s0" => {
                        let mut r = BzReader::parallel(std::io::Cursor::new(data), workers);
                        let mut buf = vec![0u8; 256 * 1024];
                        let mut out_b = 0usize;
                        loop {
                            let n = r.read(&mut buf).unwrap();
                            if n == 0 {
                                break;
                            }
                            out_b += n;
                        }
                        last.out_bytes = out_b;
                    }
                    "f1" => {
                        let (st, sns, wns) = decode_bz_fused_scanner(&data, workers, false, |_| {}).unwrap();
                        last = st;
                        scan_ms_sum += sns as f64 / 1e6;
                        work_ms_sum += wns as f64 / 1e6;
                    }
                    "f2b10" => {
                        let (st, sns, wns) = decode_bz_fused_scanner(&data, workers, true, |_| {}).unwrap();
                        last = st;
                        scan_ms_sum += sns as f64 / 1e6;
                        work_ms_sum += wns as f64 / 1e6;
                    }
                    _ => panic!("unknown bz arm {arm}"),
                }
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3 / iters as f64;
            let (u1, s1, rss) = proc_self_cpu_and_rss();
            let cpu_ms = (u1 - u0) * 1e3 / iters as f64;
            let sys_ms = (s1 - s0) * 1e3 / iters as f64;
            println!(
                "mode=bz arm={arm} w={workers} wall_ms={wall_ms:.3} cpu_ms={cpu_ms:.3} sys_ms={sys_ms:.3} scan_ms={:.3} work_ms={:.3} rss_kib={rss} out_b={} handover_b={} fold={:016x}",
                scan_ms_sum / iters as f64,
                work_ms_sum / iters as f64,
                last.out_bytes,
                last.handover_bytes,
                last.fold_hash
            );
        }
        "pool" => {
            let arm = &args[2];
            let workers: usize = args[3].parse().unwrap();
            let win_mult: usize = args[4].parse().unwrap();
            let data = std::fs::read(&args[5]).unwrap();
            let iters: usize = args[6].parse().unwrap();
            let kind = match arm.as_str() {
                "s0" => PoolEntropyKind::S0,
                "f1" => PoolEntropyKind::F1,
                "f2b10" => PoolEntropyKind::F2b10,
                "f2b11" => PoolEntropyKind::F2b11,
                "f3" => PoolEntropyKind::F3,
                _ => panic!("unknown pool arm {arm}"),
            };
            let (u0, s0, _) = proc_self_cpu_and_rss();
            let t0 = Instant::now();
            let mut last = DecodeStats::default();
            for _ in 0..iters {
                last = decode_pooled_fused(&data, workers, win_mult, kind, |_| {}).unwrap();
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3 / iters as f64;
            let (u1, s1, rss) = proc_self_cpu_and_rss();
            let cpu_ms = (u1 - u0) * 1e3 / iters as f64;
            let sys_ms = (s1 - s0) * 1e3 / iters as f64;
            println!(
                "mode=pool arm={arm} w={workers} win={win_mult} wall_ms={wall_ms:.3} cpu_ms={cpu_ms:.3} sys_ms={sys_ms:.3} rss_kib={rss} blocks={} out_b={} fallback={} fold={:016x}",
                last.blocks, last.out_bytes, last.pool_fallback, last.fold_hash
            );
        }
        other => panic!("unknown mode {other}"),
    }
}
