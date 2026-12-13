//! Driver binary for `elastic-simd-boundary-stealing`:
//! - `verify <wikidata.bz2> <wikidata_x4.bz2>`: 100% parity checks (H1 discovery, H2 SymU8, H3 end-to-end + malformed)
//! - `bench-h1 <wikidata_x4.bz2>`: 11 paired rounds comparing D0..D4 (1T & 2T) + random 16 MiB + header pre-filter
//! - `bench-h2 <wikidata_x4.bz2>`: 9 paired rounds comparing shipped Vec<u16> vs SymU8 scan + runs::front
//! - `bench-h3 <arch> <workers> <file>`: single-process measurement of wall/CPU/RSS/minflt/EwsStats
//! - `trace-blocks <wikidata_x4.bz2> <out.tsv>`: per-block exact scan/front/invert timings for H4 i9 replay

use std::io::{Cursor, Read};
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use mibz2::discovery::{
    find_d0_pooled, find_d1_safe32, find_d2_safe_pair, find_d3_avx2_shift2, find_d4_avx2_shift3,
    find_d4_parallel, header_level, header_plausible, read48,
};
use mibz2::ews::{decode_ews_slice, decode_ews_stream, EwsConfig, EwsStats};
use mibz2::pooled::decode_pooled_with;
use mibz2::runs::{front as runs_front_u16, Runs};
use mibz2::sym_u8::{decode_owned_u8, front_u8_avx2, read_item_u8_with_scratch, ItemU8};
use mibz2::{bwt, decode_block, decode_parallel, BzReader, Kernels, Scratch};

fn fold_bytes(mut acc: u64, b: &[u8]) -> u64 {
    let mut chunks = b.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes(c.try_into().unwrap());
        acc = acc.rotate_left(5) ^ w;
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut w = [0u8; 8];
        w[..rem.len()].copy_from_slice(rem);
        acc = acc.rotate_left(5) ^ u64::from_le_bytes(w);
    }
    acc
}

fn read_proc_rusage() -> (f64, f64, u64, u64) {
    // Parse /proc/self/stat (utime, stime, minflt) and /proc/self/status (VmHWM)
    let mut vm_hwm = 0u64;
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                vm_hwm = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            }
        }
    }
    let (mut utime, mut stime, mut minflt) = (0u64, 0u64, 0u64);
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(rparen) = stat.rfind(')') {
            let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
            if fields.len() > 12 {
                minflt = fields[7].parse().unwrap_or(0);
                utime = fields[11].parse().unwrap_or(0);
                stime = fields[12].parse().unwrap_or(0);
            }
        }
    }
    // Linux USER_HZ is 100 Hz (10 ms/tick)
    (utime as f64 * 10.0, stime as f64 * 10.0, minflt, vm_hwm)
}

fn read_self_schedstat_ns() -> u64 {
    // Process-wide CPU ns via /proc/self/task/*/schedstat sum for exact sub-ms CPU
    let mut total = 0u64;
    if let Ok(dir) = std::fs::read_dir("/proc/self/task") {
        for e in dir.flatten() {
            if let Ok(s) = std::fs::read_to_string(e.path().join("schedstat")) {
                if let Some(r) = s.split_whitespace().next().and_then(|x| x.parse::<u64>().ok()) {
                    total += r;
                }
            }
        }
    }
    total
}

fn getrusage_ms() -> (f64, f64, u64) {
    // Use libc-free /proc/self/stat for minflt + clock_gettime(CLOCK_PROCESS_CPUTIME_ID) via syscall-free std?
    // Even better: parse /proc/self/stat ticks AND use getrusage via extern "C" (standard POSIX libc).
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
        ru_maxrss: i64,
        ru_ixrss: i64,
        ru_idrss: i64,
        ru_isrss: i64,
        ru_minflt: i64,
        ru_majflt: i64,
        ru_nswap: i64,
        ru_inblock: i64,
        ru_oublock: i64,
        ru_msgsnd: i64,
        ru_msgrcv: i64,
        ru_nsignals: i64,
        ru_nvcsw: i64,
        ru_nivcsw: i64,
    }
    extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    }
    let mut ru = Rusage::default();
    let rc = unsafe { getrusage(0, &mut ru) };
    assert_eq!(rc, 0);
    let u = ru.ru_utime.tv_sec as f64 * 1000.0 + ru.ru_utime.tv_usec as f64 / 1000.0;
    let s = ru.ru_stime.tv_sec as f64 * 1000.0 + ru.ru_stime.tv_usec as f64 / 1000.0;
    (u, s, ru.ru_minflt.max(0) as u64)
}

fn enable_ft_if_compiled() {
    #[cfg(ft_mode)]
    {
        mibz2::tour_configure(true, true);
    }
}

