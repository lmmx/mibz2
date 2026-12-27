//! The Huffman stage: header, tables, lanes. Each block goes alone, and with a sound one on either side.
use cfe_counterexamples::*;
use cfe_lanes::{tree::Tree, tree::Build, Block, Decoder, LANES};
use cfe_tables_with_lanes::Quick;

const XYZ: [u8; 3] = *b"xyz";

fn sound() -> Vec<u8> {
    block(&XYZ, &balanced(5), &[2, 3].repeat(700), 0, 2, 0).done(64)
}

/// `b` alone and beside sound blocks, with buffers that hold what a sound block left
fn holds(d: &mut Decoder<Quick>, what: &str, b: &[u8]) {
    let good = sound();
    let mut room: Vec<Block> = (0..LANES).map(|_| Block::default()).collect();
    for n in 1..=LANES {
        for set in [vec![b], vec![&good, b], vec![b, &good], vec![b, b], vec![&good, b, &good, b, &good]] {
            assert_eq!(lanes(d, &mut room[..n], &set), None, "{what}, {n} lanes, {} blocks", set.len());
        }
    }
}

/// The reader of code lengths skipped 57 of the 56 bits it had. Without checks on arithmetic that did no harm
#[test]
fn lengths_that_fill_the_register() {
    let mut d = Decoder::<Quick>::default();
    for lead in 0..8 {
        for turns in (0..32).chain([55, 56, 57, 84, 1000]) {
            for step in [0, 2, 3] {
                holds(&mut d, &format!("{turns} steps of kind {step} after {lead} bits"), &steps(lead, turns, step));
            }
        }
    }
}

/// A refused header left the symbols of the block before in the buffers
#[test]
fn refused_after_a_sound_one() {
    let mut d = Decoder::<Quick>::default();
    let mut o = Block::default();
    let all: Vec<u8> = (0..=255).collect();
    let first = block(&all, &balanced(258), &(0..=256).collect::<Vec<u16>>(), 0, 2, 0).done(64);
    let mut b = Bits::default();
    b.push(0xdead_beef_cafe, 48);
    for bad in [b.done(32), vec![], first[..first.len() / 2].to_vec()] {
        d.one(&first, 0, 9, &mut o);
        assert!(o.head.is_some() && o.bytes.len() == 257 && o.pos256 == [256]);
        d.one(&bad, 0, 9, &mut o);
        assert!(o.head.is_none() && o.shipped.is_some() && o.bytes.is_empty() && o.pos256.is_empty());
    }
}

#[test]
fn every_kind_of_bad_header() {
    let mut d = Decoder::<Quick>::default();
    let head = |random, p, used: &[u8], tables, selectors| {
        let mut b = Bits::default();
        b.head(7, random, p, used, tables, selectors);
        b
    };
    let mut bad: Vec<(&str, Bits)> = vec![
        ("randomised", head(true, 0, &XYZ, 2, 1)),
        ("randomised and a bad row", head(true, 0xff_ffff, &XYZ, 2, 1)),
        ("a row past the block's", head(false, 900_011, &XYZ, 2, 1)),
        ("a row at the bound", head(false, 900_010, &XYZ, 2, 1)),
        ("no bytes", head(false, 0, &[], 2, 1)),
        ("one table", head(false, 0, &XYZ, 1, 1)),
        ("no table", head(false, 0, &XYZ, 0, 1)),
        ("seven tables", head(false, 0, &XYZ, 7, 1)),
        ("no selector", head(false, 0, &XYZ, 2, 0)),
    ];
    for (what, ones) in [("a selector of 2 for 2 tables", 2), ("a selector without end", 60)] {
        let mut b = head(false, 0, &XYZ, 2, 1);
        b.push((1 << ones) - 1, ones);
        bad.push((what, b));
    }
    for (what, l) in [("a length of 0", 0), ("a length of 21", 21), ("a length of 31", 31)] {
        let mut b = head(false, 0, &XYZ, 2, 1);
        b.push(0, 1);
        b.push(l, 5);
        bad.push((what, b));
    }
    let mut end = Bits::default();
    end.push(0x1772_4538_5090, 48);
    end.push(0, 32);
    bad.push(("the end mark", end));
    for (what, b) in bad {
        holds(&mut d, what, &b.done(64));
    }
}

