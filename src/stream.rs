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
                        self.lookahead = (self.lookahead * 2).max(data.len() + 1).min(MAX_ITEM);
                        match item {
                            Ok(Item::Block(b)) => syms = b.syms,
                            Ok(Item::End(_)) => {}
                            Err((_, s)) => syms = s,
                        }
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
                        self.lookahead = (self.lookahead * 2).max(data.len() + 1).min(MAX_ITEM);
                        syms = match item {
                            Ok((block::CompactItem::Block(b), _)) => b.syms,
                            Ok((block::CompactItem::End(_), s)) => s.unwrap_or_default(),
                            Err((_, s)) => s,
                        };
                        continue;
                    }
                    self.bit += used;
                    self.src.release(self.bit / 8);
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
}

/// (research, `stream-pool`) The exact chain without the Huffman work: a caller that already
/// holds a block's decoded bytes steps over it with `accept`, and anything else (a block it
/// does not hold, damage, the input's end) is `next_compact`'s, so errors stay production's.
#[cfg(feature = "stream-pool")]
impl<S: Source> Scanner<S> {
    /// The blocks before the next: its index
    #[cfg(feature = "stream-pool")]
    pub(crate) fn index(&self) -> u64 {
        self.blocks
    }

    /// The next bit
    #[cfg(feature = "stream-pool")]
    pub(crate) fn at(&self) -> u64 {
        self.bit
    }

    #[cfg(feature = "stream-pool")]
    pub(crate) fn source(&mut self) -> &mut S {
        &mut self.src
    }

    /// The next block's first bit and its stream's level, with any stream end and header
    /// before it read and checked. `None` where a block does not start here: `next_compact`
    /// then gives the end or the error.
    pub(crate) fn at_block(&mut self) -> Result<Option<(u64, u32)>, Error> {
        loop {
            let (at, level) = match self.state {
                State::Done => return Ok(None),
                State::Header { .. } => {
                    let at = self.bit;
                    let (data, _) = self.src.view(at / 8, 4).map_err(|kind| Error {
                        kind,
                        block: None,
                        bit: Some(at),
                    })?;
                    let [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] = data else {
                        return Ok(None);
                    };
                    self.state = State::Stream {
                        level: (l - b'0') as u32,
                        combined: 0,
                    };
                    self.bit += 32;
                    continue;
                }
                State::Stream { level, .. } => (self.bit, level),
            };
            let index = self.blocks;
            let err = |kind| Error {
                kind,
                block: Some(index),
                bit: Some(at),
            };
            // (an end is 80 bits, so 11 bytes at any bit offset)
            let (data, _) = self.src.view(at / 8, 11).map_err(err)?;
            let mut br = Bits::at(data, at % 8);
            let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
            if br.overran() {
                return Ok(None);
            }
            if magic == block::BLOCK_MAGIC {
                return Ok(Some((at, level)));
            }
            let State::Stream { combined, .. } = self.state else {
                return Ok(None);
            };
            if magic != block::END_MAGIC {
                return Ok(None);
            }
            let stored = (br.bits(16) << 16) | br.bits(16);
            if br.overran() || stored != combined {
                return Ok(None);
            }
            self.bit = (at + 80).div_ceil(8) * 8;
            self.src.release(self.bit / 8);
            self.state = State::Header { first: false };
            self.streams += 1;
        }
    }

    /// Step over the block `at_block` named, decoded elsewhere: it ends at bit `end` and its
    /// bytes were checked against `crc`
    pub(crate) fn accept(&mut self, end: u64, crc: u32) {
        if let State::Stream { level, combined } = self.state {
            self.state = State::Stream {
                level,
                combined: combined.rotate_left(1) ^ crc,
            };
            self.bit = end;
            self.blocks += 1;
            self.src.release(end / 8);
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
