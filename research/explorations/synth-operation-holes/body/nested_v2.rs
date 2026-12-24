#![forbid(unsafe_code)]
//! Nested strip composition: strips and byte counts to Open's bands and word dictionary, with no
//! arena and no elimination. Research body; see ../PLAN.md.
//!
//! LF sends strip `i`'s rows `[from, from + w)` to `[land, land + w)`. A node is such an interval.
//! `solve` composes a node with the node that holds its whole image, until that image is retained
//! or straddles. A straddling image is cut by the strips, and only its two end pieces can be part
//! of a strip, so a node keeps those two and the directory finds the rest. `run` reads the F axis in order, so bands come out
//! in queue order.
use super::long_hash;
use crate::open::{long_slot, long_word, INLINE, LONG};

const SHIFT: u32 = 7;
const NEW: u32 = u32::MAX;
const BUSY: u32 = u32::MAX - 1;
const PIECE: usize = 32;
const PARTS: usize = 8;

#[derive(Clone, Copy, Default)]
struct Node {
    from: u32,
    w: u32,
    /// first row of the image after the composed steps
    land: u32,
    /// the first strip that ends after `land`
    k0: u32,
    /// the nodes for the image's end pieces once solved; `left` is `NEW` or `BUSY` before that
    left: u32,
    right: u32,
    /// the composed steps' bytes on the tape, in text order
    word: (u32, u32),
}

#[derive(Default)]
struct Tape {
    b: Vec<u8>,
    top: usize,
}

impl Tape {
    /// `x` then the parts, last first; in place when `x` was written last
    #[inline(always)]
    fn join(&mut self, x: (u32, u32), parts: &[(u32, u32)]) -> (u32, u32) {
        let total = x.1 + parts.iter().map(|p| p.1).sum::<u32>();
        if self.b.len() < self.top + total as usize + 2 * PIECE {
            self.b.resize(2 * (self.top + total as usize) + 4 * PIECE, 0);
        }
        let mut at = x.0;
        if (x.0 + x.1) as usize != self.top {
            at = self.top as u32;
            self.add(x);
        }
        for &p in parts.iter().rev() {
            self.add(p);
        }
        (at, total)
    }
    #[inline(always)]
    fn add(&mut self, (from, n): (u32, u32)) {
        let (from, n, to) = (from as usize, n as usize, self.top);
        if n <= PIECE {
            let p: [u8; PIECE] = self.b[from..from + PIECE].try_into().unwrap();
            self.b[to..to + PIECE].copy_from_slice(&p);
        } else {
            self.b.copy_within(from..from + n, to);
        }
        self.top = to + n;
    }
}

#[derive(Default)]
pub(crate) struct Nested {
    nodes: Vec<Node>,
    /// strip rows before each strip
    before: Vec<u32>,
    dir: Vec<u16>,
    /// strips in F order: retained rows of the byte before it, id
    image: Vec<[u32; 2]>,
    stack: Vec<u32>,
    last: u32,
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
            self.nodes.push(Node { from, w, land: land[a] + s[1], k0: 0, left: NEW, right: 0, word: (a as u32, 1) });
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

    /// The node that takes rows of strip `k` onwards, for rows in the image of the solved `q`
    #[inline(always)]
    fn piece(&self, q: &Node, k: usize) -> u32 {
        let s = &self.nodes[k];
        if k as u32 == q.k0 {
            q.left
        } else if s.from + s.w > q.land + q.w {
            q.right
        } else {
            k as u32
        }
    }

