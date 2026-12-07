//! (research only, `ideal-crossing`) Lead 6b: choosing the output origin after RLE1
//! (docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md;
//! research/composition-probes/rle1-output-origin/).
//!
//! In the late-origin arms a four-lane block walked by a supplied-information arm
//! (`super::crossing`) is spelled at [`PAD`] bytes into its own buffer, its RLE1 is undone with
//! the output's first byte chosen only then (`rle::unrle_late_origin`), and the block's decoded
//! bytes are `buf[start..]`. The start travels with the buffer to the reader (`parallel.rs`),
//! whose cursor begins there. Every other block, and every arm with [`Origin::Zero`], decodes as
//! before, from byte zero.
//!
//! - [`Origin::Zero`]: the existing finish (arm A);
//! - [`Origin::Supplied`]: the start recorded for the block in the record pass is supplied as a
//!   gap hint; the finish still finds the runs, guards every store against unread input and
//!   falls back exactly where the hint is short (arm B);
//! - [`Origin::Late`]: the start is `PAD - H` from the finish's own run list (arm C).

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::RwLock;

/// The bytes reserved ahead of a late-origin block's spelling: RLE1's largest prefix growth
/// that the late choice absorbs without moving the spelling (two maximal runs give 508, so
/// larger peaks take the existing finish on the intact spelling)
pub const PAD: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Origin {
    Zero = 0,
    Supplied = 1,
    Late = 2,
}

impl Origin {
    pub const ALL: [Origin; 3] = [Origin::Zero, Origin::Supplied, Origin::Late];

    pub fn name(self) -> &'static str {
        match self {
            Origin::Zero => "zero",
            Origin::Supplied => "supplied",
            Origin::Late => "late",
        }
    }

    pub fn parse(s: &str) -> Option<Origin> {
        Origin::ALL.into_iter().find(|o| o.name() == s)
    }

    fn of(v: u8) -> Origin {
        match v {
            1 => Origin::Supplied,
            2 => Origin::Late,
            _ => Origin::Zero,
        }
    }
}

static ORIGIN: AtomicU8 = AtomicU8::new(Origin::Zero as u8);

/// Choose how supplied-information four-lane blocks place their output, for decodes started
/// from now on
pub fn set_origin(o: Origin) {
    ORIGIN.store(o as u8, Ordering::SeqCst);
}

#[inline]
pub fn origin() -> Origin {
    Origin::of(ORIGIN.load(Ordering::Relaxed))
}

/// No recorded start for a block
const NONE: u16 = u16::MAX;

/// The record pass's gap (RLE1's peak prefix growth H, capped at `NONE - 1`) by block place
static GAPS: RwLock<Vec<u16>> = RwLock::new(Vec::new());

/// Forget every recorded gap
pub fn clear_gaps() {
    GAPS.write().unwrap_or_else(|e| e.into_inner()).clear();
}

/// The bytes the recorded gaps occupy as packed u16 values (one per recorded block)
pub fn recorded_gap_bytes() -> u64 {
    let g = GAPS.read().unwrap_or_else(|e| e.into_inner());
    2 * g.iter().filter(|&&v| v != NONE).count() as u64
}

pub(crate) fn record_gap(place: u64, h: usize) {
    let mut g = GAPS.write().unwrap_or_else(|e| e.into_inner());
    let i = place as usize;
    if g.len() <= i {
        g.resize(i + 1, NONE);
    }
    g[i] = h.min(usize::from(NONE - 1)) as u16;
}

pub(crate) fn recorded_gap(place: u64) -> Option<usize> {
    let g = GAPS.read().unwrap_or_else(|e| e.into_inner());
    match g.get(place as usize) {
        Some(&v) if v != NONE => Some(usize::from(v)),
        _ => None,
    }
}

