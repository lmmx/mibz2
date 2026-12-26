// Variant of the checkpoint probe (research/spi-math-basis/rust_probe, ece9cba1) for the W2 reconcile.
// Original functions are kept verbatim; added: unchecked twins, pass-3-only merge, galloping LF step.
//! Isolated safe-Rust primitive probe for SPI reopen condition #1 (<= 4 B/run packed edge table,
//! sequential F-bucket merge <= 22 Ir/run) and lower-bound pricing of dictionary materialization.
//!
//! Deliberately distinct from W2's `spi-cell-kernel` (sorted/bucket-grouped K-ii/K-iii) and
//! `spi-forest-kernel` (12-16 B/run merge3 + dfs2). Uses zero external crates and zero unsafe.
//!
//! Modes:
//!   verify <data_dir> <ids...>      - check exactness on real TRAIN blocks (asserts id < 117)
//!   bench-merge <data_dir> <id> <reps> - ROI = compact_4b_merge (for Cachegrind)
//!   bench-spell <data_dir> <id> <reps> - ROI = oracle_dict_spell_4b (for Cachegrind)
//!   bench-all   <data_dir> <id> <reps> - ROI = compact_4b_merge + f_order_count_pass
//!   synthetic                       - check non-JSON, binary, absent-sep, malformed blocks

use std::env;
use std::fs;
use std::path::Path;

const SINGLE_FLAG: u32 = 0x8000_0000;
const TARGET_MASK: u32 = 0x7FFF_FFFF;

struct RunList {
    n: usize,
    r: usize,
    bytes: Vec<u8>,
    lens: Vec<u32>,
    starts: Vec<u32>,
}

fn build_runs(l: &[u8]) -> RunList {
    let n = l.len();
    let mut bytes = Vec::with_capacity(n / 4 + 1);
    let mut lens = Vec::with_capacity(n / 4 + 1);
    let mut starts = Vec::with_capacity(n / 4 + 1);
    if n > 0 {
        let mut cur = l[0];
        let mut st = 0u32;
        let mut len = 1u32;
        for (i, &b) in l.iter().enumerate().skip(1) {
            if b == cur {
                len += 1;
            } else {
                bytes.push(cur);
                lens.push(len);
                starts.push(st);
                cur = b;
                st = i as u32;
                len = 1;
            }
        }
        bytes.push(cur);
        lens.push(len);
        starts.push(st);
    }
    let r = bytes.len();
    RunList { n, r, bytes, lens, starts }
}

/// Scratch buffers reused across blocks (no allocation inside ROI).
struct MergeScratch {
    run_cnt: [u32; 256],
    sym_tot: [u32; 256],
    bucket_off: [u32; 257],
    f_orig: Vec<u32>,
    f_len: Vec<u32>,
    edge4: Vec<u32>,
    /// Minimal 1-byte-per-run copy + 4-byte-per-run offset for exact verification & dict spell
    lf_st: Vec<u32>,
}

impl MergeScratch {
    fn with_cap(r_cap: usize) -> Self {
        Self {
            run_cnt: [0u32; 256],
            sym_tot: [0u32; 256],
            bucket_off: [0u32; 257],
            f_orig: vec![0u32; r_cap],
            f_len: vec![0u32; r_cap],
            edge4: vec![0u32; r_cap],
            lf_st: vec![0u32; r_cap],
        }
    }
}

