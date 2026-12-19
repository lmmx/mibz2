#![forbid(unsafe_code)]
//! Diagnostic probe for Part 2: characterises `D_alt_2step_lit_oracle` as a property of
//! the BWT column across all 233 Open Wikidata blocks, measures exact locality/entropy
//! against runs, bigrams (L,F), trigrams (L,F,F2), and MTF ranks, and measures the
//! exact m-cut ceilings of local/streaming approximations (1-gram bipartite, 2-gram De Bruijn
//! bipartite, bounded-chain local rules, and thin-run parity).

#[path = "../open_core.rs"]
mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, starts, Cap, First, OpenCore, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::time::Instant;

struct BlockProbe {
    records: Vec<u16>,
    n: usize,
    p: u32,
    f_starts: [u32; 256],
}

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

fn load_open_blocks(path: &str) -> Vec<BlockProbe> {
    let data = std::fs::read(path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut probe_out = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_edges = Vec::new();
    let mut out = Vec::new();

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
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
            out.push(BlockProbe {
                records,
                n,
                p,
                f_starts: starts(counts),
            });
        }
        syms = b.syms;
    }
    out
}

fn binary_entropy(p: f64) -> f64 {
    if p <= 0.0 || p >= 1.0 {
        0.0
    } else {
        -(p * p.log2() + (1.0 - p) * (1.0 - p).log2())
    }
}

fn cond_entropy_from_counts(tot: &[u64], pos: &[u64]) -> (f64, u64) {
    let sum_n: u64 = tot.iter().sum();
    if sum_n == 0 {
        return (0.0, 0);
    }
    let mut h = 0.0;
    let mut bayes_correct = 0u64;
    for (&t, &p) in tot.iter().zip(pos.iter()) {
        if t == 0 {
            continue;
        }
        let frac = p as f64 / t as f64;
        h += (t as f64 / sum_n as f64) * binary_entropy(frac);
        bayes_correct += p.max(t - p);
    }
    (h, bayes_correct)
}

