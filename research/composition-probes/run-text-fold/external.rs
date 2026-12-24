//! Open forest geometry. Unsigned external ordinals start at n.
use super::Run;
#[derive(Clone, Copy, Default, Debug)]
struct Edge {
    s: u32,
    t: u32,
    w: u32,
    l: u32,
}
#[derive(Default, Clone, Copy)]
struct Group {
    a: usize,
    b: usize,
    first: usize,
    last: usize,
}
const NONE: usize = usize::MAX;
fn holes(arcs: &mut Vec<Edge>, n: u32, incoming: bool) {
    let mut a: Vec<_> = arcs
        .iter()
        .filter_map(|x| {
            let u = if incoming { x.t } else { x.s };
            (u < n).then_some((u, x.w))
        })
        .collect();
    a.sort_unstable();
    a.push((n, 0));
    let mut end = 0;
    let mut d = n;
    for (u, w) in a {
        if end < u {
            let (s, t) = if incoming { (d, end) } else { (end, d) };
            arcs.push(Edge {
                s,
                t,
                w: u - end,
                l: 0,
            });
            d += u - end
        }
        end = u + w;
    }
}
#[derive(Default)]
struct Stats {
    rounds: usize,
    arcs: usize,
    chain: usize,
    groups: usize,
    peaks: usize,
    overlay: usize,
    material: usize,
    exits: usize,
    long: usize,
    area: usize,
    plain: usize,
    covered: usize,
    mass: usize,
    peak_live: usize,
}
impl Stats {
    fn finish(&mut self, x: Edge) {
        self.exits += 1;
        self.covered += x.w as usize;
        self.mass += (x.l * x.w) as usize;
        if x.l == 0 {
            self.plain += x.w as usize
        }
        if x.l >= 16 {
            self.long += x.w as usize;
            self.area += ((1 + x.l) * x.w) as usize
        }
    }
}
struct Network {
    n: u32,
    wire: Vec<Edge>,
    groups: Vec<Group>,
    ins: Vec<usize>,
    outs: Vec<usize>,
    pred: Vec<usize>,
    succ: Vec<usize>,
    val: Vec<u32>,
}
impl Network {
    fn leaves(
        &self,
        g: usize,
        up: bool,
        peak: usize,
        list: &mut Vec<(u32, u32, u32)>,
        stack: &mut Vec<(usize, u32)>,
    ) {
        list.clear();
        let ctx = if up && peak != NONE {
            self.wire[peak].l
        } else {
            0
        };
        if g == NONE {
            let x = self.wire[peak];
            list.push((if up { x.s } else { x.t }, x.w, ctx));
            return;
        }
        stack.push((g, ctx));
        let (side, tree) = if up {
            (&self.ins, &self.pred)
        } else {
            (&self.outs, &self.succ)
        };
        while let Some((node, len)) = stack.pop() {
            if node >= self.groups.len() {
                let i = !node;
                let x = self.wire[i];
                let origin = if self.val[i] < self.n {
                    self.val[i]
                } else if up {
                    x.s
                } else {
                    x.t
                };
                list.push((origin, x.w, len));
            } else {
                let v = self.groups[node];
                let span = if up {
                    v.first..v.first + v.a
                } else {
                    v.last..v.last + v.b
                };
                for &i in side[span].iter().rev() {
                    let len = if up || self.val[i] >= self.n {
                        len + self.wire[i].l
                    } else {
                        len
                    };
                    stack.push((
                        if self.val[i] < self.n || tree[i] == NONE {
                            !i
                        } else {
                            tree[i]
                        },
                        len,
                    ))
                }
            }
        }
    }
}
fn one(arcs: &[Edge], n: u32, c: &mut Stats) -> Option<(Vec<Edge>, u32)> {
    let mut left: Vec<_> = (0..arcs.len()).filter(|&i| arcs[i].t < n).collect();
    let mut right: Vec<_> = (0..arcs.len()).filter(|&i| arcs[i].s < n).collect();
    left.sort_unstable_by_key(|&i| arcs[i].t);
    right.sort_unstable_by_key(|&i| arcs[i].s);
    let mut next = vec![NONE; arcs.len()];
    let mut heads = vec![true; arcs.len()];
    let mut j = 0;
    for &i in &left {
        while j + 1 < right.len() && arcs[right[j]].s < arcs[i].t {
            j += 1
        }
        let k = right[j];
        if arcs[k].s == arcs[i].t && arcs[k].w == arcs[i].w {
            next[i] = k;
            heads[k] = false
        }
    }
    let mut wire = Vec::new();
    let mut used = 0;
    for (i, &h) in heads.iter().enumerate() {
        if h {
            let mut x = arcs[i];
            let mut j = next[i];
            used += 1;
            while j != NONE {
                used += 1;
                x.t = arcs[j].t;
                x.l += arcs[j].l;
                j = next[j]
            }
            if x.s >= n && x.t >= n {
                c.finish(x)
            } else {
                wire.push(x)
            }
        }
    }
    if used != arcs.len() {
        return None;
    }
    c.chain += wire.len();
    let mut left: Vec<_> = (0..wire.len()).filter(|&i| wire[i].t < n).collect();
    let mut right: Vec<_> = (0..wire.len()).filter(|&i| wire[i].s < n).collect();
    left.sort_unstable_by_key(|&i| wire[i].t);
    right.sort_unstable_by_key(|&i| wire[i].s);
    let mut groups = Vec::new();
    let mut pred = vec![NONE; wire.len()];
    let mut succ = pred.clone();
    let mut a = 0;
    let mut b = 0;
    let mut peaks = Vec::new();
    while a < left.len() {
        let g = groups.len();
        let mut x = Group {
            first: a,
            last: b,
            ..Group::default()
        };
        let mut u = wire[left[a]].t;
        let mut v = wire[right[b]].s;
        assert_eq!(u, v);
        loop {
            if u <= v {
                let i = left[a];
                a += 1;
                x.a += 1;
                succ[i] = g;
                u += wire[i].w
            }
            if v < u {
                let i = right[b];
                b += 1;
                x.b += 1;
                pred[i] = g;
                v += wire[i].w
            }
            if u == v {
                break;
            }
        }
        if x.a > 1 && x.b > 1 {
            peaks.push((g, g, NONE))
        }
        assert!(x.a + x.b > 2);
        groups.push(x);
    }
    let mut val = vec![n; wire.len()];
    let mut size = 0;
    for i in 0..wire.len() {
        let g = pred[i];
        let h = succ[i];
        let l = g != NONE && groups[g].b > 1;
        let r = h != NONE && groups[h].a > 1;
        if !l && !r {
            peaks.push((g, h, i))
        }
        if l && r {
            val[i] = size;
            size += wire[i].w
        }
    }
    c.peaks += peaks.len();
    c.groups += groups.len();
    let net = Network {
        n,
        wire,
        groups,
        ins: left,
        outs: right,
        pred,
        succ,
        val,
    };
    let mut out = Vec::new();
    let mut stack = Vec::new();
    let mut u = Vec::new();
    let mut v = Vec::new();
    for (g, h, i) in peaks {
        net.leaves(g, true, i, &mut u, &mut stack);
        net.leaves(h, false, i, &mut v, &mut stack);
        let (mut a, mut b) = (0, 0);
        let (mut l, mut r) = (0, 0);
        while a < u.len() {
            let (s, w, x) = u[a];
            let (t, z, y) = v[b];
            let k = (w - l).min(z - r);
            let e = Edge {
                s: s + l,
                t: t + r,
                w: k,
                l: x + y,
            };
            c.overlay += 1;
            c.material += e.l as usize;
            if e.s >= n && e.t >= n {
                c.finish(e)
            } else {
                out.push(e)
            }
            l += k;
            r += k;
            if l == w {
                a += 1;
                l = 0
            }
            if r == z {
                b += 1;
                r = 0
            }
        }
        assert_eq!(b, v.len());
    }
    Some((out, size))
}
pub fn stats(r: &[Run], id: usize, open: bool) {
    let n = r.iter().map(|x| x.w as u32).sum::<u32>();
    let mut arcs: Vec<_> = r
        .iter()
        .filter(|x| x.w > 1)
        .map(|x| Edge {
            s: x.s as u32,
            t: x.t as u32,
            w: x.w as u32,
            l: 1,
        })
        .collect();
    let u = r.len() - arcs.len();
    holes(&mut arcs, n, true);
    holes(&mut arcs, n, false);
    let mut c = Stats::default();
    let mut size = n;
    while !arcs.is_empty() && c.rounds < 32 {
        c.rounds += 1;
        c.arcs += arcs.len();
        c.peak_live = c.peak_live.max(arcs.len());
        let Some((new, z)) = one(&arcs, n, &mut c) else {
            break;
        };
        if z >= size {
            break;
        }
        arcs = new;
        size = z;
        assert_eq!(
            c.mass + u + arcs.iter().map(|x| (x.l * x.w) as usize).sum::<usize>(),
            n as usize
        );
    }
    let ok = arcs.is_empty() && u != 0;
    if ok {
        assert_eq!(c.covered, u)
    }
    println!(
        "{id},{},{n},{},{u},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        open as u8,
        r.len(),
        ok as u8,
        c.rounds,
        c.arcs,
        c.chain,
        c.groups,
        c.peaks,
        c.overlay,
        c.material,
        c.exits,
        c.long,
        c.area,
        c.plain,
        c.mass,
        c.peak_live,
        arcs.len()
    )
}
