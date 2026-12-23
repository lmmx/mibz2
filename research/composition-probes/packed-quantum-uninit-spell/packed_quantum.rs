//! Economical inline-packed 1024 B quantum OSF tour (`PackedQuantumV4`, #3482) composed
//! natively with:
//! 1. `UninitOut` (`MaybeUninit<u8>` zero-zero-fill output lifetime, #3485 `M2b`)
//! 2. `SelfDesc16` / `Slot16` (`slot[15] = len`, borrowed `&slots[w]`, zero `widths[w]` load)
//! 3. Zero-PLT inline `LONG` copy (`write_long_inline_uninit`)
//! 4. Zero-copy direct byte-view evacuation into dead `links: &mut [u32]` on little-endian targets
//!    (eliminating `pack_bytes_to_u32s` + `unpack_u32s_to_bytes` + `[u8; 1024]` stack copies).
//!
//! Safety: all `unsafe` is strictly scoped inside this module and `uninit_out.rs`, with every
//! pointer/slice precondition proved by construction (documented in `B5.md`).

use std::mem::MaybeUninit;

use crate::rle::Run;
use crate::Kernels;

use super::out_tail_tour::SettleOutcome;
use super::uninit_out::{
    ensure_uninit_cap, raw_uninit_slice, repeat_uninit, trace_cycle, write_bytes_ptr,
    write_bytes_uninit, write_long_inline_ptr, write_long_inline_uninit, write_slot16_ptr,
    write_slot16_uninit, PageSettlementUninit, OUT_SLACK,
};
use super::{long_word, INLINE, LONG};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_BYTES: usize = 1024;
const PAGE_PAD: usize = 16;
const NONE_PAGE: u16 = u16::MAX;

#[cfg(target_arch = "x86_64")]
const fn make_lut8() -> [[u8; 16]; 256] {
    let mut table = [[0x80u8; 16]; 256];
    let mut m = 0usize;
    while m < 256 {
        let mut out = 0usize;
        let mut bit = 0usize;
        while bit < 8 {
            if (m & (1 << bit)) != 0 {
                table[m][out] = (bit * 2) as u8;
                table[m][out + 1] = (bit * 2 + 1) as u8;
                out += 2;
            }
            bit += 1;
        }
        m += 1;
    }
    table
}

#[cfg(target_arch = "x86_64")]
#[repr(align(16))]
struct AlignedLut([[u8; 16]; 256]);

#[cfg(target_arch = "x86_64")]
static LUT8: AlignedLut = AlignedLut(make_lut8());

#[derive(Default)]
pub(crate) struct PackedQuantumArena {
    page_next: Vec<u16>,
    /// Bits `0..8` = `q_cnt`, `8..16` = `last_len`, `16..32` = `used_bytes`.
    page_meta: Vec<u32>,
    page_bound: Vec<u16>,
    /// `(byte_offset_in_links, page_meta)` for each evacuated page.
    evac_pages: Vec<(u32, u32)>,
}

#[inline(always)]
fn page_start(n: usize, page_id: u16) -> usize {
    n - (usize::from(page_id) + 1) * PAGE_BYTES
}

/// Pure-safe branchless SWAR `u64` extraction of `lits: [u8; 32]` and `word_mask: u32`.
#[inline(always)]
fn extract_swar_branchless(batch: &[u16; QUANTUM], len: usize) -> (u32, [u8; QUANTUM]) {
    let mut lits = [0u8; QUANTUM];
    let mut mask = 0u32;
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
        lits[j..j + 4].copy_from_slice(&l4.to_le_bytes());
        let v = u64::from(c0)
            | (u64::from(c1) << 16)
            | (u64::from(c2) << 32)
            | (u64::from(c3) << 48);
        let hi = (v >> 8) & 0x00FF_00FF_00FF_00FFu64;
        let nz = (hi | hi.wrapping_add(0x007F_007F_007F_007Fu64)) & 0x0080_0080_0080_0080u64;
        let m4 = (nz.wrapping_mul(0x0020_0040_0080_0100u64) >> 60) as u32;
        mask |= m4 << j;
    }
    if len < QUANTUM {
        mask &= (1u32 << len) - 1;
    }
    (mask, lits)
}

#[inline(always)]
fn seal_page_pad(buf: &mut [MaybeUninit<u8>], n: usize, p: u16, used: usize) {
    debug_assert!(used + PAGE_PAD <= PAGE_BYTES);
    write_slot16_uninit(buf, page_start(n, p) + used, &[0u8; PAGE_PAD]);
}

