//! Whole-output research arm for the compact-symbol pool. Each block is
//! inverted once. The planner determines its exact size, then the pool peels
//! its destination off the unassigned tail with `split_at_mut`. No output
//! page locks, materialised expanded blocks, or copies out of a ring.
//!
//! The scanner can return false candidates. Every speculative worker must
//! finish successfully and the walk must account for exactly every candidate,
//! stream marker, level, block CRC and combined CRC. Otherwise the caller
//! discards this destination and uses the production decoder.

use super::{header_level, read48, PAGE};
#[cfg(not(feature = "direct-owner-affine"))]
use super::WINDOW_PER_WORKER;
use crate::bits::Bits;
use crate::block::{self, CompactItem, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC};
use crate::bwt::{InverseBwt, OpenCells};
use crate::pooled::{find_blocks, last_probe};
use crate::rle::{self, Run};
use crate::{crc, mtf, runs, Error, Kernels, Scratch};
use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Condvar, Mutex};

/// Use the ten physical cores of the target at most, including the
/// calling thread. Doubling pool workers on SMT lost in #3296.
const MAX_WORKERS: usize = 10;
/// Bound the speculative metadata even for hostile dense false magics.
const MAX_BLOCKS: usize = 16_384;
/// Only the research arm estimates space. A caller with storage supplies its
/// actual bound. The estimate is a capacity limit, never an output length.
pub(crate) const MAX_OUTPUT: usize = 1 << 30;
/// `MAX_OUTPUT`, for benchmarks
#[doc(hidden)]
pub const MAX_OUTPUT_BYTES: usize = MAX_OUTPUT;
/// Budget one production assembly piece per block. The format's 900,000
/// rows limit the inverted input to RLE1, not the number of output bytes.
const PER_BLOCK: usize = 1 << 20;

/// Same disjoint probe intervals as `pooled::block_magics`. Check the
/// metadata limit every 64 KiB even inside an adversarial stripe, before a
/// list proportional to the entire input can be built. Include the caller.
fn candidates(data: &[u8], workers: usize) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    let width = last.div_ceil(workers).div_ceil(4).max(1) * 4;
    let scan = |i: usize| {
        let mut v = Vec::new();
        let mut start = i * width;
        let stop = (start + width).min(last);
        while start < stop {
            let end = (start + (64 << 10)).min(stop);
            find_blocks(data, start, end, &mut v);
            if v.len() > MAX_BLOCKS {
                return None;
            }
            start = end;
        }
        Some(v)
    };
    #[cfg(feature = "direct-scaling-stats")]
    record_scope_wave();
    std::thread::scope(|scope| {
        let mut parts = Vec::new();
        for i in 1..workers {
            parts.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || scan(i))
                    .ok()?,
            );
        }
        let mut bits = scan(0)?;
        for h in parts {
            let part = h.join().ok()??;
            if bits.len() + part.len() > MAX_BLOCKS {
                return None;
            }
            bits.extend(part);
        }
        Some(bits)
    })
}

#[derive(Default)]
struct Buffer {
    #[cfg(feature = "out-scratch-flat")]
    program: Option<Box<crate::open::Program>>,
    pre: Vec<u8>,
    runs: Vec<Run>,
    settled_crc: Option<u32>,
}

#[derive(Clone, Copy)]
struct Plan {
    end: u64,
    level: u32,
    len: usize,
    crc: u32,
}

#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
    /// what `front-ranks` writes. Here and not in `Scratch`, whose layout every other route shares.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    ranks: runs::ranks::Ranks,
}

/// Match the 64 MiB limit in stream::Scanner even for a Huffman table
/// padded with no-op steps. Include the byte containing the first bit.
/// A conservative refusal near the boundary defers to the stream decoder.
fn item_window(data: &[u8], bit: u64) -> &[u8] {
    let until = (bit / 8) as usize + (64 << 20);
    &data[..until.min(data.len())]
}

impl Decoder {
    /// The compact pool's scan and inversion, followed by #2835's RLE1 plan (or directly
    /// settled into `buf.pre` with its verified CRC when `invert_and_unrle_runs` succeeds).
    /// The column path transfers its scratch allocation to the same buffer.
    fn plan(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
    ) -> Option<Plan> {
        let mut br = Bits::at(item_window(data, bit), bit);
        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
            &mut br,
            level,
            mem::take(&mut self.syms),
            &mut self.scan,
        )
        .ok()?
        else {
            return None;
        };
        if br.overran() {
            return None;
        }
        let s = &mut self.scratch;
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = buf.program.as_mut() {
            prog.reset();
        }
        let ptr = b.orig_ptr;
        buf.settled_crc = None;
        let len = if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
            if b.max_len >= 65_536 {
                if let Some(n) = runs::ranks::try_front(&b, &mut self.ranks, &mut s.rle, k, false) {
                    if n >= 65_536 {
                        let program = buf.program.get_or_insert_with(Box::default);
                        if let Some(len) = s.inverse.try_program_ranks(
                            &self.ranks,
                            n,
                            &mut s.rle,
                            &mut buf.pre,
                            program,
                            k,
                        ) {
                            self.syms = b.syms;
                            return Some(Plan {
                                end: br.bit_pos(),
                                level,
                                len,
                                crc: b.crc,
                            });
                        }
                    }
                }
            }
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
                let program = buf.program.get_or_insert_with(Box::default);
                if let Some(len) =
                    s.inverse
                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)
                {
                    self.syms = b.syms;
                    return Some(Plan {
                        end: br.bit_pos(),
                        level,
                        len,
                        crc: b.crc,
                    });
                }
            }
            buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            match s
                .inverse
                .invert_and_unrle_runs(&s.runs, n, ptr, &mut buf.pre, &mut buf.runs, k)
            {
                crate::bwt::RunsInvertResult::FinishedCrc(crc) => {
                    if crc != b.crc {
                        return None;
                    }
                    buf.settled_crc = Some(crc);
                    buf.runs.clear();
                    buf.pre.len()
                }
                crate::bwt::RunsInvertResult::Inverted => {
                    if buf.pre.len() != n {
                        return None;
                    }
                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?
                }
                crate::bwt::RunsInvertResult::NotHandled => {
                    if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k)
                        || buf.pre.len() != n
                    {
                        return None;
                    }
                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?
                }
            }
        } else {
            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {
                mem::swap(&mut buf.pre, &mut s.ll);
            } else {
                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);
            }
            if buf.pre.len() != n {
                return None;
            }
            rle::plan(&buf.pre, &mut buf.runs, k).ok()?
        };
        self.syms = b.syms;
        Some(Plan {
            end: br.bit_pos(),
            level,
            len,
            crc: b.crc,
        })
    }
}

