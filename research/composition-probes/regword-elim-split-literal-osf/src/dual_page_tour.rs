//! DualPageTape OSF (`LitMaskPage + WordPage`):
//!
//! Eliminates Phase-1 dynamic packing / `memcpy` overhead AND Phase-2 per-literal dictionary
//! lookups simultaneously:
//! - Inside the 8-lane memory-latency-bound pointer-chase loop, each lane writes:
//!   - `lit_batch[lane][step] = c as u8` (1-byte raw literal)
//!   - `mask_lane[lane] |= (is_word as u32) << step`
//!   - `word_batch[lane][wcnt[lane]] = c; wcnt[lane] += is_word;` (branchless, 8-way ILP hidden
//!     in L3/DRAM pointer-chase latency!)
//! - Each 512-byte `LitMaskPage` holds up to 14 fixed-offset 32-step quanta (448 steps/page!):
//!   - `[0..56]`: `masks: [u32; 14]`
//!   - `[56..504]`: `lits: [[u8; 32]; 14]` (written via fixed 32-byte inline stores, ZERO `memcpy`!)
//! - Non-literal word codes (`code >= 256`, only 18.4% of steps) stream into separate 512-byte
//!   `WordPage`s (256 `u16`s/page), refilled ONCE per `LitMaskPage` in Phase 2!
//! - Zero `induce_ms` overhead: directly consumes stock `inline16`, `widths`, `spelling` (so it
//!   composes directly with Persistent II §248 `ordered_lists` / `ordered_reduce`!).
//! - Compact-byte dead-`edges` evacuation (ZERO `u16 -> u32` widening!).
//!
//! #![forbid(unsafe_code)] — 100% safe Rust.

use super::{long_word, INLINE, LONG};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_BYTES: usize = 512;
const QUANTA_PER_PAGE: usize = 14; // 14 * 4 = 56 B masks + 14 * 32 = 448 B lits = 504 B <= 512 B
const MASK_BYTES: usize = QUANTA_PER_PAGE * 4; // 56
const WORD_PAGE_CODES: usize = 256; // 256 * 2 = 512 B
const NONE_PAGE: u16 = u16::MAX;
const OUT_SLACK: usize = 32;

#[derive(Default)]
pub(super) struct DualPageArena {
    /// Next page in segment's lit-page chain (indexed by page_id)
    page_next: Vec<u16>,
    /// LitMaskPage: `(q_count << 8) | last_len`; WordPage: `word_count` (0..=256)
    page_info: Vec<u16>,
    /// LitMaskPage: total non-literal words in this page (`0..=448`)
    page_words: Vec<u16>,
    /// LitMaskPage: tight short-word output byte bound (`lits + 16 * words`)
    page_bound: Vec<u16>,
    /// Evacuated LitMaskPages: `(edges_word_start, q_count, last_len, total_words)`
    evac_lit: Vec<(u32, u8, u8, u16)>,
    /// Evacuated WordPages: `(edges_word_start, code_count)`
    evac_word: Vec<(u32, u16)>,
}