#[test]
fn selectors_past_the_most_and_every_cut() {
    let mut d = Decoder::<Quick>::default();
    let syms = [2, 3].repeat(60);
    for more in [0, 17_998, 17_999, 18_000, 18_001, 18_005, 18_050] {
        holds(&mut d, &format!("{more} selectors more"), &block(&XYZ, &balanced(5), &syms, 0, 2, more).done(64));
    }
    let whole = block(&XYZ, &balanced(5), &syms, 0, 2, 0).done(4);
    for n in 0..whole.len() {
        holds(&mut d, &format!("{n} bytes"), &whole[..n]);
    }
}

#[test]
fn symbol_256_about_a_groups_ends() {
    let mut d = Decoder::<Quick>::default();
    let all: Vec<u8> = (0..=255).collect();
    for at in [0, 1, 48, 49, 50, 99, 100, 149] {
        for len in [at + 1, at + 10] {
            let mut syms: Vec<u16> = (0..len as u16).collect();
            syms[at] = 256;
            holds(&mut d, &format!("256 at {at} of {len}"), &block(&all, &balanced(258), &syms, 0, 2, 0).done(64));
        }
    }
}

/// The bound that has nothing to spare: with a refill one bit later (`64 + 18` for `64 + 17` in `lanes.s`) this fails
#[test]
fn the_last_bit_of_the_register() {
    let mut d = Decoder::<Quick>::default();
    let g = &mut Rng(0xCFE0_0011);
    for k in 0..24 {
        holds(&mut d, &format!("tight block {k}"), &tight(g, 256 - k % 2, 60));
    }
}

/// The tables that take the most cells, and sets that no sound file has: `Tree`'s promises, which the loops trust
#[test]
fn the_deepest_tables() {
    let mut q = Quick::default();
    let mut t = Box::<Tree>::default();
    let mut most = 0;
    let mut sets = vec![deepest(256), [vec![11, 12, 13, 14, 15, 16, 17, 18, 19], vec![20; 3]].concat(), vec![1; 258], vec![20; 258], vec![20; 3], vec![11; 3], vec![1, 20, 20]];
    sets.push([vec![10; 64], vec![20; 194]].concat());
    let g = &mut Rng(0xCFE0_D1FF);
    for _ in 0..20_000 {
        let (n, lo) = (3 + g.below(256), 1 + g.below(20));
        sets.push((0..n).map(|_| (lo + g.below(21 - lo)) as u8).collect());
    }
    for l in &sets {
        q.build(l, &mut t);
        let mut cells = 0;
        for e in t.root {
            if e & 255 == 0 {
                let (s, at) = (e >> 8 & 255, (e >> 16) as usize);
                assert!((54..=63).contains(&s) && at + (1 << (64 - s)) <= cfe_lanes::tree::SUB, "{l:?}");
                if at >= 4 {
                    cells += 1usize << (64 - s);
                }
            } else {
                assert!((1..=10).contains(&(e & 63)) && (1..=3).contains(&(e >> 6 & 3)), "{l:?}");
            }
        }
        most = most.max(cells);
    }
    assert_eq!(most, 2294, "the bound, reached and not passed");
    q.build(&deepest(255), &mut t);
    let cells = |e: &u32| if e & 255 == 0 && (e >> 16) >= 4 { 1usize << (64 - (e >> 8 & 255)) } else { 0 };
    assert_eq!(t.root.iter().map(cells).sum::<usize>(), 2292, "the most with 255 byte values");
    // and as a block's, so that the lanes read them
    let mut d = Decoder::<Quick>::default();
    let all: Vec<u8> = (0..=255).collect();
    for n in [256, 255] {
        let syms: Vec<u16> = (0..n as u16 + 1).chain((0..n as u16 + 1).rev()).collect();
        holds(&mut d, &format!("the deepest tables, {n} byte values"), &block(&all[..n], &deepest(n), &syms, 0, 2, 0).done(64));
    }
}