/// The width at which `Buffer::finish` writes a piece of at most as many bytes
const SHORT: usize = 32;

#[cfg(feature = "direct-scaling-stats")]
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy)]
pub struct ScalingStats {
    pub p2f_total: u64,
    pub p2f_diff: u64,
    pub f2p_total: u64,
    pub f2p_diff: u64,
    pub fast_path: u64,
    pub owner_hits: u64,
    pub steals: u64,
    pub peak_pending: usize,
    pub peak_pending_heavy: usize,
    pub peak_free: usize,
    pub peak_live_buffers: usize,
    pub peak_pending_cap_bytes: usize,
    pub sum_p2f_diff_cap_bytes: u64,
    pub notify_calls: u64,
    pub notify_skipped: u64,
    pub mutex_locks: u64,
    pub waits: u64,
    pub scope_waves: u64,
}

#[cfg(feature = "direct-scaling-stats")]
static STATS_LOCK: Mutex<ScalingStats> = Mutex::new(ScalingStats {
    p2f_total: 0,
    p2f_diff: 0,
    f2p_total: 0,
    f2p_diff: 0,
    fast_path: 0,
    owner_hits: 0,
    steals: 0,
    peak_pending: 0,
    peak_pending_heavy: 0,
    peak_free: 0,
    peak_live_buffers: 0,
    peak_pending_cap_bytes: 0,
    sum_p2f_diff_cap_bytes: 0,
    notify_calls: 0,
    notify_skipped: 0,
    mutex_locks: 0,
    waits: 0,
    scope_waves: 0,
});

#[cfg(feature = "direct-scaling-stats")]
#[doc(hidden)]
pub fn reset_scaling_stats() {
    *STATS_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = ScalingStats::default();
}

#[cfg(feature = "direct-scaling-stats")]
#[doc(hidden)]
pub fn take_scaling_stats() -> ScalingStats {
    let mut g = STATS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    mem::take(&mut *g)
}

#[cfg(feature = "direct-scaling-stats")]
fn record_scope_wave() {
    STATS_LOCK.lock().unwrap_or_else(|e| e.into_inner()).scope_waves += 1;
}

impl Buffer {
    #[cfg(feature = "direct-scaling-stats")]
    fn cap_bytes(&self) -> usize {
        self.pre.capacity()
            + self.runs.capacity() * mem::size_of::<Run>()
    }

    #[allow(dead_code)]
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        self.finish_with_hint(dst, k, false)
    }

    fn finish_with_hint(&self, dst: &mut [u8], k: Kernels, _flush_dead: bool) -> Option<u32> {
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                return prog.finish_with_hint(&self.pre, dst, k, _flush_dead);
            }
        }
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        // We own the complete range. No ring boundary can interrupt
        // a run or require resuming a partial literal in the next piece.
        // Source text has some 20,000 runs a block, nearly all pieces short:
        // those are written at a fixed width, while that stays inside `dst`.
        // The next piece, or the rest below, writes over what was too much.
        let (mut src, mut end, mut at) = (0, 0, 0);
        let mut sum = !0;
        for &(offset, byte, extra) in &self.runs {
            let from = offset as usize;
            let literal = self.pre.get(src..from)?;
            if !literal.is_empty() {
                let stop = end + literal.len();
                match (
                    self.pre.get(src..src + SHORT),
                    dst.get_mut(end..end + SHORT),
                ) {
                    (Some(piece), Some(to)) if literal.len() <= SHORT => to.copy_from_slice(piece),
                    _ => dst.get_mut(end..stop)?.copy_from_slice(literal),
                }
                end = stop;
            }
            let stop = end + 4 + extra as usize;
            match dst.get_mut(end..end + SHORT) {
                Some(to) if stop - end <= SHORT => to.fill(byte),
                _ => dst.get_mut(end..stop)?.fill(byte),
            }
            end = stop;
            src = from + 5;
            // CRC only complete tiles, up to the latest written byte.
            if end - at >= PAGE {
                let tiled = end / PAGE * PAGE;
                sum = crc::update_with(sum, &dst[at..tiled], k);
                at = tiled;
            }
        }
        let rest = self.pre.get(src..)?;
        if dst.len() - end != rest.len() {
            return None;
        }
        dst[end..].copy_from_slice(rest);
        Some(!crc::update_with(sum, &dst[at..], k))
    }
}

enum Work<'a> {
    Plan(usize, Buffer),
    Finish(Buffer, &'a mut [u8], u32),
}

struct State<'a> {
    /// Candidate i is planned at most once, and exactly once on success.
    next: usize,
    /// Every earlier candidate has a unique, gapless destination from the
    /// start of the output. The finish jobs may run in any order.
    front: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<Buffer>>,
    free: Vec<Buffer>,
    failed: bool,
    /// Whole length required by the next unassigned block. Zero while running.
    need: usize,
    #[cfg(feature = "direct-same-worker-sticky")]
    waiters: usize,
    #[cfg(feature = "direct-owner-affine")]
    owners: Vec<usize>,
    #[cfg(feature = "direct-owner-affine")]
    pending_count: usize,
    #[cfg(feature = "direct-owner-affine")]
    pending_heavy: usize,
    #[cfg(feature = "direct-scaling-stats")]
    plan_worker: Vec<usize>,
    #[cfg(feature = "direct-scaling-stats")]
    buf_worker: Vec<usize>,
    #[cfg(feature = "direct-scaling-stats")]
    live_buffers: usize,
    #[cfg(feature = "direct-scaling-stats")]
    pending_now: usize,
    #[cfg(feature = "direct-scaling-stats")]
    pending_heavy_now: usize,
    #[cfg(feature = "direct-scaling-stats")]
    pending_cap_bytes: usize,
    #[cfg(feature = "direct-scaling-stats")]
    stats: ScalingStats,
}

struct Pool<'a> {
    state: Mutex<State<'a>>,
    moved: Condvar,
    window: usize,
    #[cfg(feature = "direct-owner-affine")]
    soft_cap: usize,
    #[cfg(feature = "direct-owner-affine")]
    heavy_window: usize,
    #[cfg(any(feature = "direct-owner-affine", feature = "direct-scaling-stats"))]
    heavy: Vec<bool>,
    #[cfg(feature = "post-crc-clflushopt")]
    flush_dead: bool,
}

