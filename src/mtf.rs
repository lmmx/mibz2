//! Phase 2: RUNA/RUNB runs and move-to-front undone, into the BWT's last column (`ll`)
//! and its byte counts, with libbzip2's checks: a run's weight below 2^21, and the block
//! no longer than its stream's level allows. The scalar loop, or (AVX2 or NEON) libbzip2's
//! two-level list: its first 32 bytes in two registers, the move of an index below 32
//! (nearly all of them) a few shuffles with no branch on the index; the rest in memory.

use super::block::Symbols;
use super::{ErrorKind, Kernels};

/// Undo the runs and the move-to-front of `b`'s symbols into `ll` (cleared), counting
/// each byte in `counts`. Returns the block's length.
pub fn mtf(
    b: &Symbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    k: Kernels,
) -> Result<usize, ErrorKind> {
    #[cfg(feature = "scan-oracle")]
    {
        crate::scan_oracle::with_syms(b, |syms| mtf_with_syms(b, syms, ll, counts, k))
    }
    #[cfg(not(feature = "scan-oracle"))]
    {
        mtf_with_syms(b, &b.syms, ll, counts, k)
    }
}

fn mtf_with_syms(
    b: &Symbols,
    syms: &[u16],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    k: Kernels,
) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    {
        if k.avx2 {
            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant)
            return unsafe { mtf_avx2(b, syms, ll, counts) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        if k.neon {
            // SAFETY: `k.neon` is set only when ARMv8 NEON was detected (a `Kernels` invariant)
            return unsafe {
                mtf_neon(
                    b.max_len,
                    &b.seq_to_unseq,
                    b.eob,
                    syms.iter().copied(),
                    ll,
                    counts,
                )
            };
        }
    }
    let _ = k;
    mtf_scalar_with_syms(b, syms, ll, counts)
}

/// A run's weight (N in libbzip2) refused at this, so its length cannot overflow
const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024;

pub fn mtf_scalar(
    b: &Symbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    #[cfg(feature = "scan-oracle")]
    {
        crate::scan_oracle::with_syms(b, |syms| mtf_scalar_with_syms(b, syms, ll, counts))
    }
    #[cfg(not(feature = "scan-oracle"))]
    {
        mtf_scalar_with_syms(b, &b.syms, ll, counts)
    }
}

fn mtf_scalar_with_syms(
    b: &Symbols,
    syms: &[u16],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    ll.clear();
    ll.reserve(b.max_len);
    *counts = [0; 256];
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let (mut run, mut weight) = (0u32, 1u32);
    for &s in syms {
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                return Err(ErrorKind::RunTooLong);
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            if ll.len() + run as usize > b.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = b.seq_to_unseq[list[0] as usize];
            counts[c as usize] += run;
            ll.resize(ll.len() + run as usize, c);
            (run, weight) = (0, 1);
        }
        if s == b.eob {
            break;
        }
        if ll.len() >= b.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let nn = (s - 1) as usize;
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        let c = b.seq_to_unseq[v as usize];
        counts[c as usize] += 1;
        ll.push(c);
    }
    Ok(ll.len())
}

/// The list's first level, its bytes 0-31 as two 16-byte sub-lists in registers (`f0`,
/// `f1`): the move of index nn < 32 as three byte shuffles, an or and a blend, with no
/// branch on nn and no load or store on the chain from one symbol to the next. Row nn:
/// `a`, `f0`'s own shuffle (index nn < 16 to the front, the bytes before it a byte on;
/// for nn >= 16 every byte a byte on, the front cleared); `b`, `f1`'s byte nn - 16 to
/// `f0`'s front (nn >= 16; nothing below 16); `m`, the bytes of `f1` that take the byte
/// before them (`f0`'s last at 0), those up to nn - 16 (nn >= 16; none below 16).
#[cfg(target_arch = "x86_64")]
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Step {
    a: [u8; 16],
    b: [u8; 16],
    m: [u8; 16],
    _pad: [u8; 16],
}

