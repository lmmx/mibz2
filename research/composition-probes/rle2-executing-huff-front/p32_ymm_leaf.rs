#![deny(unsafe_op_in_unsafe_fn)]
//! Zero-spill leaf `P32_YMM_LEAF` (256-bit YMM `PAIR32` transformation-monoid collective MTF)
//! + 2-lane interleaved `u8` Huffman (`huff2l_u8`) composition.
//!
//! Isolates the per-word `PAIR32_YMM` hot loop into a tiny `#[inline(never)]` leaf function
//! with `#[cold] #[inline(never)]` long-run emission so LLVM allocates all hot state
//! (`spw`, `after`, `pair_base`, `out`, `cnt`, `w`, `tz`, `fv`, `sign256`) strictly in registers
//! with ZERO hot-loop stack spills, ZERO `vzeroupper`, and zero-shift `c1` `u16` record packing.

use crate::bits::Bits;
use crate::block::{self, CompactSymbols, ScanScratch, SymBuf};
use crate::runs::{Runs, STEPS};
use crate::{ErrorKind, Kernels};

const CAP: u64 = 127;

#[cfg(target_arch = "x86_64")]
#[repr(C, align(32))]
#[derive(Clone, Copy)]
struct PairStep {
    p0: [u8; 16],
    p1: [u8; 16],
}

#[cfg(target_arch = "x86_64")]
const fn build_pair32_ymm() -> [PairStep; 1057] {
    let mut tab = [PairStep {
        p0: [0; 16],
        p1: [0; 16],
    }; 1057];
    let mut s1 = 2usize;
    while s1 <= 32 {
        let mut s2 = 2usize;
        while s2 <= 32 {
            let mut arr = [0u8; 32];
            let mut i = 0usize;
            while i < 32 {
                arr[i] = i as u8;
                i += 1;
            }
            let k1 = s1 - 1;
            let v1 = arr[k1];
            let mut j = k1;
            while j > 0 {
                arr[j] = arr[j - 1];
                j -= 1;
            }
            arr[0] = v1;

            let k2 = s2 - 1;
            let v2 = arr[k2];
            let mut j = k2;
            while j > 0 {
                arr[j] = arr[j - 1];
                j -= 1;
            }
            arr[0] = v2;

            let mut p0 = [0u8; 16];
            let mut p1 = [0u8; 16];
            let mut lane = 0usize;
            while lane < 16 {
                let src0 = arr[lane];
                p0[lane] = if src0 < 16 { src0 } else { 0x80 | (src0 - 16) };
                let src1 = arr[16 + lane];
                // High lane (`p1`): 0x00..0x0f => same lane (f1), 0x80..0x8f => cross lane (f0)
                p1[lane] = if src1 >= 16 { src1 - 16 } else { 0x80 | src1 };
                lane += 1;
            }
            tab[(s1 << 5) + s2] = PairStep { p0, p1 };
            s2 += 1;
        }
        s1 += 1;
    }
    tab
}

#[cfg(target_arch = "x86_64")]
static PAIR32_YMM: [PairStep; 1057] = build_pair32_ymm();

#[cfg(target_arch = "x86_64")]
#[cold]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn second_cold_leaf(tail: *mut u8, t: usize, f1: std::arch::x86_64::__m128i) -> u8 {
    use std::arch::x86_64::*;
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let v = unsafe { *tail.add(t) };
    let row = |j: usize| unsafe { _mm256_load_si256(tail.add(32 * j) as *const __m256i) };
    let below0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f1), f1);
    let on = |r: __m256i, below: __m256i| {
        _mm256_alignr_epi8::<15>(r, _mm256_permute2x128_si256::<0x03>(r, below))
    };
    if t < 32 {
        let r0 = row(0);
        let m = _mm256_cmpgt_epi8(_mm256_set1_epi8(t as i8 + 1), idx);
        unsafe {
            _mm256_store_si256(
                tail as *mut __m256i,
                _mm256_blendv_epi8(r0, on(r0, below0), m),
            );
        }
    } else {
        let tv = _mm256_set1_epi8(t as u8 as i8);
        let r: [__m256i; 7] = std::array::from_fn(row);
        for j in 0..7 {
            let p = _mm256_add_epi8(idx, _mm256_set1_epi8((32 * j) as u8 as i8));
            let m = _mm256_cmpeq_epi8(_mm256_min_epu8(p, tv), p);
            let below = if j == 0 { below0 } else { r[j - 1] };
            let new = _mm256_blendv_epi8(r[j], on(r[j], below), m);
            unsafe {
                _mm256_store_si256(tail.add(32 * j) as *mut __m256i, new);
            }
        }
    }
    v
}