struct ArcSlice(std::sync::Arc<Vec<u8>>);
impl AsRef<[u8]> for ArcSlice {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

fn run_bz(data: std::sync::Arc<Vec<u8>>, workers: usize, slots: usize) -> Result<(usize, u64), mibz2::Error> {
    let mut r = BzReader::parallel_workers(Cursor::new(ArcSlice(data)), workers, slots, Kernels::detect(), true);
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0usize;
    let mut fold = 0u64;
    loop {
        let n = r.read(&mut buf).map_err(|e| {
            mibz2::Error::new(mibz2::ErrorKind::Io(e.kind(), e.to_string()))
        })?;
        if n == 0 {
            break;
        }
        total += n;
        fold = fold_bytes(fold, &buf[..n]);
    }
    Ok((total, fold))
}

fn build_synthetic_alpha258_bz2() -> (Vec<u8>, Vec<u8>) {
    // Construct a deterministic byte stream containing ALL 256 byte values with heavy repeats
    // so bzip2 produces an `alpha == 258` block containing symbol `256` (MTF index 255).
    let mut raw = Vec::with_capacity(260_000);
    let mut x = 0x1234_5678_9ABC_DEF0u64;
    for b in 0..=255u8 {
        raw.push(b);
    }
    for i in 0..250_000usize {
        if i % 97 == 0 {
            // Pull the oldest byte (frequently hitting deep MTF index 255 -> symbol 256!)
            raw.push((i / 97) as u8);
        } else if i % 7 == 0 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            raw.push((x & 0xFF) as u8);
        } else {
            raw.push(b'A' + (i % 4) as u8);
        }
    }
    let mut child = std::process::Command::new("python3")
        .args(["-c", "import bz2,sys; sys.stdout.buffer.write(bz2.compress(sys.stdin.buffer.read(), compresslevel=9))"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("python3 bz2");
    {
        use std::io::Write;
        child.stdin.take().unwrap().write_all(&raw).unwrap();
    }
    let comp = child.wait_with_output().unwrap().stdout;
    (raw, comp)
}

fn build_mixed_level_bz2() -> (Vec<u8>, Vec<u8>) {
    let part1: Vec<u8> = (0..180_000u32)
        .flat_map(|i| format!("lvl1-{:05}\n", i % 1021).into_bytes())
        .collect();
    let part2: Vec<u8> = (0..180_000u32)
        .flat_map(|i| format!("lvl9-{:05}\n", i % 2053).into_bytes())
        .collect();
    let compress = |data: &[u8], lvl: u8| -> Vec<u8> {
        let mut child = std::process::Command::new("python3")
            .args([
                "-c",
                &format!(
                    "import bz2,sys; sys.stdout.buffer.write(bz2.compress(sys.stdin.buffer.read(), compresslevel={lvl}))"
                ),
            ])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(data).unwrap();
        }
        child.wait_with_output().unwrap().stdout
    };
    let mut raw = part1.clone();
    raw.extend_from_slice(&part2);
    let mut comp = compress(&part1, 1);
    comp.extend_from_slice(&compress(&part2, 9));
    (raw, comp)
}

fn cmd_verify(wiki1_path: &str, wiki4_path: &str) {
    enable_ft_if_compiled();
    println!("=== VERIFY: H1 Discovery Completeness & Exactness ===");
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    let mut checked_cases = 0usize;
    for len in [0usize, 5, 6, 7, 31, 32, 33, 63, 64, 65, 255, 256, 257, 4096] {
        for shift in 0..8u64 {
            let mut data: Vec<u8> = (0..len)
                .map(|_| {
                    rng ^= rng << 13;
                    rng ^= rng >> 7;
                    rng ^= rng << 17;
                    rng as u8
                })
                .collect();
            let mut at = shift;
            while at + 48 <= (data.len() as u64) * 8 {
                let m = match (at / 59) % 4 {
                    0 => BLOCK_MAGIC,
                    1 => END_MAGIC,
                    2 => BLOCK_MAGIC ^ 1, // 47-bit near-miss!
                    _ => BLOCK_MAGIC,
                };
                for j in 0..48 {
                    let b = at + j;
                    let v = (m >> (47 - j)) & 1;
                    let byte = &mut data[(b / 8) as usize];
                    let mask = 0x80u8 >> (b % 8);
                    *byte = if v == 1 { *byte | mask } else { *byte & !mask };
                }
                at += 59 + shift;
            }
            let want: Vec<u64> = (0..(data.len() as u64 * 8).saturating_sub(47))
                .filter(|&b| read48(&data, b) == Some(BLOCK_MAGIC))
                .collect();
            let (mut d0, mut d1, mut d2, mut d3, mut d4) = (
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            );
            find_d0_pooled(&data, &mut d0);
            find_d1_safe32(&data, &mut d1);
            find_d2_safe_pair(&data, &mut d2);
            find_d3_avx2_shift2(&data, &mut d3);
            find_d4_avx2_shift3(&data, &mut d4);
            let d4p = find_d4_parallel(&data, 2);
            assert_eq!(d0, want, "D0 mismatch len={len} shift={shift}");
            assert_eq!(d1, want, "D1 mismatch len={len} shift={shift}");
            assert_eq!(d2, want, "D2 mismatch len={len} shift={shift}");
            assert_eq!(d3, want, "D3 mismatch len={len} shift={shift}");
            assert_eq!(d4, want, "D4 mismatch len={len} shift={shift}");
            assert_eq!(d4p, want, "D4 parallel mismatch len={len} shift={shift}");
            checked_cases += 1;
        }
    }
    println!("  PASS: {checked_cases} randomized shifted/near-miss buffers exact across D0..D4 + D4_par");

    let w1 = std::fs::read(wiki1_path).expect("read wikidata.bz2");
    let w4 = std::fs::read(wiki4_path).expect("read wikidata_x4.bz2");
    let (mut wd0, mut wd1, mut wd2, mut wd3, mut wd4) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    find_d0_pooled(&w4, &mut wd0);
    find_d1_safe32(&w4, &mut wd1);
    find_d2_safe_pair(&w4, &mut wd2);
    find_d3_avx2_shift2(&w4, &mut wd3);
    find_d4_avx2_shift3(&w4, &mut wd4);
    let wd4p = find_d4_parallel(&w4, 2);
    assert_eq!(wd0, wd1);
    assert_eq!(wd0, wd2);
    assert_eq!(wd0, wd3);
    assert_eq!(wd0, wd4);
    assert_eq!(wd0, wd4p);
    println!("  PASS: wikidata_x4.bz2 exact candidate count = {} across all 6 discovery paths", wd0.len());

    println!("=== VERIFY: H2 SymU8 Exactness (Wikidata 431 blocks + synthetic alpha==258) ===");
    let k = Kernels::detect();
    let mut sc16 = ScanScratch::default();
    let mut sc8 = ScanScratch::default();
    let mut scratch16 = Scratch::<bwt::OpenCells>::default();
    let mut scratch8 = Scratch::<bwt::OpenCells>::default();
    let mut u16_tmp = Vec::new();
    let mut syms16 = Vec::new();
    let mut syms8 = Vec::new();
    let mut p256 = Vec::new();
    let mut w1_blocks = 0usize;
    let mut w1_p256_total = 0usize;
    let mut w1_syms_total = 0usize;
    {
        let mut bit = 0u64;
        while (bit / 8) as usize != w1.len() {
            let at = (bit / 8) as usize;
            let lvl = (w1[at + 3] - b'0') as u32;
            bit += 32;
            loop {
                let mut br16 = Bits::at(&w1, bit);
                let it16 = read_item_with_scratch(&mut br16, lvl, std::mem::take(&mut syms16), &mut sc16).unwrap();
                let end16 = br16.bit_pos();

                let mut br8 = Bits::at(&w1, bit);
                let it8 = read_item_u8_with_scratch(&mut br8, lvl, std::mem::take(&mut syms8), std::mem::take(&mut p256), &mut sc8).unwrap();
                let end8 = br8.bit_pos();
                assert_eq!(end16, end8, "bit_pos mismatch at bit {bit}");

                match (it16, it8) {
                    (Item::End(c1), ItemU8::End(c2)) => {
                        assert_eq!(c1, c2);
                        bit = end16.div_ceil(8) * 8;
                        break;
                    }
                    (Item::Block(b16), ItemU8::Block(b8)) => {
                        w1_blocks += 1;
                        w1_p256_total += b8.patches_256.len();
                        w1_syms_total += b8.syms.len();
                        let mut out16 = Vec::new();
                        decode_block(&b16, k, &mut scratch16, &mut out16).unwrap();
                        let (out8, ret8, retp) = decode_owned_u8(b8, k, &mut scratch8, &mut u16_tmp, None).unwrap();
                        assert_eq!(out16, out8, "SymU8 decoded bytes mismatch on block {w1_blocks}");
                        syms16 = b16.syms;
                        syms8 = ret8;
                        p256 = retp;
                        bit = end16;
                    }
                    _ => panic!("item mismatch"),
                }
            }
        }
    }
    println!(
        "  PASS: {w1_blocks}/431 wikidata blocks byte-exact; total syms={w1_syms_total}, patches_256={w1_p256_total}"
    );

    let (a258_raw, a258_comp) = build_synthetic_alpha258_bz2();
    {
        let mut br8 = Bits::at(&a258_comp, 32);
        let ItemU8::Block(b8) = read_item_u8_with_scratch(&mut br8, 9, Vec::new(), Vec::new(), &mut sc8).unwrap() else {
            panic!("expected block");
        };
        let n_p256 = b8.patches_256.len();
        assert!(n_p256 > 0, "synthetic alpha==258 test must exercise symbol 256 patches!");
        let (out8, _, _) = decode_owned_u8(b8, k, &mut scratch8, &mut u16_tmp, None).unwrap();
        assert_eq!(out8, a258_raw, "alpha==258 SymU8 mismatch");
        println!("  PASS: synthetic alpha==258 block exact ({} bytes, {} symbol-256 patches exercised)", a258_raw.len(), n_p256);
    }

    println!("=== VERIFY: H3 End-to-End Parity on wikidata_x4.bz2 ===");
    let want_bytes = 838_800_784usize;
    let want_fold = 2_207_528_678_264_994_632u64;
    let w4_arc = std::sync::Arc::new(w4);
    let w4 = w4_arc.as_slice();
    for w in [1usize, 2, 4] {
        let (nb, fb) = run_bz(std::sync::Arc::clone(&w4_arc), w, 4 * w).unwrap();
        assert_eq!((nb, fb), (want_bytes, want_fold), "BZ W={w}");

        let (mut np, mut fp) = (0usize, 0u64);
        decode_pooled_with(&w4, w + 1, w, |b| {
            np += b.len();
            fp = fold_bytes(fp, b);
        })
        .unwrap();
        assert_eq!((np, fp), (want_bytes, want_fold), "P_wide W={w}");

        let (mut nt, mut ft) = (0usize, 0u64);
        decode_ews_slice(&w4, EwsConfig::p_tight(w), w + 1, &[], |b| {
            nt += b.len();
            ft = fold_bytes(ft, b);
        })
        .unwrap();
        assert_eq!((nt, ft), (want_bytes, want_fold), "P_tight W={w}");

        let (mut ne, mut fe) = (0usize, 0u64);
        let st = decode_ews_slice(&w4, EwsConfig::ews_u8(w), w + 1, &[], |b| {
            ne += b.len();
            fe = fold_bytes(fe, b);
        })
        .unwrap();
        assert_eq!((ne, fe), (want_bytes, want_fold), "EWS_u8 W={w}");
        assert!(!st.fallback, "EWS_u8 W={w} must not fall back on valid wikidata_x4");

        let (mut ns, mut fs) = (0usize, 0u64);
        let sts = decode_ews_stream(Cursor::new(&w4), EwsConfig::ews_u8(w), w + 1, |b| {
            ns += b.len();
            fs = fold_bytes(fs, b);
        })
        .unwrap();
        assert_eq!((ns, fs), (want_bytes, want_fold), "EWS_stream W={w}");
        assert!(!sts.fallback, "EWS_stream W={w} must not fall back on valid wikidata_x4");
    }
    println!("  PASS: BZ, P_wide, P_tight, EWS_u8, EWS_stream exact at W={{1,2,4}} ({want_bytes} B, fold {want_fold})");

    println!("=== VERIFY: Malformed, Mixed-Level, and Planted-False-Magic Parity ===");
    let (mix_raw, mix_comp) = build_mixed_level_bz2();
    let extra: Vec<u64> = (0..(mix_comp.len() as u64 * 8)).step_by(89).collect();
    for w in [1usize, 2, 4] {
        let mut out = Vec::new();
        let st = decode_ews_slice(&mix_comp, EwsConfig::ews_u8(w), w + 1, &extra, |b| {
            out.extend_from_slice(b);
        })
        .unwrap();
        assert_eq!(out, mix_raw, "mixed-level + planted false magics EWS_u8 W={w}");
        assert!(!st.fallback);

        let mut outs = Vec::new();
        let mut cfg = EwsConfig::ews_u8(w);
        cfg.stream_epoch_bytes = 64 * 1024; // stress multi-epoch boundaries!
        decode_ews_stream(Cursor::new(&mix_comp), cfg, w + 1, |b| {
            outs.extend_from_slice(b);
        })
        .unwrap();
        assert_eq!(outs, mix_raw, "mixed-level EWS_stream W={w}");
    }

    // Build 26 malformed / edge test vectors and verify exact ErrorKind parity with `decode_parallel`.
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    cases.push(("empty", Vec::new()));
    cases.push(("1byte", vec![b'B']));
    cases.push(("bad_hdr_magic", b"XXXX1234567890".to_vec()));
    cases.push(("bad_hdr_level0", b"BZh01234567890".to_vec()));
    cases.push(("hdr_only", b"BZh9".to_vec()));
    cases.push(("hdr_plus_5b", b"BZh912345".to_vec()));
    cases.push(("trunc_1", a258_comp[..a258_comp.len() - 1].to_vec()));
    cases.push(("trunc_7", a258_comp[..a258_comp.len() - 7].to_vec()));
    cases.push(("trunc_half", a258_comp[..a258_comp.len() / 2].to_vec()));
    cases.push(("trunc_20", a258_comp[..20].to_vec()));
    let mut bad_blk_crc = a258_comp.clone();
    bad_blk_crc[11] ^= 0xFF;
    cases.push(("bad_block_crc", bad_blk_crc));
    let mut bad_stream_crc = a258_comp.clone();
    let slen = bad_stream_crc.len();
    bad_stream_crc[slen - 2] ^= 0x55;
    cases.push(("bad_stream_crc", bad_stream_crc));
    let mut bad_rand = a258_comp.clone();
    bad_rand[14] ^= 0x80; // randomised bit at bit 80 from block start (byte 4 + 10 = 14)
    cases.push(("randomised_bit", bad_rand));
    let mut bad_orig = a258_comp.clone();
    bad_orig[14] |= 0x7F;
    bad_orig[15] = 0xFF;
    bad_orig[16] = 0xFF;
    cases.push(("bad_orig_ptr", bad_orig));
    let mut trailing_junk = a258_comp.clone();
    trailing_junk.extend_from_slice(b"JUNK");
    cases.push(("trailing_junk", trailing_junk));
    let mut trailing_half_hdr = a258_comp.clone();
    trailing_half_hdr.extend_from_slice(b"BZ");
    cases.push(("trailing_half_hdr", trailing_half_hdr));
    let mut bad_magic = a258_comp.clone();
    bad_magic[5] ^= 0x01;
    cases.push(("bad_block_magic", bad_magic));
    let mut bad_mid_payload = a258_comp.clone();
    let mid = bad_mid_payload.len() / 2;
    bad_mid_payload[mid] ^= 0xAA;
    bad_mid_payload[mid + 1] ^= 0x55;
    cases.push(("corrupt_payload", bad_mid_payload));
    // Multi-stream error in second stream
    let mut bad_second_crc = mix_comp.clone();
    let mlen = bad_second_crc.len();
    bad_second_crc[mlen - 3] ^= 0xFF;
    cases.push(("multistream_bad_crc2", bad_second_crc));
    let mut trunc_second = mix_comp[..mix_comp.len() - 13].to_vec();
    cases.push(("multistream_trunc2", trunc_second));
    let mut bad_second_hdr = mix_comp.clone();
    bad_second_hdr.extend_from_slice(b"BZh0");
    cases.push(("multistream_bad_hdr2", bad_second_hdr));
    // Valid empty bzip2 stream (BZh9 + END_MAGIC + 0x00000000)
    let mut empty_valid = Vec::new();
    empty_valid.extend_from_slice(b"BZh9");
    empty_valid.extend_from_slice(&END_MAGIC.to_be_bytes()[2..]);
    empty_valid.extend_from_slice(&0u32.to_be_bytes());
    cases.push(("valid_empty_stream", empty_valid.clone()));
    let mut two_empty = empty_valid.clone();
    two_empty.extend_from_slice(&empty_valid);
    cases.push(("valid_two_empty_streams", two_empty));
    // Mid-stream wikidata truncation & corruption
    cases.push(("wiki1_trunc_end", w1[..w1.len() - 9].to_vec()));
    let mut w1_corrupt = w1[..200_000].to_vec();
    cases.push(("wiki1_trunc_200k", w1_corrupt));
    let mut w1_bad_crc = w1.clone();
    w1_bad_crc[12] ^= 0x0F;
    cases.push(("wiki1_bad_blk0_crc", w1_bad_crc));

    for (name, bytes) in &cases {
        let want = decode_parallel(bytes, 2).map_err(|e| e.kind);
        let mut out_ews = Vec::new();
        let got_ews = decode_ews_slice(bytes, EwsConfig::ews_u8(2), 2, &[], |b| {
            out_ews.extend_from_slice(b);
        })
        .map(|_| out_ews)
        .map_err(|e| e.kind);
        assert_eq!(got_ews, want, "EWS_u8 parity failed on case {name}");

        let mut out_str = Vec::new();
        let got_str = decode_ews_stream(Cursor::new(bytes), EwsConfig::ews_u8(2), 2, |b| {
            out_str.extend_from_slice(b);
        })
        .map(|_| out_str)
        .map_err(|e| e.kind);
        match (&want, &got_str) {
            (Ok(w), Ok(g)) => assert_eq!(g, w, "EWS_stream valid mismatch on case {name}"),
            (Err(wk), Err(gk)) => {
                // On streaming mid-stream errors, exact error kind parity
                assert_eq!(gk, wk, "EWS_stream error-kind mismatch on case {name}");
            }
            _ => panic!("EWS_stream ok/err mismatch on case {name}: want={want:?} got={got_str:?}"),
        }
    }
    println!("  PASS: {}/{} malformed/edge/multistream cases exact across EWS_u8 and EWS_stream!", cases.len(), cases.len());
}

fn cmd_bench_h1(wiki4_path: &str) {
    let w4 = std::fs::read(wiki4_path).expect("read wikidata_x4.bz2");
    // 16 MiB deterministic pseudo-random incompressible buffer
    let mut rand16 = vec![0u8; 16 * 1024 * 1024];
    let mut x = 0xCAFE_BABE_DEAD_BEEFu64;
    for chunk in rand16.chunks_exact_mut(8) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        chunk.copy_from_slice(&x.to_le_bytes());
    }

