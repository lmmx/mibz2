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

// ===========================================================================
// Rescue R2: Single-pass diagonal-only A_4 + single-branch `spell_direct_v3`
// ===========================================================================

/// Reusable scratch for `compute_a4_diag` (stores only the ~4.1% diagonal runs `L[r] == F[r]`).
#[derive(Default)]
pub struct DiagA4Scratch {
    /// Contiguous per-bucket diagonal runs: `(rel_start_in_Fb, len, cum_len_before)`.
    pub diag_runs: Vec<(u32, u32, u32)>,
}

/// Exact quartet-alphabet filter `A_4 = { b : I(bbbb) != empty }` via a single sequential sweep
/// over `records` extracting only diagonal runs `L[r] == F[r]` (~4.1% of records), followed by
/// 3 backward steps purely inside each active byte's L1d-hot diagonal run slice.
///
/// Returns `(a4, total_candidates, diag_runs_collected)`.
#[inline(never)]
pub fn compute_a4_diag(
    records: &[u16],
    counts: &[u32; 256],
    scratch: &mut DiagA4Scratch,
) -> ([bool; 256], usize, usize) {
    scratch.diag_runs.clear();
    let mut rank = [0u32; 256];
    let mut base_rank = [0u32; 256];
    let mut self_count = [0u32; 256];
    let mut diag_start = [0u32; 256];
    let mut diag_end = [0u32; 256];

    let mut fb = 0usize;
    while fb < 256 && counts[fb] == 0 {
        fb += 1;
    }
    let mut fb_start = 0u32;
    let mut fb_end = if fb < 256 { counts[fb] } else { 0 };
    if fb < 256 {
        base_rank[fb] = 0;
        diag_start[fb] = 0;
    }

    let mut pos = 0u32;
    for &rec in records {
        let c = usize::from(rec >> 8);
        let w = u32::from(rec & 0xFF);
        let end = pos + w;
        if end <= fb_end {
            if c == fb {
                let cum = self_count[fb];
                scratch.diag_runs.push((pos - fb_start, w, cum));
                self_count[fb] = cum + w;
            }
            rank[c] += w;
            pos = end;
        } else {
            let mut cur = pos;
            while cur < end {
                while fb < 256 && cur >= fb_end {
                    diag_end[fb] = scratch.diag_runs.len() as u32;
                    fb += 1;
                    while fb < 256 && counts[fb] == 0 {
                        fb += 1;
                    }
                    if fb < 256 {
                        fb_start = fb_end;
                        fb_end += counts[fb];
                        base_rank[fb] = rank[fb];
                        diag_start[fb] = scratch.diag_runs.len() as u32;
                    }
                }
                let take = end.min(fb_end) - cur;
                if c == fb {
                    let cum = self_count[fb];
                    scratch.diag_runs.push((cur - fb_start, take, cum));
                    self_count[fb] = cum + take;
                }
                rank[c] += take;
                cur += take;
            }
            pos = end;
        }
    }
    if fb < 256 {
        diag_end[fb] = scratch.diag_runs.len() as u32;
    }

    #[inline(always)]
    fn diag_count(runs_b: &[(u32, u32, u32)], x: u32) -> u32 {
        let idx = runs_b.partition_point(|r| r.0 < x);
        if idx == 0 {
            0
        } else {
            let prev = runs_b[idx - 1];
            prev.2 + (x - prev.0).min(prev.1)
        }
    }

    let mut a4 = [false; 256];
    let mut total_cands = 0usize;
    for b in 0..256 {
        let sc = self_count[b];
        if sc < 3 {
            continue;
        }
        let runs_b = &scratch.diag_runs[diag_start[b] as usize..diag_end[b] as usize];
        let base = base_rank[b];
        // Step 1: I(bb) in bucket-relative coordinates [0, counts[b]).
        let lo1 = base;
        let hi1 = base + sc;
        // Step 2: I(bbb).
        let lo2 = base + diag_count(runs_b, lo1);
        let hi2 = base + diag_count(runs_b, hi1);
        if lo2 >= hi2 {
            continue;
        }
        // Step 3: I(bbbb).
        let lo3 = base + diag_count(runs_b, lo2);
        let hi3 = base + diag_count(runs_b, hi2);
        if lo3 < hi3 {
            a4[b] = true;
            total_cands += (hi3 - lo3) as usize;
        }
    }
    (a4, total_cands, scratch.diag_runs.len())
}

