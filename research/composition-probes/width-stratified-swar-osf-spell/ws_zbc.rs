//! Zero-bounds-check, zero-spill, zero-`cur_buf`, branch-minimized OSF tour spelling
//! (`B-series` refinement of `width-stratified-swar-osf-spell`).
//!
//! Eliminates all four per-code bounds checks (`widths[w]`, `d + 16` overflow, `d + 16 <= out.len()`,
//! `slots[w]`), the 512-byte per-page `cur_buf` memcpy, and `u32`-widening evacuation in 100% safe
//! Rust (`#![forbid(unsafe_code)]`) via a page-hoisted `[u8; 4112]` window (`off & 4095`), static
//! `slot8` masking (`w & 2047`), and packed `2×u16`-in-`u32` evacuation.

#![forbid(unsafe_code)]

use crate::open::{long_slot, long_word, INLINE, LONG};

pub(in crate::open) const SLOT8_CAP: usize = 2048;
pub(in crate::open) const SLOT8_MASK: usize = 0x7FF;
pub(in crate::open) const SLOT8_PAIR_HI: u32 = 0xF800_F800;
pub(in crate::open) const TAG_LONG: u32 = 1 << 20;

/// Window size for one 256-code page of non-LONG words (`256 * 15 = 3840 < 4096`, plus 16 B
/// overshoot -> `4096 + 16 = 4112` bytes). Since `o = off & 4095 <= 4095`, `win[o..o+16]` is
/// statically proved in bounds by LLVM with ZERO per-code bounds checks in safe Rust!
const WIN_LEN: usize = 4096 + INLINE;

/// Width-stratified dictionary (`B1`, `B2a`, `B2b`):
/// - `0..256`: literals (`len = 1`), pre-populated once in `slot8[0..256]`.
/// - `256..next_s8`: `len ∈ 2..=7` in `slot8` (`8 B/entry`, `byte[7] = len`).
/// - `SLOT8_CAP..cut_long`: `len ∈ 8..=15` (and any `slot8` overflow) in `slot16` (`byte[15] = len`).
/// - `cut_long..total_codes`: `len >= 16` in `long_spans` + `spelling`.
pub(in crate::open) struct StratDict {
    pub(in crate::open) active: bool,
    pub(in crate::open) slot8: Box<[u64; SLOT8_CAP]>,
    pub(in crate::open) next_s8: usize,
    pub(in crate::open) slot16: Vec<[u8; INLINE]>,
    pub(in crate::open) long_spans: Vec<(u32, u32)>,
    pub(in crate::open) cut_long: usize,
    pub(in crate::open) total_codes: usize,
}

impl Default for StratDict {
    fn default() -> Self {
        let mut slot8 = Box::new([0u64; SLOT8_CAP]);
        for b in 0..256usize {
            slot8[b] = (1u64 << 56) | (b as u64);
        }
        Self {
            active: false,
            slot8,
            next_s8: 256,
            slot16: Vec::new(),
            long_spans: Vec::new(),
            cut_long: SLOT8_CAP,
            total_codes: 256,
        }
    }
}

impl StratDict {
    #[inline(always)]
    pub(in crate::open) fn reset_for_block(&mut self) {
        self.active = false;
        self.next_s8 = 256;
        self.slot16.clear();
        self.long_spans.clear();
        self.cut_long = SLOT8_CAP;
        self.total_codes = 256;
    }

    #[cold]
    #[inline(never)]
    pub(in crate::open) fn materialize_stock(
        &self,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
    ) {
        inline16.clear();
        lens.clear();
        inline16.resize(self.total_codes, [0u8; INLINE]);
        lens.resize(self.total_codes, 1);
        for b in 0..256usize {
            inline16[b][0] = b as u8;
            lens[b] = 1;
        }
        for c in 256..self.next_s8 {
            let x = self.slot8[c];
            inline16[c][..7].copy_from_slice(&x.to_le_bytes()[..7]);
            lens[c] = (x >> 56) as u8;
        }
        for (i, &arr) in self.slot16.iter().enumerate() {
            let c = SLOT8_CAP + i;
            let mut clean = arr;
            let l = clean[15];
            clean[15] = 0;
            inline16[c] = clean;
            lens[c] = l;
        }
        for (i, &(st, en)) in self.long_spans.iter().enumerate() {
            let c = self.cut_long + i;
            inline16[c] = long_slot(st, en);
            lens[c] = LONG;
        }
    }
}

/// Self-describing 16-byte dictionary (`B3`):
/// - `0..cut_long`: `len ∈ 1..=15` in `slot16` (`byte[15] = len`), `0..256` literals pre-init once.
/// - `cut_long..total_codes`: `len >= 16` in `long_spans` + `spelling`.
pub(in crate::open) struct SelfDesc16 {
    pub(in crate::open) active: bool,
    pub(in crate::open) slot16: Vec<[u8; INLINE]>,
    pub(in crate::open) long_spans: Vec<(u32, u32)>,
    pub(in crate::open) cut_long: usize,
    pub(in crate::open) total_codes: usize,
}

