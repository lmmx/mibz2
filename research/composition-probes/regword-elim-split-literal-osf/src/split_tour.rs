//! SplitTourV2: Non-Compacting SIMD-Friendly Split-Literal OSF Tape + Unified L1d `FlatDict`
//! Speller + Compact-Byte Dead-`edges` Evacuation, PLUS StockTapeFlatSpell diagnostic control.
//!
//! #![forbid(unsafe_code)] — 100% safe Rust.

use super::endpoint::regword_flat::FlatDict;
use super::INLINE;

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const SPLIT_PAGE_BYTES: usize = 512;
const STOCK_PAGE_CODES: usize = 256;
const STOCK_PAGE_BYTES: usize = STOCK_PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;
const OUT_SLACK: usize = 32;

#[derive(Default)]
pub(super) struct SplitArena {
    page_next: Vec<u16>,
    page_used: Vec<u16>,
    page_bound: Vec<u16>,
    evac_meta: Vec<(u32, u16)>,
}

#[inline(always)]
fn page_start(n: usize, page_id: u16) -> usize {
    n - (usize::from(page_id) + 1) * SPLIT_PAGE_BYTES
}

#[inline(always)]
fn copy_bytes_to_u32s(src: &[u8], dst: &mut [u32]) -> usize {
    let mut wi = 0usize;
    let mut chunks = src.chunks_exact(4);
    for c in &mut chunks {
        dst[wi] = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        wi += 1;
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        dst[wi] = u32::from_le_bytes(tail);
        wi += 1;
    }
    wi
}

#[inline(always)]
fn copy_u32s_to_bytes(src: &[u32], dst: &mut [u8]) {
    let mut pos = 0usize;
    let full = dst.len() / 4;
    for &w in &src[..full] {
        dst[pos..pos + 4].copy_from_slice(&w.to_le_bytes());
        pos += 4;
    }
    let rem = dst.len() - pos;
    if rem > 0 {
        let b = src[full].to_le_bytes();
        dst[pos..pos + rem].copy_from_slice(&b[..rem]);
    }
}

