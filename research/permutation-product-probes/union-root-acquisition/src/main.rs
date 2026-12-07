//! Root columns of the needed first letters through one union root (union-root-acquisition).
//!
//! Usage: union-root-acquisition run WIKIDATA.bz2 OUT_DIR [--range START END]
//!
//! Exact band-elimination step counts and row-for-row exactness checks; zero timings.
//! `Block` (LF, text, suffix order, LCP, context widening, brute-force first return to an
//! interval) is copied verbatim from `derived-acquisition-by-composition/src/main.rs`.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod engine;
mod open_core;

use engine::{compact_bands, eliminate_hop, eliminate_sub, load_admitted, verify_bands_exact, Band};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXPECTED_HELDOUT_BLOCKS: usize = 116;
const EXPECTED_SUM_N: u64 = 104_398_845;
const EXPECTED_SUM_RL: u64 = 7_508_693;
const TREE_K: usize = 16;
const TREE_D: usize = 4;
/// Earlier `first_letter(16)` totals (derived-acquisition-by-composition), gate E1.
const E1_FIRST_LETTER_SUB: u64 = 191_734_439;
const E1_FIRST_LETTER_HOP: u64 = 386_575_556;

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


/// Sort and merge touching intervals: the engine splits bands at every interval end, so a
/// target set is always passed with adjacent intervals merged.
fn merge(mut ivs: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    ivs.sort_unstable();
    let mut out: Vec<(u32, u32)> = Vec::with_capacity(ivs.len());
    for (lo, hi) in ivs {
        if let Some(last) = out.last_mut() {
            assert!(lo >= last.1, "overlapping intervals");
            if lo == last.1 {
                last.1 = hi;
                continue;
            }
        }
        out.push((lo, hi));
    }
    out
}

/// Child set (global, merged) re-expressed in the local coordinates of parent set (global,
/// merged), merged again.
fn to_local(parent: &[(u32, u32)], child: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut prefix = Vec::with_capacity(parent.len());
    let mut acc = 0u32;
    for &(lo, hi) in parent {
        prefix.push(acc);
        acc += hi - lo;
    }
    let mut out = Vec::with_capacity(child.len());
    for &(lo, hi) in child {
        let idx = parent.partition_point(|&(plo, _)| plo <= lo) - 1;
        let (plo, phi) = parent[idx];
        assert!(lo >= plo && hi <= phi, "child interval not inside one parent interval");
        let l = prefix[idx] + (lo - plo);
        out.push((l, l + (hi - lo)));
    }
    merge(out)
}

/// Brute-force first return of LF to the row set `set` (global, merged), in local coordinates.
fn expected_set(b: &Block, set: &[(u32, u32)]) -> Vec<u32> {
    let mut local = vec![u32::MAX; b.n];
    let mut m = 0u32;
    for &(lo, hi) in set {
        for r in lo..hi {
            local[r as usize] = m;
            m += 1;
        }
    }
    let mut rho = vec![u32::MAX; m as usize];
    for &(lo, hi) in set {
        for r0 in lo..hi {
            let mut r = r0;
            loop {
                r = b.lf[r as usize];
                if local[r as usize] != u32::MAX {
                    break;
                }
            }
            rho[local[r0 as usize] as usize] = local[r as usize];
        }
    }
    rho
}

/// A derived column on a row set: global merged intervals and its `E_sub` band partition in
/// local coordinates; `hop` only where every elimination on its route had one interval.
#[derive(Clone)]
struct Node {
    ivs: Vec<(u32, u32)>,
    sub: Vec<Band>,
    hop: Option<Vec<Band>>,
}

/// One elimination `parent -> child` (child given as global intervals). Returns the child and
/// `(sub_steps, hop_steps)`; hop is computed only when the parent has a hop partition and the
/// child is a single interval in the parent's local coordinates.
fn step(b: &Block, parent: &Node, child: &[(u32, u32)], ctx: &str) -> (Node, u64, Option<u64>) {
    let child = merge(child.to_vec());
    let local = to_local(&parent.ivs, &child);
    let rho = expected_set(b, &child);
    if let [(lo, hi)] = child[..] {
        // Cross-check against the copied single-interval brute force.
        assert_eq!(rho, b.expected(lo, hi).0, "expected_set disagrees in {ctx}");
    }
    let (sb, ss) = eliminate_sub(&parent.sub, &local);
    let sb = compact_bands(&sb, &local);
    verify_bands_exact(&sb, &rho, ctx);
    let (hop, hs) = match (&parent.hop, local.len()) {
        (Some(ph), 1) => {
            let (hb, hs) = eliminate_hop(ph, &local);
            let hb = compact_bands(&hb, &local);
            verify_bands_exact(&hb, &rho, ctx);
            (Some(hb), Some(hs))
        }
        _ => (None, None),
    };
    (
        Node {
            ivs: child,
            sub: sb,
            hop,
        },
        ss,
        hs,
    )
}

const MAX_LEVELS: usize = 8;

#[derive(Default, Clone)]
struct Row {
    n: u64,
    r_l: u64,
    u: u64,
    a_u_rows: u64,
    a_u_ivs: u64,
    a_u_bands: u64,
    root_au: u64,
    // S_U roots [sub, hop]; F_U and H_U roots (sub only).
    s_u: [u64; 2],
    f_u: u64,
    h_u: u64,
    h_levels: [u64; MAX_LEVELS],
    // Second stage I(c_j) -> I(t_j) from each arm's own root columns.
    sec_s: [u64; 2],
    sec_f: u64,
    sec_h: u64,
}

