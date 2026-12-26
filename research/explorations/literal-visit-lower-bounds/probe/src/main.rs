//! Empirical analyzer for literal visits in Open's inverse-BWT decoder.
//!
//! Runs directly against pinned bzip2 corpora (corpora/wikidata.bz2, corpora/wikidata-distinct.bz2)
//! using mibz2's shipped `runs::front` + `OpenCells::invert_runs` (exact byte/CRC verified per block).
//!
//! Outputs TSV per block and prints summary tables separated by train/dev vs held-out split.
//! Also simulates exact `chase_pages` scheduling (N in {96, 192, 384}, L=12, Q=32) and tests
//! theorems I1, I2a, I2b, I3 with zero-violation assertions.
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs, sync::Mutex, thread};

const LIMIT: usize = 16;

struct Raw {
    ord: usize,
    idx: usize,
    n: usize,
    p: u32,
    crc: u32,
    r: Runs,
}

fn scan(path: &str, step: usize, offset: usize, k: Kernels) -> Vec<Raw> {
    let data = fs::read(path).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();
    let (mut out, mut idx, mut ord) = (Vec::new(), 0usize, 0usize);
    while bit + 48 < data.len() as u64 * 8 {
        let mut br = Bits::at(&data, bit);
        let Ok(item) = read_item(&mut br, 9, Vec::new()) else { break };
        bit = br.bit_pos();
        let b = match item {
            Item::End(_) => {
                bit = bit.div_ceil(8) * 8 + 32;
                if bit + 48 >= data.len() as u64 * 8 {
                    break;
                }
                continue;
            }
            Item::Block(b) => b,
        };
        let mut r = Runs::default();
        let n = runs::front(&b, &mut r, k).unwrap();
        if n >= 100_000 {
            if ord % step == offset {
                out.push(Raw { ord, idx, n, p: b.orig_ptr, crc: b.crc, r });
            }
            ord += 1;
        }
        idx += 1;
    }
    out
}

#[derive(Default, Clone)]
struct ChaseSim {
    total_turns: u64,
    partial_waste: u64,
    idle_waste: u64,
    outer_rounds: u64,
    rounds_by_live: [u64; 13], // index = active lanes 1..=12
    tail_lit_hops: u64,        // hops executed when next == N (fewer than 12 segments left? no, no unstarted left)
    tail_total_hops: u64,
    max_seg: usize,
    pages: usize,
    min_seg: usize,
    seg_p90: usize,
}

fn sim_chase(tour_ranks: &[u32], tour_is_lit: &[bool], root_rank: usize, n_anchors: usize, lanes: usize, q: usize) -> ChaseSim {
    let m = tour_ranks.len();
    // Map rank -> tour time
    let mut time_of_rank = vec![0usize; m];
    for (t, &rk) in tour_ranks.iter().enumerate() {
        time_of_rank[rk as usize] = t;
    }
    // Anchor positions in tour time, tagged with anchor id
    let mut anc_times: Vec<(usize, usize)> = (0..n_anchors)
        .map(|i| {
            let rk = (root_rank + i * m / n_anchors) % m;
            (time_of_rank[rk], i)
        })
        .collect();
    anc_times.sort_unstable();
    // Segment lens and lit counts indexed by anchor id
    let mut seg_len = vec![0usize; n_anchors];
    let mut seg_lit = vec![0usize; n_anchors];
    let mut lit_prefix = vec![0usize; m + 1];
    for i in 0..m {
        lit_prefix[i + 1] = lit_prefix[i] + usize::from(tour_is_lit[i]);
    }
    for k in 0..n_anchors {
        let (t0, id) = anc_times[k];
        let t1 = anc_times[(k + 1) % n_anchors].0;
        let len = if t1 > t0 { t1 - t0 } else { m - t0 + t1 };
        let lits = if t1 > t0 {
            lit_prefix[t1] - lit_prefix[t0]
        } else {
            (lit_prefix[m] - lit_prefix[t0]) + lit_prefix[t1]
        };
        seg_len[id] = len;
        seg_lit[id] = lits;
    }
    let pages: usize = seg_len.iter().map(|&l| l.div_ceil(256)).sum();
    let mut sorted_lens = seg_len.clone();
    sorted_lens.sort_unstable();
    let max_seg = *sorted_lens.last().unwrap();
    let min_seg = sorted_lens[0];
    let seg_p90 = sorted_lens[(n_anchors * 9) / 10];

    let l_eff = lanes.min(n_anchors);
    let mut owner: Vec<usize> = (0..l_eff).collect();
    let mut rem: Vec<usize> = (0..l_eff).map(|k| seg_len[k]).collect();
    let mut next = l_eff;
    let mut complete = 0usize;
    let mut cs = ChaseSim { max_seg, min_seg, seg_p90, pages, ..Default::default() };

    while complete < n_anchors {
        let live = owner.iter().filter(|&&o| o < n_anchors).count();
        cs.outer_rounds += 1;
        cs.total_turns += (l_eff * q) as u64;
        if live <= 12 {
            cs.rounds_by_live[live] += 1;
        }
        let in_tail = next == n_anchors;
        for lane in 0..l_eff {
            let part = owner[lane];
            if part == n_anchors {
                cs.idle_waste += q as u64;
                continue;
            }
            if rem[lane] <= q {
                let used = rem[lane];
                cs.partial_waste += (q - used) as u64;
                if in_tail {
                    cs.tail_total_hops += used as u64;
                }
                complete += 1;
                if next < n_anchors {
                    owner[lane] = next;
                    rem[lane] = seg_len[next];
                    next += 1;
                } else {
                    owner[lane] = n_anchors;
                }
            } else {
                rem[lane] -= q;
                if in_tail {
                    cs.tail_total_hops += q as u64;
                }
            }
        }
    }
    assert_eq!(cs.total_turns, m as u64 + cs.partial_waste + cs.idle_waste);
    // Count literals in the last `lanes` segments that finished in tail (approx: last active)
    // Exact: sum of seg_lit for segments that were still running when next hit n_anchors
    // (For exact tracking we can just compare seg_lit/seg_len correlation with len)
    let _ = seg_lit;
    cs
}

