#![forbid(unsafe_code)]
//! Two-strand (S_lit / S_nl) and terminating-L-rank (D2) algebra census of Psi_m.
//!
//! Computes on exact Open ground truth (maximal L-runs width <= 16 + orig_ptr):
//! 1. Exact FlatQ_lit bijection check: S_lit ∩ F^-1(a) <-> S_bl ∩ L^-1(a)
//! 2. Equal-Word Monotonicity verification for Psi_m^t, t in {1, 2, 4, 8} (0 violations)
//! 3. Exact descent decomposition of Psi_m^t (t=1,2,4,8) and LF_m, plus D1 vs D2 pieces
//! 4. Exact non-literal quotient Psi_{S_nl}: m_nl, L2 footprint, literal-chain length hist,
//!    distinct return words & dict bytes, D1/D2 pieces, descents, byte-exact tour check
//! 5. Band-space literal composition (D2_word bands): target-band fan-out, zero-split hits,
//!    D1-subrun fragmentation, rows_eliminated / new_bands
//! 6. Two-strand cache/footprint metrics (256 KiB 4-way L2) + S_bnl run counts
//!
//! Supports:
//!   wikidata <corpus.bz2> [block-costs.tsv]
//!   distinct <c00.bin> [c01.bin ...]   (filters Open-shaped blocks: n/m >= 4.0)

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashSet;
use std::path::Path;

const PROD_LIMIT: u32 = 16;

struct BlockRaw {
    id: usize,
    l: Vec<u8>,
    counts: [u32; 256],
    n: usize,
    p: u32,
}

struct OpenState {
    m: usize,
    n: usize,
    start_k: usize,
    psi_m: Vec<u32>,
    lf_m: Vec<u32>,
    f_s: Vec<u8>,
    l_s: Vec<u8>,
    is_lit: Vec<bool>,
    is_bnl: Vec<bool>,
    wlen: Vec<u32>,
    word_off: Vec<u32>,
    word_bytes: Vec<u8>,
    q_of: Vec<u32>,     // rank of y in L_S^{-1}(L_S[y])
    flatq_off: [u32; 257],
    flatq: Vec<u32>,    // rows y grouped by L_S[y], increasing
    f_bucket_off: [u32; 257],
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

fn fnv1a_word(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fnv1a_update(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn build_open_state(b: &BlockRaw) -> Option<OpenState> {
    let n = b.n;
    if n == 0 {
        return None;
    }
    // Check Open-shaped: first build kept mask without building full psi if not Open
    let mut is_kept = vec![false; n];
    let mut i = 0usize;
    let mut m_est = 0usize;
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
            m_est += j - i;
        }
        i = j;
    }
    let p = b.p as usize;
    if p >= n {
        return None;
    }
    if !is_kept[p] {
        is_kept[p] = true;
        m_est += 1;
    }
    if m_est == 0 {
        return None;
    }

    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += b.counts[c];
    }
    assert_eq!(acc as usize, n);
    let mut psi = vec![0u32; n];
    for (pos, &sym) in b.l.iter().enumerate() {
        let idx = base[sym as usize] as usize;
        base[sym as usize] += 1;
        psi[idx] = pos as u32;
    }

    let mut f_end = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        sum += b.counts[c];
        f_end[c] = sum;
    }
    let mut row_to_k = vec![u32::MAX; n];
    let mut full_row = Vec::with_capacity(m_est);
    let mut f_s = Vec::with_capacity(m_est);
    let mut l_s = Vec::with_capacity(m_est);
    let mut f_bucket_cnt = [0u32; 256];
    let mut l_bucket_cnt = [0u32; 256];
    let mut cur_c = 0usize;
    for r in 0..n {
        while (r as u32) >= f_end[cur_c] {
            cur_c += 1;
        }
        if is_kept[r] {
            let k = full_row.len() as u32;
            row_to_k[r] = k;
            full_row.push(r as u32);
            let fc = cur_c as u8;
            let lc = b.l[r];
            f_s.push(fc);
            l_s.push(lc);
            f_bucket_cnt[fc as usize] += 1;
            l_bucket_cnt[lc as usize] += 1;
        }
    }
    let m = full_row.len();
    assert_eq!(m, m_est);
    let start_k = row_to_k[p] as usize;

    let mut f_bucket_off = [0u32; 257];
    let mut flatq_off = [0u32; 257];
    for c in 0..256 {
        f_bucket_off[c + 1] = f_bucket_off[c] + f_bucket_cnt[c];
        flatq_off[c + 1] = flatq_off[c] + l_bucket_cnt[c];
    }
    let mut q_of = vec![0u32; m];
    let mut flatq = vec![0u32; m];
    let mut l_cur = [0u32; 256];
    for y in 0..m {
        let lb = l_s[y] as usize;
        let q = l_cur[lb];
        q_of[y] = q;
        flatq[(flatq_off[lb] + q) as usize] = y as u32;
        l_cur[lb] = q + 1;
    }

    let mut psi_m = vec![0u32; m];
    let mut lf_m = vec![0u32; m];
    let mut is_lit = vec![false; m];
    let mut is_bnl = vec![false; m];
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
        let tgt = row_to_k[r as usize];
        psi_m[k] = tgt;
        lf_m[tgt as usize] = k as u32;
        wlen[k] = steps;
        let lit = steps == 1;
        is_lit[k] = lit;
        if !lit {
            is_bnl[tgt as usize] = true;
        }
    }
    word_off[m] = word_bytes.len() as u32;

    // Exact invariants
    assert_eq!(word_bytes.len(), n, "sum(wlen) != n");
    for k in 0..m {
        let wo = word_off[k] as usize;
        let we = word_off[k + 1] as usize;
        assert_eq!(word_bytes[wo], f_s[k]);
        assert_eq!(word_bytes[we - 1], l_s[psi_m[k] as usize]);
    }

    // Verify exact FlatQ_lit bijection: S_lit ∩ F^-1(a) <-> S_bl ∩ L^-1(a)
    let mut fq_lit_pos = [0u32; 256];
    let mut fq_lit_end = [0u32; 256];
    // Walk through flatq sequentially per bucket
    for a in 0..256 {
        fq_lit_pos[a] = flatq_off[a];
        fq_lit_end[a] = flatq_off[a + 1];
    }
    for k in 0..m {
        if is_lit[k] {
            let a = f_s[k] as usize;
            let mut pos = fq_lit_pos[a] as usize;
            while is_bnl[flatq[pos] as usize] {
                pos += 1;
            }
            assert_eq!(flatq[pos], psi_m[k], "FlatQ_lit bijection mismatch");
            fq_lit_pos[a] = (pos + 1) as u32;
        }
    }
    for a in 0..256 {
        let mut pos = fq_lit_pos[a] as usize;
        while pos < fq_lit_end[a] as usize {
            assert!(is_bnl[flatq[pos] as usize], "unmatched S_bl row in FlatQ");
            pos += 1;
        }
    }

    // Single cycle check
    let mut cur = start_k;
    let mut seen_hops = 0usize;
    loop {
        cur = psi_m[cur] as usize;
        seen_hops += 1;
        if cur == start_k {
            break;
        }
        assert!(seen_hops <= m);
    }
    if seen_hops != m {
        // Multi-cycle block (rare periodic block); skip for single-cycle aggregates
        return None;
    }

    Some(OpenState {
        m,
        n,
        start_k,
        psi_m,
        lf_m,
        f_s,
        l_s,
        is_lit,
        is_bnl,
        wlen,
        word_off,
        word_bytes,
        q_of,
        flatq_off,
        flatq,
        f_bucket_off,
    })
}

