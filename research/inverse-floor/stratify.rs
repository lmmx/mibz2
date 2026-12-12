#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod keep;
mod lap;
mod sheetload;
mod strata;
mod tape;
use sheetload::Item;
use std::time::Instant;
use strata::Deck;
fn test<const A: usize, const B: usize, const C: usize, const D: usize>(
    item: &Item,
    blk: usize,
    mode: usize,
    refdata: &[u8],
    out: &mut Vec<u8>,
) {
    let (t, c) = item.get(mode);
    let w = [A, B, C, D];
    let clock = Instant::now();
    let p = Deck::compile(t, c, w);
    let ns = clock.elapsed().as_nanos();
    let end = p.play::<A, B, C, D>(t, out, 0);
    assert_eq!(&out[..end], refdata);
    println!(
        "{blk}\t{mode}\t{A}\t{B}\t{C}\t{D}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{ns}",
        p.pages.len(),
        p.counts[0],
        p.counts[1],
        p.counts[2],
        p.counts[3],
        p.ops.len(),
        t.pool.len(),
        p.size() + t.pool.len(),
        p.store(w)
    );
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let items = sheetload::prepare(&data, &std::fs::read(&a[3]).unwrap());
    let (mut refdata, mut out) = (vec![], vec![]);
    println!(
        "block\tmode\tA\tB\tC\tD\tpages\tsmall\tN1\tN2\tN3\tact\tpool\tbytes\tstore\tbuild_ns"
    );
    let mut offset = 0;
    for (blk, b) in items[..431].iter().enumerate() {
        let (t, c) = b.get(0);
        let end = keep::retained(t, c, &mut refdata, 0);
        let reference = &raw[offset..offset + end];
        offset += end;
        assert_eq!(&refdata[..end], reference);
        for base in [0, 2, 3] {
            macro_rules! study {
                ($a:literal,$b:literal,$c:literal,$d:literal) => {
                    test::<$a, $b, $c, $d>(b, blk, base, reference, &mut out);
                };
            }
            macro_rules! scale {
                ($a:literal) => {
                    study!($a, 0, 0, 0);
                    study!($a, 64, 0, 0);
                    study!($a, 128, 0, 0);
                    study!($a, 256, 0, 0);
                    study!($a, 64, 128, 0);
                    study!($a, 64, 256, 0);
                    study!($a, 128, 256, 0);
                    study!($a, 128, 512, 0);
                    study!($a, 64, 128, 256);
                    study!($a, 64, 128, 512);
                };
            }
            scale!(16);
            scale!(32);
        }
    }
    assert_eq!(offset, raw.len());
    eprintln!("431 blocks x 60 layouts exact");
}
