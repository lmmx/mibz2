//! Counts logical byte writes between inversion and the final contiguous vector.
//! Applicable to the compact-symbol runs / column split, with no ideal stages.
//! No clock, allocator, physical traffic or dispatch inference.
use mibz2::{
    bits::Bits,
    block::{self, Item},
    bwt::{InverseBwt, OpenCells},
    crc, mtf, pooled, rle, runs, Kernels,
};

fn in_place_cost(pre: &[u8], output: usize) -> (usize, usize, usize) {
    // Mirrors the actual prefix-shift and copy-within conditions in src/rle.rs.
    let mut spans = Vec::new();
    let (mut i, mut growth, mut shift) = (0usize, 0isize, 0isize);
    while i + 4 <= pre.len() {
        if pre[i..i + 4].iter().all(|&c| c == pre[i]) {
            let count = pre[i + 4] as usize;
            growth += count as isize - 1;
            shift = shift.max(growth);
            spans.push((i, 4 + count));
            i += 5;
        } else {
            i += 1;
        }
    }
    assert_eq!((pre.len() as isize + growth) as usize, output);
    let shift = shift as usize;
    if spans.is_empty() {
        return (0, 0, 0);
    }
    if shift > pre.len() {
        return (0, output, spans.len());
    }
    let first = spans[0].0;
    let shifted = if shift > 0 {
        shift + pre.len() - first
    } else {
        0
    };
    let (mut src, mut dst, mut writes) = (first + shift, first, 0);
    for &(index, count) in &spans {
        let from = index + shift;
        if dst != src {
            writes += from - src;
        }
        dst += from - src + count;
        src = from + 5;
        writes += count;
    }
    if dst != src {
        writes += pre.len() + shift - src;
    }
    assert_eq!(dst + pre.len() + shift - src, output);
    (shifted, writes, spans.len())
}

fn main() {
    let k = Kernels::detect();
    let mut inverse = OpenCells::default();
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).unwrap();
        let mut level = 9;
        let (mut pre, mut ll, mut out) = (Vec::new(), Vec::new(), Vec::new());
        let (mut col, mut nr, mut extra, mut shifted, mut sum, mut literal, mut n, mut small) = (
            0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize,
        );
        for bit in pooled::block_magics(&data, 1) {
            if bit % 8 == 0 && bit >= 32 {
                let byte = (bit / 8) as usize;
                if &data[byte - 4..byte - 1] == b"BZh" {
                    level = (data[byte - 1] - b'0') as u32;
                }
            }
            let mut bits = Bits::at(&data, bit);
            let Item::Block(b) = block::read_item(&mut bits, level, Vec::new()).unwrap() else {
                panic!()
            };
            let mut counts = [0; 256];
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            inverse.invert(&ll, &counts, b.orig_ptr, &mut pre);
            out.clear();
            rle::unrle(&pre, &mut out, k).unwrap();
            assert_eq!(b.crc, crc::crc32(&out, k));
            sum += out.len();
            n += 1;
            small += usize::from(out.len() < 4096);
            if !runs::takes_runs(&b) {
                col += out.len();
                continue;
            }
            nr += 1;
            let (s, w, count) = in_place_cost(&pre, out.len());
            shifted += s;
            extra += w;
            if count == 0 {
                literal += out.len()
            }
        }
        println!("{path} blocks={n} tiny={small} run_records={nr} output={sum} unchanged_literals={literal} shift={shifted} rewrite={extra} column={col} avoided={} ({:.3}x output)",shifted+extra+col,(shifted+extra+col) as f64/sum as f64);
    }
}
