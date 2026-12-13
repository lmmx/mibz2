//! Relative-destination 4-lane post-RLE1 segment emitter for OpenCells.
//!
//! Preserves `lanes.rs`'s exact 4-lane MLP inner loop (`Walk::run<K>`) and 4 KiB L1d slabs,
//! while replacing slab permutation, backward tail-shift, separate pre-RLE1 buffer, dense
//! `rle::unrle`, and post-expansion `crc32` with:
//! 1. Universal 5-state RLE1 coalescence prefix on segment entry (`coalesce::Coalescer`),
//! 2. In-walk L1d-hot zero-count fast-path / sparse RLE1 + streaming PCLMULQDQ CRC-32,
//! 3. Exact seam-prefix reconciliation + algebraic GF(2) `crc32_combine` (`crc_combine`),
//! 4. Configurable placement separation:
//!    - `ChunkList` (`S1A`): flat append arena + per-segment `(off, len)` chunk slices (zero copy),
//!    - `PerSegContig` (`S1B`): 16 reusable front-padded per-segment contiguous buffers (<=16 slices),
//!    - `PerSegGather` (`S2`): exact-extent single-pass contiguous gather from the 16 segments.

#![forbid(unsafe_code)]

use super::coalesce::{
    process_clean_slab, process_clean_slab_direct, Coalescer, RleState, SlabStats,
};
use super::crc_combine::{combine_register, CarryFold};
use super::{emit, long_word, repeat, INLINE, LONG};
use crate::{crc, rle, ErrorKind, Kernels};
use std::time::Instant;

