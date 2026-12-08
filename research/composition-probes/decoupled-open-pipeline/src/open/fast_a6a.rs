#![forbid(unsafe_code)]

//! Fast Stage 3 `A6a` Pass-1 constructors (`#![forbid(unsafe_code)]`):
//! 1. `pass1_slot8_records`: `Slot8` + lazy `thin[a]` + batch-hoisted `NO_MARK`/`NO_EPOCH`
//!    from `runs::records`, generalized to arbitrary `LIMIT <= STRIDE - C` (`C = 960, STRIDE = 1024`
//!    covers `LIMIT <= 64` with zero overflow chunks on Wikidata and zero `thin[a]` RMWs).
//! 2. `pass1_fused_u128_mtf`: direct `Symbols -> Slot8` eliminating `runs: Vec<u16>`, `127`-splitting,
//!    and `maximal()`, using a register-resident `u128` top-16 MTF cache and direct `w == 1`
//!    2-byte stores for singleton non-RLE2 symbols.

use super::outq::{self, Slot8Queues};
use super::{split, First, INLINE};
use mibz2::block::Symbols;

pub(super) const SLOT_C: usize = 960;
pub(super) const SLOT_STRIDE: usize = 1024;

#[cold]
#[inline(never)]
fn grow_edges(edges: &mut Vec<u32>, at: usize) {
    let need = (at + 3).max(2 * edges.len()).max(1024);
    edges.reserve_exact(need - edges.len());
    edges.resize(need, 0);
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn emit_thick<const C: usize, const STRIDE: usize>(
    q: &mut Slot8Queues<'_, C, STRIDE>,
    edges: &mut Vec<u32>,
    ns: &mut usize,
    thick: &mut [u32; 256],
    thick_rows: &mut [u32; 256],
    m: &mut u32,
    mark: &mut u32,
    mark_byte: &mut u8,
    c: u8,
    pos: u32,
    w: u32,
    p: u32,
    limit: u32,
) {
    if p.wrapping_sub(pos) < w {
        split(c, pos, w, p, limit, |bc, x, sw, keep| {
            let a = usize::from(bc);
            if keep {
                if p.wrapping_sub(x) < sw {
                    *mark = *m + (p - x);
                    *mark_byte = bc;
                }
                q.push_wide::<false>(a, *m, sw);
                *m += sw;
            } else {
                let at = 3 * *ns;
                if edges.len() < at + 3 {
                    grow_edges(edges, at);
                }
                let thin_a = q.thin_of(a);
                edges[at..at + 3].copy_from_slice(&[
                    x,
                    thin_a + thick_rows[a],
                    (sw << 8) | u32::from(bc),
                ]);
                *ns += 1;
                thick[a] += 1;
                thick_rows[a] += sw;
            }
        });
    } else {
        let a = usize::from(c);
        let at = 3 * *ns;
        if edges.len() < at + 3 {
            grow_edges(edges, at);
        }
        let thin_a = q.thin_of(a);
        edges[at..at + 3].copy_from_slice(&[pos, thin_a + thick_rows[a], (w << 8) | u32::from(c)]);
        *ns += 1;
        thick[a] += 1;
        thick_rows[a] += w;
    }
}

/// Fast `Slot8` + lazy `thin[a]` Pass 1 from `runs::records`, generalized to `LIMIT <= 64`.
/// `injective`: true when no two adjacent runs share a byte unless split at `CAP = 127`
/// (holds on 100% of real bzip2 blocks; falls back cleanly to exact `maximal` otherwise).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn pass1_slot8_records(
    records: &[u16],
    n: u32,
    p: u32,
    limit: u32,
    injective: bool,
    out: &mut Vec<u8>,
    spill: &mut outq::Spill,
    edges: &mut Vec<u32>,
) -> (First, usize, outq::Heads) {
    assert!(limit <= (SLOT_STRIDE - SLOT_C) as u32);
    if out.len() < n as usize + INLINE {
        out.resize(n as usize + INLINE, 0);
    }
    let mut q = Slot8Queues::<SLOT_C, SLOT_STRIDE>::new(&mut out[..], spill, u32::MAX);
    let mut thick_rows = [0u32; 256];
    let mut thick = [0u32; 256];
    let mut ns = 0usize;
    let mut m = 0u32;
    let mut mark = 0u32;
    let mut mark_byte = 0u8;
    let mut runs = 0usize;

    if injective {
        const BATCH: usize = 256;
        let len = records.len();
        let mut i = 0usize;
        let mut pos = 0u32;
        while i < len {
            // Check whether the next `BATCH` records cannot reach `p` or an epoch boundary.
            let end_i = (i + BATCH).min(len);
            let count = (end_i - i) as u32;
            let no_mark = pos > p || (p - pos) >= count * 127;
            let no_epoch = (m & 0xFFFF) + count * limit < 65_536;
            if no_mark && no_epoch {
                // Ultra-tight inner loop: zero mark check, zero epoch check, zero `thin[a]` RMW!
                while i < end_i {
                    let rec = records[i];
                    let w = u32::from(rec & 255);
                    let c = (rec >> 8) as u8;
                    i += 1;
                    if w <= limit {
                        runs += 1;
                        q.push_wide::<true>(usize::from(c), m, w);
                        m += w;
                        pos += w;
                    } else {
                        let mut tot = w;
                        while i < len && (records[i] >> 8) as u8 == c {
                            tot += u32::from(records[i] & 255);
                            i += 1;
                        }
                        runs += 1;
                        emit_thick(
                            &mut q,
                            edges,
                            &mut ns,
                            &mut thick,
                            &mut thick_rows,
                            &mut m,
                            &mut mark,
                            &mut mark_byte,
                            c,
                            pos,
                            tot,
                            p,
                            limit,
                        );
                        pos += tot;
                    }
                }
            } else {
                while i < end_i {
                    let rec = records[i];
                    let w = u32::from(rec & 255);
                    let c = (rec >> 8) as u8;
                    i += 1;
                    if w <= limit {
                        runs += 1;
                        if p.wrapping_sub(pos) < w {
                            mark = m + (p - pos);
                            mark_byte = c;
                        }
                        q.push_wide::<false>(usize::from(c), m, w);
                        m += w;
                        pos += w;
                    } else {
                        let mut tot = w;
                        while i < len && (records[i] >> 8) as u8 == c {
                            tot += u32::from(records[i] & 255);
                            i += 1;
                        }
                        runs += 1;
                        emit_thick(
                            &mut q,
                            edges,
                            &mut ns,
                            &mut thick,
                            &mut thick_rows,
                            &mut m,
                            &mut mark,
                            &mut mark_byte,
                            c,
                            pos,
                            tot,
                            p,
                            limit,
                        );
                        pos += tot;
                    }
                }
            }
        }
    } else {
        // General non-injective fallback (exact `maximal`).
        let mut pos = 0u32;
        let mut i = 0usize;
        while i < records.len() {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut w = u32::from(rec & 255);
            i += 1;
            while i < records.len() && (records[i] >> 8) as u8 == c {
                w += u32::from(records[i] & 255);
                i += 1;
            }
            runs += 1;
            if w <= limit {
                if p.wrapping_sub(pos) < w {
                    mark = m + (p - pos);
                    mark_byte = c;
                }
                q.push_wide::<false>(usize::from(c), m, w);
                m += w;
            } else {
                emit_thick(
                    &mut q,
                    edges,
                    &mut ns,
                    &mut thick,
                    &mut thick_rows,
                    &mut m,
                    &mut mark,
                    &mut mark_byte,
                    c,
                    pos,
                    w,
                    p,
                    limit,
                );
            }
            pos += w;
        }
    }

    let thin = q.all_thin();
    let heads = q.heads();
    (
        First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            mark_byte,
            runs,
        },
        ns,
        heads,
    )
}