/// Intrinsic pre-`Plan` classifier for heavy (Open-sized) blocks: compressed span >= 4 KiB.
#[cfg(any(feature = "direct-owner-affine", feature = "direct-scaling-stats"))]
fn heavy_flags(data: &[u8], bits: &[u64]) -> Vec<bool> {
    let eof = (data.len() as u64).saturating_mul(8);
    bits.iter()
        .enumerate()
        .map(|(i, &start)| {
            let end = bits.get(i + 1).copied().unwrap_or(eof);
            end.saturating_sub(start) >= (4 << 10) * 8
        })
        .collect()
}

/// Minimum estimated total output before `post-crc-clflushopt` hints dead tiles out of L3.
/// Below 32 MiB the output may stay useful in L3 for the caller.
#[cfg(feature = "post-crc-clflushopt")]
pub(super) const FLUSH_FROM_BYTES: usize = 32 << 20;

impl<'a> Pool<'a> {
    fn cancel(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.failed = true;
        self.notify_progress(&mut st);
    }

    #[inline]
    fn notify_progress(&self, st: &mut State<'a>) {
        #[cfg(feature = "direct-same-worker-sticky")]
        {
            if st.waiters > 0 {
                #[cfg(feature = "direct-scaling-stats")]
                {
                    st.stats.notify_calls += 1;
                }
                self.moved.notify_all();
            } else {
                #[cfg(feature = "direct-scaling-stats")]
                {
                    st.stats.notify_skipped += 1;
                }
            }
        }
        #[cfg(not(feature = "direct-same-worker-sticky"))]
        {
            let _ = st;
            #[cfg(feature = "direct-scaling-stats")]
            {
                st.stats.notify_calls += 1;
            }
            self.moved.notify_all();
        }
    }

    #[inline]
    fn can_admit(&self, st: &State<'a>, idx: usize) -> bool {
        if idx >= st.pending.len() || idx - st.front >= self.window {
            return false;
        }
        #[cfg(feature = "direct-owner-affine")]
        if self.heavy[idx] && st.pending_heavy >= self.heavy_window {
            return false;
        }
        true
    }

