#![forbid(unsafe_code)]

pub mod corpus;
pub mod open_param;
pub mod part1_factorial;
pub mod part2_origins;

#[cfg(test)]
mod tests {
    use crate::corpus::{fold, forward_bwt, reference_decode_block, StreamingFold};
    use crate::open_param::OpenParam;
    use crate::part1_factorial::{Cursor, Lap, Tape, TapeKind};
    use crate::part2_origins::unrle_segment_exact;
    use mibz2::Kernels;

    #[test]
    fn streaming_fold_matches_contiguous_for_all_splits() {
        let data: Vec<u8> = (0..137u8).map(|i| i.wrapping_mul(37) ^ 0x5A).collect();
        let expected = fold(0, &data);
        for split1 in 0..=data.len() {
            let mut sf = StreamingFold::default();
            sf.update(&data[..split1]);
            sf.update(&data[split1..]);
            assert_eq!(sf.finish(), expected, "2-split mismatch at {split1}");
        }
        // Arbitrary 7-piece split
        let cuts = [0, 1, 2, 7, 8, 9, 31, 137];
        let mut sf = StreamingFold::default();
        for w in cuts.windows(2) {
            sf.update(&data[w[0]..w[1]]);
        }
        assert_eq!(sf.finish(), expected);
    }

    #[test]
    fn rle1_seam_exactness_exhaustive_hazards() {
        let k = Kernels::detect();
        let cases: Vec<Vec<u8>> = vec![
            b"a".to_vec(),
            b"ab".to_vec(),
            b"aaaa\x00".to_vec(),
            b"aaaa\x01".to_vec(),
            b"aaaa\xff".to_vec(),
            b"aaaaa".to_vec(),
            b"aaaaabbbb\x00".to_vec(),
            b"aaaabbbb\x02\x03".to_vec(),
            b"aaaaaaaaa".to_vec(),
            b"ccccaaaabbbb\x00\x05".to_vec(),
            b"xyz\x01\x01\x01\x01\x01\x01\x01\x01\x00end".to_vec(),
            vec![b'A'; 500],
            {
                // Dense RLE1 with mixed counts including 0, 1, 4, 255
                let mut v = Vec::new();
                for i in 0..200u8 {
                    v.extend_from_slice(&[b'x', b'x', b'x', b'x', i]);
                    v.push(b'y');
                }
                v
            },
        ];

        for (ci, pre) in cases.iter().enumerate() {
            let mut expected = Vec::new();
            let exp_res = mibz2::rle::unrle(pre, &mut expected, k);

            // Test every single 2-way split point!
            for split in 0..=pre.len() {
                let mut tail = Vec::new();
                let mut out0 = Vec::new();
                let mut out1 = Vec::new();
                let seg0 = &pre[..split];
                let seg1 = &pre[split..];
                let r0 = unrle_segment_exact(&mut tail, seg0, seg1.first().copied(), &mut out0, k);
                let r1 = if r0.is_ok() {
                    unrle_segment_exact(&mut tail, seg1, None, &mut out1, k)
                } else {
                    Err(())
                };
                match exp_res {
                    Ok(()) => {
                        assert!(r0.is_ok() && r1.is_ok(), "case {ci} split {split} failed");
                        let mut got = out0;
                        got.extend_from_slice(&out1);
                        assert_eq!(got, expected, "case {ci} split {split} mismatch");
                    }
                    Err(_) => {
                        assert!(
                            r0.is_err() || r1.is_err(),
                            "case {ci} split {split} missed RunUnfinished"
                        );
                    }
                }
            }

            // Also test 16-way split (including 0-byte and 1-byte segments).
            if exp_res.is_ok() && pre.len() >= 16 {
                let mut tail = Vec::new();
                let mut combined = Vec::new();
                let step = (pre.len() / 16).max(1);
                let mut segs: Vec<&[u8]> = Vec::new();
                let mut pos = 0;
                for s in 0..16 {
                    let end = if s == 15 { pre.len() } else { (pos + step).min(pre.len()) };
                    segs.push(&pre[pos..end]);
                    pos = end;
                }
                let mut seg_buf = Vec::new();
                for s in 0..segs.len() {
                    let next_first = segs[s + 1..].iter().find_map(|sl| sl.first().copied());
                    // Wait: skip empty segments when passing next_first just like real non-empty segments!
                    if segs[s].is_empty() {
                        continue;
                    }
                    unrle_segment_exact(&mut tail, segs[s], next_first, &mut seg_buf, k).unwrap();
                    combined.extend_from_slice(&seg_buf);
                }
                assert_eq!(combined, expected, "case {ci} 16-way mismatch");
            }
        }

        // Unfinished RLE1 at block tail MUST error!
        let bad = b"helloaaaa";
        let mut tail = Vec::new();
        let mut o0 = Vec::new();
        let mut o1 = Vec::new();
        for split in 0..=bad.len() {
            tail.clear();
            let s0 = &bad[..split];
            let s1 = &bad[split..];
            let r0 = unrle_segment_exact(&mut tail, s0, s1.first().copied(), &mut o0, k);
            let r1 = if r0.is_ok() {
                unrle_segment_exact(&mut tail, s1, None, &mut o1, k)
            } else {
                Err(())
            };
            assert!(r0.is_err() || r1.is_err(), "RunUnfinished missed at split {split}");
        }
    }

