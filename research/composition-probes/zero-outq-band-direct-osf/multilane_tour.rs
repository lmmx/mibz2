//! M3: Refined Zero-Spill & Zero-PLT OSF Spelling (`M3b` reference-based `Slot16`, `M3e` inline
//! overlapping `LONG` copy, `M3a` 4-lane, and `M3f` lean 2-lane register-resident exact-offset spelling).
//!
//! 100% `#![forbid(unsafe_code)]`.
#![forbid(unsafe_code)]

use super::{long_word, INLINE, LONG};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;

#[inline(always)]
fn page_start(n: usize, page_id: u16) -> usize {
    n - (usize::from(page_id) + 1) * U16_PAGE_BYTES
}

/// 100% safe zero-PLT inline copy for `LONG` words (`src.len() >= 16`): eliminates 1M+ indirect
/// PLT calls to `glibc __memcpy_avx_unaligned_erms` across Wikidata's 233 Open blocks!
#[inline(always)]
pub(super) fn copy_long_inline(dst: &mut [u8], src: &[u8]) {
    let len = src.len();
    debug_assert_eq!(dst.len(), len);
    if len <= 32 {
        if len >= 16 {
            let a: [u8; 16] = src[..16].try_into().unwrap();
            let b: [u8; 16] = src[len - 16..].try_into().unwrap();
            dst[..16].copy_from_slice(&a);
            dst[len - 16..].copy_from_slice(&b);
        } else {
            dst.copy_from_slice(src);
        }
        return;
    }
    if len <= 64 {
        let a: [u8; 32] = src[..32].try_into().unwrap();
        let b: [u8; 32] = src[len - 32..].try_into().unwrap();
        dst[..32].copy_from_slice(&a);
        dst[len - 32..].copy_from_slice(&b);
        return;
    }
    let mut k = 0usize;
    while k + 32 <= len {
        let v: [u8; 32] = src[k..k + 32].try_into().unwrap();
        dst[k..k + 32].copy_from_slice(&v);
        k += 32;
    }
    let tail: [u8; 32] = src[len - 32..].try_into().unwrap();
    dst[len - 32..].copy_from_slice(&tail);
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

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn evacuate_serial(
    next_page: &[u16],
    cur_rem: &[u16],
    path: &[usize; N],
    cur_idx: usize,
    next_in_cur: u16,
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    n: usize,
    out: &[u8],
    links: &mut [u32],
) -> usize {
    let mut pos = 0usize;
    for &c in cur_rem {
        links[pos] = u32::from(c);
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
        let base = page_start(n, p);
        if cnt == PAGE_CODES {
            read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut tmp);
        } else {
            read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
        }
        for &c in &tmp[..cnt] {
            links[pos] = u32::from(c);
            pos += 1;
        }
        p = next_page[usize::from(p)];
    }
    for &seg in &path[cur_idx + 1..] {
        let mut q = seg_head[seg];
        while q != NONE_PAGE {
            let cnt = if q == seg_tail[seg] {
                usize::from(seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let base = page_start(n, q);
            if cnt == PAGE_CODES {
                read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut tmp);
            } else {
                read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
            }
            for &c in &tmp[..cnt] {
                links[pos] = u32::from(c);
                pos += 1;
            }
            q = next_page[usize::from(q)];
        }
    }
    pos
}

#[inline(never)]
fn spell_evac_refined<const SLOT16: bool, const INLINE_LONG: bool>(
    evac: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    for &word in evac {
        if d >= n {
            break;
        }
        let w = word as usize;
        // CRITICAL: borrow `&slots[w]` by reference — avoids 16B stack spill seen in M3b v1!
        let slot = &slots[w];
        let len = if SLOT16 { slot[15] } else { widths[w] };
        if len == LONG {
            let value = long_word(slot, long);
            if d + value.len() > n {
                out[d..n].copy_from_slice(&value[..n - d]);
                out.truncate(n);
                super::repeat(n, out);
                return true;
            }
            if INLINE_LONG {
                copy_long_inline(&mut out[d..d + value.len()], value);
            } else {
                out[d..d + value.len()].copy_from_slice(value);
            }
            d += value.len();
        } else {
            out[d..d + INLINE].copy_from_slice(slot);
            d += usize::from(len);
        }
    }
    out.truncate(d.min(n));
    super::repeat(n, out);
    true
}

/// Zero-spill serial spelling with optional `SLOT16` (borrowed `&slots[w]`) and `INLINE_LONG`
/// (zero-PLT overlapping 16B/32B copies).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_serial_refined<const SLOT16: bool, const INLINE_LONG: bool>(
    next_page: &[u16],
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
            let next_p = next_page[usize::from(p)];
            let base = page_start(n, p);
            if cnt == PAGE_CODES {
                read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut cur_buf);
            } else {
                read_u16_slice_le(&out[base..base + cnt * 2], &mut cur_buf[..cnt]);
            }
            if d + cnt * INLINE > safe_top {
                let evac_len = evacuate_serial(
                    next_page, &cur_buf[..cnt], path, idx, next_p, seg_head, seg_tail, seg_tail_len,
                    n, out, links,
                );
                return spell_evac_refined::<SLOT16, INLINE_LONG>(
                    &links[..evac_len], d, slots, widths, long, n, out,
                );
            }
            for (wi, &word) in cur_buf[..cnt].iter().enumerate() {
                let w = usize::from(word);
                let slot = &slots[w];
                let len = if SLOT16 { slot[15] } else { widths[w] };
                if len == LONG {
                    let value = long_word(slot, long);
                    let end = d + value.len();
                    if end > n {
                        out[d..n].copy_from_slice(&value[..n - d]);
                        out.truncate(n);
                        super::repeat(n, out);
                        return true;
                    }
                    if end + (cnt - wi - 1) * INLINE > safe_top {
                        let evac_len = evacuate_serial(
                            next_page, &cur_buf[wi + 1..cnt], path, idx, next_p, seg_head, seg_tail,
                            seg_tail_len, n, out, links,
                        );
                        if INLINE_LONG {
                            copy_long_inline(&mut out[d..d + value.len()], value);
                        } else {
                            out[d..d + value.len()].copy_from_slice(value);
                        }
                        return spell_evac_refined::<SLOT16, INLINE_LONG>(
                            &links[..evac_len], end, slots, widths, long, n, out,
                        );
                    }
                    if INLINE_LONG {
                        copy_long_inline(&mut out[d..d + value.len()], value);
                    } else {
                        out[d..d + value.len()].copy_from_slice(value);
                    }
                    d = end;
                } else {
                    out[d..d + INLINE].copy_from_slice(slot);
                    d += usize::from(len);
                }
            }
            p = next_p;
        }
    }
    out.truncate(d.min(n));
    super::repeat(n, out);
    true
}

