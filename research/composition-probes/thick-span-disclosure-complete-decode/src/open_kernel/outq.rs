#![forbid(unsafe_code)]
#![allow(dead_code)]
//! The thin queues in the block's output buffer (the Mechanisms line's `OutQ16`,
//! `docs/journal/2026-11-21-carbon-cycle16-swar-outq16.md` on `research/carbon-word-transport`).
//!
//! The first pass queues each byte's retained ranks; the wiring reads them; only then does the
//! walk write the block's bytes into `out`. So the queues live in `out` itself, which the walk
//! writes over: no buffer of their own, and the cache lines they use are the ones the walk is
//! about to write. (The line's ablation: the same chunks in a buffer of their own lost the
//! gain, so the reuse of `out`'s lines, not the chunking, is what it buys.)
//!
//! **The layout:** `out` (its `n + 16` bytes) is cut into chunks of `CHUNK` ranks, two bytes a
//! rank. Each byte's queue is a list of chunks, taken in turn as the queues fill, linked by
//! `Spill::next`; a chunk past the end of `out` is an overflow chunk in `Spill::ovf` (none on a
//! full block of up to about 318,000 retained rows; every chunk on a block under 1 KiB).
//!
//! **The ranks in 16 bits:** a queue keeps a rank's low 16 bits. Its high bits, the rank's
//! epoch, are recovered from `Spill::cuts`: when the retained rows reach a multiple of 2^16
//! (a run is split there), every byte's queue length is recorded, so the entries of byte `a`'s
//! queue before `cuts[e][a]` are of epochs up to `e`, and the queue's entries are read in order.
//!
//! **Safety:** no `unsafe`; every index is bounds-checked (or statically proved via fixed-size
//! arrays and `std::cell::Cell`).

#![forbid(unsafe_code)]

use std::cell::Cell;

/// Usable ranks a chunk holds on the shipped path: leaves 16 guard ranks (32 B) at the end of
/// each `2 * STRIDE` byte chunk so any `w <= 16` thin run with `cur + 2*w <= end` writes 32 B
/// safely inside the chunk without hitting `push_slow` (0 overflow chunks on Wikidata)
pub(super) const CHUNK: usize = 1008;
/// Power-of-2 chunk stride (ranks) on the shipped path
pub(super) const STRIDE: usize = 1024;
/// Usable ranks per chunk on the `mtf-fold` path
/// Power-of-2 chunk stride (ranks) on the `mtf-fold` path
/// No chunk
const NONE: u32 = u32::MAX;
/// Ranks an epoch holds
pub(super) const EPOCH: u32 = 1 << 16;
/// High bit of `fill[a]` marking an overflow (or not-yet-allocated) chunk when `HAS_GUARD` is
/// enabled: folds `tail < in_out` into the single `f.wrapping_add(w) <= C` check on the fast path
const OVF_BIT: u32 = 1 << 31;

/// The queues' state kept between blocks: the chunks' links, the overflow chunks and the
/// epochs' cuts (on the admitted blocks, a few KiB in all)
#[derive(Default)]
pub(super) struct Spill {
    next: Vec<u32>,
    ovf: Vec<u8>,
    cuts: Vec<[u32; 256]>,
    /// (test only) the chunks the last block's first pass took
    #[cfg(test)]
    pub(super) taken: u32,
    /// (test only) overflow chunks taken by the last block
    #[cfg(test)]
    ovf_chunks: usize,
}

impl Spill {
    /// (test only) the scratch it keeps, in bytes
    #[cfg(test)]
    pub(super) fn scratch(&self) -> usize {
        4 * self.next.capacity() + self.ovf.capacity() + 1024 * self.cuts.capacity()
    }

    /// (test only) the overflow chunks the last block took
    #[cfg(test)]
    pub(super) fn overflow(&self) -> usize {
        self.ovf_chunks
    }
}

/// The queues while the first pass writes them (`C` usable ranks per `2 * STRIDE` byte chunk;
/// `512/512` on the shipped path, `C/STRIDE` with a 16-rank guard zone under `mtf-fold`)
pub(super) struct QueuesOf<'a, const C: usize, const STRIDE: usize = CHUNK> {
    out: &'a mut [u8],
    spill: &'a mut Spill,
    /// chunks `out` holds
    in_out: u32,
    /// chunks taken
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    /// ranks in each byte's last chunk (`C` before its first; bit 31 set on overflow chunks when
    /// `HAS_GUARD` holds)
    fill: [u32; 256],
    /// the retained ranks the block may have (`Cap::m`)
    limit: u32,
    /// (sticky) a push went past `limit`: the block is refused, and no chunk is taken after
    over: bool,
}

