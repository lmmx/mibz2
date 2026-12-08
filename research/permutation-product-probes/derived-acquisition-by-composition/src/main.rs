//! Derived acquisition by composition along the context tree (campaign lead 4).
//!
//! Usage: derived-acquisition-by-composition run WIKIDATA.bz2 OUT_DIR [--range START END]
//!
//! Exact band-elimination step counts and row-for-row exactness checks; zero timings.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod engine;
mod open_core;

use engine::{
    compact_bands, eliminate_hop, eliminate_sub, load_admitted, merge_unlabelled_bands,
    verify_bands_exact, Band,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXPECTED_HELDOUT_BLOCKS: usize = 116;
const EXPECTED_SUM_N: u64 = 104_398_845;
const EXPECTED_SUM_RL: u64 = 7_508_693;
const DEPTH: usize = 8;
const TREE_K: usize = 16;
const TREE_D: usize = 4;

/// A derived column held in both metrics' band partitions (local coordinates).
#[derive(Clone)]
struct Col {
    sub: Vec<Band>,
    hop: Vec<Band>,
}

struct Block {
    n: usize,
    lf: Vec<u32>,
    text: Vec<u8>,
    sa: Vec<u32>,
    isa: Vec<u32>,
    lcp: Vec<u32>,
}

impl Block {
    fn new(l: &[u8]) -> (Block, Vec<Band>) {
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        let mut c_off = [0u32; 256];
        let mut acc = 0u32;
        for b in 0..256 {
            c_off[b] = acc;
            acc += counts[b];
        }
        let mut lf = vec![0u32; n];
        let mut fl = vec![0u32; n];
        let mut f = vec![0u8; n];
        let mut cur = c_off;
        for b in 0..256 {
            let lo = c_off[b] as usize;
            f[lo..lo + counts[b] as usize].fill(b as u8);
        }
        for (i, &b) in l.iter().enumerate() {
            let j = cur[b as usize];
            cur[b as usize] = j + 1;
            lf[i] = j;
            fl[j as usize] = i as u32;
        }
        let mut bands = Vec::new();
        let mut run_lo = 0usize;
        for i in 1..=n {
            if i == n || l[i] != l[i - 1] {
                bands.push(Band {
                    src_lo: run_lo as u32,
                    src_hi: i as u32,
                    dst_lo: lf[run_lo],
                });
                run_lo = i;
            }
        }
        let mut text = vec![0u8; n];
        let mut sa = vec![0u32; n];
        let mut isa = vec![0u32; n];
        let mut row = 0u32;
        for pos in 0..n {
            text[pos] = f[row as usize];
            sa[row as usize] = pos as u32;
            isa[pos] = row;
            row = fl[row as usize];
        }
        assert_eq!(row, 0, "block is not single-cycle");
        let mut lcp = vec![0u32; n];
        let mut h = 0usize;
        for pos in 0..n {
            let r = isa[pos] as usize;
            if r + 1 == n {
                h = 0;
                continue;
            }
            let pos2 = sa[r + 1] as usize;
            while h < n && text[(pos + h) % n] == text[(pos2 + h) % n] {
                h += 1;
            }
            lcp[r] = h as u32;
            h = h.saturating_sub(1);
        }
        (
            Block {
                n,
                lf,
                text,
                sa,
                isa,
                lcp,
            },
            bands,
        )
    }

    /// Maximal row interval around `[lo, hi)` sharing a context of length `d`.
    fn widen(&self, mut lo: usize, mut hi: usize, d: u32) -> (u32, u32) {
        while lo > 0 && self.lcp[lo - 1] >= d {
            lo -= 1;
        }
        while hi < self.n && self.lcp[hi - 1] >= d {
            hi += 1;
        }
        (lo as u32, hi as u32)
    }

    /// All context intervals of length `d` (those with at least one row), widest first.
    fn contexts(&self, d: u32) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        let mut lo = 0usize;
        for i in 0..self.n {
            if i + 1 == self.n || self.lcp[i] < d {
                out.push((lo as u32, (i + 1) as u32));
                lo = i + 1;
            }
        }
        out.sort_unstable_by(|a, b| (b.1 - b.0).cmp(&(a.1 - a.0)).then(a.0.cmp(&b.0)));
        out
    }

    /// Brute-force first return of LF to `[lo, hi)` in local coordinates, and the exact run
    /// count of the derived column (labels = backward return words).
    fn expected(&self, lo: u32, hi: u32) -> (Vec<u32>, u64) {
        let m = (hi - lo) as usize;
        let mut rho = vec![u32::MAX; m];
        let mut gap = vec![0u32; m];
        for idx in 0..m {
            let mut r = lo + idx as u32;
            let mut g = 0u32;
            loop {
                r = self.lf[r as usize];
                g += 1;
                if r >= lo && r < hi {
                    rho[idx] = r - lo;
                    gap[idx] = g;
                    break;
                }
            }
        }
        // L_u[j] = text[q .. q+g) with q = sa[lo + rho[j]] (the previous occurrence).
        let mut runs = 1u64;
        for j in 1..m {
            let same = gap[j] == gap[j - 1] && {
                let q1 = self.sa[(lo + rho[j - 1]) as usize] as usize;
                let q2 = self.sa[(lo + rho[j]) as usize] as usize;
                (0..gap[j] as usize)
                    .all(|t| self.text[(q1 + t) % self.n] == self.text[(q2 + t) % self.n])
            };
            if !same {
                runs += 1;
            }
        }
        let _ = &self.isa;
        (rho, runs)
    }
}

