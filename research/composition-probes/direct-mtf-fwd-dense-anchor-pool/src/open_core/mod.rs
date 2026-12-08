#![forbid(unsafe_code)]
//! Unified `#![forbid(unsafe_code)]` Open-block core combining:
//! - Guard-clean Forward `Slot4 OutQ16` with lazy persistent `WorkerHot` backing (`0 B` per-block
//!   `memset`, `0` cold-slot `out` touches in parallel pools) and `SlotOut` ablation mode;
//! - Exact `O(pos)` in-place **Zero-Replay `OutQ16 -> L` Linear Merge** (`reconstruct_ll_inplace`);
//! - Zero-heap `OverlaidAos6` endpoint induction;
//! - `#2391` dense-anchor `CO-L1RC` (`A=32, K=12, InlLong / Dual2Inl`, `0 B` `bwt_out`, `0 B`
//!   `lanes` arena);
//! - Diagnostic repaired Backward `OpenLF` (`open_lf_diag`) with `InlLong` spelling;
//! - `invert_runs_bwt_only` for the separable `mibz2::parallel::StreamDecoder::new_lazy_as` adapter.

#[allow(
    dead_code,
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::manual_is_multiple_of
)]
pub mod cycle_tape;
#[allow(
    dead_code,
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::manual_is_multiple_of
)]
pub mod cycle_tape_lf;
#[allow(dead_code)]
pub mod endpoint_overlay;
#[allow(dead_code)]
pub mod open_lf_diag;
#[allow(
    dead_code,
    clippy::chunks_exact_to_as_chunks,
    clippy::manual_is_multiple_of
)]
mod outq;

pub use cycle_tape::{CycleWalkMode, SpellMode};
pub use endpoint_overlay::{long_word, INLINE, LONG};
pub use open_lf_diag::{DirectLfPass, OpenLfDiagKernel};

use cycle_tape::{walk_cycle_rle_crc, TapeArena};
use endpoint_overlay::{arena_words_aos6, induced_aos6_overlay, Band, EndpointScratch};
use mibz2::runs::Runs;
use mibz2::{crc, rle, ErrorKind, Kernels};

pub const LIMIT: u32 = 16;
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
pub const DENSE_M_16: u32 = 256_000;
pub const DENSE_STRIPS: usize = 16_384;

/// Default worker-private `OutQ16` backing size (`272 * 2048 = 557,056 B`), covering `274k`
/// retained rows (`> DENSE_M_16 = 256k`) with zero overflow chunks and ZERO per-block `memset`.
const WORKER_HOT_OUTQ_BYTES: usize = 272 * 2 * outq::FOLD_STRIDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutQBacking {
    /// Worker-private persistent L2-hot `outq_buf` (initialized once lazily, never re-zeroed;
    /// `0` cold-slot `out` touches in Pass 1).
    WorkerHot,
    /// Historical `#2391`/`#2392` backing inside caller's `out` buffer (ablation control).
    SlotOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    #[inline]
    pub fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M_16.min((n as u64 * 27 / 100) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

#[inline]
pub fn open_cap(cap127_recs: usize, n: usize, p: u32) -> Option<Cap> {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        None
    } else if cap127_recs * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        Some(Cap::NONE)
    } else if cap127_recs * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(Cap::dense(n))
    } else {
        None
    }
}

/// Exact point-of-no-return chimeric bailout predicate (zero false demotions on non-stationary
/// BWT `L` prefixes!): returns true ONLY when it is mathematically impossible for the completed
/// block (of length `<= max_len`) to pass `open_cap`.
#[inline(always)]
pub fn mathematically_impossible_open(
    cap127_recs: usize,
    m: u32,
    ns: usize,
    max_len: usize,
) -> bool {
    // 1. Even if `n == max_len`, `r/n >= 0.21` is guaranteed -> always refused.
    if cap127_recs * OPEN_BAND.1 >= max_len * OPEN_BAND.0 {
        return true;
    }
    // 2. Even if `n == max_len`, `r/n >= 0.10` is guaranteed -> cannot take `Cap::NONE`, so
    //    must obey `Cap::dense(max_len)` (`m <= 256_000`, `ns <= 16_384`).
    if cap127_recs * OPEN_OUTRIGHT.1 >= max_len * OPEN_OUTRIGHT.0
        && (m > DENSE_M_16 || ns > DENSE_STRIPS)
    {
        return true;
    }
    false
}

