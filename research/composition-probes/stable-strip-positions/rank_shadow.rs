// Test-only reconstruction of the reference input, including its AA filter.
// A dense prefix of the retained indicator is a separate oracle for J1.
// All shadow editing takes place on copies. Never in a paid image.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Kernel {
    fn prefix_copy(&self, m: usize) -> Self {
        let mut k = Self::default();
        assert!(self.predecessor.is_none() && self.extra.is_empty());
        k.edges.extend_from_slice(&self.edges[..m]);
        k.bands.clone_from(&self.bands);
        k.inline16.clone_from(&self.inline16);
        k.lens.clone_from(&self.lens);
        k.spelling.clone_from(&self.spelling);
        k.rle_meta.clone_from(&self.rle_meta);
        k
    }

    fn audit_prefix(
        &self,
        r: &crate::runs::ranks::Ranks,
        work: &[u8],
        bits: u32,
    ) -> (Option<usize>, usize, usize, u32) {
        let (n, m, root) = (r.n, r.m as usize, r.mark);
        let mut reference = self.prefix_copy(m);
        let mut candidate = self.prefix_copy(m);
        let mut rank = vec![1u32; n + 1];
        rank[0] = 0;
        for s in r.strips.chunks_exact(3) {
            let i = 1 + s[0] as usize;
            rank[i..i + (s[2] >> 8) as usize].fill(0);
        }
        for i in 1..=n {
            rank[i] += rank[i - 1];
        }
        assert_eq!(rank[n], r.m);
        let heads = r.queues.heads.as_ref().unwrap();
        let queues = outq::PrefixQueues {
            out: &work[..heads.free_offset(STRIDE)],
            spill: &r.queues.spill,
            thin: &r.thin.0,
            heads,
        };
        let meta = &mut reference.rle_meta;
        meta.aa_bands.clear();
        let mut k = 0;
        let mut j = 0;
        let mut x = 0;
        let mut methods = 0u32;
        let mask = (1u32 << bits) - 1;
        let mut support = 0;
        for a in 0..256 {
            let lo = rank[x];
            x += r.rows.0[a] as usize;
            let hi = rank[x];
            meta.ret_start[a] = lo;
            meta.aa_band_starts[a] = meta.aa_bands.len() as u32;
            // CHECK_FRONT
            let thin = r.thin.0[a];
            if thin == 0 {
                continue;
            }
            let mut rows = vec![0; thin as usize];
            let mut reader =
                outq::ReaderOf::<CHUNK, STRIDE>::new(queues.out, queues.spill, queues.heads, a);
            reader.wire(&mut rows, 0);
            assert!(rows.windows(2).all(|p| p[0] < p[1]));
            assert!(rows.last().copied().unwrap() < r.m);
            // CHECK_SEGMENTS
            let end = k + thin;
            let mut used = rows.into_iter();
            while k < end {
                let b = self.bands[j];
                assert!(k < b.end() && b.end() <= end);
                let dst = b.dst();
                let span = b.end() - k;
                let edges = &self.edges[dst as usize..(dst + span) as usize];
                for &edge in edges {
                    assert_eq!(edge & mask, used.next().unwrap());
                    assert_eq!(edge >> bits, b.code());
                }
                let len = self.lens[b.code() as usize];
                methods |= 1
                    << (match len {
                        1 => 0,
                        2 => 1,
                        3 => 2,
                        16 => 3,
                        LONG => 4,
                        _ => 5,
                    });
                let first = edges[0] & mask;
                let last = edges[edges.len() - 1] & mask;
                if first < hi && last >= lo {
                    meta.aa_bands.push(interval_rle::AaBand {
                        dst,
                        span,
                        y_first: first,
                        y_last: last,
                    });
                }
                k = b.end();
                j += 1;
            }
            assert!(used.next().is_none());
        }
        assert_eq!(x, n);
        assert_eq!(k, r.m);
        assert_eq!(j, self.bands.len());
        meta.ret_start[256] = r.m;
        meta.aa_band_starts[256] = meta.aa_bands.len() as u32;
        // CHECK_STOP
        let old =
            interval_rle::edited_length::<false>(&mut reference, n, m, root, bits /*REF*/);
        let new =
            interval_rle::edited_length::<true>(&mut candidate, n, m, root, bits /*TEST*/);
        assert_eq!(old, new);
        assert_eq!(
            reference.rle_meta.before_sort,
            candidate.rle_meta.before_sort
        );
        assert_eq!(reference.rle_meta.hits, candidate.rle_meta.hits);
        assert_eq!(reference.rle_meta.revert, candidate.rle_meta.revert);
        assert_eq!(reference.rle_meta.edit_buf, candidate.rle_meta.edit_buf);
        assert_eq!(reference.edges, candidate.edges);
        assert_eq!(reference.lens, candidate.lens);
        assert_eq!(reference.inline16, candidate.inline16);
        assert_eq!(reference.spelling, candidate.spelling);
        (old, reference.rle_meta.hits.len(), support, methods)
    }
}
