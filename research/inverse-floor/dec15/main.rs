#![forbid(unsafe_code)]
#[cfg(not(stock))]
use mibz2::frontier_lite as fl;
use mibz2::BzReader;
use std::{
    hint::black_box,
    io::{BufRead, Write},
    time::Instant,
};
fn run(
    input: &'static [u8],
    threads: usize,
    m: usize,
    reference: Option<&[u8]>,
    log: bool,
) -> (usize, u64, usize) {
    #[cfg(not(stock))]
    fl::set(m);
    let t = Instant::now();
    let mut r = if threads == 10 {
        BzReader::parallel_in_memory(input, threads)
    } else {
        BzReader::parallel_in_memory_as(input, threads, Some(threads - 1))
    };
    assert!(r.parallel_decoder().is_none());
    let (mut bytes, mut sum, mut loans) = (0, 0u64, 0);
    loop {
        let b = black_box(r.fill_buf().unwrap());
        if b.is_empty() {
            break;
        }
        let n = b.len();
        if let Some(check) = reference {
            let i = bytes % check.len();
            assert!(b == &check[i..i + n], "mismatch at {bytes}");
        }
        let mut words = b.chunks_exact(8);
        let mut f = 0u64;
        for chunk in &mut words {
            f = f.wrapping_add(u64::from_le_bytes(chunk.try_into().unwrap()))
        }
        sum = sum.wrapping_add(f);
        for &byte in words.remainder() {
            sum = sum.wrapping_add(byte as u64)
        }
        bytes += n;
        loans += 1;
        r.consume(n);
    }
    drop(r);
    let ns = t.elapsed().as_nanos();
    if log {
        println!("{m}\t{threads}\t{ns}\t{bytes}\t{sum}\t{loans}");
        std::io::stdout().flush().unwrap()
    }
    #[cfg(all(audit, not(stock)))]
    eprintln!("mode {m}: {:?}", fl::report());
    (bytes, sum, loans)
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap().leak();
    let reference = std::fs::read(&a[2]).unwrap();
    let threads = a[3].parse().unwrap();
    let expect = run(data, threads, 0, Some(&reference), false);
    eprintln!("reference {expect:?}");
    #[cfg(not(stock))]
    {
        assert_eq!(run(data, threads, 1, Some(&reference), false), expect);
        eprintln!("oracle {:?}", fl::freeze());
        for m in [2, 3] {
            assert_eq!(run(data, threads, m, Some(&reference), false), expect)
        }
    }
    drop(reference);
    for m in a[4].chars() {
        assert_eq!(
            run(data, threads, m.to_digit(10).unwrap() as usize, None, true),
            expect
        )
    }
}
