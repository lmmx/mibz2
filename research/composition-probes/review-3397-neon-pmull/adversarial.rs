
// ---- Independent B5 review of #3397 (reviewer's adversarial differential, Miri-sized) ----
// Random and boundary symbol streams through the detected kernels (NEON on aarch64) against
// the scalar MTF and through `check_block` (every front kernel, the fill, the records).
#[test]
fn miri_b5_review_neon_adversarial() {
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = move |m: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % m
    };
    let det = Kernels::detect();
    let mut r = Runs::default();
    let mut seen = Seen::default();
    let cases = if cfg!(miri) { 160 } else { 20_000 };
    for case in 0..cases {
        let eob = 2 + rnd(256) as u16; // 2..=257
        let mut s2u = [0u8; 256];
        for (i, v) in s2u.iter_mut().enumerate() {
            *v = (i as u8).wrapping_mul(37).wrapping_add(case as u8);
        }
        let len = rnd(if cfg!(miri) { 300 } else { 3000 }) as usize;
        let mut syms = Vec::with_capacity(len + 1);
        for _ in 0..len {
            let s = match rnd(10) {
                0..=3 => rnd(2) as u16,                          // RUNA / RUNB
                4..=7 if eob > 2 => 2 + rnd(eob as u64 - 2) as u16, // a literal
                8 => [2u16, 32, 33, 34, 48, 255, 256][rnd(7) as usize].min(eob - 1).max(2),
                _ => 2 + rnd(255) as u16,
            };
            syms.push(s);
        }
        if rnd(5) != 0 {
            syms.push(eob);
        }
        let max_len = match rnd(4) {
            0 => 1 + rnd(64) as usize,
            1 => len + rnd(130) as usize,
            _ => 1 + rnd(4 * len as u64 + 1) as usize,
        };
        let b = Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: s2u,
            syms,
            eob,
            max_len,
        };
        // MTF: detected against scalar (result, then bytes and counts)
        let (mut l1, mut c1, mut l2, mut c2) = (Vec::new(), [0u32; 256], Vec::new(), [0u32; 256]);
        let a = mtf::mtf(&b, &mut l1, &mut c1, det);
        let s = mtf::mtf_scalar(&b, &mut l2, &mut c2);
        assert_eq!(a, s, "case {case}: mtf result");
        if s.is_ok() {
            assert!(l1 == l2 && c1 == c2, "case {case}: mtf bytes/counts");
        }
        // The front: only streams that end (front needs an EOB for an Ok)
        if b.syms.last() == Some(&eob) {
            check_block(&b, &mut r, &mut seen, &format!("b5 case {case}"));
        }
    }
    // The 64-byte short-run store at its exact bound: n literals, then a run of `run`
    // rows, with max_len = n + run + slack for slack in 0..=64 (the store needs n + 64 <= max)
    for n in [0usize, 1, 15, 16, 63, 64, 65] {
        for run in [1u32, 2, 3, 31, 63, 64, 65] {
            for slack in [0usize, 1, 32, 63, 64, 65] {
                let mut syms: Vec<u16> = (0..n).map(|i| 2 + (i % 40) as u16).collect();
                run_syms(run, &mut syms);
                syms.push(5);
                syms.push(257);
                let b = Symbols {
                    crc: 0,
                    orig_ptr: 0,
                    seq_to_unseq: std::array::from_fn(|i| i as u8),
                    syms,
                    eob: 257,
                    max_len: n + run as usize + 1 + slack,
                };
                let (mut l1, mut c1, mut l2, mut c2) =
                    (Vec::new(), [0u32; 256], Vec::new(), [0u32; 256]);
                let a = mtf::mtf(&b, &mut l1, &mut c1, det);
                let s = mtf::mtf_scalar(&b, &mut l2, &mut c2);
                assert_eq!(a, s, "n {n} run {run} slack {slack}");
                assert!(l1 == l2 && c1 == c2, "n {n} run {run} slack {slack}");
                check_block(&b, &mut r, &mut seen, &format!("b5 n {n} run {run} slack {slack}"));
            }
        }
    }
}
