//! M2a: Audited minimal `MaybeUninit<u8>` output-buffer lifetime for OSF (`Zero-Zero-Fill`).
//!
//! Eliminates `out.resize(n + INLINE, 0)` (900 KiB zero-fill per block) on fresh/short `Vec<u8>`
//! buffers when `M1` (`NoOutQ`) skips Pass-1 writes to `out`.
//!
//! # Safety Invariants (B5 Audit Surface)
//! Every `unsafe` block in this module upholds the following invariants:
//! 1. `out.capacity() >= n + INLINE` is established via safe `Vec::reserve` before creating raw
//!    `MaybeUninit<u8>` views covering `0..n + INLINE`.
//! 2. `FlatUninit` maintains the inductive invariant that `buf[0..stop + INLINE]` is initialized
//!    at every step (`create` initializes `0..256` to `0..=255` and `256..272` to `0`; every `put`
//!    initializes `old_stop..new_stop + INLINE` before advancing `stop = new_stop`). Therefore all
//!    reads (`get`, `bytes`, `short_array`, `put`) strictly access initialized bytes.
//! 3. `TourUninit` Phase 1 writes every allocated `512`-byte page (`seg_tail_len * 2` bytes on each
//!    segment's tail page) inside `[safe_top..n]` before Phase 2 ever reads those exact byte ranges.
//! 4. `TourUninit` Phase 2 writes every byte in `0..written` sequentially (with at most `INLINE`
//!    bytes of overshoot strictly inside `0..n + INLINE <= out.capacity()`), and calls
//!    `out.set_len(written)` (`written <= n`) ONLY after all bytes `0..written` are initialized.
//! 5. On any precondition failure or fallback (`false`), `out.set_len` is NOT called to expose
//!    uninitialized bytes; the caller restores safe initialized state via `out.resize(n + INLINE, 0)`.

use super::{long_word, INLINE, LONG};
use std::mem::MaybeUninit;

/// Returns a `&mut [MaybeUninit<u8>]` covering the first `len` bytes of `out`'s allocation.
///
/// # Safety
/// - Caller guarantees `len <= out.capacity()`.
/// - Caller must not assume bytes in `out.len()..len` are initialized before writing them, and
///   must not drop or read uninitialized bytes through `out`.
#[inline(always)]
pub(crate) unsafe fn raw_uninit_slice(out: &mut Vec<u8>, len: usize) -> &mut [MaybeUninit<u8>] {
    debug_assert!(len <= out.capacity());
    // SAFETY: `out.as_mut_ptr()` is valid for `out.capacity() >= len` contiguous `MaybeUninit<u8>`.
    unsafe { std::slice::from_raw_parts_mut(out.as_mut_ptr().cast::<MaybeUninit<u8>>(), len) }
}

/// Fixed 16-byte store into `dst[at..at + 16]` (always compiles to a single `movups`, never PLT memcpy).
#[inline(always)]
pub(crate) fn write_slot16_uninit(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u8; INLINE]) {
    assert!(at + INLINE <= dst.len());
    // SAFETY: `at + INLINE <= dst.len()`, unaligned 16-byte write initializes all 16 bytes.
    unsafe {
        std::ptr::write_unaligned(dst.as_mut_ptr().add(at).cast::<[u8; INLINE]>(), *src);
    }
}

/// Write `src` bytes into `dst[at..at + src.len()]`.
#[inline(always)]
pub(crate) fn write_bytes(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u8]) {
    let n = src.len();
    assert!(at + n <= dst.len());
    // SAFETY: `at + n <= dst.len()`, `src` and `dst` are disjoint slices of valid memory.
    unsafe {
        std::ptr::copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr().add(at).cast::<u8>(), n);
    }
}

