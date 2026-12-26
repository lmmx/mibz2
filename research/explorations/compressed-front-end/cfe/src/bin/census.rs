//! `census FILE [rest]`: (`rest`: the full blocks the rank-writing front does not take)
//! `census FILE`: exact counts of what the front reads, keeps and hands on, over the blocks the
//! rank-writing front takes (`open`: at least one symbol in 25 rows, literals at most 16%).
use cfe::bz::{blocks, runs, Block, Canon};
use std::collections::BTreeMap;

fn pct(h: &BTreeMap<u32, u64>, edges: &[u32]) -> String {
    let t: u64 = h.values().sum();
    let mut out = String::new();
    let mut lo = 0;
    for &e in edges {
        let n: u64 = h.range(lo..=e).map(|x| x.1).sum();
        out += &format!(" {}:{:.2}%", if lo == e { format!("{e}") } else { format!("{lo}-{e}") }, 100. * n as f64 / t as f64);
        lo = e + 1;
    }
    out + &format!(" >{}:{:.2}%", lo - 1, 100. * h.range(lo..).map(|x| x.1).sum::<u64>() as f64 / t as f64)
}

/// lookups of a table of `root` bits and at most `k` symbols an entry, as `decode_run` packs them
fn lookups(b: &Block, root: u32, k: usize) -> u64 {
    let (mut n, mut i) = (0, 0);
    let end = b.syms.len();
    let mut g = 0;
    while g * 50 < b.bits.len() {
        let mut h = g;
        while h < b.sel.len() && b.sel[h] == b.sel[g] { h += 1; }
        let stop = (h * 50).min(end);
        while i < stop {
            let (mut used, mut c) = (0, 0);
            while c < k && i < stop && b.syms[i] < 256 && used + b.bits[i] as u32 <= root {
                used += b.bits[i] as u32;
                i += 1;
                c += 1;
            }
            if c == 0 { i += 1; }
            n += 1;
        }
        g = h;
    }
    n
}

fn main() {
    let f = std::env::args().nth(1).expect("FILE");
    let d = std::fs::read(&f).unwrap();
    let bs = blocks(&d);
    let mut t: BTreeMap<&str, f64> = BTreeMap::new();
    let (mut rank, mut width, mut digits, mut clen, mut selrun, mut gap, mut tabs, mut alph) =
        (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let mut lk = BTreeMap::new();
    let mut nopen = 0u32;
    let mut add = |k: &'static str, v: f64| *t.entry(k).or_default() += v;
    for b in &bs {
        add("blocks", 1.);
        let rs = runs(b);
        let rows: u32 = rs.iter().map(|r| r.1).sum();
        let max = 100_000 * b.level as usize;
        let lit = b.syms.iter().filter(|&&s| s > 1).count();
        add("all symbols", b.syms.len() as f64);
        add("all rows", rows as f64);
        let mut open = b.syms.len() * 25 >= max && lit * 100 <= max * 16;
        if std::env::args().nth(2).is_some() {
            open = !open && b.syms.len() * 25 >= max;
        }
        if !open { continue; }
        nopen += 1;
        add("symbols", b.syms.len() as f64);
        add("literals", lit as f64);
        add("digits", (b.syms.len() - lit) as f64);
        add("runs", rs.len() as f64);
        add("rows", rows as f64);
        add("payload bits", (b.end_bit - b.data_bit) as f64);
        add("selector bits", b.sel_bits as f64);
        add("length bits", b.len_bits as f64);
        add("selectors", b.sel.len() as f64);
        let mut sr = vec![];
        for &s in &b.sel { match sr.last_mut() { Some((g, n)) if *g == s => *n += 1, _ => sr.push((s, 1u32)) } }
        add("selector runs", sr.len() as f64);
        for r in &sr { *selrun.entry(r.1).or_insert(0u64) += 1; }
        let used = b.sel.iter().collect::<std::collections::BTreeSet<_>>().len();
        *tabs.entry(used as u32).or_insert(0u64) += 1;
        *alph.entry(b.alpha() as u32).or_insert(0u64) += 1;
        for &s in &b.syms { if s > 1 { *rank.entry(s as u32 - 1).or_insert(0u64) += 1; } }
        for &n in &b.bits { *clen.entry(n as u32).or_insert(0u64) += 1; }
        for r in &rs { *width.entry(r.1).or_insert(0u64) += 1; }
        let mut dr = 0;
        let mut lits_between = 0;
        for &s in b.syms.iter().chain([&9]) {
            if s < 2 { if dr == 0 { *gap.entry(lits_between).or_insert(0u64) += 1; lits_between = 0; } dr += 1; }
            else { if dr > 0 { *digits.entry(dr).or_insert(0u64) += 1; } dr = 0; lits_between += 1; }
        }
        let thin: u32 = rs.iter().filter(|r| r.1 <= 16).map(|r| r.1).sum();
        add("retained rows", thin as f64);
        add("strips", rs.iter().filter(|r| r.1 > 16).count() as f64);
        for (root, k) in [(8, 2), (8, 3), (9, 3), (10, 1), (10, 2), (10, 3), (11, 3), (11, 4), (12, 3), (12, 4), (12, 8), (13, 4), (14, 6), (16, 8)] {
            *lk.entry((root, k)).or_insert(0u64) += lookups(b, root, k);
        }
        let _ = Canon::new(&b.lens[0]);
    }
    println!("{f}: {nopen} of {} blocks taken; per taken block:", bs.len());
    for (k, v) in &t { println!("  {k:<16}{:>14.0} {:>14.1}", v, v / nopen.max(1) as f64); }
    println!("ranks       {}", pct(&rank, &[1, 2, 3, 4, 7, 15, 31, 63]));
    println!("run widths  {}", pct(&width, &[1, 2, 3, 4, 8, 16, 32, 64, 128, 1024]));
    println!("digit runs  {}", pct(&digits, &[1, 2, 3, 4, 5, 6, 8]));
    println!("literals between digit runs {}", pct(&gap, &[0, 1, 2, 3, 4, 8]));
    println!("code bits   {}", pct(&clen, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]));
    println!("selector runs {}", pct(&selrun, &[1, 2, 3, 4, 8, 16]));
    println!("tables used  {:?}", tabs);
    println!("alphabet     {}", pct(&alph, &[64, 90, 96, 100, 128, 200, 257]));
    for ((r, k), n) in &lk { println!("lookups root {r:>2} max {k}: {:>12} {:>9.1}/block  {:.3} symbols each", n, *n as f64 / nopen.max(1) as f64, t["symbols"] / *n as f64); }
}
