
// Reviewer probe (B5 review of #3527): repeat digits inside a 64-move group and
// block caps that cut a group, so the grouped return count and set_len prefix are
// exercised under Miri. Ranks avoid the exceptional 255 so no patch splits a span.
#[test]
fn reviewer_group_digit_and_cap() {
    let avx2 = Kernels::detect().avx2 && std::is_x86_feature_detected!("bmi2");
    #[cfg(miri)]
    assert!(avx2, "Miri needs -Ctarget-feature=+avx2,+bmi2,+bmi1");
    if !avx2 {
        return;
    }
    let init = std::array::from_fn::<u8, 256, _>(|i| i as u8);
    let mut a = init;
    let (mut s, mut expected) = (Vec::new(), Vec::new());
    let mut rng = 0x1234_5678u32;
    for i in 0..700 {
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        if i % 37 == 5 {
            s.push(0);
            expected.push(a[0]);
            continue;
        }
        let k = 1 + (rng >> 24) as usize % 254;
        a[..=k].rotate_right(1);
        s.push((k + 1) as u8);
        expected.push(a[0]);
    }
    for cap in [expected.len(), 699, 333, 100, 64, 63, 1] {
        let (mut out, mut hist) = (vec![7u8; 3], [9u32; 256]);
        // SAFETY: AVX2 and BMI2 were detected.
        let r = unsafe { fill(&init, cap, &s, &[], &mut out, &mut hist) };
        if cap == expected.len() {
            assert_eq!(r, Ok(cap));
        } else {
            assert_eq!(r, Err(ErrorKind::BlockTooLong));
        }
        assert!(out.len() <= cap);
        // Reads every exposed byte: an unwritten slot is UB under Miri.
        assert_eq!(out[..], expected[..out.len()]);
        assert_eq!(hist.iter().map(|&x| x as usize).sum::<usize>(), out.len());
    }
}
