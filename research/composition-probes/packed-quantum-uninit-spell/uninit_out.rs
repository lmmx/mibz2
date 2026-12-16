//! Tightly encapsulated `MaybeUninit<u8>` output-buffer lifetime management (`UninitOut`)
//! for Open's first pass (`OutQ16`), induced dictionary scratch (`FlatUninit` + `put_short`),
//! forward edge wiring (`wire_fwd_edges_uninit`), and 512 B `u16` OSF tours (stock + `W_SPELL_V4`).
//!
//! All `unsafe` for uninitialised output lifetimes is confined here and in `packed_quantum.rs`.
//! Every other module in the crate retains `#![forbid(unsafe_code)]`.

use std::mem::MaybeUninit;

use crate::crc;
use crate::rle::{find_runs, Run};
use crate::Kernels;

use super::out_tail_tour::{spell_codes_until_long, ChunkHit, SettleOutcome};
use super::{long_word, INLINE, LONG};

/// Slack bytes reserved past `n` in `out` so 16 B (`INLINE`) and 32 B (`PackedQuantum` literal
/// runs / `PAGE_PAD`) unaligned stores remain strictly in-bounds without extra bounds checks.
pub(crate) const OUT_SLACK: usize = 32;

/// Local settlement target chunk size matching `#3577` `out_tail_tour::SETTLE_TARGET`.
const SETTLE_TARGET: usize = 8192;

/// Return a mutable `MaybeUninit<u8>` view over `out`'s allocation `[0..need]`.
///
/// # Safety
/// Caller MUST ensure `out.capacity() >= need` and `out.len() == 0` (so no live `&[u8]` exists
/// into `out`), and MUST NOT call `out.set_len(n)` until `buf[0..n]` has been 100% initialized.
#[inline(always)]
pub(crate) unsafe fn raw_uninit_slice(out: &mut Vec<u8>, need: usize) -> &mut [MaybeUninit<u8>] {
    debug_assert!(out.capacity() >= need);
    debug_assert_eq!(out.len(), 0);
    // SAFETY: `out.as_mut_ptr()` is valid for `out.capacity() >= need` bytes; `MaybeUninit<u8>`
    // has identical size and alignment to `u8` and permits arbitrary uninitialized contents.
    unsafe { std::slice::from_raw_parts_mut(out.as_mut_ptr().cast::<MaybeUninit<u8>>(), need) }
}

/// Ensure `out.capacity() >= need_cap` while preserving the initialized prefix `out[0..init_len]`
/// and keeping `out.len() == 0` with zero zero-fill.
///
/// # Safety
/// Caller MUST guarantee `out.len() == 0`, `init_len <= out.capacity()`, and `out[0..init_len]`
/// is 100% initialized `u8` bytes (and no live data exists past `init_len`, i.e., post-evacuation).
#[inline]
pub(crate) unsafe fn ensure_uninit_cap(out: &mut Vec<u8>, init_len: usize, need_cap: usize) {
    debug_assert_eq!(out.len(), 0);
    debug_assert!(init_len <= out.capacity());
    if out.capacity() < need_cap {
        // SAFETY: `out[0..init_len]` is initialized and `init_len <= out.capacity()`.
        // Temporarily setting len = init_len ensures `reserve_exact` copies all `init_len`
        // initialized bytes if it reallocates; `set_len(0)` restores `out.len() == 0`
        // without dropping anything (`u8` has no `Drop`).
        unsafe {
            out.set_len(init_len);
            out.reserve_exact(need_cap - init_len);
            out.set_len(0);
        }
    }
}

/// Write a 16-byte slot directly into `dst_ptr.add(at)` via a single unaligned `movups` store
/// without reborrowing a `&mut [MaybeUninit<u8>]` slice.
///
/// # Safety
/// Caller guarantees `dst_ptr` is valid for writes up to `at + INLINE` bytes.
#[inline(always)]
pub(crate) unsafe fn write_slot16_ptr(dst_ptr: *mut u8, at: usize, slot: &[u8; INLINE]) {
    // SAFETY: Caller guarantees `at + INLINE` is within `dst_ptr`'s writable allocation.
    unsafe {
        std::ptr::write_unaligned(dst_ptr.add(at).cast::<[u8; INLINE]>(), *slot);
    }
}

/// Write a 16-byte slot directly into `dst[at..at + 16]` via a single unaligned `movups` store
/// (avoiding PLT `memcpy` calls).
#[inline(always)]
pub(crate) fn write_slot16_uninit(dst: &mut [MaybeUninit<u8>], at: usize, slot: &[u8; INLINE]) {
    debug_assert!(at + INLINE <= dst.len());
    // SAFETY: `at + INLINE <= dst.len()`, `slot` is an initialized `[u8; 16]`.
    unsafe {
        write_slot16_ptr(dst.as_mut_ptr().cast::<u8>(), at, slot);
    }
}

/// Copy `src` directly into `dst_ptr.add(at)` without reborrowing a `&mut [MaybeUninit<u8>]` slice.
///
/// # Safety
/// Caller guarantees `dst_ptr` is valid for writes up to `at + src.len()` bytes and non-overlapping with `src`.
#[inline(always)]
pub(crate) unsafe fn write_bytes_ptr(dst_ptr: *mut u8, at: usize, src: &[u8]) {
    // SAFETY: Caller guarantees `at + src.len()` is within `dst_ptr`'s writable allocation and disjoint from `src`.
    unsafe {
        std::ptr::copy_nonoverlapping(src.as_ptr(), dst_ptr.add(at), src.len());
    }
}

/// Copy `src` into `dst[at..at + src.len()]`.
#[inline(always)]
pub(crate) fn write_bytes_uninit(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u8]) {
    let n = src.len();
    debug_assert!(at + n <= dst.len());
    // SAFETY: `at + n <= dst.len()`, `src` and `dst` are disjoint slices of valid memory.
    unsafe {
        write_bytes_ptr(dst.as_mut_ptr().cast::<u8>(), at, src);
    }
}