#[inline(always)]
pub(super) fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

/// Scalar fallback emission used only by `cycle_tape` when `fits()` is false (tiny or wide blocks).
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn emit(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.reserve(n);
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    let mut j = mark as usize;
    while out.len() < n {
        let e = edges[j];
        let (code, next) = if wide {
            (extra[j] as usize, e as usize)
        } else {
            ((e >> bits) as usize, (e & mask) as usize)
        };
        let l = lens[code];
        let word: &[u8] = if l != LONG {
            &inline[code][..usize::from(l)]
        } else {
            long_word(&inline[code], spelling)
        };
        let take = word.len().min(n - out.len());
        out.extend_from_slice(&word[..take]);
        j = next;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OpenHeapBreakdown {
    pub edges_bytes: usize,
    pub tape_bytes: usize,
    pub outq_bytes: usize,
    pub endpoint_aux_bytes: usize,
    pub words_bytes: usize,
    pub walk_arena_bytes: usize,
    pub bwt_out_bytes: usize,
}

impl OpenHeapBreakdown {
    pub fn total_bytes(&self) -> usize {
        self.edges_bytes
            + self.tape_bytes
            + self.outq_bytes
            + self.endpoint_aux_bytes
            + self.words_bytes
            + self.walk_arena_bytes
            + self.bwt_out_bytes
    }

    pub fn max_with(&mut self, o: Self) {
        self.edges_bytes = self.edges_bytes.max(o.edges_bytes);
        self.tape_bytes = self.tape_bytes.max(o.tape_bytes);
        self.outq_bytes = self.outq_bytes.max(o.outq_bytes);
        self.endpoint_aux_bytes = self.endpoint_aux_bytes.max(o.endpoint_aux_bytes);
        self.words_bytes = self.words_bytes.max(o.words_bytes);
        self.walk_arena_bytes = self.walk_arena_bytes.max(o.walk_arena_bytes);
        self.bwt_out_bytes = self.bwt_out_bytes.max(o.bwt_out_bytes);
    }
}

pub struct FwdStreamParts<'a> {
    pub(crate) out: &'a mut [u8],
    spill: &'a mut outq::Spill,
    pub(crate) edges: &'a mut Vec<u32>,
}

pub struct FwdStreamDone {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub ns: usize,
    pub pos: u32,
    heads: outq::Heads,
    pub over: bool,
}

pub struct FwdStreamPass<'a> {
    edges: &'a mut Vec<u32>,
    queues: outq::QueuesOf<'a, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>,
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub ns: usize,
    pub pos: u32,
    p: u32,
    cap_strips: usize,
    pending_c: u8,
    pending_w: u32,
}

impl<'a> FwdStreamPass<'a> {
    pub fn new(parts: FwdStreamParts<'a>, p: u32, cap_m: u32, cap_strips: usize) -> Self {
        Self {
            edges: parts.edges,
            queues: outq::QueuesOf::new(parts.out, parts.spill, cap_m),
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            ns: 0,
            pos: 0,
            p,
            cap_strips,
            pending_c: 0,
            pending_w: 0,
        }
    }

    #[cold]
    #[inline(never)]
    fn push_thick_strip(&mut self, c: u8, x: u32, w: u32) {
        let a = usize::from(c);
        if self.ns < self.cap_strips {
            let at = 3 * self.ns;
            if self.edges.len() < at + 3 {
                OpenLfDiagKernel::grow_edges(self.edges, at, self.cap_strips);
            }
            self.edges[at] = x;
            self.edges[at + 1] = self.thin[a] + self.thick_rows[a];
            self.edges[at + 2] = (w << 8) | u32::from(c);
        }
        self.ns += 1;
        self.thick[a] += 1;
        self.thick_rows[a] += w;
    }

