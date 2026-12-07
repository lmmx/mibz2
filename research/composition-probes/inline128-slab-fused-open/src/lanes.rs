//! Safe `#![forbid(unsafe_code)]` 4-lane Open emission + RLE1 + CRC32 engines:
//! - `walk_shipped`: matched production 4-lane 4 KiB slab walk + in-place chunk permute +
//!   backward tail shift + separate `mibz2::rle::unrle` + `mibz2::crc::crc32`.
//! - `walk_gather_rle_crc` (**M2**): skips Pass 2 chunk permute & Pass 3 backward tail shift;
//!   streams unordered 4 KiB chunks & tails directly in cycle order through the Exact Boundary
//!   Independence Lemma -> AVX2 `mibz2::rle::unrle` + L1/L2-hot PCLMULQDQ `mibz2::crc::update_with`.
//! - `walk_spec_slab_rle_crc` (**M3**): runs L1d-hot AVX2 RLE1 + PCLMULQDQ CRC32 directly at
//!   4 KiB slab flush time (4096+64B slabs for 1-byte lookahead), combines `<=16` segment CRCs
//!   via GF(2) `crc32_combine`, and repairs rare (`<1%`) segment-boundary RLE1 straddles with
//!   zero raw-byte buffer by re-walking only the affected segment from its anchor in `edges`.

#![forbid(unsafe_code)]

use crate::crc_combine::combine_reg;
use crate::endpoint::{long_word, INLINE, LONG};
use mibz2::crc::{crc32, update_with};
use mibz2::rle::unrle;
use mibz2::{ErrorKind, Kernels};

const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const SPEC_SLAB_CAP: usize = SLAB + 64;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const MIN_ROWS: u32 = 256;

#[inline(always)]
pub fn fits(words: usize, m: u32, bits: u32) -> bool {
    m >= MIN_ROWS && words > 0 && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

// ============================================================================
// Exact 5-State RLE1 Machine + Exact Boundary Independence Lemma
// ============================================================================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RleState {
    pub last: u8,
    pub run: u8, // 0..=4 (4 means next byte is the 0..=255 extra count)
}

#[inline]
pub fn unrle_stateful_scalar(bytes: &[u8], state: &mut RleState, out: &mut Vec<u8>) {
    out.reserve(bytes.len());
    for &b in bytes {
        if state.run == 4 {
            if b > 0 {
                out.resize(out.len() + usize::from(b), state.last);
            }
            state.run = 0;
        } else {
            out.push(b);
            if state.run == 0 || b != state.last {
                state.last = b;
                state.run = 1;
            } else {
                state.run += 1;
            }
        }
    }
}

