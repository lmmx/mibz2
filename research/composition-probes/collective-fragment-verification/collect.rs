//! Collective verification and fused consumption mechanisms for fragmented bzip2 output.
//!
//! Preserves exact CRC-32/BZIP2 (POLY = 0x04C1_1DB7, MSB-first, init !0, final xor !0)
//! and exact #3102 `Fold` semantics (8-byte LE word sum with block-end 0..7 byte tail).
//!
//! Safety: zero raw-pointer memory dereferences; all SIMD loops use safe slice-to-array
//! conversions and value-based intrinsics inside `#[target_feature]` functions, with a
//! single `is_x86_feature_detected!`-guarded dispatch and a safe scalar fallback.

use std::sync::OnceLock;

pub const POLY: u32 = 0x04C1_1DB7;
const P33: u64 = (1u64 << 32) | (POLY as u64);

/// x^n mod P(x) in GF(2)[x] / (x^32 + POLY), MSB-first non-reflected.
pub const fn xpow_mod_const(n: u32) -> u32 {
    let mut r: u64 = 1;
    let mut i = 0;
    while i < n {
        r <<= 1;
        if (r & (1u64 << 32)) != 0 {
            r ^= P33;
        }
        i += 1;
    }
    r as u32
}

/// Floor(x^64 / P(x)) in GF(2)[x], a 33-bit constant (bit 32 = 1) for exact Barrett reduction.
const fn barrett_mu() -> u64 {
    let mut q: u64 = 0;
    let mut r: u64 = 1u64 << 32;
    let mut k: i32 = 32;
    while k >= 0 {
        if (r & (1u64 << 32)) != 0 {
            q |= 1u64 << (k as u32);
            r ^= P33;
        }
        r <<= 1;
        k -= 1;
    }
    q
}

const BARRETT_MU: u64 = barrett_mu();

/// Carry-less multiply of two 32-bit polynomials, reduced mod P(x) (scalar reference/helper).
#[inline]
pub fn mul_mod_scalar(a: u32, b: u32) -> u32 {
    let mut prod: u64 = 0;
    let mut aa = a as u64;
    let mut bb = b;
    while bb != 0 {
        if (bb & 1) != 0 {
            prod ^= aa;
        }
        aa <<= 1;
        bb >>= 1;
    }
    for bit in (32..63).rev() {
        if (prod & (1u64 << bit)) != 0 {
            prod ^= P33 << (bit - 32);
        }
    }
    prod as u32
}

/// x^(8 * bytes) mod P(x) for arbitrary `bytes` via binary exponentiation.
#[inline]
pub fn xpow_8bytes(mut bytes: usize) -> u32 {
    let mut base: u32 = xpow_mod_const(8);
    let mut acc: u32 = 1;
    while bytes != 0 {
        if (bytes & 1) != 0 {
            acc = mul_mod_scalar(acc, base);
        }
        base = mul_mod_scalar(base, base);
        bytes >>= 1;
    }
    acc
}

/// Precomputed L1-resident shift tables for collective verification.
///
/// - `shift_1152`: 1152 entries x 8 B = 9 KiB: `[x^(8r + 64) mod P, x^(8r) mod P]` for `r in 0..1152`.
///   Covers `r + delta` for any `r in 0..1024` and chunk offset `delta in 0..128`, enabling
///   depth-1 parallel chunk-to-bucket folding (`DirectChunk-BDR`) with zero bucket boundary checks.
/// - `lo_4096`:    4096 entries x 4 B = 16 KiB: `x^(8r) mod P` for `r in 0..4096`.
/// - `hi_4096`:    512 entries x 4 B = 2 KiB: `x^(8 * 4096 * b) mod P` for `b in 0..512` (up to 2 MiB in O(1)).
/// - `k_shift_16`: 16 entries x 8 B = 128 B: `[x^(8r + 64) mod P, x^(8r) mod P]` for `r in 0..16`.
/// - `pow_4096_step`: `x^(8 * 4096) mod P`.
pub struct ShiftTables {
    pub shift_1152: [[u32; 2]; 1152],
    pub lo_4096: [u32; 4096],
    pub hi_4096: [u32; 512],
    pub k_shift_16: [[u32; 2]; 16],
    pub pow_4096_step: u32,
}

impl ShiftTables {
    pub fn build() -> Self {
        let step8 = xpow_mod_const(8);
        let x64 = xpow_mod_const(64);
        let mut lo_4096 = [0u32; 4096];
        let mut cur = 1u32;
        for slot in &mut lo_4096 {
            *slot = cur;
            cur = mul_mod_scalar(cur, step8);
        }
        let pow_4096_step = cur;
        let mut hi_4096 = [0u32; 512];
        let mut cur_hi = 1u32;
        for slot in &mut hi_4096 {
            *slot = cur_hi;
            cur_hi = mul_mod_scalar(cur_hi, pow_4096_step);
        }
        let mut shift_1152 = [[0u32; 2]; 1152];
        for r in 0..1152 {
            let lo = lo_4096[r];
            let hi = mul_mod_scalar(lo, x64);
            shift_1152[r] = [hi, lo];
        }
        let mut k_shift_16 = [[0u32; 2]; 16];
        for r in 0..16 {
            k_shift_16[r] = shift_1152[r];
        }
        Self {
            shift_1152,
            lo_4096,
            hi_4096,
            k_shift_16,
            pow_4096_step,
        }
    }

    pub fn global() -> &'static Self {
        static TABLES: OnceLock<ShiftTables> = OnceLock::new();
        TABLES.get_or_init(Self::build)
    }

    #[inline]
    pub fn xpow_4096_blocks(&self, b: usize) -> u32 {
        if b < self.hi_4096.len() {
            return self.hi_4096[b];
        }
        let mut base = self.pow_4096_step;
        let mut acc = 1u32;
        let mut e = b;
        while e != 0 {
            if (e & 1) != 0 {
                acc = mul_mod_scalar(acc, base);
            }
            base = mul_mod_scalar(base, base);
            e >>= 1;
        }
        acc
    }

    #[inline]
    pub fn xpow_8bytes_fast(&self, bytes: usize) -> u32 {
        let rem = bytes & 4095;
        let q = bytes >> 12;
        if q == 0 {
            return self.lo_4096[rem];
        }
        let hi = self.xpow_4096_blocks(q);
        if rem == 0 {
            return hi;
        }
        mul_mod_scalar(hi, self.lo_4096[rem])
    }
}

/// Piece-level suffix distances derived from `order` and `offsets`.
/// Charged explicitly in every physical-order arm.
#[inline]
pub fn compute_suffix_distances(
    offsets: &[usize],
    order: &[u16],
    suffix_dists: &mut Vec<u32>,
) -> usize {
    let m = order.len();
    debug_assert_eq!(offsets.len(), m + 1);
    suffix_dists.resize(m, 0);
    let mut d = 0usize;
    for &idx in order.iter().rev() {
        let i = idx as usize;
        suffix_dists[i] = d as u32;
        d += offsets[i + 1] - offsets[i];
    }
    d
}

const LOW_MASK: [u64; 9] = [
    0x0000_0000_0000_0000,
    0x0000_0000_0000_00FF,
    0x0000_0000_0000_FFFF,
    0x0000_0000_00FF_FFFF,
    0x0000_0000_FFFF_FFFF,
    0x0000_00FF_FFFF_FFFF,
    0x0000_FFFF_FFFF_FFFF,
    0x00FF_FFFF_FFFF_FFFF,
    0xFFFF_FFFF_FFFF_FFFF,
];

/// Branchless masked-load phase-shifted Fold over a physical piece `buf_padded[start..start+len]`
/// at logical start `pos`, inside a block of total length `total_len`. Exact in Z / 2^64 Z.
/// Requires >= 8 bytes of readable padding after `start + len`.
#[inline]
pub fn fold_piece_at_phase_padded(
    buf_padded: &[u8],
    start: usize,
    len: usize,
    pos: usize,
    total_len: usize,
) -> u64 {
    let body_end = total_len & !7;
    let l_end = pos + len;
    let body_len = l_end.min(body_end).saturating_sub(pos);
    let mut sum = 0u64;
    if body_len != 0 {
        let mut p = start;
        let end_p = start + body_len;
        let phi = pos & 7;
        if phi != 0 {
            let k = (8 - phi).min(body_len);
            let w = u64::from_le_bytes(buf_padded[p..p + 8].try_into().unwrap()) & LOW_MASK[k];
            sum = sum.wrapping_add(w << (phi * 8));
            p += k;
        }
        while p + 8 <= end_p {
            let w = u64::from_le_bytes(buf_padded[p..p + 8].try_into().unwrap());
            sum = sum.wrapping_add(w);
            p += 8;
        }
        let rem = end_p - p;
        if rem != 0 {
            let w = u64::from_le_bytes(buf_padded[p..p + 8].try_into().unwrap()) & LOW_MASK[rem];
            sum = sum.wrapping_add(w);
        }
    }
    if body_len < len {
        for &b in &buf_padded[start + body_len..start + len] {
            sum = sum.wrapping_add(u64::from(b));
        }
    }
    sum
}

