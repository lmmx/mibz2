//! Reusable parallel decoder and caller-supplied output buffers without CPU-specific gates.
//!
//! Investigation A (`decoder-composition--reuse-memory-between-decodes`, drawing on
//! `parallel-decoder-pool-and-sysfs-cache`):
//! - Keeps persistent worker threads, per-worker scratch memory (`Scratch<OpenCells>`,
//!   `ScanScratch`, `SymBuf`), recycled `Buffer`s (`Program`, `pre`, `runs`), and metadata
//!   vectors alive across decodes.
//! - Supports fresh `Vec<u8>` output (`decode`), growable caller `&mut Vec<u8>`
//!   (`decode_into`), growable zero-memset safe `OutputBuf` (`decode_into_buf`), and
//!   fixed caller `&mut [u8]` (`decode_into_slice`).
//! - Enforces strict error safety: never exposes unverified bytes as valid after an error
//!   or panic unwind (truncating `&mut Vec<u8>` to initial length, resetting `OutputBuf` to
//!   length 0 and scrubbing dirty bytes, and scrubbing dirty bytes in `&mut [u8]`).
//! - Zero CPU-specific gates: identical dispatch on any x86-64 or aarch64 CPU.

use crate::placed::contiguous::{
    self, budget, Buffer, Decoder, Plan, MAX_BLOCKS, MAX_OUTPUT, PER_BLOCK, STEP,
};
use crate::placed::WINDOW_PER_WORKER;
use crate::pooled::{find_blocks, header_level, last_probe};
use crate::{decode_routed_block_compact, open, stream, Error, Kernels, Scratch};
use std::fmt;
use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Condvar, Mutex};

/// Threshold below which magic scanning runs inline on the calling thread without waking
/// background workers.
const PARALLEL_SCAN_MIN_BYTES: usize = 128 << 10;

/// Error returned when decoding into a fixed-capacity caller slice (`&mut [u8]`).
///
/// Separate from [`ErrorKind`] so adding fixed-slice decoding does not break callers doing
/// exhaustive matches on `ErrorKind` (which is not `#[non_exhaustive]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeSliceError {
    /// The caller-supplied slice was too small to hold the decoded output. Any bytes written
    /// before detecting overflow have been scrubbed to zero.
    BufferTooSmall,
    /// The bzip2 input itself was invalid; matches [`crate::decode`] / [`crate::decode_parallel`].
    /// Any bytes written before detecting the error have been scrubbed to zero.
    Decode(Error),
}

impl fmt::Display for DecodeSliceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeSliceError::BufferTooSmall => {
                write!(f, "destination slice is too small for decoded output")
            }
            DecodeSliceError::Decode(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for DecodeSliceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DecodeSliceError::BufferTooSmall => None,
            DecodeSliceError::Decode(e) => Some(e),
        }
    }
}

impl From<Error> for DecodeSliceError {
    fn from(e: Error) -> Self {
        DecodeSliceError::Decode(e)
    }
}

/// Reusable, auto-growing output buffer that keeps its backing memory initialized across
/// decodes so repeat calls avoid both page faults and whole-buffer zeroing (`memset`), while
/// never exposing unverified bytes on error.
///
/// 100% safe Rust: `as_slice()` exposes strictly `0..valid_len`, and `valid_len` is updated
/// only after every block CRC, every stream combined CRC, and exact EOF checks succeed.
#[derive(Default, Debug)]
pub struct OutputBuf {
    buf: Vec<u8>,
    valid_len: usize,
}

impl OutputBuf {
    /// Create an empty reusable output buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a reusable output buffer with at least `capacity` pre-allocated, initialized bytes.
    pub fn with_capacity(capacity: usize) -> Self {
        let buf = crate::demand_zero::try_zeroed(capacity).unwrap_or_else(|| vec![0u8; capacity]);
        Self { buf, valid_len: 0 }
    }

    /// The verified decoded bytes from the most recent successful decode (empty after `clear`
    /// or after any error).
    pub fn as_slice(&self) -> &[u8] {
        &self.buf[..self.valid_len]
    }

    /// Length of the verified decoded output.
    pub fn len(&self) -> usize {
        self.valid_len
    }

    /// Whether the verified output is empty.
    pub fn is_empty(&self) -> bool {
        self.valid_len == 0
    }

    /// Retained initialized capacity in bytes.
    pub fn capacity(&self) -> usize {
        self.buf.capacity()
    }

    /// Reset logical length to 0 while retaining warm, initialized backing memory for reuse.
    pub fn clear(&mut self) {
        self.valid_len = 0;
    }

    /// Shrink retained backing memory to match the current valid length.
    pub fn shrink_to_fit(&mut self) {
        self.buf.truncate(self.valid_len);
        self.buf.shrink_to_fit();
    }

    /// Shrink retained backing memory down to at most `max(self.len(), min_capacity)`.
    pub fn shrink_to(&mut self, min_capacity: usize) {
        let keep = self.valid_len.max(min_capacity);
        if self.buf.len() > keep {
            self.buf.truncate(keep);
        }
        self.buf.shrink_to(keep);
    }

    /// Consume the buffer, returning a `Vec<u8>` containing exactly the verified bytes.
    pub fn into_vec(mut self) -> Vec<u8> {
        self.buf.truncate(self.valid_len);
        self.buf
    }

    /// Ensure at least `end` initialized bytes exist in `self.buf`, growing without zeroing
    /// already-initialized prefix bytes.
    fn ensure_initialized(&mut self, end: usize) -> Option<()> {
        if self.buf.len() >= end {
            return Some(());
        }
        if self.buf.is_empty() {
            self.buf = crate::demand_zero::try_zeroed(end)?;
            return Some(());
        }
        let add = end.checked_sub(self.buf.len())?;
        self.buf.try_reserve_exact(add).ok()?;
        self.buf.resize(end, 0);
        Some(())
    }
}

impl AsRef<[u8]> for OutputBuf {
    fn as_ref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl std::ops::Deref for OutputBuf {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        self.as_slice()
    }
}

/// Isolated B5-audited scoped persistent thread pool.
///
/// Keeps `workers` OS threads alive across calls, each owning a thread-local [`Decoder`]
/// (`Scratch<OpenCells>`, `ScanScratch`, `SymBuf`) allocated and reused on its own thread.
///
/// # B5 Safety Argument
/// The sole `unsafe` operation is erasing the stack lifetime `'a` of
/// `f: &'a (dyn Fn(usize, &mut Decoder) + Sync)` to a raw fat pointer `*const (dyn Fn(usize, &mut Decoder) + Sync)`
/// for the duration of a single [`ScopedPool::execute`] call:
/// 1. `f` is `Sync`, and workers only create shared references `&*ptr` while calling `f`.
/// 2. `execute` requires `&mut self`, so at most one job is ever active in the pool.
/// 3. Before waking any background worker, `execute` installs `FinishGuard` on its stack.
///    Whether `f(0, primary)` returns normally or unwinds via panic, `FinishGuard::drop`
///    blocks on `done_cv` until `ctrl.active == 0` and clears `ctrl.job = None` before
///    `execute` can return or unwind into its caller.
/// 4. Every background worker executes `f` inside `catch_unwind` under a worker-side
///    `ActiveGuard` that unconditionally decrements `ctrl.active` and notifies `done_cv` on
///    exit or unwind, and never retains `ptr` after dropping `ActiveGuard`.
/// 5. Therefore, no worker thread can dereference `ptr` after `FinishGuard::drop` completes,
///    so `ptr` is strictly valid for every dereference.
mod scoped_pool {
    use super::Decoder;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread::JoinHandle;