/// Zero-PLT inline copy for `LONG` dictionary words (`src.len() >= 15`) directly via `dst_ptr`
/// without reborrowing a `&mut [MaybeUninit<u8>]` slice.
///
/// # Safety
/// Caller guarantees `dst_ptr` is valid for writes up to `at + src.len()` bytes and disjoint from `src`.
#[inline(always)]
pub(crate) unsafe fn write_long_inline_ptr(dst_ptr: *mut u8, at: usize, src: &[u8]) {
    let len = src.len();
    // SAFETY: Caller guarantees `at + len` is within `dst_ptr`'s writable allocation and disjoint from `src`.
    unsafe {
        let d = dst_ptr.add(at);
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

/// Zero-PLT inline copy for `LONG` dictionary words (`src.len() >= 15`) into `MaybeUninit<u8>`.
#[inline(always)]
pub(crate) fn write_long_inline_uninit(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u8]) {
    let len = src.len();
    debug_assert!(at + len <= dst.len());
    // SAFETY: `at + len <= dst.len()`, `src` is a valid initialized slice disjoint from `dst`.
    unsafe {
        write_long_inline_ptr(dst.as_mut_ptr().cast::<u8>(), at, src);
    }
}

/// Repeat initialized prefix `buf[0..have]` up to `n`, matching `super::repeat(n, out)`.
///
/// # Safety
/// Caller guarantees `have > 0` (or `n == 0`), `have <= n <= buf.len()`, and `buf[0..have]` is
/// initialized. On return, `buf[0..n]` is 100% initialized.
#[inline]
pub(crate) unsafe fn repeat_uninit(have: usize, n: usize, buf: &mut [MaybeUninit<u8>]) {
    debug_assert!(n <= buf.len());
    let mut filled = have.min(n);
    if filled == 0 || filled >= n {
        return;
    }
    let ptr = buf.as_mut_ptr().cast::<u8>();
    while filled < n {
        let take = filled.min(n - filled);
        // SAFETY: `[0..take]` is initialized (`take <= filled`) and disjoint from `[filled..filled+take]`,
        // and `filled + take <= n <= buf.len()`.
        unsafe {
            std::ptr::copy_nonoverlapping(ptr, ptr.add(filled), take);
        }
        filled += take;
    }
}

// ============================================================================
// FlatUninit: immediate flat-tape induced-dictionary arena on MaybeUninit<u8>
// ============================================================================

const FLAT_SPACE: usize = 1 << 19; // 512 KiB
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

/// `FlatSlice` operating directly on uninitialized `&mut [MaybeUninit<u8>]` (zero 900 KiB memset!).
/// Invariant: `v[0..self.stop + INLINE]` is ALWAYS initialized, and `self.limit + 32 <= v.len()`.
pub(crate) struct FlatUninit<'a> {
    v: &'a mut [MaybeUninit<u8>],
    limit: usize,
    pub(crate) stop: usize,
    pub(crate) failed: bool,
}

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
            // SAFETY: `p - 4..p` was initialized when the escaped word was written before `self.stop`.
            let bytes = unsafe {
                std::ptr::read_unaligned(self.v.as_ptr().add(p - 4).cast::<[u8; 4]>())
            };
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
            write_bytes_uninit(self.v, p - 4, &(len as u32).to_le_bytes());
        }
        if m <= INLINE && n <= INLINE {
            debug_assert!(a + INLINE <= self.stop + INLINE && b + INLINE <= self.stop + INLINE);
            debug_assert!(stop + INLINE <= self.v.len());
            // SAFETY: By invariant `v[0..self.stop + INLINE]` is initialized; `p + m + INLINE <= stop + INLINE <= v.len()`.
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

    /// Uniform branchless short-word concatenation (`#3487` `put_short`), preserving the
    /// `v[0..self.stop + INLINE]` initialization invariant on `MaybeUninit<u8>`.
    #[inline(always)]
    pub(crate) fn put_short(&mut self, x: u32, y: u32) -> u32 {
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let len = m + n;
        if (m | n) >= INLINE || p + len > self.limit {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        debug_assert!(a + INLINE <= self.stop + INLINE && b + INLINE <= self.stop + INLINE);
        debug_assert!(p + len + INLINE <= self.v.len());
        // SAFETY: `v[0..self.stop + INLINE]` is initialized (including `a = 0` when `x == 0` and
        // `b = 0` when `y == 0`), and `p + len + INLINE <= self.limit + INLINE < self.v.len()`.
        // Writing `[0u8; INLINE]` at `p + len` restores the invariant for `self.stop = p + len`.
        unsafe {
            let base = self.v.as_mut_ptr().cast::<u8>();
            let u = std::ptr::read_unaligned(base.add(a).cast::<[u8; INLINE]>());
            let w = std::ptr::read_unaligned(base.add(b).cast::<[u8; INLINE]>());
            std::ptr::write_unaligned(base.add(p).cast::<[u8; INLINE]>(), u);
            std::ptr::write_unaligned(base.add(p + m).cast::<[u8; INLINE]>(), w);
            std::ptr::write_unaligned(base.add(p + len).cast::<[u8; INLINE]>(), [0u8; INLINE]);
        }
        self.stop = p + len;
        if len == 0 {
            0
        } else {
            ((len as u32) << 19) | (p as u32)
        }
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

// ============================================================================
// OutQ16 on MaybeUninit<u8>: zero-zero-fill first pass + 8/4/2/1 forward wire
// ============================================================================

const OQ_C: usize = 1008;
const OQ_STRIDE: usize = 1024;
const OQ_BYTES: usize = OQ_STRIDE * 2;
const OQ_GUARD: usize = 32;
const OQ_EPOCH: u32 = 1 << 16;
const OQ_NONE: u32 = u32::MAX;

#[derive(Default)]
pub(crate) struct UqSpill {
    next: Vec<u32>,
    ovf: Vec<u8>,
    cuts: Vec<[u32; 256]>,
}

#[derive(Clone, Copy)]
pub(crate) struct UqHeads {
    pub(crate) heads: [u32; 256],
    pub(crate) in_out: u32,
    pub(crate) used_chunks: u32,
}

impl UqHeads {
    #[inline(always)]
    pub(crate) fn free_offset(&self) -> usize {
        (self.used_chunks.min(self.in_out) as usize) * OQ_BYTES + OQ_GUARD
    }
}

#[derive(Clone, Copy, Default)]
struct UqSlot8 {
    cur: u32,
    end: u32,
}

#[inline(always)]
fn write_iota16_uninit(out: &mut [MaybeUninit<u8>], at: usize, base: u16) {
    debug_assert!(at + 32 <= out.len());
    let mut vals = [0u16; 16];
    let mut k = 0usize;
    while k < 16 {
        vals[k] = base.wrapping_add(k as u16);
        k += 1;
    }
    #[cfg(target_endian = "little")]
    // SAFETY: `at + 32 <= out.len()`; `vals` is 32 initialized bytes on little-endian targets.
    unsafe {
        std::ptr::copy_nonoverlapping(
            vals.as_ptr().cast::<u8>(),
            out.as_mut_ptr().add(at).cast::<u8>(),
            32,
        );
    }
    #[cfg(not(target_endian = "little"))]
    for j in 0..16 {
        let b = vals[j].to_le_bytes();
        out[at + 2 * j].write(b[0]);
        out[at + 2 * j + 1].write(b[1]);
    }
}

struct UqMeta<'a> {
    spill: &'a mut UqSpill,
    heads: [u32; 256],
    tails: [u32; 256],
    cap_thin: [u32; 256],
    ovf_fill: [u32; 256],
    in_out: u32,
    chunks: u32,
    limit: u32,
    over: bool,
}

impl<'a> UqMeta<'a> {
    fn new(out_len: usize, spill: &'a mut UqSpill, limit: u32) -> Self {
        spill.next.clear();
        spill.cuts.clear();
        let in_out = (out_len.saturating_sub(OQ_GUARD) / OQ_BYTES) as u32;
        Self {
            spill,
            heads: [OQ_NONE; 256],
            tails: [OQ_NONE; 256],
            cap_thin: [0; 256],
            ovf_fill: [0; 256],
            in_out,
            chunks: 0,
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
                if self.heads[a] == OQ_NONE {
                    OQ_C
                } else {
                    self.ovf_fill[a] as usize
                }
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

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn process_chunk_uninit_avx2<const NO_MARK: bool, const NO_EPOCH: bool>(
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
    #[cfg(target_arch = "x86")]
    use std::arch::x86 as arch;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64 as arch;

    debug_assert!(out.len() >= OQ_BYTES && out.len() <= (u32::MAX - 64) as usize);
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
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
                let cur = s.cur as usize;
                debug_assert!(cur + 32 <= out.len());
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                arch::_mm256_storeu_si256(
                    out.as_mut_ptr().add(cur).cast::<arch::__m256i>(),
                    v,
                );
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
#[allow(clippy::too_many_arguments)]
pub(crate) fn construct_first_slot8_uninit(
    edges: &mut Vec<u32>,
    spill: &mut UqSpill,
    records: &[u16],
    p: u32,
    cap: super::Cap,
    out: &mut [MaybeUninit<u8>],
    avx2: bool,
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
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    let use_avx2 = avx2 && out.len() >= OQ_BYTES && out.len() <= (u32::MAX - 64) as usize;
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    let _ = avx2;
    while i < total_recs {
        let end_i = (i + BATCH).min(total_recs);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = (m & (OQ_EPOCH - 1)) + chunk_recs * super::LIMIT < OQ_EPOCH;
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if use_avx2 {
            // SAFETY: Caller verified AVX2 (`avx2` from `Kernels`) and `OQ_BYTES <= out.len() <= u32::MAX - 64`.
            (i, m, pos) = unsafe {
                match (no_mark, no_epoch) {
                    (true, true) => process_chunk_uninit_avx2::<true, true>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                    ),
                    (true, false) => process_chunk_uninit_avx2::<true, false>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                    ),
                    (false, true) => process_chunk_uninit_avx2::<false, true>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                    ),
                    (false, false) => process_chunk_uninit_avx2::<false, false>(
                        records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                    ),
                }
            };
            continue;
        }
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
fn fill_fwd_8(dst: &mut [u32], bytes: &[u8], hi: u32) {
    let mut k = 0usize;
    while k < 8 {
        dst[k] = hi | u32::from(u16::from_le_bytes([bytes[2 * k], bytes[2 * k + 1]]));
        k += 1;
    }
}

#[inline(always)]
fn fill_fwd_4(dst: &mut [u32], bytes: &[u8], hi: u32) {
    let mut k = 0usize;
    while k < 4 {
        dst[k] = hi | u32::from(u16::from_le_bytes([bytes[2 * k], bytes[2 * k + 1]]));
        k += 1;
    }
}

#[inline(always)]
unsafe fn fill_fwd_uninit(dst: &mut [u32], src: &[MaybeUninit<u8>], hi: u32) {
    debug_assert_eq!(src.len(), dst.len() * 2);
    // SAFETY: Caller guarantees `src[..dst.len()*2]` was initialized by `construct_first_slot8_uninit`.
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
        dst[0] = hi | u32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
        dst[1] = hi | u32::from(u16::from_le_bytes([bytes[2], bytes[3]]));
        if n == 3 {
            dst[2] = hi | u32::from(u16::from_le_bytes([bytes[4], bytes[5]]));
        }
    } else if n == 1 {
        dst[0] = hi | u32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
    }
}

/// Forward wiring reading directly from `MaybeUninit<u8>` chunks written by `construct_first_slot8_uninit`.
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
            // SAFETY: `spill.ovf` is an initialized `Vec<u8>`.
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
                        // SAFETY: `spill.ovf` is initialized `Vec<u8>`.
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
                // SAFETY: Every consumed rank in `src` was initialized by `construct_first_slot8_uninit`.
                unsafe {
                    fill_fwd_uninit(now, src, pack | (epoch << 16));
                }
                rem_dst = drest;
            }
            k = bend;
        }
    }
}

