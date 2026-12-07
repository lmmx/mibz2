//! Research only (`ideal-mtf-shape`): the supplied run shape of decoder-composition lead 6a
//! (research/composition-probes/mtf-rle2-handoff-split/), arm (ii) of the MTF/RLE2 handoff split.
//!
//! In `Record`, every run-route block's [`Shape`](crate::runs::shape::Shape) (each literal's
//! rank and its run's width, and the opening run's width) is taken from its symbols outside the
//! clock, beside the real `runs::front`, and both shape kernels are checked against `front`'s
//! records, counts and rows; a block whose shape does not reproduce them exactly is counted
//! `bad` and not stored. In `Replay`, a run-route block's MTF/RLE2 stage is
//! [`front_shape`](crate::runs::shape::front_shape) on its stored shape: the labels, list
//! updates and record writes run for real, the RUNA/RUNB tokens are read only with
//! [`set_read_tokens`]. Entering `Replay` freezes the store into the lock-free `OnceLock`
//! snapshot; repeated blocks share one entry.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, RwLock};

use super::frozen::FrozenSlot;
use super::Mode;
use crate::block::Symbols;
use crate::runs::shape::{front_shape, labelled, shape_of, Shape};
use crate::runs::Runs;
use crate::{ErrorKind, Kernels};

static MODE: AtomicU8 = AtomicU8::new(Mode::Real as u8);
static TOKENS: AtomicBool = AtomicBool::new(false);
static LABELLED: AtomicBool = AtomicBool::new(false);
static SHAPED: AtomicU64 = AtomicU64::new(0);
static MISSING: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
static BAD: AtomicU64 = AtomicU64::new(0);

/// Switch the shape oracle's mode for decodes started from now on (`Replay` freezes the store)
pub fn set_mode(m: Mode) {
    if m == Mode::Replay {
        FROZEN.freeze(|| {
            let g = STORE.read().unwrap_or_else(|e| e.into_inner());
            let st = g.as_ref()?;
            (!st.blocks.is_empty()).then(|| st.blocks.clone().into_boxed_slice())
        });
    }
    MODE.store(m as u8, Ordering::SeqCst);
}

/// The mode now set
#[inline]
pub fn mode() -> Mode {
    Mode::of(MODE.load(Ordering::Relaxed))
}

/// Whether `Replay` streams each block's RUNA/RUNB tokens before consuming its shape
pub fn set_read_tokens(on: bool) {
    TOKENS.store(on, Ordering::SeqCst);
}

/// Whether `Replay` consumes each block's labelled shape (bytes in place of ranks: no list
/// updates) in place of its shape (perpass's labelled arm)
pub fn set_labelled(on: bool) {
    LABELLED.store(on, Ordering::SeqCst);
}

/// What the oracle did since the last call (and reset)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// blocks whose MTF/RLE2 stage consumed a supplied shape
    pub shaped: u64,
    /// run-route blocks in `Replay` with no stored shape (the real front ran)
    pub missing: u64,
    /// shapes refused in `Replay` (token count differing, or a kernel bound): the real front ran
    pub refused: u64,
    /// blocks in `Record` whose shape did not reproduce `front`'s records exactly (not stored)
    pub bad: u64,
}

/// The counters since the last call, and zeroed
pub fn take_stats() -> Stats {
    Stats {
        shaped: SHAPED.swap(0, Ordering::SeqCst),
        missing: MISSING.swap(0, Ordering::SeqCst),
        refused: REFUSED.swap(0, Ordering::SeqCst),
        bad: BAD.swap(0, Ordering::SeqCst),
    }
}

#[derive(Default)]
struct Store {
    blocks: Vec<Option<Pair>>,
    distinct: HashMap<Arc<Shape>, Arc<Shape>>,
    bytes: u64,
    entries: u64,
    long: u64,
    conflicts: u64,
}

/// a block's shape and its labelled form
type Pair = (Arc<Shape>, Arc<Shape>);

type Snapshot = Box<[Option<Pair>]>;

static STORE: RwLock<Option<Store>> = RwLock::new(None);
static FROZEN: FrozenSlot<Snapshot> = FrozenSlot::new();

thread_local! {
    static TLS: RefCell<(u64, Option<Arc<Snapshot>>)> = const { RefCell::new((0, None)) };
    static CHECK: RefCell<Runs> = RefCell::new(Runs::default());
}

/// Empty the store and invalidate any frozen snapshot
pub fn clear_store() {
    *STORE.write().unwrap_or_else(|e| e.into_inner()) = Some(Store::default());
    FROZEN.invalidate();
}