    fn take_front_finish(&self, st: &mut State<'a>, _worker_id: usize) -> Option<Work<'a>> {
        let i = st.front;
        let plan = st.plans[i].expect("buffer accompanies its plan");
        if plan.len > st.tail.len() {
            st.need = plan.len;
            self.notify_progress(st);
            return None;
        }
        let buf = st.pending[i].take().unwrap();
        #[cfg(feature = "direct-owner-affine")]
        {
            st.pending_count -= 1;
            if self.heavy[i] {
                st.pending_heavy -= 1;
            }
            #[cfg(feature = "direct-scaling-stats")]
            if st.owners[i] == _worker_id {
                st.stats.owner_hits += 1;
            } else {
                st.stats.steals += 1;
            }
            st.owners[i] = usize::MAX;
        }
        #[cfg(feature = "direct-scaling-stats")]
        {
            st.pending_now -= 1;
            if self.heavy[i] {
                st.pending_heavy_now -= 1;
            }
            let cap = buf.cap_bytes();
            st.pending_cap_bytes = st.pending_cap_bytes.saturating_sub(cap);
            st.stats.p2f_total += 1;
            if st.plan_worker[i] != _worker_id {
                st.stats.p2f_diff += 1;
                st.stats.sum_p2f_diff_cap_bytes += cap as u64;
            }
        }
        let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
        st.tail = tail;
        st.front += 1;
        self.notify_progress(st);
        Some(Work::Finish(buf, dst, plan.crc))
    }

    fn pop_plan(&self, st: &mut State<'a>, _worker_id: usize, local_buf: &mut Option<Buffer>) -> Work<'a> {
        let n = st.next;
        st.next += 1;
        #[cfg(feature = "direct-same-worker-sticky")]
        let buf = if let Some(b) = local_buf.take() {
            #[cfg(feature = "direct-scaling-stats")]
            {
                st.stats.f2p_total += 1;
            }
            b
        } else if let Some(b) = st.free.pop() {
            #[cfg(feature = "direct-scaling-stats")]
            {
                let lw = st.buf_worker.pop().unwrap_or(_worker_id);
                st.stats.f2p_total += 1;
                if lw != _worker_id {
                    st.stats.f2p_diff += 1;
                }
            }
            b
        } else {
            #[cfg(feature = "direct-scaling-stats")]
            {
                st.live_buffers += 1;
                st.stats.peak_live_buffers = st.stats.peak_live_buffers.max(st.live_buffers);
            }
            Buffer::default()
        };
        #[cfg(not(feature = "direct-same-worker-sticky"))]
        let buf = {
            let _ = local_buf;
            if let Some(b) = st.free.pop() {
                #[cfg(feature = "direct-scaling-stats")]
                {
                    let lw = st.buf_worker.pop().unwrap_or(_worker_id);
                    st.stats.f2p_total += 1;
                    if lw != _worker_id {
                        st.stats.f2p_diff += 1;
                    }
                }
                b
            } else {
                #[cfg(feature = "direct-scaling-stats")]
                {
                    st.live_buffers += 1;
                    st.stats.peak_live_buffers = st.stats.peak_live_buffers.max(st.live_buffers);
                }
                Buffer::default()
            }
        };
        Work::Plan(n, buf)
    }

    /// A ready finish takes precedence (unless `direct-owner-affine` defers a foreign
    /// finish while pending pressure is below `soft_cap`). When a long inversion holds
    /// the prefix, other workers can still plan up to a fixed window ahead.
    fn take(&self, worker_id: usize, local_buf: &mut Option<Buffer>) -> Option<Work<'a>> {
        let mut st = self.state.lock().unwrap();
        #[cfg(feature = "direct-scaling-stats")]
        {
            st.stats.mutex_locks += 1;
        }
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                if let Some(b) = local_buf.take() {
                    st.free.push(b);
                    #[cfg(feature = "direct-scaling-stats")]
                    {
                        st.buf_worker.push(worker_id);
                        st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                    }
                }
                return None;
            }
            if st.pending[i].is_some() {
                #[cfg(feature = "direct-owner-affine")]
                {
                    let foreign = st.owners[i] != worker_id;
                    if foreign && st.pending_count < self.soft_cap && self.can_admit(&st, st.next) {
                        return Some(self.pop_plan(&mut st, worker_id, local_buf));
                    }
                }
                return self.take_front_finish(&mut st, worker_id);
            }
            if self.can_admit(&st, st.next) {
                return Some(self.pop_plan(&mut st, worker_id, local_buf));
            }
            #[cfg(feature = "direct-same-worker-sticky")]
            {
                st.waiters += 1;
            }
            #[cfg(feature = "direct-scaling-stats")]
            {
                st.stats.waits += 1;
            }
            st = self.moved.wait(st).unwrap();
            #[cfg(feature = "direct-same-worker-sticky")]
            {
                st.waiters -= 1;
            }
        }
    }

    fn worker(
        &self,
        worker_id: usize,
        data: &[u8],
        bits: &[u64],
        levels: &[u32],
        k: Kernels,
        decoder: &mut Decoder,
    ) -> Option<()> {
        #[cfg(feature = "post-crc-clflushopt")]
        let flush_dead = self.flush_dead;
        #[cfg(not(feature = "post-crc-clflushopt"))]
        let flush_dead = false;
        let mut local_buf: Option<Buffer> = None;
        while let Some(job) = self.take(worker_id, &mut local_buf) {
            match job {
                Work::Plan(i, mut buf) => {
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    #[cfg(feature = "direct-same-worker-sticky")]
                    let immediate_finish = {
                        let mut st = self.state.lock().unwrap();
                        #[cfg(feature = "direct-scaling-stats")]
                        {
                            st.stats.mutex_locks += 1;
                        }
                        st.plans[i] = Some(plan);
                        if !st.failed && st.need == 0 && i == st.front {
                            if plan.len <= st.tail.len() {
                                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                                st.tail = tail;
                                st.front += 1;
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.stats.p2f_total += 1;
                                    st.stats.fast_path += 1;
                                }
                                self.notify_progress(&mut st);
                                Some((buf, dst, plan.crc))
                            } else {
                                #[cfg(feature = "direct-owner-affine")]
                                {
                                    st.owners[i] = worker_id;
                                    st.pending_count += 1;
                                    if self.heavy[i] {
                                        st.pending_heavy += 1;
                                    }
                                }
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.plan_worker[i] = worker_id;
                                    st.pending_now += 1;
                                    if self.heavy[i] {
                                        st.pending_heavy_now += 1;
                                    }
                                    st.pending_cap_bytes += buf.cap_bytes();
                                    st.stats.peak_pending = st.stats.peak_pending.max(st.pending_now);
                                    st.stats.peak_pending_heavy = st.stats.peak_pending_heavy.max(st.pending_heavy_now);
                                    st.stats.peak_pending_cap_bytes = st.stats.peak_pending_cap_bytes.max(st.pending_cap_bytes);
                                }
                                st.pending[i] = Some(buf);
                                if let Some(lb) = local_buf.take() {
                                    st.free.push(lb);
                                    #[cfg(feature = "direct-scaling-stats")]
                                    {
                                        st.buf_worker.push(worker_id);
                                        st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                                    }
                                }
                                st.need = plan.len;
                                self.notify_progress(&mut st);
                                return Some(());
                            }
                        } else {
                            #[cfg(feature = "direct-owner-affine")]
                            {
                                st.owners[i] = worker_id;
                                st.pending_count += 1;
                                if self.heavy[i] {
                                    st.pending_heavy += 1;
                                }
                            }
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                st.plan_worker[i] = worker_id;
                                st.pending_now += 1;
                                if self.heavy[i] {
                                    st.pending_heavy_now += 1;
                                }
                                st.pending_cap_bytes += buf.cap_bytes();
                                st.stats.peak_pending = st.stats.peak_pending.max(st.pending_now);
                                st.stats.peak_pending_heavy = st.stats.peak_pending_heavy.max(st.pending_heavy_now);
                                st.stats.peak_pending_cap_bytes = st.stats.peak_pending_cap_bytes.max(st.pending_cap_bytes);
                            }
                            st.pending[i] = Some(buf);
                            if i == st.front {
                                self.notify_progress(&mut st);
                            }
                            None
                        }
                    };
                    #[cfg(feature = "direct-same-worker-sticky")]
                    if let Some((buf, dst, stored)) = immediate_finish {
                        if buf.finish_with_hint(dst, k, flush_dead)? != stored {
                            return None;
                        }
                        if let Some(old) = local_buf.replace(buf) {
                            let mut st = self.state.lock().unwrap();
                            st.free.push(old);
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                st.stats.mutex_locks += 1;
                                st.buf_worker.push(worker_id);
                                st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                            }
                        }
                    }
                    #[cfg(not(feature = "direct-same-worker-sticky"))]
                    {
                        let mut st = self.state.lock().unwrap();
                        #[cfg(feature = "direct-scaling-stats")]
                        {
                            st.stats.mutex_locks += 1;
                        }
                        st.plans[i] = Some(plan);
                        #[cfg(feature = "direct-scaling-stats")]
                        {
                            st.plan_worker[i] = worker_id;
                            st.pending_now += 1;
                            if self.heavy[i] {
                                st.pending_heavy_now += 1;
                            }
                            st.pending_cap_bytes += buf.cap_bytes();
                            st.stats.peak_pending = st.stats.peak_pending.max(st.pending_now);
                            st.stats.peak_pending_heavy = st.stats.peak_pending_heavy.max(st.pending_heavy_now);
                            st.stats.peak_pending_cap_bytes = st.stats.peak_pending_cap_bytes.max(st.pending_cap_bytes);
                        }
                        st.pending[i] = Some(buf);
                        if i == st.front {
                            self.notify_progress(&mut st);
                        }
                    }
                }
                Work::Finish(buf, dst, stored) => {
                    if buf.finish_with_hint(dst, k, flush_dead)? != stored {
                        return None;
                    }
                    #[cfg(feature = "direct-same-worker-sticky")]
                    {
                        if let Some(old) = local_buf.replace(buf) {
                            let mut st = self.state.lock().unwrap();
                            st.free.push(old);
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                st.buf_worker.push(worker_id);
                                st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                            }
                        }
                    }
                    #[cfg(not(feature = "direct-same-worker-sticky"))]
                    {
                        let mut st = self.state.lock().unwrap();
                        #[cfg(feature = "direct-scaling-stats")]
                        {
                            st.stats.mutex_locks += 1;
                            st.buf_worker.push(worker_id);
                        }
                        st.free.push(buf);
                        #[cfg(feature = "direct-scaling-stats")]
                        {
                            st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                        }
                    }
                }
            }
        }
        Some(())
    }
}

