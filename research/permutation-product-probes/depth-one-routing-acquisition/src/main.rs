//! Depth-1 routing acquisition probe (Q3, Q4, Q5) on the 116 held-out Wikidata blocks.
//!
//! Usage:
//!   depth-one-routing-acquisition run WIKIDATA.bz2 OUT_DIR [--limit N]
//!
//! Pure counts and exactness verification (zero timings, `#![forbid(unsafe_code)]`,
//! public `mibz2` API only).

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXPECTED_HELDOUT_BLOCKS: usize = 116;
const EXPECTED_SUM_N: u64 = 104_398_845;
const EXPECTED_SUM_K: u64 = 2_831_933;
const EXPECTED_SUM_RD: u64 = 741_399;
const EXPECTED_SUM_RL: u64 = 7_508_693;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Band {
    src_lo: u32,
    src_hi: u32,
    dst_lo: u32,
}

impl Band {
    #[inline]
    fn len(self) -> u32 {
        self.src_hi - self.src_lo
    }
    #[inline]
    fn dst_hi(self) -> u32 {
        self.dst_lo + (self.src_hi - self.src_lo)
    }
}

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

/// Admitted (Open-regime) primary blocks: `(L, orig_ptr)`, byte-identical to prior receipts.
fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        total += 1;
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            out.push((ll.clone(), p));
        }
        syms = b.syms;
    }
    (total, out)
}

/// Merge adjacent unlabelled slope-+1 bands. Input must be sorted by `src_lo`.
fn merge_unlabelled_bands(bands: &[Band]) -> Vec<Band> {
    let mut out: Vec<Band> = Vec::with_capacity(bands.len());
    for &b in bands {
        if let Some(last) = out.last_mut() {
            if last.src_hi == b.src_lo && last.dst_hi() == b.dst_lo {
                last.src_hi = b.src_hi;
                continue;
            }
        }
        out.push(b);
    }
    out
}

/// Re-index bands whose src and dst lie in sorted target intervals `target_ivs` into compact
/// local coordinates `0..sum_len`.
fn compact_bands(bands: &[Band], target_ivs: &[(u32, u32)]) -> Vec<Band> {
    let mut prefix = Vec::with_capacity(target_ivs.len());
    let mut acc = 0u32;
    for &(lo, hi) in target_ivs {
        prefix.push(acc);
        acc += hi - lo;
    }
    let map_row = |r: u32| -> u32 {
        let idx = target_ivs.partition_point(|&(lo, _)| lo <= r) - 1;
        let (lo, hi) = target_ivs[idx];
        debug_assert!(r >= lo && r < hi);
        prefix[idx] + (r - lo)
    };
    let mut out = Vec::with_capacity(bands.len());
    for &b in bands {
        let len = b.len();
        out.push(Band {
            src_lo: map_row(b.src_lo),
            src_hi: map_row(b.src_lo) + len,
            dst_lo: map_row(b.dst_lo),
        });
    }
    out.sort_unstable_by_key(|b| b.src_lo);
    out
}

/// Split a band partition `bands` (covering `0..m` with pairwise disjoint src and dst)
/// at all interval endpoints of `target_ivs` (on both src and dst as needed) so every band
/// either lies wholly inside `target_ivs` or wholly outside.
fn split_at_target_src(bands: &[Band], target_ivs: &[(u32, u32)]) -> (Vec<Band>, Vec<Band>) {
    let mut in_t = Vec::new();
    let mut out_t = Vec::new();
    let mut ti = 0usize;
    for &b in bands {
        let mut cur = b.src_lo;
        while cur < b.src_hi {
            while ti < target_ivs.len() && target_ivs[ti].1 <= cur {
                ti += 1;
            }
            if ti < target_ivs.len() && target_ivs[ti].0 <= cur {
                // Inside target_ivs[ti]
                let seg_hi = b.src_hi.min(target_ivs[ti].1);
                in_t.push(Band {
                    src_lo: cur,
                    src_hi: seg_hi,
                    dst_lo: b.dst_lo + (cur - b.src_lo),
                });
                cur = seg_hi;
            } else {
                // Outside target_ivs
                let next_t = if ti < target_ivs.len() {
                    target_ivs[ti].0
                } else {
                    u32::MAX
                };
                let seg_hi = b.src_hi.min(next_t);
                out_t.push(Band {
                    src_lo: cur,
                    src_hi: seg_hi,
                    dst_lo: b.dst_lo + (cur - b.src_lo),
                });
                cur = seg_hi;
            }
        }
    }
    (in_t, out_t)
}

/// Frontier hop-composition `E_hop`: advance target-source bands through non-target bands
/// until all pieces land inside single contiguous target interval `[t_lo, t_hi)`.
/// Returns `(settled_bands_in_orig_coords, hops)`.
fn eliminate_hop_interval(bands: &[Band], t_lo: u32, t_hi: u32) -> (Vec<Band>, u64) {
    let total_rows = bands.last().map_or(0, |b| b.src_hi) as usize;
    // Direct bucket index: bucket[r >> 5] gives the band index covering row `(r & !31)`.
    const SHIFT: usize = 5;
    let n_buckets = (total_rows >> SHIFT) + 2;
    let mut bucket = vec![0u32; n_buckets];
    {
        let mut bi = 0usize;
        for b_idx in 0..n_buckets {
            let row = (b_idx << SHIFT) as u32;
            while bi + 1 < bands.len() && bands[bi].src_hi <= row {
                bi += 1;
            }
            bucket[b_idx] = bi as u32;
        }
    }

    let mut stack: Vec<Band> = Vec::with_capacity(bands.len() / 4 + 64);
    // Collect initial bands whose source intersects [t_lo, t_hi)
    let mut bi = bucket[(t_lo as usize) >> SHIFT] as usize;
    while bi < bands.len() && bands[bi].src_hi <= t_lo {
        bi += 1;
    }
    while bi < bands.len() && bands[bi].src_lo < t_hi {
        let b = bands[bi];
        let lo = b.src_lo.max(t_lo);
        let hi = b.src_hi.min(t_hi);
        stack.push(Band {
            src_lo: lo,
            src_hi: hi,
            dst_lo: b.dst_lo + (lo - b.src_lo),
        });
        bi += 1;
    }

    let mut settled = Vec::with_capacity(stack.len() * 2);
    let mut hops = 0u64;

    while let Some(piece) = stack.pop() {
        let mut d_cur = piece.dst_lo;
        let d_end = piece.dst_hi();

        // Part 1: left of target [d_cur, min(d_end, t_lo))
        if d_cur < t_lo {
            let seg_end = d_end.min(t_lo);
            let mut idx = bucket[(d_cur as usize) >> SHIFT] as usize;
            while bands[idx].src_hi <= d_cur {
                idx += 1;
            }
            while d_cur < seg_end {
                let b = bands[idx];
                let step_hi = seg_end.min(b.src_hi);
                let seg_len = step_hi - d_cur;
                let off = d_cur - piece.dst_lo;
                stack.push(Band {
                    src_lo: piece.src_lo + off,
                    src_hi: piece.src_lo + off + seg_len,
                    dst_lo: b.dst_lo + (d_cur - b.src_lo),
                });
                hops += 1;
                d_cur = step_hi;
                idx += 1;
            }
        }
        // Part 2: inside target [d_cur, min(d_end, t_hi))
        if d_cur < d_end && d_cur < t_hi {
            let seg_hi = d_end.min(t_hi);
            let off = d_cur - piece.dst_lo;
            settled.push(Band {
                src_lo: piece.src_lo + off,
                src_hi: piece.src_lo + off + (seg_hi - d_cur),
                dst_lo: d_cur,
            });
            d_cur = seg_hi;
        }
        // Part 3: right of target [d_cur, d_end)
        if d_cur < d_end {
            let mut idx = bucket[(d_cur as usize) >> SHIFT] as usize;
            while bands[idx].src_hi <= d_cur {
                idx += 1;
            }
            while d_cur < d_end {
                let b = bands[idx];
                let step_hi = d_end.min(b.src_hi);
                let seg_len = step_hi - d_cur;
                let off = d_cur - piece.dst_lo;
                stack.push(Band {
                    src_lo: piece.src_lo + off,
                    src_hi: piece.src_lo + off + seg_len,
                    dst_lo: b.dst_lo + (d_cur - b.src_lo),
                });
                hops += 1;
                d_cur = step_hi;
                idx += 1;
            }
        }
    }
    settled.sort_unstable_by_key(|b| b.src_lo);
    (settled, hops)
}

