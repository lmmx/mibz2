#![allow(unsafe_op_in_unsafe_fn)]

use std::arch::x86_64::*;
use std::mem::MaybeUninit;

pub const CAP: u32 = 127;

#[derive(Clone)]
pub struct BlockInput {
    pub syms: Vec<u8>,
    pub s2u: [u8; 256],
    pub max_len: usize,
    pub eob: u16,
}

pub struct Scratch {
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
    pub extra: Vec<u64>, // gt16 or gt32 or eq2
    pub runs: Vec<u16>,
    pub counts: [u32; 256],
    pub len: usize,
    pub trusted: bool,
    pub injective: bool,
}

impl Default for Scratch {
    fn default() -> Self {
        Self {
            lit: Vec::new(),
            one: Vec::new(),
            extra: Vec::new(),
            runs: Vec::new(),
            counts: [0; 256],
            len: 0,
            trusted: false,
            injective: false,
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub struct OutSummary {
    pub ret: Option<usize>,
    pub len: usize,
    pub trusted: bool,
    pub injective: bool,
    pub counts: [u32; 256],
    pub runs: Vec<u16>,
}

impl Scratch {
    pub fn snapshot(&self, ret: Option<usize>) -> OutSummary {
        OutSummary {
            ret,
            len: self.len,
            trusted: self.trusted,
            injective: self.injective,
            counts: self.counts,
            runs: self.runs.clone(),
        }
    }
}

pub fn seq_is_injective(s2u: &[u8; 256], eob: u16) -> bool {
    let used = (eob.saturating_sub(1) as usize).min(256);
    let mut seen = [0u64; 4];
    for &b in &s2u[..used] {
        let w = (b >> 6) as usize;
        let bit = 1u64 << (b & 63);
        if (seen[w] & bit) != 0 {
            return false;
        }
        seen[w] |= bit;
    }
    true
}

#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct Step {
    pub a: [u8; 16],
    pub b: [u8; 16],
    pub c: [u8; 16],
    pub d: [u8; 16],
}

const fn steps() -> [Step; 32] {
    const Z: u8 = 0x80;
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
                t[nn].a[i] = if i == 0 {
                    nn as u8
                } else if i <= nn {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                t[nn].c[i] = i as u8;
            } else {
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

pub static STEPS: [Step; 32] = steps();

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Mask16(pub [u8; 16]);

#[repr(C, align(64))]
pub struct Steps16Table(pub [Mask16; 16]);

#[repr(C, align(64))]
pub struct Comp16Table(pub [Mask16; 273]);

#[repr(C, align(4096))]
pub struct Comp16Table4K(pub [Mask16; 240]);

const _: () = assert!(std::mem::size_of::<Mask16>() == 16);
const _: () = assert!(std::mem::size_of::<Steps16Table>() == 256);
const _: () = assert!(std::mem::size_of::<Comp16Table>() == 4416); // 273 * 16 = 4368, padded to 64B = 4416
const _: () = assert!(std::mem::size_of::<Comp16Table4K>() == 4096); // 240 * 16 = 3840, single 4K page

const fn steps16() -> Steps16Table {
    let mut t = [Mask16([0; 16]); 16];
    let mut nn = 0;
    while nn < 16 {
        let mut i = 0;
        while i < 16 {
            t[nn].0[i] = if i == 0 {
                nn as u8
            } else if i <= nn {
                (i - 1) as u8
            } else {
                i as u8
            };
            i += 1;
        }
        nn += 1;
    }
    Steps16Table(t)
}

pub static STEPS16: Steps16Table = steps16();

/// Composed 2-literal MTF permutations for `s1, s2` in `2..=16` (`nn1 = s1-1`, `nn2 = s2-1` in `1..=15`).
/// Indexed as `(s1 * 16 + s2)` (273 entries = 4,368 B, wrapper aligned to 64 B, zero `sub` in hot loop).
/// After `f0 = vpshufb(f0, COMP16.0[s1*16+s2])`: `f0[0] == c2` and `f0[1] == c1` unconditionally.
const fn comp16_table() -> Comp16Table {
    let mut t = [Mask16([0; 16]); 273];
    let mut s1 = 2usize;
    while s1 <= 16 {
        let n1 = s1 - 1;
        let mut s2 = 2usize;
        while s2 <= 16 {
            let n2 = s2 - 1;
            let mut p = [0u8; 16];
            let mut i = 0;
            while i < 16 {
                p[i] = i as u8;
                i += 1;
            }
            // move n1
            let v1 = p[n1];
            let mut k = n1;
            while k > 0 {
                p[k] = p[k - 1];
                k -= 1;
            }
            p[0] = v1;
            // move n2
            let v2 = p[n2];
            k = n2;
            while k > 0 {
                p[k] = p[k - 1];
                k -= 1;
            }
            p[0] = v2;
            t[s1 * 16 + s2] = Mask16(p);
            s2 += 1;
        }
        s1 += 1;
    }
    Comp16Table(t)
}

/// Compact single-4K-page version indexed as `(s1 * 16 + s2) - 34` (range `0..=238`).
const fn comp16_table_4k() -> Comp16Table4K {
    let full = comp16_table();
    let mut t = [Mask16([0; 16]); 240];
    let mut i = 0;
    while i < 239 {
        t[i] = full.0[i + 34];
        i += 1;
    }
    Comp16Table4K(t)
}

pub static COMP16: Comp16Table = comp16_table();
pub static COMP16_4K: Comp16Table4K = comp16_table_4k();

/// V3b 3-shuffle masks (matching hot-loop-chain-mtf-front / atlas-hill-climb B1_V3b).
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct StepV3b {
    pub a: [u8; 16],
    pub b: [u8; 16],
    pub m: [u8; 16], // 0xFF where f1 keeps alignr(f1, f0, 15), 0x00 where f1 keeps old f1
}

const fn steps_v3b() -> [StepV3b; 32] {
    const Z: u8 = 0x80;
    let mut t = [StepV3b {
        a: [0; 16],
        b: [Z; 16],
        m: [0; 16],
    }; 32];
    let mut nn = 0;
    while nn < 32 {
        let mut i = 0;
        while i < 16 {
            if nn < 16 {
                t[nn].a[i] = if i == 0 {
                    nn as u8
                } else if i <= nn {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                t[nn].m[i] = 0x00;
            } else {
                t[nn].a[i] = if i == 0 { Z } else { (i - 1) as u8 };
                if i == 0 {
                    t[nn].b[i] = (nn - 16) as u8;
                }
                t[nn].m[i] = if i <= nn - 16 { 0xFF } else { 0x00 };
            }
            i += 1;
        }
        nn += 1;
    }
    t
}

pub static STEPS_V3B: [StepV3b; 32] = steps_v3b();

#[inline(always)]
pub unsafe fn second(tail: *mut u8, t: usize, f1: __m128i, idx: __m256i) -> u8 {
    let v = *tail.add(t);
    let row = |j: usize| _mm256_load_si256(tail.add(32 * j) as *const __m256i);
    let below0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f1), f1);
    let on = |r: __m256i, below: __m256i| {
        _mm256_alignr_epi8::<15>(r, _mm256_permute2x128_si256::<0x03>(r, below))
    };
    if t < 32 {
        let r0 = row(0);
        let m = _mm256_cmpgt_epi8(_mm256_set1_epi8(t as i8 + 1), idx);
        _mm256_store_si256(
            tail as *mut __m256i,
            _mm256_blendv_epi8(r0, on(r0, below0), m),
        );
    } else {
        let tv = _mm256_set1_epi8(t as u8 as i8);
        let r: [__m256i; 7] = std::array::from_fn(row);
        for j in 0..7 {
            let p = _mm256_add_epi8(idx, _mm256_set1_epi8((32 * j) as u8 as i8));
            let m = _mm256_cmpeq_epi8(_mm256_min_epu8(p, tv), p);
            let below = if j == 0 { below0 } else { r[j - 1] };
            let new = _mm256_blendv_epi8(r[j], on(r[j], below), m);
            _mm256_store_si256(tail.add(32 * j) as *mut __m256i, new);
        }
    }
    v
}

#[repr(align(64))]
pub(crate) struct AlignedRows {
    _data: [u8; 224],
}

#[inline(always)]
pub(crate) unsafe fn pass1_pub(syms: &[u8], f: &mut Scratch) -> usize {
    pass1::<0>(syms, f)
}

/// Shared Pass 1 helper: builds `lit`, `one`, and optionally `extra` (`0` = none, `1` = gt16, `2` = gt32, `3` = eq2).
#[inline(always)]
unsafe fn pass1<const MODE: u8>(syms: &[u8], f: &mut Scratch) -> usize {
    let m = syms.len();
    let sp = syms.as_ptr();
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    if MODE != 0 {
        f.extra.clear();
        f.extra.reserve(words);
    }
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let ext_base = f.extra.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let vk = match MODE {
        1 => _mm256_set1_epi8(16),
        2 => _mm256_set1_epi8(32),
        3 => _mm256_set1_epi8(2),
        _ => v0,
    };
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        if MODE == 1 || MODE == 2 {
            let e0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_subs_epu8(x0, vk), v0)) as u32;
            let e1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_subs_epu8(x1, vk), v0)) as u32;
            *ext_base.add(wi) = !((e0 as u64) | ((e1 as u64) << 32));
        } else if MODE == 3 {
            let e0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, vk)) as u32;
            let e1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, vk)) as u32;
            *ext_base.add(wi) = (e0 as u64) | ((e1 as u64) << 32);
        }
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64, mut e64) = (0u64, 0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
        if MODE == 1 {
            e64 |= ((s > 16) as u64) << t;
        } else if MODE == 2 {
            e64 |= ((s > 32) as u64) << t;
        } else if MODE == 3 {
            e64 |= ((s == 2) as u64) << t;
        }
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    *lit_base.add(wi + 2) = 0;
    *one_base.add(wi + 2) = 0;
    f.lit.set_len(wi + 3);
    f.one.set_len(wi + 3);
    if MODE != 0 {
        *ext_base.add(wi) = e64;
        *ext_base.add(wi + 1) = 0;
        *ext_base.add(wi + 2) = 0;
        f.extra.set_len(wi + 3);
    }
    m
}