/// Inline zero-PLT copy for `LONG` words (`src.len() >= 16`) into `MaybeUninit<u8>`.
#[inline(always)]
pub(crate) fn write_long_inline_uninit(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u8]) {
    let len = src.len();
    assert!(at + len <= dst.len());
    // SAFETY: `at + len <= dst.len()`, `src` is a valid initialized slice disjoint from `dst`.
    unsafe {
        let d = dst.as_mut_ptr().add(at).cast::<u8>();
        let s = src.as_ptr();
        if len <= 32 {
            if len >= 16 {
                let a = std::ptr::read_unaligned(s.cast::<[u8; 16]>());
                let b = std::ptr::read_unaligned(s.add(len - 16).cast::<[u8; 16]>());
                std::ptr::write_unaligned(d.cast::<[u8; 16]>(), a);
                std::ptr::write_unaligned(d.add(len - 16).cast::<[u8; 16]>(), b);
            } else {
                std::ptr::copy_nonoverlapping(s, d, len);
            }
        } else if len <= 64 {
            let a = std::ptr::read_unaligned(s.cast::<[u8; 32]>());
            let b = std::ptr::read_unaligned(s.add(len - 32).cast::<[u8; 32]>());
            std::ptr::write_unaligned(d.cast::<[u8; 32]>(), a);
            std::ptr::write_unaligned(d.add(len - 32).cast::<[u8; 32]>(), b);
        } else {
            let mut k = 0usize;
            while k + 32 <= len {
                let v = std::ptr::read_unaligned(s.add(k).cast::<[u8; 32]>());
                std::ptr::write_unaligned(d.add(k).cast::<[u8; 32]>(), v);
                k += 32;
            }
            let tail = std::ptr::read_unaligned(s.add(len - 32).cast::<[u8; 32]>());
            std::ptr::write_unaligned(d.add(len - 32).cast::<[u8; 32]>(), tail);
        }
    }
}

/// `FlatSlice` operating directly on uninitialized `&mut [MaybeUninit<u8>]` (zero 900 KiB memset!).
/// Maintains invariant: `v[0..self.stop + INLINE]` is ALWAYS initialized.
pub(crate) struct FlatUninit<'a> {
    v: &'a mut [MaybeUninit<u8>],
    limit: usize,
    pub(crate) stop: usize,
    pub(crate) failed: bool,
}

const FLAT_SPACE: usize = 1 << 19; // 512 KiB
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

impl<'a> FlatUninit<'a> {
    pub(crate) fn create(v: &'a mut [MaybeUninit<u8>]) -> Option<Self> {
        let limit = v.len().saturating_sub(32).min(FLAT_SPACE);
        if limit < 4096 {
            return None;
        }
        for (x, slot) in v[..256].iter_mut().enumerate() {
            slot.write(x as u8);
        }
        write_slot16_uninit(v, 256, &[0u8; INLINE]);
        Some(Self {
            v,
            limit,
            stop: 256,
            failed: false,
        })
    }

    #[inline(always)]
    pub(crate) fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            debug_assert!(p >= 4 && p <= self.stop);
            // SAFETY: `p - 4..p` was written before `self.stop` advanced past `p`.
            let bytes = unsafe { std::ptr::read_unaligned(self.v.as_ptr().add(p - 4).cast::<[u8; 4]>()) };
            (p, u32::from_le_bytes(bytes) as usize)
        } else {
            (p, n)
        }
    }

    #[inline(always)]
    fn fail(&mut self) -> u32 {
        self.failed = true;
        0
    }

    #[inline(always)]
    pub(crate) fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > self.limit {
            return self.fail();
        }
        let p = self.stop + prefix;
        if prefix != 0 {
            write_bytes(self.v, p - 4, &(len as u32).to_le_bytes());
        }
        if m <= INLINE && n <= INLINE {
            debug_assert!(a + INLINE <= self.stop + INLINE && b + INLINE <= self.stop + INLINE);
            // SAFETY: By invariant `v[0..self.stop + INLINE]` is initialized; `p + m + INLINE <= stop + INLINE < v.len()`.
            unsafe {
                let base = self.v.as_mut_ptr().cast::<u8>();
                let u = std::ptr::read_unaligned(base.add(a).cast::<[u8; INLINE]>());
                let w = std::ptr::read_unaligned(base.add(b).cast::<[u8; INLINE]>());
                std::ptr::write_unaligned(base.add(p).cast::<[u8; INLINE]>(), u);
                std::ptr::write_unaligned(base.add(p + m).cast::<[u8; INLINE]>(), w);
                std::ptr::write_unaligned(base.add(stop).cast::<[u8; INLINE]>(), [0u8; INLINE]);
            }
        } else {
            debug_assert!(a + m <= self.stop && b + n <= self.stop && stop + INLINE <= self.v.len());
            // SAFETY: `[a..a+m]` and `[b..b+n]` are initialized and disjoint from `[p..stop]`.
            unsafe {
                let base = self.v.as_mut_ptr().cast::<u8>();
                std::ptr::copy_nonoverlapping(base.add(a), base.add(p), m);
                std::ptr::copy_nonoverlapping(base.add(b), base.add(p + m), n);
                std::ptr::write_unaligned(base.add(stop).cast::<[u8; INLINE]>(), [0u8; INLINE]);
            }
        }
        self.stop = stop;
        ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
    }

    #[inline(always)]
    pub(crate) fn bytes(&self, p: usize, n: usize) -> &[u8] {
        debug_assert!(p + n <= self.stop);
        // SAFETY: `p + n <= self.stop`, all bytes in `0..self.stop` are initialized.
        unsafe { std::slice::from_raw_parts(self.v.as_ptr().add(p).cast::<u8>(), n) }
    }

    #[inline(always)]
    pub(crate) fn short_array(&self, p: usize) -> [u8; INLINE] {
        debug_assert!(p + INLINE <= self.stop + INLINE);
        // SAFETY: `v[0..self.stop + INLINE]` is initialized by invariant.
        unsafe { std::ptr::read_unaligned(self.v.as_ptr().add(p).cast::<[u8; INLINE]>()) }
    }
}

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