/// Shipped queues (`CHUNK` usable ranks per `2 * STRIDE` byte chunk)
pub(super) type Queues<'a> = QueuesOf<'a, CHUNK, STRIDE>;

/// Where the queues are, once written: each byte's first chunk
pub struct Heads {
    heads: [u32; 256],
    in_out: u32,
}

impl<'a, const C: usize, const STRIDE: usize> QueuesOf<'a, C, STRIDE> {
    const BYTES: usize = 2 * STRIDE;
    const HAS_GUARD: bool = C + 16 <= STRIDE;

    /// Empty queues in `out`, whose bytes are free until the walk, for at most `limit` ranks
    pub(super) fn new(out: &'a mut [u8], spill: &'a mut Spill, limit: u32) -> Self {
        spill.ovf.clear();
        spill.cuts.clear();
        #[cfg(test)]
        {
            spill.ovf_chunks = 0;
        }
        let init_fill = if Self::HAS_GUARD {
            OVF_BIT | (C as u32)
        } else {
            C as u32
        };
        QueuesOf {
            in_out: (out.len() / Self::BYTES) as u32,
            out,
            spill,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            fill: [init_fill; 256],
            limit,
            over: false,
        }
    }

    /// Whether a push went past the queues' limit (the block is refused)
    pub(super) fn over(&self) -> bool {
        self.over
    }

    /// (test only) the chunks taken
    #[cfg(test)]
    pub(super) fn chunks(&self) -> u32 {
        self.chunks
    }

