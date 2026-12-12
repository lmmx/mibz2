// Research only. Included in a temporary copy of the crate. No release changes.
#![forbid(unsafe_code)]
use crate::runs::Runs;
type U = u32;
type V<T> = Vec<T>;
const END: U = U::MAX;
const LIMIT: U = 16;
const MASK: U = (1 << 20) - 1;
#[derive(Clone, Copy)]
struct Arc {
    src: U,
    dst: U,
    w: U,
}
#[derive(Clone, Copy)]
struct Wire {
    l: U,
    f: U,
    w: U,
    label: U,
}
#[derive(Default)]
struct Diagonal {
    d: V<Arc>,
    dd: V<Arc>,
    q: V<Arc>,
}
fn compose(x: &[Arc], y: &[Arc], out: &mut V<Arc>) {
    let mut j = 0;
    for a in x {
        let end = a.dst + a.w;
        while j < y.len() && y[j].src < end {
            let b = y[j];
            let lo = a.dst.max(b.src);
            let hi = end.min(b.src + b.w);
            if lo < hi {
                out.push(Arc {
                    src: a.src + lo - a.dst,
                    dst: b.dst + lo - b.src,
                    w: hi - lo,
                });
            }
            if end < b.src + b.w {
                break;
            }
            j += 1;
        }
    }
}
fn cumulative(h: &[U; 256]) -> [U; 257] {
    let mut b = [0; 257];
    for i in 0..256 {
        b[i + 1] = b[i] + h[i];
    }
    b
}
fn letter(c: &[U; 257], x: U) -> usize {
    c.partition_point(|&z| z <= x) - 1
}
struct Patch {
    byte: U,
    n: U,
}
struct Pieces {
    thick: V<Wire>,
    thin: V<(U, U)>,
    counts: [U; 256],
    patches: V<Patch>,
    root: U,
    expect: U,
}
// F-label on arrival. The last arrival is p, whose label was paid first.
fn collect(raw: &[u16], c: &[U; 257], p: U) -> Option<Pieces> {
    let mut di = Diagonal::default();
    let mut cur = *c;
    let mut l = 0;
    let mut mate = END;
    for &r in raw {
        let a = (r >> 8) as usize;
        let w = (r & 255) as U;
        let f = cur[a];
        cur[a] += w;
        if f <= p && p < f + w {
            mate = l + p - f;
        }
        let lo = l.max(c[a]);
        let hi = (l + w).min(c[a + 1]);
        if lo < hi {
            di.d.push(Arc {
                src: f + lo - l,
                dst: lo,
                w: hi - lo,
            });
        }
        l += w;
    }
    if mate == p || mate == END || di.d.len() > 32768 {
        return None;
    }
    compose(&di.d, &di.d, &mut di.dd);
    compose(&di.dd, &di.d, &mut di.q);
    if di.q.iter().map(|t| t.w).sum::<U>() > 1024 {
        return None;
    }
    // A quartet wrapping the mark has p at one of its inner rows. Check
    // these by membership in the two shorter projections.
    // Expand at most 1024 candidates. Keep the D^3 source projection immutable.
    let q: Vec<Arc> =
        di.q.iter()
            .flat_map(|v| {
                (0..v.w).map(|i| Arc {
                    src: v.src + i,
                    dst: v.dst + i,
                    w: 1,
                })
            })
            .collect();
    let mut index = [0usize; 256];
    let mut j = 0;
    for (a, item) in index.iter_mut().enumerate() {
        while j < q.len() && q[j].dst < c[a] {
            j += 1
        }
        *item = j;
    }
    let mut g = Pieces {
        thick: Vec::with_capacity(4096),
        thin: Vec::with_capacity(raw.len()),
        counts: [0; 256],
        patches: vec![Patch { byte: 0, n: 0 }],
        root: letter(c, p) as U,
        expect: l,
    };
    cur = *c;
    l = 0;
    let mut h = 0;
    for &r in raw {
        let a = (r >> 8) as usize;
        let w = (r & 255) as U;
        let f = cur[a];
        cur[a] += w;
        let stop = l + w;
        let mut i = l;
        while i < stop {
            while c[h + 1] <= i {
                h += 1
            }
            let mut end = stop.min(c[h + 1]);
            let mut big = w > LIMIT;
            let mut tag = h as U;
            let k = index[a];
            let mut hit = false;
            if k < q.len() {
                let q = q[k];
                let y = f + i - l;
                if q.dst < y + end - i {
                    end = i + q.dst - y;
                }
                if y == q.dst {
                    // p in any of the three following vertices invalidates this
                    // shortcut. Conservatively refuse whenever p is in the same
                    // repeated-letter bucket and one of those positions.
                    if p == y || p == i || h == a {
                        return None;
                    }
                    if p >= c[a] && p < c[a + 1] {
                        let mut x = q.src;
                        for _ in 0..2 {
                            let v = di.d[di.d.partition_point(|z| z.src + z.w <= x)];
                            x = v.dst + x - v.src;
                            if x == p {
                                return None;
                            }
                        }
                    }
                    let z = di.q.partition_point(|v| v.src + v.w <= i);
                    if z < di.q.len() && di.q[z].src <= i {
                        return None;
                    }
                    tag = 256 + g.patches.len() as U;
                    g.patches.push(Patch {
                        byte: a as U,
                        n: h as U,
                    });
                    g.expect = g.expect - 1 + h as U;
                    // Advance only the fourth coordinate in a separate cursor below.
                    hit = true;
                    big = false;
                    end = i + 1;
                }
            }
            if i == p {
                tag = 256;
                big = false;
                end = i + 1;
            } else if i == mate {
                if hit {
                    return None;
                }
                big = true;
                end = i + 1;
            } else {
                if p > i {
                    end = end.min(p)
                }
                if mate > i {
                    end = end.min(mate)
                }
            }
            if end <= i {
                return None;
            }
            let len = end - i;
            if big {
                g.thick.push(Wire {
                    l: i,
                    f: f + i - l,
                    w: len,
                    label: tag,
                });
            } else {
                g.counts[a] += len;
                g.thin.push(((a as U) << 8 | len, tag));
            }
            if hit {
                index[a] += 1;
            }
            i = end;
        }
        l = stop;
    }
    Some(g)
}
#[derive(Clone, Copy)]
struct Node {
    w: U,
    id: U,
    pr: [U; 2],
    nx: [U; 2],
}
struct Lists {
    v: V<Node>,
    h: [U; 2],
    t: [U; 2],
    rules: V<[U; 2]>,
}
impl Lists {
    fn put(&mut self, id: U, w: U) -> U {
        self.v.push(Node {
            w,
            id,
            pr: [END; 2],
            nx: [END; 2],
        });
        (self.v.len() - 1) as U
    }
    fn insert(&mut self, s: usize, i: U, p: U) {
        let q = if p == END {
            self.h[s]
        } else {
            self.v[p as usize].nx[s]
        };
        self.v[i as usize].pr[s] = p;
        self.v[i as usize].nx[s] = q;
        if p == END {
            self.h[s] = i
        } else {
            self.v[p as usize].nx[s] = i
        }
        if q == END {
            self.t[s] = i
        } else {
            self.v[q as usize].pr[s] = i
        }
    }
    fn unlink(&mut self, s: usize, i: U) {
        let p = self.v[i as usize].pr[s];
        let q = self.v[i as usize].nx[s];
        if p == END {
            self.h[s] = q
        } else {
            self.v[p as usize].nx[s] = q
        }
        if q == END {
            self.t[s] = p
        } else {
            self.v[q as usize].pr[s] = p
        }
    }
    fn trace(&mut self, mut n: U, ports: U) -> Option<()> {
        let mut fuel = self.v.len() * 12 + 256;
        while n > 0 {
            let [x, y] = self.t;
            if x == y || x == END || y == END || fuel == 0 {
                return None;
            }
            fuel -= 1;
            let a = self.v[x as usize];
            let b = self.v[y as usize];
            let s = usize::from(a.w > b.w);
            let i = self.t[s];
            let j = self.t[1 - s];
            let w = a.w.min(b.w);
            n = n.checked_sub(w)?;
            if a.id == 0 || b.id == 0 {
                self.v[i as usize].id = a.id + b.id;
            } else {
                self.v[i as usize].id = 257 + self.rules.len() as U;
                self.rules.push([a.id, b.id]);
            }
            self.unlink(s, i);
            self.insert(s, i, j);
            self.v[j as usize].w -= w;
            if self.v[j as usize].w == 0 {
                self.unlink(0, j);
                self.unlink(1, j);
            }
        }
        let mut d = 0;
        let mut u = self.h[1];
        while u != END {
            let v = &mut self.v[u as usize];
            v.pr[1] = d;
            d += v.w;
            u = v.nx[1];
        }
        (d == ports).then_some(())
    }
}
struct Boundary {
    list: Lists,
    events: V<(U, i32)>,
    ports: U,
    root: U,
}
fn boundary(w: &[Wire], n: U, p: U) -> Option<Boundary> {
    let r = w.len();
    if r > 16000 {
        return None;
    }
    let mut order: Vec<usize> = (0..r).collect();
    order.sort_unstable_by_key(|&i| w[i].f);
    let mut list = Lists {
        v: V::with_capacity(3 * r),
        h: [END; 2],
        t: [END; 2],
        rules: V::with_capacity(r * 2),
    };
    for z in w {
        list.put(z.label + 1, z.w);
    }
    let mut events = V::new();
    let mut prefix = [END; 2];
    let (mut i, mut j, mut x, mut s, mut ports, mut live, mut root) = (0, 0, 0, 0, 0, 0, END);
    // Append aligned gaps to their own list and its opposite prefix.
    while x < n {
        let mut end = n;
        let l = i < r && w[i].l <= x;
        let f = j < r && w[order[j]].f <= x;
        if i < r {
            if x == w[i].l {
                list.insert(0, i as U, list.t[0]);
            }
            end = end.min(w[i].l + if l { w[i].w } else { 0 });
        }
        if j < r {
            let k = order[j];
            if x == w[k].f {
                list.insert(1, k as U, list.t[1]);
            }
            end = end.min(w[k].f + if f { w[k].w } else { 0 });
        }
        if end <= x {
            return None;
        }
        let width = end - x;
        if l != f {
            let side = usize::from(l);
            let id = list.put(0, width);
            list.insert(side, id, list.t[side]);
            list.insert(1 - side, id, prefix[1 - side]);
            prefix[1 - side] = id;
            if f {
                if x <= p && p < end {
                    root = ports + p - x;
                }
                ports += width;
            }
            events.push((s, if f { width as i32 } else { -(width as i32) }));
        }
        if !l {
            s += width;
        }
        if l && w[i].l + w[i].w == end {
            i += 1;
        }
        if f && w[order[j]].f + w[order[j]].w == end {
            j += 1;
        }
        if l || f {
            live += width;
        }
        x = end;
    }
    if root == END || ports >= 65536 || s + ports > MASK || s > 300000 {
        return None;
    }
    list.trace(live, ports)?;
    events.push((END, 0));
    Some(Boundary {
        list,
        events,
        ports,
        root,
    })
}
fn scatter(g: &Pieces, b: &Boundary) -> Option<(V<U>, V<U>)> {
    let mut cur = cumulative(&g.counts);
    let m = cur[256];
    let mut edges = vec![0; m as usize];
    let mut enter = V::with_capacity(b.ports as usize);
    let (mut l, mut f, mut v, mut j) = (0, 0, 0, 0);
    let mut exit = 0;
    for &(a, tag) in &g.thin {
        let mut len = a & 255;
        let k = &mut cur[(a >> 8) as usize];
        while len != 0 {
            while b.events[j].0 == l {
                let d = b.events[j].1;
                if d < 0 {
                    enter.extend(f..f + (-d) as U);
                    f += (-d) as U;
                } else {
                    exit = d as U;
                }
                j += 1;
            }
            let w = if exit == 0 {
                len.min(b.events[j].0 - l)
            } else {
                len.min(exit)
            };
            let addr = if exit > 0 {
                let h = m + v;
                v += w;
                exit -= w;
                h
            } else {
                f += w;
                f - w
            };
            let code = tag << 20 | addr;
            for (t, e) in edges[*k as usize..(*k + w) as usize].iter_mut().enumerate() {
                *e = code + t as U;
            }
            *k += w;
            len -= w;
            l += w;
        }
    }
    while b.events[j].0 == l {
        let d = b.events[j].1;
        if d >= 0 {
            return None;
        }
        enter.extend(f..f + (-d) as U);
        f += (-d) as U;
        j += 1;
    }
    (f == m && v == b.ports && enter.len() == v as usize).then_some((edges, enter))
}
#[derive(Clone, Copy, Default)]
struct Step {
    next: u16,
    lsize: u16,
    long: U,
    short: U,
    ssize: U,
}
fn evaluate(
    g: &Pieces,
    b: &Boundary,
    edges: &[U],
    entry: &[U],
    n: U,
    out: &mut Vec<u8>,
) -> Option<()> {
    let m = edges.len() as U;
    let mut route = vec![Step::default(); b.ports as usize];
    let mut left = V::with_capacity(65536);
    let mut right = V::with_capacity(m as usize + 8192);
    let mut stack = V::with_capacity(256);
    let mut v = b.list.h[0];
    let (mut ls, mut sl, mut used) = (0, 0, 0);
    while v != END {
        let t = b.list.v[v as usize];
        let lo = left.len() as U;
        if t.id == 0 {
            return None;
        }
        stack.push(t.id);
        while let Some(a) = stack.pop() {
            if a <= 256 {
                left.push((a - 1) as u8);
            } else {
                let [x, y] = b.list.rules[(a - 257) as usize];
                stack.push(y);
                stack.push(x);
            }
            if left.len() > n as usize {
                return None;
            }
        }
        let len = left.len() as U - lo;
        if len > 65535 || len > (n - m - used) / t.w {
            return None;
        }
        used += len * t.w;
        for k in 0..t.w {
            let mut y = entry[ls];
            ls += 1;
            let mid = right.len() as U;
            while y < m {
                sl += 1;
                if sl > m {
                    return None;
                }
                let h = edges[y as usize];
                y = h & MASK;
                let a = h >> 20;
                if a < 256 {
                    right.push(a as u8);
                } else {
                    let r = &g.patches[(a - 256) as usize];
                    right.resize(right.len() + r.n as usize, r.byte as u8);
                }
            }
            route[(t.pr[1] + k) as usize] = Step {
                next: (y - m) as u16,
                lsize: len as u16,
                long: lo,
                short: mid,
                ssize: right.len() as U - mid,
            };
        }
        v = t.nx[0];
    }
    if sl != m || used != n - m || used + right.len() as U + 1 != g.expect {
        return None;
    }
    out.clear();
    out.reserve(g.expect as usize);
    out.push(g.root as u8);
    let mut i = b.root;
    for step in 0..route.len() {
        if step != 0 && i == b.root {
            return None;
        }
        let e = route[i as usize];
        out.extend_from_slice(&left[e.long as usize..e.long as usize + e.lsize as usize]);
        out.extend_from_slice(&right[e.short as usize..(e.short + e.ssize) as usize]);
        i = e.next as U;
    }
    (i == b.root && out.len() == g.expect as usize).then_some(())
}
pub fn run(r: &Runs, n: usize, p: U, out: &mut Vec<u8>) -> Option<()> {
    if !(65536..=900000).contains(&n) || r.records().len() > 260000 {
        return None;
    }
    let c = cumulative(r.diag_counts());
    let g = collect(r.records(), &c, p)?;
    let b = boundary(&g.thick, n as U, p)?;
    let (edges, entry) = scatter(&g, &b)?;
    evaluate(&g, &b, &edges, &entry, n as U, out)
}
