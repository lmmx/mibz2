#![forbid(unsafe_code)]
//! Alphabet-DAG literal-chain contraction & co-lexicographic return-word monotonicity census.
//!
//! Reads raw Wikimedia bzip2 window slices (w00..w11.bin for the 233 Open Wikidata blocks,
//! and c00.bin / c07.bin for distinct Wikidata blocks), verifies block CRCs on demand,
//! constructs exact Open (LIMIT=16 + origPtr) first-return maps Psi_m and return words, and:
//!   1. Verifies the co-lexicographic (reverse-word) monotonicity theorem on 100% of same-F
//!      adjacent pairs and decomposes all in-bucket descents.
//!   2. Trains a single static byte bipartition (A, B) and a single static alphabet-DAG order
//!      pi on Wikidata Open blocks 0..117; evaluates both plus oracleAltElim and per-block
//!      greedy-DAG on held-out blocks 117..233 and zero-shot distinct blocks c00 / c07.
//!   3. Checks exactness (single cycle, hops == m', byte-for-byte identical output on 3 start
//!      rows) across chain caps K in {1, 2, 3, 4, 7, 15, inf} for both dag_all and dag_litin.
//!   4. Measures single-pass descending-pi pull-form constructor cache-line traffic, chain
//!      word-length histograms, 8B packed-edge footprint vs 6B baseline, and closure decay
//!      of the contracted permutation Psi_{S'}.

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::{mtf, Kernels};
use std::collections::HashSet;
use std::path::Path;

const PROD_LIMIT: u32 = 16;

struct BlockData {
    l: Vec<u8>,
    counts: [u32; 256],
    n: usize,
    p: u32,
}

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

/// Read all complete blocks from a raw bzip2 byte-range slice (as stored on origin/bench-data).
fn read_blocks_from_slice(path: &Path, max_blocks: Option<usize>) -> Vec<BlockData> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let kern = Kernels::detect();
    let mut out = Vec::new();
    let mut level = 9u32;
    let mut start_search = 0u64;
    if data.len() >= 4 && &data[0..3] == b"BZh" && (b'1'..=b'9').contains(&data[3]) {
        level = (data[3] - b'0') as u32;
        start_search = 32;
    }
    let limit_bits = (data.len() as u64).saturating_mul(8);
    if limit_bits < start_search + 48 {
        return out;
    }
    let first = (start_search..limit_bits - 48).find(|&b| {
        let mut br = Bits::at(&data, b);
        (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
    });
    let Some(mut bit) = first else {
        return out;
    };
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    loop {
        if let Some(mx) = max_blocks {
            if out.len() >= mx {
                break;
            }
        }
        let mut br = Bits::at(&data, bit);
        let item = read_item(&mut br, level, std::mem::take(&mut syms));
        if br.overran() {
            break;
        }
        let end = br.bit_pos();
        match item {
            Ok(Item::Block(b)) => {
                mtf::mtf(&b, &mut ll, &mut counts, kern).expect("mtf decode");
                let n = ll.len();
                out.push(BlockData {
                    l: ll.clone(),
                    counts,
                    n,
                    p: b.orig_ptr,
                });
                syms = b.syms;
                bit = end;
            }
            Ok(Item::End(_)) => {
                let at = end.div_ceil(8) as usize;
                match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                        level = (l - b'0') as u32;
                        bit = (at as u64 + 4) * 8;
                        syms = Vec::new();
                    }
                    _ => break,
                }
            }
            Err((k, _)) => panic!("{}: decode error at bit {bit}: {k}", path.display()),
        }
    }
    out
}

/// Approximate Open filter matching mibz2's Open route heuristic for distinct blocks
/// (same criterion as psi-closure-decay: n >= 100k and thick rows >= 50%).
fn is_open_shaped(b: &BlockData) -> bool {
    if b.n < 100_000 {
        return false;
    }
    let mut thick = 0usize;
    let mut i = 0usize;
    while i < b.n {
        let c = b.l[i];
        let mut j = i + 1;
        while j < b.n && b.l[j] == c {
            j += 1;
        }
        if (j - i) as u32 > PROD_LIMIT {
            thick += j - i;
        }
        i = j;
    }
    thick * 2 >= b.n
}

struct OpenState {
    psi_m: Vec<u32>,
    lf_m: Vec<u32>,
    f_kept: Vec<u8>,
    l_kept: Vec<u8>,
    wlen: Vec<u32>,
    word_bytes: Vec<u8>,
    word_off: Vec<u32>,
    p_kept: usize,
    n: usize,
    m: usize,
}

impl OpenState {
    #[inline]
    fn word(&self, k: usize) -> &[u8] {
        &self.word_bytes[self.word_off[k] as usize..self.word_off[k + 1] as usize]
    }
    #[inline]
    fn is_fwd_lit(&self, k: usize) -> bool {
        self.wlen[k] == 1
    }
    #[inline]
    fn is_bwd_lit(&self, k: usize) -> bool {
        self.wlen[self.lf_m[k] as usize] == 1
    }
}

fn build_open_state(b: &BlockData) -> OpenState {
    let n = b.n;
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += b.counts[c];
    }
    let mut psi = vec![0u32; n];
    for (pos, &sym) in b.l.iter().enumerate() {
        let idx = base[sym as usize] as usize;
        base[sym as usize] += 1;
        psi[idx] = pos as u32;
    }

    let mut is_kept = vec![false; n];
    let mut i = 0usize;
    while i < n {
        let c = b.l[i];
        let mut j = i + 1;
        while j < n && b.l[j] == c {
            j += 1;
        }
        if (j - i) as u32 <= PROD_LIMIT {
            for r in i..j {
                is_kept[r] = true;
            }
        }
        i = j;
    }
    is_kept[b.p as usize] = true;

    let mut f_end = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        sum += b.counts[c];
        f_end[c] = sum;
    }
    let mut row_to_k = vec![u32::MAX; n];
    let mut full_row = Vec::new();
    let mut f_kept = Vec::new();
    let mut l_kept = Vec::new();
    let mut cur_c = 0usize;
    for r in 0..n {
        while (r as u32) >= f_end[cur_c] {
            cur_c += 1;
        }
        if is_kept[r] {
            row_to_k[r] = full_row.len() as u32;
            full_row.push(r as u32);
            f_kept.push(cur_c as u8);
            l_kept.push(b.l[r]);
        }
    }
    let m = full_row.len();
    let p_kept = row_to_k[b.p as usize] as usize;
    assert_ne!(p_kept, u32::MAX as usize);

    let mut psi_m = vec![0u32; m];
    let mut lf_m = vec![0u32; m];
    let mut wlen = vec![0u32; m];
    let mut word_off = vec![0u32; m + 1];
    let mut word_bytes = Vec::with_capacity(n);
    for k in 0..m {
        let mut r = psi[full_row[k] as usize];
        let mut steps = 1u32;
        word_off[k] = word_bytes.len() as u32;
        word_bytes.push(b.l[r as usize]);
        while row_to_k[r as usize] == u32::MAX {
            r = psi[r as usize];
            steps += 1;
            word_bytes.push(b.l[r as usize]);
        }
        let nxt = row_to_k[r as usize];
        psi_m[k] = nxt;
        lf_m[nxt as usize] = k as u32;
        wlen[k] = steps;
        assert_eq!(word_bytes[word_off[k] as usize], f_kept[k]);
        assert_eq!(word_bytes[word_bytes.len() - 1], l_kept[nxt as usize]);
    }
    word_off[m] = word_bytes.len() as u32;

    // Verify single cycle and total spelled length == n
    let mut cur = p_kept;
    let mut hops = 0usize;
    let mut spelled = 0usize;
    loop {
        spelled += wlen[cur] as usize;
        cur = psi_m[cur] as usize;
        hops += 1;
        if cur == p_kept {
            break;
        }
    }
    assert_eq!(hops, m, "multi-cycle block encountered");
    assert_eq!(spelled, n, "spelled length != n");

    OpenState {
        psi_m,
        lf_m,
        f_kept,
        l_kept,
        wlen,
        word_bytes,
        word_off,
        p_kept,
        n,
        m,
    }
}

