// Tests only. Compile a control service into the observer image.
// No part of this definition is in a profile or the paid build.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
thread_local! {
    static POSITION_AUDIT: std::cell::RefCell<Vec<[u32;5]>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Kernel {
    fn control_for_order(
        &self,
        r: &crate::runs::ranks::Ranks,
        work: &[u8],
        avx: bool,
    ) -> (Self, Option<(Counts, u32, u32)>, Vec<u8>) {
        let mut old = Self::default();
        old.rle_meta.enabled = true;
        // Availability of the old 1024-word table must match. Unused
        // edge data need not agree, deliberately poison those words.
        old.edges.resize(self.edges.len(), 0x7fea_babd);
        let mut copy = work.to_vec();
        let result = old.ordinary_ranks(r, &mut copy, avx);
        POSITION_AUDIT.with(|a| assert!(a.borrow().is_empty()));
        (old, result, copy)
    }

    fn check_order(
        &self,
        r: &crate::runs::ranks::Ranks,
        work: &[u8],
        expected: (Self, Option<(Counts, u32, u32)>, Vec<u8>),
        got: Option<(Counts, u32, u32)>,
        report: bool,
    ) -> Option<(Option<usize>, usize, usize, u32)> {
        let (old, wanted, prior) = expected;
        assert_eq!(format!("{got:?}"), format!("{wanted:?}"));
        let (stats, _, bits) = got?;
        let m = r.m as usize;
        assert_eq!(&self.edges[..m], &old.edges[..m]);
        assert_eq!(self.lens, old.lens);
        assert_eq!(self.spelling, old.spelling);
        assert_eq!(self.inline16, old.inline16);
        assert_eq!(stats.bands, old.bands.len());
        let a = &self.rle_meta;
        let b = &old.rle_meta;
        assert_eq!(
            (a.first, a.ret_start, a.valid, a.raw_mass),
            (b.first, b.ret_start, b.valid, b.raw_mass)
        );
        assert!(a.aa_bands.is_empty());
        assert_eq!(a.suffix_bands.len(), b.suffix_bands.len());
        for (x, y) in a.suffix_bands.iter().zip(&b.suffix_bands) {
            assert_eq!((x.dst, x.span, x.a, x.max_j), (y.dst, y.span, y.a, y.max_j));
        }
        assert_eq!(a.interior_bands.len(), b.interior_bands.len());
        for (x, y) in a.interior_bands.iter().zip(&b.interior_bands) {
            assert_eq!((x.dst, x.span, x.code), (y.dst, y.span, y.code));
        }
        let offset = r.queues.heads.as_ref().unwrap().free_offset(STRIDE);
        assert_eq!(&work[..offset], &prior[..offset]);
        let records = POSITION_AUDIT.with(|a| std::mem::take(&mut *a.borrow_mut()));
        let used = !records.is_empty();
        let mut groups = 0;
        let mut max = 0;
        let mut extra = 0;
        let mut chunks = 0;
        let mut visited = vec![false; 65536];
        for [id, p, w, hi, dst] in records.iter().copied() {
            assert!(!std::mem::replace(&mut visited[id as usize], true));
            assert!(w > 0 && p % 1024 + w <= 1008 && (p + w) as usize * 2 <= offset);
            assert_eq!(hi & 65535, 0);
            let padded = (w + 31) & !31;
            assert!((p + padded) as usize * 2 <= offset + 62 && dst + padded <= r.m + 31);
            groups += padded / 32;
            max = max.max(id);
            extra += u32::from(id as usize > stats.open_nodes);
            chunks += u32::from(p % 1024 + padded > 1024);
            for t in 0..w {
                let j = 2 * (p + t) as usize;
                let lo = u16::from_le_bytes([work[j], work[j + 1]]);
                assert_eq!(hi | u32::from(lo), old.edges[(dst + t) as usize]);
            }
        }
        if used {
            assert!(self.bands.is_empty() && records.len() >= old.bands.len());
            assert!(max as usize <= stats.open_nodes + extra as usize);
            assert!(
                visited[stats.open_nodes + 1..stats.open_nodes + 1 + extra as usize]
                    .iter()
                    .all(|&v| v)
            );
        } else {
            assert!(self
                .bands
                .iter()
                .map(|v| v.0)
                .eq(old.bands.iter().map(|v| v.0)));
        }
        let mut checked = self.prefix_copy(m);
        checked.bands.clone_from(&old.bands);
        let result = checked.audit_prefix(r, work, bits);
        if report {
            let (end, hits, seen, flags) = result;
            eprintln!(
                "order {} {} {} {} {} {} {} {}",
                usize::from(used),
                records.len(),
                groups,
                extra,
                chunks,
                max,
                self.edges.len(),
                self.bands.capacity()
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
