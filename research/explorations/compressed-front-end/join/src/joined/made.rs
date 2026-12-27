//! Blocks made bit by bit: inputs that broke an earlier form of these kernels, and those that meet the bounds with nothing to spare.
use super::quick::Quick;
use super::tests::{on, read_back, same, shipped, Rng};
use super::tree::{Build, Tree, SUB};
use super::{Front, Job, LANES};
use crate::block::{CompactSymbols, SymBuf};
use crate::runs::ranks::{self, Ranks};

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    n: usize,
}

impl Bits {
    fn push(&mut self, v: u64, n: u32) {
        for i in (0..n).rev() {
            if self.n % 8 == 0 {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().unwrap() |= ((v >> i & 1) as u8) << (7 - self.n % 8);
            self.n += 1;
        }
    }

    /// The bytes and 64 zero bytes
    fn done(mut self) -> Vec<u8> {
        self.bytes.resize(self.bytes.len() + 64, 0);
        self.bytes
    }

    /// A block's header up to its selectors
    fn head(random: u64, p: u64, used: &[u8], tables: usize, selectors: usize) -> Bits {
        let mut b = Bits::default();
        b.push(0x3141_5926_5359, 48);
        b.push(7, 32);
        b.push(random, 1);
        b.push(p, 24);
        let mut rows = [0u16; 16];
        used.iter().for_each(|&b| rows[usize::from(b >> 4)] |= 0x8000 >> (b & 15));
        b.push(rows.iter().fold(0, |v, r| v << 1 | u64::from(*r != 0)), 16);
        rows.iter().filter(|r| **r != 0).for_each(|r| b.push((*r).into(), 16));
        b.push(tables as u64, 3);
        b.push(selectors as u64, 15);
        b
    }

    /// One table's lengths
    fn lengths(&mut self, lens: &[u8]) {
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

fn codes(lens: &[u8]) -> Vec<u32> {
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
fn balanced(alpha: usize) -> Vec<u8> {
    let k = alpha.next_power_of_two();
    (0..alpha).map(|s| k.trailing_zeros() as u8 - u8::from(s < k - alpha)).collect()
}

/// A block of `syms` and the end, with the same lengths in both tables and `more` selectors than it needs
fn block(used: &[u8], lens: &[u8], syms: &[u16], more: usize) -> Vec<u8> {
    let selectors = (syms.len() + 1).div_ceil(50) + more;
    let mut b = Bits::head(0, 0, used, 2, selectors);
    (0..selectors).for_each(|_| b.push(0, 1));
    (0..2).for_each(|_| b.lengths(lens));
    let c = codes(lens);
    for s in syms.iter().map(|s| usize::from(*s)).chain([lens.len() - 1]) {
        b.push(c[s].into(), lens[s].into());
    }
    b.done()
}

const XYZ: [u8; 3] = *b"xyz";

fn all() -> Vec<u8> {
    (0..=255).collect()
}

/// `b` alone and beside a sound block, in buffers that hold what sound blocks left. How often it was taken
fn holds(front: &mut Front, pool: &mut Vec<SymBuf>, what: &str, b: &[u8]) -> usize {
    let good = block(&XYZ, &balanced(5), &[2, 3].repeat(700), 0);
    let mut taken = 0;
    for set in [&[&good[..]][..], &[b], &[b, &good], &[&good, b], &[b, b]] {
        if set.len() > LANES {
            continue;
        }
        let jobs: Vec<_> = set.iter().map(|d| Job { data: d, bit: 0, until: d.len() as u64 * 8, level: 9 }).collect();
        let got = front.read(&jobs, pool);
        for (g, d) in got.iter().zip(set) {
            let took = same(g, &shipped(d, 0, 9), what);
            assert!(took || !std::ptr::eq(*d, &good[..]), "{what}: the sound block beside it was not taken");
            taken += usize::from(took && !std::ptr::eq(*d, &good[..]));
        }
        pool.extend(got.into_iter().flatten().map(|g| g.0.syms));
        assert!(pool.len() <= LANES, "{what}: a buffer lost or made");
    }
    taken
}

/// 28 steps up from a length of 20 fill the 56 bits that the reader of lengths has. It took 57
#[test]
fn lengths_that_fill_the_register() {
    let Some(k) = on() else { return };
    let (mut front, mut pool) = (Front::new(k).expect("able"), Vec::new());
    for lead in 0..8 {
        for turns in (0..32).chain([55, 56, 57, 84, 1000]) {
            for step in [0, 2, 3] {
                let mut b = Bits::head(0, 0, &[0], 2, 8 + lead);
                (0..8 + lead).for_each(|_| b.push(0, 1));
                b.push(20, 5);
                (0..turns).for_each(|k| b.push(if step == 0 { 2 | k & 1 } else { step }, 2));
                b.push(0, 1);
                holds(&mut front, &mut pool, &format!("{turns} steps of kind {step} after {lead} bits"), &b.done());
            }
        }
    }
}

#[test]
fn bad_headers_beside_sound_blocks() {
    let Some(k) = on() else { return };
    let (mut front, mut pool) = (Front::new(k).expect("able"), Vec::new());
    let mut bad = vec![
        ("randomised", Bits::head(1, 0, &XYZ, 2, 1)),
        ("a row past the block's", Bits::head(0, 900_011, &XYZ, 2, 1)),
        ("no bytes", Bits::head(0, 0, &[], 2, 1)),
        ("one table", Bits::head(0, 0, &XYZ, 1, 1)),
        ("seven tables", Bits::head(0, 0, &XYZ, 7, 1)),
        ("no selector", Bits::head(0, 0, &XYZ, 2, 0)),
    ];
    for (what, ones) in [("a selector of 2 for 2 tables", 2), ("a selector without end", 60)] {
        let mut b = Bits::head(0, 0, &XYZ, 2, 1);
        b.push((1 << ones) - 1, ones);
        bad.push((what, b));
    }
    for (what, l) in [("a length of 0", 0), ("a length of 21", 21), ("a length of 31", 31)] {
        let mut b = Bits::head(0, 0, &XYZ, 2, 1);
        b.push(0, 1);
        b.push(l, 5);
        bad.push((what, b));
    }
    for (what, b) in bad {
        assert_eq!(holds(&mut front, &mut pool, what, &b.done()), 0, "{what}");
    }
    let syms = [2, 3].repeat(60);
    for more in [0, 17_998, 17_999, 18_000, 18_001, 18_050] {
        holds(&mut front, &mut pool, &format!("{more} selectors more"), &block(&XYZ, &balanced(5), &syms, more));
    }
    let whole = block(&XYZ, &balanced(5), &syms, 0);
    for n in 0..whole.len() {
        holds(&mut front, &mut pool, &format!("{n} bytes"), &whole[..n]);
    }
}

/// The list of runs has an entry for each selector that the header names and the block may use, and one more, which is the end mark's when every selector begins a
/// run: so in a new list, by both readers of selectors, with an end of block and without one. And it has no more, whatever the header asks for
#[test]
fn a_list_as_long_as_the_block_may_ask() {
    let Some(k) = on() else { return };
    let lens = balanced(5);
    let c = codes(&lens);
    for sels in [1, 2, 57, 100, 101, 1_999, 2_000, 2_001, 2_002, 2_003, 18_000, 18_001, 18_002, 18_003, 32_767] {
        for (level, end, room) in [(1, false, 0), (1, true, 40_000), (9, false, 0), (9, false, 40_000), (9, true, 0)] {
            let mut b = Bits::head(0, 0, &XYZ, 2, sels);
            (0..sels).for_each(|i| b.push([0, 0b10][usize::from(i > 0)], 1 + u32::from(i > 0)));
            (0..2).for_each(|_| b.lengths(&lens));
            let n = sels.min(18_002) * 50 - usize::from(end);
            (0..n).for_each(|i| b.push(c[1 + i % 3].into(), lens[1 + i % 3].into()));
            if end {
                b.push(c[4].into(), lens[4].into());
            }
            let mut d = b.bytes;
            d.resize(d.len() + room, 0);
            let want = shipped(&d, 0, level);
            assert_eq!(want.is_some(), end);
            // the next candidate at the input's end, or so near that the block may have 100 groups
            for until in [d.len() * 8, 5_000] {
                let most = (100_000 * level as usize + 1).min(until).div_ceil(50);
                for jobs in [1, LANES] {
                    let what = format!("{sels} selectors, level {level}, {end}, {room}, up to {until}, {jobs}");
                    let mut front = Front::new(k).expect("able");
                    let job = Job { data: &d, bit: 0, until: until as u64, level };
                    for g in &front.read(&[job; LANES][..jobs], &mut Vec::new())[..jobs] {
                        assert_eq!(same(g, &want, &what), end && sels.min(18_002) <= most, "{what}");
                        assert!(g.iter().all(|g| g.0.syms.bytes.capacity() <= sels * 50 + 4), "{what}: symbols");
                    }
                    assert!(front.listed() <= sels.min(most) + 1, "{what}: {} runs", front.listed());
                }
            }
            // the header alone: the slow reader of selectors
            let d = &d[..(13 + 4 + 3 + sels / 4 + 12).min(d.len())];
            let job = Job { data: d, bit: 0, until: d.len() as u64 * 8, level };
            assert!(Front::new(k).expect("able").read(&[job], &mut Vec::new())[0].is_none(), "{sels}: a header alone");
        }
    }
}

/// The driver gives no block with a symbol 256 to the lanes, which take one all the same
#[test]
fn symbol_256_about_a_groups_ends() {
    let Some(k) = on() else { return };
    let (mut front, mut pool) = (Front::new(k).expect("able"), Vec::new());
    for at in [0, 1, 48, 49, 50, 99, 100, 149] {
        for len in [at + 1, at + 10] {
            let mut syms: Vec<u16> = (0..len as u16).collect();
            syms[at] = 256;
            let took = holds(&mut front, &mut pool, &format!("256 at {at} of {len}"), &block(&all(), &balanced(258), &syms, 0));
            assert!(took > 0, "256 at {at} of {len}");
        }
    }
}

/// Runs of 50 symbols that end in a code of 17 bits, and begin with codes of ten bits that differ in the last one. A run's end reads the register again, with
/// 63 - k bits for certain, k at most 7 before the long code: with 17 more there are 39, and four lookups want 40. With a refill from
/// 18 bits on in place of 17 this fails
#[test]
fn the_last_bit_of_the_register() {
    let Some(k) = on() else { return };
    let (mut front, mut pool) = (Front::new(k).expect("able"), Vec::new());
    let lens: Vec<u8> = (0..258).map(|s| if s < 127 { 7 } else if s < 134 { 10 } else { 17 }).collect();
    let c = codes(&lens);
    let mut g = Rng(0xcfe0_0011);
    for case in 0..24 {
        let mut b = Bits::head(0, 0, &all(), 2, 61);
        // (the tables are the same, and the selectors take turns: every group is a run)
        b.push(0, 1);
        (0..60).for_each(|_| b.push(0b10, 2));
        (0..2).for_each(|_| b.lengths(&lens));
        let mut put = |s: usize| b.push(c[s].into(), lens[s].into());
        for _ in 0..60 {
            let ten = 4 + g.below(4);
            (0..ten).for_each(|_| put(127 + g.below(7)));
            (0..49 - ten).for_each(|_| put(if g.below(8) == 0 { 127 + g.below(7) } else { g.below(127) }));
            put(134 + g.below(122));
        }
        put(257);
        assert!(holds(&mut front, &mut pool, &format!("tight block {case}"), &b.done()) > 0, "{case}");
    }
}

/// 258 lengths that want the most second-level cells there are, 2,294: every root pattern but the last is full, and has as few codes as its depth lets it
#[test]
fn the_table_with_the_most_cells() {
    if on().is_none() {
        return;
    }
    let mut l: Vec<u8> = Vec::new();
    for (from, to) in [(1, 1), (1, 2), (2, 4), (4, 5), (5, 6), (6, 7), (7, 10)] {
        l.extend(std::iter::repeat(10 + from).take((1 << from) - 1));
        l.extend((from + 1..=to).map(|d| 10 + d).chain([10 + to]));
    }
    l.push(20);
    assert_eq!(l.len(), 258);
    let mut t = Box::<Tree>::default();
    Quick::default().build(&l, &mut t);
    let far = t.root.iter().filter(|e| **e & 255 == 0).map(|e| ((e >> 16) as usize, 1usize << (64 - (e >> 8 & 255))));
    let cells = far.filter(|x| x.0 >= 4).inspect(|x| assert!(x.0 + x.1 <= SUB)).map(|x| x.1).sum::<usize>();
    assert_eq!(cells, 2294);
    let c = codes(&l);
    for (s, (&c, &l)) in c.iter().zip(&l).enumerate() {
        assert_eq!(t.walk(c << (20 - l)), Some((s as u16, l.into())));
    }
}

/// What `ranks::admits` refuses never reaches the dense front, whose memory safety rests on that. An earlier form of it, asked alone, read the stand-ins of
/// symbol 256 as ranks and went out of its lists where a byte stood in the alphabet twice
#[test]
fn what_is_not_admitted_is_left_alone() {
    let Some(k) = on() else { return };
    let mut front = Front::new(k).expect("able");
    let turns = |n: usize, run: usize| -> Vec<u8> {
        (0..n).flat_map(|i| std::iter::once(2 + (i & 1) as u8).chain(std::iter::repeat(0).take(run))).collect()
    };
    let block = |bytes: Vec<u8>, seq: &[u8], max_len| CompactSymbols {
        syms: SymBuf { bytes, pos256: Vec::new() },
        eob: seq.len() as u16 + 1,
        seq_to_unseq: std::array::from_fn(|i| seq.get(i).copied().unwrap_or(0)),
        orig_ptr: 0,
        crc: 0,
        max_len,
    };
    let mut wide = block(turns(20_000, 5), &all(), 900_000);
    wide.syms.bytes[60] = 255;
    wide.syms.pos256.push(60);
    // strips at the most there may be, and one more, that is the last run or is not
    let most = (1 << 16) / 3 - 1;
    let and = |n, last: usize| [turns(n, 5), vec![2; last]].concat();
    for (what, admitted, taken, s) in [
        ("sound", true, true, block(turns(20_000, 5), b"abc", 900_000)),
        ("a byte twice", false, false, block(turns(20_000, 5), b"aab", 900_000)),
        ("a symbol 256", false, false, wide),
        ("too many symbols", false, false, block([turns(750, 3), turns(251, 4)].concat(), b"abc", 10_016)),
        ("no rows", false, false, block(turns(100, 4), b"abc", 0)),
        ("the most strips", true, true, block(and(most, 1), b"abc", 900_000)),
        ("one more, itself last", true, true, block(and(most + 1, 0), b"abc", 900_000)),
        ("one more", true, false, block(and(most + 1, 1), b"abc", 900_000)),
    ] {
        assert_eq!(ranks::admits(&s, k), admitted, "{what}");
        let (mut a, mut b, mut x, mut y) = (Ranks::default(), Ranks::default(), Vec::new(), Vec::new());
        let rows = front.front(&s, &mut a, &mut x, k);
        assert_eq!(rows, ranks::try_front(&s, &mut b, &mut y, k, false), "{what}");
        assert_eq!(rows.is_some(), taken, "{what}");
        assert!(!taken || read_back(&a, &x) == read_back(&b, &y), "{what}");
    }
}