/// One elimination from a parent column (local coordinates) to the child `[lo, hi)` given in the
/// parent's local coordinates. Returns the child column and `(sub_steps, hop_steps)`.
fn step(parent: &Col, lo: u32, hi: u32, rho: &[u32], ctx: &str) -> (Col, u64, u64) {
    let (sb, ss) = eliminate_sub(&parent.sub, &[(lo, hi)]);
    let sb = compact_bands(&sb, &[(lo, hi)]);
    verify_bands_exact(&sb, rho, ctx);
    let (hb, hs) = eliminate_hop(&parent.hop, &[(lo, hi)]);
    let hb = compact_bands(&hb, &[(lo, hi)]);
    verify_bands_exact(&hb, rho, ctx);
    (Col { sub: sb, hop: hb }, ss, hs)
}

#[derive(Default, Clone)]
struct Row {
    n: u64,
    r_l: u64,
    width: [u64; DEPTH + 1],
    r_d: [u64; DEPTH + 1],
    bands_chain: [u64; DEPTH + 1],
    bands_merged: [u64; DEPTH + 1],
    // [sub, hop]
    direct: [[u64; 2]; DEPTH + 1],
    level: [[u64; 2]; DEPTH + 1],
    via8: [[u64; 2]; DEPTH],
    via4: [[u64; 2]; 4],
    doubling8: [u64; 2],
    tree: [u64; 2],
    tree_direct: [u64; 2],
    tree_first: [u64; 2],
    tree_nodes: u64,
    tree_targets: u64,
}