/// Check whether PCLMULQDQ + SSE4.1 + SSSE3 are available at runtime.
#[inline]
pub fn has_clmul() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("pclmulqdq")
            && std::arch::is_x86_feature_detected!("sse4.1")
            && std::arch::is_x86_feature_detected!("ssse3")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

#[inline]
fn crc0_scalar(data: &[u8]) -> u32 {
    mibz2::crc::update(0, data)
}

/// Reusable scratch space for physical-order BDR arms (eliminates per-block heap allocation).
#[derive(Default)]
pub struct BdrScratch {
    pub suffix_dists: Vec<u32>,
    pub buckets: Vec<[u64; 2]>,
}

/// Mechanism M1: Continuous 4-lane 64B-carry streaming CRC across fragmented pieces in logical order.
pub fn crc_live_lane_64b(buf: &[u8], offsets: &[usize], order: &[u16]) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe { x86::crc_live_lane_64b_impl(buf, offsets, order) };
    }
    let mut s = !0u32;
    for &idx in order {
        let i = idx as usize;
        s = mibz2::crc::update(s, &buf[offsets[i]..offsets[i + 1]]);
    }
    !s
}

/// Mechanism M2: L1-resident 4 KiB stitch buffer + continuous 4-lane PCLMULQDQ across logical pieces.
pub fn crc_l1_stitch_4k(buf: &[u8], offsets: &[usize], order: &[u16]) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe { x86::crc_l1_stitch_4k_impl(buf, offsets, order) };
    }
    crc_live_lane_64b(buf, offsets, order)
}

/// Mechanism M3: Physical-order Bucketed Deferred-Reduction Collective CRC (`PhysStream-BDR`).
/// Uses depth-1 parallel chunk-to-bucket folding (`DirectChunk-BDR`) for all pieces <= 128 B
/// (95.4% of Priority-N pieces) and 4-lane `fold64` for pieces > 128 B.
pub fn crc_phys_bdr(
    buf_padded: &[u8],
    offsets: &[usize],
    order: &[u16],
    tables: &ShiftTables,
    scratch: &mut BdrScratch,
) -> u32 {
    let total_len = compute_suffix_distances(offsets, order, &mut scratch.suffix_dists);
    crc_phys_bdr_with_dists(
        buf_padded,
        offsets,
        &scratch.suffix_dists,
        total_len,
        tables,
        &mut scratch.buckets,
    )
}

pub fn crc_phys_bdr_with_dists(
    buf_padded: &[u8],
    offsets: &[usize],
    suffix_dists: &[u32],
    total_len: usize,
    tables: &ShiftTables,
    buckets: &mut Vec<[u64; 2]>,
) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe {
            x86::crc_phys_bdr_direct_chunk_impl(
                buf_padded,
                offsets,
                suffix_dists,
                total_len,
                tables,
                buckets,
            )
        };
    }
    let _ = buckets;
    let mut acc = 0u32;
    for (p, &d) in suffix_dists.iter().enumerate() {
        let c0 = crc0_scalar(&buf_padded[offsets[p]..offsets[p + 1]]);
        acc ^= mul_mod_scalar(c0, tables.xpow_8bytes_fast(d as usize));
    }
    !(acc ^ mul_mod_scalar(!0u32, tables.xpow_8bytes_fast(total_len)))
}

/// Mechanism M4: 4-Piece Interleaved SIMD Physical-Order Collective CRC (`Batch4-PhysStream-BDR`).
pub fn crc_phys_bdr_batch4(
    buf_padded: &[u8],
    offsets: &[usize],
    order: &[u16],
    tables: &ShiftTables,
    scratch: &mut BdrScratch,
) -> u32 {
    let total_len = compute_suffix_distances(offsets, order, &mut scratch.suffix_dists);
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe {
            x86::crc_phys_bdr_batch4_impl(
                buf_padded,
                offsets,
                &scratch.suffix_dists,
                total_len,
                tables,
                &mut scratch.buckets,
            )
        };
    }
    crc_phys_bdr_with_dists(
        buf_padded,
        offsets,
        &scratch.suffix_dists,
        total_len,
        tables,
        &mut scratch.buckets,
    )
}

/// Mechanism M5 Phase 1: Order-independent zero-table SIMD piece digests `C_0(w_p): u32`
/// computed in physical order BEFORE logical order is known.
pub fn compute_piece_digests(buf_padded: &[u8], offsets: &[usize], digests: &mut Vec<u32>) {
    let m = offsets.len() - 1;
    digests.resize(m, 0);
    compute_piece_digests_range(buf_padded, offsets, 0..m, digests);
}

/// Digest a contiguous range of physical pieces `range` into `digests[range]` (hoists SIMD constants
/// once per L1 tile for render-fused emission!).
pub fn compute_piece_digests_range(
    buf_padded: &[u8],
    offsets: &[usize],
    range: std::ops::Range<usize>,
    digests: &mut [u32],
) {
    if range.is_empty() {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        unsafe {
            x86::compute_piece_digests_range_impl(buf_padded, offsets, range.start, range.end, digests)
        };
        return;
    }
    for p in range {
        digests[p] = crc0_scalar(&buf_padded[offsets[p]..offsets[p + 1]]);
    }
}

/// Mechanism M5 Phase 2: Streaming Monotonic-Window Horner Composition (`StreamHorner`).
/// Zero output buffer reads, O(1) `hi_4096` + `lo_4096` lookups, 2-piece packed `pclmulqdq`.
pub fn compose_digests_horner(
    digests: &[u32],
    offsets: &[usize],
    order: &[u16],
    tables: &ShiftTables,
) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe { x86::compose_digests_horner_impl(digests, offsets, order, tables) };
    }
    let mut d = 0usize;
    let mut acc = 0u32;
    for &idx in order.iter().rev() {
        let i = idx as usize;
        acc ^= mul_mod_scalar(digests[i], tables.xpow_8bytes_fast(d));
        d += offsets[i + 1] - offsets[i];
    }
    !(acc ^ mul_mod_scalar(!0u32, tables.xpow_8bytes_fast(d)))
}

/// Mechanism M6 (Early-Late Hybrid):
/// Phase 1 digests ONLY early pieces; Phase 2 composes early digests + folds late gaps directly
/// into the same monotonic window without ever re-reading early output bytes.
pub fn compute_early_digests(
    buf_padded: &[u8],
    offsets: &[usize],
    is_early: &[bool],
    digests: &mut Vec<u32>,
) {
    let m = offsets.len() - 1;
    digests.resize(m, 0);
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        unsafe { x86::compute_early_digests_impl(buf_padded, offsets, is_early, digests) };
        return;
    }
    for p in 0..m {
        if is_early[p] {
            digests[p] = crc0_scalar(&buf_padded[offsets[p]..offsets[p + 1]]);
        }
    }
}

pub fn crc_early_digest_late_direct(
    buf_padded: &[u8],
    offsets: &[usize],
    order: &[u16],
    is_early: &[bool],
    early_digests: &[u32],
    tables: &ShiftTables,
) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe {
            x86::crc_early_digest_late_direct_impl(
                buf_padded,
                offsets,
                order,
                is_early,
                early_digests,
                tables,
            )
        };
    }
    let mut d = 0usize;
    let mut acc = 0u32;
    for &idx in order.iter().rev() {
        let i = idx as usize;
        let c0 = if is_early[i] {
            early_digests[i]
        } else {
            crc0_scalar(&buf_padded[offsets[i]..offsets[i + 1]])
        };
        acc ^= mul_mod_scalar(c0, tables.xpow_8bytes_fast(d));
        d += offsets[i + 1] - offsets[i];
    }
    !(acc ^ mul_mod_scalar(!0u32, tables.xpow_8bytes_fast(d)))
}

/// Mechanism F2: Single-pass fused Continuous 4-Lane 64B-Carry CRC + SSE2 `paddq` Fold.
pub fn fused_live_lane_fold_crc(buf: &[u8], offsets: &[usize], order: &[u16]) -> (u32, u64) {
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe { x86::fused_live_lane_fold_crc_impl(buf, offsets, order) };
    }
    let crc = crc_live_lane_64b(buf, offsets, order);
    let mut fold = 0u64;
    let mut pos = 0usize;
    let total = offsets[offsets.len() - 1];
    for &idx in order {
        let i = idx as usize;
        let len = offsets[i + 1] - offsets[i];
        fold = fold.wrapping_add(fold_piece_at_phase_padded(buf, offsets[i], len, pos, total));
        pos += len;
    }
    (crc, fold)
}

/// Mechanism F3: Single-pass L1 4 KiB Stitch Buffer Fused Continuous 4-Lane CRC + SSE2 `paddq` Fold.
pub fn fused_l1_stitch_4k_fold_crc(buf: &[u8], offsets: &[usize], order: &[u16]) -> (u32, u64) {
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe { x86::fused_l1_stitch_4k_fold_crc_impl(buf, offsets, order) };
    }
    fused_live_lane_fold_crc(buf, offsets, order)
}