    #[derive(Clone, Copy)]
    struct JobPtr(*const (dyn Fn(usize, &mut Decoder) + Sync));

    // SAFETY: The pointee implements `Sync`, workers only read via `&*self.0`, and
    // `FinishGuard` guarantees all workers finish before the pointee's lifetime ends.
    unsafe impl Send for JobPtr {}
    unsafe impl Sync for JobPtr {}

    struct Ctrl {
        generation: u64,
        job: Option<JobPtr>,
        /// Next worker slot index to hand out (`1..=end_slot`).
        next_slot: usize,
        end_slot: usize,
        /// Number of slots still running or not yet completed in the current generation.
        active: usize,
        shutdown: bool,
    }

    struct Shared {
        ctrl: Mutex<Ctrl>,
        work_cv: Condvar,
        done_cv: Condvar,
    }

    pub(super) struct ScopedPool {
        workers: usize,
        shared: Arc<Shared>,
        handles: Vec<JoinHandle<()>>,
    }

    struct WorkerActiveGuard<'a> {
        shared: &'a Shared,
    }

    impl Drop for WorkerActiveGuard<'_> {
        fn drop(&mut self) {
            let mut g = self.shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
            g.active -= 1;
            if g.active == 0 {
                g.job = None;
                self.shared.done_cv.notify_one();
            }
        }
    }

    struct FinishGuard<'a> {
        shared: &'a Shared,
    }

    impl Drop for FinishGuard<'_> {
        fn drop(&mut self) {
            let mut g = self.shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
            while g.active > 0 {
                g = self
                    .shared
                    .done_cv
                    .wait(g)
                    .unwrap_or_else(|e| e.into_inner());
            }
            g.job = None;
        }
    }

    impl ScopedPool {
        pub(super) fn new(bg_workers: usize) -> Self {
            let shared = Arc::new(Shared {
                ctrl: Mutex::new(Ctrl {
                    generation: 0,
                    job: None,
                    next_slot: 1,
                    end_slot: 0,
                    active: 0,
                    shutdown: false,
                }),
                work_cv: Condvar::new(),
                done_cv: Condvar::new(),
            });
            let mut handles = Vec::with_capacity(bg_workers);
            for i in 0..bg_workers {
                let shared = Arc::clone(&shared);
                let handle = std::thread::Builder::new()
                    .name(format!("mibz2-pool-{}", i + 1))
                    .spawn(move || {
                        let mut decoder = Decoder::default();
                        let mut seen_gen = 0u64;
                        loop {
                            let (slot, job) = {
                                let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
                                loop {
                                    if g.shutdown {
                                        return;
                                    }
                                    if g.generation != seen_gen && g.next_slot <= g.end_slot {
                                        let slot = g.next_slot;
                                        g.next_slot += 1;
                                        seen_gen = g.generation;
                                        let job = g.job.expect("job present while slots remain");
                                        break (slot, job);
                                    }
                                    g = shared.work_cv.wait(g).unwrap_or_else(|e| e.into_inner());
                                }
                            };
                            let _guard = WorkerActiveGuard { shared: &shared };
                            let _ = catch_unwind(AssertUnwindSafe(|| {
                                // SAFETY: `job.0` points to the live `Sync` closure in `execute`,
                                // whose `FinishGuard` blocks until `_guard` decrements `active`
                                // to 0. No reference escapes this call.
                                let f: &(dyn Fn(usize, &mut Decoder) + Sync) = unsafe { &*job.0 };
                                f(slot, &mut decoder);
                            }));
                        }
                    })
                    .expect("spawn reusable decoder worker");
                handles.push(handle);
            }
            Self {
                workers: bg_workers,
                shared,
                handles,
            }
        }

        /// Run `f(worker_id, &mut decoder)` across `total_workers` threads (worker 0 is the
        /// calling thread using `primary`, workers `1..total_workers` are persistent pool
        /// threads). Blocks until all participating workers finish (including on unwind).
        pub(super) fn execute<F>(&mut self, total_workers: usize, primary: &mut Decoder, f: F)
        where
            F: Fn(usize, &mut Decoder) + Sync,
        {
            let bg = total_workers.saturating_sub(1).min(self.workers);
            if bg == 0 {
                f(0, primary);
                return;
            }
            let f_ref: &(dyn Fn(usize, &mut Decoder) + Sync) = &f;
            // SAFETY: Lifetime erasure only; dereferenced strictly inside the worker loop
            // while `_finish` keeps `f` alive on this stack frame.
            let raw: *const (dyn Fn(usize, &mut Decoder) + Sync) =
                unsafe { std::mem::transmute(f_ref) };
            {
                let mut g = self.shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
                g.generation = g.generation.wrapping_add(1);
                g.job = Some(JobPtr(raw));
                g.next_slot = 1;
                g.end_slot = bg;
                g.active = bg;
            }
            if bg == self.workers {
                self.shared.work_cv.notify_all();
            } else {
                for _ in 0..bg {
                    self.shared.work_cv.notify_one();
                }
            }
            let _finish = FinishGuard {
                shared: &self.shared,
            };
            f(0, primary);
        }
    }

    impl Drop for ScopedPool {
        fn drop(&mut self) {
            {
                let mut g = self.shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
                g.shutdown = true;
            }
            self.shared.work_cv.notify_all();
            for h in self.handles.drain(..) {
                let _ = h.join();
            }
        }
    }
}

use scoped_pool::ScopedPool;

/// RAII guard that truncates a caller `&mut Vec<u8>` back to `initial_len` on any error or
/// panic unwind, ensuring unverified bytes are never exposed as valid.
struct TruncateOnDrop<'a> {
    out: &'a mut Vec<u8>,
    initial_len: usize,
    committed: bool,
}

impl Drop for TruncateOnDrop<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.out.truncate(self.initial_len);
        }
    }
}

/// RAII guard that scrubs any written prefix of a caller `&mut [u8]` on error or panic unwind.
struct ScrubSliceOnDrop<'a> {
    dst: &'a mut [u8],
    dirty: usize,
    committed: bool,
}

impl Drop for ScrubSliceOnDrop<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let n = self.dirty.min(self.dst.len());
            self.dst[..n].fill(0);
        }
    }
}

/// RAII guard for [`OutputBuf`]: guarantees `valid_len == 0` and scrubs any dirty prefix on
/// error or panic unwind.
struct OutputBufGuard<'a> {
    out: &'a mut OutputBuf,
    dirty: usize,
    committed: bool,
}

impl Drop for OutputBufGuard<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.out.valid_len = 0;
            let n = self.dirty.min(self.out.buf.len());
            self.out.buf[..n].fill(0);
        }
    }
}

enum Work<'a> {
    Plan(usize, Buffer),
    Finish(Buffer, &'a mut [u8], u32),
}

struct EpochState<'a> {
    next: usize,
    front: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<Buffer>>,
    free: Vec<Buffer>,
    failed: bool,
    need: usize,
}

impl EpochState<'_> {
    fn rebind(self, tail: &mut [u8]) -> EpochState<'_> {
        EpochState {
            next: self.next,
            front: self.front,
            tail,
            plans: self.plans,
            pending: self.pending,
            free: self.free,
            failed: self.failed,
            need: 0,
        }
    }
}

struct EpochPool<'a> {
    state: Mutex<EpochState<'a>>,
    moved: Condvar,
    window: usize,
}