fn eliminate_hop(bands: &[Band], target_ivs: &[(u32, u32)]) -> (Vec<Band>, u64) {
    assert_eq!(target_ivs.len(), 1);
    eliminate_hop_interval(bands, target_ivs[0].0, target_ivs[0].1)
}

/// Resolve a single non-target band `x` that may self-overlap (`[x.src_lo, x.src_hi)` intersects
/// `[x.dst_lo, x.dst_hi)`) into 0, 1, or 2 disjoint `Entry -> Exit` bands whose destinations are
/// strictly outside `[x.src_lo, x.src_hi)`.
fn contract_self_loop(x: Band) -> ([Band; 2], usize) {
    let dummy = Band {
        src_lo: 0,
        src_hi: 0,
        dst_lo: 0,
    };
    let len = x.len();
    if x.dst_lo == x.src_lo {
        // Pure fixed points (1-cycles inside S \ T); unreachable from T.
        return ([dummy, dummy], 0);
    }
    if x.dst_hi() <= x.src_lo || x.dst_lo >= x.src_hi {
        // No self-overlap.
        return ([x, dummy], 1);
    }
    if x.dst_lo > x.src_lo {
        // Shift right by d = x.dst_lo - x.src_lo < len.
        // Entry = [src_lo, src_lo + d), Exit = [src_hi, src_hi + d).
        let d = x.dst_lo - x.src_lo;
        let rem = len % d;
        if rem == 0 {
            (
                [
                    Band {
                        src_lo: x.src_lo,
                        src_hi: x.src_lo + d,
                        dst_lo: x.src_hi,
                    },
                    dummy,
                ],
                1,
            )
        } else {
            (
                [
                    Band {
                        src_lo: x.src_lo,
                        src_hi: x.src_lo + rem,
                        dst_lo: x.src_hi + (d - rem),
                    },
                    Band {
                        src_lo: x.src_lo + rem,
                        src_hi: x.src_lo + d,
                        dst_lo: x.src_hi,
                    },
                ],
                2,
            )
        }
    } else {
        // Shift left by d = x.src_lo - x.dst_lo < len.
        // Entry = [src_hi - d, src_hi), Exit = [src_lo - d, src_lo).
        let d = x.src_lo - x.dst_lo;
        let rem = len % d;
        if rem == 0 {
            (
                [
                    Band {
                        src_lo: x.src_hi - d,
                        src_hi: x.src_hi,
                        dst_lo: x.src_lo - d,
                    },
                    dummy,
                ],
                1,
            )
        } else {
            (
                [
                    Band {
                        src_lo: x.src_hi - d,
                        src_hi: x.src_hi - rem,
                        dst_lo: x.src_lo - d + rem,
                    },
                    Band {
                        src_lo: x.src_hi - rem,
                        src_hi: x.src_hi,
                        dst_lo: x.src_lo - d,
                    },
                ],
                2,
            )
        }
    }
}

/// One-pass backward substitution `E_sub`: eliminate all bands in `S \ T` in increasing `src_lo`
/// order, maintaining all live bands indexed by `dst_lo` and `src_lo` (pairwise disjoint).
/// Returns `(surviving_target_bands_in_orig_coords, substitution_steps)`.
fn eliminate_sub(bands: &[Band], target_ivs: &[(u32, u32)]) -> (Vec<Band>, u64) {
    let (in_t, out_t) = split_at_target_src(bands, target_ivs);
    // Live bands keyed by `src_lo` (for popping non-target bands in increasing `src_lo` order)
    // and by `dst_lo` (for range-querying all live bands pointing into `[x_lo, x_hi)`).
    let mut by_src: BTreeMap<u32, Band> = BTreeMap::new();
    let mut by_dst: BTreeMap<u32, Band> = BTreeMap::new();
    for &b in &in_t {
        by_src.insert(b.src_lo, b);
        by_dst.insert(b.dst_lo, b);
    }
    for &b in &out_t {
        by_src.insert(b.src_lo, b);
        by_dst.insert(b.dst_lo, b);
    }

    // Track non-target source intervals to eliminate in increasing src_lo order.
    let mut elim_cursor = 0u32;
    let mut ti = 0usize;
    let mut steps = 0u64;
    let mut incoming: Vec<Band> = Vec::new();

    loop {
        // Advance elim_cursor past any target intervals
        while ti < target_ivs.len() && target_ivs[ti].1 <= elim_cursor {
            ti += 1;
        }
        if ti < target_ivs.len() && target_ivs[ti].0 <= elim_cursor {
            elim_cursor = target_ivs[ti].1;
            continue;
        }
        let next_band = match by_src.range(elim_cursor..).next() {
            Some((&k, &b)) => (k, b),
            None => break,
        };
        let (k, x) = next_band;
        // Check if k is inside a target interval
        while ti < target_ivs.len() && target_ivs[ti].1 <= k {
            ti += 1;
        }
        if ti < target_ivs.len() && target_ivs[ti].0 <= k {
            elim_cursor = target_ivs[ti].1;
            continue;
        }
        // x is a non-target band! Remove x from both maps.
        by_src.remove(&x.src_lo);
        by_dst.remove(&x.dst_lo);
        elim_cursor = x.src_hi;

        // Resolve self-overlap of x in O(1) into 0..=2 Entry -> Exit pieces.
        let (pieces, n_pieces) = contract_self_loop(x);
        if n_pieces == 0 {
            continue;
        }

        // For each Entry -> Exit piece, find all live bands whose destination overlaps [p.src_lo, p.src_hi).
        for p_idx in 0..n_pieces {
            let p = pieces[p_idx];
            let p_lo = p.src_lo;
            let p_hi = p.src_hi;
            incoming.clear();

            // Check predecessor band in by_dst that might straddle p_lo
            if let Some((_, &prev_b)) = by_dst.range(..p_lo).next_back() {
                if prev_b.dst_hi() > p_lo {
                    incoming.push(prev_b);
                }
            }
            for (_, &b) in by_dst.range(p_lo..p_hi) {
                incoming.push(b);
            }

            for &b in &incoming {
                by_src.remove(&b.src_lo);
                by_dst.remove(&b.dst_lo);

                let ov_lo = b.dst_lo.max(p_lo);
                let ov_hi = b.dst_hi().min(p_hi);
                debug_assert!(ov_lo < ov_hi);

                // Left non-overlapping piece of b
                if b.dst_lo < ov_lo {
                    let left_len = ov_lo - b.dst_lo;
                    let lb = Band {
                        src_lo: b.src_lo,
                        src_hi: b.src_lo + left_len,
                        dst_lo: b.dst_lo,
                    };
                    by_src.insert(lb.src_lo, lb);
                    by_dst.insert(lb.dst_lo, lb);
                }
                // Middle overlapping piece composed through p
                let mid_off = ov_lo - b.dst_lo;
                let mid_len = ov_hi - ov_lo;
                let mb = Band {
                    src_lo: b.src_lo + mid_off,
                    src_hi: b.src_lo + mid_off + mid_len,
                    dst_lo: p.dst_lo + (ov_lo - p_lo),
                };
                by_src.insert(mb.src_lo, mb);
                by_dst.insert(mb.dst_lo, mb);
                steps += 1;

                // Right non-overlapping piece of b
                if ov_hi < b.dst_hi() {
                    let right_off = ov_hi - b.dst_lo;
                    let rb = Band {
                        src_lo: b.src_lo + right_off,
                        src_hi: b.src_hi,
                        dst_lo: ov_hi,
                    };
                    by_src.insert(rb.src_lo, rb);
                    by_dst.insert(rb.dst_lo, rb);
                }
            }
        }
    }

    let out: Vec<Band> = by_src.into_values().collect();
    (out, steps)
}

/// Verify that `bands` (in compact local coords `0..m`) reproduces `expected_rho` exactly.
fn verify_bands_exact(bands: &[Band], expected_rho: &[u32], ctx: &str) {
    let m = expected_rho.len();
    let mut covered = 0usize;
    let mut prev_hi = 0u32;
    for &b in bands {
        assert_eq!(b.src_lo, prev_hi, "band gap/overlap in {ctx}");
        for off in 0..b.len() {
            let s = (b.src_lo + off) as usize;
            let d = b.dst_lo + off;
            assert_eq!(
                expected_rho[s], d,
                "exactness mismatch in {ctx} at local row {s}: expected {}, got {d}",
                expected_rho[s]
            );
        }
        prev_hi = b.src_hi;
        covered += b.len() as usize;
    }
    assert_eq!(covered, m, "coverage mismatch in {ctx}");
}

