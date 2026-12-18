// Independent review (#3505): differential against a plain list MTF reference.
fn reference(
    a: &[u8; 256],
    max: usize,
    bytes: &[u8],
    pos: &[u32],
) -> (Result<usize, ErrorKind>, Vec<u8>, [u32; 256]) {
    let mut list = *a;
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let (mut run, mut weight) = (0u32, 1u32);
    let mut pi = 0;
    macro_rules! flush {
        () => {
            if run != 0 {
                if ll.len() + run as usize > max {
                    return (Err(ErrorKind::BlockTooLong), ll, counts);
                }
                counts[list[0] as usize] += run;
                ll.resize(ll.len() + run as usize, list[0]);
                (run, weight) = (0, 1);
            }
        };
    }
    for (i, &sb) in bytes.iter().enumerate() {
        let s: u16 = if pi < pos.len() && pos[pi] as usize == i {
            pi += 1;
            256
        } else {
            sb as u16
        };
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                return (Err(ErrorKind::RunTooLong), ll, counts);
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
            continue;
        }
        flush!();
        if ll.len() >= max {
            return (Err(ErrorKind::BlockTooLong), ll, counts);
        }
        let nn = (s - 1) as usize;
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        counts[v as usize] += 1;
        ll.push(v);
    }
    flush!();
    let n = ll.len();
    (Ok(n), ll, counts)
}

#[test]
fn review_differential() {
    if !Kernels::detect().avx2 {
        return;
    }
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let iters: usize = std::env::var("REVIEW_ITERS").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    let mut ll = vec![7u8; 3];
    let mut counts = [9u32; 256];
    for it in 0..iters {
        let mut a = [0u8; 256];
        for x in a.iter_mut() {
            *x = next(&mut seed) as u8;
        }
        let len = match it % 4 {
            0 => next(&mut seed) % 64,
            1 => next(&mut seed) % 2000,
            _ => 8192 + next(&mut seed) % 30000,
        };
        let style = next(&mut seed) % 6;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            let r = next(&mut seed);
            bytes.push(match style {
                0 => r as u8,
                1 => if r % 3 == 0 { (r >> 8) as u8 % 2 } else { 2 + (r >> 8) as u8 % 254 },
                2 => if r % 10 < 7 { 255 - (r >> 8) as u8 % 8 } else { (r >> 8) as u8 },
                3 => if r % 50 == 0 { 0 } else { 2 + (r >> 8) as u8 % 3 },
                4 => (r >> 8) as u8 % 2, // long runs, may exceed weight
                _ => [2u8, 255, 3, 17, 18, 254, 128, 129][r % 8],
            });
        }
        let mut pos: Vec<u32> = (0..len as u32)
            .filter(|_| next(&mut seed) % [1000usize, 20, 3, 100000][it % 4] == 0)
            .collect();
        if it % 7 == 0 && len > 0 {
            pos.push(len as u32 - 1);
            pos.dedup();
        }
        let need = len * 3 + 64;
        let max = match next(&mut seed) % 4 {
            0 => next(&mut seed) % (need + 1),
            1 => need * 1000,
            2 => len / 2,
            _ => next(&mut seed) % 40,
        };
        let want = reference(&a, max, &bytes, &pos);
        // SAFETY: AVX2 was detected.
        let got = unsafe { fill(&a, max, &bytes, &pos, &mut ll, &mut counts) };
        assert_eq!(got, want.0, "it {it}");
        assert_eq!(ll, want.1, "it {it}");
        if got.is_ok() {
            assert_eq!(counts, want.2, "it {it}");
        }
        // Malformed side list: unsorted, duplicate or out of range must be refused, not panic.
        if len > 2 {
            let bad = match it % 3 {
                0 => vec![1, 0],
                1 => vec![0, 0],
                _ => vec![len as u32],
            };
            // SAFETY: AVX2 was detected.
            let r = unsafe { fill(&a, max, &bytes, &bad, &mut ll, &mut counts) };
            assert!(r.is_err() || it % 3 == 1 && false || matches!(r, Err(_)), "it {it}");
            assert!(ll.len() <= max);
        }
    }
}