/// ROI #1: Ultra-lean 4-byte/run packed LF-edge builder.
/// Computes for every L-run j in [0, r):
///   edge4[j] = (is_single << 31) | first_target_run
/// where is_single == 1 iff the ENTIRE LF image of L-run j lies inside a single L-run,
/// and first_target_run is the L-run containing lf[start[j]].
///
/// Uses:
///   Pass 1: sequential histogram over (bytes, lens) -> run_cnt, sym_tot, prefix sums
///   Pass 2: scatter (orig_rid, len) into 256 contiguous F-bucket streams (+ lf_st)
///   Pass 3: single monotonic L-run cursor t sweeping F-buckets 0..255, writing edge4[orig]
#[inline(never)]
fn compact_4b_merge(runs: &RunList, sc: &mut MergeScratch) {
    let r = runs.r;
    sc.run_cnt = [0u32; 256];
    sc.sym_tot = [0u32; 256];

    // Pass 1: count runs and rows per byte
    for i in 0..r {
        let b = runs.bytes[i] as usize;
        sc.run_cnt[b] += 1;
        sc.sym_tot[b] += runs.lens[i];
    }

    // Prefix sums: run offsets & C[b]
    let mut rsum = 0u32;
    let mut bsum = 0u32;
    let mut cur_off = [0u32; 256];
    let mut cur_row = [0u32; 256];
    for b in 0..256 {
        sc.bucket_off[b] = rsum;
        cur_off[b] = rsum;
        cur_row[b] = bsum;
        rsum += sc.run_cnt[b];
        bsum += sc.sym_tot[b];
    }
    sc.bucket_off[256] = rsum;

    // Pass 2: group into F-bucket order (sequential writes across 256 active lines)
    for i in 0..r {
        let b = runs.bytes[i] as usize;
        let len = runs.lens[i];
        let pos = cur_off[b] as usize;
        cur_off[b] = pos as u32 + 1;
        sc.f_orig[pos] = i as u32;
        sc.f_len[pos] = len;
        sc.lf_st[i] = cur_row[b];
        cur_row[b] += len;
    }

    // Pass 3: single monotonic L-run cursor against F-order intervals
    let mut f_pos = 0u32;
    let mut t = 0usize;
    let mut t_end = if r > 0 { runs.lens[0] } else { 0 };
    for k in 0..r {
        let len = sc.f_len[k];
        let orig = sc.f_orig[k] as usize;
        let end = f_pos + len;
        // Advance t until t_end > f_pos
        while t_end <= f_pos {
            t += 1;
            t_end += runs.lens[t];
        }
        let first_t = t as u32;
        let single = if end <= t_end { SINGLE_FLAG } else { 0 };
        sc.edge4[orig] = single | first_t;
        f_pos = end;
    }
}

/// Pure sequential Pass 1+2 cost only (isolating scatter vs random edge4 writeback).
#[inline(never)]
fn f_order_count_pass(runs: &RunList, sc: &mut MergeScratch) -> u32 {
    let r = runs.r;
    sc.run_cnt = [0u32; 256];
    sc.sym_tot = [0u32; 256];
    for i in 0..r {
        let b = runs.bytes[i] as usize;
        sc.run_cnt[b] += 1;
        sc.sym_tot[b] += runs.lens[i];
    }
    let mut rsum = 0u32;
    let mut cur_off = [0u32; 256];
    for b in 0..256 {
        cur_off[b] = rsum;
        rsum += sc.run_cnt[b];
    }
    for i in 0..r {
        let b = runs.bytes[i] as usize;
        let pos = cur_off[b] as usize;
        cur_off[b] = pos as u32 + 1;
        sc.f_orig[pos] = i as u32;
        sc.f_len[pos] = runs.lens[i];
    }
    sc.f_orig[0]
}

/// Step one row backwards along LF using `edge4` + `starts` + `lens`.
/// On single-flag runs (93% of runs), skips directly to target run without searching!
/// On the remaining 7% non-single runs, uses `partition_point` (binary search) instead of a
/// linear scan so the dictionary-spelling lower bound is never inflated by wide runs.
#[inline(always)]
fn lf_step_with_edge4(row: u32, mut rid: usize, runs: &RunList, sc: &MergeScratch) -> (u32, usize) {
    let off = row - runs.starts[rid];
    let dst = sc.lf_st[rid] + off;
    let e = sc.edge4[rid];
    let mut t = (e & TARGET_MASK) as usize;
    if (e & SINGLE_FLAG) == 0 {
        // dst is strictly inside [starts[t], starts[r-1]+lens[r-1]); find last run with start <= dst
        let sub = &runs.starts[t..];
        let rel = sub.partition_point(|&s| s <= dst);
        t += rel - 1;
    }
    rid = t;
    (dst, rid)
}

