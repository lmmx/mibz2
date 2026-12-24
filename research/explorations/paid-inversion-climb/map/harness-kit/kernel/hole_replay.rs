//! Kernel-level replay of the direct route's program blocks (research staging only:
//! research/explorations/paid-inversion-climb/map/harness.md).
//!
//! `capture` decodes a stream once through the shipped direct route on one worker and keeps,
//! for every block `Decoder::plan` turned into a program, the input `try_program` received
//! (its run records, `n` and primary row) with the block's stored CRC and the program's output
//! length. A `Hole` body then replays any suffix of the shipped `construct -> chase -> finish`
//! on those inputs: `Shipped` is the shipped code itself (the same `construct_capped`,
//! `Program::capture` and `Program::finish`, not a copy), and `candidate::Candidate` is the
//! round's body (the shipped one until a patch replaces candidate.rs).
use super::{records_injective, within_cap, OpenCells, Program, LIMIT};
use crate::Kernels;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

pub mod candidate;

/// One program block as the shipped decoder met it
#[derive(Clone)]
pub struct Block {
    /// `Runs::records`: byte << 8 | run length, in L order
    pub records: Vec<u16>,
    pub n: usize,
    pub p: u32,
    /// the stream's CRC for the block (the shipped decoder checked its output against it)
    pub crc: u32,
    /// the block's output length (after RLE1)
    pub len: usize,
}

static ARMED: AtomicBool = AtomicBool::new(false);
static SINK: Mutex<Vec<Block>> = Mutex::new(Vec::new());

/// `Decoder::plan`'s hook: keep the block if a capture is armed and the program was accepted
pub(crate) fn note(records: &[u16], n: usize, p: u32, crc: u32, got: Option<usize>) {
    if let (true, Some(len)) = (ARMED.load(Relaxed), got) {
        SINK.lock().unwrap().push(Block {
            records: records.to_vec(),
            n,
            p,
            crc,
            len,
        });
    }
}

/// Every program block of `data`, in stream order (one worker), from the shipped direct route
pub fn capture(data: &[u8]) -> Vec<Block> {
    SINK.lock().unwrap().clear();
    ARMED.store(true, Relaxed);
    let got = crate::placed::contiguous::decode_direct_within(data, 1, usize::MAX, usize::MAX);
    ARMED.store(false, Relaxed);
    let (_, fell_back) = got.expect("the shipped decoder refused the stream");
    assert!(!fell_back, "the direct route fell back to production");
    std::mem::take(&mut *SINK.lock().unwrap())
}

/// A body for the hole `Runs -> Output` and its suffixes. A tier times a suffix of
/// `construct -> chase -> finish` and runs the rest untimed, so in tiers that leave a prefix
/// untimed (L: construct; T: construct and chase) a candidate must delegate that prefix to the
/// shipped code, or the comparison grants it a free intermediate.
pub trait Hole: Default {
    /// what a planned block keeps until its destination exists (the shipped `Buffer`'s
    /// program and page tape)
    type Slot: Default;
    /// `try_program` up to `plan.capture`: the entry checks and the construction (Pass 1,
    /// arena, elimination, seal, wiring, with the RLE1 metadata)
    fn construct(&mut self, b: &Block, s: &mut Self::Slot) -> Option<()>;
    /// `plan.capture`: the RLE1 length edit and the chase into the slot's page tape; returns
    /// the output length
    fn chase(&mut self, b: &Block, s: &mut Self::Slot) -> Option<usize>;
    /// the block's bytes into `dst` (exactly its length) and their CRC: the shipped
    /// `Buffer::finish` of a program (spelling, tile CRC, first touch of the destination)
    fn finish(&mut self, s: &Self::Slot, dst: &mut [u8]) -> Option<u32>;
}

/// The shipped body: one worker's inverse kernel and construction buffer
#[derive(Default)]
pub struct Shipped {
    inv: OpenCells,
    work: Vec<u8>,
    k: Option<Kernels>,
    built: Option<(usize, u32, u32)>,
}

/// The shipped slot: `Buffer`'s program and its `pre` (the page tape)
#[derive(Default)]
pub struct Slot {
    plan: Program,
    pre: Vec<u8>,
}

impl Shipped {
    fn kernels(&mut self) -> Kernels {
        *self.k.get_or_insert_with(Kernels::detect)
    }
}

impl Hole for Shipped {
    type Slot = Slot;

    // `OpenCellsOf<false>::try_program` up to its `plan.capture`, line for line, after
    // `Decoder::plan`'s `prog.reset()`
    fn construct(&mut self, b: &Block, s: &mut Slot) -> Option<()> {
        let k = self.kernels();
        s.plan.reset();
        self.built = None;
        let (recs, n, p) = (&b.records[..], b.n, b.p);
        let cap = OpenCells::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            return None;
        }
        self.inv.open.rle_meta.enabled = true;
        let built = self.inv.open.construct_capped::<true, true>(
            recs,
            records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            &mut self.work,
            k.avx2,
        );
        self.inv.open.rle_meta.enabled = false;
        let (stats, root, bits) = built?;
        self.built = Some((stats.retained, root, bits));
        Some(())
    }

    fn chase(&mut self, b: &Block, s: &mut Slot) -> Option<usize> {
        let (m, root, bits) = self.built.take()?;
        s.plan
            .capture(&mut self.inv.open, b.n, m, root, bits, &mut s.pre)
    }

    fn finish(&mut self, s: &Slot, dst: &mut [u8]) -> Option<u32> {
        let k = self.kernels();
        s.plan.finish(&s.pre, dst, k)
    }
}
