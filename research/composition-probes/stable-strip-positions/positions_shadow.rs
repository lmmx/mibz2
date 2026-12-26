#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Kernel {
    fn original(
        &self,
        ranks: &crate::runs::ranks::Ranks,
        work: &[u8],
        avx: bool,
    ) -> (Self, Option<(Counts, u32, u32)>, Vec<u8>) {
        let mut k = Self::default();
        k.rle_meta.enabled = true;
        // Same initialized length for the small-table decision. Any
        // other old workspace contents must be irrelevant.
        k.edges.resize(self.edges.len(), 0xefc1_ab00);
        let mut copy = work.to_vec();
        let built = k.ordinary_ranks(ranks, &mut copy, avx);
        assert!(!k.rle_meta.positioned);
        (k, built, copy)
    }

    fn check_positions(
        &self,
        r: &crate::runs::ranks::Ranks,
        work: &[u8],
        prior: (Self, Option<(Counts, u32, u32)>, Vec<u8>),
        got: Option<(Counts, u32, u32)>,
        report: bool,
    ) -> Option<(Option<usize>, usize, usize, u32)> {
        let (k, built, orig) = prior;
        assert_eq!(format!("{built:?}"), format!("{got:?}"));
        let (stats, _, bits) = got?;
        let m = r.m as usize;
        assert_eq!(&k.edges[..m], &self.edges[..m]);
        assert_eq!(self.spelling, k.spelling);
        assert_eq!(self.inline16, k.inline16);
        assert_eq!(self.lens, k.lens);
        assert!(self
            .bands
            .iter()
            .map(|v| v.0)
            .eq(k.bands.iter().map(|v| v.0)));
        let a = &self.rle_meta;
        let b = &k.rle_meta;
        assert_eq!(
            (a.first, a.ret_start, a.valid, a.raw_mass),
            (b.first, b.ret_start, b.valid, b.raw_mass)
        );
        assert!(a.aa_bands.is_empty());
        if a.positioned {
            assert!(a.suffix_bands.is_empty() && a.interior_bands.is_empty());
            for x in &a.hits {
                let n = x.j >> 16;
                assert!(n > 0 && x.row + n <= r.m && (x.j & 65535) <= 1026);
            }
        } else {
            assert!(a.hits.is_empty());
            assert_eq!(a.suffix_bands.len(), b.suffix_bands.len());
            for (x, y) in a.suffix_bands.iter().zip(&b.suffix_bands) {
                assert_eq!((x.dst, x.span, x.a, x.max_j), (y.dst, y.span, y.a, y.max_j));
            }
            assert_eq!(a.interior_bands.len(), b.interior_bands.len());
            for (x, y) in a.interior_bands.iter().zip(&b.interior_bands) {
                assert_eq!((x.dst, x.span, x.code), (y.dst, y.span, y.code));
            }
        }
        let limit = r.queues.heads.as_ref().unwrap().free_offset(STRIDE);
        assert_eq!(&work[..limit], &orig[..limit]);
        let result = self.audit_prefix(r, work, bits, &k);
        if report {
            let (end, hits, seen, flags) = result;
            eprintln!(
                "resolved {} {} {} {} {} {}",
                usize::from(a.positioned),
                a.hits.len(),
                a.hits.iter().map(|h| h.j >> 16).sum::<u32>(),
                b.suffix_bands.len(),
                b.interior_bands.len(),
                stats.open_nodes
            );
            eprintln!(
                "query {} {} {} {} {} {}",
                stats.retained,
                bits,
                end.unwrap_or(0),
                hits,
                seen,
                flags
            );
        }
        Some(result)
    }
}