#[derive(Default)]
struct PowerStats {
    rows: u64,
    descents: u64,
    forced_desc: u64,
    unforced_desc: u64,
    d1_pieces: u64,
    d2_pieces: u64,
    d2_word_pieces: u64,
    eq_word_pairs: u64,
    eq_word_violations: u64,
    // Breakdown of ALL descents:
    d_same_f_both_lit: u64,     // at t=1 must be 0; at t>1 diverged at step >= 1
    d_same_f_mixed: u64,        // at step 0: one lit, one nl
    d_same_f_both_nl_same_l: u64,
    d_same_f_both_nl_diff_l: u64,
    // First divergence step among unforced descents (t=1..8):
    // 0 = step 0 (mixed lit/nl or both nl diff word)
    // 1..7 = diverged at step s (previously identical word prefix!)
    first_div_step: [u64; 8],
    // Among unforced descents at t>=2, did the pair cross an F-bucket at the divergence step?
    div_crossed_f: u64,
    div_same_f_mixed: u64,
    div_same_f_both_nl: u64,
    // Same-bucket adjacent pairs and descents at t=1 by (lit[k], lit[k+1]) and word eq
    pair_00_same_w: u64,
    pair_00_diff_w_same_l: u64,
    pair_00_diff_l: u64,
    desc_00_same_w: u64,
    desc_00_diff_w_same_l: u64,
    desc_00_diff_l: u64,
    // Literal-pair D1 vs D2 contiguity at t=1
    lit_pairs_adj: u64,
    lit_pairs_d2_contig: u64,
    lit_pairs_d1_contig: u64,
}

#[derive(Default)]
struct Band {
    dst: u32,
    span: u32,
    l_byte: u8,
    q_start: u32,
    is_lit: bool,
    word_hash: u64,
    word_len: u32,
}

#[derive(Default)]
struct BandCompStats {
    lit_bands: u64,
    lit_rows: u64,
    nl_bands: u64,
    nl_rows: u64,
    // For each literal band B hitting target D2_word bands B':
    zero_split_bands: u64,      // hits exactly 1 target band B'
    zero_split_rows: u64,
    zero_split_d1_bands: u64,   // hits 1 target band AND is D1-contiguous!
    zero_split_d1_rows: u64,
    zero_split_to_lit_bands: u64,
    zero_split_to_lit_rows: u64,
    zero_split_to_nl_bands: u64,
    zero_split_to_nl_rows: u64,
    total_hit_target_bands: u64, // sum of distinct target bands intersected by each lit band
    total_d1_subruns: u64,       // sum of D1-contiguous sub-runs inside lit bands
    total_d1_band_pieces: u64,   // sum of (D1 sub-run ∩ target band) pieces
    total_d1_band_pieces_to_lit: u64,
    total_d1_band_pieces_to_nl: u64,
    lit_rows_to_lit: u64,
    lit_rows_to_nl: u64,
    // D1-contiguous lit bands where span >= 2
    d1_lit_bands_ge2: u64,
    d1_lit_rows_ge2: u64,
    // Bands whose D2 target starts/ends at flatq with <= 1 split
    hit_hist: [u64; 7], // 1, 2, 3, 4, 5..8, 9..16, >16
    // D2_word bands with span >= 16 (lit vs nl)
    lit_span_hist: [u64; 7],
    // Same-bucket uncoalesced literal band splits (shipped-style: split at every S_bnl)
    // vs D2_word (only split when q jumps)
    lit_band_d1_breaks: u64,
    // Exact 1-step band-space composition: replace ALL lit rows that sit inside
    // a D1-subrun of length >= 2 targeting a SINGLE band?
    elim_d1_len_ge2_rows: u64,
    elim_d1_len_ge2_pieces: u64,
    elim_d1_len_ge1_pieces: u64,
    // A/B-independent upper bound: split lit bands into D1∩target pieces where
    // source is lit and target is lit (no double-delete if we just count single-shot)
    // Check: if a lit band of length w is D1-contiguous inside target B',
    // does it STILL have a D2-contiguous target in B'??
    // (YES iff B' itself is D1-contiguous on those rows!)
    lit_to_lit_d1_both_pieces: u64,
    lit_to_lit_d1_both_rows: u64,
    lit_to_lit_d1_both_ge2_pieces: u64,
    lit_to_lit_d1_both_ge2_rows: u64,
}

#[derive(Default)]
struct QuotientStats {
    blocks: u64,
    m_total: u64,
    m_nl_total: u64,
    n_total: u64,
    nl_blocks_fit_l2: u64,      // 4 * m_nl <= 256 KiB
    edges_blocks_fit_l2: u64,   // 4 * m <= 256 KiB
    flatq_blocks_fit_l2: u64,   // 2 * m <= 256 KiB
    open_dist_words: u64,
    open_word_bytes: u64,
    nl_dist_words: u64,
    nl_word_bytes: u64,
    nl_chain_hist: [u64; 9],    // 0, 1, 2, 3, 4, 5..8, 9..16, 17..32, >32
    nl_chain_len_sum: u64,
    nl_chain_max: u64,
    nl_unique_chains: u64,
    nl_total_chains: u64,
    nl_descents: u64,
    nl_d1_pieces: u64,
    nl_d2_pieces: u64,
    nl_d2_word_pieces: u64,
    // BNL runs in FlatQ
    bnl_total: u64,
    bnl_runs: u64,
    // Byte-exact tour checks
    exact_ok: u64,
    // L2 cache simulation (256 KiB, 4-way, 64 B lines)
    edges_l2_hits: u64,
    edges_l2_accesses: u64,
    nl_l2_hits: u64,
    nl_l2_accesses: u64,
    flatq_l2_hits: u64,
    flatq_l2_accesses: u64,
}

struct LruCache {
    sets: usize,
    ways: usize,
    tags: Vec<u32>,
}

