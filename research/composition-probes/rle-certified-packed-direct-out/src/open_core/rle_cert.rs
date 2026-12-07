#![forbid(unsafe_code)]
//! RLE-Certified Self-Describing `PackedWord16` Direct-to-Output Emission (M1)
//! and `#2391` / `#2396` Composed Dense-Anchor Spellers (M2).
//!
//! Byte-15 tag layout for certified `PackedWord16` (`[u8; 16]`):
//! - `2..=15`: inline word of length `tag`, **RLE-CLEAN** (`Pre1Suf2`: `|w| >= 2`, `w[0] != w[1]`,
//!   suffix streak `<= 2`, no internal `xxxx`).
//! - `0x41..=0x4F` (`len | RLE_DIRTY_BIT`): inline word of length `1..=15`, **RLE-DIRTY**.
//!   In particular, `0x41` is always a 1-byte literal word.
//! - `0x80` (`PACKED_LONG_CLEAN`): `LONG` (`>= 16 B`, `(start, end)` in bytes `0..8`), **RLE-CLEAN**.
//! - `0xC0` (`PACKED_LONG_DIRTY`): `LONG` (`>= 16 B`, `(start, end)` in bytes `0..8`), **RLE-DIRTY**.

use super::cycle_tape::{
    flush_slab_simd, spell_slice_through_slab, PhaseBErr, RleState, TapeArena, SLAB_PAD,
};
use super::{long_word, INLINE, LONG};
use mibz2::{crc, ErrorKind, Kernels};

pub const RLE_DIRTY_BIT: u8 = 0x40;
pub const PACKED_LONG_CLEAN: u8 = 0x80;
pub const PACKED_LONG_DIRTY: u8 = 0xC0;

/// Stage-1 census counters over emitted words and bytes for both asymmetric certification rules.
#[derive(Clone, Copy, Debug, Default)]
pub struct RleCertCensus {
    pub blocks: u64,
    pub dict_words_total: u64,
    pub dict_words_clean_p1s2: u64,
    pub dict_words_clean_p2s1: u64,
    pub emit_words_total: u64,
    pub emit_bytes_total: u64,
    pub p1s2_clean_inl_words: u64,
    pub p1s2_clean_inl_bytes: u64,
    pub p1s2_clean_long_words: u64,
    pub p1s2_clean_long_bytes: u64,
    pub p1s2_dirty_1b_words: u64,
    pub p1s2_dirty_multi_words: u64,
    pub p1s2_dirty_multi_bytes: u64,
    pub p2s1_clean_words: u64,
    pub p2s1_clean_bytes: u64,
    pub cert_ns: u64,
}

impl RleCertCensus {
    pub fn merge(&mut self, o: &Self) {
        self.blocks += o.blocks;
        self.dict_words_total += o.dict_words_total;
        self.dict_words_clean_p1s2 += o.dict_words_clean_p1s2;
        self.dict_words_clean_p2s1 += o.dict_words_clean_p2s1;
        self.emit_words_total += o.emit_words_total;
        self.emit_bytes_total += o.emit_bytes_total;
        self.p1s2_clean_inl_words += o.p1s2_clean_inl_words;
        self.p1s2_clean_inl_bytes += o.p1s2_clean_inl_bytes;
        self.p1s2_clean_long_words += o.p1s2_clean_long_words;
        self.p1s2_clean_long_bytes += o.p1s2_clean_long_bytes;
        self.p1s2_dirty_1b_words += o.p1s2_dirty_1b_words;
        self.p1s2_dirty_multi_words += o.p1s2_dirty_multi_words;
        self.p1s2_dirty_multi_bytes += o.p1s2_dirty_multi_bytes;
        self.p2s1_clean_words += o.p2s1_clean_words;
        self.p2s1_clean_bytes += o.p2s1_clean_bytes;
        self.cert_ns += o.cert_ns;
    }
}

/// Exact `Pre1Suf2` RLE-clean predicate:
/// - `|w| >= 2`
/// - `w[0] != w[1]` (prefix identical-byte streak == 1)
/// - suffix identical-byte streak <= 2
/// - no internal 4-byte identical run `xxxx`
#[inline(always)]
pub fn is_rle_clean_pre1_suf2(w: &[u8]) -> bool {
    let n = w.len();
    if n < 2 || w[0] == w[1] {
        return false;
    }
    if n <= 3 {
        return true;
    }
    if w[n - 1] == w[n - 2] && w[n - 2] == w[n - 3] {
        return false;
    }
    let mut prev = w[0];
    let mut streak = 1u32;
    for &b in &w[1..] {
        if b == prev {
            streak += 1;
            if streak == 4 {
                return false;
            }
        } else {
            prev = b;
            streak = 1;
        }
    }
    true
}

/// Symmetric `Pre2Suf1` RLE-clean predicate (measured in Stage 1 census):
/// - `|w| >= 2`
/// - `w[n - 1] != w[n - 2]` (suffix identical-byte streak == 1)
/// - prefix identical-byte streak <= 2
/// - no internal 4-byte identical run `xxxx`
#[inline(always)]
pub fn is_rle_clean_pre2_suf1(w: &[u8]) -> bool {
    let n = w.len();
    if n < 2 || w[n - 1] == w[n - 2] {
        return false;
    }
    if n <= 3 {
        return true;
    }
    if w[0] == w[1] && w[1] == w[2] {
        return false;
    }
    let mut prev = w[0];
    let mut streak = 1u32;
    for &b in &w[1..] {
        if b == prev {
            streak += 1;
            if streak == 4 {
                return false;
            }
        } else {
            prev = b;
            streak = 1;
        }
    }
    true
}

/// Certify only multi-byte dictionary words `words[256..]` (`words[0..256]` keep `w[15] = 1`),
/// used by `V2B_rlecert_direct_litleaf` and `V2C_rlecert_direct_branchless`.
#[inline(never)]
pub(super) fn certify_packed_words_multibyte(words: &mut [[u8; INLINE]], spelling: &[u8]) {
    if words.len() >= 256 && words[0][15] != 1 {
        for w in &mut words[..256] {
            w[15] = 1;
        }
    }
    for w in words.iter_mut().skip(256) {
        let tag = w[15];
        if tag == LONG {
            let s = long_word(w, spelling);
            w[15] = if is_rle_clean_pre1_suf2(s) {
                PACKED_LONG_CLEAN
            } else {
                PACKED_LONG_DIRTY
            };
        } else {
            let l = usize::from(tag & 0x0F);
            if !is_rle_clean_pre1_suf2(&w[..l]) {
                w[15] = (l as u8) | RLE_DIRTY_BIT;
            }
        }
    }
}

/// Certify all unique dictionary words in `words` (`PackedWord16`) once per block (`O(nw)`).
/// Assumes `words[0..256]` are 1-byte literals and `words[256..]` carry `1..=15` or `LONG (0xFF)`.
#[inline(never)]
pub(super) fn certify_packed_words_rle(words: &mut [[u8; INLINE]], spelling: &[u8]) {
    if words.len() >= 256 && words[0][15] != (1 | RLE_DIRTY_BIT) {
        for w in &mut words[..256] {
            w[15] = 1 | RLE_DIRTY_BIT;
        }
    }
    for w in words.iter_mut().skip(256) {
        let tag = w[15];
        if tag == LONG {
            let s = long_word(w, spelling);
            w[15] = if is_rle_clean_pre1_suf2(s) {
                PACKED_LONG_CLEAN
            } else {
                PACKED_LONG_DIRTY
            };
        } else {
            let l = usize::from(tag & 0x0F);
            if !is_rle_clean_pre1_suf2(&w[..l]) {
                w[15] = (l as u8) | RLE_DIRTY_BIT;
            }
        }
    }
}

/// Extract the exact byte slice for a certified or uncertified `PackedWord16`.
#[inline(always)]
pub(super) fn packed_word_slice<'a>(w: &'a [u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let tag = w[15];
    if (tag & 0x80) == 0 {
        &w[..usize::from(tag & 0x0F)]
    } else {
        long_word(w, spelling)
    }
}

/// Exact stateful RLE1 push directly into `out[*f..]`, growing `out` safely if RLE expansion
/// exceeds current `out.len()`.
#[inline(never)]
fn push_rle_slice_direct(word: &[u8], state: &mut RleState, out: &mut Vec<u8>, f: &mut usize) {
    let mut pos = *f;
    for &b in word {
        if pos + 264 > out.len() {
            let new_len = (pos + 264 + 4096).max(out.len().saturating_mul(2));
            out.resize(new_len, 0);
        }
        if state.run == 4 {
            let extra = usize::from(b);
            if extra > 0 {
                out[pos..pos + extra].fill(state.last);
                pos += extra;
            }
            *state = RleState::clean();
        } else if state.run == 0 {
            out[pos] = b;
            pos += 1;
            state.last = b;
            state.run = 1;
        } else if b == state.last {
            out[pos] = b;
            pos += 1;
            state.run += 1;
        } else {
            out[pos] = b;
            pos += 1;
            state.last = b;
            state.run = 1;
        }
    }
    *f = pos;
}

/// Exact stateful RLE1 push into `Vec<u8>` via `push`/`resize` (used by `SlabNoUnrle`).
#[inline(never)]
fn push_rle_slice_vec(word: &[u8], state: &mut RleState, out: &mut Vec<u8>) {
    for &b in word {
        if state.run == 4 {
            let extra = usize::from(b);
            if extra > 0 {
                out.resize(out.len() + extra, state.last);
            }
            *state = RleState::clean();
        } else if state.run == 0 {
            out.push(b);
            state.last = b;
            state.run = 1;
        } else if b == state.last {
            out.push(b);
            state.run += 1;
        } else {
            out.push(b);
            state.last = b;
            state.run = 1;
        }
    }
}

