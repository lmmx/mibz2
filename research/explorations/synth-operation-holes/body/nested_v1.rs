#![forbid(unsafe_code)]
//! Nested strip composition: strips and byte counts to Open's bands and word dictionary, with no
//! arena and no elimination. Research body; see ../PLAN.md.
//!
//! LF sends strip `i`'s rows `[from, from + w)` to `[land, land + w)`. A node is such an interval.
//! `solve` composes a node with the node that holds its whole image, until that image is retained
//! or straddles; its kids then cut the image. `run` reads the F axis in order, so bands come out
//! in queue order.
use super::long_hash;
use crate::open::{long_slot, long_word, INLINE, LONG};

const SHIFT: u32 = 7;
/// A kid of retained rows: the low bits are the strip rows before it
const THIN: u32 = 1 << 31;
const NEW: u32 = 0;
const BUSY: u32 = 1;
const PIECE: usize = 32;

#[derive(Clone, Copy, Default)]
struct Node {
    from: u32,
    w: u32,
    /// first row of the image after the composed steps
    land: u32,
    /// first kid + 2 once solved, or `NEW`, `BUSY`
    kids: u32,
    /// the composed steps' bytes on the tape, in text order
    word: (u32, u32),
}

#[derive(Clone, Copy)]
struct Kid {
    end: u32,
    to: u32,
}

#[derive(Default)]
struct Tape {
    b: Vec<u8>,
    top: usize,
}

impl Tape {
    /// `x` then `y`
    #[inline(always)]
    fn join(&mut self, x: (u32, u32), y: (u32, u32)) -> (u32, u32) {
        let (at, total) = (self.top, x.1 + y.1);
        let (xl, yl) = (x.1 as usize, y.1 as usize);
        if self.b.len() < at + xl + yl + 2 * PIECE {
            self.b.resize(2 * (at + xl + yl) + 4 * PIECE, 0);
        }
        self.copy(at, x.0 as usize, xl);
        self.copy(at + xl, y.0 as usize, yl);
        self.top = at + total as usize;
        (at as u32, total)
    }
    #[inline(always)]
    fn copy(&mut self, to: usize, from: usize, n: usize) {
        if n <= PIECE {
            let p: [u8; PIECE] = self.b[from..from + PIECE].try_into().unwrap();
            self.b[to..to + PIECE].copy_from_slice(&p);
        } else {
            self.b.copy_within(from..from + n, to);
        }
    }
}

#[derive(Default)]
pub(crate) struct Nested {
    nodes: Vec<Node>,
    /// strip rows before each strip
    before: Vec<u32>,
    kids: Vec<Kid>,
    dir: Vec<u16>,
    /// strips in F order: retained rows of the byte before it, id
    image: Vec<[u32; 2]>,
    stack: Vec<u32>,
    tape: Tape,
    pub(crate) bands: Vec<u64>,
    pub(crate) inline16: Vec<[u8; INLINE]>,
    pub(crate) lens: Vec<u8>,
    pub(crate) spelling: Vec<u8>,
    table: Vec<u32>,
}

impl Nested {
    /// The first strip that ends after row `x`
    #[inline(always)]
    fn find(&self, x: u32) -> usize {
        let mut k = self.dir[(x >> SHIFT) as usize] as usize;
        while self.nodes[k].from + self.nodes[k].w <= x {
            k += 1;
        }
        k
    }

