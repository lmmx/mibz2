// Export the observation at the entropy decoder boundary, without using inversion.
use mibz2::{
    bits::Bits,
    block::{read_item, Item},
};
use std::{
    fs::read,
    io::{BufWriter, Write},
};
fn main() {
    let data = read(std::env::args().nth(1).unwrap()).unwrap();
    let mut out = BufWriter::new(std::io::stdout().lock());
    let mut pos = 0;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 4], b"BZh9");
        let mut br = Bits::at(&data, 8 * (pos as u64 + 4));
        while let Item::Block(b) = read_item(&mut br, 9, vec![]).unwrap() {
            for v in [b.crc, b.orig_ptr, b.eob as u32, b.syms.len() as u32] {
                out.write_all(&v.to_le_bytes()).unwrap();
            }
            out.write_all(&b.seq_to_unseq).unwrap();
            for x in b.syms {
                out.write_all(&x.to_le_bytes()).unwrap();
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
}
