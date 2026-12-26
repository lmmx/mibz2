// Full old construction and new construction on the same initial
// input and work slice. Compare every live field before any edit.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[forbid(unsafe_code)]
impl Kernel {
    fn construct_ranks(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        out: &mut [u8],
        avx2: bool,
    ) -> Option<(Counts, u32, u32)> {
        let mut old = Self::default();
        old.rle_meta.enabled = self.rle_meta.enabled;
        let mut copy = out.to_vec();
        let expected = old.seal_trial::<false>(r, &mut copy, avx2);
        SEAL_VISITS.set([0; 4]);
        let result = self.seal_trial::<true>(r, out, avx2);
        assert_eq!(format!("{result:?}"), format!("{expected:?}"));
        assert_eq!(&copy[..], out);
        if result.is_some() {
            let n = r.m as usize;
            assert_eq!(old.edges[..n], self.edges[..n]);
            assert!(
                old.bands
                    .iter()
                    .map(|b| b.0)
                    .eq(self.bands.iter().map(|b| b.0))
            );
            assert_eq!(old.lens, self.lens);
            assert_eq!(old.inline16, self.inline16);
            assert_eq!(old.spelling, self.spelling);
            let (a, b) = (&old.rle_meta, &self.rle_meta);
            assert_eq!(a.enabled, b.enabled);
            assert_eq!(a.valid, b.valid);
            assert_eq!(a.first, b.first);
            assert_eq!(a.raw_mass, b.raw_mass);
            assert_eq!(a.ret_start, b.ret_start);
            assert_eq!(a.aa_band_starts, b.aa_band_starts);
            assert!(a.aa_bands.is_empty() && b.aa_bands.is_empty());
            assert_eq!(a.suffix_bands, b.suffix_bands);
            assert_eq!(a.interior_bands, b.interior_bands);
            if b.valid {
                let [requests, hits, bytes, scans] = SEAL_VISITS.get();
                let mut appearances = 0;
                let mut size = 0;
                for band in &self.bands {
                    let i = band.code() as usize;
                    if self.lens[i] == LONG {
                        appearances += 1;
                        size += long_word(&self.inline16[i], &self.spelling).len();
                    }
                }
                assert_eq!(requests, appearances);
                assert_eq!(scans, self.lens.iter().filter(|&&l| l == LONG).count());
                assert_eq!(scans + hits, requests);
                assert_eq!(bytes + self.spelling.len(), size);
            }
        }
        result
    }
}

thread_local! {
    static SEAL_VISITS: std::cell::Cell<[usize; 4]> = const { std::cell::Cell::new([0; 4]) };
}

#[forbid(unsafe_code)]
fn seal_visit(what: usize, amount: usize) {
    let mut counts = SEAL_VISITS.get();
    counts[what] += amount;
    SEAL_VISITS.set(counts);
}
