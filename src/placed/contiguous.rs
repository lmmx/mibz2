//! Whole-output research arm for the compact-symbol pool. Each block is
//! inverted once. The planner determines its exact size, then the pool peels
//! its destination off the unassigned tail with `split_at_mut`. No output
//! page locks, materialised expanded blocks, or copies out of a ring.
//!
//! The scanner can return false candidates. Every speculative worker must
//! finish successfully and the walk must account for exactly every candidate,
//! stream marker, level, block CRC and combined CRC. Otherwise the caller
//! discards this destination and uses the production decoder.

use frames::{Frame, Frames, Slab};

#[cfg(not(feature = "c4-l3a"))]
use super::WINDOW_PER_WORKER;
use super::{header_level, read48, PAGE};
use crate::bits::Bits;
use crate::block::{
    self, CompactItem, CompactSymbols, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC, MAX_SYMS,
};
use crate::bwt::{InverseBwt, OpenCells};
use crate::joined::{self, tally, Front, Job};
use crate::pooled::{find_blocks, last_probe};
use crate::rle::{self, Run};
use crate::{crc, mtf, runs, Error, Kernels, Scratch};
use std::collections::VecDeque;
use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};

/// Use the ten physical cores of the target at most, including the
/// calling thread. Doubling pool workers on SMT lost in #3296.
const MAX_WORKERS: usize = 10;
/// Bound the speculative metadata even for hostile dense false magics.
const MAX_BLOCKS: usize = 16_384;
/// Only the research arm estimates space. A caller with storage supplies its
/// actual bound. The estimate is a capacity limit, never an output length.
pub(crate) const MAX_OUTPUT: usize = 1 << 30;
/// `MAX_OUTPUT`, for benchmarks
#[doc(hidden)]
pub const MAX_OUTPUT_BYTES: usize = MAX_OUTPUT;
/// Budget one production assembly piece per block. The format's 900,000
/// rows limit the inverted input to RLE1, not the number of output bytes.
const PER_BLOCK: usize = 1 << 20;

/// Same disjoint probe intervals as `pooled::block_magics`. Check the
/// metadata limit every 64 KiB even inside an adversarial stripe, before a
/// list proportional to the entire input can be built. Include the caller.
fn candidates(data: &[u8], workers: usize) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    let width = last.div_ceil(workers).div_ceil(4).max(1) * 4;
    let scan = |i: usize| {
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
    std::thread::scope(|scope| {
        let mut parts = Vec::new();
        for i in 1..workers {
            parts.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || scan(i))
                    .ok()?,
            );
        }
        let mut bits = scan(0)?;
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

#[derive(Default)]
struct Buffer<'f> {
    /// `program`'s codes, where it has `framed()` pages
    #[cfg(feature = "out-scratch-flat")]
    tape: Vec<&'f mut Frame>,
    #[cfg(not(feature = "out-scratch-flat"))]
    tape: std::marker::PhantomData<&'f mut Frame>,
    #[cfg(feature = "out-scratch-flat")]
    program: Option<Box<crate::open::Program>>,
    pre: Vec<u8>,
    runs: Vec<Run>,
    settled_crc: Option<u32>,
}

#[derive(Clone, Copy)]
struct Plan {
    end: u64,
    level: u32,
    len: usize,
    crc: u32,
}

/// A symbol buffer, and where it was with what capacity when its first `WORDS` bytes were last set
type SymbolEntry = (Vec<u8>, (usize, usize));

/// Buffers a stage fills and a later stage of the same block empties, shared by the call's workers.
/// A block holds one of each kind from the first write to the last read. The one returned last is
/// lent next: its lines are the likeliest to be in the shared cache still, and nothing in it is read.
/// The rank queues and the codes, whose sizes vary most, are in `frames` instead.
#[cfg_attr(
    not(all(feature = "front-ranks", target_arch = "x86_64")),
    allow(dead_code)
)]
pub(crate) struct Shelf<'f> {
    symbols: Mutex<Vec<SymbolEntry>>,
    /// the queues of a block whose front leaves run records
    queues: Mutex<Vec<Vec<u8>>>,
    strips: Mutex<Vec<Vec<u32>>>,
    links: Mutex<Vec<Vec<u32>>>,
    words: Mutex<Vec<Vec<u8>>>,
    #[cfg(feature = "c4-l3c")]
    direct_tapes: Mutex<Vec<Vec<u8>>>,
    frames: Frames<'f>,
    /// A block has needed its symbols again. No other returns them before it is planned.
    refused: AtomicBool,
    /// Tests: no block gets frames for its codes
    #[cfg(test)]
    untaped: bool,
}

/// What a worker holds of the shelf between the front and the capture of a block
#[derive(Default)]
#[cfg_attr(
    not(all(feature = "front-ranks", target_arch = "x86_64")),
    allow(dead_code)
)]
pub(crate) struct Lent<'f> {
    /// the frames of the block's queues
    pub(crate) used: Vec<&'f mut Frame>,
    /// frames kept from block to block, most never written: what a block needs past those lent
    spare: Vec<&'f mut Frame>,
    /// where the block's words are first spelled
    pub(crate) words: Vec<u8>,
    /// the last block's literals, and the frames its queues filled
    last: (usize, usize),
    /// the frames of a tape that had been written before
    warm: usize,
}

/// Bytes of `Lent::words`: all that a word's 19-bit place reaches, and the room past it that the
/// speller keeps
pub(crate) const WORDS: usize = (1 << 19) + 32;

#[cfg(feature = "c4-l3a")]
const C4_WINDOW_PER_WORKER: usize = 2;
#[cfg(not(feature = "c4-l3a"))]
const C4_WINDOW_PER_WORKER: usize = WINDOW_PER_WORKER;

/// The frames a call can use: the queues of a full block for every worker, and the codes of as many
/// blocks as can be planned at once where each keeps at most 27% of its rows. Where they keep more, or
/// a worker holds frames it has not filled, some blocks come up short and take the older buffers.
fn frames_for(workers: usize, blocks: usize, joined_able: bool) -> usize {
    let queues = if joined_able {
        0
    } else {
        (900_000 + 16) / frames::BYTES + 257
    };
    #[cfg(all(feature = "c4-l2a", feature = "front-ranks", target_arch = "x86_64"))]
    let codes = crate::open::Program::pages(900_000 * 27 / 100);
    #[cfg(not(all(feature = "c4-l2a", feature = "front-ranks", target_arch = "x86_64")))]
    let codes = 900_000 * 27 / 100 / (frames::BYTES / 2) + 98;
    workers * queues + blocks.min(workers * (C4_WINDOW_PER_WORKER + 1)) * codes
}

/// Fill an empty `own` from the shelf, or leave it empty to be allocated by its first writer.
fn borrow<T>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>) {
    if own.capacity() == 0 {
        if let Some(v) = shelf.lock().unwrap_or_else(|e| e.into_inner()).pop() {
            *own = v;
        }
    }
}

fn give<T>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>) {
    if own.capacity() != 0 {
        let v = mem::take(own);
        shelf.lock().unwrap_or_else(|e| e.into_inner()).push(v);
    }
}

#[cfg_attr(
    not(all(feature = "front-ranks", target_arch = "x86_64")),
    allow(dead_code)
)]
impl<'f> Shelf<'f> {
    fn new(frames: Frames<'f>) -> Self {
        Shelf {
            symbols: Mutex::default(),
            queues: Mutex::default(),
            strips: Mutex::default(),
            links: Mutex::default(),
            words: Mutex::default(),
            #[cfg(feature = "c4-l3c")]
            direct_tapes: Mutex::default(),
            frames,
            refused: AtomicBool::new(false),
            #[cfg(test)]
            untaped: UNTAPED.with(|u| u.get()),
        }
    }

