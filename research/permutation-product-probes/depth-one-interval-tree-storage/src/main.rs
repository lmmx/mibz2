//! Depth-one columns plus the interval tree as a stored representation (lead 5).
//!
//! Usage:
//!   depth-one-interval-tree-storage run WIKIDATA.bz2 OUT_DIR [--limit N]
//!
//! Exact byte accounting and exact operation counts on the 116 held-out Wikidata blocks; zero
//! timings. `#![forbid(unsafe_code)]`, public `mibz2` API only. The frozen contract is
//! `registration.md` in this directory.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::type_complexity)]

mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXPECTED_HELDOUT_BLOCKS: usize = 116;
const EXPECTED_SUM_N: u64 = 104_398_845;
const EXPECTED_SUM_RL: u64 = 7_508_693;
const K_VALUES: [usize; 5] = [1, 2, 4, 8, 16];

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

/// Admitted (Open-regime) primary blocks: `(L, orig_ptr)`; copied unchanged from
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

/// The block's cyclic text (doubled, so every cyclic factor is a contiguous slice), suffix
/// array and inverse, read off the single LF cycle.
struct Block {
    n: usize,
    text2: Vec<u8>,
    sa: Vec<u32>,
    isa: Vec<u32>,
    f: Vec<u8>,
    fl: Vec<u32>,
    c_off: [u32; 257],
    active: Vec<u8>,
}

impl Block {
    fn new(l: &[u8]) -> Self {
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        let mut c_off = [0u32; 257];
        let mut active = Vec::new();
        for b in 0..256 {
            c_off[b + 1] = c_off[b] + counts[b];
            if counts[b] > 0 {
                active.push(b as u8);
            }
        }
        let mut f = vec![0u8; n];
        for &b in &active {
            f[c_off[b as usize] as usize..c_off[b as usize + 1] as usize].fill(b);
        }
        let mut fl = vec![0u32; n];
        let mut cur = c_off;
        for (i, &b) in l.iter().enumerate() {
            let j = cur[b as usize];
            cur[b as usize] = j + 1;
            fl[j as usize] = i as u32;
        }
        let mut text2 = vec![0u8; 2 * n];
        let mut sa = vec![0u32; n];
        let mut isa = vec![0u32; n];
        let mut row = 0u32;
        for pos in 0..n {
            text2[pos] = f[row as usize];
            sa[row as usize] = pos as u32;
            isa[pos] = row;
            row = fl[row as usize];
        }
        assert_eq!(row, 0, "block is not a single cycle");
        let (a, b) = text2.split_at_mut(n);
        b.copy_from_slice(a);
        Self {
            n,
            text2,
            sa,
            isa,
            f,
            fl,
            c_off,
            active,
        }
    }

    /// Number of distinct internal context intervals of width >= 2 (internal nodes of the
    /// cyclic suffix tree, root included), from the circular Kasai LCP.
    fn internal_intervals(&self) -> u64 {
        let n = self.n;
        let mut lcp = vec![0u32; n.saturating_sub(1)];
        let mut h = 0usize;
        for pos in 0..n {
            let r = self.isa[pos] as usize;
            if r + 1 == n {
                h = 0;
                continue;
            }
            let pos2 = self.sa[r + 1] as usize;
            while h < n && self.text2[pos + h] == self.text2[pos2 + h] {
                h += 1;
            }
            lcp[r] = h as u32;
            h = h.saturating_sub(1);
        }
        // Each distinct lcp-interval is popped exactly once; the final pops close the root.
        let mut stack: Vec<u32> = vec![0];
        let mut m = 0u64;
        for &v in &lcp {
            while *stack.last().unwrap() > v {
                stack.pop();
                m += 1;
                if *stack.last().unwrap() < v {
                    stack.push(v);
                }
            }
            if *stack.last().unwrap() < v {
                stack.push(v);
            }
        }
        m + stack.len() as u64
    }
}

