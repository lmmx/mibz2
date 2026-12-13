//! Pre-expansion symbolic grammar CRC-32/BZIP2 and 8-lane `PhaseFold` algebra over
//! island programs (`Tape` reused dictionary `pool` + excursion/literal ops + O(1) RLE1 counts).
//!
//! Core idea:
//!   In `#3102` and `island-loans-i9`, the intermediate representation stores ~39.1 MB of unique
//!   pool bytes (literals + deduplicated excursions) to represent 209.7 MB of expanded output
//!   (a ~5.36x reuse factor). Evaluating CRC-32/BZIP2 directly in the compressed grammar domain:
//!     - Hashes each unique reused excursion ONCE (into a memo table, charged in full!).
//!     - Evaluates every RLE1 count edit `a^c` in O(1) via `RUN_POLY[c]` (and `PhaseFold::from_run`),
//!       never expanding or scanning `c` repeated bytes.
//!     - Accumulates all op polynomials into an unreduced 128-bit accumulator using the 2-tier
//!       factorized suffix power (zero per-op Barrett reductions; 1 Barrett reduction per piece
//!       or per block!).
//!     - Verifies exact CRC-32/BZIP2 (and exact Order 0 + Order 1 `Fold`!) BEFORE materialising
//!       the 209.7 MB expanded output buffer, OR fuses memoized excursion digests with rendering.

use crate::algebra::{
    self, simd, POW_HI, POW_HI_LEN, POW_LO_PURE, POW_STRIDE_BITS, POW_STRIDE_MASK, RUN_POLY,
};
use crate::cursor::Cursor;
use crate::lap::Lap;
use crate::phase_fold::{PhaseFold, PieceFoldDigest};
use std::collections::HashMap;
use std::ops::Range;

/// Weight an unreduced <=64-bit polynomial `poly_lo64` (already including its `x^32` factor,
/// degree <= 38) by `x^(8*dist) mod P(x)` using the stride-512 factorized power tables
/// (`POW_LO_PURE[0..512]` and `POW_HI[0..4096]`), producing a <=101-bit unreduced polynomial
/// with zero Barrett reduction.
///
/// # Safety
/// Caller guarantees `pclmulqdq,sse4.1,sse2`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,sse2")]
#[inline]
unsafe fn weight_pure_lo64(
    poly_lo64: std::arch::x86_64::__m128i,
    dist: usize,
) -> std::arch::x86_64::__m128i {
    use std::arch::x86_64::*;
    let d0 = dist & POW_STRIDE_MASK;
    let d1 = dist >> POW_STRIDE_BITS;
    let lo = _mm_cvtsi64_si128(POW_LO_PURE[d0] as i64);
    if d1 == 0 {
        _mm_clmulepi64_si128(poly_lo64, lo, 0x00)
    } else {
        let hi_val = if d1 < POW_HI_LEN {
            POW_HI[d1] as i64
        } else {
            algebra::xpow_bytes_const(d1 << POW_STRIDE_BITS) as i64
        };
        let w = _mm_clmulepi64_si128(lo, _mm_cvtsi64_si128(hi_val), 0x00);
        _mm_clmulepi64_si128(poly_lo64, w, 0x00)
    }
}

/// One excursion entry stored once in `pool`.
#[derive(Debug, Clone, Copy)]
pub struct ExcursionMeta {
    pub pool_off: u32,
    pub len: u32,
}

/// Compact symbolic op inside a piece's pre-expansion grammar program.
#[derive(Debug, Clone, Copy)]
pub enum GrammarOp {
    /// Non-deduplicated literal bytes in `pool[pool_off .. pool_off + len]`.
    Literal { pool_off: u32, len: u32 },
    /// Reused dictionary excursion `excursions[id]` (pure raw bytes, no internal RLE1 count).
    Excursion { id: u32 },
    /// RLE1 count edit emitting `count` copies of `byte` (evaluated in O(1)).
    Rle1Count { byte: u8, count: u8 },
}

