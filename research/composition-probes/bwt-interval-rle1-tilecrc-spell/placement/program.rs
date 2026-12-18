//! A pending job owns the tour it has already written. No code or dictionary
//! byte is copied to publish the job. No output slice exists until finish.
#![forbid(unsafe_code)]

use super::super::{interval_rle, long_word, Kernel};
use super::{page_start, Arena, INLINE, LONG, N, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES};
use crate::{crc, Kernels};

const TILE: usize = 32 << 10;

#[derive(Default)]
pub(crate) struct Program {
    pub(crate) len: usize,
    digest: Option<u32>,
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
        self.digest = None;
    }

    #[cfg(placement_audit)]
    pub(crate) fn spare(&self) -> usize {
        self.slots.capacity() * INLINE
            + self.widths.capacity()
            + self.long.capacity()
            + self.segments.capacity() * 6
            + self.arena.next_page.capacity() * 2
    }

    /// The BWT calculation edits the dictionary. Keep the edited suffix
    /// alive until the destination becomes available. The caller can
    /// rebuild the block from its unchanged run records on any refusal.
    pub(in crate::open) fn capture(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        scratch: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Option<usize> {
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
        let end = interval_rle::edited_length(o, n, m, root, bits)?;
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }
        if cfg!(materialize) {
            // Same edits and tile CRC as the deferred path. The old OSF
            // in-place spell must evacuate unread pages and eventually copy.
            let value = o.tour.try_walk_ext(
                &mut o.edges[..m],
                true,
                root,
                bits,
                &o.inline16,
                &o.lens,
                &o.spelling,
                end,
                scratch,
                true,
                true,
                kernels,
                &mut interval_rle::CensusStats::default(),
            )??;
            if scratch.len() != end {
                return None;
            }
            self.digest = Some(value);
        } else {
            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
            // Reuse the previous job's vector allocations in this decoder.
            std::mem::swap(&mut self.slots, &mut o.inline16);
            std::mem::swap(&mut self.widths, &mut o.lens);
            std::mem::swap(&mut self.long, &mut o.spelling);
        }
        self.len = end;
        #[cfg(placement_audit)]
        {
            use crate::placement_probe::{FINAL, PROGRAMS, RAW, TAPE};
            use std::sync::atomic::Ordering::Relaxed;
            PROGRAMS.fetch_add(1, Relaxed);
            RAW.fetch_add(n, Relaxed);
            FINAL.fetch_add(end, Relaxed);
            TAPE.fetch_add(self.arena.next_page.len() * U16_PAGE_BYTES, Relaxed);
        }
        Some(end)
    }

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
        self.arena.next_page.clear();
        self.segments.clear();
        let m = links.len();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut head = [NONE_PAGE; N];
        let mut tail = [NONE_PAGE; N];
        let mut used = [0; N];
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
        let (path, _) = self.arena.run_out_u16_v2(
            links,
            &initial,
            root,
            bits,
            stop,
            scratch.len(),
            max_pages,
            scratch,
            &mut head,
            &mut tail,
            &mut used,
        )?;
        self.segments
            .extend(path.map(|s| (head[s], tail[s], used[s])));
        Some(())
    }

    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        if let Some(crc) = self.digest {
            dst.copy_from_slice(scratch);
            return Some(crc);
        }
        if cfg!(tile_buffer) {
            self.emit::<{ 2 * TILE }>(scratch, dst, kernels)
        } else {
            self.emit::<0>(scratch, dst, kernels)
        }
    }

    /// W=0 spells directly in the assigned interval. W=64 KiB collects
    /// whole pages in a bounded staging area, then commits them in bulk.
    #[inline(never)]
    fn emit<const W: usize>(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut staging = [0u8; W];
        let mut d = 0;
        let mut at = 0;
        let mut fill = 0;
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
                let raw = &scratch[start..start + words * 2];
                if W == 0 {
                    d += self.spell(raw, &mut dst[d..])?;
                    if d - at >= TILE {
                        sum = crc::update_with(sum, &dst[at..d], k);
                        at = d;
                    }
                } else if let Some(wrote) = self.spell(raw, &mut staging[fill..]) {
                    fill += wrote;
                    if fill >= TILE {
                        sum = crc::update_with(sum, &staging[..fill], k);
                        dst.get_mut(d..d + fill)?.copy_from_slice(&staging[..fill]);
                        d += fill;
                        fill = 0;
                    }
                } else {
                    // Only committed bytes count. A page too large for the
                    // remaining tile is re-spelled in the destination.
                    sum = crc::update_with(sum, &staging[..fill], k);
                    dst.get_mut(d..d + fill)?.copy_from_slice(&staging[..fill]);
                    d += fill;
                    fill = 0;
                    let used = self.spell(raw, &mut dst[d..])?;
                    sum = crc::update_with(sum, &dst[d..d + used], k);
                    d += used;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        if W == 0 {
            sum = crc::update_with(sum, &dst[at..d], k);
        } else if fill != 0 {
            sum = crc::update_with(sum, &staging[..fill], k);
            dst.get_mut(d..d + fill)?.copy_from_slice(&staging[..fill]);
            d += fill;
        }
        (d == self.len).then_some(!sum)
    }

    // Each vector store can overshoot the *committed* prefix only within
    // its own output slice. LONG releases its true length, then the check
    // on the next vector store applies afresh. The final partial group
    // uses exact copies, including a count-only code of length zero.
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