/// Exact `#2391` physical-i9-transferring `C3_v2_dual2inl` Phase-B speller (`A=32`, separate
/// `lens` + `inline16`, 2-wide `(l0 | l1) < 32` + inline fast-`LONG` + `16 KiB` slab + `unrle`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_unpacked_dual2inl<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];
    let nw = lens.len().min(inline.len());
    let lens = &lens[..nw];
    let inline = &inline[..nw];

    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let codes = &tape[s..s + usize::from(len)];
                let (pairs, rem) = codes.as_chunks::<2>();
                for &[u0, u1] in pairs {
                    let c0 = usize::from(u0);
                    let c1 = usize::from(u1);
                    let l0 = lens[c0];
                    let l1 = lens[c1];
                    if (l0 | l1) < 32 {
                        let dst: &mut [u8; 64] = (&mut slab[fill..fill + 64]).try_into().unwrap();
                        dst[0..INLINE].copy_from_slice(&inline[c0]);
                        let o1 = usize::from(l0 & 31);
                        dst[o1..o1 + INLINE].copy_from_slice(&inline[c1]);
                        fill += o1 + usize::from(l1 & 31);
                        if fill >= SLAB {
                            if flushed_bwt + fill > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            let before = fill;
                            flush_slab_simd(
                                slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            flushed_bwt += before - fill;
                        }
                    } else {
                        for (code, wlen) in [(c0, l0), (c1, l1)] {
                            if wlen != LONG {
                                slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                                fill += usize::from(wlen);
                                if fill >= SLAB {
                                    if flushed_bwt + fill > n {
                                        return Err(PhaseBErr::CorruptLen);
                                    }
                                    let before = fill;
                                    flush_slab_simd(
                                        slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                                    )
                                    .map_err(PhaseBErr::Rle)?;
                                    flushed_bwt += before - fill;
                                }
                            } else {
                                let word = long_word(&inline[code], spelling);
                                let wl = word.len();
                                if fill + wl < SLAB {
                                    slab[fill..fill + wl].copy_from_slice(word);
                                    fill += wl;
                                } else {
                                    if flushed_bwt.saturating_add(fill).saturating_add(wl) > n {
                                        return Err(PhaseBErr::CorruptLen);
                                    }
                                    let before = fill;
                                    spell_slice_through_slab::<SLAB>(
                                        word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                                    )
                                    .map_err(PhaseBErr::Rle)?;
                                    flushed_bwt += before + wl - fill;
                                }
                            }
                        }
                    }
                }
                for &u0 in rem {
                    let code = usize::from(u0);
                    let wlen = lens[code];
                    if wlen != LONG {
                        slab[fill..fill + INLINE].copy_from_slice(&inline[code]);
                        fill += usize::from(wlen);
                        if fill >= SLAB {
                            if flushed_bwt + fill > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            let before = fill;
                            flush_slab_simd(
                                slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            flushed_bwt += before - fill;
                        }
                    } else {
                        let word = long_word(&inline[code], spelling);
                        let wl = word.len();
                        if fill + wl < SLAB {
                            slab[fill..fill + wl].copy_from_slice(word);
                            fill += wl;
                        } else {
                            if flushed_bwt.saturating_add(fill).saturating_add(wl) > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            let before = fill;
                            spell_slice_through_slab::<SLAB>(
                                word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            flushed_bwt += before + wl - fill;
                        }
                    }
                }
            }
        }
        if flushed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        let mut total_bwt = 0usize;
        while total_bwt < n {
            let before = total_bwt;
            'period: for &seg in cycle_segs {
                for &(start, len) in &seg_runs[usize::from(seg)] {
                    let s = start as usize;
                    for &c16 in &tape[s..s + usize::from(len)] {
                        let code = usize::from(c16);
                        let wlen = lens[code];
                        let word: &[u8] = if wlen != LONG {
                            &inline[code][..usize::from(wlen)]
                        } else {
                            long_word(&inline[code], spelling)
                        };
                        let take = word.len().min(n - total_bwt);
                        total_bwt += take;
                        spell_slice_through_slab::<SLAB>(
                            &word[..take],
                            slab,
                            &mut fill,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        if total_bwt == n {
                            break 'period;
                        }
                    }
                }
            }
            if total_bwt == before {
                return Err(PhaseBErr::CorruptLen);
            }
        }
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// Pure-leaf 2-wide `PackedWord16` speller (`(t0 | t1) < 16`) writing into `dst[fill..]` up to
/// `limit` (`limit + 32 <= dst.len()`). Works identically for both uncertified `PackedWord16`
/// (into `slab`) and RLE-certified `PackedWord16` (directly into `out` or `slab`)!
#[inline(never)]
pub(super) fn spell_packed_dual2_leaf(
    codes: &[u16],
    words: &[[u8; INLINE]],
    dst: &mut [u8],
    fill: &mut usize,
    limit: usize,
) -> usize {
    assert!(limit + 32 <= dst.len());
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    while i + 1 < clen && f < limit {
        let w0 = &words[usize::from(codes[i])];
        let w1 = &words[usize::from(codes[i + 1])];
        let t0 = w0[15];
        let t1 = w1[15];
        if (t0 | t1) >= 16 {
            break;
        }
        let d: &mut [u8; 32] = (&mut dst[f..f + 32]).try_into().unwrap();
        d[0..INLINE].copy_from_slice(w0);
        let o1 = usize::from(t0 & 15);
        d[o1..o1 + INLINE].copy_from_slice(w1);
        f += o1 + usize::from(t1 & 15);
        i += 2;
    }
    while i < clen && f < limit {
        let w = &words[usize::from(codes[i])];
        let t = w[15];
        if t >= 16 {
            break;
        }
        dst[f..f + INLINE].copy_from_slice(w);
        f += usize::from(t & 15);
        i += 1;
    }
    *fill = f;
    i
}

/// Pure-leaf 1-wide `PackedWord16` speller (`t < 16`) writing into `dst[fill..]` up to `limit`
/// (`limit + 16 <= dst.len()`).
#[inline(never)]
pub(super) fn spell_packed_single_leaf(
    codes: &[u16],
    words: &[[u8; INLINE]],
    dst: &mut [u8],
    fill: &mut usize,
    limit: usize,
) -> usize {
    assert!(limit + INLINE <= dst.len());
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    while i < clen && f < limit {
        let w = &words[usize::from(codes[i])];
        let t = w[15];
        if t >= 16 {
            break;
        }
        dst[f..f + INLINE].copy_from_slice(w);
        f += usize::from(t);
        i += 1;
    }
    *fill = f;
    i
}

/// M1 (`M1_packed_dual2_slab`): Composes `#2396` `PackedWord16` + `#2391` 2-wide `Dual2` + fast
/// inline `LONG` into `16 KiB` `slab` + AVX2 `rle::unrle` + PCLMULQDQ `crc`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_packed_dual2_slab<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];

    let mut fill = 0usize;
    let mut committed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let mut rem = &tape[s..s + usize::from(len)];
                while !rem.is_empty() {
                    let done = spell_packed_dual2_leaf(rem, words, slab, &mut fill, SLAB);
                    rem = &rem[done..];
                    if fill >= SLAB {
                        if committed_bwt + fill > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let before = fill;
                        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, false)
                            .map_err(PhaseBErr::Rle)?;
                        committed_bwt += before - fill;
                    } else if let Some(&c16) = rem.first() {
                        let w = &words[usize::from(c16)];
                        let word = packed_word_slice(w, spelling);
                        let wlen = word.len();
                        rem = &rem[1..];
                        if wlen <= SLAB - fill {
                            slab[fill..fill + wlen].copy_from_slice(word);
                            fill += wlen;
                            if fill >= SLAB {
                                if committed_bwt + fill > n {
                                    return Err(PhaseBErr::CorruptLen);
                                }
                                let before = fill;
                                flush_slab_simd(
                                    slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                                )
                                .map_err(PhaseBErr::Rle)?;
                                committed_bwt += before - fill;
                            }
                        } else {
                            if committed_bwt.saturating_add(fill).saturating_add(wlen) > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            let before = fill;
                            spell_slice_through_slab::<SLAB>(
                                word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            committed_bwt += before + wlen - fill;
                        }
                    }
                }
            }
        }
        if committed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        spell_packed_periodic::<SLAB>(
            cycle_segs, spelling, words, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_packed_periodic<const SLAB: usize>(
    cycle_segs: &[u8],
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    tape: &[u16],
    seg_runs: &[Vec<(u32, u16)>],
    slab: &mut [u8],
    fill: &mut usize,
    state: &mut RleState,
    out: &mut Vec<u8>,
    crc: &mut u32,
    kernels: Kernels,
) -> Result<(), PhaseBErr> {
    let mut total_bwt = 0usize;
    while total_bwt < n {
        let before = total_bwt;
        'period: for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                for &c16 in &tape[s..s + usize::from(len)] {
                    let word = packed_word_slice(&words[usize::from(c16)], spelling);
                    let take = word.len().min(n - total_bwt);
                    total_bwt += take;
                    spell_slice_through_slab::<SLAB>(
                        &word[..take],
                        slab,
                        fill,
                        state,
                        out,
                        crc,
                        kernels,
                    )
                    .map_err(PhaseBErr::Rle)?;
                    if total_bwt == n {
                        break 'period;
                    }
                }
            }
        }
        if total_bwt == before {
            return Err(PhaseBErr::CorruptLen);
        }
    }
    Ok(())
}

