//! Two-stage segment exits. Logical rows are in F order throughout.
//! Actual addresses are halfword offsets in the aligned arena.
#![forbid(unsafe_code)]

use super::{prefetch, SegScratch, PF_L1};

const NMAX: usize = 900_000;
const WIDTH: usize = 49_152;
const TILES: usize = NMAX.div_ceil(WIDTH);
const PIECES: usize = 257 * TILES;
const LINES: usize = 32_768;
const WORDS: usize = 32 * LINES;
const PREFIX: usize = 8 * 256;
const LANES: usize = 32;
const Q: usize = 30;
const S: usize = 512;
const STRIDE: usize = Q * LANES;
const RELAY: u16 = u16::MAX;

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
    arena: Vec<u16>,
    ramp: Vec<u16>,
    tag: Vec<u16>,
    pieces: Vec<Piece>,
    marks: Vec<Mark>,
    offset: usize,
    first: usize,
    n: usize,
}

// Conversion for a contiguous interval starting on a line boundary.
#[inline(always)]
fn slot(i: u32) -> u32 {
    i + 2 * (i / Q as u32)
}

#[inline(always)]
fn header(table: &mut [u16], pos: usize, base: u32, c: u8) {
    let h = (base << 8) | u32::from(c);
    table[pos + 30] = h as u16;
    table[pos + 31] = (h >> 16) as u16;
}

#[inline(always)]
fn read(table: &[u16; WORDS], row: u32) -> (u32, u8) {
    // The mask is redundant for valid entries. Every address test, including
    // normalisation and restoration, uses the *unmasked* value.
    let x = row as usize & (WORDS - 1);
    let h = u32::from(table[(x & !31) + 30]) | (u32::from(table[x | 31]) << 16);
    (u32::from(table[x]) + (h >> 8), h as u8)
}

fn reserve<T>(v: &mut Vec<T>, need: usize) -> bool {
    v.capacity() >= need || v.try_reserve_exact(need - v.len()).is_ok()
}

impl Forward {
    pub(super) fn bytes(&self) -> usize {
        (self.arena.capacity() + self.ramp.capacity() + self.tag.capacity()) * 2
            + self.pieces.capacity() * std::mem::size_of::<Piece>()
            + self.marks.capacity() * std::mem::size_of::<Mark>()
    }

    fn allocate(&mut self) -> bool {
        if !reserve(&mut self.arena, WORDS + PREFIX + 31)
            || !reserve(&mut self.ramp, 2048 * Q + 8)
            || !reserve(&mut self.tag, LINES)
            || !reserve(&mut self.pieces, PIECES)
            || !reserve(&mut self.marks, S)
        {
            return false;
        }
        self.arena.resize(WORDS + PREFIX + 31, 0);
        let fix = self.arena.as_ptr().align_offset(64);
        if fix >= 32 {
            return false;
        }
        self.offset = PREFIX + fix;
        if self.ramp.is_empty() {
            self.ramp
                .extend((0..(2048 * Q + 8) as u32).map(|i| slot(i) as u16));
        }
        self.tag.resize(LINES, 0);
        self.tag.fill(0);
        self.pieces.clear();
        self.marks.clear();
        true
    }

    // Number of ordinary lines in each physical tile comes from the
    // intersection of the two ordered partitions. No padding in logical F.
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

    // Fill a compact, stable bucket scatter. A constant-size store can
    // spill seven halfwords at a bucket end, hence the eight-slot gaps.
    #[inline(never)]
    fn scatter(&mut self, entries: &[u16], tiles: &[Tile], cursor: &mut [u32; 256]) {
        let mut next = self.pieces.iter();
        let mut rem = 0usize;
        let mut src = 0usize;
        let t = &mut self.arena;
        let ramp = &self.ramp;
        for &record in entries {
            let c = (record >> 8) as usize;
            let len = (record & 255) as usize;
            let mut dst = cursor[c] as usize;
            cursor[c] += len as u32;
            if len <= 8 && len <= rem {
                t[dst..dst + 8].copy_from_slice(&ramp[src..src + 8]);
                src += len;
                rem -= len;
                continue;
            }
            let mut todo = len;
            while todo != 0 {
                if rem == 0 {
                    let part = next.next().unwrap();
                    rem = (part.end - part.begin) as usize;
                    let tile = &tiles[part.source as usize];
                    src = (part.first - tile.first) as usize / 32 * Q;
                }
                let count = todo.min(rem);
                let mut copied = 0;
                while copied < count {
                    t[dst + copied..dst + copied + 8]
                        .copy_from_slice(&ramp[src + copied..src + copied + 8]);
                    copied += 8;
                }
                src += count;
                dst += count;
                rem -= count;
                todo -= count;
            }
        }
        assert!(rem == 0 && next.next().is_none());
    }