#[inline(always)]
fn write_u16_slice_uninit(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u16]) {
    let bytes = src.len() * 2;
    assert!(at + bytes <= dst.len());
    // SAFETY: `src` is valid `u16` slice (little-endian on x86-64); we copy bytewise via LE conversion.
    for (i, &val) in src.iter().enumerate() {
        let b = val.to_le_bytes();
        dst[at + i * 2].write(b[0]);
        dst[at + i * 2 + 1].write(b[1]);
    }
}

#[inline(always)]
fn write_u16_quantum32_uninit(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u16; QUANTUM]) {
    assert!(at + 64 <= dst.len());
    // SAFETY: `at + 64 <= dst.len()`; on x86-64 little-endian this initializes all 64 bytes.
    #[cfg(target_endian = "little")]
    unsafe {
        std::ptr::copy_nonoverlapping(src.as_ptr().cast::<u8>(), dst.as_mut_ptr().add(at).cast::<u8>(), 64);
    }
    #[cfg(not(target_endian = "little"))]
    write_u16_slice_uninit(dst, at, src);
}

#[inline(always)]
unsafe fn read_u16_page256_init(src: &[MaybeUninit<u8>], at: usize, dst: &mut [u16; PAGE_CODES]) {
    debug_assert!(at + U16_PAGE_BYTES <= src.len());
    // SAFETY: Caller guarantees `src[at..at + U16_PAGE_BYTES]` was initialized by Phase 1.
    #[cfg(target_endian = "little")]
    unsafe {
        std::ptr::copy_nonoverlapping(
            src.as_ptr().add(at).cast::<u8>(),
            dst.as_mut_ptr().cast::<u8>(),
            U16_PAGE_BYTES,
        );
    }
    #[cfg(not(target_endian = "little"))]
    unsafe {
        let p = src.as_ptr().add(at).cast::<u8>();
        for i in 0..PAGE_CODES {
            dst[i] = u16::from_le_bytes([*p.add(i * 2), *p.add(i * 2 + 1)]);
        }
    }
}