    /// Before a block is read
    fn read(&self, syms: &mut SymBuf, tag: &mut (usize, usize)) {
        if syms.bytes.capacity() == 0 {
            if let Some((v, t)) = self.symbols.lock().unwrap_or_else(|e| e.into_inner()).pop() {
                syms.bytes = v;
                *tag = t;
            } else {
                *tag = (0, 0);
            }
        }
    }

    /// Return a worker's symbol buffer (and its words-init tag) to the shelf.
    pub(crate) fn give_symbols(&self, bytes: &mut Vec<u8>, tag: &mut (usize, usize)) {
        let t = mem::take(tag);
        if bytes.capacity() != 0 {
            let v = mem::take(bytes);
            self.symbols
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((v, t));
        }
    }

    /// Whether a fresh block can overlay `FlatSlice` words onto its dead `syms.bytes` buffer.
    fn can_overlay_words(&self) -> bool {
        !self.refused.load(Relaxed)
    }

    /// Release the `FlatSlice` buffer immediately after `construct_ranks` finishes (before `edit`/`chase`).
    pub(crate) fn release_words(
        &self,
        overlay: bool,
        syms: &mut Vec<u8>,
        tag: &mut (usize, usize),
        fallback: &mut Vec<u8>,
    ) {
        if overlay {
            self.give_symbols(syms, tag);
        } else {
            give(&self.words, fallback);
        }
    }

    /// Before the front queues a block's ranks: `most` frames, or `None` where the call is short.
    ///
    /// A block's frames follow its literals: on Wikidata one for every 576, and some 60 for the
    /// chunks its bytes leave part filled. The count is within 32 of the last block's, corrected for
    /// the literals between them, 19 times in 20. A frame too few takes a page never written.
    fn front<'l>(
        &self,
        lent: &'l mut Lent<'f>,
        literals: usize,
        most: usize,
    ) -> Option<[&'l mut [&'f mut Frame]; 2]> {
        let (was, filled) = lent.last;
        let likely = (filled + 32 + literals / 576).saturating_sub(was / 576);
        lent.last.0 = literals;
        self.frames
            .swap(
                &mut Vec::new(),
                &mut lent.used,
                &mut lent.spare,
                likely,
                most,
            )
            .then(|| [&mut lent.used[..], &mut lent.spare[..]])
    }

    /// Once it has queued them in the first `n`
    fn fronted(&self, lent: &mut Lent<'f>, n: usize) {
        self.frames.keep(&mut lent.used, &mut lent.spare, n);
        lent.last.1 = n;
    }

    /// Before the links' first write
    pub(crate) fn build(&self, links: &mut Vec<u32>) {
        borrow(&self.links, links);
    }

    /// Once the strips are beside the links
    pub(crate) fn seated(&self, strips: &mut Vec<u32>) {
        give(&self.strips, strips);
    }

    /// Once `Program::edit` has read the contiguous rank queues
    pub(crate) fn queues_done(&self, queues: &mut Vec<u8>) {
        give(&self.queues, queues);
    }

    /// Before the block's words are spelled
    pub(crate) fn spell(&self, words: &mut Vec<u8>) {
        borrow(&self.words, words);
        if words.is_empty() {
            *words = vec![0; WORDS];
        }
    }

    /// Once the links are wired: the queues' frames for the `most` its codes can need, those of the
    /// queues first. `false`, with none, where the call is short of them.
    pub(crate) fn wired(
        &self,
        lent: &mut Lent<'f>,
        tape: &mut Vec<&'f mut Frame>,
        most: usize,
    ) -> bool {
        give(&self.words, &mut lent.words);
        tape.clear();
        #[cfg(test)]
        if self.untaped {
            // (as a swap that comes up short leaves the used ones)
            self.frames.dead(&mut lent.used);
            return false;
        }
        let all = self
            .frames
            .swap(&mut lent.used, tape, &mut lent.spare, most, most);
        lent.warm = tape.len();
        if all {
            let from = lent.spare.len() - (most - tape.len());
            tape.extend(lent.spare.drain(from..));
        }
        all
    }

    /// Return `lent.words` and any queue frames when a block claims `dst` directly (skipping `tape_in`).
    pub(crate) fn release_direct(&self, lent: &mut Lent<'f>) {
        give(&self.words, &mut lent.words);
        self.frames.dead(&mut lent.used);
    }

    #[cfg(feature = "c4-l3c")]
    pub(crate) fn borrow_direct_tape(&self, tape: &mut Vec<u8>) {
        borrow(&self.direct_tapes, tape);
    }

    #[cfg(feature = "c4-l3c")]
    pub(crate) fn give_direct_tape(&self, tape: &mut Vec<u8>) {
        give(&self.direct_tapes, tape);
    }

    #[cfg(feature = "c4-l3c")]
    pub(crate) fn give_links(&self, links: &mut Vec<u32>) {
        give(&self.links, links);
    }

    /// Once the codes are in the first `n`
    pub(crate) fn taped(&self, lent: &mut Lent<'f>, tape: &mut Vec<&'f mut Frame>, n: usize) {
        lent.spare.extend(tape.drain(lent.warm.max(n)..));
        self.frames.keep(tape, &mut lent.spare, n);
    }
}

#[derive(Default)]
struct Decoder<'f> {
    scratch: Scratch<OpenCells>,
    /// The tables of the lane, or those of the shipped reader: of the one that had the last block. A worker never has both, which
    /// would be a tenth more than all it needs for a small file
    joined: Option<Box<Front>>,
    scan: Option<ScanScratch>,
    syms: SymBuf,
    syms_tag: (usize, usize),
    /// what `front-ranks` writes. Here and not in `Scratch`, whose layout every other route shares.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    ranks: runs::ranks::Ranks,
    lent: Lent<'f>,
}

/// Match the 64 MiB limit in stream::Scanner even for a Huffman table
/// padded with no-op steps. Include the byte containing the first bit.
/// A conservative refusal near the boundary defers to the stream decoder.
fn item_window(data: &[u8], bit: u64) -> &[u8] {
    let until = (bit / 8) as usize + (64 << 20);
    &data[..until.min(data.len())]
}