/// Non-compacting SIMD-friendly quantum packer:
/// - `batch[0..32]` -> `lits[0..32]` with ZERO serial dependency (auto-vectorizes to packuswb)
/// - `word_mask: u32` built with ZERO serial dependency
/// - Only iterates over set bits of `word_mask` (~5.9 words vs 32 steps!)
#[inline(always)]
fn pack_quantum_noncompact(batch: &[u16; QUANTUM], len: usize, dst: &mut [u8; 104]) -> (usize, u16) {
    if len == QUANTUM {
        let mut mask = 0u32;
        for i in 0..QUANTUM {
            dst[5 + i] = batch[i] as u8;
            mask |= u32::from(batch[i] >= 256) << i;
        }
        if mask == 0 {
            dst[0] = 0;
            // Pure 32-literal quantum: move 32 bytes down by 4 (or store directly at dst[1..33])
            // Even cleaner: shift inside stack array (L1d register copy, 2 vector ops)
            let tmp: [u8; 32] = dst[5..37].try_into().unwrap();
            dst[1..33].copy_from_slice(&tmp);
            return (33, QUANTUM as u16);
        }
        let k = mask.count_ones() as usize;
        let bound = ((QUANTUM - k) + k * INLINE) as u16;
        dst[0] = k as u8;
        dst[1..5].copy_from_slice(&mask.to_le_bytes());
        let mut p = 37usize;
        let mut m = mask;
        while m != 0 {
            let s = m.trailing_zeros() as usize;
            m &= m - 1;
            let b = batch[s].to_le_bytes();
            dst[p] = b[0];
            dst[p + 1] = b[1];
            p += 2;
        }
        (p, bound)
    } else {
        let mut mask = 0u32;
        for i in 0..len {
            dst[6 + i] = batch[i] as u8;
            mask |= u32::from(batch[i] >= 256) << i;
        }
        let k = mask.count_ones() as usize;
        let bound = ((len - k) + k * INLINE) as u16;
        dst[0] = 0x80 | (len as u8);
        dst[1] = k as u8;
        dst[2..6].copy_from_slice(&mask.to_le_bytes());
        let mut p = 6 + len;
        let mut m = mask;
        while m != 0 {
            let s = m.trailing_zeros() as usize;
            m &= m - 1;
            let b = batch[s].to_le_bytes();
            dst[p] = b[0];
            dst[p + 1] = b[1];
            p += 2;
        }
        (p, bound)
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
fn write_u16_slice_le(dst: &mut [u8], src: &[u16]) {
    for (chunk, &val) in dst.chunks_exact_mut(2).zip(src.iter()) {
        chunk.copy_from_slice(&val.to_le_bytes());
    }
}

#[inline(always)]
fn read_u16_page256(src: &[u8], dst: &mut [u16; STOCK_PAGE_CODES]) {
    let src_arr: &[u8; STOCK_PAGE_BYTES] = src.try_into().unwrap();
    for i in 0..64 {
        let v = u64::from_le_bytes(src_arr[i * 8..i * 8 + 8].try_into().unwrap());
        let j = i * 4;
        dst[j] = v as u16;
        dst[j + 1] = (v >> 16) as u16;
        dst[j + 2] = (v >> 32) as u16;
        dst[j + 3] = (v >> 48) as u16;
    }
}

#[inline(always)]
fn read_u16_slice_le(src: &[u8], dst: &mut [u16]) {
    for (out, chunk) in dst.iter_mut().zip(src.chunks_exact(2)) {
        *out = u16::from_le_bytes([chunk[0], chunk[1]]);
    }
}

impl SplitArena {
    /// SplitTourV2: non-compacting SIMD-friendly dual-stream Phase-1 tape + branchless literal-run
    /// Phase-2 speller over unified L1d `FlatDict`.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_split_v2(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        part: &FlatDict,
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible || !part.active {
            return false;
        }
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if part.total_codes() > stop as usize || m > (1usize << bits) {
            return false;
        }
        // Worst case 37 + 64 = 101 B/32 steps -> >= 5 full quanta (160 steps) per 512 B page.
        let max_pages = m / 160 + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * SPLIT_PAGE_BYTES > n {
            return false;
        }
        if out.len() < n + OUT_SLACK {
            out.resize(n + OUT_SLACK, 0);
        }
        self.page_next.clear();
        self.page_used.clear();
        self.page_bound.clear();

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];

        let t_p1 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let phase1 = self.run_split_v2(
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
        );
        if let Some(t) = t_p1 {
            crate::probe_mode::T_PHASE1_NS
                .fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        if num_pages * (SPLIT_PAGE_BYTES / 4) > m {
            return false;
        }
        let safe_top = n - num_pages * SPLIT_PAGE_BYTES;
        let t_p2 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let ok = self.spell_split_v2(&path, &seg_head, safe_top, part, long, n, out, links);
        if let Some(t) = t_p2 {
            crate::probe_mode::T_PHASE2_NS
                .fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        ok
    }

    /// StockTapeFlatSpell: exact stock OSF Phase-1 u16 pages (ZERO Phase-1 overhead!) +
    /// unified L1d `FlatDict` Phase-2 speller with `code < 256` literal fast path and compact-u16 evac.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_stock_tape_flat(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        part: &FlatDict,
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible || !part.active {
            return false;
        }
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if part.total_codes() > stop as usize || m > (1usize << bits) {
            return false;
        }
        let max_pages = m / STOCK_PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * STOCK_PAGE_BYTES > n {
            return false;
        }
        if out.len() < n + OUT_SLACK {
            out.resize(n + OUT_SLACK, 0);
        }
        self.page_next.clear();

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];

        let t_p1 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let phase1 = self.run_stock_u16(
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
        if let Some(t) = t_p1 {
            crate::probe_mode::T_PHASE1_NS
                .fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let safe_top = n - num_pages * STOCK_PAGE_BYTES;
        let t_p2 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let ok = self.spell_stock_tape_flat(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            safe_top,
            part,
            long,
            n,
            out,
            links,
        );
        if let Some(t) = t_p2 {
            crate::probe_mode::T_PHASE2_NS
                .fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        ok
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_stock_u16(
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
                if tpage == NONE_PAGE || tlen == STOCK_PAGE_CODES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    self.page_next.push(NONE_PAGE);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.page_next[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                let base = page_start(n, tpage) + tlen * 2;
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

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_stock_tape_flat(
        &self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        part: &FlatDict,
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> bool {
        let mut d = 0usize;
        let mut cur_buf = [0u16; STOCK_PAGE_CODES];
        let long_start = part.long_start;
        let inline16 = &part.inline16[..];
        let lens16 = &part.lens16[..];
        let long_spans = &part.long_spans[..];

        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    STOCK_PAGE_CODES
                };
                let next_p = self.page_next[usize::from(p)];
                let base = page_start(n, p);
                if cnt == STOCK_PAGE_CODES {
                    read_u16_page256(&out[base..base + STOCK_PAGE_BYTES], &mut cur_buf);
                } else {
                    read_u16_slice_le(&out[base..base + cnt * 2], &mut cur_buf[..cnt]);
                }
                if d + cnt * INLINE > safe_top {
                    let evac_len = self.evac_u16_packed(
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
                    return spell_evac_u16_flat(
                        &links[..evac_len.div_ceil(2)],
                        evac_len,
                        d,
                        long_start,
                        inline16,
                        lens16,
                        long_spans,
                        long,
                        n,
                        out,
                    );
                }
                // Fast literal-first loop: 81.6% of codes are `< 256` -> single 1-byte store
                // (ZERO widths[] load, ZERO inline16[] load, ZERO 16B store-forwarding overlap!).
                // Remaining 18.4% hit L1d-resident deduped `inline16` (8.2 KiB/blk) or `LONG`!
                for (wi, &word) in cur_buf[..cnt].iter().enumerate() {
                    let w = usize::from(word);
                    if w < 256 {
                        out[d] = w as u8;
                        d += 1;
                    } else if w < long_start {
                        let i16 = w - 256;
                        out[d..d + INLINE].copy_from_slice(&inline16[i16]);
                        d += usize::from(lens16[i16]);
                    } else {
                        let (ls, le) = long_spans[w - long_start];
                        let value = &long[ls as usize..le as usize];
                        let end = d + value.len();
                        if end > n {
                            out[d..n].copy_from_slice(&value[..n - d]);
                            return finish(n, n, out);
                        }
                        if end + (cnt - wi - 1) * INLINE > safe_top {
                            let evac_len = self.evac_u16_packed(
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
                            return spell_evac_u16_flat(
                                &links[..evac_len.div_ceil(2)],
                                evac_len,
                                end,
                                long_start,
                                inline16,
                                lens16,
                                long_spans,
                                long,
                                n,
                                out,
                            );
                        }
                        out[d..end].copy_from_slice(value);
                        d = end;
                    }
                }
                p = next_p;
            }
        }
        finish(d, n, out)
    }

    /// Compact packed-u16 evacuation into dead `edges` (2 `u16`s per `u32` -> 50% less evac traffic!).
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evac_u16_packed(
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
        let mut codes = 0usize;
        let push_slice = |s: &[u16], buf: &mut [u32], codes: &mut usize| {
            let mut i = 0usize;
            if *codes & 1 == 1 && i < s.len() {
                buf[*codes >> 1] |= u32::from(s[0]) << 16;
                *codes += 1;
                i = 1;
            }
            while i + 1 < s.len() {
                buf[*codes >> 1] = u32::from(s[i]) | (u32::from(s[i + 1]) << 16);
                *codes += 2;
                i += 2;
            }
            if i < s.len() {
                buf[*codes >> 1] = u32::from(s[i]);
                *codes += 1;
            }
        };
        push_slice(cur_rem, edges_buf, &mut codes);
        let mut tmp = [0u16; STOCK_PAGE_CODES];
        let mut p = next_in_cur;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                STOCK_PAGE_CODES
            };
            let base = page_start(n, p);
            if cnt == STOCK_PAGE_CODES {
                read_u16_page256(&out[base..base + STOCK_PAGE_BYTES], &mut tmp);
            } else {
                read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
            }
            push_slice(&tmp[..cnt], edges_buf, &mut codes);
            p = self.page_next[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let cnt = if q == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    STOCK_PAGE_CODES
                };
                let base = page_start(n, q);
                if cnt == STOCK_PAGE_CODES {
                    read_u16_page256(&out[base..base + STOCK_PAGE_BYTES], &mut tmp);
                } else {
                    read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
                }
                push_slice(&tmp[..cnt], edges_buf, &mut codes);
                q = self.page_next[usize::from(q)];
            }
        }
        codes
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_split_v2(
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
    ) -> Option<([usize; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut packed = [0u8; 104];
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
                let (q_bytes, q_bound) = pack_quantum_noncompact(&batch[lane], len, &mut packed);
                let mut tpage = seg_tail[part];
                let mut tused = if tpage == NONE_PAGE {
                    SPLIT_PAGE_BYTES
                } else {
                    usize::from(self.page_used[usize::from(tpage)])
                };
                if tpage == NONE_PAGE || tused + q_bytes > SPLIT_PAGE_BYTES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    self.page_next.push(NONE_PAGE);
                    self.page_used.push(0);
                    self.page_bound.push(0);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.page_next[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tused = 0;
                }
                let base = page_start(n, tpage) + tused;
                out[base..base + q_bytes].copy_from_slice(&packed[..q_bytes]);
                self.page_used[usize::from(tpage)] = (tused + q_bytes) as u16;
                self.page_bound[usize::from(tpage)] += q_bound;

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
    fn evacuate_remaining(
        &mut self,
        path: &[usize; N],
        cur_idx: usize,
        next_in_cur: u16,
        seg_head: &[u16; N],
        n: usize,
        out: &[u8],
        edges_buf: &mut [u32],
    ) {
        self.evac_meta.clear();
        let mut word_pos = 0usize;
        let mut p = next_in_cur;
        while p != NONE_PAGE {
            let used = usize::from(self.page_used[usize::from(p)]);
            let base = page_start(n, p);
            let words = copy_bytes_to_u32s(&out[base..base + used], &mut edges_buf[word_pos..]);
            self.evac_meta.push((word_pos as u32, used as u16));
            word_pos += words;
            p = self.page_next[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let used = usize::from(self.page_used[usize::from(q)]);
                let base = page_start(n, q);
                let words = copy_bytes_to_u32s(&out[base..base + used], &mut edges_buf[word_pos..]);
                self.evac_meta.push((word_pos as u32, used as u16));
                word_pos += words;
                q = self.page_next[usize::from(q)];
            }
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_split_v2(
        &mut self,
        path: &[usize; N],
        seg_head: &[u16; N],
        safe_top: usize,
        part: &FlatDict,
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> bool {
        let mut d = 0usize;
        let mut page_buf = [0u8; SPLIT_PAGE_BYTES + OUT_SLACK];
        let long_start = part.long_start;
        let inline16 = &part.inline16[..];
        let lens16 = &part.lens16[..];
        let long_spans = &part.long_spans[..];

        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let used = usize::from(self.page_used[usize::from(p)]);
                let bound = usize::from(self.page_bound[usize::from(p)]);
                let next_p = self.page_next[usize::from(p)];
                let base = page_start(n, p);
                page_buf[..used].copy_from_slice(&out[base..base + used]);

                if d + bound + OUT_SLACK > safe_top {
                    self.evacuate_remaining(path, idx, next_p, seg_head, n, out, links);
                    d = spell_page_clamped_v2(
                        &page_buf[..used + OUT_SLACK],
                        used,
                        d,
                        long_start,
                        inline16,
                        lens16,
                        long_spans,
                        long,
                        n,
                        out,
                    );
                    if d >= n {
                        return finish(n, n, out);
                    }
                    return self.spell_evac_v2(d, part, long, n, out, links);
                }

                let mut pos = 0usize;
                while pos < used {
                    let hdr = page_buf[pos];
                    pos += 1;
                    if hdr == 0 {
                        let chunk: [u8; 32] = page_buf[pos..pos + 32].try_into().unwrap();
                        out[d..d + 32].copy_from_slice(&chunk);
                        d += 32;
                        pos += 32;
                        continue;
                    }
                    let (q_len, k, mut mask, lit_base) = if hdr <= 32 {
                        let k = usize::from(hdr);
                        let m = u32::from_le_bytes(page_buf[pos..pos + 4].try_into().unwrap());
                        (QUANTUM, k, m, pos + 4)
                    } else {
                        let ql = usize::from(hdr & 0x1F);
                        let k = usize::from(page_buf[pos]);
                        let m = u32::from_le_bytes(page_buf[pos + 1..pos + 5].try_into().unwrap());
                        (ql, k, m, pos + 5)
                    };
                    let mut word_pos = lit_base + q_len;
                    pos = word_pos + 2 * k;

                    let mut prev = 0usize;
                    while mask != 0 {
                        let bit = mask.trailing_zeros() as usize;
                        let run = bit - prev;
                        // Unconditional 16B copy handles run=0..=16 with ZERO `if run > 0` branch!
                        let lp = lit_base + prev;
                        let tmp: [u8; 16] = page_buf[lp..lp + 16].try_into().unwrap();
                        out[d..d + 16].copy_from_slice(&tmp);
                        if run > 16 {
                            let tmp2: [u8; 16] = page_buf[lp + 16..lp + 32].try_into().unwrap();
                            out[d + 16..d + 32].copy_from_slice(&tmp2);
                        }
                        d += run;
                        prev = bit + 1;
                        mask &= mask - 1;

                        let w = u16::from_le_bytes([page_buf[word_pos], page_buf[word_pos + 1]])
                            as usize;
                        word_pos += 2;
                        if w < long_start {
                            let i16 = w - 256;
                            out[d..d + INLINE].copy_from_slice(&inline16[i16]);
                            d += usize::from(lens16[i16]);
                        } else {
                            let (ls, le) = long_spans[w - long_start];
                            let value = &long[ls as usize..le as usize];
                            let end = d + value.len();
                            if end > n {
                                out[d..n].copy_from_slice(&value[..n - d]);
                                return finish(n, n, out);
                            }
                            if end + bound + OUT_SLACK > safe_top {
                                self.evacuate_remaining(path, idx, next_p, seg_head, n, out, links);
                                out[d..end].copy_from_slice(value);
                                d = end;
                                d = spell_qtail_clamped_v2(
                                    &page_buf,
                                    q_len,
                                    mask,
                                    prev,
                                    lit_base,
                                    word_pos,
                                    d,
                                    long_start,
                                    inline16,
                                    lens16,
                                    long_spans,
                                    long,
                                    n,
                                    out,
                                );
                                if d >= n {
                                    return finish(n, n, out);
                                }
                                if pos < used {
                                    d = spell_page_clamped_v2(
                                        &page_buf[pos..used + OUT_SLACK],
                                        used - pos,
                                        d,
                                        long_start,
                                        inline16,
                                        lens16,
                                        long_spans,
                                        long,
                                        n,
                                        out,
                                    );
                                    if d >= n {
                                        return finish(n, n, out);
                                    }
                                }
                                return self.spell_evac_v2(d, part, long, n, out, links);
                            }
                            out[d..end].copy_from_slice(value);
                            d = end;
                        }
                    }
                    let tail_run = q_len - prev;
                    if tail_run > 0 {
                        let lp = lit_base + prev;
                        let tmp: [u8; 16] = page_buf[lp..lp + 16].try_into().unwrap();
                        out[d..d + 16].copy_from_slice(&tmp);
                        if tail_run > 16 {
                            let tmp2: [u8; 16] = page_buf[lp + 16..lp + 32].try_into().unwrap();
                            out[d + 16..d + 32].copy_from_slice(&tmp2);
                        }
                        d += tail_run;
                    }
                }
                p = next_p;
            }
        }
        finish(d, n, out)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_evac_v2(
        &self,
        mut d: usize,
        part: &FlatDict,
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &[u32],
    ) -> bool {
        let mut page_buf = [0u8; SPLIT_PAGE_BYTES + OUT_SLACK];
        let long_start = part.long_start;
        let inline16 = &part.inline16[..];
        let lens16 = &part.lens16[..];
        let long_spans = &part.long_spans[..];

        for &(word_start, used_u16) in &self.evac_meta {
            if d >= n {
                break;
            }
            let used = usize::from(used_u16);
            copy_u32s_to_bytes(&links[word_start as usize..], &mut page_buf[..used]);
            d = spell_page_clamped_v2(
                &page_buf[..used + OUT_SLACK],
                used,
                d,
                long_start,
                inline16,
                lens16,
                long_spans,
                long,
                n,
                out,
            );
        }
        finish(d, n, out)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_u16_flat(
    packed: &[u32],
    total_codes: usize,
    mut d: usize,
    long_start: usize,
    inline16: &[[u8; INLINE]],
    lens16: &[u8],
    long_spans: &[(u32, u32)],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let mut rem = total_codes;
    for &pair in packed {
        let mut emit = |w: usize, d: &mut usize| -> bool {
            if *d >= n {
                return true;
            }
            if w < 256 {
                out[*d] = w as u8;
                *d += 1;
            } else if w < long_start {
                let i16 = w - 256;
                out[*d..*d + INLINE].copy_from_slice(&inline16[i16]);
                *d += usize::from(lens16[i16]);
            } else {
                let (ls, le) = long_spans[w - long_start];
                let value = &long[ls as usize..le as usize];
                if *d + value.len() > n {
                    out[*d..n].copy_from_slice(&value[..n - *d]);
                    *d = n;
                    return true;
                }
                out[*d..*d + value.len()].copy_from_slice(value);
                *d += value.len();
            }
            false
        };
        if emit((pair & 0xFFFF) as usize, &mut d) {
            return finish(n, n, out);
        }
        rem -= 1;
        if rem == 0 {
            break;
        }
        if emit((pair >> 16) as usize, &mut d) {
            return finish(n, n, out);
        }
        rem -= 1;
        if rem == 0 {
            break;
        }
    }
    finish(d, n, out)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_qtail_clamped_v2(
    page_buf: &[u8],
    q_len: usize,
    mut mask: u32,
    mut prev: usize,
    lit_base: usize,
    mut word_pos: usize,
    mut d: usize,
    long_start: usize,
    inline16: &[[u8; INLINE]],
    lens16: &[u8],
    long_spans: &[(u32, u32)],
    long: &[u8],
    n: usize,
    out: &mut [u8],
) -> usize {
    while mask != 0 {
        if d >= n {
            return n;
        }
        let bit = mask.trailing_zeros() as usize;
        let run = bit - prev;
        let lp = lit_base + prev;
        let tmp: [u8; 16] = page_buf[lp..lp + 16].try_into().unwrap();
        out[d..d + 16].copy_from_slice(&tmp);
        if run > 16 {
            let tmp2: [u8; 16] = page_buf[lp + 16..lp + 32].try_into().unwrap();
            out[d + 16..d + 32].copy_from_slice(&tmp2);
        }
        d += run;
        if d >= n {
            return n;
        }
        prev = bit + 1;
        mask &= mask - 1;

        let w = u16::from_le_bytes([page_buf[word_pos], page_buf[word_pos + 1]]) as usize;
        word_pos += 2;
        if w < long_start {
            let i16 = w - 256;
            out[d..d + INLINE].copy_from_slice(&inline16[i16]);
            d += usize::from(lens16[i16]);
        } else {
            let (ls, le) = long_spans[w - long_start];
            let value = &long[ls as usize..le as usize];
            if d + value.len() > n {
                out[d..n].copy_from_slice(&value[..n - d]);
                return n;
            }
            out[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        }
    }
    if d >= n {
        return n;
    }
    let tail_run = q_len - prev;
    if tail_run > 0 {
        let lp = lit_base + prev;
        let tmp: [u8; 16] = page_buf[lp..lp + 16].try_into().unwrap();
        out[d..d + 16].copy_from_slice(&tmp);
        if tail_run > 16 {
            let tmp2: [u8; 16] = page_buf[lp + 16..lp + 32].try_into().unwrap();
            out[d + 16..d + 32].copy_from_slice(&tmp2);
        }
        d += tail_run;
    }
    d
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_page_clamped_v2(
    page_buf: &[u8],
    used: usize,
    mut d: usize,
    long_start: usize,
    inline16: &[[u8; INLINE]],
    lens16: &[u8],
    long_spans: &[(u32, u32)],
    long: &[u8],
    n: usize,
    out: &mut [u8],
) -> usize {
    let mut pos = 0usize;
    while pos < used && d < n {
        let hdr = page_buf[pos];
        pos += 1;
        if hdr == 0 {
            let chunk: [u8; 32] = page_buf[pos..pos + 32].try_into().unwrap();
            out[d..d + 32].copy_from_slice(&chunk);
            d += 32;
            pos += 32;
            continue;
        }
        let (q_len, k, mask, lit_base) = if hdr <= 32 {
            let k = usize::from(hdr);
            let m = u32::from_le_bytes(page_buf[pos..pos + 4].try_into().unwrap());
            (QUANTUM, k, m, pos + 4)
        } else {
            let ql = usize::from(hdr & 0x1F);
            let k = usize::from(page_buf[pos]);
            let m = u32::from_le_bytes(page_buf[pos + 1..pos + 5].try_into().unwrap());
            (ql, k, m, pos + 5)
        };
        let word_pos = lit_base + q_len;
        pos = word_pos + 2 * k;
        d = spell_qtail_clamped_v2(
            page_buf, q_len, mask, 0, lit_base, word_pos, d, long_start, inline16, lens16,
            long_spans, long, n, out,
        );
    }
    d
}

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