/// 1. Verify co-lexicographic (reverse-word) monotonicity theorem and classify all same-F pairs.
#[derive(Default)]
struct CoLexStats {
    same_f_pairs: u64,
    // [kind: 0=lit-lit, 1=mixed, 2=nonlit-nonlit][0=asc, 1=desc]
    pair_counts: [[u64; 2]; 3],
    // Decomposition of descents [kind]:
    // 0: rev(w) differs at d=0 (last byte differs)
    // 1: rev(w) agrees at d=0, differs at d>=1
    // 2: one rev(w) is strict prefix of the other (proper suffix relation)
    // 3: equal word w(k) == w(k') (must be 0!)
    desc_reason: [[u64; 4]; 3],
    // Decomposition of ascents [kind] with same 4 buckets:
    asc_reason: [[u64; 4]; 3],
    // Violations of the co-lex theorem (must be 0!):
    colex_violations: u64,
    eq_word_desc_violations: u64,
    total_descents: u64,
    forced_boundary_descents: u64,
    // Same-bucket equal-word non-literal adjacent pairs:
    nonlit_same_last: u64,
    nonlit_eq_word: u64,
}

fn check_colex(st: &OpenState, out: &mut CoLexStats) {
    for k in 0..st.m - 1 {
        let p0 = st.psi_m[k];
        let p1 = st.psi_m[k + 1];
        let desc = p1 < p0;
        if desc {
            out.total_descents += 1;
        }
        if st.f_kept[k] != st.f_kept[k + 1] {
            if desc {
                out.forced_boundary_descents += 1;
            }
            continue;
        }
        out.same_f_pairs += 1;
        let l0 = st.wlen[k] == 1;
        let l1 = st.wlen[k + 1] == 1;
        let kind = match (l0, l1) {
            (true, true) => 0,
            (false, false) => 2,
            _ => 1,
        };
        let w0 = st.word(k);
        let w1 = st.word(k + 1);
        let min_len = w0.len().min(w1.len());
        let mut diff_d: Option<usize> = None;
        let mut ord = std::cmp::Ordering::Equal;
        for d in 0..min_len {
            let b0 = w0[w0.len() - 1 - d];
            let b1 = w1[w1.len() - 1 - d];
            if b0 != b1 {
                diff_d = Some(d);
                ord = b0.cmp(&b1);
                break;
            }
        }
        let reason = match diff_d {
            Some(0) => 0,
            Some(_) => 1,
            None => {
                if w0.len() == w1.len() {
                    3
                } else {
                    2
                }
            }
        };
        if kind == 2 {
            if reason != 0 {
                out.nonlit_same_last += 1;
            }
            if reason == 3 {
                out.nonlit_eq_word += 1;
            }
        }
        if let Some(d) = diff_d {
            if d == 0 {
                let l_ord = st.l_kept[p0 as usize].cmp(&st.l_kept[p1 as usize]);
                if l_ord != ord {
                    out.colex_violations += 1;
                }
            }
            // Also count how often raw Psi_m index order disagrees with rev(w) (expected when L is unsorted!)
            let predicted_desc = ord == std::cmp::Ordering::Greater;
            if d == 0 && predicted_desc != desc {
                // Note: NOT a theorem violation; tracked inside desc_reason/asc_reason!
            }
        } else if w0.len() == w1.len() && desc {
            out.eq_word_desc_violations += 1;
        }
        if desc {
            out.pair_counts[kind][1] += 1;
            out.desc_reason[kind][reason] += 1;
        } else {
            out.pair_counts[kind][0] += 1;
            out.asc_reason[kind][reason] += 1;
        }
    }
}

/// Bigram count matrix on forward-literal non-mark rows: mat[L(v)*256 + F(v)] += 1.
fn add_bigrams(st: &OpenState, lit_in_only: bool, mat: &mut [u64]) {
    for v in 0..st.m {
        if v == st.p_kept || !st.is_fwd_lit(v) {
            continue;
        }
        if lit_in_only && !st.is_bwd_lit(v) {
            continue;
        }
        let a = st.l_kept[v] as usize;
        let b = st.f_kept[v] as usize;
        mat[a * 256 + b] += 1;
    }
}