/// Recursive Schur-complement binary alphabet halving for all `sigma` letters.
/// Returns `(total_steps, sum_leaf_bands)`.
#[allow(clippy::too_many_arguments)]
fn alphabet_halving(
    bands: &[Band],
    letters: &[(u8, u32, u32, u32)], // (byte, local_lo, local_hi, weight)
    use_sub: bool,
    merge_unlabelled: bool,
    expected_rhos: &[Vec<u32>; 256],
    level_steps: &mut Vec<u64>,
    level_bands: &mut Vec<u64>,
    depth: usize,
) -> (u64, u64) {
    if level_steps.len() <= depth {
        level_steps.resize(depth + 1, 0);
        level_bands.resize(depth + 1, 0);
    }
    level_bands[depth] += bands.len() as u64;

    if letters.len() == 1 {
        let c = letters[0].0 as usize;
        verify_bands_exact(bands, &expected_rhos[c], "alphabet_halving leaf");
        return (0, bands.len() as u64);
    }

    // Balanced split by weight (keeping letter order contiguous so each side is a single interval!)
    let total_w: u64 = letters.iter().map(|x| u64::from(x.3)).sum();
    let half_w = total_w / 2;
    let mut acc = 0u64;
    let mut split = 1usize;
    let mut best_diff = u64::MAX;
    for i in 1..letters.len() {
        acc += u64::from(letters[i - 1].3);
        let diff = acc.abs_diff(half_w);
        if diff < best_diff {
            best_diff = diff;
            split = i;
        }
    }

    let left_letters = &letters[..split];
    let right_letters = &letters[split..];

    let left_lo = left_letters.first().unwrap().1;
    let left_hi = left_letters.last().unwrap().2;
    let right_lo = right_letters.first().unwrap().1;
    let right_hi = right_letters.last().unwrap().2;
    debug_assert_eq!(left_hi, right_lo);

    let (mut left_bands, left_steps) = if use_sub {
        eliminate_sub(bands, &[(left_lo, left_hi)])
    } else {
        eliminate_hop(bands, &[(left_lo, left_hi)])
    };
    let (mut right_bands, right_steps) = if use_sub {
        eliminate_sub(bands, &[(right_lo, right_hi)])
    } else {
        eliminate_hop(bands, &[(right_lo, right_hi)])
    };

    level_steps[depth] += left_steps + right_steps;

    left_bands = compact_bands(&left_bands, &[(left_lo, left_hi)]);
    right_bands = compact_bands(&right_bands, &[(right_lo, right_hi)]);
    if merge_unlabelled {
        left_bands = merge_unlabelled_bands(&left_bands);
        right_bands = merge_unlabelled_bands(&right_bands);
    }

    let left_local: Vec<(u8, u32, u32, u32)> = left_letters
        .iter()
        .map(|&(b, lo, hi, w)| (b, lo - left_lo, hi - left_lo, w))
        .collect();
    let right_local: Vec<(u8, u32, u32, u32)> = right_letters
        .iter()
        .map(|&(b, lo, hi, w)| (b, lo - right_lo, hi - right_lo, w))
        .collect();

    let (ls, lb) = alphabet_halving(
        &left_bands,
        &left_local,
        use_sub,
        merge_unlabelled,
        expected_rhos,
        level_steps,
        level_bands,
        depth + 1,
    );
    let (rs, rb) = alphabet_halving(
        &right_bands,
        &right_local,
        use_sub,
        merge_unlabelled,
        expected_rhos,
        level_steps,
        level_bands,
        depth + 1,
    );
    (left_steps + right_steps + ls + rs, lb + rb)
}

#[derive(Default)]
struct BlockMetrics {
    block_idx: usize,
    n: usize,
    r_l: usize,
    sigma: usize,
    // Target top_3gram W inside C = I(w[0])
    w0: u8,
    c_len: usize,
    w_len: usize,
    r_d_w: usize,
    r_l_c: usize,
    b_rho_c: usize,
    sigma_c: usize,
    // Q3: all-sigma depth-1 census
    sum_r_lc: u64,
    sum_b_rho_c: u64,
    sum_sigma_c: u64,
    sum_chain_alph: u64,
    // Q4: all-sigma acquisition steps
    s_hop: u64,
    s_sub: u64,
    h1_run_hop: u64,
    h1_run_sub: u64,
    h2_row_hop: u64,
    h2_row_sub: u64,
    h3_unlab_run_hop: u64,
    h3_unlab_run_sub: u64,
    h3_unlab_row_hop: u64,
    h3_unlab_row_sub: u64,
    // Q5: single-context & multi-context factored induction
    direct_w_hop: u64,
    direct_w_sub: u64,
    l_to_c_hop: u64,
    l_to_c_sub: u64,
    c_to_w_lab_hop: u64,
    c_to_w_lab_sub: u64,
    c_to_w_unlab_hop: u64,
    c_to_w_unlab_sub: u64,
    // Multi-context K in {1, 2, 4, 8, 16} inside C
    n_trigrams_in_c: usize,
    multi_direct_hop: [u64; 5],
    multi_direct_sub: [u64; 5],
    multi_fact_lab_hop: [u64; 5],
    multi_fact_lab_sub: [u64; 5],
    multi_fact_unlab_hop: [u64; 5],
    multi_fact_unlab_sub: [u64; 5],
}

