//! Independent mathematical & empirical probe for separator-parse inverse BWT (SPI).
//!
//! Strictly `#![forbid(unsafe_code)]`. Does NOT duplicate W2's bucket-grouped (`K-ii`/`K-iii`)
//! or run-graph (`merge3`+`dfs2`) constructors. Instead tests:
//!   A. Monotone F-bucket succinct `Psi` target-gap entropy (does ANY compressed r-run target
//!      table fit in 32 KiB L1d?)
//!   B. Multi-step `Psi^k` (k = 1, 2, 3, 4) maximal interval count vs `r`, `edges`, `trie_nodes`
//!      (does squaring/contracting `Psi` reduce interval count below `1.838 r`?)
//!   C. Generic exactness suite: primal `X_c` vs dual `Y_c`, arbitrary bytes, absent/all separator,
//!      single-byte block, periodic multi-cycle, corrupt-L extra cycle, `p >= n` refusal,
//!      RLE1 `count = 44 = ','` (primal exact / dual fails!), RLE1 4-comma run (`G1*` necessary),
//!      comma-dense adversarial fan-out, and the `o(r)` adversary pair `(advWordA, advWordB)`.
//!   D. Exact `Psi_X` permutation-only sufficient statistics check (hidden-cycle check & rawlen).
//!   E. VM primitive cost micro-benchmarks (honestly labeled E2 VM, NOT i9 E3): sequential run
//!      scan, 1-lane dependent chase and 12-lane MLP gather across table sizes matching real x1
//!      and distinct Open blocks (32 KiB L1d control, 130 KiB, 236 KiB, 260 KiB, 360 KiB,
//!      520 KiB, 827 KiB), and sequential `Lambda`-byte copy.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::fs;
use std::hint::black_box;
use std::time::Instant;

/// Exact BWT forward transform producing `(L, p)` for a non-empty text `T`.
/// Uses suffix-doubling (`O(n log n)`) so 64–128 KiB real blocks finish in milliseconds.
fn bwt_encode(t: &[u8]) -> (Vec<u8>, usize) {
    let n = t.len();
    assert!(n > 0);
    let mut sa: Vec<usize> = (0..n).collect();
    let mut rank: Vec<usize> = t.iter().map(|&b| b as usize).collect();
    let mut tmp = vec![0usize; n];
    let mut step = 1usize;
    let mut k_max = 256usize;
    while step < n {
        // Radix sort on second key `(rank[(i + step) % n])` then first key `rank[i]`.
        let mut cnt = vec![0usize; k_max];
        for &i in &sa {
            cnt[rank[(i + step) % n]] += 1;
        }
        let mut sum = 0usize;
        for c in &mut cnt {
            let v = *c;
            *c = sum;
            sum += v;
        }
        let mut sa2 = vec![0usize; n];
        for &i in &sa {
            let r2 = rank[(i + step) % n];
            sa2[cnt[r2]] = i;
            cnt[r2] += 1;
        }
        cnt.fill(0);
        for &i in &sa2 {
            cnt[rank[i]] += 1;
        }
        sum = 0;
        for c in &mut cnt {
            let v = *c;
            *c = sum;
            sum += v;
        }
        for &i in &sa2 {
            let r1 = rank[i];
            sa[cnt[r1]] = i;
            cnt[r1] += 1;
        }
        tmp[sa[0]] = 0;
        let mut classes = 1usize;
        for w in 1..n {
            let prev = sa[w - 1];
            let cur = sa[w];
            let same = rank[prev] == rank[cur]
                && rank[(prev + step) % n] == rank[(cur + step) % n];
            if !same {
                classes += 1;
            }
            tmp[cur] = classes - 1;
        }
        std::mem::swap(&mut rank, &mut tmp);
        k_max = classes;
        if classes == n {
            break;
        }
        step <<= 1;
    }
    let mut l = vec![0u8; n];
    let mut p = 0usize;
    for (row, &pos) in sa.iter().enumerate() {
        l[row] = t[(pos + n - 1) % n];
        if pos == 0 {
            p = row;
        }
    }
    (l, p)
}

/// Exact `LF` and `Psi` tables from column `L` (works for ANY arbitrary `L`, even corrupt/multi-cycle).
fn build_lf_psi(l: &[u8]) -> (Vec<u8>, Vec<usize>, Vec<usize>) {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut sum = 0usize;
    for b in 0..256 {
        starts[b] = sum;
        sum += counts[b];
    }
    let mut f = vec![0u8; n];
    for b in 0..256 {
        f[starts[b]..starts[b] + counts[b]].fill(b as u8);
    }
    let mut cur = starts;
    let mut lf = vec![0usize; n];
    let mut psi = vec![0usize; n];
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] += 1;
        lf[i] = j;
        psi[j] = i;
    }
    (f, lf, psi)
}

