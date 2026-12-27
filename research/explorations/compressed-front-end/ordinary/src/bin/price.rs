//! usage: price WHAT FILE BLOCKS INDEX... | price WHAT made WIDTHS: one stage by itself on each block listed, for `trace` and `sim`; mark 9 is the
//! last block's and 109 the others'. WHAT: `loop` the shipped fill, `rows` this one; `scan` Open's question by the shipped scan, `count` and
//! `bound` by vectors (once each); `quartets` RLE1's runs by the shipped scan, `fours` by the list. `loop:N` and `rows:N`: a short block, of the records from
//! the middle of this one on, N rows of them or a few more. `made`: two blocks of 900,000 rows in runs of the widths given (8, or 1,2,3,4), drawn evenly.
use cfe_ordinary::{admit, fours, rows};
use mibz2::cfe::{find_runs, find_runs_from, mark, on, within_cap, Records, Syms};

enum Block {
    Real(Syms, usize),
    Made(Vec<u16>),
}

fn made(widths: &str) -> Vec<Block> {
    let widths: Vec<u16> = widths.split(',').map(|x| x.parse().unwrap()).collect();
    let mut z = 1u64;
    let mut below = |n: usize| {
        z = z.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (z >> 33) as usize % n
    };
    let mut one = || {
        let (mut v, mut left, mut last) = (Vec::new(), 900_000u32, 99);
        while left > 0 {
            let w = u32::from(widths[below(widths.len())]).min(left);
            let c = below(60) as u16;
            last = if c == last { c + 1 } else { c };
            v.push(last << 8 | w as u16);
            left -= w;
        }
        v
    };
    vec![Block::Made(one()), Block::Made(one())]
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let list: Vec<Block> = if a[1] == "made" {
        made(&a[2])
    } else {
        let d = std::fs::read(&a[1]).unwrap();
        let list = std::fs::read_to_string(&a[2]).unwrap();
        let bits: Vec<Vec<u64>> = list.lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
        a[3..]
            .iter()
            .map(|x| {
                let b: usize = x.parse().unwrap();
                Block::Real(Syms::read(&d, bits[b][2], bits[b][1] as u32).unwrap(), b)
            })
            .collect()
    };
    let mut r = Records::default();
    let (what, first) = a[0].split_once(':').map_or((a[0].as_str(), usize::MAX), |(w, n)| (w, n.parse().unwrap()));
    let mut out: Vec<u32> = Vec::with_capacity(900_064);
    let (mut column, mut found) = (Vec::new(), Vec::with_capacity(900_000 / 4));
    let mut sum = 0u64;
    for (i, b) in list.iter().enumerate() {
        let p = match b {
            Block::Real(s, _) => {
                r.front(s).unwrap();
                s.orig_ptr()
            }
            Block::Made(v) => {
                r.made(v);
                0
            }
        };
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
        if matches!(what, "quartets" | "fours") {
            // the inverted block, by the table and one step at a time
            column.resize(r.n, 0u8);
            let t = r.fill();
            let mut at = p as usize;
            for x in column.iter_mut().rev() {
                *x = t[at] as u8;
                at = (t[at] >> 8) as usize;
            }
        }
        let (n, next) = (r.n, r.next());
        let v = r.records();
        let m = 256_000.min((n as u64 * 27 / 100) as u32);
        on(true, if i + 1 == list.len() { 0 } else { 100 });
        // the stage's input comes from the stage before
        sum += v.iter().map(|&x| u64::from(x)).sum::<u64>() + column.iter().step_by(64).map(|&x| u64::from(x)).sum::<u64>();
        out.clear();
        found.clear();
        mark(9);
        // SAFETY: the front's records or made as it leaves them; the CPU has AVX2, BMI1 and POPCNT
        unsafe {
            match what {
                "loop" => r.fill_trusted(next, &mut out),
                "rows" => rows::fill(v, n as u32, next, &mut out),
                "scan" => sum += u64::from(within_cap(v, p, m, 16_384)),
                "count" => sum += admit::count(v, m, 16_384).map_or(2, u64::from),
                "bound" => sum += u64::from(admit::surely_over(v, m)),
                "quartets" => sum += u64::from(find_runs(&column, &mut found)),
                "fours" => {
                    let from = fours::find(&column, &mut found);
                    sum += u64::from(find_runs_from(&column, &mut found, from));
                }
                x => panic!("{x}"),
            }
        }
        mark(0);
        sum += out.get(n / 2).map_or(0, |&x| u64::from(x)) + found.last().map_or(0, |x| u64::from(x.0));
        let name = if let Block::Real(_, b) = b { format!("block {b}") } else { format!("widths {}", a[2]) };
        println!("{name}: {} records, {n} rows, {:.3} a row{}", v.len(), v.len() as f64 / n as f64, if rows::takes(v.len(), n) { "" } else { ", left to the shipped fill" });
        if !found.is_empty() {
            println!("  {} runs in the inverted block", found.len());
        }
    }
    println!("{sum}");
}
