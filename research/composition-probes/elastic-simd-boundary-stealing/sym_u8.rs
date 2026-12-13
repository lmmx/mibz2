//! Compact byte-width symbol packet (`SymbolsU8`) + 64-symbol/2-load AVX2 `runs::front` (`u8`).
//!
//! Shipped `Huff::decode_run` already stages symbols as `u8` inside an L1d `chunk: [u8; CHUNK_LEN]`
//! with rare symbol `256` positions in `Patches`, then widens every byte to `u16` on flush.
//! `SymbolsU8` keeps the byte stream directly (`Vec<u8>`, 2x smaller) plus sparse `patches_256:
//! Vec<u32>` (empty on 100% of `alpha < 258` blocks), encoding `eob` implicitly as `syms.len()`.
//!
//! `front_u8_avx2` builds the exact same `Runs` struct as shipped `runs::front_avx2` with:
//! - Pass 1: 2x 256-bit loads per 64 symbols (64 B vs 128 B), zero `packs_epi16`, zero
//!   `permute4x64_epi64`, and zero in-loop `eob` checks (setting bit `end` in `one` once).
//! - Pass 2: 1-byte literal loads (`*spw.add(tz) as u8`), mapping patched `0` to symbol `256`
//!   on the cold `>= 33` branch with zero extra instructions on the 98.5% `2..=32` fast path.

use crate::bits::Bits;
use crate::block::{self, ScanScratch, Symbols};
use crate::bwt::InverseBwt;
use crate::runs::Runs;
use crate::{bwt, decode_owned, rle, ErrorKind, Kernels, Scratch};

const CAP: u32 = 127;

/// Compact byte-width block symbol packet (50% memory/bandwidth vs `block::Symbols`).
pub struct SymbolsU8 {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    /// MTF/RLE2 symbols before EOB as `u8`; rare symbol `256` stored as `0` with its index in `patches_256`.
    pub syms: Vec<u8>,
    pub patches_256: Vec<u32>,
    pub eob: u16,
    pub max_len: usize,
}

impl SymbolsU8 {
    /// Materialise a `block::Symbols` (`Vec<u16>` with trailing `eob`) for scalar/column fallback.
    pub fn into_u16_with(mut self, mut u16_buf: Vec<u16>) -> (Symbols, Vec<u8>, Vec<u32>) {
        u16_buf.clear();
        u16_buf.reserve(self.syms.len() + 1);
        u16_buf.extend(self.syms.iter().map(|&b| u16::from(b)));
        for &p in &self.patches_256 {
            u16_buf[p as usize] = 256;
        }
        u16_buf.push(self.eob);
        let syms_u8 = std::mem::take(&mut self.syms);
        let patches = std::mem::take(&mut self.patches_256);
        let sym = Symbols {
            crc: self.crc,
            orig_ptr: self.orig_ptr,
            seq_to_unseq: self.seq_to_unseq,
            syms: u16_buf,
            eob: self.eob,
            max_len: self.max_len,
        };
        (sym, syms_u8, patches)
    }

    pub fn byte_len(&self) -> usize {
        self.syms.len() + self.patches_256.len() * 4
    }
}

#[allow(clippy::large_enum_variant)]
pub enum ItemU8 {
    Block(SymbolsU8),
    End(u32),
}

/// Read the next block or stream-end directly into `SymbolsU8` (zero `u8 -> u16` widening).
pub fn read_item_u8_with_scratch(
    br: &mut Bits,
    level: u32,
    syms: Vec<u8>,
    patches_256: Vec<u32>,
    scratch: &mut ScanScratch,
) -> Result<ItemU8, (ErrorKind, Vec<u8>, Vec<u32>)> {
    block::read_item_u8_raw(br, level, syms, patches_256, scratch)
}

