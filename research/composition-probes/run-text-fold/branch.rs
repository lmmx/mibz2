//! Explicit Weiner links below the cutoff, with homogeneous range
//! transport. No position or LCP array. One output bit per new cut.
const ROW: u32 = (1 << 20) - 1;
#[derive(Clone, Copy)]
struct Run {
    end: u32,
    t: u32,
}
impl Run {
    #[inline(always)]
    fn letter(self) -> usize {
        (self.end >> 24) as usize
    }
    #[inline(always)]
    fn e(self) -> u32 {
        self.end & ROW
    }
    #[inline(always)]
    fn at(self, x: u32) -> u32 {
        x.wrapping_add(self.t)
    }
}
#[derive(Clone, Copy)]
struct Task {
    start: usize,
    depth: u32,
}
#[derive(Default)]
struct Group {
    starts: Vec<u32>,
    end: u32,
    last: u32,
    other: bool,
}
#[derive(Default)]
pub struct Tree {
    runs: Vec<Run>,
    dir: Vec<u64>,
    cuts: Vec<u64>,
    todo: Vec<Task>,
    ends: Vec<u32>,
    groups: Vec<Group>,
    used: Vec<usize>,
    range: Vec<u32>,
    stat: [usize; 17],
}
pub const KEYS:&str="r,states,nodes,children,endnodes,endkids,uniform,uniformkids,mixed,mixedkids,contacts,reports,light,lightreports,lightkeys,letters,peak";
fn mem<X>(v: &Vec<X>) -> usize {
    v.capacity() * std::mem::size_of::<X>()
}
impl Tree {
    pub fn limits(&self) -> [usize; 2] {
        let a = mem(&self.runs) + mem(&self.dir);
        [
            a,
            a + mem(&self.cuts)
                + mem(&self.todo)
                + mem(&self.ends)
                + mem(&self.groups)
                + mem(&self.used)
                + mem(&self.range)
                + self.groups.iter().map(|x| mem(&x.starts)).sum::<usize>(),
        ]
    }
    pub fn stats(&self) -> [usize; 17] {
        self.stat
    }
    pub fn cells(&self) -> &[u32] {
        &self.range
    }
    #[inline(always)]
    fn index(&self, x: u32) -> usize {
        let h = self.dir[(x >> 5) as usize];
        ((h >> 32) as u32 + ((h as u32) << (31 - (x & 31))).count_ones() - 1) as usize
    }
    #[inline(never)]
    pub fn read(&mut self, r: &[u16], n: u32) -> bool {
        if n == 0 || n > 900000 || r.len() > n as usize {
            return false;
        }
        let mut freq = [0u32; 257];
        self.runs.clear();
        self.runs.reserve(r.len());
        self.dir.clear();
        self.dir.resize(n.div_ceil(32) as usize, 0);
        self.ends.clear();
        self.todo.clear();
        let mut x = 0u32;
        let mut i = 0;
        while i < r.len() {
            let v = r[i];
            i += 1;
            let c = (v >> 8) as usize;
            let mut w = (v & 255) as u32;
            if w == 127 {
                while i < r.len() && (r[i] >> 8) as usize == c {
                    w += (r[i] & 255) as u32;
                    i += 1
                }
            }
            if w == 0 || x + w > n {
                return false;
            }
            self.dir[(x >> 5) as usize] |= 1 << (x & 31);
            self.runs.push(Run {
                end: (c as u32) << 24 | x + w,
                t: freq[c + 1].wrapping_sub(x),
            });
            freq[c + 1] += w;
            x += w
        }
        if x != n {
            return false;
        }
        let mut total = 0u64;
        for v in &mut self.dir {
            let k = v.count_ones() as u64;
            *v |= total << 32;
            total += k
        }
        for c in 0..256 {
            if freq[c + 1] != 0 {
                self.ends.push(freq[c])
            }
            freq[c + 1] += freq[c]
        }
        self.ends.push(n);
        for g in &mut self.runs {
            g.t = g.t.wrapping_add(freq[g.letter()])
        }
        true
    }
    #[inline(never)]
    pub fn discover<const TEST: bool>(&mut self, r: &[u16], n: u32, b: u32, k: u32) -> bool {
        if !self.read(r, n) {
            return false;
        }
        self.cuts.clear();
        self.cuts.resize(n.div_ceil(64) as usize, 0);
        self.cuts[0] = 1;
        self.groups.resize_with(256, Group::default);
        if k > 0 && n > b && self.ends.len() > 2 {
            self.todo.push(Task { start: 0, depth: 0 })
        }
        let mut stats = [0usize; 17];
        stats[0] = self.runs.len();
        while let Some(job) = self.todo.pop() {
            let at = job.start;
            let last = self.ends.len() - 1;
            let mut dep = job.depth;
            let mut shift = 0u32;
            // Consecutive unary Weiner links all translate the same list.
            loop {
                let lo = self.ends[at].wrapping_add(shift);
                let hi = self.ends[last].wrapping_add(shift);
                if TEST {
                    stats[2] += 1;
                    stats[3] += last - at;
                    stats[16] = stats[16].max(self.ends.len());
                }
                for &s in &self.ends[at + 1..last] {
                    let y = s.wrapping_add(shift);
                    let word = &mut self.cuts[(y >> 6) as usize];
                    let mask = 1u64 << (y & 63);
                    if TEST {
                        assert_eq!(*word & mask, 0)
                    }
                    *word |= mask
                }
                if dep + 1 == k {
                    if TEST {
                        stats[4] += 1;
                        stats[5] += last - at
                    }
                    self.ends.truncate(at);
                    break;
                }
                dep += 1;
                let mut j = self.index(lo);
                if self.runs[j].e() >= hi {
                    if TEST {
                        stats[6] += 1;
                        stats[7] += last - at
                    }
                    shift = shift.wrapping_add(self.runs[j].t);
                    continue;
                }
                self.used.clear();
                let mut widest = 0;
                let mut major = at;
                if TEST {
                    stats[8] += 1;
                    stats[9] += last - at;
                    for h in at..last {
                        let v = self.ends[h + 1] - self.ends[h];
                        if v > widest {
                            widest = v;
                            major = h
                        }
                    }
                }
                let mut x = lo;
                for h in at..last {
                    let end = self.ends[h + 1].wrapping_add(shift);
                    while x < end {
                        let a = self.runs[j];
                        let y = a.e().min(end);
                        let c = a.letter();
                        let z = &mut self.groups[c];
                        if z.starts.is_empty() {
                            self.used.push(c);
                            z.other = false;
                            z.last = u32::MAX
                        }
                        if TEST {
                            stats[10] += 1;
                            stats[12] += usize::from(h != major)
                        }
                        if z.last != h as u32 {
                            if TEST {
                                stats[11] += 1;
                                stats[13] += usize::from(h != major);
                                z.other |= h != major
                            }
                            z.starts.push(a.at(x));
                            z.last = h as u32;
                        }
                        z.end = a.at(y);
                        x = y;
                        j += usize::from(x == a.e());
                    }
                }
                self.ends.truncate(at);
                if TEST {
                    stats[15] += self.used.len()
                }
                for &c in &self.used {
                    let z = &mut self.groups[c];
                    if TEST {
                        stats[14] += usize::from(z.other)
                    }
                    if z.starts.len() >= 2 && z.end - z.starts[0] > b {
                        self.todo.push(Task {
                            start: self.ends.len(),
                            depth: dep,
                        });
                        self.ends.extend_from_slice(&z.starts);
                        self.ends.push(z.end)
                    }
                    z.starts.clear()
                }
                break;
            }
        }
        self.range.clear();
        for (i, &w) in self.cuts.iter().enumerate() {
            let mut h = w;
            while h != 0 {
                self.range.push(64 * i as u32 + h.trailing_zeros());
                h &= h - 1
            }
        }
        stats[1] = self.range.len();
        self.range.push(n);
        if TEST {
            assert_eq!(stats[2], stats[4] + stats[6] + stats[8]);
            assert_eq!(stats[3], stats[5] + stats[7] + stats[9]);
            assert_eq!(stats[1], 1 + stats[3] - stats[2]);
        }
        self.stat = stats;
        true
    }
}