/// Exact verification helper: reconstruct T backwards from p using edge4 (checking single-cycle
/// and verifying against captured T byte-for-byte!).
fn reconstruct_with_edge4(runs: &RunList, sc: &MergeScratch, p: usize, sep: u8) -> Result<(Vec<u8>, usize, usize, usize), &'static str> {
    let n = runs.n;
    if n == 0 || p >= n {
        return Err("invalid n or p");
    }
    // Find run containing p via binary search on starts
    let p_u32 = p as u32;
    let mut cur_rid = runs.starts.partition_point(|&s| s <= p_u32) - 1;
    let mut cur_row = p_u32;

    // Count X_L size = #{y | L[y] == sep} + (0 if L[p] == sep else 1)
    let mut v_count = 0usize;
    for i in 0..runs.r {
        if runs.bytes[i] == sep {
            v_count += runs.lens[i] as usize;
        }
    }
    if runs.bytes[cur_rid] != sep {
        v_count += 1;
    }

    let mut out = vec![0u8; n];
    let mut visited_x = 0usize;
    let mut cover = 0usize;
    for idx in (0..n).rev() {
        let sym = runs.bytes[cur_rid];
        out[idx] = sym;
        if sym == sep || cur_row == p_u32 {
            visited_x += 1;
        }
        let (nxt_row, nxt_rid) = lf_step_with_edge4(cur_row, cur_rid, runs, sc);
        cur_row = nxt_row;
        cur_rid = nxt_rid;
        cover += 1;
        if cur_row == p_u32 {
            break;
        }
    }
    if visited_x != v_count || cover != n {
        return Err("non-single-cycle");
    }
    Ok((out, v_count, visited_x, cover))
}

/// ROI #2: Measure the lower-bound cost of spelling the DISTINCT dictionary words (`Lambda` bytes)
/// using the compact `edge4` table even with an ORACLE handing us every word's starting `(row, rid, len)`
/// for FREE!
#[inline(never)]
fn oracle_dict_spell_4b(
    starts_row: &[u32],
    starts_rid: &[u32],
    word_lens: &[u32],
    runs: &RunList,
    sc: &MergeScratch,
    out: &mut [u8],
) -> usize {
    let mut wpos = 0usize;
    for d in 0..word_lens.len() {
        let mut row = starts_row[d];
        let mut rid = starts_rid[d] as usize;
        let len = word_lens[d] as usize;
        for _ in 0..len {
            let sym = runs.bytes[rid];
            out[wpos] = sym;
            wpos += 1;
            let (nr, nrid) = lf_step_with_edge4(row, rid, runs, sc);
            row = nr;
            rid = nrid;
        }
    }
    wpos
}

/// Build the oracle list of distinct backward-LF dictionary words for a TRAIN block (analysis only,
/// never charged as decoder work — used solely to lower-bound dictionary materialization).
fn build_oracle_words(runs: &RunList, sc: &MergeScratch, p: usize, sep: u8) -> (Vec<u32>, Vec<u32>, Vec<u32>, usize) {
    let n = runs.n;
    let p_u32 = p as u32;
    let mut cur_rid = runs.starts.partition_point(|&s| s <= p_u32) - 1;
    let mut cur_row = p_u32;

    use std::collections::HashSet;
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    let mut s_row = Vec::new();
    let mut s_rid = Vec::new();
    let mut w_len = Vec::new();
    let mut tot_lam = 0usize;

    let mut cur_word = Vec::with_capacity(64);
    let mut start_r = cur_row;
    let mut start_id = cur_rid as u32;
    for _ in 0..n {
        let sym = runs.bytes[cur_rid];
        cur_word.push(sym);
        let (nxt_row, nxt_rid) = lf_step_with_edge4(cur_row, cur_rid, runs, sc);
        if sym == sep || cur_row == p_u32 {
            // Check boundary after start of word
            if cur_word.len() > 0 && seen.insert(cur_word.clone()) {
                s_row.push(start_r);
                s_rid.push(start_id);
                w_len.push(cur_word.len() as u32);
                tot_lam += cur_word.len();
            }
            cur_word.clear();
            start_r = nxt_row;
            start_id = nxt_rid as u32;
        }
        cur_row = nxt_row;
        cur_rid = nxt_rid;
    }
    if !cur_word.is_empty() && seen.insert(cur_word.clone()) {
        s_row.push(start_r);
        s_rid.push(start_id);
        w_len.push(cur_word.len() as u32);
        tot_lam += cur_word.len();
    }
    (s_row, s_rid, w_len, tot_lam)
}