impl<'f> Decoder<'f> {
    /// The block at `bit`, which ends before `until` if it is sound: its symbols, the bit after it, and whether the lane has read them.
    /// Where it can run it has all blocks but those of all 256 byte values, and tiny ones behind those: such a block is not worth new tables. The shipped
    /// reader has the others.
    fn read(
        &mut self,
        data: &[u8],
        bit: u64,
        until: u64,
        level: u32,
        k: Kernels,
        shelf: &Shelf<'f>,
    ) -> Option<(CompactSymbols, u64, bool)> {
        let data = item_window(data, bit);
        shelf.read(&mut self.syms, &mut self.syms_tag);
        if joined::all_bytes(data, bit) {
            tally!(Wide);
        } else if self.scan.is_some() && until.saturating_sub(bit) < joined::FULL {
            tally!(Tiny);
        } else {
            if self.joined.is_none() && Front::able(k) {
                self.scan = None;
                self.joined = Front::new(k).map(Box::new);
            }
            if let Some(front) = &mut self.joined {
                #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
                borrow(&shelf.strips, &mut self.ranks.strips);
                borrow(&shelf.queues, &mut self.scratch.rle);
                let job = Job {
                    data,
                    bit,
                    until,
                    level,
                };
                let to = joined::Place {
                    queues: &mut self.scratch.rle,
                    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
                    ranks: &mut self.ranks,
                };
                // What it does not take is malformed, as far as anyone has seen: then the attempt is over. Had it left a sound block, the
                // decoder behind this pool would still decode it
                return match front.read(job, mem::take(&mut self.syms), to) {
                    Ok((b, end)) => Some((b, end, true)),
                    Err(syms) => {
                        self.syms = syms;
                        None
                    }
                };
            }
        }
        tally!(Asked);
        self.joined = None;
        if self.syms.bytes.capacity() < MAX_SYMS {
            // (that reader makes room for as many, and a smaller buffer would grow to twice its size)
            self.syms = SymBuf::default();
            self.syms_tag = (0, 0);
        }
        let mut br = Bits::at(data, bit);
        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
            &mut br,
            level,
            mem::take(&mut self.syms),
            self.scan.get_or_insert_with(ScanScratch::default),
        )
        .ok()?
        else {
            return None;
        };
        if br.overran() {
            return None;
        }
        tally!(Reread);
        Some((b, br.bit_pos(), false))
    }

    /// Re-read a block whose symbols were already returned to `shelf.symbols` when the open
    /// constructor declined. Never speculates on rank queues.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    fn reread(
        &mut self,
        data: &[u8],
        bit: u64,
        until: u64,
        level: u32,
        by_lane: bool,
        shelf: &Shelf<'f>,
    ) -> Option<(CompactSymbols, u64)> {
        let data = item_window(data, bit);
        shelf.read(&mut self.syms, &mut self.syms_tag);
        if by_lane {
            if let Some(front) = &mut self.joined {
                let mut no_queues = Vec::new();
                let job = Job {
                    data,
                    bit,
                    until,
                    level,
                };
                let to = joined::Place {
                    queues: &mut no_queues,
                    ranks: &mut self.ranks,
                };
                return match front.read(job, mem::take(&mut self.syms), to) {
                    Ok((b, end)) => Some((b, end)),
                    Err(syms) => {
                        self.syms = syms;
                        None
                    }
                };
            }
        }
        if self.syms.bytes.capacity() < MAX_SYMS {
            self.syms = SymBuf::default();
            self.syms_tag = (0, 0);
        }
        let mut br = Bits::at(data, bit);
        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
            &mut br,
            level,
            mem::take(&mut self.syms),
            self.scan.get_or_insert_with(ScanScratch::default),
        )
        .ok()?
        else {
            return None;
        };
        (!br.overran()).then_some((b, br.bit_pos()))
    }

    /// The compact pool's scan and inversion, followed by #2835's RLE1 plan (or directly
    /// settled into `buf.pre` with its verified CRC when `invert_and_unrle_runs` succeeds).
    /// The column path transfers its scratch allocation to the same buffer.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    fn plan(
        &mut self,
        data: &[u8],
        bit: u64,
        until: u64,
        level: u32,
        buf: &mut Buffer<'f>,
        k: Kernels,
        shelf: &Shelf<'f>,
    ) -> Option<Plan> {
        match self.plan_with_claim(data, bit, until, level, buf, k, shelf, |_, _, _| None) {
            Some(PlanOutcome::Pending(plan)) => Some(plan),
            Some(PlanOutcome::DirectDone) | None => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn plan_with_claim<'a>(
        &mut self,
        data: &[u8],
        bit: u64,
        until: u64,
        level: u32,
        buf: &mut Buffer<'f>,
        k: Kernels,
        shelf: &Shelf<'f>,
        claim_dst: impl FnMut(u64, u32, usize) -> Option<&'a mut [u8]>,
    ) -> Option<PlanOutcome> {
        let outcome = self.plan_block_with_claim(data, bit, until, level, buf, k, shelf, claim_dst);
        // whatever the block's route left it holding
        shelf.give_symbols(&mut self.syms.bytes, &mut self.syms_tag);
        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        give(&shelf.strips, &mut self.ranks.strips);
        shelf.frames.dead(&mut self.lent.used);
        give(&shelf.words, &mut self.lent.words);
        give(&shelf.queues, &mut self.scratch.rle);
        give(&shelf.links, self.scratch.inverse.links());
        outcome
    }

    #[cfg_attr(
        not(all(feature = "front-ranks", target_arch = "x86_64")),
        allow(unused_mut, unused_variables)
    )]
    #[allow(clippy::too_many_arguments)]
    fn plan_block_with_claim<'a>(
        &mut self,
        data: &[u8],
        bit: u64,
        until: u64,
        level: u32,
        buf: &mut Buffer<'f>,
        k: Kernels,
        shelf: &Shelf<'f>,
        mut claim_dst: impl FnMut(u64, u32, usize) -> Option<&'a mut [u8]>,
    ) -> Option<PlanOutcome> {
        let (mut b, mut end, by_lane) = self.read(data, bit, until, level, k, shelf)?;
        let _ = by_lane; // (unused where there is no rank front)
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = buf.program.as_mut() {
            prog.reset();
        }
        let ptr = b.orig_ptr;
        buf.settled_crc = None;
        let len = if self.scratch.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
            if b.max_len >= 65_536 {
                if by_lane && self.joined.is_some() {
                    let rows = self.joined.as_mut().unwrap().front(
                        &b,
                        &mut self.ranks,
                        &mut self.scratch.rle,
                        k,
                    );
                    if let Some(n) = rows {
                        if n >= 65_536 {
                            let program = buf.program.get_or_insert_with(Box::default);
                            let overlay = shelf.can_overlay_words();
                            let stored = b.crc;
                            match self.scratch.inverse.try_program_ranks_slice(
                                &mut self.ranks,
                                n,
                                &mut self.scratch.rle,
                                overlay,
                                &mut b.syms.bytes,
                                &mut self.syms_tag,
                                &mut self.lent,
                                &mut buf.tape,
                                &mut buf.pre,
                                program,
                                k,
                                shelf,
                                |len| claim_dst(end, stored, len),
                            ) {
                                crate::open::RanksPlan::Direct(crc) => {
                                    self.syms = b.syms;
                                    if crc != stored {
                                        return None;
                                    }
                                    tally!(Built);
                                    return Some(PlanOutcome::DirectDone);
                                }
                                crate::open::RanksPlan::Pending(len) => {
                                    tally!(Built);
                                    self.syms = b.syms;
                                    return Some(PlanOutcome::Pending(Plan {
                                        end,
                                        level,
                                        len,
                                        crc: stored,
                                    }));
                                }
                                crate::open::RanksPlan::DirectFailed => {
                                    self.syms = b.syms;
                                    return None;
                                }
                                crate::open::RanksPlan::Refused => {}
                            }
                            tally!(NoRanks);
                            if overlay {
                                // Overlay clobbered `b.syms.bytes` and returned it to `shelf.symbols`.
                                // The same bits give the same symbols.
                                shelf.refused.store(true, Relaxed);
                                self.syms = b.syms;
                                (b, end) = self.reread(data, bit, until, level, true, shelf)?;
                            }
                        } else {
                            tally!(FewRows);
                        }
                    }
                } else {
                    borrow(&shelf.strips, &mut self.ranks.strips);
                    let lent = &mut self.lent;
                    if let Some(n) =
                        runs::ranks::try_front_in(&b, &mut self.ranks, k, |literals, most| {
                            shelf.front(lent, literals, most)
                        })
                    {
                        shelf.fronted(&mut self.lent, self.ranks.queues.chunks());
                        if n >= 65_536 {
                            let program = buf.program.get_or_insert_with(Box::default);
                            let overlay = shelf.can_overlay_words();
                            let stored = b.crc;
                            match self.scratch.inverse.try_program_ranks(
                                &mut self.ranks,
                                n,
                                overlay,
                                &mut b.syms.bytes,
                                &mut self.syms_tag,
                                &mut self.lent,
                                &mut buf.tape,
                                &mut buf.pre,
                                program,
                                k,
                                shelf,
                                |len| claim_dst(end, stored, len),
                            ) {
                                crate::open::RanksPlan::Direct(crc) => {
                                    self.syms = b.syms;
                                    if crc != stored {
                                        return None;
                                    }
                                    tally!(Built);
                                    return Some(PlanOutcome::DirectDone);
                                }
                                crate::open::RanksPlan::Pending(len) => {
                                    tally!(Built);
                                    self.syms = b.syms;
                                    return Some(PlanOutcome::Pending(Plan {
                                        end,
                                        level,
                                        len,
                                        crc: stored,
                                    }));
                                }
                                crate::open::RanksPlan::DirectFailed => {
                                    self.syms = b.syms;
                                    return None;
                                }
                                crate::open::RanksPlan::Refused => {}
                            }
                            tally!(NoRanks);
                            if overlay {
                                // Overlay clobbered `b.syms.bytes` and returned it to `shelf.symbols`.
                                // The same bits give the same symbols.
                                shelf.refused.store(true, Relaxed);
                                self.syms = b.syms;
                                (b, end) = self.reread(data, bit, until, level, false, shelf)?;
                            }
                        } else {
                            tally!(FewRows);
                        }
                    }
                }
            }
            let s = &mut self.scratch;
            // (small blocks too, so that every buffer lent has been through a full one's growth)
            shelf.build(s.inverse.links());
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
                let program = buf.program.get_or_insert_with(Box::default);
                borrow(&shelf.queues, &mut s.rle);
                if let Some(len) =
                    s.inverse
                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)
                {
                    self.syms = b.syms;
                    return Some(PlanOutcome::Pending(Plan {
                        end,
                        level,
                        len,
                        crc: b.crc,
                    }));
                }
            }
            buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            match s
                .inverse
                .invert_and_unrle_runs(&s.runs, n, ptr, &mut buf.pre, &mut buf.runs, k)
            {
                crate::bwt::RunsInvertResult::FinishedCrc(crc) => {
                    if crc != b.crc {
                        return None;
                    }
                    buf.settled_crc = Some(crc);
                    buf.runs.clear();
                    buf.pre.len()
                }
                crate::bwt::RunsInvertResult::Inverted => {
                    if buf.pre.len() != n {
                        return None;
                    }
                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?
                }
                crate::bwt::RunsInvertResult::NotHandled => {
                    if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k)
                        || buf.pre.len() != n
                    {
                        return None;
                    }
                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?
                }
            }
        } else {
            let s = &mut self.scratch;
            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {
                mem::swap(&mut buf.pre, &mut s.ll);
            } else {
                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);
            }
            if buf.pre.len() != n {
                return None;
            }
            rle::plan(&buf.pre, &mut buf.runs, k).ok()?
        };
        self.syms = b.syms;
        Some(PlanOutcome::Pending(Plan {
            end,
            level,
            len,
            crc: b.crc,
        }))
    }
}

