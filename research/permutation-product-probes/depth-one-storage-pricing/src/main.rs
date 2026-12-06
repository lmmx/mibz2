//! Depth-one storage pricing on the 116 held-out Wikidata blocks.
//!
//! Usage:
//!   depth-one-storage-pricing census WIKIDATA.bz2 OUT_DIR
//!   depth-one-storage-pricing time WIKIDATA.bz2 OUT_DIR [REPEATS]
//!
//! Frozen contract: registration.md in this directory. `#![forbid(unsafe_code)]`, public `mibz2`
//! API only.

#![forbid(unsafe_code)]
#![allow(
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::type_complexity
)]

mod open_core;

use mibz2::bwt::{build, walk, walk_fast, SegScratch, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXPECTED_HELDOUT_BLOCKS: usize = 116;
const EXPECTED_SUM_N: u64 = 104_398_845;
const EXPECTED_SUM_C: u64 = 15_667_773;
const EXPECTED_SUM_RLC: u64 = 925_000;
const NONE: u32 = u32::MAX;
const TOPK: [usize; 5] = [1, 2, 4, 8, 16];

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

/// Admitted (Open-regime) primary blocks: `(L, orig_ptr)`, byte-identical to
/// `depth-one-routing-acquisition`.
fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        total += 1;
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            out.push((ll.clone(), p));
        }
        syms = b.syms;
    }
    (total, out)
}

fn heldout(path: &str) -> Vec<(Vec<u8>, u32)> {
    let (total, mut admitted) = load_admitted(path);
    eprintln!("Loaded {total} blocks, {} admitted.", admitted.len());
    assert!(admitted.len() > TRAIN_SPLIT_BLOCKS);
    let h = admitted.split_off(TRAIN_SPLIT_BLOCKS);
    assert_eq!(h.len(), EXPECTED_HELDOUT_BLOCKS);
    h
}

/// `b(m) = ceil(log2(m + 1))`.
fn bw(m: u64) -> u64 {
    64 - m.leading_zeros() as u64
}

/// Summary of one derived column under the frozen byte model.
#[derive(Clone, Copy, Default, Debug)]
struct ColStat {
    rows: u64,
    runs: u64,
    sigma: u64,
    word_bytes: u64,
}

impl ColStat {
    fn routing_bits(&self) -> u64 {
        self.runs * (2 * bw(self.rows) + bw(self.sigma))
    }
    fn dict_bits(&self) -> u64 {
        8 * self.word_bytes + 32 * self.sigma
    }
    fn total_bits(&self) -> u64 {
        self.routing_bits() + self.dict_bits()
    }
}

fn runs_of(col: &[u32]) -> u64 {
    if col.is_empty() {
        return 0;
    }
    1 + col.windows(2).filter(|w| w[0] != w[1]).count() as u64
}

/// A single-cycle block: inverse suffix array, circular LCP, `F` and `FL`.
struct Block {
    n: usize,
    isa: Vec<u32>,
    /// `lcp[r] = lcp(row r, row r + 1)`.
    lcp: Vec<u32>,
    f: Vec<u8>,
    fl: Vec<u32>,
    c_off: [u32; 257],
}

fn block_of(l: &[u8]) -> Block {
    let n = l.len();
    let mut counts = [0u32; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c_off = [0u32; 257];
    for b in 0..256 {
        c_off[b + 1] = c_off[b] + counts[b];
    }
    let mut f = vec![0u8; n];
    for b in 0..256 {
        f[c_off[b] as usize..c_off[b + 1] as usize].fill(b as u8);
    }
    let mut fl = vec![0u32; n];
    let mut cur = c_off;
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] = j + 1;
        fl[j as usize] = i as u32;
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
    Block {
        n,
        isa,
        lcp,
        f,
        fl,
        c_off,
    }
}

