#![forbid(unsafe_code)]
//! Campaign capture and baseline harness (research/inversion-discovery).
//!
//! `extract CORPUS OUTDIR`: every Open-routed block of the pinned corpus (the cost map's
//! block-costs.tsv routing), written once as immutable shared input:
//!   bNNN.L   n bytes, the last column, expanded from Open's own run records
//!   bNNN.T   n bytes, the pre-RLE1 block text, from Open's `invert_runs`, CRC-checked after RLE1
//!   bNNN.sa  n u32 LE, time[row] = text position of the rotation in that row (SA of rotations)
//!   bNNN.lcp n u32 LE, lcp[row] = common prefix of rotations row-1 and row (0 for row 0), capped at n
//!   manifest.tsv  id, n, primary, crc, runs (maximal L runs), records (Open's run records)
//! `baseline CORPUS ROUNDS`: Open's `invert_runs` alone on those blocks, ns per row, per round.
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs, hint::black_box, io::Write, time::Instant};

struct Block {
    id: usize,
    n: usize,
    p: u32,
    crc: u32,
    r: Runs,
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
            blocks.push(Block { id, n, p: b.orig_ptr, crc: b.crc, r });
        }
        id += 1;
    }
    blocks
}

fn put_u32(path: String, v: &[u32]) {
    let mut bytes = Vec::with_capacity(v.len() * 4);
    for x in v {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn extract(path: &str, costs: &str, out: &str) {
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    fs::create_dir_all(out).unwrap();
    let mut man = fs::File::create(format!("{out}/manifest.tsv")).unwrap();
    writeln!(man, "id\tn\tprimary\tcrc\truns\trecords").unwrap();
    let mut open = OpenCells::default();
    let (mut t, mut post) = (Vec::new(), Vec::new());
    for blk in &blocks {
        let n = blk.n;
        // L from the run records
        let mut l = Vec::with_capacity(n);
        for &rec in blk.r.records() {
            let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as usize);
            l.extend(std::iter::repeat(c).take(w));
        }
        assert_eq!(l.len(), n, "block {} records expand to n", blk.id);
        assert!(open.invert_runs(&blk.r, n, blk.p, &mut t, k));
        post.clear();
        rle::unrle(&t, &mut post, k).unwrap();
        assert_eq!(crc::crc32(&post, k), blk.crc, "block {} CRC", blk.id);
        // psi: F row j -> L row of the same occurrence (stable); T[i] = F[x_i], x_{i+1} = psi[x_i]
        let mut cnt = [0usize; 257];
        for &c in &l {
            cnt[c as usize + 1] += 1;
        }
        for c in 0..256 {
            cnt[c + 1] += cnt[c];
        }
        let mut psi = vec![0u32; n];
        let mut next = cnt;
        for (i, &c) in l.iter().enumerate() {
            psi[next[c as usize]] = i as u32;
            next[c as usize] += 1;
        }
        let mut sa = vec![u32::MAX; n];
        let mut x = blk.p as usize;
        for time in 0..n {
            assert_eq!(sa[x], u32::MAX, "block {} not a single cycle", blk.id);
            sa[x] = time as u32;
            // F[x] must equal T[time]
            x = psi[x] as usize;
        }
        assert_eq!(x, blk.p as usize);
        // F column check against the text
        let mut f = vec![0u8; n];
        for c in 0..256usize {
            for j in cnt[c]..cnt[c + 1] {
                f[j] = c as u8;
            }
        }
        for row in 0..n {
            assert_eq!(f[row], t[sa[row] as usize], "block {} F/T at row {row}", blk.id);
        }
        // inverse: isa[time] = row
        let mut isa = vec![0u32; n];
        for row in 0..n {
            isa[sa[row] as usize] = row as u32;
        }
        // Kasai on rotations, cap n
        let mut lcp = vec![0u32; n];
        let mut h = 0usize;
        for pos in 0..n {
            let row = isa[pos] as usize;
            if row == 0 {
                h = 0;
                continue;
            }
            let j = sa[row - 1] as usize;
            while h < n && t[(pos + h) % n] == t[(j + h) % n] {
                h += 1;
            }
            lcp[row] = h as u32;
            h = h.saturating_sub(1);
        }
        let mut runs_max = 0usize;
        for i in 0..n {
            if i == 0 || l[i] != l[i - 1] {
                runs_max += 1;
            }
        }
        let stem = format!("{out}/b{:03}", blk.id);
        fs::write(format!("{stem}.L"), &l).unwrap();
        fs::write(format!("{stem}.T"), &t).unwrap();
        put_u32(format!("{stem}.sa"), &sa);
        put_u32(format!("{stem}.lcp"), &lcp);
        writeln!(man, "{}\t{}\t{}\t{}\t{}\t{}", blk.id, n, blk.p, blk.crc, runs_max, blk.r.records().len()).unwrap();
    }
    eprintln!("{} Open blocks extracted to {out}", blocks.len());
}

fn baseline(path: &str, costs: &str, rounds: usize) {
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    let mut open = OpenCells::default();
    let mut a = Vec::new();
    let rows: u64 = blocks.iter().map(|b| b.n as u64).sum();
    println!("round,open_ns,ns_per_row");
    for round in 0..rounds {
        let t0 = Instant::now();
        for blk in &blocks {
            assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
            black_box(&a);
        }
        let ns = t0.elapsed().as_nanos() as u64;
        println!("{round},{ns},{:.4}", ns as f64 / rows as f64);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let costs = env::var("BLOCK_COSTS").unwrap_or_else(|_| "../../cost-map/results/block-costs.tsv".into());
    match args.get(1).map(|s| s.as_str()) {
        Some("extract") => extract(&args[2], &costs, &args[3]),
        Some("baseline") => baseline(&args[2], &costs, args.get(3).map_or(7, |s| s.parse().unwrap())),
        _ => eprintln!("usage: extract CORPUS OUTDIR | baseline CORPUS [ROUNDS]"),
    }
}