/// Recursive row-balanced halving of `letters` (row-sorted letter intervals) from `parent`.
fn halve(
    b: &Block,
    parent: &Node,
    letters: &[(u32, u32)],
    level: usize,
    row: &mut Row,
    leaves: &mut BTreeMap<(u32, u32), Node>,
) {
    if letters.len() == 1 {
        leaves.insert(letters[0], parent.clone());
        return;
    }
    let total: u64 = letters.iter().map(|&(lo, hi)| u64::from(hi - lo)).sum();
    let mut best = (u64::MAX, 0usize);
    let mut left = 0u64;
    for k in 1..letters.len() {
        left += u64::from(letters[k - 1].1 - letters[k - 1].0);
        let d = left.abs_diff(total - left);
        if d < best.0 {
            best = (d, k);
        }
    }
    let k = best.1;
    for part in [&letters[..k], &letters[k..]] {
        let (c, s, _) = step(b, parent, part, "halving");
        row.h_u += s;
        row.h_levels[level.min(MAX_LEVELS - 1)] += s;
        halve(b, &c, part, level + 1, row, leaves);
    }
}

fn process(l: &[u8]) -> Row {
    let (b, init) = Block::new(l);
    let n = b.n as u32;
    let mut row = Row {
        n: u64::from(n),
        r_l: init.len() as u64,
        ..Row::default()
    };
    let root = Node {
        ivs: vec![(0, n)],
        sub: init.clone(),
        hop: Some(init),
    };
    let targets: Vec<(u32, u32)> = b.contexts(TREE_D as u32).into_iter().take(TREE_K).collect();
    let firsts: Vec<(u32, u32)> = targets
        .iter()
        .map(|&(tl, th)| b.widen(tl as usize, th as usize, 1))
        .collect();
    let mut letters: Vec<(u32, u32)> = firsts.clone();
    letters.sort_unstable();
    letters.dedup();
    row.u = letters.len() as u64;
    // S_U: separate eliminations from L.
    let mut s_cols: BTreeMap<(u32, u32), Node> = BTreeMap::new();
    for &c in &letters {
        let (col, s, h) = step(&b, &root, &[c], "s_root");
        row.s_u[0] += s;
        row.s_u[1] += h.expect("single interval from L");
        s_cols.insert(c, col);
    }
    // Union root A_U.
    let (au, s_au, _) = step(&b, &root, &letters, "union_root");
    row.root_au = s_au;
    row.a_u_rows = au.ivs.iter().map(|&(lo, hi)| u64::from(hi - lo)).sum();
    row.a_u_ivs = au.ivs.len() as u64;
    row.a_u_bands = au.sub.len() as u64;
    // F_U: flat split.
    let mut f_cols: BTreeMap<(u32, u32), Node> = BTreeMap::new();
    row.f_u = s_au;
    if letters.len() == 1 {
        f_cols.insert(letters[0], au.clone());
    } else {
        for &c in &letters {
            let (col, s, _) = step(&b, &au, &[c], "f_split");
            row.f_u += s;
            f_cols.insert(c, col);
        }
    }
    // H_U: row-balanced halving.
    row.h_u = s_au;
    row.h_levels[0] = s_au;
    let mut h_cols: BTreeMap<(u32, u32), Node> = BTreeMap::new();
    halve(&b, &au, &letters, 1, &mut row, &mut h_cols);
    // Second stage from each arm's own root column.
    for (j, &t) in targets.iter().enumerate() {
        let c = firsts[j];
        let (_, s, h) = step(&b, &s_cols[&c], &[t], "s_second");
        row.sec_s[0] += s;
        row.sec_s[1] += h.expect("single interval from a single-interval root");
        let (_, s, _) = step(&b, &f_cols[&c], &[t], "f_second");
        row.sec_f += s;
        let (_, s, _) = step(&b, &h_cols[&c], &[t], "h_second");
        row.sec_h += s;
    }
    row
}

fn tsv(rows: &[Row]) -> String {
    let mut s = String::from(
        "block\tn\tr_L\tU\tA_U_rows\tA_U_ivs\tA_U_bands\troot_AU_sub\tS_U_sub\tS_U_hop\tF_U_sub\tH_U_sub",
    );
    for k in 0..MAX_LEVELS {
        write!(s, "\tH_level{k}_sub").unwrap();
    }
    s.push_str("\tsec_S_sub\tsec_S_hop\tsec_F_sub\tsec_H_sub\n");
    for (i, r) in rows.iter().enumerate() {
        write!(
            s,
            "{i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.n,
            r.r_l,
            r.u,
            r.a_u_rows,
            r.a_u_ivs,
            r.a_u_bands,
            r.root_au,
            r.s_u[0],
            r.s_u[1],
            r.f_u,
            r.h_u
        )
        .unwrap();
        for k in 0..MAX_LEVELS {
            write!(s, "\t{}", r.h_levels[k]).unwrap();
        }
        writeln!(
            s,
            "\t{}\t{}\t{}\t{}",
            r.sec_s[0], r.sec_s[1], r.sec_f, r.sec_h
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
        let fl_sub: u64 = rows.iter().map(|r| r.s_u[0] + r.sec_s[0]).sum();
        let fl_hop: u64 = rows.iter().map(|r| r.s_u[1] + r.sec_s[1]).sum();
        assert_eq!(fl_sub, E1_FIRST_LETTER_SUB, "E1 first_letter(16) E_sub");
        assert_eq!(fl_hop, E1_FIRST_LETTER_HOP, "E1 first_letter(16) E_hop");
        eprintln!("E1 PASS: first_letter(16) = {fl_sub} (sub), {fl_hop} (hop)");
    }
    std::fs::write(out_dir.join("heldout_blocks.tsv"), tsv(&rows)).unwrap();
}
