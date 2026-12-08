//! Research only (`ideal-construction`): lock-free factor C of the ideal-parts oracles.
//!
//! Records Open's built structures (`Kernel::construct_capped`: `edges[..m]`, `extra`,
//! `spelling`, `inline16`, `lens` with the 256 literal slots pre-populated, `predecessor`, `m`,
//! `mark`, `bits`) by block index during a `Record` pass, sharing repeated blocks across streams.
//! Entering `Replay` freezes the store into a lock-free `OnceLock` snapshot; `with_built` borrows
//! `&Built` directly for emission (`spelling`, `inline16`, `lens`, `extra` zero-copy; when
//! `lanes::fits`, `edges[..m]` is copied into the worker's own `Kernel::edges` scratch so
//! `lanes::walk` can tag and clear its anchors in place, with the copy time reported in
//! [`PhaseStats`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, RwLock};

use super::frozen::FrozenSlot;
use super::{Fnv1a, Mode};

const INLINE: usize = 16;

/// Per-phase execution counts and summed worker-thread nanoseconds under `ideal-construction`.
///
/// Each worker thread times its own `construct_capped`, `walk`, and (in `Mode::Replay` when
/// `lanes::fits`) `edges` scratch-copy spans with `Instant::now()` and accumulates them here.
/// Dividing a nanosecond total by its block count gives production `C0` or `E0` per block;
/// `replay_edge_copy_ns` prices the scratch copy needed for `lanes::walk` so the ideal-parts
/// VOID rule (removed-part busy time at most 5%) can judge it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhaseStats {
    /// Admitted blocks where `construct_capped` succeeded (returned `Some`).
    pub construct_admitted: u64,
    /// Blocks where `construct_capped` returned `None` (refused by cap).
    pub construct_refused: u64,
    /// Summed worker-thread nanoseconds spent in `construct_capped` on admitted blocks (`C0`).
    pub construct_admitted_ns: u64,
    /// Summed worker-thread nanoseconds spent in `construct_capped` on refused blocks.
    pub construct_refused_ns: u64,
    /// Blocks walked via `lanes::walk` in real/record mode (`Kernel::walk`).
    pub walk_lanes: u64,
    /// Blocks walked via `walk_slices` (fallback) in real/record mode (`Kernel::walk`).
    pub walk_fallback: u64,
    /// Summed worker-thread nanoseconds spent in `Kernel::walk` (`E0`, lanes + fallback).
    pub walk_ns: u64,
    /// Summed worker-thread nanoseconds spent in `lanes::walk` during real/record mode.
    pub walk_lanes_ns: u64,
    /// Summed worker-thread nanoseconds spent in `walk_slices` during real/record mode.
    pub walk_fallback_ns: u64,
    /// Blocks replayed via `lanes::walk` in `Mode::Replay` (when `lanes::fits`).
    pub replay_lanes: u64,
    /// Blocks replayed via `walk_slices` in `Mode::Replay` (when `!lanes::fits` or `predecessor.is_some()`).
    pub replay_fallback: u64,
    /// Summed worker-thread nanoseconds spent copying `Built::edges` into `Kernel::edges`
    /// before `lanes::walk` in `Mode::Replay`.
    pub replay_edge_copy_ns: u64,
    /// Total bytes copied from `Built::edges` into `Kernel::edges` during `Mode::Replay`.
    pub replay_edge_copy_bytes: u64,
    /// Summed worker-thread nanoseconds spent in the walk itself during `Mode::Replay`
    /// (excluding the edge copy).
    pub replay_walk_ns: u64,
}

static MODE: AtomicU8 = AtomicU8::new(Mode::Real as u8);
static CONSTRUCTED: AtomicU64 = AtomicU64::new(0);
static REPLAYED: AtomicU64 = AtomicU64::new(0);
static REFUSED_REPLAYED: AtomicU64 = AtomicU64::new(0);

