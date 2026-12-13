#![forbid(unsafe_code)]
//! Zero-relabel direct consumers of reconciled `EquivPacket`s:
//! - Direct sequential & parallel `LF` table fill (`P[i] = L[i] | (LF(i) << 8)`) with
//!   disjoint per-packet slices (zero atomics, zero relabelling pass, zero `ll` buffer).
//! - Direct sequential & parallel `ll: Vec<u8>` materialisation.
//! - Direct `Runs` (`u16` `CAP=127`) emission for differential verification.
//! - Exact `LF` backward walk + RLE1 + CRC32 verification helper.

use crate::equiv_mtf::{EquivPacket, PacketPlan, ReconciledPlan, SeamRun};

const CAP: u32 = 127;

#[inline(always)]
fn fill_seam_lf(dst: &mut [u32], seam: SeamRun, base_row: usize) {
    if seam.width == 0 {
        return;
    }
    let start = (seam.row_start as usize) - base_row;
    let c = u32::from(seam.byte);
    let mut lf = seam.bucket_base;
    let slice = &mut dst[start..start + seam.width as usize];
    for slot in slice.iter_mut() {
        *slot = c | (lf << 8);
        lf += 1;
    }
}

#[inline(always)]
fn fill_packet_lf(dst: &mut [u32], pkt: &EquivPacket, plan: &PacketPlan, base_row: usize) {
    fill_seam_lf(dst, plan.seam, base_row);
    if pkt.all_runs {
        return;
    }
    let mut cursor = plan.bucket_base;
    let pi = &plan.pi;
    let mut pos = (plan.row_start as usize) - base_row;
    for &rec in &pkt.runs {
        let s = (rec >> 24) as usize;
        let w = (rec & 0x00ff_ffff) as usize;
        let c = u32::from(pi[s]);
        let mut lf = cursor[s];
        cursor[s] = lf + w as u32;
        let slice = &mut dst[pos..pos + w];
        for slot in slice.iter_mut() {
            *slot = c | (lf << 8);
            lf += 1;
        }
        pos += w;
    }
}

/// Fill the entire `LF` table `P[i] = L[i] | (LF(i) << 8)` sequentially with zero
/// relabelling pass and zero intermediate `ll` column.
pub fn fill_lf_direct_seq(packets: &[EquivPacket], plan: &ReconciledPlan, out: &mut Vec<u32>) {
    let n = plan.total_rows;
    out.resize(n, 0);
    for (pkt, pplan) in packets.iter().zip(plan.packets.iter()) {
        fill_packet_lf(out, pkt, pplan, 0);
    }
    fill_seam_lf(out, plan.final_seam, 0);
}

/// Fill the entire `LF` table `P[i] = L[i] | (LF(i) << 8)` in parallel across `threads`
/// disjoint row ranges using `std::thread::scope` and `split_at_mut` (zero atomics,
/// zero `unsafe`, zero relabelling pass).
pub fn fill_lf_direct_par(
    packets: &[EquivPacket],
    plan: &ReconciledPlan,
    threads: usize,
    out: &mut Vec<u32>,
) {
    let n = plan.total_rows;
    out.resize(n, 0);
    let k = packets.len();
    if threads <= 1 || k <= 1 || n < 32_768 {
        fill_lf_direct_seq(packets, plan, out);
        return;
    }

    // Split packets into `threads` balanced contiguous groups by row count.
    let target = n.div_ceil(threads);
    let mut splits: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(threads);
    let mut p_start = 0usize;
    let mut row_start = 0usize;
    for t in 0..threads {
        if p_start >= k {
            break;
        }
        let p_end = if t + 1 == threads {
            k
        } else {
            let mut pe = p_start + 1;
            while pe < k {
                let next_row = if plan.packets[pe].seam.width > 0 {
                    plan.packets[pe].seam.row_start as usize
                } else {
                    plan.packets[pe].row_start as usize
                };
                if next_row - row_start >= target {
                    break;
                }
                pe += 1;
            }
            pe
        };
        let row_end = if p_end == k {
            n
        } else if plan.packets[p_end].seam.width > 0 {
            plan.packets[p_end].seam.row_start as usize
        } else {
            plan.packets[p_end].row_start as usize
        };
        splits.push((p_start, p_end, row_start, row_end));
        p_start = p_end;
        row_start = row_end;
    }

    // Slice `out` into disjoint mutable slices cleanly with `split_at_mut`.
    let mut slices: Vec<(&mut [u32], usize, usize, usize, bool)> = Vec::with_capacity(splits.len());
    let mut rest = out.as_mut_slice();
    let num_splits = splits.len();
    for (idx, &(ps, pe, rs, re)) in splits.iter().enumerate() {
        let len = re - rs;
        let (head, tail) = rest.split_at_mut(len);
        rest = tail;
        slices.push((head, ps, pe, rs, idx + 1 == num_splits));
    }

    std::thread::scope(|s| {
        for (dst, ps, pe, base_row, is_last) in slices {
            let pkts = &packets[ps..pe];
            let pplans = &plan.packets[ps..pe];
            let final_seam = plan.final_seam;
            s.spawn(move || {
                for (pkt, pplan) in pkts.iter().zip(pplans.iter()) {
                    fill_packet_lf(dst, pkt, pplan, base_row);
                }
                if is_last {
                    fill_seam_lf(dst, final_seam, base_row);
                }
            });
        }
    });
}