/// Walk in bit order after joining. Even a valid-looking false magic or an
/// extra candidate after the end must invalidate the speculative destination.
fn valid(data: &[u8], bits: &[u64], plans: &[Option<Plan>]) -> bool {
    let mut bit = 0u64;
    let mut next = 0;
    while bit / 8 < data.len() as u64 {
        let Some(after_header) = bit.checked_add(32) else {
            return false;
        };
        bit = after_header;
        let Some(level) = header_level(data, bit) else {
            return false;
        };
        let mut combined = 0u32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    let Ok(Item::End(stored)) = block::read_item(&mut br, level, Vec::new()) else {
                        return false;
                    };
                    if br.overran()
                        || br.bit_pos().div_ceil(8) > data.len() as u64
                        || stored != combined
                    {
                        return false;
                    }
                    bit = br.bit_pos().div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    let Some(Some(plan)) = plans.get(next) else {
                        return false;
                    };
                    if bits[next] != bit || plan.level != level || plan.end <= bit {
                        return false;
                    }
                    combined = combined.rotate_left(1) ^ plan.crc;
                    bit = plan.end;
                    next += 1;
                }
                _ => return false,
            }
        }
    }
    !data.is_empty() && bit / 8 == data.len() as u64 && next == bits.len()
}

impl State<'static> {
    fn fresh(count: usize) -> Self {
        State {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free: Vec::new(),
            failed: false,
            need: 0,
            #[cfg(feature = "direct-same-worker-sticky")]
            waiters: 0,
            #[cfg(feature = "direct-owner-affine")]
            owners: vec![usize::MAX; count],
            #[cfg(feature = "direct-owner-affine")]
            pending_count: 0,
            #[cfg(feature = "direct-owner-affine")]
            pending_heavy: 0,
            #[cfg(feature = "direct-scaling-stats")]
            plan_worker: vec![usize::MAX; count],
            #[cfg(feature = "direct-scaling-stats")]
            buf_worker: Vec::new(),
            #[cfg(feature = "direct-scaling-stats")]
            live_buffers: 0,
            #[cfg(feature = "direct-scaling-stats")]
            pending_now: 0,
            #[cfg(feature = "direct-scaling-stats")]
            pending_heavy_now: 0,
            #[cfg(feature = "direct-scaling-stats")]
            pending_cap_bytes: 0,
            #[cfg(feature = "direct-scaling-stats")]
            stats: ScalingStats::default(),
        }
    }
}

impl State<'_> {
    /// Rebind only after an epoch has joined. Completed prefixes cannot
    /// be referenced, and a pending block has no assigned destination.
    fn rebind(self, tail: &mut [u8]) -> State<'_> {
        State {
            next: self.next,
            front: self.front,
            tail,
            plans: self.plans,
            pending: self.pending,
            free: self.free,
            failed: self.failed,
            need: 0,
            #[cfg(feature = "direct-same-worker-sticky")]
            waiters: 0,
            #[cfg(feature = "direct-owner-affine")]
            owners: self.owners,
            #[cfg(feature = "direct-owner-affine")]
            pending_count: self.pending_count,
            #[cfg(feature = "direct-owner-affine")]
            pending_heavy: self.pending_heavy,
            #[cfg(feature = "direct-scaling-stats")]
            plan_worker: self.plan_worker,
            #[cfg(feature = "direct-scaling-stats")]
            buf_worker: self.buf_worker,
            #[cfg(feature = "direct-scaling-stats")]
            live_buffers: self.live_buffers,
            #[cfg(feature = "direct-scaling-stats")]
            pending_now: self.pending_now,
            #[cfg(feature = "direct-scaling-stats")]
            pending_heavy_now: self.pending_heavy_now,
            #[cfg(feature = "direct-scaling-stats")]
            pending_cap_bytes: self.pending_cap_bytes,
            #[cfg(feature = "direct-scaling-stats")]
            stats: ScalingStats::default(),
        }
    }
}

struct Decode<'a> {
    data: &'a [u8],
    bits: &'a [u64],
    levels: Vec<u32>,
    decoders: Vec<Decoder>,
    k: Kernels,
}

impl<'a> Decode<'a> {
    fn new(data: &'a [u8], bits: &'a [u64], workers: usize) -> Option<Self> {
        if bits.len() > MAX_BLOCKS {
            return None;
        }
        let workers = workers.clamp(1, MAX_WORKERS).min(bits.len().max(1));
        let mut level = 9;
        let levels = bits
            .iter()
            .map(|&bit| {
                if let Some(l) = header_level(data, bit) {
                    level = l;
                }
                level
            })
            .collect();
        Some(Decode {
            data,
            bits,
            levels,
            decoders: (0..workers).map(|_| Decoder::default()).collect(),
            k: Kernels::detect(),
        })
    }