fn process_block(
    block_idx: usize,
    l: &[u8],
    level_steps_h1_sub: &mut Vec<u64>,
    level_bands_h1_sub: &mut Vec<u64>,
    level_steps_h3_sub: &mut Vec<u64>,
    level_bands_h3_sub: &mut Vec<u64>,
) -> BlockMetrics {
    let n = l.len();
    let mut counts = [0u32; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c_off = [0u32; 256];
    let mut acc = 0u32;
    let mut active_letters: Vec<u8> = Vec::new();
    for b in 0..256 {
        c_off[b] = acc;
        if counts[b] > 0 {
            active_letters.push(b as u8);
            acc += counts[b];
        }
    }
    let sigma = active_letters.len();

    let mut lf = vec![0u32; n];
    let mut fl = vec![0u32; n];
    let mut f = vec![0u8; n];
    let mut cur = c_off;
    for &b in &active_letters {
        let lo = c_off[b as usize] as usize;
        let hi = lo + counts[b as usize] as usize;
        f[lo..hi].fill(b);
    }
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] = j + 1;
        lf[i] = j;
        fl[j as usize] = i as u32;
    }

    // Build initial L-run bands (r(L) bands).
    let mut init_bands: Vec<Band> = Vec::with_capacity(n / 8 + 16);
    let mut run_lo = 0usize;
    for i in 1..n {
        if l[i] != l[i - 1] {
            init_bands.push(Band {
                src_lo: run_lo as u32,
                src_hi: i as u32,
                dst_lo: lf[run_lo],
            });
            run_lo = i;
        }
    }
    init_bands.push(Band {
        src_lo: run_lo as u32,
        src_hi: n as u32,
        dst_lo: lf[run_lo],
    });
    let r_l = init_bands.len();

    // Verify single cycle (primitive block) and build text + SA + ISA + Kasai LCP in O(n).
    let mut text = vec![0u8; n];
    let mut sa = vec![0u32; n]; // sa[row] = text pos of row
    let mut isa = vec![0u32; n]; // isa[pos] = row of pos
    let mut row = 0u32;
    for pos in 0..n {
        text[pos] = f[row as usize];
        sa[row as usize] = pos as u32;
        isa[pos] = row;
        row = fl[row as usize];
    }
    assert_eq!(row, 0, "block {block_idx} is not single-cycle!");

    // Kasai O(n) circular LCP: lcp[i] = lcp(row i, row i+1) for i in 0..n-1.
    let mut lcp = vec![0u32; n];
    let mut h = 0usize;
    for pos in 0..n {
        let r = isa[pos] as usize;
        if r + 1 == n {
            h = 0;
            continue;
        }
        let pos2 = sa[r + 1] as usize;
        while h < n && text[(pos + h) % n] == text[(pos2 + h) % n] {
            h += 1;
        }
        lcp[r] = h as u32;
        h = h.saturating_sub(1);
    }

    // Compute exact rho_c (in local 0..count[c] coords) AND forward return distance next_occ_dist[r]
    // for ALL c in Sigma in ONE O(n) pass over forward text order!
    let mut expected_rhos: [Vec<u32>; 256] = std::array::from_fn(|_| Vec::new());
    for &b in &active_letters {
        expected_rhos[b as usize] = vec![u32::MAX; counts[b as usize] as usize];
    }
    let mut next_occ_dist = vec![0u32; n];
    let mut first_pos = [usize::MAX; 256];
    let mut last_pos = [usize::MAX; 256];
    for pos in 0..n {
        let b = text[pos] as usize;
        let r_cur = isa[pos];
        if first_pos[b] == usize::MAX {
            first_pos[b] = pos;
        } else {
            let p_prev = last_pos[b];
            let r_prev = isa[p_prev];
            let base = c_off[b];
            // Backward first return from r_cur is r_prev
            expected_rhos[b][(r_cur - base) as usize] = r_prev - base;
            // Forward return distance from r_prev to r_cur is pos - p_prev
            next_occ_dist[r_prev as usize] = (pos - p_prev) as u32;
        }
        last_pos[b] = pos;
    }
    // Wrap-around per active letter
    for &b in &active_letters {
        let bi = b as usize;
        let p_first = first_pos[bi];
        let p_last = last_pos[bi];
        let r_first = isa[p_first];
        let r_last = isa[p_last];
        let base = c_off[bi];
        expected_rhos[bi][(r_first - base) as usize] = r_last - base;
        next_occ_dist[r_last as usize] = (n - p_last + p_first) as u32;
    }

    // Verify Theorem 1 (chain alphabets) and Theorem 2 (unlabelled routing bands) for ALL c in Sigma!
    let mut per_letter_chain_hits = [0u64; 256];
    let mut sum_chain_alph = 0u64;
    let mut seen_stamp = [0u32; 256];
    let mut stamp = 0u32;
    for i in 0..n - 1 {
        if l[i] == l[i + 1] {
            continue;
        }
        stamp += 1;
        let mut u = i;
        let mut cnt = 0u64;
        loop {
            if f[u] == f[u + 1] {
                let b = f[u] as usize;
                if seen_stamp[b] != stamp {
                    seen_stamp[b] = stamp;
                    per_letter_chain_hits[b] += 1;
                    cnt += 1;
                }
                let p1 = fl[u] as usize;
                let p2 = fl[u + 1] as usize;
                if p2 == p1 + 1 {
                    u = p1;
                    continue;
                }
            }
            break;
        }
        sum_chain_alph += cnt;
    }

    let mut sum_r_lc = 0u64;
    let mut sum_b_rho_c = 0u64;
    let mut sum_sigma_c = 0u64;
    let mut r_lc_arr = [0usize; 256];
    let mut b_rho_c_arr = [0usize; 256];
    let mut sigma_c_arr = [0usize; 256];

    for &b in &active_letters {
        let bi = b as usize;
        let lo = c_off[bi] as usize;
        let m = counts[bi] as usize;
        let rho = &expected_rhos[bi];

        // Compute exact canonical F_c codes on 0..m via Return-Boundary criterion:
        // x and x+1 share outgoing return word to c iff lcp[lo + x] >= next_occ_dist[lo + x] + 1.
        let mut f_code = vec![0u32; m];
        let mut cur_code = 0u32;
        for x in 0..m - 1 {
            if lcp[lo + x] < next_occ_dist[lo + x] + 1 {
                cur_code += 1;
            }
            f_code[x + 1] = cur_code;
        }
        let sc = (cur_code + 1) as usize;

        // L_c[j] = F_c[rho_c[j]]
        let mut l_code = vec![0u32; m];
        let mut first_c = vec![u32::MAX; sc];
        let mut last_c = vec![0u32; sc];
        for j in 0..m {
            let code = f_code[rho[j] as usize];
            l_code[j] = code;
            let ci = code as usize;
            if first_c[ci] == u32::MAX {
                first_c[ci] = j as u32;
            }
            last_c[ci] = j as u32;
        }
        let mut rc = 1usize;
        let mut bc = 1usize;
        for j in 0..m - 1 {
            if l_code[j] != l_code[j + 1] {
                rc += 1;
            }
            if rho[j + 1] != rho[j] + 1 {
                bc += 1;
            }
        }
        let mut merges = 0usize;
        for a in 0..sc - 1 {
            if last_c[a] + 1 == first_c[a + 1] {
                merges += 1;
            }
        }
        // Assert Theorem 1 per-letter & Theorem 2 exactness!
        assert_eq!(
            (rc - 1) as u64,
            per_letter_chain_hits[bi],
            "Theorem 1 mismatch on block {block_idx} byte {bi}"
        );
        assert_eq!(
            bc,
            rc - merges,
            "Theorem 2 mismatch on block {block_idx} byte {bi}"
        );
        r_lc_arr[bi] = rc;
        b_rho_c_arr[bi] = bc;
        sigma_c_arr[bi] = sc;
        sum_r_lc += rc as u64;
        sum_b_rho_c += bc as u64;
        sum_sigma_c += sc as u64;
    }
    assert_eq!(sum_r_lc - sigma as u64, sum_chain_alph);

    // Find all distinct trigrams (contiguous intervals in F-order).
    let mut trigrams: Vec<(u8, u32, u32)> = Vec::new(); // (first_byte, lo, hi)
    {
        let mut i = 0usize;
        while i < n {
            let c0 = f[i];
            let r1 = fl[i] as usize;
            let c1 = f[r1];
            let r2 = fl[r1] as usize;
            let c2 = f[r2];
            let mut j = i + 1;
            while j < n {
                let s1 = fl[j] as usize;
                let s2 = fl[s1] as usize;
                if f[j] == c0 && f[s1] == c1 && f[s2] == c2 {
                    j += 1;
                } else {
                    break;
                }
            }
            trigrams.push((c0, i as u32, j as u32));
            i = j;
        }
    }
    // Top trigram: longest interval, tie-break smallest lo.
    let &(w0, w_lo, w_hi) = trigrams
        .iter()
        .max_by(|a, b| (a.2 - a.1).cmp(&(b.2 - b.1)).then_with(|| b.1.cmp(&a.1)))
        .unwrap();
    let w_len = (w_hi - w_lo) as usize;
    let c_lo = c_off[w0 as usize];
    let c_len = counts[w0 as usize] as usize;

    // Direct r_D(I(w)) via Theorem 1 / direct backward walk for E0 verification
    let mut r_d_w = 1usize;
    {
        // Count L-run boundaries hitting interior of [w_lo, w_hi)
        for i in 0..n - 1 {
            if l[i] == l[i + 1] {
                continue;
            }
            let mut u = i;
            loop {
                if u >= w_lo as usize && u + 1 < w_hi as usize {
                    r_d_w += 1;
                    break;
                }
                if f[u] == f[u + 1] {
                    let p1 = fl[u] as usize;
                    let p2 = fl[u + 1] as usize;
                    if p2 == p1 + 1 {
                        u = p1;
                        continue;
                    }
                }
                break;
            }
        }
    }

    // Q4: All-sigma acquisition of {rho_c}_{c in Sigma}
    // Count L-runs inside each I(c) for H1 run-balanced weighting.
    let mut runs_in_c = [0u32; 256];
    for &b in &active_letters {
        let lo = c_off[b as usize] as usize;
        let hi = lo + counts[b as usize] as usize;
        let mut r_in = 1u32;
        for i in lo + 1..hi {
            if l[i] != l[i - 1] {
                r_in += 1;
            }
        }
        runs_in_c[b as usize] = r_in;
    }

    // Baseline S: sigma separate direct eliminations L -> I(c)
    let mut s_hop = 0u64;
    let mut s_sub = 0u64;
    let mut c_target_bands_lab: Vec<Band> = Vec::new();
    let mut l_to_c_hop = 0u64;
    let mut l_to_c_sub = 0u64;
    for &b in &active_letters {
        let bi = b as usize;
        let lo = c_off[bi];
        let hi = lo + counts[bi];
        let (hb, hs) = eliminate_hop(&init_bands, &[(lo, hi)]);
        let hb_c = compact_bands(&hb, &[(lo, hi)]);
        verify_bands_exact(&hb_c, &expected_rhos[bi], "S_hop");
        s_hop += hs;

        let (sb, ss) = eliminate_sub(&init_bands, &[(lo, hi)]);
        let sb_c = compact_bands(&sb, &[(lo, hi)]);
        verify_bands_exact(&sb_c, &expected_rhos[bi], "S_sub");
        s_sub += ss;

        if b == w0 {
            l_to_c_hop = hs;
            l_to_c_sub = ss;
            c_target_bands_lab = sb_c;
        }
    }

    let letters_run_w: Vec<(u8, u32, u32, u32)> = active_letters
        .iter()
        .map(|&b| {
            let bi = b as usize;
            (b, c_off[bi], c_off[bi] + counts[bi], runs_in_c[bi])
        })
        .collect();
    let letters_row_w: Vec<(u8, u32, u32, u32)> = active_letters
        .iter()
        .map(|&b| {
            let bi = b as usize;
            (b, c_off[bi], c_off[bi] + counts[bi], counts[bi])
        })
        .collect();

    let mut dummy_ls = Vec::new();
    let mut dummy_lb = Vec::new();
    let (h1_run_hop, _) = alphabet_halving(
        &init_bands,
        &letters_run_w,
        false,
        false,
        &expected_rhos,
        &mut dummy_ls,
        &mut dummy_lb,
        0,
    );
    let (h1_run_sub, _) = alphabet_halving(
        &init_bands,
        &letters_run_w,
        true,
        false,
        &expected_rhos,
        level_steps_h1_sub,
        level_bands_h1_sub,
        0,
    );
    let (h2_row_hop, _) = alphabet_halving(
        &init_bands,
        &letters_row_w,
        false,
        false,
        &expected_rhos,
        &mut dummy_ls,
        &mut dummy_lb,
        0,
    );
    let (h2_row_sub, _) = alphabet_halving(
        &init_bands,
        &letters_row_w,
        true,
        false,
        &expected_rhos,
        &mut dummy_ls,
        &mut dummy_lb,
        0,
    );
    let (h3_unlab_run_hop, _) = alphabet_halving(
        &init_bands,
        &letters_run_w,
        false,
        true,
        &expected_rhos,
        &mut dummy_ls,
        &mut dummy_lb,
        0,
    );
    let (h3_unlab_run_sub, _) = alphabet_halving(
        &init_bands,
        &letters_run_w,
        true,
        true,
        &expected_rhos,
        level_steps_h3_sub,
        level_bands_h3_sub,
        0,
    );
    let (h3_unlab_row_hop, _) = alphabet_halving(
        &init_bands,
        &letters_row_w,
        false,
        true,
        &expected_rhos,
        &mut dummy_ls,
        &mut dummy_lb,
        0,
    );
    let (h3_unlab_row_sub, _) = alphabet_halving(
        &init_bands,
        &letters_row_w,
        true,
        true,
        &expected_rhos,
        &mut dummy_ls,
        &mut dummy_lb,
        0,
    );

    // Q5: Single-context L -> W vs L -> C -> W, and multi-context top-K inside C = I(w0)
    let c_target_bands_unlab = merge_unlabelled_bands(&c_target_bands_lab);
    assert_eq!(c_target_bands_unlab.len(), b_rho_c_arr[w0 as usize]);

    let mut trigrams_in_c: Vec<(u32, u32)> = trigrams
        .iter()
        .filter(|&&(c0, _, _)| c0 == w0)
        .map(|&(_, lo, hi)| (lo, hi))
        .collect();
    trigrams_in_c
        .sort_unstable_by(|a, b| (b.1 - b.0).cmp(&(a.1 - a.0)).then_with(|| a.0.cmp(&b.0)));
    assert_eq!(trigrams_in_c[0], (w_lo, w_hi));

    let max_k = trigrams_in_c.len().min(16);
    let mut direct_hop_k = Vec::with_capacity(max_k);
    let mut direct_sub_k = Vec::with_capacity(max_k);
    let mut c2w_lab_hop_k = Vec::with_capacity(max_k);
    let mut c2w_lab_sub_k = Vec::with_capacity(max_k);
    let mut c2w_unlab_hop_k = Vec::with_capacity(max_k);
    let mut c2w_unlab_sub_k = Vec::with_capacity(max_k);

    for &(t_lo, t_hi) in &trigrams_in_c[..max_k] {
        // Compute direct expected rho_W on [t_lo, t_hi) in local coords 0..(t_hi - t_lo)
        let m_w = (t_hi - t_lo) as usize;
        let mut exp_rho_w = vec![0u32; m_w];
        for idx in 0..m_w {
            let mut cur_r = t_lo + idx as u32;
            loop {
                cur_r = lf[cur_r as usize];
                if cur_r >= t_lo && cur_r < t_hi {
                    exp_rho_w[idx] = cur_r - t_lo;
                    break;
                }
            }
        }

        let (dhb, dhs) = eliminate_hop(&init_bands, &[(t_lo, t_hi)]);
        let dhb_c = compact_bands(&dhb, &[(t_lo, t_hi)]);
        verify_bands_exact(&dhb_c, &exp_rho_w, "Q5 direct_hop");
        let (dsb, dss) = eliminate_sub(&init_bands, &[(t_lo, t_hi)]);
        let dsb_c = compact_bands(&dsb, &[(t_lo, t_hi)]);
        verify_bands_exact(&dsb_c, &exp_rho_w, "Q5 direct_sub");

        // Local coords inside C = [c_lo, c_hi)
        let loc_lo = t_lo - c_lo;
        let loc_hi = t_hi - c_lo;
        let (clhb, clhs) = eliminate_hop(&c_target_bands_lab, &[(loc_lo, loc_hi)]);
        let clhb_c = compact_bands(&clhb, &[(loc_lo, loc_hi)]);
        verify_bands_exact(&clhb_c, &exp_rho_w, "Q5 c2w_lab_hop");
        let (clsb, clss) = eliminate_sub(&c_target_bands_lab, &[(loc_lo, loc_hi)]);
        let clsb_c = compact_bands(&clsb, &[(loc_lo, loc_hi)]);
        verify_bands_exact(&clsb_c, &exp_rho_w, "Q5 c2w_lab_sub");

        let (cuhb, cuhs) = eliminate_hop(&c_target_bands_unlab, &[(loc_lo, loc_hi)]);
        let cuhb_c = compact_bands(&cuhb, &[(loc_lo, loc_hi)]);
        verify_bands_exact(&cuhb_c, &exp_rho_w, "Q5 c2w_unlab_hop");
        let (cusb, cuss) = eliminate_sub(&c_target_bands_unlab, &[(loc_lo, loc_hi)]);
        let cusb_c = compact_bands(&cusb, &[(loc_lo, loc_hi)]);
        verify_bands_exact(&cusb_c, &exp_rho_w, "Q5 c2w_unlab_sub");

        direct_hop_k.push(dhs);
        direct_sub_k.push(dss);
        c2w_lab_hop_k.push(clhs);
        c2w_lab_sub_k.push(clss);
        c2w_unlab_hop_k.push(cuhs);
        c2w_unlab_sub_k.push(cuss);
    }

    let ks = [1usize, 2, 4, 8, 16];
    let mut multi_direct_hop = [0u64; 5];
    let mut multi_direct_sub = [0u64; 5];
    let mut multi_fact_lab_hop = [0u64; 5];
    let mut multi_fact_lab_sub = [0u64; 5];
    let mut multi_fact_unlab_hop = [0u64; 5];
    let mut multi_fact_unlab_sub = [0u64; 5];
    for (ki, &k_val) in ks.iter().enumerate() {
        if trigrams_in_c.len() >= k_val {
            multi_direct_hop[ki] = direct_hop_k[..k_val].iter().sum();
            multi_direct_sub[ki] = direct_sub_k[..k_val].iter().sum();
            multi_fact_lab_hop[ki] = l_to_c_hop + c2w_lab_hop_k[..k_val].iter().sum::<u64>();
            multi_fact_lab_sub[ki] = l_to_c_sub + c2w_lab_sub_k[..k_val].iter().sum::<u64>();
            multi_fact_unlab_hop[ki] = l_to_c_hop + c2w_unlab_hop_k[..k_val].iter().sum::<u64>();
            multi_fact_unlab_sub[ki] = l_to_c_sub + c2w_unlab_sub_k[..k_val].iter().sum::<u64>();
        }
    }

    BlockMetrics {
        block_idx,
        n,
        r_l,
        sigma,
        w0,
        c_len,
        w_len,
        r_d_w,
        r_l_c: r_lc_arr[w0 as usize],
        b_rho_c: b_rho_c_arr[w0 as usize],
        sigma_c: sigma_c_arr[w0 as usize],
        sum_r_lc,
        sum_b_rho_c,
        sum_sigma_c,
        sum_chain_alph,
        s_hop,
        s_sub,
        h1_run_hop,
        h1_run_sub,
        h2_row_hop,
        h2_row_sub,
        h3_unlab_run_hop,
        h3_unlab_run_sub,
        h3_unlab_row_hop,
        h3_unlab_row_sub,
        direct_w_hop: direct_hop_k[0],
        direct_w_sub: direct_sub_k[0],
        l_to_c_hop,
        l_to_c_sub,
        c_to_w_lab_hop: c2w_lab_hop_k[0],
        c_to_w_lab_sub: c2w_lab_sub_k[0],
        c_to_w_unlab_hop: c2w_unlab_hop_k[0],
        c_to_w_unlab_sub: c2w_unlab_sub_k[0],
        n_trigrams_in_c: trigrams_in_c.len(),
        multi_direct_hop,
        multi_direct_sub,
        multi_fact_lab_hop,
        multi_fact_lab_sub,
        multi_fact_unlab_hop,
        multi_fact_unlab_sub,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || (args[1] != "run" && args[1] != "merge") {
        eprintln!(
            "Usage:\n  {} run WIKIDATA.bz2 OUT_DIR [--limit N | --range START END]\n  {} merge OUT_DIR SHARD_DIR...",
            args[0], args[0]
        );
        std::process::exit(2);
    }
    if args[1] == "merge" {
        merge_shards(Path::new(&args[2]), &args[3..]);
        return;
    }

    let bz2_path = &args[2];
    let out_dir = Path::new(&args[3]);
    let mut range_start = 0usize;
    let mut range_end: Option<usize> = None;
    let mut is_full = true;
    if args.len() >= 6 && args[4] == "--limit" {
        range_end = Some(args[5].parse().expect("valid --limit"));
        is_full = false;
    } else if args.len() >= 7 && args[4] == "--range" {
        range_start = args[5].parse().expect("valid range start");
        range_end = Some(args[6].parse().expect("valid range end"));
        is_full = false;
    }

    std::fs::create_dir_all(out_dir).expect("create out_dir");
    let (total_blocks, admitted) = load_admitted(bz2_path);
    eprintln!(
        "Loaded {total_blocks} total blocks, {} Open-admitted ({} held-out).",
        admitted.len(),
        admitted.len().saturating_sub(TRAIN_SPLIT_BLOCKS)
    );
    assert!(admitted.len() > TRAIN_SPLIT_BLOCKS);
    let heldout_all = &admitted[TRAIN_SPLIT_BLOCKS..];
    assert_eq!(heldout_all.len(), EXPECTED_HELDOUT_BLOCKS);

    let end = range_end
        .unwrap_or(heldout_all.len())
        .min(heldout_all.len());
    assert!(range_start < end);
    let heldout = &heldout_all[range_start..end];
    let count = heldout.len();

    let n_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(count.max(1));
    type BlockResult = (usize, BlockMetrics, Vec<u64>, Vec<u64>, Vec<u64>, Vec<u64>);
    let next_idx = std::sync::atomic::AtomicUsize::new(0);
    let results_mutex: std::sync::Mutex<Vec<BlockResult>> =
        std::sync::Mutex::new(Vec::with_capacity(count));

    std::thread::scope(|s| {
        for _ in 0..n_threads {
            let next_ref = &next_idx;
            let res_ref = &results_mutex;
            s.spawn(move || loop {
                let local_i = next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if local_i >= count {
                    break;
                }
                let global_i = range_start + local_i;
                let mut ls1 = Vec::new();
                let mut lb1 = Vec::new();
                let mut ls3 = Vec::new();
                let mut lb3 = Vec::new();
                let m = process_block(
                    TRAIN_SPLIT_BLOCKS + global_i,
                    &heldout[local_i].0,
                    &mut ls1,
                    &mut lb1,
                    &mut ls3,
                    &mut lb3,
                );
                let mut guard = res_ref.lock().unwrap();
                guard.push((global_i, m, ls1, lb1, ls3, lb3));
                let done = guard.len();
                if done.is_multiple_of(5) || done == count {
                    eprintln!(
                        "  [{done}/{count}] completed block {}",
                        TRAIN_SPLIT_BLOCKS + global_i
                    );
                }
            });
        }
    });

    let mut collected = results_mutex.into_inner().unwrap();
    collected.sort_unstable_by_key(|x| x.0);

    let mut rows = Vec::with_capacity(count);
    let mut level_steps_h1_sub = Vec::new();
    let mut level_bands_h1_sub = Vec::new();
    let mut level_steps_h3_sub = Vec::new();
    let mut level_bands_h3_sub = Vec::new();
    for (_idx, m, ls1, lb1, ls3, lb3) in collected {
        for (dst, src) in [
            (&mut level_steps_h1_sub, ls1),
            (&mut level_bands_h1_sub, lb1),
            (&mut level_steps_h3_sub, ls3),
            (&mut level_bands_h3_sub, lb3),
        ] {
            if dst.len() < src.len() {
                dst.resize(src.len(), 0);
            }
            for (d, v) in src.into_iter().enumerate() {
                dst[d] += v;
            }
        }
        rows.push(m);
    }

    write_outputs(
        out_dir,
        &rows,
        &level_steps_h1_sub,
        &level_bands_h1_sub,
        &level_steps_h3_sub,
        &level_bands_h3_sub,
        is_full,
    );
}

