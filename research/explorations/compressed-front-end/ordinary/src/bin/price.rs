//! usage: price WHAT FILE BLOCKS INDEX...: one stage by itself on each block listed, for `trace` and `sim`; mark 9 is the last block's
//! and 109 the others'. WHAT: `loop` the shipped fill, `rows` this one; `scan` Open's question by the shipped scan, `count` and
//! `bound` by vectors (once each). `loop:N` and `rows:N`: a short block, of the records from the middle of this one on, N rows of them or a few more.
use cfe_ordinary::{admit, rows};
use mibz2::cfe::{mark, on, within_cap, Records, Syms};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let list = std::fs::read_to_string(&a[2]).unwrap();
    let bits: Vec<Vec<u64>> = list.lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    let picked: Vec<usize> = a[3..].iter().map(|x| x.parse().unwrap()).collect();
    let mut r = Records::default();
    let (what, first) = a[0].split_once(':').map_or((a[0].as_str(), usize::MAX), |(w, n)| (w, n.parse().unwrap()));
    let mut out: Vec<u32> = Vec::with_capacity(900_064);
    let mut sum = 0u64;
    let syms: Vec<Syms> = picked.iter().map(|&b| Syms::read(&d, bits[b][2], bits[b][1] as u32).unwrap()).collect();
    for (i, s) in syms.iter().enumerate() {
        r.front(s).unwrap();
        if first < r.n {
            let mut left = first;
            let mut v = Vec::new();
            for &x in &r.records()[r.records().len() / 2..] {
                v.push(x);
                left = left.saturating_sub(usize::from(x & 255));
                if left == 0 {
                    break;
                }
            }
            r.made(&v);
        }
        let (n, p, next) = (r.n, s.orig_ptr(), r.next());
        let v = r.records();
        let m = 256_000.min((n as u64 * 27 / 100) as u32);
        on(true, if i + 1 == picked.len() { 0 } else { 100 });
        // the records come from the stage before
        sum += v.iter().map(|&x| u64::from(x)).sum::<u64>();
        out.clear();
        mark(9);
        // SAFETY: the front's records; the CPU has AVX2
        unsafe {
            match what {
                "loop" => r.fill_trusted(next, &mut out),
                "rows" => rows::fill(v, n as u32, next, &mut out),
                "scan" => sum += u64::from(within_cap(v, p, m, 16_384)),
                "count" => sum += admit::count(v, m, 16_384).map_or(2, u64::from),
                "bound" => sum += u64::from(admit::surely_over(v, m)),
                x => panic!("{x}"),
            }
        }
        mark(0);
        sum += out.get(n / 2).map_or(0, |&x| u64::from(x));
        println!("block {}: {} records, {n} rows", picked[i], v.len());
    }
    println!("{sum}");
}
