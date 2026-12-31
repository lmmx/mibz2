#![forbid(unsafe_code)]
//! The sequential part of the decode: a .bz2's streams read in order, each block's header
//! and symbols (block.rs), each stream's header and end, its combined CRC checked. The
//! input comes from a `Source`: a slice, or chunks arriving on a channel (parallel.rs),
//! held only from the block being read on.

use super::bits::Bits;
use super::block::{self, Item, ScanScratch, Symbols};
use super::{Error, ErrorKind};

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

/// The input the first block's read asks for. Each later one asks for a quarter more than
/// the recent blocks' largest (`Scanner::settle_lookahead`), within MIN_LOOKAHEAD and
/// LOOKAHEAD: input asked for past a block's end is input the source may have to copy to
/// hold in one piece. A block that runs past what it was given asks for LOOKAHEAD, then
/// twice as much each time, up to MAX_ITEM (a real block is at most ~4.2 MB compressed;
/// nearly all are under 1 MB).
const FIRST_LOOKAHEAD: usize = 128 << 10;
const MIN_LOOKAHEAD: usize = 64 << 10;
const LOOKAHEAD: usize = 1 << 20;
const MAX_ITEM: usize = 64 << 20;

pub struct Scanner<S> {
    src: S,
    /// the next item's first bit
    bit: u64,
    state: State,
    blocks: u64,
    streams: u64,
    /// the input the next read asks for
    lookahead: usize,
    /// the recent items' largest, in bytes: it falls by a sixteenth an item
    peak: usize,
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
            lookahead: FIRST_LOOKAHEAD,
            peak: 0,
            scratch: ScanScratch::default(),
        }
    }

    /// The next read's lookahead, after an item of `used` bits
    fn settle_lookahead(&mut self, used: u64) {
        let bytes = used.div_ceil(8) as usize;
        self.peak = bytes.max(self.peak - self.peak / 16);
        self.lookahead = (self.peak + self.peak / 4 + (4 << 10)).clamp(MIN_LOOKAHEAD, LOOKAHEAD);
    }

    /// The lookahead of a read again, its item past the `held` bytes it was given
    fn grow_lookahead(&mut self, held: usize) {
        self.lookahead = (self.lookahead * 2)
            .max(held + 1)
            .clamp(LOOKAHEAD, MAX_ITEM);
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
                    // keep `syms` across a stream's end: `read_item_with_scratch` drops the
                    // buffer it is given on `Item::End`, so hand it an empty one there
                    let given = if at_end_magic(data, at % 8) {
                        Vec::new()
                    } else {
                        std::mem::take(&mut syms)
                    };
                    let item =
                        block::read_item_with_scratch(&mut br, level, given, &mut self.scratch);
                    let used = br.bit_pos() - at % 8;
                    if br.overran() {
                        // an item past the input held: more input, or the input's end
                        if eof {
                            return Err(err(ErrorKind::Truncated));
                        }
                        if self.lookahead >= MAX_ITEM {
                            return Err(err(ErrorKind::BlockTooLarge));
                        }
                        let held = data.len();
                        self.grow_lookahead(held);
                        match item {
                            Ok(Item::Block(b)) => syms = b.syms,
                            Ok(Item::End(_)) => {}
                            Err((_, s)) => syms = s,
                        }
                        continue;
                    }
                    self.bit += used;
                    self.src.release(self.bit / 8);
                    self.settle_lookahead(used);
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

    /// Compact `u8` twin of [`Scanner::next`], decoding into a recycled [`SymBuf`] and
    /// preserving its capacity across concatenated streams.
    pub(crate) fn next_compact(&mut self, mut syms: block::SymBuf) -> Result<CompactEvent, Error> {
        loop {
            match self.state {
                State::Done => return Ok(CompactEvent::Done),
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
                    let item = block::read_item_compact_with_scratch(
                        &mut br,
                        level,
                        syms,
                        &mut self.scratch,
                    );
                    let used = br.bit_pos() - at % 8;
                    if br.overran() {
                        if eof {
                            return Err(err(ErrorKind::Truncated));
                        }
                        if self.lookahead >= MAX_ITEM {
                            return Err(err(ErrorKind::BlockTooLarge));
                        }
                        let held = data.len();
                        self.grow_lookahead(held);
                        syms = match item {
                            Ok((block::CompactItem::Block(b), _)) => b.syms,
                            Ok((block::CompactItem::End(_), s)) => s.unwrap_or_default(),
                            Err((_, s)) => s,
                        };
                        continue;
                    }
                    self.bit += used;
                    self.src.release(self.bit / 8);
                    self.settle_lookahead(used);
                    match item.map_err(|(kind, _)| err(kind))? {
                        (block::CompactItem::End(stored), returned_syms) => {
                            if stored != combined {
                                return Err(err(ErrorKind::StreamCrc {
                                    stored,
                                    computed: combined,
                                }));
                            }
                            self.bit = self.bit.div_ceil(8) * 8;
                            self.state = State::Header { first: false };
                            self.streams += 1;
                            syms = returned_syms.unwrap_or_default();
                            syms.clear();
                        }
                        (block::CompactItem::Block(symbols), _) => {
                            self.state = State::Stream {
                                level,
                                combined: combined.rotate_left(1) ^ symbols.crc,
                            };
                            self.blocks += 1;
                            let (end, stream) = (self.bit, self.streams);
                            return Ok(CompactEvent::Block {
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

    /// Advance past any stream header (`BZh1`..`BZh9`) and, if the chain stands at a block
    /// magic, return `Ok(Some((bit, level)))` without scanning the block's symbols. Returns
    /// `Ok(None)` at stream end, EOF, or non-block magic so the caller can defer to
    /// [`Scanner::next_compact`] for identical end/error handling.
    #[cfg(feature = "par-fused")]
    pub(crate) fn at_block(&mut self) -> Result<Option<(u64, u32)>, Error> {
        loop {
            match self.state {
                State::Done => return Ok(None),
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
                        return Ok(None);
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
                    // 11 bytes covers up to 7 bits of leading offset + 48-bit magic + 32-bit stream CRC.
                    let (data, _eof) = self.src.view(at / 8, 11).map_err(err)?;
                    let bit_off = at % 8;
                    match crate::pooled::read48(data, bit_off) {
                        Some(m) if m == block::BLOCK_MAGIC => return Ok(Some((at, level))),
                        Some(m) if m == block::END_MAGIC => {
                            if (data.len() as u64).saturating_mul(8) < bit_off + 80 {
                                return Ok(None);
                            }
                            let mut br = Bits::at(data, bit_off + 48);
                            let stored = br.bits(32);
                            if stored != combined {
                                return Ok(None);
                            }
                            self.bit = (at + 80).div_ceil(8) * 8;
                            self.src.release(self.bit / 8);
                            self.state = State::Header { first: false };
                            self.streams += 1;
                            continue;
                        }
                        _ => return Ok(None),
                    }
                }
            }
        }
    }

    /// Accept a pre-decoded block whose header stood at `self.bit`, advancing to `end`,
    /// folding `crc` into the stream's combined CRC, and releasing input before `end / 8`.
    #[cfg(feature = "par-fused")]
    pub(crate) fn accept(&mut self, end: u64, crc: u32) {
        if let State::Stream { level, combined } = self.state {
            let used = end.saturating_sub(self.bit);
            self.bit = end;
            self.src.release(self.bit / 8);
            self.settle_lookahead(used);
            self.state = State::Stream {
                level,
                combined: combined.rotate_left(1) ^ crc,
            };
            self.blocks += 1;
        }
    }
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum CompactEvent {
    Block {
        index: u64,
        bit: u64,
        #[allow(dead_code)]
        end: u64,
        #[allow(dead_code)]
        stream: u64,
        #[allow(dead_code)]
        level: u32,
        symbols: block::CompactSymbols,
    },
    Done,
}

/// Whether the item at bit `bit` of `data` is a stream's end (its 48-bit magic), read
/// with a probe of its own so the caller's reader does not move.
fn at_end_magic(data: &[u8], bit: u64) -> bool {
    let mut br = Bits::at(data, bit);
    ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == block::END_MAGIC
}
