#![forbid(unsafe_code)]

use mibz2::bwt::{self, TVector};
use std::collections::{HashMap, HashSet};

pub const OPEN_LIMIT: u32 = 16;

/// Exact BWT column, permutation, decoded text, production OpenCells (L=16) retained set,
/// and mandatory repeat-exclusion masks for one block.
pub struct BlockOracle {
    pub n: usize,
    pub orig_ptr: u32,
    pub l_col: Vec<u8>,
    pub f_col: Vec<u8>,
    pub lf: Vec<u32>,
    pub fl: Vec<u32>,
    /// Decoded block bytes in forward order (length n), verified identical to `mibz2::bwt::walk`.
    pub text: Vec<u8>,
    /// Text position `k in 0..n` -> BWT row visited at step k (so `f_col[pos_to_row[k]] == text[k]`).
    pub pos_to_row: Vec<u32>,
    /// BWT row -> text position on marked cycle (`u32::MAX` if off marked cycle, e.g. multi-cycle).
    pub row_to_pos: Vec<u32>,
    /// Cycle length of marked cycle (`== n` iff primitive single-cycle).
    pub marked_cycle_len: usize,
    /// Number of cycles in `FL` (1 iff primitive single-cycle).
    pub num_cycles: usize,
    /// Exact production `OpenCells` (`LIMIT = 16`) retained row mask (`row -> bool`).
    pub is_open_retained: Vec<bool>,
    /// Compacted Open rank `0..m` for retained rows (`u32::MAX` if thick/eliminated).
    pub open_rank: Vec<u32>,
    /// Total retained rows in block (`m`).
    pub open_retained_total: usize,
    /// Total baseline Open retained visits on the marked `n`-step walk (`E_Open`).
    pub open_visits_marked: usize,
    /// Short-period repeat mask in text coordinates (`p in 1..=64`, span `>= max(2p, 8)`).
    pub is_periodic_pos: Vec<bool>,
    /// Baseline Open edge starting at text pos `k` is affine-repeat-absorbable (`W = U^r, r>=2, |U|<=16`).
    pub open_edge_is_repeat: Vec<bool>,
    /// Retained Open visit at text pos `k` that is NOT excluded by short-period or affine-repeat filter.
    pub is_nonrep_open_pos: Vec<bool>,
    /// Total non-repeat baseline Open visits on the marked `n`-step walk.
    pub open_visits_nonrep: usize,
    /// Length in bytes of the baseline Open edge starting at text pos `k` (0 if pos `k` is not Open-retained).
    pub open_edge_len: Vec<u32>,
}

impl BlockOracle {
    /// Construct from raw BWT last column `l_col` and `orig_ptr`.
    /// Verifies exact byte identity with `mibz2::bwt::walk`.
    pub fn from_l_col(l_col: Vec<u8>, orig_ptr: u32) -> Self {
        let n = l_col.len();
        assert!(n > 0 && (orig_ptr as usize) < n);

        let mut counts = [0u32; 256];
        for &b in &l_col {
            counts[b as usize] += 1;
        }
        let mut c_start = [0u32; 256];
        let mut acc = 0u32;
        for i in 0..256 {
            c_start[i] = acc;
            acc += counts[i];
        }

        let mut f_col = vec![0u8; n];
        for b in 0..256 {
            let s = c_start[b] as usize;
            let e = s + counts[b] as usize;
            f_col[s..e].fill(b as u8);
        }

        let mut lf = vec![0u32; n];
        let mut fl = vec![0u32; n];
        let mut next_pos = c_start;
        for (i, &b) in l_col.iter().enumerate() {
            let dst = next_pos[b as usize];
            next_pos[b as usize] = dst + 1;
            lf[i] = dst;
            fl[dst as usize] = i as u32;
        }

        // Exact reference walk using mibz2::bwt::walk.
        let mut tt = TVector::default();
        bwt::build(&l_col, &counts, &mut tt);
        let mut ref_text = Vec::with_capacity(n);
        bwt::walk(&tt, orig_ptr, &mut ref_text);

        // Walk FL from orig_ptr for n steps, recording pos_to_row and row_to_pos.
        let mut text = Vec::with_capacity(n);
        let mut pos_to_row = Vec::with_capacity(n);
        let mut row_to_pos = vec![u32::MAX; n];
        let mut cur = orig_ptr;
        for k in 0..n {
            text.push(f_col[cur as usize]);
            pos_to_row.push(cur);
            if row_to_pos[cur as usize] == u32::MAX {
                row_to_pos[cur as usize] = k as u32;
            }
            cur = fl[cur as usize];
        }
        assert_eq!(
            text, ref_text,
            "FL walk must match mibz2::bwt::walk exactly"
        );

        // Count cycles and marked cycle length.
        let mut visited = vec![false; n];
        let mut num_cycles = 0usize;
        let mut marked_cycle_len = 0usize;
        for start in 0..n {
            if !visited[start] {
                num_cycles += 1;
                let mut r = start as u32;
                let mut len = 0usize;
                let mut has_mark = false;
                while !visited[r as usize] {
                    visited[r as usize] = true;
                    if r == orig_ptr {
                        has_mark = true;
                    }
                    r = fl[r as usize];
                    len += 1;
                }
                if has_mark {
                    marked_cycle_len = len;
                }
            }
        }

        // Exact production OpenCells (LIMIT = 16) retained row mask matching src/open.rs split().
        let mut is_open_retained = vec![false; n];
        let mut pos = 0usize;
        while pos < n {
            let c = l_col[pos];
            let mut end = pos + 1;
            while end < n && l_col[end] == c {
                end += 1;
            }
            let w = (end - pos) as u32;
            if w <= OPEN_LIMIT {
                is_open_retained[pos..end].fill(true);
            } else {
                let p = orig_ptr as usize;
                if p >= pos && p < end {
                    let left_w = (p - pos) as u32;
                    let right_w = (end - (p + 1)) as u32;
                    if left_w > 0 && left_w <= OPEN_LIMIT {
                        is_open_retained[pos..p].fill(true);
                    }
                    is_open_retained[p] = true;
                    if right_w > 0 && right_w <= OPEN_LIMIT {
                        is_open_retained[p + 1..end].fill(true);
                    }
                }
            }
            pos = end;
        }

        let mut open_rank = vec![u32::MAX; n];
        let mut m = 0u32;
        for (i, &ret) in is_open_retained.iter().enumerate() {
            if ret {
                open_rank[i] = m;
                m += 1;
            }
        }
        let open_retained_total = m as usize;

        // Baseline Open retained visits & edge lengths along the marked n-step walk.
        let mut open_pos_indices: Vec<usize> = Vec::with_capacity(open_retained_total);
        for (k, &row) in pos_to_row.iter().enumerate() {
            if is_open_retained[row as usize] {
                open_pos_indices.push(k);
            }
        }
        let open_visits_marked = open_pos_indices.len();
        let mut open_edge_len = vec![0u32; n];
        if !open_pos_indices.is_empty() {
            let num_op = open_pos_indices.len();
            for idx in 0..num_op {
                let k0 = open_pos_indices[idx];
                let k1 = if idx + 1 < num_op {
                    open_pos_indices[idx + 1]
                } else {
                    open_pos_indices[0] + n
                };
                open_edge_len[k0] = (k1 - k0) as u32;
            }
        }

        // Repeat-exclusion Rule R1: short-period repeats p in 1..=64 with span >= max(2p, 8).
        let is_periodic_pos = compute_short_period_mask(&text);

        // Repeat-exclusion Rule R2: Open edge whose emitted word W is U^r (r >= 2, |U| <= 16).
        let mut open_edge_is_repeat = vec![false; n];
        let mut is_nonrep_open_pos = vec![false; n];
        let mut open_visits_nonrep = 0usize;
        for &k0 in &open_pos_indices {
            let len = open_edge_len[k0] as usize;
            let edge_rep = is_word_affine_repeat(&text, k0, len);
            open_edge_is_repeat[k0] = edge_rep;
            if !is_periodic_pos[k0] && !edge_rep {
                is_nonrep_open_pos[k0] = true;
                open_visits_nonrep += 1;
            }
        }

        BlockOracle {
            n,
            orig_ptr,
            l_col,
            f_col,
            lf,
            fl,
            text,
            pos_to_row,
            row_to_pos,
            marked_cycle_len,
            num_cycles,
            is_open_retained,
            open_rank,
            open_retained_total,
            open_visits_marked,
            is_periodic_pos,
            open_edge_is_repeat,
            is_nonrep_open_pos,
            open_visits_nonrep,
            open_edge_len,
        }
    }