/// Rescue R2 dictionary classifier (`classify_dict_rle_v3`): exact `A_4` + relaxed boundary rule.
///
/// Under clean invariant `state_mask == 0` (`!need_count && (d == 0 || !a4[last_byte] || run_len == 1)`):
/// - 1-byte literal `c in 0..256`: `SHORT_QUIET` (`1`) iff `!a4[c]`, else `SHORT_HOT` (`0x81`).
/// - Multi-byte word `w` (`len >= 2`): `QUIET` iff `!interior_aaaa(w)` AND
///   `!(a4[w[0]] && prefix_run >= 3)` AND `!(a4[w[last]] && suffix_run >= 2)`.
#[inline(never)]
pub fn classify_dict_rle_v3(
    inline: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    a4: &[bool; 256],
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
        if a4[c] {
            tagged_lens[c] = 0x81;
            st.short_hot_codes += 1;
        } else {
            tagged_lens[c] = 1;
            st.short_quiet_codes += 1;
        }
    }

    for w in lit_end..n_codes {
        let len = lens[w];
        if len == LONG {
            let word = long_word(&inline[w], spelling);
            let wl = word.len();
            st.dict_bytes_scanned += wl;
            let left_hot =
                wl >= 3 && a4[word[0] as usize] && word[0] == word[1] && word[1] == word[2];
            let right_hot = a4[word[wl - 1] as usize] && word[wl - 2] == word[wl - 1];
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
            let left_hot =
                wl >= 3 && a4[word[0] as usize] && word[0] == word[1] && word[1] == word[2];
            let right_hot = a4[word[wl - 1] as usize] && word[wl - 2] == word[wl - 1];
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

impl TourDirectArena {
    /// Rescue R2 (`spell_direct_v3`): single-branch `(tag | state_mask) < 128` hot path using
    /// exact `A_4` + relaxed prefix/suffix dictionary tags (zero `w < 256` branch, zero `out[d-1]`
    /// store-to-load stall on the fast path).
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn spell_direct_v3<const TILED_CRC: bool, const COUNT_STATS: bool>(
        &self,
        path: &[usize; N_ANCHORS],
        slots: &[[u8; INLINE]],
        tagged_lens: &[u8],
        long: &[u8],
        a4: &[bool; 256],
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

        // Clean invariant when `state_mask == 0`:
        //   !need_count && d > 0 && (run_len == 1 || (run_len > 0 && !a4[out[d - 1]])).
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
                if (tag | state_mask) < 128 {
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
                    state_mask = if !need_count
                        && d > 0
                        && (run_len == 1 || (run_len > 0 && !a4[last_byte as usize]))
                    {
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
}

// ===========================================================================
// Rescue R3: Paid Coarse-Piece Deferred Placement (`Open-Coarse-16`)
// ===========================================================================

pub const COARSE_ANCHORS: usize = 16;
const COARSE_LANES: usize = 4;
const COARSE_SLAB: usize = 4 * 1024;
const COARSE_TAG: u32 = 1 << 31;
const COARSE_MIN_ROWS: usize = 256;

/// Exact wrapping little-endian `u64` fold across unaligned piece seams (matching
/// `research/composition-probes/deferred-placement/fold.rs`). Reset per block.
#[derive(Default, Clone, Copy)]
pub struct PieceFold {
    sum: u64,
    tail: [u8; 8],
    n: usize,
}

impl PieceFold {
    #[inline]
    pub fn feed(&mut self, mut bytes: &[u8]) {
        if self.n != 0 {
            let k = (8 - self.n).min(bytes.len());
            self.tail[self.n..self.n + k].copy_from_slice(&bytes[..k]);
            self.n += k;
            if self.n < 8 {
                return;
            }
            self.sum = self.sum.wrapping_add(u64::from_le_bytes(self.tail));
            self.n = 0;
            bytes = &bytes[k..];
        }
        let mut words = bytes.chunks_exact(8);
        let mut sum = self.sum;
        for word in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(word.try_into().unwrap()));
        }
        self.sum = sum;
        let last = words.remainder();
        self.n = last.len();
        self.tail[..self.n].copy_from_slice(last);
    }

    #[inline]
    pub fn finish(self) -> u64 {
        self.tail[..self.n]
            .iter()
            .fold(self.sum, |a, &b| a.wrapping_add(u64::from(b)))
    }
}

/// Reusable 16-segment coarse-piece container (loanable directly from worker to reader).
pub struct CoarsePieces {
    pub segs: Vec<Vec<u8>>,
    pub order: [u8; COARSE_ANCHORS],
    pub num_segs: usize,
    pub skips: [usize; COARSE_ANCHORS],
    pub ends: [usize; COARSE_ANCHORS],
}

impl Default for CoarsePieces {
    fn default() -> Self {
        Self {
            segs: (0..COARSE_ANCHORS).map(|_| Vec::new()).collect(),
            order: [0; COARSE_ANCHORS],
            num_segs: 0,
            skips: [0; COARSE_ANCHORS],
            ends: [0; COARSE_ANCHORS],
        }
    }
}

impl CoarsePieces {
    pub fn clear_for_block(&mut self) {
        for s in &mut self.segs {
            s.clear();
        }
        self.num_segs = 0;
        self.skips = [0; COARSE_ANCHORS];
        self.ends = [0; COARSE_ANCHORS];
    }

    /// Set a single contiguous slice (used for non-Open / fallback blocks).
    pub fn set_single_from_slice(&mut self, data: &[u8]) {
        self.segs[0].clear();
        self.segs[0].extend_from_slice(data);
        self.order[0] = 0;
        self.num_segs = 1;
        self.skips[0] = 0;
        self.ends[0] = self.segs[0].len();
    }

    /// Total logical bytes across all active pieces.
    pub fn total_bytes(&self) -> usize {
        let mut tot = 0usize;
        for &s_u8 in &self.order[..self.num_segs] {
            let s = usize::from(s_u8);
            tot += self.ends[s].saturating_sub(self.skips[s]);
        }
        tot
    }

    /// Allocated heap bytes across all 16 segment buffers.
    pub fn capacity_bytes(&self) -> usize {
        self.segs.iter().map(|v| v.capacity()).sum()
    }

    /// Fold all active pieces into `acc` using exact per-block wrapping little-endian `u64` fold.
    #[inline]
    pub fn fold_into(&self, acc: u64) -> u64 {
        let mut f = PieceFold::default();
        for &s_u8 in &self.order[..self.num_segs] {
            let s = usize::from(s_u8);
            let a = self.skips[s];
            let b = self.ends[s];
            if a < b {
                f.feed(std::hint::black_box(&self.segs[s][a..b]));
            }
        }
        acc.wrapping_add(f.finish())
    }

    /// Gather all active pieces into one contiguous `out` buffer (control arm `Gather`).
    #[inline(never)]
    pub fn gather_into(&self, out: &mut Vec<u8>) {
        let tot = self.total_bytes();
        out.clear();
        out.reserve(tot);
        for &s_u8 in &self.order[..self.num_segs] {
            let s = usize::from(s_u8);
            let a = self.skips[s];
            let b = self.ends[s];
            if a < b {
                out.extend_from_slice(&self.segs[s][a..b]);
            }
        }
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct CoarseRleStats {
    pub total_pieces: usize,
    pub seam_crossings: usize,
    pub run_free_segs: usize,
    pub shifted_segs: usize,
}

/// Reusable 4-lane L1d-hot 4 KiB slab arena for direct 16-segment emission (zero chunk permutation,
/// zero backward tail-shift).
#[derive(Default)]
pub struct CoarseWalkArena {
    slabs: Vec<Box<[u8; COARSE_SLAB]>>,
}

impl CoarseWalkArena {
    fn take_slab(&mut self) -> Box<[u8; COARSE_SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; COARSE_SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; COARSE_SLAB]>) {
        self.slabs.push(slab);
    }

    pub fn scratch_bytes(&self) -> usize {
        self.slabs.len() * COARSE_SLAB
    }

    /// Direct 4-lane walk into `pieces.segs[0..16]`. Returns `true` iff a single exact cycle
    /// covering `n` bytes was recovered directly; `false` means caller must fall back.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn walk_into(
        &mut self,
        edges: &mut [u32],
        spelling: &[u8],
        inline: &[[u8; INLINE]],
        lens: &[u8],
        n: usize,
        mark: u32,
        bits: u32,
        pieces: &mut CoarsePieces,
    ) -> bool {
        let m = edges.len();
        if m < COARSE_MIN_ROWS
            || (mark as usize) >= m
            || lens.is_empty()
            || lens.len() - 1 > ((u32::MAX >> 1) >> bits) as usize
        {
            return false;
        }
        let anchors: [u32; COARSE_ANCHORS] = std::array::from_fn(|k| {
            let a = mark as u64 + (k as u64 * m as u64) / COARSE_ANCHORS as u64;
            (a % m as u64) as u32
        });
        for &a in &anchors {
            edges[a as usize] |= COARSE_TAG;
        }
        pieces.clear_for_block();
        let seg_hint = (n / COARSE_ANCHORS) + 4096;
        for s in &mut pieces.segs {
            if s.capacity() < seg_hint {
                s.reserve(seg_hint - s.capacity());
            }
        }

        struct CLane {
            slab: Box<[u8; COARSE_SLAB]>,
            j: u32,
            off: u16,
            seg: u8,
        }

        struct CWalk<'a> {
            edges: &'a [u32],
            spelling: &'a [u8],
            inline: &'a [[u8; INLINE]],
            lens: &'a [u8],
            bits: u32,
            mask: u32,
            pieces: &'a mut CoarsePieces,
            n: usize,
            written: usize,
            steps: usize,
            m: usize,
            anchors: [u32; COARSE_ANCHORS],
            ends: [u32; COARSE_ANCHORS],
            next: usize,
            bad: bool,
        }

        impl CWalk<'_> {
            #[cold]
            #[inline(never)]
            fn flush_slab(&mut self, lane: &mut CLane, len: usize) -> bool {
                if len == 0 {
                    return true;
                }
                if self.written + len > self.n {
                    self.bad = true;
                    lane.off = 0;
                    return false;
                }
                self.pieces.segs[usize::from(lane.seg)].extend_from_slice(&lane.slab[..len]);
                self.written += len;
                lane.off = 0;
                true
            }

            #[inline(always)]
            fn word(&mut self, lane: &mut CLane, edge: u32) {
                let code = (edge >> self.bits) as usize;
                lane.j = edge & self.mask;
                let len = self.lens[code];
                let o = usize::from(lane.off);
                if len != LONG && o <= COARSE_SLAB - INLINE {
                    lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
                    lane.off = (o + usize::from(len)) as u16;
                } else {
                    self.spill_word(lane, code, len);
                }
            }

            #[cold]
            #[inline(never)]
            fn spill_word(&mut self, lane: &mut CLane, code: usize, len: u8) {
                let mut word = if len == LONG {
                    long_word(&self.inline[code], self.spelling)
                } else {
                    &self.inline[code][..usize::from(len)]
                };
                loop {
                    let o = usize::from(lane.off);
                    let take = word.len().min(COARSE_SLAB.saturating_sub(o));
                    lane.slab[o..o + take].copy_from_slice(&word[..take]);
                    let next_o = o + take;
                    lane.off = next_o as u16;
                    word = &word[take..];
                    if next_o == COARSE_SLAB && !self.flush_slab(lane, COARSE_SLAB) {
                        return;
                    }
                    if word.is_empty() {
                        return;
                    }
                }
            }

            fn start(&mut self, lane: &mut CLane) -> bool {
                loop {
                    if self.next == COARSE_ANCHORS || self.bad || self.steps >= self.m {
                        self.bad |= self.next < COARSE_ANCHORS;
                        return false;
                    }
                    lane.seg = self.next as u8;
                    lane.off = 0;
                    self.next += 1;
                    let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !COARSE_TAG;
                    self.word(lane, edge);
                    self.steps += 1;
                    if !self.hit(lane) {
                        return !self.bad;
                    }
                }
            }

            #[inline(always)]
            fn hit(&mut self, lane: &mut CLane) -> bool {
                if self.edges[lane.j as usize] & COARSE_TAG == 0 {
                    return false;
                }
                let seg = usize::from(lane.seg);
                self.ends[seg] = lane.j;
                let off = usize::from(lane.off);
                if off > 0 {
                    self.flush_slab(lane, off);
                }
                true
            }

            #[inline(never)]
            fn run<const K: usize>(&mut self, lanes: &mut [CLane]) -> bool {
                let lanes = &mut lanes[..K];
                let edges = self.edges;
                let nw = self.lens.len().min(self.inline.len());
                let lens = &self.lens[..nw];
                let inline = &self.inline[..nw];
                let spelling = self.spelling;
                let (bits, mask) = (self.bits, self.mask);
                let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
                let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
                let iters = (self.m - self.steps) / K;
                let mut done = 0;
                let mut hit = false;
                'walk: while done < iters {
                    let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
                    if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                        hit = true;
                        break;
                    }
                    done += 1;
                    for i in 0..K {
                        let code = (e[i] >> bits) as usize;
                        j[i] = e[i] & mask;
                        let len = lens[code];
                        let o = off[i];
                        if len != LONG && o <= COARSE_SLAB - INLINE {
                            lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                            off[i] = o + usize::from(len);
                        } else if len == LONG {
                            let word = long_word(&inline[code], spelling);
                            let wlen = word.len();
                            if wlen <= COARSE_SLAB - o {
                                lanes[i].slab[o..o + wlen].copy_from_slice(word);
                                off[i] = o + wlen;
                            } else {
                                lanes[i].j = j[i];
                                lanes[i].off = o as u16;
                                self.spill_word(&mut lanes[i], code, len);
                                off[i] = usize::from(lanes[i].off);
                                if self.bad {
                                    break 'walk;
                                }
                            }
                        } else {
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.spill_word(&mut lanes[i], code, len);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    }
                }
                self.steps += K * done;
                for i in 0..K {
                    lanes[i].j = j[i];
                    lanes[i].off = off[i] as u16;
                }
                if self.bad {
                    return false;
                }
                hit || (0..K).any(|i| edges[j[i] as usize] & COARSE_TAG != 0)
            }
        }

        let mut slabs_taken: Vec<Box<[u8; COARSE_SLAB]>> =
            (0..COARSE_LANES).map(|_| self.take_slab()).collect();

        let (bad, ends) = {
            let mut w = CWalk {
                edges,
                spelling,
                inline,
                lens,
                bits,
                mask: (1 << bits) - 1,
                pieces,
                n,
                written: 0,
                steps: 0,
                m,
                anchors,
                ends: [u32::MAX; COARSE_ANCHORS],
                next: 0,
                bad: false,
            };
            let mut lanes: Vec<CLane> = Vec::with_capacity(COARSE_LANES);
            while let Some(slab) = slabs_taken.pop() {
                let mut lane = CLane {
                    slab,
                    j: 0,
                    off: 0,
                    seg: 0,
                };
                if w.start(&mut lane) {
                    lanes.push(lane);
                } else {
                    self.return_slab(lane.slab);
                }
            }
            while !lanes.is_empty() && !w.bad {
                let ok = match lanes.len() {
                    4 => w.run::<4>(&mut lanes),
                    3 => w.run::<3>(&mut lanes),
                    2 => w.run::<2>(&mut lanes),
                    _ => w.run::<1>(&mut lanes),
                };
                if !ok {
                    w.bad = true;
                    break;
                }
                let mut i = 0;
                while i < lanes.len() {
                    if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                        let retired = lanes.swap_remove(i);
                        self.return_slab(retired.slab);
                        continue;
                    }
                    i += 1;
                }
            }
            for lane in lanes {
                self.return_slab(lane.slab);
            }
            (w.bad, w.ends)
        };

        for &a in &anchors {
            edges[a as usize] &= !COARSE_TAG;
        }
        if bad {
            return false;
        }

        // Trace the marked row's cycle of segments from segment 0.
        let mut cycle_segs = [0u8; COARSE_ANCHORS];
        let mut num_cycle = 0usize;
        let mut in_cycle = [false; COARSE_ANCHORS];
        let mut seg = 0usize;
        let mut cycle_bytes = 0usize;
        let mut closed = false;
        for _ in 0..COARSE_ANCHORS {
            if in_cycle[seg] {
                break;
            }
            in_cycle[seg] = true;
            cycle_segs[num_cycle] = seg as u8;
            num_cycle += 1;
            cycle_bytes += pieces.segs[seg].len();
            if ends[seg] == mark {
                closed = true;
                break;
            }
            match anchors.iter().position(|&a| a == ends[seg]) {
                Some(next) => seg = next,
                None => break,
            }
        }
        if !closed || cycle_bytes != n {
            return false;
        }
        pieces.order = cycle_segs;
        pieces.num_segs = num_cycle;
        for &s_u8 in &cycle_segs[..num_cycle] {
            let s = usize::from(s_u8);
            pieces.skips[s] = 0;
            pieces.ends[s] = pieces.segs[s].len();
        }
        true
    }
}

