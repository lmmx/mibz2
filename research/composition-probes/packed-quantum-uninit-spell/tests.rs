// Unit tests appended to `src/open.rs` by `stage.py` (`cargo test --release --locked --lib`).
#[cfg(test)]
mod packed_quantum_uninit_tests {
    use super::*;
    use crate::probe_cfg;

    fn decode_block_with_arm(raw_block: &[u8], arm: &str, poison_spare: bool) -> Vec<u8> {
        let prev = probe_cfg::mode();
        probe_cfg::set_mode(probe_cfg::parse_arm(arm));
        let res = decode_raw_bwt_via_open(raw_block, poison_spare);
        probe_cfg::set_mode(prev);
        res
    }

    fn decode_raw_bwt_via_open(input: &[u8], poison_spare: bool) -> Vec<u8> {
        // Compress `input` into a real single-block bz2 stream via `bzip2`, then decode with
        // `OpenCells`, optionally pre-poisoning the `out` Vec's spare capacity with `0xA5`.
        use std::io::Write;
        let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
        enc.write_all(input).unwrap();
        let compressed = enc.finish().unwrap();

        let k = crate::Kernels::detect();
        let mut scratch: crate::Scratch<OpenCells> = crate::Scratch::default();
        let mut br = crate::bits::Bits::at(&compressed, 32);
        let mut scan = crate::block::ScanScratch::default();
        let (item, _) = crate::block::read_item_compact_with_scratch(
            &mut br,
            9,
            crate::block::SymBuf::default(),
            &mut scan,
        )
        .unwrap();
        let mut blk = match item {
            crate::block::CompactItem::Block(b) => b,
            _ => panic!("expected block"),
        };
        crate::decode_owned(&mut blk, k, &mut scratch, |n, _| {
            let mut v = Vec::with_capacity(n + 128);
            if poison_spare {
                v.resize(n + 128, 0xA5);
                v.clear();
            }
            v
        })
        .unwrap()
    }

    #[test]
    fn dirty_spare_capacity_poison_all_arms() {
        // Construct a block large enough (> 100 KiB) to trigger Open + OSF tour + evacuation +
        // both short and LONG dictionary words + thick strips.
        let mut data = Vec::with_capacity(260_000);
        let mut x: u64 = 0x1234_5678_9abc_def0;
        for i in 0..4000 {
            // Mix structured JSON-like repetitive keys (creates LONG + short dictionary words)
            // with pseudo-random hex IDs (creates high literal density and evacuation).
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let s = format!(
                "{{\"id\":\"Q{}\",\"type\":\"item\",\"hash\":\"{:016x}\",\"v\":{}}}\n",
                i % 37,
                x,
                i % 11
            );
            data.extend_from_slice(s.as_bytes());
        }
        let arms = [
            "base",
            "u",
            "p",
            "p_safe",
            "s",
            "sd",
            "w",
            "o",
            "u_sd",
            "p_u",
            "w_u_s",
            "p_u_s",
            "p_u_sd",
            "p_u_s_o",
            "p_u_sd_o",
        ];
        for arm in arms {
            let got = decode_block_with_arm(&data, arm, true);
            assert_eq!(got, data, "mismatch under dirty 0xA5 poison for arm {arm}");
        }
    }

    #[test]
    fn tiny_and_repetitive_fallback_parity() {
        let cases: Vec<Vec<u8>> = vec![
            vec![b'A'; 1],
            vec![b'B'; 64],
            vec![b'C'; 4096],
            b"abcde".repeat(12_000),
            (0..=255u8).cycle().take(50_000).collect(),
        ];
        let arms = ["u", "p_u_s", "p_u_sd", "p_u_s_o", "p_u_sd_o", "w_u_s"];
        for (ci, data) in cases.iter().enumerate() {
            for arm in arms {
                let got = decode_block_with_arm(data, arm, true);
                assert_eq!(got, *data, "mismatch on case {ci} arm {arm}");
            }
        }
    }

