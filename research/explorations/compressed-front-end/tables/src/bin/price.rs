//! usage: price BUILDER LENGTHS COLD TRACED : the tables of each block of `dump`'s file, marks around them, for `trace` and `sim`.
//! Mark 2 is the building of tables; 3 the writing of each table's code lengths just before it, as the header's reader
//! writes them (eight at a time, overlapping); 4 a walk over 1 MiB that empties the near caches (COLD = 1). Tables hold up to one, two or
//! three symbols an entry as the decoder would have it for that block.
use mibz2::cfe::{mark, on};
use std::hint::black_box;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = std::fs::read_to_string(&a[1]).unwrap();
    let (cold, traced): (bool, usize) = (a[2] == "1", a[3].parse().unwrap());
    let mut bs: Vec<Vec<(usize, Vec<u8>)>> = Vec::new();
    for l in text.lines() {
        let v: Vec<usize> = l.split(' ').map(|x| x.parse().unwrap()).collect();
        if v[0] == bs.len() {
            bs.push(Vec::new());
        }
        bs[v[0]].push((v[1], v[2..].iter().map(|&x| x as u8).collect()));
    }
    let mut k = cfe_tables::by_name(&a[0]);
    let mut big = vec![1u8; 1 << 20];
    for (i, b) in bs.iter().enumerate() {
        on(i >= traced, if i + 1 == bs.len() { 0 } else { 100 });
        let mut buf = cfe_tables::Lens::default();
        if cold {
            mark(4);
            for x in big.chunks_exact_mut(64) {
                x[0] = x[0].wrapping_add(1);
            }
            black_box(&mut big);
        }
        for (g, (most, l)) in b.iter().enumerate() {
            mark(3);
            feed(&mut buf.0, l);
            mark(2);
            k.build(g, black_box(&buf), l.len(), *most);
        }
        mark(0);
        black_box(k.root(0));
    }
}

#[inline(never)]
fn feed(to: &mut [u8], l: &[u8]) {
    let mut i = 0;
    while i + 8 <= l.len() {
        let v: [u8; 8] = l[i..i + 8].try_into().unwrap();
        to[i..i + 8].copy_from_slice(&v);
        i += 4;
    }
    for k in i..l.len() {
        to[k] = l[k];
    }
}