#[repr(C)]
struct LongCtx {
    out: *mut u16,
    cnt: *mut u32,
    slack: usize,
    big: u64,
    max_len: u64,
}

#[cold]
#[inline(never)]
unsafe fn emit_long_cold(ctx: &mut LongCtx, c: u64, total: u64, span: usize) -> bool {
    if total <= CAP {
        unsafe {
            *ctx.out = ((c << 8) | total) as u16;
            ctx.out = ctx.out.add(1);
            *ctx.cnt.add(c as usize) += total as u32;
        }
        return true;
    }
    if span > 22 {
        return false;
    }
    let recs = total.div_ceil(CAP);
    let more = recs.saturating_sub(1) as usize;
    ctx.big += total;
    if more > ctx.slack || ctx.big > ctx.max_len {
        return false;
    }
    ctx.slack -= more;
    unsafe {
        *ctx.cnt.add(c as usize) += total as u32;
    }
    let mut left = total;
    while left > 0 {
        let len = left.min(CAP);
        unsafe {
            *ctx.out = ((c << 8) | len) as u16;
            ctx.out = ctx.out.add(1);
        }
        left -= len;
    }
    true
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn build_bitmaps_u8_leaf(syms: &[u8], lit: &mut Vec<u64>, one: &mut Vec<u64>) {
    use std::arch::x86_64::*;
    let m = syms.len();
    let sp = syms.as_ptr();
    let words = m / 64 + 3;
    lit.clear();
    lit.reserve(words);
    one.clear();
    one.reserve(words);
    let lit_base = lit.as_mut_ptr();
    let one_base = one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let mut wi = 0usize;
    let n64 = m >> 6;
    while wi < n64 {
        let p0 = unsafe { sp.add(wi * 64) };
        let x0 = unsafe { _mm256_loadu_si256(p0 as *const __m256i) };
        let x1 = unsafe { _mm256_loadu_si256(p0.add(32) as *const __m256i) };
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_max_epu8(x0, v1), v1)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_max_epu8(x1, v1), v1)) as u32;
        let runa64 = (a0 as u64) | ((a1 as u64) << 32);
        let run64 = (r0 as u64) | ((r1 as u64) << 32);
        unsafe {
            *lit_base.add(wi) = !run64;
            *one_base.add(wi) = !runa64;
        }
        wi += 1;
    }
    let (mut l64, mut o64) = (0u64, 0u64);
    let rem = m - wi * 64;
    let tail_p = unsafe { sp.add(wi * 64) };
    for t in 0..rem {
        let s = unsafe { *tail_p.add(t) };
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    unsafe {
        *lit_base.add(wi) = l64;
        *one_base.add(wi) = o64;
        wi += 1;
        *lit_base.add(wi) = 0;
        *one_base.add(wi) = 0;
        *lit_base.add(wi + 1) = 0;
        *one_base.add(wi + 1) = 0;
        lit.set_len(wi + 2);
        one.set_len(wi + 2);
    }
}

