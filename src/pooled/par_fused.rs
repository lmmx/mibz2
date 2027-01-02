//! Parallel-scan + L1-tiled fused `spell_settle` + recycled-buffer pool (`10t_par_fused`,
//! feature `par-fused`, investigation `decoder-composition--par-fused-10t`, cost planner rank 1
//! `#3759`).
//!
//! Composes:
//! 1. **Parallel magic scan across all `threads` cores** (including the calling thread as stripe
//!    0), reusing `pooled::find_blocks` with `MAX_BLOCKS` dense-magic bounding every 64 KiB;
//! 2. **Parallel Huffman scan + decode across all `threads` cores** (`threads - 1` background
//!    threads plus the calling thread cooperatively assisting whenever the ordered frontier block
//!    is still in flight);
//! 3. **L1-tiled fused `spell_settle`** (`decode_owned` with `OpenCells::invert_and_unrle_runs`,
//!    avoiding separate RLE1 and CRC passes over cold buffers), after the lazy per-thread joined
//!    front end (`joined::Front`) on `cores >= JOINED_FROM_CORES`, sharing `Scratch::settled`
//!    (`ranks`/`queues` with in-place word-tape reuse) to avoid per-thread buffer duplication;
//! 4. **Frontier-split L3-bounded admission and `POOLED_FROM`-guarded shared LIFO recycled output
//!    buffers**: keeps unread output inside a physical-L3-derived hot budget (`hot_cap`) while the
//!    frontier block is ready and the caller is consuming (with a bounded `trickle` active-worker
//!    floor up to `hol_cap` so post-HOL drain never idles all workers), expands to `hol_cap`
//!    within `stock_window` during head-of-line stalls without exceeding stock peak RSS, and lets
//!    bursts of tiny blocks look ahead up to `MIN_BLOCK_WINDOW` while below `hot_cap`;
//! 5. **Fused ordered handover and targeted condition-variable wakeups** (`try_take` recycles the
//!    previous output buffer and takes the next in one lock acquisition; `PoolRead::read` recycles
//!    drained blocks before returning to the caller; `front_cv` wakes only when the awaited
//!    frontier block lands; `work_cv` wakes only when `can_claim` is open).
//!
//! Every delivered block is verified along the exact stream/block/CRC chain before delivery. On
//! any refusal (false magic on the chain, gap, error, level mismatch, trailing bytes, dense magic
//! cap, or panic), workers halt cleanly and production `StreamDecoder` finishes from the exact
//! delivered byte offset, preserving byte-exact output and identical `Error { kind, block, bit }`
//! without allocating a whole-file contiguous buffer.
#![forbid(unsafe_code)]

use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use crate::bits::Bits;
use crate::block::{self, CompactItem, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC};
use crate::bwt::OpenCells;
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
use crate::joined::{self, Front, Job};
use crate::parallel::{l3_bytes_here, StreamDecoder, SLOTS_PER_THREAD};
use crate::pooled::{find_blocks, header_level, last_probe, read48};
use crate::{decode_owned, Error, ErrorKind, Kernels, Scratch};

/// Blocks workers may run ahead of the delivering chain frontier, per participating core.
const WINDOW_PER_CORE: usize = 4;
/// Minimum block-count window so bursts of tiny (< 1 KiB) blocks never throttle workers before
/// the L3 byte budget is reached.
const MIN_BLOCK_WINDOW: usize = 64;
/// Bound speculative candidate metadata even on adversarial dense false magics (~512 KiB).
const MAX_BLOCKS: usize = 65_536;
/// Minimum row/byte size eligible for shared LIFO output buffer recycling (matches
/// `parallel::POOLED_FROM` so tiny runt blocks never truncate hot ~900 KiB buffers).
const POOLED_FROM: usize = 64 << 10;
/// Maximum capacity retained in the recycled buffer pool (prevents run-heavy 46 MB blocks from
/// staying resident in `free`).
const MAX_POOLED_CAP: usize = 4 << 20;
/// Upper bound on unread decoded bytes waiting in `results` (prevents OOM on high-expansion run
/// bombs even during head-of-line stalls).
const READY_BYTE_CAP: usize = 32 << 20;
/// Fallback L3 estimate when sysfs cache size is unavailable.
const DEFAULT_L3_BYTES: usize = 16 << 20;
/// Clamped bounds for the front-ready hot output budget (`40%` of physical L3: 8 MiB on 20 MiB
/// desktop L3, scaling proportionally down on smaller caches).
const MIN_HOT_CAP: usize = 4 << 20;
const MAX_HOT_CAP: usize = 8 << 20;
/// Minimum participating cores (calling thread included) on which blocks are read with the lazy
/// joined front end (`>= 3`: preserves `#4258`'s `3..=4` low-worker behaviour and extends it to
/// high concurrency alongside L3-bounded frontier admission).
const JOINED_FROM_CORES: usize = 3;
/// Longest input whose magics the calling thread finds alone when the joined front end is enabled:
/// starting a parallel scan pool on small inputs costs more than it saves.
const SCANNED_ALONE: usize = 4 << 20;

/// Diagnostic counters from one `par_fused` decode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub blocks_delivered: u64,
    pub main_decoded: u64,
    pub worker_decoded: u64,
    pub pool_hits: u64,
    pub pool_misses: u64,
    pub small_blocks: u64,
    pub fallback: bool,
}

/// A decoded candidate ready for ordered chain verification and delivery.
struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
}

/// Per-thread reusable decode scratch (zero cross-thread sharing).
#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
    /// The joined front end, where this pool uses it
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    joined: Lazy,
    /// Consecutive full-size blocks declined by `invert_joined` on this thread; after two
    /// consecutive declines, skip `invert_joined` (while keeping `read_joined`'s fast Huffman
    /// lane) for 14 blocks before probing again (matching `queue_ranks`'s `PAUSE = 2,
    /// RESUME = 16` cadence) so non-run streams avoid redundant rank-front probes and fallback
    /// `queue_ranks` retries.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    joined_declines: u8,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    joined_skip: u8,
}

/// A thread's joined front end, built at the first block that is for it: its tables cost a small
/// input more than they save
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[derive(Default)]
enum Lazy {
    #[default]
    Off,
    Wanted(Kernels),
    Built(Box<Joined>),
}

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
impl Lazy {
    fn build(&mut self) -> Option<&mut Joined> {
        if let Lazy::Wanted(k) = *self {
            *self = Front::new(k).map_or(Lazy::Off, |front| {
                Lazy::Built(Box::new(Joined {
                    front,
                    #[cfg(not(feature = "settled-ranks"))]
                    ranks: Default::default(),
                    #[cfg(not(feature = "settled-ranks"))]
                    queues: Vec::new(),
                    #[cfg(not(feature = "settled-ranks"))]
                    words: Vec::new(),
                }))
            });
        }
        self.built()
    }

    fn built(&mut self) -> Option<&mut Joined> {
        match self {
            Lazy::Built(j) => Some(j),
            _ => None,
        }
    }
}