impl<'a> EpochPool<'a> {
    fn cancel(&self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).failed = true;
        self.moved.notify_all();
    }

    fn take(&self) -> Option<Work<'a>> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                return None;
            }
            if st.pending[i].is_some() {
                let plan = st.plans[i].expect("buffer accompanies its plan");
                if plan.len > st.tail.len() {
                    st.need = plan.len;
                    self.moved.notify_all();
                    return None;
                }
                let buf = st.pending[i].take().unwrap();
                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                st.tail = tail;
                st.front += 1;
                self.moved.notify_all();
                return Some(Work::Finish(buf, dst, plan.crc));
            }
            if st.next < st.pending.len() && st.next - i < self.window {
                let n = st.next;
                st.next += 1;
                return Some(Work::Plan(n, st.free.pop().unwrap_or_default()));
            }
            st = self.moved.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn run_worker(
        &self,
        data: &[u8],
        bits: &[u64],
        levels: &[u32],
        k: Kernels,
        decoder: &mut Decoder,
    ) -> Option<()> {
        while let Some(job) = self.take() {
            match job {
                Work::Plan(i, mut buf) => {
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    st.plans[i] = Some(plan);
                    st.pending[i] = Some(buf);
                    if i == st.front {
                        self.moved.notify_all();
                    }
                }
                Work::Finish(buf, dst, stored) => {
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    self.state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .free
                        .push(buf);
                }
            }
        }
        Some(())
    }
}

/// Outcome of a speculative direct-placement attempt into a fixed slice.
enum SliceAttempt {
    /// Complete, verified decode of `n` bytes into `dst[..n]`.
    Ok(usize),
    /// Every block decoded so far passed its CRC, but the next block exceeded `dst.len()`.
    /// `dirty` is the high-water mark of bytes touched in `dst`.
    TooSmall { dirty: usize },
    /// Speculative route refused or detected an error; caller must scrub `dst[..dirty]` and
    /// run exact fallback to decide result or exact `Error`.
    Fallback { dirty: usize },
}

/// Reusable parallel bzip2 decoder that keeps its worker threads, per-worker scratch memory,
/// and recycled block/program buffers alive across decodes.
///
/// Works identically on every CPU with zero CPU-specific gates.
pub struct ParallelDecoder {
    threads: usize,
    kernels: Kernels,
    primary: Decoder,
    free_buffers: Vec<Buffer>,
    bits: Vec<u64>,
    levels: Vec<u32>,
    pool: Option<ScopedPool>,
    /// Lazily initialized sequential scratch used only on exact fallback paths.
    seq_scratch: Option<Scratch<open::SeqRouted>>,
}

impl ParallelDecoder {
    /// Build a reusable decoder with `threads` total worker threads (including the calling
    /// thread; clamped to at least 1) using [`Kernels::detect`].
    pub fn new(threads: usize) -> Self {
        Self::with_kernels(threads, Kernels::detect())
    }

    /// Build a reusable decoder with explicit SIMD [`Kernels`].
    pub fn with_kernels(threads: usize, kernels: Kernels) -> Self {
        let threads = threads.max(1);
        let pool = (threads > 1).then(|| ScopedPool::new(threads - 1));
        Self {
            threads,
            kernels,
            primary: Decoder::default(),
            free_buffers: Vec::new(),
            bits: Vec::new(),
            levels: Vec::new(),
            pool,
            seq_scratch: None,
        }
    }

    /// Number of threads configured for this decoder (including the calling thread).
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// Kernels configured for this decoder.
    pub fn kernels(&self) -> Kernels {
        self.kernels
    }

    /// Release retained scratch and block/program buffers across all worker threads without
    /// destroying the worker threads themselves.
    pub fn shrink_to_fit(&mut self) {
        self.free_buffers.clear();
        self.free_buffers.shrink_to_fit();
        self.bits.clear();
        self.bits.shrink_to_fit();
        self.levels.clear();
        self.levels.shrink_to_fit();
        self.seq_scratch = None;
        if let Some(pool) = self.pool.as_mut() {
            pool.execute(self.threads, &mut self.primary, |_, dec| {
                dec.clear_scratch();
            });
        } else {
            self.primary.clear_scratch();
        }
    }