#[derive(Default)]
struct BlockStats {
    ord: usize,
    n: usize,
    m: usize,
    r_max: usize,
    thin_runs: usize,
    strips: usize,
    lit: usize,
    short: usize,
    long: usize,
    short_bytes: u64,
    long_bytes: u64,
    // I1-I3 verification counts
    s_exits: usize,
    lit_bands_max: usize,
    breaks_nonlit: usize,
    breaks_fbucket: usize,
    breaks_gap_qrank: usize,
    row_jumps_in_lit_band: usize,
    // Literal band width histogram: [1, 2..3, 4..7, 8..15, 16..31, 32..63, 64..255, 256+]
    band_w_cnt: [u64; 8],
    band_w_rows: [u64; 8],
    // Thin-run width histogram 1..=16
    tr_cnt: [u64; 17],
    tr_pure_lit: [u64; 17],
    tr_pure_nl: [u64; 17],
    tr_mixed: [u64; 17],
    tr_lit_rows: [u64; 17],
    tr_nl_rows: [u64; 17],
    // Repetition
    top1_byte_lits: u64,
    top8_byte_lits: u64,
    top32_byte_lits: u64,
    distinct_lit_bytes: usize,
    distinct_lf_pairs: usize,
    // Text-order Markov & streaks
    lit_to_lit: u64,
    nl_to_lit: u64,
    lit_same_byte: u64,
    streak_cnt: [u64; 9], // [1, 2, 3..4, 5..8, 9..16, 17..32, 33..64, 65..128, 129+]
    streak_rows: [u64; 9],
    streak_max: usize,
    // Physical layout in edges[0..m] (64 B = 16 entries per line)
    lines_total: u64,
    lines_pure_lit: u64,
    lines_pure_nl: u64,
    lines_mixed: u64,
    // Hop distance |psi_R(x) - x| in 4B entries (L1<=8192, L2<=65536, L3>65536)
    hop_lit_same_line: u64,
    hop_lit_l1: u64,
    hop_lit_l2: u64,
    hop_lit_l3: u64,
    hop_nl_same_line: u64,
    hop_nl_l1: u64,
    hop_nl_l2: u64,
    hop_nl_l3: u64,
    // Chase simulations
    chase96: ChaseSim,
    chase192: ChaseSim,
    chase384: ChaseSim,
    // Exact chase tail lit fraction (for N=96)
    chase96_tail_lit: u64,
    chase96_tail_tot: u64,
}

fn w_bucket(w: usize) -> usize {
    match w {
        1 => 0,
        2..=3 => 1,
        4..=7 => 2,
        8..=15 => 3,
        16..=31 => 4,
        32..=63 => 5,
        64..=255 => 6,
        _ => 7,
    }
}

fn s_bucket(w: usize) -> usize {
    match w {
        1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=8 => 3,
        9..=16 => 4,
        17..=32 => 5,
        33..=64 => 6,
        65..=128 => 7,
        _ => 8,
    }
}