// ============================================================================
// 512 B u16 OSF Tour on MaybeUninit<u8> (Stock / SelfDesc16 / W_SPELL_V4)
// ============================================================================

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;

#[inline(always)]
fn page_start_u16(n: usize, page_id: u16) -> usize {
    n - (usize::from(page_id) + 1) * U16_PAGE_BYTES
}

#[inline(always)]
fn write_u16_quantum32_uninit(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u16; QUANTUM]) {
    debug_assert!(at + 64 <= dst.len());
    #[cfg(target_endian = "little")]
    // SAFETY: `at + 64 <= dst.len()`, `src` is 64 initialized bytes on little-endian targets.
    unsafe {
        std::ptr::copy_nonoverlapping(
            src.as_ptr().cast::<u8>(),
            dst.as_mut_ptr().add(at).cast::<u8>(),
            64,
        );
    }
    #[cfg(not(target_endian = "little"))]
    for (i, &val) in src.iter().enumerate() {
        let b = val.to_le_bytes();
        dst[at + i * 2].write(b[0]);
        dst[at + i * 2 + 1].write(b[1]);
    }
}

#[inline(always)]
fn write_u16_slice_uninit(dst: &mut [MaybeUninit<u8>], at: usize, src: &[u16]) {
    let bytes = src.len() * 2;
    debug_assert!(at + bytes <= dst.len());
    #[cfg(target_endian = "little")]
    // SAFETY: `at + bytes <= dst.len()`, `src` is initialized on little-endian targets.
    unsafe {
        std::ptr::copy_nonoverlapping(
            src.as_ptr().cast::<u8>(),
            dst.as_mut_ptr().add(at).cast::<u8>(),
            bytes,
        );
    }
    #[cfg(not(target_endian = "little"))]
    for (i, &val) in src.iter().enumerate() {
        let b = val.to_le_bytes();
        dst[at + i * 2].write(b[0]);
        dst[at + i * 2 + 1].write(b[1]);
    }
}

#[inline(always)]
pub(crate) fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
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

/// Packed `2 x u16` per `u32` evacuation writer into dead `edges[]` (halves evacuation traffic).
struct PackedU16Evac<'a> {
    dst: &'a mut [u32],
    words: usize,
    codes: usize,
    pending: u32,
}

