#![forbid(unsafe_code)]
//! Interleaved-binary correction cell for the matched production `OpenCells` `C0/E0/E/g`
//! valuation of `top_3gram_flat_c32_1lane`.
//!
//! Frozen pre-data protocol: `protocol.md` beside this crate. Timing arms are copied unchanged
//! from `eeb0fa4e:research/permutation-valuation-probes/2026-12-02-opencells-price/src/main.rs`;
//! this copy adds `export` (exactness extraction) and `mem` (full memory boundary).
//! Uses `mibz2::bwt::OpenCells` directly (with optional `--features ideal-construction` for
//! `#1943` `PhaseStats`), plus the exact `construct_v2_back_trie_mlp4` and
//! `consume_flat_c32_1lane` implementations from `bab8ae27`.
//!
//! Usage:
//!   opencells-price build-wikidata OUT.bz2 WINDOW0.bin [WINDOW1.bin ...]
//!   opencells-price bench WIKIDATA.bz2 [--repeats 7] [--raw-tsv PATH]
//!   opencells-price export WIKIDATA.bz2 OUTDIR
//!   opencells-price mem WIKIDATA.bz2 ARM

#[path = "../../../permutation-constructor-probes/top3gram-flat-c32/src/open_core.rs"]
mod open_core;

#[path = "../../../permutation-constructor-probes/top3gram-flat-c32/src/constructors.rs"]
mod constructors;

use constructors::{
    construct_v2_back_trie_mlp4, consume_flat_c32_1lane, ConstructScratch, FlatSpanMap,
};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{build, walk, InverseBwt, OpenCells, TVector};
use mibz2::{decode_block, decode_with, mtf, runs, Kernels, Scratch};
use open_core::open_cap;
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXPECTED_PRIMARY_BLOCKS: usize = 233;
const EXPECTED_HELDOUT_BLOCKS: usize = 116;
const EXPECTED_HELDOUT_BYTES: usize = 104_398_845;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    buf: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        if n == 0 {
            return;
        }
        let mask = if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
        self.buf = (self.buf << n) | (val & mask);
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.bytes.push((self.buf >> self.bits) as u8);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.buf << (8 - self.bits)) as u8);
        }
        self.bytes
    }
}

fn copy_bits(w: &mut BitWriter, data: &[u8], start: u64, end: u64) {
    let mut br = Bits::at(data, start);
    let mut left = end - start;
    while left > 0 {
        let n = left.min(32) as u32;
        w.put(u64::from(br.bits(n)), n);
        left -= u64::from(n);
    }
}

fn build_wikidata(out_path: &str, window_paths: &[String]) {
    let mut combined = Vec::new();
    let k = Kernels::detect();
    let mut total_blocks = 0usize;
    for path in window_paths {
        let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (u64::from(br.bits(24)) << 24) | u64::from(br.bits(24)) == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            continue;
        };
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    want.clear();
                    let crc = decode_block(&b, k, &mut scratch, &mut want)
                        .unwrap_or_else(|e| panic!("{path}: block at bit {bit}: {e}"));
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = u32::from(l - b'0');
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((e, _)) => panic!("{path}: at bit {bit}: {e}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(u64::from(c), 8);
        }
        for &(s, e, _) in &blocks {
            copy_bits(&mut w, &data, s, e);
        }
        w.put(0x1772_4538_5090, 48);
        w.put(u64::from(mibz2::combine(blocks.iter().map(|b| b.2))), 32);
        let stream = w.finish();
        // Verify stream decodes cleanly via mibz2 default decoder
        let decoded =
            decode_with::<OpenCells>(&stream, k).unwrap_or_else(|e| panic!("verify {path}: {e}"));
        black_box(decoded.len());
        combined.extend_from_slice(&stream);
        total_blocks += blocks.len();
    }
    std::fs::write(out_path, &combined).unwrap_or_else(|e| panic!("write {out_path}: {e}"));
    eprintln!(
        "built {out_path}: {} bytes, {total_blocks} blocks from {} windows",
        combined.len(),
        window_paths.len()
    );
}

struct BlockData {
    runs: runs::Runs,
    records: Vec<u16>,
    n: usize,
    p: u32,
    walked: Vec<u8>,
    bit_start: u64,
    bit_end: u64,
    crc: u32,
}

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