impl LruCache {
    fn new(bytes: usize, ways: usize) -> Self {
        let lines = bytes / 64;
        let sets = lines / ways;
        assert!(sets.is_power_of_two());
        Self {
            sets,
            ways,
            tags: vec![u32::MAX; sets * ways],
        }
    }
    fn reset(&mut self) {
        self.tags.fill(u32::MAX);
    }
    #[inline(always)]
    fn access(&mut self, line: u32) -> bool {
        let set = (line as usize) & (self.sets - 1);
        let tag = line / (self.sets as u32);
        let base = set * self.ways;
        for i in 0..self.ways {
            if self.tags[base + i] == tag {
                for j in (1..=i).rev() {
                    self.tags[base + j] = self.tags[base + j - 1];
                }
                self.tags[base] = tag;
                return true;
            }
        }
        for j in (1..self.ways).rev() {
            self.tags[base + j] = self.tags[base + j - 1];
        }
        self.tags[base] = tag;
        false
    }
}

fn word_slice<'a>(st: &'a OpenState, k: usize) -> &'a [u8] {
    &st.word_bytes[st.word_off[k] as usize..st.word_off[k + 1] as usize]
}

fn words_eq_t(st: &OpenState, t: usize, mut a: usize, mut b: usize) -> bool {
    let mut ai = 0usize;
    let mut bi = 0usize;
    let mut ta = 0usize;
    let mut tb = 0usize;
    let mut wa = word_slice(st, a);
    let mut wb = word_slice(st, b);
    loop {
        while ai == wa.len() {
            ta += 1;
            if ta == t {
                break;
            }
            a = st.psi_m[a] as usize;
            wa = word_slice(st, a);
            ai = 0;
        }
        while bi == wb.len() {
            tb += 1;
            if tb == t {
                break;
            }
            b = st.psi_m[b] as usize;
            wb = word_slice(st, b);
            bi = 0;
        }
        if ta == t && tb == t {
            return true;
        }
        if ta == t || tb == t {
            return false;
        }
        if wa[ai] != wb[bi] {
            return false;
        }
        ai += 1;
        bi += 1;
    }
}

fn first_divergence_step(st: &OpenState, t: usize, mut a: usize, mut b: usize) -> (usize, u8) {
    // Returns (step s in 0..t, kind: 0=diff_F, 1=same_F_mixed, 2=same_F_both_nl)
    for s in 0..t {
        if st.f_s[a] != st.f_s[b] {
            return (s, 0);
        }
        if st.is_lit[a] != st.is_lit[b] {
            return (s, 1);
        }
        if !st.is_lit[a] && !st.is_lit[b] {
            if word_slice(st, a) != word_slice(st, b) {
                return (s, 2);
            }
        }
        a = st.psi_m[a] as usize;
        b = st.psi_m[b] as usize;
    }
    (t, 255)
}

fn analyze_power(
    st: &OpenState,
    t: usize,
    perm: &[u32],
    wlen_t: &[u32],
    whash_t: &[u64],
    out: &mut PowerStats,
) {
    let m = st.m;
    out.rows += m as u64;
    out.d1_pieces += 1;
    out.d2_pieces += 1;
    out.d2_word_pieces += 1;
    for k in 0..m - 1 {
        let p0 = perm[k] as usize;
        let p1 = perm[k + 1] as usize;
        let l0 = st.l_s[p0];
        let l1 = st.l_s[p1];
        let q0 = st.q_of[p0];
        let q1 = st.q_of[p1];
        let same_d2 = l0 == l1 && q1 == q0 + 1;
        let same_d1 = p1 == p0 + 1;
        let same_w = wlen_t[k] == wlen_t[k + 1]
            && whash_t[k] == whash_t[k + 1]
            && (if t <= 8 { words_eq_t(st, t, k, k + 1) } else { true });
        if !same_d1 {
            out.d1_pieces += 1;
        }
        if !same_d2 {
            out.d2_pieces += 1;
            out.d2_word_pieces += 1;
        } else if !same_w {
            out.d2_word_pieces += 1;
        }
        if same_w {
            out.eq_word_pairs += 1;
            if p1 <= p0 {
                out.eq_word_violations += 1;
            }
        }
        if p1 < p0 {
            out.descents += 1;
            if st.f_s[k] != st.f_s[k + 1] {
                out.forced_desc += 1;
            } else {
                out.unforced_desc += 1;
                if st.is_lit[k] && st.is_lit[k + 1] {
                    out.d_same_f_both_lit += 1;
                } else if st.is_lit[k] != st.is_lit[k + 1] {
                    out.d_same_f_mixed += 1;
                } else if l0 == l1 {
                    out.d_same_f_both_nl_same_l += 1;
                } else {
                    out.d_same_f_both_nl_diff_l += 1;
                }
                if t <= 8 {
                    let (ds, dk) = first_divergence_step(st, t, k, k + 1);
                    if ds < 8 {
                        out.first_div_step[ds] += 1;
                    }
                    match dk {
                        0 => out.div_crossed_f += 1,
                        1 => out.div_same_f_mixed += 1,
                        2 => out.div_same_f_both_nl += 1,
                        _ => {}
                    }
                }
            }
        }
        if t == 1 && st.f_s[k] == st.f_s[k + 1] {
            if st.is_lit[k] && st.is_lit[k + 1] {
                out.lit_pairs_adj += 1;
                if same_d2 {
                    out.lit_pairs_d2_contig += 1;
                }
                if same_d1 {
                    out.lit_pairs_d1_contig += 1;
                }
            } else if !st.is_lit[k] && !st.is_lit[k + 1] {
                if same_w {
                    out.pair_00_same_w += 1;
                    if p1 < p0 { out.desc_00_same_w += 1; }
                } else if l0 == l1 {
                    out.pair_00_diff_w_same_l += 1;
                    if p1 < p0 { out.desc_00_diff_w_same_l += 1; }
                } else {
                    out.pair_00_diff_l += 1;
                    if p1 < p0 { out.desc_00_diff_l += 1; }
                }
            }
        }
    }
}

fn build_d2_word_bands(st: &OpenState) -> Vec<Band> {
    let m = st.m;
    let mut bands = Vec::new();
    let mut k = 0usize;
    while k < m {
        let p0 = st.psi_m[k] as usize;
        let lb = st.l_s[p0];
        let q0 = st.q_of[p0];
        let lit = st.is_lit[k];
        let w0 = word_slice(st, k);
        let h0 = fnv1a_word(w0);
        let wl0 = w0.len() as u32;
        let mut end = k + 1;
        while end < m {
            let pe = st.psi_m[end] as usize;
            if st.l_s[pe] != lb
                || st.q_of[pe] != q0 + (end - k) as u32
                || st.is_lit[end] != lit
                || st.wlen[end] != wl0
            {
                break;
            }
            if !lit && word_slice(st, end) != w0 {
                break;
            }
            if lit && st.f_s[end] != lb {
                break;
            }
            end += 1;
        }
        bands.push(Band {
            dst: k as u32,
            span: (end - k) as u32,
            l_byte: lb,
            q_start: q0,
            is_lit: lit,
            word_hash: h0,
            word_len: wl0,
        });
        k = end;
    }
    bands
}