/// `joined::Front`, which reads a block's Huffman codes and queues its retained ranks as it
/// goes. Under `settled-ranks` (default), shares `Scratch::settled`'s `ranks` and `queues` and
/// reuses `queues`'s unused tail for the word tape via `invert_ranks` — zero duplicate 1.4 MiB
/// queue buffer and zero separate 512 KiB word tape per thread.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
struct Joined {
    front: Front,
    #[cfg(not(feature = "settled-ranks"))]
    ranks: crate::runs::ranks::Ranks,
    #[cfg(not(feature = "settled-ranks"))]
    queues: Vec<u8>,
    #[cfg(not(feature = "settled-ranks"))]
    words: Vec<u8>,
}

impl Decoder {
    /// A thread's scratch; `join` where its pool is small enough for the joined front end
    fn new(join: bool, k: Kernels) -> Self {
        #[cfg(not(all(feature = "front-ranks", target_arch = "x86_64")))]
        let _ = (join, k);
        Decoder {
            #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
            joined: if join && Front::able(k) {
                Lazy::Wanted(k)
            } else {
                Lazy::Off
            },
            ..Decoder::default()
        }
    }

    /// The block at `bit`, read by the joined front end. `None`, with every buffer kept, where
    /// it is not for it or not sound before `until`: the shipped reader then decides.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    fn read_joined(
        &mut self,
        data: &[u8],
        bit: u64,
        until: u64,
        level: u32,
    ) -> Option<(block::CompactSymbols, u64)> {
        if until.saturating_sub(bit) < joined::FULL || joined::all_bytes(data, bit) {
            return None;
        }
        let j = self.joined.build()?;
        let job = Job {
            data,
            bit,
            until,
            level,
        };
        #[cfg(feature = "settled-ranks")]
        let to = {
            let q = self.scratch.settled.get_or_insert_with(Box::default);
            joined::Place {
                queues: &mut q.queues,
                ranks: &mut q.ranks,
            }
        };
        #[cfg(not(feature = "settled-ranks"))]
        let to = joined::Place {
            queues: &mut j.queues,
            ranks: &mut j.ranks,
        };
        match j.front.read(job, mem::take(&mut self.syms), to) {
            Ok(read) => Some(read),
            Err(syms) => {
                // (`until` may be a false magic's, inside the block)
                self.syms = syms;
                None
            }
        }
    }

    /// Invert the block that `read_joined` read from the ranks it queued. `None`, with the block
    /// as it was, where the rank route declines it; `Some(None)` where its checksum fails.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    fn invert_joined(
        &mut self,
        b: &mut block::CompactSymbols,
        k: Kernels,
        take_buf: &mut dyn FnMut(usize) -> Vec<u8>,
    ) -> Option<Option<Vec<u8>>> {
        let j = self.joined.built()?;
        if b.max_len < 65_536 || !crate::runs::takes_runs_compact(b) {
            return None;
        }
        #[cfg(feature = "settled-ranks")]
        let (mut out, settled) = {
            use crate::bwt::InverseBwt;
            let q = self.scratch.settled.get_or_insert_with(Box::default);
            let n = j.front.front(b, &mut q.ranks, &mut q.queues, k)?;
            if n < 65_536 || b.orig_ptr as usize >= n {
                return None;
            }
            let (syms, rle_runs) = (&mut self.syms, &mut self.scratch.rle_runs);
            self.scratch.inverse.invert_ranks(
                &q.ranks,
                &mut q.queues,
                rle_runs,
                k,
                true,
                &mut |rows| {
                    // (asked only once the table stands, and nothing after that declines)
                    *syms = mem::take(&mut b.syms);
                    take_buf(rows)
                },
            )?
        };
        #[cfg(not(feature = "settled-ranks"))]
        let (mut out, settled) = {
            let n = j.front.front(b, &mut j.ranks, &mut j.queues, k)?;
            if n < 65_536 || b.orig_ptr as usize >= n {
                return None;
            }
            if j.words.is_empty() {
                j.words = vec![0; crate::placed::contiguous::WORDS];
            }
            let (syms, rle_runs) = (&mut self.syms, &mut self.scratch.rle_runs);
            self.scratch.inverse.invert_ranks_with_words(
                &j.ranks,
                &j.queues,
                &mut j.words,
                rle_runs,
                k,
                true,
                &mut |rows| {
                    // (asked only once the table stands, and nothing after that declines)
                    *syms = mem::take(&mut b.syms);
                    take_buf(rows)
                },
            )?
        };
        let crc = match settled {
            Some(crc) => Ok(crc),
            None => crate::rle::unrle_in_place(
                &mut out,
                &mut self.scratch.rle_runs,
                &mut self.scratch.ll,
                k,
            ),
        };
        Some((crc.ok() == Some(b.crc)).then_some(out))
    }
}