#[inline(always)]
fn page_start(n: usize, page_id: u16) -> usize {
    n - (usize::from(page_id) + 1) * PAGE_BYTES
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
fn read_u16_slice_le(src: &[u8], dst: &mut [u16]) {
    debug_assert_eq!(src.len(), dst.len() * 2);
    for (out, chunk) in dst.iter_mut().zip(src.chunks_exact(2)) {
        *out = u16::from_le_bytes([chunk[0], chunk[1]]);
    }
}

#[inline(always)]
fn read_u16_page256(src: &[u8], dst: &mut [u16]) {
    let src_arr: &[u8; PAGE_BYTES] = src[..PAGE_BYTES].try_into().unwrap();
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
fn pack_bytes_to_u32s(src: &[u8], dst: &mut [u32]) -> usize {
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
fn unpack_u32s_to_bytes(src: &[u32], dst: &mut [u8]) {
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

impl DualPageArena {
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
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        // Page budget: both fits in `out[0..n]` AND fits compactly in dead `links` (`m` u32s = 4m B).
        // Each 512 B page takes at most 128 u32s when evacuated into `links`.
        let max_pages = (n / PAGE_BYTES)
            .min(m / (PAGE_BYTES / 4))
            .min(usize::from(NONE_PAGE) - 1);
        if max_pages < 2 * N + 2 {
            return false;
        }
        if out.len() < n + OUT_SLACK {
            out.resize(n + OUT_SLACK, 0);
        }
        self.page_next.clear();
        self.page_info.clear();
        self.page_words.clear();
        self.page_bound.clear();

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut lit_head = [NONE_PAGE; N];
        let mut lit_tail = [NONE_PAGE; N];
        let mut word_head = [NONE_PAGE; N];
        let mut word_tail = [NONE_PAGE; N];

        let t_p1 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let phase1 = self.run_dual_phase1(
            links,
            &initial,
            root,
            bits,
            stop,
            n,
            max_pages,
            out,
            &mut lit_head,
            &mut lit_tail,
            &mut word_head,
            &mut word_tail,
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
        let safe_top = n - num_pages * PAGE_BYTES;
        let t_p2 = if crate::probe_mode::PROFILE.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let ok = self.spell_dual_phase2(
            &path,
            &lit_head,
            &word_head,
            safe_top,
            slots,
            widths,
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

    #[inline(always)]
    fn alloc_page(&mut self, max_pages: usize) -> Option<u16> {
        let id = self.page_next.len();
        if id >= max_pages {
            return None;
        }
        self.page_next.push(NONE_PAGE);
        self.page_info.push(0);
        self.page_words.push(0);
        self.page_bound.push(0);
        Some(id as u16)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_dual_phase1(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
        lit_head: &mut [u16; N],
        lit_tail: &mut [u16; N],
        word_head: &mut [u16; N],
        word_tail: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        let mask_idx = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut lit_batch = [[0u8; QUANTUM]; LANES];
        let mut word_batch = [[0u16; QUANTUM + 1]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;

        while complete < N {
            let mut lane_mask = [0u32; LANES];
            let mut lane_wcnt = [0usize; LANES];
            // Dual-stream extraction runs directly inside the 8-lane memory-latency shadow of
            // `links[x & mask_idx]`: 100% branchless, 8-way independent ILP!
            #[allow(clippy::needless_range_loop)]
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    let c = (x >> bits) as u16;
                    lit_batch[lane][step] = c as u8;
                    let is_w = usize::from(c >= 256);
                    lane_mask[lane] |= (is_w as u32) << step;
                    let wc = lane_wcnt[lane];
                    word_batch[lane][wc] = c;
                    lane_wcnt[lane] = wc + is_w;
                    state[lane] = *links.get((x & mask_idx) as usize)?;
                }
            }
            for lane in 0..LANES {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let (len, q_mask, q_wcnt) = if done {
                    // Find exact position of `stop` sentinel in word_batch / mask
                    let mut m_bits = lane_mask[lane];
                    let mut stop_step = QUANTUM;
                    let mut wi = 0usize;
                    while m_bits != 0 {
                        let s = m_bits.trailing_zeros() as usize;
                        if word_batch[lane][wi] == stop as u16 {
                            stop_step = s;
                            break;
                        }
                        wi += 1;
                        m_bits &= m_bits - 1;
                    }
                    let valid_mask = if stop_step == QUANTUM {
                        lane_mask[lane]
                    } else {
                        lane_mask[lane] & ((1u32 << stop_step) - 1)
                    };
                    (stop_step, valid_mask, wi)
                } else {
                    (QUANTUM, lane_mask[lane], lane_wcnt[lane])
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }

                // Append to segment's LitMaskPage (fixed-offset 4B mask + 32B lits, ZERO memcpy!)
                let mut lp = lit_tail[part];
                let mut q_idx = if lp == NONE_PAGE {
                    QUANTA_PER_PAGE
                } else {
                    usize::from(self.page_info[usize::from(lp)] >> 8)
                };
                if lp == NONE_PAGE || q_idx == QUANTA_PER_PAGE {
                    let p = self.alloc_page(max_pages)?;
                    if lp == NONE_PAGE {
                        lit_head[part] = p;
                    } else {
                        self.page_next[usize::from(lp)] = p;
                    }
                    lit_tail[part] = p;
                    lp = p;
                    q_idx = 0;
                }
                let lbase = page_start(n, lp);
                out[lbase + q_idx * 4..lbase + q_idx * 4 + 4]
                    .copy_from_slice(&q_mask.to_le_bytes());
                let ldst = lbase + MASK_BYTES + q_idx * QUANTUM;
                out[ldst..ldst + QUANTUM].copy_from_slice(&lit_batch[lane]);
                self.page_info[usize::from(lp)] = (((q_idx + 1) as u16) << 8) | (len as u16);
                self.page_words[usize::from(lp)] += q_wcnt as u16;
                self.page_bound[usize::from(lp)] += ((len - q_wcnt) + q_wcnt * INLINE) as u16;

                // Append the `q_wcnt` non-literal words (~5.9 avg) to segment's WordPage stream
                if q_wcnt > 0 {
                    let mut rem = q_wcnt;
                    let mut src_off = 0usize;
                    while rem > 0 {
                        let mut wp = word_tail[part];
                        let mut wused = if wp == NONE_PAGE {
                            WORD_PAGE_CODES
                        } else {
                            usize::from(self.page_info[usize::from(wp)])
                        };
                        if wp == NONE_PAGE || wused == WORD_PAGE_CODES {
                            let p = self.alloc_page(max_pages)?;
                            if wp == NONE_PAGE {
                                word_head[part] = p;
                            } else {
                                self.page_next[usize::from(wp)] = p;
                            }
                            word_tail[part] = p;
                            wp = p;
                            wused = 0;
                        }
                        let take = rem.min(WORD_PAGE_CODES - wused);
                        let wbase = page_start(n, wp) + wused * 2;
                        write_u16_slice_le(
                            &mut out[wbase..wbase + take * 2],
                            &word_batch[lane][src_off..src_off + take],
                        );
                        self.page_info[usize::from(wp)] = (wused + take) as u16;
                        src_off += take;
                        rem -= take;
                    }
                }

                if done {
                    let x = (state[lane] & mask_idx) as usize;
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
        Some((path, self.page_next.len()))
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evacuate_dual(
        &mut self,
        path: &[usize; N],
        cur_idx: usize,
        next_lp: u16,
        next_wp: u16,
        lit_head: &[u16; N],
        word_head: &[u16; N],
        n: usize,
        out: &[u8],
        edges_buf: &mut [u32],
    ) {
        self.evac_lit.clear();
        self.evac_word.clear();
        let mut word_pos = 0usize;

        // 1. Evacuate remaining LitMaskPages (only the used prefix `56 + q_count * 32` bytes!)
        let mut p = next_lp;
        while p != NONE_PAGE {
            let info = self.page_info[usize::from(p)];
            let q_cnt = (info >> 8) as u8;
            let last_len = (info & 0xFF) as u8;
            let total_w = self.page_words[usize::from(p)];
            let used = MASK_BYTES + usize::from(q_cnt) * QUANTUM;
            let base = page_start(n, p);
            let words = pack_bytes_to_u32s(&out[base..base + used], &mut edges_buf[word_pos..]);
            self.evac_lit.push((word_pos as u32, q_cnt, last_len, total_w));
            word_pos += words;
            p = self.page_next[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut lp = lit_head[seg];
            while lp != NONE_PAGE {
                let info = self.page_info[usize::from(lp)];
                let q_cnt = (info >> 8) as u8;
                let last_len = (info & 0xFF) as u8;
                let total_w = self.page_words[usize::from(lp)];
                let used = MASK_BYTES + usize::from(q_cnt) * QUANTUM;
                let base = page_start(n, lp);
                let words =
                    pack_bytes_to_u32s(&out[base..base + used], &mut edges_buf[word_pos..]);
                self.evac_lit
                    .push((word_pos as u32, q_cnt, last_len, total_w));
                word_pos += words;
                lp = self.page_next[usize::from(lp)];
            }
        }

        // 2. Evacuate remaining WordPages (raw u16 bytes packed 2 per u32 — ZERO widening!)
        let mut wp = next_wp;
        while wp != NONE_PAGE {
            let cnt = self.page_info[usize::from(wp)];
            let base = page_start(n, wp);
            let words = pack_bytes_to_u32s(
                &out[base..base + usize::from(cnt) * 2],
                &mut edges_buf[word_pos..],
            );
            self.evac_word.push((word_pos as u32, cnt));
            word_pos += words;
            wp = self.page_next[usize::from(wp)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = word_head[seg];
            while q != NONE_PAGE {
                let cnt = self.page_info[usize::from(q)];
                let base = page_start(n, q);
                let words = pack_bytes_to_u32s(
                    &out[base..base + usize::from(cnt) * 2],
                    &mut edges_buf[word_pos..],
                );
                self.evac_word.push((word_pos as u32, cnt));
                word_pos += words;
                q = self.page_next[usize::from(q)];
            }
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_dual_phase2(
        &mut self,
        path: &[usize; N],
        lit_head: &[u16; N],
        word_head: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> bool {
        let mut d = 0usize;
        let mut lit_buf = [0u8; PAGE_BYTES + OUT_SLACK];
        let mut word_buf = [0u16; 768];
        let mut w_pos: usize;
        let mut w_end: usize;

        for (idx, &seg) in path.iter().enumerate() {
            let mut lp = lit_head[seg];
            let mut wp = word_head[seg];
            // Previous segment consumed its exact word count
            w_pos = 0;
            w_end = 0;

            while lp != NONE_PAGE {
                let info = self.page_info[usize::from(lp)];
                let q_cnt = usize::from(info >> 8);
                let last_len = usize::from(info & 0xFF);
                let need_words = usize::from(self.page_words[usize::from(lp)]);
                let bound = usize::from(self.page_bound[usize::from(lp)]);
                let next_lp = self.page_next[usize::from(lp)];

                // Copy LitMaskPage into L1d stack buffer
                let used = MASK_BYTES + q_cnt * QUANTUM;
                let lbase = page_start(n, lp);
                lit_buf[..used].copy_from_slice(&out[lbase..lbase + used]);

                // Refill stack `word_buf` ONCE per LitMaskPage so the inner loop has ZERO refill checks!
                if w_end - w_pos < need_words {
                    let rem = w_end - w_pos;
                    word_buf.copy_within(w_pos..w_end, 0);
                    w_pos = 0;
                    w_end = rem;
                    while w_end < need_words && wp != NONE_PAGE {
                        let cnt = usize::from(self.page_info[usize::from(wp)]);
                        let wbase = page_start(n, wp);
                        if cnt == WORD_PAGE_CODES {
                            read_u16_page256(&out[wbase..wbase + PAGE_BYTES], &mut word_buf[w_end..w_end + WORD_PAGE_CODES]);
                        } else {
                            read_u16_slice_le(&out[wbase..wbase + cnt * 2], &mut word_buf[w_end..w_end + cnt]);
                        }
                        w_end += cnt;
                        wp = self.page_next[usize::from(wp)];
                    }
                }

                if d + bound + OUT_SLACK > safe_top {
                    self.evacuate_dual(path, idx, next_lp, wp, lit_head, word_head, n, out, links);
                    d = spell_lit_page_clamped(
                        &lit_buf,
                        0,
                        q_cnt,
                        last_len,
                        &word_buf,
                        &mut w_pos,
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                    if d >= n {
                        return finish(n, n, out);
                    }
                    return self.spell_evac_dual(
                        d,
                        &mut word_buf,
                        w_pos,
                        w_end,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                        links,
                    );
                }

                // FAST PATH: `d + bound + 32 <= safe_top`, ZERO word_buf refill checks!
                for qi in 0..q_cnt {
                    let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                    let mut mask =
                        u32::from_le_bytes(lit_buf[qi * 4..qi * 4 + 4].try_into().unwrap());
                    let lit_base = MASK_BYTES + qi * QUANTUM;
                    if mask == 0 {
                        let chunk: [u8; 32] = lit_buf[lit_base..lit_base + 32].try_into().unwrap();
                        out[d..d + 32].copy_from_slice(&chunk);
                        d += q_len;
                        continue;
                    }
                    let mut prev = 0usize;
                    while mask != 0 {
                        let bit = mask.trailing_zeros() as usize;
                        let run = bit - prev;
                        let lpos = lit_base + prev;
                        let tmp: [u8; 16] = lit_buf[lpos..lpos + 16].try_into().unwrap();
                        out[d..d + 16].copy_from_slice(&tmp);
                        if run > 16 {
                            let tmp2: [u8; 16] =
                                lit_buf[lpos + 16..lpos + 32].try_into().unwrap();
                            out[d + 16..d + 32].copy_from_slice(&tmp2);
                        }
                        d += run;
                        prev = bit + 1;
                        mask &= mask - 1;

                        let w = usize::from(word_buf[w_pos]);
                        w_pos += 1;
                        let len = widths[w];
                        if len == LONG {
                            let value = long_word(&slots[w], long);
                            let end = d + value.len();
                            if end > n {
                                out[d..n].copy_from_slice(&value[..n - d]);
                                return finish(n, n, out);
                            }
                            if end + bound + OUT_SLACK > safe_top {
                                self.evacuate_dual(
                                    path, idx, next_lp, wp, lit_head, word_head, n, out, links,
                                );
                                out[d..end].copy_from_slice(value);
                                d = end;
                                // Finish current quantum + remaining quanta of stack `lit_buf`!
                                d = spell_qtail_clamped(
                                    &lit_buf,
                                    lit_base,
                                    q_len,
                                    mask,
                                    prev,
                                    &word_buf,
                                    &mut w_pos,
                                    d,
                                    slots,
                                    widths,
                                    long,
                                    n,
                                    out,
                                );
                                if d >= n {
                                    return finish(n, n, out);
                                }
                                if qi + 1 < q_cnt {
                                    d = spell_lit_page_clamped(
                                        &lit_buf,
                                        qi + 1,
                                        q_cnt,
                                        last_len,
                                        &word_buf,
                                        &mut w_pos,
                                        d,
                                        slots,
                                        widths,
                                        long,
                                        n,
                                        out,
                                    );
                                    if d >= n {
                                        return finish(n, n, out);
                                    }
                                }
                                return self.spell_evac_dual(
                                    d,
                                    &mut word_buf,
                                    w_pos,
                                    w_end,
                                    slots,
                                    widths,
                                    long,
                                    n,
                                    out,
                                    links,
                                );
                            }
                            out[d..end].copy_from_slice(value);
                            d = end;
                        } else {
                            out[d..d + INLINE].copy_from_slice(&slots[w]);
                            d += usize::from(len);
                        }
                    }
                    let tail_run = q_len - prev;
                    if tail_run > 0 {
                        let lpos = lit_base + prev;
                        let tmp: [u8; 16] = lit_buf[lpos..lpos + 16].try_into().unwrap();
                        out[d..d + 16].copy_from_slice(&tmp);
                        if tail_run > 16 {
                            let tmp2: [u8; 16] =
                                lit_buf[lpos + 16..lpos + 32].try_into().unwrap();
                            out[d + 16..d + 32].copy_from_slice(&tmp2);
                        }
                        d += tail_run;
                    }
                }
                lp = next_lp;
            }
        }
        finish(d, n, out)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_evac_dual(
        &self,
        mut d: usize,
        word_buf: &mut [u16; 768],
        mut w_pos: usize,
        mut w_end: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &[u32],
    ) -> bool {
        let mut lit_buf = [0u8; PAGE_BYTES + OUT_SLACK];
        let mut ew_idx = 0usize;

        for &(lstart, q_cnt_u8, last_len_u8, need_w_u16) in &self.evac_lit {
            if d >= n {
                break;
            }
            let q_cnt = usize::from(q_cnt_u8);
            let last_len = usize::from(last_len_u8);
            let need_words = usize::from(need_w_u16);
            let used = MASK_BYTES + q_cnt * QUANTUM;
            unpack_u32s_to_bytes(&links[lstart as usize..], &mut lit_buf[..used]);

            if w_end - w_pos < need_words {
                let rem = w_end - w_pos;
                word_buf.copy_within(w_pos..w_end, 0);
                w_pos = 0;
                w_end = rem;
                while w_end < need_words && ew_idx < self.evac_word.len() {
                    let (wstart, cnt_u16) = self.evac_word[ew_idx];
                    ew_idx += 1;
                    let cnt = usize::from(cnt_u16);
                    let mut tmp_bytes = [0u8; PAGE_BYTES];
                    unpack_u32s_to_bytes(&links[wstart as usize..], &mut tmp_bytes[..cnt * 2]);
                    read_u16_slice_le(&tmp_bytes[..cnt * 2], &mut word_buf[w_end..w_end + cnt]);
                    w_end += cnt;
                }
            }
            d = spell_lit_page_clamped(
                &lit_buf,
                0,
                q_cnt,
                last_len,
                word_buf,
                &mut w_pos,
                d,
                slots,
                widths,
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
fn spell_qtail_clamped(
    lit_buf: &[u8],
    lit_base: usize,
    q_len: usize,
    mut mask: u32,
    mut prev: usize,
    word_buf: &[u16],
    w_pos: &mut usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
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
        let lpos = lit_base + prev;
        let tmp: [u8; 16] = lit_buf[lpos..lpos + 16].try_into().unwrap();
        out[d..d + 16].copy_from_slice(&tmp);
        if run > 16 {
            let tmp2: [u8; 16] = lit_buf[lpos + 16..lpos + 32].try_into().unwrap();
            out[d + 16..d + 32].copy_from_slice(&tmp2);
        }
        d += run;
        if d >= n {
            return n;
        }
        prev = bit + 1;
        mask &= mask - 1;

        let w = usize::from(word_buf[*w_pos]);
        *w_pos += 1;
        let len = widths[w];
        if len == LONG {
            let value = long_word(&slots[w], long);
            if d + value.len() > n {
                out[d..n].copy_from_slice(&value[..n - d]);
                return n;
            }
            out[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        } else {
            out[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        }
    }
    if d >= n {
        return n;
    }
    let tail_run = q_len - prev;
    if tail_run > 0 {
        let lpos = lit_base + prev;
        let tmp: [u8; 16] = lit_buf[lpos..lpos + 16].try_into().unwrap();
        out[d..d + 16].copy_from_slice(&tmp);
        if tail_run > 16 {
            let tmp2: [u8; 16] = lit_buf[lpos + 16..lpos + 32].try_into().unwrap();
            out[d + 16..d + 32].copy_from_slice(&tmp2);
        }
        d += tail_run;
    }
    d
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_lit_page_clamped(
    lit_buf: &[u8],
    start_q: usize,
    q_cnt: usize,
    last_len: usize,
    word_buf: &[u16],
    w_pos: &mut usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut [u8],
) -> usize {
    for qi in start_q..q_cnt {
        if d >= n {
            return n;
        }
        let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
        let mask = u32::from_le_bytes(lit_buf[qi * 4..qi * 4 + 4].try_into().unwrap());
        let lit_base = MASK_BYTES + qi * QUANTUM;
        if mask == 0 {
            let chunk: [u8; 32] = lit_buf[lit_base..lit_base + 32].try_into().unwrap();
            out[d..d + 32].copy_from_slice(&chunk);
            d += q_len;
            continue;
        }
        d = spell_qtail_clamped(
            lit_buf, lit_base, q_len, mask, 0, word_buf, w_pos, d, slots, widths, long, n, out,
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
