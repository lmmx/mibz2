//! Arm A2: a second verbatim copy of arm A (src/a.rs), the noise and code-placement control.
#![allow(clippy::all, unused)]
use crate::common::*;
/// `src/mtf.rs`'s first level, the list's bytes 0-31 as two 16-byte sub-lists in registers
/// (`f0`, `f1`), with its move of an index nn < 32 as four 128-bit VEX byte shuffles and two ors:
/// row nn holds `f0`'s new bytes' places in `f0` (`a`) and in `f1` (`b`), and `f1`'s in `f1` (`c`)
/// and in `f0` (`d`). Keeps the loop-carried `(f0, f1)` critical path at 2 cycles (no cross-lane
/// `vpermq` stall on dual-shuffle-pipe CPUs such as AMD Zen 3). Shared with `src/runs/fold.rs`.
#[cfg(target_arch = "x86_64")]
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Step {
    a: [u8; 16],
    b: [u8; 16],
    c: [u8; 16],
    d: [u8; 16],
}

#[cfg(target_arch = "x86_64")]
const fn steps() -> [Step; 32] {
    const Z: u8 = 0x80; // a shuffle's zero
    let mut t = [Step {
        a: [0; 16],
        b: [Z; 16],
        c: [0; 16],
        d: [Z; 16],
    }; 32];
    let mut nn = 0;
    while nn < 32 {
        let mut i = 0;
        while i < 16 {
            if nn < 16 {
                // index nn to the front, the bytes before it a byte on; `f1` as it is
                t[nn].a[i] = if i == 0 {
                    nn as u8
                } else if i <= nn {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                t[nn].c[i] = i as u8;
            } else {
                // `f1`'s byte nn - 16 to the front, all of `f0` a byte on, its last byte into
                // `f1`, whose bytes up to nn - 16 go a byte on
                t[nn].a[i] = if i == 0 { Z } else { (i - 1) as u8 };
                t[nn].c[i] = if i == 0 {
                    Z
                } else if i <= nn - 16 {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                if i == 0 {
                    t[nn].b[i] = (nn - 16) as u8;
                    t[nn].d[i] = 15;
                }
            }
            i += 1;
        }
        nn += 1;
    }
    t
}

#[cfg(target_arch = "x86_64")]
static STEPS: [Step; 32] = steps();

/// `src/mtf.rs`'s second level: the move of its byte t (the list's t + 32), returned; the
/// bytes before it a byte on, `f1`'s last byte in at 0. Seven aligned rows of 32 at `tail`.
///
/// # Safety
///
/// AVX2; `tail` is 64-aligned and holds 224 bytes; t < 224.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn second(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    let v = *tail.add(t);
    let row = |j: usize| _mm256_load_si256(tail.add(32 * j) as *const __m256i);
    // row -1 as the shift reads it: `f1` in the high lane
    let below0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f1), f1);
    // [below's last byte, r's bytes 0..31]
    let on = |r: __m256i, below: __m256i| {
        _mm256_alignr_epi8::<15>(r, _mm256_permute2x128_si256::<0x03>(r, below))
    };
    if t < 32 {
        let r0 = row(0);
        let m = _mm256_cmpgt_epi8(_mm256_set1_epi8(t as i8 + 1), idx); // i <= t
        _mm256_store_si256(
            tail as *mut __m256i,
            _mm256_blendv_epi8(r0, on(r0, below0), m),
        );
    } else {
        // (t < 224: an index is below 256)
        let tv = _mm256_set1_epi8(t as u8 as i8);
        let r: [__m256i; 7] = std::array::from_fn(row);
        for j in 0..7 {
            let p = _mm256_add_epi8(idx, _mm256_set1_epi8((32 * j) as u8 as i8));
            let m = _mm256_cmpeq_epi8(_mm256_min_epu8(p, tv), p); // 32j + i <= t
            let below = if j == 0 { below0 } else { r[j - 1] };
            let new = _mm256_blendv_epi8(r[j], on(r[j], below), m);
            _mm256_store_si256(tail.add(32 * j) as *mut __m256i, new);
        }
    }
    v
}
#[inline]
fn seq_is_injective(seq_to_unseq: &[u8; 256], eob: u16) -> bool {
    let in_use = usize::from(eob).saturating_sub(1);
    if in_use > 256 {
        return false;
    }
    let mut seen = [0u64; 4];
    for &byte in &seq_to_unseq[..in_use] {
        let w = &mut seen[(byte >> 6) as usize];
        let bit = 1u64 << (byte & 63);
        if (*w & bit) != 0 {
            return false;
        }
        *w |= bit;
    }
    true
}
/// 32-symbol/vector AVX2 front for compact `u8` symbol streams (`pos256.is_empty()` and
/// implicit `EOB` at `syms.len()`).
///
/// Pass 1 inspects 64 `u8` symbols per iteration using two 32-byte unaligned loads and
/// `vpandn` / `vpcmpeqb` / `vpmovmskb` (zero `vpacksswb`, zero `vpermq`, zero `vptest`/EOB
/// comparisons). Pass 2 runs the identical 2-cycle 128-bit `(f0, f1)` `STEPS` loop reading
/// single-byte symbols (`movzbl`).
///
/// # Safety
///
/// AVX2, BMI1, BMI2, LZCNT and POPCNT must be available. All pointer arithmetic obeys the
/// exact reservation bounds proved in [`front_avx2`]:
/// - `words = m / 64 + 3` words reserved in `f.lit` and `f.one`; `n64 = m >> 6` writes
///   words `0..n64`, the tail writes word `n64` (including the implicit `EOB` bit at
///   `m & 63 < 64` in `one`), and two trailing zero words at `n64 + 1` and `n64 + 2` stay
///   strictly within `words`.
/// - Pass 1 loads `p0..p0 + 64` only while `wi < m >> 6` (`wi * 64 + 64 <= m`); tail
///   reads `t < m & 63`; Pass 2 reads only set bits of `lit`, all `< end = m`.
/// - `f.runs` reserves `m + slack + 2` slots, `cnt: [u32; 256]` cannot overflow for
///   `m < 2^24` and `max_len < 2^31`, and `tail` holds 224 initialized bytes at 64B alignment.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn front_avx2_u8(
    b: &crate::block::CompactSymbols,
    syms: &[u8],
    f: &mut Runs,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    f.trusted = false;
    f.len = 0;
    f.injective = false;
    let m = syms.len();
    let sp = syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 {
        return None;
    }

    // ---- Pass 1: 64-symbol `u8` bitmaps (2x32B loads, 0 vpack, 0 vpermq, 0 vptest) ----
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        // SAFETY: `wi < m >> 6` => `wi * 64 + 64 <= m`; both 32-byte loads are in bounds.
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        // Unsigned `s <= 1` iff `(s & !1) == 0` (`_mm256_andnot_si256(v1, x) == 0`).
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        // SAFETY: `wi < n64 < words`.
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    // SAFETY: `wi == m >> 6`, so `wi * 64 + rem == m` and `tail_p.add(t)` is within `syms[..m]`
    // for `t < rem`.
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    // Implicit EOB at bit `rem < 64`: stays in `one` alone so trailing run lengths terminate.
    o64 |= 1u64 << rem;
    // SAFETY: `wi == m / 64`, so `wi + 2 == words - 1 < words`.
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    wi += 1;
    *lit_base.add(wi) = 0;
    *one_base.add(wi) = 0;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    f.lit.set_len(wi + 2);
    f.one.set_len(wi + 2);
    let end = m;

    // ---- Pass 2: 2-cycle 128-bit `(f0, f1)` `STEPS` and stack `[u32; 256]` counts ----
    let s2u = &b.seq_to_unseq;
    // SAFETY: `s2u` has 256 bytes, so loading bytes `0..16`, `16..32` and copying `32..256` are in bounds.
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    let mut slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
    // A record for each literal and one for the block's first run, plus `slack` for runs > 127
    // rows: a block within `max_len` needs at most `max_len / 127` extra records.
    f.runs.reserve(m + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    macro_rules! long {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let recs = total.div_ceil(CAP as u64);
            let more = recs.saturating_sub(1) as usize;
            big += total;
            if more > slack || big > b.max_len as u64 {
                return None;
            }
            slack -= more;
            cnt[c as usize] += total as u32;
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP as u64);
                // SAFETY: within the `m + slack + 2` reserved slots: this run's first record is
                // its literal's (or the block's opening run), and the `more` extra records were
                // deducted from `slack` above.
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }};
    }
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > CAP as u64 {
                if $span > 22 {
                    return None;
                }
                long!(c, total);
            } else {
                // SAFETY: the literal's own record, within the `m` reserved for literals. Writing
                // the two bytes separately avoids lengthening `c`'s register chain before store.
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;
            }
        }};
    }
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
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
                // SAFETY: `wi <= last = end / 64 < f.lit.len()`
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            // SAFETY: `from <= end`, so `from >> 3 <= end >> 3 <= 8 * last + 7`, and reading 8
            // unaligned bytes stays inside `0..(8 * (last + 2)) < 8 * f.one.len()` (two zero
            // slack words written past `last`).
            let bits =
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    // SAFETY: `f.one` holds `m / 64 + 3 >= 1` words; `wi <= last < f.one.len()` below.
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        long!(*s2u.as_ptr() as u64, open_len);
    }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            // SAFETY: bit `tz` was set in `lit[wi]`, so `wi * 64 + tz < end == m` and `s >= 2`.
            let s = *spw.add(tz) as usize;
            if s < 33 {
                // SAFETY: `2 <= s <= 32`, so `s - 1 < 32` is within `STEPS: [Step; 32]`;
                // `Step` is `#[repr(C, align(64))]`, so `a` (+0), `b` (+16), `c` (+32), and
                // `d` (+48) are 16-byte aligned for `_mm_load_si128`.
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
                // SAFETY: `33 <= s <= 255` (`u8`), so `s - 33 <= 222 < 224`.
                let v = second(tail, s - 33, f1, idx);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 {
                    return None;
                }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }
    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    // SAFETY: `out0..out` were all written within `f.runs`'s `m + slack + 2` reserved capacity.
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    #[cfg(any(test, feature = "ideal-mtf"))]
    {
        f.per = [0; 256];
        for &rec in &f.runs {
            f.per[(rec >> 8) as usize] += 1;
        }
    }
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    f.injective = seq_is_injective(&b.seq_to_unseq, b.eob);
    Some(n)
}

