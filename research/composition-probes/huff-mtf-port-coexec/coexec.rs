#![deny(unsafe_op_in_unsafe_fn)]
//! Port-complementary co-execution of canonical `B=10` Huffman acquisition (GPR / Port 0/6 /
//! 5-cycle L1d load-to-use latency, <=24 KiB LUTs) directly interleaved inside one zero-call,
//! zero-`vzeroupper`, zero-spill AVX2+BMI2 inner leaf with branchless `STEPS32` MTF/RLE2
//! (XMM / Port 5 4x `vpshufb`, 3.2 KiB working set; combined <=28.5 KiB <=32 KiB L1d).
//!
//! Attempt 2/3 Zero-Call Single-Struct Leaf Architecture:
//! System V ABI has 0 callee-saved XMM registers and only 6 callee-saved GPRs. Any function call
//! inside a combined Huff+MTF loop (even `#[cold]`) forces LLVM to spill `f0`/`f1` (14M XMM
//! spills) and 6+ GPRs (+100M stack refs).
//! Moving ALL hot work (`STEPS32`, `w == 0` word advance, `second`, `long_a`, 4-step Huff) into
//! a **strictly zero-call** `#[inline(never)]` leaf taking a single `&mut State` pointer frees
//! all 15 GPRs and all 16 XMM registers with zero calls, zero `vzeroupper`, and zero jump table.

use crate::bits::{Bits, Reg};
use crate::block::{
    self, read_block_header, CompactItem, CompactSymbols, ParsedHeader, ScanScratch, SymBuf,
    BLOCK_MAGIC, END_MAGIC, MAX_GROUPS, MAX_SYMS,
};
use crate::bwt::{self, InverseBwt};
use crate::huff::{Huff, CNT_SH, GROUP, LUT_BITS, SYM1, SYM256};
use crate::mtf;
use crate::pooled::{block_magics, header_level};
use crate::runs::{self, Runs, CAP, STEPS};
use crate::{decode_owned, rle, Error, ErrorKind, Kernels, Scratch};

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

pub struct CoexecScratch {
    pub scan_a: ScanScratch,
    pub scan_b: ScanScratch,
    pub(crate) syms_a: SymBuf,
    pub(crate) syms_b: SymBuf,
    pub runs_a: Runs,
    pub runs_b: Runs,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
}

impl Default for CoexecScratch {
    fn default() -> Self {
        let mut syms_a = SymBuf::default();
        syms_a.bytes.reserve(MAX_SYMS + 64);
        let mut syms_b = SymBuf::default();
        syms_b.bytes.reserve(MAX_SYMS + 64);
        Self {
            scan_a: ScanScratch::default(),
            scan_b: ScanScratch::default(),
            syms_a,
            syms_b,
            runs_a: Runs::default(),
            runs_b: Runs::default(),
            ll: Vec::new(),
            counts: [0; 256],
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[inline]
pub fn has_fast_isa() -> bool {
    std::is_x86_feature_detected!("avx2")
        && std::is_x86_feature_detected!("bmi1")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("popcnt")
}

#[cfg(not(target_arch = "x86_64"))]
#[inline]
pub fn has_fast_isa() -> bool {
    false
}

#[inline]
fn at_end(br: &Bits, data: &[u8]) -> bool {
    br.bit_pos() >= (data.len() as u64) * 8
}

#[inline]
fn align_byte(br: &mut Bits) {
    let rem = (br.bit_pos() % 8) as u32;
    if rem != 0 {
        br.bits(8 - rem);
    }
}

#[inline]
pub fn read_stream_header(br: &mut Bits) -> Result<u32, ErrorKind> {
    let first_stream = br.bit_pos() == 0;
    let magic = br.bits(24);
    let lv = br.bits(8);
    if br.overran() || magic != 0x425A68 || !(b'1' as u32..=b'9' as u32).contains(&lv) {
        return Err(if first_stream {
            ErrorKind::NotBz2
        } else {
            ErrorKind::TrailingData
        });
    }
    Ok(lv - b'0' as u32)
}

/// # Safety
/// Caller guarantees `r.pos + 8 <= data_len`.
#[inline(always)]
unsafe fn refill_unchecked(r: &mut Reg, data_ptr: *const u8) {
    let v = u64::from_be(unsafe { (data_ptr.add(r.pos) as *const u64).read_unaligned() });
    r.buf |= v >> r.live;
    let take = (63 - r.live) >> 3;
    r.pos += take as usize;
    r.live += take * 8;
}

/// Single-pointer bit-buffer refill (`src = data_ptr + pos`): saves 1 GPR per stream!
/// # Safety
/// Caller guarantees `src..src+8` readable.
#[inline(always)]
unsafe fn refill_ptr(buf: &mut u64, src: &mut *const u8, live: &mut u32) {
    let v = u64::from_be(unsafe { (*src as *const u64).read_unaligned() });
    *buf |= v >> *live;
    let take = (63 - *live) >> 3;
    *src = unsafe { src.add(take as usize) };
    *live += take * 8;
}

/// # Safety
/// AVX2 available; `p..p+64` readable.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn bitmap64_u8(p: *const u8) -> (u64, u64) {
    use std::arch::x86_64::*;
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let x0 = unsafe { _mm256_loadu_si256(p as *const __m256i) };
    let x1 = unsafe { _mm256_loadu_si256(p.add(32) as *const __m256i) };
    let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
    let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
    let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
    let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
    (
        !((r0 as u64) | ((r1 as u64) << 32)),
        !((a0 as u64) | ((a1 as u64) << 32)),
    )
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn build_bitmaps_u8(syms: &[u8], lit: &mut Vec<u64>, one: &mut Vec<u64>) {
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
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        unsafe {
            let p0 = sp.add(wi * 64);
            let x0 = _mm256_loadu_si256(p0 as *const __m256i);
            let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
            let r0 =
                _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
            let r1 =
                _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
            let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
            let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
            *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
            *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        }
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    unsafe {
        let tail_p = sp.add(wi * 64);
        for t in 0..rem {
            let s = *tail_p.add(t);
            o64 |= ((s != 0) as u64) << t;
            l64 |= ((s > 1) as u64) << t;
        }
        o64 |= 1u64 << rem;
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

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn huff_solo_leaf_v3(
    lut: *const u32,
    data_ptr: *const u8,
    r: &mut Reg,
    hp: &mut *mut u8,
    rem: &mut usize,
) -> u32 {
    if *rem < 12 {
        return 0;
    }
    let mut buf = r.buf;
    let mut live = r.live;
    let mut src = unsafe { data_ptr.add(r.pos) };
    let mut p = *hp;
    let end = unsafe { p.add(*rem) };
    let lim = unsafe { end.sub(12) };
    let mut slow_e = 0u32;

    'solo: while p <= lim {
        macro_rules! hs {
            ($rf:expr) => {{
                let e = unsafe { *lut.add((buf >> (64 - LUT_BITS)) as usize) };
                if $rf {
                    unsafe { refill_ptr(&mut buf, &mut src, &mut live) };
                }
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    buf <<= e & 63;
                    live -= e & 15;
                    unsafe {
                        (p as *mut u32).write_unaligned(e >> SYM1);
                        p = p.add(c);
                    }
                } else {
                    slow_e = e | 1; // non-zero sentinel? Wait: e can be 0 (BAD), return Option or out-param!
                    slow_e = e;
                    break 'solo;
                }
            }};
        }
        hs!(false);
        hs!(false);
        hs!(false);
        hs!(true);
    }

    r.buf = buf;
    r.live = live;
    r.pos = unsafe { src.offset_from(data_ptr) as usize };
    *hp = p;
    *rem = unsafe { end.offset_from(p) as usize };
    if p <= lim {
        // hit slow_e (cannot be distinguished from 0 if BAD==0, so caller checks `rem >= 12`)
        slow_e
    } else {
        0
    }
}

/// Zero-call solo Huffman raw-pointer finish (exact, zero chunk staging copy).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn huff_finish_solo_raw(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut run_idx: usize,
    mut rem_in_run: usize,
    mut r: Reg,
    data: &[u8],
    out_base: *mut u8,
    mut h_len: usize,
    pos256: &mut Vec<u32>,
) -> (Result<usize, ErrorKind>, Reg) {
    let data_len = data.len();
    let data_ptr = data.as_ptr();
    while run_idx < runs.len() {
        let (g, n) = runs[run_idx];
        let mut rem_syms = if rem_in_run > 0 {
            let v = rem_in_run;
            rem_in_run = 0;
            v
        } else {
            (n as usize) * GROUP
        };
        let t = &tables[g as usize];
        let lut = t.lut.as_ptr();
        let eob = t.eob_sym();

        while rem_syms > 0 {
            let rem_groups = rem_syms.div_ceil(GROUP);
            let need = rem_groups * 125 + 16;
            let (take_syms, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem_syms, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    ((safe_m * GROUP).min(rem_syms), false)
                } else {
                    (rem_syms.min(GROUP), true)
                }
            };
            let mut rem = take_syms;
            let safe_refill = !check_overran && r.pos.saturating_add(need) <= data_len;
            r.refill(data);

            if safe_refill {
                let mut hp = unsafe { out_base.add(h_len) };
                while rem >= 12 {
                    if r.live < 46 {
                        unsafe { refill_unchecked(&mut r, data_ptr) };
                    }
                    let e = unsafe { huff_solo_leaf_v3(lut, data_ptr, &mut r, &mut hp, &mut rem) };
                    if rem < 12 {
                        break;
                    }
                    h_len = unsafe { hp.offset_from(out_base) as usize };
                    if (e & SYM256) != 0 {
                        r.skip_short(e & 63);
                        unsafe {
                            *hp = 255;
                            hp = hp.add(1);
                        }
                        pos256.push(h_len as u32);
                        rem -= 1;
                    } else {
                        let (res, after) = t.decode_entry_slow(e, r, data);
                        r = after;
                        let s = match res {
                            Ok(s) => s,
                            Err(err) => return (Err(err), r),
                        };
                        if s == eob {
                            return (Ok(h_len), r);
                        }
                        if s > 255 {
                            unsafe { *hp = 255 };
                            pos256.push(h_len as u32);
                        } else {
                            unsafe { *hp = s as u8 };
                        }
                        unsafe { hp = hp.add(1) };
                        rem -= 1;
                    }
                }
                h_len = unsafe { hp.offset_from(out_base) as usize };
            }

            while rem >= 3 {
                if r.live < LUT_BITS {
                    r.refill(data);
                }
                let e = unsafe { *lut.add(r.peek_live(LUT_BITS) as usize) };
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(e);
                    unsafe {
                        (out_base.add(h_len) as *mut u32).write_unaligned(e >> SYM1);
                    }
                    h_len += c;
                    rem -= c;
                } else if (e & SYM256) != 0 {
                    r.skip_short(e & 63);
                    unsafe { *out_base.add(h_len) = 255 };
                    pos256.push(h_len as u32);
                    h_len += 1;
                    rem -= 1;
                } else {
                    let (res, after) = t.decode_entry_slow(e, r, data);
                    r = after;
                    let s = match res {
                        Ok(s) => s,
                        Err(err) => return (Err(err), r),
                    };
                    if s == eob {
                        return (Ok(h_len), r);
                    }
                    if s > 255 {
                        unsafe { *out_base.add(h_len) = 255 };
                        pos256.push(h_len as u32);
                    } else {
                        unsafe { *out_base.add(h_len) = s as u8 };
                    }
                    h_len += 1;
                    rem -= 1;
                }
            }
            while rem > 0 {
                let e = unsafe { *lut.add(r.peek(data, LUT_BITS) as usize) };
                if (e >> CNT_SH) != 0 {
                    let s = (e >> SYM1) as u8;
                    r.skip_short(t.sym_len[s as usize] as u32);
                    unsafe { *out_base.add(h_len) = s };
                } else if (e & SYM256) != 0 {
                    r.skip_short(e & 63);
                    unsafe { *out_base.add(h_len) = 255 };
                    pos256.push(h_len as u32);
                } else {
                    let (res, after) = t.decode_entry_slow(e, r, data);
                    r = after;
                    let s = match res {
                        Ok(s) => s,
                        Err(err) => return (Err(err), r),
                    };
                    if s == eob {
                        return (Ok(h_len), r);
                    }
                    if s > 255 {
                        unsafe { *out_base.add(h_len) = 255 };
                        pos256.push(h_len as u32);
                    } else {
                        unsafe { *out_base.add(h_len) = s as u8 };
                    }
                }
                h_len += 1;
                rem -= 1;
            }

            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem_syms -= take_syms;
        }
        run_idx += 1;
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

// ============================================================================
// ARM A2 (Zero-Call Single-Struct Leaf): Huff(B) + MTF(A) Port-Complementary Co-Exec
// ============================================================================

/// Single-pointer state block for `coexec_a2_leaf_v3`: passed in `rdi` (1 GPR) so the
/// zero-call AVX2+BMI2 leaf has all remaining 14 GPRs and all 16 XMM registers completely free!
#[cfg(target_arch = "x86_64")]
#[repr(C, align(64))]
struct A2State {
    cnt_a: [u32; 256],     // offset 0 (1024 B)
    tail: [u8; 224],       // offset 1024 (64-byte aligned!)
    f0: [u8; 16],          // offset 1248
    f1: [u8; 16],          // offset 1264
    // Huff(B) state
    tables_b: *const Huff,
    sel_runs_b: *const (u8, u16),
    n_runs_b: usize,
    run_idx_b: usize,
    data_ptr_b: *const u8,
    data_end_b: *const u8,
    r_b: Reg,
    h_ptr: *mut u8,
    rem_b: usize,
    slow_e: u32,
    // MTF(A) state
    sp_a: *const u8,
    litp: *const u64,
    onep: *const u64,
    out_a: *mut u16,
    wi: usize,
    last: usize,
    end_a: usize,
    w: u64,
    after: u64,
    tz: usize,
    slack: usize,
    big: u64,
    max_len_a: u64,
    a_done: bool,
    a_failed: bool,
}

/// **STRICTLY ZERO-CALL** port-complementary co-execution leaf for `A2`:
/// - Switches Huffman selector runs (`sel_runs_b`) **INSIDE** the leaf (1 call per block pair
///   instead of 400k calls per stream -> zero `vzeroupper`, zero XMM save/reload, zero 5-YMM
///   constant reload across selector boundaries!).
/// - Zero `st.a_done`/`st.a_failed` loads in the 94% fast path!
/// - Handles `STEPS32`, `s >= 33` (`runs::second` inlined), `w == 0` word advance, `long_a`, and
///   0..=2 selector-run tail symbols ALL INLINE with zero function calls.
/// - Returns `1` ONLY on `c_h == 0` slow Huff symbol (`~0.7%` of lookups), `0` on completion/bail.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn coexec_a2_leaf_v3(st: &mut A2State) -> u8 {
    use std::arch::x86_64::*;

    if st.run_idx_b >= st.n_runs_b || st.a_done || st.a_failed {
        return 0;
    }

    let mut run_idx_b = st.run_idx_b;
    let mut rem_b = st.rem_b;
    let mut buf_b = st.r_b.buf;
    let mut live_b = st.r_b.live;
    let mut src_b = unsafe { st.data_ptr_b.add(st.r_b.pos) };
    let mut h_ptr = st.h_ptr;

    let mut f0 = unsafe { _mm_load_si128(st.f0.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_load_si128(st.f1.as_ptr() as *const __m128i) };
    let mut w = st.w;
    let mut after = st.after;
    let mut tz = st.tz;
    let mut spw = unsafe { st.sp_a.add(st.wi * 64) };
    let mut out_a = st.out_a;
    let cnt_ptr = st.cnt_a.as_mut_ptr();
    let steps = STEPS.as_ptr();
    let mut ret: u8 = 0;

    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );

    macro_rules! long_inline {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let recs = total.div_ceil(CAP as u64);
            let more = recs.saturating_sub(1) as usize;
            st.big += total;
            if more > st.slack || st.big > st.max_len_a {
                st.a_failed = true;
            } else {
                st.slack -= more;
                unsafe { *cnt_ptr.add(c as usize) += total as u32 };
                let mut left = total;
                while left > 0 {
                    let len = left.min(CAP as u64);
                    unsafe {
                        *out_a = ((c << 8) | len) as u16;
                        out_a = out_a.add(1);
                    }
                    left -= len;
                }
            }
        }};
    }

    'runs: loop {
        let (g, _n) = unsafe { *st.sel_runs_b.add(run_idx_b) };
        let cur_t_b = unsafe { st.tables_b.add(g as usize) };
        let lut_b = unsafe { (*cur_t_b).lut.as_ptr() };
        let h_end_total = unsafe { h_ptr.add(rem_b) };
        let mut refill_ctr = 4u32;

        if rem_b >= 3 {
            let h_limit = unsafe { h_end_total.sub(3) };
            while h_ptr <= h_limit {
                // 1. Fire Huff(B) L1d load on Port 2/3 FIRST!
                let e = unsafe { *lut_b.add((buf_b >> (64 - LUT_BITS)) as usize) };

                // 2. Execute MTF(A) literal on Port 5 (`4x vpshufb + 2x vpor`)!
                let s = unsafe { *spw.add(tz) } as usize;
                if s < 33 {
                    let t = unsafe { steps.add(s - 1) };
                    let (nf0, nf1) = unsafe {
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        (
                            _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b)),
                            _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d)),
                        )
                    };
                    f0 = nf0;
                    f1 = nf1;
                } else {
                    let v = unsafe {
                        runs::second(st.tail.as_mut_ptr(), (s - 1).min(255) - 32, f1, idx_v)
                    };
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }

                // 3. Emit MTF(A) run + commit Huff(B) with ZERO a_done/a_failed memory loads on the 94% fast path!
                if w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let total = _bzhi_u64(after, t2 as u32) >> tz;
                    let c_byte = _mm_cvtsi128_si32(f0) as u8 as u64;
                    if total <= CAP as u64 {
                        unsafe {
                            *out_a = ((c_byte << 8) | total) as u16;
                            out_a = out_a.add(1);
                            *cnt_ptr.add(c_byte as usize) += total as u32;
                        }
                        tz = t2;
                        let c_h = (e >> CNT_SH) as usize;
                        if c_h != 0 {
                            let b = e & 15;
                            buf_b <<= e & 63;
                            live_b -= b;
                            unsafe {
                                (h_ptr as *mut u32).write_unaligned(e >> SYM1);
                                h_ptr = h_ptr.add(c_h);
                            }
                            refill_ctr -= 1;
                            if refill_ctr == 0 {
                                unsafe { refill_ptr(&mut buf_b, &mut src_b, &mut live_b) };
                                refill_ctr = 4;
                            }
                            continue;
                        } else {
                            rem_b = unsafe { h_end_total.offset_from(h_ptr) as usize };
                            st.slow_e = e;
                            ret = 1;
                            break 'runs;
                        }
                    } else if t2 - tz > 22 {
                        st.a_failed = true;
                        rem_b = unsafe { h_end_total.offset_from(h_ptr) as usize };
                        break 'runs;
                    } else {
                        long_inline!(c_byte, total);
                        tz = t2;
                        if st.a_failed {
                            rem_b = unsafe { h_end_total.offset_from(h_ptr) as usize };
                            break 'runs;
                        }
                    }
                } else {
                    let c_byte = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let mut wi = st.wi;
                    let q = wi * 64 + tz;
                    let mut next = None;
                    let last = st.last;
                    let litp = st.litp;
                    while wi < last {
                        wi += 1;
                        w = unsafe { *litp.add(wi) };
                        if w != 0 {
                            let t = w.trailing_zeros() as usize;
                            w &= w - 1;
                            next = Some(t);
                            break;
                        }
                    }
                    st.wi = wi;
                    let q2 = next.map_or(st.end_a, |t| wi * 64 + t);
                    if q2 - q > 22 {
                        st.a_failed = true;
                        rem_b = unsafe { h_end_total.offset_from(h_ptr) as usize };
                        break 'runs;
                    }
                    let from = q + 1;
                    let bits = unsafe {
                        ((st.onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                            >> (from & 7)
                    };
                    let total = _bzhi_u64(bits, (q2 - q) as u32);
                    if total <= CAP as u64 {
                        unsafe {
                            *out_a = ((c_byte << 8) | total) as u16;
                            out_a = out_a.add(1);
                            *cnt_ptr.add(c_byte as usize) += total as u32;
                        }
                    } else {
                        long_inline!(c_byte, total);
                        if st.a_failed {
                            rem_b = unsafe { h_end_total.offset_from(h_ptr) as usize };
                            break 'runs;
                        }
                    }
                    match next {
                        Some(t) => {
                            tz = t;
                            after = unsafe { *st.onep.add(wi) } >> 1;
                            spw = unsafe { st.sp_a.add(wi * 64) };
                        }
                        None => st.a_done = true,
                    }
                }

                // Cold-path Huff(B) commit (reached only from w == 0 or long_inline)
                let c_h = (e >> CNT_SH) as usize;
                if c_h != 0 {
                    let b = e & 15;
                    buf_b <<= e & 63;
                    live_b -= b;
                    unsafe {
                        (h_ptr as *mut u32).write_unaligned(e >> SYM1);
                        h_ptr = h_ptr.add(c_h);
                    }
                    refill_ctr -= 1;
                    if refill_ctr == 0 {
                        unsafe { refill_ptr(&mut buf_b, &mut src_b, &mut live_b) };
                        refill_ctr = 4;
                    }
                    if st.a_done {
                        rem_b = unsafe { h_end_total.offset_from(h_ptr) as usize };
                        break 'runs;
                    }
                } else {
                    rem_b = unsafe { h_end_total.offset_from(h_ptr) as usize };
                    st.slow_e = e;
                    ret = 1;
                    break 'runs;
                }
            }
        }

        // Finish 0..=2 tail symbols of this selector run INLINE (zero return!)
        while h_ptr < h_end_total {
            if live_b < LUT_BITS {
                unsafe { refill_ptr(&mut buf_b, &mut src_b, &mut live_b) };
            }
            let e = unsafe { *lut_b.add((buf_b >> (64 - LUT_BITS)) as usize) };
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                let bits = unsafe { (*cur_t_b).sym_len[s as usize] as u32 };
                buf_b <<= bits;
                live_b -= bits;
                unsafe {
                    *h_ptr = s;
                    h_ptr = h_ptr.add(1);
                }
            } else {
                rem_b = unsafe { h_end_total.offset_from(h_ptr) as usize };
                st.slow_e = e;
                ret = 1;
                break 'runs;
            }
        }

        // Advance to next selector run WITHOUT returning from the leaf!
        run_idx_b += 1;
        if run_idx_b >= st.n_runs_b {
            rem_b = 0;
            break 'runs;
        }
        let (_ng, nn) = unsafe { *st.sel_runs_b.add(run_idx_b) };
        let next_rem = (nn as usize) * GROUP;
        let need_next = (nn as usize) * 125 + 16;
        if unsafe { st.data_end_b.offset_from(src_b) } < need_next as isize {
            rem_b = next_rem;
            break 'runs;
        }
        rem_b = next_rem;
        if live_b < 46 {
            unsafe { refill_ptr(&mut buf_b, &mut src_b, &mut live_b) };
        }
    }

    st.run_idx_b = run_idx_b;
    st.rem_b = rem_b;
    st.r_b.buf = buf_b;
    st.r_b.live = live_b;
    st.r_b.pos = unsafe { src_b.offset_from(st.data_ptr_b) as usize };
    st.h_ptr = h_ptr;
    unsafe {
        _mm_store_si128(st.f0.as_mut_ptr() as *mut __m128i, f0);
        _mm_store_si128(st.f1.as_mut_ptr() as *mut __m128i, f1);
    }
    st.w = w;
    st.after = after;
    st.tz = tz;
    st.out_a = out_a;
    ret
}