    // Header pre-filter rejection audit on synthetic 10,000 random false-magic payloads
    let mut false_buf = Vec::with_capacity(10_000 * 64);
    let mut false_bits = Vec::with_capacity(10_000);
    for idx in 0..10_000usize {
        let start_byte = false_buf.len();
        false_buf.extend_from_slice(&BLOCK_MAGIC.to_be_bytes()[2..]);
        for _ in 0..58 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            false_buf.push(x as u8);
        }
        false_bits.push((start_byte as u64) * 8);
    }
    let mut pass_lvl9 = 0usize;
    let mut pass_lvl1 = 0usize;
    for &b in &false_bits {
        if header_plausible(&false_buf, b, 9) {
            pass_lvl9 += 1;
        }
        if header_plausible(&false_buf, b, 1) {
            pass_lvl1 += 1;
        }
    }

    println!("dataset\tround\tengine\tthreads\tbytes\tmatches\traw_hits\twall_ms\tgb_per_s");
    let engines: [(&str, usize); 6] = [
        ("D0_pooled", 1),
        ("D1_safe32", 1),
        ("D2_safe_pair", 1),
        ("D3_avx2_shift2", 1),
        ("D4_avx2_shift3", 1),
        ("D4_avx2_shift3_2T", 2),
    ];
    let mut out = Vec::with_capacity(4096);
    for (ds_name, data) in [("wikidata_x4", &w4[..]), ("random_16m", &rand16[..])] {
        // Warmup
        for &(eng, t) in &engines {
            out.clear();
            let _ = match eng {
                "D0_pooled" => find_d0_pooled(data, &mut out),
                "D1_safe32" => find_d1_safe32(data, &mut out),
                "D2_safe_pair" => find_d2_safe_pair(data, &mut out),
                "D3_avx2_shift2" => find_d3_avx2_shift2(data, &mut out),
                "D4_avx2_shift3" => find_d4_avx2_shift3(data, &mut out),
                _ => {
                    out = find_d4_parallel(data, t);
                    0
                }
            };
        }
        for round in 0..11usize {
            for k in 0..engines.len() {
                let (eng, t) = engines[(k + round) % engines.len()];
                out.clear();
                let t0 = Instant::now();
                let raw_hits = match eng {
                    "D0_pooled" => find_d0_pooled(data, &mut out),
                    "D1_safe32" => find_d1_safe32(data, &mut out),
                    "D2_safe_pair" => find_d2_safe_pair(data, &mut out),
                    "D3_avx2_shift2" => find_d3_avx2_shift2(data, &mut out),
                    "D4_avx2_shift3" => find_d4_avx2_shift3(data, &mut out),
                    _ => {
                        out = find_d4_parallel(data, t);
                        0
                    }
                };
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                let gbps = (data.len() as f64 / 1e9) / (ms / 1000.0);
                println!(
                    "{ds_name}\t{round}\t{eng}\t{t}\t{}\t{}\t{raw_hits}\t{ms:.4}\t{gbps:.3}",
                    data.len(),
                    out.len()
                );
            }
        }
    }
    // Check real wikidata_x4 header filter pass rate (must reject 0 of 1,724 true blocks!)
    let mut wd4 = Vec::new();
    find_d4_avx2_shift3(&w4, &mut wd4);
    let mut last_lvl = 9u32;
    let mut wiki_passed = 0usize;
    for &c in &wd4 {
        if let Some(l) = header_level(&w4, c) {
            last_lvl = l;
        }
        if header_plausible(&w4, c, last_lvl) {
            wiki_passed += 1;
        }
    }
    eprintln!(
        "HEADER_FILTER_AUDIT\tfalse_10k_lvl9_pass={pass_lvl9}\tfalse_10k_lvl9_rej_pct={:.2}\tfalse_10k_lvl1_pass={pass_lvl1}\tfalse_10k_lvl1_rej_pct={:.2}\twiki4_cands={}\twiki4_passed={wiki_passed}",
        (10_000 - pass_lvl9) as f64 / 100.0,
        (10_000 - pass_lvl1) as f64 / 100.0,
        wd4.len()
    );
}

