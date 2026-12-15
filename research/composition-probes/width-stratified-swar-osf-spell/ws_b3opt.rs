//! Refined `B3_xmm` and `B3_xmm_fastlong`:
//! Fixes both compiler-codegen bottlenecks diagnosed from `objdump` of `B3`:
//! 1. `slot16` stored as `Vec<[u8; 16]>` accessed by reference (and via `u128` load/store)
//!    so LLVM emits ONE 16-byte `movups` load + ONE 16-byte `movups` store instead of
//!    3 scalar loads + 3 scalar stores.
//! 2. Compact argument bundle (`&SelfDesc16` + `&[u8]`) + outlined `#[cold]` LONG copy
//!    eliminates `slot16.ptr` stack reload (`0x10(%rsp)`) from the hot loop, yielding a
//!    ~10-instruction, ZERO-bounds-check, ZERO-stack-spill safe-Rust spelling loop.
//! 3. `B3_xmm_fastlong` (`INLINE_LONG = true`) handles `len <= 64` LONG words with inline
//!    16-byte overlapping copies (avoiding PLT `memcpy` call overhead on short LONG words).

#![forbid(unsafe_code)]

use crate::open::{long_slot, INLINE, LONG};

pub(in crate::open) const TAG_LONG: u32 = 1 << 20;
const WIN_LEN: usize = 4096 + INLINE;

pub(in crate::open) struct SelfDesc16 {
    pub(in crate::open) active: bool,
    pub(in crate::open) slot16: Vec<u128>,
    pub(in crate::open) long_spans: Vec<(u32, u32)>,
    pub(in crate::open) cut_long: usize,
    pub(in crate::open) total_codes: usize,
}

impl Default for SelfDesc16 {
    fn default() -> Self {
        let mut slot16 = vec![0u128; 256];
        for (b, s) in slot16.iter_mut().enumerate() {
            let mut arr = [0u8; 16];
            arr[0] = b as u8;
            arr[15] = 1;
            *s = u128::from_le_bytes(arr);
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
        for (c, &v) in self.slot16.iter().enumerate() {
            let mut clean = v.to_le_bytes();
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
fn copy_long_bytes<const INLINE_LONG: bool>(dst: &mut [u8], src: &[u8]) {
    let len = src.len();
    if INLINE_LONG && len <= 64 {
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
        dst[..len].copy_from_slice(src);
    }
}

/// Outlined cold LONG handler so the hot loop in `spell_page_xmm` never spills `slot16.ptr`
/// or `win` across a `memcpy` call!
/// Returns `Some(new_d)` if copy succeeded with `new_d + WIN_LEN <= limit`, else `None` (caller evacuates).
#[cold]
#[inline(never)]
fn handle_long_in_page<const INLINE_LONG: bool>(
    w: usize,
    d: usize,
    limit: usize,
    sd: &SelfDesc16,
    long: &[u8],
    dst: &mut [u8],
) -> Option<usize> {
    let (st, en) = sd.long_spans[w - sd.cut_long];
    let value = &long[st as usize..en as usize];
    let end = d + value.len();
    if end + WIN_LEN > limit {
        return None;
    }
    copy_long_bytes::<INLINE_LONG>(&mut dst[d..end], value);
    Some(end)
}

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

/// Zero-spill, zero-bounds-check, single-`movups` page speller (`B3_xmm` / `B3_xmm_fastlong`).
#[inline(never)]
fn spell_page_xmm<const INLINE_LONG: bool>(
    page_bytes: &[u8],
    mut d: usize,
    limit: usize,
    sd: &SelfDesc16,
    long: &[u8],
    dst: &mut [u8],
) -> Result<usize, (usize, usize)> {
    let slot16: &[u128] = &sd.slot16;
    let mut win: &mut [u8; WIN_LEN] = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
    let mut off = 0usize;
    for (wi, pair) in page_bytes.chunks_exact(2).enumerate() {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        if let Some(&v) = slot16.get(w) {
            let o = off & 4095;
            win[o..o + 16].copy_from_slice(&v.to_le_bytes());
            off += (v >> 120) as usize;
        } else {
            d += off;
            let Some(new_d) = handle_long_in_page::<INLINE_LONG>(w, d, limit, sd, long, dst) else {
                return Err((wi, d));
            };
            d = new_d;
            win = (&mut dst[d..d + WIN_LEN]).try_into().unwrap();
            off = 0;
        }
    }
    Ok(d + off)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn spell_selfdesc16_xmm<
    const N: usize,
    const PAGE_CODES: usize,
    const INLINE_LONG: bool,
>(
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
                return spell_evac_xmm::<INLINE_LONG>(links, evac_codes, d, sd, long, n, out);
            }
            let (dst, tape) = out.split_at_mut(safe_top);
            let page_bytes = &tape[base - safe_top..base - safe_top + cnt * 2];
            match spell_page_xmm::<INLINE_LONG>(page_bytes, d, safe_top, sd, long, dst) {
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
                    copy_long_bytes::<INLINE_LONG>(&mut out[cur_d..end], value);
                    return spell_evac_xmm::<INLINE_LONG>(links, evac_codes, end, sd, long, n, out);
                }
            }
            p = next_p;
        }
    }
    finish_out(d, n, out)
}

#[inline(never)]
fn spell_evac_xmm<const INLINE_LONG: bool>(
    evac_words: &[u32],
    total_codes: usize,
    mut d: usize,
    sd: &SelfDesc16,
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let slot16: &[u128] = &sd.slot16;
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
                    if let Some(&v) = slot16.get(w0) {
                        let o = off & 4095;
                        win[o..o + 16].copy_from_slice(&v.to_le_bytes());
                        off += (v >> 120) as usize;
                    } else {
                        long_hit = Some((w0, 0, off));
                        break;
                    }
                    let w1 = (w32 >> 16) as usize;
                    if let Some(&v) = slot16.get(w1) {
                        let o = off & 4095;
                        win[o..o + 16].copy_from_slice(&v.to_le_bytes());
                        off += (v >> 120) as usize;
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
                copy_long_bytes::<INLINE_LONG>(&mut out_slice[d..d + value.len()], value);
                d += value.len();
                if k == 0 {
                    let w1 = (chunk[ci] >> 16) as usize;
                    if d >= n {
                        return finish_out(d, n, out);
                    }
                    if let Some(&v) = slot16.get(w1) {
                        out_slice[d..d + 16].copy_from_slice(&v.to_le_bytes());
                        d += (v >> 120) as usize;
                    } else {
                        let (st1, en1) = long_spans[w1 - cut_long];
                        let val1 = &long[st1 as usize..en1 as usize];
                        if d + val1.len() > n {
                            out_slice[d..n].copy_from_slice(&val1[..n - d]);
                            return finish_out(n, n, out);
                        }
                        copy_long_bytes::<INLINE_LONG>(&mut out_slice[d..d + val1.len()], val1);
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
        if let Some(&v) = slot16.get(w) {
            out_slice[d..d + 16].copy_from_slice(&v.to_le_bytes());
            d += (v >> 120) as usize;
        } else {
            let (st, en) = long_spans[w - cut_long];
            let value = &long[st as usize..en as usize];
            if d + value.len() > n {
                out_slice[d..n].copy_from_slice(&value[..n - d]);
                return finish_out(n, n, out);
            }
            copy_long_bytes::<INLINE_LONG>(&mut out_slice[d..d + value.len()], value);
            d += value.len();
        }
    }
    finish_out(d, n, out)
}