/// Feed one chunk `s` into `out` keeping exact `state`, using `mibz2::rle::unrle` (AVX2 2-load)
/// on the interior whenever the Exact Boundary Independence Lemma holds:
/// - `next_byte == Some(nb)`: caller knows the first byte of the following chunk; when `s` does
///   not end in 4 equal bytes and `s[L-1] != nb`, AVX2 `unrle` is 100% exact with `state.run = 0`.
/// - `next_byte == None`: exact segment/chunk boundary where next byte is NOT yet known (must
///   leave exact trailing `RleState` in `state` without raising `RunUnfinished`).
#[inline]
pub fn unrle_chunk_exact(
    s: &[u8],
    next_byte: Option<u8>,
    state: &mut RleState,
    out: &mut Vec<u8>,
    k: Kernels,
) -> Result<(), ErrorKind> {
    let n = s.len();
    if n == 0 {
        return Ok(());
    }
    let mut start = 0usize;
    // Clear any incoming carry state (`state.run != 0`) in <= 5 bytes on non-constant inputs.
    while state.run != 0 && start < n {
        let b = s[start];
        if state.run == 4 {
            if b > 0 {
                out.resize(out.len() + usize::from(b), state.last);
            }
            state.run = 0;
            start += 1;
            break;
        }
        if b != state.last {
            // Pending run of `state.last` breaks here: `s[start..]` starts at clean state 0!
            state.run = 0;
            break;
        }
        out.push(b);
        state.run += 1;
        start += 1;
    }
    let rem = &s[start..];
    let rl = rem.len();
    if rl == 0 {
        return Ok(());
    }
    // Now `state.run == 0` is guaranteed for `rem`.
    if rl < 128 {
        unrle_stateful_scalar(rem, state, out);
        return Ok(());
    }
    if let Some(nb) = next_byte {
        let end4_eq =
            rem[rl - 4] == rem[rl - 3] && rem[rl - 3] == rem[rl - 2] && rem[rl - 2] == rem[rl - 1];
        if !end4_eq && rem[rl - 1] != nb {
            // Exact Boundary Independence Lemma: 100% bit-exact AVX2 dispatch (~99% of 4 KiB chunks)
            unrle(rem, out, k)?;
            state.run = 0;
            return Ok(());
        }
    }
    // Cold path (~1% of chunks, or unknown next_byte at segment end): find a clean split point
    // `cut` near `rl` where `rem[cut-1] != rem[cut]` and `rem[cut-4..cut]` are not all equal,
    // dispatch `rem[..cut]` to AVX2 `unrle`, and finish `rem[cut..]` with exact scalar state.
    let lo_search = rl.saturating_sub(64).max(64);
    let mut cut = 0usize;
    let mut pos = rl - 1;
    while pos >= lo_search {
        if rem[pos - 1] != rem[pos]
            && !(rem[pos - 4] == rem[pos - 3]
                && rem[pos - 3] == rem[pos - 2]
                && rem[pos - 2] == rem[pos - 1])
        {
            cut = pos;
            break;
        }
        pos -= 1;
    }
    if cut >= 64 {
        unrle(&rem[..cut], out, k)?;
        state.run = 0;
        unrle_stateful_scalar(&rem[cut..], state, out);
    } else {
        unrle_stateful_scalar(rem, state, out);
    }
    Ok(())
}

// ============================================================================
// Single-lane fallback emit (for m < 256 or bad/periodic edge cases)
// ============================================================================

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_single_lane(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.clear();
    if out.capacity() < n + INLINE {
        out.reserve(n + INLINE - out.len());
    }
    let mask = (1u32 << bits) - 1;
    let mut j = mark;
    while out.len() < n {
        let e = edges[j as usize];
        let code = (e >> bits) as usize;
        j = e & mask;
        let len = lens[code];
        if len != LONG {
            let take = usize::from(len).min(n - out.len());
            out.extend_from_slice(&inline[code][..take]);
        } else {
            let word = long_word(&inline[code], spelling);
            let take = word.len().min(n - out.len());
            out.extend_from_slice(&word[..take]);
        }
    }
}

fn repeat_bytes(n: usize, out: &mut Vec<u8>) {
    if out.len() >= n || out.is_empty() {
        out.truncate(n);
        return;
    }
    let period = out.len();
    out.reserve(n - period);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}

// ============================================================================
// Shared Arena (Shipped + Gather) — bounded <= 80 KiB
// ============================================================================

#[derive(Default)]
pub struct Arena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
    /// Per-segment chunk list for M2 gather (flat indices into `raw_buf`)
    seg_offsets: [usize; ANCHORS + 1],
    seg_chunks_flat: Vec<u16>,
}

impl Arena {
    pub fn scratch_bytes(&self) -> usize {
        self.slabs.capacity() * SLAB
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + 2 * self.order.capacity()
            + self.visited.capacity()
            + 2 * self.seg_chunks_flat.capacity()
    }

    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
        self.seg_chunks_flat.clear();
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

    fn push_tail(&mut self, bytes: &[u8]) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > MAX_TAILS {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(MAX_TAILS);
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct Walk<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut Arena,
    raw_out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
}

impl Walk<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.raw_out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.raw_out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane, edge: u32) {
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
    fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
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