    #[cold]
    #[inline(never)]
    fn push_thick_marked(&mut self, c: u8, pos: u32, w: u32) {
        let p = self.p;
        let end = pos + w;
        if pos < p {
            self.push_thick_strip(c, pos, p - pos);
        }
        let a = usize::from(c);
        self.mark = self.m;
        self.queues
            .push_thin_fast::<false>(a, self.m, 1, &self.thin);
        self.thin[a] += 1;
        self.m += 1;
        if p + 1 < end {
            self.push_thick_strip(c, p + 1, end - p - 1);
        }
    }

    #[inline(always)]
    fn flush_pending(&mut self) {
        if self.pending_w != 0 {
            let (c, w) = (self.pending_c, self.pending_w);
            self.pending_w = 0;
            self.push_run_direct(c, w);
        }
    }

    #[inline(always)]
    pub fn push_run_direct(&mut self, c: u8, w: u32) {
        let pos = self.pos;
        let p = self.p;
        if w <= LIMIT {
            if p.wrapping_sub(pos) < w {
                self.mark = self.m + (p - pos);
            }
            let a = usize::from(c);
            self.queues
                .push_thin_fast::<false>(a, self.m, w, &self.thin);
            self.thin[a] += w;
            self.m += w;
        } else if p.wrapping_sub(pos) >= w {
            self.push_thick_strip(c, pos, w);
        } else {
            self.push_thick_marked(c, pos, w);
        }
        self.pos = pos + w;
    }

    #[inline(always)]
    pub fn push_thin_direct_hot<const NO_EPOCH: bool>(&mut self, c: u8, w: u32) {
        debug_assert!((1..=LIMIT).contains(&w));
        let pos = self.pos;
        if self.p.wrapping_sub(pos) < w {
            self.mark = self.m + (self.p - pos);
        }
        let a = usize::from(c);
        self.queues
            .push_thin_fast::<NO_EPOCH>(a, self.m, w, &self.thin);
        self.thin[a] += w;
        self.m += w;
        self.pos = pos + w;
    }

    /// Register-dedicated L1d-batched `OutQ16` ingestion from `V2MaximalSink`'s packed
    /// `(c << 24) | w` runs, hoisting BOTH `NO_EPOCH` and `NO_MARK` per batch (`#![forbid(unsafe_code)]`).
    #[inline(always)]
    pub fn push_batch_fast(&mut self, runs: &[u32], injective: bool) {
        if runs.is_empty() {
            return;
        }
        if injective {
            if self.pending_w != 0 {
                self.flush_pending();
            }
            let no_epoch = (self.m & 0xFFFF) + (runs.len() as u32) * LIMIT < (1 << 16);
            let no_mark = self.p < self.pos;
            match (no_mark, no_epoch) {
                (true, true) => self.push_batch_nm_ne(runs),
                (true, false) => self.push_batch_nm_ep(runs),
                (false, true) => self.push_batch_mk_ne(runs),
                (false, false) => self.push_batch_mk_ep(runs),
            }
        } else {
            self.push_batch_merging(runs);
        }
    }

    #[inline(never)]
    fn push_batch_nm_ne(&mut self, runs: &[u32]) {
        self.push_batch_inner::<true, true>(runs);
    }

    #[cold]
    #[inline(never)]
    fn push_batch_nm_ep(&mut self, runs: &[u32]) {
        self.push_batch_inner::<true, false>(runs);
    }

    #[inline(never)]
    fn push_batch_mk_ne(&mut self, runs: &[u32]) {
        self.push_batch_inner::<false, true>(runs);
    }

    #[cold]
    #[inline(never)]
    fn push_batch_mk_ep(&mut self, runs: &[u32]) {
        self.push_batch_inner::<false, false>(runs);
    }

