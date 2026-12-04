#![forbid(unsafe_code)]

//! Controlled 3 × 4 factorial emitter suite (`#![forbid(unsafe_code)]`):
//!
//! Factor A (Emitter Architecture):
//! - `EMIT_COUPLED4` (0): Shipped `src/open/lanes.rs` coupled 4-lane forward walk
//!   (`K=4, S=16, SLAB=4096`, `<= 80 KiB` arena, chunk permute + backward tail shift).
//! - `EMIT_CHUNK8`   (1): Bounded-arena chunked decoupled chase+spell
//!   (`K=8, S=32, B=128, SLAB=2048`, `<= 82 KiB` arena, chunk permute + backward tail shift).
//! - `EMIT_TAPE8`    (2): Cycle-tape decoupled chase (`K=8->4->1, S=32`, flat `u16` tape)
//!   + in-order sequential direct-to-`out` pure-leaf speller (`0` slab copies, `0` permute/shift).
//!
//! Factor B (Word Representation & LONG Handling):
//! - `WORD_SPLIT16`     (0): Shipped `inline16: [[u8; 16]]` + `lens: [u8]` (`1..=16` inline, `copy_from_slice` LONG).
//! - `WORD_PACKED16`    (1): `PackedWord16` (byte 15 = `1..=15` or `LONG`, `lens` removed, `copy_from_slice` LONG).
//! - `WORD_PACKED16_CL` (2): `PackedWord16` + zero-`memcpy` inline 32B-chunk `LONG`.
//! - `WORD_PACKED32_CL` (3): Direct-emitted `PackedWord32` (`[u8; 32]`, byte 31 = `1..=31` or `LONG`)
//!   + zero-`memcpy` inline 32B-chunk `LONG`.

use crate::ship_open::{long_word, long_word32, repeat, INLINE, LONG};

pub const EMIT_COUPLED4: u8 = 0;
pub const EMIT_CHUNK8: u8 = 1;
pub const EMIT_TAPE8: u8 = 2;
pub const EMIT_TAPE8_V2: u8 = 3;

pub const MODE_SPLIT16: u8 = 0;
pub const MODE_PACKED16: u8 = 1;
pub const MODE_PACKED16_CL: u8 = 2;
pub const MODE_PACKED32_CL: u8 = 3;

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;
const SLAB_PAD: usize = 32;

/// Read-only view over the active word table for any of the 4 Factor-B modes.
#[derive(Clone, Copy)]
pub struct WordsView<'a> {
    pub inline16: &'a [[u8; INLINE]],
    pub lens: &'a [u8],
    pub words32: &'a [[u8; 32]],
    pub spelling: &'a [u8],
}

impl<'a> WordsView<'a> {
    #[inline(always)]
    pub fn word_count(&self, mode: u8) -> usize {
        if mode == MODE_PACKED32_CL {
            self.words32.len()
        } else {
            self.inline16.len()
        }
    }

    #[inline(always)]
    fn word_slice(&self, mode: u8, code: usize) -> &'a [u8] {
        if mode == MODE_SPLIT16 {
            let len = self.lens[code];
            if len == LONG {
                long_word(&self.inline16[code], self.spelling)
            } else {
                &self.inline16[code][..usize::from(len)]
            }
        } else if mode == MODE_PACKED32_CL {
            let w = &self.words32[code];
            let wl = w[31];
            if wl == LONG {
                long_word32(w, self.spelling)
            } else {
                &w[..usize::from(wl)]
            }
        } else {
            let w = &self.inline16[code];
            let wl = w[15];
            if wl == LONG {
                long_word(w, self.spelling)
            } else {
                &w[..usize::from(wl)]
            }
        }
    }
}

/// Exact single-cursor forward fallback for `!fits` blocks (wide, small `m`, or corrupt edges).
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_fallback<const WORD_MODE: u8>(
    edges: &[u32],
    extra: &[u32],
    words: WordsView<'_>,
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + SLAB_PAD, 0);
    let mut at = 0usize;
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    let mut j = mark;
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if wide {
            extra[j as usize] as usize
        } else {
            (edge >> bits) as usize
        };
        j = edge & mask;
        let w = words.word_slice(WORD_MODE, code);
        let take = w.len().min(n - at);
        out[at..at + take].copy_from_slice(&w[..take]);
        at += take;
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(always)]
pub fn fits_emitter(
    emitter: u8,
    wide: bool,
    word_count: usize,
    m: u32,
    bits: u32,
) -> bool {
    if wide || bits >= 31 || word_count == 0 {
        return false;
    }
    let anchors = if emitter == EMIT_COUPLED4 { 16u32 } else { 32u32 };
    let u16_ok = if emitter == EMIT_COUPLED4 {
        true
    } else {
        word_count <= (u16::MAX as usize) + 1
    };
    u16_ok
        && m >= MIN_ROWS.max(anchors)
        && word_count - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

// ============================================================================
// Reusable per-worker emitter arenas (exact scratch accounting)
// ============================================================================

#[derive(Default)]
pub struct EmitterArenas {
    pub coupled: SlabArena<4096, 4128>,
    pub chunk: ChunkArena<2048, 2080>,
    pub tape: TapeArena,
}

impl EmitterArenas {
    pub fn scratch_bytes(&self) -> usize {
        self.coupled.scratch_bytes() + self.chunk.scratch_bytes() + self.tape.scratch_bytes()
    }
}

pub struct SlabArena<const SLAB: usize, const SLAB_BUF: usize> {
    slabs: Vec<Box<[u8; SLAB_BUF]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl<const SLAB: usize, const SLAB_BUF: usize> Default for SlabArena<SLAB, SLAB_BUF> {
    fn default() -> Self {
        Self {
            slabs: Vec::new(),
            chunk_seg: Vec::new(),
            tails: Vec::new(),
            order: Vec::new(),
            visited: Vec::new(),
        }
    }
}

impl<const SLAB: usize, const SLAB_BUF: usize> SlabArena<SLAB, SLAB_BUF> {
    pub fn scratch_bytes(&self) -> usize {
        self.slabs.len() * SLAB_BUF
            + self.slabs.capacity() * std::mem::size_of::<Box<[u8; SLAB_BUF]>>()
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }

    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB_BUF]> {
        debug_assert!(SLAB_BUF >= SLAB + SLAB_PAD);
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB_BUF].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB_BUF]>) {
        self.slabs.push(slab);
    }

    fn push_tail(&mut self, bytes: &[u8], max_tails: usize) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > max_tails {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(max_tails);
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
}

pub struct ChunkArena<const SLAB: usize, const SLAB_BUF: usize> {
    slab_arena: SlabArena<SLAB, SLAB_BUF>,
    codes: Vec<u16>,
}

