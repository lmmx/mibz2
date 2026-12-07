#![forbid(unsafe_code)]
//! `decoder-composition--zero-handover-header-routed-nonopen`:
//! Pre-Huffman bzip2 block-header routing (`header-mass-prehuff-nonopen-route`) composed with
//! an L3-bounded `cap8` + `SegGate` dual-route zero-handover pool
//! (`zero-handover-seggate-dual-route-pool`), curing physical i9 `#2422`'s `+47%` 1T / `+22%` 8T
//! `text` veto without regressing Wikidata Open blocks or parallel RSS.

pub mod header_route;
pub mod pool;
pub mod worker;

#[cfg(test)]
mod tests {
    use std::io::Read;

    use mibz2::{BzReader, ErrorKind};
    use zero_handover_high_concurrency_pipeline::stream_pool::PoolConfig;

    use crate::header_route::{
        classify_block_header, peek_header_features, HeaderRoute, RoutePolicy,
    };
    use crate::pool::{decode_dual_pool_sink, decode_seq_sink};
    use crate::worker::DualWorkerConfig;

    fn compress_bzip2_level(raw: &[u8], level: u8) -> Vec<u8> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new("bzip2")
            .arg(format!("-{level}"))
            .arg("-c")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn bzip2");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(raw)
            .expect("write bzip2 stdin");
        let out = child.wait_with_output().expect("wait bzip2");
        assert!(out.status.success(), "bzip2 exited with {:?}", out.status);
        out.stdout
    }

    fn ref_decode(data: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut r = BzReader::new(data);
        let mut out = Vec::new();
        match r.read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                let inner = e
                    .into_inner()
                    .and_then(|b| b.downcast::<mibz2::Error>().ok())
                    .map(|e| e.kind)
                    .unwrap_or(ErrorKind::Truncated);
                Err(inner)
            }
        }
    }

    #[test]
    fn multistream_and_dual_route_parity() {
        // Synthetic low-r/n (Open-like) + high-r/n (pseudo-random Non-Open) + tiny single-byte
        // concatenated across multiple streams and block sizes.
        let mut low_rn = Vec::with_capacity(200_000);
        for i in 0..200_000usize {
            low_rn.push(if i % 64 < 58 {
                b'a'
            } else {
                b'0' + (i % 10) as u8
            });
        }
        let mut high_rn = Vec::with_capacity(250_000);
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..250_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            high_rn.push((x >> 32) as u8);
        }
        let mut text_like = Vec::with_capacity(220_000);
        let words = [
            "the ",
            "quick ",
            "brown ",
            "fox ",
            "jumps ",
            "over ",
            "lazy ",
            "dog ",
            "decoder ",
            "composition ",
            "header ",
            "routing ",
            "bzip2 ",
            "block ",
            "\n",
        ];
        let mut s = 12345u64;
        while text_like.len() < 220_000 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            let w = words[((s >> 33) as usize) % words.len()];
            text_like.extend_from_slice(w.as_bytes());
        }

        let mut concat = Vec::new();
        concat.extend_from_slice(&compress_bzip2_level(&low_rn, 9));
        concat.extend_from_slice(&compress_bzip2_level(&high_rn, 2));
        concat.extend_from_slice(&compress_bzip2_level(&text_like, 2));
        concat.extend_from_slice(&compress_bzip2_level(b"Z", 1));
        concat.extend_from_slice(&compress_bzip2_level(b"", 9));

        let expected = ref_decode(&concat).expect("ref decode concat");
        for wcfg in [
            DualWorkerConfig::v1_hdr_runs_inllong(RoutePolicy::CALIBRATED_DEFAULT),
            DualWorkerConfig::v2_hdr_dual_nomemset(RoutePolicy::CALIBRATED_DEFAULT),
            DualWorkerConfig::v2_hdr_inllong_nomemset(RoutePolicy::CALIBRATED_DEFAULT),
            DualWorkerConfig::ctrl_no_hdr_inllong(),
        ] {
            let mut got_seq = Vec::new();
            let st_seq = decode_seq_sink(&concat, wcfg, true, |chunk| {
                got_seq.extend_from_slice(chunk)
            })
            .expect("seq decode");
            assert_eq!(got_seq, expected, "seq mismatch for {:?}", wcfg.policy);
            assert!(st_seq.streams == 5);

            for threads in [2usize, 4] {
                let mut got_par = Vec::new();
                let pcfg = PoolConfig {
                    inline_small_bytes: 0,
                    ..PoolConfig::default()
                };
                decode_dual_pool_sink(&concat, threads, wcfg, pcfg, |chunk| {
                    got_par.extend_from_slice(chunk)
                })
                .expect("pool decode");
                assert_eq!(got_par, expected, "pool t={threads} mismatch");
            }
        }
    }

    #[test]
    fn header_features_separate_low_vs_high_entropy() {
        let mut low = vec![b'A'; 180_000];
        for i in (0..low.len()).step_by(97) {
            low[i] = b'B' + (i % 7) as u8;
        }
        let mut high = Vec::with_capacity(180_000);
        let mut x = 0x1234_5678_9ABC_DEF0u64;
        for _ in 0..180_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            high.push((x >> 24) as u8);
        }
        let bz_low = compress_bzip2_level(&low, 9);
        let bz_high = compress_bzip2_level(&high, 2);

        let f_low = peek_header_features(&bz_low, 32, 9).expect("low header");
        let f_high = peek_header_features(&bz_high, 32, 2).expect("high header");
        assert!(
            f_low.est_rn_permille < 100,
            "expected low est_rn_permille, got {}",
            f_low.est_rn_permille
        );
        assert!(
            f_high.est_rn_permille > 400,
            "expected high est_rn_permille, got {}",
            f_high.est_rn_permille
        );
        assert_eq!(
            classify_block_header(&bz_low, 32, 9, RoutePolicy::CALIBRATED_DEFAULT),
            HeaderRoute::OpenCandidate
        );
        assert_eq!(
            classify_block_header(&bz_high, 32, 2, RoutePolicy::CALIBRATED_DEFAULT),
            HeaderRoute::NonOpenRuns
        );
    }

    #[test]
    fn malformed_error_kind_parity_seq_and_pool() {
        let mut raw = Vec::with_capacity(160_000);
        let mut x = 0xCAFE_BABE_1234_5678u64;
        for _ in 0..160_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            raw.push((x >> 40) as u8);
        }
        let good_high = compress_bzip2_level(&raw, 1);
        let good_low = compress_bzip2_level(&vec![b'x'; 50_000], 9);

        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            // 1. Empty
            ("empty", vec![]),
            // 2. Bad header
            ("not_bz2", b"NOTBZ2DATA".to_vec()),
            // 3. Bad level
            ("bad_level", b"BZh0hello".to_vec()),
            // 4. Truncated header
            ("trunc_hdr", b"BZh".to_vec()),
        ];
        // 5. Bad block magic
        let mut bad_magic = good_low.clone();
        bad_magic[4] ^= 0xFF;
        cases.push(("bad_magic", bad_magic));
        // 6. Randomised bit set
        let mut rand_bit = good_low.clone();
        rand_bit[14] |= 0x80;
        cases.push(("randomised", rand_bit));
        // 7. Bad block CRC (low/Open)
        let mut bad_crc_low = good_low.clone();
        bad_crc_low[10] ^= 0x01;
        cases.push(("bad_crc_low", bad_crc_low));
        // 8. Bad block CRC (high/NonOpen)
        let mut bad_crc_high = good_high.clone();
        bad_crc_high[10] ^= 0x01;
        cases.push(("bad_crc_high", bad_crc_high));
        // 9. Bad stream CRC (end)
        let mut bad_stream_crc = good_low.clone();
        let len = bad_stream_crc.len();
        bad_stream_crc[len - 2] ^= 0x01;
        cases.push(("bad_stream_crc", bad_stream_crc));
        // 10. Trailing garbage after valid stream
        let mut trailing = good_low.clone();
        trailing.extend_from_slice(b"junk");
        cases.push(("trailing", trailing));
        // 11. Truncated mid-block (Open)
        cases.push(("trunc_open", good_low[..good_low.len() / 2].to_vec()));
        // 12. Truncated mid-block (NonOpen)
        cases.push(("trunc_nonopen", good_high[..good_high.len() / 2].to_vec()));
        // 13. Truncated right after magic
        cases.push(("trunc_after_magic", good_low[..10].to_vec()));
        // 14. Bad orig_ptr (0xFFFFFF > max_len + 10)
        let mut bad_orig = good_low.clone();
        bad_orig[14] |= 0x7F;
        bad_orig[15] = 0xFF;
        bad_orig[16] = 0xFF;
        cases.push(("bad_orig_ptr", bad_orig));

        let wcfgs = [
            DualWorkerConfig::v1_hdr_runs_inllong(RoutePolicy::CALIBRATED_DEFAULT),
            DualWorkerConfig::v2_hdr_dual_nomemset(RoutePolicy::CALIBRATED_DEFAULT),
        ];
        let pcfg = PoolConfig {
            inline_small_bytes: 0,
            ..PoolConfig::default()
        };

        for (name, bytes) in &cases {
            let exp = ref_decode(bytes).expect_err(&format!("{name} must fail"));
            for wcfg in wcfgs {
                let got_seq =
                    decode_seq_sink(bytes, wcfg, false, |_| {}).expect_err("seq must fail");
                assert_eq!(got_seq, exp, "seq ErrorKind mismatch on {name}");
                let got_par = decode_dual_pool_sink(bytes, 4, wcfg, pcfg, |_| {})
                    .expect_err("pool must fail");
                assert_eq!(got_par, exp, "pool ErrorKind mismatch on {name}");
            }
        }
    }
}