    #[inline(always)]
    fn push_batch_inner<const NO_MARK: bool, const NO_EPOCH: bool>(&mut self, runs: &[u32]) {
        let mut cur = self.pos;
        let mut m = self.m;
        let p = self.p;
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let w = packed & 0x00FF_FFFF;
            if w <= LIMIT {
                let a = usize::from(c);
                if !NO_MARK && p.wrapping_sub(cur) < w {
                    self.mark = m + (p - cur);
                }
                self.queues.push_thin_fast::<NO_EPOCH>(a, m, w, &self.thin);
                self.thin[a] += w;
                m += w;
            } else if NO_MARK || p.wrapping_sub(cur) >= w {
                self.push_thick_strip(c, cur, w);
            } else {
                self.m = m;
                self.push_thick_marked(c, cur, w);
                m = self.m;
            }
            cur += w;
        }
        self.m = m;
        self.pos = cur;
    }

    #[cold]
    #[inline(never)]
    fn push_batch_merging(&mut self, runs: &[u32]) {
        let mut pc = self.pending_c;
        let mut pw = self.pending_w;
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let w = packed & 0x00FF_FFFF;
            if c == pc && pw != 0 {
                pw += w;
            } else {
                if pw != 0 {
                    self.push_run_direct(pc, pw);
                }
                pc = c;
                pw = w;
            }
        }
        self.pending_c = pc;
        self.pending_w = pw;
    }

    #[inline]
    pub fn finish(mut self) -> FwdStreamDone {
        if self.pending_w != 0 {
            self.flush_pending();
        }
        let heads = self.queues.heads();
        let over = self.queues.over();
        FwdStreamDone {
            thick_rows: self.thick_rows,
            thin: self.thin,
            thick: self.thick,
            m: self.m,
            mark: self.mark,
            ns: self.ns,
            pos: self.pos,
            heads,
            over,
        }
    }

    /// Exact `O(pos)` in-place **Zero-Replay `OutQ16 -> L` Linear Merge** invoked on mid-block
    /// chimeric bailout (`#![forbid(unsafe_code)]`, `0 B` extra heap, `0` Huffman replays).
    #[cold]
    #[inline(never)]
    pub fn reconstruct_ll_and_finish(mut self, ll: &mut Vec<u8>, counts: &mut [u32; 256]) {
        if self.pending_w != 0 {
            self.flush_pending();
        }
        debug_assert!(!self.queues.over());
        let pos = self.pos as usize;
        let m = self.m as usize;
        let ns = self.ns;
        for (a, slot) in counts.iter_mut().enumerate() {
            *slot = self.thin[a] + self.thick_rows[a];
        }
        ll.clear();
        if ll.capacity() < pos {
            ll.reserve(pos - ll.capacity());
        }
        ll.resize(pos, 0);
        if m == 0 {
            let mut cur = 0usize;
            for ti in 0..ns {
                let packed = self.edges[3 * ti + 2];
                let c = (packed & 0xFF) as u8;
                let w = (packed >> 8) as usize;
                ll[cur..cur + w].fill(c);
                cur += w;
            }
            debug_assert_eq!(cur, pos);
            return;
        }
        let tail_start = pos - m;
        self.queues
            .drain_to_slice(&self.thin, &mut ll[tail_start..pos]);
        if ns == 0 {
            debug_assert_eq!(tail_start, 0);
            return;
        }
        let mut write = 0usize;
        let mut ri = tail_start;
        let mut ti = 0usize;
        while write < pos {
            if ti < ns && self.edges[3 * ti] as usize == write {
                let packed = self.edges[3 * ti + 2];
                let c = (packed & 0xFF) as u8;
                let w = (packed >> 8) as usize;
                ll[write..write + w].fill(c);
                write += w;
                ti += 1;
            } else {
                let stop = if ti < ns {
                    self.edges[3 * ti] as usize
                } else {
                    pos
                };
                let take = stop - write;
                if write != ri {
                    ll.copy_within(ri..ri + take, write);
                }
                write += take;
                ri += take;
            }
        }
        debug_assert_eq!(write, pos);
        debug_assert_eq!(ri, pos);
    }
}

/// Reusable Forward `Slot4 OutQ16` + `OverlaidAos6` + `#2391` dense-anchor `CO-L1RC` kernel.
#[derive(Default)]
pub struct OpenFwdKernel {
    endpoint: EndpointScratch,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    spill: outq::Spill,
    /// Persistent L2-hot worker-private `OutQ16` backing (allocated once lazily on first Open
    /// block, never re-zeroed across blocks -> `0` per-block `memset`, `0` cold-slot scatter).
    outq_buf: Vec<u8>,
    arena: TapeArena,
}

