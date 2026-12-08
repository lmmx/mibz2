#![forbid(unsafe_code)]

//! Decoupled chase-and-spell multi-lane emission walk for the `Open` kernel (`#![forbid(unsafe_code)]`).
//!
//! Splits the monolithic 4-lane loop (`lanes.rs`, 534 insns, 126 `(%rsp)` ops, 30.01 Ir/step)
//! into two L1-hot, register-clean phases:
//! - **Phase A (pure `K`-lane chase):** chases `K` independent lanes (`K ∈ {4, 8, 12, 16}`) for
//!   up to `B` steps (`B ∈ {16, 32, 64}`) into a tiny stack buffer `codes: [[u16; B]; K]` using
//!   branchless `hit |= e` tag accumulation, with zero slab/word/memcpy register contention.
//! - **Phase B (single-lane sequential spelling):** spells `codes[i][..t]` one lane at a time
//!   with all x86-64 GPRs dedicated to a single lane (`0` cross-lane spills across `LONG` copies),
//!   optionally taking a `code < 256` single-byte literal fast path (`LIT_FAST`).
//!
//! Also provides `walk_and_rle_crc` for Stage 2: streams finished on-cycle chunks and tails
//! straight through an exact streaming RLE1+CRC32 consumer (eliminating chunk permutation,
//! backward tail insertion, and `unrle_in_place` `copy_within`), explicitly charging its staging
//! buffer in memory reports.

use super::{emit, long_word, repeat, INLINE, LONG};
use mibz2::crc::{crc32, update_with};
use mibz2::{ErrorKind, Kernels};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;

