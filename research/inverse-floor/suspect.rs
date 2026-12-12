//! Approximate compressed rank only to over-cover cyclic equal starts.
//! Exact finite classification is a separate consumer of candidate commands.
use crate::{lap::Lap, tape::Tape};
#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub x: u32,
    pub r: u32,
    pub w: u32,
}
pub struct Sample {
    pub runs: [Vec<Run>; 256],
    pub c: [u32; 257],
    pub g: u32,
}
impl Sample {
    pub fn from_runs(g: u32, stream: impl Iterator<Item = (u8, u32)>) -> Self {
        assert!(g > 0);
        let mut c = [0; 257];
        let mut runs: [Vec<Run>; 256] = std::array::from_fn(|_| Vec::new());
        let mut x = 0;
        for (a, w) in stream {
            let i = a as usize;
            let r: u32 = c[i + 1];
            if r.div_ceil(g) * g < r + w {
                runs[i].push(Run { x, r, w });
            }
            c[i + 1] += w;
            x += w;
        }
        for i in 0..256 {
            c[i + 1] += c[i];
        }
        Self { runs, c, g }
    }
    pub fn count(&self) -> usize {
        self.runs.iter().map(Vec::len).sum()
    }
    pub fn bracket(&self, a: usize, y: u32) -> (u32, u32) {
        let f = &self.runs[a];
        let pos = f.partition_point(|c| c.x <= y);
        let (x0, r0) = if pos == 0 {
            (0, 0)
        } else {
            let Run { x, r, w } = f[pos - 1];
            if y <= x + w {
                let exact = r + (y - x);
                return (exact, exact);
            }
            (x + w, r + w)
        };
        let (x1, r1) = if let Some(d) = f.get(pos) {
            (d.x, d.r)
        } else {
            (self.c[256], self.c[a + 1] - self.c[a])
        };
        let lo = r0.max(r1.saturating_sub(x1 - y));
        let hi = r1.min(r0 + (y - x0));
        debug_assert!(lo <= hi && hi - lo < self.g);
        (lo, hi)
    }
    pub fn equal(&self, k: usize) -> Ranges {
        assert!(k > 0);
        std::array::from_fn(|a| {
            let start = self.c[a];
            let (mut lo, mut hi) = (start, self.c[a + 1]);
            for _ in 1..k {
                if lo == hi {
                    break;
                }
                lo = start + self.bracket(a, lo).0;
                hi = start + self.bracket(a, hi).1;
            }
            (lo, hi)
        })
    }
}
pub type Ranges = [(u32, u32); 256];
pub fn runs(l: &[u8]) -> Vec<(u8, u32)> {
    let mut v = vec![];
    let mut x = 0;
    while x < l.len() {
        let a = l[x];
        let mut j = x + 1;
        while j < l.len() && l[j] == a {
            j += 1;
        }
        v.push((a, (j - x) as u32));
        x = j;
    }
    v
}
pub fn balance(r: &Ranges) -> usize {
    r.iter().map(|&(l, h)| (h - l) as usize).sum()
}
pub fn subset(a: &Ranges, b: &Ranges) {
    for (&(s, t), &(l, h)) in a.iter().zip(b) {
        assert!(s <= t && l <= h && (s == t || l <= s && t <= h));
    }
}
// Dense reference only. At position i the emitted L letter owns F rank q[i].
pub fn reference(l: &[u8], mark: usize) -> (Lap, Vec<u32>, Vec<u32>) {
    let mut c = [0; 256];
    for &a in l {
        c[a as usize] += 1;
    }
    let ans = Lap::column(l, c, mark);
    let mut n = 0;
    for x in &mut c {
        let v = *x;
        *x = n;
        n += v;
    }
    let mut h = vec![];
    let mut inv = vec![0; l.len()];
    for (i, &a) in l.iter().enumerate() {
        let q = &mut c[a as usize];
        h.push(*q);
        inv[*q as usize] = i as u32;
        *q += 1;
    }
    let mut rows = vec![0; l.len()];
    let mut p = mark;
    for x in rows.iter_mut().rev() {
        *x = h[p];
        p = *x as usize;
    }
    (ans, rows, inv)
}
pub fn audit(r: &Ranges, c: &[u32; 257], inv: &[u32], k: usize) {
    for a in 0..256 {
        let (lo, hi) = r[a];
        for i in c[a]..c[a + 1] {
            let mut j = i;
            let test = (1..k).all(|_| {
                j = inv[j as usize];
                c[a] <= j && j < c[a + 1]
            });
            assert_eq!(test, lo <= i && i < hi);
        }
    }
}
pub fn project(t: &Tape, x: &[u8], rows: &[u32], r: &Ranges) -> (Vec<u32>, usize, usize) {
    let mut id = vec![];
    let mut p = 0;
    let (mut touched, mut hits) = (0, 0);
    for (i, &op) in t.ops.iter().enumerate() {
        let last = p + (op & 63) as usize;
        let mut flag = false;
        for j in p..last {
            let (l, h) = r[x[j] as usize];
            let present = rows[j] >= l && rows[j] < h;
            hits += usize::from(present);
            flag |= present;
        }
        if flag {
            id.push(i as u32);
            touched += last - p;
        }
        p = last;
    }
    assert_eq!(p, t.n);
    (id, hits, touched)
}
#[inline(always)]
pub(crate) fn advance(t: &Tape, addr: u32, n: u32) -> u32 {
    let mut i = addr >> 5;
    let mut k = (addr & 31) + n;
    while (i as usize) < t.ops.len() {
        let len = t.ops[i as usize] & 63;
        if k < len {
            return i * 32 + k;
        }
        k -= len;
        i += 1;
    }
    i * 32
}
#[inline(always)]
fn part(t: &Tape, i: usize) -> &[u8] {
    let op = t.ops[i];
    let p = (op >> 6) as usize;
    &t.pool[p..p + (op & 63) as usize]
}
#[inline]
fn window(t: &Tape, i: usize, s: &mut [u8; 35]) -> (usize, usize) {
    let w = part(t, i);
    let l = w.len();
    s[..l].copy_from_slice(w);
    let mut p = l;
    let mut j = i + 1;
    while p < l + 3 && j < t.ops.len() {
        let y = part(t, j);
        let n = (l + 3 - p).min(y.len());
        s[p..p + n].copy_from_slice(&y[..n]);
        p += n;
        j += 1;
    }
    (l, p)
}
pub fn find(t: &Tape, flags: &[u32], events: &mut Vec<u32>) -> bool {
    events.clear();
    let mut cursor = 0u32;
    let mut s = [0; 35];
    for &i in flags {
        if i < cursor >> 5 {
            continue;
        }
        let (n, m) = window(t, i as usize, &mut s);
        let mut j = cursor.saturating_sub(i * 32) as usize;
        while j < n && j + 4 <= m {
            if s[j] == s[j + 1] && s[j + 2] == s[j] && s[j + 3] == s[j] {
                let q = advance(t, 32 * i + j as u32, 4);
                if (q >> 5) as usize >= t.ops.len() {
                    return false;
                }
                events.push(q);
                cursor = advance(t, q, 1);
                j += 5;
            } else {
                j += 1;
            }
        }
    }
    true
}
pub fn confirm(t: &Tape, flags: &[u32], x: &[u8]) {
    let (counts, unfinished) = crate::erase::classify(x);
    let mut found = vec![];
    assert_eq!(find(t, flags, &mut found), !unfinished);
    let mut h = vec![0usize];
    for &op in &t.ops {
        h.push(h.last().unwrap() + (op & 63) as usize);
    }
    assert_eq!(
        found
            .iter()
            .map(|&q| h[(q >> 5) as usize] + (q & 31) as usize)
            .collect::<Vec<_>>(),
        counts
    );
}