/// Parallel stride-4 magic scan across `cores` threads (including the calling thread as stripe 0),
/// checking `MAX_BLOCKS` every 64 KiB so hostile dense magics refuse before large allocations.
pub(crate) fn candidates(data: &[u8], cores: usize) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    if last == 0 {
        return Some(Vec::new());
    }
    let cores = cores.max(1);
    let width = last.div_ceil(cores).div_ceil(4).max(1) * 4;
    let active = last.div_ceil(width).clamp(1, cores);
    let scan_stripe = |i: usize| -> Option<Vec<u64>> {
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
    if active == 1 {
        return scan_stripe(0);
    }
    std::thread::scope(|scope| {
        let mut parts = Vec::with_capacity(active - 1);
        for i in 1..active {
            parts.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || scan_stripe(i))
                    .ok()?,
            );
        }
        let mut bits = scan_stripe(0)?;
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

/// Match `stream::Scanner`'s 64 MiB compressed-block limit even on padded Huffman tables.
#[inline]
fn item_window(data: &[u8], bit: u64) -> &[u8] {
    let until = ((bit / 8) as usize).saturating_add(64 << 20);
    &data[..until.min(data.len())]
}

/// Decode one candidate block with `OpenCells` L1-tiled fused `spell_settle` into a recycled
/// output buffer (`take_buf`). Returns `None` on any decode error, overrun, or caught panic.
fn decode_candidate(
    data: &[u8],
    (bit, until): (u64, u64),
    level: u32,
    k: Kernels,
    dec: &mut Decoder,
    mut take_buf: impl FnMut(usize) -> Vec<u8>,
) -> Option<Done> {
    #[cfg(not(all(feature = "front-ranks", target_arch = "x86_64")))]
    let _ = until;
    let res = catch_unwind(AssertUnwindSafe(|| {
        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        if let Some((mut b, end)) = dec.read_joined(item_window(data, bit), bit, until, level) {
            let crc = b.crc;
            let try_ranks = if dec.joined_skip > 0 {
                dec.joined_skip -= 1;
                false
            } else {
                true
            };
            let bytes = if try_ranks {
                match dec.invert_joined(&mut b, k, &mut take_buf) {
                    Some(bytes) => {
                        dec.joined_declines = 0;
                        #[cfg(feature = "settled-ranks")]
                        if let Some(q) = dec.scratch.settled.as_mut() {
                            q.refused = 0;
                        }
                        bytes
                    }
                    None => {
                        if b.max_len >= 65_536 {
                            dec.joined_declines = dec.joined_declines.saturating_add(1);
                            if dec.joined_declines >= 2 {
                                dec.joined_skip = 14;
                            }
                            #[cfg(feature = "settled-ranks")]
                            if let Some(q) = dec.scratch.settled.as_mut() {
                                q.refused = q.refused.saturating_add(1);
                            }
                        }
                        let bytes = crate::decode_owned_without_ranks(
                            &mut b,
                            k,
                            &mut dec.scratch,
                            |n, s| {
                                dec.syms = s;
                                take_buf(n)
                            },
                        );
                        bytes.ok()
                    }
                }
            } else {
                let bytes =
                    crate::decode_owned_without_ranks(&mut b, k, &mut dec.scratch, |n, s| {
                        dec.syms = s;
                        take_buf(n)
                    });
                bytes.ok()
            };
            if dec.syms.bytes.capacity() == 0 {
                dec.syms = mem::take(&mut b.syms);
            }
            return bytes.map(|bytes| Done {
                end,
                level,
                bytes,
                crc,
            });
        }
        let mut br = Bits::at(item_window(data, bit), bit);
        let item = block::read_item_compact_with_scratch(
            &mut br,
            level,
            mem::take(&mut dec.syms),
            &mut dec.scan,
        );
        if br.overran() {
            if let Ok((CompactItem::Block(b), _)) = item {
                dec.syms = b.syms;
            } else if let Ok((CompactItem::End(_), Some(s))) | Err((_, s)) = item {
                dec.syms = s;
            }
            return None;
        }
        let end = br.bit_pos();
        let mut b = match item {
            Ok((CompactItem::Block(b), _)) => b,
            Ok((CompactItem::End(_), s)) => {
                if let Some(s) = s {
                    dec.syms = s;
                }
                return None;
            }
            Err((_, s)) => {
                dec.syms = s;
                return None;
            }
        };
        let crc = b.crc;
        let bytes = decode_owned(&mut b, k, &mut dec.scratch, |n, s| {
            dec.syms = s;
            take_buf(n)
        });
        if dec.syms.bytes.capacity() == 0 {
            dec.syms = mem::take(&mut b.syms);
        }
        bytes.ok().map(|bytes| Done {
            end,
            level,
            bytes,
            crc,
        })
    }));
    res.unwrap_or_else(|_| {
        dec.scratch = Scratch::default();
        dec.scan = ScanScratch::default();
        dec.syms = SymBuf::default();
        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        {
            dec.joined = Lazy::Off;
        }
        None
    })
}

struct State {
    /// Next candidate index not yet claimed by any thread.
    next: usize,
    /// Ordered chain frontier: every candidate `< base` has been delivered or skipped.
    base: usize,
    /// Per-candidate published result (`None` = not yet finished, `Some(None)` = failed).
    results: Vec<Option<Option<Done>>>,
    /// Sum of `bytes.len()` currently held in `results`.
    ready_bytes: usize,
    /// Number of background workers currently decoding a claimed candidate.
    in_flight: usize,
    /// Shared LIFO pool of hot recycled output buffers (`len >= POOLED_FROM`, `cap <= MAX_POOLED_CAP`).
    free: Vec<Vec<u8>>,
    /// Candidate index the calling thread is blocked waiting for on `front_cv`, if any.
    wait_for: Option<usize>,
    /// True while the calling thread is cooperatively decoding a non-frontier candidate.
    caller_decoding: bool,
    /// Number of background workers currently parked on `work_cv`.
    workers_waiting: usize,
    stats: Stats,
}

struct Pool<D> {
    data: D,
    cands: Vec<u64>,
    levels: Vec<u32>,
    /// Whether this pool's threads read blocks with the lazy joined front end.
    join: bool,
    /// Block-count cap for full-size blocks (`4 * cores`, matching stock RSS bounds).
    stock_window: usize,
    /// Extended block-count cap when `ready_bytes < hot_cap` (bursts of tiny blocks).
    window: usize,
    /// Front-ready L3-warm unread output budget (`40%` of physical L3, clamped 4–8 MiB).
    hot_cap: usize,
    /// Head-of-line unread output budget (`3 * hot_cap`, capped at `READY_BYTE_CAP`).
    hol_cap: usize,
    /// Minimum active background workers permitted to continue during post-HOL drain
    /// (`hot_cap <= ready_bytes < hol_cap`) so occupancy never crashes to zero.
    trickle: usize,
    free_cap: usize,
    stop: AtomicBool,
    state: Mutex<State>,
    /// Woken specifically when `results[wait_for]` lands or `stop` is set.
    front_cv: Condvar,
    /// Woken only when `workers_waiting > 0` and `can_claim` is open or `stop` is set.
    work_cv: Condvar,
}

impl<D: AsRef<[u8]>> Pool<D> {
    fn new(data: D, cores: usize, extra: &[u64]) -> Option<Self> {
        let cores = cores.max(1);
        let bytes = data.as_ref();
        let join = cores >= JOINED_FROM_CORES;
        let scan = if join && bytes.len() < SCANNED_ALONE {
            1
        } else {
            cores
        };
        let mut cands = candidates(bytes, scan)?;
        if !extra.is_empty() {
            cands.extend_from_slice(extra);
            cands.sort_unstable();
            cands.dedup();
            if cands.len() > MAX_BLOCKS {
                return None;
            }
        }
        let mut last = None;
        let levels: Vec<u32> = cands
            .iter()
            .map(|&c| {
                if let Some(l) = header_level(bytes, c) {
                    last = Some(l);
                }
                last.unwrap_or(9)
            })
            .collect();
        let n = cands.len();
        let l3 = l3_bytes_here().unwrap_or(DEFAULT_L3_BYTES as u64) as usize;
        let hot_cap = (l3 * 2 / 5).clamp(MIN_HOT_CAP, MAX_HOT_CAP);
        let hol_cap = (hot_cap * 3).min(READY_BYTE_CAP);
        let stock_window = (WINDOW_PER_CORE * cores).max(4);
        let window = stock_window.max(MIN_BLOCK_WINDOW);
        let trickle = (cores / 2).max(1);
        let free_cap = stock_window;
        Some(Pool {
            data,
            cands,
            levels,
            join,
            stock_window,
            window,
            hot_cap,
            hol_cap,
            trickle,
            free_cap,
            stop: AtomicBool::new(false),
            state: Mutex::new(State {
                next: 0,
                base: 0,
                results: (0..n).map(|_| None).collect(),
                ready_bytes: 0,
                in_flight: 0,
                free: Vec::with_capacity(free_cap),
                wait_for: None,
                caller_decoding: false,
                workers_waiting: 0,
                stats: Stats::default(),
            }),
            front_cv: Condvar::new(),
            work_cv: Condvar::new(),
        })
    }

    #[inline]
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Candidate `i`'s first bit, and the next one's or the input's end
    fn span(&self, i: usize, data: &[u8]) -> (u64, u64) {
        let end = data.len() as u64 * 8;
        (self.cands[i], self.cands.get(i + 1).map_or(end, |&c| c))
    }

    #[inline]
    fn can_claim(&self, st: &State) -> bool {
        if st.next >= self.cands.len() {
            return false;
        }
        let ahead = st.next.saturating_sub(st.base);
        if ahead == 0 {
            return true;
        }
        // Frontier-split L3 admission: keep unread output within `hot_cap` while the frontier
        // block is ready and the caller is consuming, keeping a bounded trickle (`trickle`)
        // active during post-HOL drain up to `hol_cap` so workers never drop to zero occupancy;
        // expand to `hol_cap` (bounded by `stock_window` on full-size blocks) during HOL stalls
        // so workers clear stalls without exceeding stock peak RSS.
        let front_ready =
            !st.caller_decoding && st.base < self.cands.len() && st.results[st.base].is_some();
        if front_ready {
            if st.ready_bytes < self.hot_cap {
                ahead < self.window
            } else {
                st.in_flight < self.trickle
                    && ahead < self.stock_window
                    && st.ready_bytes < self.hol_cap
            }
        } else if st.ready_bytes < self.hot_cap {
            ahead < self.window
        } else {
            ahead < self.stock_window && st.ready_bytes < self.hol_cap
        }
    }

    /// Background worker: claim the next eligible candidate, sleeping on `work_cv` if throttled.
    fn claim_work_blocking(&self) -> Option<usize> {
        let mut st = self.lock();
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            if st.next < st.base {
                st.next = st.base;
            }
            if st.next >= self.cands.len() {
                return None;
            }
            if self.can_claim(&st) {
                let i = st.next;
                st.next += 1;
                st.in_flight += 1;
                return Some(i);
            }
            st.workers_waiting += 1;
            st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.workers_waiting -= 1;
        }
    }

    /// Calling thread: claim one candidate without blocking if any is eligible.
    fn try_claim_work(&self) -> Option<usize> {
        if self.stop.load(Ordering::Acquire) {
            return None;
        }
        let mut st = self.lock();
        if st.next < st.base {
            st.next = st.base;
        }
        if self.can_claim(&st) {
            let i = st.next;
            st.next += 1;
            st.caller_decoding = true;
            Some(i)
        } else {
            None
        }
    }

    /// Take an output buffer once the block's row count `n` is known.
    /// Small blocks (`n < POOLED_FROM`) use a fresh unpooled `Vec` so hot ~900 KiB buffers in
    /// `free` never get truncated down to a small length.
    fn take_buf(&self, n: usize) -> Vec<u8> {
        if n < POOLED_FROM {
            self.lock().stats.small_blocks += 1;
            return Vec::new();
        }
        let mut st = self.lock();
        match st.free.pop() {
            Some(mut v) => {
                st.stats.pool_hits += 1;
                drop(st);
                let want = n + 16;
                if v.capacity() < want {
                    v.reserve((n + n / 16 + 64).saturating_sub(v.len()));
                }
                v
            }
            None => {
                st.stats.pool_misses += 1;
                drop(st);
                Vec::with_capacity(n + n / 16 + 64)
            }
        }
    }

    #[inline]
    fn recycle_locked(&self, st: &mut State, v: Vec<u8>) -> Option<Vec<u8>> {
        if v.len() >= POOLED_FROM
            && v.capacity() >= POOLED_FROM
            && v.capacity() <= MAX_POOLED_CAP
            && st.free.len() < self.free_cap
        {
            st.free.push(v);
            None
        } else {
            Some(v)
        }
    }

    fn recycle(&self, v: Vec<u8>) {
        if v.len() < POOLED_FROM || v.capacity() < POOLED_FROM || v.capacity() > MAX_POOLED_CAP {
            return;
        }
        let mut st = self.lock();
        let drop_buf = self.recycle_locked(&mut st, v);
        drop(st);
        drop(drop_buf);
    }

    /// Publish candidate `i`'s result, waking `front_cv` only if the calling thread waits on `i`.
    fn publish(&self, i: usize, res: Option<Done>, from_main: bool) {
        let mut st = self.lock();
        if from_main {
            st.stats.main_decoded += 1;
            st.caller_decoding = false;
        } else {
            st.stats.worker_decoded += 1;
            st.in_flight = st.in_flight.saturating_sub(1);
        }
        let mut drop_buf = None;
        let wake_front = if i >= st.base {
            if let Some(ref d) = res {
                st.ready_bytes = st.ready_bytes.saturating_add(d.bytes.len());
            }
            st.results[i] = Some(res);
            st.wait_for == Some(i)
        } else {
            if let Some(d) = res {
                drop_buf = self.recycle_locked(&mut st, d.bytes);
            }
            false
        };
        let wake_worker = !from_main && st.workers_waiting > 0 && self.can_claim(&st);
        drop(st);
        drop(drop_buf);
        if wake_front {
            self.front_cv.notify_one();
        }
        if wake_worker {
            self.work_cv.notify_one();
        }
    }

    /// Advance `base` to `i` (discarding and recycling any skipped false-magic results in
    /// `base..i`), optionally recycling `spent` in the same lock acquisition, and take
    /// `results[i]` if already published.
    fn try_take(&self, i: usize, spent: Option<Vec<u8>>) -> Option<Option<Done>> {
        let mut st = self.lock();
        let mut drop_bufs: Vec<Vec<u8>> = Vec::new();
        if let Some(v) = spent {
            if let Some(d) = self.recycle_locked(&mut st, v) {
                drop_bufs.push(d);
            }
        }
        let mut woke_workers = false;
        if st.base < i {
            let old = st.base;
            for j in old..i {
                if let Some(Some(d)) = st.results[j].take() {
                    st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
                    if let Some(extra) = self.recycle_locked(&mut st, d.bytes) {
                        drop_bufs.push(extra);
                    }
                }
            }
            st.base = i;
            if st.next < i {
                st.next = i;
            }
            woke_workers = st.workers_waiting > 0;
        }
        let taken = st.results[i].take();
        if let Some(ref inner) = taken {
            if let Some(ref d) = inner {
                st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
            }
            // Advance base past this delivered block so the window opens immediately.
            st.base = i + 1;
            if st.next < st.base {
                st.next = st.base;
            }
            if st.workers_waiting > 0 {
                woke_workers = true;
            }
        }
        let wake_workers = woke_workers && self.can_claim(&st);
        drop(st);
        drop(drop_bufs);
        if wake_workers {
            self.work_cv.notify_all();
        }
        taken
    }

    /// Park the calling thread until candidate `i` is published (or `stop` is set).
    fn wait_for(&self, i: usize) {
        let mut st = self.lock();
        if st.results[i].is_some() || self.stop.load(Ordering::Acquire) {
            return;
        }
        st.wait_for = Some(i);
        while st.results[i].is_none() && !self.stop.load(Ordering::Acquire) {
            st = self.front_cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.wait_for = None;
    }

    fn worker_loop(&self, k: Kernels) {
        let mut dec = Decoder::new(self.join, k);
        let data = self.data.as_ref();
        while let Some(i) = self.claim_work_blocking() {
            let res =
                decode_candidate(data, self.span(i, data), self.levels[i], k, &mut dec, |n| {
                    self.take_buf(n)
                });
            self.publish(i, res, false);
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.lock();
        self.front_cv.notify_all();
        self.work_cv.notify_all();
    }
}

/// Exact stream/block chain walker (mirrors `pooled::Walk`, non-blocking so the calling thread
/// can assist with decoding whenever the next frontier block is still in flight).
#[derive(Default)]
struct Walk {
    bit: u64,
    started: bool,
    stream: Option<(u32, u32)>,
}

enum NextStep {
    Done(Done),
    Eof,
    Waiting(usize),
    Fallback,
}

impl Walk {
    fn try_next<D: AsRef<[u8]>>(
        &mut self,
        pool: &Pool<D>,
        spent: &mut Option<Vec<u8>>,
    ) -> NextStep {
        let data = pool.data.as_ref();
        let len_bits = (data.len() as u64) * 8;
        loop {
            let Some((level, combined)) = self.stream else {
                let at = (self.bit / 8) as usize;
                if at == data.len() && self.started {
                    return NextStep::Eof;
                }
                let level = match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                    _ => return NextStep::Fallback,
                };
                self.started = true;
                self.bit += 32;
                self.stream = Some((level, 0));
                continue;
            };
            match read48(data, self.bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, self.bit);
                    let item = block::read_item(&mut br, level, Vec::new());
                    if br.overran() || br.bit_pos() > len_bits {
                        return NextStep::Fallback;
                    }
                    match item {
                        Ok(Item::End(stored)) if stored == combined => {}
                        _ => return NextStep::Fallback,
                    }
                    self.bit = br.bit_pos().div_ceil(8) * 8;
                    self.stream = None;
                }
                Some(BLOCK_MAGIC) => {
                    let Ok(i) = pool.cands.binary_search(&self.bit) else {
                        return NextStep::Fallback;
                    };
                    let Some(ready) = pool.try_take(i, spent.take()) else {
                        return NextStep::Waiting(i);
                    };
                    let Some(done) = ready else {
                        return NextStep::Fallback;
                    };
                    if done.level != level {
                        pool.recycle(done.bytes);
                        return NextStep::Fallback;
                    }
                    self.stream = Some((level, combined.rotate_left(1) ^ done.crc));
                    self.bit = done.end;
                    return NextStep::Done(done);
                }
                _ => return NextStep::Fallback,
            }
        }
    }
}