static CONSTRUCT_ADMITTED: AtomicU64 = AtomicU64::new(0);
static CONSTRUCT_REFUSED: AtomicU64 = AtomicU64::new(0);
static CONSTRUCT_ADMITTED_NS: AtomicU64 = AtomicU64::new(0);
static CONSTRUCT_REFUSED_NS: AtomicU64 = AtomicU64::new(0);
static WALK_LANES: AtomicU64 = AtomicU64::new(0);
static WALK_FALLBACK: AtomicU64 = AtomicU64::new(0);
static WALK_NS: AtomicU64 = AtomicU64::new(0);
static WALK_LANES_NS: AtomicU64 = AtomicU64::new(0);
static WALK_FALLBACK_NS: AtomicU64 = AtomicU64::new(0);
static REPLAY_LANES: AtomicU64 = AtomicU64::new(0);
static REPLAY_FALLBACK: AtomicU64 = AtomicU64::new(0);
static REPLAY_EDGE_COPY_NS: AtomicU64 = AtomicU64::new(0);
static REPLAY_EDGE_COPY_BYTES: AtomicU64 = AtomicU64::new(0);
static REPLAY_WALK_NS: AtomicU64 = AtomicU64::new(0);

/// Switch the construction oracle's mode for decodes started from now on.
///
/// Entering [`Mode::Replay`] freezes the recorded store into the lock-free `OnceLock` snapshot.
pub fn set_mode(m: Mode) {
    if m == Mode::Replay {
        freeze_store();
    }
    MODE.store(m as u8, Ordering::SeqCst);
}

/// The mode now set.
#[inline]
pub fn mode() -> Mode {
    Mode::of(MODE.load(Ordering::Relaxed))
}

pub(crate) struct Built {
    pub(crate) n: u32,
    pub(crate) m: u32,
    pub(crate) mark: u32,
    pub(crate) bits: u32,
    pub(crate) predecessor: Option<u32>,
    pub(crate) edges: Box<[u32]>,
    pub(crate) extra: Box<[u32]>,
    pub(crate) spelling: Box<[u8]>,
    pub(crate) inline16: Box<[[u8; INLINE]]>,
    pub(crate) lens: Box<[u8]>,
}

enum Entry {
    Built(Built),
    Refused,
}

impl Built {
    #[allow(clippy::too_many_arguments)]
    fn same(
        &self,
        n: u32,
        m: u32,
        mark: u32,
        bits: u32,
        predecessor: Option<u32>,
        edges: &[u32],
        extra: &[u32],
        spelling: &[u8],
        inline16: &[[u8; INLINE]],
        lens: &[u8],
    ) -> bool {
        self.n == n
            && self.m == m
            && self.mark == mark
            && self.bits == bits
            && self.predecessor == predecessor
            && *self.edges == *edges
            && *self.extra == *extra
            && *self.spelling == *spelling
            && *self.inline16 == *inline16
            && *self.lens == *lens
    }

    fn byte_size(&self) -> u64 {
        std::mem::size_of::<Entry>() as u64
            + (self.edges.len() * std::mem::size_of::<u32>()) as u64
            + (self.extra.len() * std::mem::size_of::<u32>()) as u64
            + self.spelling.len() as u64
            + (self.inline16.len() * INLINE) as u64
            + self.lens.len() as u64
    }
}

#[allow(clippy::too_many_arguments)]
fn hash_built(
    n: u32,
    m: u32,
    mark: u32,
    bits: u32,
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
) -> u64 {
    let mut h = Fnv1a::new();
    h.bytes(&[1]);
    h.bytes(&n.to_le_bytes());
    h.bytes(&m.to_le_bytes());
    h.bytes(&mark.to_le_bytes());
    h.bytes(&bits.to_le_bytes());
    match predecessor {
        Some(p) => {
            h.bytes(&[1]);
            h.bytes(&p.to_le_bytes());
        }
        None => h.bytes(&[0]),
    }
    h.bytes(&(edges.len() as u64).to_le_bytes());
    for &v in edges {
        h.bytes(&v.to_le_bytes());
    }
    h.bytes(&(extra.len() as u64).to_le_bytes());
    for &v in extra {
        h.bytes(&v.to_le_bytes());
    }
    h.bytes(&(spelling.len() as u64).to_le_bytes());
    h.bytes(spelling);
    h.bytes(&(inline16.len() as u64).to_le_bytes());
    for w in inline16 {
        h.bytes(w);
    }
    h.bytes(&(lens.len() as u64).to_le_bytes());
    h.bytes(lens);
    h.finish()
}