/// Exact same greedy local-search bipartition as psi-closure-decay.
fn best_bipartition(w: &[u64]) -> [u8; 256] {
    let mut side = [0u8; 256];
    let mut seed = 123456789u64;
    let mut best = [0u8; 256];
    let mut best_val = 0u64;
    for trial in 0..24 {
        for b in 0..256 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            side[b] = if ((seed >> 63) as u8) == 0 { 1 } else { 2 };
            if trial == 0 {
                let out_s: u64 = (0..256).map(|c| w[b * 256 + c]).sum();
                let in_s: u64 = (0..256).map(|a| w[a * 256 + b]).sum();
                side[b] = if out_s >= in_s { 1 } else { 2 };
            }
        }
        for _pass in 0..100 {
            let mut improved = false;
            for b in 0..256 {
                let cur = side[b];
                let mut gain_a = 0i64;
                let mut gain_b = 0i64;
                for c in 0..256 {
                    if c == b {
                        continue;
                    }
                    if side[c] == 2 {
                        gain_a += w[b * 256 + c] as i64;
                    }
                    if side[c] == 1 {
                        gain_b += w[c * 256 + b] as i64;
                    }
                }
                let tgt = if gain_a >= gain_b { 1 } else { 2 };
                if tgt != cur {
                    let cur_v = if cur == 1 { gain_a } else { gain_b };
                    let tgt_v = if tgt == 1 { gain_a } else { gain_b };
                    if tgt_v > cur_v {
                        side[b] = tgt;
                        improved = true;
                    }
                }
            }
            if !improved {
                break;
            }
        }
        let val: u64 = (0..256)
            .filter(|&a| side[a] == 1)
            .flat_map(|a| (0..256).filter(|&b| side[b] == 2).map(move |b| w[a * 256 + b]))
            .sum();
        if val > best_val {
            best_val = val;
            best = side;
        }
    }
    best
}

fn dag_cut_value(w: &[u64], order: &[u8; 256]) -> u64 {
    let mut rank = [0usize; 256];
    for (r, &b) in order.iter().enumerate() {
        rank[b as usize] = r;
    }
    let mut sum = 0u64;
    for a in 0..256 {
        for b in 0..256 {
            if rank[a] < rank[b] {
                sum += w[a * 256 + b];
            }
        }
    }
    sum
}

/// Optimize a linear ordering pi of 0..255 to maximize sum_{rho[a] < rho[b]} w[a][b]
/// (classic linear ordering / max-DAG / minimum feedback arc set).
/// Deterministic Eades-Lin-Smyth greedy + multi-start insertion local search.
fn best_dag_order(w: &[u64]) -> ([u8; 256], [u8; 256]) {
    let mut best_order = [0u8; 256];
    let mut best_val = 0u64;

    // Seed 0: Eades-Lin-Smyth greedy peeling (max out - in left, min out - in right).
    // Seed 1: Sort by out/(out+in) ratio descending.
    // Seeds 2..9: Randomized insertion orders.
    let mut rng = 0x9e3779b97f4a7c15u64;
    for seed in 0..10 {
        let mut order = [0u8; 256];
        if seed == 0 {
            let mut active = [true; 256];
            let mut out_s = [0i64; 256];
            let mut in_s = [0i64; 256];
            for a in 0..256 {
                for b in 0..256 {
                    if a == b {
                        continue;
                    }
                    out_s[a] += w[a * 256 + b] as i64;
                    in_s[b] += w[a * 256 + b] as i64;
                }
            }
            let mut left = 0usize;
            let mut right = 256usize;
            while left < right {
                // Pick sink or source first
                let mut picked = None;
                for v in 0..256 {
                    if active[v] && out_s[v] == 0 {
                        picked = Some((v, false));
                        break;
                    }
                }
                if picked.is_none() {
                    for v in 0..256 {
                        if active[v] && in_s[v] == 0 {
                            picked = Some((v, true));
                            break;
                        }
                    }
                }
                let (v, to_left) = picked.unwrap_or_else(|| {
                    let mut bv = 0usize;
                    let mut bd = i64::MIN;
                    for v in 0..256 {
                        if active[v] && out_s[v] - in_s[v] > bd {
                            bd = out_s[v] - in_s[v];
                            bv = v;
                        }
                    }
                    (bv, true)
                });
                active[v] = false;
                if to_left {
                    order[left] = v as u8;
                    left += 1;
                } else {
                    right -= 1;
                    order[right] = v as u8;
                }
                for u in 0..256 {
                    if active[u] {
                        in_s[u] -= w[v * 256 + u] as i64;
                        out_s[u] -= w[u * 256 + v] as i64;
                    }
                }
            }
        } else if seed == 1 {
            let mut items: Vec<(f64, u8)> = (0..256)
                .map(|b| {
                    let o: u64 = (0..256).filter(|&c| c != b).map(|c| w[b * 256 + c]).sum();
                    let i: u64 = (0..256).filter(|&a| a != b).map(|a| w[a * 256 + b]).sum();
                    let score = if o + i == 0 {
                        0.5
                    } else {
                        o as f64 / (o + i) as f64
                    };
                    (score, b as u8)
                })
                .collect();
            items.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then(a.1.cmp(&b.1)));
            for (i, (_, b)) in items.into_iter().enumerate() {
                order[i] = b;
            }
        } else {
            for i in 0..256 {
                order[i] = i as u8;
            }
            for i in (1..256).rev() {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let j = (rng as usize) % (i + 1);
                order.swap(i, j);
            }
        }

        // Insertion local search (exact LOP hill-climb: move element v to best position p)
        // Compute delta matrix d[a][b] = w[a][b] - w[b][a]
        let mut improved = true;
        let mut passes = 0;
        while improved && passes < 40 {
            improved = false;
            passes += 1;
            for pos in 0..256 {
                let v = order[pos] as usize;
                // Moving v left or right:
                let mut best_p = pos;
                let mut best_gain = 0i64;
                // Move right: passing u means losing w[v][u] and gaining w[u][v]
                let mut g = 0i64;
                for p in (pos + 1)..256 {
                    let u = order[p] as usize;
                    g += w[u * 256 + v] as i64 - w[v * 256 + u] as i64;
                    if g > best_gain {
                        best_gain = g;
                        best_p = p;
                    }
                }
                // Move left: passing u means losing w[u][v] and gaining w[v][u]
                g = 0;
                for p in (0..pos).rev() {
                    let u = order[p] as usize;
                    g += w[v * 256 + u] as i64 - w[u * 256 + v] as i64;
                    if g > best_gain {
                        best_gain = g;
                        best_p = p;
                    }
                }
                if best_gain > 0 {
                    let val = order[pos];
                    if best_p > pos {
                        for k in pos..best_p {
                            order[k] = order[k + 1];
                        }
                    } else {
                        for k in (best_p + 1..=pos).rev() {
                            order[k] = order[k - 1];
                        }
                    }
                    order[best_p] = val;
                    improved = true;
                }
            }
        }
        let val = dag_cut_value(w, &order);
        if val > best_val {
            best_val = val;
            best_order = order;
        }
    }
    let mut rank = [0u8; 256];
    for (r, &b) in best_order.iter().enumerate() {
        rank[b as usize] = r as u8;
    }
    (best_order, rank)
}

