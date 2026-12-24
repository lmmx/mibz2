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
fn load(prefix: &str, path: &str, group: &str, k: Kernels) -> Vec<Block> {
    let data = fs::read(path).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();
    let wanted = fs::read_to_string(format!("{prefix}-{group}.csv")).unwrap();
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