fn main() {
    let t0 = Instant::now();
    let corpus = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let blocks = load_open_blocks(&corpus);
    eprintln!("Loaded {} Open blocks in {:.2}s", blocks.len(), t0.elapsed().as_secs_f64());

    let mut core = OpenCore::default();

    // Global accumulators across 233 blocks
    let mut tot_m = 0u64;
    let mut tot_lit = 0u64;
    let mut tot_nonlit = 0u64;
    let mut tot_elim = 0u64;
    let mut tot_lit_prev_lit = 0u64; // literal rows whose predecessor is ALSO literal
    let mut tot_lit_prev_nonlit = 0u64;

    // Tour literal-run length histogram (capped at 32)
    let mut tour_run_hist = [0u64; 33];
    let mut tour_runs_odd = 0u64;
    let mut tour_runs_even = 0u64;

    // Within-L-run adjacency agreement (for consecutive literal rows in the same thin L-run)
    let mut adj_same_lrun_pairs = 0u64;
    let mut adj_same_lrun_agree = 0u64;
    let mut adj_same_lrun_same_f_pairs = 0u64;
    let mut adj_same_lrun_same_f_agree = 0u64;

    // Conditional entropy tables (over ALL literal rows, and over lit-with-lit-prev rows)
    let mut cnt_f = [0u64; 256];
    let mut pos_f = [0u64; 256];
    let mut cnt_l = [0u64; 256];
    let mut pos_l = [0u64; 256];
    let mut cnt_lf = vec![0u64; 65536];
    let mut pos_lf = vec![0u64; 65536];
    let mut cnt_w = [0u64; 18];
    let mut pos_w = [0u64; 18];
    let mut cnt_woff = [0u64; 18 * 18];
    let mut pos_woff = [0u64; 18 * 18];

    // 3-gram (L, F, F2) counts for top-256 x 256 x 256? Use HashMap on (L,F,F2) for exact entropy
    // Wait: keep it fast with a flat table or fxhash? Simple open-addressing or BTreeMap/HashMap
    let mut trigram_oracle: std::collections::HashMap<u32, (u64, u64)> =
        std::collections::HashMap::with_capacity(1 << 18);

    // 2-gram De Bruijn edge counts for literal transitions (L,F) -> (F,F2) where both u and v are literal!
    // Vertex = bigram (a,b) in 0..65536. Edge = (L(v),F(v)) -> (F(v),F2(v)) when v is literal and prev(v) is literal?
    // Wait: for v to be eliminated with 0 chains under a bigram bipartition A_2 -> B_2:
    //   v is eliminated iff (L(v), F(v)) in A_2 AND (F(v), F2(v)) in B_2, with A_2 cap B_2 = empty!
    // Check: if v in E, then incoming bigram (L(v),F(v)) in A_2, outgoing bigram (F(v),F2(v)) in B_2.
    //   Predecessor u has outgoing bigram (F(u), F(v)) = (L(v), F(v)) in A_2 => NOT in B_2 => u NOT in E!
    //   Successor w has incoming bigram (L(w), F(w)) = (F(v), F2(v)) in B_2 => NOT in A_2 => w NOT in E!
    //   EXACT 1-HOP INDEPENDENT SET!!
    let mut db2_trigrams_global: std::collections::HashMap<u32, u64> =
        std::collections::HashMap::with_capacity(1 << 18);
    // Also count all literal-to-literal transitions by 1-gram (L, F)
    let mut bg1_global = vec![0u64; 65536];

    // Also measure per-block 2-gram De Bruijn Max-Cut AND check if (L(v),F(v)) in A_1, F(v) in B_1
    // AND check if thin-run parity or BWT-index parity works
    let mut db2_perblk_cut_tot = 0u64;
    let mut bg1_perblk_cut_tot = 0u64;
    let mut lit_v_both_lit_tot = 0u64; // v is literal AND prev(v) is literal AND v != mark

    // Also check: what fraction of rows with (L,F) in A_1 x B_1 (1-gram bipartite) are ACTUALLY
    // safe to eliminate without checking `code[u] < 256` and `code[v] < 256`?
    let mut nonlit_hit_in_ab_tot = 0u64;

    for blk in &blocks {
        let (_, _, f, _, cursors) =
            core.run_a6a_flat_q_a6b(&blk.records, blk.n as u32, blk.p, PROD_LIMIT);
        let m = f.m as usize;
        let (bits, wide) = core.wire_forward_flat_q(m, &cursors);
        let mask = (1u32 << bits) - 1;
        let mut next = vec![0u32; m];
        let mut code = vec![0u32; m];
        for i in 0..m {
            next[i] = core.edges[i] & mask;
            code[i] = if wide { core.extra[i] } else { core.edges[i] >> bits };
        }
        let mark = f.mark as usize;

        // Reconstruct BWT row index, L, F, run_width, run_offset for each retained row j in 0..m
        let mut row_l = vec![0u8; m];
        let mut row_f = vec![0u8; m];
        let mut row_w = vec![0u8; m];
        let mut row_off = vec![0u8; m];
        let mut row_run_id = vec![0u32; m];
        let mut j = 0usize;
        let mut fb = 0usize;
        let mut run_id = 0u32;
        maximal(&blk.records, |c, pos, width| {
            open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
                if keep {
                    run_id += 1;
                    for d in 0..w {
                        let p_cur = x + d;
                        while fb + 1 < 256 && blk.f_starts[fb + 1] <= p_cur {
                            fb += 1;
                        }
                        row_l[j] = byte;
                        row_f[j] = fb as u8;
                        row_w[j] = w.min(17) as u8;
                        row_off[j] = d.min(17) as u8;
                        row_run_id[j] = run_id;
                        j += 1;
                    }
                }
            });
        });
        assert_eq!(j, m);

        // Compute F2(j) = F(next[j]) for literal rows (note: when code[j] < 256, next[j] = Psi(j), so F2(j) = row_f[next[j]]!)
        // Wait: even for non-literal rows, row_f[next[j]] is F(Psi_S(j)); for literal rows it's exact F(Psi(j))!
        // Also compute exact prev[j]
        let mut prev = vec![0u32; m];
        for i in 0..m {
            prev[next[i] as usize] = i as u32;
        }

        // Run D_alt_2step_lit_oracle
        let mut is_elim = vec![0u8; m];
        let mut cur = mark;
        let mut prev_was_kept_lit = false;
        let mut cur_lit_run = 0usize;
        for _ in 0..m {
            let is_lit = code[cur] < 256;
            if is_lit {
                cur_lit_run += 1;
            } else if cur_lit_run > 0 {
                tour_run_hist[cur_lit_run.min(32)] += 1;
                if cur_lit_run % 2 == 1 {
                    tour_runs_odd += 1;
                } else {
                    tour_runs_even += 1;
                }
                cur_lit_run = 0;
            }
            if is_lit && prev_was_kept_lit && cur != mark {
                is_elim[cur] = 1;
                prev_was_kept_lit = false;
            } else {
                prev_was_kept_lit = is_lit;
            }
            cur = next[cur] as usize;
        }
        if cur_lit_run > 0 {
            tour_run_hist[cur_lit_run.min(32)] += 1;
            if cur_lit_run % 2 == 1 {
                tour_runs_odd += 1;
            } else {
                tour_runs_even += 1;
            }
        }

        // Accumulate stats
        tot_m += m as u64;
        let mut blk_bg1 = vec![0u32; 65536];
        let mut blk_db2: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();

        for i in 0..m {
            let is_lit = code[i] < 256;
            if !is_lit {
                tot_nonlit += 1;
                continue;
            }
            tot_lit += 1;
            let el = is_elim[i] as u64;
            tot_elim += el;
            let p_i = prev[i] as usize;
            let prev_is_lit = code[p_i] < 256;
            if prev_is_lit {
                tot_lit_prev_lit += 1;
            } else {
                tot_lit_prev_nonlit += 1;
            }

            let l = row_l[i] as usize;
            let f_b = row_f[i] as usize;
            let f2 = row_f[next[i] as usize] as usize;
            cnt_f[f_b] += 1;
            pos_f[f_b] += el;
            cnt_l[l] += 1;
            pos_l[l] += el;
            cnt_lf[(l << 8) | f_b] += 1;
            pos_lf[(l << 8) | f_b] += el;
            cnt_w[row_w[i] as usize] += 1;
            pos_w[row_w[i] as usize] += el;
            cnt_woff[row_w[i] as usize * 18 + row_off[i] as usize] += 1;
            pos_woff[row_w[i] as usize * 18 + row_off[i] as usize] += el;

            let tri = ((l as u32) << 16) | ((f_b as u32) << 8) | (f2 as u32);
            let e_tri = trigram_oracle.entry(tri).or_insert((0, 0));
            e_tri.0 += 1;
            e_tri.1 += el;

            if i + 1 < m && code[i + 1] < 256 && row_run_id[i] == row_run_id[i + 1] {
                adj_same_lrun_pairs += 1;
                if is_elim[i] == is_elim[i + 1] {
                    adj_same_lrun_agree += 1;
                }
                if row_f[i] == row_f[i + 1] {
                    adj_same_lrun_same_f_pairs += 1;
                    if is_elim[i] == is_elim[i + 1] {
                        adj_same_lrun_same_f_agree += 1;
                    }
                }
            }

            if prev_is_lit && i != mark {
                lit_v_both_lit_tot += 1;
                blk_bg1[(l << 8) | f_b] += 1;
                bg1_global[(l << 8) | f_b] += 1;
                *blk_db2.entry(tri).or_insert(0) += 1;
                *db2_trigrams_global.entry(tri).or_insert(0) += 1;
            }
        }

        // Per-block greedy Max-Cut on 1-gram graph (directed A -> B)
        let mut side1 = [false; 256]; // false = A, true = B
        for _pass in 0..8 {
            let mut changed = false;
            for b in 0..256 {
                let mut gain_if_a = 0i64; // edges b -> B
                let mut gain_if_b = 0i64; // edges A -> b
                for o in 0..256 {
                    if o == b {
                        continue;
                    }
                    if side1[o] {
                        gain_if_a += blk_bg1[(b << 8) | o] as i64;
                    } else {
                        gain_if_b += blk_bg1[(o << 8) | b] as i64;
                    }
                }
                let want_b = gain_if_b > gain_if_a;
                if want_b != side1[b] {
                    side1[b] = want_b;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for a in 0..256 {
            if !side1[a] {
                for b in 0..256 {
                    if side1[b] {
                        bg1_perblk_cut_tot += blk_bg1[(a << 8) | b] as u64;
                    }
                }
            }
        }
        // Check how many NON-literal or prev-non-literal rows fall in (L in A, F in B)
        for i in 0..m {
            if !side1[row_l[i] as usize] && side1[row_f[i] as usize] && i != mark {
                if code[i] >= 256 || code[prev[i] as usize] >= 256 {
                    nonlit_hit_in_ab_tot += 1;
                }
            }
        }

        // Per-block greedy Max-Cut on 2-gram De Bruijn graph (vertices = active bigrams, edge (a,b)->(b,c) = trigram (a,b,c))
        let mut out_adj: std::collections::HashMap<u16, Vec<(u16, u32)>> =
            std::collections::HashMap::new();
        let mut in_adj: std::collections::HashMap<u16, Vec<(u16, u32)>> =
            std::collections::HashMap::new();
        let mut verts: Vec<u16> = Vec::new();
        for (&tri, &w) in &blk_db2 {
            let u = (tri >> 8) as u16;
            let v = (tri & 0xFFFF) as u16;
            if u == v {
                continue;
            }
            out_adj.entry(u).or_default().push((v, w));
            in_adj.entry(v).or_default().push((u, w));
        }
        let mut seen_v = vec![false; 65536];
        for &u in out_adj.keys().chain(in_adj.keys()) {
            if !seen_v[u as usize] {
                seen_v[u as usize] = true;
                verts.push(u);
            }
        }
        verts.sort_unstable();
        let mut side2 = vec![false; 65536];
        // Initialize deterministically by hash parity
        for &v in &verts {
            side2[v as usize] = ((v.wrapping_mul(0x9E37) >> 8) & 1) == 1;
        }
        for _pass in 0..10 {
            let mut changed = false;
            for &v in &verts {
                let mut gain_a = 0i64;
                if let Some(outs) = out_adj.get(&v) {
                    for &(dst, w) in outs {
                        if side2[dst as usize] {
                            gain_a += w as i64;
                        }
                    }
                }
                let mut gain_b = 0i64;
                if let Some(ins) = in_adj.get(&v) {
                    for &(src, w) in ins {
                        if !side2[src as usize] {
                            gain_b += w as i64;
                        }
                    }
                }
                let want_b = gain_b > gain_a;
                if want_b != side2[v as usize] {
                    side2[v as usize] = want_b;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (&tri, &w) in &blk_db2 {
            let u = (tri >> 8) as usize;
            let v = (tri & 0xFFFF) as usize;
            if !side2[u] && side2[v] {
                db2_perblk_cut_tot += w as u64;
            }
        }
    }

    // Global static 2-gram De Bruijn Max-Cut
    let mut g_out: std::collections::HashMap<u16, Vec<(u16, u64)>> = std::collections::HashMap::new();
    let mut g_in: std::collections::HashMap<u16, Vec<(u16, u64)>> = std::collections::HashMap::new();
    for (&tri, &w) in &db2_trigrams_global {
        let u = (tri >> 8) as u16;
        let v = (tri & 0xFFFF) as u16;
        if u == v {
            continue;
        }
        g_out.entry(u).or_default().push((v, w));
        g_in.entry(v).or_default().push((u, w));
    }
    let mut g_verts: Vec<u16> = Vec::new();
    let mut g_seen = vec![false; 65536];
    for &u in g_out.keys().chain(g_in.keys()) {
        if !g_seen[u as usize] {
            g_seen[u as usize] = true;
            g_verts.push(u);
        }
    }
    g_verts.sort_unstable();
    let mut g_side2 = vec![false; 65536];
    for &v in &g_verts {
        g_side2[v as usize] = ((v.wrapping_mul(0x9E37) >> 8) & 1) == 1;
    }
    for _ in 0..16 {
        let mut changed = false;
        for &v in &g_verts {
            let mut ga = 0i64;
            if let Some(outs) = g_out.get(&v) {
                for &(d, w) in outs {
                    if g_side2[d as usize] {
                        ga += w as i64;
                    }
                }
            }
            let mut gb = 0i64;
            if let Some(ins) = g_in.get(&v) {
                for &(s, w) in ins {
                    if !g_side2[s as usize] {
                        gb += w as i64;
                    }
                }
            }
            let wb = gb > ga;
            if wb != g_side2[v as usize] {
                g_side2[v as usize] = wb;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut db2_static_cut = 0u64;
    for (&tri, &w) in &db2_trigrams_global {
        let u = (tri >> 8) as usize;
        let v = (tri & 0xFFFF) as usize;
        if !g_side2[u] && g_side2[v] {
            db2_static_cut += w;
        }
    }

    // Compute entropies
    let p_base = tot_elim as f64 / tot_lit as f64;
    let h_base = binary_entropy(p_base);
    let (h_f, bc_f) = cond_entropy_from_counts(&cnt_f, &pos_f);
    let (h_l, bc_l) = cond_entropy_from_counts(&cnt_l, &pos_l);
    let (h_lf, bc_lf) = cond_entropy_from_counts(&cnt_lf, &pos_lf);
    let (h_w, bc_w) = cond_entropy_from_counts(&cnt_w, &pos_w);
    let (h_woff, bc_woff) = cond_entropy_from_counts(&cnt_woff, &pos_woff);
    let tri_tots: Vec<u64> = trigram_oracle.values().map(|x| x.0).collect();
    let tri_poss: Vec<u64> = trigram_oracle.values().map(|x| x.1).collect();
    let (h_tri, bc_tri) = cond_entropy_from_counts(&tri_tots, &tri_poss);

    println!("=== D_alt_2step_lit_oracle EXACT CHARACTERISATION (233 Open Wikidata blocks) ===");
    println!("m = {tot_m}, lit = {tot_lit} ({:.2}%), nonlit = {tot_nonlit} ({:.2}%)",
        100.0 * tot_lit as f64 / tot_m as f64, 100.0 * tot_nonlit as f64 / tot_m as f64);
    println!("oracle elim = {tot_elim} ({:.3}% of m, {:.2}% of lit)",
        100.0 * tot_elim as f64 / tot_m as f64, 100.0 * p_base);
    println!("lit with lit-prev = {tot_lit_prev_lit} ({:.2}% of lit), lit with nonlit-prev = {tot_lit_prev_nonlit} ({:.2}% of lit)",
        100.0 * tot_lit_prev_lit as f64 / tot_lit as f64,
        100.0 * tot_lit_prev_nonlit as f64 / tot_lit as f64);
    println!("tour literal runs: odd={tour_runs_odd}, even={tour_runs_even} (odd/2 loss = {})", tour_runs_odd / 2);
    print!("tour_run_hist[1..=12]: ");
    for k in 1..=12 {
        print!("{k}:{} ", tour_run_hist[k]);
    }
    println!("(>=32: {})", tour_run_hist[32]);

    println!("\n=== LOCALITY & CONDITIONAL ENTROPY OF ORACLE SELECTION ===");
    println!("Within same thin L-run (adj lit pairs): agree = {adj_same_lrun_agree}/{adj_same_lrun_pairs} ({:.2}%)",
        100.0 * adj_same_lrun_agree as f64 / adj_same_lrun_pairs as f64);
    println!("Within same thin L-run AND same F-byte: agree = {adj_same_lrun_same_f_agree}/{adj_same_lrun_same_f_pairs} ({:.2}%)",
        100.0 * adj_same_lrun_same_f_agree as f64 / adj_same_lrun_same_f_pairs as f64);
    println!("Base H(E)              = {h_base:.4} bits (majority acc = {:.2}%)", 100.0 * p_base.max(1.0 - p_base));
    println!("H(E | F)               = {h_f:.4} bits (I = {:.4}, Bayes acc = {:.2}%)", h_base - h_f, 100.0 * bc_f as f64 / tot_lit as f64);
    println!("H(E | L)               = {h_l:.4} bits (I = {:.4}, Bayes acc = {:.2}%)", h_base - h_l, 100.0 * bc_l as f64 / tot_lit as f64);
    println!("H(E | L, F)            = {h_lf:.4} bits (I = {:.4}, Bayes acc = {:.2}%)", h_base - h_lf, 100.0 * bc_lf as f64 / tot_lit as f64);
    println!("H(E | L, F, F2)        = {h_tri:.4} bits (I = {:.4}, Bayes acc = {:.2}%, {} distinct 3-grams)",
        h_base - h_tri, 100.0 * bc_tri as f64 / tot_lit as f64, trigram_oracle.len());
    println!("H(E | run_w)           = {h_w:.4} bits (I = {:.4}, Bayes acc = {:.2}%)", h_base - h_w, 100.0 * bc_w as f64 / tot_lit as f64);
    println!("H(E | run_w, run_off)  = {h_woff:.4} bits (I = {:.4}, Bayes acc = {:.2}%)", h_base - h_woff, 100.0 * bc_woff as f64 / tot_lit as f64);

    println!("\n=== INDEPENDENT-SET (1-HOP, 0-CHAIN) LOCAL SELECTION CEILINGS ===");
    println!("1-gram bipartite per-block Max-Cut : {bg1_perblk_cut_tot:10} ({:.2}% of m, {:.2}% of oracle)",
        100.0 * bg1_perblk_cut_tot as f64 / tot_m as f64,
        100.0 * bg1_perblk_cut_tot as f64 / tot_elim as f64);
    println!("  (non-lit/prev-nonlit rows inside A->B: {nonlit_hit_in_ab_tot})");
    println!("2-gram De Bruijn static Max-Cut    : {db2_static_cut:10} ({:.2}% of m, {:.2}% of oracle)",
        100.0 * db2_static_cut as f64 / tot_m as f64,
        100.0 * db2_static_cut as f64 / tot_elim as f64);
    println!("2-gram De Bruijn per-block Max-Cut : {db2_perblk_cut_tot:10} ({:.2}% of m, {:.2}% of oracle)",
        100.0 * db2_perblk_cut_tot as f64 / tot_m as f64,
        100.0 * db2_perblk_cut_tot as f64 / tot_elim as f64);
    println!("Oracle 2-step lit ceiling          : {tot_elim:10} ({:.2}% of m, 100.00% of oracle)",
        100.0 * tot_elim as f64 / tot_m as f64);
    println!("(eligible lit-with-lit-prev rows   : {lit_v_both_lit_tot})");
}