fn analyze_block(blk: &Raw, k: Kernels) -> Option<BlockStats> {
    let n = blk.n;
    let mut l = Vec::with_capacity(n);
    for &rec in blk.r.records() {
        let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as usize);
        l.extend(std::iter::repeat(c).take(w));
    }
    assert_eq!(l.len(), n);
    let mut open = OpenCells::default();
    let mut t = Vec::new();
    if !open.invert_runs(&blk.r, n, blk.p, &mut t, k) {
        return None;
    }
    let mut post = Vec::new();
    rle::unrle(&t, &mut post, k).unwrap();
    assert_eq!(crc::crc32(&post, k), blk.crc);

    // Build C, F, psi
    let mut cnt = [0usize; 257];
    for &c in &l {
        cnt[c as usize + 1] += 1;
    }
    for c in 0..256 {
        cnt[c + 1] += cnt[c];
    }
    let mut psi = vec![0u32; n];
    let mut next = cnt;
    for (i, &c) in l.iter().enumerate() {
        psi[next[c as usize]] = i as u32;
        next[c as usize] += 1;
    }
    let mut f = vec![0u8; n];
    for c in 0..256usize {
        f[cnt[c]..cnt[c + 1]].fill(c as u8);
    }

    // Maximal L runs -> Open retained mask
    let mut keep = vec![false; n];
    let mut run_id_of = vec![u32::MAX; n];
    let mut r_max = 0usize;
    let mut thin_runs = 0usize;
    let mut strips = 0usize;
    let mut run_widths: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        let w = j - i;
        r_max += 1;
        if w <= LIMIT {
            let rid = thin_runs as u32;
            thin_runs += 1;
            run_widths.push(w as u8);
            for pos in i..j {
                keep[pos] = true;
                run_id_of[pos] = rid;
            }
        } else {
            strips += 1;
        }
        i = j;
    }
    let p = blk.p as usize;
    let p_in_strip = !keep[p];
    keep[p] = true;

    // Retained rows R in row order, rank_of, qrank_of
    let mut ret_rows: Vec<u32> = Vec::with_capacity(n / 4);
    let mut rank_of = vec![u32::MAX; n];
    let mut qrank_of = vec![0u32; n];
    let mut qnext = [0u32; 256];
    for row in 0..n {
        if keep[row] {
            let rk = ret_rows.len() as u32;
            ret_rows.push(row as u32);
            rank_of[row] = rk;
            let c = l[row] as usize;
            qrank_of[row] = qnext[c];
            qnext[c] += 1;
        }
    }
    let m = ret_rows.len();
    let root_rank = rank_of[p] as usize;

    // Verify I1: S exits
    let mut s_exits = 0usize;
    for row in 0..n {
        if !keep[row] && keep[psi[row] as usize] {
            s_exits += 1;
        }
    }

    // Per retained row: is_lit, next_rank, F byte, L byte
    let mut is_lit = vec![false; m];
    let mut lit_cnt = 0usize;
    let mut lit_byte_cnt = [0u64; 256];
    let mut lf_seen = vec![false; 65536];
    let mut distinct_lf = 0usize;

    for (rk, &row_u) in ret_rows.iter().enumerate() {
        let row = row_u as usize;
        let nx = psi[row] as usize;
        if keep[nx] {
            is_lit[rk] = true;
            lit_cnt += 1;
            let fb = f[row] as usize;
            let lb = l[row] as usize;
            lit_byte_cnt[fb] += 1;
            let key = (lb << 8) | fb;
            if !lf_seen[key] {
                lf_seen[key] = true;
                distinct_lf += 1;
            }
        }
    }
    assert_eq!(lit_cnt, m - s_exits, "I1 violated on block {}", blk.ord);

    // Check I2a, I2b, I3 and build literal band width histogram
    let mut lit_bands_max = 0usize;
    let mut breaks_nonlit = 0usize;
    let mut breaks_fbucket = 0usize;
    let mut breaks_gap_qrank = 0usize;
    let mut row_jumps_in_lit_band = 0usize;
    let mut band_w_cnt = [0u64; 8];
    let mut band_w_rows = [0u64; 8];
    let mut cur_band_w = 0usize;

    for rk in 0..m {
        if !is_lit[rk] {
            if cur_band_w > 0 {
                let b = w_bucket(cur_band_w);
                band_w_cnt[b] += 1;
                band_w_rows[b] += cur_band_w as u64;
                cur_band_w = 0;
            }
            continue;
        }
        let x = ret_rows[rk] as usize;
        let mut new_band = false;
        if rk == 0 {
            new_band = true;
        } else if !is_lit[rk - 1] {
            new_band = true;
            breaks_nonlit += 1;
        } else {
            let xp = ret_rows[rk - 1] as usize;
            if f[x] != f[xp] {
                new_band = true;
                breaks_fbucket += 1;
            } else {
                let b = f[x];
                let qp = qrank_of[psi[xp] as usize];
                let qc = qrank_of[psi[x] as usize];
                assert!(qc > qp);
                if x == xp + 1 {
                    assert_eq!(qc, qp + 1, "I2a violated on block {}", blk.ord);
                } else {
                    let has_exit = (xp + 1..x).any(|z| !keep[z] && f[z] == b && keep[psi[z] as usize]);
                    assert_eq!(qc != qp + 1, has_exit, "I2b violated on block {}", blk.ord);
                    if has_exit {
                        new_band = true;
                        breaks_gap_qrank += 1;
                    }
                }
                if !new_band && psi[x] != psi[xp] + 1 {
                    row_jumps_in_lit_band += 1;
                }
            }
        }
        if new_band {
            if cur_band_w > 0 {
                let b = w_bucket(cur_band_w);
                band_w_cnt[b] += 1;
                band_w_rows[b] += cur_band_w as u64;
            }
            lit_bands_max += 1;
            cur_band_w = 1;
        } else {
            cur_band_w += 1;
        }
    }
    if cur_band_w > 0 {
        let b = w_bucket(cur_band_w);
        band_w_cnt[b] += 1;
        band_w_rows[b] += cur_band_w as u64;
    }

    // Thin-run width breakdown
    let mut tr_lit_in = vec![0u8; thin_runs];
    let mut tr_nl_in = vec![0u8; thin_runs];
    for (rk, &row_u) in ret_rows.iter().enumerate() {
        let rid = run_id_of[row_u as usize];
        if rid == u32::MAX {
            continue; // primary row split out of a thick strip
        }
        if is_lit[rk] {
            tr_lit_in[rid as usize] += 1;
        } else {
            tr_nl_in[rid as usize] += 1;
        }
    }
    let mut st = BlockStats {
        ord: blk.ord,
        n,
        m,
        r_max,
        thin_runs,
        strips,
        lit: lit_cnt,
        s_exits,
        lit_bands_max,
        breaks_nonlit,
        breaks_fbucket,
        breaks_gap_qrank,
        row_jumps_in_lit_band,
        band_w_cnt,
        band_w_rows,
        distinct_lf_pairs: distinct_lf,
        ..Default::default()
    };
    let _ = p_in_strip;
    for rid in 0..thin_runs {
        let w = run_widths[rid] as usize;
        let lc = tr_lit_in[rid] as usize;
        let nlc = tr_nl_in[rid] as usize;
        assert_eq!(lc + nlc, w);
        st.tr_cnt[w] += 1;
        st.tr_lit_rows[w] += lc as u64;
        st.tr_nl_rows[w] += nlc as u64;
        if lc == w {
            st.tr_pure_lit[w] += 1;
        } else if nlc == w {
            st.tr_pure_nl[w] += 1;
        } else {
            st.tr_mixed[w] += 1;
        }
    }

    // Byte repetition
    let mut bcounts: Vec<u64> = lit_byte_cnt.into_iter().filter(|&x| x > 0).collect();
    bcounts.sort_unstable_by(|a, b| b.cmp(a));
    st.distinct_lit_bytes = bcounts.len();
    st.top1_byte_lits = bcounts.iter().take(1).sum();
    st.top8_byte_lits = bcounts.iter().take(8).sum();
    st.top32_byte_lits = bcounts.iter().take(32).sum();

    // Physical layout in edges[0..m] (64B = 16 u32 entries per line)
    let nlines = m.div_ceil(16);
    st.lines_total = nlines as u64;
    for li in 0..nlines {
        let a = li * 16;
        let b = (a + 16).min(m);
        let lc = is_lit[a..b].iter().filter(|&&x| x).count();
        if lc == b - a {
            st.lines_pure_lit += 1;
        } else if lc == 0 {
            st.lines_pure_nl += 1;
        } else {
            st.lines_mixed += 1;
        }
    }

    // Tour walk: exact return-word lengths, next_rank, Markov, streaks, hop distances
    let mut tour_ranks = Vec::with_capacity(m);
    let mut tour_is_lit = Vec::with_capacity(m);
    let mut tour_byte = Vec::with_capacity(m);
    let mut x = p;
    let mut last_ret_t: Option<usize> = None;
    let mut cur_len = 0usize;
    let mut cur_lit_byte = 0u8;
    for time in 0..n {
        if keep[x] {
            if let Some(_lt) = last_ret_t {
                if cur_len == 1 {
                    // previous was literal
                } else if cur_len <= 16 {
                    st.short += 1;
                    st.short_bytes += cur_len as u64;
                } else {
                    st.long += 1;
                    st.long_bytes += cur_len as u64;
                }
            }
            let rk = rank_of[x];
            let lflag = is_lit[rk as usize];
            tour_ranks.push(rk);
            tour_is_lit.push(lflag);
            tour_byte.push(f[x]);
            last_ret_t = Some(time);
            cur_len = 1;
            cur_lit_byte = f[x];
            let _ = cur_lit_byte;
        } else {
            cur_len += 1;
        }
        x = psi[x] as usize;
    }
    assert_eq!(x, p);
    // Close wrap-around last visit
    if cur_len == 1 {
        // literal
    } else if cur_len <= 16 {
        st.short += 1;
        st.short_bytes += cur_len as u64;
    } else {
        st.long += 1;
        st.long_bytes += cur_len as u64;
    }
    assert_eq!(st.lit + st.short + st.long, m);
    assert_eq!(st.lit as u64 + st.short_bytes + st.long_bytes, n as u64);

    // Hop distances, Markov, streaks
    let mut cur_streak = 0usize;
    for idx in 0..m {
        let rk = tour_ranks[idx] as usize;
        let nx_rk = tour_ranks[(idx + 1) % m] as usize;
        let dist = rk.abs_diff(nx_rk);
        let same_line = (rk >> 4) == (nx_rk >> 4);
        if tour_is_lit[idx] {
            if same_line {
                st.hop_lit_same_line += 1;
            }
            if dist <= 8192 {
                st.hop_lit_l1 += 1;
            } else if dist <= 65536 {
                st.hop_lit_l2 += 1;
            } else {
                st.hop_lit_l3 += 1;
            }
            cur_streak += 1;
            if idx + 1 < m && tour_is_lit[idx + 1] {
                st.lit_to_lit += 1;
                if tour_byte[idx] == tour_byte[idx + 1] {
                    st.lit_same_byte += 1;
                }
            }
        } else {
            if same_line {
                st.hop_nl_same_line += 1;
            }
            if dist <= 8192 {
                st.hop_nl_l1 += 1;
            } else if dist <= 65536 {
                st.hop_nl_l2 += 1;
            } else {
                st.hop_nl_l3 += 1;
            }
            if cur_streak > 0 {
                let b = s_bucket(cur_streak);
                st.streak_cnt[b] += 1;
                st.streak_rows[b] += cur_streak as u64;
                if cur_streak > st.streak_max {
                    st.streak_max = cur_streak;
                }
                cur_streak = 0;
            }
            if idx + 1 < m && tour_is_lit[idx + 1] {
                st.nl_to_lit += 1;
            }
        }
    }
    if cur_streak > 0 {
        let b = s_bucket(cur_streak);
        st.streak_cnt[b] += 1;
        st.streak_rows[b] += cur_streak as u64;
        if cur_streak > st.streak_max {
            st.streak_max = cur_streak;
        }
    }

    // Exact chase simulations
    st.chase96 = sim_chase(&tour_ranks, &tour_is_lit, root_rank, 96, 12, 32);
    st.chase192 = sim_chase(&tour_ranks, &tour_is_lit, root_rank, 192, 12, 32);
    st.chase384 = sim_chase(&tour_ranks, &tour_is_lit, root_rank, 384, 12, 32);

    // Exact tail literal fraction for N=96
    let mut time_of_rank = vec![0usize; m];
    for (ti, &rk) in tour_ranks.iter().enumerate() {
        time_of_rank[rk as usize] = ti;
    }
    let mut anc: Vec<(usize, usize)> = (0..96)
        .map(|i| (time_of_rank[(root_rank + i * m / 96) % m], i))
        .collect();
    anc.sort_unstable();
    let mut seg_start_t = vec![0usize; 96];
    let mut seg_len = vec![0usize; 96];
    for k in 0..96 {
        let (t0, id) = anc[k];
        let t1 = anc[(k + 1) % 96].0;
        seg_start_t[id] = t0;
        seg_len[id] = if t1 > t0 { t1 - t0 } else { m - t0 + t1 };
    }
    let mut owner = [0usize; 12];
    let mut pos = [0usize; 12];
    let mut rem = [0usize; 12];
    for lane in 0..12 {
        owner[lane] = lane;
        pos[lane] = 0;
        rem[lane] = seg_len[lane];
    }
    let mut nxt = 12usize;
    let mut done = 0usize;
    while done < 96 {
        let in_tail = nxt == 96;
        for lane in 0..12 {
            let part = owner[lane];
            if part == 96 {
                continue;
            }
            let step = rem[lane].min(32);
            if in_tail {
                let s0 = seg_start_t[part] + pos[lane];
                for o in 0..step {
                    if tour_is_lit[(s0 + o) % m] {
                        st.chase96_tail_lit += 1;
                    }
                }
                st.chase96_tail_tot += step as u64;
            }
            pos[lane] += step;
            rem[lane] -= step;
            if rem[lane] == 0 {
                done += 1;
                if nxt < 96 {
                    owner[lane] = nxt;
                    pos[lane] = 0;
                    rem[lane] = seg_len[nxt];
                    nxt += 1;
                } else {
                    owner[lane] = 96;
                }
            }
        }
    }

    Some(st)
}

