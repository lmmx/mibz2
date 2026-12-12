#![forbid(unsafe_code)]

use crate::{Book, CoreVertex, RefinedColumn, Run, WocResult, NONE};

#[derive(Clone, Debug, Default)]
pub struct FrozenMeter {
    pub initial: u64,
    pub vertices: u64,
    pub edges: u64,
    pub slots: u64,
    pub joined: u64,
    pub paths: u64,
    pub price: u64,
    pub waves: u64,
    pub retry: u64,
    pub test: u64,
    pub propose: u64,
    pub refresh: u64,
    pub multi: u64,
    pub common: u64,
    pub scans: u64,
    pub finds: u64,
    pub probes: u64,
    pub again: u64,
    pub peak: u64,
    pub rank: u64,
    pub working_bytes: u64,
}

impl FrozenMeter {
    pub fn add(&mut self, o: &Self) {
        self.initial += o.initial;
        self.vertices += o.vertices;
        self.edges += o.edges;
        self.slots += o.slots;
        self.joined += o.joined;
        self.paths += o.paths;
        self.price += o.price;
        self.waves += o.waves;
        self.retry += o.retry;
        self.test += o.test;
        self.propose += o.propose;
        self.refresh += o.refresh;
        self.multi += o.multi;
        self.common += o.common;
        self.scans += o.scans;
        self.finds += o.finds;
        self.probes += o.probes;
        self.again += o.again;
        self.peak = self.peak.max(o.peak);
        self.rank += o.rank;
        self.working_bytes = self.working_bytes.max(o.working_bytes);
    }
}

#[inline]
fn mask(k: usize) -> u64 {
    (1u64 << k) - 1
}

#[derive(Clone, Copy, Debug)]
struct Strip {
    x: u32,
    other: u32,
}

#[derive(Clone, Debug)]
struct Axis {
    list: Vec<Strip>,
    bits: Vec<u64>,
    base: Vec<u32>,
}

impl Axis {
    fn from_strips(mut list: Vec<Strip>, n: u32) -> Self {
        let words = ((n as usize) >> 6) + 1;
        let mut bits = vec![0u64; words];
        for e in &list {
            let x = e.x as usize;
            bits[x >> 6] |= 1u64 << (x & 63);
        }
        let mut base = Vec::with_capacity(words);
        let mut p = 0u32;
        for &u in &bits {
            base.push(p);
            p += u.count_ones();
        }
        debug_assert_eq!(p as usize, list.len());
        list.push(Strip { x: n, other: n });
        Self { list, bits, base }
    }

    #[inline]
    fn rank(&self, x: u32) -> usize {
        let xu = x as usize;
        self.base[xu >> 6] as usize + (self.bits[xu >> 6] & mask(xu & 63)).count_ones() as usize
    }

    #[inline]
    fn index(&self, x: u32) -> usize {
        self.rank(x + 1) - 1
    }

    #[inline]
    fn cut(&self, x: u32) -> bool {
        let xu = x as usize;
        ((self.bits[xu >> 6] >> (xu & 63)) & 1) != 0
    }

    #[inline]
    fn project(&self, x: u32) -> u32 {
        let a = self.list[self.index(x)];
        x + a.other - a.x
    }