impl<'a> PackedU16Evac<'a> {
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

/// 512 B `u16` OSF tour supporting optional `UNINIT`, `SLOT16` (`SelfDesc16`), `INLINE_LONG`,
/// and `WIDE_SPELL` (`W_SPELL_V4` 16-code register-packed wide-bitmask collective spelling +
/// packed-`u16` evacuation).
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_walk_u16_composed<
    const UNINIT: bool,
    const SLOT16: bool,
    const INLINE_LONG: bool,
    const WIDE_SPELL: bool,
>(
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
    let need = n + OUT_SLACK;
    if UNINIT {
        out.clear();
        if out.capacity() < need {
            out.reserve(need);
        }
    } else if out.len() < need {
        out.resize(need, 0);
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

    // SAFETY: `out.capacity() >= need`; if `UNINIT` is true `out.len() == 0`, else `out.len() >= need`.
    // In both cases `buf` aliases `out`'s backing buffer exclusively for the duration of this call.
    let buf: &mut [MaybeUninit<u8>] = unsafe {
        std::slice::from_raw_parts_mut(out.as_mut_ptr().cast::<MaybeUninit<u8>>(), need)
    };

    // Phase 1: 8-lane chase into `buf[safe_top..n]`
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
            let base = page_start_u16(n, tpage) + tlen * 2;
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

    let safe_top = n - num_pages * U16_PAGE_BYTES;
    let final_d = if WIDE_SPELL {
        spell_u16_wide::<SLOT16, INLINE_LONG>(
            next_page,
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            safe_top,
            slots,
            widths,
            long,
            n,
            buf,
            links,
        )
    } else {
        spell_u16_serial::<SLOT16, INLINE_LONG>(
            next_page,
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            safe_top,
            slots,
            widths,
            long,
            n,
            buf,
            links,
        )
    };

    // SAFETY: `spell_u16_*` initialized `buf[0..final_d.min(n)]` (and `final_d > 0` because
    // `m > 0` and every symbol has length >= 1). `repeat_uninit` fills `[final_d..n]`, so
    // `buf[0..n]` is 100% initialized before `out.set_len(n)`.
    unsafe {
        repeat_uninit(final_d.min(n), n, buf);
        out.set_len(n);
    }
    true
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn evacuate_u16_packed(
    next_page: &[u16],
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
    buf: &[MaybeUninit<u8>],
    links: &mut [u32],
) -> usize {
    let mut w = PackedU16Evac::new(links);
    if cur_start_code < cur_cnt {
        let base = page_start_u16(n, cur_page);
        let len = (cur_cnt - cur_start_code) * 2;
        // SAFETY: Phase 1 initialized `[base..base + cur_cnt * 2]`.
        let slice = unsafe {
            std::slice::from_raw_parts(buf.as_ptr().add(base + cur_start_code * 2).cast::<u8>(), len)
        };
        w.push_le_bytes(slice);
    }
    let mut p = next_in_cur;
    let cur_seg = path[cur_idx];
    while p != NONE_PAGE {
        let cnt = if p == seg_tail[cur_seg] {
            usize::from(seg_tail_len[cur_seg])
        } else {
            PAGE_CODES
        };
        let base = page_start_u16(n, p);
        // SAFETY: Phase 1 initialized `[base..base + cnt * 2]`.
        let slice =
            unsafe { std::slice::from_raw_parts(buf.as_ptr().add(base).cast::<u8>(), cnt * 2) };
        w.push_le_bytes(slice);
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
            let base = page_start_u16(n, q);
            // SAFETY: Phase 1 initialized `[base..base + cnt * 2]`.
            let slice =
                unsafe { std::slice::from_raw_parts(buf.as_ptr().add(base).cast::<u8>(), cnt * 2) };
            w.push_le_bytes(slice);
            q = next_page[usize::from(q)];
        }
    }
    w.finish()
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_packed_u16<const SLOT16: bool, const INLINE_LONG: bool>(
    packed: &[u32],
    codes: usize,
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    buf: &mut [MaybeUninit<u8>],
) -> usize {
    let dict_len = widths.len().min(slots.len());
    let slots = &slots[..dict_len];
    let widths = &widths[..dict_len];

    let mut ci = 0usize;
    let mut low32 = [0u8; 32];
    while ci + 16 <= codes && d < n {
        let base_w = ci / 2;
        let mut c16 = [0u16; 16];
        let mut wide_mask = 0u32;
        for q in 0..8 {
            let pair = packed[base_w + q];
            let lo = pair as u16;
            let hi = (pair >> 16) as u16;
            c16[2 * q] = lo;
            c16[2 * q + 1] = hi;
            low32[2 * q] = lo as u8;
            low32[2 * q + 1] = hi as u8;
            wide_mask |= u32::from(lo >= 256) << (2 * q);
            wide_mask |= u32::from(hi >= 256) << (2 * q + 1);
        }
        if wide_mask == 0 {
            let take = 16usize.min(n - d);
            write_slot16_uninit(buf, d, low32[..16].try_into().unwrap());
            d += take;
            ci += 16;
            continue;
        }
        let mut prev = 0usize;
        let mut wm = wide_mask;
        while wm != 0 && d < n {
            let k = wm.trailing_zeros() as usize;
            let run = k - prev;
            if run > 0 {
                let take = run.min(n - d);
                write_slot16_uninit(buf, d, low32[prev..prev + 16].try_into().unwrap());
                d += take;
                if d >= n {
                    return n;
                }
            }
            let w = usize::from(c16[k]);
            let slot = &slots[w];
            let len = if SLOT16 { slot[15] } else { widths[w] };
            if len == LONG {
                let value = long_word(slot, long);
                let take = value.len().min(n - d);
                if INLINE_LONG && take == value.len() {
                    write_long_inline_uninit(buf, d, value);
                } else {
                    write_bytes_uninit(buf, d, &value[..take]);
                }
                d += take;
            } else {
                let take = usize::from(len).min(n - d);
                write_slot16_uninit(buf, d, slot);
                d += take;
            }
            prev = k + 1;
            wm &= wm - 1;
        }
        if prev < 16 && d < n {
            let take = (16 - prev).min(n - d);
            write_slot16_uninit(buf, d, low32[prev..prev + 16].try_into().unwrap());
            d += take;
        }
        ci += 16;
    }
    while ci < codes && d < n {
        let pair = packed[ci / 2];
        let w = usize::from(if (ci & 1) == 0 {
            pair as u16
        } else {
            (pair >> 16) as u16
        });
        let slot = &slots[w];
        let len = if SLOT16 { slot[15] } else { widths[w] };
        if len == LONG {
            let value = long_word(slot, long);
            let take = value.len().min(n - d);
            if INLINE_LONG && take == value.len() {
                write_long_inline_uninit(buf, d, value);
            } else {
                write_bytes_uninit(buf, d, &value[..take]);
            }
            d += take;
        } else {
            let take = usize::from(len).min(n - d);
            write_slot16_uninit(buf, d, slot);
            d += take;
        }
        ci += 1;
    }
    d.min(n)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_u16_serial<const SLOT16: bool, const INLINE_LONG: bool>(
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
    buf: &mut [MaybeUninit<u8>],
    links: &mut [u32],
) -> usize {
    let dict_len = widths.len().min(slots.len());
    let slots = &slots[..dict_len];
    let widths = &widths[..dict_len];
    let mut d = 0usize;

    enum Evac<'a> {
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
        let (front, tail) = buf.split_at_mut(safe_top);
        let mut evac = Evac::None;
        'outer: for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = next_page[usize::from(p)];
                if d + cnt * INLINE > safe_top {
                    evac = Evac::Evac {
                        page: p,
                        start_code: 0,
                        cnt,
                        idx,
                        next_p,
                        pending_long: None,
                    };
                    break 'outer;
                }
                let rel = page_start_u16(n, p) - safe_top;
                // SAFETY: Phase 1 initialized `[page_start..page_start + cnt * 2]` inside `tail`.
                let pbytes = unsafe {
                    std::slice::from_raw_parts(tail.as_ptr().add(rel).cast::<u8>(), cnt * 2)
                };
                for wi in 0..cnt {
                    let w = usize::from(u16::from_le_bytes([pbytes[2 * wi], pbytes[2 * wi + 1]]));
                    let slot = &slots[w];
                    let len = if SLOT16 { slot[15] } else { widths[w] };
                    if len == LONG {
                        let value = long_word(slot, long);
                        let end = d + value.len();
                        if end > n {
                            evac = Evac::Clamp(value);
                            break 'outer;
                        }
                        if end + (cnt - wi - 1) * INLINE > safe_top {
                            evac = Evac::Evac {
                                page: p,
                                start_code: wi + 1,
                                cnt,
                                idx,
                                next_p,
                                pending_long: Some(value),
                            };
                            break 'outer;
                        }
                        if INLINE_LONG {
                            write_long_inline_uninit(front, d, value);
                        } else {
                            write_bytes_uninit(front, d, value);
                        }
                        d = end;
                    } else {
                        write_slot16_uninit(front, d, slot);
                        d += usize::from(len);
                    }
                }
                p = next_p;
            }
        }
        evac
    };

    match action {
        Evac::None => d,
        Evac::Clamp(value) => {
            let take = n - d;
            write_bytes_uninit(buf, d, &value[..take]);
            n
        }
        Evac::Evac {
            page,
            start_code,
            cnt,
            idx,
            next_p,
            pending_long,
        } => {
            let codes = evacuate_u16_packed(
                next_page,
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
                buf,
                links,
            );
            if let Some(value) = pending_long {
                let take = value.len().min(n - d);
                if INLINE_LONG && take == value.len() {
                    write_long_inline_uninit(buf, d, value);
                } else {
                    write_bytes_uninit(buf, d, &value[..take]);
                }
                d += take;
            }
            spell_evac_packed_u16::<SLOT16, INLINE_LONG>(
                links, codes, d, slots, widths, long, n, buf,
            )
        }
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_u16_wide<const SLOT16: bool, const INLINE_LONG: bool>(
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
    buf: &mut [MaybeUninit<u8>],
    links: &mut [u32],
) -> usize {
    let dict_len = widths.len().min(slots.len());
    let slots = &slots[..dict_len];
    let widths = &widths[..dict_len];
    let mut d = 0usize;
    let mut low32 = [0u8; 32];

    enum Evac<'a> {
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
        let (front, tail) = buf.split_at_mut(safe_top);
        let mut evac = Evac::None;
        'outer: for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = next_page[usize::from(p)];
                if d + cnt * INLINE > safe_top {
                    evac = Evac::Evac {
                        page: p,
                        start_code: 0,
                        cnt,
                        idx,
                        next_p,
                        pending_long: None,
                    };
                    break 'outer;
                }
                let rel = page_start_u16(n, p) - safe_top;
                // SAFETY: Phase 1 initialized `[page_start..page_start + cnt * 2]` inside `tail`.
                let pbytes = unsafe {
                    std::slice::from_raw_parts(tail.as_ptr().add(rel).cast::<u8>(), cnt * 2)
                };
                let full_chunks = cnt / 16;
                for ci in 0..full_chunks {
                    let chunk_base = ci * 16;
                    let raw32: &[u8; 32] = pbytes[ci * 32..ci * 32 + 32].try_into().unwrap();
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
                    if wide_mask == 0 {
                        write_slot16_uninit(front, d, low32[..16].try_into().unwrap());
                        d += 16;
                    } else {
                        let mut prev = 0usize;
                        let mut wm = wide_mask;
                        while wm != 0 {
                            let k = wm.trailing_zeros() as usize;
                            write_slot16_uninit(
                                front,
                                d,
                                low32[prev..prev + INLINE].try_into().unwrap(),
                            );
                            d += k - prev;
                            let w = usize::from(codes[k]);
                            let slot = &slots[w];
                            let len = if SLOT16 { slot[15] } else { widths[w] };
                            if len == LONG {
                                let wi = chunk_base + k;
                                let value = long_word(slot, long);
                                let end = d + value.len();
                                if end > n {
                                    evac = Evac::Clamp(value);
                                    break 'outer;
                                }
                                if end + (cnt - wi - 1) * INLINE > safe_top {
                                    evac = Evac::Evac {
                                        page: p,
                                        start_code: wi + 1,
                                        cnt,
                                        idx,
                                        next_p,
                                        pending_long: Some(value),
                                    };
                                    break 'outer;
                                }
                                if INLINE_LONG {
                                    write_long_inline_uninit(front, d, value);
                                } else {
                                    write_bytes_uninit(front, d, value);
                                }
                                d = end;
                            } else {
                                write_slot16_uninit(front, d, slot);
                                d += usize::from(len);
                            }
                            prev = k + 1;
                            wm &= wm - 1;
                        }
                        if prev < 16 {
                            write_slot16_uninit(
                                front,
                                d,
                                low32[prev..prev + INLINE].try_into().unwrap(),
                            );
                            d += 16 - prev;
                        }
                    }
                }
                for wi in (full_chunks * 16)..cnt {
                    let w = usize::from(u16::from_le_bytes([pbytes[2 * wi], pbytes[2 * wi + 1]]));
                    let slot = &slots[w];
                    let len = if SLOT16 { slot[15] } else { widths[w] };
                    if len == LONG {
                        let value = long_word(slot, long);
                        let end = d + value.len();
                        if end > n {
                            evac = Evac::Clamp(value);
                            break 'outer;
                        }
                        if end + (cnt - wi - 1) * INLINE > safe_top {
                            evac = Evac::Evac {
                                page: p,
                                start_code: wi + 1,
                                cnt,
                                idx,
                                next_p,
                                pending_long: Some(value),
                            };
                            break 'outer;
                        }
                        if INLINE_LONG {
                            write_long_inline_uninit(front, d, value);
                        } else {
                            write_bytes_uninit(front, d, value);
                        }
                        d = end;
                    } else {
                        write_slot16_uninit(front, d, slot);
                        d += usize::from(len);
                    }
                }
                p = next_p;
            }
        }
        evac
    };