fn cmd_bench_h2(wiki4_path: &str) {
    let w4 = std::fs::read(wiki4_path).expect("read wikidata_x4.bz2");
    let k = Kernels::detect();
    // Pre-locate exact block spans once (same spans for both u16 and u8 arms!)
    let mut spans: Vec<(u64, u32)> = Vec::with_capacity(1724);
    {
        let mut sc = ScanScratch::default();
        let mut syms = Vec::new();
        let mut bit = 0u64;
        while (bit / 8) as usize != w4.len() {
            let at = (bit / 8) as usize;
            let lvl = (w4[at + 3] - b'0') as u32;
            bit += 32;
            loop {
                let mut br = Bits::at(&w4, bit);
                match read_item_with_scratch(&mut br, lvl, std::mem::take(&mut syms), &mut sc).unwrap() {
                    Item::End(_) => {
                        bit = br.bit_pos().div_ceil(8) * 8;
                        break;
                    }
                    Item::Block(b) => {
                        spans.push((bit, lvl));
                        syms = b.syms;
                        bit = br.bit_pos();
                    }
                }
            }
        }
    }

    println!("round\tarm\tblocks\tscan_ms\tfront_ms\ttotal_ms\tsym_bytes_total\tpeak_sym_bytes\tpatches_256");
    let mut sc = ScanScratch::default();
    let mut runs = Runs::default();
    let mut syms16 = Vec::new();
    let mut syms8 = Vec::new();
    let mut p256 = Vec::new();

    for round in 0..10usize {
        let order: [&str; 2] = if round % 2 == 0 {
            ["u16_shipped", "u8_symu8"]
        } else {
            ["u8_symu8", "u16_shipped"]
        };
        for arm in order {
            let mut scan_ns = 0u64;
            let mut front_ns = 0u64;
            let mut sym_bytes_total = 0u64;
            let mut peak_sym_bytes = 0usize;
            let mut total_patches = 0u64;
            let mut checksum = 0u64;
            if arm == "u16_shipped" {
                for &(bit, lvl) in &spans {
                    let t0 = Instant::now();
                    let mut br = Bits::at(&w4, bit);
                    let Item::Block(b) = read_item_with_scratch(&mut br, lvl, std::mem::take(&mut syms16), &mut sc).unwrap() else {
                        unreachable!()
                    };
                    let t1 = Instant::now();
                    let n = runs_front_u16(&b, &mut runs, k).unwrap();
                    let t2 = Instant::now();
                    scan_ns += (t1 - t0).as_nanos() as u64;
                    front_ns += (t2 - t1).as_nanos() as u64;
                    let sb = b.syms.len() * 2;
                    sym_bytes_total += sb as u64;
                    peak_sym_bytes = peak_sym_bytes.max(sb);
                    checksum = checksum.wrapping_add(n as u64);
                    syms16 = b.syms;
                }
            } else {
                for &(bit, lvl) in &spans {
                    let t0 = Instant::now();
                    let mut br = Bits::at(&w4, bit);
                    let ItemU8::Block(b) = read_item_u8_with_scratch(&mut br, lvl, std::mem::take(&mut syms8), std::mem::take(&mut p256), &mut sc).unwrap() else {
                        unreachable!()
                    };
                    let t1 = Instant::now();
                    let n = unsafe { front_u8_avx2(&b, &mut runs) }.unwrap();
                    let t2 = Instant::now();
                    scan_ns += (t1 - t0).as_nanos() as u64;
                    front_ns += (t2 - t1).as_nanos() as u64;
                    let sb = b.byte_len();
                    sym_bytes_total += sb as u64;
                    peak_sym_bytes = peak_sym_bytes.max(sb);
                    total_patches += b.patches_256.len() as u64;
                    checksum = checksum.wrapping_add(n as u64);
                    syms8 = b.syms;
                    p256 = b.patches_256;
                }
            }
            if round > 0 {
                // Skip round 0 warmup; record 9 paired rounds
                let sm = scan_ns as f64 / 1e6;
                let fm = front_ns as f64 / 1e6;
                let tm = sm + fm;
                assert!(checksum > 0);
                println!(
                    "{}\t{arm}\t{}\t{sm:.3}\t{fm:.3}\t{tm:.3}\t{sym_bytes_total}\t{peak_sym_bytes}\t{total_patches}",
                    round - 1,
                    spans.len()
                );
            }
        }
    }
}