    fn memory_bytes(&self) -> usize {
        self.list.len() * std::mem::size_of::<Strip>() + self.bits.len() * 8 + self.base.len() * 4
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FVertex {
    pub l: u32,
    pub f: u32,
    pub w: u32,
    pub word: u32,
}

impl FVertex {
    #[inline]
    fn at(&self, s: usize) -> u32 {
        if s != 0 {
            self.f
        } else {
            self.l
        }
    }
}

#[derive(Clone, Debug)]
pub struct FrozenInitial {
    a: [Axis; 2],
    v: Vec<FVertex>,
    pub n: u32,
    pub p: u32,
}

impl FrozenInitial {
    pub fn from_runs(runs: &[Run], n: u32, p: u32) -> Self {
        let col = RefinedColumn::from_runs(runs, n, p);
        Self::from_refined(&col)
    }

    pub fn from_refined(col: &RefinedColumn) -> Self {
        let r = col.r;
        let mut l_list = Vec::with_capacity(r + 1);
        for i in 0..r {
            let fj = col.l_to_f[i] as usize;
            l_list.push(Strip {
                x: col.l_pos[i],
                other: col.f_pos[fj],
            });
        }
        let mut f_list = Vec::with_capacity(r + 1);
        for j in 0..r {
            let li = col.f_to_l[j] as usize;
            f_list.push(Strip {
                x: col.f_pos[j],
                other: col.l_pos[li],
            });
        }
        let a0 = Axis::from_strips(l_list, col.n);
        let a1 = Axis::from_strips(f_list, col.n);
        let mut v = Vec::with_capacity(col.buckets.len());
        for bk in &col.buckets {
            let pos = col.l_pos[bk.l_lo as usize];
            v.push(FVertex {
                l: pos,
                f: pos,
                w: bk.w,
                word: bk.sym as u32,
            });
        }
        Self {
            a: [a0, a1],
            v,
            n: col.n,
            p: col.p,
        }
    }

    pub fn memory_bytes(&self) -> usize {
        self.a[0].memory_bytes()
            + self.a[1].memory_bytes()
            + self.v.len() * std::mem::size_of::<FVertex>()
    }
}

#[derive(Clone, Debug)]
struct Directory {
    id: Vec<u32>,
    m: Vec<Vec<u64>>,
}

impl Directory {
    fn new(n: u32) -> Self {
        let mut m = Vec::new();
        let mut k = (n as usize).div_ceil(64).max(1);
        loop {
            m.push(vec![0u64; k]);
            if k == 1 {
                break;
            }
            k = k.div_ceil(64);
        }
        Self {
            id: vec![NONE; n as usize],
            m,
        }
    }

    #[inline]
    fn add(&mut self, mut x: usize, i: u32) {
        self.id[x] = i;
        for z in &mut self.m {
            let q = &mut z[x >> 6];
            let old = *q;
            *q |= 1u64 << (x & 63);
            if old != 0 {
                break;
            }
            x >>= 6;
        }
    }

    #[inline]
    fn prev(&self, mut x: usize, b: &mut FrozenMeter) -> u32 {
        b.finds += 1;
        let mut h = 0usize;
        loop {
            b.probes += 1;
            let v = self.m[h][x >> 6] & (u64::MAX >> (63 - (x & 63)));
            if v != 0 {
                x = (x & !63) + 63 - (v.leading_zeros() as usize);
                break;
            }
            x = (x >> 6) - 1;
            h += 1;
        }
        while h > 0 {
            h -= 1;
            b.probes += 1;
            x = x * 64 + 63 - (self.m[h][x].leading_zeros() as usize);
        }
        let res = self.id[x];
        debug_assert_ne!(res, NONE);
        res
    }

    fn memory_bytes(&self) -> usize {
        self.id.len() * 4 + self.m.iter().map(|v| v.len() * 8).sum::<usize>()
    }
}

#[derive(Clone, Copy)]
struct Link {
    l: u32,
    f: u32,
}

#[derive(Clone, Copy)]
struct PathStep {
    id: u32,
    t: u32,
}

pub struct FrozenNetwork<'a> {
    init: &'a FrozenInitial,
    d: [Directory; 2],
    pub v: Vec<FVertex>,
    pub words: Book,
    pub b: FrozenMeter,
    pending: Vec<Link>,
    pub heads: Vec<u32>,
    path: Vec<PathStep>,
    p: u32,
    pub closed: bool,
}

impl<'a> FrozenNetwork<'a> {
    pub fn new(init: &'a FrozenInitial) -> Self {
        let initial_edges = (init.a[0].list.len() - 1) as u64;
        let mut net = Self {
            init,
            d: [Directory::new(init.n), Directory::new(init.n)],
            v: Vec::with_capacity(initial_edges as usize * 2),
            words: Book::new(initial_edges as usize * 2),
            b: FrozenMeter {
                initial: initial_edges,
                edges: initial_edges,
                slots: init.n as u64,
                ..Default::default()
            },
            pending: Vec::new(),
            heads: Vec::new(),
            path: Vec::new(),
            p: init.p,
            closed: false,
        };
        for &e in &init.v {
            net.start(e);
        }
        net
    }

