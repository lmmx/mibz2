//! P1. Dynamic programming on maximal L runs, followed by simultaneous
//! lifting of all allowable locations of an unresolved separator.
//!
//! Copied unchanged from #4020 (run-text-fold, 6e942815, lift.rs) except for `build_min`, which runs
//! only the minimum sweep (the left and right sweeps there are diagnostics).
const NIL: u32 = u32::MAX;
#[derive(Default, Clone, Copy)]
struct Piece {
    s: u32,
    t: u32,
    w: u32,
    c: u8,
}
#[derive(Default, Clone, Copy)]
struct Core {
    s: u32,
    e: u32,
    t: u32,
    u: u32,
    i: usize,
    j: usize,
    c: u8,
}
#[derive(Default)]
pub struct Lift {
    runs: Vec<Piece>,
    prev: Vec<u32>,
    take: Vec<u32>,
    parts: Vec<Piece>,
    cores: Vec<Core>,
    byf: Vec<usize>,
    path: Vec<(usize, u32, u32)>,
    cuts: Vec<u32>,
    labels: Vec<u8>,
    score: u32,
    pub matched: u32,
    pub n: u32,
    pub count: [usize; 13],
    /// nanoseconds in choose, the minimum sweep, and sorting and labelling (this probe only)
    pub ns: [u64; 3],
}
pub const KEYS: &str =
    "r,score,success,selected,cores,forced,gapped,loose,volume,maxwidth,depth,left,right";