    match action {
        Evac::None => d,
        Evac::Clamp(value) => {
            let take = n - d;
            write_bytes_uninit(buf, d, &value[..take]);
            n
        }
        Evac::Evac {
            page,
            start_code,
            cnt,
            idx,
            next_p,
            pending_long,
        } => {
            let codes = evacuate_u16_packed(
                next_page,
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
                buf,
                links,
            );
            if let Some(value) = pending_long {
                let take = value.len().min(n - d);
                if INLINE_LONG && take == value.len() {
                    write_long_inline_uninit(buf, d, value);
                } else {
                    write_bytes_uninit(buf, d, &value[..take]);
                }
                d += take;
            }
            spell_evac_packed_u16::<SLOT16, INLINE_LONG>(
                links, codes, d, slots, widths, long, n, buf,
            )
        }
    }
}

// ============================================================================
// Post-#3577 Local 8 KiB Fused CLMUL+RLE1 Settlement on MaybeUninit<u8>
// ============================================================================

/// Zero-copy view of dead `edges` (`&mut [u32]`) as `&mut [u8]` for packed-`u16` evacuation.
#[inline(always)]
fn edges_as_bytes_mut_uninit(edges: &mut [u32]) -> &mut [u8] {
    // SAFETY: `edges` is an initialized `&mut [u32]`, `u8` has alignment 1, and length `4 * len`
    // matches `edges`'s byte size.
    unsafe { std::slice::from_raw_parts_mut(edges.as_mut_ptr().cast::<u8>(), edges.len() * 4) }
}

