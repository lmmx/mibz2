//! selector-boundary-price: the causal price of a coalesced selector run.
//!
//! Each captured block is re-encoded with the SAME symbols under the SAME tables, its full
//! 50-symbol groups stably sorted by table (the last group, which holds the end, stays last).
//! Every symbol keeps its code, so symbols, bits and tables are equal; only run boundaries go.
//!   O  the original order, re-encoded (must equal the captured bits)
//!   S  grouped stream, one run a table: no boundaries
//!   C  grouped stream, but cut into the original runs' lengths: run ends without table switches
//!   K  grouped stream, cut into runs of one constant length (the block's mean run)
//! O - C is the table switch, C - S the run end, O - S the whole boundary.
use crate::a::bits::Reg;
use crate::a::huff::{Patches, CHUNK_LEN};
use crate::sink::SymBuf;
use crate::{load, run_arm, Block, MAX_GROUPS};
use std::time::Instant;

struct Codes(Vec<(u32, u32)>);

fn codes(t: &crate::a::huff::Huff) -> Codes {
    let mut out = vec![(0u32, 0u32); t.alpha as usize];
    let mut a = 0i64;
    for l in t.min_len..=20 {
        let hi = t.limit[l as usize] as i64;
        // lengths past the longest have a zero limit: their range is empty
        for p in a..=hi {
            let i = p - t.base[l as usize] as i64;
            if (0..t.alpha as i64).contains(&i) {
                out[t.perm[i as usize] as usize] = (p as u32, l);
            }
        }
        a = 2 * a.max(hi + 1);
    }
    Codes(out)
}

#[derive(Default)]
struct Writer {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}
impl Writer {
    fn put(&mut self, v: u32, l: u32) {
        assert!(l > 0);
        self.acc = self.acc << l | v as u64;
        self.n += l;
        while self.n >= 8 {
            self.n -= 8;
            self.out.push((self.acc >> self.n) as u8);
        }
    }
    fn finish(mut self) -> (Vec<u8>, u64) {
        let bits = self.out.len() as u64 * 8 + self.n as u64;
        if self.n > 0 {
            self.out.push((self.acc << (8 - self.n)) as u8);
        }
        (self.out, bits)
    }
}

fn coalesce(g: impl Iterator<Item = u8>) -> Vec<(u8, u16)> {
    let mut v: Vec<(u8, u16)> = Vec::new();
    for g in g {
        match v.last_mut() {
            Some((h, n)) if *h == g => *n += 1,
            _ => v.push((g, 1)),
        }
    }
    v
}

fn encode(b: &Block, codes: &[Option<Codes>], syms: &[u16], order: &[(u8, usize)], runs: Vec<(u8, u16)>) -> (Block, Vec<u16>) {
    let mut w = Writer::default();
    let mut seq = Vec::with_capacity(syms.len());
    let mut gbits = Vec::new();
    for &(g, i) in order {
        gbits.push(w.out.len() as u64 * 8 + w.n as u64);
        let c = codes[g as usize].as_ref().unwrap();
        for &s in &syms[i * 50..(i * 50 + 50).min(syms.len())] {
            let (v, l) = c.0[s as usize];
            w.put(v, l);
            seq.push(s);
        }
    }
    let (mut data, bits) = w.finish();
    // room for the whole-run overrun test at every run, in every cell alike
    data.resize(data.len() + 18_002 * 125 + 64, 0);
    // each run's end state, refilled; the last run (it holds the end) gets none
    let mut ends = Vec::new();
    let mut at = 0usize;
    for &(_, n) in &runs {
        at += n as usize;
        ends.push(match gbits.get(at) {
            Some(&bit) if at < order.len() => {
                let mut r = crate::a::bits::Bits::at(&data, bit);
                r.refill();
                r.parts().1
            }
            _ => Reg { pos: 0, buf: 0, live: 0 },
        });
    }
    let mut tables: Box<[crate::a::huff::Huff; MAX_GROUPS]> = Box::new(std::array::from_fn(|_| Default::default()));
    for (t, s) in tables.iter_mut().zip(b.tables.iter()) {
        *t = s.copy();
    }
    let end = Reg { pos: (bits as usize + 63) / 8, buf: 0, live: (((bits as usize + 63) / 8) * 8 - bits as usize) as u32 };
    let nb = vec![std::cell::Cell::new(0); runs.len()];
    (Block { runs, tables, r0: Reg { pos: 0, buf: 0, live: 0 }, data, end, ok: true, ends, nb }, seq)
}

