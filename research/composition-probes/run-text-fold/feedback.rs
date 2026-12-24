//! Cost oracle for acyclic run queues. Letter lengths are exact, including
//! all split propagation. No queue or scheduling work is supplied in a decoder.
use super::Run;
use std::{cmp::Reverse, collections::BinaryHeap};
const NIL: usize = usize::MAX;
#[derive(Clone, Copy, Debug)]
struct Contact {
    u: usize,
    v: usize,
    w: usize,
}
struct Graph {
    edges: Vec<Contact>,
    ins: Vec<Vec<usize>>,
    outs: Vec<Vec<usize>>,
    mass: Vec<usize>,
    units: usize,
}
impl Graph {
    fn make(r: &[Run], rev: bool) -> Self {
        let mut x = Vec::new();
        let mut y = Vec::new();
        let mut mass = Vec::new();
        let n: usize = r.iter().map(|a| a.w).sum();
        let mut units = 0;
        for a in r {
            if a.w == 1 {
                units += 1;
                continue;
            }
            let (s, t) = if rev { (a.t, a.s) } else { (a.s, a.t) };
            x.push((s, a.w, mass.len()));
            y.push((t, a.w, mass.len()));
            mass.push(a.w)
        }
        fn fill(a: &mut Vec<(usize, usize, usize)>, n: usize) -> Vec<(usize, usize)> {
            let mut v = Vec::new();
            a.sort_unstable();
            let mut prev = 0;
            for &(q, w, i) in a.iter() {
                if q != prev {
                    v.push((q, NIL))
                }
                prev = q + w;
                v.push((prev, i))
            }
            if prev < n {
                v.push((n, NIL))
            }
            v
        }
        let x = fill(&mut x, n);
        let y = fill(&mut y, n);
        let k = mass.len();
        let mut g = Self {
            edges: Vec::new(),
            ins: vec![Vec::new(); k],
            outs: vec![Vec::new(); k],
            mass,
            units,
        };
        let (mut i, mut j, mut q) = (0, 0, 0);
        while q < n {
            let (a, u) = y[i];
            let (b, v) = x[j];
            let h = a.min(b);
            let id = g.edges.len();
            g.edges.push(Contact { u, v, w: h - q });
            if u != NIL {
                g.outs[u].push(id)
            }
            if v != NIL {
                g.ins[v].push(id)
            }
            i += usize::from(a == h);
            j += usize::from(b == h);
            q = h
        }
        g
    }
    fn dfs(&self, reverse: bool) -> Vec<usize> {
        let k = self.mass.len();
        let mut seen = vec![false; k];
        let mut order = Vec::new();
        let mut todo = Vec::new();
        for h in 0..k {
            let i = if reverse { k - 1 - h } else { h };
            if seen[i] {
                continue;
            }
            seen[i] = true;
            todo.push((i, 0));
            while let Some((j, l)) = todo.pop() {
                let adj = &self.outs[j];
                if l == adj.len() {
                    order.push(j);
                    continue;
                }
                todo.push((j, l + 1));
                let v = self.edges[adj[if reverse { adj.len() - l - 1 } else { l }]].v;
                if v != NIL && !seen[v] {
                    seen[v] = true;
                    todo.push((v, 0))
                }
            }
        }
        order.reverse();
        order
    }
    fn cyclic(&self, order: &[usize]) -> (usize, usize, usize) {
        let mut seen = vec![false; self.mass.len()];
        let mut todo = Vec::new();
        let (mut count, mut max, mut area) = (0, 0, 0);
        for &i in order {
            if seen[i] {
                continue;
            }
            let (mut size, mut sum, mut looped) = (0, 0, false);
            seen[i] = true;
            todo.push(i);
            while let Some(j) = todo.pop() {
                size += 1;
                sum += self.mass[j];
                for &e in &self.ins[j] {
                    let u = self.edges[e].u;
                    looped |= u == j;
                    if u != NIL && !seen[u] {
                        seen[u] = true;
                        todo.push(u)
                    }
                }
            }
            if size > 1 || looped {
                count += size;
                max = max.max(size);
                area += sum
            }
        }
        (count, max, area)
    }
    fn peel(&self, reverse: bool) -> (Vec<usize>, usize) {
        let k = self.mass.len();
        let mut shots = 0;
        let mut heap = BinaryHeap::new();
        let mut ready = Vec::new();
        let mut deg = vec![0; k];
        for (i, adj) in self.ins.iter().enumerate() {
            for &e in adj {
                let x = self.edges[e];
                if x.u != NIL {
                    deg[i] += x.w
                }
            }
            if deg[i] == 0 {
                ready.push(i)
            } else {
                heap.push((Reverse(deg[i]), if reverse { i } else { k - 1 - i }, i));
                shots += 1
            }
        }
        let mut order = Vec::new();
        while order.len() < k {
            let j = if let Some(i) = ready.pop() {
                i
            } else {
                loop {
                    let (Reverse(d), _, i) = heap.pop().unwrap();
                    if d == deg[i] {
                        break i;
                    }
                }
            };
            deg[j] = NIL;
            order.push(j);
            for &e in &self.outs[j] {
                let x = self.edges[e];
                let i = x.v;
                if i == NIL || deg[i] == NIL {
                    continue;
                }
                deg[i] -= x.w;
                if deg[i] == 0 {
                    ready.push(i)
                } else {
                    heap.push((Reverse(deg[i]), if reverse { i } else { k - 1 - i }, i));
                    shots += 1
                }
            }
        }
        (order, shots)
    }
}
#[derive(Clone, Copy, Debug, Default)]
struct Part {
    w: usize,
    node: usize,
    tag: usize,
    leaves: usize,
}
impl Part {
    fn leaf(w: usize) -> Self {
        Part {
            w,
            node: NIL,
            tag: 0,
            leaves: 1,
        }
    }
}
#[derive(Default)]
struct Store {
    list: Vec<(Part, Part)>,
    todo: Vec<(Part, bool)>,
    walk: Vec<Part>,
    splits: usize,
    opened: usize,
    joins: usize,
    cuts: usize,
    tagged: usize,
    upd: usize,
    pieces: usize,
    full: usize,
    bytes: usize,
    area: usize,
    long: usize,
    block: usize,
    short: usize,
}
impl Store {
    #[inline]
    fn join(&mut self, a: Part, b: Part) -> Part {
        if a.w == 0 {
            return b;
        }
        if b.w == 0 {
            return a;
        }
        self.joins += 1;
        let id = self.list.len();
        self.list.push((a, b));
        Part {
            w: a.w + b.w,
            node: id,
            tag: 0,
            leaves: a.leaves + b.leaves,
        }
    }
    fn split(&mut self, mut t: Part, mut d: usize) -> (Part, Part) {
        assert!(d > 0 && d <= t.w);
        if d == t.w {
            return (t, Part::default());
        }
        self.splits += 1;
        let (mut x, mut y) = loop {
            if t.node == NIL {
                self.cuts += 1;
                break (Part { w: d, ..t }, Part { w: t.w - d, ..t });
            }
            self.opened += 1;
            let (mut l, mut r) = self.list[t.node];
            if t.tag != 0 {
                self.tagged += 1;
                self.upd += usize::from(l.tag != 0) + usize::from(r.tag != 0);
                l.tag += t.tag;
                r.tag += t.tag;
            }
            if d == l.w {
                break (l, r);
            } else if d < l.w {
                self.todo.push((r, true));
                t = l
            } else {
                self.todo.push((l, false));
                d -= l.w;
                t = r
            }
        };
        while let Some((u, right)) = self.todo.pop() {
            if right {
                y = self.join(y, u)
            } else {
                x = self.join(u, x)
            }
        }
        (x, y)
    }
    fn release(&mut self, p: Part, unit: bool) {
        self.walk.push(p);
        while let Some(z) = self.walk.pop() {
            if z.node == NIL {
                self.pieces += 1;
                self.full += usize::from(z.tag > 0);
                self.bytes += z.tag;
                let h = z.tag + usize::from(unit);
                self.area += h * z.w;
                if h > 16 {
                    self.long += z.w;
                    self.block += h * z.w
                } else {
                    self.short += z.w
                }
            } else {
                let (mut a, mut b) = self.list[z.node];
                a.tag += z.tag;
                b.tag += z.tag;
                self.walk.push(b);
                self.walk.push(a)
            }
        }
    }
}
fn simulate(
    id: usize,
    g: &Graph,
    rev: bool,
    kind: usize,
    order: &[usize],
    scc: (usize, usize, usize),
    heap: usize,
) {
    let k = g.mass.len();
    let mut time = vec![0; k];
    for (t, &i) in order.iter().enumerate() {
        time[i] = t
    }
    let mut ins = vec![Part::default(); g.edges.len()];
    let mut store = Store::default();
    let (mut cuts, mut feedback, mut pairs, mut entries) = (0, 0, 0, 0);
    let mut ends = vec![false; g.edges.len()];
    for (e, &Contact { u, v, w }) in g.edges.iter().enumerate() {
        let back = u != NIL && v != NIL && time[u] >= time[v];
        if back {
            cuts += 1;
            feedback += w
        }
        pairs += usize::from(u != NIL && v != NIL);
        ends[e] = v == NIL || back;
        if u == NIL || back {
            let z = Part::leaf(w);
            entries += 1;
            if v == NIL {
                store.release(z, true)
            } else {
                ins[e] = z
            }
        }
    }
    let mut touched = 0;
    let mut width = 0;
    for &i in order {
        let mut t = Part::default();
        for &e in &g.ins[i] {
            t = store.join(t, ins[e])
        }
        assert_eq!(t.w, g.mass[i]);
        touched += t.leaves;
        width = width.max(t.leaves);
        t.tag += 1;
        for &e in &g.outs[i] {
            let (left, r) = store.split(t, g.edges[e].w);
            t = r;
            if ends[e] {
                store.release(left, g.edges[e].v == NIL)
            } else {
                ins[e] = left
            }
        }
        assert_eq!(t.w, 0)
    }
    let s = store;
    assert_eq!(s.pieces, s.cuts + entries);
    assert_eq!(s.short + s.long, g.units + feedback);
    assert_eq!(s.area, g.units + g.mass.iter().sum::<usize>());
    let result = [
        id,
        usize::from(rev),
        kind,
        k,
        g.units,
        g.edges.len(),
        pairs,
        scc.0,
        scc.1,
        scc.2,
        heap,
        cuts,
        feedback,
        entries,
        touched,
        width,
        s.joins,
        s.splits,
        s.opened,
        s.cuts,
        s.tagged,
        s.upd,
        s.pieces,
        s.full,
        s.bytes,
        s.short,
        s.long,
        s.block,
    ];
    println!(
        "{}",
        result
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    )
}
pub fn stats(r: &[Run], id: usize, open: bool) {
    if !open {
        return;
    }
    for rev in [false, true] {
        let g = Graph::make(r, rev);
        let first = g.dfs(false);
        let scc = g.cyclic(&first);
        for kind in 0..4 {
            let (order, heap) = match kind {
                0 => (first.clone(), 0),
                1 => (g.dfs(true), 0),
                2 => g.peel(false),
                _ => g.peel(true),
            };
            simulate(id, &g, rev, kind, &order, scc, heap);
        }
    }
}
