//! Selective partial contraction: certified hybrid labelled permutation products.
//!
//! Standalone `#![forbid(unsafe_code)]` mathematical and prebuilt-consumer library
//! for `permutation-product-discovery` (frozen pre-data contract in `registration.md`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::time::Instant;

/// Maximum block size for 20-bit row coordinates in `UnifiedTagFl` (`n < 2^20`).
pub const MAX_UNIFIED_N: usize = 1 << 20;
/// Bitmask for 20-bit row coordinates.
pub const ROW_MASK_20: u32 = (1 << 20) - 1;

// ============================================================================
// Part 1: Exact Certified Hybrid Labelled Permutation Product (Theorem 1)
// ============================================================================

/// A single certified multi-step shortcut from row `x`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub steps: usize,
    pub target: usize,
    pub word: Vec<u8>,
}

/// Certified Hybrid Labelled Permutation Product `H = (R_base, S, kappa, tau_next, omega)`.
#[derive(Clone, Debug)]
pub struct HybridProduct {
    pub n: usize,
    /// Exact single-step base permutation `p(x)`.
    pub p: Vec<usize>,
    /// Exact single-step base label `lambda(x)`.
    pub label: Vec<u8>,
    /// Optional shortcut per row (`Some` iff `x in S`).
    pub shortcuts: Vec<Option<Shortcut>>,
}

/// Validation errors for `HybridProduct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HybridContractError {
    LengthMismatch,
    NotABijection,
    RowOutOfRange(usize),
    ShortcutStepsTooSmall {
        row: usize,
        steps: usize,
    },
    ShortcutWordLenMismatch {
        row: usize,
        steps: usize,
        word_len: usize,
    },
    ShortcutTargetMismatch {
        row: usize,
        expected: usize,
        got: usize,
    },
    ShortcutWordMismatch {
        row: usize,
        offset: usize,
        expected: u8,
        got: u8,
    },
    UnifiedDomainOverflow {
        n: usize,
    },
}

/// Reference single-step emission `(Lambda(x0, len), p^len(x0))`.
pub fn base_emit(p: &[usize], label: &[u8], x0: usize, len: usize) -> (Vec<u8>, usize) {
    let mut out = Vec::with_capacity(len);
    let mut x = x0;
    for _ in 0..len {
        out.push(label[x]);
        x = p[x];
    }
    (out, x)
}

/// Exact contract validation for `HybridProduct`.
pub fn validate_contract(h: &HybridProduct) -> Result<(), HybridContractError> {
    if h.p.len() != h.n || h.label.len() != h.n || h.shortcuts.len() != h.n {
        return Err(HybridContractError::LengthMismatch);
    }
    let mut seen = vec![false; h.n];
    for &y in &h.p {
        if y >= h.n {
            return Err(HybridContractError::RowOutOfRange(y));
        }
        if seen[y] {
            return Err(HybridContractError::NotABijection);
        }
        seen[y] = true;
    }
    for (row, sc_opt) in h.shortcuts.iter().enumerate() {
        if let Some(sc) = sc_opt {
            if sc.steps < 2 {
                return Err(HybridContractError::ShortcutStepsTooSmall {
                    row,
                    steps: sc.steps,
                });
            }
            if sc.word.len() != sc.steps {
                return Err(HybridContractError::ShortcutWordLenMismatch {
                    row,
                    steps: sc.steps,
                    word_len: sc.word.len(),
                });
            }
            if sc.target >= h.n {
                return Err(HybridContractError::RowOutOfRange(sc.target));
            }
            let mut y = row;
            for (off, &wb) in sc.word.iter().enumerate() {
                if h.label[y] != wb {
                    return Err(HybridContractError::ShortcutWordMismatch {
                        row,
                        offset: off,
                        expected: h.label[y],
                        got: wb,
                    });
                }
                y = h.p[y];
            }
            if y != sc.target {
                return Err(HybridContractError::ShortcutTargetMismatch {
                    row,
                    expected: y,
                    got: sc.target,
                });
            }
        }
    }
    Ok(())
}

/// Execution telemetry for `hybrid_emit`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmitStats {
    pub short_hits: usize,
    pub short_bytes: usize,
    pub fallback_steps: usize,
    pub total_visits: usize,
}

/// Exact hybrid stepper `hybrid_emit(x0, len)` with boundary truncation (Theorem 1).
pub fn hybrid_emit(h: &HybridProduct, x0: usize, len: usize) -> (Vec<u8>, usize, EmitStats) {
    let mut out = Vec::with_capacity(len);
    let mut x = x0;
    let mut rem = len;
    let mut st = EmitStats::default();
    while rem > 0 {
        if let Some(sc) = &h.shortcuts[x] {
            st.short_hits += 1;
            st.total_visits += 1;
            if sc.steps <= rem {
                out.extend_from_slice(&sc.word);
                st.short_bytes += sc.steps;
                x = sc.target;
                rem -= sc.steps;
            } else {
                out.extend_from_slice(&sc.word[..rem]);
                st.short_bytes += rem;
                for _ in 0..rem {
                    x = h.p[x];
                }
                rem = 0;
            }
        } else {
            out.push(h.label[x]);
            x = h.p[x];
            rem -= 1;
            st.fallback_steps += 1;
            st.total_visits += 1;
        }
    }
    (out, x, st)
}

/// Multi-lane cycle-arc hybrid emission (Theorem 1.2).
pub fn hybrid_emit_multilane(
    h: &HybridProduct,
    x0: usize,
    total_len: usize,
    lanes: usize,
) -> (Vec<u8>, usize) {
    if lanes <= 1 || total_len == 0 {
        let (out, end, _) = hybrid_emit(h, x0, total_len);
        return (out, end);
    }
    let mut starts = Vec::with_capacity(lanes);
    let mut lens = Vec::with_capacity(lanes);
    let base_len = total_len / lanes;
    let extra = total_len % lanes;
    let mut cur = x0;
    for j in 0..lanes {
        let l = base_len + usize::from(j < extra);
        starts.push(cur);
        lens.push(l);
        for _ in 0..l {
            cur = h.p[cur];
        }
    }
    let mut combined = Vec::with_capacity(total_len);
    for j in 0..lanes {
        let (part, _, _) = hybrid_emit(h, starts[j], lens[j]);
        combined.extend_from_slice(&part);
    }
    (combined, cur)
}

// ============================================================================
// Part 2: BWT Geometry & Exact Reuse-Gated Backward-LF Trie (Theorem 2)
// ============================================================================

/// Precomputed BWT geometry for a single block.
pub struct BlockGeom {
    pub n: usize,
    pub orig_ptr: usize,
    pub l: Vec<u8>,
    pub f_byte: Vec<u8>,
    pub fl: Vec<u32>,
    pub lf: Vec<u32>,
    pub starts: [usize; 256],
    pub counts: [usize; 256],
    pub l_runs: Vec<(usize, usize)>,
    pub top3: (usize, usize),
}

impl BlockGeom {
    pub fn build(l: Vec<u8>, orig_ptr: usize) -> Self {
        let n = l.len();
        let mut counts = [0usize; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let mut starts = [0usize; 256];
        let mut acc = 0usize;
        for c in 0..256 {
            starts[c] = acc;
            acc += counts[c];
        }
        let mut f_byte = vec![0u8; n];
        for c in 0..256 {
            let s = starts[c];
            let e = s + counts[c];
            f_byte[s..e].fill(c as u8);
        }
        let mut fl = vec![0u32; n];
        let mut lf = vec![0u32; n];
        let mut pos = starts;
        for (y, &b) in l.iter().enumerate() {
            let x = pos[b as usize];
            fl[x] = y as u32;
            lf[y] = x as u32;
            pos[b as usize] = x + 1;
        }
        let mut l_runs = Vec::new();
        let mut i = 0usize;
        while i < n {
            let mut j = i + 1;
            while j < n && l[j] == l[i] {
                j += 1;
            }
            l_runs.push((i, j));
            i = j;
        }
        let top3 = find_top_kgram_interval(&fl, &f_byte, 3);
        Self {
            n,
            orig_ptr,
            l,
            f_byte,
            fl,
            lf,
            starts,
            counts,
            l_runs,
            top3,
        }
    }

    /// Extract raw `FL` runs `(src_start, dst_start, sym)` for `MoveD2Fl`.
    pub fn fl_runs(&self) -> (Vec<u32>, Vec<u32>, Vec<u8>) {
        let mut s_raw = Vec::new();
        let mut d_raw = Vec::new();
        let mut sym_raw = Vec::new();
        let mut i = 0usize;
        while i < self.n {
            let c = self.f_byte[i];
            let d0 = self.fl[i];
            let mut j = i + 1;
            while j < self.n && self.f_byte[j] == c && self.fl[j] == d0 + (j - i) as u32 {
                j += 1;
            }
            s_raw.push(i as u32);
            d_raw.push(d0);
            sym_raw.push(c);
            i = j;
        }
        (s_raw, d_raw, sym_raw)
    }

    /// Reference single-step BWT decode matching `mibz2::bwt::walk`.
    pub fn decode_exact(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.n);
        let mut x = self.orig_ptr;
        for _ in 0..self.n {
            out.push(self.f_byte[x]);
            x = self.fl[x] as usize;
        }
        out
    }
}

pub fn find_top_kgram_interval(fl: &[u32], f_byte: &[u8], k: usize) -> (usize, usize) {
    let n = f_byte.len();
    if n == 0 {
        return (0, 0);
    }
    let mut best = (0usize, 0usize);
    let mut best_len = 0usize;
    let mut prev: Option<[u8; 4]> = None;
    let mut run_lo = 0usize;
    for x in 0..=n {
        let key = if x < n {
            let mut buf = [0u8; 4];
            let mut y = x;
            for slot in buf.iter_mut().take(k) {
                *slot = f_byte[y];
                y = fl[y] as usize;
            }
            Some(buf)
        } else {
            None
        };
        if key != prev {
            if prev.is_some() {
                let len = x - run_lo;
                if len > best_len {
                    best_len = len;
                    best = (run_lo, x);
                }
            }
            run_lo = x;
            prev = key;
        }
    }
    best
}

/// Forward BWT of a small test string (for exhaustive Theorem 2 verification).
pub fn bwt_forward_text(text: &[u8]) -> (Vec<u8>, usize) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = text[(a + off) % n];
            let cb = text[(b + off) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0usize;
    for (idx, &rot) in rots.iter().enumerate() {
        if rot == 0 {
            orig_ptr = idx;
        }
        l.push(text[(rot + n - 1) % n]);
    }
    (l, orig_ptr)
}

/// Result of the width-`tau`-pruned backward-`LF` first-return trie on anchor interval `A`.
#[derive(Clone, Debug)]
pub struct PrunedTrieResult {
    pub a_lo: usize,
    pub a_hi: usize,
    pub tau: usize,
    /// Dependent trie propagation steps (one per child interval created by backward-LF extension).
    pub trie_steps: u64,
    /// Number of internal nodes expanded (width >= tau).
    pub expanded_nodes: u64,
    /// Number of distinct accepted return words with reuse >= tau and len >= 2 (or >= 1 if tau==1).
    pub distinct_words: usize,
    /// Total bytes of distinct accepted return words.
    pub dict_spelling_bytes: usize,
    /// Bytes of one-use (`reuse == 1`) words in the accepted set (always 0 for `tau >= 2`).
    pub u1_bytes: usize,
    /// For each `u in 0..(a_hi - a_lo)`: `Some((dest_u, word_id))` if row `a_lo + u` is contracted.
    pub row_shortcut: Vec<Option<(u32, u32)>>,
    /// Accepted return words (indexed by `word_id`).
    pub words: Vec<Vec<u8>>,
}