/// Zero-zero-fill mirror of `#3577` `out_tail_tour::PageSettlement`: settles every ~8 KiB of
/// freshly spelled bytes in `out[0..*d]` while keeping `out.len() == 0` until `complete()`.
///
/// # Safety invariant
/// On every call (`page`, `settle`, `complete`): `out.len() == 0`, `out.capacity() >= *d + OUT_SLACK`,
/// `self.at <= *d`, `self.dest <= *d`, and `out[0..*d]` is 100% initialized `u8` bytes.
pub(crate) struct PageSettlementUninit<'a, const FUSED: bool> {
    k: Kernels,
    runs: &'a mut Vec<Run>,
    pub(crate) at: usize,
    raw: usize,
    dest: usize,
    crc: u32,
}

impl<'a, const FUSED: bool> PageSettlementUninit<'a, FUSED> {
    #[inline(always)]
    pub(crate) fn new(k: Kernels, runs: &'a mut Vec<Run>) -> Self {
        Self {
            k,
            runs,
            at: 0,
            raw: 0,
            dest: 0,
            crc: !0u32,
        }
    }

    #[inline(always)]
    pub(crate) fn ceiling(&self, raw_n: usize) -> usize {
        self.dest + (raw_n - self.raw)
    }

    #[inline(always)]
    pub(crate) fn page(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        raw_n: usize,
    ) -> bool {
        *d - self.at < SETTLE_TARGET || self.settle(out, d, top, raw_n, false)
    }

    #[inline]
    pub(crate) fn complete(&mut self, out: &mut Vec<u8>, mut d: usize, raw_n: usize) -> Option<u32> {
        if self.raw + (d - self.dest) != raw_n || !self.settle(out, &mut d, None, raw_n, true) {
            return None;
        }
        debug_assert!(d <= out.capacity());
        // SAFETY: `out[0..d]` is 100% initialized by Phase 2 spelling + `settle`.
        unsafe {
            out.set_len(d);
        }
        Some(!self.crc)
    }

    #[inline(never)]
    fn settle(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        raw_n: usize,
        last: bool,
    ) -> bool {
        let cur_d = *d;
        let raw = self.raw + (cur_d - self.dest);
        if raw > raw_n {
            return false;
        }
        let at = self.at;
        debug_assert_eq!(out.len(), 0);
        debug_assert!(at <= cur_d && cur_d <= out.capacity());
        let data_len = cur_d - at;
        let carry_default = if last { 0 } else { data_len.min(4) };

        if FUSED {
            // SAFETY: `out[at..cur_d]` is 100% initialized.
            let data = unsafe { std::slice::from_raw_parts(out.as_ptr().add(at), data_len) };
            let commit_len = data_len - carry_default;
            let seam_start = commit_len.saturating_sub(3);
            if !crc::has_rle1_quartet(&data[seam_start..]) {
                if let Some(new_crc) =
                    crc::try_update_clean_rle1_with(self.crc, &data[..commit_len], self.k)
                {
                    self.raw = raw;
                    self.dest = cur_d;
                    self.at = cur_d - carry_default;
                    self.crc = new_crc;
                    return true;
                }
            }
        }

        let runs = &mut *self.runs;
        {
            // SAFETY: `out[at..cur_d]` is 100% initialized.
            let data = unsafe { std::slice::from_raw_parts(out.as_ptr().add(at), data_len) };
            if find_runs(data, runs, self.k).is_err() && last {
                // Unfinished terminal quartet must reach the stock RunUnfinished error path.
                return false;
            }
        }
        self.raw = raw;
        self.dest = cur_d;
        let mut carry = carry_default;
        if let Some(&(first_rel, _, _)) = runs.first() {
            let (mut excess, mut shift) = (0isize, 0isize);
            for &(_, _, e) in runs.iter() {
                excess += e as isize - 1;
                shift = shift.max(excess);
            }
            let shift = shift as usize;
            let end = cur_d + shift;
            if top.is_some_and(|limit| end > limit) {
                // Moving upwards could touch unread tail pages: defer entire unsettled region.
                return true;
            }
            if end + (raw_n - raw) > 2 * raw_n {
                // Large positive excursion: decline and rebuild via stock staging.
                return false;
            }
            let first = at + first_rel as usize;
            if shift != 0 {
                // When `top` is `Some(safe_top)`, `end <= safe_top < raw_n < out.capacity()`,
                // so unread tail pages live in `out` and reallocation is structurally forbidden.
                // When `top` is `None` (post-evac), `ensure_uninit_cap` preserves `[0..cur_d]`.
                if top.is_none() {
                    // SAFETY: `out[0..cur_d]` is 100% initialized, `out.len() == 0`, post-evacuation.
                    unsafe {
                        ensure_uninit_cap(out, cur_d, end + OUT_SLACK);
                    }
                } else {
                    debug_assert!(end + OUT_SLACK <= out.capacity());
                }
                debug_assert!(end <= out.capacity());
                // SAFETY: `first <= cur_d`, `first + shift + (cur_d - first) == end <= out.capacity()`.
                unsafe {
                    let base = out.as_mut_ptr();
                    std::ptr::copy(base.add(first), base.add(first + shift), cur_d - first);
                }
            }
            let base = out.as_mut_ptr();
            let (mut src, mut dst) = (first + shift, first);
            for &(j, b, c) in runs.iter() {
                let next = at + shift + j as usize;
                if src != dst && src < next {
                    // SAFETY: `[src..next]` is initialized and within `[0..end]`; `dst < src`.
                    unsafe {
                        std::ptr::copy(base.add(src), base.add(dst), next - src);
                    }
                }
                dst += next - src;
                let len = c as usize + 4;
                debug_assert!(dst + len <= end);
                // SAFETY: `dst + len <= end <= out.capacity()`.
                unsafe {
                    std::ptr::write_bytes(base.add(dst), b, len);
                }
                src = next + 5;
                dst += len;
            }
            if src != dst && src < end {
                // SAFETY: `[src..end]` is initialized and within `[0..end]`; `dst < src`.
                unsafe {
                    std::ptr::copy(base.add(src), base.add(dst), end - src);
                }
            }
            carry = carry.min(end - src);
            *d = dst + (end - src);
            self.dest = *d;
        }
        self.at = *d - carry;
        // SAFETY: `0 <= at <= self.at <= *d <= out.capacity()` and `out[0..*d]` is initialized.
        let committed = unsafe { std::slice::from_raw_parts(out.as_ptr().add(at), self.at - at) };
        self.crc = crc::update_with(self.crc, committed, self.k);
        true
    }
}

