//! Deferred executable tour for #3481 controlled follow-up (`Q2` and `Q3`).
//! 100% safe Rust (`#![forbid(unsafe_code)]`).
//!
//! Improvements over frozen `placement/program.rs` (`Q`):
//! 1. Borrowed-slice `emit_direct` + `spell_page_fast`: allows a cache-resident finishing worker
//!    (`i == st.front`) to spell directly from `Kernel`'s own `inline16`/`lens`/`spelling` without
//!    swapping dictionary `Vec` headers or allocating a `Program` dictionary.
//! 2. Zero-bounds-check `[u8; 4112]` direct spelling window (`WIN_LEN = 4096 + INLINE`) combined
//!    with 16-code wide-bitmask literal extraction (`pmovmskb` + `packuswb`) and inline
//!    `copy_long_fast` (`<= 64 B`, eliminating GLIBC `memcpy` PLT calls on short `LONG` words).
//! 3. Exact sentinel + dictionary rollback (`record_tour` + `rollback_edits`) so any decline after
//!    `construct_capped` leaves `Kernel` pristine for immediate `Kernel::walk` (construction-state
//!    survival, zero double Open construction).
//! 4. `LocalTour` worker-local arena/segments for `Q3` pre-Phase-1 publication using `s.rle`.
#![forbid(unsafe_code)]

use super::super::{interval_rle, long_word, Kernel};
use super::{page_start, Arena, INLINE, LONG, N, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES};
use crate::{crc, Kernels};

const TILE: usize = 32 << 10;
const WIN_LEN: usize = 4096 + INLINE;

#[derive(Default)]
pub(crate) struct LocalTour {
    arena: Arena,
    segments: Vec<(u16, u16, u16)>,
}

#[derive(Default)]
pub(crate) struct Program {
    pub(crate) len: usize,
    arena: Arena,
    segments: Vec<(u16, u16, u16)>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}

/// Prepared exact-length tour metadata after `edited_length_reversible` succeeds.
#[derive(Clone, Copy)]
pub(crate) struct Prepared {
    pub(crate) n: usize,
    pub(crate) m: usize,
    pub(crate) root: u32,
    pub(crate) bits: u32,
    pub(crate) stop: u32,
    pub(crate) pages: usize,
    pub(crate) edited_len: usize,
    pub(crate) saved_codes: usize,
    pub(crate) saved_spelling: usize,
}

#[cold]
#[inline(never)]
fn copy_gt64(dst: &mut [u8], src: &[u8]) {
    dst.copy_from_slice(src);
}

#[inline(always)]
fn copy_long_fast(dst: &mut [u8], src: &[u8]) {
    let len = src.len();
    if len <= 64 {
        if len >= 32 {
            dst[..16].copy_from_slice(&src[..16]);
            dst[16..32].copy_from_slice(&src[16..32]);
            let t = len - 32;
            dst[t..t + 16].copy_from_slice(&src[t..t + 16]);
            dst[t + 16..len].copy_from_slice(&src[t + 16..len]);
        } else if len >= 16 {
            dst[..16].copy_from_slice(&src[..16]);
            dst[len - 16..len].copy_from_slice(&src[len - 16..len]);
        } else {
            dst[..len].copy_from_slice(src);
        }
    } else {
        copy_gt64(dst, src);
    }
}

/// Roll back all dictionary and edge mutations applied by `edited_length_reversible`,
/// restoring `Kernel` bit-for-bit to its post-`construct_capped` state.
#[inline]
pub(in crate::open) fn rollback_edits(o: &mut Kernel, saved_codes: usize, saved_spelling: usize) {
    for &(row, e) in &o.rle_meta.revert {
        o.edges[row] = e;
    }
    o.lens.truncate(saved_codes);
    o.inline16.truncate(saved_codes);
    o.spelling.truncate(saved_spelling);
}

/// Validate bounds and run interval RLE1 edit discovery + dictionary suffix edits.
/// On `None`, `o` is guaranteed pristine (post-`construct_capped`).
pub(in crate::open) fn prepare(
    o: &mut Kernel,
    n: usize,
    m: usize,
    root: u32,
    bits: u32,
) -> Option<Prepared> {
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
    let (edited_len, saved_codes, saved_spelling) =
        interval_rle::edited_length_reversible(o, n, m, root, bits)?;
    if edited_len == 0 || edited_len > 2 * n || o.lens.len() > stop as usize {
        rollback_edits(o, saved_codes, saved_spelling);
        return None;
    }
    Some(Prepared {
        n,
        m,
        root,
        bits,
        stop,
        pages,
        edited_len,
        saved_codes,
        saved_spelling,
    })
}