    /// Scan candidate block magic bit offsets into `self.bits`, using the persistent pool
    /// only when `data` is large enough to amortize waking background threads.
    fn scan_candidates(&mut self, data: &[u8]) -> Option<()> {
        (data.len() as u64).checked_mul(8)?;
        self.bits.clear();
        let last = last_probe(data.len());
        if last == 0 {
            return Some(());
        }
        if self.threads == 1 || data.len() < PARALLEL_SCAN_MIN_BYTES {
            let mut start = 0usize;
            while start < last {
                let end = (start + (64 << 10)).min(last);
                find_blocks(data, start, end, &mut self.bits);
                if self.bits.len() > MAX_BLOCKS {
                    self.bits.clear();
                    return None;
                }
                start = end;
            }
            return Some(());
        }
        let workers = self.threads;
        let width = last.div_ceil(workers).div_ceil(4).max(1) * 4;
        let parts: Vec<Mutex<Option<Vec<u64>>>> = (0..workers).map(|_| Mutex::new(None)).collect();
        let pool = self.pool.as_mut().expect("pool present for threads > 1");
        pool.execute(workers, &mut self.primary, |i, _| {
            let mut v = Vec::new();
            let mut start = i * width;
            let stop = (start + width).min(last);
            while start < stop {
                let end = (start + (64 << 10)).min(stop);
                find_blocks(data, start, end, &mut v);
                if v.len() > MAX_BLOCKS {
                    return;
                }
                start = end;
            }
            *parts[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(v);
        });
        for p in parts {
            let part = p.into_inner().unwrap_or_else(|e| e.into_inner())?;
            if self.bits.len() + part.len() > MAX_BLOCKS {
                self.bits.clear();
                return None;
            }
            self.bits.extend(part);
        }
        Some(())
    }

    fn populate_levels(&mut self, data: &[u8]) {
        self.levels.clear();
        self.levels.reserve(self.bits.len());
        let mut level = 9u32;
        for &bit in &self.bits {
            if let Some(l) = header_level(data, bit) {
                level = l;
            }
            self.levels.push(level);
        }
    }

    fn recycle_buffers(&mut self, mut free: Vec<Buffer>, pending: Vec<Option<Buffer>>) {
        let cap = self.threads * WINDOW_PER_WORKER + 4;
        for buf in free.drain(..).chain(pending.into_iter().flatten()) {
            if self.free_buffers.len() < cap {
                self.free_buffers.push(buf);
            }
        }
    }

    /// Run one epoch of direct contiguous placement using the persistent worker pool.
    fn run_epoch<'b>(
        &mut self,
        data: &[u8],
        state: EpochState<'b>,
        active_workers: usize,
    ) -> Result<EpochState<'b>, EpochState<'b>> {
        let window = active_workers * WINDOW_PER_WORKER;
        let epoch_pool = EpochPool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            window,
        };
        let bits = &self.bits;
        let levels = &self.levels;
        let k = self.kernels;
        let run = |decoder: &mut Decoder| {
            if !matches!(
                catch_unwind(AssertUnwindSafe(|| {
                    epoch_pool.run_worker(data, bits, levels, k, decoder)
                })),
                Ok(Some(()))
            ) {
                epoch_pool.cancel();
            }
        };
        if active_workers <= 1 {
            run(&mut self.primary);
        } else if let Some(pool) = self.pool.as_mut() {
            pool.execute(active_workers, &mut self.primary, |_, dec| run(dec));
        } else {
            run(&mut self.primary);
        }
        let st = epoch_pool
            .state
            .into_inner()
            .unwrap_or_else(|e| e.into_inner());
        if st.failed {
            return Err(st);
        }
        if st.need == 0 && (st.front != self.bits.len() || !contiguous::valid(data, &self.bits, &st.plans)) {
            return Err(st);
        }
        Ok(st)
    }

    /// Single-block inline fast path: zero locks, zero condvar wakeups, zero thread dispatch,
    /// reuses `self.primary` and one warm `Buffer`.
    fn try_single_block_into_slice(&mut self, data: &[u8], dst: &mut [u8]) -> SliceAttempt {
        debug_assert_eq!(self.bits.len(), 1);
        let bit = self.bits[0];
        let level = self.levels[0];
        let mut buf = self.free_buffers.pop().unwrap_or_default();
        let Some(plan) = self.primary.plan(data, bit, level, &mut buf, self.kernels) else {
            self.free_buffers.push(buf);
            return SliceAttempt::Fallback { dirty: 0 };
        };
        if !contiguous::valid(data, &self.bits, &[Some(plan)]) {
            self.free_buffers.push(buf);
            return SliceAttempt::Fallback { dirty: 0 };
        }
        if plan.len > dst.len() {
            self.free_buffers.push(buf);
            return SliceAttempt::TooSmall { dirty: 0 };
        }
        let res = buf.finish(&mut dst[..plan.len], self.kernels);
        self.free_buffers.push(buf);
        match res {
            Some(crc) if crc == plan.crc => SliceAttempt::Ok(plan.len),
            _ => SliceAttempt::Fallback { dirty: plan.len },
        }
    }

    /// Direct contiguous placement into a fixed caller slice `dst`.
    fn try_place_into_slice(&mut self, data: &[u8], dst: &mut [u8]) -> SliceAttempt {
        if self.scan_candidates(data).is_none() {
            return SliceAttempt::Fallback { dirty: 0 };
        }
        if self.bits.is_empty() {
            return if contiguous::valid(data, &[], &[]) {
                SliceAttempt::Ok(0)
            } else {
                SliceAttempt::Fallback { dirty: 0 }
            };
        }
        self.populate_levels(data);
        if self.bits.len() == 1 {
            return self.try_single_block_into_slice(data, dst);
        }
        let active_workers = self.threads.min(self.bits.len()).max(1);
        let count = self.bits.len();
        let size = dst.len();
        let free = mem::take(&mut self.free_buffers);
        let init = EpochState {
            next: 0,
            front: 0,
            tail: dst,
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free,
            failed: false,
            need: 0,
        };
        match self.run_epoch(data, init, active_workers) {
            Ok(st) => {
                let written = size - st.tail.len();
                let need = st.need;
                self.recycle_buffers(st.free, st.pending);
                if need == 0 {
                    SliceAttempt::Ok(written)
                } else {
                    SliceAttempt::TooSmall { dirty: written }
                }
            }
            Err(st) => {
                let dirty = size - st.tail.len();
                self.recycle_buffers(st.free, st.pending);
                SliceAttempt::Fallback { dirty }
            }
        }
    }

    /// Direct contiguous placement into a growable backing buffer using `ensure(end)` to grow
    /// the backing storage up to `end` initialized bytes starting at `base`.
    /// Returns `Some(written)` on full verified success, or `None` if fallback is required
    /// (with `dirty_out` recording the maximum bytes written above `base`).
    fn try_place_growable<'b, F>(
        &mut self,
        data: &[u8],
        base: usize,
        mut access: F,
        dirty_out: &mut usize,
    ) -> Option<usize>
    where
        F: FnMut(usize) -> Option<&'b mut [u8]>,
    {
        self.scan_candidates(data)?;
        if self.bits.is_empty() {
            return contiguous::valid(data, &[], &[]).then_some(0);
        }
        self.populate_levels(data);
        if self.bits.len() == 1 {
            let bit = self.bits[0];
            let level = self.levels[0];
            let mut buf = self.free_buffers.pop().unwrap_or_default();
            let Some(plan) = self.primary.plan(data, bit, level, &mut buf, self.kernels) else {
                self.free_buffers.push(buf);
                return None;
            };
            if !contiguous::valid(data, &self.bits, &[Some(plan)]) {
                self.free_buffers.push(buf);
                return None;
            }
            let Some(slice) = access(base.checked_add(plan.len)?) else {
                self.free_buffers.push(buf);
                return None;
            };
            let dst = &mut slice[base..base + plan.len];
            *dirty_out = plan.len;
            let res = buf.finish(dst, self.kernels);
            self.free_buffers.push(buf);
            return match res {
                Some(crc) if crc == plan.crc => Some(plan.len),
                _ => None,
            };
        }

        let active_workers = self.threads.min(self.bits.len()).max(1);
        let initial_budget = budget::budget(data, &self.bits, &self.levels, active_workers)
            .map(|b| b.capacity)
            .unwrap_or_else(|| {
                data.len()
                    .saturating_mul(4)
                    .max(PER_BLOCK)
                    .min(MAX_OUTPUT)
            });
        let cap = data
            .len()
            .saturating_mul(24)
            .max(initial_budget)
            .min(MAX_OUTPUT);
        let count = self.bits.len();
        let mut carry = EpochState {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free: mem::take(&mut self.free_buffers),
            failed: false,
            need: 0,
        };
        let mut at = 0usize;
        let mut end = initial_budget.max(1).min(cap);
        loop {
            let Some(slice) = access(base.checked_add(end)?) else {
                self.recycle_buffers(carry.free, carry.pending);
                return None;
            };
            let epoch_len = end - at;
            let res = self.run_epoch(
                data,
                carry.rebind(&mut slice[base + at..base + end]),
                active_workers,
            );
            match res {
                Ok(st) => {
                    at += epoch_len - st.tail.len();
                    *dirty_out = (*dirty_out).max(at);
                    let need = st.need;
                    if need == 0 {
                        self.recycle_buffers(st.free, st.pending);
                        return Some(at);
                    }
                    if need > cap.saturating_sub(at) {
                        self.recycle_buffers(st.free, st.pending);
                        return None;
                    }
                    carry = st.rebind(&mut []);
                    let advance = STEP.min(at.saturating_add(need)).max(need);
                    end = at.saturating_add(advance).min(cap);
                }
                Err(st) => {
                    let written = at + (epoch_len - st.tail.len());
                    *dirty_out = (*dirty_out).max(written);
                    self.recycle_buffers(st.free, st.pending);
                    return None;
                }
            }
        }
    }

    /// Exact sequential fallback appending into `out` (caller's `TruncateOnDrop` guard rolls
    /// back on any error). Reuses `self.seq_scratch` across fallback calls.
    fn fallback_into_vec(&mut self, data: &[u8], out: &mut Vec<u8>) -> Result<usize, Error> {
        let start = out.len();
        let k = self.kernels;
        let s = self
            .seq_scratch
            .get_or_insert_with(Scratch::<open::SeqRouted>::default);
        let mut sc = stream::Scanner::new(stream::SliceSource(data));
        let mut syms = crate::block::SymBuf::default();
        loop {
            match sc.next_compact(syms)? {
                stream::CompactEvent::Block {
                    index,
                    bit,
                    symbols,
                    ..
                } => {
                    decode_routed_block_compact(&symbols, k, s, out).map_err(|kind| Error {
                        kind,
                        block: Some(index),
                        bit: Some(bit),
                    })?;
                    syms = symbols.syms;
                }
                stream::CompactEvent::Done => return Ok(out.len() - start),
            }
        }
    }

    /// Exact sequential fallback writing into a fixed slice `dst` (caller's `ScrubSliceOnDrop`
    /// scrubs on any error or `BufferTooSmall`).
    fn fallback_into_slice(
        &mut self,
        data: &[u8],
        dst: &mut [u8],
        dirty: &mut usize,
    ) -> Result<usize, DecodeSliceError> {
        let k = self.kernels;
        let s = self
            .seq_scratch
            .get_or_insert_with(Scratch::<open::SeqRouted>::default);
        let mut sc = stream::Scanner::new(stream::SliceSource(data));
        let mut syms = crate::block::SymBuf::default();
        let mut block_out = Vec::new();
        let mut pos = 0usize;
        loop {
            match sc.next_compact(syms).map_err(DecodeSliceError::Decode)? {
                stream::CompactEvent::Block {
                    index,
                    bit,
                    symbols,
                    ..
                } => {
                    block_out.clear();
                    decode_routed_block_compact(&symbols, k, s, &mut block_out).map_err(
                        |kind| {
                            DecodeSliceError::Decode(Error {
                                kind,
                                block: Some(index),
                                bit: Some(bit),
                            })
                        },
                    )?;
                    if block_out.len() > dst.len() - pos {
                        return Err(DecodeSliceError::BufferTooSmall);
                    }
                    dst[pos..pos + block_out.len()].copy_from_slice(&block_out);
                    pos += block_out.len();
                    *dirty = (*dirty).max(pos);
                    syms = symbols.syms;
                }
                stream::CompactEvent::Done => return Ok(pos),
            }
        }
    }

    /// Decode a whole `.bz2` slice into a fresh `Vec<u8>`, reusing this decoder's threads and
    /// scratch memory.
    pub fn decode(&mut self, data: &[u8]) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        self.decode_into(data, &mut out)?;
        out.shrink_to_fit();
        Ok(out)
    }

    /// Decode a whole `.bz2` slice, appending verified decoded bytes to `out` and returning
    /// the number of bytes appended.
    ///
    /// On ANY error (or panic unwind), `out` is truncated back to its original length before
    /// the call: unverified bytes are never exposed as valid, and pre-existing bytes in `out`
    /// are preserved untouched.
    pub fn decode_into(&mut self, data: &[u8], out: &mut Vec<u8>) -> Result<usize, Error> {
        let start = out.len();
        let mut guard = TruncateOnDrop {
            out,
            initial_len: start,
            committed: false,
        };
        let mut dirty = 0usize;
        // Direct contiguous placement into `guard.out[start..]`.
        // Note: on a warm `Vec<u8>` cleared by the caller, `resize(end, 0)` zeroes the spare
        // region in safe Rust; see `decode_into_buf` and `decode_into_slice` to avoid even
        // that `memset`.
        let out_ptr: *mut Vec<u8> = guard.out;
        let placed = {
            // Re-borrow strictly within the closure; `try_place_growable` drops each slice
            // before calling `access` again.
            let mut vec_ref: Option<&mut Vec<u8>> = Some(guard.out);
            let _ = out_ptr;
            // Safe growable loop without raw pointers:
            let res = self.decode_into_vec_direct(data, vec_ref.take().unwrap(), start, &mut dirty);
            res
        };
        if let Some(n) = placed {
            guard.out.truncate(start + n);
            guard.committed = true;
            return Ok(n);
        }
        // Reset before exact fallback so no partial speculative bytes remain.
        guard.out.truncate(start);
        let n = self.fallback_into_vec(data, guard.out)?;
        guard.committed = true;
        Ok(n)
    }

    /// Safe direct contiguous placement into `out[start..]`.
    fn decode_into_vec_direct(
        &mut self,
        data: &[u8],
        out: &mut Vec<u8>,
        start: usize,
        dirty_out: &mut usize,
    ) -> Option<usize> {
        self.scan_candidates(data)?;
        if self.bits.is_empty() {
            return contiguous::valid(data, &[], &[]).then_some(0);
        }
        self.populate_levels(data);
        if self.bits.len() == 1 {
            let bit = self.bits[0];
            let level = self.levels[0];
            let mut buf = self.free_buffers.pop().unwrap_or_default();
            let Some(plan) = self.primary.plan(data, bit, level, &mut buf, self.kernels) else {
                self.free_buffers.push(buf);
                return None;
            };
            if !contiguous::valid(data, &self.bits, &[Some(plan)]) {
                self.free_buffers.push(buf);
                return None;
            }
            let target = start.checked_add(plan.len)?;
            if out.is_empty() && out.capacity() == 0 {
                *out = crate::demand_zero::try_zeroed(target)?;
            } else {
                out.try_reserve_exact(target.saturating_sub(out.len())).ok()?;
                out.resize(target, 0);
            }
            *dirty_out = plan.len;
            let res = buf.finish(&mut out[start..target], self.kernels);
            self.free_buffers.push(buf);
            return match res {
                Some(crc) if crc == plan.crc => Some(plan.len),
                _ => None,
            };
        }

        let active_workers = self.threads.min(self.bits.len()).max(1);
        let initial_budget = budget::budget(data, &self.bits, &self.levels, active_workers)
            .map(|b| b.capacity)
            .unwrap_or_else(|| {
                data.len()
                    .saturating_mul(4)
                    .max(PER_BLOCK)
                    .min(MAX_OUTPUT)
            });
        let cap = data
            .len()
            .saturating_mul(24)
            .max(initial_budget)
            .min(MAX_OUTPUT);
        let count = self.bits.len();
        let mut carry = EpochState {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free: mem::take(&mut self.free_buffers),
            failed: false,
            need: 0,
        };
        let mut at = 0usize;
        let mut end = initial_budget.max(1).min(cap);
        loop {
            let target = start.checked_add(end)?;
            if out.is_empty() && out.capacity() == 0 {
                let Some(z) = crate::demand_zero::try_zeroed(target) else {
                    self.recycle_buffers(carry.free, carry.pending);
                    return None;
                };
                *out = z;
            } else {
                if out.try_reserve_exact(target.saturating_sub(out.len())).is_err() {
                    self.recycle_buffers(carry.free, carry.pending);
                    return None;
                }
                out.resize(target, 0);
            }
            let epoch_len = end - at;
            let res = self.run_epoch(
                data,
                carry.rebind(&mut out[start + at..start + end]),
                active_workers,
            );
            match res {
                Ok(st) => {
                    at += epoch_len - st.tail.len();
                    *dirty_out = (*dirty_out).max(at);
                    let need = st.need;
                    if need == 0 {
                        self.recycle_buffers(st.free, st.pending);
                        return Some(at);
                    }
                    if need > cap.saturating_sub(at) {
                        self.recycle_buffers(st.free, st.pending);
                        return None;
                    }
                    carry = st.rebind(&mut []);
                    let advance = STEP.min(at.saturating_add(need)).max(need);
                    end = at.saturating_add(advance).min(cap);
                }
                Err(st) => {
                    let written = at + (epoch_len - st.tail.len());
                    *dirty_out = (*dirty_out).max(written);
                    self.recycle_buffers(st.free, st.pending);
                    return None;
                }
            }
        }
    }

    /// Decode a whole `.bz2` slice into a reusable [`OutputBuf`], replacing any previous
    /// verified contents while keeping warm initialized backing memory (zero `memset` and
    /// zero page faults on repeat calls when capacity suffices).
    ///
    /// On ANY error (or panic unwind), `out.as_slice()` is empty (`len() == 0`) and any dirty
    /// prefix written during the attempt is scrubbed to zero.
    pub fn decode_into_buf(&mut self, data: &[u8], out: &mut OutputBuf) -> Result<usize, Error> {
        out.valid_len = 0;
        let mut guard = OutputBufGuard {
            out,
            dirty: 0,
            committed: false,
        };
        if let Some(n) = self.decode_into_output_buf_direct(data, guard.out, &mut guard.dirty) {
            guard.out.valid_len = n;
            guard.committed = true;
            return Ok(n);
        }
        // Scrub speculative writes before exact fallback.
        let scrub = guard.dirty.min(guard.out.buf.len());
        guard.out.buf[..scrub].fill(0);
        guard.dirty = 0;
        // Exact fallback into a temporary or directly into `buf` (keeping `valid_len = 0` until
        // done).
        let mut tmp = Vec::new();
        let n = self.fallback_into_vec(data, &mut tmp)?;
        if guard.out.buf.len() < n {
            guard.out.buf = tmp;
        } else {
            guard.out.buf[..n].copy_from_slice(&tmp);
        }
        guard.out.valid_len = n;
        guard.committed = true;
        Ok(n)
    }

    fn decode_into_output_buf_direct(
        &mut self,
        data: &[u8],
        out: &mut OutputBuf,
        dirty_out: &mut usize,
    ) -> Option<usize> {
        self.scan_candidates(data)?;
        if self.bits.is_empty() {
            return contiguous::valid(data, &[], &[]).then_some(0);
        }
        self.populate_levels(data);
        if self.bits.len() == 1 {
            let bit = self.bits[0];
            let level = self.levels[0];
            let mut buf = self.free_buffers.pop().unwrap_or_default();
            let Some(plan) = self.primary.plan(data, bit, level, &mut buf, self.kernels) else {
                self.free_buffers.push(buf);
                return None;
            };
            if !contiguous::valid(data, &self.bits, &[Some(plan)]) {
                self.free_buffers.push(buf);
                return None;
            }
            if out.ensure_initialized(plan.len).is_none() {
                self.free_buffers.push(buf);
                return None;
            }
            *dirty_out = plan.len;
            let res = buf.finish(&mut out.buf[..plan.len], self.kernels);
            self.free_buffers.push(buf);
            return match res {
                Some(crc) if crc == plan.crc => Some(plan.len),
                _ => None,
            };
        }

        let active_workers = self.threads.min(self.bits.len()).max(1);
        let initial_budget = budget::budget(data, &self.bits, &self.levels, active_workers)
            .map(|b| b.capacity)
            .unwrap_or_else(|| {
                data.len()
                    .saturating_mul(4)
                    .max(PER_BLOCK)
                    .min(MAX_OUTPUT)
            });
        let cap = data
            .len()
            .saturating_mul(24)
            .max(initial_budget)
            .min(MAX_OUTPUT);
        let count = self.bits.len();
        let mut carry = EpochState {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free: mem::take(&mut self.free_buffers),
            failed: false,
            need: 0,
        };
        let mut at = 0usize;
        let mut end = initial_budget.max(1).min(cap);
        loop {
            if out.ensure_initialized(end).is_none() {
                self.recycle_buffers(carry.free, carry.pending);
                return None;
            }
            let epoch_len = end - at;
            let res = self.run_epoch(data, carry.rebind(&mut out.buf[at..end]), active_workers);
            match res {
                Ok(st) => {
                    at += epoch_len - st.tail.len();
                    *dirty_out = (*dirty_out).max(at);
                    let need = st.need;
                    if need == 0 {
                        self.recycle_buffers(st.free, st.pending);
                        return Some(at);
                    }
                    if need > cap.saturating_sub(at) {
                        self.recycle_buffers(st.free, st.pending);
                        return None;
                    }
                    carry = st.rebind(&mut []);
                    let advance = STEP.min(at.saturating_add(need)).max(need);
                    end = at.saturating_add(advance).min(cap);
                }
                Err(st) => {
                    let written = at + (epoch_len - st.tail.len());
                    *dirty_out = (*dirty_out).max(written);
                    self.recycle_buffers(st.free, st.pending);
                    return None;
                }
            }
        }
    }

    /// Decode a whole `.bz2` slice directly into a caller-supplied `&mut [u8]` slice,
    /// returning the exact verified byte count `n` (so `&dst[..n]` is valid).
    ///
    /// On ANY error (`DecodeSliceError::BufferTooSmall` or `DecodeSliceError::Decode`, or
    /// panic unwind), every byte written into `dst` during the attempt is scrubbed to zero:
    /// unverified bytes are never exposed as valid.
    pub fn decode_into_slice(
        &mut self,
        data: &[u8],
        dst: &mut [u8],
    ) -> Result<usize, DecodeSliceError> {
        let mut guard = ScrubSliceOnDrop {
            dst,
            dirty: 0,
            committed: false,
        };
        match self.try_place_into_slice(data, guard.dst) {
            SliceAttempt::Ok(n) => {
                guard.committed = true;
                Ok(n)
            }
            SliceAttempt::TooSmall { dirty } => {
                guard.dirty = dirty;
                Err(DecodeSliceError::BufferTooSmall)
            }
            SliceAttempt::Fallback { dirty } => {
                // Scrub speculative bytes before exact fallback.
                let n_scrub = dirty.min(guard.dst.len());
                guard.dst[..n_scrub].fill(0);
                guard.dirty = 0;
                let n = self.fallback_into_slice(data, guard.dst, &mut guard.dirty)?;
                guard.committed = true;
                Ok(n)
            }
        }
    }
}

