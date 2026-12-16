#![forbid(unsafe_code)]
use mibz2::{
    decode_parallel,
    placed::{
        contiguous::{self, budget},
        vector,
    },
    Error,
};
use std::{
    hint::black_box,
    io::{self, BufRead, Write},
    time::Instant,
};

fn decode(a: &str, w: usize, input: &[u8]) -> Result<(Vec<u8>, usize), Error> {
    match a {
        "shipped" => decode_parallel(input, w).map(|v| (v, 0)),
        "vector" => vector::decode_whole(input, w, w).map(|(v, f)| (v, if f { 0 } else { w })),
        "linear" => contiguous::decode_whole(input, w, w).map(|(v, f)| (v, if f { 0 } else { w })),
        "budget" | "placed" => budget::probe(input, w, w, usize::MAX),
        "recover" => budget::probe(input, w, w, 48 << 20),
        "guarded" => budget::guarded(input, w),
        _ => panic!("unknown arm"),
    }
}

fn consume(v: &[u8]) -> u64 {
    let mut it = black_box(v).chunks_exact(8);
    let mut sum = 0u64;
    for word in &mut it {
        sum = sum.wrapping_add(u64::from_le_bytes(word.try_into().unwrap()));
    }
    for &c in it.remainder() {
        sum = sum.wrapping_add(c as u64);
    }
    black_box(sum)
}

fn stats() -> [u64; 4] {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let cols = s.split_ascii_whitespace().collect::<Vec<_>>();
    [9, 11, 13, 14].map(|j| cols[j].parse().unwrap())
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let a = &args[1];
    let data = std::fs::read(&args[2]).unwrap();
    let w = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(4);
    if a == "forecast" {
        println!("{:?}", budget::projected(&data, w));
        return;
    }
    if a == "exact" || a == "error" {
        let reference = decode_parallel(&data, w);
        for arm in ["budget", "guarded"] {
            let got = decode(arm, w, &data);
            match (&reference, got) {
                (Ok(v), Ok((out, t))) => {
                    assert!(v == &out);
                    println!(
                        "{arm} {t} {} {} {}",
                        out.len(),
                        out.capacity(),
                        consume(&out)
                    );
                }
                (Err(e), Err(f)) => {
                    assert_eq!(e, &f);
                    println!("{arm} error {f:?}")
                }
                _ => panic!("result mismatch on {arm}"),
            }
        }
        if a == "error" {
            assert!(reference.is_err());
        }
        return;
    }
    if args.len() == 3 || args.get(4).map(String::as_str) == Some("write") {
        let (out, t) = decode(a, w, &data).unwrap();
        if a == "placed" {
            assert!(t > 0);
        }
        if a == "recover" {
            assert_eq!(t, 0);
        }
        eprintln!("width={t} size={} capacity={}", out.len(), out.capacity());
        io::stdout().lock().write_all(&out).unwrap();
        return;
    }
    for line in io::stdin().lock().lines() {
        let num = line.unwrap();
        let initial = stats();
        let start = Instant::now();
        let (out, t) = decode(black_box(a), w, black_box(&data)).unwrap();
        let api = start.elapsed().as_nanos();
        let len = out.len();
        let cap = out.capacity();
        let sum = consume(&out);
        let consumed = start.elapsed().as_nanos();
        drop(out);
        let freed = start.elapsed().as_nanos();
        let current = stats();
        let [minor, major, user, system]: [u64; 4] =
            std::array::from_fn(|i| current[i] - initial[i]);
        let peak = std::fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find(|s| s.starts_with("VmHWM:"))
            .unwrap()
            .split_ascii_whitespace()
            .nth(1)
            .unwrap()
            .parse::<u64>()
            .unwrap();
        println!("{num} {a} {t} {api} {consumed} {freed} {len} {sum} {cap} {minor} {major} {user} {system} {peak}");
        io::stdout().flush().unwrap();
    }
}
