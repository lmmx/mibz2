//! Research overlay only (direct-route-wall-ledger): the shipped `attempt_budget`
//! with phase timestamps, each worker's job timeline and per-thread rusage, and an
//! optional MADV_HUGEPAGE arm on the demand-zero destination. Never a production path.

use super::super::{candidates, Decode, State, MAX_OUTPUT, MAX_WORKERS};
use super::budget;
use std::sync::OnceLock;
use std::time::Instant;

static T0: OnceLock<Instant> = OnceLock::new();

/// Nanoseconds since the first call in this process.
pub fn now() -> u64 {
    T0.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

pub use crate::ledger_ffi::Usage;

#[derive(Debug, Default)]
pub struct Report {
    /// now() at entry, after candidates, after budget, after allocation, after the
    /// epoch joined, after truncate + shrink.
    pub marks: [u64; 6],
    pub workers: usize,
    pub capacity: usize,
    pub blocks: usize,
    /// Per worker: (kind 0 plan / 1 finish / 2 take, block or bytes, start, end).
    pub events: Vec<Vec<(u8, u32, u64, u64)>>,
    pub usage: Vec<Usage>,
    pub madvise_rc: i32,
}

/// `attempt_budget` exactly, plus the ledger. `huge` advises the 2 MiB-aligned
/// interior of the destination MADV_HUGEPAGE before any worker touches it.
pub fn attempt(data: &[u8], workers: usize, huge: bool) -> Option<(Vec<u8>, Report)> {
    let mut rep = Report::default();
    rep.marks[0] = now();
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    rep.marks[1] = now();
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > MAX_OUTPUT {
        return None;
    }
    rep.marks[2] = now();
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    if huge {
        let p = dst.as_mut_ptr() as usize;
        let lo = (p + (2 << 20) - 1) & !((2 << 20) - 1);
        let hi = (p + dst.len()) & !((2 << 20) - 1);
        if hi > lo {
            rep.madvise_rc = crate::ledger_ffi::advise_huge(&dst[lo - p..hi - p]);
        }
    }
    rep.marks[3] = now();
    decode.decoders.resize_with(shape.workers, Default::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;
    rep.marks[4] = now();
    if state.need != 0 {
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
    dst.truncate(len);
    dst.shrink_to_fit();
    rep.marks[5] = now();
    rep.workers = shape.workers;
    rep.capacity = shape.capacity;
    rep.blocks = bits.len();
    for d in &mut decode.decoders {
        rep.events.push(std::mem::take(&mut d.events));
        rep.usage.push(d.usage);
    }
    Some((dst, rep))
}
