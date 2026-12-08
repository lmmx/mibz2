#![forbid(unsafe_code)]

pub mod fast_walk;
pub mod move_table;
pub mod varmove;

/// Reference exact inverse-BWT matching `mibz2::bwt::walk_back` for any finite `ll: &[u8]`
/// (including multicycle, periodic, fixed-point, and non-BWT arrays).
pub fn ref_walk_back(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
    let n = ll.len();
    if n == 0 {
        return Vec::new();
    }
    let mut cnt = [0u32; 256];
    for &c in ll {
        cnt[c as usize] += 1;
    }
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += cnt[c];
    }
    let mut lf = vec![0u32; n];
    for (i, &c) in ll.iter().enumerate() {
        let p = base[c as usize];
        base[c as usize] = p + 1;
        lf[i] = p;
    }
    let mut out = vec![0u8; n];
    let mut cur = orig_ptr as usize;
    for t in 0..n {
        out[n - 1 - t] = ll[cur];
        cur = lf[cur] as usize;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fast_walk::*;
    use crate::move_table::*;
    use crate::varmove::*;

    fn verify_all_variants(ll: &[u8], orig_ptr: u32, s: &mut MoveScratch) {
        let want = ref_walk_back(ll, orig_ptr);
        let mut m1 = MoveK::default();
        let mut m2 = MoveK::default();
        let mut m4 = MoveK::default();
        let mut m8 = MoveK::default();
        let mut m16 = Move16::default();
        let mut soa8 = SoaMoveK::default();
        let mut out = Vec::new();

        build_m1_from_ll(ll, &mut m1, s);
        double_move(&m1, &mut m2, s);
        double_move(&m2, &mut m4, s);
        double_move(&m4, &mut m8, s);
        double_move_8_to_16(&m8, &mut m16, s);

        // Unbalanced 1-lane & multi-lane checks across k in {1, 2, 4, 8, 16}
        walk_fixed_1lane(&m1, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m1 1-lane mismatch");

        walk_fixed_1lane(&m2, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m2 1-lane mismatch");
        walk_fixed_multilane::<4>(&mut m2, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m2 4-lane mismatch");

        walk_fixed_1lane(&m4, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m4 1-lane mismatch");
        walk_fixed_multilane::<4>(&mut m4, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m4 4-lane mismatch");

        walk_fixed_1lane(&m8, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m8 1-lane mismatch");
        walk_fixed_multilane::<4>(&mut m8, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m8 4-lane mismatch");
        walk_fixed_multilane::<8>(&mut m8, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m8 8-lane mismatch");
        walk_k8_4lane_fast(&mut m8, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m8 4-lane fast mismatch");
        walk_k8_8lane_fast(&mut m8, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m8 8-lane fast mismatch");

        SoaMoveK::from_packed(&m8, &mut soa8);
        walk_soa_multilane::<8>(&mut soa8, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "soa8 8-lane mismatch");

        walk_move16_multilane::<1>(&mut m16, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m16 1-lane mismatch");
        walk_move16_multilane::<8>(&mut m16, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m16 8-lane mismatch");
        let st16 = balance_move16(&mut m16, 2, s);
        assert!(st16.max_covered_after <= 4);
        let mut m16_aos = Move16Aos::default();
        Move16Aos::from_move16(&m16, &mut m16_aos);
        walk_k16_4lane_fast(&mut m16_aos, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m16_aos bal2 4-lane fast mismatch");

        // Balanced d = 2 on m4 and m8
        let mut m4_bal = m4.clone();
        let st4 = balance_move(&mut m4_bal, 2, s);
        assert!(st4.max_covered_after <= 4);
        walk_fixed_multilane::<4>(&mut m4_bal, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m4_bal d=2 4-lane mismatch");

        let mut m8_bal = m8.clone();
        let st8 = balance_move(&mut m8_bal, 2, s);
        assert!(st8.max_covered_after <= 4);
        walk_k8_4lane_fast(&mut m8_bal, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m8_bal d=2 4-lane fast mismatch");
        walk_k8_8lane_fast(&mut m8_bal, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "m8_bal d=2 8-lane fast mismatch");

        // Variable-depth VarMove (split_cap = 2, max_depth = 8) + Theorem 3 balancing (d = 9 > 8)
        let mut vm = VarMove::default();
        build_varmove_capped(&m1, 8, 2, &mut vm, s);
        let (mu, sum_len) = vm.audit_overlap_multiplicity();
        assert_eq!(sum_len, ll.len());
        assert!(mu <= vm.max_depth);
        walk_varmove_1lane(&vm, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "varmove 1-lane mismatch");
        walk_varmove_multilane::<8>(&mut vm, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "varmove 8-lane mismatch");

        let d_var = vm.max_depth + 1;
        let vst = balance_varmove(&mut vm, d_var, s);
        assert!(vst.potential_bound_ok);
        assert!(vst.max_covered_after <= 2 * d_var);
        walk_vm_4lane_fast(&mut vm, &m1, orig_ptr, &mut out, s);
        assert_eq!(out, want, "varmove balanced 4-lane fast mismatch");
    }

    #[test]
    fn stage0_exhaustive_binary_all_510() {
        let mut s = MoveScratch::default();
        let mut arrays = 0usize;
        let mut checks = 0usize;
        for n in 1..=8usize {
            for mask in 0..(1u32 << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                arrays += 1;
                for orig in 0..n as u32 {
                    verify_all_variants(&ll, orig, &mut s);
                    checks += 1;
                }
            }
        }
        assert_eq!(arrays, 510);
        assert_eq!(checks, 3586);
    }

    #[test]
    fn stage0_exhaustive_ternary_all_363() {
        let mut s = MoveScratch::default();
        let mut arrays = 0usize;
        for n in 1..=5usize {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut ll = Vec::with_capacity(n);
                for _ in 0..n {
                    ll.push((code % 3) as u8);
                    code /= 3;
                }
                arrays += 1;
                for orig in 0..n as u32 {
                    verify_all_variants(&ll, orig, &mut s);
                }
            }
        }
        assert_eq!(arrays, 363);
    }

    #[test]
    fn stage0_seeded_random_multicycle_500() {
        let mut s = MoveScratch::default();
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let alphabets = [1u64, 2, 4, 16, 256];
        for case in 0..500usize {
            let n = 9 + (next_u64() as usize % 2040);
            let sigma = alphabets[case % alphabets.len()];
            let mut ll = Vec::with_capacity(n);
            if case % 5 == 0 {
                // Run-heavy skewed sequence
                while ll.len() < n {
                    let c = (next_u64() % sigma) as u8;
                    let rlen = (1 + (next_u64() as usize % 32)).min(n - ll.len());
                    ll.resize(ll.len() + rlen, c);
                }
            } else {
                for _ in 0..n {
                    ll.push((next_u64() % sigma) as u8);
                }
            }
            let orig = (next_u64() as u32) % (n as u32);
            verify_all_variants(&ll, orig, &mut s);
            // Also test 16-lane walk on larger cases
            if n >= 512 {
                let want = ref_walk_back(&ll, orig);
                let mut m1 = MoveK::default();
                let mut m2 = MoveK::default();
                let mut m4 = MoveK::default();
                let mut m8 = MoveK::default();
                let mut m16 = Move16::default();
                let mut out = Vec::new();
                build_m1_from_ll(&ll, &mut m1, &mut s);
                double_move(&m1, &mut m2, &mut s);
                double_move(&m2, &mut m4, &mut s);
                double_move(&m4, &mut m8, &mut s);
                double_move_8_to_16(&m8, &mut m16, &mut s);
                walk_fixed_multilane::<16>(&mut m8, &m1, orig, &mut out, &mut s);
                assert_eq!(out, want, "seeded case {case} m8 16-lane mismatch");
                walk_move16_multilane::<16>(&mut m16, &m1, orig, &mut out, &mut s);
                assert_eq!(out, want, "seeded case {case} m16 16-lane mismatch");
            }
        }
    }

    #[test]
    fn stage0_theorem3_sharpness_counterexample() {
        let (mu, psi_before, psi_after, delta) = verify_theorem3_counterexample();
        assert_eq!(mu, 2);
        assert_eq!(psi_before, 2);
        assert_eq!(psi_after, 2);
        assert_eq!(delta, 0);
    }
}