#[derive(Default)]
struct Store {
    blocks: Vec<Option<Arc<Entry>>>,
    distinct: HashMap<u64, Vec<Arc<Entry>>>,
    refused: Option<Arc<Entry>>,
    bytes: u64,
    conflicts: u64,
}

type Snapshot = Box<[Option<Arc<Entry>>]>;

static STORE: RwLock<Option<Store>> = RwLock::new(None);
static FROZEN: FrozenSlot<Snapshot> = FrozenSlot::new();

thread_local! {
    static TLS: RefCell<(u64, Option<Arc<Snapshot>>)> = const { RefCell::new((0, None)) };
}

fn freeze_store() {
    FROZEN.freeze(|| {
        let g = STORE.read().unwrap_or_else(|e| e.into_inner());
        let st = g.as_ref()?;
        (!st.blocks.is_empty()).then(|| st.blocks.clone().into_boxed_slice())
    });
}

/// Research only: a table stored in place of Open's own in `Mode::Record`, built by the
/// substitute from the block's run records (`records`), size `n` and primary `p`. It must
/// satisfy Open's table contract (kept ranks in row order, `edges[j] = next | code << bits`,
/// the 256 literal slots first in `inline16`/`lens`); replay then feeds it unchanged to the
/// shipped walk, and the worker's RLE1 and block CRC judge the output.
pub struct Substitute {
    pub m: u32,
    pub mark: u32,
    pub bits: u32,
    pub edges: Vec<u32>,
    pub spelling: Vec<u8>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
}

/// A substitute table builder; `None` keeps Open's own table for that block.
pub type SubstituteFn = fn(records: &[u16], n: u32, p: u32) -> Option<Substitute>;

static SUBSTITUTE: RwLock<Option<SubstituteFn>> = RwLock::new(None);
static SUBSTITUTED: AtomicU64 = AtomicU64::new(0);

static PAID: AtomicBool = AtomicBool::new(false);

/// Research only (`research/composition-probes/interval-cut-real-pool-kappa/`): with `paid` set,
/// every `Mode::Replay` block that Open admits first runs Open's real construction on the block
/// (its result discarded, its time counted in [`PhaseStats`] as in `Mode::Real`) and then walks
/// the recorded table, so the workers carry the fully real construction load while the table
/// they walk is the recorded one. Off by default; no effect outside `Mode::Replay`.
pub fn set_paid(paid: bool) {
    PAID.store(paid, Ordering::SeqCst);
}

/// Whether replay pays Open's construction ([`set_paid`]).
#[inline]
pub fn paid() -> bool {
    PAID.load(Ordering::Relaxed)
}

/// Install (or remove) the Record-mode substitute. Research harnesses only.
pub fn set_substitute(f: Option<SubstituteFn>) {
    *SUBSTITUTE.write().unwrap_or_else(|e| e.into_inner()) = f;
}

/// Blocks whose Record-mode table came from the substitute since the last call (and reset).
pub fn take_substituted() -> u64 {
    SUBSTITUTED.swap(0, Ordering::SeqCst)
}

