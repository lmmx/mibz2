// Reviewer differential (independent B5 review, 18 December 2026).
// Append to the staged src/mtf/dates/checks.rs; see B5_REVIEW.md.

#[test]
fn reviewer_extremes() {
    if !(Kernels::detect().avx2 && std::is_x86_feature_detected!("bmi2")) {
        return;
    }
    let pats: [fn(usize, &mut u64) -> usize; 6] = [
        |_, _| 255,
        |_, _| 1,
        |i, _| if i % 2 == 0 { 1 } else { 255 },
        |i, _| 1 + (i % 255),
        |i, _| 255 - (i % 255),
        |_, x| { *x ^= *x << 13; *x ^= *x >> 7; *x ^= *x << 17; 1 + (*x % 255) as usize },
    ];
    for (p, f) in pats.iter().enumerate() {
        let init = std::array::from_fn::<u8, 256, _>(|i| (i as u8).wrapping_mul(97).wrapping_add(p as u8));
        let mut a = init;
        let (mut q, mut data) = Queue::new(&init);
        let mut x = 0x9e3779b97f4a7c15u64 + p as u64;
        for i in 0..400_000 {
            let k = f(i, &mut x);
            a[..=k].rotate_right(1);
            // SAFETY: AVX2 and BMI2 detected; k in 1..=255.
            assert_eq!(unsafe { q.shift(&mut data, k as u8) }, a[0], "pattern {p} move {i}");
        }
        // Also via fill against the naive decoder (no runs; rank 255 via pos256).
        let mut x = 7u64 + p as u64;
        let mut bytes = Vec::new();
        let mut rare = Vec::new();
        let mut b = init;
        let mut exp = Vec::new();
        for i in 0..100_000 {
            let k = f(i, &mut x);
            b[..=k].rotate_right(1);
            exp.push(b[0]);
            if k == 255 { rare.push(bytes.len() as u32); bytes.push((i % 256) as u8); } else { bytes.push((k + 1) as u8); }
        }
        let (mut out, mut hist) = (Vec::new(), [0u32; 256]);
        // SAFETY: AVX2 and BMI2 detected.
        let n = unsafe { fill(&init, exp.len(), &bytes, &rare, &mut out, &mut hist) };
        assert_eq!(n, Ok(exp.len()));
        assert_eq!(out, exp, "fill pattern {p}");
    }
}