/// Build `Runs` directly from `SymbolsU8` via AVX2 (64 bytes per 64 symbols, zero `u16` widening).
/// Returns `None` on the exact same edge/error cases where shipped `runs::front_avx2` falls back
/// to scalar `front_scalar` (22+ run symbols, `len > max_len`, `m >= 2^24`).
///
/// # Safety
/// AVX2, BMI1, BMI2, LZCNT and POPCNT must be available.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn front_u8_avx2(b: &SymbolsU8, f: &mut Runs) -> Option<usize> {
    use crate::runs::{second_pub, STEPS_PUB};
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;

    f.trusted = false;
    f.len = 0;
    let end = b.syms.len();
    let m = end + 1; // logical length including implicit EOB
    let sp = b.syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 {
        return None;
    }

    // ---- Pass 1: 64-symbol `u64` bitmaps from 2x 256-bit `u8` loads (no packs/permute/eob) ----
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);

    let mut wi = 0usize;
    let n64 = end >> 6;
    while wi < n64 {
        let p0 = unsafe { sp.add(wi * 64) };
        let x0 = unsafe { _mm256_loadu_si256(p0 as *const __m256i) };
        let x1 = unsafe { _mm256_loadu_si256(p0.add(32) as *const __m256i) };
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_min_epu8(x0, v1), x0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_min_epu8(x1, v1), x1)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        let l64 = !((r0 as u64) | ((r1 as u64) << 32));
        let o64 = !((a0 as u64) | ((a1 as u64) << 32));
        unsafe {
            *lit_base.add(wi) = l64;
            *one_base.add(wi) = o64;
        }
        wi += 1;
    }

    // Tail symbols `[wi * 64 .. end)` plus implicit EOB at bit `end` (lit = 0, one = 1).
    let (mut l64, mut o64) = (0u64, 0u64);
    let rem = end - wi * 64;
    let tail_p = unsafe { sp.add(wi * 64) };
    for t in 0..rem {
        let s = unsafe { *tail_p.add(t) };
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    // EOB bit at `rem < 64`: `one` bit = 1, `lit` bit = 0.
    o64 |= 1u64 << rem;
    unsafe {
        *lit_base.add(wi) = l64;
        *one_base.add(wi) = o64;
        wi += 1;
        *lit_base.add(wi) = 0;
        *one_base.add(wi) = 0;
        *lit_base.add(wi + 1) = 0;
        *one_base.add(wi + 1) = 0;
        f.lit.set_len(wi + 2);
        f.one.set_len(wi + 2);
    }

    // Apply sparse symbol-256 patches (empty on 100% of `alpha < 258` blocks).
    if !b.patches_256.is_empty() {
        for &pos in &b.patches_256 {
            let p = pos as usize;
            let bit = 1u64 << (p & 63);
            f.lit[p >> 6] |= bit;
            f.one[p >> 6] |= bit;
        }
    }

    // ---- Pass 2: 2-cycle 128-bit `(f0, f1)` STEPS + `[u32; 256]` counts ----
    let s2u = &b.seq_to_unseq;
    let mut f0 = unsafe { _mm_loadu_si128(s2u.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i) };
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    }
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS_PUB.as_ptr();
    let mut slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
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
                unsafe {
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                }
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
                unsafe {
                    *(out as *mut u8) = total as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                }
                cnt[c as usize] += total as u32;
            }
        }};
    }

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
    if open_len > 0 {
        long!(unsafe { *s2u.as_ptr() as u64 }, open_len);
    }

    if let Some(mut tz) = first {
        let mut after = unsafe { *onep.add(wi) >> 1 };
        let mut spw = unsafe { sp.add(wi * 64) };
        loop {
            let s = unsafe { *spw.add(tz) as usize };
            if s.wrapping_sub(2) < 31 {
                let t = unsafe { steps.add(s - 1) };
                let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
                let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
                let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
                let dd = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, dd));
                f0 = nf0;
            } else {
                let real_s = if s == 0 { 256 } else { s };
                let v = unsafe { second_pub(tail, (real_s - 1).min(255) - 32, f1, idx) };
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;

            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let total = _bzhi_u64(after, t2 as u32) >> tz;
                emit!(c, total, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(end, |t| wi * 64 + t);
                let span = q2 - q;
                if span > 22 {
                    return None;
                }
                let total = count!(q, q2);
                emit!(c, total, span);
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

    let mut n = 0usize;
    for &c in &cnt {
        n += c as usize;
    }
    if n > b.max_len {
        return None;
    }
    f.counts = cnt;
    unsafe {
        f.runs.set_len(out.offset_from(out0) as usize);
    }
    f.trusted = n < (1 << 24);
    f.len = n;
    Some(n)
}

/// Decode a `SymbolsU8` block directly into an output buffer using `front_u8_avx2` ->
/// `OpenCells::invert_runs` -> `rle::unrle_in_place` + CRC check, with exact fallback to
/// production `decode_owned` on non-runs / rare edge / error cases.
pub fn decode_owned_u8(
    b: SymbolsU8,
    k: Kernels,
    s: &mut Scratch<bwt::OpenCells>,
    u16_scratch: &mut Vec<u16>,
    given: Option<Vec<u8>>,
) -> Result<(Vec<u8>, Vec<u8>, Vec<u32>), (ErrorKind, Vec<u8>, Vec<u32>)> {
    let takes_runs = crate::runs::takes_runs_u8(&b);
    #[cfg(target_arch = "x86_64")]
    if s.inverse.reads_runs() && takes_runs && crate::runs::front_fast_pub(k) {
        if let Some(n) = unsafe { front_u8_avx2(&b, &mut s.runs) } {
            let (crc, orig_ptr) = (b.crc, b.orig_ptr);
            let syms_u8 = b.syms;
            let patches = b.patches_256;
            if orig_ptr as usize >= n {
                return Err((ErrorKind::BadOrigPtr, syms_u8, patches));
            }
            let mut out = given.unwrap_or_default();
            out.reserve(n.saturating_sub(out.len()));
            let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);
            if !done {
                return Err((
                    ErrorKind::Internal("u8 run records failed to tile block".into()),
                    syms_u8,
                    patches,
                ));
            }
            let computed = match rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k) {
                Ok(c) => c,
                Err(e) => return Err((e, syms_u8, patches)),
            };
            if computed != crc {
                return Err((
                    ErrorKind::BlockCrc {
                        stored: crc,
                        computed,
                    },
                    syms_u8,
                    patches,
                ));
            }
            return Ok((out, syms_u8, patches));
        }
    }

    let (mut sym16, syms_u8, patches) = b.into_u16_with(std::mem::take(u16_scratch));
    let r = decode_owned(&mut sym16, k, s, |n, v16| {
        *u16_scratch = v16;
        let mut v = given.unwrap_or_default();
        v.reserve(n.saturating_sub(v.len()));
        v
    });
    if u16_scratch.capacity() == 0 {
        *u16_scratch = std::mem::take(&mut sym16.syms);
    }
    match r {
        Ok(v) => Ok((v, syms_u8, patches)),
        Err(e) => Err((e, syms_u8, patches)),
    }
}
