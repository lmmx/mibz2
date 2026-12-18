// Appended into `src/open/out_tail_tour.rs` inside isolated staged builds (`--cfg arm_wspell`).
// 100% safe Rust (`#![forbid(unsafe_code)]`, inherits file-level attribute from out_tail_tour.rs).
// Constituent `S`: #3481 W_SPELL_V4 (16-code register-packed wide-bitmask collective spelling +
// packed-u16 dead-edges evacuation).

/// Packs arbitrary streams of `u16` codes as 2x`u16` per `u32` into dead `edges[]`
/// (halving evacuation write & read memory traffic from 4 B/code to 2 B/code).
#[cfg(feature = "arm-wspell")]
struct PackedEvacWriter<'a> {
    dst: &'a mut [u32],
    words: usize,
    codes: usize,
    pending: u32,
}

#[cfg(feature = "arm-wspell")]
impl<'a> PackedEvacWriter<'a> {
    #[inline(always)]
    fn new(dst: &'a mut [u32]) -> Self {
        Self {
            dst,
            words: 0,
            codes: 0,
            pending: 0,
        }
    }

    #[inline(always)]
    fn push_le_bytes(&mut self, bytes: &[u8]) {
        debug_assert_eq!(bytes.len() & 1, 0);
        let mut i = 0usize;
        if (self.codes & 1) != 0 && i + 2 <= bytes.len() {
            let c = u16::from_le_bytes([bytes[0], bytes[1]]);
            self.dst[self.words] = self.pending | (u32::from(c) << 16);
            self.words += 1;
            self.codes += 1;
            i = 2;
        }
        let rem = &bytes[i..];
        let mut chunks = rem.chunks_exact(4);
        for ch in &mut chunks {
            self.dst[self.words] = u32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]);
            self.words += 1;
            self.codes += 2;
        }
        let tail = chunks.remainder();
        if tail.len() == 2 {
            self.pending = u32::from(u16::from_le_bytes([tail[0], tail[1]]));
            self.codes += 1;
        }
    }

    #[inline(always)]
    fn finish(self) -> usize {
        if (self.codes & 1) != 0 {
            self.dst[self.words] = self.pending;
        }
        self.codes
    }
}