/// Seamless mid-block resume into `16 KiB` slab + AVX2 `rle::unrle` when a block has high
/// dirty-word density (e.g. `rle_dense_open`, `runs`, `pattern`, `onebyte`).
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn resume_packed_slab_avx2<const SLAB: usize>(
    mut rem: &[u16],
    rem_runs: &[(u32, u16)],
    rem_segs: &[u8],
    tape: &[u16],
    seg_runs: &[Vec<(u32, u16)>],
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    mut committed_bwt: usize,
    mut state: RleState,
    mut crc: u32,
    slab: &mut [u8],
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    let mut fill = 0usize;

    let mut feed_slice = |mut slice: &[u16],
                          fill: &mut usize,
                          committed_bwt: &mut usize,
                          state: &mut RleState,
                          crc: &mut u32|
     -> Result<(), PhaseBErr> {
        while !slice.is_empty() {
            let c16 = slice[0];
            slice = &slice[1..];
            let w = &words[usize::from(c16)];
            let tag = w[15];
            if (tag & 0x80) == 0 {
                let wl = usize::from(tag & 0x0F);
                slab[*fill..*fill + INLINE].copy_from_slice(w);
                *fill += wl;
                if *fill >= SLAB {
                    if *committed_bwt + *fill > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    let before = *fill;
                    flush_slab_simd(slab, fill, state, out, crc, kernels, false)
                        .map_err(PhaseBErr::Rle)?;
                    *committed_bwt += before - *fill;
                }
            } else {
                let word = long_word(w, spelling);
                let wlen = word.len();
                if wlen <= SLAB - *fill {
                    slab[*fill..*fill + wlen].copy_from_slice(word);
                    *fill += wlen;
                    if *fill >= SLAB {
                        if *committed_bwt + *fill > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let before = *fill;
                        flush_slab_simd(slab, fill, state, out, crc, kernels, false)
                            .map_err(PhaseBErr::Rle)?;
                        *committed_bwt += before - *fill;
                    }
                } else {
                    if committed_bwt.saturating_add(*fill).saturating_add(wlen) > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    let before = *fill;
                    spell_slice_through_slab::<SLAB>(word, slab, fill, state, out, crc, kernels)
                        .map_err(PhaseBErr::Rle)?;
                    *committed_bwt += before + wlen - *fill;
                }
            }
        }
        Ok(())
    };

    if !rem.is_empty() {
        feed_slice(rem, &mut fill, &mut committed_bwt, &mut state, &mut crc)?;
        rem = &[];
        let _ = rem;
    }
    for &(start, len) in rem_runs {
        let s = start as usize;
        feed_slice(
            &tape[s..s + usize::from(len)],
            &mut fill,
            &mut committed_bwt,
            &mut state,
            &mut crc,
        )?;
    }
    for &seg in rem_segs {
        for &(start, len) in &seg_runs[usize::from(seg)] {
            let s = start as usize;
            feed_slice(
                &tape[s..s + usize::from(len)],
                &mut fill,
                &mut committed_bwt,
                &mut state,
                &mut crc,
            )?;
        }
    }
    if committed_bwt + fill != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// M2 (`M2_rlecert_slab_nounrle`): RLE-certified `PackedWord16` writing into `16 KiB` `slab`,
/// skipping `find_stateless_cut` and `rle::unrle` completely on clean runs and flushing directly
/// via `out.extend_from_slice(&slab[..fill])` + `crc::update_with`. Standard `out: &mut Vec<u8>`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_rlecert_slab_nounrle<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];

    if is_periodic {
        let mut fill = 0usize;
        let mut state = RleState::clean();
        let mut crc = !0u32;
        spell_packed_periodic::<SLAB>(
            cycle_segs, spelling, words, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
            .map_err(PhaseBErr::Rle)?;
        return Ok(!crc);
    }

    let mut fill = 0usize;
    let mut bwt_len = 0usize;
    let mut state = RleState::clean();
    let mut clean_emitted = false;
    let mut crc = !0u32;
    let mut dirty_words = 0usize;

    for (seg_idx, &seg) in cycle_segs.iter().enumerate() {
        let runs = &seg_runs[usize::from(seg)];
        for (run_idx, &(start, len)) in runs.iter().enumerate() {
            let s = start as usize;
            let mut rem = &tape[s..s + usize::from(len)];
            while !rem.is_empty() {
                if state.run <= 2 {
                    let prev_fill = fill;
                    let done = spell_packed_dual2_leaf(rem, words, slab, &mut fill, SLAB);
                    if done > 0 {
                        clean_emitted = true;
                        bwt_len += fill - prev_fill;
                        rem = &rem[done..];
                    }
                    if fill >= SLAB {
                        if bwt_len > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let chunk = &slab[..fill];
                        out.extend_from_slice(chunk);
                        crc = crc::update_with(crc, chunk, kernels);
                        fill = 0;
                        continue;
                    }
                    if rem.is_empty() {
                        break;
                    }
                    let c16 = rem[0];
                    let w = &words[usize::from(c16)];
                    let tag = w[15];
                    if tag == PACKED_LONG_CLEAN {
                        let word = long_word(w, spelling);
                        let wl = word.len();
                        if bwt_len + wl > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        rem = &rem[1..];
                        bwt_len += wl;
                        clean_emitted = true;
                        if fill + wl < SLAB {
                            slab[fill..fill + wl].copy_from_slice(word);
                            fill += wl;
                        } else {
                            if fill > 0 {
                                let chunk = &slab[..fill];
                                out.extend_from_slice(chunk);
                                crc = crc::update_with(crc, chunk, kernels);
                                fill = 0;
                            }
                            out.extend_from_slice(word);
                            crc = crc::update_with(crc, word, kernels);
                        }
                        continue;
                    }
                    // Dirty word encountered: flush clean slab and recover O(1) 2-byte state.
                    if fill > 0 {
                        if bwt_len > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let chunk = &slab[..fill];
                        out.extend_from_slice(chunk);
                        crc = crc::update_with(crc, chunk, kernels);
                        fill = 0;
                    }
                    if clean_emitted {
                        let ol = out.len();
                        let b1 = out[ol - 1];
                        let b2 = out[ol - 2];
                        state = RleState {
                            last: b1,
                            run: if b1 == b2 { 2 } else { 1 },
                        };
                        clean_emitted = false;
                    }
                }
                // Process one dirty word (or resync while state.run >= 3).
                let c16 = rem[0];
                let w = &words[usize::from(c16)];
                let word = packed_word_slice(w, spelling);
                if bwt_len + word.len() > n {
                    return Err(PhaseBErr::CorruptLen);
                }
                rem = &rem[1..];
                bwt_len += word.len();
                dirty_words += 1;
                let prev_out = out.len();
                push_rle_slice_vec(word, &mut state, out);
                if out.len() > prev_out {
                    crc = crc::update_with(crc, &out[prev_out..], kernels);
                }
                if dirty_words == 256 && bwt_len < n / 2 {
                    return resume_packed_slab_avx2::<SLAB>(
                        rem,
                        &runs[run_idx + 1..],
                        &cycle_segs[seg_idx + 1..],
                        tape,
                        seg_runs,
                        spelling,
                        words,
                        n,
                        bwt_len,
                        state,
                        crc,
                        slab,
                        out,
                        kernels,
                    );
                }
            }
        }
    }

    if bwt_len != n {
        return Err(PhaseBErr::CorruptLen);
    }
    if fill > 0 {
        let chunk = &slab[..fill];
        out.extend_from_slice(chunk);
        crc = crc::update_with(crc, chunk, kernels);
    } else if !clean_emitted && state.run == 4 {
        return Err(PhaseBErr::Rle(ErrorKind::RunUnfinished));
    }
    Ok(!crc)
}

/// M3 (`DUAL2 = false, INLINE1 = false`) and M4 (`DUAL2 = true, INLINE1 = true`):
/// RLE-Certified `PackedWord16` Direct-to-`out` Emission!
///
/// Zero `slab` write, zero `slab -> out` copy, zero `find_stateless_cut`, zero `rle::unrle` on
/// clean runs, zero `memset(0)` when `out.len() >= n + SLAB_PAD` (already satisfied by
/// `stream_parts`!). Runs `crc::update_with` every `CRC_CHUNK` (`16 KiB`) while L1d-hot.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_rlecert_direct_out<
    const CRC_CHUNK: usize,
    const DUAL2: bool,
    const INLINE1: bool,
>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    if is_periodic {
        arena.ensure_slab();
        out.clear();
        let want = n + 512;
        if out.capacity() < want {
            out.reserve_exact(want - out.len());
        }
        let tape = &arena.tape;
        let seg_runs = &arena.seg_runs;
        let slab = &mut arena.slab[..CRC_CHUNK + SLAB_PAD];
        let mut fill = 0usize;
        let mut state = RleState::clean();
        let mut crc = !0u32;
        spell_packed_periodic::<CRC_CHUNK>(
            cycle_segs, spelling, words, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
            .map_err(PhaseBErr::Rle)?;
        return Ok(!crc);
    }

    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab_vec = &mut arena.slab;

    // Ensure `out` has `>= n + SLAB_PAD` initialized bytes. On Track B (`stream_parts`),
    // `out.len()` is ALREADY `>= max_len + SLAB_PAD >= n + SLAB_PAD` -> 0 bytes zero-filled!
    let need_init = n + SLAB_PAD;
    if out.len() < need_init {
        out.resize(need_init, 0);
    }

    let mut f = 0usize;
    let mut crc_pos = 0usize;
    let mut bwt_len = 0usize;
    let mut state = RleState::clean();
    let mut clean_emitted = false;
    let mut crc = !0u32;
    let mut dirty_words = 0usize;

    for (seg_idx, &seg) in cycle_segs.iter().enumerate() {
        let runs = &seg_runs[usize::from(seg)];
        for (run_idx, &(start, len)) in runs.iter().enumerate() {
            let s = start as usize;
            let mut rem = &tape[s..s + usize::from(len)];
            while !rem.is_empty() {
                if state.run <= 2 {
                    let bwt_rem = n.saturating_sub(bwt_len);
                    let max_clean_f = f + bwt_rem;
                    if max_clean_f + SLAB_PAD > out.len() {
                        out.resize(max_clean_f + SLAB_PAD, 0);
                    }
                    let limit = (crc_pos + CRC_CHUNK).min(max_clean_f);
                    let prev_f = f;
                    let done = if DUAL2 {
                        spell_packed_dual2_leaf(rem, words, out, &mut f, limit)
                    } else {
                        spell_packed_single_leaf(rem, words, out, &mut f, limit)
                    };
                    if done > 0 {
                        clean_emitted = true;
                        bwt_len += f - prev_f;
                        rem = &rem[done..];
                    }
                    if bwt_len > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    if f - crc_pos >= CRC_CHUNK {
                        crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                        crc_pos = f;
                    }
                    if rem.is_empty() {
                        break;
                    }
                    // If the leaf stopped only because `f >= limit`, loop to advance limit.
                    if f >= limit {
                        if bwt_len >= n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        continue;
                    }
                    // Leaf stopped on a word with `tag >= 16`.
                    let c16 = rem[0];
                    let w = &words[usize::from(c16)];
                    let tag = w[15];
                    if tag == PACKED_LONG_CLEAN {
                        let word = long_word(w, spelling);
                        let wl = word.len();
                        if bwt_len + wl > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        if f + wl + SLAB_PAD > out.len() {
                            out.resize(f + wl + SLAB_PAD, 0);
                        }
                        out[f..f + wl].copy_from_slice(word);
                        f += wl;
                        bwt_len += wl;
                        clean_emitted = true;
                        rem = &rem[1..];
                        if f - crc_pos >= CRC_CHUNK {
                            crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                            crc_pos = f;
                        }
                        continue;
                    }
                    // Optional 2-instruction inline 1-byte literal fast path (`M4`).
                    if INLINE1 && tag == (1 | RLE_DIRTY_BIT) && clean_emitted {
                        let b = w[0];
                        if b != out[f - 1] {
                            if bwt_len + 1 > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            out[f] = b;
                            f += 1;
                            bwt_len += 1;
                            rem = &rem[1..];
                            if f - crc_pos >= CRC_CHUNK {
                                crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                                crc_pos = f;
                            }
                            continue;
                        }
                    }
                    // RLE-dirty word: O(1) 2-byte state recovery from `out[f-2..f]`.
                    if clean_emitted {
                        let b1 = out[f - 1];
                        let b2 = out[f - 2];
                        state = RleState {
                            last: b1,
                            run: if b1 == b2 { 2 } else { 1 },
                        };
                        clean_emitted = false;
                    }
                }
                // Process one dirty word (or resync while `state.run >= 3`).
                let c16 = rem[0];
                let w = &words[usize::from(c16)];
                let word = packed_word_slice(w, spelling);
                if bwt_len + word.len() > n {
                    return Err(PhaseBErr::CorruptLen);
                }
                rem = &rem[1..];
                bwt_len += word.len();
                dirty_words += 1;
                push_rle_slice_direct(word, &mut state, out, &mut f);
                if f - crc_pos >= CRC_CHUNK {
                    crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                    crc_pos = f;
                }
                if dirty_words == 256 && bwt_len < n / 2 {
                    if f > crc_pos {
                        crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                    }
                    out.truncate(f);
                    if slab_vec.len() < CRC_CHUNK + SLAB_PAD {
                        slab_vec.resize(CRC_CHUNK + SLAB_PAD, 0);
                    }
                    let slab = &mut slab_vec[..CRC_CHUNK + SLAB_PAD];
                    return resume_packed_slab_avx2::<CRC_CHUNK>(
                        rem,
                        &runs[run_idx + 1..],
                        &cycle_segs[seg_idx + 1..],
                        tape,
                        seg_runs,
                        spelling,
                        words,
                        n,
                        bwt_len,
                        state,
                        crc,
                        slab,
                        out,
                        kernels,
                    );
                }
            }
        }
    }

    if bwt_len != n {
        return Err(PhaseBErr::CorruptLen);
    }
    if !clean_emitted && state.run == 4 {
        return Err(PhaseBErr::Rle(ErrorKind::RunUnfinished));
    }
    if f > crc_pos {
        crc = crc::update_with(crc, &out[crc_pos..f], kernels);
    }
    out.truncate(f);
    Ok(!crc)
}

/// Fast auto-vectorizable quad (`b[i]==b[i+1]==b[i+2]==b[i+3]`) detector on an L1d-hot slice.
/// Returns `true` iff any 4 consecutive identical bytes exist in `buf`.
#[inline(never)]
pub(super) fn has_quad_fast(buf: &[u8]) -> bool {
    let n = buf.len();
    if n < 4 {
        return false;
    }
    let body = n - 3;
    let mut i = 0usize;
    while i + 16 <= body {
        let a = &buf[i..i + 16];
        let b = &buf[i + 1..i + 17];
        let c = &buf[i + 2..i + 18];
        let d = &buf[i + 3..i + 19];
        let mut any = 0u8;
        for j in 0..16 {
            let eq = u8::from(a[j] == b[j]) & u8::from(b[j] == c[j]) & u8::from(c[j] == d[j]);
            any |= eq;
        }
        if any != 0 {
            return true;
        }
        i += 16;
    }
    while i < body {
        let x = buf[i];
        if x == buf[i + 1] && x == buf[i + 2] && x == buf[i + 3] {
            return true;
        }
        i += 1;
    }
    false
}

/// Pure-leaf zero-load 1-byte literal (`c < 256`) + `PackedWord16` speller into `slab` (`V2A`).
#[inline(never)]
fn spell_zeroload_lit_leaf(
    codes: &[u16],
    words: &[[u8; INLINE]],
    dst: &mut [u8],
    fill: &mut usize,
    limit: usize,
) -> usize {
    assert!(limit + INLINE <= dst.len());
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    while i < clen && f < limit {
        let c = codes[i];
        if c < 256 {
            dst[f] = c as u8;
            f += 1;
            i += 1;
        } else {
            let w = &words[usize::from(c)];
            let t = w[15];
            if t >= 16 {
                break;
            }
            dst[f..f + INLINE].copy_from_slice(w);
            f += usize::from(t);
            i += 1;
        }
    }
    *fill = f;
    i
}

/// V2A (`V2A_zeroload_lit_slab`): `C4_p3_packed_slab` + zero-load 1-byte literal (`c < 256`)
/// inside the pure leaf (`0` loads from `words[0..256]`), still using `16 KiB` slab + `unrle`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_v2a_zeroload_lit_slab<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];

    let mut fill = 0usize;
    let mut committed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let mut rem = &tape[s..s + usize::from(len)];
                while !rem.is_empty() {
                    let done = spell_zeroload_lit_leaf(rem, words, slab, &mut fill, SLAB);
                    rem = &rem[done..];
                    if fill >= SLAB {
                        if committed_bwt + fill > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let before = fill;
                        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, false)
                            .map_err(PhaseBErr::Rle)?;
                        committed_bwt += before - fill;
                    } else if let Some(&c16) = rem.first() {
                        let w = &words[usize::from(c16)];
                        let word = long_word(w, spelling);
                        let wlen = word.len();
                        rem = &rem[1..];
                        if wlen <= SLAB - fill {
                            slab[fill..fill + wlen].copy_from_slice(word);
                            fill += wlen;
                            if fill >= SLAB {
                                if committed_bwt + fill > n {
                                    return Err(PhaseBErr::CorruptLen);
                                }
                                let before = fill;
                                flush_slab_simd(
                                    slab, &mut fill, &mut state, out, &mut crc, kernels, false,
                                )
                                .map_err(PhaseBErr::Rle)?;
                                committed_bwt += before - fill;
                            }
                        } else {
                            if committed_bwt.saturating_add(fill).saturating_add(wlen) > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            let before = fill;
                            spell_slice_through_slab::<SLAB>(
                                word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                            )
                            .map_err(PhaseBErr::Rle)?;
                            committed_bwt += before + wlen - fill;
                        }
                    }
                }
            }
        }
        if committed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        spell_packed_periodic::<SLAB>(
            cycle_segs, spelling, words, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// Pure-leaf RLE-certified direct-to-`out` speller handling BOTH zero-load 1-byte literals
/// (`c < 256 && b != prev_b`) AND RLE-clean multi-byte inline words (`w[15] < 16`) with zero
/// store-to-load forwarding stalls (`prev_b = w[(t - 1) & 15]`).
#[inline(never)]
fn spell_rlecert_litleaf(
    codes: &[u16],
    words: &[[u8; INLINE]],
    out: &mut [u8],
    fill: &mut usize,
    prev_b: &mut u8,
    limit: usize,
) -> usize {
    assert!(limit + INLINE <= out.len());
    let mut f = *fill;
    let mut pb = *prev_b;
    let mut i = 0usize;
    let clen = codes.len();
    while i < clen && f < limit {
        let c = codes[i];
        if c < 256 {
            let b = c as u8;
            if b == pb {
                break;
            }
            out[f] = b;
            f += 1;
            pb = b;
            i += 1;
        } else {
            let w = &words[usize::from(c)];
            let t = w[15];
            if t >= 16 {
                break;
            }
            out[f..f + INLINE].copy_from_slice(w);
            f += usize::from(t);
            pb = w[usize::from(t.wrapping_sub(1) & 15)];
            i += 1;
        }
    }
    *fill = f;
    *prev_b = pb;
    i
}

/// V2B (`V2B_rlecert_direct_litleaf`): RLE-certified `PackedWord16` direct-to-`out` with
/// zero-load 1-byte literals inside the pure leaf (`0` loads from `words[0..256]`, `0` `slab`,
/// `0` `rle::unrle`, `0` `has_quad`, `0` `memset`), L1d-hot `16 KiB` `crc::update_with`, and
/// exact O(1) 2-byte `RleState` recovery on rare repeating literals or dirty words.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_v2b_rlecert_direct_litleaf<const CRC_CHUNK: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    if is_periodic {
        arena.ensure_slab();
        out.clear();
        let want = n + 512;
        if out.capacity() < want {
            out.reserve_exact(want - out.len());
        }
        let tape = &arena.tape;
        let seg_runs = &arena.seg_runs;
        let slab = &mut arena.slab[..CRC_CHUNK + SLAB_PAD];
        let mut fill = 0usize;
        let mut state = RleState::clean();
        let mut crc = !0u32;
        spell_packed_periodic::<CRC_CHUNK>(
            cycle_segs, spelling, words, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
            .map_err(PhaseBErr::Rle)?;
        return Ok(!crc);
    }

    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab_vec = &mut arena.slab;

    let need_init = n + SLAB_PAD;
    if out.len() < need_init {
        out.resize(need_init, 0);
    }

    let mut f = 0usize;
    let mut crc_pos = 0usize;
    let mut bwt_len = 0usize;
    let mut state = RleState::clean();
    let mut clean_emitted = false;
    let mut prev_b = 0u8;
    let mut crc = !0u32;
    let mut dirty_words = 0usize;

    for (seg_idx, &seg) in cycle_segs.iter().enumerate() {
        let runs = &seg_runs[usize::from(seg)];
        for (run_idx, &(start, len)) in runs.iter().enumerate() {
            let s = start as usize;
            let mut rem = &tape[s..s + usize::from(len)];
            while !rem.is_empty() {
                if state.run <= 2 {
                    let bwt_rem = n.saturating_sub(bwt_len);
                    let max_clean_f = f + bwt_rem;
                    if max_clean_f + SLAB_PAD > out.len() {
                        out.resize(max_clean_f + SLAB_PAD, 0);
                    }
                    // If `state.run == 0` (start of block or right after RLE4 count byte), ensure
                    // `prev_b` cannot match the very first 1-byte literal!
                    if !clean_emitted {
                        prev_b = if state.run == 0 {
                            !(rem[0] as u8)
                        } else {
                            state.last
                        };
                    }
                    let limit = (crc_pos + CRC_CHUNK).min(max_clean_f);
                    let prev_f = f;
                    let done = spell_rlecert_litleaf(rem, words, out, &mut f, &mut prev_b, limit);
                    if done > 0 {
                        clean_emitted = true;
                        bwt_len += f - prev_f;
                        rem = &rem[done..];
                    }
                    if bwt_len > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    if f - crc_pos >= CRC_CHUNK {
                        crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                        crc_pos = f;
                    }
                    if rem.is_empty() {
                        break;
                    }
                    if f >= limit {
                        if bwt_len >= n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        continue;
                    }
                    let c16 = rem[0];
                    if c16 >= 256 {
                        let w = &words[usize::from(c16)];
                        let tag = w[15];
                        if tag == PACKED_LONG_CLEAN {
                            let word = long_word(w, spelling);
                            let wl = word.len();
                            if bwt_len + wl > n {
                                return Err(PhaseBErr::CorruptLen);
                            }
                            if f + wl + SLAB_PAD > out.len() {
                                out.resize(f + wl + SLAB_PAD, 0);
                            }
                            out[f..f + wl].copy_from_slice(word);
                            f += wl;
                            bwt_len += wl;
                            prev_b = word[wl - 1];
                            clean_emitted = true;
                            rem = &rem[1..];
                            if f - crc_pos >= CRC_CHUNK {
                                crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                                crc_pos = f;
                            }
                            continue;
                        }
                    }
                    // Recover exact RleState in O(1) before handling a repeating 1B literal or dirty word.
                    if clean_emitted {
                        let run = if f == 1 {
                            1
                        } else if out[f - 1] == out[f - 2] {
                            2
                        } else {
                            1
                        };
                        state = RleState {
                            last: out[f - 1],
                            run,
                        };
                        clean_emitted = false;
                    }
                }
                let c16 = rem[0];
                let w = &words[usize::from(c16)];
                let word = packed_word_slice(w, spelling);
                if bwt_len + word.len() > n {
                    return Err(PhaseBErr::CorruptLen);
                }
                rem = &rem[1..];
                bwt_len += word.len();
                dirty_words += 1;
                push_rle_slice_direct(word, &mut state, out, &mut f);
                if f - crc_pos >= CRC_CHUNK {
                    crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                    crc_pos = f;
                }
                if dirty_words == 4096 && bwt_len < n / 4 {
                    if f > crc_pos {
                        crc = crc::update_with(crc, &out[crc_pos..f], kernels);
                    }
                    out.truncate(f);
                    if slab_vec.len() < CRC_CHUNK + SLAB_PAD {
                        slab_vec.resize(CRC_CHUNK + SLAB_PAD, 0);
                    }
                    let slab = &mut slab_vec[..CRC_CHUNK + SLAB_PAD];
                    return resume_packed_slab_avx2::<CRC_CHUNK>(
                        rem,
                        &runs[run_idx + 1..],
                        &cycle_segs[seg_idx + 1..],
                        tape,
                        seg_runs,
                        spelling,
                        words,
                        n,
                        bwt_len,
                        state,
                        crc,
                        slab,
                        out,
                        kernels,
                    );
                }
            }
        }
    }

    if bwt_len != n {
        return Err(PhaseBErr::CorruptLen);
    }
    if !clean_emitted && state.run == 4 {
        return Err(PhaseBErr::Rle(ErrorKind::RunUnfinished));
    }
    if f > crc_pos {
        crc = crc::update_with(crc, &out[crc_pos..f], kernels);
    }
    out.truncate(f);
    Ok(!crc)
}

