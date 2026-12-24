//! Untimed independent inverse over individual rows. No cell lookups.
#![forbid(unsafe_code)]
use super::cells::{Input, Product, TERMINAL, WIDTH};

#[derive(Default, Debug)]
pub struct Census {
    pub gaps: usize,
    pub actions: usize,
    pub cuts: usize,
    pub multi: usize,
    pub repairs: usize,
    pub repaired: usize,
    pub area: usize,
    pub nonempty: usize,
    pub ones: usize,
    pub longest: usize,
}

pub fn dense(g: Input<'_>, out: &Product) -> Census {
    let n = g.n as usize;
    let mut next = vec![0u32; n];
    let mut letter = vec![TERMINAL; n];
    let mut image = vec![false; n];
    let mut group = vec![0usize; n];
    let mut run = 0;
    let mut prev = 0;
    for i in 0..g.strips {
        let p = &g.header[3 * i..][..3];
        let lo = p[0] as usize;
        let len = (p[2] >> 8) as usize;
        assert!(lo >= prev && len > 0);
        if lo > prev {
            group[prev..lo].fill(run);
            run += 1;
        }
        for j in 0..len {
            let y = p[1] + j as u32;
            assert!(!std::mem::replace(&mut image[y as usize], true));
            next[lo + j] = y;
            letter[lo + j] = p[2] & 255;
            group[lo + j] = run;
        }
        run += 1;
        prev = lo + len;
    }
    if prev < n {
        group[prev..].fill(run);
        run += 1;
    }
    let mut m = 0;
    for (i, s) in letter.iter().enumerate() {
        if *s == TERMINAL {
            next[i] = m;
            m += 1;
        }
    }
    assert_eq!(m, out.reached);
    let mut c = Census {
        actions: run,
        ..Census::default()
    };
    for cell in group.chunks(WIDTH as usize) {
        let d = cell.last().unwrap() - cell[0];
        c.cuts += d;
        c.multi += usize::from(d > 1);
    }

    let mut a = 0;
    let mut k = 0usize;
    let mut band = 0;
    let mut band_start = 0usize;
    let mut landed = vec![false; m as usize];
    let mut seen = vec![false; n];
    let mut path = Vec::new();
    for i in 0..n {
        if image[i] {
            continue;
        }
        let last = a;
        while a + 1 < 256 && g.first[a + 1] <= i as u32 {
            a += 1;
        }
        if i == 0 || last != a || image[i - 1] {
            c.gaps += 1;
        }
        let desc = out.paths[band];
        assert!(k < desc.end as usize);
        let mut x = i;
        path.clear();
        path.push(a as u8);
        loop {
            assert!(!std::mem::replace(&mut seen[x], true));
            if k == band_start {
                // Exact repair count from independently numbered boundaries.
                let d = group[x] - group[x / WIDTH as usize * WIDTH as usize];
                c.repairs += d;
                c.repaired += usize::from(d != 0);
            }
            if letter[x] == TERMINAL {
                break;
            }
            c.area += 1;
            path.push(letter[x] as u8);
            x = next[x] as usize;
        }
        let end = next[x] as usize;
        assert!(!std::mem::replace(&mut landed[end], true));
        assert_eq!(end, desc.dst as usize + k - band_start);
        assert!(out.word(band).iter().eq(path.iter().rev()));
        k += 1;
        if k == desc.end as usize {
            let h = path.len() - 1;
            c.nonempty += usize::from(h != 0);
            c.longest = c.longest.max(h);
            if k == band_start + 1 {
                c.ones += h;
            }
            band_start = k;
            band += 1;
        }
    }
    assert_eq!((band, k), (out.paths.len(), m as usize));
    assert_eq!(seen.iter().filter(|&&x| x).count(), k + c.area);
    assert!(landed.iter().all(|&x| x));
    c
}
