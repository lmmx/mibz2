//! Research only (`ideal-crossing`): the 83.88 ms oracle-crossing 2x2 on top of the
//! construction oracle `C` (`research/composition-probes/oracle-crossing-2x2/`).
//!
//! With scanning and construction ideal, the four-lane walk still chases each segment's forward
//! links and assembles its 4 KiB slabs, tails and chunk permutation into the block. This oracle
//! records, outside the clock during `construction`'s `Record` pass, two quantities per
//! four-lane block and supplies them to the timed `Replay` walk:
//!
//! - (a) [`Arm::Codes`]: each segment's code IDs in traversal order (no forward-link loads);
//! - (b) [`Arm::Spans`]: each segment's exact final pre-RLE1 destination span (no slabs, tails,
//!   chunk permutation or backward shift: lanes write straight into the block buffer);
//! - (c) [`Arm::Both`]: both;
//! - [`Arm::Vendored`]: the probe's own copy of the shipped walk with nothing supplied (the
//!   vendoring control), beside [`Arm::Shipped`] (the shipped `lanes::walk`, the joint `SC` arm).
//!
//! The supplied information is derived from the recorded built structures alone, so it is
//! shared with the construction store's deduplication. Never on a production path.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};

/// Segments per four-lane block (the shipped walk's anchors)
pub(crate) const SEGMENTS: usize = 16;
/// The span start of a segment that is not on the marked row's cycle (its bytes are not kept)
pub(crate) const OFF_CYCLE: u32 = u32::MAX;

/// What a four-lane block's timed replay walk is given
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Arm {
    /// the shipped `lanes::walk` (the unchanged joint control)
    Shipped = 0,
    /// the probe's copy of the shipped walk, nothing supplied (vendoring control)
    Vendored = 1,
    /// (a) each segment's code IDs in traversal order
    Codes = 2,
    /// (b) each segment's exact final pre-RLE1 destination span
    Spans = 3,
    /// (c) both
    Both = 4,
}

impl Arm {
    pub const ALL: [Arm; 5] = [
        Arm::Shipped,
        Arm::Vendored,
        Arm::Codes,
        Arm::Spans,
        Arm::Both,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Arm::Shipped => "shipped",
            Arm::Vendored => "vendored",
            Arm::Codes => "codes",
            Arm::Spans => "spans",
            Arm::Both => "both",
        }
    }

    pub fn parse(s: &str) -> Option<Arm> {
        Arm::ALL.into_iter().find(|a| a.name() == s)
    }

    fn of(v: u8) -> Arm {
        match v {
            1 => Arm::Vendored,
            2 => Arm::Codes,
            3 => Arm::Spans,
            4 => Arm::Both,
            _ => Arm::Shipped,
        }
    }

    /// Whether the walk reads the forward links (and so needs the edge scratch copy)
    pub(crate) fn chases(self) -> bool {
        matches!(self, Arm::Shipped | Arm::Vendored | Arm::Spans)
    }
}

/// The information supplied for one four-lane block, derived from its built structures.
pub(crate) struct Crossing {
    /// segment `k`'s code IDs are `codes[seg_off[k]..seg_off[k + 1]]`, in traversal order
    pub(crate) seg_off: [u32; SEGMENTS + 1],
    pub(crate) codes: Box<[u32]>,
    /// segment `k`'s destination `[start, start + len)` in the block's pre-RLE1 bytes
    /// (`start == OFF_CYCLE` off the marked row's cycle)
    pub(crate) span_start: [u32; SEGMENTS],
    pub(crate) span_len: [u32; SEGMENTS],
    /// the marked row's cycle in bytes (the block is this, repeated to `n`)
    pub(crate) cycle_bytes: u32,
}

impl Crossing {
    pub(crate) fn byte_size(&self) -> u64 {
        (std::mem::size_of::<Crossing>() + self.codes.len() * std::mem::size_of::<u32>()) as u64
    }
}

static ARM: AtomicU8 = AtomicU8::new(Arm::Shipped as u8);
/// Whether a walk that reads no forward links skips the edge scratch copy it would never read
/// (research/composition-probes/oracle-crossing-nocopy). Allocation and growth are unchanged.
static SKIP_UNREAD_COPY: AtomicBool = AtomicBool::new(false);

