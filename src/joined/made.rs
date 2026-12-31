//! Blocks made bit by bit: inputs that broke an earlier form of these kernels, and those that meet the bounds with nothing to spare.
use super::head::{self, room, TABLES};
use super::quick::Quick;
use super::tests::{alone, buffer, on, read_back, same, shipped, Rng};
use super::tree::{Build, Tree, SUB};
use super::{Front, Job};
use crate::block::{CompactSymbols, SymBuf};
use crate::runs::ranks::{self, Ranks};

#[derive(Default)]
pub(super) struct Bits {
    pub(super) bytes: Vec<u8>,
    n: usize,
}

impl Bits {
    pub(super) fn push(&mut self, v: u64, n: u32) {
        for i in (0..n).rev() {
            if self.n % 8 == 0 {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().unwrap() |= ((v >> i & 1) as u8) << (7 - self.n % 8);
            self.n += 1;
        }
    }

    /// The bytes and 64 zero bytes
    pub(super) fn done(mut self) -> Vec<u8> {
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
        used.iter()
            .for_each(|&b| rows[usize::from(b >> 4)] |= 0x8000 >> (b & 15));
        b.push(rows.iter().fold(0, |v, r| v << 1 | u64::from(*r != 0)), 16);
        rows.iter()
            .filter(|r| **r != 0)
            .for_each(|r| b.push((*r).into(), 16));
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

pub(super) fn codes(lens: &[u8]) -> Vec<u32> {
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
pub(super) fn balanced(alpha: usize) -> Vec<u8> {
    let k = alpha.next_power_of_two();
    (0..alpha)
        .map(|s| k.trailing_zeros() as u8 - u8::from(s < k - alpha))
        .collect()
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

/// A block with the primary row `p`, of `kinds` bytes: `syms` as they are, by groups each with one of `tables` of lengths, `of` its number
pub(super) fn coded(p: u64, kinds: usize, tables: &[Vec<u8>], of: &[usize], syms: &[u16]) -> Bits {
    assert!(syms.len() <= of.len() * 50 && tables.iter().all(|t| t.len() == kinds + 2));
    let used: Vec<u8> = (0..kinds).map(|i| i as u8).collect();
    let mut b = Bits::head(0, p, &used, tables.len(), of.len());
    let mut order: Vec<usize> = (0..tables.len()).collect();
    for &t in of {
        let j = order.iter().position(|&x| x == t).unwrap();
        order[..=j].rotate_right(1);
        b.push((2 << j) - 2, j as u32 + 1);
    }
    tables.iter().for_each(|t| b.lengths(t));
    let c: Vec<_> = tables.iter().map(|t| codes(t)).collect();
    for (i, s) in syms.iter().enumerate() {
        let (t, s) = (of[i / 50], usize::from(*s));
        b.push(c[t][s].into(), tables[t][s].into());
    }
    b
}

const XYZ: [u8; 3] = *b"xyz";

fn all() -> Vec<u8> {
    (0..=255).collect()
}

/// `b` before and after a sound block, in buffers that hold what sound blocks left. How often it was taken
fn holds(front: &mut Front, syms: &mut SymBuf, what: &str, b: &[u8]) -> usize {
    let good = block(&XYZ, &balanced(5), &[2, 3].repeat(700), 0);
    let mut taken = 0;
    for d in [&good[..], b, b, &good] {
        let job = Job {
            data: d,
            bit: 0,
            until: d.len() as u64 * 8,
            level: 9,
        };
        let got = alone(front, job, std::mem::take(syms));
        let took = same(&got, &shipped(d, 0, 9), what);
        let sound = std::ptr::eq(d, &good[..]);
        assert!(took || !sound, "{what}: the sound block was not taken");
        taken += usize::from(took && !sound);
        *syms = buffer(got);
        assert!(syms.bytes.capacity() > 0, "{what}: the buffer is lost");
    }
    taken
}

/// 28 steps up from a length of 20 fill the 56 bits that the reader of lengths has. It took 57
#[test]
fn lengths_that_fill_the_register() {
    let Some(k) = on() else { return };
    let (mut front, mut syms) = (Front::new(k).expect("able"), SymBuf::default());
    for lead in 0..8 {
        for turns in (0..32).chain([55, 56, 57, 84, 1000]) {
            for step in [0, 2, 3] {
                let mut b = Bits::head(0, 0, &[0], 2, 8 + lead);
                (0..8 + lead).for_each(|_| b.push(0, 1));
                b.push(20, 5);
                (0..turns).for_each(|k| b.push(if step == 0 { 2 | k & 1 } else { step }, 2));
                b.push(0, 1);
                holds(
                    &mut front,
                    &mut syms,
                    &format!("{turns} steps of kind {step} after {lead} bits"),
                    &b.done(),
                );
            }
        }
    }
}

/// Lengths that go up and down for long before they end, some of them along 1 or 20, and some one step past
#[test]
fn lengths_that_wander() {
    let Some(k) = on() else { return };
    let (mut front, mut syms) = (Front::new(k).expect("able"), SymBuf::default());
    let mut rng = Rng(0x57e9);
    let mut taken = 0;
    for case in 0..1_500 {
        let mut b = Bits::head(0, 0, &XYZ, 2, 1 + case % 9);
        (0..1 + case % 9).for_each(|_| b.push(0, 1));
        // the lengths of `balanced(5)` in the end, each by a way of its own
        let want = balanced(5);
        let along = [1, 20, 3, 10][rng.below(4)];
        for _ in 0..2 {
            let mut at = i32::from(want[0]);
            b.push(at as u64, 5);
            for &l in &want {
                let mut step = |up: bool| {
                    b.push(if up { 0b10 } else { 0b11 }, 2);
                    if up {
                        1
                    } else {
                        -1
                    }
                };
                if rng.below(3) == 0 {
                    while at != along {
                        at += step(at < along);
                    }
                    for _ in 0..rng.below(200) {
                        let up = rng.below(2) == 0;
                        let next = at + if up { 1 } else { -1 };
                        // once in a while one that must not be
                        if (1..=20).contains(&next) || rng.below(600) == 0 {
                            at += step(up);
                        }
                    }
                }
                while at != i32::from(l) {
                    at += step(at < i32::from(l));
                }
                b.push(0, 1);
            }
        }
        let c = codes(&want);
        for s in [2usize, 3, 4] {
            b.push(c[s].into(), want[s].into());
        }
        taken += usize::from(holds(&mut front, &mut syms, &format!("case {case}"), &b.done()) > 0);
    }
    assert!((500..1_490).contains(&taken), "{taken}");
}

#[test]
fn bad_headers_between_sound_blocks() {
    let Some(k) = on() else { return };
    let (mut front, mut syms) = (Front::new(k).expect("able"), SymBuf::default());
    let mut bad = vec![
        ("randomised", Bits::head(1, 0, &XYZ, 2, 1)),
        ("a row past the block's", Bits::head(0, 900_011, &XYZ, 2, 1)),
        ("no bytes", Bits::head(0, 0, &[], 2, 1)),
        ("one table", Bits::head(0, 0, &XYZ, 1, 1)),
        ("seven tables", Bits::head(0, 0, &XYZ, 7, 1)),
        ("no selector", Bits::head(0, 0, &XYZ, 2, 0)),
    ];
    for (what, ones) in [
        ("a selector of 2 for 2 tables", 2),
        ("a selector without end", 60),
    ] {
        let mut b = Bits::head(0, 0, &XYZ, 2, 1);
        b.push((1 << ones) - 1, ones);
        bad.push((what, b));
    }
    for (what, l) in [
        ("a length of 0", 0),
        ("a length of 21", 21),
        ("a length of 31", 31),
    ] {
        let mut b = Bits::head(0, 0, &XYZ, 2, 1);
        b.push(0, 1);
        b.push(l, 5);
        bad.push((what, b));
    }
    for (what, b) in bad {
        assert_eq!(holds(&mut front, &mut syms, what, &b.done()), 0, "{what}");
    }
    let turns = [2, 3].repeat(60);
    for more in [0, 17_998, 17_999, 18_000, 18_001, 18_050] {
        holds(
            &mut front,
            &mut syms,
            &format!("{more} selectors more"),
            &block(&XYZ, &balanced(5), &turns, more),
        );
    }
    let whole = block(&XYZ, &balanced(5), &turns, 0);
    for n in 0..whole.len() {
        holds(&mut front, &mut syms, &format!("{n} bytes"), &whole[..n]);
    }
}

/// The list of runs lies behind the symbols in one buffer that holds no byte more than both want, and is written over as they come. Here with runs in the orders that
/// bring the two closest: every group a run; one long run first, after which every group is one; the same the other way round; and any. Three symbols
/// a lookup, so that it stores all it can; the input ending behind the block, at once or later, so that runs are cut short and taken up again; the next candidate at the
/// block's end or the input's
#[test]
fn runs_behind_the_symbols_are_read_before_they_are_written_over() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x115);
    let lens = [2u8, 2, 2, 3, 3];
    let c = codes(&lens);
    for sels in [
        1, 2, 3, 4, 5, 6, 57, 100, 101, 1_999, 18_000, 18_001, 18_002, 18_003, 32_767,
    ] {
        for shape in 0..4 {
            for (end, more) in [
                (false, 40_000),
                (true, 0),
                (true, 1),
                (true, 16),
                (true, 1_000),
            ] {
                let mut b = Bits::head(0, 0, &XYZ, 2, sels);
                for i in 0..sels {
                    let new = i > 0
                        && match shape {
                            0 => true,
                            1 => i + 40 > sels.min(18_002),
                            2 => i < 40,
                            _ => rng.below(3) == 0,
                        };
                    b.push([0, 0b10][usize::from(new)], 1 + u32::from(new));
                }
                (0..2).for_each(|_| b.lengths(&lens));
                let head = b.n;
                let n = sels.min(18_002) * 50 - usize::from(end);
                (0..n).for_each(|_| {
                    let s = rng.below(4);
                    b.push(c[s].into(), lens[s].into());
                });
                if end {
                    b.push(c[4].into(), lens[4].into());
                }
                let (mut d, last) = (b.bytes, b.n);
                d.resize(d.len() + more, 0);
                let until = if sels % 2 == 0 { last } else { d.len() * 8 };
                // (more symbols than a block of level 9 may have rows are for no one)
                let groups = sels.min((until - head).min(900_001).div_ceil(50));
                let want = shipped(&d, 0, 9).filter(|_| sels < 18_002);
                assert_eq!(want.is_some(), end && sels < 18_002);
                let what = format!("{sels} selectors, shape {shape}, {end}, {more} bytes behind");
                let mut front = Front::new(k).expect("able");
                let job = |data| Job {
                    data,
                    bit: 0,
                    until: until as u64,
                    level: 9,
                };
                // in a new buffer, and in the same again
                let mut syms = SymBuf::default();
                for turn in 0..2 {
                    let got = alone(&mut front, job(&d[..]), syms);
                    assert_eq!(same(&got, &want, &what), want.is_some(), "{what}");
                    syms = buffer(got);
                    let room = room(groups);
                    assert!(
                        syms.bytes.capacity() == room,
                        "{what}, {turn}: {} for {room}",
                        syms.bytes.capacity()
                    );
                }
                // the header alone: the slow reader of selectors
                let d = &d[..(13 + 4 + 3 + sels / 4 + 12).min(d.len())];
                assert!(
                    alone(&mut front, job(d), syms).is_err(),
                    "{what}: a header alone"
                );
            }
        }
    }
}

/// A sound header gets no more room than the block can use: 18,002 selectors before a few symbols, whatever pads the header; and in a buffer that is there for as many, or not
#[test]
fn a_claim_alone_gets_no_room() {
    let Some(k) = on() else { return };
    for (sels, level) in [(18_002, 9), (32_767, 9), (18_002, 1), (2_003, 1), (57, 1)] {
        for steps in [0, 100_000] {
            for behind in [0u32, 1, 49, 50, 51, 5_000] {
                let mut b = Bits::head(0, 0, &XYZ, 2, sels);
                (0..sels).for_each(|i| b.push([0, 0b10][i % 2], 1 + (i % 2) as u32));
                b.push(3, 5);
                (0..steps).for_each(|i| b.push(0b10 | (i & 1), 2));
                [0, 0b100, 0, 0b110, 0]
                    .iter()
                    .for_each(|&s| b.push(s, if s == 0 { 1 } else { 3 }));
                b.lengths(&[2, 2, 2, 3, 3]);
                let (head, lens) = (b.n, [3u8, 4, 4, 3, 3]);
                let c = codes(&lens);
                for s in [2usize, 0, 1, 4] {
                    b.push(c[s].into(), lens[s].into());
                }
                let last = b.n;
                let mut d = b.bytes;
                d.resize(d.len() + 700, 0);
                let want = shipped(&d, 0, level);
                assert!(want.is_some());
                let job = Job {
                    data: &d,
                    bit: 0,
                    until: last as u64 + u64::from(behind),
                    level,
                };
                let what =
                    format!("{sels} selectors, level {level}, {steps} steps, {behind} bits behind");
                let mut front = Front::new(k).expect("able");
                let got = alone(&mut front, job, SymBuf::default());
                assert!(same(&got, &want, &what), "{what}");
                let most = (last - head + behind as usize).div_ceil(50).min(sels);
                let has = buffer(got).bytes.capacity();
                assert_eq!(has, room(most), "{what}");
                let big = SymBuf {
                    bytes: Vec::with_capacity(room(18_002)),
                    pos256: Vec::new(),
                };
                assert!(same(&alone(&mut front, job, big), &want, &what), "{what}");
            }
        }
    }
}

/// A header that is refused, wherever, has not asked for a buffer: 18,002 selectors, and then something wrong with a selector or with a length of either table
#[test]
fn a_refused_header_costs_no_buffer() {
    let Some(k) = on() else { return };
    let mut front = Front::new(k).expect("able");
    let mut rng = Rng(0xbad);
    for sels in [1, 55, 56, 57, 111, 112, 113, 18_002, 32_767] {
        for bad in 0..5 {
            let wrong = if bad == 0 { rng.below(sels) } else { sels };
            let mut b = Bits::head(0, 0, &XYZ, 3, sels);
            (0..sels).for_each(|i| match (i == wrong, rng.below(3)) {
                (true, _) => b.push(0b1110, 4),
                (_, j) => b.push([0, 0b10, 0b110][j], j as u32 + 1),
            });
            for table in 1..=3 {
                if table == bad {
                    b.push(20, 5);
                    b.push(0b100, 3);
                } else {
                    b.lengths(&balanced(5));
                }
            }
            let mut d = b.bytes;
            if bad < 4 {
                d.resize(d.len() + 20_000, 0);
            }
            let job = Job {
                data: &d,
                bit: 0,
                until: d.len() as u64 * 8,
                level: 9,
            };
            let syms = buffer(alone(&mut front, job, SymBuf::default()));
            let took = syms.bytes.capacity();
            assert_eq!(took > 0, bad == 4, "{sels} selectors, {bad}: {took} bytes");
        }
    }
}

/// A header that runs past the input's end is not taken, even where the zeros past it would end it well: the lane must begin inside the input. Whether
/// the buffer grows for it, and the header is read through first, or is large enough
#[test]
fn a_header_ends_inside_the_input() {
    if on().is_none() {
        return;
    }
    let mut trees: [Tree; TABLES + 1] = std::array::from_fn(|_| Tree::default());
    for sels in 1..20 {
        let mut b = Bits::head(0, 0, &XYZ, 2, sels);
        (0..sels).for_each(|_| b.push(0, 1));
        // (all codes as long: every length but the first is a zero bit)
        (0..2).for_each(|_| b.lengths(&[3; 5]));
        let end = b.n as u64;
        for bytes in b.bytes.len() - 2..b.bytes.len() + 3 {
            let mut d = b.bytes.clone();
            d.resize(bytes, 0);
            for large in [false, true] {
                let mut out = Vec::with_capacity(if large { room(18_002) } else { 0 });
                let (until, quick) = (end + 1000, &mut Quick::default());
                // SAFETY: `on` has seen the features
                let h = unsafe { head::read(&d, 0, until, 9, &mut out, &mut trees, quick) };
                let want = (end <= bytes as u64 * 8).then_some(end);
                assert_eq!(h.map(|h| h.bit), want, "{sels} selectors, {bytes} bytes");
            }
        }
    }
}

/// The pool gives no block with a symbol 256 to the lane, which takes one all the same
#[test]
fn symbol_256_about_a_groups_ends() {
    let Some(k) = on() else { return };
    let (mut front, mut syms) = (Front::new(k).expect("able"), SymBuf::default());
    for at in [0, 1, 48, 49, 50, 99, 100, 149] {
        for len in [at + 1, at + 10] {
            let mut all_of: Vec<u16> = (0..len as u16).collect();
            all_of[at] = 256;
            let took = holds(
                &mut front,
                &mut syms,
                &format!("256 at {at} of {len}"),
                &block(&all(), &balanced(258), &all_of, 0),
            );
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
    let (mut front, mut syms) = (Front::new(k).expect("able"), SymBuf::default());
    let lens: Vec<u8> = (0..258)
        .map(|s| {
            if s < 127 {
                7
            } else if s < 134 {
                10
            } else {
                17
            }
        })
        .collect();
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
            (0..49 - ten).for_each(|_| {
                put(if g.below(8) == 0 {
                    127 + g.below(7)
                } else {
                    g.below(127)
                })
            });
            put(134 + g.below(122));
        }
        put(257);
        assert!(
            holds(
                &mut front,
                &mut syms,
                &format!("tight block {case}"),
                &b.done()
            ) > 0,
            "{case}"
        );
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
    let far = t
        .root
        .iter()
        .filter(|e| **e & 255 == 0)
        .map(|e| ((e >> 16) as usize, 1usize << (64 - (e >> 8 & 255))));
    let cells = far
        .filter(|x| x.0 >= 4)
        .inspect(|x| assert!(x.0 + x.1 <= SUB))
        .map(|x| x.1)
        .sum::<usize>();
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
        (0..n)
            .flat_map(|i| std::iter::once(2 + (i & 1) as u8).chain(std::iter::repeat(0).take(run)))
            .collect()
    };
    let block = |bytes: Vec<u8>, seq: &[u8], max_len| CompactSymbols {
        syms: SymBuf {
            bytes,
            pos256: Vec::new(),
        },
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
        (
            "sound",
            true,
            true,
            block(turns(20_000, 5), b"abc", 900_000),
        ),
        (
            "a byte twice",
            false,
            false,
            block(turns(20_000, 5), b"aab", 900_000),
        ),
        ("a symbol 256", false, false, wide),
        (
            "too many symbols",
            false,
            false,
            block([turns(750, 3), turns(251, 4)].concat(), b"abc", 10_016),
        ),
        ("no rows", false, false, block(turns(100, 4), b"abc", 0)),
        (
            "the most strips",
            true,
            true,
            block(and(most, 1), b"abc", 900_000),
        ),
        (
            "one more, itself last",
            true,
            true,
            block(and(most + 1, 0), b"abc", 900_000),
        ),
        (
            "one more",
            true,
            false,
            block(and(most + 1, 1), b"abc", 900_000),
        ),
    ] {
        assert_eq!(ranks::admits(&s, k), admitted, "{what}");
        let (mut a, mut b, mut x, mut y) =
            (Ranks::default(), Ranks::default(), Vec::new(), Vec::new());
        let rows = front.front(&s, &mut a, &mut x, k);
        assert_eq!(
            rows,
            ranks::try_front(&s, &mut b, &mut y, k, false),
            "{what}"
        );
        assert_eq!(rows.is_some(), taken, "{what}");
        assert!(!taken || read_back(&a, &x) == read_back(&b, &y), "{what}");
    }
}

/// The all-byte reader hands the lane 900,100 bytes. `head::read` clamps
/// selectors to `(max_len + 1).div_ceil(50) = 18,001`, whose aligned run list
/// needs `room(18_001) = 900,069 <= 900,100` bytes: the shipped buffer never
/// needs to grow, while a smaller buffer trims on a short payload and grows
/// exactly to `room(18_001)` when enough trailing bits remain.
#[test]
fn maximum_claim_after_shipped_reader() {
    let Some(k) = on() else { return };
    let mut front = Front::new(k).unwrap();
    let mut d = block(&XYZ, &balanced(5), &[2, 3], 18_001);
    let short_len = d.len();
    assert_eq!(room(18_001), 900_069);

    // Starting at the shipped reader's MAX_SYMS (900,100): never grows.
    let mut syms = SymBuf::default();
    syms.bytes.reserve_exact(900_100);
    assert_eq!(syms.bytes.capacity(), 900_100);
    for bytes in [short_len, 120_000] {
        d.resize(bytes, 0);
        let job = Job {
            data: &d,
            bit: 0,
            until: bytes as u64 * 8,
            level: 9,
        };
        let got = alone(&mut front, job, syms);
        assert!(same(&got, &shipped(&d, 0, 9), "maximum claim shipped"));
        syms = buffer(got);
        assert_eq!(syms.bytes.capacity(), 900_100);
    }

    // Starting below room(18_001): short payload trims the claim; enough
    // trailing bits force exact growth to room(18_001).
    let mut syms = SymBuf::default();
    syms.bytes.reserve_exact(900_050);
    assert_eq!(syms.bytes.capacity(), 900_050);
    for bytes in [short_len, 120_000] {
        d.resize(bytes, 0);
        let job = Job {
            data: &d,
            bit: 0,
            until: bytes as u64 * 8,
            level: 9,
        };
        let got = alone(&mut front, job, syms);
        assert!(same(&got, &shipped(&d, 0, 9), "maximum claim growth"));
        syms = buffer(got);
        assert_eq!(
            syms.bytes.capacity(),
            if bytes == 120_000 {
                room(18_001)
            } else {
                900_050
            }
        );
    }
}
