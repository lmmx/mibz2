#![forbid(unsafe_code)]

pub mod adversarial;
pub mod bits_local;
pub mod cert;
pub mod decoder;
pub mod finder;
pub mod huff_cert;
pub mod stats;

#[cfg(test)]
mod tests {
    use super::adversarial::{
        build_early_eob_adversarial_stream, build_false_magic_stream, build_malformed_cases,
        build_multistream_mixed,
    };
    use super::cert::{JumpScout, ScoutOutput};
    use super::decoder::{decode_js_slice, decode_js_stream, JsConfig};
    use super::finder::{find_all_magics_f4, find_all_magics_reference};
    use mibz2::block::BLOCK_MAGIC;
    use mibz2::Kernels;
    use std::io::Cursor;

    #[test]
    fn finder_matches_bit_reference_exhaustively() {
        let mut buf = vec![0xA5u8; 96];
        // Plant BLOCK_MAGIC at every bit shift 0..8 and multiple alignments.
        for shift in 0..8usize {
            buf.fill(0x5Au8);
            let bit_pos = 32 + shift;
            for i in 0..48 {
                let b = ((BLOCK_MAGIC >> (47 - i)) & 1) as u8;
                let idx = bit_pos + i;
                if b == 1 {
                    buf[idx / 8] |= 1 << (7 - (idx % 8));
                } else {
                    buf[idx / 8] &= !(1 << (7 - (idx % 8)));
                }
            }
            let ref_hits = find_all_magics_reference(&buf);
            let (f4_hits, _, _) = find_all_magics_f4(&buf);
            assert_eq!(f4_hits, ref_hits, "shift {shift}");
            assert!(f4_hits.iter().any(|h| h.bit == bit_pos as u64));
        }
    }

    #[test]
    fn exactness_on_false_magic_early_eob_and_multistream() {
        let streams = [
            ("false_magic", build_false_magic_stream()),
            ("early_eob", build_early_eob_adversarial_stream()),
            ("multistream", build_multistream_mixed()),
        ];
        for (name, data) in &streams {
            let expected = mibz2::decode(data).expect(name);
            for w in [1usize, 2, 4] {
                let mut out_pull = Vec::new();
                let t_pull = decode_js_slice(
                    data,
                    JsConfig::js_pull(w),
                    Kernels::detect(),
                    |c| out_pull.extend_from_slice(c),
                )
                .unwrap_or_else(|e| panic!("{name} JS_Pull w={w}: {e:?}"));
                assert_eq!(out_pull, expected, "{name} JS_Pull w={w}");

                let mut out_raw = Vec::new();
                let _t_raw = decode_js_slice(
                    data,
                    JsConfig::js_raw_h(w),
                    Kernels::detect(),
                    |c| out_raw.extend_from_slice(c),
                )
                .unwrap_or_else(|e| panic!("{name} JS_RawH w={w}: {e:?}"));
                assert_eq!(out_raw, expected, "{name} JS_RawH w={w}");

                let mut out_stream = Vec::new();
                let _t_st = decode_js_stream(
                    Cursor::new(data.as_slice()),
                    JsConfig::js_pull(w),
                    Kernels::detect(),
                    |c| out_stream.extend_from_slice(c),
                )
                .unwrap_or_else(|e| panic!("{name} JS_Stream w={w}: {e:?}"));
                assert_eq!(out_stream, expected, "{name} JS_Stream w={w}");

                if *name == "early_eob" && w >= 1 {
                    // Verify JumpScout actually had to recover on early_eob!
                    assert!(
                        t_pull.blocks_decoded == 12,
                        "expected 12 blocks on early_eob, got {}",
                        t_pull.blocks_decoded
                    );
                }
            }
        }
    }

    #[test]
    fn malformed_input_parity_18_cases() {
        for (label, bytes) in build_malformed_cases() {
            let want = mibz2::decode_parallel(&bytes, 2)
                .expect_err(&format!("{label}: mibz2 should reject"));
            for w in [1usize, 2] {
                let got_pull = decode_js_slice(
                    &bytes,
                    JsConfig::js_pull(w),
                    Kernels::detect(),
                    |_| {},
                )
                .expect_err(&format!("{label} JS_Pull w={w} should reject"));
                assert_eq!(got_pull, want, "{label} JS_Pull w={w}");

                let got_raw = decode_js_slice(
                    &bytes,
                    JsConfig::js_raw_h(w),
                    Kernels::detect(),
                    |_| {},
                )
                .expect_err(&format!("{label} JS_RawH w={w} should reject"));
                assert_eq!(got_raw, want, "{label} JS_RawH w={w}");

                let got_stream = decode_js_stream(
                    Cursor::new(bytes.as_slice()),
                    JsConfig::js_pull(w),
                    Kernels::detect(),
                    |_| {},
                )
                .expect_err(&format!("{label} JS_Stream w={w} should reject"));
                assert_eq!(
                    got_stream.kind,
                    want.kind,
                    "{label} JS_Stream w={w} kind mismatch (got {got_stream:?} vs {want:?})"
                );
            }
        }
    }

    #[test]
    fn scout_prefilters_false_magics() {
        let data = build_false_magic_stream();
        let mut scout = JumpScout::new(true, true);
        let mut cur = Some((32u64, 9u32));
        let mut blocks = 0usize;
        while let Some((bit, level)) = cur {
            match scout.scout_at(&data, bit, level) {
                ScoutOutput::Block { next_hit, .. } => {
                    blocks += 1;
                    cur = next_hit.map(|h| (h.bit, level));
                }
                ScoutOutput::StreamEnd { next_stream, .. } => {
                    cur = next_stream;
                }
                ScoutOutput::Error(k) => panic!("unexpected scout error {k:?}"),
            }
        }
        assert_eq!(blocks, 10);
        assert!(scout.stats.false_hits_prefiltered >= 1);
    }
}