/// A section's canonical derived column, computed by direct spelling.
struct Section {
    k: usize,
    sigma: usize,
    runs: usize,
    h0_bits: f64,
    spell: u64,
    /// `F_W` codes in row order (local rows).
    f_codes: Vec<u32>,
    /// `L_W` codes in row order.
    l_codes: Vec<u32>,
}

impl Section {
    fn compute(b: &Block, lo: u32, hi: u32) -> Self {
        let k = (hi - lo) as usize;
        let mut pos: Vec<u32> = b.sa[lo as usize..hi as usize].to_vec();
        pos.sort_unstable();
        // next_len[local row] = length of the outgoing return word; prev_row[local] = backward
        // first return (local row of the previous occurrence in text order).
        let mut word_len = vec![0u32; k];
        let mut rho = vec![0u32; k];
        for i in 0..k {
            let p = pos[i];
            let p_next = if i + 1 < k {
                pos[i + 1]
            } else {
                pos[0] + b.n as u32
            };
            let p_prev = if i == 0 { pos[k - 1] } else { pos[i - 1] };
            let row = b.isa[p as usize] - lo;
            word_len[row as usize] = p_next - p;
            rho[row as usize] = b.isa[p_prev as usize] - lo;
        }
        let word = |row: usize| -> &[u8] {
            let p = b.sa[lo as usize + row] as usize;
            &b.text2[p..p + word_len[row] as usize]
        };
        // F_W by adjacent comparison in row order; contiguity checked against a distinct count.
        let mut f_codes = vec![0u32; k];
        let mut code = 0u32;
        let mut spell = u64::from(word_len[0]);
        let mut distinct: HashSet<&[u8]> = HashSet::with_capacity(k / 4 + 4);
        distinct.insert(word(0));
        for j in 1..k {
            if word(j) != word(j - 1) {
                code += 1;
                spell += u64::from(word_len[j]);
            }
            f_codes[j] = code;
            distinct.insert(word(j));
        }
        let sigma = code as usize + 1;
        assert_eq!(
            distinct.len(),
            sigma,
            "contiguity of equal return words failed"
        );
        let mut l_codes = vec![0u32; k];
        for j in 0..k {
            l_codes[j] = f_codes[rho[j] as usize];
        }
        // Derived-BWT identity: stable LF of L_W equals rho_W.
        let lf = lf_of(&l_codes, sigma);
        assert_eq!(lf, rho, "derived-BWT identity LF(L_W) = rho_W failed");
        let runs = 1 + (1..k).filter(|&j| l_codes[j] != l_codes[j - 1]).count();
        let mut cnt = vec![0u32; sigma];
        for &c in &l_codes {
            cnt[c as usize] += 1;
        }
        let h0_bits: f64 = cnt
            .iter()
            .filter(|&&c| c > 0)
            .map(|&c| {
                let c = f64::from(c);
                -c * (c / k as f64).log2()
            })
            .sum();
        Self {
            k,
            sigma,
            runs,
            h0_bits,
            spell,
            f_codes,
            l_codes,
        }
    }

    /// Generalised `derived_select_rle_u8` routing bytes.
    fn table_bytes(&self) -> u64 {
        let cw = if self.sigma <= 65_536 { 2 } else { 4 };
        let dw = if self.k <= 65_536 { 2 } else { 4 };
        (self.k + 4 * self.k.div_ceil(256) + self.runs * (cw + dw) + 32) as u64
    }
    fn packed_bytes(&self) -> u64 {
        4 * self.k as u64
    }
    fn dict_bytes(&self) -> u64 {
        8 * self.sigma as u64 + self.spell
    }
}

/// Stable LF of a code column.
fn lf_of(codes: &[u32], sigma: usize) -> Vec<u32> {
    let mut start = vec![0u32; sigma + 1];
    for &c in codes {
        start[c as usize + 1] += 1;
    }
    for c in 0..sigma {
        start[c + 1] += start[c];
    }
    codes
        .iter()
        .map(|&c| {
            let j = start[c as usize];
            start[c as usize] += 1;
            j
        })
        .collect()
}

