// Appended into `src/open/out_tail_tour.rs` inside the isolated scratch build.
// 100% safe Rust (`#![forbid(unsafe_code)]`).

const CRC_TILE: usize = 32 << 10;

#[inline(always)]
fn flush_crc_tiles(
    out: &[u8],
    d: usize,
    crc_state: &mut u32,
    crc_at: &mut usize,
    kernels: crate::Kernels,
) {
    while d - *crc_at >= CRC_TILE {
        *crc_state = crate::crc::update_with(*crc_state, &out[*crc_at..*crc_at + CRC_TILE], kernels);
        *crc_at += CRC_TILE;
    }
}

#[inline]
fn finish_ext<const TILE_CRC: bool>(
    d: usize,
    n: usize,
    out: &mut Vec<u8>,
    mut crc_state: u32,
    crc_at: usize,
    kernels: crate::Kernels,
) -> Option<u32> {
    out.truncate(d.min(n));
    let repeated = out.len() < n;
    super::repeat(n, out);
    if TILE_CRC {
        if repeated {
            Some(crate::crc::crc32(out, kernels))
        } else {
            crc_state = crate::crc::update_with(crc_state, &out[crc_at..], kernels);
            Some(!crc_state)
        }
    } else {
        None
    }
}

impl Arena {
    /// Compile-time-specialized OSF out-tail tour supporting optional L2-hot 32 KiB Tile-CRC
    /// and optional 16-code Register-Packed Wide-Bitmask Collective Spelling.
    ///
    /// Returns:
    /// - `None`: phase-1 precondition / cycle check failed (caller falls back, `edges` restored)
    /// - `Some(crc_opt)`: phase 2 completed; `crc_opt` is `Some(crc)` when `TILE_CRC` is true.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_ext(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
        tile_crc: bool,
        wide_spell: bool,
        kernels: crate::Kernels,
        census: &mut super::interval_rle::CensusStats,
    ) -> Option<Option<u32>> {
        if !eligible {
            return None;
        }
        match (tile_crc, wide_spell) {
            (false, false) => self.try_walk_spec::<false, false>(
                links, root, bits, slots, widths, long, size, out, kernels, census,
            ),
            (true, false) => self.try_walk_spec::<true, false>(
                links, root, bits, slots, widths, long, size, out, kernels, census,
            ),
            (false, true) => self.try_walk_spec::<false, true>(
                links, root, bits, slots, widths, long, size, out, kernels, census,
            ),
            (true, true) => self.try_walk_spec::<true, true>(
                links, root, bits, slots, widths, long, size, out, kernels, census,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn try_walk_spec<const TILE_CRC: bool, const WIDE_SPELL: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        kernels: crate::Kernels,
        census: &mut super::interval_rle::CensusStats,
    ) -> Option<Option<u32>> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return None;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return None;
        }
        if out.len() < n + INLINE {
            out.resize(n + INLINE, 0);
        }
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];

        let t1 = if cfg!(diag) {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let phase1 = self.run_out_u16_v2(
            links,
            &initial,
            root,
            bits,
            stop,
            n,
            max_pages,
            out,
            &mut seg_head,
            &mut seg_tail,
            &mut seg_tail_len,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        if let Some(t) = t1 {
            census.ns_tour_phase1 += t.elapsed().as_nanos() as u64;
        }
        let (path, num_pages) = phase1?;
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;

        let t2 = if cfg!(diag) {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let crc_opt = if WIDE_SPELL {
            self.spell_out_wide_u16::<TILE_CRC>(
                &path,
                &seg_head,
                &seg_tail,
                &seg_tail_len,
                back_top,
                slots,
                widths,
                long,
                n,
                out,
                links,
                kernels,
                census,
            )
        } else {
            self.spell_out_stock_ext::<TILE_CRC>(
                &path,
                &seg_head,
                &seg_tail,
                &seg_tail_len,
                back_top,
                slots,
                widths,
                long,
                n,
                out,
                links,
                kernels,
            )
        };
        if let Some(t) = t2 {
            census.ns_tour_spell_crc += t.elapsed().as_nanos() as u64;
        }
        Some(crc_opt)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_stock_ext<const TILE_CRC: bool>(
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
        kernels: crate::Kernels,
    ) -> Option<u32> {
        let mut d = 0usize;
        let mut crc_state = !0u32;
        let mut crc_at = 0usize;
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
                    return spell_evac_stock_ext::<TILE_CRC>(
                        &links[..evac_len],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                        crc_state,
                        crc_at,
                        kernels,
                    );
                }
                for (wi, &word) in cur_buf[..cnt].iter().enumerate() {
                    let w = usize::from(word);
                    let len = widths[w];
                    if len == LONG {
                        let value = long_word(&slots[w], long);
                        let end = d + value.len();
                        if end > n {
                            out[d..n].copy_from_slice(&value[..n - d]);
                            return finish_ext::<TILE_CRC>(n, n, out, crc_state, crc_at, kernels);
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
                            out[d..end].copy_from_slice(value);
                            if TILE_CRC {
                                flush_crc_tiles(out, end, &mut crc_state, &mut crc_at, kernels);
                            }
                            return spell_evac_stock_ext::<TILE_CRC>(
                                &links[..evac_len],
                                end,
                                slots,
                                widths,
                                long,
                                n,
                                out,
                                crc_state,
                                crc_at,
                                kernels,
                            );
                        }
                        out[d..end].copy_from_slice(value);
                        d = end;
                    } else {
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    }
                }
                if TILE_CRC && d - crc_at >= CRC_TILE {
                    flush_crc_tiles(out, d, &mut crc_state, &mut crc_at, kernels);
                }
                p = next_p;
            }
        }
        finish_ext::<TILE_CRC>(d, n, out, crc_state, crc_at, kernels)
    }

    /// 16-Code Register-Packed Wide-Bitmask Collective Spelling on OSF's existing `u16` pages
    /// (zero Phase-1 packing cost, zero extra memory).
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_wide_u16<const TILE_CRC: bool>(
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
        kernels: crate::Kernels,
        census: &mut super::interval_rle::CensusStats,
    ) -> Option<u32> {
        let mut d = 0usize;
        let mut crc_state = !0u32;
        let mut crc_at = 0usize;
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
                    return spell_evac_wide_u32::<TILE_CRC>(
                        &links[..evac_len],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                        crc_state,
                        crc_at,
                        kernels,
                        census,
                    );
                }

                let full_chunks = cnt / 16;
                let mut low32 = [0u8; 32];
                for ci in 0..full_chunks {
                    let chunk_base = ci * 16;
                    let chunk: &[u16; 16] = cur_buf[chunk_base..chunk_base + 16]
                        .try_into()
                        .unwrap();
                    let mut wide_mask = 0u32;
                    for i in 0..16 {
                        let c = chunk[i];
                        low32[i] = c as u8;
                        wide_mask |= u32::from(c >= 256) << i;
                    }
                    if cfg!(census) {
                        census.wide_chunks_total += 1;
                        if wide_mask == 0 {
                            census.wide_chunks_all_lit += 1;
                        } else {
                            census.wide_steps_non_lit += wide_mask.count_ones() as usize;
                        }
                    }
                    if wide_mask == 0 {
                        out[d..d + 16].copy_from_slice(&low32[..16]);
                        d += 16;
                    } else {
                        let mut prev = 0usize;
                        let mut wm = wide_mask;
                        while wm != 0 {
                            let k = wm.trailing_zeros() as usize;
                            // Branch-free 16B copy of `k - prev` packed literal bytes from L1d low32
                            out[d..d + INLINE].copy_from_slice(&low32[prev..prev + INLINE]);
                            d += k - prev;
                            let w = usize::from(chunk[k]);
                            let len = widths[w];
                            if len == LONG {
                                let wi = chunk_base + k;
                                let value = long_word(&slots[w], long);
                                let end = d + value.len();
                                if end > n {
                                    out[d..n].copy_from_slice(&value[..n - d]);
                                    return finish_ext::<TILE_CRC>(
                                        n, n, out, crc_state, crc_at, kernels,
                                    );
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
                                    out[d..end].copy_from_slice(value);
                                    if TILE_CRC {
                                        flush_crc_tiles(
                                            out,
                                            end,
                                            &mut crc_state,
                                            &mut crc_at,
                                            kernels,
                                        );
                                    }
                                    return spell_evac_wide_u32::<TILE_CRC>(
                                        &links[..evac_len],
                                        end,
                                        slots,
                                        widths,
                                        long,
                                        n,
                                        out,
                                        crc_state,
                                        crc_at,
                                        kernels,
                                        census,
                                    );
                                }
                                out[d..end].copy_from_slice(value);
                                d = end;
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
                }
                // Remainder codes on partial tail page (< 16 codes)
                for wi in (full_chunks * 16)..cnt {
                    let w = usize::from(cur_buf[wi]);
                    let len = widths[w];
                    if len == LONG {
                        let value = long_word(&slots[w], long);
                        let end = d + value.len();
                        if end > n {
                            out[d..n].copy_from_slice(&value[..n - d]);
                            return finish_ext::<TILE_CRC>(n, n, out, crc_state, crc_at, kernels);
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
                            out[d..end].copy_from_slice(value);
                            if TILE_CRC {
                                flush_crc_tiles(out, end, &mut crc_state, &mut crc_at, kernels);
                            }
                            return spell_evac_wide_u32::<TILE_CRC>(
                                &links[..evac_len],
                                end,
                                slots,
                                widths,
                                long,
                                n,
                                out,
                                crc_state,
                                crc_at,
                                kernels,
                                census,
                            );
                        }
                        out[d..end].copy_from_slice(value);
                        d = end;
                    } else {
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    }
                }
                if TILE_CRC && d - crc_at >= CRC_TILE {
                    flush_crc_tiles(out, d, &mut crc_state, &mut crc_at, kernels);
                }
                p = next_p;
            }
        }
        finish_ext::<TILE_CRC>(d, n, out, crc_state, crc_at, kernels)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_stock_ext<const TILE_CRC: bool>(
    evac: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
    mut crc_state: u32,
    mut crc_at: usize,
    kernels: crate::Kernels,
) -> Option<u32> {
    let mut step_since_crc = 0usize;
    for &word in evac {
        if d >= n {
            break;
        }
        let w = word as usize;
        let len = widths[w];
        if len == LONG {
            let value = long_word(&slots[w], long);
            if d + value.len() > n {
                out[d..n].copy_from_slice(&value[..n - d]);
                return finish_ext::<TILE_CRC>(n, n, out, crc_state, crc_at, kernels);
            }
            out[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        } else {
            out[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        }
        if TILE_CRC {
            step_since_crc += 1;
            if step_since_crc == 256 {
                step_since_crc = 0;
                if d - crc_at >= CRC_TILE {
                    flush_crc_tiles(out, d, &mut crc_state, &mut crc_at, kernels);
                }
            }
        }
    }
    finish_ext::<TILE_CRC>(d, n, out, crc_state, crc_at, kernels)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_wide_u32<const TILE_CRC: bool>(
    evac: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
    mut crc_state: u32,
    mut crc_at: usize,
    kernels: crate::Kernels,
    census: &mut super::interval_rle::CensusStats,
) -> Option<u32> {
    let mut idx = 0usize;
    let total = evac.len();
    let mut low32 = [0u8; 32];
    let mut chunks_since_crc = 0usize;

    while idx + 16 <= total && d + 16 * INLINE <= n {
        let chunk: &[u32; 16] = evac[idx..idx + 16].try_into().unwrap();
        let mut wide_mask = 0u32;
        for i in 0..16 {
            let c = chunk[i];
            low32[i] = c as u8;
            wide_mask |= u32::from(c >= 256) << i;
        }
        if cfg!(census) {
            census.wide_chunks_total += 1;
            if wide_mask == 0 {
                census.wide_chunks_all_lit += 1;
            } else {
                census.wide_steps_non_lit += wide_mask.count_ones() as usize;
            }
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
                let w = chunk[k] as usize;
                let len = widths[w];
                if len == LONG {
                    let value = long_word(&slots[w], long);
                    if d + value.len() > n {
                        out[d..n].copy_from_slice(&value[..n - d]);
                        return finish_ext::<TILE_CRC>(n, n, out, crc_state, crc_at, kernels);
                    }
                    out[d..d + value.len()].copy_from_slice(value);
                    d += value.len();
                    if d + (16 - k - 1) * INLINE > n {
                        // Near block end: drop into scalar tail for remaining codes
                        idx += k + 1;
                        return spell_evac_stock_ext::<TILE_CRC>(
                            &evac[idx..],
                            d,
                            slots,
                            widths,
                            long,
                            n,
                            out,
                            crc_state,
                            crc_at,
                            kernels,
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
        idx += 16;
        if TILE_CRC {
            chunks_since_crc += 1;
            if chunks_since_crc == 16 {
                chunks_since_crc = 0;
                if d - crc_at >= CRC_TILE {
                    flush_crc_tiles(out, d, &mut crc_state, &mut crc_at, kernels);
                }
            }
        }
    }

    spell_evac_stock_ext::<TILE_CRC>(
        &evac[idx..],
        d,
        slots,
        widths,
        long,
        n,
        out,
        crc_state,
        crc_at,
        kernels,
    )
}
