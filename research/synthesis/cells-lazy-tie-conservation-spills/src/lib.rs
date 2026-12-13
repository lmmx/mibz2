#![deny(unsafe_op_in_unsafe_fn)]

//! Standalone probe for lazy tie-slot conservation and register-spill elimination on W16 Cells
//! (`grothendieckian-synthesis--cells-lazy-tie-conservation-spills`).

pub mod base;
pub mod cold_split;
pub mod tie_conserve;
pub mod v3;
pub mod v4;

pub use base::{column_to_recs, lf_walk_oracle, ProbeKernel, Refusal};
pub use tie_conserve::TieConservationCensus;

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_column(k0: &mut ProbeKernel, k1: &mut ProbeKernel, ll: &[u8], p: u32) {
        let n = ll.len();
        let recs = column_to_recs(ll);
        let expected = lf_walk_oracle(ll, p);
        let budget = n * 4 + 16;

        let mut out0 = vec![0xAAu8; n];
        k0.slots_lazy(n, &recs, p, budget, &mut out0).unwrap();
        let (w0, l0, c0) = k0.induce_lazy_splice(budget, &mut out0).unwrap();
        let peak0 = k0.lz_peak();
        let rules0 = k0.rule_bytes().to_vec();
        let arena0 = k0.arena_bytes().to_vec();
        k0.write_owned(w0, l0, n, &mut out0);
        assert_eq!(out0, expected, "lazy_splice mismatch ll={ll:?} p={p}");

        type InduceFn =
            fn(&mut ProbeKernel, usize, &mut Vec<u8>) -> Result<(u32, u32, usize), Refusal>;
        let arms: [(&str, InduceFn, bool); 18] = [
            ("lazy_tie_fresh", ProbeKernel::induce_lazy_tie_fresh, false),
            ("lazy_tie_conserve", ProbeKernel::induce_lazy_tie_conserve, false),
            ("lazy_cold_split", ProbeKernel::induce_lazy_cold_split, true),
            ("lazy_regime_split", ProbeKernel::induce_lazy_regime_split, true),
            ("lazy_tie_cold", ProbeKernel::induce_lazy_tie_cold, false),
            ("lazy_tie_full_cold", ProbeKernel::induce_lazy_tie_full_cold, false),
            ("lazy_v3_coldbump", ProbeKernel::induce_lazy_v3_coldbump, true),
            ("lazy_v3_tie_fresh", ProbeKernel::induce_lazy_v3_tie_fresh, false),
            ("lazy_v3_tie_full", ProbeKernel::induce_lazy_v3_tie_full, false),
            ("lazy_v3_regime_only", ProbeKernel::induce_lazy_v3_regime_only, true),
            ("lazy_v3_regime_tie", ProbeKernel::induce_lazy_v3_regime_tie, false),
            ("lazy_v3_regime_tie_full", ProbeKernel::induce_lazy_v3_regime_tie_full, false),
            ("lazy_v4_jt_only", ProbeKernel::induce_lazy_v4_jt_only, true),
            ("lazy_v4_leaf_clean", ProbeKernel::induce_lazy_v4_leaf_clean, true),
            ("lazy_v4_leaf_clean_v2", ProbeKernel::induce_lazy_v4_leaf_clean_v2, true),
            ("lazy_v4_leaf_tie_sl_ls", ProbeKernel::induce_lazy_v4_leaf_tie_sl_ls, false),
            ("lazy_v4_leaf_tie_fresh", ProbeKernel::induce_lazy_v4_leaf_tie_fresh, false),
            ("lazy_v4_leaf_tie_full", ProbeKernel::induce_lazy_v4_leaf_tie_full, false),
        ];

        for (name, func, exact_peak) in arms {
            let mut out1 = vec![0x55u8; n];
            k1.slots_lazy(n, &recs, p, budget, &mut out1).unwrap();
            let (w1, l1, c1) = func(k1, budget, &mut out1).unwrap();
            let peak1 = k1.lz_peak();
            assert_eq!((w1, l1, c1), (w0, l0, c0), "{name} header ll={ll:?} p={p}");
            assert_eq!(k1.rule_bytes(), rules0.as_slice(), "{name} rules ll={ll:?} p={p}");
            assert_eq!(k1.arena_bytes(), arena0.as_slice(), "{name} arena ll={ll:?} p={p}");
            if exact_peak {
                assert_eq!(peak1, peak0, "{name} peak {peak1} != {peak0} ll={ll:?} p={p}");
            } else {
                assert!(peak1 <= peak0, "{name} peak {peak1} > {peak0} ll={ll:?} p={p}");
            }
            k1.write_owned(w1, l1, n, &mut out1);
            assert_eq!(out1, expected, "{name} bytes ll={ll:?} p={p}");
        }
    }

    #[test]
    fn exhaustive_binary_through_10() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=10usize {
            let mut ll = vec![0u8; n];
            for mask in 0..(1u32 << n) {
                for (i, b) in ll.iter_mut().enumerate() {
                    *b = ((mask >> i) & 1) as u8;
                }
                for p in 0..n as u32 {
                    verify_column(&mut k0, &mut k1, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 18_434);
    }

    #[test]
    fn exhaustive_ternary_through_7() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=7usize {
            let total = 3usize.pow(n as u32);
            let mut ll = vec![0u8; n];
            for code in 0..total {
                let mut x = code;
                for b in &mut ll {
                    *b = (x % 3) as u8;
                    x /= 3;
                }
                for p in 0..n as u32 {
                    verify_column(&mut k0, &mut k1, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 21_324);
    }

    /// Find the smallest binary/ternary witnesses where phase-exit LS and phase-exit SL ties
    /// have stale winner slots, and prove constructively that omitting stale updates corrupts output.
    #[test]
    fn constructive_counterexamples_phase_exit_stale_slots() {
        let mut k = ProbeKernel::default();
        let mut found_ls: Option<(Vec<u8>, u32)> = None;
        let mut found_sl: Option<(Vec<u8>, u32)> = None;

        'search: for n in 2..=8usize {
            let total = 3usize.pow(n as u32);
            let mut ll = vec![0u8; n];
            for code in 0..total {
                let mut x = code;
                for b in &mut ll {
                    *b = (x % 3) as u8;
                    x /= 3;
                }
                let recs = column_to_recs(&ll);
                for p in 0..n as u32 {
                    let expected = lf_walk_oracle(&ll, p);
                    let budget = n * 4 + 16;
                    let mut out = vec![0u8; n];
                    k.slots_lazy(n, &recs, p, budget, &mut out).unwrap();
                    let st = k.census_lazy_ties(budget, &mut out).unwrap();

                    if found_ls.is_none() && st.phase_top_exit_stale_ls > 0 {
                        let mut out_bug = vec![0u8; n];
                        k.slots_lazy(n, &recs, p, budget, &mut out_bug).unwrap();
                        let buggy_failed = match k.induce_lazy_weaker_phase_exit::<1>(budget, &mut out_bug) {
                            Err(_) => true,
                            Ok((w, l, _)) => {
                                if l as usize != n {
                                    true
                                } else {
                                    k.write_owned(w, l, n, &mut out_bug);
                                    out_bug != expected
                                }
                            }
                        };
                        if buggy_failed {
                            found_ls = Some((ll.clone(), p));
                        }
                    }

                    if found_sl.is_none() && st.phase_bot_exit_stale_sl > 0 {
                        let mut out_bug = vec![0u8; n];
                        k.slots_lazy(n, &recs, p, budget, &mut out_bug).unwrap();
                        let buggy_failed = match k.induce_lazy_weaker_phase_exit::<2>(budget, &mut out_bug) {
                            Err(_) => true,
                            Ok((w, l, _)) => {
                                if l as usize != n {
                                    true
                                } else {
                                    k.write_owned(w, l, n, &mut out_bug);
                                    out_bug != expected
                                }
                            }
                        };
                        if buggy_failed {
                            found_sl = Some((ll.clone(), p));
                        }
                    }

                    if found_ls.is_some() && found_sl.is_some() {
                        break 'search;
                    }
                }
            }
        }

        let (ls_ll, ls_p) = found_ls.expect("must find minimal phase-exit LS stale witness");
        let (sl_ll, sl_p) = found_sl.expect("must find minimal phase-exit SL stale witness");
        eprintln!("Minimal phase-exit LS stale counterexample: ll={ls_ll:?} p={ls_p}");
        eprintln!("Minimal phase-exit SL stale counterexample: ll={sl_ll:?} p={sl_p}");

        // Confirm our exact `induce_lazy_tie_conserve` passes both witnesses byte-exact.
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        verify_column(&mut k0, &mut k1, &ls_ll, ls_p);
        verify_column(&mut k0, &mut k1, &sl_ll, sl_p);
    }
}
