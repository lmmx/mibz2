//! Exact Persistent III weighted-vertex relocation reconstruction (2026-12-12-1652-inverse-relocation.md).
//!
//! For any bzip2 block with BWT column L, inverse map Psi (and LF = Psi^-1), and primary row:
//! - F[y] is the raw byte emitted at cursor y; L[y] is the immediately preceding raw byte.
//! - D = Psi^4(I(aaaa)) is the set of cyclic candidates where the 4 preceding raw bytes are equal.
//! - Excluding vertices in the first 4 raw bytes (checking y, LF(y), LF^2(y), LF^3(y) vs primary)
//!   and chaining remaining candidates within <= 4 LF steps produces disjoint chains where every
//!   candidate at distance >= 5 from the last acceptance is accepted.
//! - Replacing each accepted vertex y by F[y] copies of L[y] (all others emit F[y]) gives every
//!   untrimmed component (even one whose first byte is a count!) an exact WeightedMonoid
//!   `(raw_len, delta, max_excess, crc0)` with zero trimming loss.

use crate::algebra::{
    crc0_homogeneous_run_safe, crc0_table, crc0_zerotable_clmul, crc_shift_clmul, crc_shift_safe,
    ShiftTables, WeightedMonoid,
};
use mibz2::{block::Symbols, Kernels};

#[derive(Debug, Default)]
pub struct WeightedStats {
    pub blocks: usize,
    pub total_candidates: usize,
    pub accepted_counts: usize,
    pub untrimmed_early_pieces: usize,
    pub untrimmed_total_pieces: usize,
    pub pieces_with_counts: usize,
    pub count_first_pieces: usize,
    pub zero_delta_spelling_changes: usize,
    pub positive_excursion_pieces: usize,
    pub positive_excursion_sum: usize,
    pub untrimmed_early_raw_bytes: usize,
    pub untrimmed_early_expanded_bytes: usize,
    pub total_expanded_bytes: usize,
}

/// A single accepted RLE1 count site at raw text offset `raw_pos`.
#[derive(Clone, Copy, Debug)]
pub struct AcceptedCount {
    pub raw_pos: usize,
    /// The byte repeated `count` times (= L[y] = raw[raw_pos - 1]).
    pub rep_byte: u8,
    /// The count value (= F[y] = raw[raw_pos]).
    pub count: u8,
}

