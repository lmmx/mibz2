#[cfg(test)]
mod addressed_boundaries {
    use super::*;

    fn long_cycle(step: usize) {
        const M: usize = 65536;
        let mut book = vec![0x9c; 131072];
        book[..2].copy_from_slice(&u16::MAX.to_le_bytes());
        let mut links: Vec<u32> = (0..M)
            .map(|i| {
                let c = if i < 2 { 256 } else { i % 251 };
                ((c << 16) | ((i + step) % M)) as u32
            })
            .collect();
        let saved = links.clone();
        let mut want = vec![];
        for i in 0..M {
            let k = (step * i) % M;
            if k < 2 {
                want.extend_from_slice(&book[2..65538]);
            } else {
                want.push((k % 251) as u8);
            }
        }
        let n = want.len();
        assert_eq!(n, M + 2 * 65535);
        let mut out = vec![0xcc; n + INLINE];
        let mut arena = Arena::default();
        let ok = arena.try_walk_out_u16_v2::<false, true>(
            &mut links,
            0,
            16,
            &[],
            &[],
            &book,
            n,
            &mut out,
        );
        assert_eq!(ok, step == 1);
        if ok {
            // Unavoidable rollback during the first page, then evacuation.
            assert_ne!(links, saved);
        } else {
            // A second orbit must force a precise restore and periodic replay.
            assert_eq!(links, saved);
            arena.walk_addresses(&mut links, 0, 16, &book, n, &mut out);
            assert_eq!(links, saved);
        }
        assert_eq!(out.len(), n);
        assert!(out == want);
    }

    #[test]
    fn longest_records_across_a_protected_page() {
        long_cycle(1);
    }

    #[test]
    fn second_orbit_restores_before_period_repeat() {
        long_cycle(2);
    }
}