fn span_bucket(s: usize) -> usize {
    match s {
        1 => 0,
        2 => 1,
        3 => 2,
        4 => 3,
        5..=8 => 4,
        9..=16 => 5,
        _ => 6,
    }
}

fn analyze_band_comp(st: &OpenState, bands: &[Band], out: &mut BandCompStats) {
    let m = st.m;
    // Map row y -> band index
    let mut row_to_band = vec![0u32; m];
    for (bi, b) in bands.iter().enumerate() {
        for r in b.dst as usize..(b.dst + b.span) as usize {
            row_to_band[r] = bi as u32;
        }
    }
    for b in bands {
        if !b.is_lit {
            out.nl_bands += 1;
            out.nl_rows += b.span as u64;
            continue;
        }
        let w = b.span as usize;
        out.lit_bands += 1;
        out.lit_rows += w as u64;
        out.lit_span_hist[span_bucket(w)] += 1;

        let d0 = b.dst as usize;
        let mut hit_bands = 0usize;
        let mut prev_bi = u32::MAX;
        let mut d1_subruns = 1usize;
        let mut d1_band_pieces = 0usize;
        let mut cur_piece_start = 0usize;
        let mut cur_piece_bi = row_to_band[st.psi_m[d0] as usize];
        let mut all_d1 = true;

        for i in 0..w {
            let y = st.psi_m[d0 + i] as usize;
            let bi = row_to_band[y];
            if bands[bi as usize].is_lit {
                out.lit_rows_to_lit += 1;
            } else {
                out.lit_rows_to_nl += 1;
            }
            if bi != prev_bi {
                hit_bands += 1;
                prev_bi = bi;
            }
            let d1_break = i > 0 && y != st.psi_m[d0 + i - 1] as usize + 1;
            if d1_break {
                all_d1 = false;
                d1_subruns += 1;
                out.lit_band_d1_breaks += 1;
            }
            if i > 0 && (d1_break || bi != cur_piece_bi) {
                let plen = i - cur_piece_start;
                d1_band_pieces += 1;
                let tgt_is_lit = bands[cur_piece_bi as usize].is_lit;
                if tgt_is_lit {
                    out.total_d1_band_pieces_to_lit += 1;
                } else {
                    out.total_d1_band_pieces_to_nl += 1;
                }
                if plen >= 2 {
                    out.elim_d1_len_ge2_rows += plen as u64;
                    out.elim_d1_len_ge2_pieces += 1;
                }
                out.elim_d1_len_ge1_pieces += 1;
                // Check if target sub-slice inside cur_piece_bi is ALSO D1-contiguous!
                if tgt_is_lit {
                    let mut both_d1 = true;
                    let y_start = st.psi_m[d0 + cur_piece_start] as usize;
                    for j in 1..plen {
                        if st.psi_m[y_start + j] != st.psi_m[y_start + j - 1] + 1 {
                            both_d1 = false;
                            break;
                        }
                    }
                    if both_d1 {
                        out.lit_to_lit_d1_both_pieces += 1;
                        out.lit_to_lit_d1_both_rows += plen as u64;
                        if plen >= 2 {
                            out.lit_to_lit_d1_both_ge2_pieces += 1;
                            out.lit_to_lit_d1_both_ge2_rows += plen as u64;
                        }
                    }
                }
                cur_piece_start = i;
                cur_piece_bi = bi;
            }
        }
        // Flush final piece
        {
            let plen = w - cur_piece_start;
            d1_band_pieces += 1;
            let tgt_is_lit = bands[cur_piece_bi as usize].is_lit;
            if tgt_is_lit {
                out.total_d1_band_pieces_to_lit += 1;
            } else {
                out.total_d1_band_pieces_to_nl += 1;
            }
            if plen >= 2 {
                out.elim_d1_len_ge2_rows += plen as u64;
                out.elim_d1_len_ge2_pieces += 1;
            }
            out.elim_d1_len_ge1_pieces += 1;
            if tgt_is_lit {
                let mut both_d1 = true;
                let y_start = st.psi_m[d0 + cur_piece_start] as usize;
                for j in 1..plen {
                    if st.psi_m[y_start + j] != st.psi_m[y_start + j - 1] + 1 {
                        both_d1 = false;
                        break;
                    }
                }
                if both_d1 {
                    out.lit_to_lit_d1_both_pieces += 1;
                    out.lit_to_lit_d1_both_rows += plen as u64;
                    if plen >= 2 {
                        out.lit_to_lit_d1_both_ge2_pieces += 1;
                        out.lit_to_lit_d1_both_ge2_rows += plen as u64;
                    }
                }
            }
        }

        out.total_hit_target_bands += hit_bands as u64;
        out.total_d1_subruns += d1_subruns as u64;
        out.total_d1_band_pieces += d1_band_pieces as u64;
        out.hit_hist[span_bucket(hit_bands)] += 1;
        if all_d1 && w >= 2 {
            out.d1_lit_bands_ge2 += 1;
            out.d1_lit_rows_ge2 += w as u64;
        }
        if hit_bands == 1 {
            out.zero_split_bands += 1;
            out.zero_split_rows += w as u64;
            let tgt_is_lit = bands[prev_bi as usize].is_lit;
            if tgt_is_lit {
                out.zero_split_to_lit_bands += 1;
                out.zero_split_to_lit_rows += w as u64;
            } else {
                out.zero_split_to_nl_bands += 1;
                out.zero_split_to_nl_rows += w as u64;
            }
            if all_d1 {
                out.zero_split_d1_bands += 1;
                out.zero_split_d1_rows += w as u64;
            }
        }
    }
}

fn chain_bucket(c: usize) -> usize {
    match c {
        0 => 0,
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5..=8 => 5,
        9..=16 => 6,
        17..=32 => 7,
        _ => 8,
    }
}