    pub(super) fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
        }
    }

    /// Queue the `w` ranks from `m` for byte `a`, whose queue length (before them) is
    /// `thin[a]`. A thin run has at most 16 rows, so the common case is one fixed block of 16
    /// ranks written (an iota from `m`), its first `w` kept: within the byte's last chunk, in
    /// `out`, and within an epoch. Anything else takes `push_slow`.
    #[inline(always)]
    pub(super) fn push(&mut self, a: usize, m: u32, w: u32, thin: &[u32; 256]) {
        if Self::HAS_GUARD {
            let f = self.fill[a];
            let next_f = f.wrapping_add(w);
            let lo = m & (EPOCH - 1);
            if w <= 16 && next_f <= C as u32 && lo + w < EPOCH {
                let at = self.tails[a] as usize * Self::BYTES + 2 * (f as usize);
                let iota: [u16; 16] = std::array::from_fn(|i| (lo as u16).wrapping_add(i as u16));
                for (d, v) in self.out[at..at + 32].chunks_exact_mut(2).zip(iota) {
                    d.copy_from_slice(&v.to_le_bytes());
                }
                self.fill[a] = next_f;
                return;
            }
            self.push_slow(a, m, w, thin);
            return;
        }
        let f = self.fill[a] as usize;
        let lo = m & (EPOCH - 1);
        let tail = self.tails[a];
        if w <= 16 && f + 16 <= C && lo + w < EPOCH && tail < self.in_out {
            let at = tail as usize * Self::BYTES + 2 * f;
            let iota: [u16; 16] = std::array::from_fn(|i| (lo as u16).wrapping_add(i as u16));
            for (d, v) in self.out[at..at + 32].chunks_exact_mut(2).zip(iota) {
                d.copy_from_slice(&v.to_le_bytes());
            }
            self.fill[a] = (f as u32) + w;
        } else {
            self.push_slow(a, m, w, thin);
        }
    }

    /// Guard-zone `push` for thin runs (`1 <= w <= 16`) inside `mtf-fold`'s batch flush loop.
    /// Because `OVF_BIT` is set in `fill[a]` before the first chunk and on overflow chunks,
    /// `f.wrapping_add(w) <= C` proves `f < C < OVF_BIT`, `tails[a] < in_out`, and `f + 16 <= STRIDE`
    /// in a single unsigned compare. When `NO_EPOCH` is true, the caller proved the entire batch
    /// cannot reach an epoch boundary, eliminating the epoch check as well.
    pub(super) fn push_thin_fast<const NO_EPOCH: bool>(
        &mut self,
        a: usize,
        m: u32,
        w: u32,
        thin: &[u32; 256],
    ) {
        debug_assert!(Self::HAS_GUARD && w <= 16);
        let f = self.fill[a];
        let next_f = f.wrapping_add(w);
        let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
        if next_f <= C as u32 && epoch_ok {
            let at = self.tails[a] as usize * Self::BYTES + 2 * (f as usize);
            let lo = m as u16;
            let iota: [u16; 16] = std::array::from_fn(|i| lo.wrapping_add(i as u16));
            for (d, v) in self.out[at..at + 32].chunks_exact_mut(2).zip(iota) {
                d.copy_from_slice(&v.to_le_bytes());
            }
            self.fill[a] = next_f;
        } else {
            self.push_slow(a, m, w, thin);
        }
    }

    /// `push` across a chunk's end or an epoch's, into an overflow chunk, or of more than 16
    /// ranks (a limit above 16, in the tests): rank by rank. Past the queues' `limit` it sets
    /// `over` and writes nothing: every chunk is taken here, so the queues take none once the
    /// block is refused, and `push` itself pays nothing for the limit (only a chunk's end
    /// brings it here, and its fast case writes within a chunk already taken).
    #[cold]
    #[inline(never)]
    fn push_slow(&mut self, a: usize, mut m: u32, w: u32, thin: &[u32; 256]) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut left = w;
        while left > 0 {
            let f_cur = if Self::HAS_GUARD {
                (self.fill[a] & !OVF_BIT) as usize
            } else {
                self.fill[a] as usize
            };
            if f_cur == C {
                self.take_chunk(a);
            }
            let f = if Self::HAS_GUARD {
                (self.fill[a] & !OVF_BIT) as usize
            } else {
                self.fill[a] as usize
            };
            let lo = m & (EPOCH - 1);
            // Write at most 4 ranks (8 bytes) per outer step without an inner loop so
            // `-C target-cpu=native` never auto-vectorizes to 256-bit YMM or emits `vzeroupper`.
            let take = left.min((C - f) as u32).min(EPOCH - lo).min(4);
            let chunk = self.chunk_mut(self.tails[a]);
            let dst = &mut chunk[2 * f..][..2 * (take as usize)];
            let mut v = lo as u16;
            let mut it = dst.chunks_exact_mut(2);
            if let Some(d) = it.next() {
                d.copy_from_slice(&v.to_le_bytes());
                v = v.wrapping_add(1);
            }
            if let Some(d) = it.next() {
                d.copy_from_slice(&v.to_le_bytes());
                v = v.wrapping_add(1);
            }
            if let Some(d) = it.next() {
                d.copy_from_slice(&v.to_le_bytes());
                v = v.wrapping_add(1);
            }
            if let Some(d) = it.next() {
                d.copy_from_slice(&v.to_le_bytes());
            }
            self.fill[a] += take;
            m += take;
            left -= take;
            if m % EPOCH == 0 {
                // the epoch's end: every queue's length, this byte's with the ranks so far
                let mut cut = *thin;
                cut[a] += w - left;
                self.spill.cuts.push(cut);
            }
        }
    }

    /// A new last chunk for byte `a`
    fn take_chunk(&mut self, a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out {
            let need = ((id - self.in_out) as usize + 1) * Self::BYTES;
            if self.spill.ovf.len() < need {
                self.spill.ovf.resize(need, 0);
            }
            #[cfg(test)]
            {
                self.spill.ovf_chunks = self.spill.ovf_chunks.max((id - self.in_out) as usize + 1);
            }
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, NONE);
        }
        self.spill.next[id as usize] = NONE;
        if self.heads[a] == NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        self.fill[a] = if Self::HAS_GUARD && id >= self.in_out {
            OVF_BIT
        } else {
            0
        };
    }

    fn chunk_mut(&mut self, id: u32) -> &mut [u8] {
        if id < self.in_out {
            let at = id as usize * Self::BYTES;
            &mut self.out[at..at + Self::BYTES]
        } else {
            let at = (id - self.in_out) as usize * Self::BYTES;
            &mut self.spill.ovf[at..at + Self::BYTES]
        }
    }
}

/// Packed 8-byte per-byte queue write cursor for the split-borrowed `OutQ16` fast path.
///
/// Keeping `cur` and `end` (byte offsets into `out`) in one 2 KiB stack array lets the hot
/// thin-run loop check chunk allocation, in-`out` placement, and guard-zone capacity in a single
/// `cur + 2*w <= end` compare, and lets `thin[a]` be derived lazily on cold events rather than
/// updated with a random read-modify-write on every thin run.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub(super) struct Slot8 {
    /// Current byte offset inside `out` for the next rank write (`0` when unallocated or overflow)
    pub(super) cur: u32,
    /// Exclusive byte end of usable area in current chunk (`base + 2 * C`; `0` when unallocated or overflow)
    pub(super) end: u32,
}

/// Cold `OutQ16` state split out of the hot thin-run loop so LLVM hoists `out.ptr`/`out.len()`,
/// `slots`, and `m` in registers with zero stack reloads in `#![forbid(unsafe_code)]`.
pub(super) struct OutQMeta<'a, const C: usize, const STRIDE: usize> {
    spill: &'a mut Spill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    /// Ranks written in the current overflow chunk (valid only when `slots[a].end == 0 && heads[a] != NONE`)
    ovf_fill: [u32; 256],
    /// Committed `in_out` chunk rank capacity plus exact ranks written into overflow chunks.
    /// Invariant: `thin[a] == cap_thin[a] - ((slots[a].end - slots[a].cur) >> 1)` at every point.
    cap_thin: [u32; 256],
    limit: u32,
    over: bool,
}

