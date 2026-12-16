//! Safe self-describing 16-byte (`SelfDesc16`) direct-page `movups` speller (derived from
//! `#3492` `B3_movups`), supporting both raw spelling (`spell_selfdesc16_raw`) and fused
//! guarded 8 KiB OSF page settlement (`spell_selfdesc16_settled`).
//!
//! Safe Rust only (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

use super::{long_slot, INLINE, LONG};

pub(in crate::open) const TAG_LONG: u32 = 1u32 << 23;
/// Window of `4096 + 16 = 4112` bytes: 256 short words of length `<= 15` emit at most
/// `256 * 15 = 3840 <= 4096` bytes, so `off & 4095` never wraps within one page and every
/// 16-byte store is statically in-bounds without per-code bounds checks.
const WIN_LEN: usize = 4096 + INLINE;
const NONE_PAGE: u16 = u16::MAX;
const U16_PAGE_BYTES: usize = 256 * 2;

/// Self-describing OSF dictionary:
/// - `0..cut_long`: short words (`len 1..=15`) stored in `slot16` with `byte[15] = len as u8`.
/// - `cut_long..total_codes`: LONG words (`len >= 16`) stored in `long_spans` indexing `spelling`.
pub(in crate::open) struct SelfDesc16 {
    pub(in crate::open) slot16: Vec<[u8; INLINE]>,
    pub(in crate::open) long_spans: Vec<(u32, u32)>,
    pub(in crate::open) cut_long: usize,
    pub(in crate::open) total_codes: usize,
    pub(in crate::open) active: bool,
}

impl Default for SelfDesc16 {
    fn default() -> Self {
        Self {
            slot16: Vec::new(),
            long_spans: Vec::new(),
            cut_long: 256,
            total_codes: 256,
            active: false,
        }
    }
}

impl SelfDesc16 {
    #[inline(always)]
    pub(in crate::open) fn reset_for_block(&mut self) {
        self.active = false;
        if self.slot16.len() < 256 {
            self.slot16.clear();
            self.slot16.reserve(2048);
            for b in 0..=255u8 {
                let mut s = [0u8; INLINE];
                s[0] = b;
                s[15] = 1;
                self.slot16.push(s);
            }
            self.long_spans.reserve(256);
        } else {
            self.slot16.truncate(256);
        }
        self.long_spans.clear();
        self.cut_long = 256;
        self.total_codes = 256;
    }