impl<const SLAB: usize, const SLAB_BUF: usize> Default for ChunkArena<SLAB, SLAB_BUF> {
    fn default() -> Self {
        Self {
            slab_arena: SlabArena::default(),
            codes: Vec::new(),
        }
    }
}

impl<const SLAB: usize, const SLAB_BUF: usize> ChunkArena<SLAB, SLAB_BUF> {
    pub fn scratch_bytes(&self) -> usize {
        self.slab_arena.scratch_bytes() + self.codes.capacity() * 2
    }
}

const TAPE_ANCHORS: usize = 32;

pub struct TapeArena {
    tape: Vec<u16>,
    seg_runs: [Vec<(u32, u16)>; TAPE_ANCHORS],
}

impl Default for TapeArena {
    fn default() -> Self {
        Self {
            tape: Vec::new(),
            seg_runs: std::array::from_fn(|_| Vec::new()),
        }
    }
}

impl TapeArena {
    pub fn scratch_bytes(&self) -> usize {
        let runs: usize = self
            .seg_runs
            .iter()
            .map(|v| v.capacity() * std::mem::size_of::<(u32, u16)>())
            .sum();
        self.tape.capacity() * 2 + runs
    }
}

// ============================================================================
// Shared in-place slab chunk permutation + backward tail shift (verbatim lanes.rs)
// ============================================================================

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn assemble_slabs<const ANCHORS: usize, const SLAB: usize, const SLAB_BUF: usize>(
    arena: &mut SlabArena<SLAB, SLAB_BUF>,
    anchors: &[u32; ANCHORS],
    ends: &[u32; ANCHORS],
    tail_span: &[(u32, u16); ANCHORS],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let mut cycle = [0usize; ANCHORS];
    let mut cycle_len = 0usize;
    let mut seen = 0u64;
    let mut seg = 0usize;
    loop {
        if seen & (1u64 << seg) != 0 {
            return false;
        }
        seen |= 1u64 << seg;
        cycle[cycle_len] = seg;
        cycle_len += 1;
        let end = ends[seg];
        if end == anchors[0] {
            break;
        }
        let Some(next_seg) = anchors.iter().position(|&a| a == end) else {
            return false;
        };
        seg = next_seg;
    }

    let mut seg_chunks = [0usize; ANCHORS];
    for &owner in &arena.chunk_seg {
        seg_chunks[usize::from(owner)] += 1;
    }
    let mut keep_chunks = 0usize;
    let mut cycle_bytes = 0usize;
    for &s in &cycle[..cycle_len] {
        keep_chunks += seg_chunks[s];
        cycle_bytes += seg_chunks[s] * SLAB + usize::from(tail_span[s].1);
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        return false;
    }

    let mut seg_rank = [usize::MAX; ANCHORS];
    let mut seg_start = [0usize; ANCHORS];
    let mut pos = 0usize;
    for (rank, &s) in cycle[..cycle_len].iter().enumerate() {
        seg_rank[s] = rank;
        seg_start[s] = pos;
        pos += seg_chunks[s];
    }

    let total_chunks = arena.chunk_seg.len();
    arena.order.resize(total_chunks, 0);
    let mut cursor = seg_start;
    let mut dead_pos = keep_chunks;
    for (src, &owner) in arena.chunk_seg.iter().enumerate() {
        let s = usize::from(owner);
        if seg_rank[s] != usize::MAX {
            arena.order[cursor[s]] = src as u16;
            cursor[s] += 1;
        } else {
            arena.order[dead_pos] = src as u16;
            dead_pos += 1;
        }
    }

    let mut tmp = arena.take_slab();
    arena.visited.resize(total_chunks, false);
    for i in 0..keep_chunks {
        if arena.visited[i] || usize::from(arena.order[i]) == i {
            arena.visited[i] = true;
            continue;
        }
        tmp[..SLAB].copy_from_slice(&out[i * SLAB..(i + 1) * SLAB]);
        let mut cur = i;
        loop {
            arena.visited[cur] = true;
            let src = usize::from(arena.order[cur]);
            if src == i {
                out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(&tmp[..SLAB]);
                break;
            }
            out.copy_within(src * SLAB..(src + 1) * SLAB, cur * SLAB);
            cur = src;
        }
    }
    arena.return_slab(tmp);

    out.resize(cycle_bytes, 0);
    let mut dst_end = cycle_bytes;
    let mut chunk_end = keep_chunks;
    for &s in cycle[..cycle_len].iter().rev() {
        let (t_off, t_len) = tail_span[s];
        let t_len = usize::from(t_len);
        if t_len > 0 {
            let t_off = t_off as usize;
            out[dst_end - t_len..dst_end].copy_from_slice(&arena.tails[t_off..t_off + t_len]);
            dst_end -= t_len;
        }
        let n_chunks = seg_chunks[s];
        if n_chunks > 0 {
            let src_start = (chunk_end - n_chunks) * SLAB;
            let src_end = chunk_end * SLAB;
            let dst_start = dst_end - n_chunks * SLAB;
            if dst_start != src_start {
                out.copy_within(src_start..src_end, dst_start);
            }
            dst_end = dst_start;
            chunk_end -= n_chunks;
        }
    }
    debug_assert_eq!(dst_end, 0);
    repeat(n, out);
    true
}

// ============================================================================
// E0: Coupled 4-lane forward walk (exact mirror of src/open/lanes.rs)
// ============================================================================

struct SlabLane<const SLAB_BUF: usize> {
    slab: Box<[u8; SLAB_BUF]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct CoupledWalk<'a, const WORD_MODE: u8> {
    edges: &'a [u32],
    words: WordsView<'a>,
    bits: u32,
    mask: u32,
    arena: &'a mut SlabArena<4096, 4128>,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; 16],
    ends: [u32; 16],
    tail_span: [(u32, u16); 16],
    next: usize,
    bad: bool,
}