/// Pure leaf: process all consecutive `(s1 < 33 && s2 < 33)` pairs inside ONE 64-symbol word!
/// Takes only 6 register args -> ZERO stack spills, ZERO `vzeroupper`, `blsr` preserved, `u16` stores!
#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn run_word_pairs_ymm(
    fv: &mut std::arch::x86_64::__m256i,
    sign256: std::arch::x86_64::__m256i,
    pair_base: *const PairStep,
    spw: *const u8,
    after: u64,
    tz: &mut usize,
    w: &mut u64,
    ctx: &mut LongCtx,
) -> bool {
    use std::arch::x86_64::*;
    let mut f = *fv;
    let mut cur_tz = *tz;
    let mut cur_w = *w;
    let mut out = ctx.out;
    let cnt = ctx.cnt;

    loop {
        if cur_w == 0 {
            break;
        }
        let w2 = cur_w & (cur_w - 1);
        if w2 == 0 {
            break;
        }
        let t2 = cur_w.trailing_zeros() as usize;
        let s1 = unsafe { *spw.add(cur_tz) as usize };
        let s2 = unsafe { *spw.add(t2) as usize };
        if (s1 | s2) >= 33 {
            break;
        }
        let t3 = w2.trailing_zeros() as usize;
        cur_w = w2 & (w2 - 1);

        let p = unsafe { _mm256_load_si256(pair_base.add((s1 << 5) + s2) as *const __m256i) };
        let f_swap = _mm256_permute2x128_si256::<0x01>(f, f);
        let same = _mm256_shuffle_epi8(f, p);
        let cross = _mm256_shuffle_epi8(f_swap, _mm256_xor_si256(p, sign256));
        f = _mm256_or_si256(same, cross);

        let c12 = _mm_cvtsi128_si32(_mm256_castsi256_si128(f)) as u32;
        let tot1 = _bzhi_u64(after, t2 as u32) >> cur_tz;
        let tot2 = _bzhi_u64(after, t3 as u32) >> t2;
        if (tot1 | tot2) <= CAP {
            let c1_hi = c12 & 0xff00;
            let c2 = (c12 & 0xff) as usize;
            let c1 = (c1_hi >> 8) as usize;
            unsafe {
                *out = (c1_hi | (tot1 as u32)) as u16;
                *out.add(1) = (((c2 as u32) << 8) | (tot2 as u32)) as u16;
                out = out.add(2);
                *cnt.add(c1) += tot1 as u32;
                *cnt.add(c2) += tot2 as u32;
            }
        } else {
            ctx.out = out;
            let c2 = (c12 & 0xff) as u64;
            let c1 = ((c12 >> 8) & 0xff) as u64;
            if !unsafe { emit_long_cold(ctx, c1, tot1, t2 - cur_tz) }
                || !unsafe { emit_long_cold(ctx, c2, tot2, t3 - t2) }
            {
                *fv = f;
                *tz = t3;
                *w = cur_w;
                return false;
            }
            out = ctx.out;
        }
        cur_tz = t3;
    }

    *fv = f;
    *tz = cur_tz;
    *w = cur_w;
    ctx.out = out;
    true
}

/// Zero-spill `P32_YMM_LEAF` Pass 2: all cold paths (`emit_long_cold`, `second_cold_leaf`)
/// are `#[cold] #[inline(never)]`, freeing GPRs for the hot pair loop!
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn front_p32_ymm_leaf_pass2(
    b: &CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    let m = syms.len();
    let end = m;
    let sp = syms.as_ptr();
    let s2u = &b.seq_to_unseq;
    let mut fv = unsafe { _mm256_loadu_si256(s2u.as_ptr() as *const __m256i) };
    let sign256 = _mm256_set1_epi8(-128i8);

    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    }

    let steps = STEPS.as_ptr();
    let pair_base = PAIR32_YMM.as_ptr();
    let slack0 = b.max_len / CAP as usize + 1;
    let (lit_vec, one_vec, runs_vec) = f.raw_parts_mut_pub();
    runs_vec.clear();
    runs_vec.reserve(m + slack0 + 2);
    let out0 = runs_vec.as_mut_ptr();
    let mut cnt = [0u32; 256];
    let mut ctx = LongCtx {
        out: out0,
        cnt: cnt.as_mut_ptr(),
        slack: slack0,
        big: 0,
        max_len: b.max_len as u64,
    };

    let litp = lit_vec.as_ptr();
    let onep = one_vec.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, unsafe { *litp });

    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last {
                    break None;
                }
                wi += 1;
                w = unsafe { *litp.add(wi) };
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = unsafe {
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7)
            };
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(unsafe { *onep }, q as u32 + 1) - 1;
    if open_len > 0 && !unsafe { emit_long_cold(&mut ctx, s2u[0] as u64, open_len, q + 1) } {
        return None;
    }

    if let Some(mut tz) = first {
        let mut after = unsafe { *onep.add(wi) >> 1 };
        let mut spw = unsafe { sp.add(wi * 64) };
        loop {
            if !unsafe {
                run_word_pairs_ymm(
                    &mut fv,
                    sign256,
                    pair_base,
                    spw,
                    after,
                    &mut tz,
                    &mut w,
                    &mut ctx,
                )
            } {
                return None;
            }

            // Single-literal step (word boundary or s >= 33)
            let mut f0 = _mm256_castsi256_si128(fv);
            let mut f1 = _mm256_extracti128_si256::<1>(fv);
            let s = unsafe { *spw.add(tz) as usize };
            if s < 33 {
                let t = unsafe { steps.add(s - 1) };
                let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
                let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
                let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
                let d = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
                let v = unsafe { second_cold_leaf(tail, s - 33, f1) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            fv = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f0), f1);
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let tot = _bzhi_u64(after, t2 as u32) >> tz;
                if tot <= CAP {
                    unsafe {
                        *ctx.out = ((c << 8) | tot) as u16;
                        ctx.out = ctx.out.add(1);
                        *ctx.cnt.add(c as usize) += tot as u32;
                    }
                } else if !unsafe { emit_long_cold(&mut ctx, c, tot, t2 - tz) } {
                    return None;
                }
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                let span = q2 - q;
                if span > 22 {
                    return None;
                }
                let tot = count!(q, q2);
                if tot <= CAP {
                    unsafe {
                        *ctx.out = ((c << 8) | tot) as u16;
                        ctx.out = ctx.out.add(1);
                        *ctx.cnt.add(c as usize) += tot as u32;
                    }
                } else if !unsafe { emit_long_cold(&mut ctx, c, tot, span) } {
                    return None;
                }
                match next {
                    Some(t) => {
                        tz = t;
                        after = unsafe { *onep.add(wi) >> 1 };
                        spw = unsafe { sp.add(wi * 64) };
                    }
                    None => break,
                }
            }
        }
    }

    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    unsafe {
        runs_vec.set_len(ctx.out.offset_from(out0) as usize);
    }
    f.finish_fused(cnt, n as usize);
    Some(n as usize)
}