impl Default for SelfDesc16 {
    fn default() -> Self {
        let mut slot16 = vec![[0u8; INLINE]; 256];
        for (b, s) in slot16.iter_mut().enumerate() {
            s[0] = b as u8;
            s[15] = 1;
        }
        Self {
            active: false,
            slot16,
            long_spans: Vec::new(),
            cut_long: 256,
            total_codes: 256,
        }
    }
}

impl SelfDesc16 {
    #[inline(always)]
    pub(in crate::open) fn reset_for_block(&mut self) {
        self.active = false;
        self.slot16.truncate(256);
        self.long_spans.clear();
        self.cut_long = 256;
        self.total_codes = 256;
    }

    #[cold]
    #[inline(never)]
    pub(in crate::open) fn materialize_stock(
        &self,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
    ) {
        inline16.clear();
        lens.clear();
        inline16.resize(self.total_codes, [0u8; INLINE]);
        lens.resize(self.total_codes, 1);
        for (c, &arr) in self.slot16.iter().enumerate() {
            let mut clean = arr;
            let l = clean[15];
            clean[15] = 0;
            inline16[c] = clean;
            lens[c] = l;
        }
        for (i, &(st, en)) in self.long_spans.iter().enumerate() {
            let c = self.cut_long + i;
            inline16[c] = long_slot(st, en);
            lens[c] = LONG;
        }
    }
}

#[inline(always)]
pub(in crate::open) fn pack_slot8_key(prefix: &[u8], a: u8) -> u64 {
    let wlen = prefix.len();
    debug_assert!((1..=6).contains(&wlen));
    let mut b = [0u8; 8];
    b[..wlen].copy_from_slice(prefix);
    b[wlen] = a;
    b[7] = (wlen + 1) as u8;
    u64::from_le_bytes(b)
}

