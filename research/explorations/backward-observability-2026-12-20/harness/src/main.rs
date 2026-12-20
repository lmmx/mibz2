#![forbid(unsafe_code)]
//! Exact 431-block Wikidata observability census across all 8 decoder boundaries (B1-B8).
//! Reuses mibz2::stream::{Event, Scanner, SliceSource}, mibz2::mtf, and mibz2::Kernels.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashSet;
use std::path::Path;

const PROD_LIMIT: usize = 16;

fn load_open_block_ids(cost_tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut is_open = vec![false; 431];
    let mut count = 0usize;
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols[0].parse::<usize>().unwrap();
        if cols[1] == "1" {
            is_open[id] = true;
            count += 1;
        }
    }
    assert_eq!(count, 233, "expected 233 Open blocks");
    is_open
}

fn build_lf_psi(l: &[u8], counts: &[u32; 256]) -> (Vec<u32>, Vec<u32>, [u32; 256]) {
    let n = l.len();
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut cur = base;
    let mut lf = vec![0u32; n];
    let mut psi = vec![0u32; n];
    for (pos, &sym) in l.iter().enumerate() {
        let idx = cur[sym as usize];
        cur[sym as usize] += 1;
        lf[pos] = idx;
        psi[idx as usize] = pos as u32;
    }
    (lf, psi, base)
}

fn count_orbit(psi: &[u32], orig: usize) -> usize {
    let n = psi.len();
    if n == 0 || orig >= n {
        return 0;
    }
    let mut cur = orig;
    let mut steps = 0usize;
    loop {
        cur = psi[cur] as usize;
        steps += 1;
        if cur == orig || steps > n {
            break;
        }
    }
    steps
}

fn unrle_stats(pre: &[u8]) -> (u64, u64, u64, u64, u64) {
    // returns (out_bytes, rle1_runs, non_canonical_q, total_tiles_8k, clean_tiles_8k)
    let n = pre.len();
    let mut i = 0usize;
    let mut out_bytes = 0u64;
    let mut runs = 0u64;
    let mut non_canon = 0u64;
    let tile = 8192usize;
    let ntiles = n.div_ceil(tile) as u64;
    let mut dirty_tiles: HashSet<usize> = HashSet::new();
    while i < n {
        let c = pre[i];
        if i + 3 < n && pre[i + 1] == c && pre[i + 2] == c && pre[i + 3] == c {
            let k = pre[i + 4];
            runs += 1;
            out_bytes += 4 + k as u64;
            dirty_tiles.insert(i / tile);
            dirty_tiles.insert((i + 4) / tile);
            if k < 255 && i + 5 < n && pre[i + 5] == c {
                non_canon += 1;
            }
            i += 5;
        } else {
            out_bytes += 1;
            i += 1;
        }
    }
    let clean = ntiles.saturating_sub(dirty_tiles.len() as u64);
    (out_bytes, runs, non_canon, ntiles, clean)
}

/// Exact Open auxiliary WordIET elimination on a real block using compact tape slices.
/// Returns (steps, self_close, bot_wins, top_wins, equal, puts, put_bytes,
///          surv_long_bytes, raw_bands, merged_bands, distinct_words, lit_bands, lit_rows,
///          inl_bands, long_bands, d_gaps_nz, i_gaps_nz, d_gap_slots, i_gap_slots,
///          m, two_step_indep_lit, orig_in_single_cyc).
struct ElimStats {
    steps: u64,
    self_close: u64,
    bot_wins: u64,
    top_wins: u64,
    equal: u64,
    puts: u64,
    put_bytes: u64,
    puts_nonlit: u64,
    put_bytes_nonlit: u64,
    surv_word_bytes: u64,
    surv_long_bytes: u64,
    raw_bands: u64,
    aux_merged_bands: u64,
    true_merged_bands: u64,
    distinct_words: u64,
    lit_bands: u64,
    lit_rows: u64,
    inl_rows: u64,
    long_rows: u64,
    d_gaps_nz: u64,
    i_gaps_nz: u64,
    d_gap_slots: u64,
    i_gap_slots: u64,
    m: u64,
    two_step_indep_lit: u64,
    f_kept_verified: u64,
    total_strips: u64,
}

