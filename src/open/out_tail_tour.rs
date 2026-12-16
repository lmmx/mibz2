//! The out-tail paged tour (research feature `out-scratch-flat`; investigation
//! `decoder-composition--osf-production-port`, from `OutTailU16_V2` in
//! `research/composition-probes/out-tail-packed-tour-inline-flat`, #3200).
//!
//! Open's walk from 96 evenly spaced anchors, each followed eight lanes at a time in quanta of
//! 32 steps, with every step's code written as a `u16` into fixed 512-byte pages carved from the
//! top of the block's own output buffer (which is not yet written), linked by a `u16` page list.
//! The 96 segments are then joined in the order their absorbing sentinels name and spelled
//! from the bottom of the same buffer upwards. A page is spelled only while the spelling cannot
//! reach the lowest unread page (the hoisted check `d + cnt * INLINE <= safe_top`); past that
//! point the codes not yet spelled are moved into `edges`, which is dead once the tour has read
//! it, and spelled from there. The only memory kept across blocks is the page list.
//!
//! **Exactness.** The tour returns `false`, leaving `out` to be rewritten by the stock walk,
//! only in phase 1: when its preconditions fail (block size, code count or width, page budget)
//! or the anchors do not form one cycle covering every retained row exactly once. Phase 2 never
//! returns `false` (its evacuation may already have overwritten `edges`): it ends exactly as the
//! stock walk (`emit`) ends. The cycle through the marked row can spell fewer than `n` bytes,
//! when other LF cycles consist only of thick rows; the block is then that cycle repeated to `n`
//! (`repeat`), as libbzip2 decodes it; a word that would pass `n` is clamped. (#3200's overlay,
//! measured on the i9, returned `false` there and walked a clobbered `edges`; PR #3237's review
//! found it, and `spirals::off_cycle_thick_strip_is_exact` keeps it found.)
//!
//! Safe Rust only.

use super::{long_word, INLINE, LONG};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
/// Exactly eight quanta, so a quantum never straddles a page
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;

/// The tour's only retained state: the page list
#[derive(Default)]
pub(super) struct Arena {
    next_page: Vec<u16>,
}

#[inline(always)]
fn page_start(n: usize, page_id: u16, page_bytes: usize) -> usize {
    n - (usize::from(page_id) + 1) * page_bytes
}

#[inline(always)]
fn write_u16_slice_le(dst: &mut [u8], src: &[u16]) {
    debug_assert_eq!(dst.len(), src.len() * 2);
    for (chunk, &val) in dst.chunks_exact_mut(2).zip(src.iter()) {
        let b = val.to_le_bytes();
        chunk[0] = b[0];
        chunk[1] = b[1];
    }
}

