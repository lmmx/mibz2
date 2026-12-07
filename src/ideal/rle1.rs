//! Research only (`ideal-rle1`): factor R (target T6) of the ideal-parts matrix.
//!
//! Records each block's final decoded bytes (after RLE1 expansion and CRC verification) by block
//! index during a `Record` pass, sharing repeated blocks across streams. In `Replay`, emission
//! still runs in full, RLE1 expansion and the block CRC are skipped completely, and the
//! recorded final bytes are copied once (charged to the handover) into the block's output
//! buffer handed to the in-order reader.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, RwLock};

use super::{Fnv1a, Mode};

static MODE: AtomicU8 = AtomicU8::new(Mode::Real as u8);
static EXECUTED: AtomicU64 = AtomicU64::new(0);
static REPLAYED: AtomicU64 = AtomicU64::new(0);

/// Switch the RLE1/CRC/output oracle's mode for decodes started from now on
pub fn set_mode(m: Mode) {
    MODE.store(m as u8, Ordering::SeqCst);
}

/// The mode now set
pub fn mode() -> Mode {
    Mode::of(MODE.load(Ordering::Relaxed))
}

struct Entry {
    bytes: Box<[u8]>,
}

impl Entry {
    fn same(&self, bytes: &[u8]) -> bool {
        *self.bytes == *bytes
    }

    fn byte_size(&self) -> u64 {
        std::mem::size_of::<Entry>() as u64 + self.bytes.len() as u64
    }
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = Fnv1a::new();
    h.bytes(&(bytes.len() as u64).to_le_bytes());
    h.bytes(bytes);
    h.finish()
}

#[derive(Default)]
struct Store {
    blocks: Vec<Option<Arc<Entry>>>,
    distinct: HashMap<u64, Vec<Arc<Entry>>>,
    bytes: u64,
    conflicts: u64,
}

static STORE: RwLock<Option<Store>> = RwLock::new(None);

/// Empty the store
pub fn clear_store() {
    *STORE.write().unwrap_or_else(|e| e.into_inner()) = Some(Store::default());
}

/// The store: (blocks indexed, distinct entries, their bytes, conflicts, blocks missing below
/// the last indexed)
pub fn store_size() -> (u64, u64, u64, u64, u64) {
    let g = STORE.read().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map_or((0, 0, 0, 0, 0), |s| {
        (
            s.blocks.len() as u64,
            s.distinct.values().map(|v| v.len() as u64).sum(),
            s.bytes,
            s.conflicts,
            s.blocks.iter().filter(|b| b.is_none()).count() as u64,
        )
    })
}

/// Real RLE1 + CRC executions since the last call (and reset)
pub fn take_executed() -> u64 {
    EXECUTED.swap(0, Ordering::SeqCst)
}

/// Blocks whose final bytes were replayed since the last call (and reset)
pub fn take_replayed() -> u64 {
    REPLAYED.swap(0, Ordering::SeqCst)
}