/// Exact backward-`LF` first-return trie on contiguous BWT interval `A = [a_lo, a_hi)`,
/// pruning every node with row-interval width `< tau` (Theorem 2).
///
/// Uses exact `LF`-partitioning by symbol `L[y]` on each contiguous interval `[lo, hi)`.
/// For `tau >= 2`, requires word length `>= 2` to form a shortcut (matching Theorem 2's
/// `S_tau(A)`); for `tau == 1`, retains complete contraction (including len 1) as the
/// exact baseline.
pub fn build_pruned_backward_trie(
    geom: &BlockGeom,
    anchor: (usize, usize),
    tau: usize,
) -> PrunedTrieResult {
    build_pruned_backward_trie_exact(geom, anchor, tau)
}

fn build_pruned_backward_trie_exact(
    geom: &BlockGeom,
    anchor: (usize, usize),
    tau: usize,
) -> PrunedTrieResult {
    let (a_lo, a_hi) = anchor;
    let m = a_hi - a_lo;
    let mut row_shortcut = vec![None; m];
    let mut words: Vec<Vec<u8>> = Vec::new();
    let mut u1_bytes = 0usize;
    let mut dict_spelling_bytes = 0usize;
    let mut trie_steps = 0u64;
    let mut expanded_nodes = 0u64;

    if m == 0 || m < tau {
        return PrunedTrieResult {
            a_lo,
            a_hi,
            tau,
            trie_steps,
            expanded_nodes,
            distinct_words: 0,
            dict_spelling_bytes: 0,
            u1_bytes: 0,
            row_shortcut,
            words,
        };
    }

    struct Node {
        cur_lo: usize,
        cur_hi: usize,
        dest_rows: Vec<u32>,
        rev_word: Vec<u8>,
    }

    let init_dests: Vec<u32> = (a_lo..a_hi).map(|r| r as u32).collect();
    let mut stack = vec![Node {
        cur_lo: a_lo,
        cur_hi: a_hi,
        dest_rows: init_dests,
        rev_word: Vec::new(),
    }];

    let mut sym_cnt = [0usize; 256];
    let mut sym_first_lf = [0usize; 256];
    let mut sym_touched = Vec::with_capacity(256);
    let mut sym_dests: Vec<Vec<u32>> = vec![Vec::new(); 256];

    while let Some(node) = stack.pop() {
        let w = node.cur_hi - node.cur_lo;
        if w < tau {
            continue;
        }
        expanded_nodes += 1;
        sym_touched.clear();
        for off in 0..w {
            let y = node.cur_lo + off;
            let c = geom.l[y] as usize;
            if sym_cnt[c] == 0 {
                sym_first_lf[c] = geom.lf[y] as usize;
                sym_touched.push(c);
                sym_dests[c].clear();
            }
            sym_cnt[c] += 1;
            sym_dests[c].push(node.dest_rows[off]);
        }

        // Pull out children before next iteration clears `sym_dests`.
        let mut children: Vec<(usize, usize, usize, Vec<u32>)> =
            Vec::with_capacity(sym_touched.len());
        for &c in &sym_touched {
            let cnt = sym_cnt[c];
            let child_lo = sym_first_lf[c];
            sym_cnt[c] = 0;
            if cnt >= tau {
                let dvec = std::mem::take(&mut sym_dests[c]);
                children.push((c, child_lo, child_lo + cnt, dvec));
            }
        }

        for (c, child_lo, child_hi, dvec) in children {
            trie_steps += 1;
            let mut next_rev = node.rev_word.clone();
            next_rev.push(c as u8);

            let in_lo = child_lo.max(a_lo);
            let in_hi = child_hi.min(a_hi);
            if in_lo < in_hi {
                let in_cnt = in_hi - in_lo;
                let word_len = next_rev.len();
                let keep = in_cnt >= tau && (tau == 1 || word_len >= 2);
                if keep {
                    let mut fwd_word = next_rev.clone();
                    fwd_word.reverse();
                    let wid = words.len() as u32;
                    dict_spelling_bytes += fwd_word.len();
                    if in_cnt == 1 {
                        u1_bytes += fwd_word.len();
                    }
                    words.push(fwd_word);
                    let k0 = in_lo - child_lo;
                    for k in 0..in_cnt {
                        let src_row = in_lo + k;
                        let dst_row = dvec[k0 + k] as usize;
                        row_shortcut[src_row - a_lo] = Some(((dst_row - a_lo) as u32, wid));
                    }
                }
                // Outside left piece `[child_lo, in_lo)`
                if in_lo > child_lo {
                    let l_cnt = in_lo - child_lo;
                    if l_cnt >= tau {
                        stack.push(Node {
                            cur_lo: child_lo,
                            cur_hi: in_lo,
                            dest_rows: dvec[..l_cnt].to_vec(),
                            rev_word: next_rev.clone(),
                        });
                    }
                }
                // Outside right piece `[in_hi, child_hi)`
                if child_hi > in_hi {
                    let r_cnt = child_hi - in_hi;
                    if r_cnt >= tau {
                        let r0 = in_hi - child_lo;
                        stack.push(Node {
                            cur_lo: in_hi,
                            cur_hi: child_hi,
                            dest_rows: dvec[r0..].to_vec(),
                            rev_word: next_rev,
                        });
                    }
                }
            } else {
                // Entire child interval lies outside A.
                stack.push(Node {
                    cur_lo: child_lo,
                    cur_hi: child_hi,
                    dest_rows: dvec,
                    rev_word: next_rev,
                });
            }
        }
    }

    PrunedTrieResult {
        a_lo,
        a_hi,
        tau,
        trie_steps,
        expanded_nodes,
        distinct_words: words.len(),
        dict_spelling_bytes,
        u1_bytes,
        row_shortcut,
        words,
    }
}

/// Complete-contraction reference filter for Theorem 2 verification:
/// walks forward from every `x in A` to its first return in `A`, counts exact word
/// multiplicities `c(w)`, and keeps rows with `c(w) >= tau` (and `len >= 2` if `tau >= 2`).
pub fn build_complete_filtered_reference(
    geom: &BlockGeom,
    anchor: (usize, usize),
    tau: usize,
) -> Vec<Option<(u32, Vec<u8>)>> {
    let (a_lo, a_hi) = anchor;
    let m = a_hi - a_lo;
    let mut raw: Vec<(u32, Vec<u8>)> = Vec::with_capacity(m);
    let mut counts: HashMap<Vec<u8>, usize> = HashMap::new();
    for u in 0..m {
        let x = a_lo + u;
        let mut y = x;
        let mut w = Vec::new();
        loop {
            w.push(geom.f_byte[y]);
            y = geom.fl[y] as usize;
            if y >= a_lo && y < a_hi {
                break;
            }
        }
        *counts.entry(w.clone()).or_insert(0) += 1;
        raw.push(((y - a_lo) as u32, w));
    }
    raw.into_iter()
        .map(|(dst_u, w)| {
            let c = counts[&w];
            if c >= tau && (tau == 1 || w.len() >= 2) {
                Some((dst_u, w))
            } else {
                None
            }
        })
        .collect()
}

// ============================================================================
// Part 3: Compact `MoveD2Fl` (`O(r)` fallback & control)
// ============================================================================

#[derive(Clone, Copy)]
pub struct MoveBand {
    pub start: u32,
    pub dest_band: u32,
    pub dest_off: u32,
    pub sym: u32,
}

pub struct MoveD2Fl {
    pub n: usize,
    pub orig_band: usize,
    pub orig_off: u32,
    pub bands: Vec<MoveBand>, // len = b_bal + 1 (sentinel start = n)
    pub b_bal: usize,
    pub ff_max: usize,
}

impl MoveD2Fl {
    pub fn build(geom: &BlockGeom, d_param: usize) -> Self {
        let (s_raw, d_raw, sym_raw) = geom.fl_runs();
        let n = geom.n;
        let mut map: BTreeMap<u32, (u32, u8)> = BTreeMap::new();
        for i in 0..s_raw.len() {
            map.insert(s_raw[i], (d_raw[i], sym_raw[i]));
        }
        let limit = 2 * d_param;
        loop {
            let starts: Vec<u32> = map.keys().copied().collect();
            let vals: Vec<(u32, u8)> = map.values().copied().collect();
            let m = starts.len();
            let mut splits: Vec<(u32, (u32, u8))> = Vec::new();
            for j in 0..m {
                let sj = starts[j];
                let ej = if j + 1 < m { starts[j + 1] } else { n as u32 };
                let len = ej - sj;
                let (dj, sym) = vals[j];
                let d_end = dj + len;
                let k_lo = starts.partition_point(|&v| v <= dj) - 1;
                let k_hi = starts.partition_point(|&v| v < d_end) - 1;
                let span = k_hi - k_lo;
                if span > limit {
                    let k_mid = k_lo + 1 + span / 2;
                    let cut_dst = starts[k_mid];
                    let off = cut_dst - dj;
                    let cut_src = sj + off;
                    splits.push((cut_src, (cut_dst, sym)));
                }
            }
            if splits.is_empty() {
                break;
            }
            for (k, v) in splits {
                map.insert(k, v);
            }
        }
        let starts: Vec<u32> = map.keys().copied().collect();
        let vals: Vec<(u32, u8)> = map.values().copied().collect();
        let b_bal = starts.len();
        let mut bands = Vec::with_capacity(b_bal + 1);
        let mut ff_max = 0usize;
        for j in 0..b_bal {
            let sj = starts[j];
            let ej = if j + 1 < b_bal {
                starts[j + 1]
            } else {
                n as u32
            };
            let len = ej - sj;
            let (dj, sym) = vals[j];
            let k_lo = starts.partition_point(|&v| v <= dj) - 1;
            let k_hi = starts.partition_point(|&v| v < dj + len) - 1;
            ff_max = ff_max.max(k_hi - k_lo);
            bands.push(MoveBand {
                start: sj,
                dest_band: k_lo as u32,
                dest_off: dj - starts[k_lo],
                sym: sym as u32,
            });
        }
        bands.push(MoveBand {
            start: n as u32,
            dest_band: 0,
            dest_off: 0,
            sym: 0,
        });
        assert!(ff_max <= limit);
        let orig_band = starts.partition_point(|&v| v <= geom.orig_ptr as u32) - 1;
        let orig_off = geom.orig_ptr as u32 - starts[orig_band];
        Self {
            n,
            orig_band,
            orig_off,
            bands,
            b_bal,
            ff_max,
        }
    }

    pub fn total_bytes(&self) -> usize {
        self.bands.len() * std::mem::size_of::<MoveBand>()
    }

    #[inline(always)]
    pub fn find_band(&self, row: u32) -> (usize, u32) {
        let b = self.bands[..self.b_bal].partition_point(|mb| mb.start <= row) - 1;
        (b, row - self.bands[b].start)
    }

