//! Harness for `V9`–`V11` demand-driven selective construction & consumption.
//!
//! Subcommands:
//!   check <corpora_dir>
//!   census <corpora_dir>
//!   block-bench <corpora_dir> [--rounds N] [--cold] [--corpora a,b] [--arms a,b]
//!   stream-bench <corpora_dir> [--rounds N] [--cold] [--corpora a,b] [--arms a,b]
//!   rss <corpora_dir> --arm <arm> --corpus <corpus>

#![forbid(unsafe_code)]

use demand_driven::rle_crc::RleCrcStream;
use demand_driven::v10_selective_open::SelectiveOpenKernel;
use demand_driven::v11_tandem_dense::DemandTandemKernel;
use demand_driven::v9_demand_fl::{decode_runs_stream_rle_crc, DemandFlKernel};
use mibz2::bits::Bits;
use mibz2::block::{self, Item};
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::{crc, mtf, rle, ErrorKind, Kernels};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

const ALL_CORPORA: &[&str] = &[
    "wikidata", "text", "random", "records", "runs", "pattern", "onebyte",
];

const ALL_ARMS: &[&str] = &[
    "ctrl_open",
    "ctrl_seg",
    "v9a_t2",
    "v9a_t4",
    "v9a_stream_t2",
    "v9b_4l_t2",
    "v10_eager_t1",
    "v10_lazy_t2",
    "v10_lazy_t4",
    "v11_nopatch_4l",
    "v11a_1l_s3",
    "v11b_4l_s3",
    "v11b_4l_s7",
];

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat").expect("read schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn vm_hwm_kib() -> u64 {
    let s = fs::read_to_string("/proc/self/status").expect("read /proc/self/status");
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .unwrap_or("0")
                .parse::<u64>()
                .unwrap_or(0);
        }
    }
    0
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    let mut i = 0;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        acc = acc.wrapping_add(buf[i]);
        i += 64;
    }
    std::hint::black_box(acc);
}

fn decode_stream_arm(arm: &str, data: &[u8], k: Kernels) -> Result<Vec<u8>, ErrorKind> {
    let res = match arm {
        "ctrl_open" => mibz2::decode_with::<OpenCells>(data, k),
        "ctrl_seg" => mibz2::decode_with::<Segmented>(data, k),
        "v9a_t2" | "v9a_stream_t2" => mibz2::decode_with::<DemandFlKernel<2, false>>(data, k),
        "v9a_t4" => mibz2::decode_with::<DemandFlKernel<4, false>>(data, k),
        "v9b_4l_t2" => mibz2::decode_with::<DemandFlKernel<2, true>>(data, k),
        "v10_eager_t1" => mibz2::decode_with::<SelectiveOpenKernel<1>>(data, k),
        "v10_lazy_t2" => mibz2::decode_with::<SelectiveOpenKernel<2>>(data, k),
        "v10_lazy_t4" => mibz2::decode_with::<SelectiveOpenKernel<4>>(data, k),
        "v11_nopatch_4l" => mibz2::decode_with::<DemandTandemKernel<0, true>>(data, k),
        "v11a_1l_s3" => mibz2::decode_with::<DemandTandemKernel<3, false>>(data, k),
        "v11b_4l_s3" => mibz2::decode_with::<DemandTandemKernel<3, true>>(data, k),
        "v11b_4l_s7" => mibz2::decode_with::<DemandTandemKernel<7, true>>(data, k),
        other => panic!("unknown arm: {other}"),
    };
    res.map_err(|e| e.kind)
}

/// Prepared bzip2 block ready for matched block-level `invBWT + RLE1 + CRC32` timing.
enum PreparedInput {
    RunRoute { runs: Runs, n: usize },
    ColRoute { ll: Vec<u8>, counts: [u32; 256] },
}

struct PreparedBlock {
    orig_ptr: u32,
    expected_crc: u32,
    input: PreparedInput,
}

