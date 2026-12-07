//! Irreducible-chain census (registration Q1-Q3) on the held-out Wikidata blocks.
//!
//! Usage: irreducible-chain-derived-runs census WIKIDATA.bz2 OUT.tsv
//!
//! Per held-out block: the derived column L_D on I(top_3gram) computed directly from one LF walk,
//! compared exactly with the set of first inner hits of the Lambda^-1 chains seeded at every
//! irreducible adjacent pair (L-run boundary); then the registered counts.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::io::Write;

const TRAIN_SPLIT_BLOCKS: usize = 117;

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

/// Admitted (Open-regime) primary blocks: `(L, orig_ptr)`, same admission as the receipts' loader.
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

#[derive(Default, Debug, Clone)]
struct Row {
    n: usize,
    p_in_i: bool,
    lo: usize,
    hi: usize,
    r: usize,
    irreducible: usize,
    cycles: usize,
    r_d: usize,
    hits: usize,
    chain_len_sum: u64,
    hit_len_sum: u64,
    h_sum: u64,
    h_max: usize,
    c_bnd: u64,
    c_bnd_oracle_lcp: u64,
    c_word: u64,
    irr_lcp_sum: u64,
    irr_lcp_hit_sum: u64,
    max_lcp_slack_violations: usize,
    lambda_cycles: usize,
}

