//! Word-Monoid RLE1 Length & Single-Word Count-Byte Projection + Deferred Direct-to-`dst`
//! Spelling on Sealed OSF Dictionaries (`monoid-direct`, PR #3503 follow-up).
//!
//! 100% Safe Rust (`#![forbid(unsafe_code)]`).
//!
//! Eliminates per-block pre-output materialization (`buf.pre`), out-tail `u16` page
//! evacuation into `edges`, late raw `rle::plan` scan, and the 838.8 MB `buf.pre -> dst` copy
//! on accepted Open blocks.
#![forbid(unsafe_code)]

use crate::crc;
use crate::open::{long_word, INLINE, LONG};
use crate::Kernels;

pub(crate) const N_SEGS: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
pub(crate) const PAGE_CODES: usize = 256;
const NONE_PAGE: u16 = u16::MAX;
const CRC_TILE: usize = 32 << 10;

/// Per-word RLE1 classification bit layout (`u16`):
/// - `(meta & 0xE000) == 0x0000`: STRICTLY INERT (`2 <= len <= 16`, `w[0] != w[1]`,
///   `w[len-2] != w[len-1]`, no internal 4-equal-byte run).
///   Bits 8..13 hold `len`, bits 0..8 hold `w[len-1]`.
/// - `(meta & 0xE000) == 0x2000`: SINGLE-BYTE LITERAL (`len == 1`).
///   Bits 0..8 hold `w[0]`.
/// - `meta == 0x8000`: COMPLEX (`LONG`, `prefix_run >= 2`, `suffix_run >= 2`, or internal quad).
const META_FLAGS: u16 = 0xE000;
const META_LIT: u16 = 0x2000;
const META_COMPLEX: u16 = 0x8000;

/// Single-word RLE1 count-byte replacement.
///
/// In bzip2 RLE1, raw bytes `b, b, b, b, count` emit `b, b, b, b` verbatim followed by `count`
/// copies of `b`. Therefore the ONLY raw byte that changes between raw and expanded output is
/// the single `count` byte, which always resides at byte offset `off` inside one single word
/// `code_idx` of the tour. Replacing that single byte with `count` copies of `byte` handles
/// edits spanning 1..5 words, multiple edits inside one `LONG` word, `count == 0`, `count == 255`,
/// and `count == byte` with zero cross-word state in the speller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CodeEdit {
    pub(crate) code_idx: u32,
    pub(crate) off: u32,
    pub(crate) byte: u8,
    pub(crate) count: u8,
}

pub(crate) struct DeferredTour {
    pub(crate) pages: Vec<u16>,
    pub(crate) next_page: Vec<u16>,
    pub(crate) seg_head: [u16; N_SEGS],
    pub(crate) seg_tail: [u16; N_SEGS],
    pub(crate) seg_tail_len: [u16; N_SEGS],
    pub(crate) path: [usize; N_SEGS],
    pub(crate) num_pages: usize,

    // Recycled stock dictionary vectors (swapped with Open::Kernel)
    pub(crate) inline16: Vec<[u8; INLINE]>,
    pub(crate) lens: Vec<u8>,
    pub(crate) spelling: Vec<u8>,

    // Optional SelfDesc16 recycled dictionary (active when `sd_active` is true)
    pub(crate) sd_active: bool,
    pub(crate) sd_slot16: Vec<[u8; INLINE]>,
    pub(crate) sd_long_spans: Vec<(u32, u32)>,
    pub(crate) sd_cut_long: usize,
    pub(crate) sd_total_codes: usize,

    // Exact RLE1 single-word count-byte edits and lengths
    pub(crate) edits: Vec<CodeEdit>,
    pub(crate) raw_len: usize,
    pub(crate) expanded_len: usize,
}

impl Default for DeferredTour {
    fn default() -> Self {
        Self {
            pages: Vec::new(),
            next_page: Vec::new(),
            seg_head: [NONE_PAGE; N_SEGS],
            seg_tail: [NONE_PAGE; N_SEGS],
            seg_tail_len: [0u16; N_SEGS],
            path: [0usize; N_SEGS],
            num_pages: 0,
            inline16: Vec::new(),
            lens: Vec::new(),
            spelling: Vec::new(),
            sd_active: false,
            sd_slot16: Vec::new(),
            sd_long_spans: Vec::new(),
            sd_cut_long: 256,
            sd_total_codes: 256,
            edits: Vec::new(),
            raw_len: 0,
            expanded_len: 0,
        }
    }
}