/// Peek up to `max_n <= 4` bytes across subsequent segments `pieces.order[start_idx..pieces.num_segs]`.
#[inline]
fn peek_next_seg_bytes(
    pieces: &CoarsePieces,
    start_idx: usize,
    max_n: usize,
    buf: &mut [u8; 4],
) -> usize {
    let mut got = 0usize;
    for &s_u8 in &pieces.order[start_idx..pieces.num_segs] {
        let s = usize::from(s_u8);
        let skip = pieces.skips[s];
        let seg = &pieces.segs[s];
        if skip < seg.len() {
            let take = (seg.len() - skip).min(max_n - got);
            buf[got..got + take].copy_from_slice(&seg[skip..skip + take]);
            got += take;
            if got == max_n {
                break;
            }
        }
    }
    got
}

/// Consume `count` bytes from subsequent segments `pieces.order[start_idx..pieces.num_segs]`,
/// advancing their `skips`.
#[inline]
fn pop_next_seg_bytes(pieces: &mut CoarsePieces, start_idx: usize, mut count: usize) {
    for idx in start_idx..pieces.num_segs {
        let s = usize::from(pieces.order[idx]);
        let avail = pieces.segs[s].len().saturating_sub(pieces.skips[s]);
        if avail > 0 {
            let take = avail.min(count);
            pieces.skips[s] += take;
            count -= take;
            if count == 0 {
                return;
            }
        }
    }
    debug_assert_eq!(count, 0);
}

