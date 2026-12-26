//! The dense front on symbols that the lanes would hand over, and on some that they would not.
use cfe_counterexamples::*;
use mibz2::cfe::{Stage, Syms};

fn seq(b: &[u8]) -> [u8; 256] {
    let mut s = [0; 256];
    s[..b.len()].copy_from_slice(b);
    s
}

/// `n` literals of two bytes by turns, each with `run` more symbols of 0
fn turns(n: usize, run: usize) -> Vec<u8> {
    (0..n).flat_map(|i| std::iter::once(2 + (i & 1) as u8).chain(std::iter::repeat_n(0, run))).collect()
}

fn same(what: &str, s: &Syms) -> bool {
    let (a, b, e) = front(s);
    assert_eq!((a, e), (b, None), "{what}");
    a
}

/// What `runs::ranks::admits` refuses, this front took. It gave wrong ranks for some and panicked for others
#[test]
fn what_the_shipped_front_does_not_admit() {
    let abc = seq(b"abc");
    let twice = seq(b"aab");
    let strips = turns(20_000, 5);
    assert!(same("sound", &Syms::new(strips.clone(), abc, 4, 0, 900_000)));
    for (what, s) in [
        ("a byte twice", Syms::new(strips, twice, 4, 0, 900_000)),
        ("a byte twice, thin runs", Syms::new(turns(20_000, 2), twice, 4, 0, 900_000)),
        ("too few symbols", Syms::new(turns(4000, 5)[..23_000].to_vec(), abc, 4, 0, 900_000)),
        ("too many symbols", Syms::new([turns(750, 3), turns(251, 4)].concat(), abc, 4, 0, 10_016)),
        ("no rows", Syms::new(turns(100, 4), abc, 4, 0, 0)),
    ] {
        assert!(!s.admits() && !same(what, &s), "{what}");
    }
}

/// Block 149 of librustc_driver has 35 symbols 256, whose places are kept apart and whose bytes are stand-ins. This front read those as ranks
#[test]
fn a_real_block_with_stand_ins() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../corpora/other/rustc.bz2");
    let Ok(d) = std::fs::read(file) else {
        return eprintln!("no {file}: the made blocks alone");
    };
    let bit = 437_529_766;
    let s = Stage::default().read(&d, bit, 9).0.expect("a block").expect("a sound one");
    assert_eq!((s.bytes().len(), s.eob(), s.pos256().len(), s.orig_ptr()), (185_918, 257, 35, 471_137));
    assert!(!s.admits() && !same("block 149", &s));
}

#[test]
fn strips_at_the_most_there_may_be() {
    let abc = seq(b"abc");
    for (what, open, n, short, taken) in [
        ("the most, a strip last", false, NARROW_STRIPS, false, true),
        ("the most, a thin run last", false, NARROW_STRIPS, true, true),
        ("one more, itself last", false, NARROW_STRIPS + 1, false, true),
        ("one more, a thin run last", false, NARROW_STRIPS + 1, true, false),
        ("the most, and one before any literal", true, NARROW_STRIPS, true, true),
        ("one more, and one before any literal", true, NARROW_STRIPS + 1, true, false),
    ] {
        let s = [vec![0; 5 * usize::from(open)], turns(n, 5), vec![2; usize::from(short)]].concat();
        assert_eq!(same(what, &Syms::new(s, abc, 4, 0, 900_000)), taken, "{what}");
    }
}

/// Retained rows crossing a multiple of 2^16 within a batch, at its end and at its start; the primary row in and about every strip there
#[test]
fn rows_about_two_to_the_sixteen() {
    let abc = seq(b"abc");
    let two = turns(2, 5);
    let mut took = 0;
    for (what, s, rows) in [
        ("within a batch", [turns(4100, 4), two.clone(), turns(4100, 4)].concat(), vec![0, 1, 65535, 65536, 65537, 65599, 65600, 65601, 65631, 65632, 65633, 65663, 131071, 131072]),
        ("at a batch's start", [turns(4096, 4), two.clone(), turns(10_000, 2)].concat(), vec![0, 65535, 65536, 65537, 65567, 65568, 65569, 65600]),
        ("a run over the line", [turns(4095, 4), turns(1, 3), turns(7, 0), turns(1, 1), two, turns(9000, 3)].concat(), (65_520..65_620).collect()),
        ("rows of no literal first", [vec![0; 5], turns(3000, 4)].concat(), (0..34).collect()),
    ] {
        for p in rows {
            took += u32::from(same(&format!("{what}, primary row {p}"), &Syms::new(s.clone(), abc, 4, p, 900_000)));
        }
    }
    assert!(took > 40, "{took}");
}