/// Zero-call solo MTF finish on `A2State` (when B finishes before A).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn mtf_finish_solo_v3(st: &mut A2State) {
    use std::arch::x86_64::*;
    if st.a_done || st.a_failed {
        return;
    }
    let mut f0 = unsafe { _mm_load_si128(st.f0.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_load_si128(st.f1.as_ptr() as *const __m128i) };
    let mut wi = st.wi;
    let mut w = st.w;
    let mut after = st.after;
    let mut tz = st.tz;
    let mut spw = unsafe { st.sp_a.add(wi * 64) };
    let mut out_a = st.out_a;
    let cnt_ptr = st.cnt_a.as_mut_ptr();
    let steps = STEPS.as_ptr();
    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );

    macro_rules! long_inline {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let recs = total.div_ceil(CAP as u64);
            let more = recs.saturating_sub(1) as usize;
            st.big += total;
            if more > st.slack || st.big > st.max_len_a {
                st.a_failed = true;
                break;
            }
            st.slack -= more;
            unsafe { *cnt_ptr.add(c as usize) += total as u32 };
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP as u64);
                unsafe {
                    *out_a = ((c << 8) | len) as u16;
                    out_a = out_a.add(1);
                }
                left -= len;
            }
        }};
    }

    loop {
        let s = unsafe { *spw.add(tz) } as usize;
        if s < 33 {
            let t = unsafe { steps.add(s - 1) };
            let (nf0, nf1) = unsafe {
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                (
                    _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b)),
                    _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d)),
                )
            };
            f0 = nf0;
            f1 = nf1;
        } else {
            let v = unsafe { runs::second(st.tail.as_mut_ptr(), (s - 1).min(255) - 32, f1, idx_v) };
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        }
        let c = _mm_cvtsi128_si32(f0) as u8 as u64;
        if w != 0 {
            let t2 = w.trailing_zeros() as usize;
            w &= w - 1;
            let total = _bzhi_u64(after, t2 as u32) >> tz;
            if total <= CAP as u64 {
                unsafe {
                    *(out_a as *mut u8) = total as u8;
                    *(out_a as *mut u8).add(1) = c as u8;
                    out_a = out_a.add(1);
                    *cnt_ptr.add(c as usize) += total as u32;
                }
            } else if t2 - tz > 22 {
                st.a_failed = true;
                break;
            } else {
                long_inline!(c, total);
            }
            tz = t2;
        } else {
            let q = wi * 64 + tz;
            let mut next = None;
            let last = st.last;
            let litp = st.litp;
            while wi < last {
                wi += 1;
                w = unsafe { *litp.add(wi) };
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    next = Some(t);
                    break;
                }
            }
            let q2 = next.map_or(st.end_a, |t| wi * 64 + t);
            if q2 - q > 22 {
                st.a_failed = true;
                break;
            }
            let from = q + 1;
            let bits = unsafe {
                ((st.onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7)
            };
            let total = _bzhi_u64(bits, (q2 - q) as u32);
            if total <= CAP as u64 {
                unsafe {
                    *(out_a as *mut u8) = total as u8;
                    *(out_a as *mut u8).add(1) = c as u8;
                    out_a = out_a.add(1);
                    *cnt_ptr.add(c as usize) += total as u32;
                }
            } else {
                long_inline!(c, total);
            }
            match next {
                Some(t) => {
                    tz = t;
                    after = unsafe { *st.onep.add(wi) } >> 1;
                    spw = unsafe { st.sp_a.add(wi * 64) };
                }
                None => {
                    st.a_done = true;
                    break;
                }
            }
        }
    }
    st.out_a = out_a;
}

#[cfg(target_arch = "x86_64")]
#[allow(clippy::too_many_arguments)]
fn coexec_a2_block_pair(
    blk_a: &CompactSymbols,
    runs_a: &mut Runs,
    tables_b: &[Huff; MAX_GROUPS],
    sel_runs_b: &[(u8, u16)],
    r_b_in: Reg,
    data_b: &[u8],
    syms_b: &mut SymBuf,
) -> (Result<usize, ErrorKind>, Result<(), ErrorKind>, Reg) {
    syms_b.clear();
    if syms_b.bytes.capacity() < MAX_SYMS + 64 {
        syms_b.bytes.reserve(MAX_SYMS + 64);
    }
    let h_base = syms_b.bytes.as_mut_ptr();

    runs_a.trusted = false;
    runs_a.len = 0;
    let syms_a = &blk_a.syms.bytes;
    let m_a = syms_a.len();
    unsafe { build_bitmaps_u8(syms_a, &mut runs_a.lit, &mut runs_a.one) };
    let end_a = m_a;

    let slack_init = blk_a.max_len / CAP as usize + 1;
    runs_a.runs.clear();
    runs_a.runs.reserve(m_a + slack_init + 2);
    let out0 = runs_a.runs.as_mut_ptr();

    let mut st = A2State {
        cnt_a: [0u32; 256],
        tail: [0u8; 224],
        f0: [0u8; 16],
        f1: [0u8; 16],
        tables_b: tables_b.as_ptr(),
        sel_runs_b: sel_runs_b.as_ptr(),
        n_runs_b: sel_runs_b.len(),
        run_idx_b: 0,
        data_ptr_b: data_b.as_ptr(),
        data_end_b: unsafe { data_b.as_ptr().add(data_b.len()) },
        r_b: r_b_in,
        h_ptr: h_base,
        rem_b: if !sel_runs_b.is_empty() {
            sel_runs_b[0].1 as usize * GROUP
        } else {
            0
        },
        slow_e: 0,
        sp_a: syms_a.as_ptr(),
        litp: runs_a.lit.as_ptr(),
        onep: runs_a.one.as_ptr(),
        out_a: out0,
        wi: 0,
        last: end_a / 64,
        end_a,
        w: runs_a.lit[0],
        after: 0,
        tz: 0,
        slack: slack_init,
        big: 0,
        max_len_a: blk_a.max_len as u64,
        a_done: false,
        a_failed: false,
    };
    st.f0.copy_from_slice(&blk_a.seq_to_unseq[0..16]);
    st.f1.copy_from_slice(&blk_a.seq_to_unseq[16..32]);
    st.tail.copy_from_slice(&blk_a.seq_to_unseq[32..256]);

    // Opening run of A
    let mut first = None;
    loop {
        if st.w != 0 {
            let t = st.w.trailing_zeros() as usize;
            st.w &= st.w - 1;
            first = Some(t);
            break;
        }
        if st.wi == st.last {
            break;
        }
        st.wi += 1;
        st.w = runs_a.lit[st.wi];
    }
    let q0 = first.map_or(end_a, |t| st.wi * 64 + t);
    if q0 > 21 {
        st.a_failed = true;
    } else {
        let open_len = (runs_a.one[0] & ((1u64 << (q0 as u32 + 1)) - 1)) - 1;
        if open_len > 0 {
            let c = blk_a.seq_to_unseq[0] as u64;
            let recs = open_len.div_ceil(CAP as u64);
            let more = recs.saturating_sub(1) as usize;
            st.big += open_len;
            if more > st.slack || st.big > st.max_len_a {
                st.a_failed = true;
            } else {
                st.slack -= more;
                st.cnt_a[c as usize] += open_len as u32;
                let mut left = open_len;
                while left > 0 {
                    let len = left.min(CAP as u64);
                    unsafe {
                        *st.out_a = ((c << 8) | len) as u16;
                        st.out_a = st.out_a.add(1);
                    }
                    left -= len;
                }
            }
        }
        if let Some(t) = first {
            st.tz = t;
            st.after = runs_a.one[st.wi] >> 1;
        } else {
            st.a_done = true;
        }
    }

    let data_len_b = data_b.len();
    let mut b_done = false;
    let mut b_err: Option<ErrorKind> = None;

    // Single-call-per-block-pair driver: `coexec_a2_leaf_v3` handles ALL selector switches inline!
    while st.run_idx_b < sel_runs_b.len() && !st.a_done && !st.a_failed && !b_done && b_err.is_none() {
        let (g, n) = sel_runs_b[st.run_idx_b];
        if st.rem_b == 0 {
            st.run_idx_b += 1;
            if st.run_idx_b >= sel_runs_b.len() {
                break;
            }
            st.rem_b = sel_runs_b[st.run_idx_b].1 as usize * GROUP;
            continue;
        }
        let need_b = st.rem_b.div_ceil(GROUP) * 125 + 16;
        if st.r_b.pos.saturating_add(need_b) > data_len_b {
            break;
        }
        if st.r_b.live < 46 {
            st.r_b.refill(data_b);
        }
        let _ = (g, n);
        let code = unsafe { coexec_a2_leaf_v3(&mut st) };
        if code == 1 {
            let t_b = &tables_b[sel_runs_b[st.run_idx_b].0 as usize];
            let eob_b = t_b.eob_sym();
            let e = st.slow_e;
            let h_len = unsafe { st.h_ptr.offset_from(h_base) as usize };
            if (e & SYM256) != 0 {
                st.r_b.skip_short(e & 63);
                unsafe {
                    *st.h_ptr = 255;
                    st.h_ptr = st.h_ptr.add(1);
                }
                syms_b.pos256.push(h_len as u32);
                st.rem_b -= 1;
            } else {
                let (res, after_r) = t_b.decode_entry_slow(e, st.r_b, data_b);
                st.r_b = after_r;
                match res {
                    Ok(s) if s == eob_b => {
                        b_done = true;
                        break;
                    }
                    Ok(s) => {
                        if s > 255 {
                            unsafe { *st.h_ptr = 255 };
                            syms_b.pos256.push(h_len as u32);
                        } else {
                            unsafe { *st.h_ptr = s as u8 };
                        }
                        unsafe { st.h_ptr = st.h_ptr.add(1) };
                        st.rem_b -= 1;
                    }
                    Err(err) => {
                        b_err = Some(err);
                        break;
                    }
                }
            }
        } else {
            break;
        }
    }

    let b_res = if let Some(err) = b_err {
        Err(err)
    } else if b_done {
        let final_len = unsafe { st.h_ptr.offset_from(h_base) as usize };
        unsafe { syms_b.bytes.set_len(final_len) };
        Ok(())
    } else {
        let h_len = unsafe { st.h_ptr.offset_from(h_base) as usize };
        let (next_ri, next_rem) = if st.rem_b == 0 {
            (st.run_idx_b + 1, 0)
        } else {
            (st.run_idx_b, st.rem_b)
        };
        let (res, r_after) = unsafe {
            huff_finish_solo_raw(
                tables_b,
                sel_runs_b,
                next_ri,
                next_rem,
                st.r_b,
                data_b,
                h_base,
                h_len,
                &mut syms_b.pos256,
            )
        };
        st.r_b = r_after;
        match res {
            Ok(final_len) => {
                unsafe { syms_b.bytes.set_len(final_len) };
                Ok(())
            }
            Err(err) => Err(err),
        }
    };

    if !st.a_done && !st.a_failed {
        unsafe { mtf_finish_solo_v3(&mut st) };
    }

    let a_res = if !st.a_failed {
        let n_rows: u64 = st.cnt_a.iter().map(|&x| x as u64).sum();
        if n_rows <= blk_a.max_len as u64 {
            let n = n_rows as usize;
            unsafe { runs_a.runs.set_len(st.out_a.offset_from(out0) as usize) };
            runs_a.counts = st.cnt_a;
            runs_a.trusted = n < (1 << 24);
            runs_a.len = n;
            Ok(n)
        } else {
            runs::front_scalar_compact_with_syms(blk_a, syms_a, &blk_a.syms.pos256, runs_a)
        }
    } else {
        runs::front_scalar_compact_with_syms(blk_a, syms_a, &blk_a.syms.pos256, runs_a)
    };

    (a_res, b_res, st.r_b)
}