/// Run-length decompose column `L` into maximal equal-byte runs `(start, len, byte)` and `run_of[row]`.
fn runs_of(l: &[u8]) -> (Vec<(usize, usize, u8)>, Vec<usize>) {
    let n = l.len();
    let mut runs = Vec::new();
    let mut run_of = vec![0usize; n];
    let mut i = 0;
    while i < n {
        let b = l[i];
        let mut j = i + 1;
        while j < n && l[j] == b {
            j += 1;
        }
        let rid = runs.len();
        runs.push((i, j - i, b));
        run_of[i..j].fill(rid);
        i = j;
    }
    (runs, run_of)
}

/// Exact `Psi_X` piecewise-linear description and stats for any indicator predicate `in_x`.
#[derive(Debug, Clone)]
struct SpiStats {
    v: usize,
    pieces_max: usize,
    words_distinct: usize,
    lambda_bytes: usize,
    trie_nodes: usize,
    strict_prefixes: usize,
    n_frag_suffix: usize,
    cells_bwd: usize,
    cells_fwd: usize,
    psi_sum_rawlen: usize,
    spi_single_cycle: bool,
    full_single_cycle: bool,
    exact_match: bool,
    g1_star_triggered: bool,
}

fn eval_spi(l: &[u8], p: usize, sep: u8, dual: bool) -> Result<SpiStats, &'static str> {
    let n = l.len();
    if n == 0 || p >= n {
        return Err("refuse: invalid p >= n or empty");
    }
    let (f, _lf, psi) = build_lf_psi(l);
    let (_runs, run_of) = runs_of(l);

    let in_x: Vec<bool> = if !dual {
        (0..n).map(|i| l[i] == sep || i == p).collect()
    } else {
        (0..n).map(|i| f[i] == sep || i == psi[p]).collect()
    };
    let start_row = if !dual { p } else { psi[p] };

    let mut x_rows = Vec::new();
    let mut x_rank = vec![usize::MAX; n];
    for i in 0..n {
        if in_x[i] {
            x_rank[i] = x_rows.len();
            x_rows.push(i);
        }
    }
    let v = x_rows.len();

    // Compute exact Psi_X(x), return time tau(x), and forward return word.
    let mut img = vec![0usize; v];
    let mut tau = vec![0usize; v];
    let mut word_id_of = vec![0usize; v];
    let mut dict: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut dict_bytes: Vec<Vec<u8>> = Vec::new();
    let mut psi_sum_rawlen = 0usize;

    // Track prefix-trie nodes (distinct prefixes seen) and suffix-fragments + cells.
    let mut prefix_set: HashMap<(usize, u8), usize> = HashMap::new();
    let mut next_prefix_id = 1usize; // 0 = empty root
    let mut suffix_set: HashMap<(usize, u8), usize> = HashMap::new();
    let mut next_suffix_id = 1usize;
    let mut fwd_cell_set = std::collections::HashSet::new();
    let mut bwd_cell_set = std::collections::HashSet::new();
    let mut strict_prefix_set = std::collections::HashSet::new();

    for (xr, &x) in x_rows.iter().enumerate() {
        let mut cur = x;
        let mut w = Vec::new();
        let mut pref = 0usize;
        let mut path_rows = Vec::new();
        for _ in 0..=n {
            fwd_cell_set.insert((run_of[cur], pref));
            strict_prefix_set.insert(pref);
            path_rows.push(cur);
            let b = f[cur];
            w.push(b);
            pref = *prefix_set.entry((pref, b)).or_insert_with(|| {
                let id = next_prefix_id;
                next_prefix_id += 1;
                id
            });
            cur = psi[cur];
            if in_x[cur] {
                break;
            }
        }
        // Reverse walk for suffix fragments
        let mut suff = 0usize;
        for &rrow in path_rows.iter().rev() {
            let b = f[rrow];
            suff = *suffix_set.entry((suff, b)).or_insert_with(|| {
                let id = next_suffix_id;
                next_suffix_id += 1;
                id
            });
            bwd_cell_set.insert((run_of[rrow], suff));
        }

        tau[xr] = w.len();
        psi_sum_rawlen += w.len();
        img[xr] = x_rank[cur];
        let wid = *dict.entry(w.clone()).or_insert_with(|| {
            let id = dict_bytes.len();
            dict_bytes.push(w);
            id
        });
        word_id_of[xr] = wid;
    }

    // Count maximal pieces: dom++ && img++ && word_id same.
    let mut pieces_max = 0usize;
    let mut i = 0;
    while i < v {
        pieces_max += 1;
        let mut j = i + 1;
        while j < v
            && img[j] == img[j - 1] + 1
            && word_id_of[j] == word_id_of[i]
        {
            j += 1;
        }
        i = j;
    }

    // Check G1* (3 consecutive one-byte separator words).
    let sep_wid = dict.get(&vec![sep]).copied();
    let mut g1_star_triggered = false;
    if let Some(sw) = sep_wid {
        for xr in 0..v {
            if word_id_of[xr] == sw {
                let y = img[xr];
                if word_id_of[y] == sw {
                    let z = img[y];
                    if word_id_of[z] == sw {
                        g1_star_triggered = true;
                        break;
                    }
                }
            }
        }
    }

    // Check SPI cycle length from start_row.
    let s0 = x_rank[start_row];
    let mut cur_x = s0;
    let mut spi_taken = 0usize;
    let mut spi_out = Vec::with_capacity(n);
    while spi_taken < v {
        if spi_out.len() < n {
            spi_out.extend_from_slice(&dict_bytes[word_id_of[cur_x]]);
        }
        cur_x = img[cur_x];
        spi_taken += 1;
        if cur_x == s0 {
            break;
        }
    }
    let spi_single_cycle = cur_x == s0 && spi_taken == v;
    while spi_out.len() < n {
        spi_out.extend_from_slice(&dict_bytes[word_id_of[cur_x]]);
        cur_x = img[cur_x];
    }
    spi_out.truncate(n);

    // Compare against raw psi walk from start_row.
    let mut raw_out = Vec::with_capacity(n);
    let mut rcur = start_row;
    for _ in 0..n {
        raw_out.push(f[rcur]);
        rcur = psi[rcur];
    }
    let full_single_cycle = {
        let mut c = start_row;
        let mut k = 0usize;
        loop {
            c = psi[c];
            k += 1;
            if c == start_row || k > n {
                break;
            }
        }
        c == start_row && k == n
    };

    let lambda_bytes: usize = dict_bytes.iter().map(|w| w.len()).sum();

    Ok(SpiStats {
        v,
        pieces_max,
        words_distinct: dict_bytes.len(),
        lambda_bytes,
        trie_nodes: next_prefix_id,
        strict_prefixes: strict_prefix_set.len(),
        n_frag_suffix: next_suffix_id - 1,
        cells_bwd: bwd_cell_set.len(),
        cells_fwd: fwd_cell_set.len(),
        psi_sum_rawlen,
        spi_single_cycle,
        full_single_cycle,
        exact_match: spi_out == raw_out,
        g1_star_triggered,
    })
}

