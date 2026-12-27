//! One Huffman table as the lanes read it, and a plain builder written from the format's definition.
//!
//! The interface for a faster builder is `Build`: code lengths in, a `Tree` out. The lanes read `root`, `len`
//! and `sub`; `end`, `end_len` and `alpha` are read only by `Tree::walk`, for a block's last symbols.

/// Bits a root lookup takes
pub const ROOT: u32 = 10;
pub const MAX_ALPHA: usize = 258;
/// Second-level entries: 4 that are fixed; those of the codes over ten bits, at most the alphabet and 2,036, so 2,294 (a root whose codes go
/// down to `10 + d` bits has `2^d` entries and at least `d + 1` codes, but for the last one, and no root is shallower than the one before it); and 64
/// that the fast builder may write past them. It also stops there if there were more: the block would then be read the shipped way.
pub const SUB: usize = 4 + 2294 + 64;
/// Symbols and bits of a root or second-level entry's low byte: `bits | symbols << COUNT`
pub const COUNT: u32 = 6;
/// Second-level entries 0 and 1, both 0: where a root entry leads that is for the caller
const LEAVE: u32 = 0;
/// Second-level entries 2 and 3: symbol 256, where its code has ten bits or fewer
const WIDE: u32 = 2;
/// `Tree::end` where no code ends a block
pub const NO_END: u32 = !0;

/// Layout (used by the assembly): `root` at 0, `len` at 4096, `sub` at 4352. Size a multiple of 256.
///
/// * Root entry with symbols: byte 0 = bits used (1..=10) | symbols (1..=3) << 6; the symbols from byte 1 up, so that the 4 bytes from byte 1 on
///   are what a store writes. Bytes without a symbol may hold anything (here 0). None is the end of block or symbol 256.
/// * Exceptional root entry: `64 - d | at << 8` above a byte 0 that is 0 (1 <= d <= 10):
///   the next `d` bits after the root's ten pick one of the `2^d` entries from `sub[at]` on.
/// * `sub` entry: byte 0 = bits used (11..=20) | 1 << 6, byte 1 the symbol; or byte 0 = 0, and then byte 1 = symbol 256's bits
///   (1..=20), or 0 at the end of block and where there is no code: whoever meets that asks `walk`.
/// * `sub[0]` and `sub[1]` are 0; `sub[2]` and `sub[3]` are symbol 256's entry, if it has a code of ten bits or fewer.
#[repr(C, align(256))]
pub struct Tree {
    pub root: [u32; 1 << ROOT],
    /// each symbol's code length (0 for symbols the alphabet has not)
    pub len: [u8; 256],
    pub sub: [u16; SUB],
    /// the end of block's code, or what no code is where a set of too many lengths has lost it; and its length
    pub end: u32,
    pub end_len: u32,
    pub alpha: u32,
    /// whether a selector names the table (the header reader's)
    pub used: u8,
}

pub const LEN_AT: usize = std::mem::offset_of!(Tree, len);
pub const SUB_AT: usize = std::mem::offset_of!(Tree, sub);
pub const USED_AT: usize = std::mem::offset_of!(Tree, used);
pub const TREE: usize = std::mem::size_of::<Tree>();

/// The exceptional entry for `2^d` second-level entries from `at` on
pub const fn far(d: u32, at: u32) -> u32 {
    (64 - d | at << 8) << 8
}

/// The root entry of the end of block's code (ten bits or fewer), and of no code
pub const STUCK: u32 = far(1, LEAVE);

/// The byte order of a builder that is not `STRAIGHT`, and back: bytes 1 to 3 of every root entry in reverse
#[target_feature(enable = "avx,avx2")]
pub fn turn(root: &mut [u32; 1 << ROOT]) {
    use std::arch::x86_64::*;
    let order = _mm256_broadcastsi128_si256(_mm_setr_epi8(0, 3, 2, 1, 4, 7, 6, 5, 8, 11, 10, 9, 12, 15, 14, 13));
    for eight in root.as_chunks_mut::<8>().0 {
        let p = eight.as_mut_ptr().cast::<__m256i>();
        // SAFETY: eight entries of 4 bytes, not aligned as far as these say
        unsafe { _mm256_storeu_si256(p, _mm256_shuffle_epi8(_mm256_loadu_si256(p), order)) };
    }
}

