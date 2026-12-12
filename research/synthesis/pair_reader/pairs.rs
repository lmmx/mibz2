#![forbid(unsafe_code)]
use super::{long_word, outq, Band, INLINE, LONG};

const A: usize = 96;
const L: usize = 8;
const B: usize = 32;
const M: usize = 65536;
const R: usize = 8;
const G: usize = 8;
const U: usize = M / R;
const STOP: usize = M - A;
const H: usize = outq::EPOCH as usize;
const D: usize = M * R;

pub(super) struct Pairs {
    pub(super) ready: bool,
    names: Vec<u16>,
    links: Vec<u16>,
    labels: Vec<u16>,
    spans: Vec<(u32, u32)>,
    anchors: [usize; A],
    order: [usize; A],
    tape: [Vec<u16>; A],
    advances: usize,
}

impl Default for Pairs {
    fn default() -> Self {
        Self {
            ready: false,
            names: vec![],
            links: vec![],
            labels: vec![],
            spans: vec![],
            anchors: [0; A],
            order: [0; A],
            tape: std::array::from_fn(|_| vec![]),
            advances: 0,
        }
    }
}
#[inline(always)]
fn colour(x: usize) -> usize {
    (x / H) % R
}
#[inline(always)]
fn step(x: usize, value: u16) -> usize {
    // Only the phase of the old low token survives.
    ((x & (M - U)) * R) | (value as usize)
}