    /// `None`: strips on a cycle with no retained row, or too many for the directory
    pub(crate) fn run(&mut self, n: u32, thin: &[u32; 256], thick: &[u32; 256], strips: &[u32]) -> Option<()> {
        let ns = strips.len() / 3;
        if ns >= 65_535 {
            return None;
        }
        let mut land = [0u32; 256];
        for s in strips.chunks_exact(3) {
            land[(s[2] & 255) as usize] += s[2] >> 8;
        }
        let (mut slot, mut x, mut y) = ([0u32; 256], 0, 0);
        for a in 0..256 {
            let rows = thin[a] + land[a];
            (land[a], slot[a]) = (x, y);
            x += rows;
            y += thick[a];
        }
        self.nodes.clear();
        self.before.clear();
        self.kids.clear();
        self.stack.clear();
        if self.tape.b.len() < 1 << 16 {
            self.tape.b.resize(1 << 16, 0);
            for a in 0..256 {
                self.tape.b[a] = a as u8;
            }
        }
        self.tape.top = 256 + PIECE;
        self.image.resize(ns, [0; 2]);
        self.dir.clear();
        let mut before = 0u32;
        for (i, s) in strips.chunks_exact(3).enumerate() {
            let (from, a, w) = (s[0], (s[2] & 255) as usize, s[2] >> 8);
            self.nodes.push(Node { from, w, land: land[a] + s[1], kids: NEW, word: (a as u32, 1) });
            land[a] += w;
            self.before.push(before);
            before += w;
            self.image[slot[a] as usize] = [s[1], i as u32];
            slot[a] += 1;
            let cells = ((from + w - 1) >> SHIFT) as usize + 1;
            if cells > self.dir.len() {
                self.dir.resize(cells, i as u16);
            }
        }
        self.nodes.push(Node { from: n, w: 1 << 30, ..Node::default() });
        self.before.push(before);
        self.dir.resize((n >> SHIFT) as usize + 1, ns as u16);

        self.bands.clear();
        self.spelling.clear();
        if self.inline16.len() < 256 {
            self.inline16 = (0..=255u8).map(|a| [a; INLINE]).collect();
            self.lens = vec![1; 256];
        }
        self.inline16.truncate(256);
        self.lens.truncate(256);
        self.table.clear();
        self.table.resize(1024, 0);
        // F axis: row `x`, of which `k` are images of retained rows
        let (mut x, mut k, mut i) = (0u32, 0u32, 0usize);
        for a in 0..256usize {
            let (base, last) = (k, i + thick[a] as usize);
            while i < last {
                let [t, id] = self.image[i];
                let g = base + t - k;
                if g > 0 {
                    self.gap(x, g, k, a as u8)?;
                }
                k += g;
                x += g + self.nodes[id as usize].w;
                i += 1;
            }
            let g = base + thin[a] - k;
            if g > 0 {
                self.gap(x, g, k, a as u8)?;
            }
            k += g;
            x += g;
        }
        Some(())
    }

    /// Rows `[x, x + g)` are LF images of the byte `a`'s retained rows, from the `k`th retained
    #[inline(always)]
    fn gap(&mut self, x: u32, g: u32, k: u32, a: u8) -> Option<()> {
        let (mut lo, end, up) = (x, x + g, k.wrapping_sub(x));
        let mut j = self.find(x);
        loop {
            let s = self.nodes[j];
            if lo < s.from {
                let hi = s.from.min(end);
                self.bands.push(band(hi.wrapping_add(up), lo - self.before[j], u32::from(a)));
                lo = hi;
                if lo == end {
                    return Some(());
                }
            }
            let hi = (s.from + s.w).min(end);
            self.follow(j as u32, lo, hi, up, (0, 0), a)?;
            lo = hi;
            if lo == end {
                return Some(());
            }
            j += 1;
        }
    }

    /// Rows `[lo, hi)` of node `q`, reached with `tail` already spelled: one band for each piece
    /// that returns together
    fn follow(&mut self, q: u32, lo: u32, hi: u32, up: u32, tail: (u32, u32), a: u8) -> Option<()> {
        if self.nodes[q as usize].kids < 2 {
            self.solve(q)?;
        }
        let nd = self.nodes[q as usize];
        let word = if tail.1 == 0 { nd.word } else { self.tape.join(nd.word, tail) };
        let up = up.wrapping_add(nd.from).wrapping_sub(nd.land);
        let (mut lo, end) = (nd.land + (lo - nd.from), nd.land + (hi - nd.from));
        let mut h = nd.kids as usize - 2;
        loop {
            let kid = self.kids[h];
            if kid.end > lo {
                let hi = kid.end.min(end);
                if kid.to & THIN != 0 {
                    let code = self.seal(word, a);
                    self.bands.push(band(hi.wrapping_add(up), lo - (kid.to & !THIN), code));
                } else {
                    self.follow(kid.to, lo, hi, up, word, a)?;
                }
                lo = hi;
                if lo == end {
                    return Some(());
                }
            }
            h += 1;
        }
    }

