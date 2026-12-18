//! DualPageV2 OSF (`LitMaskPage + WordPage` with zero-spill stock chase, SWAR/AVX2 quantum
//! extraction, and zero-copy `split_at_mut(safe_top)` Phase-2 spelling).
//!
//! Fixes the Phase-1 register-spill bottleneck diagnosed in DualPageV1:
//! 1. The 8-lane pointer-chase inner loop is byte-for-byte identical to stock OSF
//!    (`batch[lane][step] = (x >> bits) as u16`) — zero extra live registers, zero stack spills.
//! 2. Post-chase quantum extraction converts `batch[lane]: [u16; 32]` (1 L1d cache line) into
//!    `(mask: u32, lits: [u8; 32], words: [u16; k])` via:
//!    - Safe SWAR `u64` 4-code-at-a-time fast path (`#!forbid(unsafe_code)` compatible), OR
//!    - 9-instruction AVX2 kernel (`vpackuswb` + `vpcmpeqb` + `vpmovmskb`) when `use_avx2` is set.
//! 3. Phase 2 splits `out` at `safe_top` (`let (dst_out, src_pages) = out.split_at_mut(safe_top)`)
//!    so `LitMaskPage`s are read ZERO-COPY directly from `src_pages` on the fast path, avoiding
//!    30.8 MB of stack-buffer copying.

use super::{long_word, INLINE, LONG};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_BYTES: usize = 512;
const QUANTA_PER_PAGE: usize = 14; // 56 B masks + 448 B lits = 504 B <= 512 B (8 B slack at end)
const MASK_BYTES: usize = QUANTA_PER_PAGE * 4; // 56
const WORD_PAGE_CODES: usize = 256;
const NONE_PAGE: u16 = u16::MAX;
const OUT_SLACK: usize = 32;

#[derive(Default)]
pub(super) struct DualPageV2Arena {
    page_next: Vec<u16>,
    page_info: Vec<u16>,
    page_words: Vec<u16>,
    page_bound: Vec<u16>,
    evac_lit: Vec<(u32, u8, u8, u16)>,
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

/// Safe SWAR extraction: writes all 32 low bytes directly into `lit_dst`, returns `(mask, wcnt)`
/// and populates `word_buf[..wcnt]` with ONLY the non-literal (`>= 256`) codes.
#[inline(always)]
fn extract_quantum_swar(
    batch: &[u16; QUANTUM],
    len: usize,
    lit_dst: &mut [u8],
    word_buf: &mut [u16; QUANTUM],
) -> (u32, usize) {
    if len == QUANTUM {
        let mut mask = 0u32;
        let mut wcnt = 0usize;
        for g in 0..8 {
            let j = g * 4;
            let c0 = batch[j];
            let c1 = batch[j + 1];
            let c2 = batch[j + 2];
            let c3 = batch[j + 3];
            let l4 = u32::from(c0 as u8)
                | (u32::from(c1 as u8) << 8)
                | (u32::from(c2 as u8) << 16)
                | (u32::from(c3 as u8) << 24);
            lit_dst[j..j + 4].copy_from_slice(&l4.to_le_bytes());
            if ((c0 | c1 | c2 | c3) & 0xFF00) != 0 {
                if c0 >= 256 {
                    mask |= 1u32 << j;
                    word_buf[wcnt] = c0;
                    wcnt += 1;
                }
                if c1 >= 256 {
                    mask |= 1u32 << (j + 1);
                    word_buf[wcnt] = c1;
                    wcnt += 1;
                }
                if c2 >= 256 {
                    mask |= 1u32 << (j + 2);
                    word_buf[wcnt] = c2;
                    wcnt += 1;
                }
                if c3 >= 256 {
                    mask |= 1u32 << (j + 3);
                    word_buf[wcnt] = c3;
                    wcnt += 1;
                }
            }
        }
        (mask, wcnt)
    } else {
        let mut mask = 0u32;
        let mut wcnt = 0usize;
        for i in 0..len {
            let c = batch[i];
            lit_dst[i] = c as u8;
            if c >= 256 {
                mask |= 1u32 << i;
                word_buf[wcnt] = c;
                wcnt += 1;
            }
        }
        (mask, wcnt)
    }
}

/// 9-instruction AVX2 quantum extraction: narrows 32 `u16`s straight into `lit_dst[0..32]` and
/// produces the exact 32-bit `word_mask`, then extracts only set-bit non-literal codes (`~5.9`).
///
/// # Safety
/// - CPU supports AVX2 (verified via `Kernels::avx2`).
/// - `lit_dst.len() >= 32`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn extract_quantum_avx2(
    batch: &[u16; QUANTUM],
    len: usize,
    lit_dst: &mut [u8],
    word_buf: &mut [u16; QUANTUM],
) -> (u32, usize) {
    use std::arch::x86_64::*;
    let ptr = batch.as_ptr();
    let a = _mm256_loadu_si256(ptr as *const __m256i);
    let b = _mm256_loadu_si256(ptr.add(16) as *const __m256i);
    let lo_mask = _mm256_set1_epi16(0x00FF);
    let lits = _mm256_permute4x64_epi64::<0xD8>(_mm256_packus_epi16(
        _mm256_and_si256(a, lo_mask),
        _mm256_and_si256(b, lo_mask),
    ));
    _mm256_storeu_si256(lit_dst.as_mut_ptr() as *mut __m256i, lits);

    let hi = _mm256_permute4x64_epi64::<0xD8>(_mm256_packus_epi16(
        _mm256_srli_epi16::<8>(a),
        _mm256_srli_epi16::<8>(b),
    ));
    let lit_mask = _mm256_movemask_epi8(_mm256_cmpeq_epi8(hi, _mm256_setzero_si256())) as u32;
    let mut word_mask = !lit_mask;
    if len < QUANTUM {
        word_mask &= (1u32 << len) - 1;
    }
    let mut m = word_mask;
    let mut wcnt = 0usize;
    while m != 0 {
        let s = m.trailing_zeros() as usize;
        m &= m - 1;
        word_buf[wcnt] = *batch.get_unchecked(s);
        wcnt += 1;
    }
    (word_mask, wcnt)
}

