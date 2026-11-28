#![forbid(unsafe_code)]
//! The sequential part of the decode: a .bz2's streams read in order, each block's header
//! and symbols (block.rs), each stream's header and end, its combined CRC checked. The
//! input comes from a `Source`: a slice, or chunks arriving on a channel (parallel.rs),
//! held only from the block being read on.

use super::bits::Bits;
use super::block::{self, ActiveLane, HeaderItem, Item, ScanScratch, Symbols};
use super::{Error, ErrorKind};
use std::collections::VecDeque;
use std::sync::mpsc;

/// The input, by absolute byte offset
pub trait Source {
    /// Every byte held from `from` on: at least `want` bytes unless the input ends sooner,
    /// and whether it has ended (all of it to its end is then given). Err(Cancelled) if the
    /// decode was stopped.
    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind>;
    /// No byte before `upto` will be asked for again
    fn release(&mut self, _upto: u64) {}
}

pub struct SliceSource<'a>(pub &'a [u8]);

impl Source for SliceSource<'_> {
    fn view(&mut self, from: u64, _want: usize) -> Result<(&[u8], bool), ErrorKind> {
        Ok((self.0.get(from as usize..).unwrap_or(&[]), true))
    }
}

#[allow(clippy::large_enum_variant)] // (as block.rs's Item: moved once a block)
pub enum Event {
    /// a block's symbols; its index (counted across streams), first bit and end bit (the
    /// next item's first); its stream (counted from 0) and that stream's level
    Block {
        index: u64,
        bit: u64,
        end: u64,
        stream: u64,
        level: u32,
        symbols: Symbols,
    },
    /// the input's end, after a whole stream
    Done,
}

enum State {
    Header { first: bool },
    Stream { level: u32, combined: u32 },
    Done,
}

/// The input a block's read first asks for, doubled while a block runs past it (a real
/// block is at most ~4.2 MB compressed; nearly all are under 1 MB), up to MAX_ITEM
const LOOKAHEAD: usize = 2 << 20;
const MAX_ITEM: usize = 64 << 20;

pub struct Scanner<S> {
    src: S,
    /// the next item's first bit
    bit: u64,
    state: State,
    blocks: u64,
    streams: u64,
    lookahead: usize,
    scratch: ScanScratch,
}

impl<S: Source> Scanner<S> {
    pub fn new(src: S) -> Self {
        Scanner {
            src,
            bit: 0,
            state: State::Header { first: true },
            blocks: 0,
            streams: 0,
            lookahead: LOOKAHEAD,
            scratch: ScanScratch::default(),
        }
    }

    /// The next block (its symbols read into `syms`, reused), or the input's end
    pub fn next(&mut self, mut syms: Vec<u16>) -> Result<Event, Error> {
        loop {
            match self.state {
                State::Done => return Ok(Event::Done),
                State::Header { first } => {
                    let at = self.bit;
                    let err = |kind| Error {
                        kind,
                        block: None,
                        bit: Some(at),
                    };
                    let (data, eof) = self.src.view(at / 8, 4).map_err(err)?;
                    if data.is_empty() && eof {
                        if first {
                            return Err(err(ErrorKind::Empty));
                        }
                        self.state = State::Done;
                        continue;
                    }
                    match data {
                        [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => {
                            self.state = State::Stream {
                                level: (l - b'0') as u32,
                                combined: 0,
                            };
                            self.bit += 32;
                        }
                        _ => {
                            return Err(err(if first {
                                ErrorKind::NotBz2
                            } else {
                                ErrorKind::TrailingData
                            }))
                        }
                    }
                }
                State::Stream { level, combined } => {
                    let at = self.bit;
                    let index = self.blocks;
                    let err = |kind| Error {
                        kind,
                        block: Some(index),
                        bit: Some(at),
                    };
                    let base = at / 8;
                    let (data, eof) = self.src.view(base, self.lookahead).map_err(err)?;
                    let mut br = Bits::at(data, at % 8);
                    let item =
                        block::read_item_with_scratch(&mut br, level, syms, &mut self.scratch);
                    let used = br.bit_pos() - at % 8;
                    if br.overran() {
                        // an item past the input held: more input, or the input's end
                        if eof {
                            return Err(err(ErrorKind::Truncated));
                        }
                        if self.lookahead >= MAX_ITEM {
                            return Err(err(ErrorKind::BlockTooLarge));
                        }
                        self.lookahead = (self.lookahead * 2).max(data.len() + 1).min(MAX_ITEM);
                        syms = match item {
                            Ok(Item::Block(b)) => b.syms,
                            Ok(Item::End(_)) => Vec::new(),
                            Err((_, s)) => s,
                        };
                        continue;
                    }
                    self.bit += used;
                    self.src.release(self.bit / 8);
                    match item.map_err(|(kind, _)| err(kind))? {
                        Item::End(stored) => {
                            if stored != combined {
                                return Err(err(ErrorKind::StreamCrc {
                                    stored,
                                    computed: combined,
                                }));
                            }
                            // the next stream starts at a byte
                            self.bit = self.bit.div_ceil(8) * 8;
                            self.state = State::Header { first: false };
                            self.streams += 1;
                            syms = Vec::new();
                        }
                        Item::Block(symbols) => {
                            // (the stored CRC: each block's computed CRC is checked
                            // against it by its worker, in order before this stream's end)
                            self.state = State::Stream {
                                level,
                                combined: combined.rotate_left(1) ^ symbols.crc,
                            };
                            self.blocks += 1;
                            let (end, stream) = (self.bit, self.streams);
                            return Ok(Event::Block {
                                index,
                                bit: at,
                                end,
                                stream,
                                level,
                                symbols,
                            });
                        }
                    }
                }
            }
        }
    }
}

// ---- Two-lane interleaved scanner over an in-memory slice ----

/// Minimum input size to activate the magic finder and two-lane lockstep path; smaller files
/// (such as single-block or tiny guard corpora) run directly through single-lane scanning with
/// zero setup overhead.
const TWO_LANE_MIN_BYTES: usize = 4 * 1024;
/// Minimum input size to spawn a dedicated helper thread for `FinderMode::HelperThread`.
const HELPER_THREAD_MIN_BYTES: usize = 128 * 1024;
/// Byte chunk size scanned per inline finder increment.
const INLINE_FIND_CHUNK: usize = 512 * 1024;
/// Byte chunk size scanned per helper-thread finder batch.
const HELPER_FIND_CHUNK: usize = 256 * 1024;
/// Maximum number of completed speculative blocks held ahead of the verified chain cursor.
const MAX_SPEC_QUEUE: usize = 2;
/// Maximum consecutive false-positive / corrupt speculative candidates skipped per step.
const MAX_SPEC_SKIPS: usize = 8;

/// How [`TwoLaneScanner`] discovers speculative `BLOCK_MAGIC` start bits for lane B.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinderMode {
    /// Scan for `BLOCK_MAGIC` inline on the scanner thread in bounded chunks ahead of the cursor.
    Inline,
    /// Scan for `BLOCK_MAGIC` on a scoped helper thread (falls back to `Inline` below 128 KiB).
    HelperThread,
}