/// Research only: a rule giving, per block, a row interval `[lo, hi)` to which Open's kept set
/// is restricted (`research/synthesis/fused-interval-cut/`). With a rule installed, Open's
/// construction takes its generic first pass with no cap, splits each maximal run at `lo` and
/// `hi`, eliminates every piece outside the interval as a strip, and keeps the pieces inside it
/// of at most `LIMIT` rows (the marked row is always retained). `None` from the rule, or no rule,
/// leaves Open unchanged.
pub type KeepIntervalFn = fn(records: &[u16], n: u32, p: u32) -> Option<(u32, u32)>;

static KEEP_INTERVAL: RwLock<Option<KeepIntervalFn>> = RwLock::new(None);

/// Install (or remove) the kept-interval rule. Research harnesses only.
pub fn set_keep_interval(f: Option<KeepIntervalFn>) {
    *KEEP_INTERVAL.write().unwrap_or_else(|e| e.into_inner()) = f;
}

pub(crate) fn keep_interval(records: &[u16], n: u32, p: u32) -> Option<(u32, u32)> {
    let f = *KEEP_INTERVAL.read().unwrap_or_else(|e| e.into_inner());
    f?(records, n, p)
}

pub(crate) fn substitute(records: &[u16], n: u32, p: u32) -> Option<Substitute> {
    let f = *SUBSTITUTE.read().unwrap_or_else(|e| e.into_inner());
    let s = f?(records, n, p)?;
    SUBSTITUTED.fetch_add(1, Ordering::SeqCst);
    Some(s)
}

/// Empty the store and invalidate any frozen snapshot.
pub fn clear_store() {
    *STORE.write().unwrap_or_else(|e| e.into_inner()) = Some(Store::default());
    FROZEN.invalidate();
}

/// The store: (blocks indexed, distinct entries, their bytes, conflicts, blocks missing below
/// the last indexed).
pub fn store_size() -> (u64, u64, u64, u64, u64) {
    let g = STORE.read().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map_or((0, 0, 0, 0, 0), |s| {
        let distinct_built: u64 = s.distinct.values().map(|v| v.len() as u64).sum();
        let distinct_refused = u64::from(s.refused.is_some());
        (
            s.blocks.len() as u64,
            distinct_built + distinct_refused,
            s.bytes,
            s.conflicts,
            s.blocks.iter().filter(|b| b.is_none()).count() as u64,
        )
    })
}

/// Real `construct_capped` executions since the last call (and reset).
pub fn take_constructed() -> u64 {
    CONSTRUCTED.swap(0, Ordering::SeqCst)
}

/// Open blocks whose built structures were replayed since the last call (and reset).
pub fn take_replayed() -> u64 {
    REPLAYED.swap(0, Ordering::SeqCst)
}

/// Blocks whose recorded Open refusal was replayed since the last call (and reset).
pub fn take_refused_replayed() -> u64 {
    REFUSED_REPLAYED.swap(0, Ordering::SeqCst)
}

/// Fallback `RwLock` acquisitions during `Replay` since the last call (0 on the `OnceLock` path).
pub fn take_lock_acquires() -> u64 {
    FROZEN.take_lock_acquires()
}

/// Whether `Replay` is currently serving from the lock-free `OnceLock` fast path.
pub fn is_frozen_lock_free() -> bool {
    FROZEN.is_once_active()
}

pub(crate) fn count_constructed() {
    CONSTRUCTED.fetch_add(1, Ordering::Relaxed);
}