/// The width at which `Buffer::finish` writes a piece of at most as many bytes
const SHORT: usize = 32;

impl Buffer<'_> {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                if prog.framed() != 0 {
                    return prog.finish_in(&self.tape, dst, k);
                }
                return prog.finish(&self.pre, dst, k);
            }
        }
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        // We own the complete range. No ring boundary can interrupt
        // a run or require resuming a partial literal in the next piece.
        // Source text has some 20,000 runs a block, nearly all pieces short:
        // those are written at a fixed width, while that stays inside `dst`.
        // The next piece, or the rest below, writes over what was too much.
        let (mut src, mut end, mut at) = (0, 0, 0);
        let mut sum = !0;
        for &(offset, byte, extra) in &self.runs {
            let from = offset as usize;
            let literal = self.pre.get(src..from)?;
            if !literal.is_empty() {
                let stop = end + literal.len();
                match (
                    self.pre.get(src..src + SHORT),
                    dst.get_mut(end..end + SHORT),
                ) {
                    (Some(piece), Some(to)) if literal.len() <= SHORT => to.copy_from_slice(piece),
                    _ => dst.get_mut(end..stop)?.copy_from_slice(literal),
                }
                end = stop;
            }
            let stop = end + 4 + extra as usize;
            match dst.get_mut(end..end + SHORT) {
                Some(to) if stop - end <= SHORT => to.fill(byte),
                _ => dst.get_mut(end..stop)?.fill(byte),
            }
            end = stop;
            src = from + 5;
            // CRC only complete tiles, up to the latest written byte.
            if end - at >= PAGE {
                let tiled = end / PAGE * PAGE;
                sum = crc::update_with(sum, &dst[at..tiled], k);
                at = tiled;
            }
        }
        let rest = self.pre.get(src..)?;
        if dst.len() - end != rest.len() {
            return None;
        }
        dst[end..].copy_from_slice(rest);
        Some(!crc::update_with(sum, &dst[at..], k))
    }
}

enum PlanOutcome {
    Pending(Plan),
    /// The block is in its destination and its checksum agrees
    #[cfg_attr(
        not(all(feature = "front-ranks", target_arch = "x86_64")),
        allow(dead_code)
    )]
    DirectDone,
}

enum Work<'a, 'f> {
    Plan(usize, Buffer<'f>),
    Finish(Buffer<'f>, &'a mut [u8], u32),
}

struct State<'a, 'f> {
    /// Candidate i is planned at most once, and exactly once on success.
    next: usize,
    /// Every earlier candidate has a unique, gapless destination from the
    /// start of the output. The finish jobs may run in any order.
    front: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<Buffer<'f>>>,
    /// Early-published exact post-RLE1 plans from blocks that missed `st.front` at `Program::edit`
    /// time and are currently chasing into frames (`c4-l3d`), allowing `drain_pending` to pre-carve
    /// `carved[i]` and advance `st.front` so later blocks can direct-claim `dst`.
    #[cfg(feature = "c4-l3d")]
    known: Vec<Option<Plan>>,
    #[cfg(feature = "c4-l3d")]
    carved: Vec<Option<&'a mut [u8]>>,
    /// Already-carved finish jobs drained from `pending[front..]` so a waiting pending block
    /// never blocks later workers from direct-claiming `dst` right after `Program::edit`.
    ready_finish: VecDeque<(Buffer<'f>, &'a mut [u8], u32)>,
    free: Vec<Buffer<'f>>,
    failed: bool,
    /// Whole length required by the next unassigned block. Zero while running.
    need: usize,
}

struct Pool<'a, 'f> {
    state: Mutex<State<'a, 'f>>,
    moved: Condvar,
    window: usize,
}

impl<'a, 'f> Pool<'a, 'f> {
    fn cancel(&self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).failed = true;
        self.moved.notify_all();
    }

    /// Advance `st.front` over any contiguous prefix of ready `st.pending[front..]` entries,
    /// carving their `dst` slices into `st.ready_finish` so `st.front` stays at the true frontier.
    fn drain_pending(&self, st: &mut State<'a, 'f>) -> bool {
        let mut moved = false;
        while !st.failed && st.need == 0 && st.front < st.pending.len() {
            let i = st.front;
            if st.pending[i].is_some() {
                let plan = st.plans[i].expect("buffer accompanies its plan");
                if plan.len > st.tail.len() {
                    st.need = plan.len;
                    self.moved.notify_all();
                    return true;
                }
                let buf = st.pending[i].take().unwrap();
                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                st.tail = tail;
                st.front += 1;
                st.ready_finish.push_back((buf, dst, plan.crc));
                moved = true;
                continue;
            }
            #[cfg(feature = "c4-l3d")]
            if let Some(plan) = st.known[i] {
                if plan.len > st.tail.len() {
                    st.need = plan.len;
                    self.moved.notify_all();
                    return true;
                }
                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                st.tail = tail;
                st.plans[i] = Some(plan);
                st.carved[i] = Some(dst);
                st.known[i] = None;
                st.front += 1;
                moved = true;
                continue;
            }
            break;
        }
        if moved {
            self.moved.notify_all();
        }
        moved
    }

