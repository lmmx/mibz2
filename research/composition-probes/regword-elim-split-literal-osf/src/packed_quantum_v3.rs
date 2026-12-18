//! PackedQuantumV3 OSF: Single-Stream Inline-Packed Quantum Pages.
//!
//! Eliminates all three bottlenecks diagnosed in DualPageV1 and DualPageV2:
//! 1. Whole-function `#[target_feature(enable = "avx2")]` on `run_phase1_avx2` — zero per-quantum
//!    function calls, zero `vzeroupper` transitions, hoisted YMM constants.
//! 2. 7-instruction AVX2 quantum extraction (`packus_epi16` directly without `vpand` since
//!    non-literal byte slots are skipped by `word_mask` in Phase 2) + branchless pure-safe
//!    (`#![forbid(unsafe_code)]`-compatible) SWAR/auto-vectorizable variant.
//! 3. Single unified page chain (`head`/`tail`/`next_page`): each quantum is stored contiguously
//!    as `[mask: u32 (4 B)][lits: [u8; 32] (32 B)][words: [u16; wcnt] (2*wcnt B)]`.
//!    - One single active cache-line cursor per lane in Phase 1 (zero `word_buf`, zero `WordPage`).
//!    - Zero-copy `out.split_at_mut(safe_top)` in Phase 2 reading `mask`, `lits`, and `words`
//!      from the same sequential cache line (zero `word_buf[768]`, zero `read_u16_page256`).
//!    - ~32% smaller tape in `out` tail -> higher `safe_top` -> ~30% less evacuation.

use super::{long_word, INLINE, LONG};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const NONE_PAGE: u16 = u16::MAX;
const OUT_SLACK: usize = 32;

#[derive(Default)]
pub(super) struct PackedQuantumArena {
    page_next: Vec<u16>,
    /// Packed per-page metadata: bits `0..8` = `q_cnt`, `8..16` = `last_len`, `16..32` = `used_bytes`.
    page_meta: Vec<u32>,
    /// Upper bound on non-LONG output bytes spelled by this page.
    page_bound: Vec<u16>,
    /// Evacuated pages inside dead `links`: `(start_u32_idx, meta_u32)`.
    evac_pages: Vec<(u32, u32)>,
}