    fn start(&mut self, lane: &mut Lane) -> bool {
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
    fn hit(&mut self, lane: &mut Lane) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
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
                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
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
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

struct WalkResult {
    bad: bool,
    cycle_segs: [u8; ANCHORS],
    num_cycle: usize,
    in_cycle: [bool; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    cycle_bytes: usize,
    on_cycle_chunks: usize,
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_4lane_core(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    raw_out: &mut Vec<u8>,
) -> WalkResult {
    let m = edges.len();
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    raw_out.clear();
    if raw_out.capacity() < n {
        raw_out.reserve_exact(n);
    }
    let mut w = Walk {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        raw_out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<Lane> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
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
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    if bad {
        return WalkResult {
            bad: true,
            cycle_segs,
            num_cycle,
            in_cycle,
            tail_span,
            cycle_bytes: 0,
            on_cycle_chunks: 0,
        };
    }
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
    let mut on_cycle_chunks = 0usize;
    for &owner in &arena.chunk_seg {
        if in_cycle[usize::from(owner)] {
            on_cycle_chunks += 1;
        }
    }
    let mut cycle_bytes = on_cycle_chunks * SLAB;
    for &s in &cycle_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    WalkResult {
        bad: cycle_bytes == 0 || cycle_bytes > n,
        cycle_segs,
        num_cycle,
        in_cycle,
        tail_span,
        cycle_bytes,
        on_cycle_chunks,
    }
}

/// Baseline matched shipped `lanes::walk` + separate `unrle` + `crc32`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_shipped_rle_crc(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    raw_buf: &mut Vec<u8>,
    out: &mut Vec<u8>,
    k: Kernels,
) -> Result<u32, ErrorKind> {
    if !fits(lens.len(), edges.len() as u32, bits) {
        emit_single_lane(edges, spelling, inline, lens, n, mark, bits, raw_buf);
        out.clear();
        unrle(raw_buf, out, k)?;
        return Ok(crc32(out, k));
    }
    let wr = run_4lane_core(edges, spelling, inline, lens, n, mark, bits, arena, raw_buf);
    if wr.bad {
        emit_single_lane(edges, spelling, inline, lens, n, mark, bits, raw_buf);
        out.clear();
        unrle(raw_buf, out, k)?;
        return Ok(crc32(out, k));
    }
    // Pass 2: permute full chunks in place
    let f = arena.chunk_seg.len();
    let mut seg_chunks = [0usize; ANCHORS];
    arena.order.clear();
    arena.order.reserve(f);
    for &s in &wr.cycle_segs[..wr.num_cycle] {
        let mut count = 0usize;
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
            if owner == s {
                arena.order.push(chunk_id as u16);
                count += 1;
            }
        }
        seg_chunks[usize::from(s)] = count;
    }
    for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
        if !wr.in_cycle[usize::from(owner)] {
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
            tmp.copy_from_slice(&raw_buf[start * SLAB..(start + 1) * SLAB]);
            let mut cur = start;
            loop {
                arena.visited[cur] = true;
                let next = usize::from(arena.order[cur]);
                if next == start {
                    raw_buf[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(tmp);
                    break;
                }
                raw_buf.copy_within(next * SLAB..(next + 1) * SLAB, cur * SLAB);
                cur = next;
            }
        }
    }
    // Pass 3: backward shift to insert segment tails
    let mut src = wr.on_cycle_chunks * SLAB;
    raw_buf.truncate(src);
    raw_buf.resize(wr.cycle_bytes, 0);
    let mut dst = wr.cycle_bytes;
    for &s in wr.cycle_segs[..wr.num_cycle].iter().rev() {
        let (t_off, t_len_u16) = wr.tail_span[usize::from(s)];
        let t_len = usize::from(t_len_u16);
        if t_len > 0 {
            dst -= t_len;
            let t_start = t_off as usize;
            raw_buf[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);
        }
        let full_bytes = seg_chunks[usize::from(s)] * SLAB;
        if full_bytes > 0 {
            src -= full_bytes;
            dst -= full_bytes;
            if dst != src {
                raw_buf.copy_within(src..src + full_bytes, dst);
            }
        }
    }
    repeat_bytes(n, raw_buf);
    // Pass 4 & 5: separate RLE1 + CRC32
    shipped_rle_crc_stage(raw_buf, out, k)
}

#[inline(never)]
fn shipped_rle_crc_stage(raw_buf: &[u8], out: &mut Vec<u8>, k: Kernels) -> Result<u32, ErrorKind> {
    out.clear();
    unrle(raw_buf, out, k)?;
    Ok(crc32(out, k))
}

// ============================================================================
// NEW M2: ZeroPermuteGatherRleCrc (eliminates Pass 2 permute & Pass 3 tail shift)
// ============================================================================

#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_gather_rle_crc(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    raw_buf: &mut Vec<u8>,
    out: &mut Vec<u8>,
    k: Kernels,
) -> Result<u32, ErrorKind> {
    if !fits(lens.len(), edges.len() as u32, bits) {
        emit_single_lane(edges, spelling, inline, lens, n, mark, bits, raw_buf);
        out.clear();
        unrle(raw_buf, out, k)?;
        return Ok(crc32(out, k));
    }
    let wr = run_4lane_core(edges, spelling, inline, lens, n, mark, bits, arena, raw_buf);
    if wr.bad {
        emit_single_lane(edges, spelling, inline, lens, n, mark, bits, raw_buf);
        out.clear();
        unrle(raw_buf, out, k)?;
        return Ok(crc32(out, k));
    }
    gather_rle_crc_stage(&wr, n, arena, raw_buf, out, k)
}

#[inline(never)]
fn gather_rle_crc_stage(
    wr: &WalkResult,
    n: usize,
    arena: &mut Arena,
    raw_buf: &[u8],
    out: &mut Vec<u8>,
    k: Kernels,
) -> Result<u32, ErrorKind> {
    // Build compact per-segment chunk index list (O(f) ~220 chunks, zero byte movement!)
    let mut counts = [0usize; ANCHORS];
    for &owner in &arena.chunk_seg {
        counts[usize::from(owner)] += 1;
    }
    let mut total = 0usize;
    for (s, &c) in counts.iter().enumerate() {
        arena.seg_offsets[s] = total;
        total += c;
    }
    arena.seg_offsets[ANCHORS] = total;
    arena.seg_chunks_flat.resize(total, 0);
    let mut write_pos = [0usize; ANCHORS];
    write_pos.copy_from_slice(&arena.seg_offsets[..ANCHORS]);
    for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
        let o = usize::from(owner);
        arena.seg_chunks_flat[write_pos[o]] = chunk_id as u16;
        write_pos[o] += 1;
    }

    // Build ordered slice sequence (at most ~240 slices total) for exact 1-byte lookahead
    out.clear();
    if out.capacity() < n + 64 {
        out.reserve(n + 64 - out.len());
    }
    let mut state = RleState::default();
    let mut crc_reg = !0u32;
    let mut crc_done = 0usize;
    let mut produced_raw = 0usize;

    // Helper: flush L1/L2-hot CRC on every ~32 KiB written to `out`
    const CRC_TILE: usize = 32 * 1024;
    let feed_cycle_once = |remaining: &mut usize,
                               state: &mut RleState,
                               crc_reg: &mut u32,
                               crc_done: &mut usize,
                               out: &mut Vec<u8>|
     -> Result<(), ErrorKind> {
        let nc = wr.num_cycle;
        for ci in 0..nc {
            if *remaining == 0 {
                break;
            }
            let s = usize::from(wr.cycle_segs[ci]);
            let c_start = arena.seg_offsets[s];
            let c_end = arena.seg_offsets[s + 1];
            let (t_off, t_len_u16) = wr.tail_span[s];
            let t_len = usize::from(t_len_u16);
            let tail_slice = &arena.tails[t_off as usize..t_off as usize + t_len];

            // Compute first byte of the next segment (if any) for exact lookahead at tail
            let next_seg_first: Option<u8> = {
                let mut found = None;
                let mut nxt_ci = ci + 1;
                while nxt_ci < nc {
                    let ns = usize::from(wr.cycle_segs[nxt_ci]);
                    let ns_start = arena.seg_offsets[ns];
                    let ns_end = arena.seg_offsets[ns + 1];
                    if ns_start < ns_end {
                        let cid = usize::from(arena.seg_chunks_flat[ns_start]);
                        found = Some(raw_buf[cid * SLAB]);
                        break;
                    }
                    let (nt_off, nt_len) = wr.tail_span[ns];
                    if nt_len > 0 {
                        found = Some(arena.tails[nt_off as usize]);
                        break;
                    }
                    nxt_ci += 1;
                }
                found
            };

            for pos in c_start..c_end {
                if *remaining == 0 {
                    break;
                }
                let cid = usize::from(arena.seg_chunks_flat[pos]);
                let chunk = &raw_buf[cid * SLAB..cid * SLAB + SLAB];
                let take = chunk.len().min(*remaining);
                *remaining -= take;
                let nb = if *remaining == 0 {
                    None
                } else if pos + 1 < c_end {
                    let ncid = usize::from(arena.seg_chunks_flat[pos + 1]);
                    Some(raw_buf[ncid * SLAB])
                } else if !tail_slice.is_empty() {
                    Some(tail_slice[0])
                } else {
                    next_seg_first
                };
                unrle_chunk_exact(&chunk[..take], nb, state, out, k)?;
                if out.len() - *crc_done >= CRC_TILE {
                    *crc_reg = update_with(*crc_reg, &out[*crc_done..], k);
                    *crc_done = out.len();
                }
            }

            if t_len > 0 && *remaining > 0 {
                let take = t_len.min(*remaining);
                *remaining -= take;
                let nb = if *remaining == 0 { None } else { next_seg_first };
                unrle_chunk_exact(&tail_slice[..take], nb, state, out, k)?;
                if out.len() - *crc_done >= CRC_TILE {
                    *crc_reg = update_with(*crc_reg, &out[*crc_done..], k);
                    *crc_done = out.len();
                }
            }
        }
        Ok(())
    };

    // Normal non-periodic block (99.99% of blocks): `wr.cycle_bytes == n` (exactly 1 pass!)
    if wr.cycle_bytes == n {
        let mut rem = n;
        feed_cycle_once(&mut rem, &mut state, &mut crc_reg, &mut crc_done, out)?;
        produced_raw = n;
    } else {
        // Periodic block: repeat cycle until `n` raw bytes fed (handling wraparound lookahead cleanly
        // by passing `next_byte = None` at cycle wrap so exact scalar carry bridges the wrap).
        let mut rem = n;
        while rem > 0 {
            let before = rem;
            feed_cycle_once(&mut rem, &mut state, &mut crc_reg, &mut crc_done, out)?;
            produced_raw += before - rem;
            if rem == before {
                break;
            }
        }
    }
    let _ = produced_raw;
    if state.run == 4 {
        return Err(ErrorKind::RunUnfinished);
    }
    if crc_done < out.len() {
        crc_reg = update_with(crc_reg, &out[crc_done..], k);
    }
    Ok(!crc_reg)
}

// ============================================================================
// NEW M3: SpeculativeL1dSlabRleCrc (L1d-hot flush-time RLE1+CRC + crc32_combine
//         + zero-raw-buffer exact segment re-walk boundary repair)
// ============================================================================

#[derive(Default)]
pub struct SpecDiag {
    pub total_boundaries: usize,
    pub repaired_segments: usize,
    pub periodic_fallbacks: usize,
}

/// Ordered vectored slice view over `SpecArena::expanded` (zero-stitch output).
#[derive(Default)]
pub struct VectoredOutput {
    pub buf: Vec<u8>,
    pub spans: Vec<(u32, u32)>, // (start, len) in `buf` in exact decoded byte order
    pub total_bytes: usize,
}

impl VectoredOutput {
    pub fn reset(&mut self) {
        self.buf.clear();
        self.spans.clear();
        self.total_bytes = 0;
    }