    #[inline(always)]
    pub fn step(&self, mut b: usize, mut off: u32) -> (u8, usize, u32, u32) {
        let mb = self.bands[b];
        let sym = mb.sym as u8;
        let mut nb = mb.dest_band as usize;
        let mut noff = mb.dest_off + off;
        let mut blen = self.bands[nb + 1].start - self.bands[nb].start;
        while noff >= blen {
            noff -= blen;
            nb += 1;
            blen = self.bands[nb + 1].start - self.bands[nb].start;
        }
        b = nb;
        off = noff;
        let row = self.bands[b].start + off;
        (sym, b, off, row)
    }
}

#[inline(never)]
pub fn consume_move_d2_1lane(mv: &MoveD2Fl, out: &mut Vec<u8>) {
    let n = mv.n;
    out.resize(n, 0);
    let bands = &mv.bands;
    let mut b = mv.orig_band;
    let mut off = mv.orig_off;
    for slot in out.iter_mut().take(n) {
        let mb = bands[b];
        *slot = mb.sym as u8;
        let mut nb = mb.dest_band as usize;
        let mut noff = mb.dest_off + off;
        let mut blen = bands[nb + 1].start - bands[nb].start;
        while noff >= blen {
            noff -= blen;
            nb += 1;
            blen = bands[nb + 1].start - bands[nb].start;
        }
        b = nb;
        off = noff;
    }
}

// ============================================================================
// Part 4: Q1 Matched Controls & Selective `top_3gram` Hybrids
// ============================================================================

#[inline(always)]
fn copy_chunks_32(src: &[u8], mut s: usize, len: usize, dst: &mut [u8], at: &mut usize) {
    let mut p = *at;
    let end = p + len;
    dst[p..p + 32].copy_from_slice(&src[s..s + 32]);
    p += 32;
    s += 32;
    while p < end {
        dst[p..p + 32].copy_from_slice(&src[s..s + 32]);
        p += 32;
        s += 32;
    }
    *at = end;
}

/// Complete `top_3gram_flat_c32_1lane` reference witness (matching `#2109`).
pub struct CompleteTop3FlatC32 {
    pub n: usize,
    pub mark: u32,
    pub bits: u32,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
    pub visits: u64,
    pub u1_bytes: usize,
}

impl CompleteTop3FlatC32 {
    pub fn build(geom: &BlockGeom) -> Self {
        let n = geom.n;
        let (a_lo, a_hi) = geom.top3;
        let mut mask = vec![false; n];
        mask[a_lo..a_hi].fill(true);
        mask[geom.orig_ptr] = true;

        let mut anchors = Vec::new();
        let mut row_to_u = vec![u32::MAX; n];
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let mark = row_to_u[geom.orig_ptr];
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut spans = Vec::new();
        let mut spelling = Vec::new();
        let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut word_uses: Vec<usize> = Vec::new();
        let mut raw_next = Vec::with_capacity(m);
        let mut raw_code = Vec::with_capacity(m);
        let mut tmp = Vec::new();

        for &x in &anchors {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            let v = row_to_u[y];
            let c = if let Some(&id) = word_map.get(&tmp) {
                word_uses[id as usize] += 1;
                id
            } else {
                let id = spans.len() as u32;
                let start = spelling.len() as u32;
                let len = tmp.len() as u32;
                spelling.extend_from_slice(&tmp);
                spans.push((u64::from(len) << 32) | u64::from(start));
                word_map.insert(tmp.clone(), id);
                word_uses.push(1);
                id
            };
            raw_next.push(v);
            raw_code.push(c);
        }
        let mut u1_bytes = 0usize;
        for (id, &uses) in word_uses.iter().enumerate() {
            if uses == 1 {
                u1_bytes += (spans[id] >> 32) as usize;
            }
        }
        spelling.resize(spelling.len() + 32, 0);

        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if spans.len() <= code_cap {
            let e = raw_next
                .iter()
                .zip(raw_code.iter())
                .map(|(&nx, &c)| (c << bits) | nx)
                .collect();
            (e, Vec::new())
        } else {
            (raw_next, raw_code)
        };

        let mask_bits = (1u32 << bits) - 1;
        let mut j = mark;
        let mut at = 0usize;
        let mut visits = 0u64;
        while at < n {
            let edge = edges[j as usize];
            let code = if extra.is_empty() {
                edge >> bits
            } else {
                extra[j as usize]
            } as usize;
            at += (spans[code] >> 32) as usize;
            visits += 1;
            j = edge & mask_bits;
        }
        Self {
            n,
            mark,
            bits,
            edges,
            extra,
            spans,
            spelling,
            visits,
            u1_bytes,
        }
    }

    pub fn total_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4 + self.spans.len() * 8 + self.spelling.len()
    }
}

#[inline(never)]
pub fn consume_complete_top3_flat_c32(rep: &CompleteTop3FlatC32, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + 32, 0);
    let mut at = 0usize;
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let mut j = rep.mark;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let spans = &rep.spans;
    let spelling = &rep.spelling;
    if extra.is_empty() {
        while at < n {
            let edge = edges[j as usize];
            let sp = spans[(edge >> bits) as usize];
            j = edge & mask;
            let len = (sp >> 32) as usize;
            let s = sp as u32 as usize;
            if at + len <= n {
                copy_chunks_32(spelling, s, len, out, &mut at);
            } else {
                let rem = n - at;
                out[at..n].copy_from_slice(&spelling[s..s + rem]);
                at = n;
            }
        }
    } else {
        while at < n {
            let edge = edges[j as usize];
            let sp = spans[extra[j as usize] as usize];
            j = edge & mask;
            let len = (sp >> 32) as usize;
            let s = sp as u32 as usize;
            if at + len <= n {
                copy_chunks_32(spelling, s, len, out, &mut at);
            } else {
                let rem = n - at;
                out[at..n].copy_from_slice(&spelling[s..s + rem]);
                at = n;
            }
        }
    }
    out.truncate(n);
}

/// Standalone 4-lane Open anchor control (`l_le_16` anchors + 16B inline words, matching `#2109`).
#[derive(Clone, Copy)]
struct Inline16Slot {
    len: u8,
    bytes: [u8; 15],
}

pub struct OpenControl4 {
    pub n: usize,
    pub bits: u32,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    slots: Vec<Inline16Slot>,
    overflow_spans: Vec<u64>,
    overflow_bytes: Vec<u8>,
    lane_starts: [u32; 4],
    lane_ends: [usize; 4],
    pub visits: u64,
}

impl OpenControl4 {
    pub fn build(geom: &BlockGeom) -> Self {
        let n = geom.n;
        let mut mask = vec![false; n];
        for &(s, e) in &geom.l_runs {
            if e - s <= 16 {
                mask[s..e].fill(true);
            }
        }
        mask[geom.orig_ptr] = true;

        let mut anchors = Vec::new();
        let mut row_to_u = vec![u32::MAX; n];
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };

        let mut slots = Vec::new();
        let mut overflow_spans = Vec::new();
        let mut overflow_bytes = Vec::new();
        let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut raw_next = Vec::with_capacity(m);
        let mut raw_code = Vec::with_capacity(m);
        let mut word_lens = Vec::new();
        let mut tmp = Vec::new();

        for &x in &anchors {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            let v = row_to_u[y];
            let c = if let Some(&id) = word_map.get(&tmp) {
                id
            } else {
                let id = slots.len() as u32;
                if tmp.len() <= 15 {
                    let mut bytes = [0u8; 15];
                    bytes[..tmp.len()].copy_from_slice(&tmp);
                    slots.push(Inline16Slot {
                        len: tmp.len() as u8,
                        bytes,
                    });
                } else {
                    let oidx = overflow_spans.len() as u32;
                    let start = overflow_bytes.len() as u32;
                    let len = tmp.len() as u32;
                    overflow_bytes.extend_from_slice(&tmp);
                    overflow_spans.push((u64::from(len) << 32) | u64::from(start));
                    let mut bytes = [0u8; 15];
                    bytes[0..4].copy_from_slice(&oidx.to_le_bytes());
                    slots.push(Inline16Slot {
                        len: u8::MAX,
                        bytes,
                    });
                }
                word_lens.push(tmp.len());
                word_map.insert(tmp.clone(), id);
                id
            };
            raw_next.push(v);
            raw_code.push(c);
        }
        overflow_bytes.resize(overflow_bytes.len() + 32, 0);

        // Compute 4 balanced anchor-aligned lane start points along the orbit.
        let mut lane_starts = [row_to_u[geom.orig_ptr]; 4];
        let mut lane_ends = [n; 4];
        let mut j = row_to_u[geom.orig_ptr];
        let mut at = 0usize;
        let mut visits = 0u64;
        let targets = [n / 4, n / 2, (3 * n) / 4];
        let mut next_lane = 1usize;
        while at < n {
            while next_lane < 4 && at >= targets[next_lane - 1] {
                lane_ends[next_lane - 1] = at;
                lane_starts[next_lane] = j;
                next_lane += 1;
            }
            let len = word_lens[raw_code[j as usize] as usize];
            at += len;
            visits += 1;
            j = raw_next[j as usize];
        }
        while next_lane < 4 {
            lane_ends[next_lane - 1] = n;
            lane_starts[next_lane] = j;
            next_lane += 1;
        }
        lane_ends[3] = n;

        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if slots.len() <= code_cap {
            let e = raw_next
                .iter()
                .zip(raw_code.iter())
                .map(|(&nx, &c)| (c << bits) | nx)
                .collect();
            (e, Vec::new())
        } else {
            (raw_next, raw_code)
        };

        Self {
            n,
            bits,
            edges,
            extra,
            slots,
            overflow_spans,
            overflow_bytes,
            lane_starts,
            lane_ends,
            visits,
        }
    }

    pub fn total_bytes(&self) -> usize {
        self.edges.len() * 4
            + self.extra.len() * 4
            + self.slots.len() * std::mem::size_of::<Inline16Slot>()
            + self.overflow_spans.len() * 8
            + self.overflow_bytes.len()
    }
}

#[inline(always)]
fn emit_open_slot(
    slot: &Inline16Slot,
    overflow_spans: &[u64],
    overflow_bytes: &[u8],
    out: &mut [u8],
    p: &mut usize,
    end: usize,
) {
    if slot.len != u8::MAX {
        let len = slot.len as usize;
        let rem = end - *p;
        if len <= rem {
            out[*p..*p + len].copy_from_slice(&slot.bytes[..len]);
            *p += len;
        } else {
            out[*p..end].copy_from_slice(&slot.bytes[..rem]);
            *p = end;
        }
    } else {
        let oidx = u32::from_le_bytes([slot.bytes[0], slot.bytes[1], slot.bytes[2], slot.bytes[3]])
            as usize;
        let sp = overflow_spans[oidx];
        let s = sp as u32 as usize;
        let len = (sp >> 32) as usize;
        let rem = end - *p;
        if len <= rem {
            out[*p..*p + len].copy_from_slice(&overflow_bytes[s..s + len]);
            *p += len;
        } else {
            out[*p..end].copy_from_slice(&overflow_bytes[s..s + rem]);
            *p = end;
        }
    }
}

