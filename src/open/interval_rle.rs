//! Deferred interval tour: the RLE1 length of a block, found before its pages are spelled.
//!
//! While the OSF endpoints are sealed and wired, `RleMeta` records which command bands can hold a
//! run-length quartet (suffix bands, interior bands, first-letter bands). `edited_length` then
//! locates the count bytes by interval search on the retained rows, edits the dictionary in place
//! and returns the exact post-RLE1 length, or `None` on any refusal.
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]
// Without `out-scratch-flat` nothing consumes the metadata, and the kernel never collects it.
#![cfg_attr(not(feature = "out-scratch-flat"), allow(dead_code))]

use super::{long_slot, long_word, Kernel, INLINE, LONG};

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

/// Per-Kernel reusable metadata populated for free during OSF endpoint formation, sealing,
/// and forward wiring. Total retained scratch is a few KiB per worker (vectors reuse capacity).
pub(crate) struct RleMeta {
    pub(crate) positioned: bool,
    /// Set by the caller that will consume the metadata; construction pays for it only then.
    pub(crate) enabled: bool,
    /// The block's first-letter row starts (`first`), copied while collecting.
    pub(crate) first: [u32; 256],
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
            enabled: false,
            positioned: false,
            first: [0; 256],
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
        if self.positioned {
            self.hits.clear();
            self.positioned = false;
        }
        self.valid = false;
        self.raw_mass = 0;
        self.aa_bands.clear();
        self.suffix_bands.clear();
        self.interior_bands.clear();
    }
}

/// In-register SWAR-u128 test for any interior quartet `bbbb` whose 5th byte (count) lies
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

/// Safe Rust 16-start and 8-start tail scan of a newly created unique `LONG` word (`len >= 17`) to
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
    let body = &bytes[..len - 1];
    let n = body.len() - 3;
    let a = &body[..n];
    let b = &body[1..n + 1];
    let c = &body[2..n + 2];
    let d = &body[3..n + 3];
    let mut hit = false;
    let mut ca = a.chunks_exact(16);
    let mut cb = b.chunks_exact(16);
    let mut cc = c.chunks_exact(16);
    let mut cd = d.chunks_exact(16);
    for (((xa, xb), xc), xd) in (&mut ca).zip(&mut cb).zip(&mut cc).zip(&mut cd) {
        let mut any = false;
        for j in 0..16 {
            any |= (xa[j] == xb[j]) & (xc[j] == xd[j]) & (xa[j] == xc[j]);
        }
        if any {
            hit = true;
            break;
        }
    }
    if !hit {
        let mut ea = ca.remainder().chunks_exact(8);
        let mut eb = cb.remainder().chunks_exact(8);
        let mut ec = cc.remainder().chunks_exact(8);
        let mut ed = cd.remainder().chunks_exact(8);
        for (((xa, xb), xc), xd) in (&mut ea).zip(&mut eb).zip(&mut ec).zip(&mut ed) {
            let mut any = false;
            for j in 0..8 {
                any |= (xa[j] == xb[j]) & (xc[j] == xd[j]) & (xa[j] == xc[j]);
            }
            if any {
                hit = true;
                break;
            }
        }
        if !hit {
            for (((&x0, &x1), &x2), &x3) in ea
                .remainder()
                .iter()
                .zip(eb.remainder())
                .zip(ec.remainder())
                .zip(ed.remainder())
            {
                if (x0 == x1) & (x2 == x3) & (x0 == x2) {
                    hit = true;
                    break;
                }
            }
        }
    }
    (u8::from(hit) << 3) | suff
}

// ---------------------------------------------------------------------------
// Single-Hop J(a,1) -> J(a,2) -> J(a,3) Query & Edit Engine
// ---------------------------------------------------------------------------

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

/// Compare S(r)[0..2] vs `aa` for `r in J(a,1) = [lo1, hi1)` in EXACTLY ONE `edges[r]` read.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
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

