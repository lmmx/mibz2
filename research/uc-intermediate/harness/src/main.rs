#![forbid(unsafe_code)]
//! Capture harness for research/uc-intermediate (analysis inputs only; never a decoder).
//!
//! `capture CORPUS OUTDIR STEP OFFSET`: every full block (n >= 100,000) of CORPUS whose full-block
//! ordinal o satisfies o % STEP == OFFSET is written as
//!   bNNNN.L    n bytes, the last column, expanded from the front's own run records
//!   bNNNN.T    n bytes, the pre-RLE1 block text from the shipped Open `invert_runs`, checked
//!              against an independent psi walk, then RLE1-decoded and CRC-checked
//!   bNNNN.sa   n u32 LE, time[row] = text position of the rotation in that row
//!   bNNNN.lcp  n u32 LE, lcp[row] = common prefix of cyclic rotations at rows row-1 and row
//! and one manifest line: ordinal, file block index, n, primary, crc, maximal L runs, run records.
//! Blocks are processed on all available cores; each output file is written once.
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs, io::Write, sync::Mutex, thread};

struct Raw {
    ord: usize,
    idx: usize,
    n: usize,
    p: u32,
    crc: u32,
    r: Runs,
}

fn put_u32(path: String, v: &[u32]) {
    let mut bytes = Vec::with_capacity(v.len() * 4);
    for x in v {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn scan(path: &str, step: usize, offset: usize, k: Kernels) -> Vec<Raw> {
    let data = fs::read(path).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();
    let (mut out, mut idx, mut ord) = (Vec::new(), 0usize, 0usize);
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
        let mut r = Runs::default();
        let n = runs::front(&b, &mut r, k).unwrap();
        if env::var("UC_LIST").is_ok() {
            println!("{idx}\t{n}\t{}", r.records().len());
        }
        if n >= 100_000 {
            if ord % step == offset {
                out.push(Raw { ord, idx, n, p: b.orig_ptr, crc: b.crc, r });
            }
            ord += 1;
        }
        idx += 1;
    }
    out
}

fn one(blk: &Raw, outdir: &str, k: Kernels) -> String {
    let n = blk.n;
    let mut l = Vec::with_capacity(n);
    for &rec in blk.r.records() {
        let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as usize);
        l.extend(std::iter::repeat(c).take(w));
    }
    assert_eq!(l.len(), n, "block {} records expand to n", blk.ord);
    let mut open = OpenCells::default();
    let mut t = Vec::new();
    assert!(open.invert_runs(&blk.r, n, blk.p, &mut t, k), "Open refused block {}", blk.ord);
    let mut post = Vec::new();
    rle::unrle(&t, &mut post, k).unwrap();
    assert_eq!(crc::crc32(&post, k), blk.crc, "block {} CRC", blk.ord);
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
    let mut f = vec![0u8; n];
    for c in 0..256usize {
        for j in cnt[c]..cnt[c + 1] {
            f[j] = c as u8;
        }
    }
    let mut sa = vec![u32::MAX; n];
    let mut x = blk.p as usize;
    for time in 0..n {
        assert_eq!(sa[x], u32::MAX, "block {} not a single cycle", blk.ord);
        assert_eq!(f[x], t[time], "block {} F/T at time {time}", blk.ord);
        sa[x] = time as u32;
        x = psi[x] as usize;
    }
    assert_eq!(x, blk.p as usize);
    let mut isa = vec![0u32; n];
    for row in 0..n {
        isa[sa[row] as usize] = row as u32;
    }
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
    let runs_max = (0..n).filter(|&i| i == 0 || l[i] != l[i - 1]).count();
    let stem = format!("{outdir}/b{:04}", blk.ord);
    fs::write(format!("{stem}.L"), &l).unwrap();
    fs::write(format!("{stem}.T"), &t).unwrap();
    put_u32(format!("{stem}.sa"), &sa);
    put_u32(format!("{stem}.lcp"), &lcp);
    format!("{}\t{}\t{}\t{}\t{}\t{}\t{}", blk.ord, blk.idx, n, blk.p, blk.crc, runs_max, blk.r.records().len())
}

fn main() {
    let a: Vec<String> = env::args().collect();
    if a.len() < 5 || a[1] != "capture" {
        eprintln!("usage: capture CORPUS OUTDIR STEP OFFSET");
        std::process::exit(2);
    }
    let (corpus, outdir) = (&a[2], &a[3]);
    let (step, offset): (usize, usize) = (a[4].parse().unwrap(), a[5].parse().unwrap());
    let k = Kernels::detect();
    fs::create_dir_all(outdir).unwrap();
    let blocks = scan(corpus, step, offset, k);
    let jobs = Mutex::new(blocks.iter().collect::<Vec<_>>());
    let lines = Mutex::new(Vec::new());
    let workers = thread::available_parallelism().map_or(1, |n| n.get());
    thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let Some(b) = jobs.lock().unwrap().pop() else { break };
                let line = one(b, outdir, k);
                lines.lock().unwrap().push((b.ord, line));
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    let mut man = fs::File::create(format!("{outdir}/manifest.tsv")).unwrap();
    writeln!(man, "ord\tidx\tn\tprimary\tcrc\truns\trecords").unwrap();
    for (_, l) in &lines {
        writeln!(man, "{l}").unwrap();
    }
    eprintln!("{} full blocks captured to {outdir}", lines.len());
}