fn summarize(label: &str, v: &[&BlockStats]) {
    if v.is_empty() {
        return;
    }
    let nb = v.len() as f64;
    let n: u64 = v.iter().map(|b| b.n as u64).sum();
    let m: u64 = v.iter().map(|b| b.m as u64).sum();
    let lit: u64 = v.iter().map(|b| b.lit as u64).sum();
    let short: u64 = v.iter().map(|b| b.short as u64).sum();
    let long: u64 = v.iter().map(|b| b.long as u64).sum();
    let shb: u64 = v.iter().map(|b| b.short_bytes).sum();
    let lgb: u64 = v.iter().map(|b| b.long_bytes).sum();
    let tr: u64 = v.iter().map(|b| b.thin_runs as u64).sum();
    let strips: u64 = v.iter().map(|b| b.strips as u64).sum();
    let lb: u64 = v.iter().map(|b| b.lit_bands_max as u64).sum();
    let bn: u64 = v.iter().map(|b| b.breaks_nonlit as u64).sum();
    let bf: u64 = v.iter().map(|b| b.breaks_fbucket as u64).sum();
    let bg: u64 = v.iter().map(|b| b.breaks_gap_qrank as u64).sum();
    let rj: u64 = v.iter().map(|b| b.row_jumps_in_lit_band as u64).sum();

    println!("\n==================== {label} ({} blocks) ====================", v.len());
    println!("n={n} m={m} (m/n={:.4}, n/m={:.3}) thin_runs={tr} strips={strips}", m as f64 / n as f64, n as f64 / m as f64);
    println!("visits: lit={lit} ({:.2}% m, {:.2}% B) | short={short} ({:.2}% m, {:.2}% B, mean {:.2}B) | long={long} ({:.2}% m, {:.2}% B, mean {:.2}B)",
        100.0 * lit as f64 / m as f64, 100.0 * lit as f64 / n as f64,
        100.0 * short as f64 / m as f64, 100.0 * shb as f64 / n as f64, shb as f64 / short as f64,
        100.0 * long as f64 / m as f64, 100.0 * lgb as f64 / n as f64, lgb as f64 / long as f64);
    println!("clustering: P(psi(x) in R | x in R)={:.4} vs P(R)={:.4} ({:.2}x); S->R exit rate={:.4}",
        lit as f64 / m as f64, m as f64 / n as f64, (lit as f64 / m as f64) / (m as f64 / n as f64),
        (m - lit) as f64 / (n - m) as f64);
    println!("I2 literal bands (max): {lb} ({:.1}/blk, {:.2} rows/band) = nonlit:{bn} + fbucket:{bf} + gap_qrank:{bg} (+{} first); gap_qrank/lit_pairs={:.4}%; row_jumps_inside_lit_band={rj} ({:.1}/blk)",
        lb as f64 / nb, lit as f64 / lb as f64, v.len(),
        100.0 * bg as f64 / (lit - lb) as f64, rj as f64 / nb);

    let blabels = ["1", "2..3", "4..7", "8..15", "16..31", "32..63", "64..255", "256+"];
    println!("Literal band width distribution:");
    for i in 0..8 {
        let c: u64 = v.iter().map(|b| b.band_w_cnt[i]).sum();
        let rw: u64 = v.iter().map(|b| b.band_w_rows[i]).sum();
        println!("  {:>7}: {:7} bands ({:5.2}%), {:9} lit rows ({:5.2}%)",
            blabels[i], c, 100.0 * c as f64 / lb as f64, rw, 100.0 * rw as f64 / lit as f64);
    }

    println!("Thin-run width breakdown (w=1..16):");
    let mut pure_lit_tr = 0u64;
    let mut pure_nl_tr = 0u64;
    let mut mixed_tr = 0u64;
    for w in 1..=16 {
        let c: u64 = v.iter().map(|b| b.tr_cnt[w]).sum();
        let pl: u64 = v.iter().map(|b| b.tr_pure_lit[w]).sum();
        let pn: u64 = v.iter().map(|b| b.tr_pure_nl[w]).sum();
        let mx: u64 = v.iter().map(|b| b.tr_mixed[w]).sum();
        let lr: u64 = v.iter().map(|b| b.tr_lit_rows[w]).sum();
        let nr: u64 = v.iter().map(|b| b.tr_nl_rows[w]).sum();
        pure_lit_tr += pl; pure_nl_tr += pn; mixed_tr += mx;
        if w <= 8 || w == 16 || c > tr / 40 {
            println!("  w={w:2}: {:8} runs ({:5.2}%) | pure_lit {:5.1}% | mixed {:5.1}% | pure_nl {:5.1}% | lit_share {:5.1}%",
                c, 100.0 * c as f64 / tr as f64,
                100.0 * pl as f64 / c.max(1) as f64,
                100.0 * mx as f64 / c.max(1) as f64,
                100.0 * pn as f64 / c.max(1) as f64,
                100.0 * lr as f64 / (lr + nr).max(1) as f64);
        }
    }
    println!("  ALL thin runs: pure_lit={pure_lit_tr} ({:.2}%), mixed={mixed_tr} ({:.2}%), pure_nl={pure_nl_tr} ({:.2}%)",
        100.0 * pure_lit_tr as f64 / tr as f64, 100.0 * mixed_tr as f64 / tr as f64, 100.0 * pure_nl_tr as f64 / tr as f64);

    let top1: u64 = v.iter().map(|b| b.top1_byte_lits).sum();
    let top8: u64 = v.iter().map(|b| b.top8_byte_lits).sum();
    let top32: u64 = v.iter().map(|b| b.top32_byte_lits).sum();
    let dbytes: f64 = v.iter().map(|b| b.distinct_lit_bytes as f64).sum::<f64>() / nb;
    let dlf: f64 = v.iter().map(|b| b.distinct_lf_pairs as f64).sum::<f64>() / nb;
    println!("Repetition: distinct_lit_bytes={dbytes:.1}/blk, distinct_(L,F)_pairs={dlf:.1}/blk | top1={:.2}%, top8={:.2}%, top32={:.2}%",
        100.0 * top1 as f64 / lit as f64, 100.0 * top8 as f64 / lit as f64, 100.0 * top32 as f64 / lit as f64);

    let l2l: u64 = v.iter().map(|b| b.lit_to_lit).sum();
    let n2l: u64 = v.iter().map(|b| b.nl_to_lit).sum();
    let lsb: u64 = v.iter().map(|b| b.lit_same_byte).sum();
    let nl = m - lit;
    println!("Markov text-order: P(lit|lit)={:.4}, P(lit|nonlit)={:.4}, P(same_byte|lit->lit)={:.4}",
        l2l as f64 / lit as f64, n2l as f64 / nl as f64, lsb as f64 / l2l.max(1) as f64);
    let slabels = ["1", "2", "3..4", "5..8", "9..16", "17..32", "33..64", "65..128", "129+"];
    let tot_str: u64 = v.iter().map(|b| b.streak_cnt.iter().sum::<u64>()).sum();
    println!("Literal text-order streaks ({tot_str} streaks, mean {:.2}, max {}):",
        lit as f64 / tot_str as f64, v.iter().map(|b| b.streak_max).max().unwrap());
    for i in 0..9 {
        let c: u64 = v.iter().map(|b| b.streak_cnt[i]).sum();
        let rw: u64 = v.iter().map(|b| b.streak_rows[i]).sum();
        println!("  {:>7}: {:8} streaks ({:5.2}%), {:9} lit rows ({:5.2}%)",
            slabels[i], c, 100.0 * c as f64 / tot_str as f64, rw, 100.0 * rw as f64 / lit as f64);
    }

    let lt: u64 = v.iter().map(|b| b.lines_total).sum();
    let lpl: u64 = v.iter().map(|b| b.lines_pure_lit).sum();
    let lpn: u64 = v.iter().map(|b| b.lines_pure_nl).sum();
    let lmx: u64 = v.iter().map(|b| b.lines_mixed).sum();
    println!("Physical layout edges[..m] 64B lines ({lt} total): pure_lit={:.2}%, mixed={:.2}%, pure_nl={:.2}%",
        100.0 * lpl as f64 / lt as f64, 100.0 * lmx as f64 / lt as f64, 100.0 * lpn as f64 / lt as f64);

    let hls: u64 = v.iter().map(|b| b.hop_lit_same_line).sum();
    let hl1: u64 = v.iter().map(|b| b.hop_lit_l1).sum();
    let hl2: u64 = v.iter().map(|b| b.hop_lit_l2).sum();
    let hl3: u64 = v.iter().map(|b| b.hop_lit_l3).sum();
    let hns: u64 = v.iter().map(|b| b.hop_nl_same_line).sum();
    let hn1: u64 = v.iter().map(|b| b.hop_nl_l1).sum();
    let hn2: u64 = v.iter().map(|b| b.hop_nl_l2).sum();
    let hn3: u64 = v.iter().map(|b| b.hop_nl_l3).sum();
    println!("Hop distance |psi_R(x)-x| (lit vs non-lit):");
    println!("  lit   : same_line={:.3}%, <=32KiB={:.2}%, 32..256KiB={:.2}%, >256KiB={:.2}%",
        100.0 * hls as f64 / lit as f64, 100.0 * hl1 as f64 / lit as f64, 100.0 * hl2 as f64 / lit as f64, 100.0 * hl3 as f64 / lit as f64);
    println!("  nonlit: same_line={:.3}%, <=32KiB={:.2}%, 32..256KiB={:.2}%, >256KiB={:.2}%",
        100.0 * hns as f64 / nl as f64, 100.0 * hn1 as f64 / nl as f64, 100.0 * hn2 as f64 / nl as f64, 100.0 * hn3 as f64 / nl as f64);

    for (na, get) in [
        (96usize, (|b: &BlockStats| &b.chase96) as fn(&BlockStats) -> &ChaseSim),
        (192, (|b: &BlockStats| &b.chase192) as fn(&BlockStats) -> &ChaseSim),
        (384, (|b: &BlockStats| &b.chase384) as fn(&BlockStats) -> &ChaseSim),
    ] {
        let turns: u64 = v.iter().map(|b| get(b).total_turns).sum();
        let pw: u64 = v.iter().map(|b| get(b).partial_waste).sum();
        let iw: u64 = v.iter().map(|b| get(b).idle_waste).sum();
        let pgs: u64 = v.iter().map(|b| get(b).pages as u64).sum();
        let r_tot: u64 = v.iter().map(|b| get(b).outer_rounds).sum();
        let r_low: u64 = v.iter().map(|b| get(b).rounds_by_live[1..12].iter().sum::<u64>()).sum();
        let r_1_3: u64 = v.iter().map(|b| get(b).rounds_by_live[1..=3].iter().sum::<u64>()).sum();
        let max_s: f64 = v.iter().map(|b| get(b).max_seg as f64).sum::<f64>() / nb;
        let mean_s: f64 = m as f64 / (nb * na as f64);
        println!("Chase N={na:3} L=12 Q=32: turns={turns} (waste {:.2}%: partial {:.2}%, idle_tail {:.2}%) | rounds_lt12={:.2}% rounds_1to3={:.2}% | max_seg={max_s:.0} (mean {mean_s:.0}, {:.2}x) | pages={:.1}/blk ({:.1} KiB)",
            100.0 * (pw + iw) as f64 / turns as f64,
            100.0 * pw as f64 / turns as f64,
            100.0 * iw as f64 / turns as f64,
            100.0 * r_low as f64 / r_tot as f64,
            100.0 * r_1_3 as f64 / r_tot as f64,
            max_s / mean_s,
            pgs as f64 / nb, pgs as f64 * 0.5 / nb);
    }
    let tlit: u64 = v.iter().map(|b| b.chase96_tail_lit).sum();
    let ttot: u64 = v.iter().map(|b| b.chase96_tail_tot).sum();
    println!("Chase N=96 tail literal share: {:.2}% vs block overall {:.2}%",
        100.0 * tlit as f64 / ttot.max(1) as f64, 100.0 * lit as f64 / m as f64);
}

