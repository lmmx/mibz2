#![forbid(unsafe_code)]
//! Exact 431-block Wikidata census for all generalized counterexample witnesses (W1-W9).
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

fn build_lf_psi(l: &[u8], counts: &[u32; 256]) -> (Vec<u32>, Vec<u32>) {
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
    (lf, psi)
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

fn has_rle1_quartet(w: &[u8]) -> bool {
    if w.len() < 4 {
        return false;
    }
    for i in 0..=w.len() - 4 {
        if w[i] == w[i + 1] && w[i + 1] == w[i + 2] && w[i + 2] == w[i + 3] {
            return true;
        }
    }
    false
}

fn unrle_stats(pre: &[u8]) -> (u64, u64, u64, u64) {
    let n = pre.len();
    let mut i = 0usize;
    let mut out_bytes = 0u64;
    let mut runs = 0u64;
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
            i += 5;
        } else {
            out_bytes += 1;
            i += 1;
        }
    }
    let clean = ntiles.saturating_sub(dirty_tiles.len() as u64);
    (out_bytes, runs, ntiles, clean)
}

/// Fast greedy 32 KiB sliding-window LZ77 parse (min match len = 4) over decoded pre-RLE1 bytes.
/// Returns (literals, copies, copy_bytes).
fn lz32k_stats(pre: &[u8]) -> (u64, u64, u64) {
    const WIN: usize = 32768;
    const MIN_LEN: usize = 4;
    const HBITS: usize = 15;
    const HSIZE: usize = 1 << HBITS;
    let mut head = vec![u32::MAX; HSIZE];
    let n = pre.len();
    let mut lits = 0u64;
    let mut copies = 0u64;
    let mut copy_bytes = 0u64;
    let hash4 = |p: &[u8], i: usize| -> usize {
        let v = u32::from_le_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]]);
        ((v.wrapping_mul(0x9E3779B1)) >> (32 - HBITS)) as usize
    };
    let mut i = 0usize;
    while i < n {
        if i + MIN_LEN <= n {
            let h = hash4(pre, i);
            let prev = head[h];
            head[h] = i as u32;
            if prev != u32::MAX && i - prev as usize <= WIN {
                let p = prev as usize;
                let mut l = 0usize;
                let max_l = (n - i).min(256);
                while l < max_l && pre[p + l] == pre[i + l] {
                    l += 1;
                }
                if l >= MIN_LEN {
                    copies += 1;
                    copy_bytes += l as u64;
                    // Insert next few positions weakly to stay fast
                    let step_end = (i + l).min(n.saturating_sub(MIN_LEN));
                    let mut j = i + 1;
                    while j < step_end && j <= i + 4 {
                        head[hash4(pre, j)] = j as u32;
                        j += 1;
                    }
                    i += l;
                    continue;
                }
            }
        }
        lits += 1;
        i += 1;
    }
    (lits, copies, copy_bytes)
}

#[derive(Default)]
struct ElimResult {
    steps: u64,
    sc: u64,
    bw: u64,
    tw: u64,
    eq: u64,
    puts: u64,
    put_bytes: u64,
    surv_word_bytes: u64,
    distinct_nonlit_words: u64,
    distinct_nonlit_bytes: u64,
    clean_surv_words: u64,
    total_surv_words: u64,
    max_word_len: u64,
    m: u64,
    strips: u64,
    // W2 divmod stats on exact same right-end trace
    dm_steps: u64,
    dm_q_ge2: u64,
    dm_unit_saved: u64,
    dm_puts_saved: u64,
    dm_bytes_saved: u64,
    dm_max_q: u64,
    // W5 / W6 stats (only filled for right-end run)
    lit_rows: u64,
    inl_rows: u64,
    long_rows: u64,
    long_bytes_spelled: u64,
    lit_to_lit: u64,
    two_step_indep: u64,
    long_unique_bytes: u64,
    long_distinct_words: u64,
}