pub(crate) fn count_executed() {
    EXECUTED.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn record(index: u64, bytes: &[u8]) {
    let h = hash_bytes(bytes);
    let mut g = STORE.write().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(Store::default);
    let found = st
        .distinct
        .get(&h)
        .and_then(|v| v.iter().find(|e| e.same(bytes)).cloned());
    let entry = found.unwrap_or_else(|| {
        let e = Arc::new(Entry {
            bytes: bytes.into(),
        });
        st.bytes += e.byte_size();
        st.distinct.entry(h).or_default().push(e.clone());
        e
    });
    let i = index as usize;
    if st.blocks.len() <= i {
        st.blocks.resize(i + 1, None);
    }
    match &st.blocks[i] {
        Some(prev) if !prev.same(bytes) => st.conflicts += 1,
        Some(_) => {}
        None => st.blocks[i] = Some(entry),
    }
}

fn lookup(index: u64) -> Option<Arc<Entry>> {
    let g = STORE.read().unwrap_or_else(|e| e.into_inner());
    g.as_ref()?.blocks.get(index as usize)?.clone()
}

/// Hand over block `index`'s recorded final bytes, replacing `out` (the run-records route,
/// where emission already wrote inverted bytes into `out`). Lock released before copying.
pub(crate) fn replay_replace(index: u64, out: &mut Vec<u8>) -> bool {
    if delivery() != Delivery::Bytes {
        return false;
    }
    let Some(entry) = lookup(index) else {
        return false;
    };
    // Keep upstream emission's writes to `out` observable before overwriting it.
    std::hint::black_box(out.as_slice());
    out.clear();
    out.extend_from_slice(&entry.bytes);
    REPLAYED.fetch_add(1, Ordering::Relaxed);
    true
}

/// Hand over block `index`'s recorded final bytes, appending to `out` (the column route,
/// where emission wrote into `ll` or `rle`). Lock released before copying.
pub(crate) fn replay_append(index: u64, inverted: &[u8], out: &mut Vec<u8>) -> bool {
    if delivery() != Delivery::Bytes {
        return false;
    }
    let Some(entry) = lookup(index) else {
        return false;
    };
    std::hint::black_box(inverted);
    out.extend_from_slice(&entry.bytes);
    REPLAYED.fetch_add(1, Ordering::Relaxed);
    true
}

// ---- Piece-summary delivery (lead 7, strand 1; decoder-composition--rle1-crc-piece-summary) ----
//
// The bytes replay above re-delivers the whole block, though the walk has already emitted it.
// The summary delivery carries only what the consumer lacks: the RLE1 run table that
// `find_runs` would produce on the emitted (inverted) bytes, and the CRC-32 the oracle computed
// from the block's decoded output (never the header's). In Replay the consumer expands RLE1
// from the table, with no run scan, into the same buffer the real path writes; the block CRC is
// either taken from the summary (`SummarySuppliedCrc`) or computed exactly as the real path
// computes it (`SummaryComputedCrc`, so that a comparison with the real path is earned by RLE1
// alone). The mismatch check against the header's CRC stays in both.

use crate::rle::Run;
use crate::{ErrorKind, Kernels};

/// What `Replay` delivers
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Delivery {
    /// the block's final bytes, copied from the store (the original R oracle)
    Bytes = 0,
    /// the run table and the oracle's CRC: no run scan, no CRC fold
    SummarySuppliedCrc = 1,
    /// the run table only: no run scan, the CRC computed as the real path computes it
    SummaryComputedCrc = 2,
}

impl Delivery {
    pub fn name(self) -> &'static str {
        match self {
            Delivery::Bytes => "bytes",
            Delivery::SummarySuppliedCrc => "summary-supplied-crc",
            Delivery::SummaryComputedCrc => "summary-computed-crc",
        }
    }

    fn of(v: u8) -> Delivery {
        match v {
            1 => Delivery::SummarySuppliedCrc,
            2 => Delivery::SummaryComputedCrc,
            _ => Delivery::Bytes,
        }
    }
}

static DELIVERY: AtomicU8 = AtomicU8::new(Delivery::Bytes as u8);

/// Choose what `Replay` delivers, for decodes started from now on
pub fn set_delivery(d: Delivery) {
    DELIVERY.store(d as u8, Ordering::SeqCst);
}

/// What `Replay` delivers now
pub fn delivery() -> Delivery {
    Delivery::of(DELIVERY.load(Ordering::Relaxed))
}

struct Summary {
    runs: Box<[Run]>,
    crc: u32,
}

#[derive(Default)]
struct Summaries {
    blocks: Vec<Option<Arc<Summary>>>,
    runs: u64,
    conflicts: u64,
}

static SUMMARIES: RwLock<Option<Summaries>> = RwLock::new(None);

/// Bytes a summary would take as a delivery: 6 a run (`u32` position, the byte, the extra
/// count) and 4 for the CRC
pub const SUMMARY_RUN_BYTES: u64 = 6;
pub const SUMMARY_BLOCK_BYTES: u64 = 4;

/// Empty the summary store
pub fn clear_summaries() {
    *SUMMARIES.write().unwrap_or_else(|e| e.into_inner()) = Some(Summaries::default());
}

/// The summary store: (blocks indexed, runs, delivery bytes at 6 a run and 4 a block,
/// conflicts, blocks missing below the last indexed)
pub fn summary_size() -> (u64, u64, u64, u64, u64) {
    let g = SUMMARIES.read().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map_or((0, 0, 0, 0, 0), |s| {
        let present = s.blocks.iter().filter(|b| b.is_some()).count() as u64;
        (
            s.blocks.len() as u64,
            s.runs,
            s.runs * SUMMARY_RUN_BYTES + present * SUMMARY_BLOCK_BYTES,
            s.conflicts,
            s.blocks.len() as u64 - present,
        )
    })
}

/// The runs of `inverted` as `rle::unrle` reads them (the scalar `find_runs`): Record only,
/// outside any timed pass
pub(crate) fn find_runs_for_record(inverted: &[u8]) -> Result<Vec<Run>, ErrorKind> {
    let n = inverted.len();
    let (mut runs, mut i) = (Vec::new(), 0usize);
    while i + 3 < n {
        let c = inverted[i];
        if inverted[i + 1] == c && inverted[i + 2] == c && inverted[i + 3] == c {
            let Some(&extra) = inverted.get(i + 4) else {
                return Err(ErrorKind::RunUnfinished);
            };
            runs.push((i as u32, c, extra));
            i += 5;
        } else {
            i += 1;
        }
    }
    Ok(runs)
}

