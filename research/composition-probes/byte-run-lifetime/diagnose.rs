#![forbid(unsafe_code)]
use mibz2::meter::{report, timed};
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let input = std::fs::read(&a[1]).unwrap();
    let mode = &a[2];
    let size = a[3].parse::<usize>().unwrap();
    let rounds = a[4].parse::<usize>().unwrap();
    assert!(mibz2::Kernels::detect().avx2());
    let mut old = Vec::new();
    if mode == "micro" {
        mibz2::meter::capture();
    }
    for i in 0..rounds {
        let out = timed(4, size, || {
            let mut buf = timed(0, size, || match mode.as_str() {
                "reserve" | "touch" | "zero" => Vec::with_capacity(size + 1024),
                "reuse" => std::mem::take(&mut old),
                _ => Vec::new(),
            });
            buf.clear();
            if mode == "touch" {
                timed(9, size, || {
                    for p in buf.spare_capacity_mut()[..size].iter_mut().step_by(4096) {
                        p.write(0);
                    }
                    std::hint::black_box(&buf);
                });
            }
            if mode == "zero" {
                timed(10, size, || {
                    buf.resize(size, 0);
                    std::hint::black_box(&buf);
                    buf.clear();
                });
            }
            mibz2::instrument(&input, buf).unwrap()
        });
        assert_eq!(out.len(), size);
        std::hint::black_box(&out);
        report(mode, i);
        if mode == "micro" {
            mibz2::meter::replay(&out, rounds);
            break;
        }
        if mode == "reuse" && i + 1 < rounds {
            old = out;
        } else {
            timed(5, size, || drop(out));
            report(mode, i);
        }
    }
}