#[inline(never)]
pub fn consume_open_control_4lane(rep: &OpenControl4, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + 32, 0);
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let slots = &rep.slots;
    let ov_spans = &rep.overflow_spans;
    let ov_bytes = &rep.overflow_bytes;

    let mut j = rep.lane_starts;
    let mut p = [0, rep.lane_ends[0], rep.lane_ends[1], rep.lane_ends[2]];
    let ends = rep.lane_ends;

    if extra.is_empty() {
        while p[0] < ends[0] && p[1] < ends[1] && p[2] < ends[2] && p[3] < ends[3] {
            let e0 = edges[j[0] as usize];
            let e1 = edges[j[1] as usize];
            let e2 = edges[j[2] as usize];
            let e3 = edges[j[3] as usize];
            j[0] = e0 & mask;
            j[1] = e1 & mask;
            j[2] = e2 & mask;
            j[3] = e3 & mask;
            emit_open_slot(
                &slots[(e0 >> bits) as usize],
                ov_spans,
                ov_bytes,
                out,
                &mut p[0],
                ends[0],
            );
            emit_open_slot(
                &slots[(e1 >> bits) as usize],
                ov_spans,
                ov_bytes,
                out,
                &mut p[1],
                ends[1],
            );
            emit_open_slot(
                &slots[(e2 >> bits) as usize],
                ov_spans,
                ov_bytes,
                out,
                &mut p[2],
                ends[2],
            );
            emit_open_slot(
                &slots[(e3 >> bits) as usize],
                ov_spans,
                ov_bytes,
                out,
                &mut p[3],
                ends[3],
            );
        }
        for lane in 0..4 {
            while p[lane] < ends[lane] {
                let e = edges[j[lane] as usize];
                j[lane] = e & mask;
                emit_open_slot(
                    &slots[(e >> bits) as usize],
                    ov_spans,
                    ov_bytes,
                    out,
                    &mut p[lane],
                    ends[lane],
                );
            }
        }
    } else {
        while p[0] < ends[0] && p[1] < ends[1] && p[2] < ends[2] && p[3] < ends[3] {
            let e0 = edges[j[0] as usize];
            let c0 = extra[j[0] as usize];
            let e1 = edges[j[1] as usize];
            let c1 = extra[j[1] as usize];
            let e2 = edges[j[2] as usize];
            let c2 = extra[j[2] as usize];
            let e3 = edges[j[3] as usize];
            let c3 = extra[j[3] as usize];
            j[0] = e0 & mask;
            j[1] = e1 & mask;
            j[2] = e2 & mask;
            j[3] = e3 & mask;
            emit_open_slot(
                &slots[c0 as usize],
                ov_spans,
                ov_bytes,
                out,
                &mut p[0],
                ends[0],
            );
            emit_open_slot(
                &slots[c1 as usize],
                ov_spans,
                ov_bytes,
                out,
                &mut p[1],
                ends[1],
            );
            emit_open_slot(
                &slots[c2 as usize],
                ov_spans,
                ov_bytes,
                out,
                &mut p[2],
                ends[2],
            );
            emit_open_slot(
                &slots[c3 as usize],
                ov_spans,
                ov_bytes,
                out,
                &mut p[3],
                ends[3],
            );
        }
        for lane in 0..4 {
            while p[lane] < ends[lane] {
                let e = edges[j[lane] as usize];
                let c = extra[j[lane] as usize];
                j[lane] = e & mask;
                emit_open_slot(
                    &slots[c as usize],
                    ov_spans,
                    ov_bytes,
                    out,
                    &mut p[lane],
                    ends[lane],
                );
            }
        }
    }
    out.truncate(n);
}

/// Selective `top_3gram` hybrid representation (`S_tau(A)` shortcuts + fallback).
pub struct Top3SelectiveMap {
    pub n: usize,
    pub orig_ptr: usize,
    pub a_lo: u32,
    pub a_len: u32,
    pub tau: usize,
    pub bits: u32,
    /// `u32::MAX` marks a skipped (uncontracted) anchor row; otherwise `(code << bits) | next_u`
    /// (or `next_u` when `extra` is non-empty, with `extra[u] = code`).
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
    pub trie_steps: u64,
    pub expanded_nodes: u64,
    pub u1_bytes: usize,
    pub short_hits: u64,
    pub short_bytes: u64,
    pub fb_steps: u64,
}

impl Top3SelectiveMap {
    pub fn build(geom: &BlockGeom, tau: usize) -> Self {
        let trie = build_pruned_backward_trie(geom, geom.top3, tau);
        let a_lo = trie.a_lo;
        let a_hi = trie.a_hi;
        let m = a_hi - a_lo;
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut spans = Vec::with_capacity(trie.words.len());
        let mut spelling = Vec::with_capacity(trie.dict_spelling_bytes + 32);
        for w in &trie.words {
            let start = spelling.len() as u32;
            let len = w.len() as u32;
            spelling.extend_from_slice(w);
            spans.push((u64::from(len) << 32) | u64::from(start));
        }
        spelling.resize(spelling.len() + 32, 0);

        // Reserve `u32::MAX` as skipped sentinel -> requires `spans.len() < (1 << (32 - bits))`.
        let code_cap = (1usize << (32 - bits)).saturating_sub(1);
        let mut edges = vec![u32::MAX; m];
        let mut extra = if spans.len() <= code_cap {
            Vec::new()
        } else {
            vec![0u32; m]
        };
        for (u, entry) in trie.row_shortcut.iter().enumerate() {
            if let Some((dst_u, wid)) = *entry {
                if extra.is_empty() {
                    edges[u] = (wid << bits) | dst_u;
                } else {
                    edges[u] = dst_u;
                    extra[u] = wid;
                }
            }
        }

        // Exact orbit visit/coverage accounting (no timing).
        let a_lo_u32 = a_lo as u32;
        let a_len_u32 = m as u32;
        let mask_bits = (1u32 << bits) - 1;
        let mut rem = geom.n;
        let mut y = geom.orig_ptr as u32;
        let mut short_hits = 0u64;
        let mut short_bytes = 0u64;
        let mut fb_steps = 0u64;
        while rem > 0 {
            let rel = y.wrapping_sub(a_lo_u32);
            if rel < a_len_u32 {
                let edge = edges[rel as usize];
                if edge != u32::MAX {
                    let code = if extra.is_empty() {
                        edge >> bits
                    } else {
                        extra[rel as usize]
                    } as usize;
                    let len = (spans[code] >> 32) as usize;
                    let take = len.min(rem);
                    short_hits += 1;
                    short_bytes += take as u64;
                    rem -= take;
                    y = a_lo_u32 + (edge & mask_bits);
                    continue;
                }
            }
            fb_steps += 1;
            rem -= 1;
            y = geom.fl[y as usize];
        }

        Self {
            n: geom.n,
            orig_ptr: geom.orig_ptr,
            a_lo: a_lo_u32,
            a_len: a_len_u32,
            tau,
            bits,
            edges,
            extra,
            spans,
            spelling,
            trie_steps: trie.trie_steps,
            expanded_nodes: trie.expanded_nodes,
            u1_bytes: trie.u1_bytes,
            short_hits,
            short_bytes,
            fb_steps,
        }
    }

    pub fn shortcut_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4 + self.spans.len() * 8 + self.spelling.len()
    }
}

/// Dense packed `u32` `FL` base representation (`4n` bytes): `(f_byte << 20) | fl[x]`.
pub struct DenseFl {
    pub n: usize,
    pub orig_ptr: usize,
    pub base: Vec<u32>,
    pub lane_starts: [usize; 4],
    pub lane_ends: [usize; 4],
}

impl DenseFl {
    pub fn build(geom: &BlockGeom) -> Result<Self, HybridContractError> {
        if geom.n >= MAX_UNIFIED_N {
            return Err(HybridContractError::UnifiedDomainOverflow { n: geom.n });
        }
        let n = geom.n;
        let mut base = Vec::with_capacity(n);
        for i in 0..n {
            base.push((u32::from(geom.f_byte[i]) << 20) | geom.fl[i]);
        }
        let (lane_starts, lane_ends) = compute_4lane_arcs(&geom.fl, geom.orig_ptr, n);
        Ok(Self {
            n,
            orig_ptr: geom.orig_ptr,
            base,
            lane_starts,
            lane_ends,
        })
    }

    pub fn total_bytes(&self) -> usize {
        self.base.len() * 4
    }
}

pub fn compute_4lane_arcs(fl: &[u32], orig_ptr: usize, n: usize) -> ([usize; 4], [usize; 4]) {
    let q = n / 4;
    let r = n % 4;
    let mut starts = [orig_ptr; 4];
    let mut ends = [0usize; 4];
    let mut cur = orig_ptr;
    let mut acc = 0usize;
    for j in 0..4 {
        let len = q + usize::from(j < r);
        starts[j] = cur;
        acc += len;
        ends[j] = acc;
        for _ in 0..len {
            cur = fl[cur] as usize;
        }
    }
    (starts, ends)
}

#[inline(never)]
pub fn consume_fl_1lane(fl: &DenseFl, out: &mut Vec<u8>) {
    let n = fl.n;
    out.resize(n, 0);
    let base = &fl.base;
    let mut x = fl.orig_ptr;
    for slot in out.iter_mut().take(n) {
        let e = base[x];
        *slot = (e >> 20) as u8;
        x = (e & ROW_MASK_20) as usize;
    }
}

#[inline(never)]
pub fn consume_fl_4lane(fl: &DenseFl, out: &mut Vec<u8>) {
    let n = fl.n;
    out.resize(n, 0);
    let base = &fl.base;
    let mut x0 = fl.lane_starts[0];
    let mut x1 = fl.lane_starts[1];
    let mut x2 = fl.lane_starts[2];
    let mut x3 = fl.lane_starts[3];
    let mut p0 = 0usize;
    let mut p1 = fl.lane_ends[0];
    let mut p2 = fl.lane_ends[1];
    let mut p3 = fl.lane_ends[2];
    let e0_end = fl.lane_ends[0];
    let e1_end = fl.lane_ends[1];
    let e2_end = fl.lane_ends[2];
    let e3_end = fl.lane_ends[3];

    let min_steps = (e0_end - p0)
        .min(e1_end - p1)
        .min(e2_end - p2)
        .min(e3_end - p3);
    for _ in 0..min_steps {
        let a0 = base[x0];
        let a1 = base[x1];
        let a2 = base[x2];
        let a3 = base[x3];
        out[p0] = (a0 >> 20) as u8;
        out[p1] = (a1 >> 20) as u8;
        out[p2] = (a2 >> 20) as u8;
        out[p3] = (a3 >> 20) as u8;
        x0 = (a0 & ROW_MASK_20) as usize;
        x1 = (a1 & ROW_MASK_20) as usize;
        x2 = (a2 & ROW_MASK_20) as usize;
        x3 = (a3 & ROW_MASK_20) as usize;
        p0 += 1;
        p1 += 1;
        p2 += 1;
        p3 += 1;
    }
    while p0 < e0_end {
        let a = base[x0];
        out[p0] = (a >> 20) as u8;
        x0 = (a & ROW_MASK_20) as usize;
        p0 += 1;
    }
    while p1 < e1_end {
        let a = base[x1];
        out[p1] = (a >> 20) as u8;
        x1 = (a & ROW_MASK_20) as usize;
        p1 += 1;
    }
    while p2 < e2_end {
        let a = base[x2];
        out[p2] = (a >> 20) as u8;
        x2 = (a & ROW_MASK_20) as usize;
        p2 += 1;
    }
    while p3 < e3_end {
        let a = base[x3];
        out[p3] = (a >> 20) as u8;
        x3 = (a & ROW_MASK_20) as usize;
        p3 += 1;
    }
}

