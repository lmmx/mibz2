//! Header-only admission decision. Then independently parse, decode, and measure.
use mibz2::{
    bits::Bits,
    block::{read_item, Item},
    bwt::OpenCells,
    decode_block, Kernels, Scratch,
};
use std::{env, fs};

fn header(data: &[u8], bit: u64) -> Option<(u64, bool, u32, u32)> {
    let mut r = Bits::at(data, bit);
    if (r.bits(24), r.bits(24)) != (0x314159, 0x265359) {
        return None;
    }
    let crc = r.bits(32);
    assert!(!r.bit());
    r.bits(24);
    for _ in 0..r.bits(16).count_ones() {
        r.bits(16);
    }
    r.bits(3);
    let b = r.bits(9);
    let avoid = r.bit_pos(); // logical disclosure, reader can physically load ahead
    let sel = (b << 6) | r.bits(6);
    assert!(!r.overran());
    Some((avoid, b != 0, sel, crc))
}

fn main() {
    let mut args = env::args().skip(1);
    let data = fs::read(args.next().unwrap()).unwrap();
    let expected = fs::read(args.next().unwrap()).unwrap();
    let k = Kernels::detect();
    let mut s = Scratch::<OpenCells>::default();
    let mut output = vec![];
    println!("id,stream,bit,test,end,level,large,sel,syms,raw,bytes,crc");
    let (mut i, mut stream, mut pos, mut off) = (0, 0, 0, 0);
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = (data[pos + 3] - b'0') as u32;
        assert!((1..=9).contains(&level));
        let mut br = Bits::at(&data, 8 * (pos as u64 + 4));
        let mut check = 0u32;
        loop {
            let bit = br.bit_pos();
            let h = header(&data, bit);
            let b = match read_item(&mut br, level, vec![]).unwrap() {
                Item::End(crc) => {
                    assert_eq!(crc, check);
                    assert_eq!(h, None);
                    break;
                }
                Item::Block(b) => b,
            };
            let (test, large, sel, crc) = h.unwrap();
            let end = br.bit_pos();
            assert_eq!(crc, b.crc);
            let mut raw = 0usize;
            let mut power = 1usize;
            for &x in &b.syms[..b.syms.len() - 1] {
                if x < 2 {
                    raw += (x as usize + 1) * power;
                    power *= 2;
                } else {
                    power = 1;
                    raw += 1;
                }
            }
            output.clear();
            assert_eq!(decode_block(&b, k, &mut s, &mut output).unwrap(), crc);
            check = check.rotate_left(1) ^ crc;
            let bytes = output.len();
            assert_eq!(output, &expected[off..off + bytes]);
            off += bytes;
            println!(
                "{i},{stream},{bit},{test},{end},{level},{},{sel},{},{raw},{bytes},{crc}",
                large as u8,
                b.syms.len()
            );
            i += 1;
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
        stream += 1;
    }
    assert_eq!(off, expected.len());
}
