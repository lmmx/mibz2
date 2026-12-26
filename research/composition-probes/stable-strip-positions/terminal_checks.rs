#[cfg(test)]
mod rank_prefix_tests {
    use super::*;

    #[test]
    fn all_halves() {
        let input = std::array::from_fn(|i| (i * 73 + 82) as u8);
        let mut out = [0; 32];
        for h in 0..65536 {
            put32(&input, &mut out, h << 16);
            for (a, x) in input.chunks_exact(2).zip(&out) {
                assert_eq!(*x, (h << 16) | u32::from(u16::from_le_bytes([a[0], a[1]])));
            }
        }
    }

    #[test]
    fn every_length_and_terminal_guard() {
        let mut input = vec![0x75u8; 2048 + 62];
        let mut output = vec![0; 1008 + 32 + 64];
        let mut records = [[0; RECORD]; 6];
        for w in 1..=1008u32 {
            let prefix = w % 32 + 1;
            let m = w + prefix;
            let n = m as usize;
            let p = 1008 - w;
            input
                .iter_mut()
                .enumerate()
                .for_each(|(i, x)| *x = (i as u32 * 7 + w) as u8);
            output.fill(0xface_cafe);
            let mut stamp = Cells(&mut records);
            stamp.set(3, 1, 0, prefix, 0xae37_0000);
            stamp.set(1, 0, p, w, 0x5bac_0000);
            let mut meta = RleMeta::default();
            meta.suffix_bands
                .push(crate::open::interval_rle::SuffixBand {
                    dst: 3 | ((prefix - 1) << 16),
                    span: 1,
                    a: 0,
                    max_j: 2,
                });
            meta.interior_bands
                .push(crate::open::interval_rle::InteriorBand {
                    dst: 1 | ((w - 1) << 16),
                    span: 1,
                    code: 0,
                });
            ordered_wire(stamp, 3, &input, &mut output[..n + 31], m, &mut meta);
            assert_eq!(meta.suffix_bands[0].dst, prefix - 1);
            assert_eq!(meta.interior_bands[0].dst, m - 1);
            for j in 0..m {
                let (hi, from) = if j < prefix {
                    (0xae37_0000, j)
                } else {
                    (0x5bac_0000, j - prefix + p)
                };
                let k = 2 * from as usize;
                assert_eq!(
                    output[j as usize],
                    hi | u32::from(u16::from_le_bytes([input[k], input[k + 1]]))
                );
            }
            assert!(output[n + 31..].iter().all(|&x| x == 0xface_cafe));
        }
    }

    #[test]
    fn id_address_ends() {
        let mut records = vec![[0; RECORD]; 65536];
        let mut slots = Cells(&mut records);
        for &id in &[1, 511, 32767, 32768, 65534, 65535] {
            for &p in &[0, 1, 1007, 65535, 65536, (1 << 20) - 17] {
                for &hi in &[0, 65536, 0x8000_0000, 0xffff_0000] {
                    let key = id | ((id % 32768) << 16);
                    slots.set(id, 65535 - id, p, 1, hi);
                    assert_eq!(slots.consume(id, 899998), (65535 - id, p, 1, hi));
                    assert_eq!(slots.resolve(key), 899998 + id % 32768);
                }
            }
        }
    }
}
