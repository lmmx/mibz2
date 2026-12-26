#[cfg(test)]
mod exact_hint_tests {
    use super::*;

    #[test]
    fn all_position_bits_are_part_of_the_test() {
        for p in 0u32..1 << 20 {
            let code = tag(p, 900_000);
            assert_ne!(code, 0);
            assert_eq!(code >> 9, 900_000);
            assert_eq!(
                p,
                (code & 15) | (address(p) as u32) << 4 | (code & 0x1f0) << 11
            );
            assert_ne!(code, tag(p, 900_000 - 1));
        }
    }

    #[test]
    fn path_ends_overlapping_stores_and_stale_headers() {
        let mut scratch = vec![0xcc; (1 << 19) + 32];
        let mut tape = FlatSlice::create(&mut scratch).unwrap();
        let mut words = Vec::new();
        for size in [1, 2, 7, 8, 9, 39, 8190, 8191] {
            let cap = tape.stop;
            let mut dom: Vec<_> = (0..size)
                .map(|i| [u32::MAX, NEXT | ((i as u32 + 1) << 8) | u32::from(i as u8)])
                .collect();
            let k = 21843u32;
            dom[size - 1][1] = (k << 8) | u32::from((size - 1) as u8);
            let res = path(&dom, dom[0][1], &mut tape);
            if size == 8191 {
                assert!(res.is_none());
                assert_eq!(cap, tape.stop);
                continue;
            }
            let (found, word, len) = res.unwrap();
            assert_eq!(found, k as usize);
            assert_eq!(len, size);
            assert_eq!(tape.stop, cap + if size == 1 { 0 } else { size });
            words.push((size, word));
        }
        for (size, word) in words {
            let (start, len) = tape.get(word);
            assert_eq!(len, size);
            assert_eq!(
                tape.bytes(start, len),
                (0..size).rev().map(|i| i as u8).collect::<Vec<_>>()
            );
        }
        let dom = [[u32::MAX, NEXT | 0xff]];
        assert!(path(&dom, dom[0][1], &mut tape).is_none());
        let dom = [[u32::MAX, 1]];
        tape.stop = tape.limit - 1;
        assert!(path(&dom, NEXT, &mut tape).is_none());
        tape.stop -= 1;
        let (_, w, len) = path(&dom, NEXT, &mut tape).unwrap();
        assert_eq!(tape.stop, tape.limit);
        assert_eq!(tape.bytes(tape.get(w).0, len), &[1, 0]);
    }
}