#[inline(always)]
fn write_u16_quantum32(dst: &mut [u8], src: &[u16; QUANTUM]) {
    let dst_arr: &mut [u8; 64] = dst.try_into().unwrap();
    for i in 0..8 {
        let j = i * 4;
        let v = u64::from(src[j])
            | (u64::from(src[j + 1]) << 16)
            | (u64::from(src[j + 2]) << 32)
            | (u64::from(src[j + 3]) << 48);
        dst_arr[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
    }
}

#[inline(always)]
fn read_u16_slice_le(src: &[u8], dst: &mut [u16]) {
    debug_assert_eq!(src.len(), dst.len() * 2);
    for (out, chunk) in dst.iter_mut().zip(src.chunks_exact(2)) {
        *out = u16::from_le_bytes([chunk[0], chunk[1]]);
    }
}

#[inline(always)]
fn read_u16_page256(src: &[u8], dst: &mut [u16; PAGE_CODES]) {
    let src_arr: &[u8; U16_PAGE_BYTES] = src.try_into().unwrap();
    for i in 0..64 {
        let v = u64::from_le_bytes(src_arr[i * 8..i * 8 + 8].try_into().unwrap());
        let j = i * 4;
        dst[j] = v as u16;
        dst[j + 1] = (v >> 16) as u16;
        dst[j + 2] = (v >> 32) as u16;
        dst[j + 3] = (v >> 48) as u16;
    }
}

impl Arena {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_movups(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        strat: &super::ws_b3movups::SelfDesc16,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        if !strat.active {
            return self.try_walk_out_u16_v2::<false>(links, root, bits, slots, widths, long, size, out);
        }
        let m = links.len();
        let n = size;
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if strat.total_codes > stop as usize || m > (1usize << bits) {
            return false;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return false;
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
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;
        super::ws_b3movups::spell_selfdesc16_movups::<N, PAGE_CODES>(
            &self.next_page,
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            strat,
            long,
            n,
            out,
            links,
        )
    }

    /// Walk the block through the out-tail tour into `out`; `false` if it does not apply (the
    /// caller then walks it the stock way, rewriting `out`)
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk(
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
    ) -> bool {
        eligible
            && self.try_walk_out_u16_v2::<false>(links, root, bits, slots, widths, long, size, out)
    }
    // -------------------------------------------------------------------------
    // 5. OutTailU16V2: 2 KiB-Retained Hoisted-Check OutTail + Dead-`edges` Evac
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    fn try_walk_out_u16_v2<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return false;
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
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;
        let ok = self.spell_out_u16_v2::<FLAT_LONG>(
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
        );
        if !ok {
            return false;
        }
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_out_u16_v2(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
        seg_tail_len: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;

        while complete < N {
            // the measured loop: one quantum's step across the eight lanes, kept as measured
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
                if part == N {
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
                    self.next_page.push(NONE_PAGE);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.next_page[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
                if len == QUANTUM {
                    write_u16_quantum32(&mut out[base..base + 64], &batch[lane]);
                } else {
                    write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
                }
                seg_tail_len[part] = (tlen + len) as u16;

                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = N;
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

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evacuate_to_edges(
        &self,
        cur_rem: &[u16],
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
        let mut pos = 0usize;
        for &c in cur_rem {
            edges_buf[pos] = u32::from(c);
            pos += 1;
        }
        let mut tmp = [0u16; PAGE_CODES];
        let mut p = next_in_cur;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                PAGE_CODES
            };
            let base = page_start(n, p, U16_PAGE_BYTES);
            if cnt == PAGE_CODES {
                read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut tmp);
            } else {
                read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
            }
            for &c in &tmp[..cnt] {
                edges_buf[pos] = u32::from(c);
                pos += 1;
            }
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
                if cnt == PAGE_CODES {
                    read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut tmp);
                } else {
                    read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
                }
                for &c in &tmp[..cnt] {
                    edges_buf[pos] = u32::from(c);
                    pos += 1;
                }
                q = self.next_page[usize::from(q)];
            }
        }
        pos
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_u16_v2<const FLAT_LONG: bool>(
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
                    return spell_evac_u32::<FLAT_LONG>(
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
                            // a word past `n`: clamped, as the stock walk does
                            out[d..n].copy_from_slice(&value[..n - d]);
                            return finish(n, n, out);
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
                            return spell_evac_u32::<FLAT_LONG>(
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
                p = next_p;
            }
        }
        finish(d, n, out)
    }

    // -------------------------------------------------------------------------
    // 6. PoolU16: Single Flat Paged `Vec<u16>` Pool (`512`-code `1 KiB` pages)
}

#[inline(never)]
fn spell_evac_u32<const FLAT_LONG: bool>(
    evac: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    for &word in evac {
        // stop as soon as `n` is reached, before any word, as the stock walk does after each
        if d >= n {
            break;
        }
        let w = word as usize;
        let len = widths[w];
        if len == LONG {
            let value = long_word(&slots[w], long);
            let extra = usize::from(FLAT_LONG);
            if d + value.len() + extra > n {
                // a word past `n`: clamped, as the stock walk does
                out[d..n].copy_from_slice(&value[..n - d]);
                return finish(n, n, out);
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
    finish(d, n, out)
}

/// The end of phase 2, exactly as the stock walk ends (`emit`): the cycle through the marked
/// row spelled `d` bytes; the block is its first `n`, repeated to `n` when it is shorter
/// (`repeat`). Always `true`: past the evacuation `edges` is not the stock walk's any more
#[inline]
fn finish(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    super::repeat(n, out);
    true
}

#[inline(always)]
fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut visited = [false; N];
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