/// Parse a concatenated `.bz2` file into prepared blocks (running Huffman + `runs::front` /
/// `mtf::mtf` identically once per block, matching `mibz2::decode_with`).
fn prepare_blocks(data: &[u8], k: Kernels) -> Vec<PreparedBlock> {
    let mut blocks = Vec::new();
    let mut br = Bits::at(data, 0);
    let total_bits = (data.len() as u64) * 8;
    let mut syms_buf = Vec::new();
    while br.bit_pos() + 32 <= total_bits {
        let m0 = br.bits(8) as u8;
        let m1 = br.bits(8) as u8;
        let m2 = br.bits(8) as u8;
        let lvl = br.bits(8) as u8;
        assert_eq!([m0, m1, m2], *b"BZh", "expected BZh stream header");
        assert!((b'1'..=b'9').contains(&lvl), "bad block level");
        let level = u32::from(lvl - b'0');
        loop {
            match block::read_item(&mut br, level, syms_buf).expect("read_item") {
                Item::End(_crc) => {
                    let pad = (8 - (br.bit_pos() % 8)) % 8;
                    if pad > 0 {
                        br.skip(pad as u32);
                    }
                    syms_buf = Vec::new();
                    break;
                }
                Item::Block(syms) => {
                    let orig_ptr = syms.orig_ptr;
                    let crc = syms.crc;
                    let input = if runs::takes_runs(&syms) {
                        let mut r = Runs::default();
                        let n = runs::front(&syms, &mut r, k).expect("runs::front");
                        PreparedInput::RunRoute { runs: r, n }
                    } else {
                        let mut ll = Vec::new();
                        let mut counts = [0u32; 256];
                        let _n = mtf::mtf(&syms, &mut ll, &mut counts, k).expect("mtf");
                        PreparedInput::ColRoute { ll, counts }
                    };
                    syms_buf = syms.syms;
                    blocks.push(PreparedBlock {
                        orig_ptr,
                        expected_crc: crc,
                        input,
                    });
                }
            }
        }
    }
    blocks
}

