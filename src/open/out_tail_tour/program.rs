//! A pending job owns the tour it has already written. No code or dictionary
//! byte is copied to publish the job. No output slice exists until finish.
#![forbid(unsafe_code)]

use super::super::{interval_rle, long_word, Kernel};
use super::{page_start, Arena, INLINE, LONG, N, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES};
use crate::{crc, Kernels};

const TILE: usize = 32 << 10;

/// Route witnesses for tests: programs accepted, and a switch that refuses every capture so a
/// test can prove the public route really reaches (and depends on) this path.
#[cfg(test)]
pub(crate) mod witness {
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    pub(crate) static ACCEPTED: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static BYPASS: AtomicBool = AtomicBool::new(false);
    pub(crate) static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
}

#[derive(Default)]
pub(crate) struct Program {
    pub(crate) len: usize,
    arena: Arena,
    // Each descriptor is a segment in final order. The page links already
    // exist. Keeping the first, last and tail count avoids a page rescan.
    segments: Vec<(u16, u16, u16)>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}

impl Program {
    pub(crate) fn reset(&mut self) {
        self.len = 0;
    }

    /// The BWT calculation edits the dictionary. Keep the edited suffix
    /// alive until the destination becomes available. The caller can
    /// rebuild the block from its unchanged run records on any refusal.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn capture(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        scratch: &mut Vec<u8>,
    ) -> Option<usize> {
        #[cfg(test)]
        if witness::BYPASS.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        if m < N || m > n || n > 900_000 || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let pages = m / PAGE_CODES + N + 2;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if m > (1usize << bits)
            || pages >= usize::from(NONE_PAGE)
            || pages * U16_PAGE_BYTES > n
            || o.lens.len() > stop as usize
        {
            return None;
        }
        let (codes, spelled) = (o.lens.len(), o.spelling.len());
        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {
            // a refusal leaves the dictionary as it found it (the documented postcondition)
            debug_assert_eq!((o.lens.len(), o.spelling.len()), (codes, spelled));
            return None;
        };
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        // Reuse the previous job's vector allocations in this decoder.
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;
        #[cfg(test)]
        witness::ACCEPTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(end)
    }

    #[allow(clippy::too_many_arguments)]
    fn record(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        scratch: &mut Vec<u8>,
    ) -> Option<()> {
        self.segments.clear();
        // Only the ordered page tape crosses the queue. The endpoints and
        // out-queues remain in the decoder's own n-byte work area. The
        // page origin can be anywhere if writer and reader agree.
        let bytes = max_pages.checked_mul(U16_PAGE_BYTES)?;
        if bytes > n {
            return None;
        }
        if scratch.len() < bytes {
            scratch.reserve_exact(bytes - scratch.len());
            scratch.resize(bytes, 0);
        }
        let end = scratch.len();
        let (path, _, head, tail, used) = self
            .arena
            .chase_pages(links, root, bits, stop, end, max_pages, scratch)?;
        self.segments
            .extend(path.map(|s| (head[s], tail[s], used[s])));
        Some(())
    }

    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        self.emit(scratch, dst, kernels)
    }

    /// Spells each page directly in the assigned interval. The CRC is
    /// folded over each completed 32 KiB tile while it is still hot.
    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                d += self.spell(raw, dst.get_mut(d..)?)?;
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

    // Each vector store can overshoot the *committed* prefix only within
    // its own output slice. LONG releases its true length, then the check
    // on the next vector store applies afresh. The final partial group
    // uses exact copies, including a count-only code of length zero.
    #[inline(always)]
    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {
        spell_wide_slice(page, &self.slots, &self.widths, &self.long, dst)
    }
}

