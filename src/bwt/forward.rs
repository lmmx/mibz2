//! `forward-fallback`: the fallback's inversion through a forward table of 16-bit offsets
//! (research/composition-probes/forward-psi-lines and fallback-forward-table-cost).
//!
//! The ordinary table (`runs::fill`) holds four bytes a row, so ten workers' tables pass a 20 MiB
//! L3. This one holds two. A row's entry is its successor's place, as an offset from a base; 30
//! entries share a 64-byte line with their base and their byte. A block is cut into tiles of
//! about 48 Ki rows of L (`Tiles`), so that a tile's successors lie within 2^16 places of its
//! base. Where a block does not fit that shape, `build` declines before it writes the table and
//! the caller takes the ordinary one.
//!
//! Everything lies in the ordinary table's own allocation, so a worker that meets both sorts of
//! block keeps one buffer and not two:
//!
//! ```text
//! halfwords  0 .. ARENA    the lines, 64-byte aligned, behind the room the scatter needs
//!            .. + STRIP    a tile's row -> offset ramp
//!            .. + LINES    a tag for each line: 0, or that a walk ends there
//! ```
//!
//! The walk starts at up to 512 marked rows and runs 32 lanes. A marked row's entry is replaced
//! for the walk by the way to its tile's relay line, whose entries lead into the mark's own bank
//! line. A lane reads those lines harmlessly until it is next looked at, every 30 steps.
//!
//! All of it is bounds-checked slices but for `words_mut`.

use super::{prefetch, SegScratch, PF_L1};

/// The most rows of a block, bzip2's own limit. (Under Miri this and the next two are small, so
/// that a block it can interpret has many tiles.)
pub(crate) const NMAX: usize = if cfg!(miri) { 16_384 } else { 900_000 };
/// Fewer rows than this fit the caches as they are
pub(crate) const NMIN: usize = if cfg!(miri) { 4_096 } else { 131_072 };
/// The rows of L in a tile, before the record that crosses its end
pub(crate) const WIDTH: usize = if cfg!(miri) { 1_024 } else { 49_152 };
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

/// The room for the lines: the rows as the scatter packs them, eight spare a byte value, and the
/// halfwords that align the first line
const ARENA: usize = WORDS + PREFIX + 31;
const TOTAL: usize = ARENA + STRIP + LINES;
/// `TOTAL` in the ordinary table's words
pub(crate) const TOTAL_U32: usize = TOTAL.div_ceil(2);

/// Each tile's histogram of L, which the MTF front counts as it writes the records
pub(crate) struct Tiles {
    pub(crate) rows: [[u16; 256]; TILES],
    /// The row each tile ends before
    pub(crate) hi: [u32; TILES],
    /// The tiles of the records beside it; 0 when they are not this histogram's
    pub(crate) count: usize,
}

impl Default for Tiles {
    fn default() -> Self {
        Tiles {
            rows: [[0; 256]; TILES],
            hi: [0; TILES],
            count: 0,
        }
    }
}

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
    /// The lines whose tag is set
    tagged: Vec<u16>,
    /// The ordinary path has written the shared buffer since the last build, tags included
    stale: bool,
    /// The first line's place in the arena
    offset: usize,
    first: usize,
}

