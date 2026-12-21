// Appended only to an offline test copy of programme.rs.
#[cfg(test)]
mod constructor_boundaries {
    use super::*;

    fn check(ll: &[u8], a: &mut Affine, w: &mut Wave) {
        let r = Runs::of_column(ll);
        // A stable sort of row numbers is independent of bucket cursors.
        let mut psi: Vec<_> = ll
            .iter()
            .enumerate()
            .map(|(i, &c)| ((i as u32) << 8) | u32::from(c))
            .collect();
        psi.sort_by_key(|v| v & 255);
        a.build::<false, false>(&r);
        a.verify(&psi, false, false);
        a.build::<true, false>(&r);
        a.verify(&psi, true, false);
        a.build::<true, true>(&r);
        a.verify(&psi, true, true);
        w.build(&r);
        w.verify(&psi);
        let mut tt = vec![u32::MAX; ll.len()];
        catalogue_kernels::run_lanes_scatter(ll, r.histogram(), &mut tt);
        assert_eq!(tt, psi);
    }

    #[test]
    fn arbitrary_columns() {
        let mut a = Affine::default();
        let mut w = Wave::default();
        for len in 1..=8 {
            for mut mask in 0..3_usize.pow(len) {
                let ll: Vec<_> = (0..len)
                    .map(|_| {
                        let c = [0u8, 129, 255][mask % 3];
                        mask /= 3;
                        c
                    })
                    .collect();
                check(&ll, &mut a, &mut w);
            }
        }
        for size in [1, 15, 16, 17, 126, 127, 128, 253, 254, 255, 256, 900000] {
            check(&vec![255; size], &mut a, &mut w);
        }
        let descending: Vec<_> = (0..=255u8).rev().cycle().take(900000).collect();
        check(&descending, &mut a, &mut w);
        check(&[0], &mut a, &mut w);
    }

    #[test]
    fn symbol_256_exception() {
        let b = Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: std::array::from_fn(|i| i as u8),
            syms: vec![256, 255, 256, 0, 1, 257],
            eob: 257,
            max_len: 900000,
        };
        let compact = compact(&b);
        assert_eq!(compact.syms.pos256, [0, 2]);
        let mut ll = Vec::new();
        let mut hist = [0; 256];
        mtf::mtf_scalar(&b, &mut ll, &mut hist).unwrap();
        let mut got = Vec::new();
        let mut counts = [0; 256];
        mtf::mtf_compact(&compact, &mut got, &mut counts, Kernels::detect()).unwrap();
        assert_eq!((ll, hist), (got, counts));
    }
}

#[cfg(test)]
#[test]
fn constructor_boundaries_scanner() {
    use crate::stream::CompactEvent;
    let data = std::fs::read(std::env::var("WIKIDATA_BZ2").unwrap()).unwrap();
    let mut wide = Scanner::new(SliceSource(&data));
    let mut narrow = Scanner::new(SliceSource(&data));
    let mut blocks = 0;
    let mut bytes = 0;
    while let Event::Block { symbols: b, .. } = wide.next(Vec::new()).unwrap() {
        let CompactEvent::Block { symbols: c, .. } =
            narrow.next_compact(SymBuf::default()).unwrap()
        else {
            panic!("missing compact block")
        };
        let expected = compact(&b);
        assert_eq!(expected.syms, c.syms);
        assert_eq!(expected.orig_ptr, c.orig_ptr);
        assert_eq!(expected.crc, c.crc);
        assert_eq!(expected.max_len, c.max_len);
        assert_eq!(expected.eob, c.eob);
        assert_eq!(expected.seq_to_unseq, c.seq_to_unseq);
        blocks += 1;
        bytes += c.syms.bytes.len();
    }
    assert!(matches!(
        narrow.next_compact(SymBuf::default()).unwrap(),
        CompactEvent::Done
    ));
    assert_eq!((blocks, bytes), (431, 24978868));
}