    /// Try to claim `dst` immediately once `Program::edit` establishes block `i`'s exact length.
    /// Drains any ready `st.pending[front..]` prefix first, then advances `st.front` past `i`
    /// so the next worker can direct-claim `i + 1` as soon as its own `Program::edit` completes.
    fn try_claim_dst(&self, i: usize, plan: Plan) -> Option<&'a mut [u8]> {
        let mut st = self.state.lock().unwrap();
        self.drain_pending(&mut st);
        if st.failed {
            return None;
        }
        if st.need == 0 && i == st.front {
            if plan.len > st.tail.len() {
                st.need = plan.len;
                self.moved.notify_all();
                return None;
            }
            let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
            st.tail = tail;
            st.plans[i] = Some(plan);
            st.front += 1;
            self.drain_pending(&mut st);
            self.moved.notify_all();
            return Some(dst);
        }
        #[cfg(feature = "c4-l3d")]
        if st.known[i].is_none() {
            st.known[i] = Some(plan);
        }
        None
    }

    /// A ready finish takes precedence. Always drains `ready_finish` before returning on
    /// `st.need != 0` so every carved `dst` slice in `dst[..end - tail.len()]` is written before
    /// the epoch ends.
    fn take(&self, spare: &mut Option<Buffer<'f>>) -> Option<Work<'a, 'f>> {
        let mut st = self.state.lock().unwrap();
        loop {
            if st.failed {
                if let Some(buf) = spare.take() {
                    st.free.push(buf);
                }
                return None;
            }
            self.drain_pending(&mut st);
            #[cfg(any(feature = "c4-l3a", feature = "c4-l3d"))]
            let next_finish = st.ready_finish.pop_back();
            #[cfg(not(any(feature = "c4-l3a", feature = "c4-l3d")))]
            let next_finish = st.ready_finish.pop_front();
            if let Some((buf, dst, crc)) = next_finish {
                if let Some(s) = spare.take() {
                    st.free.push(s);
                }
                return Some(Work::Finish(buf, dst, crc));
            }
            let i = st.front;
            if st.need != 0 || i == st.pending.len() {
                if let Some(buf) = spare.take() {
                    st.free.push(buf);
                }
                return None;
            }
            if st.next < st.pending.len() && st.next - i < self.window {
                let n = st.next;
                st.next += 1;
                let buf = spare.take().or_else(|| st.free.pop()).unwrap_or_default();
                return Some(Work::Plan(n, buf));
            }
            if let Some(buf) = spare.take() {
                st.free.push(buf);
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn worker(
        &self,
        data: &[u8],
        bits: &[u64],
        levels: &[u32],
        k: Kernels,
        decoder: &mut Decoder<'f>,
        shelf: &Shelf<'f>,
    ) -> Option<()> {
        let mut spare: Option<Buffer<'f>> = None;
        while let Some(job) = self.take(&mut spare) {
            match job {
                Work::Plan(i, mut buf) => {
                    let until = bits.get(i + 1).copied().unwrap_or(data.len() as u64 * 8);
                    let level = levels[i];
                    match decoder.plan_with_claim(
                        data,
                        bits[i],
                        until,
                        level,
                        &mut buf,
                        k,
                        shelf,
                        |end, crc, len| {
                            self.try_claim_dst(
                                i,
                                Plan {
                                    end,
                                    level,
                                    len,
                                    crc,
                                },
                            )
                        },
                    )? {
                        PlanOutcome::DirectDone => {
                            spare = Some(buf);
                        }
                        PlanOutcome::Pending(plan) => {
                            #[cfg(any(feature = "c4-l3a", feature = "c4-l3d"))]
                            let immediate: Option<(Buffer<'f>, &'a mut [u8], u32)> = {
                                let mut st = self.state.lock().unwrap();
                                #[cfg(feature = "c4-l3d")]
                                {
                                    st.known[i] = None;
                                    if let Some(dst) = st.carved[i].take() {
                                        if dst.len() != plan.len || st.failed {
                                            return None;
                                        }
                                        st.plans[i] = Some(plan);
                                        Some((buf, dst, plan.crc))
                                    } else {
                                        st.plans[i] = Some(plan);
                                        if i == st.front
                                            && !st.failed
                                            && st.need == 0
                                            && plan.len <= st.tail.len()
                                        {
                                            let (dst, tail) =
                                                mem::take(&mut st.tail).split_at_mut(plan.len);
                                            st.tail = tail;
                                            st.front += 1;
                                            self.drain_pending(&mut st);
                                            self.moved.notify_all();
                                            Some((buf, dst, plan.crc))
                                        } else {
                                            st.pending[i] = Some(buf);
                                            if i == st.front {
                                                self.drain_pending(&mut st);
                                            }
                                            None
                                        }
                                    }
                                }
                                #[cfg(not(feature = "c4-l3d"))]
                                {
                                    st.plans[i] = Some(plan);
                                    if i == st.front
                                        && !st.failed
                                        && st.need == 0
                                        && plan.len <= st.tail.len()
                                    {
                                        let (dst, tail) =
                                            mem::take(&mut st.tail).split_at_mut(plan.len);
                                        st.tail = tail;
                                        st.front += 1;
                                        self.drain_pending(&mut st);
                                        self.moved.notify_all();
                                        Some((buf, dst, plan.crc))
                                    } else {
                                        st.pending[i] = Some(buf);
                                        if i == st.front {
                                            self.drain_pending(&mut st);
                                        }
                                        None
                                    }
                                }
                            };
                            #[cfg(any(feature = "c4-l3a", feature = "c4-l3d"))]
                            if let Some((mut buf, dst, stored)) = immediate {
                                // `buf` was NOT parked in `st.pending` in this branch: finish it
                                // immediately on the same core while its tape & dict are L2-hot.
                                if buf.finish(dst, k)? != stored {
                                    return None;
                                }
                                #[cfg(feature = "out-scratch-flat")]
                                shelf.frames.dead(&mut buf.tape);
                                spare = Some(buf);
                            }
                            #[cfg(not(any(feature = "c4-l3a", feature = "c4-l3d")))]
                            {
                                let mut st = self.state.lock().unwrap();
                                st.plans[i] = Some(plan);
                                st.pending[i] = Some(buf);
                                if i == st.front {
                                    self.drain_pending(&mut st);
                                }
                            }
                        }
                    }
                }
                #[cfg_attr(not(feature = "out-scratch-flat"), allow(unused_mut))]
                Work::Finish(mut buf, dst, stored) => {
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    #[cfg(feature = "out-scratch-flat")]
                    shelf.frames.dead(&mut buf.tape);
                    spare = Some(buf);
                }
            }
        }
        Some(())
    }
}

/// Walk in bit order after joining. Even a valid-looking false magic or an
/// extra candidate after the end must invalidate the speculative destination.
fn valid(data: &[u8], bits: &[u64], plans: &[Option<Plan>]) -> bool {
    let mut bit = 0u64;
    let mut next = 0;
    while bit / 8 < data.len() as u64 {
        let Some(after_header) = bit.checked_add(32) else {
            return false;
        };
        bit = after_header;
        let Some(level) = header_level(data, bit) else {
            return false;
        };
        let mut combined = 0u32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    let Ok(Item::End(stored)) = block::read_item(&mut br, level, Vec::new()) else {
                        return false;
                    };
                    if br.overran()
                        || br.bit_pos().div_ceil(8) > data.len() as u64
                        || stored != combined
                    {
                        return false;
                    }
                    bit = br.bit_pos().div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    let Some(Some(plan)) = plans.get(next) else {
                        return false;
                    };
                    if bits[next] != bit || plan.level != level || plan.end <= bit {
                        return false;
                    }
                    combined = combined.rotate_left(1) ^ plan.crc;
                    bit = plan.end;
                    next += 1;
                }
                _ => return false,
            }
        }
    }
    !data.is_empty() && bit / 8 == data.len() as u64 && next == bits.len()
}