/// Selective `top_3gram` hybrid consumer with dense `FL` (`4n`) fallback.
#[inline(never)]
pub fn consume_top3_sel_fl(sel: &Top3SelectiveMap, fl: &DenseFl, out: &mut Vec<u8>) {
    let n = sel.n;
    out.resize(n + 32, 0);
    let a_lo = sel.a_lo;
    let a_len = sel.a_len;
    let bits = sel.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &sel.edges;
    let extra = &sel.extra;
    let spans = &sel.spans;
    let spelling = &sel.spelling;
    let base = &fl.base;

    let mut at = 0usize;
    let mut y = sel.orig_ptr as u32;
    while at < n {
        let rel = y.wrapping_sub(a_lo);
        if rel < a_len {
            let mut u = rel;
            loop {
                let edge = edges[u as usize];
                if edge == u32::MAX {
                    y = a_lo + u;
                    break;
                }
                let code = if extra.is_empty() {
                    edge >> bits
                } else {
                    extra[u as usize]
                } as usize;
                let sp = spans[code];
                let len = (sp >> 32) as usize;
                let s = sp as u32 as usize;
                if at + len <= n {
                    copy_chunks_32(spelling, s, len, out, &mut at);
                } else {
                    let rem = n - at;
                    out[at..n].copy_from_slice(&spelling[s..s + rem]);
                    at = n;
                    break;
                }
                if at >= n {
                    break;
                }
                u = edge & mask;
            }
            if at >= n {
                break;
            }
        }
        // Fallback leg in `DenseFl` until re-entering `A = [a_lo, a_lo + a_len)`.
        loop {
            let e = base[y as usize];
            out[at] = (e >> 20) as u8;
            at += 1;
            y = e & ROW_MASK_20;
            if at >= n || y.wrapping_sub(a_lo) < a_len {
                break;
            }
        }
    }
    out.truncate(n);
}

/// Selective `top_3gram` hybrid consumer with compact `O(r)` `MoveD2Fl` fallback (zero `4n` array).
#[inline(never)]
pub fn consume_top3_sel_move(sel: &Top3SelectiveMap, mv: &MoveD2Fl, out: &mut Vec<u8>) {
    let n = sel.n;
    out.resize(n + 32, 0);
    let a_lo = sel.a_lo;
    let a_len = sel.a_len;
    let bits = sel.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &sel.edges;
    let extra = &sel.extra;
    let spans = &sel.spans;
    let spelling = &sel.spelling;
    let bands = &mv.bands;

    let mut at = 0usize;
    let mut y = sel.orig_ptr as u32;
    while at < n {
        let rel = y.wrapping_sub(a_lo);
        if rel < a_len {
            let mut u = rel;
            loop {
                let edge = edges[u as usize];
                if edge == u32::MAX {
                    y = a_lo + u;
                    break;
                }
                let code = if extra.is_empty() {
                    edge >> bits
                } else {
                    extra[u as usize]
                } as usize;
                let sp = spans[code];
                let len = (sp >> 32) as usize;
                let s = sp as u32 as usize;
                if at + len <= n {
                    copy_chunks_32(spelling, s, len, out, &mut at);
                } else {
                    let rem = n - at;
                    out[at..n].copy_from_slice(&spelling[s..s + rem]);
                    at = n;
                    break;
                }
                if at >= n {
                    break;
                }
                u = edge & mask;
            }
            if at >= n {
                break;
            }
        }
        // Fallback leg in compact `MoveD2Fl` until re-entering `A = [a_lo, a_lo + a_len)`.
        let (mut b, mut off) = mv.find_band(y);
        loop {
            let mb = bands[b];
            out[at] = mb.sym as u8;
            at += 1;
            let mut nb = mb.dest_band as usize;
            let mut noff = mb.dest_off + off;
            let mut blen = bands[nb + 1].start - bands[nb].start;
            while noff >= blen {
                noff -= blen;
                nb += 1;
                blen = bands[nb + 1].start - bands[nb].start;
            }
            b = nb;
            off = noff;
            y = bands[b].start + off;
            if at >= n || y.wrapping_sub(a_lo) < a_len {
                break;
            }
        }
    }
    out.truncate(n);
}

// ============================================================================
// Part 5: Q2 Branchless Unified-Table Tagged-`FL` Hybrids (Theorem 3)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectorKind {
    /// Pure BWT `F`-interval selector (zero orbit walk).
    BwtInterval,
    /// Orbit-aware non-overlapping greedy oracle selector.
    OrbitGreedy,
}

#[derive(Clone, Copy)]
#[repr(C, align(16))]
pub struct Slot16 {
    pub bytes: [u8; 15],
    pub len: u8,
}

#[derive(Clone, Copy)]
#[repr(C, align(32))]
pub struct Slot32 {
    pub bytes: [u8; 31],
    pub len: u8,
}

/// Exact structural telemetry for a `UnifiedTagFl` instance.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnifiedStats {
    pub dict_shortcuts: usize,
    pub total_bytes: usize,
    pub base_bytes: usize,
    pub dict_bytes: usize,
    pub build_ms: f64,
    pub visits: u64,
    pub short_hits: u64,
    pub short_bytes: u64,
    pub fb_steps: u64,
    pub min_assigned_reuse: usize,
    pub u1_bytes: usize,
}

struct BwtCand {
    lo: usize,
    hi: usize,
    len: usize,
    word: Vec<u8>,
}

/// Enumerate all right-maximal contiguous BWT `F`-intervals of length `k in 2..=max_len`
/// with width `>= tau`, using pure `F`-order forward refinement (zero orbit walk).
fn enumerate_bwt_candidates(geom: &BlockGeom, max_len: usize, tau: usize) -> Vec<BwtCand> {
    enumerate_bwt_candidates_exact(geom, max_len, tau)
}

fn enumerate_bwt_candidates_exact(geom: &BlockGeom, max_len: usize, tau: usize) -> Vec<BwtCand> {
    let mut cur: Vec<u32> = geom.fl.clone();
    let mut active: Vec<(usize, usize, usize)> = Vec::new();
    for c in 0..256 {
        if geom.counts[c] >= tau {
            active.push((geom.starts[c], geom.starts[c] + geom.counts[c], 1));
        }
    }
    let mut keep_spans: Vec<(usize, usize, usize)> = Vec::new();
    let mut next_active: Vec<(usize, usize, usize)> = Vec::new();

    for depth in 2..=max_len {
        next_active.clear();
        for &(lo, hi, prev_len) in &active {
            let mut dominated = false;
            let mut x = lo;
            while x < hi {
                let c = geom.f_byte[cur[x] as usize];
                let mut y = x + 1;
                while y < hi && geom.f_byte[cur[y] as usize] == c {
                    y += 1;
                }
                let w = y - x;
                if w >= tau {
                    if x == lo && y == hi {
                        dominated = true;
                    }
                    for slot in &mut cur[x..y] {
                        *slot = geom.fl[*slot as usize];
                    }
                    next_active.push((x, y, depth));
                }
                x = y;
            }
            if prev_len >= 2 && !dominated {
                keep_spans.push((lo, hi, prev_len));
            }
        }
        std::mem::swap(&mut active, &mut next_active);
        if active.is_empty() {
            break;
        }
    }
    for &(lo, hi, len) in &active {
        if len >= 2 {
            keep_spans.push((lo, hi, len));
        }
    }

    let mut out = Vec::with_capacity(keep_spans.len());
    for (lo, hi, len) in keep_spans {
        let mut word = Vec::with_capacity(len);
        let mut y = lo;
        for _ in 0..len {
            word.push(geom.f_byte[y]);
            y = geom.fl[y] as usize;
        }
        out.push(BwtCand { lo, hi, len, word });
    }
    out
}

