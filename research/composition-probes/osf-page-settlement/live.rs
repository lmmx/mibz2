// Local speller derived from src/open/out_tail_tour.rs. Same page safety,
// same wide writes and evacuation. Rebuild rather than reuse on retry.
impl Arena {
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn live_out_u16_v2<const FLAT_LONG: bool>(
        &self,
        st: &mut crate::page_cursor::Cursor,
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
                // Hoisted page invariant: d + cnt * INLINE <= safe_top guarantees no short word
                // in this page can reach safe_top or n.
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
                        if end > n {
                            // A clamped word requires the original lap semantics.
                            return st.retry();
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
                    return st.retry();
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
    st: &mut crate::page_cursor::Cursor,
    all: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    raw_n: usize,
    out: &mut Vec<u8>,
) -> bool {
    for evac in all.chunks(PAGE_CODES) {
        let n = st.ceiling(raw_n);
        if out.len() < n + INLINE {
            out.reserve_exact(n + INLINE - out.len());
            out.resize(n + INLINE, 0)
        }
        for &word in evac {
            // A further word past the nominal bound needs stock replay.
            if d >= n {
                return st.retry();
            }
            let w = word as usize;
            let len = widths[w];
            if len == LONG {
                let value = long_word(&slots[w], long);
                let extra = usize::from(FLAT_LONG);
                if d + value.len() + extra > n {
                    // A clamped word requires the original lap semantics.
                    return st.retry();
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
            return st.retry();
        }
    }
    st.complete(out, d, raw_n)
}
