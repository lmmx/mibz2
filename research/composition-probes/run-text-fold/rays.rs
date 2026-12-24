//! Direct-clipping oracle. Source-order expiration stack shares prefix runs
//! without any text-position table. Repeat in inverse order for the dual.
use super::Run;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Band {
    s: usize,
    t: usize,
    w: usize,
    l: usize,
    reuse: usize,
}
struct Stats {
    rays: Vec<Band>,
    max: usize,
    push: usize,
    total: usize,
    holes: usize,
    marks: usize,
}
fn profile(r: &[Run], rev: bool, n: usize) -> Option<Stats> {
    let mut row = Vec::new();
    let mut other = Vec::new();
    let mut u = 0;
    for x in r {
        if x.w == 1 {
            u += 1;
            continue;
        }
        let (s, t) = if rev { (x.t, x.s) } else { (x.s, x.t) };
        row.push((s, x.w, t));
        other.push((t, x.w))
    }
    if u == 0 {
        return None;
    }
    row.sort_unstable();
    other.sort_unstable();
    let mut table = Vec::new();
    let mut last = 0;
    let mut d = 0;
    for (x, w, y) in row.into_iter().chain([(n, 0, 0)]) {
        if last < x {
            table.push((last, x, d, true));
            d += x - last
        }
        table.push((x, x + w, y, false));
        last = x + w
    }
    let mut st = Stats {
        rays: Vec::new(),
        max: 0,
        push: 0,
        total: 0,
        holes: 0,
        marks: 0,
    };
    let mut stack: Vec<(usize, usize, usize)> = Vec::new();
    let mut last = 0;
    let mut d = 0;
    let mut mass = u;
    for (x, w) in other.into_iter().chain([(n, 0)]) {
        if last < x {
            st.holes += 1;
            stack.clear();
            let mut lo = last;
            while lo < x {
                while stack.last().is_some_and(|a| a.0 <= lo) {
                    stack.pop();
                }
                let (mut hi, mut inc, mut depth) = stack.last().copied().unwrap_or((x, 0, 0));
                let saved = depth;
                let target = loop {
                    let p = lo.wrapping_add(inc);
                    let i = table.partition_point(|z| z.0 <= p) - 1;
                    let (s, end, to, exit) = table[i];
                    let next_hi = hi.min(lo + end - p);
                    if exit {
                        hi = next_hi;
                        break to + (p - s);
                    }
                    inc = inc.wrapping_add(to.wrapping_sub(s));
                    depth += 1;
                    st.push += 1;
                    if depth > n {
                        return None;
                    }
                    // Each entry records the most recent prefix for this expiry.
                    if stack.last().is_some_and(|a| a.0 == next_hi) {
                        stack.pop();
                    } else {
                        st.marks += 1
                    }
                    hi = next_hi;
                    stack.push((hi, inc, depth));
                    st.max = st.max.max(stack.len())
                };
                assert!(lo < hi);
                st.total += depth;
                mass += (hi - lo) * depth;
                if mass > n {
                    return None;
                }
                let s = d + lo - last;
                let t = target;
                st.rays.push(Band {
                    s: if rev { t } else { s },
                    t: if rev { s } else { t },
                    w: hi - lo,
                    l: depth,
                    reuse: saved,
                });
                lo = hi;
            }
            d += x - last;
        }
        last = x + w;
    }
    (mass == n).then_some(st)
}
pub fn stats(r: &[Run], id: usize, open: bool) {
    let n = r.iter().map(|x| x.w).sum();
    let u = r.iter().filter(|x| x.w == 1).count();
    if !open {
        return;
    }
    let a = profile(r, false, n).unwrap();
    let mut b = profile(r, true, n).unwrap();
    b.rays.sort_unstable_by_key(|x| x.s);
    assert_eq!(a.rays.len(), b.rays.len());
    let mut middle = 0;
    let mut best = 0;
    let mut count = 0;
    let mut long = 0;
    let mut bytes = 0;
    let mut dual = 0;
    for (x, y) in a.rays.iter().zip(&b.rays) {
        assert_eq!((x.s, x.t, x.w, x.l), (y.s, y.t, y.w, y.l));
        let m = x.l.saturating_sub(x.reuse + y.reuse);
        middle += m;
        best += x.l - x.reuse.max(y.reuse);
        if x.reuse > 0 && y.reuse > 0 {
            dual += 1
        }
        count += usize::from(m > 0);
        if x.l >= 16 {
            long += x.w;
            bytes += x.w * (x.l + 1)
        }
    }
    println!("{id},{n},{},{u},{},{},{},{},{},{},{},{},{},{},{middle},{best},{count},{dual},{long},{bytes}",r.len(),a.rays.len(),a.total,a.push,b.push,a.marks,b.marks,a.holes,b.holes,a.max,b.max)
}