impl Pairs {
    #[inline(never)]
    fn name(&mut self, m: usize, bs: &[Band], cursors: &[usize; 256], cuts: &[[u32; 256]]) -> bool {
        if self.links.len() != D {
            self.links.resize(D, 0);
            self.labels.resize(D / G, 0);
            for p in 0..R {
                for z in STOP..M {
                    self.links[p * M + z] = z as u16;
                }
            }
        }
        if self.names.len() < m + H {
            self.names.resize(m + H, 0);
        }
        self.spans.clear();
        let mut last = [u32::MAX; R * R];
        let mut used = [0usize; R * R];
        let mut t = 0;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(bs.len());
            if end == cursors[a] {
                continue;
            }
            let offset = t;
            let mut epoch = 0;
            let mut cut = offset + cuts.first().map_or(m, |z| z[a] as usize);
            for b in &bs[cursors[a]..end] {
                let mut s = b.dst() as usize;
                let w = b.code();
                let stop = b.end() as usize;
                while t < stop {
                    while cut == t {
                        epoch += 1;
                        cut = offset + cuts.get(epoch).map_or(m, |z| z[a] as usize);
                    }
                    let n = (stop.min(cut) - t).min(H - s % H);
                    let p = colour(s);
                    let q = epoch % R;
                    let k = p * R + q;
                    let start = if !cfg!(padded) && last[k] == w {
                        used[k]
                    } else {
                        (used[k] + G - 1) & !(G - 1)
                    };
                    if start + n > U - usize::from(q == R - 1) * A {
                        return false;
                    }
                    let x = k * U + start;
                    used[k] = start + n;
                    last[k] = w;
                    for (i, d) in self.names[s..s + n].iter_mut().enumerate() {
                        *d = (x + i) as u16;
                    }
                    self.labels[x / G..(x + n).div_ceil(G)].fill(w as u16);
                    self.spans.push((x as u32, n as u32));
                    t += n;
                    s += n;
                }
            }
        }
        assert_eq!(t, m);
        true
    }
    #[inline(never)]
    fn deliver<const C: usize, const STRIDE: usize>(
        &mut self,
        out: &[u8],
        spill: &outq::Spill,
        heads: &outq::Heads,
        bs: &[Band],
        cursors: &[usize; 256],
    ) {
        let mut r = 0;
        let mut t = 0;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(bs.len());
            if end == cursors[a] {
                continue;
            }
            let mut q = outq::ReaderOf::<C, STRIDE>::new(out, spill, heads, a);
            let limit = bs[end - 1].end();
            while t < limit {
                let (x, n) = self.spans[r];
                r += 1;
                t += n;
                q.consult(&mut self.links[x as usize..(x + n) as usize], &self.names);
            }
        }
    }
    #[inline(always)]
    fn at(&self, s: usize) -> usize {
        colour(s) * M + self.names[s] as usize
    }

    #[cfg(confirm)]
    pub(super) fn compare(&self, m: usize, dense: &[u32], bits: u32) {
        let mut used = vec![false; D];
        for s in 0..m {
            let x = self.at(s);
            assert!(!used[x] && x % M < STOP);
            used[x] = true;
            let next = (dense[s] & ((1 << bits) - 1)) as usize;
            assert_eq!(step(x, self.links[x]), self.at(next));
            assert_eq!(self.labels[x / G] as u32, dense[s] >> bits);
        }
    }

    pub(super) fn build<const C: usize, const STRIDE: usize>(
        &mut self,
        m: usize,
        mark: usize,
        bs: &[Band],
        cursors: &[usize; 256],
        out: &[u8],
        spill: &outq::Spill,
        heads: &outq::Heads,
    ) -> bool {
        if m < A || !self.name(m, bs, cursors, spill.cuts()) {
            return false;
        }
        self.deliver::<C, STRIDE>(out, spill, heads, bs, cursors);
        self.trace(m, mark)
    }

    #[inline(never)]
    fn trace(&mut self, m: usize, mark: usize) -> bool {
        self.advances = 0;
        self.anchors = std::array::from_fn(|i| self.at((mark + i * m / A) % m));
        let links: &mut [u16; D] = self.links.as_mut_slice().try_into().unwrap();
        let seed: [usize; A] = std::array::from_fn(|i| {
            let x = self.anchors[i];
            self.tape[i].clear();
            step(x, std::mem::replace(&mut links[x], (STOP + i) as u16))
        });
        let mut finish = [A; A];
        let mut lane: [usize; L] = std::array::from_fn(|i| i);
        let mut cursor: [usize; L] = std::array::from_fn(|i| seed[i]);
        let mut next = L;
        let mut total = 0;
        let mut left = A;
        let mut tile = [[0u16; B]; L];
        while left > 0 && total <= m {
            self.advances += L * B;
            for j in 0..B {
                for i in 0..L {
                    let e = cursor[i];
                    tile[i][j] = e as u16;
                    cursor[i] = step(e, links[e & (D - 1)]);
                }
            }
            for k in 0..L {
                let i = lane[k];
                if i == A {
                    continue;
                }
                let low = cursor[k] % M;
                if low >= STOP {
                    let n = tile[k]
                        .iter()
                        .position(|&x| x as usize >= STOP)
                        .unwrap_or(B);
                    self.tape[i].extend_from_slice(&tile[k][..n]);
                    total += n;
                    finish[i] = low - STOP;
                    left -= 1;
                    if next < A {
                        lane[k] = next;
                        cursor[k] = seed[next];
                        next += 1
                    } else {
                        lane[k] = A;
                    }
                } else {
                    self.tape[i].extend_from_slice(&tile[k]);
                    total += B;
                }
            }
        }
        for i in 0..A {
            links[self.anchors[i]] = seed[i] as u16;
        }
        if total != m || left != 0 {
            return false;
        }
        let mut i = 0;
        for j in 0..A {
            self.order[j] = i;
            i = finish[i];
            if i == 0 && j + 1 < A {
                return false;
            }
        }
        i == 0
    }

    #[inline(never)]
    pub(super) fn spell(
        &self,
        out: &mut Vec<u8>,
        n: usize,
        slots: &[[u8; INLINE]],
        lens: &[u8],
        spelling: &[u8],
    ) {
        out.resize(n + 16, 0);
        let mut off = 0;
        let labels: &[u16; D / G] = self.labels.as_slice().try_into().unwrap();
        for &i in &self.order {
            let mut emit = |x: usize| {
                let v = labels[(x & (D - 1)) / G] as usize;
                let len = lens[v] as usize;
                if (1..=16).contains(&len) {
                    out[off..off + 16].copy_from_slice(&slots[v]);
                    off += len;
                } else {
                    let t = if len == LONG as usize {
                        long_word(&slots[v], spelling)
                    } else {
                        &slots[v][..len]
                    };
                    out[off..off + t.len()].copy_from_slice(t);
                    off += t.len();
                }
            };
            let mut prev = self.anchors[i];
            emit(prev);
            // Segment i contains the tokens strictly after anchor i,
            // including the token for the next anchor. Emit through
            // the penultimate token only.
            let (_, ids) = self.tape[i].split_last().unwrap();
            for &low in ids {
                emit(step(prev, low));
                prev = low as usize;
            }
        }
        assert_eq!(off, n);
        out.truncate(off);
        #[cfg(audit)]
        eprintln!(
            "paired {n} {} {} {} {} {} {} {}",
            self.tape.iter().map(Vec::len).sum::<usize>(),
            self.advances,
            self.spans.len(),
            self.names.capacity() * 2,
            self.spans.capacity() * 8,
            self.tape.iter().map(Vec::capacity).sum::<usize>() * 2,
            (self.links.capacity() + self.labels.capacity()) * 2
        );
    }
}