    #[test]
    fn open_param_and_tapes_exact_on_synthetic_and_periodic_guards() {
        let k = Kernels::detect();
        let mut texts: Vec<Vec<u8>> = vec![
            b"banana".to_vec(),
            b"mississippi".to_vec(),
            b"aaaa\x00bbbb\x02cccc\x05dddd\x00".to_vec(),
            // Periodic single-byte & 2-byte
            vec![b'A'; 500],
            b"AB".repeat(200),
            // Structured JSON-like repetitive text with hex GUIDs and RLE1 runs
            {
                let mut s = Vec::new();
                for i in 0..80u32 {
                    let line = format!(
                        "{{\"id\":\"Q{i}\",\"guid\":\"{:08x}-{:04x}\",\"claims\":{{\"P31\":\"value\"}}}}\n",
                        i.wrapping_mul(2654435761),
                        (i * 97) & 0xFFFF
                    );
                    s.extend_from_slice(line.as_bytes());
                    if i % 11 == 0 {
                        s.extend_from_slice(&[b'0', b'0', b'0', b'0', (i % 7) as u8]);
                    }
                }
                s
            },
            // High-entropy PRNG block
            {
                let mut x = 0x1234_5678u32;
                let mut v = Vec::with_capacity(600);
                for _ in 0..600 {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    v.push((x & 0xFF) as u8);
                }
                v
            },
        ];
        // Add aaaaa overlap stress case
        texts.push(b"prefixaaaaasuffixaaaabbbb\x00\x03tail".repeat(20));

        let mut open = OpenParam::new();
        let mut pre_got = Vec::new();
        let mut out_got = Vec::new();

        for (ti, text) in texts.iter().enumerate() {
            let (ll, counts, orig_ptr) = forward_bwt(text);
            let (pre_ref, out_ref) = reference_decode_block(&ll, &counts, orig_ptr);
            assert_eq!(&pre_ref, text, "forward_bwt roundtrip failed on case {ti}");

            // Check OpenParam across thresholds limit in {2, 4, 8, 16}.
            for &limit in &[2u32, 4, 8, 16] {
                if open.construct(&ll, &counts, orig_ptr, limit, true).is_some() {
                    assert!(
                        open.emit_pre_rle_ref(&mut pre_got),
                        "open_param emit failed case {ti} limit {limit}"
                    );
                    assert_eq!(pre_got, pre_ref, "open_param mismatch case {ti} limit {limit}");
                }
            }

            // Check Part 1 tapes (Raw, Returns, Islands) for both dense and sparse cursors.
            let lap = Lap::from_column(&ll, counts, orig_ptr as usize);
            assert_eq!(lap.bytes, pre_ref);
            let cuts = Cursor::classify(&lap.bytes);
            let crc = mibz2::crc::crc32(&out_ref, k);
            for kind in [
                TapeKind::Raw,
                TapeKind::Returns { h: 4 },
                TapeKind::Islands { h: 2, min: 4 },
                TapeKind::Islands { h: 8, min: 8 },
            ] {
                let mut t = Tape::build(&lap, kind, crc, None);
                t.supply(&mut pre_got);
                assert_eq!(pre_got, pre_ref, "tape supply mismatch case {ti} {kind:?}");
                let c = Cursor::attach(&mut t, &cuts);
                c.direct(&t, &mut out_got);
                assert_eq!(out_got, out_ref, "cursor direct mismatch case {ti} {kind:?}");
            }
        }
    }
}