/// Select up to `max_shortcuts` multi-byte shortcuts (`len in 2..=max_len`, reuse `>= tau`)
/// and produce `(base_u32, shortcut_words, min_assigned_reuse, u1_bytes)`.
fn select_unified_shortcuts(
    geom: &BlockGeom,
    max_shortcuts: usize,
    max_len: usize,
    tau: usize,
    selector: SelectorKind,
) -> (Vec<u32>, Vec<Vec<u8>>, usize, usize) {
    let n = geom.n;
    let cands = enumerate_bwt_candidates(geom, max_len, tau);

    // Default: every row is a 1-byte literal `(f_byte[x] << 20) | fl[x]`.
    let mut base: Vec<u32> = (0..n)
        .map(|i| (u32::from(geom.f_byte[i]) << 20) | geom.fl[i])
        .collect();
    let mut words: Vec<Vec<u8>> = Vec::with_capacity(max_shortcuts);

    match selector {
        SelectorKind::BwtInterval => {
            // Pure BWT F-interval lazy greedy: pick up to `max_shortcuts` intervals maximising
            // marginal gain `sum_{x in lo..hi} max(0, len - assigned_len[x])`.
            let mut assigned_len = vec![1u8; n];
            let mut heap: BinaryHeap<(usize, usize, usize)> =
                BinaryHeap::with_capacity(cands.len());
            for (idx, c) in cands.iter().enumerate() {
                let gain = (c.hi - c.lo) * (c.len - 1);
                heap.push((gain, c.len, idx));
            }
            let mut accepted_ids: Vec<(usize, usize, usize)> = Vec::new(); // (lo, hi, len)
            while words.len() < max_shortcuts {
                let Some((est, _, idx)) = heap.pop() else {
                    break;
                };
                if est == 0 {
                    break;
                }
                let c = &cands[idx];
                let mut actual_gain = 0usize;
                let mut gaining_rows = 0usize;
                for &al in &assigned_len[c.lo..c.hi] {
                    if c.len > al as usize {
                        actual_gain += c.len - al as usize;
                        gaining_rows += 1;
                    }
                }
                if gaining_rows < tau {
                    continue;
                }
                if actual_gain < est {
                    heap.push((actual_gain, c.len, idx));
                    continue;
                }
                let wid = (256 + words.len()) as u32;
                words.push(c.word.clone());
                accepted_ids.push((c.lo, c.hi, c.len));
                for x in c.lo..c.hi {
                    if c.len > assigned_len[x] as usize {
                        assigned_len[x] = c.len as u8;
                        let mut y = x;
                        for _ in 0..c.len {
                            y = geom.fl[y] as usize;
                        }
                        base[x] = (wid << 20) | (y as u32);
                    }
                }
            }
            let _ = accepted_ids;
        }
        SelectorKind::OrbitGreedy => {
            // Orbit-aware non-overlapping greedy oracle (Lead #5):
            // compute exact orbit positions along the cycle from `orig_ptr`.
            // Note: on periodic BWTs, `row_pos` records the first visit in `[0, period)`;
            // we map each row to its orbit index within the cycle starting at `orig_ptr`
            // (handling both single-cycle and periodic multi-cycle BWTs cleanly).
            let mut row_to_pos = vec![u32::MAX; n];
            let mut pos_to_row = Vec::with_capacity(n);
            let mut cur = geom.orig_ptr;
            for t in 0..n {
                if row_to_pos[cur] != u32::MAX {
                    break; // periodic cycle closed at period = t
                }
                row_to_pos[cur] = t as u32;
                pos_to_row.push(cur);
                cur = geom.fl[cur] as usize;
            }
            let period = pos_to_row.len();
            let mut covered = vec![false; period];

            let mut heap: BinaryHeap<(usize, usize, usize)> =
                BinaryHeap::with_capacity(cands.len());
            for (idx, c) in cands.iter().enumerate() {
                let gain = (c.hi - c.lo) * (c.len - 1);
                heap.push((gain, c.len, idx));
            }
            let mut occ_pos = Vec::new();
            let mut picked_pos = Vec::new();

            while words.len() < max_shortcuts {
                let Some((est, _, idx)) = heap.pop() else {
                    break;
                };
                if est == 0 {
                    break;
                }
                let c = &cands[idx];
                occ_pos.clear();
                for &p in &row_to_pos[c.lo..c.hi] {
                    if p != u32::MAX {
                        occ_pos.push(p as usize);
                    }
                }
                occ_pos.sort_unstable();
                picked_pos.clear();
                let mut next_free = 0usize;
                for &t in &occ_pos {
                    if t < next_free || t + c.len > period {
                        continue;
                    }
                    if covered[t..t + c.len].iter().any(|&b| b) {
                        continue;
                    }
                    picked_pos.push(t);
                    next_free = t + c.len;
                }
                if picked_pos.len() < tau {
                    continue;
                }
                let actual_gain = picked_pos.len() * (c.len - 1);
                if actual_gain < est {
                    heap.push((actual_gain, c.len, idx));
                    continue;
                }
                let wid = (256 + words.len()) as u32;
                words.push(c.word.clone());
                for &t in &picked_pos {
                    covered[t..t + c.len].fill(true);
                    let x = pos_to_row[t];
                    let target = if t + c.len < period {
                        pos_to_row[t + c.len]
                    } else {
                        pos_to_row[(t + c.len) % period]
                    };
                    base[x] = (wid << 20) | (target as u32);
                }
            }
        }
    }

    // Post-check exact assigned reuse count per shortcut slot: revert any overridden slot
    // whose surviving assigned count dropped below `tau` back to literal `f_byte`, ensuring
    // `min_assigned_reuse >= tau` and `u1_bytes == 0` unconditionally!
    let mut use_cnt = vec![0usize; words.len()];
    for &e in &base {
        let id = (e >> 20) as usize;
        if id >= 256 {
            use_cnt[id - 256] += 1;
        }
    }
    let mut remap: Vec<Option<u32>> = vec![None; words.len()];
    let mut kept_words: Vec<Vec<u8>> = Vec::with_capacity(words.len());
    let mut min_reuse = usize::MAX;
    let mut u1_bytes = 0usize;
    for (i, w) in words.into_iter().enumerate() {
        if use_cnt[i] >= tau {
            let new_id = (256 + kept_words.len()) as u32;
            remap[i] = Some(new_id);
            min_reuse = min_reuse.min(use_cnt[i]);
            if use_cnt[i] == 1 {
                u1_bytes += w.len();
            }
            kept_words.push(w);
        }
    }
    for (x, e) in base.iter_mut().enumerate() {
        let id = (*e >> 20) as usize;
        if id >= 256 {
            if let Some(new_id) = remap[id - 256] {
                *e = (new_id << 20) | (*e & ROW_MASK_20);
            } else {
                *e = (u32::from(geom.f_byte[x]) << 20) | geom.fl[x];
            }
        }
    }
    if kept_words.is_empty() {
        min_reuse = 0;
    }

    (base, kept_words, min_reuse, u1_bytes)
}

/// Branchless 16-byte unified-table tagged-`FL` hybrid (`W = 16`, `D <= 2048` or `4096`).
pub struct UnifiedTagFl16 {
    pub n: usize,
    pub orig_ptr: usize,
    pub base: Vec<u32>,
    pub dict: Vec<Slot16>,
    pub lane_starts: [usize; 4],
    pub lane_ends: [usize; 4],
    pub stats: UnifiedStats,
}

impl UnifiedTagFl16 {
    pub fn build(
        geom: &BlockGeom,
        max_dict: usize,
        tau: usize,
        selector: SelectorKind,
    ) -> Result<Self, HybridContractError> {
        if geom.n >= MAX_UNIFIED_N {
            return Err(HybridContractError::UnifiedDomainOverflow { n: geom.n });
        }
        assert!((256..=4096).contains(&max_dict));
        let t0 = Instant::now();
        let (base, words, min_reuse, u1_bytes) =
            select_unified_shortcuts(geom, max_dict - 256, 15, tau, selector);
        let mut dict = Vec::with_capacity(256 + words.len());
        for c in 0..256usize {
            let mut bytes = [0u8; 15];
            bytes[0] = c as u8;
            dict.push(Slot16 { bytes, len: 1 });
        }
        for w in &words {
            let mut bytes = [0u8; 15];
            bytes[..w.len()].copy_from_slice(w);
            dict.push(Slot16 {
                bytes,
                len: w.len() as u8,
            });
        }
        let build_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let (lane_starts, lane_ends) = compute_4lane_arcs(&geom.fl, geom.orig_ptr, geom.n);

        // Exact walk visit & coverage census.
        let mut rem = geom.n;
        let mut x = geom.orig_ptr;
        let mut visits = 0u64;
        let mut short_hits = 0u64;
        let mut short_bytes = 0u64;
        let mut fb_steps = 0u64;
        while rem > 0 {
            let e = base[x];
            let id = (e >> 20) as usize;
            let len = dict[id].len as usize;
            let take = len.min(rem);
            visits += 1;
            if id >= 256 {
                short_hits += 1;
                short_bytes += take as u64;
            } else {
                fb_steps += 1;
            }
            rem -= take;
            x = (e & ROW_MASK_20) as usize;
        }
        let base_bytes = base.len() * 4;
        let dict_bytes = dict.len() * std::mem::size_of::<Slot16>();
        let stats = UnifiedStats {
            dict_shortcuts: words.len(),
            total_bytes: base_bytes + dict_bytes,
            base_bytes,
            dict_bytes,
            build_ms,
            visits,
            short_hits,
            short_bytes,
            fb_steps,
            min_assigned_reuse: min_reuse,
            u1_bytes,
        };
        Ok(Self {
            n: geom.n,
            orig_ptr: geom.orig_ptr,
            base,
            dict,
            lane_starts,
            lane_ends,
            stats,
        })
    }
}

#[inline(never)]
pub fn consume_uni16_1lane(rep: &UnifiedTagFl16, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + 16, 0);
    let base = &rep.base;
    let dict = &rep.dict;
    let mut x = rep.orig_ptr;
    let mut p = 0usize;
    let lim = n;
    while p < lim {
        let e = base[x];
        let slot = &dict[(e >> 20) as usize];
        x = (e & ROW_MASK_20) as usize;
        out[p..p + 15].copy_from_slice(&slot.bytes);
        p += slot.len as usize;
    }
    out.truncate(n);
}

#[inline(never)]
pub fn consume_uni16_4lane(rep: &UnifiedTagFl16, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + 16, 0);
    let base = &rep.base;
    let dict = &rep.dict;
    let mut x0 = rep.lane_starts[0];
    let mut x1 = rep.lane_starts[1];
    let mut x2 = rep.lane_starts[2];
    let mut x3 = rep.lane_starts[3];
    let mut p0 = 0usize;
    let mut p1 = rep.lane_ends[0];
    let mut p2 = rep.lane_ends[1];
    let mut p3 = rep.lane_ends[2];
    let e0 = rep.lane_ends[0];
    let e1 = rep.lane_ends[1];
    let e2 = rep.lane_ends[2];
    let e3 = rep.lane_ends[3];
    let l0 = e0.saturating_sub(15);
    let l1 = e1.saturating_sub(15);
    let l2 = e2.saturating_sub(15);
    let l3 = e3.saturating_sub(15);

    while p0 <= l0 && p1 <= l1 && p2 <= l2 && p3 <= l3 {
        let a0 = base[x0];
        let a1 = base[x1];
        let a2 = base[x2];
        let a3 = base[x3];
        x0 = (a0 & ROW_MASK_20) as usize;
        x1 = (a1 & ROW_MASK_20) as usize;
        x2 = (a2 & ROW_MASK_20) as usize;
        x3 = (a3 & ROW_MASK_20) as usize;
        let s0 = &dict[(a0 >> 20) as usize];
        let s1 = &dict[(a1 >> 20) as usize];
        let s2 = &dict[(a2 >> 20) as usize];
        let s3 = &dict[(a3 >> 20) as usize];
        out[p0..p0 + 15].copy_from_slice(&s0.bytes);
        p0 += s0.len as usize;
        out[p1..p1 + 15].copy_from_slice(&s1.bytes);
        p1 += s1.len as usize;
        out[p2..p2 + 15].copy_from_slice(&s2.bytes);
        p2 += s2.len as usize;
        out[p3..p3 + 15].copy_from_slice(&s3.bytes);
        p3 += s3.len as usize;
    }

    let finish = |mut x: usize, mut p: usize, end: usize, lim: usize, out: &mut [u8]| {
        while p <= lim {
            let a = base[x];
            x = (a & ROW_MASK_20) as usize;
            let s = &dict[(a >> 20) as usize];
            out[p..p + 15].copy_from_slice(&s.bytes);
            p += s.len as usize;
        }
        while p < end {
            let a = base[x];
            x = (a & ROW_MASK_20) as usize;
            let s = &dict[(a >> 20) as usize];
            let take = (s.len as usize).min(end - p);
            out[p..p + take].copy_from_slice(&s.bytes[..take]);
            p += take;
        }
    };
    finish(x0, p0, e0, l0, out);
    finish(x1, p1, e1, l1, out);
    finish(x2, p2, e2, l2, out);
    finish(x3, p3, e3, l3, out);
    out.truncate(n);
}

