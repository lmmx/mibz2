//! Blocks made bit by bit, legal and not, for `tests/` and for `src/main.rs`, which writes them out as files for whole decoders.
//!
//! `Bits`, `codes`, `balanced` and the first form of most inputs come from the branch research/cfe-diff-oracle-counterexamples at ae9250dd
//! (`twin/src/lib.rs`), the deepest table from research/cfe-tables-kraft-headers at 89836189. There the tests say that the faults are present, as
//! they were at 7b5b542af; here they say that they are gone.
use cfe_lanes::{Block, Decoder};
use cfe_tables_with_lanes::Quick;
use mibz2::cfe::{Stage, Syms};

pub const NARROW_STRIPS: usize = (1 << 16) / 3 - 1;
const MAGIC: u64 = 0x3141_5926_5359;

#[derive(Default, Clone)]
pub struct Bits {
    bytes: Vec<u8>,
    n: usize,
}

impl Bits {
    pub fn push(&mut self, v: u64, n: u32) {
        for i in (0..n).rev() {
            if self.n % 8 == 0 {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().unwrap() |= ((v >> i & 1) as u8) << (7 - self.n % 8);
            self.n += 1;
        }
    }
    pub fn len(&self) -> usize {
        self.n
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    /// The bytes and `pad` zero bytes
    pub fn done(mut self, pad: usize) -> Vec<u8> {
        self.bytes.resize(self.bytes.len() + pad, 0);
        self.bytes
    }

    /// A block's header up to its selectors
    pub fn head(&mut self, crc: u32, randomised: bool, p: u32, used: &[u8], tables: usize, selectors: usize) {
        self.push(MAGIC, 48);
        self.push(crc.into(), 32);
        self.push(randomised.into(), 1);
        self.push(p.into(), 24);
        let mut rows = [0u16; 16];
        used.iter().for_each(|&b| rows[usize::from(b >> 4)] |= 0x8000 >> (b & 15));
        self.push(rows.iter().enumerate().map(|(k, r)| u64::from(*r != 0) << (15 - k)).sum(), 16);
        rows.iter().filter(|r| **r != 0).for_each(|r| self.push((*r).into(), 16));
        self.push(tables as u64, 3);
        self.push(selectors as u64, 15);
    }

    /// One table's lengths
    pub fn lengths(&mut self, lens: &[u8]) {
        let mut at = lens[0];
        self.push(at.into(), 5);
        for &l in lens {
            while at != l {
                self.push(if at < l { 0b10 } else { 0b11 }, 2);
                at = if at < l { at + 1 } else { at - 1 };
            }
            self.push(0, 1);
        }
    }
}

/// xorshift64
pub struct Rng(pub u64);
impl Rng {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// Each symbol's code
pub fn codes(lens: &[u8]) -> Vec<u32> {
    let (mut out, mut code) = (vec![0; lens.len()], 0);
    for l in 1..=20 {
        for (o, _) in out.iter_mut().zip(lens).filter(|x| *x.1 == l) {
            *o = code;
            code += 1;
        }
        code <<= 1;
    }
    out
}

/// Lengths that differ by one at most
pub fn balanced(alpha: usize) -> Vec<u8> {
    let k = alpha.next_power_of_two();
    (0..alpha).map(|s| k.trailing_zeros() as u8 - u8::from(s < k - alpha)).collect()
}

/// A whole block of `syms` and the end of block, by one set of lengths in every table, each selector the first
pub fn block(used: &[u8], lens: &[u8], syms: &[u16], p: u32, tables: usize, more: usize) -> Bits {
    assert_eq!(lens.len(), used.len() + 2);
    let selectors = (syms.len() + 1).div_ceil(50) + more;
    let mut b = Bits::default();
    b.head(0, false, p, used, tables, selectors);
    (0..selectors).for_each(|_| b.push(0, 1));
    (0..tables).for_each(|_| b.lengths(lens));
    let c = codes(lens);
    for s in syms.iter().map(|s| usize::from(*s)).chain([lens.len() - 1]) {
        b.push(c[s].into(), lens[s].into());
    }
    b
}

/// A block whose first table's first length begins at 20 and takes `turns` steps: up (`step` 2), down (3) or by turns (0), with `lead` more selectors
/// before. The table has three symbols only, so the reader is in its last loop. With `lead` = 0, 28 steps up fill the 56 bits it has: it skipped 57.
pub fn steps(lead: usize, turns: usize, step: u64) -> Vec<u8> {
    let mut b = Bits::default();
    b.head(0, false, 0, &[0], 2, 8 + lead);
    (0..8 + lead).for_each(|_| b.push(0, 1));
    b.push(20, 5);
    (0..turns).for_each(|k| b.push(if step == 0 { 2 | k as u64 & 1 } else { step }, 2));
    b.push(0, 1);
    b.done(64)
}

/// Lengths for `values` byte values, 256 or 255, that take the most second-level cells there are: 2,294 for 256, 2,292 for 255. Each root pattern but the last
/// is full: it begins with as many codes `from` bits below it as it can, the last of which is split down to `to` bits. The last pattern has codes of 20 bits,
/// one or two. (No lane reads a block of all 256 values in the pool, which gives those to the shipped reader)
pub fn deepest(values: usize) -> Vec<u8> {
    let roots = [(1u8, 1), (1, 2), (2, 4), (4, 5), (5, 6), (6, 7), (7, 10)];
    let mut l = vec![];
    for (from, to) in &roots[usize::from(values == 255)..] {
        // a full root: codes of `from` bits but for one, which is split down to `to`
        l.extend(std::iter::repeat_n(10 + from, (1 << from) - 1));
        l.extend((from + 1..=*to).map(|d| 10 + d));
        l.push(10 + to);
    }
    l.resize(values + 2, 20);
    l
}

/// A block whose lookups use up the bit register. Every run is of 50 symbols and ends in a code of 17 bits; the next begins with codes of ten bits that differ in
/// the last one. A run's end reads the register again, with 63 - k bits for certain, where k was at most 7 before the long code: with 17 more there
/// are 39, and four lookups want 40. So the loop refills from 17 bits on. (Within a run the long code leaves 47, and no block would tell)
pub fn tight(g: &mut Rng, values: usize, groups: usize) -> Vec<u8> {
    let used: Vec<u8> = (0..=255).take(values).collect();
    // 127/128 by codes of seven bits, 7/1024 of ten, the last root pattern with codes of 17
    let lens: Vec<u8> = (0..values + 2).map(|s| if s < 127 { 7 } else if s < 134 { 10 } else { 17 }).collect();
    let c = codes(&lens);
    let mut b = Bits::default();
    b.head(0, false, 0, &used, 2, groups + 1);
    // (the tables are the same; the selectors take turns, so that every group is a run)
    b.push(0, 1);
    (0..groups).for_each(|_| b.push(0b10, 2));
    (0..2).for_each(|_| b.lengths(&lens));
    let mut put = |s: usize| b.push(c[s].into(), lens[s].into());
    for _ in 0..groups {
        let ten = 4 + g.below(4);
        (0..ten).for_each(|_| put(127 + g.below(7)));
        (0..49 - ten).for_each(|_| put(if g.below(8) == 0 { 127 + g.below(7) } else { g.below(127) }));
        put(134 + g.below(values - 134));
    }
    put(values + 1);
    b.done(64)
}

/// The lanes' stage against the shipped one, `n` blocks in one loop; what differs
pub fn lanes(d: &mut Decoder<Quick>, room: &mut [Block], blocks: &[&[u8]]) -> Option<String> {
    let mut s = Stage::default();
    let mut wrong = None;
    let mut seen = 0;
    d.each(9, room, blocks.iter().map(|b| (*b, 0)), |k, b| {
        seen += 1;
        if let Some(e) = cfe_lanes::differ(b, &s.read(blocks[k], 0, 9)) {
            wrong.get_or_insert(format!("block {k}: {e}"));
        }
        if b.head.is_none() && !(b.bytes.is_empty() && b.pos256.is_empty()) {
            wrong.get_or_insert(format!("block {k} was refused, and holds {} symbols of another", b.bytes.len()));
        }
    });
    assert_eq!(seen, blocks.len());
    wrong
}

/// The dense front against the shipped one: whether each takes the block, and what differs
pub fn front(s: &Syms) -> (bool, bool, Option<String>) {
    use cfe_kern::Front;
    let (mut a, mut b) = (mibz2::cfe::Shipped::default(), cfe_kern::dense::Dense::default());
    let (x, y) = (a.front(s), b.front(s));
    (x, y, (x && y).then(|| cfe_kern::differ(&a.canon(), &b.canon())).flatten())
}