pub(crate) fn front_compact_ymm_leaf(
    b: &CompactSymbols,
    f: &mut Runs,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    {
        let m = b.syms.bytes.len();
        if b.syms.pos256.is_empty() && b.max_len < (1 << 31) && m < (1 << 24) {
            let (lit_vec, one_vec, _) = f.raw_parts_mut_pub();
            unsafe {
                build_bitmaps_u8_leaf(&b.syms.bytes, lit_vec, one_vec);
            }
            if let Some(n) = unsafe { front_p32_ymm_leaf_pass2(b, &b.syms.bytes, f) } {
                return Ok(n);
            }
        }
    }
    crate::runs::front_compact(b, f, k)
}

#[inline(always)]
fn parse_stream_header(br: &mut Bits) -> Result<u32, ErrorKind> {
    let b0 = br.bits(8) as u8;
    let b1 = br.bits(8) as u8;
    let b2 = br.bits(8) as u8;
    let b3 = br.bits(8) as u8;
    if br.overran() || b0 != b'B' || b1 != b'Z' || b2 != b'h' || !(b'1'..=b'9').contains(&b3) {
        return Err(ErrorKind::NotBz2);
    }
    Ok((b3 - b'0') as u32)
}

#[inline(always)]
fn align_byte(br: &mut Bits) {
    let rem = (8 - (br.bit_pos() & 7)) & 7;
    if rem != 0 {
        br.skip(rem as u32);
    }
}

#[inline(always)]
fn at_eof(br: &Bits, data_len: usize) -> bool {
    (br.bit_pos() >> 3) as usize >= data_len
}

pub fn bench_stage_ymm_leaf(data: &[u8]) -> Result<(usize, usize, u64), crate::Error> {
    if data.is_empty() {
        return Err(crate::Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: Some(0),
        });
    }
    let mut br = Bits::at(data, 0);
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut runs = Runs::default();
    let k = Kernels::detect();
    let mut blocks = 0usize;
    let mut total_recs = 0usize;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut bno = 0u64;

    loop {
        let level = parse_stream_header(&mut br).map_err(|kind| crate::Error {
            kind,
            block: None,
            bit: Some(br.bit_pos()),
        })?;
        loop {
            let bit = br.bit_pos();
            match block::read_item_compact_with_scratch(&mut br, level, syms, &mut sc) {
                Ok((block::CompactItem::Block(b), _)) => {
                    let _n = front_compact_ymm_leaf(&b, &mut runs, k).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(bno),
                            bit: Some(bit),
                        }
                    })?;
                    let recs = runs.records();
                    total_recs += recs.len();
                    hash ^= (recs.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    if let Some(&first) = recs.first() {
                        hash = hash.rotate_left(7) ^ (first as u64);
                    }
                    if let Some(&last) = recs.last() {
                        hash = hash.rotate_left(13) ^ (last as u64);
                    }
                    syms = b.syms;
                    syms.clear();
                    blocks += 1;
                    bno += 1;
                }
                Ok((block::CompactItem::End(_), ret_syms)) => {
                    syms = ret_syms.unwrap_or_default();
                    align_byte(&mut br);
                    if at_eof(&br, data.len()) {
                        return Ok((blocks, total_recs, hash));
                    }
                    break;
                }
                Err((kind, _)) => {
                    let kind = if br.overran() { ErrorKind::Truncated } else { kind };
                    return Err(crate::Error {
                        kind,
                        block: Some(bno),
                        bit: Some(bit),
                    });
                }
            }
        }
    }
}