impl State<'static, '_> {
    fn fresh(count: usize) -> Self {
        State {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            #[cfg(feature = "c4-l3d")]
            known: vec![None; count],
            #[cfg(feature = "c4-l3d")]
            carved: (0..count).map(|_| None).collect(),
            ready_finish: VecDeque::new(),
            free: Vec::new(),
            failed: false,
            need: 0,
        }
    }
}

impl<'f> State<'_, 'f> {
    /// Rebind only after an epoch has joined. Completed prefixes cannot
    /// be referenced, and a pending block has no assigned destination.
    fn rebind(self, tail: &mut [u8]) -> State<'_, 'f> {
        debug_assert!(self.failed || self.ready_finish.is_empty());
        #[cfg(feature = "c4-l3d")]
        debug_assert!(self.failed || self.carved.iter().all(|c| c.is_none()));
        #[cfg(feature = "c4-l3d")]
        let count = self.pending.len();
        State {
            next: self.next,
            front: self.front,
            tail,
            plans: self.plans,
            pending: self.pending,
            #[cfg(feature = "c4-l3d")]
            known: self.known,
            #[cfg(feature = "c4-l3d")]
            carved: (0..count).map(|_| None).collect(),
            ready_finish: VecDeque::new(),
            free: self.free,
            failed: self.failed,
            need: 0,
        }
    }
}

struct Decode<'a, 'f> {
    data: &'a [u8],
    bits: &'a [u64],
    levels: Vec<u32>,
    decoders: Vec<Decoder<'f>>,
    shelf: Shelf<'f>,
    k: Kernels,
}

impl<'a, 'f> Decode<'a, 'f> {
    fn new(data: &'a [u8], bits: &'a [u64], workers: usize, frames: Frames<'f>) -> Option<Self> {
        if bits.len() > MAX_BLOCKS {
            return None;
        }
        let workers = workers.clamp(1, MAX_WORKERS).min(bits.len().max(1));
        let mut level = 9;
        let levels = bits
            .iter()
            .map(|&bit| {
                if let Some(l) = header_level(data, bit) {
                    level = l;
                }
                level
            })
            .collect();
        let k = Kernels::detect();
        let mut decoders: Vec<_> = (0..workers).map(|_| Decoder::default()).collect();
        // The calling thread is there before the others: with tables from the start, it ends the attempt on a malformed first block before
        // they have made anything. Skip allocation on empty streams with no blocks.
        if !bits.is_empty() {
            decoders[0].joined = Front::new(k).map(Box::new);
        }
        Some(Decode {
            data,
            bits,
            levels,
            decoders,
            shelf: Shelf::new(frames),
            k,
        })
    }

    fn epoch<'b>(&mut self, state: State<'b, 'f>) -> Option<State<'b, 'f>> {
        let pool = Pool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            window: self.decoders.len() * C4_WINDOW_PER_WORKER,
        };
        let run = |decoder: &mut Decoder<'f>| {
            // Wake every waiter even when a speculative parse panics. No
            // reference to the destination survives the enclosing scope.
            if !matches!(
                catch_unwind(AssertUnwindSafe(|| {
                    pool.worker(
                        self.data,
                        self.bits,
                        &self.levels,
                        self.k,
                        decoder,
                        &self.shelf,
                    )
                })),
                Ok(Some(()))
            ) {
                pool.cancel();
            }
        };
        std::thread::scope(|scope| {
            let (primary, others) = self.decoders.split_first_mut().unwrap();
            for decoder in others {
                if std::thread::Builder::new()
                    .spawn_scoped(scope, || run(decoder))
                    .is_err()
                {
                    pool.cancel();
                    return;
                }
            }
            run(primary);
        });
        let st = pool.state.into_inner().ok()?;
        if st.failed {
            return None;
        }
        if st.need == 0 && (st.front != self.bits.len() || !valid(self.data, self.bits, &st.plans))
        {
            return None;
        }
        Some(st)
    }
}

#[cfg(test)]
thread_local! {
    /// Tests: the frames of the calls made on this thread, if not `frames_for`
    static FRAMES: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// Tests: whether those calls refuse every block frames for its codes, as no ordinary call does
    static UNTAPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The frames' memory for a call. Made before what borrows it, so that it goes after.
fn slab(workers: usize, blocks: usize) -> Slab {
    #[cfg(test)]
    if let Some(n) = FRAMES.with(|n| n.get()) {
        return Slab::new(n);
    }
    let joined_able = Front::able(Kernels::detect());
    Slab::new(frames_for(
        workers.clamp(1, MAX_WORKERS).min(blocks.max(1)),
        blocks,
        joined_able,
    ))
}

fn place(data: &[u8], bits: &[u64], output: &mut [u8], workers: usize) -> Option<usize> {
    let mut slab = slab(workers, bits.len());
    let mut decode = Decode::new(data, bits, workers, slab.frames())?;
    let size = output.len();
    let st = decode.epoch(State::fresh(bits.len()).rebind(output))?;
    (st.need == 0).then_some(size - st.tail.len())
}

/// Fill a caller-owned destination. Only the returned prefix is valid. On
/// `None` discard the whole attempt, including any bytes already written.
#[doc(hidden)]
pub fn try_decode_into(data: &[u8], dst: &mut [u8], workers: usize) -> Option<usize> {
    let workers = workers.clamp(1, MAX_WORKERS);
    place(data, &candidates(data, workers)?, dst, workers)
}

/// Cap explicit initialisation past the last assigned prefix. A single
/// larger RLE1 block is admitted only when its exact size is known.
const STEP: usize = 32 << 20;

/// The fallible reserve precedes all initialisation of the new epoch.
/// Reuse the vector's spare capacity, but expose only initialised bytes.
fn grow(out: &mut Vec<u8>, end: usize) -> Option<()> {
    out.try_reserve_exact(end.checked_sub(out.len())?).ok()?;
    out.resize(end, 0);
    Some(())
}

fn attempt(
    data: &[u8],
    workers: usize,
    step: usize,
    mut extend: impl FnMut(&mut Vec<u8>, usize) -> Option<()>,
) -> Option<Vec<u8>> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let cap = data
        .len()
        .saturating_mul(24)
        .min(bits.len().saturating_mul(PER_BLOCK))
        .min(MAX_OUTPUT);
    let mut slab = slab(workers, bits.len());
    let mut decode = Decode::new(data, &bits, workers, slab.frames())?;
    let mut carry = State::fresh(bits.len());
    let mut dst = Vec::new();
    let mut at = 0;
    let mut end = data
        .len()
        .saturating_mul(4)
        .max(PER_BLOCK)
        .min(step)
        .min(cap);
    loop {
        extend(&mut dst, end)?;
        let st = decode.epoch(carry.rebind(&mut dst[at..]))?;
        at = end - st.tail.len();
        let need = st.need;
        if need == 0 {
            dst.truncate(at);
            dst.shrink_to_fit();
            return Some(dst);
        }
        // Nothing written into this block yet. Retain its plan, any
        // speculative plans after it, and each worker's scratch. Never
        // grow a vector while any worker can still borrow its elements.
        if need > cap - at {
            return None;
        }
        carry = st.rebind(&mut []);
        // Limit growth to the smaller of one step and the next
        // proved prefix, but always fit the entire waiting block.
        // Before the first plan we used at most the shipped initial
        // epoch. Thereafter every request is at most twice that prefix.
        let advance = step.min(at + need).max(need);
        end = at.saturating_add(advance).min(cap);
    }
}