#[inline(always)]
fn write_up_to_4(dst: &mut [u8], mut v: u16) {
    let mut it = dst.chunks_exact_mut(2);
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
    }
}

/// Write 16 consecutive `u16` low ranks starting at `lo` into a 32-byte slice (branchless SSE2).
#[inline(always)]
pub(super) fn write_iota16(dst: &mut [u8], lo: u16) {
    let iota: [u16; 16] = std::array::from_fn(|i| lo.wrapping_add(i as u16));
    for (d, v) in dst.chunks_exact_mut(2).zip(iota) {
        d.copy_from_slice(&v.to_le_bytes());
    }
}

impl<'a, const C: usize, const STRIDE: usize> OutQMeta<'a, C, STRIDE> {
    const BYTES: usize = 2 * STRIDE;

    pub(super) fn new(out_len: usize, spill: &'a mut Spill, limit: u32) -> Self {
        const { assert!(C + 16 <= STRIDE) };
        spill.ovf.clear();
        spill.cuts.clear();
        #[cfg(test)]
        {
            spill.ovf_chunks = 0;
        }
        OutQMeta {
            in_out: (out_len / Self::BYTES) as u32,
            spill,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            ovf_fill: [0; 256],
            cap_thin: [0; 256],
            limit,
            over: false,
        }
    }

    #[inline(always)]
    pub(super) fn thin_of(&self, slots: &[Slot8; 256], a: usize) -> u32 {
        let s = slots[a];
        self.cap_thin[a] - ((s.end - s.cur) >> 1)
    }

    pub(super) fn all_thin(&self, slots: &[Slot8; 256]) -> [u32; 256] {
        std::array::from_fn(|a| self.thin_of(slots, a))
    }

    pub(super) fn over(&self) -> bool {
        self.over
    }

    #[cfg(test)]
    pub(super) fn chunks(&self) -> u32 {
        self.chunks
    }

    pub(super) fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
        }
    }

    fn take_chunk(&mut self, slots: &mut [Slot8; 256], a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out {
            let need = ((id - self.in_out) as usize + 1) * Self::BYTES;
            if self.spill.ovf.len() < need {
                self.spill.ovf.resize(need, 0);
            }
            #[cfg(test)]
            {
                self.spill.ovf_chunks = self.spill.ovf_chunks.max((id - self.in_out) as usize + 1);
            }
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, NONE);
        }
        self.spill.next[id as usize] = NONE;
        if self.heads[a] == NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        if id < self.in_out {
            let base = (id as usize * Self::BYTES) as u32;
            slots[a] = Slot8 {
                cur: base,
                end: base + (2 * C) as u32,
            };
            self.cap_thin[a] += C as u32;
        } else {
            slots[a] = Slot8 { cur: 0, end: 0 };
            self.ovf_fill[a] = 0;
        }
    }

    #[cold]
    #[inline(never)]
    pub(super) fn push_slow(
        &mut self,
        out: &mut [u8],
        slots: &mut [Slot8; 256],
        a: usize,
        mut m: u32,
        w: u32,
    ) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut left = w;
        while left > 0 {
            let s = slots[a];
            let f_cur = if s.end == 0 {
                if self.heads[a] == NONE {
                    C
                } else {
                    self.ovf_fill[a] as usize
                }
            } else {
                C - ((s.end - s.cur) >> 1) as usize
            };
            if f_cur == C {
                self.take_chunk(slots, a);
            }
            let s = slots[a];
            let lo = m & (EPOCH - 1);
            if s.end != 0 {
                let rem = (s.end - s.cur) >> 1;
                let take = left.min(rem).min(EPOCH - lo).min(4);
                let cur = s.cur as usize;
                let dst = &mut out[cur..cur + 2 * (take as usize)];
                write_up_to_4(dst, lo as u16);
                slots[a].cur = s.cur + 2 * take;
                m += take;
                left -= take;
            } else {
                let f = self.ovf_fill[a] as usize;
                let take = left.min((C - f) as u32).min(EPOCH - lo).min(4);
                let id = self.tails[a];
                let base = (id - self.in_out) as usize * Self::BYTES + 2 * f;
                let dst = &mut self.spill.ovf[base..base + 2 * (take as usize)];
                write_up_to_4(dst, lo as u16);
                self.ovf_fill[a] += take;
                self.cap_thin[a] += take;
                m += take;
                left -= take;
            }
            if m % EPOCH == 0 {
                let cut = self.all_thin(slots);
                self.spill.cuts.push(cut);
            }
        }
    }
}