/// Run OSF Phase 1 (`run_out_u16_v2`) into `tape`.
/// Always restores anchor sentinels on `None` so callers can roll back cleanly.
#[allow(clippy::too_many_arguments)]
fn record_tour(
    arena: &mut Arena,
    segments: &mut Vec<(u16, u16, u16)>,
    links: &mut [u32],
    root: u32,
    bits: u32,
    stop: u32,
    n: usize,
    max_pages: usize,
    tape: &mut Vec<u8>,
) -> Option<()> {
    arena.next_page.clear();
    segments.clear();
    let m = links.len();
    let bytes = max_pages.checked_mul(U16_PAGE_BYTES)?;
    if bytes > n {
        return None;
    }
    if tape.len() < bytes {
        tape.reserve_exact(bytes - tape.len());
        tape.resize(bytes, 0);
    }
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });
    let mut head = [NONE_PAGE; N];
    let mut tail = [NONE_PAGE; N];
    let mut used = [0; N];
    let phase1 = arena.run_out_u16_v2(
        links,
        &initial,
        root,
        bits,
        stop,
        tape.len(),
        max_pages,
        tape,
        &mut head,
        &mut tail,
        &mut used,
    );
    let Some((path, _)) = phase1 else {
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        return None;
    };
    segments.extend(path.map(|s| (head[s], tail[s], used[s])));
    Some(())
}