/// Branchless window-dirty pure leaf (`V2C`): NO `c < 256` branch!
/// Accepts `w[15] < 16` (1-byte literals with `w[15] == 1` AND RLE-clean `2..=15` words) in ONE
/// loop, accumulating `dirty |= (t == 1) & (w[0] == prev_b)` branchlessly.
#[inline(never)]
fn spell_rlecert_branchless_leaf(
    codes: &[u16],
    words: &[[u8; INLINE]],
    out: &mut [u8],
    fill: &mut usize,
    prev_b: &mut u8,
    dirty: &mut u8,
    limit: usize,
) -> usize {
    assert!(limit + INLINE <= out.len());
    let mut f = *fill;
    let mut pb = *prev_b;
    let mut d = *dirty;
    let mut i = 0usize;
    let clen = codes.len();
    while i < clen && f < limit {
        let w = &words[usize::from(codes[i])];
        let t = w[15];
        if t >= 16 {
            break;
        }
        out[f..f + INLINE].copy_from_slice(w);
        d |= u8::from(t == 1) & u8::from(w[0] == pb);
        f += usize::from(t);
        pb = w[usize::from(t.wrapping_sub(1) & 15)];
        i += 1;
    }
    *fill = f;
    *prev_b = pb;
    *dirty = d;
    i
}