// ============================================================================
// ARM A3 (Zero-Call Single-Struct Leaf): True-MLP Raw-Pointer 2-Lane Huffman
// ============================================================================

#[cfg(target_arch = "x86_64")]
#[repr(C)]
struct TwoLaneState {
    lut_a: *const u32,
    lut_b: *const u32,
    data_ptr: *const u8,
    r_a: Reg,
    r_b: Reg,
    ptr_a: *mut u8,
    ptr_b: *mut u8,
    rem_a: usize,
    rem_b: usize,
    slow_ea: u32,
    slow_eb: u32,
}

/// **STRICTLY ZERO-CALL** true-MLP 2-lane BMI2 Huffman leaf taking ONE `&mut TwoLaneState`.
/// Issues both `ea = *lut_a` and `eb = *lut_b` before a single combined branch!
/// Returns `0` if `rem_a < 12 || rem_b < 12`, `1` if either lane hit `c == 0`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn raw_2lane_leaf_v3(st: &mut TwoLaneState) -> u8 {
    if st.rem_a < 12 || st.rem_b < 12 {
        return 0;
    }
    let lut_a = st.lut_a;
    let lut_b = st.lut_b;
    let mut src_a = unsafe { st.data_ptr.add(st.r_a.pos) };
    let mut src_b = unsafe { st.data_ptr.add(st.r_b.pos) };
    let mut buf_a = st.r_a.buf;
    let mut buf_b = st.r_b.buf;
    let mut live_a = st.r_a.live;
    let mut live_b = st.r_b.live;
    let mut pa = st.ptr_a;
    let mut pb = st.ptr_b;
    let end_a = unsafe { pa.add(st.rem_a) };
    let end_b = unsafe { pb.add(st.rem_b) };
    let lim_a = unsafe { end_a.sub(12) };
    let lim_b = unsafe { end_b.sub(12) };
    let mut ret = 0u8;

    'pair: while pa <= lim_a && pb <= lim_b {
        macro_rules! step2 {
            ($rf:expr) => {{
                let ea = unsafe { *lut_a.add((buf_a >> (64 - LUT_BITS)) as usize) };
                let eb = unsafe { *lut_b.add((buf_b >> (64 - LUT_BITS)) as usize) };
                if $rf {
                    unsafe {
                        refill_ptr(&mut buf_a, &mut src_a, &mut live_a);
                        refill_ptr(&mut buf_b, &mut src_b, &mut live_b);
                    }
                }
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if (ca != 0) & (cb != 0) {
                    buf_a <<= ea & 63;
                    live_a -= ea & 15;
                    buf_b <<= eb & 63;
                    live_b -= eb & 15;
                    unsafe {
                        (pa as *mut u32).write_unaligned(ea >> SYM1);
                        pa = pa.add(ca);
                        (pb as *mut u32).write_unaligned(eb >> SYM1);
                        pb = pb.add(cb);
                    }
                } else {
                    st.slow_ea = ea;
                    st.slow_eb = eb;
                    ret = 1;
                    break 'pair;
                }
            }};
        }
        step2!(false);
        step2!(false);
        step2!(false);
        step2!(true);
    }

    st.r_a.buf = buf_a;
    st.r_a.live = live_a;
    st.r_a.pos = unsafe { src_a.offset_from(st.data_ptr) as usize };
    st.r_b.buf = buf_b;
    st.r_b.live = live_b;
    st.r_b.pos = unsafe { src_b.offset_from(st.data_ptr) as usize };
    st.ptr_a = pa;
    st.ptr_b = pb;
    st.rem_a = unsafe { end_a.offset_from(pa) as usize };
    st.rem_b = unsafe { end_b.offset_from(pb) as usize };
    ret
}

#[cfg(target_arch = "x86_64")]
#[allow(clippy::too_many_arguments)]
fn decode_two_blocks_raw2l(
    tables_a: &[Huff; MAX_GROUPS],
    runs_a: &[(u8, u16)],
    r_a: &mut Reg,
    syms_a: &mut SymBuf,
    tables_b: &[Huff; MAX_GROUPS],
    runs_b: &[(u8, u16)],
    r_b: &mut Reg,
    syms_b: &mut SymBuf,
    data: &[u8],
) -> (Result<(), ErrorKind>, Result<(), ErrorKind>, u64, u64) {
    let data_len = data.len();
    let base_a = syms_a.bytes.as_mut_ptr();
    let base_b = syms_b.bytes.as_mut_ptr();

    let mut ia = 0usize;
    let mut ib = 0usize;
    let mut done_a = false;
    let mut done_b = false;
    let mut err_a: Option<ErrorKind> = None;
    let mut err_b: Option<ErrorKind> = None;

    let mut st = TwoLaneState {
        lut_a: std::ptr::null(),
        lut_b: std::ptr::null(),
        data_ptr: data.as_ptr(),
        r_a: *r_a,
        r_b: *r_b,
        ptr_a: base_a,
        ptr_b: base_b,
        rem_a: if !runs_a.is_empty() { runs_a[0].1 as usize * GROUP } else { 0 },
        rem_b: if !runs_b.is_empty() { runs_b[0].1 as usize * GROUP } else { 0 },
        slow_ea: 0,
        slow_eb: 0,
    };
    st.r_a.refill(data);
    st.r_b.refill(data);

    while !done_a
        && !done_b
        && err_a.is_none()
        && err_b.is_none()
        && ia < runs_a.len()
        && ib < runs_b.len()
    {
        let ta = &tables_a[runs_a[ia].0 as usize];
        let tb = &tables_b[runs_b[ib].0 as usize];
        let safe_a = st.r_a.pos.saturating_add(st.rem_a.div_ceil(GROUP) * 125 + 16) <= data_len;
        let safe_b = st.r_b.pos.saturating_add(st.rem_b.div_ceil(GROUP) * 125 + 16) <= data_len;
        if !safe_a || !safe_b {
            break;
        }
        st.lut_a = ta.lut.as_ptr();
        st.lut_b = tb.lut.as_ptr();

        while st.rem_a >= 12 && st.rem_b >= 12 && !done_a && !done_b && err_a.is_none() && err_b.is_none() {
            if st.r_a.live < 46 {
                st.r_a.refill(data);
            }
            if st.r_b.live < 46 {
                st.r_b.refill(data);
            }
            let code = unsafe { raw_2lane_leaf_v3(&mut st) };
            if code == 1 {
                let ea = st.slow_ea;
                let eb = st.slow_eb;
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if ca != 0 {
                    st.r_a.skip_short_shl_low4(ea);
                    unsafe {
                        (st.ptr_a as *mut u32).write_unaligned(ea >> SYM1);
                        st.ptr_a = st.ptr_a.add(ca);
                    }
                    st.rem_a -= ca;
                } else {
                    let len_a = unsafe { st.ptr_a.offset_from(base_a) as usize };
                    if (ea & SYM256) != 0 {
                        st.r_a.skip_short(ea & 63);
                        unsafe {
                            *st.ptr_a = 255;
                            st.ptr_a = st.ptr_a.add(1);
                        }
                        syms_a.pos256.push(len_a as u32);
                        st.rem_a -= 1;
                    } else {
                        let (res, after) = ta.decode_entry_slow(ea, st.r_a, data);
                        st.r_a = after;
                        match res {
                            Ok(s) if s == ta.eob_sym() => done_a = true,
                            Ok(s) => {
                                if s > 255 {
                                    unsafe { *st.ptr_a = 255 };
                                    syms_a.pos256.push(len_a as u32);
                                } else {
                                    unsafe { *st.ptr_a = s as u8 };
                                }
                                unsafe { st.ptr_a = st.ptr_a.add(1) };
                                st.rem_a -= 1;
                            }
                            Err(e) => err_a = Some(e),
                        }
                    }
                }
                if cb != 0 {
                    st.r_b.skip_short_shl_low4(eb);
                    unsafe {
                        (st.ptr_b as *mut u32).write_unaligned(eb >> SYM1);
                        st.ptr_b = st.ptr_b.add(cb);
                    }
                    st.rem_b -= cb;
                } else {
                    let len_b = unsafe { st.ptr_b.offset_from(base_b) as usize };
                    if (eb & SYM256) != 0 {
                        st.r_b.skip_short(eb & 63);
                        unsafe {
                            *st.ptr_b = 255;
                            st.ptr_b = st.ptr_b.add(1);
                        }
                        syms_b.pos256.push(len_b as u32);
                        st.rem_b -= 1;
                    } else {
                        let (res, after) = tb.decode_entry_slow(eb, st.r_b, data);
                        st.r_b = after;
                        match res {
                            Ok(s) if s == tb.eob_sym() => done_b = true,
                            Ok(s) => {
                                if s > 255 {
                                    unsafe { *st.ptr_b = 255 };
                                    syms_b.pos256.push(len_b as u32);
                                } else {
                                    unsafe { *st.ptr_b = s as u8 };
                                }
                                unsafe { st.ptr_b = st.ptr_b.add(1) };
                                st.rem_b -= 1;
                            }
                            Err(e) => err_b = Some(e),
                        }
                    }
                }
            } else {
                break;
            }
        }

        if st.rem_a < 12 && !done_a && err_a.is_none() {
            while st.rem_a > 0 && !done_a && err_a.is_none() {
                if st.r_a.live < LUT_BITS {
                    st.r_a.refill(data);
                }
                let e = unsafe { *st.lut_a.add(st.r_a.peek_live(LUT_BITS) as usize) };
                let c = (e >> CNT_SH) as usize;
                if c != 0 && st.rem_a >= 3 {
                    st.r_a.skip_short_shl_low4(e);
                    unsafe {
                        (st.ptr_a as *mut u32).write_unaligned(e >> SYM1);
                        st.ptr_a = st.ptr_a.add(c);
                    }
                    st.rem_a -= c;
                } else if c != 0 {
                    let s = (e >> SYM1) as u8;
                    st.r_a.skip_short(ta.sym_len[s as usize] as u32);
                    unsafe {
                        *st.ptr_a = s;
                        st.ptr_a = st.ptr_a.add(1);
                    }
                    st.rem_a -= 1;
                } else if (e & SYM256) != 0 {
                    let len_a = unsafe { st.ptr_a.offset_from(base_a) as usize };
                    st.r_a.skip_short(e & 63);
                    unsafe {
                        *st.ptr_a = 255;
                        st.ptr_a = st.ptr_a.add(1);
                    }
                    syms_a.pos256.push(len_a as u32);
                    st.rem_a -= 1;
                } else {
                    let len_a = unsafe { st.ptr_a.offset_from(base_a) as usize };
                    let (res, after) = ta.decode_entry_slow(e, st.r_a, data);
                    st.r_a = after;
                    match res {
                        Ok(s) if s == ta.eob_sym() => done_a = true,
                        Ok(s) => {
                            if s > 255 {
                                unsafe { *st.ptr_a = 255 };
                                syms_a.pos256.push(len_a as u32);
                            } else {
                                unsafe { *st.ptr_a = s as u8 };
                            }
                            unsafe { st.ptr_a = st.ptr_a.add(1) };
                            st.rem_a -= 1;
                        }
                        Err(e) => err_a = Some(e),
                    }
                }
            }
            if !done_a && err_a.is_none() {
                ia += 1;
                if ia < runs_a.len() {
                    st.rem_a = runs_a[ia].1 as usize * GROUP;
                }
            }
        }
        if st.rem_b < 12 && !done_b && err_b.is_none() {
            while st.rem_b > 0 && !done_b && err_b.is_none() {
                if st.r_b.live < LUT_BITS {
                    st.r_b.refill(data);
                }
                let e = unsafe { *st.lut_b.add(st.r_b.peek_live(LUT_BITS) as usize) };
                let c = (e >> CNT_SH) as usize;
                if c != 0 && st.rem_b >= 3 {
                    st.r_b.skip_short_shl_low4(e);
                    unsafe {
                        (st.ptr_b as *mut u32).write_unaligned(e >> SYM1);
                        st.ptr_b = st.ptr_b.add(c);
                    }
                    st.rem_b -= c;
                } else if c != 0 {
                    let s = (e >> SYM1) as u8;
                    st.r_b.skip_short(tb.sym_len[s as usize] as u32);
                    unsafe {
                        *st.ptr_b = s;
                        st.ptr_b = st.ptr_b.add(1);
                    }
                    st.rem_b -= 1;
                } else if (e & SYM256) != 0 {
                    let len_b = unsafe { st.ptr_b.offset_from(base_b) as usize };
                    st.r_b.skip_short(e & 63);
                    unsafe {
                        *st.ptr_b = 255;
                        st.ptr_b = st.ptr_b.add(1);
                    }
                    syms_b.pos256.push(len_b as u32);
                    st.rem_b -= 1;
                } else {
                    let len_b = unsafe { st.ptr_b.offset_from(base_b) as usize };
                    let (res, after) = tb.decode_entry_slow(e, st.r_b, data);
                    st.r_b = after;
                    match res {
                        Ok(s) if s == tb.eob_sym() => done_b = true,
                        Ok(s) => {
                            if s > 255 {
                                unsafe { *st.ptr_b = 255 };
                                syms_b.pos256.push(len_b as u32);
                            } else {
                                unsafe { *st.ptr_b = s as u8 };
                            }
                            unsafe { st.ptr_b = st.ptr_b.add(1) };
                            st.rem_b -= 1;
                        }
                        Err(e) => err_b = Some(e),
                    }
                }
            }
            if !done_b && err_b.is_none() {
                ib += 1;
                if ib < runs_b.len() {
                    st.rem_b = runs_b[ib].1 as usize * GROUP;
                }
            }
        }
    }

    *r_a = st.r_a;
    *r_b = st.r_b;

    let res_a = if let Some(e) = err_a {
        Err(e)
    } else if done_a {
        let len_a = unsafe { st.ptr_a.offset_from(base_a) as usize };
        unsafe { syms_a.bytes.set_len(len_a) };
        Ok(())
    } else {
        let len_a = unsafe { st.ptr_a.offset_from(base_a) as usize };
        let (nia, nra) = if st.rem_a == 0 { (ia + 1, 0) } else { (ia, st.rem_a) };
        let (r, after) = unsafe {
            huff_finish_solo_raw(
                tables_a,
                runs_a,
                nia,
                nra,
                *r_a,
                data,
                base_a,
                len_a,
                &mut syms_a.pos256,
            )
        };
        *r_a = after;
        match r {
            Ok(fl) => {
                unsafe { syms_a.bytes.set_len(fl) };
                Ok(())
            }
            Err(e) => Err(e),
        }
    };

    let res_b = if let Some(e) = err_b {
        Err(e)
    } else if done_b {
        let len_b = unsafe { st.ptr_b.offset_from(base_b) as usize };
        unsafe { syms_b.bytes.set_len(len_b) };
        Ok(())
    } else {
        let len_b = unsafe { st.ptr_b.offset_from(base_b) as usize };
        let (nib, nrb) = if st.rem_b == 0 { (ib + 1, 0) } else { (ib, st.rem_b) };
        let (r, after) = unsafe {
            huff_finish_solo_raw(
                tables_b,
                runs_b,
                nib,
                nrb,
                *r_b,
                data,
                base_b,
                len_b,
                &mut syms_b.pos256,
            )
        };
        *r_b = after;
        match r {
            Ok(fl) => {
                unsafe { syms_b.bytes.set_len(fl) };
                Ok(())
            }
            Err(e) => Err(e),
        }
    };

    (res_a, res_b, r_a.bit_pos(), r_b.bit_pos())
}