/// Contiguous context intervals of depth `d` (global rows) in row order.
fn contexts(b: &Block, d: usize) -> Vec<(u32, u32)> {
    let n = b.n;
    let key = |i: usize| -> u32 {
        let mut k = 0u32;
        let mut r = i;
        for _ in 0..d {
            k = (k << 8) | u32::from(b.f[r]);
            r = b.fl[r] as usize;
        }
        k
    };
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < n {
        let k = key(i);
        let mut j = i + 1;
        while j < n && key(j) == k {
            j += 1;
        }
        out.push((i as u32, j as u32));
        i = j;
    }
    out
}

/// Ground truth: canonical derived columns of a family of disjoint contexts, spelled from the
/// text. `out[r - base]` receives the context-relative code at every family row `r`.
fn direct_family(b: &Block, ctxs: &[(u32, u32)], base: u32, out: &mut [u32]) -> Vec<ColStat> {
    let n = b.n;
    let mut id_of_row = vec![NONE; n];
    for (id, &(lo, hi)) in ctxs.iter().enumerate() {
        id_of_row[lo as usize..hi as usize].fill(id as u32);
    }
    let m = ctxs.len();
    let mut first = vec![NONE; m];
    let mut last = vec![NONE; m];
    let mut dist = vec![0u32; n];
    let mut succ = vec![NONE; n];
    for pos in 0..n {
        let r = b.isa[pos];
        let id = id_of_row[r as usize];
        if id == NONE {
            continue;
        }
        let id = id as usize;
        if first[id] == NONE {
            first[id] = pos as u32;
        } else {
            let pp = last[id] as usize;
            let rp = b.isa[pp] as usize;
            dist[rp] = (pos - pp) as u32;
            succ[rp] = r;
        }
        last[id] = pos as u32;
    }
    for id in 0..m {
        let pp = last[id] as usize;
        let rp = b.isa[pp] as usize;
        dist[rp] = (first[id] as usize + n - pp) as u32;
        succ[rp] = b.isa[first[id] as usize];
    }
    let mut stats = Vec::with_capacity(m);
    for &(lo, hi) in ctxs {
        let (lo, hi) = (lo as usize, hi as usize);
        let mut code = 0u32;
        let mut word_bytes = u64::from(dist[lo]);
        for r in lo..hi {
            if r > lo {
                let same = dist[r] == dist[r - 1] && b.lcp[r - 1] >= dist[r];
                if !same {
                    code += 1;
                    word_bytes += u64::from(dist[r]);
                }
            }
            out[(succ[r] - base) as usize] = code;
        }
        let col = &out[lo - base as usize..hi - base as usize];
        stats.push(ColStat {
            rows: (hi - lo) as u64,
            runs: runs_of(col),
            sigma: u64::from(code) + 1,
            word_bytes,
        });
    }
    stats
}

/// Reusable buffers for `rec`.
#[derive(Default)]
struct RecScratch {
    off: Vec<u32>,
    fc: Vec<u32>,
    fl: Vec<u32>,
    cyc: Vec<u32>,
    row_at: Vec<u32>,
    id_of_row: Vec<u32>,
    first: Vec<u32>,
    last: Vec<u32>,
    start: Vec<u32>,
    len: Vec<u32>,
    succ: Vec<u32>,
}