/// Register-resident cursor over one byte's `OutQ16` queue.
///
/// `cur` holds the remaining little-endian `u16` bytes within the current chunk and current epoch.
/// Refilling takes values and returns a new `CursorState` by value so LLVM keeps `cur` and
/// `epoch` in registers across bands without spilling a `&mut Self` pointer to the stack.
#[derive(Clone, Copy)]
struct CursorState<'a> {
    cur: &'a [u8],
    id: u32,
    at_end: usize,
    read_end: u32,
    epoch: u32,
    cut: u32,
}

#[inline(always)]
fn cursor_init<'a, const C: usize, const STRIDE: usize>(
    out: &'a [u8],
    spill: &'a Spill,
    heads: &Heads,
    a: usize,
) -> CursorState<'a> {
    let bytes = 2 * STRIDE;
    let id = heads.heads[a];
    let cut = spill.cuts.first().map_or(u32::MAX, |c| c[a]);
    if id == NONE {
        return CursorState {
            cur: &[],
            id,
            at_end: 0,
            read_end: 0,
            epoch: 0,
            cut,
        };
    }
    let mut epoch = 0u32;
    let mut cur_cut = cut;
    while cur_cut == 0 {
        epoch += 1;
        cur_cut = spill.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[a]);
    }
    let take = C.min(cur_cut as usize);
    let chunk: &'a [u8] = if id < heads.in_out {
        let base = id as usize * bytes;
        &out[base..base + 2 * take]
    } else {
        let base = (id - heads.in_out) as usize * bytes;
        &spill.ovf[base..base + 2 * take]
    };
    CursorState {
        cur: chunk,
        id,
        at_end: take,
        read_end: take as u32,
        epoch,
        cut: cur_cut,
    }
}

/// Cold refill invoked only when `cur` is exhausted (at a chunk or epoch boundary).
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn cursor_refill<'a, const C: usize, const STRIDE: usize>(
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    mut id: u32,
    mut at: usize,
    read: u32,
    mut epoch: u32,
    mut cut: u32,
) -> CursorState<'a> {
    let bytes = 2 * STRIDE;
    while read == cut {
        epoch += 1;
        cut = spill.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[a]);
    }
    if at == C {
        id = spill.next[id as usize];
        at = 0;
    }
    let take = (C - at).min((cut - read) as usize);
    let chunk: &'a [u8] = if id < in_out {
        let base = id as usize * bytes + 2 * at;
        &out[base..base + 2 * take]
    } else {
        let base = (id - in_out) as usize * bytes + 2 * at;
        &spill.ovf[base..base + 2 * take]
    };
    CursorState {
        cur: chunk,
        id,
        at_end: at + take,
        read_end: read + take as u32,
        epoch,
        cut,
    }
}

#[inline(always)]
fn fill_fwd_8(dst: &mut [u32], src: &[u8], hi: u32) {
    let s: &[u8; 16] = src[..16].try_into().unwrap();
    let d: &mut [u32; 8] = (&mut dst[..8]).try_into().unwrap();
    for i in 0..8 {
        d[i] = hi | u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}

#[inline(always)]
fn fill_fwd_4(dst: &mut [u32], src: &[u8], hi: u32) {
    let s: &[u8; 8] = src[..8].try_into().unwrap();
    let d: &mut [u32; 4] = (&mut dst[..4]).try_into().unwrap();
    for i in 0..4 {
        d[i] = hi | u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}

/// Branch-minimized fixed-width `8/4/2/1` overlapping forward filler.
///
/// Eliminates LLVM's multi-tier `>= 32` / `% 32` / `% 8` / scalar-tail branch cascade across the
/// ~79% of Open bands with `span < 32`. Writes are idempotent, so overlapping the final 8-wide or
/// 4-wide vector handles any tail without a scalar loop.
#[inline(always)]
fn fill_fwd_overlap(dst: &mut [u32], src: &[u8], hi: u32) {
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            fill_fwd_8(&mut dst[i..i + 8], &src[2 * i..2 * i + 16], hi);
            i += 8;
        }
        fill_fwd_8(&mut dst[limit..n], &src[2 * limit..2 * n], hi);
    } else if n >= 4 {
        fill_fwd_4(&mut dst[0..4], &src[0..8], hi);
        let tail = n - 4;
        fill_fwd_4(&mut dst[tail..n], &src[2 * tail..2 * n], hi);
    } else if n >= 2 {
        let v0 = hi | u32::from(u16::from_le_bytes([src[0], src[1]]));
        let v1 = hi | u32::from(u16::from_le_bytes([src[2], src[3]]));
        dst[0] = v0;
        dst[1] = v1;
        if n == 3 {
            dst[2] = hi | u32::from(u16::from_le_bytes([src[4], src[5]]));
        }
    } else if n == 1 {
        dst[0] = hi | u32::from(u16::from_le_bytes([src[0], src[1]]));
    }
}