/// The theorem's construction: rebuild `L_W` for `W = [a, b)` (local rows of `C`) from `L_C`
/// alone. Returns the column and the exact (steps, code comparisons).
fn reconstruct_from_parent(l_c: &[u32], sigma_c: usize, a: u32, b: u32) -> (Vec<u32>, u64, u64) {
    let kc = l_c.len();
    let lf = lf_of(l_c, sigma_c);
    let mut fl = vec![0u32; kc];
    for (i, &j) in lf.iter().enumerate() {
        fl[j as usize] = i as u32;
    }
    // F_C(i): the sorted column.
    let mut f_c = vec![0u32; kc];
    for (i, &j) in lf.iter().enumerate() {
        f_c[j as usize] = l_c[i];
    }
    let m = (b - a) as usize;
    let mut f_w = vec![0u32; m];
    let mut rho_w = vec![0u32; m];
    let mut prev: Vec<u32> = Vec::new();
    let mut cur: Vec<u32> = Vec::new();
    let mut steps = 0u64;
    let mut cmps = 0u64;
    let mut code = 0u32;
    for i in a..b {
        cur.clear();
        let mut x = i;
        loop {
            cur.push(f_c[x as usize]);
            steps += 1;
            x = fl[x as usize];
            if x >= a && x < b {
                break;
            }
        }
        let li = (i - a) as usize;
        rho_w[(x - a) as usize] = li as u32;
        if li > 0 {
            // Adjacent sequence comparison: one length comparison, then codes until a mismatch.
            cmps += 1;
            let mut equal = cur.len() == prev.len();
            if equal {
                for t in 0..cur.len() {
                    cmps += 1;
                    if cur[t] != prev[t] {
                        equal = false;
                        break;
                    }
                }
            }
            if !equal {
                code += 1;
            }
        }
        f_w[li] = code;
        std::mem::swap(&mut prev, &mut cur);
    }
    let l_w: Vec<u32> = (0..m).map(|j| f_w[rho_w[j] as usize]).collect();
    (l_w, steps, cmps)
}

struct Metrics {
    block: usize,
    n: usize,
    r_l: usize,
    sigma: usize,
    w0: u8,
    c_len: usize,
    w_len: usize,
    b_len: usize,
    n_tri_in_c: usize,
    /// Rows for C, B, W: (k, sigma, runs, h0_bits, spell, T, P, D).
    chain: [(usize, usize, usize, f64, u64, u64, u64, u64); 3],
    s1_table: u64,
    s1_dict: u64,
    sum_r_lc: u64,
    sum_sigma_c: u64,
    internal: u64,
    /// Per top-K context j (<= 16): (T, D, k, literal steps, literal comparisons).
    ctx: Vec<(u64, u64, usize, u64, u64)>,
    recon_checked: usize,
}

