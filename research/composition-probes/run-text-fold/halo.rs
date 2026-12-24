//! G2+G3 counting only. A full rotation computes exact arbitrary-depth
//! eligibility independently of the sparse interval solver.
use super::Run;
use std::collections::VecDeque;
const NIL: u32 = u32::MAX;
#[derive(Default, Clone, Copy)]
pub(super) struct Work {
    pub(super) nodes: usize,
    samples: usize,
    sample_letters: usize,
    pub(super) contacts: usize,
    children: usize,
    pub(super) letters: usize,
    puts: usize,
    longputs: usize,
    area: usize,
}
#[derive(Clone, Copy)]
struct Band {
    s: u32,
    t: u32,
    w: u32,
}
pub(super) fn levels(r: &[Run], rev: bool, low: usize) -> [[Work; 9]; 6] {
    let mut counts = [[Work::default(); 9]; 6];
    let mut a: Vec<_> = r
        .iter()
        .filter(|x| x.w >= low)
        .map(|x| {
            let (s, t) = if rev { (x.t, x.s) } else { (x.s, x.t) };
            Band {
                s: s as u32,
                t: t as u32,
                w: x.w as u32,
            }
        })
        .collect();
    a.sort_unstable_by_key(|x| x.s);
    for d in 0..=8 {
        let mut y = a.clone();
        y.sort_unstable_by_key(|x| x.t);
        let mut k = 0;
        let mut next = Vec::new();
        for z in y {
            let s = z.s as usize;
            let w = z.w as usize;
            for (e, t) in counts.iter_mut().enumerate() {
                let b = low << e;
                if b > w {
                    break;
                }
                let n = (s + w).div_ceil(b) - s.div_ceil(b);
                let item = &mut t[d];
                item.nodes += 1;
                item.samples += n;
                item.sample_letters += n << d;
                item.letters += 1 << d;
                item.puts += usize::from(d > 0 && d <= 4);
                item.longputs += usize::from(d > 4);
                item.area += w;
            }
            if d == 8 {
                continue;
            }
            while k < a.len() && a[k].s + a[k].w <= z.t {
                k += 1
            }
            let mut h = k;
            while h < a.len() && a[h].s < z.t + z.w {
                let q = a[h];
                h += 1;
                let lo = q.s.max(z.t);
                let hi = (q.s + q.w).min(z.t + z.w);
                let len = hi - lo;
                for (e, t) in counts.iter_mut().enumerate() {
                    let b = (low as u32) << e;
                    if b > z.w.min(q.w) {
                        break;
                    }
                    t[d].contacts += 1;
                    t[d].children += usize::from(len >= b)
                }
                if len >= low as u32 {
                    next.push(Band {
                        s: z.s + lo - z.t,
                        t: q.t + lo - q.s,
                        w: len,
                    })
                }
            }
        }
        a = next;
        a.sort_unstable_by_key(|z| z.s);
    }
    for row in counts {
        for k in 0..8 {
            assert_eq!(row[k].children, row[k + 1].nodes);
            assert!(row[k].contacts <= 2 * row[k].nodes)
        }
    }
    counts
}
// cap[x] = max over width-B windows containing x of the minimum of
// the B-1 adjacency agreement lengths inside the window.
fn caps(gap: &[u32], b: usize) -> Vec<u32> {
    let n = gap.len();
    let mut minima: VecDeque<usize> = VecDeque::with_capacity(b + 1);
    let mut maxima: VecDeque<(usize, u32)> = VecDeque::with_capacity(b + 1);
    let mut result = Vec::with_capacity(n);
    for i in 0..n {
        if i + b <= n {
            for j in (if i == 0 { 1 } else { i + b - 1 })..i + b {
                while minima.back().is_some_and(|&t| gap[t] >= gap[j]) {
                    minima.pop_back();
                }
                minima.push_back(j)
            }
            while minima.front().is_some_and(|&j| j <= i) {
                minima.pop_front();
            }
            let v = gap[minima[0]];
            while maxima.back().is_some_and(|&(_, w)| w <= v) {
                maxima.pop_back();
            }
            maxima.push_back((i, v));
        }
        while maxima.front().is_some_and(|&(j, _)| j + b <= i) {
            maxima.pop_front();
        }
        result.push(maxima[0].1)
    }
    result
}
fn ideal(seq: &[u32], cap: &[u32]) -> [usize; 3] {
    let mut count = [0; 3];
    let mut far = [0; 3];
    let mut last = [0; 3];
    for (i, &q) in seq.iter().enumerate() {
        let w = cap[q as usize].max(1) as usize;
        for (j, v) in [w, w.min(64), w.min(256)].into_iter().enumerate() {
            far[j] = far[j].max(i + v);
            if last[j] == i {
                count[j] += 1;
                last[j] = far[j]
            }
        }
    }
    count
}
fn walk(seq: &[u32], cap: &[u32], shift: u32, max: u32) -> [usize; 5] {
    let (mut steps, mut singles, mut long, mut area, mut picks) = (0, 0, 0, 0, 0);
    let mut i = 0;
    while i < seq.len() {
        let j = (seq[i] >> shift) as usize;
        let d = cap[j].max(1).min(max).ilog2();
        let w = (1usize << d).min(seq.len() - i);
        steps += 1;
        singles += usize::from(w == 1);
        if w > 16 {
            long += 1;
            area += w
        }
        picks += max.ilog2() as usize - d as usize + 1;
        i += w;
    }
    [steps, singles, long, area, picks]
}
pub fn stats(r: &[Run], id: usize, open: bool, p: usize) {
    if !open {
        return;
    }
    let n: usize = r.iter().map(|a| a.w).sum();
    for rev in [true, false] {
        let bylevel = levels(r, rev, 8);
        let mut f = vec![0u32; n];
        let mut gap = vec![NIL; n];
        for a in r {
            let (x, y) = if rev { (a.t, a.s) } else { (a.s, a.t) };
            gap[x] = 0;
            for j in 0..a.w {
                f[x + j] = (y + j) as u32
            }
        }
        let mut seq = Vec::with_capacity(n);
        let mut x = p as u32;
        for _ in 0..n {
            seq.push(x);
            x = f[x as usize];
            if x as usize == p {
                break;
            }
        }
        assert_eq!(seq.len(), n);
        let mut d = seq.iter().position(|&j| gap[j as usize] == 0).unwrap() as u32;
        for &j in seq.iter().rev() {
            let a = &mut gap[j as usize];
            if *a == 0 {
                d = 0
            } else {
                d += 1;
                *a = d
            }
        }
        for (e, levels) in bylevel.iter().enumerate() {
            let b = 8 << e;
            let cap = caps(&gap, b);
            let blocked: Vec<_> = gap
                .chunks(b)
                .map(|c| {
                    if c.len() < b {
                        0
                    } else {
                        *c[1..].iter().min().unwrap()
                    }
                })
                .collect();
            let [opt, opt64, opt256] = ideal(&seq, &cap);
            let mut fragments = [0usize; 3];
            let mut previous = [0u32; 3];
            let mut largest = 0usize;
            for (i, &length) in cap.iter().enumerate() {
                let h = length.max(1).ilog2();
                largest += usize::from(length > 0);
                for (j, v) in [4, 6, 8].iter().enumerate() {
                    let now = 1 << h.min(*v);
                    fragments[j] += usize::from(now > 1 && (now != previous[j] || gap[i] < now));
                    previous[j] = now;
                }
            }
            assert_eq!(largest, levels[0].area);
            let mut links = 0;
            let mut sum = Work::default();
            for (k, &z) in levels.iter().enumerate() {
                sum.nodes += z.nodes;
                sum.samples += z.samples;
                sum.letters += z.letters;
                sum.sample_letters += z.sample_letters;
                sum.puts += z.puts;
                sum.longputs += z.longputs;
                if k == 4 || k == 6 || k == 8 {
                    let mx = 1usize << k;
                    let [total, single, long, area, picks] = walk(&seq, &cap, 0, mx as u32);
                    let [pages, pliteral, plong, parea, _] =
                        walk(&seq, &blocked, (e + 3) as u32, mx as u32);
                    assert!(total >= opt && total >= opt256 && (k > 6 || total >= opt64));
                    let ht = cap.iter().filter(|&&x| x >= mx as u32).count();
                    assert_eq!(z.area, ht);
                    let row = [
                        id,
                        usize::from(rev),
                        b,
                        mx,
                        n,
                        r.len(),
                        levels[0].nodes,
                        n - largest,
                        z.nodes,
                        z.area,
                        sum.nodes,
                        sum.samples,
                        sum.samples - z.samples,
                        links,
                        sum.letters,
                        sum.sample_letters,
                        sum.puts,
                        sum.longputs,
                        fragments[(k - 4) / 2],
                        opt,
                        opt64,
                        opt256,
                        total,
                        single,
                        long,
                        area,
                        picks,
                        pages,
                        pliteral,
                        plong,
                        parea,
                    ];
                    println!(
                        "{}",
                        row.iter()
                            .map(|v| v.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                }
                links += z.contacts;
            }
        }
    }
}