pub fn decode_seq_ymm_leaf(data: &[u8]) -> Result<Vec<u8>, crate::Error> {
    use crate::bwt::InverseBwt;
    let mut sc = crate::stream::Scanner::new(crate::stream::SliceSource(data));
    let mut out = Vec::new();
    let mut s = crate::Scratch::<crate::open::SeqRouted>::default();
    let mut syms = SymBuf::default();
    let k = Kernels::detect();
    loop {
        match sc.next_compact(syms)? {
            crate::stream::CompactEvent::Block {
                index,
                bit,
                symbols: b,
                ..
            } => {
                s.inverse.route_block_compact(&b);
                if crate::runs::takes_runs_compact(&b) {
                    let n = front_compact_ymm_leaf(&b, &mut s.runs, k).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(index),
                            bit: Some(bit),
                        }
                    })?;
                    if b.orig_ptr as usize >= n {
                        return Err(crate::Error {
                            kind: ErrorKind::BadOrigPtr,
                            block: Some(index),
                            bit: Some(bit),
                        });
                    }
                    let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
                    debug_assert!(done);
                    crate::finish(&s.ll, b.crc, k, &mut out).map_err(|kind| crate::Error {
                        kind,
                        block: Some(index),
                        bit: Some(bit),
                    })?;
                } else {
                    crate::decode_block_compact(&b, k, &mut s, &mut out).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(index),
                            bit: Some(bit),
                        }
                    })?;
                }
                syms = b.syms;
            }
            crate::stream::CompactEvent::Done => return Ok(out),
        }
    }
}

pub fn verify_ymm_leaf_parity(data: &[u8]) -> Result<(usize, usize, usize), String> {
    let mut br = Bits::at(data, 0);
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut runs_s = Runs::default();
    let mut runs_p = Runs::default();
    let k = Kernels::detect();
    let mut blocks = 0usize;
    let mut total_recs = 0usize;
    let mut total_rows = 0usize;

    loop {
        let level = parse_stream_header(&mut br).map_err(|e| format!("hdr: {e:?}"))?;
        loop {
            let (item, ret_syms) =
                block::read_item_compact_with_scratch(&mut br, level, syms, &mut sc)
                    .map_err(|(e, _)| format!("blk {blocks}: {e:?}"))?;
            match item {
                block::CompactItem::End(_) => {
                    syms = ret_syms.unwrap_or_default();
                    align_byte(&mut br);
                    if at_eof(&br, data.len()) {
                        return Ok((blocks, total_recs, total_rows));
                    }
                    break;
                }
                block::CompactItem::Block(b) => {
                    let ns = crate::runs::front_compact(&b, &mut runs_s, k)
                        .map_err(|e| format!("S0 blk {blocks}: {e:?}"))?;
                    let np = front_compact_ymm_leaf(&b, &mut runs_p, k)
                        .map_err(|e| format!("LEAF blk {blocks}: {e:?}"))?;
                    if ns != np {
                        return Err(format!("blk {blocks}: row mismatch S0={ns} LEAF={np}"));
                    }
                    if runs_s.records() != runs_p.records() {
                        return Err(format!(
                            "blk {blocks}: records mismatch S0={} LEAF={}",
                            runs_s.records().len(),
                            runs_p.records().len()
                        ));
                    }
                    if runs_s.counts_pub() != runs_p.counts_pub() {
                        return Err(format!("blk {blocks}: counts mismatch"));
                    }
                    total_recs += runs_p.records().len();
                    total_rows += np;
                    syms = b.syms;
                    syms.clear();
                    blocks += 1;
                }
            }
        }
    }
}
