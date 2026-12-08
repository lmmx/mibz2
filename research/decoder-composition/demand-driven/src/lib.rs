//! Demand-driven selective construction and consumption challengers (`V9`–`V11`)
//! for `decoder-composition-capability` (2 December owner direction).
//!
//! 100% `#![forbid(unsafe_code)]`, zero external dependencies beyond `mibz2`.

#![forbid(unsafe_code)]

pub mod rle_crc;
pub mod v10_selective_open;
pub mod v11_tandem_dense;
pub mod v9_demand_fl;

#[cfg(test)]
mod tests {
    use crate::rle_crc::RleCrcStream;
    use crate::v10_selective_open::SelectiveOpenKernel;
    use crate::v11_tandem_dense::DemandTandemKernel;
    use crate::v9_demand_fl::DemandFlKernel;
    use mibz2::bwt::{self, InverseBwt, TVector};
    use mibz2::{crc, rle, Kernels};

    fn ref_invert_column(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
        let mut counts = [0u32; 256];
        for &b in ll {
            counts[usize::from(b)] += 1;
        }
        let mut tt = TVector::new();
        bwt::build(ll, &counts, &mut tt);
        let mut out = Vec::with_capacity(ll.len());
        bwt::walk(&tt, orig_ptr, &mut out);
        out
    }

    fn check_all_kernels_on_column(ll: &[u8], orig_ptr: u32) {
        let mut counts = [0u32; 256];
        for &b in ll {
            counts[usize::from(b)] += 1;
        }
        let expected = ref_invert_column(ll, orig_ptr);
        let mut got = Vec::new();

        // V9a (TAU=2, TAU=4) + V9b (4-lane TAU=2)
        let mut k9_2 = DemandFlKernel::<2, false>::default();
        k9_2.force_all = true;
        k9_2.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V9a(TAU=2) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );

