//! Critical-path screen of `runs::front_avx2_u8` (MTF/RLE2 front, records route) on a copied
//! kernel, claim `hot-loop-chain-mtf-front`.
//!
//! Input: every records-route, pos256-free block (the blocks `front_compact` hands to
//! `front_avx2_u8`) dumped at the pin by `../dump.rs`: `[max_len u32][m u32][eob u32]
//! [seq_to_unseq 256][bytes m]`.
//!
//!   front-screen census DUMP
//!   front-screen check DUMP ARMS
//!   front-screen time DUMP ROUNDS ARMS      (A is always timed and is the ratio's base)
//!   front-screen fuzz SEED ARMS N            (synthetic blocks, refusals included)
//!   front-screen diag DUMP ROUNDS ARMS      (as time, without the exactness check: D* arms)
use common::block::CompactSymbols;
use common::Runs;
use std::time::Instant;

mod a;
mod common;
pub use common::block;
mod variants;

pub struct Blk {
    pub b: CompactSymbols,
    pub bytes: Vec<u8>,
}

fn load(path: &str) -> Vec<Blk> {
    let d = std::fs::read(path).unwrap();
    let mut i = 0;
    let rd = |i: &mut usize| -> u32 {
        let v = u32::from_le_bytes(d[*i..*i + 4].try_into().unwrap());
        *i += 4;
        v
    };
    let mut out = Vec::new();
    while i < d.len() {
        let max_len = rd(&mut i) as usize;
        let m = rd(&mut i) as usize;
        let eob = rd(&mut i) as u16;
        let seq_to_unseq: [u8; 256] = d[i..i + 256].try_into().unwrap();
        i += 256;
        let bytes = d[i..i + m].to_vec();
        i += m;
        out.push(Blk {
            b: CompactSymbols {
                seq_to_unseq,
                eob,
                max_len,
            },
            bytes,
        });
    }
    out
}

pub type Front = unsafe fn(&CompactSymbols, &[u8], &mut Runs) -> Option<usize>;