pub const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
pub const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
pub const MIN_ROWS: u32 = 256;
/// Front pad reserved in each `PerSegContig` buffer so tiny expanded prefixes (`<= 16` B,
/// 99.99%+ of segments) splice directly in front of the body into ONE contiguous slice.
pub const PREFIX_PAD: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutMode {
    /// S1A: flat append-only arena + chunk slice descriptors (no permute, no gather).
    ChunkList,
    /// S1B: 16 reusable front-padded contiguous relative segment buffers (no gather).
    PerSegContig,
    /// S2: same as PerSegContig, plus single-pass exact-extent contiguous gather into `out`.
    PerSegGather,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RelBlockStats {
    pub slab: SlabStats,
    pub walk_and_inwalk_ns: u64,
    pub seam_and_combine_ns: u64,
    pub gather_ns: u64,
    pub prefix_raw_bytes: u64,
    pub prefix_exp_bytes: u64,
    pub max_prefix_raw: usize,
    pub seam_interactions: u64,
    pub non_coalesced_segs: u64,
    pub delivered_slices: u64,
    pub fallback_used: bool,
    pub logical_postwalk_write_bytes: u64,
    pub logical_postwalk_read_bytes: u64,
}

impl RelBlockStats {
    pub fn add(&mut self, other: &Self) {
        self.slab.slabs_zero_quartet += other.slab.slabs_zero_quartet;
        self.slab.slabs_with_quartet += other.slab.slabs_with_quartet;
        self.slab.slabs_direct_unrle += other.slab.slabs_direct_unrle;
        self.slab.quartets_expanded += other.slab.quartets_expanded;
        self.slab.bytes_zero_fastpath += other.slab.bytes_zero_fastpath;
        self.slab.bytes_sparse_expanded += other.slab.bytes_sparse_expanded;
        self.walk_and_inwalk_ns += other.walk_and_inwalk_ns;
        self.seam_and_combine_ns += other.seam_and_combine_ns;
        self.gather_ns += other.gather_ns;
        self.prefix_raw_bytes += other.prefix_raw_bytes;
        self.prefix_exp_bytes += other.prefix_exp_bytes;
        self.max_prefix_raw = self.max_prefix_raw.max(other.max_prefix_raw);
        self.seam_interactions += other.seam_interactions;
        self.non_coalesced_segs += other.non_coalesced_segs;
        self.delivered_slices += other.delivered_slices;
        self.fallback_used |= other.fallback_used;
        self.logical_postwalk_write_bytes += other.logical_postwalk_write_bytes;
        self.logical_postwalk_read_bytes += other.logical_postwalk_read_bytes;
    }
}

/// A slice descriptor inside a [`RelLoan`].
#[derive(Clone, Copy, Debug)]
pub enum SliceRef {
    /// Slice in `loan.flat_arena[off..off+len]`
    Flat(u32, u32),
    /// Slice in `loan.seg_bufs[seg][off..off+len]`
    Seg(u8, u32, u32),
    /// Slice in `loan.overflow_prefix[off..off+len]`
    Prefix(u32, u32),
    /// Slice in `loan.contiguous[off..off+len]`
    Contig(u32, u32),
}

/// Reusable per-worker output loan carrying a decoded, CRC-verified post-RLE1 block either as
/// ordered relative slices (`S1A`/`S1B`) or as one contiguous buffer (`S2`/fallback).
#[derive(Default)]
pub struct RelLoan {
    pub flat_arena: Vec<u8>,
    pub seg_bufs: Vec<Vec<u8>>,
    pub overflow_prefix: Vec<u8>,
    pub contiguous: Vec<u8>,
    pub slices: Vec<SliceRef>,
    pub total_len: usize,
    pub crc: u32,
}

impl RelLoan {
    pub fn new() -> Self {
        Self {
            flat_arena: Vec::new(),
            seg_bufs: (0..ANCHORS).map(|_| Vec::new()).collect(),
            overflow_prefix: Vec::new(),
            contiguous: Vec::new(),
            slices: Vec::with_capacity(256),
            total_len: 0,
            crc: 0,
        }
    }

    pub fn ensure_seg_bufs(&mut self) {
        if self.seg_bufs.len() < ANCHORS {
            self.seg_bufs.resize_with(ANCHORS, Vec::new);
        }
    }

    pub fn clear_for_block(&mut self) {
        self.flat_arena.clear();
        self.overflow_prefix.clear();
        self.contiguous.clear();
        self.slices.clear();
        self.total_len = 0;
        self.crc = 0;
    }

    /// Clear per-block metadata without clearing `flat_arena`, so `construct_and_record` can reuse
    /// `flat_arena`'s already-initialized length without a per-block 900 KiB `memset(0)`.
    pub fn clear_for_block_keep_flat(&mut self) {
        self.overflow_prefix.clear();
        self.contiguous.clear();
        self.slices.clear();
        self.total_len = 0;
        self.crc = 0;
    }

    /// Total heap capacity retained by this loan (for resident working-set accounting).
    pub fn capacity_bytes(&self) -> usize {
        self.flat_arena.capacity()
            + self.seg_bufs.iter().map(Vec::capacity).sum::<usize>()
            + self.overflow_prefix.capacity()
            + self.contiguous.capacity()
            + self.slices.capacity() * std::mem::size_of::<SliceRef>()
    }

    /// Resolve a `SliceRef` to its byte slice.
    #[inline(always)]
    pub fn slice_bytes(&self, r: SliceRef) -> &[u8] {
        match r {
            SliceRef::Flat(o, l) => &self.flat_arena[o as usize..(o + l) as usize],
            SliceRef::Seg(s, o, l) => &self.seg_bufs[usize::from(s)][o as usize..(o + l) as usize],
            SliceRef::Prefix(o, l) => &self.overflow_prefix[o as usize..(o + l) as usize],
            SliceRef::Contig(o, l) => &self.contiguous[o as usize..(o + l) as usize],
        }
    }

    /// Visit every byte slice of this decoded block in exact output order.
    #[inline]
    pub fn for_each_slice(&self, mut f: impl FnMut(&[u8])) {
        for &r in &self.slices {
            let b = self.slice_bytes(r);
            if !b.is_empty() {
                f(b);
            }
        }
    }

    /// Fold this block using `island-loans-i9`'s exact wrapping u64 LE fold (with byte tail).
    #[inline(never)]
    pub fn fold_into(&self, initial_sum: u64) -> u64 {
        let mut cf = CarryFold::new(initial_sum);
        for &r in &self.slices {
            cf.push(std::hint::black_box(self.slice_bytes(r)));
        }
        cf.finish_block()
    }

    /// Copy all ordered slices into a contiguous `Vec<u8>` (for exact byte-for-byte parity checks).
    pub fn copy_to_vec(&self, dst: &mut Vec<u8>) {
        dst.clear();
        dst.reserve(self.total_len);
        self.for_each_slice(|b| dst.extend_from_slice(b));
    }
}

/// Per-worker scratch for `rel_lanes::walk_rel` (bounded L1d slabs + tiny metadata).
#[derive(Default)]
pub struct RelArena {
    slabs: Vec<Box<[u8; SLAB]>>,
    /// Variable-size reusable lane slabs for `walk_rel_direct<const S: usize>` (at most `LANES`).
    slabs_var: Vec<Box<[u8]>>,
    /// Per-segment chunk list for `LayoutMode::ChunkList`: `(offset, len)` inside `flat_arena`.
    seg_chunks: Vec<Vec<(u32, u32)>>,
    /// Quarantined raw prefix bytes for each segment `0..ANCHORS` (typically 2 bytes each).
    seg_prefix: Vec<Vec<u8>>,
    /// Temporary L1d-hot sparse-expansion scratch (~4–8 KiB).
    exp_scratch: Vec<u8>,
    /// Temporary buffer for expanding a segment's tiny prefix `P_s` at seam reconciliation.
    tmp_prefix_exp: Vec<u8>,
    /// Fallback raw buffer (used only on periodic/corrupt fallback blocks).
    fallback_raw: Vec<u8>,
}

impl RelArena {
    pub fn new() -> Self {
        Self {
            slabs: Vec::with_capacity(LANES),
            slabs_var: Vec::with_capacity(LANES),
            seg_chunks: (0..ANCHORS).map(|_| Vec::with_capacity(32)).collect(),
            seg_prefix: (0..ANCHORS).map(|_| Vec::with_capacity(16)).collect(),
            exp_scratch: Vec::with_capacity(SLAB + 512),
            tmp_prefix_exp: Vec::with_capacity(64),
            fallback_raw: Vec::new(),
        }
    }

    fn reset(&mut self) {
        if self.seg_chunks.len() < ANCHORS {
            self.seg_chunks.resize_with(ANCHORS, Vec::new);
        }
        if self.seg_prefix.len() < ANCHORS {
            self.seg_prefix.resize_with(ANCHORS, Vec::new);
        }
        for c in &mut self.seg_chunks {
            c.clear();
        }
        for p in &mut self.seg_prefix {
            p.clear();
        }
        self.exp_scratch.clear();
        self.tmp_prefix_exp.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB]>) {
        debug_assert!(self.slabs.len() < LANES);
        self.slabs.push(slab);
    }

    fn take_slab_s<const S: usize>(&mut self) -> Box<[u8; S]> {
        while let Some(b) = self.slabs_var.pop() {
            if let Ok(arr) = Box::<[u8; S]>::try_from(b) {
                return arr;
            }
        }
        vec![0u8; S].into_boxed_slice().try_into().unwrap()
    }

    fn return_slab_s<const S: usize>(&mut self, slab: Box<[u8; S]>) {
        debug_assert!(self.slabs_var.len() < LANES);
        let b: Box<[u8]> = slab;
        self.slabs_var.push(b);
    }

    pub fn scratch_capacity_bytes(&self) -> usize {
        self.slabs.len() * SLAB
            + self.slabs_var.iter().map(|v| v.len()).sum::<usize>()
            + self
                .seg_chunks
                .iter()
                .map(|v| v.capacity() * 8)
                .sum::<usize>()
            + self.seg_prefix.iter().map(Vec::capacity).sum::<usize>()
            + self.exp_scratch.capacity()
            + self.tmp_prefix_exp.capacity()
    }
}

