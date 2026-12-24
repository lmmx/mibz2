//! Oracle for indexing phrase starts only. This expands each trajectory for
//! analysis; it is deliberately not used by any candidate.
use super::lpf::Point;
use std::collections::BTreeSet;
pub fn count(points: &[Point], fields: &[(usize, usize, usize)], n: usize) -> Vec<usize> {
    let mut result = Vec::new();
    for kind in 0..5 {
        let mut heads = vec![usize::MAX; fields.len()];
        let mut active = Vec::new();
        let mut set = BTreeSet::new();
        let mut end = 0;
        let mut i = 0;
        let mut factors = 0;
        let mut copies = 0;
        let mut whole = 0;
        let mut bytes = 0;
        let mut checks = 0;
        let mut mins = 0;
        let mut cold = vec![false; points.len()];
        while i < points.len() {
            if i >= end {
                for k in active.drain(..) {
                    let t: Point = points[k];
                    if kind == 2 {
                        set.insert((t.row, k));
                    }
                    if kind == 1 || heads[t.id as usize] == usize::MAX {
                        heads[t.id as usize] = k
                    }
                }
                end = i + 1;
                while end < points.len() && points[end].eq == points[i].eq {
                    end += 1
                }
            }
            let t = points[i];
            let mut best = 0;
            let mut exact = false;
            let mut candidates = [heads[t.id as usize], usize::MAX];
            if kind == 2 {
                candidates[0] = set
                    .range(..(t.row, 0))
                    .next_back()
                    .map_or(usize::MAX, |x| x.1);
                candidates[1] = set.range((t.row, 0)..).next().map_or(usize::MAX, |x| x.1);
            }
            for j in candidates {
                if j == usize::MAX {
                    continue;
                }
                let mut h = 0;
                while i + h < end
                    && points[j + h].eq == points[j].eq
                    && points[j + h].id == points[i + h].id
                    && (kind != 4 || cold[j + h])
                {
                    h += 1
                }
                checks += h;
                let full = j + h == points.len() || points[j + h].eq != points[j].eq;
                if kind == 3 && !full {
                    h = 0
                }
                if h > best {
                    best = h;
                    exact = full
                }
            }
            if kind == 4 {
                if best == 0 {
                    cold[i] = true;
                    heads[t.id as usize] = i;
                }
            } else {
                active.push(i)
            }
            if best > 0 {
                copies += 1;
                whole += usize::from(exact);
                bytes += best;
                let mut l = n;
                let mut r = n;
                for p in &points[i..i + best] {
                    let (s, t, _) = fields[p.id as usize];
                    let a = p.row as usize - s;
                    let b = t - p.row as usize;
                    mins += usize::from(a < l || b < r);
                    l = l.min(a);
                    r = r.min(b)
                }
            }
            factors += 1;
            i += best.max(1);
        }
        result.extend([factors, copies, whole, bytes, checks, mins])
    }
    result
}
