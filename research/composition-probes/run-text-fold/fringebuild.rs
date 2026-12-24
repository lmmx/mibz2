//! M1. Build the sparse cyclic book first, without any table indexed by
//! terminal lanes. The optional packed schedule is a separately priced product.
const ROW: u32 = (1 << 20) - 1;
const DST: u32 = (1 << 18) - 1;
#[derive(Default, Clone, Copy)]
struct Large {
    s: u32,
    w: u32,
    occ: u32,
    before: u32,
}
#[derive(Default, Clone, Copy)]
struct Step {
    s: u32,
    e: u32,
    shift: u32,
    tag: u32,
}
#[derive(Default, Clone, Copy)]
struct Word {
    at: u32,
    len: u32,
}
#[derive(Default, Clone, Copy)]
struct Frame {
    end: u32,
    shift: u32,
    word: Word,
}
#[derive(Default, Clone, Copy)]
struct Equation {
    end: u32,
    y: u32,
    word: Word,
}
#[derive(Default, Clone, Copy)]
struct Code {
    word: Word,
    c: u8,
}
#[derive(Default)]
pub struct Book<const T: u32> {
    raw: Vec<u32>,
    large: Vec<Large>,
    cell: Vec<Step>,
    dir: Vec<u16>,
    group: Vec<u32>,
    sparse: Vec<(u32, u32)>,
    first: Vec<u8>,
    stack: Vec<Frame>,
    text: Vec<u8>,
    eq: Vec<Equation>,
    initial: Equation,
    words: Vec<Code>,
    prog: Vec<u32>,
    n: u32,
    m: u32,
    last: u32,
    steps: u32,
    push: u32,
    leaves: u32,
}
fn mem<X>(v: &Vec<X>) -> usize {
    v.capacity() * std::mem::size_of::<X>()
}
impl<const T: u32> Book<T> {
    pub fn space(&self) -> [usize; 2] {
        let a = mem(&self.raw)
            + mem(&self.large)
            + mem(&self.cell)
            + mem(&self.dir)
            + mem(&self.group)
            + mem(&self.stack)
            + mem(&self.text)
            + mem(&self.eq);
        [a, a + mem(&self.words) + mem(&self.first) + mem(&self.prog)]
    }
    pub fn counts(&self) -> [usize; 10] {
        [
            self.m as usize,
            self.large.len(),
            self.raw.len(),
            self.steps as usize,
            self.push as usize,
            self.leaves as usize,
            self.eq.len(),
            self.initial.word.at as usize,
            self.initial.word.len as usize,
            self.words.len(),
        ]
    }
    #[inline(never)]
    pub fn gather(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if p >= n || n > 900000 || T < 2 || T > 16 || r.len() > n as usize {
            return false;
        }
        let mut sums = [0u64; 256];
        self.n = n;
        self.raw.clear();
        self.raw.reserve(r.len());
        self.large.clear();
        self.last = 0;
        let (mut i, mut s) = (0, 0u32);
        while i < r.len() {
            let v = r[i];
            i += 1;
            let mut w = (v & 255) as u32;
            if w == 127 {
                while i < r.len() && r[i] >> 8 == v >> 8 {
                    w += (r[i] & 255) as u32;
                    i += 1
                }
            }
            if w == 0 || s + w > n {
                return false;
            }
            let c = (v >> 8) as usize;
            let hi = (c as u32) << 24;
            let a = sums[c];
            let before = (a >> 20) as u32 & ROW;
            if w < T {
                self.raw.push(hi | ((w - 1) << 20) | before);
                sums[c] = a + (w as u64) * ((1 << 20) + 1);
                self.last = s + w;
            } else {
                self.large.push(Large {
                    s,
                    w,
                    occ: hi | (a as u32 & ROW),
                    before,
                });
                sums[c] = a + w as u64 + (1 << 40);
            }
            s += w
        }
        if s != n || self.raw.is_empty() || self.large.len() > 65535 {
            return false;
        }
        let mut full = [0u32; 256];
        let mut index = [0usize; 256];
        let mut acc = 0u64;
        self.group.resize(257, 0);
        for c in 0..256 {
            full[c] = acc as u32 & ROW;
            self.group[c] = (acc >> 20) as u32 & ROW;
            index[c] = (acc >> 40) as usize;
            acc += sums[c];
        }
        self.m = (acc >> 20) as u32 & ROW;
        self.group[256] = self.m;
        let d = self.large.len();
        self.cell.resize(d + 1, Step::default());
        for z in &self.large {
            let c = (z.occ >> 24) as usize;
            let x = full[c] + (z.occ & ROW);
            let rank = self.group[c] + z.before;
            let i = index[c];
            index[c] += 1;
            self.cell[i] = Step {
                s: x,
                e: x + z.w,
                shift: z.s.wrapping_sub(x),
                tag: (z.occ & 0xff000000) | (x - rank),
            };
        }
        self.cell[d] = Step {
            s: n,
            e: n + 1,
            shift: 0,
            tag: n - self.m,
        };
        self.dir.clear();
        self.dir.reserve(n.div_ceil(T) as usize);
        for (i, h) in self.cell[..d].iter().enumerate() {
            self.dir.resize(h.e.div_ceil(T) as usize, i as u16)
        }
        self.dir.resize(n.div_ceil(T) as usize, d as u16);
        self.large.push(Large {
            s: n,
            w: 1,
            ..Large::default()
        });
        true
    }
    #[inline(always)]
    fn next(&self, x: u32) -> Step {
        let i = self.dir[(x / T) as usize] as usize;
        let z = self.cell[i];
        if z.e > x {
            z
        } else {
            self.cell[i + 1]
        }
    }
    #[inline(never)]
    pub fn trace(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.gather(r, n, p) {
            return false;
        }
        self.text.clear();
        self.eq.clear();
        self.stack.clear();
        self.steps = 0;
        self.push = 0;
        self.leaves = 0;
        let mut end = self.last;
        let (mut x, mut j, mut origin) = (0u32, 0usize, 0u32);
        while x == self.large[j].s {
            x += self.large[j].w;
            j += 1
        }
        let mut y = x;
        let mut at = 0u32;
        let mut area = 0u64;
        'paths: loop {
            let h = self.next(y);
            let pass = h.s <= y;
            let len = self.text.len() as u32 - at;
            let limit = x + (if pass { h.e } else { h.s }) - y;
            if limit < end {
                self.stack.push(Frame {
                    end,
                    shift: y.wrapping_sub(x),
                    word: Word { at, len },
                });
                self.push += 1;
                end = limit;
            }
            if pass {
                self.text.push((h.tag >> 24) as u8);
                y = y.wrapping_add(h.shift);
                self.steps += 1;
                continue;
            }
            self.leaves += 1;
            let delta = (y - (h.tag & ROW)).wrapping_sub(x);
            let word = Word { at, len };
            loop {
                let stop = end.min(self.large[j].s);
                let width = stop - x;
                debug_assert!(width > 0);
                origin += width;
                area += width as u64 * len as u64;
                self.eq.push(Equation {
                    end: origin,
                    y: x.wrapping_add(delta),
                    word,
                });
                x = stop;
                while x < n && x == self.large[j].s {
                    x += self.large[j].w;
                    j += 1
                }
                if x >= end {
                    break;
                }
            }
            while let Some(t) = self.stack.pop() {
                if x >= t.end {
                    continue;
                }
                y = x.wrapping_add(t.shift);
                end = t.end;
                at = self.text.len() as u32;
                self.text
                    .extend_from_within(t.word.at as usize..(t.word.at + t.word.len) as usize);
                continue 'paths;
            }
            break;
        }
        self.large.pop();
        if x != n || area + self.m as u64 != n as u64 || origin != self.m {
            return false;
        }
        let start = self.text.len() as u32;
        let mut q = p;
        loop {
            let a = self.next(q);
            if a.s > q {
                self.initial = Equation {
                    end: 0,
                    y: q - (a.tag & ROW),
                    word: Word {
                        at: start,
                        len: self.text.len() as u32 - start,
                    },
                };
                return true;
            }
            self.text.push((a.tag >> 24) as u8);
            q = q.wrapping_add(a.shift);
        }
    }
    pub fn indexed_space(&self) -> usize {
        self.space()[0] + mem(&self.sparse)
    }
    #[inline(never)]
    pub fn index(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.trace(r, n, p) {
            return false;
        }
        // Sorted end of each terminal run in F order. The second value
        // packs the displacement modulo 2^20 and its letter.
        let mut idx = [0usize; 256];
        for &a in &self.raw {
            idx[(a >> 24) as usize] += 1
        }
        let mut sum = 0;
        for a in &mut idx {
            let k = *a;
            *a = sum;
            sum += k
        }
        let mut x = 0u32;
        self.sparse.resize(sum, (0, 0));
        for &a in &self.raw {
            let c = (a >> 24) as usize;
            let start = self.group[c] + (a & ROW);
            let w = ((a >> 20) & 15) + 1;
            let code = (a & 0xff000000) | (x.wrapping_sub(start) & ROW);
            self.sparse[idx[c]] = (start + w, code);
            idx[c] += 1;
            x += w;
        }
        x == self.m
    }
    pub fn sparse_test(&self) -> Vec<u8> {
        let mut q = self.initial.y;
        let mut out = self.text[self.initial.word.at as usize..].to_vec();
        while out.len() < self.n as usize {
            let (_, code) = self.sparse[self.sparse.partition_point(|z| z.0 <= q)];
            let x = q.wrapping_add(code) & ROW;
            let i = self.eq.partition_point(|z| z.end <= x);
            let e = self.eq[i];
            let lo = if i == 0 { 0 } else { self.eq[i - 1].end };
            out.push((code >> 24) as u8);
            out.extend_from_slice(
                &self.text[e.word.at as usize..(e.word.at + e.word.len) as usize],
            );
            q = e.y + (x - lo)
        }
        out.truncate(self.n as usize);
        out
    }
    #[inline(never)]
    pub fn build(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.trace(r, n, p) || self.m > DST + 1 {
            return false;
        }
        self.words.clear();
        for i in 0..256 {
            self.words.push(Code {
                word: Word::default(),
                c: i as u8,
            })
        }
        self.first.clear();
        self.first.reserve(self.m.div_ceil(64) as usize);
        for c in 0..256 {
            self.first
                .resize(self.group[c + 1].div_ceil(64) as usize, c as u8)
        }
        self.prog.resize(self.m as usize, 0);
        let mut i = 0;
        let mut pos = 0u32;
        let mut remain = 0;
        let mut slot = 0u32;
        for e in &self.eq {
            let mut y = e.y;
            let mut byte = self.first[(y >> 6) as usize] as usize;
            while pos < e.end {
                while y >= self.group[byte + 1] {
                    byte += 1
                }
                let count = (e.end - pos).min(self.group[byte + 1] - y);
                let id = if e.word.len == 0 {
                    byte
                } else {
                    let id = self.words.len();
                    if id >= 1 << 14 {
                        return false;
                    }
                    self.words.push(Code {
                        word: e.word,
                        c: byte as u8,
                    });
                    id
                };
                let mut need = count;
                let mut item = ((id as u32) << 18) | y;
                while need > 0 {
                    if remain == 0 {
                        let raw = self.raw[i];
                        i += 1;
                        slot = self.group[(raw >> 24) as usize] + (raw & ROW);
                        remain = ((raw >> 20) & 15) + 1;
                    }
                    let w = need.min(remain);
                    let dest = &mut self.prog[slot as usize..(slot + w) as usize];
                    for (j, d) in dest.iter_mut().enumerate() {
                        *d = item + j as u32
                    }
                    slot += w;
                    item = item.wrapping_add(w);
                    remain -= w;
                    need -= w;
                }
                y += count;
                pos += count;
            }
        }
        i == self.raw.len() && pos == self.m && remain == 0
    }
    // Untimed control. Count only the actual copied lengths after clipping.
    pub fn test(&self) -> (Vec<u8>, usize, usize, usize) {
        let mut q = self.initial.y;
        let mut out = self.text[self.initial.word.at as usize..].to_vec();
        let c = self.group.partition_point(|&z| z <= q) - 1;
        out.push(c as u8);
        let mut m = 0;
        let mut deep = usize::from(out.len() > 16);
        let mut area = out.len() * deep;
        while out.len() < self.n as usize {
            let item = self.prog[q as usize];
            let a = self.words[(item >> 18) as usize];
            let total = (a.word.len as usize + 1).min(self.n as usize - out.len());
            if total > 16 {
                deep += 1;
                area += total
            }
            out.extend_from_slice(
                &self.text[a.word.at as usize..(a.word.at + a.word.len) as usize],
            );
            out.push(a.c);
            q = item & DST;
            m += 1;
        }
        out.truncate(self.n as usize);
        (out, m, deep, area)
    }
}

#[cfg(starts)]
#[path = "startstats.rs"]
mod startstats;

#[cfg(stamp)]
#[path = "stamp.rs"]
pub mod stamp;

#[cfg(play)]
#[path = "playback.rs"]
pub mod playback;
