// Appended to a scratch copy of src/open/outq.rs. Probe before induction
// overwrites the strip array. Restore all fields before resuming.
#[derive(Clone, Copy, Default)]
pub(super) struct Edit {
    pub row: u32,
    pub offset: u32,
    pub a: u8,
    pub copies: u8,
}
struct Probe<'a> {
    first: &'a [u32; 256],
    end: &'a [u32; 256],
    thin: &'a [u32; 256],
    n: u32,
    array: &'a [u32],
    ord: &'a [u32],
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    chunks: Vec<u32>,
    base: [usize; 256],
}
#[derive(Clone, Copy)]
struct Span {
    l: u32,
    f: u32,
    w: u32,
    q: u32,
    k: u32,
    s: usize,
}
const LOW: u32 = (1 << 20) - 1;
impl Probe<'_> {
    fn at(&self, i: usize) -> Span {
        let [x, y, z] = [
            self.array[3 * i],
            self.array[3 * i + 1],
            self.array[3 * i + 2],
        ];
        Span {
            l: x & LOW,
            f: y & LOW,
            w: (z >> 8) & LOW,
            q: (x >> 20) | (((y >> 20) & 255) << 12),
            k: (y >> 28) << 16,
            s: (z & 255) as usize,
        }
    }
    fn image(&self, i: usize) -> Span {
        let idx = self.ord[i];
        let mut a = self.at((idx & 65535) as usize);
        a.k |= idx >> 16;
        a
    }
    fn read(&self, a: usize, k: u32) -> u32 {
        let id = self.chunks[self.base[a] + k as usize / CHUNK];
        let (v, j) = if id < self.in_out {
            (self.out, id)
        } else {
            (&self.spill.ovf[..], id - self.in_out)
        };
        let i = 2 * (j as usize * STRIDE + k as usize % CHUNK);
        let epoch = self.spill.cuts.partition_point(|z| z[a] <= k);
        u16::from_le_bytes([v[i], v[i + 1]]) as u32 | ((epoch as u32) << 16)
    }
    fn physical(&self, x: u32, compressed: bool) -> Option<Span> {
        let mut l = 0;
        let mut h = self.ord.len();
        while l < h {
            let j = (l + h) / 2;
            let a = self.at(j);
            if (if compressed { a.q } else { a.l }) <= x {
                l = j + 1
            } else {
                h = j
            }
        }
        if l == 0 {
            None
        } else {
            Some(self.at(l - 1))
        }
    }
    fn prev(&self, v: usize, x: u32, by_f: bool) -> Option<Span> {
        let start = if v == 0 { 0 } else { self.end[v - 1] as usize };
        let mut l = start;
        let mut h = self.end[v] as usize;
        while l < h {
            let j = (l + h) / 2;
            let a = self.image(j);
            if (if by_f { a.f } else { a.l }) <= x {
                l = j + 1
            } else {
                h = j
            }
        }
        if l == start {
            None
        } else {
            Some(self.image(l - 1))
        }
    }
    fn rank(&self, a: usize, x: u32) -> u32 {
        if x == 0 {
            return 0;
        }
        let q = match self.physical(x, false) {
            None => x,
            Some(s) => {
                if s.s == a && x <= s.l + s.w {
                    return s.f + x - s.l - self.first[a];
                }
                s.q + x.saturating_sub(s.l + s.w)
            }
        };
        let count = self
            .prev(a, x, false)
            .map_or(0, |s| s.f + s.w - self.first[a] - s.k);
        let (mut i, mut h) = (0, self.thin[a]);
        while i < h {
            let j = (i + h) / 2;
            if self.read(a, j) < q {
                i = j + 1
            } else {
                h = j
            }
        }
        count + i
    }
    fn psi(&self, v: usize, x: u32) -> u32 {
        let k = match self.prev(v, x, true) {
            None => x - self.first[v],
            Some(a) => {
                if x < a.f + a.w {
                    return a.l + x - a.f;
                }
                a.k + x - a.f - a.w
            }
        };
        let q = self.read(v, k);
        self.physical(q, true).map_or(q, |z| z.l + z.w + q - z.q)
    }
    fn find(&self, p: u32) -> Option<Vec<Edit>> {
        let mut starts = [(0, 0); 256];
        let mut hits = 0;
        for (a, o) in starts.iter_mut().enumerate() {
            let b = self.first[a];
            let mut l = b;
            let mut h = self.first.get(a + 1).copied().unwrap_or(self.n);
            for _ in 0..3 {
                if l == h {
                    break;
                }
                l = b + self.rank(a, l);
                h = b + self.rank(a, h);
            }
            *o = (l, h);
            hits += h - l;
        }
        if hits > 2048 {
            return None;
        }
        let mut patches = Vec::with_capacity(hits as usize);
        let mut fuel = 8192;
        for (a, &(l, h)) in starts.iter().enumerate() {
            for s in l..h {
                let mut x = s;
                for _ in 0..4 {
                    x = self.psi(a, x);
                    if x == p {
                        return None;
                    }
                }
                let v = self.first.partition_point(|&u| u <= x) - 1;
                if v == a || (starts[v].0 <= x && x < starts[v].1) {
                    return None;
                }
                let mut offset = 0;
                // Each backward step is on a long wire. The last query yields
                // the retained source rank and the distance within its phrase.
                let row = loop {
                    if fuel == 0 {
                        return None;
                    }
                    fuel -= 1;
                    let Some(z) = self.physical(x, false) else {
                        break x;
                    };
                    if x >= z.l + z.w {
                        break z.q + x - z.l - z.w;
                    }
                    x = z.f + x - z.l;
                    offset += 1;
                };
                patches.push(Edit {
                    row,
                    offset,
                    a: a as u8,
                    copies: v as u8,
                });
            }
        }
        Some(patches)
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn projection(
    out: &[u8],
    spill: &Spill,
    heads: &Heads,
    n: u32,
    p: u32,
    first: &[u32; 256],
    end: &[u32; 256],
    thin: &[u32; 256],
    edges: &mut [u32],
    ns: usize,
) -> Option<Vec<Edit>> {
    if ns > 65536 {
        return None;
    }
    let mut chunks = Vec::with_capacity(spill.next.len());
    let mut base = [0; 256];
    for a in 0..256 {
        base[a] = chunks.len();
        let mut id = heads.heads[a];
        for _ in 0..(thin[a] as usize).div_ceil(CHUNK) {
            if id == NONE {
                return None;
            }
            chunks.push(id);
            id = spill.next[id as usize];
        }
    }
    let (v, order) = edges[..4 * ns].split_at_mut(3 * ns);
    let mut gone = 0;
    for s in v.chunks_exact_mut(3) {
        let q = s[0] - gone;
        gone += s[2] >> 8;
        s[0] |= q << 20;
        s[1] |= (q >> 12) << 20;
    }
    let mut drop = [0; 256];
    for item in order.iter_mut() {
        let i = *item as usize;
        let a = (v[3 * i + 2] & 255) as usize;
        let k = (v[3 * i + 1] & LOW) - first[a] - drop[a];
        drop[a] += v[3 * i + 2] >> 8;
        v[3 * i + 1] |= (k >> 16) << 28;
        *item |= k << 16;
    }
    let answer = Probe {
        first,
        end,
        thin,
        n,
        array: v,
        ord: order,
        out,
        spill,
        in_out: heads.in_out,
        chunks,
        base,
    }
    .find(p);
    for s in v.chunks_exact_mut(3) {
        s[0] &= LOW;
        s[1] &= LOW;
    }
    for i in order {
        *i &= 65535
    }
    answer
}
