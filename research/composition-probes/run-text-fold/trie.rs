//! N2: ranked endpoints of a branching forest on selected F buckets.
//! A packed action is a whole L run except for the optional break at p.
use super::forestqueue::{Arena, Queue};
const ROW: u32 = (1 << 20) - 1;
const END: u32 = 1 << 20;
const ROOT: u32 = u32::MAX;
#[derive(Clone, Copy)]
struct Step {
    key: u32,
    delta: u32,
}
impl Step {
    #[inline(always)]
    fn end(self) -> u32 {
        self.key & ROW
    }
    #[inline(always)]
    fn label(self) -> u32 {
        self.key & !ROW
    }
    #[inline(always)]
    fn byte(self) -> usize {
        (self.key >> 24) as usize
    }
    #[inline(always)]
    fn at(self, x: u32) -> u32 {
        x.wrapping_add(self.delta)
    }
}
#[derive(Clone, Copy, Default)]
struct Node {
    a: u32,
    b: u32,
    key: u32,
    depth: u32,
    left: Queue,
    right: Queue,
}
#[derive(Clone, Copy)]
struct Part {
    j: u32,
    width: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    a: u32,
    b: u32,
    x: u32,
    at: u32,
    len: u32,
}
#[derive(Default)]
pub struct Forest {
    raw: Vec<Step>,
    actions: Vec<Step>,
    dir: Vec<u64>,
    ranges: Vec<(u32, u32)>,
    tasks: Vec<Node>,
    children: Vec<Node>,
    parts: Vec<Part>,
    arena: Arena,
    head: Vec<u8>,
    text: Vec<u8>,
    bands: Vec<Band>,
    prog: Vec<u64>,
    n: u32,
    p: u32,
    m: u32,
    mass: u64,
    count: u32,
    stats: [usize; 21],
}
fn bytes<X>(v: &Vec<X>) -> usize {
    v.capacity() * std::mem::size_of::<X>()
}
impl Forest {
    pub fn costs(&self) -> [usize; 21] {
        self.stats
    }
    pub fn size(&self) -> [usize; 4] {
        let a = bytes(&self.raw) + bytes(&self.actions) + bytes(&self.dir) + bytes(&self.ranges);
        let b = a
            + bytes(&self.tasks)
            + bytes(&self.children)
            + bytes(&self.parts)
            + bytes(&self.head)
            + bytes(&self.text);
        let c = b + self.arena.bytes() + bytes(&self.bands);
        [a, b, c, c + bytes(&self.prog)]
    }
    #[inline(always)]
    fn insert(&mut self, s: u32, e: u32, t: u32, key: u32) {
        debug_assert!(s < e);
        self.actions.push(Step {
            key: key | e,
            delta: t.wrapping_sub(s),
        });
        self.dir[(s >> 5) as usize] |= 1u64 << (s & 31)
    }
    #[inline(never)]
    pub fn gather(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if p >= n || n > 900000 || r.len() > n as usize {
            return false;
        }
        self.n = n;
        self.raw.clear();
        self.raw.reserve(r.len());
        let mut freq = [0u32; 257];
        let mut x = 0;
        let mut j = 0;
        while j < r.len() {
            let v = r[j];
            j += 1;
            let c = (v >> 8) as usize;
            let mut w = (v & 255) as u32;
            while j < r.len() && (r[j] >> 8) as usize == c {
                w += (r[j] & 255) as u32;
                j += 1
            }
            if w == 0 || x + w > n {
                return false;
            }
            self.raw.push(Step {
                key: ((c as u32) << 24) | (x + w),
                delta: freq[c + 1],
            });
            freq[c + 1] += w;
            x += w;
        }
        if x != n {
            return false;
        }
        let mut score = [(0u32, 0u32, 0usize); 256];
        let mut k = 0;
        for c in 0..256 {
            let w = freq[c + 1];
            freq[c + 1] += freq[c];
            if w == 0 {
                continue;
            }
            let a = self.raw.partition_point(|z| z.end() <= freq[c]);
            let b = self.raw.partition_point(|z| z.end() < freq[c + 1]) + 1;
            score[k] = ((b - a) as u32, w, c);
            k += 1
        }
        score[..k].sort_unstable_by(|a, b| {
            (b.0 as u64 * a.1 as u64)
                .cmp(&(a.0 as u64 * b.1 as u64))
                .then_with(|| a.2.cmp(&b.2))
        });
        let mut keep = [false; 256];
        let mut rem = n / 16;
        for &(_, w, c) in &score[..k] {
            if w <= rem {
                keep[c] = true;
                rem -= w
            }
        }
        self.ranges.clear();
        let mut rank = [0u32; 256];
        let mut singleton = false;
        let mut m = 0;
        for c in 0..256 {
            let a = freq[c];
            let b = freq[c + 1];
            if a == b {
                continue;
            }
            let selected = keep[c];
            rank[c] = m;
            if a <= p && p < b {
                singleton = !selected;
                self.p = if selected { m + p - a } else { m }
            }
            let (l, h) = if selected {
                (a, b)
            } else if a <= p && p < b {
                (p, p + 1)
            } else {
                continue;
            };
            m += h - l;
            if let Some(z) = self.ranges.last_mut() {
                if z.1 == l {
                    z.1 = h;
                    continue;
                }
            }
            self.ranges.push((l, h))
        }
        self.m = m;
        self.actions.clear();
        self.actions.reserve(self.raw.len() + 2);
        self.dir.clear();
        self.dir.resize(n.div_ceil(32) as usize, 0);
        x = 0;
        for i in 0..self.raw.len() {
            let z = self.raw[i];
            let c = z.byte();
            let e = z.end();
            if keep[c] {
                self.insert(x, e, rank[c] + z.delta, z.label() | END)
            } else {
                let t = freq[c] + z.delta;
                if singleton && p >= t && p < t + e - x {
                    let mark = x + p - t;
                    if x < mark {
                        self.insert(x, mark, t, z.label())
                    }
                    self.insert(mark, mark + 1, self.p, z.label() | END);
                    if mark + 1 < e {
                        self.insert(mark + 1, e, p + 1, z.label())
                    }
                } else {
                    self.insert(x, e, t, z.label())
                }
            }
            x = e;
        }
        let mut sum = 0u64;
        for h in &mut self.dir {
            let v = h.count_ones() as u64;
            *h |= sum << 32;
            sum += v;
        }
        sum == self.actions.len() as u64
    }
    #[inline(always)]
    fn index(&self, x: u32) -> usize {
        let h = self.dir[(x >> 5) as usize];
        let rank = ((h as u32) << (31 - (x & 31))).count_ones();
        ((h >> 32) as u32 + rank - 1) as usize
    }
}
impl Forest {
    #[inline(always)]
    fn close<const ROUTE: bool>(&mut self, u: Node) {
        let at = self.text.len() as u32;
        self.text.push((u.key >> 24) as u8);
        self.text.extend(self.head.iter().rev());
        let len = self.text.len() as u32 - at;
        let w = u.b - u.a;
        self.mass += w as u64 * len as u64;
        self.count += w;
        if ROUTE {
            let mut a = u.a;
            self.arena.spans(u.left, |x, h| {
                let b = a + h - x;
                self.bands.push(Band { a, b, x, at, len });
                a = b
            });
            debug_assert_eq!(a, u.b);
        }
    }
    #[inline(never)]
    pub fn trace<const ROUTE: bool, const TEST: bool>(
        &mut self,
        r: &[u16],
        n: u32,
        p: u32,
    ) -> bool {
        if !self.gather(r, n, p) {
            return false;
        }
        self.tasks.clear();
        self.head.clear();
        self.text.clear();
        self.bands.clear();
        self.arena.clear();
        self.count = 0;
        self.mass = 0;
        let mut z = self.m;
        for &(a, b) in self.ranges.iter().rev() {
            let start = z - (b - a);
            let left = if ROUTE {
                self.arena.new_range(start, z)
            } else {
                Queue::default()
            };
            self.tasks.push(Node {
                a,
                b,
                left,
                depth: ROOT,
                ..Node::default()
            });
            z = start;
        }
        let mut last = [u32::MAX; 256];
        let (
            mut num,
            mut same,
            mut total,
            mut forks,
            mut branched,
            mut h,
            mut d,
            mut leaves,
            mut peak,
            mut depth,
        ) = (0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
        while let Some(mut u) = self.tasks.pop() {
            if u.depth == ROOT {
                self.head.clear()
            } else {
                self.head.truncate(u.depth as usize);
                if u.key & END != 0 {
                    self.close::<ROUTE>(u);
                    leaves += 1;
                    continue;
                }
                self.head.push((u.key >> 24) as u8);
            }
            loop {
                let a = u.a;
                let b = u.b;
                let mut i = self.index(a);
                let hit = self.actions[i];
                if TEST {
                    num += 1;
                    same += usize::from(a == 0 || i > 0 && self.actions[i - 1].end() == a);
                    depth = depth.max(self.head.len() + 1);
                }
                if b <= hit.end() {
                    total += 1;
                    u.a = hit.at(a);
                    u.b = hit.at(b);
                    u.key = hit.label();
                    if hit.key & END != 0 {
                        self.close::<ROUTE>(u);
                        leaves += 1;
                        break;
                    }
                    self.head.push(hit.byte() as u8);
                    continue;
                }
                forks += 1;
                branched += (b - a) as usize;
                self.parts.clear();
                self.children.clear();
                let mut x = a;
                let mut widest = 0;
                let mut big = 0;
                let mut heavy = 0;
                while x < b {
                    let f = self.actions[i];
                    let end = b.min(f.end());
                    let w = end - x;
                    let y = f.at(x);
                    let j = &mut last[f.byte()];
                    if *j == u32::MAX || self.children[*j as usize].key != f.label() {
                        *j = self.children.len() as u32;
                        self.children.push(Node {
                            a: y,
                            b: y,
                            key: f.label(),
                            depth: self.head.len() as u32,
                            ..Node::default()
                        })
                    }
                    let v = &mut self.children[*j as usize];
                    debug_assert_eq!(v.b, y);
                    v.b += w;
                    if TEST {
                        heavy = heavy.max(v.b - v.a)
                    }
                    if ROUTE {
                        if w > widest {
                            widest = w;
                            big = self.parts.len()
                        }
                        self.parts.push(Part { j: *j, width: w });
                    }
                    x = end;
                    i += 1;
                }
                if TEST {
                    total += self.parts.len();
                    h += (b - a - heavy) as usize;
                    d += (b - a - widest) as usize
                }
                if ROUTE {
                    for e in &self.parts[..big] {
                        self.arena.from_ends::<false>(
                            &mut u.left,
                            e.width,
                            &mut self.children[e.j as usize].left,
                        )
                    }
                    for e in self.parts[big + 1..].iter().rev() {
                        self.arena.from_ends::<true>(
                            &mut u.left,
                            e.width,
                            &mut self.children[e.j as usize].right,
                        )
                    }
                    self.arena
                        .append(&mut self.children[self.parts[big].j as usize].left, u.left);
                }
                for v in &mut self.children {
                    last[(v.key >> 24) as usize] = u32::MAX;
                    if ROUTE {
                        self.arena.append(&mut v.left, v.right)
                    }
                    self.tasks.push(*v)
                }
                if TEST {
                    peak = peak.max(self.tasks.len())
                }
                break;
            }
        }
        if TEST {
            let mut long = 0;
            let mut deep = 0;
            for v in &self.bands {
                if v.len > 16 {
                    long += (v.b - v.a) as usize;
                    deep += ((v.b - v.a) * v.len) as usize
                }
            }
            self.stats = [
                self.m as usize,
                self.raw.len(),
                self.ranges.len(),
                self.actions.len(),
                num,
                same,
                total,
                forks,
                branched,
                h,
                d,
                self.arena.moves as usize,
                self.arena.size() - self.ranges.len(),
                leaves,
                self.bands.len(),
                self.text.len(),
                long,
                deep,
                peak,
                depth,
                self.mass as usize,
            ]
        }
        self.mass == n as u64 && self.count == self.m
    }
    pub fn publish(&mut self) {
        self.prog.resize(self.m as usize, 0);
        for v in &self.bands {
            let mut item = ((v.at as u64) << 40) | ((v.len as u64) << 20) | (v.x as u64);
            for slot in &mut self.prog[v.a as usize..v.b as usize] {
                *slot = item;
                item += 1
            }
        }
    }
    pub fn spell_test(&self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let mut q = self.p;
        for j in 0..self.m {
            let t = self.prog[q as usize];
            let at = (t >> 40) as usize;
            let len = (t >> 20) as usize & ROW as usize;
            q = t as u32 & ROW;
            out.extend_from_slice(&self.text[at..at + len]);
            if q == self.p && j + 1 < self.m {
                return None;
            }
        }
        (q == self.p && out.len() == self.n as usize).then_some(out)
    }
    pub fn same(&self, other: &Self) {
        assert!(self.text == other.text);
        assert_eq!(self.mass, other.mass)
    }
}