impl Default for Tree {
    /// A table without a code: every lookup leaves the loop
    fn default() -> Tree {
        Tree { root: [STUCK; 1 << ROOT], len: [0; 256], sub: [0; SUB], end: NO_END, end_len: 1, alpha: 0, used: 0 }
    }
}

/// Code lengths in (one a symbol, `3..=258` symbols, each `1..=20`, the last the end of block), a table out.
///
/// Whatever `t` held before must not matter. `used` is not the builder's.
///
/// # Safety
/// The loops trust a table, so `root` and `sub` must be as `Tree` says for every index: a root entry with symbols uses at most 10 bits
/// and holds at most 3; an exceptional one has `1 <= d <= 10` and `at + 2^d <= SUB`; a `sub` entry uses at most 20 bits; and `len`
/// gives each literal that a root entry holds the bits it took there. `src/check.rs` tests a builder by what the lanes make of its tables only.
pub unsafe trait Build {
    /// Whether `build` leaves root entries as `Tree` says. If not, it leaves bytes 1 to 3 of each in reverse, which is how the first form of
    /// these loops read them, and whoever calls it must `turn` them: a pass over 4 KiB a table, 0.8 thousand cycles a block by the model.
    /// `Plain` is such a one, `../tables/with-lanes` is not, so the checks take both ways.
    const STRAIGHT: bool = false;
    fn build(&mut self, lens: &[u8], t: &mut Tree);
}

impl Tree {
    /// The symbol whose code starts `bits` (20 bits, first bit highest) and its length: what the loops read, one symbol at a time. They mark
    /// the end of block and bits that start no code alike, so the end's code is kept beside them.
    #[inline]
    pub fn walk(&self, bits: u32) -> Option<(u16, u32)> {
        let e = self.root[(bits >> 10) as usize];
        if e & 255 != 0 {
            let s = e >> 8 & 255;
            return Some((s as u16, self.len[s as usize].into()));
        }
        let c = u32::from(self.sub[((e >> 16) + ((bits & 1023) >> ((e >> 8 & 255) - 54))) as usize]);
        match (c & 63, c >> 8) {
            (0, 0) => (bits >> (20 - self.end_len) == self.end).then_some((self.alpha as u16 - 1, self.end_len)),
            (0, l) => Some((256, l)),
            (l, s) => Some((s as u16, l)),
        }
    }
}

/// libbzip2's three arrays (`huffman.c`, `BZ2_hbCreateDecodeTables`)
pub struct Canon {
    pub limit: [i32; 24],
    base: [i32; 24],
    perm: [u16; MAX_ALPHA],
    min: u32,
    alpha: u32,
}

impl Canon {
    /// The symbol whose code starts `bits` (20 bits, first bit highest) and its length
    pub fn walk(&self, bits: u32) -> Option<(u16, u32)> {
        (self.min..=20).find(|&l| (bits >> (20 - l)) as i32 <= self.limit[l as usize]).and_then(|l| {
            let i = (bits >> (20 - l)) as i32 - self.base[l as usize];
            (0..self.alpha as i32).contains(&i).then(|| (self.perm[i as usize], l))
        })
    }

    /// The arrays, and the longest length
    pub fn new(lens: &[u8]) -> (Canon, u32) {
        let (min, max) = (*lens.iter().min().unwrap() as usize, *lens.iter().max().unwrap() as usize);
        assert!(min >= 1 && max <= 20 && (3..=MAX_ALPHA).contains(&lens.len()));
        let mut t = Canon { limit: [-1; 24], base: [0; 24], perm: [0; MAX_ALPHA], min: min as u32, alpha: lens.len() as u32 };
        let mut k = 0;
        for l in min..=max {
            for (s, _) in lens.iter().enumerate().filter(|x| usize::from(*x.1) == l) {
                t.perm[k] = s as u16;
                k += 1;
            }
        }
        let (mut code, mut before) = (0i32, 0i32);
        for l in min..=max {
            let n = lens.iter().filter(|&&x| usize::from(x) == l).count() as i32;
            // codes `code .. code + n` are the symbols `before .. before + n` of `perm`
            t.base[l] = code - before;
            t.limit[l] = code + n - 1;
            code = (code + n) * 2;
            before += n;
        }
        (t, max as u32)
    }
}