fn simulate_open_aux_elim(
    l: &[u8],
    lf: &[u32],
    psi: &[u32],
    runs: &[(u8, usize, usize)], // (sym, start, width)
    orig_ptr: usize,
) -> ElimStats {
    let n = l.len();
    let mut strips: Vec<(u8, usize, usize, usize)> = Vec::new();
    for &(sym, start, w) in runs {
        if w > PROD_LIMIT {
            // Production Open retains orig_ptr if it lies inside a thick strip,
            // splitting the strip around orig_ptr into prefix/suffix (thick if > PROD_LIMIT).
            if orig_ptr >= start && orig_ptr < start + w {
                let left_w = orig_ptr - start;
                if left_w > PROD_LIMIT {
                    strips.push((sym, start, lf[start] as usize, left_w));
                }
                let right_start = orig_ptr + 1;
                let right_w = start + w - right_start;
                if right_w > PROD_LIMIT {
                    strips.push((sym, right_start, lf[right_start] as usize, right_w));
                }
            } else {
                strips.push((sym, start, lf[start] as usize, w));
            }
        }
    }
    let ns = strips.len();
    let cap = ns * 3 + 4;
    let mut width = vec![0u32; cap];
    let mut woff = vec![0u32; cap];
    let mut wlen = vec![0u32; cap];
    let mut tape: Vec<u8> = Vec::with_capacity(n / 2);

    const NIL: u32 = u32::MAX;
    let mut t_prev = vec![NIL; cap];
    let mut t_next = vec![NIL; cap];
    let mut b_prev = vec![NIL; cap];
    let mut b_next = vec![NIL; cap];

    let mut next_id = 1u32;
    for &(sym, _frm, _to, w) in &strips {
        let id = next_id as usize;
        next_id += 1;
        width[id] = w as u32;
        woff[id] = tape.len() as u32;
        wlen[id] = 1;
        tape.push(sym);
    }

    let mut order0 = Vec::with_capacity(ns * 2 + 1);
    let mut term1 = Vec::with_capacity(ns + 1);
    let mut d_gaps_nz = 0u64;
    let mut x = 0usize;
    for (i, &(_sym, frm, _to, w)) in strips.iter().enumerate() {
        let gw = frm - x;
        if gw > 0 {
            let id = next_id as usize;
            next_id += 1;
            width[id] = gw as u32;
            order0.push(id as u32);
            term1.push(id as u32);
            d_gaps_nz += 1;
        }
        order0.push((i + 1) as u32);
        x = frm + w;
    }
    if x < n {
        let gw = n - x;
        let id = next_id as usize;
        next_id += 1;
        width[id] = gw as u32;
        order0.push(id as u32);
        term1.push(id as u32);
        d_gaps_nz += 1;
    }

    let mut img_idx: Vec<usize> = (0..ns).collect();
    img_idx.sort_by_key(|&i| strips[i].2);
    let mut order1 = Vec::with_capacity(ns * 2 + 1);
    let mut term0 = Vec::with_capacity(ns + 1);
    let mut i_gaps_nz = 0u64;
    let mut m = 0usize;
    x = 0;
    for si in img_idx {
        let (_sym, _frm, to, w) = strips[si];
        let gw = to - x;
        if gw > 0 {
            let id = next_id as usize;
            next_id += 1;
            width[id] = gw as u32;
            order1.push(id as u32);
            term0.push(id as u32);
            i_gaps_nz += 1;
            m += gw;
        }
        order1.push((si + 1) as u32);
        x = to + w;
    }
    if x < n {
        let gw = n - x;
        let id = next_id as usize;
        width[id] = gw as u32;
        order1.push(id as u32);
        term0.push(id as u32);
        i_gaps_nz += 1;
        m += gw;
    }

    let top_init: Vec<u32> = term0.into_iter().chain(order0).collect();
    let bot_init: Vec<u32> = term1.into_iter().chain(order1).collect();

    let mut t_tail = NIL;
    for i in 0..top_init.len() {
        let a = top_init[i] as usize;
        if i > 0 {
            t_prev[a] = top_init[i - 1];
        }
        if i + 1 < top_init.len() {
            t_next[a] = top_init[i + 1];
        }
        t_tail = top_init[i];
    }
    let mut b_head = NIL;
    let mut b_tail = NIL;
    for i in 0..bot_init.len() {
        let a = bot_init[i] as usize;
        if i == 0 {
            b_head = bot_init[i];
        }
        if i > 0 {
            b_prev[a] = bot_init[i - 1];
        }
        if i + 1 < bot_init.len() {
            b_next[a] = bot_init[i + 1];
        }
        b_tail = bot_init[i];
    }

    let mut total_w = m + n;
    let mut steps = 0u64;
    let mut self_close = 0u64;
    let mut bot_wins = 0u64;
    let mut top_wins = 0u64;
    let mut equal = 0u64;
    let mut puts = 0u64;
    let mut put_bytes = 0u64;
    let mut puts_nonlit = 0u64;
    let mut put_bytes_nonlit = 0u64;

    while total_w > m {
        let xu = t_tail;
        let yu = b_tail;
        let xi = xu as usize;
        let yi = yu as usize;
        let wx = width[xi];
        let wy = width[yi];
        steps += 1;
        if xu == yu {
            self_close += 1;
            t_tail = t_prev[xi];
            if t_tail != NIL {
                t_next[t_tail as usize] = NIL;
            }
            b_tail = b_prev[yi];
            if b_tail != NIL {
                b_next[b_tail as usize] = NIL;
            }
            total_w -= wx as usize;
        } else {
            let lx = wlen[xi] as usize;
            let ly = wlen[yi] as usize;
            let nlen = lx + ly;
            let noff = tape.len() as u32;
            if nlen > 0 {
                let ox = woff[xi] as usize;
                let oy = woff[yi] as usize;
                tape.extend_from_within(ox..ox + lx);
                tape.extend_from_within(oy..oy + ly);
                puts += 1;
                put_bytes += nlen as u64;
                if nlen > 1 {
                    puts_nonlit += 1;
                    put_bytes_nonlit += nlen as u64;
                }
            }
            if wx < wy {
                bot_wins += 1;
                t_tail = t_prev[xi];
                if t_tail != NIL {
                    t_next[t_tail as usize] = NIL;
                }
                let yn = t_next[yi];
                t_prev[xi] = yu;
                t_next[xi] = yn;
                t_next[yi] = xu;
                if yn != NIL {
                    t_prev[yn as usize] = xu;
                } else {
                    t_tail = xu;
                }
                width[yi] = wy - wx;
                woff[xi] = noff;
                wlen[xi] = nlen as u32;
                total_w -= wx as usize;
            } else if wy < wx {
                top_wins += 1;
                b_tail = b_prev[yi];
                if b_tail != NIL {
                    b_next[b_tail as usize] = NIL;
                }
                let xn = b_next[xi];
                b_prev[yi] = xu;
                b_next[yi] = xn;
                b_next[xi] = yu;
                if xn != NIL {
                    b_prev[xn as usize] = yu;
                } else {
                    b_tail = yu;
                }
                width[xi] = wx - wy;
                woff[yi] = noff;
                wlen[yi] = nlen as u32;
                total_w -= wy as usize;
            } else {
                equal += 1;
                t_tail = t_prev[xi];
                if t_tail != NIL {
                    t_next[t_tail as usize] = NIL;
                }
                let yp = t_prev[yi];
                let yn = t_next[yi];
                t_prev[xi] = yp;
                t_next[xi] = yn;
                if yp != NIL {
                    t_next[yp as usize] = xu;
                }
                if yn != NIL {
                    t_prev[yn as usize] = xu;
                } else {
                    t_tail = xu;
                }
                b_tail = b_prev[yi];
                if b_tail != NIL {
                    b_next[b_tail as usize] = NIL;
                }
                woff[xi] = noff;
                wlen[xi] = nlen as u32;
                total_w -= wx as usize;
            }
        }
    }

    // Compute exact F_kept[k] = L[psi[orig_kept_row]] for every kept row in order
    let mut is_strip = vec![false; n];
    for &(_sym, start, _to, w) in &strips {
        for r in start..start + w {
            is_strip[r] = true;
        }
    }
    let mut f_kept = Vec::with_capacity(m);
    for row in 0..n {
        if !is_strip[psi[row] as usize] {
            f_kept.push(l[psi[row] as usize]);
        }
    }
    assert_eq!(f_kept.len(), m);

    // Compute startOf in top order
    let mut t_head = t_tail;
    while t_head != NIL && t_prev[t_head as usize] != NIL {
        t_head = t_prev[t_head as usize];
    }
    let mut t_start = vec![0u32; cap];
    let mut pos = 0u32;
    let mut cur = t_head;
    while cur != NIL {
        let ci = cur as usize;
        t_start[ci] = pos;
        pos += width[ci];
        cur = t_next[cur as usize];
    }
    assert_eq!(pos as usize, m);

    // Walk bot order to collect bands, dedup stats, mergeable bands, and build psi_m.
    // Auxiliary IET convention: wlen == 0 means untouched 1-byte literal [F_kept[k]];
    // actual return word length is wl + 1 (so 1..=15 -> 2..=16 inline, >=16 -> LONG >16 B).
    let mut raw_bands = 0u64;
    let mut aux_merged_bands = 0u64;
    let mut true_merged_bands = 0u64;
    let mut prev_dst_end = u32::MAX;
    let mut prev_word: Option<&[u8]> = None;
    let mut prev_fbyte: Option<u8> = None;
    let mut word_set: HashSet<&[u8]> = HashSet::new();
    let mut surv_word_bytes = 0u64;
    let mut surv_long_bytes = 0u64;
    let mut lit_bands = 0u64;
    let mut lit_rows = 0u64;
    let mut inl_rows = 0u64;
    let mut long_rows = 0u64;

    let mut psi_m = vec![0u32; m];
    let mut is_lit_row = vec![false; m];
    let mut f_kept_verified = 0u64;
    let mut bpos = 0usize;
    cur = b_head;
    while cur != NIL {
        let ci = cur as usize;
        let w = width[ci];
        let dst = t_start[ci];
        let wl = wlen[ci] as usize;
        let wo = woff[ci] as usize;
        let wd = &tape[wo..wo + wl];
        let emitted_len = wl + 1;
        raw_bands += 1;
        if wl > 0 {
            word_set.insert(wd);
            surv_word_bytes += wl as u64;
        }
        if emitted_len > 16 {
            surv_long_bytes += wl as u64;
        }
        if wl == 0 {
            lit_bands += 1;
            lit_rows += w as u64;
        } else if emitted_len <= 16 {
            inl_rows += w as u64;
        } else {
            long_rows += w as u64;
        }
        if prev_word == Some(wd) && dst == prev_dst_end {
            // Mergeable ignoring F-bucket byte on wl == 0
        } else {
            aux_merged_bands += 1;
        }
        // True emitted-word merging: if wl == 0, adjacent bands only share word if F-byte matches too
        let f_first = f_kept[bpos];
        let mut f_uniform = true;
        for d in 1..w as usize {
            if f_kept[bpos + d] != f_first {
                f_uniform = false;
                break;
            }
        }
        let can_true_merge = prev_word == Some(wd)
            && dst == prev_dst_end
            && (wl > 0 || (prev_fbyte == Some(f_first) && f_uniform));
        if !can_true_merge {
            true_merged_bands += 1;
        }
        prev_word = Some(wd);
        prev_dst_end = dst + w;
        prev_fbyte = if f_uniform { Some(f_first) } else { None };

        for d in 0..w as usize {
            psi_m[bpos + d] = dst + d as u32;
            if wl == 0 {
                f_kept_verified += 1;
            }
        }
        bpos += w as usize;
        cur = b_next[ci];
    }
    assert_eq!(bpos, m);

    // Populate is_lit_row in top order (the row whose return word is emitted by psi_m[src] -> dst)
    let mut p_top = 0usize;
    cur = t_head;
    while cur != NIL {
        let ci = cur as usize;
        let w = width[ci] as usize;
        let wl = wlen[ci] as usize;
        let lit = wl == 0;
        for d in 0..w {
            is_lit_row[p_top + d] = lit;
        }
        p_top += w;
        cur = t_next[ci];
    }

    // Compute greedy 2-step independent set of lit-in / lit-out rows (excluding row 0 as mark stand-in)
    let mut pred_m = vec![0u32; m];
    for (src, &dst) in psi_m.iter().enumerate() {
        pred_m[dst as usize] = src as u32;
    }
    let mut blocked = vec![false; m];
    blocked[0] = true;
    let mut two_step_indep_lit = 0u64;
    for k in 1..m {
        if !blocked[k] && is_lit_row[k] {
            let pr = pred_m[k] as usize;
            let nx = psi_m[k] as usize;
            if is_lit_row[pr] && !blocked[pr] && !blocked[nx] {
                two_step_indep_lit += 1;
                blocked[k] = true;
                blocked[pr] = true;
                blocked[nx] = true;
            }
        }
    }

    ElimStats {
        steps,
        self_close,
        bot_wins,
        top_wins,
        equal,
        puts,
        put_bytes,
        puts_nonlit,
        put_bytes_nonlit,
        surv_word_bytes,
        surv_long_bytes,
        raw_bands,
        aux_merged_bands,
        true_merged_bands,
        distinct_words: word_set.len() as u64,
        lit_bands,
        lit_rows,
        inl_rows,
        long_rows,
        d_gaps_nz,
        i_gaps_nz,
        d_gap_slots: ns as u64 + 1,
        i_gap_slots: ns as u64 + 1,
        m: m as u64,
        two_step_indep_lit,
        f_kept_verified,
        total_strips: ns as u64,
    }
}