fn census_block(l: &[u8], p: u32) -> Row {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c = [0usize; 256];
    let mut acc = 0;
    for b in 0..256 {
        c[b] = acc;
        acc += counts[b];
    }
    let mut lf = vec![0u32; n];
    let mut fl = vec![0u32; n];
    let mut f = vec![0u8; n];
    let mut cur = c;
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] += 1;
        lf[i] = j as u32;
        fl[j] = i as u32;
        f[j] = b;
    }
    // Top 3-gram interval: longest run of rows with equal 3-letter prefix, ties to smallest lo.
    let key = |i: usize| -> u32 {
        let a = f[i];
        let i1 = fl[i] as usize;
        let b = f[i1];
        let c2 = f[fl[i1] as usize];
        (u32::from(a) << 16) | (u32::from(b) << 8) | u32::from(c2)
    };
    let (mut lo, mut hi) = (0usize, 0usize);
    let mut s = 0usize;
    let mut ks = key(0);
    for i in 1..=n {
        let ki = if i < n { key(i) } else { u32::MAX };
        if i == n || ki != ks {
            if i - s > hi - lo {
                lo = s;
                hi = i;
            }
            s = i;
            ks = ki;
        }
    }
    let in_i = |x: usize| lo <= x && x < hi;
    let inner = |x: usize| lo <= x && x + 1 < hi;

    let mut row = Row {
        n,
        lo,
        hi,
        p_in_i: in_i(p as usize),
        ..Row::default()
    };
    row.r = 1 + (0..n - 1).filter(|&i| l[i] != l[i + 1]).count();

    // Direct L_D: walk every LF cycle, recording the letter sequence and each row's position.
    let mut pos = vec![u32::MAX; n];
    let mut seqs: Vec<Vec<u8>> = Vec::new();
    let mut cyc_of = vec![0u32; n];
    for start in 0..n {
        if pos[start] != u32::MAX {
            continue;
        }
        let ci = seqs.len() as u32;
        let mut seq = Vec::new();
        let mut x = start;
        loop {
            pos[x] = seq.len() as u32;
            cyc_of[x] = ci;
            seq.push(l[x]);
            x = lf[x] as usize;
            if x == start {
                break;
            }
        }
        seqs.push(seq);
    }
    row.cycles = seqs.len();
    // Return length of each I row: distance along its cycle to the next I row.
    let mut ret = vec![0u32; hi - lo];
    // Per cycle, list I-row positions in order, then gaps.
    let mut by_cycle: Vec<Vec<(u32, usize)>> = vec![Vec::new(); seqs.len()];
    for x in lo..hi {
        by_cycle[cyc_of[x] as usize].push((pos[x], x));
    }
    for (ci, v) in by_cycle.iter_mut().enumerate() {
        v.sort_unstable();
        let len = seqs[ci].len() as u32;
        for k in 0..v.len() {
            let (px, x) = v[k];
            let (pn, _) = v[(k + 1) % v.len()];
            let d = if pn > px { pn - px } else { pn + len - px };
            ret[x - lo] = d;
        }
    }
    let beta = |x: usize| -> (u32, usize, u32) { (cyc_of[x], pos[x] as usize, ret[x - lo]) };
    let eq_beta = |a: usize, b: usize| -> bool {
        let (ca, pa, la) = beta(a);
        let (cb, pb, lb) = beta(b);
        if la != lb {
            return false;
        }
        let sa = &seqs[ca as usize];
        let sb = &seqs[cb as usize];
        (0..la as usize).all(|k| sa[(pa + k) % sa.len()] == sb[(pb + k) % sb.len()])
    };
    let mut direct = vec![false; n];
    let mut r_d = if hi > lo { 1 } else { 0 };
    for x in lo..hi.saturating_sub(1) {
        if !eq_beta(x, x + 1) {
            direct[x] = true;
            r_d += 1;
        }
    }
    row.r_d = r_d;
    // C_word: one representative walk per run.
    let mut x = lo;
    while x < hi {
        row.c_word += u64::from(ret[x - lo]);
        let mut y = x;
        while y + 1 < hi && !direct[y] {
            y += 1;
        }
        x = y + 1;
    }

    // Adjacent-row LCP via Kasai in text (FL) order, capped at n. Row x's rotation reads
    // F[x], F[FL x], ... = seq[pos[x]-1], seq[pos[x]-2], ... cyclically on its LF cycle, so
    // skipping h letters is O(1).
    let mut lcp = vec![0u32; n];
    {
        let letter = |x: usize, k: usize| -> u8 {
            let s = &seqs[cyc_of[x] as usize];
            let len = s.len();
            let px = pos[x] as usize;
            s[(px + len * (k / len + 1) - 1 - k) % len]
        };
        let mut done = vec![false; n];
        for start in 0..n {
            if done[start] {
                continue;
            }
            let mut x = start;
            let mut h = 0usize;
            loop {
                done[x] = true;
                if x + 1 < n {
                    let mut k = h;
                    while k < n && letter(x, k) == letter(x + 1, k) {
                        k += 1;
                    }
                    lcp[x] = k as u32;
                    h = k.saturating_sub(1);
                } else {
                    h = 0;
                }
                x = fl[x] as usize;
                if x == start {
                    break;
                }
            }
        }
    }

    // Chains from irreducible pairs along Lambda^-1.
    let mut found = vec![false; n];
    for t in 0..n - 1 {
        if l[t] == l[t + 1] {
            continue;
        }
        row.irreducible += 1;
        row.irr_lcp_sum += u64::from(lcp[t]);
        let mut x = t;
        let mut steps = 0usize; // pairs visited after t
        let mut hit: Option<usize> = if inner(x) { Some(0) } else { None };
        loop {
            let y = fl[x] as usize;
            if x + 1 >= n || fl[x + 1] as usize != y + 1 || f[x] != f[x + 1] {
                break;
            }
            x = y;
            steps += 1;
            if x == t {
                row.lambda_cycles += 1;
                break;
            }
            if hit.is_none() && inner(x) {
                hit = Some(steps);
            }
        }
        let len = steps + 1;
        row.chain_len_sum += len as u64;
        let w = 3usize;
        let lcp_t = lcp[t] as usize;
        match hit {
            Some(h) => {
                row.hits += 1;
                row.hit_len_sum += len as u64;
                row.h_sum += h as u64;
                row.h_max = row.h_max.max(h);
                row.irr_lcp_hit_sum += lcp_t as u64;
                row.c_bnd += (h + 1) as u64;
                row.c_bnd_oracle_lcp += (h + 1) as u64;
                if h + w > lcp_t {
                    row.max_lcp_slack_violations += 1;
                }
                // Record the boundary pair (first inner hit).
                let mut z = t;
                for _ in 0..h {
                    z = fl[z] as usize;
                }
                assert!(!found[z], "duplicate boundary");
                found[z] = true;
            }
            None => {
                row.c_bnd += len as u64;
                // Oracle: knowing LCP(t), stop once the pair's LCP drops below |w|.
                row.c_bnd_oracle_lcp += len.min(lcp_t.saturating_sub(w) + 1) as u64;
            }
        }
    }
    for x in 0..n {
        assert_eq!(found[x], direct[x], "boundary mismatch at row {x}");
    }
    row
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        args.len() == 4 && args[1] == "census",
        "usage: census WIKIDATA.bz2 OUT.tsv"
    );
    let (total, blocks) = load_admitted(&args[2]);
    assert_eq!(blocks.len(), 233, "admitted block count (total {total})");
    let held = &blocks[TRAIN_SPLIT_BLOCKS..];
    let mut out = std::fs::File::create(&args[3]).unwrap();
    writeln!(
        out,
        "block\tn\tp_in_I\tlo\thi\tr\tirreducible\tcycles\tlambda_cycles\tr_D\thits\tchain_len_sum\thit_chain_len_sum\th_sum\th_max\tC_bnd\tC_bnd_oracle_lcp\tC_word\tirr_lcp_sum\tirr_lcp_hit_sum\tlcp_slack_violations"
    )
    .unwrap();
    let mut tot = Row::default();
    let mut k_anchors = 0usize;
    let mut outside = 0usize;
    for (bi, (l, p)) in held.iter().enumerate() {
        let r = census_block(l, *p);
        assert_eq!(r.r_d, r.hits + 1, "block {bi}: r_D != hits + 1");
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            TRAIN_SPLIT_BLOCKS + bi,
            r.n,
            r.p_in_i as u8,
            r.lo,
            r.hi,
            r.r,
            r.irreducible,
            r.cycles,
            r.lambda_cycles,
            r.r_d,
            r.hits,
            r.chain_len_sum,
            r.hit_len_sum,
            r.h_sum,
            r.h_max,
            r.c_bnd,
            r.c_bnd_oracle_lcp,
            r.c_word,
            r.irr_lcp_sum,
            r.irr_lcp_hit_sum,
            r.max_lcp_slack_violations
        )
        .unwrap();
        k_anchors += r.hi - r.lo + usize::from(!r.p_in_i);
        outside += usize::from(!r.p_in_i);
        tot.n += r.n;
        tot.r += r.r;
        tot.irreducible += r.irreducible;
        tot.cycles = tot.cycles.max(r.cycles);
        tot.lambda_cycles += r.lambda_cycles;
        tot.r_d += r.r_d;
        tot.hits += r.hits;
        tot.chain_len_sum += r.chain_len_sum;
        tot.hit_len_sum += r.hit_len_sum;
        tot.h_sum += r.h_sum;
        tot.h_max = tot.h_max.max(r.h_max);
        tot.c_bnd += r.c_bnd;
        tot.c_bnd_oracle_lcp += r.c_bnd_oracle_lcp;
        tot.c_word += r.c_word;
        tot.irr_lcp_sum += r.irr_lcp_sum;
        tot.irr_lcp_hit_sum += r.irr_lcp_hit_sum;
        tot.max_lcp_slack_violations += r.max_lcp_slack_violations;
    }
    println!(
        "blocks_total={total} admitted={} heldout={}",
        blocks.len(),
        held.len()
    );
    println!("k_anchors={k_anchors} p_outside_I={outside}");
    println!("{tot:#?}");
}
