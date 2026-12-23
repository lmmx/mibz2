//! Existing worker only. Measure the split queue's own wiring before a dispatch forecast.
use super::*;
use std::cell::Cell;
thread_local! {static WIRE:Cell<Option<u64>>=const{Cell::new(None)};}
pub(crate) fn wire(ns: u64) {
    WIRE.with(|s| assert!(s.replace(Some(ns)).is_none()));
}
pub fn run(input: &[u8], reference: &[u8]) {
    let k = Kernels::detect();
    let mut scanner = stream::Scanner::new(stream::SliceSource(input));
    let mut blocks = Vec::new();
    let mut offset = 0;
    let mut first = include_str!("counts.tsv").lines();
    let header = first.next().unwrap();
    let m = header.split('\t').position(|s| s == "m").unwrap();
    while blocks.len() < 117 {
        let stream::CompactEvent::Block { index, symbols, .. } =
            scanner.next_compact(block::SymBuf::default()).unwrap()
        else {
            panic!()
        };
        let data = first
            .next()
            .unwrap()
            .split('\t')
            .map(|s| s.parse::<usize>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(index as usize, data[0]);
        let end = offset + data[1];
        if data[m] > 0 {
            blocks.push((index, symbols, offset..end));
        }
        offset = end;
    }
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut out = Vec::new();
    println!("round\tblock\twire_ns");
    let mut values = Vec::new();
    for r in 0..=11 {
        for (i, b, extent) in &mut blocks {
            let mut returned = None;
            let reuse = std::mem::take(&mut out);
            out = decode_owned(b, k, &mut scratch, |n, syms| {
                returned = Some(syms);
                let mut v = reuse;
                v.reserve(n.saturating_sub(v.len()));
                v
            })
            .unwrap();
            b.syms = returned.unwrap();
            let dt = WIRE.with(Cell::take).unwrap();
            if r == 0 {
                assert!(out == reference[extent.clone()]);
            } else {
                values.push((r, *i, dt));
            }
            std::hint::black_box(&out);
        }
    }
    for (r, i, dt) in values {
        println!("{r}\t{i}\t{dt}");
    }
}
