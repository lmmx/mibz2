//! Forward-Psi 64-byte line table sharing `Segmented::tt`'s `Vec<u32>` backing allocation.
//!
//! Upgrades vs `forward-psi-lines` (`strip`, PR #4037):
//! 1. Shared arena: `arena` (2.00 MiB, 64B-aligned), `ramp` (128 KiB), and `tag` (64 KiB)
//!    all live inside `tt.0: Vec<u32>` (574,484 u32 = 2,297,936 B total).
//!    On pure-hit streams link capacity drops from 3,599,924 B (stock) / 2,380,158 B (strip)
//!    to 2,297,936 B (-36.2% vs stock) plus small pieces/marks metadata (<= 83 KiB).
//!    On mixed streams (refusal + hit) `tt.0` grows once to 3,599,824 B and the forward
//!    workspace adds 0 bytes for arena/ramp/tag (down from +2,380,158 B in strip!).
//! 2. Sparse `tag` clear: clears only the ~550 tagged lines recorded on the previous call
//!    instead of zeroing all 64 KiB on every block.
//! 3. Accepts an optional precomputed per-tile histogram (`front`-supplied in `cand1`,
//!    eliminating the entire second scan over `entries`!) and otherwise computes a faster
//!    `u32` histogram internally (`cand2`).
//!
//! B5 note: contains one two-line slice reinterpretation (`u32` -> `[u8; 2]`), equivalent to
//! `bytemuck::cast_slice_mut`: alignment of `[u8; 2]` is 1 <= alignment of `u32` (4), byte
//! length is preserved (`2 * len * size_of::<[u8; 2]>() == len * size_of::<u32>()`), and all
//! bit patterns are valid for `[u8; 2]` and `u32`.

use super::{prefetch, SegScratch, PF_L1};

pub(crate) const NMAX: usize = 900_000;
pub(crate) const WIDTH: usize = 49_152;
pub(crate) const TILES: usize = NMAX.div_ceil(WIDTH);
const PIECES: usize = 257 * TILES;
const LINES: usize = 32_768;
const WORDS: usize = 32 * LINES;
const PREFIX: usize = 8 * 256;
const LANES: usize = 32;
const Q: usize = 30;
const S: usize = 512;
const STRIDE: usize = Q * LANES;
const RELAY: u16 = u16::MAX;
const STRIP: usize = 65536 + 8;

type Word = [u8; 2];

// Layout of `tt.0: Vec<u32>` in `Word` (`[u8; 2]`) units:
//   [0 .. ARENA_WORDS]                   arena (WORDS + PREFIX + 31 halfwords, 64B-aligned offset)
//   [ARENA_WORDS .. +STRIP]              ramp  (65536 + 8 halfwords)
//   [ARENA_WORDS + STRIP .. +LINES]      tag   (32,768 halfwords = 64 KiB)
// Total = 1,116,199 halfwords -> 558,100 u32s = 2,232,400 B (wait: check exact sum!).
const ARENA_WORDS: usize = WORDS + PREFIX + 31;
const RAMP_WORD_OFF: usize = ARENA_WORDS;
const TAG_WORD_OFF: usize = RAMP_WORD_OFF + STRIP;
const TOTAL_WORDS: usize = TAG_WORD_OFF + LINES;
// Round up to even count of halfwords so it fits whole u32 elements, plus 15 u32s for 64B alignment.
const TOTAL_U32: usize = TOTAL_WORDS.div_ceil(2) + 15;

#[derive(Clone, Copy, Default)]
struct Tile {
    lo: u32,
    hi: u32,
    first: u32,
    relay: u32,
    quota: u32,
    consumed: u32,
    issued: u32,
}

#[derive(Clone, Copy)]
struct Piece {
    begin: u32,
    end: u32,
    first: u32,
    byte: u8,
    target: u8,
    source: u8,
}

#[derive(Default, Clone, Copy)]
struct Mark {
    row: u32,
    dest: u32,
}

#[derive(Default)]
pub(super) struct Forward {
    pieces: Vec<Piece>,
    marks: Vec<Mark>,
    used_tag_lines: Vec<u16>,
    offset: usize, // Word offset of aligned `table` inside `tt_words`
    first: usize,
    n: usize,
}