    fn make_pool<'b>(&self, state: State<'b>, _flush_dead: bool) -> Pool<'b> {
        let w = self.decoders.len();
        Pool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            #[cfg(feature = "direct-owner-affine")]
            window: w * 6,
            #[cfg(not(feature = "direct-owner-affine"))]
            window: w * WINDOW_PER_WORKER,
            #[cfg(feature = "direct-owner-affine")]
            soft_cap: w * 2,
            #[cfg(feature = "direct-owner-affine")]
            heavy_window: (w * 2).max(16),
            #[cfg(any(feature = "direct-owner-affine", feature = "direct-scaling-stats"))]
            heavy: heavy_flags(self.data, self.bits),
            #[cfg(feature = "post-crc-clflushopt")]
            flush_dead: _flush_dead,
        }
    }

    fn finish_pool<'b>(&self, pool: Pool<'b>) -> Option<State<'b>> {
        let st = pool.state.into_inner().ok()?;
        #[cfg(feature = "direct-scaling-stats")]
        {
            let mut g = STATS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            g.p2f_total += st.stats.p2f_total;
            g.p2f_diff += st.stats.p2f_diff;
            g.f2p_total += st.stats.f2p_total;
            g.f2p_diff += st.stats.f2p_diff;
            g.fast_path += st.stats.fast_path;
            g.owner_hits += st.stats.owner_hits;
            g.steals += st.stats.steals;
            g.peak_pending = g.peak_pending.max(st.stats.peak_pending);
            g.peak_pending_heavy = g.peak_pending_heavy.max(st.stats.peak_pending_heavy);
            g.peak_free = g.peak_free.max(st.stats.peak_free);
            g.peak_live_buffers = g.peak_live_buffers.max(st.stats.peak_live_buffers);
            g.peak_pending_cap_bytes = g.peak_pending_cap_bytes.max(st.stats.peak_pending_cap_bytes);
            g.sum_p2f_diff_cap_bytes += st.stats.sum_p2f_diff_cap_bytes;
            g.notify_calls += st.stats.notify_calls;
            g.notify_skipped += st.stats.notify_skipped;
            g.mutex_locks += st.stats.mutex_locks;
            g.waits += st.stats.waits;
        }
        if st.failed {
            return None;
        }
        if st.need == 0 && (st.front != self.bits.len() || !valid(self.data, self.bits, &st.plans))
        {
            return None;
        }
        Some(st)
    }

    fn epoch<'b>(&mut self, state: State<'b>) -> Option<State<'b>> {
        self.epoch_with_flush(state, false)
    }

    fn epoch_with_flush<'b>(&mut self, state: State<'b>, flush_dead: bool) -> Option<State<'b>> {
        let pool = self.make_pool(state, flush_dead);
        let run = |worker_id: usize, decoder: &mut Decoder| {
            // Wake every waiter even when a speculative parse panics. No
            // reference to the destination survives the enclosing scope.
            if !matches!(
                catch_unwind(AssertUnwindSafe(|| {
                    pool.worker(worker_id, self.data, self.bits, &self.levels, self.k, decoder)
                })),
                Ok(Some(()))
            ) {
                pool.cancel();
            }
        };
        #[cfg(feature = "direct-scaling-stats")]
        record_scope_wave();
        std::thread::scope(|scope| {
            let (primary, others) = self.decoders.split_first_mut().unwrap();
            for (idx, decoder) in others.iter_mut().enumerate() {
                let wid = idx + 1;
                if std::thread::Builder::new()
                    .spawn_scoped(scope, move || run(wid, decoder))
                    .is_err()
                {
                    pool.cancel();
                    return;
                }
            }
            run(0, primary);
        });
        self.finish_pool(pool)
    }
}

fn place(data: &[u8], bits: &[u64], output: &mut [u8], workers: usize) -> Option<usize> {
    let mut decode = Decode::new(data, bits, workers)?;
    let size = output.len();
    let st = decode.epoch(State::fresh(bits.len()).rebind(output))?;
    (st.need == 0).then_some(size - st.tail.len())
}

/// Fill a caller-owned destination. Only the returned prefix is valid. On
/// `None` discard the whole attempt, including any bytes already written.
#[doc(hidden)]
pub fn try_decode_into(data: &[u8], dst: &mut [u8], workers: usize) -> Option<usize> {
    let workers = workers.clamp(1, MAX_WORKERS);
    place(data, &candidates(data, workers)?, dst, workers)
}

/// Cap explicit initialisation past the last assigned prefix. A single
/// larger RLE1 block is admitted only when its exact size is known.
const STEP: usize = 32 << 20;

/// The fallible reserve precedes all initialisation of the new epoch.
/// Reuse the vector's spare capacity, but expose only initialised bytes.
fn grow(out: &mut Vec<u8>, end: usize) -> Option<()> {
    out.try_reserve_exact(end.checked_sub(out.len())?).ok()?;
    out.resize(end, 0);
    Some(())
}

fn attempt(
    data: &[u8],
    workers: usize,
    step: usize,
    mut extend: impl FnMut(&mut Vec<u8>, usize) -> Option<()>,
) -> Option<Vec<u8>> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let cap = data
        .len()
        .saturating_mul(24)
        .min(bits.len().saturating_mul(PER_BLOCK))
        .min(MAX_OUTPUT);
    let mut decode = Decode::new(data, &bits, workers)?;
    let mut carry = State::fresh(bits.len());
    let mut dst = Vec::new();
    let mut at = 0;
    let mut end = data
        .len()
        .saturating_mul(4)
        .max(PER_BLOCK)
        .min(step)
        .min(cap);
    loop {
        extend(&mut dst, end)?;
        let st = decode.epoch(carry.rebind(&mut dst[at..]))?;
        at = end - st.tail.len();
        let need = st.need;
        if need == 0 {
            dst.truncate(at);
            dst.shrink_to_fit();
            return Some(dst);
        }
        // Nothing written into this block yet. Retain its plan, any
        // speculative plans after it, and each worker's scratch. Never
        // grow a vector while any worker can still borrow its elements.
        if need > cap - at {
            return None;
        }
        carry = st.rebind(&mut []);
        // Limit growth to the smaller of one step and the next
        // proved prefix, but always fit the entire waiting block.
        // Before the first plan we used at most the shipped initial
        // epoch. Thereafter every request is at most twice that prefix.
        let advance = step.min(at + need).max(need);
        end = at.saturating_add(advance).min(cap);
    }
}

fn recover(
    data: &[u8],
    threads: usize,
    attempt: Option<Vec<u8>>,
) -> Result<(Vec<u8>, bool), Error> {
    match attempt {
        Some(out) => Ok((out, false)),
        None => crate::decode_parallel(data, threads).map(|out| (out, true)),
    }
}

/// Private follow-up to the reviewed vector arm. Only use fallible
/// reservations, bounded epochs and complete-block prefix decisions.
#[doc(hidden)]
pub fn decode_whole(data: &[u8], threads: usize, workers: usize) -> Result<(Vec<u8>, bool), Error> {
    decode_limited(data, threads, workers, MAX_OUTPUT)
}

/// Limit speculative destination requests, without imposing a decoded
/// size limit on the public fallback. Used to exercise pressure recovery.
#[doc(hidden)]
pub fn decode_limited(
    data: &[u8],
    threads: usize,
    workers: usize,
    limit: usize,
) -> Result<(Vec<u8>, bool), Error> {
    let direct = attempt(data, workers, STEP, |dst, end| {
        (end <= limit).then_some(())?;
        grow(dst, end)
    });
    recover(data, threads, direct)
}

// Included by CI's `--features pooled-division --lib pooled` filter.
#[cfg(all(test, not(miri)))]
mod pooled_contiguous_tests {
    use super::*;
    use crate::placed::tests::{bzip2, text};
    use crate::pooled::block_magics;

    fn noise(len: usize) -> Vec<u8> {
        let mut seed = 0xa11c_e123_4567_89abu64;
        (0..len)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect()
    }