    /// Initialize directly at the exact 1-core produced by `WOC-1`, bypassing `first()` completely
    /// (zero Stage-1 rank calls, zero Stage-1 proposals/duplicates, zero Stage-1 Directory writes).
    pub fn from_woc1(init: &'a FrozenInitial, col: &RefinedColumn, woc: WocResult) -> Self {
        let initial_edges = (init.a[0].list.len() - 1) as u64;
        let mut d0 = Directory::new(init.n);
        let mut d1 = Directory::new(init.n);
        let mut v = Vec::with_capacity(woc.core.len() * 2 + 16);
        let mut heads = Vec::with_capacity(
            (woc.metrics.edges.saturating_sub(woc.metrics.vertices)) as usize + 16,
        );

        for cv in &woc.core {
            let id = v.len() as u32;
            v.push(FVertex {
                l: cv.l_start,
                f: cv.f_start,
                w: cv.w,
                word: cv.word,
            });
            d0.add(cv.l_start as usize, id);
            d1.add(cv.f_start as usize, id);
            if cv.w > 1 {
                for s in (cv.l_lo + 1)..cv.l_hi {
                    heads.push(col.l_pos[s as usize]);
                }
            }
        }

        let b = FrozenMeter {
            initial: initial_edges,
            vertices: woc.metrics.vertices,
            edges: woc.metrics.edges,
            slots: woc.metrics.mass,
            joined: woc.metrics.smooth,
            paths: woc.metrics.total_cuts,
            price: woc.metrics.total_cuts,
            scans: woc.metrics.total_scans,
            ..Default::default()
        };
        debug_assert!(woc.closed_cycle || heads.len() as u64 == b.edges - b.vertices);

        Self {
            init,
            d: [d0, d1],
            v,
            words: woc.book,
            b,
            pending: Vec::new(),
            heads,
            path: Vec::new(),
            p: init.p,
            closed: woc.closed_cycle,
        }
    }

    #[inline]
    fn start(&mut self, z: FVertex) -> u32 {
        let i = self.v.len() as u32;
        self.v.push(z);
        self.b.vertices += 1;
        self.d[0].add(z.l as usize, i);
        self.d[1].add(z.f as usize, i);
        i
    }

    #[inline]
    fn push(&mut self, l: u32, f: u32) {
        if l == self.p {
            return;
        }
        let i = self.d[0].id[l as usize];
        let j = self.d[1].id[f as usize];
        if i == NONE || j == NONE || self.v[i as usize].w != self.v[j as usize].w {
            return;
        }
        self.pending.push(Link { l, f });
        self.b.propose += 1;
        self.b.peak = self.b.peak.max(self.pending.len() as u64);
    }

    #[inline]
    fn expose(&mut self, i: u32) {
        let z = self.v[i as usize];
        self.b.refresh += 1;
        for s in 0..2 {
            let t = &self.init.a[s];
            let x = z.at(s);
            let j = t.index(x);
            self.b.rank += 1;
            if t.list[j + 1].x < x + z.w {
                continue;
            }
            let y = x + t.list[j].other - t.list[j].x;
            if s != 0 {
                self.push(y, x);
            } else {
                self.push(x, y);
            }
        }
    }

    #[inline]
    fn separate(&mut self, i: u32, k: u32) -> u32 {
        let mut z = self.v[i as usize];
        debug_assert!(k > 0 && k < z.w);
        self.v[i as usize].w = k;
        z.l += k;
        z.f += k;
        z.w -= k;
        self.start(z)
    }

    fn coincide(&mut self, mut i: u32) {
        let z = self.v[i as usize];
        let x = z.l;
        let y = z.f;
        let mut u = self.init.a[0].index(x) + 1;
        let mut h = self.init.a[1].index(y) + 1;
        self.b.rank += 2;
        let mut left = 0u32;
        loop {
            let l = self.init.a[0].list[u].x - x;
            let f = self.init.a[1].list[h].x - y;
            if l >= z.w || f >= z.w {
                break;
            }
            self.b.scans += 1;
            if l < f {
                u += 1;
                continue;
            }
            if f < l {
                h += 1;
                continue;
            }
            self.b.price += 1;
            self.b.paths += 1;
            self.b.common += 1;
            let next = self.separate(i, l - left);
            self.expose(i);
            i = next;
            left = l;
            u += 1;
            h += 1;
        }
        self.expose(i);
    }

    fn glue(&mut self, eager: bool) {
        while let Some(e) = self.pending.pop() {
            if self.closed {
                return;
            }
            let i = self.d[0].id[e.l as usize];
            let j = self.d[1].id[e.f as usize];
            if i == NONE || j == NONE || self.v[i as usize].w != self.v[j as usize].w {
                self.b.again += 1;
                continue;
            }
            if i == j {
                self.closed = true;
                return;
            }
            let x = self.v[i as usize];
            let y_word = self.v[j as usize].word;
            let y_w = self.v[j as usize].w;
            self.d[0].id[e.l as usize] = NONE;
            self.d[1].id[e.f as usize] = NONE;
            let new_word = self.words.pair(y_word, x.word, y_w);
            self.v[j as usize].word = new_word;
            self.v[j as usize].f = x.f;
            self.d[1].id[x.f as usize] = j;
            self.v[i as usize].w = 0;
            self.b.edges -= 1;
            self.b.vertices -= 1;
            self.b.slots -= y_w as u64;
            self.b.joined += 1;
            if eager {
                self.coincide(j);
            } else {
                self.expose(j);
            }
        }
    }

