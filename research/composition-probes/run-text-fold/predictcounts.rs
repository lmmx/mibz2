#![forbid(unsafe_code)]
//! O1 counts. 'where_' and 'after' belong solely to the audit, not to a
//! candidate constructor or consumer. Their row walk is deliberately visible.
include!("input.rs");
const NONE: u32 = u32::MAX;
#[derive(Clone, Copy)]
struct Run {
    c: usize,
    e: u32,
    delta: u32,
}
struct Source {
    runs: Vec<Run>,
    where_: Vec<u32>,
    after: Vec<u32>,
    n: u32,
    p: u32,
}
impl Source {
    fn new(r: &[u16], n: u32, p: u32, refbytes: &[u8]) -> Self {
        let mut runs = Vec::new();
        let mut freq = [0u32; 257];
        let mut s = 0;
        let mut i = 0;
        while i < r.len() {
            let c = (r[i] >> 8) as usize;
            let a = s;
            while i < r.len() && (r[i] >> 8) as usize == c {
                s += (r[i] & 255) as u32;
                i += 1
            }
            runs.push(Run {
                e: s,
                c,
                delta: freq[c + 1].wrapping_sub(a),
            });
            freq[c + 1] += s - a;
        }
        assert_eq!(n, s);
        for c in 0..256 {
            freq[c + 1] += freq[c]
        }
        let mut links = Vec::with_capacity(n as usize);
        for g in &mut runs {
            g.delta = g.delta.wrapping_add(freq[g.c]);
            for x in links.len() as u32..g.e {
                links.push(((g.c as u32) << 24) | x.wrapping_add(g.delta))
            }
        }
        let mut where_ = vec![NONE; n as usize];
        let mut after = Vec::with_capacity(n as usize);
        let mut x = p;
        for pos in 0..n {
            let step = links[x as usize];
            assert_eq!((step >> 24) as u8, refbytes[(n - 1 - pos) as usize]);
            assert_eq!(std::mem::replace(&mut where_[x as usize], pos), NONE);
            x = step & 0xffffff;
            after.push(x);
        }
        assert_eq!(x, p);
        Self {
            runs,
            where_,
            after,
            n,
            p,
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Pred {
    to: u32,
    mass: u32,
    c: usize,
}
#[derive(Default)]
struct Lab {
    cuts: Vec<u32>,
    extra: Vec<u64>,
    owner: Vec<u32>,
    a: Vec<Pred>,
    seen: Vec<u8>,
    path: Vec<u32>,
    hits: Vec<u64>,
    maxlen: Vec<u32>,
    contacts: usize,
    groups: usize,
}
const KEYS:&str="states,contacts,groups,precontacts,pregroups,prestates,active,cycles,cut0,cut,lost,m,goodruns,gaps,errruns,book,positive,origins,long,deep,maxlen";
impl Lab {
    fn first(&mut self, n: u32) {
        self.cuts.clear();
        self.cuts.extend([0, n]);
        self.owner.resize(n as usize, 0);
        self.extra.resize((n + 1).div_ceil(64) as usize, 0);
        self.hits.resize(n.div_ceil(64) as usize, 0);
    }
    fn index(&mut self, src: &Source, b: u32, sample: bool) -> bool {
        let mut hist = [0u32; 256];
        let mut start = [0u32; 256];
        let mut keys = [0usize; 256];
        for (j, w) in self.cuts.windows(2).enumerate() {
            self.owner[w[0] as usize..w[1] as usize].fill(j as u32)
        }
        self.contacts = 0;
        self.groups = 0;
        self.a.clear();
        self.extra.fill(0);
        let mut i = 0;
        for edge in self.cuts.windows(2) {
            let mut x = edge[0];
            let end = edge[1];
            self.extra[(x >> 6) as usize] |= 1 << (x & 63);
            let mut len = 0;
            let mut mark = NONE;
            while x < end {
                let g = src.runs[i];
                let e = g.e.min(end);
                if hist[g.c] == 0 {
                    keys[len] = g.c;
                    len += 1;
                    start[g.c] = x.wrapping_add(g.delta)
                }
                if x <= src.p && src.p < e {
                    mark = g.c as u32
                }
                hist[g.c] += e - x;
                self.contacts += 1;
                x = e;
                if x == g.e {
                    i += 1
                }
            }
            let mut best = keys[0];
            let mut mass = 0;
            self.groups += len;
            for &c in &keys[..len] {
                let m = hist[c];
                hist[c] = 0;
                let t = start[c];
                let j = self.owner[t as usize] as usize;
                // The image of every nonempty letter in this context
                // must be contained in *one* current destination cell.
                assert!(t + m <= self.cuts[j + 1]);
                if self.cuts[j + 1] - self.cuts[j] > b {
                    self.extra[(t >> 6) as usize] |= 1 << (t & 63)
                }
                if sample && (m > mass || (m == mass && c < best)) {
                    mass = m;
                    best = c
                }
            }
            if sample {
                mass -= u32::from(mark == best as u32);
                self.a.push(Pred {
                    c: best,
                    mass,
                    to: if mass == 0 {
                        NONE
                    } else {
                        self.owner[start[best] as usize]
                    },
                })
            }
        }
        let next = self
            .extra
            .iter()
            .map(|x| x.count_ones() as usize)
            .sum::<usize>();
        next == self.cuts.len() - 1
    }
    fn advance(&mut self, n: u32) {
        self.cuts.clear();
        for (i, &v) in self.extra.iter().enumerate() {
            let mut w = v;
            while w != 0 {
                self.cuts.push(64 * i as u32 + w.trailing_zeros());
                w &= w - 1;
            }
        }
        self.cuts.push(n)
    }
    fn cut_cycles(&mut self) -> [usize; 4] {
        self.seen.clear();
        self.seen.resize(self.a.len(), 0);
        let (mut cycles, mut removed, mut cyclic) = (0, 0, 0);
        for i in 0..self.a.len() {
            if self.seen[i] != 0 {
                continue;
            }
            self.path.clear();
            let mut x = i as u32;
            while x != NONE && self.seen[x as usize] == 0 {
                self.seen[x as usize] = 1;
                self.path.push(x);
                x = self.a[x as usize].to
            }
            if x != NONE && self.seen[x as usize] == 1 {
                cycles += 1;
                let mut choice = x;
                let mut y = x;
                loop {
                    let f = self.a[y as usize];
                    if (f.mass, y) < (self.a[choice as usize].mass, choice) {
                        choice = y
                    }
                    cyclic += f.mass as usize;
                    y = f.to;
                    if y == x {
                        break;
                    }
                }
                let z = &mut self.a[choice as usize];
                removed += z.mass as usize;
                z.mass = 0;
                z.to = NONE;
            }
            for &v in &self.path {
                self.seen[v as usize] = 2
            }
        }
        let before = self.a.iter().map(|p| p.mass as usize).sum::<usize>() + removed;
        [cycles, cyclic, removed, before]
    }
    fn tally(&mut self, s: &Source, pre: [usize; 3]) -> [usize; 21] {
        let [cycles, cyclic, removed, before] = self.cut_cycles();
        let mut active = 0;
        let (mut good, mut gaps, mut err, mut prev_c, mut m) = (0, 0, 0, usize::MAX, 0);
        let mut i = 0;
        self.hits.fill(0);
        for (j, w) in self.cuts.windows(2).enumerate() {
            let mut x = w[0];
            let r = w[1];
            let f = self.a[j];
            active += usize::from(f.mass != 0);
            let mut prior = 0;
            let mut live = 0;
            while x < r {
                let g = s.runs[i];
                let stop = r.min(g.e);
                let accepted = f.mass != 0 && f.c == g.c;
                let end = if accepted && x < s.p && s.p < stop {
                    s.p
                } else if accepted && x == s.p {
                    x + 1
                } else {
                    stop
                };
                if accepted && x != s.p {
                    live += end - x;
                    good += usize::from(prior != 1);
                    prior = 1;
                    prev_c = usize::MAX
                } else {
                    gaps += usize::from(prior != 2);
                    prior = 2;
                    err += usize::from(g.c != prev_c);
                    prev_c = g.c;
                    m += (end - x) as usize;
                    for &p in &s.where_[x as usize..end as usize] {
                        self.hits[(p >> 6) as usize] |= 1u64 << (p & 63);
                    }
                }
                x = end;
                if x == g.e {
                    i += 1
                }
            }
            assert_eq!(live, f.mass)
        }
        assert_eq!(m, s.n as usize - before + removed);
        let mut prev = 0u32;
        self.maxlen.clear();
        self.maxlen.resize(self.a.len(), 0);
        let (mut long, mut deep, mut positive, mut count) = (0, 0, 0, 0);
        let mut term = |t: u32| {
            let len = t - prev;
            if len > 16 {
                long += 1;
                deep += len as usize
            }
            if len > 1 {
                positive += 1;
                let j = self.owner[s.after[prev as usize] as usize] as usize;
                self.maxlen[j] = self.maxlen[j].max(len - 1);
            }
            prev = t;
            count += 1
        };
        assert_ne!(self.hits[0] & 1, 0);
        self.hits[0] ^= 1;
        for (j, &v) in self.hits.iter().enumerate() {
            let mut w = v;
            while w != 0 {
                term((j * 64) as u32 + w.trailing_zeros());
                w &= w - 1;
            }
        }
        term(s.n);
        assert_eq!(count, m);
        let book = self.maxlen.iter().sum::<u32>() as usize;
        let high = *self.maxlen.iter().max().unwrap() as usize;
        let origins = self.maxlen.iter().filter(|&&x| x != 0).count();
        assert!(book + m <= s.n as usize);
        [
            self.a.len(),
            self.contacts,
            self.groups,
            pre[0],
            pre[1],
            pre[2],
            active,
            cycles,
            s.n as usize - before,
            removed,
            cyclic,
            m,
            good,
            gaps,
            err,
            book,
            positive,
            origins,
            long,
            deep,
            high,
        ]
    }
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let mut open = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    let mut lab = Lab::default();
    let blocks = load("external", &args[1], &args[2], k);
    println!("id,n,r,freq,k,{}", KEYS);
    for z in &blocks {
        buf.clear();
        assert!(open.invert_runs(&z.r, z.n, z.p, &mut buf, k));
        out.clear();
        rle::unrle(&buf, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), z.crc);
        let src = Source::new(z.r.records(), z.n as u32, z.p, &buf);
        for b in [0, 8, 32, 128, 512, 2048] {
            lab.first(src.n);
            let mut pre = [0; 3];
            let mut fixed = false;
            let mut prior = None;
            for d in 0..=32 {
                let want = matches!(d, 1..=6 | 8 | 12 | 16 | 32);
                let mut stationary = fixed;
                if !fixed {
                    stationary = lab.index(&src, b, want);
                    if want {
                        prior = Some(lab.tally(&src, pre))
                    }
                    if stationary && !want {
                        lab.index(&src, b, true);
                        prior = Some(lab.tally(&src, pre))
                    }
                }
                if want {
                    let v = prior.as_ref().unwrap();
                    println!(
                        "{},{},{},{b},{d},{}",
                        z.id,
                        z.n,
                        src.runs.len(),
                        v.map(|x| x.to_string()).join(",")
                    )
                }
                if !stationary {
                    pre[0] += lab.contacts;
                    pre[1] += lab.groups;
                    pre[2] += lab.cuts.len() - 1;
                    lab.advance(src.n)
                }
                fixed = stationary
            }
        }
    }
}

// Independent offline validation only. No shared state with the constructor.
#[cfg(tree)]
pub fn verify_cuts(
    r: &[u16],
    n: u32,
    p: u32,
    encoded: &[u8],
    b: u32,
    k: u32,
    expected: &[u32],
) -> [usize; 21] {
    let src = Source::new(r, n, p, encoded);
    let mut lab = Lab::default();
    lab.first(n);
    let mut pre = [0usize; 3];
    for d in 0..=k {
        let fixed = lab.index(&src, b, true);
        if d == k || fixed {
            break;
        }
        pre[0] += lab.contacts;
        pre[1] += lab.groups;
        pre[2] += lab.cuts.len() - 1;
        lab.advance(n);
    }
    assert!(lab.cuts == expected);
    lab.tally(&src, pre)
}

#[cfg(lifting)]
pub mod interrupted {
    use super::*;
    pub struct Audit {
        s: Source,
        lab: Lab,
    }
    impl Audit {
        pub fn new(r: &[u16], n: u32, p: u32, text: &[u8]) -> Self {
            Self {
                s: Source::new(r, n, p, text),
                lab: Lab::default(),
            }
        }
        pub fn evaluate(&mut self, cuts: &[u32], colours: &[u8], matched: u32) -> [usize; 21] {
            let lab = &mut self.lab;
            let s = &self.s;
            lab.first(s.n);
            assert_eq!(cuts[0], 0);
            assert_eq!(cuts[cuts.len() - 1], s.n);
            assert_eq!(colours.len() + 1, cuts.len());
            lab.cuts.clear();
            lab.cuts.extend_from_slice(cuts);
            lab.a.clear();
            lab.contacts = 0;
            lab.groups = 0;
            for (j, pair) in cuts.windows(2).enumerate() {
                assert!(pair[0] < pair[1]);
                lab.owner[pair[0] as usize..pair[1] as usize].fill(j as u32);
            }
            let mut run = 0;
            let mut selected = 0;
            let mut seen = [usize::MAX; 256];
            for (i, g) in cuts.windows(2).enumerate() {
                let mut x = g[0];
                let c = colours[i] as usize;
                let mut lo = NONE;
                let mut hi = 0;
                let mut mark = false;
                while x < g[1] {
                    let a = s.runs[run];
                    let y = g[1].min(a.e);
                    lab.contacts += 1;
                    if seen[a.c] != i {
                        seen[a.c] = i;
                        lab.groups += 1
                    }
                    if a.c == c {
                        let t = x.wrapping_add(a.delta);
                        if lo == NONE {
                            lo = t;
                            hi = t
                        }
                        assert_eq!(hi, t);
                        hi += y - x;
                        selected += y - x;
                        mark |= x <= s.p && s.p < y;
                    }
                    x = y;
                    run += usize::from(x == a.e);
                }
                assert!(hi > lo);
                let j = lab.owner[lo as usize];
                assert_eq!(j, lab.owner[hi as usize - 1]);
                let mass = hi - lo - u32::from(mark);
                lab.a.push(Pred {
                    c,
                    mass,
                    to: if mass == 0 { NONE } else { j },
                })
            }
            assert_eq!(selected, matched);
            lab.tally(s, [0; 3])
        }
    }
}