/// Skip (or keep) the edge scratch copy for arms whose walk does not chase forward links, for
/// decodes started from now on. Arms that chase always copy.
pub fn set_skip_unread_copy(skip: bool) {
    SKIP_UNREAD_COPY.store(skip, Ordering::SeqCst);
}

/// Whether the unread scratch copy is skipped
pub fn skip_unread_copy() -> bool {
    SKIP_UNREAD_COPY.load(Ordering::SeqCst)
}

static TRACED: AtomicU64 = AtomicU64::new(0);
static TRACE_REFUSED: AtomicU64 = AtomicU64::new(0);
static SUPPLIED: AtomicU64 = AtomicU64::new(0);
static MISSING: AtomicU64 = AtomicU64::new(0);
static BAD: AtomicU64 = AtomicU64::new(0);
static GROWN_BYTES: AtomicU64 = AtomicU64::new(0);
static GROW_NS: AtomicU64 = AtomicU64::new(0);
static STORE_BYTES: AtomicU64 = AtomicU64::new(0);

/// Choose the four-lane replay walk for decodes started from now on.
pub fn set_arm(a: Arm) {
    ARM.store(a as u8, Ordering::SeqCst);
}

/// The replay walk now chosen.
#[inline]
pub fn arm() -> Arm {
    Arm::of(ARM.load(Ordering::Relaxed))
}

/// Counters since the last call (and reset).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// record: four-lane blocks whose supplied information was derived
    pub traced: u64,
    /// record: four-lane blocks the shipped walk would itself abandon (none supplied)
    pub trace_refused: u64,
    /// replay: four-lane blocks walked by a non-shipped arm with the information supplied
    pub supplied: u64,
    /// replay: four-lane blocks a non-shipped arm found without supplied information
    pub missing: u64,
    /// replay: supplied walks that found the information inconsistent (fell back)
    pub bad: u64,
    /// replay: bytes the direct-to-destination walks had to grow (zero-fill) the block buffer by
    pub grown_bytes: u64,
    /// replay: summed worker nanoseconds spent growing (zero-filling) the block buffer
    pub grow_ns: u64,
    /// record: bytes of supplied information added to the construction store (distinct entries)
    pub store_bytes: u64,
}

pub fn take_stats() -> Stats {
    Stats {
        traced: TRACED.swap(0, Ordering::SeqCst),
        trace_refused: TRACE_REFUSED.swap(0, Ordering::SeqCst),
        supplied: SUPPLIED.swap(0, Ordering::SeqCst),
        missing: MISSING.swap(0, Ordering::SeqCst),
        bad: BAD.swap(0, Ordering::SeqCst),
        grown_bytes: GROWN_BYTES.swap(0, Ordering::SeqCst),
        grow_ns: GROW_NS.swap(0, Ordering::SeqCst),
        store_bytes: STORE_BYTES.load(Ordering::SeqCst),
    }
}

/// Forget the store's byte count (with `construction::clear_store`).
pub fn clear_store_bytes() {
    STORE_BYTES.store(0, Ordering::SeqCst);
}

pub(crate) fn count_traced(ok: bool) {
    if ok {
        TRACED.fetch_add(1, Ordering::Relaxed);
    } else {
        TRACE_REFUSED.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn count_supplied() {
    SUPPLIED.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_missing() {
    MISSING.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_bad() {
    BAD.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn count_grown(bytes: u64, ns: u64) {
    if bytes > 0 {
        GROWN_BYTES.fetch_add(bytes, Ordering::Relaxed);
        GROW_NS.fetch_add(ns, Ordering::Relaxed);
    }
}

pub(crate) fn count_store_bytes(bytes: u64) {
    STORE_BYTES.fetch_add(bytes, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_names_round_trip() {
        for a in Arm::ALL {
            assert_eq!(Arm::parse(a.name()), Some(a));
            assert_eq!(Arm::of(a as u8), a);
        }
        assert_eq!(Arm::parse("other"), None);
        assert!(Arm::Spans.chases() && !Arm::Codes.chases() && !Arm::Both.chases());
    }
}
