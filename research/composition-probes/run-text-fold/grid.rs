//! Primitive-orbit oracle. The paid address scheme must not inspect this orbit.
//! For each internal gap, distance to a strip head gives first disagreement.
use super::Run;
const NIL: u32 = u32::MAX;
fn exact(sequence: &[u32], cap: &[u32], shift: u32) -> (usize, usize) {
    let (mut end, mut far, mut steps) = (0, 0, 0);
    let (mut end64, mut far64, mut steps64) = (0, 0, 0);
    for (i, &x) in sequence.iter().enumerate() {
        let w = cap[(x >> shift) as usize] as usize;
        far = far.max(i + w);
        far64 = far64.max(i + w.min(64));
        if i == end {
            end = far;
            steps += 1
        }
        if i == end64 {
            end64 = far64;
            steps64 += 1
        }
    }
    (steps, steps64)
}
#[derive(Clone, Copy, Default)]
struct State {
    row: u32,
    len: u32,
    join: bool,
}
pub fn stats(r: &[Run], id: usize, open: bool, p: usize) {
    if !open {
        return;
    }
    let n: usize = r.iter().map(|a| a.w).sum();
    for rev in [true, false] {
        let mut f = vec![0u32; n];
        let mut gap = vec![NIL; n];
        for a in r {
            let (x, y) = if rev { (a.t, a.s) } else { (a.s, a.t) };
            gap[x] = 0;
            for j in 0..a.w {
                f[x + j] = (y + j) as u32
            }
        }
        let mut sequence = Vec::with_capacity(n);
        let mut x = p as u32;
        for _ in 0..n {
            sequence.push(x);
            x = f[x as usize];
            if x as usize == p {
                break;
            }
        }
        assert_eq!(sequence.len(), n);
        let mut d = sequence.iter().position(|&j| gap[j as usize] == 0).unwrap() as u32;
        for &j in sequence.iter().rev() {
            let a = &mut gap[j as usize];
            if *a == 0 {
                d = 0
            } else {
                d += 1;
                *a = d
            }
        }
        for shift in 3..=8 {
            let b = 1usize << shift;
            let m = n.div_ceil(b);
            let mut cap = Vec::with_capacity(m);
            let mut page = Vec::with_capacity(m);
            let (mut dirty, mut dirty_pages) = (0, 0);
            for t in 0..m {
                let lo = t * b;
                let hi = (lo + b).min(n);
                let len = if hi - lo == b {
                    *gap[lo + 1..hi].iter().min().unwrap()
                } else {
                    0
                };
                cap.push(len.max(1));
                if len == 0 || (!rev && p >= lo && p < hi) {
                    dirty += hi - lo;
                    dirty_pages += 1;
                    page.push(State::default());
                } else {
                    let join = t > 0 && page[t - 1].len != 0 && gap[lo] != 0;
                    page.push(State {
                        row: f[lo],
                        len: 1,
                        join,
                    })
                }
            }
            let (ideal, ideal64) = exact(&sequence, &cap, shift);
            let mut next = page.clone();
            let mut active = m - dirty_pages;
            let (mut tests, mut extra, mut success, mut letters, mut puts16, mut longputs) =
                (0usize, 0usize, 0usize, active, 0, 0);
            let mut d = 1u32;
            while d < 256 {
                let mut left = 0;
                for i in 0..m {
                    let z = page[i];
                    next[i] = z;
                    if z.len != d {
                        continue;
                    }
                    tests += 1;
                    let t = (z.row >> shift) as usize;
                    let x = page[t];
                    let offset = z.row as usize & (b - 1);
                    if x.len != d {
                        continue;
                    }
                    if offset != 0 {
                        extra += 1;
                        if !page[t + 1].join || page[t + 1].len != d {
                            continue;
                        }
                    }
                    let len = d * 2;
                    let after = x.row + offset as u32;
                    let join = z.join && next[i - 1].len == len && (offset != 0 || x.join);
                    assert!(len <= cap[i]);
                    assert!(after as usize + b <= n);
                    next[i] = State {
                        row: after,
                        len,
                        join,
                    };
                    left += 1;
                }
                assert!(left <= active);
                active = left;
                std::mem::swap(&mut page, &mut next);
                d *= 2;
                success += active;
                letters += d as usize * active;
                if d <= 16 {
                    puts16 += active
                } else {
                    longputs += active
                }
                if d == 16 || d == 64 || d == 256 {
                    let (mut j, mut visits, mut dg, mut singleton, mut long, mut area) =
                        (0, 0, 0, 0, 0, 0);
                    while j < n {
                        let q = sequence[j] as usize;
                        let i = q >> shift;
                        let z = page[i];
                        let h = (z.len as usize).max(1);
                        assert!(h <= cap[i] as usize);
                        let w = h.min(n - j);
                        if z.len == 0 {
                            dg += 1
                        } else {
                            let computed = z.row as usize + q - i * b;
                            assert_eq!(computed, sequence[(j + h) % n] as usize)
                        }
                        singleton += usize::from(h == 1);
                        if w > 16 {
                            long += 1;
                            area += w
                        }
                        j += h;
                        visits += 1;
                    }
                    assert!(ideal <= visits && (d > 64 || ideal64 <= visits));
                    let final_letters: usize = page.iter().map(|a| a.len as usize).sum();
                    let a = [
                        id,
                        usize::from(rev),
                        b,
                        d as usize,
                        n,
                        r.len(),
                        m,
                        dirty_pages,
                        dirty,
                        ideal,
                        ideal64,
                        tests,
                        extra,
                        success,
                        letters,
                        final_letters,
                        puts16,
                        longputs,
                        visits,
                        dg,
                        singleton,
                        long,
                        area,
                    ];
                    println!(
                        "{}",
                        a.iter()
                            .map(|x| x.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                }
            }
        }
    }
}
