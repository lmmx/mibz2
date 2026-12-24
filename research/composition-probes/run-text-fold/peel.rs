//! N1. Calculate actual fragment transfers and the entire spelling.
//! No LF or row-owner array. Only the finished arc list is expanded for
//! offline comparison, after all ranges and text have been discovered.
use super::forestqueue::{Arena, Queue};
#[derive(Default, Clone, Copy)]
struct Action {
    s: u32,
    e: u32,
    t: u32,
    c: u8,
    terminal: bool,
}
#[derive(Clone, Copy, Default)]
struct Node {
    a: u32,
    b: u32,
    c: u8,
    level: usize,
    front: Queue,
    back: Queue,
    terminal: bool,
}
#[derive(Clone, Copy, Default)]
struct Part {
    width: u32,
    j: usize,
}
#[derive(Default, Clone, Copy)]
struct Band {
    a: u32,
    b: u32,
    x: u32,
    at: u32,
    len: u32,
}
#[derive(Default)]
pub struct Peel {
    runs: Vec<Action>,
    cuts: Vec<(u32, u32)>,
    windows: Vec<u32>,
    pieces: Vec<Action>,
    dir: Vec<u32>,
    stack: Vec<Node>,
    parts: Vec<Part>,
    kids: Vec<Node>,
    q: Arena,
    letters: Vec<u8>,
    text: Vec<u8>,
    bands: Vec<Band>,
    n: u32,
    p: u32,
    m: u32,
}
pub const NAMES: [&str; 12] = [
    "comma", "mode", "w4", "w8", "w16", "d64", "d128", "d224", "q2", "q4", "q8", "frac",
];
pub const KEYS:&str="m,r,roots,actions,I,same,P,branches,branched,H,D,moves,split,Z,ranges,tape,long,deep,peak,depth,mass";

