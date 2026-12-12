//! Export original maximal L runs, and separately the marked answer for checking.
#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lap;
use mibz2::Kernels;
use std::io::{BufWriter, Write};
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let mut runs = BufWriter::new(std::fs::File::create(&a[3]).unwrap());
    let mut check = BufWriter::new(std::fs::File::create(&a[4]).unwrap());
    let mut pos = 0;
    let mut l = vec![];
    let mut nrun = 0;
    let mut nraw = 0;
    let k = Kernels::detect();
    lap::scan(
        &data,
        |b| {
            let mut counts = [0; 256];
            mibz2::mtf::mtf(b, &mut l, &mut counts, k).unwrap();
            let mut v = vec![];
            let mut i = 0;
            while i < l.len() {
                let mut j = i + 1;
                while j < l.len() && l[j] == l[i] {
                    j += 1;
                }
                v.push((((j - i) as u32) << 8) | l[i] as u32);
                i = j;
            }
            let g = lap::Lap::column(&l, counts, b.orig_ptr as usize);
            nrun += v.len();
            nraw += g.bytes.len();
            let mut decoded = vec![];
            mibz2::rle::unrle(&g.bytes, &mut decoded, k).unwrap();
            assert_eq!(mibz2::crc::crc32(&decoded, k), b.crc);
            assert!(decoded == raw[pos..pos + decoded.len()]);
            pos += decoded.len();
            runs.write_all(&(v.len() as u32).to_le_bytes()).unwrap();
            for x in v {
                runs.write_all(&x.to_le_bytes()).unwrap();
            }
            check.write_all(&b.orig_ptr.to_le_bytes()).unwrap();
            check.write_all(&g.bytes).unwrap();
        },
        |_| {},
    );
    assert_eq!(raw.len(), pos);
    runs.flush().unwrap();
    check.flush().unwrap();
    eprintln!("n {nraw} runs {nrun} checked {pos}");
}
