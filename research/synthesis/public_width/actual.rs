//! Stand-alone experiment and private module of the paid reader experiment.
//! Incoming records are the decoder's byte << 8 | count instructions.
#![forbid(unsafe_code)]
use std::cmp::min;
const TOP: u32 = 1 << 31;
#[derive(Default, Clone, Copy, Debug)]
struct Strip {
    f: u32,
    end: u32,
    l: u32,
    code: u32,
    a: u8,
}
#[derive(Default, Clone, Copy, Debug)]
struct Memo {
    lo: u32,
    hi: u32,
    origin: u32,
    to: u32,
    at: u32,
    bytes: u32,
}
#[derive(Default, Clone, Copy)]
struct Frame {
    x: u32,
    at: u32,
    left: u32,
    right: u32,
    height: u32,
    origin: u32,
    saved: usize,
}
#[derive(Default, Clone, Copy)]
struct Width {
    origin: u32,
    offset: u32,
    old: u32,
    at: u32,
}
#[derive(Default)]
pub struct Reader {
    v: Vec<Strip>,
    id: Vec<u32>,
    words: Vec<Memo>,
    pending: Vec<Memo>,
    live: Vec<Frame>,
    span: Vec<Width>,
    pub asks: u32,
    pub hits: u32,
    pub gathered: u32,
    pub filled: u32,
}
fn runs(r: &[u16], mut take: impl FnMut(u8, u32, u32)) {
    let mut i = 0;
    let mut x = 0;
    while i < r.len() {
        let c = (r[i] >> 8) as u8;
        let mut w = u32::from(r[i] & 255);
        i += 1;
        while i < r.len() && (r[i] >> 8) as u8 == c {
            w += u32::from(r[i] & 255);
            i += 1;
        }
        take(c, x, w);
        x += w;
    }
}
impl Reader {
    fn init<const J: bool>(&mut self, r: &[u16], n: u32, p: u32) {
        let mut head = [0u32; 257];
        let mut hist = [0u32; 257];
        runs(r, |a, _, w| {
            head[a as usize + 1] += 1;
            hist[a as usize + 1] += w;
        });
        for i in 0..256 {
            head[i + 1] += head[i];
            hist[i + 1] += hist[i];
        }
        assert_eq!(hist[256], n);
        let v = &mut self.v;
        let size = head[256] as usize;
        v.clear();
        v.resize(size, Strip::default());
        let mut primary = usize::MAX;
        runs(r, |a, l, w| {
            let i = a as usize;
            let f = hist[i];
            let j = head[i] as usize;
            v[j] = Strip {
                f,
                end: f + w,
                l,
                a,
                code: 0,
            };
            if p.wrapping_sub(f) < w {
                primary = j;
            }
            head[i] += 1;
            hist[i] += w;
        });
        let a = v[primary];
        let left = usize::from(a.f < p);
        let extra = left + usize::from(p + 1 < a.end);
        if extra > 0 {
            v.resize(size + extra, Strip::default());
            v.copy_within(primary + 1..size, primary + extra + 1);
            if left != 0 {
                v[primary] = Strip { end: p, ..a };
            }
            let l = a.l + p - a.f;
            v[primary + left] = Strip {
                f: p,
                end: p + 1,
                l,
                ..a
            };
            if p + 1 < a.end {
                v[primary + left + 1] = Strip {
                    f: p + 1,
                    l: l + 1,
                    ..a
                };
            }
        }
        let id = &mut self.id;
        id.resize(n as usize, 0);
        for (i, g) in v.iter().enumerate() {
            id[g.f as usize..g.end as usize].fill(i as u32);
        }
        if J {
            // Accumulate both directed boundary counts in the same field.
            for k in 0..v.len() {
                let a = v[k];
                let j = id[a.l as usize] as usize;
                v[j].code += u32::from(v[j].f != a.l);
                v[k].code += 2 * (id[(a.l + a.end - a.f - 1) as usize] - j as u32);
            }
            for a in &mut *v {
                let w = a.end - a.f;
                a.code = if w == 1 {
                    u32::MAX - u32::from(a.f != p)
                } else {
                    (128 * a.code / (w - 1)) * n + n - a.f
                };
            }
        }
        self.words.clear();
        self.live.clear();
        self.pending.clear();
        self.span.clear();
        self.asks = 0;
        self.hits = 0;
        self.gathered = 0;
        self.filled = 0;
    }
    #[inline(always)]
    fn store(&mut self, q: Memo) {
        let k = self.words.len() as u32;
        self.words.push(q);
        self.id[q.lo as usize..q.hi as usize].fill(TOP | k);
        #[cfg(audit)]
        {
            self.filled += q.hi - q.lo;
        }
    }
    #[inline(always)]
    fn narrow<const D: bool>(&mut self, l: u32, r: u32) {
        let f = self.live.last_mut().unwrap();
        if l < f.left || r < f.right {
            f.left = min(l, f.left);
            f.right = min(r, f.right);
            if D {
                let s = f.saved;
                while self.pending.len() > s {
                    let q = self.pending.pop().unwrap();
                    self.store(q);
                }
            }
        }
    }
    fn priority<const D: bool>(&mut self, n: u32, p: u32, out: &mut Vec<u8>) {
        let mut x = p;
        self.live.push(Frame {
            right: 1,
            height: u32::MAX,
            ..Frame::default()
        });
        loop {
            let key = self.id[x as usize];
            let j = if key >= TOP {
                self.words[(key ^ TOP) as usize].origin
            } else {
                key
            };
            let a = self.v[j as usize];
            while self.live.len() > 1 && self.live.last().unwrap().height <= a.code {
                self.narrow::<D>(x - a.f, a.end - x);
                let f = self.live.pop().unwrap();
                if D {
                    self.pending.truncate(f.saved);
                }
                self.narrow::<D>(f.left, f.right);
                let bytes = out.len() as u32 - f.at;
                if f.left + f.right > 1 && (!D || bytes > 1) {
                    let q = Memo {
                        lo: f.x - f.left,
                        hi: f.x + f.right,
                        origin: f.origin,
                        to: x.wrapping_sub(f.x),
                        at: f.at,
                        bytes,
                    };
                    let z = self.live.last().unwrap();
                    if D && z.left + z.right == q.hi - q.lo {
                        self.pending.push(q);
                    } else {
                        self.store(q);
                    }
                }
            }
            if x == p && !out.is_empty() {
                break;
            }
            #[cfg(audit)]
            {
                self.asks += 1;
            }
            if a.end - a.f > 1 {
                // A close can have just exposed another response.
                let k = self.id[x as usize];
                if k >= TOP {
                    let q = self.words[(k ^ TOP) as usize];
                    self.narrow::<D>(x - q.lo, q.hi - x);
                    out.extend_from_within(q.at as usize..(q.at + q.bytes) as usize);
                    x = x.wrapping_add(q.to);
                    #[cfg(audit)]
                    {
                        self.hits += 1;
                        self.gathered += q.bytes;
                    }
                    continue;
                }
                self.live.push(Frame {
                    x,
                    at: out.len() as u32,
                    left: x - a.f,
                    right: a.end - x,
                    height: a.code,
                    origin: j,
                    saved: self.pending.len(),
                });
            }
            out.push(a.a);
            x = a.l + (x - a.f);
            debug_assert!(out.len() <= n as usize);
        }
        assert!(self.live.len() == 1 && self.pending.is_empty());
    }
    fn broad(&mut self, n: u32, p: u32, out: &mut Vec<u8>) {
        let mut x = p;
        let mut w = 1;
        loop {
            let j = self.id[x as usize];
            let a = self.v[j as usize];
            if x + w > a.end {
                let f = self.span.pop().unwrap();
                let bytes = out.len() as u32 - f.at;
                self.v[f.origin as usize].code = self.words.len() as u32 + 1;
                self.words.push(Memo {
                    to: x,
                    at: f.at,
                    bytes,
                    ..Memo::default()
                });
                x += f.offset;
                w = f.old;
                continue;
            }
            if x == p && !out.is_empty() {
                break;
            }
            #[cfg(audit)]
            {
                self.asks += 1;
            }
            let h = a.end - a.f;
            let d = x - a.f;
            if w < h {
                if a.code != 0 {
                    let q = self.words[(a.code - 1) as usize];
                    out.extend_from_within(q.at as usize..(q.at + q.bytes) as usize);
                    x = q.to + d;
                    #[cfg(audit)]
                    {
                        self.hits += 1;
                        self.gathered += q.bytes;
                    }
                    continue;
                }
                self.span.push(Width {
                    origin: j,
                    offset: d,
                    old: w,
                    at: out.len() as u32,
                });
                w = h;
            }
            out.push(a.a);
            x = a.l;
            debug_assert!(out.len() <= n as usize);
        }
        assert!(self.span.is_empty());
    }
    pub fn run<const MODE: u8>(&mut self, r: &[u16], n: u32, p: u32, out: &mut Vec<u8>) -> usize {
        assert!(p < n && n <= 900000);
        out.clear();
        out.reserve(n as usize);
        if MODE == 2 {
            self.init::<false>(r, n, p);
            self.broad(n, p, out);
        } else {
            self.init::<true>(r, n, p);
            if MODE == 1 {
                self.priority::<true>(n, p, out);
            } else {
                self.priority::<false>(n, p, out);
            }
        }
        let period = out.len();
        assert!(period > 0 && period <= n as usize);
        while out.len() < n as usize {
            let m = min(out.len(), n as usize - out.len());
            out.extend_from_within(..m);
        }
        #[cfg(audit)]
        {
            let mem = self.id.capacity() * 4
                + self.v.capacity() * std::mem::size_of::<Strip>()
                + (self.words.capacity() + self.pending.capacity()) * std::mem::size_of::<Memo>()
                + self.live.capacity() * std::mem::size_of::<Frame>()
                + self.span.capacity() * std::mem::size_of::<Width>();
            eprintln!(
                "actual {MODE} {n} {period} {} {} {} {} {} {} {}",
                self.v.len(),
                self.asks,
                self.hits,
                self.gathered,
                self.words.len(),
                self.filled,
                mem
            );
        }
        period
    }
}