/// Exact oracle alternating literal elimination (maximum independent set of forward-literal rows
/// along every literal chain, excluding mark). Gives the 38.1% theoretical 2-step literal ceiling.
fn oracle_alt_elim_count(st: &OpenState, lit_in_only: bool) -> u64 {
    // Build chains of eligible rows v (excl. mark) where each edge u->v is forward-literal.
    // On a chain of t consecutive deletable vertices, max independent set has size (t+1)/2;
    // on a pure literal cycle of length c (none expected with mark excluded, handle anyway), c/2.
    let m = st.m;
    let mut elig = vec![false; m];
    for v in 0..m {
        if v == st.p_kept || !st.is_fwd_lit(v) {
            continue;
        }
        if lit_in_only && !st.is_bwd_lit(v) {
            continue;
        }
        elig[v] = true;
    }
    let mut vis = vec![false; m];
    let mut removed = 0u64;
    for s in 0..m {
        if !elig[s] || vis[s] {
            continue;
        }
        // Only start at chain head (predecessor not eligible)
        let pred = st.lf_m[s] as usize;
        if elig[pred] {
            continue;
        }
        let mut len = 0u64;
        let mut cur = s;
        while elig[cur] && !vis[cur] {
            vis[cur] = true;
            len += 1;
            cur = st.psi_m[cur] as usize;
        }
        removed += (len + 1) / 2;
    }
    // Any remaining unvisited are pure eligible cycles
    for s in 0..m {
        if elig[s] && !vis[s] {
            let mut len = 0u64;
            let mut cur = s;
            while elig[cur] && !vis[cur] {
                vis[cur] = true;
                len += 1;
                cur = st.psi_m[cur] as usize;
            }
            removed += len / 2;
        }
    }
    removed
}

struct ContractStats {
    m: u64,
    m_new: u64,
    // Bytes emitted by contracted edges:
    len_hist: [u64; 18], // 1..=16, 17= >16
    max_chain_hops: u32,
    // Pull-form constructor traffic in descending-rho bucket order:
    fwd_lit_rows: u64,
    pull_gathers: u64,
    pull_lines_all: u64,     // distinct 64B lines of edges[v] gathered across eligible v
    is_del_lines_all: u64,   // distinct 64B lines of 1-bit is_del[v] across ALL fwd-lit rows (512 bits/line)
    class_lines_all: u64,    // distinct 64B lines of 1-byte class[v] across ALL fwd-lit rows (64 B/line)
    // Closure decay of contracted Psi_{S'} (only computed when compute_decay == true)
    contracted_descents: u64,
    contracted_pieces: u64,
    // Distinct composed pure-literal words of length >= 2 (len <= 16)
    distinct_short_words: u64,
    // Exactness flag
    exact_ok: bool,
    // Rows fitting in 64-bit inline packed edge: target(20b) + tag(1b) + len(3b) + bytes(<=5B = 40b)
    fits_inline5: u64,
    fits_inline4: u64,
    nonlit_surviving: u64,
    lit_surviving_len1: u64,
}