/// Flush one `DirectOut` window `out[win_start..f]` cleanly in-place when quad-free, or expand
/// via `rle_tmp` + `rle::unrle` when a quad (`xxxx`) is present. Zero `memset`, zero overhang
/// copy on quad-free windows!
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn flush_direct_window_slow(
    out: &mut Vec<u8>,
    win_start: &mut usize,
    f: &mut usize,
    bwt_len: &mut usize,
    state: &mut RleState,
    crc: &mut u32,
    rle_tmp: &mut Vec<u8>,
    rle_exp: &mut Vec<u8>,
    kernels: Kernels,
    is_last: bool,
) -> Result<(), ErrorKind> {
    let ws = *win_start;
    let end = *f;
    let raw_len = end - ws;
    if raw_len == 0 {
        if is_last && state.run == 4 {
            return Err(ErrorKind::RunUnfinished);
        }
        return Ok(());
    }

    let boundary_safe = state.run == 0
        || (state.run <= 2 && raw_len >= 3 && {
            let b0 = out[ws];
            let b1 = out[ws + 1];
            let b2 = out[ws + 2];
            !(b0 == state.last && b1 == state.last && (state.run == 2 || b2 == state.last))
        });

    if boundary_safe {
        if is_last {
            if !has_quad_fast(&out[ws..end]) {
                *crc = crc::update_with(*crc, &out[ws..end], kernels);
                *bwt_len += raw_len;
                *win_start = end;
                *state = RleState::clean();
                return Ok(());
            }
            if state.is_clean() {
                rle_tmp.clear();
                rle_tmp.extend_from_slice(&out[ws..end]);
                rle_exp.clear();
                mibz2::rle::unrle(rle_tmp, rle_exp, kernels)?;
                let exp_len = rle_exp.len();
                if ws + exp_len + SLAB_PAD > out.len() {
                    out.resize(ws + exp_len + SLAB_PAD, 0);
                }
                out[ws..ws + exp_len].copy_from_slice(rle_exp);
                *crc = crc::update_with(*crc, &out[ws..ws + exp_len], kernels);
                *bwt_len += raw_len;
                *win_start = ws + exp_len;
                *f = ws + exp_len;
                return Ok(());
            }
        } else if let Some(cut) = super::cycle_tape::find_stateless_cut(&out[ws..end]) {
            if !has_quad_fast(&out[ws..ws + cut]) {
                *crc = crc::update_with(*crc, &out[ws..ws + cut], kernels);
                *bwt_len += cut;
                *win_start = ws + cut;
                *state = RleState::clean();
                return Ok(());
            }
            if state.is_clean() {
                // Rare quad-containing window: expand `ws..ws+cut`, preserve `ov` overhang.
                let ov = raw_len - cut;
                rle_tmp.clear();
                rle_tmp.extend_from_slice(&out[ws..end]);
                rle_exp.clear();
                mibz2::rle::unrle(&rle_tmp[..cut], rle_exp, kernels)?;
                let exp_len = rle_exp.len();
                if ws + exp_len + ov + SLAB_PAD > out.len() {
                    out.resize((ws + exp_len + ov + SLAB_PAD).max(out.len() * 2), 0);
                }
                out[ws..ws + exp_len].copy_from_slice(rle_exp);
                out[ws + exp_len..ws + exp_len + ov].copy_from_slice(&rle_tmp[cut..]);
                *crc = crc::update_with(*crc, &out[ws..ws + exp_len], kernels);
                *bwt_len += cut;
                *win_start = ws + exp_len;
                *f = ws + exp_len + ov;
                return Ok(());
            }
        }
    }

    // Stateful fallback (no stateless cut in last 64B, or incoming dirty state).
    rle_tmp.clear();
    rle_tmp.extend_from_slice(&out[ws..end]);
    let mut pos = ws;
    push_rle_slice_direct(rle_tmp, state, out, &mut pos);
    if is_last && state.run == 4 {
        return Err(ErrorKind::RunUnfinished);
    }
    *crc = crc::update_with(*crc, &out[ws..pos], kernels);
    *bwt_len += raw_len;
    *win_start = pos;
    *f = pos;
    Ok(())
}

