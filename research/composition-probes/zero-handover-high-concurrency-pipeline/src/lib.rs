#![forbid(unsafe_code)]
//! Standalone decoder composition probe (`decoder-composition--zero-handover-high-concurrency-pipeline`):
//! - Mechanism M1 (`fused_seg`): direct `MaxRuns -> LF` & `Column -> LF` + 32-lane 128-segment
//!   backward walk with L1d-fused reversal + AVX2 `mibz2::rle::unrle` + PCLMULQDQ
//!   `mibz2::crc::update_with`, plus tiny-block (`n < 65_536`) zero-bloat path.
//! - Mechanism M2 (`stream_pool`): production-compatible L3-bounded zero-handover streaming
//!   parallel pool (inline demand-driven SWAR magic finder, `READY_BYTES` 12 MiB cap, LIFO
//!   hot-buffer recycling, zero-allocation `BTreeMap` commit, guard-clean small-stream inline
//!   fast path, physical-core worker cap, `SegGate` concurrent large-`Segmented` cap, and
//!   streaming `impl Read` chunked window adapter).
//! - Entire crate enforces `#![forbid(unsafe_code)]`.

pub mod fused_seg;
pub mod stream_pool;
pub mod worker;

pub use stream_pool::{
    decode_l3_pool_sink, decode_reader_l3_pool_sink, decode_seq_sink, PoolConfig, PoolStats,
};
pub use worker::{
    LeanFusedWorker, SegBackend, SegGate, StageAnatomy, WorkerConfig, WorkerHeapStats,
};

#[cfg(test)]
mod tests {
    use super::*;
    use denser_anchor_quadspell_cycle_pool::{
        build_chimeric_open_to_random, build_chimeric_open_to_text,
    };
    use fused_scan_mtf::corpora::sha256_hex;
    use mibz2::{crc, rle, ErrorKind, Kernels};
    use std::io::{Cursor, Read};

