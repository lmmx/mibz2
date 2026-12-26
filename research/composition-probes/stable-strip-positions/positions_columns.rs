    #[test]
    fn active_slice_limits_and_reuse() {
        let mut k = Kernel::default();
        let mut w = work();
        let mut fast = 0;
        let mut fallback = 0;
        let mut built = 0;
        let mut attempts = 0;
        let mut seed = 0x384b4a39170c1103u64;
        let mut rand = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        for s in [1, 5, 64, 127, 128, 129, 203, 204, 205, 255, 256, 257, 273, 503, 1023] {
            for a in [0u8, 43, 255] {
                for letters in [1, 2, 5, 16, 64] {
                    // Keep guards near coincident alphabet boundaries with
                    // both long thick strips and short alternating gaps.
                    let mut col = Vec::new();
                    for i in 0..s {
                        let x = a.wrapping_add((rand() % letters) as u8);
                        col.resize(col.len() + 17 + rand() % 47, x);
                        let n = 7 + rand() % 21;
                        for j in 0..n {
                            col.push(if (i + j) % 2 == 0 { 128 } else { 117 });
                        }
                    }
                    // Non-constant final alphabet including a thin primary.
                    for j in 0..171 {
                        col.push((129 + (j * 37) % 113) as u8);
                    }
                    let p = col.len() - 9;
                    attempts += 1;
                    let value = compare(&mut k, &mut w, &col, p, 16);
                    let mut cold = Kernel::default();
                    let mut scratch = work();
                    scratch.fill(0xe4);
                    let fresh = compare(&mut cold, &mut scratch, &col, p, 16);
                    assert_eq!(value, fresh);
                    if value.is_some() {
                        built += 1;
                        assert_eq!(cold.rle_meta.positioned, k.rle_meta.positioned);
                        if k.rle_meta.positioned {
                            fast += 1;
                        } else {
                            fallback += 1;
                        }
                    }
                }
            }
        }
        eprintln!("active slices {attempts} built {built} projected {fast} recovered {fallback}");
        assert!(fast > 0 && fallback > 0);
    }
