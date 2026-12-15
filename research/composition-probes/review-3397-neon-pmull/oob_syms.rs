
/// Reviewer's addition: symbols above the alphabet (above `eob`, up to `u16::MAX`), which
/// a valid scan never yields but the kernels' `.min(255)` clamp is the bound for the
/// second-level index (`t < 224`) in `mtf_neon`, `front_neon` and their AVX2 twins
#[test]
fn miri_b5_review_out_of_alphabet_symbols() {
    let det = Kernels::detect();
    for (case, eob) in [20u16, 200, 257].into_iter().enumerate() {
        let mut syms = Vec::new();
        for (i, s) in [258u16, 300, 1000, 65535, 257, 256, 255, 2, 33, 34]
            .into_iter()
            .enumerate()
        {
            if s != eob {
                syms.push(s);
            }
            run_syms(1 + i as u32 % 3, &mut syms);
        }
        syms.push(eob);
        let b = Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: std::array::from_fn(|i| (255 - i) as u8),
            syms,
            eob,
            max_len: 900_000,
        };
        // (outside `Symbols`' domain the scalar kernel panics on its index, so there is
        // nothing to compare with: the SIMD kernels must only stay in bounds, which Miri checks)
        let (mut ll, mut c) = (Vec::new(), [0u32; 256]);
        let a = mtf::mtf(&b, &mut ll, &mut c, det);
        assert!(det == Kernels::scalar() || a.is_ok(), "case {case}: {a:?}");
        let mut r = Runs::default();
        if det != Kernels::scalar() {
            let _ = front(&b, &mut r, det);
        }
    }
}