/// Exact `src/rle.rs::unrle_scalar` reference decoder.
fn unrle(bs: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity(bs.len());
    let mut i = 0;
    while i < bs.len() {
        let c = bs[i];
        if i + 3 < bs.len() && bs[i + 1] == c && bs[i + 2] == c && bs[i + 3] == c {
            let Some(&extra) = bs.get(i + 4) else {
                return Err("truncated RLE1 quartet");
            };
            out.resize(out.len() + 4 + extra as usize, c);
            i += 5;
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}

/// Split `t` into words ending at `sep` (primal) or starting at `sep` (dual).
fn split_words(t: &[u8], sep: u8, dual: bool) -> Vec<&[u8]> {
    let mut out = Vec::new();
    if t.is_empty() {
        return out;
    }
    let mut start = 0;
    if !dual {
        for (i, &b) in t.iter().enumerate() {
            if b == sep {
                out.push(&t[start..=i]);
                start = i + 1;
            }
        }
        if start < t.len() {
            out.push(&t[start..]);
        }
    } else {
        for i in 1..t.len() {
            if t[i] == sep {
                out.push(&t[start..i]);
                start = i;
            }
        }
        out.push(&t[start..]);
    }
    out
}

/// Measure Elias-gamma, Rice (optimal per-bucket), and varint8 bits for monotone F-bucket
/// destination run-IDs `k'` inside each byte bucket (Test A).
fn measure_monotone_bucket_entropy(l: &[u8]) -> (usize, f64, f64, f64, f64) {
    let n = l.len();
    let (runs, run_of) = runs_of(l);
    let r = runs.len();
    let (_f, _lf, psi) = build_lf_psi(l);
    // Group F-pieces (runs of `L` in byte order) and collect destination L-run transitions.
    let mut bucket_targets: Vec<Vec<usize>> = (0..256).map(|_| Vec::new()).collect();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut pos = 0usize;
    for b in 0..256 {
        let end = pos + counts[b];
        let mut prev_rid = usize::MAX;
        for row in pos..end {
            let dst_rid = run_of[psi[row]];
            if dst_rid != prev_rid {
                bucket_targets[b].push(dst_rid);
                prev_rid = dst_rid;
            }
        }
        pos = end;
    }
    let mut total_edges = 0usize;
    let mut gamma_bits = 0usize;
    let mut rice_bits = 0usize;
    let mut byte_varint_bits = 0usize;
    for targets in &bucket_targets {
        if targets.is_empty() {
            continue;
        }
        total_edges += targets.len();
        let mut gaps = Vec::with_capacity(targets.len());
        let mut prev = 0usize;
        for &t in targets {
            let gap = if t >= prev { t - prev + 1 } else { 1 };
            gaps.push(gap);
            prev = t + 1;
        }
        for &g in &gaps {
            let log2g = (usize::BITS - g.leading_zeros() - 1) as usize;
            gamma_bits += 2 * log2g + 1;
            let mut v = g - 1;
            let mut bv = 8;
            while v >= 128 {
                v >>= 7;
                bv += 8;
            }
            byte_varint_bits += bv;
        }
        // Best Rice parameter k per bucket (lower bound on Rice coding).
        let mut best_k = usize::MAX;
        for k in 0..=18 {
            let mut bsum = 0usize;
            for &g in &gaps {
                let q = (g - 1) >> k;
                bsum += q + 1 + k;
            }
            best_k = best_k.min(bsum);
        }
        rice_bits += best_k;
    }
    // Also compute true bipartite (L-run, F-piece) edge count matching spi-forest-kernel `merge3`.
    let mut f_piece_of = vec![0usize; n];
    let mut f_counts = [0usize; 256];
    for &b in l {
        f_counts[b as usize] += 1;
    }
    let mut f_pos = 0usize;
    let mut f_pid = 0usize;
    for b in 0..256 {
        let end = f_pos + f_counts[b];
        if f_pos < end {
            let mut prev_rid = run_of[psi[f_pos]];
            f_piece_of[f_pos] = f_pid;
            for row in (f_pos + 1)..end {
                let rid = run_of[psi[row]];
                if rid != prev_rid {
                    f_pid += 1;
                    prev_rid = rid;
                }
                f_piece_of[row] = f_pid;
            }
            f_pid += 1;
        }
        f_pos = end;
    }
    let mut bip_edges = 0usize;
    for &(st, len, _) in &runs {
        let mut prev_fp = usize::MAX;
        for row in st..st + len {
            let fp = f_piece_of[row];
            if fp != prev_fp {
                bip_edges += 1;
                prev_fp = fp;
            }
        }
    }
    let raw_target_bits = (r as f64) * (r.max(2) as f64).log2().ceil();
    let _ = total_edges;
    (
        bip_edges,
        gamma_bits as f64 / r as f64,
        rice_bits as f64 / r as f64,
        byte_varint_bits as f64 / r as f64,
        raw_target_bits / r as f64,
    )
}

/// Count maximal constant-slope (+1) linear pieces of `Psi^k` for k = 1..=4 (Test B).
/// Two adjacent rows `i-1, i` belong to the same piece iff `Psi^k(i) == Psi^k(i-1) + 1`
/// AND their k-byte emitted prefix matches (exact interval-exchange piece count).
fn count_psi_k_pieces(l: &[u8], max_k: usize) -> Vec<usize> {
    let n = l.len();
    let (f, _lf, psi) = build_lf_psi(l);
    let mut cur_map: Vec<usize> = (0..n).collect();
    let mut prev_same = vec![true; n]; // prev_same[i] = emitted (k-1)-byte prefix matches row i-1
    let mut out = Vec::new();
    for _k in 1..=max_k {
        let mut next_map = vec![0usize; n];
        let mut next_same = vec![false; n];
        let mut pieces = 1usize;
        next_map[0] = psi[cur_map[0]];
        for i in 1..n {
            next_map[i] = psi[cur_map[i]];
            let same_byte = f[cur_map[i]] == f[cur_map[i - 1]];
            let cont_prefix = prev_same[i] && same_byte;
            let cont_img = next_map[i] == next_map[i - 1] + 1;
            next_same[i] = cont_prefix;
            if !(cont_prefix && cont_img) {
                pieces += 1;
            }
        }
        out.push(pieces);
        cur_map = next_map;
        prev_same = next_same;
    }
    out
}

/// Generate deterministic Wikidata-JSON-like corpus block (matches real JSON structural grammar).
fn gen_wikidata_like(target_len: usize) -> Vec<u8> {
    let props = ["P31", "P279", "P17", "P106", "P569", "P570", "P19", "P21", "P735", "P1549"];
    let types = ["wikibase-entityid", "time", "string", "monolingualtext", "quantity"];
    let langs = ["en", "fr", "de", "es", "ru", "ja", "zh", "it", "pt", "nl"];
    let mut out = Vec::with_capacity(target_len + 512);
    let mut idx = 0u64;
    while out.len() < target_len {
        let qid = 1000 + (idx.wrapping_mul(2654435761) % 90000);
        let p = props[(idx as usize) % props.len()];
        let ty = types[((idx / 3) as usize) % types.len()];
        let lg = langs[((idx / 7) as usize) % langs.len()];
        let rec = format!(
            concat!(
                "{{\"type\":\"item\",\"id\":\"Q{qid}\",\"labels\":{{\"{lg}\":{{\"language\":\"{lg}\",\"value\":\"item_{idx}\"}}}}," ,
                "\"claims\":{{\"{p}\":[{{\"mainsnak\":{{\"snaktype\":\"value\",\"property\":\"{p}\"," ,
                "\"datavalue\":{{\"value\":{{\"entity-type\":\"item\",\"numeric-id\":{qid},\"id\":\"Q{qid}\"}},\"type\":\"{ty}\"}}}}," ,
                "\"type\":\"statement\",\"id\":\"Q{qid}${idx:08x}\",\"rank\":\"normal\"}}]}},\n"
            ),
            qid = qid,
            lg = lg,
            idx = idx,
            p = p,
            ty = ty
        );
        out.extend_from_slice(rec.as_bytes());
        idx += 1;
    }
    out.truncate(target_len);
    out
}

/// Deterministic xorshift64 random bytes (uniform 0..=255).
fn gen_random_bytes(len: usize, mut seed: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        out.push(seed as u8);
    }
    out
}

/// Comma-dense adversarial text (like W2 `spi--check` cases 30-36).
fn gen_comma_dense(len: usize) -> Vec<u8> {
    let words = [b"a,".as_slice(), b"b,", b"ab,", b"ba,", b"aa,", b"bb,", b"aba,", b"bab,", b"aab,", b"bba,"];
    let mut out = Vec::with_capacity(len + 16);
    let mut s = 0x123456789abcdef0u64;
    while out.len() < len {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        out.extend_from_slice(words[(s as usize) % words.len()]);
    }
    out.truncate(len);
    out
}

/// Test E: Measure VM primitive costs (E2 VM — NOT i9 E3!) for sequential scan,
/// 1-lane dependent chase, 12-lane MLP gather, and sequential `Lambda`-byte copy.
fn bench_primitives() {
    println!("\n=== E. VM Primitive Micro-Benchmarks (E2 VM, 1 thread — NOT i9 E3!) ===");
    let iters = 2_000_000usize;
    let sizes = [
        (8_192usize, 1usize, "32 KiB L1d control (8K x 4B u32)"),
        (65_536usize, 0usize, "128 KiB ~W_target x1 (65K x 2B u16)"),
        (65_536usize, 1usize, "256 KiB x1 mean (65K x 4B u32)"),
        (117_747usize, 1usize, "460 KiB dist mean (118K x 4B u32)"),
        (179_972usize, 1usize, "703 KiB x1 max (180K x 4B u32)"),
        (65_536usize, 2usize, "512 KiB x1 mean (65K x 8B u32+pad)"),
        (65_536usize, 4usize, "1024 KiB ~rec+edges (65K x 16B u32+pad)"),
    ];
    println!(
        "{:<42} {:>10} {:>12} {:>12}",
        "array geometry (aligned, med-3)", "seq ns/r", "1-lane ns", "12-lane ns"
    );
    for (r, words_per_entry, label) in sizes {
        let mut perm: Vec<usize> = (0..r).collect();
        let mut s = 0x9e3779b97f4a7c15u64 ^ (r as u64);
        for i in (1..r).rev() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let j = (s as usize) % i;
            perm.swap(i, j);
        }
        let mut seq_runs = [0.0f64; 3];
        let mut c1_runs = [0.0f64; 3];
        let mut c12_runs = [0.0f64; 3];
        if words_per_entry == 0 {
            let tbl: Vec<u16> = perm.iter().map(|&t| t as u16).collect();
            let passes = (iters / r).max(2);
            for rep in 0..3 {
                let t0 = Instant::now();
                let mut acc = 0usize;
                for _ in 0..passes {
                    for &v in &tbl {
                        acc = acc.wrapping_add(v as usize);
                    }
                }
                black_box(acc);
                seq_runs[rep] = t0.elapsed().as_nanos() as f64 / (passes * r) as f64;

                let t1 = Instant::now();
                let mut x = 0usize;
                for _ in 0..iters {
                    x = tbl[x] as usize;
                }
                black_box(x);
                c1_runs[rep] = t1.elapsed().as_nanos() as f64 / iters as f64;

                let mut lanes = [0usize; 12];
                for k in 0..12 { lanes[k] = (k * (r / 12)) % r; }
                let steps12 = iters / 12;
                let t2 = Instant::now();
                for _ in 0..steps12 {
                    for k in 0..12 { lanes[k] = tbl[lanes[k]] as usize; }
                }
                black_box(lanes);
                c12_runs[rep] = t2.elapsed().as_nanos() as f64 / (steps12 * 12) as f64;
            }
        } else {
            let stride = words_per_entry;
            let mut tbl = vec![0u32; r * stride];
            for (i, &t) in perm.iter().enumerate() {
                tbl[i * stride] = (t * stride) as u32;
            }
            let passes = (iters / r).max(2);
            for rep in 0..3 {
                let t0 = Instant::now();
                let mut acc = 0usize;
                for _ in 0..passes {
                    let mut i = 0usize;
                    for _ in 0..r {
                        acc = acc.wrapping_add(tbl[i] as usize);
                        i += stride;
                    }
                }
                black_box(acc);
                seq_runs[rep] = t0.elapsed().as_nanos() as f64 / (passes * r) as f64;

                let t1 = Instant::now();
                let mut x = 0usize;
                for _ in 0..iters {
                    x = tbl[x] as usize;
                }
                black_box(x);
                c1_runs[rep] = t1.elapsed().as_nanos() as f64 / iters as f64;

                let mut lanes = [0usize; 12];
                for k in 0..12 { lanes[k] = ((k * (r / 12)) % r) * stride; }
                let steps12 = iters / 12;
                let t2 = Instant::now();
                for _ in 0..steps12 {
                    for k in 0..12 { lanes[k] = tbl[lanes[k]] as usize; }
                }
                black_box(lanes);
                c12_runs[rep] = t2.elapsed().as_nanos() as f64 / (steps12 * 12) as f64;
            }
        }
        let med = |mut a: [f64; 3]| -> f64 { a.sort_by(|x, y| x.total_cmp(y)); a[1] };
        println!(
            "{:<42} {:>10.3} {:>12.3} {:>12.3}",
            label, med(seq_runs), med(c1_runs), med(c12_runs)
        );
    }

    // Sequential Lambda-byte copy (153 KiB/blk x 233 = 35.6 MiB).
    let lam = 156_774usize;
    let src = vec![42u8; lam];
    let mut dst = vec![0u8; lam];
    let reps = 2000usize;
    let t3 = Instant::now();
    for _ in 0..reps {
        dst.copy_from_slice(&src);
        black_box(&dst);
    }
    let copy_ns_b = t3.elapsed().as_nanos() as f64 / (reps * lam) as f64;
    println!(
        "\nSequential Lambda-byte copy (153 KiB, warm cache): {:.4} ns/B ({:.2} GB/s)",
        copy_ns_b,
        1.0 / copy_ns_b
    );
}