#[inline(always)]
unsafe fn read_u16_slice_init(src: &[MaybeUninit<u8>], at: usize, dst: &mut [u16]) {
    let bytes = dst.len() * 2;
    debug_assert!(at + bytes <= src.len());
    // SAFETY: Caller guarantees `src[at..at + bytes]` was initialized by Phase 1.
    #[cfg(target_endian = "little")]
    unsafe {
        std::ptr::copy_nonoverlapping(
            src.as_ptr().add(at).cast::<u8>(),
            dst.as_mut_ptr().cast::<u8>(),
            bytes,
        );
    }
    #[cfg(not(target_endian = "little"))]
    unsafe {
        let p = src.as_ptr().add(at).cast::<u8>();
        for i in 0..dst.len() {
            dst[i] = u16::from_le_bytes([*p.add(i * 2), *p.add(i * 2 + 1)]);
        }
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

/// Complete Zero-Zero-Fill OSF tour (`M2a`): executes Phase 1 & Phase 2 directly on
/// `out`'s uninitialized spare capacity (NEVER calling `out.resize(n + INLINE, 0)`!),
/// with optional `SLOT16` and inline zero-PLT `LONG` copies (`INLINE_LONG`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_walk_uninit<const SLOT16: bool, const INLINE_LONG: bool>(
    next_page: &mut Vec<u16>,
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
    if out.capacity() < n + INLINE {
        out.reserve(n + INLINE - out.len());
    }
    // Truncate to 0 logically without touching memory; set_len is called only after initialization.
    out.clear();

    next_page.clear();
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });
    let mut seg_head = [NONE_PAGE; N];
    let mut seg_tail = [NONE_PAGE; N];
    let mut seg_tail_len = [0u16; N];

    // SAFETY: `out.capacity() >= n + INLINE` verified above.
    let buf = unsafe { raw_uninit_slice(out, n + INLINE) };

    // Phase 1: 8-lane chase writing pages into `buf[safe_top..n]`
    let mask = (1 << bits) - 1;
    let mut follower = [N; N];
    let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
    let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; LANES];
    let mut next = LANES;
    let mut complete = 0;
    let mut taken = 0;
    let mut num_pages = 0usize;
    let mut ok = true;

    'phase1: while complete < N {
        #[allow(clippy::needless_range_loop)]
        for step in 0..QUANTUM {
            for lane in 0..LANES {
                let x = state[lane];
                batch[lane][step] = (x >> bits) as u16;
                let Some(&nxt) = links.get((x & mask) as usize) else {
                    ok = false;
                    break 'phase1;
                };
                state[lane] = nxt;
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
                ok = false;
                break 'phase1;
            }
            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                if num_pages >= max_pages {
                    ok = false;
                    break 'phase1;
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
                write_u16_quantum32_uninit(buf, base, &batch[lane]);
            } else {
                write_u16_slice_uninit(buf, base, &batch[lane][..len]);
            }
            seg_tail_len[part] = (tlen + len) as u16;

            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                if id >= N || id * m / N != offset {
                    ok = false;
                    break 'phase1;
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

    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }
    if !ok || taken != m {
        return false;
    }
    let Some(path) = trace_cycle(&follower) else {
        return false;
    };

    // Phase 2: spell directly into `buf[0..d]` with evacuation into dead `links`
    let safe_top = n - num_pages * U16_PAGE_BYTES;
    let mut d = 0usize;
    let mut cur_buf = [0u16; PAGE_CODES];

    let evacuate = |buf: &[MaybeUninit<u8>], cur_rem: &[u16], cur_idx: usize, next_in_cur: u16, links: &mut [u32]| -> usize {
        let mut pos = 0usize;
        for &c in cur_rem {
            links[pos] = u32::from(c);
            pos += 1;
        }
        let mut tmp = [0u16; PAGE_CODES];
        let mut q = next_in_cur;
        let cur_seg = path[cur_idx];
        while q != NONE_PAGE {
            let cnt = if q == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                PAGE_CODES
            };
            let base = page_start(n, q);
            // SAFETY: Phase 1 initialized `cnt * 2` bytes at `base` for every allocated page.
            unsafe {
                if cnt == PAGE_CODES {
                    read_u16_page256_init(buf, base, &mut tmp);
                } else {
                    read_u16_slice_init(buf, base, &mut tmp[..cnt]);
                }
            }
            for &c in &tmp[..cnt] {
                links[pos] = u32::from(c);
                pos += 1;
            }
            q = next_page[usize::from(q)];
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
                // SAFETY: Phase 1 initialized `cnt * 2` bytes at `base`.
                unsafe {
                    if cnt == PAGE_CODES {
                        read_u16_page256_init(buf, base, &mut tmp);
                    } else {
                        read_u16_slice_init(buf, base, &mut tmp[..cnt]);
                    }
                }
                for &c in &tmp[..cnt] {
                    links[pos] = u32::from(c);
                    pos += 1;
                }
                q = next_page[usize::from(q)];
            }
        }
        pos
    };

    let finish_evac = |evac: &[u32], mut d: usize, buf: &mut [MaybeUninit<u8>]| -> usize {
        for &word in evac {
            if d >= n {
                break;
            }
            let w = word as usize;
            let slot = &slots[w];
            let len = if SLOT16 { slot[15] } else { widths[w] };
            if len == LONG {
                let value = long_word(slot, long);
                if d + value.len() > n {
                    write_bytes(buf, d, &value[..n - d]);
                    return n;
                }
                if INLINE_LONG {
                    write_long_inline_uninit(buf, d, value);
                } else {
                    write_bytes(buf, d, value);
                }
                d += value.len();
            } else {
                write_slot16_uninit(buf, d, slot);
                d += usize::from(len);
            }
        }
        d.min(n)
    };

    let mut written = None;
    'outer: for (idx, &seg) in path.iter().enumerate() {
        let mut p = seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[seg] {
                usize::from(seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let next_p = next_page[usize::from(p)];
            let base = page_start(n, p);
            // SAFETY: Phase 1 initialized `cnt * 2` bytes at `base`.
            unsafe {
                if cnt == PAGE_CODES {
                    read_u16_page256_init(buf, base, &mut cur_buf);
                } else {
                    read_u16_slice_init(buf, base, &mut cur_buf[..cnt]);
                }
            }
            if d + cnt * INLINE > safe_top {
                let evac_len = evacuate(buf, &cur_buf[..cnt], idx, next_p, links);
                written = Some(finish_evac(&links[..evac_len], d, buf));
                break 'outer;
            }
            for (wi, &word) in cur_buf[..cnt].iter().enumerate() {
                let w = usize::from(word);
                let slot = &slots[w];
                let len = if SLOT16 { slot[15] } else { widths[w] };
                if len == LONG {
                    let value = long_word(slot, long);
                    let end = d + value.len();
                    if end > n {
                        write_bytes(buf, d, &value[..n - d]);
                        written = Some(n);
                        break 'outer;
                    }
                    if end + (cnt - wi - 1) * INLINE > safe_top {
                        let evac_len = evacuate(buf, &cur_buf[wi + 1..cnt], idx, next_p, links);
                        if INLINE_LONG {
                            write_long_inline_uninit(buf, d, value);
                        } else {
                            write_bytes(buf, d, value);
                        }
                        written = Some(finish_evac(&links[..evac_len], end, buf));
                        break 'outer;
                    }
                    if INLINE_LONG {
                        write_long_inline_uninit(buf, d, value);
                    } else {
                        write_bytes(buf, d, value);
                    }
                    d = end;
                } else {
                    write_slot16_uninit(buf, d, slot);
                    d += usize::from(len);
                }
            }
            p = next_p;
        }
    }

    let final_len = written.unwrap_or_else(|| d.min(n));
    // SAFETY: Phase 2 sequentially wrote every byte in `0..final_len`, and `final_len <= n < out.capacity()`.
    unsafe {
        out.set_len(final_len);
    }
    super::repeat(n, out);
    true
}