    #[inline(always)]
    fn seal(&mut self, (p, len): (u32, u32), a: u8) -> u32 {
        let (p, len, code) = (p as usize, len as usize, self.lens.len() as u32);
        if len < INLINE {
            let mut s: [u8; INLINE] = self.tape.b[p..p + INLINE].try_into().unwrap();
            s[len] = a;
            self.inline16.push(s);
            self.lens.push(len as u8 + 1);
            return code;
        }
        let start = self.spelling.len();
        self.spelling.extend_from_slice(&self.tape.b[p..p + len]);
        self.spelling.push(a);
        let bytes = &self.spelling[start..];
        let at = long_hash(bytes) as usize & 1023;
        let old = self.table[at];
        if old != 0 && long_word(&self.inline16[old as usize], &self.spelling) == bytes {
            self.spelling.truncate(start);
            return old;
        }
        self.inline16.push(long_slot(start as u32, self.spelling.len() as u32));
        self.lens.push(LONG);
        self.table[at] = code;
        code
    }

    /// Compose node `i` as far as its image stays whole, and give it kids
    fn solve(&mut self, i: u32) -> Option<()> {
        let mut cur = i;
        'node: loop {
            let nd = self.nodes[cur as usize];
            let (mut at, w, mut word) = (nd.land, nd.w, nd.word);
            let k = self.find(at);
            let s = self.nodes[k];
            if s.from <= at && at + w <= s.from + s.w {
                let mut host = k as u32;
                loop {
                    let q = self.nodes[host as usize];
                    if q.kids < 2 {
                        if q.kids == BUSY || host == cur {
                            return None;
                        }
                        // the steps so far stand; then the host, then this node again
                        let me = &mut self.nodes[cur as usize];
                        (me.land, me.word, me.kids) = (at, word, BUSY);
                        self.stack.push(cur);
                        cur = host;
                        continue 'node;
                    }
                    at = at - q.from + q.land;
                    word = self.tape.join(q.word, word);
                    let mut h = q.kids as usize - 2;
                    while self.kids[h].end <= at {
                        h += 1;
                    }
                    let kid = self.kids[h];
                    if at + w <= kid.end && kid.to & THIN == 0 {
                        host = kid.to;
                        continue;
                    }
                    let kids = if at + w <= kid.end {
                        h // one retained interval: the host's kid serves
                    } else {
                        let (first, mut lo) = (self.kids.len(), at);
                        loop {
                            let kid = self.kids[h];
                            let hi = kid.end.min(at + w);
                            let to = if kid.to & THIN != 0 { kid.to } else { self.part(kid.to, lo, hi) };
                            self.kids.push(Kid { end: hi, to });
                            lo = hi;
                            h += 1;
                            if lo == at + w {
                                break first;
                            }
                        }
                    };
                    let me = &mut self.nodes[cur as usize];
                    (me.land, me.word, me.kids) = (at, word, kids as u32 + 2);
                    break;
                }
            } else {
                // cut by the strips and the retained rows between them
                let (first, mut lo, end, mut k) = (self.kids.len() as u32, at, at + w, k);
                while lo < end {
                    let s = self.nodes[k];
                    let (hi, to) = if lo < s.from {
                        (s.from.min(end), THIN | self.before[k])
                    } else {
                        let hi = (s.from + s.w).min(end);
                        k += 1;
                        (hi, self.part(k as u32 - 1, lo, hi))
                    };
                    self.kids.push(Kid { end: hi, to });
                    lo = hi;
                }
                self.nodes[cur as usize].kids = first + 2;
            }
            match self.stack.pop() {
                Some(up) => cur = up,
                None => return Some(()),
            }
        }
    }

    /// The node for rows `[lo, hi)` of node `q`, with the steps `q` has composed so far
    #[inline(always)]
    fn part(&mut self, q: u32, lo: u32, hi: u32) -> u32 {
        let nd = self.nodes[q as usize];
        if nd.from == lo && nd.w == hi - lo {
            return q;
        }
        self.nodes.push(Node { from: lo, w: hi - lo, land: nd.land + (lo - nd.from), kids: NEW, word: nd.word });
        self.nodes.len() as u32 - 1
    }

    pub(crate) fn work(&self) -> [usize; 4] {
        [self.nodes.len(), self.kids.len(), self.bands.len(), self.tape.top]
    }
}

#[inline(always)]
fn band(end: u32, dst: u32, code: u32) -> u64 {
    u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40)
}
