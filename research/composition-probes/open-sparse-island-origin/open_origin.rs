//! Economical constructive origins of island and sparse-count evaluation from paid OpenCells.
//!
//! All new code in this module is `#![forbid(unsafe_code)]`.
//! It provides:
//! 1. Exact quartet-alphabet pruning directly from MTF/RLE2 run records (`A_2`: `self_count[b] >= 3`,
//!    and `A_4`: exact `I(bbbb) != empty` via 4-step backward search restricted to `A_2`, with zero
//!    run-index allocation).
//! 2. Dictionary-code RLE1 tagging packed into bit 7 of `widths[w]` (`SHORT_QUIET = 1..=16`,
//!    `SHORT_HOT = 0x80 | len`, `LONG_QUIET = 254`, `LONG_HOT = 255`), zero extra tables.
//! 3. `TourDirectArena`: 96-anchor 8-lane absorbing-sentinel order recovery + joint direct-to-final
//!    output sparse-count emission (`spell_direct`) with optional L2-hot 64 KiB tiled CRC-32.
//! 4. `OpenToIsland`: direct construction of the exact `island-loans-i9` `Tape` + `Cursor` programme
//!    from paid `OpenCells` (`LIMIT = 8` or `16`), eliminating dense LF, `HashMap` interning, and
//!    the 209.7 MB `Cursor::classify` byte scan, evaluated by the unchanged `Cursor::direct`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use crate::{crc, ErrorKind, Kernels};

const N_ANCHORS: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;

pub const LONG_QUIET: u8 = 254;
pub const LONG_HOT: u8 = 255;

/// Exact `island-loans-i9` Tape representation (pool + 32-byte burst commands).
#[derive(Clone, Default)]
pub struct IslandTape {
    pub pool: Vec<u8>,
    pub ops: Vec<u32>,
    pub n: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

/// Exact `island-loans-i9` Cursor representation (`(stop before op, offset of count byte)`).
#[derive(Clone, Default)]
pub struct IslandCursor {
    pub stops: Vec<(u32, u32)>,
}

impl IslandCursor {
    /// Exact `island-loans-i9/cursor.rs` `direct` evaluator.
    #[inline(never)]
    pub fn direct(&self, t: &IslandTape, out: &mut Vec<u8>) {
        self.direct_into(t, out, 0);
    }