/// Spell one page (`<= 256` `u16` codes) directly into `dst`, using a zero-bounds-check
/// `[u8; 4112]` window whenever `dst.len() >= 4112` and 16-code wide-bitmask literal extraction.
/// Returns bytes written on success, `None` if `dst` is too small.
#[inline(never)]
pub(crate) fn spell_page_fast(
    page: &[u8],
    dst: &mut [u8],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
) -> Option<usize> {
    let mut low = [0u8; 32];
    let mut d = 0usize;
    let mut pos = 0usize;
    if page.len() >= 32 && dst.len() >= WIN_LEN {
        let mut win: &mut [u8; WIN_LEN] = (&mut dst[0..WIN_LEN]).try_into().unwrap();
        let mut off = 0usize;
        'groups: while pos + 32 <= page.len() {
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
            let mut prev = 0usize;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                if i > prev {
                    let o = off & 4095;
                    win[o..o + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                    off += i - prev;
                }
                let w = usize::from(codes[i]);
                let len = widths[w];
                if len == LONG {
                    d += off;
                    off = 0;
                    let bytes = long_word(&slots[w], long);
                    let end = d + bytes.len();
                    copy_long_fast(dst.get_mut(d..end)?, bytes);
                    d = end;
                    if d + WIN_LEN <= dst.len() {
                        win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
                    } else {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    let o = off & 4095;
                    win[o..o + INLINE].copy_from_slice(&slots[w]);
                    off += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                let o = off & 4095;
                win[o..o + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                off += 16 - prev;
            }
            pos += 32;
        }
        d += off;
    }
    for pair in page[pos..].chunks_exact(2) {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        let len = widths[w];
        let bytes = if len == LONG {
            long_word(&slots[w], long)
        } else {
            &slots[w][..usize::from(len)]
        };
        let end = d + bytes.len();
        copy_long_fast(dst.get_mut(d..end)?, bytes);
        d = end;
    }
    Some(d)
}

/// Spell all recorded segments directly into `dst` and compute L2-hot 32 KiB tile CRC.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn emit_direct(
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    next_page: &[u16],
    segments: &[(u16, u16, u16)],
    expected_len: usize,
    tape: &[u8],
    dst: &mut [u8],
    k: Kernels,
) -> Option<u32> {
    if expected_len != dst.len() {
        return None;
    }
    let mut d = 0usize;
    let mut at = 0usize;
    let mut sum = !0u32;
    for &(first, last, count) in segments {
        let mut p = first;
        loop {
            let words = if p == last {
                count as usize
            } else {
                PAGE_CODES
            };
            let start = page_start(tape.len(), p, U16_PAGE_BYTES);
            let raw = &tape[start..start + words * 2];
            d += spell_page_fast(raw, &mut dst[d..], slots, widths, long)?;
            if d - at >= TILE {
                sum = crc::update_with(sum, &dst[at..d], k);
                at = d;
            }
            if p == last {
                break;
            }
            p = next_page[usize::from(p)];
        }
    }
    sum = crc::update_with(sum, &dst[at..d], k);
    (d == expected_len).then_some(!sum)
}

impl LocalTour {
    /// `Q3` pre-Phase-1 fast path: run Phase 1 into worker-local `work` (`s.rle`, already
    /// `>= n + 16` bytes!) and immediately spell directly from `o`'s hot dictionary into `dst`.
    /// Returns `None` if Phase 1 detects a disconnected cycle or spelling/length mismatches.
    pub(in crate::open) fn run_and_emit(
        &mut self,
        o: &mut Kernel,
        prep: Prepared,
        work: &mut Vec<u8>,
        dst: &mut [u8],
        k: Kernels,
    ) -> Option<u32> {
        record_tour(
            &mut self.arena,
            &mut self.segments,
            &mut o.edges[..prep.m],
            prep.root,
            prep.bits,
            prep.stop,
            prep.n,
            prep.pages,
            work,
        )?;
        #[cfg(placement_audit)]
        {
            use crate::placement_probe::{FAST_PRE_P1, FINAL, PROGRAMS, RAW, TAPE};
            use std::sync::atomic::Ordering::Relaxed;
            PROGRAMS.fetch_add(1, Relaxed);
            FAST_PRE_P1.fetch_add(1, Relaxed);
            RAW.fetch_add(prep.n, Relaxed);
            FINAL.fetch_add(prep.edited_len, Relaxed);
            TAPE.fetch_add(self.arena.next_page.len() * U16_PAGE_BYTES, Relaxed);
        }
        emit_direct(
            &o.inline16,
            &o.lens,
            &o.spelling,
            &self.arena.next_page,
            &self.segments,
            prep.edited_len,
            work,
            dst,
            k,
        )
    }
}

impl Program {
    pub(crate) fn reset(&mut self) {
        self.len = 0;
    }

    #[cfg(placement_audit)]
    pub(crate) fn spare(&self) -> usize {
        self.slots.capacity() * INLINE
            + self.widths.capacity()
            + self.long.capacity()
            + self.segments.capacity() * 6
            + self.arena.next_page.capacity() * 2
    }

    /// Run Phase 1 into `scratch` (`buf.pre`) without yet swapping dictionary vectors.
    /// On `None`, restores anchor sentinels AND rolls back dictionary edits so `o` is pristine.
    pub(in crate::open) fn record_prepared(
        &mut self,
        o: &mut Kernel,
        prep: Prepared,
        scratch: &mut Vec<u8>,
    ) -> Option<()> {
        if record_tour(
            &mut self.arena,
            &mut self.segments,
            &mut o.edges[..prep.m],
            prep.root,
            prep.bits,
            prep.stop,
            prep.n,
            prep.pages,
            scratch,
        )
        .is_none()
        {
            rollback_edits(o, prep.saved_codes, prep.saved_spelling);
            return None;
        }
        self.len = prep.edited_len;
        #[cfg(placement_audit)]
        {
            use crate::placement_probe::{FINAL, PROGRAMS, RAW, TAPE};
            use std::sync::atomic::Ordering::Relaxed;
            PROGRAMS.fetch_add(1, Relaxed);
            RAW.fetch_add(prep.n, Relaxed);
            FINAL.fetch_add(prep.edited_len, Relaxed);
            TAPE.fetch_add(self.arena.next_page.len() * U16_PAGE_BYTES, Relaxed);
        }
        Some(())
    }

    /// Cache-resident fast finish (`i == st.front` after Phase 1): spell directly from `o`'s
    /// L2-hot dictionary without swapping `Vec` headers into `self`.
    pub(crate) fn finish_borrowed(
        &self,
        o: &Kernel,
        scratch: &[u8],
        dst: &mut [u8],
        k: Kernels,
    ) -> Option<u32> {
        #[cfg(placement_audit)]
        crate::placement_probe::FAST_POST_P1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        emit_direct(
            &o.inline16,
            &o.lens,
            &o.spelling,
            &self.arena.next_page,
            &self.segments,
            self.len,
            scratch,
            dst,
            k,
        )
    }

    /// Out-of-order slow path (`i > st.front`): transfer ownership of `o`'s sealed dictionary
    /// into `self` by swapping the three `Vec` headers (zero data copies).
    pub(crate) fn take_dict(&mut self, o: &mut Kernel) {
        #[cfg(placement_audit)]
        {
            use crate::placement_probe::{DICT_SWAPS, PENDING_QUEUED};
            use std::sync::atomic::Ordering::Relaxed;
            DICT_SWAPS.fetch_add(1, Relaxed);
            PENDING_QUEUED.fetch_add(1, Relaxed);
        }
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
    }

    /// Finish a previously queued out-of-order `Program` using its owned dictionary.
    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        emit_direct(
            &self.slots,
            &self.widths,
            &self.long,
            &self.arena.next_page,
            &self.segments,
            self.len,
            scratch,
            dst,
            k,
        )
    }
}