/// Single-pass descending-rho pull-form alphabet-DAG contraction with exact chain cap K
/// (max deleted rows absorbed into one edge; K = usize::MAX for unbounded).
///
/// For bounded K: when processing bucket b in descending rho order, each forward-literal
/// row u with v = Psi_m(u) checks whether v is eligible (v != mark, is_fwd_lit(v),
/// (!lit_in_only || is_bwd_lit(v)), rho[b] < rho[F(v)]) AND depth[v] < K.
/// If so, u absorbs v: target[u] = target[v], depth[u] = depth[v] + 1, deleted[v] = true!
/// Wait — CRITICAL SUBTLETY for bounded K:
/// If another row u' ALSO points to v (impossible since Psi_m is a bijection!), v has
/// unique predecessor u = LF_m(v). So `deleted[v] = true` is safe iff `depth[v] < K`
/// AND `u` itself is allowed to absorb `v` (i.e., `u` is forward-literal!).
/// When `lit_in_only == false`, `u` may be NON-literal! We handle both cleanly:
///   - `target[u]` / `hops[u]` track the resolved chain from `u`.
///   - Any row `v` that is absorbed by its unique predecessor `u` is marked `gone[v] = true`.
///   - Every surviving row `x` (`!gone[x]`) keeps `(target[x], concat word from x to target[x])`.
fn dag_contract(
    st: &OpenState,
    order: &[u8; 256],
    rho: &[u8; 256],
    lit_in_only: bool,
    max_k: usize,
    allow_selfloop_parity: bool,
    verify_starts: &[usize],
    compute_decay: bool,
    count_distinct_words: bool,
) -> ContractStats {
    let m = st.m;
    // Bucket rows of S by F-byte (since S is sorted by full_row, F-buckets are contiguous!).
    let mut b_start = [0usize; 256];
    let mut b_end = [0usize; 256];
    {
        let mut lo = 0usize;
        while lo < m {
            let c = st.f_kept[lo] as usize;
            let mut hi = lo + 1;
            while hi < m && st.f_kept[hi] as usize == c {
                hi += 1;
            }
            b_start[c] = lo;
            b_end[c] = hi;
            lo = hi;
        }
    }

    // Track resolved outgoing edge for each row k in S:
    // target[k] = row in S that k jumps to after following absorbed rows.
    // del_hops[k] = number of deleted rows absorbed on the edge k -> target[k] (0 = original edge).
    // del_eligible[k] = whether k's predecessor u = LF_m(k) is allowed to absorb k.
    let mut target = vec![0u32; m];
    let mut del_hops = vec![0u32; m];
    let mut del_eligible = vec![false; m]; // can k's predecessor absorb k? (only true if k is not mark, fwd-lit, etc.)
    let mut gone = vec![false; m];
    let mut is_del_written = vec![false; m]; // bitset equivalent for cache-line counting

    // For optional self-loop parity inside bucket b:
    let mut fwd_lit_rows = 0u64;
    let mut pull_gathers = 0u64;
    let mut pull_lines_all = 0u64;
    let mut is_del_lines_all = 0u64;
    let mut class_lines_all = 0u64;

    // Initialize targets to original psi_m
    target.copy_from_slice(&st.psi_m);

    // Sweep buckets in DESCENDING rho order: pi[255], pi[254], ..., pi[0].
    // Non-literal predecessors u are never absorbed (del_eligible[u] == false), so in
    // dag_all we resolve them cleanly right after the literal sweep once all target[v]
    // and del_eligible[v] are finalized!
    for &b_u8 in order.iter().rev() {
        let b = b_u8 as usize;
        let lo = b_start[b];
        let hi = b_end[b];
        let mut prev_pull_line = u32::MAX;
        let mut prev_del_line = u32::MAX;
        let mut prev_cls_line = u32::MAX;

        for u in lo..hi {
            if !st.is_fwd_lit(u) {
                continue;
            }

            // u is forward-literal: v = psi_m[u], and L(v) == F(u) == b.
            fwd_lit_rows += 1;
            let v = st.psi_m[u] as usize;
            let cls_line = (v as u32) >> 6;
            if cls_line != prev_cls_line {
                class_lines_all += 1;
                prev_cls_line = cls_line;
            }
            let d_line = (v as u32) >> 9;
            if d_line != prev_del_line {
                is_del_lines_all += 1;
                prev_del_line = d_line;
            }

            let fv = st.f_kept[v] as usize;
            let can_pull = del_eligible[v]
                && (rho[b] < rho[fv])
                && (del_hops[v] as usize) < max_k;
            if can_pull {
                pull_gathers += 1;
                let pl = (v as u32) >> 4;
                if pl != prev_pull_line {
                    pull_lines_all += 1;
                    prev_pull_line = pl;
                }
                target[u] = target[v];
                del_hops[u] = del_hops[v] + 1;
                gone[v] = true;
            }
            // Mark u as eligible to be absorbed by its predecessor LF_m(u)
            let u_ok = u != st.p_kept
                && (!lit_in_only || st.is_bwd_lit(u))
                && (del_hops[u] as usize) < max_k;
            if u_ok {
                del_eligible[u] = true;
                is_del_written[u] = true;
            }
        }

        // Optional: 1-step parity inside self-loop edges of bucket b (L(v) == F(v) == b).
        // Safe because we require del_eligible[v] (so v was not a forced survivor) and clear
        // del_eligible[u] (so u is guaranteed to survive), preventing any cycle collapse.
        if allow_selfloop_parity {
            for u in lo..hi {
                if !st.is_fwd_lit(u) || gone[u] {
                    continue;
                }
                let v = st.psi_m[u] as usize;
                if v == st.p_kept || !st.is_fwd_lit(v) || gone[v] || !del_eligible[v] {
                    continue;
                }
                if lit_in_only && !st.is_bwd_lit(v) {
                    continue;
                }
                if st.f_kept[v] as usize != b || (del_hops[v] as usize) >= max_k {
                    continue;
                }
                if u != v {
                    del_eligible[u] = false;
                    del_eligible[v] = false;
                    target[u] = target[v];
                    del_hops[u] = del_hops[v] + 1;
                    gone[v] = true;
                }
            }
        }
    }

    // For dag_all (!lit_in_only), non-literal predecessors u can now absorb their immediate
    // forward-literal successor v = psi_m[u] whenever v is still del_eligible and rho[L(v)] < rho[F(v)].
    // (Note: u itself is never absorbed, and Psi_m is a bijection, so v has unique predecessor u.)
    if !lit_in_only {
        let mut prev_pull_line = u32::MAX;
        let mut prev_del_line = u32::MAX;
        let mut prev_cls_line = u32::MAX;
        for u in 0..m {
            if st.is_fwd_lit(u) {
                continue;
            }
            let v = st.psi_m[u] as usize;
            let cls_line = (v as u32) >> 6;
            if cls_line != prev_cls_line {
                class_lines_all += 1;
                prev_cls_line = cls_line;
            }
            let d_line = (v as u32) >> 9;
            if d_line != prev_del_line {
                is_del_lines_all += 1;
                prev_del_line = d_line;
            }
            if del_eligible[v]
                && !gone[v]
                && rho[st.l_kept[v] as usize] < rho[st.f_kept[v] as usize]
                && (del_hops[v] as usize) < max_k
            {
                pull_gathers += 1;
                let pl = (v as u32) >> 4;
                if pl != prev_pull_line {
                    pull_lines_all += 1;
                    prev_pull_line = pl;
                }
                target[u] = target[v];
                del_hops[u] = del_hops[v] + 1;
                gone[v] = true;
            }
        }
    }

    // Collect surviving rows and verify exactness!
    let mut rho_idx = vec![u32::MAX; m];
    let mut surv = Vec::with_capacity(m);
    for k in 0..m {
        if !gone[k] {
            rho_idx[k] = surv.len() as u32;
            surv.push(k);
        }
    }
    let m_new = surv.len();
    let mut exact_ok = !gone[st.p_kept];

    // Check every surviving target is itself surviving!
    let mut max_chain_hops = 0u32;
    let mut len_hist = [0u64; 18];
    let mut distinct_words: HashSet<Vec<u8>> = HashSet::new();
    let mut fits_inline5 = 0u64;
    let mut fits_inline4 = 0u64;
    let mut nonlit_surviving = 0u64;
    let mut lit_surviving_len1 = 0u64;

    let mut psi_new = if compute_decay { vec![0u32; m_new] } else { Vec::new() };
    let mut f_new = if compute_decay { vec![0u8; m_new] } else { Vec::new() };

    for (ni, &k) in surv.iter().enumerate() {
        let tgt = target[k] as usize;
        if gone[tgt] {
            exact_ok = false;
        }
        if compute_decay {
            psi_new[ni] = rho_idx[tgt];
            f_new[ni] = st.f_kept[k];
        }
        let dh = del_hops[k];
        if dh > max_chain_hops {
            max_chain_hops = dh;
        }
        if (dh as usize) > max_k {
            exact_ok = false;
        }
        // Compute exact spelled word length for k -> tgt
        let mut wl = st.wlen[k];
        let mut x = st.psi_m[k] as usize;
        let mut steps = 0u32;
        while steps < dh {
            if !gone[x] {
                exact_ok = false;
            }
            wl += st.wlen[x];
            x = st.psi_m[x] as usize;
            steps += 1;
        }
        if x != tgt {
            exact_ok = false;
        }
        let bucket = if wl <= 16 { wl as usize } else { 17 };
        len_hist[bucket] += 1;
        if st.is_fwd_lit(k) {
            if wl == 1 {
                lit_surviving_len1 += 1;
            }
            if wl <= 5 {
                fits_inline5 += 1;
            }
            if wl <= 4 {
                fits_inline4 += 1;
            }
        } else {
            nonlit_surviving += 1;
        }
        if count_distinct_words && st.is_fwd_lit(k) && wl >= 2 && wl <= 16 {
            let mut w = Vec::with_capacity(wl as usize);
            let mut cx = k;
            for _ in 0..=dh {
                w.extend_from_slice(st.word(cx));
                cx = st.psi_m[cx] as usize;
            }
            distinct_words.insert(w);
        }
    }

    // Verify exact byte-for-byte tour on each requested start row (skipping if start was deleted)
    if exact_ok {
        for &s in verify_starts {
            if gone[s] {
                continue;
            }
            // Reference bytes
            let mut ref_bytes = Vec::with_capacity(st.n);
            let mut cur = s;
            loop {
                ref_bytes.extend_from_slice(st.word(cur));
                cur = st.psi_m[cur] as usize;
                if cur == s {
                    break;
                }
            }
            // Contracted bytes
            let mut got = Vec::with_capacity(st.n);
            let mut c = s;
            let mut hops = 0usize;
            loop {
                let dh = del_hops[c];
                let mut cx = c;
                for _ in 0..=dh {
                    got.extend_from_slice(st.word(cx));
                    cx = st.psi_m[cx] as usize;
                }
                if cx != target[c] as usize {
                    exact_ok = false;
                    break;
                }
                c = target[c] as usize;
                hops += 1;
                if c == s || hops > m_new + 1 {
                    break;
                }
            }
            if hops != m_new || got != ref_bytes {
                exact_ok = false;
            }
        }
    }

    let mut contracted_descents = 0u64;
    let mut contracted_pieces = 0u64;
    if compute_decay && m_new > 0 {
        contracted_pieces = 1;
        for i in 0..m_new - 1 {
            if psi_new[i + 1] < psi_new[i] {
                contracted_descents += 1;
            }
            if psi_new[i + 1] != psi_new[i] + 1 {
                contracted_pieces += 1;
            }
        }
    }
    let _ = f_new;

    ContractStats {
        m: m as u64,
        m_new: m_new as u64,
        len_hist,
        max_chain_hops,
        fwd_lit_rows,
        pull_gathers,
        pull_lines_all,
        is_del_lines_all,
        class_lines_all,
        contracted_descents,
        contracted_pieces,
        distinct_short_words: distinct_words.len() as u64,
        exact_ok,
        fits_inline5,
        fits_inline4,
        nonlit_surviving,
        lit_surviving_len1,
    }
}

