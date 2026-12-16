//! Width-stratified self-describing `slot8` dictionary + direct-slice SWAR 4/8-literal
//! and branchless `u128` pair/quad-coalesced OSF tour spelling + packed `2×u16`-in-`u32`
//! evacuation (`width-stratified-swar-osf-spell`).
//!
//! Compile-time arm selection (`--cfg ws_arm="..."`), zero runtime dispatch overhead.
//! `#![forbid(unsafe_code)]` throughout.

#![forbid(unsafe_code)]

use crate::open::{long_slot, long_word, INLINE, LONG};

#[cfg(not(ws_arm = "A5"))]
pub(in crate::open) const SLOT8_CAP: usize = 1024;
#[cfg(ws_arm = "A5")]
pub(in crate::open) const SLOT8_CAP: usize = 2048;

#[cfg(not(ws_arm = "A5"))]
pub(in crate::open) const SLOT8_MASK: usize = 0x3FF;
#[cfg(ws_arm = "A5")]
pub(in crate::open) const SLOT8_MASK: usize = 0x7FF;

#[cfg(not(ws_arm = "A5"))]
pub(in crate::open) const SLOT8_HI_MASK: u64 = 0xFC00_FC00_FC00_FC00;
#[cfg(ws_arm = "A5")]
pub(in crate::open) const SLOT8_HI_MASK: u64 = 0xF800_F800_F800_F800;

pub(in crate::open) const LIT_HI_MASK: u64 = 0xFF00_FF00_FF00_FF00;
pub(in crate::open) const TAG_LONG: u32 = 1 << 20;

/// Width-stratified dictionary retained across blocks in `Kernel`.
///
/// Code layout when `active == true`:
/// - `0..256`: literals (`len = 1`), also stored in `slot8[b] = (1 << 56) | b`.
/// - `256..next_s8`: `len ∈ 2..=7` words in `slot8[code]` (`bytes[0..len] | (len << 56)`).
/// - `SLOT8_CAP..cut_long`: `len ∈ 8..=15` words in `slot16[code - SLOT8_CAP]` (`byte[15] = len`).
/// - `cut_long..total_codes`: `len >= 16` words in `long_spans[code - cut_long]` (`(start, end)` in `spelling`).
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

    /// Populate stock `inline16` and `lens` from the stratified dictionary (cold fallback only:
    /// invoked only when `try_walk` returns `false` on a tiny or non-single-cycle block).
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
            let l = (x >> 56) as u8;
            let bytes = x.to_le_bytes();
            inline16[c][..7].copy_from_slice(&bytes[..7]);
            lens[c] = l;
        }
        for (i, &arr) in self.slot16.iter().enumerate() {
            let c = SLOT8_CAP + i;
            let l = arr[15];
            let mut clean = arr;
            clean[15] = 0;
            inline16[c] = clean;
            lens[c] = l;
        }
        for (i, &(start, end)) in self.long_spans.iter().enumerate() {
            let c = self.cut_long + i;
            inline16[c] = long_slot(start, end);
            lens[c] = LONG;
        }
    }
}

/// 5-op SWAR pack of four literal `u16` codes (`[b0, 0, b1, 0, b2, 0, b3, 0]`) into one `u32`.
#[inline(always)]
pub(in crate::open) fn swar_pack4_lit(v: u64) -> u32 {
    let x = (v | (v >> 8)) & 0x0000_FFFF_0000_FFFF;
    (x | (x >> 16)) as u32
}

/// Fast-path `slot8` key builder: bytes `0..len` in little-endian, `0` in bytes `len..7`, `len` in byte 7.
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

/// Exact 1-probe `u64` hash index into a 2048-entry `[u16; 2048]` table stored in dead `edges`.
#[inline(always)]
pub(in crate::open) fn slot8_hash(key: u64) -> usize {
    (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 53) as usize & 2047
}

/// Pack remaining unread `u16` tour pages into dead `edges` as **two `u16` codes per `u32`**
/// (halving evacuation write & read traffic vs stock `u32`-per-code widening).
/// Returns exact number of `u16` codes evacuated.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn evacuate_packed_u16<const N: usize, const PAGE_CODES: usize>(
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
        debug_assert_eq!(src.len() & 1, 0);
        let codes = src.len() >> 1;
        total_codes += codes;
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

