//! Anneal verification target extracted from `src/open/endpoint/out_scratch_flat.rs` (PR #3724).
//!
//! Faithful `#![no_std]` extraction of `NarrowArena`, the inline 16-byte tape join, and the
//! exit-flush / step transitions of `FlatSliceElim::<Narrow>::eliminate_narrow`, isolating the
//! unsafe raw-pointer operations from the three constructs `cargo-anneal 0.2.0-alpha.19`
//! refuses fail-closed on the full `mibz2` crate:
//! 1. Crate-wide `std::any::TypeId::of` CTFE ambient-intrinsic refusal from `std` linkage.
//! 2. `&mut FlatSliceElim<'a, 'b, Narrow>` and `&mut FlatSlice<'b>` (`&mut StructWithRef`)
//!    being outside Profile v2 and experimental Profile v3 type fragments (and Profile v2's
//!    no-mix rule forbidding `&mut [T]` + `*mut T` / `as_mut_ptr` / `from_raw_parts_mut`).
//! 3. `u32::from(u16)` (`core::convert::From<u16> for u32`) being an unsupported core call
//!    (replaced with `as u32`, identical MIR `CastKind::IntToInt`).

#![no_std]

pub const INLINE: usize = 16;
pub const NARROW_NODES: usize = 1 << 16;
pub const FLAT_SPACE: usize = 1 << 19;
pub const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;

/// The `Narrow` arena behind a raw pointer (verbatim from `out_scratch_flat.rs`, with
/// `u32::from` replaced by `as u32` in `prev` and `next` for Anneal capture).
///
/// Type invariant (formalised as `Spec.NarrowArenaInv` in `proof/Spec.lean`):
/// - `1 <= nodes <= NARROW_NODES` (65,536);
/// - `self.0` points to a live, mutable, 4-byte-aligned allocation with at least
///   `16 * nodes` initialized bytes (`4 * nodes` `u32` words);
/// - every `u16` link half (`prev` and `next`, sides 0 and 1) of every node `0 <= id < nodes`
///   decodes to a node index `< nodes` (Invariant I, arena);
/// - every node's word (`lane 3`) satisfies `(word & FLAT_MASK) <= limit` (Invariant I, tape).
#[derive(Clone, Copy)]
pub struct NarrowArena(pub *mut u32);

impl NarrowArena {
    #[inline(always)]
    pub unsafe fn half(self, id: u32, side: usize, high: usize) -> *mut u16 {
        (self.0.add(id as usize * 4 + side) as *mut u16).add(high)
    }

    #[inline(always)]
    pub unsafe fn prev(self, id: u32, side: usize) -> u32 {
        *self.half(id, side, 0) as u32
    }

    #[inline(always)]
    pub unsafe fn next(self, id: u32, side: usize) -> u32 {
        *self.half(id, side, 1) as u32
    }

    #[inline(always)]
    pub unsafe fn set_prev(self, id: u32, side: usize, to: u32) {
        *self.half(id, side, 0) = to as u16;
    }

    #[inline(always)]
    pub unsafe fn set_next(self, id: u32, side: usize, to: u32) {
        *self.half(id, side, 1) = to as u16;
    }

    #[inline(always)]
    pub unsafe fn width(self, id: u32) -> u32 {
        *self.0.add(id as usize * 4 + 2)
    }

    #[inline(always)]
    pub unsafe fn set_width(self, id: u32, w: u32) {
        *self.0.add(id as usize * 4 + 2) = w;
    }

    #[inline(always)]
    pub unsafe fn word(self, id: u32) -> u32 {
        *self.0.add(id as usize * 4 + 3)
    }

    #[inline(always)]
    pub unsafe fn set_word(self, id: u32, w: u32) {
        *self.0.add(id as usize * 4 + 3) = w;
    }
}

/// The inline 16-byte tape join of `eliminate_narrow` (lines 1038-1051 of
/// `src/open/endpoint/out_scratch_flat.rs`): reads 16 unaligned bytes from `pa` and `pb`,
/// writes 16 unaligned bytes at `p = stop` and `p + m`, and returns `(joined_word, new_stop)`.
///
/// Precondition (`Spec.inlineJoinSafety`):
/// - `v` satisfies `TapeInv` (`limit <= FLAT_SPACE`, `stop <= limit`, `limit + 32 <= len`,
///   all `len` bytes initialized and provenance-free);
/// - `m = (wx >> 19) <= INLINE`, `n = (wy >> 19) <= INLINE`, `stop + m + n <= limit`;
/// - `pa = (wx & FLAT_MASK) <= limit`, `pb = (wy & FLAT_MASK) <= limit`.
#[inline(always)]
pub unsafe fn inline_join(
    v: *mut u8,
    stop: usize,
    wx: u32,
    wy: u32,
) -> (u32, usize) {
    let m = (wx >> 19) as usize;
    let n = (wy >> 19) as usize;
    let p = stop;
    let end = p + m + n;
    let pa = (wx & FLAT_MASK) as usize;
    let pb = (wy & FLAT_MASK) as usize;
    let u = core::ptr::read_unaligned(v.add(pa) as *const [u8; INLINE]);
    let t = core::ptr::read_unaligned(v.add(pb) as *const [u8; INLINE]);
    core::ptr::write_unaligned(v.add(p) as *mut [u8; INLINE], u);
    core::ptr::write_unaligned(v.add(p + m) as *mut [u8; INLINE], t);
    ((((m + n) as u32) << 19) | (p as u32), end)
}