fn process_block(block: usize, l: &[u8]) -> Metrics {
    let b = Block::new(l);
    let n = b.n;
    let r_l = 1 + (1..n).filter(|&i| l[i] != l[i - 1]).count();

    // All-letter depth-one layer.
    let mut s1_table = 0u64;
    let mut s1_dict = 0u64;
    let mut sum_r_lc = 0u64;
    let mut sum_sigma_c = 0u64;
    let mut depth_one: Vec<Option<Section>> = (0..256).map(|_| None).collect();
    for &c in &b.active {
        let s = Section::compute(&b, b.c_off[c as usize], b.c_off[c as usize + 1]);
        s1_table += s.table_bytes();
        s1_dict += s.dict_bytes();
        sum_r_lc += s.runs as u64;
        sum_sigma_c += s.sigma as u64;
        depth_one[c as usize] = Some(s);
    }
    let internal = b.internal_intervals();

    // Trigram intervals, as in depth-one-routing-acquisition.
    let f = &b.f;
    let fl = &b.fl;
    let mut trigrams: Vec<(u8, u32, u32)> = Vec::new();
    {
        let mut i = 0usize;
        while i < n {
            let c0 = f[i];
            let r1 = fl[i] as usize;
            let c1 = f[r1];
            let c2 = f[fl[r1] as usize];
            let mut j = i + 1;
            while j < n {
                let s1 = fl[j] as usize;
                let s2 = fl[s1] as usize;
                if f[j] == c0 && f[s1] == c1 && f[s2] == c2 {
                    j += 1;
                } else {
                    break;
                }
            }
            trigrams.push((c0, i as u32, j as u32));
            i = j;
        }
    }
    let &(w0, w_lo, w_hi) = trigrams
        .iter()
        .max_by(|a, b| (a.2 - a.1).cmp(&(b.2 - b.1)).then_with(|| b.1.cmp(&a.1)))
        .unwrap();
    let c_lo = b.c_off[w0 as usize];
    let c_hi = b.c_off[w0 as usize + 1];
    // Bigram interval containing W.
    let w1 = f[fl[w_lo as usize] as usize];
    let in_b = |j: usize| f[j] == w0 && f[fl[j] as usize] == w1;
    let mut b_lo = w_lo as usize;
    while b_lo > 0 && in_b(b_lo - 1) {
        b_lo -= 1;
    }
    let mut b_hi = w_hi as usize;
    while b_hi < n && in_b(b_hi) {
        b_hi += 1;
    }
    let sec_c = depth_one[w0 as usize].as_ref().unwrap();
    let sec_b = Section::compute(&b, b_lo as u32, b_hi as u32);
    let sec_w = Section::compute(&b, w_lo, w_hi);
    let row = |s: &Section| {
        (
            s.k,
            s.sigma,
            s.runs,
            s.h0_bits,
            s.spell,
            s.table_bytes(),
            s.packed_bytes(),
            s.dict_bytes(),
        )
    };
    let chain = [row(sec_c), row(&sec_b), row(&sec_w)];

    let mut tri_in_c: Vec<(u32, u32)> = trigrams
        .iter()
        .filter(|&&(c0, _, _)| c0 == w0)
        .map(|&(_, lo, hi)| (lo, hi))
        .collect();
    tri_in_c.sort_unstable_by(|a, b| (b.1 - b.0).cmp(&(a.1 - a.0)).then_with(|| a.0.cmp(&b.0)));
    assert_eq!(tri_in_c[0], (w_lo, w_hi));
    let mut ctx = Vec::new();
    let mut recon_checked = 0usize;
    for &(t_lo, t_hi) in tri_in_c.iter().take(16) {
        let s = Section::compute(&b, t_lo, t_hi);
        let (l_w, steps, cmps) =
            reconstruct_from_parent(&sec_c.l_codes, sec_c.sigma, t_lo - c_lo, t_hi - c_lo);
        assert_eq!(l_w, s.l_codes, "reconstruction from L_C mismatch");
        assert_eq!(steps as usize, sec_c.k, "excursions do not tile C");
        // F codes from the rebuilt column must also agree (sorted column).
        let mut sorted = l_w.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, s.f_codes);
        recon_checked += 1;
        ctx.push((s.table_bytes(), s.dict_bytes(), s.k, steps, cmps));
    }

    Metrics {
        block,
        n,
        r_l,
        sigma: b.active.len(),
        w0,
        c_len: (c_hi - c_lo) as usize,
        w_len: (w_hi - w_lo) as usize,
        b_len: b_hi - b_lo,
        n_tri_in_c: tri_in_c.len(),
        chain,
        s1_table,
        s1_dict,
        sum_r_lc,
        sum_sigma_c,
        internal,
        ctx,
        recon_checked,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || args[1] != "run" {
        eprintln!("Usage: {} run WIKIDATA.bz2 OUT_DIR [--limit N]", args[0]);
        std::process::exit(2);
    }
    let out_dir = Path::new(&args[3]);
    let limit: Option<usize> = if args.len() >= 6 && args[4] == "--limit" {
        Some(args[5].parse().expect("valid --limit"))
    } else {
        None
    };
    std::fs::create_dir_all(out_dir).expect("create out_dir");
    let (total, admitted) = load_admitted(&args[2]);
    eprintln!("Loaded {total} blocks, {} Open-admitted", admitted.len());
    let heldout = &admitted[TRAIN_SPLIT_BLOCKS..];
    assert_eq!(heldout.len(), EXPECTED_HELDOUT_BLOCKS);
    let heldout = &heldout[..limit.unwrap_or(heldout.len()).min(heldout.len())];

    let n_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..n_threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= heldout.len() {
                    break;
                }
                let m = process_block(TRAIN_SPLIT_BLOCKS + i, &heldout[i].0);
                eprintln!("block {} done", m.block);
                results.lock().unwrap().push(m);
            });
        }
    });
    let mut rows = results.into_inner().unwrap();
    rows.sort_by_key(|m| m.block);
    write_outputs(out_dir, &rows, limit.is_none());
}