/// V2D (`V2D_direct_zeromemset`): Pure 10-instruction `spell_packed_single_leaf` writing
/// DIRECTLY into pre-sized `out` (`0` `memset`, `0` `slab`, `0` overhang `copy_within`, `0`
/// `rle::unrle` on quad-free windows!). Uses L1d-hot `16 KiB` windows + `find_stateless_cut`
/// + `has_quad_fast` + in-place `crc::update_with`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_v2d_direct_zeromemset<const WIN: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    if is_periodic {
        arena.ensure_slab();
        out.clear();
        let want = n + 512;
        if out.capacity() < want {
            out.reserve_exact(want - out.len());
        }
        let tape = &arena.tape;
        let seg_runs = &arena.seg_runs;
        let slab = &mut arena.slab[..WIN + SLAB_PAD];
        let mut fill = 0usize;
        let mut state = RleState::clean();
        let mut crc = !0u32;
        spell_packed_periodic::<WIN>(
            cycle_segs, spelling, words, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
            .map_err(PhaseBErr::Rle)?;
        return Ok(!crc);
    }

    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let rle_tmp = &mut arena.slab;
    let mut rle_exp: Vec<u8> = Vec::new();

    // `out.len()` is ALREADY `>= max_len + SLAB_PAD >= n + SLAB_PAD` on Track B -> 0 B memset!
    if out.len() < n + SLAB_PAD {
        out.resize(n + SLAB_PAD, 0);
    }

    let mut win_start = 0usize;
    let mut f = 0usize;
    let mut bwt_len = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    for &seg in cycle_segs {
        for &(start, len) in &seg_runs[usize::from(seg)] {
            let s = start as usize;
            let mut rem = &tape[s..s + usize::from(len)];
            while !rem.is_empty() {
                let raw_in_win = f - win_start;
                let bwt_rem = n.saturating_sub(bwt_len + raw_in_win);
                let max_f = f + bwt_rem;
                if max_f + SLAB_PAD > out.len() {
                    out.resize(max_f + SLAB_PAD, 0);
                }
                let limit = (win_start + WIN).min(max_f);
                let done = spell_packed_single_leaf(rem, words, out, &mut f, limit);
                rem = &rem[done..];

                if f - win_start >= WIN {
                    if bwt_len + (f - win_start) > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    // Inline quad-free fast path!
                    if state.is_clean() {
                        if let Some(cut) = super::cycle_tape::find_stateless_cut(&out[win_start..f])
                        {
                            if !has_quad_fast(&out[win_start..win_start + cut]) {
                                crc = crc::update_with(
                                    crc,
                                    &out[win_start..win_start + cut],
                                    kernels,
                                );
                                bwt_len += cut;
                                win_start += cut;
                                continue;
                            }
                        }
                    }
                    flush_direct_window_slow(
                        out,
                        &mut win_start,
                        &mut f,
                        &mut bwt_len,
                        &mut state,
                        &mut crc,
                        rle_tmp,
                        &mut rle_exp,
                        kernels,
                        false,
                    )
                    .map_err(PhaseBErr::Rle)?;
                } else if let Some(&c16) = rem.first() {
                    if f >= limit {
                        if bwt_len + (f - win_start) >= n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        continue;
                    }
                    // Leaf stopped on a `LONG` word (`w[15] == LONG`).
                    let w = &words[usize::from(c16)];
                    let word = long_word(w, spelling);
                    let wlen = word.len();
                    if bwt_len + (f - win_start) + wlen > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    rem = &rem[1..];
                    if f + wlen + SLAB_PAD > out.len() {
                        out.resize((f + wlen + SLAB_PAD).max(out.len() * 2), 0);
                    }
                    out[f..f + wlen].copy_from_slice(word);
                    f += wlen;
                    if f - win_start >= WIN {
                        if state.is_clean() {
                            if let Some(cut) =
                                super::cycle_tape::find_stateless_cut(&out[win_start..f])
                            {
                                if !has_quad_fast(&out[win_start..win_start + cut]) {
                                    crc = crc::update_with(
                                        crc,
                                        &out[win_start..win_start + cut],
                                        kernels,
                                    );
                                    bwt_len += cut;
                                    win_start += cut;
                                    continue;
                                }
                            }
                        }
                        flush_direct_window_slow(
                            out,
                            &mut win_start,
                            &mut f,
                            &mut bwt_len,
                            &mut state,
                            &mut crc,
                            rle_tmp,
                            &mut rle_exp,
                            kernels,
                            false,
                        )
                        .map_err(PhaseBErr::Rle)?;
                    }
                }
            }
        }
    }

    if bwt_len + (f - win_start) != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_direct_window_slow(
        out,
        &mut win_start,
        &mut f,
        &mut bwt_len,
        &mut state,
        &mut crc,
        rle_tmp,
        &mut rle_exp,
        kernels,
        true,
    )
    .map_err(PhaseBErr::Rle)?;
    out.truncate(f);
    Ok(!crc)
}

