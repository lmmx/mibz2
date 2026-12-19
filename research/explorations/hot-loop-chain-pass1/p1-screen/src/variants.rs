//! Pass-1 variants. Each is the verbatim driver (`construct_first_slot8`) with a different
//! AVX2 batch kernel, selected by the const `V` bit set below (folded at compile time):
//!
//! - `TBL`: keep `set1(m) + iota` live in a ymm register and advance it by a 32-byte increment
//!   row `INC[w]` (one fused load+add) instead of `vmovd` + `vpbroadcastw` + `vpaddw` per record.
//! - `BYT`: decode a record with two byte loads (`w` = low byte, `a` = high byte) instead of one
//!   16-bit load and `movzx`/`mov`/`shr`.
//! - `INL`: the thick run (`w > 16`, 5% of iterations) handled inside the loop: 127-merge,
//!   `thin_of`, `push_strip`; only the run holding the marked row is outlined (`#[cold]`), so the
//!   common thick path makes no call, saves no argument registers and runs no `vzeroupper`.
//! - `UN2`: two records per iteration from one 32-bit load when both are thin.
//! - `HINT`: `std::hint::cold_path()` on the inline thick branch (register allocation biased to
//!   keep the thin path's loop invariants in registers).
//! - `SLOW`: the same hint on the `push_slow` branch.
//! - `DLT`: carry `d = pos - m` (rows in thick runs so far) instead of `pos`: a thin record
//!   updates only `m`.
//! - `S16`: diagnostic only: a 16-byte store when `w <= 8` (not byte-exact in the guard zone).
use crate::verbatim::outq::{OutQMeta, Slot8, CHUNK, EPOCH, STRIDE};
use crate::verbatim::{Cap, First, StripState, LIMIT};
use crate::{Arm, Block, Scratch};

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64 as arch;

const TBL: u32 = 1;
const BYT: u32 = 2;
const INL: u32 = 4;
const UN2: u32 = 8;
const S16: u32 = 16;
const HINT: u32 = 32;
const SLOW: u32 = 64;
const DLT: u32 = 128;

#[repr(C, align(32))]
struct Inc([[i16; 16]; 17]);
static INC: Inc = Inc({
    let mut t = [[0i16; 16]; 17];
    let mut w = 0;
    while w < 17 {
        let mut j = 0;
        while j < 16 {
            t[w][j] = w as i16;
            j += 1;
        }
        w += 1;
    }
    t
});

/// `take_thick`'s marked-run branch (the run holds `p`), after the merge: outlined and cold
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn thick_marked(
    width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_, { CHUNK }, { STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    pos: u32,
) -> u32 {
    let thin_a = meta.thin_of(slots, a);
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
    m
}

/// # Safety
/// As `process_chunk_slot8_avx2` (B5): AVX2 verified, `2 * STRIDE <= out.len() <= u32::MAX - 64`,
/// and `OutQMeta`'s slot invariant; `BYT` additionally reads `records` as bytes (`u16` is two
/// initialised bytes, little-endian on x86-64) within `i < slice.len()`.
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn chunk<const V: u32, const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_, { CHUNK }, { STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let slice = &records[..end_i.min(records.len())];
    let bytes = std::slice::from_raw_parts(slice.as_ptr() as *const u8, slice.len() * 2);
    let mut base = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
    // DLT: rows so far = thin rows `m` + thick rows `d`; only a thick run changes `d`
    let mut d = pos.wrapping_sub(m);
    macro_rules! pos {
        () => {
            if V & DLT != 0 {
                m.wrapping_add(d)
            } else {
                pos
            }
        };
    }
    macro_rules! thin {
        ($w:expr, $a:expr) => {{
            let w: u32 = $w;
            let a: usize = $a;
            if !NO_MARK && p.wrapping_sub(pos!()) < w {
                st.mark = m + (p - pos!());
                st.mark_byte = a as u8;
            }
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                let v = if V & TBL != 0 {
                    base
                } else {
                    arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota)
                };
                if V & S16 != 0 && w <= 8 {
                    arch::_mm_storeu_si128(
                        out.as_mut_ptr().add(cur) as *mut arch::__m128i,
                        arch::_mm256_castsi256_si128(v),
                    );
                } else {
                    arch::_mm256_storeu_si256(out.as_mut_ptr().add(cur) as *mut arch::__m256i, v);
                }
                slots[a].cur = next_cur;
            } else {
                if V & SLOW != 0 {
                    std::hint::cold_path();
                }
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            if V & DLT == 0 {
                pos += w;
            }
            if V & TBL != 0 {
                base = arch::_mm256_add_epi16(
                    base,
                    arch::_mm256_load_si256(INC.0.get_unchecked(w as usize).as_ptr() as *const arch::__m256i),
                );
            }
        }};
    }
    while i < slice.len() {
        if V & UN2 != 0 && i + 1 < slice.len() {
            let two = u32::from(*slice.get_unchecked(i)) | (u32::from(*slice.get_unchecked(i + 1)) << 16);
            // both thin: neither low byte above 16
            if (two & 0x00FF) <= LIMIT && ((two >> 16) & 0xFF) <= LIMIT {
                i += 2;
                thin!(two & 0xFF, ((two >> 8) & 0xFF) as usize);
                thin!((two >> 16) & 0xFF, (two >> 24) as usize);
                continue;
            }
        }
        let (w, a, rec) = if V & BYT != 0 {
            let w = u32::from(*bytes.get_unchecked(2 * i));
            let a = usize::from(*bytes.get_unchecked(2 * i + 1));
            (w, a, 0u16)
        } else {
            let rec = *slice.get_unchecked(i);
            (u32::from(rec & 0xFF), usize::from(rec >> 8), rec)
        };
        i += 1;
        if w <= LIMIT {
            thin!(w, a);
        } else if V & INL != 0 {
            if V & HINT != 0 {
                std::hint::cold_path();
            }
            let mut width = w;
            if width == 127 {
                let c_hi = (a as u16) << 8;
                while i < records.len() && (records[i] & 0xFF00) == c_hi {
                    width += u32::from(records[i] & 0xFF);
                    i += 1;
                    st.merged += 1;
                }
            }
            let pos0 = pos!();
            if p.wrapping_sub(pos0) >= width {
                let thin_a = meta.thin_of(slots, a);
                st.push_strip(a as u8, pos0, width, thin_a);
            } else {
                m = thick_marked(width, a, p, out, slots, meta, st, m, pos0);
                base = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
            }
            if V & DLT != 0 {
                d = (pos0 + width).wrapping_sub(m);
            } else {
                pos += width;
            }
        } else {
            let rec = if V & BYT != 0 { (a as u16) << 8 | w as u16 } else { rec };
            let pos0 = pos!();
            (i, m, pos) =
                crate::verbatim::take_thick(records, i, rec, w, a, p, out, slots, meta, st, m, pos0);
            d = pos.wrapping_sub(m);
            if V & TBL != 0 {
                base = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
            }
        }
    }
    (i, m, pos!())
}