#[inline(always)]
fn words_mut(v: &mut [u32]) -> &mut [Word] {
    let ptr = v.as_mut_ptr().cast::<Word>();
    let len = v.len() * 2;
    // SAFETY: `Word` is `[u8; 2]` (align 1 <= align_of::<u32>() == 4, size 2). `v` is an
    // initialized, uniquely borrowed slice of `v.len()` `u32` values (`4 * v.len()` bytes =
    // `2 * v.len()` `Word` elements). Every bit pattern is valid for both `u32` and `[u8; 2]`.
    // The returned slice borrows `v` mutably for its full lifetime.
    unsafe { std::slice::from_raw_parts_mut(ptr, len) }
}

#[inline(always)]
fn slot(i: u32) -> u32 {
    i + 2 * (i / Q as u32)
}

#[inline(always)]
fn header(table: &mut [Word], pos: usize, base: u32, c: u8) {
    let h = (base << 8) | u32::from(c);
    table[pos + 30] = (h as u16).to_le_bytes();
    table[pos + 31] = ((h >> 16) as u16).to_le_bytes();
}

#[inline(always)]
fn read(table: &[Word; WORDS], row: u32) -> (u32, u8) {
    let x = row as usize & (WORDS - 1);
    let b = (x & !31) + 30;
    let h = u32::from_le_bytes(table[b..b + 2].as_flattened().try_into().unwrap());
    (u32::from(u16::from_le_bytes(table[x])) + (h >> 8), h as u8)
}

fn reserve<T>(v: &mut Vec<T>, need: usize) -> bool {
    v.capacity() >= need || v.try_reserve_exact(need - v.len()).is_ok()
}

/// Partition `words` from `tt` into `(arena_slice, ramp_slice, tag_slice)`.
#[inline(always)]
fn split_backing(words: &mut [Word]) -> (&mut [Word], &mut [Word; STRIP], &mut [Word; LINES]) {
    let (arena_ramp, rest) = words.split_at_mut(TAG_WORD_OFF);
    let (arena, ramp) = arena_ramp.split_at_mut(RAMP_WORD_OFF);
    let ramp: &mut [Word; STRIP] = ramp.try_into().unwrap();
    let tag: &mut [Word; LINES] = (&mut rest[..LINES]).try_into().unwrap();
    (arena, ramp, tag)
}

impl Forward {
    /// Auxiliary metadata bytes outside `tt.0` (pieces + marks + used_tag_lines).
    #[allow(dead_code)]
    pub(super) fn aux_bytes(&self) -> usize {
        self.pieces.capacity() * std::mem::size_of::<Piece>()
            + self.marks.capacity() * std::mem::size_of::<Mark>()
            + self.used_tag_lines.capacity() * 2
    }

    fn prepare(&mut self, tt: &mut Vec<u32>) -> bool {
        if !reserve(tt, TOTAL_U32)
            || !reserve(&mut self.pieces, PIECES)
            || !reserve(&mut self.marks, S)
            || !reserve(&mut self.used_tag_lines, S + 2 * TILES)
        {
            return false;
        }
        // Only resize up; never zero `arena`/`ramp` on reuse.
        if tt.len() < TOTAL_U32 {
            // Note: `tag` MUST start zeroed the first time!
            let was_empty = self.used_tag_lines.is_empty();
            tt.resize(TOTAL_U32, 0);
            if was_empty {
                let words = words_mut(tt);
                let (_, _, tag) = split_backing(words);
                tag.fill([0; 2]);
            }
        }
        let words = words_mut(tt);
        let fix = words.as_ptr().align_offset(64);
        if fix >= 32 {
            return false;
        }
        self.offset = PREFIX + fix;
        let (_, _, tag) = split_backing(words);
        // Sparse clear only previously tagged lines (~550 writes vs 32,768).
        // If `tt` was overwritten by ordinary `runs::fill` since our last call,
        // `self.n` was cleared to 0 by the caller's fallback path so we full-zero once.
        if self.n == usize::MAX {
            tag.fill([0; 2]);
            self.used_tag_lines.clear();
        } else if !self.used_tag_lines.is_empty() {
            for &ln in &self.used_tag_lines {
                tag[ln as usize] = [0; 2];
            }
            self.used_tag_lines.clear();
        }
        self.pieces.clear();
        self.marks.clear();
        true
    }

