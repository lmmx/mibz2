//! Dump each block's BWT column L (bytes) and primary row, for blocks of at least MIN_ROWS rows
//! (default 65,536: the 233 "MONODROMY Wikidata blocks" of corpora/wikidata.bz2), numbered from 0
//! among themselves as in examples/induction_trace.rs. Output: OUTDIR/NNNN.L (raw bytes) and one
//! JSON line per block on stdout with n and orig_ptr.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::io::Write;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).expect("read");
    let dir = std::path::Path::new(&a[2]);
    std::fs::create_dir_all(dir).unwrap();
    let min_rows: usize = a.get(3).map_or(65536, |s| s.parse().unwrap());
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut seq = 0usize;
    let out = std::io::stdout();
    let mut out = out.lock();
    loop {
        let (index, b) = match sc.next(std::mem::take(&mut syms)) {
            Ok(Event::Block { index, symbols, .. }) => (index, symbols),
            Ok(_) => break,
            Err(e) => panic!("{e:?}"),
        };
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let n = mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).unwrap_or(0);
        if n >= min_rows {
            ll.truncate(n);
            std::fs::write(dir.join(format!("{seq:04}.L")), &ll).unwrap();
            writeln!(out, "{{\"block\":{seq},\"index\":{index},\"n\":{n},\"orig_ptr\":{},\"crc\":{}}}", b.orig_ptr, b.crc).unwrap();
            seq += 1;
        }
        syms = b.syms;
    }
}