/// Streaming production fallback from `skip` already-delivered bytes onward (no full-output
/// contiguous allocation). Guarantees identical bytes and exact `Error { kind, block, bit }`.
fn stream_fallback(
    data: &[u8],
    threads: usize,
    k: Kernels,
    mut skip: u64,
    mut sink: impl FnMut(&[u8]),
) -> Result<(), Error> {
    let dec = StreamDecoder::new(threads, SLOTS_PER_THREAD * threads.max(1), k);
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        let res = loop {
            match dec.read_block(spent) {
                Ok(Some(block)) => {
                    let len = block.len() as u64;
                    if skip >= len {
                        skip -= len;
                    } else if skip > 0 {
                        sink(&block[skip as usize..]);
                        skip = 0;
                    } else {
                        sink(&block);
                    }
                    spent = block;
                }
                Ok(None) => {
                    if skip > 0 {
                        break Err(Error {
                            kind: ErrorKind::Internal(
                                "stream fallback ended before delivered prefix".into(),
                            ),
                            block: None,
                            bit: None,
                        });
                    }
                    break Ok(());
                }
                Err(e) => break Err(e),
            }
        };
        dec.cancel();
        res
    })
}

/// Decode `data` in parallel across `threads` cores (including the calling thread), combining
/// parallel `magic_scan` + `huffman_scan` with `OpenCells` L1-tiled fused `spell_settle` and
/// `POOLED_FROM`-guarded LIFO recycled buffers, delivering each verified block in order to `sink`.
///
/// Exact output and malformed-input errors match production `StreamDecoder` / `decode_parallel`.
pub fn decode_into(data: &[u8], threads: usize, sink: impl FnMut(&[u8])) -> Result<(), Error> {
    decode_into_with_stats(data, threads, sink).map(|_| ())
}

