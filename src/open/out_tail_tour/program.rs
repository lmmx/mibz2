//! A pending job owns the tour it has already written. No code or dictionary
//! byte is copied to publish the job. No output slice exists until finish.
#![forbid(unsafe_code)]

#[cfg(any(test, not(feature = "spell-inline-long")))]
use super::super::long_word;
use super::super::{interval_rle, Kernel};
#[cfg(any(test, not(feature = "spell-inline-long")))]
use super::LONG;
use super::{page_start, u12_page_bytes, Arena, INLINE, N, NONE_PAGE, PAGE_CODES, U12_PAGE_BYTES, U16_PAGE_BYTES};
use crate::{crc, Kernels};

const TILE: usize = 32 << 10;

/// Route witnesses for tests: programs accepted, and a switch that refuses every capture so a
/// test can prove the public route really reaches (and depends on) this path.
#[cfg(test)]
pub(crate) mod witness {
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    pub(crate) static ACCEPTED: AtomicUsize = AtomicUsize::new(0);
    thread_local! {
        /// `ACCEPTED` on this thread alone: exact for a decode that runs on its caller
        pub(crate) static ACCEPTED_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    pub(crate) static BYPASS: AtomicBool = AtomicBool::new(false);
    pub(crate) static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
}

#[derive(Default)]
pub(crate) struct Program {
    pub(crate) len: usize,
    compact12: bool,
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
        let u12 = o.lens.len() <= 4096;
        self.compact12 = u12;
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, u12, scratch)?;
        // Reuse the previous job's vector allocations in this decoder.
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;
        #[cfg(test)]
        {
            witness::ACCEPTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            witness::ACCEPTED_HERE.with(|c| c.set(c.get() + 1));
        }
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
        u12: bool,
        scratch: &mut Vec<u8>,
    ) -> Option<()> {
        self.segments.clear();
        let page_bytes = if u12 { U12_PAGE_BYTES } else { U16_PAGE_BYTES };
        let bytes = max_pages.checked_mul(page_bytes)?;
        if bytes > n {
            return None;
        }
        if scratch.len() < bytes {
            scratch.reserve_exact(bytes - scratch.len());
            scratch.resize(bytes, 0);
        }
        let end = scratch.len();
        let (path, _, head, tail, used) = if u12 {
            self.arena
                .chase_pages_mode::<true>(links, root, bits, stop, end, max_pages, scratch)?
        } else {
            self.arena
                .chase_pages_mode::<false>(links, root, bits, stop, end, max_pages, scratch)?
        };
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
                if self.compact12 {
                    let start = page_start(scratch.len(), p, U12_PAGE_BYTES);
                    let raw = scratch.get(start..start + u12_page_bytes(words))?;
                    #[cfg(feature = "spell-inline-long")]
                    {
                        d += super::spell_program_page_u12(
                            raw,
                            words,
                            dst.get_mut(d..)?,
                            &self.slots,
                            &self.widths,
                            &self.long,
                            k.avx2,
                        )?;
                    }
                    #[cfg(not(feature = "spell-inline-long"))]
                    {
                        return None;
                    }
                } else {
                    let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                    let raw = scratch.get(start..start + words * 2)?;
                    #[cfg(feature = "spell-inline-long")]
                    {
                        d += super::spell_program_page(
                            raw,
                            dst.get_mut(d..)?,
                            &self.slots,
                            &self.widths,
                            &self.long,
                            k.avx2,
                        )?;
                    }
                }
                #[cfg(not(feature = "spell-inline-long"))]
                {
                    let _ = &self.spell;
                }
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
    #[cfg(all(test, feature = "spell-inline-long"))]
    #[inline]
    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {
        super::spell_program_page(
            page,
            dst,
            &self.slots,
            &self.widths,
            &self.long,
            Kernels::detect().avx2,
        )
    }

    #[cfg(not(feature = "spell-inline-long"))]
    #[inline(never)]
    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {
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
                let len = self.widths[w];
                if len == LONG {
                    let bytes = long_word(&self.slots[w], &self.long);
                    dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                    d += bytes.len();
                    if d + (15 - i) * INLINE > dst.len() {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    dst[d..d + INLINE].copy_from_slice(&self.slots[w]);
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
            let len = self.widths[w];
            let bytes = if len == LONG {
                long_word(&self.slots[w], &self.long)
            } else {
                &self.slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }
        Some(d)
    }
}

#[cfg(test)]
mod checks;