#[cfg(feature = "arm-wspell")]
impl Arena {
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evacuate_packed_from_out(
        &self,
        cur_page: u16,
        cur_start_code: usize,
        cur_cnt: usize,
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
        let mut w = PackedEvacWriter::new(edges_buf);
        if cur_start_code < cur_cnt {
            let base = page_start(n, cur_page, U16_PAGE_BYTES);
            w.push_le_bytes(&out[base + cur_start_code * 2..base + cur_cnt * 2]);
        }
        let mut p = next_in_cur;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                PAGE_CODES
            };
            let base = page_start(n, p, U16_PAGE_BYTES);
            w.push_le_bytes(&out[base..base + cnt * 2]);
            p = self.next_page[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let cnt = if q == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let base = page_start(n, q, U16_PAGE_BYTES);
                w.push_le_bytes(&out[base..base + cnt * 2]);
                q = self.next_page[usize::from(q)];
            }
        }
        w.finish()
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_wide_u16(
        &self,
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
        let dict_len = widths.len().min(slots.len());
        let widths = &widths[..dict_len];
        let slots = &slots[..dict_len];

        let mut d = 0usize;
        let mut low32 = [0u8; 32];

        enum EvacAction<'a> {
            None,
            Clamp(&'a [u8]),
            Evac {
                page: u16,
                start_code: usize,
                cnt: usize,
                idx: usize,
                next_p: u16,
                pending_long: Option<&'a [u8]>,
            },
        }

        let action = {
            let (front, tail) = out.split_at_mut(safe_top);
            let mut evac = EvacAction::None;

            'outer: for (idx, &seg) in path.iter().enumerate() {
                let mut p = seg_head[seg];
                while p != NONE_PAGE {
                    let cnt = if p == seg_tail[seg] {
                        usize::from(seg_tail_len[seg])
                    } else {
                        PAGE_CODES
                    };
                    let next_p = self.next_page[usize::from(p)];
                    if d + cnt * INLINE > safe_top {
                        evac = EvacAction::Evac {
                            page: p,
                            start_code: 0,
                            cnt,
                            idx,
                            next_p,
                            pending_long: None,
                        };
                        break 'outer;
                    }
                    let rel_base = page_start(n, p, U16_PAGE_BYTES) - safe_top;
                    let page_bytes = &tail[rel_base..rel_base + cnt * 2];

                    let full_chunks = cnt / 16;
                    for ci in 0..full_chunks {
                        let chunk_base = ci * 16;
                        let raw32: &[u8; 32] =
                            page_bytes[ci * 32..ci * 32 + 32].try_into().unwrap();
                        let mut codes = [0u16; 16];
                        for q in 0..4 {
                            let v = u64::from_le_bytes(
                                raw32[q * 8..q * 8 + 8].try_into().unwrap(),
                            );
                            codes[q * 4] = v as u16;
                            codes[q * 4 + 1] = (v >> 16) as u16;
                            codes[q * 4 + 2] = (v >> 32) as u16;
                            codes[q * 4 + 3] = (v >> 48) as u16;
                        }
                        let mut wide_mask = 0u32;
                        for i in 0..16 {
                            let c = codes[i];
                            low32[i] = c as u8;
                            wide_mask |= u32::from(c >= 256) << i;
                        }
                        if wide_mask == 0 {
                            front[d..d + 16].copy_from_slice(&low32[..16]);
                            d += 16;
                        } else {
                            let mut prev = 0usize;
                            let mut wm = wide_mask;
                            while wm != 0 {
                                let k = wm.trailing_zeros() as usize;
                                front[d..d + INLINE]
                                    .copy_from_slice(&low32[prev..prev + INLINE]);
                                d += k - prev;
                                let w = usize::from(codes[k]);
                                let len = widths[w];
                                if len == LONG {
                                    let wi = chunk_base + k;
                                    let value = long_word(&slots[w], long);
                                    let end = d + value.len();
                                    if end > n {
                                        evac = EvacAction::Clamp(value);
                                        break 'outer;
                                    }
                                    if end + (cnt - wi - 1) * INLINE > safe_top {
                                        evac = EvacAction::Evac {
                                            page: p,
                                            start_code: wi + 1,
                                            cnt,
                                            idx,
                                            next_p,
                                            pending_long: Some(value),
                                        };
                                        break 'outer;
                                    }
                                    front[d..end].copy_from_slice(value);
                                    d = end;
                                } else {
                                    front[d..d + INLINE].copy_from_slice(&slots[w]);
                                    d += usize::from(len);
                                }
                                prev = k + 1;
                                wm &= wm - 1;
                            }
                            if prev < 16 {
                                front[d..d + INLINE]
                                    .copy_from_slice(&low32[prev..prev + INLINE]);
                                d += 16 - prev;
                            }
                        }
                    }

                    for wi in (full_chunks * 16)..cnt {
                        let w = usize::from(u16::from_le_bytes([
                            page_bytes[2 * wi],
                            page_bytes[2 * wi + 1],
                        ]));
                        let len = widths[w];
                        if len == LONG {
                            let value = long_word(&slots[w], long);
                            let end = d + value.len();
                            if end > n {
                                evac = EvacAction::Clamp(value);
                                break 'outer;
                            }
                            if end + (cnt - wi - 1) * INLINE > safe_top {
                                evac = EvacAction::Evac {
                                    page: p,
                                    start_code: wi + 1,
                                    cnt,
                                    idx,
                                    next_p,
                                    pending_long: Some(value),
                                };
                                break 'outer;
                            }
                            front[d..end].copy_from_slice(value);
                            d = end;
                        } else {
                            front[d..d + INLINE].copy_from_slice(&slots[w]);
                            d += usize::from(len);
                        }
                    }
                    p = next_p;
                }
            }
            evac
        };

        match action {
            EvacAction::None => {
                out.truncate(d.min(n));
                super::repeat(n, out);
                true
            }
            EvacAction::Clamp(value) => {
                out[d..n].copy_from_slice(&value[..n - d]);
                out.truncate(n);
                true
            }
            EvacAction::Evac {
                page,
                start_code,
                cnt,
                idx,
                next_p,
                pending_long,
            } => {
                let evac_codes = self.evacuate_packed_from_out(
                    page,
                    start_code,
                    cnt,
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
                if let Some(value) = pending_long {
                    let end = d + value.len();
                    out[d..end].copy_from_slice(value);
                    d = end;
                }
                spell_evac_wide_packed(links, evac_codes, d, slots, widths, long, n, out)
            }
        }
    }
}