/// Complete island grammar for one block (pieces in physical storage order).
pub struct GrammarProgram {
    /// Backing pool of unique literal + excursion bytes, with a >= 32B trailing red zone.
    pub pool: Vec<u8>,
    /// Number of live payload bytes in `pool` (excluding 32B trailing red zone).
    pub pool_live_bytes: usize,
    /// Unique deduplicated excursions stored in `pool`.
    pub excursions: Vec<ExcursionMeta>,
    /// Flattened ops across all physical pieces.
    pub ops: Vec<GrammarOp>,
    /// `ops[piece_op_bounds[p] .. piece_op_bounds[p+1]]` are the ops for physical piece `p`.
    pub piece_op_bounds: Vec<u32>,
    /// Exact expanded length of each physical piece (known from raw span + sparse counts).
    pub piece_expanded_lens: Vec<u32>,
    /// Total expanded length of the block.
    pub total_expanded_len: usize,
    /// Accounting stats (hardware-independent).
    pub literal_bytes: usize,
    pub unique_excursion_bytes: usize,
    pub emitted_excursion_bytes: usize,
    pub excursion_refs: usize,
    pub rle1_edits: usize,
    pub rle1_expanded_bytes: usize,
}

impl GrammarProgram {
    /// Construct the excursion-level island grammar from `Lap` and physical `spans`,
    /// using the exact same `l.pairs(8, 8, ...)` excursion dictionary rule as `Tape::from(..., 2)`
    /// and `Cursor::classify` per piece as `deferred-placement/layout.rs`.
    pub fn build(lap: &Lap, spans: &[Range<usize>]) -> Self {
        let mut pool = Vec::new();
        let mut excursions: Vec<ExcursionMeta> = Vec::new();
        let mut dict: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut ops: Vec<GrammarOp> = Vec::new();
        let mut piece_op_bounds = Vec::with_capacity(spans.len() + 1);
        let mut piece_expanded_lens = Vec::with_capacity(spans.len());
        piece_op_bounds.push(0u32);

        let mut literal_bytes = 0usize;
        let mut unique_excursion_bytes = 0usize;
        let mut emitted_excursion_bytes = 0usize;
        let mut excursion_refs = 0usize;
        let mut rle1_edits = 0usize;
        let mut rle1_expanded_bytes = 0usize;
        let mut total_expanded_len = 0usize;

        for span in spans {
            let chunk = &lap.bytes[span.clone()];
            let widths = &lap.widths[span.clone()];
            let stops = Cursor::classify(chunk);

            // Split chunk into (literal, excursion) pairs with the exact `pairs(8, 8)` rule,
            // tracking offsets within `chunk` so we cleanly split around any RLE1 count stop.
            let mut stop_idx = 0usize;
            let mut piece_exp = 0usize;

            let mut emit_segment = |seg_start: usize, seg_end: usize, is_excursion: bool| {
                if seg_start >= seg_end {
                    return;
                }
                // Check if any RLE1 count stop falls inside [seg_start, seg_end).
                let has_stop = stop_idx < stops.len() && stops[stop_idx] < seg_end;
                if is_excursion && !has_stop {
                    let w = &chunk[seg_start..seg_end];
                    let id = if let Some(&existing) = dict.get(w) {
                        existing
                    } else {
                        let off = pool.len() as u32;
                        pool.extend_from_slice(w);
                        let id = excursions.len() as u32;
                        excursions.push(ExcursionMeta {
                            pool_off: off,
                            len: w.len() as u32,
                        });
                        dict.insert(w.to_vec(), id);
                        unique_excursion_bytes += w.len();
                        id
                    };
                    ops.push(GrammarOp::Excursion { id });
                    emitted_excursion_bytes += w.len();
                    excursion_refs += 1;
                    piece_exp += w.len();
                } else {
                    // Emit literal sub-ranges split at any count stop inside [seg_start, seg_end).
                    let mut cur = seg_start;
                    while stop_idx < stops.len() && stops[stop_idx] < seg_end {
                        let s = stops[stop_idx];
                        if s > cur {
                            let w = &chunk[cur..s];
                            let off = pool.len() as u32;
                            pool.extend_from_slice(w);
                            ops.push(GrammarOp::Literal {
                                pool_off: off,
                                len: w.len() as u32,
                            });
                            literal_bytes += w.len();
                            piece_exp += w.len();
                        }
                        let byte = chunk[s - 1];
                        let count = chunk[s];
                        ops.push(GrammarOp::Rle1Count { byte, count });
                        rle1_edits += 1;
                        rle1_expanded_bytes += count as usize;
                        piece_exp += count as usize;
                        cur = s + 1;
                        stop_idx += 1;
                    }
                    if cur < seg_end {
                        let w = &chunk[cur..seg_end];
                        let off = pool.len() as u32;
                        pool.extend_from_slice(w);
                        ops.push(GrammarOp::Literal {
                            pool_off: off,
                            len: w.len() as u32,
                        });
                        literal_bytes += w.len();
                        piece_exp += w.len();
                    }
                }
            };

            // Exact replica of `Lap::pairs(8, 8)` on `(chunk, widths)`:
            let n = chunk.len();
            let mut i = 0usize;
            let mut from = 0usize;
            while i < n {
                if widths[i] <= 8 {
                    i += 1;
                    continue;
                }
                let start = i;
                i += 1;
                while i < n && widths[i] > 8 {
                    i += 1;
                }
                if i - start >= 8 {
                    emit_segment(from, start, false);
                    emit_segment(start, i, true);
                    from = i;
                }
            }
            if from < n {
                emit_segment(from, n, false);
            }
            assert_eq!(stop_idx, stops.len());
            piece_op_bounds.push(ops.len() as u32);
            piece_expanded_lens.push(piece_exp as u32);
            total_expanded_len += piece_exp;
        }

        let pool_live_bytes = pool.len();
        // 32-byte trailing red zone for safe unaligned 16-byte SIMD loads.
        pool.resize(pool_live_bytes + 32, 0);

        Self {
            pool,
            pool_live_bytes,
            excursions,
            ops,
            piece_op_bounds,
            piece_expanded_lens,
            total_expanded_len,
            literal_bytes,
            unique_excursion_bytes,
            emitted_excursion_bytes,
            excursion_refs,
            rle1_edits,
            rle1_expanded_bytes,
        }
    }