fn cmd_bench_h3(arch: &str, workers: usize, file_path: &str) {
    enable_ft_if_compiled();
    let data_arc = std::sync::Arc::new(std::fs::read(file_path).expect("read input"));
    let data = data_arc.as_slice();
    let (u0, s0, mf0) = getrusage_ms();
    let t0 = Instant::now();
    let mut out_bytes = 0usize;
    let mut fold = 0u64;
    let mut estats = EwsStats::default();

    match arch {
        "bz" => {
            let (nb, fb) = run_bz(std::sync::Arc::clone(&data_arc), workers, 4 * workers).unwrap();
            out_bytes = nb;
            fold = fb;
        }
        "bz2w" => {
            let (nb, fb) = run_bz(std::sync::Arc::clone(&data_arc), workers, 2 * workers).unwrap();
            out_bytes = nb;
            fold = fb;
        }
        "p_wide" => {
            decode_pooled_with(&data, workers + 1, workers, |b| {
                out_bytes += b.len();
                fold = fold_bytes(fold, b);
            })
            .unwrap();
        }
        "p_tight" => {
            estats = decode_ews_slice(&data, EwsConfig::p_tight(workers), workers + 1, &[], |b| {
                out_bytes += b.len();
                fold = fold_bytes(fold, b);
            })
            .unwrap();
        }
        "p_tight_d0" => {
            let mut cfg = EwsConfig::p_tight(workers);
            cfg.use_d4_simd = false;
            estats = decode_ews_slice(&data, cfg, workers + 1, &[], |b| {
                out_bytes += b.len();
                fold = fold_bytes(fold, b);
            })
            .unwrap();
        }
        "ews_u8" => {
            estats = decode_ews_slice(&data, EwsConfig::ews_u8(workers), workers + 1, &[], |b| {
                out_bytes += b.len();
                fold = fold_bytes(fold, b);
            })
            .unwrap();
        }
        "ews_stream" => {
            estats = decode_ews_stream(
                Cursor::new(&data),
                EwsConfig::ews_u8(workers),
                workers + 1,
                |b| {
                    out_bytes += b.len();
                    fold = fold_bytes(fold, b);
                },
            )
            .unwrap();
        }
        _ => panic!("unknown arch: {arch}"),
    }

    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let (u1, s1, mf1) = getrusage_ms();
    let (_, _, _, vm_hwm_kib) = read_proc_rusage();
    let user_ms = u1 - u0;
    let sys_ms = s1 - s0;
    let cpu_ms = user_ms + sys_ms;
    let minflt = mf1.saturating_sub(mf0);

    println!(
        "{{\"arch\":\"{arch}\",\"workers\":{workers},\"wall_ms\":{wall_ms:.3},\"user_ms\":{user_ms:.3},\"sys_ms\":{sys_ms:.3},\"cpu_ms\":{cpu_ms:.3},\"vm_hwm_kib\":{vm_hwm_kib},\"minflt\":{minflt},\"out_bytes\":{out_bytes},\"fold\":{fold},\"discovery_ms\":{:.3},\"cands_found\":{},\"cands_filtered\":{},\"blocks\":{},\"fused_local\":{},\"stolen_scans\":{},\"stolen_consumed\":{},\"stolen_wasted\":{},\"hol_stalls\":{},\"peak_out_bufs\":{},\"peak_out_bytes\":{},\"peak_sym_pkts\":{},\"peak_sym_bytes\":{},\"worker_run_ms\":{:.3},\"worker_wait_ms\":{:.3},\"worker_scan_ms\":{:.3},\"worker_invert_ms\":{:.3},\"caller_run_ms\":{:.3},\"caller_wait_ms\":{:.3},\"epochs\":{},\"fallback\":{}}}",
        estats.discovery_ns as f64 / 1e6,
        estats.candidates_found,
        estats.candidates_filtered,
        estats.blocks_delivered,
        estats.fused_local_blocks,
        estats.stolen_scans,
        estats.stolen_scans_consumed,
        estats.stolen_scans_wasted,
        estats.hol_stalls,
        estats.peak_live_out_bufs,
        estats.peak_live_out_bytes,
        estats.peak_live_sym_pkts,
        estats.peak_live_sym_bytes,
        estats.worker_run_ns as f64 / 1e6,
        estats.worker_wait_ns as f64 / 1e6,
        estats.worker_scan_ns as f64 / 1e6,
        estats.worker_invert_ns as f64 / 1e6,
        estats.caller_run_ns as f64 / 1e6,
        estats.caller_wait_ns as f64 / 1e6,
        estats.epochs,
        estats.fallback,
    );
}

