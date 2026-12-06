//! Long-chain global certificate census (registration Q2-Q3) on the held-out Wikidata blocks.
//!
//! Usage: long-chain-global-certificate census WIKIDATA.bz2 OUT.tsv CURVE.tsv
//!
//! Reuses the irreducible-chain census verbatim (direct L_D on I(top_3gram) from one LF walk,
//! compared row for row with the first inner hits of the Lambda^-1 chains), then adds: the
//! RLE2-feature certificate tally (Q2) and the spelling forms (Q3): prefix and suffix tries of the
//! runs' return words, distinct words, |I|.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::collections::HashMap;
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
    #[allow(dead_code)]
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
    sigma_d: usize,
    spell_prefix: u64,
    spell_suffix: u64,
    distinct_len_sum: u64,
}

/// Exact trie node count of a set of byte strings (excluding the root), and the distinct
/// terminal count and their length sum.
fn trie(words: &[Vec<u8>]) -> (u64, usize, u64) {
    let mut edges: HashMap<(u32, u8), u32> = HashMap::new();
    let mut terminal: HashMap<u32, usize> = HashMap::new();
    let mut nodes = 0u32;
    for wd in words {
        let mut v = 0u32;
        for &b in wd {
            let next = nodes + 1;
            let e = *edges.entry((v, b)).or_insert(next);
            if e == next {
                nodes += 1;
            }
            v = e;
        }
        terminal.insert(v, wd.len());
    }
    let dl: u64 = terminal.values().map(|&x| x as u64).sum();
    (u64::from(nodes), terminal.len(), dl)
}

/// Certificate feature of an L-run boundary t (L[t] != L[t+1]): the two letters and the two
/// adjacent run lengths, each capped at 8. Readable from the RLE2 stream, no LF.
fn feature(l: &[u8], t: usize) -> u32 {
    let n = l.len();
    let mut a = 1usize;
    while a < 8 && t >= a && l[t - a] == l[t] {
        a += 1;
    }
    let mut b = 1usize;
    while b < 8 && t + 1 + b < n && l[t + 1 + b] == l[t + 1] {
        b += 1;
    }
    (u32::from(l[t]) << 24) | (u32::from(l[t + 1]) << 16) | ((a as u32) << 8) | b as u32
}