    // Expand high to low within one allocation. Each destination is at
    // or above the end of the as-yet unread prefix of the dense buckets.
    #[inline(never)]
    fn expand(&mut self, tiles: &[Tile]) {
        let data = &mut self.arena;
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
                data.copy_within(a..a + tail, b);
                header(data, b, base, p.byte);
            }
            while lines > 0 {
                lines -= 1;
                let a = start + lines * Q;
                let b = origin + lines * 32;
                data.copy_within(a..a + Q, b);
                header(data, b, base, p.byte);
            }
        }
    }

    #[inline(never)]
    fn exits(&mut self, tiles: &mut [Tile], bank: usize, primary: u32) {
        // Select 511 regular marks among the incoming positions of each
        // tile. In this order each position has exactly one real source.
        let data = &mut self.arena[self.offset..];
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
                self.tag[addr / 32] = RELAY;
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
        // The relay field identifies the next marker even if no bank
        // entry is ever read. Its distance line is independent of the tile.
        for (id, m) in self.marks.iter().enumerate() {
            let p = m.row as usize;
            let h = (u32::from(data[p | 31]) << 16) | u32::from(data[(p & !31) + 30]);
            assert!(m.dest <= 65535);
            let r = (h >> 8) as usize + m.dest as usize;
            assert_eq!(self.tag[r / 32], RELAY);
            data[r] = (id * 32) as u16;
            let a = bank + 32 * id;
            self.tag[a / 32] = id as u16 + 1;
            for (i, k) in data[a..a + Q].iter_mut().enumerate() {
                *k = (i + 1) as u16;
            }
            header(data, a, a as u32, 0);
        }
    }

    // Only the shipped front may supply CHECK=false. It certifies widths
    // in 1..=127, n and each letter count. CHECK=true tests raw records.
    #[inline(never)]
    pub(super) fn build<const CHECK: bool>(
        &mut self,
        entries: &[u16],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
    ) -> bool {
        self.n = 0;
        if n == 0 || n > NMAX || primary as usize >= n || entries.len() > n || !self.allocate() {
            return false;
        }
        let mut tiles = [Tile::default(); TILES];
        let mut hist = [[0u16; 256]; TILES];
        let mut cursor = [0u32; 256];
        let (mut i, mut pos, mut num) = (0usize, 0usize, 0usize);
        let regular = (S - 1).min(n - 1);
        while pos < n {
            let end = ((num + 1) * WIDTH).min(n);
            let lo = pos;
            let h = &mut hist[num];
            while pos < end {
                let Some(&p) = entries.get(i) else {
                    return false;
                };
                i += 1;
                let w = p & 255;
                if CHECK && !(1..=127).contains(&w) {
                    return false;
                }
                h[(p >> 8) as usize] += w;
                pos += usize::from(w);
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
            return false;
        }
        let active = &mut tiles[..num];
        let Some(bank) = self.plan(n, counts, &hist, active, &mut cursor) else {
            return false;
        };
        self.scatter(entries, active, &mut cursor);
        self.expand(active);
        self.exits(active, bank, primary);
        self.n = n;
        true
    }

    // The check harness supplies the release's LF vector. For each
    // original row r, validate Ψ[LF[r]] = r and F[LF[r]] = L[r].
    #[allow(dead_code)]
    pub(super) fn verify(&self, lf: &[u32], primary: u32) {
        assert_eq!(self.n, lf.len());
        let t: &[u16; WORDS] = self.arena[self.offset..self.offset + WORDS]
            .try_into()
            .unwrap();
        let mut labels = Vec::<u32>::with_capacity(self.n);
        for p in &self.pieces {
            assert_eq!(p.begin as usize, labels.len());
            labels.extend((0..p.end - p.begin).map(|i| p.first + slot(i)));
        }
        assert_eq!(self.n, labels.len());
        assert_eq!(labels[primary as usize], self.marks[self.first].row);
        for (r, &v) in lf.iter().enumerate() {
            let j = (v >> 8) as usize;
            assert_eq!(self.tag[labels[j] as usize / 32], 0);
            assert_eq!(read(t, labels[j]), (labels[r], v as u8), "row {r}, LF {j}");
        }
        for (i, m) in self.marks.iter().enumerate() {
            let base = read(t, m.row).0 - u32::from(t[m.row as usize]);
            let relay = base + m.dest;
            assert_eq!(self.tag[relay as usize / 32], RELAY);
            let (x, _) = read(t, relay);
            assert_eq!(self.tag[x as usize / 32] as usize, i + 1);
            assert_eq!(x % 32, 0);
        }
    }
}