fn load_wikidata_open_states(cache_dir: &Path, cost_tsv: &Path) -> Vec<OpenState> {
    let is_open = load_open_block_ids(cost_tsv);
    let mut states = Vec::new();
    let mut global_idx = 0usize;
    for w in 0..12 {
        let p = cache_dir.join(format!("windows/w{:02}.bin", w));
        let blocks = read_blocks_from_slice(&p, None);
        for b in &blocks {
            if global_idx < is_open.len() && is_open[global_idx] {
                states.push(build_open_state(b));
            }
            global_idx += 1;
        }
    }
    assert_eq!(global_idx, 431, "expected 431 total blocks across w00..w11");
    assert_eq!(states.len(), 233, "expected 233 Open blocks");
    states
}

fn load_distinct_open_states(path: &Path, max_blocks: usize) -> Vec<OpenState> {
    let blocks = read_blocks_from_slice(path, Some(max_blocks * 2));
    let mut states = Vec::new();
    for b in &blocks {
        if is_open_shaped(b) {
            states.push(build_open_state(b));
            if states.len() >= max_blocks {
                break;
            }
        }
    }
    states
}

fn sum_contract(states: &[OpenState], order: &[u8; 256], rho: &[u8; 256], lit_in: bool, max_k: usize, selfloop: bool, decay: bool, dist_w: bool) -> (ContractStats, usize) {
    let mut acc = ContractStats {
        m: 0, m_new: 0, len_hist: [0; 18], max_chain_hops: 0,
        fwd_lit_rows: 0, pull_gathers: 0, pull_lines_all: 0, is_del_lines_all: 0, class_lines_all: 0,
        contracted_descents: 0, contracted_pieces: 0, distinct_short_words: 0, exact_ok: true,
        fits_inline5: 0, fits_inline4: 0, nonlit_surviving: 0, lit_surviving_len1: 0,
    };
    let mut ok_blocks = 0usize;
    for st in states {
        let starts = [st.p_kept, 0, st.m / 2];
        let r = dag_contract(st, order, rho, lit_in, max_k, selfloop, &starts, decay, dist_w);
        acc.m += r.m;
        acc.m_new += r.m_new;
        for i in 0..18 { acc.len_hist[i] += r.len_hist[i]; }
        acc.max_chain_hops = acc.max_chain_hops.max(r.max_chain_hops);
        acc.fwd_lit_rows += r.fwd_lit_rows;
        acc.pull_gathers += r.pull_gathers;
        acc.pull_lines_all += r.pull_lines_all;
        acc.is_del_lines_all += r.is_del_lines_all;
        acc.class_lines_all += r.class_lines_all;
        acc.contracted_descents += r.contracted_descents;
        acc.contracted_pieces += r.contracted_pieces;
        acc.distinct_short_words += r.distinct_short_words;
        acc.exact_ok &= r.exact_ok;
        acc.fits_inline5 += r.fits_inline5;
        acc.fits_inline4 += r.fits_inline4;
        acc.nonlit_surviving += r.nonlit_surviving;
        acc.lit_surviving_len1 += r.lit_surviving_len1;
        if r.exact_ok { ok_blocks += 1; }
    }
    (acc, ok_blocks)
}

fn print_colex(label: &str, cs: &CoLexStats) {
    println!("\n=== Co-lexicographic monotonicity: {label} ===");
    println!("total_descents={} forced_boundary={} in_bucket={}", cs.total_descents, cs.forced_boundary_descents, cs.total_descents - cs.forced_boundary_descents);
    println!("colex_violations={} eq_word_desc_violations={}", cs.colex_violations, cs.eq_word_desc_violations);
    let names = ["lit-lit      ", "mixed        ", "nonlit-nonlit"];
    for k in 0..3 {
        let tot = cs.pair_counts[k][0] + cs.pair_counts[k][1];
        let d = cs.pair_counts[k][1];
        let pct = if tot == 0 { 0.0 } else { 100.0 * d as f64 / tot as f64 };
        let r = cs.desc_reason[k];
        println!(
            "  {}: total={:>10} desc={:>8} ({:5.2}%) | desc by last_diff={} earlier_rev_diff={} proper_suffix={} eq_word={}",
            names[k], tot, d, pct, r[0], r[1], r[2], r[3]
        );
    }
    let nl_tot = cs.pair_counts[2][0] + cs.pair_counts[2][1];
    println!(
        "  nonlit-nonlit share sharing last(w)={:.2}%, sharing EXACT same word w={:.2}%",
        100.0 * cs.nonlit_same_last as f64 / nl_tot.max(1) as f64,
        100.0 * cs.nonlit_eq_word as f64 / nl_tot.max(1) as f64,
    );
}

