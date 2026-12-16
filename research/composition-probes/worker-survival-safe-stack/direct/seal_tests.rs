#[cfg(test)]
mod addressed_boundaries {
    use super::*;

    // One band per exceptional prefix, then a literal band. Vary the width
    // and length limits independently, on both shipped live-node layouts.
    fn fixture<L: Links>(m: usize, sizes: &[usize], delta: i32) -> Option<Vec<u32>> {
        let mut bytes = vec![0xab; 262144];
        let tape = FlatSlice::create(&mut bytes).unwrap();
        let mut live = vec![0; L::STRIDE * (sizes.len() + 2)];
        let mut start = 256usize;
        for (id, &len) in sizes.iter().chain([0].iter()).enumerate() {
            let base = (id + 1) * L::STRIDE;
            L::set_next(&mut live, id as u32, 0, (id + 1) as u32);
            live[base + L::BOTTOM] = id as u32;
            live[base + L::STRIDE - 2] = if len == 0 { (m - id) as u32 } else { 1 };
            if len > 0 {
                tape.v[start..start + 4].copy_from_slice(&(len as u32).to_le_bytes());
                start += 4;
                live[base + L::STRIDE - 1] = ((len.min(FLAT_ESC) as u32) << 19) | start as u32;
                start += len;
            }
        }
        let saved = live.clone();
        let mut book = vec![];
        let mut bands = vec![];
        let mut thin = [0; 256];
        thin[11] = m as u32;
        let n = (m + sizes.iter().sum::<usize>()) as i32 + delta;
        let ok = seal_addresses::<L>(&live, &tape, &mut bands, &mut book, &thin, m, n as u32);
        assert_eq!(live, saved);
        let cursors = ok?;
        assert_eq!(cursors[11], 0);
        assert_eq!(cursors[12], sizes.len() + 1);
        let codes: Vec<_> = bands.iter().map(|b| b.code()).collect();
        for (&len, &code) in sizes.iter().zip(&codes) {
            let at = 8 * (code as usize - 256);
            assert_eq!(book[at..at + 2], (len as u16).to_le_bytes());
            assert!(book[at + 2..at + 2 + len].iter().all(|&b| b == 0xab));
            assert_eq!(book[at + 2 + len], 11);
        }
        assert_eq!(codes.last(), Some(&11));
        Some(codes)
    }

    fn check<L: Links>() {
        assert_eq!(fixture::<L>(65535, &[1], 0), None);
        assert_eq!(fixture::<L>(65536, &[1], 0), Some(vec![256, 11]));
        for delta in [-1, 1] {
            assert_eq!(fixture::<L>(65536, &[1], delta), None);
        }
        assert_eq!(fixture::<L>(65536, &[65535], 0), Some(vec![256, 11]));
        assert_eq!(fixture::<L>(65536, &[65536], 0), None);
        // The final admissible byte precedes a 64-byte tail.
        assert_eq!(
            fixture::<L>(65536, &[65533, 65469], 0),
            Some(vec![256, 8448, 11])
        );
        assert_eq!(fixture::<L>(65536, &[65533, 65470], 0), None);
        // m > 2^19 gives 12 high bits. 4095 must remain a sentinel.
        assert_eq!(
            fixture::<L>(524289, &[30701, 1], 0),
            Some(vec![256, 4094, 11])
        );
        assert_eq!(fixture::<L>(524289, &[30709, 1], 0), None);
    }

    #[test]
    fn narrow_and_wide_book_guards() {
        check::<Narrow>();
        check::<Wide>();
    }
}