/// Stateless (one-shot) decode into a caller-supplied `&mut [u8]` slice using `threads`
/// fresh scoped threads and fresh scratch memory (zero CPU-specific gates, strict error
/// scrubbing). Used to isolate caller-buffer reuse from reusable decoder state.
pub fn decode_into_slice_fresh(
    data: &[u8],
    dst: &mut [u8],
    threads: usize,
) -> Result<usize, DecodeSliceError> {
    let threads = threads.max(1);
    let mut guard = ScrubSliceOnDrop {
        dst,
        dirty: 0,
        committed: false,
    };
    let k = Kernels::detect();
    // Run stateless speculative placement (fresh threads + fresh Decoder/Buffer, no CPU gate).
    if let Some(bits) = if threads == 1 || data.len() < PARALLEL_SCAN_MIN_BYTES {
        let mut v = Vec::new();
        let last = last_probe(data.len());
        let mut ok = (data.len() as u64).checked_mul(8).is_some();
        let mut start = 0usize;
        while ok && start < last {
            let end = (start + (64 << 10)).min(last);
            find_blocks(data, start, end, &mut v);
            if v.len() > MAX_BLOCKS {
                ok = false;
            }
            start = end;
        }
        ok.then_some(v)
    } else {
        contiguous::candidates(data, threads)
    } {
        if bits.is_empty() {
            if contiguous::valid(data, &[], &[]) {
                guard.committed = true;
                return Ok(0);
            }
        } else {
            let mut level = 9u32;
            let levels: Vec<u32> = bits
                .iter()
                .map(|&bit| {
                    if let Some(l) = header_level(data, bit) {
                        level = l;
                    }
                    level
                })
                .collect();
            let active = threads.min(bits.len()).max(1);
            let count = bits.len();
            let size = guard.dst.len();
            let epoch_pool = EpochPool {
                state: Mutex::new(EpochState {
                    next: 0,
                    front: 0,
                    tail: &mut *guard.dst,
                    plans: vec![None; count],
                    pending: (0..count).map(|_| None).collect(),
                    free: Vec::new(),
                    failed: false,
                    need: 0,
                }),
                moved: Condvar::new(),
                window: active * WINDOW_PER_WORKER,
            };
            let run = || {
                let mut dec = Decoder::default();
                if !matches!(
                    catch_unwind(AssertUnwindSafe(|| {
                        epoch_pool.run_worker(data, &bits, &levels, k, &mut dec)
                    })),
                    Ok(Some(()))
                ) {
                    epoch_pool.cancel();
                }
            };
            std::thread::scope(|s| {
                for _ in 1..active {
                    if std::thread::Builder::new().spawn_scoped(s, run).is_err() {
                        epoch_pool.cancel();
                        return;
                    }
                }
                run();
            });
            let st = epoch_pool
                .state
                .into_inner()
                .unwrap_or_else(|e| e.into_inner());
            let written = size - st.tail.len();
            guard.dirty = written;
            if !st.failed {
                if st.need > 0 {
                    return Err(DecodeSliceError::BufferTooSmall);
                }
                if st.front == count && contiguous::valid(data, &bits, &st.plans) {
                    guard.committed = true;
                    return Ok(written);
                }
            }
            // Scrub partial speculative writes before exact fallback.
            guard.dst[..written].fill(0);
            guard.dirty = 0;
        }
    }
    // Exact sequential fallback.
    let mut s = Scratch::<open::SeqRouted>::default();
    let mut sc = stream::Scanner::new(stream::SliceSource(data));
    let mut syms = crate::block::SymBuf::default();
    let mut block_out = Vec::new();
    let mut pos = 0usize;
    loop {
        match sc.next_compact(syms).map_err(DecodeSliceError::Decode)? {
            stream::CompactEvent::Block {
                index,
                bit,
                symbols,
                ..
            } => {
                block_out.clear();
                decode_routed_block_compact(&symbols, k, &mut s, &mut block_out).map_err(|kind| {
                    DecodeSliceError::Decode(Error {
                        kind,
                        block: Some(index),
                        bit: Some(bit),
                    })
                })?;
                if block_out.len() > guard.dst.len() - pos {
                    return Err(DecodeSliceError::BufferTooSmall);
                }
                guard.dst[pos..pos + block_out.len()].copy_from_slice(&block_out);
                pos += block_out.len();
                guard.dirty = pos;
                syms = symbols.syms;
            }
            stream::CompactEvent::Done => {
                guard.committed = true;
                return Ok(pos);
            }
        }
    }
}