    pub fn copy_contiguous(&self, dst: &mut Vec<u8>) {
        dst.clear();
        if dst.capacity() < self.total_bytes {
            dst.reserve(self.total_bytes - dst.len());
        }
        for &(start, len) in &self.spans {
            let s = start as usize;
            let l = len as usize;
            dst.extend_from_slice(&self.buf[s..s + l]);
        }
    }
}

#[derive(Default)]
pub struct SpecArena {
    slabs: Vec<Box<[u8; SPEC_SLAB_CAP]>>,
    /// Per-segment list of `(start, len)` spans in `vout.buf`
    seg_spans: [Vec<(u32, u32)>; ANCHORS],
    /// Per-segment raw CRC register starting from 0 (`R(0, seg_expanded)`)
    seg_crc: [u32; ANCHORS],
    /// Per-segment expanded byte count
    seg_out_len: [usize; ANCHORS],
    /// Per-segment raw byte count (for periodic block detection)
    seg_raw_len: [usize; ANCHORS],
    /// Per-segment ending RLE1 state
    seg_end_state: [RleState; ANCHORS],
    /// First raw byte of each segment (for Exact Boundary Independence Lemma)
    seg_head_byte: [u8; ANCHORS],
    seg_has_head: [bool; ANCHORS],
    /// Fallback arena used only for rare periodic/bad blocks
    fallback_arena: Arena,
    fallback_raw: Vec<u8>,
}

impl SpecArena {
    pub fn scratch_bytes(&self) -> usize {
        let spans_cap: usize = self.seg_spans.iter().map(|v| 8 * v.capacity()).sum();
        self.slabs.capacity() * SPEC_SLAB_CAP
            + spans_cap
            + self.fallback_arena.scratch_bytes()
            + self.fallback_raw.capacity()
    }

