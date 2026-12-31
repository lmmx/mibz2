//! Focused edge cases for the deferred program.
#![forbid(unsafe_code)]
use super::*;

fn fixture() -> Program {
    let mut p = Program::default();
    for byte in 0..=255 {
        let mut a = [0; INLINE];
        a[0] = byte;
        p.slots.push(a);
        p.widths.push(1);
    }
    for len in 0..=INLINE {
        p.slots.push([len as u8 + 21; INLINE]);
        p.widths.push(len as u8);
    }
    for n in [17, 63, 491, 70_000] {
        let from = p.long.len();
        p.long.resize(from + n, 79);
        p.slots
            .push(crate::open::long_slot(from as u32, p.long.len() as u32));
        p.widths.push(LONG);
    }
    p
}

fn reference(p: &Program, codes: &[u16]) -> Vec<u8> {
    let mut out = Vec::new();
    for &w in codes {
        let w = usize::from(w);
        match p.widths[w] {
            LONG => out.extend_from_slice(long_word(&p.slots[w], &p.long)),
            n => out.extend_from_slice(&p.slots[w][..usize::from(n)]),
        }
    }
    out
}

fn packed(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|c| c.to_le_bytes()).collect()
}

#[test]
fn direct_page_and_exact_tail() {
    let p = fixture();
    let mut seed: u64 = 0xd113_5ee3;
    for n in 1..=PAGE_CODES {
        for variant in 0..12 {
            let mut codes: Vec<_> = (0..n)
                .map(|_| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let x = (seed >> 32) as u16;
                    match variant {
                        0 => 256,
                        1 => 272,
                        2 => x & 255,
                        3 => 273,
                        _ if x & 7 == 0 => 256 + x % 20,
                        _ => x & 255,
                    }
                })
                .collect();
            if variant == 10 {
                codes[n / 2] = 276;
            } else if variant == 11 {
                codes[n - 1] = 275;
            }
            let want = reference(&p, &codes);
            let bytes = packed(&codes);
            let mut out = vec![0x81; want.len() + 18];
            assert_eq!(
                p.spell(&bytes, &mut out[1..1 + want.len()]),
                Some(want.len())
            );
            assert_eq!(&out[1..1 + want.len()], &want);
            assert_eq!(out[0], 0x81);
            assert!(out[1 + want.len()..].iter().all(|&x| x == 0x81));
            if !want.is_empty() {
                assert_eq!(p.spell(&bytes, &mut out[1..want.len()]), None);
            }
        }
    }
}

#[test]
fn disjoint_page_order_and_overflow_tile() {
    let mut p = fixture();
    // Ordered visits 2->0, then 1. The first word on the second segment
    // exceeds the entire tile even if it is empty.
    let mut head = vec![259; PAGE_CODES];
    head[0] = 256;
    let mut tail = vec![274; 217];
    tail[3] = 256;
    let mut last = vec![14; 253];
    last[0] = 276;
    p.segments = vec![(2, 0, tail.len() as u16), (1, 1, last.len() as u16)];
    p.arena.next_page = vec![NONE_PAGE, NONE_PAGE, 0];
    let mut scratch = vec![0xa5; U16_PAGE_BYTES * 3];
    for (page, codes) in [&tail, &last, &head].into_iter().enumerate() {
        let start = page_start(scratch.len(), page as u16, U16_PAGE_BYTES);
        let raw = packed(codes);
        scratch[start..start + raw.len()].copy_from_slice(&raw);
    }
    let expected = reference(&p, &[head, tail, last].concat());
    p.len = expected.len();
    for k in [Kernels::scalar(), Kernels::detect()] {
        let mut out = vec![0; expected.len()];
        let crc = Some(crc::crc32(&expected, k));
        assert_eq!(p.emit(&scratch, &mut out, k), crc);
        assert_eq!(out, expected);
        assert_eq!(p.finish(&scratch, &mut out[1..], k), None);
    }
}

#[test]
fn miri_codes_in_frames_finish_like_codes_in_one_buffer() {
    let m = if cfg!(miri) { 2000 } else { 40_000 };
    let bits = usize::BITS - (m - 1usize).leading_zeros();
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    let mut p = fixture();
    let mut slab = vec![0xa5u8; Program::pages(m) * 2 * FRAME_CODES];
    let mut frames: Vec<&mut Frame> = slab
        .chunks_exact_mut(2 * FRAME_CODES)
        .rev()
        .map(|f| f.try_into().unwrap())
        .collect();
    for root in [0, 13, m as u32 - 1] {
        let links: Vec<u32> = (0..m)
            .map(|i| (((i % 251) << bits) | ((i + 1) % m)) as u32)
            .collect();
        let (n, pages) = (900_000, m / PAGE_CODES + N + 2);
        let (mut a, mut b, mut scratch) = (links.clone(), links.clone(), Vec::new());
        let k = Kernels::scalar();
        p.len = m;
        p.record(&mut a, root, bits, stop, n, pages, &mut scratch)
            .unwrap();
        assert_eq!((p.framed(), a), (0, links.clone()));
        let mut want = vec![0; m];
        let sum = p.finish(&scratch, &mut want, k);
        assert!(sum.is_some());
        assert_eq!(p.finish_in(&frames, &mut want, k), None);
        let most = frames.len();
        // too few frames, then enough: the links are whole after either
        for lent in [N - 1, most] {
            p.framed = true;
            let got = p.follow(&mut b, root, bits, stop, lent, &mut &mut frames[..lent]);
            assert_eq!(got.is_some(), lent == most);
            assert_eq!(b, links);
        }
        let mut out = vec![0; m];
        assert!(p.framed() >= N && p.framed() <= most);
        assert_eq!(p.finish_in(&frames[..p.framed()], &mut out, k), sum);
        assert_eq!(out, want);
        assert_eq!(p.finish_in(&frames[..1], &mut out, k), None);
        assert_eq!(p.finish(&scratch, &mut out, k), None);
        p.framed = false;
    }
}