impl PackedQuantumArena {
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

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_walk<
        const UNINIT: bool,
        const USE_AVX2: bool,
        const SLOT16: bool,
        const INLINE_LONG: bool,
    >(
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
        if slots.len() != widths.len() {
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
            .min((m * 4) / PAGE_BYTES)
            .min(usize::from(NONE_PAGE) - 1);
        if max_pages < N + 2 {
            return false;
        }
        let need = n + OUT_SLACK;
        if UNINIT {
            out.clear();
            if out.capacity() < need {
                out.reserve(need);
            }
        } else if out.len() < need {
            out.resize(need, 0);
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

        // SAFETY: `out.capacity() >= need`; `buf` has exclusive access to `out`'s backing memory
        // until `try_walk` completes and calls `out.set_len(n)` (or returns `false`).
        let buf: &mut [MaybeUninit<u8>] = unsafe {
            std::slice::from_raw_parts_mut(out.as_mut_ptr().cast::<MaybeUninit<u8>>(), need)
        };

        let phase1 = {
            #[cfg(target_arch = "x86_64")]
            if USE_AVX2 && std::is_x86_feature_detected!("avx2") {
                // SAFETY: `is_x86_feature_detected!("avx2")` confirmed AVX2 support.
                unsafe {
                    self.run_phase1_avx2_pshufb(
                        links,
                        &initial,
                        root,
                        bits,
                        stop,
                        n,
                        max_pages,
                        buf,
                        &mut seg_head,
                        &mut seg_tail,
                    )
                }
            } else {
                self.run_phase1_swar(
                    links,
                    &initial,
                    root,
                    bits,
                    stop,
                    n,
                    max_pages,
                    buf,
                    &mut seg_head,
                    &mut seg_tail,
                )
            }
            #[cfg(not(target_arch = "x86_64"))]
            self.run_phase1_swar(
                links,
                &initial,
                root,
                bits,
                stop,
                n,
                max_pages,
                buf,
                &mut seg_head,
                &mut seg_tail,
            )
        };

        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, num_pages)) = phase1 else {
            return false;
        };

        // Seal the 16-byte pad on every segment's final tail page so every byte in
        // `[page_start(p)..page_start(p) + used + PAGE_PAD]` is unconditionally initialized.
        for &p in &seg_tail {
            if p != NONE_PAGE {
                let used = (self.page_meta[usize::from(p)] >> 16) as usize;
                seal_page_pad(buf, n, p, used);
            }
        }

        let safe_top = n - num_pages * PAGE_BYTES;
        let final_d = self.spell_phase2::<SLOT16, INLINE_LONG>(
            &path, &seg_head, safe_top, slots, widths, long, n, buf, links,
        );

        // SAFETY: `spell_phase2` initialized `buf[0..final_d.min(n)]` (`final_d > 0` because
        // `m > 0`). `repeat_uninit` initializes any remainder `[final_d..n]`, so `buf[0..n]` is
        // 100% initialized before `out.set_len(n)`.
        unsafe {
            repeat_uninit(final_d.min(n), n, buf);
            out.set_len(n);
        }
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_phase1_swar(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        buf: &mut [MaybeUninit<u8>],
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        let m = links.len();
        let mask_idx = (1u32 << bits) - 1;
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0usize;
        let mut taken = 0usize;

        while complete < N {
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

                let (q_mask, lits) = extract_swar_branchless(&batch[lane], len);
                let wcnt = q_mask.count_ones() as usize;
                let need = 36 + wcnt * 2;

                let mut p = seg_tail[part];
                let (mut q_cnt, mut used) = if p == NONE_PAGE {
                    (0usize, PAGE_BYTES)
                } else {
                    let meta = self.page_meta[usize::from(p)];
                    ((meta & 0xFF) as usize, (meta >> 16) as usize)
                };
                if p == NONE_PAGE || used + need + PAGE_PAD > PAGE_BYTES || q_cnt == 255 {
                    if p != NONE_PAGE {
                        seal_page_pad(buf, n, p, used);
                    }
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

                let base = page_start(n, p) + used;
                write_bytes_uninit(buf, base, &q_mask.to_le_bytes());
                write_bytes_uninit(buf, base + 4, &lits);
                let mut woff = base + 36;
                let mut wm = q_mask;
                while wm != 0 {
                    let bit = wm.trailing_zeros() as usize;
                    let b = batch[lane][bit].to_le_bytes();
                    buf[woff].write(b[0]);
                    buf[woff + 1].write(b[1]);
                    woff += 2;
                    wm &= wm - 1;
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

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn run_phase1_avx2_pshufb(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        buf: &mut [MaybeUninit<u8>],
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        use std::arch::x86_64::*;

        let m = links.len();
        let mask_idx = (1u32 << bits) - 1;
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0usize;
        let mut taken = 0usize;

        let zero = _mm256_setzero_si256();
        let lut_ptr = LUT8.0.as_ptr();
        let out_ptr = buf.as_mut_ptr().cast::<u8>();

        while complete < N {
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
                if p == NONE_PAGE || used + need + PAGE_PAD > PAGE_BYTES || q_cnt == 255 {
                    if p != NONE_PAGE {
                        // Seal the 16-byte pad at the end of the completed page.
                        let pad_dst = out_ptr.add(page_start(n, p) + used);
                        _mm_storeu_si128(pad_dst as *mut __m128i, _mm_setzero_si128());
                    }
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

                // SAFETY: `p < max_pages <= n / PAGE_BYTES` and `used + need + PAGE_PAD <= PAGE_BYTES`,
                // so every store below stays strictly inside `[page_start(p), page_start(p) + PAGE_BYTES)`.
                let base = page_start(n, p) + used;
                let dst = out_ptr.add(base);
                (dst as *mut u32).write_unaligned(q_mask.to_le());
                _mm256_storeu_si256(dst.add(4) as *mut __m256i, lits);

                if q_mask != 0 {
                    let mut wdst = dst.add(36) as *mut u16;
                    let m0 = (q_mask & 0xFF) as usize;
                    let m1 = ((q_mask >> 8) & 0xFF) as usize;
                    let m2 = ((q_mask >> 16) & 0xFF) as usize;
                    let m3 = (q_mask >> 24) as usize;

                    let v0 = _mm256_castsi256_si128(a);
                    let v1 = _mm256_extracti128_si256::<1>(a);
                    let v2 = _mm256_castsi256_si128(b);
                    let v3 = _mm256_extracti128_si256::<1>(b);

                    let c0 = _mm_shuffle_epi8(v0, _mm_load_si128(lut_ptr.add(m0) as *const __m128i));
                    _mm_storeu_si128(wdst as *mut __m128i, c0);
                    wdst = wdst.add(m0.count_ones() as usize);

                    let c1 = _mm_shuffle_epi8(v1, _mm_load_si128(lut_ptr.add(m1) as *const __m128i));
                    _mm_storeu_si128(wdst as *mut __m128i, c1);
                    wdst = wdst.add(m1.count_ones() as usize);

                    let c2 = _mm_shuffle_epi8(v2, _mm_load_si128(lut_ptr.add(m2) as *const __m128i));
                    _mm_storeu_si128(wdst as *mut __m128i, c2);
                    wdst = wdst.add(m2.count_ones() as usize);

                    let c3 = _mm_shuffle_epi8(v3, _mm_load_si128(lut_ptr.add(m3) as *const __m128i));
                    _mm_storeu_si128(wdst as *mut __m128i, c3);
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

    /// Evacuate `next_p` and all remaining segments (`path[cur_idx + 1..]`) as raw compact bytes
    /// directly into dead `links: &mut [u32]`, preserving the 16-byte initialized pad per page.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evacuate_remaining_pages(
        &mut self,
        path: &[usize; N],
        cur_idx: usize,
        first_p: u16,
        seg_head: &[u16; N],
        n: usize,
        buf: &[MaybeUninit<u8>],
        links: &mut [u32],
    ) {
        self.evac_pages.clear();
        let cap_bytes = links.len() * 4;
        let dst_ptr = links.as_mut_ptr().cast::<u8>();
        let src_base = buf.as_ptr().cast::<u8>();
        let mut byte_pos = 0usize;

        let mut push_page = |p: u16, page_meta: &[u32], evac_pages: &mut Vec<(u32, u32)>| {
            let meta = page_meta[usize::from(p)];
            let used = (meta >> 16) as usize;
            // Include PAGE_PAD (16 B) so evacuated spelling has the exact same initialized pad!
            let copy_len = (used + PAGE_PAD + 3) & !3;
            debug_assert!(copy_len <= PAGE_BYTES);
            assert!(byte_pos + copy_len <= cap_bytes);
            let base = page_start(n, p);
            // SAFETY: Phase 1 + `seal_page_pad` initialized `[base..base + used + PAGE_PAD]`;
            // if `copy_len > used + PAGE_PAD` (at most 3 bytes for 4B alignment), we only read up to
            // `used + PAGE_PAD` bytes and zero the 0..3 alignment padding bytes.
            unsafe {
                let valid = used + PAGE_PAD;
                std::ptr::copy_nonoverlapping(src_base.add(base), dst_ptr.add(byte_pos), valid);
                if copy_len > valid {
                    std::ptr::write_bytes(dst_ptr.add(byte_pos + valid), 0, copy_len - valid);
                }
            }
            evac_pages.push((byte_pos as u32, meta));
            byte_pos += copy_len;
        };

        let mut p = first_p;
        while p != NONE_PAGE {
            push_page(p, &self.page_meta, &mut self.evac_pages);
            p = self.page_next[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                push_page(q, &self.page_meta, &mut self.evac_pages);
                q = self.page_next[usize::from(q)];
            }
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_phase2<const SLOT16: bool, const INLINE_LONG: bool>(
        &mut self,
        path: &[usize; N],
        seg_head: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        buf: &mut [MaybeUninit<u8>],
        links: &mut [u32],
    ) -> usize {
        let dict_len = widths.len().min(slots.len());
        let slots = &slots[..dict_len];
        let widths = &widths[..dict_len];
        let mut d = 0usize;

        enum EvacAction<'a> {
            None,
            Clamp(&'a [u8]),
            AtPageStart {
                idx: usize,
                p: u16,
            },
            MidPageLong {
                idx: usize,
                p: u16,
                next_p: u16,
                qi: usize,
                q_cnt: usize,
                last_len: usize,
                used: usize,
                pos: usize,
                w_off: usize,
                mask: u32,
                prev: usize,
                pending_long: &'a [u8],
            },
        }

        let action = {
            let (dst_out, src_pages) = buf.split_at_mut(safe_top);
            let dst_ptr = dst_out.as_mut_ptr().cast::<u8>();
            let mut evac = EvacAction::None;

            'fast: for (idx, &seg) in path.iter().enumerate() {
                let mut p = seg_head[seg];
                while p != NONE_PAGE {
                    let meta = self.page_meta[usize::from(p)];
                    let q_cnt = (meta & 0xFF) as usize;
                    let last_len = ((meta >> 8) & 0xFF) as usize;
                    let used = (meta >> 16) as usize;
                    let bound = usize::from(self.page_bound[usize::from(p)]);
                    let next_p = self.page_next[usize::from(p)];

                    if d + bound + OUT_SLACK > safe_top {
                        evac = EvacAction::AtPageStart { idx, p };
                        break 'fast;
                    }

                    let poff = page_start(n, p) - safe_top;
                    // SAFETY: Phase 1 + `seal_page_pad` initialized `[poff..poff + used + PAGE_PAD]`
                    // inside `src_pages` (disjoint from `dst_out`).
                    let page_ptr = unsafe { src_pages.as_ptr().add(poff).cast::<u8>() };
                    let mut pos = 0usize;

                    for qi in 0..q_cnt {
                        let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                        // SAFETY: Every quantum header (`4 + 32` bytes) and its `wcnt` u16 words
                        // plus `PAGE_PAD` (16 B) lie strictly inside `[0..used + PAGE_PAD]`;
                        // `d + bound + OUT_SLACK <= safe_top` keeps every `dst_ptr.add(d)` store
                        // strictly inside `dst_out[..safe_top]`.
                        let mut mask = unsafe {
                            u32::from_le((page_ptr.add(pos) as *const u32).read_unaligned())
                        };
                        let lit_base = pos + 4;
                        let mut w_off = pos + 36;
                        if mask == 0 {
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    page_ptr.add(lit_base),
                                    dst_ptr.add(d),
                                    32,
                                );
                            }
                            d += q_len;
                            pos = w_off;
                            continue;
                        }
                        let mut prev = 0usize;
                        while mask != 0 {
                            let bit = mask.trailing_zeros() as usize;
                            let run = bit - prev;
                            let lpos = lit_base + prev;
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    page_ptr.add(lpos),
                                    dst_ptr.add(d),
                                    16,
                                );
                                if run > 16 {
                                    std::ptr::copy_nonoverlapping(
                                        page_ptr.add(lpos + 16),
                                        dst_ptr.add(d + 16),
                                        16,
                                    );
                                }
                            }
                            d += run;
                            prev = bit + 1;
                            mask &= mask - 1;

                            let w = usize::from(unsafe {
                                u16::from_le((page_ptr.add(w_off) as *const u16).read_unaligned())
                            });
                            w_off += 2;
                            let slot = &slots[w];
                            let len = if SLOT16 { slot[15] } else { widths[w] };
                            if len == LONG {
                                let value = long_word(slot, long);
                                let end = d + value.len();
                                if end > n {
                                    evac = EvacAction::Clamp(value);
                                    break 'fast;
                                }
                                if end + bound + OUT_SLACK > safe_top {
                                    evac = EvacAction::MidPageLong {
                                        idx,
                                        p,
                                        next_p,
                                        qi,
                                        q_cnt,
                                        last_len,
                                        used,
                                        pos,
                                        w_off,
                                        mask,
                                        prev,
                                        pending_long: value,
                                    };
                                    break 'fast;
                                }
                                // SAFETY: `end <= safe_top == dst_out.len()` and `value` is disjoint from `dst_out`.
                                unsafe {
                                    if INLINE_LONG {
                                        write_long_inline_ptr(dst_ptr, d, value);
                                    } else {
                                        write_bytes_ptr(dst_ptr, d, value);
                                    }
                                }
                                d = end;
                            } else {
                                unsafe {
                                    std::ptr::write_unaligned(
                                        dst_ptr.add(d).cast::<[u8; INLINE]>(),
                                        *slot,
                                    );
                                }
                                d += usize::from(len);
                            }
                        }
                        let tail_run = q_len - prev;
                        if tail_run > 0 {
                            let lpos = lit_base + prev;
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    page_ptr.add(lpos),
                                    dst_ptr.add(d),
                                    16,
                                );
                                if tail_run > 16 {
                                    std::ptr::copy_nonoverlapping(
                                        page_ptr.add(lpos + 16),
                                        dst_ptr.add(d + 16),
                                        16,
                                    );
                                }
                            }
                            d += tail_run;
                        }
                        pos = w_off;
                    }
                    p = next_p;
                }
            }
            evac
        };

        match action {
            EvacAction::None => d,
            EvacAction::Clamp(value) => {
                let take = n - d;
                write_bytes_uninit(buf, d, &value[..take]);
                n
            }
            EvacAction::AtPageStart { idx, p } => {
                self.evacuate_remaining_pages(path, idx, p, seg_head, n, buf, links);
                spell_evac_packed_pages::<SLOT16, INLINE_LONG>(
                    &self.evac_pages,
                    links,
                    d,
                    slots,
                    widths,
                    long,
                    n,
                    buf,
                )
            }
            EvacAction::MidPageLong {
                idx,
                p,
                next_p,
                qi,
                q_cnt,
                last_len,
                used,
                pos: cur_pos,
                w_off: cur_w_off,
                mask: cur_mask,
                prev: cur_prev,
                pending_long,
            } => {
                // Save the single interrupted page (<= 1024 B) onto the stack before overwriting `buf`.
                let mut cur_page_buf = [0u8; PAGE_BYTES];
                let valid = used + PAGE_PAD;
                let base = page_start(n, p);
                // SAFETY: Phase 1 + `seal_page_pad` initialized `[base..base + valid]`, `valid <= PAGE_BYTES`.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        buf.as_ptr().add(base).cast::<u8>(),
                        cur_page_buf.as_mut_ptr(),
                        valid,
                    );
                }
                self.evacuate_remaining_pages(path, idx, next_p, seg_head, n, buf, links);

                // Emit the pending LONG word (clamped to `n`).
                let take = pending_long.len().min(n - d);
                if INLINE_LONG && take == pending_long.len() {
                    write_long_inline_uninit(buf, d, pending_long);
                } else {
                    write_bytes_uninit(buf, d, &pending_long[..take]);
                }
                d += take;

                // Finish the remainder of the single interrupted quantum and interrupted page.
                let q_len0 = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                let (d_mid, next_pos) = spell_evac_quantum_tail::<SLOT16, INLINE_LONG>(
                    &cur_page_buf[..valid],
                    cur_pos,
                    cur_w_off,
                    cur_mask,
                    cur_prev,
                    q_len0,
                    d,
                    slots,
                    widths,
                    long,
                    n,
                    buf,
                );
                d = d_mid;
                if d < n && qi + 1 < q_cnt {
                    d = spell_evac_page_from::<SLOT16, INLINE_LONG>(
                        &cur_page_buf[..valid],
                        next_pos,
                        qi + 1,
                        q_cnt,
                        last_len,
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        buf,
                    );
                }
                if d >= n {
                    return n;
                }
                spell_evac_packed_pages::<SLOT16, INLINE_LONG>(
                    &self.evac_pages,
                    links,
                    d,
                    slots,
                    widths,
                    long,
                    n,
                    buf,
                )
            }
        }
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_quantum_tail<const SLOT16: bool, const INLINE_LONG: bool>(
    page: &[u8],
    pos: usize,
    mut w_off: usize,
    mut mask: u32,
    mut prev: usize,
    q_len: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    buf: &mut [MaybeUninit<u8>],
) -> (usize, usize) {
    let lit_base = pos + 4;
    let buf_len = buf.len();
    let dst_ptr = buf.as_mut_ptr().cast::<u8>();
    let page_ptr = page.as_ptr();

    while mask != 0 && d < n {
        let bit = mask.trailing_zeros() as usize;
        let run = bit - prev;
        let lpos = lit_base + prev;
        // SAFETY: `d < n` and `buf_len == n + OUT_SLACK` (`OUT_SLACK == 32`), so 16 B / 32 B
        // writes stay strictly in-bounds; `lpos + 16 <= page.len()` (and `lpos + 32 <= page.len()`
        // when `run > 16`) by the `PAGE_PAD` invariant.
        unsafe {
            std::ptr::copy_nonoverlapping(page_ptr.add(lpos), dst_ptr.add(d), 16);
            if run > 16 {
                std::ptr::copy_nonoverlapping(page_ptr.add(lpos + 16), dst_ptr.add(d + 16), 16);
            }
        }
        d = (d + run).min(n);
        if d >= n {
            return (n, w_off);
        }
        prev = bit + 1;
        mask &= mask - 1;

        let w = usize::from(u16::from_le_bytes([page[w_off], page[w_off + 1]]));
        w_off += 2;
        let slot = &slots[w];
        let len = if SLOT16 { slot[15] } else { widths[w] };
        if len == LONG {
            let value = long_word(slot, long);
            let take = value.len().min(n - d);
            debug_assert!(d + take <= buf_len);
            // SAFETY: `d + take <= n < buf_len` and `value` is disjoint from `buf`.
            unsafe {
                if INLINE_LONG && take == value.len() {
                    write_long_inline_ptr(dst_ptr, d, value);
                } else {
                    write_bytes_ptr(dst_ptr, d, &value[..take]);
                }
            }
            d += take;
        } else {
            debug_assert!(d + INLINE <= buf_len);
            // SAFETY: `d < n` and `buf_len == n + OUT_SLACK >= d + INLINE`.
            unsafe {
                write_slot16_ptr(dst_ptr, d, slot);
            }
            d = (d + usize::from(len)).min(n);
        }
    }
    if d < n {
        let tail_run = q_len - prev;
        if tail_run > 0 {
            let lpos = lit_base + prev;
            unsafe {
                std::ptr::copy_nonoverlapping(page_ptr.add(lpos), dst_ptr.add(d), 16);
                if tail_run > 16 {
                    std::ptr::copy_nonoverlapping(page_ptr.add(lpos + 16), dst_ptr.add(d + 16), 16);
                }
            }
            d = (d + tail_run).min(n);
        }
    }
    (d, w_off)
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_page_from<const SLOT16: bool, const INLINE_LONG: bool>(
    page: &[u8],
    mut pos: usize,
    start_qi: usize,
    q_cnt: usize,
    last_len: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    buf: &mut [MaybeUninit<u8>],
) -> usize {
    let page_ptr = page.as_ptr();
    for qi in start_qi..q_cnt {
        if d >= n {
            return n;
        }
        let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
        let mask = u32::from_le_bytes([page[pos], page[pos + 1], page[pos + 2], page[pos + 3]]);
        let lit_base = pos + 4;
        let w_off = pos + 36;
        if mask == 0 {
            // SAFETY: `d < n`, `buf.len() == n + 32`, `lit_base + 32 <= page.len()`.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    page_ptr.add(lit_base),
                    buf.as_mut_ptr().cast::<u8>().add(d),
                    32,
                );
            }
            d = (d + q_len).min(n);
            pos = w_off;
            continue;
        }
        let (nd, next_pos) = spell_evac_quantum_tail::<SLOT16, INLINE_LONG>(
            page, pos, w_off, mask, 0, q_len, d, slots, widths, long, n, buf,
        );
        d = nd;
        pos = next_pos;
    }
    d
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_packed_pages<const SLOT16: bool, const INLINE_LONG: bool>(
    evac_pages: &[(u32, u32)],
    links: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    buf: &mut [MaybeUninit<u8>],
) -> usize {
    // SAFETY: `links` is an initialized `&[u32]` whose backing bytes were written directly by
    // `evacuate_remaining_pages`; viewing initialized `u32` storage as `&[u8]` is always sound.
    let evac_bytes: &[u8] =
        unsafe { std::slice::from_raw_parts(links.as_ptr().cast::<u8>(), links.len() * 4) };
    for &(byte_off, meta) in evac_pages {
        if d >= n {
            return n;
        }
        let q_cnt = (meta & 0xFF) as usize;
        let last_len = ((meta >> 8) & 0xFF) as usize;
        let used = (meta >> 16) as usize;
        let start = byte_off as usize;
        let page = &evac_bytes[start..start + used + PAGE_PAD];
        d = spell_evac_page_from::<SLOT16, INLINE_LONG>(
            page, 0, 0, q_cnt, last_len, d, slots, widths, long, n, buf,
        );
    }
    d.min(n)
}

// ============================================================================
// Post-#3577 PackedQuantumV4 + SelfDesc16 driving 8 KiB PageSettlementUninit
// ============================================================================

impl PackedQuantumArena {
    /// Packed-quantum Phase 1 (AVX2 PSHUFB / pure-safe SWAR) + collective `tzcnt` Phase 2
    /// spelling driving `#3577`'s 8 KiB local fused CLMUL/RLE1 `PageSettlementUninit<FUSED>`
    /// directly on `MaybeUninit<u8>` (`out.len() == 0`), eliminating pre-output zero-fill.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_walk_settle<
        const USE_AVX2: bool,
        const SLOT16: bool,
        const INLINE_LONG: bool,
        const FUSED: bool,
    >(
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
        rle_runs: &mut Vec<Run>,
        k: Kernels,
    ) -> SettleOutcome {
        if !eligible || slots.len() != widths.len() {
            return SettleOutcome::NotApplied;
        }
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return SettleOutcome::NotApplied;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return SettleOutcome::NotApplied;
        }
        let max_pages = (n / PAGE_BYTES)
            .min((m * 4) / PAGE_BYTES)
            .min(usize::from(NONE_PAGE) - 1);
        if max_pages < N + 2 {
            return SettleOutcome::NotApplied;
        }
        let need = n + OUT_SLACK;
        out.clear();
        if out.capacity() < need {
            out.reserve(need);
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

        let phase1 = {
            // SAFETY: `out.capacity() >= need` and `out.len() == 0`.
            let buf = unsafe { raw_uninit_slice(out, need) };
            let res = {
                #[cfg(target_arch = "x86_64")]
                if USE_AVX2 && k.avx2 {
                    // SAFETY: `k.avx2` confirmed AVX2 support.
                    unsafe {
                        self.run_phase1_avx2_pshufb(
                            links,
                            &initial,
                            root,
                            bits,
                            stop,
                            n,
                            max_pages,
                            buf,
                            &mut seg_head,
                            &mut seg_tail,
                        )
                    }
                } else {
                    self.run_phase1_swar(
                        links,
                        &initial,
                        root,
                        bits,
                        stop,
                        n,
                        max_pages,
                        buf,
                        &mut seg_head,
                        &mut seg_tail,
                    )
                }
                #[cfg(not(target_arch = "x86_64"))]
                self.run_phase1_swar(
                    links,
                    &initial,
                    root,
                    bits,
                    stop,
                    n,
                    max_pages,
                    buf,
                    &mut seg_head,
                    &mut seg_tail,
                )
            };
            if res.is_some() {
                for &p in &seg_tail {
                    if p != NONE_PAGE {
                        let used = (self.page_meta[usize::from(p)] >> 16) as usize;
                        seal_page_pad(buf, n, p, used);
                    }
                }
            }
            res
        };

        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, num_pages)) = phase1 else {
            return SettleOutcome::NotApplied;
        };

        let safe_top = n - num_pages * PAGE_BYTES;
        let mut st = PageSettlementUninit::<FUSED>::new(k, rle_runs);
        match self.spell_phase2_settle::<SLOT16, INLINE_LONG, FUSED>(
            &mut st, &path, &seg_head, safe_top, slots, widths, long, n, out, links,
        ) {
            Some(crc) => SettleOutcome::Finished(crc),
            None => SettleOutcome::RetryFromRuns,
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_phase2_settle<
        const SLOT16: bool,
        const INLINE_LONG: bool,
        const FUSED: bool,
    >(
        &mut self,
        st: &mut PageSettlementUninit<'_, FUSED>,
        path: &[usize; N],
        seg_head: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> Option<u32> {
        let dict_len = widths.len().min(slots.len());
        let slots = &slots[..dict_len];
        let widths = &widths[..dict_len];
        let mut d = 0usize;

        enum EvacAction<'a> {
            None,
            AtPageStart {
                idx: usize,
                p: u16,
            },
            MidPageLong {
                idx: usize,
                p: u16,
                next_p: u16,
                qi: usize,
                q_cnt: usize,
                last_len: usize,
                used: usize,
                pos: usize,
                w_off: usize,
                mask: u32,
                prev: usize,
                pending_long: &'a [u8],
            },
        }

        let mut evac = EvacAction::None;

        'fast: for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let meta = self.page_meta[usize::from(p)];
                let q_cnt = (meta & 0xFF) as usize;
                let last_len = ((meta >> 8) & 0xFF) as usize;
                let used = (meta >> 16) as usize;
                let bound = usize::from(self.page_bound[usize::from(p)]);
                let next_p = self.page_next[usize::from(p)];

                if d + bound + OUT_SLACK > safe_top {
                    evac = EvacAction::AtPageStart { idx, p };
                    break 'fast;
                }

                // SAFETY: `raw_uninit_slice(out, n + OUT_SLACK).split_at_mut(safe_top)` yields
                // strictly disjoint `dst_out` (`[0..safe_top)`) and `src_pages` (`[safe_top..n + OUT_SLACK)`),
                // `d + bound + OUT_SLACK <= safe_top <= page_start(n, p) < n < out.capacity()`, and
                // Phase 1 + `seal_page_pad` initialized `[page_start(n, p) .. page_start(n, p) + used + PAGE_PAD]`.
                {
                    let buf = unsafe { raw_uninit_slice(out, n + OUT_SLACK) };
                    let (dst_out, src_pages) = buf.split_at_mut(safe_top);
                    let dst_ptr = dst_out.as_mut_ptr().cast::<u8>();
                    let poff = page_start(n, p) - safe_top;
                    let page_ptr = unsafe { src_pages.as_ptr().add(poff).cast::<u8>() };
                    let mut pos = 0usize;

                    for qi in 0..q_cnt {
                        let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                        let mut mask = unsafe {
                            u32::from_le((page_ptr.add(pos) as *const u32).read_unaligned())
                        };
                        let lit_base = pos + 4;
                        let mut w_off = pos + 36;
                        if mask == 0 {
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    page_ptr.add(lit_base),
                                    dst_ptr.add(d),
                                    32,
                                );
                            }
                            d += q_len;
                            pos = w_off;
                            continue;
                        }
                        let mut prev = 0usize;
                        while mask != 0 {
                            let bit = mask.trailing_zeros() as usize;
                            let run = bit - prev;
                            let lpos = lit_base + prev;
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    page_ptr.add(lpos),
                                    dst_ptr.add(d),
                                    16,
                                );
                                if run > 16 {
                                    std::ptr::copy_nonoverlapping(
                                        page_ptr.add(lpos + 16),
                                        dst_ptr.add(d + 16),
                                        16,
                                    );
                                }
                            }
                            d += run;
                            prev = bit + 1;
                            mask &= mask - 1;

                            let w = usize::from(unsafe {
                                u16::from_le((page_ptr.add(w_off) as *const u16).read_unaligned())
                            });
                            w_off += 2;
                            let slot = &slots[w];
                            let len = if SLOT16 { slot[15] } else { widths[w] };
                            if len == LONG {
                                let value = long_word(slot, long);
                                let end = d + value.len();
                                if end > st.ceiling(n) {
                                    return None;
                                }
                                if end + bound + OUT_SLACK > safe_top {
                                    evac = EvacAction::MidPageLong {
                                        idx,
                                        p,
                                        next_p,
                                        qi,
                                        q_cnt,
                                        last_len,
                                        used,
                                        pos,
                                        w_off,
                                        mask,
                                        prev,
                                        pending_long: value,
                                    };
                                    break 'fast;
                                }
                                // SAFETY: `end <= safe_top == dst_out.len()` and `value` is disjoint from `dst_out`.
                                unsafe {
                                    if INLINE_LONG {
                                        write_long_inline_ptr(dst_ptr, d, value);
                                    } else {
                                        write_bytes_ptr(dst_ptr, d, value);
                                    }
                                }
                                d = end;
                            } else {
                                unsafe {
                                    write_slot16_ptr(dst_ptr, d, slot);
                                }
                                d += usize::from(len);
                            }
                        }
                        let tail_run = q_len - prev;
                        if tail_run > 0 {
                            let lpos = lit_base + prev;
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    page_ptr.add(lpos),
                                    dst_ptr.add(d),
                                    16,
                                );
                                if tail_run > 16 {
                                    std::ptr::copy_nonoverlapping(
                                        page_ptr.add(lpos + 16),
                                        dst_ptr.add(d + 16),
                                        16,
                                    );
                                }
                            }
                            d += tail_run;
                        }
                        pos = w_off;
                    }
                }

                if !st.page(out, &mut d, Some(safe_top), n) {
                    return None;
                }
                p = next_p;
            }
        }

        match evac {
            EvacAction::None => st.complete(out, d, n),
            EvacAction::AtPageStart { idx, p } => {
                {
                    // SAFETY: `out.capacity() >= n + OUT_SLACK` and `out.len() == 0`.
                    let buf = unsafe { raw_uninit_slice(out, n + OUT_SLACK) };
                    self.evacuate_remaining_pages(path, idx, p, seg_head, n, buf, links);
                }
                spell_evac_packed_pages_settle::<SLOT16, INLINE_LONG, FUSED>(
                    st,
                    &self.evac_pages,
                    links,
                    d,
                    slots,
                    widths,
                    long,
                    n,
                    out,
                )
            }
            EvacAction::MidPageLong {
                idx,
                p,
                next_p,
                qi,
                q_cnt,
                last_len,
                used,
                pos: cur_pos,
                w_off: cur_w_off,
                mask: cur_mask,
                prev: cur_prev,
                pending_long,
            } => {
                let mut cur_page_buf = [0u8; PAGE_BYTES];
                let valid = used + PAGE_PAD;
                let base = page_start(n, p);
                // SAFETY: Phase 1 + `seal_page_pad` initialized `[base..base + valid]`, `valid <= PAGE_BYTES`.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        out.as_ptr().add(base),
                        cur_page_buf.as_mut_ptr(),
                        valid,
                    );
                }
                {
                    // SAFETY: `out.capacity() >= n + OUT_SLACK` and `out.len() == 0`.
                    let buf = unsafe { raw_uninit_slice(out, n + OUT_SLACK) };
                    self.evacuate_remaining_pages(path, idx, next_p, seg_head, n, buf, links);
                }

                let end = d + pending_long.len();
                if end > st.ceiling(n) {
                    return None;
                }
                // SAFETY: Post-evacuation, `out[0..d]` is 100% initialized, `out.len() == 0`.
                unsafe {
                    ensure_uninit_cap(out, d, st.ceiling(n).max(end) + OUT_SLACK);
                    let dst_slice = raw_uninit_slice(out, end);
                    if INLINE_LONG {
                        write_long_inline_uninit(dst_slice, d, pending_long);
                    } else {
                        write_bytes_uninit(dst_slice, d, pending_long);
                    }
                }
                d = end;

                let ceiling = st.ceiling(n);
                // SAFETY: `out.capacity() >= ceiling + OUT_SLACK` and `out.len() == 0`.
                unsafe {
                    ensure_uninit_cap(out, d, ceiling + OUT_SLACK);
                }
                let q_len0 = if qi + 1 == q_cnt { last_len } else { QUANTUM };
                let (d_mid, next_pos) = {
                    let buf = unsafe { raw_uninit_slice(out, ceiling + OUT_SLACK) };
                    spell_evac_quantum_tail_settle::<SLOT16, INLINE_LONG>(
                        &cur_page_buf[..valid],
                        cur_pos,
                        cur_w_off,
                        cur_mask,
                        cur_prev,
                        q_len0,
                        d,
                        slots,
                        widths,
                        long,
                        ceiling,
                        buf,
                    )?
                };
                d = d_mid;
                if qi + 1 < q_cnt {
                    let buf = unsafe { raw_uninit_slice(out, ceiling + OUT_SLACK) };
                    d = spell_evac_page_from_settle::<SLOT16, INLINE_LONG>(
                        &cur_page_buf[..valid],
                        next_pos,
                        qi + 1,
                        q_cnt,
                        last_len,
                        d,
                        slots,
                        widths,
                        long,
                        ceiling,
                        buf,
                    )?;
                }
                if !st.page(out, &mut d, None, n) {
                    return None;
                }
                spell_evac_packed_pages_settle::<SLOT16, INLINE_LONG, FUSED>(
                    st,
                    &self.evac_pages,
                    links,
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
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_quantum_tail_settle<const SLOT16: bool, const INLINE_LONG: bool>(
    page: &[u8],
    pos: usize,
    mut w_off: usize,
    mut mask: u32,
    mut prev: usize,
    q_len: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    ceiling: usize,
    buf: &mut [MaybeUninit<u8>],
) -> Option<(usize, usize)> {
    let lit_base = pos + 4;
    let buf_len = buf.len();
    let dst_ptr = buf.as_mut_ptr().cast::<u8>();
    let page_ptr = page.as_ptr();

    while mask != 0 {
        let bit = mask.trailing_zeros() as usize;
        let run = bit - prev;
        if d + run > ceiling {
            return None;
        }
        let lpos = lit_base + prev;
        // SAFETY: `d + run <= ceiling` and `buf_len >= ceiling + OUT_SLACK` (`OUT_SLACK == 32`).
        unsafe {
            std::ptr::copy_nonoverlapping(page_ptr.add(lpos), dst_ptr.add(d), 16);
            if run > 16 {
                std::ptr::copy_nonoverlapping(page_ptr.add(lpos + 16), dst_ptr.add(d + 16), 16);
            }
        }
        d += run;
        prev = bit + 1;
        mask &= mask - 1;

        let w = usize::from(u16::from_le_bytes([page[w_off], page[w_off + 1]]));
        w_off += 2;
        let slot = &slots[w];
        let len = if SLOT16 { slot[15] } else { widths[w] };
        if len == LONG {
            let value = long_word(slot, long);
            if d + value.len() > ceiling {
                return None;
            }
            debug_assert!(d + value.len() <= buf_len);
            // SAFETY: `d + value.len() <= ceiling < buf_len` and `value` is disjoint from `buf`.
            unsafe {
                if INLINE_LONG {
                    write_long_inline_ptr(dst_ptr, d, value);
                } else {
                    write_bytes_ptr(dst_ptr, d, value);
                }
            }
            d += value.len();
        } else {
            let l = usize::from(len);
            if d + l > ceiling {
                return None;
            }
            debug_assert!(d + INLINE <= buf_len);
            // SAFETY: `d + l <= ceiling` and `buf_len >= ceiling + OUT_SLACK >= d + INLINE`.
            unsafe {
                write_slot16_ptr(dst_ptr, d, slot);
            }
            d += l;
        }
    }
    let tail_run = q_len - prev;
    if tail_run > 0 {
        if d + tail_run > ceiling {
            return None;
        }
        let lpos = lit_base + prev;
        unsafe {
            std::ptr::copy_nonoverlapping(page_ptr.add(lpos), dst_ptr.add(d), 16);
            if tail_run > 16 {
                std::ptr::copy_nonoverlapping(page_ptr.add(lpos + 16), dst_ptr.add(d + 16), 16);
            }
        }
        d += tail_run;
    }
    Some((d, w_off))
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_page_from_settle<const SLOT16: bool, const INLINE_LONG: bool>(
    page: &[u8],
    mut pos: usize,
    start_qi: usize,
    q_cnt: usize,
    last_len: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    ceiling: usize,
    buf: &mut [MaybeUninit<u8>],
) -> Option<usize> {
    let page_ptr = page.as_ptr();
    for qi in start_qi..q_cnt {
        let q_len = if qi + 1 == q_cnt { last_len } else { QUANTUM };
        let mask = u32::from_le_bytes([page[pos], page[pos + 1], page[pos + 2], page[pos + 3]]);
        let lit_base = pos + 4;
        let w_off = pos + 36;
        if mask == 0 {
            if d + q_len > ceiling {
                return None;
            }
            // SAFETY: `d + q_len <= ceiling`, `buf.len() >= ceiling + 32`, `lit_base + 32 <= page.len()`.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    page_ptr.add(lit_base),
                    buf.as_mut_ptr().cast::<u8>().add(d),
                    32,
                );
            }
            d += q_len;
            pos = w_off;
            continue;
        }
        let (nd, next_pos) = spell_evac_quantum_tail_settle::<SLOT16, INLINE_LONG>(
            page, pos, w_off, mask, 0, q_len, d, slots, widths, long, ceiling, buf,
        )?;
        d = nd;
        pos = next_pos;
    }
    Some(d)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_packed_pages_settle<
    const SLOT16: bool,
    const INLINE_LONG: bool,
    const FUSED: bool,
>(
    st: &mut PageSettlementUninit<'_, FUSED>,
    evac_pages: &[(u32, u32)],
    links: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    raw_n: usize,
    out: &mut Vec<u8>,
) -> Option<u32> {
    if !st.page(out, &mut d, None, raw_n) {
        return None;
    }
    // SAFETY: `links` is an initialized `&[u32]` populated by `evacuate_remaining_pages`.
    let evac_bytes: &[u8] =
        unsafe { std::slice::from_raw_parts(links.as_ptr().cast::<u8>(), links.len() * 4) };
    for &(byte_off, meta) in evac_pages {
        let ceiling = st.ceiling(raw_n);
        // SAFETY: Post-evacuation, `out[0..d]` is initialized and `out.len() == 0`.
        unsafe {
            ensure_uninit_cap(out, d, ceiling + OUT_SLACK);
        }
        let q_cnt = (meta & 0xFF) as usize;
        let last_len = ((meta >> 8) & 0xFF) as usize;
        let used = (meta >> 16) as usize;
        let start = byte_off as usize;
        let page = &evac_bytes[start..start + used + PAGE_PAD];
        let buf = unsafe { raw_uninit_slice(out, ceiling + OUT_SLACK) };
        d = spell_evac_page_from_settle::<SLOT16, INLINE_LONG>(
            page, 0, 0, q_cnt, last_len, d, slots, widths, long, ceiling, buf,
        )?;
        if !st.page(out, &mut d, None, raw_n) {
            return None;
        }
    }
    st.complete(out, d, raw_n)
}