/// Expand `buf[skip..]` in place using pre-found `runs` (offsets relative to `skip`), updating
/// running CRC-32 `crc_reg` in L2-hot 64 KiB tiles. Returns `(new_skip, new_end)`.
#[inline(never)]
fn unrle_seg_in_place(
    buf: &mut Vec<u8>,
    skip: usize,
    runs: &[(u32, u8, u8)],
    stage: &mut Vec<u8>,
    crc_reg: &mut u32,
    k: Kernels,
) -> Result<(usize, usize), ErrorKind> {
    const TILE: usize = 64 << 10;
    let n = buf.len() - skip;
    if runs.is_empty() {
        *crc_reg = crc::update_with(*crc_reg, &buf[skip..], k);
        return Ok((skip, buf.len()));
    }
    let (mut grown, mut shift) = (0isize, 0isize);
    for &(_, _, extra) in runs {
        grown += extra as isize - 1;
        shift = shift.max(grown);
    }
    let shift = shift as usize;
    let final_len = (n as isize + grown) as usize;
    if shift > n {
        stage.clear();
        crate::rle::unrle(&buf[skip..], stage, k)?;
        std::mem::swap(buf, stage);
        *crc_reg = crc::update_with(*crc_reg, buf, k);
        return Ok((0, buf.len()));
    }
    let first = skip + runs[0].0 as usize;
    let orig_end = buf.len();
    if shift > 0 {
        buf.reserve(shift);
        buf.resize(orig_end + shift, 0);
        buf.copy_within(first..orig_end, first + shift);
    }
    let mut at = skip;
    let tiles = |s: &mut u32, at: &mut usize, b: &[u8], end: usize| {
        while end - *at >= TILE {
            *s = crc::update_with(*s, &b[*at..*at + TILE], k);
            *at += TILE;
        }
    };
    tiles(crc_reg, &mut at, buf, first);
    let mut src = first + shift;
    let mut dst = first;
    for &(j, c, extra) in runs {
        let from = skip + j as usize + shift;
        if from > src {
            if dst != src {
                buf.copy_within(src..from, dst);
            }
            dst += from - src;
        }
        let run = 4 + extra as usize;
        buf[dst..dst + run].fill(c);
        dst += run;
        src = from + 5;
        tiles(crc_reg, &mut at, buf, dst);
    }
    if orig_end + shift > src && dst != src {
        buf.copy_within(src..orig_end + shift, dst);
    }
    let new_end = skip + final_len;
    buf.truncate(new_end);
    if new_end > at {
        *crc_reg = crc::update_with(*crc_reg, &buf[at..new_end], k);
    }
    Ok((skip, new_end))
}