    fn direct(enc: &[u8], raw: &[u8], workers: usize, spare: usize) {
        let mut bytes = vec![0xad; 23 + raw.len() + spare + 11];
        let dst = &mut bytes[23..23 + raw.len() + spare];
        let n = try_decode_into(enc, dst, workers).expect("direct placement");
        assert_eq!(n, raw.len());
        assert_eq!(&dst[..n], raw);
        assert!(bytes[..23].iter().all(|&b| b == 0xad));
        assert!(bytes[23 + n..].iter().all(|&b| b == 0xad));
    }

    #[test]
    fn unaligned_item_limit_starts_with_its_first_byte() {
        let n = 64 << 20;
        let data = vec![0; n + 64];
        for bit in 32..40 {
            assert_eq!(item_window(&data, bit).len(), 4 + n);
        }
        assert_eq!(item_window(&data, 40).len(), 5 + n);
        assert_eq!(item_window(&data[..64], 39).len(), 64);
    }

    #[test]
    fn dense_magics_are_bounded_across_stripes_and_tiles() {
        let stream = b"1AY&SY".repeat(MAX_BLOCKS);
        for workers in [1, 2, MAX_WORKERS] {
            assert_eq!(
                candidates(&stream, workers).unwrap(),
                block_magics(&stream, workers)
            );
            assert!(candidates(&stream.repeat(2), workers).is_none());
        }
    }

    #[test]
    fn multiple_streams_and_routes() {
        let a = text(46_000);
        let b = noise(221_789);
        let mut enc = bzip2(&a, "-1");
        enc.extend(bzip2(&[], "-7"));
        enc.extend(bzip2(&b, "-2"));
        let want = [a, b].concat();
        assert_eq!(crate::decode_parallel(&enc, 3).unwrap(), want);
        for w in [0, 1, 2, 4, 9] {
            direct(&enc, &want, w, 0);
            direct(&enc, &want, w, 37);
            let (out, fallback) = decode_whole(&enc, 3, w).unwrap();
            assert_eq!(out, want);
            assert!(!fallback);
        }
    }