// ============================================================================
// M2b: Zero-Zero-Fill Shipped OutQ16 (`process_chunk_slot8` + `wire_fwd_edges`)
// operating directly on `&mut [MaybeUninit<u8>]` without touching unallocated
// bytes of `out` and without ever creating `&[u8]` over uninitialized chunk tails.
// ============================================================================

const OQ_C: usize = 1008;
const OQ_STRIDE: usize = 1024;
const OQ_BYTES: usize = 2 * OQ_STRIDE;
const OQ_NONE: u32 = u32::MAX;
const OQ_EPOCH: u32 = 1 << 16;

#[derive(Clone, Copy, Default)]
#[repr(C, align(8))]
struct UqSlot8 {
    cur: u32,
    end: u32,
}

#[derive(Default)]
pub(crate) struct UqSpill {
    next: Vec<u32>,
    ovf: Vec<u8>,
    cuts: Vec<[u32; 256]>,
}

pub(crate) struct UqHeads {
    heads: [u32; 256],
    in_out: u32,
    used_chunks: u32,
}

impl UqHeads {
    #[inline(always)]
    pub(crate) fn free_offset(&self) -> usize {
        (self.used_chunks.min(self.in_out) as usize) * OQ_BYTES
    }
}

struct UqMeta<'a> {
    spill: &'a mut UqSpill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    ovf_fill: [u32; 256],
    cap_thin: [u32; 256],
    limit: u32,
    over: bool,
}