fn run_block_arm<B: InverseBwt>(
    blocks: &[PreparedBlock],
    bwt: &mut B,
    bwt_buf: &mut Vec<u8>,
    dec_buf: &mut Vec<u8>,
    k: Kernels,
) -> (usize, u64) {
    let mut total_bytes = 0usize;
    let mut hash = 0xcbf29ce484222325u64;
    for blk in blocks {
        bwt_buf.clear();
        match &blk.input {
            PreparedInput::RunRoute { runs, n } => {
                let ok = bwt.invert_runs(runs, *n, blk.orig_ptr, bwt_buf, k);
                assert!(ok, "invert_runs returned false");
            }
            PreparedInput::ColRoute { ll, counts } => {
                bwt.invert(ll, counts, blk.orig_ptr, bwt_buf);
            }
        }
        dec_buf.clear();
        rle::unrle(bwt_buf, dec_buf, k).expect("unrle");
        let got_crc = crc::crc32(dec_buf, k);
        assert_eq!(got_crc, blk.expected_crc, "block CRC mismatch");
        total_bytes += dec_buf.len();
        hash ^= u64::from(got_crc);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    (total_bytes, hash)
}

fn run_block_arm_v9_stream<const TAU: u32>(
    blocks: &[PreparedBlock],
    kern: &mut DemandFlKernel<TAU, false>,
    fallback: &mut Segmented,
    bwt_buf: &mut Vec<u8>,
    dec_buf: &mut Vec<u8>,
    rle_stream: &mut RleCrcStream,
    k: Kernels,
) -> (usize, u64) {
    let mut total_bytes = 0usize;
    let mut hash = 0xcbf29ce484222325u64;
    for blk in blocks {
        let got_crc = match &blk.input {
            PreparedInput::RunRoute { runs, n } => {
                if let Some(c) =
                    decode_runs_stream_rle_crc(kern, runs, *n, blk.orig_ptr, rle_stream, dec_buf, k)
                {
                    c.expect("stream rle_crc")
                } else {
                    bwt_buf.clear();
                    assert!(fallback.invert_runs(runs, *n, blk.orig_ptr, bwt_buf, k));
                    dec_buf.clear();
                    rle::unrle(bwt_buf, dec_buf, k).expect("unrle");
                    crc::crc32(dec_buf, k)
                }
            }
            PreparedInput::ColRoute { ll, counts } => {
                bwt_buf.clear();
                fallback.invert(ll, counts, blk.orig_ptr, bwt_buf);
                dec_buf.clear();
                rle::unrle(bwt_buf, dec_buf, k).expect("unrle");
                crc::crc32(dec_buf, k)
            }
        };
        assert_eq!(got_crc, blk.expected_crc, "stream block CRC mismatch");
        total_bytes += dec_buf.len();
        hash ^= u64::from(got_crc);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    (total_bytes, hash)
}

fn build_adversarial_streams(valid_sample: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let mut cases: Vec<(&'static str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("short_magic", b"BZ".to_vec()),
        ("bad_magic", b"XXXX12345678".to_vec()),
        ("bad_level_0", b"BZh0".to_vec()),
        ("bad_level_a", b"BZha".to_vec()),
        ("truncated_after_hdr", b"BZh9".to_vec()),
        (
            "bad_block_magic",
            b"BZh9\x00\x00\x00\x00\x00\x00\x00\x00".to_vec(),
        ),
    ];
    // Empty valid stream (header + EOS magic + 0 CRC)
    let empty_bz2 = vec![
        b'B', b'Z', b'h', b'9', 0x17, 0x72, 0x45, 0x38, 0x50, 0x90, 0x00, 0x00, 0x00, 0x00,
    ];
    cases.push(("valid_empty_stream", empty_bz2.clone()));
    // Concatenated two empty streams
    let mut concat = empty_bz2.clone();
    concat.extend_from_slice(&empty_bz2);
    cases.push(("valid_concat_empty", concat));
    // Trailing garbage after valid empty stream
    let mut trailing = empty_bz2.clone();
    trailing.extend_from_slice(b"junk");
    cases.push(("trailing_garbage", trailing));
    // Bad combined CRC on empty stream
    let mut bad_ccrc = empty_bz2.clone();
    bad_ccrc[13] ^= 0x01;
    cases.push(("bad_combined_crc", bad_ccrc));

    // Mutated slices from a real valid bz2 sample (truncated, bit-flipped headers/payload/CRC)
    for (name, cut) in [
        ("trunc_5", 5usize),
        ("trunc_10", 10),
        ("trunc_16", 16),
        ("trunc_24", 24),
        ("trunc_32", 32),
        ("trunc_64", 64),
        ("trunc_half", valid_sample.len() / 2),
        ("trunc_last1", valid_sample.len().saturating_sub(1)),
        ("trunc_last4", valid_sample.len().saturating_sub(4)),
    ] {
        let len = cut.min(valid_sample.len());
        cases.push((name, valid_sample[..len].to_vec()));
    }
    for (name, byte_idx, bit_mask) in [
        ("flip_magic", 4usize, 0x80u8),
        ("flip_block_crc", 11, 0x01),
        ("flip_rand_bit", 14, 0x80),
        ("flip_orig_ptr_hi", 14, 0x40),
        ("flip_orig_ptr_lo", 16, 0x01),
        ("flip_bitmap", 18, 0x10),
        ("flip_groups", 22, 0x07),
        ("flip_payload_early", 40, 0x20),
        ("flip_payload_mid", valid_sample.len() / 2, 0x04),
        (
            "flip_stream_tail",
            valid_sample.len().saturating_sub(2),
            0x01,
        ),
    ] {
        if byte_idx < valid_sample.len() {
            let mut m = valid_sample.to_vec();
            m[byte_idx] ^= bit_mask;
            cases.push((name, m));
        }
    }
    // Concatenated valid real stream (2x sample)
    let mut double = valid_sample.to_vec();
    double.extend_from_slice(valid_sample);
    cases.push(("valid_concat_real", double));
    cases
}

fn cmd_check(corpora_dir: &Path) {
    let k = Kernels::detect();
    let mut passed = 0usize;

    // 1. Check all 7 corpora across all arms (both whole-stream and block-level).
    for &cname in ALL_CORPORA {
        let path = corpora_dir.join(format!("{cname}.bz2"));
        let data = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let expected = mibz2::decode_with::<OpenCells>(&data, k).expect("ref decode");
        let exp_fnv = fnv1a(&expected);
        let blocks = prepare_blocks(&data, k);

        for &arm in ALL_ARMS {
            let got = decode_stream_arm(arm, &data, k)
                .unwrap_or_else(|e| panic!("stream check {cname}/{arm} err={e:?}"));
            assert_eq!(got.len(), expected.len(), "len mismatch {cname}/{arm}");
            assert_eq!(fnv1a(&got), exp_fnv, "fnv mismatch {cname}/{arm}");
            assert_eq!(got, expected, "byte mismatch {cname}/{arm}");
            passed += 1;
        }

        // Also check direct streamed `v9a_stream_t2` block path.
        let mut k9 = DemandFlKernel::<2, false>::default();
        let mut fb = Segmented::default();
        let mut bwt_buf = Vec::new();
        let mut dec_buf = Vec::new();
        let mut rs = RleCrcStream::new(k);
        let (nb, _) = run_block_arm_v9_stream(
            &blocks,
            &mut k9,
            &mut fb,
            &mut bwt_buf,
            &mut dec_buf,
            &mut rs,
            k,
        );
        assert_eq!(
            nb,
            expected.len(),
            "v9a_stream_t2 total len mismatch {cname}"
        );
        passed += 1;
    }

    // 2. Check 30+ adversarial / malformed streams against `mibz2::decode`.
    let sample = fs::read(corpora_dir.join("pattern.bz2")).expect("read pattern.bz2");
    let adv = build_adversarial_streams(&sample);
    assert!(adv.len() >= 30, "need >= 30 adversarial streams");
    for (name, bytes) in &adv {
        let exp = mibz2::decode_with::<OpenCells>(bytes, k).map_err(|e| e.kind);
        for &arm in ALL_ARMS {
            let got = decode_stream_arm(arm, bytes, k);
            match (&exp, &got) {
                (Ok(eb), Ok(gb)) => assert_eq!(gb, eb, "adv valid mismatch {name}/{arm}"),
                (Err(ek), Err(gk)) => assert_eq!(gk, ek, "adv error mismatch {name}/{arm}"),
                _ => panic!("adv outcome mismatch {name}/{arm}: exp={exp:?} got={got:?}"),
            }
            passed += 1;
        }
    }

    println!(
        "CHECK PASS: {} checks across {} corpora + {} adversarial streams x {} arms (+ v9a_stream_t2)",
        passed,
        ALL_CORPORA.len(),
        adv.len(),
        ALL_ARMS.len()
    );
}

fn cmd_census(corpora_dir: &Path) {
    let k = Kernels::detect();
    println!("=== V9 DemandFlKernel Census (TAU=2 1L, TAU=4 1L, TAU=2 4L) ===");
    println!(
        "{:<10} {:<10} {:>5} {:>5} {:>9} {:>9} {:>7} {:>8} {:>9} {:>9} {:>9}",
        "corpus",
        "arm",
        "dem",
        "fb",
        "runs",
        "hits",
        "hit_B%",
        "ret_sc",
        "disc_s1",
        "traced",
        "scr_KiB"
    );
    for &cname in ALL_CORPORA {
        let data = fs::read(corpora_dir.join(format!("{cname}.bz2"))).expect("read");
        let blocks = prepare_blocks(&data, k);
        let (mut bwt_buf, mut dec_buf) = (Vec::new(), Vec::new());

        let mut k9_2 = DemandFlKernel::<2, false>::default();
        run_block_arm(&blocks, &mut k9_2, &mut bwt_buf, &mut dec_buf, k);
        let s = k9_2.stats;
        let hp = if s.total_bytes > 0 {
            100.0 * s.cache_hit_bytes as f64 / s.total_bytes as f64
        } else {
            0.0
        };
        println!(
            "{:<10} {:<10} {:>5} {:>5} {:>9} {:>9} {:>6.2}% {:>8} {:>9} {:>9} {:>9.1}",
            cname,
            "v9a_t2",
            s.blocks_demand,
            s.blocks_fallback,
            s.total_runs,
            s.cache_hits,
            hp,
            s.shortcuts_retained,
            s.singletons_discarded,
            s.steps_traced,
            s.peak_scratch_bytes as f64 / 1024.0
        );

        let mut k9_4 = DemandFlKernel::<4, false>::default();
        run_block_arm(&blocks, &mut k9_4, &mut bwt_buf, &mut dec_buf, k);
        let s = k9_4.stats;
        let hp = if s.total_bytes > 0 {
            100.0 * s.cache_hit_bytes as f64 / s.total_bytes as f64
        } else {
            0.0
        };
        println!(
            "{:<10} {:<10} {:>5} {:>5} {:>9} {:>9} {:>6.2}% {:>8} {:>9} {:>9} {:>9.1}",
            cname,
            "v9a_t4",
            s.blocks_demand,
            s.blocks_fallback,
            s.total_runs,
            s.cache_hits,
            hp,
            s.shortcuts_retained,
            s.singletons_discarded,
            s.steps_traced,
            s.peak_scratch_bytes as f64 / 1024.0
        );

        let mut k9_4l = DemandFlKernel::<2, true>::default();
        run_block_arm(&blocks, &mut k9_4l, &mut bwt_buf, &mut dec_buf, k);
        let s = k9_4l.stats;
        let hp = if s.total_bytes > 0 {
            100.0 * s.cache_hit_bytes as f64 / s.total_bytes as f64
        } else {
            0.0
        };
        println!(
            "{:<10} {:<10} {:>5} {:>5} {:>9} {:>9} {:>6.2}% {:>8} {:>9} {:>9} {:>9.1}",
            cname,
            "v9b_4l_t2",
            s.blocks_demand,
            s.blocks_fallback,
            s.total_runs,
            s.cache_hits,
            hp,
            s.shortcuts_retained,
            s.singletons_discarded,
            s.steps_traced,
            s.peak_scratch_bytes as f64 / 1024.0
        );
    }

    println!("\n=== V10 SelectiveOpenKernel Census (TAU=1 eager, TAU=2 lazy, TAU=4 lazy) ===");
    println!(
        "{:<10} {:<12} {:>5} {:>5} {:>9} {:>9} {:>9} {:>7} {:>9} {:>9} {:>9}",
        "corpus",
        "arm",
        "open",
        "fb",
        "m",
        "eag_rows",
        "lazy_row",
        "lazy%",
        "lazy_stp",
        "dict_w",
        "scr_KiB"
    );
    for &cname in ALL_CORPORA {
        let data = fs::read(corpora_dir.join(format!("{cname}.bz2"))).expect("read");
        let blocks = prepare_blocks(&data, k);
        let (mut bwt_buf, mut dec_buf) = (Vec::new(), Vec::new());

        macro_rules! run_v10 {
            ($label:expr, $tau:expr) => {{
                let mut k10 = SelectiveOpenKernel::<$tau>::default();
                run_block_arm(&blocks, &mut k10, &mut bwt_buf, &mut dec_buf, k);
                let s = k10.stats;
                let lp = if s.total_m > 0 {
                    100.0 * s.lazy_rows as f64 / s.total_m as f64
                } else {
                    0.0
                };
                println!(
                    "{:<10} {:<12} {:>5} {:>5} {:>9} {:>9} {:>9} {:>6.2}% {:>9} {:>9} {:>9.1}",
                    cname,
                    $label,
                    s.blocks_open,
                    s.blocks_fallback,
                    s.total_m,
                    s.eager_rows,
                    s.lazy_rows,
                    lp,
                    s.lazy_trace_steps,
                    s.dict_words,
                    s.peak_scratch_bytes as f64 / 1024.0
                );
            }};
        }
        run_v10!("v10_eager_t1", 1);
        run_v10!("v10_lazy_t2", 2);
        run_v10!("v10_lazy_t4", 4);
    }

    println!("\n=== V11 DemandTandemKernel Census (1L SPAN=3, 4L SPAN=3, 4L SPAN=7) ===");
    println!(
        "{:<10} {:<12} {:>5} {:>9} {:>9} {:>7} {:>9} {:>8} {:>9} {:>9}",
        "corpus",
        "arm",
        "blks",
        "sc_hits",
        "sc_bytes",
        "sc_B%",
        "triggers",
        "dict_n",
        "patched",
        "scr_KiB"
    );
    for &cname in ALL_CORPORA {
        let data = fs::read(corpora_dir.join(format!("{cname}.bz2"))).expect("read");
        let blocks = prepare_blocks(&data, k);
        let (mut bwt_buf, mut dec_buf) = (Vec::new(), Vec::new());

        macro_rules! run_v11 {
            ($label:expr, $span:expr, $fl:expr) => {{
                let mut k11 = DemandTandemKernel::<$span, $fl>::default();
                run_block_arm(&blocks, &mut k11, &mut bwt_buf, &mut dec_buf, k);
                let s = k11.stats;
                let sp = if s.total_bytes > 0 {
                    100.0 * s.shortcut_bytes as f64 / s.total_bytes as f64
                } else {
                    0.0
                };
                println!(
                    "{:<10} {:<12} {:>5} {:>9} {:>9} {:>6.2}% {:>9} {:>8} {:>9} {:>9.1}",
                    cname,
                    $label,
                    s.blocks_tandem,
                    s.shortcut_hits,
                    s.shortcut_bytes,
                    sp,
                    s.tandem_triggers,
                    s.dict_entries_created,
                    s.rows_patched,
                    s.peak_scratch_bytes as f64 / 1024.0
                );
            }};
        }
        run_v11!("v11a_1l_s3", 3, false);
        run_v11!("v11b_4l_s3", 3, true);
        run_v11!("v11b_4l_s7", 7, true);
    }
}

fn t_crit_95(df: usize) -> f64 {
    match df {
        0 => f64::INFINITY,
        1 => 12.706,
        2 => 4.303,
        3 => 3.182,
        4 => 2.776,
        5 => 2.571,
        6 => 2.447,
        7 => 2.365,
        8 => 2.306,
        9 => 2.262,
        10 => 2.228,
        11 => 2.201,
        12 => 2.179,
        13..=15 => 2.145,
        16..=20 => 2.093,
        21..=30 => 2.045,
        _ => 1.96,
    }
}

fn median(xs: &[f64]) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

fn paired_ratio_ci(arm_ms: &[f64], ctrl_ms: &[f64]) -> (f64, f64, f64, &'static str) {
    let n = arm_ms.len();
    let logs: Vec<f64> = arm_ms
        .iter()
        .zip(ctrl_ms.iter())
        .map(|(&a, &c)| (a / c).ln())
        .collect();
    let mean = logs.iter().sum::<f64>() / (n as f64);
    let var = if n > 1 {
        logs.iter().map(|&x| (x - mean) * (x - mean)).sum::<f64>() / ((n - 1) as f64)
    } else {
        0.0
    };
    let se = (var / (n as f64)).sqrt();
    let t = t_crit_95(n.saturating_sub(1));
    let gm = mean.exp();
    let lo = (mean - t * se).exp();
    let hi = (mean + t * se).exp();
    let a_min = arm_ms.iter().copied().fold(f64::INFINITY, f64::min);
    let a_max = arm_ms.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let c_min = ctrl_ms.iter().copied().fold(f64::INFINITY, f64::min);
    let c_max = ctrl_ms.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let ov = if a_max < c_min {
        "DISJOINT_FASTER"
    } else if a_min > c_max {
        "DISJOINT_SLOWER"
    } else {
        "OVERLAP"
    };
    (gm, lo, hi, ov)
}

fn cmd_bench(corpora_dir: &Path, block_level: bool, args: &[String]) {
    let mut rounds = 9usize;
    let mut cold = false;
    let mut corpora: Vec<String> = vec![
        "wikidata".into(),
        "text".into(),
        "random".into(),
        "records".into(),
        "runs".into(),
        "pattern".into(),
        "onebyte".into(),
    ];
    let mut arms: Vec<String> = ALL_ARMS.iter().map(|s| s.to_string()).collect();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("--rounds");
            }
            "--cold" => cold = true,
            "--corpora" => {
                i += 1;
                corpora = args[i].split(',').map(|s| s.to_string()).collect();
            }
            "--arms" => {
                i += 1;
                arms = args[i].split(',').map(|s| s.to_string()).collect();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    let k = Kernels::detect();
    let mut evict_buf = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mode_name = if block_level {
        "BLOCK_LEVEL (invBWT+RLE1+CRC)"
    } else {
        "WHOLE_STREAM (decode_with)"
    };
    let cache_name = if cold { "L3_COLD_64M" } else { "WARM" };
    println!("# mode={mode_name} cache={cache_name} rounds={rounds}");

    for cname in &corpora {
        let data = fs::read(corpora_dir.join(format!("{cname}.bz2"))).expect("read corpus");
        let blocks = if block_level {
            Some(prepare_blocks(&data, k))
        } else {
            None
        };
        let expected_len = if let Some(ref blks) = blocks {
            let mut tmp_o = OpenCells::default();
            let (mut b1, mut b2) = (Vec::new(), Vec::new());
            run_block_arm(blks, &mut tmp_o, &mut b1, &mut b2, k).0
        } else {
            mibz2::decode_with::<OpenCells>(&data, k).unwrap().len()
        };

        // Persistent per-arm kernel instances (reusing buffers across rounds as production workers do).
        let mut k_open = OpenCells::default();
        let mut k_seg = Segmented::default();
        let mut k_9a2 = DemandFlKernel::<2, false>::default();
        let mut k_9a4 = DemandFlKernel::<4, false>::default();
        let mut k_9as = DemandFlKernel::<2, false>::default();
        let mut k_9as_fb = Segmented::default();
        let mut k_9b = DemandFlKernel::<2, true>::default();
        let mut k_10_1 = SelectiveOpenKernel::<1>::default();
        let mut k_10_2 = SelectiveOpenKernel::<2>::default();
        let mut k_10_4 = SelectiveOpenKernel::<4>::default();
        let mut k_11np = DemandTandemKernel::<0, true>::default();
        let mut k_11a3 = DemandTandemKernel::<3, false>::default();
        let mut k_11b3 = DemandTandemKernel::<3, true>::default();
        let mut k_11b7 = DemandTandemKernel::<7, true>::default();
        let mut bwt_buf = Vec::new();
        let mut dec_buf = Vec::new();
        let mut rle_stream = RleCrcStream::new(k);

        let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];

        // Warmup 1 pass before timed rounds.
        for r in 0..=rounds {
            // Alternate arm order on odd rounds to eliminate order bias.
            let order: Vec<usize> = if r % 2 == 0 {
                (0..arms.len()).collect()
            } else {
                (0..arms.len()).rev().collect()
            };
            for ai in order {
                if cold {
                    evict_l3(&mut evict_buf);
                }
                let t0_w = Instant::now();
                let t0_c = thread_cpu_ns();
                let nb = if let Some(ref blks) = blocks {
                    match arms[ai].as_str() {
                        "ctrl_open" => {
                            run_block_arm(blks, &mut k_open, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "ctrl_seg" => {
                            run_block_arm(blks, &mut k_seg, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v9a_t2" => {
                            run_block_arm(blks, &mut k_9a2, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v9a_t4" => {
                            run_block_arm(blks, &mut k_9a4, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v9a_stream_t2" => {
                            run_block_arm_v9_stream(
                                blks,
                                &mut k_9as,
                                &mut k_9as_fb,
                                &mut bwt_buf,
                                &mut dec_buf,
                                &mut rle_stream,
                                k,
                            )
                            .0
                        }
                        "v9b_4l_t2" => {
                            run_block_arm(blks, &mut k_9b, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v10_eager_t1" => {
                            run_block_arm(blks, &mut k_10_1, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v10_lazy_t2" => {
                            run_block_arm(blks, &mut k_10_2, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v10_lazy_t4" => {
                            run_block_arm(blks, &mut k_10_4, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v11_nopatch_4l" => {
                            run_block_arm(blks, &mut k_11np, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v11a_1l_s3" => {
                            run_block_arm(blks, &mut k_11a3, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v11b_4l_s3" => {
                            run_block_arm(blks, &mut k_11b3, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        "v11b_4l_s7" => {
                            run_block_arm(blks, &mut k_11b7, &mut bwt_buf, &mut dec_buf, k).0
                        }
                        other => panic!("unknown arm: {other}"),
                    }
                } else {
                    decode_stream_arm(&arms[ai], &data, k)
                        .expect("decode")
                        .len()
                };
                let dt_c = (thread_cpu_ns().saturating_sub(t0_c)) as f64 / 1e6;
                let dt_w = t0_w.elapsed().as_secs_f64() * 1e3;
                assert_eq!(nb, expected_len);
                if r > 0 {
                    cpu_samples[ai].push(dt_c.max(0.001));
                    wall_samples[ai].push(dt_w.max(0.001));
                }
            }
        }

        let open_idx = arms.iter().position(|a| a == "ctrl_open");
        let seg_idx = arms.iter().position(|a| a == "ctrl_seg");
        println!("\n## corpus={cname} decoded_bytes={expected_len}");
        println!(
            "{:<15} {:>9} {:>9} {:>25} {:>25} {:>16}",
            "arm",
            "cpu_med",
            "wall_med",
            "vs_ctrl_open [95% CI]",
            "vs_ctrl_seg [95% CI]",
            "overlap_vs_open"
        );
        for ai in 0..arms.len() {
            let cm = median(&cpu_samples[ai]);
            let wm = median(&wall_samples[ai]);
            let (open_str, ov_str) = if let Some(oi) = open_idx {
                let (gm, lo, hi, ov) = paired_ratio_ci(&cpu_samples[ai], &cpu_samples[oi]);
                (format!("{gm:.4} [{lo:.4}, {hi:.4}]"), ov)
            } else {
                ("-".into(), "-")
            };
            let seg_str = if let Some(si) = seg_idx {
                let (gm, lo, hi, _) = paired_ratio_ci(&cpu_samples[ai], &cpu_samples[si]);
                format!("{gm:.4} [{lo:.4}, {hi:.4}]")
            } else {
                "-".into()
            };
            println!(
                "{:<15} {:>9.2} {:>9.2} {:>25} {:>25} {:>16}",
                arms[ai], cm, wm, open_str, seg_str, ov_str
            );
        }
    }
}

fn cmd_rss(corpora_dir: &Path, args: &[String]) {
    let mut arm = String::new();
    let mut corpus = String::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--arm" => {
                i += 1;
                arm = args[i].clone();
            }
            "--corpus" => {
                i += 1;
                corpus = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }
    let k = Kernels::detect();
    let data = fs::read(corpora_dir.join(format!("{corpus}.bz2"))).expect("read");
    if arm == "v9a_stream_t2" {
        let blocks = prepare_blocks(&data, k);
        let mut k9 = DemandFlKernel::<2, false>::default();
        let mut fb = Segmented::default();
        let mut bwt_buf = Vec::new();
        let mut dec_buf = Vec::new();
        let mut rs = RleCrcStream::new(k);
        let (nb, _) = run_block_arm_v9_stream(
            &blocks,
            &mut k9,
            &mut fb,
            &mut bwt_buf,
            &mut dec_buf,
            &mut rs,
            k,
        );
        std::hint::black_box(nb);
    } else {
        let out = decode_stream_arm(&arm, &data, k).expect("decode");
        std::hint::black_box(out.len());
    }
    println!("{corpus}\t{arm}\t{}", vm_hwm_kib());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage: demand-driven <check|census|block-bench|stream-bench|rss> <corpora_dir> [opts]"
        );
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let dir = PathBuf::from(&args[2]);
    let rest = &args[3..];
    match cmd {
        "check" => cmd_check(&dir),
        "census" => cmd_census(&dir),
        "block-bench" => cmd_bench(&dir, true, rest),
        "stream-bench" => cmd_bench(&dir, false, rest),
        "rss" => cmd_rss(&dir, rest),
        other => panic!("unknown subcommand: {other}"),
    }
}
