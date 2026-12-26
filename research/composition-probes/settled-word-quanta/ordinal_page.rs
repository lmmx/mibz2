//! A clamped block view gives one bound for shorts and the first
//! complete LONG head. The next test both extends and emits a CRC action.
#![forbid(unsafe_code)]

use super::{count, exact, extent, Action, Program, HEAD, INLINE, MAX_MARKS};
use crate::open::sq_layout::{PACKED, SLOTS};

pub(in crate::open) const FIXED: bool = SQ_FIXED;
const VIEW: usize = 65_536 + HEAD;

pub(in crate::open) struct Front {
    pub(super) bytes: [u8; HEAD],
    pub(super) n: u16,
}

#[inline(always)]
fn first(p: &Program, code: usize, place: &mut [u8]) -> Option<(usize, usize)> {
    if FIXED {
        let front = p.sq_heads.get(code - SLOTS)?;
        place.copy_from_slice(&front.bytes);
        // Only the continuation needs a separate source address.
        let n = front.n as usize;
        count("head_read", 1);
        Some((0, n))
    } else {
        let (start, end) = extent(p.slots.get(code)?);
        place.copy_from_slice(p.long.get(start..start + HEAD)?);
        Some((start, end - start))
    }
}

#[inline(always)]
fn extend(p: &Program, code: usize, start: usize, len: usize, dst: &mut [u8]) -> Option<()> {
    let at = if FIXED {
        extent(p.slots.get(code)?).0
    } else {
        start
    };
    let end = (len + 63) & !63;
    if let Some(tail) = dst.get_mut(HEAD..end) {
        let src = p.long.get(at + HEAD..at + end)?;
        // Avoid a variable-sized library copy. Exchange the two disjoint
        // halves of the store order within each complete source group.
        for (to, from) in tail.chunks_exact_mut(64).zip(src.chunks_exact(64)) {
            to[32..64].copy_from_slice(&from[32..64]);
            to[..32].copy_from_slice(&from[..32]);
        }
        count("stores_long", end - HEAD);
        count("continuation64", (end - HEAD) / 64);
    } else {
        // At most the last 63 bytes may be missing from the rounded
        // reservation. Exact lengths are still checked.
        let tail = dst.get_mut(HEAD..len)?;
        tail.copy_from_slice(p.long.get(at + HEAD..at + len)?);
        count("terminal_long", 1);
        count("stores_long", len - HEAD);
    }
    Some(())
}

#[inline(never)]
pub(super) fn page(
    p: &Program,
    mut raw: &[u8],
    dst: &mut [u8],
    mut d: usize,
    tile_start: usize,
    marks: &mut [Action; MAX_MARKS],
    used: &mut usize,
) -> Option<usize> {
    if tile_start > d
        || d > dst.len()
        || raw.len() % 2 != 0
        || raw.len() > 512
        || p.slots.len() != p.widths.len()
    {
        return None;
    }
    let packed: &[u8; PACKED] = p.sq_packed.as_slice().try_into().ok()?;
    let last = dst.len().saturating_sub(VIEW);
    while raw.len() >= 16 && dst.len() >= VIEW && dst.len() - d >= 4096 + HEAD {
        let base = d.min(last);
        let view: &mut [u8; VIEW] = dst.get_mut(base..base + VIEW)?.try_into().ok()?;
        let mut off = d - base;
        count("views", 1);
        if off != 0 {
            count("clamp", 1);
        }
        // The maximum initial offset is 61440. 255 preceding shorts
        // each occupy <=16 bytes. Thus every starting position is below
        // 65536, including the first LONG after up to 255 shorts.
        let ex = 'run: loop {
            let Some((line, after)) = raw.split_first_chunk::<16>() else {
                break None;
            };
            macro_rules! one {
                ($i:literal, $exit:lifetime) => {{
                    let code = u16::from_le_bytes([line[2*$i],line[2*$i+1]]);
                    let w = code as usize;
                    if w >= SLOTS {
                        count(concat!("exit",stringify!($i)),1);
                        raw = &raw[2*$i+2..];
                        break $exit Some(code);
                    }
                    let pos = (off as u16) as usize;
                    view[pos..pos+INLINE].copy_from_slice(&packed[4*w..4*w+INLINE]);
                    off += w >> 9;
                    count("short_visits",1);
                    count("group_short",1);
                }};
            }
            one!(0,'run);
            one!(1,'run);
            one!(2,'run);
            one!(3,'run);
            one!(4,'run);
            one!(5,'run);
            one!(6,'run);
            one!(7,'run);
            count("groups", 1);
            raw = after;
        };
        d = base + off;
        let Some(code) = ex else { break };
        let pos = (off as u16) as usize;
        let (at, n) = first(p, code as usize, &mut view[pos..pos + HEAD])?;
        debug_assert!(n > INLINE);
        count("stores_long", HEAD);
        count("long_visits", 1);
        if n > HEAD {
            extend(p, code as usize, at, n, dst.get_mut(d..)?)?;
            *marks.get_mut(*used)? = Action {
                start: (d - tile_start) as u32,
                code,
                len: n as u16,
            };
            *used += 1;
            count("actions", 1);
            count("group_actions", 1);
            count("omitted", n);
        }
        d += n;
    }
    if !raw.is_empty() {
        count("exact_calls", 1);
        d += exact(p, raw, dst.get_mut(d..)?, d - tile_start, marks, used)?;
    }
    Some(d)
}