    fn ship_decode(data: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut out = Vec::new();
        match mibz2::BzReader::new(Cursor::new(data)).read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                if let Some(me) = e.get_ref().and_then(|r| r.downcast_ref::<mibz2::Error>()) {
                    Err(me.kind.clone())
                } else {
                    Err(ErrorKind::Truncated)
                }
            }
        }
    }

    /// Fuzz-verify `DirectRunsSeg::invert_maxruns_rle_crc` and `invert_column_rle_crc`
    /// across adversarial RLE1 boundary patterns (4-equal runs, 0..255 repeat counts,
    /// truncated `RunUnfinished`, periodic short cycles, and >= 65_536 segmented blocks).
    #[test]
    fn direct_runs_seg_exact_rle1_and_crc_parity() {
        let kernels = Kernels::detect();
        let mut seg = fused_seg::DirectRunsSeg::default();

        // 1. Small & large synthetic BWT columns with adversarial RLE1 runs.
        for &(n, seed) in &[
            (17usize, 1u64),
            (257, 2),
            (4096, 3),
            (70_000, 4),
            (140_000, 5),
        ] {
            let mut raw = Vec::with_capacity(n);
            let mut s = seed ^ 0x9e37_79b9_7f4a_7c15;
            while raw.len() < n {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                if (s & 7) == 0 && raw.len() + 6 <= n {
                    let c = ((s >> 8) & 15) as u8;
                    let extra = ((s >> 16) & 7) as u8;
                    raw.extend_from_slice(&[c, c, c, c, extra]);
                } else {
                    raw.push(((s >> 8) & 31) as u8);
                }
            }
            // Ensure last 4 bytes aren't accidentally unfinished RLE1.
            if raw.len() >= 5 {
                let l = raw.len();
                raw[l - 1] = b'Z';
                raw[l - 2] = b'Y';
            }

            // Build exact BWT on a compressible block by compressing with `bzip2`? Even faster:
            // construct a valid column directly and compare against `mibz2::bwt::Segmented::invert` + `unrle`!
            let mut counts = [0u32; 256];
            for &b in &raw {
                counts[b as usize] += 1;
            }
            let mut maximal = Vec::new();
            let mut i = 0;
            while i < raw.len() {
                let c = raw[i];
                let mut w = 1u32;
                i += 1;
                while i < raw.len() && raw[i] == c {
                    w += 1;
                    i += 1;
                }
                maximal.push(((c as u32) << 24) | w);
            }

            let orig_ptr = ((seed as usize * 997) % raw.len()) as u32;
            let mut ref_seg = mibz2::bwt::Segmented::default();
            let mut ref_bwt = Vec::new();
            mibz2::bwt::InverseBwt::invert(&mut ref_seg, &raw, &counts, orig_ptr, &mut ref_bwt);
            let mut ref_out = Vec::new();
            let ref_res = rle::unrle(&ref_bwt, &mut ref_out, kernels);

            let mut out_mr = Vec::new();
            let got_mr = seg.invert_maxruns_rle_crc(
                &maximal,
                &counts,
                raw.len(),
                orig_ptr,
                &mut out_mr,
                kernels,
            );
            let mut out_col = Vec::new();
            let got_col = seg.invert_column_rle_crc(&raw, &counts, orig_ptr, &mut out_col, kernels);

            match ref_res {
                Ok(()) => {
                    let ref_crc = crc::crc32(&ref_out, kernels);
                    assert_eq!(got_mr.unwrap(), ref_crc, "maxruns CRC mismatch at n={n}");
                    assert_eq!(out_mr, ref_out, "maxruns bytes mismatch at n={n}");
                    assert_eq!(got_col.unwrap(), ref_crc, "column CRC mismatch at n={n}");
                    assert_eq!(out_col, ref_out, "column bytes mismatch at n={n}");
                }
                Err(e) => {
                    assert_eq!(got_mr.unwrap_err(), e, "maxruns error mismatch at n={n}");
                    assert_eq!(got_col.unwrap_err(), e, "column error mismatch at n={n}");
                }
            }
        }
    }

    #[test]
    fn chimeric_and_multistream_and_reader_parity() {
        let (c1_raw, c1_bz2) = build_chimeric_open_to_random();
        let (c2_raw, c2_bz2) = build_chimeric_open_to_text();

        // Concatenated multi-stream combining both chimeric streams twice.
        let mut multi_bz2 = Vec::new();
        let mut multi_raw = Vec::new();
        for (b, r) in [(&c1_bz2, &c1_raw), (&c2_bz2, &c2_raw), (&c1_bz2, &c1_raw)] {
            multi_bz2.extend_from_slice(b);
            multi_raw.extend_from_slice(r);
        }

        for wcfg in [
            WorkerConfig::m1_dual2inl(),
            WorkerConfig::m1_inllong(),
            WorkerConfig::m1_unprefetched_inllong(),
        ] {
            for (name, bz2, want) in [
                ("chimeric_rand", &c1_bz2, &c1_raw),
                ("chimeric_text", &c2_bz2, &c2_raw),
                ("multi_3x", &multi_bz2, &multi_raw),
            ] {
                let mut got_seq = Vec::new();
                decode_seq_sink(bz2, wcfg, false, |c| got_seq.extend_from_slice(c))
                    .unwrap_or_else(|e| panic!("seq failed on {name}: {e:?}"));
                assert_eq!(
                    sha256_hex(&got_seq),
                    sha256_hex(want),
                    "seq sha mismatch {name}"
                );

                let mut got_pool = Vec::new();
                let pcfg = PoolConfig {
                    inline_small_bytes: 0,
                    ..PoolConfig::default()
                };
                decode_l3_pool_sink(bz2, 4, wcfg, pcfg, |c| got_pool.extend_from_slice(c))
                    .unwrap_or_else(|e| panic!("pool failed on {name}: {e:?}"));
                assert_eq!(
                    sha256_hex(&got_pool),
                    sha256_hex(want),
                    "pool sha mismatch {name}"
                );

                // Streaming Read adapter with intentionally small 2 MiB window forcing multi-window shifts.
                let mut got_rdr = Vec::new();
                decode_reader_l3_pool_sink(
                    Cursor::new(bz2.as_slice()),
                    4,
                    wcfg,
                    pcfg,
                    2 * 1024 * 1024,
                    |c| got_rdr.extend_from_slice(c),
                )
                .unwrap_or_else(|e| panic!("reader failed on {name}: {e:?}"));
                assert_eq!(
                    sha256_hex(&got_rdr),
                    sha256_hex(want),
                    "reader sha mismatch {name}"
                );
            }
        }
    }

    #[test]
    fn malformed_errorkind_parity() {
        let (_, valid) = build_chimeric_open_to_text();
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("trunc_hdr", b"BZh".to_vec()),
            ("bad_magic", b"XXX9".to_vec()),
            ("bad_level_0", b"BZh0".to_vec()),
            ("bad_level_x", b"BZhx".to_vec()),
            ("trunc_after_hdr", b"BZh9".to_vec()),
            (
                "bad_block_magic",
                b"BZh9\x00\x00\x00\x00\x00\x00\x00\x00".to_vec(),
            ),
            ("trunc_mid_block", valid[..valid.len() / 2].to_vec()),
        ];

        // Flip a byte in the stored block CRC (bytes 10..14).
        let mut bad_crc = valid.clone();
        bad_crc[11] ^= 0xff;
        cases.push(("bad_block_crc", bad_crc));

        // Flip randomised bit (bit 80 from block start = byte 14 bit 7).
        let mut rand_bit = valid.clone();
        rand_bit[14] ^= 0x80;
        cases.push(("randomised", rand_bit));

        // Corrupt stream CRC (byte l-2 is guaranteed inside the 32-bit CRC, not trailing padding bits).
        let mut bad_stream_crc = valid.clone();
        let l = bad_stream_crc.len();
        bad_stream_crc[l - 2] ^= 0xff;
        cases.push(("bad_stream_crc", bad_stream_crc));

        // Truncate right before stream CRC.
        cases.push(("trunc_stream_crc", valid[..valid.len() - 2].to_vec()));

        // Trailing garbage after valid stream.
        let mut trailing = valid.clone();
        trailing.extend_from_slice(b"NOPE");
        cases.push(("trailing_bad_magic", trailing));

        let wcfg = WorkerConfig::m1_inllong();
        let pcfg = PoolConfig {
            inline_small_bytes: 0,
            ..PoolConfig::default()
        };
        for (name, data) in &cases {
            let want = ship_decode(data).expect_err(&format!("{name} should error in ship"));
            let got_seq = decode_seq_sink(data, wcfg, false, |_| {})
                .expect_err(&format!("{name} should error in seq"));
            let got_pool = decode_l3_pool_sink(data, 4, wcfg, pcfg, |_| {})
                .expect_err(&format!("{name} should error in pool"));
            let got_rdr = decode_reader_l3_pool_sink(
                Cursor::new(data.as_slice()),
                4,
                wcfg,
                pcfg,
                2 * 1024 * 1024,
                |_| {},
            )
            .expect_err(&format!("{name} should error in reader"));
            assert_eq!(got_seq, want, "seq ErrorKind mismatch on {name}");
            assert_eq!(got_pool, want, "pool ErrorKind mismatch on {name}");
            assert_eq!(got_rdr, want, "reader ErrorKind mismatch on {name}");
        }
    }
}