/// Rebuild every deeper column of each family (local `[lo, hi)` intervals of `C`) from the
/// stored depth-one column `lc` alone. `outs[f][j]` receives the code at local row `j`.
fn rec(lc: &[u32], fams: &[&[(u32, u32)]], outs: &mut [Vec<u32>], s: &mut RecScratch) {
    let m = lc.len();
    let sigma = lc.iter().copied().max().map_or(0, |x| x as usize + 1);
    s.off.clear();
    s.off.resize(sigma + 1, 0);
    for &c in lc {
        s.off[c as usize + 1] += 1;
    }
    for c in 0..sigma {
        s.off[c + 1] += s.off[c];
    }
    s.fc.resize(m, 0);
    for c in 0..sigma {
        s.fc[s.off[c] as usize..s.off[c + 1] as usize].fill(c as u32);
    }
    s.fl.resize(m, 0);
    for (j, &c) in lc.iter().enumerate() {
        let k = s.off[c as usize];
        s.off[c as usize] = k + 1;
        s.fl[k as usize] = j as u32;
    }
    // One walk of the C cycle: outgoing codes in cycle order, doubled to avoid wrap tests.
    s.cyc.resize(2 * m, 0);
    s.row_at.resize(m, 0);
    let mut row = 0u32;
    for t in 0..m {
        s.row_at[t] = row;
        s.cyc[t] = s.fc[row as usize];
        row = s.fl[row as usize];
    }
    assert_eq!(row, 0, "C is not one cycle");
    s.cyc.copy_within(0..m, m);
    s.start.resize(m, 0);
    s.len.resize(m, 0);
    s.succ.resize(m, 0);
    s.id_of_row.resize(m, NONE);
    for (fi, ctxs) in fams.iter().enumerate() {
        s.id_of_row.fill(NONE);
        for (id, &(lo, hi)) in ctxs.iter().enumerate() {
            s.id_of_row[lo as usize..hi as usize].fill(id as u32);
        }
        let k = ctxs.len();
        s.first.clear();
        s.first.resize(k, NONE);
        s.last.clear();
        s.last.resize(k, NONE);
        for t in 0..m {
            let r = s.row_at[t];
            let id = s.id_of_row[r as usize];
            if id == NONE {
                continue;
            }
            let id = id as usize;
            let l = s.last[id];
            if l == NONE {
                s.first[id] = t as u32;
            } else {
                let rp = s.row_at[l as usize] as usize;
                s.start[rp] = l;
                s.len[rp] = t as u32 - l;
                s.succ[rp] = r;
            }
            s.last[id] = t as u32;
        }
        for id in 0..k {
            let l = s.last[id];
            let rp = s.row_at[l as usize] as usize;
            s.start[rp] = l;
            s.len[rp] = s.first[id] + m as u32 - l;
            s.succ[rp] = s.row_at[s.first[id] as usize];
        }
        let out = &mut outs[fi];
        out.resize(m, NONE);
        for &(lo, hi) in ctxs.iter() {
            let mut code = 0u32;
            for j in lo as usize..hi as usize {
                if j > lo as usize {
                    let (a, b) = (s.start[j - 1] as usize, s.start[j] as usize);
                    let (la, lb) = (s.len[j - 1] as usize, s.len[j] as usize);
                    if la != lb || s.cyc[a..a + la] != s.cyc[b..b + lb] {
                        code += 1;
                    }
                }
                out[s.succ[j] as usize] = code;
            }
        }
    }
}

/// Per-block census and exactness.
struct BlockOut {
    n: u64,
    r_l: u64,
    w0: u8,
    c: ColStat,
    d2: Vec<ColStat>,
    d3: Vec<ColStat>,
    /// Indices into `d3` of the top 16 trigram sections (size desc, then row order).
    top: Vec<usize>,
    all1: Vec<ColStat>,
    all3: Vec<ColStat>,
    rec_exact: bool,
}

struct Prepared {
    lc: Vec<u32>,
    d2: Vec<(u32, u32)>,
    d3: Vec<(u32, u32)>,
    topk: Vec<Vec<(u32, u32)>>,
}

