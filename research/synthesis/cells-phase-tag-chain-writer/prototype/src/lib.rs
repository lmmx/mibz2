#![forbid(unsafe_code)]

pub mod bands;
pub mod phase_tag;
pub mod scalar;
pub mod treap;

#[cfg(test)]
mod tests {
    use crate::bands::{column_to_records, extract_bands};
    use crate::phase_tag::{run_phase_tag, TagMode};
    use crate::scalar::run_scalar;
    use mibz2::bwt::{self, TVector};

    fn bwt_walk_reference(ll: &[u8], p: u32) -> Vec<u8> {
        let mut counts = [0u32; 256];
        for &b in ll {
            counts[b as usize] += 1;
        }
        let mut tt = TVector::new();
        bwt::build(ll, &counts, &mut tt);
        let mut out = Vec::new();
        bwt::walk(&tt, p, &mut out);
        out
    }

    fn verify_column_all_modes(ll: &[u8], p: u32, check_geometry: bool) {
        let recs = column_to_records(ll);
        let bands = extract_bands(&recs, ll.len(), p).expect("extract_bands");
        let walk_out = bwt_walk_reference(ll, p);

        let mut scalar_out = Vec::new();
        let scalar_res = run_scalar(&bands, ll.len(), &mut scalar_out, None).expect("scalar");
        assert_eq!(
            scalar_out, walk_out,
            "scalar mismatch vs bwt::walk on ll={ll:?} p={p}"
        );

        for mode in [
            TagMode::TernaryW16,
            TagMode::TernaryNoW16,
            TagMode::BinaryW16,
            TagMode::NaryPhaseRecord,
        ] {
            let mut phase_out = Vec::new();
            let phase_res = run_phase_tag(&bands, ll.len(), mode, &mut phase_out, check_geometry)
                .unwrap_or_else(|e| panic!("mode {:?} failed on ll={ll:?} p={p}: {e}", mode));

            assert_eq!(
                phase_out, scalar_out,
                "output mismatch in mode {:?} on ll={ll:?} p={p}",
                mode
            );
            assert_eq!(
                phase_res.stats.cuts, scalar_res.stats.cuts,
                "logical cuts mismatch in mode {:?} on ll={ll:?} p={p}",
                mode
            );
            assert_eq!(
                phase_res.stats.period, scalar_res.stats.period,
                "period mismatch in mode {:?} on ll={ll:?} p={p}",
                mode
            );

            if check_geometry {
                let target_cuts: Vec<(usize, usize)> = phase_res
                    .snapshots
                    .iter()
                    .map(|s| (s.cuts, s.self_closures))
                    .collect();
                let mut tmp_out = Vec::new();
                let scalar_geo =
                    run_scalar(&bands, ll.len(), &mut tmp_out, Some(&target_cuts)).unwrap();
                assert_eq!(
                    phase_res.snapshots.len(),
                    scalar_geo.snapshots.len(),
                    "snapshot count mismatch in mode {:?} on ll={ll:?} p={p}",
                    mode
                );
                for (ps, ss) in phase_res.snapshots.iter().zip(scalar_geo.snapshots.iter()) {
                    assert_eq!(
                        ps, ss,
                        "geometry snapshot mismatch at cuts={} sc={} in mode {:?} on ll={ll:?} p={p}",
                        ps.cuts, ps.self_closures, mode
                    );
                }
            }
        }
    }

    #[test]
    fn exhaustive_binary_columns_n2_to_n9_with_geometry() {
        let mut tested = 0usize;
        for n in 2..=9usize {
            let total = 1usize << n;
            let mut ll = vec![0u8; n];
            for mask in 0..total {
                for i in 0..n {
                    ll[i] = if (mask >> i) & 1 != 0 { b'b' } else { b'a' };
                }
                // Test every primary row `p` for n <= 7, and 3 spread rows for n = 8..9.
                if n <= 7 {
                    for p in 0..n as u32 {
                        verify_column_all_modes(&ll, p, true);
                        tested += 1;
                    }
                } else {
                    for p in [0u32, (n / 2) as u32, (n - 1) as u32] {
                        verify_column_all_modes(&ll, p, true);
                        tested += 1;
                    }
                }
            }
        }
        assert!(tested > 3000, "tested={tested}");
    }