impl Peel {
    fn add(&mut self, a: u32, b: u32) {
        if b > a {
            self.cuts.push((a, b))
        }
    }
    fn choose(&mut self, mode: usize, r: &[u16], n: u32, p: u32) {
        self.n = n;
        self.p = p;
        assert!(p < n && n <= 900000);
        let mut s = 0;
        let mut counts = [0; 257];
        self.runs.clear();
        let mut i = 0;
        while i < r.len() {
            let c = (r[i] >> 8) as u8;
            let a = s;
            while i < r.len() && r[i] >> 8 == c as u16 {
                s += (r[i] & 255) as u32;
                i += 1;
            }
            self.runs.push(Action {
                s: a,
                e: s,
                t: counts[c as usize + 1],
                c,
                terminal: false,
            });
            counts[c as usize + 1] += s - a;
        }
        assert_eq!(s, n);
        let best = (0..256).max_by_key(|&c| counts[c + 1]).unwrap();
        for c in 0..256 {
            counts[c + 1] += counts[c]
        }
        for z in &mut self.runs {
            z.t += counts[z.c as usize]
        }
        self.cuts.clear();
        match mode {
            0 | 1 => {
                let c = if mode == 0 { b',' as usize } else { best };
                self.add(counts[c], counts[c + 1])
            }
            2..=4 => {
                for z in &self.runs {
                    if z.e - z.s < 1 << mode {
                        self.cuts.push((z.s, z.e))
                    }
                }
            }
            5..=10 => {
                self.windows.clear();
                self.windows.resize(n.div_ceil(256) as usize, 1);
                for z in &self.runs {
                    if z.s % 256 != 0 {
                        self.windows[(z.s >> 8) as usize] += 1
                    }
                }
                for (j, &q) in self.windows.iter().enumerate() {
                    let x = (j * 256) as u32;
                    let w = if mode < 8 {
                        if q >= [64, 128, 224][mode - 5] {
                            256
                        } else {
                            0
                        }
                    } else {
                        q >> (mode - 7)
                    };
                    if w != 0 {
                        self.cuts.push((x, (x + w).min(n)))
                    }
                }
            }
            11 => {
                let mut score = Vec::new();
                for c in 0..256 {
                    let (x, y) = (counts[c], counts[c + 1]);
                    if x == y {
                        continue;
                    }
                    let start = self.runs.partition_point(|a| a.e <= x);
                    let end = self.runs.partition_point(|a| a.s < y);
                    score.push((x, y - x, (end - start) as u64))
                }
                score.sort_by(|a, b| (b.2 * a.1 as u64).cmp(&(a.2 * b.1 as u64)));
                let mut rem = n / 16;
                for (x, w, _) in score {
                    if w <= rem {
                        self.add(x, x + w);
                        rem -= w
                    }
                }
            }
            _ => unreachable!(),
        }
        self.add(p, p + 1);
        self.cuts.sort_unstable();
        let mut k = 0;
        for i in 0..self.cuts.len() {
            let (a, b) = self.cuts[i];
            if k != 0 && self.cuts[k - 1].1 >= a {
                self.cuts[k - 1].1 = self.cuts[k - 1].1.max(b)
            } else {
                self.cuts[k] = (a, b);
                k += 1
            }
        }
        self.cuts.truncate(k);
    }
    fn organise(&mut self) {
        self.q.clear();
        self.stack.clear();
        self.m = 0;
        for &(a, b) in self.cuts.iter().rev() {
            self.stack.push(Node {
                a,
                b,
                level: usize::MAX,
                front: self.q.new_range(a, b),
                ..Node::default()
            });
            self.m += b - a
        }
        self.pieces.clear();
        let mut finger = [0usize; 256];
        for a in &self.runs {
            let mut t = a.t;
            let mut s = a.s;
            let i = &mut finger[a.c as usize];
            if *i == 0 && t != 0 {
                *i = self.cuts.partition_point(|b| b.1 <= t)
            }
            while s < a.e {
                while *i < self.cuts.len() && self.cuts[*i].1 <= t {
                    *i += 1
                }
                let (terminal, end) = match self.cuts.get(*i) {
                    Some(&(x, y)) if x <= t => (true, y),
                    Some(&(x, _)) => (false, x),
                    None => (false, self.n),
                };
                let w = (a.e - s).min(end - t);
                assert!(w > 0);
                self.pieces.push(Action {
                    s,
                    e: s + w,
                    t,
                    c: a.c,
                    terminal,
                });
                t += w;
                s += w;
            }
        }
        self.dir.clear();
        for (j, a) in self.pieces.iter().enumerate() {
            self.dir.resize(a.e.div_ceil(8) as usize, j as u32);
        }
    }
    fn close(&mut self, u: Node) {
        let at = self.text.len() as u32;
        self.text.push(u.c);
        self.text.extend(self.letters.iter().rev());
        let len = self.text.len() as u32 - at;
        let mut a = u.a;
        self.q.spans(u.front, |x, y| {
            self.bands.push(Band {
                a,
                b: a + y - x,
                x,
                at,
                len,
            });
            a += y - x
        });
        assert_eq!(a, u.b)
    }
    pub fn build(&mut self, mode: usize, r: &[u16], n: u32, p: u32) -> [usize; 21] {
        self.choose(mode, r, n, p);
        self.organise();
        self.bands.clear();
        self.text.clear();
        self.letters.clear();
        let mut last = [usize::MAX; 256];
        let (
            mut num,
            mut same,
            mut total,
            mut forks,
            mut branched,
            mut h,
            mut d,
            mut z,
            mut peak,
            mut depth,
            mut mass,
        ) = (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
        while let Some(mut u) = self.stack.pop() {
            self.letters
                .truncate(if u.level == usize::MAX { 0 } else { u.level });
            if u.terminal {
                self.close(u);
                z += 1;
                continue;
            }
            if u.level != usize::MAX {
                self.letters.push(u.c)
            }
            loop {
                let a = u.a;
                let b = u.b;
                num += 1;
                mass += (b - a) as usize;
                let mut i = self.dir[(a >> 3) as usize] as usize;
                while self.pieces[i].e <= a {
                    i += 1
                }
                let hit = self.pieces[i];
                same += usize::from(hit.s == a);
                let y = hit.t + a - hit.s;
                if hit.e >= b {
                    total += 1;
                    u.a = y;
                    u.b = y + b - a;
                    u.c = hit.c;
                    depth = depth.max(self.letters.len() + 1);
                    if hit.terminal {
                        self.close(u);
                        z += 1;
                        break;
                    }
                    self.letters.push(hit.c);
                    continue;
                }
                forks += 1;
                branched += (b - a) as usize;
                self.parts.clear();
                self.kids.clear();
                let mut x = a;
                let mut widest = 0;
                let mut big = 0;
                let mut heavy = 0;
                while x < b {
                    let f = self.pieces[i];
                    let k = (b.min(f.e)) - x;
                    let y = f.t + x - f.s;
                    let c = f.c as usize;
                    let j = &mut last[c];
                    if *j == usize::MAX || self.kids[*j].terminal != f.terminal {
                        *j = self.kids.len();
                        self.kids.push(Node {
                            a: y,
                            b: y,
                            c: f.c,
                            level: self.letters.len(),
                            terminal: f.terminal,
                            ..Node::default()
                        })
                    }
                    let v = &mut self.kids[*j];
                    assert_eq!(v.b, y);
                    v.b += k;
                    heavy = heavy.max(v.b - v.a);
                    if k > widest {
                        big = self.parts.len();
                        widest = k
                    }
                    self.parts.push(Part { width: k, j: *j });
                    x += k;
                    i += 1;
                }
                total += self.parts.len();
                assert!(self.kids.len() > 1);
                h += (b - a - heavy) as usize;
                d += (b - a - widest) as usize;
                for e in &self.parts[..big] {
                    self.q
                        .from_ends::<false>(&mut u.front, e.width, &mut self.kids[e.j].front)
                }
                for e in self.parts[big + 1..].iter().rev() {
                    self.q
                        .from_ends::<true>(&mut u.front, e.width, &mut self.kids[e.j].back)
                }
                let j = self.parts[big].j;
                self.q.append(&mut self.kids[j].front, u.front);
                depth = depth.max(self.letters.len() + 1);
                for v in &mut self.kids {
                    last[v.c as usize] = usize::MAX;
                    self.q.append(&mut v.front, v.back);
                    self.stack.push(*v)
                }
                peak = peak.max(self.stack.len());
                break;
            }
        }
        let (mut long, mut deep, mut area, mut count) = (0, 0, 0, 0);
        for v in &self.bands {
            let k = (v.b - v.a) as usize;
            count += k;
            area += k * v.len as usize;
            if v.len > 16 {
                long += k;
                deep += k * v.len as usize
            }
        }
        let m = self.m as usize;
        let roots = self.cuts.len();
        assert_eq!((area, count), (mass, m));
        assert!(area <= n as usize);
        if mass == n as usize {
            assert_eq!(total, num + self.pieces.len() - same)
        }
        assert_eq!(self.q.size(), self.bands.len());
        assert!(z <= roots + total - num);
        [
            m,
            self.runs.len(),
            roots,
            self.pieces.len(),
            num,
            same,
            total,
            forks,
            branched,
            h,
            d,
            self.q.moves as usize,
            self.q.size() - roots,
            z,
            self.bands.len(),
            self.text.len(),
            long,
            deep,
            peak,
            depth,
            mass,
        ]
    }
}
impl Peel {
    // Offline checker. Direct indexing by raw rank in this oracle is not
    // the purchased m-slot ranked programme of a prospective decoder.
    pub fn check(&self, got: &mut Vec<u8>) -> bool {
        let mut map = vec![u32::MAX; self.n as usize];
        for (i, b) in self.bands.iter().enumerate() {
            for x in &mut map[b.a as usize..b.b as usize] {
                assert_eq!(*x, u32::MAX);
                *x = i as u32;
            }
        }
        got.clear();
        let mut q = self.p;
        let mut len = 0;
        for _ in 0..self.m {
            let l = map[q as usize];
            assert_ne!(l, u32::MAX);
            let b = self.bands[l as usize];
            got.extend_from_slice(&self.text[b.at as usize..(b.at + b.len) as usize]);
            q = b.x + q - b.a;
            len += 1;
            if q == self.p {
                break;
            }
        }
        assert_eq!(q, self.p);
        let full = len == self.m && got.len() == self.n as usize;
        while got.len() < self.n as usize {
            got.extend_from_within(..got.len().min(self.n as usize - got.len()))
        }
        full
    }
}