/// The verbatim `construct_first_slot8` driver with kernel `chunk::<V>`
fn drive<const V: u32>(b: &Block, s: &mut Scratch) -> (First, usize, crate::verbatim::outq::Heads, bool) {
    const BATCH: usize = 256;
    let records = &b.records[..];
    let p = b.p;
    let cap = Cap { m: b.cap_m, strips: b.cap_strips };
    let out = &mut s.out[..];
    let mut slots = [Slot8::default(); 256];
    let mut meta = OutQMeta::<{ CHUNK }, { STRIDE }>::new(out.len(), &mut s.spill, cap.m);
    let mut st = StripState {
        edges: &mut s.edges,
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
    assert!(out.len() >= 2 * STRIDE && out.len() <= (u32::MAX - 64) as usize);
    while i < total_recs {
        let end_i = (i + BATCH).min(total_recs);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = (m & (EPOCH - 1)) + chunk_recs * LIMIT < EPOCH;
        // SAFETY: avx2 detected by the caller (main asserts it); length checked above
        (i, m, pos) = unsafe {
            match (no_mark, no_epoch) {
                (true, true) => chunk::<V, true, true>(records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos),
                (true, false) => chunk::<V, true, false>(records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos),
                (false, true) => chunk::<V, false, true>(records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos),
                (false, false) => chunk::<V, false, false>(records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos),
            }
        };
    }
    let thin = meta.all_thin(&slots);
    let heads = meta.heads();
    let over = meta.over();
    let f = First {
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

pub static ARMS: &[(&str, Arm)] = &[
    ("C", drive::<0>),
    ("V1", drive::<TBL>),
    ("V2", drive::<{ TBL | BYT }>),
    ("V3", drive::<INL>),
    ("V4", drive::<{ TBL | BYT | INL }>),
    ("V5", drive::<{ TBL | INL }>),
    ("V6", drive::<{ TBL | INL | UN2 }>),
    ("D16", drive::<{ TBL | INL | S16 }>),
    ("V7", drive::<{ INL | HINT }>),
    ("V8", drive::<{ TBL | BYT | INL | HINT }>),
    ("V9", drive::<{ INL | HINT | SLOW }>),
    ("V10", drive::<{ TBL | BYT | INL | HINT | SLOW }>),
    ("V11", drive::<{ INL | DLT }>),
    ("V12", drive::<{ TBL | BYT | INL | DLT }>),
    ("V13", drive::<{ DLT }>),
];

/// `PTR` kernels: the batch's loop state in six register arguments (no stack-passed argument),
/// records walked by pointer (no base register), the rest in `Ctx`; `INL` + `DLT` semantics.
pub struct Ctx<'r, 'm, 's, 'e> {
    records: &'r [u16],
    p: u32,
    d: u32,
    out_len: usize,
    meta: &'m mut OutQMeta<'s, { CHUNK }, { STRIDE }>,
    st: &'m mut StripState<'e>,
}

/// # Safety
/// As `chunk` (B5): AVX2; `out` points to `ctx.out_len` bytes with `2 * STRIDE <= out_len <=
/// u32::MAX - 64`; `slots` the 256 slots with `OutQMeta`'s invariant; `q <= qe` within
/// `ctx.records`.
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn chunk_p<const V: u32, const NO_MARK: bool, const NO_EPOCH: bool>(
    ctx: &mut Ctx<'_, '_, '_, '_>,
    mut q: *const u16,
    qe: *const u16,
    out: *mut u8,
    slots: *mut [Slot8; 256],
    mut m: u32,
) -> (*const u16, u32) {
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let rend = ctx.records.as_ptr().add(ctx.records.len());
    let p = ctx.p;
    let mut d = ctx.d;
    let mut base = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
    while q < qe {
        let (w, a) = if V & BYT != 0 {
            (u32::from(*(q as *const u8)), usize::from(*(q as *const u8).add(1)))
        } else {
            let rec = *q;
            (u32::from(rec & 0xFF), usize::from(rec >> 8))
        };
        q = q.add(1);
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(m.wrapping_add(d)) < w {
                ctx.st.mark = m + (p - m.wrapping_add(d));
                ctx.st.mark_byte = a as u8;
            }
            let sp = (slots as *mut Slot8).add(a);
            let s = *sp;
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
            if next_cur <= s.end && epoch_ok {
                let v = if V & TBL != 0 {
                    base
                } else {
                    arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota)
                };
                arch::_mm256_storeu_si256(out.add(s.cur as usize) as *mut arch::__m256i, v);
                (*sp).cur = next_cur;
            } else {
                let o = std::slice::from_raw_parts_mut(out, ctx.out_len);
                ctx.meta.push_slow(o, &mut *slots, a, m, w);
            }
            m += w;
            if V & TBL != 0 {
                base = arch::_mm256_add_epi16(
                    base,
                    arch::_mm256_load_si256(INC.0.get_unchecked(w as usize).as_ptr() as *const arch::__m256i),
                );
            }
        } else {
            let mut width = w;
            if width == 127 {
                let c_hi = (a as u16) << 8;
                while q < rend && (*q & 0xFF00) == c_hi {
                    width += u32::from(*q & 0xFF);
                    q = q.add(1);
                    ctx.st.merged += 1;
                }
            }
            let pos0 = m.wrapping_add(d);
            if p.wrapping_sub(pos0) >= width {
                let thin_a = ctx.meta.thin_of(&*slots, a);
                ctx.st.push_strip(a as u8, pos0, width, thin_a);
            } else {
                let o = std::slice::from_raw_parts_mut(out, ctx.out_len);
                m = thick_marked(width, a, p, o, &mut *slots, ctx.meta, ctx.st, m, pos0);
                base = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
            }
            d = (pos0 + width).wrapping_sub(m);
        }
    }
    ctx.d = d;
    (q, m)
}

fn drive_p<const V: u32>(b: &Block, s: &mut Scratch) -> (First, usize, crate::verbatim::outq::Heads, bool) {
    const BATCH: usize = 256;
    let records = &b.records[..];
    let p = b.p;
    let cap = Cap { m: b.cap_m, strips: b.cap_strips };
    let out = &mut s.out[..];
    let mut slots = [Slot8::default(); 256];
    let mut meta = OutQMeta::<{ CHUNK }, { STRIDE }>::new(out.len(), &mut s.spill, cap.m);
    let mut st = StripState {
        edges: &mut s.edges,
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
    assert!(out.len() >= 2 * STRIDE && out.len() <= (u32::MAX - 64) as usize);
    let out_len = out.len();
    let out_ptr = out.as_mut_ptr();
    {
        let mut ctx = Ctx { records, p, d: 0, out_len, meta: &mut meta, st: &mut st };
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
            let no_epoch = (m & (EPOCH - 1)) + chunk_recs * LIMIT < EPOCH;
            ctx.d = pos - m;
            let base = records.as_ptr();
            // SAFETY: avx2 detected by the caller; bounds as asserted; `i <= end_i <= len`
            let (q, m2) = unsafe {
                let (q0, qe) = (base.add(i), base.add(end_i));
                let sl = &mut slots as *mut [Slot8; 256];
                match (no_mark, no_epoch) {
                    (true, true) => chunk_p::<V, true, true>(&mut ctx, q0, qe, out_ptr, sl, m),
                    (true, false) => chunk_p::<V, true, false>(&mut ctx, q0, qe, out_ptr, sl, m),
                    (false, true) => chunk_p::<V, false, true>(&mut ctx, q0, qe, out_ptr, sl, m),
                    (false, false) => chunk_p::<V, false, false>(&mut ctx, q0, qe, out_ptr, sl, m),
                }
            };
            i = unsafe { q.offset_from(base) } as usize;
            m = m2;
            pos = m + ctx.d;
        }
    }
    let thin = meta.all_thin(&slots);
    let heads = meta.heads();
    let over = meta.over();
    let f = First {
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

pub static ARMS_P: &[(&str, Arm)] = &[
    ("V14", drive_p::<0>),
    ("V15", drive_p::<{ TBL | BYT }>),
    ("V16", drive_p::<{ TBL }>),
];