fn analyze_quotient(st: &OpenState, out: &mut QuotientStats, l2: &mut LruCache) {
    let m = st.m;
    let n = st.n;
    out.blocks += 1;
    out.m_total += m as u64;
    out.n_total += n as u64;
    if 4 * m <= 256 * 1024 {
        out.edges_blocks_fit_l2 += 1;
    }
    if 2 * m <= 256 * 1024 {
        out.flatq_blocks_fit_l2 += 1;
    }

    // Open distinct words
    let mut open_words: HashSet<Vec<u8>> = HashSet::new();
    for k in 0..m {
        open_words.insert(word_slice(st, k).to_vec());
    }
    out.open_dist_words += open_words.len() as u64;
    out.open_word_bytes += open_words.iter().map(|w| w.len() as u64).sum::<u64>();

    // BNL runs in FlatQ
    for a in 0..256 {
        let s = st.flatq_off[a] as usize;
        let e = st.flatq_off[a + 1] as usize;
        let mut prev_bnl = false;
        for pos in s..e {
            let y = st.flatq[pos] as usize;
            if st.is_bnl[y] {
                out.bnl_total += 1;
                if !prev_bnl {
                    out.bnl_runs += 1;
                }
                prev_bnl = true;
            } else {
                prev_bnl = false;
            }
        }
    }

    // Build S_nl nodes (include start_k even if start_k is lit so quotient is exact!)
    let mut nl_nodes = Vec::new();
    let mut k_to_nl = vec![u32::MAX; m];
    for k in 0..m {
        if !st.is_lit[k] || k == st.start_k {
            k_to_nl[k] = nl_nodes.len() as u32;
            nl_nodes.push(k as u32);
        }
    }
    let m_nl = nl_nodes.len();
    out.m_nl_total += m_nl as u64;
    if 4 * m_nl <= 256 * 1024 {
        out.nl_blocks_fit_l2 += 1;
    }

    let mut q_psi = vec![0u32; m_nl];
    let mut q_l_byte = vec![0u8; m_nl];
    let mut nl_words: HashSet<Vec<u8>> = HashSet::new();
    let mut nl_chains: HashSet<Vec<u8>> = HashSet::new();
    let mut tmp_w = Vec::new();
    let mut tmp_c = Vec::new();

    for (i, &k0_u) in nl_nodes.iter().enumerate() {
        let k0 = k0_u as usize;
        tmp_w.clear();
        tmp_c.clear();
        tmp_w.extend_from_slice(word_slice(st, k0));
        let mut cur = st.psi_m[k0] as usize;
        let mut chain_len = 0usize;
        while k_to_nl[cur] == u32::MAX {
            tmp_w.extend_from_slice(word_slice(st, cur));
            tmp_c.push(st.f_s[cur]);
            cur = st.psi_m[cur] as usize;
            chain_len += 1;
        }
        let tgt = k_to_nl[cur];
        q_psi[i] = tgt;
        q_l_byte[tgt as usize] = st.l_s[cur];
        out.nl_chain_hist[chain_bucket(chain_len)] += 1;
        out.nl_chain_len_sum += chain_len as u64;
        if chain_len as u64 > out.nl_chain_max {
            out.nl_chain_max = chain_len as u64;
        }
        if chain_len > 0 {
            out.nl_total_chains += 1;
            nl_chains.insert(tmp_c.clone());
        }
        nl_words.insert(tmp_w.clone());
    }
    out.nl_dist_words += nl_words.len() as u64;
    out.nl_word_bytes += nl_words.iter().map(|w| w.len() as u64).sum::<u64>();
    out.nl_unique_chains += nl_chains.len() as u64;

    // D1/D2/descents on Psi_{S_nl}
    let mut l_cnt = [0u32; 256];
    let mut q_of_nl = vec![0u32; m_nl];
    for y in 0..m_nl {
        let b = q_l_byte[y] as usize;
        q_of_nl[y] = l_cnt[b];
        l_cnt[b] += 1;
    }
    if m_nl > 0 {
        out.nl_d1_pieces += 1;
        out.nl_d2_pieces += 1;
        for i in 0..m_nl - 1 {
            let p0 = q_psi[i] as usize;
            let p1 = q_psi[i + 1] as usize;
            if p1 < p0 {
                out.nl_descents += 1;
            }
            if p1 != p0 + 1 {
                out.nl_d1_pieces += 1;
            }
            if q_l_byte[p1] != q_l_byte[p0] || q_of_nl[p1] != q_of_nl[p0] + 1 {
                out.nl_d2_pieces += 1;
            }
        }
    }

    // Verify exact tour output hash of Psi_{S_nl} vs Psi_m (single cycle check too!)
    let mut ref_hash: u64 = 0xcbf29ce484222325;
    let mut ref_len = 0usize;
    let mut cur = st.start_k;
    let mut ref_hops = 0usize;
    loop {
        let ws = word_slice(st, cur);
        ref_hash = fnv1a_update(ref_hash, ws);
        ref_len += ws.len();
        cur = st.psi_m[cur] as usize;
        ref_hops += 1;
        if cur == st.start_k {
            break;
        }
    }
    assert_eq!(ref_hops, m);
    assert_eq!(ref_len, n);

    let q_start = k_to_nl[st.start_k] as usize;
    let mut q_hash: u64 = 0xcbf29ce484222325;
    let mut q_len = 0usize;
    let mut qc = q_start;
    let mut q_hops = 0usize;
    loop {
        let mut orig = nl_nodes[qc] as usize;
        loop {
            let ws = word_slice(st, orig);
            q_hash = fnv1a_update(q_hash, ws);
            q_len += ws.len();
            orig = st.psi_m[orig] as usize;
            if k_to_nl[orig] != u32::MAX {
                break;
            }
        }
        qc = q_psi[qc] as usize;
        q_hops += 1;
        if qc == q_start {
            break;
        }
    }
    assert_eq!(q_hops, m_nl);
    assert_eq!(q_len, ref_len);
    assert_eq!(q_hash, ref_hash);
    out.exact_ok += 1;

    // L2 cache simulations along the actual tour (single-lane LRU model, 256 KiB 4-way 64B lines)
    // 1. Open edges[0..m] (4 B/row -> 16 entries/line)
    l2.reset();
    cur = st.start_k;
    loop {
        out.edges_l2_accesses += 1;
        if l2.access((cur >> 4) as u32) {
            out.edges_l2_hits += 1;
        }
        cur = st.psi_m[cur] as usize;
        if cur == st.start_k {
            break;
        }
    }
    // 2. Quotient edges_nl[0..m_nl] (4 B/row -> 16 entries/line)
    l2.reset();
    qc = q_start;
    loop {
        out.nl_l2_accesses += 1;
        if l2.access((qc >> 4) as u32) {
            out.nl_l2_hits += 1;
        }
        qc = q_psi[qc] as usize;
        if qc == q_start {
            break;
        }
    }
    // 3. FlatQ (2 B/row -> 32 entries/line) for S_lit rows + edges_nl for S_nl rows
    let mut f_seen = [0u32; 256];
    let mut f_nl = [0u32; 256];
    let mut q_idx_of_lit = vec![0u32; m];
    let mut bnl_prefix = vec![0u32; m];
    let mut cur_bnl_pref = [0u32; 256];
    for a in 0..256 {
        let s = st.flatq_off[a] as usize;
        let e = st.flatq_off[a + 1] as usize;
        let mut lit_rank = 0u32;
        let mut bnl_cnt = 0u32;
        for pos in s..e {
            let y = st.flatq[pos] as usize;
            if st.is_bnl[y] {
                bnl_cnt += 1;
            } else {
                // Record exact offset inside FlatQ
                let _ = (lit_rank, bnl_cnt);
                lit_rank += 1;
            }
        }
        cur_bnl_pref[a] = bnl_cnt;
    }
    let _ = (&mut f_seen, &mut f_nl, &mut q_idx_of_lit, &mut bnl_prefix, cur_bnl_pref);
    // Simulate FlatQ line access using exact pos = flatq_off[L_S[y]] + q_of[y]
    l2.reset();
    cur = st.start_k;
    loop {
        out.flatq_l2_accesses += 1;
        let hit = if st.is_lit[cur] {
            let nxt = st.psi_m[cur] as usize;
            let pos = st.flatq_off[st.l_s[nxt] as usize] + st.q_of[nxt];
            // Offset FlatQ lines after nl table lines
            l2.access(100_000 + (pos >> 5))
        } else {
            l2.access(k_to_nl[cur] >> 4)
        };
        if hit {
            out.flatq_l2_hits += 1;
        }
        cur = st.psi_m[cur] as usize;
        if cur == st.start_k {
            break;
        }
    }
}