/// Mechanism F4: Zero-Scatter Physical-Order Fused DirectChunk-BDR Collective CRC + Branchless Phase-Shifted Fold.
pub fn fused_phys_bdr_fold_crc(
    buf_padded: &[u8],
    offsets: &[usize],
    order: &[u16],
    tables: &ShiftTables,
    scratch: &mut BdrScratch,
) -> (u32, u64) {
    let total_len = compute_suffix_distances(offsets, order, &mut scratch.suffix_dists);
    #[cfg(target_arch = "x86_64")]
    if has_clmul() {
        // SAFETY: `has_clmul()` verified pclmulqdq, sse4.1, ssse3.
        return unsafe {
            x86::fused_phys_bdr_fold_crc_impl(
                buf_padded,
                offsets,
                &scratch.suffix_dists,
                total_len,
                tables,
                &mut scratch.buckets,
            )
        };
    }
    let crc = crc_phys_bdr_with_dists(
        buf_padded,
        offsets,
        &scratch.suffix_dists,
        total_len,
        tables,
        &mut scratch.buckets,
    );
    let mut fold = 0u64;
    for (p, &d) in scratch.suffix_dists.iter().enumerate() {
        let st = offsets[p];
        let len = offsets[p + 1] - st;
        let pos = total_len - d as usize - len;
        fold = fold.wrapping_add(fold_piece_at_phase_padded(buf_padded, st, len, pos, total_len));
    }
    (crc, fold)
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::*;
    use std::arch::x86_64::*;

    const K_64B_HI: i64 = xpow_mod_const(512 + 64) as i64;
    const K_64B_LO: i64 = xpow_mod_const(512) as i64;
    const K_32B_HI: i64 = xpow_mod_const(256 + 64) as i64;
    const K_32B_LO: i64 = xpow_mod_const(256) as i64;
    const K_16B_HI: i64 = xpow_mod_const(128 + 64) as i64;
    const K_16B_LO: i64 = xpow_mod_const(128) as i64;
    const K_1024B_HI: i64 = xpow_mod_const(8 * 1024 + 64) as i64;
    const K_1024B_LO: i64 = xpow_mod_const(8 * 1024) as i64;
    const K_96: i64 = xpow_mod_const(96) as i64;
    const K_64: i64 = xpow_mod_const(64) as i64;
    const K_32: i64 = xpow_mod_const(32) as i64;

    const fn make_shuf_right() -> [[i64; 2]; 17] {
        let mut out = [[0i64; 2]; 17];
        let mut len = 0;
        while len <= 16 {
            let mut b = [0x80u8; 16];
            let mut j = 0;
            while j < len {
                b[j] = (len - 1 - j) as u8;
                j += 1;
            }
            out[len][0] = i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            out[len][1] = i64::from_le_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]);
            len += 1;
        }
        out
    }

    static SHUF_RIGHT: [[i64; 2]; 17] = make_shuf_right();

    #[inline]
    #[target_feature(enable = "sse2")]
    fn load_raw(slice: &[u8]) -> __m128i {
        let lo = i64::from_le_bytes(slice[0..8].try_into().unwrap());
        let hi = i64::from_le_bytes(slice[8..16].try_into().unwrap());
        _mm_set_epi64x(hi, lo)
    }

    #[inline]
    #[target_feature(enable = "ssse3,sse2")]
    fn load_rev(slice: &[u8], rev: __m128i) -> __m128i {
        _mm_shuffle_epi8(load_raw(slice), rev)
    }

    #[inline]
    #[target_feature(enable = "ssse3,sse2")]
    fn load_shuf_mask(len: usize) -> __m128i {
        let m = SHUF_RIGHT[len];
        _mm_set_epi64x(m[1], m[0])
    }

    #[inline]
    #[target_feature(enable = "sse2")]
    fn xor_bucket(slot: &mut [u64; 2], v: __m128i) {
        slot[0] ^= _mm_cvtsi128_si64(v) as u64;
        slot[1] ^= _mm_cvtsi128_si64(_mm_unpackhi_epi64(v, v)) as u64;
    }

    #[inline]
    #[target_feature(enable = "sse2")]
    fn load_bucket(slot: [u64; 2]) -> __m128i {
        _mm_set_epi64x(slot[1] as i64, slot[0] as i64)
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    fn fold_pair(x: __m128i, y: __m128i, k: __m128i) -> __m128i {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    fn shift_128(x: __m128i, k: __m128i) -> __m128i {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(h, l)
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    fn barrett_64(t: __m128i) -> u32 {
        let mu = _mm_set_epi64x(0, BARRETT_MU as i64);
        let poly = _mm_set_epi64x(0, POLY as i64);
        let t_hi = _mm_srli_epi64(t, 32);
        let q = _mm_srli_epi64(_mm_clmulepi64_si128(t_hi, mu, 0x00), 32);
        let qp = _mm_clmulepi64_si128(q, poly, 0x00);
        _mm_cvtsi128_si32(_mm_xor_si128(t, qp)) as u32
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    fn barrett_128_x32(v: __m128i) -> u32 {
        let k96_32 = _mm_set_epi64x(K_96, K_32);
        let u = shift_128(v, k96_32);
        let k64 = _mm_set_epi64x(0, K_64);
        let t = _mm_xor_si128(_mm_clmulepi64_si128(u, k64, 0x01), u);
        barrett_64(t)
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    fn barrett_96_direct(u: __m128i) -> u32 {
        let k64 = _mm_set_epi64x(0, K_64);
        let t = _mm_xor_si128(_mm_clmulepi64_si128(u, k64, 0x01), u);
        barrett_64(t)
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    fn mul_mod_hw(a: u32, b: u32) -> u32 {
        let p = _mm_clmulepi64_si128(_mm_cvtsi32_si128(a as i32), _mm_cvtsi32_si128(b as i32), 0x00);
        barrett_64(p)
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    fn xpow_8bytes_hw(tables: &ShiftTables, bytes: usize) -> u32 {
        let rem = bytes & 4095;
        let q = bytes >> 12;
        if q == 0 {
            return tables.lo_4096[rem];
        }
        let hi = tables.xpow_4096_blocks(q);
        if rem == 0 {
            return hi;
        }
        mul_mod_hw(hi, tables.lo_4096[rem])
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse2")]
    fn reduce_4_to_1(x0: __m128i, x1: __m128i, x2: __m128i, x3: __m128i) -> __m128i {
        let k32 = _mm_set_epi64x(K_32B_HI, K_32B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let t0 = fold_pair(x0, x2, k32);
        let t1 = fold_pair(x1, x3, k32);
        fold_pair(t0, t1, k16)
    }

    /// Tight register-resident 64-byte 4-lane folding loop (no branches or calls inside!).
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    fn fold_chunks64_tight(
        lanes: &mut [__m128i; 4],
        data: &[u8],
        rev: __m128i,
        k64: __m128i,
    ) {
        let mut x0 = lanes[0];
        let mut x1 = lanes[1];
        let mut x2 = lanes[2];
        let mut x3 = lanes[3];
        for blk in data.chunks_exact(64) {
            x0 = fold_pair(x0, load_rev(&blk[0..16], rev), k64);
            x1 = fold_pair(x1, load_rev(&blk[16..32], rev), k64);
            x2 = fold_pair(x2, load_rev(&blk[32..48], rev), k64);
            x3 = fold_pair(x3, load_rev(&blk[48..64], rev), k64);
        }
        lanes[0] = x0;
        lanes[1] = x1;
        lanes[2] = x2;
        lanes[3] = x3;
    }

    /// Tight register-resident 64-byte fused CRC + SSE2 `paddq` Fold loop!
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    fn fold_chunks64_fused_tight(
        lanes: &mut [__m128i; 4],
        f_acc: &mut [__m128i; 2],
        data: &[u8],
        rev: __m128i,
        k64: __m128i,
    ) {
        let mut x0 = lanes[0];
        let mut x1 = lanes[1];
        let mut x2 = lanes[2];
        let mut x3 = lanes[3];
        let mut f0 = f_acc[0];
        let mut f1 = f_acc[1];
        for blk in data.chunks_exact(64) {
            let r0 = load_raw(&blk[0..16]);
            let r1 = load_raw(&blk[16..32]);
            let r2 = load_raw(&blk[32..48]);
            let r3 = load_raw(&blk[48..64]);
            f0 = _mm_add_epi64(f0, _mm_add_epi64(r0, r1));
            f1 = _mm_add_epi64(f1, _mm_add_epi64(r2, r3));
            x0 = fold_pair(x0, _mm_shuffle_epi8(r0, rev), k64);
            x1 = fold_pair(x1, _mm_shuffle_epi8(r1, rev), k64);
            x2 = fold_pair(x2, _mm_shuffle_epi8(r2, rev), k64);
            x3 = fold_pair(x3, _mm_shuffle_epi8(r3, rev), k64);
        }
        lanes[0] = x0;
        lanes[1] = x1;
        lanes[2] = x2;
        lanes[3] = x3;
        f_acc[0] = f0;
        f_acc[1] = f1;
    }

    /// Fold an arbitrary-length slice `buf_padded[start..start+len]` into ONE unreduced 128-bit
    /// polynomial V(x) == W(x) (mod P). Uses depth-1 parallel chunk folding for len <= 128 B!
    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    fn fold_padded_to_128(
        buf_padded: &[u8],
        start: usize,
        len: usize,
        rev: __m128i,
        k64: __m128i,
        k16: __m128i,
        shift_1152: &[[u32; 2]; 1152],
    ) -> __m128i {
        if len == 0 {
            return _mm_setzero_si128();
        }
        if len <= 16 {
            let raw = load_raw(&buf_padded[start..start + 16]);
            return _mm_shuffle_epi8(raw, load_shuf_mask(len));
        }
        let end = start + len;
        // Depth-1 parallel tree for 17..=64 bytes (zero serial pclmulqdq chain!)
        if len <= 64 {
            let mut acc = _mm_setzero_si128();
            let mut q = start;
            while q + 16 < end {
                let v = load_rev(&buf_padded[q..q + 16], rev);
                let delta = end - q - 16;
                let pair = shift_1152[delta];
                acc = _mm_xor_si128(acc, shift_128(v, _mm_set_epi64x(pair[0] as i64, pair[1] as i64)));
                q += 16;
            }
            let rem = end - q;
            let tail = _mm_shuffle_epi8(load_raw(&buf_padded[q..q + 16]), load_shuf_mask(rem));
            return _mm_xor_si128(acc, tail);
        }
        let mut p = start;
        let mut x0 = load_rev(&buf_padded[p..p + 16], rev);
        let mut x1 = load_rev(&buf_padded[p + 16..p + 32], rev);
        let mut x2 = load_rev(&buf_padded[p + 32..p + 48], rev);
        let mut x3 = load_rev(&buf_padded[p + 48..p + 64], rev);
        p += 64;
        while p + 64 <= end {
            x0 = fold_pair(x0, load_rev(&buf_padded[p..p + 16], rev), k64);
            x1 = fold_pair(x1, load_rev(&buf_padded[p + 16..p + 32], rev), k64);
            x2 = fold_pair(x2, load_rev(&buf_padded[p + 32..p + 48], rev), k64);
            x3 = fold_pair(x3, load_rev(&buf_padded[p + 48..p + 64], rev), k64);
            p += 64;
        }
        let mut v = reduce_4_to_1(x0, x1, x2, x3);
        while p + 16 <= end {
            v = fold_pair(v, load_rev(&buf_padded[p..p + 16], rev), k16);
            p += 16;
        }
        let rem = end - p;
        if rem != 0 {
            let tail = _mm_shuffle_epi8(load_raw(&buf_padded[p..p + 16]), load_shuf_mask(rem));
            let pair = shift_1152[rem];
            v = fold_pair(v, tail, _mm_set_epi64x(pair[0] as i64, pair[1] as i64));
        }
        v
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    fn fold_tail_unpadded(
        mut v: __m128i,
        tail: &[u8],
        rev: __m128i,
        k16: __m128i,
        k_shift_16: &[[u32; 2]; 16],
    ) -> __m128i {
        let mut p = 0;
        while p + 16 <= tail.len() {
            v = fold_pair(v, load_rev(&tail[p..p + 16], rev), k16);
            p += 16;
        }
        let rem = tail.len() - p;
        if rem != 0 {
            let mut tmp = [0u8; 16];
            tmp[..rem].copy_from_slice(&tail[p..]);
            let t = _mm_shuffle_epi8(load_raw(&tmp), load_shuf_mask(rem));
            let pair = k_shift_16[rem];
            let k_rem = _mm_set_epi64x(pair[0] as i64, pair[1] as i64);
            v = fold_pair(v, t, k_rem);
        }
        v
    }

    /// M1: Continuous 4-Lane 64B-Carry Streaming CRC in logical order (peeled tight 64B loop!).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn crc_live_lane_64b_impl(buf: &[u8], offsets: &[usize], order: &[u16]) -> u32 {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let tables = ShiftTables::global();
        let mut lanes = [_mm_setzero_si128(); 4];
        let mut has_lanes = false;
        let mut carry = [0u8; 64];
        let mut carry_len = 0usize;

        for &idx in order {
            let i = idx as usize;
            let mut piece = &buf[offsets[i]..offsets[i + 1]];
            if carry_len + piece.len() < 64 {
                carry[carry_len..carry_len + piece.len()].copy_from_slice(piece);
                carry_len += piece.len();
                continue;
            }
            if carry_len != 0 {
                let take = 64 - carry_len;
                carry[carry_len..64].copy_from_slice(&piece[..take]);
                if !has_lanes {
                    lanes[0] = _mm_xor_si128(
                        load_rev(&carry[0..16], rev),
                        _mm_set_epi32(!0u32 as i32, 0, 0, 0),
                    );
                    lanes[1] = load_rev(&carry[16..32], rev);
                    lanes[2] = load_rev(&carry[32..48], rev);
                    lanes[3] = load_rev(&carry[48..64], rev);
                    has_lanes = true;
                } else {
                    fold_chunks64_tight(&mut lanes, &carry, rev, k64);
                }
                piece = &piece[take..];
                carry_len = 0;
            }
            if piece.len() >= 64 {
                let mut rest = piece;
                if !has_lanes {
                    lanes[0] = _mm_xor_si128(
                        load_rev(&rest[0..16], rev),
                        _mm_set_epi32(!0u32 as i32, 0, 0, 0),
                    );
                    lanes[1] = load_rev(&rest[16..32], rev);
                    lanes[2] = load_rev(&rest[32..48], rev);
                    lanes[3] = load_rev(&rest[48..64], rev);
                    has_lanes = true;
                    rest = &rest[64..];
                }
                let full = rest.len() & !63;
                if full != 0 {
                    fold_chunks64_tight(&mut lanes, &rest[..full], rev, k64);
                }
                piece = &rest[full..];
            }
            if !piece.is_empty() {
                carry[..piece.len()].copy_from_slice(piece);
                carry_len = piece.len();
            }
        }

        if !has_lanes {
            let mut padded = [0u8; 80];
            padded[..carry_len].copy_from_slice(&carry[..carry_len]);
            let v = fold_padded_to_128(&padded, 0, carry_len, rev, k64, k16, &tables.shift_1152);
            let c0 = barrett_128_x32(v);
            let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, carry_len));
            return !(c0 ^ seed);
        }
        let v = reduce_4_to_1(lanes[0], lanes[1], lanes[2], lanes[3]);
        let v = fold_tail_unpadded(v, &carry[..carry_len], rev, k16, &tables.k_shift_16);
        !barrett_128_x32(v)
    }

    /// M2: L1 4 KiB Stitch Buffer + Continuous 4-Lane PCLMULQDQ in logical order.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn crc_l1_stitch_4k_impl(buf: &[u8], offsets: &[usize], order: &[u16]) -> u32 {
        const STITCH_CAP: usize = 4096;
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let tables = ShiftTables::global();
        let mut stage = [0u8; STITCH_CAP];
        let mut used = 0usize;
        let mut lanes = [_mm_setzero_si128(); 4];
        let mut has_lanes = false;

        macro_rules! flush_blocks {
            ($slice:expr) => {{
                let mut s: &[u8] = $slice;
                if !has_lanes && s.len() >= 64 {
                    lanes[0] = _mm_xor_si128(
                        load_rev(&s[0..16], rev),
                        _mm_set_epi32(!0u32 as i32, 0, 0, 0),
                    );
                    lanes[1] = load_rev(&s[16..32], rev);
                    lanes[2] = load_rev(&s[32..48], rev);
                    lanes[3] = load_rev(&s[48..64], rev);
                    has_lanes = true;
                    s = &s[64..];
                }
                if s.len() >= 64 {
                    fold_chunks64_tight(&mut lanes, s, rev, k64);
                }
            }};
        }

        for &idx in order {
            let i = idx as usize;
            let mut piece = &buf[offsets[i]..offsets[i + 1]];
            while !piece.is_empty() {
                if used == 0 && piece.len() >= STITCH_CAP {
                    let full = piece.len() & !63;
                    flush_blocks!(&piece[..full]);
                    piece = &piece[full..];
                    continue;
                }
                let take = (STITCH_CAP - used).min(piece.len());
                stage[used..used + take].copy_from_slice(&piece[..take]);
                used += take;
                piece = &piece[take..];
                if used == STITCH_CAP {
                    flush_blocks!(&stage);
                    used = 0;
                }
            }
        }
        let full = used & !63;
        if full != 0 {
            flush_blocks!(&stage[..full]);
        }
        let tail = &stage[full..used];
        if !has_lanes {
            let mut padded = [0u8; 80];
            padded[..tail.len()].copy_from_slice(tail);
            let v = fold_padded_to_128(&padded, 0, tail.len(), rev, k64, k16, &tables.shift_1152);
            let c0 = barrett_128_x32(v);
            let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, tail.len()));
            return !(c0 ^ seed);
        }
        let v = reduce_4_to_1(lanes[0], lanes[1], lanes[2], lanes[3]);
        let v = fold_tail_unpadded(v, tail, rev, k16, &tables.k_shift_16);
        !barrett_128_x32(v)
    }

    /// M3 (DirectChunk-BDR): Depth-1 parallel chunk-to-bucket physical-order collective CRC!
    /// For every piece with len <= 128 B (95.4% of Priority-N pieces), shifts every 16B chunk
    /// directly in parallel into `buckets[d >> 10]` via `shift_1152[r + delta]` — ZERO serial
    /// `fold16` latency chain and ZERO extra per-piece final bucket shift!
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn crc_phys_bdr_direct_chunk_impl(
        buf_padded: &[u8],
        offsets: &[usize],
        suffix_dists: &[u32],
        total_len: usize,
        tables: &ShiftTables,
        buckets: &mut Vec<[u64; 2]>,
    ) -> u32 {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let k_bucket = _mm_set_epi64x(K_1024B_HI, K_1024B_LO);
        let num_buckets = (total_len >> 10) + 1;
        if buckets.len() < num_buckets {
            buckets.resize(num_buckets, [0; 2]);
        }
        buckets[..num_buckets].fill([0; 2]);
        let shift_1152 = &tables.shift_1152;
        let m = suffix_dists.len();

        for p in 0..m {
            let start = offsets[p];
            let end = offsets[p + 1];
            let len = end - start;
            if len == 0 {
                continue;
            }
            let d = suffix_dists[p] as usize;
            let b = d >> 10;
            let r = d & 1023;
            if len <= 128 {
                let mut acc = _mm_setzero_si128();
                let mut q = start;
                while q + 16 <= end {
                    let v = load_rev(&buf_padded[q..q + 16], rev);
                    let pair = shift_1152[r + (end - q - 16)];
                    acc = _mm_xor_si128(
                        acc,
                        shift_128(v, _mm_set_epi64x(pair[0] as i64, pair[1] as i64)),
                    );
                    q += 16;
                }
                let rem = end - q;
                if rem != 0 {
                    let tail = _mm_shuffle_epi8(load_raw(&buf_padded[q..q + 16]), load_shuf_mask(rem));
                    let pair = shift_1152[r];
                    acc = _mm_xor_si128(
                        acc,
                        shift_128(tail, _mm_set_epi64x(pair[0] as i64, pair[1] as i64)),
                    );
                }
                xor_bucket(&mut buckets[b], acc);
            } else {
                let v = fold_padded_to_128(buf_padded, start, len, rev, k64, k16, shift_1152);
                let pair = shift_1152[r];
                let shifted = shift_128(v, _mm_set_epi64x(pair[0] as i64, pair[1] as i64));
                xor_bucket(&mut buckets[b], shifted);
            }
        }

        let mut total = load_bucket(buckets[num_buckets - 1]);
        for b in (0..num_buckets - 1).rev() {
            total = fold_pair(total, load_bucket(buckets[b]), k_bucket);
        }
        let c0 = barrett_128_x32(total);
        let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, total_len));
        !(c0 ^ seed)
    }

    /// M4: 4-Piece Interleaved SIMD Physical-Order Collective CRC (`Batch4-PhysStream-BDR`).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn crc_phys_bdr_batch4_impl(
        buf_padded: &[u8],
        offsets: &[usize],
        suffix_dists: &[u32],
        total_len: usize,
        tables: &ShiftTables,
        buckets: &mut Vec<[u64; 2]>,
    ) -> u32 {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let k_bucket = _mm_set_epi64x(K_1024B_HI, K_1024B_LO);
        let num_buckets = (total_len >> 10) + 1;
        if buckets.len() < num_buckets {
            buckets.resize(num_buckets, [0; 2]);
        }
        buckets[..num_buckets].fill([0; 2]);
        let shift_1152 = &tables.shift_1152;
        let m = suffix_dists.len();
        let mut p = 0usize;

        while p + 4 <= m {
            let s0 = offsets[p];
            let s1 = offsets[p + 1];
            let s2 = offsets[p + 2];
            let s3 = offsets[p + 3];
            let e3 = offsets[p + 4];
            let l0 = s1 - s0;
            let l1 = s2 - s1;
            let l2 = s3 - s2;
            let l3 = e3 - s3;
            let min_l = l0.min(l1).min(l2).min(l3);
            let max_l = l0.max(l1).max(l2).max(l3);

            // Depth-1 parallel 4-piece DirectChunk batch when all 4 pieces are 16..=128 B
            if min_l >= 16 && max_l <= 128 {
                let d0 = suffix_dists[p] as usize;
                let d1 = suffix_dists[p + 1] as usize;
                let d2 = suffix_dists[p + 2] as usize;
                let d3 = suffix_dists[p + 3] as usize;
                let r0 = d0 & 1023;
                let r1 = d1 & 1023;
                let r2 = d2 & 1023;
                let r3 = d3 & 1023;
                let mut a0 = _mm_setzero_si128();
                let mut a1 = _mm_setzero_si128();
                let mut a2 = _mm_setzero_si128();
                let mut a3 = _mm_setzero_si128();

                let common_16 = min_l / 16;
                let mut q0 = s0;
                let mut q1 = s1;
                let mut q2 = s2;
                let mut q3 = s3;
                for _ in 0..common_16 {
                    let p0 = shift_1152[r0 + (s1 - q0 - 16)];
                    let p1 = shift_1152[r1 + (s2 - q1 - 16)];
                    let p2 = shift_1152[r2 + (s3 - q2 - 16)];
                    let p3 = shift_1152[r3 + (e3 - q3 - 16)];
                    a0 = _mm_xor_si128(a0, shift_128(load_rev(&buf_padded[q0..q0 + 16], rev), _mm_set_epi64x(p0[0] as i64, p0[1] as i64)));
                    a1 = _mm_xor_si128(a1, shift_128(load_rev(&buf_padded[q1..q1 + 16], rev), _mm_set_epi64x(p1[0] as i64, p1[1] as i64)));
                    a2 = _mm_xor_si128(a2, shift_128(load_rev(&buf_padded[q2..q2 + 16], rev), _mm_set_epi64x(p2[0] as i64, p2[1] as i64)));
                    a3 = _mm_xor_si128(a3, shift_128(load_rev(&buf_padded[q3..q3 + 16], rev), _mm_set_epi64x(p3[0] as i64, p3[1] as i64)));
                    q0 += 16;
                    q1 += 16;
                    q2 += 16;
                    q3 += 16;
                }
                macro_rules! finish_piece {
                    ($q:expr, $e:expr, $r:expr, $a:expr) => {{
                        while $q + 16 <= $e {
                            let pr = shift_1152[$r + ($e - $q - 16)];
                            $a = _mm_xor_si128(
                                $a,
                                shift_128(
                                    load_rev(&buf_padded[$q..$q + 16], rev),
                                    _mm_set_epi64x(pr[0] as i64, pr[1] as i64),
                                ),
                            );
                            $q += 16;
                        }
                        let rem = $e - $q;
                        if rem != 0 {
                            let t = _mm_shuffle_epi8(
                                load_raw(&buf_padded[$q..$q + 16]),
                                load_shuf_mask(rem),
                            );
                            let pr = shift_1152[$r];
                            $a = _mm_xor_si128(
                                $a,
                                shift_128(t, _mm_set_epi64x(pr[0] as i64, pr[1] as i64)),
                            );
                        }
                    }};
                }
                finish_piece!(q0, s1, r0, a0);
                finish_piece!(q1, s2, r1, a1);
                finish_piece!(q2, s3, r2, a2);
                finish_piece!(q3, e3, r3, a3);

                xor_bucket(&mut buckets[d0 >> 10], a0);
                xor_bucket(&mut buckets[d1 >> 10], a1);
                xor_bucket(&mut buckets[d2 >> 10], a2);
                xor_bucket(&mut buckets[d3 >> 10], a3);
            } else {
                for j in 0..4 {
                    let st = offsets[p + j];
                    let en = offsets[p + j + 1];
                    let ln = en - st;
                    if ln == 0 {
                        continue;
                    }
                    let d = suffix_dists[p + j] as usize;
                    let r = d & 1023;
                    let v = fold_padded_to_128(buf_padded, st, ln, rev, k64, k16, shift_1152);
                    let pr = shift_1152[r];
                    xor_bucket(&mut buckets[d >> 10], shift_128(v, _mm_set_epi64x(pr[0] as i64, pr[1] as i64)));
                }
            }
            p += 4;
        }
        while p < m {
            let st = offsets[p];
            let ln = offsets[p + 1] - st;
            if ln != 0 {
                let d = suffix_dists[p] as usize;
                let pr = shift_1152[d & 1023];
                let v = fold_padded_to_128(buf_padded, st, ln, rev, k64, k16, shift_1152);
                xor_bucket(&mut buckets[d >> 10], shift_128(v, _mm_set_epi64x(pr[0] as i64, pr[1] as i64)));
            }
            p += 1;
        }

        let mut total = load_bucket(buckets[num_buckets - 1]);
        for b in (0..num_buckets - 1).rev() {
            total = fold_pair(total, load_bucket(buckets[b]), k_bucket);
        }
        let c0 = barrett_128_x32(total);
        let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, total_len));
        !(c0 ^ seed)
    }

    /// M5 Phase 1: Order-independent zero-table SIMD piece digests `C_0(w_p): u32` over a range.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn compute_piece_digests_range_impl(
        buf_padded: &[u8],
        offsets: &[usize],
        start_p: usize,
        end_p: usize,
        digests: &mut [u32],
    ) {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let shift_1152 = &ShiftTables::global().shift_1152;
        for p in start_p..end_p {
            let st = offsets[p];
            let ln = offsets[p + 1] - st;
            let v = fold_padded_to_128(buf_padded, st, ln, rev, k64, k16, shift_1152);
            digests[p] = barrett_128_x32(v);
        }
    }

    /// M5 Phase 2: Streaming Monotonic-Window Horner Composition (`StreamHorner`).
    /// O(1) `hi_4096` lookup on window crossings (zero scalar bit-loops even on 17 KiB pieces!).
    #[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
    pub unsafe fn compose_digests_horner_impl(
        digests: &[u32],
        offsets: &[usize],
        order: &[u16],
        tables: &ShiftTables,
    ) -> u32 {
        let lo = &tables.lo_4096;
        let hi_tbl = &tables.hi_4096;
        let mut total_acc = _mm_setzero_si128();
        let mut win_acc = _mm_setzero_si128();
        let mut d = 0usize;
        let mut cur_b = 0usize;
        let mut pow_b: u32 = 1;

        let mut pos = order.len();
        while pos >= 2 {
            let i0 = order[pos - 1] as usize;
            let i1 = order[pos - 2] as usize;
            let l0 = offsets[i0 + 1] - offsets[i0];
            let l1 = offsets[i1 + 1] - offsets[i1];
            let d0 = d;
            let d1 = d + l0;
            let b0 = d0 >> 12;
            let b1 = d1 >> 12;

            if b0 == cur_b && b1 == cur_b {
                let c_vec = _mm_set_epi64x(digests[i1] as i64, digests[i0] as i64);
                let k_vec = _mm_set_epi64x(lo[d1 & 4095] as i64, lo[d0 & 4095] as i64);
                let p0 = _mm_clmulepi64_si128(c_vec, k_vec, 0x00);
                let p1 = _mm_clmulepi64_si128(c_vec, k_vec, 0x11);
                win_acc = _mm_xor_si128(win_acc, _mm_xor_si128(p0, p1));
                d = d1 + l1;
                pos -= 2;
                continue;
            }
            if b0 != cur_b {
                let p_vec = _mm_cvtsi32_si128(pow_b as i32);
                total_acc = _mm_xor_si128(total_acc, _mm_clmulepi64_si128(win_acc, p_vec, 0x00));
                win_acc = _mm_setzero_si128();
                pow_b = if b0 < hi_tbl.len() {
                    hi_tbl[b0]
                } else {
                    tables.xpow_4096_blocks(b0)
                };
                cur_b = b0;
            }
            let c0 = _mm_cvtsi32_si128(digests[i0] as i32);
            let k0 = _mm_cvtsi32_si128(lo[d0 & 4095] as i32);
            win_acc = _mm_xor_si128(win_acc, _mm_clmulepi64_si128(c0, k0, 0x00));
            d = d1;
            pos -= 1;
        }
        while pos > 0 {
            pos -= 1;
            let i0 = order[pos] as usize;
            let l0 = offsets[i0 + 1] - offsets[i0];
            let b0 = d >> 12;
            if b0 != cur_b {
                let p_vec = _mm_cvtsi32_si128(pow_b as i32);
                total_acc = _mm_xor_si128(total_acc, _mm_clmulepi64_si128(win_acc, p_vec, 0x00));
                win_acc = _mm_setzero_si128();
                pow_b = if b0 < hi_tbl.len() {
                    hi_tbl[b0]
                } else {
                    tables.xpow_4096_blocks(b0)
                };
                cur_b = b0;
            }
            let c0 = _mm_cvtsi32_si128(digests[i0] as i32);
            let k0 = _mm_cvtsi32_si128(lo[d & 4095] as i32);
            win_acc = _mm_xor_si128(win_acc, _mm_clmulepi64_si128(c0, k0, 0x00));
            d += l0;
        }
        let p_vec = _mm_cvtsi32_si128(pow_b as i32);
        total_acc = _mm_xor_si128(total_acc, _mm_clmulepi64_si128(win_acc, p_vec, 0x00));
        let c0 = barrett_96_direct(total_acc);
        let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, d));
        !(c0 ^ seed)
    }

    /// M6 Phase 1: Digest ONLY early pieces.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn compute_early_digests_impl(
        buf_padded: &[u8],
        offsets: &[usize],
        is_early: &[bool],
        digests: &mut [u32],
    ) {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let shift_1152 = &ShiftTables::global().shift_1152;
        for (p, &early) in is_early.iter().enumerate() {
            if early {
                let st = offsets[p];
                let ln = offsets[p + 1] - st;
                let v = fold_padded_to_128(buf_padded, st, ln, rev, k64, k16, shift_1152);
                digests[p] = barrett_128_x32(v);
            }
        }
    }

    /// M6 Phase 2: Compose early digests + fold late gaps directly in one reverse monotonic sweep.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn crc_early_digest_late_direct_impl(
        buf_padded: &[u8],
        offsets: &[usize],
        order: &[u16],
        is_early: &[bool],
        early_digests: &[u32],
        tables: &ShiftTables,
    ) -> u32 {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let shift_1152 = &tables.shift_1152;
        let lo = &tables.lo_4096;
        let hi_tbl = &tables.hi_4096;
        let mut total_acc = _mm_setzero_si128();
        let mut win_acc = _mm_setzero_si128();
        let mut d = 0usize;
        let mut cur_b = 0usize;
        let mut pow_b: u32 = 1;

        for &idx in order.iter().rev() {
            let i = idx as usize;
            let st = offsets[i];
            let ln = offsets[i + 1] - st;
            let b = d >> 12;
            if b != cur_b {
                let p_vec = _mm_cvtsi32_si128(pow_b as i32);
                total_acc = _mm_xor_si128(total_acc, _mm_clmulepi64_si128(win_acc, p_vec, 0x00));
                win_acc = _mm_setzero_si128();
                pow_b = if b < hi_tbl.len() {
                    hi_tbl[b]
                } else {
                    tables.xpow_4096_blocks(b)
                };
                cur_b = b;
            }
            let c0_val = if is_early[i] {
                early_digests[i]
            } else {
                let v = fold_padded_to_128(buf_padded, st, ln, rev, k64, k16, shift_1152);
                barrett_128_x32(v)
            };
            let c0 = _mm_cvtsi32_si128(c0_val as i32);
            let k0 = _mm_cvtsi32_si128(lo[d & 4095] as i32);
            win_acc = _mm_xor_si128(win_acc, _mm_clmulepi64_si128(c0, k0, 0x00));
            d += ln;
        }
        let p_vec = _mm_cvtsi32_si128(pow_b as i32);
        total_acc = _mm_xor_si128(total_acc, _mm_clmulepi64_si128(win_acc, p_vec, 0x00));
        let c0 = barrett_96_direct(total_acc);
        let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, d));
        !(c0 ^ seed)
    }

    #[inline]
    #[target_feature(enable = "sse2")]
    fn hsum_epi64(a: __m128i, b: __m128i) -> u64 {
        let s = _mm_add_epi64(a, b);
        let hi = _mm_unpackhi_epi64(s, s);
        let tot = _mm_add_epi64(s, hi);
        _mm_cvtsi128_si64(tot) as u64
    }

    #[inline(always)]
    fn fold_tail_bytes(tail: &[u8]) -> u64 {
        let mut sum = 0u64;
        let mut chunks = tail.chunks_exact(8);
        for c in &mut chunks {
            sum = sum.wrapping_add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        for &b in chunks.remainder() {
            sum = sum.wrapping_add(u64::from(b));
        }
        sum
    }

    /// F2: Single-pass Fused Continuous 4-Lane 64B-Carry CRC + SSE2 `paddq` Fold (peeled tight loop!).
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn fused_live_lane_fold_crc_impl(
        buf: &[u8],
        offsets: &[usize],
        order: &[u16],
    ) -> (u32, u64) {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let tables = ShiftTables::global();
        let mut lanes = [_mm_setzero_si128(); 4];
        let mut f_acc = [_mm_setzero_si128(); 2];
        let mut has_lanes = false;
        let mut carry = [0u8; 64];
        let mut carry_len = 0usize;

        macro_rules! init64_fused {
            ($s:expr) => {{
                let r0 = load_raw(&$s[0..16]);
                let r1 = load_raw(&$s[16..32]);
                let r2 = load_raw(&$s[32..48]);
                let r3 = load_raw(&$s[48..64]);
                f_acc[0] = _mm_add_epi64(f_acc[0], _mm_add_epi64(r0, r1));
                f_acc[1] = _mm_add_epi64(f_acc[1], _mm_add_epi64(r2, r3));
                lanes[0] = _mm_xor_si128(
                    _mm_shuffle_epi8(r0, rev),
                    _mm_set_epi32(!0u32 as i32, 0, 0, 0),
                );
                lanes[1] = _mm_shuffle_epi8(r1, rev);
                lanes[2] = _mm_shuffle_epi8(r2, rev);
                lanes[3] = _mm_shuffle_epi8(r3, rev);
                has_lanes = true;
            }};
        }

        for &idx in order {
            let i = idx as usize;
            let mut piece = &buf[offsets[i]..offsets[i + 1]];
            if carry_len + piece.len() < 64 {
                carry[carry_len..carry_len + piece.len()].copy_from_slice(piece);
                carry_len += piece.len();
                continue;
            }
            if carry_len != 0 {
                let take = 64 - carry_len;
                carry[carry_len..64].copy_from_slice(&piece[..take]);
                if !has_lanes {
                    init64_fused!(&carry);
                } else {
                    fold_chunks64_fused_tight(&mut lanes, &mut f_acc, &carry, rev, k64);
                }
                piece = &piece[take..];
                carry_len = 0;
            }
            if piece.len() >= 64 {
                let mut rest = piece;
                if !has_lanes {
                    init64_fused!(&rest[..64]);
                    rest = &rest[64..];
                }
                let full = rest.len() & !63;
                if full != 0 {
                    fold_chunks64_fused_tight(&mut lanes, &mut f_acc, &rest[..full], rev, k64);
                }
                piece = &rest[full..];
            }
            if !piece.is_empty() {
                carry[..piece.len()].copy_from_slice(piece);
                carry_len = piece.len();
            }
        }

        let fold = hsum_epi64(f_acc[0], f_acc[1]).wrapping_add(fold_tail_bytes(&carry[..carry_len]));
        if !has_lanes {
            let mut padded = [0u8; 80];
            padded[..carry_len].copy_from_slice(&carry[..carry_len]);
            let v = fold_padded_to_128(&padded, 0, carry_len, rev, k64, k16, &tables.shift_1152);
            let c0 = barrett_128_x32(v);
            let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, carry_len));
            return (!(c0 ^ seed), fold);
        }
        let v = reduce_4_to_1(lanes[0], lanes[1], lanes[2], lanes[3]);
        let v = fold_tail_unpadded(v, &carry[..carry_len], rev, k16, &tables.k_shift_16);
        (!barrett_128_x32(v), fold)
    }

    /// F3: Single-pass L1 4 KiB Stitch Buffer Fused CRC + SSE2 `paddq` Fold.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn fused_l1_stitch_4k_fold_crc_impl(
        buf: &[u8],
        offsets: &[usize],
        order: &[u16],
    ) -> (u32, u64) {
        const STITCH_CAP: usize = 4096;
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let tables = ShiftTables::global();
        let mut stage = [0u8; STITCH_CAP];
        let mut used = 0usize;
        let mut lanes = [_mm_setzero_si128(); 4];
        let mut f_acc = [_mm_setzero_si128(); 2];
        let mut has_lanes = false;

        macro_rules! flush_fused {
            ($slice:expr) => {{
                let mut s: &[u8] = $slice;
                if !has_lanes && s.len() >= 64 {
                    let r0 = load_raw(&s[0..16]);
                    let r1 = load_raw(&s[16..32]);
                    let r2 = load_raw(&s[32..48]);
                    let r3 = load_raw(&s[48..64]);
                    f_acc[0] = _mm_add_epi64(f_acc[0], _mm_add_epi64(r0, r1));
                    f_acc[1] = _mm_add_epi64(f_acc[1], _mm_add_epi64(r2, r3));
                    lanes[0] = _mm_xor_si128(
                        _mm_shuffle_epi8(r0, rev),
                        _mm_set_epi32(!0u32 as i32, 0, 0, 0),
                    );
                    lanes[1] = _mm_shuffle_epi8(r1, rev);
                    lanes[2] = _mm_shuffle_epi8(r2, rev);
                    lanes[3] = _mm_shuffle_epi8(r3, rev);
                    has_lanes = true;
                    s = &s[64..];
                }
                if s.len() >= 64 {
                    fold_chunks64_fused_tight(&mut lanes, &mut f_acc, s, rev, k64);
                }
            }};
        }

        for &idx in order {
            let i = idx as usize;
            let mut piece = &buf[offsets[i]..offsets[i + 1]];
            while !piece.is_empty() {
                if used == 0 && piece.len() >= STITCH_CAP {
                    let full = piece.len() & !63;
                    flush_fused!(&piece[..full]);
                    piece = &piece[full..];
                    continue;
                }
                let take = (STITCH_CAP - used).min(piece.len());
                stage[used..used + take].copy_from_slice(&piece[..take]);
                used += take;
                piece = &piece[take..];
                if used == STITCH_CAP {
                    flush_fused!(&stage);
                    used = 0;
                }
            }
        }
        let full = used & !63;
        if full != 0 {
            flush_fused!(&stage[..full]);
        }
        let tail = &stage[full..used];
        let fold = hsum_epi64(f_acc[0], f_acc[1]).wrapping_add(fold_tail_bytes(tail));
        if !has_lanes {
            let mut padded = [0u8; 80];
            padded[..tail.len()].copy_from_slice(tail);
            let v = fold_padded_to_128(&padded, 0, tail.len(), rev, k64, k16, &tables.shift_1152);
            let c0 = barrett_128_x32(v);
            let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, tail.len()));
            return (!(c0 ^ seed), fold);
        }
        let v = reduce_4_to_1(lanes[0], lanes[1], lanes[2], lanes[3]);
        let v = fold_tail_unpadded(v, tail, rev, k16, &tables.k_shift_16);
        (!barrett_128_x32(v), fold)
    }

    /// F4: Zero-Scatter Physical-Order Fused DirectChunk-BDR Collective CRC + Branchless Phase-Shifted Fold.
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn fused_phys_bdr_fold_crc_impl(
        buf_padded: &[u8],
        offsets: &[usize],
        suffix_dists: &[u32],
        total_len: usize,
        tables: &ShiftTables,
        buckets: &mut Vec<[u64; 2]>,
    ) -> (u32, u64) {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k64 = _mm_set_epi64x(K_64B_HI, K_64B_LO);
        let k16 = _mm_set_epi64x(K_16B_HI, K_16B_LO);
        let k_bucket = _mm_set_epi64x(K_1024B_HI, K_1024B_LO);
        let num_buckets = (total_len >> 10) + 1;
        if buckets.len() < num_buckets {
            buckets.resize(num_buckets, [0; 2]);
        }
        buckets[..num_buckets].fill([0; 2]);
        let shift_1152 = &tables.shift_1152;
        let m = suffix_dists.len();
        let mut fold_sum = 0u64;

        for p in 0..m {
            let start = offsets[p];
            let end = offsets[p + 1];
            let len = end - start;
            if len == 0 {
                continue;
            }
            let d = suffix_dists[p] as usize;
            let pos = total_len - d - len;
            fold_sum = fold_sum.wrapping_add(fold_piece_at_phase_padded(
                buf_padded,
                start,
                len,
                pos,
                total_len,
            ));
            let b = d >> 10;
            let r = d & 1023;
            if len <= 128 {
                let mut acc = _mm_setzero_si128();
                let mut q = start;
                while q + 16 <= end {
                    let v = load_rev(&buf_padded[q..q + 16], rev);
                    let pair = shift_1152[r + (end - q - 16)];
                    acc = _mm_xor_si128(
                        acc,
                        shift_128(v, _mm_set_epi64x(pair[0] as i64, pair[1] as i64)),
                    );
                    q += 16;
                }
                let rem = end - q;
                if rem != 0 {
                    let tail = _mm_shuffle_epi8(load_raw(&buf_padded[q..q + 16]), load_shuf_mask(rem));
                    let pair = shift_1152[r];
                    acc = _mm_xor_si128(
                        acc,
                        shift_128(tail, _mm_set_epi64x(pair[0] as i64, pair[1] as i64)),
                    );
                }
                xor_bucket(&mut buckets[b], acc);
            } else {
                let v = fold_padded_to_128(buf_padded, start, len, rev, k64, k16, shift_1152);
                let pair = shift_1152[r];
                xor_bucket(&mut buckets[b], shift_128(v, _mm_set_epi64x(pair[0] as i64, pair[1] as i64)));
            }
        }

        let mut total = load_bucket(buckets[num_buckets - 1]);
        for b in (0..num_buckets - 1).rev() {
            total = fold_pair(total, load_bucket(buckets[b]), k_bucket);
        }
        let c0 = barrett_128_x32(total);
        let seed = mul_mod_hw(!0u32, xpow_8bytes_hw(tables, total_len));
        (!(c0 ^ seed), fold_sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_fold(x: &[u8]) -> u64 {
        let mut sum = 0u64;
        for w in x.chunks(8) {
            let value = if w.len() == 8 {
                u64::from_le_bytes(w.try_into().unwrap())
            } else {
                w.iter().map(|&b| u64::from(b)).sum()
            };
            sum = sum.wrapping_add(value);
        }
        sum
    }

    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn check_vector_and_barrett_constants() {
        let tables = ShiftTables::global();
        let msg = b"123456789";
        let mut buf = msg.to_vec();
        buf.resize(msg.len() + 16, 0);
        let offsets = [0, msg.len()];
        let order = [0u16];
        let want = 0xFC89_1918u32;
        assert_eq!(crc_live_lane_64b(&buf, &offsets, &order), want);
        assert_eq!(crc_l1_stitch_4k(&buf, &offsets, &order), want);
        let mut scratch = BdrScratch::default();
        assert_eq!(crc_phys_bdr(&buf, &offsets, &order, tables, &mut scratch), want);
        assert_eq!(
            crc_phys_bdr_batch4(&buf, &offsets, &order, tables, &mut scratch),
            want
        );
        let mut dig = Vec::new();
        compute_piece_digests(&buf, &offsets, &mut dig);
        assert_eq!(compose_digests_horner(&dig, &offsets, &order, tables), want);
        for &n in &[0usize, 1, 7, 16, 63, 64, 1023, 1024, 4095, 4096, 4097, 8192, 65537, 900_000, 3_000_000] {
            assert_eq!(tables.xpow_8bytes_fast(n), xpow_8bytes(n), "n={n}");
        }
    }

    #[test]
    fn all_lengths_single_and_fragmented_permuted() {
        let tables = ShiftTables::global();
        let mut scratch = BdrScratch::default();
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        let big: Vec<u8> = (0..10_000).map(|_| xorshift(&mut rng) as u8).collect();
        for &n in &(0..=260usize)
            .chain([511, 512, 513, 1023, 1024, 1025, 4095, 4096, 4097, 9999])
            .collect::<Vec<_>>()
        {
            let logical = &big[..n];
            let want_crc = !mibz2::crc::update_bytewise(!0, logical);
            let want_fold = reference_fold(logical);
            let mut padded = logical.to_vec();
            padded.resize(n + 16, 0xA5);
            let offsets = [0, n];
            let order = [0u16];
            assert_eq!(crc_live_lane_64b(&padded, &offsets, &order), want_crc, "M1 n={n}");
            assert_eq!(crc_l1_stitch_4k(&padded, &offsets, &order), want_crc, "M2 n={n}");
            assert_eq!(crc_phys_bdr(&padded, &offsets, &order, tables, &mut scratch), want_crc, "M3 n={n}");
            assert_eq!(
                crc_phys_bdr_batch4(&padded, &offsets, &order, tables, &mut scratch),
                want_crc,
                "M4 n={n}"
            );
            let mut dig = Vec::new();
            compute_piece_digests(&padded, &offsets, &mut dig);
            assert_eq!(
                compose_digests_horner(&dig, &offsets, &order, tables),
                want_crc,
                "M5 n={n}"
            );
            assert_eq!(fused_live_lane_fold_crc(&padded, &offsets, &order), (want_crc, want_fold), "F2 n={n}");
            assert_eq!(fused_l1_stitch_4k_fold_crc(&padded, &offsets, &order), (want_crc, want_fold), "F3 n={n}");
            assert_eq!(
                fused_phys_bdr_fold_crc(&padded, &offsets, &order, tables, &mut scratch),
                (want_crc, want_fold),
                "F4 n={n}"
            );
        }

        for trial in 0..400usize {
            let m = (xorshift(&mut rng) as usize % 65) + 1;
            let mut logical_pieces: Vec<Vec<u8>> = Vec::with_capacity(m);
            let mut logical = Vec::new();
            for _ in 0..m {
                let kind = xorshift(&mut rng) % 6;
                let len = match kind {
                    0 => 0,
                    1 => (xorshift(&mut rng) as usize % 17) + 1,
                    2 => 16 + (xorshift(&mut rng) as usize % 49),
                    3 => 64 + (xorshift(&mut rng) as usize % 129),
                    4 => 1 + (xorshift(&mut rng) as usize % 3),
                    _ => 4090 + (xorshift(&mut rng) as usize % 30),
                };
                let piece: Vec<u8> = (0..len).map(|_| xorshift(&mut rng) as u8).collect();
                logical.extend_from_slice(&piece);
                logical_pieces.push(piece);
            }
            let mut perm: Vec<usize> = (0..m).collect();
            for i in (1..m).rev() {
                let j = xorshift(&mut rng) as usize % (i + 1);
                perm.swap(i, j);
            }
            let mut order = vec![0u16; m];
            let mut buf = Vec::with_capacity(logical.len() + 16);
            let mut offsets = Vec::with_capacity(m + 1);
            offsets.push(0);
            for (phys, &log_i) in perm.iter().enumerate() {
                order[log_i] = phys as u16;
                buf.extend_from_slice(&logical_pieces[log_i]);
                offsets.push(buf.len());
            }
            buf.resize(buf.len() + 16, 0x5A);

            let want_crc = !mibz2::crc::update_bytewise(!0, &logical);
            let want_fold = reference_fold(&logical);
            assert_eq!(crc_live_lane_64b(&buf, &offsets, &order), want_crc, "M1 t={trial}");
            assert_eq!(crc_l1_stitch_4k(&buf, &offsets, &order), want_crc, "M2 t={trial}");
            assert_eq!(crc_phys_bdr(&buf, &offsets, &order, tables, &mut scratch), want_crc, "M3 t={trial}");
            assert_eq!(
                crc_phys_bdr_batch4(&buf, &offsets, &order, tables, &mut scratch),
                want_crc,
                "M4 t={trial}"
            );
            let mut dig = Vec::new();
            compute_piece_digests(&buf, &offsets, &mut dig);
            assert_eq!(
                compose_digests_horner(&dig, &offsets, &order, tables),
                want_crc,
                "M5 t={trial}"
            );
            let is_early: Vec<bool> = (0..m).map(|i| (i + trial) % 2 == 0).collect();
            let mut edig = Vec::new();
            compute_early_digests(&buf, &offsets, &is_early, &mut edig);
            assert_eq!(
                crc_early_digest_late_direct(&buf, &offsets, &order, &is_early, &edig, tables),
                want_crc,
                "M6 t={trial}"
            );
            assert_eq!(
                fused_live_lane_fold_crc(&buf, &offsets, &order),
                (want_crc, want_fold),
                "F2 t={trial}"
            );
            assert_eq!(
                fused_l1_stitch_4k_fold_crc(&buf, &offsets, &order),
                (want_crc, want_fold),
                "F3 t={trial}"
            );
            assert_eq!(
                fused_phys_bdr_fold_crc(&buf, &offsets, &order, tables, &mut scratch),
                (want_crc, want_fold),
                "F4 t={trial}"
            );
        }
    }

    #[test]
    fn single_bit_corruption_and_swap_sensitivity() {
        let tables = ShiftTables::global();
        let mut scratch = BdrScratch::default();
        let mut rng = 0x1234_5678_9abc_def0u64;
        let lens = [1usize, 7, 16, 33, 52, 64, 127, 128, 1025, 4097, 3];
        let mut logical = Vec::new();
        let mut pieces = Vec::new();
        for &l in &lens {
            let p: Vec<u8> = (0..l).map(|_| xorshift(&mut rng) as u8).collect();
            logical.extend_from_slice(&p);
            pieces.push(p);
        }
        let m = lens.len();
        let mut buf = Vec::new();
        let mut offsets = vec![0usize];
        let mut order = vec![0u16; m];
        for phys in 0..m {
            let log_i = m - 1 - phys;
            order[log_i] = phys as u16;
            buf.extend_from_slice(&pieces[log_i]);
            offsets.push(buf.len());
        }
        buf.resize(buf.len() + 16, 0xFF);
        let good_crc = !mibz2::crc::update_bytewise(!0, &logical);

        let mut log_pos = 0usize;
        for log_i in 0..m {
            let phys = order[log_i] as usize;
            let len = offsets[phys + 1] - offsets[phys];
            for &rel in &[0usize, len / 2, len - 1] {
                for bit in [0u8, 7u8] {
                    buf[offsets[phys] + rel] ^= 1 << bit;
                    logical[log_pos + rel] ^= 1 << bit;
                    let bad_want = !mibz2::crc::update_bytewise(!0, &logical);
                    assert_ne!(bad_want, good_crc);
                    let mut dig = Vec::new();
                    compute_piece_digests(&buf, &offsets, &mut dig);
                    assert_eq!(crc_live_lane_64b(&buf, &offsets, &order), bad_want);
                    assert_eq!(crc_l1_stitch_4k(&buf, &offsets, &order), bad_want);
                    assert_eq!(crc_phys_bdr(&buf, &offsets, &order, tables, &mut scratch), bad_want);
                    assert_eq!(crc_phys_bdr_batch4(&buf, &offsets, &order, tables, &mut scratch), bad_want);
                    assert_eq!(compose_digests_horner(&dig, &offsets, &order, tables), bad_want);
                    buf[offsets[phys] + rel] ^= 1 << bit;
                    logical[log_pos + rel] ^= 1 << bit;
                }
            }
            log_pos += len;
        }
    }
}
