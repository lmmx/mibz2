//! usage: price WHAT FILE BLOCKS INDEX...: one stage by itself on each block listed, for `trace` and `sim`; mark 9 is the last block's
//! and 109 the others'. WHAT: `loop` the shipped fill, `rows` this one.
use mibz2::cfe::{mark, on, Records, Syms};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let list = std::fs::read_to_string(&a[2]).unwrap();
    let bits: Vec<Vec<u64>> = list.lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    let picked: Vec<usize> = a[3..].iter().map(|x| x.parse().unwrap()).collect();
    let mut r = Records::default();
    let mut out: Vec<u32> = Vec::with_capacity(900_064);
    let mut sum = 0u64;
    let syms: Vec<Syms> = picked.iter().map(|&b| Syms::read(&d, bits[b][2], bits[b][1] as u32).unwrap()).collect();
    for (i, s) in syms.iter().enumerate() {
        r.front(s).unwrap();
        on(true, if i + 1 == picked.len() { 0 } else { 100 });
        // the records come from the stage before
        sum += r.records().iter().map(|&x| u64::from(x)).sum::<u64>();
        out.clear();
        mark(9);
        // SAFETY: the front's records; the CPU has AVX2
        unsafe {
            match a[0].as_str() {
                "loop" => r.fill_trusted(r.next(), &mut out),
                "rows" => cfe_ordinary::rows::fill(r.records(), r.n as u32, r.next(), &mut out),
                x => panic!("{x}"),
            }
        }
        mark(0);
        sum += u64::from(out[r.n / 2]);
    }
    println!("{sum}");
}