fn process_block(
    st: &OpenState,
    p_stats: &mut [PowerStats; 5], // Psi^1, Psi^2, Psi^4, Psi^8, LF_m
    bc: &mut BandCompStats,
    qs: &mut QuotientStats,
    l2: &mut LruCache,
) {
    let m = st.m;
    // Powers 1, 2, 4, 8
    let mut perm = st.psi_m.clone();
    let mut wlen_cur = st.wlen.clone();
    let mut whash_cur = vec![0u64; m];
    for k in 0..m {
        whash_cur[k] = fnv1a_word(word_slice(st, k));
    }
    analyze_power(st, 1, &perm, &wlen_cur, &whash_cur, &mut p_stats[0]);

    for &(t, slot) in &[(2usize, 1usize), (4usize, 2usize), (8usize, 3usize)] {
        let mut np = vec![0u32; m];
        let mut nw = vec![0u32; m];
        let mut nh = vec![0u64; m];
        for k in 0..m {
            let mid = perm[k] as usize;
            np[k] = perm[mid];
            nw[k] = wlen_cur[k] + wlen_cur[mid];
            // Mix hash for fast prefilter; exact words_eq_t verifies equality!
            nh[k] = whash_cur[k].rotate_left(17) ^ whash_cur[mid].wrapping_mul(0x9e3779b97f4a7c15);
        }
        perm = np;
        wlen_cur = nw;
        whash_cur = nh;
        analyze_power(st, t, &perm, &wlen_cur, &whash_cur, &mut p_stats[slot]);
    }

    // LF_m stats (skip word-eq check since LF_m is inverse)
    {
        let out = &mut p_stats[4];
        out.rows += m as u64;
        out.d1_pieces += 1;
        out.d2_pieces += 1;
        for k in 0..m - 1 {
            let p0 = st.lf_m[k] as usize;
            let p1 = st.lf_m[k + 1] as usize;
            if p1 < p0 {
                out.descents += 1;
                if st.f_s[k] != st.f_s[k + 1] {
                    out.forced_desc += 1;
                } else {
                    out.unforced_desc += 1;
                }
            }
            if p1 != p0 + 1 {
                out.d1_pieces += 1;
            }
            if st.l_s[p1] != st.l_s[p0] || st.q_of[p1] != st.q_of[p0] + 1 {
                out.d2_pieces += 1;
            }
        }
    }

    let bands = build_d2_word_bands(st);
    analyze_band_comp(st, &bands, bc);
    analyze_quotient(st, qs, l2);
}

