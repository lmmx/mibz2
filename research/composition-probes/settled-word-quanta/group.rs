//! A validated short prefix permits one test per word and a smaller loop.
//! Grouped here means sequential early exits, never a lookahead mask.
#![forbid(unsafe_code)]

use super::{count, exact, extent, Action, Program, HEAD, INLINE, LONG, MAX_MARKS};
use crate::open::sq_layout::{PACKED, SLOTS, STRIPES};

const VIEW: usize = if STRIPES { 65551 } else { 271 };
const MINIMUM: usize = if STRIPES { 4111 } else { VIEW };

// Shared LONG handler. The continuation test controls both the extra
// forward moves and the omission. Never cross the actual output end.
#[inline(always)]
fn exception(
    p: &Program,
    code: u16,
    dst: &mut [u8],
    tile_pos: usize,
    marks: &mut [Action; MAX_MARKS],
    used: &mut usize,
) -> Option<usize> {
    let w = code as usize;
    let slot = p.slots.get(w)?;
    let width = *p.widths.get(w)?;
    if width != LONG {
        let n = width as usize;
        dst.get_mut(..n)?.copy_from_slice(slot.get(..n)?);
        count("exceptional_short", 1);
        count("short_visits", 1);
        return Some(n);
    }
    let (first, end) = extent(slot);
    let n = end - first;
    let padded = ((n + 63) & !63).max(HEAD);
    let src = p.long.get(first..first + padded)?;
    if let Some(place) = dst.get_mut(..padded) {
        place[..HEAD].copy_from_slice(&src[..HEAD]);
        if n > HEAD {
            let mut off = HEAD;
            while off < padded {
                place[off..off + 64].copy_from_slice(&src[off..off + 64]);
                off += 64;
            }
            *marks.get_mut(*used)? = Action {
                start: tile_pos as u32,
                code,
                len: n as u16,
            };
            *used += 1;
            count("actions", 1);
            count("omitted", n);
        }
        count("stores_long", padded);
    } else {
        dst.get_mut(..n)?.copy_from_slice(&src[..n]);
        if n > HEAD {
            *marks.get_mut(*used)? = Action {
                start: tile_pos as u32,
                code,
                len: n as u16,
            };
            *used += 1;
            count("actions", 1);
            count("omitted", n);
        }
        count("stores_long", n);
        count("terminal_long", 1);
    }
    count("long_visits", 1);
    Some(n)
}

#[inline(never)]
pub(super) fn page(
    p: &Program,
    mut raw: &[u8],
    dst: &mut [u8],
    tile_pos: usize,
    marks: &mut [Action; MAX_MARKS],
    used: &mut usize,
) -> Option<usize> {
    if raw.len() % 2 != 0 || raw.len() > 512 || p.slots.len() != p.widths.len() {
        return None;
    }
    let prefix = if STRIPES { SLOTS } else { p.sq_first };
    let slots = p.slots.get(..prefix)?;
    let widths = p.widths.get(..prefix)?;
    let packed: &[u8; PACKED] = if STRIPES {
        p.sq_packed.as_slice().try_into().ok()?
    } else {
        &[0; PACKED]
    };
    let mut d = 0usize;
    let last = dst.len().saturating_sub(VIEW);
    while raw.len() >= 16 && dst.len() >= VIEW && dst.len() - d >= MINIMUM {
        let base = d.min(last);
        let view: &mut [u8; VIEW] = dst.get_mut(base..base + VIEW)?.try_into().ok()?;
        let mut off = d - base;
        count("views", 1);
        // At most 255 earlier shorts on a page, all widths <=16.
        // STRIPES starts at <=61440. 61440+255*16=65520.
        // A byte-offset view enters an 8-word group at <=127. This
        // bounds the last starting position by 127+7*16=239.
        let ex = 'run: loop {
            let Some((line, after)) = raw.split_first_chunk::<16>() else {
                break None;
            };
            macro_rules! one {
                ($i:literal, $exit:lifetime) => {{
                    let code = u16::from_le_bytes([line[2*$i],line[2*$i+1]]);
                    let w = code as usize;
                    if w >= prefix {
                        count(concat!("exit",stringify!($i)),1);
                        raw = &raw[2*$i+2..];
                        break $exit Some(code);
                    }
                    if STRIPES {
                        let at = (off as u16) as usize;
                        view[at..at+INLINE].copy_from_slice(&packed[w*8..w*8+INLINE]);
                        off += 1+(w>>9);
                    } else {
                        let at = (off as u8) as usize;
                        view[at..at+INLINE].copy_from_slice(&slots[w]);
                        off += widths[w] as usize;
                    }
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
            if !STRIPES && off > 127 {
                count("rebase", 1);
                break None;
            }
        };
        d = base + off;
        if let Some(code) = ex {
            d += exception(p, code, dst.get_mut(d..)?, tile_pos + d, marks, used)?;
        }
    }
    if !raw.is_empty() {
        count("exact_calls", 1);
        d += exact(p, raw, dst.get_mut(d..)?, tile_pos + d, marks, used)?;
    }
    Some(d)
}