#[cfg(feature = "arm-wspell")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_wide_packed(
    packed: &[u32],
    total_codes: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let dict_len = widths.len().min(slots.len());
    let widths = &widths[..dict_len];
    let slots = &slots[..dict_len];

    let mut code_idx = 0usize;
    let mut low32 = [0u8; 32];

    while code_idx + 16 <= total_codes && d + 16 * INLINE <= n {
        let widx = code_idx >> 1;
        let words8: &[u32; 8] = packed[widx..widx + 8].try_into().unwrap();
        let mut codes = [0u16; 16];
        for i in 0..8 {
            let pair = words8[i];
            codes[2 * i] = pair as u16;
            codes[2 * i + 1] = (pair >> 16) as u16;
        }
        let mut wide_mask = 0u32;
        for i in 0..16 {
            let c = codes[i];
            low32[i] = c as u8;
            wide_mask |= u32::from(c >= 256) << i;
        }
        if wide_mask == 0 {
            out[d..d + 16].copy_from_slice(&low32[..16]);
            d += 16;
        } else {
            let mut prev = 0usize;
            let mut wm = wide_mask;
            while wm != 0 {
                let k = wm.trailing_zeros() as usize;
                out[d..d + INLINE].copy_from_slice(&low32[prev..prev + INLINE]);
                d += k - prev;
                let w = usize::from(codes[k]);
                let len = widths[w];
                if len == LONG {
                    let value = long_word(&slots[w], long);
                    if d + value.len() > n {
                        out[d..n].copy_from_slice(&value[..n - d]);
                        out.truncate(n);
                        return true;
                    }
                    out[d..d + value.len()].copy_from_slice(value);
                    d += value.len();
                    if d + (16 - k - 1) * INLINE > n {
                        code_idx += k + 1;
                        return spell_evac_tail_packed(
                            packed, code_idx, total_codes, d, slots, widths, long, n, out,
                        );
                    }
                } else {
                    out[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(len);
                }
                prev = k + 1;
                wm &= wm - 1;
            }
            if prev < 16 {
                out[d..d + INLINE].copy_from_slice(&low32[prev..prev + INLINE]);
                d += 16 - prev;
            }
        }
        code_idx += 16;
    }

    spell_evac_tail_packed(
        packed, code_idx, total_codes, d, slots, widths, long, n, out,
    )
}

#[cfg(feature = "arm-wspell")]
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_tail_packed(
    packed: &[u32],
    mut code_idx: usize,
    total_codes: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    while code_idx < total_codes {
        if d >= n {
            break;
        }
        let pair = packed[code_idx >> 1];
        let w = if (code_idx & 1) == 0 {
            (pair & 0xFFFF) as usize
        } else {
            (pair >> 16) as usize
        };
        code_idx += 1;
        let len = widths[w];
        if len == LONG {
            let value = long_word(&slots[w], long);
            if d + value.len() > n {
                out[d..n].copy_from_slice(&value[..n - d]);
                out.truncate(n);
                return true;
            }
            out[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        } else {
            out[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        }
    }
    out.truncate(d.min(n));
    super::repeat(n, out);
    true
}