fn build_strips(
    lf: &[u32],
    runs: &[(u8, usize, usize)],
    orig_ptr: usize,
) -> Vec<(u8, usize, usize, usize)> {
    let mut strips = Vec::new();
    for &(sym, start, w) in runs {
        if w > PROD_LIMIT {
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
    strips
}

fn run_open_elim(
    l: &[u8],
    psi: &[u32],
    strips: &[(u8, usize, usize, usize)],
    from_left: bool,
    compute_tour_stats: bool,
) -> ElimResult {
    let n = l.len();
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
    for &(sym, _frm, _to, w) in strips {
        let id = next_id as usize;
        next_id += 1;
        width[id] = w as u32;
        woff[id] = tape.len() as u32;
        wlen[id] = 1;
        tape.push(sym);
    }

    let mut order0 = Vec::with_capacity(ns * 2 + 1);
    let mut term1 = Vec::with_capacity(ns + 1);
    let mut thin_dom: Vec<u32> = Vec::new();
    let mut x = 0usize;
    for (i, &(_sym, frm, _to, w)) in strips.iter().enumerate() {
        let gw = frm - x;
        if gw > 0 {
            let id = next_id as usize;
            next_id += 1;
            width[id] = gw as u32;
            order0.push(id as u32);
            term1.push(id as u32);
            if compute_tour_stats {
                thin_dom.extend(x as u32..frm as u32);
            }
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
        if compute_tour_stats {
            thin_dom.extend(x as u32..n as u32);
        }
    }

    let mut img_idx: Vec<usize> = (0..ns).collect();
    img_idx.sort_by_key(|&i| strips[i].2);
    let mut order1 = Vec::with_capacity(ns * 2 + 1);
    let mut term0 = Vec::with_capacity(ns + 1);
    let mut thin_img: Vec<u32> = Vec::new();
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
            m += gw;
            if compute_tour_stats {
                thin_img.extend(x as u32..to as u32);
            }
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
        m += gw;
        if compute_tour_stats {
            thin_img.extend(x as u32..n as u32);
        }
    }

    // For W1 comparison (`from_left = true`), reverse the strip segment order so elimination
    // attacks the left end of the strip region first while keeping term0/term1 untouched.
    let top_init: Vec<u32> = if from_left {
        term0.into_iter().chain(order0.into_iter().rev()).collect()
    } else {
        term0.into_iter().chain(order0).collect()
    };
    let bot_init: Vec<u32> = if from_left {
        term1.into_iter().chain(order1.into_iter().rev()).collect()
    } else {
        term1.into_iter().chain(order1).collect()
    };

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
    let mut b_tail = NIL;
    for i in 0..bot_init.len() {
        let a = bot_init[i] as usize;
        if i > 0 {
            b_prev[a] = bot_init[i - 1];
        }
        if i + 1 < bot_init.len() {
            b_next[a] = bot_init[i + 1];
        }
        b_tail = bot_init[i];
    }

    let mut res = ElimResult {
        m: m as u64,
        strips: ns as u64,
        ..Default::default()
    };
    let mut total_w = m + n;
    let mut prev_dir = 0u8; // 0=none, 1=bw, 2=tw
    let mut prev_x = NIL;
    let mut prev_y = NIL;

    while total_w > m {
        let xu = t_tail;
        let yu = b_tail;
        let xi = xu as usize;
        let yi = yu as usize;
        let wx = width[xi];
        let wy = width[yi];
        res.steps += 1;

        // Track Euclidean divmod batching: consecutive same-pair same-direction steps
        if xu == yu {
            res.sc += 1;
            res.dm_steps += 1;
            prev_dir = 0;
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
                res.puts += 1;
                res.put_bytes += nlen as u64;
            }
            if wx < wy {
                res.bw += 1;
                if prev_dir == 1 && prev_x == xu && prev_y == yu {
                    res.dm_unit_saved += 1;
                    if nlen > 0 {
                        res.dm_puts_saved += 1;
                        res.dm_bytes_saved += nlen as u64;
                    }
                } else {
                    res.dm_steps += 1;
                    let q = ((wy - 1) / wx) as u64;
                    if q >= 2 {
                        res.dm_q_ge2 += 1;
                        if q > res.dm_max_q {
                            res.dm_max_q = q;
                        }
                    }
                }
                prev_dir = 1;
                prev_x = xu;
                prev_y = yu;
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
                if nlen > 0 {
                    woff[xi] = noff;
                    wlen[xi] = nlen as u32;
                }
                total_w -= wx as usize;
            } else if wy < wx {
                res.tw += 1;
                if prev_dir == 2 && prev_x == xu && prev_y == yu {
                    res.dm_unit_saved += 1;
                    if nlen > 0 {
                        res.dm_puts_saved += 1;
                        res.dm_bytes_saved += nlen as u64;
                    }
                } else {
                    res.dm_steps += 1;
                    let q = ((wx - 1) / wy) as u64;
                    if q >= 2 {
                        res.dm_q_ge2 += 1;
                        if q > res.dm_max_q {
                            res.dm_max_q = q;
                        }
                    }
                }
                prev_dir = 2;
                prev_x = xu;
                prev_y = yu;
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
                if nlen > 0 {
                    woff[yi] = noff;
                    wlen[yi] = nlen as u32;
                }
                total_w -= wy as usize;
            } else {
                res.eq += 1;
                res.dm_steps += 1;
                prev_dir = 0;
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
                if nlen > 0 {
                    woff[xi] = noff;
                    wlen[xi] = nlen as u32;
                }
                total_w -= wx as usize;
            }
        }
    }

    // Surviving word stats on top chain
    let mut distinct_nonlit: HashSet<&[u8]> = HashSet::new();
    let mut distinct_long: HashSet<&[u8]> = HashSet::new();
    let mut top_nodes = Vec::new();
    let mut cur = t_tail;
    while cur != NIL {
        top_nodes.push(cur as usize);
        cur = t_prev[cur as usize];
    }
    top_nodes.reverse();

    let mut top_word_len_by_pos: Vec<u32> = Vec::new();
    for &id in &top_nodes {
        let wl = wlen[id] as usize;
        let ww = width[id] as usize;
        if wl > 0 {
            res.surv_word_bytes += wl as u64;
            res.total_surv_words += 1;
            let o = woff[id] as usize;
            let slice = &tape[o..o + wl];
            if wl > 1 {
                distinct_nonlit.insert(slice);
            }
            if !has_rle1_quartet(slice) {
                res.clean_surv_words += 1;
            }
            let full_w = (wl + 1) as u64;
            if full_w > res.max_word_len {
                res.max_word_len = full_w;
            }
        } else if res.max_word_len < 1 {
            res.max_word_len = 1;
        }
        if compute_tour_stats {
            for _ in 0..ww {
                top_word_len_by_pos.push(wl as u32);
            }
        }
    }
    res.distinct_nonlit_words = distinct_nonlit.len() as u64;
    res.distinct_nonlit_bytes = distinct_nonlit.iter().map(|s| s.len() as u64).sum();

    if compute_tour_stats && top_word_len_by_pos.len() == m && thin_dom.len() == m && thin_img.len() == m {
        // Compute bot -> top map to find each thin row's forward emitted word length
        let mut bot_nodes = Vec::new();
        let mut cb = b_tail;
        while cb != NIL {
            bot_nodes.push(cb as usize);
            cb = b_prev[cb as usize];
        }
        bot_nodes.reverse();
        let mut top_start = vec![0usize; cap];
        let mut pos = 0usize;
        for &id in &top_nodes {
            top_start[id] = pos;
            pos += width[id] as usize;
        }
        let mut is_lit = vec![false; m];
        let mut row_wlen = vec![0u32; m];
        let mut bpos = 0usize;
        for &id in &bot_nodes {
            let ww = width[id] as usize;
            let wl = wlen[id] as usize;
            let ts = top_start[id];
            for off in 0..ww {
                let b_idx = bpos + off;
                let t_idx = ts + off;
                let w_actual = top_word_len_by_pos[t_idx];
                row_wlen[b_idx] = w_actual;
                let _ = wl;
                if w_actual == 0 {
                    res.lit_rows += 1;
                    is_lit[b_idx] = true;
                } else if w_actual <= 15 {
                    res.inl_rows += 1;
                } else {
                    res.long_rows += 1;
                    res.long_bytes_spelled += (w_actual + 1) as u64;
                }
            }
            bpos += ww;
        }
        // Check distinct LONG words on surviving top nodes
        for &id in &top_nodes {
            let wl = wlen[id] as usize;
            if wl > 15 {
                let o = woff[id] as usize;
                distinct_long.insert(&tape[o..o + wl]);
            }
        }
        res.long_distinct_words = distinct_long.len() as u64;
        res.long_unique_bytes = distinct_long.iter().map(|s| s.len() as u64).sum();

        // Build row -> thin_dom index map for exact lit->lit transitions and greedy 2-step indep set
        let mut dom_id = vec![NIL; n];
        for (j, &r) in thin_dom.iter().enumerate() {
            dom_id[r as usize] = j as u32;
        }
        // Follow forward edge j -> next_j using psi from thin_img[flip_eval(j)]
        let mut flip_map = vec![0u32; m];
        let mut bp = 0usize;
        for &id in &bot_nodes {
            let ww = width[id] as usize;
            let ts = top_start[id];
            for off in 0..ww {
                flip_map[bp + off] = (ts + off) as u32;
            }
            bp += ww;
        }
        let mut blocked = vec![false; m];
        for j in 0..m {
            let k = flip_map[j] as usize;
            let nxt_row = psi[thin_img[k] as usize] as usize;
            let nj = dom_id[nxt_row];
            if nj != NIL {
                let nj_u = nj as usize;
                if is_lit[j] && is_lit[nj_u] {
                    res.lit_to_lit += 1;
                    if !blocked[j] && !blocked[nj_u] {
                        res.two_step_indep += 1;
                        blocked[j] = true;
                        blocked[nj_u] = true;
                    }
                }
            }
        }
    }

    res
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bz2_path = Path::new(&args[1]);
    let cost_tsv = Path::new(&args[2]);
    let out_tsv = Path::new(&args[3]);
    let out_json = Path::new(&args[4]);

    let is_open = load_open_block_ids(cost_tsv);
    let data = std::fs::read(bz2_path).expect("read wikidata.bz2");
    let src = SliceSource(&data);
    let k = Kernels::detect();
    let mut sc = Scanner::new(src);
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];

    let mut blk_idx = 0usize;
    let mut open_seen = 0u64;
    let mut non_open_seen = 0u64;
    let mut non_open_n = 0u64;
    let mut non_open_multi_cyc = 0u64;

    // Aggregates
    let mut open_n = 0u64;
    let mut open_m = 0u64;
    let mut open_steps = 0u64;
    let mut open_sc = 0u64;
    let mut open_bw = 0u64;
    let mut open_tw = 0u64;
    let mut open_eq = 0u64;
    let mut open_strips = 0u64;
    let mut open_puts = 0u64;
    let mut open_put_bytes = 0u64;
    let mut open_surv_word_bytes = 0u64;
    let mut open_distinct_nonlit_words = 0u64;
    let mut open_distinct_nonlit_bytes = 0u64;
    let mut open_mtf_runs = 0u64;
    let mut open_max_runs = 0u64;
    let mut open_w127_splits = 0u64;
    let mut open_out_bytes = 0u64;
    let mut open_rle1_runs = 0u64;
    let mut open_multi_cyc = 0u64;

    // W1 reversed order
    let mut w1_rev_steps = 0u64;
    let mut w1_rev_puts = 0u64;
    let mut w1_rev_put_bytes = 0u64;
    let mut w1_rev_surv_bytes = 0u64;
    // W2 divmod
    let mut w2_dm_steps = 0u64;
    let mut w2_dm_q_ge2 = 0u64;
    let mut w2_dm_unit_saved = 0u64;
    let mut w2_dm_puts_saved = 0u64;
    let mut w2_dm_bytes_saved = 0u64;
    let mut w2_dm_max_q = 0u64;
    // W3 MTF s=2
    let mut w3_mtf_lits = 0u64;
    let mut w3_s2_count = 0u64;
    let mut w3_s2_pairs = 0u64;
    let mut w3_s2_moves_cancelled = 0u64;
    let mut w3_le2_run_lits = 0u64;
    let mut w3_le2_max_seg = 0u64;
    let mut w3_near16_pairs = 0u64;
    // W5 LZ32k + lit streaks
    let mut w5_lit_rows = 0u64;
    let mut w5_inl_rows = 0u64;
    let mut w5_long_rows = 0u64;
    let mut w5_long_bytes_spelled = 0u64;
    let mut w5_lit_to_lit = 0u64;
    let mut w5_lz_lits = 0u64;
    let mut w5_lz_copies = 0u64;
    let mut w5_lz_copy_bytes = 0u64;
    // W6 cycle cover
    let mut w6_two_step = 0u64;
    let mut w6_sum_ceil_n_over_maxw = 0u64;
    let mut w6_max_word_len = 0u64;
    // W7 distinct LONG reuse
    let mut w7_long_distinct_words = 0u64;
    let mut w7_long_unique_bytes = 0u64;
    // W8 clean words & tiles
    let mut w8_clean_surv_words = 0u64;
    let mut w8_total_surv_words = 0u64;
    let mut w8_clean_tiles = 0u64;
    let mut w8_total_tiles = 0u64;
    // W9 forced suffix
    let mut w9_forced_suffix_rows = 0u64;

    let mut tsv_lines = Vec::new();
    tsv_lines.push("block\tn\tm\tsteps\tw1_rev_steps\tw2_dm_unit_saved\tw3_s2_pairs\tw5_lz_copy_bytes\tw9_forced_suffix\tclean_tiles\ttotal_tiles".to_string());

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = blk_idx < is_open.len() && is_open[blk_idx];

        // W3 MTF symbol statistics (Open blocks)
        let mut blk_s2_pairs = 0u64;
        if is_o {
            let mut cur_s2 = 0u64;
            let mut cur_le2 = 0u64;
            let mut i = 0usize;
            while i < b.syms.len() {
                let s = b.syms[i];
                if s == b.eob {
                    break;
                }
                if s <= 1 {
                    cur_s2 = 0;
                    cur_le2 += 1;
                } else {
                    w3_mtf_lits += 1;
                    if s == 2 {
                        w3_s2_count += 1;
                        cur_s2 += 1;
                        cur_le2 += 1;
                        if cur_s2 == 2 {
                            blk_s2_pairs += 1;
                            w3_s2_pairs += 1;
                            w3_s2_moves_cancelled += 2;
                            cur_s2 = 0;
                        }
                    } else {
                        cur_s2 = 0;
                        if cur_le2 > w3_le2_max_seg {
                            w3_le2_max_seg = cur_le2;
                        }
                        if cur_le2 >= 2 {
                            w3_le2_run_lits += cur_le2;
                        }
                        cur_le2 = 0;
                    }
                    if i + 1 < b.syms.len() {
                        let s2 = b.syms[i + 1];
                        if s >= 2 && s <= 16 && s2 >= 2 && s2 <= 16 && s2 != b.eob {
                            w3_near16_pairs += 1;
                        }
                    }
                }
                i += 1;
            }
            if cur_le2 > w3_le2_max_seg {
                w3_le2_max_seg = cur_le2;
            }
            if cur_le2 >= 2 {
                w3_le2_run_lits += cur_le2;
            }
        }

        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        let orig = b.orig_ptr as usize;
        let (lf, psi) = build_lf_psi(&ll, &counts);
        let orb_len = count_orbit(&psi, orig);

        if !is_o {
            non_open_seen += 1;
            non_open_n += n as u64;
            if orb_len < n {
                non_open_multi_cyc += 1;
            }
            blk_idx += 1;
            syms = b.syms;
            continue;
        }

        open_seen += 1;
        open_n += n as u64;
        if orb_len < n {
            open_multi_cyc += 1;
        }

        // Maximal runs & w127 splits
        let mut runs: Vec<(u8, usize, usize)> = Vec::new();
        let mut i = 0usize;
        while i < n {
            let c = ll[i];
            let mut j = i + 1;
            while j < n && ll[j] == c {
                j += 1;
            }
            let w = j - i;
            open_w127_splits += ((w - 1) / 127) as u64;
            runs.push((c, i, w));
            i = j;
        }
        open_max_runs += runs.len() as u64;
        open_mtf_runs += runs.len() as u64;

        // W9: trailing suffix of L belonging to the last remaining unseen byte class
        let mut rem_classes = counts.iter().filter(|&&c| c > 0).count();
        let mut seen_cnt = [0u32; 256];
        let mut forced_suf = 0u64;
        for (idx, &sym) in ll.iter().enumerate() {
            seen_cnt[sym as usize] += 1;
            if seen_cnt[sym as usize] == counts[sym as usize] {
                rem_classes -= 1;
                if rem_classes == 1 {
                    forced_suf = (n - 1 - idx) as u64;
                    break;
                }
            }
        }
        w9_forced_suffix_rows += forced_suf;

        let strips = build_strips(&lf, &runs, orig);
        let er = run_open_elim(&ll, &psi, &strips, false, true);
        let rev = run_open_elim(&ll, &psi, &strips, true, false);

        open_m += er.m;
        open_steps += er.steps;
        open_sc += er.sc;
        open_bw += er.bw;
        open_tw += er.tw;
        open_eq += er.eq;
        open_strips += er.strips;
        open_puts += er.puts;
        open_put_bytes += er.put_bytes;
        open_surv_word_bytes += er.surv_word_bytes;
        open_distinct_nonlit_words += er.distinct_nonlit_words;
        open_distinct_nonlit_bytes += er.distinct_nonlit_bytes;

        w1_rev_steps += rev.steps;
        w1_rev_puts += rev.puts;
        w1_rev_put_bytes += rev.put_bytes;
        w1_rev_surv_bytes += rev.surv_word_bytes;

        w2_dm_steps += er.dm_steps;
        w2_dm_q_ge2 += er.dm_q_ge2;
        w2_dm_unit_saved += er.dm_unit_saved;
        w2_dm_puts_saved += er.dm_puts_saved;
        w2_dm_bytes_saved += er.dm_bytes_saved;
        if er.dm_max_q > w2_dm_max_q {
            w2_dm_max_q = er.dm_max_q;
        }

        w5_lit_rows += er.lit_rows;
        w5_inl_rows += er.inl_rows;
        w5_long_rows += er.long_rows;
        w5_long_bytes_spelled += er.long_bytes_spelled;
        w5_lit_to_lit += er.lit_to_lit;

        w6_two_step += er.two_step_indep;
        if er.max_word_len > w6_max_word_len {
            w6_max_word_len = er.max_word_len;
        }
        if er.max_word_len > 0 {
            w6_sum_ceil_n_over_maxw += (n as u64).div_ceil(er.max_word_len);
        }

        w7_long_distinct_words += er.long_distinct_words;
        w7_long_unique_bytes += er.long_unique_bytes;

        w8_clean_surv_words += er.clean_surv_words;
        w8_total_surv_words += er.total_surv_words;

        // Decode exact pre-RLE1 bytes for W5 LZ32k and W8 RLE1 clean tiles
        let mut pre = Vec::with_capacity(n);
        let mut cur = orig;
        for _ in 0..n {
            cur = psi[cur] as usize;
            pre.push(ll[cur]);
        }
        let (ob, rr, ntiles, ctiles) = unrle_stats(&pre);
        open_out_bytes += ob;
        open_rle1_runs += rr;
        w8_total_tiles += ntiles;
        w8_clean_tiles += ctiles;

        let (lz_l, lz_c, lz_cb) = lz32k_stats(&pre);
        w5_lz_lits += lz_l;
        w5_lz_copies += lz_c;
        w5_lz_copy_bytes += lz_cb;

        tsv_lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            blk_idx, n, er.m, er.steps, rev.steps, er.dm_unit_saved,
            blk_s2_pairs, lz_cb, forced_suf, ctiles, ntiles
        ));

        blk_idx += 1;
        syms = b.syms;
    }

    open_mtf_runs += open_w127_splits;

    assert_eq!(open_seen, 233);
    assert_eq!(non_open_seen, 198);

    std::fs::write(out_tsv, tsv_lines.join("\n") + "\n").expect("write tsv");

    let json = format!(
        r#"{{
  "blocks_open": {open_seen},
  "blocks_non_open": {non_open_seen},
  "non_open_n": {non_open_n},
  "non_open_multi_cyc": {non_open_multi_cyc},
  "baseline": {{
    "open_n": {open_n},
    "m": {open_m},
    "steps": {open_steps},
    "self_close": {open_sc},
    "bot_wins": {open_bw},
    "top_wins": {open_tw},
    "equal": {open_eq},
    "strips": {open_strips},
    "max_runs": {open_max_runs},
    "w127_splits": {open_w127_splits},
    "mtf_runs": {open_mtf_runs},
    "tape_puts": {open_puts},
    "tape_put_bytes": {open_put_bytes},
    "surv_word_bytes": {open_surv_word_bytes},
    "dead_tape_bytes": {},
    "out_bytes": {open_out_bytes},
    "rle1_runs": {open_rle1_runs},
    "open_multi_cyc": {open_multi_cyc}
  }},
  "w1_reversed_elim": {{
    "rev_steps": {w1_rev_steps},
    "rev_puts": {w1_rev_puts},
    "rev_put_bytes": {w1_rev_put_bytes},
    "rev_surv_word_bytes": {w1_rev_surv_bytes}
  }},
  "w2_divmod": {{
    "dm_steps": {w2_dm_steps},
    "dm_q_ge2_steps": {w2_dm_q_ge2},
    "dm_unit_steps_saved": {w2_dm_unit_saved},
    "dm_puts_saved": {w2_dm_puts_saved},
    "dm_put_bytes_saved": {w2_dm_bytes_saved},
    "dm_max_q": {w2_dm_max_q}
  }},
  "w3_mtf_s2": {{
    "mtf_lits": {w3_mtf_lits},
    "s2_count": {w3_s2_count},
    "s2_disjoint_pairs": {w3_s2_pairs},
    "s2_moves_cancelled": {w3_s2_moves_cancelled},
    "le2_run_lits": {w3_le2_run_lits},
    "le2_max_seg": {w3_le2_max_seg},
    "near16_pairs": {w3_near16_pairs}
  }},
  "w5_tour_and_lz32k": {{
    "lit_rows": {w5_lit_rows},
    "inl_rows": {w5_inl_rows},
    "long_rows": {w5_long_rows},
    "long_bytes_spelled": {w5_long_bytes_spelled},
    "lit_to_lit_transitions": {w5_lit_to_lit},
    "lz32k_literals": {w5_lz_lits},
    "lz32k_copies": {w5_lz_copies},
    "lz32k_copy_bytes": {w5_lz_copy_bytes}
  }},
  "w6_cycle_cover": {{
    "two_step_indep_lit": {w6_two_step},
    "sum_ceil_n_over_maxw": {w6_sum_ceil_n_over_maxw},
    "max_word_len_seen": {w6_max_word_len}
  }},
  "w7_word_reuse": {{
    "distinct_nonlit_words": {open_distinct_nonlit_words},
    "distinct_nonlit_bytes": {open_distinct_nonlit_bytes},
    "long_distinct_words": {w7_long_distinct_words},
    "long_unique_bytes": {w7_long_unique_bytes}
  }},
  "w8_clean_rle1": {{
    "clean_surv_words": {w8_clean_surv_words},
    "total_surv_words": {w8_total_surv_words},
    "clean_tiles_8k": {w8_clean_tiles},
    "total_tiles_8k": {w8_total_tiles}
  }},
  "w9_forced_suffix": {{
    "forced_suffix_rows": {w9_forced_suffix_rows}
  }}
}}
"#,
        open_put_bytes.saturating_sub(open_surv_word_bytes)
    );

    std::fs::write(out_json, &json).expect("write json");
    println!("{json}");
}