fn cmd_trace_blocks(wiki4_path: &str, out_path: &str) {
    enable_ft_if_compiled();
    let w4 = std::fs::read(wiki4_path).expect("read wikidata_x4.bz2");
    let k = Kernels::detect();
    let mut sc = ScanScratch::default();
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut syms_u8 = Vec::new();
    let mut p256 = Vec::new();
    let mut u16_tmp = Vec::new();
    let mut out_buf = Some(Vec::with_capacity(900_000));
    let mut rows = String::from("idx\traw_bits\tsyms_len\tout_bytes\tscan_u8_ns\tinvert_ns\n");
    let mut bit = 0u64;
    let mut idx = 0usize;
    while (bit / 8) as usize != w4.len() {
        let at = (bit / 8) as usize;
        let lvl = (w4[at + 3] - b'0') as u32;
        bit += 32;
        loop {
            let t0 = Instant::now();
            let mut br = Bits::at(&w4, bit);
            let it = read_item_u8_with_scratch(
                &mut br,
                lvl,
                std::mem::take(&mut syms_u8),
                std::mem::take(&mut p256),
                &mut sc,
            )
            .unwrap();
            let t1 = Instant::now();
            let end = br.bit_pos();
            match it {
                ItemU8::End(_) => {
                    bit = end.div_ceil(8) * 8;
                    break;
                }
                ItemU8::Block(b) => {
                    let syms_len = b.syms.len();
                    let (out, r8, rp) =
                        decode_owned_u8(b, k, &mut scratch, &mut u16_tmp, out_buf.take()).unwrap();
                    let t2 = Instant::now();
                    let out_bytes = out.len();
                    let raw_bits = end - bit;
                    rows.push_str(&format!(
                        "{idx}\t{raw_bits}\t{syms_len}\t{out_bytes}\t{}\t{}\n",
                        (t1 - t0).as_nanos(),
                        (t2 - t1).as_nanos()
                    ));
                    out_buf = Some(out);
                    syms_u8 = r8;
                    p256 = rp;
                    bit = end;
                    idx += 1;
                }
            }
        }
    }
    std::fs::write(out_path, rows).expect("write trace");
    eprintln!("Wrote {idx} block traces to {out_path}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("verify") => cmd_verify(&args[2], &args[3]),
        Some("bench-h1") => cmd_bench_h1(&args[2]),
        Some("bench-h2") => cmd_bench_h2(&args[2]),
        Some("bench-h3") => cmd_bench_h3(&args[2], args[3].parse().unwrap(), &args[4]),
        Some("trace-blocks") => cmd_trace_blocks(&args[2], &args[3]),
        _ => {
            eprintln!("Usage: driver verify|bench-h1|bench-h2|bench-h3|trace-blocks ...");
            std::process::exit(2);
        }
    }
}