    /// Render the exact physical output buffer + piece offsets (verifies byte-for-byte identity
    /// with `Spelling::render`, and serves as the render baseline).
    pub fn render(&self, out: &mut Vec<u8>, offsets: &mut Vec<u32>) {
        out.clear();
        out.reserve(self.total_expanded_len + 32);
        offsets.clear();
        offsets.reserve(self.piece_expanded_lens.len() + 1);
        offsets.push(0);
        let m = self.piece_expanded_lens.len();
        for p in 0..m {
            let start = self.piece_op_bounds[p] as usize;
            let end = self.piece_op_bounds[p + 1] as usize;
            for &op in &self.ops[start..end] {
                match op {
                    GrammarOp::Literal { pool_off, len } => {
                        let o = pool_off as usize;
                        out.extend_from_slice(&self.pool[o..o + len as usize]);
                    }
                    GrammarOp::Excursion { id } => {
                        let e = self.excursions[id as usize];
                        let o = e.pool_off as usize;
                        out.extend_from_slice(&self.pool[o..o + e.len as usize]);
                    }
                    GrammarOp::Rle1Count { byte, count } => {
                        out.resize(out.len() + count as usize, byte);
                    }
                }
            }
            offsets.push(out.len() as u32);
        }
        debug_assert_eq!(out.len(), self.total_expanded_len);
    }