/// The store: (blocks indexed, distinct shapes, their bytes, their literal entries, their long
/// widths, conflicts, blocks missing below the last indexed)
pub fn store_size() -> (u64, u64, u64, u64, u64, u64, u64) {
    let g = STORE.read().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map_or((0, 0, 0, 0, 0, 0, 0), |s| {
        (
            s.blocks.len() as u64,
            s.distinct.len() as u64,
            s.bytes,
            s.entries,
            s.long,
            s.conflicts,
            s.blocks.iter().filter(|b| b.is_none()).count() as u64,
        )
    })
}

/// Whether two run sets are the same records, counts, per-byte records and rows
fn same(a: &Runs, b: &Runs) -> bool {
    let (ra, ca, pa) = a.snapshot();
    let (rb, cb, pb) = b.snapshot();
    ra == rb && ca == cb && pa == pb
}

/// `Record`: block `index`'s shape from its symbols, beside `front`'s records `r` for `n` rows;
/// stored only if both shape kernels reproduce `r` and `n` exactly (otherwise counted `bad`)
pub(crate) fn record(index: u64, b: &Symbols, n: usize, r: &Runs, k: Kernels) {
    let sh = {
        #[cfg(feature = "scan-oracle")]
        {
            crate::scan_oracle::with_syms(b, |syms| shape_of(b, syms))
        }
        #[cfg(not(feature = "scan-oracle"))]
        {
            shape_of(b, &b.syms)
        }
    };
    let lab = sh.as_ref().map(|sh| labelled(b, sh));
    let ok = sh.as_ref().zip(lab.as_ref()).is_some_and(|(sh, lab)| {
        CHECK.with(|c| {
            let mut c = c.borrow_mut();
            [sh, lab].into_iter().all(|s| {
                let fast = front_shape(b, s, None, &mut c, k) == Ok(n) && same(&c, r);
                let scalar =
                    front_shape(b, s, None, &mut c, Kernels::scalar()) == Ok(n) && same(&c, r);
                fast && scalar
            })
        })
    });
    let (Some(sh), Some(lab)) = (sh.filter(|_| ok), lab) else {
        BAD.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let mut g = STORE.write().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(Store::default);
    let sh = Arc::new(sh);
    let entry: Pair = match st.distinct.get_key_value(&sh) {
        Some((e, l)) => (Arc::clone(e), Arc::clone(l)),
        None => {
            st.bytes += sh.byte_size();
            st.entries += sh.lits.len() as u64;
            st.long += sh.long.len() as u64;
            let lab = Arc::new(lab);
            st.distinct.insert(Arc::clone(&sh), Arc::clone(&lab));
            (sh, lab)
        }
    };
    let i = index as usize;
    if st.blocks.len() <= i {
        st.blocks.resize(i + 1, None);
    }
    match &st.blocks[i] {
        Some(prev) if *prev.0 != *entry.0 => st.conflicts += 1,
        Some(_) => {}
        None => st.blocks[i] = Some(entry),
    }
    FROZEN.mark_dirty();
}

/// `Replay`: block `index`'s MTF/RLE2 stage from its stored shape into `r`, or `None` (with
/// `r` untouched by any result) where the real front must run: no shape stored, or the shape
/// refused
pub(crate) fn supply(
    index: u64,
    b: &Symbols,
    r: &mut Runs,
    k: Kernels,
) -> Option<Result<usize, ErrorKind>> {
    let tokens = TOKENS.load(Ordering::Relaxed);
    let lab = LABELLED.load(Ordering::Relaxed);
    let res = FROZEN.with(&TLS, |blocks| {
        let pair = blocks.get(index as usize)?.as_ref()?;
        let sh = if lab { &pair.1 } else { &pair.0 };
        Some(if tokens {
            #[cfg(feature = "scan-oracle")]
            {
                crate::scan_oracle::with_syms(b, |syms| front_shape(b, sh, Some(syms), r, k))
            }
            #[cfg(not(feature = "scan-oracle"))]
            {
                front_shape(b, sh, Some(&b.syms), r, k)
            }
        } else {
            front_shape(b, sh, None, r, k)
        })
    });
    match res.flatten() {
        None => {
            MISSING.fetch_add(1, Ordering::Relaxed);
            None
        }
        Some(Err(ErrorKind::Internal(_))) => {
            REFUSED.fetch_add(1, Ordering::Relaxed);
            None
        }
        Some(res) => {
            SHAPED.fetch_add(1, Ordering::Relaxed);
            Some(res)
        }
    }
}