/// 4× unrolled zero-bounds-check XOR scatter for rows guaranteed not to hit `mark`.
///
/// Both `dst_cells` (`edges[dst..dst+len]`) and `ep` (`edges[epoch<<16..][..65536]`) borrow the
/// same `edges` buffer safely via `Cell<u32>`. Indexing `ep[lo as usize]` where `lo: u16` and
/// `ep: &[Cell<u32>; 65536]` proves every index in bounds statically, removing both per-element
/// bounds checks in safe Rust while preserving exact sequential semantics when `u == v`.
#[inline(always)]
fn cell_xor_4x(
    dst_cells: &[Cell<u32>],
    ep: &[Cell<u32>; 65536],
    src: &[u8],
    mut u: u32,
    hi_pack: u32,
) {
    let mut dchunks = dst_cells.chunks_exact(4);
    let mut schunks = src.chunks_exact(8);
    for (dc, sc) in (&mut dchunks).zip(&mut schunks) {
        let w = u64::from_le_bytes([sc[0], sc[1], sc[2], sc[3], sc[4], sc[5], sc[6], sc[7]]);
        let lo0 = (w & 0xFFFF) as u32;
        dc[0].set(dc[0].get() ^ (hi_pack | lo0));
        let e0 = &ep[lo0 as usize];
        e0.set(e0.get() ^ u);
        let lo1 = ((w >> 16) & 0xFFFF) as u32;
        dc[1].set(dc[1].get() ^ (hi_pack | lo1));
        let e1 = &ep[lo1 as usize];
        e1.set(e1.get() ^ (u + 1));
        let lo2 = ((w >> 32) & 0xFFFF) as u32;
        dc[2].set(dc[2].get() ^ (hi_pack | lo2));
        let e2 = &ep[lo2 as usize];
        e2.set(e2.get() ^ (u + 2));
        let lo3 = (w >> 48) as u32;
        dc[3].set(dc[3].get() ^ (hi_pack | lo3));
        let e3 = &ep[lo3 as usize];
        e3.set(e3.get() ^ (u + 3));
        u += 4;
    }
    for (dc, sc) in dchunks
        .remainder()
        .iter()
        .zip(schunks.remainder().chunks_exact(2))
    {
        let lo = u32::from(u16::from_le_bytes([sc[0], sc[1]]));
        dc.set(dc.get() ^ (hi_pack | lo));
        let e = &ep[lo as usize];
        e.set(e.get() ^ u);
        u += 1;
    }
}

/// 4× unrolled XOR scatter for the trailing partial epoch (`m & 0xFFFF != 0` when `edges` has no
/// slack past `m`). Outlined cold so the hot full-epoch loop keeps full register availability.
#[cold]
#[inline(never)]
fn cell_xor_4x_tail(
    dst_cells: &[Cell<u32>],
    ep: &[Cell<u32>],
    src: &[u8],
    mut u: u32,
    hi_pack: u32,
) {
    let mut dchunks = dst_cells.chunks_exact(4);
    let mut schunks = src.chunks_exact(8);
    for (dc, sc) in (&mut dchunks).zip(&mut schunks) {
        let w = u64::from_le_bytes([sc[0], sc[1], sc[2], sc[3], sc[4], sc[5], sc[6], sc[7]]);
        let lo0 = (w & 0xFFFF) as u32;
        let lo1 = ((w >> 16) & 0xFFFF) as u32;
        let lo2 = ((w >> 32) & 0xFFFF) as u32;
        let lo3 = (w >> 48) as u32;
        dc[0].set(dc[0].get() ^ (hi_pack | lo0));
        let e0 = &ep[lo0 as usize];
        e0.set(e0.get() ^ u);
        dc[1].set(dc[1].get() ^ (hi_pack | lo1));
        let e1 = &ep[lo1 as usize];
        e1.set(e1.get() ^ (u + 1));
        dc[2].set(dc[2].get() ^ (hi_pack | lo2));
        let e2 = &ep[lo2 as usize];
        e2.set(e2.get() ^ (u + 2));
        dc[3].set(dc[3].get() ^ (hi_pack | lo3));
        let e3 = &ep[lo3 as usize];
        e3.set(e3.get() ^ (u + 3));
        u += 4;
    }
    for (dc, sc) in dchunks
        .remainder()
        .iter()
        .zip(schunks.remainder().chunks_exact(2))
    {
        let lo = u32::from(u16::from_le_bytes([sc[0], sc[1]]));
        dc.set(dc.get() ^ (hi_pack | lo));
        let e = &ep[lo as usize];
        e.set(e.get() ^ u);
        u += 1;
    }
}