    /// Rows `[lo, hi)` of node `q`, reached with `tail` already spelled: one band for each piece
    /// that returns together
    fn follow(&mut self, q: u32, lo: u32, hi: u32, up: u32, tail: (u32, u32), a: u8) -> Option<()> {
        if self.nodes[q as usize].left >= BUSY {
            self.solve(q)?;
        }
        let nd = self.nodes[q as usize];
        let word = if tail.1 == 0 { nd.word } else { self.tape.join(nd.word, &[tail]) };
        let up = up.wrapping_add(nd.from).wrapping_sub(nd.land);
        let (mut lo, end) = (nd.land + (lo - nd.from), nd.land + (hi - nd.from));
        let mut k = if lo == nd.land { nd.k0 as usize } else { self.find(lo) };
        loop {
            let s = self.nodes[k];
            if lo < s.from {
                let hi = s.from.min(end);
                let code = self.seal(word, a);
                self.bands.push(band(hi.wrapping_add(up), lo - self.before[k], code));
                lo = hi;
                if lo == end {
                    return Some(());
                }
            }
            let hi = (s.from + s.w).min(end);
            let next = self.piece(&nd, k);
            self.follow(next, lo, hi, up, word, a)?;
            lo = hi;
            if lo == end {
                return Some(());
            }
            k += 1;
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

    /// Compose node `i` as far as its image stays whole, then name its end pieces
    fn solve(&mut self, i: u32) -> Option<()> {
        let mut cur = i;
        'node: loop {
            let nd = self.nodes[cur as usize];
            let (mut at, w, mut word) = (nd.land, nd.w, nd.word);
            let mut parts = [(0u32, 0u32); PARTS];
            let mut np = 0;
            // the solved node whose image holds this one, if any, and a strip's piece in it
            let mut held: Option<Node> = None;
            if nd.left == BUSY && nd.right != NEW {
                held = Some(self.nodes[nd.right as usize]);
            }
            let k = loop {
                let k = self.find(at);
                let s = self.nodes[k];
                if at < s.from || at + w > s.from + s.w {
                    break k;
                }
                let host = held.map_or(k as u32, |q| self.piece(&q, k));
                let q = self.nodes[host as usize];
                if q.left >= BUSY {
                    if q.left == BUSY || host == cur {
                        return None;
                    }
                    // the steps so far stand; then the host, then this node again
                    if np > 0 {
                        word = self.tape.join(word, &parts[..np]);
                    }
                    let me = &mut self.nodes[cur as usize];
                    (me.land, me.word, me.left) = (at, word, BUSY);
                    me.right = held.map_or(NEW, |_| self.last);
                    self.stack.push(cur);
                    cur = host;
                    continue 'node;
                }
                at = at - q.from + q.land;
                if np == PARTS {
                    word = self.tape.join(word, &parts);
                    np = 0;
                }
                parts[np] = word;
                np += 1;
                word = q.word;
                held = Some(q);
                self.last = host;
            };
            if np > 0 {
                word = self.tape.join(word, &parts[..np]);
            }
            let (s, end) = (self.nodes[k], at + w);
            let left = if at < s.from { k as u32 } else { self.part(&held, k, at, s.from + s.w) };
            let mut right = 0;
            if end > s.from {
                let j = self.find(end - 1);
                let t = self.nodes[j];
                if j != k && t.from < end && t.from + t.w > end {
                    right = self.part(&held, j, t.from, end);
                } else if j == k && at < s.from {
                    // retained rows, then the head of one strip
                    right = self.part(&held, k, s.from, end);
                }
            }
            let me = &mut self.nodes[cur as usize];
            (me.land, me.word, me.k0, me.left, me.right) = (at, word, k as u32, left, right);
            if at < s.from && end > s.from && end < s.from + s.w {
                me.left = right;
            }
            match self.stack.pop() {
                Some(up) => cur = up,
                None => return Some(()),
            }
        }
    }

    /// The node for rows `[lo, hi)` of strip `k`, from the best node known to hold them
    #[inline(always)]
    fn part(&mut self, held: &Option<Node>, k: usize, lo: u32, hi: u32) -> u32 {
        let q = held.as_ref().map_or(k as u32, |q| self.piece(q, k));
        let nd = self.nodes[q as usize];
        if nd.from == lo && nd.w == hi - lo {
            return q;
        }
        self.nodes.push(Node { from: lo, w: hi - lo, land: nd.land + (lo - nd.from), k0: 0, left: NEW, right: 0, word: nd.word });
        self.nodes.len() as u32 - 1
    }

    pub(crate) fn work(&self) -> [usize; 4] {
        [self.nodes.len(), 0, self.bands.len(), self.tape.top]
    }
}

#[inline(always)]
fn band(end: u32, dst: u32, code: u32) -> u64 {
    u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40)
}