fn load_manifest(data_dir: &Path) -> Vec<(usize, usize, usize)> {
    let txt = fs::read_to_string(data_dir.join("manifest.tsv")).expect("manifest.tsv");
    let mut lines = txt.lines();
    let head: Vec<&str> = lines.next().expect("header").split('\t').collect();
    let ord_i = head.iter().position(|&h| h == "ord").unwrap();
    let n_i = head.iter().position(|&h| h == "n").unwrap();
    let p_i = head.iter().position(|&h| h == "primary").unwrap();
    lines
        .map(|l| {
            let cols: Vec<&str> = l.split('\t').collect();
            (
                cols[ord_i].parse().unwrap(),
                cols[n_i].parse().unwrap(),
                cols[p_i].parse().unwrap(),
            )
        })
        .collect()
}

fn load_block(data_dir: &Path, bid: usize) -> (Vec<u8>, Vec<u8>) {
    let l = fs::read(data_dir.join(format!("b{:04}.L", bid))).expect("read .L");
    let t = fs::read(data_dir.join(format!("b{:04}.T", bid))).expect("read .T");
    (l, t)
}

fn run_synthetic() {
    let build_bwt = |t: &[u8]| -> (Vec<u8>, usize) {
        let n = t.len();
        let mut rots: Vec<usize> = (0..n).collect();
        rots.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = t[(a + k) % n];
                let cb = t[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let l: Vec<u8> = rots.iter().map(|&i| t[(i + n - 1) % n]).collect();
        let p = rots.iter().position(|&i| i == 0).unwrap();
        (l, p)
    };

    // 1. Valid non-JSON binary
    let bin = b"\x00\xff,\x00,\x01\xfe\x02,\x80";
    let (l, p) = build_bwt(bin);
    let runs = build_runs(&l);
    let mut sc = MergeScratch::with_cap(runs.r);
    compact_4b_merge(&runs, &mut sc);
    let (out, v, cyc, cov) = reconstruct_with_edge4(&runs, &sc, p, b',').expect("bin ok");
    assert_eq!(out, bin);
    println!("synthetic binary_ok: n={} r={} V={} cyc={} cov={}", bin.len(), runs.r, v, cyc, cov);

    // 2. Absent separator
    let (out2, v2, cyc2, cov2) = reconstruct_with_edge4(&runs, &sc, p, 0x7B).expect("absent ok");
    assert_eq!(out2, bin);
    assert_eq!(v2, 1);
    println!("synthetic absent_sep_ok: n={} r={} V={} cyc={} cov={}", bin.len(), runs.r, v2, cyc2, cov2);

    // 3. Malformed hidden non-sep cycle
    let mal1 = [44u8, 97, 98, 97];
    let r1 = build_runs(&mal1);
    let mut sc1 = MergeScratch::with_cap(r1.r);
    compact_4b_merge(&r1, &mut sc1);
    assert!(reconstruct_with_edge4(&r1, &mut sc1, 0, 44).is_err());
    println!("synthetic malformed_hidden_nonsep: rejected=true");

    // 4. Malformed hidden sep cycle
    let mal2 = [44u8, 44, 97];
    let r2 = build_runs(&mal2);
    let mut sc2 = MergeScratch::with_cap(r2.r);
    compact_4b_merge(&r2, &mut sc2);
    assert!(reconstruct_with_edge4(&r2, &mut sc2, 0, 44).is_err());
    println!("synthetic malformed_hidden_sep: rejected=true");

    // 5. All-separator periodic
    let mal3 = [44u8, 44, 44];
    let r3 = build_runs(&mal3);
    let mut sc3 = MergeScratch::with_cap(r3.r);
    compact_4b_merge(&r3, &mut sc3);
    assert!(reconstruct_with_edge4(&r3, &mut sc3, 0, 44).is_err());
    println!("synthetic all_sep_periodic: rejected=true");
}


// ---------------------------------------------------------------- added (reconcile) ----------

/// Unchecked twin of compact_4b_merge (identical algorithm; bounds checks removed with get_unchecked).
/// Measures what the checkpoint estimated by file attribution ("33.02 Ir/r with bounds checks elided").
#[inline(never)]
fn compact_4b_merge_u(runs: &RunList, sc: &mut MergeScratch) {
    let r = runs.r;
    sc.run_cnt = [0u32; 256];
    sc.sym_tot = [0u32; 256];
    unsafe {
        for i in 0..r {
            let b = *runs.bytes.get_unchecked(i) as usize;
            *sc.run_cnt.get_unchecked_mut(b) += 1;
            *sc.sym_tot.get_unchecked_mut(b) += *runs.lens.get_unchecked(i);
        }
        let mut rsum = 0u32;
        let mut bsum = 0u32;
        let mut cur_off = [0u32; 256];
        let mut cur_row = [0u32; 256];
        for b in 0..256 {
            sc.bucket_off[b] = rsum;
            cur_off[b] = rsum;
            cur_row[b] = bsum;
            rsum += sc.run_cnt[b];
            bsum += sc.sym_tot[b];
        }
        sc.bucket_off[256] = rsum;
        for i in 0..r {
            let b = *runs.bytes.get_unchecked(i) as usize;
            let len = *runs.lens.get_unchecked(i);
            let pos = *cur_off.get_unchecked(b) as usize;
            *cur_off.get_unchecked_mut(b) = pos as u32 + 1;
            *sc.f_orig.get_unchecked_mut(pos) = i as u32;
            *sc.f_len.get_unchecked_mut(pos) = len;
            *sc.lf_st.get_unchecked_mut(i) = *cur_row.get_unchecked(b);
            *cur_row.get_unchecked_mut(b) += len;
        }
        let mut f_pos = 0u32;
        let mut t = 0usize;
        let mut t_end = if r > 0 { *runs.lens.get_unchecked(0) } else { 0 };
        for k in 0..r {
            let len = *sc.f_len.get_unchecked(k);
            let orig = *sc.f_orig.get_unchecked(k) as usize;
            let end = f_pos + len;
            while t_end <= f_pos {
                t += 1;
                t_end += *runs.lens.get_unchecked(t);
            }
            let single = if end <= t_end { SINGLE_FLAG } else { 0 };
            *sc.edge4.get_unchecked_mut(orig) = single | t as u32;
            f_pos = end;
        }
    }
}

/// Unchecked twin of f_order_count_pass.
#[inline(never)]
fn f_order_count_pass_u(runs: &RunList, sc: &mut MergeScratch) -> u32 {
    let r = runs.r;
    sc.run_cnt = [0u32; 256];
    sc.sym_tot = [0u32; 256];
    unsafe {
        for i in 0..r {
            let b = *runs.bytes.get_unchecked(i) as usize;
            *sc.run_cnt.get_unchecked_mut(b) += 1;
            *sc.sym_tot.get_unchecked_mut(b) += *runs.lens.get_unchecked(i);
        }
        let mut rsum = 0u32;
        let mut cur_off = [0u32; 256];
        for b in 0..256 {
            cur_off[b] = rsum;
            rsum += sc.run_cnt[b];
        }
        for i in 0..r {
            let b = *runs.bytes.get_unchecked(i) as usize;
            let pos = *cur_off.get_unchecked(b) as usize;
            *cur_off.get_unchecked_mut(b) = pos as u32 + 1;
            *sc.f_orig.get_unchecked_mut(pos) = i as u32;
            *sc.f_len.get_unchecked_mut(pos) = *runs.lens.get_unchecked(i);
        }
    }
    sc.f_orig[0]
}

/// Pass 3 alone (the merge proper), checked. Input: f_len/f_orig already grouped by F-bucket
/// (in W2's accounting the per-byte run lists are front-emitted, 3.10 [0, 7.10] ms x1, so the
/// "merge <= 22 Ir a run" clause of reopen condition (1) refers to this pass).
#[inline(never)]
fn merge_pass3(runs: &RunList, sc: &mut MergeScratch) {
    let r = runs.r;
    let mut f_pos = 0u32;
    let mut t = 0usize;
    let mut t_end = if r > 0 { runs.lens[0] } else { 0 };
    for k in 0..r {
        let len = sc.f_len[k];
        let orig = sc.f_orig[k] as usize;
        let end = f_pos + len;
        while t_end <= f_pos {
            t += 1;
            t_end += runs.lens[t];
        }
        let single = if end <= t_end { SINGLE_FLAG } else { 0 };
        sc.edge4[orig] = single | t as u32;
        f_pos = end;
    }
}

/// Pass 3 alone, unchecked.
#[inline(never)]
fn merge_pass3_u(runs: &RunList, sc: &mut MergeScratch) {
    let r = runs.r;
    unsafe {
        let mut f_pos = 0u32;
        let mut t = 0usize;
        let mut t_end = if r > 0 { *runs.lens.get_unchecked(0) } else { 0 };
        for k in 0..r {
            let len = *sc.f_len.get_unchecked(k);
            let orig = *sc.f_orig.get_unchecked(k) as usize;
            let end = f_pos + len;
            while t_end <= f_pos {
                t += 1;
                t_end += *runs.lens.get_unchecked(t);
            }
            let single = if end <= t_end { SINGLE_FLAG } else { 0 };
            *sc.edge4.get_unchecked_mut(orig) = single | t as u32;
            f_pos = end;
        }
    }
}

/// LF step with a galloping (exponential) search forward from the first target run instead of a
/// binary search over the whole suffix starts[t..r). Same result; search length O(log k) where k is
/// the number of runs skipped inside the image (usually 0-2).
#[inline(always)]
fn lf_step_gallop(row: u32, rid: usize, runs: &RunList, sc: &MergeScratch) -> (u32, usize) {
    let off = row - runs.starts[rid];
    let dst = sc.lf_st[rid] + off;
    let e = sc.edge4[rid];
    let mut t = (e & TARGET_MASK) as usize;
    if (e & SINGLE_FLAG) == 0 {
        let r = runs.r;
        // invariant: starts[t] <= dst
        let mut step = 1usize;
        let mut lo = t;
        while lo + step < r && runs.starts[lo + step] <= dst {
            lo += step;
            step <<= 1;
        }
        let hi = if lo + step < r { lo + step } else { r };
        let rel = runs.starts[lo..hi].partition_point(|&s| s <= dst);
        t = lo + rel - 1;
    }
    (dst, t)
}

/// Same oracle spelling as oracle_dict_spell_4b, with the galloping step.
#[inline(never)]
fn oracle_dict_spell_gallop(
    starts_row: &[u32],
    starts_rid: &[u32],
    word_lens: &[u32],
    runs: &RunList,
    sc: &MergeScratch,
    out: &mut [u8],
) -> usize {
    let mut wpos = 0usize;
    for d in 0..word_lens.len() {
        let mut row = starts_row[d];
        let mut rid = starts_rid[d] as usize;
        let len = word_lens[d] as usize;
        for _ in 0..len {
            let sym = runs.bytes[rid];
            out[wpos] = sym;
            wpos += 1;
            let (nr, nrid) = lf_step_gallop(row, rid, runs, sc);
            row = nr;
            rid = nrid;
        }
    }
    wpos
}

/// Step statistics of the oracle spelling (outside any ROI): share of spelled bytes whose step
/// leaves a non-single run, and probes of the full-suffix binary search vs the gallop.
fn spell_step_stats(sr: &[u32], sid: &[u32], wl: &[u32], runs: &RunList, sc: &MergeScratch) -> (usize, usize, f64, f64, usize) {
    let mut steps = 0usize;
    let mut nonsingle = 0usize;
    let mut bs_probes = 0f64;
    let mut gal_probes = 0f64;
    let mut max_skip = 0usize;
    for d in 0..wl.len() {
        let mut row = sr[d];
        let mut rid = sid[d] as usize;
        for _ in 0..wl[d] {
            steps += 1;
            let e = sc.edge4[rid];
            let t0 = (e & TARGET_MASK) as usize;
            let (nr, nrid) = lf_step_with_edge4(row, rid, runs, sc);
            if (e & SINGLE_FLAG) == 0 {
                nonsingle += 1;
                bs_probes += ((runs.r - t0) as f64).log2().ceil().max(1.0);
                let k = nrid - t0;
                max_skip = max_skip.max(k);
                gal_probes += 2.0 * ((k + 1) as f64).log2().ceil() + 1.0;
            }
            row = nr;
            rid = nrid;
        }
    }
    (steps, nonsingle, bs_probes, gal_probes, max_skip)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args[1].as_str();
    let data_dir = Path::new(&args[2]);
    let bid: usize = args[3].parse().unwrap();
    let reps: usize = args[4].parse().unwrap();
    assert!(bid < 117, "HELD block forbidden");
    let man = load_manifest(data_dir);
    let (_, _n, p) = man.iter().copied().find(|m| m.0 == bid).unwrap();
    let (l, _t) = load_block(data_dir, bid);
    let runs = build_runs(&l);
    let mut sc = MergeScratch::with_cap(runs.r);
    let mut sink = 0u64;
    match mode {
        "check" => {
            // equality of every added variant with the checkpoint's original functions
            compact_4b_merge(&runs, &mut sc);
            let e_ref = sc.edge4.clone();
            let lf_ref = sc.lf_st.clone();
            let mut sc2 = MergeScratch::with_cap(runs.r);
            compact_4b_merge_u(&runs, &mut sc2);
            assert_eq!(e_ref, sc2.edge4); assert_eq!(lf_ref, sc2.lf_st);
            let mut sc3 = MergeScratch::with_cap(runs.r);
            f_order_count_pass(&runs, &mut sc3);
            let mut sc4 = MergeScratch::with_cap(runs.r);
            f_order_count_pass_u(&runs, &mut sc4);
            assert_eq!(sc3.f_orig, sc4.f_orig); assert_eq!(sc3.f_len, sc4.f_len);
            sc2.edge4.iter_mut().for_each(|x| *x = 0);
            merge_pass3(&runs, &mut sc2);
            assert_eq!(e_ref, sc2.edge4);
            sc2.edge4.iter_mut().for_each(|x| *x = 0);
            merge_pass3_u(&runs, &mut sc2);
            assert_eq!(e_ref, sc2.edge4);
            let (sr, sid, wl, tot_lam) = build_oracle_words(&runs, &sc, p, b',');
            let mut o1 = vec![0u8; tot_lam];
            let mut o2 = vec![0u8; tot_lam];
            oracle_dict_spell_4b(&sr, &sid, &wl, &runs, &sc, &mut o1);
            oracle_dict_spell_gallop(&sr, &sid, &wl, &runs, &sc, &mut o2);
            assert_eq!(o1, o2);
            let (steps, ns, bsp, gp, mk) = spell_step_stats(&sr, &sid, &wl, &runs, &sc);
            let single_runs = sc.edge4.iter().filter(|&&e| (e & SINGLE_FLAG) != 0).count();
            println!("check bid={bid} r={} D={} Lambda={} variants_equal=true run_single_share={:.4} spell_steps={steps} nonsingle_step_share={:.4} bsearch_probes_per_nonsingle={:.2} gallop_probes_per_nonsingle={:.2} max_skip={mk}",
                runs.r, wl.len(), tot_lam, single_runs as f64 / runs.r as f64, ns as f64 / steps as f64, bsp / ns as f64, gp / ns as f64);
        }
        "bench-merge-u" => {
            for _ in 0..reps { compact_4b_merge_u(&runs, &mut sc); sink = sink.wrapping_add(sc.edge4[0] as u64); }
            println!("bench-merge-u bid={bid} r={} reps={reps} sink={sink}", runs.r);
        }
        "bench-count-u" => {
            for _ in 0..reps { sink = sink.wrapping_add(f_order_count_pass_u(&runs, &mut sc) as u64); }
            println!("bench-count-u bid={bid} r={} reps={reps} sink={sink}", runs.r);
        }
        "bench-p3" => {
            compact_4b_merge(&runs, &mut sc);
            for _ in 0..reps { merge_pass3(&runs, &mut sc); sink = sink.wrapping_add(sc.edge4[0] as u64); }
            println!("bench-p3 bid={bid} r={} reps={reps} sink={sink}", runs.r);
        }
        "bench-p3-u" => {
            compact_4b_merge(&runs, &mut sc);
            for _ in 0..reps { merge_pass3_u(&runs, &mut sc); sink = sink.wrapping_add(sc.edge4[0] as u64); }
            println!("bench-p3-u bid={bid} r={} reps={reps} sink={sink}", runs.r);
        }
        "bench-spell-gallop" | "bench-spell-orig" => {
            compact_4b_merge(&runs, &mut sc);
            let (sr, sid, wl, tot_lam) = build_oracle_words(&runs, &sc, p, b',');
            let mut out = vec![0u8; tot_lam];
            let mut s2 = 0usize;
            for _ in 0..reps {
                if mode == "bench-spell-gallop" { s2 = s2.wrapping_add(oracle_dict_spell_gallop(&sr, &sid, &wl, &runs, &sc, &mut out)); }
                else { s2 = s2.wrapping_add(oracle_dict_spell_4b(&sr, &sid, &wl, &runs, &sc, &mut out)); }
            }
            println!("{mode} bid={bid} r={} D={} Lambda={} reps={reps} sink={s2}", runs.r, wl.len(), tot_lam);
        }
        _ => { eprintln!("unknown mode"); std::process::exit(2); }
    }
}