/// Branched dispatch control (`if id < 256` fast 1-byte store vs 15-byte shortcut copy)
/// using the exact same `UnifiedTagFl16` data (isolating branchless-vs-branched dispatch cost).
#[inline(never)]
pub fn consume_branch_tag16_4lane(rep: &UnifiedTagFl16, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + 16, 0);
    let base = &rep.base;
    let dict = &rep.dict;
    let mut x0 = rep.lane_starts[0];
    let mut x1 = rep.lane_starts[1];
    let mut x2 = rep.lane_starts[2];
    let mut x3 = rep.lane_starts[3];
    let mut p0 = 0usize;
    let mut p1 = rep.lane_ends[0];
    let mut p2 = rep.lane_ends[1];
    let mut p3 = rep.lane_ends[2];
    let e0 = rep.lane_ends[0];
    let e1 = rep.lane_ends[1];
    let e2 = rep.lane_ends[2];
    let e3 = rep.lane_ends[3];
    let l0 = e0.saturating_sub(15);
    let l1 = e1.saturating_sub(15);
    let l2 = e2.saturating_sub(15);
    let l3 = e3.saturating_sub(15);

    #[inline(always)]
    fn step_branched(a: u32, dict: &[Slot16], out: &mut [u8], p: &mut usize) {
        let id = (a >> 20) as usize;
        if id < 256 {
            out[*p] = id as u8;
            *p += 1;
        } else {
            let s = &dict[id];
            out[*p..*p + 15].copy_from_slice(&s.bytes);
            *p += s.len as usize;
        }
    }

    while p0 <= l0 && p1 <= l1 && p2 <= l2 && p3 <= l3 {
        let a0 = base[x0];
        let a1 = base[x1];
        let a2 = base[x2];
        let a3 = base[x3];
        x0 = (a0 & ROW_MASK_20) as usize;
        x1 = (a1 & ROW_MASK_20) as usize;
        x2 = (a2 & ROW_MASK_20) as usize;
        x3 = (a3 & ROW_MASK_20) as usize;
        step_branched(a0, dict, out, &mut p0);
        step_branched(a1, dict, out, &mut p1);
        step_branched(a2, dict, out, &mut p2);
        step_branched(a3, dict, out, &mut p3);
    }

    let finish = |mut x: usize, mut p: usize, end: usize, lim: usize, out: &mut [u8]| {
        while p <= lim {
            let a = base[x];
            x = (a & ROW_MASK_20) as usize;
            step_branched(a, dict, out, &mut p);
        }
        while p < end {
            let a = base[x];
            x = (a & ROW_MASK_20) as usize;
            let s = &dict[(a >> 20) as usize];
            let take = (s.len as usize).min(end - p);
            out[p..p + take].copy_from_slice(&s.bytes[..take]);
            p += take;
        }
    };
    finish(x0, p0, e0, l0, out);
    finish(x1, p1, e1, l1, out);
    finish(x2, p2, e2, l2, out);
    finish(x3, p3, e3, l3, out);
    out.truncate(n);
}

/// Branchless 32-byte unified-table tagged-`FL` hybrid (`W = 32`, `D <= 2048`, max len 31).
pub struct UnifiedTagFl32 {
    pub n: usize,
    pub orig_ptr: usize,
    pub base: Vec<u32>,
    pub dict: Vec<Slot32>,
    pub lane_starts: [usize; 4],
    pub lane_ends: [usize; 4],
    pub stats: UnifiedStats,
}

impl UnifiedTagFl32 {
    pub fn build(
        geom: &BlockGeom,
        max_dict: usize,
        tau: usize,
        selector: SelectorKind,
    ) -> Result<Self, HybridContractError> {
        if geom.n >= MAX_UNIFIED_N {
            return Err(HybridContractError::UnifiedDomainOverflow { n: geom.n });
        }
        assert!((256..=4096).contains(&max_dict));
        let t0 = Instant::now();
        let (base, words, min_reuse, u1_bytes) =
            select_unified_shortcuts(geom, max_dict - 256, 31, tau, selector);
        let mut dict = Vec::with_capacity(256 + words.len());
        for c in 0..256usize {
            let mut bytes = [0u8; 31];
            bytes[0] = c as u8;
            dict.push(Slot32 { bytes, len: 1 });
        }
        for w in &words {
            let mut bytes = [0u8; 31];
            bytes[..w.len()].copy_from_slice(w);
            dict.push(Slot32 {
                bytes,
                len: w.len() as u8,
            });
        }
        let build_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let (lane_starts, lane_ends) = compute_4lane_arcs(&geom.fl, geom.orig_ptr, geom.n);

        let mut rem = geom.n;
        let mut x = geom.orig_ptr;
        let mut visits = 0u64;
        let mut short_hits = 0u64;
        let mut short_bytes = 0u64;
        let mut fb_steps = 0u64;
        while rem > 0 {
            let e = base[x];
            let id = (e >> 20) as usize;
            let len = dict[id].len as usize;
            let take = len.min(rem);
            visits += 1;
            if id >= 256 {
                short_hits += 1;
                short_bytes += take as u64;
            } else {
                fb_steps += 1;
            }
            rem -= take;
            x = (e & ROW_MASK_20) as usize;
        }
        let base_bytes = base.len() * 4;
        let dict_bytes = dict.len() * std::mem::size_of::<Slot32>();
        let stats = UnifiedStats {
            dict_shortcuts: words.len(),
            total_bytes: base_bytes + dict_bytes,
            base_bytes,
            dict_bytes,
            build_ms,
            visits,
            short_hits,
            short_bytes,
            fb_steps,
            min_assigned_reuse: min_reuse,
            u1_bytes,
        };
        Ok(Self {
            n: geom.n,
            orig_ptr: geom.orig_ptr,
            base,
            dict,
            lane_starts,
            lane_ends,
            stats,
        })
    }
}

#[inline(never)]
pub fn consume_uni32_1lane(rep: &UnifiedTagFl32, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + 32, 0);
    let base = &rep.base;
    let dict = &rep.dict;
    let mut x = rep.orig_ptr;
    let mut p = 0usize;
    while p < n {
        let e = base[x];
        let slot = &dict[(e >> 20) as usize];
        x = (e & ROW_MASK_20) as usize;
        out[p..p + 31].copy_from_slice(&slot.bytes);
        p += slot.len as usize;
    }
    out.truncate(n);
}

#[inline(never)]
pub fn consume_uni32_4lane(rep: &UnifiedTagFl32, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + 32, 0);
    let base = &rep.base;
    let dict = &rep.dict;
    let mut x0 = rep.lane_starts[0];
    let mut x1 = rep.lane_starts[1];
    let mut x2 = rep.lane_starts[2];
    let mut x3 = rep.lane_starts[3];
    let mut p0 = 0usize;
    let mut p1 = rep.lane_ends[0];
    let mut p2 = rep.lane_ends[1];
    let mut p3 = rep.lane_ends[2];
    let e0 = rep.lane_ends[0];
    let e1 = rep.lane_ends[1];
    let e2 = rep.lane_ends[2];
    let e3 = rep.lane_ends[3];
    let l0 = e0.saturating_sub(31);
    let l1 = e1.saturating_sub(31);
    let l2 = e2.saturating_sub(31);
    let l3 = e3.saturating_sub(31);

    while p0 <= l0 && p1 <= l1 && p2 <= l2 && p3 <= l3 {
        let a0 = base[x0];
        let a1 = base[x1];
        let a2 = base[x2];
        let a3 = base[x3];
        x0 = (a0 & ROW_MASK_20) as usize;
        x1 = (a1 & ROW_MASK_20) as usize;
        x2 = (a2 & ROW_MASK_20) as usize;
        x3 = (a3 & ROW_MASK_20) as usize;
        let s0 = &dict[(a0 >> 20) as usize];
        let s1 = &dict[(a1 >> 20) as usize];
        let s2 = &dict[(a2 >> 20) as usize];
        let s3 = &dict[(a3 >> 20) as usize];
        out[p0..p0 + 31].copy_from_slice(&s0.bytes);
        p0 += s0.len as usize;
        out[p1..p1 + 31].copy_from_slice(&s1.bytes);
        p1 += s1.len as usize;
        out[p2..p2 + 31].copy_from_slice(&s2.bytes);
        p2 += s2.len as usize;
        out[p3..p3 + 31].copy_from_slice(&s3.bytes);
        p3 += s3.len as usize;
    }

    let finish = |mut x: usize, mut p: usize, end: usize, lim: usize, out: &mut [u8]| {
        while p <= lim {
            let a = base[x];
            x = (a & ROW_MASK_20) as usize;
            let s = &dict[(a >> 20) as usize];
            out[p..p + 31].copy_from_slice(&s.bytes);
            p += s.len as usize;
        }
        while p < end {
            let a = base[x];
            x = (a & ROW_MASK_20) as usize;
            let s = &dict[(a >> 20) as usize];
            let take = (s.len as usize).min(end - p);
            out[p..p + take].copy_from_slice(&s.bytes[..take]);
            p += take;
        }
    };
    finish(x0, p0, e0, l0, out);
    finish(x1, p1, e1, l1, out);
    finish(x2, p2, e2, l2, out);
    finish(x3, p3, e3, l3, out);
    out.truncate(n);
}

// ============================================================================
// Part 6: Stage 0 Exhaustive & Seeded Verifiers
// ============================================================================

#[derive(Clone, Debug, Default)]
pub struct Stage0Summary {
    pub exhaustive_bijections: usize,
    pub exhaustive_emit_checks: usize,
    pub seeded_bijections: usize,
    pub seeded_emit_checks: usize,
    pub thm2_finite_bwts: usize,
    pub thm2_finite_checks: usize,
    pub invalid_rejections_passed: usize,
}

fn next_permutation(a: &mut [usize]) -> bool {
    if a.len() < 2 {
        return false;
    }
    let mut i = a.len() - 2;
    while a[i] >= a[i + 1] {
        if i == 0 {
            return false;
        }
        i -= 1;
    }
    let mut j = a.len() - 1;
    while a[j] <= a[i] {
        j -= 1;
    }
    a.swap(i, j);
    a[i + 1..].reverse();
    true
}

fn build_shortcut(p: &[usize], label: &[u8], row: usize, steps: usize) -> Shortcut {
    let (word, target) = base_emit(p, label, row, steps);
    Shortcut {
        steps,
        target,
        word,
    }
}