    pub fn first(&mut self) {
        let nv = self.init.v.len();
        for i in 0..nv {
            self.coincide(i as u32);
        }
        self.glue(true);
        for z in &self.v {
            if z.w > 1 {
                let mut u = self.init.a[0].index(z.l) + 1;
                self.b.rank += 1;
                while self.init.a[0].list[u].x < z.l + z.w {
                    self.heads.push(self.init.a[0].list[u].x);
                    u += 1;
                }
            }
        }
        debug_assert!(self.closed || self.heads.len() as u64 == self.b.edges - self.b.vertices);
    }

    fn trace(&mut self, mut x: u32, k: usize) -> bool {
        self.path.clear();
        for i in 1..=k {
            let j = self.d[0].prev(x as usize, &mut self.b);
            let z = self.v[j as usize];
            let t = x - z.l;
            debug_assert!(t > 0 && t < z.w);
            self.path.push(PathStep { id: j, t });
            self.b.test += 1;
            if self.init.a[1].cut(z.f + t) {
                return true;
            }
            if i < k {
                x = self.init.a[1].project(z.f + t);
                self.b.rank += 1;
            }
        }
        false
    }

    fn open(&mut self) {
        let plen = self.path.len();
        self.b.paths += 1;
        self.b.price += plen as u64;
        self.b.edges += (plen - 1) as u64;
        if plen > 1 {
            self.b.multi += 1;
        }
        for i in 0..plen {
            for j in (i + 1)..plen {
                if self.path[i].id == self.path[j].id && self.path[j].t > self.path[i].t {
                    self.path.swap(i, j);
                }
            }
        }
        let old = self.v.len();
        for idx in 0..plen {
            let step = self.path[idx];
            self.separate(step.id, step.t);
        }
        for idx in 0..plen {
            let step = self.path[idx];
            self.expose(step.id);
        }
        for j in old..self.v.len() {
            self.expose(j as u32);
        }
    }

    pub fn sweep(&mut self, k: usize) {
        loop {
            let mut next = 0usize;
            let mut did = false;
            self.b.waves += 1;
            let nheads = self.heads.len();
            for idx in 0..nheads {
                let x = self.heads[idx];
                if self.trace(x, k) {
                    self.open();
                    self.glue(false);
                    did = true;
                    if self.closed {
                        return;
                    }
                } else {
                    self.heads[next] = x;
                    next += 1;
                    self.b.retry += 1;
                }
            }
            self.heads.truncate(next);
            if !did || next == 0 {
                break;
            }
        }
        debug_assert!(self.heads.len() as u64 == self.b.edges - self.b.vertices);
    }

    pub fn root(&self) -> Option<u32> {
        if self.b.slots != 1 || self.closed {
            return None;
        }
        let i = self.d[0].id[self.p as usize];
        debug_assert!(i != NONE && self.v[i as usize].w == 1);
        Some(self.v[i as usize].word)
    }

    pub fn live_vertices_sorted(&self) -> Vec<(u32, u32, u32)> {
        let mut res: Vec<(u32, u32, u32)> = self
            .v
            .iter()
            .filter(|z| z.w > 0)
            .map(|z| (z.l, z.f, z.w))
            .collect();
        res.sort_unstable();
        res
    }

    pub fn memory_bytes(&self) -> usize {
        self.init.memory_bytes()
            + self.d[0].memory_bytes()
            + self.d[1].memory_bytes()
            + self.v.len() * std::mem::size_of::<FVertex>()
            + self.pending.len() * std::mem::size_of::<Link>()
            + self.heads.len() * 4
    }
}

/// Extract sorted `(l_start, f_start, w)` triples from a `WOC-1` core for exact structural comparison.
pub fn woc_vertices_sorted(core: &[CoreVertex]) -> Vec<(u32, u32, u32)> {
    let mut res: Vec<(u32, u32, u32)> = core.iter().map(|z| (z.l_start, z.f_start, z.w)).collect();
    res.sort_unstable();
    res
}