/// Snapshot of per-phase execution counts and summed worker-thread nanoseconds (without resetting).
pub fn phase_stats() -> PhaseStats {
    PhaseStats {
        construct_admitted: CONSTRUCT_ADMITTED.load(Ordering::SeqCst),
        construct_refused: CONSTRUCT_REFUSED.load(Ordering::SeqCst),
        construct_admitted_ns: CONSTRUCT_ADMITTED_NS.load(Ordering::SeqCst),
        construct_refused_ns: CONSTRUCT_REFUSED_NS.load(Ordering::SeqCst),
        walk_lanes: WALK_LANES.load(Ordering::SeqCst),
        walk_fallback: WALK_FALLBACK.load(Ordering::SeqCst),
        walk_ns: WALK_NS.load(Ordering::SeqCst),
        walk_lanes_ns: WALK_LANES_NS.load(Ordering::SeqCst),
        walk_fallback_ns: WALK_FALLBACK_NS.load(Ordering::SeqCst),
        replay_lanes: REPLAY_LANES.load(Ordering::SeqCst),
        replay_fallback: REPLAY_FALLBACK.load(Ordering::SeqCst),
        replay_edge_copy_ns: REPLAY_EDGE_COPY_NS.load(Ordering::SeqCst),
        replay_edge_copy_bytes: REPLAY_EDGE_COPY_BYTES.load(Ordering::SeqCst),
        replay_walk_ns: REPLAY_WALK_NS.load(Ordering::SeqCst),
    }
}

/// Per-phase execution counts and summed worker-thread nanoseconds since the last call (and reset).
pub fn take_phase_stats() -> PhaseStats {
    PhaseStats {
        construct_admitted: CONSTRUCT_ADMITTED.swap(0, Ordering::SeqCst),
        construct_refused: CONSTRUCT_REFUSED.swap(0, Ordering::SeqCst),
        construct_admitted_ns: CONSTRUCT_ADMITTED_NS.swap(0, Ordering::SeqCst),
        construct_refused_ns: CONSTRUCT_REFUSED_NS.swap(0, Ordering::SeqCst),
        walk_lanes: WALK_LANES.swap(0, Ordering::SeqCst),
        walk_fallback: WALK_FALLBACK.swap(0, Ordering::SeqCst),
        walk_ns: WALK_NS.swap(0, Ordering::SeqCst),
        walk_lanes_ns: WALK_LANES_NS.swap(0, Ordering::SeqCst),
        walk_fallback_ns: WALK_FALLBACK_NS.swap(0, Ordering::SeqCst),
        replay_lanes: REPLAY_LANES.swap(0, Ordering::SeqCst),
        replay_fallback: REPLAY_FALLBACK.swap(0, Ordering::SeqCst),
        replay_edge_copy_ns: REPLAY_EDGE_COPY_NS.swap(0, Ordering::SeqCst),
        replay_edge_copy_bytes: REPLAY_EDGE_COPY_BYTES.swap(0, Ordering::SeqCst),
        replay_walk_ns: REPLAY_WALK_NS.swap(0, Ordering::SeqCst),
    }
}

/// Reset all per-phase counts and nanosecond accumulators to zero.
pub fn reset_phase_stats() {
    let _ = take_phase_stats();
}

pub(crate) fn record_construct(admitted: bool, ns: u64) {
    if admitted {
        CONSTRUCT_ADMITTED.fetch_add(1, Ordering::Relaxed);
        CONSTRUCT_ADMITTED_NS.fetch_add(ns, Ordering::Relaxed);
    } else {
        CONSTRUCT_REFUSED.fetch_add(1, Ordering::Relaxed);
        CONSTRUCT_REFUSED_NS.fetch_add(ns, Ordering::Relaxed);
    }
}

pub(crate) fn record_walk(lanes: bool, ns: u64) {
    WALK_NS.fetch_add(ns, Ordering::Relaxed);
    if lanes {
        WALK_LANES.fetch_add(1, Ordering::Relaxed);
        WALK_LANES_NS.fetch_add(ns, Ordering::Relaxed);
    } else {
        WALK_FALLBACK.fetch_add(1, Ordering::Relaxed);
        WALK_FALLBACK_NS.fetch_add(ns, Ordering::Relaxed);
    }
}

pub(crate) fn record_replay_lanes(copy_ns: u64, copy_bytes: u64, walk_ns: u64) {
    REPLAY_LANES.fetch_add(1, Ordering::Relaxed);
    REPLAY_EDGE_COPY_NS.fetch_add(copy_ns, Ordering::Relaxed);
    REPLAY_EDGE_COPY_BYTES.fetch_add(copy_bytes, Ordering::Relaxed);
    REPLAY_WALK_NS.fetch_add(walk_ns, Ordering::Relaxed);
}

