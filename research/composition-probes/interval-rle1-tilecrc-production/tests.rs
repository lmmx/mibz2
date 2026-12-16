// Appended inside `#[cfg(test)] mod tests` of `src/open.rs` in the staged candidate build.
mod interval_rle_prod_tests {
    use crate::{
        decode, decode_block, decode_blocks, decode_parallel, decode_with, BzReader, ErrorKind,
        Kernels, Scratch,
    };
    use std::io::{BufRead, Cursor, Read};

    fn bz2_compress(input: &[u8], level: u32) -> Vec<u8> {
        use bzip2::read::BzEncoder;
        use bzip2::Compression;
        let mut enc = BzEncoder::new(input, Compression::new(level));
        let mut out = Vec::new();
        enc.read_to_end(&mut out).unwrap();
        out
    }

    fn verify_all_routes(raw: &[u8], bz: &[u8]) {
        // 1. decode()
        assert_eq!(decode(bz).unwrap(), raw, "decode mismatch");
        // 2. decode_with::<OpenCells>
        assert_eq!(
            decode_with::<crate::bwt::OpenCells>(bz, Kernels::detect()).unwrap(),
            raw,
            "decode_with::<OpenCells> mismatch"
        );
        // 3. BzReader::new (sequential direct-out)
        let mut seq_out = Vec::new();
        BzReader::new(Cursor::new(bz))
            .read_to_end(&mut seq_out)
            .unwrap();
        assert_eq!(seq_out, raw, "BzReader::new mismatch");
        // 4. BzReader::parallel_in_memory (lent via BufRead + read) at 2W and 4W
        for w in [2usize, 4] {
            let mut r = BzReader::parallel_in_memory_as(bz.to_vec(), w, Some(w));
            let mut lent_out = Vec::new();
            loop {
                let chunk = r.fill_buf().unwrap();
                if chunk.is_empty() {
                    break;
                }
                let n = chunk.len();
                lent_out.extend_from_slice(chunk);
                r.consume(n);
            }
            assert_eq!(lent_out, raw, "parallel_in_memory lent {w}W mismatch");

            let mut read_out = Vec::new();
            BzReader::parallel_in_memory_as(bz.to_vec(), w, Some(w))
                .read_to_end(&mut read_out)
                .unwrap();
            assert_eq!(read_out, raw, "parallel_in_memory read {w}W mismatch");
        }
        // 5. decode_parallel (complete contiguous whole-output Vec) at 1W, 2W, 4W
        for w in [1usize, 2, 4] {
            let whole = decode_parallel(bz, w).unwrap();
            assert_eq!(whole, raw, "decode_parallel {w}W mismatch");
        }
        // 6. decode_blocks (multi-block range into pre-populated Vec)
        let mut range_out = b"prefix:".to_vec();
        for sp in crate::scan(bz) {
            let sp = sp.unwrap();
            let _ = decode_blocks(
                bz,
                sp.start_bit,
                sp.end_bit,
                sp.level,
                Kernels::detect(),
                &mut range_out,
            )
            .unwrap();
        }
        assert_eq!(&range_out[7..], raw, "decode_blocks non-empty out mismatch");
    }