// =============================================================================
// ARMS A1 & A2: Stock dictionary (`inline16`, `widths`, `long`) with direct-slice
// zero-`cur_buf` reading, packed `2×u16`-in-`u32` evacuation, and (A2) SWAR 4/8-lit.
// =============================================================================

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn spell_direct_stock<const N: usize, const PAGE_CODES: usize, const SWAR_LIT: bool>(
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
            if d + cnt * INLINE > safe_top {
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
                return spell_evac_packed_stock::<SWAR_LIT>(
                    links, evac_codes, d, slots, widths, long, n, out,
                );
            }
            let (dst, tape) = out.split_at_mut(safe_top);
            let page_bytes = &tape[base - safe_top..base - safe_top + cnt * 2];
            let mut wi = 0usize;
            if SWAR_LIT {
                while wi + 8 <= cnt {
                    let off = wi * 2;
                    let v0 = u64::from_le_bytes(page_bytes[off..off + 8].try_into().unwrap());
                    let v1 = u64::from_le_bytes(page_bytes[off + 8..off + 16].try_into().unwrap());
                    if ((v0 | v1) & LIT_HI_MASK) == 0 {
                        let p0 = swar_pack4_lit(v0);
                        let p1 = swar_pack4_lit(v1);
                        let p01 = u64::from(p0) | (u64::from(p1) << 32);
                        dst[d..d + 8].copy_from_slice(&p01.to_le_bytes());
                        d += 8;
                        wi += 8;
                        continue;
                    }
                    if (v0 & LIT_HI_MASK) == 0 {
                        let p0 = swar_pack4_lit(v0);
                        dst[d..d + 4].copy_from_slice(&p0.to_le_bytes());
                        d += 4;
                        wi += 4;
                        continue;
                    }
                    // Process first 4 codes individually
                    let mut hit_evac = None;
                    for k in 0..4usize {
                        let c = ((v0 >> (k * 16)) & 0xFFFF) as usize;
                        if c < 256 {
                            dst[d] = c as u8;
                            d += 1;
                        } else {
                            let len = widths[c];
                            if len == LONG {
                                let value = long_word(&slots[c], long);
                                let end = d + value.len();
                                if end > n {
                                    let _ = tape;
                                    out[d..n].copy_from_slice(&value[..n - d]);
                                    return finish_out(n, n, out);
                                }
                                if end + (cnt - (wi + k) - 1) * INLINE > safe_top {
                                    hit_evac = Some((wi + k, c));
                                    break;
                                }
                                dst[d..end].copy_from_slice(value);
                                d = end;
                            } else {
                                dst[d..d + INLINE].copy_from_slice(&slots[c]);
                                d += usize::from(len);
                            }
                        }
                    }
                    if let Some((cur_wi, c)) = hit_evac {
                        let _ = (dst, tape);
                        let value = long_word(&slots[c], long);
                        let end = d + value.len();
                        let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                            next_page,
                            &out[base + (cur_wi + 1) * 2..base + cnt * 2],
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
                        out[d..end].copy_from_slice(value);
                        return spell_evac_packed_stock::<SWAR_LIT>(
                            links, evac_codes, end, slots, widths, long, n, out,
                        );
                    }
                    wi += 4;
                }
            } else {
                while wi + 4 <= cnt {
                    let off = wi * 2;
                    let v0 = u64::from_le_bytes(page_bytes[off..off + 8].try_into().unwrap());
                    let mut hit_evac = None;
                    for k in 0..4usize {
                        let c = ((v0 >> (k * 16)) & 0xFFFF) as usize;
                        let len = widths[c];
                        if len == LONG {
                            let value = long_word(&slots[c], long);
                            let end = d + value.len();
                            if end > n {
                                let _ = tape;
                                out[d..n].copy_from_slice(&value[..n - d]);
                                return finish_out(n, n, out);
                            }
                            if end + (cnt - (wi + k) - 1) * INLINE > safe_top {
                                hit_evac = Some((wi + k, c));
                                break;
                            }
                            dst[d..end].copy_from_slice(value);
                            d = end;
                        } else {
                            dst[d..d + INLINE].copy_from_slice(&slots[c]);
                            d += usize::from(len);
                        }
                    }
                    if let Some((cur_wi, c)) = hit_evac {
                        let _ = (dst, tape);
                        let value = long_word(&slots[c], long);
                        let end = d + value.len();
                        let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                            next_page,
                            &out[base + (cur_wi + 1) * 2..base + cnt * 2],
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
                        out[d..end].copy_from_slice(value);
                        return spell_evac_packed_stock::<SWAR_LIT>(
                            links, evac_codes, end, slots, widths, long, n, out,
                        );
                    }
                    wi += 4;
                }
            }
            // Tail codes (< 8 or < 4)
            let mut hit_evac = None;
            while wi < cnt {
                let off = wi * 2;
                let c = u16::from_le_bytes([page_bytes[off], page_bytes[off + 1]]) as usize;
                let len = widths[c];
                if len == LONG {
                    let value = long_word(&slots[c], long);
                    let end = d + value.len();
                    if end > n {
                        let _ = tape;
                        out[d..n].copy_from_slice(&value[..n - d]);
                        return finish_out(n, n, out);
                    }
                    if end + (cnt - wi - 1) * INLINE > safe_top {
                        hit_evac = Some((wi, c));
                        break;
                    }
                    dst[d..end].copy_from_slice(value);
                    d = end;
                } else {
                    dst[d..d + INLINE].copy_from_slice(&slots[c]);
                    d += usize::from(len);
                }
                wi += 1;
            }
            if let Some((cur_wi, c)) = hit_evac {
                let _ = (dst, tape);
                let value = long_word(&slots[c], long);
                let end = d + value.len();
                let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                    next_page,
                    &out[base + (cur_wi + 1) * 2..base + cnt * 2],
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
                out[d..end].copy_from_slice(value);
                return spell_evac_packed_stock::<SWAR_LIT>(
                    links, evac_codes, end, slots, widths, long, n, out,
                );
            }
            p = next_p;
        }
    }
    finish_out(d, n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_packed_stock<const SWAR_LIT: bool>(
    evac_words: &[u32],
    total_codes: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let mut wi = 0usize;
    let out_slice = out.as_mut_slice();
    if SWAR_LIT {
        while wi + 8 <= total_codes && d + 128 <= n {
            let i = wi >> 1;
            let v0 = u64::from(evac_words[i]) | (u64::from(evac_words[i + 1]) << 32);
            let v1 = u64::from(evac_words[i + 2]) | (u64::from(evac_words[i + 3]) << 32);
            if ((v0 | v1) & LIT_HI_MASK) == 0 {
                let p0 = swar_pack4_lit(v0);
                let p1 = swar_pack4_lit(v1);
                let p01 = u64::from(p0) | (u64::from(p1) << 32);
                out_slice[d..d + 8].copy_from_slice(&p01.to_le_bytes());
                d += 8;
                wi += 8;
                continue;
            }
            if (v0 & LIT_HI_MASK) == 0 {
                let p0 = swar_pack4_lit(v0);
                out_slice[d..d + 4].copy_from_slice(&p0.to_le_bytes());
                d += 4;
                wi += 4;
                continue;
            }
            let mut broke = false;
            for k in 0..4usize {
                let c = ((v0 >> (k * 16)) & 0xFFFF) as usize;
                if c < 256 {
                    out_slice[d] = c as u8;
                    d += 1;
                } else {
                    let len = widths[c];
                    if len == LONG {
                        let value = long_word(&slots[c], long);
                        if d + value.len() > n {
                            out_slice[d..n].copy_from_slice(&value[..n - d]);
                            return finish_out(n, n, out);
                        }
                        out_slice[d..d + value.len()].copy_from_slice(value);
                        d += value.len();
                        if d + 128 > n {
                            wi = wi + k + 1;
                            broke = true;
                            break;
                        }
                    } else {
                        out_slice[d..d + INLINE].copy_from_slice(&slots[c]);
                        d += usize::from(len);
                    }
                }
            }
            if broke {
                break;
            }
            wi += 4;
        }
    } else {
        while wi + 4 <= total_codes && d + 64 <= n {
            let i = wi >> 1;
            let v0 = u64::from(evac_words[i]) | (u64::from(evac_words[i + 1]) << 32);
            let mut broke = false;
            for k in 0..4usize {
                let c = ((v0 >> (k * 16)) & 0xFFFF) as usize;
                let len = widths[c];
                if len == LONG {
                    let value = long_word(&slots[c], long);
                    if d + value.len() > n {
                        out_slice[d..n].copy_from_slice(&value[..n - d]);
                        return finish_out(n, n, out);
                    }
                    out_slice[d..d + value.len()].copy_from_slice(value);
                    d += value.len();
                    if d + 64 > n {
                        wi = wi + k + 1;
                        broke = true;
                        break;
                    }
                } else {
                    out_slice[d..d + INLINE].copy_from_slice(&slots[c]);
                    d += usize::from(len);
                }
            }
            if broke {
                break;
            }
            wi += 4;
        }
    }
    while wi < total_codes {
        if d >= n {
            break;
        }
        let w = evac_words[wi >> 1];
        let c = if (wi & 1) == 0 {
            (w & 0xFFFF) as usize
        } else {
            (w >> 16) as usize
        };
        wi += 1;
        let len = widths[c];
        if len == LONG {
            let value = long_word(&slots[c], long);
            if d + value.len() > n {
                out_slice[d..n].copy_from_slice(&value[..n - d]);
                return finish_out(n, n, out);
            }
            out_slice[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        } else {
            out_slice[d..d + INLINE].copy_from_slice(&slots[c]);
            d += usize::from(len);
        }
    }
    finish_out(d, n, out)
}

// =============================================================================
// ARMS A3, A4, A5: Width-Stratified Self-Describing `slot8` (8 KiB / 16 KiB L1d)
// + SWAR 4/8-literal + Branchless `u128` Pair (A3) / Quad (A4, A5) Coalescing
// + Packed `2×u16`-in-`u32` Evacuation.
// =============================================================================

/// Spell four `slot8` codes (`c0..c3 < SLOT8_CAP`) using branchless `u128` pair (QUAD=false)
/// or adaptive 4-word `u128` quad coalescing (QUAD=true).
/// Safety invariant: `dst` has at least `d + 32` bytes available.
#[inline(always)]
fn spell_quad_slot8<const QUAD: bool>(v: u64, slot8: &[u64; SLOT8_CAP], dst: &mut [u8], d: usize) -> usize {
    let x0 = slot8[(v as usize) & SLOT8_MASK];
    let x1 = slot8[((v >> 16) as usize) & SLOT8_MASK];
    let x2 = slot8[((v >> 32) as usize) & SLOT8_MASK];
    let x3 = slot8[((v >> 48) as usize) & SLOT8_MASK];
    let l0 = (x0 >> 56) as usize;
    let l1 = (x1 >> 56) as usize;
    let l2 = (x2 >> 56) as usize;
    let l3 = (x3 >> 56) as usize;
    const PAYLOAD: u64 = 0x00FF_FFFF_FFFF_FFFF;
    let m01 = u128::from(x0 & PAYLOAD) | (u128::from(x1 & PAYLOAD) << (l0 << 3));
    let m23 = u128::from(x2 & PAYLOAD) | (u128::from(x3 & PAYLOAD) << (l2 << 3));
    let l01 = l0 + l1;
    let l23 = l2 + l3;
    if QUAD && l01 + l23 <= 16 {
        let m0123 = m01 | (m23 << (l01 << 3));
        dst[d..d + 16].copy_from_slice(&m0123.to_le_bytes());
        d + l01 + l23
    } else {
        dst[d..d + 16].copy_from_slice(&m01.to_le_bytes());
        let d2 = d + l01;
        dst[d2..d2 + 16].copy_from_slice(&m23.to_le_bytes());
        d2 + l23
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(in crate::open) fn spell_strat_u16<const N: usize, const PAGE_CODES: usize, const QUAD: bool>(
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
    let slot8: &[u64; SLOT8_CAP] = &strat.slot8;
    let slot16: &[[u8; INLINE]] = &strat.slot16;
    let long_spans: &[(u32, u32)] = &strat.long_spans;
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
            // Margin: `cnt * 16 + 16 <= safe_top` guarantees every 16-byte overlapping store
            // (including `spell_quad_slot8` writing up to `d + 30`) stays strictly inside `dst[..safe_top]`.
            if d + cnt * INLINE + INLINE > safe_top {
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
                return spell_evac_packed_strat::<QUAD>(links, evac_codes, d, strat, long, n, out);
            }
            let (dst, tape) = out.split_at_mut(safe_top);
            let page_bytes = &tape[base - safe_top..base - safe_top + cnt * 2];
            let mut wi = 0usize;
            while wi + 8 <= cnt {
                let off = wi * 2;
                let v0 = u64::from_le_bytes(page_bytes[off..off + 8].try_into().unwrap());
                let v1 = u64::from_le_bytes(page_bytes[off + 8..off + 16].try_into().unwrap());
                if ((v0 | v1) & LIT_HI_MASK) == 0 {
                    let p0 = swar_pack4_lit(v0);
                    let p1 = swar_pack4_lit(v1);
                    let p01 = u64::from(p0) | (u64::from(p1) << 32);
                    dst[d..d + 8].copy_from_slice(&p01.to_le_bytes());
                    d += 8;
                    wi += 8;
                    continue;
                }
                if (v0 & LIT_HI_MASK) == 0 {
                    let p0 = swar_pack4_lit(v0);
                    dst[d..d + 4].copy_from_slice(&p0.to_le_bytes());
                    d += 4;
                    wi += 4;
                    continue;
                }
                if (v0 & SLOT8_HI_MASK) == 0 {
                    d = spell_quad_slot8::<QUAD>(v0, slot8, dst, d);
                    wi += 4;
                    continue;
                }
                // Mixed quad: contains at least one slot16 or LONG code
                let mut hit_evac = None;
                for k in 0..4usize {
                    let c = ((v0 >> (k * 16)) & 0xFFFF) as usize;
                    if c < 256 {
                        dst[d] = c as u8;
                        d += 1;
                    } else if c < SLOT8_CAP {
                        let x = slot8[c & SLOT8_MASK];
                        dst[d..d + 8].copy_from_slice(&x.to_le_bytes());
                        d += (x >> 56) as usize;
                    } else if c < cut_long {
                        let s = slot16[c - SLOT8_CAP];
                        dst[d..d + INLINE].copy_from_slice(&s);
                        d += usize::from(s[15]);
                    } else {
                        let (st, en) = long_spans[c - cut_long];
                        let value = &long[st as usize..en as usize];
                        let end = d + value.len();
                        if end > n {
                            let _ = tape;
                            out[d..n].copy_from_slice(&value[..n - d]);
                            return finish_out(n, n, out);
                        }
                        if end + (cnt - (wi + k) - 1) * INLINE + INLINE > safe_top {
                            hit_evac = Some((wi + k, st, en));
                            break;
                        }
                        dst[d..end].copy_from_slice(value);
                        d = end;
                    }
                }
                if let Some((cur_wi, st, en)) = hit_evac {
                    let _ = (dst, tape);
                    let value = &long[st as usize..en as usize];
                    let end = d + value.len();
                    let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                        next_page,
                        &out[base + (cur_wi + 1) * 2..base + cnt * 2],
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
                    out[d..end].copy_from_slice(value);
                    return spell_evac_packed_strat::<QUAD>(
                        links, evac_codes, end, strat, long, n, out,
                    );
                }
                wi += 4;
            }
            // Handle 4-code block if remaining >= 4
            if wi + 4 <= cnt {
                let off = wi * 2;
                let v0 = u64::from_le_bytes(page_bytes[off..off + 8].try_into().unwrap());
                if (v0 & LIT_HI_MASK) == 0 {
                    let p0 = swar_pack4_lit(v0);
                    dst[d..d + 4].copy_from_slice(&p0.to_le_bytes());
                    d += 4;
                    wi += 4;
                } else if (v0 & SLOT8_HI_MASK) == 0 {
                    d = spell_quad_slot8::<QUAD>(v0, slot8, dst, d);
                    wi += 4;
                }
            }
            let mut hit_evac = None;
            while wi < cnt {
                let off = wi * 2;
                let c = u16::from_le_bytes([page_bytes[off], page_bytes[off + 1]]) as usize;
                if c < 256 {
                    dst[d] = c as u8;
                    d += 1;
                } else if c < SLOT8_CAP {
                    let x = slot8[c & SLOT8_MASK];
                    dst[d..d + 8].copy_from_slice(&x.to_le_bytes());
                    d += (x >> 56) as usize;
                } else if c < cut_long {
                    let s = slot16[c - SLOT8_CAP];
                    dst[d..d + INLINE].copy_from_slice(&s);
                    d += usize::from(s[15]);
                } else {
                    let (st, en) = long_spans[c - cut_long];
                    let value = &long[st as usize..en as usize];
                    let end = d + value.len();
                    if end > n {
                        let _ = tape;
                        out[d..n].copy_from_slice(&value[..n - d]);
                        return finish_out(n, n, out);
                    }
                    if end + (cnt - wi - 1) * INLINE + INLINE > safe_top {
                        hit_evac = Some((wi, st, en));
                        break;
                    }
                    dst[d..end].copy_from_slice(value);
                    d = end;
                }
                wi += 1;
            }
            if let Some((cur_wi, st, en)) = hit_evac {
                let _ = (dst, tape);
                let value = &long[st as usize..en as usize];
                let end = d + value.len();
                let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                    next_page,
                    &out[base + (cur_wi + 1) * 2..base + cnt * 2],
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
                out[d..end].copy_from_slice(value);
                return spell_evac_packed_strat::<QUAD>(
                    links, evac_codes, end, strat, long, n, out,
                );
            }
            p = next_p;
        }
    }
    finish_out(d, n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_packed_strat<const QUAD: bool>(
    evac_words: &[u32],
    total_codes: usize,
    mut d: usize,
    strat: &StratDict,
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let slot8: &[u64; SLOT8_CAP] = &strat.slot8;
    let slot16: &[[u8; INLINE]] = &strat.slot16;
    let long_spans: &[(u32, u32)] = &strat.long_spans;
    let cut_long = strat.cut_long;
    let mut wi = 0usize;
    let out_slice = out.as_mut_slice();

    // Fast loop: `d + 64 <= n` guarantees `out_slice` (len >= n + 16) has >= 80 bytes free.
    while wi + 8 <= total_codes && d + 64 <= n {
        let i = wi >> 1;
        let v0 = u64::from(evac_words[i]) | (u64::from(evac_words[i + 1]) << 32);
        let v1 = u64::from(evac_words[i + 2]) | (u64::from(evac_words[i + 3]) << 32);
        if ((v0 | v1) & LIT_HI_MASK) == 0 {
            let p0 = swar_pack4_lit(v0);
            let p1 = swar_pack4_lit(v1);
            let p01 = u64::from(p0) | (u64::from(p1) << 32);
            out_slice[d..d + 8].copy_from_slice(&p01.to_le_bytes());
            d += 8;
            wi += 8;
            continue;
        }
        if (v0 & LIT_HI_MASK) == 0 {
            let p0 = swar_pack4_lit(v0);
            out_slice[d..d + 4].copy_from_slice(&p0.to_le_bytes());
            d += 4;
            wi += 4;
            continue;
        }
        if (v0 & SLOT8_HI_MASK) == 0 {
            d = spell_quad_slot8::<QUAD>(v0, slot8, out_slice, d);
            wi += 4;
            continue;
        }
        let mut broke = false;
        for k in 0..4usize {
            let c = ((v0 >> (k * 16)) & 0xFFFF) as usize;
            if c < 256 {
                out_slice[d] = c as u8;
                d += 1;
            } else if c < SLOT8_CAP {
                let x = slot8[c & SLOT8_MASK];
                out_slice[d..d + 8].copy_from_slice(&x.to_le_bytes());
                d += (x >> 56) as usize;
            } else if c < cut_long {
                let s = slot16[c - SLOT8_CAP];
                out_slice[d..d + INLINE].copy_from_slice(&s);
                d += usize::from(s[15]);
            } else {
                let (st, en) = long_spans[c - cut_long];
                let value = &long[st as usize..en as usize];
                if d + value.len() > n {
                    out_slice[d..n].copy_from_slice(&value[..n - d]);
                    return finish_out(n, n, out);
                }
                out_slice[d..d + value.len()].copy_from_slice(value);
                d += value.len();
                if d + 64 > n {
                    wi = wi + k + 1;
                    broke = true;
                    break;
                }
            }
        }
        if broke {
            break;
        }
        wi += 4;
    }

    // Exact clamping scalar tail for remaining codes / near `n`
    while wi < total_codes {
        if d >= n {
            break;
        }
        let w = evac_words[wi >> 1];
        let c = if (wi & 1) == 0 {
            (w & 0xFFFF) as usize
        } else {
            (w >> 16) as usize
        };
        wi += 1;
        if c < 256 {
            out_slice[d] = c as u8;
            d += 1;
        } else if c < SLOT8_CAP {
            let x = slot8[c & SLOT8_MASK];
            out_slice[d..d + 8].copy_from_slice(&x.to_le_bytes());
            d += (x >> 56) as usize;
        } else if c < cut_long {
            let s = slot16[c - SLOT8_CAP];
            out_slice[d..d + INLINE].copy_from_slice(&s);
            d += usize::from(s[15]);
        } else {
            let (st, en) = long_spans[c - cut_long];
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

#[inline]
fn finish_out(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    crate::open::repeat(n, out);
    true
}
