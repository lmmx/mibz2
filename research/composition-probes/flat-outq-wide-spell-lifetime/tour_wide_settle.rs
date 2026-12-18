//! Composed out-tail paged tour (`#![forbid(unsafe_code)]`):
//!
//! 1. Zero-copy `out.split_at_mut(safe_top)` 16-code register-packed wide-bitmask collective
//!    spelling (`W_SPELL_V4`, #3481) with packed 2×`u16`-in-`u32` evacuation into dead `edges`.
//! 2. Worker-local 8 KiB earned OSF page settlement (`commit::Cursor`, #3473 / #3489) settling
//!    L1/L2-hot RLE1 + CRC directly inside `front` and inside 256-code chunks of the evacuated
//!    tail, with exact 4-byte seam carry and clean rebuild from retained `Runs` on any short
//!    marked cycle, growth-bound breach, or terminal RLE1 error.
//!
//! Compile-time toggle `const WIDE_SPELL: bool` (patched by `stage.py` per arm) selects either
//! stock speller + settlement (`r_settle`) or wide-bitmask speller (+ optional settlement).
#![forbid(unsafe_code)]

use super::{long_word, INLINE, LONG};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
/// Exactly eight quanta, so a quantum never straddles a page.
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;

/// Replaced by `stage.py` (`true` for `e_wide`/`er_wide`/`bc12_wide`/`full_wide`, `false` for `r_settle`).
const USE_WIDE_SPELL: bool = true;