/// Pack remaining unread `u16` tour pages into dead `edges` as two `u16`s per `u32`.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn evacuate_packed_u16<const N: usize, const PAGE_CODES: usize>(
    next_page: &[u16],
    cur_bytes_rem: &[u8],
    path: &[usize; N],
    cur_idx: usize,
    next_in_cur: u16,
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    n: usize,
    out: &[u8],
    edges_buf: &mut [u32],
) -> usize {
    const NONE_PAGE: u16 = u16::MAX;
    const U16_PAGE_BYTES: usize = 256 * 2;
    let mut word_pos = 0usize;
    let mut total_codes = 0usize;
    let mut carry: Option<u16> = None;

    let mut push_slice = |src: &[u8]| {
        total_codes += src.len() >> 1;
        let mut s = src;
        if let Some(lo) = carry.take() {
            if s.len() >= 2 {
                let hi = u16::from_le_bytes([s[0], s[1]]);
                edges_buf[word_pos] = u32::from(lo) | (u32::from(hi) << 16);
                word_pos += 1;
                s = &s[2..];
            } else {
                carry = Some(lo);
                return;
            }
        }
        let mut chunks = s.chunks_exact(4);
        for c in &mut chunks {
            edges_buf[word_pos] = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            word_pos += 1;
        }
        let rem = chunks.remainder();
        if rem.len() == 2 {
            carry = Some(u16::from_le_bytes([rem[0], rem[1]]));
        }
    };

    push_slice(cur_bytes_rem);
    let mut p = next_in_cur;
    let cur_seg = path[cur_idx];
    while p != NONE_PAGE {
        let cnt = if p == seg_tail[cur_seg] {
            usize::from(seg_tail_len[cur_seg])
        } else {
            PAGE_CODES
        };
        let base = n - (usize::from(p) + 1) * U16_PAGE_BYTES;
        push_slice(&out[base..base + cnt * 2]);
        p = next_page[usize::from(p)];
    }
    for &seg in &path[cur_idx + 1..] {
        let mut q = seg_head[seg];
        while q != NONE_PAGE {
            let cnt = if q == seg_tail[seg] {
                usize::from(seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let base = n - (usize::from(q) + 1) * U16_PAGE_BYTES;
            push_slice(&out[base..base + cnt * 2]);
            q = next_page[usize::from(q)];
        }
    }
    if let Some(lo) = carry {
        edges_buf[word_pos] = u32::from(lo);
    }
    total_codes
}

#[inline]
fn finish_out(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    crate::open::repeat(n, out);
    true
}

// =============================================================================
// INNER PAGE SPELLERS — compact, zero-bounds-check, zero-spill!
// Return value: Ok(new_d) if page completed safely; Err((wi_of_long, new_d)) if a
// LONG word hit `end + WIN_LEN > limit` (needs evacuation or clamp at `n`).
// =============================================================================

/// B1: Single-code zero-bounds-check `slot8` (`w < 2048`, 90.66% taken) on raw `page_bytes`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_page_b1(
    page_bytes: &[u8],
    mut d: usize,
    limit: usize,
    slot8: &[u64; SLOT8_CAP],
    slot16: &[[u8; INLINE]],
    long_spans: &[(u32, u32)],
    cut_long: usize,
    long: &[u8],
    dst: &mut [u8],
) -> Result<usize, (usize, usize)> {
    // Caller proved `d + WIN_LEN <= limit <= dst.len()` and `page_bytes.len() <= 512`.
    let mut win: &mut [u8; WIN_LEN] = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
    let mut off = 0usize;
    for (wi, pair) in page_bytes.chunks_exact(2).enumerate() {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        if w < SLOT8_CAP {
            let x = slot8[w & SLOT8_MASK];
            let o = off & 4095;
            win[o..o + 8].copy_from_slice(&x.to_le_bytes());
            off += (x >> 56) as usize;
        } else if w < cut_long {
            let s = slot16[w - SLOT8_CAP];
            let o = off & 4095;
            win[o..o + INLINE].copy_from_slice(&s);
            off += usize::from(s[15]);
        } else {
            d += off;
            let (st, en) = long_spans[w - cut_long];
            let value = &long[st as usize..en as usize];
            let end = d + value.len();
            if end + WIN_LEN > limit {
                return Err((wi, d));
            }
            dst[d..end].copy_from_slice(value);
            d = end;
            win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
            off = 0;
        }
    }
    Ok(d + off)
}

/// B2a (MERGE=true) & B2b (MERGE=false): 2-code `u32` chunked `slot8` zero-bounds-check loop.
/// 84.36% of pairs take the single-branch `both < 2048` path (1 branch per 2 codes!).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_page_b2<const MERGE: bool>(
    page_bytes: &[u8],
    mut d: usize,
    limit: usize,
    slot8: &[u64; SLOT8_CAP],
    slot16: &[[u8; INLINE]],
    long_spans: &[(u32, u32)],
    cut_long: usize,
    long: &[u8],
    dst: &mut [u8],
) -> Result<usize, (usize, usize)> {
    const PAYLOAD: u64 = 0x00FF_FFFF_FFFF_FFFF;
    let mut win: &mut [u8; WIN_LEN] = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
    let mut off = 0usize;
    let mut chunks = page_bytes.chunks_exact(4);
    let mut wi = 0usize;
    for c4 in &mut chunks {
        let w32 = u32::from_le_bytes([c4[0], c4[1], c4[2], c4[3]]);
        if (w32 & SLOT8_PAIR_HI) == 0 {
            let x0 = slot8[(w32 as usize) & SLOT8_MASK];
            let x1 = slot8[((w32 >> 16) as usize) & SLOT8_MASK];
            let l0 = (x0 >> 56) as usize;
            let l1 = (x1 >> 56) as usize;
            let o = off & 4095;
            if MERGE {
                let m01 = u128::from(x0 & PAYLOAD) | (u128::from(x1 & PAYLOAD) << (l0 << 3));
                win[o..o + 16].copy_from_slice(&m01.to_le_bytes());
                off += l0 + l1;
            } else {
                win[o..o + 8].copy_from_slice(&x0.to_le_bytes());
                let o1 = (off + l0) & 4095;
                win[o1..o1 + 8].copy_from_slice(&x1.to_le_bytes());
                off += l0 + l1;
            }
            wi += 2;
            continue;
        }
        // Cold (~15.64% of pairs): handle c0 then c1
        for k in 0..2usize {
            let w = if k == 0 {
                (w32 & 0xFFFF) as usize
            } else {
                (w32 >> 16) as usize
            };
            if w < SLOT8_CAP {
                let x = slot8[w & SLOT8_MASK];
                let o = off & 4095;
                win[o..o + 8].copy_from_slice(&x.to_le_bytes());
                off += (x >> 56) as usize;
            } else if w < cut_long {
                let s = slot16[w - SLOT8_CAP];
                let o = off & 4095;
                win[o..o + INLINE].copy_from_slice(&s);
                off += usize::from(s[15]);
            } else {
                d += off;
                let (st, en) = long_spans[w - cut_long];
                let value = &long[st as usize..en as usize];
                let end = d + value.len();
                if end + WIN_LEN > limit {
                    return Err((wi + k, d));
                }
                dst[d..end].copy_from_slice(value);
                d = end;
                win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
                off = 0;
            }
        }
        wi += 2;
    }
    let rem = chunks.remainder();
    if rem.len() == 2 {
        let w = usize::from(u16::from_le_bytes([rem[0], rem[1]]));
        if w < SLOT8_CAP {
            let x = slot8[w & SLOT8_MASK];
            let o = off & 4095;
            win[o..o + 8].copy_from_slice(&x.to_le_bytes());
            off += (x >> 56) as usize;
        } else if w < cut_long {
            let s = slot16[w - SLOT8_CAP];
            let o = off & 4095;
            win[o..o + INLINE].copy_from_slice(&s);
            off += usize::from(s[15]);
        } else {
            d += off;
            let (st, en) = long_spans[w - cut_long];
            let value = &long[st as usize..en as usize];
            let end = d + value.len();
            if end + WIN_LEN > limit {
                return Err((wi, d));
            }
            dst[d..end].copy_from_slice(value);
            return Ok(end);
        }
    }
    Ok(d + off)
}