#[cfg(target_arch = "x86_64")]
const fn steps() -> [Step; 32] {
    const Z: u8 = 0x80; // a shuffle's zero
    let mut t = [Step {
        a: [0; 16],
        b: [Z; 16],
        m: [0; 16],
        _pad: [0; 16],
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
            } else {
                t[nn].a[i] = if i == 0 { Z } else { (i - 1) as u8 };
                if i == 0 {
                    t[nn].b[i] = (nn - 16) as u8;
                }
                if i <= nn - 16 {
                    t[nn].m[i] = 0xff;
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

/// The second level's move of its byte t (the list's t + 32), returned: the bytes before
/// it a byte on, `f1`'s last byte in at 0. Row j (of 7, at `tail + 32j`, 32-aligned) takes
/// the last byte of row j - 1, of `f1` for row 0, by a lane permute and a byte align in
/// registers. Every load is a whole aligned row or a byte inside one, as the stores before
/// it wrote them, so each forwards from one store (a load across two stores waits for them
/// to commit). Row 0 alone for t < 32, nearly all of them; else every row, with no branch
/// on how many: up to t whole (the bytes 32j + i <= t), none past it.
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

/// libbzip2's two-level list (`mtfa`, `mtfbase`: 16 sub-lists of 16), vectorised. The
/// first level, sub-lists 0 and 1, is held in registers (`Step`). The second, the list's
/// bytes 32-255, is in memory as 7 aligned rows of 32 (`second`): the move of index
/// nn >= 32 takes byte nn - 32 out and moves the bytes before it a byte on, each row in
/// registers taking the last byte of the row before it (of `f1`, for the first), with no
/// call: with a memmove there as well as the long runs' memset, the compiler kept `f1` in
/// memory through the whole loop, and the chain with it; with the memset alone it spills
/// `f0` and `f1` around that call only. (libbzip2's moving bases
/// save byte copies: with 32-byte vectors a row costs a load and a store whether it moves
/// one byte or 32, so the rows stay where they are.)
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn mtf_avx2(
    b: &Symbols,
    syms: &[u16],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    use std::arch::x86_64::*;
    let max = b.max_len;
    ll.clear();
    ll.reserve(max);
    *counts = [0; 256];
    // the list as bytes (each symbol's seq_to_unseq), not indices: a move permutes both
    // alike, so the front is the byte with no lookup
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    // the second level, the list's bytes 32-255
    #[repr(align(64))]
    struct Rows([u8; 224]);
    let mut rows = Rows([0u8; 224]);
    rows.0.copy_from_slice(&s2u[32..]);
    let tail = rows.0.as_mut_ptr();
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    let (mut run, mut weight) = (0u32, 1u32);
    // `n` bytes written at `out`; every write below is checked against `max`, which
    // `ll`'s capacity holds
    let out = ll.as_mut_ptr();
    let mut n = 0usize;
    let mut result = Ok(());
    for &s in syms {
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                result = Err(ErrorKind::RunTooLong);
                break;
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            if n + run as usize > max {
                result = Err(ErrorKind::BlockTooLong);
                break;
            }
            let c = _mm_cvtsi128_si32(f0) as u8;
            counts[c as usize] += run;
            if run <= 64 && n + 64 <= max {
                // a short run as two 32-byte stores of its byte: the bytes past the run are
                // still inside `ll`'s capacity (n + 64 <= max), and are written again by
                // what follows or left past the length set at the end
                let v = _mm256_broadcastb_epi8(f0);
                _mm256_storeu_si256(out.add(n) as *mut __m256i, v);
                _mm256_storeu_si256(out.add(n + 32) as *mut __m256i, v);
            } else {
                std::ptr::write_bytes(out.add(n), c, run as usize);
            }
            n += run as usize;
            (run, weight) = (0, 1);
        }
        if s == b.eob {
            break;
        }
        if n >= max {
            result = Err(ErrorKind::BlockTooLong);
            break;
        }
        // A decoded symbol is below the alphabet (s <= 256 here, so nn <= 255). `Symbols`'
        // fields are public, so a hand-built one could hold more; clamped, its index stays
        // inside the list (t <= 223 in `second`), whatever byte it then names
        let nn = ((s - 1) as usize).min(255);
        if nn < 32 {
            let t = steps.add(nn);
            let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
            let bb = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
            let m = _mm_load_si128((*t).m.as_ptr() as *const __m128i);
            let g0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
            f1 = _mm_blendv_epi8(f1, _mm_alignr_epi8::<15>(f1, f0), m);
            f0 = g0;
        } else {
            let v = second(tail, nn - 32, f1, idx);
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        }
        let c = _mm_cvtsi128_si32(f0) as u8;
        counts[c as usize] += 1;
        *out.add(n) = c;
        n += 1;
    }
    // SAFETY: the first n bytes were written above, n <= max <= capacity
    ll.set_len(n);
    result.map(|()| n)
}

/// ARMv8 NEON first-level move table for indices `nn < 32` across the 32-byte concatenation
/// `(f0, f1)`: `vqtbl2q_u8` permutes any 16 bytes from both registers in a single `tbl`
/// instruction, so each row is 32 bytes (`i0`, `i1`, 1 KiB total).
#[cfg(target_arch = "aarch64")]
#[repr(C, align(32))]
#[derive(Clone, Copy)]
pub(crate) struct NeonStep {
    pub(crate) i0: [u8; 16],
    pub(crate) i1: [u8; 16],
}

#[cfg(target_arch = "aarch64")]
const fn neon_steps() -> [NeonStep; 32] {
    let mut t = [NeonStep {
        i0: [0; 16],
        i1: [0; 16],
    }; 32];
    let mut nn = 0;
    while nn < 32 {
        let mut k = 0;
        while k < 16 {
            t[nn].i0[k] = if k == 0 {
                nn as u8
            } else if k <= nn {
                (k - 1) as u8
            } else {
                k as u8
            };
            t[nn].i1[k] = if nn < 16 {
                (16 + k) as u8
            } else if k == 0 {
                15
            } else if k <= nn - 16 {
                (16 + k - 1) as u8
            } else {
                (16 + k) as u8
            };
            k += 1;
        }
        nn += 1;
    }
    t
}

#[cfg(target_arch = "aarch64")]
pub(crate) static NEON_STEPS: [NeonStep; 32] = neon_steps();

/// ARMv8 NEON second-level move of index `t` (list index `t + 32`, `t < 224`) across
/// 14 aligned 16-byte rows at `tail`, shifting `f1[15]` into byte 0.
///
/// # Safety
///
/// ARMv8 NEON must be available; `tail` must point to 224 initialized, 16-byte aligned bytes;
/// `t < 224`.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
#[inline]
pub(crate) unsafe fn second_neon(
    tail: *mut u8,
    t: usize,
    f1: std::arch::aarch64::uint8x16_t,
    idx: std::arch::aarch64::uint8x16_t,
) -> u8 {
    use std::arch::aarch64::*;
    debug_assert!(t < 224);
    let v = *tail.add(t);
    let tv = vdupq_n_u8(t as u8);
    if t < 16 {
        let r0 = vld1q_u8(tail);
        let m0 = vcleq_u8(idx, tv);
        vst1q_u8(tail, vbslq_u8(m0, vextq_u8::<15>(f1, r0), r0));
    } else if t < 32 {
        let r0 = vld1q_u8(tail);
        let r1 = vld1q_u8(tail.add(16));
        let m1 = vcleq_u8(vaddq_u8(idx, vdupq_n_u8(16)), tv);
        vst1q_u8(tail, vextq_u8::<15>(f1, r0));
        vst1q_u8(tail.add(16), vbslq_u8(m1, vextq_u8::<15>(r0, r1), r1));
    } else {
        let r: [uint8x16_t; 14] = std::array::from_fn(|j| vld1q_u8(tail.add(16 * j)));
        for j in 0..14 {
            let p = vaddq_u8(idx, vdupq_n_u8((16 * j) as u8));
            let m = vcleq_u8(p, tv);
            let prev = if j == 0 { f1 } else { r[j - 1] };
            vst1q_u8(
                tail.add(16 * j),
                vbslq_u8(m, vextq_u8::<15>(prev, r[j]), r[j]),
            );
        }
    }
    v
}

/// ARMv8 NEON twin of `mtf_avx2`: first 32 list bytes in `(f0, f1)` permuted with two
/// `vqtbl2q_u8` (`tbl`) instructions per literal, remaining 224 bytes in 14 aligned rows.
///
/// # Safety
///
/// ARMv8 NEON must be available.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn mtf_neon(
    max: usize,
    s2u: &[u8; 256],
    eob: u16,
    syms: impl Iterator<Item = u16>,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    use std::arch::aarch64::*;
    ll.clear();
    ll.reserve(max);
    *counts = [0; 256];
    // SAFETY: `s2u` has 256 bytes, so loading `0..16`, `16..32` and copying `32..256` are in bounds.
    let mut f0 = vld1q_u8(s2u.as_ptr());
    let mut f1 = vld1q_u8(s2u.as_ptr().add(16));
    #[repr(align(16))]
    struct Rows([u8; 224]);
    let mut rows = Rows([0u8; 224]);
    rows.0.copy_from_slice(&s2u[32..]);
    let tail = rows.0.as_mut_ptr();
    const IDX_ARR: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let idx = vld1q_u8(IDX_ARR.as_ptr());
    let steps = NEON_STEPS.as_ptr();
    let (mut run, mut weight) = (0u32, 1u32);
    let out = ll.as_mut_ptr();
    let mut n = 0usize;
    let mut result = Ok(());
    for s in syms {
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                result = Err(ErrorKind::RunTooLong);
                break;
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            if n + run as usize > max {
                result = Err(ErrorKind::BlockTooLong);
                break;
            }
            let c = vgetq_lane_u8::<0>(f0);
            counts[c as usize] += run;
            if run <= 64 && n + 64 <= max {
                // SAFETY: `n + 64 <= max <= ll.capacity()`, so writing 64 bytes is in bounds;
                // bytes past `n + run` are overwritten by subsequent writes or excluded by `set_len`.
                let v = vdupq_laneq_u8::<0>(f0);
                vst1q_u8(out.add(n), v);
                vst1q_u8(out.add(n + 16), v);
                vst1q_u8(out.add(n + 32), v);
                vst1q_u8(out.add(n + 48), v);
            } else {
                // SAFETY: `n + run <= max <= ll.capacity()`.
                std::ptr::write_bytes(out.add(n), c, run as usize);
            }
            n += run as usize;
            (run, weight) = (0, 1);
        }
        if s == eob {
            break;
        }
        if n >= max {
            result = Err(ErrorKind::BlockTooLong);
            break;
        }
        let nn = ((s - 1) as usize).min(255);
        if nn < 32 {
            // SAFETY: `nn < 32 == NEON_STEPS.len()`.
            let t = steps.add(nn);
            let i0 = vld1q_u8((*t).i0.as_ptr());
            let i1 = vld1q_u8((*t).i1.as_ptr());
            let pair = uint8x16x2_t(f0, f1);
            f0 = vqtbl2q_u8(pair, i0);
            f1 = vqtbl2q_u8(pair, i1);
        } else {
            // SAFETY: `32 <= nn <= 255`, so `nn - 32 < 224`.
            let v = second_neon(tail, nn - 32, f1, idx);
            f1 = vextq_u8::<15>(f0, f1);
            f0 = vextq_u8::<15>(vdupq_n_u8(v), f0);
        }
        let c = vgetq_lane_u8::<0>(f0);
        counts[c as usize] += 1;
        // SAFETY: `n < max <= ll.capacity()`.
        *out.add(n) = c;
        n += 1;
    }
    // SAFETY: the first `n` bytes were initialized above and `n <= max <= ll.capacity()`.
    ll.set_len(n);
    result.map(|()| n)
}

/// The rows a count checkpoint spans: `mtf_checkpoints` records the byte counts at every
/// multiple of it, so a build that splits the rows among threads at those points knows
/// each range's first slot in every bucket without counting it (the cooperative
/// inversion's build, research for now: #78, #81)
pub const CHECKPOINT: usize = 16 << 10;

/// `mtf`, also recording in `checkpoints` (cleared) the counts of `ll[..i * CHECKPOINT]`
/// for each i with i * CHECKPOINT at most the block's length, the first all zero. Its
/// result, `ll` and `counts` are `mtf`'s on every input, its errors included; the
/// checkpoints are complete only where it succeeds.
pub fn mtf_checkpoints(
    b: &Symbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    checkpoints: &mut Vec<[u32; 256]>,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    #[cfg(feature = "scan-oracle")]
    {
        crate::scan_oracle::with_syms(b, |syms| {
            mtf_checkpoints_with_syms(b, syms, ll, counts, checkpoints, k)
        })
    }
    #[cfg(not(feature = "scan-oracle"))]
    {
        mtf_checkpoints_with_syms(b, &b.syms, ll, counts, checkpoints, k)
    }
}

fn mtf_checkpoints_with_syms(
    b: &Symbols,
    syms: &[u16],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    checkpoints: &mut Vec<[u32; 256]>,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    {
        if k.avx2 {
            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant)
            return unsafe { mtf_checkpoints_avx2(b, syms, ll, counts, checkpoints) };
        }
    }
    let _ = (k, syms);
    mtf_checkpoints_scalar(b, ll, counts, checkpoints)
}