pub fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
    carry: u8,
}

struct Walk<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut RelArena,
    loan: &'a mut RelLoan,
    layout: LayoutMode,
    use_fastpath: bool,
    kernels: Kernels,
    n: usize,
    total_raw_emitted: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    coalescers: [Coalescer; ANCHORS],
    seg_crc: [u32; ANCHORS],
    seg_body_len: [usize; ANCHORS],
    seg_raw_len: [usize; ANCHORS],
    seg_tail_state: [RleState; ANCHORS],
    stats: RelBlockStats,
    next: usize,
    bad: bool,
}

impl Walk<'_> {
    #[cold]
    #[inline(never)]
    fn flush_slab_inner(&mut self, lane: &mut Lane, off: usize, is_final: bool) -> bool {
        let seg = usize::from(lane.seg);
        let new_raw = off.saturating_sub(usize::from(lane.carry));
        self.seg_raw_len[seg] += new_raw;
        self.total_raw_emitted += new_raw;
        if self.total_raw_emitted > self.n {
            self.bad = true;
            lane.off = 0;
            lane.carry = 0;
            return false;
        }
        if off == 0 {
            return true;
        }
        let raw_slice = &lane.slab[..off];

        // 1. If this segment has not yet coalesced (seg > 0, first slab or pathological all-`a`),
        //    feed bytes into its universal 5-state coalescer.
        let body_start = if !self.coalescers[seg].coalesced {
            match self.coalescers[seg].feed(raw_slice) {
                Some(t) => {
                    self.arena.seg_prefix[seg].extend_from_slice(&raw_slice[..t]);
                    t
                }
                None => {
                    self.arena.seg_prefix[seg].extend_from_slice(raw_slice);
                    lane.off = 0;
                    lane.carry = 0;
                    return true;
                }
            }
        } else {
            0
        };

        let body_raw = &raw_slice[body_start..];
        if body_raw.is_empty() {
            lane.off = 0;
            lane.carry = 0;
            return true;
        }

        let mut carry = [0u8; 4];
        let crc_ref = &mut self.seg_crc[seg];
        let body_len_ref = &mut self.seg_body_len[seg];
        let layout = self.layout;
        let loan = &mut *self.loan;
        let seg_chunks = &mut self.arena.seg_chunks[seg];
        let exp_scratch = &mut self.arena.exp_scratch;
        let slab_stats = &mut self.stats.slab;
        let mut written_bytes = 0u64;

        let (carry_len, tail_st) = process_clean_slab(
            body_raw,
            exp_scratch,
            crc_ref,
            &mut carry,
            is_final,
            self.use_fastpath,
            self.kernels,
            slab_stats,
            |out_bytes| {
                let len = out_bytes.len();
                *body_len_ref += len;
                written_bytes += len as u64;
                match layout {
                    LayoutMode::ChunkList => {
                        let start = loan.flat_arena.len() as u32;
                        loan.flat_arena.extend_from_slice(out_bytes);
                        seg_chunks.push((start, len as u32));
                    }
                    LayoutMode::PerSegContig | LayoutMode::PerSegGather => {
                        loan.seg_bufs[seg].extend_from_slice(out_bytes);
                    }
                }
            },
        );
        self.stats.logical_postwalk_write_bytes += written_bytes;

        if is_final {
            self.seg_tail_state[seg] = tail_st;
            lane.off = 0;
            lane.carry = 0;
        } else {
            lane.slab[..carry_len].copy_from_slice(&carry[..carry_len]);
            lane.off = carry_len as u16;
            lane.carry = carry_len as u8;
        }
        true
    }

    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        let off = usize::from(lane.off);
        self.flush_slab_inner(lane, off, false)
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
            lane.carry = 0;
            self.next += 1;
            let seg = usize::from(lane.seg);
            if matches!(
                self.layout,
                LayoutMode::PerSegContig | LayoutMode::PerSegGather
            ) {
                let buf = &mut self.loan.seg_bufs[seg];
                buf.clear();
                buf.resize(PREFIX_PAD, 0);
            }
            let edge = self.edges[self.anchors[seg] as usize] & !TAG;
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
        self.flush_slab_inner(lane, off, true);
        true
    }

    /// Exact 4-lane MLP inner loop matching `src/open/lanes.rs::Walk::run<K>` instruction-for-instruction.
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