/// [`decode_into`] returning diagnostic counters (`Stats`).
pub fn decode_into_with_stats(
    data: &[u8],
    threads: usize,
    sink: impl FnMut(&[u8]),
) -> Result<Stats, Error> {
    decode_into_inner(data, threads, Kernels::detect(), &[], sink)
}

/// [`decode_into_with_stats`] with explicit `Kernels` (e.g., `Kernels::scalar()`).
pub fn decode_into_with_kernels(
    data: &[u8],
    threads: usize,
    k: Kernels,
    sink: impl FnMut(&[u8]),
) -> Result<Stats, Error> {
    decode_into_inner(data, threads, k, &[], sink)
}

fn decode_into_inner(
    data: &[u8],
    threads: usize,
    k: Kernels,
    extra: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<Stats, Error> {
    let cores = threads.max(1);
    let Some(pool) = Pool::new(data, cores, extra) else {
        stream_fallback(data, threads, k, 0, sink)?;
        return Ok(Stats {
            fallback: true,
            ..Stats::default()
        });
    };
    let mut delivered = 0u64;
    let mut blocks_delivered = 0u64;
    let pool_ref = &pool;
    let bg = cores.saturating_sub(1);
    let ok = std::thread::scope(|s| {
        struct Halt<'p, 'a>(&'p Pool<&'a [u8]>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(pool_ref);
        for _ in 0..bg {
            if std::thread::Builder::new()
                .spawn_scoped(s, move || pool_ref.worker_loop(k))
                .is_err()
            {
                pool_ref.halt();
                return false;
            }
        }
        let mut walk = Walk::default();
        let mut dec = Decoder::new(pool_ref.join, k);
        let mut spent: Option<Vec<u8>> = None;
        loop {
            match walk.try_next(pool_ref, &mut spent) {
                NextStep::Done(done) => {
                    delivered += done.bytes.len() as u64;
                    blocks_delivered += 1;
                    sink(&done.bytes);
                    spent = Some(done.bytes);
                }
                NextStep::Eof => return true,
                NextStep::Fallback => return false,
                NextStep::Waiting(need_i) => {
                    if let Some(v) = spent.take() {
                        pool_ref.recycle(v);
                    }
                    if let Some(j) = pool_ref.try_claim_work() {
                        let res = decode_candidate(
                            data,
                            pool_ref.span(j, data),
                            pool_ref.levels[j],
                            k,
                            &mut dec,
                            |n| pool_ref.take_buf(n),
                        );
                        pool_ref.publish(j, res, true);
                    } else {
                        pool_ref.wait_for(need_i);
                    }
                }
            }
        }
    });
    let mut stats = pool.lock().stats;
    stats.blocks_delivered = blocks_delivered;
    if ok {
        Ok(stats)
    } else {
        stats.fallback = true;
        stream_fallback(data, threads, k, delivered, sink)?;
        Ok(stats)
    }
}

/// Lending pull-based reader backing `BzReader::parallel_in_memory` under feature `par-fused`.
/// Spawns `workers` background threads and lets the calling thread cooperatively decode on
/// `next()` whenever the frontier block is in flight (`workers + 1` active cores total — e.g. 9
/// background + calling thread = 10 cores on a 10-core machine).
pub(crate) struct Lent<D: AsRef<[u8]> + Send + Sync + 'static> {
    data: D,
    pool: Option<Arc<Pool<D>>>,
    workers: Vec<JoinHandle<()>>,
    walk: Walk,
    decoder: Decoder,
    kernels: Kernels,
    cur: Option<Done>,
    delivered: u64,
    fell_back: bool,
}

impl<D: AsRef<[u8]> + Clone + Send + Sync + 'static> Lent<D> {
    pub(crate) fn new(data: D, workers: usize) -> Self {
        let k = Kernels::detect();
        let total_cores = workers.saturating_add(1);
        let Some(pool) = Pool::new(data.clone(), total_cores, &[]) else {
            return Lent {
                data,
                pool: None,
                workers: Vec::new(),
                walk: Walk::default(),
                decoder: Decoder::default(),
                kernels: k,
                cur: None,
                delivered: 0,
                fell_back: true,
            };
        };
        let pool = Arc::new(pool);
        let mut handles = Vec::with_capacity(workers);
        let mut spawn_ok = true;
        for _ in 0..workers {
            let p = pool.clone();
            match std::thread::Builder::new().spawn(move || p.worker_loop(k)) {
                Ok(h) => handles.push(h),
                Err(_) => {
                    spawn_ok = false;
                    break;
                }
            }
        }
        let mut lent = Lent {
            data,
            decoder: Decoder::new(pool.join, k),
            pool: Some(pool),
            workers: handles,
            walk: Walk::default(),
            kernels: k,
            cur: None,
            delivered: 0,
            fell_back: !spawn_ok,
        };
        if !spawn_ok {
            lent.stop();
        }
        lent
    }

    pub(crate) fn data(&self) -> &D {
        &self.data
    }

    pub(crate) fn cur(&self) -> &[u8] {
        self.cur.as_ref().map_or(&[], |d| &d.bytes)
    }

    /// Return the current lent buffer to the recycled pool once fully drained by `Read::read`.
    pub(crate) fn recycle_cur(&mut self) -> bool {
        if let Some(ref pool) = self.pool {
            if let Some(d) = self.cur.take() {
                pool.recycle(d.bytes);
                return true;
            }
        }
        false
    }

    pub(crate) fn next(&mut self) -> Result<Option<&[u8]>, u64> {
        let mut spent = self.cur.take().map(|d| d.bytes);
        if self.fell_back {
            if let (Some(v), Some(ref pool)) = (spent.take(), &self.pool) {
                pool.recycle(v);
            }
            return Err(self.delivered);
        }
        let Some(pool) = self.pool.as_ref() else {
            self.fell_back = true;
            return Err(self.delivered);
        };
        let k = self.kernels;
        loop {
            match self.walk.try_next(pool, &mut spent) {
                NextStep::Done(d) => {
                    if let Some(v) = spent.take() {
                        pool.recycle(v);
                    }
                    self.delivered += d.bytes.len() as u64;
                    return Ok(Some(&self.cur.insert(d).bytes));
                }
                NextStep::Eof => {
                    drop(spent);
                    self.stop();
                    return Ok(None);
                }
                NextStep::Fallback => {
                    drop(spent);
                    self.fell_back = true;
                    self.stop();
                    return Err(self.delivered);
                }
                NextStep::Waiting(need_i) => {
                    if let Some(v) = spent.take() {
                        pool.recycle(v);
                    }
                    // (before the claim: an input that panics here leaves no block claimed)
                    let data = pool.data.as_ref();
                    if let Some(j) = pool.try_claim_work() {
                        let res = decode_candidate(
                            data,
                            pool.span(j, data),
                            pool.levels[j],
                            k,
                            &mut self.decoder,
                            |n| pool.take_buf(n),
                        );
                        pool.publish(j, res, true);
                    } else {
                        pool.wait_for(need_i);
                    }
                }
            }
        }
    }

    fn stop(&mut self) {
        if let Some(ref pool) = self.pool {
            pool.halt();
        }
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
        if let Some(ref pool) = self.pool {
            let mut st = pool.lock();
            st.free = Vec::new();
            st.results.iter_mut().for_each(|r| *r = None);
            st.ready_bytes = 0;
        }
    }
}