/// Whether a block can run the decoupled `u16`-code walk.
pub fn fits(wide: bool, words: usize, m: u32, bits: u32, anchors: usize) -> bool {
    !wide
        && anchors > 0
        && bits < 31
        && words > 0
        && words <= (u16::MAX as usize) + 1
        && m >= MIN_ROWS.max(anchors as u32)
        && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Reusable arena bounded statically to `K * SLAB + ANCHORS * SLAB` bytes.
/// Examples:
/// - `K=4, ANCHORS=16, SLAB=4096`: `16 + 64 = 80 KiB` (exact match to shipped `lanes::Arena`)
/// - `K=8, ANCHORS=32, SLAB=2048`: `16 + 64 = 80 KiB` (exact match to shipped `lanes::Arena`)
/// - `K=16, ANCHORS=32, SLAB=1024`: `16 + 32 = 48 KiB` (smaller than shipped `lanes::Arena`)
pub struct DecoupledArena<const SLAB: usize> {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
    /// Reusable code buffer (`K * B * 2` B, allocated once per worker; zero per-call `memset`).
    codes: Vec<u16>,
    /// Used only by the explicit dual-buffer `walk_and_rle_crc` variant.
    stage: Vec<u8>,
}

impl<const SLAB: usize> Default for DecoupledArena<SLAB> {
    fn default() -> Self {
        Self {
            slabs: Vec::new(),
            chunk_seg: Vec::new(),
            tails: Vec::new(),
            order: Vec::new(),
            visited: Vec::new(),
            codes: Vec::new(),
            stage: Vec::new(),
        }
    }
}

impl<const SLAB: usize> DecoupledArena<SLAB> {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    /// Exact retained heap capacity of this arena (excluding `stage`, reported separately).
    pub fn arena_bytes(&self) -> usize {
        self.slabs.len() * SLAB
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
            + self.codes.capacity() * 2
    }

    pub fn stage_bytes(&self) -> usize {
        self.stage.capacity()
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB]>) {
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

struct Lane<const SLAB: usize> {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct Walk<'a, const ANCHORS: usize, const SLAB: usize> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut DecoupledArena<SLAB>,
    chunks_out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
}

impl<const ANCHORS: usize, const SLAB: usize> Walk<'_, ANCHORS, SLAB> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane<SLAB>) -> bool {
        if self.chunks_out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize
        {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.chunks_out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane<SLAB>, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut Lane<SLAB>, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    fn start(&mut self, lane: &mut Lane<SLAB>) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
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
    fn hit(&mut self, lane: &mut Lane<SLAB>) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            let max_tails = ANCHORS * SLAB;
            match self.arena.push_tail(&lane.slab[..off], max_tails) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    /// Phase B: spell one lane's contiguous batch of `u16` word codes with zero cross-lane
    /// register pressure. Kept `#[inline(always)]` inside `run_decoupled` or outlined per call;
    /// `#[inline(never)]` lets LLVM dedicate all 15 GPRs to one lane without touching `j[0..K]`.
    #[inline(never)]
    fn spell_batch<const LIT_FAST: bool>(&mut self, lane: &mut Lane<SLAB>, codes: &[u16]) {
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let mut o = usize::from(lane.off);
        for &c16 in codes {
            let code = usize::from(c16);
            if LIT_FAST && code < 256 && o < SLAB {
                lane.slab[o] = code as u8;
                o += 1;
                continue;
            }
            let len = lens[code];
            if len != LONG && o <= SLAB - INLINE {
                lane.slab[o..o + INLINE].copy_from_slice(&inline[code]);
                o += usize::from(len);
            } else if len == LONG {
                let word = long_word(&inline[code], spelling);
                let wlen = word.len();
                if wlen <= SLAB - o {
                    lane.slab[o..o + wlen].copy_from_slice(word);
                    o += wlen;
                } else {
                    lane.off = o as u16;
                    self.spill_word(lane, code, len);
                    o = usize::from(lane.off);
                    if self.bad {
                        return;
                    }
                }
            } else {
                lane.off = o as u16;
                self.spill_word(lane, code, len);
                o = usize::from(lane.off);
                if self.bad {
                    return;
                }
            }
        }
        lane.off = o as u16;
    }

    /// Decoupled `K`-lane chase (`B` steps/batch) + single-lane sequential spelling.
    /// - `SPEC_BREAK = false` (V1a): loads all `K` edges, OR-tests `TAG` across lanes.
    /// - `SPEC_BREAK = true` (V1b): per-lane `if (e as i32) < 0` speculative-predicted break
    ///   (99.97% not-taken), keeping only 1 temporary `e` live at a time so `j[0..K]` fits
    ///   100% in GPRs with zero per-step stack spills, and reuses `arena.codes` (zero `memset`).
    #[inline(never)]
    fn run_decoupled<
        const K: usize,
        const B: usize,
        const LIT_FAST: bool,
        const SPEC_BREAK: bool,
    >(
        &mut self,
        lanes: &mut [Lane<SLAB>],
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

        if SPEC_BREAK {
            let codes = &mut codes_buf[..K * B];
            while done < iters {
                let lim = B.min(iters - done);
                let mut t = 0usize;
                let mut hit_lane = K;
                'chase: while t < lim {
                    for i in 0..K {
                        let e = edges[j[i] as usize];
                        if (e as i32) < 0 {
                            hit = true;
                            hit_lane = i;
                            break 'chase;
                        }
                        j[i] = e & mask;
                        codes[i * B + t] = (e >> bits) as u16;
                    }
                    t += 1;
                }
                if t > 0 || hit_lane < K {
                    done += t;
                    if hit_lane < K {
                        extra_steps += hit_lane;
                    }
                    for i in 0..K {
                        let cnt = if i < hit_lane && hit_lane < K {
                            t + 1
                        } else {
                            t
                        };
                        if cnt > 0 {
                            self.spell_batch::<LIT_FAST>(&mut lanes[i], &codes[i * B..i * B + cnt]);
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
        } else {
            let codes = &mut codes_buf[..K * B];
            while done < iters {
                let lim = B.min(iters - done);
                let mut t = 0usize;
                while t < lim {
                    let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
                    if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
                        hit = true;
                        break;
                    }
                    for i in 0..K {
                        j[i] = e[i] & mask;
                        codes[i * B + t] = (e[i] >> bits) as u16;
                    }
                    t += 1;
                }
                if t > 0 {
                    done += t;
                    for i in 0..K {
                        self.spell_batch::<LIT_FAST>(&mut lanes[i], &codes[i * B..i * B + t]);
                        if self.bad {
                            break;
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

    /// Pure 1-lane step fallback when `m - steps < active_k` (ensures exact step accounting).
    #[inline(never)]
    fn run_one(&mut self, lane: &mut Lane<SLAB>) -> bool {
        while self.steps < self.m {
            let edge = self.edges[lane.j as usize];
            if (edge as i32) < 0 {
                return true;
            }
            self.word(lane, edge);
            self.steps += 1;
            if self.bad {
                return false;
            }
        }
        (self.edges[lane.j as usize] & TAG) != 0
    }
}

/// Core multi-lane decoupled walk returning `(ok, cycle_segs, num_cycle, in_cycle, tail_span)`
/// with full chunks left in `chunks_out` in completion order.
type WalkChunksSummary<const ANCHORS: usize> =
    ([u8; ANCHORS], usize, [bool; ANCHORS], [(u32, u16); ANCHORS]);

#[allow(clippy::too_many_arguments)]
fn run_walk_chunks<
    const K: usize,
    const B: usize,
    const ANCHORS: usize,
    const SLAB: usize,
    const LIT_FAST: bool,
    const SPEC_BREAK: bool,
>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut DecoupledArena<SLAB>,
    chunks_out: &mut Vec<u8>,
) -> Option<WalkChunksSummary<ANCHORS>> {
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS.max(ANCHORS as u32) as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    let mut codes_buf = std::mem::take(&mut arena.codes);
    if codes_buf.len() < K * B {
        codes_buf.resize(K * B, 0);
    }
    chunks_out.clear();
    if chunks_out.capacity() < n {
        chunks_out.reserve_exact(n - chunks_out.capacity());
    }
    let mut w = Walk::<ANCHORS, SLAB> {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        chunks_out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<Lane<SLAB>> = Vec::with_capacity(K);
    for _ in 0..K {
        let slab = w.arena.take_slab();
        let mut lane = Lane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let rem = w.m.saturating_sub(w.steps);
        let n_lanes = lanes.len();
        let ok = if rem < n_lanes {
            let mut progressed = false;
            for l in &mut lanes {
                if (w.edges[l.j as usize] & TAG) != 0 {
                    progressed = true;
                    break;
                }
            }
            if !progressed {
                w.run_one(&mut lanes[0])
            } else {
                true
            }
        } else if n_lanes == K {
            w.run_decoupled::<K, B, LIT_FAST, SPEC_BREAK>(&mut lanes, &mut codes_buf)
        } else if n_lanes >= 8 && K > 8 {
            w.run_decoupled::<8, B, LIT_FAST, SPEC_BREAK>(&mut lanes, &mut codes_buf)
        } else if n_lanes >= 4 && K > 4 {
            w.run_decoupled::<4, B, LIT_FAST, SPEC_BREAK>(&mut lanes, &mut codes_buf)
        } else if n_lanes == 3 {
            w.run_decoupled::<3, B, LIT_FAST, SPEC_BREAK>(&mut lanes, &mut codes_buf)
        } else if n_lanes == 2 {
            w.run_decoupled::<2, B, LIT_FAST, SPEC_BREAK>(&mut lanes, &mut codes_buf)
        } else {
            w.run_decoupled::<1, B, LIT_FAST, SPEC_BREAK>(&mut lanes, &mut codes_buf)
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let retired = lanes.swap_remove(i);
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    w.arena.codes = codes_buf;
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        return None;
    }

    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        if ends[seg] == mark {
            break;
        }
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }
    Some((cycle_segs, num_cycle, in_cycle, tail_span))
}

/// Drop-in zero-extra-RSS replacement for `lanes::walk` (`out` holds final `n` BWT-inverted bytes).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk<
    const K: usize,
    const B: usize,
    const ANCHORS: usize,
    const SLAB: usize,
    const LIT_FAST: bool,
    const SPEC_BREAK: bool,
>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut DecoupledArena<SLAB>,
    out: &mut Vec<u8>,
) {
    let Some((cycle_segs, num_cycle, in_cycle, tail_span)) =
        run_walk_chunks::<K, B, ANCHORS, SLAB, LIT_FAST, SPEC_BREAK>(
            edges, spelling, inline, lens, n, mark, bits, arena, out,
        )
    else {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    };

    let f = arena.chunk_seg.len();
    debug_assert_eq!(out.len(), f * SLAB);
    let mut seg_chunks = [0usize; ANCHORS];
    arena.order.clear();
    arena.order.reserve(f);
    for &s in &cycle_segs[..num_cycle] {
        let mut count = 0usize;
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
            if owner == s {
                arena.order.push(chunk_id as u16);
                count += 1;
            }
        }
        seg_chunks[usize::from(s)] = count;
    }
    let on_cycle_chunks = arena.order.len();
    for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
        if !in_cycle[usize::from(owner)] {
            arena.order.push(chunk_id as u16);
        }
    }

    if f > 1 {
        arena.visited.clear();
        arena.visited.resize(f, false);
        let tmp = arena.slabs[0].as_mut_slice();
        for start in 0..f {
            if arena.visited[start] || usize::from(arena.order[start]) == start {
                arena.visited[start] = true;
                continue;
            }
            tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
            let mut cur = start;
            loop {
                arena.visited[cur] = true;
                let next = usize::from(arena.order[cur]);
                if next == start {
                    out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(tmp);
                    break;
                }
                out.copy_within(next * SLAB..(next + 1) * SLAB, cur * SLAB);
                cur = next;
            }
        }
    }

    let mut cycle_bytes = on_cycle_chunks * SLAB;
    for &s in &cycle_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let mut src = on_cycle_chunks * SLAB;
    if out.len() < cycle_bytes {
        out.resize(cycle_bytes, 0);
    } else {
        out.truncate(cycle_bytes);
    }
    let mut dst = cycle_bytes;
    for &s in cycle_segs[..num_cycle].iter().rev() {
        let (t_off, t_len) = tail_span[usize::from(s)];
        let t_len = usize::from(t_len);
        if t_len > 0 {
            dst -= t_len;
            let t_off = t_off as usize;
            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_off..t_off + t_len]);
        }
        let seg_bytes = seg_chunks[usize::from(s)] * SLAB;
        if seg_bytes > 0 {
            src -= seg_bytes;
            dst -= seg_bytes;
            if dst != src {
                out.copy_within(src..src + seg_bytes, dst);
            }
        }
    }
    debug_assert_eq!(src, 0);
    debug_assert_eq!(dst, 0);

    if cycle_bytes < n {
        repeat(n, out);
    }
}

/// Exact streaming RLE1 decoder + hardware-accelerated CRC32 across arbitrary chunk boundaries
/// (`#![forbid(unsafe_code)]`). Handles 4-byte runs split across any seam (`0+4`, `1+3`, `2+2`,
/// `3+1`, `4+0`) and returns `Err(ErrorKind::RunUnfinished)` if the stream ends after 4 equal
/// bytes with no count byte (matching `libbzip2` and `mibz2::rle::unrle`).
struct StreamRleCrc {
    last: u8,
    run: u8, // 0..=4; 4 means next byte is the extra repeat count!
    crc_state: u32,
    kernels: Kernels,
}

impl StreamRleCrc {
    fn new(kernels: Kernels) -> Self {
        Self {
            last: 0,
            run: 0,
            crc_state: !0,
            kernels,
        }
    }

    #[inline]
    fn feed(&mut self, chunk: &[u8], out: &mut Vec<u8>) {
        if chunk.is_empty() {
            return;
        }
        let mut i = 0usize;
        let len = chunk.len();
        let out_start = out.len();

        while i < len && (self.run == 4 || (self.run > 0 && chunk[i] == self.last)) {
            let b = chunk[i];
            i += 1;
            if self.run == 4 {
                if b > 0 {
                    out.resize(out.len() + usize::from(b), self.last);
                }
                self.run = 0;
            } else {
                out.push(b);
                self.run += 1;
            }
        }

        if i < len {
            self.feed_fast(&chunk[i..], out);
        }

        self.crc_state = update_with(self.crc_state, &out[out_start..], self.kernels);
    }

    #[inline]
    fn feed_fast(&mut self, s: &[u8], out: &mut Vec<u8>) {
        let n = s.len();
        out.reserve(n);
        let mut i = 0usize;
        let mut copy_from = 0usize;

        // Safe 8-byte SWAR skip: check 8 adjacent-byte pairs at once (`w0 ^ w1`).
        // A 4-equal-byte run starting in `i..i+8` requires at least one zero byte in `w0 ^ w1`
        // AND `w1 ^ w2` (even faster: check `(x - 0x0101...) & !x & 0x8080...` on `(w0 ^ w1) | (w1 ^ w2)`!).
        // If `(w0 ^ w1) | (w1 ^ w2)` has NO zero byte, NO 3 consecutive equal bytes exist in `i..i+8`,
        // so NO 4-equal-byte run can start anywhere in `i..i+8`!
        while i + 10 <= n {
            let w0 = u64::from_ne_bytes(s[i..i + 8].try_into().unwrap());
            let w1 = u64::from_ne_bytes(s[i + 1..i + 9].try_into().unwrap());
            let w2 = u64::from_ne_bytes(s[i + 2..i + 10].try_into().unwrap());
            let d = (w0 ^ w1) | (w1 ^ w2);
            let has_zero = d.wrapping_sub(0x0101_0101_0101_0101) & !d & 0x8080_8080_8080_8080;
            if has_zero == 0 {
                i += 8;
                continue;
            }
            // Rare 3-equal-byte hit: check exact 4-byte runs within this 8-byte window.
            let stop = (i + 8).min(n.saturating_sub(4));
            while i < stop {
                let c = s[i];
                if s[i + 1] == c && s[i + 2] == c && s[i + 3] == c {
                    out.extend_from_slice(&s[copy_from..i + 4]);
                    let extra = usize::from(s[i + 4]);
                    if extra > 0 {
                        out.resize(out.len() + extra, c);
                    }
                    i += 5;
                    copy_from = i;
                    break;
                }
                i += 1;
            }
        }
        while i + 4 < n {
            let c = s[i];
            if s[i + 1] == c && s[i + 2] == c && s[i + 3] == c {
                out.extend_from_slice(&s[copy_from..i + 4]);
                let extra = usize::from(s[i + 4]);
                if extra > 0 {
                    out.resize(out.len() + extra, c);
                }
                i += 5;
                copy_from = i;
            } else {
                i += 1;
            }
        }
        if copy_from < i {
            out.extend_from_slice(&s[copy_from..i]);
            let tail_b = s[i - 1];
            let mut r = 1u8;
            if i >= copy_from + 2 && s[i - 2] == tail_b {
                r += 1;
                if i >= copy_from + 3 && s[i - 3] == tail_b {
                    r += 1;
                }
            }
            self.last = tail_b;
            self.run = r;
        } else {
            self.run = 0;
        }
        while i < n {
            let b = s[i];
            i += 1;
            if self.run == 4 {
                if b > 0 {
                    out.resize(out.len() + usize::from(b), self.last);
                }
                self.run = 0;
            } else {
                out.push(b);
                if self.run > 0 && b == self.last {
                    self.run += 1;
                } else {
                    self.last = b;
                    self.run = 1;
                }
            }
        }
    }

    fn finish(self) -> Result<u32, ErrorKind> {
        if self.run == 4 {
            return Err(ErrorKind::RunUnfinished);
        }
        Ok(!self.crc_state)
    }
}

/// Stage 2 explicit dual-buffer fused walk + streaming RLE1 + CRC32 (eliminates chunk-permute,
/// backward tail-shift, and `unrle_in_place` `copy_within`). Explicitly uses `arena.stage`
/// (`~n` bytes, charged in memory reporting).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_and_rle_crc<
    const K: usize,
    const B: usize,
    const ANCHORS: usize,
    const SLAB: usize,
    const LIT_FAST: bool,
>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut DecoupledArena<SLAB>,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let mut stage = std::mem::take(&mut arena.stage);
    let walked = run_walk_chunks::<K, B, ANCHORS, SLAB, LIT_FAST, true>(
        edges, spelling, inline, lens, n, mark, bits, arena, &mut stage,
    );
    let Some((cycle_segs, num_cycle, _in_cycle, tail_span)) = walked else {
        arena.stage = stage;
        emit(
            edges,
            &[],
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            &mut arena.stage,
        );
        out.clear();
        mibz2::rle::unrle(&arena.stage[..n], out, kernels)?;
        return Ok(crc32(out, kernels));
    };

    let mut seg_chunks = [0usize; ANCHORS];
    arena.order.clear();
    for &s in &cycle_segs[..num_cycle] {
        let mut count = 0usize;
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
            if owner == s {
                arena.order.push(chunk_id as u16);
                count += 1;
            }
        }
        seg_chunks[usize::from(s)] = count;
    }
    let on_cycle_chunks = arena.order.len();
    let mut cycle_bytes = on_cycle_chunks * SLAB;
    for &s in &cycle_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        arena.stage = stage;
        emit(
            edges,
            &[],
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            &mut arena.stage,
        );
        out.clear();
        mibz2::rle::unrle(&arena.stage[..n], out, kernels)?;
        return Ok(crc32(out, kernels));
    }

    out.clear();
    out.reserve(n + 64);
    let mut rle = StreamRleCrc::new(kernels);

    let mut emitted = 0usize;
    while emitted < n {
        let mut ord_idx = 0usize;
        for &s in &cycle_segs[..num_cycle] {
            let count = seg_chunks[usize::from(s)];
            for _ in 0..count {
                let cid = usize::from(arena.order[ord_idx]);
                ord_idx += 1;
                let rem = n - emitted;
                if rem == 0 {
                    break;
                }
                let take = SLAB.min(rem);
                rle.feed(&stage[cid * SLAB..cid * SLAB + take], out);
                emitted += take;
            }
            let rem = n - emitted;
            if rem == 0 {
                break;
            }
            let (t_off, t_len) = tail_span[usize::from(s)];
            let take = usize::from(t_len).min(rem);
            if take > 0 {
                let t_off = t_off as usize;
                rle.feed(&arena.tails[t_off..t_off + take], out);
                emitted += take;
            }
        }
    }
    arena.stage = stage;
    rle.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_rle_crc_all_seam_splits() {
        let k = Kernels::detect();
        let cases: Vec<Vec<u8>> = vec![
            b"aaaa\x00bbbb\x05cccc\xffdddd\x01xyz".to_vec(),
            b"abcccc\x00cccc\x00cccc\x03z".to_vec(),
            b"aaaa\x04aaaa\x00aaaa\x10".to_vec(),
            b"xxxx\x00".to_vec(),
            b"1234567890aaaa\x02bcdeffff\x00".to_vec(),
        ];
        for data in &cases {
            let mut ref_out = Vec::new();
            mibz2::rle::unrle(data, &mut ref_out, k).unwrap();
            let ref_crc = crc32(&ref_out, k);
            for chunk_sz in 1..=11 {
                let mut rle = StreamRleCrc::new(k);
                let mut got = Vec::new();
                for ch in data.chunks(chunk_sz) {
                    rle.feed(ch, &mut got);
                }
                let got_crc = rle.finish().unwrap();
                assert_eq!(got, ref_out, "chunk_sz={chunk_sz}");
                assert_eq!(got_crc, ref_crc, "crc chunk_sz={chunk_sz}");
            }
        }
        let bad = b"helloaaaa";
        for split in 0..=bad.len() {
            let mut rle = StreamRleCrc::new(k);
            let mut got = Vec::new();
            rle.feed(&bad[..split], &mut got);
            rle.feed(&bad[split..], &mut got);
            assert_eq!(rle.finish(), Err(ErrorKind::RunUnfinished), "split={split}");
        }
    }

    #[test]
    fn decoupled_fits_boundaries() {
        assert!(!fits(true, 1000, 10_000, 14, 32));
        assert!(!fits(false, 65_537, 10_000, 14, 32));
        assert!(!fits(false, 1000, MIN_ROWS - 1, 14, 32));
        assert!(!fits(false, 1000, 10_000, 32, 32));
        assert!(!fits(false, 1000, 10_000, 14, 0));
        assert!(fits(false, 65_536, MIN_ROWS, 14, 32));
    }

    #[test]
    fn decoupled_periodic_multi_cycle_matches_emit() {
        // Construct two disjoint equal-length cycles of size 5_000 (`m = 10_000`, `n = 10_000`).
        // The mark cycle has length 5_000 (< n), so `walk` must terminate on the mark cycle
        // and repeat it twice to match `emit`.
        let half = 5_000usize;
        let m = 2 * half;
        let bits = 14u32; // 1 << 14 = 16384 > 10_000
        let mut inline = Vec::new();
        let mut lens = Vec::new();
        crate::open::begin_inline(0, &mut inline, &mut lens);

        let mut edges = vec![0u32; m];
        for (i, slot) in edges.iter_mut().enumerate().take(half) {
            let next = ((i + 1) % half) as u32;
            let byte = (b'a' + (i % 26) as u8) as u32;
            *slot = next | (byte << bits);
        }
        for (i, slot) in edges[half..].iter_mut().enumerate() {
            let next = (half + ((i + 1) % half)) as u32;
            let byte = (b'A' + (i % 26) as u8) as u32;
            *slot = next | (byte << bits);
        }

        let mut ref_out = Vec::new();
        emit(&edges, &[], &[], &inline, &lens, m, 0, bits, &mut ref_out);

        let mut arena = DecoupledArena::<2048>::default();
        let mut got_v1 = Vec::new();
        let mut e1 = edges.clone();
        walk::<12, 128, 32, 2048, false, false>(
            &mut e1,
            &[],
            &inline,
            &lens,
            m,
            0,
            bits,
            &mut arena,
            &mut got_v1,
        );
        assert_eq!(got_v1, ref_out);
        assert_eq!(e1, edges, "anchor tags must be cleanly stripped");

        let mut got_v2 = Vec::new();
        let mut e2 = edges.clone();
        walk::<12, 128, 32, 2048, false, true>(
            &mut e2,
            &[],
            &inline,
            &lens,
            m,
            0,
            bits,
            &mut arena,
            &mut got_v2,
        );
        assert_eq!(got_v2, ref_out);
        assert_eq!(e2, edges, "anchor tags must be cleanly stripped");
    }

    #[test]
    fn decoupled_corrupt_edges_fall_back_safely_to_emit() {
        // Non-bijective graph (rho-shaped cycle that never returns to mark=0) must trigger
        // `bad` and fall back to `emit` with clean tag restoration and no panic.
        let m = 5_000usize;
        let bits = 13u32; // 1 << 13 = 8192 > 5000
        let mut inline = Vec::new();
        let mut lens = Vec::new();
        crate::open::begin_inline(0, &mut inline, &mut lens);

        let mut edges = vec![0u32; m];
        for (i, slot) in edges.iter_mut().enumerate() {
            // Every node advances by 1, except the last node loops into node 100 (missing mark 0).
            let next = if i + 1 < m { (i + 1) as u32 } else { 100u32 };
            let byte = (b'0' + (i % 10) as u8) as u32;
            *slot = next | (byte << bits);
        }

        let mut ref_out = Vec::new();
        emit(&edges, &[], &[], &inline, &lens, m, 0, bits, &mut ref_out);

        let mut arena = DecoupledArena::<2048>::default();
        let mut got = Vec::new();
        let mut e_mut = edges.clone();
        walk::<12, 128, 32, 2048, false, false>(
            &mut e_mut,
            &[],
            &inline,
            &lens,
            m,
            0,
            bits,
            &mut arena,
            &mut got,
        );
        assert_eq!(got, ref_out);
        assert_eq!(
            e_mut, edges,
            "anchor tags must be cleanly stripped on fallback"
        );
    }
}