    #[test]
    fn interval_rle_edge_runs_and_seams_exact() {
        let mut cases: Vec<Vec<u8>> = Vec::new();
        // Exact 4-byte runs (count=0), 5-byte (count=1), 259-byte (count=255), 260-byte
        let mut rich = Vec::with_capacity(40_000);
        for i in 0..120u32 {
            rich.extend_from_slice(b"{\"id\":\"Q");
            rich.extend_from_slice(i.to_string().as_bytes());
            rich.extend_from_slice(b"\",\"a\":\"aaaa\",\"b\":\"bbbbb\",\"c\":\"");
            rich.resize(rich.len() + 259, b'z');
            rich.extend_from_slice(b"\",\"d\":\"");
            rich.resize(rich.len() + 260, b'q');
            rich.extend_from_slice(b"\",\"e\":\"ddddcccc00001111\"}\n");
        }
        cases.push(rich);

        // Start-of-block quartet + end-of-block quartet
        let mut edge = Vec::new();
        edge.extend_from_slice(b"aaaa");
        for i in 0..800u32 {
            edge.extend_from_slice(b"xyzw0123");
            if i % 17 == 0 {
                edge.extend_from_slice(b"mmmm");
            }
            if i % 31 == 0 {
                edge.extend_from_slice(b"nnnnn");
            }
        }
        edge.extend_from_slice(b"pppp");
        cases.push(edge);

        // Periodic / repeating stream (exercises repeat/off-cycle guard)
        cases.push(b"abcdaaaabefg".repeat(2500));
        cases.push(b"aabaabaaaa".repeat(3000));
        // Uniform single byte
        cases.push(vec![b'X'; 50_000]);
        // Binary alternating with count-equals-letter and adjacent quartets
        let mut bin = Vec::with_capacity(32_000);
        for i in 0..2000u32 {
            let b = (i & 15) as u8;
            bin.extend_from_slice(&[b, b, b, b, (i & 3) as u8, b.wrapping_add(1), b.wrapping_add(2)]);
        }
        cases.push(bin);

        for raw in &cases {
            let bz = bz2_compress(raw, 9);
            verify_all_routes(raw, &bz);
        }
    }

    #[test]
    fn interval_rle_bad_crc_preserves_out_and_errors() {
        let mut raw = Vec::with_capacity(60_000);
        for i in 0..600u32 {
            raw.extend_from_slice(b"{\"entity\":\"Q");
            raw.extend_from_slice(i.to_string().as_bytes());
            raw.extend_from_slice(b"\",\"run\":\"aaaa\",\"val\":\"bbbbbb\"}\n");
        }
        let bz = bz2_compress(&raw, 9);
        // Parse the first block and corrupt its stored CRC
        let mut br = crate::bits::Bits::at(&bz, 32);
        let crate::block::Item::Block(mut blk) = crate::block::read_item(&mut br, 9, Vec::new()).unwrap() else {
            panic!("expected block");
        };
        blk.crc ^= 0x0000_0001;
        let mut s = Scratch::<crate::bwt::OpenCells>::default();
        let mut out = Vec::new();
        let err = decode_block(&blk, Kernels::detect(), &mut s, &mut out).unwrap_err();
        assert!(matches!(err, ErrorKind::BlockCrc { .. }), "got {err:?}");
        assert!(out.is_empty(), "bad CRC must leave empty out empty");

        let mut out2 = b"keep-me".to_vec();
        let err2 = decode_block(&blk, Kernels::detect(), &mut s, &mut out2).unwrap_err();
        assert!(matches!(err2, ErrorKind::BlockCrc { .. }), "got {err2:?}");
        assert_eq!(out2, b"keep-me", "bad CRC must preserve existing out prefix");
    }

    #[test]
    fn interval_rle_direct_placement_exact_and_refuses_corrupt_crc() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut raw = Vec::with_capacity(1_200_000);
        while raw.len() < 1_200_000 {
            let v = next();
            raw.extend_from_slice(b"{\"id\":\"Q");
            for shift in (0..24).step_by(4) {
                raw.push(b'0' + ((v >> shift) & 7) as u8);
            }
            if (v & 7) == 0 {
                raw.extend_from_slice(b"\",\"r\":\"aaaa\",\"s\":\"bbbbbb\"}\n");
            } else {
                raw.extend_from_slice(b"\",\"v\":\"");
                for _ in 0..16 {
                    raw.push(b'a' + (next() % 20) as u8);
                }
                raw.extend_from_slice(b"\"}\n");
            }
        }
        let bz = bz2_compress(&raw, 1);
        let (out, workers) = crate::placed::contiguous::budget::attempt_budget(
            &bz,
            4,
            crate::placed::contiguous::MAX_OUTPUT,
        )
        .expect("direct placement should accept multi-block stream");
        assert!(workers >= 1, "expected at least one worker");
        assert_eq!(out, raw, "direct placement output must be byte-exact");

