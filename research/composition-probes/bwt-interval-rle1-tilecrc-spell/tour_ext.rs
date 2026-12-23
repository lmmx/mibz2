// Appended into `src/open/out_tail_tour.rs` inside the isolated scratch build.
// 100% safe Rust (`#![forbid(unsafe_code)]`).

const CRC_TILE: usize = 32 << 10;

#[cold]
#[inline(never)]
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

/// Helper for packing arbitrary streams of `u16` codes as 2x`u16` per `u32` into dead `edges[]`
/// (halving evacuation write & read memory traffic from 4 B/code to 2 B/code).
struct PackedEvacWriter<'a> {
    dst: &'a mut [u32],
    words: usize,
    codes: usize,
    pending: u32,
}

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
        // Fast aligned-pair copy: 4 bytes -> 1 u32 (2 u16 codes)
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

impl Arena {
    /// Compile-time-specialized OSF out-tail tour supporting optional L2-hot 32 KiB Tile-CRC
    /// and optional Zero-Copy 16-Code Register-Packed Wide-Bitmask Collective Spelling with
    /// Packed-u16 Evacuation.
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
                            if TILE_CRC && end - crc_at >= CRC_TILE {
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

    /// Zero-Copy `split_at_mut(safe_top)` 16-Code Register-Packed Wide-Bitmask Collective Spelling
    /// with Packed-u16 Evacuation (zero `cur_buf` memcpy per page, zero Phase-1 packing cost,
    /// zero extra scratch, 100% safe Rust).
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
        let dict_len = widths.len().min(slots.len());
        let widths = &widths[..dict_len];
        let slots = &slots[..dict_len];

        let mut d = 0usize;
        let mut crc_state = !0u32;
        let mut crc_at = 0usize;
        let mut low32 = [0u8; 32];

        // Evacuate handoff state when `front` reaches `safe_top`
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
                        let raw32: &[u8; 32] = page_bytes[ci * 32..ci * 32 + 32].try_into().unwrap();
                        let mut codes = [0u16; 16];
                        for q in 0..4 {
                            let v = u64::from_le_bytes(raw32[q * 8..q * 8 + 8].try_into().unwrap());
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
                        if cfg!(census) {
                            census.wide_chunks_total += 1;
                            if wide_mask == 0 {
                                census.wide_chunks_all_lit += 1;
                            } else {
                                census.wide_steps_non_lit += wide_mask.count_ones() as usize;
                            }
                        }
                        if wide_mask == 0 {
                            front[d..d + 16].copy_from_slice(&low32[..16]);
                            d += 16;
                        } else {
                            let mut prev = 0usize;
                            let mut wm = wide_mask;
                            while wm != 0 {
                                let k = wm.trailing_zeros() as usize;
                                front[d..d + INLINE].copy_from_slice(&low32[prev..prev + INLINE]);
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
                                front[d..d + INLINE].copy_from_slice(&low32[prev..prev + INLINE]);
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
                    if TILE_CRC && d - crc_at >= CRC_TILE {
                        flush_crc_tiles(front, d, &mut crc_state, &mut crc_at, kernels);
                    }
                    p = next_p;
                }
            }
            evac
        };

        match action {
            EvacAction::None => finish_ext::<TILE_CRC>(d, n, out, crc_state, crc_at, kernels),
            EvacAction::Clamp(value) => {
                out[d..n].copy_from_slice(&value[..n - d]);
                finish_ext::<TILE_CRC>(n, n, out, crc_state, crc_at, kernels)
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
                    if TILE_CRC && d - crc_at >= CRC_TILE {
                        flush_crc_tiles(out, d, &mut crc_state, &mut crc_at, kernels);
                    }
                }
                spell_evac_wide_packed::<TILE_CRC>(
                    links,
                    evac_codes,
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
                )
            }
        }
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
fn spell_evac_wide_packed<const TILE_CRC: bool>(
    packed: &[u32],
    total_codes: usize,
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
    let dict_len = widths.len().min(slots.len());
    let widths = &widths[..dict_len];
    let slots = &slots[..dict_len];

    let mut code_idx = 0usize;
    let mut low32 = [0u8; 32];
    let mut chunks_since_crc = 0usize;

    // 8 packed u32s = 16 u16 codes (32 bytes read instead of 64!)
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
                let w = usize::from(codes[k]);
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
                        code_idx += k + 1;
                        return spell_evac_tail_packed::<TILE_CRC>(
                            packed, code_idx, total_codes, d, slots, widths, long, n, out,
                            crc_state, crc_at, kernels,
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

    spell_evac_tail_packed::<TILE_CRC>(
        packed, code_idx, total_codes, d, slots, widths, long, n, out, crc_state, crc_at, kernels,
    )
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_tail_packed<const TILE_CRC: bool>(
    packed: &[u32],
    mut code_idx: usize,
    total_codes: usize,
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
                return finish_ext::<TILE_CRC>(n, n, out, crc_state, crc_at, kernels);
            }
            out[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        } else {
            out[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        }
    }
    if TILE_CRC && d - crc_at >= CRC_TILE {
        flush_crc_tiles(out, d, &mut crc_state, &mut crc_at, kernels);
    }
    finish_ext::<TILE_CRC>(d, n, out, crc_state, crc_at, kernels)
}