fn census_block(l: &[u8]) -> (BlockOut, Prepared) {
    let b = block_of(l);
    let n = b.n;
    let r_l = runs_of(&l.iter().map(|&x| u32::from(x)).collect::<Vec<_>>());
    let tri = contexts(&b, 3);
    let &(t_lo, _) = tri
        .iter()
        .max_by(|a, c| (a.1 - a.0).cmp(&(c.1 - c.0)).then_with(|| c.0.cmp(&a.0)))
        .unwrap();
    let w0 = b.f[t_lo as usize];
    let c_lo = b.c_off[w0 as usize];
    let c_hi = b.c_off[w0 as usize + 1];
    let m = (c_hi - c_lo) as usize;

    // All-letter depth-one family and every trigram section (descriptive references).
    let one = contexts(&b, 1);
    let mut scratch = vec![NONE; n];
    let all1 = direct_family(&b, &one, 0, &mut scratch);
    let all3 = direct_family(&b, &tri, 0, &mut scratch);

    // Target C, its deeper families, and ground truth.
    let mut lc = vec![NONE; m];
    let cstat = direct_family(&b, &[(c_lo, c_hi)], c_lo, &mut lc)[0];
    let in_c = |v: &Vec<(u32, u32)>| -> Vec<(u32, u32)> {
        v.iter()
            .filter(|&&(lo, hi)| lo >= c_lo && hi <= c_hi)
            .copied()
            .collect()
    };
    let d2g = in_c(&contexts(&b, 2));
    let d3g = in_c(&tri);
    let mut dd2 = vec![NONE; m];
    let mut dd3 = vec![NONE; m];
    let d2 = direct_family(&b, &d2g, c_lo, &mut dd2);
    let d3 = direct_family(&b, &d3g, c_lo, &mut dd3);
    assert_eq!(d2.iter().map(|s| s.rows).sum::<u64>(), m as u64);
    assert_eq!(d3.iter().map(|s| s.rows).sum::<u64>(), m as u64);

    let loc = |v: &[(u32, u32)]| -> Vec<(u32, u32)> {
        v.iter().map(|&(lo, hi)| (lo - c_lo, hi - c_lo)).collect()
    };
    let d2l = loc(&d2g);
    let d3l = loc(&d3g);
    let mut order: Vec<usize> = (0..d3l.len()).collect();
    order.sort_by(|&a, &c| {
        let (la, lc_) = (d3l[a].1 - d3l[a].0, d3l[c].1 - d3l[c].0);
        lc_.cmp(&la).then(a.cmp(&c))
    });
    let top: Vec<usize> = order.iter().copied().take(16).collect();
    let topk: Vec<Vec<(u32, u32)>> = TOPK
        .iter()
        .map(|&k| {
            let mut v: Vec<(u32, u32)> = top.iter().take(k).map(|&i| d3l[i]).collect();
            v.sort();
            v
        })
        .collect();

    // REC from the stored L_C only, checked against ground truth on every row of C.
    let mut outs = vec![Vec::new(), Vec::new()];
    let mut s = RecScratch::default();
    rec(&lc, &[&d2l, &d3l], &mut outs, &mut s);
    let mut rec_exact = outs[0] == dd2 && outs[1] == dd3;
    // TopK families too (rows outside the chosen contexts are not compared).
    for fam in &topk {
        let mut o = vec![Vec::new()];
        let mut s2 = RecScratch::default();
        rec(&lc, &[fam], &mut o, &mut s2);
        for &(lo, hi) in fam {
            for j in lo..hi {
                if o[0][j as usize] != dd3[j as usize] {
                    rec_exact = false;
                }
            }
        }
    }
    drop(b);
    (
        BlockOut {
            n: n as u64,
            r_l,
            w0,
            c: cstat,
            d2,
            d3,
            top,
            all1,
            all3,
            rec_exact,
        },
        Prepared {
            lc,
            d2: d2l,
            d3: d3l,
            topk,
        },
    )
}

fn par_map<T: Send, R: Send>(items: Vec<T>, f: impl Fn(usize, T) -> R + Sync) -> Vec<R> {
    let count = items.len();
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(count.max(1));
    let queue = std::sync::Mutex::new(items.into_iter().enumerate().collect::<Vec<_>>());
    let res = std::sync::Mutex::new(Vec::with_capacity(count));
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let job = queue.lock().unwrap().pop();
                let Some((i, t)) = job else { break };
                let r = f(i, t);
                res.lock().unwrap().push((i, r));
            });
        }
    });
    let mut v = res.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

fn sum_bits(v: &[ColStat]) -> u64 {
    v.iter().map(|s| s.total_bits()).sum()
}