#[inline(always)]
fn write_iota16_uninit(dst: &mut [MaybeUninit<u8>], at: usize, lo: u16) {
    assert!(at + 32 <= dst.len());
    let iota: [u16; 16] = std::array::from_fn(|i| lo.wrapping_add(i as u16));
    // SAFETY: `at + 32 <= dst.len()`; initializes all 32 bytes.
    #[cfg(target_endian = "little")]
    unsafe {
        std::ptr::copy_nonoverlapping(
            iota.as_ptr().cast::<u8>(),
            dst.as_mut_ptr().add(at).cast::<u8>(),
            32,
        );
    }
    #[cfg(not(target_endian = "little"))]
    for (i, v) in iota.into_iter().enumerate() {
        let b = v.to_le_bytes();
        dst[at + 2 * i].write(b[0]);
        dst[at + 2 * i + 1].write(b[1]);
    }
}

impl<'a> UqMeta<'a> {
    fn new(out_len: usize, spill: &'a mut UqSpill, limit: u32) -> Self {
        spill.ovf.clear();
        spill.cuts.clear();
        Self {
            in_out: (out_len / OQ_BYTES) as u32,
            spill,
            chunks: 0,
            heads: [OQ_NONE; 256],
            tails: [OQ_NONE; 256],
            ovf_fill: [0; 256],
            cap_thin: [0; 256],
            limit,
            over: false,
        }
    }

    #[inline(always)]
    fn thin_of(&self, slots: &[UqSlot8; 256], a: usize) -> u32 {
        let s = slots[a];
        self.cap_thin[a] - ((s.end - s.cur) >> 1)
    }

    fn all_thin(&self, slots: &[UqSlot8; 256]) -> [u32; 256] {
        std::array::from_fn(|a| self.thin_of(slots, a))
    }

    fn take_chunk(&mut self, slots: &mut [UqSlot8; 256], a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out {
            let need = ((id - self.in_out) as usize + 1) * OQ_BYTES;
            if self.spill.ovf.len() < need {
                self.spill.ovf.resize(need, 0);
            }
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, OQ_NONE);
        }
        self.spill.next[id as usize] = OQ_NONE;
        if self.heads[a] == OQ_NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        if id < self.in_out {
            let base = (id as usize * OQ_BYTES) as u32;
            slots[a] = UqSlot8 {
                cur: base,
                end: base + (2 * OQ_C) as u32,
            };
            self.cap_thin[a] += OQ_C as u32;
        } else {
            slots[a] = UqSlot8 { cur: 0, end: 0 };
            self.ovf_fill[a] = 0;
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(
        &mut self,
        out: &mut [MaybeUninit<u8>],
        slots: &mut [UqSlot8; 256],
        a: usize,
        mut m: u32,
        w: u32,
    ) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut left = w;
        while left > 0 {
            let s = slots[a];
            let f_cur = if s.end == 0 {
                if self.heads[a] == OQ_NONE { OQ_C } else { self.ovf_fill[a] as usize }
            } else {
                OQ_C - ((s.end - s.cur) >> 1) as usize
            };
            if f_cur == OQ_C {
                self.take_chunk(slots, a);
            }
            let s = slots[a];
            let lo = m & (OQ_EPOCH - 1);
            if s.end != 0 {
                let rem = (s.end - s.cur) >> 1;
                let take = left.min(rem).min(OQ_EPOCH - lo).min(4);
                let cur = s.cur as usize;
                for j in 0..take as usize {
                    let b = (lo as u16).wrapping_add(j as u16).to_le_bytes();
                    out[cur + 2 * j].write(b[0]);
                    out[cur + 2 * j + 1].write(b[1]);
                }
                slots[a].cur = s.cur + 2 * take;
                m += take;
                left -= take;
            } else {
                let f = self.ovf_fill[a] as usize;
                let take = left.min((OQ_C - f) as u32).min(OQ_EPOCH - lo).min(4);
                let id = self.tails[a];
                let base = (id - self.in_out) as usize * OQ_BYTES + 2 * f;
                for j in 0..take as usize {
                    let b = (lo as u16).wrapping_add(j as u16).to_le_bytes();
                    self.spill.ovf[base + 2 * j] = b[0];
                    self.spill.ovf[base + 2 * j + 1] = b[1];
                }
                self.ovf_fill[a] += take;
                self.cap_thin[a] += take;
                m += take;
                left -= take;
            }
            if m % OQ_EPOCH == 0 {
                let cut = self.all_thin(slots);
                self.spill.cuts.push(cut);
            }
        }
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn take_thick_uninit(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [MaybeUninit<u8>],
    slots: &mut [UqSlot8; 256],
    meta: &mut UqMeta<'_>,
    st: &mut super::StripState<'_>,
    mut m: u32,
    pos: u32,
) -> (usize, u32, u32) {
    if width == 127 {
        let c_hi = rec & 0xFF00;
        while i < records.len() && (records[i] & 0xFF00) == c_hi {
            width += u32::from(records[i] & 0xFF);
            i += 1;
            st.merged += 1;
        }
    }
    let thin_a = meta.thin_of(slots, a);
    if p.wrapping_sub(pos) >= width {
        st.push_strip(a as u8, pos, width, thin_a);
    } else {
        let end = pos + width;
        if pos < p {
            st.push_strip(a as u8, pos, p - pos, thin_a);
        }
        st.mark = m;
        st.mark_byte = a as u8;
        meta.push_slow(out, slots, a, m, 1);
        m += 1;
        if p + 1 < end {
            let thin_a2 = meta.thin_of(slots, a);
            st.push_strip(a as u8, p + 1, end - p - 1, thin_a2);
        }
    }
    (i, m, pos + width)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn process_chunk_uninit<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [MaybeUninit<u8>],
    slots: &mut [UqSlot8; 256],
    meta: &mut UqMeta<'_>,
    st: &mut super::StripState<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    let slice = &records[..end_i.min(records.len())];
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= super::LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
            }
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (OQ_EPOCH - 1)) + w < OQ_EPOCH);
            if next_cur <= s.end && epoch_ok {
                write_iota16_uninit(out, s.cur as usize, m as u16);
                slots[a].cur = next_cur;
            } else {
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            (i, m, pos) = take_thick_uninit(records, i, rec, w, a, p, out, slots, meta, st, m, pos);
        }
    }
    (i, m, pos)
}

