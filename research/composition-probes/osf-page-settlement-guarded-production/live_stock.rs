// Guarded stock-dictionary settled speller (arm `settle`), included inside `out_tail_tour.rs`.
// Uses worker-local `crate::page_cursor::Cursor` with zero TLS, zero grants, and zero per-block
// allocation (borrows `Scratch.rle_runs`). Safe Rust only.

impl Arena {
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn live_out_u16_v2<const FLAT_LONG: bool>(
        &self,
        st: &mut crate::page_cursor::Cursor<'_>,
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
    ) -> Option<u32> {
        let mut d = 0usize;
        let mut cur_buf = [0u16; PAGE_CODES];

        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if cnt == PAGE_CODES {
                    read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut cur_buf);
                } else {
                    read_u16_slice_le(&out[base..base + cnt * 2], &mut cur_buf[..cnt]);
                }
                if d + cnt * INLINE > safe_top {
                    let evac_len = self.evacuate_to_edges(
                        &cur_buf[..cnt],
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
                    return live_evac::<FLAT_LONG>(
                        st,
                        &links[..evac_len],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                for (wi, &word) in cur_buf[..cnt].iter().enumerate() {
                    let w = usize::from(word);
                    let len = widths[w];
                    if len == LONG {
                        let value = long_word(&slots[w], long);
                        let extra = usize::from(FLAT_LONG);
                        let end = d + value.len() + extra;
                        if st.raw_pos(end) > n || end > 2 * n {
                            return None;
                        }
                        if end + (cnt - wi - 1) * INLINE > safe_top {
                            let evac_len = self.evacuate_to_edges(
                                &cur_buf[wi + 1..cnt],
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
                            out[d..d + value.len()].copy_from_slice(value);
                            if FLAT_LONG {
                                out[d + value.len()] = slots[w][8];
                            }
                            return live_evac::<FLAT_LONG>(
                                st,
                                &links[..evac_len],
                                end,
                                slots,
                                widths,
                                long,
                                n,
                                out,
                            );
                        }
                        out[d..d + value.len()].copy_from_slice(value);
                        if FLAT_LONG {
                            out[d + value.len()] = slots[w][8];
                        }
                        d = end;
                    } else {
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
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
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn live_evac<const FLAT_LONG: bool>(
    st: &mut crate::page_cursor::Cursor<'_>,
    all: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    raw_n: usize,
    out: &mut Vec<u8>,
) -> Option<u32> {
    for evac in all.chunks(PAGE_CODES) {
        let n = st.ceiling(raw_n);
        if n > 2 * raw_n {
            return None;
        }
        if out.len() < n + INLINE {
            out.reserve_exact(n + INLINE - out.len());
            out.resize(n + INLINE, 0);
        }
        for &word in evac {
            if d >= n {
                return None;
            }
            let w = word as usize;
            let len = widths[w];
            if len == LONG {
                let value = long_word(&slots[w], long);
                let extra = usize::from(FLAT_LONG);
                if d + value.len() + extra > n {
                    return None;
                }
                out[d..d + value.len()].copy_from_slice(value);
                if FLAT_LONG {
                    out[d + value.len()] = slots[w][8];
                }
                d += value.len() + extra;
            } else {
                out[d..d + INLINE].copy_from_slice(&slots[w]);
                d += usize::from(len);
            }
        }
        if !st.page(out, &mut d, None, raw_n) {
            return None;
        }
    }
    st.complete(out, d, raw_n)
}