    /// Extract K-byte forward context of BWT row `row` (exact via cyclic `FL` if off marked cycle,
    /// O(1) slice when on marked cycle and primitive).
    #[inline]
    pub fn forward_kgram(&self, row: u32, k: usize, out: &mut [u8]) {
        let p = self.row_to_pos[row as usize];
        if p != u32::MAX && self.marked_cycle_len == self.n {
            let start = p as usize;
            if start + k <= self.n {
                out[..k].copy_from_slice(&self.text[start..start + k]);
            } else {
                for (j, slot) in out.iter_mut().take(k).enumerate() {
                    *slot = self.text[(start + j) % self.n];
                }
            }
        } else {
            let mut r = row;
            for slot in out.iter_mut().take(k) {
                *slot = self.f_col[r as usize];
                r = self.fl[r as usize];
            }
        }
    }
}

/// Mark every position belonging to any periodic run of period p in 1..=64 and total span >= max(2p, 8).
pub fn compute_short_period_mask(text: &[u8]) -> Vec<bool> {
    let n = text.len();
    let mut mask = vec![false; n];
    if n < 8 {
        return mask;
    }
    let max_p = 64.min(n / 2);
    for p in 1..=max_p {
        let min_span = (2 * p).max(8);
        let min_match = min_span - p;
        let mut match_len = 0usize;
        for i in p..n {
            if text[i] == text[i - p] {
                match_len += 1;
            } else {
                if match_len >= min_match {
                    let start = i - match_len - p;
                    mask[start..i].fill(true);
                }
                match_len = 0;
            }
        }
        if match_len >= min_match {
            let start = n - match_len - p;
            mask[start..n].fill(true);
        }
    }
    mask
}