#[inline(never)]
pub(crate) fn construct_first_slot8_uninit(
    edges: &mut Vec<u32>,
    spill: &mut UqSpill,
    records: &[u16],
    p: u32,
    cap: super::Cap,
    out: &mut [MaybeUninit<u8>],
) -> (super::First, usize, UqHeads, bool) {
    const BATCH: usize = 256;
    let mut slots = [UqSlot8::default(); 256];
    let mut meta = UqMeta::new(out.len(), spill, cap.m);
    let mut st = super::StripState {
        edges,
        ns: 0,
        cap_strips: cap.strips,
        thick: [0; 256],
        thick_rows: [0; 256],
        mark: 0,
        mark_byte: 0,
        merged: 0,
    };
    let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
    let total_recs = records.len();
    while i < total_recs {
        let end_i = (i + BATCH).min(total_recs);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = (m & (OQ_EPOCH - 1)) + chunk_recs * super::LIMIT < OQ_EPOCH;
        (i, m, pos) = match (no_mark, no_epoch) {
            (true, true) => process_chunk_uninit::<true, true>(
                records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
            ),
            (true, false) => process_chunk_uninit::<true, false>(
                records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
            ),
            (false, true) => process_chunk_uninit::<false, true>(
                records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
            ),
            (false, false) => process_chunk_uninit::<false, false>(
                records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
            ),
        };
    }
    let thin = meta.all_thin(&slots);
    let heads = UqHeads {
        heads: meta.heads,
        in_out: meta.in_out,
        used_chunks: meta.chunks,
    };
    let over = meta.over;
    let f = super::First {
        thick_rows: st.thick_rows,
        thin,
        thick: st.thick,
        m,
        mark: st.mark,
        mark_byte: st.mark_byte,
        runs: total_recs - st.merged,
    };
    (f, st.ns, heads, over)
}