impl<D: AsRef<[u8]> + Send + Sync + 'static> Drop for Lent<D> {
    fn drop(&mut self) {
        if let Some(ref pool) = self.pool {
            pool.halt();
        }
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
        if let Some(ref pool) = self.pool {
            let mut st = pool.lock();
            st.free = Vec::new();
            st.results.iter_mut().for_each(|r| *r = None);
            st.ready_bytes = 0;
        }
    }
}

#[cfg(all(test, not(miri)))]
mod tests {
    use super::*;
    use std::io::{BufRead, Read};

    fn compress(raw: &[u8], level: &str) -> Vec<u8> {
        let mut c = std::process::Command::new("bzip2")
            .args(["-c", level])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("bzip2 on PATH");
        let mut stdin = c.stdin.take().unwrap();
        let input = raw.to_vec();
        let feed = std::thread::spawn(move || {
            use std::io::Write;
            stdin.write_all(&input).unwrap();
        });
        let enc = c.wait_with_output().unwrap().stdout;
        feed.join().unwrap();
        enc
    }

    fn make_text(n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n);
        let mut i = 0u32;
        while out.len() < n {
            out.extend_from_slice(
                format!(
                    "{{\"id\":\"Q{}\",\"v\":{},\"s\":\"alpha beta gamma {}\"}}\n",
                    i,
                    i.wrapping_mul(2_654_435_761) % 977,
                    i % 37
                )
                .as_bytes(),
            );
            i += 1;
        }
        out.truncate(n);
        out
    }

    fn make_noise(n: usize) -> Vec<u8> {
        let mut s = 0x517c_c1b7_2722_0a95u64;
        (0..n)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                s as u8
            })
            .collect()
    }

    #[test]
    fn exact_single_and_multistream_across_thread_counts() {
        let a = make_text(350_000);
        let b = make_noise(210_000);
        let mut run_heavy = make_text(80_000);
        run_heavy.extend(vec![b'Z'; 120_000]);
        let mut enc = compress(&a, "-1");
        enc.extend(compress(&[], "-9"));
        enc.extend(compress(&b, "-2"));
        enc.extend(compress(&run_heavy, "-1"));
        let want = [a, b, run_heavy].concat();

        for k in [Kernels::detect(), Kernels::scalar()] {
            for t in [1, 2, 4, 8] {
                let mut out = Vec::new();
                let stats = decode_into_with_kernels(&enc, t, k, |blk| out.extend_from_slice(blk))
                    .expect("decode succeeds");
                assert!(!stats.fallback, "threads={t} k={k:?}");
                assert_eq!(out, want, "threads={t} k={k:?}");
                assert!(stats.blocks_delivered >= 5);
            }
        }
    }

    #[test]
    fn empty_streams_succeed_without_fallback() {
        let empty = compress(&[], "-9");
        for enc in [empty.clone(), empty.repeat(4)] {
            for t in [1, 2, 4] {
                let mut out = Vec::new();
                let stats = decode_into_with_stats(&enc, t, |b| out.extend_from_slice(b)).unwrap();
                assert!(!stats.fallback);
                assert!(out.is_empty());
            }
        }
    }

    #[test]
    fn false_magics_and_runt_blocks_preserve_exactness_and_pooling() {
        // Mix large Open blocks (>64 KiB) with tiny runt blocks (<64 KiB) + injected false magics.
        let big = make_text(420_000);
        let tiny = b"tiny runt block".to_vec();
        let mut enc = compress(&big, "-1");
        enc.extend(compress(&tiny, "-1"));
        enc.extend(compress(&big, "-1"));
        let want = [big.clone(), tiny, big].concat();
        let extra: Vec<u64> = (0..(enc.len() as u64) * 8).step_by(97).collect();
        for t in [1, 2, 4] {
            let mut out = Vec::new();
            let stats = decode_into_inner(&enc, t, Kernels::detect(), &extra, |b| {
                out.extend_from_slice(b)
            })
            .unwrap();
            assert!(!stats.fallback, "threads={t}");
            assert_eq!(out, want, "threads={t}");
            assert!(stats.small_blocks >= 1, "runt block took small path");
            assert!(stats.pool_hits >= 1, "large blocks reused pooled buffer");
        }
    }

    #[test]
    fn malformed_and_truncated_parity_matches_production() {
        let raw = make_text(250_000);
        let enc = compress(&raw, "-1");
        let mut cases: Vec<Vec<u8>> =
            vec![vec![], b"XYZ".to_vec(), b"BZh".to_vec(), b"BZh9".to_vec()];
        for end in [
            1,
            4,
            9,
            10,
            enc.len() / 3,
            enc.len() / 2,
            enc.len() - 7,
            enc.len() - 1,
        ] {
            cases.push(enc[..end].to_vec());
        }
        let mut trailing = enc.clone();
        trailing.extend_from_slice(b"junk");
        cases.push(trailing);
        let mut trailing_hdr = enc.clone();
        trailing_hdr.extend_from_slice(b"BZh");
        cases.push(trailing_hdr);
        for i in 0..32 {
            let mut bad = enc.clone();
            let pos = (i * 311 + 13) % bad.len();
            bad[pos] ^= 1 << (i % 8);
            cases.push(bad);
        }
        for (idx, data) in cases.iter().enumerate() {
            let want = crate::decode_parallel(data, 4);
            for t in [1, 2, 4] {
                let mut out = Vec::new();
                let got = decode_into(data, t, |b| out.extend_from_slice(b)).map(|()| out);
                assert_eq!(got, want, "case {idx} threads {t}");
            }
        }
    }

    #[test]
    fn bzreader_parallel_in_memory_uses_par_fused_lent_exact_and_early_drop() {
        let raw = make_text(320_000);
        let enc = compress(&raw, "-1");
        for workers in [0, 1, 3] {
            // Read via BufRead::fill_buf (lending)
            let mut r = crate::BzReader::parallel_in_memory_as(enc.clone(), 4, Some(workers));
            let mut got = Vec::new();
            loop {
                let buf = r.fill_buf().unwrap();
                if buf.is_empty() {
                    break;
                }
                got.extend_from_slice(buf);
                let n = buf.len();
                r.consume(n);
            }
            assert_eq!(got, raw, "lent workers={workers}");

            // Early drop after reading 16 bytes
            let mut r2 = crate::BzReader::parallel_in_memory_as(enc.clone(), 4, Some(workers));
            let mut head = [0u8; 16];
            r2.read_exact(&mut head).unwrap();
            assert_eq!(&head, &raw[..16]);
            drop(r2);
        }

        // Malformed input error parity through BzReader::parallel_in_memory_as
        let mut damaged = enc.clone();
        damaged[enc.len() - 10] ^= 0x55;
        let mut r_ref = crate::BzReader::parallel(std::io::Cursor::new(damaged.clone()), 4);
        let mut r_got = crate::BzReader::parallel_in_memory_as(damaged, 4, Some(3));
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let ea = r_ref.read_to_end(&mut a).unwrap_err();
        let eb = r_got.read_to_end(&mut b).unwrap_err();
        assert_eq!(a, b);
        assert_eq!(ea.kind(), eb.kind());
        assert_eq!(ea.to_string(), eb.to_string());
    }

    /// An input whose `as_ref` panics once, at its `at`-th call
    #[derive(Clone)]
    struct Panicky(Arc<Vec<u8>>, Arc<std::sync::atomic::AtomicU64>, u64);
    impl AsRef<[u8]> for Panicky {
        fn as_ref(&self) -> &[u8] {
            if self.1.fetch_add(1, Ordering::SeqCst) == self.2 {
                panic!("the input panics at call {}", self.2);
            }
            &self.0
        }
    }

    /// Wherever the input panics, a caller that catches it and reads on comes to an end
    #[test]
    fn reading_on_after_the_input_panics_ends() {
        let enc = Arc::new(compress(&make_text(900_000), "-1"));
        for workers in [0, 2] {
            for at in 0..48 {
                let (tx, rx) = std::sync::mpsc::channel();
                let data = Panicky(enc.clone(), Arc::default(), at);
                std::thread::spawn(move || {
                    let lent = catch_unwind(AssertUnwindSafe(|| Lent::new(data, workers)));
                    if let Ok(mut lent) = lent {
                        for _ in 0..64 {
                            let more = catch_unwind(AssertUnwindSafe(|| {
                                matches!(lent.next(), Ok(Some(_)))
                            }));
                            if let Ok(false) = more {
                                break;
                            }
                        }
                    }
                    let _ = tx.send(());
                });
                rx.recv_timeout(std::time::Duration::from_secs(20))
                    .unwrap_or_else(|_| panic!("{workers} workers, call {at}: hung"));
            }
        }
    }

    /// 1.9 MB of pages (long open blocks), and a stretch of them with every byte value
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    fn pages() -> (Vec<u8>, Vec<u8>) {
        let mut full = Vec::new();
        for i in 0..35_000u32 {
            let (id, ns, of) = (i * 7 % 99_991, i % 14, i % 521);
            full.extend_from_slice(
                format!("  <page><id>{id}</id><ns>{ns}</ns><title>Item_{of}</title></page>\n")
                    .as_bytes(),
            );
        }
        let mut wide = full[..200_000].to_vec();
        wide.extend(0u8..=255);
        (full, wide)
    }

    /// Block by block, and with bits flipped, the joined front end gives what the shipped reader
    /// gives: where it reads and inverts, where it reads and the rank route then declines, and
    /// where it does not read
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[test]
    fn joined_blocks_match_the_shipped_reader() {
        let k = Kernels::detect();
        if !Front::able(k) {
            return;
        }
        let (full, wide) = pages();
        let mut mixed = make_noise(300_000);
        mixed.iter_mut().for_each(|b| *b = b'a' + (*b & 15));
        let (mut joined, mut shipped) = (Decoder::new(true, k), Decoder::new(false, k));
        let (mut inverted, mut declined, mut unread) = (0, 0, 0);
        for raw in [full, wide, make_text(900_000), mixed, make_noise(200_000)] {
            let enc = compress(&raw, "-9");
            for flip in 0..40usize {
                let mut enc = enc.clone();
                if flip > 0 {
                    let at = flip * 7919 * 13 % enc.len();
                    enc[at] ^= 1 << (flip % 8);
                }
                let pool = Pool::new(&enc[..], 1, &[]).unwrap();
                for i in 0..pool.cands.len() {
                    let (span, level) = (pool.span(i, &enc), pool.levels[i]);
                    let fresh = |n| Vec::with_capacity(n + 64);
                    let a = decode_candidate(&enc, span, level, k, &mut joined, fresh);
                    let b = decode_candidate(&enc, span, level, k, &mut shipped, fresh);
                    let of = |d: Option<Done>| d.map(|d| (d.end, d.level, d.crc, d.bytes));
                    assert!(of(a) == of(b), "block {i}, flip {flip}");
                    if flip > 0 {
                        continue;
                    }
                    match joined.read_joined(&enc, span.0, span.1, level) {
                        None => unread += 1,
                        Some((mut b, _)) => {
                            let had = b.syms.bytes.clone();
                            match joined.invert_joined(&mut b, k, &mut |n| Vec::with_capacity(n)) {
                                Some(_) => inverted += 1,
                                None => {
                                    assert!(b.syms.bytes == had, "a declined block is kept");
                                    declined += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            inverted > 0 && declined > 0 && unread > 0,
            "{inverted} inverted, {declined} declined, {unread} unread"
        );
    }

    /// False magics inside a block end the joined reader's input early: the shipped one reads it
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[test]
    fn joined_blocks_survive_false_magics() {
        let (full, wide) = pages();
        let enc = [&full, &wide, &full].map(|d| compress(d, "-9")).concat();
        let want = [&full[..], &wide, &full].concat();
        for step in [4099, 400_009] {
            let extra: Vec<u64> = (64..enc.len() as u64 * 8).step_by(step).collect();
            for t in [1, 3, 4, 5, 10] {
                let mut out = Vec::new();
                let stats = decode_into_inner(&enc, t, Kernels::detect(), &extra, |b| {
                    out.extend_from_slice(b)
                })
                .unwrap();
                assert!(!stats.fallback && out == want, "threads={t} step={step}");
            }
        }
    }

    #[test]
    fn high_concurrency_joined_and_frontier_parity() {
        // Mix large blocks (> 64 KiB) with bursts of tiny runt blocks across high worker counts.
        let big = make_text(420_000);
        let tiny = b"tiny\n".to_vec();
        let mut enc = Vec::new();
        let mut want = Vec::new();
        for i in 0..8 {
            if i % 2 == 0 {
                enc.extend(compress(&big, "-1"));
                want.extend(&big);
            } else {
                for _ in 0..12 {
                    enc.extend(compress(&tiny, "-1"));
                    want.extend(&tiny);
                }
            }
        }
        for workers in [4, 9, 19] {
            // Lent (BufRead)
            let mut r =
                crate::BzReader::parallel_in_memory_as(enc.clone(), workers + 1, Some(workers));
            let mut got = Vec::new();
            loop {
                let b = r.fill_buf().unwrap();
                if b.is_empty() {
                    break;
                }
                got.extend_from_slice(b);
                let n = b.len();
                r.consume(n);
            }
            assert_eq!(got, want, "lent workers={workers}");

            // Read with 64 KiB and 4 MiB buffers (exercises PoolRead::recycle_if_drained)
            for chunk in [17usize, 64 << 10, 4 << 20] {
                let mut r =
                    crate::BzReader::parallel_in_memory_as(enc.clone(), workers + 1, Some(workers));
                let mut got = Vec::new();
                let mut buf = vec![0u8; chunk];
                loop {
                    let n = r.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(&buf[..n]);
                }
                assert_eq!(got, want, "read chunk={chunk} workers={workers}");
            }
        }

        // Malformed parity at high concurrency (workers = 9)
        let mut damaged = enc.clone();
        damaged[enc.len() / 2] ^= 0x3c;
        let mut r_ref = crate::BzReader::parallel(std::io::Cursor::new(damaged.clone()), 10);
        let mut r_got = crate::BzReader::parallel_in_memory_as(damaged, 10, Some(9));
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let ea = r_ref.read_to_end(&mut a).unwrap_err();
        let eb = r_got.read_to_end(&mut b).unwrap_err();
        assert_eq!(a, b);
        assert_eq!(ea.kind(), eb.kind());
        assert_eq!(ea.to_string(), eb.to_string());
    }

    #[test]
    fn reading_on_after_input_panics_high_concurrency_ends() {
        let enc = Arc::new(compress(&make_text(900_000), "-1"));
        for workers in [5, 9] {
            for at in 0..32 {
                let (tx, rx) = std::sync::mpsc::channel();
                let data = Panicky(enc.clone(), Arc::default(), at);
                std::thread::spawn(move || {
                    let lent = catch_unwind(AssertUnwindSafe(|| Lent::new(data, workers)));
                    if let Ok(mut lent) = lent {
                        for _ in 0..64 {
                            let more = catch_unwind(AssertUnwindSafe(|| {
                                matches!(lent.next(), Ok(Some(_)))
                            }));
                            if let Ok(false) = more {
                                break;
                            }
                        }
                    }
                    let _ = tx.send(());
                });
                rx.recv_timeout(std::time::Duration::from_secs(20))
                    .unwrap_or_else(|_| panic!("{workers} workers, call {at}: hung"));
            }
        }
    }
}