fn main() {
    let corpus_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let cost_tsv = Path::new("research/cost-map/results/block-costs.tsv");
    let is_open = load_open_block_ids(cost_tsv);

    let data = std::fs::read(&corpus_path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut blk_idx = 0usize;

    // B1 aggregates
    let mut b1_huff_syms_all = 0u64;
    let mut b1_huff_syms_open = 0u64;
    let mut b1_run_syms_open = 0u64;
    let mut b1_in_use_total = 0u64;
    let mut b1_unused_tail_total = 0u64;
    let mut b1_used_sym_count = 0u64;

    // B2 aggregates
    let mut b2_max_runs_open = 0u64;
    let mut b2_w127_extra_recs = 0u64;
    let mut b2_thin_runs = 0u64;
    let mut b2_thin_w1_rows = 0u64;
    let mut b2_thin_ramp_steps = 0u64; // w - 1 steps inside thin runs (predictable +1)
    let mut b2_thick_runs = 0u64;
    let mut b2_open_n = 0u64;
    let mut b2_open_multi_cyc = 0u64;

    // B3/B4/B5/B6 aggregates
    let mut tot_steps = 0u64;
    let mut tot_sc = 0u64;
    let mut tot_bw = 0u64;
    let mut tot_tw = 0u64;
    let mut tot_eq = 0u64;
    let mut tot_puts = 0u64;
    let mut tot_put_bytes = 0u64;
    let mut tot_puts_nonlit = 0u64;
    let mut tot_put_bytes_nonlit = 0u64;
    let mut tot_surv_word_bytes = 0u64;
    let mut tot_surv_long_bytes = 0u64;
    let mut tot_raw_bands = 0u64;
    let mut tot_aux_merged_bands = 0u64;
    let mut tot_true_merged_bands = 0u64;
    let mut tot_distinct_words = 0u64;
    let mut tot_lit_bands = 0u64;
    let mut tot_lit_rows = 0u64;
    let mut tot_inl_rows = 0u64;
    let mut tot_long_rows = 0u64;
    let mut tot_d_gaps_nz = 0u64;
    let mut tot_i_gaps_nz = 0u64;
    let mut tot_d_gap_slots = 0u64;
    let mut tot_i_gap_slots = 0u64;
    let mut tot_m = 0u64;
    let mut tot_two_step = 0u64;
    let mut tot_f_kept = 0u64;
    let mut tot_strips = 0u64;

    // B7 aggregates (Open)
    let mut b7_out_bytes = 0u64;
    let mut b7_rle1_runs = 0u64;
    let mut b7_non_canon = 0u64;
    let mut b7_tiles_8k = 0u64;
    let mut b7_clean_tiles_8k = 0u64;

    // B8 aggregates (non-Open)
    let mut b8_blocks = 0u64;
    let mut b8_n = 0u64;
    let mut b8_out_bytes = 0u64;
    let mut b8_max_runs = 0u64;
    let mut b8_multi_cyc = 0u64;
    let mut b8_unreach_rows = 0u64;

    let mut open_seen = 0u64;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = blk_idx < is_open.len() && is_open[blk_idx];
        let hsyms = b.syms.len() as u64;
        b1_huff_syms_all += hsyms;

        if is_o {
            b1_huff_syms_open += hsyms;
            let mut run_s = 0u64;
            let mut max_rank = 0u16;
            for &s in &b.syms {
                if s == b.eob {
                    continue;
                }
                if s <= 1 {
                    run_s += 1;
                } else if s > max_rank {
                    max_rank = s;
                }
            }
            b1_run_syms_open += run_s;
            let in_use_cnt = (b.eob as u64).saturating_sub(1);
            b1_in_use_total += in_use_cnt;
            let max_idx = (max_rank as u64).saturating_sub(1);
            if in_use_cnt > max_idx + 1 {
                b1_unused_tail_total += in_use_cnt - (max_idx + 1);
            }
        }

        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        let orig = b.orig_ptr as usize;
        let (lf, psi, _base) = build_lf_psi(&ll, &counts);
        let orb_len = count_orbit(&psi, orig);

        // Maximal equal-byte runs of L
        let mut runs: Vec<(u8, usize, usize)> = Vec::new();
        let mut i = 0usize;
        while i < n {
            let c = ll[i];
            let mut j = i + 1;
            while j < n && ll[j] == c {
                j += 1;
            }
            runs.push((c, i, j - i));
            i = j;
        }

        if !is_o {
            b8_blocks += 1;
            b8_n += n as u64;
            b8_max_runs += runs.len() as u64;
            if orb_len < n {
                b8_multi_cyc += 1;
                b8_unreach_rows += (n - orb_len) as u64;
            }
            // Reconstruct pre-RLE1 for out_bytes check
            let mut pre = Vec::with_capacity(n);
            let mut cur = orig;
            for _ in 0..n {
                cur = psi[cur] as usize;
                pre.push(ll[cur]);
            }
            let (ob, _, _, _, _) = unrle_stats(&pre);
            b8_out_bytes += ob;
            blk_idx += 1;
            syms = b.syms;
            continue;
        }

        open_seen += 1;
        b2_open_n += n as u64;
        b2_max_runs_open += runs.len() as u64;
        if orb_len < n {
            b2_open_multi_cyc += 1;
        }
        let used_syms = counts.iter().filter(|&&c| c > 0).count() as u64;
        b1_used_sym_count += used_syms;

        for &(_c, _s, w) in &runs {
            if w > PROD_LIMIT {
                b2_thick_runs += 1;
                // src/runs.rs caps each record width at 127
                b2_w127_extra_recs += ((w - 1) / 127) as u64;
            } else {
                b2_thin_runs += 1;
                if w == 1 {
                    b2_thin_w1_rows += 1;
                }
                b2_thin_ramp_steps += (w - 1) as u64;
            }
        }

        let es = simulate_open_aux_elim(&ll, &lf, &psi, &runs, orig);
        tot_steps += es.steps;
        tot_sc += es.self_close;
        tot_bw += es.bot_wins;
        tot_tw += es.top_wins;
        tot_eq += es.equal;
        tot_puts += es.puts;
        tot_put_bytes += es.put_bytes;
        tot_puts_nonlit += es.puts_nonlit;
        tot_put_bytes_nonlit += es.put_bytes_nonlit;
        tot_surv_word_bytes += es.surv_word_bytes;
        tot_surv_long_bytes += es.surv_long_bytes;
        tot_raw_bands += es.raw_bands;
        tot_aux_merged_bands += es.aux_merged_bands;
        tot_true_merged_bands += es.true_merged_bands;
        tot_distinct_words += es.distinct_words;
        tot_lit_bands += es.lit_bands;
        tot_lit_rows += es.lit_rows;
        tot_inl_rows += es.inl_rows;
        tot_long_rows += es.long_rows;
        tot_d_gaps_nz += es.d_gaps_nz;
        tot_i_gaps_nz += es.i_gaps_nz;
        tot_d_gap_slots += es.d_gap_slots;
        tot_i_gap_slots += es.i_gap_slots;
        tot_m += es.m;
        tot_two_step += es.two_step_indep_lit;
        tot_f_kept += es.f_kept_verified;
        tot_strips += es.total_strips;

        // Reconstruct pre-RLE1 bytes for B7
        let mut pre = Vec::with_capacity(n);
        let mut cur = orig;
        for _ in 0..n {
            cur = psi[cur] as usize;
            pre.push(ll[cur]);
        }
        let (ob, rruns, nc, nt, ct) = unrle_stats(&pre);
        b7_out_bytes += ob;
        b7_rle1_runs += rruns;
        b7_non_canon += nc;
        b7_tiles_8k += nt;
        b7_clean_tiles_8k += ct;

        blk_idx += 1;
        syms = b.syms;
    }

    assert_eq!(open_seen, 233);
    assert_eq!(b8_blocks, 198);

    println!("=== B1: HUFFMAN -> MTF (233 Open / 431 all) ===");
    println!("huff_syms_all={} huff_syms_open={}", b1_huff_syms_all, b1_huff_syms_open);
    println!("runa_runb_syms_open={} ({:.2}% of open huff_syms)", b1_run_syms_open, 100.0 * b1_run_syms_open as f64 / b1_huff_syms_open as f64);
    println!("in_use_total={} used_syms={} unused_tail_entries={} ({:.2}%)", b1_in_use_total, b1_used_sym_count, b1_unused_tail_total, 100.0 * b1_unused_tail_total as f64 / b1_in_use_total as f64);

    println!("\n=== B2: MTF -> PASS 1 (233 Open) ===");
    println!("open_n={} open_multi_cyc={} maximal_runs={} w127_extra_recs={} total_run_recs={}",
             b2_open_n, b2_open_multi_cyc, b2_max_runs_open, b2_w127_extra_recs, b2_max_runs_open + b2_w127_extra_recs);
    println!("thin_runs={} thick_runs={} strips_after_origptr_split={}", b2_thin_runs, b2_thick_runs, tot_strips);

    println!("\n=== B3: PASS 1 -> INDUCTION (+ WIRING) (233 Open) ===");
    println!("m={} thin_runs={} thin_w1_rows={} ({:.2}% of m) thin_ramp_steps={} ({:.2}% of m)",
             tot_m, b2_thin_runs, b2_thin_w1_rows, 100.0 * b2_thin_w1_rows as f64 / tot_m as f64,
             b2_thin_ramp_steps, 100.0 * b2_thin_ramp_steps as f64 / tot_m as f64);
    println!("d_gap_slots={} d_gaps_nz={} ({:.2}% zero) i_gap_slots={} i_gaps_nz={} ({:.2}% zero)",
             tot_d_gap_slots, tot_d_gaps_nz, 100.0 * (1.0 - tot_d_gaps_nz as f64 / tot_d_gap_slots as f64),
             tot_i_gap_slots, tot_i_gaps_nz, 100.0 * (1.0 - tot_i_gaps_nz as f64 / tot_i_gap_slots as f64));
    println!("thin_bytes_vs_ind_gap_info: thin_runs={} ({}B as 2B recs) vs gap_entries={} (zero-included slots={})",
             b2_thin_runs, b2_thin_runs * 2, tot_d_gaps_nz + tot_i_gaps_nz, tot_d_gap_slots + tot_i_gap_slots);

    println!("\n=== B4: INDUCTION -> WIRING (233 Open) ===");
    println!("steps={} (sc={} bw={} tw={} eq={})", tot_steps, tot_sc, tot_bw, tot_tw, tot_eq);
    println!("tape_puts={} tape_put_bytes={} puts_nonlit={} put_bytes_nonlit={}",
             tot_puts, tot_put_bytes, tot_puts_nonlit, tot_put_bytes_nonlit);
    println!("surv_word_bytes={} surv_long_bytes={} dead_tape_pct_all={:.2}% dead_tape_pct_long_vs_put={:.2}%",
             tot_surv_word_bytes, tot_surv_long_bytes,
             100.0 * (1.0 - tot_surv_word_bytes as f64 / tot_put_bytes as f64),
             100.0 * (1.0 - tot_surv_long_bytes as f64 / tot_put_bytes_nonlit as f64));
    println!("raw_bands={} aux_merged_bands={} (aux_mergeable={} = {:.2}%) true_merged_bands={} (true_mergeable={} = {:.2}%)",
             tot_raw_bands, tot_aux_merged_bands, tot_raw_bands - tot_aux_merged_bands,
             100.0 * (1.0 - tot_aux_merged_bands as f64 / tot_raw_bands as f64),
             tot_true_merged_bands, tot_raw_bands - tot_true_merged_bands,
             100.0 * (1.0 - tot_true_merged_bands as f64 / tot_raw_bands as f64));
    println!("distinct_nonlit_words={} (raw_nonlit_bands={} dedup_ratio={:.2}x)",
             tot_distinct_words, tot_raw_bands - tot_lit_bands,
             (tot_raw_bands - tot_lit_bands) as f64 / tot_distinct_words.max(1) as f64);
    println!("lit_bands={} ({:.2}% of bands) lit_rows={} ({:.2}% of m) inl_rows={} ({:.2}%) long_rows={} ({:.2}%)",
             tot_lit_bands, 100.0 * tot_lit_bands as f64 / tot_raw_bands as f64,
             tot_lit_rows, 100.0 * tot_lit_rows as f64 / tot_m as f64,
             tot_inl_rows, 100.0 * tot_inl_rows as f64 / tot_m as f64,
             tot_long_rows, 100.0 * tot_long_rows as f64 / tot_m as f64);

    println!("\n=== B5: WIRING -> CHASE (233 Open) ===");
    println!("m={} links_bytes_4m={} lit_rows_f_kept={} ({:.2}% of m) two_step_indep_lit={} ({:.2}% of m)",
             tot_m, tot_m * 4, tot_f_kept, 100.0 * tot_f_kept as f64 / tot_m as f64,
             tot_two_step, 100.0 * tot_two_step as f64 / tot_m as f64);

    println!("\n=== B6: CHASE -> SPELLING (233 Open) ===");
    println!("tour_codes_m={} tour_code_bytes_2m={} spelled_n={} lit1_codes={} ({:.2}% of codes, 2B->1B)",
             tot_m, tot_m * 2, b2_open_n, tot_lit_rows, 100.0 * tot_lit_rows as f64 / tot_m as f64);

    println!("\n=== B7: SPELLING -> SETTLE (233 Open) ===");
    println!("pre_rle1_n={} out_bytes={} rle1_runs={} non_canon_quartets={} tiles_8k={} clean_tiles_8k={} ({:.2}%)",
             b2_open_n, b7_out_bytes, b7_rle1_runs, b7_non_canon, b7_tiles_8k, b7_clean_tiles_8k,
             100.0 * b7_clean_tiles_8k as f64 / b7_tiles_8k as f64);

    println!("\n=== B8: NON-OPEN ROUTE (198 blocks) ===");
    println!("non_open_blocks={} n={} out_bytes={} ({:.5}% of total) max_runs={} multi_cyc={} unreach_rows={} tvec_bytes_4n={}",
             b8_blocks, b8_n, b8_out_bytes, 100.0 * b8_out_bytes as f64 / (b7_out_bytes + b8_out_bytes) as f64,
             b8_max_runs, b8_multi_cyc, b8_unreach_rows, b8_n * 4);
}