/// The scalar twin: `mtf_scalar`, then the checkpoints counted from its output, a second
/// pass over `ll` that the AVX2 kernel doesn't make
pub fn mtf_checkpoints_scalar(
    b: &Symbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    checkpoints: &mut Vec<[u32; 256]>,
) -> Result<usize, ErrorKind> {
    let r = mtf_scalar(b, ll, counts);
    checkpoints.clear();
    let mut cum = [0u32; 256];
    checkpoints.push(cum);
    if r.is_ok() {
        for chunk in ll.chunks_exact(CHECKPOINT) {
            for &c in chunk {
                cum[c as usize] += 1;
            }
            checkpoints.push(cum);
        }
    }
    r
}

/// `mtf_checkpoints_avx2`'s list and its slack, in the kernel's frame: aligned to 512 bytes,
/// so that it lies in one page wherever the frame falls (its 320 bytes fill one 512-byte
/// slot, and a page is a whole number of slots).
///
/// Aligned to 64 alone, the list straddled a page boundary at 4 of the 64 places a frame
/// can put it in a page (the four starts whose 320 bytes run past the page's end).
/// The kernel's shifts are unaligned loads and stores along the list (`ptr::copy`), and
/// across a page boundary they cost up to twice the block's move-to-front on a block of a
/// symbol a row (docs/journal/2026-11-10-team-runs-port.md, section 6). On a worker thread
/// the depth is the build's, so a build either had the cost on every such block or never.
#[cfg(target_arch = "x86_64")]
#[repr(align(512))]
struct PagedList([u8; 320]);