impl DeferredTour {
    #[inline(always)]
    fn word_bytes(&self, w: usize) -> &[u8] {
        if self.sd_active {
            if let Some(s) = self.sd_slot16.get(w) {
                &s[..usize::from(s[15])]
            } else {
                let (st, en) = self.sd_long_spans[w - self.sd_cut_long];
                &self.spelling[st as usize..en as usize]
            }
        } else {
            let len = self.lens[w];
            if len == LONG {
                long_word(&self.inline16[w], &self.spelling)
            } else {
                &self.inline16[w][..usize::from(len)]
            }
        }
    }
}

#[inline(always)]
fn classify_slice(s: &[u8]) -> u16 {
    let len = s.len();
    if len == 1 {
        return META_LIT | u16::from(s[0]);
    }
    if (2..=INLINE).contains(&len) && s[0] != s[1] && s[len - 2] != s[len - 1] {
        // Since s[0] != s[1] and s[len-2] != s[len-1], any 4-byte run must lie in s[1..len-1],
        // requiring len >= 6 and start index in 1..len-4.
        if len >= 6 {
            let mut i = 1;
            let stop = len - 4;
            while i < stop {
                let b = s[i];
                if b == s[i + 1] && b == s[i + 2] && b == s[i + 3] {
                    return META_COMPLEX;
                }
                i += 1;
            }
        }
        return ((len as u16) << 8) | u16::from(s[len - 1]);
    }
    META_COMPLEX
}

#[inline(never)]
pub(crate) fn build_word_meta(tour: &DeferredTour, meta: &mut Vec<u16>) {
    meta.clear();
    if tour.sd_active {
        let total = tour.sd_total_codes;
        meta.reserve(total.saturating_sub(meta.capacity()));
        let cut = tour.sd_cut_long;
        debug_assert_eq!(tour.sd_slot16.len(), cut);
        for (b, _) in tour.sd_slot16[..256.min(cut)].iter().enumerate() {
            meta.push(META_LIT | (b as u16));
        }
        for s in &tour.sd_slot16[256.min(cut)..] {
            let len = usize::from(s[15]);
            meta.push(classify_slice(&s[..len]));
        }
        meta.resize(total, META_COMPLEX);
    } else {
        let total = tour.lens.len();
        meta.reserve(total.saturating_sub(meta.capacity()));
        let lit_n = 256.min(total);
        for b in 0..lit_n {
            meta.push(META_LIT | (b as u16));
        }
        for w in lit_n..total {
            let len = tour.lens[w];
            if len == LONG {
                meta.push(META_COMPLEX);
            } else {
                meta.push(classify_slice(&tour.inline16[w][..usize::from(len)]));
            }
        }
    }
}

#[inline(always)]
fn trace_cycle(follower: &[usize; N_SEGS]) -> Option<[usize; N_SEGS]> {
    let mut path = [0usize; N_SEGS];
    let mut visited = [false; N_SEGS];
    let mut part = 0usize;
    for x in &mut path {
        if *visited.get(part)? {
            return None;
        }
        visited[part] = true;
        *x = part;
        part = follower[part];
    }
    (part == 0).then_some(path)
}

