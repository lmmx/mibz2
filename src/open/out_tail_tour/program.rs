//! A pending job owns the tour it has already written. No code or dictionary
//! byte is copied to publish the job. No output slice exists until finish.
#![forbid(unsafe_code)]

#[cfg(any(test, not(feature = "spell-inline-long")))]
use super::super::long_word;
use super::super::{interval_rle, Kernel};
#[cfg(any(test, not(feature = "spell-inline-long")))]
use super::LONG;
use super::{
    page_start, Arena, Back, Tape, FRAME_CODES, INLINE, N, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES,
};
use crate::open::outq::{Chunks, PrefixQueues};
use crate::{crc, Kernels};

const TILE: usize = 16 << 10;

/// A page of codes in a storage of its own
type Frame = [u8; 2 * FRAME_CODES];

/// Route witnesses for tests: programs accepted, and a switch that refuses every capture so a
/// test can prove the public route really reaches (and depends on) this path.
#[cfg(test)]
pub(crate) mod witness {
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    pub(crate) static ACCEPTED: AtomicUsize = AtomicUsize::new(0);
    /// Of `ACCEPTED`, those written straight into a claimed destination
    pub(crate) static DIRECT: AtomicUsize = AtomicUsize::new(0);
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
    /// the pages are frames, `next_page.len()` of them, and not in the scratch buffer
    framed: bool,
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