fn process(l: &[u8]) -> Row {
    let (b, init) = Block::new(l);
    let n = b.n;
    let mut row = Row {
        n: n as u64,
        r_l: init.len() as u64,
        ..Row::default()
    };
    let root = Col {
        sub: init.clone(),
        hop: init,
    };
    // Path: widest context of length DEPTH; u_d = its prefixes.
    let (l8, h8) = b.contexts(DEPTH as u32)[0];
    let mut iv = [(0u32, n as u32); DEPTH + 1];
    for d in 1..=DEPTH {
        iv[d] = b.widen(l8 as usize, h8 as usize, d as u32);
    }
    let mut exp: Vec<Vec<u32>> = vec![Vec::new(); DEPTH + 1];
    for d in 1..=DEPTH {
        let (rho, runs) = b.expected(iv[d].0, iv[d].1);
        row.width[d] = rho.len() as u64;
        row.r_d[d] = runs;
        exp[d] = rho;
    }
    let local = |d: usize, j: usize| (iv[d].0 - iv[j].0, iv[d].1 - iv[j].0);
    // Direct and chain.
    let mut direct: Vec<Col> = vec![root.clone()];
    let mut chain: Vec<Col> = vec![root.clone()];
    for d in 1..=DEPTH {
        let (c, s, h) = step(&root, iv[d].0, iv[d].1, &exp[d], "direct");
        row.direct[d] = [s, h];
        direct.push(c);
        let (lo, hi) = local(d, d - 1);
        let (c, s, h) = step(&chain[d - 1], lo, hi, &exp[d], "chain");
        row.level[d] = [s, h];
        row.bands_chain[d] = c.sub.len() as u64;
        row.bands_merged[d] = merge_unlabelled_bands(&c.sub).len() as u64;
        chain.push(c);
    }
    // via(j, D): direct to u_j, then eliminate to u_D.
    for j in 1..DEPTH {
        let (lo, hi) = local(DEPTH, j);
        let (_, s, h) = step(&direct[j], lo, hi, &exp[DEPTH], "via8");
        row.via8[j] = [row.direct[j][0] + s, row.direct[j][1] + h];
    }
    for j in 1..4 {
        let (lo, hi) = local(4, j);
        let (_, s, h) = step(&direct[j], lo, hi, &exp[4], "via4");
        row.via4[j] = [row.direct[j][0] + s, row.direct[j][1] + h];
    }
    // Doubling 1, 2, 4, 8 (levels 1 and 2 are the chain's).
    {
        let (lo, hi) = local(4, 2);
        let (c4, s4, h4) = step(&chain[2], lo, hi, &exp[4], "doubling4");
        let (lo, hi) = local(8, 4);
        let (_, s8, h8) = step(&c4, lo, hi, &exp[8], "doubling8");
        row.doubling8 = [
            row.level[1][0] + row.level[2][0] + s4 + s8,
            row.level[1][1] + row.level[2][1] + h4 + h8,
        ];
    }
    // Tree over the TREE_K widest contexts of length TREE_D.
    let targets: Vec<(u32, u32)> = b.contexts(TREE_D as u32).into_iter().take(TREE_K).collect();
    row.tree_targets = targets.len() as u64;
    // node (depth, lo, hi) -> column; built from its parent.
    let mut nodes: BTreeMap<(usize, u32, u32), Col> = BTreeMap::new();
    let mut first: BTreeMap<(u32, u32), Col> = BTreeMap::new();
    for &(tl, th) in &targets {
        let (rho_t, _) = b.expected(tl, th);
        // Direct.
        let (_, s, h) = step(&root, tl, th, &rho_t, "tree_direct");
        row.tree_direct[0] += s;
        row.tree_direct[1] += h;
        // First-letter factoring.
        let c1 = b.widen(tl as usize, th as usize, 1);
        if let std::collections::btree_map::Entry::Vacant(e) = first.entry(c1) {
            let (rho1, _) = b.expected(c1.0, c1.1);
            let (c, s, h) = step(&root, c1.0, c1.1, &rho1, "tree_first1");
            row.tree_first[0] += s;
            row.tree_first[1] += h;
            e.insert(c);
        }
        let (_, s, h) = step(&first[&c1], tl - c1.0, th - c1.0, &rho_t, "tree_first2");
        row.tree_first[0] += s;
        row.tree_first[1] += h;
        // Trie.
        let mut parent_iv = (0u32, n as u32);
        let mut parent_key: Option<(usize, u32, u32)> = None;
        for d in 1..=TREE_D {
            let ivd = b.widen(tl as usize, th as usize, d as u32);
            let key = (d, ivd.0, ivd.1);
            if !nodes.contains_key(&key) {
                let (rho_d, _) = b.expected(ivd.0, ivd.1);
                let par = match parent_key {
                    None => &root,
                    Some(k) => &nodes[&k],
                };
                let (c, s, h) = step(
                    par,
                    ivd.0 - parent_iv.0,
                    ivd.1 - parent_iv.0,
                    &rho_d,
                    "tree_node",
                );
                row.tree[0] += s;
                row.tree[1] += h;
                row.tree_nodes += 1;
                nodes.insert(key, c);
            }
            parent_iv = ivd;
            parent_key = Some(key);
        }
    }
    row
}

