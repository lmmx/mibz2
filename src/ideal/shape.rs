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
    distinct: HashMap<Arc<Shape>, ()>,
    /// the labelled shapes, shared apart: a labelled shape depends on the block's bytes in use
    /// (`seq_to_unseq`) as well as its shape, so two blocks of one shape may label it differently
    ldistinct: HashMap<Arc<Shape>, ()>,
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
    let sh = match st.distinct.get_key_value(&sh) {
        Some((e, _)) => Arc::clone(e),
        None => {
            st.bytes += sh.byte_size();
            st.entries += sh.lits.len() as u64;
            st.long += sh.long.len() as u64;
            st.distinct.insert(Arc::clone(&sh), ());
            sh
        }
    };
    let lab = Arc::new(lab);
    let lab = match st.ldistinct.get_key_value(&lab) {
        Some((e, _)) => Arc::clone(e),
        None => {
            st.ldistinct.insert(Arc::clone(&lab), ());
            lab
        }
    };
    let entry: Pair = (sh, lab);
    let i = index as usize;
    if st.blocks.len() <= i {
        st.blocks.resize(i + 1, None);
    }
    match &st.blocks[i] {
        Some(prev) if *prev.0 != *entry.0 || *prev.1 != *entry.1 => st.conflicts += 1,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Two blocks of one shape whose bytes in use differ: each block's replay, plain and
    /// labelled, gives its own records (the labelled forms must not be shared between them)
    #[test]
    fn shared_shape_different_bytes_replays_each_blocks_records() {
        let syms: Vec<u16> = vec![1, 0, 2, 3, 0, 4, 1, 2, 3, 3, 0, 0, 2, 7];
        let mut a = Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: std::array::from_fn(|i| i as u8),
            syms: syms.clone(),
            eob: 7,
            max_len: 1000,
        };
        let mut b = Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: std::array::from_fn(|i| (255 - i) as u8),
            syms,
            eob: 7,
            max_len: 1000,
        };
        let k = Kernels::detect();
        clear_store();
        let mut want = Vec::new();
        for (i, blk) in [&mut a, &mut b].into_iter().enumerate() {
            let mut r = Runs::default();
            let n = crate::runs::front(blk, &mut r, k).unwrap();
            record(i as u64, blk, n, &r, k);
            want.push((n, r));
        }
        assert_eq!(take_stats().bad, 0);
        let (_, distinct, ..) = store_size();
        assert_eq!(distinct, 1, "one shape shared by both blocks");
        set_mode(Mode::Replay);
        for lab in [false, true] {
            set_labelled(lab);
            for (i, blk) in [&a, &b].into_iter().enumerate() {
                let mut r = Runs::default();
                let got = supply(i as u64, blk, &mut r, k).unwrap();
                assert_eq!(got, Ok(want[i].0), "block {i} labelled {lab}");
                assert!(same(&r, &want[i].1), "block {i} labelled {lab}: records");
            }
        }
        set_labelled(false);
        set_mode(Mode::Real);
        clear_store();
    }
}