/// Run Stage 0 exhaustive finite-bijection, seeded, Theorem 2 finite-BWT, and invalid-contract
/// verification (must pass with 0 failures).
pub fn run_stage0_verification() -> Stage0Summary {
    let mut sum = Stage0Summary::default();

    // 1. Exhaustive Theorem 1 across all 5,913 finite bijections n = 1..=7.
    for n in 1..=7usize {
        let mut p: Vec<usize> = (0..n).collect();
        loop {
            sum.exhaustive_bijections += 1;
            let labels = [
                (0..n).map(|i| b'a' + (i as u8)).collect::<Vec<u8>>(),
                (0..n).map(|i| b'0' + ((i % 2) as u8)).collect::<Vec<u8>>(),
                (0..n)
                    .map(|i| b'A' + (((i * 7 + p[i] * 3) % 5) as u8))
                    .collect::<Vec<u8>>(),
            ];
            for label in &labels {
                // 4 shortcut subset regimes: empty, full, even-only, straddling-wrap (steps = n+1).
                let regimes: [Vec<Option<Shortcut>>; 4] = [
                    vec![None; n],
                    (0..n)
                        .map(|r| Some(build_shortcut(&p, label, r, 2 + (r % 3))))
                        .collect(),
                    (0..n)
                        .map(|r| {
                            if r % 2 == 0 {
                                Some(build_shortcut(&p, label, r, 2 + (r % 4)))
                            } else {
                                None
                            }
                        })
                        .collect(),
                    (0..n)
                        .map(|r| {
                            if r == 0 || r == n - 1 {
                                Some(build_shortcut(&p, label, r, n + 1))
                            } else {
                                None
                            }
                        })
                        .collect(),
                ];
                for shortcuts in &regimes {
                    let h = HybridProduct {
                        n,
                        p: p.clone(),
                        label: label.clone(),
                        shortcuts: shortcuts.clone(),
                    };
                    validate_contract(&h).expect("valid constructed contract failed");
                    // Test all starting rows `x0` on cycle lengths `{0, 1, n-1, n, n+1, 2n+3}`.
                    let test_lens = [0, 1, n.saturating_sub(1), n, n + 1, 2 * n + 3];
                    for x0 in [0, n / 2, n - 1] {
                        for &len in &test_lens {
                            let (ref_out, ref_end) = base_emit(&p, label, x0, len);
                            let (hyb_out, hyb_end, st) = hybrid_emit(&h, x0, len);
                            assert_eq!(
                                hyb_out, ref_out,
                                "Thm1 emit mismatch n={n} x0={x0} L={len}"
                            );
                            assert_eq!(hyb_end, ref_end, "Thm1 end mismatch n={n} x0={x0} L={len}");
                            assert_eq!(
                                st.total_visits,
                                len - (st.short_bytes - st.short_hits),
                                "Thm1 visit conservation failed"
                            );
                            let (ml_out, ml_end) = hybrid_emit_multilane(&h, x0, len, 3);
                            assert_eq!(ml_out, ref_out, "Thm1 3-lane mismatch");
                            assert_eq!(ml_end, ref_end, "Thm1 3-lane end mismatch");
                            sum.exhaustive_emit_checks += 1;
                        }
                    }
                }
            }
            if !next_permutation(&mut p) {
                break;
            }
        }
    }
    assert_eq!(sum.exhaustive_bijections, 5_913);

    // 2. Seeded Theorem 1 stress check: 1,000 random multi-cycle bijections n in [8, 128].
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    for case in 0..1000usize {
        let n = 8 + (next_u64() as usize % 121);
        let mut p: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = (next_u64() as usize) % (i + 1);
            p.swap(i, j);
        }
        let periodic = case % 3 == 0;
        let label: Vec<u8> = if periodic {
            (0..n).map(|i| b'a' + ((i % 3) as u8)).collect()
        } else {
            (0..n).map(|_| (next_u64() & 0xFF) as u8).collect()
        };
        let mut shortcuts = vec![None; n];
        for (r, slot) in shortcuts.iter_mut().enumerate() {
            if next_u64() % 3 == 0 {
                let steps = 2 + (next_u64() as usize % 17);
                *slot = Some(build_shortcut(&p, &label, r, steps));
            }
        }
        let h = HybridProduct {
            n,
            p: p.clone(),
            label: label.clone(),
            shortcuts,
        };
        validate_contract(&h).expect("seeded valid contract failed");
        for _ in 0..4 {
            let x0 = (next_u64() as usize) % n;
            let len = (next_u64() as usize) % (2 * n + 5);
            let (ref_out, ref_end) = base_emit(&p, &label, x0, len);
            let (hyb_out, hyb_end, st) = hybrid_emit(&h, x0, len);
            assert_eq!(hyb_out, ref_out);
            assert_eq!(hyb_end, ref_end);
            assert_eq!(st.total_visits, len - (st.short_bytes - st.short_hits));
            let (ml_out, ml_end) = hybrid_emit_multilane(&h, x0, len, 4);
            assert_eq!(ml_out, ref_out);
            assert_eq!(ml_end, ref_end);
            sum.seeded_emit_checks += 1;
        }
        sum.seeded_bijections += 1;
    }

    // 3. Exhaustive Theorem 2 check on 2,048 binary BWTs (n = 4..=11) + 729 ternary BWTs (n = 6).
    let mut check_bwt = |text: &[u8]| {
        let (l, orig_ptr) = bwt_forward_text(text);
        let geom = BlockGeom::build(l, orig_ptr);
        assert_eq!(geom.decode_exact(), text);
        sum.thm2_finite_bwts += 1;
        for &tau in &[1usize, 2, 3, 4] {
            let trie = build_pruned_backward_trie(&geom, geom.top3, tau);
            let ref_map = build_complete_filtered_reference(&geom, geom.top3, tau);
            assert_eq!(trie.row_shortcut.len(), ref_map.len());
            if tau >= 2 {
                assert_eq!(trie.u1_bytes, 0, "Thm2 U1 != 0 for tau={tau}");
            }
            for (u, (got, exp)) in trie.row_shortcut.iter().zip(ref_map.iter()).enumerate() {
                match (got, exp) {
                    (None, None) => {}
                    (Some((du, wid)), Some((edu, ew))) => {
                        assert_eq!(du, edu, "Thm2 dest mismatch at u={u} tau={tau}");
                        assert_eq!(&trie.words[*wid as usize], ew, "Thm2 word mismatch");
                    }
                    _ => panic!(
                        "Thm2 presence mismatch on text={text:?} tau={tau} u={u}: got={got:?} exp={exp:?}"
                    ),
                }
            }
            sum.thm2_finite_checks += 1;
        }
    };
    for len in 4..=11usize {
        for mask in 0..(1usize << len) {
            let text: Vec<u8> = (0..len)
                .map(|b| if (mask >> b) & 1 == 0 { b'a' } else { b'b' })
                .collect();
            check_bwt(&text);
        }
    }
    for code in 0..729usize {
        let mut v = code;
        let mut text = vec![0u8; 6];
        for slot in &mut text {
            *slot = b'a' + (v % 3) as u8;
            v /= 3;
        }
        check_bwt(&text);
    }

    // 4. Invalid-contract rejection checks (8 explicit rejections).
    // (1) length mismatch
    assert_eq!(
        validate_contract(&HybridProduct {
            n: 2,
            p: vec![1],
            label: vec![b'a', b'b'],
            shortcuts: vec![None, None],
        }),
        Err(HybridContractError::LengthMismatch)
    );
    // (2) non-bijection
    assert_eq!(
        validate_contract(&HybridProduct {
            n: 2,
            p: vec![0, 0],
            label: vec![b'a', b'b'],
            shortcuts: vec![None, None],
        }),
        Err(HybridContractError::NotABijection)
    );
    // (3) p row out of range
    assert_eq!(
        validate_contract(&HybridProduct {
            n: 2,
            p: vec![2, 0],
            label: vec![b'a', b'b'],
            shortcuts: vec![None, None],
        }),
        Err(HybridContractError::RowOutOfRange(2))
    );
    // (4) shortcut steps < 2
    assert_eq!(
        validate_contract(&HybridProduct {
            n: 2,
            p: vec![1, 0],
            label: vec![b'a', b'b'],
            shortcuts: vec![
                Some(Shortcut {
                    steps: 1,
                    target: 1,
                    word: vec![b'a'],
                }),
                None,
            ],
        }),
        Err(HybridContractError::ShortcutStepsTooSmall { row: 0, steps: 1 })
    );
    // (5) word length mismatch
    assert_eq!(
        validate_contract(&HybridProduct {
            n: 2,
            p: vec![1, 0],
            label: vec![b'a', b'b'],
            shortcuts: vec![
                Some(Shortcut {
                    steps: 2,
                    target: 0,
                    word: vec![b'a'],
                }),
                None,
            ],
        }),
        Err(HybridContractError::ShortcutWordLenMismatch {
            row: 0,
            steps: 2,
            word_len: 1,
        })
    );
    // (6) target out of range
    assert_eq!(
        validate_contract(&HybridProduct {
            n: 2,
            p: vec![1, 0],
            label: vec![b'a', b'b'],
            shortcuts: vec![
                Some(Shortcut {
                    steps: 2,
                    target: 5,
                    word: vec![b'a', b'b'],
                }),
                None,
            ],
        }),
        Err(HybridContractError::RowOutOfRange(5))
    );
    // (7) wrong word byte
    assert_eq!(
        validate_contract(&HybridProduct {
            n: 2,
            p: vec![1, 0],
            label: vec![b'a', b'b'],
            shortcuts: vec![
                Some(Shortcut {
                    steps: 2,
                    target: 0,
                    word: vec![b'a', b'z'],
                }),
                None,
            ],
        }),
        Err(HybridContractError::ShortcutWordMismatch {
            row: 0,
            offset: 1,
            expected: b'b',
            got: b'z',
        })
    );
    // (8) wrong target coordinate
    assert_eq!(
        validate_contract(&HybridProduct {
            n: 2,
            p: vec![1, 0],
            label: vec![b'a', b'b'],
            shortcuts: vec![
                Some(Shortcut {
                    steps: 2,
                    target: 1,
                    word: vec![b'a', b'b'],
                }),
                None,
            ],
        }),
        Err(HybridContractError::ShortcutTargetMismatch {
            row: 0,
            expected: 0,
            got: 1,
        })
    );
    sum.invalid_rejections_passed = 8;

    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage0_all_contracts_and_theorems_pass() {
        let sum = run_stage0_verification();
        assert_eq!(sum.exhaustive_bijections, 5_913);
        assert_eq!(sum.seeded_bijections, 1_000);
        assert!(sum.thm2_finite_bwts > 2_000);
        assert_eq!(sum.invalid_rejections_passed, 8);
    }

    #[test]
    fn unified_tag_fl_exact_on_periodic_and_text_fixtures() {
        let fixtures: Vec<Vec<u8>> = vec![
            b"abacabacabacabacabacabacabac".to_vec(),
            b"the quick brown fox jumps over the lazy dog; the quick brown fox jumps again! "
                .repeat(12),
            br#"{"id":"Q42","claims":{"P31":"Q5","P106":"Q36180","P21":"Q6581097"}}"#.repeat(16),
        ];
        for text in fixtures {
            let (l, orig_ptr) = bwt_forward_text(&text);
            let geom = BlockGeom::build(l, orig_ptr);
            let fl = DenseFl::build(&geom).unwrap();
            let mv = MoveD2Fl::build(&geom, 2);
            let mut out = Vec::new();
            consume_fl_1lane(&fl, &mut out);
            assert_eq!(out, text);
            consume_fl_4lane(&fl, &mut out);
            assert_eq!(out, text);
            consume_move_d2_1lane(&mv, &mut out);
            assert_eq!(out, text);
            let c32 = CompleteTop3FlatC32::build(&geom);
            consume_complete_top3_flat_c32(&c32, &mut out);
            assert_eq!(out, text);
            let oc4 = OpenControl4::build(&geom);
            consume_open_control_4lane(&oc4, &mut out);
            assert_eq!(out, text);
            for &tau in &[2usize, 4] {
                let sel = Top3SelectiveMap::build(&geom, tau);
                consume_top3_sel_fl(&sel, &fl, &mut out);
                assert_eq!(out, text);
                consume_top3_sel_move(&sel, &mv, &mut out);
                assert_eq!(out, text);
            }
            for &sel_kind in &[SelectorKind::BwtInterval, SelectorKind::OrbitGreedy] {
                let u16 = UnifiedTagFl16::build(&geom, 2048, 4, sel_kind).unwrap();
                assert_eq!(u16.stats.u1_bytes, 0);
                consume_uni16_1lane(&u16, &mut out);
                assert_eq!(out, text);
                consume_uni16_4lane(&u16, &mut out);
                assert_eq!(out, text);
                consume_branch_tag16_4lane(&u16, &mut out);
                assert_eq!(out, text);
                let u32 = UnifiedTagFl32::build(&geom, 2048, 4, sel_kind).unwrap();
                assert_eq!(u32.stats.u1_bytes, 0);
                consume_uni32_1lane(&u32, &mut out);
                assert_eq!(out, text);
                consume_uni32_4lane(&u32, &mut out);
                assert_eq!(out, text);
            }
        }
    }
}