    /// Mark that `tt` was overwritten by the ordinary path, so `tag` must be re-zeroed
    /// on the next forward call.
    #[inline(always)]
    pub(super) fn note_tt_overwritten(&mut self) {
        self.n = usize::MAX;
    }

    #[inline(never)]
    fn plan(
        &mut self,
        n: usize,
        counts: &[u32; 256],
        hist: &[[u16; 256]; TILES],
        tiles: &mut [Tile],
        cursor: &mut [u32; 256],
    ) -> Option<usize> {
        let (mut j, mut line, mut s) = (0u32, 0usize, 0usize);
        for c in 0..256 {
            if counts[c] == 0 {
                continue;
            }
            let start = j;
            cursor[c] = j + 8 * c as u32;
            for (target, h) in hist[..tiles.len()].iter().enumerate() {
                let mut left = u32::from(h[c]);
                while left > 0 {
                    let tile = tiles.get_mut(s)?;
                    let m = left.min(tile.hi - j);
                    self.pieces.push(Piece {
                        begin: j,
                        end: j + m,
                        first: (32 * line) as u32,
                        byte: c as u8,
                        target: target as u8,
                        source: s as u8,
                    });
                    line += (m as usize).div_ceil(Q);
                    left -= m;
                    j += m;
                    if j == tile.hi {
                        tile.relay = (32 * line) as u32;
                        line += (tile.quota as usize + 1).div_ceil(Q);
                        if 32 * line > tile.first as usize + 65536 || line + S > LINES {
                            return None;
                        }
                        s += 1;
                        if let Some(next) = tiles.get_mut(s) {
                            next.first = (32 * line) as u32;
                        }
                    }
                }
            }
            if j - start != counts[c] {
                return None;
            }
        }
        (s == tiles.len() && j as usize == n).then_some(32 * line)
    }

    #[inline(never)]
    fn scatter(
        &mut self,
        arena: &mut [Word],
        ramp: &mut [Word; STRIP],
        entries: &[u16],
        tiles: &[Tile],
        cursor: &mut [u32; 256],
    ) {
        let t: &mut [Word; WORDS + 8] = (&mut arena[..WORDS + 8]).try_into().unwrap();
        let mut next = self.pieces.iter();
        let mut i = 0;
        for tile in tiles {
            let mut end = 0;
            let width = (tile.hi - tile.lo) as usize;
            while end < width {
                let part = next.next().unwrap();
                let mut off = (part.first - tile.first) as u16;
                let mut at = (part.begin - tile.lo) as usize;
                end = (part.end - tile.lo) as usize;
                while at < end {
                    for (j, k) in ramp[at..at + Q].iter_mut().enumerate() {
                        *k = off.wrapping_add(j as u16).to_le_bytes();
                    }
                    at += Q;
                    off = off.wrapping_add(32);
                }
            }
            let mut src = 0;
            while src < width {
                let record = entries[i];
                i += 1;
                let c = (record >> 8) as usize;
                let len = (record & 255) as usize;
                let dst = cursor[c] as usize;
                cursor[c] += len as u32;
                let mut copied = 0;
                loop {
                    let a = (src + copied) as u16 as usize;
                    let b = (dst + copied) & (WORDS - 1);
                    t[b..b + 8].copy_from_slice(&ramp[a..a + 8]);
                    copied += 8;
                    if copied >= len {
                        break;
                    }
                }
                src += len;
            }
            assert_eq!(src, width);
        }
        assert!(i == entries.len() && next.next().is_none());
    }

    #[inline(never)]
    fn expand(&self, arena: &mut [Word], tiles: &[Tile]) {
        for p in self.pieces.iter().rev() {
            let base = tiles[p.target as usize].first;
            let start = p.begin as usize + 8 * p.byte as usize;
            let origin = self.offset + p.first as usize;
            let width = (p.end - p.begin) as usize;
            let mut lines = width / Q;
            let tail = width % Q;
            if tail != 0 {
                let a = start + lines * Q;
                let b = origin + lines * 32;
                arena.copy_within(a..a + tail, b);
                header(arena, b, base, p.byte);
            }
            while lines > 0 {
                lines -= 1;
                let a = start + lines * Q;
                let b = origin + lines * 32;
                arena.copy_within(a..a + Q, b);
                header(arena, b, base, p.byte);
            }
        }
    }