    /// A block that uses all 256 byte values is declined by the front that queues ranks
    /// (`front-ranks`) and taken by the shipped one, on scratch the first has written and before
    /// it writes there again: one worker decodes such blocks between others that front takes.
    #[test]
    fn the_rank_front_hands_over_blocks_of_all_256_byte_values() {
        let page = |values: u16, salt: usize| {
            let mut raw: Vec<u8> = (0..13_000)
                .flat_map(|i| {
                    let id = (i * 7_919 + salt * 611_953) % 999_983;
                    format!("  <page>\n    <ns>0</ns>\n    <id>{id}</id>\n  </page>\n").into_bytes()
                })
                .collect();
            raw.extend((0..values).map(|v| v as u8));
            raw
        };
        let raws = [
            page(255, 1),
            page(256, 2),
            page(256, 3),
            page(255, 4),
            page(256, 5),
        ];
        let encs: Vec<_> = raws.iter().map(|raw| bzip2(raw, "-9")).collect();
        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        {
            let k = Kernels::detect();
            let on = k.avx2
                && std::is_x86_feature_detected!("bmi2")
                && std::is_x86_feature_detected!("lzcnt")
                && std::is_x86_feature_detected!("popcnt");
            let mut ranks = runs::ranks::Ranks::default();
            let (mut got, mut out) = (runs::Runs::default(), Vec::new());
            for (i, enc) in encs.iter().enumerate() {
                let mut br = Bits::at(enc, 32);
                let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
                    &mut br,
                    9,
                    SymBuf::default(),
                    &mut Default::default(),
                )
                .unwrap() else {
                    panic!("stream {i} starts with a block")
                };
                let wide = matches!(i, 1 | 2 | 4);
                assert_eq!(!b.syms.pos256.is_empty(), wide, "stream {i}");
                let taken = runs::ranks::try_front(&b, &mut ranks, &mut out, k, false);
                assert_eq!(taken.is_some(), on && !wide, "stream {i}");
                let n = runs::front_compact(&b, &mut got, k).unwrap();
                assert!(n >= 65_536 && taken.is_none_or(|t| t == n), "stream {i}");
            }
        }
        for workers in [1, 2, 3] {
            direct(&encs.concat(), &raws.concat(), workers, 0);
        }
    }

    #[test]
    fn one_block_can_expand_beyond_the_inverted_row_limit() {
        let mut raw = noise(120_000);
        raw.extend(vec![b'X'; 850_000]);
        let enc = bzip2(&raw, "-9");
        assert_eq!(candidates(&enc, 3).unwrap().len(), 1);
        assert!(raw.len() > 900_000);
        let (out, fallback) = decode_whole(&enc, 3, 3).unwrap();
        assert!(!fallback);
        assert!(out == raw);
    }

    #[test]
    fn runs_across_tiles_and_capacity_fallback() {
        let mut raw = vec![42; 5 * PAGE - 2];
        raw.extend_from_slice(b"xxxxyyyyy");
        raw.extend(vec![50; 5 * PAGE]);
        let enc = bzip2(&raw, "-1");
        direct(&enc, &raw, usize::MAX, 5);
        let mut short = vec![0; raw.len() - 1];
        assert_eq!(try_decode_into(&enc, &mut short, 3), None);
        let (out, fallback) = decode_whole(&enc, 3, 3).unwrap();
        assert_eq!(out, raw);
        assert!(fallback);
    }

    #[test]
    fn empty_streams_and_short_destinations() {
        let empty = bzip2(&[], "-9");
        direct(&empty, b"", 1, 0);
        direct(&empty.repeat(3), b"", 2, 55);
        let raw = text(18_000);
        let enc = bzip2(&raw, "-1");
        for capacity in [0, 1, PAGE - 1, raw.len() - 1] {
            let mut dst = vec![0; capacity];
            assert_eq!(try_decode_into(&enc, &mut dst, 3), None);
        }
    }

    #[test]
    fn speculative_candidates_cannot_escape_the_chain() {
        let raw = noise(215_050);
        let enc = bzip2(&raw, "-1");
        let mut dst = vec![0; raw.len() * 2];
        let mut bits = block_magics(&enc, 2);
        assert!(bits.len() >= 3);
        assert_eq!(place(&enc, &bits, &mut dst, 3), Some(raw.len()));
        assert_eq!(place(&enc, &bits[1..], &mut dst, 3), None);
        // A false candidate whose own decode and CRC both succeed.
        bits.insert(1, bits[0]);
        assert_eq!(place(&enc, &bits, &mut dst, 3), None);
        bits[1] = bits[0] + 97;
        assert_eq!(place(&enc, &bits, &mut dst, 3), None);
    }

    #[test]
    fn recovery_matches_error_kind_block_and_bit() {
        let enc = bzip2(&noise(4096), "-1");
        let mut probes = vec![vec![], b"xyz".to_vec(), b"BZh9".to_vec()];
        for end in [1, 3, 5, 11, enc.len() / 2, enc.len() - 1] {
            probes.push(enc[..end].to_vec());
        }
        let mut trailing = enc.clone();
        trailing.extend_from_slice(b"BZh");
        probes.push(trailing);
        for at in [10, 11, enc.len() - 2] {
            let mut damaged = enc.clone();
            damaged[at] ^= 0x40;
            assert_eq!(try_decode_into(&damaged, &mut [0; 4096], 2), None);
            probes.push(damaged);
        }
        for i in 0..40 {
            let mut damaged = enc.clone();
            damaged[(i * 277 + 71) % enc.len()] ^= 1 << (i % 8);
            probes.push(damaged);
        }
        for (i, data) in probes.iter().enumerate() {
            let want = crate::decode_parallel(data, 2);
            let got = decode_whole(data, 2, 2).map(|(out, _)| out);
            assert_eq!(got, want, "case {i}");
        }
    }

    #[test]
    fn epoch_joins_keep_every_plan_and_finish_exactly_once() {
        let raw = noise(555_555);
        let enc = bzip2(&raw, "-1");
        let bits = block_magics(&enc, 2);
        assert!(bits.len() >= 5);
        for workers in [1, 2, 5, MAX_WORKERS] {
            for step in [1, 100_000, 202_137, 555_554, 555_555] {
                let mut grows = 0;
                let out = attempt(&enc, workers, step, |dst, end| {
                    grows += 1;
                    assert!(end > dst.len());
                    grow(dst, end)
                });
                assert!(out.as_deref() == Some(raw.as_slice()));
                if step < raw.len() {
                    assert!(grows >= 2);
                }
            }
        }
    }

    #[test]
    fn reservation_refusal_after_real_writes_replays_the_public_decoder() {
        let raw = noise(315_000);
        let enc = bzip2(&raw, "-1");
        let mut calls = 0;
        let out = attempt(&enc, 4, 120_000, |dst, end| {
            calls += 1;
            if calls == 2 {
                assert_eq!(&dst[..90_000], &raw[..90_000]);
                // Real TryReserveError without a process-wide OOM.
                return grow(dst, usize::MAX);
            }
            grow(dst, end)
        });
        assert_eq!(calls, 2);
        assert!(out.is_none());
        let (bytes, fallback) = recover(&enc, 4, out).unwrap();
        assert!(fallback);
        assert!(bytes == raw);
    }

    #[test]
    fn late_corruption_after_multiple_growths_preserves_error() {
        let mut enc = bzip2(&noise(315_000), "-1");
        let n = enc.len();
        enc[n - 2] ^= 0x40;
        let mut calls = 0;
        let out = attempt(&enc, 4, 120_000, |dst, end| {
            calls += 1;
            grow(dst, end)
        });
        assert!(calls >= 3);
        assert!(out.is_none());
        assert_eq!(
            recover(&enc, 4, out).unwrap_err(),
            crate::decode_parallel(&enc, 4).unwrap_err()
        );
    }

    #[test]
    fn linear_finish_matches_the_ring_at_run_and_tile_boundaries() {
        let k = Kernels::detect();
        for lead in [0, 1, PAGE - 1, PAGE, PAGE + 1, PAGE * 3 - 2] {
            let mut buf = Buffer {
                pre: (0..lead).map(|i| (i % 31) as u8).collect(),
                ..Default::default()
            };
            for count in 0..=255u8 {
                let c = 45 + count % 191;
                buf.pre.extend_from_slice(&[c, c, c, c, count]);
                if count % 3 == 0 {
                    buf.pre.extend_from_slice(b"abc");
                }
            }
            buf.pre.extend_from_slice(b"tail");
            let total = rle::plan(&buf.pre, &mut buf.runs, k).unwrap();
            let mut expected = vec![0; total];
            let mut expander = rle::Expand::new(&buf.pre, &buf.runs);
            for piece in expected.chunks_mut(331) {
                assert!(expander.fill_next(piece));
            }
            let mut actual = vec![0x5d; total + 32];
            let crc = buf.finish(&mut actual[15..15 + total], k);
            assert_eq!(crc, Some(crate::crc::crc32(&expected, k)));
            assert!(actual[15..15 + total] == expected);
            assert_eq!(&actual[..15], &[0x5d; 15]);
            assert_eq!(&actual[15 + total..], &[0x5d; 17]);
            assert!(buf.finish(&mut actual[..total - 1], k).is_none());
            assert!(buf.finish(&mut actual[..total + 1], k).is_none());
        }
    }

    /// Literal and fill pieces around the fixed 32-byte width, ending from
    /// zero to forty bytes before the end of both the source and the output.
    #[test]
    fn linear_finish_is_exact_around_the_short_piece_width() {
        let k = Kernels::detect();
        for lit in [0usize, 1, 27, 28, 29, 31, 32, 33, 34, 64] {
            for count in [0u8, 1, 27, 28, 29, 31, 32, 33, 34, 255] {
                for tail in 0..=40usize {
                    let mut buf = Buffer::default();
                    for c in *b"xy" {
                        buf.pre.extend((0..lit).map(|i| (i % 31) as u8));
                        buf.pre.extend_from_slice(&[c, c, c, c, count]);
                    }
                    buf.pre.extend((0..tail).map(|i| 100 + (i % 31) as u8));
                    let mut expected = Vec::new();
                    for c in *b"xy" {
                        expected.extend((0..lit).map(|i| (i % 31) as u8));
                        expected.resize(expected.len() + 4 + usize::from(count), c);
                    }
                    expected.extend((0..tail).map(|i| 100 + (i % 31) as u8));
                    let total = rle::plan(&buf.pre, &mut buf.runs, k).unwrap();
                    assert_eq!(total, expected.len());
                    let mut actual = vec![0x5d; total + 80];
                    let crc = buf.finish(&mut actual[40..40 + total], k);
                    assert_eq!(crc, Some(crate::crc::crc32(&expected, k)));
                    assert!(actual[40..40 + total] == expected);
                    assert!(actual[..40].iter().all(|&b| b == 0x5d));
                    assert!(actual[40 + total..].iter().all(|&b| b == 0x5d));
                }
            }
        }
    }
}

pub(crate) mod budget;
#[doc(hidden)]
pub use budget::decode_direct_within;
