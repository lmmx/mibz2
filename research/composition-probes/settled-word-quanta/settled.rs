//! Private Program finish. Retain the unmodified stock emitter as a fallback.
//! The only input to preparation is the *edited* dictionary, after capture.
#![forbid(unsafe_code)]

use super::{page_start, Program, INLINE, PAGE_CODES, TILE, U16_PAGE_BYTES};
use crate::{open::LONG, Kernels};

mod fold;

const MAX_WORD: usize = 16384;
const HEAD: usize = SQ_HEAD;
const PAD: usize = if HEAD > 64 { HEAD - 17 } else { 63 };
const MAX_MARKS: usize = (TILE - 1) / (HEAD + 1) + PAGE_CODES;

#[derive(Default, Clone, Copy)]
struct Action {
    start: u32,
    code: u16,
    len: u16,
}

#[inline(always)]
fn count(key: &'static str, n: usize) {
    #[cfg(feature = "sq-count")]
    crate::sq::inc(key, n);
    #[cfg(not(feature = "sq-count"))]
    let _ = (key, n);
}

#[inline(always)]
fn extent(slot: &[u8; INLINE]) -> (usize, usize) {
    let first = u32::from_le_bytes(slot[..4].try_into().unwrap());
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap());
    (first as usize, end as usize)
}

pub(super) fn prepare(p: &mut Program, k: Kernels) -> bool {
    count("prepare", 1);
    if !k.avx2() || !k.clmul() || p.slots.len() != p.widths.len() {
        return false;
    }
    // An early exit cannot affect the stock renderer. Its LONG descriptor
    // uses only bytes 0..8. Never overwrite a short slot, even width zero.
    for (slot, &width) in p.slots.iter_mut().zip(&p.widths) {
        if width != LONG {
            continue;
        }
        let (first, end) = extent(slot);
        let Some(bytes) = p.long.get(first..end) else {
            return false;
        };
        if !(17..=MAX_WORD).contains(&bytes.len()) {
            return false;
        }
        if bytes.len() > HEAD {
            let z = fold::seed(bytes, k);
            slot[8..].copy_from_slice(&z.to_le_bytes());
        }
    }
    // No holes or padding per word. A rounded read of any word can reach
    // only other initialized payload or this one final initialized suffix.
    if p.long.try_reserve_exact(PAD).is_err() {
        return false;
    }
    p.long.resize(p.long.len() + PAD, 0);
    count("ready", 1);
    true
}

#[inline(never)]
fn page(
    p: &Program,
    raw: &[u8],
    dst: &mut [u8],
    tile_pos: usize,
    marks: &mut [Action; MAX_MARKS],
    used: &mut usize,
) -> Option<usize> {
    if raw.len() % 2 != 0 || p.widths.len() != p.slots.len() {
        return None;
    }
    let mut d = 0usize;
    for pair in raw.chunks_exact(2) {
        let code = u16::from_le_bytes([pair[0], pair[1]]);
        let w = usize::from(code);
        let width = *p.widths.get(w)?;
        let slot = &p.slots[w];
        if width != LONG {
            let n = usize::from(width);
            if let Some(place) = dst.get_mut(d..d + INLINE) {
                place.copy_from_slice(slot);
            } else {
                dst.get_mut(d..d + n)?.copy_from_slice(slot.get(..n)?);
                count("terminal_short", 1);
            }
            count("short_visits", 1);
            d += n;
            continue;
        }
        let (first, end) = extent(slot);
        let n = end - first;
        // The first quantum is 64 or 128 bytes. One continuation decision
        // both selects the extra copy and supplies a complete CRC omission.
        let padded = ((n + 63) & !63).max(HEAD);
        let src = p.long.get(first..first + padded)?;
        if padded <= dst.len() - d {
            let place = &mut dst[d..d + padded];
            place[..HEAD].copy_from_slice(&src[..HEAD]);
            if n > HEAD {
                let mut off = HEAD;
                while off < padded {
                    place[off..off + 64].copy_from_slice(&src[off..off + 64]);
                    off += 64;
                }
                *marks.get_mut(*used)? = Action {
                    start: (tile_pos + d) as u32,
                    code,
                    len: n as u16,
                };
                *used += 1;
                count("actions", 1);
                count("omitted", n);
            }
            count("stores_long", padded);
        } else {
            // Never cross the final assigned output slice. A short suffix
            // of the block can end precisely on a whole omitted word.
            dst.get_mut(d..d + n)?.copy_from_slice(&src[..n]);
            if n > HEAD {
                *marks.get_mut(*used)? = Action {
                    start: (tile_pos + d) as u32,
                    code,
                    len: n as u16,
                };
                *used += 1;
                count("actions", 1);
                count("omitted", n);
            }
            count("terminal_long", 1);
            count("stores_long", n);
        }
        count("long_visits", 1);
        d += n;
    }
    Some(d)
}

#[inline(never)]
pub(super) fn emit(p: &Program, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
    let mut marks = [Action::default(); MAX_MARKS];
    let mut used = 0;
    let mut d = 0;
    let mut at = 0;
    let mut sum = !0;
    count("emit", 1);
    for &(first, last, count_last) in &p.segments {
        let mut id = first;
        loop {
            let n = if id == last {
                count_last as usize
            } else {
                PAGE_CODES
            };
            let off = page_start(scratch.len(), id, U16_PAGE_BYTES);
            let raw = scratch.get(off..off + n * 2)?;
            d += page(p, raw, dst.get_mut(d..)?, d - at, &mut marks, &mut used)?;
            count("pages", 1);
            if d - at >= TILE {
                sum = fold::tile::<HEAD>(sum, dst.get(at..d)?, &marks[..used], &p.slots, k);
                at = d;
                used = 0;
            }
            if id == last {
                break;
            }
            id = p.arena.next_page[usize::from(id)];
        }
    }
    sum = fold::tile::<HEAD>(sum, dst.get(at..d)?, &marks[..used], &p.slots, k);
    (d == p.len).then_some(!sum)
}