// ============================================================================
// ARM A1 (Zero-Call Single-Struct Leaf): Intra-Block 16x64B Ring Co-Exec (ZERO SymBuf!)
// ============================================================================

const RING_SLOTS: usize = 16;
const RING_MASK: usize = RING_SLOTS - 1;
const RING_BYTES: usize = RING_SLOTS * 64;

#[cfg(target_arch = "x86_64")]
#[repr(C, align(64))]
struct A1RingState {
    cnt_a: [u32; 256],          // 1024 B (64B aligned)
    ring: [u8; RING_BYTES + 32],// 1056 B (64B aligned)
    _pad_tail: [u8; 32],        // 32 B pad so tail starts at +2112 (64B aligned)
    tail: [u8; 224],            // 224 B (64B aligned for runs::second)
    f0: [u8; 16],
    f1: [u8; 16],
    lit_ring: [u64; RING_SLOTS],
    one_ring: [u64; RING_SLOTS],
    // Huff state
    lut: *const u32,
    data_ptr: *const u8,
    r: Reg,
    rem_in_run: usize,
    h_slot: usize,
    h_pos: usize,
    h_next_commit: usize,
    max_syms_allowed: usize,
    slow_e: u32,
    // MTF state
    out_a: *mut u16,
    out_end_guard: *mut u16,
    m_slot: usize,
    w: u64,
    after: u64,
    tz: usize,
    slack: usize,
    big: u64,
    max_len: u64,
    bail: bool,
}

/// **STRICTLY ZERO-CALL** intra-block 1 KiB ring co-execution leaf for `A1`:
/// Runs 4-step interleaved Huff+MTF across multiple 64-byte slots inside ONE zero-call AVX2+BMI2
/// function (`bitmap64_u8`, `runs::second`, `long_a`, slot commits, and `mtf_cross_slot` ALL INLINE!).
/// Returns `0` on `rem_in_run < 12` / ring full / ring low / `bail`, `1` on `c_h == 0` slow Huff.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn coexec_a1_leaf_v3(st: &mut A1RingState) -> u8 {
    use std::arch::x86_64::*;

    if st.rem_in_run < 3
        || st.h_slot < st.m_slot + 2
        || st.h_slot >= st.m_slot + (RING_SLOTS - 2)
        || st.out_a >= unsafe { st.out_end_guard.sub(16) }
        || st.bail
    {
        return 0;
    }

    let lut = st.lut;
    let ring_base = st.ring.as_mut_ptr();
    let cnt_ptr = st.cnt_a.as_mut_ptr();
    let tail_ptr = st.tail.as_mut_ptr();
    let steps = STEPS.as_ptr();

    let mut buf = st.r.buf;
    let mut live = st.r.live;
    let mut src = unsafe { st.data_ptr.add(st.r.pos) };
    let mut h_ptr = unsafe { ring_base.add(st.h_pos) };
    let mut h_commit_ptr = unsafe { ring_base.add(st.h_next_commit) };
    let ring_end = unsafe { ring_base.add(RING_BYTES) };
    let mut rem_b = st.rem_in_run;

    let mut f0 = unsafe { _mm_loadu_si128(st.f0.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_loadu_si128(st.f1.as_ptr() as *const __m128i) };
    let mut w = st.w;
    let mut after = st.after;
    let mut tz = st.tz;
    let mut spw = unsafe { ring_base.add((st.m_slot & RING_MASK) * 64) };
    let mut out_a = st.out_a;
    let mut refill_ctr = 4u32;
    let mut ret = 0u8;

    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );

    macro_rules! long_inline {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let recs = total.div_ceil(CAP as u64);
            let more = recs.saturating_sub(1) as usize;
            st.big += total;
            if more > st.slack || st.big > st.max_len {
                st.bail = true;
            } else {
                st.slack -= more;
                unsafe { *cnt_ptr.add(c as usize) += total as u32 };
                let mut left = total;
                while left > 0 {
                    if out_a >= st.out_end_guard {
                        st.bail = true;
                        break;
                    }
                    let len = left.min(CAP as u64);
                    unsafe {
                        *out_a = ((c << 8) | len) as u16;
                        out_a = out_a.add(1);
                    }
                    left -= len;
                }
            }
        }};
    }

    while rem_b >= 3 && out_a < unsafe { st.out_end_guard.sub(16) } {
        // 1. Fire Huff L1d load on Port 2/3 FIRST!
        let e = unsafe { *lut.add((buf >> (64 - LUT_BITS)) as usize) };
        refill_ctr -= 1;
        if refill_ctr == 0 {
            unsafe { refill_ptr(&mut buf, &mut src, &mut live) };
            refill_ctr = 4;
        }

        // 2. Execute MTF literal on Port 5 (`4x vpshufb + 2x vpor`)!
        let s = unsafe { *spw.add(tz) } as usize;
        if s < 33 {
            let t = unsafe { steps.add(s - 1) };
            let (nf0, nf1) = unsafe {
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                (
                    _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b)),
                    _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d)),
                )
            };
            f0 = nf0;
            f1 = nf1;
        } else {
            let v = unsafe { runs::second(tail_ptr, (s - 1).min(255) - 32, f1, idx_v) };
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        }

        let mut crossed_low = false;
        if w != 0 {
            let t2 = w.trailing_zeros() as usize;
            w &= w - 1;
            let total = _bzhi_u64(after, t2 as u32) >> tz;
            let c_byte = _mm_cvtsi128_si32(f0) as u8 as u64;
            if total <= CAP as u64 {
                unsafe {
                    *(out_a as *mut u8) = total as u8;
                    *(out_a as *mut u8).add(1) = c_byte as u8;
                    out_a = out_a.add(1);
                    *cnt_ptr.add(c_byte as usize) += total as u32;
                }
            } else if t2 - tz > 22 {
                st.bail = true;
            } else {
                long_inline!(c_byte, total);
            }
            tz = t2;
        } else {
            let c_byte = _mm_cvtsi128_si32(f0) as u8 as u64;
            let m_cur = st.m_slot;
            let o_cur = st.one_ring[m_cur & RING_MASK];
            let next_slot = m_cur + 1;
            let w_next = st.lit_ring[next_slot & RING_MASK];
            let o_next = st.one_ring[next_slot & RING_MASK];
            if w_next == 0 {
                st.bail = true;
            } else {
                let t2 = w_next.trailing_zeros() as usize;
                let span = (64 - tz) + t2;
                if span > 22 {
                    st.bail = true;
                } else {
                    let lo_bits = if tz == 63 { 0u64 } else { o_cur >> (tz + 1) };
                    let combined = lo_bits | (o_next << (63 - tz));
                    let total = _bzhi_u64(combined, span as u32);
                    if total <= CAP as u64 {
                        unsafe {
                            *(out_a as *mut u8) = total as u8;
                            *(out_a as *mut u8).add(1) = c_byte as u8;
                            out_a = out_a.add(1);
                            *cnt_ptr.add(c_byte as usize) += total as u32;
                        }
                    } else {
                        long_inline!(c_byte, total);
                    }
                    st.m_slot = next_slot;
                    w = w_next & (w_next - 1);
                    tz = t2;
                    after = o_next >> 1;
                    spw = unsafe { ring_base.add((next_slot & RING_MASK) * 64) };
                    if st.h_slot < next_slot + 2 {
                        crossed_low = true;
                    }
                }
            }
        }

        // 3. Finish Huff shift + 32-bit store + slot commit!
        let c_h = (e >> CNT_SH) as usize;
        if c_h != 0 {
            let b = e & 15;
            buf <<= e & 63;
            live -= b;
            unsafe {
                (h_ptr as *mut u32).write_unaligned(e >> SYM1);
                h_ptr = h_ptr.add(c_h);
            }
            rem_b -= c_h;
            if h_ptr >= h_commit_ptr {
                let hs = st.h_slot;
                let sidx = hs & RING_MASK;
                let (l64, o64) = unsafe { bitmap64_u8(ring_base.add(sidx * 64)) };
                st.lit_ring[sidx] = l64;
                st.one_ring[sidx] = o64;
                let nhs = hs + 1;
                st.h_slot = nhs;
                if h_commit_ptr == ring_end {
                    let ovf = unsafe { h_ptr.offset_from(ring_end) as usize };
                    if ovf > 0 {
                        // Single-step ovf is at most 2 bytes (`c_h <= 3`). Copy 4 bytes inline!
                        unsafe {
                            let w32 = (ring_end as *const u32).read_unaligned();
                            (ring_base as *mut u32).write_unaligned(w32);
                        }
                    }
                    h_ptr = unsafe { ring_base.add(ovf) };
                    h_commit_ptr = unsafe { ring_base.add(64) };
                } else {
                    h_commit_ptr = unsafe { h_commit_ptr.add(64) };
                }
                if nhs * 64 > st.max_syms_allowed {
                    st.bail = true;
                    break;
                }
                if nhs >= st.m_slot + (RING_SLOTS - 2) {
                    break;
                }
            }
            if st.bail || crossed_low {
                break;
            }
        } else {
            st.slow_e = e;
            ret = 1;
            break;
        }
    }

    st.r.buf = buf;
    st.r.live = live;
    st.r.pos = unsafe { src.offset_from(st.data_ptr) as usize };
    st.rem_in_run = rem_b;
    st.h_pos = unsafe { h_ptr.offset_from(ring_base) as usize };
    st.h_next_commit = unsafe { h_commit_ptr.offset_from(ring_base) as usize };
    unsafe {
        _mm_storeu_si128(st.f0.as_mut_ptr() as *mut __m128i, f0);
        _mm_storeu_si128(st.f1.as_mut_ptr() as *mut __m128i, f1);
    }
    st.w = w;
    st.after = after;
    st.tz = tz;
    st.out_a = out_a;
    ret
}

/// Strictly zero-call register-resident solo Huff ring filler (for `F1` and `A1` warmup/refill).
/// Returns `0` when `h_pos >= stop_pos` or `rem_in_run < 12`, `1` on `c == 0`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn huff_fill_ring_v3(st: &mut A1RingState) -> u8 {
    if st.rem_in_run < 12 || st.h_pos >= st.h_next_commit {
        return 0;
    }
    let lut = st.lut;
    let ring_base = st.ring.as_mut_ptr();
    let mut buf = st.r.buf;
    let mut live = st.r.live;
    let mut src = unsafe { st.data_ptr.add(st.r.pos) };
    let mut h_ptr = unsafe { ring_base.add(st.h_pos) };
    let stop_ptr = unsafe { ring_base.add(st.h_next_commit) };
    let end_run = unsafe { h_ptr.add(st.rem_in_run) };
    let lim_run = unsafe { end_run.sub(12) };
    let mut ret = 0u8;

    'fill: while h_ptr <= lim_run && h_ptr < stop_ptr {
        macro_rules! hs {
            ($rf:expr) => {{
                let e = unsafe { *lut.add((buf >> (64 - LUT_BITS)) as usize) };
                if $rf {
                    unsafe { refill_ptr(&mut buf, &mut src, &mut live) };
                }
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    buf <<= e & 63;
                    live -= e & 15;
                    unsafe {
                        (h_ptr as *mut u32).write_unaligned(e >> SYM1);
                        h_ptr = h_ptr.add(c);
                    }
                } else {
                    st.slow_e = e;
                    ret = 1;
                    break 'fill;
                }
            }};
        }
        hs!(false);
        hs!(false);
        hs!(false);
        hs!(true);
    }

    st.r.buf = buf;
    st.r.live = live;
    st.r.pos = unsafe { src.offset_from(st.data_ptr) as usize };
    st.rem_in_run = unsafe { end_run.offset_from(h_ptr) as usize };
    st.h_pos = unsafe { h_ptr.offset_from(ring_base) as usize };
    ret
}

/// Zero-call solo MTF slot drainer on `A1RingState` (drains up to `target_m` or EOB `end_slot`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn a1_mtf_drain_v3(
    st: &mut A1RingState,
    target_m: usize,
    h_done: bool,
    end_slot: usize,
    end_off: usize,
) -> bool {
    use std::arch::x86_64::*;
    let ring_base = st.ring.as_mut_ptr();
    let cnt_ptr = st.cnt_a.as_mut_ptr();
    let tail_ptr = st.tail.as_mut_ptr();
    let steps = STEPS.as_ptr();
    let mut f0 = unsafe { _mm_loadu_si128(st.f0.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_loadu_si128(st.f1.as_ptr() as *const __m128i) };
    let mut m_slot = st.m_slot;
    let mut w = st.w;
    let mut after = st.after;
    let mut tz = st.tz;
    let mut spw = unsafe { ring_base.add((m_slot & RING_MASK) * 64) };
    let mut out_a = st.out_a;
    let out_end_guard = st.out_end_guard;
    let mut m_done = false;

    let idx_v = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );

    macro_rules! long_inline {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let recs = total.div_ceil(CAP as u64);
            let more = recs.saturating_sub(1) as usize;
            st.big += total;
            if more > st.slack || st.big > st.max_len {
                st.bail = true;
            } else {
                st.slack -= more;
                unsafe { *cnt_ptr.add(c as usize) += total as u32 };
                let mut left = total;
                while left > 0 {
                    if out_a >= out_end_guard {
                        st.bail = true;
                        break;
                    }
                    let len = left.min(CAP as u64);
                    unsafe {
                        *out_a = ((c << 8) | len) as u16;
                        out_a = out_a.add(1);
                    }
                    left -= len;
                }
            }
        }};
    }

    while !m_done && !st.bail && (h_done || m_slot < target_m) {
        let s = unsafe { *spw.add(tz) } as usize;
        if s < 33 {
            let t = unsafe { steps.add(s - 1) };
            let (nf0, nf1) = unsafe {
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                (
                    _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b)),
                    _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d)),
                )
            };
            f0 = nf0;
            f1 = nf1;
        } else {
            let v = unsafe { runs::second(tail_ptr, (s - 1).min(255) - 32, f1, idx_v) };
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        }
        let c = _mm_cvtsi128_si32(f0) as u8 as u64;
        if w != 0 {
            let t2 = w.trailing_zeros() as usize;
            w &= w - 1;
            let total = _bzhi_u64(after, t2 as u32) >> tz;
            if total <= CAP as u64 {
                if out_a >= out_end_guard {
                    st.bail = true;
                    break;
                }
                unsafe {
                    *(out_a as *mut u8) = total as u8;
                    *(out_a as *mut u8).add(1) = c as u8;
                    out_a = out_a.add(1);
                    *cnt_ptr.add(c as usize) += total as u32;
                }
            } else if t2 - tz > 22 {
                st.bail = true;
                break;
            } else {
                long_inline!(c, total);
            }
            tz = t2;
        } else {
            let o_cur = st.one_ring[m_slot & RING_MASK];
            if h_done && m_slot == end_slot {
                let span = end_off - tz;
                if span > 22 {
                    st.bail = true;
                    break;
                }
                let total = _bzhi_u64(after, end_off as u32) >> tz;
                if total <= CAP as u64 {
                    if out_a >= out_end_guard {
                        st.bail = true;
                        break;
                    }
                    unsafe {
                        *(out_a as *mut u8) = total as u8;
                        *(out_a as *mut u8).add(1) = c as u8;
                        out_a = out_a.add(1);
                        *cnt_ptr.add(c as usize) += total as u32;
                    }
                } else {
                    long_inline!(c, total);
                }
                m_done = true;
            } else {
                let next_slot = m_slot + 1;
                let w_next = st.lit_ring[next_slot & RING_MASK];
                let o_next = st.one_ring[next_slot & RING_MASK];
                if w_next != 0 {
                    let t2 = w_next.trailing_zeros() as usize;
                    let span = (64 - tz) + t2;
                    if span > 22 {
                        st.bail = true;
                        break;
                    }
                    let lo_bits = if tz == 63 { 0u64 } else { o_cur >> (tz + 1) };
                    let combined = lo_bits | (o_next << (63 - tz));
                    let total = _bzhi_u64(combined, span as u32);
                    if total <= CAP as u64 {
                        if out_a >= out_end_guard {
                            st.bail = true;
                            break;
                        }
                        unsafe {
                            *(out_a as *mut u8) = total as u8;
                            *(out_a as *mut u8).add(1) = c as u8;
                            out_a = out_a.add(1);
                            *cnt_ptr.add(c as usize) += total as u32;
                        }
                    } else {
                        long_inline!(c, total);
                    }
                    m_slot = next_slot;
                    w = w_next & (w_next - 1);
                    tz = t2;
                    after = o_next >> 1;
                    spw = unsafe { ring_base.add((m_slot & RING_MASK) * 64) };
                } else if h_done && next_slot == end_slot {
                    let span = (64 - tz) + end_off;
                    if span > 22 {
                        st.bail = true;
                        break;
                    }
                    let lo_bits = if tz == 63 { 0u64 } else { o_cur >> (tz + 1) };
                    let combined = lo_bits | (o_next << (63 - tz));
                    let total = _bzhi_u64(combined, span as u32);
                    if total <= CAP as u64 {
                        if out_a >= out_end_guard {
                            st.bail = true;
                            break;
                        }
                        unsafe {
                            *(out_a as *mut u8) = total as u8;
                            *(out_a as *mut u8).add(1) = c as u8;
                            out_a = out_a.add(1);
                            *cnt_ptr.add(c as usize) += total as u32;
                        }
                    } else {
                        long_inline!(c, total);
                    }
                    m_done = true;
                } else {
                    st.bail = true;
                    break;
                }
            }
        }
    }

    unsafe {
        _mm_storeu_si128(st.f0.as_mut_ptr() as *mut __m128i, f0);
        _mm_storeu_si128(st.f1.as_mut_ptr() as *mut __m128i, f1);
    }
    st.m_slot = m_slot;
    st.w = w;
    st.after = after;
    st.tz = tz;
    st.out_a = out_a;
    m_done
}