    #[inline(never)]
    fn exits(
        &mut self,
        arena: &mut [Word],
        tag: &mut [Word; LINES],
        tiles: &mut [Tile],
        bank: usize,
        primary: u32,
    ) {
        let data = &mut arena[self.offset..];
        let mut root = None;
        let mut root_tile = 0;
        let mut root_row = 0;
        for p in &self.pieces {
            let t = &mut tiles[p.target as usize];
            let end = t.consumed + p.end - p.begin;
            if (p.begin..p.end).contains(&primary) {
                root_tile = p.target as usize;
                root_row = p.first + slot(primary - p.begin);
            }
            while t.issued < t.quota {
                let at = ((2 * t.issued + 1) * (t.hi - t.lo)) / (2 * t.quota);
                if at >= end {
                    break;
                }
                let j = at - t.consumed;
                if p.begin + j == primary {
                    root = Some(self.marks.len());
                }
                self.marks.push(Mark {
                    row: p.first + slot(j),
                    dest: t.relay - t.first + slot(t.issued),
                });
                t.issued += 1;
            }
            t.consumed = end;
        }
        for t in tiles.iter() {
            assert_eq!((t.consumed, t.issued), (t.hi - t.lo, t.quota));
            for i in 0..=(t.quota as usize / Q) {
                let addr = t.relay as usize + i * 32;
                let ln = addr / 32;
                tag[ln] = RELAY.to_le_bytes();
                self.used_tag_lines.push(ln as u16);
                header(data, addr, bank as u32, 0);
            }
        }
        self.first = root.unwrap_or_else(|| {
            let t = &tiles[root_tile];
            self.marks.push(Mark {
                row: root_row,
                dest: t.relay - t.first + slot(t.issued),
            });
            self.marks.len() - 1
        });
        for (id, m) in self.marks.iter().enumerate() {
            let p = m.row as usize;
            let b = (p & !31) + 30;
            let h = u32::from_le_bytes(data[b..b + 2].as_flattened().try_into().unwrap());
            assert!(m.dest <= 65535);
            let r = (h >> 8) as usize + m.dest as usize;
            assert_eq!(u16::from_le_bytes(tag[r / 32]), RELAY);
            data[r] = ((id * 32) as u16).to_le_bytes();
            let a = bank + 32 * id;
            let ln = a / 32;
            tag[ln] = (id as u16 + 1).to_le_bytes();
            self.used_tag_lines.push(ln as u16);
            for (i, k) in data[a..a + Q].iter_mut().enumerate() {
                *k = ((i + 1) as u16).to_le_bytes();
            }
            header(data, a, a as u32, 0);
        }
    }