/// Record block `index`'s summary: the runs of its inverted bytes and the CRC computed from
/// its decoded output
pub(crate) fn record_summary(index: u64, runs: &[Run], crc: u32) {
    let mut g = SUMMARIES.write().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(Summaries::default);
    let i = index as usize;
    if st.blocks.len() <= i {
        st.blocks.resize(i + 1, None);
    }
    match &st.blocks[i] {
        Some(prev) if (*prev.runs != *runs || prev.crc != crc) => st.conflicts += 1,
        Some(_) => {}
        None => {
            st.runs += runs.len() as u64;
            st.blocks[i] = Some(Arc::new(Summary {
                runs: runs.into(),
                crc,
            }));
        }
    }
}

fn lookup_summary(index: u64) -> Option<Arc<Summary>> {
    let g = SUMMARIES.read().unwrap_or_else(|e| e.into_inner());
    g.as_ref()?.blocks.get(index as usize)?.clone()
}

/// Whether `runs` can describe an `n`-byte inverted block: in order, each run's 5 bytes inside
/// it and not overlapping the next. A summary that fails this is not delivered.
fn fits(runs: &[Run], n: usize) -> bool {
    let mut next = 0usize;
    for &(j, _, _) in runs {
        let j = j as usize;
        if j < next || j + 5 > n {
            return false;
        }
        next = j + 5;
    }
    true
}

/// `inverted` with RLE1 undone by `runs`, appended to `out`
fn expand_append(inverted: &[u8], runs: &[Run], out: &mut Vec<u8>) {
    let mut src = 0usize;
    for &(j, c, extra) in runs {
        let j = j as usize;
        out.extend_from_slice(&inverted[src..j]);
        out.resize(out.len() + 4 + extra as usize, c);
        src = j + 5;
    }
    out.extend_from_slice(&inverted[src..]);
}

/// The 64 KiB tile `rle::unrle_in_place` takes its CRC in
const TILE: usize = 64 << 10;

/// `rle::unrle_in_place` with the run scan replaced by `runs` (which `fits` the block) and the
/// CRC taken on the same tiles when `crc` is given; returns that CRC
fn expand_in_place(
    buf: &mut Vec<u8>,
    runs: &[Run],
    stage: &mut Vec<u8>,
    crc: Option<Kernels>,
) -> Option<u32> {
    let n = buf.len();
    let Some(&(first, _, _)) = runs.first() else {
        return crc.map(|k| crate::crc::crc32(buf, k));
    };
    let (mut grown, mut shift) = (0isize, 0isize);
    for &(_, _, extra) in runs {
        grown += extra as isize - 1;
        shift = shift.max(grown);
    }
    let (shift, len) = (shift as usize, (n as isize + grown) as usize);
    if shift > n {
        std::mem::swap(buf, stage);
        buf.clear();
        expand_append(stage, runs, buf);
        return crc.map(|k| crate::crc::crc32(buf, k));
    }
    let first = first as usize;
    if shift > 0 {
        buf.reserve_exact(shift);
        buf.resize(n + shift, 0);
        buf.copy_within(first..n, first + shift);
    }
    let (mut s, mut at) = (!0u32, 0usize);
    let tiles = |s: &mut u32, at: &mut usize, buf: &[u8], end: usize| {
        if let Some(k) = crc {
            while end - *at >= TILE {
                *s = crate::crc::update_with(*s, &buf[*at..*at + TILE], k);
                *at += TILE;
            }
        }
    };
    tiles(&mut s, &mut at, buf, first);
    let (mut src, mut dst) = (first + shift, first);
    for &(j, c, extra) in runs {
        let from = j as usize + shift;
        if from > src {
            if dst != src {
                buf.copy_within(src..from, dst);
            }
            dst += from - src;
        }
        let run = 4 + extra as usize;
        buf[dst..dst + run].fill(c);
        dst += run;
        src = from + 5;
        tiles(&mut s, &mut at, buf, dst);
    }
    if n + shift > src && dst != src {
        buf.copy_within(src..n + shift, dst);
    }
    buf.truncate(len);
    crc.map(|k| !crate::crc::update_with(s, &buf[at..], k))
}