fn tsv(rows: &[Row]) -> String {
    let mut s = String::new();
    s.push_str("block\tn\tr_L");
    for d in 1..=DEPTH {
        write!(s, "\twidth{d}\tr_D{d}\tbands{d}\tmerged{d}\tdirect{d}_sub\tdirect{d}_hop\tlevel{d}_sub\tlevel{d}_hop").unwrap();
    }
    for j in 1..DEPTH {
        write!(s, "\tvia{j}_8_sub\tvia{j}_8_hop").unwrap();
    }
    for j in 1..4 {
        write!(s, "\tvia{j}_4_sub\tvia{j}_4_hop").unwrap();
    }
    s.push_str("\tdoubling8_sub\tdoubling8_hop\ttree_sub\ttree_hop\ttree_direct_sub\ttree_direct_hop\ttree_first_sub\ttree_first_hop\ttree_nodes\ttree_targets\n");
    for (i, r) in rows.iter().enumerate() {
        write!(s, "{i}\t{}\t{}", r.n, r.r_l).unwrap();
        for d in 1..=DEPTH {
            write!(
                s,
                "\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                r.width[d],
                r.r_d[d],
                r.bands_chain[d],
                r.bands_merged[d],
                r.direct[d][0],
                r.direct[d][1],
                r.level[d][0],
                r.level[d][1]
            )
            .unwrap();
        }
        for j in 1..DEPTH {
            write!(s, "\t{}\t{}", r.via8[j][0], r.via8[j][1]).unwrap();
        }
        for j in 1..4 {
            write!(s, "\t{}\t{}", r.via4[j][0], r.via4[j][1]).unwrap();
        }
        writeln!(
            s,
            "\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.doubling8[0],
            r.doubling8[1],
            r.tree[0],
            r.tree[1],
            r.tree_direct[0],
            r.tree_direct[1],
            r.tree_first[0],
            r.tree_first[1],
            r.tree_nodes,
            r.tree_targets
        )
        .unwrap();
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        args.len() >= 4 && args[1] == "run",
        "usage: run WIKIDATA.bz2 OUT_DIR [--range A B]"
    );
    let out_dir = Path::new(&args[3]);
    std::fs::create_dir_all(out_dir).unwrap();
    let (total, admitted) = load_admitted(&args[2]);
    let heldout = &admitted[TRAIN_SPLIT_BLOCKS..];
    assert_eq!(heldout.len(), EXPECTED_HELDOUT_BLOCKS);
    eprintln!(
        "{total} blocks, {} admitted, {} held out",
        admitted.len(),
        heldout.len()
    );
    let (a, z) = if args.len() >= 7 && args[4] == "--range" {
        (args[5].parse().unwrap(), args[6].parse().unwrap())
    } else {
        (0usize, heldout.len())
    };
    let blocks = &heldout[a..z];
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(blocks.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![None; blocks.len()]);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= blocks.len() {
                    break;
                }
                let r = process(&blocks[i].0);
                eprintln!("block {} done", a + i);
                results.lock().unwrap()[i] = Some(r);
            });
        }
    });
    let rows: Vec<Row> = results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(Option::unwrap)
        .collect();
    let sum_n: u64 = rows.iter().map(|r| r.n).sum();
    let sum_rl: u64 = rows.iter().map(|r| r.r_l).sum();
    if a == 0 && z == EXPECTED_HELDOUT_BLOCKS {
        assert_eq!(sum_n, EXPECTED_SUM_N, "E0 sum n");
        assert_eq!(sum_rl, EXPECTED_SUM_RL, "E0 sum r(L)");
        eprintln!("E0 PASS: sum n = {sum_n}, sum r(L) = {sum_rl}");
    }
    std::fs::write(out_dir.join("heldout_blocks.tsv"), tsv(&rows)).unwrap();
}