/// Evacuate unread `u16` pages from `out[safe_top..n]` (initialized by Phase 1) directly into
/// dead `links` (`&mut [u32]` viewed as bytes). Returns evacuated code count.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn evacuate_u16_raw_uninit(
    next_page: &[u16],
    cur_rem_bytes: &[u8],
    path: &[usize; N],
    cur_idx: usize,
    next_in_cur: u16,
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    n: usize,
    out_ptr: *const u8,
    links: &mut [u32],
) -> usize {
    let dst = edges_as_bytes_mut_uninit(links);
    let mut pos = 0usize;
    if !cur_rem_bytes.is_empty() {
        dst[pos..pos + cur_rem_bytes.len()].copy_from_slice(cur_rem_bytes);
        pos += cur_rem_bytes.len();
    }
    let cur_seg = path[cur_idx];
    let mut p = next_in_cur;
    while p != NONE_PAGE {
        let cnt = if p == seg_tail[cur_seg] {
            usize::from(seg_tail_len[cur_seg])
        } else {
            PAGE_CODES
        };
        let bytes = cnt * 2;
        let base = page_start_u16(n, p);
        // SAFETY: Phase 1 initialized `[base..base + bytes]` inside `out`.
        let src = unsafe { std::slice::from_raw_parts(out_ptr.add(base), bytes) };
        dst[pos..pos + bytes].copy_from_slice(src);
        pos += bytes;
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
            let bytes = cnt * 2;
            let base = page_start_u16(n, q);
            // SAFETY: Phase 1 initialized `[base..base + bytes]` inside `out`.
            let src = unsafe { std::slice::from_raw_parts(out_ptr.add(base), bytes) };
            dst[pos..pos + bytes].copy_from_slice(src);
            pos += bytes;
            q = next_page[usize::from(q)];
        }
    }
    pos / 2
}

/// Evacuated packed-`u16` speller with local 8 KiB settlement on `MaybeUninit<u8>`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_u16_settle_uninit<const FUSED: bool>(
    st: &mut PageSettlementUninit<'_, FUSED>,
    evac_bytes: &[u8],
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
    for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
        let ceiling = st.ceiling(raw_n);
        // SAFETY: `out.len() == 0` and `out[0..d]` is initialized (post-evacuation).
        unsafe {
            ensure_uninit_cap(out, d, ceiling + OUT_SLACK);
        }
        let cnt = chunk.len() / 2;
        if d + cnt * INLINE <= ceiling {
            let mut wi = 0usize;
            while wi < cnt {
                // SAFETY: `d + (cnt - wi) * INLINE <= ceiling < out.capacity()`, `evac_bytes` lives
                // in `links` (disjoint from `out`), and every code is `< widths.len()`.
                let hit = unsafe {
                    spell_codes_until_long(chunk, wi, cnt, out.as_mut_ptr(), d, slots, widths)
                };
                match hit {
                    ChunkHit::Done(new_d) => {
                        d = new_d;
                        break;
                    }
                    ChunkHit::Long { wi: lwi, w, d: ld } => {
                        let value = long_word(&slots[w], long);
                        let end = ld + value.len();
                        if end > ceiling {
                            return None;
                        }
                        // SAFETY: `end <= ceiling < out.capacity()` and `out.len() == 0`.
                        let buf = unsafe { raw_uninit_slice(out, end) };
                        write_long_inline_uninit(buf, ld, value);
                        d = end;
                        wi = lwi + 1;
                        if d + (cnt - wi) * INLINE > ceiling {
                            let buf = unsafe { raw_uninit_slice(out, ceiling + OUT_SLACK) };
                            for pair in chunk[wi * 2..].chunks_exact(2) {
                                if d >= ceiling {
                                    return None;
                                }
                                let cw = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                                let len = widths[cw];
                                if len == LONG {
                                    let val = long_word(&slots[cw], long);
                                    if d + val.len() > ceiling {
                                        return None;
                                    }
                                    write_long_inline_uninit(buf, d, val);
                                    d += val.len();
                                } else {
                                    let l = usize::from(len);
                                    if d + l > ceiling {
                                        return None;
                                    }
                                    write_slot16_uninit(buf, d, &slots[cw]);
                                    d += l;
                                }
                            }
                            break;
                        }
                    }
                }
            }
        } else {
            // SAFETY: `out.capacity() >= ceiling + OUT_SLACK` and `out.len() == 0`.
            let buf = unsafe { raw_uninit_slice(out, ceiling + OUT_SLACK) };
            for pair in chunk.chunks_exact(2) {
                if d >= ceiling {
                    return None;
                }
                let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                let len = widths[w];
                if len == LONG {
                    let value = long_word(&slots[w], long);
                    if d + value.len() > ceiling {
                        return None;
                    }
                    write_long_inline_uninit(buf, d, value);
                    d += value.len();
                } else {
                    let l = usize::from(len);
                    if d + l > ceiling {
                        return None;
                    }
                    write_slot16_uninit(buf, d, &slots[w]);
                    d += l;
                }
            }
        }
        if !st.page(out, &mut d, None, raw_n) {
            return None;
        }
    }
    st.complete(out, d, raw_n)
}