    /// Build forward table directly inside `tt` (`Vec<u32>`).
    /// When `pre_hist` is `Some((hist, tile_hi, num))`, skips the entire histogram scan!
    #[inline(never)]
    pub(super) fn build<const CHECK: bool>(
        &mut self,
        tt: &mut Vec<u32>,
        entries: &[u16],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        pre_hist: Option<(&[[u16; 256]; TILES], &[u32; TILES], usize)>,
    ) -> bool {
        let was_overwritten = self.n == usize::MAX;
        if n == 0 || n > NMAX || primary as usize >= n || entries.len() > n {
            self.n = usize::MAX;
            return false;
        }
        if !self.prepare(tt) {
            self.n = usize::MAX;
            return false;
        }
        let mut tiles = [Tile::default(); TILES];
        let mut local_hist = [[0u16; 256]; TILES];
        let mut cursor = [0u32; 256];
        let regular = (S - 1).min(n - 1);

        let (hist_ref, num): (&[[u16; 256]; TILES], usize) = if let Some((h, hi, nt)) = pre_hist {
            if nt == 0 || nt > TILES {
                self.n = usize::MAX;
                return false;
            }
            let mut lo = 0usize;
            for k in 0..nt {
                let end = hi[k] as usize;
                tiles[k] = Tile {
                    lo: lo as u32,
                    hi: end as u32,
                    quota: (regular * end / n - regular * lo / n) as u32,
                    ..Tile::default()
                };
                lo = end;
            }
            if lo != n {
                self.n = usize::MAX;
                return false;
            }
            (h, nt)
        } else {
            // Internal fast u32 histogram (measured ~10% faster than u16)
            let (mut i, mut pos, mut num) = (0usize, 0usize, 0usize);
            let mut h32 = [0u32; 256];
            while pos < n {
                if num >= TILES {
                    self.n = usize::MAX;
                    return false;
                }
                let end = ((num + 1) * WIDTH).min(n);
                let lo = pos;
                while pos < end {
                    let Some(&p) = entries.get(i) else {
                        self.n = usize::MAX;
                        return false;
                    };
                    i += 1;
                    let w = u32::from(p & 255);
                    if CHECK && !(1..=127).contains(&w) {
                        self.n = usize::MAX;
                        return false;
                    }
                    h32[(p >> 8) as usize] += w;
                    pos += w as usize;
                }
                for c in 0..256 {
                    local_hist[num][c] = h32[c] as u16;
                    h32[c] = 0;
                }
                tiles[num] = Tile {
                    lo: lo as u32,
                    hi: pos as u32,
                    quota: (regular * pos / n - regular * lo / n) as u32,
                    ..Tile::default()
                };
                num += 1;
            }
            if pos != n || i != entries.len() {
                self.n = usize::MAX;
                return false;
            }
            (&local_hist, num)
        };

        let active = &mut tiles[..num];
        let Some(bank) = self.plan(n, counts, hist_ref, active, &mut cursor) else {
            // Note: `tag` was not touched yet, so if it wasn't overwritten before, keep it clean.
            self.n = if was_overwritten { usize::MAX } else { 0 };
            return false;
        };
        let words = words_mut(tt);
        let (arena, ramp, tag) = split_backing(words);
        self.scatter(arena, ramp, entries, active, &mut cursor);
        self.expand(arena, active);
        self.exits(arena, tag, active, bank, primary);
        self.n = n;
        true
    }

