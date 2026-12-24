//! Untimed independent inverse over individual rows. No cell lookups.
#![forbid(unsafe_code)]
use super::cells::{Chart, Input, Product, TERMINAL, WIDTH};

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
    pub promoted: usize,
    pub escaped: usize,
    pub gaps_read: usize,
    pub ticks: usize,
}

pub fn dense(g: Input<'_>, out: &Product, chart: &Chart) -> Census {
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
    let mut promotions = vec![false; n.div_ceil(WIDTH as usize)];
    let mut until = n;
    for i in (0..n).rev() {
        if i + 1 < n && group[i] != group[i + 1] {
            until = i + 1;
        }
        let op = chart.step::<false>(i as u32, &mut 0);
        assert_eq!(op.end(), until as u32);
        assert_eq!(op.dst(i as u32), next[i]);
        assert_eq!(op.symbol(), letter[i]);
    }
    for (j, cell) in group.chunks(WIDTH as usize).enumerate() {
        let d = cell.last().unwrap() - cell[0];
        if d > 1 {
            let second = cell.iter().position(|&v| v > cell[0]).unwrap();
            promotions[j] = d > 2 || letter[j * WIDTH as usize + second] != TERMINAL;
            c.promoted += usize::from(promotions[j]);
        }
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
    let mut chunk_costs = Vec::new();
    for i in 0..n {
        if image[i] {
            continue;
        }
        let last = a;
        while a + 1 < 256 && g.first[a + 1] <= i as u32 {
            a += 1;
        }
        if i == 0 || last != a || image[i - 1] {
            if c.gaps % 16 == 0 {
                chunk_costs.push(0usize);
            }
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
                let cell = x / WIDTH as usize;
                let last = n.min((cell + 1) * WIDTH as usize) - 1;
                if promotions[cell] {
                    c.escaped += 1;
                } else if d != 0 && group[x] < group[last] {
                    assert_eq!(letter[x], TERMINAL);
                    c.gaps_read += 1;
                }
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
        if k == band_start {
            *chunk_costs.last_mut().unwrap() += path.len();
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
    // Independent list schedule from complete per-chunk length sums.
    let mut done = [0usize; 4];
    for work in chunk_costs {
        assert!(work > 0);
        *done.iter_mut().min().unwrap() += work;
    }
    assert_eq!(done.iter().sum::<usize>(), out.bytes_used());
    c.ticks = *done.iter().min().unwrap();
    #[cfg(multi_cells)]
    assert_eq!(c.ticks, chart.schedule.ticks);
    #[cfg(not(inline_cells))]
    {
        assert_eq!(c.repairs, out.repairs);
        assert_eq!(c.actions, chart.cuts.len());
    }
    #[cfg(inline_cells)]
    {
        assert_eq!(c.gaps_read + c.escaped, out.repairs);
        assert_eq!(c.promoted, chart.spill.len());
    }
    c
}