    #[test]
    fn reused_short_then_large_pool_buffer_poison() {
        // Exercises `out` recycled from a tiny block (len 64) to a large block (~260 KiB)
        // with dirty spare bytes, ensuring `UninitOut` + `PackedQuantum` never reads stale bytes.
        let prev = probe_cfg::mode();
        for arm in ["u", "p_u_s", "p_u_sd", "p_u_s_o", "w_u_s"] {
            probe_cfg::set_mode(probe_cfg::parse_arm(arm));
            let small = b"short block payload for recycling".to_vec();
            let mut big = Vec::with_capacity(280_000);
            let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
            for i in 0..4500 {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                big.extend_from_slice(
                    format!("k{}:{:016x},v={}\n", i % 53, x, i % 17).as_bytes(),
                );
            }
            use std::io::Write;
            let mut stream = Vec::new();
            for chunk in [&small[..], &big[..], &small[..], &big[..]] {
                let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
                enc.write_all(chunk).unwrap();
                stream.extend_from_slice(&enc.finish().unwrap());
            }
            let expected: Vec<u8> = [small.as_slice(), big.as_slice(), small.as_slice(), big.as_slice()].concat();
            let got_seq = crate::decode(&stream).unwrap();
            assert_eq!(got_seq, expected, "seq mismatch arm {arm}");
            let got_whole = crate::decode_parallel(&stream, 2).unwrap();
            assert_eq!(got_whole, expected, "whole mismatch arm {arm}");
            let mut r = crate::BzReader::parallel_in_memory_as(
                std::sync::Arc::from(stream),
                3,
                Some(2),
            );
            let mut got_pool = Vec::new();
            std::io::Read::read_to_end(&mut r, &mut got_pool).unwrap();
            assert_eq!(got_pool, expected, "pool mismatch arm {arm}");
        }
        probe_cfg::set_mode(prev);
    }

    #[test]
    fn settled_rle1_expansion_shrink_and_decode_parallel_10t() {
        // Exercises post-#3577 `try_run_with_settle` + `PageSettlementUninit<true>` +
        // `PackedQuantumArena::try_walk_settle` + `ensure_uninit_cap` (upward RLE1 expansion
        // triggering buffer reallocation, zero-count RLE1 shrink `AAAA\0`, evacuation, and
        // `placed::contiguous` 10T `decode_parallel`) under dirty 0xA5 spare-capacity poison.
        let prev = probe_cfg::mode();
        let mut mixed = Vec::with_capacity(320_000);
        let mut x: u64 = 0xdead_beef_cafe_babe;
        for i in 0..2200 {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            // Mix RLE1-expanding runs (length 5..=40), exact-4 runs (zero-count shrink),
            // structured dictionary keys, and pseudo-random bytes.
            if i % 7 == 0 {
                mixed.extend(std::iter::repeat_n(b'Z', 4 + (i % 37)));
            } else if i % 5 == 0 {
                mixed.extend_from_slice(b"QQQQ");
            }
            let s = format!(
                "{{\"id\":\"Q{}\",\"k\":\"{:016x}\",\"r\":\"{}\"}}\n",
                i % 41,
                x,
                i % 13
            );
            mixed.extend_from_slice(s.as_bytes());
        }
        // Heavy-expansion block (net RLE1 expansion > raw_n -> triggers `ensure_uninit_cap` growth)
        let mut expand = Vec::with_capacity(350_000);
        for i in 0..1600 {
            expand.extend(std::iter::repeat_n(b'A' + (i % 26) as u8, 4 + 12 + (i % 19)));
            expand.extend_from_slice(format!("{i:04x}").as_bytes());
        }

        use std::io::Write;
        let mut stream = Vec::new();
        for chunk in [&mixed[..], &expand[..], &mixed[..], &expand[..]] {
            let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
            enc.write_all(chunk).unwrap();
            stream.extend_from_slice(&enc.finish().unwrap());
        }
        let expected: Vec<u8> = [&mixed[..], &expand[..], &mixed[..], &expand[..]].concat();

        for arm in ["base", "u", "u_o", "p_u_s_o", "p_safe_u_s"] {
            probe_cfg::set_mode(probe_cfg::parse_arm(arm));
            let got_mixed = decode_raw_bwt_via_open(&mixed, true);
            assert_eq!(got_mixed, mixed, "dirty-poison settled mixed mismatch arm {arm}");
            let got_expand = decode_raw_bwt_via_open(&expand, true);
            assert_eq!(got_expand, expand, "dirty-poison settled expand mismatch arm {arm}");
            let got_4t = crate::decode_parallel(&stream, 4).unwrap();
            assert_eq!(got_4t, expected, "decode_parallel 4T mismatch arm {arm}");
            let got_10t = crate::decode_parallel(&stream, 10).unwrap();
            assert_eq!(got_10t, expected, "decode_parallel 10T mismatch arm {arm}");
        }
        probe_cfg::set_mode(prev);
    }
}