/// Compare S(r)[0..3] vs `aaa` for `r in J(a,2) = [lo2, hi2)` in EXACTLY ONE `edges[r]` read.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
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
#[allow(clippy::too_many_arguments)]
#[inline(always)]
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
#[allow(clippy::too_many_arguments)]
#[inline(always)]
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
/// emitting `locate_at(y, rem_off, a)` into `hits`. Zero chases to `edges[y]` for non-hits!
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
    while i < slice.len() && hits.len() < 4096 {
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

/// Main entry point called from `Kernel::walk` when a pre-tour RLE1 arm is active.
/// Returns `true` if the block was completely spelled (post-RLE1) into `out` and handled;
/// returns `false` (leaving `edges`, `inline16`, `lens`, `spelling` pristine) on decline.
pub(super) fn edited_length<const ORDERED: bool, Q: super::outq::Chunks + ?Sized>(
    o: &mut Kernel,
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    queues: Option<super::outq::PrefixQueues<'_, Q>>,
) -> Option<usize> {
    if !o.rle_meta.valid || o.predecessor.is_some() || !o.extra.is_empty() || n < 5 || m < 96 {
        return None;
    }
    let mask = (1u32 << bits) - 1;
    let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;

    let mut decline_reason = 0usize;
    if !ORDERED || !o.rle_meta.positioned || o.rle_meta.raw_mass != n {
        o.rle_meta.hits.clear();
    }

    {
        // 1. Mass check (computed for free during seal!)
        if o.rle_meta.raw_mass != n {
            decline_reason = 1;
        } else {
            let edges = &o.edges[..m];
            let lens = &o.lens[..];
            let inline16 = &o.inline16[..];
            let spelling = &o.spelling[..];
            let hits = &mut o.rle_meta.hits;
            if ORDERED {
                let prefix = Prefix {
                    edges,
                    lens,
                    inline: inline16,
                    spelling,
                    bits,
                    mask,
                };
                if o.rle_meta.positioned {
                    prefix.positions(&o.bands, &o.rle_meta.ret_start, hits)?;
                }
                prefix.find(
                    queues?,
                    &o.rle_meta.ret_start,
                    &o.rle_meta.suffix_bands,
                    hits,
                )?;
            } else {
                // 2. Single-hop J(a,1) -> J(a,2) -> J(a,3) for active bytes only!
                let mut j2_bounds = [(0u32, 0u32); 256];
                let ret_start = &o.rle_meta.ret_start;
                let aa_starts = &o.rle_meta.aa_band_starts;
                let aa_bands = &o.rle_meta.aa_bands;

                for a in 0..256usize {
                    let s0 = aa_starts[a] as usize;
                    let s1 = aa_starts[a + 1] as usize;
                    if s0 == s1 {
                        continue;
                    }
                    let ab = a as u8;
                    let lo1 = ret_start[a];
                    let hi1 = ret_start[a + 1];
                    // Find J(a, 2) = [lo2, hi2) inside [lo1, hi1) using single-hop cmp2
                    let mut l = lo1;
                    let mut h = hi1;
                    while l < h {
                        let mid = (l + h) >> 1;
                        if cmp2_single_hop(
                            mid, ab, lo1, hi1, edges, bits, mask, lens, inline16, spelling,
                        ) < 0
                        {
                            l = mid + 1;
                        } else {
                            h = mid;
                        }
                    }
                    let lo2 = l;
                    let mut h = hi1;
                    while l < h {
                        let mid = (l + h) >> 1;
                        if cmp2_single_hop(
                            mid, ab, lo1, hi1, edges, bits, mask, lens, inline16, spelling,
                        ) <= 0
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

                    // Fast negative certificate: does ANY aa_band for byte `a` overlap [lo2, hi2)?
                    if aa_bands[s1 - 1].y_last < lo2 || aa_bands[s0].y_first >= hi2 {
                        continue;
                    }

                    // Find J(a, 3) = [lo3, hi3) inside [lo2, hi2) using single-hop cmp3
                    let mut l = lo2;
                    let mut h = hi2;
                    while l < h {
                        let mid = (l + h) >> 1;
                        if cmp3_single_hop(
                            mid, ab, lo1, hi1, lo2, hi2, edges, bits, mask, lens, inline16,
                            spelling,
                        ) < 0
                        {
                            l = mid + 1;
                        } else {
                            h = mid;
                        }
                    }
                    let lo3 = l;
                    let mut h = hi2;
                    while l < h {
                        let mid = (l + h) >> 1;
                        if cmp3_single_hop(
                            mid, ab, lo1, hi1, lo2, hi2, edges, bits, mask, lens, inline16,
                            spelling,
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

                    // Intersect aa_bands[s0..s1] against [lo3, hi3) using cached y_first/y_last!
                    // Binary search aa_bands[s0..s1] for first band with y_last >= lo3.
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
                            b.dst, b.span, lo3, hi3, 3, ab, edges, bits, mask, lens, inline16,
                            spelling, hits,
                        );
                        bl += 1;
                    }
                }

                // 3. Suffix doublet/triplet/quartet bands (tiny list flagged at seal time!)
                for &sb in &o.rle_meta.suffix_bands {
                    let a = sb.a;
                    let ai = usize::from(a);
                    let (lo2, hi2) = j2_bounds[ai];
                    if lo2 < hi2 {
                        emit_band_range_hits(
                            sb.dst, sb.span, lo2, hi2, 2, a, edges, bits, mask, lens, inline16,
                            spelling, hits,
                        );
                    }
                    if sb.max_j >= 3 {
                        let lo1 = ret_start[ai];
                        let hi1 = ret_start[ai + 1];
                        if lo1 < hi1 {
                            emit_band_range_hits(
                                sb.dst, sb.span, lo1, hi1, 1, a, edges, bits, mask, lens, inline16,
                                spelling, hits,
                            );
                        }
                        if sb.max_j >= 4 {
                            for row in sb.dst..sb.dst + sb.span {
                                if hits.len() >= 4096 {
                                    return None;
                                }
                                let y = edges[row as usize] & mask;
                                hits.push(locate_at(
                                    y, 0, a, edges, bits, mask, lens, inline16, spelling,
                                ));
                            }
                        }
                    }
                }
            }

            // 4. Interior bands (tiny list flagged by SWAR-u128 / LONG-cache at seal time!)
            for &ib in &o.rle_meta.interior_bands {
                let w = word_slice(ib.code, lens, inline16, spelling);
                let mut i = 0usize;
                let end = w.len() - 4;
                while i < end {
                    let c = w[i];
                    if w[i + 1] == c && w[i + 2] == c && w[i + 3] == c {
                        let count_pos = (i + 4) as u32;
                        for row in ib.dst..ib.dst + ib.span {
                            if hits.len() >= 4096 {
                                return None;
                            }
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

            // 5. Sort & Sound Guard
            if hits.len() >= 4096 {
                return None;
            }
            hits.sort_unstable();
            // Guard A: no hit in first 4 bytes of block (also catches unfinished terminal quartet
            // and all cyclic wrap-around seams).
            if !hits.is_empty() {
                for j in 0..4usize {
                    let p = locate_at(mark, j, 0, edges, bits, mask, lens, inline16, spelling);
                    if hits
                        .binary_search_by_key(&(p.row, p.j), |h| (h.row, h.j))
                        .is_ok()
                    {
                        decline_reason = 2;
                        break;
                    }
                }
            }
            // Guard B: no duplicate (row, j), no count == letter, and no disjoint next-door
            // quartet starting at count byte.
            if decline_reason == 0 {
                let mut prev_pos = (u32::MAX, u32::MAX);
                for &h in hits.iter() {
                    if (h.row, h.j) == prev_pos {
                        decline_reason = 3;
                        break;
                    }
                    prev_pos = (h.row, h.j);
                    let e = edges[h.row as usize];
                    let w = word_slice(e >> bits, lens, inline16, spelling);
                    let c = w[h.j as usize];
                    if c == h.letter {
                        decline_reason = 3;
                        break;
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
                        decline_reason = 3;
                        break;
                    }
                }
            }
        }
    }

    if decline_reason != 0 {
        return None;
    }

    // 6. Apply count-only dictionary edits (temporary suffix; rollback on refusal)

    let saved_codes = o.lens.len();
    let saved_spelling = o.spelling.len();
    let mut final_n = n;
    o.rle_meta.revert.clear();

    let mut i = 0usize;
    let nhits = o.rle_meta.hits.len();
    'edits: while i < nhits {
        if o.lens.len() >= stop {
            decline_reason = 4;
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
            if new_len > 2 * n {
                // roll back the rows already edited, as every other refusal does
                decline_reason = 6;
                break 'edits;
            }
            o.rle_meta.edit_buf.resize(new_len, h.letter);
            prev = p + 1;
            i += 1;
        }
        o.rle_meta.edit_buf.extend_from_slice(&w[prev..]);
        let elen = o.rle_meta.edit_buf.len();
        final_n = final_n + elen - wlen;
        if final_n > 2 * n {
            decline_reason = 6;
            break;
        }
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

    if decline_reason != 0 {
        for &(row, e) in &o.rle_meta.revert {
            o.edges[row] = e;
        }
        o.lens.truncate(saved_codes);
        o.inline16.truncate(saved_codes);
        o.spelling.truncate(saved_spelling);
        return None;
    }

    Some(final_n)
}

// Comparisons are on the original retained ranks, never on edited words.
struct Prefix<'a> {
    edges: &'a [u32],
    lens: &'a [u8],
    inline: &'a [[u8; INLINE]],
    spelling: &'a [u8],
    bits: u32,
    mask: u32,
}

impl Prefix<'_> {
    #[inline(always)]
    fn outside(y: u32, lo: u32) -> i32 {
        if y < lo {
            -1
        } else {
            1
        }
    }

    // Called only when the first letter agrees. A nonliteral word
    // spells at least two bytes and has an actual second letter.
    #[inline(never)]
    fn dictionary<const K: usize>(&self, e: u32, a: u8, lo: u32, hi: u32) -> i32 {
        let w = word_slice(e >> self.bits, self.lens, self.inline, self.spelling);
        let b = i32::from(w[1]) - i32::from(a);
        if K == 2 || b != 0 {
            b
        } else if w.len() > 2 {
            i32::from(w[2]) - i32::from(a)
        } else {
            let y = e & self.mask;
            i32::from(y >= hi) - i32::from(y < lo)
        }
    }

    #[inline(always)]
    fn compare<const K: usize>(&self, y: u32, a: u8, lo: u32, hi: u32) -> i32 {
        if y.wrapping_sub(lo) >= hi - lo {
            return Self::outside(y, lo);
        }
        let e = self.edges[y as usize];
        if e >> self.bits >= 256 {
            return self.dictionary::<K>(e, a, lo, hi);
        }
        let v = e & self.mask;
        if K == 2 {
            return i32::from(v >= hi) - i32::from(v < lo);
        }
        if v.wrapping_sub(lo) >= hi - lo {
            return Self::outside(v, lo);
        }
        let e = self.edges[v as usize];
        if e >> self.bits >= 256 {
            return self.dictionary::<2>(e, a, lo, hi);
        }
        let t = e & self.mask;
        i32::from(t >= hi) - i32::from(t < lo)
    }

    #[inline(always)]
    fn segment<const K: usize>(
        &self,
        a: u8,
        lo: u32,
        hi: u32,
        len: usize,
        at: impl Fn(usize) -> u32,
        hits: &mut Vec<Hit>,
    ) -> Option<bool> {
        debug_assert!(len > 0);
        let last = len - 1;
        let tail = at(last);
        let end = self.compare::<K>(tail, a, lo, hi);
        if end < 0 {
            return Some(false);
        }
        // Best is the smallest known index with nonnegative comparison.
        // Carry both the order and actual rank from its probe.
        let (mut best, mut y, mut order) = (last, tail, end);
        if last != 0 {
            let first = at(0);
            let start = self.compare::<K>(first, a, lo, hi);
            if start > 0 {
                return Some(true);
            }
            if start == 0 {
                (best, y, order) = (0, first, start);
            } else {
                let mut l = 1;
                while l < best {
                    let mid = (l + best) / 2;
                    let rank = at(mid);
                    let sign = self.compare::<K>(rank, a, lo, hi);
                    if sign < 0 {
                        l = mid + 1;
                    } else {
                        (best, y, order) = (mid, rank, sign);
                    }
                }
            }
        }
        while order == 0 {
            if hits.len() >= 4096 {
                return None;
            }
            hits.push(locate_at(
                y,
                K,
                a,
                self.edges,
                self.bits,
                self.mask,
                self.lens,
                self.inline,
                self.spelling,
            ));
            if best == last {
                return Some(false);
            }
            best += 1;
            if best == last {
                (y, order) = (tail, end);
            } else {
                y = at(best);
                order = self.compare::<K>(y, a, lo, hi);
            }
        }
        Some(true)
    }

    #[inline]
    fn find<Q: super::outq::Chunks + ?Sized>(
        &self,
        queues: super::outq::PrefixQueues<'_, Q>,
        starts: &[u32; 257],
        suffix: &[SuffixBand],
        hits: &mut Vec<Hit>,
    ) -> Option<()> {
        for a in 0..256 {
            let lo = starts[a];
            let hi = starts[a + 1];
            if lo == hi || queues.thin[a] == 0 {
                continue;
            }
            queues.visit(a, lo, hi, |bytes, high| {
                let at = |i: usize| {
                    let off = 2 * i;
                    high | u32::from(u16::from_le_bytes([bytes[off], bytes[off + 1]]))
                };
                self.segment::<3>(a as u8, lo, hi, bytes.len() / 2, at, hits)
            })?;
        }
        for &sb in suffix {
            let a = sb.a;
            let lo = starts[a as usize];
            let hi = starts[a as usize + 1];
            let slice = &self.edges[sb.dst as usize..(sb.dst + sb.span) as usize];
            if lo < hi {
                let at = |i: usize| slice[i] & self.mask;
                self.segment::<2>(a, lo, hi, slice.len(), at, hits)?;
                if sb.max_j >= 3 {
                    emit_band_range_hits(
                        sb.dst,
                        sb.span,
                        lo,
                        hi,
                        1,
                        a,
                        self.edges,
                        self.bits,
                        self.mask,
                        self.lens,
                        self.inline,
                        self.spelling,
                        hits,
                    );
                }
            }
            if sb.max_j >= 4 {
                for &edge in slice {
                    if hits.len() >= 4096 {
                        return None;
                    }
                    hits.push(locate_at(
                        edge & self.mask,
                        0,
                        a,
                        self.edges,
                        self.bits,
                        self.mask,
                        self.lens,
                        self.inline,
                        self.spelling,
                    ));
                }
            }
        }
        Some(())
    }
}

// The unconsumed packets always form a prefix. swap_remove brings a
// finished hit (if any) back into the consumed slot without shifting
// or reordering any still-pending element.
impl Prefix<'_> {
    #[inline(never)]
    fn positions(
        &self,
        bands: &[super::Band],
        starts: &[u32; 257],
        hits: &mut Vec<Hit>,
    ) -> Option<()> {
        for i in (0..hits.len()).rev() {
            let item = hits.swap_remove(i);
            let mut k = item.row;
            let stop = k + (item.j >> 16);
            let tag = item.j & 65535;
            let a = item.letter;
            let mut current = bands.partition_point(|b| b.end() <= k);
            let mut begin = if current == 0 {
                0
            } else {
                bands[current - 1].end()
            };
            while k < stop {
                let b = bands[current];
                let end = stop.min(b.end());
                let dst = b.dst() + (k - begin);
                let length = end - k;
                let range = dst as usize..(dst + length) as usize;
                if tag > 2 {
                    let w = word_slice(b.code(), self.lens, self.inline, self.spelling);
                    let j = w.len() as u32 - (tag - 2);
                    debug_assert!(j >= 4 && (j as usize) < w.len());
                    for row in dst..dst + length {
                        hits.push(Hit { row, j, letter: a });
                    }
                } else if tag == 0 {
                    for &e in &self.edges[range] {
                        hits.push(Hit {
                            row: e & self.mask,
                            j: 0,
                            letter: a,
                        });
                    }
                } else {
                    let lo = starts[a as usize];
                    let hi = starts[a as usize + 1];
                    if lo < hi {
                        if tag == 2 {
                            let q = &self.edges[range];
                            self.segment::<2>(a, lo, hi, q.len(), |i| q[i] & self.mask, hits)?;
                        } else {
                            emit_band_range_hits(
                                dst,
                                length,
                                lo,
                                hi,
                                1,
                                a,
                                self.edges,
                                self.bits,
                                self.mask,
                                self.lens,
                                self.inline,
                                self.spelling,
                                hits,
                            );
                        }
                    }
                }
                begin = end;
                k = end;
                current += 1;
            }
        }
        // Every nonempty original packet emits at most its own width.
        debug_assert!(hits.len() < 4096);
        Some(())
    }
}

#[cfg(test)]
mod scan_long_word_flags_tests {
    use super::scan_long_word_flags;

    fn naive_flags(bytes: &[u8]) -> u8 {
        let len = bytes.len();
        assert!(len >= 17);
        let last = bytes[len - 1];
        let mut suff = 1u8;
        while usize::from(suff) < 4 && bytes[len - 1 - usize::from(suff)] == last {
            suff += 1;
        }
        let has_int = bytes[..len - 1]
            .windows(4)
            .any(|w| w[0] == w[1] && w[1] == w[2] && w[2] == w[3]);
        (u8::from(has_int) << 3) | suff
    }

    #[test]
    fn scan_long_word_flags_matches_naive_oracle() {
        // Exhaustive lengths 17..=80 across clean, run-of-3, single interior quartet,
        // final-byte-only quartet, and combined suffix + interior placements.
        for len in 17..=80usize {
            let base: Vec<u8> = (0..len)
                .map(|i| (i as u8).wrapping_mul(37).wrapping_add(11))
                .collect();
            assert_eq!(
                scan_long_word_flags(&base),
                naive_flags(&base),
                "base len={len}"
            );

            // Every possible run-of-3 placement (must not report interior quartet).
            for pos in 0..=len - 3 {
                let mut w = base.clone();
                let v = 0xA5u8.wrapping_add(pos as u8);
                w[pos] = v;
                w[pos + 1] = v;
                w[pos + 2] = v;
                if pos > 0 && w[pos - 1] == v {
                    w[pos - 1] ^= 1;
                }
                if pos + 3 < len && w[pos + 3] == v {
                    w[pos + 3] ^= 1;
                }
                assert_eq!(
                    scan_long_word_flags(&w),
                    naive_flags(&w),
                    "triple len={len} pos={pos}"
                );
            }

            // Every possible quartet placement, including final-byte-only (pos == len - 4).
            for pos in 0..=len - 4 {
                let mut w = base.clone();
                let v = 0x5Au8.wrapping_add(pos as u8);
                w[pos..pos + 4].fill(v);
                if pos > 0 && w[pos - 1] == v {
                    w[pos - 1] ^= 1;
                }
                if pos + 4 < len && w[pos + 4] == v {
                    w[pos + 4] ^= 1;
                }
                assert_eq!(
                    scan_long_word_flags(&w),
                    naive_flags(&w),
                    "quartet len={len} pos={pos}"
                );
                // Check exact interior bit at boundary pos == len - 4 vs pos == len - 5.
                if pos == len - 4 {
                    let flags = scan_long_word_flags(&w);
                    assert_eq!(flags & 0x07, 4, "final quartet suffix len={len}");
                    assert_eq!(flags >> 3, 0, "final quartet is not interior len={len}");
                } else if pos == len - 5 {
                    assert_eq!(
                        scan_long_word_flags(&w) >> 3,
                        1,
                        "last interior quartet len={len}"
                    );
                }
            }

            // Suffix runs of length 1..=4 combined with interior quartet or clean body.
            for suff in 1..=4usize {
                let mut w = base.clone();
                let tail = 0xEEu8;
                w[len - suff..].fill(tail);
                if w[len - suff - 1] == tail {
                    w[len - suff - 1] ^= 1;
                }
                assert_eq!(
                    scan_long_word_flags(&w),
                    naive_flags(&w),
                    "suffix-only len={len} suff={suff}"
                );
                w[0..4].fill(0x33);
                assert_eq!(
                    scan_long_word_flags(&w),
                    naive_flags(&w),
                    "suffix+interior len={len} suff={suff}"
                );
            }
        }

        // Deterministic pseudo-random words across small and larger lengths, small alphabets.
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next_u64 = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for &alpha in &[2u8, 3, 4, 8, 255] {
            for case in 0..200 {
                let len = 17 + (next_u64() as usize % 240);
                let w: Vec<u8> = (0..len).map(|_| (next_u64() as u8) % alpha).collect();
                assert_eq!(
                    scan_long_word_flags(&w),
                    naive_flags(&w),
                    "random alpha={alpha} case={case} len={len}"
                );
            }
        }
    }
}