impl<const WORD_MODE: u8> CoupledWalk<'_, WORD_MODE> {
    const SLAB: usize = 4096;
    const ANCHORS: usize = 16;

    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut SlabLane<4128>) -> bool {
        if self.out.len() + Self::SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize
        {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&lane.slab[..Self::SLAB]);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut SlabLane<4128>, code: usize) {
        let mut word = self.words.word_slice(WORD_MODE, code);
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(Self::SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == Self::SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut SlabLane<4128>, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let o = usize::from(lane.off);
        if WORD_MODE == MODE_SPLIT16 {
            let len = self.words.lens[code];
            if len != LONG && o <= Self::SLAB - INLINE {
                lane.slab[o..o + INLINE].copy_from_slice(&self.words.inline16[code]);
                lane.off = (o + usize::from(len)) as u16;
                return;
            }
        } else if WORD_MODE == MODE_PACKED32_CL {
            let w = &self.words.words32[code];
            let wl = w[31];
            if wl < 32 && o <= Self::SLAB - 32 {
                lane.slab[o..o + 32].copy_from_slice(w);
                lane.off = (o + usize::from(wl)) as u16;
                return;
            }
        } else {
            let w = &self.words.inline16[code];
            let wl = w[15];
            if wl < 16 && o <= Self::SLAB - INLINE {
                lane.slab[o..o + INLINE].copy_from_slice(w);
                lane.off = (o + usize::from(wl)) as u16;
                return;
            }
        }
        self.spill_word(lane, code);
    }

    fn start(&mut self, lane: &mut SlabLane<4128>) -> bool {
        loop {
            if self.next == Self::ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < Self::ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut SlabLane<4128>) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == Self::SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off], Self::ANCHORS * Self::SLAB) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [SlabLane<4128>]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let spelling = self.words.spelling;
        let sp_len = spelling.len();
        let inline16 = self.words.inline16;
        let lens = self.words.lens;
        let words32 = self.words.words32;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0usize;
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
                let o = off[i];
                if WORD_MODE == MODE_SPLIT16 {
                    let len = lens[code];
                    if len != LONG && o <= Self::SLAB - INLINE {
                        lanes[i].slab[o..o + INLINE].copy_from_slice(&inline16[code]);
                        off[i] = o + usize::from(len);
                    } else if len == LONG {
                        let word = long_word(&inline16[code], spelling);
                        let wlen = word.len();
                        if wlen <= Self::SLAB - o {
                            lanes[i].slab[o..o + wlen].copy_from_slice(word);
                            off[i] = o + wlen;
                        } else {
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.spill_word(&mut lanes[i], code);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else if WORD_MODE == MODE_PACKED16 {
                    let w = &inline16[code];
                    let wl = w[15];
                    if wl < 16 && o <= Self::SLAB - INLINE {
                        lanes[i].slab[o..o + INLINE].copy_from_slice(w);
                        off[i] = o + usize::from(wl);
                    } else if wl == LONG {
                        let word = long_word(w, spelling);
                        let wlen = word.len();
                        if wlen <= Self::SLAB - o {
                            lanes[i].slab[o..o + wlen].copy_from_slice(word);
                            off[i] = o + wlen;
                        } else {
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.spill_word(&mut lanes[i], code);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else if WORD_MODE == MODE_PACKED16_CL {
                    let w = &inline16[code];
                    let wl = w[15];
                    if wl < 16 && o < Self::SLAB {
                        lanes[i].slab[o..o + INLINE].copy_from_slice(w);
                        let next_o = o + usize::from(wl);
                        if next_o < Self::SLAB {
                            off[i] = next_o;
                        } else {
                            // Crossed slab boundary: re-emit cleanly via spill_word from `o`.
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.spill_word(&mut lanes[i], code);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    } else if wl == LONG {
                        let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                        let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                        let wlen = end.saturating_sub(start);
                        if o + wlen < Self::SLAB && end + 32 <= sp_len {
                            let mut s = start;
                            let mut d = o;
                            let target = o + wlen;
                            while d < target {
                                lanes[i].slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                                s += 32;
                                d += 32;
                            }
                            off[i] = target;
                        } else {
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.spill_word(&mut lanes[i], code);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    debug_assert_eq!(WORD_MODE, MODE_PACKED32_CL);
                    let w = &words32[code];
                    let wl = w[31];
                    if wl < 32 && o + usize::from(wl) < Self::SLAB {
                        lanes[i].slab[o..o + 32].copy_from_slice(w);
                        off[i] = o + usize::from(wl);
                    } else if wl == LONG {
                        let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                        let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                        let wlen = end.saturating_sub(start);
                        if o + wlen < Self::SLAB && end + 32 <= sp_len {
                            let mut s = start;
                            let mut d = o;
                            let target = o + wlen;
                            while d < target {
                                lanes[i].slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                                s += 32;
                                d += 32;
                            }
                            off[i] = target;
                        } else {
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.spill_word(&mut lanes[i], code);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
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
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_coupled4<const WORD_MODE: u8>(
    edges: &mut [u32],
    words: WordsView<'_>,
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut SlabArena<4096, 4128>,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    let anchors: [u32; 16] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / 16u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    let mut active: Vec<SlabLane<4128>> = Vec::with_capacity(4);
    for _ in 0..4 {
        active.push(SlabLane {
            slab: arena.take_slab(),
            j: 0,
            off: 0,
            seg: 0,
        });
    }

    let mut w = CoupledWalk::<WORD_MODE> {
        edges,
        words,
        bits,
        mask: (1u32 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [0; 16],
        tail_span: [(0, 0); 16],
        next: 0,
        bad: false,
    };

    let mut alive = 4usize;
    let mut idx = 0usize;
    while idx < alive {
        if w.start(&mut active[idx]) {
            idx += 1;
        } else {
            alive -= 1;
            active.swap(idx, alive);
        }
    }

    while alive > 0 && !w.bad {
        let ok = match alive {
            4 => w.run::<4>(&mut active),
            3 => w.run::<3>(&mut active),
            2 => w.run::<2>(&mut active),
            1 => w.run::<1>(&mut active),
            _ => unreachable!(),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < alive {
            if w.hit(&mut active[i]) && !w.start(&mut active[i]) {
                alive -= 1;
                active.swap(i, alive);
            } else {
                i += 1;
            }
        }
    }

    let ok = !w.bad && w.next == 16 && w.steps <= m;
    let ends = w.ends;
    let tail_span = w.tail_span;
    for lane in active {
        arena.return_slab(lane.slab);
    }

    let assembled = ok && assemble_slabs::<16, 4096, 4128>(arena, &anchors, &ends, &tail_span, n, out);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if !assembled {
        emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
    }
}

// ============================================================================
// E1: Bounded-arena chunked decoupled walk (K=8, S=32, B=128, SLAB=2048, <=82 KiB)
// ============================================================================

/// Pure-leaf slab speller over a `u16` code batch (`SLAB = 2048`, `slab.len() == SLAB + 32`).
/// Returns the number of codes consumed; stops on slab full (`*off >= SLAB`) or boundary-crossing LONG.
#[inline(never)]
fn spell_slab_leaf<const WORD_MODE: u8, const SLAB: usize>(
    codes: &[u16],
    words: WordsView<'_>,
    slab: &mut [u8],
    off: &mut usize,
) -> usize {
    debug_assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut o = *off;
    let mut i = 0usize;
    let clen = codes.len();
    let sp = words.spelling;
    let sp_len = sp.len();

    if WORD_MODE == MODE_SPLIT16 {
        let lens = words.lens;
        let inline = words.inline16;
        while i < clen && o <= SLAB - INLINE {
            let c = usize::from(codes[i]);
            let len = lens[c];
            if len != LONG {
                slab[o..o + INLINE].copy_from_slice(&inline[c]);
                o += usize::from(len);
                i += 1;
            } else {
                let w = long_word(&inline[c], sp);
                let wl = w.len();
                if o + wl <= SLAB {
                    slab[o..o + wl].copy_from_slice(w);
                    o += wl;
                    i += 1;
                } else {
                    break;
                }
            }
        }
    } else if WORD_MODE == MODE_PACKED16 {
        let inline = words.inline16;
        while i < clen && o <= SLAB - INLINE {
            let w = &inline[usize::from(codes[i])];
            let wl = w[15];
            if wl < 16 {
                slab[o..o + INLINE].copy_from_slice(w);
                o += usize::from(wl);
                i += 1;
            } else {
                let long = long_word(w, sp);
                let l = long.len();
                if o + l <= SLAB {
                    slab[o..o + l].copy_from_slice(long);
                    o += l;
                    i += 1;
                } else {
                    break;
                }
            }
        }
    } else if WORD_MODE == MODE_PACKED16_CL {
        let inline = words.inline16;
        while i < clen && o <= SLAB - INLINE {
            let w = &inline[usize::from(codes[i])];
            let wl = w[15];
            if wl < 16 {
                slab[o..o + INLINE].copy_from_slice(w);
                o += usize::from(wl);
                i += 1;
            } else {
                let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                let wlen = end.saturating_sub(start);
                if o + wlen <= SLAB && end + 32 <= sp_len {
                    let mut s = start;
                    let mut d = o;
                    let target = o + wlen;
                    while d < target {
                        slab[d..d + 32].copy_from_slice(&sp[s..s + 32]);
                        s += 32;
                        d += 32;
                    }
                    o = target;
                    i += 1;
                } else {
                    break;
                }
            }
        }
    } else {
        debug_assert_eq!(WORD_MODE, MODE_PACKED32_CL);
        let words32 = words.words32;
        while i < clen && o <= SLAB - 32 {
            let w = &words32[usize::from(codes[i])];
            let wl = w[31];
            if wl < 32 {
                slab[o..o + 32].copy_from_slice(w);
                o += usize::from(wl);
                i += 1;
            } else {
                let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                let wlen = end.saturating_sub(start);
                if o + wlen <= SLAB && end + 32 <= sp_len {
                    let mut s = start;
                    let mut d = o;
                    let target = o + wlen;
                    while d < target {
                        slab[d..d + 32].copy_from_slice(&sp[s..s + 32]);
                        s += 32;
                        d += 32;
                    }
                    o = target;
                    i += 1;
                } else {
                    break;
                }
            }
        }
    }
    *off = o;
    i
}

struct ChunkWalk<'a, const WORD_MODE: u8> {
    edges: &'a [u32],
    words: WordsView<'a>,
    bits: u32,
    mask: u32,
    arena: &'a mut SlabArena<2048, 2080>,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; 32],
    ends: [u32; 32],
    tail_span: [(u32, u16); 32],
    next: usize,
    bad: bool,
}

impl<const WORD_MODE: u8> ChunkWalk<'_, WORD_MODE> {
    const SLAB: usize = 2048;
    const ANCHORS: usize = 32;

    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut SlabLane<2080>) -> bool {
        if self.out.len() + Self::SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize
        {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&lane.slab[..Self::SLAB]);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut SlabLane<2080>, code: usize) {
        let mut word = self.words.word_slice(WORD_MODE, code);
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(Self::SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == Self::SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    #[inline(always)]
    fn spell_batch(&mut self, lane: &mut SlabLane<2080>, mut rem: &[u16]) {
        let mut o = usize::from(lane.off);
        while !rem.is_empty() {
            let done = spell_slab_leaf::<WORD_MODE, 2048>(rem, self.words, &mut *lane.slab, &mut o);
            rem = &rem[done..];
            if o == Self::SLAB {
                lane.off = o as u16;
                if !self.flush_full_chunk(lane) {
                    return;
                }
                o = 0;
            } else if let Some(&c16) = rem.first() {
                lane.off = o as u16;
                self.spill_word(lane, usize::from(c16));
                if self.bad {
                    return;
                }
                o = usize::from(lane.off);
                rem = &rem[1..];
            }
        }
        lane.off = o as u16;
        if o == Self::SLAB {
            self.flush_full_chunk(lane);
        }
    }

    fn start(&mut self, lane: &mut SlabLane<2080>) -> bool {
        loop {
            if self.next == Self::ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < Self::ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            let code = (edge >> self.bits) as u16;
            lane.j = edge & self.mask;
            self.spell_batch(lane, &[code]);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut SlabLane<2080>) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == Self::SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off], Self::ANCHORS * Self::SLAB) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn chase_batch<const K: usize, const B: usize>(
        edges: &[u32],
        j: &mut [u32; K],
        bits: u32,
        mask: u32,
        lim: usize,
        codes: &mut [u16],
    ) -> (usize, usize) {
        let mut t = 0usize;
        while t < lim {
            for i in 0..K {
                let e = edges[j[i] as usize];
                if (e as i32) < 0 {
                    return (t, i);
                }
                j[i] = e & mask;
                codes[i * B + t] = (e >> bits) as u16;
            }
            t += 1;
        }
        (t, K)
    }

    #[inline(never)]
    fn run_decoupled<const K: usize, const B: usize>(
        &mut self,
        lanes: &mut [SlabLane<2080>],
        codes_buf: &mut [u16],
    ) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let iters = (self.m - self.steps) / K;
        let mut done = 0usize;
        let mut extra_steps = 0usize;
        let mut hit = false;
        let codes = &mut codes_buf[..K * B];

        while done < iters {
            let lim = B.min(iters - done);
            let (t, hit_lane) = Self::chase_batch::<K, B>(edges, &mut j, bits, mask, lim, codes);
            if t > 0 || hit_lane < K {
                done += t;
                if hit_lane < K {
                    hit = true;
                    extra_steps += hit_lane;
                }
                for i in 0..K {
                    let cnt = if i < hit_lane && hit_lane < K {
                        t + 1
                    } else {
                        t
                    };
                    if cnt > 0 {
                        self.spell_batch(&mut lanes[i], &codes[i * B..i * B + cnt]);
                        if self.bad {
                            break;
                        }
                    }
                }
                if self.bad {
                    break;
                }
            }
            if hit {
                break;
            }
        }
        self.steps += K * done + extra_steps;
        for i in 0..K {
            lanes[i].j = j[i];
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_chunk8<const WORD_MODE: u8>(
    edges: &mut [u32],
    words: WordsView<'_>,
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut ChunkArena<2048, 2080>,
    out: &mut Vec<u8>,
) {
    const K_MAX: usize = 8;
    const B: usize = 128;
    let m = edges.len();
    let anchors: [u32; 32] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / 32u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.slab_arena.reset();
    if arena.codes.len() < K_MAX * B {
        arena.codes.resize(K_MAX * B, 0);
    }
    out.clear();
    let mut active: Vec<SlabLane<2080>> = Vec::with_capacity(K_MAX);
    for _ in 0..K_MAX {
        active.push(SlabLane {
            slab: arena.slab_arena.take_slab(),
            j: 0,
            off: 0,
            seg: 0,
        });
    }

    let mut w = ChunkWalk::<WORD_MODE> {
        edges,
        words,
        bits,
        mask: (1u32 << bits) - 1,
        arena: &mut arena.slab_arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [0; 32],
        tail_span: [(0, 0); 32],
        next: 0,
        bad: false,
    };

    let mut alive = K_MAX;
    let mut idx = 0usize;
    while idx < alive {
        if w.start(&mut active[idx]) {
            idx += 1;
        } else {
            alive -= 1;
            active.swap(idx, alive);
        }
    }

    while alive > 0 && !w.bad {
        let ok = match alive {
            8 => w.run_decoupled::<8, B>(&mut active, &mut arena.codes),
            7 => w.run_decoupled::<7, B>(&mut active, &mut arena.codes),
            6 => w.run_decoupled::<6, B>(&mut active, &mut arena.codes),
            5 => w.run_decoupled::<5, B>(&mut active, &mut arena.codes),
            4 => w.run_decoupled::<4, B>(&mut active, &mut arena.codes),
            3 => w.run_decoupled::<3, B>(&mut active, &mut arena.codes),
            2 => w.run_decoupled::<2, B>(&mut active, &mut arena.codes),
            1 => w.run_decoupled::<1, B>(&mut active, &mut arena.codes),
            _ => unreachable!(),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < alive {
            if w.hit(&mut active[i]) && !w.start(&mut active[i]) {
                alive -= 1;
                active.swap(i, alive);
            } else {
                i += 1;
            }
        }
    }

    let ok = !w.bad && w.next == 32 && w.steps <= m;
    let ends = w.ends;
    let tail_span = w.tail_span;
    for lane in active {
        arena.slab_arena.return_slab(lane.slab);
    }

    let assembled = ok
        && assemble_slabs::<32, 2048, 2080>(&mut arena.slab_arena, &anchors, &ends, &tail_span, n, out);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if !assembled {
        emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
    }
}

// ============================================================================
// E2: Cycle-tape decoupled chase (K=8->4->1, S=32) + direct-to-`out` sequential leaf
// ============================================================================

/// Phase A batch chase into flat `tape` for `K` active lanes (`K` in {8, 4, 1}).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn chase_tape_k<const K: usize, const B: usize>(
    edges: &[u32],
    j: &mut [u32; 8],
    seg: &[u8; 8],
    bits: u32,
    mask: u32,
    lim: usize,
    tape: &mut [u16],
    tape_pos: &mut usize,
    seg_runs: &mut [Vec<(u32, u16)>; TAPE_ANCHORS],
) -> (usize, usize) {
    let base = *tape_pos;
    // Reserve K * lim slots contiguously in `tape`, lane `i` occupies `[base + i*lim .. base + (i+1)*lim]`.
    let mut t = 0usize;
    let mut hit_lane = K;
    'chase: while t < lim {
        for i in 0..K {
            let e = edges[j[i] as usize];
            if (e as i32) < 0 {
                hit_lane = i;
                break 'chase;
            }
            j[i] = e & mask;
            tape[base + i * lim + t] = (e >> bits) as u16;
        }
        t += 1;
    }
    for i in 0..K {
        let cnt = if i < hit_lane && hit_lane < K {
            t + 1
        } else {
            t
        };
        if cnt > 0 {
            seg_runs[usize::from(seg[i])].push(((base + i * lim) as u32, cnt as u16));
        }
    }
    *tape_pos = base + K * lim;
    (t, hit_lane)
}

/// Phase B pure-leaf direct-to-`out` sequential speller (`out.len() >= n + 32`).
/// Writes bytes strictly within `out[..n + 32]` while keeping logical `*at <= n`.
/// Returns `Ok(consumed_codes)` or `Err(())` on corrupt length overflow (`at > n`).
#[inline(never)]
fn spell_direct_out_leaf<const WORD_MODE: u8>(
    codes: &[u16],
    words: WordsView<'_>,
    out: &mut [u8],
    n: usize,
    at: &mut usize,
) -> Result<(), ()> {
    debug_assert!(out.len() >= n + SLAB_PAD);
    let mut o = *at;
    let sp = words.spelling;
    let sp_len = sp.len();

    if WORD_MODE == MODE_SPLIT16 {
        let lens = words.lens;
        let inline = words.inline16;
        for &c16 in codes {
            if o >= n {
                return Err(());
            }
            let c = usize::from(c16);
            let len = lens[c];
            if len != LONG {
                out[o..o + INLINE].copy_from_slice(&inline[c]);
                o += usize::from(len);
            } else {
                let w = long_word(&inline[c], sp);
                let wl = w.len();
                if o + wl > n {
                    return Err(());
                }
                out[o..o + wl].copy_from_slice(w);
                o += wl;
            }
        }
    } else if WORD_MODE == MODE_PACKED16 {
        let inline = words.inline16;
        for &c16 in codes {
            if o >= n {
                return Err(());
            }
            let w = &inline[usize::from(c16)];
            let wl = w[15];
            if wl < 16 {
                out[o..o + INLINE].copy_from_slice(w);
                o += usize::from(wl);
            } else {
                let long = long_word(w, sp);
                let l = long.len();
                if o + l > n {
                    return Err(());
                }
                out[o..o + l].copy_from_slice(long);
                o += l;
            }
        }
    } else if WORD_MODE == MODE_PACKED16_CL {
        let inline = words.inline16;
        for &c16 in codes {
            if o >= n {
                return Err(());
            }
            let w = &inline[usize::from(c16)];
            let wl = w[15];
            if wl < 16 {
                out[o..o + INLINE].copy_from_slice(w);
                o += usize::from(wl);
            } else {
                let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                let wlen = end.saturating_sub(start);
                if o + wlen > n {
                    return Err(());
                }
                if end + 32 <= sp_len {
                    let mut s = start;
                    let mut d = o;
                    let target = o + wlen;
                    while d < target {
                        out[d..d + 32].copy_from_slice(&sp[s..s + 32]);
                        s += 32;
                        d += 32;
                    }
                    o = target;
                } else {
                    out[o..o + wlen].copy_from_slice(&sp[start..end]);
                    o += wlen;
                }
            }
        }
    } else {
        debug_assert_eq!(WORD_MODE, MODE_PACKED32_CL);
        let words32 = words.words32;
        for &c16 in codes {
            if o >= n {
                return Err(());
            }
            let w = &words32[usize::from(c16)];
            let wl = w[31];
            if wl < 32 {
                out[o..o + 32].copy_from_slice(w);
                o += usize::from(wl);
            } else {
                let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                let wlen = end.saturating_sub(start);
                if o + wlen > n {
                    return Err(());
                }
                if end + 32 <= sp_len {
                    let mut s = start;
                    let mut d = o;
                    let target = o + wlen;
                    while d < target {
                        out[d..d + 32].copy_from_slice(&sp[s..s + 32]);
                        s += 32;
                        d += 32;
                    }
                    o = target;
                } else {
                    out[o..o + wlen].copy_from_slice(&sp[start..end]);
                    o += wlen;
                }
            }
        }
    }
    if o > n {
        return Err(());
    }
    *at = o;
    Ok(())
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_tape8<const WORD_MODE: u8>(
    edges: &mut [u32],
    words: WordsView<'_>,
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
) {
    const B: usize = 128;
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let anchors: [u32; TAPE_ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / (TAPE_ANCHORS as u64);
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    for sr in &mut arena.seg_runs {
        sr.clear();
    }
    // Worst-case tape allocation: every step plus at most K*B slack per anchor retirement (<= m + 32*8*128).
    // Tighter bound: each anchor can trigger at most one partial batch of <= 8*B = 1024 slots,
    // so `m + TAPE_ANCHORS * 8 * B` is strictly sufficient and bounded (~m + 32k u16 = +64 KiB max).
    let max_tape = m + TAPE_ANCHORS * 8 * B + TAPE_ANCHORS;
    if arena.tape.len() < max_tape {
        arena.tape.resize(max_tape, 0);
    }

    let mut tape_pos = 0usize;
    let mut ends = [0u32; TAPE_ANCHORS];
    let mut j = [0u32; 8];
    let mut seg = [0u8; 8];
    let mut next_anchor = 0usize;
    let mut steps = 0usize;
    let mut bad = false;

    let start_lane = |slot: usize,
                      next_anchor: &mut usize,
                      steps: &mut usize,
                      bad: &mut bool,
                      tape: &mut [u16],
                      tape_pos: &mut usize,
                      seg_runs: &mut [Vec<(u32, u16)>; TAPE_ANCHORS],
                      ends: &mut [u32; TAPE_ANCHORS],
                      j: &mut [u32; 8],
                      seg: &mut [u8; 8]|
     -> bool {
        loop {
            if *next_anchor == TAPE_ANCHORS || *bad || *steps >= m {
                *bad |= *next_anchor < TAPE_ANCHORS;
                return false;
            }
            let s = *next_anchor;
            *next_anchor += 1;
            let e = edges[anchors[s] as usize] & !TAG;
            let code = (e >> bits) as u16;
            let nxt = e & mask;
            let p = *tape_pos;
            tape[p] = code;
            *tape_pos = p + 1;
            seg_runs[s].push((p as u32, 1));
            *steps += 1;
            if edges[nxt as usize] & TAG != 0 {
                ends[s] = nxt;
                continue;
            }
            j[slot] = nxt;
            seg[slot] = s as u8;
            return true;
        }
    };

    let mut alive = 0usize;
    while alive < 8 {
        if start_lane(
            alive,
            &mut next_anchor,
            &mut steps,
            &mut bad,
            &mut arena.tape,
            &mut tape_pos,
            &mut arena.seg_runs,
            &mut ends,
            &mut j,
            &mut seg,
        ) {
            alive += 1;
        } else {
            break;
        }
    }

    // Two-tier chase: K=8 while 8 lanes active, K=4 while 4..7 active, K=1 for final tail.
    while alive > 0 && !bad {
        let active_k = if alive == 8 {
            8
        } else if alive >= 4 {
            4
        } else {
            1
        };
        let iters = (m.saturating_sub(steps)) / active_k;
        if iters == 0 {
            if (0..active_k).any(|i| edges[j[i] as usize] & TAG != 0) {
                // Handle hits below.
            } else {
                bad = true;
                break;
            }
        } else {
            let mut rem_iters = iters;
            let mut hit = false;
            while rem_iters > 0 && !hit {
                let lim = B.min(rem_iters);
                let (t, hit_lane) = match active_k {
                    8 => chase_tape_k::<8, B>(
                        edges,
                        &mut j,
                        &seg,
                        bits,
                        mask,
                        lim,
                        &mut arena.tape,
                        &mut tape_pos,
                        &mut arena.seg_runs,
                    ),
                    4 => chase_tape_k::<4, B>(
                        edges,
                        &mut j,
                        &seg,
                        bits,
                        mask,
                        lim,
                        &mut arena.tape,
                        &mut tape_pos,
                        &mut arena.seg_runs,
                    ),
                    _ => chase_tape_k::<1, B>(
                        edges,
                        &mut j,
                        &seg,
                        bits,
                        mask,
                        lim,
                        &mut arena.tape,
                        &mut tape_pos,
                        &mut arena.seg_runs,
                    ),
                };
                steps += active_k * t;
                rem_iters -= t;
                if hit_lane < active_k {
                    steps += hit_lane;
                    hit = true;
                }
            }
            if !hit && !(0..active_k).any(|i| edges[j[i] as usize] & TAG != 0) {
                bad = true;
                break;
            }
        }

        let mut i = 0usize;
        while i < active_k && i < alive {
            if edges[j[i] as usize] & TAG != 0 {
                ends[usize::from(seg[i])] = j[i];
                if !start_lane(
                    i,
                    &mut next_anchor,
                    &mut steps,
                    &mut bad,
                    &mut arena.tape,
                    &mut tape_pos,
                    &mut arena.seg_runs,
                    &mut ends,
                    &mut j,
                    &mut seg,
                ) {
                    alive -= 1;
                    j[i] = j[alive];
                    seg[i] = seg[alive];
                    continue;
                }
            }
            i += 1;
        }
    }

    // Clear anchor tags before spelling or fallback.
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    if bad || next_anchor != TAPE_ANCHORS || steps > m {
        emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
        return;
    }

    // Order the segments on the marked cycle starting from `seg = 0` (`anchors[0] == mark`).
    let mut cycle = [0usize; TAPE_ANCHORS];
    let mut cycle_len = 0usize;
    let mut seen = 0u64;
    let mut cur = 0usize;
    loop {
        if seen & (1u64 << cur) != 0 {
            emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
            return;
        }
        seen |= 1u64 << cur;
        cycle[cycle_len] = cur;
        cycle_len += 1;
        let end = ends[cur];
        if end == anchors[0] {
            break;
        }
        let Some(nxt) = anchors.iter().position(|&a| a == end) else {
            emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
            return;
        };
        cur = nxt;
    }

    // Phase B: spell segments in exact cycle order straight into `out[..n + 32]`.
    // Note: `out` is already sized `>= n + 32` from Pass 1 (`out.resize(n + SLAB_PAD, 0)`),
    // so resizing here does zero extra allocation and zero extra memset!
    if out.len() < n + SLAB_PAD {
        out.resize(n + SLAB_PAD, 0);
    }
    let mut at = 0usize;
    for &s in &cycle[..cycle_len] {
        for &(start, len) in &arena.seg_runs[s] {
            let st = start as usize;
            let codes = &arena.tape[st..st + usize::from(len)];
            if spell_direct_out_leaf::<WORD_MODE>(codes, words, out, n, &mut at).is_err() {
                emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
                return;
            }
        }
    }
    if at == 0 || at > n {
        emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
        return;
    }
    out.truncate(at);
    repeat(n, out);
}

// ============================================================================
// Variant V2: E2_V2 — Zero-spill bit-OR K=8->4->1 tape chase + once-per-block
//             bounds-elided zero-memcpy direct-to-`out` leaf + exact tape reserve
// ============================================================================

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn chase_tape_k_v2<const K: usize, const B: usize>(
    edges: &[u32],
    j: &mut [u32; 8],
    seg: &[u8; 8],
    bits: u32,
    mask: u32,
    lim: usize,
    tape: &mut [u16],
    tape_pos: &mut usize,
    seg_runs: &mut [Vec<(u32, u16)>; TAPE_ANCHORS],
) -> (usize, bool) {
    let base = *tape_pos;
    let mut jl: [u32; K] = std::array::from_fn(|i| j[i]);
    let mut t = 0usize;
    let mut hit = false;

    if lim == B {
        let dst = &mut tape[base..base + K * B];
        while t < B {
            let e: [u32; K] = std::array::from_fn(|i| edges[jl[i] as usize]);
            if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            for i in 0..K {
                jl[i] = e[i] & mask;
                dst[i * B + t] = (e[i] >> bits) as u16;
            }
            t += 1;
        }
        for i in 0..K {
            j[i] = jl[i];
            if t > 0 {
                seg_runs[usize::from(seg[i])].push(((base + i * B) as u32, t as u16));
            }
        }
        if t > 0 {
            *tape_pos = base + K * B;
        }
    } else {
        let dst = &mut tape[base..base + K * lim];
        while t < lim {
            let e: [u32; K] = std::array::from_fn(|i| edges[jl[i] as usize]);
            if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            for i in 0..K {
                jl[i] = e[i] & mask;
                dst[i * lim + t] = (e[i] >> bits) as u16;
            }
            t += 1;
        }
        for i in 0..K {
            j[i] = jl[i];
            if t > 0 {
                seg_runs[usize::from(seg[i])].push(((base + i * lim) as u32, t as u16));
            }
        }
        if t > 0 {
            *tape_pos = base + K * lim;
        }
    }
    (t, hit)
}

#[inline(never)]
fn spell_cycle_leaf_v2<const WORD_MODE: u8>(
    cycle: &[usize],
    seg_runs: &[Vec<(u32, u16)>; TAPE_ANCHORS],
    tape: &[u16],
    words: WordsView<'_>,
    out: &mut [u8],
    n: usize,
) -> Result<usize, ()> {
    let out = out.get_mut(..n + SLAB_PAD).ok_or(())?;
    let mut o = 0usize;
    let sp = words.spelling;
    let sp_len = sp.len();

    if WORD_MODE == MODE_SPLIT16 {
        let nw = words.lens.len().min(words.inline16.len());
        let lens = &words.lens[..nw];
        let inline = &words.inline16[..nw];
        for &s in cycle {
            for &(start, len) in &seg_runs[s] {
                let st = start as usize;
                let codes = &tape[st..st + usize::from(len)];
                for &c16 in codes {
                    if o >= n {
                        return Err(());
                    }
                    let c = usize::from(c16);
                    let len = lens[c];
                    if len != LONG {
                        out[o..o + INLINE].copy_from_slice(&inline[c]);
                        o += usize::from(len);
                    } else {
                        let w = long_word(&inline[c], sp);
                        let wl = w.len();
                        if o + wl > n {
                            return Err(());
                        }
                        out[o..o + wl].copy_from_slice(w);
                        o += wl;
                    }
                }
            }
        }
    } else if WORD_MODE == MODE_PACKED16 {
        let inline = words.inline16;
        for &s in cycle {
            for &(start, len) in &seg_runs[s] {
                let st = start as usize;
                let codes = &tape[st..st + usize::from(len)];
                for &c16 in codes {
                    if o >= n {
                        return Err(());
                    }
                    let w = &inline[usize::from(c16)];
                    let wl = w[15];
                    if wl < 16 {
                        out[o..o + INLINE].copy_from_slice(w);
                        o += usize::from(wl);
                    } else {
                        let long = long_word(w, sp);
                        let l = long.len();
                        if o + l > n {
                            return Err(());
                        }
                        out[o..o + l].copy_from_slice(long);
                        o += l;
                    }
                }
            }
        }
    } else if WORD_MODE == MODE_PACKED16_CL {
        let inline = words.inline16;
        for &s in cycle {
            for &(start, len) in &seg_runs[s] {
                let st = start as usize;
                let codes = &tape[st..st + usize::from(len)];
                for &c16 in codes {
                    if o >= n {
                        return Err(());
                    }
                    let w = &inline[usize::from(c16)];
                    let wl = w[15];
                    if wl < 16 {
                        out[o..o + INLINE].copy_from_slice(w);
                        o += usize::from(wl);
                    } else {
                        let wstart = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                        let wend = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                        if wend < wstart || wend + 32 > sp_len {
                            return Err(());
                        }
                        let wlen = wend - wstart;
                        if o + wlen > n {
                            return Err(());
                        }
                        let sp_chunk = &sp[wstart..wend + 32];
                        let mut k = 0usize;
                        while k < wlen {
                            out[o + k..o + k + 32].copy_from_slice(&sp_chunk[k..k + 32]);
                            k += 32;
                        }
                        o += wlen;
                    }
                }
            }
        }
    } else {
        debug_assert_eq!(WORD_MODE, MODE_PACKED32_CL);
        let words32 = words.words32;
        for &s in cycle {
            for &(start, len) in &seg_runs[s] {
                let st = start as usize;
                let codes = &tape[st..st + usize::from(len)];
                for &c16 in codes {
                    if o >= n {
                        return Err(());
                    }
                    let w = &words32[usize::from(c16)];
                    let wl = w[31];
                    if wl < 32 {
                        out[o..o + 32].copy_from_slice(w);
                        o += usize::from(wl);
                    } else {
                        let wstart = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                        let wend = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                        if wend < wstart || wend + 32 > sp_len {
                            return Err(());
                        }
                        let wlen = wend - wstart;
                        if o + wlen > n {
                            return Err(());
                        }
                        let sp_chunk = &sp[wstart..wend + 32];
                        let mut k = 0usize;
                        while k < wlen {
                            out[o + k..o + k + 32].copy_from_slice(&sp_chunk[k..k + 32]);
                            k += 32;
                        }
                        o += wlen;
                    }
                }
            }
        }
    }
    if o > n {
        return Err(());
    }
    Ok(o)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_tape8_v2<const WORD_MODE: u8>(
    edges: &mut [u32],
    words: WordsView<'_>,
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut TapeArena,
    out: &mut Vec<u8>,
) {
    const B: usize = 128;
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let anchors: [u32; TAPE_ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / (TAPE_ANCHORS as u64);
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    for sr in &mut arena.seg_runs {
        sr.clear();
    }
    let max_tape = m + TAPE_ANCHORS * 8 * B + TAPE_ANCHORS;
    if arena.tape.len() < max_tape {
        let add = max_tape - arena.tape.len();
        arena.tape.reserve_exact(add);
        arena.tape.resize(max_tape, 0);
    }

    let mut tape_pos = 0usize;
    let mut ends = [0u32; TAPE_ANCHORS];
    let mut j = [0u32; 8];
    let mut seg = [0u8; 8];
    let mut next_anchor = 0usize;
    let mut steps = 0usize;
    let mut bad = false;

    let start_lane = |slot: usize,
                      next_anchor: &mut usize,
                      steps: &mut usize,
                      bad: &mut bool,
                      tape: &mut [u16],
                      tape_pos: &mut usize,
                      seg_runs: &mut [Vec<(u32, u16)>; TAPE_ANCHORS],
                      ends: &mut [u32; TAPE_ANCHORS],
                      j: &mut [u32; 8],
                      seg: &mut [u8; 8]|
     -> bool {
        loop {
            if *next_anchor == TAPE_ANCHORS || *bad || *steps >= m {
                *bad |= *next_anchor < TAPE_ANCHORS;
                return false;
            }
            let s = *next_anchor;
            *next_anchor += 1;
            let e = edges[anchors[s] as usize] & !TAG;
            let code = (e >> bits) as u16;
            let nxt = e & mask;
            let p = *tape_pos;
            tape[p] = code;
            *tape_pos = p + 1;
            seg_runs[s].push((p as u32, 1));
            *steps += 1;
            if edges[nxt as usize] & TAG != 0 {
                ends[s] = nxt;
                continue;
            }
            j[slot] = nxt;
            seg[slot] = s as u8;
            return true;
        }
    };

    let mut alive = 0usize;
    while alive < 8 {
        if start_lane(
            alive,
            &mut next_anchor,
            &mut steps,
            &mut bad,
            &mut arena.tape,
            &mut tape_pos,
            &mut arena.seg_runs,
            &mut ends,
            &mut j,
            &mut seg,
        ) {
            alive += 1;
        } else {
            break;
        }
    }

    while alive > 0 && !bad {
        let active_k = if alive == 8 {
            8
        } else if alive >= 4 {
            4
        } else {
            1
        };
        let iters = (m.saturating_sub(steps)) / active_k;
        if iters == 0 {
            if !(0..active_k).any(|i| edges[j[i] as usize] & TAG != 0) {
                bad = true;
                break;
            }
        } else {
            let mut rem_iters = iters;
            let mut hit = false;
            while rem_iters > 0 && !hit {
                let lim = B.min(rem_iters);
                let (t, h) = match active_k {
                    8 => chase_tape_k_v2::<8, B>(
                        edges,
                        &mut j,
                        &seg,
                        bits,
                        mask,
                        lim,
                        &mut arena.tape,
                        &mut tape_pos,
                        &mut arena.seg_runs,
                    ),
                    4 => chase_tape_k_v2::<4, B>(
                        edges,
                        &mut j,
                        &seg,
                        bits,
                        mask,
                        lim,
                        &mut arena.tape,
                        &mut tape_pos,
                        &mut arena.seg_runs,
                    ),
                    _ => chase_tape_k_v2::<1, B>(
                        edges,
                        &mut j,
                        &seg,
                        bits,
                        mask,
                        lim,
                        &mut arena.tape,
                        &mut tape_pos,
                        &mut arena.seg_runs,
                    ),
                };
                steps += active_k * t;
                rem_iters -= t;
                hit = h;
            }
            if !hit && !(0..active_k).any(|i| edges[j[i] as usize] & TAG != 0) {
                bad = true;
                break;
            }
        }

        let mut i = 0usize;
        while i < active_k && i < alive {
            if edges[j[i] as usize] & TAG != 0 {
                ends[usize::from(seg[i])] = j[i];
                if !start_lane(
                    i,
                    &mut next_anchor,
                    &mut steps,
                    &mut bad,
                    &mut arena.tape,
                    &mut tape_pos,
                    &mut arena.seg_runs,
                    &mut ends,
                    &mut j,
                    &mut seg,
                ) {
                    alive -= 1;
                    j[i] = j[alive];
                    seg[i] = seg[alive];
                    continue;
                }
            }
            i += 1;
        }
    }

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    if bad || next_anchor != TAPE_ANCHORS || steps > m {
        emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
        return;
    }

    let mut cycle = [0usize; TAPE_ANCHORS];
    let mut cycle_len = 0usize;
    let mut seen = 0u64;
    let mut cur = 0usize;
    loop {
        if seen & (1u64 << cur) != 0 {
            emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
            return;
        }
        seen |= 1u64 << cur;
        cycle[cycle_len] = cur;
        cycle_len += 1;
        let end = ends[cur];
        if end == anchors[0] {
            break;
        }
        let Some(nxt) = anchors.iter().position(|&a| a == end) else {
            emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
            return;
        };
        cur = nxt;
    }

    if out.len() < n + SLAB_PAD {
        out.resize(n + SLAB_PAD, 0);
    }
    let Ok(at) = spell_cycle_leaf_v2::<WORD_MODE>(
        &cycle[..cycle_len],
        &arena.seg_runs,
        &arena.tape,
        words,
        out,
        n,
    ) else {
        emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
        return;
    };
    if at == 0 || at > n {
        emit_fallback::<WORD_MODE>(edges, &[], words, n, mark, bits, out);
        return;
    }
    out.truncate(at);
    repeat(n, out);
}