fn census(path: &str, out_dir: &Path) {
    std::fs::create_dir_all(out_dir).unwrap();
    let blocks = heldout(path);
    let rows = par_map(blocks, |i, (l, _p)| {
        let (o, _) = census_block(&l);
        eprintln!("block {i} done");
        o
    });
    let mut w = BufWriter::new(File::create(out_dir.join("census_blocks.tsv")).unwrap());
    writeln!(
        w,
        "block\tn\tr_L\tw0\tc_rows\tc_runs\tc_sigma\tc_word_bytes\tc_route_bits\tc_dict_bits\t\
         d2_n\td2_route_bits\td2_dict_bits\td3_n\td3_route_bits\td3_dict_bits\t\
         tree_bits_d2\ttree_bits_d3\t\
         top1_table_bits\ttop2_table_bits\ttop4_table_bits\ttop8_table_bits\ttop16_table_bits\t\
         all1_bits\tall3_bits\tall3_n\trec_exact"
    )
    .unwrap();
    let mut tot = [0u64; 32];
    let mut all_exact = true;
    for (i, r) in rows.iter().enumerate() {
        let bc = bw(r.c.rows);
        let route = |v: &[ColStat]| v.iter().map(|s| s.routing_bits()).sum::<u64>();
        let dict = |v: &[ColStat]| v.iter().map(|s| s.dict_bits()).sum::<u64>();
        let topb: Vec<u64> = TOPK
            .iter()
            .map(|&k| r.top.iter().take(k).map(|&j| r.d3[j].total_bits()).sum())
            .collect();
        let vals = [
            r.n,
            r.r_l,
            r.c.rows,
            r.c.runs,
            r.c.sigma,
            r.c.word_bytes,
            r.c.routing_bits(),
            r.c.dict_bits(),
            r.d2.len() as u64,
            route(&r.d2),
            dict(&r.d2),
            r.d3.len() as u64,
            route(&r.d3),
            dict(&r.d3),
            2 * bc * r.d2.len() as u64,
            2 * bc * r.d3.len() as u64,
            topb[0],
            topb[1],
            topb[2],
            topb[3],
            topb[4],
            sum_bits(&r.all1),
            sum_bits(&r.all3),
            r.all3.len() as u64,
        ];
        for (k, v) in vals.iter().enumerate() {
            tot[k] += v;
        }
        all_exact &= r.rec_exact;
        write!(w, "{i}\t{}\t{}\t{}", r.n, r.r_l, r.w0).unwrap();
        for v in &vals[2..] {
            write!(w, "\t{v}").unwrap();
        }
        writeln!(w, "\t{}", r.rec_exact).unwrap();
    }
    drop(w);
    let n = tot[0];
    let mut s = String::new();
    let mut line = |t: String| {
        println!("{t}");
        s.push_str(&t);
        s.push('\n');
    };
    line(format!("blocks = {}", rows.len()));
    line(format!("sum n = {n} (expected {EXPECTED_SUM_N})"));
    line(format!("sum r(L) = {}", tot[1]));
    line(format!("sum |C| = {} (expected {EXPECTED_SUM_C})", tot[2]));
    line(format!(
        "sum r(L_C) = {} (expected {EXPECTED_SUM_RLC})",
        tot[3]
    ));
    line(format!("sum sigma_C = {}", tot[4]));
    line(format!("E0 REC exact on every block: {all_exact}"));
    let e0 =
        all_exact && n == EXPECTED_SUM_N && tot[2] == EXPECTED_SUM_C && tot[3] == EXPECTED_SUM_RLC;
    line(format!("E0 = {}", if e0 { "PASS" } else { "FAIL" }));
    let c_bits = tot[6] + tot[7];
    let d2_tab = tot[9] + tot[10];
    let d3_tab = tot[12] + tot[13];
    let mb = |b: u64| b as f64 / 8.0 / 1e6;
    line(format!(
        "R(C) = {:.3} MB, Dict(C) = {:.3} MB, depth-one core = {:.3} MB",
        mb(tot[6]),
        mb(tot[7]),
        mb(c_bits)
    ));
    let depth1 = |tree: u64| c_bits + tree;
    let ratio = |a: u64, b: u64| a as f64 / b as f64;
    line(format!(
        "D2: contexts {}, S_table = {:.3} MB (route {:.3}, dict {:.3}); S_depth1 = {:.3} MB; ratio {:.4}",
        tot[8],
        mb(d2_tab),
        mb(tot[9]),
        mb(tot[10]),
        mb(depth1(tot[14])),
        ratio(depth1(tot[14]), d2_tab)
    ));
    line(format!(
        "D3: contexts {}, S_table = {:.3} MB (route {:.3}, dict {:.3}); S_depth1 = {:.3} MB; ratio {:.4}  [gate B <= 0.75]",
        tot[11],
        mb(d3_tab),
        mb(tot[12]),
        mb(tot[13]),
        mb(depth1(tot[15])),
        ratio(depth1(tot[15]), d3_tab)
    ));
    line(format!(
        "D2 u D3: S_table = {:.3} MB; S_depth1 = {:.3} MB; ratio {:.4}",
        mb(d2_tab + d3_tab),
        mb(depth1(tot[14] + tot[15])),
        ratio(depth1(tot[14] + tot[15]), d2_tab + d3_tab)
    ));
    for (ki, &k) in TOPK.iter().enumerate() {
        let tree: u64 = rows.iter().map(|r| 2 * bw(r.c.rows) * k as u64).sum();
        line(format!(
            "Top{k}: S_table = {:.3} MB; S_depth1 = {:.3} MB; ratio {:.4}",
            mb(tot[16 + ki]),
            mb(depth1(tree)),
            ratio(depth1(tree), tot[16 + ki])
        ));
    }
    line(format!(
        "reference: L = {:.3} MB; run-coded L = {:.3} MB",
        mb(8 * n),
        mb(rows.iter().map(|r| r.r_l * (8 + bw(r.n))).sum())
    ));
    line(format!(
        "reference: all-letter depth-one family = {:.3} MB; every trigram section as tables ({} contexts) = {:.3} MB; ratio {:.4}",
        mb(tot[21]),
        tot[23],
        mb(tot[22]),
        ratio(tot[21], tot[22])
    ));
    std::fs::write(out_dir.join("census_summary.txt"), s).unwrap();
}

