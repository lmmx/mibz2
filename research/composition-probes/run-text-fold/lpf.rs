//! Offline oracle only. H explicit positions, no text coordinates. The previous
//! smaller equation in rank order gives the nearest eligible donor on each side.
use super::Run;
#[derive(Clone, Copy)]
pub struct Point {
    pub row: u32,
    pub id: u32,
    pub eq: u32,
}
fn parse(points: &[Point], order: &[usize], selfcopy: bool) -> [usize; 4] {
    let mut donor = vec![[usize::MAX; 2]; points.len()];
    let mut stk: Vec<usize> = Vec::new();
    for dir in 0..2 {
        stk.clear();
        for z in 0..order.len() {
            let i = order[if dir == 0 { z } else { order.len() - 1 - z }];
            while let Some(&j) = stk.last() {
                if if selfcopy {
                    j < i
                } else {
                    points[j].eq < points[i].eq
                } {
                    donor[i][dir] = j;
                    break;
                }
                stk.pop();
            }
            stk.push(i)
        }
    }
    let mut i = 0;
    let mut stats = [0; 4];
    while i < points.len() {
        let mut best = 0;
        for j in donor[i] {
            if j == usize::MAX {
                continue;
            }
            let mut k = 0;
            while i + k < points.len()
                && points[i + k].eq == points[i].eq
                && points[j + k].eq == points[j].eq
                && points[i + k].id == points[j + k].id
            {
                k += 1
            }
            best = best.max(k)
        }
        stats[0] += 1;
        stats[1] += usize::from(best == 0);
        stats[2] += usize::from(best > 1);
        stats[3] += usize::from(best >= 16);
        i += best.max(1);
    }
    stats
}
fn profile(r: &[Run], rev: bool, n: usize, sparse: bool) -> Vec<usize> {
    let mut field = Vec::new();
    let mut incoming = Vec::new();
    for x in r {
        if x.w <= 1 {
            continue;
        }
        let (s, t) = if rev { (x.t, x.s) } else { (x.s, x.t) };
        field.push((s, s + x.w, t));
        incoming.push((t, t + x.w));
    }
    field.sort_unstable();
    incoming.sort_unstable();
    let mut pairs = 0;
    let mut j = 0;
    for &(s, t) in &incoming {
        while j < field.len() && field[j].1 <= s {
            j += 1
        }
        let mut k = j;
        while k < field.len() && field[k].0 < t {
            pairs += 1;
            k += 1
        }
    }
    let mut points = Vec::new();
    let mut nonempty = 0;
    let mut eq = 0;
    let mut end = 0;
    // Lookup samples are for the oracle. The space and work are not free.
    let mut hint = Vec::new();
    for x in (0..n).step_by(64) {
        hint.push(field.partition_point(|z| z.1 <= x))
    }
    for (a, b) in incoming.into_iter().chain([(n, n)]) {
        while end < a {
            let mut p = end;
            let mut width = a - end;
            let prev = points.len();
            loop {
                let mut i = hint[p >> 6];
                while i < field.len() && field[i].1 <= p {
                    i += 1
                }
                if i == field.len() {
                    width = width.min(n - p);
                    break;
                }
                let (s, t, d) = field[i];
                if p < s {
                    width = width.min(s - p);
                    break;
                }
                width = width.min(t - p);
                points.push(Point {
                    row: p as u32,
                    id: i as u32,
                    eq,
                });
                assert!(points.len() <= n);
                p = d + (p - s)
            }
            end += width;
            eq += 1;
            nonempty += usize::from(prev != points.len())
        }
        end = b;
    }
    if sparse {
        return super::anchors::count(&points, &field, n);
    }
    let mut order: Vec<_> = (0..points.len()).collect();
    order.sort_unstable_by_key(|&i| points[i].row);
    let a = parse(&points, &order, false);
    let b = parse(&points, &order, true);
    assert!(a[0] >= pairs + nonempty && b[0] >= pairs + nonempty);
    let mut v = vec![eq as usize, nonempty, pairs, points.len()];
    v.extend(a);
    v.extend(b);
    v
}
pub fn stats(r: &[Run], id: usize, open: bool, sparse: bool) {
    if !open {
        return;
    }
    let n = r.iter().map(|x| x.w).sum();
    let mut a = profile(r, false, n, sparse);
    let b = profile(r, true, n, sparse);
    if sparse {
        a.extend(b)
    } else {
        assert_eq!(&a[..4], &b[..4]);
        a.extend(&b[4..]);
    }
    print!("{id}");
    for x in a {
        print!(",{x}")
    }
    println!()
}