pub(crate) fn record_replay_fallback(walk_ns: u64) {
    REPLAY_FALLBACK.fetch_add(1, Ordering::Relaxed);
    REPLAY_WALK_NS.fetch_add(walk_ns, Ordering::Relaxed);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record_built(
    index: u64,
    n: u32,
    m: u32,
    mark: u32,
    bits: u32,
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
) {
    let h = hash_built(
        n,
        m,
        mark,
        bits,
        predecessor,
        edges,
        extra,
        spelling,
        inline16,
        lens,
    );
    let mut g = STORE.write().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(Store::default);
    let found = st.distinct.get(&h).and_then(|v| {
        v.iter()
            .find(|e| match e.as_ref() {
                Entry::Built(b) => b.same(
                    n,
                    m,
                    mark,
                    bits,
                    predecessor,
                    edges,
                    extra,
                    spelling,
                    inline16,
                    lens,
                ),
                Entry::Refused => false,
            })
            .cloned()
    });
    let entry = found.unwrap_or_else(|| {
        let built = Built {
            n,
            m,
            mark,
            bits,
            predecessor,
            edges: edges.into(),
            extra: extra.into(),
            spelling: spelling.into(),
            inline16: inline16.into(),
            lens: lens.into(),
        };
        st.bytes += built.byte_size();
        let e = Arc::new(Entry::Built(built));
        st.distinct.entry(h).or_default().push(e.clone());
        e
    });
    let i = index as usize;
    if st.blocks.len() <= i {
        st.blocks.resize(i + 1, None);
    }
    match &st.blocks[i] {
        Some(prev) => {
            let same = match prev.as_ref() {
                Entry::Built(b) => b.same(
                    n,
                    m,
                    mark,
                    bits,
                    predecessor,
                    edges,
                    extra,
                    spelling,
                    inline16,
                    lens,
                ),
                Entry::Refused => false,
            };
            if !same {
                st.conflicts += 1;
            }
        }
        None => st.blocks[i] = Some(entry),
    }
    FROZEN.mark_dirty();
}

pub(crate) fn record_refused(index: u64) {
    let mut g = STORE.write().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(Store::default);
    let entry = match &st.refused {
        Some(e) => e.clone(),
        None => {
            let e = Arc::new(Entry::Refused);
            st.bytes += std::mem::size_of::<Entry>() as u64;
            st.refused = Some(e.clone());
            e
        }
    };
    let i = index as usize;
    if st.blocks.len() <= i {
        st.blocks.resize(i + 1, None);
    }
    match &st.blocks[i] {
        Some(prev) if !matches!(prev.as_ref(), Entry::Refused) => st.conflicts += 1,
        Some(_) => {}
        None => st.blocks[i] = Some(entry),
    }
    FROZEN.mark_dirty();
}

pub(crate) enum Replay<R> {
    Built(R),
    Refused,
    Miss,
}

/// Zero-copy borrowed construction hand-over: borrows `&Built` straight from the lock-free
/// frozen store (0 bytes copied) and invokes `f(&Built)`.
pub(crate) fn with_built<R>(index: u64, n: u32, f: impl FnOnce(&Built) -> R) -> Replay<R> {
    let res = FROZEN.with(&TLS, |blocks| {
        let entry = blocks.get(index as usize).and_then(|b| b.as_ref());
        match entry {
            None => Replay::Miss,
            Some(e) => match e.as_ref() {
                Entry::Refused => {
                    REFUSED_REPLAYED.fetch_add(1, Ordering::Relaxed);
                    Replay::Refused
                }
                Entry::Built(b) => {
                    debug_assert_eq!(b.n, n);
                    REPLAYED.fetch_add(1, Ordering::Relaxed);
                    Replay::Built(f(b))
                }
            },
        }
    });
    res.unwrap_or(Replay::Miss)
}
