#![deny(unsafe_op_in_unsafe_fn)]
//! Standalone paid decoder composition probe:
//! `decoder-composition--avx2-rle2-collapsed-huff-mtf-open`.
//!
//! Evaluates two orthogonal front-end compositions over `#2391`'s physical-i9-validated
//! dense-anchor `V2_a32_k12_dual2inl` + `CO-L1RC` Open backend and `#2436`'s L3-bounded
//! zero-handover pool:
//! - **M1 (`bmi2-rle2-collapsed-huff-avx2-mtf`):** BMI2 RLE2-collapsing multi-symbol Huffman
//!   (`bmi2_rle2_huff`) + zero-`vzeroupper` XMM `k < 32` bijective MTF (`avx2_rle2_mtf`) + direct
//!   L1d `[u32; 512]` batch -> zero-`memset` `OutQ16` (`0 B` and `+934 KiB` modes) + zero-replay
//!   `ColumnDirect` non-Open routing.
//! - **M2 (`adaptive-lut-bijective-avx2-mtf-direct-outq`):** Compact BMI2 `B=10 K=3` Huffman
//!   (`compact_huff`) fixing `fused_huff`'s `3,064 insns / 1,150 %rsp` spill bloat + zero-`vzeroupper`
//!   XMM MTF (`zvu_mtf`, 0 hot `vzeroupper`s vs `V2MaximalSink`'s 22) + direct L1d `[u32; 512]`
//!   batch -> zero-`memset` `OutQ16` + zero-replay `ColumnDirect`.
//! - **M3 (`M3_hybrid_l3pool`):** Winning front-end composed with `#2436` L3-bounded zero-handover
//!   parallel pool (`pool.rs`).

pub mod avx2_rle2_mtf;
pub mod bmi2_rle2_huff;
pub mod compact_huff;
pub mod pipeline;
pub mod pool;
pub mod zvu_mtf;