fn write_outputs(
    out_dir: &Path,
    rows: &[BlockMetrics],
    level_steps_h1_sub: &[u64],
    level_bands_h1_sub: &[u64],
    level_steps_h3_sub: &[u64],
    level_bands_h3_sub: &[u64],
    enforce_e0: bool,
) {
    let count = rows.len();
    let tot_n: u64 = rows.iter().map(|r| r.n as u64).sum();
    let tot_r_l: u64 = rows.iter().map(|r| r.r_l as u64).sum();
    let tot_k: u64 = rows.iter().map(|r| r.w_len as u64).sum();
    let tot_rd: u64 = rows.iter().map(|r| r.r_d_w as u64).sum();
    if enforce_e0 {
        assert_eq!(count, EXPECTED_HELDOUT_BLOCKS, "E0 block count mismatch");
        assert_eq!(tot_n, EXPECTED_SUM_N, "E0 mismatch on sum n");
        assert_eq!(tot_k, EXPECTED_SUM_K, "E0 mismatch on sum k");
        assert_eq!(tot_rd, EXPECTED_SUM_RD, "E0 mismatch on sum r_D");
        assert_eq!(tot_r_l, EXPECTED_SUM_RL, "E0 mismatch on sum r(L)");
        eprintln!(
            "E0 CONSISTENCY PASS: 116 blocks, sum_n={tot_n}, sum_k={tot_k}, sum_r_D={tot_rd}, sum_r_L={tot_r_l}."
        );
    }

    // Write per-block TSV
    let tsv_path = out_dir.join("heldout_blocks.tsv");
    let mut w = BufWriter::new(File::create(&tsv_path).expect("create heldout_blocks.tsv"));
    writeln!(
        w,
        "block\tn\tr_L\tsigma\tw0\tc_len\tw_len\tr_D_w\tr_L_C\tb_rho_C\tsigma_C\t\
         sum_r_Lc\tsum_b_rho_c\tsum_sigma_c\tsum_chain_alph\t\
         S_hop\tS_sub\tH1_run_hop\tH1_run_sub\tH2_row_hop\tH2_row_sub\t\
         H3_unlab_run_hop\tH3_unlab_run_sub\tH3_unlab_row_hop\tH3_unlab_row_sub\t\
         direct_W_hop\tdirect_W_sub\tL_to_C_hop\tL_to_C_sub\t\
         C_to_W_lab_hop\tC_to_W_lab_sub\tC_to_W_unlab_hop\tC_to_W_unlab_sub\tn_trigrams_in_C"
    )
    .unwrap();
    for r in rows {
        writeln!(
            w,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.block_idx,
            r.n,
            r.r_l,
            r.sigma,
            r.w0,
            r.c_len,
            r.w_len,
            r.r_d_w,
            r.r_l_c,
            r.b_rho_c,
            r.sigma_c,
            r.sum_r_lc,
            r.sum_b_rho_c,
            r.sum_sigma_c,
            r.sum_chain_alph,
            r.s_hop,
            r.s_sub,
            r.h1_run_hop,
            r.h1_run_sub,
            r.h2_row_hop,
            r.h2_row_sub,
            r.h3_unlab_run_hop,
            r.h3_unlab_run_sub,
            r.h3_unlab_row_hop,
            r.h3_unlab_row_sub,
            r.direct_w_hop,
            r.direct_w_sub,
            r.l_to_c_hop,
            r.l_to_c_sub,
            r.c_to_w_lab_hop,
            r.c_to_w_lab_sub,
            r.c_to_w_unlab_hop,
            r.c_to_w_unlab_sub,
            r.n_trigrams_in_c
        )
        .unwrap();
    }
    w.flush().unwrap();

    // Write level-by-level halving profile TSV
    let lvl_path = out_dir.join("halving_levels.tsv");
    let mut wl = BufWriter::new(File::create(&lvl_path).expect("create halving_levels.tsv"));
    writeln!(
        wl,
        "depth\tH1_sub_bands\tH1_sub_steps\tH3_sub_bands\tH3_sub_steps"
    )
    .unwrap();
    let max_d = level_steps_h1_sub.len().max(level_steps_h3_sub.len());
    for d in 0..max_d {
        writeln!(
            wl,
            "{}\t{}\t{}\t{}\t{}",
            d,
            level_bands_h1_sub.get(d).copied().unwrap_or(0),
            level_steps_h1_sub.get(d).copied().unwrap_or(0),
            level_bands_h3_sub.get(d).copied().unwrap_or(0),
            level_steps_h3_sub.get(d).copied().unwrap_or(0),
        )
        .unwrap();
    }
    wl.flush().unwrap();

    // Write multi-context amortisation summary TSV
    let multi_path = out_dir.join("multi_context_summary.tsv");
    let mut wm =
        BufWriter::new(File::create(&multi_path).expect("create multi_context_summary.tsv"));
    writeln!(
        wm,
        "K\tblocks\tdirect_hop\tfact_lab_hop\tfact_unlab_hop\tratio_unlab_hop\t\
         direct_sub\tfact_lab_sub\tfact_unlab_sub\tratio_unlab_sub"
    )
    .unwrap();
    let ks = [1usize, 2, 4, 8, 16];
    for (ki, &k_val) in ks.iter().enumerate() {
        let mut blks = 0usize;
        let mut dh = 0u64;
        let mut flh = 0u64;
        let mut fuh = 0u64;
        let mut ds = 0u64;
        let mut fls = 0u64;
        let mut fus = 0u64;
        for r in rows {
            if r.n_trigrams_in_c >= k_val {
                blks += 1;
                dh += r.multi_direct_hop[ki];
                flh += r.multi_fact_lab_hop[ki];
                fuh += r.multi_fact_unlab_hop[ki];
                ds += r.multi_direct_sub[ki];
                fls += r.multi_fact_lab_sub[ki];
                fus += r.multi_fact_unlab_sub[ki];
            }
        }
        writeln!(
            wm,
            "{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{:.4}",
            k_val,
            blks,
            dh,
            flh,
            fuh,
            fuh as f64 / dh.max(1) as f64,
            ds,
            fls,
            fus,
            fus as f64 / ds.max(1) as f64,
        )
        .unwrap();
    }
    wm.flush().unwrap();

    print_summary(rows, tot_n, tot_r_l, tot_k, tot_rd);
}

