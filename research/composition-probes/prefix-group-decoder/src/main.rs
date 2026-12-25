#![forbid(unsafe_code)]
//! `small`: every binary column through length 10 and ternary through 6, every origPtr, against the plain
//! inverse. `check PATH`: all Open blocks of the corpus against Open's `invert_runs`. `time PATH`: the paired
//! comparison frozen in PLAN.md. `phases PATH`: one instrumented pass.
mod lift;
mod pg;

use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs, hint::black_box, time::Instant};

struct Block {
    id: usize,
    n: usize,
    p: u32,
    crc: u32,
    r: Runs,
}

fn load(path: &str, k: Kernels) -> Vec<Block> {
    let tsv = fs::read_to_string("../../cost-map/results/block-costs.tsv").unwrap();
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
                // the next stream's header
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

fn plain(l: &[u8], mut p: usize) -> Vec<u8> {
    let mut psi: Vec<usize> = (0..l.len()).collect();
    psi.sort_by_key(|&x| l[x]);
    let mut out = Vec::new();
    for _ in 0..l.len() {
        p = psi[p];
        out.push(l[p]);
    }
    out
}

fn small() {
    let mut pg = pg::Pg::default();
    let mut out = Vec::new();
    let mut count = 0u64;
    for (q, lim) in [(2usize, 10u32), (3, 6)] {
        for n in 1..=lim {
            for mut a in 0..q.pow(n) {
                let l: Vec<u8> = (0..n)
                    .map(|_| {
                        let c = (a % q) as u8;
                        a /= q;
                        c
                    })
                    .collect();
                let r: Vec<u16> = l.iter().map(|&c| (c as u16) << 8 | 1).collect();
                for p in 0..n {
                    let want = plain(&l, p as usize);
                    for penalty in [1, 2, 4, 8] {
                        for lanes in [false, true] {
                            pg.invert(&r, n, p, penalty, lanes, &mut out);
                            assert_eq!(out, want, "L {l:?} p {p} penalty {penalty} lanes {lanes}");
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    println!("{count} exact small inversions (binary <= 10, ternary <= 6, every origPtr, penalty 1/2/4/8, both walks)");
}

fn check(path: &str) {
    let k = Kernels::detect();
    let blocks = load(path, k);
    let mut open = OpenCells::default();
    let mut pg = pg::Pg::default();
    let (mut a, mut b, mut c) = (Vec::new(), Vec::new(), Vec::new());
    let mut tot = pg::Counts::default();
    let mut peak = 0u64;
    let mut nn = 0u64;
    println!("id,n,runs,cells,contacts,live_cells,cycles_cut,terminals,terminal_pieces,items_moved,parts,book,long,max_d,scratch");
    for blk in &blocks {
        assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
        for lanes in [false, true] {
            pg.invert(blk.r.records(), blk.n as u32, blk.p, 8, lanes, &mut b);
            assert!(a == b, "block {} lanes {lanes}", blk.id);
        }
        c.clear();
        rle::unrle(&b, &mut c, k).unwrap();
        assert_eq!(crc::crc32(&c, k), blk.crc, "block {} CRC", blk.id);
        let x = pg.counts;
        println!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            blk.id, blk.n, x.runs, x.cells, x.contacts, x.live_cells, x.cycles_cut, x.terminals, x.terminal_pieces,
            x.items_moved, x.parts, x.book, x.long, x.max_d, x.scratch_bytes
        );
        nn += blk.n as u64;
        tot.runs += x.runs;
        tot.cells += x.cells;
        tot.contacts += x.contacts;
        tot.live_cells += x.live_cells;
        tot.cycles_cut += x.cycles_cut;
        tot.terminals += x.terminals;
        tot.terminal_pieces += x.terminal_pieces;
        tot.items_moved += x.items_moved;
        tot.parts += x.parts;
        tot.book += x.book;
        tot.long += x.long;
        tot.max_d = tot.max_d.max(x.max_d);
        peak = peak.max(x.scratch_bytes);
    }
    eprintln!(
        "{} Open blocks, {} rows, all equal to Open and CRC-checked\ntotals {:?}\npeak scratch {} bytes",
        blocks.len(),
        nn,
        tot,
        peak
    );
}

fn time(path: &str, rounds: usize) {
    let k = Kernels::detect();
    let blocks = load(path, k);
    let mut open = OpenCells::default();
    let mut pg = pg::Pg::default();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    println!("round,open_ns,pg_ns,ratio");
    let mut ratios = Vec::new();
    for round in 0..rounds {
        let (mut to, mut tp) = (0u64, 0u64);
        for (i, blk) in blocks.iter().enumerate() {
            let flip = (i + round) % 2 == 1;
            for arm in 0..2 {
                let use_pg = (arm == 0) == flip;
                let t0 = Instant::now();
                if use_pg {
                    pg.invert(blk.r.records(), blk.n as u32, blk.p, 8, true, &mut b);
                    black_box(&b);
                    tp += t0.elapsed().as_nanos() as u64;
                } else {
                    assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
                    black_box(&a);
                    to += t0.elapsed().as_nanos() as u64;
                }
            }
        }
        let ratio = tp as f64 / to as f64;
        println!("{round},{to},{tp},{ratio:.4}");
        if round > 0 {
            ratios.push(ratio);
        }
    }
    ratios.sort_by(|x, y| x.partial_cmp(y).unwrap());
    eprintln!(
        "median P/Open {:.4} over {} rounds, range [{:.4}, {:.4}]",
        ratios[ratios.len() / 2],
        ratios.len(),
        ratios[0],
        ratios[ratios.len() - 1]
    );
}

fn phases(path: &str) {
    let k = Kernels::detect();
    let blocks = load(path, k);
    let mut open = OpenCells::default();
    let mut pg = pg::Pg::default();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    // warm
    for blk in &blocks {
        pg.invert(blk.r.records(), blk.n as u32, blk.p, 8, true, &mut b);
        assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
    }
    pg.instrument = true;
    pg.phases = pg::Phases::default();
    pg.lift.ns = [0; 3];
    let mut contacts = 0u64;
    let mut units = 0u64;
    let mut items = 0u64;
    let mut terms = 0u64;
    let t0 = Instant::now();
    for blk in &blocks {
        pg.invert(blk.r.records(), blk.n as u32, blk.p, 8, true, &mut b);
        contacts += pg.counts.contacts;
        units += pg.counts.queue_units;
        items += pg.counts.items_moved;
        terms += pg.counts.terminals;
    }
    let total = t0.elapsed().as_nanos() as u64;
    let t1 = Instant::now();
    for blk in &blocks {
        assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
    }
    let to = t1.elapsed().as_nanos() as u64;
    let ph = pg.phases;
    let ms = |x: u64| x as f64 / 1e6;
    println!("phase,ms");
    for (name, v) in [
        ("lift", ph.lift),
        ("contacts", ph.contacts),
        ("forest", ph.forest),
        ("bitmap", ph.bitmap),
        ("queue", ph.queue),
        ("book", ph.book),
        ("words", ph.words),
        ("emit_incl_copy", ph.emit),
        ("of_which_copy", ph.copy),
    ] {
        println!("{name},{:.3}", ms(v));
    }
    println!("pg_total,{:.3}", ms(total));
    let l = pg.lift.ns;
    println!("lift_choose,{:.3}\nlift_sweep,{:.3}\nlift_sort_label,{:.3}", ms(l[0]), ms(l[1]), ms(l[2]));
    println!("open_total,{:.3}", ms(to));
    println!(
        "queue ns/contact {:.3}, ns/item moved {:.3}, ns/terminal {:.3}; contacts {contacts} items {items} units {units} terminals {terms}",
        ph.queue as f64 / contacts as f64,
        ph.queue as f64 / items as f64,
        ph.queue as f64 / terms as f64
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("small") => small(),
        Some("check") => check(&args[2]),
        Some("time") => time(&args[2], args.get(3).map_or(11, |s| s.parse().unwrap())),
        Some("phases") => phases(&args[2]),
        _ => eprintln!("usage: small | check PATH | time PATH [ROUNDS] | phases PATH"),
    }
}
