//! Engine copied verbatim from depth-one-routing-acquisition/src/main.rs (Band, records_of,
//! load_admitted, band elimination and verification); only visibility was widened.
#![allow(dead_code)]

use crate::open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub src_lo: u32,
    pub src_hi: u32,
    pub dst_lo: u32,
}

impl Band {
    #[inline]
    pub fn len(self) -> u32 {
        self.src_hi - self.src_lo
    }
    #[inline]
    pub fn dst_hi(self) -> u32 {
        self.dst_lo + (self.src_hi - self.src_lo)
    }
}
pub fn records_of(l: &[u8]) -> Vec<u16> {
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
pub fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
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

pub fn merge_unlabelled_bands(bands: &[Band]) -> Vec<Band> {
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
pub fn compact_bands(bands: &[Band], target_ivs: &[(u32, u32)]) -> Vec<Band> {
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
pub fn split_at_target_src(bands: &[Band], target_ivs: &[(u32, u32)]) -> (Vec<Band>, Vec<Band>) {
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
pub fn eliminate_hop_interval(bands: &[Band], t_lo: u32, t_hi: u32) -> (Vec<Band>, u64) {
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

pub fn eliminate_hop(bands: &[Band], target_ivs: &[(u32, u32)]) -> (Vec<Band>, u64) {
    assert_eq!(target_ivs.len(), 1);
    eliminate_hop_interval(bands, target_ivs[0].0, target_ivs[0].1)
}

/// Resolve a single non-target band `x` that may self-overlap (`[x.src_lo, x.src_hi)` intersects
/// `[x.dst_lo, x.dst_hi)`) into 0, 1, or 2 disjoint `Entry -> Exit` bands whose destinations are
/// strictly outside `[x.src_lo, x.src_hi)`.
pub fn contract_self_loop(x: Band) -> ([Band; 2], usize) {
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
pub fn eliminate_sub(bands: &[Band], target_ivs: &[(u32, u32)]) -> (Vec<Band>, u64) {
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
pub fn verify_bands_exact(bands: &[Band], expected_rho: &[u32], ctx: &str) {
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