// Full batches use #3509's eight-at-a-time issue order. Every address
// sees the same two independent reads. The generated bytes are forward.
#[inline(always)]
fn steps<const FULL: bool>(
    table: &[u16; WORDS],
    rows: &mut [u32; LANES],
    dst: &mut [u8],
    active: usize,
) {
    assert!(active <= LANES && dst.len() >= active * Q);
    let hint = |x| prefetch::<PF_L1>(table.as_ptr().cast(), x >> 1);
    for j in 0..Q {
        if FULL {
            macro_rules! bank {
                ($a:expr) => {{
                    let pos = $a;
                    let group = [
                        read(table, rows[pos]),
                        read(table, rows[pos + 1]),
                        read(table, rows[pos + 2]),
                        read(table, rows[pos + 3]),
                        read(table, rows[pos + 4]),
                        read(table, rows[pos + 5]),
                        read(table, rows[pos + 6]),
                        read(table, rows[pos + 7]),
                    ];
                    for k in 0..8 {
                        let (x, c) = group[k];
                        rows[pos + k] = x;
                        dst[(pos + k) * Q + j] = c;
                        hint(x);
                    }
                }};
            }
            bank!(0);
            bank!(8);
            bank!(16);
            bank!(24);
        } else {
            for i in 0..active {
                let (x, c) = read(table, rows[i]);
                rows[i] = x;
                dst[i * Q + j] = c;
                hint(x);
            }
        }
    }
}

// One redirected read when the local slot is reached, a further
// 1+k artificial reads on arrival at bank offset k. No marker byte
// is kept from this batch, since each marker is emitted separately.
#[inline(always)]
fn ended(table: &[u16; WORDS], tag: &[u16; LINES], x: u32) -> Option<(usize, usize)> {
    let addr = x as usize;
    match tag[addr / 32] {
        0 => None,
        RELAY => Some((table[addr] as usize / 32, 1)),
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

impl Forward {
    // Full-width intervals then a stable compaction at each change of
    // width, as in lf-stop-distance/stop.rs. No new segments in the tail.
    #[inline(never)]
    pub(super) fn walk(&mut self, out: &mut Vec<u8>, s: &mut SegScratch) -> bool {
        let n = self.n;
        assert!(n != 0);
        let count = self.marks.len();
        let tag: &[u16; LINES] = self.tag.as_slice().try_into().unwrap();
        let table: &mut [u16; WORDS] = (&mut self.arena[self.offset..self.offset + WORDS])
            .try_into()
            .unwrap();
        if count < LANES {
            // Only the isolated synthetic tests enter below 131,072 rows.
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
        let mut words = [0u16; S];
        let mut begin = [0u32; S];
        let mut len = [0u32; S];
        let mut suffix = [0u8; S];
        for (id, m) in self.marks.iter().enumerate() {
            saved[id] = read(table, m.row);
            words[id] = std::mem::replace(&mut table[m.row as usize], m.dest as u16);
        }
        let mut rows: [u32; LANES] = std::array::from_fn(|i| saved[i].0);
        let mut ids: [usize; LANES] = std::array::from_fn(|i| {
            begin[i] = (i * Q) as u32;
            i
        });
        let mut queued = LANES;
        let mut pos = 0;
        loop {
            steps::<true>(table, &mut rows, &mut data[pos..pos + STRIDE], LANES);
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
            steps::<false>(table, &mut rows, &mut data[pos..end], active);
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
            table[m.row as usize] = words[id];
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
        // The length of the primary cycle need not divide n. A prefix
        // of a forward repetition has the right phase even in that case.
        while at < n {
            let size = at.min(n - at);
            out.copy_within(..size, at);
            at += size;
        }
        true
    }
}