impl OpenFwdKernel {
    pub fn heap_breakdown(&self, bwt_out_cap: usize) -> OpenHeapBreakdown {
        OpenHeapBreakdown {
            edges_bytes: self.edges.capacity() * 4 + self.extra.capacity() * 4,
            tape_bytes: self.arena.tape_bytes(),
            outq_bytes: self.spill.scratch_bytes() + self.outq_buf.capacity(),
            endpoint_aux_bytes: self.endpoint.scratch_bytes()
                + self.bands.capacity() * std::mem::size_of::<Band>(),
            words_bytes: self.spelling.capacity()
                + self.inline16.capacity() * INLINE
                + self.lens.capacity(),
            walk_arena_bytes: self.arena.scratch_bytes(),
            bwt_out_bytes: bwt_out_cap,
        }
    }

    /// Lazily prepare `OutQ16` backing (`WorkerHot`: zero per-block `memset` after block 0;
    /// `SlotOut`: historical backing in caller's `out` buffer).
    #[inline]
    pub fn stream_parts<'a>(
        &'a mut self,
        backing: OutQBacking,
        slot_out: &'a mut Vec<u8>,
        bound_n: usize,
    ) -> FwdStreamParts<'a> {
        self.stream_parts_lazy(backing, slot_out, bound_n, WORKER_HOT_OUTQ_BYTES)
    }

    /// Lazily prepare `OutQ16` backing capped to `hint_bytes` (so tiny 1-chunk blocks like
    /// `onebyte` allocate only `4 KiB`, and `ColumnDirect` blocks never call this at all).
    #[inline]
    pub fn stream_parts_lazy<'a>(
        &'a mut self,
        backing: OutQBacking,
        slot_out: &'a mut Vec<u8>,
        bound_n: usize,
        hint_bytes: usize,
    ) -> FwdStreamParts<'a> {
        let slice: &'a mut [u8] = match backing {
            OutQBacking::WorkerHot => {
                // Grow lazily once to cover dense Open blocks (<= 274k retained rows = 544 KiB).
                // Never cleared between blocks -> ZERO per-block `memset`!
                let want = WORKER_HOT_OUTQ_BYTES
                    .min(hint_bytes)
                    .min((bound_n + INLINE).max(4096))
                    .max(4096);
                if self.outq_buf.len() < want {
                    self.outq_buf.resize(want, 0);
                }
                self.outq_buf.as_mut_slice()
            }
            OutQBacking::SlotOut => {
                let want = bound_n + INLINE;
                if slot_out.len() < want {
                    slot_out.resize(want, 0);
                }
                slot_out.as_mut_slice()
            }
        };
        FwdStreamParts {
            out: slice,
            spill: &mut self.spill,
            edges: &mut self.edges,
        }
    }

    /// Exact `O(pos)` in-place **Zero-Replay `OutQ16 -> L` Linear Merge** (`#![forbid(unsafe_code)]`,
    /// `0 B` extra heap, `0` Huffman replays).
    ///
    /// Reconstructs `ll[0..done.pos]` and `counts[0..256]` directly from `(done, edges[..3*ns],
    /// outq_backing, spill)` so chimeric dense blocks bail out to `ColumnDirect` (`LazyCells`)
    /// with ZERO Huffman re-decode!
    #[cold]
    #[inline(never)]
    pub fn reconstruct_ll_inplace(
        &self,
        done: &FwdStreamDone,
        backing: OutQBacking,
        slot_out: &[u8],
        ll: &mut Vec<u8>,
        counts: &mut [u32; 256],
    ) {
        debug_assert!(
            !done.over,
            "OutQ16 must not have dropped entries before reconstruct"
        );
        let pos = done.pos as usize;
        let m = done.m as usize;
        let ns = done.ns;
        debug_assert!(m <= pos);

        for (a, slot) in counts.iter_mut().enumerate() {
            *slot = done.thin[a] + done.thick_rows[a];
        }

        ll.clear();
        if ll.capacity() < pos {
            ll.reserve(pos - ll.capacity());
        }
        ll.resize(pos, 0);

        if m == 0 {
            // Pure thick strips: fill directly in one pass.
            let mut cur = 0usize;
            for ti in 0..ns {
                let x = self.edges[3 * ti] as usize;
                let packed = self.edges[3 * ti + 2];
                let c = (packed & 0xFF) as u8;
                let w = (packed >> 8) as usize;
                debug_assert_eq!(x, cur);
                ll[cur..cur + w].fill(c);
                cur += w;
            }
            debug_assert_eq!(cur, pos);
            return;
        }

        // Step 1: Drain all 256 OutQ16 byte queues into `ll[pos - m .. pos]` in exact rank order.
        let outq_slice: &[u8] = match backing {
            OutQBacking::WorkerHot => &self.outq_buf,
            OutQBacking::SlotOut => slot_out,
        };
        let tail_start = pos - m;
        outq::drain_all_to_slice::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
            outq_slice,
            &self.spill,
            &done.heads,
            &done.thin,
            &mut ll[tail_start..pos],
        );

        if ns == 0 {
            // No thick strips -> `tail_start == 0`, `ll[0..pos]` is already complete!
            debug_assert_eq!(tail_start, 0);
            return;
        }

        // Step 2: Exact forward linear merge of thick strips `edges[..3*ns]` (strictly increasing
        // `x`) and thin bytes `ll[ri..pos]` directly into `ll[0..pos]`.
        // Invariant: `write <= ri` at every step because `ri - write` equals the sum of remaining
        // thick strip widths (`>= 0`).
        let mut write = 0usize;
        let mut ri = tail_start;
        let mut ti = 0usize;
        while write < pos {
            if ti < ns && self.edges[3 * ti] as usize == write {
                let packed = self.edges[3 * ti + 2];
                let c = (packed & 0xFF) as u8;
                let w = (packed >> 8) as usize;
                ll[write..write + w].fill(c);
                write += w;
                ti += 1;
            } else {
                let stop = if ti < ns {
                    self.edges[3 * ti] as usize
                } else {
                    pos
                };
                let take = stop - write;
                debug_assert!(write <= ri && ri + take <= pos);
                if write != ri {
                    ll.copy_within(ri..ri + take, write);
                }
                write += take;
                ri += take;
            }
        }
        debug_assert_eq!(write, pos);
        debug_assert_eq!(ri, pos);
        debug_assert_eq!(ti, ns);
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn finish_stream_rle_crc(
        &mut self,
        done: &FwdStreamDone,
        backing: OutQBacking,
        n: usize,
        p: u32,
        cap127_recs: usize,
        mode: CycleWalkMode,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p) else {
            return Ok(None);
        };
        if done.over || done.m > cap.m || done.ns > cap.strips || done.m == 0 {
            return Ok(None);
        }
        let (bits, wide) = self.wire_forward(done, backing, n as u32, out);
        let m = done.m;
        let crc = if cycle_tape::fits(wide, self.lens.len(), m, bits) {
            walk_cycle_rle_crc(
                mode,
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                done.mark,
                bits,
                &mut self.arena,
                out,
                kernels,
            )?
        } else {
            let mut bwt = Vec::with_capacity(n);
            emit(
                &self.edges[..m as usize],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                done.mark,
                bits,
                &mut bwt,
            );
            out.clear();
            rle::unrle(&bwt, out, kernels)?;
            crc::crc32(out, kernels)
        };
        Ok(Some(crc))
    }

    /// Separable `InverseBwt::invert_runs` implementation for `StreamDecoder::new_lazy_as`
    /// (`P1_ship_v2kernel`): builds Open from `mibz2::runs::Runs` and emits raw BWT bytes into
    /// `out` using `#2391`'s `A=32, K=12` dense-anchor chase + `InlLong`/`Dual2Inl` spelling.
    pub fn invert_runs_bwt_only(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        mode: CycleWalkMode,
        out: &mut Vec<u8>,
    ) -> bool {
        let recs = r.records();
        let Some(cap) = open_cap(recs.len(), n, p) else {
            return false;
        };
        let cap_strips = cap.strips.min(n / 17 + 2);
        let done = {
            let parts = self.stream_parts(OutQBacking::WorkerHot, out, n);
            let mut pass = FwdStreamPass::new(parts, p, cap.m.min(n as u32), cap_strips);
            let mut i = 0usize;
            while i < recs.len() {
                let rec = recs[i];
                let c = (rec >> 8) as u8;
                let mut w = u32::from(rec & 0xFF);
                i += 1;
                while i < recs.len() && (recs[i] >> 8) as u8 == c {
                    w += u32::from(recs[i] & 0xFF);
                    i += 1;
                }
                pass.push_run_direct(c, w);
                if pass.m > cap.m || pass.ns > cap.strips {
                    return false;
                }
            }
            if pass.pos as usize != n {
                return false;
            }
            pass.finish()
        };
        if done.over || done.m == 0 || done.m > cap.m || done.ns > cap.strips {
            return false;
        }
        let (bits, wide) = self.wire_forward(&done, OutQBacking::WorkerHot, n as u32, out);
        let m = done.m;
        if cycle_tape::fits(wide, self.lens.len(), m, bits) {
            // Use `cycle_tape`'s Phase A chase + direct-to-`out` BWT spelling!
            self.spell_bwt_only(mode, m, n, done.mark, bits, out);
        } else {
            emit(
                &self.edges[..m as usize],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                done.mark,
                bits,
                out,
            );
        }
        true
    }

    fn wire_forward(
        &mut self,
        done: &FwdStreamDone,
        backing: OutQBacking,
        n: u32,
        slot_out: &[u8],
    ) -> (u32, bool) {
        let m = done.m;
        let ns = done.ns;
        let all = std::array::from_fn(|a| done.thin[a] + done.thick_rows[a]);
        debug_assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(done.thick);

        let need = arena_words_aos6(ns, m as usize + 8);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }

        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }

        self.bands.clear();
        self.spelling.clear();
        let cursors = induced_aos6_overlay::<false>(
            &mut self.endpoint,
            &mut self.edges,
            &mut self.bands,
            &mut self.spelling,
            &mut self.inline16,
            &mut self.lens,
            ns,
            n,
            m,
            &done.thin,
        );

        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize + 8 {
            self.edges.resize(m as usize + 8, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        let outq_slice: &[u8] = match backing {
            OutQBacking::WorkerHot => &self.outq_buf,
            OutQBacking::SlotOut => slot_out,
        };
        let edges_m = &mut self.edges[..m as usize];
        for (a, &cursor0) in cursors.iter().enumerate() {
            let count = done.thin[a];
            if count == 0 {
                continue;
            }
            let mut ci = cursor0;
            let mut reader = outq::ReaderOf::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>::new(
                outq_slice,
                &self.spill,
                &done.heads,
                a,
            );
            let mut rem = count;
            while rem > 0 {
                let b = self.bands[ci];
                let bstart = if ci == 0 { 0 } else { self.bands[ci - 1].end() };
                let blen = b.end() - bstart;
                let dst = b.dst() as usize;
                let code = b.code();
                let take = rem.min(blen) as usize;
                if !wide {
                    let pack = code << bits;
                    reader.wire(&mut edges_m[dst..dst + take], pack);
                } else {
                    reader.wire(&mut edges_m[dst..dst + take], 0);
                    self.extra[dst..dst + take].fill(code);
                }
                rem -= take as u32;
                ci += 1;
            }
        }
        (bits, wide)
    }

    fn spell_bwt_only(
        &mut self,
        mode: CycleWalkMode,
        m: u32,
        n: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        cycle_tape::walk_cycle_bwt_only(
            mode,
            &mut self.edges[..m as usize],
            &self.spelling,
            &self.inline16,
            &self.lens,
            n,
            mark,
            bits,
            &mut self.arena,
            out,
        );
    }
}