impl Lift {
    pub fn boundaries(&self) -> (&[u32], &[u8]) {
        (&self.cuts, &self.labels)
    }
    fn choose(&mut self, r: &[u16], n: u32, cost: u32) {
        let mut p = [0; 257];
        self.runs.clear();
        self.prev.clear();
        self.take.clear();
        let mut value = [(0u32, NIL); 256];
        let mut best = (0u32, NIL);
        let mut x = 0;
        let mut i = 0;
        while i < r.len() {
            let c = (r[i] >> 8) as usize;
            let s = x;
            while i < r.len() && (r[i] >> 8) as usize == c {
                x += (r[i] & 255) as u32;
                i += 1
            }
            let w = x - s;
            assert!(w > 0);
            let mut state = value[c];
            if state.0 + cost < best.0 {
                state = (best.0 - cost, best.1)
            }
            self.prev.push(state.1);
            value[c] = (state.0 + w, self.runs.len() as u32);
            if value[c].0 > best.0 {
                best = value[c]
            }
            self.runs.push(Piece {
                s,
                t: p[c + 1],
                w,
                c: c as u8,
            });
            p[c + 1] += w;
        }
        assert_eq!(x, n);
        self.n = n;
        self.score = best.0;
        for c in 0..256 {
            p[c + 1] += p[c]
        }
        let mut j = best.1;
        while j != NIL {
            self.take.push(j);
            j = self.prev[j as usize]
        }
        self.parts.clear();
        self.cores.clear();
        self.matched = 0;
        for &idx in self.take.iter().rev() {
            let mut a = self.runs[idx as usize];
            a.t += p[a.c as usize];
            let i = self.parts.len();
            self.parts.push(a);
            if self.cores.last().is_none_or(|q| q.c != a.c) {
                self.cores.push(Core {
                    s: a.s,
                    e: a.s,
                    t: a.t,
                    u: a.t,
                    i,
                    j: i,
                    c: a.c,
                });
            }
            let q = self.cores.last_mut().unwrap();
            assert_eq!(q.u, a.t);
            q.u += a.w;
            q.e = a.s + a.w;
            q.j += 1;
            self.matched += a.w;
        }
        assert_eq!(
            self.score + cost * (self.cores.len() as u32 - 1),
            self.matched
        );
        self.byf.clear();
        self.byf.extend(0..self.cores.len());
        self.byf.sort_unstable_by_key(|&i| self.cores[i].t);
    }
    fn sweep<const MODE: u8>(&mut self) -> usize {
        let mut choices = 0;
        let mut bent = 0;
        let mut slack = 0;
        let mut volume = 0;
        let mut widest = 0;
        let mut peak = 0;
        for k in 1..self.cores.len() {
            let mut a = self.cores[k - 1].e;
            let mut b = self.cores[k].s;
            self.path.clear();
            let mut y = loop {
                if MODE == 1 {
                    b = a
                }
                if MODE == 2 {
                    a = b
                }
                assert!(a <= b);
                choices += 1;
                volume += (b + 1 - a) as usize;
                widest = widest.max(b + 1 - a);
                let i = self.byf.partition_point(|&j| self.cores[j].t < a);
                if i == 0 {
                    break a;
                }
                let cid = self.byf[i - 1];
                let g = self.cores[cid];
                if a >= g.u {
                    break a;
                }
                if b >= g.u {
                    break g.u;
                }
                let list = &self.parts[g.i..g.j];
                let u = list.partition_point(|v| v.t < a) - 1;
                let l = list[u];
                let dx = l.s.wrapping_sub(l.t);
                if b < l.t + l.w {
                    self.path.push((usize::MAX, dx, dx));
                    a = a.wrapping_add(dx);
                    b = b.wrapping_add(dx)
                } else {
                    let v = list.partition_point(|v| v.t <= b) - 1;
                    let r = list[v];
                    let dy = r.s.wrapping_sub(r.t);
                    assert!(dy.wrapping_sub(dx) > 0);
                    bent += 1;
                    slack += dy.wrapping_sub(dx) as usize;
                    self.path.push((cid, a, b));
                    a = a.wrapping_add(dx);
                    b = b.wrapping_add(dy)
                }
            };
            peak = peak.max(self.path.len());
            if MODE == 0 {
                self.cuts.push(y);
                for &(cid, l, h) in self.path.iter().rev() {
                    if cid == usize::MAX {
                        y = y.wrapping_sub(l)
                    } else {
                        let g = self.cores[cid];
                        let list = &self.parts[g.i..g.j];
                        let p = list[list.partition_point(|v| v.s < y) - 1];
                        y = p.t + p.w.min(y - p.s);
                        assert!(l <= y && y <= h)
                    }
                    self.cuts.push(y)
                }
            }
        }
        assert!(volume < self.n as usize);
        if MODE == 0 {
            self.count = [
                self.runs.len(),
                self.score as usize,
                self.matched as usize,
                self.parts.len(),
                self.cores.len(),
                choices + 1 - self.cores.len(),
                bent,
                slack,
                volume,
                widest as usize,
                peak,
                0,
                0,
            ];
        }
        choices
    }
    /// The cuts and labels of `build` without its two diagnostic sweeps
    pub fn build_min(&mut self, r: &[u16], n: u32, penalty: u32) {
        let t0 = std::time::Instant::now();
        self.choose(r, n, penalty);
        let t1 = std::time::Instant::now();
        self.cuts.clear();
        self.cuts.push(0);
        self.sweep::<0>();
        let t2 = std::time::Instant::now();
        self.cuts.sort_unstable();
        self.ns[0] += (t1 - t0).as_nanos() as u64;
        self.ns[1] += (t2 - t1).as_nanos() as u64;
        self.ns[2] += t2.elapsed().as_nanos() as u64;
        self.cuts.push(n);
        self.labels.clear();
        let mut j = 0;
        for p in self.cuts.windows(2) {
            while self.cores[j].e <= p[0] {
                j += 1
            }
            self.labels.push(self.cores[j].c)
        }
    }
    #[allow(dead_code)]
    pub fn build(&mut self, r: &[u16], n: u32, penalty: u32) {
        self.choose(r, n, penalty);
        self.cuts.clear();
        self.cuts.push(0);
        let least = self.sweep::<0>();
        let left = self.sweep::<1>();
        let right = self.sweep::<2>();
        assert!(least <= left && least <= right);
        self.count[11] = left + 1;
        self.count[12] = right + 1;
        self.cuts.sort_unstable();
        self.cuts.push(n);
        self.labels.clear();
        let mut j = 0;
        for p in self.cuts.windows(2) {
            while self.cores[j].e <= p[0] {
                j += 1
            }
            assert!(p[0] < p[1] && self.cores[j].s < p[1]);
            self.labels.push(self.cores[j].c)
        }
        assert_eq!(self.labels.len(), 1 + least)
    }
}