thread_local! {
    /// The pad the walk left ahead of the block it just spelled (0: spelled from byte zero)
    static SPELLED_AT: Cell<usize> = const { Cell::new(0) };
    /// The start of the block this worker just decoded, for the reader (0: byte zero)
    static START: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn set_spelled_at(pad: usize) {
    SPELLED_AT.with(|c| c.set(pad));
}

pub(crate) fn take_spelled_at() -> usize {
    SPELLED_AT.with(|c| c.replace(0))
}

pub(crate) fn set_start(start: usize) {
    START.with(|c| c.set(start));
}

/// The start of the block this thread just decoded (and reset)
pub(crate) fn take_start() -> usize {
    START.with(|c| c.replace(0))
}

static PADDED: AtomicU64 = AtomicU64::new(0);
static FALLBACK: AtomicU64 = AtomicU64::new(0);
static GUARD_TRIPS: AtomicU64 = AtomicU64::new(0);
static GAP_MISSING: AtomicU64 = AtomicU64::new(0);
static GAP_SUPPLIED: AtomicU64 = AtomicU64::new(0);
static ZERO_PEAK: AtomicU64 = AtomicU64::new(0);
static PREFIX_MOVED: AtomicU64 = AtomicU64::new(0);
static LITERAL_MOVED: AtomicU64 = AtomicU64::new(0);
static NORMALIZED: AtomicU64 = AtomicU64::new(0);
static OFFSET_DELIVERED: AtomicU64 = AtomicU64::new(0);
static OFFSET_LENT: AtomicU64 = AtomicU64::new(0);

/// Counters since the last call (and reset)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// blocks spelled at `PAD` and finished by the late-origin finish
    pub padded: u64,
    /// late-origin blocks whose gap exceeded `PAD`: the existing finish ran on the intact
    /// spelling after it was moved down to byte zero (charged: a full copy)
    pub fallback: u64,
    /// supplied gaps found short by the store guard: finished out of place from that token
    pub guard_trips: u64,
    /// `Supplied` blocks with no recorded gap (the finish computed H itself)
    pub gap_missing: u64,
    /// `Supplied` blocks given a recorded gap
    pub gap_supplied: u64,
    /// late-origin blocks with H = 0 (their spelling already begins at the returned start)
    pub zero_peak: u64,
    /// literal bytes the late-origin finish moved before the first run
    pub prefix_moved: u64,
    /// literal bytes the late-origin finish moved in all (non-self moves' source lengths)
    pub literal_moved: u64,
    /// blocks handed to `read_block` with a nonzero start (normalized by a copy)
    pub normalized: u64,
    /// blocks delivered to the reader with a nonzero start
    pub offset_delivered: u64,
    /// (lead 9) blocks lent whole by `read_block_at` with a nonzero start (no copy)
    pub offset_lent: u64,
}

pub fn take_stats() -> Stats {
    Stats {
        padded: PADDED.swap(0, Ordering::SeqCst),
        fallback: FALLBACK.swap(0, Ordering::SeqCst),
        guard_trips: GUARD_TRIPS.swap(0, Ordering::SeqCst),
        gap_missing: GAP_MISSING.swap(0, Ordering::SeqCst),
        gap_supplied: GAP_SUPPLIED.swap(0, Ordering::SeqCst),
        zero_peak: ZERO_PEAK.swap(0, Ordering::SeqCst),
        prefix_moved: PREFIX_MOVED.swap(0, Ordering::SeqCst),
        literal_moved: LITERAL_MOVED.swap(0, Ordering::SeqCst),
        normalized: NORMALIZED.swap(0, Ordering::SeqCst),
        offset_delivered: OFFSET_DELIVERED.swap(0, Ordering::SeqCst),
        offset_lent: OFFSET_LENT.swap(0, Ordering::SeqCst),
    }
}

pub(crate) fn count_padded() {
    PADDED.fetch_add(1, Ordering::Relaxed);
}
pub(crate) fn count_fallback() {
    FALLBACK.fetch_add(1, Ordering::Relaxed);
}
pub(crate) fn count_guard_trip() {
    GUARD_TRIPS.fetch_add(1, Ordering::Relaxed);
}
pub(crate) fn count_gap(supplied: bool) {
    if supplied {
        GAP_SUPPLIED.fetch_add(1, Ordering::Relaxed);
    } else {
        GAP_MISSING.fetch_add(1, Ordering::Relaxed);
    }
}
pub(crate) fn count_zero_peak() {
    ZERO_PEAK.fetch_add(1, Ordering::Relaxed);
}
pub(crate) fn count_late_moves(prefix: u64, literal: u64) {
    PREFIX_MOVED.fetch_add(prefix, Ordering::Relaxed);
    LITERAL_MOVED.fetch_add(literal, Ordering::Relaxed);
}
pub(crate) fn count_normalized() {
    NORMALIZED.fetch_add(1, Ordering::Relaxed);
}
pub(crate) fn count_offset_delivered() {
    OFFSET_DELIVERED.fetch_add(1, Ordering::Relaxed);
}
pub(crate) fn count_offset_lent() {
    OFFSET_LENT.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_names_round_trip() {
        for o in Origin::ALL {
            assert_eq!(Origin::parse(o.name()), Some(o));
            assert_eq!(Origin::of(o as u8), o);
        }
        assert_eq!(Origin::parse("other"), None);
    }
}
