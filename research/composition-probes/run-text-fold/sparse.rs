//! Equation-local copies by translating the itinerary of an earlier equation.
//! The compressed search index contains one entry per factor, no H-point setup.
const NONE: u32 = u32::MAX;
const EXIT: u32 = u32::MAX - 1;
#[derive(Clone, Copy)]
struct Interval {
    start: u32,
    end: u32,
    dest_and_label: u32,
    donor: u32,
}
#[derive(Clone, Copy, Default)]
struct Page {
    mask: u32,
    base: u32,
}
#[derive(Clone, Copy, Debug)]
struct Node {
    row: u32,
    offset: u32,
    left: i32,
    right: i32,
    older: u32,
    interval: u32,
}
#[derive(Clone, Copy)]
struct Band {
    s: u32,
    t: u32,
    w: u32,
    offset: u32,
    len: u32,
}
#[derive(Default, Debug, Clone, Copy)]
pub struct Counts {
    pub factors: u32,
    pub copies: u32,
    pub long: u32,
    pub inspected: u32,
    pub descend: u32,
    pub advanced: u32,
    pub letters: u32,
    pub max_probes: u32,
}
#[derive(Default)]
pub struct Sparse {
    intervals: Vec<Interval>,
    rank: Vec<Page>,
    targets: Vec<(u32, u32)>,
    terms: Vec<u32>,
    mark: u32,
    bands: Vec<Band>,
    index: Vec<Node>,
    tape: Vec<u8>,
    pub counts: Counts,
}
// Split just the marked cell off as a terminal. A fragment is also a
// terminal if it has exactly one cell. All fragments keep their LF offsets.
#[inline]
fn segments(records: &[u16], n: u32, p: u32, mut op: impl FnMut(u32, u32, usize)) -> bool {
    let (mut s, mut i) = (0u32, 0);
    while i < records.len() {
        let x = records[i];
        i += 1;
        let c = (x >> 8) as usize;
        let mut w = (x & 255) as u32;
        while i < records.len() && (records[i] >> 8) as usize == c {
            w += (records[i] & 255) as u32;
            i += 1;
        }
        if w == 0 || s + w > n {
            return false;
        }
        if w > 1 && p.wrapping_sub(s) < w {
            if s < p {
                op(s, p - s, c)
            }
            op(p, 1, c);
            if p + 1 < s + w {
                op(p + 1, s + w - p - 1, c)
            }
        } else {
            op(s, w, c)
        }
        s += w
    }
    s == n
}
fn prefix(a: &mut [u32; 256]) -> u32 {
    let mut acc = 0;
    for x in a {
        let y = *x;
        *x = acc;
        acc += y
    }
    acc
}
#[inline(always)]
fn slot(rank: &[Page], q: u32) -> usize {
    let page = rank[(q >> 5) as usize];
    let low = u32::MAX >> (31 - (q & 31));
    (page.base + (page.mask & low).count_ones() - 1) as usize
}
impl Sparse {
    pub fn memory(&self) -> usize {
        fn bytes<T>(x: &Vec<T>) -> usize {
            x.capacity() * std::mem::size_of::<T>()
        }
        bytes(&self.intervals)
            + bytes(&self.rank)
            + bytes(&self.targets)
            + bytes(&self.terms)
            + bytes(&self.bands)
            + bytes(&self.index)
            + bytes(&self.tape)
    }
    pub fn fingerprint(&self) -> (usize, usize, usize, usize, usize) {
        (
            self.targets.len() - 1,
            self.intervals.len(),
            self.terms.len(),
            self.bands.len(),
            self.tape.len(),
        )
    }
    #[inline(never)]
    pub fn prepare(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if n > 900000 || p >= n || r.len() > n as usize {
            return false;
        }
        self.counts = Counts::default();
        self.intervals.clear();
        self.terms.clear();
        self.bands.clear();
        self.index.clear();
        self.tape.clear();
        self.mark = NONE;
        let mut rows = [0u32; 256];
        let mut large = [0u32; 256];
        let mut units = [0u32; 256];
        if !segments(r, n, p, |_, w, c| {
            rows[c] += w;
            large[c] += u32::from(w > 1);
            units[c] += u32::from(w == 1);
        }) {
            return false;
        }
        prefix(&mut rows);
        prefix(&mut units);
        let k = prefix(&mut large);
        self.targets.resize(k as usize + 1, (0, 0));
        self.targets[k as usize] = (n, n);
        self.rank.clear();
        self.rank.resize(n.div_ceil(32) as usize, Page::default());
        let mut previous_gap = false;
        let ok = segments(r, n, p, |s, w, c| {
            let f = rows[c];
            rows[c] += w;
            if w > 1 {
                self.targets[large[c] as usize] = (f, f + w);
                large[c] += 1;
                self.intervals.push(Interval {
                    start: s,
                    end: s + w,
                    dest_and_label: f << 8 | c as u32,
                    donor: NONE,
                });
                previous_gap = false;
            } else {
                let j = self.terms.len() as u32;
                if s == p {
                    self.mark = j
                }
                self.terms.push(units[c] << 8 | c as u32);
                units[c] += 1;
                if previous_gap {
                    self.intervals.last_mut().unwrap().end = s + 1;
                    return;
                }
                self.intervals.push(Interval {
                    start: s,
                    end: s + 1,
                    dest_and_label: j << 8,
                    donor: EXIT,
                });
                previous_gap = true;
            }
            self.rank[(s >> 5) as usize].mask |= 1u32 << (s & 31);
        });
        let mut base = 0;
        for page in &mut self.rank {
            page.base = base;
            base += page.mask.count_ones();
        }
        ok && self.mark != NONE
    }
    pub fn build<const WRITE: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.prepare(r, n, p) {
            return false;
        }
        let mut source = 0;
        let mut prev = 0;
        let mut mass = self.terms.len() as u32;
        let mut probes = 0;
        for &(start, end) in &self.targets {
            while prev < start {
                let mut q = prev;
                let mut width = start - prev;
                let a = self.index.len();
                let b = self.counts.letters;
                let target = loop {
                    let i = slot(&self.rank, q);
                    let z = self.intervals[i];
                    if z.donor == EXIT {
                        width = width.min(z.end - q);
                        break (z.dest_and_label >> 8) + (q - z.start);
                    }
                    let entry = q;
                    let pos = self.counts.letters;
                    let mut left = (q - z.start) as i32;
                    let mut right = (z.end - 1 - q) as i32;
                    if z.donor == NONE {
                        if WRITE {
                            self.tape.push(z.dest_and_label as u8)
                        }
                        self.counts.letters += 1;
                        q = (z.dest_and_label >> 8) + q - z.start;
                    } else {
                        self.counts.copies += 1;
                        let mut id = z.donor;
                        let begin = self.index[id as usize].offset;
                        let before = probes;
                        loop {
                            probes += 1;
                            if probes > 16 * n {
                                return false;
                            }
                            let u = self.index[id as usize];
                            let d = q as i32 - u.row as i32;
                            if d < -u.left || d > u.right {
                                if u.older == NONE {
                                    break;
                                }
                                // The first broken point lies within this older copy.
                                // No stack: the answer cannot extend beyond its end.
                                self.counts.descend += 1;
                                id = u.older;
                                continue;
                            }
                            left = left.min(u.left + d);
                            right = right.min(u.right - d);
                            id += 1;
                            let v = self.index[id as usize];
                            q = (v.row as i32 + d) as u32;
                            self.counts.letters += v.offset - u.offset;
                            self.counts.advanced += 1;
                        }
                        self.counts.max_probes = self.counts.max_probes.max(probes - before);
                        let many = self.counts.letters - pos;
                        debug_assert!(many > 0);
                        self.counts.long += u32::from(many > 16);
                        if WRITE {
                            self.tape
                                .extend_from_within(begin as usize..(begin + many) as usize)
                        }
                    }
                    if self.counts.letters > n {
                        return false;
                    }
                    self.counts.factors += 1;
                    width = width.min(right as u32 + 1);
                    self.index.push(Node {
                        row: entry,
                        offset: pos,
                        left,
                        right,
                        older: z.donor,
                        interval: i as u32,
                    });
                };
                let len = self.counts.letters - b;
                if len != 0 {
                    for y in a..self.index.len() {
                        self.intervals[self.index[y].interval as usize].donor = y as u32
                    }
                    self.index.push(Node {
                        row: q,
                        offset: self.counts.letters,
                        left: -1,
                        right: -1,
                        older: NONE,
                        interval: NONE,
                    });
                }
                self.bands.push(Band {
                    s: source,
                    t: target,
                    w: width,
                    offset: b,
                    len,
                });
                prev += width;
                source += width;
                mass += width * len;
            }
            prev = end;
        }
        self.counts.inspected = probes;
        mass == n && source as usize == self.terms.len()
    }
    /// Differential verification only. Builds a dense view of the *terminals*
    /// here to check that every emitted equation routes the correct lanes.
    pub fn check(&self, n: usize) -> Vec<u8> {
        let mut h = vec![None; self.terms.len()];
        for &z in &self.bands {
            for lane in 0..z.w {
                let slot = &mut h[(z.s + lane) as usize];
                assert!(slot.replace((z.t + lane, z.offset, z.len)).is_none());
            }
        }
        let mut cycle = Vec::new();
        let mut j = self.mark;
        loop {
            let term = self.terms[j as usize];
            cycle.push(term as u8);
            let (dst, offset, len) = h[(term >> 8) as usize].unwrap();
            cycle.extend_from_slice(&self.tape[offset as usize..(offset + len) as usize]);
            j = dst;
            if j == self.mark {
                break;
            }
            assert!(cycle.len() < n)
        }
        cycle.reverse();
        cycle.iter().copied().cycle().take(n).collect()
    }
}
