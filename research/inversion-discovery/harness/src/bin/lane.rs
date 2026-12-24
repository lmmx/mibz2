#![forbid(unsafe_code)]
//! Narrow native lane: a survivor's constructor/replay beside Open, on the same blocks.
//! `check CORPUS [CAND]`: candidate output == Open's invert_runs, byte for byte, then RLE1 + CRC.
//! `time CORPUS [CAND] [ROUNDS]`: paired, alternating order, first round discarded, median ratio.
//! Candidates implement `Cand`; they see only the maximal runs, n and the primary row.
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs, hint::black_box, time::Instant};

pub trait Cand {
    fn name(&self) -> &'static str;
    /// runs: maximal L runs (byte, width) in L order; must write the n pre-RLE1 bytes to out
    fn invert(&mut self, runs: &[(u8, u32)], n: usize, p: usize, out: &mut Vec<u8>);
}

/// Reference: the plain forward walk (psi), for scaffolding checks
#[derive(Default)]
struct Plain {
    psi: Vec<u32>,
}
impl Cand for Plain {
    fn name(&self) -> &'static str {
        "plain"
    }
    fn invert(&mut self, runs: &[(u8, u32)], n: usize, p: usize, out: &mut Vec<u8>) {
        let mut cnt = [0usize; 257];
        for &(c, w) in runs {
            cnt[c as usize + 1] += w as usize;
        }
        for c in 0..256 {
            cnt[c + 1] += cnt[c];
        }
        self.psi.resize(n, 0);
        let mut next = cnt;
        let mut i = 0u32;
        for &(c, w) in runs {
            for _ in 0..w {
                self.psi[next[c as usize]] = i;
                next[c as usize] += 1;
                i += 1;
            }
        }
        // F[x] by bucket: byte of row x
        out.clear();
        out.reserve(n);
        let mut x = p;
        for _ in 0..n {
            // first byte of row x: bucket search (scaffolding only)
            let c = cnt.partition_point(|&s| s <= x) - 1;
            out.push(c as u8);
            x = self.psi[x] as usize;
        }
    }
}

struct Block {
    id: usize,
    n: usize,
    p: u32,
    crc: u32,
    r: Runs,
    maximal: Vec<(u8, u32)>,
}

fn load(path: &str, costs: &str, k: Kernels) -> Vec<Block> {
    let tsv = fs::read_to_string(costs).unwrap();
    let open: Vec<bool> = tsv.lines().skip(1).map(|r| r.split('\t').nth(1) == Some("1")).collect();
    let data = fs::read(path).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();
    let mut blocks = Vec::new();
    let mut id = 0;
    while bit + 48 < data.len() as u64 * 8 {
        let mut br = Bits::at(&data, bit);
        let Ok(item) = read_item(&mut br, 9, Vec::new()) else { break };
        bit = br.bit_pos();
        let b = match item {
            Item::End(_) => {
                bit = bit.div_ceil(8) * 8 + 32;
                if bit + 48 >= data.len() as u64 * 8 {
                    break;
                }
                continue;
            }
            Item::Block(b) => b,
        };
        if open.get(id) == Some(&true) {
            let mut r = Runs::default();
            let n = runs::front(&b, &mut r, k).unwrap();
            let mut maximal: Vec<(u8, u32)> = Vec::new();
            for &rec in r.records() {
                let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as u32);
                match maximal.last_mut() {
                    Some(last) if last.0 == c => last.1 += w,
                    _ => maximal.push((c, w)),
                }
            }
            blocks.push(Block { id, n, p: b.orig_ptr, crc: b.crc, r, maximal });
        }
        id += 1;
    }
    blocks
}

fn cand(name: &str) -> Box<dyn Cand> {
    match name {
        "plain" => Box::new(Plain::default()),
        other => panic!("unknown candidate {other}"),
    }
}

fn check(path: &str, costs: &str, name: &str, limit: usize) {
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    let mut open = OpenCells::default();
    let mut c = cand(name);
    let (mut a, mut b, mut post) = (Vec::new(), Vec::new(), Vec::new());
    for blk in blocks.iter().take(limit) {
        assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
        c.invert(&blk.maximal, blk.n, blk.p as usize, &mut b);
        assert!(a == b, "block {} differs from Open", blk.id);
        post.clear();
        rle::unrle(&b, &mut post, k).unwrap();
        assert_eq!(crc::crc32(&post, k), blk.crc, "block {} CRC", blk.id);
    }
    eprintln!("{}: {} blocks equal to Open and CRC-checked", c.name(), blocks.len().min(limit));
}

fn time(path: &str, costs: &str, name: &str, rounds: usize) {
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    let mut open = OpenCells::default();
    let mut c = cand(name);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    println!("round,open_ns,cand_ns,ratio");
    let mut ratios = Vec::new();
    for round in 0..rounds {
        let (mut to, mut tc) = (0u64, 0u64);
        for (i, blk) in blocks.iter().enumerate() {
            let flip = (i + round) % 2 == 1;
            for arm in 0..2 {
                let use_c = (arm == 0) == flip;
                let t0 = Instant::now();
                if use_c {
                    c.invert(&blk.maximal, blk.n, blk.p as usize, &mut b);
                    black_box(&b);
                    tc += t0.elapsed().as_nanos() as u64;
                } else {
                    assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
                    black_box(&a);
                    to += t0.elapsed().as_nanos() as u64;
                }
            }
        }
        let ratio = tc as f64 / to as f64;
        println!("{round},{to},{tc},{ratio:.4}");
        if round > 0 {
            ratios.push(ratio);
        }
    }
    ratios.sort_by(|x, y| x.partial_cmp(y).unwrap());
    if !ratios.is_empty() {
        eprintln!("median cand/Open {:.4} over {} rounds, range [{:.4}, {:.4}]", ratios[ratios.len() / 2], ratios.len(), ratios[0], ratios[ratios.len() - 1]);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let costs = env::var("BLOCK_COSTS").unwrap_or_else(|_| "../../cost-map/results/block-costs.tsv".into());
    let name = args.get(3).map_or("plain", |s| s.as_str());
    match args.get(1).map(|s| s.as_str()) {
        Some("check") => check(&args[2], &costs, name, args.get(4).map_or(usize::MAX, |s| s.parse().unwrap())),
        Some("time") => time(&args[2], &costs, name, args.get(4).map_or(11, |s| s.parse().unwrap())),
        _ => eprintln!("usage: check CORPUS [CAND] [LIMIT] | time CORPUS [CAND] [ROUNDS]"),
    }
}