    /// Cold fallback: reconstruct stock `inline16` and `lens` when `out_tail_tour` declines
    /// (so `lanes::walk`, `walk_slices`, or `ideal-construction` sees identical tables).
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
        for (c, s) in self.slot16.iter().enumerate() {
            let mut clean = *s;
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

/// Evacuate remaining `u16` codes directly into dead `links` (`&mut [u32]`), packed 2 codes per
/// `u32` (halving evacuation write & read traffic vs stock `u32` widening).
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
    super::repeat(n, out);
    true
}

/// Core 2×-unrolled single-`movups` zero-bounds-check page speller (`[u8; 4112]` window).
/// Caller guarantees `d + WIN_LEN <= limit <= dst.len()`.
#[inline(never)]
fn spell_page_m2(
    page_bytes: &[u8],
    mut d: usize,
    limit: usize,
    slot16: &[[u8; INLINE]],
    sd: &SelfDesc16,
    long: &[u8],
    dst: &mut [u8],
) -> Result<usize, (usize, usize)> {
    let mut win: &mut [u8; WIN_LEN] = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
    let mut off = 0usize;
    let (quads, rem) = page_bytes.as_chunks::<4>();
    let mut qi = 0usize;
    while qi < quads.len() {
        let w32 = u32::from_le_bytes(quads[qi]);
        let w0 = (w32 & 0xFFFF) as usize;
        if let Some(s) = slot16.get(w0) {
            let o = off & 4095;
            win[o..o + INLINE].copy_from_slice(s);
            off += usize::from(s[15]);
        } else {
            d += off;
            let (st, en) = sd.long_spans[w0 - sd.cut_long];
            let value = &long[st as usize..en as usize];
            let end = d + value.len();
            if end + WIN_LEN > limit {
                return Err((qi * 2, d));
            }
            copy_long_fast(&mut dst[d..end], value);
            d = end;
            win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
            off = 0;
        }
        let w1 = (w32 >> 16) as usize;
        if let Some(s) = slot16.get(w1) {
            let o = off & 4095;
            win[o..o + INLINE].copy_from_slice(s);
            off += usize::from(s[15]);
        } else {
            d += off;
            let (st, en) = sd.long_spans[w1 - sd.cut_long];
            let value = &long[st as usize..en as usize];
            let end = d + value.len();
            if end + WIN_LEN > limit {
                return Err((qi * 2 + 1, d));
            }
            copy_long_fast(&mut dst[d..end], value);
            d = end;
            win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
            off = 0;
        }
        qi += 1;
    }
    if rem.len() >= 2 {
        let w = usize::from(u16::from_le_bytes([rem[0], rem[1]]));
        if let Some(s) = slot16.get(w) {
            let o = off & 4095;
            win[o..o + INLINE].copy_from_slice(s);
            off += usize::from(s[15]);
        } else {
            d += off;
            let (st, en) = sd.long_spans[w - sd.cut_long];
            let value = &long[st as usize..en as usize];
            let end = d + value.len();
            if end + WIN_LEN > limit {
                return Err((quads.len() * 2, d));
            }
            copy_long_fast(&mut dst[d..end], value);
            d = end;
            off = 0;
        }
    }
    Ok(d + off)
}

/// Raw (unsettled) evacuated suffix speller for `A_selfdesc`.
#[inline(never)]
fn spell_evac_raw(
    evac_packed: &[u32],
    total_codes: usize,
    mut d: usize,
    sd: &SelfDesc16,
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let slot16: &[[u8; INLINE]] = &sd.slot16;
    let long_spans: &[(u32, u32)] = &sd.long_spans;
    let cut_long = sd.cut_long;
    let out_slice = out.as_mut_slice();
    let mut wi = 0usize;
    while wi < total_codes {
        if d >= n {
            break;
        }
        let w32 = evac_packed[wi >> 1];
        let w = if (wi & 1) == 0 {
            (w32 & 0xFFFF) as usize
        } else {
            (w32 >> 16) as usize
        };
        wi += 1;
        if let Some(s) = slot16.get(w) {
            out_slice[d..d + INLINE].copy_from_slice(s);
            d += usize::from(s[15]);
        } else {
            let (st, en) = long_spans[w - cut_long];
            let value = &long[st as usize..en as usize];
            if d + value.len() > n {
                out_slice[d..n].copy_from_slice(&value[..n - d]);
                return finish_out(n, n, out);
            }
            copy_long_fast(&mut out_slice[d..d + value.len()], value);
            d += value.len();
        }
    }
    finish_out(d, n, out)
}

/// Standalone `SelfDesc16` direct-page `movups` speller (arm `selfdesc`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn spell_selfdesc16_raw<const N: usize, const PAGE_CODES: usize>(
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
    let mut d = 0usize;
    let slot16: &[[u8; INLINE]] = &sd.slot16;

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
                return spell_evac_raw(links, evac_codes, d, sd, long, n, out);
            }
            let (dst, tape) = out.split_at_mut(safe_top);
            let page_bytes = &tape[base - safe_top..base - safe_top + cnt * 2];
            match spell_page_m2(page_bytes, d, safe_top, slot16, sd, long, dst) {
                Ok(new_d) => d = new_d,
                Err((wi, cur_d)) => {
                    let _ = (dst, tape);
                    let w = usize::from(u16::from_le_bytes([
                        out[base + wi * 2],
                        out[base + wi * 2 + 1],
                    ]));
                    let (st, en) = sd.long_spans[w - sd.cut_long];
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
                    copy_long_fast(&mut out[cur_d..end], value);
                    return spell_evac_raw(links, evac_codes, end, sd, long, n, out);
                }
            }
            p = next_p;
        }
    }
    finish_out(d, n, out)
}

