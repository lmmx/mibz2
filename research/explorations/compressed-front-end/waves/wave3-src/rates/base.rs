//! base FILE LEVEL WARM BIT... : one lane and then the dense front on the same symbols, for `trace` and `sim`. Warm blocks under marks 100 higher.
use cfe_kern::Front;
use cfe_lanes::{Block, Decoder};
use mibz2::cfe::{mark, on, Syms};
use std::mem::ManuallyDrop;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let (level, warm): (u32, usize) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let bits: Vec<u64> = a[3..].iter().map(|x| x.parse().unwrap()).collect();
    let mut s = Decoder::<cfe_tables_with_lanes::Quick>::default();
    let mut o = Block::default();
    let mut k = cfe_kern::by_name("dense");
    let mut said = vec![];
    for (i, &b) in bits.iter().enumerate() {
        on(true, if i < warm { 100 } else { 0 });
        s.one(&d, b, level, &mut o);
        let h = o.head.as_ref().expect("a sound block");
        // SAFETY: a second owner of the symbols that is neither written through nor dropped
        let v = unsafe { Vec::from_raw_parts(o.bytes.as_mut_ptr(), o.bytes.len(), o.bytes.capacity()) };
        let y = ManuallyDrop::new(Syms::new(v, h.seq, h.alpha as u16 - 1, h.orig_ptr, h.max_len));
        mark(2);
        let ok = k.front(&y);
        mark(0);
        said.push(format!("{ok} {} symbols", o.bytes.len()));
    }
    said.iter().for_each(|s| println!("{s}"));
}