#[cfg(target_arch = "x86_64")]
const _: () = {
    let (size, align) = (
        std::mem::size_of::<PagedList>(),
        std::mem::align_of::<PagedList>(),
    );
    // one aligned slot, and a 4 KiB page a whole number of them: no straddle
    assert!(size == align && 4096 % align == 0);
};

/// `mtf_avx2`'s loop unchanged but for its limit, the nearer of the block's end and the
/// next checkpoint, fixed for the loop as `max` is there. Where it stops at that limit,
/// the outer loop, entered once every `CHECKPOINT` bytes, tells the block's end (`mtf`'s
/// error) from a checkpoint, copies the counts, splits a run that crosses one, and takes
/// the symbol it stopped at. Making the checkpoints in the loop itself instead put more
/// state live in it and cost about twice as much (the coop journal's §14.4, §15).
///
/// The compiler fence after the list's new front is stored emits no instruction. It keeps
/// `mtf_avx2`'s order, that store before the count's increment: the next symbol's 32-byte
/// list load overlaps it, can't be forwarded from it and waits for it to commit, so with
/// the store later that wait takes in the `s2u` load and the count's update (§15.1).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn mtf_checkpoints_avx2(
    b: &Symbols,
    syms_slice: &[u16],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    checkpoints: &mut Vec<[u32; 256]>,
) -> Result<usize, ErrorKind> {
    use std::arch::x86_64::*;
    use std::sync::atomic::{compiler_fence, Ordering};
    let max = b.max_len;
    ll.clear();
    ll.reserve(max);
    *counts = [0; 256];
    checkpoints.clear();
    checkpoints.push([0; 256]);
    let mut store = PagedList([0u8; 320]);
    // the list at store[32..288], with slack before it for the shifted load
    for i in 0..256 {
        store.0[32 + i] = i as u8;
    }
    let base = store.0.as_mut_ptr().add(32);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let s2u = &b.seq_to_unseq;
    let (mut run, mut weight) = (0u32, 1u32);
    // `n` bytes written at `out`; every write below is checked against `max` (through the
    // limit, at most `max`), which `ll`'s capacity holds
    let out = ll.as_mut_ptr();
    let mut n = 0usize;
    let mut result = Ok(());
    // `mtf_avx2`'s byte step: symbol $s's byte moved to the front and written at n
    macro_rules! byte {
        ($s:expr) => {{
            // (s - 1 < 256: a symbol is below the alphabet, at most 257)
            let nn = ($s - 1) as usize;
            let v = *base.add(nn);
            if nn < 32 {
                let old = _mm256_load_si256(base as *const __m256i);
                let shifted = _mm256_loadu_si256(base.sub(1) as *const __m256i);
                let m = _mm256_cmpgt_epi8(_mm256_set1_epi8(nn as i8 + 1), idx); // i <= nn
                _mm256_store_si256(base as *mut __m256i, _mm256_blendv_epi8(old, shifted, m));
            } else {
                std::ptr::copy(base, base.add(1), nn);
            }
            *base = v;
            compiler_fence(Ordering::SeqCst);
            let c = s2u[v as usize];
            counts[c as usize] += 1;
            *out.add(n) = c;
            n += 1;
        }};
    }
    let mut next = CHECKPOINT;
    let mut syms = syms_slice.iter();
    'block: loop {
        let limit = max.min(next);
        // `mtf_avx2`'s loop, `max` replaced by `limit`; `at` the symbol it stopped before
        let mut at = None;
        for &s in syms.by_ref() {
            if s <= 1 {
                if weight >= MAX_RUN_WEIGHT {
                    result = Err(ErrorKind::RunTooLong);
                    break 'block;
                }
                run += (s as u32 + 1) * weight;
                weight <<= 1;
                continue;
            }
            if run != 0 {
                if n + run as usize > limit {
                    at = Some(s);
                    break;
                }
                let c = s2u[*base as usize];
                counts[c as usize] += run;
                std::ptr::write_bytes(out.add(n), c, run as usize);
                n += run as usize;
                (run, weight) = (0, 1);
            }
            if s == b.eob {
                break 'block;
            }
            if n >= limit {
                at = Some(s);
                break;
            }
            byte!(s);
        }
        // the symbols ran out with no end-of-block symbol: `mtf_avx2`'s loop ends there too
        let Some(s) = at else { break 'block };
        if run != 0 {
            // a run past the limit: past the block's end, `mtf`'s error; else it crosses
            // one or more checkpoints, written up to each, then the copy
            if n + run as usize > max {
                result = Err(ErrorKind::BlockTooLong);
                break 'block;
            }
            let c = s2u[*base as usize];
            let mut left = run as usize;
            while n + left >= next {
                let part = next - n;
                counts[c as usize] += part as u32;
                std::ptr::write_bytes(out.add(n), c, part);
                (n, left) = (next, left - part);
                checkpoints.push(*counts);
                next += CHECKPOINT;
            }
            counts[c as usize] += left as u32;
            std::ptr::write_bytes(out.add(n), c, left);
            n += left;
            (run, weight) = (0, 1);
            // then the symbol after the run, as `mtf_avx2`'s loop takes it (n < next here)
            if s == b.eob {
                break 'block;
            }
            if n >= max {
                result = Err(ErrorKind::BlockTooLong);
                break 'block;
            }
        } else {
            // a byte at the limit: at the block's end, `mtf`'s error; else n == next, and
            // the bytes before it complete a checkpoint
            if n >= max {
                result = Err(ErrorKind::BlockTooLong);
                break 'block;
            }
            checkpoints.push(*counts);
            next += CHECKPOINT;
        }
        byte!(s);
    }
    // a block that ends on a checkpoint completes it
    if result.is_ok() && n == next {
        checkpoints.push(*counts);
    }
    // SAFETY: the first n bytes were written above, n <= max <= capacity
    ll.set_len(n);
    result.map(|()| n)
}

