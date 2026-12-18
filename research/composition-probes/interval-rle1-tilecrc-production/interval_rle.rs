//! Production-quality Interval-Certified Pre-Tour RLE1 Discovery
//! (`J(a,1) -> J(a,2) -> J(a,3)` single-hop chain + Seal-Time SWAR-u128 Word Certificates +
//! Wire-Time L1-Hot `J(a,1)` Exclusion) for `OpenCells` (`out-scratch-flat`).
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`), zero thread-local state, zero globals,
//! zero extra RSS (reusable per-worker vectors of a few KiB).
#![forbid(unsafe_code)]

use super::{long_slot, long_word, Kernel, INLINE, LONG};
use crate::Kernels;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Hit {
    pub(crate) row: u32,
    pub(crate) j: u32,
    pub(crate) letter: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AaBand {
    pub(crate) dst: u32,
    pub(crate) span: u32,
    pub(crate) y_first: u32,
    pub(crate) y_last: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SuffixBand {
    pub(crate) dst: u32,
    pub(crate) span: u32,
    pub(crate) a: u8,
    pub(crate) max_j: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct InteriorBand {
    pub(crate) dst: u32,
    pub(crate) span: u32,
    pub(crate) code: u32,
}

/// Per-`Kernel` reusable metadata populated during OSF endpoint formation, sealing,
/// and forward wiring.
pub(crate) struct RleMeta {
    pub(crate) valid: bool,
    pub(crate) raw_mass: usize,
    pub(crate) ret_start: [u32; 257],
    pub(crate) aa_band_starts: [u32; 257],
    pub(crate) aa_bands: Vec<AaBand>,
    pub(crate) suffix_bands: Vec<SuffixBand>,
    pub(crate) interior_bands: Vec<InteriorBand>,
    pub(crate) hits: Vec<Hit>,
    pub(crate) revert: Vec<(usize, u32)>,
    pub(crate) edit_buf: Vec<u8>,
}

impl Default for RleMeta {
    fn default() -> Self {
        Self {
            valid: false,
            raw_mass: 0,
            ret_start: [0; 257],
            aa_band_starts: [0; 257],
            aa_bands: Vec::new(),
            suffix_bands: Vec::new(),
            interior_bands: Vec::new(),
            hits: Vec::new(),
            revert: Vec::new(),
            edit_buf: Vec::new(),
        }
    }
}

impl RleMeta {
    #[inline]
    pub(crate) fn reset(&mut self) {
        self.valid = false;
        self.raw_mass = 0;
        self.aa_bands.clear();
        self.suffix_bands.clear();
        self.interior_bands.clear();
    }
}

/// In-register SWAR-`u128` test for any interior quartet `bbbb` whose 5th byte (count) lies
/// strictly inside `arr[..len]` (`len` in `5..=16`). Zero memory reads, zero false negatives.
#[inline(always)]
pub(crate) fn swar_u128_has_interior_quartet(arr: [u8; INLINE], len: usize) -> bool {
    debug_assert!((5..=16).contains(&len));
    let u = u128::from_le_bytes(arr);
    let d = u ^ (u >> 8);
    let q = d | (d >> 8) | (d >> 16);
    let mask_unused = !0u128 << ((len - 4) * 8);
    let qm = q | mask_unused;
    let z = qm.wrapping_sub(0x0101_0101_0101_0101_0101_0101_0101_0101u128)
        & !qm
        & 0x8080_8080_8080_8080_8080_8080_8080_8080u128;
    z != 0
}

/// Fast SWAR-`u128` 13-byte-stride scan of a newly created unique `LONG` word (`len >= 17`) to
/// certify whether it contains any interior quartet (`k + 4 < len`) and count its trailing run
/// length (`1..=4`). Zero `unsafe`, zero false negatives.
#[inline]
pub(crate) fn scan_long_word_flags(bytes: &[u8]) -> u8 {
    let len = bytes.len();
    debug_assert!(len >= 17);
    let last = bytes[len - 1];
    let mut suff = 1u8;
    if bytes[len - 2] == last {
        suff = 2;
        if bytes[len - 3] == last {
            suff = 3;
            if bytes[len - 4] == last {
                suff = 4;
            }
        }
    }
    const MASK13: u128 = !0u128 << (13 * 8);
    const LO: u128 = 0x0101_0101_0101_0101_0101_0101_0101_0101;
    const HI: u128 = 0x8080_8080_8080_8080_8080_8080_8080_8080;
    let check16 = |slice: &[u8]| -> bool {
        let u = u128::from_le_bytes(slice.try_into().unwrap());
        let d = u ^ (u >> 8);
        let q = d | (d >> 8) | (d >> 16) | MASK13;
        (q.wrapping_sub(LO) & !q & HI) != 0
    };
    let mut has_int = 0u8;
    let mut i = 0usize;
    let limit = len - 17;
    while i < limit {
        if check16(&bytes[i..i + 16]) {
            has_int = 1;
            break;
        }
        i += 13;
    }
    if has_int == 0 && check16(&bytes[limit..limit + 16]) {
        has_int = 1;
    }
    (has_int << 3) | suff
}

#[inline(always)]
fn word_slice<'a>(
    code: u32,
    lens: &[u8],
    inline16: &'a [[u8; INLINE]],
    spelling: &'a [u8],
) -> &'a [u8] {
    let i = code as usize;
    let l = lens[i];
    if l == LONG {
        long_word(&inline16[i], spelling)
    } else {
        &inline16[i][..usize::from(l)]
    }
}

/// Compare `S(r)[0..2]` vs `aa` for `r in J(a,1) = [lo1, hi1)` in one `edges[r]` read.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn cmp2_single_hop(
    r: u32,
    a: u8,
    lo1: u32,
    hi1: u32,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
) -> i32 {
    let e = edges[r as usize];
    let code = e >> bits;
    if code < 256 {
        let y = e & mask;
        if y < lo1 {
            -1
        } else if y >= hi1 {
            1
        } else {
            0
        }
    } else {
        let w = word_slice(code, lens, inline16, spelling);
        i32::from(w[1]) - i32::from(a)
    }
}

/// Compare `S(r)[0..3]` vs `aaa` for `r in J(a,2) = [lo2, hi2)` in one `edges[r]` read.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn cmp3_single_hop(
    r: u32,
    a: u8,
    lo1: u32,
    hi1: u32,
    lo2: u32,
    hi2: u32,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
) -> i32 {
    let e = edges[r as usize];
    let code = e >> bits;
    if code < 256 {
        let y = e & mask;
        if y < lo2 {
            -1
        } else if y >= hi2 {
            1
        } else {
            0
        }
    } else {
        let i = code as usize;
        let l = lens[i];
        if l == 2 {
            let y = e & mask;
            if y < lo1 {
                -1
            } else if y >= hi1 {
                1
            } else {
                0
            }
        } else if l != LONG {
            i32::from(inline16[i][2]) - i32::from(a)
        } else {
            let w = long_word(&inline16[i], spelling);
            i32::from(w[2]) - i32::from(a)
        }
    }
}

/// Locate the `(row, offset)` at distance `off` bytes forward from retained row `x`.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn locate_at(
    mut x: u32,
    mut off: usize,
    letter: u8,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
) -> Hit {
    loop {
        let e = edges[x as usize];
        let code = e >> bits;
        let len = if code < 256 {
            1
        } else {
            let l = lens[code as usize];
            if l == LONG {
                long_word(&inline16[code as usize], spelling).len()
            } else {
                usize::from(l)
            }
        };
        if off < len {
            return Hit {
                row: x,
                j: off as u32,
                letter,
            };
        }
        off -= len;
        x = e & mask;
    }
}

/// Check if the next `cnt` bytes starting at `(x, off)` all equal `target`.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn next_bytes_eq(
    mut x: u32,
    mut off: usize,
    target: u8,
    mut cnt: usize,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
) -> bool {
    while cnt > 0 {
        let e = edges[x as usize];
        let w = word_slice(e >> bits, lens, inline16, spelling);
        if off >= w.len() {
            off -= w.len();
            x = e & mask;
            continue;
        }
        let take = cnt.min(w.len() - off);
        for &b in &w[off..off + take] {
            if b != target {
                return false;
            }
        }
        cnt -= take;
        off = 0;
        x = e & mask;
    }
    true
}

/// Binary-search sorted `edges[dst..dst+span]` (by `e & mask`) for all entries in `[lo, hi)`,
/// emitting `locate_at(y, rem_off, a)` into `hits`.
#[inline]
#[allow(clippy::too_many_arguments)]
fn emit_band_range_hits(
    dst: u32,
    span: u32,
    lo: u32,
    hi: u32,
    rem_off: usize,
    a: u8,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
    hits: &mut Vec<Hit>,
) {
    let slice = &edges[dst as usize..(dst + span) as usize];
    if slice.is_empty() {
        return;
    }
    let y0 = slice[0] & mask;
    let y1 = slice[slice.len() - 1] & mask;
    if y1 < lo || y0 >= hi {
        return;
    }
    let mut i = if y0 >= lo {
        0
    } else {
        let mut l = 1usize;
        let mut h = slice.len();
        while l < h {
            let mid = (l + h) >> 1;
            if (slice[mid] & mask) < lo {
                l = mid + 1;
            } else {
                h = mid;
            }
        }
        l
    };
    while i < slice.len() {
        let y = slice[i] & mask;
        if y >= hi {
            break;
        }
        hits.push(locate_at(
            y, rem_off, a, edges, bits, mask, lens, inline16, spelling,
        ));
        i += 1;
    }
}

/// Attempt interval-certified pre-tour RLE1 + L2-hot tile-CRC spelling.
///
/// Returns `Some(computed_crc)` iff the block was completely spelled (post-RLE1) into `out`
/// and its CRC-32 was computed via L2-hot tile-CRC.
///
/// Returns `None` on any decline, restoring `o.edges`, `o.lens`, `o.inline16`, and
/// `o.spelling` cleanly so the caller falls back to the standard raw walk + `unrle_in_place`.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_pre_tour_rle1<const WIDE_SPELL: bool>(
    o: &mut Kernel,
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Option<u32> {
    if !o.rle_meta.valid || o.predecessor.is_some() || !o.extra.is_empty() || n < 5 || m < 96 {
        return None;
    }
    if o.rle_meta.raw_mass != n {
        return None;
    }
    let mask = (1u32 << bits) - 1;
    let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;

    o.rle_meta.hits.clear();

    // 1. Single-hop J(a,1) -> J(a,2) -> J(a,3) discovery for active bytes only.
    let mut j2_bounds = [(0u32, 0u32); 256];
    let edges = &o.edges[..m];
    let lens = &o.lens[..];
    let inline16 = &o.inline16[..];
    let spelling = &o.spelling[..];
    let ret_start = &o.rle_meta.ret_start;
    let aa_starts = &o.rle_meta.aa_band_starts;
    let aa_bands = &o.rle_meta.aa_bands;
    let hits = &mut o.rle_meta.hits;

    for a in 0..256usize {
        let s0 = aa_starts[a] as usize;
        let s1 = aa_starts[a + 1] as usize;
        if s0 == s1 {
            continue;
        }
        let ab = a as u8;
        let lo1 = ret_start[a];
        let hi1 = ret_start[a + 1];

        // Find J(a, 2) = [lo2, hi2) inside [lo1, hi1) using single-hop cmp2.
        let mut l = lo1;
        let mut h = hi1;
        while l < h {
            let mid = (l + h) >> 1;
            if cmp2_single_hop(mid, ab, lo1, hi1, edges, bits, mask, lens, inline16, spelling) < 0 {
                l = mid + 1;
            } else {
                h = mid;
            }
        }
        let lo2 = l;
        let mut l = lo2;
        let mut h = hi1;
        while l < h {
            let mid = (l + h) >> 1;
            if cmp2_single_hop(mid, ab, lo1, hi1, edges, bits, mask, lens, inline16, spelling) <= 0
            {
                l = mid + 1;
            } else {
                h = mid;
            }
        }
        let hi2 = l;
        j2_bounds[a] = (lo2, hi2);
        if lo2 == hi2 {
            continue;
        }

        // Fast negative certificate: does any aa_band for byte `a` overlap [lo2, hi2)?
        if aa_bands[s1 - 1].y_last < lo2 || aa_bands[s0].y_first >= hi2 {
            continue;
        }

        // Find J(a, 3) = [lo3, hi3) inside [lo2, hi2) using single-hop cmp3.
        let mut l = lo2;
        let mut h = hi2;
        while l < h {
            let mid = (l + h) >> 1;
            if cmp3_single_hop(
                mid, ab, lo1, hi1, lo2, hi2, edges, bits, mask, lens, inline16, spelling,
            ) < 0
            {
                l = mid + 1;
            } else {
                h = mid;
            }
        }
        let lo3 = l;
        let mut l = lo3;
        let mut h = hi2;
        while l < h {
            let mid = (l + h) >> 1;
            if cmp3_single_hop(
                mid, ab, lo1, hi1, lo2, hi2, edges, bits, mask, lens, inline16, spelling,
            ) <= 0
            {
                l = mid + 1;
            } else {
                h = mid;
            }
        }
        let hi3 = l;
        if lo3 == hi3 {
            continue;
        }

        // Intersect aa_bands[s0..s1] against [lo3, hi3) using cached y_first/y_last.
        let mut bl = s0;
        let mut bh = s1;
        while bl < bh {
            let mid = (bl + bh) >> 1;
            if aa_bands[mid].y_last < lo3 {
                bl = mid + 1;
            } else {
                bh = mid;
            }
        }
        while bl < s1 && aa_bands[bl].y_first < hi3 {
            let b = aa_bands[bl];
            emit_band_range_hits(
                b.dst, b.span, lo3, hi3, 3, ab, edges, bits, mask, lens, inline16, spelling, hits,
            );
            bl += 1;
        }
    }

    // 2. Suffix doublet/triplet/quartet bands (flagged at seal time).
    for &sb in &o.rle_meta.suffix_bands {
        let a = sb.a;
        let ai = usize::from(a);
        let (lo2, hi2) = j2_bounds[ai];
        if lo2 < hi2 {
            emit_band_range_hits(
                sb.dst, sb.span, lo2, hi2, 2, a, edges, bits, mask, lens, inline16, spelling, hits,
            );
        }
        if sb.max_j >= 3 {
            let lo1 = ret_start[ai];
            let hi1 = ret_start[ai + 1];
            if lo1 < hi1 {
                emit_band_range_hits(
                    sb.dst, sb.span, lo1, hi1, 1, a, edges, bits, mask, lens, inline16, spelling,
                    hits,
                );
            }
            if sb.max_j >= 4 {
                for row in sb.dst..sb.dst + sb.span {
                    let y = edges[row as usize] & mask;
                    hits.push(locate_at(
                        y, 0, a, edges, bits, mask, lens, inline16, spelling,
                    ));
                }
            }
        }
    }

    // 3. Interior bands (flagged by SWAR-u128 / LONG-cache at seal time).
    for &ib in &o.rle_meta.interior_bands {
        let w = word_slice(ib.code, lens, inline16, spelling);
        let mut i = 0usize;
        let end = w.len() - 4;
        while i < end {
            let c = w[i];
            if w[i + 1] == c && w[i + 2] == c && w[i + 3] == c {
                let count_pos = (i + 4) as u32;
                for row in ib.dst..ib.dst + ib.span {
                    hits.push(Hit {
                        row,
                        j: count_pos,
                        letter: c,
                    });
                }
                i += 5;
            } else {
                i += 1;
            }
        }
    }

    // 4. Sort and apply sound guards (Guard A: no wrap/unfinished start seam;
    //    Guard B: no duplicate hit, no count == letter, no adjacent quartet at count byte).
    hits.sort_unstable();
    if !hits.is_empty() {
        for j in 0..4usize {
            let p = locate_at(mark, j, 0, edges, bits, mask, lens, inline16, spelling);
            if hits
                .binary_search_by_key(&(p.row, p.j), |h| (h.row, h.j))
                .is_ok()
            {
                return None;
            }
        }
        let mut prev_pos = (u32::MAX, u32::MAX);
        for &h in hits.iter() {
            if (h.row, h.j) == prev_pos {
                return None;
            }
            prev_pos = (h.row, h.j);
            let e = edges[h.row as usize];
            let w = word_slice(e >> bits, lens, inline16, spelling);
            let c = w[h.j as usize];
            if c == h.letter {
                return None;
            }
            if next_bytes_eq(
                h.row,
                h.j as usize + 1,
                c,
                3,
                edges,
                bits,
                mask,
                lens,
                inline16,
                spelling,
            ) {
                return None;
            }
        }
    }

    // 5. Apply count-only dictionary edits (temporary suffix; exact rollback on refusal).
    let saved_codes = o.lens.len();
    let saved_spelling = o.spelling.len();
    let mut final_n = n;
    o.rle_meta.revert.clear();

    let mut i = 0usize;
    let nhits = o.rle_meta.hits.len();
    let mut edit_ok = true;
    while i < nhits {
        if o.lens.len() >= stop {
            edit_ok = false;
            break;
        }
        let x = o.rle_meta.hits[i].row as usize;
        let e = o.edges[x];
        let orig_code = e >> bits;
        let w = word_slice(orig_code, &o.lens, &o.inline16, &o.spelling);
        let wlen = w.len();
        o.rle_meta.edit_buf.clear();
        let mut prev = 0usize;
        while i < nhits && o.rle_meta.hits[i].row as usize == x {
            let h = o.rle_meta.hits[i];
            let p = h.j as usize;
            o.rle_meta.edit_buf.extend_from_slice(&w[prev..p]);
            let extra = usize::from(w[p]);
            let new_len = o.rle_meta.edit_buf.len() + extra;
            o.rle_meta.edit_buf.resize(new_len, h.letter);
            prev = p + 1;
            i += 1;
        }
        o.rle_meta.edit_buf.extend_from_slice(&w[prev..]);
        let elen = o.rle_meta.edit_buf.len();
        final_n = match final_n.checked_add(elen).and_then(|v| v.checked_sub(wlen)) {
            Some(v) if v <= 2 * n => v,
            _ => {
                edit_ok = false;
                break;
            }
        };
        let new_code = o.lens.len();
        let (len_tag, slot) = if elen <= INLINE {
            let mut slot = [0u8; INLINE];
            slot[..elen].copy_from_slice(&o.rle_meta.edit_buf);
            (elen as u8, slot)
        } else {
            let from = o.spelling.len();
            o.spelling.extend_from_slice(&o.rle_meta.edit_buf);
            (LONG, long_slot(from as u32, o.spelling.len() as u32))
        };
        o.lens.push(len_tag);
        o.inline16.push(slot);
        o.rle_meta.revert.push((x, e));
        o.edges[x] = ((new_code as u32) << bits) | (e & mask);
    }

    if !edit_ok {
        for &(row, e) in &o.rle_meta.revert {
            o.edges[row] = e;
        }
        o.lens.truncate(saved_codes);
        o.inline16.truncate(saved_codes);
        o.spelling.truncate(saved_spelling);
        return None;
    }

    // 6. Run OSF out-tail tour to spell post-RLE1 bytes directly into `out` with L2-hot Tile-CRC.
    let crc_opt = o.tour.try_walk_post_rle::<WIDE_SPELL>(
        &mut o.edges[..m],
        mark,
        bits,
        &o.inline16,
        &o.lens,
        &o.spelling,
        final_n,
        out,
        kernels,
    );

    let Some(computed_crc) = crc_opt else {
        for &(row, e) in &o.rle_meta.revert {
            o.edges[row] = e;
        }
        o.lens.truncate(saved_codes);
        o.inline16.truncate(saved_codes);
        o.spelling.truncate(saved_spelling);
        return None;
    };

    // Consumed edges are dead; discard only the temporary dictionary suffix.
    o.lens.truncate(saved_codes);
    o.inline16.truncate(saved_codes);
    o.spelling.truncate(saved_spelling);

    Some(computed_crc)
}