/// Phase 1 with fast unrolled `exact_lens` segment byte accumulation (used by `M3f`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_phase1_exact(
    next_page: &mut Vec<u16>,
    links: &[u32],
    initial: &[u32; N],
    root: u32,
    bits: u32,
    stop: u32,
    n: usize,
    max_pages: usize,
    exact_lens: &[u32],
    out: &mut [u8],
    seg_head: &mut [u16; N],
    seg_tail: &mut [u16; N],
    seg_tail_len: &mut [u16; N],
    seg_bytes: &mut [usize; N],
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
            let mut qbytes = 0u32;
            if len == QUANTUM {
                for ch in batch[lane].chunks_exact(4) {
                    qbytes += exact_lens[usize::from(ch[0])]
                        + exact_lens[usize::from(ch[1])]
                        + exact_lens[usize::from(ch[2])]
                        + exact_lens[usize::from(ch[3])];
                }
            } else {
                for &code in &batch[lane][..len] {
                    qbytes += exact_lens[usize::from(code)];
                }
            }
            seg_bytes[part] += qbytes as usize;

            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                if num_pages >= max_pages {
                    return None;
                }
                let p = num_pages as u16;
                num_pages += 1;
                next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    seg_head[part] = p;
                } else {
                    next_page[usize::from(tpage)] = p;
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

#[inline(always)]
fn spell_one_ref<const SLOT16: bool, const INLINE_LONG: bool>(
    word: u16,
    dst: &mut [u8],
    d: &mut usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
) {
    let w = usize::from(word);
    let slot = &slots[w];
    let len = if SLOT16 { slot[15] } else { widths[w] };
    if len != LONG {
        let l = usize::from(len);
        if *d + INLINE <= dst.len() {
            dst[*d..*d + INLINE].copy_from_slice(slot);
        } else {
            dst[*d..*d + l].copy_from_slice(&slot[..l]);
        }
        *d += l;
    } else {
        let value = long_word(slot, long);
        if INLINE_LONG {
            copy_long_inline(&mut dst[*d..*d + value.len()], value);
        } else {
            dst[*d..*d + value.len()].copy_from_slice(value);
        }
        *d += value.len();
    }
}

#[inline(always)]
fn spell_one_ref_fast<const SLOT16: bool, const INLINE_LONG: bool>(
    word: u16,
    dst: &mut [u8],
    d: &mut usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
) -> bool {
    let w = usize::from(word);
    let slot = &slots[w];
    let len = if SLOT16 { slot[15] } else { widths[w] };
    if len != LONG {
        dst[*d..*d + INLINE].copy_from_slice(slot);
        *d += usize::from(len);
        false
    } else {
        let value = long_word(slot, long);
        if INLINE_LONG {
            copy_long_inline(&mut dst[*d..*d + value.len()], value);
        } else {
            dst[*d..*d + value.len()].copy_from_slice(value);
        }
        *d += value.len();
        true
    }
}

/// Lean register-resident 2-lane exact-offset spelling (`M3f`): eliminates `[TapeLane; 4]` stack
/// spills by keeping `d0, d1, wi0, wi1` in scalar registers!
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_tape_2lane_lean<const SLOT16: bool, const INLINE_LONG: bool>(
    path: &[usize; N],
    seg_off: &[usize; N + 1],
    cut: usize,
    next_page: &[u16],
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    n: usize,
    safe_top: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    dst_all: &mut [u8],
    tape: &[u8],
) {
    if cut == 0 {
        return;
    }
    let half_target = seg_off[cut] / 2;
    let mut mid = 0usize;
    while mid < cut && seg_off[mid] < half_target {
        mid += 1;
    }
    let (s0, s1) = dst_all.split_at_mut(seg_off[mid]);

    let mut seg0 = 0usize;
    let mut p0 = if seg0 < mid { seg_head[path[seg0]] } else { NONE_PAGE };
    let mut seg1 = mid;
    let mut p1 = if seg1 < cut { seg_head[path[seg1]] } else { NONE_PAGE };
    let mut buf0 = [0u16; PAGE_CODES];
    let mut buf1 = [0u16; PAGE_CODES];
    let (mut wi0, mut cnt0, mut d0) = (0usize, 0usize, 0usize);
    let (mut wi1, mut cnt1, mut d1) = (0usize, 0usize, 0usize);

    let refill = |seg_idx: &mut usize,
                  seg_end: usize,
                  page: &mut u16,
                  buf: &mut [u16; PAGE_CODES],
                  wi: &mut usize,
                  cnt: &mut usize| -> bool {
        while *seg_idx < seg_end {
            if *page != NONE_PAGE {
                let seg = path[*seg_idx];
                let p = *page;
                let c = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                *page = next_page[usize::from(p)];
                let base = page_start(n, p) - safe_top;
                if c == PAGE_CODES {
                    read_u16_page256(&tape[base..base + U16_PAGE_BYTES], buf);
                } else {
                    read_u16_slice_le(&tape[base..base + c * 2], &mut buf[..c]);
                }
                *wi = 0;
                *cnt = c;
                if c > 0 {
                    return true;
                }
            }
            *seg_idx += 1;
            if *seg_idx < seg_end {
                *page = seg_head[path[*seg_idx]];
            }
        }
        false
    };

    let mut alive0 = refill(&mut seg0, mid, &mut p0, &mut buf0, &mut wi0, &mut cnt0);
    let mut alive1 = refill(&mut seg1, cut, &mut p1, &mut buf1, &mut wi1, &mut cnt1);

    while alive0 && alive1 {
        if wi0 >= cnt0 {
            alive0 = refill(&mut seg0, mid, &mut p0, &mut buf0, &mut wi0, &mut cnt0);
            if !alive0 {
                break;
            }
        }
        if wi1 >= cnt1 {
            alive1 = refill(&mut seg1, cut, &mut p1, &mut buf1, &mut wi1, &mut cnt1);
            if !alive1 {
                break;
            }
        }
        let steps = (cnt0 - wi0).min(cnt1 - wi1);
        if d0 + steps * INLINE <= s0.len() && d1 + steps * INLINE <= s1.len() {
            for _ in 0..steps {
                let w0 = buf0[wi0];
                let w1 = buf1[wi1];
                wi0 += 1;
                wi1 += 1;
                let l0 = spell_one_ref_fast::<SLOT16, INLINE_LONG>(w0, s0, &mut d0, slots, widths, long);
                let l1 = spell_one_ref_fast::<SLOT16, INLINE_LONG>(w1, s1, &mut d1, slots, widths, long);
                if l0 | l1 {
                    break;
                }
            }
        } else {
            for _ in 0..steps {
                let w0 = buf0[wi0];
                let w1 = buf1[wi1];
                wi0 += 1;
                wi1 += 1;
                spell_one_ref::<SLOT16, INLINE_LONG>(w0, s0, &mut d0, slots, widths, long);
                spell_one_ref::<SLOT16, INLINE_LONG>(w1, s1, &mut d1, slots, widths, long);
            }
        }
    }

    // Drain lane 0
    while alive0 {
        if wi0 >= cnt0 {
            alive0 = refill(&mut seg0, mid, &mut p0, &mut buf0, &mut wi0, &mut cnt0);
            if !alive0 {
                break;
            }
        }
        while wi0 < cnt0 {
            if d0 + (cnt0 - wi0) * INLINE <= s0.len() {
                while wi0 < cnt0 {
                    let w = buf0[wi0];
                    wi0 += 1;
                    if spell_one_ref_fast::<SLOT16, INLINE_LONG>(w, s0, &mut d0, slots, widths, long) {
                        break;
                    }
                }
            } else {
                while wi0 < cnt0 {
                    let w = buf0[wi0];
                    wi0 += 1;
                    spell_one_ref::<SLOT16, INLINE_LONG>(w, s0, &mut d0, slots, widths, long);
                }
            }
        }
    }
    // Drain lane 1
    while alive1 {
        if wi1 >= cnt1 {
            alive1 = refill(&mut seg1, cut, &mut p1, &mut buf1, &mut wi1, &mut cnt1);
            if !alive1 {
                break;
            }
        }
        while wi1 < cnt1 {
            if d1 + (cnt1 - wi1) * INLINE <= s1.len() {
                while wi1 < cnt1 {
                    let w = buf1[wi1];
                    wi1 += 1;
                    if spell_one_ref_fast::<SLOT16, INLINE_LONG>(w, s1, &mut d1, slots, widths, long) {
                        break;
                    }
                }
            } else {
                while wi1 < cnt1 {
                    let w = buf1[wi1];
                    wi1 += 1;
                    spell_one_ref::<SLOT16, INLINE_LONG>(w, s1, &mut d1, slots, widths, long);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn try_walk_2lane_lean<const SLOT16: bool, const INLINE_LONG: bool>(
    next_page: &mut Vec<u16>,
    links: &mut [u32],
    root: u32,
    bits: u32,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    exact_lens: &[u32],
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
    next_page.clear();
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });
    let mut seg_head = [NONE_PAGE; N];
    let mut seg_tail = [NONE_PAGE; N];
    let mut seg_tail_len = [0u16; N];
    let mut seg_bytes = [0usize; N];
    let phase1 = run_phase1_exact(
        next_page, links, &initial, root, bits, stop, n, max_pages, exact_lens, out,
        &mut seg_head, &mut seg_tail, &mut seg_tail_len, &mut seg_bytes,
    );
    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }
    let Some((path, num_pages)) = phase1 else {
        return false;
    };

    let mut seg_off = [0usize; N + 1];
    let mut off = 0usize;
    for idx in 0..N {
        seg_off[idx] = off;
        off += seg_bytes[path[idx]];
    }
    seg_off[N] = off;
    let total = off;
    if total == 0 || total > n {
        return false;
    }
    let tape_bytes = num_pages * U16_PAGE_BYTES;
    let safe_top = n - tape_bytes;
    let mut cut = 0usize;
    while cut < N && seg_off[cut + 1] <= safe_top {
        cut += 1;
    }
    {
        let (dst_prefix, tape_slice) = out.split_at_mut(safe_top);
        spell_tape_2lane_lean::<SLOT16, INLINE_LONG>(
            &path, &seg_off, cut, next_page, &seg_head, &seg_tail, &seg_tail_len, n, safe_top,
            slots, widths, long, &mut dst_prefix[..seg_off[cut]], &tape_slice[..tape_bytes],
        );
    }
    if cut < N {
        // Evacuate cut..N into dead links (plain u32, fast linear copy, then serial refined spell)
        let mut pos = 0usize;
        let mut tmp = [0u16; PAGE_CODES];
        for &seg in &path[cut..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let cnt = if q == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let base = page_start(n, q);
                if cnt == PAGE_CODES {
                    read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut tmp);
                } else {
                    read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
                }
                for &c in &tmp[..cnt] {
                    links[pos] = u32::from(c);
                    pos += 1;
                }
                q = next_page[usize::from(q)];
            }
        }
        return spell_evac_refined::<SLOT16, INLINE_LONG>(
            &links[..pos], seg_off[cut], slots, widths, long, n, out,
        );
    }
    out.truncate(total);
    super::repeat(n, out);
    true
}