fn arms() -> Vec<(&'static str, Front)> {
    let mut v: Vec<(&'static str, Front)> = vec![("A", a::front_avx2_u8 as Front)];
    v.extend(variants::arms());
    v
}

fn pick(names: &str) -> Vec<(&'static str, Front)> {
    let all = arms();
    names
        .split(',')
        .map(|n| {
            *all.iter()
                .find(|(a, _)| *a == n)
                .unwrap_or_else(|| panic!("no arm {n}"))
        })
        .collect()
}

fn census(blocks: &[Blk]) {
    // literal ranks, same-word vs next-word successors, long runs, symbols, rows
    let (mut lits, mut near, mut far, mut same_word, mut longs, mut syms, mut rows, mut runsyms) =
        (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut gap_hist = [0u64; 66];
    let mut r = Runs::default();
    for blk in blocks {
        let n = unsafe { a::front_avx2_u8(&blk.b, &blk.bytes, &mut r) }.unwrap();
        rows += n as u64;
        syms += blk.bytes.len() as u64;
        longs += r.runs.iter().filter(|&&x| (x & 0xff) == 127).count() as u64;
        let mut prev: Option<usize> = None;
        for (i, &s) in blk.bytes.iter().enumerate() {
            if s <= 1 {
                runsyms += 1;
                continue;
            }
            lits += 1;
            if s < 33 {
                near += 1
            } else {
                far += 1
            }
            if let Some(p) = prev {
                if p / 64 == i / 64 {
                    same_word += 1;
                }
                gap_hist[(i - p).min(65)] += 1;
            }
            prev = Some(i);
        }
    }
    // runs (literal or opening) by total rows: consecutive records of one byte are one run
    let (mut le127, mut le254, mut gt254, mut nruns) = (0u64, 0u64, 0u64, 0u64);
    for blk in blocks {
        unsafe { a::front_avx2_u8(&blk.b, &blk.bytes, &mut r) }.unwrap();
        let mut i = 0;
        while i < r.runs.len() {
            let c = r.runs[i] >> 8;
            let mut tot = 0u32;
            while i < r.runs.len() && r.runs[i] >> 8 == c {
                tot += (r.runs[i] & 0xff) as u32;
                i += 1;
            }
            nruns += 1;
            match tot {
                0..=127 => le127 += 1,
                128..=254 => le254 += 1,
                _ => gt254 += 1,
            }
        }
    }
    println!(
        "runs\t{nruns}\nruns_le127\t{le127}\t{:.4}\nruns_128_254\t{le254}\t{:.4}\nruns_gt254\t{gt254}\t{:.4}",
        le127 as f64 / nruns as f64,
        le254 as f64 / nruns as f64,
        gt254 as f64 / nruns as f64
    );
    println!("blocks\t{}", blocks.len());
    println!("symbols\t{syms}\nrun_symbols\t{runsyms}\nliterals\t{lits}\nrows\t{rows}");
    println!(
        "near_moves(s<33)\t{near}\t{:.4}\nfar_moves(s>=33)\t{far}\t{:.4}",
        near as f64 / lits as f64,
        far as f64 / lits as f64
    );
    println!(
        "next_literal_same_word\t{same_word}\t{:.4}",
        same_word as f64 / lits as f64
    );
    println!("records_of_127\t{longs}");
    println!(
        "symbols_per_literal\t{:.3}\nrows_per_literal\t{:.3}",
        syms as f64 / lits as f64,
        rows as f64 / lits as f64
    );
    let tot: u64 = gap_hist.iter().sum();
    let mut acc = 0u64;
    for (g, &c) in gap_hist.iter().enumerate().skip(1) {
        acc += c;
        if c > 0 && (g <= 8 || g == 65) {
            println!(
                "gap\t{}\t{c}\t{:.4}\tcum {:.4}",
                if g == 65 { ">=65".into() } else { g.to_string() },
                c as f64 / tot as f64,
                acc as f64 / tot as f64
            );
        }
    }
}

fn check(blocks: &[Blk], arms: &[(&'static str, Front)]) -> bool {
    let mut ok = true;
    let mut ra = Runs::default();
    let mut rv = Runs::default();
    for (name, f) in arms {
        let mut bad = 0;
        for (i, blk) in blocks.iter().enumerate() {
            let na = unsafe { a::front_avx2_u8(&blk.b, &blk.bytes, &mut ra) };
            // a dirty scratch: the variant must not depend on its previous contents
            rv.runs.clear();
            rv.runs.extend((0..64).map(|x| x as u16 * 997));
            rv.counts = [0xdead; 256];
            let nv = unsafe { f(&blk.b, &blk.bytes, &mut rv) };
            if na != nv || (na.is_some() && !ra.same(&rv)) {
                if bad < 3 {
                    eprintln!("{name}: block {i} differs (A {na:?}, arm {nv:?})");
                }
                bad += 1;
            }
        }
        let recs: usize = blocks
            .iter()
            .map(|b| {
                unsafe { a::front_avx2_u8(&b.b, &b.bytes, &mut ra) };
                ra.runs.len()
            })
            .sum();
        println!(
            "{name}\t{}\t{bad} of {} blocks differ ({recs} records)",
            if bad == 0 { "EXACT" } else { "DIFFERS" },
            blocks.len()
        );
        ok &= bad == 0;
    }
    ok
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn time(blocks: &[Blk], rounds: usize, arms: &[(&'static str, Front)], diag: bool) {
    let mut set: Vec<(&'static str, Front)> = vec![("A", a::front_avx2_u8 as Front)];
    set.extend(arms.iter().filter(|(n, _)| *n != "A").copied());
    if !diag && !check(blocks, &set) {
        panic!("an arm is not exact: no timing");
    }
    let lits: u64 = blocks
        .iter()
        .map(|b| b.bytes.iter().filter(|&&s| s > 1).count() as u64)
        .sum();
    let k = set.len();
    let mut r = Runs::default();
    let mut ns = vec![Vec::new(); k];
    // warm round, then `rounds` rounds, the arms' order rotated each round
    for round in 0..=rounds {
        let mut this = vec![0f64; k];
        for j in 0..k {
            let ai = (j + round) % k;
            let f = set[ai].1;
            let t = Instant::now();
            let mut sink = 0usize;
            for blk in blocks {
                sink += unsafe { f(&blk.b, std::hint::black_box(&blk.bytes), &mut r) }.unwrap();
            }
            this[ai] = t.elapsed().as_nanos() as f64;
            std::hint::black_box(sink);
        }
        if round > 0 {
            for ai in 0..k {
                ns[ai].push(this[ai]);
            }
            println!(
                "round\t{round}\t{}",
                (0..k)
                    .map(|ai| format!("{}={:.3}ms", set[ai].0, this[ai] / 1e6))
                    .collect::<Vec<_>>()
                    .join("\t")
            );
        }
    }
    println!("arm\tmedian_ms\tns_per_literal\tpaired_vs_A\tmin\tmax");
    for ai in 0..k {
        let mut ratios: Vec<f64> = (0..rounds).map(|i| ns[ai][i] / ns[0][i]).collect();
        let lo = ratios.iter().cloned().fold(f64::MAX, f64::min);
        let hi = ratios.iter().cloned().fold(0.0, f64::max);
        let pr = median(&mut ratios);
        let mut t = ns[ai].clone();
        let m = median(&mut t);
        println!(
            "{}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}",
            set[ai].0,
            m / 1e6,
            m / lits as f64,
            pr,
            lo,
            hi
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt")
    );
    let blocks = if args[1] == "fuzz" { Vec::new() } else { load(&args[2]) };
    match args[1].as_str() {
        "census" => census(&blocks),
        "fuzz" => {
            // ARG2 is a seed, not a dump: synthetic blocks that exercise the refusals (long
            // counts, max_len), far moves, long runs and word and tile edges
            let mut x: u64 = args[2].parse().unwrap();
            let mut rnd = move || {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x
            };
            let n: usize = args[4].parse().unwrap();
            let mut bl = Vec::new();
            for _ in 0..n {
                let m = 1 + (rnd() % 9000) as usize;
                let mode = rnd() % 4;
                let mut bytes = Vec::with_capacity(m);
                while bytes.len() < m {
                    let r = rnd() % 100;
                    if r < 40 {
                        // a count: 1..k run symbols, k rarely past 21
                        let k = if rnd() % 4000 == 0 { 1 + rnd() % 26 } else if rnd() % 64 == 0 { 7 + rnd() % 4 } else { 1 + rnd() % 4 };
                        for _ in 0..k {
                            bytes.push((rnd() & 1) as u8);
                        }
                        // a literal after it (two counts in a row are one longer count)
                        bytes.push(2 + (rnd() % 31) as u8);
                    } else if r < 90 || mode == 0 {
                        bytes.push(2 + (rnd() % 31) as u8);
                    } else {
                        bytes.push(33 + (rnd() % 223) as u8);
                    }
                }
                bytes.truncate(m);
                let mut s2u: [u8; 256] = std::array::from_fn(|i| i as u8);
                for i in (1..256).rev() {
                    s2u.swap(i, (rnd() % (i as u64 + 1)) as usize);
                }
                if mode == 3 {
                    s2u[(rnd() % 256) as usize] = s2u[(rnd() % 256) as usize];
                }
                let max_len = if mode == 2 { (rnd() % (8 * m as u64 + 1)) as usize } else { 900_000 };
                let eob = (2 + rnd() % 256) as u16;
                bl.push(Blk { b: CompactSymbols { seq_to_unseq: s2u, eob, max_len }, bytes });
            }
            let mut none = 0;
            let mut r = Runs::default();
            for b in &bl {
                none += unsafe { a::front_avx2_u8(&b.b, &b.bytes, &mut r) }.is_none() as usize;
            }
            println!("fuzz: {n} synthetic blocks, {none} refused by A");
            if !check(&bl, &pick(&args[3])) {
                std::process::exit(1)
            }
        }
        "check" => {
            if !check(&blocks, &pick(&args[3])) {
                std::process::exit(1)
            }
        }
        "time" => time(&blocks, args[3].parse().unwrap(), &pick(&args[4]), false),
        // attribution: arms that are not exact (D*) timed without the check
        "diag" => time(&blocks, args[3].parse().unwrap(), &pick(&args[4]), true),
        _ => panic!("census|check|time"),
    }
}