        let mut k9_4 = DemandFlKernel::<4, false>::default();
        k9_4.force_all = true;
        k9_4.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V9a(TAU=4) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );

        let mut k9_4l = DemandFlKernel::<2, true>::default();
        k9_4l.force_all = true;
        k9_4l.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V9b(4L,TAU=2) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );

        // V10 (TAU=1 eager control, TAU=2 lazy singletons, TAU=4)
        let mut k10_1 = SelectiveOpenKernel::<1>::default();
        k10_1.force_all = true;
        k10_1.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V10(TAU=1) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );

        let mut k10_2 = SelectiveOpenKernel::<2>::default();
        k10_2.force_all = true;
        k10_2.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V10(TAU=2) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );

        let mut k10_4 = SelectiveOpenKernel::<4>::default();
        k10_4.force_all = true;
        k10_4.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V10(TAU=4) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );

        // V11 (1-lane SPAN=3, 4-lane SPAN=3, 4-lane SPAN=7)
        let mut k11_1 = DemandTandemKernel::<3, false>::default();
        k11_1.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V11a(SPAN=3) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );

        let mut k11_4_3 = DemandTandemKernel::<3, true>::default();
        k11_4_3.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V11b(4L,SPAN=3) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );

        let mut k11_4_7 = DemandTandemKernel::<7, true>::default();
        k11_4_7.invert(ll, &counts, orig_ptr, &mut got);
        assert_eq!(
            got,
            expected,
            "V11b(4L,SPAN=7) mismatch on len={} p={}",
            ll.len(),
            orig_ptr
        );
    }

    /// Exhaustive verification over ALL binary columns (n = 1..=10, 2,046 columns) and
    /// ALL ternary columns (n = 1..=6, 1,092 columns), checking EVERY orig_ptr (0..n),
    /// including all multi-cycle, periodic, fixed-point, and non-BWT columns!
    #[test]
    fn exhaustive_binary_and_ternary_columns_all_kernels() {
        let mut checks = 0usize;
        for n in 1..=10usize {
            for mask in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                for p in 0..n as u32 {
                    check_all_kernels_on_column(&ll, p);
                    checks += 1;
                }
            }
        }
        for n in 1..=6usize {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut ll = Vec::with_capacity(n);
                for _ in 0..n {
                    ll.push((code % 3) as u8);
                    code /= 3;
                }
                for p in 0..n as u32 {
                    check_all_kernels_on_column(&ll, p);
                    checks += 1;
                }
            }
        }
        assert!(checks > 24_000);
    }

    fn check_certified_bijection(perm: &[usize], labels: &[u8]) -> (usize, usize) {
        let n = perm.len();
        let mut iv_end = Vec::new();
        let mut iv_delta = Vec::new();
        let mut iv_byte = Vec::new();
        let mut i = 0;
        while i < n {
            let s = i;
            let d = (perm[s] as u32).wrapping_sub(s as u32);
            let c = labels[s];
            i += 1;
            while i < n && labels[i] == c && (perm[i] as u32).wrapping_sub(i as u32) == d {
                i += 1;
            }
            iv_end.push(i as u32);
            iv_delta.push(d);
            iv_byte.push(c);
        }
        let mut cache_hits = 0usize;
        let mut certificates = 0usize;
        for p0 in 0..n {
            // Ground truth
            let mut exp = Vec::with_capacity(n);
            let mut cur = p0;
            for _ in 0..n {
                exp.push(labels[cur]);
                cur = perm[cur];
            }
            // Verify two-sided slack certification at every tau in {2, 3}
            for tau in [2u32, 3u32] {
                let mut got = Vec::with_capacity(n);
                let mut y = p0 as u32;
                let mut rem = n;
                let mut cached: Option<(u32, u32, u32, Vec<u8>)> = None;
                while rem > 0 {
                    if let Some((a, b, d, ref w)) = cached {
                        if y >= a && y < b {
                            cache_hits += 1;
                            let take = w.len().min(rem);
                            got.extend_from_slice(&w[..take]);
                            y = y.wrapping_add(d);
                            rem -= take;
                            continue;
                        }
                    }
                    let y0 = y;
                    let mut lslack = u32::MAX;
                    let mut rslack = u32::MAX;
                    let mut w = Vec::new();
                    let max_k = 4.min(rem);
                    while w.len() < max_k {
                        let idx = iv_end.iter().position(|&e| y < e).unwrap();
                        let s = if idx == 0 { 0 } else { iv_end[idx - 1] };
                        let e = iv_end[idx];
                        let nl = lslack.min(y - s);
                        let nr = rslack.min(e - y);
                        if nl + nr < tau && w.len() >= 2 {
                            break;
                        }
                        lslack = nl;
                        rslack = nr;
                        w.push(iv_byte[idx]);
                        y = y.wrapping_add(iv_delta[idx]);
                        if lslack + rslack < tau {
                            break;
                        }
                    }
                    got.extend_from_slice(&w);
                    rem -= w.len();
                    if w.len() >= 2 && lslack + rslack >= tau {
                        let a = y0 - lslack;
                        let b = y0 + rslack;
                        let delta = y.wrapping_sub(y0);
                        // Check every certified row against the independent dense map.
                        // A witness row alone cannot establish an interval shortcut.
                        for x in a..b {
                            let mut cur = x as usize;
                            let mut word = Vec::new();
                            for _ in 0..w.len() {
                                word.push(labels[cur]);
                                cur = perm[cur];
                            }
                            assert_eq!(word, w);
                            assert_eq!(cur as u32, x.wrapping_add(delta));
                        }
                        certificates += 1;
                        cached = Some((a, b, delta, w));
                    }
                }
                assert_eq!(got, exp, "bijection mismatch n={} p0={} tau={}", n, p0, tau);
            }
        }
        (certificates, cache_hits)
    }

    /// Exhaustive verification of the Two-Sided Demand Certification Lemma over ALL
    /// 5,913 finite bijections for n = 1..=7 (every permutation of 0..n, multi-cycle &
    /// periodic, every orig_ptr, TAU in {2, 3}, checking the finite contract including nontrivial cached intervals).
    #[test]
    fn exhaustive_all_5913_finite_bijections_two_sided_certification() {
        fn next_perm(a: &mut [usize]) -> bool {
            if a.len() < 2 {
                return false;
            }
            let mut i = a.len() - 2;
            while a[i] >= a[i + 1] {
                if i == 0 {
                    return false;
                }
                i -= 1;
            }
            let mut j = a.len() - 1;
            while a[j] <= a[i] {
                j -= 1;
            }
            a.swap(i, j);
            a[i + 1..].reverse();
            true
        }

        let mut bijections = 0usize;
        let mut total_certificates = 0usize;
        let mut total_hits = 0usize;
        for n in 1..=7usize {
            let mut perm: Vec<usize> = (0..n).collect();
            loop {
                bijections += 1;
                for labels in [
                    (0..n).map(|i| (i % 3) as u8).collect::<Vec<_>>(),
                    vec![0; n],
                    (0..n).map(|i| (i / 2) as u8).collect::<Vec<_>>(),
                ] {
                    let (certificates, hits) = check_certified_bijection(&perm, &labels);
                    total_certificates += certificates;
                    total_hits += hits;
                }
                if !next_perm(&mut perm) {
                    break;
                }
            }
        }
        assert_eq!(bijections, 5913);
        assert!(total_certificates > 0);
        assert!(total_hits > 0);
    }

    /// The frozen contract also calls for 1,000 larger random finite bijections.
    #[test]
    fn seeded_1000_finite_bijections_certification() {
        let mut rng = 0xc037_1f1c_a7e5_0001u64;
        let mut next = || {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            rng
        };
        for case in 0..1000 {
            let n = 8 + (next() as usize % 249);
            let mut perm: Vec<usize> = (0..n).collect();
            for i in (1..n).rev() {
                perm.swap(i, next() as usize % (i + 1));
            }
            let labels: Vec<u8> = (0..n)
                .map(|i| if case % 2 == 0 { 0 } else { (i / 4 % 3) as u8 })
                .collect();
            check_certified_bijection(&perm, &labels);
        }
    }

    /// Seeded stress test on larger multi-cycle, periodic, and run-heavy BWT columns
    /// (n in [256, 2048]) exercising 4-lane anchor-split paths (`V9b`, `V10`, `V11b`)
    /// and direct `RleCrcStream` parity.
    #[test]
    fn seeded_multilane_periodic_and_stream_rle_crc_stress() {
        let mut rng = 0xdead_beef_cafe_1234u64;
        let kernels = Kernels::detect();
        for case in 0..200usize {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let n = 260 + ((rng >> 32) as usize % 900);
            let mut ll = Vec::with_capacity(n);
            if case % 5 == 0 {
                // Periodic / high-run column (triggers thick strips & periodic cycles)
                let period = 1 + (case % 17);
                for i in 0..n {
                    ll.push(((i / period) % 6) as u8);
                }
            } else if case % 5 == 1 {
                // Single-byte run-only column
                ll.resize(n, (case & 0xFF) as u8);
            } else {
                // Run-clustered synthetic BWT column
                while ll.len() < n {
                    rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let sym = ((rng >> 56) as u8) & 15;
                    let rlen = 1 + (((rng >> 40) as usize) % 32);
                    let take = rlen.min(n - ll.len());
                    ll.resize(ll.len() + take, sym);
                }
            }
            let p = ((rng >> 16) as u32) % (n as u32);
            check_all_kernels_on_column(&ll, p);

            // Also verify V9a direct `RleCrcStream` against `ref_invert_column` + `rle::unrle` + `crc`.
            let exp_bwt = ref_invert_column(&ll, p);
            let mut exp_dec = Vec::new();
            let exp_crc =
                rle::unrle(&exp_bwt, &mut exp_dec, kernels).map(|()| crc::crc32(&exp_dec, kernels));

            let mut k9 = DemandFlKernel::<2, false>::default();
            k9.force_all = true;
            let mut stream = RleCrcStream::new(kernels);
            let mut got_dec = Vec::new();
            k9.intervals.build_from_column(&ll, &[]);
            let got_crc = k9.walk_1lane_stream_rle_crc(p, &mut stream, &mut got_dec);
            assert_eq!(got_crc, exp_crc, "stream CRC/err mismatch case={}", case);
            if exp_crc.is_ok() {
                assert_eq!(got_dec, exp_dec, "stream RLE1 mismatch case={}", case);
            }
        }
    }
}