fn print_summary(rows: &[BlockMetrics], tot_n: u64, tot_r_l: u64, tot_k: u64, tot_rd: u64) {
    let count = rows.len();
    let sum = |f: fn(&BlockMetrics) -> u64| -> u64 { rows.iter().map(f).sum() };
    let tot_sigma: u64 = sum(|r| r.sigma as u64);
    let tot_c_len: u64 = sum(|r| r.c_len as u64);
    let tot_r_lc: u64 = sum(|r| r.sum_r_lc);
    let tot_b_rhoc: u64 = sum(|r| r.sum_b_rho_c);
    let tot_sigma_c: u64 = sum(|r| r.sum_sigma_c);
    let tot_r_c_tgt: u64 = sum(|r| r.r_l_c as u64);
    let tot_b_c_tgt: u64 = sum(|r| r.b_rho_c as u64);
    let tot_sc_tgt: u64 = sum(|r| r.sigma_c as u64);

    println!("=== SUMMARY ({count} blocks) ===");
    println!("sum_n            = {tot_n}");
    println!(
        "sum_r_L          = {tot_r_l} ({:.4} n)",
        tot_r_l as f64 / tot_n as f64
    );
    println!("mean_sigma       = {:.2}", tot_sigma as f64 / count as f64);
    println!(
        "sum_k (top3)     = {tot_k} ({:.4} n)",
        tot_k as f64 / tot_n as f64
    );
    println!("sum_r_D (top3)   = {tot_rd}");
    println!("--- Q3: All-sigma depth-1 routing layer ---");
    println!(
        "sum_c r(L_c)     = {tot_r_lc} ({:.3}x r(L), {:.4} n)",
        tot_r_lc as f64 / tot_r_l as f64,
        tot_r_lc as f64 / tot_n as f64
    );
    println!(
        "sum_c b(rho_c)   = {tot_b_rhoc} ({:.3}x r(L), {:.4} n, {:.4}x sum_r_Lc)",
        tot_b_rhoc as f64 / tot_r_l as f64,
        tot_b_rhoc as f64 / tot_n as f64,
        tot_b_rhoc as f64 / tot_r_lc as f64
    );
    println!("sum_c sigma_c    = {tot_sigma_c}");
    println!("--- Q3: Target depth-1 C = I(w[0]) ---");
    println!(
        "sum |C|          = {tot_c_len} ({:.4} n)",
        tot_c_len as f64 / tot_n as f64
    );
    println!(
        "sum r(L_C)       = {tot_r_c_tgt} ({:.4} r(L))",
        tot_r_c_tgt as f64 / tot_r_l as f64
    );
    println!(
        "sum b(rho_C)     = {tot_b_c_tgt} ({:.4} r(L_C))",
        tot_b_c_tgt as f64 / tot_r_c_tgt as f64
    );
    println!("sum sigma_C      = {tot_sc_tgt}");

    println!("--- Q4: All-sigma acquisition (steps vs n = {tot_n}) ---");
    for (name, val) in [
        ("S_hop (sigma separate)", sum(|r| r.s_hop)),
        ("S_sub (sigma separate)", sum(|r| r.s_sub)),
        ("H1_run_hop", sum(|r| r.h1_run_hop)),
        ("H1_run_sub", sum(|r| r.h1_run_sub)),
        ("H2_row_hop", sum(|r| r.h2_row_hop)),
        ("H2_row_sub", sum(|r| r.h2_row_sub)),
        ("H3_unlab_run_hop", sum(|r| r.h3_unlab_run_hop)),
        ("H3_unlab_run_sub", sum(|r| r.h3_unlab_run_sub)),
        ("H3_unlab_row_hop", sum(|r| r.h3_unlab_row_hop)),
        ("H3_unlab_row_sub", sum(|r| r.h3_unlab_row_sub)),
    ] {
        println!(
            "{name:<24} = {val:>12} ({:.4} n, {:.2}x r(L))",
            val as f64 / tot_n as f64,
            val as f64 / tot_r_l as f64
        );
    }

    println!("--- Q5: Single-context L -> W vs L -> C -> W ---");
    let dw_h = sum(|r| r.direct_w_hop);
    let dw_s = sum(|r| r.direct_w_sub);
    let l2c_h = sum(|r| r.l_to_c_hop);
    let l2c_s = sum(|r| r.l_to_c_sub);
    let c2wl_h = sum(|r| r.c_to_w_lab_hop);
    let c2wl_s = sum(|r| r.c_to_w_lab_sub);
    let c2wu_h = sum(|r| r.c_to_w_unlab_hop);
    let c2wu_s = sum(|r| r.c_to_w_unlab_sub);
    println!(
        "direct_W_hop             = {dw_h:>12} ({:.4} n)",
        dw_h as f64 / tot_n as f64
    );
    println!(
        "fact_lab_hop (L->C + C->W)   = {:>12} ({:.4}x direct; L->C={l2c_h}, C->W={c2wl_h})",
        l2c_h + c2wl_h,
        (l2c_h + c2wl_h) as f64 / dw_h as f64
    );
    println!(
        "fact_unlab_hop (L->C + C->W) = {:>12} ({:.4}x direct; L->C={l2c_h}, C->W={c2wu_h})",
        l2c_h + c2wu_h,
        (l2c_h + c2wu_h) as f64 / dw_h as f64
    );
    println!(
        "row_walk_hop (L->C + |C|)    = {:>12} ({:.4}x direct)",
        l2c_h + tot_c_len,
        (l2c_h + tot_c_len) as f64 / dw_h as f64
    );
    println!(
        "direct_W_sub             = {dw_s:>12} ({:.4} n)",
        dw_s as f64 / tot_n as f64
    );
    println!(
        "fact_lab_sub (L->C + C->W)   = {:>12} ({:.4}x direct; L->C={l2c_s}, C->W={c2wl_s})",
        l2c_s + c2wl_s,
        (l2c_s + c2wl_s) as f64 / dw_s as f64
    );
    println!(
        "fact_unlab_sub (L->C + C->W) = {:>12} ({:.4}x direct; L->C={l2c_s}, C->W={c2wu_s})",
        l2c_s + c2wu_s,
        (l2c_s + c2wu_s) as f64 / dw_s as f64
    );
    println!(
        "row_walk_sub (L->C + |C|)    = {:>12} ({:.4}x direct)",
        l2c_s + tot_c_len,
        (l2c_s + tot_c_len) as f64 / dw_s as f64
    );
}