fn print_contract(label: &str, r: &ContractStats, ok_blocks: usize, total_blocks: usize) {
    let cut = 100.0 * (r.m - r.m_new) as f64 / r.m as f64;
    let m_f = r.m as f64;
    let new_bytes_6b = r.m as f64 * 6.0;
    let new_bytes_8b = r.m_new as f64 * 8.0;
    let inline5_pct = 100.0 * (r.fits_inline5 + r.nonlit_surviving) as f64 / r.m_new.max(1) as f64;
    println!(
        "{label:30} | ok={ok_blocks:>3}/{total_blocks:<3} | cut={cut:5.2}% | m'={:>9} | gathers/m={:.3} pLines/m={:.3} dLines/m={:.3} cLines/m={:.3} | maxH={:>3} | 8Bm'/6Bm={:.3} inl5={:5.1}% | desc'={:5.2}% r/p={:.2}",
        r.m_new,
        r.pull_gathers as f64 / m_f,
        r.pull_lines_all as f64 / m_f,
        r.is_del_lines_all as f64 / m_f,
        r.class_lines_all as f64 / m_f,
        r.max_chain_hops,
        new_bytes_8b / new_bytes_6b,
        inline5_pct,
        100.0 * r.contracted_descents as f64 / r.m_new.max(1) as f64,
        r.m_new as f64 / r.contracted_pieces.max(1) as f64,
    );
}