/// The sentinel tail-link and surviving-width flush at exit of `eliminate_narrow`
/// (lines 1133-1142 of `src/open/endpoint/out_scratch_flat.rs`).
#[inline(always)]
pub unsafe fn flush_exit(a: NarrowArena, x: u32, y: u32, aw: u32, bw: u32) {
    a.set_prev(0, 0, x);
    a.set_prev(0, 1, y);
    if x != 0 {
        a.set_width(x, aw);
    }
    if y != 0 {
        a.set_width(y, bw);
    }
}

pub const FLAT_ESC: usize = 8191;

/// Raw-pointer extraction of `put_cold` + `FlatSlice::put`
/// (`src/open/endpoint/out_scratch_flat.rs:64-113, 1221-1240`): joins two non-zero tape words
/// `wx` and `wy` when either exceeds `INLINE` bytes or `stop + m + n > limit`, handling the
/// `FLAT_ESC` 4-byte length prefix and `core::ptr::copy` byte transfers without
/// `&mut FlatSlice` or `slice::from_raw_parts_mut`.
#[inline(always)]
pub unsafe fn put_cold_raw(
    v: *mut u8,
    limit: usize,
    stop: usize,
    wx: u32,
    wy: u32,
) -> (u32, usize, bool) {
    let pa = (wx & FLAT_MASK) as usize;
    let mut m = (wx >> 19) as usize;
    if m >= FLAT_ESC {
        m = core::ptr::read_unaligned(v.add(pa - 4) as *const u32) as usize;
    }
    let pb = (wy & FLAT_MASK) as usize;
    let mut n = (wy >> 19) as usize;
    if n >= FLAT_ESC {
        n = core::ptr::read_unaligned(v.add(pb - 4) as *const u32) as usize;
    }
    let total = m + n;
    let prefix: usize = if total >= FLAT_ESC { 4 } else { 0 };
    let new_stop = stop + total + prefix;
    if new_stop > limit {
        return (0, stop, true);
    }
    let p = stop + prefix;
    if prefix != 0 {
        core::ptr::write_unaligned(v.add(p - 4) as *mut u32, total as u32);
    }
    core::ptr::copy(v.add(pa), v.add(p), m);
    core::ptr::copy(v.add(pb), v.add(p + m), n);
    let len_bits = if total < FLAT_ESC { total } else { FLAT_ESC };
    ((((len_bits as u32) << 19) | (p as u32)), new_stop, false)
}

/// Tape word join from `eliminate_narrow` (`src/open/endpoint/out_scratch_flat.rs:1032-1057`):
/// dispatches empty words, the `m <= INLINE && n <= INLINE && end <= limit` inline fast path
/// (calling `inline_join`), and the cold path (calling `put_cold_raw`).
#[inline(always)]
pub unsafe fn join_word(
    v: *mut u8,
    limit: usize,
    stop: usize,
    wx: u32,
    wy: u32,
) -> (u32, usize, bool) {
    if wx == 0 {
        (wy, stop, false)
    } else if wy == 0 {
        (wx, stop, false)
    } else {
        let m = (wx >> 19) as usize;
        let n = (wy >> 19) as usize;
        let p = stop;
        let end = p + m + n;
        if m <= INLINE && n <= INLINE && end <= limit {
            let (word, new_stop) = inline_join(v, p, wx, wy);
            (word, new_stop, false)
        } else {
            put_cold_raw(v, limit, stop, wx, wy)
        }
    }
}

/// Branch `x == y` of `eliminate_narrow` (`out_scratch_flat.rs:1019-1029`).
#[inline(always)]
pub unsafe fn step_same_node(a: NarrowArena, x: u32) -> (u32, u32, u32, u32, u32, u32) {
    let px = a.prev(x, 0);
    let py = a.prev(x, 1);
    a.set_next(px, 0, 0);
    a.set_next(py, 1, 0);
    let aw = a.width(px);
    let bw = a.width(py);
    let wx = a.word(px);
    let wy = a.word(py);
    (px, py, aw, bw, wx, wy)
}

/// Branch `aw < bw` of `eliminate_narrow` (`out_scratch_flat.rs:1058-1079`).
#[inline(always)]
pub unsafe fn step_aw_lt_bw(
    a: NarrowArena,
    x: u32,
    y: u32,
    aw: u32,
    bw: u32,
    word: u32,
) -> (u32, u32, u32, u32) {
    let px = a.prev(x, 0);
    a.set_next(px, 0, 0);
    let ny = a.next(y, 0);
    a.set_prev(x, 0, y);
    a.set_next(x, 0, ny);
    a.set_next(y, 0, x);
    if ny != 0 {
        a.set_prev(ny, 0, x);
    }
    a.set_width(x, aw);
    a.set_word(x, word);
    let new_bw = bw - aw;
    if ny == 0 {
        (x, aw, new_bw, word)
    } else {
        let new_aw = a.width(px);
        let new_wx = a.word(px);
        (px, new_aw, new_bw, new_wx)
    }
}