/// The slow builder: each entry decoded on its own by `walk`
#[derive(Default)]
pub struct Plain;

// SAFETY: every entry is written, from `walk`; `used` stays within `SUB` (see there); `len` is the lengths themselves
unsafe impl Build for Plain {
    fn build(&mut self, lens: &[u8], t: &mut Tree) {
        let (c, max) = Canon::new(lens);
        let end = lens.len() as u16 - 1;
        t.len.fill(0);
        let n = lens.len().min(256);
        t.len[..n].copy_from_slice(&lens[..n]);
        // (the end is the last code of its length)
        let l = u32::from(lens[usize::from(end)]);
        let code = c.limit[l as usize] as u32;
        let has = code < 1 << l && c.walk(code << (20 - l)) == Some((end, l));
        (t.end, t.end_len, t.alpha) = (if has { code } else { NO_END }, l, lens.len() as u32);
        // the code at the top of a 10-bit window, if it is whole and a literal
        let one: Vec<Option<(u16, u32)>> = (0..1u32 << ROOT)
            .map(|w| c.walk(w << 10).filter(|&(_, l)| l <= ROOT))
            .collect();
        let mut used = 4;
        (t.sub[0], t.sub[1]) = (0, 0);
        for w in 0..1usize << ROOT {
            if one[w].is_none() && (ROOT + 1..=max).any(|l| under(&c, w, l)) {
                let d = (ROOT + 1..=max).rev().find(|&l| under(&c, w, l)).unwrap() - ROOT;
                t.root[w] = far(d, used as u32);
                for x in 0..1usize << d {
                    t.sub[used + x] = match c.walk(((w << d | x) as u32) << (10 - d)) {
                        Some((s, l)) if l <= ROOT + d && s != end => if s < 256 { s << 8 | (l as u16) | 1 << COUNT } else { (l as u16) << 8 },
                        _ => 0,
                    };
                }
                used += 1 << d;
                continue;
            }
            let (mut e, mut bits, mut n) = (0u32, 0u32, 0u32);
            while n < 3 {
                match one[(w << bits) & ((1 << ROOT) - 1)] {
                    Some((s, l)) if bits + l <= ROOT && s < 256 && s != end => {
                        e |= u32::from(s) << (8 * n + 8);
                        bits += l;
                        n += 1;
                    }
                    _ => break,
                }
            }
            t.root[w] = match one[w] {
                _ if n > 0 => e | bits | n << COUNT,
                Some((256, l)) if end > 256 => {
                    (t.sub[2], t.sub[3]) = ((l as u16) << 8, (l as u16) << 8);
                    far(1, WIDE)
                }
                _ => STUCK,
            };
        }
        // (the order of a builder that is not `STRAIGHT`)
        t.root.iter_mut().for_each(|e| *e = *e & 255 | (*e & !255).swap_bytes() << 8);
    }
}

/// Whether a code of `l > 10` bits starts with the root index `w`
fn under(t: &Canon, w: usize, l: u32) -> bool {
    let d = l - ROOT;
    // the codes of `l` bits that `walk` reaches are `2 * (limit[l - 1] + 1) ..= limit[l]`; `limit` is -1 where there is none
    let first = (t.min..l).map(|k| (i64::from(t.limit[k as usize]) + 1) << (l - k)).max().unwrap_or(0);
    let last = i64::from(t.limit[l as usize]).min((1 << l) - 1);
    let (a, b) = ((w as i64) << d, ((w as i64 + 1) << d) - 1);
    first.max(a) <= last.min(b)
}
