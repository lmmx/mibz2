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