fn load_heldout_wikidata(path: &str) -> (Vec<BlockData>, Vec<u8>, Vec<u8>) {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let k = Kernels::detect();
    let mut primary: Vec<BlockData> = Vec::new();
    let mut total_blocks = 0usize;
    let mut scratch: Scratch = Scratch::default();
    let mut decoded_block = Vec::new();
    let mut l_col = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut syms = Vec::new();

    let mut pos = 0usize;
    while pos < data.len() {
        assert!(
            pos + 4 <= data.len() && &data[pos..pos + 3] == b"BZh",
            "expected BZh header at byte {pos}"
        );
        let level = u32::from(data[pos + 3] - b'0');
        let mut bit = (pos as u64 + 4) * 8;
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms).expect("read_item");
            let end = br.bit_pos();
            match item {
                Item::Block(b) => {
                    total_blocks += 1;
                    decoded_block.clear();
                    let crc = decode_block(&b, k, &mut scratch, &mut decoded_block)
                        .expect("decode_block");
                    let n = mtf::mtf(&b, &mut l_col, &mut counts, k).expect("mtf");
                    let records = records_of(&l_col[..n]);
                    let admitted = open_cap(records.len(), n, b.orig_ptr, false).is_some();
                    if admitted {
                        let mut blk_runs = runs::Runs::default();
                        let n_runs = runs::front(&b, &mut blk_runs, k).expect("runs::front");
                        assert_eq!(n, n_runs);
                        let mut walked = Vec::with_capacity(n);
                        if primary.len() >= TRAIN_SPLIT_BLOCKS {
                            build(&l_col[..n], &counts, &mut tv);
                            walk(&tv, b.orig_ptr, &mut walked);
                        }
                        primary.push(BlockData {
                            runs: blk_runs,
                            records,
                            n,
                            p: b.orig_ptr,
                            walked,
                            bit_start: bit,
                            bit_end: end,
                            crc,
                        });
                    }
                    syms = b.syms;
                    bit = end;
                }
                Item::End(_) => {
                    pos = end.div_ceil(8) as usize;
                    syms = Vec::new();
                    break;
                }
            }
        }
    }

    assert_eq!(total_blocks, 431, "expected 431 canonical wikidata blocks");
    assert_eq!(
        primary.len(),
        EXPECTED_PRIMARY_BLOCKS,
        "expected 233 primary Open-admitted blocks"
    );
    let heldout: Vec<BlockData> = primary.into_iter().skip(TRAIN_SPLIT_BLOCKS).collect();
    assert_eq!(heldout.len(), EXPECTED_HELDOUT_BLOCKS);
    let total_n: usize = heldout.iter().map(|b| b.n).sum();
    assert_eq!(total_n, EXPECTED_HELDOUT_BYTES);

    // Pack the exact 116 held-out blocks into one valid BZh9 stream
    let mut w = BitWriter::default();
    for &c in b"BZh9" {
        w.put(u64::from(c), 8);
    }
    for blk in &heldout {
        copy_bits(&mut w, &data, blk.bit_start, blk.bit_end);
    }
    w.put(0x1772_4538_5090, 48);
    w.put(u64::from(mibz2::combine(heldout.iter().map(|b| b.crc))), 32);
    let heldout_bz2 = w.finish();

    // Expected whole-stream decoded bytes via reference bwt::walk + RLE1
    // (decoded by mibz2::decode_with::<mibz2::bwt::Segmented> as independent reference)
    let expected_stream_out =
        decode_with::<mibz2::bwt::Segmented>(&heldout_bz2, k).expect("segmented reference decode");

    (heldout, heldout_bz2, expected_stream_out)
}