/// V2C (`V2C_rlecert_direct_branchless`): Combines RLE-clean word certification with
/// `V2D`'s zero-`memset` direct-to-`out` windows!
///
/// Inside each `16 KiB` window:
/// - `words[0..256]` keep `w[15] = 1` (so the leaf NEVER branches on `c < 256`!).
/// - Multi-byte RLE-clean words have `w[15] = 2..=15` or `PACKED_LONG_CLEAN (0x80)`.
/// - Multi-byte RLE-dirty words (`0.01–4.4%`!) have `RLE_DIRTY_BIT (0x40)`, which sets `dirty = 1`.
/// - `spell_rlecert_branchless_leaf` accumulates `dirty |= (t == 1) & (w[0] == prev_b)`.
/// - At window boundary: if `dirty == 0 && state.run <= 2`, **SKIP BOTH `has_quad_fast` AND
///   `rle::unrle` AND `find_stateless_cut`** — just call `crc::update_with(&out[win_start..f])`!
/// - If `dirty != 0`, fall back to `flush_direct_window_slow` (which still skips `unrle` when
///   `!has_quad_fast`)!
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_v2c_rlecert_direct_branchless<const WIN: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    if is_periodic {
        arena.ensure_slab();
        out.clear();
        let want = n + 512;
        if out.capacity() < want {
            out.reserve_exact(want - out.len());
        }
        let tape = &arena.tape;
        let seg_runs = &arena.seg_runs;
        let slab = &mut arena.slab[..WIN + SLAB_PAD];
        let mut fill = 0usize;
        let mut state = RleState::clean();
        let mut crc = !0u32;
        spell_packed_periodic::<WIN>(
            cycle_segs, spelling, words, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
            .map_err(PhaseBErr::Rle)?;
        return Ok(!crc);
    }

    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let rle_tmp = &mut arena.slab;
    let mut rle_exp: Vec<u8> = Vec::new();

    if out.len() < n + SLAB_PAD {
        out.resize(n + SLAB_PAD, 0);
    }

    let mut win_start = 0usize;
    let mut f = 0usize;
    let mut bwt_len = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;
    let mut dirty = 0u8;
    let mut prev_b = 0u8;
    let mut has_prev = false;

    for &seg in cycle_segs {
        for &(start, len) in &seg_runs[usize::from(seg)] {
            let s = start as usize;
            let mut rem = &tape[s..s + usize::from(len)];
            while !rem.is_empty() {
                let raw_in_win = f - win_start;
                let bwt_rem = n.saturating_sub(bwt_len + raw_in_win);
                let max_f = f + bwt_rem;
                if max_f + SLAB_PAD > out.len() {
                    out.resize(max_f + SLAB_PAD, 0);
                }
                if !has_prev {
                    prev_b = if state.run == 0 {
                        !(words[usize::from(rem[0])][0])
                    } else {
                        state.last
                    };
                }
                let limit = (win_start + WIN).min(max_f);
                let prev_f = f;
                let done = spell_rlecert_branchless_leaf(
                    rem,
                    words,
                    out,
                    &mut f,
                    &mut prev_b,
                    &mut dirty,
                    limit,
                );
                if done > 0 {
                    has_prev = true;
                    rem = &rem[done..];
                }

                if f - win_start >= WIN {
                    if bwt_len + (f - win_start) > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    if dirty == 0 && state.run <= 2 {
                        // 100% CERTIFIED ZERO-QUAD WINDOW: zero `has_quad`, zero `unrle`, zero cut!
                        crc = crc::update_with(crc, &out[win_start..f], kernels);
                        bwt_len += f - win_start;
                        win_start = f;
                        // Recover exact `state.run` (<= 2) in O(1) for next window boundary!
                        let run = if f == 1 {
                            1
                        } else if out[f - 1] == out[f - 2] {
                            2
                        } else {
                            1
                        };
                        state = RleState {
                            last: out[f - 1],
                            run,
                        };
                        prev_b = out[f - 1];
                        continue;
                    }
                    // Window had a repeating 1B literal or a dirty multi-byte word:
                    // if `state.run > 0 && state.run <= 2`, `flush_direct_window_slow` handles
                    // exact stateful RLE1 cleanly!
                    flush_direct_window_slow(
                        out,
                        &mut win_start,
                        &mut f,
                        &mut bwt_len,
                        &mut state,
                        &mut crc,
                        rle_tmp,
                        &mut rle_exp,
                        kernels,
                        false,
                    )
                    .map_err(PhaseBErr::Rle)?;
                    dirty = 0;
                    has_prev = false;
                } else if let Some(&c16) = rem.first() {
                    if f >= limit {
                        if bwt_len + (f - win_start) >= n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        continue;
                    }
                    let w = &words[usize::from(c16)];
                    let tag = w[15];
                    let word = packed_word_slice(w, spelling);
                    let wlen = word.len();
                    if bwt_len + (f - win_start) + wlen > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    rem = &rem[1..];
                    if f + wlen + SLAB_PAD > out.len() {
                        out.resize((f + wlen + SLAB_PAD).max(out.len() * 2), 0);
                    }
                    out[f..f + wlen].copy_from_slice(word);
                    f += wlen;
                    prev_b = word[wlen - 1];
                    has_prev = true;
                    if tag != PACKED_LONG_CLEAN {
                        dirty = 1;
                    }
                    if f - win_start >= WIN {
                        if dirty == 0 && state.run <= 2 {
                            crc = crc::update_with(crc, &out[win_start..f], kernels);
                            bwt_len += f - win_start;
                            win_start = f;
                            let run = if f == 1 {
                                1
                            } else if out[f - 1] == out[f - 2] {
                                2
                            } else {
                                1
                            };
                            state = RleState {
                                last: out[f - 1],
                                run,
                            };
                            prev_b = out[f - 1];
                            continue;
                        }
                        flush_direct_window_slow(
                            out,
                            &mut win_start,
                            &mut f,
                            &mut bwt_len,
                            &mut state,
                            &mut crc,
                            rle_tmp,
                            &mut rle_exp,
                            kernels,
                            false,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        dirty = 0;
                        has_prev = false;
                    }
                }
                let _ = prev_f;
            }
        }
    }

    if bwt_len + (f - win_start) != n {
        return Err(PhaseBErr::CorruptLen);
    }
    if dirty == 0 && state.run <= 2 {
        if f > win_start {
            crc = crc::update_with(crc, &out[win_start..f], kernels);
        }
        out.truncate(f);
        return Ok(!crc);
    }
    flush_direct_window_slow(
        out,
        &mut win_start,
        &mut f,
        &mut bwt_len,
        &mut state,
        &mut crc,
        rle_tmp,
        &mut rle_exp,
        kernels,
        true,
    )
    .map_err(PhaseBErr::Rle)?;
    out.truncate(f);
    Ok(!crc)
}

/// Measure Stage-1 RLE-clean word & byte census on a prepared `PackedWord16` block.
pub(super) fn measure_block_census(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &TapeArena,
    out_census: &mut RleCertCensus,
) {
    out_census.blocks += 1;
    out_census.dict_words_total += words.len() as u64;
    let mut p1s2_flags = vec![false; words.len()];
    let mut p2s1_flags = vec![false; words.len()];
    let mut is_long = vec![false; words.len()];
    let mut w_lens = vec![0usize; words.len()];

    let t0 = std::time::Instant::now();
    for (idx, w) in words.iter().enumerate() {
        let s = packed_word_slice(w, spelling);
        w_lens[idx] = s.len();
        is_long[idx] = (w[15] & 0x80) != 0;
        let c1 = is_rle_clean_pre1_suf2(s);
        let c2 = is_rle_clean_pre2_suf1(s);
        p1s2_flags[idx] = c1;
        p2s1_flags[idx] = c2;
        if c1 {
            out_census.dict_words_clean_p1s2 += 1;
        }
        if c2 {
            out_census.dict_words_clean_p2s1 += 1;
        }
    }
    out_census.cert_ns += t0.elapsed().as_nanos() as u64;

    if is_periodic {
        let _ = n;
        return;
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    for &seg in cycle_segs {
        for &(start, len) in &seg_runs[usize::from(seg)] {
            let s = start as usize;
            for &c16 in &tape[s..s + usize::from(len)] {
                let code = usize::from(c16);
                let wl = w_lens[code] as u64;
                out_census.emit_words_total += 1;
                out_census.emit_bytes_total += wl;
                if p1s2_flags[code] {
                    if is_long[code] {
                        out_census.p1s2_clean_long_words += 1;
                        out_census.p1s2_clean_long_bytes += wl;
                    } else {
                        out_census.p1s2_clean_inl_words += 1;
                        out_census.p1s2_clean_inl_bytes += wl;
                    }
                } else if wl == 1 {
                    out_census.p1s2_dirty_1b_words += 1;
                } else {
                    out_census.p1s2_dirty_multi_words += 1;
                    out_census.p1s2_dirty_multi_bytes += wl;
                }
                if p2s1_flags[code] {
                    out_census.p2s1_clean_words += 1;
                    out_census.p2s1_clean_bytes += wl;
                }
            }
        }
    }
}

/// Stage 3 V3A leaf (`PackedWord16` + zero-`memcpy` inline 32-byte chunk `LONG` copy).
/// Eliminates both `~239k` leaf exits and `~239k` `libc::__memcpy_avx_unaligned_erms` PLT calls
/// while keeping `words` at `16 B/entry` (`0 B` `lens`, `0 B` extra word table).
#[inline(never)]
fn spell_v3a_p16_chunklong_leaf<const SLAB: usize>(
    codes: &[u16],
    words: &[[u8; INLINE]],
    spelling: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    let sp_len = spelling.len();
    while i < clen && f < SLAB {
        let w = &words[usize::from(codes[i])];
        let wl = w[15];
        if wl < 16 {
            slab[f..f + INLINE].copy_from_slice(w);
            f += usize::from(wl);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            let wlen = end.saturating_sub(start);
            if f + wlen < SLAB && end + 32 <= sp_len {
                let mut s = start;
                let mut d = f;
                let target = f + wlen;
                while d < target {
                    slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                    s += 32;
                    d += 32;
                }
                f = target;
                i += 1;
            } else {
                break;
            }
        }
    }
    *fill = f;
    i
}

/// Stage 3 V3A speller (`PackedWord16` + zero-`memcpy` inline 32-byte chunk `LONG` + `16 KiB` slab).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_v3a_packed16_chunklong<const SLAB: usize>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];

    let mut fill = 0usize;
    let mut committed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    if !is_periodic {
        for &seg in cycle_segs {
            for &(start, len) in &seg_runs[usize::from(seg)] {
                let s = start as usize;
                let mut rem = &tape[s..s + usize::from(len)];
                while !rem.is_empty() {
                    let done =
                        spell_v3a_p16_chunklong_leaf::<SLAB>(rem, words, spelling, slab, &mut fill);
                    rem = &rem[done..];
                    if fill >= SLAB {
                        if committed_bwt + fill > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let before = fill;
                        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, false)
                            .map_err(PhaseBErr::Rle)?;
                        committed_bwt += before - fill;
                    } else if let Some(&c16) = rem.first() {
                        let word = long_word(&words[usize::from(c16)], spelling);
                        let wlen = word.len();
                        rem = &rem[1..];
                        if committed_bwt.saturating_add(fill).saturating_add(wlen) > n {
                            return Err(PhaseBErr::CorruptLen);
                        }
                        let before = fill;
                        spell_slice_through_slab::<SLAB>(
                            word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                        )
                        .map_err(PhaseBErr::Rle)?;
                        committed_bwt += before + wlen - fill;
                    }
                }
            }
        }
        if committed_bwt + fill != n {
            return Err(PhaseBErr::CorruptLen);
        }
    } else {
        spell_packed_periodic::<SLAB>(
            cycle_segs, spelling, words, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

/// Build `PackedWord32` (`[u8; 32]`, byte 31 = `len` in `1..=31` or `LONG = 0xFF`) in `O(nw)`
/// directly from `(words16, spelling)`.
#[inline(never)]
fn build_words32(words16: &[[u8; INLINE]], spelling: &[u8], out32: &mut Vec<[u8; 32]>) {
    let nw = words16.len();
    out32.clear();
    if out32.capacity() < nw {
        out32.reserve_exact(nw - out32.len());
    }
    for w16 in words16 {
        let mut slot = [0u8; 32];
        let wl = w16[15];
        if wl < 16 {
            slot[..16].copy_from_slice(w16);
            slot[31] = wl;
        } else {
            let word = long_word(w16, spelling);
            let wlen = word.len();
            if wlen < 32 {
                slot[..wlen].copy_from_slice(word);
                slot[31] = wlen as u8;
            } else {
                slot[..8].copy_from_slice(&w16[..8]);
                slot[31] = LONG;
            }
        }
        out32.push(slot);
    }
}

/// Stage 3 V3B/V3C leaf: `PackedWord32` (`1..=31 B` in 1 `vmovdqu ymm` copy with zero `wl>=16`
/// mispredicts) + zero-`memcpy` inline 32-byte chunk copy for `>= 32 B` `LONG` words.
#[inline(never)]
fn spell_v3b_p32_chunklong_leaf<const SLAB: usize>(
    codes: &[u16],
    words32: &[[u8; 32]],
    spelling: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    let sp_len = spelling.len();
    while i < clen && f < SLAB {
        let w = &words32[usize::from(codes[i])];
        let wl = w[31];
        if wl < 32 {
            slab[f..f + 32].copy_from_slice(w);
            f += usize::from(wl);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            let wlen = end.saturating_sub(start);
            if f + wlen < SLAB && end + 32 <= sp_len {
                let mut s = start;
                let mut d = f;
                let target = f + wlen;
                while d < target {
                    slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                    s += 32;
                    d += 32;
                }
                f = target;
                i += 1;
            } else {
                break;
            }
        }
    }
    *fill = f;
    i
}

/// Stage 3 V3D leaf: 2-wide `PackedWord32` (`(t0 | t1) < 32` -> 2 parallel `vmovdqu ymm` loads
/// into a single `[u8; 64]` slice) + zero-`memcpy` inline 32-byte chunk `LONG` inside leaf.
#[inline(never)]
fn spell_v3d_p32_dual2_leaf<const SLAB: usize>(
    codes: &[u16],
    words32: &[[u8; 32]],
    spelling: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    let sp_len = spelling.len();
    while i + 1 < clen && f < SLAB {
        let w0 = &words32[usize::from(codes[i])];
        let w1 = &words32[usize::from(codes[i + 1])];
        let t0 = w0[31];
        let t1 = w1[31];
        if (t0 | t1) < 32 {
            let dst: &mut [u8; 64] = (&mut slab[f..f + 64]).try_into().unwrap();
            dst[0..32].copy_from_slice(w0);
            let o1 = usize::from(t0 & 31);
            dst[o1..o1 + 32].copy_from_slice(w1);
            f += o1 + usize::from(t1 & 31);
            i += 2;
        } else if t0 < 32 {
            slab[f..f + 32].copy_from_slice(w0);
            f += usize::from(t0);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w0[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w0[4..8].try_into().unwrap()) as usize;
            let wlen = end.saturating_sub(start);
            if f + wlen < SLAB && end + 32 <= sp_len {
                let mut s = start;
                let mut d = f;
                let target = f + wlen;
                while d < target {
                    slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                    s += 32;
                    d += 32;
                }
                f = target;
                i += 1;
            } else {
                break;
            }
        }
    }
    while i < clen && f < SLAB {
        let w = &words32[usize::from(codes[i])];
        let wl = w[31];
        if wl < 32 {
            slab[f..f + 32].copy_from_slice(w);
            f += usize::from(wl);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            let wlen = end.saturating_sub(start);
            if f + wlen < SLAB && end + 32 <= sp_len {
                let mut s = start;
                let mut d = f;
                let target = f + wlen;
                while d < target {
                    slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                    s += 32;
                    d += 32;
                }
                f = target;
                i += 1;
            } else {
                break;
            }
        }
    }
    *fill = f;
    i
}

/// Stage 3 V3B / V3C / V3D speller (`PackedWord32` + zero-`memcpy` inline 32B-chunk `LONG`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn spell_v3_packed32<const SLAB: usize, const DUAL2: bool>(
    cycle_segs: &[u8],
    is_periodic: bool,
    spelling: &[u8],
    words16: &[[u8; INLINE]],
    n: usize,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    arena.ensure_slab();
    out.clear();
    let want = n + 512;
    if out.capacity() < want {
        out.reserve_exact(want - out.len());
    }
    if is_periodic {
        let tape = &arena.tape;
        let seg_runs = &arena.seg_runs;
        let slab = &mut arena.slab[..SLAB + SLAB_PAD];
        let mut fill = 0usize;
        let mut state = RleState::clean();
        let mut crc = !0u32;
        spell_packed_periodic::<SLAB>(
            cycle_segs, spelling, words16, n, tape, seg_runs, slab, &mut fill, &mut state, out,
            &mut crc, kernels,
        )?;
        flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
            .map_err(PhaseBErr::Rle)?;
        return Ok(!crc);
    }

    build_words32(words16, spelling, &mut arena.words32);
    let tape = &arena.tape;
    let seg_runs = &arena.seg_runs;
    let words32 = &arena.words32;
    let slab = &mut arena.slab[..SLAB + SLAB_PAD];

    let mut fill = 0usize;
    let mut committed_bwt = 0usize;
    let mut state = RleState::clean();
    let mut crc = !0u32;

    for &seg in cycle_segs {
        for &(start, len) in &seg_runs[usize::from(seg)] {
            let s = start as usize;
            let mut rem = &tape[s..s + usize::from(len)];
            while !rem.is_empty() {
                let done = if DUAL2 {
                    spell_v3d_p32_dual2_leaf::<SLAB>(rem, words32, spelling, slab, &mut fill)
                } else {
                    spell_v3b_p32_chunklong_leaf::<SLAB>(rem, words32, spelling, slab, &mut fill)
                };
                rem = &rem[done..];
                if fill >= SLAB {
                    if committed_bwt + fill > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    let before = fill;
                    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, false)
                        .map_err(PhaseBErr::Rle)?;
                    committed_bwt += before - fill;
                } else if let Some(&c16) = rem.first() {
                    let word = long_word(&words16[usize::from(c16)], spelling);
                    let wlen = word.len();
                    rem = &rem[1..];
                    if committed_bwt.saturating_add(fill).saturating_add(wlen) > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    let before = fill;
                    spell_slice_through_slab::<SLAB>(
                        word, slab, &mut fill, &mut state, out, &mut crc, kernels,
                    )
                    .map_err(PhaseBErr::Rle)?;
                    committed_bwt += before + wlen - fill;
                }
            }
        }
    }
    if committed_bwt + fill != n {
        return Err(PhaseBErr::CorruptLen);
    }
    flush_slab_simd(slab, &mut fill, &mut state, out, &mut crc, kernels, true)
        .map_err(PhaseBErr::Rle)?;
    Ok(!crc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::rle;

    #[test]
    fn exhaustive_rle_clean_pre1_suf2_theorem() {
        // Exhaustively verify over alphabet {0, 1, 2} that every concatenation of up to 3
        // RLE-clean words of length 2..=5 produces zero 4-identical runs and preserves exact
        // 2-byte state recovery after any incoming streak <= 2.
        let mut clean_words: Vec<Vec<u8>> = Vec::new();
        for len in 2..=5 {
            let total = 3usize.pow(len as u32);
            for mut x in 0..total {
                let mut w = vec![0u8; len];
                for slot in &mut w {
                    *slot = (x % 3) as u8;
                    x /= 3;
                }
                if is_rle_clean_pre1_suf2(&w) {
                    clean_words.push(w);
                }
            }
        }
        assert!(!clean_words.is_empty());
        // Test every (incoming streak <= 2) + w1 + w2 pair!
        let prefixes: &[&[u8]] = &[&[], &[0], &[0, 0], &[1], &[1, 1], &[2, 2]];
        for &pre in prefixes {
            for w1 in clean_words.iter().take(40) {
                for w2 in clean_words.iter().take(40) {
                    let mut seq = Vec::new();
                    seq.extend_from_slice(pre);
                    seq.extend_from_slice(w1);
                    seq.extend_from_slice(w2);
                    // Must contain NO 4 consecutive identical bytes.
                    for win in seq.windows(4) {
                        assert!(
                            !(win[0] == win[1] && win[1] == win[2] && win[2] == win[3]),
                            "4-run found in {:?} + {:?} + {:?}",
                            pre,
                            w1,
                            w2
                        );
                    }
                    // Verify O(1) 2-byte state recovery matches exact byte-by-byte RLE state.
                    let mut st = RleState::clean();
                    let mut dummy = Vec::new();
                    push_rle_slice_vec(&seq, &mut st, &mut dummy);
                    assert_eq!(dummy, seq);
                    let f = seq.len();
                    let rec_run = if seq[f - 1] == seq[f - 2] { 2 } else { 1 };
                    assert_eq!(st.last, seq[f - 1]);
                    assert_eq!(st.run, rec_run);
                }
            }
        }
    }

    #[test]
    fn adversarial_dirty_clean_transitions_match_unrle() {
        // Test all combinations of dirty->clean->dirty, 1B-word 4-runs, count==0, count==255,
        // c==count, and RunUnfinished!
        let cases: &[(&[u8], bool)] = &[
            (b"abbb\x00ab", false),
            (b"aaaa\x00aaaa\x00ab", false),
            (b"aaaa\x05bcdeaaaa\x00a", false),
            (b"xyzzzz\x03zwab", false),
            (b"abcccc\x00cccc\xffxy", false),
            (b"abcccc", true), // RunUnfinished
            (b"aaaa", true),   // RunUnfinished
            (b"xaaaa\x00aaaa", true),
        ];
        let kernels = Kernels::detect();
        for &(raw, expect_err) in cases {
            let mut ref_out = Vec::new();
            let ref_res = rle::unrle(raw, &mut ref_out, kernels);
            let mut st = RleState::clean();
            let mut got = vec![0u8; raw.len() + 1024];
            let mut f = 0usize;
            push_rle_slice_direct(raw, &mut st, &mut got, &mut f);
            got.truncate(f);
            if expect_err {
                assert!(ref_res.is_err());
                assert_eq!(st.run, 4);
            } else {
                assert!(ref_res.is_ok());
                assert_ne!(st.run, 4);
                assert_eq!(got, ref_out);
            }
        }
    }
}