fn census_block(l: &[u8], p: u32, feat: &mut HashMap<u32, (u64, u64)>) -> Row {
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
    // C_word: one representative walk per run; collect each run's return word.
    let mut words: Vec<Vec<u8>> = Vec::new();
    let mut x = lo;
    while x < hi {
        row.c_word += u64::from(ret[x - lo]);
        {
            let (cx, px, lx) = beta(x);
            let s = &seqs[cx as usize];
            words.push((0..lx as usize).map(|k| s[(px + k) % s.len()]).collect());
        }
        let mut y = x;
        while y + 1 < hi && !direct[y] {
            y += 1;
        }
        x = y + 1;
    }

    let (np, sd, dl) = trie(&words);
    row.spell_prefix = np;
    row.sigma_d = sd;
    row.distinct_len_sum = dl;
    let rev: Vec<Vec<u8>> = words
        .iter()
        .map(|w| w.iter().rev().copied().collect())
        .collect();
    let (ns, sd2, _) = trie(&rev);
    assert_eq!(sd, sd2);
    row.spell_suffix = ns;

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
        let fe = feat.entry(feature(l, t)).or_insert((0, 0));
        fe.0 += 1;
        fe.1 += u64::from(hit.is_some());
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
        args.len() == 5 && args[1] == "census",
        "usage: census WIKIDATA.bz2 OUT.tsv CURVE.tsv"
    );
    let (total, blocks) = load_admitted(&args[2]);
    assert_eq!(blocks.len(), 233, "admitted block count (total {total})");
    let held = &blocks[TRAIN_SPLIT_BLOCKS..];
    let mut out = std::fs::File::create(&args[3]).unwrap();
    writeln!(
        out,
        "block\tn\tlo\thi\tr\tirreducible\tr_D\thits\th_sum\tC_bnd\tC_word\tsigma_D\tspell_prefix\tspell_suffix\tdistinct_len_sum"
    )
    .unwrap();
    let mut feat: HashMap<u32, (u64, u64)> = HashMap::new();
    let mut tot = Row::default();
    let mut size_i = 0u64;
    for (bi, (l, p)) in held.iter().enumerate() {
        let r = census_block(l, *p, &mut feat);
        assert_eq!(r.r_d, r.hits + 1, "block {bi}: r_D != hits + 1");
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            TRAIN_SPLIT_BLOCKS + bi,
            r.n,
            r.lo,
            r.hi,
            r.r,
            r.irreducible,
            r.r_d,
            r.hits,
            r.h_sum,
            r.c_bnd,
            r.c_word,
            r.sigma_d,
            r.spell_prefix,
            r.spell_suffix,
            r.distinct_len_sum
        )
        .unwrap();
        size_i += (r.hi - r.lo) as u64;
        tot.n += r.n;
        tot.r += r.r;
        tot.irreducible += r.irreducible;
        tot.r_d += r.r_d;
        tot.hits += r.hits;
        tot.h_sum += r.h_sum;
        tot.chain_len_sum += r.chain_len_sum;
        tot.c_bnd += r.c_bnd;
        tot.c_word += r.c_word;
        tot.sigma_d += r.sigma_d;
        tot.spell_prefix += r.spell_prefix;
        tot.spell_suffix += r.spell_suffix;
        tot.distinct_len_sum += r.distinct_len_sum;
    }
    // Q2: Bayes-optimal certificate within the feature family, in-sample.
    let mut groups: Vec<(u32, u64, u64)> = feat.iter().map(|(&k, &(c, h))| (k, c, h)).collect();
    groups.sort_by(|a, b| {
        // hit rate descending (h/c), ties by count descending, then key.
        (b.2 * a.1)
            .cmp(&(a.2 * b.1))
            .then(b.1.cmp(&a.1))
            .then(a.0.cmp(&b.0))
    });
    let all_b: u64 = groups.iter().map(|g| g.1).sum();
    let all_h: u64 = groups.iter().map(|g| g.2).sum();
    let mut cv = std::fs::File::create(&args[4]).unwrap();
    writeln!(
        cv,
        "rank\tkey_hex\tcount\thits\tcum_kept_frac\tcum_hits_frac"
    )
    .unwrap();
    let (mut ck, mut ch) = (0u64, 0u64);
    let mut best_discard_at_99 = 0.0f64;
    let mut at_99 = false;
    for (i, g) in groups.iter().enumerate() {
        ck += g.1;
        ch += g.2;
        let kf = ck as f64 / all_b as f64;
        let hf = ch as f64 / all_h as f64;
        writeln!(
            cv,
            "{}\t{:08x}\t{}\t{}\t{:.6}\t{:.6}",
            i, g.0, g.1, g.2, kf, hf
        )
        .unwrap();
        if !at_99 && hf >= 0.99 {
            at_99 = true;
            best_discard_at_99 = 1.0 - kf;
        }
    }
    let n = tot.n as f64;
    let walk_hits = tot.h_sum + tot.hits as u64;
    let walk = walk_hits.min(size_i);
    let spell_floor = tot.r_d as u64 + tot.distinct_len_sum;
    let cert = (1.68 * tot.r as f64).round() as u64;
    let spell_share = tot.spell_suffix.min(tot.spell_prefix);
    println!(
        "blocks_total={total} admitted={} heldout={}",
        blocks.len(),
        held.len()
    );
    println!(
        "n={} r={} irreducible={} r_D={} hits={} sigma_D={}",
        tot.n, tot.r, tot.irreducible, tot.r_d, tot.hits, tot.sigma_d
    );
    println!(
        "C_bnd={} C_word={} (pins: 21069647, 34522200)",
        tot.c_bnd, tot.c_word
    );
    println!(
        "feature groups={} boundaries={} hits={} discard_at_99pct_hits={:.4}",
        groups.len(),
        all_b,
        all_h,
        best_discard_at_99
    );
    let f = |x: u64| format!("{x} ({:.4} n)", x as f64 / n);
    println!(
        "walk_hits Sigma(h+1)={}  |I|={}  walk=min={}",
        f(walk_hits),
        f(size_i),
        f(walk)
    );
    println!(
        "spell_run={}  spell_prefix={}  spell_suffix={}  distinct_len_sum={}  spell_floor={}",
        f(tot.c_word),
        f(tot.spell_prefix),
        f(tot.spell_suffix),
        f(tot.distinct_len_sum),
        f(spell_floor)
    );
    println!("cert(1.68 r)={}", f(cert));
    println!(
        "promising test: cert+walk+min(spell_suffix,spell_prefix)={}  (gate 0.25 n)",
        f(cert + walk + spell_share)
    );
    println!(
        "free-certificate floor: walk+spell_floor={}  (STOP if > 0.25 n)",
        f(walk + spell_floor)
    );
    println!(
        "free certificate, shared spelling: walk+min(spell)={}",
        f(walk + spell_share)
    );
}
