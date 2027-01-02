//! The block-parallel streaming decoder: compressed bytes written in (`StreamDecoder::write`, from
//! any thread, blocking while the input queued is full), decoded bytes read out in order
//! (`StreamDecoder::read`). Like lbzip2's, its parallelism is across blocks:
//!
//! - a **scanner** thread reads the stream in order (stream.rs): each block's header and
//!   Huffman-coded symbols (the one phase that must be sequential: a block's end is
//!   known only once they are read), and each stream's end and combined CRC;
//! - `threads` **workers** finish a block each (move-to-front, the inverse BWT, RLE1 and
//!   the block's CRC: `decode_block`);
//! - the **reader** takes the blocks in order.
//!
//! **Memory is bounded:** at most `slots` blocks are between the scanner and the reader
//! (read, being decoded, or decoded and not yet read), the scanner waiting for a slot
//! before it reads the next. A slot holds a block's symbols (1.8 MB at most) and its
//! decoded bytes (about 1 MB of JSON; at most ~46 MB for a block of runs only); each
//! worker keeps ~7 MB of buffers; the input held is the chunks queued (`INPUT_QUEUE`) and
//! the scanner's window (a chunk, and the one after it at a chunk's end). Buffers are
//! reused from block to block, not allocated each time. The plain workers' decoder also
//! caps the decoded bytes waiting for the reader (`READY_BYTES`): past them, both the
//! scanner and the workers stay within `Cap::floor` blocks (`threads + 2`) ahead of the
//! reader, and the recycled output pool (`free_out`) is bounded in bytes so high-expansion
//! run-only blocks cannot inflate peak memory up to `slots` buffers.
//!
//! **The plain workers' handoff** (`worker`): a block's job comes off a queue (`Jobs`) that
//! wakes one waiting worker; the block is inverted straight into a buffer of its own, which
//! becomes its decoded bytes, its RLE1 undone in place (`decode_owned`), its symbols' buffer
//! handed back as soon as its rows are known; the decoded blocks wait in a ring of the
//! window's slots (`Ready`), and the reader, the scanner and cap-gated workers each wait on
//! a condition of their own, woken only by what they wait for.
//!
//! **Errors come in order:** a block's error is the reader's once every block before it
//! is read, so the bytes read before an error are exactly the stream's up to that block.
//! A worker's panic (a bug, never the input's doing by design) is caught and becomes an
//! error, so a bad input can only ever end the decode with an error.

use super::block::{CompactSymbols, SymBuf};
use super::stream::{CompactEvent, Scanner, Source};
use super::{Error, ErrorKind, Kernels, Scratch};
use std::collections::{BTreeMap, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

/// Input chunks queued for the scanner (the split writes 8 MB at a time)
pub(crate) const INPUT_QUEUE: usize = 2;
/// The blocks in flight a thread where the caller gives no window (`BzReader::parallel`,
/// `decode_parallel`): how far the scanner may run ahead of the reader
pub const SLOTS_PER_THREAD: usize = 4;
/// Bytes the scanner's window keeps behind it before it drops them
pub(crate) const COMPACT: usize = 4 << 20;

/// A mark on the decoder's timeline (src/trace.rs), with the `trace` feature only
macro_rules! mark {
    ($kind:ident) => {
        #[cfg(feature = "trace")]
        crate::trace::mark(crate::trace::Kind::$kind, crate::trace::NONE);
    };
    ($kind:ident, $place:expr) => {
        #[cfg(feature = "trace")]
        crate::trace::mark(crate::trace::Kind::$kind, $place);
    };
    // (with two sizes, in bytes: in use and reserved)
    ($kind:ident, $place:expr, $len:expr, $cap:expr) => {
        #[cfg(feature = "trace")]
        crate::trace::mark_sized(crate::trace::Kind::$kind, $place, $len as u64, $cap as u64);
    };
}

/// A block to finish: its place in the stream, its first bit, its compact symbols
type Job = (u64, u64, CompactSymbols);

/// The decoded bytes the plain workers' decoder keeps ready and unread before its scanner
/// waits (`StreamDecoder::with_inverse`; `Shared::cap`): past them, the scanner runs only
/// `Cap::floor` blocks ahead of the reader, not the window's `slots`
pub const READY_BYTES: usize = 12 << 20;

/// The blocks of rows from which a worker's block takes a buffer from the pool
/// (`State::free_out`), and the reader returns one to it: smaller blocks take a buffer of
/// their own, so a pooled buffer is never shortened by one (which the next full block would
/// fill back with zeros)
const POOLED_FROM: usize = 64 << 10;

/// The ready blocks' cap (`READY_BYTES`): the bytes, and the blocks in flight it never
/// stops the scanner below (the workers, and 2 more queued for them)
#[derive(Clone, Copy, Debug)]
struct Cap {
    bytes: usize,
    floor: u64,
}

/// A decoded block (or its error)
type Res = Result<crate::BlockOutput, Error>;

/// The decoded blocks (or errors) not yet read, by their place in the stream: a ring of
/// the window's slots (place p in slot p mod its length) and, for a place whose slot is
/// held by another, a map. Every place in it is between `taken` and `taken + slots` (the
/// scanner issues a place only within the window, and the reader takes them in order), so
/// the map stays empty; it is there so that no order of inserts could lose a block. Its
/// decoded bytes are counted (`bytes`), for the scanner's cap.
struct Ready {
    ring: Vec<Option<(u64, Res)>>,
    over: BTreeMap<u64, Res>,
    len: usize,
    bytes: usize,
}

impl Ready {
    fn new(slots: u64) -> Ready {
        let n = (slots.max(1) as usize).next_power_of_two();
        Ready {
            ring: (0..n).map(|_| None).collect(),
            over: BTreeMap::new(),
            len: 0,
            bytes: 0,
        }
    }

    fn slot(&self, place: u64) -> usize {
        (place as usize) & (self.ring.len() - 1)
    }

    fn size(r: &Res) -> usize {
        r.as_ref().map_or(0, crate::BlockOutput::mem_bytes)
    }

    /// `place`'s block in (replacing any it had, as a map's insert does)
    fn insert(&mut self, place: u64, res: Res) {
        let _ = self.remove(&place);
        self.bytes += Self::size(&res);
        self.len += 1;
        let i = self.slot(place);
        if self.ring[i].is_none() {
            self.ring[i] = Some((place, res));
        } else {
            self.over.insert(place, res);
        }
    }

    fn remove(&mut self, place: &u64) -> Option<Res> {
        let i = self.slot(*place);
        let res = if self.ring[i].as_ref().is_some_and(|(p, _)| p == place) {
            self.ring[i].take().map(|(_, r)| r)
        } else {
            self.over.remove(place)
        }?;
        self.len -= 1;
        self.bytes -= Self::size(&res);
        Some(res)
    }

    #[cfg(test)]
    fn get(&self, place: &u64) -> Option<&Res> {
        match &self.ring[self.slot(*place)] {
            Some((p, r)) if p == place => Some(r),
            _ => self.over.get(place),
        }
    }

    /// Its blocks, by place
    #[cfg(test)]
    fn iter(&self) -> impl Iterator<Item = (&u64, &Res)> {
        let mut v: Vec<(&u64, &Res)> = self
            .ring
            .iter()
            .flatten()
            .map(|(p, r)| (p, r))
            .chain(self.over.iter())
            .collect();
        v.sort_by_key(|(p, _)| **p);
        v.into_iter()
    }

    #[cfg(test)]
    fn keys(&self) -> impl Iterator<Item = &u64> {
        self.iter().map(|(p, _)| p)
    }

    fn clear(&mut self) {
        self.ring.iter_mut().for_each(|s| *s = None);
        self.over.clear();
        self.len = 0;
        self.bytes = 0;
    }
}

/// The jobs between the scanner and the workers: a queue and its condition, a waiting
/// worker woken one at a time, and only while one waits
#[derive(Default)]
struct Jobs {
    q: Mutex<JobQueue>,
    cv: Condvar,
}

#[derive(Default)]
struct JobQueue {
    q: VecDeque<Job>,
    /// the scanner has ended: no job comes after those queued
    closed: bool,
    /// workers waiting for a job
    waiting: usize,
}

impl Jobs {
    fn lock(&self) -> std::sync::MutexGuard<'_, JobQueue> {
        self.q.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self, job: Job) {
        let mut q = self.lock();
        q.q.push_back(job);
        let wake = q.waiting > 0;
        drop(q);
        if wake {
            self.cv.notify_one();
        }
    }

    /// The next job, waiting for one; None once the queue is closed and empty
    fn recv(&self) -> Option<Job> {
        let mut q = self.lock();
        loop {
            if let Some(j) = q.q.pop_front() {
                return Some(j);
            }
            if q.closed {
                return None;
            }
            q.waiting += 1;
            q = self.cv.wait(q).unwrap_or_else(|e| e.into_inner());
            q.waiting -= 1;
        }
    }

    /// The next job if one is queued, without waiting (None too if the queue's lock is
    /// held)
    fn try_recv(&self) -> Option<Job> {
        use std::sync::TryLockError;
        let mut q = match self.q.try_lock() {
            Ok(q) => q,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        q.q.pop_front()
    }

    fn close(&self) {
        self.lock().closed = true;
        self.cv.notify_all();
    }
}

/// Where the scanner sends its jobs: the plain workers' queue (`Jobs`, closed when the
/// scanner ends, however it ends), or the service core's channel
trait JobSink {
    /// Whether the job was taken (false: no one is left to take it)
    fn send_job(&self, job: Job) -> bool;
}

impl JobSink for std::sync::mpsc::Sender<Job> {
    fn send_job(&self, job: Job) -> bool {
        self.send(job).is_ok()
    }
}

/// The scanner's end of `Jobs`: the queue closes when it is dropped
struct JobsTx(Arc<Jobs>);

impl JobSink for JobsTx {
    fn send_job(&self, job: Job) -> bool {
        self.0.push(job);
        true
    }
}

impl Drop for JobsTx {
    fn drop(&mut self) {
        self.0.close();
    }
}

struct State {
    /// decoded blocks (or errors) by their place in the stream, not yet read
    ready: Ready,
    /// blocks given a place (the scanner's), and taken by the reader
    issued: u64,
    taken: u64,
    /// the number of places once the scanner has ended (its last perhaps an error)
    end: Option<u64>,
    cancelled: bool,
    /// buffers to reuse: decoded blocks' and symbols', and the input's chunks the scanner is
    /// done with (`StreamDecoder::spare`)
    free_out: Vec<Vec<u8>>,
    /// total capacity in bytes across `free_out`
    free_out_bytes: usize,
    free_syms: Vec<SymBuf>,
    free_in: Vec<Vec<u8>>,
    /// the reader waits for a block (on `Shared::cv`), the scanner for room (on
    /// `Shared::scan_cv`), and cap-gated workers on `Shared::worker_cv`: each is woken only
    /// while it waits, and only by what it waits for
    reader_waiting: bool,
    scanner_waiting: bool,
    workers_waiting: usize,
    /// (testing) the scanner's waits with room in the window: the cap's
    #[cfg(test)]
    capped_waits: u64,
    /// (testing) worker waits behind the ready cap, and high-water marks of ready and pooled
    /// output bytes
    #[cfg(test)]
    worker_capped_waits: u64,
    #[cfg(test)]
    ready_bytes_hwm: usize,
    #[cfg(test)]
    free_out_bytes_hwm: usize,
    /// (testing) output buffers a worker allocated afresh because the pool was empty
    #[cfg(test)]
    fresh_out: u64,
    /// (testing) pool-sized output buffers handed back and freed because the pool was full
    /// (by count or bytes)
    #[cfg(test)]
    discarded_out: u64,
    /// (testing) the most output buffers alive at once: `fresh_out - discarded_out` taken at
    /// each fresh allocation, when the pool is empty, so every one counted is in the window,
    /// in a worker or held by the reader (an upper bound: buffers freed other ways, such as
    /// a cancel's or a small block's, are still counted)
    #[cfg(test)]
    live_out_hwm: u64,
    /// the decode's terminal failure, if it failed as a whole (the service core's outer
    /// unwind, `Hub::fail`): set with `cancelled`, before either is announced, and the
    /// reader's error in place of `Cancelled`
    terminal: Option<Error>,
}

impl State {
    /// (testing) an output buffer allocated afresh: counted, and the high-water mark of the
    /// buffers alive at once raised to it
    /// (Saturating: a pool-sized buffer this count never saw, such as a partial read's
    /// remainder or a caller's `spent`, can be discarded; then the mark undercounts rather
    /// than panics. The recycling tests pass neither.)
    #[cfg(test)]
    fn count_fresh_out(&mut self) {
        self.fresh_out += 1;
        let live = self.fresh_out.saturating_sub(self.discarded_out);
        self.live_out_hwm = self.live_out_hwm.max(live);
    }

    fn new(slots: u64) -> State {
        State {
            ready: Ready::new(slots),
            issued: 0,
            taken: 0,
            end: None,
            cancelled: false,
            free_out: Vec::new(),
            free_out_bytes: 0,
            free_syms: Vec::new(),
            free_in: Vec::new(),
            reader_waiting: false,
            scanner_waiting: false,
            workers_waiting: 0,
            #[cfg(test)]
            capped_waits: 0,
            #[cfg(test)]
            worker_capped_waits: 0,
            #[cfg(test)]
            ready_bytes_hwm: 0,
            #[cfg(test)]
            free_out_bytes_hwm: 0,
            #[cfg(test)]
            fresh_out: 0,
            #[cfg(test)]
            discarded_out: 0,
            #[cfg(test)]
            live_out_hwm: 0,
            terminal: None,
        }
    }

    /// The reader's error once the decode is cancelled: the terminal failure, if the decode
    /// failed as a whole, else `Cancelled`
    fn stopped(&self) -> Error {
        self.terminal
            .clone()
            .unwrap_or_else(|| Error::new(ErrorKind::Cancelled))
    }
}

struct Shared {
    state: Mutex<State>,
    /// the reader's condition: a block at its place, the end, or the decode cancelled
    cv: Condvar,
    /// the scanner's: room in the window (and under the cap), or the decode cancelled
    scan_cv: Condvar,
    /// workers' ready-cap gate: `taken` advanced, `ready.bytes` fell below `cap`, or cancelled
    worker_cv: Condvar,
    /// `State::cancelled`, readable without the lock (a worker skipping its job)
    stopped: AtomicBool,
    /// mirror of `State::ready.bytes` updated under `state`, for lock-free worker fast-path
    ready_bytes: AtomicUsize,
    slots: u64,
    /// the ready blocks' cap, if the decoder has one (the plain workers')
    cap: Option<Cap>,
    /// the pipelined teams' counts (`StreamDecoder::pipeline_counts`): jobs taken by a
    /// leader while its helpers inverted another block, and those of them that failed
    overlapped: AtomicU64,
    overlap_errors: AtomicU64,
    /// testing only: the pipelined team's injected faults, and what they left
    #[cfg(test)]
    faults: Mutex<Faults>,
}

impl Shared {
    fn new(slots: u64, cap: Option<Cap>) -> Shared {
        Shared {
            state: Mutex::new(State::new(slots)),
            cv: Condvar::new(),
            scan_cv: Condvar::new(),
            worker_cv: Condvar::new(),
            stopped: AtomicBool::new(false),
            ready_bytes: AtomicUsize::new(0),
            slots,
            cap,
            overlapped: AtomicU64::new(0),
            overlap_errors: AtomicU64::new(0),
            #[cfg(test)]
            faults: Mutex::default(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        // (a panic while holding the lock is caught where it happens; the state is
        // consistent at every unlock, so a poisoned lock is still usable)
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The decode cancelled (under the lock held as `st`): the ready blocks and pooled output
    /// buffers dropped
    fn cancel_locked(&self, st: &mut State) {
        st.cancelled = true;
        st.ready.clear();
        st.free_out.clear();
        st.free_out_bytes = 0;
        self.ready_bytes.store(0, Ordering::Release);
        self.stopped.store(true, Ordering::Release);
    }

    /// Wake everyone waiting on the state (after a cancel)
    fn wake_all(&self) {
        self.cv.notify_all();
        self.scan_cv.notify_all();
        self.worker_cv.notify_all();
    }

    /// `place`'s block in `ready`, unless the decode is cancelled, under the lock held as
    /// `st`: whether the reader is to be woken for it (it waits for exactly this place)
    fn insert_locked(&self, st: &mut State, place: u64, res: Res) -> bool {
        if st.cancelled {
            return false;
        }
        st.ready.insert(place, res);
        self.ready_bytes.store(st.ready.bytes, Ordering::Release);
        #[cfg(test)]
        {
            st.ready_bytes_hwm = st.ready_bytes_hwm.max(st.ready.bytes);
        }
        st.reader_waiting && place == st.taken
    }

    /// Recycle a decoded output buffer into `free_out` under `st`, bounded by both `slots`
    /// and (when capped) a byte budget so high-expansion run-only buffers (~46 MiB) cannot
    /// accumulate up to `slots` copies while normal ~1 MiB blocks and `threads` active
    /// buffers still recycle without munmap/mmap page-fault thrashing.
    fn push_free_out(&self, st: &mut State, spent: Vec<u8>) {
        let cap = spent.capacity();
        if cap < POOLED_FROM {
            return;
        }
        if st.free_out.len() >= self.slots as usize {
            #[cfg(test)]
            {
                st.discarded_out += 1;
            }
            return;
        }
        if let Some(c) = self.cap {
            let byte_cap = c
                .bytes
                .saturating_add((c.floor as usize).saturating_mul(2 << 20));
            let recycle_floor = c.floor.saturating_sub(2).max(1) as usize;
            if st.free_out_bytes.saturating_add(cap) > byte_cap
                && st.free_out.len() >= recycle_floor
            {
                #[cfg(test)]
                {
                    st.discarded_out += 1;
                }
                return;
            }
        }
        st.free_out_bytes += cap;
        st.free_out.push(spent);
        #[cfg(test)]
        {
            st.free_out_bytes_hwm = st.free_out_bytes_hwm.max(st.free_out_bytes);
        }
    }

    /// Pop a recycled output buffer from `free_out` under `st`, keeping `free_out_bytes` exact.
    fn pop_free_out(st: &mut State) -> Option<Vec<u8>> {
        let v = st.free_out.pop()?;
        st.free_out_bytes -= v.capacity();
        Some(v)
    }

    /// Wait before decoding `place` while unread decoded bytes are at or above `cap.bytes`
    /// and `place` lies past the guaranteed-progress floor `taken + cap.floor`. Because
    /// `Jobs` is strict FIFO in `place`, `taken` was popped before any `place >= taken + floor`
    /// and never blocks here, so forward progress is guaranteed. Returns `false` if cancelled.
    #[cold]
    #[inline(never)]
    fn wait_worker_cap(&self, place: u64, cap: Cap) -> bool {
        let mut st = self.lock();
        while !st.cancelled && st.ready.bytes >= cap.bytes && place >= st.taken + cap.floor {
            #[cfg(test)]
            {
                st.worker_capped_waits += 1;
            }
            st.workers_waiting += 1;
            st = self.worker_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.workers_waiting -= 1;
        }
        !st.cancelled
    }

    /// Whether the scanner must wait before it issues another block: the window full, or
    /// the cap's bytes ready and unread with the cap's floor of blocks in flight
    fn full(&self, st: &State) -> bool {
        let ahead = st.issued - st.taken;
        ahead >= self.slots
            || self
                .cap
                .is_some_and(|c| st.ready.bytes >= c.bytes && ahead >= c.floor)
    }
}

/// A write refused: the input is closed, or the decode has stopped
#[derive(Debug)]
pub struct Stopped;

/// A decoded block lent by [`StreamDecoder::next_block`]: its bytes, in order, without the
/// copy [`StreamDecoder::read`] makes into the caller's buffer. It derefs to `[u8]`.
///
/// Dropping it gives its buffer back to the decoder, whose workers decode a later block
/// into it, so a reader that takes every block this way reuses the same few output buffers
/// (about one a block in flight) instead of allocating, and faulting in, a fresh one per
/// block. Several may be held at once; each returns its buffer when it is dropped. To keep
/// a block's bytes past its guard, copy them (`to_vec`).
pub struct BlockGuard<'a> {
    dec: &'a StreamDecoder,
    bytes: Vec<u8>,
}

impl std::ops::Deref for BlockGuard<'_> {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

impl AsRef<[u8]> for BlockGuard<'_> {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

impl std::fmt::Debug for BlockGuard<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockGuard")
            .field("len", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

impl Drop for BlockGuard<'_> {
    fn drop(&mut self) {
        self.dec.recycle(std::mem::take(&mut self.bytes));
    }
}

pub struct StreamDecoder {
    input: Mutex<Option<SyncSender<Vec<u8>>>>,
    shared: Arc<Shared>,
    handles: Mutex<Vec<JoinHandle<()>>>,
    reader: Mutex<Reader>,
    threads: usize,
    /// its workers are pipelined teams
    pipelined: bool,
    /// its workers' inverse-BWT kernel, by its type's name (`with_inverse`; empty for a
    /// decoder not built by it)
    kernel: &'static str,
    /// the service core's hub, if it is the service core (`service`, or the default at
    /// `SERVICE_PLAN`): for `is_service` and `service_counts`
    hub: Option<Arc<Hub>>,
}

#[derive(Default)]
struct Reader {
    cur: Option<crate::BlockOutput>,
    at: usize,
    failed: Option<Error>,
    done: bool,
}

impl StreamDecoder {
    /// A decoder on `threads` threads (at least 1) with `slots` blocks in flight (at least
    /// `threads`), on kernels `k`, spending them as the cooperative policy plans
    /// (`Plan::for_threads`): `threads` workers of a block each, or, on 6 or more physical
    /// cores, teams sharing each block, with the window scaled to the teams (`window`).
    /// At the measured plan, three teams of three (`PIPELINED_PLAN`), the teams are
    /// pipelined, with park and small (`PIPELINED_LEVERS`); every other plan runs as
    /// `planned` runs it. `planned(Plan::Workers(threads), ..)` is the decoder before the
    /// policy, and `planned(PIPELINED_PLAN, ..)` the three plain teams of three.
    ///
    /// Where the general dispatch admits a cell (`trimmed`: the affinity's shape, its
    /// physical cores, the kernels and an unlimited quota, never the CPU's identity), fewer
    /// workers than the plan's, the window scaled to them (`window`: 4 blocks a worker at 4
    /// a thread asked), the very decoder the measured arms built:
    /// - pinned one CPU a core on exactly the threads asked: at 10, lazy 6/24 (`workers(6,
    ///   24, k, true)`, from 0.5.37; 7/28 before); at 8, lazy 6/24; at 6, lazy 5/20 (from 0.5.7; eager before); at 4,
    ///   lazy 3/12 (`workers(3, 12, k, true)`, from 0.5.26; eager 3/12 before);
    /// - on an affinity of whole cores (every core's SMT siblings, `shared_cores`) of at
    ///   least `SHARED_FROM_CORES` physical cores, at least as many threads asked as cores:
    ///   two workers fewer than the cores, lazy (`shared_workers`: 8/32 on ten cores; 7/28
    ///   before journal §76).
    ///
    /// With two through seven requested workers, an untrimmed default uses
    /// `OpenCells` at the same worker count and window. Explicit and forced
    /// plans keep their own choice of kernel.
    pub fn new(threads: usize, slots: usize, k: Kernels) -> StreamDecoder {
        let threads = threads.max(1);
        let forced = FORCED.with(|c| c.get()).is_some();
        let dec = {
            let plan = Plan::for_threads(threads);
            // at an admitted cell (`trimmed`): fewer workers, the window scaled to them,
            // with the kernel the measured arm held, chosen explicitly (`workers(n, 4n, k,
            // lazy)`), where `Plan::lazy` would give a slot for every letter below 8
            // workers. (The affinity and quota are read only at a cell's thread count and
            // plan.)
            let cell = if forced {
                None
            } else {
                trimmed_here(threads, plan, k)
            };
            if let Some((n, lazy)) = cell {
                Self::workers(n, window(Plan::Workers(n), threads, slots, true), k, lazy)
            } else if plan.open_at_full_count(threads, forced) {
                Self::workers(threads, slots, k, true)
            } else {
                Self::defaulted(plan, window(plan, threads, slots, false), k)
            }
        };
        record_built(&dec);
        dec
    }

    /// Whether this decoder is the service core (`service`)
    #[doc(hidden)]
    pub fn is_service(&self) -> bool {
        self.hub.is_some()
    }

    /// The blocks this decoder keeps in flight (its window, after any scaling to its teams)
    #[doc(hidden)]
    pub fn window(&self) -> u64 {
        self.shared.slots
    }

    /// The service core's counts so far (None for any other decoder): blocks prepared,
    /// inverted on a team's pool, and finished. Research and tests only.
    #[doc(hidden)]
    pub fn service_counts(&self) -> Option<ServiceCounts> {
        self.hub.as_ref().map(|h| h.counts())
    }

    /// The default decoder for `plan` (`new`'s): the pipelined teams with
    /// `PIPELINED_LEVERS` at exactly `PIPELINED_PLAN`, else `planned`
    fn defaulted(plan: Plan, slots: usize, k: Kernels) -> StreamDecoder {
        match plan {
            Plan::Teams { teams, k: team_k } if plan == PIPELINED_PLAN => {
                Self::pipelined_levers(teams, team_k, slots, k, PIPELINED_LEVERS)
            }
            _ => Self::planned(plan, slots, k),
        }
    }

    /// Whether this decoder runs pipelined teams (`pipelined`, `pipelined_levers`, or the
    /// default at `PIPELINED_PLAN`)
    #[doc(hidden)]
    pub fn is_pipelined(&self) -> bool {
        self.pipelined
    }

    /// A decoder spending its threads as `plan` says: production's workers, or teams of
    /// k sharing each block (`bwt::Cooperative`), with `slots` blocks in flight (at least
    /// the plan's workers or teams). The team size is 2, 3 or 4; another runs as that many
    /// production workers.
    pub fn planned(plan: Plan, slots: usize, k: Kernels) -> StreamDecoder {
        use super::bwt::{Cooperative, Segmented};
        let mut dec = match plan {
            // a worker inverts whole blocks, as the calling thread does: Cells, with its
            // admission gates and Segmented fallback; with lazy letters from
            // `LAZY_FROM_THREADS` workers (`Plan::lazy`)
            Plan::Workers(n) => Self::workers(n, slots, k, plan.lazy()),
            Plan::Teams { teams, k: 2 } => Self::with_inverse::<Cooperative<2>>(teams, slots, k),
            Plan::Teams { teams, k: 3 } => Self::with_inverse::<Cooperative<3>>(teams, slots, k),
            Plan::Teams { teams, k: 4 } => Self::with_inverse::<Cooperative<4>>(teams, slots, k),
            Plan::Teams { teams, k: t } => {
                Self::with_inverse::<Segmented>(teams.max(1) * t.max(1), slots, k)
            }
        };
        dec.threads = plan.threads();
        dec
    }

    /// `threads` workers of a block each: if `lazy`, the open kernel on `LazyCells`' admitted
    /// blocks and `LazyCells` elsewhere (`bwt::OpenCells`, from 0.5.7; `LazyCells` alone
    /// before), else Cells with a slot for every letter (`bwt::Cells`).
    /// `planned(Plan::Workers(threads), ..)` chooses between the two (`Plan::lazy`); this is
    /// for a caller that must have one of them, whatever the thread count (the bench arms
    /// that compare them). The output is the same either way.
    #[doc(hidden)]
    pub fn workers(threads: usize, slots: usize, k: Kernels, lazy: bool) -> StreamDecoder {
        use super::bwt::{Cells, OpenCells};
        if lazy {
            Self::workers_with::<OpenCells>(threads, slots, k)
        } else {
            Self::workers_with::<Cells>(threads, slots, k)
        }
    }

    /// `threads` workers of a block each, inverting with `I`, whatever the thread count: as
    /// `workers`, for the bench arms that compare another kernel with the shipped one (the
    /// 12-byte rules arm, `bwt::W12LazyCells`)
    #[doc(hidden)]
    pub fn workers_with<I: super::bwt::InverseBwt + 'static>(
        threads: usize,
        slots: usize,
        k: Kernels,
    ) -> StreamDecoder {
        let mut dec = Self::with_inverse::<I>(threads, slots, k);
        dec.threads = Plan::Workers(threads).threads();
        dec
    }

    /// `new`, with the lazy kernel replaced by `I` wherever production's decoder would
    /// invert with lazy letters, and nothing else changed: the same plan
    /// (`Plan::for_threads`), the same window, the same threads, so that a bench arm built
    /// this way differs from production in the kernel alone (the 12-byte rules arm,
    /// `bwt::W12LazyCells`). That includes `new`'s trimmed lazy workers on the measured i9
    /// (`trimmed`: 6 pinned from 10 threads, 6 unpinned at 10, 7 at 12 and 8 elsewhere from 11, 6 pinned at 8, 5 pinned at 6, the
    /// plan's own 2 to 7 unpinned at 2 to 7, 3 pinned at 4 from 0.5.26). Where production's
    /// decoder is not lazy workers, this is `new`.
    #[doc(hidden)]
    pub fn new_lazy_as<I: super::bwt::InverseBwt + 'static>(
        threads: usize,
        slots: usize,
        k: Kernels,
    ) -> StreamDecoder {
        let threads = threads.max(1);
        let forced = FORCED.with(|c| c.get()).is_some();
        let plan = Plan::for_threads(threads);
        // as `new`: on the measured i9 at a measured cell (`trimmed`), fewer workers, the
        // window scaled to them; an eager cell is `new`'s own decoder
        let cell = if forced {
            None
        } else {
            trimmed_here(threads, plan, k)
        };
        if let Some((_, false)) = cell {
            return Self::new(threads, slots, k);
        }
        if let Some((n, true)) = cell {
            let mut dec =
                Self::workers_with::<I>(n, window(Plan::Workers(n), threads, slots, true), k);
            dec.threads = n;
            record_built(&dec);
            return dec;
        }
        match plan {
            // (the service core and the pipelined teams are never a plan of workers, so
            // `new` would take `planned` here: `workers(n, slots, k, true)`)
            Plan::Workers(n) if plan.lazy() || plan.open_at_full_count(threads, forced) => {
                let w = window(plan, threads, slots, false);
                let mut dec = Self::workers_with::<I>(n, w, k);
                dec.threads = plan.threads();
                record_built(&dec);
                dec
            }
            _ => Self::new(threads, slots, k),
        }
    }

    /// Whether this decoder's workers take the lazy kernels' route (`workers`, a plan of
    /// `LAZY_FROM_THREADS` workers or more, or `new`'s full-count 2–7 or trimmed workers):
    /// `OpenCells`, or `LazyCells` itself (a bench arm's), read from the kernel its workers were
    /// launched with
    #[doc(hidden)]
    pub fn is_lazy(&self) -> bool {
        self.kernel == std::any::type_name::<super::bwt::OpenCells>()
            || self.kernel == std::any::type_name::<super::bwt::LazyCells>()
    }

    /// Research, opt-in (`memory-lever`): production's workers, `threads` of them, each
    /// inverting with Cells' rules staged and stored past the cache, or (`lazy`) with lazy
    /// letters, as `workers` does. Otherwise as `planned(Plan::Workers(threads))`.
    #[cfg(feature = "memory-lever")]
    #[doc(hidden)]
    pub fn lever(threads: usize, slots: usize, k: Kernels, lazy: bool) -> StreamDecoder {
        if lazy {
            return Self::workers(threads, slots, k, true);
        }
        let mut dec = Self::with_inverse::<super::bwt::StagedCells>(threads, slots, k);
        dec.threads = Plan::Workers(threads).threads();
        dec
    }

    /// `new` with the inverse-BWT kernel `I` (bwt::InverseBwt), so the whole decoder can
    /// be timed with each
    pub fn with_inverse<I: super::bwt::InverseBwt + 'static>(
        threads: usize,
        slots: usize,
        k: Kernels,
    ) -> StreamDecoder {
        Self::with_inverse_capped::<I>(threads, slots, k, READY_BYTES)
    }

    /// `with_inverse`, with `cap` decoded bytes ready (unread) in place of `READY_BYTES`
    /// before the scanner keeps to the cap's floor (testing: a cap that binds)
    fn with_inverse_capped<I: super::bwt::InverseBwt + 'static>(
        threads: usize,
        slots: usize,
        k: Kernels,
        cap: usize,
    ) -> StreamDecoder {
        let threads = threads.max(1);
        let cap = Cap {
            bytes: cap,
            floor: threads as u64 + 2,
        };
        let mut dec = Self::launch(threads, slots, Some(cap), move |shared, jobs| {
            worker::<I>(shared, jobs, k)
        });
        dec.kernel = std::any::type_name::<I>();
        dec
    }

    /// Research, opt-in, not the default: `teams` pipelined teams of `k` threads (at least
    /// 2), each overlapping its leader's serial stages (a block's RLE1 and CRC, the next
    /// block's move-to-front) with its helpers' build and walk of the block between, on
    /// one table a team, with `slots` blocks in flight (at least `teams`). Byte for byte
    /// the default decoder's output and errors.
    #[doc(hidden)]
    pub fn pipelined(teams: usize, k: usize, slots: usize, kernels: Kernels) -> StreamDecoder {
        let (teams, team_k) = (teams.max(1), k.max(2));
        let mut dec = Self::launch(teams, slots, None, move |shared, jobs| {
            pipelined_worker::<false, false, { super::coop::BARRIER_SPINS }>(
                shared, jobs, kernels, team_k,
            )
        });
        dec.threads = teams * team_k;
        dec.pipelined = true;
        dec
    }

    /// Research, opt-in, not the default: `pipelined` with its levers (`Levers`), each
    /// separately. With no lever set, it is `pipelined` exactly (the registered prototype).
    /// Byte for byte the default decoder's output and errors, whatever the levers.
    #[doc(hidden)]
    pub fn pipelined_levers(
        teams: usize,
        k: usize,
        slots: usize,
        kernels: Kernels,
        levers: Levers,
    ) -> StreamDecoder {
        use super::coop::{BARRIER_SPINS as LONG, SHORT_SPINS as SHORT};
        let (teams, team_k) = (teams.max(1), k.max(2));
        macro_rules! launch {
            ($park:literal, $small:literal, $spin:ident) => {
                Self::launch(teams, slots, None, move |shared, jobs| {
                    pipelined_worker::<$park, $small, $spin>(shared, jobs, kernels, team_k)
                })
            };
        }
        let mut dec = match (levers.park, levers.small, levers.spin2k) {
            (false, false, false) => launch!(false, false, LONG),
            (true, false, false) => launch!(true, false, LONG),
            (false, true, false) => launch!(false, true, LONG),
            (true, true, false) => launch!(true, true, LONG),
            (false, false, true) => launch!(false, false, SHORT),
            (true, false, true) => launch!(true, false, SHORT),
            (false, true, true) => launch!(false, true, SHORT),
            (true, true, true) => launch!(true, true, SHORT),
        };
        dec.threads = teams * team_k;
        dec.pipelined = true;
        dec
    }

    /// The pipelined teams' counts so far: jobs a leader took while its helpers inverted
    /// another block, and those of them whose move-to-front failed (both 0 for the other
    /// decoders). Research only.
    #[doc(hidden)]
    pub fn pipeline_counts(&self) -> (u64, u64) {
        (
            self.shared.overlapped.load(Ordering::Relaxed),
            self.shared.overlap_errors.load(Ordering::Relaxed),
        )
    }

    /// The scanner, and `threads` workers each running `work`, with the ready blocks' `cap`
    /// if any
    fn launch<W>(threads: usize, slots: usize, cap: Option<Cap>, work: W) -> StreamDecoder
    where
        W: Fn(&Shared, &Jobs) + Clone + Send + 'static,
    {
        let threads = threads.max(1);
        let slots = slots.max(threads) as u64;
        let shared = Arc::new(Shared::new(slots, cap));
        let (in_tx, in_rx) = sync_channel::<Vec<u8>>(INPUT_QUEUE);
        let job_rx = Arc::new(Jobs::default());
        let job_tx = JobsTx(job_rx.clone());
        let mut handles = Vec::with_capacity(threads + 1);
        for i in 0..threads {
            let (shared, job_rx, work) = (shared.clone(), job_rx.clone(), work.clone());
            handles.push(
                std::thread::Builder::new()
                    .name(format!("mibz2-{i}"))
                    .spawn(move || work(&shared, &job_rx))
                    .expect("spawn a bz2 worker"),
            );
        }
        let sh = shared.clone();
        handles.push(
            std::thread::Builder::new()
                .name("mibz2-scan".into())
                .spawn(move || scanner(&sh, in_rx, job_tx))
                .expect("spawn the bz2 scanner"),
        );
        StreamDecoder {
            input: Mutex::new(Some(in_tx)),
            shared,
            handles: Mutex::new(handles),
            reader: Mutex::default(),
            threads,
            pipelined: false,
            kernel: "",
            hub: None,
        }
    }

    /// The threads decoding blocks: the workers, or the teams' threads in all
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// Queue compressed bytes, blocking while the queue is full. Err if the input is
    /// closed or the decode has stopped (ended in an error, or cancelled): its writer
    /// should stop, as a pipe's writer does when its reader is gone.
    pub fn write(&self, data: Vec<u8>) -> Result<(), Stopped> {
        let tx = self
            .input
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or(Stopped)?;
        if data.is_empty() {
            return Ok(());
        }
        tx.send(data).map_err(|_| Stopped)
    }

    /// The input's end
    pub fn close(&self) {
        self.input.lock().unwrap_or_else(|e| e.into_inner()).take();
    }

    /// Stop: the threads end, a writer's next write fails, and the reader's next read
    /// fails (unless it has read to the end)
    pub fn cancel(&self) {
        self.close();
        let mut st = self.shared.lock();
        self.shared.cancel_locked(&mut st);
        drop(st);
        self.shared.wake_all();
    }

    /// Decoded bytes into `buf`, in order: how many (0 only at the end), blocking until
    /// some are decoded. Err once the stream is found bad (the same error every time
    /// after), or after `cancel`.
    pub fn read(&self, buf: &mut [u8]) -> Result<usize, Error> {
        let mut r = self.reader.lock().unwrap_or_else(|e| e.into_inner());
        self.check_cancelled(&mut r);
        #[cfg(feature = "ideal-delivery")]
        {
            let mode = crate::ideal::delivery::mode();
            if mode != crate::ideal::delivery::Mode::Real {
                if buf.is_empty() {
                    return Ok(0);
                }
                self.discard_all(&mut r, mode)?;
                return Ok(0);
            }
        }
        loop {
            if let Some(e) = &r.failed {
                return Err(e.clone());
            }
            let at = r.at;
            match &mut r.cur {
                Some(crate::BlockOutput::Expanded(cur)) if at < cur.len() => {
                    let n = buf.len().min(cur.len() - at);
                    buf[..n].copy_from_slice(&cur[at..at + n]);
                    r.at = at + n;
                    #[cfg(feature = "ideal-delivery")]
                    crate::ideal::delivery::count_copied(n as u64);
                    return Ok(n);
                }
                Some(crate::BlockOutput::Deferred(d)) if d.remaining() > 0 => {
                    if buf.is_empty() {
                        return Ok(0);
                    }
                    let n = d.expand_into_slice(buf);
                    #[cfg(feature = "ideal-delivery")]
                    crate::ideal::delivery::count_copied(n as u64);
                    return Ok(n);
                }
                _ => {}
            }
            if r.done || buf.is_empty() {
                return Ok(0);
            }
            self.advance(&mut r, Vec::new());
        }
    }

    /// The next decoded block, whole and in order, lent: `read`'s bytes without their copy
    /// into a buffer of the caller's. Ok(None) at the end; errors as `read`'s (once the
    /// stream is found bad, the same error every time after, or after `cancel`). After a
    /// `read` that took part of a block, the rest of that block comes first, in a buffer of
    /// its own. Dropping the [`BlockGuard`] returns its buffer to the decoder for a later
    /// block, so lending allocates no buffer a block.
    ///
    /// ```no_run
    /// use std::sync::Arc;
    /// let dec = Arc::new(mibz2::StreamDecoder::new(4, 16, mibz2::Kernels::detect()));
    /// let feeder = {
    ///     let dec = dec.clone();
    ///     std::thread::spawn(move || {
    ///         let _ = dec.write(std::fs::read("file.bz2").expect("file.bz2"));
    ///         dec.close();
    ///     })
    /// };
    /// let mut lines = 0;
    /// while let Some(block) = dec.next_block()? {
    ///     lines += block.iter().filter(|&&b| b == b'\n').count();
    /// } // (each block's buffer goes back to the decoder here)
    /// feeder.join().unwrap();
    /// # Ok::<(), mibz2::Error>(())
    /// ```
    pub fn next_block(&self) -> Result<Option<BlockGuard<'_>>, Error> {
        Ok(self
            .read_block(Vec::new())?
            .map(|bytes| BlockGuard { dec: self, bytes }))
    }

    /// The next decoded block, whole, in order: `read`'s bytes without their copy, for a
    /// caller that takes them a block at a time (`decode_parallel`, `BzReader`'s `BufRead`,
    /// examples/bzcat.rs). Ok(None) at the end; errors as `read`'s. `spent` is a block this
    /// returned before, given back for the decoder to reuse its buffer (or an empty Vec).
    /// After a `read` that took part of a block, the rest of that block comes first.
    /// Callers outside the crate use `next_block`, whose guard cannot forget to give the
    /// buffer back (a forgotten one costs a fresh, page-faulted buffer a block).
    #[doc(hidden)]
    pub fn read_block(&self, spent: Vec<u8>) -> Result<Option<Vec<u8>>, Error> {
        match self.read_block_output(spent)? {
            None => Ok(None),
            Some(crate::BlockOutput::Expanded(v)) => Ok(Some(v)),
            Some(crate::BlockOutput::Deferred(mut d)) => {
                let mut v = Vec::new();
                d.expand_rest_into(&mut v);
                self.recycle(d.into_parts().0);
                Ok(Some(v))
            }
        }
    }

    /// Like [`StreamDecoder::read_block`], keeping high-expansion blocks in compact
    /// `DeferredRle` form so callers can stream them directly or expand into a single
    /// destination buffer.
    pub(crate) fn read_block_output(
        &self,
        spent: Vec<u8>,
    ) -> Result<Option<crate::BlockOutput>, Error> {
        let mut r = self.reader.lock().unwrap_or_else(|e| e.into_inner());
        self.check_cancelled(&mut r);
        #[cfg(feature = "ideal-delivery")]
        {
            let mode = crate::ideal::delivery::mode();
            if mode != crate::ideal::delivery::Mode::Real {
                self.recycle(spent);
                self.discard_all(&mut r, mode)?;
                return Ok(None);
            }
        }
        let mut spent = Some(spent);
        loop {
            if let Some(e) = &r.failed {
                return Err(e.clone());
            }
            match r.cur.take() {
                Some(crate::BlockOutput::Expanded(mut cur)) if r.at < cur.len() => {
                    let v = if r.at == 0 {
                        cur
                    } else {
                        let rest = cur[r.at..].to_vec();
                        cur.clear();
                        self.recycle(cur);
                        rest
                    };
                    r.at = 0;
                    if let Some(b) = spent.take() {
                        self.recycle(b);
                    }
                    return Ok(Some(crate::BlockOutput::Expanded(v)));
                }
                Some(crate::BlockOutput::Deferred(d)) if d.remaining() > 0 => {
                    r.at = 0;
                    if let Some(b) = spent.take() {
                        self.recycle(b);
                    }
                    return Ok(Some(crate::BlockOutput::Deferred(d)));
                }
                Some(other) => {
                    let old = match other {
                        crate::BlockOutput::Expanded(v) => v,
                        crate::BlockOutput::Deferred(d) => d.into_parts().0,
                    };
                    self.recycle(old);
                    r.at = 0;
                }
                None => {}
            }
            if r.done {
                return Ok(None);
            }
            self.advance(&mut r, spent.take().unwrap_or_default());
        }
    }

    /// (research only, `ideal-delivery`) Factor D's reader mode: takes every decoded block in
    /// order, recycles its buffer and discards it without copying to the caller.
    #[cfg(feature = "ideal-delivery")]
    fn discard_all(&self, r: &mut Reader, mode: crate::ideal::delivery::Mode) -> Result<(), Error> {
        loop {
            if let Some(e) = &r.failed {
                return Err(e.clone());
            }
            let at = r.at;
            match &mut r.cur {
                Some(crate::BlockOutput::Expanded(cur)) if at < cur.len() => {
                    crate::ideal::delivery::record_discarded(&cur[at..], mode);
                    r.at = cur.len();
                }
                Some(crate::BlockOutput::Deferred(d)) if d.remaining() > 0 => {
                    let mut tmp = vec![0u8; 64 << 10];
                    while d.remaining() > 0 {
                        let n = d.expand_into_slice(&mut tmp);
                        crate::ideal::delivery::record_discarded(&tmp[..n], mode);
                    }
                }
                _ => {}
            }
            if r.done {
                return Ok(());
            }
            self.advance(r, Vec::new());
        }
    }

    /// A buffer for the next `write`, reusing an input chunk the scanner is done with where
    /// there is one (its length and contents are whatever they were: a caller resizes it
    /// and overwrites it), else an empty Vec, which a caller replaces with a zeroed one
    /// (`vec![0; n]`, which a short input faults in only as far as it reaches). At most
    /// `SPARE_CHUNKS` are kept. Saves a writer allocating, and faulting in, every chunk.
    #[doc(hidden)]
    pub fn spare(&self) -> Vec<u8> {
        self.shared.lock().free_in.pop().unwrap_or_default()
    }

    /// The reader's error, if the decode was cancelled before it ended or failed
    fn check_cancelled(&self, r: &mut Reader) {
        if !r.done && r.failed.is_none() {
            let st = self.shared.lock();
            if st.cancelled {
                r.failed = Some(st.stopped());
            }
        }
    }

    /// A block's buffer the reader is done with, into the pool (a block of few rows takes
    /// none from it, so a small buffer is not kept)
    pub(crate) fn recycle(&self, spent: Vec<u8>) {
        if spent.capacity() >= POOLED_FROM {
            let mut st = self.shared.lock();
            self.shared.push_free_out(&mut st, spent);
        }
    }

    /// The reader's block, read to its end, replaced by the next (waiting for it), or the
    /// end or the error: `r.cur`'s buffer and `extra` go to the pool
    fn advance(&self, r: &mut Reader, extra: Vec<u8>) {
        let mut st = self.shared.lock();
        let prev = match r.cur.take() {
            Some(crate::BlockOutput::Expanded(v)) => v,
            Some(crate::BlockOutput::Deferred(d)) => d.into_parts().0,
            None => Vec::new(),
        };
        for spent in [prev, extra] {
            self.shared.push_free_out(&mut st, spent);
        }
        r.at = 0;
        mark!(ReadWait);
        loop {
            if st.cancelled {
                r.failed = Some(st.stopped());
                break;
            }
            let taken = st.taken;
            if let Some(res) = st.ready.remove(&taken) {
                st.taken += 1;
                self.shared
                    .ready_bytes
                    .store(st.ready.bytes, Ordering::Release);
                st.reader_waiting = false;
                let wake_scanner = st.scanner_waiting;
                let wake_workers = st.workers_waiting > 0;
                // (marked under the lock, as before: the scanner can issue into the freed slot
                // only after it, so the timeline's window never shows `slots` + 1)
                mark!(Taken, taken);
                drop(st);
                if wake_scanner {
                    self.shared.scan_cv.notify_one();
                }
                if wake_workers {
                    // (each waiting worker checks its own `place < taken + floor`, so wake all)
                    self.shared.worker_cv.notify_all();
                }
                match res {
                    Ok(v) => r.cur = Some(v),
                    Err(e) => r.failed = Some(e),
                }
                return;
            }
            if st.end == Some(st.taken) {
                r.done = true;
                break;
            }
            st.reader_waiting = true;
            st = self.shared.cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.reader_waiting = false;
    }

    /// Cancel and wait for the threads
    pub fn join(&self) {
        self.cancel();
        let handles = std::mem::take(&mut *self.handles.lock().unwrap_or_else(|e| e.into_inner()));
        for h in handles {
            let _ = h.join();
        }
    }
}

impl Drop for StreamDecoder {
    fn drop(&mut self) {
        self.join();
    }
}

/// The input chunks kept for the writer (`StreamDecoder::spare`): as many as can be queued,
/// and the one it fills. A chunk freed instead returns its pages on the scanner's thread, in
/// the middle of its work
const SPARE_CHUNKS: usize = INPUT_QUEUE + 1;
/// Bytes copied into the seam past those asked for, so that the blocks up to the next chunk's
/// start are read without copying again
const SEAM_EXTRA: usize = 128 << 10;

/// The scanner's input: chunks from the channel, held from the block being read on.
///
/// A chunk is read where the writer put it. A view that runs past its end takes the next
/// chunk (`next`) and copies only the bytes on either side of the boundary, those held and
/// those asked for, into a buffer kept for it (`seam`). Once every byte before `next` is
/// released, `next` becomes the window, uncopied.
struct ChannelSource<'a> {
    rx: Receiver<Vec<u8>>,
    /// the window: a writer's chunk, or the seam (`in_seam`)
    buf: Vec<u8>,
    /// the absolute offset of buf[0]
    base: u64,
    released: u64,
    eof: bool,
    /// the chunk taken after the window's (empty: none), and the absolute offset of next[0].
    /// In the seam, the window's last bytes are the first of `next`
    next: Vec<u8>,
    next_base: u64,
    /// the seam's buffer, while it is not the window
    seam: Vec<u8>,
    in_seam: bool,
    shared: &'a Shared,
}

impl ChannelSource<'_> {
    fn new(rx: Receiver<Vec<u8>>, shared: &Shared) -> ChannelSource<'_> {
        ChannelSource {
            rx,
            buf: Vec::new(),
            base: 0,
            released: 0,
            eof: false,
            next: Vec::new(),
            next_base: 0,
            seam: Vec::new(),
            in_seam: false,
            shared,
        }
    }

    /// The absolute offset of the window's end
    fn end(&self) -> u64 {
        self.base + self.buf.len() as u64
    }

    /// A chunk done with, for the writer's next (`StreamDecoder::spare`)
    fn recycle(&self, chunk: Vec<u8>) {
        if chunk.capacity() > 0 {
            let mut st = self.shared.lock();
            if st.free_in.len() < SPARE_CHUNKS {
                st.free_in.push(chunk);
            }
        }
    }

    /// `next`, nothing before it held, as the window
    fn enter_next(&mut self) {
        let old = std::mem::replace(&mut self.buf, std::mem::take(&mut self.next));
        self.base = self.next_base;
        if self.in_seam {
            self.seam = old;
            self.in_seam = false;
        } else {
            self.recycle(old);
        }
    }

    /// The window lengthened from `next`, to `need` and a little past it (or to `next`'s
    /// end), in the seam
    fn extend_from_next(&mut self, need: u64) {
        let held = (self.released - self.base) as usize;
        let from = (self.end() - self.next_base) as usize;
        let upto = (need + SEAM_EXTRA as u64 - self.next_base).min(self.next.len() as u64) as usize;
        if !self.in_seam {
            let mut seam = std::mem::take(&mut self.seam);
            seam.clear();
            seam.reserve(self.buf.len() - held + upto - from);
            seam.extend_from_slice(&self.buf[held..]);
            let chunk = std::mem::replace(&mut self.buf, seam);
            self.base = self.released;
            self.in_seam = true;
            self.recycle(chunk);
        } else if held >= COMPACT || self.buf.len() + (upto - from) > self.buf.capacity() {
            // (chunks shorter than a view: the seam runs over several)
            self.buf.drain(..held);
            self.base = self.released;
        }
        self.buf.extend_from_slice(&self.next[from..upto]);
        if upto == self.next.len() {
            let spent = std::mem::take(&mut self.next);
            self.recycle(spent);
        }
    }
}

impl Source for ChannelSource<'_> {
    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        let need = from + want as u64;
        while !self.eof && self.end() < need {
            if self.next.is_empty() {
                mark!(InputWait);
                match self.rx.recv() {
                    Ok(chunk) => {
                        mark!(InputGot);
                        self.next = chunk;
                        self.next_base = self.end();
                    }
                    Err(_) => {
                        mark!(InputEnd);
                        self.eof = true;
                    }
                }
                if self.shared.lock().cancelled {
                    return Err(ErrorKind::Cancelled);
                }
            }
            if !self.next.is_empty() {
                if self.released >= self.next_base {
                    self.enter_next();
                } else {
                    self.extend_from_next(need);
                }
                mark!(
                    Window,
                    crate::trace::NONE,
                    self.end() - self.released,
                    self.buf.capacity()
                );
            }
        }
        let i = (from - self.base) as usize;
        Ok((self.buf.get(i..).unwrap_or(&[]), self.eof))
    }

    fn release(&mut self, upto: u64) {
        self.released = self.released.max(upto);
    }
}

#[cfg(test)]
mod channel_source_tests {
    use super::*;

    /// Randomized parity across chunk boundaries (empty chunks, tiny chunks, multi-MiB chunks),
    /// varying lookahead requests (64 KiB to 3 MiB), seam entries, compactions, swaps, and
    /// lock-free cancellation.
    #[test]
    fn views_are_the_input() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut rng = move |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n.max(1)
        };
        let (mut seams, mut swaps) = (0usize, 0usize);
        for case in 0..96 {
            let len = 1 + rng(if case % 2 == 0 { 9_000_000 } else { 400_000 }) as usize;
            let data: Vec<u8> = (0..len)
                .map(|i| ((i as u64).wrapping_mul(251) ^ (case as u64)) as u8)
                .collect();
            let shared = Shared::new(4, None);
            let (tx, rx) = channel();
            let mut pos = 0usize;
            while pos < len {
                if rng(7) == 0 {
                    tx.send(Vec::new()).unwrap();
                }
                let chunk_len = match rng(5) {
                    0 => 1 + rng(64) as usize,
                    1 => 1 + rng(65_536) as usize,
                    2 => 1 + rng(512 << 10) as usize,
                    _ => (1 << 20) + rng(4 << 20) as usize,
                }
                .min(len - pos);
                tx.send(data[pos..pos + chunk_len].to_vec()).unwrap();
                pos += chunk_len;
            }
            if rng(2) == 0 {
                tx.send(Vec::new()).unwrap();
            }
            drop(tx);
            let mut src = ChannelSource::new(rx, &shared);
            let mut from = 0usize;
            while from < len {
                let want = match rng(4) {
                    0 => 64 << 10,
                    1 => 128 << 10,
                    2 => 1 << 20,
                    _ => 3 << 20,
                };
                let was_in_seam = src.in_seam;
                let (got, eof) = src.view(from as u64, want).unwrap();
                assert_eq!(got, &data[from..from + got.len()]);
                assert!(eof || got.len() >= want);
                if src.in_seam {
                    seams += 1;
                } else if was_in_seam {
                    swaps += 1;
                }
                // Exercise growing retry without advancing `from` on 1 in 6 steps.
                if rng(6) == 0 && !eof {
                    let bigger = want + (256 << 10);
                    let (got2, eof2) = src.view(from as u64, bigger).unwrap();
                    assert_eq!(got2, &data[from..from + got2.len()]);
                    assert!(eof2 || got2.len() >= bigger);
                }
                let step = (1 + rng(400_000) as usize).min(len - from);
                from += step;
                src.release(from as u64);
            }
            let (tail, eof) = src.view(len as u64, 16).unwrap();
            assert!(eof && tail.is_empty());
        }
        assert!(seams > 0 && swaps > 0, "seams={seams} swaps={swaps}");

        // Lock-free cancellation via `cancel_locked` returns `Err(ErrorKind::Cancelled)`.
        let shared_c = Shared::new(4, None);
        let (tx_c, rx_c) = channel();
        tx_c.send(vec![1u8; 64]).unwrap();
        {
            let mut st = shared_c.lock();
            shared_c.cancel_locked(&mut st);
        }
        let mut src_c = ChannelSource::new(rx_c, &shared_c);
        assert_eq!(src_c.view(0, 128), Err(ErrorKind::Cancelled));
        drop(tx_c);
    }

    /// End-to-end parallel decode parity against `crate::decode` across single-chunk,
    /// mid-seam EOF, multi-chunk boundary straddling, empty chunks, sudden compressible ->
    /// incompressible transition (forcing overrun retry across a seam), and malformed inputs
    /// straddling seams.
    #[test]
    fn stream_decoder_seam_and_error_parity() {
        use bzip2::write::BzEncoder;
        use bzip2::Compression;
        use std::io::Write;

        // Prefix with small highly-compressible streams (drives adaptive lookahead down to the
        // 64 KiB floor), followed by multi-MiB incompressible-ish level-9 blocks (forcing
        // overrun retry growth and crossing multiple chunk seams).
        let mut bz = Vec::new();
        for _ in 0..20 {
            let mut enc = BzEncoder::new(&mut bz, Compression::new(1));
            enc.write_all(&vec![b'a'; 20_000]).unwrap();
            enc.finish().unwrap();
        }
        let mut x = 0x517c_c1b7_2722_0a95u64;
        let mut raw = vec![0u8; 5_200_000];
        for b in &mut raw {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = (x & 0x3f) as u8;
        }
        {
            let mut enc = BzEncoder::new(&mut bz, Compression::new(9));
            enc.write_all(&raw).unwrap();
            enc.finish().unwrap();
        }
        assert!(
            bz.len() > (2 << 20),
            "compressed fixture must exceed 2 MiB (got {})",
            bz.len()
        );
        let ref_bytes = crate::decode(&bz).unwrap();

        let decode_chunks = |chunks: Vec<Vec<u8>>| -> Result<Vec<u8>, Error> {
            let dec = Arc::new(StreamDecoder::new(4, 8, Kernels::detect()));
            let dec_w = Arc::clone(&dec);
            let feed = std::thread::spawn(move || {
                for c in chunks {
                    if dec_w.write(c).is_err() {
                        break;
                    }
                }
                dec_w.close();
            });
            let mut out = Vec::new();
            let mut tmp = vec![0u8; 65_536];
            let res = loop {
                match dec.read(&mut tmp) {
                    Ok(0) => break Ok(out),
                    Ok(n) => out.extend_from_slice(&tmp[..n]),
                    Err(e) => break Err(e),
                }
            };
            let _ = feed.join();
            res
        };

        // 1. Single-chunk input (no seam allocated).
        assert_eq!(decode_chunks(vec![bz.clone()]).unwrap(), ref_bytes);

        // 2. Two-chunk input ending mid-seam.
        let split_mid = bz.len() - 400_000;
        assert_eq!(
            decode_chunks(vec![bz[..split_mid].to_vec(), bz[split_mid..].to_vec()]).unwrap(),
            ref_bytes
        );

        // 3. Multi-chunk boundaries smaller than lookahead, with empty chunks interspersed.
        let mut small_chunks = Vec::new();
        for (idx, c) in bz.chunks(350_000).enumerate() {
            if idx % 2 == 0 {
                small_chunks.push(Vec::new());
            }
            small_chunks.push(c.to_vec());
        }
        small_chunks.push(Vec::new());
        assert_eq!(decode_chunks(small_chunks).unwrap(), ref_bytes);

        // 4. Exact error parity (`kind`, `block`, `bit`) on malformed inputs straddling a seam.
        let trunc = &bz[..bz.len() - 17];
        assert_eq!(
            decode_chunks(vec![
                trunc[..trunc.len() - 300_000].to_vec(),
                trunc[trunc.len() - 300_000..].to_vec(),
            ])
            .unwrap_err(),
            crate::decode(trunc).unwrap_err(),
            "truncated mid-seam error parity"
        );

        let mut trailing = bz.clone();
        trailing.extend_from_slice(b"NOTBZ2");
        assert_eq!(
            decode_chunks(vec![
                trailing[..trailing.len() - 250_000].to_vec(),
                trailing[trailing.len() - 250_000..].to_vec(),
            ])
            .unwrap_err(),
            crate::decode(&trailing).unwrap_err(),
            "trailing garbage mid-seam error parity"
        );

        let mut bad_crc = bz.clone();
        let n = bad_crc.len();
        bad_crc[n - 2] ^= 0xff;
        assert_eq!(
            decode_chunks(vec![
                bad_crc[..n - 250_000].to_vec(),
                bad_crc[n - 250_000..].to_vec(),
            ])
            .unwrap_err(),
            crate::decode(&bad_crc).unwrap_err(),
            "corrupted CRC mid-seam error parity"
        );
    }
}

fn scanner(shared: &Shared, rx: Receiver<Vec<u8>>, jobs: impl JobSink) {
    #[cfg(feature = "scan-oracle")]
    {
        crate::scan_oracle::place_scanner();
        if crate::scan_oracle::mode() == crate::scan_oracle::Mode::Replay {
            return replay_scanner(shared, rx, jobs);
        }
    }
    #[cfg(feature = "scan-oracle")]
    let recording = crate::scan_oracle::mode() == crate::scan_oracle::Mode::Record;
    let src = ChannelSource::new(rx, shared);
    let mut sc = Scanner::new(src);
    let finish = |res: Option<Error>| {
        let mut st = shared.lock();
        let at = st.issued;
        match res {
            Some(e) if e.kind != ErrorKind::Cancelled => {
                st.ready.insert(at, Err(e));
                st.issued += 1;
                st.end = Some(at + 1);
            }
            _ => st.end = Some(at),
        }
        drop(st);
        shared.cv.notify_one();
    };
    loop {
        // a slot first, and a symbols buffer to reuse
        mark!(SlotWait);
        let syms = {
            let mut st = shared.lock();
            while !st.cancelled && shared.full(&st) {
                #[cfg(test)]
                {
                    st.capped_waits += u64::from(st.issued - st.taken < shared.slots);
                }
                st.scanner_waiting = true;
                st = shared.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            st.scanner_waiting = false;
            if st.cancelled {
                drop(st);
                return finish(None);
            }
            st.free_syms.pop().unwrap_or_default()
        };
        mark!(SlotGot);
        let next = catch_unwind(AssertUnwindSafe(|| sc.next_compact(syms)))
            .unwrap_or_else(|p| Err(Error::new(ErrorKind::Internal(panic_message(p)))));
        match next {
            Ok(CompactEvent::Block {
                index,
                bit,
                symbols,
                ..
            }) => {
                #[cfg(feature = "scan-oracle")]
                {
                    crate::scan_oracle::count_scanned();
                    if recording {
                        crate::scan_oracle::record_compact(index, &symbols);
                    }
                }
                let mut st = shared.lock();
                let place = st.issued;
                st.issued += 1;
                drop(st);
                mark!(
                    Issued,
                    place,
                    symbols.syms.byte_len(),
                    symbols.syms.byte_capacity()
                );
                debug_assert_eq!(place, index);
                if !jobs.send_job((place, bit, symbols)) {
                    return finish(None);
                }
                mark!(Enqueued, place);
            }
            Ok(CompactEvent::Done) => return finish(None),
            Err(e) => return finish(Some(e)),
        }
    }
    // (the input's receiver and the jobs' sender are dropped here: a writer's next write
    // fails, and the workers end once the jobs queued are done)
}

/// (research only, `scan-oracle`) Zero-copy lock-free replay scanner (`scan_oracle::Mode::Replay`):
/// drains and recycles compressed input chunks, enforces the same slot and ready-byte bounds, and
/// sends lightweight headers (`syms: SymBuf::default()`, 0 bytes copied) so workers borrow
/// `(&[u8], &[u32])` directly from the frozen `OnceLock` store.
#[cfg(feature = "scan-oracle")]
fn replay_scanner(shared: &Shared, rx: Receiver<Vec<u8>>, jobs: impl JobSink) {
    use std::sync::mpsc::TryRecvError;
    let finish = || {
        let mut st = shared.lock();
        st.end = Some(st.issued);
        drop(st);
        shared.cv.notify_one();
    };
    let recycle = |chunk: Vec<u8>| {
        if chunk.capacity() > 0 {
            let mut st = shared.lock();
            if st.free_in.is_empty() {
                st.free_in.push(chunk);
            }
        }
    };
    let mut eof = false;
    loop {
        while !eof {
            match rx.try_recv() {
                Ok(chunk) => recycle(chunk),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => eof = true,
            }
        }
        mark!(SlotWait);
        let index = {
            let mut st = shared.lock();
            while !st.cancelled && shared.full(&st) {
                st.scanner_waiting = true;
                st = shared.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            st.scanner_waiting = false;
            if st.cancelled {
                drop(st);
                return finish();
            }
            st.issued
        };
        mark!(SlotGot);
        let Some((symbols, syms_bytes)) = crate::scan_oracle::replay_header_compact(index) else {
            while !eof {
                match rx.recv() {
                    Ok(chunk) => recycle(chunk),
                    Err(_) => eof = true,
                }
            }
            return finish();
        };
        #[cfg(not(feature = "trace"))]
        let _ = syms_bytes;
        let mut st = shared.lock();
        let place = st.issued;
        st.issued += 1;
        drop(st);
        mark!(Issued, place, syms_bytes, 0);
        if !jobs.send_job((place, 0, symbols)) {
            return finish();
        }
        mark!(Enqueued, place);
    }
}

fn worker<I: super::bwt::InverseBwt>(shared: &Shared, jobs: &Jobs, k: Kernels) {
    let mut scratch = Scratch::<I>::default();
    let slots = shared.slots as usize;
    loop {
        mark!(JobLock);
        mark!(JobRecv);
        let job = jobs.recv();
        let Some((place, bit, mut symbols)) = job else {
            // (its buffers' high-water marks, for the footprint ledger)
            #[cfg(feature = "trace")]
            if crate::trace::level() > 0 {
                crate::trace::buffers(&scratch.buffers());
                crate::trace::allocations(std::mem::take(&mut scratch.allocation_history));
            }
            return;
        };
        mark!(JobGot, place);
        if shared.stopped.load(Ordering::Acquire) {
            continue; // (drain the queue, so the scanner never waits on it)
        }
        if let Some(cap) = shared.cap {
            if shared.ready_bytes.load(Ordering::Acquire) >= cap.bytes
                && !shared.wait_worker_cap(place, cap)
            {
                continue; // (cancelled while waiting behind the ready cap)
            }
        }
        mark!(DecodeStart, place);
        // (research only, `phase-counters`: the worker's whole-decode scope, the block's
        // decode_block)
        #[cfg(feature = "phase-counters")]
        crate::phase::whole_begin();
        // the block's symbols go back to the pool once its rows are known (nothing reads
        // them after), in the same lock as its output buffer is taken: from the pool for a
        // block of `POOLED_FROM` rows or more, its own for a smaller one
        let res = catch_unwind(AssertUnwindSafe(|| {
            #[cfg(any(
                feature = "scan-oracle",
                feature = "ideal-construction",
                feature = "ideal-mtf",
                feature = "ideal-rle1",
            ))]
            let _ideal_block = crate::ideal::enter_block(place);
            super::decode_owned_output(&mut symbols, k, &mut scratch, |n, syms| {
                let mut st = shared.lock();
                if syms.bytes.capacity() > 0 && st.free_syms.len() < slots {
                    st.free_syms.push(syms);
                }
                if n >= POOLED_FROM {
                    Shared::pop_free_out(&mut st).unwrap_or_else(|| {
                        #[cfg(test)]
                        st.count_fresh_out();
                        Vec::with_capacity(n + n / 16 + 64)
                    })
                } else {
                    Vec::new()
                }
            })
        }));
        #[cfg(feature = "phase-counters")]
        crate::phase::whole_end();
        mark!(
            DecodeEnd,
            place,
            res.as_ref()
                .map_or(0, |r| r.as_ref().map_or(0, crate::BlockOutput::len)),
            res.as_ref()
                .map_or(0, |r| r.as_ref().map_or(0, crate::BlockOutput::capacity))
        );
        let res = match res {
            Ok(r) => r,
            Err(p) => {
                scratch = Scratch::default();
                Err(ErrorKind::Internal(panic_message(p)))
            }
        }
        .map_err(|kind| Error {
            kind,
            block: Some(place),
            bit: Some(bit),
        });
        let mut st = shared.lock();
        let wake = shared.insert_locked(&mut st, place, res);
        #[cfg(feature = "trace")]
        let ready_bytes = st.ready.bytes;
        // (the symbols, where the block failed before its rows were known)
        if symbols.syms.bytes.capacity() > 0 && st.free_syms.len() < slots {
            st.free_syms.push(std::mem::take(&mut symbols.syms));
        }
        drop(st);
        mark!(Ready, place, ready_bytes, 0);
        if wake {
            shared.cv.notify_one();
        }
    }
}

fn panic_message(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into())
}

// ---- The pipelined team (research, opt-in: `StreamDecoder::pipelined`) ----
//
// A team of k threads whose leader overlaps its serial stages with the helpers' parallel
// ones, on different blocks. In each run of the team's pool (`coop::invert_pipelined`):
// - helpers 1..k build and walk block i on the team's one table, and assemble it;
// - the leader, meanwhile: block i − 1's RLE1 and CRC (from its assembled buffer) and its
//   result published; the next job taken, if one is queued (never waiting for one); its
//   move-to-front into the second front set (a block below `MIN_COOP` is then decoded
//   whole by the leader, on a one-core kernel's buffers of its own, rather than draining
//   the pipeline: on the Wikidata sample, 198 of its 431 blocks are below it); then it
//   joins block i's walk if it is still going.
// So a team keeps two front sets (`ll`, `counts`, `checkpoints`; or, for a block of few
// symbols, its run records and their cuts: `front_stage`) and two assembled buffers, one
// table, pool and segment scratch, and the one-core kernel's small set.
//
// A block of few symbols (`runs::takes_runs`) goes through the same run by its records:
// the leader's front is `runs::front` and `runs::cuts`, the helpers' build is the fill of
// the LF table by shares (`coop::RunsBuild`), and their walk is the same walk from the
// primary index, its segments joined in reverse (`coop::Source`).
//
// The worker never waits for a job while it holds a block not yet published: a job is
// waited for (`recv`) only with the pipeline empty, so a block the reader needs can never
// sit behind a team waiting for the scanner, which may be waiting for the reader's slot.

/// The pipelined team's levers (research, opt-in: `StreamDecoder::pipelined_levers`),
/// each off unless set, so that each can be measured alone and together
/// (docs/journal/2026-11-07-pipeline-levers-registration.md). Neither changes any output
/// or error.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Levers {
    /// Lever A: a thread waiting for the build's end (a helper at the helpers' barrier,
    /// the leader waiting to join the walk) spins its budget, then parks until the build's
    /// last helper unparks it, as the pool's own waits park, rather than yielding in a loop
    /// (`coop::invert_pipelined_with`'s `PARK`)
    pub park: bool,
    /// The spin-budget control: that wait's budget is `coop::SHORT_SPINS` (2,000, the
    /// pool's) rather than the registered `coop::BARRIER_SPINS` (4,096), whether it then
    /// yields or parks (`coop::invert_pipelined_with`'s `SPIN`)
    pub spin2k: bool,
    /// Lever B: after the leader decodes a block below `MIN_COOP` inside a run, it takes
    /// the next queued job too (never waiting for one), and so on until it stages a block
    /// for the team or finds none queued, so a small block no longer leaves the next run
    /// with nothing staged (`pipelined_worker`'s `SMALL`)
    pub small: bool,
}

/// A block's move-to-front stage's buffers (`Scratch`'s first three), and, for a block of
/// few symbols (`runs::takes_runs`), its run records and their cuts in their place
/// (`front_stage`)
struct Front {
    ll: Vec<u8>,
    counts: [u32; 256],
    checkpoints: Vec<[u32; 256]>,
    runs: super::runs::Runs,
    cuts: Vec<super::runs::Cut>,
    /// whether the block staged here is in `runs` and `cuts` (else in the first three), and
    /// its rows
    by_runs: bool,
    rows: usize,
}

impl Default for Front {
    fn default() -> Self {
        Front {
            ll: Vec::new(),
            counts: [0; 256],
            checkpoints: Vec::new(),
            runs: super::runs::Runs::default(),
            cuts: Vec::new(),
            by_runs: false,
            rows: 0,
        }
    }
}

impl Front {
    /// The block staged here, as a team inverts it
    fn source(&self, k: Kernels) -> super::coop::Source<'_> {
        if self.by_runs {
            super::coop::Source::Runs {
                runs: &self.runs,
                cuts: &self.cuts,
                n: self.rows,
                k,
            }
        } else {
            super::coop::Source::Column {
                ll: &self.ll,
                counts: &self.counts,
                checkpoints: &self.checkpoints,
                stride: super::mtf::CHECKPOINT,
            }
        }
    }

    /// The block staged here inverted on this thread alone, on a one-core kernel's table:
    /// `bwt::walk_segments_room_parts`'s parts, or, for a block in its records,
    /// `bwt::walk_back_room_parts`'s (the same, joined by `assemble_reversed`). Records that
    /// don't tile the block, which `front_stage` refuses, panic here.
    fn invert_alone(
        &self,
        orig_ptr: u32,
        k: Kernels,
        tt: &mut super::bwt::TVector,
        seg: &mut super::bwt::SegScratch,
        direct: &mut Vec<u8>,
    ) -> bool {
        if self.by_runs {
            assert!(
                super::runs::fill(&self.runs, self.rows, tt, k),
                "the run records don't tile the block"
            );
            super::bwt::walk_back_room_parts(tt, orig_ptr, direct, seg)
        } else {
            super::bwt::build(&self.ll, &self.counts, tt);
            super::bwt::walk_segments_room_parts(tt, orig_ptr, direct, seg)
        }
    }
}

/// A pipelined team's buffers, kept from block to block
#[derive(Default)]
struct Team {
    fronts: [Front; 2],
    /// the inverse BWT's assembled output: one block's being written while the other's
    /// RLE1 is undone
    bufs: [Vec<u8>; 2],
    tt: super::bwt::TVector,
    seg: super::bwt::SegScratch,
    /// None until the first cooperative block; an Err if its threads couldn't be spawned
    pool: Option<std::io::Result<super::coop::Pool>>,
    /// the leader's own one-core kernel's buffers, for a block below `MIN_COOP` (a table of
    /// at most `MIN_COOP` rows, 1 MB, while no team is spawned a full one)
    small: Solo,
}

/// The one-core kernel's buffers (`bwt::Cooperative::invert`'s: a table, the segments,
/// the output)
#[derive(Default)]
struct Solo {
    tt: super::bwt::TVector,
    seg: super::bwt::SegScratch,
    buf: Vec<u8>,
}

impl Team {
    #[cfg(feature = "trace")]
    fn buffers(&self) -> Vec<crate::trace::Buffer> {
        use crate::trace::Buffer;
        let [f0, f1] = &self.fronts;
        let s = &self.seg;
        // (the records' buffers, `runs.runs`, `runs.lit` and `runs.one`, once for each front)
        let records = [f0, f1].into_iter().flat_map(|f| f.runs.buffers());
        let mut v: Vec<Buffer> = records.filter(|b| b.cap > 0).collect();
        v.extend([Buffer::of("cuts", &f0.cuts), Buffer::of("cuts.b", &f1.cuts)]);
        v.extend([
            Buffer::of("ll", &f0.ll),
            Buffer::of("ll.b", &f1.ll),
            Buffer::of("checkpoints", &f0.checkpoints),
            Buffer::of("checkpoints.b", &f1.checkpoints),
            Buffer::of("rle", &self.bufs[0]),
            Buffer::of("rle.b", &self.bufs[1]),
            Buffer::of("tt", &self.tt.0),
            Buffer::of("small.tt", &self.small.tt.0),
            Buffer::of("small.rle", &self.small.buf),
            Buffer {
                name: "seg.bufs",
                len: s.bufs.iter().map(Vec::len).sum(),
                cap: s.bufs.iter().map(Vec::capacity).sum(),
            },
        ]);
        v
    }
}

/// A block whose move-to-front is done, in `Team::fronts[front]`
struct Staged {
    place: u64,
    bit: u64,
    symbols: CompactSymbols,
    front: usize,
}

/// A block inverted and assembled, in `Team::bufs[buf]`, its RLE1 and CRC to come
struct Inverted {
    place: u64,
    bit: u64,
    symbols: CompactSymbols,
    buf: usize,
}

/// The move-to-front stage of a block into `f`, and its primary index checked
/// (`decode_block`'s first steps): its length. A block of few symbols (`runs::takes_runs_compact`)
/// is staged as its run records and their cuts (`runs::front_compact`, `runs::cuts`), with no last
/// column, as `decode_block` stages it for a kernel that reads runs. The cuts are the
/// tiling's whole check, made here, so that no later stage refuses the records; records
/// that fail it are a bug in `runs::front_compact` (a debug build stops here), and the block is
/// then staged by its column, which still gives the right bytes.
fn front_stage(b: &CompactSymbols, f: &mut Front, k: Kernels) -> Result<usize, ErrorKind> {
    f.by_runs = false;
    if super::runs::takes_runs_compact(b) {
        let n = super::runs::front_compact(b, &mut f.runs, k)?;
        if b.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        if super::runs::cuts(&f.runs, n, &mut f.cuts) {
            (f.by_runs, f.rows) = (true, n);
            return Ok(n);
        }
        debug_assert!(false, "the run records don't tile the block");
    }
    let n =
        super::mtf::mtf_checkpoints_compact(b, &mut f.ll, &mut f.counts, &mut f.checkpoints, k)?;
    if b.orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    f.rows = n;
    Ok(n)
}

/// RLE1 undone into `out` and the block's CRC checked (`decode_block`'s last steps)
fn finish_block(inverted: &[u8], crc: u32, k: Kernels, out: &mut Vec<u8>) -> Result<(), ErrorKind> {
    let start = out.len();
    if let Err(kind) = super::rle::unrle(inverted, out, k) {
        out.truncate(start);
        return Err(kind);
    }
    let computed = super::crc::crc32(&out[start..], k);
    if computed != crc {
        out.truncate(start);
        return Err(ErrorKind::BlockCrc {
            stored: crc,
            computed,
        });
    }
    Ok(())
}

/// A block's result (or error, with its place and bit) into `ready`, and its symbols'
/// buffer recycled: the worker's own last steps
fn publish(shared: &Shared, place: u64, bit: u64, res: Result<Vec<u8>, ErrorKind>, syms: SymBuf) {
    let res = res.map(crate::BlockOutput::Expanded).map_err(|kind| Error {
        kind,
        block: Some(place),
        bit: Some(bit),
    });
    #[cfg(test)]
    shared
        .faults
        .lock()
        .unwrap()
        .published
        .push((place, res.as_ref().err().cloned()));
    let mut st = shared.lock();
    let wake = shared.insert_locked(&mut st, place, res);
    if st.free_syms.len() < shared.slots as usize {
        st.free_syms.push(syms);
    }
    drop(st);
    mark!(Ready, place);
    if wake {
        shared.cv.notify_one();
    }
}

/// Testing only: where a pipelined team's run panics, outside every stage's own catch, so
/// that the panic unwinds through the pool's run into `pipelined_worker`'s outer `Err`
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// the leader's part, on entry: the prior block it holds not yet finished
    LeadStart,
    /// the leader's part, on its way out: the prior published, the next job staged if one
    /// was queued
    LeadEnd,
}

/// Testing only (`Shared::faults`)
#[cfg(test)]
#[derive(Default)]
struct Faults {
    /// the run (its block's place) and the point to panic at, once
    at: Option<(u64, Fault)>,
    /// the blocks the team held when it panicked: the prior inverted, the next staged
    held: Option<(Option<u64>, Option<u64>)>,
    /// every block published (`publish`), in order, with its error if any
    published: Vec<(u64, Option<Error>)>,
    /// the outer unwinds `pipelined_worker` caught
    recovered: u32,
    /// a team's threshold in place of `MIN_COOP`, so that small blocks run the team
    min_coop: Option<usize>,
}

/// Testing only: the injected panic, if `place`'s run is to panic at `at`
#[cfg(test)]
fn inject(shared: &Shared, place: u64, at: Fault, l: &Lead) {
    let mut f = shared.faults.lock().unwrap();
    if f.at == Some((place, at)) {
        f.at = None;
        f.held = Some((
            l.inverted.as_ref().map(|b| b.place),
            l.next.as_ref().map(|b| b.place),
        ));
        drop(f);
        panic!("injected at block {place}, {at:?}");
    }
}

/// The fewest rows a block runs on the team with (below, the leader decodes it alone)
fn min_coop(_shared: &Shared) -> usize {
    #[cfg(test)]
    if let Some(n) = _shared.faults.lock().unwrap().min_coop {
        return n;
    }
    super::bwt::MIN_COOP
}

/// An output buffer to reuse, or None once the decode is cancelled
fn take_out(shared: &Shared) -> Option<Vec<u8>> {
    let mut st = shared.lock();
    if st.cancelled {
        return None;
    }
    let mut out = Shared::pop_free_out(&mut st).unwrap_or_else(|| {
        #[cfg(test)]
        st.count_fresh_out();
        Vec::new()
    });
    out.clear();
    Some(out)
}

/// An inverted block's RLE1 and CRC, from `inverted` (its assembled bytes), and its result
/// published; a panic in it becomes the block's `Internal` error. Returns whether it
/// panicked (then `inverted` is to be reset).
fn finish_and_publish(shared: &Shared, b: Inverted, inverted: &[u8], k: Kernels) -> bool {
    let Some(mut out) = take_out(shared) else {
        return false; // (cancelled: nothing to publish, the symbols dropped as the worker drops them)
    };
    mark!(RleStart, b.place);
    let crc = b.symbols.crc;
    let r = catch_unwind(AssertUnwindSafe(|| {
        finish_block(inverted, crc, k, &mut out)
    }));
    mark!(RleEnd, b.place, out.len(), out.capacity());
    let (res, panicked) = match r {
        Ok(Ok(())) => (Ok(out), false),
        Ok(Err(kind)) => (Err(kind), false),
        Err(p) => (Err(ErrorKind::Internal(panic_message(p))), true),
    };
    publish(shared, b.place, b.bit, res, b.symbols.syms);
    panicked
}

/// A block staged in `f` inverted on this thread alone (`bwt::Cooperative`'s one-core
/// kernel, on `sc`: a block below `MIN_COOP`, or every block of a team whose threads
/// couldn't be spawned), then finished and published. Returns whether it panicked (then `f`
/// and `sc` are to be reset).
fn solo(shared: &Shared, f: &Front, sc: &mut Solo, s: Staged, k: Kernels) -> bool {
    let Some(mut out) = take_out(shared) else {
        return false;
    };
    let r = catch_unwind(AssertUnwindSafe(|| {
        mark!(RunStart, s.place);
        let orig_ptr = s.symbols.orig_ptr;
        if f.invert_alone(orig_ptr, k, &mut sc.tt, &mut sc.seg, &mut sc.buf) {
            if f.by_runs {
                sc.seg.assemble_reversed(&mut sc.buf);
            } else {
                sc.seg.assemble(&mut sc.buf);
            }
        }
        // (the `walk-stats` feature's record of a block the leader walked alone)
        #[cfg(feature = "walk-stats")]
        super::coop::walk_stats::push(format!(
            "{{\"kind\":\"solo\",\"team\":{},\"block\":{},\"rows\":{}}}",
            super::coop::walk_stats::team(),
            s.place,
            f.rows
        ));
        mark!(RunEnd, s.place);
        mark!(RleStart, s.place);
        let r = finish_block(&sc.buf, s.symbols.crc, k, &mut out);
        mark!(RleEnd, s.place, out.len(), out.capacity());
        r
    }));
    let (res, panicked) = match r {
        Ok(Ok(())) => (Ok(out), false),
        Ok(Err(kind)) => (Err(kind), false),
        Err(p) => (Err(ErrorKind::Internal(panic_message(p))), true),
    };
    publish(shared, s.place, s.bit, res, s.symbols.syms);
    panicked
}

/// `solo` on the team's own buffers, a panic resetting them
fn solo_on(shared: &Shared, t: &mut Team, s: Staged, k: Kernels) {
    let i = s.front;
    if solo(shared, &t.fronts[i], &mut t.small, s, k) {
        t.fronts[i] = Front::default();
        t.small = Solo::default();
    }
}

/// What the leader's part of a run did with the next job
#[derive(Default)]
struct Lead {
    /// the block to finish (block i − 1), taken by the leader
    inverted: Option<Inverted>,
    /// the next block, staged for the next run (a block below `MIN_COOP` is decoded whole
    /// by the leader in the run instead, on its own one-core buffers)
    next: Option<Staged>,
    /// the leader's RLE1 panicked: its assembled buffer is to be reset
    rle_panicked: bool,
}

/// The next job if one is queued, without waiting: None if none is (or the jobs' lock is
/// held, by a worker waiting in `recv`, which will take the next one)
fn try_job(jobs: &Jobs) -> Option<Job> {
    jobs.try_recv()
}

/// What a job's move-to-front gave: a block for the team, a block below `MIN_COOP` for the
/// leader alone, or none (its error published)
enum Staging {
    Team(Staged),
    Small(Staged),
    Failed,
}

/// A job's move-to-front into `f`. A panic resets `f`.
fn stage(shared: &Shared, job: Job, f: &mut Front, front: usize, k: Kernels) -> Staging {
    let (place, bit, symbols) = job;
    mark!(MtfStart, place);
    let r = catch_unwind(AssertUnwindSafe(|| front_stage(&symbols, f, k)));
    mark!(MtfEnd, place);
    let s = Staged {
        place,
        bit,
        symbols,
        front,
    };
    match r {
        Ok(Ok(n)) if n >= min_coop(shared) => Staging::Team(s),
        Ok(Ok(_)) => Staging::Small(s),
        Ok(Err(kind)) => {
            publish(shared, place, bit, Err(kind), s.symbols.syms);
            Staging::Failed
        }
        Err(p) => {
            *f = Front::default();
            let kind = ErrorKind::Internal(panic_message(p));
            publish(shared, place, bit, Err(kind), s.symbols.syms);
            Staging::Failed
        }
    }
}

/// A pipelined team's worker: its leader's loop. `PARK` and `SMALL` are `Levers`' park and
/// small, `SPIN` the waits' spin budget; both false at `coop::BARRIER_SPINS`, it is the
/// registered prototype's
fn pipelined_worker<const PARK: bool, const SMALL: bool, const SPIN: u32>(
    shared: &Shared,
    jobs: &Jobs,
    k: Kernels,
    team_k: usize,
) {
    use super::bwt::FLAGGED_LANES;
    let mut t = Team::default();
    let mut staged: Option<Staged> = None;
    let mut inverted: Option<Inverted> = None;
    loop {
        let Some(s) = staged.take() else {
            // the pipeline drained: a block inverted is finished alone
            if let Some(b) = inverted.take() {
                let i = b.buf;
                if finish_and_publish(shared, b, &t.bufs[i], k) {
                    t.bufs[i] = Vec::new();
                }
                continue;
            }
            // nothing in flight: wait for the next job
            mark!(JobLock);
            mark!(JobRecv);
            let job = jobs.recv();
            let Some(job) = job else {
                #[cfg(feature = "trace")]
                if crate::trace::level() > 0 {
                    crate::trace::buffers(&t.buffers());
                }
                return;
            };
            mark!(JobGot, job.0);
            if shared.lock().cancelled {
                continue; // (drain the queue, so the scanner never waits on it)
            }
            match stage(shared, job, &mut t.fronts[0], 0, k) {
                Staging::Team(s) => staged = Some(s),
                Staging::Small(small) => solo_on(shared, &mut t, small, k),
                Staging::Failed => {}
            }
            continue;
        };
        if t.pool
            .get_or_insert_with(|| super::coop::Pool::pipelined(team_k))
            .is_err()
        {
            // (no team: every block on this thread, as `bwt::Cooperative` falls back)
            if let Some(b) = inverted.take() {
                let i = b.buf;
                if finish_and_publish(shared, b, &t.bufs[i], k) {
                    t.bufs[i] = Vec::new();
                }
            }
            solo_on(shared, &mut t, s, k);
            continue;
        }
        // the run: the helpers invert `s` into bufs[a], while the leader finishes
        // `inverted` from bufs[1 - a] and stages the next job in fronts[1 - s.front]
        let a = inverted.as_ref().map_or(0, |b| 1 - b.buf);
        let other = 1 - s.front;
        let lead = Mutex::new(Lead {
            inverted: inverted.take(),
            ..Lead::default()
        });
        let Team {
            fronts,
            bufs,
            tt,
            seg,
            pool,
            small,
        } = &mut t;
        let Some(Ok(pool)) = pool.as_ref() else {
            unreachable!("the pool was spawned above")
        };
        let [f0, f1] = fronts;
        let (hf, lf) = if s.front == 0 { (&*f0, f1) } else { (&*f1, f0) };
        let [b0, b1] = bufs;
        let (hb, lb) = if a == 0 { (b0, &*b1) } else { (b1, &*b0) };
        let lf = Mutex::new(lf);
        let small = Mutex::new(small);
        #[cfg(test)]
        let place = s.place;
        let leader = || {
            let mut l = lock_lead(&lead);
            #[cfg(test)]
            inject(shared, place, Fault::LeadStart, &l);
            if let Some(b) = l.inverted.take() {
                l.rle_panicked = finish_and_publish(shared, b, lb, k);
            }
            // (one job, as registered; with `SMALL`, another after each block below
            // `MIN_COOP`, until one is staged for the team or none is queued: `try_job`
            // never waits, so the leader never holds the run waiting for the scanner)
            let mut next_job = try_job(jobs);
            while let Some(job) = next_job.take() {
                mark!(JobGot, job.0);
                shared.overlapped.fetch_add(1, Ordering::Relaxed);
                if shared.lock().cancelled {
                    return;
                }
                let mut f = lf.lock().unwrap_or_else(|e| e.into_inner());
                match stage(shared, job, &mut f, other, k) {
                    Staging::Team(next) => l.next = Some(next),
                    Staging::Small(b) => {
                        // a block below `MIN_COOP`: decoded whole here, overlapped too
                        let mut sc = small.lock().unwrap_or_else(|e| e.into_inner());
                        if solo(shared, &f, &mut sc, b, k) {
                            **f = Front::default();
                            **sc = Solo::default();
                        }
                        // (lever B: its front set is free again, published and done with)
                        if SMALL {
                            next_job = try_job(jobs);
                        }
                    }
                    Staging::Failed => {
                        shared.overlap_errors.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            #[cfg(test)]
            inject(shared, place, Fault::LeadEnd, &l);
        };
        // (the run's own kinds, not `InvertStart`/`InvertEnd`: a worker's inversion inside
        // its `decode_block`, which a pipelined team never runs)
        mark!(RunStart, s.place);
        let r = catch_unwind(AssertUnwindSafe(|| {
            super::coop::invert_pipelined_from::<FLAGGED_LANES, PARK, SPIN>(
                pool,
                hf.source(k),
                s.symbols.orig_ptr,
                tt,
                seg,
                hb,
                &leader,
                s.place,
            )
        }));
        mark!(RunEnd, s.place);
        let mut l = lead.into_inner().unwrap_or_else(|e| e.into_inner());
        match r {
            Ok(Ok(())) => {
                inverted = Some(Inverted {
                    place: s.place,
                    bit: s.bit,
                    symbols: s.symbols,
                    buf: a,
                });
                if l.rle_panicked {
                    t.bufs[1 - a] = Vec::new();
                }
            }
            Ok(Err(p)) => {
                // a helper's stage panicked: block i fails, and the back set is reset
                let kind = ErrorKind::Internal(panic_message(p));
                publish(shared, s.place, s.bit, Err(kind), s.symbols.syms);
                t.tt = Default::default();
                t.seg = Default::default();
                t.bufs = Default::default();
            }
            Err(p) => {
                #[cfg(test)]
                {
                    shared.faults.lock().unwrap().recovered += 1;
                }
                // the run itself panicked (the leader's part catches its own stages', so a
                // bug outside them): every block the run held fails, and the team is reset
                let msg = panic_message(p);
                let held = [Some(s), l.next.take()];
                for b in held.into_iter().flatten() {
                    let kind = ErrorKind::Internal(msg.clone());
                    publish(shared, b.place, b.bit, Err(kind), b.symbols.syms);
                }
                if let Some(b) = l.inverted.take() {
                    let kind = ErrorKind::Internal(msg.clone());
                    publish(shared, b.place, b.bit, Err(kind), b.symbols.syms);
                }
                t = Team::default();
                continue;
            }
        }
        staged = l.next.take();
    }
}

fn lock_lead(m: &Mutex<Lead>) -> std::sync::MutexGuard<'_, Lead> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- The service core (research, opt-in: `StreamDecoder::service`) ----
//
// The teams' serial work taken out of the teams. K service workers serve every team: for
// a block to come, its move-to-front and checkpoints ("preparing"); for a block walked,
// its assembly, RLE1, CRC and publish ("finishing"). Each team's k threads only build and
// walk (`coop::invert_team`: `bwt::Cooperative`'s build and walk, unassembled).
//
// Threads: the scanner (as every decoder's); a feeder (`mibz2-svc-feed`) moving the
// scanner's jobs into the hub, so a service worker waits on one condition for either kind
// of work (it never sits in the jobs' `recv` while a walked block waits for it, which could
// leave the reader's next block behind a scanner waiting for the reader's slot); K service
// workers (`mibz2-svc-N`); and the teams (`mibz2-N`, each with its pool's `mibz2-coop-*`).
//
// The hub's two queues, and the buffers that bound them:
// - **prepared** (service → teams): blocks whose move-to-front is done, each in a front
//   set (`Front`: `ll`, counts, checkpoints). Fronts: a team's each, the queue's lookahead
//   (`teams`), and a service worker's each; a service worker takes a free one to prepare
//   into, a team gives it back once its block is walked (or dropped, or failed).
// - **finishing** (teams → service): blocks walked, each in a back set (`Back`: the walk's
//   segments, or for a block below `MIN_SEGMENTED` its bytes). Backs: two a team; a team
//   takes one with each block, a service worker gives it back once it has finished it.
//
// **The service's priority (registered):** finishing first, except that the prepared queue
// is never left empty while a block can be prepared. In order, a service worker:
// 1. prepares, if the prepared queue is empty and a job and a front set are free (so no
//    team waits for a block while finishing is backed up);
// 2. finishes the walked block earliest in the stream, if any (the reader's next, and a
//    back set freed for the teams);
// 3. prepares, if the prepared queue is below its lookahead (a block a team) and a job and
//    a front set are free;
// 4. ends, once the jobs are closed and no block is left in flight; else waits.
//
// **Blocks of few symbols** (`runs::takes_runs`) are prepared as their run records and
// cuts (`front_stage`), filled and walked backward by the team (`coop::invert_team_from`
// on `coop::Source::Runs`), and their segments joined in reverse by the finisher
// (`Back::reversed`). Nothing else about a block's way through the hub differs.
//
// **Small blocks** (below `MIN_COOP`) are prepared and finished by the service, as every
// block, and inverted whole by a team's first thread on the one-core kernel (its helpers
// idle meanwhile), exactly as a `Cooperative` team inverts them today. Not by the service:
// the model makes the service the scarce resource (about 0.8 of a core at 1.4 GB/s on its
// own stages), and a block's inversion costs about three times its serial stages, so small
// blocks on the service would saturate it first (registration).
//
// **Ordered output, errors, cancellation, panics:** every block's result (or its error,
// with its place and bit) goes to the decoder's `ready` through `publish`, as a worker's
// does, so the reader takes them in order. A cancelled decode drops its blocks wherever
// they are (their buffers returned), and the feeder drains the jobs so the scanner never
// waits on them. A panic in any stage (a service worker's preparing or finishing, a team's
// build or walk, any of its pool's threads) is caught where it happens and becomes that
// block's `Internal` error, the buffers it held replaced with new ones (never lost, so the
// buffer bounds never shrink into a deadlock). Each thread ends once the jobs are closed
// (the scanner's end) and every block taken has been published or dropped: the end of
// stream's flush.

/// A block's inversion's buffers (a back set): the walk's segments, or, for a block too
/// short to segment, its bytes walked straight into `direct`
#[derive(Default)]
struct Back {
    seg: super::bwt::SegScratch,
    direct: Vec<u8>,
    segmented: bool,
    /// the segments are an LF table's, walked backward (a block staged as its run
    /// records): joined by `assemble_reversed`
    reversed: bool,
}

/// A block prepared (move-to-front done), in its front set
struct Prepared {
    place: u64,
    bit: u64,
    symbols: CompactSymbols,
    front: Front,
    rows: usize,
}

/// A block walked, in its back set
struct Walked {
    place: u64,
    bit: u64,
    symbols: CompactSymbols,
    back: Back,
}

/// Where the tests' fault hook makes a service-core stage panic (research, tests only):
/// a block's preparing or finishing on a service worker, or a team's pool thread `thread`
/// in that block's walk (0 the team's first thread, 1.. its helpers)
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceFault {
    Prepare { place: u64 },
    Finish { place: u64 },
    Team { place: u64, thread: usize },
}

struct HubState {
    /// the scanner's jobs, moved here by the feeder; closed at the scanner's end
    jobs: std::collections::VecDeque<Job>,
    closed: bool,
    prepared: std::collections::VecDeque<Prepared>,
    walked: Vec<Walked>,
    fronts: Vec<Front>,
    backs: Vec<Back>,
    /// blocks taken from `jobs`, not yet published or dropped
    live: usize,
    /// what the service core has done so far (`StreamDecoder::service_counts`): blocks
    /// prepared and queued, blocks a team inverted on its pool (not alone), blocks
    /// finished (published, any result); counted under this lock where it is already held
    counts: ServiceCounts,
    /// the decode failed as a whole (`Hub::fail`): every thread ends at its next look at
    /// the hub, whatever is left
    failed: bool,
    /// the hub's threads that have ended (`Outer`'s drop, the last thing each does), of
    /// `Hub::threads`: the completion fence for `counts` (each thread's last retirement
    /// comes before its end, both under this lock)
    exited: usize,
    /// (tests only: live tokens taken (a job taken to prepare) and retired (published or
    /// dropped, by a stage or by `Hub::fail`), so a test sees none lost and none twice)
    #[cfg(test)]
    tokens: (u64, u64),
    /// (tests only: the waits a service worker and a team's first thread have entered,
    /// each counted under this lock just before its `Condvar::wait`, so a test holding the
    /// lock and seeing the count knows that thread is parked, not merely slow)
    #[cfg(test)]
    svc_waits: usize,
    #[cfg(test)]
    team_waits: usize,
    /// (tests only: the threads in `Condvar::wait` now, counted in under this lock before
    /// the wait and out after it, for `OuterFault::parked`'s handshake)
    #[cfg(test)]
    parked: usize,
}

impl HubState {
    /// After the decode failed (`Hub::fail`), a block a stage has done with is not handed
    /// on (no thread would take it from the queue): it retires here, with `o`'s hold, its
    /// buffers dropped by the caller. Whether it did.
    fn retired_on_failure(&mut self, o: &Outer) -> bool {
        if !self.failed {
            return false;
        }
        self.live = self.live.saturating_sub(1);
        o.held.set(None);
        #[cfg(test)]
        {
            self.tokens.1 += 1;
        }
        true
    }

    /// The decode's end for the hub's threads: every job taken and every block taken
    /// retired after the scanner's end, or the decode failed as a whole
    fn done(&self) -> bool {
        self.failed || (self.closed && self.jobs.is_empty() && self.live == 0)
    }
}

struct Hub {
    st: Mutex<HubState>,
    cv: Condvar,
    lookahead: usize,
    fault: Option<ServiceFault>,
    /// its threads: the feeder, the service workers and the teams' first threads
    threads: usize,
    /// (tests only: a panic outside every stage's catch, `outer_fault`; fired once)
    #[cfg(test)]
    outer: Option<OuterFault>,
    #[cfg(test)]
    fired: std::sync::atomic::AtomicBool,
}

/// A service-core thread's outer guard (D067's guard-and-fail). Each stage's own catch
/// recovers its block alone (an `Internal` error at its place and bit, its buffers
/// replaced), and stays the recovery for everything a stage runs. The guard covers what
/// runs outside those catches: acquiring a block and a buffer set under the hub's lock,
/// the hand-offs, a team's pool set-up, and the gap between a block's publication and its
/// retirement. Should a thread unwind there (a bug: nothing there should panic), the
/// hub's state can't be trusted to be repaired in place, so the decode fails as a whole
/// (`Hub::fail`) rather than continuing.
///
/// `held` is the live block this thread is responsible for (its place): set when it takes
/// one (a job to prepare, a prepared block to walk, a walked block to finish) and cleared
/// when it hands it on (queued for the next stage) or retires it, each under the hub's
/// lock, in the same critical section as the queue's change or `live`'s. So the guard
/// retires exactly the blocks no queue and no other thread holds, once each.
///
/// The guard is the first thing each thread makes, so it drops last: every lock the thread
/// held is released before it runs, and a team's pool (whose drop joins its helpers) has
/// ended before it. It allocates only its error's message and takes the two locks one
/// after the other, never nested.
struct Outer<'a> {
    shared: &'a Shared,
    hub: &'a Hub,
    held: std::cell::Cell<Option<u64>>,
    what: &'static str,
}

impl<'a> Outer<'a> {
    fn new(shared: &'a Shared, hub: &'a Hub, what: &'static str) -> Self {
        Outer {
            shared,
            hub,
            held: std::cell::Cell::new(None),
            what,
        }
    }
}

impl Drop for Outer<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.hub.fail(self.shared, self.held.take(), self.what);
        }
        self.hub.lock().exited += 1;
    }
}

/// Testing only: where a service-core thread panics outside every stage's catch
/// (`Outer`), once
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OuterAt {
    /// a service worker, at its loop's top, holding nothing
    SvcIdle,
    /// a service worker, a job and a front set just taken, before preparing it
    AfterJob,
    /// a service worker, a block prepared, before queueing it for the teams
    BeforePrepared,
    /// a service worker, a block just queued for the teams (held by the queue)
    AfterPrepared,
    /// a team, a prepared block and a back set just taken, before its pool is chosen
    AfterTake,
    /// a team, a block just queued for finishing (held by the queue)
    AfterWalked,
    /// a service worker, a walked block just taken, before finishing it
    AfterFinishTake,
    /// a service worker, a block's result published, before it is retired
    AfterPublish,
    /// the hub's feeder, a job just moved into the hub
    Feeder,
}

/// Testing only: an outer fault: where, at which block (None: the first time `at` is
/// reached), and how many of the hub's threads must be parked in its wait now
/// (`HubState::parked`), with the jobs closed, before it fires (a parked-state handshake, so a waiter is known to be
/// parked in `Condvar::wait` when the decode fails; 0 for none)
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
struct OuterFault {
    at: OuterAt,
    place: Option<u64>,
    parked: usize,
}

/// Testing only: panic here if the hub's outer fault is `at` this block (once)
#[cfg(test)]
fn outer_fault(hub: &Hub, at: OuterAt, place: Option<u64>) {
    let Some(f) = hub.outer else { return };
    if f.at != at || (f.place.is_some() && f.place != place) {
        return;
    }
    if hub.fired.swap(true, Ordering::AcqRel) {
        return;
    }
    if f.parked > 0 {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            {
                let st = hub.lock();
                if st.closed && st.parked >= f.parked {
                    break;
                }
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the handshake: never parked"
            );
            std::thread::yield_now();
        }
    }
    panic!("an injected outer panic at {at:?}, block {place:?}");
}

impl Hub {
    fn lock(&self) -> std::sync::MutexGuard<'_, HubState> {
        // (no stage runs under this lock; it is consistent at every unlock)
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wait<'a>(
        &self,
        g: std::sync::MutexGuard<'a, HubState>,
    ) -> std::sync::MutexGuard<'a, HubState> {
        self.cv.wait(g).unwrap_or_else(|e| e.into_inner())
    }

    /// A block left the decode (published or dropped): its buffers back, if any, and the
    /// thread's hold on it (`Outer::held`) released under the same lock
    fn retire(&self, o: &Outer, front: Option<Front>, back: Option<Back>) {
        self.retire_counted(o, front, back, false);
    }

    /// `retire`, counting a finished block (`ServiceCounts::finished`) under the same lock
    fn retire_counted(&self, o: &Outer, front: Option<Front>, back: Option<Back>, finished: bool) {
        let mut st = self.lock();
        st.live -= 1;
        o.held.set(None);
        #[cfg(test)]
        {
            st.tokens.1 += 1;
        }
        st.counts.finished += u64::from(finished);
        st.fronts.extend(front);
        st.backs.extend(back);
        drop(st);
        self.cv.notify_all();
    }
}

impl Hub {
    /// Its counts, and whether they are final (`ServiceCounts::ended`)
    fn counts(&self) -> ServiceCounts {
        let st = self.lock();
        ServiceCounts {
            ended: st.exited >= self.threads,
            ..st.counts
        }
    }

    /// The decode fails as a whole (`Outer`): a thread unwound outside every stage's
    /// catch. In this order:
    /// 1. the terminal error (`Internal`, naming the thread) is recorded, with `cancelled`,
    ///    before anything is woken, so the reader's next look sees it, not `Cancelled`; the
    ///    blocks ready but not yet read are dropped, as a cancel drops them, so **the bytes
    ///    before the failure are not all delivered**: only those the reader already had;
    /// 2. the hub fails: `held` (the block the unwinding thread was responsible for, if
    ///    any) is retired, and so is every block a queue holds (prepared, walked), their
    ///    buffers dropped, never reused; the jobs not yet taken are dropped. A block another
    ///    thread holds in a stage is that thread's to retire as its stage ends (a team's
    ///    pool waits for its helpers first);
    /// 3. both domains are woken: the reader, scanner and writers (`Shared::cv`; the
    ///    scanner then ends, closing the jobs), and every hub waiter (`Hub::cv`), each of
    ///    which sees `done` and ends.
    ///
    /// The first failure's error stands; a second (another thread unwinding meanwhile)
    /// changes nothing but its own block's retirement. Counts saturate rather than panic:
    /// this runs during an unwind, on state a bug may have left inconsistent.
    fn fail(&self, shared: &Shared, held: Option<u64>, what: &str) {
        {
            let mut st = shared.lock();
            if st.terminal.is_none() {
                st.terminal = Some(Error::new(ErrorKind::Internal(format!(
                    "the service core's {what} thread panicked outside its stages; the \
                     decode is stopped"
                ))));
            }
            shared.cancel_locked(&mut st);
        }
        {
            let mut st = self.lock();
            st.failed = true;
            let queued = st.prepared.len() + st.walked.len();
            let retired = queued + usize::from(held.is_some());
            st.prepared.clear();
            st.walked.clear();
            st.jobs.clear();
            st.live = st.live.saturating_sub(retired);
            #[cfg(test)]
            {
                st.tokens.1 += retired as u64;
            }
        }
        shared.wake_all();
        self.cv.notify_all();
    }
}

impl StreamDecoder {
    /// Research, opt-in, not the default: the service core. `teams` teams of `k` threads
    /// (at least 1 team, and `k` of 1 to 4) only build and walk each block, while `services`
    /// service workers (at least 1) do every block's move-to-front and checkpoints, and its
    /// assembly, RLE1, CRC and publish, with `slots` blocks in flight (at least `teams`).
    /// Byte for byte the default decoder's output and errors.
    #[doc(hidden)]
    pub fn service(
        teams: usize,
        k: usize,
        services: usize,
        slots: usize,
        kernels: Kernels,
    ) -> StreamDecoder {
        Self::service_with_fault(teams, k, services, slots, kernels, None)
    }

    /// `service` with the tests' fault hook (research: a stage made to panic, for the tests
    /// of the panic path; `None` is `service`)
    #[doc(hidden)]
    pub fn service_with_fault(
        teams: usize,
        k: usize,
        services: usize,
        slots: usize,
        kernels: Kernels,
        fault: Option<ServiceFault>,
    ) -> StreamDecoder {
        Self::service_built(
            teams,
            k,
            services,
            slots,
            kernels,
            fault,
            #[cfg(test)]
            None,
        )
    }

    /// `service_with_fault`, with (tests only) an outer fault (`OuterFault`)
    fn service_built(
        teams: usize,
        k: usize,
        services: usize,
        slots: usize,
        kernels: Kernels,
        fault: Option<ServiceFault>,
        #[cfg(test)] outer: Option<OuterFault>,
    ) -> StreamDecoder {
        let (teams, team_k, services) = (teams.max(1), k.clamp(1, 4), services.max(1));
        let slots = slots.max(teams) as u64;
        let shared = Arc::new(Shared::new(slots, None));
        let lookahead = teams;
        let hub = Arc::new(Hub {
            st: Mutex::new(HubState {
                jobs: Default::default(),
                closed: false,
                prepared: Default::default(),
                walked: Vec::new(),
                fronts: (0..teams + lookahead + services)
                    .map(|_| Front::default())
                    .collect(),
                backs: (0..2 * teams).map(|_| Back::default()).collect(),
                live: 0,
                counts: ServiceCounts::default(),
                failed: false,
                exited: 0,
                #[cfg(test)]
                tokens: (0, 0),
                #[cfg(test)]
                svc_waits: 0,
                #[cfg(test)]
                team_waits: 0,
                #[cfg(test)]
                parked: 0,
            }),
            cv: Condvar::new(),
            lookahead,
            fault,
            threads: 1 + services + teams,
            #[cfg(test)]
            outer,
            #[cfg(test)]
            fired: Default::default(),
        });
        let (in_tx, in_rx) = sync_channel::<Vec<u8>>(INPUT_QUEUE);
        let (job_tx, job_rx) = channel::<Job>();
        let mut handles = Vec::with_capacity(teams + services + 2);
        let spawn = |name: String, f: Box<dyn FnOnce() + Send>| {
            std::thread::Builder::new()
                .name(name)
                .spawn(f)
                .expect("spawn a bz2 service-core thread")
        };
        let (s, h) = (shared.clone(), hub.clone());
        handles.push(spawn(
            "mibz2-svc-feed".into(),
            Box::new(move || feed(&s, &h, job_rx)),
        ));
        for i in 0..services {
            let (s, h) = (shared.clone(), hub.clone());
            handles.push(spawn(
                format!("mibz2-svc-{i}"),
                Box::new(move || service_worker(&s, &h, kernels)),
            ));
        }
        for i in 0..teams {
            let (s, h) = (shared.clone(), hub.clone());
            handles.push(spawn(
                format!("mibz2-{i}"),
                Box::new(move || team_worker(&s, &h, team_k, kernels)),
            ));
        }
        let sh = shared.clone();
        handles.push(spawn(
            "mibz2-scan".into(),
            Box::new(move || scanner(&sh, in_rx, job_tx)),
        ));
        StreamDecoder {
            input: Mutex::new(Some(in_tx)),
            shared,
            handles: Mutex::new(handles),
            reader: Mutex::default(),
            threads: teams * team_k + services,
            pipelined: false,
            kernel: "",
            hub: Some(hub),
        }
    }
}

/// The scanner's jobs into the hub, then its end (the jobs' channel closed). It holds no
/// block (a job is no one's until a service worker takes it), but its loss would leave the
/// jobs never closed, so it is guarded too. Once the decode has failed it drops the jobs
/// it is given.
fn feed(shared: &Shared, hub: &Hub, rx: Receiver<Job>) {
    let _o = Outer::new(shared, hub, "feeder");
    while let Ok(job) = rx.recv() {
        #[cfg(test)]
        let place = job.0;
        {
            let mut st = hub.lock();
            if !st.failed {
                st.jobs.push_back(job);
            }
        }
        hub.cv.notify_all();
        #[cfg(test)]
        outer_fault(hub, OuterAt::Feeder, Some(place));
    }
    hub.lock().closed = true;
    hub.cv.notify_all();
}

/// What a service worker does next (the priority above)
// (one at a time, on the worker's stack: a front set's counts are 1 KB)
#[allow(clippy::large_enum_variant)]
enum SvcTask {
    Prepare(Job, Front),
    Finish(Walked),
}

fn service_worker(shared: &Shared, hub: &Hub, k: Kernels) {
    let o = Outer::new(shared, hub, "service");
    // the assembly's buffer, this worker's own
    let mut asm: Vec<u8> = Vec::new();
    loop {
        #[cfg(test)]
        outer_fault(hub, OuterAt::SvcIdle, None);
        let task = {
            let mut st = hub.lock();
            let mut idle = false;
            let task = loop {
                if st.failed {
                    break None;
                }
                let can_prepare = !st.jobs.is_empty() && !st.fronts.is_empty();
                if can_prepare && st.prepared.is_empty() {
                    break Some(take_job(&mut st, &o));
                }
                if !st.walked.is_empty() {
                    // (the earliest place: the reader's next)
                    let i = (0..st.walked.len())
                        .min_by_key(|&i| st.walked[i].place)
                        .unwrap_or(0);
                    let w = st.walked.swap_remove(i);
                    o.held.set(Some(w.place));
                    mark!(SvcGot, w.place, st.walked.len(), 0);
                    break Some(SvcTask::Finish(w));
                }
                if can_prepare && st.prepared.len() < hub.lookahead {
                    break Some(take_job(&mut st, &o));
                }
                if st.done() {
                    break None;
                }
                if !idle {
                    idle = true;
                    mark!(SvcIdleStart);
                }
                #[cfg(test)]
                {
                    st.svc_waits += 1;
                    st.parked += 1;
                }
                st = hub.wait(st);
                #[cfg(test)]
                {
                    st.parked -= 1;
                }
            };
            if idle {
                mark!(SvcIdleEnd);
            }
            task
        };
        match task {
            None => return,
            Some(SvcTask::Prepare(job, front)) => {
                #[cfg(test)]
                outer_fault(hub, OuterAt::AfterJob, Some(job.0));
                prepare(shared, hub, &o, job, front, k)
            }
            Some(SvcTask::Finish(w)) => {
                #[cfg(test)]
                outer_fault(hub, OuterAt::AfterFinishTake, Some(w.place));
                finish(shared, hub, &o, w, &mut asm, k)
            }
        }
    }
}

/// The next job and a front set, taken (the block live from here, and `o`'s)
fn take_job(st: &mut HubState, o: &Outer) -> SvcTask {
    let job = st.jobs.pop_front().expect("a job");
    let front = st.fronts.pop().expect("a front set");
    st.live += 1;
    o.held.set(Some(job.0));
    #[cfg(test)]
    {
        st.tokens.0 += 1;
    }
    SvcTask::Prepare(job, front)
}

/// A block's move-to-front (and its primary index's check) into `front`, then queued for
/// the teams; its error published, or its panic made its `Internal` error
fn prepare(shared: &Shared, hub: &Hub, o: &Outer, job: Job, mut front: Front, k: Kernels) {
    let (place, bit, symbols) = job;
    mark!(JobGot, place);
    if shared.lock().cancelled {
        return hub.retire(o, Some(front), None);
    }
    mark!(MtfStart, place);
    let r = catch_unwind(AssertUnwindSafe(|| {
        if hub.fault == Some(ServiceFault::Prepare { place }) {
            panic!("an injected panic in block {place}'s preparing");
        }
        front_stage(&symbols, &mut front, k)
    }));
    mark!(MtfEnd, place);
    match r {
        Ok(Ok(rows)) => {
            #[cfg(test)]
            outer_fault(hub, OuterAt::BeforePrepared, Some(place));
            let mut st = hub.lock();
            if st.retired_on_failure(o) {
                return;
            }
            st.prepared.push_back(Prepared {
                place,
                bit,
                symbols,
                front,
                rows,
            });
            o.held.set(None);
            st.counts.prepared += 1;
            mark!(Prepared, place, st.prepared.len(), 0);
            drop(st);
            hub.cv.notify_all();
            #[cfg(test)]
            outer_fault(hub, OuterAt::AfterPrepared, Some(place));
        }
        Ok(Err(kind)) => {
            publish(shared, place, bit, Err(kind), symbols.syms);
            hub.retire(o, Some(front), None);
        }
        Err(p) => {
            let kind = ErrorKind::Internal(panic_message(p));
            publish(shared, place, bit, Err(kind), symbols.syms);
            hub.retire(o, Some(Front::default()), None);
        }
    }
}

/// A walked block's assembly, RLE1 and CRC, and its result published; a panic made its
/// `Internal` error, its back set and the assembly's buffer replaced
fn finish(shared: &Shared, hub: &Hub, o: &Outer, w: Walked, asm: &mut Vec<u8>, k: Kernels) {
    let Walked {
        place,
        bit,
        symbols,
        back,
    } = w;
    let Some(mut out) = take_out(shared) else {
        return hub.retire(o, None, Some(back)); // (cancelled)
    };
    let r = catch_unwind(AssertUnwindSafe(|| {
        let inverted: &[u8] = if back.segmented {
            mark!(AssembleStart, place);
            if back.reversed {
                back.seg.assemble_reversed(asm);
            } else {
                back.seg.assemble(asm);
            }
            mark!(AssembleEnd, place);
            asm
        } else {
            &back.direct
        };
        mark!(RleStart, place);
        if hub.fault == Some(ServiceFault::Finish { place }) {
            panic!("an injected panic in block {place}'s finishing");
        }
        finish_block(inverted, symbols.crc, k, &mut out)
    }));
    mark!(RleEnd, place, out.len(), out.capacity());
    let (res, back) = match r {
        Ok(Ok(())) => (Ok(out), back),
        Ok(Err(kind)) => (Err(kind), back),
        Err(p) => {
            *asm = Vec::new();
            (Err(ErrorKind::Internal(panic_message(p))), Back::default())
        }
    };
    // (published, not yet retired: still `o`'s, so an unwind here retires it once, and
    // `Hub::fail` never publishes it again)
    publish(shared, place, bit, res, symbols.syms);
    #[cfg(test)]
    outer_fault(hub, OuterAt::AfterPublish, Some(place));
    hub.retire_counted(o, None, Some(back), true);
}

/// A team's next prepared block and a back set to walk it into, waiting until both are
/// there; None once the decode has ended. Taking a prepared block wakes the hub's waiters:
/// a service worker waiting with the prepared queue at its lookahead (its rule 3) may now
/// prepare again. (`notify_all`: teams and service workers share the one condition, so a
/// single wake-up could go to a team that can't use it.)
fn take_prepared(hub: &Hub, o: &Outer) -> Option<(Prepared, Back)> {
    let mut st = hub.lock();
    let mut idle = false;
    let got = loop {
        if st.failed {
            break None;
        }
        if !st.prepared.is_empty() && !st.backs.is_empty() {
            let p = st.prepared.pop_front().expect("a prepared block");
            let b = st.backs.pop().expect("a back set");
            o.held.set(Some(p.place));
            mark!(TeamGot, p.place, st.prepared.len(), 0);
            break Some((p, b));
        }
        if st.done() {
            break None;
        }
        if !idle {
            idle = true;
            mark!(
                TeamIdleStart,
                crate::trace::NONE,
                u8::from(!st.prepared.is_empty()),
                0
            );
        }
        #[cfg(test)]
        {
            st.team_waits += 1;
            st.parked += 1;
        }
        st = hub.wait(st);
        #[cfg(test)]
        {
            st.parked -= 1;
        }
    };
    drop(st);
    if idle {
        mark!(TeamIdleEnd);
    }
    if got.is_some() {
        hub.cv.notify_all();
    }
    got
}

/// A team: its first thread takes prepared blocks and inverts each on the team's pool
/// (`coop::invert_team`), or alone for a block below `MIN_COOP` (or with no pool), into a
/// back set, then queues it for finishing
fn team_worker(shared: &Shared, hub: &Hub, team_k: usize, k: Kernels) {
    use super::bwt::FLAGGED_LANES;
    // (made first, so dropped last: after the pool, whose drop joins its helpers)
    let o = Outer::new(shared, hub, "team");
    let mut tt = super::bwt::TVector::default();
    let mut pool: Option<std::io::Result<super::coop::Pool>> = None;
    loop {
        let Some((p, mut back)) = take_prepared(hub, &o) else {
            return;
        };
        #[cfg(test)]
        outer_fault(hub, OuterAt::AfterTake, Some(p.place));
        let Prepared {
            place,
            bit,
            symbols,
            front,
            rows,
        } = p;
        if shared.lock().cancelled {
            hub.retire(&o, Some(front), Some(back));
            continue;
        }
        let team = if team_k >= 2 && rows >= min_coop(shared) {
            pool.get_or_insert_with(|| super::coop::Pool::new(team_k))
                .as_ref()
                .ok()
        } else {
            None
        };
        let thread_fault = match hub.fault {
            Some(ServiceFault::Team { place: p, thread }) if p == place => Some(thread),
            _ => None,
        };
        mark!(RunStart, place);
        let r = catch_unwind(AssertUnwindSafe(|| match team {
            Some(pool) => {
                super::coop::invert_team_from::<FLAGGED_LANES>(
                    pool,
                    front.source(k),
                    symbols.orig_ptr,
                    &mut tt,
                    &mut back.seg,
                    place,
                    thread_fault,
                );
                back.segmented = true;
                back.reversed = front.by_runs;
            }
            None => {
                // (the one-core kernel, as `bwt::Cooperative` inverts a small block)
                if thread_fault == Some(0) {
                    panic!("an injected panic in block {place}'s one-core inversion");
                }
                back.segmented = front.invert_alone(
                    symbols.orig_ptr,
                    k,
                    &mut tt,
                    &mut back.seg,
                    &mut back.direct,
                );
                back.reversed = front.by_runs;
            }
        }));
        mark!(RunEnd, place);
        match r {
            Ok(()) => {
                let mut st = hub.lock();
                if st.retired_on_failure(&o) {
                    continue;
                }
                st.counts.pooled += u64::from(team.is_some());
                st.fronts.push(front);
                st.walked.push(Walked {
                    place,
                    bit,
                    symbols,
                    back,
                });
                o.held.set(None);
                mark!(Walked, place, st.walked.len(), 0);
                drop(st);
                hub.cv.notify_all();
                #[cfg(test)]
                outer_fault(hub, OuterAt::AfterWalked, Some(place));
            }
            Err(p) => {
                // a team thread's stage panicked: the block fails, the table and the back
                // set are replaced (the pool is reusable: `Pool::run` resumed the panic
                // once all its threads had ended)
                tt = Default::default();
                let kind = ErrorKind::Internal(panic_message(p));
                publish(shared, place, bit, Err(kind), symbols.syms);
                hub.retire(&o, Some(front), Some(Back::default()));
            }
        }
    }
}

/// How a decoder spends its threads: production's one block a worker, or teams of `k`
/// threads each inverting one block together (`bwt::Cooperative<k>`), so `teams` tables
/// are live on `teams × k` threads
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Workers(usize),
    Teams { teams: usize, k: usize },
}

/// The fewest physical cores the cooperative plan engages on: at 4 production is at its
/// peak on the i9 (docs/journal/2026-10-28-workstation-scaling.md), and CI's 4 vCPUs are 2
/// cores
pub const COOP_MIN_CORES: usize = 6;

/// Below this many threads, each with a physical core of its own, the default stays on
/// workers of a block each even from `COOP_MIN_CORES` cores: after Cells (0.3.0) and the
/// slot layouts (0.3.2, 0.3.3), workers beat teams of 2 at 6 to 9 threads on the i9-10900K
/// (14%, 11%, 8% and 4% faster), the crossover's second run (#145; `just bench-crossover`).
/// With lazy letters (0.5.0), workers also beat three teams of three at 10 threads, all
/// ten cores: 0.949 [0.933, 0.966] in the memory-lever run and 0.931 [0.905, 0.958] in the
/// lazy crossover at v0.5.0 (#145, LOGs 6903318530 and 6905312941). More threads than
/// physical cores keep the teams: one block a thread on SMT siblings was 28-49% slower
/// there.
pub const WORKERS_BELOW_THREADS: usize = 11;

/// From this many workers of a block each, a worker inverts with lazy letters
/// (`bwt::LazyCells`): a slot only for a letter in flight, which is 38% less memory beside
/// the output on Wikidata for a quarter more instructions in the kernel. On the i9-10900K
/// that was 4%, 11% and 5% faster than the shipped decoder at 8, 9 and 10 threads, and 9%
/// and 3% slower at 4 and 6 (#145 LOG 6903318530, `just bench-memory-lever`): many workers
/// contend for the cache, few do not. Below it a worker keeps a slot for every letter.
pub const LAZY_FROM_THREADS: usize = 8;

/// A full block's T-vector: 900,000 rows × 4 bytes
const FULL_TABLE: f64 = 3.6e6;

/// The fewest threads asked at which the pinned cell trims (`trim_cell`: lazy 6/24 where
/// the plan is ten workers) and from which a shared affinity's cells hold
/// (`shared_trims`)
const TRIM_FROM_THREADS: usize = 10;

/// The one plan the default decoder runs pipelined (`StreamDecoder::new`): three teams of
/// three, the plan the pipelined team with both levers was measured at against the plain
/// teams, on the i9-10900K (docs/journal/2026-11-07-pipeline-levers-result.md: 1.072
/// [1.053, 1.091] faster, for about 5% more CPU and 8 MB more peak RSS). Every other plan
/// keeps the plain path.
pub const PIPELINED_PLAN: Plan = Plan::Teams { teams: 3, k: 3 };

/// The default pipelined teams' levers: park and small, not the spin-budget control
pub const PIPELINED_LEVERS: Levers = Levers {
    park: true,
    small: true,
    spin2k: false,
};

thread_local! {
    /// `Plan::for_threads`'s answer on this thread while `with_plan` runs
    static FORCED: std::cell::Cell<Option<Plan>> = const { std::cell::Cell::new(None) };
}

/// Testing: `f` run with `Plan::for_threads` answering `plan` on this thread, whatever the
/// machine and the threads asked for, so the default constructors (`StreamDecoder::new`,
/// `BzReader::parallel`, `decode_parallel`) build `plan`'s decoder. Restored on return or
/// unwind; other threads are unaffected.
#[doc(hidden)]
pub fn with_plan<T>(plan: Plan, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Plan>);
    impl Drop for Restore {
        fn drop(&mut self) {
            FORCED.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(FORCED.with(|c| c.replace(Some(plan))));
    f()
}

impl Plan {
    /// The cooperative decoder's policy for a caller's `threads`, on this machine, and the
    /// default (`StreamDecoder::new`, so `BzReader::parallel` and `decode_parallel`), as
    /// validated by the decoder A/B (bench/coop_decoder.py; on the i9,
    /// docs/journal/2026-10-29-cooperative-decoder.md):
    /// - where the machine's topology can't be read (only Linux's is, so far), or fewer
    ///   than `COOP_MIN_CORES` physical cores serve the threads, or fewer than
    ///   `WORKERS_BELOW_THREADS` threads each have a physical core of their own,
    ///   production's `threads` workers;
    /// - else teams of 2 on the physical cores the threads can use (never SMT siblings), as
    ///   many as keep the live tables near 0.7 of the L3: the knee measured on the i9 at
    ///   two block sizes (workstation journal §9), 4 teams there.
    ///
    /// Three teams of three (`PIPELINED_PLAN`) are no longer chosen by default: the one
    /// topology they were chosen on (ten physical cores and a 20 MiB L3, matched exactly)
    /// was always caught earlier by the workers above, at 10 threads and past the cores.
    /// `with_plan` and `StreamDecoder::planned` still build them; at that plan alone the
    /// default decoder runs its teams pipelined, with park and small (`PIPELINED_LEVERS`;
    /// docs/journal/2026-11-07-pipeline-levers-result.md).
    pub fn for_threads(threads: usize) -> Plan {
        if let Some(plan) = FORCED.with(|c| c.get()) {
            return plan;
        }
        // (the plan policy's two facts only, read as master reads them: the predicate's
        // topology snapshot and quota are read by `StreamDecoder::new` at the service
        // core's one budget alone, so no other budget pays for their discovery)
        let (phys, l3) = MACHINE
            .with(|c| c.borrow().as_ref().map(|m| (m.phys, m.l3)))
            .unwrap_or_else(|| (physical_cores(), FACTS.l3(&RealFs)));
        plan_with(threads.max(1), phys, l3)
    }

    /// The decoder's worker threads (teams count as one each) and its threads in all
    pub fn workers(&self) -> usize {
        match *self {
            Plan::Workers(n) => n.max(1),
            Plan::Teams { teams, .. } => teams.max(1),
        }
    }

    pub fn threads(&self) -> usize {
        match *self {
            Plan::Workers(n) => n.max(1),
            Plan::Teams { teams, k } => teams.max(1) * k.max(1),
        }
    }

    /// Whether the plan's workers invert with lazy letters: a plan of `LAZY_FROM_THREADS`
    /// workers or more. Teams never do: a team shares one block's table.
    pub fn lazy(&self) -> bool {
        matches!(*self, Plan::Workers(n) if n >= LAZY_FROM_THREADS)
    }

    /// Only the default with one worker per requested thread, after the
    /// measured trims. Keep `lazy()` as the contract for explicit plans.
    fn open_at_full_count(self, threads: usize, forced: bool) -> bool {
        !forced && (2..=7).contains(&threads) && self == Plan::Workers(threads)
    }
}

/// The service core's counts (`StreamDecoder::service_counts`)
#[doc(hidden)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ServiceCounts {
    /// blocks whose move-to-front a service worker did, queued for the teams
    pub prepared: u64,
    /// blocks a team inverted on its pool (`coop::invert_team`), not its first thread alone
    pub pooled: u64,
    /// blocks a service worker finished (assembly, RLE1, CRC) and published, any result
    /// (blocks failing in preparing or a team's run retire without finishing)
    pub finished: u64,
    /// whether every one of the hub's threads (feeder, service workers, teams) had ended
    /// when these were read: only then are they final. A reader's EOF is not that fence
    /// (the last block is published, and read, before its finisher retires it), nor is
    /// dropping a `BzReader` (its feeder may hold the decoder's last reference); joining
    /// the decoder (`StreamDecoder::join`) is.
    pub ended: bool,
}

/// The service core's shape: `teams` teams of `k` threads that only build and walk, and
/// `services` service workers doing every block's serial stages
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServicePlan {
    pub teams: usize,
    pub k: usize,
    pub services: usize,
}

impl ServicePlan {
    /// The teams as a `Plan` (for `window`: a team counts as one worker)
    pub fn as_plan(&self) -> Plan {
        Plan::Teams {
            teams: self.teams,
            k: self.k,
        }
    }

    /// Its decoding threads: the teams' and the service workers' (8 at `SERVICE_PLAN`);
    /// the scanner, the hub's feeder and the caller's threads are not among them
    pub fn threads(&self) -> usize {
        self.teams * self.k + self.services
    }
}

/// The one shape the default decoder runs the service core at (`StreamDecoder::new`):
/// svc2, two teams of three and two service workers, the shape #258's registered run
/// measured at 10 threads on the i9-10900K (docs/journal/2026-11-09-service-2x3-result.md;
/// a runtime without this integration's later changes, so the guarded candidate is not
/// thereby qualified: docs/journal/2026-11-09-service-guarded-scope.md)
pub const SERVICE_PLAN: ServicePlan = ServicePlan {
    teams: 2,
    k: 3,
    services: 2,
};

/// What the plan policy and the general dispatch read of the machine (`Machine::here`):
/// physical cores, CPUs and L3 of this process's affinity and of the machine, and the CPU
/// quota. Never the CPU's vendor, family, model or name (owner direction, 17 December 2026,
/// docs/journal/decisions.md): no production decision depends on CPU identity, and
/// `tests/cpu_identity.rs` fails if one returns. The plan policy's two facts are as it has
/// always read them (`phys`, `l3`: None where the OS doesn't say); the cells (`trimmed`,
/// `whole_output_workers`) read `target` and `quota`. Each is read to fail closed: None, or
/// `Quota::Unknown`, wherever a fact it needs can't be established.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Machine {
    /// the plan policy's: physical cores of the CPUs this process may use
    /// (`physical_cores`)
    pub phys: Option<usize>,
    /// the plan policy's: the L3's bytes (`l3_bytes`)
    pub l3: Option<u64>,
    /// the cells': the CPUs this process may use, as one coherent snapshot
    /// (`target_topology`), None if any of it can't be read or the CPUs differ
    pub target: Option<Topology>,
    /// every CPU the machine has present and online, whatever this process's affinity, as
    /// one coherent snapshot (`machine_topology`), None as `target` is
    pub machine: Option<Topology>,
    /// the cells': the CPU quota of this process's cgroup and every ancestor (`cpu_quota`)
    pub quota: Quota,
}

/// The CPUs this process may use and that are online, read together (`target_topology`):
/// every one of them with its core, package and L3 read, and all of one L3 size
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topology {
    /// distinct (package, core) pairs among them
    pub phys: usize,
    /// how many CPUs
    pub logical: usize,
    /// each one's L3, in bytes (all the same)
    pub l3: u64,
}

/// A cgroup's CPU quota, as `cpu_quota` establishes it
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Quota {
    /// established: no `cpu.max` limit on this process's cgroup or any ancestor, up to and
    /// including the hierarchy's true root
    Unlimited,
    /// established: the tightest limit on the way up is this many CPUs' time
    Cpus(f64),
    /// not established (unreadable, unparsable, a hidden ancestor, cgroup v1 or no cgroup
    /// v2 mount): the cells do not hold
    #[default]
    Unknown,
}

/// `observe_builds`'s record: each decoder built, with the service core's hub to read its
/// counts from
type Builds = Vec<(Built, Option<Arc<Hub>>)>;

thread_local! {
    /// `Machine::here`'s answer on this thread while `with_machine` runs
    static MACHINE: std::cell::RefCell<Option<Machine>> = const { std::cell::RefCell::new(None) };
    /// `observe_builds`'s record, while it runs on this thread
    static BUILT: std::cell::RefCell<Option<Builds>> =
        const { std::cell::RefCell::new(None) };
}

impl Machine {
    /// This machine, as this process sees it now (or `with_machine`'s, on this thread): the
    /// machine-wide facts (`l3`, `machine`) as this process first read them (`FACTS`), the
    /// affinity's (`phys`, `target`) and the quota read now
    pub fn here() -> Machine {
        overridden().unwrap_or_else(|| Machine::read(&RealFs, &FACTS))
    }

    /// The machine as `fs` shows it, its machine-wide facts from `cache` (read into it on
    /// first use), the affinity's and the quota read now
    fn read(fs: &dyn Fs, cache: &MachineCache) -> Machine {
        let (phys, target, machine, l3) = cache.discover(fs);
        Machine {
            phys,
            l3,
            target,
            machine,
            quota: cpu_quota(fs),
        }
    }

    /// A machine of `phys` physical cores with `per_core` CPUs each and an L3 of `l3` bytes,
    /// this process unpinned on all of it with no CPU quota (tests and bench arms: the
    /// facts `with_machine` gives the dispatch)
    #[doc(hidden)]
    pub fn of(phys: usize, per_core: usize, l3: u64) -> Machine {
        let all = Topology {
            phys,
            logical: phys * per_core,
            l3,
        };
        Machine {
            phys: Some(phys),
            l3: Some(l3),
            target: Some(all.clone()),
            machine: Some(all),
            quota: Quota::Unlimited,
        }
    }

    /// This machine with the process pinned to one CPU on each of `n` of its cores (as the
    /// bench pins its arms within the cores, `taskset -c 0-(n-1)` where CPU c is on core
    /// c % cores). The plan policy and the affinity read `n` cores and `n` CPUs; the
    /// machine's own facts are unchanged
    #[doc(hidden)]
    pub fn pinned(mut self, n: usize) -> Machine {
        self.phys = Some(n);
        if let Some(t) = self.target.as_mut() {
            t.phys = n;
            t.logical = n;
        }
        self
    }

    /// This machine with the process's affinity every CPU of `n` of its cores (each core's
    /// SMT siblings: `taskset -c 0-(n-1),C-(C+n-1)` where CPU c is on core c % C)
    #[doc(hidden)]
    pub fn cores(mut self, n: usize) -> Machine {
        let per_core = self
            .machine
            .as_ref()
            .map_or(1, |t| t.logical / t.phys.max(1));
        self.phys = Some(n);
        if let Some(t) = self.target.as_mut() {
            t.phys = n;
            t.logical = n * per_core;
        }
        self
    }
}

/// `with_machine`'s machine, while it runs on this thread
fn overridden() -> Option<Machine> {
    MACHINE.with(|c| c.borrow().clone())
}

/// The machine-wide facts, read once a process on first use (`MachineCache`): the L3 and
/// the machine's topology. #537 had every default decoder at 4, 6, 8 and 10 threads read
/// all of sysfs again (`Machine::here`), about 0.5 to 1 ms a decoder on a 4-CPU runner; none
/// of them changes while the process runs. The affinity (`Cpus_allowed_list`) and the quota
/// (`cpu.max`) can, so they are read on every call that needs them, and only at a cell's
/// thread count and plan (`trimmed_here`, `whole_output_workers_here`); the affinity's
/// topology is kept for the last affinity read (`MachineCache::target`)
static FACTS: MachineCache = MachineCache::new();

#[derive(Clone, Debug)]
struct CpuSysfs {
    /// Raw trimmed `(physical_package_id, core_id)` for `physical_cores_of` parity
    core_key: Option<(String, String)>,
    /// Parsed numeric `(pkg, core)` for `Topology`
    num_key: Option<(u64, u64)>,
    /// Validated level-3 cache size (`index3/level == 3`), if readable
    l3: Option<u64>,
    /// Whether `topology/core_id` was readable (offline CPUs fail `core_id` and are skipped by `physical_cores_of`)
    core_readable: bool,
}

/// The machine-wide facts of `FACTS`, each read once per CPU in a single sysfs pass, and the
/// last affinity's topology
struct MachineCache {
    /// the L3's bytes (`l3_of`)
    l3: std::sync::OnceLock<Option<u64>>,
    /// present & online CPU list from sysfs
    online_present: std::sync::OnceLock<Option<Vec<usize>>>,
    /// per-CPU sysfs topology & L3 facts (read at most once per CPU per process)
    per_cpu: std::sync::Mutex<std::collections::BTreeMap<usize, CpuSysfs>>,
    /// every CPU present and online (`machine_topology`)
    machine: std::sync::OnceLock<Option<Topology>>,
    /// the last `Cpus_allowed_list` read and its `(phys, target)` topology
    target: std::sync::Mutex<Option<CachedTarget>>,
}

type CachedTarget = (String, Option<usize>, Option<Topology>);

impl MachineCache {
    const fn new() -> MachineCache {
        MachineCache {
            l3: std::sync::OnceLock::new(),
            online_present: std::sync::OnceLock::new(),
            per_cpu: std::sync::Mutex::new(std::collections::BTreeMap::new()),
            machine: std::sync::OnceLock::new(),
            target: std::sync::Mutex::new(None),
        }
    }

    fn cpu_info(&self, fs: &dyn Fs, c: usize) -> CpuSysfs {
        if let Some(info) = self
            .per_cpu
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&c)
            .cloned()
        {
            return info;
        }
        let t = format!("/sys/devices/system/cpu/cpu{c}");
        let info = match fs.read(&format!("{t}/topology/core_id")) {
            Ok(core_raw) => {
                let core_s = core_raw.trim().to_string();
                let pkg_raw = fs.read(&format!("{t}/topology/physical_package_id")).ok();
                let (core_key, num_key) = match pkg_raw {
                    Some(p) => {
                        let pkg_s = p.trim().to_string();
                        let nk = pkg_s.parse::<u64>().ok().zip(core_s.parse::<u64>().ok());
                        (Some((pkg_s, core_s)), nk)
                    }
                    None => (None, None),
                };
                let l3 = fs
                    .read(&format!("{t}/cache/index3/level"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .filter(|&lvl| lvl == 3)
                    .and_then(|_| {
                        fs.read(&format!("{t}/cache/index3/size"))
                            .ok()
                            .and_then(|s| cache_size(&s))
                    });
                CpuSysfs {
                    core_key,
                    num_key,
                    l3,
                    core_readable: true,
                }
            }
            Err(_) => CpuSysfs {
                core_key: None,
                num_key: None,
                l3: None,
                core_readable: false,
            },
        };
        self.per_cpu
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(c, info.clone());
        info
    }

    fn online_present_cpus(&self, fs: &dyn Fs) -> Option<&[usize]> {
        self.online_present
            .get_or_init(|| {
                if !cfg!(target_os = "linux") {
                    return None;
                }
                let sys = "/sys/devices/system/cpu";
                let online = cpu_list(&fs.read(&format!("{sys}/online")).ok()?)?;
                let present = cpu_list(&fs.read(&format!("{sys}/present")).ok()?)?;
                let cpus: Vec<usize> = present
                    .iter()
                    .copied()
                    .filter(|c| online.contains(c))
                    .collect();
                Some(cpus)
            })
            .as_deref()
    }

    fn topology_from_cpus(&self, fs: &dyn Fs, cpus: &[usize]) -> Option<Topology> {
        if cpus.is_empty() {
            return None;
        }
        let mut cores = std::collections::BTreeSet::new();
        let mut l3: Option<u64> = None;
        for &c in cpus {
            let info = self.cpu_info(fs, c);
            let nk = info.num_key?;
            let sz = info.l3?;
            cores.insert(nk);
            if *l3.get_or_insert(sz) != sz {
                return None;
            }
        }
        Some(Topology {
            phys: cores.len(),
            logical: cpus.len(),
            l3: l3?,
        })
    }

    fn phys_from_allowed(&self, fs: &dyn Fs, allowed: &str) -> Option<usize> {
        let mut cores = std::collections::BTreeSet::new();
        for part in allowed.split(',') {
            let (a, b) = part.split_once('-').unwrap_or((part, part));
            let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
            for c in a..=b {
                let info = self.cpu_info(fs, c);
                if !info.core_readable {
                    continue;
                }
                cores.insert(info.core_key?);
            }
        }
        (!cores.is_empty()).then_some(cores.len())
    }

    fn l3(&self, fs: &dyn Fs) -> Option<u64> {
        *self.l3.get_or_init(|| {
            if !cfg!(target_os = "linux") {
                return None;
            }
            // Fast path: reuse cached cpu0 L3 if already read.
            if let Some(info) = self
                .per_cpu
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&0)
                .cloned()
            {
                if info.l3.is_some() {
                    return info.l3;
                }
            }
            l3_of(fs)
        })
    }

    fn machine(&self, fs: &dyn Fs) -> &Option<Topology> {
        self.machine.get_or_init(|| {
            let cpus = self.online_present_cpus(fs)?;
            self.topology_from_cpus(fs, cpus)
        })
    }

    fn phys_and_target(&self, fs: &dyn Fs) -> (Option<usize>, Option<Topology>) {
        if !cfg!(target_os = "linux") {
            return (None, None);
        }
        let Some(allowed) = allowed_list(fs) else {
            return (None, None);
        };
        {
            let last = self.target.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((ref list, phys, ref t)) = *last {
                if *list == allowed {
                    return (phys, t.clone());
                }
            }
        }
        let phys = self.phys_from_allowed(fs, &allowed);
        let target = cpu_list(&allowed).and_then(|set| {
            let op = self.online_present_cpus(fs)?;
            let cpus: Vec<usize> = op.iter().copied().filter(|c| set.contains(c)).collect();
            self.topology_from_cpus(fs, &cpus)
        });
        let mut last = self.target.lock().unwrap_or_else(|e| e.into_inner());
        *last = Some((allowed, phys, target.clone()));
        (phys, target)
    }

    /// Single-pass machine discovery sharing per-CPU sysfs reads across `phys`, `target`,
    /// `machine`, and `l3`.
    fn discover(
        &self,
        fs: &dyn Fs,
    ) -> (
        Option<usize>,
        Option<Topology>,
        Option<Topology>,
        Option<u64>,
    ) {
        let (phys, target) = self.phys_and_target(fs);
        let machine = self.machine(fs).clone();
        let l3 = self.l3(fs);
        (phys, target, machine, l3)
    }
}

/// `trimmed` on this machine (`Machine::here`), reading the affinity and the quota only
/// at a cell's thread count and plan, with the kernels (`trimmed_read`)
fn trimmed_here(threads: usize, plan: Plan, k: Kernels) -> Option<(usize, bool)> {
    match overridden() {
        Some(m) => trimmed(threads, plan, k, &m),
        None => trimmed_read(threads, plan, k, &RealFs, &FACTS),
    }
}

/// `trimmed(threads, plan, k, &Machine::read(fs, cache))`, the cheap conditions first: off
/// every cell, or without the kernels, `trimmed` is None whatever the affinity and quota,
/// so they aren't read
fn trimmed_read(
    threads: usize,
    plan: Plan,
    k: Kernels,
    fs: &dyn Fs,
    cache: &MachineCache,
) -> Option<(usize, bool)> {
    pinned_cell(threads, plan).or(shared_cell_any(threads, plan))?;
    if !general_kernels(k) {
        return None;
    }
    trimmed(threads, plan, k, &Machine::read(fs, cache))
}

/// Testing: `f` run with `Machine::here` answering `m` on this thread, so that the plan
/// policy (`Plan::for_threads`) and the general dispatch (`trimmed`, `whole_output_workers`) see
/// that machine and the default constructors (`StreamDecoder::new`, `BzReader::parallel`,
/// `decode_parallel`) choose as they would on it, by their own dispatch. Restored on return
/// or unwind; other threads are unaffected.
#[doc(hidden)]
pub fn with_machine<T>(m: Machine, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Machine>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let m = self.0.take();
            MACHINE.with(|c| *c.borrow_mut() = m);
        }
    }
    let _restore = Restore(MACHINE.with(|c| c.borrow_mut().replace(m)));
    f()
}

/// What `StreamDecoder::new` built, as `observe_builds` records it
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Built {
    pub service: bool,
    pub pipelined: bool,
    pub threads: usize,
    pub window: u64,
    /// the service core's counts once `observe_builds`'s `f` had returned (None otherwise)
    pub counts: Option<ServiceCounts>,
}

/// Testing: `f`'s result, and every decoder `StreamDecoder::new` built on this thread while
/// it ran (so through `BzReader::parallel`, `parallel_with` and `decode_parallel` too), with
/// the service core's counts read once `f` returned: what the default dispatch chose, and
/// what that decoder then did
#[doc(hidden)]
pub fn observe_builds<T>(f: impl FnOnce() -> T) -> (T, Vec<Built>) {
    struct Restore(Option<Builds>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let v = self.0.take();
            BUILT.with(|c| *c.borrow_mut() = v);
        }
    }
    let restore = Restore(BUILT.with(|c| c.borrow_mut().replace(Vec::new())));
    let t = f();
    let got = BUILT.with(|c| c.borrow_mut().take()).unwrap_or_default();
    drop(restore);
    let got = got
        .into_iter()
        .map(|(mut b, hub)| {
            b.counts = hub.map(|h| h.counts());
            b
        })
        .collect();
    (t, got)
}

/// `observe_builds`'s record of `dec`, if it is running on this thread
fn record_built(dec: &StreamDecoder) {
    BUILT.with(|c| {
        if let Some(v) = c.borrow_mut().as_mut() {
            v.push((
                Built {
                    service: dec.is_service(),
                    pipelined: dec.pipelined,
                    threads: dec.threads,
                    window: dec.shared.slots,
                    counts: None,
                },
                dec.hub.clone(),
            ));
        }
    });
}

/// The kernels the cells were measured with: AVX2 (with BMI1) and the CLMUL CRC, as
/// `Kernels::detect` finds them (instruction sets, never the CPU's identity), on x86-64
/// Linux, the only OS whose topology this reads. The scalar kernels, or any other mix, keep
/// the plan.
fn general_kernels(k: Kernels) -> bool {
    k.avx2 && k.clmul && cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

/// The blocks in flight for `plan` when a caller asked for `slots` on `threads` threads:
/// as many a worker as asked (a team counting as one worker), at least one each. Workers
/// trimmed at a cell (`trimmed`) scale it as teams do: 28 blocks for 7 workers where 20
/// threads were asked with 4 a thread, not 80, and 28 where 10 were, not 40; 24 for 6 where
/// 8 were, not 32; 20 for 5 where 6 were, not 24. On the i9-10900K the 80-block window cost
/// 7.5% more CPU at 20 threads for the same wall (#145 LOG 6913804367, `just
/// bench-lazy-place`). Every other plan of workers keeps the window asked.
fn window(plan: Plan, threads: usize, slots: usize, trimmed: bool) -> usize {
    match plan {
        Plan::Workers(n) if trimmed => (slots.saturating_mul(n) / threads.max(1)).max(n),
        Plan::Workers(_) => slots,
        Plan::Teams { teams, .. } => (slots.saturating_mul(teams) / threads.max(1)).max(teams),
    }
}

/// The lazy workers the default decoder runs pinned one CPU a core on exactly 10 threads
/// asked (`trim_cell`), in place of the plan's ten: lazy whatever `LAZY_FROM_THREADS` says.
/// 7 (window 28) to 0.5.36. The second 0.5.37 §5c sweep (`bench-recalibrate-0537-retuned` at
/// 6ea9d4e0, pinned family, the frozen design) adopted lazy 6/24 over 7/28: Wikidata x4
/// 0.9946 [0.9924, 0.9969] (Holm over 14 cells; the six sweeps before it lie between 0.9944
/// and 1.0016, so level), text 0.9066 [0.8767, 0.9376], random inconclusive, peak memory 0.89 to 0.96
/// of 7/28's
pub const TRIMMED_WORKERS: usize = 6;

/// The fewest cores (and threads asked) one CPU a core (`pinned_one_a_core`) at which the
/// default decoder takes `trim_cell`'s cells. Measured on the i9-10900K pinned within its
/// cores at 4, 6, 8 and 10 threads (`trimmed_workers`); there is no cell below 4.
pub const PINNED_FROM_CORES: usize = 4;

/// The fewest physical cores of a shared affinity (`shared_cores`: every core's SMT
/// siblings) on which the default decoder trims its workers past the cores (`shared_cell`:
/// two fewer than the cores, lazy). Measured on ten cores (the i9-10900K unpinned, journal
/// §76: lazy 8/32 against 7/28, 9/36 and 10/40, `bench-kernel-count`); fewer cores keep the
/// plan until measured (owner direction, 17 December 2026: the older route below the
/// evidence, chosen by core count). More cores are unmeasured.
pub const SHARED_FROM_CORES: usize = 10;

/// The fewest physical cores of a shared affinity on which the whole-output entry points
/// take the whole-block routes (`whole_output_workers`: the direct contiguous attempt of
/// `decode_parallel`, the pool of `BzReader::parallel_in_memory`), at least as many
/// threads asked as cores. Measured on ten cores (#3296, `bench-pool-osf-vs-shipped`:
/// 0.8445 [0.8316, 0.8577] of the stream decoder's wall on Wikidata x4 at 10 threads; the
/// direct route, #3486 and the 0.5.31-0.5.33 release runs) and moved to eight by the frozen
/// rule 1 of `bench-general-dispatch-i9` (research/composition-probes/general-dispatch-i9;
/// eight whole cores of the i9 at 16 threads: 0.9478 [0.9239, 0.9723] of the stream
/// decoder's wall on Wikidata x4, no corpus a confirmed loss; four and six cores not
/// supported). Fewer cores keep the stream decoder. More cores are unmeasured.
pub const DIRECT_FROM_CORES: usize = 8;

/// The fewest physical cores on which `BzReader::parallel_in_memory` pinned one CPU a core
/// (`pinned_one_a_core`) takes the `par_fused` whole-block pool (`pool_workers`). Measured
/// by `bench-par-fused-breadth-i9` (`origin/evidence` `fee76d7b1`,
/// `PROMOTE_SCOPED(6c_6t, all_8t, all_10t)`) and extended to `1c_1t..4c_4t` by
/// `bench-par-fused-lowt-i9` (`origin/evidence` `10e99628`,
/// `PROMOTE_LOWT_SCOPED(strict=1c_1t,2c_2t,3c_3t,4c_4t;spare=all_2t,all_3t,all_4t,all_6t)`):
/// Wikidata wall ratios 0.681x/0.687x (`1c_1t`), 0.625x/0.623x (`2c_2t`), 0.586x/0.588x
/// (`3c_3t`), 0.852x/0.845x (`4c_4t`, x4 0.873x/0.876x), 0.884x/0.891x (`6c_6t`, x4
/// 0.940x/0.938x), zero guard regressions; `5c_5t` is interpolated between passing `4c_4t`
/// and `6c_6t`. That run's source is 0.5.34's. 0.5.35 left the stream decoder's kernel at 1-3
/// threads alone (`Plan::Workers`, not lazy) and sped it up at pinned 4 by 0.906 [0.884,
/// 0.928]; `4c_4t` stays below 1 against that even if the pool had gained nothing.
pub const PAR_FUSED_PINNED_FROM_CORES: usize = 1;

/// The most threads, below `DIRECT_FROM_CORES`, at which a shared affinity takes the pool with
/// one spare core (`pool_workers`): `all_2t` and `all_3t` of `bench-par-fused-lowt-i9`
/// (Wikidata 0.480x and 0.508x). `all_4t` and `all_6t` passed too, but on Wikidata x4 by only
/// 5% and 1.4%, less than 0.5.35 then took off the stream decoder; 4-7 wait for a run on the
/// 0.5.35 kernels (`par-fused-lowt-0535-queue`).
pub const PAR_FUSED_SPARE_TO_THREADS: usize = 3;

thread_local! {
    /// `with_general_from`'s cores, while it runs on this thread
    static FROM_CORES: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Bench arms and tests: `f` run with the core thresholds (`PINNED_FROM_CORES`,
/// `SHARED_FROM_CORES`, `DIRECT_FROM_CORES`, `PAR_FUSED_PINNED_FROM_CORES`) answering
/// `cores` on this thread: 1 applies the general rule at every core count (from 4 cores for
/// the shared trim, which keeps at least two workers; from 2 cores for the whole-block
/// routes), and `usize::MAX` the older route everywhere (the plan's decoder, and the stream
/// decoder for whole outputs, whatever the affinity). Restored on return or unwind.
#[doc(hidden)]
pub fn with_general_from<T>(cores: usize, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<usize>);
    impl Drop for Restore {
        fn drop(&mut self) {
            FROM_CORES.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(FROM_CORES.with(|c| c.replace(Some(cores))));
    f()
}

/// A core threshold, or `with_general_from`'s
fn from_cores(threshold: usize) -> usize {
    FROM_CORES.with(|c| c.get()).unwrap_or(threshold)
}

/// The workers of the whole-block routes where `decode_parallel` (and, without `par-fused`,
/// `BzReader::parallel_in_memory`) at `threads` on machine `m` with kernels `k` take them in
/// place of `StreamDecoder::new`'s decoder: one a physical core, at most the threads asked
/// (`min(threads, cores)`; the direct attempt's own cap, ten, includes the caller). That is
/// on a shared affinity (`shared_cores`) of at least `DIRECT_FROM_CORES` physical cores, at
/// least as many threads asked as cores, with the kernels and no CPU quota. `None` everywhere
/// else: one CPU a core, fewer threads than cores, a quota, a forced plan (`with_plan`).
///
/// On the i9-10900K unpinned that is 10 from 10 threads asked, as before this was general:
/// the direct attempt asked for the threads (ten at most) and the pool took nine.
#[doc(hidden)]
pub fn whole_output_workers(threads: usize, k: Kernels, m: &Machine) -> Option<usize> {
    if FORCED.with(|c| c.get()).is_some() || !general_kernels(k) || m.quota != Quota::Unlimited {
        return None;
    }
    let t = m.target.as_ref()?;
    (shared_cores(t) && threads >= t.phys && t.phys >= from_cores(DIRECT_FROM_CORES).max(2))
        .then(|| threads.min(t.phys))
}

/// `whole_output_workers` on this machine (`Machine::here`), the cheap conditions first: below
/// the threshold's threads or without the kernels the affinity and quota aren't read
pub(crate) fn whole_output_workers_here(threads: usize, k: Kernels) -> Option<usize> {
    if FORCED.with(|c| c.get()).is_some()
        || threads < from_cores(DIRECT_FROM_CORES).max(2)
        || !general_kernels(k)
    {
        return None;
    }
    whole_output_workers(threads, k, &Machine::here())
}

/// The whole-block pool's background workers beside the delivering caller where
/// `BzReader::parallel_in_memory` runs the pool (`workers + 1` active cores total).
///
/// With the default `par-fused` feature (`bench-par-fused-breadth-i9`,
/// `PROMOTE_SCOPED(6c_6t, all_8t, all_10t)`, and `bench-par-fused-lowt-i9`,
/// `PROMOTE_LOWT_SCOPED(strict=1c_1t,2c_2t,3c_3t,4c_4t;spare=all_2t,all_3t,all_4t,all_6t)`),
/// this admits:
/// - pinned one CPU a core (`pinned_one_a_core`) from `PAR_FUSED_PINNED_FROM_CORES` (1)
///   cores and threads, strictly `threads - 1` background workers beside the caller (`1c_1t`
///   runs `0` background workers; `5c_5t` is interpolated between passing `4c_4t` and `6c_6t`);
/// - shared affinity (`shared_cores`) of at least `DIRECT_FROM_CORES` (8) physical cores:
///   - `threads >= DIRECT_FROM_CORES` (`all_8t`, `all_10t`, ...): `min(threads, phys) - 1`
///     background workers (strict `min(threads, phys)` total OS threads);
///   - `2 <= threads <= PAR_FUSED_SPARE_TO_THREADS` (`all_2t`, `all_3t`): `threads`
///     background workers (`threads + 1` total OS threads for spare-core parity with
///     `StreamDecoder`'s scanner thread, still 2 fewer OS threads than `StreamDecoder`).
///
/// Every other regime (`all_1t` which lost on `text`, `all_4t` to `all_7t` until they are
/// measured on the 0.5.35 kernels, `<8` shared cores, CPU quota, missing AVX2 or CLMUL,
/// forced `with_plan`, or `with_general_from(usize::MAX)`) returns `None` and falls back to
/// `StreamDecoder`. Without `par-fused`, this defers to `whole_output_workers`.
#[doc(hidden)]
pub fn pool_workers(threads: usize, k: Kernels, m: &Machine) -> Option<usize> {
    #[cfg(feature = "par-fused")]
    {
        if FORCED.with(|c| c.get()).is_some() || !general_kernels(k) || m.quota != Quota::Unlimited
        {
            return None;
        }
        let t = m.target.as_ref()?;
        let pinned_min = from_cores(PAR_FUSED_PINNED_FROM_CORES).max(1);
        let shared_min = from_cores(DIRECT_FROM_CORES).max(2);
        if pinned_one_a_core(threads, t) && threads >= pinned_min {
            Some(threads.min(t.phys).saturating_sub(1))
        } else if shared_cores(t) && t.phys >= shared_min {
            if threads >= shared_min {
                Some(threads.min(t.phys).saturating_sub(1).max(1))
            } else if (2..=PAR_FUSED_SPARE_TO_THREADS).contains(&threads) {
                // Spare-core parity (`bench-par-fused-lowt-i9`): matches `StreamDecoder`'s
                // extra scanner core without exceeding the physical core count; still fewer
                // OS threads than `StreamDecoder` (which also spawns a feeder thread).
                Some(threads.min(t.phys.saturating_sub(1)))
            } else {
                None
            }
        } else {
            None
        }
    }
    #[cfg(not(feature = "par-fused"))]
    {
        whole_output_workers(threads, k, m).map(|w| w.saturating_sub(1).max(1))
    }
}

/// `pool_workers` on this machine (`Machine::here`), cheap checks before reading affinity
pub(crate) fn pool_workers_here(threads: usize, k: Kernels) -> Option<usize> {
    #[cfg(feature = "par-fused")]
    {
        let min_threads = from_cores(PAR_FUSED_PINNED_FROM_CORES)
            .min(from_cores(DIRECT_FROM_CORES))
            .max(1);
        if FORCED.with(|c| c.get()).is_some() || threads < min_threads || !general_kernels(k) {
            return None;
        }
        pool_workers(threads, k, &Machine::here())
    }
    #[cfg(not(feature = "par-fused"))]
    {
        whole_output_workers_here(threads, k).map(|w| w.saturating_sub(1).max(1))
    }
}

/// Background worker count (besides the calling thread) for `BzReader::parallel`'s chunk-indexed
/// composed front-end path (`src/stream_composed.rs`), admitted strictly on general properties
/// (never CPU identity): `threads >= 4`, at least 4 physical cores available, general kernels
/// (AVX2 + PCLMULQDQ), unlimited CPU quota, no forced plan, and no research instrumentation
/// features that require the serial scanner.
#[doc(hidden)]
pub fn composed_workers(threads: usize, k: Kernels, m: &Machine) -> Option<usize> {
    if cfg!(any(
        feature = "scan-oracle",
        feature = "ideal-construction",
        feature = "ideal-mtf",
        feature = "ideal-rle1",
        feature = "ideal-delivery",
        feature = "phase-counters",
        feature = "census",
        feature = "trace",
        feature = "walk-stats",
        feature = "wait-stats",
        feature = "kernel-hits",
        feature = "memory-lever",
    )) || FORCED.with(|c| c.get()).is_some()
        || threads < 4
        || !general_kernels(k)
        || m.quota != Quota::Unlimited
    {
        return None;
    }
    let phys = m.target.as_ref().map(|t| t.phys).or(m.phys)?;
    if phys < 4 {
        return None;
    }
    Some(threads.min(phys).saturating_sub(1).max(1))
}

/// [`composed_workers`] on this machine (`Machine::here`), cheap checks before reading affinity.
pub(crate) fn composed_workers_here(threads: usize, k: Kernels) -> Option<usize> {
    if cfg!(any(
        feature = "scan-oracle",
        feature = "ideal-construction",
        feature = "ideal-mtf",
        feature = "ideal-rle1",
        feature = "ideal-delivery",
        feature = "phase-counters",
        feature = "census",
        feature = "trace",
        feature = "walk-stats",
        feature = "wait-stats",
        feature = "kernel-hits",
        feature = "memory-lever",
    )) || FORCED.with(|c| c.get()).is_some()
        || threads < 4
        || !general_kernels(k)
    {
        return None;
    }
    composed_workers(threads, k, &Machine::here())
}

/// The lazy workers the default decoder runs pinned one CPU a core on exactly 8 threads
/// asked (`trim_cell`), in place of the plan's eight lazy workers
pub const TRIMMED_AT_EIGHT: usize = 6;

/// The lazy workers the default decoder runs pinned one CPU a core on exactly 6 threads
/// asked (`trim_cell`), in place of the plan's six eager workers. Eager (`Cells`) to 0.5.6;
/// lazy (`OpenCells`) from 0.5.7, by 0.5.7's recalibration (`bench-recalibrate-057`,
/// recalibrate-057/run-20261119T185157Z: lazy 5/20 took 0.9340 [0.9264, 0.9417] of eager
/// 5/20's wall on Wikidata, at 0.844 of its peak memory)
pub const TRIMMED_AT_SIX: usize = 5;

/// The lazy workers the default decoder runs pinned one CPU a core on exactly 4 threads
/// asked (`trim_cell`), in place of the plan's four eager workers. Eager (`Cells`) to
/// 0.5.25; lazy (`OpenCells`) from 0.5.26, by 0.5.25's recalibration on the OSF-default
/// candidate (`bench-recalibrate-0525-osf`, recalibrate-0525-osf/run-20261213T235705Z at
/// a69b94ad: lazy 3/12 took 0.6707 [0.6604, 0.6812] of eager 3/12's wall on Wikidata x4,
/// text 1.0117 [0.9930, 1.0308], random 1.0034 [0.9877, 1.0193], at 0.537 of its peak
/// memory on Wikidata). The same retune adopted at 0.5.24's recalibration failed that
/// release's §3.5 gate on text at 4 threads and was reverted (#2703, #2709)
pub const TRIMMED_AT_FOUR: usize = 3;

/// The cells pinned one CPU a core on exactly the threads asked (`pinned_one_a_core`), by
/// thread count and the plan there: the workers in place of the plan's, and whether they
/// invert with lazy letters, as the measured arm did (`trimmed` adds the affinity, kernels
/// and quota). The front end (the scanner) shares the cores the workers have, so a worker
/// fewer frees one; measured on the i9-10900K pinned within its cores, the same shape at
/// every core count from 4 to 10 (`trimmed_workers` lists the runs).
fn trim_cell(threads: usize, plan: Plan) -> Option<(usize, bool)> {
    match threads {
        t if t >= TRIM_FROM_THREADS && plan == Plan::Workers(TRIM_FROM_THREADS) => {
            Some((TRIMMED_WORKERS, true))
        }
        9 if plan == Plan::Workers(9) => Some((7, true)),
        8 if plan == Plan::Workers(8) => Some((TRIMMED_AT_EIGHT, true)),
        7 if plan == Plan::Workers(7) => Some((6, true)),
        6 if plan == Plan::Workers(6) => Some((TRIMMED_AT_SIX, true)),
        4 if plan == Plan::Workers(4) => Some((TRIMMED_AT_FOUR, true)),
        _ => None,
    }
}

/// `trim_cell` from `PINNED_FROM_CORES` threads asked (`with_general_from` moves it)
fn pinned_cell(threads: usize, plan: Plan) -> Option<(usize, bool)> {
    trim_cell(threads, plan).filter(|_| threads >= from_cores(PINNED_FROM_CORES))
}

/// The cell on a shared affinity of `phys` physical cores (`shared_cores`), as
/// `trim_cell`: at least as many threads asked as cores, on at least `SHARED_FROM_CORES`
/// cores, where the plan is a worker a core: two workers fewer, lazy, the window scaled to
/// them (`shared_workers`: 8/32 on ten cores, journal §76; 7/28 before), except exactly as
/// many threads as cores on ten (`shared_workers_at`: 6/24, the 0.5.35 §5c sweep), and exactly
/// twelve on ten (7/28, the 0.5.37 §5c sweep). Below the cores,
/// none: unpinned on the i9, the pinned trims took 1.000, 1.009 and 1.214 of the plan's
/// wall at 8, 6 and 4 threads, their pinned gains a scheduling effect. (At 4 to 7 threads
/// asked the plan's own workers invert with the lazy kernel on any machine,
/// `Plan::open_at_full_count`: journal §76, `bench-kernel-count`, lazy over eager 0.922 at
/// 4 to 0.639 at 7.)
fn shared_cell(threads: usize, plan: Plan, phys: usize) -> Option<(usize, bool)> {
    (threads >= phys && phys >= from_cores(SHARED_FROM_CORES).max(4) && plan == Plan::Workers(phys))
        .then(|| (shared_workers_at(threads, phys), true))
}

/// Whether `shared_cell` can hold at `threads` with `plan` on some shared affinity (the
/// cheap condition of `trimmed_read`, without the machine)
fn shared_cell_any(threads: usize, plan: Plan) -> Option<(usize, bool)> {
    match plan {
        Plan::Workers(n) => shared_cell(threads, plan, n),
        Plan::Teams { .. } => None,
    }
}

/// The lazy workers past the cores on a shared affinity of `phys` physical cores: two
/// fewer, one core's pair left to the scanner and the caller (journal §76 on ten cores: 8,
/// 9 and 10 lazy workers tied on wall and 8 cost about 5% less CPU and 4% less peak RSS
/// than 10; 7 took 1.049 [1.002, 1.098] of 8's wall)
pub fn shared_workers(phys: usize) -> usize {
    phys.saturating_sub(2).max(1)
}

/// The cores of the one shared affinity measured with exactly as many threads asked as
/// cores (the i9-10900K unpinned at 10 threads), and the lazy workers the default decoder
/// runs there in place of `shared_workers`' (the window scaled to them, 6/24). The 0.5.35
/// §5c sweep (`bench-recalibrate-0535` at 7dd82f53, unpinned family, frozen 0.5.34 design)
/// adopted lazy 6/24 over the shipped 8/32 at 10 threads: Wikidata x4 0.9841 [0.9795,
/// 0.9888] (Holm over 25 cells), text 0.8202 [0.7935, 0.8479], random inconclusive, peak
/// memory 0.81 to 0.90 of 8/32's. At 12 to 20 threads 8/32 stayed (12 until 0.5.37,
/// `SHARED_AT_TWELVE_WORKERS`); other core counts are unmeasured and keep `shared_workers`.
pub const SHARED_AT_CORES: usize = 10;
pub const SHARED_AT_CORES_WORKERS: usize = 6;

/// The lazy workers at exactly 12 threads asked on the same ten shared cores, the window
/// scaled to them (7/28). The 0.5.37 §5c sweep (`bench-recalibrate-0535-retuned` at fbc95900,
/// unpinned family, the same frozen design) adopted lazy 7/28 over the shipped 8/32 there:
/// Wikidata x4 0.9805 [0.9726, 0.9884] (Holm over 25 cells), text 0.8846 [0.8598, 0.9102],
/// random inconclusive, peak memory within the gate. At 16 and 20 threads 8/32 stayed; 11
/// and the other counts are unmeasured and keep `shared_workers`.
pub const SHARED_AT_TWELVE_WORKERS: usize = 7;

/// `shared_cell`'s workers at `threads` asked on `phys` shared cores
pub fn shared_workers_at(threads: usize, phys: usize) -> usize {
    match (threads, phys) {
        (SHARED_AT_CORES, SHARED_AT_CORES) => SHARED_AT_CORES_WORKERS,
        (12, SHARED_AT_CORES) => SHARED_AT_TWELVE_WORKERS,
        _ => shared_workers(phys),
    }
}

/// The workers the default decoder runs at `threads` with the plan `plan` on machine `m`
/// with kernels `k`, in place of the plan's, and whether they are lazy (`trimmed_workers`
/// gives the count alone): `None` off every cell. Pinned one CPU a core on exactly the
/// threads asked, `trim_cell`'s; on a shared affinity, `shared_cell`'s; never another
/// affinity, without the kernels (`general_kernels`) or under any CPU quota. The rule reads
/// the affinity's shape and physical cores, the kernels and the quota, never the CPU's
/// vendor, family, model or name.
pub fn trimmed(threads: usize, plan: Plan, k: Kernels, m: &Machine) -> Option<(usize, bool)> {
    if !general_kernels(k) || m.quota != Quota::Unlimited {
        return None;
    }
    let t = m.target.as_ref()?;
    if pinned_one_a_core(threads, t) {
        pinned_cell(threads, plan)
    } else if shared_cores(t) {
        shared_cell(threads, plan, t.phys)
    } else {
        None
    }
}

/// The workers the default decoder runs at `threads` with the plan `plan`
/// (`Plan::for_threads`) on machine `m` with kernels `k`, in place of the plan's, the window
/// scaled to them, 4 blocks a worker at 4 a thread asked (`StreamDecoder::new`, `window`):
/// `None` off the cells (`trimmed` gives the kernel too). The evidence, all of it from the
/// i9-10900K (other CPUs are unmeasured):
///
/// **Pinned** one CPU on each of exactly the threads asked, no two on a core
/// (`pinned_one_a_core`):
/// - 10 threads, lazy 7/28 over lazy 10/40: 0.881 to 0.889 (`TRIMMED_WORKERS`; #515, LOG
///   6943194948, and `bench-unpinned`'s pinned rows); from 0.5.37, lazy 6/24 over lazy 7/28:
///   0.9946 [0.9924, 0.9969] on Wikidata x4 and 0.9066 [0.8767, 0.9376] on text (the second
///   0.5.37 §5c sweep, recalibrate-0537-retuned/run-20261225T012817Z);
/// - 8 threads, lazy 6/24 over lazy 8/32: 0.925 [0.918, 0.933] (`TRIMMED_AT_EIGHT`;
///   `bench-workers-sweep-low`, LOG 6945639925, REVIEW 6946555118);
/// - 6 threads, eager 5/20 over eager 6/24: 0.938 (`TRIMMED_AT_SIX`; `bench-eager-trim`, LOG
///   6947274621); from 0.5.7, lazy 5/20 (`OpenCells`) over eager 5/20: 0.9340 [0.9264,
///   0.9417] (`bench-recalibrate-057`, recalibrate-057/run-20261119T185157Z);
/// - 4 threads, eager 3/12 over eager 4/16: 0.959 (`TRIMMED_AT_FOUR`; LOG 6947274621); from
///   0.5.26, lazy 3/12 (`OpenCells`) over eager 3/12: 0.6707 [0.6604, 0.6812]
///   (`bench-recalibrate-0525-osf`, recalibrate-0525-osf/run-20261213T235705Z).
///
/// **Shared** (`shared_cores`, `shared_cell`): on ten cores at exactly 10 threads asked,
/// lazy 6/24 (`shared_workers_at`, the 0.5.35 §5c sweep: 0.9841 [0.9795, 0.9888] of 8/32's
/// wall on Wikidata x4); at exactly 12, lazy 7/28 (the 0.5.37 §5c sweep: 0.9805 [0.9726,
/// 0.9884] of 8/32's); at every other count from 11, lazy 8/32 (journal §76: lazy 7/28 took 1.049 [1.002, 1.098] of 8/32's wall); before it lazy
/// 7/28, measured unpinned at 10 threads at 0.873 [0.866, 0.880] of lazy 10/40
/// (`bench-unpinned`, LOG 6949008682), and by #524 at 12 to 20.
pub fn trimmed_workers(threads: usize, plan: Plan, k: Kernels, m: &Machine) -> Option<usize> {
    trimmed(threads, plan, k, m).map(|(n, _)| n)
}

/// Whether the affinity `t` is one CPU on each of exactly `threads` distinct cores, no two
/// of its CPUs sharing a core: the measured class, pinned as every sweep pinned its arms
/// within the cores. Not a wider mask of one CPU a core (0-7 at 4 threads): more cores than
/// threads leave the front end cores the runs never had (the Researcher's REVIEW
/// 6948628221)
fn pinned_one_a_core(threads: usize, t: &Topology) -> bool {
    t.phys == threads && t.logical == threads
}

/// Whether the affinity `t` holds every SMT sibling of its cores (at least two CPUs a
/// physical core, all of them): the shape of an unpinned process on an SMT machine, or one
/// restricted to whole cores
fn shared_cores(t: &Topology) -> bool {
    t.phys > 0 && t.logical >= 2 * t.phys
}

/// `Plan::for_threads` on a machine of `phys` physical cores and an L3 of `l3` bytes
pub(crate) fn plan_with(threads: usize, phys: Option<usize>, l3: Option<u64>) -> Plan {
    let Some(phys) = phys else {
        return Plan::Workers(threads);
    };
    let cores = threads.min(phys);
    if cores < COOP_MIN_CORES || (threads < WORKERS_BELOW_THREADS && threads <= phys) {
        return Plan::Workers(threads);
    }
    // more threads than physical cores, on 8 to 10 of them: lazy workers, one a core, the
    // extra hardware threads left idle. On the i9-10900K they beat the teams by 5-7% at 12 to
    // 20 threads (#145, `just bench-lazy-cap`), where workers on SMT siblings lose and the
    // teams gain nothing past the cores
    if threads > phys && (LAZY_FROM_THREADS..WORKERS_BELOW_THREADS).contains(&phys) {
        return Plan::Workers(phys);
    }
    let cap = l3.map_or(4, |b| {
        ((0.7 * b as f64) / FULL_TABLE).round().max(1.0) as usize
    });
    Plan::Teams {
        teams: (cores / 2).min(cap).max(1),
        k: 2,
    }
}

/// The physical cores of the CPUs this process may use, where the OS says (Linux: the CPUs
/// in this process's affinity, `Cpus_allowed_list`, grouped by their sysfs package and
/// core ids), so a process limited to some CPUs counts only their cores
fn physical_cores() -> Option<usize> {
    physical_cores_of(&RealFs)
}

/// `physical_cores` as `fs` shows it
fn physical_cores_of(fs: &dyn Fs) -> Option<usize> {
    #[cfg(target_os = "linux")]
    {
        let status = fs.read("/proc/self/status").ok()?;
        let allowed = status
            .lines()
            .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))?
            .trim()
            .to_string();
        let mut cores = std::collections::BTreeSet::new();
        for part in allowed.split(',') {
            let (a, b) = part.split_once('-').unwrap_or((part, part));
            let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
            for c in a..=b {
                let t = format!("/sys/devices/system/cpu/cpu{c}/topology");
                let Ok(core) = fs.read(&format!("{t}/core_id")) else {
                    continue; // (an allowed CPU that is offline)
                };
                let pkg = fs.read(&format!("{t}/physical_package_id")).ok()?;
                cores.insert((pkg.trim().to_string(), core.trim().to_string()));
            }
        }
        (!cores.is_empty()).then_some(cores.len())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = fs;
        None
    }
}

/// The last-level cache's size, where the OS says (Linux: cpu0's level-3 cache), read now
/// (`FACTS` keeps it once a process)
#[cfg(test)]
fn l3_bytes() -> Option<u64> {
    l3_of(&RealFs)
}

/// `l3_bytes` as `fs` shows it
fn l3_of(fs: &dyn Fs) -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let s = fs
            .read("/sys/devices/system/cpu/cpu0/cache/index3/size")
            .ok()?;
        let s = s.trim();
        let (num, mult) = match s.as_bytes().last()? {
            b'K' => (&s[..s.len() - 1], 1u64 << 10),
            b'M' => (&s[..s.len() - 1], 1 << 20),
            _ => (s, 1),
        };
        num.parse::<u64>().ok().map(|n| n * mult)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = fs;
        None
    }
}

/// The service core's hub under Miri's race detector: its threads (feeder, service
/// workers, teams), queues, buffer bounds and wake-ups, on a stream small enough to
/// interpret (four streams of a small block each, as Python's bz2 writes them)
#[cfg(test)]
mod lazy_as_tests {
    use super::*;

    /// `new_lazy_as` is `new` with the lazy kernel swapped and nothing else: the same
    /// threads, window and (where production is not lazy) kernel, at every thread count, on
    /// this machine and on the i9's (ten cores: 12 and 20 threads asked are ten lazy workers)
    #[test]
    fn new_lazy_as_differs_from_new_in_the_kernel_alone() {
        use crate::bwt::{OpenCells, W12LazyCells};
        // (the shipped lazy route's kernel: `OpenCells` from 0.5.7)
        let (lazy, stop) = (
            std::any::type_name::<OpenCells>(),
            std::any::type_name::<W12LazyCells>(),
        );
        let k = Kernels::detect();
        let compare = |t: usize| {
            let slots = SLOTS_PER_THREAD * t;
            let (a, b) = (
                StreamDecoder::new(t, slots, k),
                StreamDecoder::new_lazy_as::<W12LazyCells>(t, slots, k),
            );
            assert_eq!(a.threads, b.threads, "threads at {t}");
            assert_eq!(a.window(), b.window(), "window at {t}");
            assert_eq!(a.kernel == lazy, b.kernel == stop, "kernel at {t}");
            if a.kernel != lazy {
                assert_eq!(a.kernel, b.kernel, "kernel at {t}");
            }
            (b.threads, b.window(), b.kernel)
        };
        for t in 1..=24 {
            compare(t);
        }
        let i9 = with_machine(Machine::of(10, 2, 20 << 20), || {
            [8, 9, 10, 12, 20].map(|t| (t, compare(t)))
        });
        // (the window and the workers are production's, as `new` gives them, whatever the
        // policy: only the kernel is checked here)
        for (t, (threads, _, kernel)) in i9 {
            assert_eq!(kernel, stop, "the i9 at {t}: {kernel}");
            assert!(
                threads <= 10,
                "the i9 at {t}: at most one worker a core, {threads}"
            );
        }
    }
}

#[cfg(test)]
mod service_tests {
    use super::*;

    /// `bz2.compress(b"service core %d " % i * (3 + i), 1)` for i in 0..4, concatenated
    pub(super) const Z: &[u8] = &[
        66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 8, 54, 204, 213, 0, 0, 20, 153, 128, 64, 0, 64, 0,
        10, 32, 153, 0, 32, 0, 34, 191, 213, 79, 81, 147, 66, 12, 152, 142, 105, 17, 214, 214, 167,
        152, 140, 98, 214, 248, 187, 146, 41, 194, 132, 128, 65, 182, 102, 168, 66, 90, 104, 49,
        49, 65, 89, 38, 83, 89, 209, 238, 231, 126, 0, 0, 27, 153, 128, 64, 0, 32, 0, 10, 32, 153,
        0, 32, 0, 49, 6, 76, 64, 85, 71, 168, 201, 167, 4, 33, 211, 101, 148, 120, 194, 24, 97,
        101, 159, 23, 114, 69, 56, 80, 144, 209, 238, 231, 126, 66, 90, 104, 49, 49, 65, 89, 38,
        83, 89, 96, 89, 60, 120, 0, 0, 34, 153, 128, 64, 0, 16, 0, 10, 32, 153, 0, 32, 0, 49, 6,
        76, 64, 138, 158, 161, 234, 105, 177, 34, 68, 226, 105, 42, 117, 60, 152, 145, 49, 49, 42,
        84, 248, 187, 146, 41, 194, 132, 131, 2, 201, 227, 192, 66, 90, 104, 49, 49, 65, 89, 38,
        83, 89, 195, 71, 89, 100, 0, 0, 41, 153, 128, 64, 0, 8, 0, 10, 32, 153, 0, 32, 0, 49, 6,
        76, 64, 138, 158, 161, 234, 105, 176, 96, 193, 224, 232, 104, 244, 124, 56, 48, 112, 112,
        104, 209, 248, 187, 146, 41, 194, 132, 134, 26, 58, 203, 32,
    ];

    pub(super) fn want() -> Vec<u8> {
        (0..4)
            .flat_map(|i| format!("service core {i} ").repeat(3 + i).into_bytes())
            .collect()
    }

    fn run(dec: &StreamDecoder, z: &[u8]) -> (Vec<u8>, Result<(), Error>) {
        dec.write(z.to_vec()).unwrap();
        dec.close();
        let (mut out, mut buf) = (Vec::new(), [0u8; 64]);
        loop {
            match dec.read(&mut buf) {
                Ok(0) => return (out, Ok(())),
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) => return (out, Err(e)),
            }
        }
    }

    /// Each stream's block's stored CRC flipped in turn, and stream `s`'s first block's bit
    fn flipped(s: usize) -> (Vec<u8>, u64) {
        let at: Vec<usize> = (0..Z.len() - 3)
            .filter(|&i| &Z[i..i + 4] == b"BZh1")
            .collect();
        let mut z = Z.to_vec();
        z[at[s] + 4 + 6] ^= 0x10;
        (z, (at[s] as u64 + 4) * 8)
    }

    #[test]
    fn full_count_defaults_preserve_bytes_and_first_error() {
        let mut cases = vec![
            Z.to_vec(),
            Z[..Z.len() / 2].to_vec(),
            Z[..Z.len() - 3].to_vec(),
        ];
        cases.extend((0..4).map(|i| flipped(i).0));
        for k in [Kernels::scalar(), Kernels::detect()] {
            for (case, z) in cases.iter().enumerate() {
                for t in 2..=7 {
                    let eager = StreamDecoder::workers(t, 4 * t, k, false);
                    let want = run(&eager, z);
                    let candidate =
                        with_machine(Machine::default(), || StreamDecoder::new(t, 4 * t, k));
                    assert!(candidate.is_lazy());
                    assert_eq!(run(&candidate, z), want, "case {case}, {t} workers, {k:?}");
                }
            }
        }
    }

    /// A hub as `service_with_fault` makes it, with no threads: `lookahead` blocks of
    /// lookahead and `fronts` front sets
    fn hub(lookahead: usize, fronts: usize) -> Hub {
        hub_with(lookahead, fronts, 1, None)
    }

    /// `hub`, with `backs` back sets and the fault hook given
    fn hub_with(lookahead: usize, fronts: usize, backs: usize, fault: Option<ServiceFault>) -> Hub {
        Hub {
            st: Mutex::new(HubState {
                jobs: Default::default(),
                closed: false,
                prepared: Default::default(),
                walked: Vec::new(),
                fronts: (0..fronts).map(|_| Front::default()).collect(),
                backs: (0..backs).map(|_| Back::default()).collect(),
                live: 0,
                counts: ServiceCounts::default(),
                failed: false,
                exited: 0,
                tokens: (0, 0),
                svc_waits: 0,
                team_waits: 0,
                parked: 0,
            }),
            cv: Condvar::new(),
            lookahead,
            fault,
            threads: 0,
            outer: None,
            fired: Default::default(),
        }
    }

    /// A decoder's shared state, as `service_with_fault` makes it (cancelled or not)
    fn shared(cancelled: bool) -> Shared {
        let shared = Shared::new(4, None);
        if cancelled {
            shared.cancel_locked(&mut shared.lock());
        }
        shared
    }

    /// Wait (yielding, at most `secs`) until `ok` holds of the hub's state, checked under
    /// its lock; whether it did
    fn until(h: &Hub, secs: u64, ok: impl Fn(&HubState) -> bool) -> bool {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        loop {
            if ok(&h.lock()) {
                return true;
            }
            if std::time::Instant::now() > deadline {
                return false;
            }
            std::thread::yield_now();
        }
    }

    /// The wake-up of rule 3 under a controlled schedule (D045's handshake): the service
    /// worker is shown to be parked in its `Condvar::wait` before the pop it must wake on,
    /// not merely given time. Each waiter counts its wait under the hub's lock just before
    /// it waits, and `Condvar::wait` releases that lock only once the thread is waiting, so
    /// a test that then holds the lock and sees the count knows the thread is parked (or,
    /// after a spurious wake-up, blocked on the lock to recheck: the only schedule in which
    /// a missing wake-up could go unseen here). A team's first thread is parked before it
    /// too (waiting for a back set), so the one wake-up a `notify_one` would send can go to
    /// the team, which can't use it, rather than to the service worker.
    ///
    /// Then a team takes the prepared block (`take_prepared`, the rule-3 wake-up) with the
    /// lock never released between that pop and the handshake but by the pop itself, and
    /// nothing else happens until the service worker has taken its job or 10 s (Miri: 120)
    /// have passed: no job fed, no front set returned, no block walked.
    #[test]
    fn miri_a_parked_service_worker_wakes_on_the_pop() {
        let shared = shared(false);
        // lookahead 1, two front sets (one holding block 0), no back set yet
        let h = hub_with(1, 2, 0, None);
        {
            let mut st = h.lock();
            st.live = 1;
            let front = st.fronts.pop().unwrap();
            st.prepared.push_back(Prepared {
                place: 0,
                bit: 0,
                symbols: job(0).2,
                front,
                rows: 0,
            });
            st.jobs.push_back(job(1));
        }
        let secs = if cfg!(miri) { 120 } else { 10 };
        let o = Outer::new(&shared, &h, "test");
        std::thread::scope(|s| {
            // a team's first thread, parked: a prepared block, but no back set to walk into
            let team = s.spawn(|| take_prepared(&h, &Outer::new(&shared, &h, "test")));
            assert!(
                until(&h, secs, |st| st.team_waits == 1),
                "the team never parked"
            );
            // the service worker, parked: the prepared queue at its lookahead
            let svc = s.spawn(|| service_worker(&shared, &h, Kernels::scalar()));
            assert!(
                until(&h, secs, |st| st.svc_waits == 1),
                "the service never parked"
            );
            let (p, back) = {
                let mut st = h.lock();
                // both parked, and nothing done: the handshake
                assert_eq!((st.team_waits, st.svc_waits), (1, 1));
                assert_eq!((st.jobs.len(), st.prepared.len()), (1, 1));
                // a back set for this thread's pop, given without a wake-up (the team
                // parked above is not told of it)
                st.backs.push(Back::default());
                drop(st);
                take_prepared(&h, &o).expect("block 0")
            };
            assert_eq!(p.place, 0);
            let woke = until(&h, secs, |st| st.jobs.is_empty());
            // (end it either way: block 1's empty symbols fail their move-to-front, so it
            // retires; block 0 retires here, then the hub is closed: the close's own
            // wake-up ends both threads even where the pop's was missing)
            h.retire(&o, Some(p.front), Some(back));
            h.lock().closed = true;
            h.cv.notify_all();
            svc.join().unwrap();
            assert!(team.join().unwrap().is_none());
            assert!(
                woke,
                "the parked service worker never woke on the team's pop"
            );
        });
        let st = h.lock();
        assert!(st.done() && st.prepared.is_empty());
        assert_eq!((st.fronts.len(), st.backs.len()), (2, 1));
        assert!(shared.lock().ready.get(&1).is_some_and(|r| r.is_err()));
    }

    /// Every route by which a block leaves the decode returns the buffers it held (or new
    /// ones, after a panic) and retires it once: preparing (its error, its panic, a
    /// cancelled decode), a team's run (its panic, a cancelled decode) and finishing (a CRC
    /// error, its panic, success, a cancelled decode). Each route is driven alone on a hub
    /// holding exactly one live block, and the hub then checked: `live` back to zero, and
    /// every front and back set home, so no route can shrink a buffer bound into a deadlock
    /// or leave the end waiting (D045: retirement and buffer return).
    #[test]
    fn miri_every_retirement_returns_its_buffers() {
        const FRONTS: usize = 3;
        const BACKS: usize = 2;
        let k = Kernels::scalar();
        let home = |h: &Hub, what: &str| {
            let st = h.lock();
            assert_eq!(st.live, 0, "{what}: retired");
            assert_eq!(st.fronts.len(), FRONTS, "{what}: the front sets");
            assert_eq!(st.backs.len(), BACKS, "{what}: the back sets");
            assert!(st.prepared.is_empty() && st.walked.is_empty(), "{what}");
        };
        let published = |sh: &Shared, place: u64| sh.lock().ready.get(&place).cloned();
        // preparing: a move-to-front error, a panic, a cancelled decode
        for (what, fault, cancelled) in [
            ("preparing's error", None, false),
            (
                "preparing's panic",
                Some(ServiceFault::Prepare { place: 3 }),
                false,
            ),
            ("preparing cancelled", None, true),
        ] {
            let (sh, h) = (shared(cancelled), hub_with(1, FRONTS, BACKS, fault));
            let o = Outer::new(&sh, &h, "test");
            let task = {
                let mut st = h.lock();
                st.jobs.push_back(job(3));
                take_job(&mut st, &o)
            };
            let SvcTask::Prepare(j, front) = task else {
                unreachable!()
            };
            prepare(&sh, &h, &o, j, front, k);
            assert_eq!(o.held.get(), None, "{what}: released");
            home(&h, what);
            let r = published(&sh, 3);
            if cancelled {
                assert!(r.is_none(), "{what}");
            } else {
                let e = r.expect(what).unwrap_err();
                assert_eq!((e.block, e.bit), (Some(3), Some(0)), "{what}");
                assert_eq!(fault.is_some(), matches!(e.kind, ErrorKind::Internal(_)));
            }
        }
        // a team's run: a panic (on the one-core path, as a block below MIN_COOP), and a
        // cancelled decode; the team ends once the hub is done
        for (what, fault, cancelled) in [
            (
                "a team's panic",
                Some(ServiceFault::Team {
                    place: 4,
                    thread: 0,
                }),
                false,
            ),
            ("a team cancelled", None, true),
        ] {
            let (sh, h) = (shared(cancelled), hub_with(1, FRONTS, BACKS, fault));
            {
                let mut st = h.lock();
                let front = st.fronts.pop().unwrap();
                st.prepared.push_back(Prepared {
                    place: 4,
                    bit: 32,
                    symbols: job(4).2,
                    front,
                    rows: 0,
                });
                st.live = 1;
                st.closed = true;
            }
            team_worker(&sh, &h, 2, Kernels::detect());
            home(&h, what);
            let r = published(&sh, 4);
            if cancelled {
                assert!(r.is_none(), "{what}");
            } else {
                let e = r.expect(what).unwrap_err();
                assert!(matches!(e.kind, ErrorKind::Internal(_)), "{what}: {e}");
                assert_eq!((e.block, e.bit), (Some(4), Some(32)), "{what}");
            }
        }
        // finishing: a CRC error, a panic, success, a cancelled decode (a block too short
        // to segment, its bytes walked straight into `direct`)
        let crc_x = super::super::crc::crc32(b"x", k);
        for (what, fault, cancelled, crc, want) in [
            ("finishing's CRC error", None, false, crc_x ^ 1, None),
            (
                "finishing's panic",
                Some(ServiceFault::Finish { place: 5 }),
                false,
                crc_x,
                None,
            ),
            ("finishing", None, false, crc_x, Some(b"x".to_vec())),
            ("finishing cancelled", None, true, crc_x, None),
        ] {
            let (sh, h) = (shared(cancelled), hub_with(1, FRONTS, BACKS, fault));
            let back = {
                let mut st = h.lock();
                st.live = 1;
                st.backs.pop().unwrap()
            };
            let mut symbols = job(5).2;
            symbols.crc = crc;
            let w = Walked {
                place: 5,
                bit: 40,
                symbols,
                back: Back {
                    direct: b"x".to_vec(),
                    ..back
                },
            };
            let o = Outer::new(&sh, &h, "test");
            o.held.set(Some(5));
            finish(&sh, &h, &o, w, &mut Vec::new(), k);
            assert_eq!(o.held.get(), None, "{what}: released");
            home(&h, what);
            let r = published(&sh, 5);
            match (cancelled, want) {
                (true, _) => assert!(r.is_none(), "{what}"),
                (false, Some(bytes)) => {
                    assert_eq!(r, Some(Ok(crate::BlockOutput::Expanded(bytes))), "{what}")
                }
                (false, None) => {
                    let e = r.expect(what).unwrap_err();
                    assert_eq!((e.block, e.bit), (Some(5), Some(40)), "{what}");
                    assert_eq!(fault.is_some(), matches!(e.kind, ErrorKind::Internal(_)));
                }
            }
        }
    }

    fn job(place: u64) -> Job {
        let symbols = CompactSymbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: [0; 256],
            syms: SymBuf::default(),
            eob: 1,
            max_len: 100_000,
        };
        (place, 0, symbols)
    }

    /// A service worker waiting with the prepared queue at its lookahead (rule 3) wakes when
    /// a team takes a prepared block, with nothing else to wake it (no walked block, no
    /// front set returned, no new job), and prepares the job waiting
    #[test]
    fn miri_a_team_taking_a_prepared_block_wakes_the_service() {
        let shared = Shared::new(4, None);
        let h = hub(1, 2);
        {
            // block 0 prepared (the queue at its lookahead of 1), block 1 waiting as a job
            let mut st = h.lock();
            st.live = 1;
            let front = st.fronts.pop().unwrap();
            st.prepared.push_back(Prepared {
                place: 0,
                bit: 0,
                symbols: job(0).2,
                front,
                rows: 0,
            });
            st.jobs.push_back(job(1));
        }
        let o = Outer::new(&shared, &h, "test");
        std::thread::scope(|s| {
            let svc = s.spawn(|| service_worker(&shared, &h, Kernels::scalar()));
            // the service worker can't prepare yet: wait until it is parked on the hub (it
            // holds the lock only while it decides), then give it nothing else to see
            for _ in 0..if cfg!(miri) { 20 } else { 2000 } {
                std::thread::yield_now();
            }
            assert_eq!(h.lock().jobs.len(), 1, "prepared beyond the lookahead");
            let (p, back) = take_prepared(&h, &o).expect("block 0");
            assert_eq!(p.place, 0);
            // the service takes the job only if the pop woke it
            let wait = std::time::Duration::from_secs(if cfg!(miri) { 120 } else { 10 });
            let deadline = std::time::Instant::now() + wait;
            let mut woke = true;
            while !h.lock().jobs.is_empty() {
                if std::time::Instant::now() > deadline {
                    woke = false;
                    break;
                }
                std::thread::yield_now();
            }
            // (block 1's empty symbols fail their move-to-front: its error published, and
            // it retires; block 0 retires here, then the hub is closed and both end, the
            // close's own wake-up ending the service worker even if the pop's was missing)
            h.retire(&o, Some(p.front), Some(back));
            h.lock().closed = true;
            h.cv.notify_all();
            svc.join().unwrap();
            assert!(woke, "the service worker never woke on the team's pop");
        });
        let st = h.lock();
        assert!(st.done() && st.prepared.is_empty());
        assert!(shared.lock().ready.get(&1).is_some_and(|r| r.is_err()));
    }

    #[test]
    fn miri_service_core_hub() {
        let k = Kernels::scalar();
        let shapes: &[(usize, usize, usize, usize)] = if cfg!(miri) {
            &[(1, 2, 1, 1), (2, 1, 2, 3)]
        } else {
            &[(1, 2, 1, 1), (2, 1, 2, 3), (3, 3, 1, 12), (1, 4, 2, 2)]
        };
        for &(teams, tk, services, slots) in shapes {
            let shape = format!("{teams} x {tk} + {services} in {slots}");
            let (got, res) = run(&StreamDecoder::service(teams, tk, services, slots, k), Z);
            res.unwrap();
            assert!(got == want(), "{shape}");
            // a bad block CRC: the error at its place and bit, as the default's
            let (z, bit) = flipped(2);
            let (got, res) = run(&StreamDecoder::service(teams, tk, services, slots, k), &z);
            let (want_got, want_res) = run(
                &StreamDecoder::with_inverse::<super::super::bwt::Segmented>(1, 2, k),
                &z,
            );
            let e = res.clone().unwrap_err();
            assert!(matches!(e.kind, ErrorKind::BlockCrc { .. }), "{shape}: {e}");
            assert_eq!((e.block, e.bit), (Some(2), Some(bit)), "{shape}");
            assert_eq!(res, want_res, "{shape}");
            assert!(got == want_got, "{shape}");
            // a panic in each kind of stage: its block's Internal error, the bytes before
            for fault in [
                ServiceFault::Prepare { place: 1 },
                ServiceFault::Finish { place: 2 },
                ServiceFault::Team {
                    place: 1,
                    thread: 0,
                },
            ] {
                let dec =
                    StreamDecoder::service_with_fault(teams, tk, services, slots, k, Some(fault));
                let (got, res) = run(&dec, Z);
                let e = res.unwrap_err();
                assert!(matches!(&e.kind, ErrorKind::Internal(m) if m.contains("injected")));
                let place = match fault {
                    ServiceFault::Prepare { place }
                    | ServiceFault::Finish { place }
                    | ServiceFault::Team { place, .. } => place,
                };
                assert_eq!(e.block, Some(place), "{shape} {fault:?}");
                let before: usize = (0..place as usize)
                    .map(|i| format!("service core {i} ").len() * (3 + i))
                    .sum();
                assert!(got == want()[..before], "{shape} {fault:?}");
            }
            // cancelled before its input ends, and dropped
            let dec = StreamDecoder::service(teams, tk, services, slots, k);
            dec.write(Z[..100].to_vec()).unwrap();
            dec.cancel();
            assert_eq!(
                dec.read(&mut [0; 8]).unwrap_err().kind,
                ErrorKind::Cancelled
            );
            drop(dec);
        }
    }
}

/// The files discovery reads (`RealFs`, or a test's fixture): a file's text, or why not
trait Fs {
    fn read(&self, path: &str) -> std::io::Result<String>;
    fn is_dir(&self, path: &str) -> bool;
}

struct RealFs;

impl Fs for RealFs {
    fn read(&self, path: &str) -> std::io::Result<String> {
        std::fs::read_to_string(path)
    }
    fn is_dir(&self, path: &str) -> bool {
        std::path::Path::new(path).is_dir()
    }
}

/// A CPU list (`0-3,8,10-11`), strictly: None for anything else
fn cpu_list(s: &str) -> Option<std::collections::BTreeSet<usize>> {
    let s = s.trim();
    let mut v = std::collections::BTreeSet::new();
    if s.is_empty() {
        return Some(v);
    }
    for part in s.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
        if a > b || b > 1 << 16 {
            return None;
        }
        v.extend(a..=b);
    }
    Some(v)
}

/// This process's affinity, `/proc/self/status`'s `Cpus_allowed_list` as written (Linux)
fn allowed_list(fs: &dyn Fs) -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let status = fs.read("/proc/self/status").ok()?;
    status
        .lines()
        .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
        .map(|l| l.trim().to_string())
}

/// The affinity's topology (`Topology`), read to fail closed (Linux): the CPUs in this
/// process's affinity (`Cpus_allowed_list`) that sysfs lists online; CPUs it lists absent
/// (not `present`) or offline are positively excluded, not guessed. Each counted CPU's core
/// and package ids and its L3 (`cache/index3`, of level 3) must all be read; one unreadable
/// or unparsable is None, and so is any difference in L3 size among them. Nothing about the
/// CPU's identity (vendor, family, model, name) is read.
#[cfg(test)]
fn target_topology(fs: &dyn Fs) -> Option<Topology> {
    topology_of(fs, Some(&cpu_list(&allowed_list(fs)?)?))
}

/// The machine's topology (`Machine::machine`), read as `target_topology` reads it but over
/// every CPU sysfs lists present and online, whatever this process's affinity
#[cfg(test)]
fn machine_topology(fs: &dyn Fs) -> Option<Topology> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    topology_of(fs, None)
}

/// The topology of the present and online CPUs among `among` (every one if None), read to
/// fail closed (`target_topology`)
#[cfg(test)]
fn topology_of(fs: &dyn Fs, among: Option<&std::collections::BTreeSet<usize>>) -> Option<Topology> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let sys = "/sys/devices/system/cpu";
    let online = cpu_list(&fs.read(&format!("{sys}/online")).ok()?)?;
    let present = cpu_list(&fs.read(&format!("{sys}/present")).ok()?)?;
    let cpus: Vec<usize> = present
        .iter()
        .copied()
        .filter(|c| online.contains(c) && among.map_or(true, |a| a.contains(c)))
        .collect();
    if cpus.is_empty() {
        return None;
    }
    let num = |p: String| p.trim().parse::<u64>().ok();
    let (mut cores, mut l3) = (std::collections::BTreeSet::new(), None);
    for c in &cpus {
        let t = format!("{sys}/cpu{c}");
        let core = num(fs.read(&format!("{t}/topology/core_id")).ok()?)?;
        let pkg = num(fs.read(&format!("{t}/topology/physical_package_id")).ok()?)?;
        cores.insert((pkg, core));
        if num(fs.read(&format!("{t}/cache/index3/level")).ok()?)? != 3 {
            return None;
        }
        let size = cache_size(&fs.read(&format!("{t}/cache/index3/size")).ok()?)?;
        if *l3.get_or_insert(size) != size {
            return None;
        }
    }
    Some(Topology {
        phys: cores.len(),
        logical: cpus.len(),
        l3: l3?,
    })
}

/// A sysfs cache size (`20480K`), strictly
fn cache_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num, mult) = match s.as_bytes().last()? {
        b'K' => (&s[..s.len() - 1], 1u64 << 10),
        b'M' => (&s[..s.len() - 1], 1 << 20),
        _ => (s, 1),
    };
    num.parse::<u64>().ok()?.checked_mul(mult)
}

/// This process's CPU quota, established or `Unknown` (Linux, cgroup v2 only). From
/// `/proc/self/cgroup`'s one v2 entry (`0::path`) and the one `cgroup2` mount in
/// `/proc/self/mountinfo` (its root and mount point), the process's cgroup directory, then
/// every directory up to the mount point, each `cpu.max` parsed strictly and the tightest
/// kept. A level's `cpu.max` may be absent (the cpu controller not enabled there: no limit
/// at that level) only if its directory is there. The mount point must be the hierarchy's
/// true root (no `cgroup.type`, which every non-root cgroup has): a mount of a cgroup below
/// the root (a cgroup namespace, a container) hides ancestors whose limits can't be read,
/// so it is `Unknown`. Any other read failure, any unparsable or ambiguous file (no v2
/// entry, cgroup v1 alone, several entries or mounts, an escaped path), is `Unknown`.
fn cpu_quota(fs: &dyn Fs) -> Quota {
    if !cfg!(target_os = "linux") {
        return Quota::Unknown;
    }
    cpu_quota_of(fs).unwrap_or(Quota::Unknown)
}

fn cpu_quota_of(fs: &dyn Fs) -> Option<Quota> {
    use std::io::ErrorKind::NotFound;
    let cg = fs.read("/proc/self/cgroup").ok()?;
    let mut v2 = cg.lines().filter_map(|l| l.strip_prefix("0::"));
    let path = v2.next()?.trim().to_string();
    if v2.next().is_some() || !path.starts_with('/') || path.contains("..") || path.contains(' ') {
        return None;
    }
    let info = fs.read("/proc/self/mountinfo").ok()?;
    let mut mounts = info.lines().filter_map(|l| {
        let (pre, post) = l.split_once(" - ")?;
        (post.split_whitespace().next()? == "cgroup2").then_some(pre)
    });
    let pre = mounts.next()?;
    if mounts.next().is_some() {
        return None;
    }
    let f: Vec<&str> = pre.split_whitespace().collect();
    let (root, point) = (*f.get(3)?, *f.get(4)?);
    if root.contains('\\') || point.contains('\\') || !point.starts_with('/') {
        return None;
    }
    // the process's cgroup under the mount's root, as a path under the mount point
    let rel = if root == "/" {
        path.as_str()
    } else {
        let r = path.strip_prefix(root)?;
        if !(r.is_empty() || r.starts_with('/')) {
            return None;
        }
        r
    };
    let point = point.trim_end_matches('/');
    let mut levels = vec![point.to_string()];
    let mut at = String::from(point);
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        at = format!("{at}/{part}");
        levels.push(at.clone());
    }
    let mut q = Quota::Unlimited;
    for dir in &levels {
        if !fs.is_dir(dir) {
            return None;
        }
        match fs.read(&format!("{dir}/cpu.max")) {
            Ok(text) => {
                q = match (q, parse_cpu_max(&text)) {
                    (_, Quota::Unknown) => return None,
                    (Quota::Cpus(a), Quota::Cpus(b)) => Quota::Cpus(a.min(b)),
                    (Quota::Unlimited, b) => b,
                    (a, Quota::Unlimited) => a,
                    (Quota::Unknown, _) => return None,
                };
            }
            Err(e) if e.kind() == NotFound => {}
            Err(_) => return None,
        }
    }
    // the top must be the true root: `cgroup.type` absent there, positively
    match fs.read(&format!("{point}/cgroup.type")) {
        Err(e) if e.kind() == NotFound => Some(q),
        _ => None,
    }
}

/// A `cpu.max` file's quota, strictly: one line, `max PERIOD` or `QUOTA PERIOD`, each a
/// positive integer (in µs); anything else is `Unknown`
fn parse_cpu_max(s: &str) -> Quota {
    let line = s.strip_suffix('\n').unwrap_or(s);
    let f: Vec<&str> = line.split(' ').collect();
    let pos = |t: &str| {
        (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
            .then(|| t.parse::<u64>().ok())
            .flatten()
            .filter(|&n| n > 0)
    };
    match f.as_slice() {
        [q, p] => match (pos(p), *q) {
            (Some(_), "max") => Quota::Unlimited,
            (Some(p), q) => pos(q).map_or(Quota::Unknown, |q| Quota::Cpus(q as f64 / p as f64)),
            (None, _) => Quota::Unknown,
        },
        _ => Quota::Unknown,
    }
}

#[cfg(test)]
mod front_tests {
    //! The teams' front stage: which path it stages a block by, and that the block staged
    //! inverts to the column's bytes, alone and as a team's source.

    use super::super::block::{CompactSymbols, SymBuf};
    use super::super::bwt::{self, SegScratch, TVector};
    use super::super::coop::{invert_team_from, Pool, Source};
    use super::super::runs;
    use super::*;

    /// A column as a block's compact symbols: its bytes in use, move-to-front indices, and RUNA
    /// and RUNB for the zeros (as bzip2 codes them), under a bound of `max_len` rows
    fn symbols_of(ll: &[u8], max_len: usize) -> CompactSymbols {
        let mut used = [false; 256];
        ll.iter().for_each(|&c| used[c as usize] = true);
        let mut seq_to_unseq = [0u8; 256];
        let mut list: Vec<u8> = (0..=255u8).filter(|&c| used[c as usize]).collect();
        seq_to_unseq[..list.len()].copy_from_slice(&list);
        let eob = list.len() as u16 + 1;
        let (mut syms, mut zeros) = (SymBuf::new(), 0u32);
        let flush = |zeros: &mut u32, syms: &mut SymBuf| {
            // (bijective base 2: RUNA 1, RUNB 2, weights doubling)
            while *zeros > 0 {
                syms.bytes.push(((*zeros - 1) & 1) as u8);
                *zeros = (*zeros - 1) >> 1;
            }
        };
        for &c in ll {
            let i = list.iter().position(|&x| x == c).unwrap();
            if i == 0 {
                zeros += 1;
                continue;
            }
            flush(&mut zeros, &mut syms);
            let sym = i as u16 + 1;
            if sym == 256 {
                syms.pos256.push(syms.bytes.len() as u32);
                syms.bytes.push(255);
            } else {
                syms.bytes.push(sym as u8);
            }
            list.remove(i);
            list.insert(0, c);
        }
        flush(&mut zeros, &mut syms);
        CompactSymbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq,
            syms,
            eob,
            max_len,
        }
    }

    /// A record `runs::front` never writes (its length is over a record's cap)
    const UNTOUCHED: u16 = 0xffff;

    /// `front_stage` stages a block by its records exactly where `runs::takes_runs_compact` admits
    /// it (one front set reused across both kinds, as a team reuses it), with the block's
    /// rows; and the block staged gives `bwt::walk`'s bytes, inverted alone
    /// (`Front::invert_alone`) and as a team's source (`Front::source`), which is the
    /// records' only when the block was staged by them
    #[test]
    fn front_stage_takes_the_records_where_selected() {
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut rnd = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut column = |n: usize, runny: bool| -> Vec<u8> {
            let mut v = Vec::with_capacity(n + 64);
            while v.len() < n {
                let (c, len) = if runny {
                    ((rnd() % 6) as u8, 1 + (rnd() % 60) as usize)
                } else {
                    (rnd() as u8, 1)
                };
                v.extend(std::iter::repeat(c).take(len));
            }
            v.truncate(n);
            v
        };
        // (no two in a row of the same length: the front set's rows are the block's own)
        let cases = [
            (bwt::MIN_SEGMENTED + 4321, true),
            (bwt::MIN_SEGMENTED + 5000, false),
            (1000, true),
            (1200, false),
            (bwt::MIN_SEGMENTED + 99, true),
        ];
        let pool = Pool::new(2).unwrap();
        let mut f = Front::default();
        let (mut tt, mut seg) = (TVector::new(), SegScratch::default());
        let (mut by_records, mut by_column) = (0, 0);
        for kern in [Kernels::scalar(), Kernels::detect()] {
            for (i, &(n, runny)) in cases.iter().enumerate() {
                let ll = column(n, runny);
                // (the bound is the length, so a block of a symbol a row keeps the column)
                let mut b = symbols_of(&ll, n);
                b.orig_ptr = (n / 3) as u32;
                let want_path = runs::takes_runs_compact(&b);
                assert_eq!(want_path, runny, "case {i}: the selector");
                let mut want_tt = TVector::new();
                let mut counts = [0u32; 256];
                ll.iter().for_each(|&c| counts[c as usize] += 1);
                bwt::build(&ll, &counts, &mut want_tt);
                let mut want = Vec::new();
                bwt::walk(&want_tt, b.orig_ptr, &mut want);

                *f.runs.records_mut() = vec![UNTOUCHED];
                f.ll = vec![0xee; 3];
                assert_eq!(front_stage(&b, &mut f, kern), Ok(n), "case {i}");
                assert_eq!((f.by_runs, f.rows), (want_path, n), "case {i}: staged");
                let took_records = *f.runs.records_mut() != [UNTOUCHED];
                assert_eq!(took_records, want_path, "case {i}: the records written");
                assert_eq!(f.ll == ll, !want_path, "case {i}: the column written");
                assert_eq!(
                    matches!(f.source(kern), Source::Runs { .. }),
                    want_path,
                    "case {i}: the team's source"
                );

                let join = |seg: &SegScratch, out: &mut Vec<u8>| {
                    if want_path {
                        seg.assemble_reversed(out)
                    } else {
                        seg.assemble(out)
                    }
                };
                let mut out = vec![7; 2];
                let segmented = f.invert_alone(b.orig_ptr, kern, &mut tt, &mut seg, &mut out);
                assert_eq!(segmented, n >= bwt::MIN_SEGMENTED, "case {i}");
                if segmented {
                    join(&seg, &mut out);
                }
                assert!(out == want, "case {i}, {kern:?}: inverted alone");

                invert_team_from::<8>(
                    &pool,
                    f.source(kern),
                    b.orig_ptr,
                    &mut tt,
                    &mut seg,
                    0,
                    None,
                );
                let mut out = vec![7; 2];
                join(&seg, &mut out);
                assert!(out == want, "case {i}, {kern:?}: inverted by a team");
                if want_path {
                    by_records += 1;
                } else {
                    by_column += 1;
                }
            }
        }
        assert!(by_records >= 3 && by_column >= 2);
    }

    /// A bad primary index is refused on either path, with the same error
    #[test]
    fn front_stage_checks_the_primary_index_on_both_paths() {
        for runny in [true, false] {
            let ll: Vec<u8> = (0..4000u32)
                .map(|i| {
                    if runny {
                        (i / 90 % 3) as u8
                    } else {
                        (i.wrapping_mul(2_654_435_761) >> 13) as u8
                    }
                })
                .collect();
            let mut b = symbols_of(&ll, ll.len());
            assert_eq!(runs::takes_runs_compact(&b), runny);
            let mut f = Front::default();
            b.orig_ptr = ll.len() as u32;
            assert_eq!(
                front_stage(&b, &mut f, Kernels::detect()),
                Err(ErrorKind::BadOrigPtr)
            );
            b.orig_ptr -= 1;
            assert_eq!(front_stage(&b, &mut f, Kernels::detect()), Ok(ll.len()));
        }
    }
}

#[cfg(test)]
mod unwind_tests;

#[cfg(test)]
mod plateau_tests;

#[cfg(test)]
mod service_unwind_tests;

#[cfg(test)]
// (`..Kernels::scalar()` fills aarch64's NEON/PMULL fields; elsewhere it fills nothing)
#[allow(clippy::needless_update)]
mod plan_tests {
    use super::*;

    #[test]
    fn the_policy() {
        let i9 = (Some(10), Some(20 << 20));
        // below 6 cores, or no topology: production's workers, as today
        assert_eq!(plan_with(4, i9.0, i9.1), Plan::Workers(4));
        assert_eq!(plan_with(5, i9.0, i9.1), Plan::Workers(5));
        assert_eq!(plan_with(8, None, i9.1), Plan::Workers(8));
        assert_eq!(plan_with(20, Some(4), i9.1), Plan::Workers(20));
        // the i9 up to 10 threads, each on its own core: workers (the crossover's run 2;
        // at 10, lazy letters)
        for t in 6..=10 {
            assert_eq!(plan_with(t, i9.0, i9.1), Plan::Workers(t), "{t}");
        }
        // more threads than physical cores, from 6 cores: teams of 2, at most 4 (0.7 × 20
        // MiB over a full table), as before
        assert_eq!(plan_with(8, Some(6), i9.1), Plan::Teams { teams: 3, k: 2 });
        // from 8 cores: lazy workers, one a core (`just bench-lazy-cap`)
        assert_eq!(plan_with(9, Some(8), i9.1), Plan::Workers(8));
        assert_eq!(plan_with(16, Some(8), i9.1), Plan::Workers(8));
        // a bigger machine below 10 threads: workers
        assert_eq!(plan_with(8, Some(16), Some(32 << 20)), Plan::Workers(8));
        // the i9 past its 10 cores: ten lazy workers, one a core (they beat three teams of
        // three by 5-7% at 12 to 20 threads, `just bench-lazy-cap`)
        for t in [11, 12, 16, 20, 64, usize::MAX] {
            assert_eq!(plan_with(t, i9.0, i9.1), Plan::Workers(10), "{t}");
        }
        // a bigger cache, more teams; no cache size read, 4
        assert_eq!(
            plan_with(16, Some(16), Some(32 << 20)),
            Plan::Teams { teams: 7, k: 2 }
        );
        assert_eq!(
            plan_with(12, Some(12), None),
            Plan::Teams { teams: 4, k: 2 }
        );
        let p = Plan::Teams { teams: 4, k: 2 };
        assert_eq!((p.workers(), p.threads()), (4, 8));
    }

    /// Three teams of three only on the measured topology, and never more decoding threads
    /// than asked for
    #[test]
    fn the_ten_core_exception() {
        let t33 = Plan::Teams { teams: 3, k: 3 };
        // (the plan the default runs pipelined, and the only one: `StreamDecoder::new`)
        assert_eq!(t33, PIPELINED_PLAN);
        let mib = 1u64 << 20;
        // a core more or fewer, or a cache a byte off or unread: the old rule
        for (phys, l3) in [
            (Some(9), Some(20 * mib)),
            (Some(11), Some(20 * mib)),
            (Some(10), Some(20 * mib - 1)),
            (Some(10), Some(20 * mib + 1)),
            (Some(10), Some(16 * mib)),
            (Some(10), None),
            (None, Some(20 * mib)),
        ] {
            for t in [6, 9, 10, 12, 20] {
                let p = plan_with(t, phys, l3);
                assert_ne!(p, t33, "{phys:?} {l3:?} at {t}");
            }
        }
        // the budget: whatever the topology, no plan runs more decoding threads than asked
        for phys in [
            None,
            Some(4),
            Some(6),
            Some(9),
            Some(10),
            Some(11),
            Some(16),
        ] {
            for l3 in [None, Some(16 * mib), Some(20 * mib), Some(32 * mib)] {
                for t in 1..=24 {
                    let p = plan_with(t, phys, l3);
                    assert!(p.threads() <= t, "{phys:?} {l3:?} at {t}: {p:?}");
                }
            }
        }
        assert_eq!((t33.workers(), t33.threads()), (3, 9));
        // its default window (`SLOTS_PER_THREAD` a thread asked for) is 12 blocks, as the
        // registered runs used; fewer slots still give a block a team; saturating at the top
        assert_eq!(window(t33, 10, 40, false), 12);
        assert_eq!(window(t33, 20, 80, false), 12);
        assert_eq!(window(t33, 10, 1, false), 3);
        assert_eq!(window(t33, 10, usize::MAX, false), usize::MAX / 10);
    }

    /// The default's window: what the A/B ran (2 a team at 2 a thread asked), and at least
    /// a block a team
    #[test]
    fn the_window() {
        let t4 = Plan::Teams { teams: 4, k: 2 };
        assert_eq!(window(Plan::Workers(4), 4, 8, false), 8);
        assert_eq!(window(t4, 20, 40, false), 8);
        assert_eq!(window(t4, 8, 16, false), 8);
        assert_eq!(window(t4, 20, 1, false), 4);
        assert_eq!(window(t4, 20, usize::MAX, false), usize::MAX / 20);
        // workers past the cores keep the window asked (8/64 at 16 threads on 8 cores),
        // but on the measured i9, trimmed: scaled to them, at least one a worker
        assert_eq!(window(Plan::Workers(8), 16, 64, false), 64);
        assert_eq!(window(Plan::Workers(10), 20, 80, false), 80);
        assert_eq!(window(Plan::Workers(10), 10, 40, false), 40);
        for t in [10, 11, 12, 16, 20, 64] {
            assert_eq!(window(Plan::Workers(7), t, 4 * t, true), 28, "{t}");
        }
        assert_eq!(window(Plan::Workers(7), 20, 40, true), 14);
        assert_eq!(window(Plan::Workers(7), 20, 1, true), 7);
        assert_eq!(
            window(Plan::Workers(7), 20, usize::MAX, true),
            usize::MAX / 20
        );
    }

    /// The shared trim (two lazy workers fewer than the cores, past the cores) holds on a
    /// shared affinity of at least `SHARED_FROM_CORES` physical cores where the plan is a
    /// worker a core, with the kernels and no quota, whatever else the machine is. Not at
    /// fewer threads than cores, nor on one CPU a core, the scalar kernels or either kernel
    /// alone, under any quota or an unknown one (`general_misses`, `shared_misses`)
    #[test]
    fn the_shared_trim() {
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let ten = Machine::of(10, 2, 20 << 20);
        let on = cfg!(all(target_os = "linux", target_arch = "x86_64"));
        let w = Plan::Workers;
        for t in [10, 11, 12, 16, 20, 64, usize::MAX] {
            assert_eq!(
                trimmed(t, w(10), both, &ten),
                on.then_some((
                    match t {
                        10 => 6,
                        12 => 7,
                        _ => 8,
                    },
                    true
                )),
                "{t}"
            );
            assert_eq!(whole_output_workers(t, both, &ten), on.then_some(10), "{t}");
        }
        for t in [0, 1, 4, 7, 8, 9] {
            assert_eq!(trimmed(t, w(10), both, &ten), None, "{t}");
            assert_eq!(whole_output_workers(t, both, &ten), None, "{t}");
        }
        // whatever the L3 or the machine beyond the affinity: no identity, no exact shape
        for (phys, per_core, l3) in [(10, 2, 16 << 20), (10, 2, 30 << 20), (10, 4, 20 << 20)] {
            let m = Machine::of(phys, per_core, l3);
            assert_eq!(trimmed(12, w(10), both, &m), on.then_some((7, true)));
            assert_eq!(trimmed(16, w(10), both, &m), on.then_some((8, true)));
        }
        // twelve cores from 12 threads: the plan is teams, not a worker a core, and the
        // shared trim replaces only a worker a core (`Plan::for_threads` decides, as before)
        let twelve = Machine::of(12, 2, 30 << 20);
        for t in [12, 16, 24] {
            let plan = with_machine(twelve.clone(), || Plan::for_threads(t));
            assert!(matches!(plan, Plan::Teams { .. }), "{t}: {plan:?}");
            assert_eq!(trimmed(t, plan, both, &twelve), None, "{t}");
        }
        // more cores: the whole-output routes on a core each, ten at most in the attempt
        for (phys, t, want) in [(12, 12, 12), (12, 20, 12), (16, 16, 16), (16, 32, 16)] {
            let m = Machine::of(phys, 2, 30 << 20);
            assert_eq!(
                whole_output_workers(t, both, &m),
                on.then_some(want),
                "{phys} {t}"
            );
            assert_eq!(
                pool_workers(t, both, &m),
                on.then_some(want - 1),
                "{phys} {t}"
            );
        }
        for k in [
            Kernels::scalar(),
            Kernels {
                avx2: true,
                clmul: false,
                ..Kernels::scalar()
            },
            Kernels {
                avx2: false,
                clmul: true,
                ..Kernels::scalar()
            },
        ] {
            for t in [10, 20] {
                assert_eq!(trimmed(t, w(10), k, &ten), None, "{k:?}");
                assert_eq!(whole_output_workers(t, k, &ten), None, "{k:?}");
            }
        }
        for (what, m) in general_misses().into_iter().chain(shared_misses()) {
            for t in [10, 12, 20] {
                let plan = with_machine(m.clone(), || Plan::for_threads(t));
                // (ten cores without SMT at 10 threads are one CPU a core: `trim_cell`)
                let pinned = m.target.as_ref().is_some_and(|x| pinned_one_a_core(t, x));
                let want = pinned
                    .then(|| pinned_cell(t, plan))
                    .flatten()
                    .filter(|_| on);
                assert_eq!(trimmed(t, plan, both, &m), want, "{what} at {t}");
                // the whole-output routes hold from `DIRECT_FROM_CORES` (eight) shared cores
                let whole = match what {
                    "nine cores" | "ten cores of twenty" => Some(9),
                    "eight cores" => Some(8),
                    _ => None,
                };
                assert_eq!(
                    whole_output_workers(t, both, &m),
                    whole.filter(|_| on),
                    "{what} at {t}"
                );
            }
        }
        // below the thresholds, the older route; `with_general_from` moves them (bench arms)
        let eight = Machine::of(8, 2, 16 << 20);
        assert_eq!(trimmed(16, w(8), both, &eight), None);
        assert_eq!(whole_output_workers(8, both, &eight), on.then_some(8));
        assert_eq!(whole_output_workers(7, both, &eight), None);
        let six = Machine::of(6, 2, 12 << 20);
        assert_eq!(whole_output_workers(12, both, &six), None);
        with_general_from(1, || {
            assert_eq!(trimmed(16, w(8), both, &eight), on.then_some((6, true)));
            assert_eq!(whole_output_workers(8, both, &eight), on.then_some(8));
            assert_eq!(whole_output_workers(16, both, &eight), on.then_some(8));
            // (the shared trim keeps at least two workers: from four cores)
            let three = Machine::of(3, 2, 8 << 20);
            assert_eq!(trimmed(6, w(3), both, &three), None);
            assert_eq!(whole_output_workers(3, both, &three), on.then_some(3));
        });
        with_general_from(usize::MAX, || {
            assert_eq!(trimmed(10, w(10), both, &ten.clone().pinned(10)), None);
            assert_eq!(trimmed(4, w(4), both, &ten.clone().pinned(4)), None);
            assert_eq!(trimmed(12, w(10), both, &ten), None);
            assert_eq!(whole_output_workers(12, both, &ten), None);
            assert_eq!(pool_workers(10, both, &ten), None);
            assert_eq!(pool_workers(6, both, &ten.clone().pinned(6)), None);
        });
    }

    #[test]
    fn par_fused_pool_workers_matches_promoted_scope_and_fallbacks() {
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let on = cfg!(all(target_os = "linux", target_arch = "x86_64"));
        let ten = Machine::of(10, 2, 20 << 20);
        let eight = Machine::of(8, 2, 16 << 20);
        let six = Machine::of(6, 2, 12 << 20);
        let four = Machine::of(4, 2, 8 << 20);

        #[cfg(feature = "par-fused")]
        {
            // Promoted pinned regimes: 1c_1t..10c_10t strict (workers = threads - 1; 5c_5t interpolated)
            for t in [1, 2, 3, 4, 5, 6, 8, 10] {
                assert_eq!(
                    pool_workers(t, both, &ten.clone().pinned(t)),
                    on.then_some(t - 1),
                    "pinned {t}"
                );
            }
            // Zero threads never matches
            assert_eq!(pool_workers(0, both, &ten.clone().pinned(0)), None);
            assert_eq!(pool_workers(0, both, &ten), None);
            // Pinned with mismatched thread count falls back
            assert_eq!(pool_workers(8, both, &ten.clone().pinned(6)), None);
            assert_eq!(pool_workers(4, both, &ten.clone().pinned(6)), None);
            assert_eq!(pool_workers(1, both, &ten.clone().pinned(2)), None);

            // Promoted unpinned regimes on >=8 shared cores:
            // - 2-3T spare-core parity (workers = threads)
            assert_eq!(PAR_FUSED_SPARE_TO_THREADS, 3);
            for t in [2, 3] {
                assert_eq!(
                    pool_workers(t, both, &ten),
                    on.then_some(t),
                    "shared 10c spare {t}T"
                );
                assert_eq!(
                    pool_workers(t, both, &eight),
                    on.then_some(t),
                    "shared 8c spare {t}T"
                );
            }
            // - >=8T strict (workers = min(threads, phys) - 1)
            assert_eq!(pool_workers(8, both, &ten), on.then_some(7));
            assert_eq!(pool_workers(9, both, &ten), on.then_some(8));
            assert_eq!(pool_workers(10, both, &ten), on.then_some(9));
            assert_eq!(pool_workers(20, both, &ten), on.then_some(9));
            assert_eq!(pool_workers(8, both, &eight), on.then_some(7));
            assert_eq!(pool_workers(16, both, &eight), on.then_some(7));

            // Excluded unpinned regimes: all_1t (lost on text), all_4t-all_7t (not yet measured
            // on the 0.5.35 kernels), and <8c shared (6c, 4c CI)
            for t in [4, 5, 6, 7] {
                assert_eq!(pool_workers(t, both, &ten), None, "shared 10c {t}T");
                assert_eq!(pool_workers(t, both, &eight), None, "shared 8c {t}T");
            }
            assert_eq!(pool_workers(1, both, &ten), None, "shared 10c 1T");
            assert_eq!(pool_workers(1, both, &eight), None, "shared 8c 1T");
            for t in [1, 2, 4, 6, 8, 12] {
                assert_eq!(pool_workers(t, both, &six), None, "shared 6c {t}T");
                assert_eq!(pool_workers(t, both, &four), None, "shared 4c {t}T");
            }
            // Overriding thresholds to 1 enables strict shared from 2 cores
            with_general_from(1, || {
                assert_eq!(pool_workers(1, both, &ten), None);
                assert_eq!(pool_workers(4, both, &four), on.then_some(3));
                assert_eq!(pool_workers(2, both, &four), on.then_some(1));
                assert_eq!(
                    pool_workers(1, both, &ten.clone().pinned(1)),
                    on.then_some(0)
                );
            });
            // Overriding thresholds to usize::MAX disables all regimes
            with_general_from(usize::MAX, || {
                assert_eq!(pool_workers(1, both, &ten.clone().pinned(1)), None);
                assert_eq!(pool_workers(4, both, &ten), None);
                assert_eq!(pool_workers(10, both, &ten), None);
            });
        }
        #[cfg(not(feature = "par-fused"))]
        {
            assert_eq!(pool_workers(6, both, &ten.clone().pinned(6)), None);
            assert_eq!(pool_workers(8, both, &ten), None);
            assert_eq!(pool_workers(10, both, &ten), on.then_some(9));
            assert_eq!(pool_workers(8, both, &eight), on.then_some(7));
            assert_eq!(pool_workers(12, both, &six), None);
            assert_eq!(pool_workers(8, both, &four), None);
        }

        // Fallbacks on missing kernels, quota/unread machine facts, forced plan, and override
        for k in [
            Kernels::scalar(),
            Kernels {
                avx2: true,
                clmul: false,
                ..Kernels::scalar()
            },
            Kernels {
                avx2: false,
                clmul: true,
                ..Kernels::scalar()
            },
        ] {
            assert_eq!(pool_workers(10, k, &ten), None);
            assert_eq!(pool_workers(6, k, &ten.clone().pinned(6)), None);
        }
        for (what, m) in general_misses() {
            assert_eq!(pool_workers(10, both, &m), None, "{what}");
            assert_eq!(pool_workers(8, both, &m), None, "{what}");
        }
        with_plan(Plan::Workers(10), || {
            assert_eq!(pool_workers(10, both, &ten), None);
            assert_eq!(pool_workers(6, both, &ten.clone().pinned(6)), None);
        });
    }

    /// A machine whose cells would hold but for one general fact: an unread affinity, or a
    /// CPU quota (established or not)
    fn general_misses() -> Vec<(&'static str, Machine)> {
        let ten = Machine::of(10, 2, 20 << 20);
        let edit = |f: &dyn Fn(&mut Machine)| {
            let mut m = ten.clone();
            f(&mut m);
            m
        };
        vec![
            ("unread", edit(&|m| m.target = None)),
            (
                "both unread",
                edit(&|m| {
                    m.target = None;
                    m.machine = None;
                }),
            ),
            (
                "a cpu.max of 20 CPUs",
                edit(&|m| m.quota = Quota::Cpus(20.0)),
            ),
            ("a cpu.max of 8 CPUs", edit(&|m| m.quota = Quota::Cpus(8.0))),
            ("an unknown quota", edit(&|m| m.quota = Quota::Unknown)),
        ]
    }

    /// Shared affinities where the shared cell does not hold at 10 to 20 threads: fewer cores
    /// than `SHARED_FROM_CORES` (eight and nine take the whole-output routes, from
    /// `DIRECT_FROM_CORES`), no SMT sibling in the affinity, a sibling short
    fn shared_misses() -> Vec<(&'static str, Machine)> {
        let mut short = Machine::of(10, 2, 20 << 20);
        short.target.as_mut().unwrap().logical = 19;
        vec![
            ("nine cores", Machine::of(9, 2, 20 << 20)),
            ("eight cores", Machine::of(8, 2, 20 << 20)),
            ("ten cores of twenty", Machine::of(20, 2, 30 << 20).cores(9)),
            ("no SMT", Machine::of(10, 1, 20 << 20)),
            ("a sibling short", short),
        ]
    }

    /// What `StreamDecoder::new` builds at `t` threads on machine `m` with kernels `k`, its
    /// service core aside: the plan, the trimmed lazy workers on the measured i9 at its cells
    /// (`trimmed_workers`: 7 at 10 threads or more, 6 at 8, 5 at 6), and its window
    fn planned_as_new(t: usize, slots: usize, k: Kernels, m: &Machine) -> (Plan, usize) {
        let plan = with_machine(m.clone(), || Plan::for_threads(t));
        match trimmed_workers(t, plan, k, m) {
            Some(n) => (Plan::Workers(n), window(Plan::Workers(n), t, slots, true)),
            None => (plan, window(plan, t, slots, false)),
        }
    }

    /// A decoder's shape: its kernel, its threads, its window, and whether it is pipelined
    /// or the service core
    fn shape(d: &StreamDecoder) -> (&'static str, usize, u64, bool, bool) {
        (d.kernel, d.threads, d.window(), d.pipelined, d.is_service())
    }

    /// Expected default outside the cells: the plan's decoder, with the lazy kernel at
    /// full worker counts 2 through 7 (`Plan::open_at_full_count`). Derived apart from the
    /// dispatch.
    fn masters(t: usize, slots: usize, k: Kernels, m: &Machine) -> StreamDecoder {
        with_machine(m.clone(), || {
            let plan = Plan::for_threads(t);
            if matches!(plan, Plan::Workers(2..=7)) && plan.threads() == t {
                return StreamDecoder::workers(t, slots, k, true);
            }
            StreamDecoder::defaulted(plan, window(plan, t, slots, false), k)
        })
    }

    /// `decode_parallel` itself takes the direct route at the cell (a valid stream builds no
    /// decoder and returns production's bytes), and a damaged one is refused whole and
    /// returns production's exact error from the one decoder it builds; off the cell it
    /// builds its decoder as before.
    #[test]
    fn decode_parallel_takes_the_direct_route_at_the_cell_only() {
        let k = Kernels::detect();
        if !(cfg!(all(target_os = "linux", target_arch = "x86_64")) && k.avx2() && k.clmul()) {
            return;
        }
        let i9 = Machine::of(10, 2, 20 << 20);
        let mut x = 0x2545f4914f6cdd1du64;
        let raw: Vec<u8> = (0..3_000_000)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x % 7) as u8 + b'a'
            })
            .collect();
        let enc = crate::placed::tests::bzip2(&raw, "-1");
        let (out, b) = observe_builds(|| {
            with_machine(i9.clone(), || crate::decode_parallel(&enc, 10).unwrap())
        });
        assert_eq!(out, raw);
        assert!(b.is_empty(), "the direct route builds no decoder: {b:?}");
        let mut bad = enc.clone();
        let at = bad.len() / 2;
        bad[at] ^= 0x10;
        let want =
            crate::decode_parallel_shaped(&bad, 10, crate::whole::Shape::for_input(bad.len()));
        let (got, b) =
            observe_builds(|| with_machine(i9.clone(), || crate::decode_parallel(&bad, 10)));
        assert!(want.is_err());
        assert_eq!(
            got.map_err(|e| e.to_string()),
            want.map_err(|e| e.to_string())
        );
        assert_eq!(
            b.len(),
            1,
            "a refusal leaves production's one decoder: {b:?}"
        );
        // off the cell: the old route, one decoder
        let (out, b) = observe_builds(|| {
            with_machine(i9.clone(), || crate::decode_parallel(&enc, 4).unwrap())
        });
        assert_eq!(out, raw);
        assert_eq!(b.len(), 1, "{b:?}");
    }

    /// The public `decode_parallel` reaches the deferred interval tour on eligible blocks at the
    /// cell, and a forced bypass (every capture refused) both removes it and leaves the bytes
    /// and the route unchanged. Off the cell nothing is captured.
    #[test]
    #[cfg(all(feature = "out-scratch-flat", not(feature = "a6b-endpoint-redesign")))]
    fn decode_parallel_reaches_the_deferred_interval_tour() {
        use std::sync::atomic::Ordering::Relaxed;
        let k = Kernels::detect();
        if !(cfg!(all(target_os = "linux", target_arch = "x86_64")) && k.avx2() && k.clmul()) {
            return;
        }
        let _lock = crate::open::witness::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let i9 = Machine::of(10, 2, 20 << 20);
        let mut x = 0x2545f4914f6cdd1du64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        // random letters (column route), and compressible text whose words hold letter runs of
        // many lengths (so the interval search finds counts to edit)
        let sparse: Vec<u8> = (0..3_000_000).map(|_| (next() % 7) as u8 + b'a').collect();
        // (a few hundred runs a block: the tour refuses past 4,096 edits)
        let words: Vec<Vec<u8>> = (0..8)
            .map(|i| format!("w{}x{} ", i * 7919 % 997, i).into_bytes())
            .collect();
        let rare: [&[u8]; 3] = [
            b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ",
            b"xcccccddddeeeeeeff ",
            b"gggg ",
        ];
        let mut runny = Vec::new();
        while runny.len() < 6_000_000 {
            let r = (next() % 128) as usize;
            match r {
                0..=2 => runny.extend_from_slice(rare[r]),
                _ => runny.extend_from_slice(&words[r % 8]),
            }
        }
        for (raw, on_run_route) in [(&sparse, false), (&runny, true)] {
            let enc = crate::placed::tests::bzip2(raw, "-1");
            let before = crate::open::witness::ACCEPTED.load(Relaxed);
            let out = with_machine(i9.clone(), || crate::decode_parallel(&enc, 10).unwrap());
            assert_eq!(&out, raw);
            let took = crate::open::witness::ACCEPTED.load(Relaxed) - before;
            // short-alphabet noise stays on the column route and is never captured
            assert_eq!(
                took > 0,
                on_run_route,
                "captures {took} (run route {on_run_route})"
            );
            // forced bypass: the same bytes, no program
            if !on_run_route {
                continue;
            }
            crate::open::witness::BYPASS.store(true, Relaxed);
            let before = crate::open::witness::ACCEPTED.load(Relaxed);
            let out = with_machine(i9.clone(), || crate::decode_parallel(&enc, 10).unwrap());
            crate::open::witness::BYPASS.store(false, Relaxed);
            assert_eq!(&out, raw);
            assert_eq!(crate::open::witness::ACCEPTED.load(Relaxed), before);
            // off the cell: no direct route, so nothing is captured
            let before = crate::open::witness::ACCEPTED.load(Relaxed);
            let out = with_machine(i9.clone(), || crate::decode_parallel(&enc, 4).unwrap());
            assert_eq!(&out, raw);
            assert_eq!(crate::open::witness::ACCEPTED.load(Relaxed), before);
        }
    }

    /// (Miri-sized) the deferred interval tour end to end on a checked-in 400 KB stream (19 KB compressed) of word
    /// text with runs of many lengths: capture, edited dictionary, tape recording through
    /// `chase_pages`, spelling with tile CRCs, a reused `Program`, and the forced bypass, all at
    /// the service cell. The stream carries its own CRCs, so a wrong byte is an error; the
    /// bypass must return the same bytes. (No external encoder: the fixture is a file.)
    #[test]
    #[cfg(all(feature = "out-scratch-flat", not(feature = "a6b-endpoint-redesign")))]
    fn miri_deferred_tour_on_a_checked_in_stream() {
        use std::sync::atomic::Ordering::Relaxed;
        let _lock = crate::open::witness::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // two full blocks of word text with letter runs of many lengths, one stream
        let enc = include_bytes!("open/out_tail_tour/program/fixtures/runs-185k.bz2");
        // One worker decodes both blocks, so the second reuses the first's program and tape. The
        // direct contiguous attempt has no machine-profile gate (`decode_parallel` needs AVX2 and
        // CLMUL, which Miri's scalar kernels lack), so it reaches the tour under Miri too.
        // (the one worker is this thread, so its own count is exact whatever other tests decode)
        let accepted = || crate::open::witness::ACCEPTED_HERE.with(|c| c.get());
        let before = accepted();
        let (out, _) = crate::placed::contiguous::budget::attempt_budget(enc, 1, usize::MAX)
            .expect("direct contiguous attempt");
        let took = accepted() - before;
        assert!(out.len() > 185_000);
        assert!(took >= 1, "expected an accepted program, got {took}");
        // the forced bypass returns the same bytes and accepts nothing (a second decode: skipped
        // under Miri, where the first already ran every unsafe path)
        if cfg!(miri) {
            return;
        }
        crate::open::witness::BYPASS.store(true, Relaxed);
        let before = accepted();
        let (plain, _) = crate::placed::contiguous::budget::attempt_budget(enc, 1, usize::MAX)
            .expect("direct contiguous attempt");
        crate::open::witness::BYPASS.store(false, Relaxed);
        assert_eq!(plain, out);
        assert_eq!(accepted(), before);
    }

    /// Untimed diagnostic (never a gate): decode the Wikidata x4 corpus named by
    /// `MIBZ2_X4_CORPUS` (`bench/wikidata.py build`, four copies end to end) through the public
    /// route at the cell, report how many blocks the deferred tour accepted, and compare the
    /// bytes with the bypass. `MIBZ2_X4_EXPECT_PROGRAMS`, when set, must equal the count.
    /// `cargo test --release --lib wikidata_x4_programs -- --ignored --nocapture`
    #[test]
    #[ignore = "needs the Wikidata x4 corpus (MIBZ2_X4_CORPUS)"]
    #[cfg(feature = "out-scratch-flat")]
    fn wikidata_x4_programs_accepted() {
        use std::sync::atomic::Ordering::Relaxed;
        let path = std::env::var("MIBZ2_X4_CORPUS").expect("MIBZ2_X4_CORPUS");
        let enc = std::fs::read(path).unwrap();
        let _lock = crate::open::witness::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let i9 = Machine::of(10, 2, 20 << 20);
        crate::open::witness::BYPASS.store(false, Relaxed);
        let before = crate::open::witness::ACCEPTED.load(Relaxed);
        let on = with_machine(i9.clone(), || crate::decode_parallel(&enc, 10).unwrap());
        let programs = crate::open::witness::ACCEPTED.load(Relaxed) - before;
        crate::open::witness::BYPASS.store(true, Relaxed);
        let off = with_machine(i9, || crate::decode_parallel(&enc, 10).unwrap());
        crate::open::witness::BYPASS.store(false, Relaxed);
        eprintln!(
            "wikidata x4: {} output bytes, {programs} programs accepted",
            on.len()
        );
        assert!(on == off, "deferred tour and bypass disagree");
        if let Ok(want) = std::env::var("MIBZ2_X4_EXPECT_PROGRAMS") {
            assert_eq!(programs, want.parse::<usize>().unwrap());
        }
    }

    /// With the deferred tour on and with every capture refused, the public route returns the same
    /// bytes or the same error: concatenated streams, truncations, a flipped bit in each part of
    /// the stream (block CRC, combined CRC, symbols, header) and a short tail.
    #[test]
    #[cfg(feature = "out-scratch-flat")]
    fn deferred_interval_tour_matches_the_bypass_on_damaged_streams() {
        use std::sync::atomic::Ordering::Relaxed;
        let _lock = crate::open::witness::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let i9 = Machine::of(10, 2, 20 << 20);
        let mut x = 0x9e3779b97f4a7c15u64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let words: Vec<Vec<u8>> = (0..8)
            .map(|i| format!("w{}x{} ", i * 7919 % 997, i).into_bytes())
            .collect();
        let mut raw = Vec::new();
        while raw.len() < 1_500_000 {
            let r = (next() % 128) as usize;
            match r {
                0 => raw.extend_from_slice(&[b'a'; 40]),
                1 => raw.extend_from_slice(b"xcccccddddeeeeeeff "),
                _ => raw.extend_from_slice(&words[r % 8]),
            }
        }
        let enc = crate::placed::tests::bzip2(&raw, "-1");
        let mut cases: Vec<(String, Vec<u8>)> = vec![("valid".into(), enc.clone())];
        cases.push(("two streams".into(), [enc.clone(), enc.clone()].concat()));
        cases.push((
            "stream then short stream".into(),
            [enc.clone(), crate::placed::tests::bzip2(b"tail", "-1")].concat(),
        ));
        for cut in [
            enc.len() - 1,
            enc.len() - 5,
            enc.len() / 2,
            enc.len() / 3,
            40,
        ] {
            cases.push((format!("cut {cut}"), enc[..cut].to_vec()));
        }
        for at in [
            4,
            20,
            enc.len() / 5,
            enc.len() / 2,
            enc.len() - 9,
            enc.len() - 2,
        ] {
            for bit in [0x01u8, 0x40] {
                let mut bad = enc.clone();
                bad[at] ^= bit;
                cases.push((format!("flip {at} {bit:#x}"), bad));
            }
        }
        for (name, data) in &cases {
            crate::open::witness::BYPASS.store(false, Relaxed);
            let on = with_machine(i9.clone(), || crate::decode_parallel(data, 10));
            crate::open::witness::BYPASS.store(true, Relaxed);
            let off = with_machine(i9.clone(), || crate::decode_parallel(data, 10));
            crate::open::witness::BYPASS.store(false, Relaxed);
            assert_eq!(
                on.map_err(|e| e.to_string()),
                off.map_err(|e| e.to_string()),
                "{name}"
            );
        }
    }

    /// The direct contiguous placement (#3486) asks for the threads requested, as the
    /// measured adapter did (the weight rule then caps it at ten, or eight on dense
    /// streams), not the nine workers the old pool takes on the service topology (#3529):
    /// admission is only the eligibility test.
    #[test]
    fn direct_placement_keeps_the_measured_width() {
        let k = Kernels::detect();
        if !(cfg!(all(target_os = "linux", target_arch = "x86_64")) && k.avx2() && k.clmul()) {
            return;
        }
        let i9 = Machine::of(10, 2, 20 << 20);
        let mut x = 0x9e3779b97f4a7c15u64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        // six words at random: about 19x, so the compressed bits are below the row weight,
        // which is the Wikidata projection (ten); five letters at random: about 3x (eight)
        let words: Vec<Vec<u8>> = (0..6)
            .map(|i| format!("w{}x{} ", i * 7919 % 997, i).into_bytes())
            .collect();
        let mut dense = Vec::new();
        while dense.len() < 6_000_000 {
            dense.extend_from_slice(&words[(next() % 6) as usize]);
        }
        let sparse: Vec<u8> = (0..4_000_000).map(|_| (next() % 5) as u8 + b'a').collect();
        for (raw, want) in [(&dense, 10), (&sparse, 8)] {
            let enc = crate::placed::tests::bzip2(raw, "-1");
            for t in [10, 12, 16, 20] {
                let (out, used) =
                    with_machine(i9.clone(), || crate::decode_parallel_direct(&enc, t))
                        .unwrap_or_else(|| panic!("direct placement refused at {t}"));
                assert_eq!(&out, raw, "{t}");
                assert_eq!(used, want, "{t}: workers the attempt used, never nine");
            }
            // off the cell the old route is untouched and nothing is attempted
            for t in [1, 4, 8, 9] {
                assert!(
                    with_machine(i9.clone(), || crate::decode_parallel_direct(&enc, t)).is_none()
                );
            }
        }
    }

    /// The unpinned cells from 10 threads (#145, the Researcher's REVIEW 6943617731, then
    /// journal §76): on the measured i9 unpinned at 16 and 20 threads asked (and every other
    /// count from 11; at exactly 10, 6/24 since the 0.5.35 §5c sweep, and at exactly 12, 7/28
    /// since the 0.5.37 one), the default
    /// decoder, through each public entry point, is lazy, with 8 workers and 32 blocks in flight at 4 a thread asked (`shared_workers(10)`): the
    /// very decoder `bench-kernel-count` measured as explicit lazy 8, `parallel_workers(..,
    /// 8, 32, k, true)`, so `StreamDecoder::workers(8, 32, k, true)`: its kernel, threads and
    /// window. It was 7/28 (#514, #515) until §76 measured 7/28 at 1.049 [1.002, 1.098] of
    /// 8/32's wall. At 8 workers the plan's own kernel is lazy too (`LAZY_FROM_THREADS`)
    #[test]
    fn eight_lazy_workers_unpinned_on_the_i9() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let i9 = Machine::of(10, 2, 20 << 20);
        // 8 workers: the plan's own kernel is lazy there, so the arm is the plan's decoder
        assert_eq!((LAZY_FROM_THREADS, shared_workers(10)), (8, 8));
        assert!(Plan::Workers(shared_workers(10)).lazy());
        let cells = StreamDecoder::planned(Plan::Workers(8), 32, both);
        assert!(cells.is_lazy());
        let arm = StreamDecoder::workers(8, 32, both, true);
        assert!(arm.is_lazy());
        assert_eq!(shape(&cells), shape(&arm));
        for t in [10, 11, 12, 16, 20, 24, 64] {
            let ((dec, plan), b) = observe_builds(|| {
                with_machine(i9.clone(), || {
                    (StreamDecoder::new(t, 4 * t, both), Plan::for_threads(t))
                })
            });
            // (the plan itself is master's: ten lazy workers)
            assert_eq!(plan, Plan::Workers(10), "{t}");
            assert!(plan.lazy(), "{t}");
            assert!(dec.is_lazy(), "{t}: lazy");
            if let Some((n, w)) = match t {
                // exactly the cores: 6/24 (`shared_workers_at`, the 0.5.35 §5c sweep)
                10 => Some((6, 24)),
                // exactly 12: 7/28 (the 0.5.37 §5c sweep)
                12 => Some((7, 28)),
                _ => None,
            } {
                let few = StreamDecoder::workers(n, w, both, true);
                assert_eq!((dec.threads(), dec.window()), (n, w as u64), "{t}");
                assert_eq!(shape(&dec), shape(&few), "{t}: the measured arm's decoder");
                few.close();
                dec.close();
                continue;
            }
            assert_eq!((dec.threads(), dec.window()), (8, 32), "{t}");
            assert_eq!(shape(&dec), shape(&arm), "{t}: the measured arm's decoder");
            assert_eq!(
                (b[0].threads, b[0].window, b[0].service, b[0].pipelined),
                (8, 32, false, false),
                "{t}"
            );
            assert_eq!(
                planned_as_new(t, 4 * t, both, &i9),
                (Plan::Workers(8), 32),
                "{t}"
            );
            dec.close();
            // a caller's own window scales to the eight workers, at least one a worker
            for (slots, w) in [(1, 8), (2 * t, 16), (8 * t, 64)] {
                let dec = with_machine(i9.clone(), || StreamDecoder::new(t, slots, both));
                assert!(dec.is_lazy(), "{t} {slots}");
                assert_eq!((dec.threads(), dec.window()), (8, w), "{t} {slots}");
                dec.close();
            }
        }
        // through the reader and the whole-input entry point too, decoding (at exactly 10
        // threads 6/24 and at 12 7/28, `shared_workers_at`: the 0.5.35 and 0.5.37 §5c sweeps)
        let six = StreamDecoder::workers(6, 24, both, true);
        let seven = StreamDecoder::workers(7, 28, both, true);
        for t in [10, 12, 16, 20] {
            let (arm, nw) = match t {
                10 => (&six, (6, 24)),
                12 => (&seven, (7, 28)),
                _ => (&arm, (8, 32)),
            };
            let (out, b) = observe_builds(|| {
                with_machine(i9.clone(), || {
                    let mut r = crate::BzReader::parallel(service_tests::Z, t);
                    if let Some(dec) = r.parallel_decoder() {
                        assert!(dec.is_lazy(), "{t}");
                        assert_eq!(shape(dec), shape(arm), "{t}");
                    } else {
                        assert!(composed_workers(t, Kernels::detect(), &i9).is_some(), "{t}");
                    }
                    let mut out = Vec::new();
                    std::io::Read::read_to_end(&mut r, &mut out).unwrap();
                    out
                })
            });
            assert_eq!(out, service_tests::want(), "BzReader::parallel at {t}");
            assert!(
                (b.is_empty() && composed_workers(t, Kernels::detect(), &i9).is_some())
                    || (b.len() == 1 && (b[0].threads, b[0].window) == nw),
                "{t}: {b:?}"
            );
            let (out, b) = observe_builds(|| {
                with_machine(i9.clone(), || {
                    crate::decode_parallel(service_tests::Z, t).unwrap()
                })
            });
            assert_eq!(out, service_tests::want(), "decode_parallel at {t}");
            // (the pool's direct contiguous placement, #3486, builds no stream decoder where
            // it is admitted; where it refuses, the stream decoder is the one built)
            assert!(
                b.is_empty() || (b[0].threads, b[0].window) == nw,
                "{t}: {b:?}"
            );
        }
        // `new_lazy_as` (the W12 arms) applies the same trim: with the shipped lazy kernel it
        // is `new`'s decoder, and with another it differs in the kernel alone
        for t in [10, 12, 16, 20] {
            let (want, nw) = match t {
                10 => (&six, (6, 24)),
                12 => (&seven, (7, 28)),
                _ => (&arm, (8, 32)),
            };
            let (same, w12) = with_machine(i9.clone(), || {
                (
                    StreamDecoder::new_lazy_as::<crate::bwt::OpenCells>(t, 4 * t, both),
                    StreamDecoder::new_lazy_as::<crate::bwt::W12LazyCells>(t, 4 * t, both),
                )
            });
            assert_eq!(shape(&same), shape(want), "{t}");
            assert_eq!((w12.threads(), w12.window()), nw, "{t}");
            assert_eq!(
                w12.kernel,
                std::any::type_name::<crate::bwt::W12LazyCells>(),
                "{t}"
            );
            same.close();
            w12.close();
        }
        six.close();
        seven.close();
        // a forced plan is never replaced
        for plan in [Plan::Workers(10), Plan::Workers(9), PIPELINED_PLAN] {
            let dec = with_machine(i9.clone(), || {
                with_plan(plan, || StreamDecoder::new(12, 48, both))
            });
            assert_eq!(dec.threads(), plan.threads(), "{plan:?}");
            assert_eq!(dec.is_lazy(), plan.lazy(), "{plan:?}");
            dec.close();
        }
        for d in [cells, arm] {
            d.close();
        }
    }

    /// Off the admitted cells, nothing changes: on every other profile and thread count,
    /// the default decoder is exactly master's (`masters`: its kernel, threads, window, and
    /// whether pipelined or the service core). That is the i9 at 1 to 9 threads (8 and 9
    /// included), the i9 at 10 or more on the scalar kernels or either kernel alone, the
    /// i9 but for one fact (`near_misses`: another model, vendor or name, 9 or 11 cores, no
    /// SMT, another L3, unread, a cpu.max quota of any size, an unknown quota) at every
    /// count, and other machines' shapes
    #[test]
    fn masters_plan_everywhere_else() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let i9 = Machine::of(10, 2, 20 << 20);
        let counts = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 64];
        let same = |what: &str, m: &Machine, t: usize, k: Kernels| {
            for slots in [4 * t, 40] {
                let got = with_machine(m.clone(), || StreamDecoder::new(t, slots, k));
                let want = masters(t, slots, k, m);
                assert_eq!(shape(&got), shape(&want), "{what} at {t}, {slots}: {k:?}");
                assert!(!(got.threads == TRIMMED_WORKERS && got.is_lazy() && t >= 10));
                got.close();
                want.close();
            }
        };
        // On the unpinned i9 these are full worker counts. Only a single
        // worker still takes the eager kernel in the default decoder.
        for t in 1..=9 {
            same("the i9", &i9, t, both);
        }
        for (t, lazy) in [
            (9, true),
            (8, true),
            (7, true),
            (6, true),
            (5, true),
            (4, true),
            (3, true),
            (2, true),
            (1, false),
        ] {
            let dec = with_machine(i9.clone(), || StreamDecoder::new(t, 4 * t, both));
            assert_eq!(dec.is_lazy(), lazy, "{t}");
            assert_eq!((dec.threads(), dec.window()), (t, 4 * t as u64), "{t}");
            dec.close();
        }
        // the i9 at 10 threads or more on other kernels
        for k in [
            Kernels::scalar(),
            Kernels {
                avx2: true,
                clmul: false,
                ..Kernels::scalar()
            },
            Kernels {
                avx2: false,
                clmul: true,
                ..Kernels::scalar()
            },
        ] {
            for t in [10, 11, 12, 16, 20] {
                same("the i9", &i9, t, k);
            }
        }
        // one general fact off, or a shared affinity below the thresholds, at every count
        for (what, m) in general_misses().into_iter().chain(shared_misses()) {
            for t in counts {
                // (ten cores without SMT at 10 threads are one CPU a core: `the_shared_trim`)
                if m.target.as_ref().is_some_and(|x| pinned_one_a_core(t, x)) {
                    continue;
                }
                same(what, &m, t, both);
            }
        }
        // other machines, as the plan policy reads them
        for (phys, l3) in [
            (None, None),
            (Some(4), Some(8 << 20)),
            (Some(8), Some(16 << 20)),
            (Some(12), Some(30 << 20)),
            (Some(16), Some(32 << 20)),
        ] {
            let m = Machine {
                phys,
                l3,
                target: None,
                machine: None,
                quota: Quota::Unlimited,
            };
            for t in counts {
                same("another machine", &m, t, both);
            }
        }
    }

    /// The low trims apply at the pinned counts and shared-core requests
    /// below. Full-count kernel selection at 2 to 7 does not trim the plan.
    #[test]
    fn the_low_trims() {
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let i9 = Machine::of(10, 2, 20 << 20);
        let on = cfg!(all(target_os = "linux", target_arch = "x86_64"));
        let w = Plan::Workers;
        let cell = |t: usize, plan: Plan| trimmed_workers(t, plan, both, &i9);
        // the low cells pinned one CPU a core on exactly their threads, not on more cores,
        // and not unpinned yet
        let pin = |t: usize, plan: Plan, cores: usize| {
            trimmed_workers(t, plan, both, &Machine::of(10, 2, 20 << 20).pinned(cores))
        };
        assert_eq!(pin(8, w(8), 8), on.then_some(6));
        assert_eq!(pin(6, w(6), 6), on.then_some(5));
        assert_eq!(pin(4, w(4), 4), on.then_some(3));
        assert_eq!(pin(10, w(10), 10), on.then_some(6));
        let kind =
            |t: usize| trimmed(t, w(t), both, &Machine::of(10, 2, 20 << 20).pinned(t)).map(|c| c.1);
        assert_eq!(kind(10), on.then_some(true));
        assert_eq!(kind(8), on.then_some(true));
        // (6 pinned: lazy from 0.5.7, `bench-recalibrate-057`; eager to 0.5.6)
        assert_eq!(kind(6), on.then_some(true));
        // (4 pinned: lazy from 0.5.26, `bench-recalibrate-0525-osf`; eager to 0.5.25)
        assert_eq!(kind(4), on.then_some(true));
        for cores in [5, 6, 8, 10] {
            assert_eq!(pin(4, w(4), cores), None, "{cores}");
        }
        for cores in [9, 10] {
            assert_eq!(pin(8, w(8), cores), None, "{cores}");
        }
        for cores in [7, 8, 10] {
            assert_eq!(pin(6, w(6), cores), None, "{cores}");
        }
        // unpinned (the whole machine): no trim below the cores (at 2 to 7 the untrimmed
        // default's own lazy workers, `Plan::open_at_full_count`)
        for t in [4, 5, 6, 7, 8, 9] {
            assert_eq!(cell(t, w(t)), None, "{t}");
        }
        // from 10, 8 lazy workers unpinned (`shared_workers(10)`; 7 before §76), 6 at exactly
        // 10 and 7 at exactly 12 (`shared_workers_at`, the 0.5.35 and 0.5.37 §5c sweeps), 6 pinned
        for t in [10, 11, 12, 16, 20, 64] {
            assert_eq!(
                cell(t, w(10)),
                on.then_some(shared_workers_at(t, 10)),
                "{t}"
            );
            assert_eq!(whole_output_workers(t, both, &i9), on.then_some(10), "{t}");
        }
        for t in [0, 1, 2, 3, 9] {
            assert_eq!(cell(t, w(t)), None, "{t}");
        }
        // another plan at the cells' counts
        for (t, plan) in [
            (8, w(7)),
            (8, w(10)),
            (8, Plan::Teams { teams: 3, k: 2 }),
            (6, w(5)),
            (6, w(8)),
            (6, Plan::Teams { teams: 2, k: 3 }),
            (10, w(9)),
            (12, PIPELINED_PLAN),
        ] {
            assert_eq!(cell(t, plan), None, "{t} {plan:?}");
            assert_eq!(pin(t, plan, 10), None, "{t} {plan:?}");
        }
        for t in [0, 1, 2, 3, 4, 5, 7, 9] {
            assert_eq!(pin(t, w(t), 10), None, "{t}");
        }
        let pinned = |m: &Machine, n: usize| {
            let mut m = m.clone();
            if let Some(t) = m.target.as_mut() {
                (t.phys, t.logical) = (n, n);
            }
            m
        };
        for k in [
            Kernels::scalar(),
            Kernels {
                avx2: true,
                clmul: false,
                ..Kernels::scalar()
            },
            Kernels {
                avx2: false,
                clmul: true,
                ..Kernels::scalar()
            },
        ] {
            for t in [4, 6, 7, 8, 9, 10] {
                assert_eq!(
                    trimmed_workers(t, w(t), k, &pinned(&i9, t)),
                    None,
                    "{t} {k:?}"
                );
            }
        }
        // one general fact off, pinned as measured
        for (what, m) in general_misses() {
            for t in [4, 6, 7, 8, 9, 10] {
                let m = pinned(&m, t);
                assert_eq!(trimmed_workers(t, w(t), both, &m), None, "{what} at {t}");
            }
        }
    }

    /// The pinned cells (#145, LOGs 6945639925, 6947274621 and 6949008682; the Researcher's
    /// REVIEWs 6946555118, 6947387421 and 6948628221): on the measured i9 pinned one CPU a
    /// core on exactly the threads asked (`Machine::pinned`), the default decoder at 4
    /// a thread asked is, through each public entry point, the very decoder the bench arm
    /// measured, its kernel, threads and window:
    /// - at 10 threads, lazy 6/24 (7/28 to 0.5.36), and at 8, lazy 6/24: `ab`'s `mibz2-occ-N-S`,
    ///   `workers(n, 4n, k, true)`. The lazy letters are this dispatch's own:
    ///   `Plan::Workers(7)` and `Plan::Workers(6)` are not lazy, since `LAZY_FROM_THREADS`
    ///   stays 8;
    /// - at 6, lazy 5/20 from 0.5.7 (`bench-recalibrate-057`; eager 5/20 to 0.5.6):
    ///   `mibz2-occ-5-20`, `workers(5, 20, k, true)`, which `Plan::Workers(5)` alone would not
    ///   build;
    /// - at 4, lazy 3/12 from 0.5.26 (`bench-recalibrate-0525-osf`; eager 3/12 to 0.5.25):
    ///   `mibz2-occ-3-12`, `workers(3, 12, k, true)`, which `Plan::Workers(3)` alone would not
    ///   build.
    #[test]
    fn the_pinned_cells_on_the_i9() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let (lazy_k, eager_k) = (
            std::any::type_name::<crate::bwt::OpenCells>(),
            std::any::type_name::<crate::bwt::Cells>(),
        );
        assert_eq!(LAZY_FROM_THREADS, 8);
        for (t, n, lazy) in [
            (10, TRIMMED_WORKERS, true),
            (9, 7, true),
            (8, TRIMMED_AT_EIGHT, true),
            (7, 6, true),
            (6, TRIMMED_AT_SIX, true),
            (4, TRIMMED_AT_FOUR, true),
        ] {
            let i9 = Machine::of(10, 2, 20 << 20).pinned(t);
            let kernel = if lazy { lazy_k } else { eager_k };
            // below 8 workers a plan's own kernel is a slot for every letter: the eager
            // arm is the plan's decoder, the lazy arm is not
            assert!(!Plan::Workers(n).lazy(), "{n}");
            let planned = StreamDecoder::planned(Plan::Workers(n), 4 * n, both);
            assert_eq!(planned.kernel, eager_k, "{n}");
            let arm = StreamDecoder::workers(n, 4 * n, both, lazy);
            assert_eq!(arm.kernel, kernel, "{n}");
            assert_eq!(arm.is_lazy(), lazy, "{n}");
            if lazy {
                assert_ne!(planned.kernel, arm.kernel, "{n}");
            } else {
                assert_eq!(shape(&planned), shape(&arm), "{n}: the plan's decoder");
            }
            assert_eq!(
                trimmed(t, Plan::Workers(t), both, &i9),
                Some((n, lazy)),
                "{t}"
            );
            let ((dec, plan), b) = observe_builds(|| {
                with_machine(i9.clone(), || {
                    (StreamDecoder::new(t, 4 * t, both), Plan::for_threads(t))
                })
            });
            // (the plan itself is master's: t workers, lazy from 8)
            assert_eq!(plan, Plan::Workers(t), "{t}");
            assert_eq!(plan.lazy(), t >= 8, "{t}");
            assert_eq!(dec.kernel, kernel, "{t}");
            assert_eq!(dec.is_lazy(), lazy, "{t}");
            assert_eq!((dec.threads(), dec.window()), (n, 4 * n as u64), "{t}");
            assert_eq!(shape(&dec), shape(&arm), "{t}: the measured arm's decoder");
            assert_eq!(
                (b[0].threads, b[0].window, b[0].service, b[0].pipelined),
                (n, 4 * n as u64, false, false),
                "{t}"
            );
            assert_eq!(
                planned_as_new(t, 4 * t, both, &i9),
                (Plan::Workers(n), 4 * n),
                "{t}"
            );
            dec.close();
            // a caller's own window scales to the workers, at least one a worker
            for (slots, w) in [(1, n), (2 * t, 2 * n), (8 * t, 8 * n), (40, 40 * n / t)] {
                let dec = with_machine(i9.clone(), || StreamDecoder::new(t, slots, both));
                assert_eq!(dec.kernel, kernel, "{t} {slots}");
                assert_eq!((dec.threads(), dec.window()), (n, w as u64), "{t} {slots}");
                dec.close();
            }
            // through the reader and the whole-input entry point too, decoding
            let (out, b) = observe_builds(|| {
                with_machine(i9.clone(), || {
                    let mut r = crate::BzReader::parallel(service_tests::Z, t);
                    if let Some(dec) = r.parallel_decoder() {
                        assert_eq!(dec.kernel, kernel, "{t}");
                        assert_eq!(shape(dec), shape(&arm), "{t}");
                    } else {
                        assert!(composed_workers(t, Kernels::detect(), &i9).is_some(), "{t}");
                    }
                    let mut out = Vec::new();
                    std::io::Read::read_to_end(&mut r, &mut out).unwrap();
                    out
                })
            });
            assert_eq!(out, service_tests::want(), "BzReader::parallel at {t}");
            assert!(
                (b.is_empty() && composed_workers(t, Kernels::detect(), &i9).is_some())
                    || (b.len() == 1 && (b[0].threads, b[0].window) == (n, 4 * n as u64)),
                "{t}: {b:?}"
            );
            let (out, b) = observe_builds(|| {
                with_machine(i9.clone(), || {
                    crate::decode_parallel(service_tests::Z, t).unwrap()
                })
            });
            assert_eq!(out, service_tests::want(), "decode_parallel at {t}");
            assert_eq!((b[0].threads, b[0].window), (n, 4 * n as u64), "{t}");
            // `new_lazy_as` (the W12 arms) applies the same trim: with the shipped lazy
            // kernel it is `new`'s decoder; with another it differs in the kernel alone at a
            // lazy cell, and is `new`'s eager decoder at an eager one
            let (same, w12) = with_machine(i9.clone(), || {
                (
                    StreamDecoder::new_lazy_as::<crate::bwt::OpenCells>(t, 4 * t, both),
                    StreamDecoder::new_lazy_as::<crate::bwt::W12LazyCells>(t, 4 * t, both),
                )
            });
            assert_eq!(shape(&same), shape(&arm), "{t}");
            assert_eq!((w12.threads(), w12.window()), (n, 4 * n as u64), "{t}");
            let w12_kernel = if lazy {
                std::any::type_name::<crate::bwt::W12LazyCells>()
            } else {
                eager_k
            };
            assert_eq!(w12.kernel, w12_kernel, "{t}");
            // a forced plan is never replaced
            for forced in [Plan::Workers(t), Plan::Workers(n), PIPELINED_PLAN] {
                let dec = with_machine(i9.clone(), || {
                    with_plan(forced, || StreamDecoder::new(t, 4 * t, both))
                });
                assert_eq!(dec.threads(), forced.threads(), "{t} {forced:?}");
                assert_eq!(dec.is_lazy(), forced.lazy(), "{t} {forced:?}");
                dec.close();
            }
            // one general fact off (pinned as measured), or other kernels: master's
            let mut off: Vec<(String, Machine, Kernels)> = general_misses()
                .into_iter()
                .map(|(w, mut m)| {
                    if let Some(p) = m.target.as_mut() {
                        (p.phys, p.logical) = (t, t);
                    }
                    (w.to_string(), m, both)
                })
                .collect();
            off.push(("scalar".into(), i9.clone(), Kernels::scalar()));
            for (what, m, k) in off {
                let dec = with_machine(m.clone(), || StreamDecoder::new(t, 4 * t, k));
                let want = masters(t, 4 * t, k, &m);
                assert_eq!(shape(&dec), shape(&want), "{what} at {t}");
                assert_ne!(dec.threads(), n, "{what} at {t}");
                dec.close();
                want.close();
            }
            for d in [planned, arm, same, w12] {
                d.close();
            }
        }
    }

    /// 0.5.7's six-thread cells (RELEASING §5c, `bench-recalibrate-057`,
    /// recalibrate-057/run-20261119T185157Z; #145 QUEUED 7019256217): on the measured i9 at
    /// exactly 6 threads asked, the default decoder is lazy (`OpenCells`), the very decoder
    /// each adopted arm measured, with the shipped worker count and window:
    /// - pinned one CPU a core on CPUs 0-5: 5 workers, 20 blocks (`mibz2-occ-5-20`, which won
    ///   0.9340 [0.9264, 0.9417] of eager 5/20's wall on Wikidata);
    /// - unpinned (the whole machine): the plan's 6 workers, 24 blocks (`mibz2-occ-6-24`,
    ///   0.8531 [0.8024, 0.9071] of eager 6/24's).
    ///
    /// Through `StreamDecoder::new`, `BzReader::parallel` and `decode_parallel`, the output
    /// the same. Outside those trims the six default workers also use
    /// `OpenCells`; the explicit plan and `LAZY_FROM_THREADS` are unchanged.
    #[test]
    fn the_six_thread_cells_from_0_5_7() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let open = std::any::type_name::<crate::bwt::OpenCells>();
        assert_eq!(LAZY_FROM_THREADS, 8);
        assert!(!Plan::Workers(6).lazy() && !Plan::Workers(5).lazy());
        assert_eq!((TRIMMED_AT_SIX, 6), (5, 6));
        for (what, m, n) in [
            (
                "pinned 0-5",
                Machine::of(10, 2, 20 << 20).pinned(6),
                TRIMMED_AT_SIX,
            ),
            ("unpinned", Machine::of(10, 2, 20 << 20), 6),
        ] {
            assert_eq!(
                with_machine(m.clone(), || Plan::for_threads(6)),
                Plan::Workers(6)
            );
            assert_eq!(
                trimmed(6, Plan::Workers(6), both, &m),
                // (unpinned, no cell: the plan's six take the lazy kernel at full count,
                // `Plan::open_at_full_count`, the same decoder)
                (n != 6).then_some((n, true)),
                "{what}"
            );
            let arm = StreamDecoder::workers(n, 4 * n, both, true);
            assert_eq!(arm.kernel, open, "{what}");
            let (dec, b) =
                observe_builds(|| with_machine(m.clone(), || StreamDecoder::new(6, 24, both)));
            assert_eq!(dec.kernel, open, "{what}");
            assert!(dec.is_lazy(), "{what}");
            assert_eq!(
                shape(&dec),
                shape(&arm),
                "{what}: the measured arm's decoder"
            );
            assert_eq!((b[0].threads, b[0].window), (n, 4 * n as u64), "{what}");
            dec.close();
            arm.close();
            let (out, b) = observe_builds(|| {
                with_machine(m.clone(), || {
                    let mut r = crate::BzReader::parallel(service_tests::Z, 6);
                    let mut out = Vec::new();
                    std::io::Read::read_to_end(&mut r, &mut out).unwrap();
                    out
                })
            });
            assert_eq!(out, service_tests::want(), "{what}");
            assert!(
                (b.is_empty() && composed_workers(6, Kernels::detect(), &m).is_some())
                    || (b.len() == 1 && (b[0].threads, b[0].window) == (n, 4 * n as u64)),
                "{what}: {b:?}"
            );
            let (out, b) = observe_builds(|| {
                with_machine(m.clone(), || {
                    crate::decode_parallel(service_tests::Z, 6).unwrap()
                })
            });
            assert_eq!(out, service_tests::want(), "{what}");
            assert_eq!((b[0].threads, b[0].window), (n, 4 * n as u64), "{what}");
        }
        // At 6 elsewhere the plan keeps all six workers, now on OpenCells.
        let mut quota = Machine::of(10, 2, 20 << 20);
        quota.quota = Quota::Cpus(20.0);
        for (what, m, k) in [
            ("a quota", quota, both),
            (
                "pinned to 7 cores",
                Machine::of(10, 2, 20 << 20).pinned(7),
                both,
            ),
            (
                "unpinned, scalar kernels",
                Machine::of(10, 2, 20 << 20),
                Kernels::scalar(),
            ),
            ("another machine", Machine::default(), both),
        ] {
            assert_eq!(trimmed(6, Plan::Workers(6), k, &m), None, "{what}");
            let dec = with_machine(m.clone(), || StreamDecoder::new(6, 24, k));
            assert_eq!(
                (dec.kernel, dec.threads(), dec.window()),
                (open, 6, 24),
                "{what}"
            );
            dec.close();
        }
    }

    /// 0.5.8's four-thread cells (RELEASING §5c, `bench-recalibrate-058`,
    /// recalibrate-058/run-20261121T020723Z): on the measured i9 at exactly 4 threads asked,
    /// - unpinned (the whole machine): the default decoder is lazy (`OpenCells`), the plan's 4
    ///   workers and 16 blocks, the very decoder the adopted arm measured (`mibz2-occ-4-16`,
    ///   0.9452 [0.9225, 0.9685] of eager 4/16's wall on Wikidata, at 0.927 of its memory);
    /// - pinned one CPU a core on CPUs 0-3: eager 3/12 at 0.5.8 (`TRIMMED_AT_FOUR`,
    ///   `mibz2-oce-3-12`), as that pinned family adopted nothing; lazy 3/12
    ///   (`mibz2-occ-3-12`) from 0.5.26 (`bench-recalibrate-0525-osf`).
    ///
    /// Through `StreamDecoder::new`, `BzReader::parallel` and `decode_parallel`, the output
    /// the same. Outside those trims the four default workers also use
    /// `OpenCells`; the explicit plan and `LAZY_FROM_THREADS` are unchanged.
    #[test]
    fn the_four_thread_cells_from_0_5_8() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let open = std::any::type_name::<crate::bwt::OpenCells>();
        assert_eq!(LAZY_FROM_THREADS, 8);
        assert!(!Plan::Workers(4).lazy() && !Plan::Workers(3).lazy());
        assert_eq!((TRIMMED_AT_FOUR, 4), (3, 4));
        for (what, m, n, lazy, kernel) in [
            (
                "pinned 0-3",
                Machine::of(10, 2, 20 << 20).pinned(4),
                TRIMMED_AT_FOUR,
                true,
                open,
            ),
            ("unpinned", Machine::of(10, 2, 20 << 20), 4, true, open),
        ] {
            assert_eq!(
                with_machine(m.clone(), || Plan::for_threads(4)),
                Plan::Workers(4)
            );
            assert_eq!(
                trimmed(4, Plan::Workers(4), both, &m),
                (n != 4).then_some((n, lazy)),
                "{what}"
            );
            let arm = StreamDecoder::workers(n, 4 * n, both, lazy);
            assert_eq!(arm.kernel, kernel, "{what}");
            let (dec, b) =
                observe_builds(|| with_machine(m.clone(), || StreamDecoder::new(4, 16, both)));
            assert_eq!(dec.kernel, kernel, "{what}");
            assert_eq!(dec.is_lazy(), lazy, "{what}");
            assert_eq!(
                shape(&dec),
                shape(&arm),
                "{what}: the measured arm's decoder"
            );
            assert_eq!((b[0].threads, b[0].window), (n, 4 * n as u64), "{what}");
            dec.close();
            arm.close();
            let (out, b) = observe_builds(|| {
                with_machine(m.clone(), || {
                    let mut r = crate::BzReader::parallel(service_tests::Z, 4);
                    let mut out = Vec::new();
                    std::io::Read::read_to_end(&mut r, &mut out).unwrap();
                    out
                })
            });
            assert_eq!(out, service_tests::want(), "{what}");
            assert!(
                (b.is_empty() && composed_workers(4, Kernels::detect(), &m).is_some())
                    || (b.len() == 1 && (b[0].threads, b[0].window) == (n, 4 * n as u64)),
                "{what}: {b:?}"
            );
            let (out, b) = observe_builds(|| {
                with_machine(m.clone(), || {
                    crate::decode_parallel(service_tests::Z, 4).unwrap()
                })
            });
            assert_eq!(out, service_tests::want(), "{what}");
            assert_eq!((b[0].threads, b[0].window), (n, 4 * n as u64), "{what}");
        }
        // At 4 elsewhere the plan keeps all four workers, now on OpenCells.
        let mut quota = Machine::of(10, 2, 20 << 20);
        quota.quota = Quota::Cpus(20.0);
        for (what, m, k) in [
            ("a quota", quota, both),
            (
                "pinned to 8 cores",
                Machine::of(10, 2, 20 << 20).pinned(8),
                both,
            ),
            (
                "unpinned, scalar kernels",
                Machine::of(10, 2, 20 << 20),
                Kernels::scalar(),
            ),
            ("another machine", Machine::default(), both),
        ] {
            assert_eq!(trimmed(4, Plan::Workers(4), k, &m), None, "{what}");
            let dec = with_machine(m.clone(), || StreamDecoder::new(4, 16, k));
            assert_eq!(
                (dec.kernel, dec.threads(), dec.window()),
                (open, 4, 16),
                "{what}"
            );
            dec.close();
        }
    }

    /// Pinned or not on a ten-core, twenty-CPU machine (#145, the release-scaling run's
    /// finding, `bench-unpinned`'s LOG 6949008682, and the Researcher's REVIEWs 6947387421
    /// and 6948628221; `Machine::pinned`). The cells read the affinity's shape, not the CPU:
    /// - pinned one CPU on each of exactly the threads asked, no two on a core
    ///   (`pinned_one_a_core`), as every sweep measured them: lazy 3/12 at 4 (pinned 0-3;
    ///   eager to 0.5.25), lazy 5/20 at 6 (0-5), lazy 6/24 at 8 (0-7), lazy 6/24 at 10 (0-9; 7/28 to 0.5.36);
    /// - every SMT sibling of ten cores (`shared_cores`, unpinned), from 10 threads: lazy
    ///   8/32 (`shared_workers(10)`, journal §76; lazy 7/28 before, measured unpinned at 0.873
    ///   of 10/40); below 10 threads no cell (the plan's own workers, lazy at 2 to 7 by
    ///   `Plan::open_at_full_count`).
    ///
    /// Through every entry point. Any other mask (two CPUs of a core, {0,10,1,11} at 4;
    /// fewer or more cores than threads, 0-7 at 4 or 6; most CPUs but not all) and any quota
    /// keep the plan
    #[test]
    fn pinned_or_unpinned_on_the_i9() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let w = Plan::Workers;
        let i9 = Machine::of(10, 2, 20 << 20);
        // a mask of `logical` CPUs on `phys` cores of the i9
        let mask = |phys: usize, logical: usize| {
            let mut m = Machine::of(10, 2, 20 << 20);
            m.phys = Some(phys);
            let t = m.target.as_mut().unwrap();
            (t.phys, t.logical) = (phys, logical);
            m
        };
        // (threads, pinned workers, lazy, unpinned cell): unpinned, 10's is 8 lazy workers
        // (`shared_workers(10)`, journal §76; the pinned cell's own 7 before), 6's (from 0.5.7)
        // the plan's six workers on the lazy kernel, and 4's (from 0.5.8) the plan's four on
        // the lazy kernel
        for (t, n, lazy, unpinned) in [
            (4, 3, true, None),
            (6, 5, true, None),
            (8, 6, true, None),
            (10, 6, true, Some((shared_workers_at(10, 10), true))),
        ] {
            for (what, m, cell) in [
                (
                    "pinned",
                    Machine::of(10, 2, 20 << 20).pinned(t),
                    Some((n, lazy)),
                ),
                ("unpinned", i9.clone(), unpinned),
            ] {
                let trims = cell.is_some();
                let (n, lazy) = cell.unwrap_or((n, lazy));
                let arm = StreamDecoder::workers(n, 4 * n, both, lazy);
                let plan = with_machine(m.clone(), || Plan::for_threads(t));
                assert_eq!(plan, w(t), "{what} {t}");
                let want_n = trims.then_some(n);
                assert_eq!(trimmed_workers(t, plan, both, &m), want_n, "{what} {t}");
                assert_eq!(
                    whole_output_workers(t, both, &m).is_some(),
                    t == 10 && what == "unpinned",
                    "{what} {t}"
                );
                let (dec, b) = observe_builds(|| {
                    with_machine(m.clone(), || StreamDecoder::new(t, 4 * t, both))
                });
                assert_eq!(
                    trimmed(t, plan, both, &m),
                    trims.then_some((n, lazy)),
                    "{what} {t}"
                );
                if trims {
                    assert_eq!(dec.is_lazy(), lazy, "{what} {t}");
                    assert_eq!(shape(&dec), shape(&arm), "{what} {t}");
                    assert_eq!((b[0].threads, b[0].window), (n, 4 * n as u64), "{what} {t}");
                } else {
                    let want = masters(t, 4 * t, both, &m);
                    assert_eq!(shape(&dec), shape(&want), "{what} {t}: master's");
                    assert_eq!((b[0].threads, b[0].window), (t, 4 * t as u64), "{what} {t}");
                    want.close();
                }
                dec.close();
                let (wn, ww) = if trims { (n, 4 * n) } else { (t, 4 * t) };
                let (out, b) = observe_builds(|| {
                    with_machine(m.clone(), || {
                        let mut r = crate::BzReader::parallel(service_tests::Z, t);
                        let mut out = Vec::new();
                        std::io::Read::read_to_end(&mut r, &mut out).unwrap();
                        out
                    })
                });
                assert_eq!(
                    out,
                    service_tests::want(),
                    "{what} BzReader::parallel at {t}"
                );
                assert!(
                    (b.is_empty() && composed_workers(t, Kernels::detect(), &m).is_some())
                        || (b.len() == 1 && (b[0].threads, b[0].window) == (wn, ww as u64)),
                    "{what} {t}: {b:?}"
                );
                let (out, b) = observe_builds(|| {
                    with_machine(m.clone(), || {
                        crate::decode_parallel(service_tests::Z, t).unwrap()
                    })
                });
                assert_eq!(out, service_tests::want(), "{what} decode_parallel at {t}");
                // (a stream decoder is built unless the pool's direct placement is admitted)
                assert!(
                    b.is_empty() || (b[0].threads, b[0].window) == (wn, ww as u64),
                    "{what} {t}: {b:?}"
                );
                let w12 = with_machine(m.clone(), || {
                    StreamDecoder::new_lazy_as::<crate::bwt::W12LazyCells>(t, 4 * t, both)
                });
                assert_eq!((w12.threads(), w12.window()), (wn, ww as u64), "{what} {t}");
                w12.close();
                // any quota, or an unknown one: master's
                for q in [Quota::Cpus(20.0), Quota::Cpus(t as f64), Quota::Unknown] {
                    let mq = Machine {
                        quota: q,
                        ..m.clone()
                    };
                    assert_eq!(
                        trimmed_workers(t, plan, both, &mq),
                        None,
                        "{what} {t} {q:?}"
                    );
                    let dec = with_machine(mq.clone(), || StreamDecoder::new(t, 4 * t, both));
                    let want = masters(t, 4 * t, both, &mq);
                    assert_eq!(shape(&dec), shape(&want), "{what} {t} {q:?}");
                    dec.close();
                    want.close();
                }
                arm.close();
            }
        }
        // pinned one a core on more cores than the threads asked: refused (the measured class
        // is exactly T cores, REVIEW 6948628221), and the default is master's
        for (t, cores) in [(4, 8), (6, 7), (6, 8), (6, 10), (8, 9), (8, 10)] {
            let m = Machine::of(10, 2, 20 << 20).pinned(cores);
            let plan = with_machine(m.clone(), || Plan::for_threads(t));
            assert_eq!(plan, w(t), "{t} on {cores}");
            assert_eq!(trimmed_workers(t, plan, both, &m), None, "{t} on {cores}");
            let dec = with_machine(m.clone(), || StreamDecoder::new(t, 4 * t, both));
            let want = masters(t, 4 * t, both, &m);
            assert_eq!(shape(&dec), shape(&want), "{t} on {cores}");
            assert_eq!(dec.threads(), t, "{t} on {cores}");
            dec.close();
            want.close();
        }
        // unpinned from 10 threads, as #524, at 8 workers from journal §76, but 7 at exactly 12
        // (the 0.5.37 §5c sweep)
        for (t, n) in [
            (11, 8),
            (12, 7),
            (13, 8),
            (16, 8),
            (20, 8),
            (24, 8),
            (64, 8),
        ] {
            assert_eq!(trimmed_workers(t, w(10), both, &i9), Some(n), "{t}");
        }
        // other masks: never trimmed, and the default is master's
        let others = [
            // fewer cores than threads, one CPU a core
            (6, mask(4, 4)),
            (8, mask(4, 4)),
            (8, mask(7, 7)),
            (10, mask(9, 9)),
            (12, mask(10, 10)),
            (16, mask(10, 10)),
            (20, mask(10, 10)),
            // two CPUs of a core: {0,10,1,11}, {0-2,10-12}, {0-3,10-13}, {0-4,10-14}
            (4, mask(2, 4)),
            (6, mask(3, 6)),
            (8, mask(4, 8)),
            (10, mask(5, 10)),
            // as many CPUs as threads, some sharing a core: 0-7 and 10
            (8, mask(8, 9)),
            (6, mask(6, 7)),
            // most CPUs but not all (0-18), and every core with a sibling short
            (12, mask(10, 19)),
            (10, mask(10, 19)),
            (8, mask(10, 19)),
        ];
        for (t, m) in &others {
            let tg = m.target.as_ref().unwrap();
            let what = format!("{t} on {} CPUs of {} cores", tg.logical, tg.phys);
            let plan = with_machine(m.clone(), || Plan::for_threads(*t));
            assert_eq!(trimmed_workers(*t, plan, both, m), None, "{what}");
            for p in [w(4), w(6), w(8), w(10)] {
                assert_eq!(trimmed_workers(*t, p, both, m), None, "{what} {p:?}");
            }
            assert_eq!(whole_output_workers(*t, both, m), None, "{what}");
            let dec = with_machine(m.clone(), || StreamDecoder::new(*t, 4 * *t, both));
            let want = masters(*t, 4 * *t, both, m);
            assert_eq!(shape(&dec), shape(&want), "{what}");
            dec.close();
            want.close();
        }
        // the affinity unread: never trimmed (the machine's own facts are not read)
        for m in [
            Machine {
                target: None,
                ..i9.clone()
            },
            Machine {
                target: None,
                ..Machine::of(10, 2, 20 << 20).pinned(8)
            },
        ] {
            for t in [4, 6, 8, 10, 12] {
                assert_eq!(trimmed_workers(t, w(t.min(10)), both, &m), None, "{t}");
            }
        }
        // the gates themselves
        assert!(pinned_one_a_core(
            8,
            Machine::of(10, 2, 20 << 20)
                .pinned(8)
                .target
                .as_ref()
                .unwrap()
        ));
        assert!(pinned_one_a_core(
            10,
            Machine::of(10, 2, 20 << 20)
                .pinned(10)
                .target
                .as_ref()
                .unwrap()
        ));
        assert!(!pinned_one_a_core(
            6,
            Machine::of(10, 2, 20 << 20)
                .pinned(8)
                .target
                .as_ref()
                .unwrap()
        ));
        assert!(!pinned_one_a_core(
            4,
            Machine::of(10, 2, 20 << 20)
                .pinned(8)
                .target
                .as_ref()
                .unwrap()
        ));
        assert!(!pinned_one_a_core(
            8,
            Machine::of(10, 2, 20 << 20)
                .pinned(6)
                .target
                .as_ref()
                .unwrap()
        ));
        assert!(!pinned_one_a_core(4, mask(2, 4).target.as_ref().unwrap()));
        assert!(!pinned_one_a_core(8, i9.target.as_ref().unwrap()));
        let shared = |m: &Machine| shared_cores(m.target.as_ref().unwrap());
        assert!(shared(&i9) && !shared(&Machine::of(10, 2, 20 << 20).pinned(10)));
        assert!(shared(&mask(4, 8)) && shared(&Machine::of(10, 2, 20 << 20).cores(6)));
        assert!(!shared(&mask(10, 19)) && !shared(&mask(8, 9)));
    }

    #[test]
    fn open_full_count_workers_keep_explicit_plans_and_windows() {
        let k = Kernels::detect();
        let open = std::any::type_name::<crate::bwt::OpenCells>();
        let eager = std::any::type_name::<crate::bwt::Cells>();
        let alternate = std::any::type_name::<crate::bwt::W12LazyCells>();
        for t in 2..=7 {
            let p = Plan::Workers(t);
            assert!(!p.lazy());
            assert!(!p.open_at_full_count(t + 1, false));
            assert!(!PIPELINED_PLAN.open_at_full_count(t, false));
            let machine = Machine::default();
            for slots in [t, 2 * t + 1, 4 * t] {
                with_machine(machine.clone(), || {
                    let dec = StreamDecoder::new(t, slots, k);
                    assert_eq!(shape(&dec), (open, t, slots as u64, false, false));
                    dec.close();
                    let mirror =
                        StreamDecoder::new_lazy_as::<crate::bwt::W12LazyCells>(t, slots, k);
                    assert_eq!(shape(&mirror), (alternate, t, slots as u64, false, false));
                    mirror.close();
                    let explicit = StreamDecoder::planned(p, slots, k);
                    assert_eq!(shape(&explicit), (eager, t, slots as u64, false, false));
                    explicit.close();
                    with_plan(p, || {
                        let forced = StreamDecoder::new(t, slots, k);
                        assert_eq!(shape(&forced), (eager, t, slots as u64, false, false));
                        forced.close();
                    });
                });
            }
        }
        let five = with_machine(Machine::of(10, 2, 20 << 20).pinned(5), || {
            StreamDecoder::new(5, 20, k)
        });
        assert_eq!(shape(&five), (open, 5, 20, false, false));
        five.close();
    }

    /// Workers invert with lazy letters exactly from `LAZY_FROM_THREADS` of them: by the
    /// plan, by the decoder a plan builds (read from the kernel its workers run), and by
    /// the default with the plan forced. Teams never do; `workers` gives either kernel at
    /// any count.
    #[test]
    fn lazy_letters_from_their_thread_count() {
        let k = Kernels::detect();
        assert_eq!(LAZY_FROM_THREADS, 8);
        for t in [1, 2, 3, 4, 7, 8, 9, 12, 20] {
            let lazy = t >= LAZY_FROM_THREADS;
            assert_eq!(Plan::Workers(t).lazy(), lazy, "{t}");
            let dec = StreamDecoder::planned(Plan::Workers(t), 2 * t, k);
            assert_eq!((dec.is_lazy(), dec.threads()), (lazy, t), "{t}");
            dec.close();
            let dec = with_plan(Plan::Workers(t), || StreamDecoder::new(t, 2 * t, k));
            assert_eq!(dec.is_lazy(), lazy, "the default at {t} workers");
            dec.close();
            for forced in [false, true] {
                let dec = StreamDecoder::workers(t, 2 * t, k, forced);
                assert_eq!((dec.is_lazy(), dec.threads()), (forced, t), "{t}");
                dec.close();
            }
        }
        // on a machine whose cores are not known, the plan is workers at every count
        assert!(!plan_with(7, None, None).lazy() && plan_with(8, None, None).lazy());
        // the i9: lazy workers at 8 to 10 threads, teams from 11
        let i9 = (Some(10), Some(20 << 20));
        assert!(!plan_with(6, i9.0, i9.1).lazy());
        for t in [8, 9, 10, 11, 20] {
            assert!(plan_with(t, i9.0, i9.1).lazy(), "{t}");
        }
        for plan in [
            PIPELINED_PLAN,
            Plan::Teams { teams: 8, k: 2 },
            Plan::Teams { teams: 3, k: 4 },
            Plan::Teams { teams: 2, k: 9 },
        ] {
            assert!(!plan.lazy(), "{plan:?}");
            let dec = StreamDecoder::planned(plan, 2 * plan.workers(), k);
            assert!(!dec.is_lazy(), "{plan:?}");
            dec.close();
        }
    }

    /// The default decoder's threads are the plan's for this machine, pipelined at
    /// `PIPELINED_PLAN` alone; and with each plan forced, whatever the machine
    #[test]
    fn the_default_is_the_plan() {
        for t in [1, 4, 8] {
            let dec = StreamDecoder::new(t, 2 * t, Kernels::detect());
            // (or a cell's trimmed workers, on this machine's affinity: `trimmed`)
            let plan = Plan::for_threads(t);
            let want = trimmed_here(t, plan, Kernels::detect()).map_or(plan.threads(), |c| c.0);
            assert_eq!(dec.threads(), want);
            assert_eq!(dec.is_pipelined(), Plan::for_threads(t) == PIPELINED_PLAN);
            dec.close();
            let e = dec.read(&mut [0; 16]).unwrap_err();
            assert_eq!(e.kind, ErrorKind::Empty);
        }
        for plan in [
            PIPELINED_PLAN,
            Plan::Workers(4),
            Plan::Teams { teams: 4, k: 2 },
            Plan::Teams { teams: 2, k: 3 },
            Plan::Teams { teams: 3, k: 4 },
        ] {
            let dec = with_plan(plan, || StreamDecoder::new(10, 40, Kernels::detect()));
            assert_eq!(dec.is_pipelined(), plan == PIPELINED_PLAN, "{plan:?}");
            assert_eq!(dec.threads(), plan.threads(), "{plan:?}");
            dec.close();
            let e = dec.read(&mut [0; 16]).unwrap_err();
            assert_eq!(e.kind, ErrorKind::Empty);
        }
    }

    /// A machine's files for discovery's tests: each path's text, or the error reading it;
    /// a path not given is not found, and a directory is there if listed
    #[derive(Default, Clone)]
    struct FakeFs {
        files: std::collections::BTreeMap<String, Result<String, std::io::ErrorKind>>,
        dirs: std::collections::BTreeSet<String>,
    }

    impl FakeFs {
        fn file(mut self, p: &str, s: &str) -> Self {
            self.files.insert(p.into(), Ok(s.into()));
            self
        }
        fn fails(mut self, p: &str, e: std::io::ErrorKind) -> Self {
            self.files.insert(p.into(), Err(e));
            self
        }
        fn dir(mut self, p: &str) -> Self {
            self.dirs.insert(p.into());
            self
        }
        fn without(mut self, p: &str) -> Self {
            self.files.remove(p);
            self.dirs.remove(p);
            self
        }
    }

    impl Fs for FakeFs {
        fn read(&self, p: &str) -> std::io::Result<String> {
            match self.files.get(p) {
                Some(Ok(s)) => Ok(s.clone()),
                Some(Err(e)) => Err((*e).into()),
                None => Err(std::io::ErrorKind::NotFound.into()),
            }
        }
        fn is_dir(&self, p: &str) -> bool {
            self.dirs.contains(p)
        }
    }

    /// A desktop's cgroup v2 hierarchy: the process in /user.slice/u/app, the true root
    /// mounted at /sys/fs/cgroup, no `cpu.max` anywhere (the controller enabled nowhere)
    fn hierarchy() -> FakeFs {
        let root = "/sys/fs/cgroup";
        FakeFs::default()
            .file("/proc/self/cgroup", "0::/user.slice/u/app\n")
            .file(
                "/proc/self/mountinfo",
                "22 1 0:21 / / rw - ext4 /dev/vda rw\n\
                 30 22 0:26 / /sys/fs/cgroup rw,nosuid - cgroup2 cgroup2 rw\n",
            )
            .dir(root)
            .dir("/sys/fs/cgroup/user.slice")
            .dir("/sys/fs/cgroup/user.slice/u")
            .dir("/sys/fs/cgroup/user.slice/u/app")
            .file("/sys/fs/cgroup/user.slice/cgroup.type", "domain\n")
    }

    /// Discovery's quota fails closed: unreadable membership, an unreadable or restrictive
    /// parent, no or a relocated v2 mount, cgroup v1 alone, a hidden ancestor (a cgroup
    /// namespace) are `Unknown` or the limit; an established unlimited hierarchy, and
    /// inherited quotas below and at ten, are what they are
    #[test]
    fn discovery_fails_closed_quota() {
        let (leaf, parent) = (
            "/sys/fs/cgroup/user.slice/u/app/cpu.max",
            "/sys/fs/cgroup/user.slice/cpu.max",
        );
        let i9 = Machine::of(10, 2, 20 << 20);
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let here = cfg!(all(target_os = "linux", target_arch = "x86_64"));
        let on = |fs: &FakeFs| {
            trimmed(
                10,
                Plan::Workers(10),
                both,
                &Machine {
                    quota: cpu_quota(fs),
                    ..i9.clone()
                },
            )
            .is_some()
        };
        // (the quota is read on any Linux, whatever the architecture: `cpu_quota`)
        let linux = cfg!(target_os = "linux");
        let unlimited = if linux {
            Quota::Unlimited
        } else {
            Quota::Unknown
        };
        let cases: Vec<(&str, FakeFs, Quota)> = vec![
            ("established unlimited", hierarchy(), unlimited),
            (
                "a leaf's max",
                hierarchy().file(leaf, "max 100000\n"),
                unlimited,
            ),
            (
                "membership unreadable",
                hierarchy().fails("/proc/self/cgroup", std::io::ErrorKind::PermissionDenied),
                Quota::Unknown,
            ),
            (
                "membership missing",
                hierarchy().without("/proc/self/cgroup"),
                Quota::Unknown,
            ),
            (
                "a parent's cpu.max unreadable",
                hierarchy().fails(parent, std::io::ErrorKind::PermissionDenied),
                Quota::Unknown,
            ),
            (
                "a parent's cpu.max an I/O error, beneath an unlimited leaf",
                hierarchy()
                    .file(leaf, "max 100000\n")
                    .fails(parent, std::io::ErrorKind::Other),
                Quota::Unknown,
            ),
            (
                "a restrictive parent beneath an unlimited leaf",
                hierarchy()
                    .file(leaf, "max 100000\n")
                    .file(parent, "800000 100000\n"),
                if linux {
                    Quota::Cpus(8.0)
                } else {
                    Quota::Unknown
                },
            ),
            (
                "an inherited quota of ten",
                hierarchy().file(parent, "1000000 100000\n"),
                if linux {
                    Quota::Cpus(10.0)
                } else {
                    Quota::Unknown
                },
            ),
            (
                "the tightest of two",
                hierarchy()
                    .file(leaf, "1500000 100000\n")
                    .file(parent, "1200000 100000\n"),
                if linux {
                    Quota::Cpus(12.0)
                } else {
                    Quota::Unknown
                },
            ),
            (
                "a parent's cpu.max unparsable",
                hierarchy().file(parent, "max garbage\n"),
                Quota::Unknown,
            ),
            (
                "a level's directory missing",
                hierarchy().without("/sys/fs/cgroup/user.slice/u"),
                Quota::Unknown,
            ),
            (
                "no cgroup2 mount",
                hierarchy().file(
                    "/proc/self/mountinfo",
                    "22 1 0:21 / / rw - ext4 /dev/vda rw\n",
                ),
                Quota::Unknown,
            ),
            (
                "mountinfo unreadable",
                hierarchy().fails("/proc/self/mountinfo", std::io::ErrorKind::PermissionDenied),
                Quota::Unknown,
            ),
            (
                "a relocated mount (its root not the process's ancestor)",
                hierarchy().file(
                    "/proc/self/mountinfo",
                    "30 22 0:26 /system.slice /sys/fs/cgroup rw - cgroup2 cgroup2 rw\n",
                ),
                Quota::Unknown,
            ),
            (
                "two cgroup2 mounts",
                hierarchy().file(
                    "/proc/self/mountinfo",
                    "30 22 0:26 / /sys/fs/cgroup rw - cgroup2 cgroup2 rw\n\
                     31 22 0:26 / /mnt/cg rw - cgroup2 cgroup2 rw\n",
                ),
                Quota::Unknown,
            ),
            (
                "cgroup v1 alone",
                hierarchy().file(
                    "/proc/self/cgroup",
                    "4:cpu,cpuacct:/user.slice\n1:name=systemd:/x\n",
                ),
                Quota::Unknown,
            ),
            (
                "a hidden ancestor (the mount's top not the true root)",
                hierarchy().file("/sys/fs/cgroup/cgroup.type", "domain\n"),
                Quota::Unknown,
            ),
            (
                "the root's cgroup.type unreadable",
                hierarchy().fails(
                    "/sys/fs/cgroup/cgroup.type",
                    std::io::ErrorKind::PermissionDenied,
                ),
                Quota::Unknown,
            ),
        ];
        for (what, fs, want) in &cases {
            assert_eq!(cpu_quota(fs), *want, "{what}");
            let admits = matches!(want, Quota::Unlimited);
            assert_eq!(on(fs), here && admits, "{what}: the predicate");
        }
        // `cpu.max`, strictly
        assert_eq!(parse_cpu_max("max 100000\n"), Quota::Unlimited);
        assert_eq!(parse_cpu_max("200000 100000\n"), Quota::Cpus(2.0));
        assert_eq!(parse_cpu_max("1000000 100000"), Quota::Cpus(10.0));
        for bad in [
            "",
            "\n",
            "x 100000",
            "100000 0",
            "100000",
            "-5 100000",
            "max garbage",
            "max",
            "inf 100000",
            "1e6 100000",
            "max 100000 5",
            "max  100000",
            "+5 100000",
            "max 100000\n\n",
            "0 100000",
        ] {
            assert_eq!(parse_cpu_max(bad), Quota::Unknown, "{bad:?}");
        }
    }

    /// A ten-core, twenty-CPU Comet Lake-S as sysfs and cpuinfo show it, CPU n on core
    /// n % 10
    fn cpus() -> FakeFs {
        let sys = "/sys/devices/system/cpu";
        let mut fs = FakeFs::default()
            .file("/proc/self/status", "Name:\tx\nCpus_allowed_list:\t0-19\n")
            .file(&format!("{sys}/online"), "0-19\n")
            .file(&format!("{sys}/present"), "0-19\n");
        let mut info = String::new();
        for c in 0..20 {
            let t = format!("{sys}/cpu{c}");
            fs = fs
                .file(&format!("{t}/topology/core_id"), &format!("{}\n", c % 10))
                .file(&format!("{t}/topology/physical_package_id"), "0\n")
                .file(&format!("{t}/cache/index3/level"), "3\n")
                .file(&format!("{t}/cache/index3/size"), "20480K\n");
            info += &format!(
                "processor\t: {c}\nvendor_id\t: GenuineIntel\ncpu family\t: 6\nmodel\t\t: 165\n\
                 model name\t: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz\n\n"
            );
        }
        fs.file("/proc/cpuinfo", &info)
    }

    /// Discovery's topology fails closed: a read error is never an offline CPU, and the CPUs
    /// must agree; CPUs positively offline or absent are left out
    #[test]
    fn discovery_fails_closed_topology() {
        if !cfg!(target_os = "linux") {
            assert_eq!(target_topology(&cpus()), None);
            return;
        }
        let sys = "/sys/devices/system/cpu";
        let i9 = Machine::of(10, 2, 20 << 20).target;
        assert_eq!(target_topology(&cpus()), i9);
        let pd = std::io::ErrorKind::PermissionDenied;
        let none: Vec<(&str, FakeFs)> = vec![
            (
                "a core id unreadable",
                cpus().fails(&format!("{sys}/cpu7/topology/core_id"), pd),
            ),
            (
                "a core id missing",
                cpus().without(&format!("{sys}/cpu7/topology/core_id")),
            ),
            (
                "a package unreadable",
                cpus().fails(&format!("{sys}/cpu3/topology/physical_package_id"), pd),
            ),
            (
                "an L3 unreadable",
                cpus().fails(&format!("{sys}/cpu12/cache/index3/size"), pd),
            ),
            (
                "an L3 of another size",
                cpus().file(&format!("{sys}/cpu12/cache/index3/size"), "16384K\n"),
            ),
            (
                "index3 not level 3",
                cpus().file(&format!("{sys}/cpu0/cache/index3/level"), "2\n"),
            ),
            (
                "online unreadable",
                cpus().fails(&format!("{sys}/online"), pd),
            ),
            (
                "present unreadable",
                cpus().without(&format!("{sys}/present")),
            ),
            ("status unreadable", cpus().fails("/proc/self/status", pd)),
            (
                "affinity unparsable",
                cpus().file("/proc/self/status", "Cpus_allowed_list:\t0-x\n"),
            ),
        ];
        for (what, fs) in &none {
            assert_eq!(target_topology(fs), None, "{what}");
        }
        // the CPU's identity is never read: whatever /proc/cpuinfo says, or if it is
        // unreadable, the same topology
        let same = [
            ("cpuinfo unreadable", cpus().fails("/proc/cpuinfo", pd)),
            ("a CPU of another model", {
                let fs = cpus();
                let info = fs.read("/proc/cpuinfo").unwrap().replacen(
                    "processor\t: 19\nvendor_id\t: GenuineIntel\ncpu family\t: 6\nmodel\t\t: 165",
                    "processor\t: 19\nvendor_id\t: GenuineIntel\ncpu family\t: 6\nmodel\t\t: 166",
                    1,
                );
                fs.file("/proc/cpuinfo", &info)
            }),
            ("a CPU with no cpuinfo record", {
                let fs = cpus();
                let info = fs.read("/proc/cpuinfo").unwrap().replacen(
                    "processor\t: 19\nvendor_id\t: GenuineIntel\ncpu family\t: 6\nmodel\t\t: 165\n\
                         model name\t: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz\n\n",
                    "",
                    1,
                );
                assert_ne!(info, fs.read("/proc/cpuinfo").unwrap());
                fs.file("/proc/cpuinfo", &info)
            }),
            ("a CPU of another name", {
                let fs = cpus();
                let info = fs.read("/proc/cpuinfo").unwrap().replacen(
                    "model\t\t: 165\nmodel name\t: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz\n\n",
                    "model\t\t: 165\nmodel name\t: Intel(R) Core(TM) i9-10900KF CPU @ 3.70GHz\n\n",
                    1,
                );
                assert_ne!(info, fs.read("/proc/cpuinfo").unwrap());
                fs.file("/proc/cpuinfo", &info)
            }),
            ("a CPU with no model name", {
                let fs = cpus();
                let info = fs.read("/proc/cpuinfo").unwrap().replacen(
                    "model name\t: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz\n",
                    "",
                    1,
                );
                assert_ne!(info, fs.read("/proc/cpuinfo").unwrap());
                fs.file("/proc/cpuinfo", &info)
            }),
        ];
        let read = target_topology(&cpus());
        assert!(read.is_some());
        for (what, fs) in &same {
            assert_eq!(target_topology(fs), read, "{what}");
        }
        // positively offline (sysfs's online list) and absent CPUs are left out, not errors:
        // the snapshot then is a smaller machine, not the target
        let offline = cpus().file(&format!("{sys}/online"), "0-18\n");
        let t = target_topology(&offline).unwrap();
        assert_eq!((t.logical, t.phys), (19, 10));
        let absent = cpus()
            .file("/proc/self/status", "Cpus_allowed_list:\t0-63\n")
            .fails(&format!("{sys}/cpu40/topology/core_id"), pd);
        assert_eq!(target_topology(&absent), i9, "CPUs allowed but not present");
        let masked = cpus().file("/proc/self/status", "Cpus_allowed_list:\t0-9\n");
        let t = target_topology(&masked).unwrap();
        assert_eq!((t.logical, t.phys), (10, 10));
    }

    /// The machine's topology (`machine_topology`) is the whole i9's whatever the affinity:
    /// pinned to CPUs 0-9, 0-7 or 0-5 (one a core), to 0-3 or to a core's two CPUs, or
    /// unpinned, it reads 10 cores and 20 CPUs, while the affinity's (`target_topology`)
    /// reads the CPUs allowed. It fails closed as the affinity's does, and leaves out CPUs
    /// sysfs lists offline or absent: SMT turned off (online 0-9) is 10 CPUs, not the i9
    #[test]
    fn discovery_reads_the_machine_whatever_the_mask() {
        if !cfg!(target_os = "linux") {
            assert_eq!(machine_topology(&cpus()), None);
            return;
        }
        let sys = "/sys/devices/system/cpu";
        let i9 = Machine::of(10, 2, 20 << 20).machine;
        assert!(i9.is_some());
        for (mask, logical, phys) in [
            ("0-19", 20, 10),
            ("0-9", 10, 10),
            ("0-7", 8, 8),
            ("0-5", 6, 6),
            ("0-3", 4, 4),
            ("0,10", 2, 1),
        ] {
            let fs = cpus().file(
                "/proc/self/status",
                &format!("Cpus_allowed_list:\t{mask}\n"),
            );
            assert_eq!(machine_topology(&fs), i9, "{mask}");
            let t = target_topology(&fs).unwrap();
            assert_eq!((t.logical, t.phys), (logical, phys), "{mask}");
        }
        // no affinity to read is no snapshot of it, but the machine is still read
        let no_status = cpus().without("/proc/self/status");
        assert_eq!(target_topology(&no_status), None);
        assert_eq!(machine_topology(&no_status), i9);
        // SMT off: online 0-9
        let nosmt = cpus().file(&format!("{sys}/online"), "0-9\n");
        let t = machine_topology(&nosmt).unwrap();
        assert_eq!((t.logical, t.phys), (10, 10));
        // absent CPUs are left out
        let absent = cpus().file(&format!("{sys}/present"), "0-18\n");
        assert_eq!(machine_topology(&absent).unwrap().logical, 19);
        // a failed read anywhere among them is None, masked or not
        let pd = std::io::ErrorKind::PermissionDenied;
        for fs in [
            cpus().fails(&format!("{sys}/cpu15/topology/core_id"), pd),
            cpus()
                .file("/proc/self/status", "Cpus_allowed_list:\t0-7\n")
                .fails(&format!("{sys}/cpu15/topology/core_id"), pd),
            cpus().file(&format!("{sys}/cpu12/cache/index3/size"), "16384K\n"),
            cpus().fails(&format!("{sys}/online"), pd),
            cpus().fails(&format!("{sys}/present"), pd),
        ] {
            assert_eq!(machine_topology(&fs), None);
        }
        // the CPU's identity is never read: cpuinfo unreadable is the same machine
        assert_eq!(machine_topology(&cpus().fails("/proc/cpuinfo", pd)), i9);
    }

    /// `fs`, recording every path read
    struct Recording<'a> {
        fs: &'a FakeFs,
        read: std::cell::RefCell<Vec<String>>,
    }

    impl Fs for Recording<'_> {
        fn read(&self, p: &str) -> std::io::Result<String> {
            self.read.borrow_mut().push(p.into());
            self.fs.read(p)
        }
        fn is_dir(&self, p: &str) -> bool {
            self.read.borrow_mut().push(p.into());
            self.fs.is_dir(p)
        }
    }

    /// `a`'s files and directories with `b`'s
    fn merged(mut a: FakeFs, b: FakeFs) -> FakeFs {
        a.files.extend(b.files);
        a.dirs.extend(b.dirs);
        a
    }

    /// The i9's files, with no quota (`hierarchy`) and the affinity `mask`
    fn i9_pinned(mask: &str) -> FakeFs {
        merged(cpus(), hierarchy()).file(
            "/proc/self/status",
            &format!("Cpus_allowed_list:\t{mask}\n"),
        )
    }

    /// The i9's files with another CPU's name in cpuinfo: a 4-CPU runner's part, say
    fn renamed() -> FakeFs {
        let fs = i9_pinned("0-3");
        let info = fs.read("/proc/cpuinfo").unwrap().replace(
            "i9-10900K CPU @ 3.70GHz",
            "Xeon(R) Platinum 8370C CPU @ 2.80GHz",
        );
        fs.file("/proc/cpuinfo", &info)
    }

    /// The machine read with its machine-wide facts cached (`Machine::read`, `FACTS`) is the
    /// machine read afresh, field by field, first time and again; and the cached dispatch
    /// (`trimmed_read`) decides as the predicates on the fresh read,
    /// at every budget, plan and kernel mix, on the i9 pinned and unpinned, under a quota,
    /// on another CPU, and where discovery fails
    #[test]
    fn the_cached_machine_is_the_machine_read_afresh() {
        let sys = "/sys/devices/system/cpu";
        let pd = std::io::ErrorKind::PermissionDenied;
        let fixtures: Vec<(&str, FakeFs)> = vec![
            ("i9 unpinned", i9_pinned("0-19")),
            ("i9 0-9", i9_pinned("0-9")),
            ("i9 0-7", i9_pinned("0-7")),
            ("i9 0-5", i9_pinned("0-5")),
            ("i9 0-3", i9_pinned("0-3")),
            ("i9 0,10", i9_pinned("0,10")),
            ("i9 no quota files", cpus()),
            (
                "i9 under a quota",
                i9_pinned("0-3").file("/sys/fs/cgroup/user.slice/cpu.max", "800000 100000\n"),
            ),
            (
                "i9 SMT off",
                i9_pinned("0-9").file(&format!("{sys}/online"), "0-9\n"),
            ),
            ("another CPU", renamed()),
            ("no cpuinfo", i9_pinned("0-3").fails("/proc/cpuinfo", pd)),
            (
                "an unreadable core",
                i9_pinned("0-3").fails(&format!("{sys}/cpu15/topology/core_id"), pd),
            ),
            ("nothing", FakeFs::default()),
        ];
        let kernels =
            [(false, false), (true, false), (false, true), (true, true)].map(|(avx2, clmul)| {
                Kernels {
                    avx2,
                    clmul,
                    ..Kernels::scalar()
                }
            });
        for (what, fs) in &fixtures {
            let fresh = Machine {
                phys: physical_cores_of(fs),
                l3: l3_of(fs),
                target: target_topology(fs),
                machine: machine_topology(fs),
                quota: cpu_quota(fs),
            };
            let cache = MachineCache::new();
            assert_eq!(Machine::read(fs, &cache), fresh, "{what}");
            assert_eq!(Machine::read(fs, &cache), fresh, "{what}, cached");
            for t in (1..=24).chain([32, 64]) {
                for plan in [Plan::Workers(t), plan_with(t, fresh.phys, fresh.l3)] {
                    for k in kernels {
                        for cache in [&cache, &MachineCache::new()] {
                            assert_eq!(
                                trimmed_read(t, plan, k, fs, cache),
                                trimmed(t, plan, k, &fresh),
                                "{what}: {t} threads, {plan:?}, {k:?}"
                            );
                        }
                    }
                }
            }
        }
        // (the equivalence is not vacuous: on the i9 the cells and the service core hold)
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            let both = Kernels {
                avx2: true,
                clmul: true,
                ..Kernels::scalar()
            };
            let c = MachineCache::new();
            let at = |mask: &str, t: usize| {
                trimmed_read(t, Plan::Workers(t), both, &i9_pinned(mask), &c)
            };
            assert_eq!(at("0-3", 4), Some((TRIMMED_AT_FOUR, true)));
            assert_eq!(at("0-7", 8), Some((TRIMMED_AT_EIGHT, true)));
            // (unpinned at 10: 6 lazy workers, the 0.5.35 §5c sweep; from 11, 8 but for 12's 7;
            // pinned 0-9: 6)
            assert_eq!(at("0-19", 10), Some((SHARED_AT_CORES_WORKERS, true)));
            assert_eq!(at("0-9", 10), Some((TRIMMED_WORKERS, true)));
            // (unpinned at 4: no cell; the untrimmed default's own lazy workers)
            assert_eq!(at("0-19", 4), None);
            // (another CPU's name changes nothing: identity is never read)
            assert_eq!(
                trimmed_read(4, Plan::Workers(4), both, &renamed(), &c),
                Some((TRIMMED_AT_FOUR, true))
            );
        }
    }

    /// Off every cell, the cached dispatch reads neither the affinity
    /// (`/proc/self/status`) nor the quota (cgroup files), nor anything else; nor without the
    /// kernels. At a cell it reads both on every call, as they can change; the affinity's
    /// sysfs topology only when the affinity has changed (`MachineCache::target`), the
    /// machine's once a process. `/proc/cpuinfo` is never read.
    #[test]
    fn off_the_cells_the_affinity_and_quota_are_not_read() {
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let other = renamed();
        let fs = Recording {
            fs: &other,
            read: Default::default(),
        };
        let cache = MachineCache::new();
        let decide = |fs: &dyn Fs| {
            for t in [1, 2, 3, 5] {
                assert_eq!(trimmed_read(t, Plan::Workers(t), both, fs, &cache), None);
            }
            // (a worker a core from ten may be a shared affinity's cell: that is read)
            for (t, plan) in [
                (12, PIPELINED_PLAN),
                (20, Plan::Teams { teams: 4, k: 2 }),
                (12, Plan::Workers(9)),
                (20, Plan::Workers(8)),
            ] {
                assert_eq!(trimmed_read(t, plan, both, fs, &cache), None);
            }
        };
        decide(&fs);
        assert_eq!(fs.read.take(), Vec::<String>::new(), "the first decoders");
        decide(&fs);
        assert_eq!(fs.read.take(), Vec::<String>::new(), "every later decoder");
        // without the kernels, nothing is read at all, even at a cell's count
        let fresh = MachineCache::new();
        for t in [4, 6, 8, 10] {
            let k = Kernels {
                avx2: false,
                clmul: true,
                ..Kernels::scalar()
            };
            assert_eq!(trimmed_read(t, Plan::Workers(t), k, &fs, &fresh), None);
        }
        assert_eq!(fs.read.take(), Vec::<String>::new(), "scalar kernels");
        // at a cell, the affinity and the quota are read on every call; the affinity's CPUs
        // only once while it is unchanged; never cpuinfo
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            let pinned = i9_pinned("0-3");
            let fs = Recording {
                fs: &pinned,
                read: Default::default(),
            };
            let cache = MachineCache::new();
            for round in 0..2 {
                assert!(trimmed_read(4, Plan::Workers(4), both, &fs, &cache).is_some());
                let read = fs.read.take();
                for p in ["/proc/self/status", "/proc/self/cgroup"] {
                    assert!(read.iter().any(|r| r == p), "{p} read at a cell");
                }
                assert!(!read.iter().any(|r| r == "/proc/cpuinfo"), "{read:?}");
                let topology = read.iter().any(|r| r.ends_with("cpu2/topology/core_id"));
                // (the plan policy's own core count reads it each time, as before)
                let _ = (round, topology);
            }
        }
    }

    /// `StreamDecoder::new`'s own dispatch on the target machine (`with_machine`): lazy
    /// workers at 10 threads (the service core is no longer the default there), the plan at
    /// every other budget, on the scalar kernels, off the target, and with a plan forced
    #[test]
    fn the_service_default() {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let both = Kernels {
            avx2: true,
            clmul: true,
            ..Kernels::scalar()
        };
        let i9 = Machine::of(10, 2, 20 << 20);
        let build = |m: &Machine, t: usize, slots: usize, k: Kernels| {
            let (dec, b) =
                observe_builds(|| with_machine(m.clone(), || StreamDecoder::new(t, slots, k)));
            assert_eq!(b.len(), 1);
            assert_eq!(
                (b[0].service, b[0].window),
                (dec.is_service(), dec.window())
            );
            dec
        };
        // the target at 10 threads: lazy workers of a block each, which beat the service
        // core there (#145, LOG 6905312941); the service core is no longer the default.
        // Six of them unpinned, the window scaled to them (`shared_workers_at(10, 10)`: the
        // 0.5.35 §5c sweep; eight from journal §76, seven before, #515, REVIEW 6943617731)
        let dec = build(&i9, 10, 40, both);
        assert!(!dec.is_service() && !dec.is_pipelined() && dec.is_lazy());
        assert_eq!((dec.threads(), dec.window()), (6, 24));
        // every other budget: what the plan policy says on this machine, as before
        for t in [1, 4, 8, 9, 11, 12, 16, 20] {
            let dec = build(&i9, t, 4 * t, both);
            let (plan, window) = plan_tests::planned_as_new(t, 4 * t, both, &i9);
            assert!(!dec.is_service(), "{t}");
            assert_eq!(dec.threads(), plan.threads(), "{t}");
            assert_eq!(dec.is_pipelined(), plan == PIPELINED_PLAN, "{t}");
            assert_eq!(dec.window(), window as u64, "{t}");
        }
        // past its cores, the trim (#481, then #514, then journal §76): eight lazy workers
        // unpinned, seven at exactly 12 (the 0.5.37 §5c sweep), the window scaled to them
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            for (t, n, w) in [(12, 7, 28), (16, 8, 32), (20, 8, 32)] {
                let dec = build(&i9, t, 4 * t, both);
                assert_eq!((dec.threads(), dec.window()), (n, w), "{t}");
                assert!(dec.is_lazy(), "{t}");
            }
        }
        // 10 threads on the scalar kernels, or off the target: workers too (10 cores)
        let dec = build(&i9, 10, 40, Kernels::scalar());
        assert!(!dec.is_service() && !dec.is_pipelined() && dec.threads() == 10);
        let mut nine = Machine::of(9, 2, 20 << 20);
        nine.l3 = Some(20 << 20);
        let dec = build(&nine, 10, 40, both);
        assert!(!dec.is_service() && !dec.is_pipelined() && dec.threads() == 9);
        let small = Machine {
            phys: Some(4),
            target: None,
            machine: None,
            ..i9.clone()
        };
        let dec = build(&small, 10, 40, both);
        assert!(!dec.is_service() && !dec.is_pipelined() && dec.threads() == 10);
        // a forced plan wins, on the target too
        for plan in [
            PIPELINED_PLAN,
            Plan::Workers(10),
            Plan::Teams { teams: 4, k: 2 },
        ] {
            let dec = with_plan(plan, || build(&i9, 10, 40, both));
            assert!(!dec.is_service(), "{plan:?}");
            assert_eq!(dec.threads(), plan.threads(), "{plan:?}");
        }
        // and it decodes: four streams
        let dec = build(&i9, 10, 40, both);
        dec.write(service_tests::Z.to_vec()).unwrap();
        dec.close();
        let mut out = Vec::new();
        let mut buf = [0u8; 64];
        loop {
            match dec.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) => panic!("{e}"),
            }
        }
        assert_eq!(out, service_tests::want());
        dec.join();
        assert_eq!(dec.service_counts(), None);
    }

    /// On the machine the tests run on, as discovery reads it now (no `with_machine`), the
    /// public dispatch builds the general rule's decoder at every budget: `Plan::for_threads`'s
    /// plan or its cell (`trimmed_workers`), pipelined exactly at `PIPELINED_PLAN`, its threads
    /// and its window (`window`), never the service core, through `StreamDecoder::new`,
    /// `BzReader::parallel` and `decode_parallel` (which builds no stream decoder where the
    /// direct route takes the whole output, `whole_output_workers`). The facts read are
    /// printed, so each runner's log records them.
    #[test]
    fn here_builds_the_general_plan() {
        let here = Machine::here();
        let k = Kernels::detect();
        eprintln!("here: kernels {k:?}, machine {here:?}");
        let budgets: Vec<usize> = (1..=24).chain([32, 48, 64]).collect();
        for &t in &budgets {
            let slots = SLOTS_PER_THREAD * t;
            let (plan, window) = plan_tests::planned_as_new(t, slots, k, &here);
            let want = (false, plan == PIPELINED_PLAN, plan.threads());
            let (dec, b) = observe_builds(|| StreamDecoder::new(t, slots, k));
            assert_eq!(b.len(), 1, "{t}");
            let got = (b[0].service, b[0].pipelined, b[0].threads);
            assert_eq!(got, want, "StreamDecoder::new at {t} threads: {plan:?}");
            assert_eq!(b[0].window, window as u64, "{t}: the window");
            assert!(dec.service_counts().is_none());
            dec.close();
            let (out, b) = observe_builds(|| {
                let mut r = crate::BzReader::parallel(service_tests::Z, t);
                let mut out = Vec::new();
                std::io::Read::read_to_end(&mut r, &mut out).unwrap();
                out
            });
            assert_eq!(out, service_tests::want(), "BzReader::parallel at {t}");
            if !(b.is_empty() && composed_workers(t, k, &here).is_some()) {
                assert_eq!(b.len(), 1, "{t}");
                let got = (b[0].service, b[0].pipelined, b[0].threads);
                assert_eq!(got, want, "BzReader::parallel at {t} threads: {plan:?}");
                assert_eq!(b[0].window, window as u64, "{t}: the window");
            }
            let (out, b) = observe_builds(|| crate::decode_parallel(service_tests::Z, t).unwrap());
            assert_eq!(out, service_tests::want(), "decode_parallel at {t}");
            if b.is_empty() && whole_output_workers(t, k, &here).is_some() {
                continue;
            }
            assert_eq!(b.len(), 1, "{t}");
            let got = (b[0].service, b[0].pipelined, b[0].threads);
            assert_eq!(got, want, "decode_parallel at {t} threads: {plan:?}");
        }
        // the plan itself is master's: the policy over the plan policy's two facts alone,
        // read as master reads them
        for &t in &budgets {
            assert_eq!(
                Plan::for_threads(t),
                plan_with(t, physical_cores(), l3_bytes()),
                "{t}"
            );
        }
    }

    /// Whatever this machine is, the plan is one of the two shapes and never more threads
    /// than asked
    #[test]
    fn the_policy_here() {
        if cfg!(target_os = "linux") {
            let p = physical_cores().expect("Linux's topology");
            let logical = std::thread::available_parallelism().unwrap().get();
            assert!(p >= 1 && p <= logical, "{p} cores of {logical} CPUs");
        }
        for t in [1, 2, 4, 6, 8, 64] {
            let p = Plan::for_threads(t);
            assert!(p.threads() <= t.max(1), "{t}: {p:?}");
        }
    }
}