#[inline(always)]
fn fill_fwd_8(dst: &mut [u32], src: &[u8], hi: u32) {
    let s: &[u8; 16] = src[..16].try_into().unwrap();
    let d: &mut [u32; 8] = (&mut dst[..8]).try_into().unwrap();
    for i in 0..8 {
        d[i] = hi | u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}

#[inline(always)]
fn fill_fwd_4(dst: &mut [u32], src: &[u8], hi: u32) {
    let s: &[u8; 8] = src[..8].try_into().unwrap();
    let d: &mut [u32; 4] = (&mut dst[..4]).try_into().unwrap();
    for i in 0..4 {
        d[i] = hi | u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}

#[inline(always)]
unsafe fn fill_fwd_uninit(dst: &mut [u32], src: &[MaybeUninit<u8>], hi: u32) {
    debug_assert_eq!(src.len(), dst.len() * 2);
    // SAFETY: Caller guarantees `src[..dst.len()*2]` was written by `construct_first_slot8_uninit`.
    let bytes = unsafe { std::slice::from_raw_parts(src.as_ptr().cast::<u8>(), src.len()) };
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            fill_fwd_8(&mut dst[i..i + 8], &bytes[2 * i..2 * i + 16], hi);
            i += 8;
        }
        fill_fwd_8(&mut dst[limit..n], &bytes[2 * limit..2 * n], hi);
    } else if n >= 4 {
        fill_fwd_4(&mut dst[0..4], &bytes[0..8], hi);
        let tail = n - 4;
        fill_fwd_4(&mut dst[tail..n], &bytes[2 * tail..2 * n], hi);
    } else if n >= 2 {
        let v0 = hi | u32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
        let v1 = hi | u32::from(u16::from_le_bytes([bytes[2], bytes[3]]));
        dst[0] = v0;
        dst[1] = v1;
        if n == 3 {
            dst[2] = hi | u32::from(u16::from_le_bytes([bytes[4], bytes[5]]));
        }
    } else if n == 1 {
        dst[0] = hi | u32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
    }
}

/// Forward wiring reading directly from `MaybeUninit<u8>` chunks written by `construct_first_slot8_uninit`.
/// Never creates a `&[u8]` reference over uninitialized trailing chunk bytes.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn wire_fwd_edges_uninit(
    out: &[MaybeUninit<u8>],
    spill: &UqSpill,
    heads: &UqHeads,
    bands: &[super::Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut k = 0u32;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut id = heads.heads[a];
        let mut epoch = 0u32;
        let mut cut = spill.cuts.first().map_or(u32::MAX, |c| c[a]);
        while cut == 0 {
            epoch += 1;
            cut = spill.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[a]);
        }
        let mut take_avail = OQ_C.min(cut as usize);
        let mut cur_ptr: &[MaybeUninit<u8>] = if id < heads.in_out {
            let base = id as usize * OQ_BYTES;
            &out[base..base + 2 * take_avail]
        } else {
            let base = (id - heads.in_out) as usize * OQ_BYTES;
            // SAFETY: `spill.ovf` is initialized `Vec<u8>`, safe to view as `&[MaybeUninit<u8>]`.
            unsafe {
                std::slice::from_raw_parts(
                    spill.ovf.as_ptr().add(base).cast::<MaybeUninit<u8>>(),
                    2 * take_avail,
                )
            }
        };
        let mut at = take_avail;
        let mut read = take_avail as u32;

        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            let mut rem_dst = &mut edges[dst..dst + span];
            while !rem_dst.is_empty() {
                if cur_ptr.is_empty() {
                    while read == cut {
                        epoch += 1;
                        cut = spill.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[a]);
                    }
                    if at == OQ_C {
                        id = spill.next[id as usize];
                        at = 0;
                    }
                    take_avail = (OQ_C - at).min((cut - read) as usize);
                    cur_ptr = if id < heads.in_out {
                        let base = id as usize * OQ_BYTES + 2 * at;
                        &out[base..base + 2 * take_avail]
                    } else {
                        let base = (id - heads.in_out) as usize * OQ_BYTES + 2 * at;
                        unsafe {
                            std::slice::from_raw_parts(
                                spill.ovf.as_ptr().add(base).cast::<MaybeUninit<u8>>(),
                                2 * take_avail,
                            )
                        }
                    };
                    at += take_avail;
                    read += take_avail as u32;
                }
                let take = rem_dst.len().min(cur_ptr.len() / 2);
                let (src, rest) = cur_ptr.split_at(take * 2);
                cur_ptr = rest;
                let (now, drest) = rem_dst.split_at_mut(take);
                // SAFETY: Total ranks consumed across all bands of byte `a` equals `thin[a]`,
                // all sequentially initialized by `construct_first_slot8_uninit`.
                unsafe { fill_fwd_uninit(now, src, pack | (epoch << 16)); }
                rem_dst = drest;
            }
            k = bend;
        }
    }
}