fn merge_shards(out_dir: &Path, shard_dirs: &[String]) {
    std::fs::create_dir_all(out_dir).expect("create out_dir");
    let mut rows: Vec<BlockMetrics> = Vec::new();
    let mut level_steps_h1_sub: Vec<u64> = Vec::new();
    let mut level_bands_h1_sub: Vec<u64> = Vec::new();
    let mut level_steps_h3_sub: Vec<u64> = Vec::new();
    let mut level_bands_h3_sub: Vec<u64> = Vec::new();
    let mut multi_blks = [0usize; 5];
    let mut multi_dh = [0u64; 5];
    let mut multi_flh = [0u64; 5];
    let mut multi_fuh = [0u64; 5];
    let mut multi_ds = [0u64; 5];
    let mut multi_fls = [0u64; 5];
    let mut multi_fus = [0u64; 5];

    for sd in shard_dirs {
        let p = Path::new(sd);
        // Parse heldout_blocks.tsv
        let text =
            std::fs::read_to_string(p.join("heldout_blocks.tsv")).expect("read shard blocks");
        for line in text.lines().skip(1) {
            if line.trim().is_empty() {
                continue;
            }
            let c: Vec<&str> = line.split('\t').collect();
            assert_eq!(c.len(), 34);
            rows.push(BlockMetrics {
                block_idx: c[0].parse().unwrap(),
                n: c[1].parse().unwrap(),
                r_l: c[2].parse().unwrap(),
                sigma: c[3].parse().unwrap(),
                w0: c[4].parse().unwrap(),
                c_len: c[5].parse().unwrap(),
                w_len: c[6].parse().unwrap(),
                r_d_w: c[7].parse().unwrap(),
                r_l_c: c[8].parse().unwrap(),
                b_rho_c: c[9].parse().unwrap(),
                sigma_c: c[10].parse().unwrap(),
                sum_r_lc: c[11].parse().unwrap(),
                sum_b_rho_c: c[12].parse().unwrap(),
                sum_sigma_c: c[13].parse().unwrap(),
                sum_chain_alph: c[14].parse().unwrap(),
                s_hop: c[15].parse().unwrap(),
                s_sub: c[16].parse().unwrap(),
                h1_run_hop: c[17].parse().unwrap(),
                h1_run_sub: c[18].parse().unwrap(),
                h2_row_hop: c[19].parse().unwrap(),
                h2_row_sub: c[20].parse().unwrap(),
                h3_unlab_run_hop: c[21].parse().unwrap(),
                h3_unlab_run_sub: c[22].parse().unwrap(),
                h3_unlab_row_hop: c[23].parse().unwrap(),
                h3_unlab_row_sub: c[24].parse().unwrap(),
                direct_w_hop: c[25].parse().unwrap(),
                direct_w_sub: c[26].parse().unwrap(),
                l_to_c_hop: c[27].parse().unwrap(),
                l_to_c_sub: c[28].parse().unwrap(),
                c_to_w_lab_hop: c[29].parse().unwrap(),
                c_to_w_lab_sub: c[30].parse().unwrap(),
                c_to_w_unlab_hop: c[31].parse().unwrap(),
                c_to_w_unlab_sub: c[32].parse().unwrap(),
                n_trigrams_in_c: c[33].parse().unwrap(),
                ..Default::default()
            });
        }
        // Parse halving_levels.tsv
        let ltext =
            std::fs::read_to_string(p.join("halving_levels.tsv")).expect("read shard levels");
        for line in ltext.lines().skip(1) {
            if line.trim().is_empty() {
                continue;
            }
            let c: Vec<&str> = line.split('\t').collect();
            let d: usize = c[0].parse().unwrap();
            if level_steps_h1_sub.len() <= d {
                level_steps_h1_sub.resize(d + 1, 0);
                level_bands_h1_sub.resize(d + 1, 0);
                level_steps_h3_sub.resize(d + 1, 0);
                level_bands_h3_sub.resize(d + 1, 0);
            }
            level_bands_h1_sub[d] += c[1].parse::<u64>().unwrap();
            level_steps_h1_sub[d] += c[2].parse::<u64>().unwrap();
            level_bands_h3_sub[d] += c[3].parse::<u64>().unwrap();
            level_steps_h3_sub[d] += c[4].parse::<u64>().unwrap();
        }
        // Parse multi_context_summary.tsv
        let mtext =
            std::fs::read_to_string(p.join("multi_context_summary.tsv")).expect("read shard multi");
        for (ki, line) in mtext.lines().skip(1).enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let c: Vec<&str> = line.split('\t').collect();
            multi_blks[ki] += c[1].parse::<usize>().unwrap();
            multi_dh[ki] += c[2].parse::<u64>().unwrap();
            multi_flh[ki] += c[3].parse::<u64>().unwrap();
            multi_fuh[ki] += c[4].parse::<u64>().unwrap();
            multi_ds[ki] += c[6].parse::<u64>().unwrap();
            multi_fls[ki] += c[7].parse::<u64>().unwrap();
            multi_fus[ki] += c[8].parse::<u64>().unwrap();
        }
    }

    rows.sort_unstable_by_key(|r| r.block_idx);
    assert_eq!(rows.len(), EXPECTED_HELDOUT_BLOCKS);
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(
            r.block_idx,
            TRAIN_SPLIT_BLOCKS + i,
            "missing/duplicate block"
        );
    }

    write_outputs(
        out_dir,
        &rows,
        &level_steps_h1_sub,
        &level_bands_h1_sub,
        &level_steps_h3_sub,
        &level_bands_h3_sub,
        true,
    );

    // Overwrite multi_context_summary.tsv with exact merged shard sums
    let multi_path = out_dir.join("multi_context_summary.tsv");
    let mut wm =
        BufWriter::new(File::create(&multi_path).expect("create multi_context_summary.tsv"));
    writeln!(
        wm,
        "K\tblocks\tdirect_hop\tfact_lab_hop\tfact_unlab_hop\tratio_unlab_hop\t\
         direct_sub\tfact_lab_sub\tfact_unlab_sub\tratio_unlab_sub"
    )
    .unwrap();
    let ks = [1usize, 2, 4, 8, 16];
    for (ki, &k_val) in ks.iter().enumerate() {
        writeln!(
            wm,
            "{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{:.4}",
            k_val,
            multi_blks[ki],
            multi_dh[ki],
            multi_flh[ki],
            multi_fuh[ki],
            multi_fuh[ki] as f64 / multi_dh[ki].max(1) as f64,
            multi_ds[ki],
            multi_fls[ki],
            multi_fus[ki],
            multi_fus[ki] as f64 / multi_ds[ki].max(1) as f64,
        )
        .unwrap();
    }
    wm.flush().unwrap();
}
