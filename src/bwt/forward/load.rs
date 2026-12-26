//! Whether a block takes the forward table: how much the fallback's tables crowd the shared cache
//! just now.
//!
//! The forward table costs more instructions than the ordinary one and has half its bytes, so it
//! pays once enough fallback inversions run together to push each other out of the shared cache.
//! That is not the thread count asked. At 10 threads the readers run six workers and
//! `decode_parallel` seven, some may be on blocks that another kernel takes, and a worker is in
//! its inversion for only part of a block. So each fallback inversion adds its rows to one
//! process-wide sum while it runs, whichever API or decoder it serves, and a block reads that sum
//! as its MTF front begins. The front then counts the tiles the forward table needs, or leaves
//! them out, which costs an ordinary block nothing.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The rows inverted by the fallback at once, with this block's own (its stream's block size),
/// from which it takes the forward table: four full blocks, whose ordinary tables hold 14.4 MB. A
/// decode that keeps three workers or fewer on the fallback never reaches it.
///
/// This is a calibration for one cost of the two tables, one set of worker counts and one cache.
/// The worker-count sweep measures it again whenever one of them may have moved (docs/RELEASING.md
/// section 5c), against its neighbours and against no forward table at all.
pub const CROSSOVER_ROWS: usize = 3_150_000;

static ROWS: AtomicUsize = AtomicUsize::new(0);
/// (the library's own tests always take the forward table, to reach it in every suite)
static CROSSOVER: AtomicUsize = AtomicUsize::new(if cfg!(test) { 0 } else { CROSSOVER_ROWS });

/// Bench arms and tests: another crossover for this process (0 always takes the forward table,
/// `usize::MAX` never)
pub fn set_crossover(rows: usize) {
    CROSSOVER.store(rows, Relaxed);
}

#[cfg(test)]
thread_local! {
    /// The crossover of this thread's blocks, in place of the process's
    pub(crate) static AT: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Whether a block of at most `rows` rows, about to be decoded, takes the forward table. (Relaxed:
/// a sum read a little early or late changes the table, never the bytes)
pub(crate) fn crosses(rows: usize) -> bool {
    let at = CROSSOVER.load(Relaxed);
    #[cfg(test)]
    let at = AT.get().unwrap_or(at);
    rows >= super::NMIN && ROWS.load(Relaxed).saturating_add(rows) >= at
}

/// One running inversion's rows in the sum, taken out when it ends or unwinds
pub(crate) struct Load(usize);

/// Counts an inversion of `rows` rows for as long as the result lives
pub(crate) fn enter(rows: usize) -> Load {
    ROWS.fetch_add(rows, Relaxed);
    Load(rows)
}

impl Drop for Load {
    fn drop(&mut self) {
        ROWS.fetch_sub(self.0, Relaxed);
    }
}