enum CandFeed {
    Inline {
        cursor: usize,
    },
    Channel {
        rx: mpsc::Receiver<Vec<u64>>,
        done: bool,
    },
}

struct ReadySpec {
    start_bit: u64,
    end_bit: u64,
    level: u32,
    symbols: Symbols,
}

/// Spawn a zero-copy helper thread inside `scope` that scans `data` for bit-aligned
/// `BLOCK_MAGIC` positions and streams batches in ascending bit order.
pub fn spawn_magic_finder<'scope, 'env>(
    scope: &'scope std::thread::Scope<'scope, 'env>,
    data: &'env [u8],
) -> mpsc::Receiver<Vec<u64>> {
    let (tx, rx) = mpsc::sync_channel::<Vec<u64>>(64);
    scope.spawn(move || {
        let mut offset = 0usize;
        while offset < data.len() {
            let end = (offset + HELPER_FIND_CHUNK).min(data.len());
            let mut batch = Vec::with_capacity(64);
            block::find_block_magics(data, 0, offset, end, &mut batch);
            if !batch.is_empty() && tx.send(batch).is_err() {
                break;
            }
            offset = end;
        }
    });
    rx
}

/// Scanner-shaped rolling two-lane Huffman scanner over an in-memory `.bz2` slice.
///
/// Interleaves two blocks' A3 Huffman lookup chains in one thread (register-resident lockstep
/// 5-step batches) while lane B's speculative start bits come from a real bit-aligned
/// `BLOCK_MAGIC` finder. Every speculative block is verified (`a_end_bit == b_start_bit` and
/// matching stream `level`) before emission; false positives and speculative errors are silently
/// discarded so all symbols, bit positions, and `libbzip2`-parity errors match [`Scanner`]
/// identically.
pub struct TwoLaneScanner<'a> {
    data: &'a [u8],
    bit: u64,
    state: State,
    blocks: u64,
    streams: u64,
    min_two_lane_bytes: usize,
    scratch_a: ScanScratch,
    scratch_b: Option<ScanScratch>,
    lane_b: Option<ActiveLane>,
    ready_spec: VecDeque<ReadySpec>,
    free_syms: Vec<Vec<u16>>,
    cands: Vec<u64>,
    cand_idx: usize,
    feed: CandFeed,
}

impl<'a> TwoLaneScanner<'a> {
    /// Create a two-lane scanner using the inline 4-byte-stride `BLOCK_MAGIC` finder.
    pub fn new_inline(data: &'a [u8]) -> Self {
        Self::new_with_feed(data, CandFeed::Inline { cursor: 0 })
    }

    /// Create a two-lane scanner fed by an external `BLOCK_MAGIC` candidate channel
    /// (e.g. [`spawn_magic_finder`]).
    pub fn with_channel(data: &'a [u8], rx: mpsc::Receiver<Vec<u64>>) -> Self {
        Self::new_with_feed(data, CandFeed::Channel { rx, done: false })
    }

    fn new_with_feed(data: &'a [u8], feed: CandFeed) -> Self {
        Self {
            data,
            bit: 0,
            state: State::Header { first: true },
            blocks: 0,
            streams: 0,
            min_two_lane_bytes: TWO_LANE_MIN_BYTES,
            scratch_a: ScanScratch::default(),
            scratch_b: None,
            lane_b: None,
            ready_spec: VecDeque::new(),
            free_syms: Vec::new(),
            cands: Vec::new(),
            cand_idx: 0,
            feed,
        }
    }

    #[cfg(test)]
    pub(crate) fn set_min_two_lane_bytes(&mut self, n: usize) {
        self.min_two_lane_bytes = n;
    }