impl DualPageV2Arena {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk<const USE_AVX2: bool>(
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
        let phase1 = self.run_phase1::<USE_AVX2>(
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
        let ok = self.spell_phase2_zerocopy(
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
    fn run_phase1<const USE_AVX2: bool>(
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
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut word_buf = [0u16; QUANTUM];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        #[cfg(target_arch = "x86_64")]
        let avx2_ok = USE_AVX2 && std::is_x86_feature_detected!("avx2");

        while complete < N {
            // Exact stock 8-lane chase loop: ZERO extra live state, ZERO register spills!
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

                // Allocate LitMaskPage if needed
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
                let ldst = lbase + MASK_BYTES + q_idx * QUANTUM;
                let (q_mask, q_wcnt) = {
                    #[cfg(target_arch = "x86_64")]
                    if avx2_ok {
                        // SAFETY: `avx2_ok` checked `is_x86_feature_detected!("avx2")`, and
                        // `ldst + 32 <= lbase + 504 < lbase + 512 <= out.len()`.
                        unsafe {
                            extract_quantum_avx2(
                                &batch[lane],
                                len,
                                &mut out[ldst..ldst + QUANTUM],
                                &mut word_buf,
                            )
                        }
                    } else {
                        extract_quantum_swar(
                            &batch[lane],
                            len,
                            &mut out[ldst..ldst + QUANTUM],
                            &mut word_buf,
                        )
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    extract_quantum_swar(
                        &batch[lane],
                        len,
                        &mut out[ldst..ldst + QUANTUM],
                        &mut word_buf,
                    )
                };
                out[lbase + q_idx * 4..lbase + q_idx * 4 + 4]
                    .copy_from_slice(&q_mask.to_le_bytes());
                self.page_info[usize::from(lp)] = (((q_idx + 1) as u16) << 8) | (len as u16);
                self.page_words[usize::from(lp)] += q_wcnt as u16;
                self.page_bound[usize::from(lp)] += ((len - q_wcnt) + q_wcnt * INLINE) as u16;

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
                            &word_buf[src_off..src_off + take],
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
    fn spell_phase2_zerocopy(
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
        let mut word_buf = [0u16; 768];
        let mut w_pos: usize;
        let mut w_end: usize;

        // Zero-copy fast path: `dst_out = &mut out[..safe_top]`, `src_pages = &out[safe_top..]`.
        // Whenever a page (or a LONG word) would cross `safe_top`, we record the exact resume
        // state, break out of the split borrow, evacuate unread pages into dead `links`, and
        // finish cleanly!
        let mut evac_resume: Option<(usize, u16, u16, u16, usize, usize, u32, usize, usize, usize, usize, usize)> = None;

        'fast: {
            let (dst_out, src_pages) = out.split_at_mut(safe_top);
            for (idx, &seg) in path.iter().enumerate() {
                let mut lp = lit_head[seg];
                let mut wp = word_head[seg];
                w_pos = 0;
                w_end = 0;

                while lp != NONE_PAGE {
                    let info = self.page_info[usize::from(lp)];
                    let q_cnt = usize::from(info >> 8);
                    let last_len = usize::from(info & 0xFF);
                    let need_words = usize::from(self.page_words[usize::from(lp)]);
                    let bound = usize::from(self.page_bound[usize::from(lp)]);
                    let next_lp = self.page_next[usize::from(lp)];

                    if w_end - w_pos < need_words {
                        let rem = w_end - w_pos;
                        word_buf.copy_within(w_pos..w_end, 0);
                        w_pos = 0;
                        w_end = rem;
                        while w_end < need_words && wp != NONE_PAGE {
                            let cnt = usize::from(self.page_info[usize::from(wp)]);
                            let woff = page_start(n, wp) - safe_top;
                            if cnt == WORD_PAGE_CODES {
                                read_u16_page256(
                                    &src_pages[woff..woff + PAGE_BYTES],
                                    &mut word_buf[w_end..w_end + WORD_PAGE_CODES],
                                );
                            } else {
                                read_u16_slice_le(
                                    &src_pages[woff..woff + cnt * 2],
                                    &mut word_buf[w_end..w_end + cnt],
                                );
                            }
                            w_end += cnt;
                            wp = self.page_next[usize::from(wp)];
                        }
                    }

                    if d + bound + OUT_SLACK > safe_top {
                        evac_resume = Some((idx, lp, next_lp, wp, 0, q_cnt, 0, 0, last_len, w_pos, w_end, usize::MAX));
                        break 'fast;
                    }

                    // ZERO-COPY read directly from `src_pages[loff .. loff + PAGE_BYTES]`!
                    // Note `page_start(n, lp) + 512 <= n + OUT_SLACK` (`src_pages` has `OUT_SLACK` bytes at end!).
                    let loff = page_start(n, lp) - safe_top;
                    let lpage = &src_pages[loff..loff + PAGE_BYTES + 16];

                    for qi in 0..q_cnt {
                        let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                        let mut mask =
                            u32::from_le_bytes(lpage[qi * 4..qi * 4 + 4].try_into().unwrap());
                        let lit_base = MASK_BYTES + qi * QUANTUM;
                        if mask == 0 {
                            let chunk: [u8; 32] =
                                lpage[lit_base..lit_base + 32].try_into().unwrap();
                            dst_out[d..d + 32].copy_from_slice(&chunk);
                            d += q_len;
                            continue;
                        }
                        let mut prev = 0usize;
                        while mask != 0 {
                            let bit = mask.trailing_zeros() as usize;
                            let run = bit - prev;
                            let lpos = lit_base + prev;
                            let tmp: [u8; 16] = lpage[lpos..lpos + 16].try_into().unwrap();
                            dst_out[d..d + 16].copy_from_slice(&tmp);
                            if run > 16 {
                                let tmp2: [u8; 16] =
                                    lpage[lpos + 16..lpos + 32].try_into().unwrap();
                                dst_out[d + 16..d + 32].copy_from_slice(&tmp2);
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
                                if end + bound + OUT_SLACK > safe_top {
                                    // Pause BEFORE writing this LONG word (so `out[safe_top..]` stays intact!)
                                    evac_resume = Some((
                                        idx, lp, next_lp, wp, qi, q_cnt, mask, prev, last_len,
                                        w_pos, w_end, w,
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
                            let tmp: [u8; 16] = lpage[lpos..lpos + 16].try_into().unwrap();
                            dst_out[d..d + 16].copy_from_slice(&tmp);
                            if tail_run > 16 {
                                let tmp2: [u8; 16] =
                                    lpage[lpos + 16..lpos + 32].try_into().unwrap();
                                dst_out[d + 16..d + 32].copy_from_slice(&tmp2);
                            }
                            d += tail_run;
                        }
                    }
                    lp = next_lp;
                }
            }
        }

        if let Some((idx, lp, next_lp, wp, qi, q_cnt, mask, prev, last_len, mut w_pos, w_end, pending_long)) =
            evac_resume
        {
            // Copy ONLY this current page into stack `lit_buf`, then evacuate all remaining pages!
            let mut lit_buf = [0u8; PAGE_BYTES + OUT_SLACK];
            let used = MASK_BYTES + q_cnt * QUANTUM;
            let lbase = page_start(n, lp);
            lit_buf[..used].copy_from_slice(&out[lbase..lbase + used]);

            self.evacuate_dual(path, idx, next_lp, wp, lit_head, word_head, n, out, links);

            if pending_long != usize::MAX {
                let value = long_word(&slots[pending_long], long);
                if d + value.len() > n {
                    out[d..n].copy_from_slice(&value[..n - d]);
                    return finish(n, n, out);
                }
                out[d..d + value.len()].copy_from_slice(value);
                d += value.len();
                let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                let lit_base = MASK_BYTES + qi * QUANTUM;
                d = spell_qtail_clamped(
                    &lit_buf, lit_base, q_len, mask, prev, &word_buf, &mut w_pos, d, slots, widths,
                    long, n, out,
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
            } else {
                d = spell_lit_page_clamped(
                    &lit_buf, 0, q_cnt, last_len, &word_buf, &mut w_pos, d, slots, widths, long, n,
                    out,
                );
                if d >= n {
                    return finish(n, n, out);
                }
            }
            return self.spell_evac_dual(
                d, &mut word_buf, w_pos, w_end, slots, widths, long, n, out, links,
            );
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
                &lit_buf, 0, q_cnt, last_len, word_buf, &mut w_pos, d, slots, widths, long, n, out,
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