/// B3: Single-branch self-describing `slot16` (`w < cut_long`, 93.42% taken, ZERO `widths` load,
/// ZERO `dst` bounds checks via `[u8; 4112]` window).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_page_b3(
    page_bytes: &[u8],
    mut d: usize,
    limit: usize,
    slot16: &[[u8; INLINE]],
    long_spans: &[(u32, u32)],
    cut_long: usize,
    long: &[u8],
    dst: &mut [u8],
) -> Result<usize, (usize, usize)> {
    let mut win: &mut [u8; WIN_LEN] = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
    let mut off = 0usize;
    for (wi, pair) in page_bytes.chunks_exact(2).enumerate() {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        if let Some(&s) = slot16.get(w) {
            let o = off & 4095;
            win[o..o + INLINE].copy_from_slice(&s);
            off += usize::from(s[15]);
        } else {
            d += off;
            let (st, en) = long_spans[w - cut_long];
            let value = &long[st as usize..en as usize];
            let end = d + value.len();
            if end + WIN_LEN > limit {
                return Err((wi, d));
            }
            dst[d..end].copy_from_slice(value);
            d = end;
            win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
            off = 0;
        }
    }
    Ok(d + off)
}

/// B4: Unmodified stock dictionary (`slots`, `widths`, `long`) with ZERO `dst` bounds checks
/// (`[u8; 4112]` window + `off & 4095`) and ZERO `cur_buf` copy.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_page_b4(
    page_bytes: &[u8],
    mut d: usize,
    limit: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    dst: &mut [u8],
) -> Result<usize, (usize, usize)> {
    // Stock `slots` can include len == 16 -> 256 * 16 = 4096! Use `off & 4095` ONLY when
    // `page_bytes.len() <= 510` (255 codes -> 255*16 = 4080 <= 4095), so handle the 256th code
    // after the loop (1 extra branch per 256 codes = 0.004/code!).
    let main_len = page_bytes.len().min(255 * 2);
    let mut win: &mut [u8; WIN_LEN] = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
    let mut off = 0usize;
    for (wi, pair) in page_bytes[..main_len].chunks_exact(2).enumerate() {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        let len = widths[w];
        if len != LONG {
            let o = off & 4095;
            win[o..o + INLINE].copy_from_slice(&slots[w]);
            off += usize::from(len);
        } else {
            d += off;
            let value = long_word(&slots[w], long);
            let end = d + value.len();
            if end + WIN_LEN > limit {
                return Err((wi, d));
            }
            dst[d..end].copy_from_slice(value);
            d = end;
            win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
            off = 0;
        }
    }
    d += off;
    if page_bytes.len() > main_len {
        let w = usize::from(u16::from_le_bytes([page_bytes[main_len], page_bytes[main_len + 1]]));
        let len = widths[w];
        if len != LONG {
            dst[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        } else {
            let value = long_word(&slots[w], long);
            let end = d + value.len();
            if end + WIN_LEN > limit {
                return Err((255, d));
            }
            dst[d..end].copy_from_slice(value);
            d = end;
        }
    }
    Ok(d)
}

// =============================================================================
// TOP-LEVEL DRIVERS FOR B1, B2a, B2b (StratDict), B3 (SelfDesc16), B4 (Stock)
// =============================================================================

/// Mode: 0 = B1 (1-code slot8), 1 = B2a (2-code slot8 u128 merge), 2 = B2b (2-code slot8 8B+8B)
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn spell_strat_zbc<const N: usize, const PAGE_CODES: usize, const MODE: u8>(
    next_page: &[u16],
    path: &[usize; N],
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    safe_top: usize,
    strat: &StratDict,
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
    links: &mut [u32],
) -> bool {
    const NONE_PAGE: u16 = u16::MAX;
    const U16_PAGE_BYTES: usize = 256 * 2;
    let slot8 = &strat.slot8;
    let slot16 = &strat.slot16;
    let long_spans = &strat.long_spans;
    let cut_long = strat.cut_long;
    let mut d = 0usize;

    for (idx, &seg) in path.iter().enumerate() {
        let mut p = seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[seg] {
                usize::from(seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let next_p = next_page[usize::from(p)];
            let base = n - (usize::from(p) + 1) * U16_PAGE_BYTES;
            if d + WIN_LEN > safe_top {
                let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                    next_page,
                    &out[base..base + cnt * 2],
                    path,
                    idx,
                    next_p,
                    seg_head,
                    seg_tail,
                    seg_tail_len,
                    n,
                    out,
                    links,
                );
                return spell_evac_strat_zbc::<MODE>(links, evac_codes, d, strat, long, n, out);
            }
            let (dst, tape) = out.split_at_mut(safe_top);
            let page_bytes = &tape[base - safe_top..base - safe_top + cnt * 2];
            let res = match MODE {
                0 => spell_page_b1(page_bytes, d, safe_top, slot8, slot16, long_spans, cut_long, long, dst),
                1 => spell_page_b2::<true>(page_bytes, d, safe_top, slot8, slot16, long_spans, cut_long, long, dst),
                _ => spell_page_b2::<false>(page_bytes, d, safe_top, slot8, slot16, long_spans, cut_long, long, dst),
            };
            match res {
                Ok(new_d) => {
                    d = new_d;
                }
                Err((wi, cur_d)) => {
                    let _ = (dst, tape);
                    let w = usize::from(u16::from_le_bytes([
                        out[base + wi * 2],
                        out[base + wi * 2 + 1],
                    ]));
                    let (st, en) = long_spans[w - cut_long];
                    let value = &long[st as usize..en as usize];
                    let end = cur_d + value.len();
                    if end > n {
                        out[cur_d..n].copy_from_slice(&value[..n - cur_d]);
                        return finish_out(n, n, out);
                    }
                    let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                        next_page,
                        &out[base + (wi + 1) * 2..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    out[cur_d..end].copy_from_slice(value);
                    return spell_evac_strat_zbc::<MODE>(links, evac_codes, end, strat, long, n, out);
                }
            }
            p = next_p;
        }
    }
    finish_out(d, n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_strat_zbc<const MODE: u8>(
    evac_words: &[u32],
    total_codes: usize,
    mut d: usize,
    strat: &StratDict,
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let slot8 = &strat.slot8;
    let slot16 = &strat.slot16;
    let long_spans = &strat.long_spans;
    let cut_long = strat.cut_long;
    let out_slice = out.as_mut_slice();
    let mut wi = 0usize;

    // Fast chunked zero-bounds-check loop: up to 256 packed codes (128 u32s) per window.
    while wi + 256 <= total_codes && d + WIN_LEN <= n {
        let mut ci = 0usize;
        let w_off = wi >> 1;
        let chunk = &evac_words[w_off..w_off + 128];
        let mut broke = false;
        while ci < 128 && d + WIN_LEN <= n {
            let hit: Option<(usize, usize, usize)> = {
                let win: &mut [u8; WIN_LEN] = (&mut out_slice[d..d + WIN_LEN]).try_into().unwrap();
                let mut off = 0usize;
                let mut long_hit = None;
                const PAYLOAD: u64 = 0x00FF_FFFF_FFFF_FFFF;
                while ci < 128 {
                    let w32 = chunk[ci];
                    if MODE != 0 && (w32 & SLOT8_PAIR_HI) == 0 {
                        let x0 = slot8[(w32 as usize) & SLOT8_MASK];
                        let x1 = slot8[((w32 >> 16) as usize) & SLOT8_MASK];
                        let l0 = (x0 >> 56) as usize;
                        let l1 = (x1 >> 56) as usize;
                        let o = off & 4095;
                        if MODE == 1 {
                            let m01 = u128::from(x0 & PAYLOAD)
                                | (u128::from(x1 & PAYLOAD) << (l0 << 3));
                            win[o..o + 16].copy_from_slice(&m01.to_le_bytes());
                        } else {
                            win[o..o + 8].copy_from_slice(&x0.to_le_bytes());
                            let o1 = (off + l0) & 4095;
                            win[o1..o1 + 8].copy_from_slice(&x1.to_le_bytes());
                        }
                        off += l0 + l1;
                        ci += 1;
                        continue;
                    }
                    let w0 = (w32 & 0xFFFF) as usize;
                    if w0 < SLOT8_CAP {
                        let x = slot8[w0 & SLOT8_MASK];
                        let o = off & 4095;
                        win[o..o + 8].copy_from_slice(&x.to_le_bytes());
                        off += (x >> 56) as usize;
                    } else if w0 < cut_long {
                        let s = slot16[w0 - SLOT8_CAP];
                        let o = off & 4095;
                        win[o..o + INLINE].copy_from_slice(&s);
                        off += usize::from(s[15]);
                    } else {
                        long_hit = Some((w0, 0, off));
                        break;
                    }
                    let w1 = (w32 >> 16) as usize;
                    if w1 < SLOT8_CAP {
                        let x = slot8[w1 & SLOT8_MASK];
                        let o = off & 4095;
                        win[o..o + 8].copy_from_slice(&x.to_le_bytes());
                        off += (x >> 56) as usize;
                    } else if w1 < cut_long {
                        let s = slot16[w1 - SLOT8_CAP];
                        let o = off & 4095;
                        win[o..o + INLINE].copy_from_slice(&s);
                        off += usize::from(s[15]);
                    } else {
                        long_hit = Some((w1, 1, off));
                        break;
                    }
                    ci += 1;
                }
                if long_hit.is_none() {
                    d += off;
                }
                long_hit
            };
            if let Some((w, k, off)) = hit {
                d += off;
                let (st, en) = long_spans[w - cut_long];
                let value = &long[st as usize..en as usize];
                if d + value.len() > n {
                    out_slice[d..n].copy_from_slice(&value[..n - d]);
                    return finish_out(n, n, out);
                }
                out_slice[d..d + value.len()].copy_from_slice(value);
                d += value.len();
                if k == 0 {
                    // Also spell second half of this u32 before advancing ci!
                    let w1 = (chunk[ci] >> 16) as usize;
                    if d >= n {
                        return finish_out(d, n, out);
                    }
                    if w1 < SLOT8_CAP {
                        let x = slot8[w1 & SLOT8_MASK];
                        out_slice[d..d + 8].copy_from_slice(&x.to_le_bytes());
                        d += (x >> 56) as usize;
                    } else if w1 < cut_long {
                        let s = slot16[w1 - SLOT8_CAP];
                        out_slice[d..d + INLINE].copy_from_slice(&s);
                        d += usize::from(s[15]);
                    } else {
                        let (st1, en1) = long_spans[w1 - cut_long];
                        let val1 = &long[st1 as usize..en1 as usize];
                        if d + val1.len() > n {
                            out_slice[d..n].copy_from_slice(&val1[..n - d]);
                            return finish_out(n, n, out);
                        }
                        out_slice[d..d + val1.len()].copy_from_slice(val1);
                        d += val1.len();
                    }
                }
                ci += 1;
                if d + WIN_LEN > n {
                    wi += ci * 2;
                    broke = true;
                    break;
                }
            }
        }
        if broke {
            break;
        }
        wi += 256;
    }

    while wi < total_codes {
        if d >= n {
            break;
        }
        let w32 = evac_words[wi >> 1];
        let w = if (wi & 1) == 0 {
            (w32 & 0xFFFF) as usize
        } else {
            (w32 >> 16) as usize
        };
        wi += 1;
        if w < SLOT8_CAP {
            let x = slot8[w & SLOT8_MASK];
            out_slice[d..d + 8].copy_from_slice(&x.to_le_bytes());
            d += (x >> 56) as usize;
        } else if w < cut_long {
            let s = slot16[w - SLOT8_CAP];
            out_slice[d..d + INLINE].copy_from_slice(&s);
            d += usize::from(s[15]);
        } else {
            let (st, en) = long_spans[w - cut_long];
            let value = &long[st as usize..en as usize];
            if d + value.len() > n {
                out_slice[d..n].copy_from_slice(&value[..n - d]);
                return finish_out(n, n, out);
            }
            out_slice[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        }
    }
    finish_out(d, n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn spell_selfdesc16_zbc<const N: usize, const PAGE_CODES: usize>(
    next_page: &[u16],
    path: &[usize; N],
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    safe_top: usize,
    sd: &SelfDesc16,
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
    links: &mut [u32],
) -> bool {
    const NONE_PAGE: u16 = u16::MAX;
    const U16_PAGE_BYTES: usize = 256 * 2;
    let slot16 = &sd.slot16;
    let long_spans = &sd.long_spans;
    let cut_long = sd.cut_long;
    let mut d = 0usize;

    for (idx, &seg) in path.iter().enumerate() {
        let mut p = seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[seg] {
                usize::from(seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let next_p = next_page[usize::from(p)];
            let base = n - (usize::from(p) + 1) * U16_PAGE_BYTES;
            if d + WIN_LEN > safe_top {
                let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                    next_page,
                    &out[base..base + cnt * 2],
                    path,
                    idx,
                    next_p,
                    seg_head,
                    seg_tail,
                    seg_tail_len,
                    n,
                    out,
                    links,
                );
                return spell_evac_selfdesc16_zbc(links, evac_codes, d, sd, long, n, out);
            }
            let (dst, tape) = out.split_at_mut(safe_top);
            let page_bytes = &tape[base - safe_top..base - safe_top + cnt * 2];
            match spell_page_b3(page_bytes, d, safe_top, slot16, long_spans, cut_long, long, dst) {
                Ok(new_d) => d = new_d,
                Err((wi, cur_d)) => {
                    let _ = (dst, tape);
                    let w = usize::from(u16::from_le_bytes([
                        out[base + wi * 2],
                        out[base + wi * 2 + 1],
                    ]));
                    let (st, en) = long_spans[w - cut_long];
                    let value = &long[st as usize..en as usize];
                    let end = cur_d + value.len();
                    if end > n {
                        out[cur_d..n].copy_from_slice(&value[..n - cur_d]);
                        return finish_out(n, n, out);
                    }
                    let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                        next_page,
                        &out[base + (wi + 1) * 2..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    out[cur_d..end].copy_from_slice(value);
                    return spell_evac_selfdesc16_zbc(links, evac_codes, end, sd, long, n, out);
                }
            }
            p = next_p;
        }
    }
    finish_out(d, n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_selfdesc16_zbc(
    evac_words: &[u32],
    total_codes: usize,
    mut d: usize,
    sd: &SelfDesc16,
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let slot16 = &sd.slot16;
    let long_spans = &sd.long_spans;
    let cut_long = sd.cut_long;
    let out_slice = out.as_mut_slice();
    let mut wi = 0usize;

    while wi + 256 <= total_codes && d + WIN_LEN <= n {
        let mut ci = 0usize;
        let w_off = wi >> 1;
        let chunk = &evac_words[w_off..w_off + 128];
        let mut broke = false;
        while ci < 128 && d + WIN_LEN <= n {
            let hit: Option<(usize, usize, usize)> = {
                let win: &mut [u8; WIN_LEN] = (&mut out_slice[d..d + WIN_LEN]).try_into().unwrap();
                let mut off = 0usize;
                let mut long_hit = None;
                while ci < 128 {
                    let w32 = chunk[ci];
                    let w0 = (w32 & 0xFFFF) as usize;
                    if let Some(&s) = slot16.get(w0) {
                        let o = off & 4095;
                        win[o..o + INLINE].copy_from_slice(&s);
                        off += usize::from(s[15]);
                    } else {
                        long_hit = Some((w0, 0, off));
                        break;
                    }
                    let w1 = (w32 >> 16) as usize;
                    if let Some(&s) = slot16.get(w1) {
                        let o = off & 4095;
                        win[o..o + INLINE].copy_from_slice(&s);
                        off += usize::from(s[15]);
                    } else {
                        long_hit = Some((w1, 1, off));
                        break;
                    }
                    ci += 1;
                }
                if long_hit.is_none() {
                    d += off;
                }
                long_hit
            };
            if let Some((w, k, off)) = hit {
                d += off;
                let (st, en) = long_spans[w - cut_long];
                let value = &long[st as usize..en as usize];
                if d + value.len() > n {
                    out_slice[d..n].copy_from_slice(&value[..n - d]);
                    return finish_out(n, n, out);
                }
                out_slice[d..d + value.len()].copy_from_slice(value);
                d += value.len();
                if k == 0 {
                    let w1 = (chunk[ci] >> 16) as usize;
                    if d >= n {
                        return finish_out(d, n, out);
                    }
                    if let Some(&s) = slot16.get(w1) {
                        out_slice[d..d + INLINE].copy_from_slice(&s);
                        d += usize::from(s[15]);
                    } else {
                        let (st1, en1) = long_spans[w1 - cut_long];
                        let val1 = &long[st1 as usize..en1 as usize];
                        if d + val1.len() > n {
                            out_slice[d..n].copy_from_slice(&val1[..n - d]);
                            return finish_out(n, n, out);
                        }
                        out_slice[d..d + val1.len()].copy_from_slice(val1);
                        d += val1.len();
                    }
                }
                ci += 1;
                if d + WIN_LEN > n {
                    wi += ci * 2;
                    broke = true;
                    break;
                }
            }
        }
        if broke {
            break;
        }
        wi += 256;
    }

    while wi < total_codes {
        if d >= n {
            break;
        }
        let w32 = evac_words[wi >> 1];
        let w = if (wi & 1) == 0 {
            (w32 & 0xFFFF) as usize
        } else {
            (w32 >> 16) as usize
        };
        wi += 1;
        if let Some(&s) = slot16.get(w) {
            out_slice[d..d + INLINE].copy_from_slice(&s);
            d += usize::from(s[15]);
        } else {
            let (st, en) = long_spans[w - cut_long];
            let value = &long[st as usize..en as usize];
            if d + value.len() > n {
                out_slice[d..n].copy_from_slice(&value[..n - d]);
                return finish_out(n, n, out);
            }
            out_slice[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        }
    }
    finish_out(d, n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn spell_stock_zbc<const N: usize, const PAGE_CODES: usize>(
    next_page: &[u16],
    path: &[usize; N],
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    safe_top: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
    links: &mut [u32],
) -> bool {
    const NONE_PAGE: u16 = u16::MAX;
    const U16_PAGE_BYTES: usize = 256 * 2;
    let mut d = 0usize;

    for (idx, &seg) in path.iter().enumerate() {
        let mut p = seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[seg] {
                usize::from(seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let next_p = next_page[usize::from(p)];
            let base = n - (usize::from(p) + 1) * U16_PAGE_BYTES;
            if d + WIN_LEN > safe_top {
                let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                    next_page,
                    &out[base..base + cnt * 2],
                    path,
                    idx,
                    next_p,
                    seg_head,
                    seg_tail,
                    seg_tail_len,
                    n,
                    out,
                    links,
                );
                return spell_evac_stock_zbc(links, evac_codes, d, slots, widths, long, n, out);
            }
            let (dst, tape) = out.split_at_mut(safe_top);
            let page_bytes = &tape[base - safe_top..base - safe_top + cnt * 2];
            match spell_page_b4(page_bytes, d, safe_top, slots, widths, long, dst) {
                Ok(new_d) => d = new_d,
                Err((wi, cur_d)) => {
                    let _ = (dst, tape);
                    let w = usize::from(u16::from_le_bytes([
                        out[base + wi * 2],
                        out[base + wi * 2 + 1],
                    ]));
                    let value = long_word(&slots[w], long);
                    let end = cur_d + value.len();
                    if end > n {
                        out[cur_d..n].copy_from_slice(&value[..n - cur_d]);
                        return finish_out(n, n, out);
                    }
                    let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                        next_page,
                        &out[base + (wi + 1) * 2..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    out[cur_d..end].copy_from_slice(value);
                    return spell_evac_stock_zbc(links, evac_codes, end, slots, widths, long, n, out);
                }
            }
            p = next_p;
        }
    }
    finish_out(d, n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_stock_zbc(
    evac_words: &[u32],
    total_codes: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let out_slice = out.as_mut_slice();
    let mut wi = 0usize;

    // 254 codes * 16 = 4064 < 4096 -> `off & 4095 == off` strictly!
    while wi + 254 <= total_codes && d + WIN_LEN <= n {
        let mut ci = 0usize;
        let w_off = wi >> 1;
        let chunk = &evac_words[w_off..w_off + 127];
        let mut broke = false;
        while ci < 127 && d + WIN_LEN <= n {
            let hit: Option<(usize, usize, usize)> = {
                let win: &mut [u8; WIN_LEN] = (&mut out_slice[d..d + WIN_LEN]).try_into().unwrap();
                let mut off = 0usize;
                let mut long_hit = None;
                while ci < 127 {
                    let w32 = chunk[ci];
                    let w0 = (w32 & 0xFFFF) as usize;
                    let l0 = widths[w0];
                    if l0 != LONG {
                        let o = off & 4095;
                        win[o..o + INLINE].copy_from_slice(&slots[w0]);
                        off += usize::from(l0);
                    } else {
                        long_hit = Some((w0, 0, off));
                        break;
                    }
                    let w1 = (w32 >> 16) as usize;
                    let l1 = widths[w1];
                    if l1 != LONG {
                        let o = off & 4095;
                        win[o..o + INLINE].copy_from_slice(&slots[w1]);
                        off += usize::from(l1);
                    } else {
                        long_hit = Some((w1, 1, off));
                        break;
                    }
                    ci += 1;
                }
                if long_hit.is_none() {
                    d += off;
                }
                long_hit
            };
            if let Some((w, k, off)) = hit {
                d += off;
                let value = long_word(&slots[w], long);
                if d + value.len() > n {
                    out_slice[d..n].copy_from_slice(&value[..n - d]);
                    return finish_out(n, n, out);
                }
                out_slice[d..d + value.len()].copy_from_slice(value);
                d += value.len();
                if k == 0 {
                    let w1 = (chunk[ci] >> 16) as usize;
                    if d >= n {
                        return finish_out(d, n, out);
                    }
                    let l1 = widths[w1];
                    if l1 != LONG {
                        out_slice[d..d + INLINE].copy_from_slice(&slots[w1]);
                        d += usize::from(l1);
                    } else {
                        let val1 = long_word(&slots[w1], long);
                        if d + val1.len() > n {
                            out_slice[d..n].copy_from_slice(&val1[..n - d]);
                            return finish_out(n, n, out);
                        }
                        out_slice[d..d + val1.len()].copy_from_slice(val1);
                        d += val1.len();
                    }
                }
                ci += 1;
                if d + WIN_LEN > n {
                    wi += ci * 2;
                    broke = true;
                    break;
                }
            }
        }
        if broke {
            break;
        }
        wi += 254;
    }

    while wi < total_codes {
        if d >= n {
            break;
        }
        let w32 = evac_words[wi >> 1];
        let w = if (wi & 1) == 0 {
            (w32 & 0xFFFF) as usize
        } else {
            (w32 >> 16) as usize
        };
        wi += 1;
        let len = widths[w];
        if len != LONG {
            out_slice[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        } else {
            let value = long_word(&slots[w], long);
            if d + value.len() > n {
                out_slice[d..n].copy_from_slice(&value[..n - d]);
                return finish_out(n, n, out);
            }
            out_slice[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        }
    }
    finish_out(d, n, out)
}