/// Fallback when a block is periodic (`cycle_raw_len < n`) or edges were corrupt/unsuitable:
/// runs Open's scalar `emit` + `repeat` + `rle::unrle` + `crc32` into `loan.contiguous`.
#[cold]
#[allow(clippy::too_many_arguments)]
fn fallback_decode(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    kernels: Kernels,
    arena: &mut RelArena,
    loan: &mut RelLoan,
    stats: &mut RelBlockStats,
) -> Result<(), ErrorKind> {
    stats.fallback_used = true;
    arena.fallback_raw.clear();
    emit(
        edges,
        extra,
        spelling,
        inline,
        lens,
        n,
        mark,
        bits,
        &mut arena.fallback_raw,
    );
    repeat(n, &mut arena.fallback_raw);
    loan.clear_for_block();
    rle::unrle(&arena.fallback_raw, &mut loan.contiguous, kernels)?;
    loan.total_len = loan.contiguous.len();
    loan.crc = crc::crc32(&loan.contiguous, kernels);
    loan.slices
        .push(SliceRef::Contig(0, loan.contiguous.len() as u32));
    stats.delivered_slices = 1;
    Ok(())
}

/// Execute relative-destination 4-lane post-RLE1 segment emission + algebraic CRC combine.
#[allow(clippy::too_many_arguments)]
pub fn walk_rel(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    layout: LayoutMode,
    use_fastpath: bool,
    kernels: Kernels,
    arena: &mut RelArena,
    loan: &mut RelLoan,
    record_timing: bool,
) -> Result<RelBlockStats, ErrorKind> {
    let t_walk = if record_timing {
        Some(Instant::now())
    } else {
        None
    };

    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    arena.reset();
    loan.ensure_seg_bufs();
    loan.clear_for_block();
    if layout == LayoutMode::ChunkList && loan.flat_arena.capacity() < n {
        loan.flat_arena.reserve(n);
    }

    let coalescers: [Coalescer; ANCHORS] = std::array::from_fn(|s| {
        if s == 0 {
            Coalescer::clean()
        } else {
            Coalescer::new()
        }
    });

    let mut w = Walk {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        loan,
        layout,
        use_fastpath,
        kernels,
        n,
        total_raw_emitted: 0,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        coalescers,
        seg_crc: [0u32; ANCHORS],
        seg_body_len: [0usize; ANCHORS],
        seg_raw_len: [0usize; ANCHORS],
        seg_tail_state: [RleState::CLEAN; ANCHORS],
        stats: RelBlockStats::default(),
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
            carry: 0,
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

    let (bad, ends, coalescers, seg_crc, seg_body_len, seg_raw_len, seg_tail_state, mut stats) = (
        w.bad,
        w.ends,
        w.coalescers,
        w.seg_crc,
        w.seg_body_len,
        w.seg_raw_len,
        w.seg_tail_state,
        w.stats,
    );
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    if let Some(t0) = t_walk {
        stats.walk_and_inwalk_ns = t0.elapsed().as_nanos() as u64;
    }

    let t_seam = if record_timing {
        Some(Instant::now())
    } else {
        None
    };

    if bad {
        fallback_decode(
            edges,
            &[],
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            kernels,
            arena,
            loan,
            &mut stats,
        )?;
        if let Some(t0) = t_seam {
            stats.seam_and_combine_ns = t0.elapsed().as_nanos() as u64;
        }
        return Ok(stats);
    }

    // Trace the marked row's cycle of segments from segment 0.
    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    let mut cycle_raw = 0usize;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        cycle_raw += seg_raw_len[seg];
        if ends[seg] == mark {
            break;
        }
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }

    // Periodic multi-cycle block (`cycle_raw < n`) or corrupt cycle (`cycle_raw != n`): exact fallback.
    if cycle_raw != n {
        fallback_decode(
            edges,
            &[],
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            kernels,
            arena,
            loan,
            &mut stats,
        )?;
        if let Some(t0) = t_seam {
            stats.seam_and_combine_ns = t0.elapsed().as_nanos() as u64;
        }
        return Ok(stats);
    }

    // Reconcile seams in cycle order + combine CRCs via algebraic GF(2) shift-combine.
    let mut state = RleState::CLEAN;
    let mut crc_acc = !0u32;
    let mut total_len = 0usize;

    for &s_u8 in &cycle_segs[..num_cycle] {
        let s = usize::from(s_u8);
        let pref = &arena.seg_prefix[s];
        let body_len = seg_body_len[s];
        let coalesced = coalescers[s].coalesced;

        if !pref.is_empty() {
            stats.prefix_raw_bytes += pref.len() as u64;
            stats.max_prefix_raw = stats.max_prefix_raw.max(pref.len());
            if state.run == 4 || (state.run > 0 && state.prev == pref[0]) {
                stats.seam_interactions += 1;
            }
            arena.tmp_prefix_exp.clear();
            let after_pref = state.expand_slice(pref, &mut arena.tmp_prefix_exp);
            let e_len = arena.tmp_prefix_exp.len();
            stats.prefix_exp_bytes += e_len as u64;
            if e_len > 0 {
                let e_crc = crc::update_with(0, &arena.tmp_prefix_exp, kernels);
                crc_acc = combine_register(crc_acc, e_crc, e_len);
                total_len += e_len;
            }
            if !coalesced {
                // Segment never coalesced (e.g., adversarial all-`a`): entire segment was in `pref`.
                debug_assert_eq!(body_len, 0);
                stats.non_coalesced_segs += 1;
                if e_len > 0 {
                    let off = loan.overflow_prefix.len() as u32;
                    loan.overflow_prefix
                        .extend_from_slice(&arena.tmp_prefix_exp);
                    loan.slices.push(SliceRef::Prefix(off, e_len as u32));
                }
                state = after_pref;
                continue;
            }

            // Coalesced: `body` started in provably clean state!
            match layout {
                LayoutMode::ChunkList => {
                    if e_len > 0 {
                        let off = loan.overflow_prefix.len() as u32;
                        loan.overflow_prefix
                            .extend_from_slice(&arena.tmp_prefix_exp);
                        loan.slices.push(SliceRef::Prefix(off, e_len as u32));
                    }
                    if body_len > 0 {
                        crc_acc = combine_register(crc_acc, seg_crc[s], body_len);
                        total_len += body_len;
                        for &(co, cl) in &arena.seg_chunks[s] {
                            loan.slices.push(SliceRef::Flat(co, cl));
                        }
                        state = seg_tail_state[s];
                    } else {
                        state = after_pref;
                    }
                }
                LayoutMode::PerSegContig | LayoutMode::PerSegGather => {
                    if body_len > 0 {
                        crc_acc = combine_register(crc_acc, seg_crc[s], body_len);
                        total_len += body_len;
                        if e_len <= PREFIX_PAD {
                            let start = PREFIX_PAD - e_len;
                            if e_len > 0 {
                                loan.seg_bufs[s][start..PREFIX_PAD]
                                    .copy_from_slice(&arena.tmp_prefix_exp);
                            }
                            let full_len = e_len + body_len;
                            loan.slices
                                .push(SliceRef::Seg(s_u8, start as u32, full_len as u32));
                        } else {
                            let off = loan.overflow_prefix.len() as u32;
                            loan.overflow_prefix
                                .extend_from_slice(&arena.tmp_prefix_exp);
                            loan.slices.push(SliceRef::Prefix(off, e_len as u32));
                            loan.slices.push(SliceRef::Seg(
                                s_u8,
                                PREFIX_PAD as u32,
                                body_len as u32,
                            ));
                        }
                        state = seg_tail_state[s];
                    } else {
                        if e_len > 0 {
                            let off = loan.overflow_prefix.len() as u32;
                            loan.overflow_prefix
                                .extend_from_slice(&arena.tmp_prefix_exp);
                            loan.slices.push(SliceRef::Prefix(off, e_len as u32));
                        }
                        state = after_pref;
                    }
                }
            }
        } else {
            // Segment 0 (or empty prefix): no prefix bytes, only body.
            if body_len > 0 {
                crc_acc = combine_register(crc_acc, seg_crc[s], body_len);
                total_len += body_len;
                match layout {
                    LayoutMode::ChunkList => {
                        for &(co, cl) in &arena.seg_chunks[s] {
                            loan.slices.push(SliceRef::Flat(co, cl));
                        }
                    }
                    LayoutMode::PerSegContig | LayoutMode::PerSegGather => {
                        loan.slices
                            .push(SliceRef::Seg(s_u8, PREFIX_PAD as u32, body_len as u32));
                    }
                }
                state = seg_tail_state[s];
            }
        }
    }

    // Block EOF malformed-RLE1 check (identical to libbzip2 / mibz2::rle::unrle).
    state.finish_block()?;

    loan.total_len = total_len;
    loan.crc = !crc_acc;
    stats.delivered_slices = loan.slices.len() as u64;

    if let Some(t0) = t_seam {
        stats.seam_and_combine_ns = t0.elapsed().as_nanos() as u64;
    }

    // Optional S2 exact-extent single-pass contiguous gather: exact `total_len` is ALREADY known
    // and `loan.crc` is ALREADY verified before allocating/copying into `loan.contiguous`!
    if layout == LayoutMode::PerSegGather {
        let t_g = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        loan.contiguous.clear();
        if loan.contiguous.capacity() < total_len {
            loan.contiguous.reserve_exact(total_len);
        }
        // Copy each ordered slice linearly once into `loan.contiguous`.
        for idx in 0..loan.slices.len() {
            let r = loan.slices[idx];
            match r {
                SliceRef::Seg(s, o, l) => {
                    let src = &loan.seg_bufs[usize::from(s)][o as usize..(o + l) as usize];
                    loan.contiguous.extend_from_slice(src);
                }
                SliceRef::Prefix(o, l) => {
                    let src = &loan.overflow_prefix[o as usize..(o + l) as usize];
                    loan.contiguous.extend_from_slice(src);
                }
                SliceRef::Flat(o, l) => {
                    let src = &loan.flat_arena[o as usize..(o + l) as usize];
                    loan.contiguous.extend_from_slice(src);
                }
                SliceRef::Contig(_, _) => {}
            }
        }
        debug_assert_eq!(loan.contiguous.len(), total_len);
        loan.slices.clear();
        loan.slices.push(SliceRef::Contig(0, total_len as u32));
        stats.delivered_slices = 1;
        stats.logical_postwalk_read_bytes += total_len as u64;
        stats.logical_postwalk_write_bytes += total_len as u64;
        if let Some(t0) = t_g {
            stats.gather_ns = t0.elapsed().as_nanos() as u64;
        }
    }

    Ok(stats)
}