/// Branch `aw > bw` of `eliminate_narrow` (`out_scratch_flat.rs:1080-1100`).
#[inline(always)]
pub unsafe fn step_aw_gt_bw(
    a: NarrowArena,
    x: u32,
    y: u32,
    aw: u32,
    bw: u32,
    word: u32,
) -> (u32, u32, u32, u32) {
    let py = a.prev(y, 1);
    a.set_next(py, 1, 0);
    let nx = a.next(x, 1);
    a.set_prev(y, 1, x);
    a.set_next(y, 1, nx);
    a.set_next(x, 1, y);
    if nx != 0 {
        a.set_prev(nx, 1, y);
    }
    a.set_width(y, bw);
    a.set_word(y, word);
    let new_aw = aw - bw;
    if nx == 0 {
        (y, new_aw, bw, word)
    } else {
        let new_bw = a.width(py);
        let new_wy = a.word(py);
        (py, new_aw, new_bw, new_wy)
    }
}

/// Branch `aw == bw` of `eliminate_narrow` (`out_scratch_flat.rs:1101-1131`).
#[inline(always)]
pub unsafe fn step_aw_eq_bw(
    a: NarrowArena,
    x: u32,
    y: u32,
    aw: u32,
    word: u32,
) -> (u32, u32, u32, u32, u32, u32) {
    let px = a.prev(x, 0);
    a.set_next(px, 0, 0);
    let py0 = a.prev(y, 0);
    let ny0 = a.next(y, 0);
    a.set_prev(x, 0, py0);
    a.set_next(x, 0, ny0);
    a.set_next(py0, 0, x);
    if ny0 != 0 {
        a.set_prev(ny0, 0, x);
    }
    let py1 = a.prev(y, 1);
    a.set_next(py1, 1, 0);
    a.set_width(x, aw);
    a.set_word(x, word);
    let (new_x, new_aw, new_wx) = if ny0 == 0 {
        (x, aw, word)
    } else {
        (px, a.width(px), a.word(px))
    };
    let new_bw = a.width(py1);
    let new_wy = a.word(py1);
    (new_x, py1, new_aw, new_bw, new_wx, new_wy)
}

/// Raw-pointer extraction of `FlatSliceElim::<Narrow>::eliminate_narrow`
/// (`src/open/endpoint/out_scratch_flat.rs:993-1149`): runs the register-resident elimination
/// loop on disjoint arena `a` and tape `v` with one shared `limit`, dispatches `join_word`
/// (inline 16-byte fast path + `put_cold_raw`), flushes exit state via `flush_exit`, and
/// keeps the post-loop `step_out_of_range` panic check (proved unreachable under the
/// list-width invariant).
pub unsafe fn eliminate_narrow_raw(
    a: NarrowArena,
    v: *mut u8,
    limit: usize,
    mut stop: usize,
    mut failed: bool,
    mut left: u32,
    mut taken: usize,
) -> (usize, bool, u32, usize) {
    let mut x = a.prev(0, 0);
    let mut y = a.prev(0, 1);
    let mut aw = a.width(x);
    let mut bw = a.width(y);
    let mut wx = a.word(x);
    let mut wy = a.word(y);
    while left != 0 && !failed {
        let w = if aw < bw { aw } else { bw };
        if w.wrapping_sub(1) >= left {
            break;
        }
        left -= w;
        taken += 1;
        if x == y {
            let (nx, ny, naw, nbw, nwx, nwy) = step_same_node(a, x);
            x = nx;
            y = ny;
            aw = naw;
            bw = nbw;
            wx = nwx;
            wy = nwy;
            continue;
        }
        let (word, new_stop, new_failed) = join_word(v, limit, stop, wx, wy);
        stop = new_stop;
        failed = new_failed;
        if aw < bw {
            let (nx, naw, nbw, nwx) = step_aw_lt_bw(a, x, y, aw, bw, word);
            x = nx;
            aw = naw;
            bw = nbw;
            wx = nwx;
        } else if aw > bw {
            let (ny, naw, nbw, nwy) = step_aw_gt_bw(a, x, y, aw, bw, word);
            y = ny;
            aw = naw;
            bw = nbw;
            wy = nwy;
        } else {
            let (nx, ny, naw, nbw, nwx, nwy) = step_aw_eq_bw(a, x, y, aw, word);
            x = nx;
            y = ny;
            aw = naw;
            bw = nbw;
            wx = nwx;
            wy = nwy;
        }
    }
    flush_exit(a, x, y, aw, bw);
    if left != 0 && !failed {
        panic!("assertion failed: w > 0 && w <= left");
    }
    (stop, failed, left, taken)
}