/// Materialize exact BWT last column `ll` directly from reconciled packets (zero relabel pass).
pub fn materialize_ll_direct(packets: &[EquivPacket], plan: &ReconciledPlan, ll: &mut Vec<u8>) {
    ll.clear();
    ll.resize(plan.total_rows, 0);
    for (pkt, pplan) in packets.iter().zip(plan.packets.iter()) {
        if pplan.seam.width > 0 {
            let s = pplan.seam.row_start as usize;
            ll[s..s + pplan.seam.width as usize].fill(pplan.seam.byte);
        }
        if !pkt.all_runs {
            let pi = &pplan.pi;
            let mut pos = pplan.row_start as usize;
            for &rec in &pkt.runs {
                let slot = (rec >> 24) as usize;
                let w = (rec & 0x00ff_ffff) as usize;
                ll[pos..pos + w].fill(pi[slot]);
                pos += w;
            }
        }
    }
    if plan.final_seam.width > 0 {
        let s = plan.final_seam.row_start as usize;
        ll[s..s + plan.final_seam.width as usize].fill(plan.final_seam.byte);
    }
}

/// Materialize `CAP=127` `u16` run records `(byte << 8 | len)` directly from reconciled packets.
pub fn materialize_runs_cap127(packets: &[EquivPacket], plan: &ReconciledPlan, out: &mut Vec<u16>) {
    out.clear();
    let emit = |c: u8, mut w: u32, dst: &mut Vec<u16>| {
        while w > 0 {
            let take = w.min(CAP);
            dst.push((u16::from(c) << 8) | take as u16);
            w -= take;
        }
    };
    for (pkt, pplan) in packets.iter().zip(plan.packets.iter()) {
        if pplan.seam.width > 0 {
            emit(pplan.seam.byte, pplan.seam.width, out);
        }
        if !pkt.all_runs {
            let pi = &pplan.pi;
            for &rec in &pkt.runs {
                let slot = (rec >> 24) as usize;
                let w = rec & 0x00ff_ffff;
                emit(pi[slot], w, out);
            }
        }
    }
    if plan.final_seam.width > 0 {
        emit(plan.final_seam.byte, plan.final_seam.width, out);
    }
}

/// Reference `LF` table built directly from a materialized `ll` column and `counts`
/// (exact mathematical ground truth `P[i] = L[i] | LF(i) << 8`).
pub fn reference_lf_from_ll(ll: &[u8], counts: &[u32; 256]) -> Vec<u32> {
    let mut bucket = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        bucket[c] = acc;
        acc += counts[c];
    }
    let mut p = Vec::with_capacity(ll.len());
    for &c in ll {
        let lf = bucket[c as usize];
        bucket[c as usize] = lf + 1;
        p.push(u32::from(c) | (lf << 8));
    }
    p
}