#[inline(always)]
pub(crate) unsafe fn init_pass2(b: &BlockInput, f: &mut Scratch, rows: &mut MaybeUninit<AlignedRows>) -> (__m128i, __m128i, *mut u8, __m256i, usize, *mut u16, *mut u16) {
    let s2u = &b.s2u;
    let f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
    f.runs.reserve(b.syms.len() + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    (f0, f1, tail, idx, slack, out0, out0)
}

#[inline(always)]
pub(crate) unsafe fn finish_pass2(b: &BlockInput, f: &mut Scratch, cnt: [u32; 256], out0: *mut u16, out: *mut u16) -> Option<usize> {
    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    let n = n as usize;
    f.trusted = n < (1 << 24);
    f.len = n;
    f.injective = seq_is_injective(&b.s2u, b.eob);
    Some(n)
}

/// Common Pass 2 macro boilerplate for opening run & `long!`/`emit!`/`seek!`/`count!`.
macro_rules! p2_macros {
    ($b:expr, $f:expr, $out:expr, $cnt:expr, $slack:expr, $big:expr, $litp:expr, $onep:expr, $end:expr, $last:expr, $wi:expr, $w:expr) => {
        macro_rules! long {
            ($c:expr, $total:expr) => {{
                let (c, total): (u64, u64) = ($c, $total);
                let recs = total.div_ceil(CAP as u64);
                let more = recs.saturating_sub(1) as usize;
                $big += total;
                if more > $slack || $big > $b.max_len as u64 {
                    return None;
                }
                $slack -= more;
                $cnt[c as usize] += total as u32;
                let mut left = total;
                while left > 0 {
                    let len = left.min(CAP as u64);
                    *$out = ((c << 8) | len) as u16;
                    $out = $out.add(1);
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
                    *($out as *mut u8) = total as u8;
                    *($out as *mut u8).add(1) = c as u8;
                    $out = $out.add(1);
                    $cnt[c as usize] += total as u32;
                }
            }};
        }
        macro_rules! seek {
            () => {{
                loop {
                    if $w != 0 {
                        let t = $w.trailing_zeros() as usize;
                        $w &= $w - 1;
                        break Some(t);
                    }
                    if $wi == $last {
                        break None;
                    }
                    $wi += 1;
                    $w = *$litp.add($wi);
                }
            }};
        }
        macro_rules! count {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = (($onep as *const u8).add(from >> 3) as *const u64).read_unaligned()
                    >> (from & 7);
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }
    };
}

/// Arm A: Verbatim copy of `src/runs.rs::front_avx2_u8` (`0.5.35` @ `0164e72d`).
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_a_verbatim(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<0>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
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
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// Arm M1_word32: Pass 1 emits `gt32`; words with `gt32 == 0` skip the `s < 33` check completely.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_m1_word32(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<2>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let gtp = f.extra.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let mut after = *onep.add(wi) >> 1;
            let mut spw = sp.add(wi * 64);
            if *gtp.add(wi) == 0 {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    let t = steps.add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                // last literal of this word (still s < 33)
                let s = *spw.add(tz) as usize;
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else {
                loop {
                    let s = *spw.add(tz) as usize;
                    if s < 33 {
                        let t = steps.add(s - 1);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    } else {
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
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    }
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// Arm M2_stretch16: Pass 1 emits `gt16`; inside each `s <= 16` stretch (`tz` before first set bit of `w & gt16`),
/// runs a 1-`vpshufb` `STEPS16` (256 B) loop leaving `f1` untouched.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_m2_stretch16(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<1>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let gtp = f.extra.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        let mut gt = *gtp.add(wi);
        loop {
            // `far_bits` has bit k set for remaining literals in this word with s > 16 (including tz itself)
            let gt_cur = gt >> tz;
            if (gt_cur & 1) == 0 {
                // Fast stretch: every literal from `tz` until `stop` (exclusive) has s <= 16.
                // `gt_after` = bits > tz that have s > 16.
                let gt_after = gt & !((1u64 << tz) | ((1u64 << tz) - 1));
                let stop_mask = w & gt_after;
                let stop = if stop_mask != 0 { stop_mask.trailing_zeros() as usize } else { 64 };
                loop {
                    let s = *spw.add(tz) as usize;
                    let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    if w != 0 {
                        let t2 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                        tz = t2;
                        if tz >= stop { break; }
                    } else {
                        let q = wi * 64 + tz;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * 64 + t);
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => {
                                tz = t;
                                after = *onep.add(wi) >> 1;
                                spw = sp.add(wi * 64);
                                gt = *gtp.add(wi);
                                break;
                            }
                            None => return finish_pass2(b, f, cnt, out0, out),
                        }
                    }
                }
                continue;
            }
            // s > 16 (slow single step)
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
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
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => {
                        tz = t;
                        after = *onep.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                        gt = *gtp.add(wi);
                    }
                    None => break,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// Arm M3a_pair16_stretch: Pass 1 emits `gt16`; inside each `s <= 16` stretch (`tz..stop`),
/// consumes pairs of literals `(tz, t2)` via ONE `vpshufb(f0, COMP16[s1*16+s2])`, extracting `c2 | (c1 << 8)`
/// from ONE `vmovd`, leaving `f1` untouched. Leftover odd literal uses `STEPS16`.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_m3a_pair16_stretch(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<1>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let comp16 = COMP16.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let gtp = f.extra.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        let mut gt = *gtp.add(wi);
        'outer: loop {
            if ((gt >> tz) & 1) == 0 {
                // Fast stretch: bits strictly before `stop` (in `w` and `tz`) are s <= 16.
                let stop_mask = w & gt & !((1u64 << tz) | ((1u64 << tz) - 1));
                let stop = if stop_mask != 0 { stop_mask.trailing_zeros() as usize } else { 64 };
                loop {
                    if w != 0 {
                        let t2 = w.trailing_zeros() as usize;
                        if t2 < stop {
                            // Pair (tz, t2), both s <= 16, and both in this word!
                            let w_after_t2 = w & (w - 1);
                            let s1 = *spw.add(tz) as usize;
                            let s2 = *spw.add(t2) as usize;
                            let a = _mm_load_si128((*comp16.add(s1 * 16 + s2)).0.as_ptr() as *const __m128i);
                            f0 = _mm_shuffle_epi8(f0, a);
                            let cc = _mm_cvtsi128_si32(f0) as u32;
                            let c1 = ((cc >> 8) & 0xff) as u64;
                            let c2 = (cc & 0xff) as u64;
                            emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                            w = w_after_t2;
                            if w != 0 {
                                let t3 = w.trailing_zeros() as usize;
                                w &= w - 1;
                                emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                                tz = t3;
                                if tz >= stop { continue 'outer; }
                                continue;
                            } else {
                                let q = wi * 64 + t2;
                                let next = seek!();
                                let q2 = next.map_or(end, |t| wi * 64 + t);
                                if q2 - q > 22 { return None; }
                                emit!(c2, count!(q, q2), q2 - q);
                                match next {
                                    Some(t) => {
                                        tz = t;
                                        after = *onep.add(wi) >> 1;
                                        spw = sp.add(wi * 64);
                                        gt = *gtp.add(wi);
                                        continue 'outer;
                                    }
                                    None => break 'outer,
                                }
                            }
                        } else {
                            // Single odd literal `tz` (t2 >= stop has s > 16!)
                            w &= w - 1;
                            let s = *spw.add(tz) as usize;
                            let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                            f0 = _mm_shuffle_epi8(f0, a);
                            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                            emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                            tz = t2;
                            continue 'outer;
                        }
                    } else {
                        // Single last literal `tz` in this word
                        let s = *spw.add(tz) as usize;
                        let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                        f0 = _mm_shuffle_epi8(f0, a);
                        let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                        let q = wi * 64 + tz;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * 64 + t);
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => {
                                tz = t;
                                after = *onep.add(wi) >> 1;
                                spw = sp.add(wi * 64);
                                gt = *gtp.add(wi);
                                continue 'outer;
                            }
                            None => break 'outer,
                        }
                    }
                }
            }
            // s > 16
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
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
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => {
                        tz = t;
                        after = *onep.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                        gt = *gtp.add(wi);
                    }
                    None => break,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// Arm M3b_pair16_pure_w1: Pass 1 emits `gt16`; uses `pure = (lit & !gt16)` to detect contiguous
/// `s in 2..=16` runs of length >= 2 (i.e. `w == 1` guaranteed, zero RUNA/RUNB!), consuming pairs
/// with `COMP16` + zero `bzhi`/`shrx`/`cmp 0x7f` for the first literal (and `u32` store `(1,c1,1,c2)`
/// when a 3rd literal immediately follows!).
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_m3b_pair16_pure_w1(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<1>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let comp16 = COMP16.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let gtp = f.extra.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        let mut gt = *gtp.add(wi);
        let mut pure = *litp.add(wi) & !gt;
        'outer: loop {
            // How many consecutive positions starting at `tz` are in `pure` (`s in 2..=16`, no RUN)?
            let run = (!(pure >> tz)).trailing_zeros() as usize;
            if run >= 2 {
                let mut rem = run;
                let mut p = spw.add(tz);
                // Consume full `(s1, s2)` pairs where `s3` is ALSO guaranteed to be a literal (`rem >= 3`)!
                while rem >= 3 {
                    let s1 = *p as usize;
                    let s2 = *p.add(1) as usize;
                    let a = _mm_load_si128((*comp16.add(s1 * 16 + s2)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let cc = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = (cc >> 8) & 0xff;
                    let c2 = cc & 0xff;
                    // Single u32 store: [1, c1, 1, c2]!
                    *(out as *mut u32) = 0x0001_0001u32 | (c1 << 8) | (c2 << 24);
                    out = out.add(2);
                    cnt[c1 as usize] += 1;
                    cnt[c2 as usize] += 1;
                    p = p.add(2);
                    rem -= 2;
                }
                // Advance `tz` and clear consumed bits from `w` (all `run - rem` bits consumed).
                let consumed = run - rem;
                tz += consumed;
                // Now `rem` is either 1 (last literal of pure streak) or 2 (pair whose 2nd run length is unknown).
                if rem == 2 {
                    let s1 = *p as usize;
                    let s2 = *p.add(1) as usize;
                    let a = _mm_load_si128((*comp16.add(s1 * 16 + s2)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let cc = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = (cc >> 8) & 0xff;
                    let c2 = (cc & 0xff) as u64;
                    *(out as *mut u8) = 1;
                    *(out as *mut u8).add(1) = c1 as u8;
                    out = out.add(1);
                    cnt[c1 as usize] += 1;
                    tz += 1;
                    // Remove consumed bits + `tz` from `w`.
                    w = if tz < 63 { *litp.add(wi) & !((1u64 << (tz + 1)) - 1) } else { 0 };
                    if w != 0 {
                        let t2 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        emit!(c2, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                        tz = t2;
                        continue 'outer;
                    } else {
                        let q = wi * 64 + tz;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * 64 + t);
                        if q2 - q > 22 { return None; }
                        emit!(c2, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => {
                                tz = t;
                                after = *onep.add(wi) >> 1;
                                spw = sp.add(wi * 64);
                                gt = *gtp.add(wi);
                                pure = (*litp.add(wi)) & !gt;
                                continue 'outer;
                            }
                            None => break 'outer,
                        }
                    }
                } else {
                    // rem == 1: single `s <= 16` literal at `tz`
                    let s = *p as usize;
                    let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    w = if tz < 63 { *litp.add(wi) & !((1u64 << (tz + 1)) - 1) } else { 0 };
                    if w != 0 {
                        let t2 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                        tz = t2;
                        continue 'outer;
                    } else {
                        let q = wi * 64 + tz;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * 64 + t);
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => {
                                tz = t;
                                after = *onep.add(wi) >> 1;
                                spw = sp.add(wi * 64);
                                gt = *gtp.add(wi);
                                pure = (*litp.add(wi)) & !gt;
                                continue 'outer;
                            }
                            None => break 'outer,
                        }
                    }
                }
            }
            // Fallback (either s > 16 or isolated s <= 16 followed by RUN/gt16/word-end)
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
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
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => {
                        tz = t;
                        after = *onep.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                        gt = *gtp.add(wi);
                        pure = (*litp.add(wi)) & !gt;
                    }
                    None => break,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// Arm M4_word16: word-level `gt16 == 0` fast path using `COMP16` + `STEPS16` (zero stretch-entry branch on mixed words).
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_m4_word16(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<1>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let comp16 = COMP16.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let gtp = f.extra.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let mut after = *onep.add(wi) >> 1;
            let mut spw = sp.add(wi * 64);
            if *gtp.add(wi) == 0 {
                while w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    let a = _mm_load_si128((*comp16.add(s1 * 16 + s2)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let cc = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = ((cc >> 8) & 0xff) as u64;
                    let c2 = (cc & 0xff) as u64;
                    emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    if w != 0 {
                        let t3 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                        tz = t3;
                    } else {
                        let q = wi * 64 + t2;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * 64 + t);
                        if q2 - q > 22 { return None; }
                        emit!(c2, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    }
                }
                let s = *spw.add(tz) as usize;
                let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                f0 = _mm_shuffle_epi8(f0, a);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else {
                loop {
                    let s = *spw.add(tz) as usize;
                    if s < 33 {
                        let t = steps.add(s - 1);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    } else {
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
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    }
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// Arm M4b_word16_single: word-level `gt16 == 0` using `STEPS16` (1-lit/iter; isolates STEPS16 vs COMP16).
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_m4b_word16_single(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<1>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let gtp = f.extra.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let mut after = *onep.add(wi) >> 1;
            let mut spw = sp.add(wi * 64);
            if *gtp.add(wi) == 0 {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                f0 = _mm_shuffle_epi8(f0, a);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else {
                loop {
                    let s = *spw.add(tz) as usize;
                    if s < 33 {
                        let t = steps.add(s - 1);
                        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                        let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                        let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                        let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                        f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                        f0 = nf0;
                    } else {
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
                        if q2 - q > 22 { return None; }
                        emit!(c, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    }
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// Arm M5_eq2_pure: Pass 1 emits `eq2` (`s == 2`). Consecutive `s == 2` streaks of >= 2 toggle `b0, b1`
/// with zero `vpshufb`, zero `bzhi`, zero `cmp 0x7f`, and `u32` stores `[1, b1, 1, b0]`.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_m5_eq2_pure(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<3>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let eq2p = f.extra.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        let mut eq2 = *eq2p.add(wi);
        'outer: loop {
            let run = (!(eq2 >> tz)).trailing_zeros() as usize;
            if run >= 3 {
                // `run >= 3` means at least `run - 1` pure `w=1` swaps alternating (b1, b0, b1, b0...)!
                let top = _mm_cvtsi128_si32(f0) as u32;
                let b0 = top & 0xff;
                let b1 = (top >> 8) & 0xff;
                let pairs = (run - 1) / 2;
                let word = 0x0001_0001u32 | (b1 << 8) | (b0 << 24);
                for _ in 0..pairs {
                    *(out as *mut u32) = word;
                    out = out.add(2);
                }
                cnt[b1 as usize] += pairs as u32;
                cnt[b0 as usize] += pairs as u32;
                // (2, 2) is identity on f0! If `(run - 1)` is odd, do one extra b1 and swap (0, 1).
                let consumed = pairs * 2;
                tz += consumed;
                w = if tz < 63 { *litp.add(wi) & !((1u64 << (tz + 1)) - 1) } else { 0 };
            }
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cv), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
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
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => {
                        tz = t;
                        after = *onep.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                        eq2 = *eq2p.add(wi);
                        continue 'outer;
                    }
                    None => break 'outer,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// Arm M6_v3b_ctrl: calibrated 3-shuffle V3b control on Skylake-SP.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_m6_v3b_ctrl(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<0>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS_V3B.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let mv = _mm_load_si128((*t).m.as_ptr() as *const __m128i);
                let sh = _mm_alignr_epi8::<15>(f1, f0);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bv));
                f1 = _mm_blendv_epi8(f1, sh, mv);
                f0 = nf0;
            } else {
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
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

// ============================================================================
// Round 2 rescue arms (fixed 16B Mask16, inline vpmaxub/vpsubusb/vptest,
// compact 4096B COMP16_4K, loop-peel control R0, cold-outlined variants R6/R7)
// ============================================================================

#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn pass1_cold(syms: &[u8], f: &mut Scratch) -> usize {
    pass1::<0>(syms, f)
}

#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn second_cold(tail: *mut u8, t: usize, f1: __m128i) -> u8 {
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    second(tail, t, f1, idx)
}

macro_rules! step_lt33 {
    ($steps:expr, $s:expr, $f0:expr, $f1:expr) => {{
        let t = $steps.add($s - 1);
        let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
        let bv = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
        let cv = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
        let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
        let nf0 = _mm_or_si128(_mm_shuffle_epi8($f0, a), _mm_shuffle_epi8($f1, bv));
        $f1 = _mm_or_si128(_mm_shuffle_epi8($f1, cv), _mm_shuffle_epi8($f0, d));
        $f0 = nf0;
    }};
}

macro_rules! step_any {
    ($steps:expr, $tail:expr, $idx:expr, $s:expr, $f0:expr, $f1:expr) => {{
        if $s < 33 {
            step_lt33!($steps, $s, $f0, $f1);
        } else {
            let v = second($tail, $s - 33, $f1, $idx);
            $f1 = _mm_alignr_epi8::<15>($f1, $f0);
            $f0 = _mm_or_si128(_mm_slli_si128::<1>($f0), _mm_cvtsi32_si128(v as i32));
        }
    }};
}

macro_rules! step_any_cold {
    ($steps:expr, $tail:expr, $s:expr, $f0:expr, $f1:expr) => {{
        if $s < 33 {
            step_lt33!($steps, $s, $f0, $f1);
        } else {
            let v = second_cold($tail, $s - 33, $f1);
            $f1 = _mm_alignr_epi8::<15>($f1, $f0);
            $f0 = _mm_or_si128(_mm_slli_si128::<1>($f0), _mm_cvtsi32_si128(v as i32));
        }
    }};
}

/// R0_peel_only: Control isolating `while w != 0` last-literal peel (NO gt32/gt16 check!).
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_r0_peel_only(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<0>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let after = *onep.add(wi) >> 1;
            let spw = sp.add(wi * 64);
            while w != 0 {
                let s = *spw.add(tz) as usize;
                step_any!(steps, tail, idx, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            }
            let s = *spw.add(tz) as usize;
            step_any!(steps, tail, idx, s, f0, f1);
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            let q = wi * 64 + tz;
            let next = seek!();
            let q2 = next.map_or(end, |t| wi * 64 + t);
            if q2 - q > 22 { return None; }
            emit!(c, count!(q, q2), q2 - q);
            match next {
                Some(t) => { tz = t; continue 'word; }
                None => break 'word,
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// R1_word32_inline: Pass 1 unchanged (no `f.extra`); inline `vpmaxub + vpsubusb + vptest` per 64B word.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_r1_word32_inline(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<0>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let v32 = _mm256_set1_epi8(32);
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let after = *onep.add(wi) >> 1;
            let spw = sp.add(wi * 64);
            let all_lt33 = wi < last && {
                let x0 = _mm256_loadu_si256(spw as *const __m256i);
                let x1 = _mm256_loadu_si256(spw.add(32) as *const __m256i);
                let d = _mm256_subs_epu8(_mm256_max_epu8(x0, x1), v32);
                _mm256_testz_si256(d, d) != 0
            };
            if all_lt33 {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    step_lt33!(steps, s, f0, f1);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                step_lt33!(steps, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    step_any!(steps, tail, idx, s, f0, f1);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                step_any!(steps, tail, idx, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// R2_word32_and_word16_comp: Pass 1 unchanged; single `vpmaxub` classifies `all_lt17` (COMP16_4K 2-lit)
/// and `all_lt33` (zero-`s<33`-check STEPS), else peeled standard loop.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_r2_word32_and_word16_comp(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<0>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let comp16 = COMP16_4K.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let v16 = _mm256_set1_epi8(16);
    let v32 = _mm256_set1_epi8(32);
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let after = *onep.add(wi) >> 1;
            let spw = sp.add(wi * 64);
            let (all_lt17, all_lt33) = if wi < last {
                let x0 = _mm256_loadu_si256(spw as *const __m256i);
                let x1 = _mm256_loadu_si256(spw.add(32) as *const __m256i);
                let mx = _mm256_max_epu8(x0, x1);
                let d16 = _mm256_subs_epu8(mx, v16);
                if _mm256_testz_si256(d16, d16) != 0 {
                    (true, true)
                } else {
                    let d32 = _mm256_subs_epu8(mx, v32);
                    (false, _mm256_testz_si256(d32, d32) != 0)
                }
            } else {
                (false, false)
            };
            if all_lt17 {
                while w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    let a = _mm_load_si128((*comp16.add(s1 * 16 + s2 - 34)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let cc = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = ((cc >> 8) & 0xff) as u64;
                    let c2 = (cc & 0xff) as u64;
                    emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    if w != 0 {
                        let t3 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                        tz = t3;
                    } else {
                        let q = wi * 64 + t2;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * 64 + t);
                        if q2 - q > 22 { return None; }
                        emit!(c2, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    }
                }
                let s = *spw.add(tz) as usize;
                let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                f0 = _mm_shuffle_epi8(f0, a);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else if all_lt33 {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    step_lt33!(steps, s, f0, f1);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                step_lt33!(steps, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    step_any!(steps, tail, idx, s, f0, f1);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                step_any!(steps, tail, idx, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// R3_word16_comp_4k: Pass 1 unchanged; inline `all_lt17` -> 4 KiB `COMP16_4K`, else standard loop.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_r3_word16_comp_4k(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1::<0>(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let comp16 = COMP16_4K.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let v16 = _mm256_set1_epi8(16);
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let after = *onep.add(wi) >> 1;
            let spw = sp.add(wi * 64);
            let all_lt17 = wi < last && {
                let x0 = _mm256_loadu_si256(spw as *const __m256i);
                let x1 = _mm256_loadu_si256(spw.add(32) as *const __m256i);
                let d16 = _mm256_subs_epu8(_mm256_max_epu8(x0, x1), v16);
                _mm256_testz_si256(d16, d16) != 0
            };
            if all_lt17 {
                while w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    let a = _mm_load_si128((*comp16.add(s1 * 16 + s2 - 34)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let cc = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = ((cc >> 8) & 0xff) as u64;
                    let c2 = (cc & 0xff) as u64;
                    emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    if w != 0 {
                        let t3 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                        tz = t3;
                    } else {
                        let q = wi * 64 + t2;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * 64 + t);
                        if q2 - q > 22 { return None; }
                        emit!(c2, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    }
                }
                let s = *spw.add(tz) as usize;
                let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                f0 = _mm_shuffle_epi8(f0, a);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    step_any!(steps, tail, idx, s, f0, f1);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                step_any!(steps, tail, idx, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// R6_word16_comp_only_nospill: R3 with `pass1_cold` + `second_cold` to keep `f1` and `spw` in registers.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_r6_word16_comp_only_nospill(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1_cold(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, _idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let steps16 = STEPS16.0.as_ptr();
    let comp16 = COMP16_4K.0.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let v16 = _mm256_set1_epi8(16);
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let after = *onep.add(wi) >> 1;
            let spw = sp.add(wi * 64);
            let all_lt17 = wi < last && {
                let x0 = _mm256_loadu_si256(spw as *const __m256i);
                let x1 = _mm256_loadu_si256(spw.add(32) as *const __m256i);
                let d16 = _mm256_subs_epu8(_mm256_max_epu8(x0, x1), v16);
                _mm256_testz_si256(d16, d16) != 0
            };
            if all_lt17 {
                while w != 0 {
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let s1 = *spw.add(tz) as usize;
                    let s2 = *spw.add(t2) as usize;
                    let a = _mm_load_si128((*comp16.add(s1 * 16 + s2 - 34)).0.as_ptr() as *const __m128i);
                    f0 = _mm_shuffle_epi8(f0, a);
                    let cc = _mm_cvtsi128_si32(f0) as u32;
                    let c1 = ((cc >> 8) & 0xff) as u64;
                    let c2 = (cc & 0xff) as u64;
                    emit!(c1, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    if w != 0 {
                        let t3 = w.trailing_zeros() as usize;
                        w &= w - 1;
                        emit!(c2, _bzhi_u64(after, t3 as u32) >> t2, t3 - t2);
                        tz = t3;
                    } else {
                        let q = wi * 64 + t2;
                        let next = seek!();
                        let q2 = next.map_or(end, |t| wi * 64 + t);
                        if q2 - q > 22 { return None; }
                        emit!(c2, count!(q, q2), q2 - q);
                        match next {
                            Some(t) => { tz = t; continue 'word; }
                            None => break 'word,
                        }
                    }
                }
                let s = *spw.add(tz) as usize;
                let a = _mm_load_si128((*steps16.add(s - 1)).0.as_ptr() as *const __m128i);
                f0 = _mm_shuffle_epi8(f0, a);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    step_any_cold!(steps, tail, s, f0, f1);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                step_any_cold!(steps, tail, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}

/// R7_word32_inline_nospill: R1 with `pass1_cold` + `second_cold` to keep `f1` and `spw` in registers.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn arm_r7_word32_inline_nospill(b: &BlockInput, f: &mut Scratch) -> Option<usize> {
    f.trusted = false; f.len = 0; f.injective = false;
    let m = b.syms.len();
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 { return None; }
    let end = pass1_cold(&b.syms, f);
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let (mut f0, mut f1, tail, _idx, mut slack, out0, mut out) = init_pass2(b, f, &mut rows);
    let steps = STEPS.as_ptr();
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let last = end / 64;
    let v32 = _mm256_set1_epi8(32);
    let (mut wi, mut w) = (0usize, *litp);
    p2_macros!(b, f, out, cnt, slack, big, litp, onep, end, last, wi, w);
    let first = seek!();
    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 { return None; }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 { long!(*b.s2u.as_ptr() as u64, open_len); }
    if let Some(mut tz) = first {
        'word: loop {
            let after = *onep.add(wi) >> 1;
            let spw = sp.add(wi * 64);
            let all_lt33 = wi < last && {
                let x0 = _mm256_loadu_si256(spw as *const __m256i);
                let x1 = _mm256_loadu_si256(spw.add(32) as *const __m256i);
                let d = _mm256_subs_epu8(_mm256_max_epu8(x0, x1), v32);
                _mm256_testz_si256(d, d) != 0
            };
            if all_lt33 {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    step_lt33!(steps, s, f0, f1);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                step_lt33!(steps, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            } else {
                while w != 0 {
                    let s = *spw.add(tz) as usize;
                    step_any_cold!(steps, tail, s, f0, f1);
                    let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                    let t2 = w.trailing_zeros() as usize;
                    w &= w - 1;
                    emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                    tz = t2;
                }
                let s = *spw.add(tz) as usize;
                step_any_cold!(steps, tail, s, f0, f1);
                let c = _mm_cvtsi128_si32(f0) as u8 as u64;
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                if q2 - q > 22 { return None; }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => { tz = t; continue 'word; }
                    None => break 'word,
                }
            }
        }
    }
    finish_pass2(b, f, cnt, out0, out)
}