/// Phase 1: 96-segment 8-lane chase writing native `u16` quanta straight into recycled
/// `tour.pages: Vec<u16>`. Restores all sentinel links before returning.
#[inline(never)]
pub(crate) fn run_u16_pages(
    links: &mut [u32],
    root: u32,
    bits: u32,
    num_codes: usize,
    tour: &mut DeferredTour,
) -> bool {
    let m = links.len();
    if !(N_SEGS..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
        return false;
    }
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    if num_codes > stop as usize || m > (1usize << bits) {
        return false;
    }
    let max_pages = m / PAGE_CODES + N_SEGS + 2;
    if max_pages >= usize::from(NONE_PAGE) {
        return false;
    }
    let need_u16 = max_pages * PAGE_CODES;
    if tour.pages.len() < need_u16 {
        tour.pages.resize(need_u16, 0);
    }
    tour.next_page.clear();
    tour.seg_head = [NONE_PAGE; N_SEGS];
    tour.seg_tail = [NONE_PAGE; N_SEGS];
    tour.seg_tail_len = [0u16; N_SEGS];

    let at: [usize; N_SEGS] = std::array::from_fn(|i| (root as usize + i * m / N_SEGS) % m);
    let initial: [u32; N_SEGS] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });

    let res = run_u16_pages_inner(
        links,
        &initial,
        root,
        bits,
        stop,
        max_pages,
        &mut tour.pages,
        &mut tour.next_page,
        &mut tour.seg_head,
        &mut tour.seg_tail,
        &mut tour.seg_tail_len,
    );

    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }

    let Some((path, num_pages)) = res else {
        return false;
    };
    tour.path = path;
    tour.num_pages = num_pages;
    true
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_u16_pages_inner(
    links: &[u32],
    initial: &[u32; N_SEGS],
    root: u32,
    bits: u32,
    stop: u32,
    max_pages: usize,
    pages: &mut [u16],
    next_page: &mut Vec<u16>,
    seg_head: &mut [u16; N_SEGS],
    seg_tail: &mut [u16; N_SEGS],
    seg_tail_len: &mut [u16; N_SEGS],
) -> Option<([usize; N_SEGS], usize)> {
    let mask = (1u32 << bits) - 1;
    let m = links.len();
    let mut follower = [N_SEGS; N_SEGS];
    let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
    let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; LANES];
    let mut next = LANES;
    let mut complete = 0usize;
    let mut taken = 0usize;
    let mut num_pages = 0usize;

    while complete < N_SEGS {
        #[allow(clippy::needless_range_loop)]
        for step in 0..QUANTUM {
            for lane in 0..LANES {
                let x = state[lane];
                batch[lane][step] = (x >> bits) as u16;
                state[lane] = *links.get((x & mask) as usize)?;
            }
        }
        for lane in 0..LANES {
            let part = owner[lane];
            if part == N_SEGS {
                continue;
            }
            let done = (state[lane] >> bits) == stop;
            let len = if done {
                batch[lane]
                    .iter()
                    .position(|&x| x == stop as u16)
                    .unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            taken += len;
            if taken > m || len == 0 {
                return None;
            }
            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                if num_pages >= max_pages {
                    return None;
                }
                let p = num_pages as u16;
                num_pages += 1;
                next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    seg_head[part] = p;
                } else {
                    next_page[usize::from(tpage)] = p;
                }
                seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = usize::from(tpage) * PAGE_CODES + tlen;
            if len == QUANTUM {
                pages[base..base + QUANTUM].copy_from_slice(&batch[lane]);
            } else {
                pages[base..base + len].copy_from_slice(&batch[lane][..len]);
            }
            seg_tail_len[part] = (tlen + len) as u16;

            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N_SEGS).div_ceil(m);
                if id >= N_SEGS || id * m / N_SEGS != offset {
                    return None;
                }
                follower[part] = id;
                complete += 1;
                if next < N_SEGS {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    next += 1;
                } else {
                    owner[lane] = N_SEGS;
                }
            }
        }
    }
    if taken != m {
        return None;
    }
    let path = trace_cycle(&follower)?;
    Some((path, num_pages))
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn step_word_slow(
    tour: &DeferredTour,
    w: usize,
    code_idx: u32,
    raw_len: &mut usize,
    delta: &mut isize,
    prev_byte: &mut u8,
    prev_run: &mut u8,
    edits: &mut Vec<CodeEdit>,
) {
    let bytes = tour.word_bytes(w);
    *raw_len += bytes.len();
    let mut pb = *prev_byte;
    let mut pr = *prev_run;
    for (off, &b) in bytes.iter().enumerate() {
        if pr == 4 {
            edits.push(CodeEdit {
                code_idx,
                off: off as u32,
                byte: pb,
                count: b,
            });
            *delta += isize::from(b) - 1;
            pr = 0;
        } else if pr > 0 && b == pb {
            pr += 1;
        } else {
            pb = b;
            pr = 1;
        }
    }
    *prev_byte = pb;
    *prev_run = pr;
}

/// Optional census counters (compiled in only under `--cfg census_monoid`).
#[derive(Default, Debug)]
#[allow(dead_code)]
pub(crate) struct MonoidStats {
    pub(crate) fast4_codes: usize,
    pub(crate) inert1_codes: usize,
    pub(crate) lit1_codes: usize,
    pub(crate) slow_codes: usize,
}