fn write_outputs(out: &Path, rows: &[Metrics], full: bool) {
    let mut blocks = String::from(
        "block\tn\tr_L\tsigma\tw0\tc_len\tb_len\tw_len\tn_trigrams_in_C\
         \tC_k\tC_sigma\tC_runs\tC_h0_bits\tC_spell\tC_T\tC_P\tC_D\
         \tB_k\tB_sigma\tB_runs\tB_h0_bits\tB_spell\tB_T\tB_P\tB_D\
         \tW_k\tW_sigma\tW_runs\tW_h0_bits\tW_spell\tW_T\tW_P\tW_D\
         \tS1_T\tS1_D\tsum_r_Lc\tsum_sigma_c\tinternal_intervals\ttree_bits\trecon_checked\n",
    );
    let mut ctx = String::from("block\trank\tk\tT\tD\tliteral_steps\tliteral_cmps\n");
    for m in rows {
        write!(
            blocks,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            m.block, m.n, m.r_l, m.sigma, m.w0, m.c_len, m.b_len, m.w_len, m.n_tri_in_c
        )
        .unwrap();
        for c in &m.chain {
            write!(
                blocks,
                "\t{}\t{}\t{}\t{:.1}\t{}\t{}\t{}\t{}",
                c.0, c.1, c.2, c.3, c.4, c.5, c.6, c.7
            )
            .unwrap();
        }
        let tree_bits = 2 * (m.n as u64 + m.internal);
        writeln!(
            blocks,
            "\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            m.s1_table,
            m.s1_dict,
            m.sum_r_lc,
            m.sum_sigma_c,
            m.internal,
            tree_bits,
            m.recon_checked
        )
        .unwrap();
        for (j, c) in m.ctx.iter().enumerate() {
            writeln!(
                ctx,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                m.block,
                j + 1,
                c.2,
                c.0,
                c.1,
                c.3,
                c.4
            )
            .unwrap();
        }
    }
    std::fs::write(out.join("heldout_blocks.tsv"), blocks).unwrap();
    std::fs::write(out.join("heldout_contexts.tsv"), ctx).unwrap();

    // Summary.
    let sum = |f: &dyn Fn(&Metrics) -> u64| -> u64 { rows.iter().map(f).sum() };
    let tot_n = sum(&|m| m.n as u64);
    let tot_rl = sum(&|m| m.r_l as u64);
    let mut s = String::new();
    writeln!(s, "blocks           = {}", rows.len()).unwrap();
    writeln!(s, "sum n            = {tot_n}").unwrap();
    writeln!(s, "sum r(L)         = {tot_rl}").unwrap();
    if full {
        writeln!(
            s,
            "E0 n/r(L)        = {}",
            if tot_n == EXPECTED_SUM_N && tot_rl == EXPECTED_SUM_RL {
                "PASS"
            } else {
                "FAIL"
            }
        )
        .unwrap();
    }
    writeln!(
        s,
        "reconstructions  = {} (0 mismatches; asserted)",
        sum(&|m| m.recon_checked as u64)
    )
    .unwrap();
    for (i, name) in ["C", "B", "W"].iter().enumerate() {
        let k = sum(&|m| m.chain[i].0 as u64);
        let sg = sum(&|m| m.chain[i].1 as u64);
        let r = sum(&|m| m.chain[i].2 as u64);
        let h0: f64 = rows.iter().map(|m| m.chain[i].3).sum();
        let sp = sum(&|m| m.chain[i].4);
        let t = sum(&|m| m.chain[i].5);
        let p = sum(&|m| m.chain[i].6);
        let d = sum(&|m| m.chain[i].7);
        writeln!(
            s,
            "{name}: k={k} ({:.4} n) sigma={sg} runs={r} ({:.4} k) H0={:.2} b/row spell={sp} T={t} P={p} D={d} T+D={} (T/n={:.4}, (T+D)/n={:.4})",
            k as f64 / tot_n as f64,
            r as f64 / k as f64,
            h0 / k as f64,
            t + d,
            t as f64 / tot_n as f64,
            (t + d) as f64 / tot_n as f64
        )
        .unwrap();
    }
    let s1t = sum(&|m| m.s1_table);
    let s1d = sum(&|m| m.s1_dict);
    let tree = sum(&|m| 2 * (m.n as u64 + m.internal));
    writeln!(
        s,
        "all-letter: S1_T={s1t} ({:.4} n) S1_D={s1d} S1_T+D={} ({:.4} n) sum_r_Lc={} sum_sigma_c={} internal={} tree_bits={tree} ({:.4} n bytes)",
        s1t as f64 / tot_n as f64,
        s1t + s1d,
        (s1t + s1d) as f64 / tot_n as f64,
        sum(&|m| m.sum_r_lc),
        sum(&|m| m.sum_sigma_c),
        sum(&|m| m.internal),
        tree as f64 / 8.0 / tot_n as f64
    )
    .unwrap();
    let d2 = s1t + tree / 8;
    writeln!(
        s,
        "D2: S1_T + tree/8 = {d2} vs n = {tot_n}: ratio {:.4} -> {}",
        d2 as f64 / tot_n as f64,
        if d2 <= tot_n {
            "viable"
        } else {
            "dominated by L"
        }
    )
    .unwrap();
    writeln!(s, "K\tblocks\tdepth1_T\tpercontext_T\tR_K\tdepth1_TD\tpercontext_TD\tR'_K\tliteral_steps\tliteral_cmps\tliteral_per_ctx_over_n").unwrap();
    for &kv in &K_VALUES {
        let sel: Vec<&Metrics> = rows.iter().filter(|m| m.ctx.len() >= kv).collect();
        let n_sel: u64 = sel.iter().map(|m| m.n as u64).sum();
        let d1t: u64 = sel.iter().map(|m| m.chain[0].5 + 8 * kv as u64).sum();
        let d1td: u64 = sel
            .iter()
            .map(|m| m.chain[0].5 + m.chain[0].7 + 8 * kv as u64)
            .sum();
        let pct: u64 = sel
            .iter()
            .map(|m| m.ctx[..kv].iter().map(|c| c.0).sum::<u64>())
            .sum();
        let pctd: u64 = sel
            .iter()
            .map(|m| m.ctx[..kv].iter().map(|c| c.0 + c.1).sum::<u64>())
            .sum();
        let steps: u64 = sel
            .iter()
            .map(|m| m.ctx[..kv].iter().map(|c| c.3).sum::<u64>())
            .sum();
        let cmps: u64 = sel
            .iter()
            .map(|m| m.ctx[..kv].iter().map(|c| c.4).sum::<u64>())
            .sum();
        writeln!(
            s,
            "{kv}\t{}\t{d1t}\t{pct}\t{:.4}\t{d1td}\t{pctd}\t{:.4}\t{steps}\t{cmps}\t{:.4}",
            sel.len(),
            d1t as f64 / pct as f64,
            d1td as f64 / pctd as f64,
            (steps + cmps) as f64 / kv as f64 / n_sel as f64
        )
        .unwrap();
    }
    print!("{s}");
    std::fs::write(out.join("heldout_summary.txt"), s).unwrap();
}