    /// Scan all blocks of `data` in order with either [`FinderMode::Inline`] or
    /// [`FinderMode::HelperThread`], invoking `on_block` for each verified block event.
    pub fn scan_all(
        data: &'a [u8],
        mode: FinderMode,
        mut on_block: impl FnMut(Event) -> Vec<u16>,
    ) -> Result<(), Error> {
        if data.len() < TWO_LANE_MIN_BYTES {
            let mut sc = Scanner::new(SliceSource(data));
            let mut syms = Vec::new();
            loop {
                match sc.next(syms)? {
                    Event::Done => return Ok(()),
                    ev @ Event::Block { .. } => {
                        syms = on_block(ev);
                    }
                }
            }
        }
        let mut run_scanner = |scanner: &mut TwoLaneScanner<'a>| -> Result<(), Error> {
            let mut syms = Vec::new();
            loop {
                match scanner.next(syms)? {
                    Event::Done => return Ok(()),
                    ev @ Event::Block { .. } => {
                        syms = on_block(ev);
                    }
                }
            }
        };
        match mode {
            FinderMode::Inline => {
                let mut scanner = TwoLaneScanner::new_inline(data);
                run_scanner(&mut scanner)
            }
            FinderMode::HelperThread if data.len() >= HELPER_THREAD_MIN_BYTES => {
                std::thread::scope(|scope| {
                    let rx = spawn_magic_finder(scope, data);
                    let mut scanner = TwoLaneScanner::with_channel(data, rx);
                    run_scanner(&mut scanner)
                })
            }
            FinderMode::HelperThread => {
                let mut scanner = TwoLaneScanner::new_inline(data);
                run_scanner(&mut scanner)
            }
        }
    }

    fn recycle_syms(&mut self, mut buf: Vec<u16>) {
        if buf.capacity() > 0 && self.free_syms.len() < 4 {
            buf.clear();
            self.free_syms.push(buf);
        }
    }

    fn take_spec_syms(&mut self) -> Vec<u16> {
        self.free_syms.pop().unwrap_or_default()
    }

    fn clear_speculative(&mut self) {
        if let Some(b) = self.lane_b.take() {
            self.recycle_syms(b.syms);
        }
        while let Some(spec) = self.ready_spec.pop_front() {
            self.recycle_syms(spec.symbols.syms);
        }
    }

    /// Advance candidate feed until we find a `BLOCK_MAGIC` bit `>= min_bit`, or none remain.
    fn next_candidate(&mut self, min_bit: u64) -> Option<u64> {
        loop {
            while self.cand_idx < self.cands.len() && self.cands[self.cand_idx] < min_bit {
                self.cand_idx += 1;
            }
            if self.cand_idx < self.cands.len() {
                let bit = self.cands[self.cand_idx];
                self.cand_idx += 1;
                return Some(bit);
            }
            // Compact consumed prefix before refilling
            self.cands.clear();
            self.cand_idx = 0;
            match &mut self.feed {
                CandFeed::Inline { cursor } => {
                    if *cursor >= self.data.len() {
                        return None;
                    }
                    let start = (*cursor).max((min_bit / 8) as usize);
                    if start >= self.data.len() {
                        *cursor = self.data.len();
                        return None;
                    }
                    let end = (start + INLINE_FIND_CHUNK).min(self.data.len());
                    block::find_block_magics(self.data, 0, start, end, &mut self.cands);
                    *cursor = end;
                }
                CandFeed::Channel { rx, done } => {
                    if *done {
                        return None;
                    }
                    match rx.recv() {
                        Ok(batch) => {
                            self.cands = batch;
                        }
                        Err(_) => {
                            *done = true;
                            return None;
                        }
                    }
                }
            }
        }
    }

    /// Try to populate `lane_b` with the next valid speculative block starting at `>= min_bit`.
    fn try_fill_lane_b(&mut self, min_bit: u64, level: u32) {
        if self.lane_b.is_some()
            || self.ready_spec.len() >= MAX_SPEC_QUEUE
            || self.data.len() < self.min_two_lane_bytes
        {
            return;
        }
        let mut search_from = min_bit;
        for _ in 0..MAX_SPEC_SKIPS {
            let Some(cand_bit) = self.next_candidate(search_from) else {
                return;
            };
            if self.scratch_b.is_none() {
                self.scratch_b = Some(ScanScratch::default());
            }
            let mut br = Bits::at(self.data, cand_bit);
            let sb = self.scratch_b.as_mut().unwrap();
            match block::parse_block_header(&mut br, level, sb) {
                Ok(HeaderItem::Block(hdr)) if !br.overran() => {
                    let buf = self.take_spec_syms();
                    let sb_ref = self.scratch_b.as_ref().unwrap();
                    self.lane_b = Some(ActiveLane::new(
                        cand_bit,
                        level,
                        hdr,
                        buf,
                        sb_ref,
                        self.data.len(),
                    ));
                    return;
                }
                _ => {
                    // False-positive BLOCK_MAGIC or corrupt speculative header: skip silently.
                    search_from = cand_bit + 1;
                }
            }
        }
    }

    /// The next verified block (its symbols returned in `Event::Block`), or [`Event::Done`].
    pub fn next(&mut self, mut syms: Vec<u16>) -> Result<Event, Error> {
        loop {
            match self.state {
                State::Done => return Ok(Event::Done),
                State::Header { first } => {
                    let at = self.bit;
                    let err = |kind| Error {
                        kind,
                        block: None,
                        bit: Some(at),
                    };
                    let slice = self.data.get((at / 8) as usize..).unwrap_or(&[]);
                    if slice.is_empty() {
                        if first {
                            return Err(err(ErrorKind::Empty));
                        }
                        self.state = State::Done;
                        continue;
                    }
                    match slice {
                        [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => {
                            self.state = State::Stream {
                                level: (l - b'0') as u32,
                                combined: 0,
                            };
                            self.bit += 32;
                        }
                        _ => {
                            return Err(err(if first {
                                ErrorKind::NotBz2
                            } else {
                                ErrorKind::TrailingData
                            }))
                        }
                    }
                }
                State::Stream { level, combined } => {
                    let at = self.bit;
                    let index = self.blocks;
                    let err = |kind| Error {
                        kind,
                        block: Some(index),
                        bit: Some(at),
                    };

                    // Fast single-lane path for tiny files (< min_two_lane_bytes)
                    if self.data.len() < self.min_two_lane_bytes {
                        let mut br = Bits::at(self.data, at);
                        let item = block::read_item_with_scratch(
                            &mut br,
                            level,
                            syms,
                            &mut self.scratch_a,
                        );
                        if br.overran() {
                            return Err(err(ErrorKind::Truncated));
                        }
                        let end = br.bit_pos();
                        self.bit = end;
                        match item.map_err(|(kind, _)| err(kind))? {
                            Item::End(stored) => {
                                if stored != combined {
                                    return Err(err(ErrorKind::StreamCrc {
                                        stored,
                                        computed: combined,
                                    }));
                                }
                                self.bit = self.bit.div_ceil(8) * 8;
                                self.state = State::Header { first: false };
                                self.streams += 1;
                                syms = Vec::new();
                                continue;
                            }
                            Item::Block(symbols) => {
                                self.state = State::Stream {
                                    level,
                                    combined: combined.rotate_left(1) ^ symbols.crc,
                                };
                                self.blocks += 1;
                                let stream = self.streams;
                                return Ok(Event::Block {
                                    index,
                                    bit: at,
                                    end,
                                    stream,
                                    level,
                                    symbols,
                                });
                            }
                        }
                    }

                    // 1. Check verified hit at front of `ready_spec` (discard false positives < at)
                    while let Some(front) = self.ready_spec.front() {
                        if front.start_bit < at {
                            let stale = self.ready_spec.pop_front().unwrap();
                            self.recycle_syms(stale.symbols.syms);
                        } else {
                            break;
                        }
                    }
                    if let Some(front) = self.ready_spec.front() {
                        if front.start_bit == at && front.level == level {
                            let spec = self.ready_spec.pop_front().unwrap();
                            self.recycle_syms(syms);
                            self.bit = spec.end_bit;
                            self.state = State::Stream {
                                level,
                                combined: combined.rotate_left(1) ^ spec.symbols.crc,
                            };
                            self.blocks += 1;
                            let stream = self.streams;
                            return Ok(Event::Block {
                                index,
                                bit: at,
                                end: spec.end_bit,
                                stream,
                                level,
                                symbols: spec.symbols,
                            });
                        }
                    }

                    // 2. Check if active `lane_b` starts at `at` (promote to `lane_a` via O(1) swap)
                    let mut lane_a: Option<ActiveLane> = None;
                    if let Some(ref b) = self.lane_b {
                        if b.start_bit < at {
                            let stale = self.lane_b.take().unwrap();
                            self.recycle_syms(stale.syms);
                        } else if b.start_bit == at && b.level == level {
                            let promoted = self.lane_b.take().unwrap();
                            if let Some(sb) = self.scratch_b.as_mut() {
                                std::mem::swap(&mut self.scratch_a, sb);
                            }
                            self.recycle_syms(syms);
                            syms = Vec::new();
                            lane_a = Some(promoted);
                        }
                    }

                    // 3. Otherwise parse verified item at `at` into `scratch_a`
                    if lane_a.is_none() {
                        let mut br = Bits::at(self.data, at);
                        let parsed = block::parse_block_header(&mut br, level, &mut self.scratch_a);
                        if br.overran() {
                            self.clear_speculative();
                            return Err(err(ErrorKind::Truncated));
                        }
                        match parsed.map_err(err)? {
                            HeaderItem::End(stored) => {
                                if stored != combined {
                                    self.clear_speculative();
                                    return Err(err(ErrorKind::StreamCrc {
                                        stored,
                                        computed: combined,
                                    }));
                                }
                                self.bit = br.bit_pos().div_ceil(8) * 8;
                                self.state = State::Header { first: false };
                                self.streams += 1;
                                continue;
                            }
                            HeaderItem::Block(hdr) => {
                                lane_a = Some(ActiveLane::new(
                                    at,
                                    level,
                                    hdr,
                                    syms,
                                    &self.scratch_a,
                                    self.data.len(),
                                ));
                            }
                        }
                    }

                    // 4. Rolling two-lane execution until verified `lane_a` finishes
                    let mut a = lane_a.unwrap();
                    while !a.done {
                        if self.lane_b.is_none() {
                            let min_b = self
                                .ready_spec
                                .back()
                                .map(|s| s.end_bit)
                                .unwrap_or(a.start_bit + 48);
                            self.try_fill_lane_b(min_b, level);
                        }
                        if let Some(mut b) = self.lane_b.take() {
                            let sb = self.scratch_b.as_mut().unwrap();
                            block::decode_pair_step(
                                &mut a,
                                &mut self.scratch_a,
                                &mut b,
                                sb,
                                self.data,
                            );
                            if b.done {
                                if b.result.is_ok() && !b.r.overran(self.data) {
                                    let end_bit = b.r.bit_pos();
                                    let start_bit = b.start_bit;
                                    let b_level = b.level;
                                    self.ready_spec.push_back(ReadySpec {
                                        start_bit,
                                        end_bit,
                                        level: b_level,
                                        symbols: b.into_symbols(),
                                    });
                                } else {
                                    // Speculative failure: discard without surfacing an error.
                                    self.recycle_syms(b.syms);
                                }
                            } else {
                                self.lane_b = Some(b);
                            }
                        } else {
                            block::decode_single_lane(&mut a, &mut self.scratch_a, self.data);
                        }
                    }

                    // 5. Finalize verified `lane_a`
                    if a.r.overran(self.data) {
                        self.clear_speculative();
                        return Err(err(ErrorKind::Truncated));
                    }
                    if let Err(kind) = a.result {
                        self.clear_speculative();
                        return Err(err(kind));
                    }
                    let end = a.r.bit_pos();
                    let symbols = a.into_symbols();
                    self.bit = end;
                    self.state = State::Stream {
                        level,
                        combined: combined.rotate_left(1) ^ symbols.crc,
                    };
                    self.blocks += 1;
                    let stream = self.streams;
                    return Ok(Event::Block {
                        index,
                        bit: at,
                        end,
                        stream,
                        level,
                        symbols,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BLOCK_MAGIC;

    type BlockRecord = (u64, u64, u64, u32, u32, Vec<u16>);

    fn collect_single(data: &[u8]) -> Result<Vec<BlockRecord>, Error> {
        let mut sc = Scanner::new(SliceSource(data));
        let mut out = Vec::new();
        let mut syms = Vec::new();
        loop {
            match sc.next(syms)? {
                Event::Done => return Ok(out),
                Event::Block {
                    index,
                    bit,
                    end,
                    level,
                    symbols,
                    ..
                } => {
                    out.push((index, bit, end, level, symbols.crc, symbols.syms.clone()));
                    syms = symbols.syms;
                }
            }
        }
    }

    fn collect_two_lane(
        data: &[u8],
        mode: FinderMode,
        force_two_lane: bool,
    ) -> Result<Vec<BlockRecord>, Error> {
        let mut out = Vec::new();
        let mut run = |sc: &mut TwoLaneScanner<'_>| -> Result<(), Error> {
            if force_two_lane {
                sc.set_min_two_lane_bytes(0);
            }
            let mut syms = Vec::new();
            loop {
                match sc.next(syms)? {
                    Event::Done => return Ok(()),
                    Event::Block {
                        index,
                        bit,
                        end,
                        level,
                        symbols,
                        ..
                    } => {
                        out.push((index, bit, end, level, symbols.crc, symbols.syms.clone()));
                        syms = symbols.syms;
                    }
                }
            }
        };
        match mode {
            FinderMode::Inline => {
                let mut sc = TwoLaneScanner::new_inline(data);
                run(&mut sc)?;
            }
            FinderMode::HelperThread => {
                std::thread::scope(|scope| {
                    let rx = spawn_magic_finder(scope, data);
                    let mut sc = TwoLaneScanner::with_channel(data, rx);
                    run(&mut sc)
                })?;
            }
        }
        Ok(out)
    }

    /// Naive bit-by-bit reference finder for `BLOCK_MAGIC`.
    fn find_block_magics_naive(data: &[u8]) -> Vec<u64> {
        let mut out = Vec::new();
        let mut w = 0u64;
        let mask48 = (1u64 << 48) - 1;
        for (i, &b) in data.iter().enumerate() {
            for j in 0..8u64 {
                w = (w << 1) | (((b >> (7 - j)) & 1) as u64);
                let n = (i as u64) * 8 + j + 1;
                if n >= 48 && (w & mask48) == BLOCK_MAGIC {
                    out.push(n - 48);
                }
            }
        }
        out
    }

    fn plant_48_bits(buf: &mut [u8], bit_pos: u64, val: u64) {
        for j in 0..48u64 {
            let bit = bit_pos + j;
            let byte = (bit / 8) as usize;
            let sh = 7 - (bit % 8);
            let b = ((val >> (47 - j)) & 1) as u8;
            buf[byte] = (buf[byte] & !(1 << sh)) | (b << sh);
        }
    }

    #[test]
    fn finder_matches_naive_at_all_shifts_and_boundaries() {
        // Test every shift 0..8, near-start, near-end, and across chunk boundaries (Miri-safe).
        let mut data = vec![0u8; 256];
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        for b in &mut data {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x as u8;
        }
        let positions = [0u64, 9, 18, 27, 100, 101 + 48, 300, 513, 1023, 1998, 2000];
        for &p in &positions {
            if p + 48 <= (data.len() as u64) * 8 {
                plant_48_bits(&mut data, p, BLOCK_MAGIC);
            }
        }
        let want = find_block_magics_naive(&data);
        let mut got = Vec::new();
        block::find_block_magics(&data, 0, 0, data.len(), &mut got);
        assert_eq!(got, want);

        // Chunked scan across arbitrary split points must equal whole-slice scan identically.
        for step in [1usize, 3, 7, 16, 31, 64] {
            let mut chunked = Vec::new();
            let mut off = 0;
            while off < data.len() {
                let end = (off + step).min(data.len());
                block::find_block_magics(&data, 0, off, end, &mut chunked);
                off = end;
            }
            assert_eq!(chunked, want, "chunk step {step}");
        }
    }

    /// Build a multi-block `.bz2` stream using the crate's test helper data (no external binary
    /// needed, so Miri can run this test directly).
    fn sample_multi_block_bz2() -> Vec<u8> {
        // A valid minimal single-block level-1 bzip2 stream ("hello world\n"), repeated 5 times
        // as a concatenated multi-stream .bz2 (exercising multi-block, stream boundaries, and
        // two-lane rolling decode cleanly under Miri).
        const ONE_STREAM: &[u8] = &[
            0x42, 0x5a, 0x68, 0x31, 0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0x4e, 0xec, 0xe8, 0x36,
            0x00, 0x00, 0x02, 0x51, 0x80, 0x00, 0x10, 0x40, 0x00, 0x06, 0x44, 0x90, 0x80, 0x20,
            0x00, 0x31, 0x06, 0x4c, 0x41, 0x01, 0xa7, 0xa9, 0xa5, 0x80, 0xbb, 0x94, 0x31, 0xf8,
            0xbb, 0x92, 0x29, 0xc2, 0x84, 0x82, 0x77, 0x67, 0x41, 0xb0,
        ];
        let mut out = Vec::with_capacity(ONE_STREAM.len() * 5);
        for _ in 0..5 {
            out.extend_from_slice(ONE_STREAM);
        }
        out
    }

    /// Build a single stream containing multiple real blocks, plus a synthetic stream where a
    /// false-positive `BLOCK_MAGIC` (`0x314159265359`) is planted inside compressed payload bits.
    fn build_planted_false_magic_stream() -> Vec<u8> {
        // Construct a valid 3-block bzip2 stream where block 0's Huffman-coded payload bits
        // literally contain the 48-bit pattern BLOCK_MAGIC (0x314159265359)!
        // With a 2-symbol alphabet (in_use = {0, 1}, alpha = 4: RUNA=0, RUNB=1, sym=2, EOB=3),
        // flat 2-bit codes map: 00->RUNA, 01->RUNB, 10->sym2, 11->EOB.
        // Better: with 3-bit codes for 8 symbols (in_use = {0..6}, alpha = 8), we can choose
        // codes so RUNA=000..sym5=101, sym6=110, EOB=111. Any 48-bit pattern containing no `111`
        // triple (or splitting bits across a 3-bit code where EOB is 111!) can be emitted verbatim!
        // Check `BLOCK_MAGIC = 0x3141_5926_5359` in binary (48 bits = 16 x 3-bit chunks):
        //   0x314 = 001_100_010_100
        //   0x159 = 000_101_011_001
        //   0x265 = 010_011_001_011 -> wait, check 3-bit chunks of 0x314159265359:
        //   001 100 010 100 000 101 011 001 001 001 100 101 001 101 011 001
        // NONE of the sixteen 3-bit chunks is `111`!! Every single 3-bit chunk is in 0..=6!!
        // So with an 8-symbol alphabet (in_use = 6 bytes, alpha = 8, all code lengths = 3, EOB = 7
        // = 0b111), emitting those 16 symbols literally writes the exact 48-bit BLOCK_MAGIC
        // (`0x314159265359`) bit-for-bit inside block 0's valid compressed payload!
        struct W {
            out: Vec<u8>,
            n: u64,
        }
        impl W {
            fn put(&mut self, v: u64, bits: u32) {
                for i in (0..bits).rev() {
                    if self.n % 8 == 0 {
                        self.out.push(0);
                    }
                    if (v >> i) & 1 == 1 {
                        *self.out.last_mut().unwrap() |= 0x80 >> (self.n % 8);
                    }
                    self.n += 1;
                }
            }
        }

        let mut w = W {
            out: Vec::new(),
            n: 0,
        };
        // Stream header: BZh9
        for &b in b"BZh9" {
            w.put(b as u64, 8);
        }
        let mut combined_crc = 0u32;
        for blk in 0..4u32 {
            let crc = 0x1234_5670 + blk;
            combined_crc = combined_crc.rotate_left(1) ^ crc;
            w.put(BLOCK_MAGIC, 48);
            w.put(crc as u64, 32);
            w.put(0, 1); // not randomised
            w.put(0, 24); // orig_ptr = 0
                          // in_use16: group 0 used (bit 15 = 1)
            w.put(0x8000, 16);
            // 6 symbols in use (bytes 0..6) -> alpha = 8 (0..=6 non-EOB, 7 = EOB)
            w.put(0xfc00, 16);
            // n_groups = 2, n_sel = 4 (200 symbols capacity, triggers multiple batches)
            w.put(2, 3);
            w.put(4, 15);
            // 4 selectors all 0 (unary: 0, 0, 0, 0)
            for _ in 0..4 {
                w.put(0, 1);
            }
            // 2 Huffman tables, all 8 code lengths = 3
            for _ in 0..2 {
                w.put(3, 5); // start length = 3
                for _ in 0..8 {
                    w.put(0, 1); // delta = 0
                }
            }
            // Emit valid symbols whose bits contain the exact 48-bit BLOCK_MAGIC in block 0 & 1!
            // First emit a 1-bit offset on block 1 by emitting 1 symbol (3 bits) before magic,
            // testing both byte-aligned and non-byte-aligned planted false positives!
            if blk == 1 {
                w.put(0b010, 3);
            }
            // Emit 48-bit BLOCK_MAGIC directly as sixteen 3-bit symbols (none is 0b111 = EOB!)
            // Verify at construction time that no 3-bit chunk is 7:
            for shift in (0..48).step_by(3).rev() {
                let sym = (BLOCK_MAGIC >> shift) & 7;
                assert_ne!(sym, 7);
                w.put(sym, 3);
            }
            // Emit 40 more non-EOB symbols so lockstep executes multiple 5-step batches
            for i in 0..40u64 {
                w.put(i % 7, 3);
            }
            // Emit EOB (0b111)
            w.put(0b111, 3);
        }
        w.put(block::END_MAGIC, 48);
        w.put(combined_crc as u64, 32);
        w.out
    }

    #[test]
    fn two_lane_matches_single_on_multistream_and_planted_false_magic() {
        for data in [sample_multi_block_bz2(), build_planted_false_magic_stream()] {
            // Confirm planted stream actually contains MORE BLOCK_MAGIC hits than real blocks!
            let want = collect_single(&data).unwrap();
            let mut found = Vec::new();
            block::find_block_magics(&data, 0, 0, data.len(), &mut found);
            if want.len() == 4 {
                assert!(
                    found.len() >= 8,
                    "expected >= 8 magic hits (4 real + 4 planted), got {}",
                    found.len()
                );
            }
            let got_inline = collect_two_lane(&data, FinderMode::Inline, true).unwrap();
            assert_eq!(got_inline, want, "inline mismatch");
            // Also test HelperThread mode (skipped under Miri only if needed; works under Miri too!)
            #[cfg(not(miri))]
            {
                let got_helper = collect_two_lane(&data, FinderMode::HelperThread, true).unwrap();
                assert_eq!(got_helper, want, "helper-thread mismatch");
            }
        }
    }

    #[test]
    fn two_lane_matches_libbzip2_error_attribution_with_speculative_discard() {
        let valid = build_planted_false_magic_stream();
        let blocks = collect_single(&valid).unwrap();
        assert_eq!(blocks.len(), 4);

        // 1. Truncated stream at various byte cuts (inside block 0, block 1, block 2, block 3, end)
        for cut in [
            5usize,
            (blocks[0].2 / 8) as usize - 2,
            (blocks[1].1 / 8) as usize + 8,
            (blocks[2].2 / 8) as usize - 1,
            valid.len() - 3,
        ] {
            let truncated = &valid[..cut];
            let want = collect_single(truncated).unwrap_err();
            let got = collect_two_lane(truncated, FinderMode::Inline, true).unwrap_err();
            assert_eq!(got.kind, want.kind, "truncation cut {cut} kind");
            assert_eq!(got.block, want.block, "truncation cut {cut} block");
            assert_eq!(got.bit, want.bit, "truncation cut {cut} bit");
        }

        // 2. Bad selector in block 1 (while block 2 after it is valid and speculatively decoded!)
        let mut bad_sel = valid.clone();
        // Selector bits of block 1 start at block1.bit + 48 + 32 + 1 + 24 + 16 + 16 + 3 + 15 = +155 bits.
        // With n_groups = 2, unary `11` (>= 2 ones) is BadSelector!
        let sel_bit = blocks[1].1 + 155;
        for j in 0..3u64 {
            let bit = sel_bit + j;
            bad_sel[(bit / 8) as usize] |= 0x80 >> (bit % 8);
        }
        let want_sel = collect_single(&bad_sel).unwrap_err();
        assert_eq!(want_sel.kind, ErrorKind::BadSelector);
        assert_eq!(want_sel.block, Some(1));
        let got_sel = collect_two_lane(&bad_sel, FinderMode::Inline, true).unwrap_err();
        assert_eq!(got_sel.kind, want_sel.kind);
        assert_eq!(got_sel.block, want_sel.block);
        assert_eq!(got_sel.bit, want_sel.bit);

        // 3. Bad Huffman code length in block 2 (while block 3 after it is valid!)
        let mut bad_len = valid.clone();
        // Code length of group 0 starts right after the 4 selector bits (0,0,0,0) = +159 bits:
        // 5-bit start length = 0 (invalid: must be 1..=20 -> BadCodeLength).
        let cl_bit = blocks[2].1 + 159;
        for j in 0..5u64 {
            let bit = cl_bit + j;
            bad_len[(bit / 8) as usize] &= !(0x80 >> (bit % 8));
        }
        let want_cl = collect_single(&bad_len).unwrap_err();
        assert_eq!(want_cl.kind, ErrorKind::BadCodeLength);
        assert_eq!(want_cl.block, Some(2));
        let got_cl = collect_two_lane(&bad_len, FinderMode::Inline, true).unwrap_err();
        assert_eq!(got_cl.kind, want_cl.kind);
        assert_eq!(got_cl.block, want_cl.block);
        assert_eq!(got_cl.bit, want_cl.bit);

        // 4. BadHuffmanCode (oversubscribed/incomplete code table hitting BAD LUT entry in block 1)
        // Set block 1's table 0 lengths to all 20 bits (incomplete code -> symbols hitting > limit -> BadHuffmanCode)
        let mut bad_huff = valid.clone();
        let h_bit = blocks[1].1 + 159;
        // Write 5-bit start = 20 (0b10100)
        for (j, bit_val) in [1u8, 0, 1, 0, 0].iter().enumerate() {
            let bit = h_bit + j as u64;
            let mask = 0x80 >> (bit % 8);
            if *bit_val == 1 {
                bad_huff[(bit / 8) as usize] |= mask;
            } else {
                bad_huff[(bit / 8) as usize] &= !mask;
            }
        }
        let want_bh = collect_single(&bad_huff).unwrap_err();
        assert_eq!(want_bh.kind, ErrorKind::BadHuffmanCode);
        assert_eq!(want_bh.block, Some(1));
        let got_bh = collect_two_lane(&bad_huff, FinderMode::Inline, true).unwrap_err();
        assert_eq!(got_bh.kind, want_bh.kind);
        assert_eq!(got_bh.block, want_bh.block);
        assert_eq!(got_bh.bit, want_bh.bit);
    }

    /// Step 1 discriminating paid A2+A3 benchmark: production single-lane `Scanner` vs
    /// `TwoLaneScanner` (`Inline` finder and `HelperThread` finder) across all corpora in
    /// `TWO_LANE_CORPORA_DIR` with `TWO_LANE_REPS` (default 17) interleaved rotated repeats.
    ///
    /// Run:
    ///   TWO_LANE_CORPORA_DIR=/tmp/two-lane-corpora cargo test --release --lib two_lane_step1_bench -- --ignored --nocapture
    #[test]
    #[ignore]
    fn two_lane_step1_bench() {
        use std::time::Instant;

        let dir = std::env::var("TWO_LANE_CORPORA_DIR").expect("TWO_LANE_CORPORA_DIR");
        let reps: usize = std::env::var("TWO_LANE_REPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(17);
        let names = [
            "wikidata", "text", "runs", "random", "records", "onebyte", "pattern",
        ];

        fn median(v: &mut [f64]) -> f64 {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[v.len() / 2]
        }

        eprintln!(
            "{:<10} {:>6} {:>10} {:>10} {:>10} {:>10} {:>10} {:>9} {:>9}",
            "corpus",
            "blocks",
            "single_ms",
            "inline_ms",
            "helper_ms",
            "finder_ms",
            "in/sgl",
            "hlp/sgl",
            "hlp_wins"
        );

        for name in names {
            let path = std::path::Path::new(&dir).join(format!("{name}.bz2"));
            let data = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

            // 1. Exact symbol- and bit-parity verification across all 3 arms
            let ref_blocks = collect_single(&data).unwrap();
            let got_inline = collect_two_lane(&data, FinderMode::Inline, false).unwrap();
            let got_helper = collect_two_lane(&data, FinderMode::HelperThread, false).unwrap();
            assert_eq!(got_inline, ref_blocks, "{name}: inline parity mismatch");
            assert_eq!(got_helper, ref_blocks, "{name}: helper parity mismatch");

            // 2. Price the standalone finder once for diagnostic visibility
            let mut tf = Vec::with_capacity(reps);
            for _ in 0..reps {
                let t0 = Instant::now();
                let mut cands = Vec::with_capacity(512);
                block::find_block_magics(&data, 0, 0, data.len(), &mut cands);
                std::hint::black_box(&cands);
                tf.push(t0.elapsed().as_secs_f64());
            }
            let finder_ms = median(&mut tf) * 1e3;

            // 3. Interleaved rotated paid A2+A3 timing (single vs inline vs helper)
            // For tiny corpora (< 100 KB), loop inner iterations so each sample is >= 1 ms
            let inner_iters: usize = if data.len() < 2_000 {
                200
            } else if data.len() < 100_000 {
                20
            } else {
                1
            };
            let (mut ts, mut ti, mut th) = (
                Vec::with_capacity(reps),
                Vec::with_capacity(reps),
                Vec::with_capacity(reps),
            );
            for rep in 0..reps {
                let order: [u8; 3] = [[0, 1, 2], [1, 2, 0], [2, 0, 1]][rep % 3];
                for arm in order {
                    let t0 = Instant::now();
                    for _ in 0..inner_iters {
                        match arm {
                            0 => {
                                let mut sc = Scanner::new(SliceSource(&data));
                                let mut syms = Vec::new();
                                loop {
                                    match sc.next(syms).unwrap() {
                                        Event::Done => break,
                                        Event::Block { symbols, .. } => {
                                            std::hint::black_box(&symbols.syms);
                                            syms = symbols.syms;
                                        }
                                    }
                                }
                            }
                            1 => {
                                TwoLaneScanner::scan_all(&data, FinderMode::Inline, |ev| {
                                    if let Event::Block { symbols, .. } = ev {
                                        std::hint::black_box(&symbols.syms);
                                        symbols.syms
                                    } else {
                                        Vec::new()
                                    }
                                })
                                .unwrap();
                            }
                            _ => {
                                TwoLaneScanner::scan_all(&data, FinderMode::HelperThread, |ev| {
                                    if let Event::Block { symbols, .. } = ev {
                                        std::hint::black_box(&symbols.syms);
                                        symbols.syms
                                    } else {
                                        Vec::new()
                                    }
                                })
                                .unwrap();
                            }
                        }
                    }
                    let dt = t0.elapsed().as_secs_f64() / (inner_iters as f64);
                    match arm {
                        0 => ts.push(dt),
                        1 => ti.push(dt),
                        _ => th.push(dt),
                    }
                }
            }

            let mut ri: Vec<f64> = ti.iter().zip(&ts).map(|(a, b)| a / b).collect();
            let mut rh: Vec<f64> = th.iter().zip(&ts).map(|(a, b)| a / b).collect();
            let h_wins = rh.iter().filter(|&&r| r < 1.0).count();
            let med_s = median(&mut ts) * 1e3;
            let med_i = median(&mut ti) * 1e3;
            let med_h = median(&mut th) * 1e3;
            let med_ri = median(&mut ri);
            let med_rh = median(&mut rh);
            eprintln!(
                "{:<10} {:>6} {:>10.3} {:>10.3} {:>10.3} {:>10.3} {:>10.4} {:>9.4} {:>4}/{:<4}",
                name,
                ref_blocks.len(),
                med_s,
                med_i,
                med_h,
                finder_ms,
                med_ri,
                med_rh,
                h_wins,
                reps
            );
        }
    }
}