/// Exact O(1)-seam-aware AVX2 RLE1 expansion + L2-hot CRC-32 across all coarse pieces in
/// cycle order.
///
/// Handles arbitrary seam-crossing quartets (`aaaa`, `aaaaa`, `aaaabbbb`, `aaaa<0>aaa`,
/// multi-segment 1-byte bridges, and `ErrorKind::RunUnfinished`) identically to contiguous
/// `rle::unrle_in_place`.
#[inline(never)]
pub fn unrle_coarse_pieces(
    pieces: &mut CoarsePieces,
    runs: &mut Vec<(u32, u8, u8)>,
    stage: &mut Vec<u8>,
    k: Kernels,
) -> Result<(u32, CoarseRleStats), ErrorKind> {
    let mut crc_reg = !0u32;
    let mut st = CoarseRleStats::default();
    let num = pieces.num_segs;

    for idx in 0..num {
        let s = usize::from(pieces.order[idx]);
        let skip = pieces.skips[s];
        if skip >= pieces.segs[s].len() {
            pieces.ends[s] = skip;
            continue;
        }

        let (tail_run_len, tail_byte) =
            match crate::rle::probe_find_runs(&pieces.segs[s][skip..], runs, k) {
                Ok(()) => {
                    let slice = &pieces.segs[s][skip..];
                    let tail_start = runs.last().map_or(0, |&(j, _, _)| j as usize + 5);
                    let tail = &slice[tail_start..];
                    if let Some(&c) = tail.last() {
                        let mut rl = 1usize;
                        while rl < tail.len() && tail[tail.len() - 1 - rl] == c {
                            rl += 1;
                        }
                        (rl, c)
                    } else {
                        (0, 0)
                    }
                }
                Err(ErrorKind::RunUnfinished) => {
                    let c = *pieces.segs[s].last().unwrap();
                    (4, c)
                }
                Err(e) => return Err(e),
            };

        if tail_run_len == 4 {
            let mut buf = [0u8; 4];
            if peek_next_seg_bytes(pieces, idx + 1, 1, &mut buf) < 1 {
                return Err(ErrorKind::RunUnfinished);
            }
            let extra = buf[0];
            pop_next_seg_bytes(pieces, idx + 1, 1);
            let run_pos = (pieces.segs[s].len() - skip - 4) as u32;
            pieces.segs[s].push(extra);
            runs.push((run_pos, tail_byte, extra));
            st.seam_crossings += 1;
        } else if tail_run_len > 0 && idx + 1 < num {
            // Fast path: check first byte of next non-empty segment before doing full peek.
            let mut next_first = None;
            for &ns_u8 in &pieces.order[idx + 1..num] {
                let ns = usize::from(ns_u8);
                let nskip = pieces.skips[ns];
                if nskip < pieces.segs[ns].len() {
                    next_first = Some(pieces.segs[ns][nskip]);
                    break;
                }
            }
            if next_first == Some(tail_byte) {
                let need = 4 - tail_run_len;
                let mut buf = [0u8; 4];
                let avail = peek_next_seg_bytes(pieces, idx + 1, need + 1, &mut buf);
                if avail >= need && buf[..need].iter().all(|&b| b == tail_byte) {
                    if avail < need + 1 {
                        return Err(ErrorKind::RunUnfinished);
                    }
                    let extra = buf[need];
                    pop_next_seg_bytes(pieces, idx + 1, need + 1);
                    let run_pos = (pieces.segs[s].len() - skip - tail_run_len) as u32;
                    pieces.segs[s].extend_from_slice(&buf[..need + 1]);
                    runs.push((run_pos, tail_byte, extra));
                    st.seam_crossings += 1;
                }
            }
        }

        if runs.is_empty() {
            st.run_free_segs += 1;
        } else {
            st.shifted_segs += 1;
        }
        let (new_skip, new_end) =
            unrle_seg_in_place(&mut pieces.segs[s], skip, runs, stage, &mut crc_reg, k)?;
        pieces.skips[s] = new_skip;
        pieces.ends[s] = new_end;
        if new_end > new_skip {
            st.total_pieces += 1;
        }
    }

    Ok((!crc_reg, st))
}