struct LaneS<const S: usize> {
    slab: Box<[u8; S]>,
    j: u32,
    off: u16,
    seg: u8,
    carry: u8,
}

struct WalkDirect<'a, const S: usize> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut RelArena,
    loan: &'a mut RelLoan,
    kernels: Kernels,
    n: usize,
    total_raw_emitted: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    coalescers: [Coalescer; ANCHORS],
    seg_crc: [u32; ANCHORS],
    seg_body_len: [usize; ANCHORS],
    seg_raw_len: [usize; ANCHORS],
    seg_tail_state: [RleState; ANCHORS],
    stats: RelBlockStats,
    next: usize,
    bad: bool,
}

impl<const S: usize> WalkDirect<'_, S> {
    #[cold]
    #[inline(never)]
    fn flush_slab_inner(&mut self, lane: &mut LaneS<S>, off: usize, is_final: bool) -> bool {
        let seg = usize::from(lane.seg);
        let new_raw = off.saturating_sub(usize::from(lane.carry));
        self.seg_raw_len[seg] += new_raw;
        self.total_raw_emitted += new_raw;
        if self.total_raw_emitted > self.n {
            self.bad = true;
            lane.off = 0;
            lane.carry = 0;
            return false;
        }
        if off == 0 {
            return true;
        }
        let raw_slice = &lane.slab[..off];

        let body_start = if !self.coalescers[seg].coalesced {
            match self.coalescers[seg].feed(raw_slice) {
                Some(t) => {
                    self.arena.seg_prefix[seg].extend_from_slice(&raw_slice[..t]);
                    t
                }
                None => {
                    self.arena.seg_prefix[seg].extend_from_slice(raw_slice);
                    lane.off = 0;
                    lane.carry = 0;
                    return true;
                }
            }
        } else {
            0
        };

        let body_raw = &raw_slice[body_start..];
        if body_raw.is_empty() {
            lane.off = 0;
            lane.carry = 0;
            return true;
        }

        let mut carry = [0u8; 4];
        let start = self.loan.flat_arena.len() as u32;
        let (written, carry_len, tail_st) = process_clean_slab_direct(
            body_raw,
            &mut self.loan.flat_arena,
            &mut self.arena.exp_scratch,
            &mut self.seg_crc[seg],
            &mut carry,
            is_final,
            self.kernels,
            &mut self.stats.slab,
        );
        if written > 0 {
            self.seg_body_len[seg] += written;
            self.stats.logical_postwalk_write_bytes += written as u64;
            let chunks = &mut self.arena.seg_chunks[seg];
            if let Some(last) = chunks.last_mut() {
                if last.0 + last.1 == start {
                    last.1 += written as u32;
                } else {
                    chunks.push((start, written as u32));
                }
            } else {
                chunks.push((start, written as u32));
            }
        }

        if is_final {
            self.seg_tail_state[seg] = tail_st;
            lane.off = 0;
            lane.carry = 0;
        } else {
            lane.slab[..carry_len].copy_from_slice(&carry[..carry_len]);
            lane.off = carry_len as u16;
            lane.carry = carry_len as u8;
        }
        true
    }

    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut LaneS<S>) -> bool {
        let off = usize::from(lane.off);
        self.flush_slab_inner(lane, off, false)
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut LaneS<S>, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o <= S - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut LaneS<S>, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(S.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == S && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    fn start(&mut self, lane: &mut LaneS<S>) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            lane.carry = 0;
            self.next += 1;
            let seg = usize::from(lane.seg);
            let edge = self.edges[self.anchors[seg] as usize] & !TAG;
            self.word(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut LaneS<S>) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        self.flush_slab_inner(lane, off, true);
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [LaneS<S>]) -> bool {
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
                if len != LONG && o <= S - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= S - o {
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

/// Rescue arm (`S1C_*`): single-pass direct AVX2 `rle::unrle` into `loan.flat_arena` via the
/// 4-byte clean-cut lemma, const-generic coarse slab `S`, adjacent-chunk merging, and optional
/// exact-extent single-pass contiguous gather (`gather == true`).
#[allow(clippy::too_many_arguments)]
pub fn walk_rel_direct<const S: usize>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    gather: bool,
    kernels: Kernels,
    arena: &mut RelArena,
    loan: &mut RelLoan,
    record_timing: bool,
) -> Result<RelBlockStats, ErrorKind> {
    let t_walk = if record_timing {
        Some(Instant::now())
    } else {
        None
    };

    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    arena.reset();
    loan.clear_for_block();
    let need_cap = n + S + 512;
    if loan.flat_arena.capacity() < need_cap {
        loan.flat_arena.reserve(need_cap);
    }

    let coalescers: [Coalescer; ANCHORS] = std::array::from_fn(|s| {
        if s == 0 {
            Coalescer::clean()
        } else {
            Coalescer::new()
        }
    });

    let mut w = WalkDirect::<S> {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        loan,
        kernels,
        n,
        total_raw_emitted: 0,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        coalescers,
        seg_crc: [0u32; ANCHORS],
        seg_body_len: [0usize; ANCHORS],
        seg_raw_len: [0usize; ANCHORS],
        seg_tail_state: [RleState::CLEAN; ANCHORS],
        stats: RelBlockStats::default(),
        next: 0,
        bad: false,
    };

    let mut lanes: Vec<LaneS<S>> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w.arena.take_slab_s::<S>();
        let mut lane = LaneS {
            slab,
            j: 0,
            off: 0,
            seg: 0,
            carry: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab_s(lane.slab);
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
                w.arena.return_slab_s(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab_s(lane.slab);
    }

    let (bad, ends, coalescers, seg_crc, seg_body_len, seg_raw_len, seg_tail_state, mut stats) = (
        w.bad,
        w.ends,
        w.coalescers,
        w.seg_crc,
        w.seg_body_len,
        w.seg_raw_len,
        w.seg_tail_state,
        w.stats,
    );
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    if let Some(t0) = t_walk {
        stats.walk_and_inwalk_ns = t0.elapsed().as_nanos() as u64;
    }

    let t_seam = if record_timing {
        Some(Instant::now())
    } else {
        None
    };

    if bad {
        fallback_decode(
            edges,
            &[],
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            kernels,
            arena,
            loan,
            &mut stats,
        )?;
        if let Some(t0) = t_seam {
            stats.seam_and_combine_ns = t0.elapsed().as_nanos() as u64;
        }
        return Ok(stats);
    }

    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    let mut cycle_raw = 0usize;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        cycle_raw += seg_raw_len[seg];
        if ends[seg] == mark {
            break;
        }
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }

    if cycle_raw != n {
        fallback_decode(
            edges,
            &[],
            spelling,
            inline,
            lens,
            n,
            mark,
            bits,
            kernels,
            arena,
            loan,
            &mut stats,
        )?;
        if let Some(t0) = t_seam {
            stats.seam_and_combine_ns = t0.elapsed().as_nanos() as u64;
        }
        return Ok(stats);
    }

    let mut state = RleState::CLEAN;
    let mut crc_acc = !0u32;
    let mut total_len = 0usize;

    for &s_u8 in &cycle_segs[..num_cycle] {
        let s = usize::from(s_u8);
        let pref = &arena.seg_prefix[s];
        let body_len = seg_body_len[s];
        let coalesced = coalescers[s].coalesced;

        if !pref.is_empty() {
            stats.prefix_raw_bytes += pref.len() as u64;
            stats.max_prefix_raw = stats.max_prefix_raw.max(pref.len());
            if state.run == 4 || (state.run > 0 && state.prev == pref[0]) {
                stats.seam_interactions += 1;
            }
            arena.tmp_prefix_exp.clear();
            let after_pref = state.expand_slice(pref, &mut arena.tmp_prefix_exp);
            let e_len = arena.tmp_prefix_exp.len();
            stats.prefix_exp_bytes += e_len as u64;
            if e_len > 0 {
                let e_crc = crc::update_with(0, &arena.tmp_prefix_exp, kernels);
                crc_acc = combine_register(crc_acc, e_crc, e_len);
                total_len += e_len;
                let off = loan.overflow_prefix.len() as u32;
                loan.overflow_prefix
                    .extend_from_slice(&arena.tmp_prefix_exp);
                loan.slices.push(SliceRef::Prefix(off, e_len as u32));
            }
            if !coalesced {
                debug_assert_eq!(body_len, 0);
                stats.non_coalesced_segs += 1;
                state = after_pref;
                continue;
            }
            if body_len > 0 {
                crc_acc = combine_register(crc_acc, seg_crc[s], body_len);
                total_len += body_len;
                for &(co, cl) in &arena.seg_chunks[s] {
                    loan.slices.push(SliceRef::Flat(co, cl));
                }
                state = seg_tail_state[s];
            } else {
                state = after_pref;
            }
        } else if body_len > 0 {
            crc_acc = combine_register(crc_acc, seg_crc[s], body_len);
            total_len += body_len;
            for &(co, cl) in &arena.seg_chunks[s] {
                loan.slices.push(SliceRef::Flat(co, cl));
            }
            state = seg_tail_state[s];
        }
    }

    state.finish_block()?;

    loan.total_len = total_len;
    loan.crc = !crc_acc;
    stats.delivered_slices = loan.slices.len() as u64;

    if let Some(t0) = t_seam {
        stats.seam_and_combine_ns = t0.elapsed().as_nanos() as u64;
    }

    if gather {
        let t_g = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        loan.contiguous.clear();
        if loan.contiguous.capacity() < total_len {
            loan.contiguous.reserve_exact(total_len);
        }
        for idx in 0..loan.slices.len() {
            let r = loan.slices[idx];
            match r {
                SliceRef::Flat(o, l) => {
                    let src = &loan.flat_arena[o as usize..(o + l) as usize];
                    loan.contiguous.extend_from_slice(src);
                }
                SliceRef::Prefix(o, l) => {
                    let src = &loan.overflow_prefix[o as usize..(o + l) as usize];
                    loan.contiguous.extend_from_slice(src);
                }
                SliceRef::Seg(s, o, l) => {
                    let src = &loan.seg_bufs[usize::from(s)][o as usize..(o + l) as usize];
                    loan.contiguous.extend_from_slice(src);
                }
                SliceRef::Contig(_, _) => {}
            }
        }
        debug_assert_eq!(loan.contiguous.len(), total_len);
        loan.slices.clear();
        loan.slices.push(SliceRef::Contig(0, total_len as u32));
        stats.delivered_slices = 1;
        stats.logical_postwalk_read_bytes += total_len as u64;
        stats.logical_postwalk_write_bytes += total_len as u64;
        if let Some(t0) = t_g {
            stats.gather_ns = t0.elapsed().as_nanos() as u64;
        }
    }

    Ok(stats)
}