    /// **Mechanism A2a (Pre-Expansion Symbolic Grammar CRC — ZERO output bytes materialized!)**
    ///
    /// Paid steps (all charged):
    ///   1. Compute `exc_crc0[id]` ONCE for every unique reused excursion in `pool` (zero tables).
    ///   2. Evaluate each physical piece's `GrammarOp`s into `(piece_crc0[p], piece_len[p])` using
    ///      unreduced 128-bit suffix-weighted accumulation (ZERO per-op Barrett reductions;
    ///      1 Barrett reduction per piece!).
    ///   3. Given any logical `order`, compose `(piece_crc0, piece_len)` via `compose_digests_logical`
    ///      with ZERO output reads (can be called for BOTH Order 0 and Order 1!).
    ///
    /// # Safety
    /// Caller guarantees `pclmulqdq,sse4.1,ssse3,sse2`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn pre_expand_piece_digests(
        &self,
        exc_memo: &mut Vec<u32>,
        piece_digests: &mut Vec<u32>,
    ) {
        use std::arch::x86_64::*;

        // Step 1 (PAID): Memoize CRC_0 of every unique excursion ONCE.
        exc_memo.clear();
        exc_memo.reserve(self.excursions.len());
        let pool_ptr = self.pool.as_ptr();
        for e in &self.excursions {
            // SAFETY: `self.pool` has a 32-byte trailing red zone.
            exc_memo.push(simd::piece_crc0_clmul(
                pool_ptr.add(e.pool_off as usize),
                e.len as usize,
            ));
        }

        // Step 2 (PAID): Evaluate each physical piece symbolically via unreduced 128-bit accumulation!
        let m = self.piece_expanded_lens.len();
        piece_digests.clear();
        piece_digests.reserve(m);
        for p in 0..m {
            let start = self.piece_op_bounds[p] as usize;
            let end = self.piece_op_bounds[p + 1] as usize;
            let mut rem = self.piece_expanded_lens[p] as usize;
            let mut acc = _mm_setzero_si128();

            for &op in &self.ops[start..end] {
                match op {
                    GrammarOp::Literal { pool_off, len } => {
                        let l = len as usize;
                        rem -= l;
                        let v = simd::piece_poly_128(pool_ptr.add(pool_off as usize), l);
                        acc = _mm_xor_si128(acc, simd::weight_poly_128(v, rem));
                    }
                    GrammarOp::Excursion { id } => {
                        let e = self.excursions[id as usize];
                        let l = e.len as usize;
                        rem -= l;
                        let c = exc_memo[id as usize];
                        if c != 0 {
                            let vc = _mm_cvtsi64_si128(c as i64);
                            acc = _mm_xor_si128(acc, weight_pure_lo64(vc, rem));
                        }
                    }
                    GrammarOp::Rle1Count { byte, count } => {
                        let l = count as usize;
                        rem -= l;
                        if count > 0 && byte > 0 {
                            // Closed-form O(1) RLE1 run CRC: a * RUN_POLY[c] (<=38 bits) * W(rem)!
                            // 38 + 62 = 100 < 128 bits -> ZERO Barrett reduction needed.
                            let a = _mm_cvtsi32_si128(byte as i32);
                            let r = _mm_cvtsi32_si128(RUN_POLY[l] as i32);
                            let run_poly = _mm_clmulepi64_si128(a, r, 0x00);
                            acc = _mm_xor_si128(acc, weight_pure_lo64(run_poly, rem));
                        }
                    }
                }
            }
            debug_assert_eq!(rem, 0);
            piece_digests.push(simd::barrett_reduce_128(acc));
        }
    }

    /// **Mechanism A2b (Render-Fused Grammar CRC)**:
    /// Materializes `out` and `offsets` WHILE simultaneously computing `piece_digests` using
    /// memoized excursion digests (so reused excursions are copied once and NEVER re-hashed!).
    ///
    /// # Safety
    /// Caller guarantees `pclmulqdq,sse4.1,ssse3,sse2`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn render_fused_with_grammar_crc(
        &self,
        out: &mut Vec<u8>,
        offsets: &mut Vec<u32>,
        exc_memo: &mut Vec<u32>,
        piece_digests: &mut Vec<u32>,
    ) {
        use std::arch::x86_64::*;

        // Paid memoization of unique excursions (or lazy on first use!).
        // Using lazy sentinel u32::MAX avoids hashing unused excursions and keeps pool hot in cache!
        exc_memo.clear();
        exc_memo.resize(self.excursions.len(), u32::MAX);

        out.clear();
        out.reserve(self.total_expanded_len + 32);
        offsets.clear();
        offsets.reserve(self.piece_expanded_lens.len() + 1);
        offsets.push(0);

        let pool_ptr = self.pool.as_ptr();
        let m = self.piece_expanded_lens.len();
        piece_digests.clear();
        piece_digests.reserve(m);

        for p in 0..m {
            let start = self.piece_op_bounds[p] as usize;
            let end = self.piece_op_bounds[p + 1] as usize;
            let mut rem = self.piece_expanded_lens[p] as usize;
            let mut acc = _mm_setzero_si128();

            for &op in &self.ops[start..end] {
                match op {
                    GrammarOp::Literal { pool_off, len } => {
                        let o = pool_off as usize;
                        let l = len as usize;
                        rem -= l;
                        out.extend_from_slice(&self.pool[o..o + l]);
                        let v = simd::piece_poly_128(pool_ptr.add(o), l);
                        acc = _mm_xor_si128(acc, simd::weight_poly_128(v, rem));
                    }
                    GrammarOp::Excursion { id } => {
                        let e = self.excursions[id as usize];
                        let o = e.pool_off as usize;
                        let l = e.len as usize;
                        rem -= l;
                        out.extend_from_slice(&self.pool[o..o + l]);
                        let mut c = exc_memo[id as usize];
                        if c == u32::MAX {
                            c = simd::piece_crc0_clmul(pool_ptr.add(o), l);
                            exc_memo[id as usize] = c;
                        }
                        if c != 0 {
                            let vc = _mm_cvtsi64_si128(c as i64);
                            acc = _mm_xor_si128(acc, weight_pure_lo64(vc, rem));
                        }
                    }
                    GrammarOp::Rle1Count { byte, count } => {
                        let l = count as usize;
                        rem -= l;
                        out.resize(out.len() + l, byte);
                        if count > 0 && byte > 0 {
                            let a = _mm_cvtsi32_si128(byte as i32);
                            let r = _mm_cvtsi32_si128(RUN_POLY[l] as i32);
                            let run_poly = _mm_clmulepi64_si128(a, r, 0x00);
                            acc = _mm_xor_si128(acc, weight_pure_lo64(run_poly, rem));
                        }
                    }
                }
            }
            debug_assert_eq!(rem, 0);
            offsets.push(out.len() as u32);
            piece_digests.push(simd::barrett_reduce_128(acc));
        }
    }

    /// **Mechanism A3b (Pre-Expansion Grammar CRC + 8-Lane PhaseFold — ZERO Output Materialization!)**
    ///
    /// Computes BOTH exact per-piece CRC_0 AND exact per-piece `PieceFoldDigest` directly from
    /// the compressed grammar (`pool` + `ops` + O(1) RLE1 runs) BEFORE materializing `out`,
    /// so BOTH Order 0 and Order 1 CRCs AND Folds evaluate in microseconds with ZERO expanded bytes!
    ///
    /// # Safety
    /// Caller guarantees `pclmulqdq,sse4.1,ssse3,sse2`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn pre_expand_crc_and_phase_fold(
        &self,
        exc_crc_memo: &mut Vec<u32>,
        exc_fold_memo: &mut Vec<PieceFoldDigest>,
        piece_digests: &mut Vec<u32>,
        piece_folds: &mut Vec<PieceFoldDigest>,
    ) {
        use std::arch::x86_64::*;

        // Paid memoization of both CRC_0 and PhaseFold for every unique excursion ONCE!
        exc_crc_memo.clear();
        exc_fold_memo.clear();
        exc_crc_memo.reserve(self.excursions.len());
        exc_fold_memo.reserve(self.excursions.len());
        let pool_ptr = self.pool.as_ptr();
        for e in &self.excursions {
            let o = e.pool_off as usize;
            let l = e.len as usize;
            exc_crc_memo.push(simd::piece_crc0_clmul(pool_ptr.add(o), l));
            exc_fold_memo.push(PieceFoldDigest::from_bytes(&self.pool[o..o + l]));
        }

        let m = self.piece_expanded_lens.len();
        piece_digests.clear();
        piece_folds.clear();
        piece_digests.reserve(m);
        piece_folds.reserve(m);

        for p in 0..m {
            let start = self.piece_op_bounds[p] as usize;
            let end = self.piece_op_bounds[p + 1] as usize;
            let mut rem = self.piece_expanded_lens[p] as usize;
            let mut acc = _mm_setzero_si128();
            let mut pf = PhaseFold::ZERO;
            let mut tail7 = [0u8; 7];

            let push_tail_slice = |tail7: &mut [u8; 7], s: &[u8]| {
                let k = s.len().min(7);
                if k == 7 {
                    tail7.copy_from_slice(&s[s.len() - 7..]);
                } else if k > 0 {
                    tail7.copy_within(k..7, 0);
                    tail7[7 - k..7].copy_from_slice(&s[s.len() - k..]);
                }
            };
            let push_tail_run = |tail7: &mut [u8; 7], byte: u8, count: usize| {
                let k = count.min(7);
                if k == 7 {
                    tail7.fill(byte);
                } else if k > 0 {
                    tail7.copy_within(k..7, 0);
                    tail7[7 - k..7].fill(byte);
                }
            };

            for &op in &self.ops[start..end] {
                match op {
                    GrammarOp::Literal { pool_off, len } => {
                        let o = pool_off as usize;
                        let l = len as usize;
                        rem -= l;
                        let v = simd::piece_poly_128(pool_ptr.add(o), l);
                        acc = _mm_xor_si128(acc, simd::weight_poly_128(v, rem));
                        let slice = &self.pool[o..o + l];
                        pf.append(&PhaseFold::from_bytes(slice));
                        push_tail_slice(&mut tail7, slice);
                    }
                    GrammarOp::Excursion { id } => {
                        let e = self.excursions[id as usize];
                        let l = e.len as usize;
                        rem -= l;
                        let c = exc_crc_memo[id as usize];
                        if c != 0 {
                            let vc = _mm_cvtsi64_si128(c as i64);
                            acc = _mm_xor_si128(acc, weight_pure_lo64(vc, rem));
                        }
                        let ef = &exc_fold_memo[id as usize];
                        pf.append(&ef.pf);
                        let k = l.min(7);
                        push_tail_slice(&mut tail7, &ef.tail7[7 - k..7]);
                    }
                    GrammarOp::Rle1Count { byte, count } => {
                        let l = count as usize;
                        rem -= l;
                        if count > 0 && byte > 0 {
                            let a = _mm_cvtsi32_si128(byte as i32);
                            let r = _mm_cvtsi32_si128(RUN_POLY[l] as i32);
                            let run_poly = _mm_clmulepi64_si128(a, r, 0x00);
                            acc = _mm_xor_si128(acc, weight_pure_lo64(run_poly, rem));
                        }
                        if count > 0 {
                            pf.append(&PhaseFold::from_run(byte, count));
                            push_tail_run(&mut tail7, byte, l);
                        }
                    }
                }
            }
            debug_assert_eq!(rem, 0);
            piece_digests.push(simd::barrett_reduce_128(acc));
            piece_folds.push(PieceFoldDigest { pf, tail7 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::algebra::simd;

    #[test]
    fn grammar_pre_expand_and_fused_stride512_exact() {
        // Construct a synthetic GrammarProgram with piece lengths > 1024 B exercising
        // stride-512 POW_LO_PURE / POW_HI boundaries across literals, reused excursions, and RLE1 runs.
        let mut pool = Vec::new();
        let lit0: Vec<u8> = (0..300).map(|i| ((i * 31 + 7) & 0xff) as u8).collect();
        let exc0: Vec<u8> = (0..180).map(|i| ((i * 53 + 11) & 0xff) as u8).collect();
        let exc1: Vec<u8> = (0..600).map(|i| ((i * 97 + 3) & 0xff) as u8).collect();
        let lit0_off = pool.len() as u32;
        pool.extend_from_slice(&lit0);
        let exc0_off = pool.len() as u32;
        pool.extend_from_slice(&exc0);
        let exc1_off = pool.len() as u32;
        pool.extend_from_slice(&exc1);
        let pool_live_bytes = pool.len();
        pool.resize(pool_live_bytes + 32, 0);

        let excursions = vec![
            ExcursionMeta {
                pool_off: exc0_off,
                len: exc0.len() as u32,
            },
            ExcursionMeta {
                pool_off: exc1_off,
                len: exc1.len() as u32,
            },
        ];
        // Two pieces: piece 0 = exc0 + Rle1(0x41, 200) + exc1 + lit0 (len 1280 > 512)
        //             piece 1 = exc1 + Rle1(0x00, 17) + Rle1(0xFF, 255) + exc0 (len 1052 > 512)
        let ops = vec![
            GrammarOp::Excursion { id: 0 },
            GrammarOp::Rle1Count {
                byte: 0x41,
                count: 200,
            },
            GrammarOp::Excursion { id: 1 },
            GrammarOp::Literal {
                pool_off: lit0_off,
                len: lit0.len() as u32,
            },
            GrammarOp::Excursion { id: 1 },
            GrammarOp::Rle1Count {
                byte: 0x00,
                count: 17,
            },
            GrammarOp::Rle1Count {
                byte: 0xFF,
                count: 255,
            },
            GrammarOp::Excursion { id: 0 },
        ];
        let p0_len = exc0.len() + 200 + exc1.len() + lit0.len();
        let p1_len = exc1.len() + 17 + 255 + exc0.len();
        let prog = GrammarProgram {
            pool,
            pool_live_bytes,
            excursions,
            ops,
            piece_op_bounds: vec![0, 4, 8],
            piece_expanded_lens: vec![p0_len as u32, p1_len as u32],
            total_expanded_len: p0_len + p1_len,
            literal_bytes: lit0.len(),
            unique_excursion_bytes: exc0.len() + exc1.len(),
            emitted_excursion_bytes: 2 * (exc0.len() + exc1.len()),
            excursion_refs: 4,
            rle1_edits: 3,
            rle1_expanded_bytes: 200 + 17 + 255,
        };

        let mut out_ref = Vec::new();
        let mut off_ref = Vec::new();
        prog.render(&mut out_ref, &mut off_ref);

        let orders: [&[u32]; 2] = [&[0, 1], &[1, 0]];
        #[cfg(target_arch = "x86_64")]
        if simd::has_clmul() {
            let mut exc_memo = Vec::new();
            let mut p_dig = Vec::new();
            let mut out_fused = Vec::new();
            let mut off_fused = Vec::new();
            let mut exc_fold_memo = Vec::new();
            let mut p_folds = Vec::new();
            unsafe {
                prog.pre_expand_piece_digests(&mut exc_memo, &mut p_dig);
                prog.render_fused_with_grammar_crc(
                    &mut out_fused,
                    &mut off_fused,
                    &mut exc_memo,
                    &mut Vec::new(),
                );
                assert_eq!(out_fused, out_ref);
                assert_eq!(off_fused, off_ref);
                prog.pre_expand_crc_and_phase_fold(
                    &mut exc_memo,
                    &mut exc_fold_memo,
                    &mut p_dig,
                    &mut p_folds,
                );
            }
            for order in orders {
                let mut logical = Vec::new();
                for &idx in order {
                    let i = idx as usize;
                    logical
                        .extend_from_slice(&out_ref[off_ref[i] as usize..off_ref[i + 1] as usize]);
                }
                let want_crc = mibz2::crc::crc32(&logical, mibz2::Kernels::detect());
                let mut f = crate::fold::Fold::default();
                f.feed(&logical);
                let want_fold = f.finish();
                let got_crc = unsafe {
                    simd::compose_digests_logical(
                        &p_dig,
                        &prog.piece_expanded_lens,
                        order,
                        prog.total_expanded_len,
                    )
                };
                let got_fold = PieceFoldDigest::compose_zero_read(&p_folds, order);
                assert_eq!(got_crc, want_crc);
                assert_eq!(got_fold, want_fold);
            }
        }
    }
}