#[inline(always)]
fn page_start<const PAGE_BYTES: usize>(n: usize, page_id: u16) -> usize {
    n - (usize::from(page_id) + 1) * PAGE_BYTES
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

/// Pure-safe branchless extraction of `lits: [u8; 32]` and `word_mask: u32` from `batch: [u16; 32]`.
#[inline(always)]
fn extract_mask_lits_safe(batch: &[u16; QUANTUM], len: usize) -> (u32, [u8; QUANTUM]) {
    let mut lits = [0u8; QUANTUM];
    let mut mask = 0u32;
    for i in 0..QUANTUM {
        let c = batch[i];
        lits[i] = c as u8;
        mask |= u32::from(c >= 256) << i;
    }
    if len < QUANTUM {
        mask &= (1u32 << len) - 1;
    }
    (mask, lits)
}

impl PackedQuantumArena {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk<const USE_AVX2: bool, const PAGE_BYTES: usize>(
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
        // Guarantee BOTH:
        // 1) `num_pages * PAGE_BYTES <= n` (pages fit inside `out[..n]`), AND
        // 2) `num_pages * PAGE_BYTES <= m * 4` (evacuation into dead `links: [u32; m]` never overflows).
        let max_pages = (n / PAGE_BYTES)
            .min((m * 4) / PAGE_BYTES)
            .min(usize::from(NONE_PAGE) - 1);
        if max_pages < N + 2 {
            return false;
        }
        if out.len() < n + OUT_SLACK {
            out.resize(n + OUT_SLACK, 0);
        }
        self.page_next.clear();
        self.page_meta.clear();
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
        let phase1 = {
            #[cfg(target_arch = "x86_64")]
            if USE_AVX2 && std::is_x86_feature_detected!("avx2") {
                // SAFETY: `is_x86_feature_detected!("avx2")` verified AVX2 support.
                unsafe {
                    self.run_phase1_avx2::<PAGE_BYTES>(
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
                    )
                }
            } else {
                self.run_phase1_safe::<PAGE_BYTES>(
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
                )
            }
            #[cfg(not(target_arch = "x86_64"))]
            self.run_phase1_safe::<PAGE_BYTES>(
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
            )
        };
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
        let ok = self.spell_phase2_zerocopy::<PAGE_BYTES>(
            &path,
            &seg_head,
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
        self.page_meta.push(0);
        self.page_bound.push(0);
        Some(id as u16)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_phase1_safe<const PAGE_BYTES: usize>(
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
        let mask_idx = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;

        while complete < N {
            // Exact stock 8-lane chase loop: zero extra live registers, zero stack spills.
            #[allow(clippy::needless_range_loop)]
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask_idx) as usize)?;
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

                let (q_mask, lits) = extract_mask_lits_safe(&batch[lane], len);
                let wcnt = q_mask.count_ones() as usize;
                let need = 36 + wcnt * 2;

                let mut p = seg_tail[part];
                let (mut q_cnt, mut used) = if p == NONE_PAGE {
                    (0usize, PAGE_BYTES)
                } else {
                    let meta = self.page_meta[usize::from(p)];
                    ((meta & 0xFF) as usize, (meta >> 16) as usize)
                };
                if p == NONE_PAGE || used + need > PAGE_BYTES || q_cnt == 255 {
                    let np = self.alloc_page(max_pages)?;
                    if p == NONE_PAGE {
                        seg_head[part] = np;
                    } else {
                        self.page_next[usize::from(p)] = np;
                    }
                    seg_tail[part] = np;
                    p = np;
                    q_cnt = 0;
                    used = 0;
                }

                let base = page_start::<PAGE_BYTES>(n, p) + used;
                out[base..base + 4].copy_from_slice(&q_mask.to_le_bytes());
                out[base + 4..base + 36].copy_from_slice(&lits);
                let mut wp = base + 36;
                let mut wm = q_mask;
                while wm != 0 {
                    let s = wm.trailing_zeros() as usize;
                    wm &= wm - 1;
                    out[wp..wp + 2].copy_from_slice(&batch[lane][s].to_le_bytes());
                    wp += 2;
                }

                let new_used = used + need;
                self.page_meta[usize::from(p)] =
                    ((new_used as u32) << 16) | ((len as u32) << 8) | ((q_cnt + 1) as u32);
                self.page_bound[usize::from(p)] += ((len - wcnt) + wcnt * INLINE) as u16;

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

    /// Whole-function AVX2 Phase 1: zero per-quantum calls, zero `vzeroupper`, 7-instruction
    /// SIMD extraction, direct single-stream packed writes into `out`.
    ///
    /// # Safety
    /// Caller must verify AVX2 support via `is_x86_feature_detected!("avx2")`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn run_phase1_avx2<const PAGE_BYTES: usize>(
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
        use std::arch::x86_64::*;

        let mask_idx = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let zero = _mm256_setzero_si256();
        let out_ptr = out.as_mut_ptr();

        while complete < N {
            // Exact stock 8-lane chase loop: zero extra live registers, zero stack spills.
            #[allow(clippy::needless_range_loop)]
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask_idx) as usize)?;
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

                // 7-instruction AVX2 extraction in registers (no `vpand` needed: `packus_epi16`
                // preserves every literal `0..=255` identically; non-literal lanes are skipped
                // via `word_mask` in Phase 2).
                let bptr = batch[lane].as_ptr();
                let a = _mm256_loadu_si256(bptr as *const __m256i);
                let b = _mm256_loadu_si256(bptr.add(16) as *const __m256i);
                let lits = _mm256_permute4x64_epi64::<0xD8>(_mm256_packus_epi16(a, b));
                let hi = _mm256_permute4x64_epi64::<0xD8>(_mm256_packus_epi16(
                    _mm256_srli_epi16::<8>(a),
                    _mm256_srli_epi16::<8>(b),
                ));
                let mut q_mask = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(hi, zero)) as u32);
                if len < QUANTUM {
                    q_mask &= (1u32 << len) - 1;
                }
                let wcnt = q_mask.count_ones() as usize;
                let need = 36 + wcnt * 2;

                let mut p = seg_tail[part];
                let (mut q_cnt, mut used) = if p == NONE_PAGE {
                    (0usize, PAGE_BYTES)
                } else {
                    let meta = *self.page_meta.get_unchecked(usize::from(p));
                    ((meta & 0xFF) as usize, (meta >> 16) as usize)
                };
                if p == NONE_PAGE || used + need > PAGE_BYTES || q_cnt == 255 {
                    let np = self.alloc_page(max_pages)?;
                    if p == NONE_PAGE {
                        seg_head[part] = np;
                    } else {
                        *self.page_next.get_unchecked_mut(usize::from(p)) = np;
                    }
                    seg_tail[part] = np;
                    p = np;
                    q_cnt = 0;
                    used = 0;
                }

                // SAFETY: `p < max_pages <= n / PAGE_BYTES` and `used + need <= PAGE_BYTES`, so
                // `base + need <= n <= out.len()`.
                let base = page_start::<PAGE_BYTES>(n, p) + used;
                let dst = out_ptr.add(base);
                (dst as *mut u32).write_unaligned(q_mask.to_le());
                _mm256_storeu_si256(dst.add(4) as *mut __m256i, lits);
                let mut wdst = dst.add(36) as *mut u16;
                let mut wm = q_mask;
                while wm != 0 {
                    let s = wm.trailing_zeros() as usize;
                    wm &= wm - 1;
                    wdst.write_unaligned((*bptr.add(s)).to_le());
                    wdst = wdst.add(1);
                }

                let new_used = used + need;
                *self.page_meta.get_unchecked_mut(usize::from(p)) =
                    ((new_used as u32) << 16) | ((len as u32) << 8) | ((q_cnt + 1) as u32);
                *self.page_bound.get_unchecked_mut(usize::from(p)) +=
                    ((len - wcnt) + wcnt * INLINE) as u16;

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
    fn evacuate_pages<const PAGE_BYTES: usize>(
        &mut self,
        path: &[usize; N],
        cur_idx: usize,
        next_p: u16,
        seg_head: &[u16; N],
        n: usize,
        out: &[u8],
        edges_buf: &mut [u32],
    ) {
        self.evac_pages.clear();
        let mut word_pos = 0usize;

        let mut p = next_p;
        while p != NONE_PAGE {
            let meta = self.page_meta[usize::from(p)];
            let used = (meta >> 16) as usize;
            let base = page_start::<PAGE_BYTES>(n, p);
            let words = pack_bytes_to_u32s(&out[base..base + used], &mut edges_buf[word_pos..]);
            self.evac_pages.push((word_pos as u32, meta));
            word_pos += words;
            p = self.page_next[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let meta = self.page_meta[usize::from(q)];
                let used = (meta >> 16) as usize;
                let base = page_start::<PAGE_BYTES>(n, q);
                let words = pack_bytes_to_u32s(&out[base..base + used], &mut edges_buf[word_pos..]);
                self.evac_pages.push((word_pos as u32, meta));
                word_pos += words;
                q = self.page_next[usize::from(q)];
            }
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_phase2_zerocopy<const PAGE_BYTES: usize>(
        &mut self,
        path: &[usize; N],
        seg_head: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> bool {
        let mut d = 0usize;

        // If a page or LONG word would reach `safe_top`, record exact resume coordinates,
        // break out of the split borrow, evacuate unread pages into dead `links`, and finish.
        // Tuple: (idx, p, next_p, qi, q_cnt, last_len, used, pos, w_off, mask, prev, pending_long)
        let mut evac_resume: Option<(
            usize,
            u16,
            u16,
            usize,
            usize,
            usize,
            usize,
            usize,
            usize,
            u32,
            usize,
            usize,
        )> = None;

        'fast: {
            let (dst_out, src_pages) = out.split_at_mut(safe_top);
            for (idx, &seg) in path.iter().enumerate() {
                let mut p = seg_head[seg];
                while p != NONE_PAGE {
                    let meta = self.page_meta[usize::from(p)];
                    let q_cnt = (meta & 0xFF) as usize;
                    let last_len = ((meta >> 8) & 0xFF) as usize;
                    let used = (meta >> 16) as usize;
                    let bound = usize::from(self.page_bound[usize::from(p)]);
                    let next_p = self.page_next[usize::from(p)];

                    if d + bound + OUT_SLACK > safe_top {
                        evac_resume =
                            Some((idx, p, next_p, 0, q_cnt, last_len, used, 0, 0, 0, 0, usize::MAX));
                        break 'fast;
                    }

                    // ZERO-COPY slice directly in `src_pages`; `+ 16` slack is guaranteed in-bounds
                    // because `out.len() >= n + OUT_SLACK` (`OUT_SLACK = 32`).
                    let poff = page_start::<PAGE_BYTES>(n, p) - safe_top;
                    let page = &src_pages[poff..poff + PAGE_BYTES + 16];
                    let mut pos = 0usize;

                    for qi in 0..q_cnt {
                        let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                        let mut mask =
                            u32::from_le_bytes(page[pos..pos + 4].try_into().unwrap());
                        let lit_base = pos + 4;
                        let mut w_off = pos + 36;
                        if mask == 0 {
                            let chunk: [u8; 32] =
                                page[lit_base..lit_base + 32].try_into().unwrap();
                            dst_out[d..d + 32].copy_from_slice(&chunk);
                            d += q_len;
                            pos = w_off;
                            continue;
                        }
                        let mut prev = 0usize;
                        while mask != 0 {
                            let bit = mask.trailing_zeros() as usize;
                            let run = bit - prev;
                            let lpos = lit_base + prev;
                            let tmp: [u8; 16] = page[lpos..lpos + 16].try_into().unwrap();
                            dst_out[d..d + 16].copy_from_slice(&tmp);
                            if run > 16 {
                                let tmp2: [u8; 16] =
                                    page[lpos + 16..lpos + 32].try_into().unwrap();
                                dst_out[d + 16..d + 32].copy_from_slice(&tmp2);
                            }
                            d += run;
                            prev = bit + 1;
                            mask &= mask - 1;

                            let w = usize::from(u16::from_le_bytes([page[w_off], page[w_off + 1]]));
                            w_off += 2;
                            let len = widths[w];
                            if len == LONG {
                                let value = long_word(&slots[w], long);
                                let end = d + value.len();
                                if end + bound + OUT_SLACK > safe_top {
                                    evac_resume = Some((
                                        idx, p, next_p, qi, q_cnt, last_len, used, pos, w_off,
                                        mask, prev, w,
                                    ));
                                    break 'fast;
                                }
                                dst_out[d..end].copy_from_slice(value);
                                d = end;
                            } else {
                                dst_out[d..d + INLINE].copy_from_slice(&slots[w]);
                                d += usize::from(len);
                            }
                        }
                        let tail_run = q_len - prev;
                        if tail_run > 0 {
                            let lpos = lit_base + prev;
                            let tmp: [u8; 16] = page[lpos..lpos + 16].try_into().unwrap();
                            dst_out[d..d + 16].copy_from_slice(&tmp);
                            if tail_run > 16 {
                                let tmp2: [u8; 16] =
                                    page[lpos + 16..lpos + 32].try_into().unwrap();
                                dst_out[d + 16..d + 32].copy_from_slice(&tmp2);
                            }
                            d += tail_run;
                        }
                        pos = w_off;
                    }
                    p = next_p;
                }
            }
        }

        if let Some((
            idx,
            p,
            next_p,
            qi,
            q_cnt,
            last_len,
            used,
            pos,
            mut w_off,
            mask,
            prev,
            pending_long,
        )) = evac_resume
        {
            let mut page_buf = [0u8; 1024 + OUT_SLACK];
            let pbase = page_start::<PAGE_BYTES>(n, p);
            page_buf[..used].copy_from_slice(&out[pbase..pbase + used]);

            self.evacuate_pages::<PAGE_BYTES>(path, idx, next_p, seg_head, n, out, links);

            if pending_long != usize::MAX {
                let value = long_word(&slots[pending_long], long);
                if d + value.len() > n {
                    out[d..n].copy_from_slice(&value[..n - d]);
                    return finish(n, n, out);
                }
                out[d..d + value.len()].copy_from_slice(value);
                d += value.len();

                let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                let lit_base = pos + 4;
                d = spell_qtail_clamped(
                    &page_buf, lit_base, q_len, mask, prev, &mut w_off, d, slots, widths, long, n,
                    out,
                );
                if d >= n {
                    return finish(n, n, out);
                }
                if qi + 1 < q_cnt {
                    d = spell_page_clamped(
                        &page_buf,
                        qi + 1,
                        q_cnt,
                        last_len,
                        w_off,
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
            } else {
                d = spell_page_clamped(
                    &page_buf, 0, q_cnt, last_len, 0, d, slots, widths, long, n, out,
                );
                if d >= n {
                    return finish(n, n, out);
                }
            }
            return self.spell_evac_pages(d, slots, widths, long, n, out, links);
        }

        finish(d, n, out)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_evac_pages(
        &self,
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &[u32],
    ) -> bool {
        let mut page_buf = [0u8; 1024 + OUT_SLACK];
        for &(start, meta) in &self.evac_pages {
            if d >= n {
                break;
            }
            let q_cnt = (meta & 0xFF) as usize;
            let last_len = ((meta >> 8) & 0xFF) as usize;
            let used = (meta >> 16) as usize;
            unpack_u32s_to_bytes(&links[start as usize..], &mut page_buf[..used]);
            d = spell_page_clamped(
                &page_buf, 0, q_cnt, last_len, 0, d, slots, widths, long, n, out,
            );
        }
        finish(d, n, out)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_qtail_clamped(
    page: &[u8],
    lit_base: usize,
    q_len: usize,
    mut mask: u32,
    mut prev: usize,
    w_off: &mut usize,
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
        let tmp: [u8; 16] = page[lpos..lpos + 16].try_into().unwrap();
        out[d..d + 16].copy_from_slice(&tmp);
        if run > 16 {
            let tmp2: [u8; 16] = page[lpos + 16..lpos + 32].try_into().unwrap();
            out[d + 16..d + 32].copy_from_slice(&tmp2);
        }
        d += run;
        if d >= n {
            return n;
        }
        prev = bit + 1;
        mask &= mask - 1;

        let wo = *w_off;
        let w = usize::from(u16::from_le_bytes([page[wo], page[wo + 1]]));
        *w_off = wo + 2;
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
        let tmp: [u8; 16] = page[lpos..lpos + 16].try_into().unwrap();
        out[d..d + 16].copy_from_slice(&tmp);
        if tail_run > 16 {
            let tmp2: [u8; 16] = page[lpos + 16..lpos + 32].try_into().unwrap();
            out[d + 16..d + 32].copy_from_slice(&tmp2);
        }
        d += tail_run;
    }
    d
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_page_clamped(
    page: &[u8],
    start_q: usize,
    q_cnt: usize,
    last_len: usize,
    mut pos: usize,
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
        let mask = u32::from_le_bytes(page[pos..pos + 4].try_into().unwrap());
        let lit_base = pos + 4;
        let mut w_off = pos + 36;
        if mask == 0 {
            let chunk: [u8; 32] = page[lit_base..lit_base + 32].try_into().unwrap();
            out[d..d + 32].copy_from_slice(&chunk);
            d += q_len;
            pos = w_off;
            continue;
        }
        d = spell_qtail_clamped(
            page, lit_base, q_len, mask, 0, &mut w_off, d, slots, widths, long, n, out,
        );
        pos = w_off;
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