/// Check whether `seq_to_unseq[0..n_in_use]` is injective (all active alphabet bytes distinct).
pub fn is_injective(b: &Symbols) -> bool {
    let n_alpha = (b.eob as usize).saturating_sub(1).min(256);
    let mut seen = [false; 256];
    for &c in &b.seq_to_unseq[..n_alpha] {
        let u = usize::from(c);
        if seen[u] {
            return false;
        }
        seen[u] = true;
    }
    true
}

/// Direct fused `#![forbid(unsafe_code)]` `Symbols -> Slot8Queues` using a `u128` register-resident
/// top-16 MTF cache: eliminates `runs: Vec<u16>`, `127`-splitting, `maximal()`, and uses direct
/// 2-byte `push_one` stores for singleton runs!
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn pass1_fused_u128_mtf(
    b: &Symbols,
    n_expected: u32,
    limit: u32,
    out: &mut Vec<u8>,
    spill: &mut outq::Spill,
    edges: &mut Vec<u32>,
) -> Option<(First, usize, outq::Heads, u32)> {
    assert!(limit <= (SLOT_STRIDE - SLOT_C) as u32);
    if !is_injective(b) {
        return None;
    }
    if out.len() < n_expected as usize + INLINE {
        out.resize(n_expected as usize + INLINE, 0);
    }
    let p = b.orig_ptr;
    let mut q = Slot8Queues::<SLOT_C, SLOT_STRIDE>::new(&mut out[..], spill, u32::MAX);
    let mut thick_rows = [0u32; 256];
    let mut thick = [0u32; 256];
    let mut ns = 0usize;
    let mut m = 0u32;
    let mut mark = 0u32;
    let mut mark_byte = 0u8;
    let mut runs = 0usize;

    // Initialize MTF state: `top16` holds `mtf[0..16]` in little-endian lanes of a `u128`,
    // `tail` holds `mtf[16..256]`.
    let mut top16 = u128::from_le_bytes(b.seq_to_unseq[..16].try_into().unwrap());
    let mut tail = [0u8; 240];
    tail.copy_from_slice(&b.seq_to_unseq[16..256]);

    let syms = &b.syms;
    let slen = syms.len();
    let mut i = 0usize;
    let mut pos = 0u32;

    // Helper: emit a maximal run `(c, w)` at `pos`.
    macro_rules! emit_run {
        ($c:expr, $w:expr) => {{
            let c: u8 = $c;
            let w: u32 = $w;
            runs += 1;
            if w <= limit {
                if p.wrapping_sub(pos) < w {
                    mark = m + (p - pos);
                    mark_byte = c;
                }
                if w == 1 {
                    q.push_one::<false>(usize::from(c), m);
                } else {
                    q.push_wide::<false>(usize::from(c), m, w);
                }
                m += w;
            } else {
                emit_thick(
                    &mut q,
                    edges,
                    &mut ns,
                    &mut thick,
                    &mut thick_rows,
                    &mut m,
                    &mut mark,
                    &mut mark_byte,
                    c,
                    pos,
                    w,
                    p,
                    limit,
                );
            }
            pos += w;
        }};
    }

    let eob = b.eob;
    while i < slen {
        let s = syms[i];
        if s <= 1 {
            // RUNA (0) / RUNB (1) run of `mtf[0]` (`top16 as u8`).
            let mut weight = 1u32;
            let mut run_len = 0u32;
            while i < slen && syms[i] <= 1 {
                run_len = run_len.checked_add((u32::from(syms[i]) + 1).checked_mul(weight)?)?;
                weight <<= 1;
                i += 1;
            }
            let c = top16 as u8;
            emit_run!(c, run_len);
        } else if s >= eob {
            break;
        } else {
            // Literal at MTF position `idx = (s - 1).min(255)`!
            let idx = (s - 1).min(255) as usize;
            let c = if idx < 16 {
                let shift = idx * 8;
                let byte = (top16 >> shift) as u8;
                let lo_mask = (1u128 << shift) - 1;
                let hi_mask = !((lo_mask << 8) | 0xFF);
                top16 = (top16 & hi_mask) | ((top16 & lo_mask) << 8) | u128::from(byte);
                byte
            } else {
                let t = idx - 16;
                let byte = tail[t];
                let evicted = (top16 >> 120) as u8;
                tail.copy_within(0..t, 1);
                tail[0] = evicted;
                top16 = (top16 << 8) | u128::from(byte);
                byte
            };
            i += 1;
            // Notice: if the NEXT symbol is RUNA/RUNB, it extends THIS exact byte `c`!
            // Fold it directly so the emitted run is immediately maximal!
            if i < slen && syms[i] <= 1 {
                let mut weight = 1u32;
                let mut run_len = 1u32;
                while i < slen && syms[i] <= 1 {
                    run_len = run_len.checked_add((u32::from(syms[i]) + 1).checked_mul(weight)?)?;
                    weight <<= 1;
                    i += 1;
                }
                emit_run!(c, run_len);
            } else {
                // Guaranteed maximal singleton (`w == 1`)!
                runs += 1;
                if pos == p {
                    mark = m;
                    mark_byte = c;
                }
                q.push_one::<false>(usize::from(c), m);
                m += 1;
                pos += 1;
            }
        }
    }

    let thin = q.all_thin();
    let heads = q.heads();
    Some((
        First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            mark_byte,
            runs,
        },
        ns,
        heads,
        pos,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::block::Symbols;

    #[test]
    fn non_injective_seq_to_unseq_detected_and_fused_returns_none() {
        let mut seq_to_unseq = [0u8; 256];
        seq_to_unseq[0] = b'a';
        seq_to_unseq[1] = b'a'; // duplicate entry -> non-injective
        let b = Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq,
            syms: vec![2, 3], // 2 = literal idx 1, 3 = eob
            eob: 3,
            max_len: 10,
        };
        assert!(!is_injective(&b));
        let mut out = Vec::new();
        let mut spill = outq::Spill::default();
        let mut edges = Vec::new();
        assert!(pass1_fused_u128_mtf(&b, 1, 16, &mut out, &mut spill, &mut edges).is_none());
    }
}
