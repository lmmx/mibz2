#![forbid(unsafe_code)]
use std::{
    hint::black_box,
    io::{BufRead, Write},
    time::Instant,
};
fn stats() -> [u64; 4] {
    let raw = std::fs::read_to_string("/proc/self/stat").unwrap();
    let a = raw.split_ascii_whitespace().collect::<Vec<_>>();
    [9, 11, 13, 14].map(|j| a[j].parse().unwrap())
}
fn run(
    data: &'static [u8],
    copies: usize,
    n: usize,
    expected: Option<&[u8]>,
) -> (u128, usize, u64, [u64; 4]) {
    let counters = stats();
    let begin = Instant::now();
    let mut r = mibz2::BzReader::parallel_in_memory_as(data, 5, Some(4));
    let mut at = 0;
    let mut loans = 0;
    let mut sum = 0u64;
    loop {
        let b = r.fill_buf().unwrap();
        if b.is_empty() {
            break;
        }
        if let Some(reference) = expected {
            let offset = at % reference.len();
            assert!(b == &reference[offset..offset + b.len()]);
        }
        let mut words = black_box(b).chunks_exact(8);
        for word in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(word.try_into().unwrap()));
        }
        for &byte in words.remainder() {
            sum = sum.wrapping_add(byte as u64);
        }
        at += b.len();
        loans += 1;
        let count = b.len();
        r.consume(count);
    }
    drop(r);
    let wall = begin.elapsed().as_nanos();
    let end = stats();
    assert_eq!((at, loans), (n, 431 * copies));
    (wall, at, sum, std::array::from_fn(|j| end[j] - counters[j]))
}
fn main() {
    #[cfg(earned)]
    mibz2::page_cursor::configure("earn");
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        hook(info);
        std::process::exit(103)
    }));
    let args: Vec<_> = std::env::args().collect();
    let copies = args[3].parse::<usize>().unwrap();
    let data: &'static [u8] = std::fs::read(&args[1]).unwrap().repeat(copies).leak();
    let n = 209_700_196 * copies;
    let want = 9_775_254_206_421_024_466u64.wrapping_mul(copies as u64);
    if args[2] != "-" {
        let reference = std::fs::read(&args[2]).unwrap();
        assert_eq!(reference.len() * copies, n);
        let (_, _, actual, _) = run(data, copies, n, Some(&reference));
        assert_eq!(actual, want);
    }
    println!("ok {n} {want}");
    std::io::stdout().flush().unwrap();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (wall, bytes, sum, [minor, major, user, system]) = run(data, copies, n, None);
        assert_eq!(sum, want);
        let rss = std::fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find(|s| s.starts_with("VmHWM:"))
            .unwrap()
            .split_ascii_whitespace()
            .nth(1)
            .unwrap()
            .parse::<u64>()
            .unwrap();
        println!("{line} {wall} {bytes} {sum} {minor} {major} {user} {system} {rss}");
        std::io::stdout().flush().unwrap();
    }
}