fn flush_cache(buf: &mut [u8], tag: u8) {
    let mut acc = 0u64;
    for chunk in buf.as_chunks_mut::<64>().0 {
        chunk[0] = chunk[0].wrapping_add(tag);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    black_box(acc);
}

#[derive(Clone, Copy, Default)]
struct PhaseSample {
    construct_admitted: u64,
    construct_refused: u64,
    walk_lanes: u64,
    walk_fallback: u64,
    c0_ms: f64,
    e0_ms: f64,
    e0_lanes_ms: f64,
    e0_fallback_ms: f64,
}

#[cfg(feature = "ideal-construction")]
fn reset_phase() {
    mibz2::ideal::construction::set_mode(mibz2::ideal::Mode::Real);
    mibz2::ideal::construction::reset_phase_stats();
}

#[cfg(not(feature = "ideal-construction"))]
fn reset_phase() {}

#[cfg(feature = "ideal-construction")]
fn take_phase() -> PhaseSample {
    let ps = mibz2::ideal::construction::take_phase_stats();
    PhaseSample {
        construct_admitted: ps.construct_admitted,
        construct_refused: ps.construct_refused,
        walk_lanes: ps.walk_lanes,
        walk_fallback: ps.walk_fallback,
        c0_ms: ps.construct_admitted_ns as f64 / 1e6,
        e0_ms: ps.walk_ns as f64 / 1e6,
        e0_lanes_ms: ps.walk_lanes_ns as f64 / 1e6,
        e0_fallback_ms: ps.walk_fallback_ns as f64 / 1e6,
    }
}

#[cfg(not(feature = "ideal-construction"))]
fn take_phase() -> PhaseSample {
    PhaseSample::default()
}

fn median(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let m = v.len();
    if m % 2 == 1 {
        v[m / 2]
    } else {
        0.5 * (v[m / 2 - 1] + v[m / 2])
    }
}

fn min_max(vals: &[f64]) -> (f64, f64) {
    let mut mn = f64::INFINITY;
    let mut mx = f64::NEG_INFINITY;
    for &x in vals {
        if x < mn {
            mn = x;
        }
        if x > mx {
            mx = x;
        }
    }
    (mn, mx)
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn run_bench(wikidata_path: &str, repeats: usize, raw_tsv: Option<&str>, build_label: &str) {
    let inst_mode = if cfg!(feature = "ideal-construction") {
        "ideal-construction"
    } else {
        "default-uninstrumented"
    };
    let k = Kernels::detect();
    let (heldout, heldout_bz2, expected_stream_out) = load_heldout_wikidata(wikidata_path);

    // -----------------------------------------------------------------------
    // 1. Mandatory exactness verification BEFORE any timing
    // -----------------------------------------------------------------------
    reset_phase();
    let stream_out = decode_with::<OpenCells>(&heldout_bz2, k).expect("OpenCells stream decode");
    let stream_ps = take_phase();
    assert_eq!(
        stream_out, expected_stream_out,
        "prod_stream_open output mismatch vs Segmented reference"
    );
    if cfg!(feature = "ideal-construction") {
        assert_eq!(stream_ps.construct_admitted, EXPECTED_HELDOUT_BLOCKS as u64);
        assert_eq!(stream_ps.construct_refused, 0);
        assert_eq!(
            stream_ps.walk_lanes + stream_ps.walk_fallback,
            EXPECTED_HELDOUT_BLOCKS as u64
        );
    }

    let mut open_inv = OpenCells::default();
    let mut out_buf = vec![0xA5u8; 900_000];
    reset_phase();
    for (i, blk) in heldout.iter().enumerate() {
        out_buf.resize(blk.n, 0xA5);
        out_buf.fill(0xA5);
        let ok = open_inv.invert_runs(&blk.runs, blk.n, blk.p, &mut out_buf, k);
        assert!(
            ok,
            "prod_block_open invert_runs returned false on block {i}"
        );
        assert_eq!(
            &out_buf[..blk.n],
            &blk.walked[..],
            "prod_block_open mismatch on block {i}"
        );
    }
    let blk_ps = take_phase();
    if cfg!(feature = "ideal-construction") {
        assert_eq!(blk_ps.construct_admitted, EXPECTED_HELDOUT_BLOCKS as u64);
        assert_eq!(blk_ps.construct_refused, 0);
        assert_eq!(
            blk_ps.walk_lanes + blk_ps.walk_fallback,
            EXPECTED_HELDOUT_BLOCKS as u64
        );
    }

    // Build prebuilt FlatSpanMap representations and verify exactness on all 116 blocks
    let mut prebuilt_maps: Vec<FlatSpanMap> = Vec::with_capacity(heldout.len());
    let mut scratch = ConstructScratch::default();
    let mut total_persistent_bytes: usize = 0;
    let mut max_peak_scratch_bytes: usize = 0;
    let mut total_visits: u64 = 0;
    for (i, blk) in heldout.iter().enumerate() {
        let mut map = FlatSpanMap::default();
        let st =
            construct_v2_back_trie_mlp4(&blk.records, blk.n, blk.p, true, &mut scratch, &mut map)
                .unwrap_or_else(|e| panic!("construct_v2 failed on block {i}: {e}"));
        assert!(
            !st.declined,
            "unexpected density guard decline on block {i}"
        );
        assert!(map.extra.is_empty(), "unexpected wide block {i}");
        total_persistent_bytes += map.total_bytes();
        max_peak_scratch_bytes = max_peak_scratch_bytes.max(st.peak_scratch_bytes);
        let (vis, _, _, _) = map.orbit_metrics();
        total_visits += vis;

        out_buf.resize(blk.n, 0xA5);
        out_buf.fill(0xA5);
        consume_flat_c32_1lane(&map, &mut out_buf);
        assert_eq!(
            &out_buf[..blk.n],
            &blk.walked[..],
            "top_3gram_flat_c32_1lane mismatch on block {i}"
        );
        prebuilt_maps.push(map);
    }

    eprintln!(
        "EXACTNESS PASS ({build_label}/{inst_mode}): 116/116 blocks, stream_bytes={} (fnv1a={:016x}), \
         construct_admitted={} walk_lanes={} walk_fallback={}, top3gram_persistent_B={} peak_scratch_B={} visits={}",
        expected_stream_out.len(),
        fnv1a64(&expected_stream_out),
        blk_ps.construct_admitted,
        blk_ps.walk_lanes,
        blk_ps.walk_fallback,
        total_persistent_bytes,
        max_peak_scratch_bytes,
        total_visits
    );

    // -----------------------------------------------------------------------
    // 2. Interleaved order-reversed timing: WARM and EVICT64
    // -----------------------------------------------------------------------
    let mut tsv_file = raw_tsv.map(|p| {
        let mut f = File::create(p).unwrap_or_else(|e| panic!("create {p}: {e}"));
        writeln!(
            f,
            "build\tinstrumentation\tregime\trepeat\tarm\twall_ms\tC_ms\tE_ms\tE_lanes_ms\tE_fallback_ms\tadmitted\trefused\twalk_lanes\twalk_fallback\tpersistent_B\tpeak_scratch_B"
        )
        .unwrap();
        f
    });

    let mut flush_buf = vec![0u8; FLUSH_BYTES];
    let mut online_map = FlatSpanMap::default();
    let arm_names = [
        "prod_stream_open",
        "prod_block_open",
        "prebuilt_top3gram_flat_c32_1lane",
        "online_top3gram_flat_c32_v2",
    ];

    for regime in ["WARM", "EVICT64"] {
        // Untimed warm-up pass for WARM regime
        if regime == "WARM" {
            let d = decode_with::<OpenCells>(&heldout_bz2, k).unwrap();
            black_box(d.len());
            for (blk, map) in heldout.iter().zip(prebuilt_maps.iter()) {
                let _ = open_inv.invert_runs(&blk.runs, blk.n, blk.p, &mut out_buf, k);
                consume_flat_c32_1lane(map, &mut out_buf);
            }
            black_box(&out_buf);
        }

        type ArmSample = (f64, f64, f64, f64, f64);
        let mut samples: [Vec<ArmSample>; 4] = Default::default();
        for rep in 0..repeats {
            let order: [usize; 4] = if rep % 2 == 0 {
                [0, 1, 2, 3]
            } else {
                [3, 2, 1, 0]
            };
            for &arm_idx in &order {
                if regime == "EVICT64" {
                    flush_cache(&mut flush_buf, (rep * 7 + arm_idx) as u8);
                }
                match arm_idx {
                    0 => {
                        // prod_stream_open
                        reset_phase();
                        let t0 = Instant::now();
                        let out = decode_with::<OpenCells>(&heldout_bz2, k).unwrap();
                        let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
                        let ps = take_phase();
                        assert_eq!(out.len(), expected_stream_out.len());
                        if cfg!(feature = "ideal-construction") {
                            assert_eq!(ps.construct_admitted, EXPECTED_HELDOUT_BLOCKS as u64);
                            assert_eq!(ps.construct_refused, 0);
                            assert_eq!(
                                ps.walk_lanes + ps.walk_fallback,
                                EXPECTED_HELDOUT_BLOCKS as u64
                            );
                        }
                        samples[0].push((
                            wall_ms,
                            ps.c0_ms,
                            ps.e0_ms,
                            ps.e0_lanes_ms,
                            ps.e0_fallback_ms,
                        ));
                        if let Some(f) = tsv_file.as_mut() {
                            writeln!(
                                f,
                                "{build_label}\t{inst_mode}\t{regime}\t{rep}\t{}\t{wall_ms:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t0\t0",
                                arm_names[0],
                                ps.c0_ms,
                                ps.e0_ms,
                                ps.e0_lanes_ms,
                                ps.e0_fallback_ms,
                                ps.construct_admitted,
                                ps.construct_refused,
                                ps.walk_lanes,
                                ps.walk_fallback
                            )
                            .unwrap();
                        }
                    }
                    1 => {
                        // prod_block_open
                        reset_phase();
                        let t0 = Instant::now();
                        for blk in &heldout {
                            let ok = open_inv.invert_runs(&blk.runs, blk.n, blk.p, &mut out_buf, k);
                            debug_assert!(ok);
                            black_box(&out_buf[..blk.n]);
                        }
                        let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
                        let ps = take_phase();
                        if cfg!(feature = "ideal-construction") {
                            assert_eq!(ps.construct_admitted, EXPECTED_HELDOUT_BLOCKS as u64);
                            assert_eq!(ps.construct_refused, 0);
                            assert_eq!(
                                ps.walk_lanes + ps.walk_fallback,
                                EXPECTED_HELDOUT_BLOCKS as u64
                            );
                        }
                        samples[1].push((
                            wall_ms,
                            ps.c0_ms,
                            ps.e0_ms,
                            ps.e0_lanes_ms,
                            ps.e0_fallback_ms,
                        ));
                        if let Some(f) = tsv_file.as_mut() {
                            writeln!(
                                f,
                                "{build_label}\t{inst_mode}\t{regime}\t{rep}\t{}\t{wall_ms:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t0\t0",
                                arm_names[1],
                                ps.c0_ms,
                                ps.e0_ms,
                                ps.e0_lanes_ms,
                                ps.e0_fallback_ms,
                                ps.construct_admitted,
                                ps.construct_refused,
                                ps.walk_lanes,
                                ps.walk_fallback
                            )
                            .unwrap();
                        }
                    }
                    2 => {
                        // prebuilt_top3gram_flat_c32_1lane
                        let t0 = Instant::now();
                        for map in &prebuilt_maps {
                            consume_flat_c32_1lane(map, &mut out_buf);
                            black_box(&out_buf[..map.n]);
                        }
                        let e_ms = t0.elapsed().as_secs_f64() * 1e3;
                        samples[2].push((e_ms, 0.0, e_ms, 0.0, 0.0));
                        if let Some(f) = tsv_file.as_mut() {
                            writeln!(
                                f,
                                "{build_label}\t{inst_mode}\t{regime}\t{rep}\t{}\t{e_ms:.4}\t0.0000\t{e_ms:.4}\t0.0000\t0.0000\t116\t0\t0\t0\t{total_persistent_bytes}\t0",
                                arm_names[2]
                            )
                            .unwrap();
                        }
                    }
                    3 => {
                        // online_top3gram_flat_c32_v2
                        let mut c_ns = 0u128;
                        let mut e_ns = 0u128;
                        let mut rep_peak = 0usize;
                        let t_all = Instant::now();
                        for blk in &heldout {
                            let tc = Instant::now();
                            let st = construct_v2_back_trie_mlp4(
                                &blk.records,
                                blk.n,
                                blk.p,
                                true,
                                &mut scratch,
                                &mut online_map,
                            )
                            .unwrap();
                            c_ns += tc.elapsed().as_nanos();
                            rep_peak = rep_peak.max(st.peak_scratch_bytes);
                            let te = Instant::now();
                            consume_flat_c32_1lane(&online_map, &mut out_buf);
                            e_ns += te.elapsed().as_nanos();
                            black_box(&out_buf[..blk.n]);
                        }
                        let wall_ms = t_all.elapsed().as_secs_f64() * 1e3;
                        let c_ms = c_ns as f64 / 1e6;
                        let e_ms = e_ns as f64 / 1e6;
                        samples[3].push((wall_ms, c_ms, e_ms, 0.0, 0.0));
                        if let Some(f) = tsv_file.as_mut() {
                            writeln!(
                                f,
                                "{build_label}\t{inst_mode}\t{regime}\t{rep}\t{}\t{wall_ms:.4}\t{c_ms:.4}\t{e_ms:.4}\t0.0000\t0.0000\t116\t0\t0\t0\t{total_persistent_bytes}\t{rep_peak}",
                                arm_names[3]
                            )
                            .unwrap();
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }

        // Print summary for this regime
        println!(
            "\n=== {build_label} / {inst_mode} / {regime} ({repeats} interleaved repeats) ==="
        );
        let st_walls: Vec<f64> = samples[0].iter().map(|x| x.0).collect();
        let bl_walls: Vec<f64> = samples[1].iter().map(|x| x.0).collect();
        let (st_mn, st_mx) = min_max(&st_walls);
        let (bl_mn, bl_mx) = min_max(&bl_walls);
        let st_spread = st_mx / st_mn;
        let bl_spread = bl_mx / bl_mn;
        let valid = st_spread <= 1.25 && bl_spread <= 1.25;
        println!(
            "validity: {} (stream_spread={st_spread:.4}, block_spread={bl_spread:.4})",
            if valid { "VALID" } else { "VOID" }
        );
        for (idx, name) in arm_names.iter().enumerate() {
            let ws: Vec<f64> = samples[idx].iter().map(|x| x.0).collect();
            let cs: Vec<f64> = samples[idx].iter().map(|x| x.1).collect();
            let es: Vec<f64> = samples[idx].iter().map(|x| x.2).collect();
            let (mn, mx) = min_max(&ws);
            println!(
                "  {name:34} wall={:7.2} [{:7.2}..{:7.2}] (sp={:.4})  C={:7.2}  E={:7.2}",
                median(&ws),
                mn,
                mx,
                mx / mn,
                median(&cs),
                median(&es)
            );
        }
    }
}

fn proc_status_kib(field: &str) -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").expect("read /proc/self/status");
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix(field) {
            let v = rest.trim_start_matches(':').trim();
            return v
                .trim_end_matches("kB")
                .trim()
                .parse()
                .expect("status value");
        }
    }
    panic!("{field} missing from /proc/self/status");
}

/// Reset the kernel's peak-RSS watermark (VmHWM) to the current RSS (Linux >= 4.0).
fn reset_hwm() {
    std::fs::write("/proc/self/clear_refs", "5").expect("write /proc/self/clear_refs");
}

/// Writes the held-out stream and the production decode of it for an external libbzip2 /
/// SHA-256 comparison. Exactness checks of `run_bench` section 1 run first (via `bench` with
/// zero repeats is not possible, so the same assertions are repeated here).
fn run_export(wikidata_path: &str, out_dir: &str) {
    let k = Kernels::detect();
    let (heldout, heldout_bz2, expected_stream_out) = load_heldout_wikidata(wikidata_path);
    let stream_out = decode_with::<OpenCells>(&heldout_bz2, k).expect("OpenCells stream decode");
    assert_eq!(
        stream_out, expected_stream_out,
        "OpenCells vs Segmented stream mismatch"
    );
    let mut open_inv = OpenCells::default();
    let mut out_buf = vec![0xA5u8; 900_000];
    for (i, blk) in heldout.iter().enumerate() {
        out_buf.resize(blk.n, 0xA5);
        out_buf.fill(0xA5);
        assert!(open_inv.invert_runs(&blk.runs, blk.n, blk.p, &mut out_buf, k));
        assert_eq!(&out_buf[..blk.n], &blk.walked[..], "block {i}");
    }
    std::fs::create_dir_all(out_dir).expect("mkdir");
    std::fs::write(format!("{out_dir}/heldout116.bz2"), &heldout_bz2).expect("write bz2");
    std::fs::write(format!("{out_dir}/opencells_decoded.bin"), &stream_out).expect("write out");
    let rows: usize = heldout.iter().map(|b| b.n).sum();
    println!(
        "export: blocks={} bwt_rows={rows} decoded_bytes={} bz2_bytes={}",
        heldout.len(),
        stream_out.len(),
        heldout_bz2.len()
    );
}

/// Full memory boundary of one arm: kernel peak RSS (VmHWM) above the post-load RSS while the
/// arm processes all 116 blocks once, with every arm structure allocated inside the window.
fn run_mem(wikidata_path: &str, arm: &str) {
    let k = Kernels::detect();
    let (heldout, heldout_bz2, _expected) = load_heldout_wikidata(wikidata_path);
    let mut logical_peak = 0usize;
    let mut logical_persistent = 0usize;
    let rss0 = proc_status_kib("VmRSS");
    reset_hwm();
    let hwm0 = proc_status_kib("VmHWM");
    match arm {
        "prod_stream_open" => {
            let out = decode_with::<OpenCells>(&heldout_bz2, k).expect("decode");
            black_box(out.len());
            let hwm = proc_status_kib("VmHWM");
            drop(out);
            report_mem(arm, rss0, hwm0, hwm, 0, 0);
            return;
        }
        "prod_block_open" => {
            let mut open_inv = OpenCells::default();
            let mut out_buf: Vec<u8> = Vec::new();
            for blk in &heldout {
                out_buf.resize(blk.n, 0);
                assert!(open_inv.invert_runs(&blk.runs, blk.n, blk.p, &mut out_buf, k));
                black_box(&out_buf[..blk.n]);
            }
        }
        "prebuilt_top3gram_flat_c32_1lane" => {
            // All 116 maps resident (the prebuilt contract), built inside the window.
            let mut scratch = ConstructScratch::default();
            let mut maps: Vec<FlatSpanMap> = Vec::with_capacity(heldout.len());
            for blk in &heldout {
                let mut map = FlatSpanMap::default();
                construct_v2_back_trie_mlp4(
                    &blk.records,
                    blk.n,
                    blk.p,
                    true,
                    &mut scratch,
                    &mut map,
                )
                .expect("construct");
                logical_persistent += map.total_bytes();
                maps.push(map);
            }
            drop(scratch);
            // Consumption window only: maps resident, constructor scratch released.
            let rss1 = proc_status_kib("VmRSS");
            reset_hwm();
            let hwm1 = proc_status_kib("VmHWM");
            let mut out_buf: Vec<u8> = Vec::new();
            for map in &maps {
                out_buf.resize(map.n, 0);
                consume_flat_c32_1lane(map, &mut out_buf);
                black_box(&out_buf[..map.n]);
            }
            let hwm = proc_status_kib("VmHWM");
            report_mem(arm, rss0, hwm1, hwm, logical_persistent, 0);
            println!("mem\t{arm}.consume_window\trss_before_kib={rss1}");
            return;
        }
        "online_top3gram_flat_c32_v2" => {
            let mut scratch = ConstructScratch::default();
            let mut map = FlatSpanMap::default();
            let mut out_buf: Vec<u8> = Vec::new();
            for blk in &heldout {
                let st = construct_v2_back_trie_mlp4(
                    &blk.records,
                    blk.n,
                    blk.p,
                    true,
                    &mut scratch,
                    &mut map,
                )
                .expect("construct");
                logical_peak = logical_peak.max(st.peak_scratch_bytes);
                logical_persistent = logical_persistent.max(map.total_bytes());
                out_buf.resize(blk.n, 0);
                consume_flat_c32_1lane(&map, &mut out_buf);
                black_box(&out_buf[..blk.n]);
            }
        }
        other => panic!("unknown arm {other}"),
    }
    let hwm = proc_status_kib("VmHWM");
    report_mem(arm, rss0, hwm0, hwm, logical_persistent, logical_peak);
}

fn report_mem(arm: &str, rss0: u64, hwm0: u64, hwm: u64, persistent: usize, scratch: usize) {
    println!(
        "mem\t{arm}\trss_before_kib={rss0}\thwm_reset_kib={hwm0}\thwm_after_kib={hwm}\tpeak_increment_kib={}\tlogical_persistent_B={persistent}\tlogical_peak_scratch_B={scratch}",
        hwm.saturating_sub(hwm0)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage:\n  opencells-price build-wikidata OUT.bz2 W0.bin ...\n  opencells-price bench WIKIDATA.bz2 [--repeats 7] [--build-label baseline] [--raw-tsv PATH]");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "build-wikidata" => {
            build_wikidata(&args[2], &args[3..]);
        }
        "export" => run_export(&args[2], &args[3]),
        "mem" => run_mem(&args[2], &args[3]),
        "bench" => {
            let path = &args[2];
            let mut repeats = 7usize;
            let mut raw_tsv: Option<String> = None;
            let mut build_label = "baseline".to_string();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--repeats" => {
                        repeats = args[i + 1].parse().expect("repeats");
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--build-label" => {
                        build_label = args[i + 1].clone();
                        i += 2;
                    }
                    other => panic!("unknown arg {other}"),
                }
            }
            run_bench(path, repeats, raw_tsv.as_deref(), &build_label);
        }
        other => panic!("unknown subcommand {other}"),
    }
}