    /// Exact `island-loans-i9/cursor.rs` `direct_into` evaluator.
    #[inline(never)]
    pub fn direct_into(&self, t: &IslandTape, out: &mut Vec<u8>, base: usize) {
        out.resize(base + t.n + 32, 0);
        let mut i = base;
        let mut start = 0;
        let mut growth = 0isize;
        for &(stop, offset) in &self.stops {
            let stop = stop as usize;
            i = burst(&t.ops[start..stop], &t.pool, out, i);
            let byte = out[i - 1];
            let n = t.pool[offset as usize] as usize;
            growth += n as isize - 1;
            let need = base + (t.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[i..i + n].fill(byte);
            i += n;
            start = stop;
        }
        i = burst(&t.ops[start..], &t.pool, out, i);
        out.truncate(i);
    }
}

#[inline]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}

/// Pass-1 free quartet-alphabet filter `A_2 = { b : self_count[b] >= 3 }`.
///
/// For any valid single-cycle BWT of length `n`, any quartet `bbbb` contributes at least 3 distinct
/// rows `row in F_b` with `L[row] == b`. Therefore `self_count[b] < 3` provably excludes `bbbb`
/// anywhere in the block.
#[inline(never)]
pub fn compute_a2_from_records(records: &[u16], counts: &[u32; 256]) -> ([bool; 256], [u32; 256]) {
    let mut self_count = [0u32; 256];
    let mut fb = 0usize;
    while fb < 256 && counts[fb] == 0 {
        fb += 1;
    }
    let mut fb_end = if fb < 256 { counts[fb] } else { 0 };
    let mut pos = 0u32;
    for &rec in records {
        let c = (rec >> 8) as usize;
        let w = u32::from(rec & 255);
        let end = pos + w;
        if end <= fb_end {
            if c == fb {
                self_count[fb] += w;
            }
        } else {
            // Rare: record straddles one or more F-bucket boundaries (<= 256 per block).
            let mut cur = pos;
            while cur < end {
                while fb < 256 && cur >= fb_end {
                    fb += 1;
                    if fb < 256 {
                        fb_end += counts[fb];
                    }
                }
                let take = end.min(fb_end) - cur;
                if c == fb {
                    self_count[fb] += take;
                }
                cur += take;
            }
        }
        pos = end;
    }
    let active = std::array::from_fn(|b| self_count[b] >= 3);
    (active, self_count)
}

/// Exact quartet-alphabet filter `A_4 = { b : I(bbbb) != empty }` via 4-step backward search over
/// `records` restricted to `b in a2`, with zero run-index allocation.
///
/// Returns `(a4, total_candidates)` where `total_candidates = sum_b |I(bbbb)|`.
#[inline(never)]
pub fn compute_a4_from_records(
    records: &[u16],
    counts: &[u32; 256],
    a2: &[bool; 256],
) -> ([bool; 256], usize) {
    let mut first = [0u32; 256];
    let mut acc = 0u32;
    for b in 0..256 {
        first[b] = acc;
        acc += counts[b];
    }
    let mut a4 = [false; 256];
    let mut active_bytes = Vec::new();
    for b in 0..256 {
        if a2[b] {
            active_bytes.push(b as u8);
        }
    }
    if active_bytes.is_empty() {
        return (a4, 0);
    }

    // Current interval [lo[k], hi[k]) for each candidate byte in active_bytes, starting at I(b).
    let mut lo: Vec<u32> = active_bytes.iter().map(|&b| first[b as usize]).collect();
    let mut hi: Vec<u32> = active_bytes
        .iter()
        .map(|&b| first[b as usize] + counts[b as usize])
        .collect();

    // 3 backward steps: I(b) -> I(bb) -> I(bbb) -> I(bbbb).
    // Each step sweeps `records` once, tracking rank_b(pos) only for active bytes whose interval
    // is non-empty. Since `I(b^k) subseteq F_b` and the F_b buckets are disjoint and ordered by b,
    // a single monotone pointer tracks which byte's interval we are inside!
    for _step in 0..3 {
        let mut any_live = false;
        for k in 0..active_bytes.len() {
            if lo[k] < hi[k] {
                any_live = true;
                break;
            }
        }
        if !any_live {
            return (a4, 0);
        }

        let mut rank = [0u32; 256];
        let mut new_lo = vec![0u32; active_bytes.len()];
        let mut new_hi = vec![0u32; active_bytes.len()];
        let mut idx = 0usize;
        while idx < active_bytes.len() && lo[idx] >= hi[idx] {
            idx += 1;
        }
        let mut pos = 0u32;
        for &rec in records {
            let c = (rec >> 8) as usize;
            let w = u32::from(rec & 255);
            let next_pos = pos + w;
            // Advance any active byte intervals whose lo or hi lies within [pos, next_pos].
            while idx < active_bytes.len() {
                let b = active_bytes[idx] as usize;
                let l = lo[idx];
                let h = hi[idx];
                if l >= h {
                    idx += 1;
                    continue;
                }
                if l >= pos && l <= next_pos && new_lo[idx] == 0 {
                    let add = if c == b { l - pos } else { 0 };
                    new_lo[idx] = first[b] + rank[b] + add + 1; // +1 sentinel so 0 means unset
                }
                if h >= pos && h <= next_pos {
                    let add = if c == b { h - pos } else { 0 };
                    new_hi[idx] = first[b] + rank[b] + add + 1;
                    idx += 1;
                    continue;
                }
                break;
            }
            rank[c] += w;
            pos = next_pos;
        }
        for k in 0..active_bytes.len() {
            if lo[k] < hi[k] {
                lo[k] = new_lo[k] - 1;
                hi[k] = new_hi[k] - 1;
            }
        }
    }

    let mut total_cands = 0usize;
    for k in 0..active_bytes.len() {
        if lo[k] < hi[k] {
            a4[active_bytes[k] as usize] = true;
            total_cands += (hi[k] - lo[k]) as usize;
        }
    }
    (a4, total_cands)
}

#[derive(Default, Clone, Copy, Debug)]
pub struct DictTagStats {
    pub total_codes: usize,
    pub short_quiet_codes: usize,
    pub short_hot_codes: usize,
    pub long_quiet_codes: usize,
    pub long_hot_codes: usize,
    pub dict_bytes_scanned: usize,
}

#[inline(always)]
fn word_has_interior_quartet(w: &[u8]) -> bool {
    if w.len() < 4 {
        return false;
    }
    let mut run = 1u8;
    let mut prev = w[0];
    for &b in &w[1..] {
        if b == prev {
            run += 1;
            if run == 4 {
                return true;
            }
        } else {
            prev = b;
            run = 1;
        }
    }
    false
}

/// Classify every OpenCells dictionary code `0..lens.len()` into `tagged_lens`:
/// - `1..=16`: `SHORT_QUIET` (bit 7 == 0)
/// - `0x80 | len` (`129..=144`): `SHORT_HOT` (bit 7 == 1)
/// - `LONG_QUIET` (`254`, bit 7 == 1): long word with zero RLE1 interaction when `state_mask == 0`
/// - `LONG_HOT` (`255`, bit 7 == 1): long word requiring byte-level RLE1 inspection
#[inline(never)]
pub fn classify_dict_rle(
    inline: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    active: &[bool; 256],
    tagged_lens: &mut Vec<u8>,
) -> DictTagStats {
    let n_codes = lens.len();
    tagged_lens.clear();
    tagged_lens.resize(n_codes, 0);
    let mut st = DictTagStats {
        total_codes: n_codes,
        ..DictTagStats::default()
    };

    // Codes 0..256 are the 256 single-byte literals (len == 1).
    let lit_end = n_codes.min(256);
    for c in 0..lit_end {
        if active[c] {
            tagged_lens[c] = 0x80 | 1;
            st.short_hot_codes += 1;
        } else {
            tagged_lens[c] = 1;
            st.short_quiet_codes += 1;
        }
    }

    // Codes 256..n_codes have length >= 2.
    for w in lit_end..n_codes {
        let len = lens[w];
        if len == LONG {
            let word = long_word(&inline[w], spelling);
            let wl = word.len();
            st.dict_bytes_scanned += wl;
            let left_hot = active[word[0] as usize] && (wl == 1 || word[0] == word[1]);
            let right_hot =
                active[word[wl - 1] as usize] && (wl == 1 || word[wl - 2] == word[wl - 1]);
            let hot = left_hot || right_hot || word_has_interior_quartet(word);
            if hot {
                tagged_lens[w] = LONG_HOT;
                st.long_hot_codes += 1;
            } else {
                tagged_lens[w] = LONG_QUIET;
                st.long_quiet_codes += 1;
            }
        } else {
            let wl = usize::from(len);
            st.dict_bytes_scanned += wl;
            let word = &inline[w][..wl];
            let left_hot = active[word[0] as usize] && (wl == 1 || word[0] == word[1]);
            let right_hot =
                active[word[wl - 1] as usize] && (wl == 1 || word[wl - 2] == word[wl - 1]);
            let hot = left_hot || right_hot || (wl >= 4 && word_has_interior_quartet(word));
            if hot {
                tagged_lens[w] = 0x80 | len;
                st.short_hot_codes += 1;
            } else {
                tagged_lens[w] = len;
                st.short_quiet_codes += 1;
            }
        }
    }
    st
}

#[derive(Default, Clone, Copy, Debug)]
pub struct VisitStats {
    pub fast_short_visits: usize,
    pub fast_long_visits: usize,
    pub slow_visits: usize,
    pub slow_bytes: usize,
    pub rle_counts_applied: usize,
}

/// Reusable arena for 96-anchor 8-lane absorbing-sentinel order recovery + direct RLE1 emission.
#[derive(Default)]
pub struct TourDirectArena {
    pub parts: Vec<Vec<u16>>,
    pub tagged_lens: Vec<u8>,
    pub exc_pos: Vec<u32>,
}

impl TourDirectArena {
    /// Phase 1: 96-anchor 8-lane absorbing-sentinel order recovery (exact single-cycle check).
    #[inline(never)]
    pub fn route(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<[usize; N_ANCHORS]> {
        let m = links.len();
        if !(N_ANCHORS..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.parts.resize_with(N_ANCHORS, Vec::new);
        for p in &mut self.parts {
            p.clear();
        }
        let at: [usize; N_ANCHORS] = std::array::from_fn(|i| (root as usize + i * m / N_ANCHORS) % m);
        let initial: [u32; N_ANCHORS] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run(
        &mut self,
        links: &[u32],
        initial: &[u32; N_ANCHORS],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; N_ANCHORS]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N_ANCHORS; N_ANCHORS];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < N_ANCHORS {
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..LANES {
                let part = owner[lane];
                if part == N_ANCHORS {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                self.parts[part].extend_from_slice(&batch[lane][..len]);
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N_ANCHORS).div_ceil(m);
                    if id >= N_ANCHORS || id * m / N_ANCHORS != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N_ANCHORS {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = N_ANCHORS;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; N_ANCHORS];
        let mut visited = [false; N_ANCHORS];
        let mut part = 0;
        for x in &mut path {
            if *visited.get(part)? {
                return None;
            }
            visited[part] = true;
            *x = part;
            part = follower[part];
        }
        (part == 0).then_some(path)
    }

    /// Baseline Phase 2: dense pre-RLE1 spelling (matched to `sentinel_tour.rs`).
    #[inline(never)]
    pub fn spell_dense(
        &self,
        path: &[usize; N_ANCHORS],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        for &fragment in path {
            for &word in &self.parts[fragment] {
                let w = word as usize;
                let len = widths[w];
                if len == LONG {
                    let value = long_word(&slots[w], long);
                    if d + value.len() > n {
                        return false;
                    }
                    out[d..d + value.len()].copy_from_slice(value);
                    d += value.len();
                } else {
                    if d >= n {
                        return false;
                    }
                    out[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(len);
                }
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    /// Joint Phase 2: direct-to-final-output sparse-count RLE1 emission with optional L2-hot
    /// 64 KiB tiled CRC-32.
    ///
    /// Returns:
    /// - `Ok(Some(crc))` on success (`crc` is final CRC-32/BZIP2 when `TILED_CRC == true`, else 0)
    /// - `Ok(None)` if the pre-RLE1 length did not match `n` (malformed cycle -> caller falls back)
    /// - `Err(ErrorKind::RunUnfinished)` if the block ends in an unfinished RLE1 quartet `aaaa`
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn spell_direct<const TILED_CRC: bool, const COUNT_STATS: bool>(
        &self,
        path: &[usize; N_ANCHORS],
        slots: &[[u8; INLINE]],
        tagged_lens: &[u8],
        long: &[u8],
        active: &[bool; 256],
        n: usize,
        k: Kernels,
        out: &mut Vec<u8>,
        stats: &mut VisitStats,
    ) -> Result<Option<u32>, ErrorKind> {
        const CRC_TILE: usize = 65_536;
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        let mut growth = 0isize;
        let mut limit = n; // invariant: limit == n + growth, out.len() >= limit + INLINE

        // Exact RLE1 state:
        // When `state_mask == 0`:
        //   need_count == false, d > 0, and either !active[out[d-1]] or (run_len == 1, last_byte == out[d-1]).
        let mut state_mask = 0x80u8;
        let mut need_count = false;
        let mut run_len = 0u8;
        let mut last_byte = 0u8;

        let mut crc_reg = !0u32;
        let mut crc_pos = 0usize;

        for &fragment in path {
            if TILED_CRC && d - crc_pos >= CRC_TILE {
                crc_reg = crc::update_with(crc_reg, &out[crc_pos..d], k);
                crc_pos = d;
            }
            for &word in &self.parts[fragment] {
                let w = word as usize;
                let tag = tagged_lens[w];
                if ((tag | state_mask) & 0x80) == 0 {
                    // FAST PATH: SHORT_QUIET (1..=16) and state_mask == 0.
                    if d >= limit {
                        return Ok(None);
                    }
                    out[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(tag);
                    if COUNT_STATS {
                        stats.fast_short_visits += 1;
                    }
                } else if tag == LONG_QUIET && state_mask == 0 {
                    // FAST LONG PATH: LONG_QUIET and state_mask == 0 -> single copy, zero RLE1 scan.
                    let value = long_word(&slots[w], long);
                    let wl = value.len();
                    if d + wl > limit {
                        return Ok(None);
                    }
                    out[d..d + wl].copy_from_slice(value);
                    d += wl;
                    if COUNT_STATS {
                        stats.fast_long_visits += 1;
                    }
                } else {
                    // COLD PATH: restore lazy state if entering from state_mask == 0.
                    if state_mask == 0 {
                        last_byte = out[d - 1];
                        run_len = 1;
                        need_count = false;
                    }
                    let slice = if tag >= LONG_QUIET {
                        long_word(&slots[w], long)
                    } else {
                        &slots[w][..usize::from(tag & 0x7F)]
                    };
                    if COUNT_STATS {
                        stats.slow_visits += 1;
                        stats.slow_bytes += slice.len();
                    }
                    for &b in slice {
                        if need_count {
                            let extra = usize::from(b);
                            growth += extra as isize - 1;
                            let new_limit = (n as isize + growth) as usize;
                            limit = new_limit;
                            let need_buf = limit + INLINE;
                            if out.len() < need_buf {
                                out.resize(need_buf, 0);
                            }
                            if d + extra > limit {
                                return Ok(None);
                            }
                            if extra > 0 {
                                out[d..d + extra].fill(last_byte);
                                d += extra;
                            }
                            need_count = false;
                            run_len = 0;
                            if COUNT_STATS {
                                stats.rle_counts_applied += 1;
                            }
                        } else {
                            if d >= limit {
                                return Ok(None);
                            }
                            out[d] = b;
                            d += 1;
                            if run_len > 0 && b == last_byte {
                                run_len += 1;
                                if run_len == 4 {
                                    need_count = true;
                                    run_len = 0;
                                }
                            } else {
                                last_byte = b;
                                run_len = 1;
                            }
                        }
                    }
                    // Transition back to CLEAN fast path whenever invariant holds.
                    if !need_count
                        && d > 0
                        && (run_len == 1 || (run_len > 0 && !active[last_byte as usize]))
                    {
                        state_mask = 0;
                    } else {
                        state_mask = 0x80;
                    }
                }
            }
        }

        if d != limit {
            return Ok(None);
        }
        if need_count {
            return Err(ErrorKind::RunUnfinished);
        }
        out.truncate(d);
        if TILED_CRC {
            if d > crc_pos {
                crc_reg = crc::update_with(crc_reg, &out[crc_pos..d], k);
            }
            Ok(Some(!crc_reg))
        } else {
            Ok(Some(0))
        }
    }

    /// Paid-Open -> Exact `island-loans-i9` `IslandTape` + `IslandCursor` constructor.
    ///
    /// Eliminates dense LF, `HashMap<Vec<u8>, usize>` excursion interning, the 209.7 MB
    /// `Cursor::classify` scan, and the `Cursor::attach` second pass:
    /// - Every OpenCells word of length `>= min_exc + 1` (`[thick_excursion, thin_byte]`) has its
    ///   thick prefix copied ONCE into `tape.pool` (zero HashMap!).
    /// - Single forward pass over `Tour`'s ordered fragments coalesces all remaining bytes into
    ///   contiguous literal islands, emits `<= 32`-byte burst commands, and splits on the fly at
    ///   accepted RLE1 count sites detected via the `RLE_HOT` dictionary filter.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn build_island_from_open(
        &mut self,
        path: &[usize; N_ANCHORS],
        slots: &[[u8; INLINE]],
        lens: &[u8],
        tagged_lens: &[u8],
        long: &[u8],
        active: &[bool; 256],
        n: usize,
        crc_expected: u32,
        min_exc: usize,
    ) -> Result<Option<(IslandTape, IslandCursor)>, ErrorKind> {
        let mut tape = IslandTape {
            n,
            crc: crc_expected,
            ..IslandTape::default()
        };
        let mut stops: Vec<(u32, u32)> = Vec::new();

        // 1. Place each reusable wide excursion (thick prefix of length >= min_exc) ONCE in pool.
        let n_codes = lens.len();
        self.exc_pos.clear();
        self.exc_pos.resize(n_codes, u32::MAX);
        for w in 256..n_codes {
            let word = if lens[w] == LONG {
                long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(lens[w])]
            };
            if word.len() >= min_exc + 1 {
                let exc_len = word.len() - 1;
                let pos = tape.pool.len() as u32;
                tape.pool.extend_from_slice(&word[..exc_len]);
                self.exc_pos[w] = pos;
            }
        }

        // Helper to emit <= 32-byte burst ops for a slice already in `tape.pool[start..end]`.
        #[inline(always)]
        fn emit_pool_range(ops: &mut Vec<u32>, mut start: usize, end: usize) {
            while start < end {
                let step = (end - start).min(32);
                ops.push(((start as u32) << 6) | (step as u32));
                start += step;
            }
        }

        // 2. Single forward pass over Tour's fragments.
        let mut lit_start = tape.pool.len();
        let mut raw_pos = 0usize;
        let mut state_mask = 0x80u8;
        let mut need_count = false;
        let mut run_len = 0u8;
        let mut last_byte = 0u8;

        for &fragment in path {
            for &word_u16 in &self.parts[fragment] {
                let w = word_u16 as usize;
                let tag = tagged_lens[w];
                let exc_p = self.exc_pos[w];

                if exc_p == u32::MAX {
                    // Entire word belongs to the current literal island.
                    let slice = if tag >= LONG_QUIET {
                        long_word(&slots[w], long)
                    } else {
                        &slots[w][..usize::from(tag & 0x7F)]
                    };
                    if ((tag | state_mask) & 0x80) == 0 || (tag == LONG_QUIET && state_mask == 0) {
                        tape.pool.extend_from_slice(slice);
                        raw_pos += slice.len();
                    } else {
                        if state_mask == 0 {
                            last_byte = *tape.pool.last().unwrap();
                            run_len = 1;
                            need_count = false;
                        }
                        for &b in slice {
                            let b_pool_pos = tape.pool.len();
                            tape.pool.push(b);
                            raw_pos += 1;
                            if need_count {
                                // Flush literal bytes strictly before count byte b.
                                emit_pool_range(&mut tape.ops, lit_start, b_pool_pos);
                                stops.push((tape.ops.len() as u32, b_pool_pos as u32));
                                lit_start = tape.pool.len();
                                need_count = false;
                                run_len = 0;
                            } else if run_len > 0 && b == last_byte {
                                run_len += 1;
                                if run_len == 4 {
                                    need_count = true;
                                    run_len = 0;
                                }
                            } else {
                                last_byte = b;
                                run_len = 1;
                            }
                        }
                        if !need_count
                            && raw_pos > 0
                            && (run_len == 1 || (run_len > 0 && !active[last_byte as usize]))
                        {
                            state_mask = 0;
                        } else {
                            state_mask = 0x80;
                        }
                    }
                } else {
                    // Word is `[wide excursion (already in pool at exc_p), trailing thin byte]`.
                    let slice = if tag >= LONG_QUIET {
                        long_word(&slots[w], long)
                    } else {
                        &slots[w][..usize::from(tag & 0x7F)]
                    };
                    let exc_len = slice.len() - 1;
                    let exc_slice = &slice[..exc_len];
                    let thin_b = slice[exc_len];

                    // Flush any accumulated literal island before referencing the excursion.
                    if lit_start < tape.pool.len() {
                        emit_pool_range(&mut tape.ops, lit_start, tape.pool.len());
                    }

                    if ((tag | state_mask) & 0x80) == 0 || (tag == LONG_QUIET && state_mask == 0) {
                        // Fast path: emit excursion commands directly from exc_p, then append thin_b.
                        let p0 = exc_p as usize;
                        emit_pool_range(&mut tape.ops, p0, p0 + exc_len);
                        lit_start = tape.pool.len();
                        tape.pool.push(thin_b);
                        raw_pos += slice.len();
                    } else {
                        if state_mask == 0 {
                            // Retrieve last pre-RLE1 byte from end of last op or pool.
                            // Wait: when state_mask == 0 and we just had a literal or excursion,
                            // we only need last_byte if exc_slice[0] could match it.
                            // Track last_byte explicitly right before exiting clean state below?
                            // Simpler: look up the last byte of the last emitted op or pool!
                            let last_op = *tape.ops.last().unwrap();
                            let lp = (last_op >> 6) as usize;
                            let ll = (last_op & 63) as usize;
                            last_byte = tape.pool[lp + ll - 1];
                            run_len = 1;
                            need_count = false;
                        }
                        // Scan excursion bytes referencing exc_p, splitting at any count byte.
                        let p0 = exc_p as usize;
                        let mut seg_start = 0usize;
                        for (j, &b) in exc_slice.iter().enumerate() {
                            raw_pos += 1;
                            if need_count {
                                emit_pool_range(&mut tape.ops, p0 + seg_start, p0 + j);
                                stops.push((tape.ops.len() as u32, (p0 + j) as u32));
                                seg_start = j + 1;
                                need_count = false;
                                run_len = 0;
                            } else if run_len > 0 && b == last_byte {
                                run_len += 1;
                                if run_len == 4 {
                                    need_count = true;
                                    run_len = 0;
                                }
                            } else {
                                last_byte = b;
                                run_len = 1;
                            }
                        }
                        if seg_start < exc_len {
                            emit_pool_range(&mut tape.ops, p0 + seg_start, p0 + exc_len);
                        }
                        // Now handle trailing thin_b in the new literal island.
                        lit_start = tape.pool.len();
                        let tb_pos = tape.pool.len();
                        tape.pool.push(thin_b);
                        raw_pos += 1;
                        if need_count {
                            stops.push((tape.ops.len() as u32, tb_pos as u32));
                            lit_start = tape.pool.len();
                            need_count = false;
                            run_len = 0;
                        } else if run_len > 0 && thin_b == last_byte {
                            run_len += 1;
                            if run_len == 4 {
                                need_count = true;
                                run_len = 0;
                            }
                        } else {
                            last_byte = thin_b;
                            run_len = 1;
                        }
                        if !need_count
                            && raw_pos > 0
                            && (run_len == 1 || (run_len > 0 && !active[last_byte as usize]))
                        {
                            state_mask = 0;
                        } else {
                            state_mask = 0x80;
                        }
                    }
                }
            }
        }

        if raw_pos != n {
            return Ok(None);
        }
        if need_count {
            return Err(ErrorKind::RunUnfinished);
        }
        if lit_start < tape.pool.len() {
            emit_pool_range(&mut tape.ops, lit_start, tape.pool.len());
        }
        tape.pool.extend_from_slice(&[0u8; 32]);
        Ok(Some((tape, IslandCursor { stops })))
    }

    /// Rescue R1 (`spell_direct_v2`): zero Pass-1 overhead (no `A_2`/`A_4` computation),
    /// register-direct 1-byte literal fast path (`w < 256` skips both `tagged_lens[w]` and
    /// `slots[w]` loads when `state_mask == 0` and `b != out[d - 1]`), relaxed `prefix_run <= 2`
    /// quietness for `w >= 256`, and optional L2-hot 64 KiB tiled CRC-32.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn spell_direct_v2<const TILED_CRC: bool, const COUNT_STATS: bool>(
        &self,
        path: &[usize; N_ANCHORS],
        slots: &[[u8; INLINE]],
        tagged_lens: &[u8],
        long: &[u8],
        n: usize,
        k: Kernels,
        out: &mut Vec<u8>,
        stats: &mut VisitStats,
    ) -> Result<Option<u32>, ErrorKind> {
        const CRC_TILE: usize = 65_536;
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        let mut growth = 0isize;
        let mut limit = n;

        // Exact RLE1 invariant when `state_mask == 0`:
        //   !need_count && d > 0 && run_len == 1 && last_byte == out[d - 1].
        let mut state_mask = 0x80u8;
        let mut need_count = false;
        let mut run_len = 0u8;
        let mut last_byte = 0u8;

        let mut crc_reg = !0u32;
        let mut crc_pos = 0usize;

        for &fragment in path {
            if TILED_CRC && d - crc_pos >= CRC_TILE {
                crc_reg = crc::update_with(crc_reg, &out[crc_pos..d], k);
                crc_pos = d;
            }
            for &word in &self.parts[fragment] {
                let w = word as usize;
                if w < 256 && state_mask == 0 {
                    // Register-direct 1-byte literal: zero `tagged_lens[w]` and `slots[w]` loads!
                    if d >= limit {
                        return Ok(None);
                    }
                    let b = w as u8;
                    let prev = out[d - 1];
                    out[d] = b;
                    d += 1;
                    if b == prev {
                        last_byte = b;
                        run_len = 2;
                        state_mask = 0x80;
                        if COUNT_STATS {
                            stats.slow_visits += 1;
                            stats.slow_bytes += 1;
                        }
                    } else if COUNT_STATS {
                        stats.fast_short_visits += 1;
                    }
                    continue;
                }
                let tag = tagged_lens[w];
                if ((tag | state_mask) & 0x80) == 0 {
                    if d >= limit {
                        return Ok(None);
                    }
                    out[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(tag);
                    if COUNT_STATS {
                        stats.fast_short_visits += 1;
                    }
                } else if tag == LONG_QUIET && state_mask == 0 {
                    let value = long_word(&slots[w], long);
                    let wl = value.len();
                    if d + wl > limit {
                        return Ok(None);
                    }
                    out[d..d + wl].copy_from_slice(value);
                    d += wl;
                    if COUNT_STATS {
                        stats.fast_long_visits += 1;
                    }
                } else {
                    if state_mask == 0 {
                        last_byte = out[d - 1];
                        run_len = 1;
                        need_count = false;
                    }
                    let slice = if tag >= LONG_QUIET {
                        long_word(&slots[w], long)
                    } else {
                        &slots[w][..usize::from(tag & 0x7F)]
                    };
                    if COUNT_STATS {
                        stats.slow_visits += 1;
                        stats.slow_bytes += slice.len();
                    }
                    for &b in slice {
                        if need_count {
                            let extra = usize::from(b);
                            growth += extra as isize - 1;
                            limit = (n as isize + growth) as usize;
                            let need_buf = limit + INLINE;
                            if out.len() < need_buf {
                                out.resize(need_buf, 0);
                            }
                            if d + extra > limit {
                                return Ok(None);
                            }
                            if extra > 0 {
                                out[d..d + extra].fill(last_byte);
                                d += extra;
                            }
                            need_count = false;
                            run_len = 0;
                            if COUNT_STATS {
                                stats.rle_counts_applied += 1;
                            }
                        } else {
                            if d >= limit {
                                return Ok(None);
                            }
                            out[d] = b;
                            d += 1;
                            if run_len > 0 && b == last_byte {
                                run_len += 1;
                                if run_len == 4 {
                                    need_count = true;
                                    run_len = 0;
                                }
                            } else {
                                last_byte = b;
                                run_len = 1;
                            }
                        }
                    }
                    state_mask = if !need_count && d > 0 && run_len == 1 {
                        0
                    } else {
                        0x80
                    };
                }
            }
        }

        if d != limit {
            return Ok(None);
        }
        if need_count {
            return Err(ErrorKind::RunUnfinished);
        }
        out.truncate(d);
        if TILED_CRC {
            if d > crc_pos {
                crc_reg = crc::update_with(crc_reg, &out[crc_pos..d], k);
            }
            Ok(Some(!crc_reg))
        } else {
            Ok(Some(0))
        }
    }

    /// Rescue R1 (`build_island_v2`): zero-`A_2` register-literal fast path for `OpenToIsland`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn build_island_v2(
        &mut self,
        path: &[usize; N_ANCHORS],
        slots: &[[u8; INLINE]],
        lens: &[u8],
        tagged_lens: &[u8],
        long: &[u8],
        n: usize,
        crc_expected: u32,
        min_exc: usize,
    ) -> Result<Option<(IslandTape, IslandCursor)>, ErrorKind> {
        let mut tape = IslandTape {
            n,
            crc: crc_expected,
            ..IslandTape::default()
        };
        let mut stops: Vec<(u32, u32)> = Vec::new();

        let n_codes = lens.len();
        self.exc_pos.clear();
        self.exc_pos.resize(n_codes, u32::MAX);
        for w in 256..n_codes {
            let word = if lens[w] == LONG {
                long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(lens[w])]
            };
            if word.len() >= min_exc + 1 {
                let exc_len = word.len() - 1;
                let pos = tape.pool.len() as u32;
                tape.pool.extend_from_slice(&word[..exc_len]);
                self.exc_pos[w] = pos;
            }
        }

        #[inline(always)]
        fn emit_pool_range(ops: &mut Vec<u32>, mut start: usize, end: usize) {
            while start < end {
                let step = (end - start).min(32);
                ops.push(((start as u32) << 6) | (step as u32));
                start += step;
            }
        }

        let mut lit_start = tape.pool.len();
        let mut raw_pos = 0usize;
        let mut state_mask = 0x80u8;
        let mut need_count = false;
        let mut run_len = 0u8;
        let mut last_byte = 0u8;

        for &fragment in path {
            for &word_u16 in &self.parts[fragment] {
                let w = word_u16 as usize;
                if w < 256 && state_mask == 0 {
                    let b = w as u8;
                    let prev = *tape.pool.last().unwrap();
                    tape.pool.push(b);
                    raw_pos += 1;
                    if b == prev {
                        last_byte = b;
                        run_len = 2;
                        state_mask = 0x80;
                    }
                    continue;
                }
                let tag = tagged_lens[w];
                let exc_p = self.exc_pos[w];

                if exc_p == u32::MAX {
                    let slice = if tag >= LONG_QUIET {
                        long_word(&slots[w], long)
                    } else {
                        &slots[w][..usize::from(tag & 0x7F)]
                    };
                    if ((tag | state_mask) & 0x80) == 0 || (tag == LONG_QUIET && state_mask == 0) {
                        tape.pool.extend_from_slice(slice);
                        raw_pos += slice.len();
                    } else {
                        if state_mask == 0 {
                            last_byte = *tape.pool.last().unwrap();
                            run_len = 1;
                            need_count = false;
                        }
                        for &b in slice {
                            let b_pool_pos = tape.pool.len();
                            tape.pool.push(b);
                            raw_pos += 1;
                            if need_count {
                                emit_pool_range(&mut tape.ops, lit_start, b_pool_pos);
                                stops.push((tape.ops.len() as u32, b_pool_pos as u32));
                                lit_start = tape.pool.len();
                                need_count = false;
                                run_len = 0;
                            } else if run_len > 0 && b == last_byte {
                                run_len += 1;
                                if run_len == 4 {
                                    need_count = true;
                                    run_len = 0;
                                }
                            } else {
                                last_byte = b;
                                run_len = 1;
                            }
                        }
                        state_mask = if !need_count && raw_pos > 0 && run_len == 1 {
                            0
                        } else {
                            0x80
                        };
                    }
                } else {
                    let slice = if tag >= LONG_QUIET {
                        long_word(&slots[w], long)
                    } else {
                        &slots[w][..usize::from(tag & 0x7F)]
                    };
                    let exc_len = slice.len() - 1;
                    let exc_slice = &slice[..exc_len];
                    let thin_b = slice[exc_len];

                    if lit_start < tape.pool.len() {
                        emit_pool_range(&mut tape.ops, lit_start, tape.pool.len());
                    }

                    if ((tag | state_mask) & 0x80) == 0 || (tag == LONG_QUIET && state_mask == 0) {
                        let p0 = exc_p as usize;
                        emit_pool_range(&mut tape.ops, p0, p0 + exc_len);
                        lit_start = tape.pool.len();
                        tape.pool.push(thin_b);
                        raw_pos += slice.len();
                    } else {
                        if state_mask == 0 {
                            let last_op = *tape.ops.last().unwrap();
                            let lp = (last_op >> 6) as usize;
                            let ll = (last_op & 63) as usize;
                            last_byte = tape.pool[lp + ll - 1];
                            run_len = 1;
                            need_count = false;
                        }
                        let p0 = exc_p as usize;
                        let mut seg_start = 0usize;
                        for (j, &b) in exc_slice.iter().enumerate() {
                            raw_pos += 1;
                            if need_count {
                                emit_pool_range(&mut tape.ops, p0 + seg_start, p0 + j);
                                stops.push((tape.ops.len() as u32, (p0 + j) as u32));
                                seg_start = j + 1;
                                need_count = false;
                                run_len = 0;
                            } else if run_len > 0 && b == last_byte {
                                run_len += 1;
                                if run_len == 4 {
                                    need_count = true;
                                    run_len = 0;
                                }
                            } else {
                                last_byte = b;
                                run_len = 1;
                            }
                        }
                        if seg_start < exc_len {
                            emit_pool_range(&mut tape.ops, p0 + seg_start, p0 + exc_len);
                        }
                        lit_start = tape.pool.len();
                        let tb_pos = tape.pool.len();
                        tape.pool.push(thin_b);
                        raw_pos += 1;
                        if need_count {
                            stops.push((tape.ops.len() as u32, tb_pos as u32));
                            lit_start = tape.pool.len();
                            need_count = false;
                            run_len = 0;
                        } else if run_len > 0 && thin_b == last_byte {
                            run_len += 1;
                            if run_len == 4 {
                                need_count = true;
                                run_len = 0;
                            }
                        } else {
                            last_byte = thin_b;
                            run_len = 1;
                        }
                        state_mask = if !need_count && raw_pos > 0 && run_len == 1 {
                            0
                        } else {
                            0x80
                        };
                    }
                }
            }
        }

        if raw_pos != n {
            return Ok(None);
        }
        if need_count {
            return Err(ErrorKind::RunUnfinished);
        }
        if lit_start < tape.pool.len() {
            emit_pool_range(&mut tape.ops, lit_start, tape.pool.len());
        }
        tape.pool.extend_from_slice(&[0u8; 32]);
        Ok(Some((tape, IslandCursor { stops })))
    }
}

/// Zero-alphabet dictionary RLE1 classifier for Rescue R1 (`spell_direct_v2` / `build_island_v2`):
/// - Codes `0..256`: `0x81` (`SHORT_HOT`, handled by register-direct `w < 256` fast path when clean).
/// - Codes `256..W` (`len >= 2`): `QUIET` iff `!interior_aaaa && prefix_run <= 2 && suffix_run == 1`.
#[inline(never)]
pub fn classify_dict_rle_v2(
    inline: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    tagged_lens: &mut Vec<u8>,
) -> DictTagStats {
    let n_codes = lens.len();
    tagged_lens.clear();
    tagged_lens.resize(n_codes, 0);
    let mut st = DictTagStats {
        total_codes: n_codes,
        ..DictTagStats::default()
    };
    let lit_end = n_codes.min(256);
    for c in 0..lit_end {
        tagged_lens[c] = 0x81;
        st.short_hot_codes += 1;
    }
    for w in lit_end..n_codes {
        let len = lens[w];
        if len == LONG {
            let word = long_word(&inline[w], spelling);
            let wl = word.len();
            st.dict_bytes_scanned += wl;
            let left_hot = wl >= 3 && word[0] == word[1] && word[1] == word[2];
            let right_hot = word[wl - 2] == word[wl - 1];
            let hot = left_hot || right_hot || word_has_interior_quartet(word);
            if hot {
                tagged_lens[w] = LONG_HOT;
                st.long_hot_codes += 1;
            } else {
                tagged_lens[w] = LONG_QUIET;
                st.long_quiet_codes += 1;
            }
        } else {
            let wl = usize::from(len);
            st.dict_bytes_scanned += wl;
            let word = &inline[w][..wl];
            let left_hot = wl >= 3 && word[0] == word[1] && word[1] == word[2];
            let right_hot = word[wl - 2] == word[wl - 1];
            let hot = left_hot || right_hot || (wl >= 4 && word_has_interior_quartet(word));
            if hot {
                tagged_lens[w] = 0x80 | len;
                st.short_hot_codes += 1;
            } else {
                tagged_lens[w] = len;
                st.short_quiet_codes += 1;
            }
        }
    }
    st
}
