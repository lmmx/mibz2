#![forbid(unsafe_code)]
//! pic-capture IN OUTDIR TAG IDX...: for each listed block index of IN (counted across streams),
//! writes OUTDIR/TAG-bIDX.L (the last column, u8), OUTDIR/TAG-bIDX.sym (MTF/RLE2 symbols, u16 LE),
//! and one JSON line per block on stdout (tag, idx, n, orig_ptr, crc, nsym). Built against the
//! pinned decoder; the only inputs to the campaign's build-free pricing.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::BTreeSet;
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (inp, out, tag) = (&a[1], std::path::Path::new(&a[2]), &a[3]);
    let want: BTreeSet<u64> = a[4..].iter().map(|s| s.parse().unwrap()).collect();
    let data = std::fs::read(inp).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
    let last = *want.iter().last().unwrap();
    while let Event::Block { index, symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        if want.contains(&index) {
            mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
            std::fs::write(out.join(format!("{tag}-b{index}.L")), &l).unwrap();
            let mut s = Vec::with_capacity(b.syms.len() * 2);
            for &x in &b.syms {
                s.extend_from_slice(&x.to_le_bytes());
            }
            std::fs::write(out.join(format!("{tag}-b{index}.sym")), &s).unwrap();
            let mut o = std::io::stdout().lock();
            writeln!(o, "{{\"tag\":\"{tag}\",\"idx\":{index},\"n\":{},\"orig_ptr\":{},\"crc\":{},\"nsym\":{}}}",
                l.len(), b.orig_ptr, b.crc, b.syms.len()).unwrap();
        }
        if index >= last {
            break;
        }
        syms = b.syms;
    }
}