fn recover(
    data: &[u8],
    threads: usize,
    attempt: Option<Vec<u8>>,
) -> Result<(Vec<u8>, bool), Error> {
    match attempt {
        Some(out) => Ok((out, false)),
        None => crate::decode_parallel(data, threads).map(|out| (out, true)),
    }
}

/// Private follow-up to the reviewed vector arm. Only use fallible
/// reservations, bounded epochs and complete-block prefix decisions.
#[doc(hidden)]
pub fn decode_whole(data: &[u8], threads: usize, workers: usize) -> Result<(Vec<u8>, bool), Error> {
    decode_limited(data, threads, workers, MAX_OUTPUT)
}

/// Limit speculative destination requests, without imposing a decoded
/// size limit on the public fallback. Used to exercise pressure recovery.
#[doc(hidden)]
pub fn decode_limited(
    data: &[u8],
    threads: usize,
    workers: usize,
    limit: usize,
) -> Result<(Vec<u8>, bool), Error> {
    let direct = attempt(data, workers, STEP, |dst, end| {
        (end <= limit).then_some(())?;
        grow(dst, end)
    });
    recover(data, threads, direct)
}

// Included by CI's `--features pooled-division --lib pooled` filter.
#[cfg(all(test, not(miri)))]
mod pooled_contiguous_tests {
    use super::*;
    use crate::placed::tests::{bzip2, text};
    use crate::pooled::block_magics;

    fn noise(len: usize) -> Vec<u8> {
        let mut seed = 0xa11c_e123_4567_89abu64;
        (0..len)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect()
    }

    fn direct(enc: &[u8], raw: &[u8], workers: usize, spare: usize) {
        let mut bytes = vec![0xad; 23 + raw.len() + spare + 11];
        let dst = &mut bytes[23..23 + raw.len() + spare];
        let n = try_decode_into(enc, dst, workers).expect("direct placement");
        assert_eq!(n, raw.len());
        assert_eq!(&dst[..n], raw);
        assert!(bytes[..23].iter().all(|&b| b == 0xad));
        assert!(bytes[23 + n..].iter().all(|&b| b == 0xad));
    }

    #[test]
    fn unaligned_item_limit_starts_with_its_first_byte() {
        let n = 64 << 20;
        let data = vec![0; n + 64];
        for bit in 32..40 {
            assert_eq!(item_window(&data, bit).len(), 4 + n);
        }
        assert_eq!(item_window(&data, 40).len(), 5 + n);
        assert_eq!(item_window(&data[..64], 39).len(), 64);
    }

    #[test]
    fn dense_magics_are_bounded_across_stripes_and_tiles() {
        let stream = b"1AY&SY".repeat(MAX_BLOCKS);
        for workers in [1, 2, MAX_WORKERS] {
            assert_eq!(
                candidates(&stream, workers).unwrap(),
                block_magics(&stream, workers)
            );
            assert!(candidates(&stream.repeat(2), workers).is_none());
        }
    }

    #[test]
    fn multiple_streams_and_routes() {
        let a = text(46_000);
        let b = noise(221_789);
        let mut enc = bzip2(&a, "-1");
        enc.extend(bzip2(&[], "-7"));
        enc.extend(bzip2(&b, "-2"));
        let want = [a, b].concat();
        assert_eq!(crate::decode_parallel(&enc, 3).unwrap(), want);
        for w in [0, 1, 2, 4, 9] {
            direct(&enc, &want, w, 0);
            direct(&enc, &want, w, 37);
            let (out, fallback) = decode_whole(&enc, 3, w).unwrap();
            assert_eq!(out, want);
            assert!(!fallback);
        }
    }