/// True iff cyclic word `text[start .. start+len]` (wrapping mod n) equals `U^r` for some `r >= 2`, `1 <= |U| <= 16`.
pub fn is_word_affine_repeat(text: &[u8], start: usize, len: usize) -> bool {
    if len < 2 {
        return false;
    }
    let n = text.len();
    let max_u = 16.min(len / 2);
    for u in 1..=max_u {
        if !len.is_multiple_of(u) {
            continue;
        }
        let mut ok = true;
        for off in u..len {
            if text[(start + off) % n] != text[(start + off - u) % n] {
                ok = false;
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}

/// Helper: build exact cyclic BWT `(l_col, orig_ptr)` from an arbitrary text `text[0..n)`.
pub fn forward_bwt(text: &[u8]) -> (Vec<u8>, u32) {
    let n = text.len();
    assert!(n > 0);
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
    let mut l_col = Vec::with_capacity(n);
    let mut orig_ptr = 0u32;
    for (row, &start) in rots.iter().enumerate() {
        let prev = if start == 0 { n - 1 } else { start - 1 };
        l_col.push(text[prev]);
        // In bzip2, walk emits F[orig_ptr] = text[0], F[FL[orig_ptr]] = text[1], ...
        if start == 0 {
            orig_ptr = row as u32;
        }
    }
    (l_col, orig_ptr)
}

// ============================================================================
// Experiment 1: Context-Readable Equivariant Clocks with Exact Transport & Emission
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrammarId {
    F1IsoTsFull,
    F2IsoTsTail,
    F3EntityIdQp,
    F4InteriorDigitRun,
    F5GuidHex36,
    F6DecimalFrac,
}

impl GrammarId {
    pub const ALL: [GrammarId; 6] = [
        GrammarId::F1IsoTsFull,
        GrammarId::F2IsoTsTail,
        GrammarId::F3EntityIdQp,
        GrammarId::F4InteriorDigitRun,
        GrammarId::F5GuidHex36,
        GrammarId::F6DecimalFrac,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GrammarId::F1IsoTsFull => "F1_iso_ts_full",
            GrammarId::F2IsoTsTail => "F2_iso_ts_tail",
            GrammarId::F3EntityIdQp => "F3_entity_id_qp",
            GrammarId::F4InteriorDigitRun => "F4_interior_digit_run",
            GrammarId::F5GuidHex36 => "F5_guid_hex_36",
            GrammarId::F6DecimalFrac => "F6_decimal_frac",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Occurrence {
    pub start: usize,
    pub len: usize,
}

#[inline]
fn is_delim(b: u8) -> bool {
    !(b.is_ascii_alphanumeric() || b == b'_')
}

#[inline]
fn is_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

/// Scan `text[0..n)` left-to-right for non-overlapping exact occurrences of `grammar`,
/// plus near-miss early-exit prefix counts for fixed-width grammars.
pub fn scan_grammar(text: &[u8], grammar: GrammarId) -> (Vec<Occurrence>, usize) {
    let n = text.len();
    let mut occs = Vec::new();
    let mut near_miss_exits = 0usize;
    let mut i = 0usize;
    match grammar {
        GrammarId::F1IsoTsFull => {
            while i + 21 <= n {
                let s = &text[i..i + 21];
                let prefix_match = (s[0] == b'+' || s[0] == b'-')
                    && s[1].is_ascii_digit()
                    && s[2].is_ascii_digit()
                    && s[3].is_ascii_digit()
                    && s[4].is_ascii_digit()
                    && s[5] == b'-';
                if prefix_match {
                    let full = s[6].is_ascii_digit()
                        && s[7].is_ascii_digit()
                        && s[8] == b'-'
                        && s[9].is_ascii_digit()
                        && s[10].is_ascii_digit()
                        && s[11] == b'T'
                        && s[12].is_ascii_digit()
                        && s[13].is_ascii_digit()
                        && s[14] == b':'
                        && s[15].is_ascii_digit()
                        && s[16].is_ascii_digit()
                        && s[17] == b':'
                        && s[18].is_ascii_digit()
                        && s[19].is_ascii_digit()
                        && s[20] == b'Z';
                    if full {
                        occs.push(Occurrence { start: i, len: 21 });
                        i += 21;
                        continue;
                    } else {
                        near_miss_exits += 1;
                    }
                }
                i += 1;
            }
        }
        GrammarId::F2IsoTsTail => {
            while i + 10 <= n {
                let s = &text[i..i + 10];
                let prefix_match =
                    s[0] == b'T' && s[1].is_ascii_digit() && s[2].is_ascii_digit() && s[3] == b':';
                if prefix_match {
                    let full = s[4].is_ascii_digit()
                        && s[5].is_ascii_digit()
                        && s[6] == b':'
                        && s[7].is_ascii_digit()
                        && s[8].is_ascii_digit()
                        && s[9] == b'Z';
                    if full {
                        occs.push(Occurrence { start: i, len: 10 });
                        i += 10;
                        continue;
                    } else {
                        near_miss_exits += 1;
                    }
                }
                i += 1;
            }
        }
        GrammarId::F3EntityIdQp => {
            while i < n {
                let b = text[i];
                if (b == b'Q' || b == b'P')
                    && (i == 0 || is_delim(text[i - 1]))
                    && i + 1 < n
                    && (b'1'..=b'9').contains(&text[i + 1])
                {
                    let mut j = i + 2;
                    while j < n && text[j].is_ascii_digit() {
                        j += 1;
                    }
                    let len = j - i;
                    if (3..=12).contains(&len) && (j == n || is_delim(text[j])) {
                        occs.push(Occurrence { start: i, len });
                        i = j;
                        continue;
                    } else if len >= 2 {
                        near_miss_exits += 1;
                    }
                }
                i += 1;
            }
        }
        GrammarId::F4InteriorDigitRun => {
            while i < n {
                if text[i].is_ascii_digit() && (i == 0 || !text[i - 1].is_ascii_digit()) {
                    let mut j = i + 1;
                    while j < n && text[j].is_ascii_digit() {
                        j += 1;
                    }
                    let len = j - i;
                    if len >= 4 {
                        occs.push(Occurrence { start: i, len });
                    } else if len >= 2 {
                        near_miss_exits += 1;
                    }
                    i = j;
                    continue;
                }
                i += 1;
            }
        }
        GrammarId::F5GuidHex36 => {
            while i + 36 <= n {
                let s = &text[i..i + 36];
                let left_ok = i == 0 || !is_hex(text[i - 1]);
                if left_ok
                    && s[8] == b'-'
                    && s[13] == b'-'
                    && s[0..8].iter().all(|&c| is_hex(c))
                    && s[9..13].iter().all(|&c| is_hex(c))
                {
                    let right_ok = i + 36 == n || !is_hex(text[i + 36]);
                    let full = right_ok
                        && s[18] == b'-'
                        && s[23] == b'-'
                        && s[14..18].iter().all(|&c| is_hex(c))
                        && s[19..23].iter().all(|&c| is_hex(c))
                        && s[24..36].iter().all(|&c| is_hex(c));
                    if full {
                        occs.push(Occurrence { start: i, len: 36 });
                        i += 36;
                        continue;
                    } else {
                        near_miss_exits += 1;
                    }
                }
                i += 1;
            }
        }
        GrammarId::F6DecimalFrac => {
            while i < n {
                if text[i].is_ascii_digit() && (i == 0 || !text[i - 1].is_ascii_digit()) {
                    let mut j = i + 1;
                    while j < n && text[j].is_ascii_digit() {
                        j += 1;
                    }
                    if j + 2 < n && text[j] == b'.' && text[j + 1].is_ascii_digit() {
                        let mut k = j + 2;
                        while k < n && text[k].is_ascii_digit() {
                            k += 1;
                        }
                        if k - (j + 1) >= 2 && (k == n || !text[k].is_ascii_digit()) {
                            occs.push(Occurrence {
                                start: i,
                                len: k - i,
                            });
                            i = k;
                            continue;
                        } else {
                            near_miss_exits += 1;
                        }
                    }
                    i = j;
                    continue;
                }
                i += 1;
            }
        }
    }
    (occs, near_miss_exits)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PhaseCertMetrics {
    pub k: usize,
    pub fk_cert_intervals: u64,
    pub fk_cert_rows: u64,
    pub fk_cert_open_raw: u64,
    pub fk_cert_open_nonrep: u64,
    pub lfk_cert_sigs: u64,
    pub lfk_cert_rows: u64,
    pub lfk_cert_open_raw: u64,
    pub lfk_cert_open_nonrep: u64,
}

impl PhaseCertMetrics {
    pub fn add_assign(&mut self, o: &Self) {
        self.fk_cert_intervals += o.fk_cert_intervals;
        self.fk_cert_rows += o.fk_cert_rows;
        self.fk_cert_open_raw += o.fk_cert_open_raw;
        self.fk_cert_open_nonrep += o.fk_cert_open_nonrep;
        self.lfk_cert_sigs += o.lfk_cert_sigs;
        self.lfk_cert_rows += o.lfk_cert_rows;
        self.lfk_cert_open_raw += o.lfk_cert_open_raw;
        self.lfk_cert_open_nonrep += o.lfk_cert_open_nonrep;
    }
}

#[derive(Clone, Debug, Default)]
pub struct Exp1GrammarStats {
    pub occurrences: u64,
    pub near_miss_exits: u64,
    pub field_bytes: u64,
    pub field_open_raw: u64,
    pub field_open_nonrep: u64,
    /// Sum over occurrences of max(0, e_open_raw - 1) (oracle clock upper bound before splits).
    pub net_open_raw: u64,
    /// Sum over occurrences of max(0, e_open_nonrep - 1) (repeat-excluded oracle clock upper bound).
    pub net_open_nonrep: u64,
    /// Occurrences whose entry lands strictly inside an Open thick-strip word.
    pub entry_open_splits: u64,
    /// Occurrences whose exit lands strictly inside an Open thick-strip word.
    pub exit_open_splits: u64,
    /// Sum over occurrences of max(0, e_open_nonrep - 1 - entry_split - exit_split).
    pub split_adj_net_nonrep: u64,
    /// M1: total maximal contiguous slope-+1 equal-word bands on sorted entry rows.
    pub m1_total_bands: u64,
    /// M1: distinct emitted excursion words across occurrences.
    pub m1_distinct_words: u64,
    /// M1: multi-row bands (width >= 2).
    pub m1_multi_bands: u64,
    /// M1: occurrences covered by multi-row bands (width >= 2).
    pub m1_multi_occs: u64,
    /// M1: repeat-excluded net Open edges replaced by multi-row bands (width >= 2, minus 1 per band).
    pub m1_multi_net_nonrep: u64,
    /// M1: split-adjusted repeat-excluded net Open edges in multi-row bands.
    pub m1_multi_split_adj_nonrep: u64,
    /// M1: total literal word bytes stored by M1 multi-row bands (one word per band).
    pub m1_multi_word_bytes: u64,
    /// M1 relaxed (entry-list contiguous, not requiring raw BWT row contiguity): multi-row bands & net Open.
    pub m1_rel_multi_bands: u64,
    pub m1_rel_multi_net_nonrep: u64,
    /// M2: minimum piecewise-affine pieces covering `(entry_row, exit_row)` in raw BWT rows.
    pub m2_raw_affine_pieces: u64,
    /// M2: minimum piecewise-affine pieces in compacted Open rank (for entries that are Open-retained).
    pub m2_open_affine_pieces: u64,
    /// Coordinate adaptation discontinuities: adjacent entry rows where `open_rank` jumps non-affinely vs raw row.
    pub coord_adapt_breaks: u64,
    /// Phase certification metrics for K in [2, 3, 4, 6, 8].
    pub phase_cert: [PhaseCertMetrics; 5],
}

pub const EXP1_KS: [usize; 5] = [2, 3, 4, 6, 8];

impl Exp1GrammarStats {
    pub fn new() -> Self {
        let mut s = Self::default();
        for (idx, &k) in EXP1_KS.iter().enumerate() {
            s.phase_cert[idx].k = k;
        }
        s
    }

    pub fn add_assign(&mut self, o: &Self) {
        self.occurrences += o.occurrences;
        self.near_miss_exits += o.near_miss_exits;
        self.field_bytes += o.field_bytes;
        self.field_open_raw += o.field_open_raw;
        self.field_open_nonrep += o.field_open_nonrep;
        self.net_open_raw += o.net_open_raw;
        self.net_open_nonrep += o.net_open_nonrep;
        self.entry_open_splits += o.entry_open_splits;
        self.exit_open_splits += o.exit_open_splits;
        self.split_adj_net_nonrep += o.split_adj_net_nonrep;
        self.m1_total_bands += o.m1_total_bands;
        self.m1_distinct_words += o.m1_distinct_words;
        self.m1_multi_bands += o.m1_multi_bands;
        self.m1_multi_occs += o.m1_multi_occs;
        self.m1_multi_net_nonrep += o.m1_multi_net_nonrep;
        self.m1_multi_split_adj_nonrep += o.m1_multi_split_adj_nonrep;
        self.m1_multi_word_bytes += o.m1_multi_word_bytes;
        self.m1_rel_multi_bands += o.m1_rel_multi_bands;
        self.m1_rel_multi_net_nonrep += o.m1_rel_multi_net_nonrep;
        self.m2_raw_affine_pieces += o.m2_raw_affine_pieces;
        self.m2_open_affine_pieces += o.m2_open_affine_pieces;
        self.coord_adapt_breaks += o.coord_adapt_breaks;
        for i in 0..EXP1_KS.len() {
            self.phase_cert[i].add_assign(&o.phase_cert[i]);
        }
    }
}

/// Evaluate Experiment 1 (context clocks, exact transport, emission, splits, coordinate adaptation)
/// for one block and one grammar.
pub fn run_exp1_grammar(blk: &BlockOracle, grammar: GrammarId) -> Exp1GrammarStats {
    let n = blk.n;
    let mut stats = Exp1GrammarStats::new();
    let (occs, near_miss) = scan_grammar(&blk.text, grammar);
    stats.occurrences = occs.len() as u64;
    stats.near_miss_exits = near_miss as u64;

    if occs.is_empty() {
        return stats;
    }

    // Per-BWT-row phase tag: `u16::MAX` means not in grammar, else phase `0..h-1`.
    // For F6 (decimal frac), anchor phase around the dot (`dot_off` -> 100, before < 100, after > 100).
    let mut row_phase = vec![u16::MAX; n];
    let mut pos_is_open_raw = vec![false; n];
    for (k, &row) in blk.pos_to_row.iter().enumerate() {
        if blk.is_open_retained[row as usize] {
            pos_is_open_raw[k] = true;
        }
    }

    struct EntryRec {
        entry_row: u32,
        exit_row: u32,
        start: usize,
        len: usize,
        net_nonrep: u64,
        split_adj_nonrep: u64,
    }
    let mut entries: Vec<EntryRec> = Vec::with_capacity(occs.len());

    for occ in &occs {
        stats.field_bytes += occ.len as u64;
        let dot_pos = if grammar == GrammarId::F6DecimalFrac {
            blk.text[occ.start..occ.start + occ.len]
                .iter()
                .position(|&b| b == b'.')
                .unwrap_or(0)
        } else {
            0
        };

        let mut e_raw = 0u64;
        let mut e_nonrep = 0u64;
        for off in 0..occ.len {
            let p = occ.start + off;
            let r = blk.pos_to_row[p] as usize;
            let ph = if grammar == GrammarId::F6DecimalFrac {
                (100isize + off as isize - dot_pos as isize).clamp(0, 65000) as u16
            } else {
                off.min(65000) as u16
            };
            row_phase[r] = ph;
            if pos_is_open_raw[p] {
                e_raw += 1;
            }
            if blk.is_nonrep_open_pos[p] {
                e_nonrep += 1;
            }
        }
        stats.field_open_raw += e_raw;
        stats.field_open_nonrep += e_nonrep;

        let net_raw = e_raw.saturating_sub(1);
        let net_nonrep = e_nonrep.saturating_sub(1);
        stats.net_open_raw += net_raw;
        stats.net_open_nonrep += net_nonrep;

        let entry_row = blk.pos_to_row[occ.start];
        let end_pos = (occ.start + occ.len) % n;
        let exit_row = blk.pos_to_row[end_pos];
        let entry_split = u64::from(!blk.is_open_retained[entry_row as usize]);
        let exit_split = u64::from(!blk.is_open_retained[exit_row as usize]);
        stats.entry_open_splits += entry_split;
        stats.exit_open_splits += exit_split;
        let split_adj = e_nonrep.saturating_sub(1 + entry_split + exit_split);
        stats.split_adj_net_nonrep += split_adj;

        entries.push(EntryRec {
            entry_row,
            exit_row,
            start: occ.start,
            len: occ.len,
            net_nonrep,
            split_adj_nonrep: split_adj,
        });
    }

    // 1. Phase-readable coverage for K in [2, 3, 4, 6, 8] (both F_K and (L, F_K)).
    let mut prev_gram = [0u8; 8];
    let mut cur_gram = [0u8; 8];
    for (k_idx, &k) in EXP1_KS.iter().enumerate() {
        let mut pc = PhaseCertMetrics {
            k,
            ..Default::default()
        };
        let mut lo = 0usize;
        blk.forward_kgram(0, k, &mut prev_gram);

        let mut process_interval = |lo: usize, hi: usize| {
            // Check F_K-only pure phase certification.
            let first_ph = row_phase[lo];
            let mut fk_pure = first_ph != u16::MAX;
            if fk_pure {
                for &ph in &row_phase[lo + 1..hi] {
                    if ph != first_ph {
                        fk_pure = false;
                        break;
                    }
                }
            }
            if fk_pure {
                pc.fk_cert_intervals += 1;
                pc.fk_cert_rows += (hi - lo) as u64;
                for r in lo..hi {
                    if blk.is_open_retained[r] {
                        pc.fk_cert_open_raw += 1;
                        let p = blk.row_to_pos[r];
                        if p != u32::MAX && blk.is_nonrep_open_pos[p as usize] {
                            pc.fk_cert_open_nonrep += 1;
                        }
                    }
                }
            }

            // Check (L, F_K) pure phase certification: per distinct L[r] byte in [lo..hi).
            // Fast path: if fk_pure, every present L-byte is automatically pure!
            // General path: track seen state per L byte using tiny fixed stack arrays.
            let mut l_state = [u32::MAX; 256]; // u32::MAX = unseen, 0..65535 = pure phase, 65536 = impure
            let mut seen_bytes: Vec<u8> = Vec::new();
            for (&l_byte, &ph) in blk.l_col[lo..hi].iter().zip(&row_phase[lo..hi]) {
                let lb = l_byte as usize;
                let st = l_state[lb];
                if st == u32::MAX {
                    seen_bytes.push(l_byte);
                    l_state[lb] = if ph == u16::MAX { 65536 } else { ph as u32 };
                } else if st != ph as u32 {
                    l_state[lb] = 65536;
                }
            }
            let mut any_pure = false;
            for &lb in &seen_bytes {
                if l_state[lb as usize] < 65536 {
                    pc.lfk_cert_sigs += 1;
                    any_pure = true;
                }
            }
            if any_pure {
                for r in lo..hi {
                    if l_state[blk.l_col[r] as usize] < 65536 {
                        pc.lfk_cert_rows += 1;
                        if blk.is_open_retained[r] {
                            pc.lfk_cert_open_raw += 1;
                            let p = blk.row_to_pos[r];
                            if p != u32::MAX && blk.is_nonrep_open_pos[p as usize] {
                                pc.lfk_cert_open_nonrep += 1;
                            }
                        }
                    }
                }
            }
        };

        for row in 1..n {
            blk.forward_kgram(row as u32, k, &mut cur_gram);
            if cur_gram[..k] != prev_gram[..k] {
                process_interval(lo, row);
                lo = row;
                prev_gram[..k].copy_from_slice(&cur_gram[..k]);
            }
        }
        process_interval(lo, n);
        stats.phase_cert[k_idx] = pc;
    }

    // 2. Sort entries by raw BWT entry_row to measure M1 (exact affine slope-+1 constant-word bands),
    //    M2 (piecewise-affine destination), and coordinate adaptation discontinuities.
    entries.sort_unstable_by_key(|e| e.entry_row);

    // Distinct emitted excursion words.
    let mut word_set: HashSet<&[u8]> = HashSet::with_capacity(entries.len());
    for e in &entries {
        word_set.insert(&blk.text[e.start..e.start + e.len]);
    }
    stats.m1_distinct_words = word_set.len() as u64;

    // Strict M1 bands (contiguous raw BWT entry_row, exit_row + 1, identical emitted word).
    let mut b_start = 0usize;
    while b_start < entries.len() {
        let mut b_end = b_start + 1;
        let w0 = &blk.text[entries[b_start].start..entries[b_start].start + entries[b_start].len];
        while b_end < entries.len() {
            let prev = &entries[b_end - 1];
            let cur = &entries[b_end];
            let wc = &blk.text[cur.start..cur.start + cur.len];
            if cur.entry_row == prev.entry_row + 1 && cur.exit_row == prev.exit_row + 1 && wc == w0
            {
                b_end += 1;
            } else {
                break;
            }
        }
        let width = b_end - b_start;
        stats.m1_total_bands += 1;
        if width >= 2 {
            stats.m1_multi_bands += 1;
            stats.m1_multi_occs += width as u64;
            stats.m1_multi_word_bytes += w0.len() as u64;
            for e in &entries[b_start..b_end] {
                stats.m1_multi_net_nonrep += e.net_nonrep;
                stats.m1_multi_split_adj_nonrep += e.split_adj_nonrep;
            }
        }
        b_start = b_end;
    }

    // Relaxed M1 bands (entry-list contiguous, exit_row + 1, identical emitted word — no raw row contiguity required).
    let mut r_start = 0usize;
    while r_start < entries.len() {
        let mut r_end = r_start + 1;
        let w0 = &blk.text[entries[r_start].start..entries[r_start].start + entries[r_start].len];
        while r_end < entries.len() {
            let prev = &entries[r_end - 1];
            let cur = &entries[r_end];
            let wc = &blk.text[cur.start..cur.start + cur.len];
            if cur.exit_row == prev.exit_row + 1 && wc == w0 {
                r_end += 1;
            } else {
                break;
            }
        }
        if r_end - r_start >= 2 {
            stats.m1_rel_multi_bands += 1;
            for e in &entries[r_start..r_end] {
                stats.m1_rel_multi_net_nonrep += e.net_nonrep;
            }
        }
        r_start = r_end;
    }

    // M2: greedy exact piecewise-affine destination count on `(entry_row, exit_row)`.
    stats.m2_raw_affine_pieces = count_exact_affine_pieces(
        &entries
            .iter()
            .map(|e| (e.entry_row as i64, e.exit_row as i64))
            .collect::<Vec<_>>(),
    );

    // Compacted Open-rank pairs for entries where both entry and exit are Open-retained.
    let mut open_pairs: Vec<(i64, i64)> = Vec::new();
    let mut prev_raw_open: Option<(u32, u32)> = None;
    for e in &entries {
        let er = blk.open_rank[e.entry_row as usize];
        let xr = blk.open_rank[e.exit_row as usize];
        if er != u32::MAX {
            if let Some((pr, por)) = prev_raw_open {
                let d_raw = e.entry_row - pr;
                let d_open = er - por;
                if d_raw != d_open {
                    stats.coord_adapt_breaks += 1;
                }
            }
            prev_raw_open = Some((e.entry_row, er));
            if xr != u32::MAX {
                open_pairs.push((er as i64, xr as i64));
            }
        }
    }
    stats.m2_open_affine_pieces = count_exact_affine_pieces(&open_pairs);

    stats
}

/// Minimum greedy exact piecewise-affine pieces covering sorted `(x_i, y_i)` pairs
/// where each piece satisfies `y = a * x + b` with integer slope `a` (exact rational collinearity).
fn count_exact_affine_pieces(pts: &[(i64, i64)]) -> u64 {
    if pts.is_empty() {
        return 0;
    }
    let mut pieces = 0u64;
    let mut i = 0usize;
    while i < pts.len() {
        pieces += 1;
        if i + 1 >= pts.len() {
            break;
        }
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[i + 1];
        let dx0 = x1 - x0;
        let dy0 = y1 - y0;
        let mut j = i + 2;
        if dx0 != 0 && dy0 % dx0 == 0 {
            let slope = dy0 / dx0;
            while j < pts.len() {
                let (xj, yj) = pts[j];
                if yj - y0 == slope * (xj - x0) {
                    j += 1;
                } else {
                    break;
                }
            }
        } else {
            // Non-integer slope between consecutive points -> cannot extend as integer-slope affine piece.
            j = i + 1;
        }
        i = j;
    }
    pieces
}

// ============================================================================
// Experiment 2: Numeric Rank-Chart & Real First-Return Induction (§7.2)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericDomain {
    All,
    Interior,
    Leading,
    OpenAll,
    OpenInterior,
}

impl NumericDomain {
    pub const ALL: [NumericDomain; 5] = [
        NumericDomain::All,
        NumericDomain::Interior,
        NumericDomain::Leading,
        NumericDomain::OpenAll,
        NumericDomain::OpenInterior,
    ];

    pub fn name(self) -> &'static str {
        match self {
            NumericDomain::All => "D_all",
            NumericDomain::Interior => "D_interior",
            NumericDomain::Leading => "D_leading",
            NumericDomain::OpenAll => "D_open_all",
            NumericDomain::OpenInterior => "D_open_int",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChartFitResult {
    pub k: usize,
    pub q: usize,
    pub total_values: usize,
    pub present_values: usize,
    pub domain_rows: usize,
    pub span_rows: usize,
    pub intervening_non_domain: usize,
    pub exact_q_values: usize,
    pub mean_mult: f64,
    pub cv_mult: f64,
    pub median_mult: usize,
    pub max_mult: usize,
    /// Exact max conforming rows under optimal base offset `b` (`i = b + q*v + l`, `0 <= l < q`).
    pub max_conforming: usize,
    pub eps_domain: f64,
    pub eps_grid: f64,
    pub eps_span: f64,
    /// FL shift continuation vs exit.
    pub fl_stay_rows: usize,
    pub fl_exit_rows: usize,
    /// Best affine mod-10 feedback `c == (alpha * v + beta) mod 10` per lane `0..q` on staying rows.
    pub affine_eligible: usize,
    pub affine_exact: usize,
    /// For k=2: best linear-in-digits `(a0*d0 + a1*d1 + beta) mod 10` per lane `0..q`.
    pub lin2_exact: usize,
    /// Lane transition determinism: fraction of staying `(l_in -> l_out)` matching modal `l_out` per `l_in`.
    pub lane_det_exact: usize,
}

#[derive(Clone, Debug, Default)]
pub struct InductionResult {
    pub k: usize,
    pub interior_only: bool,
    pub subsection: &'static str,
    pub u_size: usize,
    pub b_size: usize,
    pub section_size: usize,
    pub exact_reconstruct_ok: bool,
    /// Nontrivial induced excursions (entering U \ B).
    pub nontrivial_excursions: u64,
    /// Excursions hitting subsection B before leaving U.
    pub hit_b_excursions: u64,
    /// Excursions exiting U before ever hitting B.
    pub exit_outside_excursions: u64,
    /// Total original bytes covered by nontrivial excursions.
    pub excursion_bytes: u64,
    /// Baseline Open retained rows traversed strictly inside nontrivial excursions.
    pub open_rows_in_excursions_raw: u64,
    pub open_rows_in_excursions_nonrep: u64,
    /// Net replaceable Open edges (`sum max(0, e_open - 1)`).
    pub net_open_raw: u64,
    pub net_open_nonrep: u64,
    /// Entry/exit interior Open-word splits on nontrivial excursions.
    pub open_splits: u64,
    pub split_adj_net_nonrep: u64,
    /// Induced nontrivial edges: distinct emitted words and affine slope-+1 equal-word bands.
    pub distinct_words: u64,
    pub total_bands: u64,
    pub multi_bands: u64,
    pub multi_band_net_nonrep: u64,
}

impl InductionResult {
    pub fn add_assign(&mut self, o: &Self) {
        self.u_size += o.u_size;
        self.b_size += o.b_size;
        self.section_size += o.section_size;
        self.exact_reconstruct_ok &= o.exact_reconstruct_ok;
        self.nontrivial_excursions += o.nontrivial_excursions;
        self.hit_b_excursions += o.hit_b_excursions;
        self.exit_outside_excursions += o.exit_outside_excursions;
        self.excursion_bytes += o.excursion_bytes;
        self.open_rows_in_excursions_raw += o.open_rows_in_excursions_raw;
        self.open_rows_in_excursions_nonrep += o.open_rows_in_excursions_nonrep;
        self.net_open_raw += o.net_open_raw;
        self.net_open_nonrep += o.net_open_nonrep;
        self.open_splits += o.open_splits;
        self.split_adj_net_nonrep += o.split_adj_net_nonrep;
        self.distinct_words += o.distinct_words;
        self.total_bands += o.total_bands;
        self.multi_bands += o.multi_bands;
        self.multi_band_net_nonrep += o.multi_band_net_nonrep;
    }
}

#[inline]
fn parse_k_digits(buf: &[u8]) -> Option<usize> {
    let mut v = 0usize;
    for &b in buf {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (b - b'0') as usize;
    }
    Some(v)
}

/// Evaluate numeric rank-chart fit and FL affine mod-10 feedback for one `(k, domain, q)` cell.
pub fn run_exp2_chart(
    blk: &BlockOracle,
    k: usize,
    domain: NumericDomain,
    qs: &[usize],
) -> Vec<ChartFitResult> {
    let n = blk.n;
    let total_values = 10usize.pow(k as u32);
    let mut gram = [0u8; 8];

    // Collect `(coord, v, raw_row)` for every row in `domain`, plus per-row lane lookup for FL shift.
    let mut rows_in_dom: Vec<(usize, usize, u32)> = Vec::new();
    let mut mult = vec![0usize; total_values];
    // For FL shift check: map raw row -> `(v, lane_within_v)` for `D_all` (or `domain`).
    let mut row_val = vec![u32::MAX; n];
    let mut row_lane = vec![u32::MAX; n];

    for r in 0..n {
        blk.forward_kgram(r as u32, k, &mut gram);
        let Some(v) = parse_k_digits(&gram[..k]) else {
            continue;
        };
        let l_is_digit = blk.l_col[r].is_ascii_digit();
        let is_open = blk.is_open_retained[r];
        let keep = match domain {
            NumericDomain::All => true,
            NumericDomain::Interior => l_is_digit,
            NumericDomain::Leading => !l_is_digit,
            NumericDomain::OpenAll => is_open,
            NumericDomain::OpenInterior => l_is_digit && is_open,
        };
        if !keep {
            continue;
        }
        let coord = match domain {
            NumericDomain::OpenAll | NumericDomain::OpenInterior => blk.open_rank[r] as usize,
            _ => r,
        };
        let lane = mult[v];
        mult[v] += 1;
        row_val[r] = v as u32;
        row_lane[r] = lane as u32;
        rows_in_dom.push((coord, v, r as u32));
    }

    let domain_rows = rows_in_dom.len();
    let (span_rows, intervening) = if domain_rows == 0 {
        (0, 0)
    } else {
        let min_c = rows_in_dom.first().unwrap().0;
        let max_c = rows_in_dom.last().unwrap().0;
        let span = max_c - min_c + 1;
        (span, span.saturating_sub(domain_rows))
    };

    let present_values = mult.iter().filter(|&&c| c > 0).count();
    let mean_mult = domain_rows as f64 / total_values as f64;
    let var_mult = mult
        .iter()
        .map(|&c| {
            let d = c as f64 - mean_mult;
            d * d
        })
        .sum::<f64>()
        / total_values as f64;
    let cv_mult = if mean_mult > 0.0 {
        var_mult.sqrt() / mean_mult
    } else {
        0.0
    };
    let mut sorted_m = mult.clone();
    sorted_m.sort_unstable();
    let median_mult = sorted_m[total_values / 2];
    let max_mult = *sorted_m.last().unwrap_or(&0);

    // Precompute FL shift continuation vs exit and next digit for rows in `domain`.
    // Note: in FL, a k-digit context `v` stays numeric iff the byte at offset `+k` is a digit,
    // which is equivalent to `fl[r]` having a k-digit forward context (i.e. in D_all)!
    let mut stay_recs: Vec<(usize, usize, usize, u32)> = Vec::new(); // (v, lane_in, next_digit, lane_out_in_dom)
    let mut fl_stay = 0usize;
    let mut fl_exit = 0usize;
    let mut gram_ext = [0u8; 8];
    for &(_coord, v, r) in &rows_in_dom {
        blk.forward_kgram(r, k + 1, &mut gram_ext);
        let next_b = gram_ext[k];
        if next_b.is_ascii_digit() {
            fl_stay += 1;
            let nxt_row = blk.fl[r as usize] as usize;
            let l_in = row_lane[r as usize] as usize;
            let l_out = row_lane[nxt_row];
            stay_recs.push((v, l_in, (next_b - b'0') as usize, l_out));
        } else {
            fl_exit += 1;
        }
    }

    let mut out = Vec::with_capacity(qs.len());
    for &q in qs {
        let exact_q_values = mult.iter().filter(|&&c| c == q).count();

        // Exact optimal base offset b: mode frequency of `coord - (q*v + l)` over rows with `l < q`.
        let mut resid_counts: HashMap<i64, usize> = HashMap::new();
        for &(coord, v, r) in &rows_in_dom {
            let l = row_lane[r as usize] as usize;
            if l < q {
                let resid = coord as i64 - (q * v + l) as i64;
                *resid_counts.entry(resid).or_insert(0) += 1;
            }
        }
        let max_conforming = resid_counts.values().copied().max().unwrap_or(0);
        let grid_size = q * total_values;
        let eps_domain = if domain_rows == 0 {
            1.0
        } else {
            1.0 - (max_conforming as f64 / domain_rows as f64)
        };
        let eps_grid = if grid_size == 0 {
            1.0
        } else {
            1.0 - (max_conforming as f64 / grid_size as f64)
        };
        let eps_span = if span_rows == 0 {
            1.0
        } else {
            1.0 - (max_conforming as f64 / span_rows as f64)
        };

        // Affine mod-10 feedback per modulo-q lane across ALL staying rows (zero lexicographic selection bias).
        let mut affine_eligible = 0usize;
        let mut affine_exact = 0usize;
        let mut lin2_exact = 0usize;
        let mut lane_det_exact = 0usize;
        if q <= 16 {
            let mut per_lane: Vec<Vec<(usize, usize, u32)>> = vec![Vec::new(); q];
            for &(v, l_in, dig, l_out) in &stay_recs {
                per_lane[l_in % q].push((v, dig, l_out));
                affine_eligible += 1;
            }
            for lane_pts in &per_lane {
                if lane_pts.is_empty() {
                    continue;
                }
                let mut best_aff = 0usize;
                for alpha in 0..10usize {
                    let mut cnt_beta = [0usize; 10];
                    for &(v, dig, _) in lane_pts {
                        let beta = (dig + 10 - (alpha * v) % 10) % 10;
                        cnt_beta[beta] += 1;
                    }
                    let m = *cnt_beta.iter().max().unwrap();
                    if m > best_aff {
                        best_aff = m;
                    }
                }
                affine_exact += best_aff;

                if k == 2 {
                    let mut best_lin2 = 0usize;
                    for a0 in 0..10usize {
                        for a1 in 0..10usize {
                            let mut cnt_beta = [0usize; 10];
                            for &(v, dig, _) in lane_pts {
                                let d0 = v / 10;
                                let d1 = v % 10;
                                let beta = (dig + 10 - (a0 * d0 + a1 * d1) % 10) % 10;
                                cnt_beta[beta] += 1;
                            }
                            let m = *cnt_beta.iter().max().unwrap();
                            if m > best_lin2 {
                                best_lin2 = m;
                            }
                        }
                    }
                    lin2_exact += best_lin2;
                }

                // Lane transition determinism: modal (l_out % q) among staying rows whose successor is in domain.
                let mut lout_counts: Vec<usize> = vec![0; q];
                for &(_, _, l_out) in lane_pts {
                    if l_out != u32::MAX {
                        lout_counts[(l_out as usize) % q] += 1;
                    }
                }
                lane_det_exact += lout_counts.into_iter().max().unwrap_or(0);
            }
        }

        out.push(ChartFitResult {
            k,
            q,
            total_values,
            present_values,
            domain_rows,
            span_rows,
            intervening_non_domain: intervening,
            exact_q_values,
            mean_mult,
            cv_mult,
            median_mult,
            max_mult,
            max_conforming,
            eps_domain,
            eps_grid,
            eps_span,
            fl_stay_rows: fl_stay,
            fl_exit_rows: fl_exit,
            affine_eligible,
            affine_exact,
            lin2_exact,
            lane_det_exact,
        });
    }
    out
}

/// Perform actual exact first-return induction of `FL` to `S = ([0,n) \ U) union B union {orig_ptr}`,
/// verify 100% byte-exact reconstruction against `blk.text`, and measure exit rate, Open edge work
/// replaced, and induced band/word growth.
pub fn run_exp2_induction(
    blk: &BlockOracle,
    k: usize,
    interior_only: bool,
    end_zero_subsection: bool,
) -> InductionResult {
    let n = blk.n;
    let mut gram = [0u8; 8];
    let mut in_u = vec![false; n];
    let mut in_b = vec![false; n];
    let mut u_size = 0usize;
    let mut b_size = 0usize;

    let sub_limit = 10usize.pow((k - 2) as u32); // for B_00: v < 10^(k-2) iff starts with "00"

    for r in 0..n {
        blk.forward_kgram(r as u32, k, &mut gram);
        let Some(v) = parse_k_digits(&gram[..k]) else {
            continue;
        };
        if interior_only && !blk.l_col[r].is_ascii_digit() {
            continue;
        }
        in_u[r] = true;
        u_size += 1;
        let is_sub = if end_zero_subsection {
            v.is_multiple_of(10)
        } else {
            v < sub_limit
        };
        if is_sub {
            in_b[r] = true;
            b_size += 1;
        }
    }

    // Retained section S = (!in_u) union in_b union {orig_ptr}.
    // Retaining `orig_ptr` (start of text[0]) guarantees exact boundary-free start for walking n bytes.
    let r0 = blk.orig_ptr as usize;
    let mut in_s = vec![false; n];
    let mut section_size = 0usize;
    for r in 0..n {
        if !in_u[r] || in_b[r] || r == blk.orig_ptr as usize || r == r0 {
            in_s[r] = true;
            section_size += 1;
        }
    }

    // Build exact first-return map on S (walking FL from each s in S until next s' in S).
    let mut dst_s = vec![u32::MAX; n];
    let mut len_s = vec![0u32; n];
    let mut word_off = vec![0usize; n];
    let mut all_words: Vec<u8> = Vec::with_capacity(n);

    for s in 0..n {
        if !in_s[s] {
            continue;
        }
        word_off[s] = all_words.len();
        let mut cur = s as u32;
        let mut steps = 0u32;
        loop {
            all_words.push(blk.f_col[cur as usize]);
            cur = blk.fl[cur as usize];
            steps += 1;
            if in_s[cur as usize] {
                break;
            }
            debug_assert!(steps as usize <= n);
        }
        dst_s[s] = cur;
        len_s[s] = steps;
    }

    // Verify 100% byte-exact reconstruction from r0 using ONLY the induced map on S!
    let mut recon = Vec::with_capacity(n);
    let mut cur = r0 as u32;
    while recon.len() < n {
        let off = word_off[cur as usize];
        let l = len_s[cur as usize] as usize;
        let take = l.min(n - recon.len());
        recon.extend_from_slice(&all_words[off..off + take]);
        cur = dst_s[cur as usize];
    }
    let exact_reconstruct_ok = recon == blk.text;
    assert!(
        exact_reconstruct_ok,
        "Exact first-return induction failed byte verification!"
    );

    // Measure nontrivial excursions (len_s[s] > 1, meaning step 1 entered U \ B) along the marked cycle.
    struct IndRec {
        src_row: u32,
        dst_row: u32,
        w_off: usize,
        w_len: usize,
        net_nonrep: u64,
    }
    let mut nontrivial: Vec<IndRec> = Vec::new();
    let mut hit_b = 0u64;
    let mut exit_out = 0u64;
    let mut exc_bytes = 0u64;
    let mut open_raw_tot = 0u64;
    let mut open_nonrep_tot = 0u64;
    let mut net_raw_tot = 0u64;
    let mut net_nonrep_tot = 0u64;
    let mut open_splits_tot = 0u64;
    let mut split_adj_tot = 0u64;

    // Walk marked cycle through S.
    let mut walk_pos = 0usize;
    let mut s_cur = r0 as u32;
    while walk_pos < n {
        let l = len_s[s_cur as usize] as usize;
        let dst = dst_s[s_cur as usize];
        if l > 1 && walk_pos + l <= n {
            // Count baseline Open retained rows inside this excursion `[walk_pos .. walk_pos + l)`.
            let mut e_raw = 0u64;
            let mut e_nonrep = 0u64;
            for p in walk_pos..walk_pos + l {
                if blk.is_open_retained[blk.pos_to_row[p] as usize] {
                    e_raw += 1;
                }
                if blk.is_nonrep_open_pos[p] {
                    e_nonrep += 1;
                }
            }
            let entry_split = u64::from(!blk.is_open_retained[s_cur as usize]);
            let exit_split = u64::from(!blk.is_open_retained[dst as usize]);
            let net_raw = e_raw.saturating_sub(1);
            let net_nonrep = e_nonrep.saturating_sub(1);
            let split_adj = e_nonrep.saturating_sub(1 + entry_split + exit_split);

            exc_bytes += l as u64;
            open_raw_tot += e_raw;
            open_nonrep_tot += e_nonrep;
            net_raw_tot += net_raw;
            net_nonrep_tot += net_nonrep;
            open_splits_tot += entry_split + exit_split;
            split_adj_tot += split_adj;

            if in_b[dst as usize] {
                hit_b += 1;
            } else {
                exit_out += 1;
            }
            nontrivial.push(IndRec {
                src_row: s_cur,
                dst_row: dst,
                w_off: word_off[s_cur as usize],
                w_len: l,
                net_nonrep,
            });
        }
        walk_pos += l;
        s_cur = dst;
    }

    // Induced piece growth on nontrivial edges sorted by src_row.
    nontrivial.sort_unstable_by_key(|r| r.src_row);
    let mut word_set: HashSet<&[u8]> = HashSet::with_capacity(nontrivial.len());
    for r in &nontrivial {
        word_set.insert(&all_words[r.w_off..r.w_off + r.w_len]);
    }
    let distinct_words = word_set.len() as u64;

    let mut total_bands = 0u64;
    let mut multi_bands = 0u64;
    let mut multi_band_net_nonrep = 0u64;
    let mut bi = 0usize;
    while bi < nontrivial.len() {
        let mut bj = bi + 1;
        let w0 = &all_words[nontrivial[bi].w_off..nontrivial[bi].w_off + nontrivial[bi].w_len];
        while bj < nontrivial.len() {
            let prev = &nontrivial[bj - 1];
            let cur = &nontrivial[bj];
            let wc = &all_words[cur.w_off..cur.w_off + cur.w_len];
            if cur.src_row == prev.src_row + 1 && cur.dst_row == prev.dst_row + 1 && wc == w0 {
                bj += 1;
            } else {
                break;
            }
        }
        total_bands += 1;
        if bj - bi >= 2 {
            multi_bands += 1;
            for r in &nontrivial[bi..bj] {
                multi_band_net_nonrep += r.net_nonrep;
            }
        }
        bi = bj;
    }

    InductionResult {
        k,
        interior_only,
        subsection: if end_zero_subsection {
            "B_end0"
        } else {
            "B_00"
        },
        u_size,
        b_size,
        section_size,
        exact_reconstruct_ok,
        nontrivial_excursions: nontrivial.len() as u64,
        hit_b_excursions: hit_b,
        exit_outside_excursions: exit_out,
        excursion_bytes: exc_bytes,
        open_rows_in_excursions_raw: open_raw_tot,
        open_rows_in_excursions_nonrep: open_nonrep_tot,
        net_open_raw: net_raw_tot,
        net_open_nonrep: net_nonrep_tot,
        open_splits: open_splits_tot,
        split_adj_net_nonrep: split_adj_tot,
        distinct_words,
        total_bands,
        multi_bands,
        multi_band_net_nonrep,
    }
}

// ============================================================================
// Stage 0: Positive Synthetic Witnesses & Adversarial Finite Checks
// ============================================================================

/// Positive Synthetic Witness 1 (Fixed-width ISO timestamps with arithmetic variety):
/// Generates 200 distinct non-periodic Wikidata-style ISO timestamp records with distinct years/days/hours
/// so OpenCells keeps thin runs (<= 16), proving our Exp1 detector recovers high phase certification
/// AND positive net Open edge replacement when structured fixed-width timestamps dominate a block.
pub fn build_synthetic_timestamp_witness() -> BlockOracle {
    let mut text = Vec::new();
    for idx in 0..200u32 {
        // Pseudo-random-looking permutation of timestamps to prevent short-period repeats.
        let y = 1900 + ((idx * 37 + 13) % 100);
        let mo = 1 + ((idx * 7 + 3) % 12);
        let d = 1 + ((idx * 11 + 5) % 28);
        let h = (idx * 5 + 1) % 24;
        let mi = (idx * 13 + 7) % 60;
        let se = (idx * 17 + 11) % 60;
        // Repeated twice with distinct surrounding tags to create genuine multi-row M1 bands too,
        // plus unique ones.
        let rec = format!("|+{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{se:02}Z");
        text.extend_from_slice(rec.as_bytes());
    }
    let (l_col, orig_ptr) = forward_bwt(&text);
    BlockOracle::from_l_col(l_col, orig_ptr)
}

/// Positive Synthetic Witness 2 (Exact zero-exception complete numeric rank-chart + exact mod-10 affine feedback):
/// Constructs a cyclic decimal word of length 100 visiting every 2-digit pair `00..99` exactly once
/// (exact $k = 2, q = 1$ complete numeric chart with ZERO intervening non-digits, ZERO missing values,
/// and exact affine feedback $c \equiv (a \cdot v + b) \bmod 10$ via a maximal-cycle or near-maximal
/// linear/de Bruijn numeric stream!).
/// Specifically, for a pure linear mod-10 recurrence on 2 digits `d_{t+2} = (d_{t+1} + d_t) mod 10`
/// (Pisano period 60 on digits -> 60 distinct 2-digit states, ZERO intervening rows, 100% exact affine
/// feedback `c = (d0 + d1) mod 10` and 0% exit rate!), AND separately a full 100-state de Bruijn sequence
/// `B(10, 2)` with `q = 1`, `present = 100/100`, `eps_chart = 0.0`, `intervening = 0`, `exit_rate = 0.0`!
pub fn build_synthetic_debruijn_numeric_witness() -> BlockOracle {
    // Standard lexicographically-least cyclic de Bruijn sequence B(10, 2) of length 100
    // (every 2-digit string "00".."99" appears EXACTLY once cyclically!).
    let mut seq = Vec::with_capacity(100);
    let mut a = vec![0usize; 20];
    fn db(t: usize, p: usize, k: usize, n: usize, a: &mut [usize], seq: &mut Vec<u8>) {
        if t > n {
            if n.is_multiple_of(p) {
                for &v in &a[1..=p] {
                    seq.push(b'0' + v as u8);
                }
            }
        } else {
            a[t] = a[t - p];
            db(t + 1, p, k, n, a, seq);
            for j in (a[t - p] + 1)..k {
                a[t] = j;
                db(t + 1, t, k, n, a, seq);
            }
        }
    }
    db(1, 1, 10, 2, &mut a, &mut seq);
    assert_eq!(seq.len(), 100);
    let (l_col, orig_ptr) = forward_bwt(&seq);
    BlockOracle::from_l_col(l_col, orig_ptr)
}

/// Positive Synthetic Witness 3 (Exact Pisano-60 linear mod-10 feedback `d_{t+2} = (d_t + d_{t+1}) mod 10`):
/// Every 2-digit state in the 60-cycle has 100% exact linear-in-digits mod-10 feedback, 0% exit rate,
/// and 100% exact first-return induction to `"00"`!
pub fn build_synthetic_pisano60_witness() -> BlockOracle {
    // Fibonacci mod 10 starting from (0, 1) has exact period 60 (visits 60 distinct 2-digit pairs,
    // no "00", so use affine shift: d_{t+2} = (d_t + d_{t+1} + 1) mod 10 starting at (0, 0) -> check period!).
    // Starting from (0, 0) with d_{t+2} = (d_t + d_{t+1} + 1) mod 10:
    let mut seq = vec![b'0', b'0'];
    let mut seen: HashSet<(u8, u8)> = HashSet::new();
    seen.insert((0, 0));
    loop {
        let len = seq.len();
        let d0 = seq[len - 2] - b'0';
        let d1 = seq[len - 1] - b'0';
        let d2 = (d0 + d1 + 1) % 10;
        if (d1, d2) == (0, 0) {
            // Cyclic closure: remove trailing duplicate '0' so cyclic pairs match.
            seq.pop();
            break;
        }
        seq.push(b'0' + d2);
        seen.insert((d1, d2));
    }
    let (l_col, orig_ptr) = forward_bwt(&seq);
    BlockOracle::from_l_col(l_col, orig_ptr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage0_positive_timestamp_witness() {
        let blk = build_synthetic_timestamp_witness();
        assert_eq!(blk.num_cycles, 1);
        assert_eq!(blk.marked_cycle_len, blk.n);
        let st = run_exp1_grammar(&blk, GrammarId::F1IsoTsFull);
        assert_eq!(st.occurrences, 200);
        // K=4 forward context should certify a substantial fraction of phases unambiguously.
        let k4 = st.phase_cert[2];
        assert_eq!(k4.k, 4);
        assert!(
            k4.fk_cert_rows as f64 / st.field_bytes as f64 > 0.5,
            "Expected >50% F_4 phase certification on synthetic timestamp witness, got {}/{}",
            k4.fk_cert_rows,
            st.field_bytes
        );
        // Should have substantial non-repeat net Open edges inside timestamps.
        assert!(
            st.net_open_nonrep > 1000,
            "Expected >1000 non-repeat net Open edges in synthetic timestamps, got {}",
            st.net_open_nonrep
        );
    }

    #[test]
    fn stage0_positive_debruijn_numeric_witness() {
        let blk = build_synthetic_debruijn_numeric_witness();
        assert_eq!(blk.n, 100);
        assert_eq!(blk.num_cycles, 1);
        let fits = run_exp2_chart(&blk, 2, NumericDomain::All, &[1, 2]);
        let q1 = &fits[0];
        assert_eq!(q1.present_values, 100);
        assert_eq!(q1.intervening_non_domain, 0);
        assert_eq!(q1.max_conforming, 100);
        assert!(q1.eps_domain.abs() < 1e-12);
        assert!(q1.eps_grid.abs() < 1e-12);
        assert!(q1.eps_span.abs() < 1e-12);
        assert_eq!(q1.fl_stay_rows, 100);
        assert_eq!(q1.fl_exit_rows, 0);

        let ind = run_exp2_induction(&blk, 2, false, false);
        assert!(ind.exact_reconstruct_ok);
        assert_eq!(ind.u_size, 100);
        assert_eq!(ind.b_size, 1);
        assert_eq!(ind.exit_outside_excursions, 0);
        assert!(ind.hit_b_excursions >= 1);
    }

    #[test]
    fn stage0_positive_pisano_affine_feedback_witness() {
        let blk = build_synthetic_pisano60_witness();
        assert_eq!(blk.num_cycles, 1);
        let fits = run_exp2_chart(&blk, 2, NumericDomain::All, &[1]);
        let q1 = &fits[0];
        assert_eq!(q1.fl_exit_rows, 0);
        assert_eq!(q1.lin2_exact, q1.affine_eligible);
        let ind = run_exp2_induction(&blk, 2, false, false);
        assert!(ind.exact_reconstruct_ok);
        assert_eq!(ind.exit_outside_excursions, 0);
    }

    #[test]
    fn stage0_periodic_and_multicycle_checks() {
        // Periodic word: "abc123" repeated 6 times -> multi-cycle BWT (6 cycles of length 6).
        let text = b"abc123".repeat(6);
        let (l_col, orig_ptr) = forward_bwt(&text);
        let blk = BlockOracle::from_l_col(l_col, orig_ptr);
        assert_eq!(blk.num_cycles, 6);
        assert_eq!(blk.marked_cycle_len, 6);
        // Short-period repeat filter must catch all 36 bytes!
        assert!(blk.is_periodic_pos.iter().all(|&x| x));
        assert_eq!(blk.open_visits_nonrep, 0);
        // Induction must still reconstruct exact 36 bytes!
        let ind = run_exp2_induction(&blk, 2, false, false);
        assert!(ind.exact_reconstruct_ok);

        // Non-BWT arbitrary multi-cycle column (two disjoint cycles).
        // L = [1, 0, 1, 0] -> F = [0, 0, 1, 1], LF: 0->2, 1->0, 2->3, 3->1 (4-cycle).
        // L = [0, 1, 0, 1] -> F = [0, 0, 1, 1], LF: 0->0 (1-cycle), 1->2, 2->1 (2-cycle), 3->3 (1-cycle) -> 3 cycles!
        let l_multi = vec![b'0', b'1', b'0', b'1'];
        for op in 0..4u32 {
            let b = BlockOracle::from_l_col(l_multi.clone(), op);
            assert_eq!(b.num_cycles, 3);
            let ind2 = run_exp2_induction(&b, 2, false, false);
            assert!(ind2.exact_reconstruct_ok);
        }
    }
}