    #[test]
    fn exhaustive_ternary_columns_n2_to_n6_with_geometry() {
        let mut tested = 0usize;
        for n in 2..=6usize {
            let total = 3usize.pow(n as u32);
            let mut ll = vec![0u8; n];
            for mut code in 0..total {
                for i in 0..n {
                    ll[i] = b'a' + (code % 3) as u8;
                    code /= 3;
                }
                for p in [0u32, (n / 2) as u32, (n - 1) as u32] {
                    verify_column_all_modes(&ll, p, true);
                    tested += 1;
                }
            }
        }
        assert!(tested > 2000, "tested={tested}");
    }

    #[test]
    fn adversarial_long_streaks_marks_ties_self_and_nested_tags() {
        // 1. Long one-turn streak (top winner of width 200 beating 150 width-1 losers, with
        //    mark placed at start, middle, and end of the loser suffix, and tie at the end).
        let mut col = Vec::new();
        for i in 0..150u8 {
            col.push(b'a' + (i % 20));
        }
        // Big rightmost run of 'a' (width 200) -> top winner at right end of Top order, NOT
        // rightmost in Bottom order (so it actually beats all 'b'..'t' losers in one turn!).
        col.extend(std::iter::repeat_n(b'a', 200));
        for &p in &[0u32, 1, 75, 148, 149, 150, 250, 349] {
            verify_column_all_modes(&col, p, true);
        }

        // 2. Alternating long top-wins and bottom-wins phases piling BOTH left and right tags
        //    onto interior bands before they ever surface.
        let mut col2 = Vec::new();
        for rep in 0..6 {
            col2.extend(std::iter::repeat_n(b'A', 40 + rep * 3));
            for k in 0..35u8 {
                col2.push(b'b' + (k % 15));
            }
            col2.extend(std::iter::repeat_n(b'~', 55 + rep * 2));
        }
        col2.push(b'A');
        for &p in &[0u32, 42, 110, (col2.len() / 2) as u32, (col2.len() - 1) as u32] {
            verify_column_all_modes(&col2, p, true);
        }

        // 3. Periodic / multi-rotation column `(ab)^k a` (tests self-barrier without
        //    quotient/remainder full-rotation logic — must stay 100% byte-exact!).
        let mut per = Vec::new();
        for _ in 0..30 {
            per.push(b'a');
            per.push(b'b');
        }
        per.push(b'a');
        for &p in &[0u32, 1, 30, 60] {
            verify_column_all_modes(&per, p, true);
        }

        // 4. Exact-power / short-period column (multiple disjoint cycles, p < n).
        let mut sp = Vec::new();
        for _ in 0..8 {
            sp.extend_from_slice(b"abcabc");
        }
        for &p in &[0u32, 1, 5, 23, 47] {
            verify_column_all_modes(&sp, p, true);
        }
    }

    #[test]
    fn budget_refusal_matches_scalar_exactly() {
        // Primitive column with a long one-turn streak (ends with 120 'a's, not 'z'!).
        let mut col = Vec::new();
        for i in 0..80u8 {
            col.push(b'b' + (i % 12));
        }
        col.extend(std::iter::repeat_n(b'a', 120));
        let recs = column_to_records(&col);
        let bands = extract_bands(&recs, col.len(), 37).unwrap();
        let mut out_s = Vec::new();
        let full = run_scalar(&bands, col.len(), &mut out_s, None).unwrap();
        let exact_cuts = full.stats.cuts;
        assert!(exact_cuts >= bands.rr - 1);

        // At budget == exact_cuts: both succeed and match bytes.
        let mut out_p = Vec::new();
        let ok_p = run_phase_tag(&bands, exact_cuts, TagMode::TernaryW16, &mut out_p, false);
        assert!(ok_p.is_ok(), "ok_p={ok_p:?}");
        assert_eq!(out_p, out_s);

        // At budget == exact_cuts - 1: both refuse with "budget".
        let err_s = run_scalar(&bands, exact_cuts - 1, &mut out_s, None);
        let err_p = run_phase_tag(&bands, exact_cuts - 1, TagMode::TernaryW16, &mut out_p, false);
        assert_eq!(err_s.unwrap_err(), "budget");
        assert_eq!(err_p.unwrap_err(), "budget");
    }
}