fn main() {
    let cache_dir = std::env::args().nth(1).unwrap_or_else(|| "/home/antigravity/.cache/mibz2-corpora".to_string());
    let cache_path = Path::new(&cache_dir);
    let cost_tsv = Path::new("research/cost-map/results/block-costs.tsv");

    let wd = load_wikidata_open_states(cache_path, cost_tsv);
    let half = 117;
    let train = &wd[..half];
    let test = &wd[half..];
    println!("Loaded Wikidata Open blocks: {} (train {}, held-out {})", wd.len(), train.len(), test.len());
    let c00 = load_distinct_open_states(&cache_path.join("distinct/c00.bin"), 150);
    let c07 = load_distinct_open_states(&cache_path.join("distinct/c07.bin"), 150);
    println!("Loaded distinct Open-shaped blocks: c00={}, c07={}", c00.len(), c07.len());

    // 1. Co-lexicographic theorem check
    for (name, set) in [("wikidata-233", &wd[..]), ("distinct-c00", &c00[..]), ("distinct-c07", &c07[..])] {
        let mut cs = CoLexStats::default();
        for st in set {
            check_colex(st, &mut cs);
        }
        print_colex(name, &cs);
    }

    // 2. Bigram matrices on train (0..117)
    let mut bg_all = vec![0u64; 256 * 256];
    let mut bg_litin = vec![0u64; 256 * 256];
    for st in train {
        add_bigrams(st, false, &mut bg_all);
        add_bigrams(st, true, &mut bg_litin);
    }
    let train_m: u64 = train.iter().map(|s| s.m as u64).sum();
    let self_all: u64 = (0..256).map(|b| bg_all[b * 256 + b]).sum();
    let tot_all: u64 = bg_all.iter().sum();
    let self_litin: u64 = (0..256).map(|b| bg_litin[b * 256 + b]).sum();
    let tot_litin: u64 = bg_litin.iter().sum();
    println!("\n=== Train forward-literal bigram mass (blocks 0..117, m={train_m}) ===");
    println!("all-in : total={tot_all} ({:.2}% of m), self-loops={self_all} ({:.2}% of m)", 100.0 * tot_all as f64 / train_m as f64, 100.0 * self_all as f64 / train_m as f64);
    println!("lit-in : total={tot_litin} ({:.2}% of m), self-loops={self_litin} ({:.2}% of m)", 100.0 * tot_litin as f64 / train_m as f64, 100.0 * self_litin as f64 / train_m as f64);

    // Top 20 asymmetric byte pairs in bg_all
    let mut pairs: Vec<(u64, usize, usize, u64)> = Vec::new();
    for a in 0..256 {
        for b in (a + 1)..256 {
            let ab = bg_all[a * 256 + b];
            let ba = bg_all[b * 256 + a];
            let diff = ab.abs_diff(ba);
            if diff > 0 {
                pairs.push((diff, if ab >= ba { a } else { b }, if ab >= ba { b } else { a }, ab.min(ba)));
            }
        }
    }
    pairs.sort_by(|x, y| y.0.cmp(&x.0));
    println!("Top 15 asymmetric forward-literal bigrams (a -> b vs b -> a):");
    for (diff, a, b, minor) in pairs.iter().take(15) {
        let ca = if (32..127).contains(a) { format!("'{}'", *a as u8 as char) } else { format!("0x{:02x}", a) };
        let cb = if (32..127).contains(b) { format!("'{}'", *b as u8 as char) } else { format!("0x{:02x}", b) };
        println!("  {ca:5} -> {cb:5}: diff={diff:>8} (fwd={} vs rev={minor})", diff + minor);
    }

    // Optimize static bipartition and static DAG orders on train
    let bip_cut = |w: &[u64], side: &[u8; 256]| -> u64 {
        let mut s = 0u64;
        for a in 0..256 {
            if side[a] != 1 { continue; }
            for b in 0..256 {
                if side[b] == 2 {
                    s += w[a * 256 + b];
                }
            }
        }
        s
    };
    let side_litin = best_bipartition(&bg_litin);
    let side_all = best_bipartition(&bg_all);
    let bip_litin_cut = bip_cut(&bg_litin, &side_litin);
    let bip_all_cut = bip_cut(&bg_all, &side_all);
    let (order_all, rho_all) = best_dag_order(&bg_all);
    let (order_litin, rho_litin) = best_dag_order(&bg_litin);
    let dag_all_cut = dag_cut_value(&bg_all, &order_all);
    let dag_litin_cut = dag_cut_value(&bg_litin, &order_litin);
    println!("\n=== Train cut comparison ===");
    println!("bipartite1 (lit-in): {:.2}% of m", 100.0 * bip_litin_cut as f64 / train_m as f64);
    println!("bipartite1 (all-in): {:.2}% of m", 100.0 * bip_all_cut as f64 / train_m as f64);
    println!("dagOrder   (lit-in): {:.2}% of m  (of {:.2}% non-self-loop)", 100.0 * dag_litin_cut as f64 / train_m as f64, 100.0 * (tot_litin - self_litin) as f64 / train_m as f64);
    println!("dagOrder   (all-in): {:.2}% of m  (of {:.2}% non-self-loop)", 100.0 * dag_all_cut as f64 / train_m as f64, 100.0 * (tot_all - self_all) as f64 / train_m as f64);
    println!("non-self-loop forward share captured by static pi: all-in {:.2}%, lit-in {:.2}%",
        100.0 * dag_all_cut as f64 / (tot_all - self_all) as f64,
        100.0 * dag_litin_cut as f64 / (tot_litin - self_litin) as f64);

    // Baselines: oracleAltElim and per-block bipartite1 / dag_all
    for (name, set) in [("wikidata-train", train), ("wikidata-held ", test), ("distinct-c00  ", &c00[..]), ("distinct-c07  ", &c07[..])] {
        let m_tot: u64 = set.iter().map(|s| s.m as u64).sum();
        let oa_all: u64 = set.iter().map(|s| oracle_alt_elim_count(s, false)).sum();
        let oa_lit: u64 = set.iter().map(|s| oracle_alt_elim_count(s, true)).sum();
        let mut bg = vec![0u64; 256 * 256];
        let mut bgl = vec![0u64; 256 * 256];
        for st in set { add_bigrams(st, false, &mut bg); add_bigrams(st, true, &mut bgl); }
        let lit_frac: u64 = bg.iter().sum();
        let self_frac: u64 = (0..256).map(|b| bg[b * 256 + b]).sum();
        let bip_l = bip_cut(&bgl, &side_litin);
        let bip_a = bip_cut(&bg, &side_all);
        let dag_l = dag_cut_value(&bgl, &order_litin);
        let dag_a = dag_cut_value(&bg, &order_all);
        println!(
            "{name}: m={m_tot:>9} fwdLit={:5.2}% self={:4.2}% | bip_lit={:5.2}% bip_all={:5.2}% | oracleAlt_lit={:5.2}% oracleAlt_all={:5.2}% | static_dag_lit={:5.2}% static_dag_all={:5.2}%",
            100.0 * lit_frac as f64 / m_tot as f64,
            100.0 * self_frac as f64 / m_tot as f64,
            100.0 * bip_l as f64 / m_tot as f64,
            100.0 * bip_a as f64 / m_tot as f64,
            100.0 * oa_lit as f64 / m_tot as f64,
            100.0 * oa_all as f64 / m_tot as f64,
            100.0 * dag_l as f64 / m_tot as f64,
            100.0 * dag_a as f64 / m_tot as f64,
        );
    }

    // 3. Per-block oracle DAG vs static DAG on held-out + distinct (first 40 blocks each)
    {
        let mut s_cut = 0u64;
        let mut p_cut = 0u64;
        let mut m_s = 0u64;
        for st in test {
            let mut bg = vec![0u64; 256 * 256];
            add_bigrams(st, false, &mut bg);
            let (po, _) = best_dag_order(&bg);
            s_cut += dag_cut_value(&bg, &order_all);
            p_cut += dag_cut_value(&bg, &po);
            m_s += st.m as u64;
        }
        println!("\nPer-block vs static DAG (held-out 116 blocks, dag_all): static={:.2}% vs per-block={:.2}% (gap={:+.2} pp)",
            100.0 * s_cut as f64 / m_s as f64, 100.0 * p_cut as f64 / m_s as f64, 100.0 * (p_cut as f64 - s_cut as f64) / m_s as f64);
    }

    // 4. Exact contraction sweep across chain cap K in {1, 2, 3, 4, 7, 15, inf}
    for (set_name, set) in [("wikidata-held-116", test), ("distinct-c00", &c00[..]), ("distinct-c07", &c07[..])] {
        println!("\n=== Exact contraction sweep: {set_name} ({} blocks) ===", set.len());
        for &k_cap in &[1usize, 2, 3, 4, 7, 15, usize::MAX] {
            let ks = if k_cap == usize::MAX { "inf".to_string() } else { k_cap.to_string() };
            let (ra, oka) = sum_contract(set, &order_all, &rho_all, false, k_cap, false, true, false);
            print_contract(&format!("dag_all K={ks}"), &ra, oka, set.len());
            let (rl, okl) = sum_contract(set, &order_litin, &rho_litin, true, k_cap, false, true, false);
            print_contract(&format!("dag_lit K={ks}"), &rl, okl, set.len());
        }
        let (rs, oks) = sum_contract(set, &order_all, &rho_all, false, usize::MAX, true, true, false);
        print_contract("dag_all+self K=inf", &rs, oks, set.len());
    }

    // 5. Detailed word-length histogram and distinct words on held-out 116 (dag_all K=inf & dag_lit K=inf)
    for (label, ord, rho, lit_in) in [
        ("held-out dag_all K=inf", &order_all, &rho_all, false),
        ("held-out dag_lit K=inf", &order_litin, &rho_litin, true),
        ("held-out dag_lit K=3  ", &order_litin, &rho_litin, true),
    ] {
        let kcap = if label.contains("K=3") { 3 } else { usize::MAX };
        let (r, _) = sum_contract(test, ord, rho, lit_in, kcap, false, false, true);
        println!("\n=== Word length histogram & distinct short words: {label} (m'={}) ===", r.m_new);
        let mut cum = 0u64;
        for i in 1..=16 {
            cum += r.len_hist[i];
            if r.len_hist[i] > 0 {
                println!("  len={i:>2}: {:>8} ({:5.2}% of m', cum {:5.2}%)", r.len_hist[i], 100.0 * r.len_hist[i] as f64 / r.m_new as f64, 100.0 * cum as f64 / r.m_new as f64);
            }
        }
        println!("  len>16: {:>8} ({:5.2}% of m')", r.len_hist[17], 100.0 * r.len_hist[17] as f64 / r.m_new as f64);
        println!("  distinct pure-literal composed words (2..=16 B) summed over {} blocks: {} ({:.1}/block)", test.len(), r.distinct_short_words, r.distinct_short_words as f64 / test.len() as f64);
        println!("  surviving breakdown: nonlit={} ({:.2}%), lit_len1={} ({:.2}%), lit_composed={} ({:.2}%)",
            r.nonlit_surviving, 100.0 * r.nonlit_surviving as f64 / r.m_new as f64,
            r.lit_surviving_len1, 100.0 * r.lit_surviving_len1 as f64 / r.m_new as f64,
            r.m_new - r.nonlit_surviving - r.lit_surviving_len1, 100.0 * (r.m_new - r.nonlit_surviving - r.lit_surviving_len1) as f64 / r.m_new as f64);
    }

    // Save learned static order pi for reproducibility
    let mut s = String::from("# rank\tbyte_all\tbyte_litin\n");
    for r in 0..256 {
        s.push_str(&format!("{r}\t{}\t{}\n", order_all[r], order_litin[r]));
    }
    std::fs::write("research/permutation-product-probes/alphabet-dag-literal-contraction/order-frozen.tsv", s).unwrap();
    println!("\nSaved order-frozen.tsv");
}
