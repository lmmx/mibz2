use std::{hint::black_box, time::Instant};
fn legacy(
    o: &super::super::Kernel,
    records: &[(usize, usize)],
    raw: &[u8],
    dst: &mut [u8],
) -> usize {
    let mut n = 0;
    for &(p, k) in records {
        n += spell_program_page(
            &raw[p..p + 2 * k],
            &mut dst[n..],
            &o.inline16,
            &o.lens,
            &o.spelling,
            true,
        )
        .unwrap();
    }
    black_box(dst);
    n
}
pub(super) fn price(
    o: &mut super::super::Kernel,
    m: usize,
    root: u32,
    bits: u32,
    stop: u32,
    pages: usize,
    end: usize,
) {
    assert!(o.lens.len() <= 4096);
    assert!(crate::Kernels::detect().avx2);
    let original = o.edges[..m].to_vec();
    let mut a = Arena::default();
    let mut v = vec![0u8; pages * 512];
    let reference = a
        .chase_pages(&mut o.edges[..m], root, bits, stop, v.len(), pages, &mut v)
        .unwrap();
    let (path, _, head, tail, used) = reference;
    let mut records = vec![];
    let mut fewer = vec![];
    let mut spare = vec![0u8; v.len()];
    let (mut at, mut literals, mut quanta, mut blocks, mut runs) = (root, 0, 0, 0, 0);
    for s in path {
        let mut p = head[s];
        loop {
            let k = if p == tail[s] { used[s] as usize } else { 256 };
            let start = page_start(v.len(), p, 512);
            records.push((start, k));
            quanta += k.div_ceil(32);
            blocks += k.div_ceil(16);
            let mut keep = 0;
            let mut last = false;
            for j in 0..k {
                let e = original[at as usize];
                let code =
                    u16::from_le_bytes(v[start + 2 * j..start + 2 * j + 2].try_into().unwrap());
                assert_eq!(code as u32, e >> bits);
                at = e & ((1 << bits) - 1);
                if code < 256 {
                    assert_eq!(o.lens[code as usize], 1);
                    assert_eq!(o.inline16[code as usize][0], code as u8);
                    literals += 1;
                    if !last || j % 16 == 0 {
                        runs += 1;
                    }
                    last = true;
                } else {
                    last = false;
                    spare[start + 2 * keep..start + 2 * keep + 2]
                        .copy_from_slice(&code.to_le_bytes());
                    keep += 1;
                }
            }
            if keep > 0 {
                fewer.push((start, keep));
            }
            if p == tail[s] {
                break;
            }
            p = a.next_page[p as usize];
        }
    }
    assert_eq!(at, root);
    let mut dst = vec![0u8; end];
    let mut w = vec![0u8; v.len()];
    let mut b = Arena::default();
    for i in 0..11 {
        let mut prices = [0u128; 5];
        for j in if i % 2 == 0 {
            [0, 1, 2, 3, 4]
        } else {
            [4, 3, 2, 1, 0]
        } {
            if j >= 3 {
                let (x, r) = if j == 3 {
                    (&v, &records)
                } else {
                    (&spare, &fewer)
                };
                let t = Instant::now();
                let n = legacy(
                    black_box(o),
                    black_box(r),
                    black_box(x),
                    black_box(&mut dst),
                );
                prices[j] = t.elapsed().as_nanos();
                assert_eq!(n, if j == 3 { end } else { end - literals });
                continue;
            }
            let links = black_box(&mut o.edges[..m]);
            let t = Instant::now();
            let res = match j {
                0 => b.chase_pages(links, root, bits, stop, w.len(), pages, &mut w),
                1 => chase::<false>(links, root, bits, stop, pages, &mut w, &mut b),
                _ => chase::<true>(links, root, bits, stop, pages, &mut w, &mut b),
            };
            black_box(&w);
            prices[j] = t.elapsed().as_nanos();
            assert_eq!(res.unwrap(), reference);
            assert_eq!(b.next_page, a.next_page);
            assert_eq!(&original[..], links);
            for &(p, n) in &records {
                if j < 2 {
                    assert_eq!(v[p..p + 2 * n], w[p..p + 2 * n]);
                    continue;
                }
                for q in 0..n {
                    let t = p / 512 * 384 + (q / 32) * 48;
                    let hi = w[t + 32 + (q % 32) / 2] >> (4 * (q % 2)) & 15;
                    assert_eq!(w[t + q % 32], v[p + 2 * q]);
                    assert_eq!(hi, v[p + 2 * q + 1]);
                }
            }
        }
        let [u, v, w, x, y] = prices;
        eprintln!(
            "{m},{end},{bits},{pages},{quanta},{blocks},{literals},{runs},{i},{u},{v},{w},{x},{y}"
        );
    }
}