/// Compact `u8` twin of [`mtf`], operating directly on [`CompactSymbols`] (`u8` bytes +
/// sparse `pos256` with implicit `EOB` at `bytes.len()`).
pub(crate) fn mtf_compact(
    b: &crate::block::CompactSymbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    k: Kernels,
) -> Result<usize, ErrorKind> {
    #[cfg(feature = "scan-oracle")]
    {
        crate::scan_oracle::with_syms_compact(b, |bytes, pos256| {
            mtf_compact_with_syms(b, bytes, pos256, ll, counts, k)
        })
    }
    #[cfg(not(feature = "scan-oracle"))]
    {
        mtf_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, ll, counts, k)
    }
}

fn mtf_compact_with_syms(
    b: &crate::block::CompactSymbols,
    bytes: &[u8],
    pos256: &[u32],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    k: Kernels,
) -> Result<usize, ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    {
        if k.avx2 {
            // SAFETY: `k.avx2` is set only when AVX2 was detected (a `Kernels` invariant).
            return unsafe { mtf_avx2_compact(b, bytes, pos256, ll, counts) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    if k.neon {
        // Compact symbols have no explicit end marker. Add one that cannot be a literal,
        // so a final run is flushed just as for the public u16 input. No widened buffer.
        const END: u16 = 257;
        let mut wide = pos256.iter().copied().peekable();
        let syms = bytes.iter().enumerate().map(|(i, &s)| {
            // 256 is represented by a 255 placeholder. No other byte needs the side list.
            if s == 255 && wide.peek().is_some_and(|&p| p as usize == i) {
                wide.next();
                256
            } else {
                u16::from(s)
            }
        });
        // SAFETY: `k.neon` requires NEON. Both the byte array and the side list are
        // accessed by safe iteration. The kernel guards its stores by max_len.
        let n = unsafe {
            mtf_neon(
                b.max_len,
                &b.seq_to_unseq,
                END,
                syms.chain([END]),
                ll,
                counts,
            )
        }?;
        // Every valid entry has a corresponding 255 placeholder. A missed entry
        // also catches a duplicate, out-of-order or out-of-range index.
        if wide.next().is_some() {
            return Err(ErrorKind::Internal("invalid pos256".into()));
        }
        return Ok(n);
    }
    let _ = k;
    mtf_scalar_compact_with_syms(b, bytes, pos256, ll, counts)
}

pub(crate) fn mtf_scalar_compact_with_syms(
    b: &crate::block::CompactSymbols,
    bytes: &[u8],
    pos256: &[u32],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    ll.clear();
    ll.reserve(b.max_len);
    *counts = [0; 256];
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let (mut run, mut weight) = (0u32, 1u32);
    let mut pi = 0usize;
    for (i, &sb) in bytes.iter().enumerate() {
        let s: u16 = if pi < pos256.len() && pos256[pi] as usize == i {
            pi += 1;
            256
        } else {
            sb as u16
        };
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                return Err(ErrorKind::RunTooLong);
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            if ll.len() + run as usize > b.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = b.seq_to_unseq[list[0] as usize];
            counts[c as usize] += run;
            ll.resize(ll.len() + run as usize, c);
            (run, weight) = (0, 1);
        }
        if ll.len() >= b.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let nn = (s - 1) as usize;
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        let c = b.seq_to_unseq[v as usize];
        counts[c as usize] += 1;
        ll.push(c);
    }
    if run != 0 {
        if ll.len() + run as usize > b.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let c = b.seq_to_unseq[list[0] as usize];
        counts[c as usize] += run;
        ll.resize(ll.len() + run as usize, c);
    }
    Ok(ll.len())
}

/// Segmented AVX2 MTF over compact `u8` symbols + sparse `pos256` side-list.
///
/// Iterating contiguous slices `&bytes[cur..pi]` between sorted `pos256` positions removes
/// both per-symbol `s == b.eob` and per-symbol `s == 256` checks from the inner hot loop.
///
/// # Safety
///
/// AVX2 must be available; `pos256` must be strictly increasing indices strictly below
/// `bytes.len()`. `ll` reserves `b.max_len` bytes and every write is guarded by `n < max`
/// or `n + run <= max` (with the 64-byte SIMD short-run fast path guarded by `n + 64 <= max`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn mtf_avx2_compact(
    b: &crate::block::CompactSymbols,
    bytes: &[u8],
    pos256: &[u32],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    use std::arch::x86_64::*;
    let max = b.max_len;
    ll.clear();
    ll.reserve(max);
    *counts = [0; 256];
    let s2u = &b.seq_to_unseq;
    // SAFETY: `s2u` has 256 bytes, so loading bytes `0..16` and `16..32` is in bounds.
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct Rows([u8; 224]);
    let mut rows = Rows([0u8; 224]);
    rows.0.copy_from_slice(&s2u[32..]);
    let tail = rows.0.as_mut_ptr();
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    let (mut run, mut weight) = (0u32, 1u32);
    let out = ll.as_mut_ptr();
    let mut n = 0usize;

    macro_rules! flush_run {
        () => {{
            if run != 0 {
                if n + run as usize > max {
                    ll.set_len(n);
                    return Err(ErrorKind::BlockTooLong);
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                counts[c as usize] += run;
                if run <= 64 && n + 64 <= max {
                    let v = _mm256_broadcastb_epi8(f0);
                    // SAFETY: `n + 64 <= max <= ll.capacity()`: both 32-byte stores are inside the
                    // reserved buffer; only the first `run` bytes count (`n += run`).
                    _mm256_storeu_si256(out.add(n) as *mut __m256i, v);
                    _mm256_storeu_si256(out.add(n + 32) as *mut __m256i, v);
                } else {
                    // SAFETY: `n + run <= max <= ll.capacity()`, checked above.
                    std::ptr::write_bytes(out.add(n), c, run as usize);
                }
                n += run as usize;
                run = 0;
                weight = 1;
            }
        }};
    }

    macro_rules! run_slice {
        ($sl:expr) => {{
            for &sb in $sl {
                if sb <= 1 {
                    if weight >= MAX_RUN_WEIGHT {
                        ll.set_len(n);
                        return Err(ErrorKind::RunTooLong);
                    }
                    run += (sb as u32 + 1) * weight;
                    weight <<= 1;
                    continue;
                }
                flush_run!();
                if n >= max {
                    ll.set_len(n);
                    return Err(ErrorKind::BlockTooLong);
                }
                let nn = (sb - 1) as usize;
                if nn < 32 {
                    // SAFETY: `2 <= sb`, so `1 <= nn < 32` is within `STEPS: [Step; 32]`, whose
                    // `#[repr(C, align(64))]` fields are 16-byte aligned for `_mm_load_si128`.
                    let t = steps.add(nn);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let bb = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let m = _mm_load_si128((*t).m.as_ptr() as *const __m128i);
                    let g0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                    f1 = _mm_blendv_epi8(f1, _mm_alignr_epi8::<15>(f1, f0), m);
                    f0 = g0;
                } else {
                    // SAFETY: `32 <= nn <= 254` (`sb <= 255`), so `nn - 32 <= 222 < 224`; `tail` is
                    // 64-byte aligned with 224 initialised bytes.
                    let v = second(tail, nn - 32, f1, idx);
                    f1 = _mm_alignr_epi8::<15>(f1, f0);
                    f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                }
                let c = _mm_cvtsi128_si32(f0) as u8;
                counts[c as usize] += 1;
                // SAFETY: `n < max <= ll.capacity()`, checked above.
                *out.add(n) = c;
                n += 1;
            }
        }};
    }

    let mut cur = 0usize;
    for &p in pos256 {
        let pi = p as usize;
        if pi >= bytes.len() || pi < cur {
            ll.set_len(n);
            return Err(ErrorKind::Internal("unsorted pos256".into()));
        }
        run_slice!(&bytes[cur..pi]);
        flush_run!();
        if n >= max {
            ll.set_len(n);
            return Err(ErrorKind::BlockTooLong);
        }
        // `s == 256` => `nn == 255` => `tail` index `223`.
        // SAFETY: index `223 < 224` (as above).
        let v = second(tail, 223, f1, idx);
        f1 = _mm_alignr_epi8::<15>(f1, f0);
        f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        let c = _mm_cvtsi128_si32(f0) as u8;
        counts[c as usize] += 1;
        // SAFETY: `n < max <= ll.capacity()`, checked above.
        *out.add(n) = c;
        n += 1;
        cur = pi + 1;
    }
    run_slice!(&bytes[cur..]);
    if run != 0 {
        if n + run as usize > max {
            ll.set_len(n);
            return Err(ErrorKind::BlockTooLong);
        }
        let c = _mm_cvtsi128_si32(f0) as u8;
        counts[c as usize] += run;
        if run <= 64 && n + 64 <= max {
            let v = _mm256_broadcastb_epi8(f0);
            // SAFETY: as in `flush_run!`: `n + 64 <= max <= ll.capacity()`.
            _mm256_storeu_si256(out.add(n) as *mut __m256i, v);
            _mm256_storeu_si256(out.add(n + 32) as *mut __m256i, v);
        } else {
            // SAFETY: `n + run <= max <= ll.capacity()`, checked above.
            std::ptr::write_bytes(out.add(n), c, run as usize);
        }
        n += run as usize;
    }
    // SAFETY: the first `n` bytes were written above and `n <= max <= ll.capacity()`.
    ll.set_len(n);
    Ok(n)
}

/// Compact `u8` twin of [`mtf_checkpoints`].
pub(crate) fn mtf_checkpoints_compact(
    b: &crate::block::CompactSymbols,
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
    checkpoints: &mut Vec<[u32; 256]>,
    k: Kernels,
) -> Result<usize, ErrorKind> {
    let r = mtf_compact(b, ll, counts, k);
    checkpoints.clear();
    let mut cum = [0u32; 256];
    checkpoints.push(cum);
    if r.is_ok() {
        for chunk in ll.chunks_exact(CHECKPOINT) {
            for &c in chunk {
                cum[c as usize] += 1;
            }
            checkpoints.push(cum);
        }
    }
    r
}

#[cfg(test)]
mod compact_tests {
    use super::*;
    use crate::block::{CompactSymbols, SymBuf, Symbols};

    #[test]
    fn miri_compact_mtf_pos256_edges() {
        let mut s2u = [0u8; 256];
        for (i, slot) in s2u.iter_mut().enumerate() {
            *slot = (i as u8).wrapping_mul(29).wrapping_add(7);
        }
        let cases: &[(&str, u16, usize, Vec<u16>)] = &[
            ("empty", 256, 1000, vec![256]),
            ("run_only", 256, 1000, vec![0, 1, 0, 0, 1, 256]),
            (
                "n_in_use_255",
                256,
                10_000,
                (0..150u16)
                    .map(|i| match i % 7 {
                        0 => 0,
                        1 => 1,
                        2 => 255,
                        3 => 254,
                        _ => (i * 13 % 255) + 1,
                    })
                    .chain([256])
                    .collect(),
            ),
            ("pos256_index0", 257, 1000, vec![256, 2, 3, 257]),
            ("pos256_end", 257, 1000, vec![0, 1, 4, 255, 256, 257]),
            (
                "pos256_consecutive_and_runs",
                257,
                10_000,
                vec![
                    256, 256, 0, 1, 256, 255, 256, 256, 256, 0, 0, 1, 33, 256, 1, 0, 256, 257,
                ],
            ),
            (
                "pos256_mixed_wide",
                257,
                10_000,
                (0..200u16)
                    .map(|i| {
                        if i == 0 || i == 1 || i == 63 || i == 64 || i == 128 || i == 199 {
                            256
                        } else if i % 11 == 0 {
                            255
                        } else if i % 5 == 0 {
                            0
                        } else if i % 5 == 1 {
                            1
                        } else {
                            (i * 17 % 254) + 2
                        }
                    })
                    .chain([257])
                    .collect(),
            ),
            (
                "block_too_long_after_256",
                257,
                4,
                vec![256, 2, 0, 0, 0, 257],
            ),
            (
                "run_too_long_with_256",
                257,
                100_000,
                std::iter::once(256)
                    .chain(std::iter::repeat(0).take(40))
                    .chain([257])
                    .collect(),
            ),
        ];

        let test_kernels = [Kernels::scalar(), Kernels::detect()];

        let (mut ll_want, mut ll_got) = (Vec::new(), Vec::new());
        let (mut c_want, mut c_got) = ([0u32; 256], [0u32; 256]);
        let (mut cp_want, mut cp_got) = (Vec::new(), Vec::new());

        for &(label, eob, max_len, ref syms) in cases {
            let b16 = Symbols {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: s2u,
                syms: syms.clone(),
                eob,
                max_len,
            };
            let b8 = CompactSymbols {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: s2u,
                syms: SymBuf::from_u16_slice(syms, eob),
                eob,
                max_len,
            };
            if eob <= 256 {
                assert_eq!(b8.syms.pos256.capacity(), 0, "{label}: zero pos256 alloc");
            }
            for k in test_kernels {
                let want = mtf(&b16, &mut ll_want, &mut c_want, k);
                let got = mtf_compact(&b8, &mut ll_got, &mut c_got, k);
                assert_eq!(got, want, "mtf {label}, {k:?}");
                if got.is_ok() {
                    assert_eq!(ll_got, ll_want, "mtf ll {label}, {k:?}");
                    assert_eq!(c_got, c_want, "mtf counts {label}, {k:?}");
                }
                let want_cp = mtf_checkpoints(&b16, &mut ll_want, &mut c_want, &mut cp_want, k);
                let got_cp = mtf_checkpoints_compact(&b8, &mut ll_got, &mut c_got, &mut cp_got, k);
                assert_eq!(got_cp, want_cp, "mtf_checkpoints {label}, {k:?}");
                if got_cp.is_ok() {
                    assert_eq!(ll_got, ll_want, "cp ll {label}, {k:?}");
                    assert_eq!(c_got, c_want, "cp counts {label}, {k:?}");
                    assert_eq!(cp_got, cp_want, "cp checkpoints {label}, {k:?}");
                }
            }
        }
    }
    /// Bijective base-2 run symbols (`0` = RUNA, `1` = RUNB) for a run of exactly `len` rows
    fn run_syms(mut len: u32, out: &mut Vec<u16>) {
        while len > 0 {
            if len & 1 == 1 {
                out.push(0);
                len = (len - 1) / 2;
            } else {
                out.push(1);
                len = (len - 2) / 2;
            }
        }
    }

    // A new Vec for every case. Spare capacity from a larger block would hide a
    // short-run SIMD store past max_len. Include both sides of the 64-byte guard,
    // pos256, a run immediately before the end marker and the no-room error.
    #[test]
    fn miri_compact_mtf_fresh_run_store() {
        let k = Kernels::detect();
        for run in [1, 63, 64, 65] {
            for remaining in [0, 1, 48, 63, 64, 65] {
                let mut syms = vec![2, 32, 33, 255, 256];
                let max_len = syms.len() + remaining;
                run_syms(run, &mut syms);
                syms.push(257);
                let public = Symbols {
                    crc: 0,
                    orig_ptr: 0,
                    seq_to_unseq: std::array::from_fn(|i| i as u8),
                    syms,
                    eob: 257,
                    max_len,
                };
                let compact = CompactSymbols {
                    crc: 0,
                    orig_ptr: 0,
                    seq_to_unseq: public.seq_to_unseq,
                    syms: SymBuf::from_u16_slice(&public.syms, public.eob),
                    eob: public.eob,
                    max_len,
                };
                let (mut expected, mut counts) = (Vec::new(), [0; 256]);
                let want = mtf_scalar(&public, &mut expected, &mut counts);
                for narrow in [false, true] {
                    let (mut col, mut got_counts) = (Vec::new(), [0; 256]);
                    let got = if narrow {
                        mtf_compact(&compact, &mut col, &mut got_counts, k)
                    } else {
                        mtf(&public, &mut col, &mut got_counts, k)
                    };
                    assert_eq!(got, want);
                    assert_eq!(col, expected);
                    assert_eq!(got_counts, counts);
                }
            }
        }
    }

    /// The compact MTF against the `u16` MTF on random blocks, on both kernel sets: every list
    /// index (the `STEPS` / second-row boundary at 31 and 32 included), symbol 256, and runs of
    /// exactly 1..=70 rows (the wide-store boundary at 64 and 65) and longer, with bounds that
    /// cut some blocks short. Added from the B5 mutation testing (`B5-mutants.md`).
    #[test]
    fn compact_mtf_random_parity() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut below = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let mut s2u = [0u8; 256];
        for (i, slot) in s2u.iter_mut().enumerate() {
            *slot = (i as u8).wrapping_mul(29).wrapping_add(7);
        }
        let kernels = [Kernels::scalar(), Kernels::detect()];
        for case in 0..600 {
            let in_use = match below(3) {
                0 => 256,
                1 => 33 + below(224) as u16,
                _ => 1 + below(256) as u16,
            };
            let eob = in_use + 1;
            let mut syms = Vec::new();
            let len = below(400) as usize;
            while syms.len() < len {
                match below(4) {
                    0 => {
                        let run = match below(4) {
                            0 => 63 + below(4) as u32,
                            1 => 1 + below(70) as u32,
                            2 => 100 + below(3000) as u32,
                            _ => 1 + below(8) as u32,
                        };
                        run_syms(run, &mut syms);
                    }
                    _ if in_use > 1 => {
                        // a list index in 1..in_use, often at the 31/32 boundary
                        let nn = match below(3) {
                            0 => (30 + below(4)).min(in_use as u64 - 1).max(1),
                            _ => 1 + below(in_use as u64 - 1),
                        };
                        syms.push(nn as u16 + 1);
                    }
                    _ => syms.push(below(2) as u16),
                }
            }
            syms.push(eob);
            let max_len = match below(4) {
                0 => 1 + below(2000) as usize,
                _ => 900_000,
            };
            let b16 = Symbols {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: s2u,
                syms: syms.clone(),
                eob,
                max_len,
            };
            let b8 = CompactSymbols {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: s2u,
                syms: SymBuf::from_u16_slice(&syms, eob),
                eob,
                max_len,
            };
            for k in kernels {
                check(&b16, &b8, k, &format!("case {case}"));
            }
        }
        // a block ending one row short of, at, and one or two rows past its bound, by a run in the
        // middle (then a literal) or at the end, at both wide-store sides of 64 rows
        for max_len in [1usize, 2, 63, 64, 65, 66, 129, 1000] {
            for total in [max_len.saturating_sub(1), max_len, max_len + 1, max_len + 2] {
                for at_end in [false, true] {
                    if total < 3 {
                        continue;
                    }
                    let mut syms = vec![2u16];
                    let run = (total - 1 - usize::from(!at_end)) as u32;
                    run_syms(run, &mut syms);
                    if !at_end {
                        syms.push(3);
                    }
                    syms.push(257);
                    let b16 = Symbols {
                        crc: 0,
                        orig_ptr: 0,
                        seq_to_unseq: s2u,
                        syms: syms.clone(),
                        eob: 257,
                        max_len,
                    };
                    let b8 = CompactSymbols {
                        crc: 0,
                        orig_ptr: 0,
                        seq_to_unseq: s2u,
                        syms: SymBuf::from_u16_slice(&syms, 257),
                        eob: 257,
                        max_len,
                    };
                    for k in kernels {
                        check(
                            &b16,
                            &b8,
                            k,
                            &format!("bound {max_len}, {total} rows, at end {at_end}"),
                        );
                    }
                }
            }
        }
    }

    /// One block through both MTFs on kernel `k`, the compact one into a fresh buffer whose
    /// spare capacity is poisoned, so a row it leaves unwritten shows
    fn check(b16: &Symbols, b8: &CompactSymbols, k: Kernels, what: &str) {
        let (mut ll_want, mut c_want) = (Vec::new(), [0u32; 256]);
        let mut ll_got = vec![0xa5u8; b8.max_len.min(1 << 20) + 128];
        ll_got.clear();
        let mut c_got = [7u32; 256];
        let want = mtf(b16, &mut ll_want, &mut c_want, k);
        let got = mtf_compact(b8, &mut ll_got, &mut c_got, k);
        // (on an error too: no row is ever written past the bound, the capacity reserved)
        assert!(
            ll_got.len() <= b8.max_len,
            "{what}, {k:?}: rows past the bound"
        );
        assert_eq!(got, want, "{what}, {k:?}");
        if got.is_ok() {
            assert!(ll_got == ll_want, "{what}, {k:?}: the column");
            assert_eq!(c_got, c_want, "{what}, {k:?}: the counts");
        }
    }

    /// The SIMD compact MTFs refuse `pos256` entries out of order or out of range (the
    /// scanner never makes them; the kernel checks rather than trusts them)
    #[test]
    fn compact_mtf_simd_refuses_bad_pos256() {
        let k = Kernels::detect();
        if !k.avx2 && !k.neon() {
            return;
        }
        let mut b = CompactSymbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: std::array::from_fn(|i| i as u8),
            syms: SymBuf {
                bytes: vec![2, 255, 3, 255],
                pos256: vec![1, 4],
            },
            eob: 257,
            max_len: 1000,
        };
        let (mut ll, mut c) = (Vec::new(), [0u32; 256]);
        assert!(
            matches!(
                mtf_compact(&b, &mut ll, &mut c, k),
                Err(ErrorKind::Internal(_))
            ),
            "past the end"
        );
        b.syms.pos256 = vec![3, 1];
        assert!(
            matches!(
                mtf_compact(&b, &mut ll, &mut c, k),
                Err(ErrorKind::Internal(_))
            ),
            "out of order"
        );
        b.syms.pos256 = vec![1, 3];
        assert_eq!(mtf_compact(&b, &mut ll, &mut c, k), Ok(4), "in order");
    }
}