/// Settled evacuated suffix speller for `A_composed`: processes packed `u16` codes in
/// `PAGE_CODES` chunks, running guarded 8 KiB RLE1 + CRC-32 settlement between chunks.
/// Returns `Some(crc)` on clean completion or `None` when stock replay (`Retry`) is required.
#[cfg(feature = "osf-page-settle")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_settled(
    st: &mut crate::page_cursor::Cursor<'_>,
    evac_packed: &[u32],
    total_codes: usize,
    mut d: usize,
    sd: &SelfDesc16,
    long: &[u8],
    raw_n: usize,
    out: &mut Vec<u8>,
) -> Option<u32> {
    let slot16: &[[u8; INLINE]] = &sd.slot16;
    let long_spans: &[(u32, u32)] = &sd.long_spans;
    let cut_long = sd.cut_long;
    let mut wi = 0usize;
    while wi < total_codes {
        let chunk_end = (wi + 256).min(total_codes);
        let limit = st.ceiling(raw_n);
        if limit > 2 * raw_n {
            return None;
        }
        if out.len() < limit + INLINE {
            out.reserve_exact(limit + INLINE - out.len());
            out.resize(limit + INLINE, 0);
        }
        let out_slice = out.as_mut_slice();
        while wi < chunk_end {
            if d >= limit {
                return None;
            }
            let w32 = evac_packed[wi >> 1];
            let w = if (wi & 1) == 0 {
                (w32 & 0xFFFF) as usize
            } else {
                (w32 >> 16) as usize
            };
            wi += 1;
            if let Some(s) = slot16.get(w) {
                out_slice[d..d + INLINE].copy_from_slice(s);
                d += usize::from(s[15]);
            } else {
                let (st_idx, en_idx) = long_spans[w - cut_long];
                let value = &long[st_idx as usize..en_idx as usize];
                let end = d + value.len();
                if end > limit {
                    return None;
                }
                copy_long_fast(&mut out_slice[d..end], value);
                d = end;
            }
        }
        if !st.page(out, &mut d, None, raw_n) {
            return None;
        }
    }
    st.complete(out, d, raw_n)
}

/// Composed speller (`A_composed`): `SelfDesc16` direct-page `movups` + guarded 8 KiB OSF page
/// settlement + packed `2×u16` evacuation.
/// Returns `Some(crc)` on clean completion, or `None` when stock replay (`Retry`) is required.
#[cfg(feature = "osf-page-settle")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn spell_selfdesc16_settled<const N: usize, const PAGE_CODES: usize>(
    st: &mut crate::page_cursor::Cursor<'_>,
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
) -> Option<u32> {
    let mut d = 0usize;
    let slot16: &[[u8; INLINE]] = &sd.slot16;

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
                return spell_evac_settled(st, links, evac_codes, d, sd, long, n, out);
            }
            let (dst, tape) = out.split_at_mut(safe_top);
            let page_bytes = &tape[base - safe_top..base - safe_top + cnt * 2];
            match spell_page_m2(page_bytes, d, safe_top, slot16, sd, long, dst) {
                Ok(new_d) => d = new_d,
                Err((wi, cur_d)) => {
                    let _ = (dst, tape);
                    let w = usize::from(u16::from_le_bytes([
                        out[base + wi * 2],
                        out[base + wi * 2 + 1],
                    ]));
                    let (st_idx, en_idx) = sd.long_spans[w - sd.cut_long];
                    let value = &long[st_idx as usize..en_idx as usize];
                    let end = cur_d + value.len();
                    if st.raw_pos(end) > n || end > 2 * n {
                        return None;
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
                    if out.len() < end + INLINE {
                        out.reserve_exact(end + INLINE - out.len());
                        out.resize(end + INLINE, 0);
                    }
                    copy_long_fast(&mut out[cur_d..end], value);
                    return spell_evac_settled(st, links, evac_codes, end, sd, long, n, out);
                }
            }
            if !st.page(out, &mut d, Some(safe_top), n) {
                return None;
            }
            p = next_p;
        }
    }
    st.complete(out, d, n)
}