/// The ordinary table's words as the halfwords this one is made of
#[inline(always)]
fn words_mut(v: &mut [u32]) -> &mut [Word] {
    let len = v.len() * 2;
    // SAFETY: `Word` is `[u8; 2]`: size 2, alignment 1, and every bit pattern is a value of it
    // and of `u32`. The pointer and length cover exactly `v`'s own `4 * v.len()` initialised
    // bytes (`v.len() * 2` cannot overflow: a slice holds at most `isize::MAX` bytes), and the
    // result takes over `v`'s exclusive borrow for its whole lifetime.
    unsafe { std::slice::from_raw_parts_mut(v.as_mut_ptr().cast::<Word>(), len) }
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

/// The buffer's lines, ramp and tags
#[inline(always)]
fn split(words: &mut [Word]) -> (&mut [Word], &mut [Word; STRIP], &mut [Word; LINES]) {
    let (arena, rest) = words.split_at_mut(ARENA);
    let (ramp, rest) = rest.split_at_mut(STRIP);
    (
        arena,
        ramp.try_into().unwrap(),
        (&mut rest[..LINES]).try_into().unwrap(),
    )
}

impl Forward {
    /// The ordinary path is about to write the shared buffer
    #[inline(always)]
    pub(super) fn overwritten(&mut self) {
        self.stale = true;
    }

    /// Its own buffers' sizes, for the footprint ledger (src/trace.rs)
    #[cfg(any(test, feature = "trace"))]
    pub(super) fn buffers(&self) -> Vec<crate::trace::Buffer> {
        use crate::trace::Buffer;
        if self.pieces.capacity() == 0 {
            return Vec::new();
        }
        vec![
            Buffer::of("fwd.pieces", &self.pieces),
            Buffer::of("fwd.marks", &self.marks),
            Buffer::of("fwd.tagged", &self.tagged),
        ]
    }

    /// The buffers, with every tag clear
    fn prepare(&mut self, tt: &mut Vec<u32>) -> bool {
        if !reserve(tt, TOTAL_U32)
            || !reserve(&mut self.pieces, PIECES)
            || !reserve(&mut self.marks, S)
            || !reserve(&mut self.tagged, S + 2 * TILES)
        {
            return false;
        }
        if tt.len() < TOTAL_U32 {
            tt.resize(TOTAL_U32, 0);
        }
        let words = words_mut(tt);
        let fix = words.as_ptr().align_offset(64);
        if fix >= 32 {
            return false;
        }
        self.offset = PREFIX + fix;
        let (_, _, tag) = split(words);
        // `tagged` lists what a build set, some 550 lines of 32,768
        if self.stale {
            tag.fill([0; 2]);
            self.stale = false;
        } else {
            for &line in &self.tagged {
                tag[line as usize] = [0; 2];
            }
        }
        self.tagged.clear();
        self.pieces.clear();
        self.marks.clear();
        true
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
                self.tagged.push(ln as u16);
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
            self.tagged.push(ln as u16);
            for (i, k) in data[a..a + Q].iter_mut().enumerate() {
                *k = ((i + 1) as u16).to_le_bytes();
            }
            header(data, a, a as u32, 0);
        }
    }

    /// The table of the block whose records and histogram the front left, into `tt`. Returns
    /// false, with nothing kept, where the block doesn't fit the shape.
    #[inline(never)]
    pub(super) fn build(
        &mut self,
        tt: &mut Vec<u32>,
        entries: &[u16],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        hist: &Tiles,
    ) -> bool {
        let num = hist.count;
        if !(NMIN..=NMAX).contains(&n)
            || primary as usize >= n
            || !(1..=TILES).contains(&num)
            || hist.hi[num - 1] as usize != n
            || !self.prepare(tt)
        {
            return false;
        }
        let mut tiles = [Tile::default(); TILES];
        let active = &mut tiles[..num];
        let regular = S - 1;
        let mut lo = 0;
        for (tile, &hi) in active.iter_mut().zip(&hist.hi) {
            let end = hi as usize;
            *tile = Tile {
                lo: lo as u32,
                hi,
                quota: (regular * end / n - regular * lo / n) as u32,
                ..Tile::default()
            };
            lo = end;
        }
        let mut cursor = [0u32; 256];
        let Some(bank) = self.plan(n, counts, &hist.rows, active, &mut cursor) else {
            return false;
        };
        let (arena, ramp, tag) = split(words_mut(tt));
        self.scatter(arena, ramp, entries, active, &mut cursor);
        self.expand(arena, active);
        self.exits(arena, tag, active, bank, primary);
        true
    }

    /// The block's bytes from the table `build` left, into `out`. Returns false, with nothing
    /// changed that the ordinary path relies on, where a buffer can't be had.
    #[inline(never)]
    pub(super) fn walk(
        &self,
        tt: &mut [u32],
        n: usize,
        out: &mut Vec<u8>,
        s: &mut SegScratch,
    ) -> bool {
        let count = self.marks.len();
        let (arena, _, tag) = split(words_mut(tt));
        let table: &mut [Word; WORDS] = (&mut arena[self.offset..self.offset + WORDS])
            .try_into()
            .unwrap();
        // (`S - 1` marks at least, of at least `NMIN` rows)
        assert!(count >= LANES);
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

#[cfg(test)]
pub(super) mod tests;