/// Rare-epoch XOR scatter for the single `(mark_byte, mark_epoch)` slice that contains `mark`.
#[cold]
#[inline(never)]
fn cell_xor_mark(
    dst_cells: &[Cell<u32>],
    ep: &[Cell<u32>],
    src: &[u8],
    mut u: u32,
    hi_pack: u32,
    mark_lo: u16,
    predecessor: &mut u32,
) {
    for (dc, sc) in dst_cells.iter().zip(src.chunks_exact(2)) {
        let lo = u16::from_le_bytes([sc[0], sc[1]]);
        if lo == mark_lo {
            *predecessor = u;
        }
        let lo32 = u32::from(lo);
        dc.set(dc.get() ^ (hi_pack | lo32));
        let e = &ep[lo32 as usize];
        e.set(e.get() ^ u);
        u += 1;
    }
}

/// Window of `edges` for the current 65,536-row epoch: `Full` proves every `u16` index in bounds
/// statically; `Tail` handles a block's final partial epoch without allocating any padding.
#[derive(Clone, Copy)]
enum EpochSlice<'e> {
    Full(&'e [Cell<u32>; 65536]),
    Tail(&'e [Cell<u32>]),
}

#[inline(always)]
fn epoch_slice(cells: &[Cell<u32>], ep_off: usize) -> EpochSlice<'_> {
    if ep_off + 65_536 <= cells.len() {
        EpochSlice::Full(cells[ep_off..ep_off + 65_536].try_into().unwrap())
    } else {
        EpochSlice::Tail(&cells[ep_off..])
    }
}

/// A byte's queue read in order for bidirectional XOR wiring, holding a register-resident chunk
/// cursor and the current epoch's window into `edges`.
pub(super) struct XorReaderOf<'a, 'e, const C: usize, const STRIDE: usize = CHUNK> {
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    st: CursorState<'a>,
    cells: &'e [Cell<u32>],
    ep_off: usize,
    ep: EpochSlice<'e>,
    is_mark_byte: bool,
    mark_epoch: u32,
    mark_lo: u16,
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_xor_slow<'a, 'e, const C: usize, const STRIDE: usize>(
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    cells: &'e [Cell<u32>],
    is_mark_byte: bool,
    mark_epoch: u32,
    mark_lo: u16,
    mut st: CursorState<'a>,
    mut ep_off: usize,
    mut ep: EpochSlice<'e>,
    mut dst: usize,
    mut left: usize,
    pack: u32,
    predecessor: &mut u32,
) -> (CursorState<'a>, usize, EpochSlice<'e>) {
    while left > 0 {
        if st.cur.is_empty() {
            st = cursor_refill::<C, STRIDE>(
                out,
                spill,
                in_out,
                a,
                st.id,
                st.at_end,
                st.read_end,
                st.epoch,
                st.cut,
            );
            let new_off = (st.epoch as usize) << 16;
            if new_off != ep_off {
                ep_off = new_off;
                ep = epoch_slice(cells, new_off);
            }
        }
        let take = left.min(st.cur.len() / 2);
        let (src, rest) = st.cur.split_at(take * 2);
        st.cur = rest;
        let hi_pack = pack | (st.epoch << 16);
        let dst_cells = &cells[dst..dst + take];
        if !is_mark_byte || st.epoch != mark_epoch {
            match ep {
                EpochSlice::Full(e) => cell_xor_4x(dst_cells, e, src, dst as u32, hi_pack),
                EpochSlice::Tail(e) => cell_xor_4x_tail(dst_cells, e, src, dst as u32, hi_pack),
            }
        } else {
            let ep_slice: &[Cell<u32>] = match ep {
                EpochSlice::Full(e) => &e[..],
                EpochSlice::Tail(e) => e,
            };
            cell_xor_mark(
                dst_cells,
                ep_slice,
                src,
                dst as u32,
                hi_pack,
                mark_lo,
                predecessor,
            );
        }
        dst += take;
        left -= take;
    }
    (st, ep_off, ep)
}

#[cold]
#[inline(never)]
fn wire_fwd_slow<'a, const C: usize, const STRIDE: usize>(
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    mut st: CursorState<'a>,
    mut dst: &mut [u32],
    pack: u32,
) -> CursorState<'a> {
    while !dst.is_empty() {
        if st.cur.is_empty() {
            st = cursor_refill::<C, STRIDE>(
                out,
                spill,
                in_out,
                a,
                st.id,
                st.at_end,
                st.read_end,
                st.epoch,
                st.cut,
            );
        }
        let take = dst.len().min(st.cur.len() / 2);
        let (src, rest) = st.cur.split_at(take * 2);
        st.cur = rest;
        let (now, drest) = dst.split_at_mut(take);
        fill_fwd_overlap(now, src, pack | (st.epoch << 16));
        dst = drest;
    }
    st
}