/// `#3577` direct-page hoisted 2x `u16` tour + 8 KiB fused CLMUL/RLE1 settlement operating
/// directly on `MaybeUninit<u8>` (`out.len() == 0`), eliminating all pre-output zero-fill.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_walk_u16_settle_uninit<const FUSED: bool>(
    next_page: &mut Vec<u16>,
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
    let max_pages = m / PAGE_CODES + N + 2;
    if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
        return SettleOutcome::NotApplied;
    }
    let need = n + OUT_SLACK;
    out.clear();
    if out.capacity() < need {
        out.reserve(need);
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

    let mask = (1u32 << bits) - 1;
    debug_assert!(links.iter().all(|&e| ((e & mask) as usize) < m));
    debug_assert!(initial.iter().all(|&e| ((e & mask) as usize) < m));

    let phase1_res = {
        // SAFETY: `out.capacity() >= need` and `out.len() == 0`.
        let buf = unsafe { raw_uninit_slice(out, need) };
        let links_ptr = links.as_ptr();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|j| j);
        let mut state: [u32; LANES] = std::array::from_fn(|j| initial[j]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0usize;
        let mut taken = 0usize;
        let mut num_pages = 0usize;
        let mut ok = true;

        'phase1: while complete < N {
            #[allow(clippy::needless_range_loop)]
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let idx = (x & mask) as usize;
                    debug_assert!(idx < m);
                    // SAFETY: `Kernel::finish` wired all `m` entries of `links` with target ranks
                    // in `0..m`, and anchor sentinels carry target `a < m`.
                    state[lane] = unsafe { *links_ptr.add(idx) };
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
                let base = page_start_u16(n, tpage) + tlen * 2;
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
        if ok && taken == m {
            trace_cycle(&follower).map(|path| (path, num_pages))
        } else {
            None
        }
    };

    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }
    let Some((path, num_pages)) = phase1_res else {
        return SettleOutcome::NotApplied;
    };

    let safe_top = n - num_pages * U16_PAGE_BYTES;
    let mut st = PageSettlementUninit::<FUSED>::new(k, rle_runs);
    let mut d = 0usize;

    for (idx, &seg) in path.iter().enumerate() {
        let mut p = seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[seg] {
                usize::from(seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let next_p = next_page[usize::from(p)];
            let base = page_start_u16(n, p);
            if d + cnt * INLINE > safe_top {
                // SAFETY: Phase 1 initialized `[base..base + cnt * 2]` inside `out`.
                let cur_rem = unsafe {
                    std::slice::from_raw_parts(out.as_ptr().add(base), cnt * 2)
                };
                let evac_codes = evacuate_u16_raw_uninit(
                    next_page,
                    cur_rem,
                    &path,
                    idx,
                    next_p,
                    &seg_head,
                    &seg_tail,
                    &seg_tail_len,
                    n,
                    out.as_ptr(),
                    links,
                );
                return match spell_evac_u16_settle_uninit(
                    &mut st,
                    &edges_as_bytes_mut_uninit(links)[..evac_codes * 2],
                    d,
                    slots,
                    widths,
                    long,
                    n,
                    out,
                ) {
                    Some(crc) => SettleOutcome::Finished(crc),
                    None => SettleOutcome::RetryFromRuns,
                };
            }
            let mut wi = 0usize;
            while wi < cnt {
                // SAFETY: `raw_uninit_slice(out, n + OUT_SLACK).split_at_mut(safe_top)` yields
                // strictly disjoint `head` (`[0..safe_top)`) and `tail` (`[safe_top..n + OUT_SLACK)`),
                // `d + (cnt - wi) * INLINE <= safe_top`, `[base..base + cnt * 2]` (`base >= safe_top`)
                // was initialized by Phase 1, and every code `< widths.len()`.
                let hit = unsafe {
                    let (head, tail) = raw_uninit_slice(out, n + OUT_SLACK).split_at_mut(safe_top);
                    let page_bytes = std::slice::from_raw_parts(
                        tail.as_ptr().add(base - safe_top).cast::<u8>(),
                        cnt * 2,
                    );
                    spell_codes_until_long(
                        page_bytes,
                        wi,
                        cnt,
                        head.as_mut_ptr().cast::<u8>(),
                        d,
                        slots,
                        widths,
                    )
                };
                match hit {
                    ChunkHit::Done(new_d) => {
                        d = new_d;
                        break;
                    }
                    ChunkHit::Long { wi: lwi, w, d: ld } => {
                        let value = long_word(&slots[w], long);
                        let end = ld + value.len();
                        let ceiling = st.ceiling(n);
                        if end > ceiling {
                            return SettleOutcome::RetryFromRuns;
                        }
                        if end + (cnt - lwi - 1) * INLINE > safe_top {
                            // SAFETY: Phase 1 initialized `[base + (lwi + 1)*2 .. base + cnt*2]`.
                            let cur_rem = unsafe {
                                std::slice::from_raw_parts(
                                    out.as_ptr().add(base + (lwi + 1) * 2),
                                    (cnt - lwi - 1) * 2,
                                )
                            };
                            let evac_codes = evacuate_u16_raw_uninit(
                                next_page,
                                cur_rem,
                                &path,
                                idx,
                                next_p,
                                &seg_head,
                                &seg_tail,
                                &seg_tail_len,
                                n,
                                out.as_ptr(),
                                links,
                            );
                            // SAFETY: Post-evacuation, `out[0..ld]` is 100% initialized, `out.len() == 0`.
                            unsafe {
                                ensure_uninit_cap(out, ld, end + OUT_SLACK);
                                let buf = raw_uninit_slice(out, end);
                                write_long_inline_uninit(buf, ld, value);
                            }
                            return match spell_evac_u16_settle_uninit(
                                &mut st,
                                &edges_as_bytes_mut_uninit(links)[..evac_codes * 2],
                                end,
                                slots,
                                widths,
                                long,
                                n,
                                out,
                            ) {
                                Some(crc) => SettleOutcome::Finished(crc),
                                None => SettleOutcome::RetryFromRuns,
                            };
                        }
                        // SAFETY: `end <= safe_top < out.capacity()`, `out.len() == 0`.
                        unsafe {
                            let buf = raw_uninit_slice(out, end);
                            write_long_inline_uninit(buf, ld, value);
                        }
                        d = end;
                        wi = lwi + 1;
                    }
                }
            }
            if !st.page(out, &mut d, Some(safe_top), n) {
                return SettleOutcome::RetryFromRuns;
            }
            p = next_p;
        }
    }

    match st.complete(out, d, n) {
        Some(crc) => SettleOutcome::Finished(crc),
        None => SettleOutcome::RetryFromRuns,
    }
}