#[cfg(target_arch = "x86_64")]
#[allow(clippy::too_many_arguments)]
fn a1_ring_try_block(
    tables: &[Huff; MAX_GROUPS],
    sel_runs: &[(u8, u16)],
    r_in: Reg,
    data: &[u8],
    seq_to_unseq: &[u8; 256],
    max_len: usize,
    out_runs: &mut Runs,
    interleave: bool,
) -> Option<(usize, Reg)> {
    if max_len >= (1 << 24) || sel_runs.is_empty() {
        return None;
    }
    let max_syms_allowed = (3 * max_len) / 4;
    if max_syms_allowed < 256 {
        return None;
    }
    let data_len = data.len();
    if r_in.pos.saturating_add((sel_runs[0].1 as usize) * 125 + 16) > data_len {
        return None;
    }

    let slack_init = max_len / CAP as usize + 1;
    out_runs.trusted = false;
    out_runs.len = 0;
    out_runs.runs.clear();
    out_runs.runs.reserve(max_syms_allowed.min(max_len) + slack_init + 64);
    let out0 = out_runs.runs.as_mut_ptr();
    let out_end_guard = unsafe { out0.add(out_runs.runs.capacity() - 16) };

    let mut st = A1RingState {
        cnt_a: [0u32; 256],
        ring: [0u8; RING_BYTES + 32],
        tail: [0u8; 224],
        _pad_tail: [0u8; 32],
        f0: [0u8; 16],
        f1: [0u8; 16],
        lit_ring: [0u64; RING_SLOTS],
        one_ring: [0u64; RING_SLOTS],
        lut: tables[sel_runs[0].0 as usize].lut.as_ptr(),
        data_ptr: data.as_ptr(),
        r: r_in,
        rem_in_run: (sel_runs[0].1 as usize) * GROUP,
        h_slot: 0,
        h_pos: 0,
        h_next_commit: 64,
        max_syms_allowed,
        slow_e: 0,
        out_a: out0,
        out_end_guard,
        m_slot: 0,
        w: 0,
        after: 0,
        tz: 0,
        slack: slack_init,
        big: 0,
        max_len: max_len as u64,
        bail: false,
    };
    st.f0.copy_from_slice(&seq_to_unseq[0..16]);
    st.f1.copy_from_slice(&seq_to_unseq[16..32]);
    st.tail.copy_from_slice(&seq_to_unseq[32..256]);
    st.r.refill(data);

    let mut run_idx = 0usize;
    let mut cur_t = &tables[sel_runs[0].0 as usize];
    let mut cur_eob = cur_t.eob_sym();
    let mut h_done = false;

    macro_rules! commit_h {
        () => {{
            let ring_base = st.ring.as_mut_ptr();
            while st.h_pos >= st.h_next_commit {
                let sidx = st.h_slot & RING_MASK;
                let (l64, o64) = unsafe { bitmap64_u8(ring_base.add(sidx * 64)) };
                st.lit_ring[sidx] = l64;
                st.one_ring[sidx] = o64;
                st.h_slot += 1;
                if st.h_next_commit == RING_BYTES {
                    let ovf = st.h_pos - RING_BYTES;
                    if ovf > 0 {
                        unsafe {
                            std::ptr::copy_nonoverlapping(ring_base.add(RING_BYTES), ring_base, ovf);
                        }
                    }
                    st.h_pos = ovf;
                    st.h_next_commit = 64;
                } else {
                    st.h_next_commit += 64;
                }
                if st.h_slot * 64 > st.max_syms_allowed {
                    return None;
                }
            }
        }};
    }

    macro_rules! next_sel {
        () => {{
            run_idx += 1;
            if run_idx >= sel_runs.len() {
                return None;
            }
            let (g, n) = sel_runs[run_idx];
            st.rem_in_run = (n as usize) * GROUP;
            cur_t = &tables[g as usize];
            st.lut = cur_t.lut.as_ptr();
            cur_eob = cur_t.eob_sym();
            if st.r.pos.saturating_add((n as usize) * 125 + 16) > data_len {
                return None;
            }
            st.r.refill(data);
        }};
    }

    macro_rules! huff_fill_until {
        ($target_slot:expr) => {{
            let tgt_slot: usize = $target_slot;
            while st.h_slot < tgt_slot && !h_done {
                if st.rem_in_run == 0 {
                    next_sel!();
                }
                let stop_pos = st.h_next_commit;
                let ring_base = st.ring.as_mut_ptr();
                {
                    while st.rem_in_run >= 12 && st.h_pos < stop_pos && !h_done {
                        if st.r.live < 46 {
                            st.r.refill(data);
                        }
                        let code = unsafe { huff_fill_ring_v3(&mut st) };
                        if code == 1 {
                            let e = st.slow_e;
                            if (e & SYM256) != 0 {
                                return None;
                            }
                            let (res, after_r) = cur_t.decode_entry_slow(e, st.r, data);
                            st.r = after_r;
                            match res {
                                Ok(s) if s == cur_eob => {
                                    h_done = true;
                                    break;
                                }
                                Ok(s) if s > 255 => return None,
                                Ok(s) => {
                                    unsafe { *ring_base.add(st.h_pos) = s as u8 };
                                    st.h_pos += 1;
                                    st.rem_in_run -= 1;
                                }
                                Err(_) => return None,
                            }
                        } else {
                            break;
                        }
                    }
                }
                while st.rem_in_run > 0 && st.h_pos < stop_pos && !h_done {
                    if st.r.live < LUT_BITS {
                        st.r.refill(data);
                    }
                    let e = unsafe { *st.lut.add(st.r.peek_live(LUT_BITS) as usize) };
                    let c = (e >> CNT_SH) as usize;
                    if c != 0 && st.rem_in_run >= 3 {
                        st.r.skip_short_shl_low4(e);
                        unsafe {
                            (ring_base.add(st.h_pos) as *mut u32).write_unaligned(e >> SYM1);
                        }
                        st.h_pos += c;
                        st.rem_in_run -= c;
                    } else if c != 0 {
                        let s = (e >> SYM1) as u8;
                        st.r.skip_short(cur_t.sym_len[s as usize] as u32);
                        unsafe { *ring_base.add(st.h_pos) = s };
                        st.h_pos += 1;
                        st.rem_in_run -= 1;
                    } else if (e & SYM256) != 0 {
                        return None;
                    } else {
                        let (res, after_r) = cur_t.decode_entry_slow(e, st.r, data);
                        st.r = after_r;
                        match res {
                            Ok(s) if s == cur_eob => {
                                h_done = true;
                                break;
                            }
                            Ok(s) if s > 255 => return None,
                            Ok(s) => {
                                unsafe { *ring_base.add(st.h_pos) = s as u8 };
                                st.h_pos += 1;
                                st.rem_in_run -= 1;
                            }
                            Err(_) => return None,
                        }
                    }
                }
                commit_h!();
            }
        }};
    }

    // Warmup 4 slots (256 syms)
    huff_fill_until!(4);
    if h_done {
        return None;
    }
    let warmup_runs = (!st.lit_ring[0]).count_ones() + (!st.lit_ring[1]).count_ones();
    if warmup_runs < 4 {
        return None;
    }

    // Opening run of MTF
    let w0 = st.lit_ring[0];
    if w0 == 0 {
        return None;
    }
    let first_tz = w0.trailing_zeros() as usize;
    if first_tz > 21 {
        return None;
    }
    st.w = w0 & (w0 - 1);
    let open_len = (st.one_ring[0] & ((1u64 << (first_tz as u32 + 1)) - 1)) - 1;
    if open_len > 0 {
        let c = seq_to_unseq[0] as u64;
        let recs = open_len.div_ceil(CAP as u64);
        let more = recs.saturating_sub(1) as usize;
        st.big += open_len;
        if more > st.slack || st.big > st.max_len {
            return None;
        }
        st.slack -= more;
        st.cnt_a[c as usize] += open_len as u32;
        let mut left = open_len;
        while left > 0 {
            let len = left.min(CAP as u64);
            unsafe {
                *st.out_a = ((c << 8) | len) as u16;
                st.out_a = st.out_a.add(1);
            }
            left -= len;
        }
    }
    st.tz = first_tz;
    st.after = st.one_ring[0] >> 1;

    while !h_done {
        if st.bail {
            return None;
        }
        if !interleave {
            // `F1_seq_chunk`: fill up to 14 slots ahead, then drain 12 slots SERIALLY!
            huff_fill_until!(st.m_slot + 14);
            if h_done {
                break;
            }
            let target_m = st.h_slot - 2;
            unsafe { a1_mtf_drain_v3(&mut st, target_m, false, 0, 0) };
            continue;
        }

        // `A1_ring_coexec`: keep ring in `[m_slot + 2, m_slot + 13]` and run ZERO-CALL co-loop!
        if st.h_slot < st.m_slot + 2 {
            huff_fill_until!(st.m_slot + 4);
            if h_done {
                break;
            }
        }
        if st.h_slot >= st.m_slot + (RING_SLOTS - 2) {
            let tgt = st.m_slot + 4;
            unsafe { a1_mtf_drain_v3(&mut st, tgt, false, 0, 0) };
            continue;
        }
        if st.rem_in_run == 0 {
            next_sel!();
        }
        if st.rem_in_run < 3 || st.out_a >= unsafe { out_end_guard.sub(16) } {
            huff_fill_until!(st.h_slot + 1);
            continue;
        }
        if st.r.live < 46 {
            st.r.refill(data);
        }
        let code = unsafe { coexec_a1_leaf_v3(&mut st) };
        if st.bail {
            return None;
        }
        if code == 1 {
            let e = st.slow_e;
            if (e & SYM256) != 0 {
                return None;
            }
            let (res, after_r) = cur_t.decode_entry_slow(e, st.r, data);
            st.r = after_r;
            match res {
                Ok(s) if s == cur_eob => {
                    break;
                }
                Ok(s) if s > 255 => return None,
                Ok(s) => {
                    unsafe { *st.ring.as_mut_ptr().add(st.h_pos) = s as u8 };
                    st.h_pos += 1;
                    st.rem_in_run -= 1;
                    commit_h!();
                }
                Err(_) => return None,
            }
        }
    }

    if st.bail {
        return None;
    }
    commit_h!();
    while st.h_slot >= st.m_slot + RING_SLOTS {
        let tgt = st.m_slot + 4;
        unsafe { a1_mtf_drain_v3(&mut st, tgt, false, 0, 0) };
        if st.bail {
            return None;
        }
    }

    let end_slot = st.h_slot;
    let end_off = st.h_pos - (st.h_next_commit - 64);
    let last_idx = end_slot & RING_MASK;
    let last_ptr = unsafe { st.ring.as_ptr().add(last_idx * 64) };
    let (mut l64, mut o64) = (0u64, 0u64);
    for t in 0..end_off {
        let s = unsafe { *last_ptr.add(t) };
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << end_off;
    st.lit_ring[last_idx] = l64;
    st.one_ring[last_idx] = o64;

    let done = unsafe { a1_mtf_drain_v3(&mut st, usize::MAX, true, end_slot, end_off) };
    if !done || st.bail {
        return None;
    }
    let n_rows: u64 = st.cnt_a.iter().map(|&x| x as u64).sum();
    if n_rows > max_len as u64 {
        return None;
    }
    let n = n_rows as usize;
    unsafe { out_runs.runs.set_len(st.out_a.offset_from(out0) as usize) };
    out_runs.counts = st.cnt_a;
    out_runs.trusted = n < (1 << 24);
    out_runs.len = n;
    Some((n, st.r))
}

// ============================================================================
// High-Level Stage Runners (`C0`, `F1`, `A1`, `A2`, `A3`) & Digest Check
// ============================================================================

#[inline]
fn fold_runs_digest(h: &mut u64, r: &Runs, n: usize, crc_val: u32, orig_ptr: u32) {
    *h = h.wrapping_mul(0x100000001b3) ^ (n as u64) ^ ((crc_val as u64) << 32) ^ (orig_ptr as u64);
    for &rec in &r.runs {
        *h = h.wrapping_mul(0x100000001b3) ^ (rec as u64);
    }
    for &c in &r.counts {
        *h = h.wrapping_mul(0x100000001b3) ^ (c as u64);
    }
}

#[inline]
fn fold_col_digest(h: &mut u64, ll: &[u8], counts: &[u32; 256], crc_val: u32, orig_ptr: u32) {
    *h = h.wrapping_mul(0x100000001b3)
        ^ (ll.len() as u64)
        ^ ((crc_val as u64) << 32)
        ^ (orig_ptr as u64);
    let mut i = 0;
    while i + 8 <= ll.len() {
        let w = u64::from_le_bytes(ll[i..i + 8].try_into().unwrap());
        *h = h.wrapping_mul(0x100000001b3) ^ w;
        i += 8;
    }
    while i < ll.len() {
        *h = h.wrapping_mul(0x100000001b3) ^ (ll[i] as u64);
        i += 1;
    }
    for &c in counts {
        *h = h.wrapping_mul(0x100000001b3) ^ (c as u64);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageArm {
    C0ProdU8,
    F1SeqChunk,
    A1RingCoexec,
    A2InterblockCoexec,
    A3Raw2lHuff,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StageSummary {
    pub blocks: usize,
    pub runs_blocks: usize,
    pub col_blocks: usize,
    pub total_rows: usize,
    pub digest: u64,
    pub fast_blocks: usize,
    pub fallback_blocks: usize,
}

pub fn run_stage_stream(
    data: &[u8],
    arm: StageArm,
    sc: &mut CoexecScratch,
    k: Kernels,
    compute_digest: bool,
) -> Result<StageSummary, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    match arm {
        StageArm::C0ProdU8 => run_stage_c0(data, sc, k, compute_digest),
        StageArm::F1SeqChunk => run_stage_single_block_fast(data, sc, k, compute_digest, false),
        StageArm::A1RingCoexec => run_stage_single_block_fast(data, sc, k, compute_digest, true),
        StageArm::A2InterblockCoexec => run_stage_a2(data, sc, k, compute_digest),
        StageArm::A3Raw2lHuff => run_stage_a3(data, sc, k, compute_digest),
    }
}

fn finish_compact_block(
    blk: &CompactSymbols,
    runs_out: &mut Runs,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    k: Kernels,
    sum: &mut StageSummary,
    compute_digest: bool,
) -> Result<(), ErrorKind> {
    sum.blocks += 1;
    if runs::takes_runs_compact(blk) {
        let n = runs::front_compact(blk, runs_out, k)?;
        if blk.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        sum.runs_blocks += 1;
        sum.total_rows += n;
        if compute_digest {
            fold_runs_digest(&mut sum.digest, runs_out, n, blk.crc, blk.orig_ptr);
        }
    } else {
        let n = mtf::mtf_compact(blk, ll, counts, k)?;
        if blk.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        sum.col_blocks += 1;
        sum.total_rows += n;
        if compute_digest {
            fold_col_digest(&mut sum.digest, &ll[..n], counts, blk.crc, blk.orig_ptr);
        }
    }
    Ok(())
}

fn run_stage_c0(
    data: &[u8],
    sc: &mut CoexecScratch,
    k: Kernels,
    compute_digest: bool,
) -> Result<StageSummary, ErrorKind> {
    let mut sum = StageSummary {
        digest: 0xcbf29ce484222325,
        ..Default::default()
    };
    let mut br = Bits::at(data, 0);
    while !at_end(&br, data) {
        let level = read_stream_header(&mut br)?;
        loop {
            let syms_in = std::mem::take(&mut sc.syms_a);
            match block::read_item_compact_with_scratch(&mut br, level, syms_in, &mut sc.scan_a) {
                Ok((CompactItem::End(_), ret_s)) => {
                    if let Some(s) = ret_s {
                        sc.syms_a = s;
                    }
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    align_byte(&mut br);
                    break;
                }
                Ok((CompactItem::Block(mut blk), _)) => {
                    if br.overran() {
                        sc.syms_a = blk.syms;
                        return Err(ErrorKind::Truncated);
                    }
                    let res = finish_compact_block(
                        &blk,
                        &mut sc.runs_a,
                        &mut sc.ll,
                        &mut sc.counts,
                        k,
                        &mut sum,
                        compute_digest,
                    );
                    sc.syms_a = std::mem::take(&mut blk.syms);
                    res?;
                }
                Err((err, s)) => {
                    sc.syms_a = s;
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(err);
                }
            }
        }
    }
    Ok(sum)
}

fn run_stage_single_block_fast(
    data: &[u8],
    sc: &mut CoexecScratch,
    k: Kernels,
    compute_digest: bool,
    interleave: bool,
) -> Result<StageSummary, ErrorKind> {
    let fast_ok = has_fast_isa() && k.avx2;
    let mut sum = StageSummary {
        digest: 0xcbf29ce484222325,
        ..Default::default()
    };
    let mut br = Bits::at(data, 0);
    while !at_end(&br, data) {
        let level = read_stream_header(&mut br)?;
        loop {
            match read_block_header(&mut br, level, &mut sc.scan_a) {
                Ok(ParsedHeader::End(_)) => {
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    align_byte(&mut br);
                    break;
                }
                Ok(ParsedHeader::Block {
                    crc: blk_crc,
                    orig_ptr,
                    seq_to_unseq,
                    eob,
                    max_len,
                    n_runs,
                    r,
                }) => {
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    #[cfg(target_arch = "x86_64")]
                    if fast_ok {
                        if let Some((n, r_after)) = a1_ring_try_block(
                            &sc.scan_a.tables,
                            &sc.scan_a.runs[..n_runs],
                            r,
                            data,
                            &seq_to_unseq,
                            max_len,
                            &mut sc.runs_a,
                            interleave,
                        ) {
                            br.set(r_after);
                            if br.overran() {
                                return Err(ErrorKind::Truncated);
                            }
                            if orig_ptr as usize >= n {
                                return Err(ErrorKind::BadOrigPtr);
                            }
                            sum.blocks += 1;
                            sum.runs_blocks += 1;
                            sum.fast_blocks += 1;
                            sum.total_rows += n;
                            if compute_digest {
                                fold_runs_digest(&mut sum.digest, &sc.runs_a, n, blk_crc, orig_ptr);
                            }
                            continue;
                        }
                    }
                    sc.syms_a.clear();
                    if sc.syms_a.bytes.capacity() < MAX_SYMS {
                        sc.syms_a.bytes.reserve(MAX_SYMS);
                    }
                    let (res, r_after) = block::decode_runs(
                        &sc.scan_a.tables,
                        &sc.scan_a.runs[..n_runs],
                        r,
                        data,
                        &mut sc.scan_a.chunk,
                        &mut sc.scan_a.patches,
                        &mut sc.syms_a,
                    );
                    br.set(r_after);
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    res?;
                    sum.fallback_blocks += 1;
                    let blk = CompactSymbols {
                        crc: blk_crc,
                        orig_ptr,
                        seq_to_unseq,
                        syms: std::mem::take(&mut sc.syms_a),
                        eob,
                        max_len,
                    };
                    let f_res = finish_compact_block(
                        &blk,
                        &mut sc.runs_a,
                        &mut sc.ll,
                        &mut sc.counts,
                        k,
                        &mut sum,
                        compute_digest,
                    );
                    sc.syms_a = blk.syms;
                    f_res?;
                }
                Err(err) => {
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(err);
                }
            }
        }
    }
    Ok(sum)
}

fn run_stage_a2(
    data: &[u8],
    sc: &mut CoexecScratch,
    k: Kernels,
    compute_digest: bool,
) -> Result<StageSummary, ErrorKind> {
    let fast_ok = has_fast_isa() && k.avx2;
    let mut sum = StageSummary {
        digest: 0xcbf29ce484222325,
        ..Default::default()
    };
    let mut br = Bits::at(data, 0);
    let mut pending_a: Option<CompactSymbols> = None;

    while !at_end(&br, data) {
        let level = read_stream_header(&mut br)?;
        loop {
            match read_block_header(&mut br, level, &mut sc.scan_b) {
                Ok(ParsedHeader::End(_)) => {
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    if let Some(mut blk_a) = pending_a.take() {
                        let res = finish_compact_block(
                            &blk_a,
                            &mut sc.runs_a,
                            &mut sc.ll,
                            &mut sc.counts,
                            k,
                            &mut sum,
                            compute_digest,
                        );
                        sc.syms_a = std::mem::take(&mut blk_a.syms);
                        res?;
                    }
                    align_byte(&mut br);
                    break;
                }
                Ok(ParsedHeader::Block {
                    crc: crc_b,
                    orig_ptr: orig_b,
                    seq_to_unseq: s2u_b,
                    eob: eob_b,
                    max_len: max_b,
                    n_runs: n_runs_b,
                    r: r_b,
                }) => {
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    #[cfg(target_arch = "x86_64")]
                    if fast_ok {
                        if let Some(mut blk_a) = pending_a.take() {
                            let can_coexec = runs::takes_runs_compact(&blk_a)
                                && blk_a.syms.pos256.is_empty()
                                && blk_a.syms.bytes.len() < (1 << 24)
                                && blk_a.max_len < (1 << 31);
                            if can_coexec {
                                let (a_res, b_res, r_after_b) = coexec_a2_block_pair(
                                    &blk_a,
                                    &mut sc.runs_a,
                                    &sc.scan_b.tables,
                                    &sc.scan_b.runs[..n_runs_b],
                                    r_b,
                                    data,
                                    &mut sc.syms_b,
                                );
                                br.set(r_after_b);
                                let a_crc = blk_a.crc;
                                let a_orig = blk_a.orig_ptr;
                                sc.syms_a = std::mem::take(&mut blk_a.syms);
                                let n_a = a_res?;
                                if a_orig as usize >= n_a {
                                    return Err(ErrorKind::BadOrigPtr);
                                }
                                sum.blocks += 1;
                                sum.runs_blocks += 1;
                                sum.fast_blocks += 1;
                                sum.total_rows += n_a;
                                if compute_digest {
                                    fold_runs_digest(
                                        &mut sum.digest,
                                        &sc.runs_a,
                                        n_a,
                                        a_crc,
                                        a_orig,
                                    );
                                }
                                if br.overran() {
                                    return Err(ErrorKind::Truncated);
                                }
                                b_res?;
                                let blk_b = CompactSymbols {
                                    crc: crc_b,
                                    orig_ptr: orig_b,
                                    seq_to_unseq: s2u_b,
                                    syms: std::mem::take(&mut sc.syms_b),
                                    eob: eob_b,
                                    max_len: max_b,
                                };
                                sc.syms_b = std::mem::take(&mut sc.syms_a);
                                pending_a = Some(blk_b);
                                continue;
                            } else {
                                let res = finish_compact_block(
                                    &blk_a,
                                    &mut sc.runs_a,
                                    &mut sc.ll,
                                    &mut sc.counts,
                                    k,
                                    &mut sum,
                                    compute_digest,
                                );
                                sc.syms_a = std::mem::take(&mut blk_a.syms);
                                res?;
                                sum.fallback_blocks += 1;
                            }
                        }
                    } else if let Some(mut blk_a) = pending_a.take() {
                        let res = finish_compact_block(
                            &blk_a,
                            &mut sc.runs_a,
                            &mut sc.ll,
                            &mut sc.counts,
                            k,
                            &mut sum,
                            compute_digest,
                        );
                        sc.syms_a = std::mem::take(&mut blk_a.syms);
                        res?;
                    }

                    sc.syms_b.clear();
                    if sc.syms_b.bytes.capacity() < MAX_SYMS + 64 {
                        sc.syms_b.bytes.reserve(MAX_SYMS + 64);
                    }
                    let (res, r_after) = block::decode_runs(
                        &sc.scan_b.tables,
                        &sc.scan_b.runs[..n_runs_b],
                        r_b,
                        data,
                        &mut sc.scan_b.chunk,
                        &mut sc.scan_b.patches,
                        &mut sc.syms_b,
                    );
                    br.set(r_after);
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    res?;
                    let blk_b = CompactSymbols {
                        crc: crc_b,
                        orig_ptr: orig_b,
                        seq_to_unseq: s2u_b,
                        syms: std::mem::take(&mut sc.syms_b),
                        eob: eob_b,
                        max_len: max_b,
                    };
                    sc.syms_b = std::mem::take(&mut sc.syms_a);
                    pending_a = Some(blk_b);
                }
                Err(err) => {
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(err);
                }
            }
        }
    }
    if let Some(mut blk_a) = pending_a.take() {
        let res = finish_compact_block(
            &blk_a,
            &mut sc.runs_a,
            &mut sc.ll,
            &mut sc.counts,
            k,
            &mut sum,
            compute_digest,
        );
        sc.syms_a = std::mem::take(&mut blk_a.syms);
        res?;
    }
    Ok(sum)
}

fn run_stage_a3(
    data: &[u8],
    sc: &mut CoexecScratch,
    k: Kernels,
    compute_digest: bool,
) -> Result<StageSummary, ErrorKind> {
    if !has_fast_isa() || !k.avx2 || data.len() < 128 {
        return run_stage_c0(data, sc, k, compute_digest);
    }
    let mut cands = Vec::new();
    crate::pooled::find_blocks_pub(data, &mut cands);
    if cands.len() < 2 {
        return run_stage_c0(data, sc, k, compute_digest);
    }
    let mut last_lv = 9u32;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&bit| {
            if let Some(l) = header_level(data, bit) {
                last_lv = l;
            }
            last_lv
        })
        .collect();

    let mut br_check = Bits::at(data, 0);
    let lv0 = read_stream_header(&mut br_check)?;
    if br_check.bit_pos() != cands[0] || levels[0] != lv0 {
        return run_stage_c0(data, sc, k, compute_digest);
    }

    let mut sum = StageSummary {
        digest: 0xcbf29ce484222325,
        ..Default::default()
    };
    let mut expected_bit = cands[0];
    let mut expected_lv = lv0;
    let mut ci = 0usize;

    while ci < cands.len() {
        while ci < cands.len() && cands[ci] < expected_bit {
            ci += 1;
        }
        if ci >= cands.len() {
            break;
        }
        if cands[ci] != expected_bit {
            let mut br_e = Bits::at(data, expected_bit);
            let magic = (br_e.bits(24) as u64) << 24 | br_e.bits(24) as u64;
            if magic == END_MAGIC {
                let _ = br_e.bits(32);
                if br_e.overran() {
                    return run_stage_c0(data, sc, k, compute_digest);
                }
                align_byte(&mut br_e);
                if at_end(&br_e, data) {
                    break;
                }
                let next_lv = read_stream_header(&mut br_e)?;
                expected_bit = br_e.bit_pos();
                expected_lv = next_lv;
                continue;
            }
            return run_stage_c0(data, sc, k, compute_digest);
        }

        if ci + 1 < cands.len() {
            let bit_a = cands[ci];
            let bit_b = cands[ci + 1];
            let lv_a = expected_lv;
            let lv_b = levels[ci + 1];
            let mut br_a = Bits::at(data, bit_a);
            let mut br_b = Bits::at(data, bit_b);
            let hdr_a = read_block_header(&mut br_a, lv_a, &mut sc.scan_a);
            let hdr_b = read_block_header(&mut br_b, lv_b, &mut sc.scan_b);
            if let (
                Ok(ParsedHeader::Block {
                    crc: crc_a,
                    orig_ptr: orig_a,
                    seq_to_unseq: s2u_a,
                    eob: eob_a,
                    max_len: max_a,
                    n_runs: nr_a,
                    r: mut r_a,
                }),
                Ok(ParsedHeader::Block {
                    crc: crc_b,
                    orig_ptr: orig_b,
                    seq_to_unseq: s2u_b,
                    eob: eob_b,
                    max_len: max_b,
                    n_runs: nr_b,
                    r: mut r_b,
                }),
            ) = (hdr_a, hdr_b)
            {
                sc.syms_a.clear();
                sc.syms_b.clear();
                if sc.syms_a.bytes.capacity() < MAX_SYMS + 64 {
                    sc.syms_a.bytes.reserve(MAX_SYMS + 64);
                }
                if sc.syms_b.bytes.capacity() < MAX_SYMS + 64 {
                    sc.syms_b.bytes.reserve(MAX_SYMS + 64);
                }
                let (res_a, res_b, end_a, end_b) = decode_two_blocks_raw2l(
                    &sc.scan_a.tables,
                    &sc.scan_a.runs[..nr_a],
                    &mut r_a,
                    &mut sc.syms_a,
                    &sc.scan_b.tables,
                    &sc.scan_b.runs[..nr_b],
                    &mut r_b,
                    &mut sc.syms_b,
                    data,
                );
                if res_a.is_ok() {
                    let blk_a = CompactSymbols {
                        crc: crc_a,
                        orig_ptr: orig_a,
                        seq_to_unseq: s2u_a,
                        syms: std::mem::take(&mut sc.syms_a),
                        eob: eob_a,
                        max_len: max_a,
                    };
                    let fa = finish_compact_block(
                        &blk_a,
                        &mut sc.runs_a,
                        &mut sc.ll,
                        &mut sc.counts,
                        k,
                        &mut sum,
                        compute_digest,
                    );
                    sc.syms_a = blk_a.syms;
                    fa?;
                    sum.fast_blocks += 1;
                    expected_bit = end_a;
                    ci += 1;

                    let mut b_accepted = false;
                    if res_b.is_ok() {
                        if expected_bit == bit_b && expected_lv == lv_b {
                            b_accepted = true;
                        } else if expected_bit < bit_b {
                            let mut br_e = Bits::at(data, expected_bit);
                            let magic = (br_e.bits(24) as u64) << 24 | br_e.bits(24) as u64;
                            if magic == END_MAGIC {
                                let _ = br_e.bits(32);
                                align_byte(&mut br_e);
                                if !at_end(&br_e, data) {
                                    if let Ok(nlv) = read_stream_header(&mut br_e) {
                                        if br_e.bit_pos() == bit_b && nlv == lv_b {
                                            expected_lv = nlv;
                                            b_accepted = true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if b_accepted {
                        let blk_b = CompactSymbols {
                            crc: crc_b,
                            orig_ptr: orig_b,
                            seq_to_unseq: s2u_b,
                            syms: std::mem::take(&mut sc.syms_b),
                            eob: eob_b,
                            max_len: max_b,
                        };
                        let fb = finish_compact_block(
                            &blk_b,
                            &mut sc.runs_b,
                            &mut sc.ll,
                            &mut sc.counts,
                            k,
                            &mut sum,
                            compute_digest,
                        );
                        sc.syms_b = blk_b.syms;
                        fb?;
                        sum.fast_blocks += 1;
                        expected_bit = end_b;
                        ci += 1;
                    }
                    continue;
                }
            }
        }

        let mut br_s = Bits::at(data, expected_bit);
        let syms_in = std::mem::take(&mut sc.syms_a);
        match block::read_item_compact_with_scratch(&mut br_s, expected_lv, syms_in, &mut sc.scan_a)
        {
            Ok((CompactItem::Block(mut blk), _)) => {
                if br_s.overran() {
                    sc.syms_a = blk.syms;
                    return Err(ErrorKind::Truncated);
                }
                let res = finish_compact_block(
                    &blk,
                    &mut sc.runs_a,
                    &mut sc.ll,
                    &mut sc.counts,
                    k,
                    &mut sum,
                    compute_digest,
                );
                sc.syms_a = std::mem::take(&mut blk.syms);
                res?;
                sum.fallback_blocks += 1;
                expected_bit = br_s.bit_pos();
                ci += 1;
            }
            _ => return run_stage_c0(data, sc, k, compute_digest),
        }
    }

    let mut br_end = Bits::at(data, expected_bit);
    let magic = (br_end.bits(24) as u64) << 24 | br_end.bits(24) as u64;
    if magic != END_MAGIC {
        return run_stage_c0(data, sc, k, compute_digest);
    }
    let _ = br_end.bits(32);
    if br_end.overran() {
        return Err(ErrorKind::Truncated);
    }
    align_byte(&mut br_end);
    if !at_end(&br_end, data) {
        return run_stage_c0(data, sc, k, compute_digest);
    }
    Ok(sum)
}

// ============================================================================
// End-to-End Whole-Decoder Composition: Sequential (`OpenCells`) & Pool (`PSHL`)
// ============================================================================

fn finish_runs_block<I: InverseBwt>(
    scratch: &mut Scratch<I>,
    n: usize,
    orig_ptr: u32,
    stored_crc: u32,
    k: Kernels,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    if orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    out.clear();
    out.resize(n, 0);
    let done = scratch.inverse.invert_runs(&scratch.runs, n, orig_ptr, out, k);
    if !done {
        return Err(ErrorKind::Internal(
            "the run records don't tile the block".into(),
        ));
    }
    let actual_crc = rle::unrle_in_place(out, &mut scratch.rle_runs, &mut scratch.rle, k)?;
    if actual_crc != stored_crc {
        return Err(ErrorKind::BlockCrc {
            stored: stored_crc,
            computed: actual_crc,
        });
    }
    Ok(actual_crc)
}

pub fn decode_seq_arm<F: FnMut(&[u8])>(
    data: &[u8],
    arm: StageArm,
    k: Kernels,
    mut on_block: F,
) -> Result<(), Error> {
    if data.is_empty() {
        return Err(Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: None,
        });
    }
    if arm == StageArm::C0ProdU8 {
        let mut br = Bits::at(data, 0);
        let mut sc = ScanScratch::default();
        let mut syms = SymBuf::default();
        let mut dec = Scratch::<bwt::OpenCells>::default();
        let mut out_buf = Vec::new();
        let mut block_idx = 0usize;
        while !at_end(&br, data) {
            let level = read_stream_header(&mut br).map_err(|kind| Error {
                kind,
                block: Some(block_idx as u64),
                bit: Some(br.bit_pos()),
            })?;
            let mut combined = 0u32;
            loop {
                match block::read_item_compact_with_scratch(&mut br, level, syms, &mut sc) {
                    Ok((CompactItem::End(stored), ret_s)) => {
                        syms = ret_s.unwrap_or_default();
                        if br.overran() {
                            return Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            });
                        }
                        if combined != stored {
                            return Err(Error {
                                kind: ErrorKind::StreamCrc {
                                    stored,
                                    computed: combined,
                                },
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            });
                        }
                        align_byte(&mut br);
                        break;
                    }
                    Ok((CompactItem::Block(mut blk), _)) => {
                        if br.overran() {
                            return Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            });
                        }
                        let bcrc = blk.crc;
                        let mut ret_syms = SymBuf::default();
                        let res = decode_owned(&mut blk, k, &mut dec, |_n, s| {
                            ret_syms = s;
                            std::mem::take(&mut out_buf)
                        });
                        syms = ret_syms;
                        let bytes = res.map_err(|kind| Error {
                            kind,
                            block: Some(block_idx as u64),
                            bit: Some(br.bit_pos()),
                        })?;
                        on_block(&bytes);
                        out_buf = bytes;
                        combined = combined.rotate_left(1) ^ bcrc;
                        block_idx += 1;
                    }
                    Err((kind, _)) => {
                        let kind = if br.overran() {
                            ErrorKind::Truncated
                        } else {
                            kind
                        };
                        return Err(Error {
                            kind,
                            block: Some(block_idx as u64),
                            bit: Some(br.bit_pos()),
                        });
                    }
                }
            }
        }
        return Ok(());
    }

    if arm == StageArm::A2InterblockCoexec {
        let fast_ok = has_fast_isa() && k.avx2;
        let mut br = Bits::at(data, 0);
        let mut sc = ScanScratch::default();
        let mut syms_a = SymBuf::default();
        syms_a.bytes.reserve(MAX_SYMS + 64);
        let mut syms_b = SymBuf::default();
        syms_b.bytes.reserve(MAX_SYMS + 64);
        let mut dec = Scratch::<bwt::OpenCells>::default();
        let mut out_buf = Vec::new();
        let mut block_idx = 0usize;
        let mut pending_a: Option<CompactSymbols> = None;

        while !at_end(&br, data) {
            let level = read_stream_header(&mut br).map_err(|kind| Error {
                kind,
                block: Some(block_idx as u64),
                bit: Some(br.bit_pos()),
            })?;
            let mut combined = 0u32;
            loop {
                match read_block_header(&mut br, level, &mut sc) {
                    Ok(ParsedHeader::End(stored)) => {
                        if br.overran() {
                            return Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            });
                        }
                        if let Some(mut blk_a) = pending_a.take() {
                            let bcrc = blk_a.crc;
                            let mut ret_s = SymBuf::default();
                            let bytes = decode_owned(&mut blk_a, k, &mut dec, |_n, s| {
                                ret_s = s;
                                std::mem::take(&mut out_buf)
                            })
                            .map_err(|kind| Error {
                                kind,
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            })?;
                            syms_a = ret_s;
                            on_block(&bytes);
                            out_buf = bytes;
                            combined = combined.rotate_left(1) ^ bcrc;
                            block_idx += 1;
                        }
                        if combined != stored {
                            return Err(Error {
                                kind: ErrorKind::StreamCrc {
                                    stored,
                                    computed: combined,
                                },
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            });
                        }
                        align_byte(&mut br);
                        break;
                    }
                    Ok(ParsedHeader::Block {
                        crc: crc_b,
                        orig_ptr: orig_b,
                        seq_to_unseq: s2u_b,
                        eob: eob_b,
                        max_len: max_b,
                        n_runs: n_runs_b,
                        r: r_b,
                    }) => {
                        if br.overran() {
                            return Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            });
                        }
                        #[cfg(target_arch = "x86_64")]
                        if fast_ok {
                            if let Some(mut blk_a) = pending_a.take() {
                                let can_coexec = runs::takes_runs_compact(&blk_a)
                                    && blk_a.syms.pos256.is_empty()
                                    && blk_a.syms.bytes.len() < (1 << 24)
                                    && blk_a.max_len < (1 << 31);
                                if can_coexec {
                                    let (a_res, b_res, r_after_b) = coexec_a2_block_pair(
                                        &blk_a,
                                        &mut dec.runs,
                                        &sc.tables,
                                        &sc.runs[..n_runs_b],
                                        r_b,
                                        data,
                                        &mut syms_b,
                                    );
                                    br.set(r_after_b);
                                    let a_crc = blk_a.crc;
                                    let a_orig = blk_a.orig_ptr;
                                    syms_a = std::mem::take(&mut blk_a.syms);
                                    let n_a = a_res.map_err(|kind| Error {
                                        kind,
                                        block: Some(block_idx as u64),
                                        bit: Some(br.bit_pos()),
                                    })?;
                                    finish_runs_block(&mut dec, n_a, a_orig, a_crc, k, &mut out_buf)
                                        .map_err(|kind| Error {
                                            kind,
                                            block: Some(block_idx as u64),
                                            bit: Some(br.bit_pos()),
                                        })?;
                                    on_block(&out_buf);
                                    combined = combined.rotate_left(1) ^ a_crc;
                                    block_idx += 1;
                                    if br.overran() {
                                        return Err(Error {
                                            kind: ErrorKind::Truncated,
                                            block: Some(block_idx as u64),
                                            bit: Some(br.bit_pos()),
                                        });
                                    }
                                    b_res.map_err(|kind| Error {
                                        kind,
                                        block: Some(block_idx as u64),
                                        bit: Some(br.bit_pos()),
                                    })?;
                                    let blk_b = CompactSymbols {
                                        crc: crc_b,
                                        orig_ptr: orig_b,
                                        seq_to_unseq: s2u_b,
                                        syms: std::mem::take(&mut syms_b),
                                        eob: eob_b,
                                        max_len: max_b,
                                    };
                                    syms_b = std::mem::take(&mut syms_a);
                                    pending_a = Some(blk_b);
                                    continue;
                                } else {
                                    let a_crc = blk_a.crc;
                                    let mut ret_s = SymBuf::default();
                                    let bytes = decode_owned(&mut blk_a, k, &mut dec, |_n, s| {
                                        ret_s = s;
                                        std::mem::take(&mut out_buf)
                                    })
                                    .map_err(|kind| Error {
                                        kind,
                                        block: Some(block_idx as u64),
                                        bit: Some(br.bit_pos()),
                                    })?;
                                    syms_a = ret_s;
                                    on_block(&bytes);
                                    out_buf = bytes;
                                    combined = combined.rotate_left(1) ^ a_crc;
                                    block_idx += 1;
                                }
                            }
                        }
                        if let Some(mut blk_a) = pending_a.take() {
                            let a_crc = blk_a.crc;
                            let mut ret_s = SymBuf::default();
                            let bytes = decode_owned(&mut blk_a, k, &mut dec, |_n, s| {
                                ret_s = s;
                                std::mem::take(&mut out_buf)
                            })
                            .map_err(|kind| Error {
                                kind,
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            })?;
                            syms_a = ret_s;
                            on_block(&bytes);
                            out_buf = bytes;
                            combined = combined.rotate_left(1) ^ a_crc;
                            block_idx += 1;
                        }
                        syms_a.clear();
                        if syms_a.bytes.capacity() < MAX_SYMS + 64 {
                            syms_a.bytes.reserve(MAX_SYMS + 64);
                        }
                        let (res, r_after) = block::decode_runs(
                            &sc.tables,
                            &sc.runs[..n_runs_b],
                            r_b,
                            data,
                            &mut sc.chunk,
                            &mut sc.patches,
                            &mut syms_a,
                        );
                        br.set(r_after);
                        if br.overran() {
                            return Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(block_idx as u64),
                                bit: Some(br.bit_pos()),
                            });
                        }
                        res.map_err(|kind| Error {
                            kind,
                            block: Some(block_idx as u64),
                            bit: Some(br.bit_pos()),
                        })?;
                        pending_a = Some(CompactSymbols {
                            crc: crc_b,
                            orig_ptr: orig_b,
                            seq_to_unseq: s2u_b,
                            syms: std::mem::take(&mut syms_a),
                            eob: eob_b,
                            max_len: max_b,
                        });
                    }
                    Err(kind) => {
                        let kind = if br.overran() {
                            ErrorKind::Truncated
                        } else {
                            kind
                        };
                        return Err(Error {
                            kind,
                            block: Some(block_idx as u64),
                            bit: Some(br.bit_pos()),
                        });
                    }
                }
            }
        }
        return Ok(());
    }

    let interleave = arm == StageArm::A1RingCoexec;
    let fast_ok = has_fast_isa() && k.avx2;
    let mut br = Bits::at(data, 0);
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut dec = Scratch::<bwt::OpenCells>::default();
    let mut out_buf = Vec::new();
    let mut block_idx = 0usize;

    while !at_end(&br, data) {
        let level = read_stream_header(&mut br).map_err(|kind| Error {
            kind,
            block: Some(block_idx as u64),
            bit: Some(br.bit_pos()),
        })?;
        let mut combined = 0u32;
        loop {
            match read_block_header(&mut br, level, &mut sc) {
                Ok(ParsedHeader::End(stored)) => {
                    if br.overran() {
                        return Err(Error {
                            kind: ErrorKind::Truncated,
                            block: Some(block_idx as u64),
                            bit: Some(br.bit_pos()),
                        });
                    }
                    if combined != stored {
                        return Err(Error {
                            kind: ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            },
                            block: Some(block_idx as u64),
                            bit: Some(br.bit_pos()),
                        });
                    }
                    align_byte(&mut br);
                    break;
                }
                Ok(ParsedHeader::Block {
                    crc: bcrc,
                    orig_ptr,
                    seq_to_unseq,
                    eob,
                    max_len,
                    n_runs,
                    r,
                }) => {
                    if br.overran() {
                        return Err(Error {
                            kind: ErrorKind::Truncated,
                            block: Some(block_idx as u64),
                            bit: Some(br.bit_pos()),
                        });
                    }
                    #[cfg(target_arch = "x86_64")]
                    if fast_ok {
                        if let Some((n, r_after)) = a1_ring_try_block(
                            &sc.tables,
                            &sc.runs[..n_runs],
                            r,
                            data,
                            &seq_to_unseq,
                            max_len,
                            &mut dec.runs,
                            interleave,
                        ) {
                            br.set(r_after);
                            if br.overran() {
                                return Err(Error {
                                    kind: ErrorKind::Truncated,
                                    block: Some(block_idx as u64),
                                    bit: Some(br.bit_pos()),
                                });
                            }
                            finish_runs_block(&mut dec, n, orig_ptr, bcrc, k, &mut out_buf)
                                .map_err(|kind| Error {
                                    kind,
                                    block: Some(block_idx as u64),
                                    bit: Some(br.bit_pos()),
                                })?;
                            on_block(&out_buf);
                            combined = combined.rotate_left(1) ^ bcrc;
                            block_idx += 1;
                            continue;
                        }
                    }
                    syms.clear();
                    if syms.bytes.capacity() < MAX_SYMS {
                        syms.bytes.reserve(MAX_SYMS);
                    }
                    let (res, r_after) = block::decode_runs(
                        &sc.tables,
                        &sc.runs[..n_runs],
                        r,
                        data,
                        &mut sc.chunk,
                        &mut sc.patches,
                        &mut syms,
                    );
                    br.set(r_after);
                    if br.overran() {
                        return Err(Error {
                            kind: ErrorKind::Truncated,
                            block: Some(block_idx as u64),
                            bit: Some(br.bit_pos()),
                        });
                    }
                    res.map_err(|kind| Error {
                        kind,
                        block: Some(block_idx as u64),
                        bit: Some(br.bit_pos()),
                    })?;
                    let mut blk = CompactSymbols {
                        crc: bcrc,
                        orig_ptr,
                        seq_to_unseq,
                        syms: std::mem::take(&mut syms),
                        eob,
                        max_len,
                    };
                    let mut ret_syms = SymBuf::default();
                    let bytes = decode_owned(&mut blk, k, &mut dec, |_n, s| {
                        ret_syms = s;
                        std::mem::take(&mut out_buf)
                    })
                    .map_err(|kind| Error {
                        kind,
                        block: Some(block_idx as u64),
                        bit: Some(br.bit_pos()),
                    })?;
                    syms = ret_syms;
                    on_block(&bytes);
                    out_buf = bytes;
                    combined = combined.rotate_left(1) ^ bcrc;
                    block_idx += 1;
                }
                Err(kind) => {
                    let kind = if br.overran() {
                        ErrorKind::Truncated
                    } else {
                        kind
                    };
                    return Err(Error {
                        kind,
                        block: Some(block_idx as u64),
                        bit: Some(br.bit_pos()),
                    });
                }
            }
        }
    }
    Ok(())
}