#[cfg(test)]
mod tests {
    use crate::pipeline::{decode_seq_sink, ArmKind, ARMS};
    use crate::pool::decode_parallel_sink;
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_cross_chunk_run_fixture, build_false_magic_stream,
        build_malformed_cases, build_multistream_fixture, bzip2_compress,
    };
    use mibz2::ErrorKind;
    use std::io::Read;

    fn decode_reference(bz2: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut rdr = mibz2::BzReader::new(bz2);
        let mut out = Vec::new();
        match rdr.read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                if let Some(inner) = e.get_ref().and_then(|e| e.downcast_ref::<mibz2::Error>()) {
                    Err(inner.kind.clone())
                } else {
                    Err(ErrorKind::Truncated)
                }
            }
        }
    }

    fn verify_all_arms(bz2: &[u8], expected: &[u8]) {
        for &(name, arm) in ARMS {
            let mut got = Vec::new();
            decode_seq_sink(bz2, arm, false, |s| got.extend_from_slice(s))
                .unwrap_or_else(|e| panic!("1T arm {name} failed: {e:?}"));
            assert_eq!(got, expected, "1T arm {name} output mismatch");

            let mut got2 = Vec::new();
            decode_parallel_sink(bz2, 2, arm, false, |s| got2.extend_from_slice(s))
                .unwrap_or_else(|e| panic!("2T arm {name} failed: {e:?}"));
            assert_eq!(got2, expected, "2T arm {name} output mismatch");
        }
    }

    #[test]
    fn exact_empty_onebyte_and_runs() {
        verify_all_arms(&bzip2_compress(b"", 1), b"");
        verify_all_arms(&bzip2_compress(b"A", 1), b"A");
        verify_all_arms(
            &bzip2_compress(&vec![b'Z'; 100_000], 1),
            &vec![b'Z'; 100_000],
        );
        verify_all_arms(&bzip2_compress(&vec![0u8; 300_000], 9), &vec![0u8; 300_000]);
    }

    #[test]
    fn exact_alpha258_and_cross_chunk_runs() {
        let (raw_a, bz2_a) = build_alpha258_fixture();
        verify_all_arms(&bz2_a, &raw_a);

        let (raw_r, bz2_r) = build_cross_chunk_run_fixture();
        verify_all_arms(&bz2_r, &raw_r);
    }

    #[test]
    fn exact_open_and_chimeric_and_rle1_boundaries() {
        let mut data = Vec::with_capacity(220_000);
        for i in 0..3500usize {
            data.extend_from_slice(b"{\"id\":\"Q");
            data.extend_from_slice(format!("{:06}", i % 97).as_bytes());
            data.extend_from_slice(b"\",\"val\":\"aaaa");
            if i % 5 == 0 {
                data.push(b'a');
                data.push(b'a');
            }
            data.extend_from_slice(b"\"}\n");
        }
        let mut x = 0x1234_5678u32;
        for _ in 0..40_000 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            data.push((x >> 24) as u8);
        }
        let bz2 = bzip2_compress(&data, 9);
        verify_all_arms(&bz2, &data);
    }

    #[test]
    fn exact_multistream_and_planted_false_magic() {
        let (raw_m, bz2_m) = build_multistream_fixture();
        verify_all_arms(&bz2_m, &raw_m);

        let (raw_f, bz2_f) = build_false_magic_stream();
        verify_all_arms(&bz2_f, &raw_f);
    }

    #[test]
    fn exact_avx2_bmi2_vs_portable_scalar_differential_parity() {
        let (raw_a, bz2_a) = build_alpha258_fixture();
        let (raw_r, bz2_r) = build_cross_chunk_run_fixture();
        let (raw_m, bz2_m) = build_multistream_fixture();

        // Also build an Open-regime stream and a high-entropy all-256-byte stream to exercise
        // both `nn < 32`, `32 <= nn < 48`, `48 <= nn < 64`, `nn >= 64`, and `nn == 255`.
        let mut open_raw = Vec::with_capacity(250_000);
        for i in 0..4000usize {
            open_raw.extend_from_slice(
                format!(
                    "{{\"id\":\"Q{:06}\",\"label\":\"entity_{:03}\"}}\n",
                    i,
                    i % 53
                )
                .as_bytes(),
            );
        }
        let open_bz2 = bzip2_compress(&open_raw, 9);

        let fixtures: &[(&str, &[u8], &[u8])] = &[
            ("alpha258", &bz2_a, &raw_a),
            ("cross_chunk_runs", &bz2_r, &raw_r),
            ("multistream", &bz2_m, &raw_m),
            ("open_json", &open_bz2, &open_raw),
        ];

        let simd_arms = [
            ("M1_rle2_avx2_vec", ArmKind::M1Rle2Avx2Vec),
            ("M1_rle2_avx2_direct", ArmKind::M1Rle2Avx2Direct),
            ("M1_rle2_avx2_direct_hot", ArmKind::M1Rle2Avx2DirectHot),
            ("M2_k3_zvu_direct_0b", ArmKind::M2K3ZvuDirect0b),
            ("M2_k3_zvu_direct_hot", ArmKind::M2K3ZvuDirectHot),
        ];

        for &(fname, bz2, expected) in fixtures {
            for &(aname, arm) in &simd_arms {
                let mut simd_out = Vec::new();
                decode_seq_sink(bz2, arm, false, |s| simd_out.extend_from_slice(s))
                    .unwrap_or_else(|e| panic!("SIMD {aname} on {fname}: {e:?}"));

                let mut scalar_out = Vec::new();
                decode_seq_sink(bz2, arm, true, |s| scalar_out.extend_from_slice(s))
                    .unwrap_or_else(|e| panic!("Scalar {aname} on {fname}: {e:?}"));

                assert_eq!(simd_out, expected, "SIMD {aname} != expected on {fname}");
                assert_eq!(
                    scalar_out, expected,
                    "Scalar {aname} != expected on {fname}"
                );
                assert_eq!(
                    simd_out, scalar_out,
                    "SIMD != Scalar for {aname} on {fname}"
                );
            }
        }
    }

    #[test]
    fn exact_malformed_input_errorkind_parity() {
        let mut cases = build_malformed_cases();
        let valid = bzip2_compress(&b"hello world! ".repeat(500), 1);
        let mut bad_huff = valid.clone();
        let mid = (bad_huff.len() * 2) / 3;
        for b in &mut bad_huff[mid..mid + 8] {
            *b ^= 0xAA;
        }
        cases.push(("corrupted_huffman_body", bad_huff));
        assert!(cases.len() >= 14, "expected >= 14 malformed cases");
        for (label, bad) in cases {
            let want = decode_reference(&bad);
            assert!(want.is_err(), "reference unexpectedly accepted {label}");
            let want_err = want.unwrap_err();
            for &(name, arm) in ARMS {
                if matches!(arm, ArmKind::Ship) {
                    continue;
                }
                let mut sink_buf = Vec::new();
                let got_1t = decode_seq_sink(&bad, arm, false, |s| sink_buf.extend_from_slice(s));
                assert_eq!(
                    got_1t.err(),
                    Some(want_err.clone()),
                    "1T malformed ErrorKind mismatch on {label} for arm {name}"
                );
                sink_buf.clear();
                let got_2t =
                    decode_parallel_sink(&bad, 2, arm, false, |s| sink_buf.extend_from_slice(s));
                assert_eq!(
                    got_2t.err(),
                    Some(want_err.clone()),
                    "2T malformed ErrorKind mismatch on {label} for arm {name}"
                );
            }
        }
    }
}
