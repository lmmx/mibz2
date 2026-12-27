//! drive FILE LEVEL WARM BIT... : for each block the one-lane stage (marks 1, 7, 6) and then the dense front over the same bytes (marks 2, 10, 11, 12), then 0
use cfe_kern::Front;
use mibz2::cfe::{mark, on, Syms};
use std::mem::ManuallyDrop;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let (level, warm): (u32, usize) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let bits: Vec<u64> = a[3..].iter().map(|x| x.parse().unwrap()).collect();
    let mut s = cfe_lanes::Decoder::<cfe_tables_with_lanes::Quick>::default();
    let mut o = vec![cfe_lanes::Block::default()];
    let mut k = cfe_kern::dense::Dense::default();
    // the front's buffer has its size before the first mark
    let mut said = Vec::new();
    for (i, &b) in bits.iter().enumerate() {
        on(true, if i < warm { 100 } else { 0 });
        s.each(level, &mut o, [(&d[..], b)], |_, o| {
            let h = o.head.as_ref().expect("a sound block");
            // SAFETY: a second owner of the symbols that is neither written through nor dropped
            let v = unsafe { Vec::from_raw_parts(o.bytes.as_mut_ptr(), o.bytes.len(), o.bytes.capacity()) };
            let y = ManuallyDrop::new(Syms::new(v, h.seq, h.alpha as u16 - 1, h.orig_ptr, h.max_len));
            mark(2);
            let ok = k.front(&y);
            mark(0);
            said.push(format!("{ok} {} symbols at {:?}, end {}, {} runs, {:?}, m n {:?}", o.bytes.len(), o.bytes.as_ptr(), o.end, h.runs, o.exits, (k.canon().m, k.canon().n)));
        });
    }
    said.iter().for_each(|s| println!("{s}"));
}