fn med(v: &mut [f64]) -> f64 {
    v.sort_by(|x, y| x.partial_cmp(y).unwrap());
    v[v.len() / 2]
}

pub(crate) fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rounds: usize = args[1].parse().unwrap();
    let mut chunk = Box::new([0u8; CHUNK_LEN]);
    let mut patches = Box::<Patches>::default();
    let mut out = SymBuf::default();
    out.bytes.reserve(1 << 20);
    for path in &args[2..] {
        let mut blocks = Vec::new();
        load(path, &mut blocks);
        let names = ["O", "S", "C", "K"];
        let mut arms: Vec<Vec<Block>> = (0..4).map(|_| Vec::new()).collect();
        let (mut nr, mut ng, mut ns, mut ns_runs) = (0usize, 0usize, 0usize, 0usize);
        let mut hist = std::collections::BTreeMap::<u16, usize>::new();
        for b in &blocks {
            out.bytes.clear();
            out.pos256.clear();
            let (res, rend) = run_arm("A", b, &mut chunk, &mut patches, &mut out);
            assert!(res.is_ok());
            let mut syms: Vec<u16> = out.bytes.iter().map(|&x| x as u16).collect();
            for &p in &out.pos256 {
                syms[p as usize] = 256;
            }
            let t0 = b.runs[0].0 as usize;
            syms.push(b.tables[t0].alpha as u16 - 1);
            let mut used = [false; MAX_GROUPS];
            b.runs.iter().for_each(|r| used[r.0 as usize] = true);
            let cs: Vec<Option<Codes>> = (0..MAX_GROUPS).map(|g| used[g].then(|| codes(&b.tables[g]))).collect();
            let sel: Vec<u8> = b.runs.iter().flat_map(|&(g, n)| std::iter::repeat(g).take(n as usize)).collect();
            // selectors past the last group read are never reached
            let n = syms.len().div_ceil(50);
            let sel = &sel[..n];
            let order: Vec<(u8, usize)> = sel.iter().cloned().zip(0..n).collect();
            let runs = coalesce(sel.iter().cloned());
            nr += runs.len();
            ng += n;
            ns += syms.len() - 1;
            for r in &runs {
                *hist.entry(r.1.min(20)).or_default() += 1;
            }
            let mut sorted = order[..n - 1].to_vec();
            sorted.sort_by_key(|x| x.0);
            sorted.push(order[n - 1]);
            // S: a run a table; the last group's run apart
            let mut sruns = coalesce(sorted[..n - 1].iter().map(|x| x.0));
            sruns.push((order[n - 1].0, 1));
            ns_runs += sruns.len();
            // C: the original runs, in the same order as their groups are in S
            let mut body = coalesce(sel[..n - 1].iter().cloned());
            body.sort_by_key(|r| r.0);
            body.push((order[n - 1].0, 1));
            let mean = ((n as f64 / runs.len() as f64).round() as u16).max(1);
            let mut k = Vec::new();
            for &(g, mut m) in &sruns {
                while m > 0 {
                    k.push((g, m.min(mean)));
                    m -= m.min(mean);
                }
            }
            let (o, _) = encode(b, &cs, &syms, &order, runs);
            assert_eq!(o.end.bit_pos(), (rend.pos * 8 + b.r0.live as usize - rend.live as usize) as u64, "re-encoding");
            for (ai, (ord, rs)) in [(&order, None), (&sorted, Some(sruns)), (&sorted, Some(body)), (&sorted, Some(k))].into_iter().enumerate() {
                let rs = rs.unwrap_or_else(|| coalesce(sel.iter().cloned()));
                let (nb, seq) = encode(b, &cs, &syms, ord, rs);
                out.bytes.clear();
                out.pos256.clear();
                let (res, r) = run_arm("A", &nb, &mut chunk, &mut patches, &mut out);
                assert!(res.is_ok() && r.bit_pos() == nb.end.bit_pos(), "arm {} end", names[ai]);
                assert_eq!(out.bytes.len() + 1, seq.len());
                assert!(out.bytes.iter().zip(&seq).all(|(&x, &s)| x == s as u8 || s == 256), "arm {} symbols", names[ai]);
                arms[ai].push(nb);
            }
        }
        println!("## {path}: {} blocks, {ns} symbols, {ng} groups, {nr} runs ({:.1} symbols a run); S has {ns_runs}", blocks.len(), ns as f64 / nr as f64);
        println!("run length in groups (20 = 20+): {hist:?}");
        // cells kernel:stream, e.g. A:O,A:S,OR:O. Whole-corpus passes, cells rotated: no block is
        // decoded twice in a row, so the branch predictor never sees a block's trip counts just
        // before they are timed. Tables and input are read into cache, untimed, as production's
        // builder leaves them. The first cell is the baseline.
        let cells = std::env::var("SBP").unwrap();
        let cells: Vec<(&str, usize)> = cells
            .split(',')
            .map(|c| {
                let (k, s) = c.split_once(':').unwrap();
                (k, names.iter().position(|n| *n == s).unwrap())
            })
            .collect();
        for &(k, ai) in &cells {
            for (bi, b) in arms[ai].iter().enumerate() {
                let mut run = |k: &str| {
                    out.bytes.clear();
                    out.pos256.clear();
                    let (res, r) = run_arm(k, b, &mut chunk, &mut patches, &mut out);
                    (out.clone(), res, r.bit_pos())
                };
                run("count");
                assert!(run(k) == run("A"), "{k} on {} block {bi} NOT EXACT", names[ai]);
            }
        }
        println!("exact: every cell");
        let nc = cells.len();
        let mut t = vec![vec![0f64; rounds]; nc];
        let mut best = vec![vec![f64::INFINITY; blocks.len()]; nc];
        for rd in 0..rounds + 1 {
            for j in 0..nc {
                let ci = (j + rd) % nc;
                let (kern, ai) = cells[ci];
                for (bi, b) in arms[ai].iter().enumerate() {
                    let mut h = 0u64;
                    for t in b.tables.iter() {
                        h = t.lut.iter().fold(h, |h, &x| h.wrapping_add(x as u64));
                        h = t.sym_len.iter().fold(h, |h, &x| h.wrapping_add(x as u64));
                    }
                    h = b.data[..b.end.pos].iter().step_by(64).fold(h, |h, &x| h.wrapping_add(x as u64));
                    std::hint::black_box(h);
                    out.bytes.clear();
                    out.pos256.clear();
                    let t0 = Instant::now();
                    std::hint::black_box(run_arm(kern, b, &mut chunk, &mut patches, &mut out));
                    let dt = t0.elapsed().as_nanos() as f64;
                    if rd > 0 {
                        t[ci][rd - 1] += dt;
                        best[ci][bi] = best[ci][bi].min(dt);
                    }
                }
            }
        }
        println!("cell\tmedian_ms\tpaired\tmin\tmax\tns_per_run_saved\tblock_min_ms\tblock_min_ratio\tblock_min_ns_per_run");
        let bm: Vec<f64> = best.iter().map(|b| b.iter().sum()).collect();
        for ci in 0..nc {
            let mut m = t[ci].clone();
            let mut ratio: Vec<f64> = t[ci].iter().zip(&t[0]).map(|(x, y)| x / y).collect();
            let mut d: Vec<f64> = t[ci].iter().zip(&t[0]).map(|(x, y)| (y - x) / nr as f64).collect();
            let mr = med(&mut ratio);
            println!("{}:{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.2}\t{:.3}\t{:.4}\t{:.2}", cells[ci].0, names[cells[ci].1], med(&mut m) / 1e6, mr, ratio[0], ratio[rounds - 1], med(&mut d), bm[ci] / 1e6, bm[ci] / bm[0], (bm[0] - bm[ci]) / nr as f64);
        }
    }
}
