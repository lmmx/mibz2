#[path = "laps.rs"]
mod laps;

fn check(l: &[u8], p: usize) -> bool {
    let mut counts = [0_u32; 256];
    let mut rec = Vec::<u16>::new();
    for &c in l {
        counts[c as usize] += 1;
        if let Some(x) = rec
            .last_mut()
            .filter(|x| **x >> 8 == u16::from(c) && **x & 255 < 127)
        {
            *x += 1;
        } else {
            rec.push(u16::from(c) * 256 + 1)
        }
    }
    let mut next = counts;
    let mut total = 0;
    for f in &mut next {
        let n = *f;
        *f = total;
        total += n;
    }
    let mut psi = vec![0; l.len()];
    for (i, &c) in l.iter().enumerate() {
        let v = &mut next[c as usize];
        psi[*v as usize] = i;
        *v += 1;
    }
    let mut got = vec![0xab; 1024];
    let ok = laps::invert(&rec, &counts, l.len(), p as u32, &mut got);
    if ok {
        let mut row = p;
        assert_eq!(l.len(), got.len());
        for &c in &got {
            row = psi[row];
            assert_eq!(c, l[row], "p {p} len {}", l.len());
        }
    }
    ok
}

#[test]
fn every_origin() {
    let (mut hit, mut miss) = (0, 0);
    for n in 1..=8 {
        for mut code in 0..3_usize.pow(n) {
            let l: Vec<_> = (0..n)
                .map(|_| {
                    let c = (code % 3) as u8;
                    code /= 3;
                    c
                })
                .collect();
            for p in 0..l.len() {
                if check(&l, p) {
                    hit += 1
                } else {
                    miss += 1
                }
            }
        }
    }
    println!("exhaustive, hits {hit}, refusals {miss}");
    assert!(hit > 0 && miss > 0);
}

#[test]
fn run_boundaries_and_guard() {
    let mut seed = 123456789_u64;
    let mut roll = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize
    };
    let mut hits = 0;
    for _ in 0..500 {
        let mut l = vec![];
        for _ in 0..1 + roll() % 60 {
            let w = [1, 2, 126, 127, 128, 255, 300, 4096][roll() % 8];
            l.resize(l.len() + w, (roll() % 9) as u8);
        }
        if check(&l, roll() % l.len()) {
            hits += 1
        }
    }
    println!("seeded, hits {hits}, refusals {}", 500 - hits);
    assert!(hits > 0 && hits < 500);
    assert!(!check(&[0, 1, 0], 1)); // primary period 2 in 3 rows
    assert!(check(&vec![1; 900000], 899999));
    for k in [1, 2, 3, 126, 127, 128, 251, 357, 4069] {
        let mut l = vec![1; k * 2];
        l[k * 2 - 1] = 0;
        assert!(check(&l, 0));
        l.rotate_left(k * 2 - 1);
        assert!(check(&l, 0));
    }
}