fn print_report(
    label: &str,
    blocks: usize,
    skipped_multicycle: usize,
    p_stats: &[PowerStats; 5],
    bc: &BandCompStats,
    qs: &QuotientStats,
) {
    let bf = blocks as f64;
    let m = qs.m_total as f64;
    let n = qs.n_total as f64;
    println!("============================================================");
    println!("CORPUS: {label} (blocks={blocks}, skipped_multicycle={skipped_multicycle})");
    println!("  n_total={}  m_total={}  m/n={:.4}  n/m={:.3}  mean_m/blk={:.1}",
        qs.n_total, qs.m_total, m / n, n / m, m / bf);
    println!();
    println!("1. CLOSURE DECAY & EQUAL-WORD MONOTONICITY:");
    let names = ["Psi_m  ", "Psi_m^2", "Psi_m^4", "Psi_m^8", "LF_m   "];
    for (i, ps) in p_stats.iter().enumerate() {
        let rm = ps.rows as f64;
        println!(
            "  {} desc={:>9} ({:6.3}%) [forced={:>6} unforced={:>9}] | D1={:>9} ({:.2} r/p, {:>7.1}/blk) | D2={:>9} ({:.2} r/p, {:>7.1}/blk) | D2w={:>9} ({:>7.1}/blk) | eq_w={:>9} viol={}",
            names[i], ps.descents, 100.0 * ps.descents as f64 / rm,
            ps.forced_desc, ps.unforced_desc,
            ps.d1_pieces, rm / ps.d1_pieces as f64, ps.d1_pieces as f64 / bf,
            ps.d2_pieces, rm / ps.d2_pieces as f64, ps.d2_pieces as f64 / bf,
            ps.d2_word_pieces, ps.d2_word_pieces as f64 / bf,
            ps.eq_word_pairs, ps.eq_word_violations
        );
    }
    println!();
    println!("  UNFORCED DESCENT BREAKDOWN (by strand / F-bucket crossing at first divergence):");
    for (i, t) in [(0, 1), (1, 2), (2, 4), (3, 8)] {
        let ps = &p_stats[i];
        let u = ps.unforced_desc.max(1) as f64;
        println!(
            "    t={}: unforced={:>9} | cross_F={:>9} ({:5.1}%)  mixed={:>9} ({:5.1}%)  both_nl={:>9} ({:5.1}%) | div_step=[{}]",
            t, ps.unforced_desc,
            ps.div_crossed_f, 100.0 * ps.div_crossed_f as f64 / u,
            ps.div_same_f_mixed, 100.0 * ps.div_same_f_mixed as f64 / u,
            ps.div_same_f_both_nl, 100.0 * ps.div_same_f_both_nl as f64 / u,
            ps.first_div_step[..t].iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
        );
    }
    let p0 = &p_stats[0];
    println!(
        "  t=1 same-F [00] (both nl): same_word={} (desc={}) | diff_w_same_L={} (desc={}, {:.2}%) | diff_L={} (desc={}, {:.2}%)",
        p0.pair_00_same_w, p0.desc_00_same_w,
        p0.pair_00_diff_w_same_l, p0.desc_00_diff_w_same_l,
        100.0 * p0.desc_00_diff_w_same_l as f64 / p0.pair_00_diff_w_same_l.max(1) as f64,
        p0.pair_00_diff_l, p0.desc_00_diff_l,
        100.0 * p0.desc_00_diff_l as f64 / p0.pair_00_diff_l.max(1) as f64
    );
    println!(
        "  t=1 same-F [11] (both lit): pairs={}  D2-contig={} ({:.3}%)  D1-contig={} ({:.3}%)",
        p0.lit_pairs_adj,
        p0.lit_pairs_d2_contig, 100.0 * p0.lit_pairs_d2_contig as f64 / p0.lit_pairs_adj.max(1) as f64,
        p0.lit_pairs_d1_contig, 100.0 * p0.lit_pairs_d1_contig as f64 / p0.lit_pairs_adj.max(1) as f64
    );
    println!();
    println!("2. NON-LITERAL QUOTIENT Psi_{{S_nl}} (exact_ok={}/{}):", qs.exact_ok, blocks);
    println!(
        "  m_nl={} ({:.2}% of m, {:.2}% of n)  mean_m_nl/blk={:.1}  mean_edges_nl={:.1} KiB/blk",
        qs.m_nl_total, 100.0 * qs.m_nl_total as f64 / m, 100.0 * qs.m_nl_total as f64 / n,
        qs.m_nl_total as f64 / bf, 4.0 * qs.m_nl_total as f64 / bf / 1024.0
    );
    println!(
        "  256 KiB L2 fit: edges={}/{}  FlatQ(2B)={}/{}  edges_nl={}/{}",
        qs.edges_blocks_fit_l2, blocks, qs.flatq_blocks_fit_l2, blocks, qs.nl_blocks_fit_l2, blocks
    );
    println!(
        "  distinct words: Open={}/blk ({:.1} KiB/blk)  Psi_Snl={}/blk ({:.1} KiB/blk)  ratio={:.1}x words, {:.1}x bytes",
        qs.open_dist_words / blocks as u64, qs.open_word_bytes as f64 / bf / 1024.0,
        qs.nl_dist_words / blocks as u64, qs.nl_word_bytes as f64 / bf / 1024.0,
        qs.nl_dist_words as f64 / qs.open_dist_words.max(1) as f64,
        qs.nl_word_bytes as f64 / qs.open_word_bytes.max(1) as f64
    );
    println!(
        "  lit chains: total_nonzero={}  unique_chains={} ({:.1}% unique!)  mean_len={:.2}  max_len={}",
        qs.nl_total_chains, qs.nl_unique_chains,
        100.0 * qs.nl_unique_chains as f64 / qs.nl_total_chains.max(1) as f64,
        qs.nl_chain_len_sum as f64 / qs.m_nl_total.max(1) as f64,
        qs.nl_chain_max
    );
    let ch_lbl = ["0", "1", "2", "3", "4", "5-8", "9-16", "17-32", ">32"];
    print!("  chain_len hist:");
    for (l, c) in ch_lbl.iter().zip(qs.nl_chain_hist.iter()) {
        print!(" {}={}({:.1}%)", l, c, 100.0 * *c as f64 / qs.m_nl_total.max(1) as f64);
    }
    println!();
    println!(
        "  Psi_Snl structure: desc={:.2}%  D1={:.1}/blk ({:.2} r/p)  D2={:.1}/blk ({:.2} r/p)",
        100.0 * qs.nl_descents as f64 / qs.m_nl_total.max(1) as f64,
        qs.nl_d1_pieces as f64 / bf, qs.m_nl_total as f64 / qs.nl_d1_pieces.max(1) as f64,
        qs.nl_d2_pieces as f64 / bf, qs.m_nl_total as f64 / qs.nl_d2_pieces.max(1) as f64
    );
    println!(
        "  S_bnl (non-lit exits in FlatQ): {} ({:.2}% of m, {:.1}/blk)  maximal BNL runs={} ({:.1}/blk, {:.2} rows/run)",
        qs.bnl_total, 100.0 * qs.bnl_total as f64 / m, qs.bnl_total as f64 / bf,
        qs.bnl_runs, qs.bnl_runs as f64 / bf, qs.bnl_total as f64 / qs.bnl_runs.max(1) as f64
    );
    println!(
        "  L2 hit rate (256 KiB 4-way, single-lane tour): edges={:.2}%  nl_only={:.2}%  flatq+nl={:.2}%",
        100.0 * qs.edges_l2_hits as f64 / qs.edges_l2_accesses.max(1) as f64,
        100.0 * qs.nl_l2_hits as f64 / qs.nl_l2_accesses.max(1) as f64,
        100.0 * qs.flatq_l2_hits as f64 / qs.flatq_l2_accesses.max(1) as f64
    );
    println!();
    println!("3. BAND-SPACE LITERAL COMPOSITION (D2_word bands):");
    let tot_b = bc.lit_bands + bc.nl_bands;
    println!(
        "  D2_word bands: total={:.1}/blk (lit={:.1} [{:.1}% bands, {:.1}% rows], nl={:.1} [{:.1}% rows])",
        tot_b as f64 / bf,
        bc.lit_bands as f64 / bf, 100.0 * bc.lit_bands as f64 / tot_b as f64,
        100.0 * bc.lit_rows as f64 / m,
        bc.nl_bands as f64 / bf, 100.0 * bc.nl_rows as f64 / m
    );
    println!(
        "  lit target mix: ->lit={} ({:.1}% of lit rows)  ->nl={} ({:.1}% of lit rows)",
        bc.lit_rows_to_lit, 100.0 * bc.lit_rows_to_lit as f64 / bc.lit_rows.max(1) as f64,
        bc.lit_rows_to_nl, 100.0 * bc.lit_rows_to_nl as f64 / bc.lit_rows.max(1) as f64
    );
    println!(
        "  fan-out of lit bands: mean_hit_target_bands={:.2}  mean_D1_subruns={:.2}  mean_(D1∩target)_pieces={:.2}  (rows/piece={:.2})",
        bc.total_hit_target_bands as f64 / bc.lit_bands.max(1) as f64,
        bc.total_d1_subruns as f64 / bc.lit_bands.max(1) as f64,
        bc.total_d1_band_pieces as f64 / bc.lit_bands.max(1) as f64,
        bc.lit_rows as f64 / bc.total_d1_band_pieces.max(1) as f64
    );
    println!(
        "  zero-split (hits 1 target band): bands={} ({:.1}% lit bands)  rows={} ({:.2}% of m) [->lit={:.2}% m, ->nl={:.2}% m]",
        bc.zero_split_bands, 100.0 * bc.zero_split_bands as f64 / bc.lit_bands.max(1) as f64,
        bc.zero_split_rows, 100.0 * bc.zero_split_rows as f64 / m,
        100.0 * bc.zero_split_to_lit_rows as f64 / m,
        100.0 * bc.zero_split_to_nl_rows as f64 / m
    );
    println!(
        "  zero-split + D1-contiguous:      bands={} ({:.1}% lit bands)  rows={} ({:.2}% of m)",
        bc.zero_split_d1_bands, 100.0 * bc.zero_split_d1_bands as f64 / bc.lit_bands.max(1) as f64,
        bc.zero_split_d1_rows, 100.0 * bc.zero_split_d1_rows as f64 / m
    );
    println!(
        "  D1-contiguous lit bands (w>=2):  bands={}  rows={} ({:.2}% of m)",
        bc.d1_lit_bands_ge2, bc.d1_lit_rows_ge2, 100.0 * bc.d1_lit_rows_ge2 as f64 / m
    );
    println!(
        "  (D1∩target) pieces: total={} (to_lit={}, to_nl={}) | len>=2: pieces={} rows={} ({:.2}% of m, {:.2} rows/piece)",
        bc.total_d1_band_pieces, bc.total_d1_band_pieces_to_lit, bc.total_d1_band_pieces_to_nl,
        bc.elim_d1_len_ge2_pieces, bc.elim_d1_len_ge2_rows,
        100.0 * bc.elim_d1_len_ge2_rows as f64 / m,
        bc.elim_d1_len_ge2_rows as f64 / bc.elim_d1_len_ge2_pieces.max(1) as f64
    );
    println!(
        "  BOTH-D1 (lit->lit, stays D2-wireable!): all pieces={} rows={} ({:.2}% m, {:.2} r/p) | len>=2 pieces={} rows={} ({:.2}% m, {:.2} r/p)",
        bc.lit_to_lit_d1_both_pieces, bc.lit_to_lit_d1_both_rows,
        100.0 * bc.lit_to_lit_d1_both_rows as f64 / m,
        bc.lit_to_lit_d1_both_rows as f64 / bc.lit_to_lit_d1_both_pieces.max(1) as f64,
        bc.lit_to_lit_d1_both_ge2_pieces, bc.lit_to_lit_d1_both_ge2_rows,
        100.0 * bc.lit_to_lit_d1_both_ge2_rows as f64 / m,
        bc.lit_to_lit_d1_both_ge2_rows as f64 / bc.lit_to_lit_d1_both_ge2_pieces.max(1) as f64
    );
    let hb = ["1", "2", "3", "4", "5-8", "9-16", ">16"];
    print!("  target-band hit hist:");
    for (l, c) in hb.iter().zip(bc.hit_hist.iter()) {
        print!(" {}={}", l, c);
    }
    println!();
    print!("  lit-band span hist:  ");
    for (l, c) in hb.iter().zip(bc.lit_span_hist.iter()) {
        print!(" {}={}", l, c);
    }
    println!("\n");
}