        // Corrupt a payload byte: direct placement must refuse whole (None) and
        // decode_parallel must return the exact production error.
        let mut bad = bz.clone();
        let at = bad.len() / 2;
        bad[at] ^= 0x10;
        assert!(
            crate::placed::contiguous::budget::attempt_budget(
                &bad,
                4,
                crate::placed::contiguous::MAX_OUTPUT,
            )
            .is_none(),
            "corrupt stream must be refused by direct placement"
        );
        let want = crate::decode_parallel_shaped(&bad, 4, crate::whole::Shape::for_input(bad.len()));
        let got = crate::decode_parallel(&bad, 4);
        assert!(want.is_err());
        assert_eq!(
            got.map_err(|e| e.to_string()),
            want.map_err(|e| e.to_string())
        );
    }

    #[test]
    fn interval_rle_post_rle_active_and_recycled_buffer_exact() {
        use crate::bwt::InverseBwt;

        // Build a 16+ block stream of Wikidata-like structured JSON alternating
        // run-expanding and run-shrinking blocks so both `budget.rs` (<24x ratio)
        // and `OpenCells` + `try_pre_tour_rle1` (r/n < 0.15) actively execute across
        // recycled `Buffer::pre` instances without `clear()`.
        let mut raw = Vec::with_capacity(2_000_000);
        let mut x = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        const LABELS: [&[u8]; 8] = [
            b"human",
            b"Wikimedia",
            b"municipality",
            b"scientific article",
            b"taxon",
            b"mountain",
            b"association football",
            b"astronomy",
        ];
        for blk in 0..20usize {
            let start = raw.len();
            while raw.len() - start < 95_000 {
                let v = next();
                let id = 100_000 + (v % 899_999);
                let lab = LABELS[(v >> 20) as usize & 7];
                raw.extend_from_slice(b"{\"type\":\"item\",\"id\":\"Q");
                raw.extend_from_slice(id.to_string().as_bytes());
                raw.extend_from_slice(b"\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"");
                raw.extend_from_slice(lab);
                raw.push(b' ');
                raw.extend_from_slice(((v >> 24) & 0xFFFF).to_string().as_bytes());
                if (v & 7) == 0 {
                    if blk % 2 == 0 {
                        raw.extend_from_slice(b"\"}},\"r\":\"aaaaaaaa\",\"s\":\"bbbbbb\"}\n");
                    } else {
                        raw.extend_from_slice(b"\"}},\"q\":\"ccccdddd00001111\"}\n");
                    }
                } else {
                    raw.extend_from_slice(b"\"}},\"claims\":{\"P31\":\"Q5\"}}\n");
                }
            }
        }
        let bz = bz2_compress(&raw, 1);

        // Verify direct placement accepts and matches exact bytes across recycled buffers.
        let (out, workers) = crate::placed::contiguous::budget::attempt_budget(
            &bz,
            4,
            crate::placed::contiguous::MAX_OUTPUT,
        )
        .expect("direct placement must accept recycled multi-block stream");
        assert!(workers >= 1);
        assert_eq!(out, raw);

        // Directly inspect block 0 through OpenCells::invert_runs_post_rle to prove
        // OpenCells admits the block and the post-RLE1 + tile-CRC path actively executes
        // when ARM_HAS_E is enabled (and returns None on W-only builds).
        let mut br = crate::bits::Bits::at(&bz, 32);
        let crate::block::Item::Block(blk) =
            crate::block::read_item(&mut br, 1, Vec::new()).unwrap()
        else {
            panic!("expected block");
        };
        let k = Kernels::detect();
        let mut s = Scratch::<crate::bwt::OpenCells>::default();
        assert!(crate::runs::takes_runs(&blk));
        let n = crate::runs::front(&blk, &mut s.runs, k).unwrap();
        // Pre-populate out with dirty bytes larger than n to verify no clear() is required.
        let mut buf = vec![0xA5u8; n + 4096];
        let (done, post_crc) =
            s.inverse
                .invert_runs_post_rle(&s.runs, n, blk.orig_ptr, &mut buf, k);
        assert!(done);
        assert!(
            s.inverse.took_cells(),
            "expected OpenCells to admit structured JSON block"
        );
        if super::ARM_HAS_E {
            assert_eq!(
                post_crc,
                Some(blk.crc),
                "expected active post-RLE1 tile-CRC path on eligible run-rich block"
            );
        } else {
            assert_eq!(
                post_crc, None,
                "W-only arm must not return post-RLE1 CRC"
            );
            assert_eq!(buf.len(), n);
        }
    }
}