/// The runs route: `out` holds block `index`'s inverted bytes; undo RLE1 in place from its
/// summary and check the CRC against `stored`. None when no summary is delivered (the caller
/// then runs RLE1 and the CRC itself).
pub(crate) fn summary_in_place(
    index: u64,
    out: &mut Vec<u8>,
    stage: &mut Vec<u8>,
    stored: u32,
    k: Kernels,
) -> Option<Result<(), ErrorKind>> {
    let d = delivery();
    if d == Delivery::Bytes {
        return None;
    }
    let sum = lookup_summary(index)?;
    if !fits(&sum.runs, out.len()) {
        return None;
    }
    let computed = match d {
        Delivery::SummaryComputedCrc => expand_in_place(out, &sum.runs, stage, Some(k))?,
        _ => {
            expand_in_place(out, &sum.runs, stage, None);
            sum.crc
        }
    };
    REPLAYED.fetch_add(1, Ordering::Relaxed);
    Some(if computed == stored {
        Ok(())
    } else {
        Err(ErrorKind::BlockCrc { stored, computed })
    })
}

/// The column route: block `index`'s inverted bytes with RLE1 undone from its summary,
/// appended to `out`, the CRC checked against `stored`. None when no summary is delivered.
pub(crate) fn summary_append(
    index: u64,
    inverted: &[u8],
    out: &mut Vec<u8>,
    stored: u32,
    k: Kernels,
) -> Option<Result<u32, ErrorKind>> {
    let d = delivery();
    if d == Delivery::Bytes {
        return None;
    }
    let sum = lookup_summary(index)?;
    if !fits(&sum.runs, inverted.len()) {
        return None;
    }
    let start = out.len();
    expand_append(inverted, &sum.runs, out);
    let computed = match d {
        Delivery::SummaryComputedCrc => crate::crc::crc32(&out[start..], k),
        _ => sum.crc,
    };
    REPLAYED.fetch_add(1, Ordering::Relaxed);
    Some(if computed == stored {
        Ok(computed)
    } else {
        out.truncate(start);
        Err(ErrorKind::BlockCrc { stored, computed })
    })
}

#[cfg(test)]
mod summary_tests {
    use super::*;

    /// A seeded xorshift
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    /// Inverted bytes with RLE1 runs of every shape: literals, runs with counts 0..=255, back
    /// to back, runs only (growth past twice the length), and none
    fn inverted(r: &mut Rng) -> Vec<u8> {
        let mut v = Vec::new();
        let len = r.below(3000) as usize;
        let alphabet = 1 + r.below(4) as u8;
        while v.len() < len {
            match r.below(6) {
                0 => {
                    let c = r.below(alphabet as u64) as u8;
                    v.extend_from_slice(&[c, c, c, c]);
                    v.push(match r.below(4) {
                        0 => 0,
                        1 => 1,
                        2 => 255,
                        _ => r.below(256) as u8,
                    });
                }
                _ => {
                    // a literal that cannot start a run with the bytes before it
                    let c = r.below(alphabet as u64) as u8;
                    let n = v.len();
                    if n >= 3 && v[n - 1] == c && v[n - 2] == c && v[n - 3] == c {
                        continue;
                    }
                    v.push(c);
                }
            }
        }
        v
    }

    #[test]
    fn summary_expansion_matches_unrle_and_crc() {
        let k = Kernels::detect();
        let mut r = Rng(0x2026_1207_5eed);
        let mut stage = Vec::new();
        for case in 0..20_000 {
            let inv = inverted(&mut r);
            let mut want = Vec::new();
            crate::rle::unrle(&inv, &mut want, k).expect("well-formed");
            let crc = crate::crc::crc32(&want, k);
            let runs = find_runs_for_record(&inv).expect("well-formed");
            assert!(fits(&runs, inv.len()), "case {case}");
            let mut app = vec![7u8; 3];
            expand_append(&inv, &runs, &mut app);
            assert_eq!(&app[3..], &want[..], "append case {case}");
            let mut buf = inv.clone();
            assert_eq!(
                expand_in_place(&mut buf, &runs, &mut stage, Some(k)),
                Some(crc),
                "crc case {case}"
            );
            assert_eq!(buf, want, "in place case {case}");
            let mut buf = inv.clone();
            assert_eq!(expand_in_place(&mut buf, &runs, &mut stage, None), None);
            assert_eq!(buf, want, "in place, no crc, case {case}");
        }
    }

    #[test]
    fn a_run_without_its_count_is_refused() {
        assert_eq!(
            find_runs_for_record(&[1, 2, 9, 9, 9, 9]),
            Err(ErrorKind::RunUnfinished)
        );
    }

    #[test]
    fn a_summary_that_does_not_fit_is_not_delivered() {
        assert!(!fits(&[(2, 9, 0)], 6));
        assert!(!fits(&[(0, 9, 0), (3, 9, 0)], 20));
        assert!(fits(&[(0, 9, 0), (5, 9, 0)], 10));
    }
}