/// Compute Persistent III's exact accepted count vertices from `(b, raw)` via `D = Psi^4(I(aaaa))`
/// and disjoint <=4-step LF chains (no forward greedy scan needed, verified against Cursor::classify).
pub fn find_accepted_counts_weighted(b: &Symbols) -> (Vec<u8>, Vec<AcceptedCount>, usize) {
    let mut l = Vec::new();
    let mut counts = [0u32; 256];
    mibz2::mtf::mtf(b, &mut l, &mut counts, Kernels::detect()).unwrap();
    let n = l.len();
    let primary = b.orig_ptr as usize;

    // Build F-bucket starts, F[y], Psi[y], and LF[y]
    let mut head = [0u32; 256];
    let mut sum = 0u32;
    for sym in 0..256 {
        head[sym] = sum;
        sum += counts[sym];
    }
    let mut f_col = vec![0u8; n];
    for sym in 0..256 {
        let start = head[sym] as usize;
        let end = start + counts[sym] as usize;
        f_col[start..end].fill(sym as u8);
    }

    let mut cur = head;
    let mut psi = vec![0u32; n];
    let mut lf = vec![0u32; n];
    for (i, &a) in l.iter().enumerate() {
        let p = cur[a as usize] as usize;
        psi[p] = i as u32;
        lf[i] = p as u32;
        cur[a as usize] += 1;
    }

    // Reconstruct raw text order and row-to-raw-pos map (needed only for Priority-N piece mapping;
    // the candidate & chain rule itself uses ONLY F, L, Psi, LF, and primary!).
    let mut raw = vec![0u8; n];
    let mut row_of_pos = vec![0u32; n];
    let mut pos_of_row = vec![0u32; n];
    let mut x = primary;
    for i in 0..n {
        raw[i] = f_col[x];
        row_of_pos[i] = x as u32;
        pos_of_row[x] = i as u32;
        x = psi[x] as usize;
    }
    debug_assert_eq!(x, primary);

    // Step 1: Identify cyclic candidate set D = Psi^4(I(aaaa)):
    // y in D iff the 4 preceding vertices LF(y), LF^2(y), LF^3(y), LF^4(y) all have the same F byte,
    // equivalently L[y] == L[LF(y)] == L[LF^2(y)] == L[LF^3(y)].
    // Exclude y within first 4 raw bytes (i.e. y, LF(y), LF^2(y), LF^3(y) == primary) and n < 5.
    let mut is_cand = vec![false; n];
    let mut total_cands = 0usize;
    if n >= 5 {
        for y in 0..n {
            if y == primary {
                continue;
            }
            let y1 = lf[y] as usize;
            if y1 == primary {
                continue;
            }
            let y2 = lf[y1] as usize;
            if y2 == primary {
                continue;
            }
            let y3 = lf[y2] as usize;
            if y3 == primary {
                continue;
            }
            let a = l[y];
            if l[y1] == a && l[y2] == a && l[y3] == a {
                is_cand[y] = true;
                total_cands += 1;
            }
        }
    }

    // Step 2: Disjoint <=4-LF-step chains:
    // For each candidate y, look back 1..=4 LF steps (stopping at primary) for the nearest
    // preceding candidate. A candidate with NO preceding candidate within 4 LF steps is a chain
    // head! Walk forward from each chain head along Psi (distance 1..=4) accepting whenever
    // cumulative distance from last acceptance >= 5. No order BETWEEN chains!
    let mut has_pred = vec![false; n];
    let mut next_in_chain = vec![u32::MAX; n];
    let mut step_dist = vec![0u8; n];
    for y in 0..n {
        if !is_cand[y] {
            continue;
        }
        let mut u = y;
        for d in 1u8..=4 {
            u = lf[u] as usize;
            if u == primary {
                break;
            }
            if is_cand[u] {
                has_pred[y] = true;
                next_in_chain[u] = y as u32;
                step_dist[u] = d;
                break;
            }
        }
    }

    let mut accepted = Vec::new();
    for y in 0..n {
        if !is_cand[y] || has_pred[y] {
            continue;
        }
        // Chain head: always accepted!
        let mut u = y;
        let mut dist_since_acc = 0u32;
        accepted.push(AcceptedCount {
            raw_pos: pos_of_row[u] as usize,
            rep_byte: l[u],
            count: f_col[u],
        });
        while next_in_chain[u] != u32::MAX {
            dist_since_acc += step_dist[u] as u32;
            u = next_in_chain[u] as usize;
            if dist_since_acc >= 5 {
                accepted.push(AcceptedCount {
                    raw_pos: pos_of_row[u] as usize,
                    rep_byte: l[u],
                    count: f_col[u],
                });
                dist_since_acc = 0;
            }
        }
    }

    // Sort accepted sites by raw_pos for piece slicing (chains themselves were solved independently!)
    accepted.sort_unstable_by_key(|c| c.raw_pos);
    (raw, accepted, total_cands)
}

/// Expand raw slice `raw[lo..hi]` with its accepted count vertices `counts` (sorted, all raw_pos in lo..hi)
/// using Persistent III's vertex replacement rule: each accepted vertex emits `count` copies of `rep_byte`
/// (even when `raw_pos == lo`, i.e., a count-first piece!).
pub fn expand_weighted_piece(raw: &[u8], lo: usize, hi: usize, counts: &[AcceptedCount], out: &mut Vec<u8>) {
    let mut cur = lo;
    for &c in counts {
        debug_assert!(c.raw_pos >= lo && c.raw_pos < hi);
        if c.raw_pos > cur {
            out.extend_from_slice(&raw[cur..c.raw_pos]);
        }
        let prev_len = out.len();
        out.resize(prev_len + c.count as usize, c.rep_byte);
        cur = c.raw_pos + 1;
    }
    if cur < hi {
        out.extend_from_slice(&raw[cur..hi]);
    }
}

