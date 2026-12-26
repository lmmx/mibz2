//! usage: admitted FILE.bz2 FILE.blocks
//! The blocks that the front is asked about, one a line: index, first bit, symbols, literals, ranks of 32 or more and of 64 or
//! more, strips, retained rows, rows, whether the shipped front takes it, and whether the primary row is in a strip. The block before a line's is what `price` warms with.
use cfe_kern::bits;
use mibz2::cfe::{Shipped, Syms};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let mut s = Shipped::default();
    for (i, (level, bit, _)) in bits(&a[1]).into_iter().enumerate() {
        let Some(b) = Syms::read(&d, bit, level).filter(|b| b.admits()) else { continue };
        let of = |least: u8| b.bytes().iter().filter(|&&x| x >= least).count();
        let taken = s.front(&b);
        let (strips, m, n, cut) = if taken {
            let (c, p) = (s.canon(), b.orig_ptr());
            // the primary row's byte is that of a strip before or after it: it cut a longer one
            let of = c.ranks.iter().position(|v| v.contains(&c.mark)).unwrap() as u32;
            let cut = c.strips.chunks_exact(3).any(|r| r[2] & 0xFF == of && (r[0] == p + 1 || r[0] + (r[2] >> 8) == p));
            (c.strips.len() / 3, c.m, c.n, cut)
        } else {
            (0, 0, 0, false)
        };
        println!("{i} {bit} symbols {} literals {} deep {} past64 {} strips {strips} retained {m} rows {n} {}{}", b.bytes().len(), of(2), of(33), of(65), if taken { "taken" } else { "refused" }, if cut { " cut" } else { "" });
    }
}