pub fn decode_pool_a1<F: FnMut(&[u8])>(
    data: &[u8],
    workers: usize,
    k: Kernels,
    mut on_block: F,
) -> Result<(), Error> {
    let workers = workers.max(1);
    if data.is_empty() {
        return Err(Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: None,
        });
    }
    let cands = block_magics(data, workers);
    if cands.is_empty() {
        return decode_seq_arm(data, StageArm::C0ProdU8, k, on_block);
    }
    let mut last_lv = 9u32;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&c| {
            if let Some(l) = header_level(data, c) {
                last_lv = l;
            }
            last_lv
        })
        .collect();
    let n_cands = cands.len();

    struct DoneBlk {
        end: u64,
        level: u32,
        bytes: Vec<u8>,
        crc: u32,
    }
    struct PoolState {
        results: Vec<Option<Option<DoneBlk>>>,
        base: usize,
        free: Vec<Vec<u8>>,
    }
    let state = Mutex::new(PoolState {
        results: (0..n_cands).map(|_| None).collect(),
        base: 0,
        free: Vec::new(),
    });
    let moved = Condvar::new();
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let window = 4 * workers;
    let fast_ok = has_fast_isa() && k.avx2;

    let mut fallback = false;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let cands = &cands;
            let levels = &levels;
            let state = &state;
            let moved = &moved;
            let next = &next;
            let stop = &stop;
            scope.spawn(move || {
                let mut dec = Scratch::<bwt::OpenCells>::default();
                let mut sc = ScanScratch::default();
                let mut syms = SymBuf::default();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= cands.len() || stop.load(Ordering::Acquire) {
                        return;
                    }
                    let mut out_buf = {
                        let mut st = state.lock().unwrap();
                        while i >= st.base + window && !stop.load(Ordering::Acquire) {
                            st = moved.wait(st).unwrap();
                        }
                        if stop.load(Ordering::Acquire) {
                            return;
                        }
                        st.free.pop().unwrap_or_default()
                    };
                    let mut br = Bits::at(data, cands[i]);
                    let lv = levels[i];
                    let res: Option<DoneBlk> = match read_block_header(&mut br, lv, &mut sc) {
                        Ok(ParsedHeader::Block {
                            crc: bcrc,
                            orig_ptr,
                            seq_to_unseq,
                            eob,
                            max_len,
                            n_runs,
                            r,
                        }) if !br.overran() => {
                            let mut fast_done = None;
                            #[cfg(target_arch = "x86_64")]
                            if fast_ok {
                                if let Some((n, r_after)) = a1_ring_try_block(
                                    &sc.tables,
                                    &sc.runs[..n_runs],
                                    r,
                                    data,
                                    &seq_to_unseq,
                                    max_len,
                                    &mut dec.runs,
                                    true,
                                ) {
                                    br.set(r_after);
                                    if !br.overran()
                                        && finish_runs_block(
                                            &mut dec,
                                            n,
                                            orig_ptr,
                                            bcrc,
                                            k,
                                            &mut out_buf,
                                        )
                                        .is_ok()
                                    {
                                        fast_done = Some(DoneBlk {
                                            end: br.bit_pos(),
                                            level: lv,
                                            bytes: std::mem::take(&mut out_buf),
                                            crc: bcrc,
                                        });
                                    }
                                }
                            }
                            if let Some(d) = fast_done {
                                Some(d)
                            } else {
                                syms.clear();
                                if syms.bytes.capacity() < MAX_SYMS {
                                    syms.bytes.reserve(MAX_SYMS);
                                }
                                let (dres, r_after) = block::decode_runs(
                                    &sc.tables,
                                    &sc.runs[..n_runs],
                                    r,
                                    data,
                                    &mut sc.chunk,
                                    &mut sc.patches,
                                    &mut syms,
                                );
                                br.set(r_after);
                                if !br.overran() && dres.is_ok() {
                                    let mut blk = CompactSymbols {
                                        crc: bcrc,
                                        orig_ptr,
                                        seq_to_unseq,
                                        syms: std::mem::take(&mut syms),
                                        eob,
                                        max_len,
                                    };
                                    let mut ret_s = SymBuf::default();
                                    let dec_r = decode_owned(&mut blk, k, &mut dec, |_n, s| {
                                        ret_s = s;
                                        std::mem::take(&mut out_buf)
                                    });
                                    syms = ret_s;
                                    match dec_r {
                                        Ok(bytes) => Some(DoneBlk {
                                            end: br.bit_pos(),
                                            level: lv,
                                            bytes,
                                            crc: bcrc,
                                        }),
                                        Err(_) => None,
                                    }
                                } else {
                                    None
                                }
                            }
                        }
                        _ => None,
                    };
                    let mut st = state.lock().unwrap();
                    if res.is_none() && out_buf.capacity() > 0 {
                        st.free.push(out_buf);
                    }
                    st.results[i] = Some(res);
                    moved.notify_all();
                }
            });
        }

        let mut br = Bits::at(data, 0);
        let mut ci = 0usize;
        'streams: while !at_end(&br, data) {
            let lv = match read_stream_header(&mut br) {
                Ok(l) => l,
                Err(_) => {
                    fallback = true;
                    break;
                }
            };
            let mut combined = 0u32;
            let mut pos = br.bit_pos();
            loop {
                let mut probe = Bits::at(data, pos);
                let magic = (probe.bits(24) as u64) << 24 | probe.bits(24) as u64;
                if magic == END_MAGIC {
                    let stored = probe.bits(32);
                    if probe.overran() || combined != stored {
                        fallback = true;
                        break 'streams;
                    }
                    align_byte(&mut probe);
                    br = probe;
                    break;
                }
                if magic != BLOCK_MAGIC {
                    fallback = true;
                    break 'streams;
                }
                while ci < cands.len() && cands[ci] < pos {
                    let mut st = state.lock().unwrap();
                    if let Some(Some(d)) = st.results[ci].take() {
                        st.free.push(d.bytes);
                    }
                    ci += 1;
                    st.base = ci;
                    moved.notify_all();
                }
                if ci >= cands.len() || cands[ci] != pos {
                    fallback = true;
                    break 'streams;
                }
                let done_opt = {
                    let mut st = state.lock().unwrap();
                    while st.results[ci].is_none() {
                        st = moved.wait(st).unwrap();
                    }
                    let d = st.results[ci].take().unwrap();
                    ci += 1;
                    st.base = ci;
                    moved.notify_all();
                    d
                };
                match done_opt {
                    Some(d) if d.level == lv => {
                        on_block(&d.bytes);
                        combined = combined.rotate_left(1) ^ d.crc;
                        pos = d.end;
                        let mut st = state.lock().unwrap();
                        st.free.push(d.bytes);
                    }
                    _ => {
                        fallback = true;
                        break 'streams;
                    }
                }
            }
        }
        stop.store(true, Ordering::Release);
        let _st = state.lock().unwrap();
        moved.notify_all();
    });

    if fallback {
        return decode_seq_arm(data, StageArm::C0ProdU8, k, on_block);
    }
    Ok(())
}