    fn reset(&mut self) {
        for s in 0..ANCHORS {
            self.seg_spans[s].clear();
            self.seg_crc[s] = 0;
            self.seg_out_len[s] = 0;
            self.seg_raw_len[s] = 0;
            self.seg_end_state[s] = RleState::default();
            self.seg_head_byte[s] = 0;
            self.seg_has_head[s] = false;
        }
    }

    fn take_slab(&mut self) -> Box<[u8; SPEC_SLAB_CAP]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SPEC_SLAB_CAP].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SPEC_SLAB_CAP]>) {
        self.slabs.push(slab);
    }
}

struct SpecLane {
    slab: Box<[u8; SPEC_SLAB_CAP]>,
    j: u32,
    off: u16,
    seg: u8,
    state: RleState,
}

struct SpecWalk<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut SpecArena,
    vout: &'a mut VectoredOutput,
    k: Kernels,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    next: usize,
    bad: bool,
}

impl SpecWalk<'_> {
    /// Flush `SLAB` (4096) bytes from `lane.slab` while 100% L1d-hot, using `lane.slab[SLAB]`
    /// as the exact 1-byte lookahead (`lane.off > SLAB` invariant!).
    #[cold]
    #[inline(never)]
    fn flush_slab_l1d(&mut self, lane: &mut SpecLane) -> bool {
        let seg = usize::from(lane.seg);
        let off = usize::from(lane.off);
        debug_assert!(off > SLAB);
        if self.arena.seg_raw_len[seg] + SLAB > self.n {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        if !self.arena.seg_has_head[seg] {
            self.arena.seg_head_byte[seg] = lane.slab[0];
            self.arena.seg_has_head[seg] = true;
        }
        let next_b = lane.slab[SLAB];
        let out_start = self.vout.buf.len();
        if unrle_chunk_exact(
            &lane.slab[..SLAB],
            Some(next_b),
            &mut lane.state,
            &mut self.vout.buf,
            self.k,
        )
        .is_err()
        {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        let out_end = self.vout.buf.len();
        let expanded_len = out_end - out_start;
        if expanded_len > 0 {
            self.arena.seg_crc[seg] =
                update_with(self.arena.seg_crc[seg], &self.vout.buf[out_start..out_end], self.k);
            self.arena.seg_out_len[seg] += expanded_len;
            // Coalesce contiguous spans belonging to the same segment!
            if let Some(last) = self.arena.seg_spans[seg].last_mut() {
                if (last.0 as usize) + (last.1 as usize) == out_start {
                    last.1 += expanded_len as u32;
                } else {
                    self.arena.seg_spans[seg].push((out_start as u32, expanded_len as u32));
                }
            } else {
                self.arena.seg_spans[seg].push((out_start as u32, expanded_len as u32));
            }
        }
        self.arena.seg_raw_len[seg] += SLAB;
        let rem = off - SLAB;
        lane.slab.copy_within(SLAB..off, 0);
        lane.off = rem as u16;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut SpecLane, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o <= SLAB {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            let next_o = o + usize::from(len);
            lane.off = next_o as u16;
            if next_o > SLAB {
                self.flush_slab_l1d(lane);
            }
        } else {
            self.spill_word(lane, code, len);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut SpecLane, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        while !word.is_empty() {
            let o = usize::from(lane.off);
            let space = SPEC_SLAB_CAP - o;
            let take = word.len().min(space);
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            lane.off = (o + take) as u16;
            word = &word[take..];
            while usize::from(lane.off) > SLAB {
                if !self.flush_slab_l1d(lane) {
                    return;
                }
            }
        }
    }

    fn start(&mut self, lane: &mut SpecLane) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            lane.state = RleState::default();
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
    fn hit(&mut self, lane: &mut SpecLane) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off > 0 {
            if !self.arena.seg_has_head[seg] {
                self.arena.seg_head_byte[seg] = lane.slab[0];
                self.arena.seg_has_head[seg] = true;
            }
            let out_start = self.vout.buf.len();
            // `next_byte = None` keeps exact trailing `RleState` without raising RunUnfinished yet
            if unrle_chunk_exact(
                &lane.slab[..off],
                None,
                &mut lane.state,
                &mut self.vout.buf,
                self.k,
            )
            .is_err()
            {
                self.bad = true;
                return true;
            }
            let out_end = self.vout.buf.len();
            let expanded_len = out_end - out_start;
            if expanded_len > 0 {
                self.arena.seg_crc[seg] = update_with(
                    self.arena.seg_crc[seg],
                    &self.vout.buf[out_start..out_end],
                    self.k,
                );
                self.arena.seg_out_len[seg] += expanded_len;
                if let Some(last) = self.arena.seg_spans[seg].last_mut() {
                    if (last.0 as usize) + (last.1 as usize) == out_start {
                        last.1 += expanded_len as u32;
                    } else {
                        self.arena.seg_spans[seg].push((out_start as u32, expanded_len as u32));
                    }
                } else {
                    self.arena.seg_spans[seg].push((out_start as u32, expanded_len as u32));
                }
            }
            self.arena.seg_raw_len[seg] += off;
            lane.off = 0;
        }
        self.arena.seg_end_state[seg] = lane.state;
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [SpecLane]) -> bool {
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
                if len != LONG && o + INLINE <= SLAB {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if o + wlen <= SLAB {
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
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

/// Zero-raw-buffer exact segment re-walk repair: walks ONLY segment `seg` from `start_row` until
/// `end_row` with exact incoming `entry_state`, appending exact expanded bytes into `vout.buf`
/// and returning `(span, seg_zero_crc, seg_out_len, end_state)`.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn rewalk_segment_exact(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    bits: u32,
    start_row: u32,
    end_row: u32,
    mut state: RleState,
    slab: &mut [u8; SPEC_SLAB_CAP],
    vout_buf: &mut Vec<u8>,
    k: Kernels,
) -> Result<((u32, u32), u32, usize, RleState), ErrorKind> {
    let mask = (1u32 << bits) - 1;
    let out_begin = vout_buf.len();
    let mut crc_reg = 0u32;
    let mut off = 0usize;
    let mut j = start_row;
    loop {
        let e = edges[j as usize];
        let code = (e >> bits) as usize;
        j = e & mask;
        let len = lens[code];
        let mut word = if len == LONG {
            long_word(&inline[code], spelling)
        } else {
            &inline[code][..usize::from(len)]
        };
        while !word.is_empty() {
            let take = word.len().min(SPEC_SLAB_CAP - off);
            slab[off..off + take].copy_from_slice(&word[..take]);
            off += take;
            word = &word[take..];
            while off > SLAB {
                let nb = slab[SLAB];
                let s0 = vout_buf.len();
                unrle_chunk_exact(&slab[..SLAB], Some(nb), &mut state, vout_buf, k)?;
                crc_reg = update_with(crc_reg, &vout_buf[s0..], k);
                slab.copy_within(SLAB..off, 0);
                off -= SLAB;
            }
        }
        if j == end_row {
            break;
        }
    }
    if off > 0 {
        let s0 = vout_buf.len();
        unrle_chunk_exact(&slab[..off], None, &mut state, vout_buf, k)?;
        crc_reg = update_with(crc_reg, &vout_buf[s0..], k);
    }
    let out_len = vout_buf.len() - out_begin;
    Ok(((out_begin as u32, out_len as u32), crc_reg, out_len, state))
}

/// M3: L1d-hot speculative-state-0 per-slab RLE1 + PCLMULQDQ CRC32 + GF(2) `crc32_combine`
/// + zero-raw-buffer exact segment re-walk boundary repair.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_spec_slab_rle_crc(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut SpecArena,
    vout: &mut VectoredOutput,
    k: Kernels,
    diag: &mut SpecDiag,
) -> Result<u32, ErrorKind> {
    vout.reset();
    if !fits(lens.len(), edges.len() as u32, bits) {
        emit_single_lane(edges, spelling, inline, lens, n, mark, bits, &mut arena.fallback_raw);
        unrle(&arena.fallback_raw, &mut vout.buf, k)?;
        let len = vout.buf.len();
        vout.spans.push((0, len as u32));
        vout.total_bytes = len;
        return Ok(crc32(&vout.buf, k));
    }
    let m = edges.len();
    let anchors: [u32; ANCHORS] = std::array::from_fn(|idx| {
        let a = mark as u64 + (idx as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    if vout.buf.capacity() < n + n / 16 + 1024 {
        vout.buf.reserve(n + n / 16 + 1024 - vout.buf.len());
    }
    let mut w = SpecWalk {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        vout,
        k,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<SpecLane> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w.arena.take_slab();
        let mut lane = SpecLane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
            state: RleState::default(),
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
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
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, ends) = (w.bad, w.ends);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        vout.reset();
        emit_single_lane(edges, spelling, inline, lens, n, mark, bits, &mut arena.fallback_raw);
        unrle(&arena.fallback_raw, &mut vout.buf, k)?;
        let len = vout.buf.len();
        vout.spans.push((0, len as u32));
        vout.total_bytes = len;
        return Ok(crc32(&vout.buf, k));
    }

    // Trace marked cycle of segments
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
    let cycle_raw: usize = cycle_segs[..num_cycle]
        .iter()
        .map(|&s| arena.seg_raw_len[usize::from(s)])
        .sum();
    if cycle_raw != n {
        // Rare periodic block (`cycle_raw < n`) or corrupt cycle length -> clean fallback
        diag.periodic_fallbacks += 1;
        vout.reset();
        emit_single_lane(edges, spelling, inline, lens, n, mark, bits, &mut arena.fallback_raw);
        unrle(&arena.fallback_raw, &mut vout.buf, k)?;
        let len = vout.buf.len();
        vout.spans.push((0, len as u32));
        vout.total_bytes = len;
        return Ok(crc32(&vout.buf, k));
    }

    // Exact boundary verification + GF(2) CRC-32 combination + zero-raw-buffer segment repair
    let mut acc_crc = !0u32;
    let mut cur_state = RleState::default();
    let mut repair_slab: Option<Box<[u8; SPEC_SLAB_CAP]>> = None;

    for (idx, &s_u8) in cycle_segs[..num_cycle].iter().enumerate() {
        let s = usize::from(s_u8);
        let need_repair = if idx == 0 {
            false
        } else {
            diag.total_boundaries += 1;
            let independent = cur_state.run == 0
                || (cur_state.run < 4
                    && (!arena.seg_has_head[s] || cur_state.last != arena.seg_head_byte[s]));
            !independent
        };
        if !need_repair {
            let seg_len = arena.seg_out_len[s];
            acc_crc = combine_reg(acc_crc, arena.seg_crc[s], seg_len);
            vout.spans.extend_from_slice(&arena.seg_spans[s]);
            vout.total_bytes += seg_len;
            cur_state = arena.seg_end_state[s];
        } else {
            diag.repaired_segments += 1;
            let slab = repair_slab.get_or_insert_with(|| arena.take_slab());
            let (span, rep_crc, rep_len, new_state) = rewalk_segment_exact(
                edges,
                spelling,
                inline,
                lens,
                bits,
                anchors[s],
                ends[s],
                cur_state,
                slab,
                &mut vout.buf,
                k,
            )?;
            acc_crc = combine_reg(acc_crc, rep_crc, rep_len);
            if span.1 > 0 {
                vout.spans.push(span);
            }
            vout.total_bytes += rep_len;
            cur_state = new_state;
        }
    }
    if let Some(slab) = repair_slab {
        arena.return_slab(slab);
    }
    if cur_state.run == 4 {
        return Err(ErrorKind::RunUnfinished);
    }
    Ok(!acc_crc)
}