fn run_wikidata(corpus_path: &str, cost_tsv: &str) {
    let is_open = load_open_block_ids(Path::new(cost_tsv));
    let data = std::fs::read(corpus_path).expect("read corpus");
    let kern = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut ll, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    let mut p_stats: [PowerStats; 5] = Default::default();
    let mut bc = BandCompStats::default();
    let mut qs = QuotientStats::default();
    let mut l2 = LruCache::new(256 * 1024, 4);
    let mut blocks = 0usize;
    let mut skipped = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, kern).unwrap();
        if idx < is_open.len() && is_open[idx] {
            let br = BlockRaw { id: idx, l: ll.clone(), counts, n: ll.len(), p: b.orig_ptr };
            match build_open_state(&br) {
                Some(st) => {
                    process_block(&st, &mut p_stats, &mut bc, &mut qs, &mut l2);
                    blocks += 1;
                }
                None => skipped += 1,
            }
        }
        idx += 1;
        syms = b.syms;
    }
    assert_eq!(blocks, 233);
    assert_eq!(qs.n_total, 209_697_662);
    assert_eq!(qs.m_total, 26_567_581);
    print_report("wikidata-233-open", blocks, skipped, &p_stats, &bc, &qs);
}

fn run_distinct(paths: &[String], max_blocks: usize) {
    let kern = Kernels::detect();
    let mut p_stats: [PowerStats; 5] = Default::default();
    let mut bc = BandCompStats::default();
    let mut qs = QuotientStats::default();
    let mut l2 = LruCache::new(256 * 1024, 4);
    let mut blocks = 0usize;
    let mut non_open = 0usize;
    let mut skipped = 0usize;

    for path in paths {
        let data = std::fs::read(path).expect("read distinct chunk");
        let mut sc = Scanner::new(SliceSource(&data));
        let (mut syms, mut ll, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
        while blocks < max_blocks {
            match sc.next(std::mem::take(&mut syms)) {
                Ok(Event::Block { symbols: b, .. }) => {
                    mtf::mtf(&b, &mut ll, &mut counts, kern).unwrap();
                    let n = ll.len();
                    // Check Open-shaped: n / m >= 4.0
                    let mut m_est = 0usize;
                    let mut i = 0usize;
                    let mut p_in_thin = false;
                    let p = b.orig_ptr as usize;
                    while i < n {
                        let c = ll[i];
                        let mut j = i + 1;
                        while j < n && ll[j] == c {
                            j += 1;
                        }
                        if (j - i) as u32 <= PROD_LIMIT {
                            m_est += j - i;
                            if i <= p && p < j {
                                p_in_thin = true;
                            }
                        }
                        i = j;
                    }
                    if !p_in_thin {
                        m_est += 1;
                    }
                    if m_est > 0 && n >= 4 * m_est {
                        let br = BlockRaw { id: idx, l: ll.clone(), counts, n, p: b.orig_ptr };
                        match build_open_state(&br) {
                            Some(st) => {
                                process_block(&st, &mut p_stats, &mut bc, &mut qs, &mut l2);
                                blocks += 1;
                            }
                            None => skipped += 1,
                        }
                    } else {
                        non_open += 1;
                    }
                    idx += 1;
                    syms = b.syms;
                }
                _ => break,
            }
        }
        if blocks >= max_blocks {
            break;
        }
    }
    println!("(distinct filter: open_shaped={blocks}, non_open_skipped={non_open}, multicycle_skipped={skipped})");
    print_report("distinct-wikidata-open-shaped", blocks, skipped, &p_stats, &bc, &qs);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("wikidata") => {
            let corpus = args.get(2).map(|s| s.as_str()).unwrap_or("/tmp/mibz2-96ab70-1/wikidata.bz2");
            let tsv = args.get(3).map(|s| s.as_str()).unwrap_or("research/cost-map/results/block-costs.tsv");
            run_wikidata(corpus, tsv);
        }
        Some("distinct") => {
            let max_blocks: usize = std::env::var("MAX_BLOCKS").ok().and_then(|s| s.parse().ok()).unwrap_or(233);
            run_distinct(&args[2..], max_blocks);
        }
        _ => {
            eprintln!("usage: psi-m-two-strand-closure-algebra wikidata <bz2> [block-costs.tsv]");
            eprintln!("       psi-m-two-strand-closure-algebra distinct <chunk1.bin> [...]");
            std::process::exit(2);
        }
    }
}
