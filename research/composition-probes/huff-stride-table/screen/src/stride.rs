//! The stride table: for every 12-bit window, the total bits and number of the whole codes
//! (at most 4, each at most 10 bits, none the end or `256`) it starts with.
//!
//! An entry is `bits | (count - 1) << 6`, `bits` in `1..=12` (so bits 4..5 are zero and the byte is a
//! shift count as it stands), or `0` where the first code is not such a code: exactly where the root
//! entry's count is 0.
use crate::a::huff::{Huff, LUT_BITS};

pub(crate) const STRIDE_BITS: u32 = 12;
pub(crate) const STRIDE_LEN: usize = 1 << STRIDE_BITS;
/// a book named by fewer groups than this keeps the plain root
pub(crate) const MIN_GROUPS: usize = 64;

pub(crate) struct Book {
    pub(crate) stride: [u8; STRIDE_LEN],
    pub(crate) h: Huff,
    pub(crate) on: bool,
}

impl Default for Book {
    fn default() -> Self {
        Book { stride: [0; STRIDE_LEN], h: Huff::default(), on: false }
    }
}

/// One canonical length: its first code and how many codes
#[derive(Clone, Copy, Default)]
struct Len {
    lo: usize,
    n: usize,
}

/// `out[w]` for every `b`-bit window: a code of each length `l`, then the best of `child` (the
/// table of one code fewer, whose `b'`-bit level is at `child[1 << b'..2 << b']`) in the bits left
fn level(out: &mut [u8], b: usize, min_len: usize, lens: &[Len; 11], stops: &[(usize, usize)], child: &[u8]) {
    let mut to = 0usize;
    for l in min_len..=b.min(LUT_BITS as usize) {
        let Len { lo, n } = lens[l];
        if n == 0 {
            continue;
        }
        let rest = b - l;
        let span = 1usize << rest;
        let start = lo << rest;
        to = (lo + n) << rest;
        let region = &mut out[start..to];
        if rest < min_len || child.is_empty() {
            region.fill(l as u8);
            continue;
        }
        // every code of one length has the same span: build it once, copy it on
        for (d, &c) in region[..span].iter_mut().zip(&child[span..2 * span]) {
            *d = c.wrapping_add(l as u8).wrapping_add(if c != 0 { 0x40 } else { 0 });
        }
        let mut have = span;
        while have < region.len() {
            let more = have.min(region.len() - have);
            region.copy_within(..more, have);
            have += more;
        }
    }
    out[to..1 << b].fill(0);
    for &(l, code) in stops {
        if l <= b {
            out[code << (b - l)..(code + 1) << (b - l)].fill(0);
        }
    }
}

impl Book {
    /// Build the stride table from the built root's canonical arrays; `groups` is how many
    /// selectors name the book
    pub(crate) fn build_stride(&mut self, lens: &[u8], groups: usize) {
        let h = &self.h;
        let min_len = h.min_len as usize;
        // (a 1-bit code could leave 11 bits to the second root read, which sees 10)
        self.on = h.multi && (2..=5).contains(&min_len) && groups >= MIN_GROUPS;
        if !self.on {
            return;
        }
        let mut by_len = [Len::default(); 11];
        let mut code = 0i32;
        for (l, e) in by_len.iter_mut().enumerate().skip(min_len) {
            let top = (1i32 << l) - 1;
            let hi = h.limit[l].min(top);
            if hi >= code {
                *e = Len { lo: code as usize, n: (hi - code + 1) as usize };
            }
            code = 2 * code.max(hi + 1);
        }
        // the end and `256` stop a step wherever they fall
        let mut stops = [(0usize, 0usize); 2];
        let mut n_stops = 0;
        for s in [lens.len() - 1, 256] {
            if s < lens.len() && lens[s] <= LUT_BITS as u8 && (n_stops == 0 || s != lens.len() - 1) {
                let l = lens[s] as usize;
                let e = by_len[l];
                let first = h.base[l] as usize; // code - base = index in `perm`
                let at = h.perm[e.lo - first..e.lo - first + e.n].iter().position(|&p| p as usize == s);
                if let Some(at) = at {
                    stops[n_stops] = (l, e.lo + at);
                    n_stops += 1;
                }
            }
        }
        let stops = &stops[..n_stops];
        // levels of up to 1, 2 and 3 codes, each only for the windows the next one reads
        let (mut t1, mut t2, mut t3) = ([0u8; 2048], [0u8; 2048], [0u8; 2048]);
        let b = STRIDE_BITS as usize;
        for w in min_len..=b.saturating_sub(3 * min_len) {
            level(&mut t1[1 << w..2 << w], w, min_len, &by_len, stops, &[]);
        }
        for w in min_len..=b.saturating_sub(2 * min_len) {
            level(&mut t2[1 << w..2 << w], w, min_len, &by_len, stops, &t1);
        }
        for w in min_len..=(b - min_len) {
            level(&mut t3[1 << w..2 << w], w, min_len, &by_len, stops, &t2);
        }
        level(&mut self.stride, b, min_len, &by_len, stops, &t3);
    }

    /// The definition, a window at a time (the check of `build_stride`)
    pub(crate) fn stride_by_definition(&self, w: usize) -> u8 {
        let (mut bits, mut n) = (0u32, 0u32);
        while n < 4 && bits < STRIDE_BITS {
            let e = self.h.lut[((w << bits) & (STRIDE_LEN - 1)) >> (STRIDE_BITS - LUT_BITS)];
            if e >> 30 == 0 {
                break;
            }
            let l = self.h.sym_len[((e >> 6) & 0xff) as usize] as u32;
            if bits + l > STRIDE_BITS {
                break;
            }
            bits += l;
            n += 1;
        }
        if n == 0 { 0 } else { (bits | (n - 1) << 6) as u8 }
    }
}