/// Safe 16-code register-packed wide-bitmask speller over `page` (little-endian `u16` codes)
/// into exact-bounded `dst`. Returns `Some(written)` if all codes fit in `dst`, `None` otherwise.
#[inline(never)]
pub(super) fn spell_wide_slice(
    page: &[u8],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    dst: &mut [u8],
) -> Option<usize> {
    let mut low = [0u8; 32];
    let mut d = 0usize;
    let mut pos = 0usize;
    'groups: while pos + 32 <= page.len() && d + 16 * INLINE <= dst.len() {
        let raw: &[u8; 32] = page[pos..pos + 32].try_into().unwrap();
        let mut codes = [0u16; 16];
        for q in 0..4 {
            let v = u64::from_le_bytes(raw[q * 8..q * 8 + 8].try_into().unwrap());
            codes[q * 4] = v as u16;
            codes[q * 4 + 1] = (v >> 16) as u16;
            codes[q * 4 + 2] = (v >> 32) as u16;
            codes[q * 4 + 3] = (v >> 48) as u16;
        }
        let mut mask = 0u32;
        for i in 0..16 {
            low[i] = codes[i] as u8;
            mask |= u32::from(codes[i] >= 256) << i;
        }
        let mut prev = 0;
        while mask != 0 {
            let i = mask.trailing_zeros() as usize;
            dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
            d += i - prev;
            let w = usize::from(codes[i]);
            let len = widths[w];
            if len == LONG {
                let bytes = long_word(&slots[w], long);
                dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                d += bytes.len();
                if d + (15 - i) * INLINE > dst.len() {
                    pos += 2 * (i + 1);
                    break 'groups;
                }
            } else {
                dst[d..d + INLINE].copy_from_slice(&slots[w]);
                d += usize::from(len);
            }
            prev = i + 1;
            mask &= mask - 1;
        }
        if prev < 16 {
            dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
            d += 16 - prev;
        }
        pos += 32;
    }
    for pair in page[pos..].chunks_exact(2) {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        let len = widths[w];
        let bytes = if len == LONG {
            long_word(&slots[w], long)
        } else {
            &slots[w][..usize::from(len)]
        };
        dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
        d += bytes.len();
    }
    Some(d)
}

/// Safe 16-code register-packed wide-bitmask speller that writes as many codes from `page`
/// as fit into `dst`, returning `(written_bytes, consumed_page_bytes)`.
/// Stops cleanly before any code whose expansion would exceed `dst.len()`.
#[inline(never)]
pub(super) fn spell_wide_prefix(
    page: &[u8],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    dst: &mut [u8],
) -> (usize, usize) {
    let mut low = [0u8; 32];
    let mut d = 0usize;
    let mut pos = 0usize;
    'groups: while pos + 32 <= page.len() && d + 16 * INLINE <= dst.len() {
        let raw: &[u8; 32] = page[pos..pos + 32].try_into().unwrap();
        let mut codes = [0u16; 16];
        for q in 0..4 {
            let v = u64::from_le_bytes(raw[q * 8..q * 8 + 8].try_into().unwrap());
            codes[q * 4] = v as u16;
            codes[q * 4 + 1] = (v >> 16) as u16;
            codes[q * 4 + 2] = (v >> 32) as u16;
            codes[q * 4 + 3] = (v >> 48) as u16;
        }
        let mut mask = 0u32;
        for i in 0..16 {
            low[i] = codes[i] as u8;
            mask |= u32::from(codes[i] >= 256) << i;
        }
        let mut prev = 0;
        while mask != 0 {
            let i = mask.trailing_zeros() as usize;
            dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
            d += i - prev;
            let w = usize::from(codes[i]);
            let len = widths[w];
            if len == LONG {
                let bytes = long_word(&slots[w], long);
                if d + bytes.len() > dst.len() {
                    return (d, pos + 2 * i);
                }
                dst[d..d + bytes.len()].copy_from_slice(bytes);
                d += bytes.len();
                if d + (15 - i) * INLINE > dst.len() {
                    pos += 2 * (i + 1);
                    break 'groups;
                }
            } else {
                dst[d..d + INLINE].copy_from_slice(&slots[w]);
                d += usize::from(len);
            }
            prev = i + 1;
            mask &= mask - 1;
        }
        if prev < 16 {
            dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
            d += 16 - prev;
        }
        pos += 32;
    }
    while pos + 2 <= page.len() {
        let w = usize::from(u16::from_le_bytes([page[pos], page[pos + 1]]));
        let len = widths[w];
        let bytes = if len == LONG {
            long_word(&slots[w], long)
        } else {
            &slots[w][..usize::from(len)]
        };
        if d + bytes.len() > dst.len() {
            return (d, pos);
        }
        dst[d..d + bytes.len()].copy_from_slice(bytes);
        d += bytes.len();
        pos += 2;
    }
    (d, pos)
}

#[cfg(test)]
mod checks;