    /// Count a program whose codes went straight into the block's destination
    #[cfg_attr(
        not(all(feature = "front-ranks", target_arch = "x86_64")),
        allow(dead_code)
    )]
    #[inline]
    pub(in crate::open) fn record_accepted() {
        #[cfg(test)]
        {
            witness::DIRECT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            witness::ACCEPTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            witness::ACCEPTED_HERE.with(|c| c.set(c.get() + 1));
        }
    }

    /// The BWT calculation edits the dictionary. Keep the edited suffix
    /// alive until the destination becomes available. The caller can
    /// rebuild the block from its unchanged run records on any refusal.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn capture<const ORDERED: bool>(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        scratch: &mut Vec<u8>,
        queues: Option<PrefixQueues<'_, [u8]>>,
    ) -> Option<usize> {
        let pages = m / PAGE_CODES + N + 2;
        if pages >= usize::from(NONE_PAGE) || pages * U16_PAGE_BYTES > n {
            return None;
        }
        let end = Self::edit::<ORDERED, [u8]>(o, n, m, root, bits, queues)?;
        self.tape_back(o, n, m, root, bits, end, scratch)
    }

    /// The frames a capture of `m` codes can need: the full ones and one a segment
    #[cfg_attr(
        not(all(feature = "front-ranks", target_arch = "x86_64")),
        allow(dead_code)
    )]
    pub(crate) fn pages(m: usize) -> usize {
        #[cfg(feature = "c4-l2a")]
        {
            (m / super::SUB_CODES + N + 2).div_ceil(super::SUBS_PER_FRAME)
        }
        #[cfg(not(feature = "c4-l2a"))]
        {
            m / FRAME_CODES + N + 2
        }
    }

    /// The frames that hold the job's codes, the first so many of those given to `capture_in`
    pub(crate) fn framed(&self) -> usize {
        if self.framed && self.len != 0 {
            #[cfg(feature = "c4-l2a")]
            {
                self.arena.next_page.len().div_ceil(super::SUBS_PER_FRAME)
            }
            #[cfg(not(feature = "c4-l2a"))]
            {
                self.arena.next_page.len()
            }
        } else {
            0
        }
    }

    /// `capture`'s second half
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn tape_back(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        end: usize,
        scratch: &mut Vec<u8>,
    ) -> Option<usize> {
        let pages = m / PAGE_CODES + N + 2;
        if pages >= usize::from(NONE_PAGE) || pages * U16_PAGE_BYTES > n {
            return None;
        }
        self.tape(o, m, bits, end, |p, o, stop| {
            #[cfg(feature = "c4-l1a")]
            {
                p.record_l1a(o, m, root, bits, stop, n, pages, scratch)
            }
            #[cfg(not(feature = "c4-l1a"))]
            {
                p.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)
            }
        })
    }

    /// `capture`'s second half with each page of codes in a frame of its own. `end` is from `edit`.
    #[cfg_attr(
        not(all(feature = "front-ranks", target_arch = "x86_64")),
        allow(dead_code)
    )]
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn tape_in(
        &mut self,
        o: &mut Kernel,
        m: usize,
        root: u32,
        bits: u32,
        end: usize,
        frames: &mut [&mut Frame],
    ) -> Option<usize> {
        #[cfg(feature = "c4-l2a")]
        let pages = (frames.len() * super::SUBS_PER_FRAME).min(usize::from(NONE_PAGE));
        #[cfg(not(feature = "c4-l2a"))]
        let pages = frames.len().min(usize::from(NONE_PAGE));
        self.tape(o, m, bits, end, |p, o, stop| {
            p.framed = true;
            #[cfg(feature = "c4-l1a")]
            {
                p.follow_l1a(o, m, root, bits, stop, pages, &mut { frames })
            }
            #[cfg(not(feature = "c4-l1a"))]
            {
                p.follow(&mut o.edges[..m], root, bits, stop, pages, &mut { frames })
            }
        })
    }

    /// `capture`'s first half: the job's length once its dictionary is edited. After it the block's
    /// queues are not read again.
    pub(in crate::open) fn edit<const ORDERED: bool, Q: Chunks + ?Sized>(
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        queues: Option<PrefixQueues<'_, Q>>,
    ) -> Option<usize> {
        #[cfg(test)]
        if witness::BYPASS.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        if m < N || m > n || n > 900_000 || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if m > (1usize << bits) || o.lens.len() > stop as usize {
            return None;
        }
        let (codes, spelled) = (o.lens.len(), o.spelling.len());
        let Some(end) = interval_rle::edited_length::<ORDERED, Q>(o, n, m, root, bits, queues)
        else {
            // a refusal leaves the dictionary as it found it (the documented postcondition)
            debug_assert_eq!((o.lens.len(), o.spelling.len()), (codes, spelled));
            return None;
        };
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }
        Some(end)
    }

    fn tape(
        &mut self,
        o: &mut Kernel,
        _m: usize,
        bits: u32,
        end: usize,
        record: impl FnOnce(&mut Self, &mut Kernel, u32) -> Option<()>,
    ) -> Option<usize> {
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        record(self, o, stop)?;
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
        scratch: &mut Vec<u8>,
    ) -> Option<()> {
        self.framed = false;
        let bytes = max_pages.checked_mul(U16_PAGE_BYTES)?;
        if bytes > n {
            self.segments.clear();
            return None;
        }
        if scratch.len() < bytes {
            scratch.reserve_exact(bytes - scratch.len());
            scratch.resize(bytes, 0);
        }
        let n = scratch.len();
        self.follow(
            links,
            root,
            bits,
            stop,
            max_pages,
            &mut Back { out: scratch, n },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn follow(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
        tape: &mut impl Tape,
    ) -> Option<()> {
        self.segments.clear();
        let (path, _, head, tail, used) = self
            .arena
            .chase_pages(links, root, bits, stop, max_pages, tape)?;
        self.segments
            .extend(path.map(|s| (head[s], tail[s], used[s])));
        Some(())
    }

    #[cfg(feature = "c4-l1a")]
    #[allow(clippy::too_many_arguments)]
    fn record_l1a(
        &mut self,
        o: &mut Kernel,
        m: usize,
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        scratch: &mut Vec<u8>,
    ) -> Option<()> {
        self.framed = false;
        let bytes = max_pages.checked_mul(U16_PAGE_BYTES)?;
        if bytes > n {
            self.segments.clear();
            return None;
        }
        if scratch.len() < bytes {
            scratch.reserve_exact(bytes - scratch.len());
            scratch.resize(bytes, 0);
        }
        let n = scratch.len();
        self.follow_l1a(
            o,
            m,
            root,
            bits,
            stop,
            max_pages,
            &mut Back { out: scratch, n },
        )
    }

    #[cfg(feature = "c4-l1a")]
    #[allow(clippy::too_many_arguments)]
    fn follow_l1a(
        &mut self,
        o: &mut Kernel,
        m: usize,
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
        tape: &mut impl Tape,
    ) -> Option<()> {
        self.segments.clear();
        let (path, _, head, tail, used) = self.arena.chase_pages_inner(
            &mut o.edges[..m],
            root,
            bits,
            stop,
            max_pages,
            tape,
            Some((
                &mut o.inline16,
                &mut o.lens,
                &mut o.tour.digram_map,
                &mut o.tour.digram_used,
            )),
        )?;
        self.segments
            .extend(path.map(|s| (head[s], tail[s], used[s])));
        Some(())
    }

    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() || self.framed {
            return None;
        }
        self.emit(scratch, dst, kernels)
    }

    /// `finish` for a job captured in `frames`
    pub(crate) fn finish_in(
        &self,
        frames: &[&mut Frame],
        dst: &mut [u8],
        kernels: Kernels,
    ) -> Option<u32> {
        if self.len != dst.len() || !self.framed {
            return None;
        }
        #[cfg(feature = "c4-l2a")]
        {
            let page = |p: u16, words: usize| {
                let f = frames.get(usize::from(p) / super::SUBS_PER_FRAME)?;
                let off = (usize::from(p) % super::SUBS_PER_FRAME) * (super::SUB_CODES * 2);
                f.get(off..off + words * 2)
            };
            self.emit_pages(super::SUB_CODES, page, dst, kernels)
        }
        #[cfg(not(feature = "c4-l2a"))]
        {
            let page = |p: u16, words: usize| frames.get(usize::from(p))?.get(..words * 2);
            self.emit_pages(FRAME_CODES, page, dst, kernels)
        }
    }

    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let page = |p: u16, words: usize| {
            let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
            scratch.get(start..start + words * 2)
        };
        self.emit_pages(PAGE_CODES, page, dst, k)
    }

    /// Spells each page directly in the assigned interval. The CRC is
    /// folded over each completed 16 KiB tile while it is still hot.
    #[inline(never)]
    fn emit_pages<'s>(
        &self,
        full: usize,
        page: impl Fn(u16, usize) -> Option<&'s [u8]>,
        dst: &mut [u8],
        k: Kernels,
    ) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last { count as usize } else { full };
                // (in parts of one size whatever a page holds: near the job's end a part that might
                // not fit is spelled with care, and a checksum tile ends with a part)
                for raw in page(p, words)?.chunks(U16_PAGE_BYTES) {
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
                    #[cfg(not(feature = "spell-inline-long"))]
                    {
                        d += self.spell(raw, dst.get_mut(d..)?)?;
                    }
                    if d - at >= TILE {
                        sum = crc::update_with(sum, &dst[at..d], k);
                        at = d;
                    }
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