#[test]
fn miri_reject_a_disconnected_primary_cycle() {
    let mut p = Program::default();
    let mut links: Vec<_> = (0..4096u32).collect();
    let mut scratch = vec![0xa5; 65536];
    assert_eq!(
        p.record(&mut links, 0, 12, 65535, 65536, 114, &mut scratch),
        None
    );
    assert!(p.segments.is_empty());
}

#[test]
fn size_the_tape_independently_of_the_construction_area() {
    let mut p = fixture();
    let mut scratch = Vec::new();
    let m = 8192;
    let pages = m / PAGE_CODES + N + 2;
    let k = Kernels::detect();
    for (root, reserve) in [(13, 0), (8099, 100_019), (0, 0)] {
        if reserve != 0 {
            scratch.resize(reserve, 0xa5);
        }
        let mut links: Vec<u32> = (0..m)
            .map(|i| (((i & 255) << 13) | ((i + 1) % m)) as u32)
            .collect();
        assert_eq!(
            p.record(&mut links, root, 13, 65535, 70000, pages, &mut scratch),
            Some(())
        );
        assert_eq!(
            scratch.len(),
            if root == 13 {
                pages * U16_PAGE_BYTES
            } else {
                100_019
            }
        );
        let expected: Vec<u8> = (0..m).map(|i| (i + root as usize) as u8).collect();
        p.len = m;
        let mut out = vec![0; m];
        assert_eq!(
            p.finish(&scratch, &mut out, k),
            Some(crc::crc32(&expected, k))
        );
        assert_eq!(out, expected);
    }
}

/// A claimed destination holds the codes' tape in its own tail, so the speller must move what is
/// left of the tape before it writes over it. Same bytes and checksum as the two-buffer route, for
/// short words, long words and every root, and nothing outside the destination is touched.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[test]
fn miri_a_claimed_destination_is_spelled_over_its_own_tape() {
    let sizes: &[usize] = if cfg!(miri) {
        &[1500, 7_200]
    } else {
        &[1500, 7_200, 9_000, 40_000]
    };
    let mut p = fixture();
    let mut spelled = 0;
    for &m in sizes {
        let bits = usize::BITS - (m - 1usize).leading_zeros();
        for shape in 0..6 {
            let word = |i: usize| match shape {
                // literals and short words; two bytes each; the widest inline words
                0 => i * 7 % 256,
                1 => 256 + 2,
                2 => 256 + INLINE,
                // long words now and then, one near each end, and many of them
                3 if i % 97 == 5 => 273,
                4 if i < 2 || i + 2 >= m => 275,
                5 if i % 3 == 0 => 275,
                _ => i * 31 % 273,
            };
            let links: Vec<u32> = (0..m)
                .map(|i| ((word(i) << bits) | ((i + 1) % m)) as u32)
                .collect();
            let roots = [13, 0, m as u32 - 1];
            for &root in &roots[..if cfg!(miri) { 1 } else { 3 }] {
                let codes: Vec<u16> = (0..m)
                    .map(|i| word((root as usize + i) % m) as u16)
                    .collect();
                let want = reference(&p, &codes);
                // (the interpreter's memory grows with what is written)
                if !super::super::Arena::can_direct_into(m, want.len())
                    || (cfg!(miri) && want.len() > 300_000)
                {
                    continue;
                }
                spelled += 1;
                let modes: &[Kernels] = if cfg!(miri) {
                    &[Kernels::scalar()]
                } else {
                    &[Kernels::scalar(), Kernels::detect()]
                };
                for &k in modes {
                    let mut edges = links.clone();
                    let mut out = vec![0x81; want.len() + 64];
                    let Program {
                        arena,
                        slots,
                        widths,
                        long,
                        ..
                    } = &mut p;
                    let got = arena.try_direct_crc(
                        &mut edges,
                        root,
                        bits,
                        slots,
                        widths,
                        long,
                        &mut out[32..32 + want.len()],
                        k,
                    );
                    assert_eq!(got, Some(crc::crc32(&want, k)), "{m} {shape} {root}");
                    assert!(out[32..32 + want.len()] == want, "{m} {shape} {root}");
                    assert!(out[..32]
                        .iter()
                        .chain(&out[32 + want.len()..])
                        .all(|&b| b == 0x81));
                    // a length that is not the codes' own is refused, never overrun
                    for wrong in [want.len() - 1, want.len() + 1] {
                        let mut edges = links.clone();
                        let mut out = vec![0x81; wrong + 64];
                        let got = arena.try_direct_crc(
                            &mut edges,
                            root,
                            bits,
                            slots,
                            widths,
                            long,
                            &mut out[32..32 + wrong],
                            k,
                        );
                        assert_eq!(got, None, "{m} {shape} {root}");
                        assert!(out[..32]
                            .iter()
                            .chain(&out[32 + wrong..])
                            .all(|&b| b == 0x81));
                    }
                }
            }
        }
    }
    assert!(spelled >= if cfg!(miri) { 2 } else { 18 }, "{spelled}");
}