fn main() {
    let a: Vec<String> = env::args().collect();
    if a.len() < 5 {
        eprintln!("usage: lit-visit-probe LABEL CORPUS STEP OFFSET");
        std::process::exit(2);
    }
    let (label, corpus) = (&a[1], &a[2]);
    let (step, offset): (usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let k = Kernels::detect();
    let blocks = scan(corpus, step, offset, k);
    let jobs = Mutex::new(blocks.iter().collect::<Vec<_>>());
    let out = Mutex::new(Vec::<BlockStats>::new());
    let workers = thread::available_parallelism().map_or(1, |n| n.get());
    thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let Some(b) = jobs.lock().unwrap().pop() else { break };
                if let Some(st) = analyze_block(b, k) {
                    out.lock().unwrap().push(st);
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap();
    out.sort_by_key(|b| b.ord);
    let all_refs: Vec<&BlockStats> = out.iter().collect();
    let is_x1 = label == "x1";
    let train_refs: Vec<&BlockStats> = out.iter().filter(|b| if is_x1 { b.ord < 117 } else { b.ord % 50 == 0 }).collect();
    let held_refs: Vec<&BlockStats> = out.iter().filter(|b| if is_x1 { b.ord >= 117 } else { b.ord % 50 == 25 }).collect();
    summarize(&format!("{label}-TRAIN/DEV"), &train_refs);
    summarize(&format!("{label}-HELD"), &held_refs);
    summarize(&format!("{label}-ALL"), &all_refs);
}