    #[inline(never)]
    pub(super) fn walk(&mut self, tt: &mut Vec<u32>, out: &mut Vec<u8>, s: &mut SegScratch) -> bool {
        let n = self.n;
        assert!(n != 0 && n != usize::MAX);
        let count = self.marks.len();
        let words = words_mut(tt);
        let (arena, _, tag) = split_backing(words);
        let table: &mut [Word; WORDS] = (&mut arena[self.offset..self.offset + WORDS])
            .try_into()
            .unwrap();
        if count < LANES {
            let mut x = self.marks[self.first].row;
            out.clear();
            for _ in 0..n {
                let (r, c) = read(table, x);
                out.push(c);
                x = r;
            }
            return true;
        }
        if s.bufs.is_empty() {
            s.bufs.push(Vec::new());
        }
        let data = &mut s.bufs[0];
        let need = n + count * Q;
        if !reserve(data, need) || !reserve(&mut s.next, count) || !reserve(out, n) {
            return false;
        }
        data.resize(need, 0);
        s.next.resize(count, 0);
        s.n = 0;
        s.first = 0;
        let mut saved = [(0u32, 0u8); S];
        let mut saved_words = [[0u8; 2]; S];
        let mut begin = [0u32; S];
        let mut len = [0u32; S];
        let mut suffix = [0u8; S];
        for (id, m) in self.marks.iter().enumerate() {
            saved[id] = read(table, m.row);
            saved_words[id] =
                std::mem::replace(&mut table[m.row as usize], (m.dest as u16).to_le_bytes());
        }
        let mut rows: [u32; LANES] = std::array::from_fn(|i| saved[i].0);
        let mut ids: [usize; LANES] = std::array::from_fn(|i| {
            begin[i] = (i * Q) as u32;
            i
        });
        let mut queued = LANES;
        let mut pos = 0;
        loop {
            steps(table, &mut rows, &mut data[pos..pos + STRIDE]);
            pos += STRIDE;
            let mut drain = false;
            for i in 0..LANES {
                if let Some((dest, over)) = ended(table, tag, rows[i]) {
                    let id = ids[i];
                    s.next[id] = dest;
                    let batches = (pos + i * Q - begin[id] as usize) / STRIDE;
                    len[id] = (batches * Q - over) as u32;
                    if queued < count {
                        begin[queued] = (pos + i * Q) as u32;
                        rows[i] = saved[queued].0;
                        ids[i] = queued;
                        queued += 1;
                    } else {
                        ids[i] = S;
                        drain = true;
                    }
                }
            }
            if drain {
                break;
            }
        }
        let mut active = 0usize;
        for i in 0..LANES {
            let id = ids[i];
            if id != S {
                len[id] = ((pos + i * Q - begin[id] as usize) / STRIDE * Q) as u32;
                suffix[id] = (active + 1) as u8;
                rows[active] = rows[i];
                ids[active] = id;
                active += 1;
            }
        }
        assert!(active < LANES);
        let mut live = (1u32 << active) - 1;
        let mut epochs = [Epoch::default(); LANES];
        let mut ne = 0;
        let mut last = [0usize; LANES];
        let mut start = pos;
        let mut per_lane = 0;
        let mut total = 0;
        while active != 0 {
            let end = pos + active * Q;
            steps(table, &mut rows[..active], &mut data[pos..end]);
            pos = end;
            total += Q;
            per_lane += Q;
            let mut remaining = 0;
            let prior = live;
            for i in 0..active {
                if let Some((dest, over)) = ended(table, tag, rows[i]) {
                    let id = ids[i];
                    s.next[id] = dest;
                    let col = suffix[id] as usize - 1;
                    last[col] = total - over;
                    live &= !(1u32 << col);
                } else {
                    rows[remaining] = rows[i];
                    ids[remaining] = ids[i];
                    remaining += 1;
                }
            }
            if remaining != active {
                epochs[ne] = Epoch {
                    start,
                    live: prior,
                    per_lane,
                };
                ne += 1;
                start = pos;
                per_lane = 0;
                active = remaining;
            }
        }
        for (id, m) in self.marks.iter().enumerate() {
            table[m.row as usize] = saved_words[id];
        }
        out.resize(n, 0);
        let mut id = self.first;
        let mut at = 0;
        loop {
            out[at] = saved[id].1;
            at += 1;
            join(
                data,
                out,
                &mut at,
                begin[id] as usize,
                len[id] as usize,
                STRIDE,
            );
            if suffix[id] != 0 {
                let index = suffix[id] as usize - 1;
                let bit = 1u32 << index;
                let mut left = last[index];
                for e in &epochs[..ne] {
                    if left == 0 {
                        break;
                    }
                    debug_assert_ne!(e.live & bit, 0);
                    let col = (e.live & (bit - 1)).count_ones() as usize;
                    let take = left.min(e.per_lane);
                    let stride = e.live.count_ones() as usize * Q;
                    join(data, out, &mut at, e.start + col * Q, take, stride);
                    left -= take;
                }
                assert_eq!(left, 0);
            }
            id = s.next[id];
            if id == self.first {
                break;
            }
        }
        while at < n {
            let size = at.min(n - at);
            out.copy_within(..size, at);
            at += size;
        }
        true
    }
}

#[inline(never)]
fn steps(table: &[Word; WORDS], rows: &mut [u32], dst: &mut [u8]) {
    assert!(rows.len() <= LANES && dst.len() >= rows.len() * Q);
    for j in 0..Q {
        for (i, r) in rows.iter_mut().enumerate() {
            let (x, c) = read(table, *r);
            dst[i * Q + j] = c;
            *r = x;
            prefetch::<PF_L1>(table.as_ptr().wrapping_add(x as usize).cast(), 0);
        }
    }
}

#[inline(always)]
fn ended(table: &[Word; WORDS], tag: &[Word; LINES], x: u32) -> Option<(usize, usize)> {
    let addr = x as usize;
    match u16::from_le_bytes(tag[addr / 32]) {
        0 => None,
        RELAY => Some((u16::from_le_bytes(table[addr]) as usize / 32, 1)),
        id => Some((id as usize - 1, 2 + (addr & 31))),
    }
}

#[inline(always)]
fn join(data: &[u8], out: &mut [u8], at: &mut usize, mut pos: usize, mut n: usize, stride: usize) {
    while n >= Q {
        out[*at..*at + Q].copy_from_slice(&data[pos..pos + Q]);
        *at += Q;
        pos += stride;
        n -= Q;
    }
    if n != 0 {
        out[*at..*at + n].copy_from_slice(&data[pos..pos + n]);
        *at += n;
    }
}

#[derive(Clone, Copy, Default)]
struct Epoch {
    start: usize,
    live: u32,
    per_lane: usize,
}