/// The tour's retained state: the page list plus worker-local settlement cursor state.
#[derive(Default)]
pub(super) struct Arena {
    next_page: Vec<u16>,
    pub(super) status: super::commit::Status,
    pub(super) runs: Vec<crate::rle::Run>,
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

/// Packs `u16` code streams as 2×`u16` per `u32` into dead `edges[]` (halving evacuation traffic).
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
    /// Walk the block through the out-tail tour into `out`; `false` if it does not apply.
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
            && self.try_walk_out_u16_v2(links, root, bits, slots, widths, long, size, out)
    }

    #[allow(clippy::too_many_arguments)]
    fn try_walk_out_u16_v2(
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
        let mut st = super::commit::Cursor::new(
            std::mem::take(&mut self.status),
            std::mem::take(&mut self.runs),
        );
        let ok = if USE_WIDE_SPELL {
            self.spell_out_wide_u16(
                &mut st,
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
            )
        } else {
            self.spell_out_u16_v2(
                &mut st,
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
            )
        };
        self.status = st.status;
        self.runs = st.found;
        ok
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
                let dst = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
                if len == QUANTUM {
                    write_u16_quantum32(&mut out[dst..dst + 64], &batch[lane]);
                } else {
                    write_u16_slice_le(&mut out[dst..dst + len * 2], &batch[lane][..len]);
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

    /// Zero-copy `split_at_mut(safe_top)` 16-code register-packed wide-bitmask collective spelling
    /// + packed-`u16` evacuation + optional 8 KiB earned OSF page settlement.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_wide_u16(
        &self,
        st: &mut super::commit::Cursor,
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
        let settling = st.active();

        let mut d = 0usize;
        let mut low32 = [0u8; 32];

        enum EvacAction<'a> {
            None,
            Retry,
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
                                front[d..d + INLINE].copy_from_slice(&low32[prev..prev + INLINE]);
                                d += k - prev;
                                let w = usize::from(codes[k]);
                                let len = widths[w];
                                if len == LONG {
                                    let wi = chunk_base + k;
                                    let value = long_word(&slots[w], long);
                                    let end = d + value.len();
                                    let ceil = if settling { st.ceiling(n) } else { n };
                                    if end > ceil {
                                        evac = if settling {
                                            EvacAction::Retry
                                        } else {
                                            EvacAction::Clamp(value)
                                        };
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
                            let ceil = if settling { st.ceiling(n) } else { n };
                            if end > ceil {
                                evac = if settling {
                                    EvacAction::Retry
                                } else {
                                    EvacAction::Clamp(value)
                                };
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
                    if settling && !st.page_front(front, &mut d, n) {
                        evac = EvacAction::Retry;
                        break 'outer;
                    }
                    p = next_p;
                }
            }
            evac
        };

        match action {
            EvacAction::None => st.finish(d, n, out),
            EvacAction::Retry => st.retry(),
            EvacAction::Clamp(value) => {
                out[d..n].copy_from_slice(&value[..n - d]);
                finish(n, n, out)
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
                    if out.len() < end + INLINE {
                        out.reserve_exact(end + INLINE - out.len());
                        out.resize(end + INLINE, 0);
                    }
                    out[d..end].copy_from_slice(value);
                    d = end;
                    if settling && !st.page(out, &mut d, None, n) {
                        return st.retry();
                    }
                }
                spell_evac_packed_u16(
                    st,
                    links,
                    evac_codes,
                    d,
                    slots,
                    widths,
                    long,
                    n,
                    out,
                )
            }
        }
    }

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
        let mut p = next_in_cur;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                PAGE_CODES
            };
            let base = page_start(n, p, U16_PAGE_BYTES);
            for c in out[base..base + cnt * 2].chunks_exact(2) {
                edges_buf[pos] = u32::from(u16::from_le_bytes([c[0], c[1]]));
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
                for c in out[base..base + cnt * 2].chunks_exact(2) {
                    edges_buf[pos] = u32::from(u16::from_le_bytes([c[0], c[1]]));
                    pos += 1;
                }
                q = self.next_page[usize::from(q)];
            }
        }
        pos
    }

    /// Stock speller + `commit::Cursor` (matches #3489 port when `USE_WIDE_SPELL == false`).
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_u16_v2(
        &self,
        st: &mut super::commit::Cursor,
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
                    return spell_evac_u32(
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
                        let end = d + value.len();
                        let ceil = if st.active() { st.ceiling(n) } else { n };
                        if end > ceil {
                            if st.active() {
                                return st.retry();
                            }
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
                            if out.len() < end + INLINE {
                                out.reserve_exact(end + INLINE - out.len());
                                out.resize(end + INLINE, 0);
                            }
                            out[d..end].copy_from_slice(value);
                            return spell_evac_u32(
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
                        out[d..end].copy_from_slice(value);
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
        st.finish(d, n, out)
    }
}

/// Spell evacuated packed-`u16` (2 codes per `u32`) tail using 16-code wide-bitmask collective
/// spelling in 256-code settlement pages.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_packed_u16(
    st: &mut super::commit::Cursor,
    evac_u32: &[u32],
    evac_codes: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    raw_n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let dict_len = widths.len().min(slots.len());
    let widths = &widths[..dict_len];
    let slots = &slots[..dict_len];
    let settling = st.active();
    let mut low32 = [0u8; 32];

    let mut code_idx = 0usize;
    while code_idx < evac_codes {
        let page_end = (code_idx + PAGE_CODES).min(evac_codes);
        let lim = if settling { st.ceiling(raw_n) } else { raw_n };
        if out.len() < lim + INLINE {
            out.reserve_exact(lim + INLINE - out.len());
            out.resize(lim + INLINE, 0);
        }

        // Fast 16-code wide-bitmask chunks while `d + 16 * INLINE <= lim` and aligned on even index.
        while code_idx + 16 <= page_end && (code_idx & 1) == 0 && d + 16 * INLINE <= lim {
            let word_base = code_idx >> 1;
            let mut codes = [0u16; 16];
            for q in 0..8 {
                let packed = evac_u32[word_base + q];
                codes[q * 2] = packed as u16;
                codes[q * 2 + 1] = (packed >> 16) as u16;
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
                        let end = d + value.len();
                        if end > lim {
                            if settling {
                                return st.retry();
                            }
                            out[d..raw_n].copy_from_slice(&value[..raw_n - d]);
                            return finish(raw_n, raw_n, out);
                        }
                        if out.len() < end + INLINE {
                            out.reserve_exact(end + INLINE - out.len());
                            out.resize(end + INLINE, 0);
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
            code_idx += 16;
        }

        // Exact scalar tail for the remainder of this page (or near `lim`).
        while code_idx < page_end {
            if d >= lim {
                if settling {
                    return st.retry();
                }
                return finish(d, raw_n, out);
            }
            let packed = evac_u32[code_idx >> 1];
            let c = if (code_idx & 1) == 0 {
                packed as u16
            } else {
                (packed >> 16) as u16
            };
            let w = usize::from(c);
            let len = widths[w];
            if len == LONG {
                let value = long_word(&slots[w], long);
                let end = d + value.len();
                if end > lim {
                    if settling {
                        return st.retry();
                    }
                    out[d..raw_n].copy_from_slice(&value[..raw_n - d]);
                    return finish(raw_n, raw_n, out);
                }
                if out.len() < end + INLINE {
                    out.reserve_exact(end + INLINE - out.len());
                    out.resize(end + INLINE, 0);
                }
                out[d..end].copy_from_slice(value);
                d = end;
            } else {
                if out.len() < d + INLINE {
                    out.reserve_exact(d + INLINE - out.len());
                    out.resize(d + INLINE, 0);
                }
                out[d..d + INLINE].copy_from_slice(&slots[w]);
                d += usize::from(len);
            }
            code_idx += 1;
        }

        if settling && !st.page(out, &mut d, None, raw_n) {
            return st.retry();
        }
    }
    st.finish(d, raw_n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_u32(
    st: &mut super::commit::Cursor,
    evac: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    raw_n: usize,
    out: &mut Vec<u8>,
) -> bool {
    for page in evac.chunks(PAGE_CODES) {
        let n = if st.active() { st.ceiling(raw_n) } else { raw_n };
        if out.len() < n + INLINE {
            out.reserve_exact(n + INLINE - out.len());
            out.resize(n + INLINE, 0);
        }
        for &word in page {
            if d >= n {
                if st.active() {
                    return st.retry();
                }
                return finish(d, raw_n, out);
            }
            let w = word as usize;
            let len = widths[w];
            if len == LONG {
                let value = long_word(&slots[w], long);
                if d + value.len() > n {
                    if st.active() {
                        return st.retry();
                    }
                    out[d..raw_n].copy_from_slice(&value[..raw_n - d]);
                    return finish(raw_n, raw_n, out);
                }
                out[d..d + value.len()].copy_from_slice(value);
                d += value.len();
            } else {
                out[d..d + INLINE].copy_from_slice(&slots[w]);
                d += usize::from(len);
            }
        }
        if !st.page(out, &mut d, None, raw_n) {
            return st.retry();
        }
    }
    st.finish(d, raw_n, out)
}

#[inline]
pub(super) fn finish(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    super::repeat(n, out);
    true
}

fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut seen = [false; N];
    let mut cur = 0usize;
    for slot in &mut path {
        if cur >= N || seen[cur] {
            return None;
        }
        seen[cur] = true;
        *slot = cur;
        cur = follower[cur];
    }
    (cur == 0).then_some(path)
}
