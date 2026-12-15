// Additional tests in the staged #3429 tests module, with its own helpers.
fn marker(data: &mut [u8], start: usize) {
    for i in 0..48 {
        let shift = 7 - (start + i) % 8;
        let bit = ((crate::block::BLOCK_MAGIC >> (47 - i)) & 1) as u8;
        let dest = &mut data[(start + i) / 8];
        *dest = (*dest & !(1 << shift)) | (bit << shift);
    }
}

fn sample_input(bytes: usize, gaps: usize) -> Vec<u8> {
    let mut data = vec![0; bytes];
    data[..4].copy_from_slice(b"BZh9");
    for i in 0..=gaps {
        marker(&mut data, 32 + i * 4096 * 8);
    }
    data
}

#[test]
fn prefix_probe_partition_all_distances() {
    let first = 512usize << 10;
    for workers in 2..=4 {
        for d in 1..=32 {
            for seam in [first - 4, first, first + 4] {
                let mut data = sample_input((2 << 20) + d, 8);
                let last = last_probe(data.len());
                let stride = (last - first).div_ceil(workers).div_ceil(4) * 4;
                let mut sites = vec![8 * seam - d, 8 * data.len() - 48 - (d % 8)];
                for i in 1..workers {
                    sites.push(8 * (first + stride * i) - d);
                }
                for &b in &sites {
                    marker(&mut data, b);
                }
                let want = super::super::block_magics(&data, 1);
                assert_eq!(want.len(), 9 + sites.len());
                assert!(sites.iter().all(|&b| want.contains(&(b as u64))));
                assert_eq!(dispatch_list(&data, workers, true).unwrap(), want);
                assert_eq!(dispatch_list(&data, workers, false).unwrap(), want);
            }
        }
    }
}

#[test]
fn prefix_admission_and_flood_limits() {
    let n = 2 << 20;
    for w in 2..=4 {
        assert!(dispatch_list(&sample_input(n - 1, 2 * w), w, true).is_none());
        assert!(dispatch_list(&sample_input(n, 2 * w - 1), w, true).is_none());
        let mut data = sample_input(n, 2 * w);
        assert_eq!(dispatch_list(&data, w, true).unwrap().len(), 2 * w + 1);
        for bad in [0, 1, 5, 20] {
            assert!(dispatch_list(&data, bad, true).is_none());
        }
        data[3] = b'0';
        assert!(dispatch_list(&data, w, true).is_none());
        for at in [100_000, 600_000] {
            let mut noisy = sample_input(n, 2 * w);
            for x in noisy[at..at + 12_000].chunks_exact_mut(6) {
                x.copy_from_slice(b"1AY&SY");
            }
            assert!(dispatch_list(&noisy, w, true).is_none());
        }
    }
}

#[test]
fn prefix_accepted_mixed_members_and_late_errors() {
    let mut data = Vec::new();
    let mut want = Vec::new();
    for level in [1, 3, 6, 9] {
        let raw = random(52_987 + level as usize, 255);
        let member = encode(&raw, level);
        for _ in 0..11 {
            data.extend_from_slice(&member);
            want.extend_from_slice(&raw);
        }
    }
    let long = vec![b'Z'; 1_550_007];
    data.extend(encode(&[], 1));
    data.extend(encode(&long, 9));
    want.extend(long);
    let mut truncated = data.clone();
    truncated.truncate(data.len() - 7);
    let mut crc = data.clone();
    crc[data.len() - 3] ^= 128;
    let mut trailer = data.clone();
    trailer.push(1);
    for w in 2..=4 {
        let (got, accepted) = prefix(&data, w, true).unwrap();
        assert!(accepted && got == want);
        for broken in [&truncated, &crc, &trailer] {
            let jobs = dispatch_list(broken, w, true).unwrap();
            assert!(assemble(broken, w, jobs, test_shape()).is_none());
            let expected = decode_parallel(broken, w).unwrap_err();
            assert_eq!(prefix(broken, w, true).unwrap_err(), expected);
        }
    }
}