/// Parallel `PSHL` whole-file decoder where each worker keeps a single `pending` block from its
/// previous pull and co-executes `MTF(pending) + Huff(next)` via `coexec_a2_block_pair`.
/// Deadlock-free: if a worker would block on `window` while holding `pending`, it flushes and
/// publishes `pending` first before waiting.
pub fn decode_pool_a2<F: FnMut(&[u8])>(
    data: &[u8],
    workers: usize,
    k: Kernels,
    mut on_block: F,
) -> Result<(), Error> {
    let workers = workers.max(1);
    if data.is_empty() {
        return Err(Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: None,
        });
    }
    let cands = block_magics(data, workers);
    if cands.is_empty() {
        return decode_seq_arm(data, StageArm::C0ProdU8, k, on_block);
    }
    let mut last_lv = 9u32;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&c| {
            if let Some(l) = header_level(data, c) {
                last_lv = l;
            }
            last_lv
        })
        .collect();
    let n_cands = cands.len();

    struct DoneBlk {
        end: u64,
        level: u32,
        bytes: Vec<u8>,
        crc: u32,
    }
    struct PoolState {
        results: Vec<Option<Option<DoneBlk>>>,
        base: usize,
        free: Vec<Vec<u8>>,
    }
    let state = Mutex::new(PoolState {
        results: (0..n_cands).map(|_| None).collect(),
        base: 0,
        free: Vec::new(),
    });
    let moved = Condvar::new();
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let window = 8 * workers;
    let fast_ok = has_fast_isa() && k.avx2;

    let mut fallback = false;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let cands = &cands;
            let levels = &levels;
            let state = &state;
            let moved = &moved;
            let next = &next;
            let stop = &stop;
            scope.spawn(move || {
                let mut dec = Scratch::<bwt::OpenCells>::default();
                let mut sc = ScanScratch::default();
                let mut syms_a = SymBuf::default();
                syms_a.bytes.reserve(MAX_SYMS + 64);
                let mut syms_b = SymBuf::default();
                syms_b.bytes.reserve(MAX_SYMS + 64);
                // Pending block held by this worker: (cand_idx, level, end_bit, blk, out_buf)
                let mut pending: Option<(usize, u32, u64, CompactSymbols, Vec<u8>)> = None;

                let flush_pending =
                    |pend: &mut Option<(usize, u32, u64, CompactSymbols, Vec<u8>)>,
                     dec: &mut Scratch<bwt::OpenCells>,
                     syms_ret: &mut SymBuf| {
                        if let Some((p_idx, p_lv, p_end, mut p_blk, mut p_out)) = pend.take() {
                            let p_crc = p_blk.crc;
                            let mut ret_s = SymBuf::default();
                            let res = match decode_owned(&mut p_blk, k, dec, |_n, s| {
                                ret_s = s;
                                std::mem::take(&mut p_out)
                            }) {
                                Ok(bytes) => Some(DoneBlk {
                                    end: p_end,
                                    level: p_lv,
                                    bytes,
                                    crc: p_crc,
                                }),
                                Err(_) => None,
                            };
                            *syms_ret = ret_s;
                            let mut st = state.lock().unwrap();
                            if res.is_none() && p_out.capacity() > 0 {
                                st.free.push(p_out);
                            }
                            st.results[p_idx] = Some(res);
                            moved.notify_all();
                        }
                    };

                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= cands.len() || stop.load(Ordering::Acquire) {
                        flush_pending(&mut pending, &mut dec, &mut syms_a);
                        return;
                    }
                    // Deadlock-free window wait: if blocked by window while holding `pending`,
                    // flush `pending` first so `base` can advance!
                    let mut out_buf = loop {
                        let mut st = state.lock().unwrap();
                        if stop.load(Ordering::Acquire) {
                            drop(st);
                            flush_pending(&mut pending, &mut dec, &mut syms_a);
                            return;
                        }
                        if i < st.base + window {
                            break st.free.pop().unwrap_or_default();
                        }
                        if pending.is_some() {
                            drop(st);
                            flush_pending(&mut pending, &mut dec, &mut syms_a);
                            continue;
                        }
                        while i >= st.base + window && !stop.load(Ordering::Acquire) {
                            st = moved.wait(st).unwrap();
                        }
                        if stop.load(Ordering::Acquire) {
                            return;
                        }
                        break st.free.pop().unwrap_or_default();
                    };

                    let mut br = Bits::at(data, cands[i]);
                    let lv = levels[i];
                    match read_block_header(&mut br, lv, &mut sc) {
                        Ok(ParsedHeader::Block {
                            crc: crc_b,
                            orig_ptr: orig_b,
                            seq_to_unseq: s2u_b,
                            eob: eob_b,
                            max_len: max_b,
                            n_runs: n_runs_b,
                            r: r_b,
                        }) if !br.overran() => {
                            #[cfg(target_arch = "x86_64")]
                            if fast_ok {
                                if let Some((p_idx, p_lv, p_end, mut p_blk, mut p_out)) =
                                    pending.take()
                                {
                                    let can_coexec = runs::takes_runs_compact(&p_blk)
                                        && p_blk.syms.pos256.is_empty()
                                        && p_blk.syms.bytes.len() < (1 << 24)
                                        && p_blk.max_len < (1 << 31);
                                    if can_coexec {
                                        let (a_res, b_res, r_after_b) = coexec_a2_block_pair(
                                            &p_blk,
                                            &mut dec.runs,
                                            &sc.tables,
                                            &sc.runs[..n_runs_b],
                                            r_b,
                                            data,
                                            &mut syms_b,
                                        );
                                        br.set(r_after_b);
                                        let a_crc = p_blk.crc;
                                        let a_orig = p_blk.orig_ptr;
                                        syms_a = std::mem::take(&mut p_blk.syms);
                                        let p_res = match a_res {
                                            Ok(n_a)
                                                if finish_runs_block(
                                                    &mut dec,
                                                    n_a,
                                                    a_orig,
                                                    a_crc,
                                                    k,
                                                    &mut p_out,
                                                )
                                                .is_ok() =>
                                            {
                                                Some(DoneBlk {
                                                    end: p_end,
                                                    level: p_lv,
                                                    bytes: std::mem::take(&mut p_out),
                                                    crc: a_crc,
                                                })
                                            }
                                            _ => None,
                                        };
                                        {
                                            let mut st = state.lock().unwrap();
                                            if p_res.is_none() && p_out.capacity() > 0 {
                                                st.free.push(p_out);
                                            }
                                            st.results[p_idx] = Some(p_res);
                                            moved.notify_all();
                                        }
                                        if !br.overran() && b_res.is_ok() {
                                            let blk_b = CompactSymbols {
                                                crc: crc_b,
                                                orig_ptr: orig_b,
                                                seq_to_unseq: s2u_b,
                                                syms: std::mem::take(&mut syms_b),
                                                eob: eob_b,
                                                max_len: max_b,
                                            };
                                            syms_b = std::mem::take(&mut syms_a);
                                            pending =
                                                Some((i, lv, br.bit_pos(), blk_b, out_buf));
                                        } else {
                                            syms_b = std::mem::take(&mut syms_a);
                                            let mut st = state.lock().unwrap();
                                            if out_buf.capacity() > 0 {
                                                st.free.push(out_buf);
                                            }
                                            st.results[i] = Some(None);
                                            moved.notify_all();
                                        }
                                        continue;
                                    } else {
                                        pending = Some((p_idx, p_lv, p_end, p_blk, p_out));
                                        flush_pending(&mut pending, &mut dec, &mut syms_a);
                                    }
                                }
                            }
                            flush_pending(&mut pending, &mut dec, &mut syms_a);
                            syms_a.clear();
                            if syms_a.bytes.capacity() < MAX_SYMS + 64 {
                                syms_a.bytes.reserve(MAX_SYMS + 64);
                            }
                            let (dres, r_after) = block::decode_runs(
                                &sc.tables,
                                &sc.runs[..n_runs_b],
                                r_b,
                                data,
                                &mut sc.chunk,
                                &mut sc.patches,
                                &mut syms_a,
                            );
                            br.set(r_after);
                            if !br.overran() && dres.is_ok() {
                                let blk = CompactSymbols {
                                    crc: crc_b,
                                    orig_ptr: orig_b,
                                    seq_to_unseq: s2u_b,
                                    syms: std::mem::take(&mut syms_a),
                                    eob: eob_b,
                                    max_len: max_b,
                                };
                                pending = Some((i, lv, br.bit_pos(), blk, out_buf));
                            } else {
                                let mut st = state.lock().unwrap();
                                if out_buf.capacity() > 0 {
                                    st.free.push(out_buf);
                                }
                                st.results[i] = Some(None);
                                moved.notify_all();
                            }
                        }
                        _ => {
                            let mut st = state.lock().unwrap();
                            if out_buf.capacity() > 0 {
                                st.free.push(out_buf);
                            }
                            st.results[i] = Some(None);
                            moved.notify_all();
                        }
                    }
                }
            });
        }

        let mut br = Bits::at(data, 0);
        let mut ci = 0usize;
        'streams: while !at_end(&br, data) {
            let lv = match read_stream_header(&mut br) {
                Ok(l) => l,
                Err(_) => {
                    fallback = true;
                    break;
                }
            };
            let mut combined = 0u32;
            let mut pos = br.bit_pos();
            loop {
                let mut probe = Bits::at(data, pos);
                let magic = (probe.bits(24) as u64) << 24 | probe.bits(24) as u64;
                if magic == END_MAGIC {
                    let stored = probe.bits(32);
                    if probe.overran() || combined != stored {
                        fallback = true;
                        break 'streams;
                    }
                    align_byte(&mut probe);
                    br = probe;
                    break;
                }
                if magic != BLOCK_MAGIC {
                    fallback = true;
                    break 'streams;
                }
                while ci < cands.len() && cands[ci] < pos {
                    let mut st = state.lock().unwrap();
                    if let Some(Some(d)) = st.results[ci].take() {
                        st.free.push(d.bytes);
                    }
                    ci += 1;
                    st.base = ci;
                    moved.notify_all();
                }
                if ci >= cands.len() || cands[ci] != pos {
                    fallback = true;
                    break 'streams;
                }
                let done_opt = {
                    let mut st = state.lock().unwrap();
                    while st.results[ci].is_none() {
                        st = moved.wait(st).unwrap();
                    }
                    let d = st.results[ci].take().unwrap();
                    ci += 1;
                    st.base = ci;
                    moved.notify_all();
                    d
                };
                match done_opt {
                    Some(d) if d.level == lv => {
                        on_block(&d.bytes);
                        combined = combined.rotate_left(1) ^ d.crc;
                        pos = d.end;
                        let mut st = state.lock().unwrap();
                        st.free.push(d.bytes);
                    }
                    _ => {
                        fallback = true;
                        break 'streams;
                    }
                }
            }
        }
        stop.store(true, Ordering::Release);
        let _st = state.lock().unwrap();
        moved.notify_all();
    });

    if fallback {
        return decode_seq_arm(data, StageArm::C0ProdU8, k, on_block);
    }
    Ok(())
}