/// Directly compute Persistent III's exact `WeightedMonoid` for raw slice `raw[lo..hi]` and its
/// accepted count sites WITHOUT expanding a single repeated run (using O(1) homogeneous-run CRC)!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn weighted_monoid_direct_clmul(
    raw: &[u8],
    lo: usize,
    hi: usize,
    counts: &[AcceptedCount],
    st: &ShiftTables,
) -> WeightedMonoid {
    let raw_len = (hi - lo) as u32;
    if counts.is_empty() {
        return WeightedMonoid {
            raw_len,
            delta: 0,
            max_excess: 0,
            crc0: crc0_zerotable_clmul(&raw[lo..hi]),
        };
    }
    let mut cur = lo;
    let mut delta = 0i32;
    let mut max_excess = 0i32;
    let mut crc0 = 0u32;
    for &c in counts {
        if c.raw_pos > cur {
            let lit = &raw[cur..c.raw_pos];
            let lit_crc = crc0_zerotable_clmul(lit);
            crc0 = crc_shift_clmul(crc0, lit.len(), st) ^ lit_crc;
        }
        let run_len = c.count as usize;
        if run_len > 0 {
            let run_crc = crc0_homogeneous_run_safe(c.rep_byte, run_len);
            crc0 = crc_shift_clmul(crc0, run_len, st) ^ run_crc;
        }
        delta += c.count as i32 - 1;
        if delta > max_excess {
            max_excess = delta;
        }
        cur = c.raw_pos + 1;
    }
    if cur < hi {
        let lit = &raw[cur..hi];
        let lit_crc = crc0_zerotable_clmul(lit);
        crc0 = crc_shift_clmul(crc0, lit.len(), st) ^ lit_crc;
    }
    WeightedMonoid {
        raw_len,
        delta,
        max_excess,
        crc0,
    }
}

/// Safe portable version of direct `WeightedMonoid` evaluation without run expansion.
pub fn weighted_monoid_direct_safe(
    raw: &[u8],
    lo: usize,
    hi: usize,
    counts: &[AcceptedCount],
    st: &ShiftTables,
) -> WeightedMonoid {
    let raw_len = (hi - lo) as u32;
    if counts.is_empty() {
        return WeightedMonoid {
            raw_len,
            delta: 0,
            max_excess: 0,
            crc0: crc0_table(&raw[lo..hi]),
        };
    }
    let mut cur = lo;
    let mut delta = 0i32;
    let mut max_excess = 0i32;
    let mut crc0 = 0u32;
    for &c in counts {
        if c.raw_pos > cur {
            let lit = &raw[cur..c.raw_pos];
            let lit_crc = crc0_table(lit);
            crc0 = crc_shift_safe(crc0, lit.len(), st) ^ lit_crc;
        }
        let run_len = c.count as usize;
        if run_len > 0 {
            let run_crc = crc0_homogeneous_run_safe(c.rep_byte, run_len);
            crc0 = crc_shift_safe(crc0, run_len, st) ^ run_crc;
        }
        delta += c.count as i32 - 1;
        if delta > max_excess {
            max_excess = delta;
        }
        cur = c.raw_pos + 1;
    }
    if cur < hi {
        let lit = &raw[cur..hi];
        let lit_crc = crc0_table(lit);
        crc0 = crc_shift_safe(crc0, lit.len(), st) ^ lit_crc;
    }
    WeightedMonoid {
        raw_len,
        delta,
        max_excess,
        crc0,
    }
}