fn time(path: &str, out_dir: &Path, repeats: usize) {
    std::fs::create_dir_all(out_dir).unwrap();
    let blocks = heldout(path);
    // Prepare outside timing: TVector for the walk control, L_C and trees for REC.
    let prepared: Vec<(TVector, u32, Prepared, Vec<u8>, [u32; 256])> =
        par_map(blocks, |_, (l, p)| {
            let (o, prep) = census_block(&l);
            assert!(o.rec_exact, "REC not exact; timing stopped");
            let mut counts = [0u32; 256];
            for &b in &l {
                counts[b as usize] += 1;
            }
            let mut tv = TVector::default();
            build(&l, &counts, &mut tv);
            (tv, p, prep, l, counts)
        });
    eprintln!("prepared {} blocks", prepared.len());
    let nb = prepared.len();
    // arms: 0 walk, 1 rec D2+D3, 2 rec Top1, 3 rec Top16
    let arms = [
        "walk",
        "rec_d2_d3",
        "rec_top1",
        "rec_top16",
        "walk_fast",
        "build_tvector",
    ];
    let mut seg = SegScratch::default();
    let mut tv2 = TVector::default();
    let mut per = vec![vec![vec![0f64; repeats]; arms.len()]; nb];
    let mut out = Vec::new();
    let mut outs = vec![Vec::new(), Vec::new()];
    let mut s = RecScratch::default();
    let mut sink = 0u64;
    for rep in 0..repeats {
        let order: Vec<usize> = if rep % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for (bi, (tv, p, prep, l, counts)) in prepared.iter().enumerate() {
            for &a in &order {
                let t0 = Instant::now();
                match a {
                    0 => {
                        walk(tv, *p, &mut out);
                        sink = sink.wrapping_add(out[out.len() / 2] as u64);
                    }
                    1 => {
                        rec(&prep.lc, &[&prep.d2, &prep.d3], &mut outs, &mut s);
                        sink = sink.wrapping_add(outs[1][0] as u64);
                    }
                    2 => {
                        rec(&prep.lc, &[&prep.topk[0]], &mut outs[..1], &mut s);
                        sink = sink.wrapping_add(outs[0][0] as u64);
                    }
                    3 => {
                        rec(&prep.lc, &[&prep.topk[4]], &mut outs[..1], &mut s);
                        sink = sink.wrapping_add(outs[0][0] as u64);
                    }
                    4 => {
                        walk_fast(tv, *p, &mut out, &mut seg);
                        sink = sink.wrapping_add(out[out.len() / 2] as u64);
                    }
                    _ => {
                        build(l, counts, &mut tv2);
                        sink = sink.wrapping_add(tv2.len() as u64);
                    }
                }
                per[bi][a][rep] = t0.elapsed().as_secs_f64() * 1e3;
            }
        }
        eprintln!("repeat {rep} done");
    }
    let mut w = BufWriter::new(File::create(out_dir.join("time_repeats.tsv")).unwrap());
    writeln!(w, "block\tarm\trepeat\tms").unwrap();
    for bi in 0..nb {
        for a in 0..arms.len() {
            for rep in 0..repeats {
                writeln!(w, "{bi}\t{}\t{rep}\t{:.6}", arms[a], per[bi][a][rep]).unwrap();
            }
        }
    }
    drop(w);
    let mut s_out = String::new();
    let totals: Vec<Vec<f64>> = (0..arms.len())
        .map(|a| {
            (0..repeats)
                .map(|rep| (0..nb).map(|bi| per[bi][a][rep]).sum())
                .collect()
        })
        .collect();
    let med = |v: &[f64]| {
        let mut x = v.to_vec();
        x.sort_by(|a, b| a.partial_cmp(b).unwrap());
        x[x.len() / 2]
    };
    let spread = {
        let v = &totals[0];
        v.iter().cloned().fold(f64::MIN, f64::max) / v.iter().cloned().fold(f64::MAX, f64::min)
    };
    let mw = med(&totals[0]);
    for (a, name) in arms.iter().enumerate() {
        let t = format!(
            "{name}: median total {:.2} ms (repeats {:?}); ratio to walk {:.4}",
            med(&totals[a]),
            totals[a]
                .iter()
                .map(|x| (x * 100.0).round() / 100.0)
                .collect::<Vec<_>>(),
            med(&totals[a]) / mw
        );
        println!("{t}");
        s_out.push_str(&t);
        s_out.push('\n');
    }
    let t = format!(
        "walk control max/min = {spread:.4} (valid <= 1.25: {}); gate R (rec_d2_d3 <= 0.50 walk): {}; sink {sink}",
        spread <= 1.25,
        med(&totals[1]) / mw <= 0.50
    );
    println!("{t}");
    s_out.push_str(&t);
    s_out.push('\n');
    std::fs::write(out_dir.join("time_summary.txt"), s_out).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("census") if args.len() >= 4 => census(&args[2], Path::new(&args[3])),
        Some("time") if args.len() >= 4 => {
            let reps = args.get(4).map_or(5, |x| x.parse().unwrap());
            time(&args[2], Path::new(&args[3]), reps)
        }
        _ => {
            eprintln!(
                "Usage:\n  {0} census WIKIDATA.bz2 OUT_DIR\n  {0} time WIKIDATA.bz2 OUT_DIR [REPEATS]",
                args[0]
            );
            std::process::exit(2);
        }
    }
}