/// Project exact raw length, exact RLE1-expanded length, and exact single-word count-byte
/// edits directly from the native `u16` tour pages and sealed dictionary.
///
/// Returns `Some(expanded_len)` when the single cycle spells exactly `n` raw bytes and ends
/// cleanly (no dangling terminal quartet). Returns `None` on short cycles (`raw_len != n`)
/// or dangling terminal quartets (`prev_run == 4`) so the caller falls back cleanly to
/// ordinary spelling + `rle::plan`.
#[inline(never)]
pub(crate) fn monoid_project(
    tour: &mut DeferredTour,
    n: usize,
    meta: &mut Vec<u16>,
) -> Option<(usize, MonoidStats)> {
    build_word_meta(tour, meta);
    let mut edits = std::mem::take(&mut tour.edits);
    edits.clear();

    let mut raw_len = 0usize;
    let mut delta = 0isize;
    let mut prev_byte = 0u8;
    let mut prev_run = 0u8;
    let mut code_idx = 0u32;
    #[allow(unused_mut)]
    let mut stats = MonoidStats::default();

    let meta_slice: &[u16] = meta;
    let tour_ref: &DeferredTour = &*tour;
    let pages: &[u16] = &tour_ref.pages;

    for &seg in &tour_ref.path {
        let mut p = tour_ref.seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == tour_ref.seg_tail[seg] {
                usize::from(tour_ref.seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let base = usize::from(p) * PAGE_CODES;
            let slice = &pages[base..base + cnt];
            let mut chunks = slice.chunks_exact(4);
            for chunk in &mut chunks {
                let c0 = usize::from(chunk[0]);
                let c1 = usize::from(chunk[1]);
                let c2 = usize::from(chunk[2]);
                let c3 = usize::from(chunk[3]);
                let m0 = meta_slice[c0];
                let m1 = meta_slice[c1];
                let m2 = meta_slice[c2];
                let m3 = meta_slice[c3];
                if prev_run <= 2 && ((m0 | m1 | m2 | m3) & META_FLAGS) == 0 {
                    raw_len += ((m0 >> 8) + (m1 >> 8) + (m2 >> 8) + (m3 >> 8)) as usize;
                    prev_byte = (m3 & 0xFF) as u8;
                    prev_run = 1;
                    code_idx += 4;
                    #[cfg(census_monoid)]
                    {
                        stats.fast4_codes += 4;
                    }
                } else {
                    for &cw in chunk {
                        let w = usize::from(cw);
                        let mw = meta_slice[w];
                        if prev_run <= 2 && (mw & META_FLAGS) == 0 {
                            raw_len += (mw >> 8) as usize;
                            prev_byte = (mw & 0xFF) as u8;
                            prev_run = 1;
                            #[cfg(census_monoid)]
                            {
                                stats.inert1_codes += 1;
                            }
                        } else if prev_run <= 2 && (mw & META_FLAGS) == META_LIT {
                            let b = (mw & 0xFF) as u8;
                            raw_len += 1;
                            if prev_run > 0 && b == prev_byte {
                                prev_run += 1;
                            } else {
                                prev_byte = b;
                                prev_run = 1;
                            }
                            #[cfg(census_monoid)]
                            {
                                stats.lit1_codes += 1;
                            }
                        } else {
                            step_word_slow(
                                tour_ref,
                                w,
                                code_idx,
                                &mut raw_len,
                                &mut delta,
                                &mut prev_byte,
                                &mut prev_run,
                                &mut edits,
                            );
                            #[cfg(census_monoid)]
                            {
                                stats.slow_codes += 1;
                            }
                        }
                        code_idx += 1;
                    }
                }
            }
            for &cw in chunks.remainder() {
                let w = usize::from(cw);
                let mw = meta_slice[w];
                if prev_run <= 2 && (mw & META_FLAGS) == 0 {
                    raw_len += (mw >> 8) as usize;
                    prev_byte = (mw & 0xFF) as u8;
                    prev_run = 1;
                    #[cfg(census_monoid)]
                    {
                        stats.inert1_codes += 1;
                    }
                } else if prev_run <= 2 && (mw & META_FLAGS) == META_LIT {
                    let b = (mw & 0xFF) as u8;
                    raw_len += 1;
                    if prev_run > 0 && b == prev_byte {
                        prev_run += 1;
                    } else {
                        prev_byte = b;
                        prev_run = 1;
                    }
                    #[cfg(census_monoid)]
                    {
                        stats.lit1_codes += 1;
                    }
                } else {
                    step_word_slow(
                        tour_ref,
                        w,
                        code_idx,
                        &mut raw_len,
                        &mut delta,
                        &mut prev_byte,
                        &mut prev_run,
                        &mut edits,
                    );
                    #[cfg(census_monoid)]
                    {
                        stats.slow_codes += 1;
                    }
                }
                code_idx += 1;
            }
            p = tour_ref.next_page[usize::from(p)];
        }
    }

    tour.edits = edits;
    if raw_len != n || prev_run == 4 {
        return None;
    }
    let expanded = raw_len.checked_add_signed(delta)?;
    tour.raw_len = raw_len;
    tour.expanded_len = expanded;
    Some((expanded, stats))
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

/// Exact bounds-checked speller for any clean code slice (used for final `< 4112` B tail of
/// `dst` and clean sub-slices inside edit-containing pages).
#[inline(always)]
fn spell_clean_exact(tour: &DeferredTour, codes: &[u16], mut d: usize, dst: &mut [u8]) -> Option<usize> {
    if tour.sd_active {
        let slot16 = &tour.sd_slot16;
        let long_spans = &tour.sd_long_spans;
        let cut_long = tour.sd_cut_long;
        let long = &tour.spelling;
        for &cw in codes {
            let w = usize::from(cw);
            if let Some(s) = slot16.get(w) {
                let len = usize::from(s[15]);
                dst.get_mut(d..d + len)?.copy_from_slice(&s[..len]);
                d += len;
            } else {
                let (st, en) = long_spans[w - cut_long];
                let val = &long[st as usize..en as usize];
                let end = d + val.len();
                copy_long_fast(dst.get_mut(d..end)?, val);
                d = end;
            }
        }
    } else {
        let slots = &tour.inline16;
        let widths = &tour.lens;
        let long = &tour.spelling;
        for &cw in codes {
            let w = usize::from(cw);
            let len = widths[w];
            if len == LONG {
                let val = long_word(&slots[w], long);
                let end = d + val.len();
                copy_long_fast(dst.get_mut(d..end)?, val);
                d = end;
            } else {
                let l = usize::from(len);
                dst.get_mut(d..d + l)?.copy_from_slice(&slots[w][..l]);
                d += l;
            }
        }
    }
    Some(d)
}

const WIN_LEN: usize = 4096 + INLINE;

/// Single-`movups` zero-bounds-check `SelfDesc16` speller directly into `dst` for a clean
/// `<= 256`-code page where `d + WIN_LEN <= dst.len()`.
#[inline(never)]
fn spell_clean_page_sd_movups(
    tour: &DeferredTour,
    codes: &[u16],
    mut d: usize,
    dst: &mut [u8],
) -> Option<usize> {
    debug_assert!(codes.len() <= PAGE_CODES);
    debug_assert!(d + WIN_LEN <= dst.len());
    let slot16: &[[u8; INLINE]] = &tour.sd_slot16;
    let long_spans: &[(u32, u32)] = &tour.sd_long_spans;
    let cut_long = tour.sd_cut_long;
    let long: &[u8] = &tour.spelling;
    let limit = dst.len();

    let mut win: &mut [u8; WIN_LEN] = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
    let mut off = 0usize;
    for (wi, &cw) in codes.iter().enumerate() {
        let w = usize::from(cw);
        if let Some(s) = slot16.get(w) {
            let o = off & 4095;
            win[o..o + INLINE].copy_from_slice(s);
            off += usize::from(s[15]);
        } else {
            d += off;
            let (st, en) = long_spans[w - cut_long];
            let val = &long[st as usize..en as usize];
            let end = d + val.len();
            if end > limit {
                return None;
            }
            copy_long_fast(&mut dst[d..end], val);
            d = end;
            if d + WIN_LEN <= limit {
                win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
                off = 0;
            } else {
                return spell_clean_exact(tour, &codes[wi + 1..], d, dst);
            }
        }
    }
    Some(d + off)
}

/// Hoisted 16-byte-copy stock `inline16` speller directly into `dst` for a clean `<= 256`-code
/// page where `d + codes.len() * INLINE <= dst.len()`.
#[inline(never)]
fn spell_clean_page_inline16(
    tour: &DeferredTour,
    codes: &[u16],
    mut d: usize,
    dst: &mut [u8],
) -> Option<usize> {
    let slots: &[[u8; INLINE]] = &tour.inline16;
    let widths: &[u8] = &tour.lens;
    let long: &[u8] = &tour.spelling;
    let limit = dst.len();
    for (wi, &cw) in codes.iter().enumerate() {
        let w = usize::from(cw);
        let len = widths[w];
        if len == LONG {
            let val = long_word(&slots[w], long);
            let end = d + val.len();
            if end > limit {
                return None;
            }
            copy_long_fast(&mut dst[d..end], val);
            d = end;
            if d + (codes.len() - wi - 1) * INLINE > limit {
                return spell_clean_exact(tour, &codes[wi + 1..], d, dst);
            }
        } else {
            dst[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        }
    }
    Some(d)
}

/// Spell `tour` ONCE directly into final disjoint destination `dst`, applying exact
/// single-word RLE1 count-byte replacements and computing 32 KiB L1-hot tiled CRC32.
#[inline(never)]
pub(crate) fn spell_direct_dst(tour: &DeferredTour, dst: &mut [u8], k: Kernels) -> Option<u32> {
    if dst.len() != tour.expanded_len {
        return None;
    }
    let pages: &[u16] = &tour.pages;
    let edits: &[CodeEdit] = &tour.edits;
    let mut edit_i = 0usize;
    let mut next_edit = edits.first().map_or(u32::MAX, |e| e.code_idx);

    let mut d = 0usize;
    let mut at = 0usize;
    let mut sum = !0u32;
    let mut code_idx = 0u32;
    let sd_active = tour.sd_active;
    let limit = dst.len();

    for &seg in &tour.path {
        let mut p = tour.seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == tour.seg_tail[seg] {
                usize::from(tour.seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let base = usize::from(p) * PAGE_CODES;
            let slice = &pages[base..base + cnt];
            let page_end_code = code_idx + cnt as u32;

            if page_end_code <= next_edit {
                // Fast path (~94% of pages on Wikidata): zero edits in this entire page.
                d = if sd_active {
                    if d + WIN_LEN <= limit {
                        spell_clean_page_sd_movups(tour, slice, d, dst)?
                    } else {
                        spell_clean_exact(tour, slice, d, dst)?
                    }
                } else if d + cnt * INLINE <= limit {
                    spell_clean_page_inline16(tour, slice, d, dst)?
                } else {
                    spell_clean_exact(tour, slice, d, dst)?
                };
                code_idx = page_end_code;
            } else {
                // Page contains one or more count-byte edits.
                let mut i = 0usize;
                while i < cnt {
                    if code_idx < next_edit {
                        let span = ((next_edit - code_idx) as usize).min(cnt - i);
                        d = spell_clean_exact(tour, &slice[i..i + span], d, dst)?;
                        i += span;
                        code_idx += span as u32;
                    } else {
                        let wbytes = tour.word_bytes(usize::from(slice[i]));
                        let mut pos = 0usize;
                        while edit_i < edits.len() && edits[edit_i].code_idx == code_idx {
                            let e = edits[edit_i];
                            let off = e.off as usize;
                            let lit = wbytes.get(pos..off)?;
                            if !lit.is_empty() {
                                dst.get_mut(d..d + lit.len())?.copy_from_slice(lit);
                                d += lit.len();
                            }
                            let rep = usize::from(e.count);
                            if rep > 0 {
                                dst.get_mut(d..d + rep)?.fill(e.byte);
                                d += rep;
                            }
                            pos = off + 1;
                            edit_i += 1;
                        }
                        let tail = wbytes.get(pos..)?;
                        if !tail.is_empty() {
                            dst.get_mut(d..d + tail.len())?.copy_from_slice(tail);
                            d += tail.len();
                        }
                        next_edit = edits.get(edit_i).map_or(u32::MAX, |e| e.code_idx);
                        i += 1;
                        code_idx += 1;
                    }
                }
            }

            // L1-hot 32 KiB tiled CRC32 on newly spelled `dst`.
            if d - at >= CRC_TILE {
                let tiled = d / CRC_TILE * CRC_TILE;
                sum = crc::update_with(sum, &dst[at..tiled], k);
                at = tiled;
            }
            p = tour.next_page[usize::from(p)];
        }
    }

    if d != limit || edit_i != edits.len() {
        return None;
    }
    Some(!crc::update_with(sum, &dst[at..], k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rle;

    /// Build a synthetic `DeferredTour` (either stock `inline16` or `SelfDesc16`) from an
    /// explicit list of words and verify `monoid_project` + `spell_direct_dst` against
    /// `rle::unrle_scalar` and `crc::crc32`.
    fn verify_partition(words: &[&[u8]], sd_active: bool) {
        let mut raw = Vec::new();
        for w in words {
            raw.extend_from_slice(w);
        }
        let n = raw.len();

        let mut tour = DeferredTour::default();
        tour.sd_active = sd_active;
        if sd_active {
            tour.sd_slot16 = vec![[0u8; INLINE]; 256];
            for b in 0..256 {
                tour.sd_slot16[b][0] = b as u8;
                tour.sd_slot16[b][15] = 1;
            }
            let mut short_words: Vec<[u8; INLINE]> = Vec::new();
            let mut long_words: Vec<(u32, u32)> = Vec::new();
            let mut tmp_codes: Vec<(bool, usize)> = Vec::with_capacity(words.len());
            for w in words {
                if w.len() == 1 {
                    tmp_codes.push((false, usize::from(w[0])));
                } else if w.len() < INLINE {
                    let mut arr = [0u8; INLINE];
                    arr[..w.len()].copy_from_slice(w);
                    arr[15] = w.len() as u8;
                    let idx = 256 + short_words.len();
                    short_words.push(arr);
                    tmp_codes.push((false, idx));
                } else {
                    let st = tour.spelling.len() as u32;
                    tour.spelling.extend_from_slice(w);
                    let en = tour.spelling.len() as u32;
                    let idx = long_words.len();
                    long_words.push((st, en));
                    tmp_codes.push((true, idx));
                }
            }
            tour.sd_slot16.extend(short_words);
            tour.sd_cut_long = tour.sd_slot16.len();
            tour.sd_long_spans = long_words;
            tour.sd_total_codes = tour.sd_cut_long + tour.sd_long_spans.len();
            let codes: Vec<u16> = tmp_codes
                .into_iter()
                .map(|(is_long, idx)| {
                    if is_long {
                        (tour.sd_cut_long + idx) as u16
                    } else {
                        idx as u16
                    }
                })
                .collect();
            pack_codes_into_tour(&mut tour, &codes);
        } else {
            tour.inline16 = vec![[0u8; INLINE]; 256];
            tour.lens = vec![1u8; 256];
            for b in 0..256 {
                tour.inline16[b][0] = b as u8;
            }
            let mut codes = Vec::with_capacity(words.len());
            for w in words {
                if w.len() == 1 {
                    codes.push(u16::from(w[0]));
                } else if w.len() <= INLINE {
                    let mut arr = [0u8; INLINE];
                    arr[..w.len()].copy_from_slice(w);
                    let idx = tour.lens.len() as u16;
                    tour.inline16.push(arr);
                    tour.lens.push(w.len() as u8);
                    codes.push(idx);
                } else {
                    let st = tour.spelling.len() as u32;
                    tour.spelling.extend_from_slice(w);
                    let en = tour.spelling.len() as u32;
                    let idx = tour.lens.len() as u16;
                    tour.inline16.push(crate::open::long_slot(st, en));
                    tour.lens.push(LONG);
                    codes.push(idx);
                }
            }
            pack_codes_into_tour(&mut tour, &codes);
        }

        let mut want = Vec::new();
        let oracle = rle::unrle_scalar(&raw, &mut want, 0);
        let mut meta = Vec::new();
        let proj = monoid_project(&mut tour, n, &mut meta);

        match (&oracle, &proj) {
            (Ok(()), Some((exp_len, _))) => {
                let exp_len = *exp_len;
                assert_eq!(exp_len, want.len(), "expanded len mismatch on {words:?}");
                for k in [Kernels::scalar(), Kernels::detect()] {
                    let mut dst = vec![0xAAu8; exp_len];
                    let got_crc =
                        spell_direct_dst(&tour, &mut dst, k).expect("spell_direct_dst must succeed");
                    assert_eq!(dst, want, "byte mismatch on {words:?}");
                    assert_eq!(
                        got_crc,
                        crc::crc32(&want, Kernels::scalar()),
                        "CRC mismatch on {words:?}"
                    );
                }
            }
            (Err(crate::ErrorKind::RunUnfinished), None) => {}
            _ => panic!("projection mismatch on {words:?}: oracle={oracle:?} proj={proj:?}"),
        }
    }

    fn pack_codes_into_tour(tour: &mut DeferredTour, codes: &[u16]) {
        tour.seg_head = [NONE_PAGE; N_SEGS];
        tour.seg_tail = [NONE_PAGE; N_SEGS];
        tour.seg_tail_len = [0u16; N_SEGS];
        tour.path = std::array::from_fn(|i| i);
        tour.next_page.clear();
        tour.pages.clear();
        let mut p = 0u16;
        for chunk in codes.chunks(PAGE_CODES) {
            let mut buf = [0u16; PAGE_CODES];
            buf[..chunk.len()].copy_from_slice(chunk);
            tour.pages.extend_from_slice(&buf);
            tour.next_page.push(NONE_PAGE);
            if p == 0 {
                tour.seg_head[0] = 0;
            } else {
                tour.next_page[usize::from(p - 1)] = p;
            }
            tour.seg_tail[0] = p;
            tour.seg_tail_len[0] = chunk.len() as u16;
            p += 1;
        }
        tour.num_pages = usize::from(p);
    }

    #[test]
    fn exhaustive_binary_word_partitions_up_to_13() {
        for n in 1..=13 {
            for bits in 0..(1usize << n) {
                let raw: Vec<u8> = (0..n).map(|j| ((bits >> j) & 1) as u8).collect();
                // 1) All single-byte words (maximum cross-word seams)
                let singles: Vec<&[u8]> = (0..n).map(|j| &raw[j..j + 1]).collect();
                verify_partition(&singles, true);
                verify_partition(&singles, false);
                // 2) Single whole word
                verify_partition(&[&raw[..]], true);
                verify_partition(&[&raw[..]], false);
                // 3) Every 2-way split and 3-way stride split
                if n <= 10 {
                    for cut in 1..n {
                        verify_partition(&[&raw[..cut], &raw[cut..]], true);
                    }
                } else {
                    let a = n / 3;
                    let b = (2 * n) / 3;
                    verify_partition(&[&raw[..a], &raw[a..b], &raw[b..]], true);
                    verify_partition(&[&raw[..a], &raw[a..b], &raw[b..]], false);
                }
            }
        }
    }

    #[test]
    fn adversarial_rle1_seams_long_words_and_tail_boundary() {
        // Count == 0, count == 255, count == byte, 5-word spanning quartet, multi-edit LONG word,
        // and >40 KiB output crossing both CRC_TILE (32 KiB) and WIN_LEN (4112 B) tail boundary.
        let long_multi: Vec<u8> = [
            b"prefix".as_slice(),
            &[b'A', b'A', b'A', b'A', 0],
            &[b'B', b'B', b'B', b'B', 255],
            &[b'C', b'C', b'C', b'C', b'C', b'C', b'C', b'C', 3],
            b"tail_long_word_over_16_bytes",
        ]
        .concat();
        let inert_chunk = b"abcdefghij";
        let mut words: Vec<&[u8]> = Vec::new();
        for _ in 0..4000 {
            words.push(inert_chunk);
        }
        // 5-word spanning edit: 4 singles + count in next multi-byte word
        words.extend([&b"Z"[..], &b"Z"[..], &b"Z"[..], &b"Z"[..], b"\x07rest"]);
        words.push(&long_multi[..]);
        // Edit right inside the final < 4112 B tail of dst
        for _ in 0..100 {
            words.push(b"xyzwv");
        }
        words.extend([&b"Q"[..], &b"Q"[..], &b"Q"[..], &b"Q"[..], b"\x00end"]);
        verify_partition(&words, true);
        verify_partition(&words, false);

        // Short-cycle rejection check: pass wrong expected `n`
        let mut tour = DeferredTour::default();
        tour.inline16 = vec![[0u8; INLINE]; 256];
        tour.lens = vec![1u8; 256];
        for b in 0..256 {
            tour.inline16[b][0] = b as u8;
        }
        pack_codes_into_tour(&mut tour, &[b'a' as u16, b'b' as u16]);
        let mut meta = Vec::new();
        assert!(monoid_project(&mut tour, 4, &mut meta).is_none());
    }
}
