//! Stock serial decode (S) and stock run acquisition (A) of the 431 single-block
//! Wikidata streams written by #3149's fixture script. Frozen rules: PLAN.md.
use mibz2::{bits::Bits, block, runs, Kernels};
use std::time::Instant;

fn main() {
    let dir = std::env::args().nth(1).expect("blocks directory");
    let rounds: usize = std::env::args().nth(2).map_or(13, |s| s.parse().unwrap());
    let mut coded = Vec::new();
    let mut want = Vec::new();
    for i in 0..431 {
        coded.push(std::fs::read(format!("{dir}/{i:03}.coded")).unwrap());
        let b = std::fs::read(format!("{dir}/{i:03}.block")).unwrap();
        want.push(b[4..].to_vec());
    }
    let k = Kernels::detect();
    let total: usize = want.iter().map(Vec::len).sum();
    eprintln!("blocks 431 bytes {total} kernels {k:?}");
    // untimed exactness check, both arms
    for (c, w) in coded.iter().zip(&want) {
        assert_eq!(&mibz2::decode(c).unwrap(), w);
    }
    println!("round,arm,wall_ns,records");
    for round in 0..rounds {
        let order: &[char] = if round % 2 == 0 { &['S', 'A'] } else { &['A', 'S'] };
        for &arm in order {
            let mut records = 0usize;
            let t = Instant::now();
            match arm {
                'S' => {
                    for c in &coded {
                        let out = mibz2::decode(c).unwrap();
                        records += out.len();
                        std::hint::black_box(&out);
                    }
                }
                _ => {
                    let mut syms = Vec::new();
                    let mut r = runs::Runs::default();
                    for c in &coded {
                        let mut br = Bits::at(c, 32);
                        let b = match block::read_item(&mut br, 9, syms) {
                            Ok(block::Item::Block(b)) => b,
                            _ => panic!("not a block"),
                        };
                        let n = runs::front(&b, &mut r, k).unwrap();
                        records += n;
                        std::hint::black_box(&r);
                        syms = b.syms;
                    }
                }
            }
            let ns = t.elapsed().as_nanos();
            println!("{round},{arm},{ns},{records}");
        }
    }
}