fn main() {
    println!("=== A/B/C/D: SPI Generic Exactness, Monotone-Bucket Entropy, and Psi^k Contraction ===");

    // Load real repository inputs (non-JSON prose and Rust source code).
    let prose = fs::read("../../../../tests/fixtures/induction-prose.txt")
        .or_else(|_| fs::read("tests/fixtures/induction-prose.txt"))
        .expect("read induction-prose.txt");
    let rust_src_full = fs::read("../../../../src/open.rs")
        .or_else(|_| fs::read("src/open.rs"))
        .expect("read src/open.rs");
    let rust_src = &rust_src_full[..rust_src_full.len().min(32_768)];

    let wd_json = gen_wikidata_like(32_768);
    let rand_bin = gen_random_bytes(16_384, 0xdeadbeefcafebabe);
    let comma_dense = gen_comma_dense(16_384);
    let absent_sep = vec![b'a', b'b', b'c', b'd', b'e']
        .into_iter()
        .cycle()
        .take(8_192)
        .collect::<Vec<_>>();
    let all_sep = vec![b','; 4_096];
    let single_byte = vec![b','];

    let cases: Vec<(&str, &[u8], u8)> = vec![
        ("induction-prose (real)", &prose, b' '),
        ("src/open.rs 32K (real)", rust_src, b','),
        ("wikidata-like JSON 32K", &wd_json, b','),
        ("random binary 16K", &rand_bin, b','),
        ("comma-dense adv 16K", &comma_dense, b','),
        ("absent sep 8K", &absent_sep, b','),
        ("all sep 4K", &all_sep, b','),
        ("single byte n=1", &single_byte, b','),
    ];

    println!("\n--- C: Primal X_c vs Dual Y_c Exactness & Structural Counts ---");
    println!(
        "{:<24} {:>7} {:>6} {:>4} {:>6} {:>6} {:>7} {:>7} {:>7} {:>7} {:>6} {:>6}",
        "case", "n", "r", "side", "V", "pieces", "words", "Lam", "trie", "fwd_ev", "bwd_c", "ok/g1"
    );
    for (name, data, sep) in &cases {
        let (l, p) = bwt_encode(data);
        let (runs, _) = runs_of(&l);
        let r = runs.len();
        for dual in [false, true] {
            let side = if dual { "Y_c" } else { "X_c" };
            let st = eval_spi(&l, p, *sep, dual).expect("eval_spi");
            assert!(st.exact_match, "SPI mismatch on {name} {side}");
            assert!(
                st.cells_bwd >= st.n_frag_suffix && (!st.full_single_cycle || st.cells_bwd >= r),
                "bwd bound violated on {name} {side}: cells={} nfrag={} r={} single={}",
                st.cells_bwd, st.n_frag_suffix, r, st.full_single_cycle
            );
            assert!(
                st.cells_fwd >= st.strict_prefixes && (!st.full_single_cycle || st.cells_fwd >= r),
                "fwd bound violated on {name} {side}: cells={} strict_pref={} r={} single={}",
                st.cells_fwd, st.strict_prefixes, r, st.full_single_cycle
            );
            println!(
                "{:<24} {:>7} {:>6} {:>4} {:>6} {:>6} {:>7} {:>7} {:>7} {:>7} {:>6} {}/{}",
                name,
                data.len(),
                r,
                side,
                st.v,
                st.pieces_max,
                st.words_distinct,
                st.lambda_bytes,
                st.trie_nodes,
                st.cells_fwd,
                st.cells_bwd,
                if st.full_single_cycle && st.spi_single_cycle && st.psi_sum_rawlen == data.len() {
                    "ok"
                } else {
                    "ref"
                },
                if st.g1_star_triggered { "G1*" } else { "-" }
            );
        }
    }

    println!("\n--- A: Monotone F-Bucket Succinct Psi Target Bits/Run ---");
    println!(
        "{:<24} {:>7} {:>8} {:>9} {:>9} {:>10} {:>10}",
        "case", "r", "edges/r", "raw b/r", "gamma b/r", "rice b/r", "varint b/r"
    );
    for (name, data, _sep) in &cases[..5] {
        let (l, _) = bwt_encode(data);
        let (runs, _) = runs_of(&l);
        let r = runs.len();
        let (edges, gamma, rice, varint, raw) = measure_monotone_bucket_entropy(&l);
        println!(
            "{:<24} {:>7} {:>8.3} {:>9.2} {:>9.2} {:>10.2} {:>10.2}",
            name,
            r,
            edges as f64 / r as f64,
            raw,
            gamma,
            rice,
            varint
        );
    }

    println!("\n--- B: Multi-Step Psi^k Maximal Linear Piece Counts (ratio to r) ---");
    println!(
        "{:<24} {:>7} {:>9} {:>9} {:>9} {:>9}",
        "case", "r", "k=1 / r", "k=2 / r", "k=3 / r", "k=4 / r"
    );
    for (name, data, _sep) in &cases[..5] {
        let (l, _) = bwt_encode(data);
        let (runs, _) = runs_of(&l);
        let r = runs.len() as f64;
        let ps = count_psi_k_pieces(&l, 4);
        println!(
            "{:<24} {:>7} {:>9.3} {:>9.3} {:>9.3} {:>9.3}",
            name,
            runs.len(),
            ps[0] as f64 / r,
            ps[1] as f64 / r,
            ps[2] as f64 / r,
            ps[3] as f64 / r
        );
    }

    println!("\n--- C2: Malformed, Corrupt-L, Periodic, and RLE1 Edge Cases ---");
    // 1. Periodic multi-cycle "abc," x 100
    let periodic: Vec<u8> = b"abc,".iter().copied().cycle().take(400).collect();
    let (lp, pp) = bwt_encode(&periodic);
    let sp = eval_spi(&lp, pp, b',', false).unwrap();
    println!(
        "periodic abc, x100: exact={} spi_single={} full_single={} sum_rawlen={}/{}",
        sp.exact_match, sp.spi_single_cycle, sp.full_single_cycle, sp.psi_sum_rawlen, periodic.len()
    );
    // 2. Corrupt L (one byte mutated) -> multiple cycles, psi_sum_rawlen != n or !spi_single_cycle
    let (mut lc, pc) = bwt_encode(&wd_json[..2048]);
    lc[100] = b'Z';
    let sc = eval_spi(&lc, pc, b',', false).unwrap();
    println!(
        "corrupt L (1 byte): exact={} spi_single={} full_single={} sum_rawlen={}/{}",
        sc.exact_match, sc.spi_single_cycle, sc.full_single_cycle, sc.psi_sum_rawlen, 2048
    );
    // 3. p >= n refusal
    println!("p >= n refusal: {:?}", eval_spi(&lc, 2048, b',', false).err());
    // 4. RLE1 count = 44 = ',' asymmetry (primal exact, dual fails!)
    let rle_cnt = b"xxxx,a".to_vec();
    let full_u = unrle(&rle_cnt);
    let prim_u: Result<Vec<u8>, &'static str> = split_words(&rle_cnt, b',', false)
        .into_iter()
        .try_fold(Vec::new(), |mut a, w| {
            a.extend_from_slice(&unrle(w)?);
            Ok(a)
        });
    let dual_u: Result<Vec<u8>, &'static str> = split_words(&rle_cnt, b',', true)
        .into_iter()
        .try_fold(Vec::new(), |mut a, w| {
            a.extend_from_slice(&unrle(w)?);
            Ok(a)
        });
    println!(
        "RLE1 count=',' (\"xxxx,a\"): primal==full? {}  dual={:?}",
        prim_u == full_u,
        dual_u.err()
    );
    // 5. RLE1 4-comma run (G1* required!)
    let rle_4c = b",,,,\x00".to_vec();
    let full_4c = unrle(&rle_4c).unwrap();
    let prim_4c: Vec<u8> = split_words(&rle_4c, b',', false)
        .into_iter()
        .flat_map(|w| unrle(w).unwrap())
        .collect();
    println!(
        "RLE1 4-comma (\",,,,\\0\"): full_len={} primal_len={} differ={}",
        full_4c.len(),
        prim_4c.len(),
        full_4c != prim_4c
    );
    // 6. Adversarial o(r) pair (advWordA vs advWordB)
    for k in [16usize, 64] {
        let mut a = Vec::new();
        let mut b = Vec::new();
        for _ in 0..k {
            a.extend_from_slice(b"ab");
            b.extend_from_slice(b"ab");
        }
        a.extend_from_slice(b"ab,cd,");
        b.extend_from_slice(b"ba,cd,");
        let (la, pa) = bwt_encode(&a);
        let (lb, pb) = bwt_encode(&b);
        let sa = eval_spi(&la, pa, b',', false).unwrap();
        let sb = eval_spi(&lb, pb, b',', false).unwrap();
        let (ra, _) = runs_of(&la);
        let (rb, _) = runs_of(&lb);
        println!(
            "o(r) adv k={k}: n={} (V,D,P)=({},{},{}) vs ({},{},{}) r={} vs {} diff_L={}",
            a.len(),
            sa.v,
            sa.words_distinct,
            sa.pieces_max,
            sb.v,
            sb.words_distinct,
            sb.pieces_max,
            ra.len(),
            rb.len(),
            la != lb
        );
    }

    bench_primitives();
}