impl<'a, 'e, const C: usize, const STRIDE: usize> XorReaderOf<'a, 'e, C, STRIDE> {
    /// Byte `a`'s queue for XOR wiring into `cells` (whose length must be at least `m`).
    #[inline(always)]
    pub(super) fn new(
        out: &'a [u8],
        spill: &'a Spill,
        heads: &Heads,
        a: usize,
        cells: &'e [Cell<u32>],
        mark: u32,
        mark_byte: u8,
    ) -> Self {
        let st = cursor_init::<C, STRIDE>(out, spill, heads, a);
        let ep_off = (st.epoch as usize) << 16;
        let ep = epoch_slice(cells, ep_off);
        XorReaderOf {
            out,
            spill,
            in_out: heads.in_out,
            a,
            st,
            cells,
            ep_off,
            ep,
            is_mark_byte: a == usize::from(mark_byte),
            mark_epoch: mark >> 16,
            mark_lo: (mark & 0xFFFF) as u16,
        }
    }

    /// Each arrow from row `u` to `v` contributes `v` to `u`'s low bits and `u` to `v`'s low bits
    /// by XOR. The high bits of `u` hold its word code. Save the incoming neighbor of `mark` to
    /// start the walk in either direction.
    #[inline(always)]
    pub(super) fn wire_xor(&mut self, dst: usize, left: usize, pack: u32, predecessor: &mut u32) {
        let bytes_need = left * 2;
        if bytes_need <= self.st.cur.len() {
            let (src, rest) = self.st.cur.split_at(bytes_need);
            self.st.cur = rest;
            let hi_pack = pack | (self.st.epoch << 16);
            let dst_cells = &self.cells[dst..dst + left];
            if !self.is_mark_byte || self.st.epoch != self.mark_epoch {
                match self.ep {
                    EpochSlice::Full(ep) => cell_xor_4x(dst_cells, ep, src, dst as u32, hi_pack),
                    EpochSlice::Tail(ep) => {
                        cell_xor_4x_tail(dst_cells, ep, src, dst as u32, hi_pack)
                    }
                }
            } else {
                let ep_slice: &[Cell<u32>] = match self.ep {
                    EpochSlice::Full(ep) => &ep[..],
                    EpochSlice::Tail(ep) => ep,
                };
                cell_xor_mark(
                    dst_cells,
                    ep_slice,
                    src,
                    dst as u32,
                    hi_pack,
                    self.mark_lo,
                    predecessor,
                );
            }
        } else {
            let (st, ep_off, ep) = wire_xor_slow::<C, STRIDE>(
                self.out,
                self.spill,
                self.in_out,
                self.a,
                self.cells,
                self.is_mark_byte,
                self.mark_epoch,
                self.mark_lo,
                self.st,
                self.ep_off,
                self.ep,
                dst,
                left,
                pack,
                predecessor,
            );
            self.st = st;
            self.ep_off = ep_off;
            self.ep = ep;
        }
    }
}

/// A byte's queue read in order for forward wiring, holding a register-resident chunk cursor.
pub(super) struct ReaderOf<'a, const C: usize, const STRIDE: usize = CHUNK> {
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    st: CursorState<'a>,
}

/// Shipped reader (`CHUNK` usable ranks per `2 * STRIDE` byte chunk)
#[cfg(test)]
pub(super) type Reader<'a> = ReaderOf<'a, CHUNK, STRIDE>;

impl<'a, const C: usize, const STRIDE: usize> ReaderOf<'a, C, STRIDE> {
    /// Byte `a`'s queue, from its first rank
    #[inline(always)]
    pub(super) fn new(out: &'a [u8], spill: &'a Spill, heads: &Heads, a: usize) -> Self {
        ReaderOf {
            out,
            spill,
            in_out: heads.in_out,
            a,
            st: cursor_init::<C, STRIDE>(out, spill, heads, a),
        }
    }

    /// The next `dst.len()` ranks, each with `pack` OR'd into the high bits, into `dst`.
    #[inline(always)]
    pub(super) fn wire(&mut self, dst: &mut [u32], pack: u32) {
        let bytes_need = dst.len() * 2;
        if bytes_need <= self.st.cur.len() {
            let (src, rest) = self.st.cur.split_at(bytes_need);
            self.st.cur = rest;
            fill_fwd_overlap(dst, src, pack | (self.st.epoch << 16));
        } else {
            self.st = wire_fwd_slow::<C, STRIDE>(
                self.out,
                self.spill,
                self.in_out,
                self.a,
                self.st,
                dst,
                pack,
            );
        }
    }
}