    /// A block that uses all 256 byte values is declined by the front that queues ranks
    /// (`front-ranks`) and taken by the shipped one, on scratch the first has written and before
    /// it writes there again: one worker decodes such blocks between others that front takes.
    #[test]
    fn the_rank_front_hands_over_blocks_of_all_256_byte_values() {
        let page = |values: u16, salt: usize| {
            let mut raw: Vec<u8> = (0..13_000)
                .flat_map(|i| {
                    let id = (i * 7_919 + salt * 611_953) % 999_983;
                    format!("  <page>\n    <ns>0</ns>\n    <id>{id}</id>\n  </page>\n").into_bytes()
                })
                .collect();
            raw.extend((0..values).map(|v| v as u8));
            raw
        };
        let raws = [
            page(255, 1),
            page(256, 2),
            page(256, 3),
            page(255, 4),
            page(256, 5),
        ];
        let encs: Vec<_> = raws.iter().map(|raw| bzip2(raw, "-9")).collect();
        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        {
            let k = Kernels::detect();
            let on = k.avx2
                && std::is_x86_feature_detected!("bmi2")
                && std::is_x86_feature_detected!("lzcnt")
                && std::is_x86_feature_detected!("popcnt");
            let mut ranks = runs::ranks::Ranks::default();
            let (mut got, mut out) = (runs::Runs::default(), Vec::new());
            for (i, enc) in encs.iter().enumerate() {
                let mut br = Bits::at(enc, 32);
                let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
                    &mut br,
                    9,
                    SymBuf::default(),
                    &mut Default::default(),
                )
                .unwrap() else {
                    panic!("stream {i} starts with a block")
                };
                let wide = matches!(i, 1 | 2 | 4);
                assert_eq!(!b.syms.pos256.is_empty(), wide, "stream {i}");
                let taken = runs::ranks::try_front(&b, &mut ranks, &mut out, k, false);
                assert_eq!(taken.is_some(), on && !wide, "stream {i}");
                let n = runs::front_compact(&b, &mut got, k).unwrap();
                assert!(n >= 65_536 && taken.is_none_or(|t| t == n), "stream {i}");
            }
        }
        for workers in [1, 2, 3] {
            direct(&encs.concat(), &raws.concat(), workers, 0);
        }
    }

    #[test]
    fn one_block_can_expand_beyond_the_inverted_row_limit() {
        let mut raw = noise(120_000);
        raw.extend(vec![b'X'; 850_000]);
        let enc = bzip2(&raw, "-9");
        assert_eq!(candidates(&enc, 3).unwrap().len(), 1);
        assert!(raw.len() > 900_000);
        let (out, fallback) = decode_whole(&enc, 3, 3).unwrap();
        assert!(!fallback);
        assert!(out == raw);
    }

    #[test]
    fn runs_across_tiles_and_capacity_fallback() {
        let mut raw = vec![42; 5 * PAGE - 2];
        raw.extend_from_slice(b"xxxxyyyyy");
        raw.extend(vec![50; 5 * PAGE]);
        let enc = bzip2(&raw, "-1");
        direct(&enc, &raw, usize::MAX, 5);
        let mut short = vec![0; raw.len() - 1];
        assert_eq!(try_decode_into(&enc, &mut short, 3), None);
        let (out, fallback) = decode_whole(&enc, 3, 3).unwrap();
        assert_eq!(out, raw);
        assert!(fallback);
    }

    #[test]
    fn empty_streams_and_short_destinations() {
        let empty = bzip2(&[], "-9");
        direct(&empty, b"", 1, 0);
        direct(&empty.repeat(3), b"", 2, 55);
        let raw = text(18_000);
        let enc = bzip2(&raw, "-1");
        for capacity in [0, 1, PAGE - 1, raw.len() - 1] {
            let mut dst = vec![0; capacity];
            assert_eq!(try_decode_into(&enc, &mut dst, 3), None);
        }
    }

    #[test]
    fn speculative_candidates_cannot_escape_the_chain() {
        let raw = noise(215_050);
        let enc = bzip2(&raw, "-1");
        let mut dst = vec![0; raw.len() * 2];
        let mut bits = block_magics(&enc, 2);
        assert!(bits.len() >= 3);
        assert_eq!(place(&enc, &bits, &mut dst, 3), Some(raw.len()));
        assert_eq!(place(&enc, &bits[1..], &mut dst, 3), None);
        // A false candidate whose own decode and CRC both succeed.
        bits.insert(1, bits[0]);
        assert_eq!(place(&enc, &bits, &mut dst, 3), None);
        bits[1] = bits[0] + 97;
        assert_eq!(place(&enc, &bits, &mut dst, 3), None);
    }

    #[test]
    fn recovery_matches_error_kind_block_and_bit() {
        let enc = bzip2(&noise(4096), "-1");
        let mut probes = vec![vec![], b"xyz".to_vec(), b"BZh9".to_vec()];
        for end in [1, 3, 5, 11, enc.len() / 2, enc.len() - 1] {
            probes.push(enc[..end].to_vec());
        }
        let mut trailing = enc.clone();
        trailing.extend_from_slice(b"BZh");
        probes.push(trailing);
        for at in [10, 11, enc.len() - 2] {
            let mut damaged = enc.clone();
            damaged[at] ^= 0x40;
            assert_eq!(try_decode_into(&damaged, &mut [0; 4096], 2), None);
            probes.push(damaged);
        }
        for i in 0..40 {
            let mut damaged = enc.clone();
            damaged[(i * 277 + 71) % enc.len()] ^= 1 << (i % 8);
            probes.push(damaged);
        }
        for (i, data) in probes.iter().enumerate() {
            let want = crate::decode_parallel(data, 2);
            let got = decode_whole(data, 2, 2).map(|(out, _)| out);
            assert_eq!(got, want, "case {i}");
        }
    }

    #[test]
    fn epoch_joins_keep_every_plan_and_finish_exactly_once() {
        let raw = noise(555_555);
        let enc = bzip2(&raw, "-1");
        let bits = block_magics(&enc, 2);
        assert!(bits.len() >= 5);
        for workers in [1, 2, 5, MAX_WORKERS] {
            for step in [1, 100_000, 202_137, 555_554, 555_555] {
                let mut grows = 0;
                let out = attempt(&enc, workers, step, |dst, end| {
                    grows += 1;
                    assert!(end > dst.len());
                    grow(dst, end)
                });
                assert!(out.as_deref() == Some(raw.as_slice()));
                if step < raw.len() {
                    assert!(grows >= 2);
                }
            }
        }
    }

    #[test]
    fn reservation_refusal_after_real_writes_replays_the_public_decoder() {
        let raw = noise(315_000);
        let enc = bzip2(&raw, "-1");
        let mut calls = 0;
        let out = attempt(&enc, 4, 120_000, |dst, end| {
            calls += 1;
            if calls == 2 {
                assert_eq!(&dst[..90_000], &raw[..90_000]);
                // Real TryReserveError without a process-wide OOM.
                return grow(dst, usize::MAX);
            }
            grow(dst, end)
        });
        assert_eq!(calls, 2);
        assert!(out.is_none());
        let (bytes, fallback) = recover(&enc, 4, out).unwrap();
        assert!(fallback);
        assert!(bytes == raw);
    }

    #[test]
    fn late_corruption_after_multiple_growths_preserves_error() {
        let mut enc = bzip2(&noise(315_000), "-1");
        let n = enc.len();
        enc[n - 2] ^= 0x40;
        let mut calls = 0;
        let out = attempt(&enc, 4, 120_000, |dst, end| {
            calls += 1;
            grow(dst, end)
        });
        assert!(calls >= 3);
        assert!(out.is_none());
        assert_eq!(
            recover(&enc, 4, out).unwrap_err(),
            crate::decode_parallel(&enc, 4).unwrap_err()
        );
    }

    #[test]
    fn linear_finish_matches_the_ring_at_run_and_tile_boundaries() {
        let k = Kernels::detect();
        for lead in [0, 1, PAGE - 1, PAGE, PAGE + 1, PAGE * 3 - 2] {
            let mut buf = Buffer {
                pre: (0..lead).map(|i| (i % 31) as u8).collect(),
                ..Default::default()
            };
            for count in 0..=255u8 {
                let c = 45 + count % 191;
                buf.pre.extend_from_slice(&[c, c, c, c, count]);
                if count % 3 == 0 {
                    buf.pre.extend_from_slice(b"abc");
                }
            }
            buf.pre.extend_from_slice(b"tail");
            let total = rle::plan(&buf.pre, &mut buf.runs, k).unwrap();
            let mut expected = vec![0; total];
            let mut expander = rle::Expand::new(&buf.pre, &buf.runs);
            for piece in expected.chunks_mut(331) {
                assert!(expander.fill_next(piece));
            }
            let mut actual = vec![0x5d; total + 32];
            let crc = buf.finish(&mut actual[15..15 + total], k);
            assert_eq!(crc, Some(crate::crc::crc32(&expected, k)));
            assert!(actual[15..15 + total] == expected);
            assert_eq!(&actual[..15], &[0x5d; 15]);
            assert_eq!(&actual[15 + total..], &[0x5d; 17]);
            assert!(buf.finish(&mut actual[..total - 1], k).is_none());
            assert!(buf.finish(&mut actual[..total + 1], k).is_none());
        }
    }

    /// Literal and fill pieces around the fixed 32-byte width, ending from
    /// zero to forty bytes before the end of both the source and the output.
    #[test]
    fn linear_finish_is_exact_around_the_short_piece_width() {
        let k = Kernels::detect();
        for lit in [0usize, 1, 27, 28, 29, 31, 32, 33, 34, 64] {
            for count in [0u8, 1, 27, 28, 29, 31, 32, 33, 34, 255] {
                for tail in 0..=40usize {
                    let mut buf = Buffer::default();
                    for c in *b"xy" {
                        buf.pre.extend((0..lit).map(|i| (i % 31) as u8));
                        buf.pre.extend_from_slice(&[c, c, c, c, count]);
                    }
                    buf.pre.extend((0..tail).map(|i| 100 + (i % 31) as u8));
                    let mut expected = Vec::new();
                    for c in *b"xy" {
                        expected.extend((0..lit).map(|i| (i % 31) as u8));
                        expected.resize(expected.len() + 4 + usize::from(count), c);
                    }
                    expected.extend((0..tail).map(|i| 100 + (i % 31) as u8));
                    let total = rle::plan(&buf.pre, &mut buf.runs, k).unwrap();
                    assert_eq!(total, expected.len());
                    let mut actual = vec![0x5d; total + 80];
                    let crc = buf.finish(&mut actual[40..40 + total], k);
                    assert_eq!(crc, Some(crate::crc::crc32(&expected, k)));
                    assert!(actual[40..40 + total] == expected);
                    assert!(actual[..40].iter().all(|&b| b == 0x5d));
                    assert!(actual[40 + total..].iter().all(|&b| b == 0x5d));
                }
            }
        }
    }
}

#[cfg(all(test, not(miri)))]
mod pool_tests;

pub(crate) mod budget;
pub(crate) mod frames;
#[doc(hidden)]
pub use budget::decode_direct_within;