/// Stateless (one-shot) ungated direct-placement decode returning a fresh `Vec<u8>`.
/// Used in benchmarks (`B1_fresh_direct`) to isolate ungated direct placement from reuse.
pub fn decode_direct_fresh(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    let threads = threads.max(1);
    if let Some((out, _)) =
        contiguous::budget::attempt_budget(data, threads, contiguous::MAX_OUTPUT)
    {
        return Ok(out);
    }
    crate::decode_parallel_shaped(data, threads, crate::whole::Shape::for_input(data.len()))
}

// Keep `try_place_growable` from warning if unused.
#[allow(dead_code)]
fn _keep_unused_check() {
    let _ = ParallelDecoder::try_place_growable::<fn(usize) -> Option<&'static mut [u8]>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn bzip2(raw: &[u8], level: &str) -> Vec<u8> {
        let mut child = Command::new("bzip2")
            .args([level, "-c"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn bzip2");
        child.stdin.take().unwrap().write_all(raw).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        out.stdout
    }

    fn make_text(len: usize) -> Vec<u8> {
        let words = [
            b"the ".as_slice(),
            b"quick ",
            b"brown ",
            b"fox ",
            b"jumps ",
            b"over ",
            b"lazy ",
            b"dogs ",
            b"reusable ",
            b"memory ",
            b"buffer\n",
        ];
        let mut out = Vec::with_capacity(len);
        let mut s = 0x1234_5678_9abc_def0u64;
        while out.len() < len {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            out.extend_from_slice(words[(s as usize) % words.len()]);
        }
        out.truncate(len);
        out
    }

    fn make_noise(len: usize) -> Vec<u8> {
        let mut s = 0xdead_beef_cafe_babeu64;
        (0..len)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                s as u8
            })
            .collect()
    }

    #[test]
    fn exact_across_single_multi_block_multi_stream_empty_and_reuse() {
        let empty_bz = bzip2(&[], "-9");
        let small_raw = make_text(25_000);
        let small_bz = bzip2(&small_raw, "-9");
        let multi_raw = [make_text(180_000), make_noise(150_000)].concat();
        let multi_bz = bzip2(&multi_raw, "-1"); // >= 4 blocks
        let mut multistream_bz = bzip2(&small_raw, "-1");
        multistream_bz.extend_from_slice(&empty_bz);
        multistream_bz.extend_from_slice(&multi_bz);
        let multistream_raw = [small_raw.as_slice(), multi_raw.as_slice()].concat();

        let cases: &[(&str, &[u8], &[u8])] = &[
            ("empty", &empty_bz, &[]),
            ("small-1blk", &small_bz, &small_raw),
            ("multi-blk", &multi_bz, &multi_raw),
            ("multi-stream", &multistream_bz, &multistream_raw),
        ];

        for threads in [1, 2, 4] {
            let mut dec = ParallelDecoder::new(threads);
            let mut vec_buf = Vec::new();
            let mut out_buf = OutputBuf::new();
            let mut slice_buf = vec![0xAAu8; multistream_raw.len() + 64];

            // Run 2 full rounds on the same decoder and buffers to exercise cold + warm reuse.
            for round in 0..2 {
                for &(name, bz, want) in cases {
                    // 1. decode (fresh Vec)
                    let got = dec.decode(bz).unwrap();
                    assert_eq!(got, want, "decode {name} t={threads} r={round}");

                    // 2. decode_into (reused Vec, with pre-existing prefix preserved)
                    vec_buf.clear();
                    vec_buf.extend_from_slice(b"PREFIX:");
                    let n = dec.decode_into(bz, &mut vec_buf).unwrap();
                    assert_eq!(n, want.len(), "decode_into len {name}");
                    assert_eq!(&vec_buf[..7], b"PREFIX:");
                    assert_eq!(&vec_buf[7..], want, "decode_into bytes {name}");

                    // 3. decode_into_buf (OutputBuf)
                    let n = dec.decode_into_buf(bz, &mut out_buf).unwrap();
                    assert_eq!(n, want.len(), "decode_into_buf len {name}");
                    assert_eq!(out_buf.as_slice(), want, "decode_into_buf bytes {name}");

                    // 4. decode_into_slice (&mut [u8])
                    slice_buf.fill(0xCC);
                    let n = dec.decode_into_slice(bz, &mut slice_buf).unwrap();
                    assert_eq!(n, want.len(), "decode_into_slice len {name}");
                    assert_eq!(&slice_buf[..n], want, "decode_into_slice bytes {name}");
                    assert!(slice_buf[n..].iter().all(|&b| b == 0xCC));

                    // 5. stateless decode_into_slice_fresh
                    slice_buf.fill(0xDD);
                    let n = decode_into_slice_fresh(bz, &mut slice_buf, threads).unwrap();
                    assert_eq!(n, want.len());
                    assert_eq!(&slice_buf[..n], want);
                }
            }
            dec.shrink_to_fit();
            out_buf.shrink_to_fit();
            // Still works after shrink_to_fit!
            assert_eq!(dec.decode(&multi_bz).unwrap(), multi_raw);
        }
    }

    #[test]
    fn adversarial_errors_never_expose_unverified_bytes() {
        let raw = make_text(450_000);
        let bz = bzip2(&raw, "-1"); // 5 blocks -> exercises parallel speculative writes!

        // Build diverse adversarial inputs:
        let mut corrupt_mid_block = bz.clone();
        corrupt_mid_block[bz.len() / 2] ^= 0xFF;

        let mut bad_combined_crc = bz.clone();
        let n = bad_combined_crc.len();
        bad_combined_crc[n - 2] ^= 0x01; // Flip bit in final stream combined CRC!

        let truncated = bz[..bz.len() - 5].to_vec();
        let truncated_mid = bz[..bz.len() / 2].to_vec();

        let mut trailing = bz.clone();
        trailing.extend_from_slice(b"GARBAGE");

        let bad_inputs: Vec<(&str, Vec<u8>)> = vec![
            ("empty-input", vec![]),
            ("not-bz2", b"hello world".to_vec()),
            ("header-only", b"BZh9".to_vec()),
            ("corrupt-mid-block", corrupt_mid_block),
            ("bad-combined-crc", bad_combined_crc),
            ("truncated-tail", truncated),
            ("truncated-mid", truncated_mid),
            ("trailing-garbage", trailing),
        ];

        for threads in [1, 4] {
            let mut dec = ParallelDecoder::new(threads);
            let mut vec_buf = Vec::new();
            let mut out_buf = OutputBuf::new();
            // Prime buffers with a valid decode first so they hold real data/capacity.
            assert_eq!(dec.decode_into(&bz, &mut vec_buf).unwrap(), raw.len());
            assert_eq!(dec.decode_into_buf(&bz, &mut out_buf).unwrap(), raw.len());

            for (name, bad) in &bad_inputs {
                let expected_err = crate::decode(bad).unwrap_err();

                // 1. decode returns exact error
                assert_eq!(
                    dec.decode(bad).unwrap_err(),
                    expected_err,
                    "decode error mismatch on {name} t={threads}"
                );

                // 2. decode_into preserves pre-existing prefix and NEVER advances len past it
                vec_buf.clear();
                vec_buf.extend_from_slice(b"KEEP_ME");
                let err = dec.decode_into(bad, &mut vec_buf).unwrap_err();
                assert_eq!(err, expected_err, "decode_into error mismatch on {name}");
                assert_eq!(
                    vec_buf.as_slice(),
                    b"KEEP_ME",
                    "decode_into exposed unverified bytes on {name}!"
                );

                // 3. decode_into_buf resets valid_len to 0 and scrubs dirty prefix
                let err = dec.decode_into_buf(bad, &mut out_buf).unwrap_err();
                assert_eq!(err, expected_err, "decode_into_buf error mismatch on {name}");
                assert!(
                    out_buf.is_empty(),
                    "decode_into_buf exposed non-empty slice on {name}!"
                );
                assert_eq!(out_buf.as_slice(), &[]);

                // 4. decode_into_slice returns exact error AND scrubs every written byte to 0
                let mut slice_buf = vec![0xEEu8; raw.len() + 128];
                let err = dec.decode_into_slice(bad, &mut slice_buf).unwrap_err();
                assert_eq!(
                    err,
                    DecodeSliceError::Decode(expected_err.clone()),
                    "decode_into_slice error mismatch on {name}"
                );
                // Verify NO chunk of valid plaintext from `raw` survived in `slice_buf`!
                assert!(
                    !slice_buf.windows(32).any(|w| w == &raw[..32]),
                    "decode_into_slice left unverified plaintext bytes in dst on {name}!"
                );

                // 5. stateless decode_into_slice_fresh also scrubs & matches error
                let mut slice_buf2 = vec![0xEEu8; raw.len() + 128];
                let err2 = decode_into_slice_fresh(bad, &mut slice_buf2, threads).unwrap_err();
                assert_eq!(err2, DecodeSliceError::Decode(expected_err));
                assert!(
                    !slice_buf2.windows(32).any(|w| w == &raw[..32]),
                    "decode_into_slice_fresh left unverified plaintext bytes on {name}!"
                );
            }

            // 6. BufferTooSmall also scrubs any partially written prefix!
            for cap in [0, 1, 1024, raw.len() / 2, raw.len() - 1] {
                let mut short = vec![0xEEu8; cap];
                let err = dec.decode_into_slice(&bz, &mut short).unwrap_err();
                assert_eq!(
                    err,
                    DecodeSliceError::BufferTooSmall,
                    "expected BufferTooSmall for cap={cap} t={threads}"
                );
                if cap >= 32 {
                    assert!(
                        !short.windows(32).any(|w| w == &raw[..32]),
                        "BufferTooSmall left unverified plaintext in dst for cap={cap}"
                    );
                }
            }

            // 7. Decoder remains completely healthy and reusable after all errors!
            assert_eq!(dec.decode(&bz).unwrap(), raw);
        }
    }

    #[test]
    fn scoped_pool_handles_worker_and_caller_panics_safely() {
        let mut pool = ScopedPool::new(3);
        let mut primary = Decoder::default();
        // Worker panic is caught cleanly and pool stays usable.
        pool.execute(4, &mut primary, |id, _| {
            if id == 2 {
                panic!("simulated worker panic");
            }
        });
        // Caller panic unwinds through FinishGuard after joining all workers.
        let r = catch_unwind(AssertUnwindSafe(|| {
            pool.execute(4, &mut primary, |id, _| {
                if id == 0 {
                    panic!("simulated caller panic");
                }
            });
        }));
        assert!(r.is_err());
        // Pool is still completely functional after both panics!
        let counter = std::sync::atomic::AtomicUsize::new(0);
        pool.execute(4, &mut primary, |_, _| {
            counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        assert_eq!(counter.load(std::sync::atomic::Ordering::Relaxed), 4);
    }

    #[test]
    fn high_expansion_rle_and_late_second_stream_crc_failure() {
        fn assert_send<T: Send>() {}
        assert_send::<ParallelDecoder>();
        assert_send::<OutputBuf>();
        assert_send::<DecodeSliceError>();

        // Single block expanding past 900 KiB via RLE1
        let big_rle = vec![b'Z'; 1_250_000];
        let big_rle_bz = bzip2(&big_rle, "-9");

        let mut dec = ParallelDecoder::new(4);
        assert_eq!(dec.decode(&big_rle_bz).unwrap(), big_rle);

        let mut obuf = OutputBuf::new();
        assert_eq!(dec.decode_into_buf(&big_rle_bz, &mut obuf).unwrap(), big_rle.len());
        assert_eq!(obuf.as_slice(), big_rle.as_slice());

        // Two concatenated streams where stream 1 is valid (300 KB) and stream 2 has a bad
        // combined CRC at the very end: stream 1's bytes MUST NOT be exposed as valid!
        let s1_raw = make_text(300_000);
        let s2_raw = make_text(180_000);
        let mut two = bzip2(&s1_raw, "-1");
        let mut s2 = bzip2(&s2_raw, "-1");
        let s2_len = s2.len();
        s2[s2_len - 1] ^= 0x80; // Corrupt stream 2 combined CRC
        two.extend_from_slice(&s2);

        let want_err = crate::decode(&two).unwrap_err();
        assert!(matches!(want_err.kind, crate::ErrorKind::StreamCrc { .. }));

        let mut v = b"SAFE_PREFIX".to_vec();
        assert_eq!(dec.decode_into(&two, &mut v).unwrap_err(), want_err);
        assert_eq!(v.as_slice(), b"SAFE_PREFIX");

        assert_eq!(dec.decode_into_buf(&two, &mut obuf).unwrap_err(), want_err);
        assert!(obuf.is_empty());

        let mut slice = vec![0xCCu8; s1_raw.len() + s2_raw.len() + 64];
        assert_eq!(
            dec.decode_into_slice(&two, &mut slice).unwrap_err(),
            DecodeSliceError::Decode(want_err)
        );
        assert!(
            !slice.windows(32).any(|w| w == &s1_raw[..32]),
            "stream 1 plaintext survived in slice after stream 2 combined CRC failure!"
        );
    }
}
