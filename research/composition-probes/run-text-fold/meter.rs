#![forbid(unsafe_code)]
mod acquire;
mod implicit;
use acquire::A;
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs, hint::black_box, time::Instant};

struct Block {
    id: usize,
    n: usize,
    p: u32,
    crc: u32,
    r: Runs,
    expected: Vec<usize>,
}
fn load(path: &str, group: &str, k: Kernels) -> Vec<Block> {
    let data = fs::read(path).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();
    let wanted = fs::read_to_string(format!("quotient-{group}.csv")).unwrap();
    let mut selected = wanted
        .lines()
        .skip(1)
        .map(|line| {
            line.split(',')
                .map(|x| x.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|a| a[1] == 1);
    let mut next = selected.next();
    let mut id = 0;
    let mut blocks = Vec::new();
    while let Some(want) = &next {
        let mut br = Bits::at(&data, bit);
        let item = read_item(&mut br, 9, Vec::new()).unwrap();
        bit = br.bit_pos();
        assert!(!br.overran());
        let b = match item {
            Item::End(_) => {
                bit = bit.div_ceil(8) * 8 + 32;
                continue;
            }
            Item::Block(b) => b,
        };
        if id == want[0] {
            let mut r = Runs::default();
            let n = runs::front(&b, &mut r, k).unwrap();
            assert_eq!(n, want[2]);
            blocks.push(Block {
                id,
                n,
                p: b.orig_ptr,
                crc: b.crc,
                r,
                expected: want.clone(),
            });
            next = selected.next();
        }
        id += 1;
    }
    blocks
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load(&args[1], &args[2], k);
    let mut a = A::default();
    let mut lazy = implicit::B::default();
    let mut open = OpenCells::default();
    let mut buf = Vec::new();
    let mut out = Vec::new();
    for b in &blocks {
        let r = b.r.records();
        a.scatter(r, b.p);
        a.align();
        assert!(a.pull());
        a.check(r, b.p);
        assert!(r
            .windows(2)
            .all(|w| w[0] >> 8 != w[1] >> 8 || w[0] & 255 == 127));
        lazy.scatter(r, b.p);
        lazy.zip();
        lazy.check(&a);
        assert_eq!(a.runs.len(), b.expected[3]);
        assert_eq!(a.chains.len(), b.expected[4]);
        assert_eq!(a.groups.len(), b.expected[5]);
        buf.clear();
        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
        out.clear();
        rle::unrle(&buf, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
    }
    eprintln!("{}: {} Open blocks, chain coverage, labels, marks and Open CRC OK; max A capacity {} bytes",args[2],blocks.len(),a.memory());
    eprintln!("lazy expressions exact, capacity {} bytes", lazy.memory());
    println!("group,rep,id,arm,ns");
    let mut rows = Vec::new();
    for rep in 0..5 {
        for m in 0..4 {
            let arm = if rep % 2 == 0 { m } else { 3 - m };
            for b in &blocks {
                let r = b.r.records();
                let start = Instant::now();
                let name = match arm {
                    0 => {
                        buf.clear();
                        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
                        black_box(&buf);
                        "open"
                    }
                    1 => {
                        lazy.scatter(r, b.p);
                        black_box(&lazy);
                        "bins"
                    }
                    2 => {
                        lazy.scatter(r, b.p);
                        lazy.zip();
                        black_box(&lazy);
                        "ports"
                    }
                    _ => {
                        lazy.scatter(r, b.p);
                        lazy.zip();
                        black_box(lazy.touch());
                        "touch"
                    }
                };
                rows.push((rep, b.id, name, start.elapsed().as_nanos()))
            }
        }
    }
    for (rep, id, arm, ns) in rows {
        println!("{},{rep},{id},{arm},{ns}", args[2])
    }
}
