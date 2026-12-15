// Independent digit expansion for checking the two packed producers.
// Does not require a syntactically valid Huffman header or BWT cycle.
pub(crate) fn deposit_audit() {
    use crate::block::{CompactSymbols, SymBuf};
    let mut b = CompactSymbols {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq: std::array::from_fn(|i| i as u8),
        syms: SymBuf::default(),
        eob: 257,
        max_len: 900_000,
    };
    let mut f = Runs::default();
    assert!(front_fast(Kernels::detect()));
    let mut cases = 0u64;
    let mut count = 0usize;
    let mut want = Vec::new();
    let mut check = |s: &[u8]| {
        b.syms.bytes.clear();
        b.syms.bytes.extend_from_slice(s);
        want.clear();
        let mut rank = 1u32;
        let mut n = 0u32;
        let mut w = 0u32;
        let mut bit = 1u32;
        for &v in s.iter().chain([255].iter()) {
            if v < 2 {
                w += u32::from(v + 1) * bit;
                bit <<= 1;
            } else {
                if w > 0 {
                    want.push((w << 8) | rank);
                    n += w;
                }
                rank = v.into();
                w = 1;
                bit = 1;
            }
        }
        // SAFETY: features checked, input sizes bounded by the
        // generators. Within the normal compact alphabet.
        let got = unsafe { deposit(&b, &b.syms.bytes, &mut f) };
        if n > 900000 {
            if got.is_some() {
                assert!(unsafe { dense_step(&b, &mut f) }.is_none());
            }
        } else {
            assert!(got.is_some(), "unexpected decline at {s:?}");
            assert_eq!(f.split.events, want);
            count += want.len();
        }
        cases += 1;
    };
    for shift in 0..8 {
        let mut s = vec![254; shift];
        for code in 0..3usize.pow(10) {
            let mut v = code;
            s.truncate(shift);
            for j in 0..10 {
                let x = v % 3;
                s.push(if x == 2 {
                    [2, 16, 17, 31, 32, 33, 254, 255][j & 7]
                } else {
                    x as u8
                });
                v /= 3;
            }
            check(&s);
        }
    }
    for start in 0..=65 {
        for k in 0..=23 {
            for pattern in 0..4 {
                for tail in 0..8 {
                    let mut s = vec![37; start];
                    for bit in 0..k {
                        s.push(match pattern {
                            0 => 0,
                            1 => 1,
                            2 => bit & 1,
                            _ => (bit >> 1) & 1,
                        });
                    }
                    s.extend(std::iter::repeat_n(251, tail));
                    if !s.is_empty() {
                        check(&s);
                    }
                }
            }
        }
    }
    println!("delimiter cases {cases} reference events {count}");
}
