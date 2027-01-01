//! A bzip2 decoder built for memory-level parallelism: block-parallel like lbzip2, and
//! within a block, its inverse BWT walked as 12 interleaved chains, so a core keeps a
//! dozen of the walk's cache-missing loads in flight instead of one. Byte for byte
//! libbzip2's output, every block's and stream's CRC checked, on any x86-64 or aarch64
//! CPU. The SIMD kernels (AVX2 and PCLMULQDQ on x86-64, NEON and PMULL on little-endian
//! aarch64) are chosen at run time, each with a portable scalar twin. No dependencies beyond std.
//!
//! # Use
//!
//! ```no_run
//! use std::io::Read;
//! // a whole .bz2 in memory, on this thread, or on 4 threads
//! let data = std::fs::read("file.bz2")?;
//! let text = mibz2::decode(&data)?;
//! let same = mibz2::decode_parallel(&data, 4)?;
//! # assert_eq!(text, same);
//! // any `Read`, as a `Read`: on this thread, or block-parallel
//! let mut out = Vec::new();
//! mibz2::BzReader::parallel(std::fs::File::open("file.bz2")?, 4).read_to_end(&mut out)?;
//! // the blocks without decoding them, then any range of whole blocks, on any thread
//! for span in mibz2::scan(&data) {
//!     let span = span?;
//!     let mut part = Vec::new();
//!     mibz2::decode_blocks(&data, span.start_bit, span.end_bit, span.level, mibz2::Kernels::detect(), &mut part)?;
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - [`decode`], [`decode_parallel`]: a whole .bz2 (its streams one after another);
//! - [`BzReader`]: a `Read` adaptor, sequential or parallel ([`BzReader::parallel`]);
//! - [`StreamDecoder`]: the push form (write compressed bytes from one thread, read
//!   decoded bytes from another), with an explicit thread count and in-flight bound; its
//!   blocks lent without a copy by [`StreamDecoder::next_block`] ([`BlockGuard`]);
//! - [`scan`] and [`decode_blocks`]: a .bz2's block boundaries, then ranges of whole
//!   blocks decoded independently (a caller's own parallelism);
//! - [`Error`] and [`ErrorKind`]: what is wrong with the input, and where (block, bit);
//! - [`Kernels`]: the SIMD kernels, detected or forced scalar;
//! - [`bwt::InverseBwt`]: the inverse-BWT kernel, swappable.
//!
//! # How a block is decoded
//!
//! 1. its header and Huffman-coded symbols (`block`), the one sequential part: a block's
//!    end is known only once its symbols are read, so one thread reads them in order;
//! 2. RUNA/RUNB and move-to-front (`mtf`; AVX2 for the move);
//! 3. the T-vector, by a counting sort (`bwt::build`);
//! 4. the inverse BWT's walk, as 12 interleaved chains joined in order
//!    (`bwt::walk_segments`: the walk is bound by a load's latency, not by bandwidth);
//!    phases 3 and 4 sit behind `bwt::InverseBwt`;
//! 5. RLE1 undone (`rle`; AVX2) and the block's CRC (`crc`; PCLMULQDQ), checked against
//!    the CRC the block stores.
//!
//! In parallel, phases 2-5 run on worker threads, a block each (`parallel`), and the
//! blocks come out in order. Each stream's combined CRC is checked at its end.
//!
//! # Prior work
//!
//! - **The format and its checks are libbzip2's** (Julian Seward; bzip2 1.0.8,
//!   `decompress.c`): this decoder follows its decoding rules and makes every check it
//!   makes, in its terms (its Huffman decode tables are built as `BZ2_hbCreateDecodeTables`
//!   builds them), so a stream libbzip2 refuses is refused here too. It is a separate
//!   implementation, not a port of its code.
//! - **Interleaved traversals of one BWT inversion** on one thread are Kärkkäinen, Kempa
//!   and Puglisi's: "Slashing the Time for BWT Inversion", DCC 2012, pp. 99-108 (who add a
//!   two-characters-per-lookup table and "Precopy", not used here). What is particular
//!   here is only finding the traversals in an existing bzip2 file, which carries no
//!   metadata for them: pseudo-random segment starts, a bitmap to stop each segment, and
//!   the segments joined in order.
//! - **Block parallelism** is lbzip2's (Mikolaj Izdebski) and pbzip2's idea.
//!
//! # Choices
//!
//! The format is libbzip2 1.0.8's, with these choices, each its own error:
//! - **randomised blocks** (written only by bzip2 0.9.0 and earlier) are refused;
//! - **bytes after the last stream** that do not begin another stream are an error
//!   (lbzip2 and bzip2 ignore them), so nothing after a stream is ever silently dropped;
//! - an **oversubscribed Huffman code** whose code points past the alphabet (where
//!   libbzip2 reads a stale table entry) is an error;
//! - a block whose **compressed form passes 64 MiB** is an error (a real block is at most
//!   about 4.2 MB; only a code-length table padded with no-op steps could be longer).

// Diagnostic only (`kernel-hits`): which kernels a decode executed. `kernel_hit!(Site)` is
// nothing without the feature
macro_rules! kernel_hit {
    ($s:ident) => {
        #[cfg(feature = "kernel-hits")]
        $crate::kernel_hits::hit($crate::kernel_hits::Site::$s);
    };
}
pub mod bits;
pub mod block;
pub mod bwt;
mod cells;
#[cfg(feature = "kernel-hits")]
#[doc(hidden)]
pub mod kernel_hits;
// (research only: the grammar replay harness, with `grammar-replay`)
#[cfg(feature = "grammar-replay")]
#[doc(hidden)]
pub use cells::{replay_reps, replay_stats, ReplayStats};
// (research only: the one-scan writer's comparison, with `owned-writer`)
#[cfg(feature = "owned-writer")]
#[doc(hidden)]
pub use cells::{owned_ab, owned_blocks, owned_mode, owned_phases};
// (the cooperative inverse BWT's pool, build and walk: bwt::Cooperative's)
mod coop;
pub mod crc;
// (research only: the Cells memory-dose experiment's scratch, with the `dose` feature)
#[cfg(feature = "dose")]
#[doc(hidden)]
pub mod dose;
mod huff;
// the direct placement's front end for full blocks: its own lookup loop, and the dense literal front
mod joined;
#[cfg(join_census)]
#[doc(hidden)]
pub use joined::census as join_census;
// (research only: the phase attribution's per-thread counters, with `phase-counters`)
// (research only: the lazy kernel's induction, recorded, with `induction-trace`)
#[cfg(feature = "induction-trace")]
#[doc(hidden)]
pub mod itrace;
pub mod mtf;
// the open kernel, the workers' kernel wherever `LazyCells` ran (`bwt::OpenCells`)
mod open;
// (research only, `census`: the open kernel's blocks' structure, block by block)
#[cfg(feature = "census")]
#[doc(hidden)]
pub mod census;
// (research only: the ideal-parts oracles S, C, M, R and delivery mode D)
#[cfg(any(
    feature = "scan-oracle",
    feature = "ideal-construction",
    feature = "ideal-mtf",
    feature = "ideal-rle1",
    feature = "ideal-delivery",
))]
#[doc(hidden)]
pub mod ideal;
pub mod parallel;
#[cfg(feature = "phase-counters")]
#[doc(hidden)]
pub mod phase;
// The placed pool: its contiguous direct placement serves `decode_parallel` at the measured
// cell (`placed::contiguous`, #3486); the rest of the module stays research
mod demand_zero;
#[doc(hidden)]
pub mod placed;
// The whole-block pool: an in-memory `BzReader`'s decoder at the measured i9's unpinned cell
// from ten threads (`BzReader::parallel_slice`, `parallel::pool_workers`); its research probes
// stay under `pooled-division`
#[cfg(all(feature = "atlas-magic-avx2", target_arch = "x86_64"))]
mod magic_avx2;
#[doc(hidden)]
pub mod pooled;
// Research only: the pool's memory levers (decoder-composition--pshl-memory-relief)
#[cfg(feature = "pooled-division")]
#[doc(hidden)]
pub mod pooled_inc;
mod read;
pub mod rle;
pub mod runs;
// (research only, `scan-oracle`: the parallel decoder's scanner recorded or replayed zero-copy)
#[cfg(feature = "scan-oracle")]
#[doc(hidden)]
pub mod scan_oracle;
// (research, test builds only: the run-fed T-vector and the Ψ² census, #145)
#[cfg(test)]
mod run_fed;
#[cfg(all(test, feature = "settled-ranks", target_arch = "x86_64"))]
mod settled_ranks_test;
pub mod stream;
mod whole;
// (the `trace` feature's; compiled for the tests too, which check its footprint ledger)
#[cfg(any(test, feature = "trace"))]
pub mod trace;

#[cfg(feature = "python")]
mod python;
// (the Python whole-output handover's safe half, and its B5 tests under Miri)
#[cfg(any(test, feature = "python"))]
mod handover;

// (research: the cooperative waits' counts, kept only with the `wait-stats` feature, for
// examples/wait_audit.rs)
#[doc(hidden)]
pub use coop::wait_stats;
// (research: the walks' per-call records, kept only with the `walk-stats` feature, for
// the team screen's probes and the native engagement diagnostic)
#[cfg(feature = "walk-stats")]
#[doc(hidden)]
pub use coop::walk_stats;
pub use parallel::{BlockGuard, StreamDecoder};
pub use read::{scan, BlockSpan, BzReader, Scan};

use std::fmt;

/// The SIMD kernels to use, detected once at run time (or forced to the scalar ones)
///
/// A `Kernels` that claims a feature is a promise that the CPU has it: the decoder calls
/// `#[target_feature]` code on that promise alone. So the fields are private, and safe
/// code gets a `Kernels` only from [`Kernels::detect`], [`Kernels::scalar`] or
/// [`Kernels::restrict`], none of which can claim a feature the CPU lacks. A caller who
/// has checked the features some other way can assert them with the `unsafe`
/// [`Kernels::new_unchecked`].
///
/// Safe code cannot forge one:
///
/// ```compile_fail,E0451
/// let k = mibz2::Kernels { avx2: true, clmul: true };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kernels {
    /// AVX2 (with BMI1): the move-to-front, RLE1 and run records on x86_64
    avx2: bool,
    /// PCLMULQDQ (with SSE4.1 and SSSE3): the CRC on x86_64
    clmul: bool,
    /// ARMv8 NEON: the move-to-front, RLE1 and run records on aarch64 (a field on aarch64
    /// only, so x86_64's `Kernels` and its code are unchanged)
    #[cfg(target_arch = "aarch64")]
    neon: bool,
    /// ARMv8 PMULL (with NEON): the CRC on aarch64
    #[cfg(target_arch = "aarch64")]
    pmull: bool,
}

impl Kernels {
    /// The portable kernels, on any CPU
    pub const fn scalar() -> Self {
        Kernels {
            avx2: false,
            clmul: false,
            #[cfg(target_arch = "aarch64")]
            neon: false,
            #[cfg(target_arch = "aarch64")]
            pmull: false,
        }
    }

    /// The fastest kernels this CPU has
    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            Kernels {
                avx2: std::is_x86_feature_detected!("avx2")
                    && std::is_x86_feature_detected!("bmi1"),
                clmul: std::is_x86_feature_detected!("pclmulqdq")
                    && std::is_x86_feature_detected!("sse4.1")
                    && std::is_x86_feature_detected!("ssse3"),
            }
        }
        #[cfg(target_arch = "aarch64")]
        {
            // The bitmap lane order and PMULL fold both require little endian.
            let neon =
                cfg!(target_endian = "little") && std::arch::is_aarch64_feature_detected!("neon");
            Kernels {
                avx2: false,
                clmul: false,
                neon,
                pmull: neon
                    && std::arch::is_aarch64_feature_detected!("aes")
                    && std::arch::is_aarch64_feature_detected!("pmull"),
            }
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            Kernels::scalar()
        }
    }

    /// These kernels with some turned off: each one kept only where both `self` has it and
    /// its argument is `true`. It can only take features away, so it is safe (for example
    /// `Kernels::detect().restrict(true, false)`, the SIMD MTF with the table CRC). The
    /// arguments name the x86_64 features and stand for their aarch64 twins as well: `avx2`
    /// also gates NEON (the same three kernels) and `clmul` also gates PMULL (the CRC), so
    /// `restrict(false, false)` is [`Kernels::scalar`] on either architecture.
    #[must_use]
    pub const fn restrict(self, avx2: bool, clmul: bool) -> Self {
        Kernels {
            avx2: self.avx2 && avx2,
            clmul: self.clmul && clmul,
            #[cfg(target_arch = "aarch64")]
            neon: self.neon && avx2,
            #[cfg(target_arch = "aarch64")]
            pmull: self.pmull && clmul,
        }
    }

    /// The kernels named, whatever this CPU has
    ///
    /// # Safety
    ///
    /// On x86_64, `avx2` may be `true` only if the CPU running every decode that uses these
    /// kernels has AVX2 and BMI1, and `clmul` only if it has PCLMULQDQ, SSE4.1 and SSSE3
    /// (that is, only where [`Kernels::detect`] would set them). Off x86_64 no x86 SIMD kernel
    /// is compiled and any value is sound. Claiming a feature the CPU lacks is undefined
    /// behaviour: the decoder executes instructions the CPU does not have.
    pub const unsafe fn new_unchecked(avx2: bool, clmul: bool) -> Self {
        Kernels {
            avx2,
            clmul,
            #[cfg(target_arch = "aarch64")]
            neon: false,
            #[cfg(target_arch = "aarch64")]
            pmull: false,
        }
    }

    /// Whether the AVX2 kernels (move-to-front, RLE1, the run records) are used
    pub const fn avx2(self) -> bool {
        self.avx2
    }

    /// Whether the PCLMULQDQ CRC is used
    pub const fn clmul(self) -> bool {
        self.clmul
    }

    /// Whether the ARMv8 NEON kernels (move-to-front, RLE1, the run records) are used
    pub const fn neon(self) -> bool {
        #[cfg(target_arch = "aarch64")]
        return self.neon;
        #[cfg(not(target_arch = "aarch64"))]
        false
    }

    /// Whether the ARMv8 PMULL CRC is used
    pub const fn pmull(self) -> bool {
        #[cfg(target_arch = "aarch64")]
        return self.pmull;
        #[cfg(not(target_arch = "aarch64"))]
        false
    }
}

/// What is wrong with the input
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// no input at all
    Empty,
    /// the input does not begin with a bzip2 stream header ("BZh" and a level 1-9)
    NotBz2,
    BadBlockMagic,
    Randomised,
    BadOrigPtr,
    NoSymbols,
    BadGroups,
    BadSelectors,
    BadSelector,
    BadCodeLength,
    BadHuffmanCode,
    SelectorOverrun,
    RunTooLong,
    BlockTooLong,
    RunUnfinished,
    BlockCrc {
        stored: u32,
        computed: u32,
    },
    StreamCrc {
        stored: u32,
        computed: u32,
    },
    Truncated,
    TrailingData,
    BlockTooLarge,
    /// a block range (`decode_blocks`) whose last block ran past its end bit
    RangeOvershoot,
    /// the decode was stopped by its reader
    Cancelled,
    /// the input's reader failed (`BzReader`'s source)
    Io(std::io::ErrorKind, String),
    /// a bug: a worker panicked (caught, so the decode fails rather than the process)
    Internal(String),
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ErrorKind::Empty => write!(f, "no input: not a bzip2 file"),
            ErrorKind::NotBz2 => write!(f, "not a bzip2 file (no BZh1-9 stream header)"),
            ErrorKind::BadBlockMagic => write!(f, "bad block header magic"),
            ErrorKind::Randomised => write!(
                f,
                "a randomised block (written only by bzip2 0.9.0 and earlier): not supported by this decoder"
            ),
            ErrorKind::BadOrigPtr => write!(f, "the block's primary index is out of range"),
            ErrorKind::NoSymbols => write!(f, "the block uses no symbols"),
            ErrorKind::BadGroups => write!(f, "the block's number of Huffman tables is not 2-6"),
            ErrorKind::BadSelectors => write!(f, "the block has no selectors"),
            ErrorKind::BadSelector => write!(f, "a selector names no Huffman table"),
            ErrorKind::BadCodeLength => write!(f, "a Huffman code length is not 1-20"),
            ErrorKind::BadHuffmanCode => write!(f, "a Huffman code is not in its table"),
            ErrorKind::SelectorOverrun => write!(f, "the block's symbols outrun its selectors"),
            ErrorKind::RunTooLong => write!(f, "a RUNA/RUNB run is too long"),
            ErrorKind::BlockTooLong => write!(f, "the block is longer than its stream's level allows"),
            ErrorKind::RunUnfinished => write!(f, "the block ends inside an RLE1 run (4 equal bytes, no count)"),
            ErrorKind::BlockCrc { stored, computed } => {
                write!(f, "block CRC mismatch (stored {stored:#010x}, computed {computed:#010x})")
            }
            ErrorKind::StreamCrc { stored, computed } => {
                write!(f, "stream CRC mismatch (stored {stored:#010x}, computed {computed:#010x})")
            }
            ErrorKind::Truncated => write!(f, "unexpected end of input (truncated)"),
            ErrorKind::TrailingData => write!(f, "trailing data after the last bzip2 stream"),
            ErrorKind::BlockTooLarge => write!(f, "a block's compressed form is over 64 MiB"),
            ErrorKind::RangeOvershoot => write!(f, "the last block runs past the range's end"),
            ErrorKind::Cancelled => write!(f, "cancelled"),
            ErrorKind::Io(_, m) => write!(f, "reading the input: {m}"),
            ErrorKind::Internal(m) => write!(f, "internal error: {m}"),
        }
    }
}

/// An error, and where: the block (counted from the input's first, across its streams)
/// and the bit of the input it starts at
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub block: Option<u64>,
    pub bit: Option<u64>,
}

impl Error {
    pub fn new(kind: ErrorKind) -> Self {
        Error {
            kind,
            block: None,
            bit: None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "bz2 data error: {}", self.kind)?;
        match (self.block, self.bit) {
            (Some(b), Some(at)) => write!(f, " (block {b}, at bit {at} = byte {})", at / 8),
            (None, Some(at)) => write!(f, " (at bit {at} = byte {})", at / 8),
            (Some(b), None) => write!(f, " (block {b})"),
            _ => Ok(()),
        }
    }
}

impl std::error::Error for Error {}

impl From<Error> for std::io::Error {
    /// An input error as `InvalidData` (or its reader's own error kind)
    fn from(e: Error) -> Self {
        let kind = match &e.kind {
            ErrorKind::Io(k, _) => *k,
            ErrorKind::Cancelled => std::io::ErrorKind::Interrupted,
            _ => std::io::ErrorKind::InvalidData,
        };
        std::io::Error::new(kind, e)
    }
}

/// A worker's buffers, kept from block to block (about 6 MB for Segmented at 900 kB).
/// The low-level default remains Segmented; calling-thread convenience APIs use Cells.
pub struct Scratch<I: bwt::InverseBwt = bwt::Segmented> {
    /// the MTF stage's output, the BWT's last column; for a kernel that inverts in place
    /// (`InverseBwt::invert_in_place`), then the inverse BWT's output too
    ll: Vec<u8>,
    counts: [u32; 256],
    /// the MTF stage's count checkpoints, for a kernel that reads them
    checkpoints: Vec<[u32; 256]>,
    inverse: I,
    /// the inverse BWT's output, for a kernel that doesn't invert in place (never allocated
    /// otherwise)
    rle: Vec<u8>,
    /// a block's run records and their F order, for a kernel that reads runs
    /// (`InverseBwt::reads_runs`) on a block of few symbols (`runs::takes_runs`)
    runs: runs::Runs,
    /// the runs `decode_owned`'s in-place RLE1 found in a block (`rle::unrle_in_place`)
    rle_runs: Vec<rle::Run>,
    /// What `settled-ranks` keeps, from the first block it tries. Boxed: its totals take 4 KiB,
    /// and every route's scratch would otherwise be laid out around them.
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    settled: Option<Box<Settled>>,
    #[cfg(any(test, feature = "trace"))]
    allocation_history: Vec<trace::AllocationSample>,
}

/// `settled-ranks`: a worker's own state (`queue_ranks`)
#[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
#[derive(Default)]
struct Settled {
    ranks: runs::ranks::Ranks,
    /// the retained ranks the front queues (`runs::ranks`), apart from the block's output buffer,
    /// so that a block it declines has taken none
    queues: Vec<u8>,
    /// the late refusals in a row, then the blocks let past
    refused: u8,
}

impl<I: bwt::InverseBwt> Scratch<I> {
    #[cfg(any(test, feature = "trace"))]
    pub fn allocation_history(&self) -> &[trace::AllocationSample] {
        &self.allocation_history
    }

    #[cfg(any(test, feature = "trace"))]
    fn record_allocation(
        &mut self,
        route: trace::OutputRoute,
        rows: usize,
        block_bound: usize,
        k: Kernels,
    ) {
        self.record_owned(route, rows, block_bound, k, None, false);
    }

    /// `record_allocation`, for a block decoded into its own buffer `owned` (after its
    /// RLE1; `staged`: its inverted bytes went through `ll`), `decode_owned`
    #[cfg(any(test, feature = "trace"))]
    fn record_owned(
        &mut self,
        route: trace::OutputRoute,
        rows: usize,
        block_bound: usize,
        k: Kernels,
        owned: Option<&Vec<u8>>,
        staged: bool,
    ) {
        if !cfg!(test) && trace::level() == 0 {
            return;
        }
        self.allocation_history.push(trace::AllocationSample {
            route,
            cooperative: self.inverse.wants_checkpoints(),
            avx2: cfg!(target_arch = "x86_64") && k.avx2,
            rows,
            block_bound,
            buffers: self.buffers(),
            owned: owned.map(|o| trace::Buffer::of("out", o)),
            staged,
        });
    }
    /// Its buffers' sizes, for the footprint ledger (src/trace.rs): tests and the `trace`
    /// feature only
    #[cfg(any(test, feature = "trace"))]
    pub fn buffers(&self) -> Vec<trace::Buffer> {
        let mut v = vec![
            trace::Buffer::of("ll", &self.ll),
            trace::Buffer {
                name: "counts",
                len: std::mem::size_of_val(&self.counts),
                cap: std::mem::size_of_val(&self.counts),
            },
            trace::Buffer::of("rle", &self.rle),
        ];
        if self.checkpoints.capacity() > 0 {
            v.push(trace::Buffer::of("checkpoints", &self.checkpoints));
        }
        v.extend(self.runs.buffers().into_iter().filter(|b| b.cap > 0));
        if self.rle_runs.capacity() > 0 {
            v.push(trace::Buffer::of("rle_runs", &self.rle_runs));
        }
        #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
        if let Some(q) = &self.settled {
            v.push(trace::Buffer::of("queues", &q.queues));
        }
        v.extend(self.inverse.buffers());
        v
    }
}

impl<I: bwt::InverseBwt> Default for Scratch<I> {
    fn default() -> Self {
        Scratch {
            ll: Vec::new(),
            counts: [0; 256],
            checkpoints: Vec::new(),
            inverse: I::default(),
            rle: Vec::new(),
            runs: runs::Runs::default(),
            rle_runs: Vec::new(),
            #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
            settled: None,
            #[cfg(any(test, feature = "trace"))]
            allocation_history: Vec::new(),
        }
    }
}

/// Phases 2-5 of a block whose symbols are read: its bytes appended to `out`, its CRC
/// checked. Returns the CRC.
pub fn decode_block<I: bwt::InverseBwt>(
    b: &block::Symbols,
    k: Kernels,
    s: &mut Scratch<I>,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    let cooperative = s.inverse.wants_checkpoints();
    // a block of few symbols, for a kernel that can: its table from its run records, with no
    // last column (src/runs.rs). Its output goes to `ll`, as an in-place kernel's would
    if s.inverse.reads_runs() && runs::takes_runs(b) {
        let n = runs::front(b, &mut s.runs, k)?;
        if b.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        #[cfg(feature = "trace")]
        trace::mark_sized(
            trace::Kind::InvertStart,
            trace::NONE,
            n as u64,
            trace::UNREAD,
        );
        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if done {
            #[cfg(any(test, feature = "trace"))]
            s.record_allocation(
                if s.inverse.took_cells() {
                    trace::OutputRoute::Cells
                } else {
                    trace::OutputRoute::Runs
                },
                n,
                b.max_len,
                k,
            );
            return finish(&s.ll, b.crc, k, out);
        }
        // a broken tiling is a bug in `runs::front` (a debug build stops here): the column's
        // path below still gives the right bytes
        debug_assert!(false, "the run records don't tile the block");
    }
    let n = if cooperative {
        mtf::mtf_checkpoints(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
    } else {
        mtf::mtf(b, &mut s.ll, &mut s.counts, k)?
    };
    if b.orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    column(s, n, b.orig_ptr, b.crc, b.max_len, k, out)
}

#[cfg(test)]
/// Phases 2-5 of a block through `open::SeqRouted` (`R_rec_sym`): records the block's
/// symbol-share pre-route on `s.inverse` before calling `decode_block`.
pub(crate) fn decode_routed_block(
    b: &block::Symbols,
    k: Kernels,
    s: &mut Scratch<open::SeqRouted>,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    s.inverse.route_block(b);
    decode_block(b, k, s, out)
}

/// [`decode_routed_block`] on compact symbols: the same pre-route (`open::sym_open_compact`
/// counts the end-of-block symbol a `u16` block holds), then [`decode_block_compact`].
pub(crate) fn decode_routed_block_compact(
    b: &block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<open::SeqRouted>,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    s.inverse.route_block_compact(b);
    decode_block_compact(b, k, s, out)
}

/// Result of decoding one block for the sequential streaming reader (`Seq`).
pub(crate) enum SeqBlock {
    /// Block bytes appended to `out`.
    Appended,
    /// High-expansion block left compact with `RunUnfinished` and `BlockCrc` verified.
    /// `from_rle` records whether the buffer came from `s.rle` (else `s.ll`) so it returns there.
    Deferred(rle::DeferredRle, bool),
}

/// Like [`decode_routed_block_compact`], keeping high-expansion blocks compact (`DeferredRle`)
/// for direct streaming expansion into caller buffers.
pub(crate) fn decode_routed_block_compact_or_defer(
    b: &block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<open::SeqRouted>,
    out: &mut Vec<u8>,
) -> Result<SeqBlock, ErrorKind> {
    use bwt::InverseBwt;
    s.inverse.route_block_compact(b);
    let cooperative = s.inverse.wants_checkpoints();
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    if queue_ranks(b, k, s) {
        let mut ll = std::mem::take(&mut s.ll);
        match invert_queued(s, k, false, &mut |_| std::mem::take(&mut ll)) {
            Some((rows, _)) => {
                s.ll = rows;
                #[cfg(any(test, feature = "trace"))]
                s.record_allocation(trace::OutputRoute::Cells, s.ll.len(), b.max_len, k);
                return finish_or_defer_buf(&mut s.ll, &mut s.rle_runs, b.crc, k, out, false);
            }
            None => s.ll = ll,
        }
    }
    if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
        let n = runs::front_compact(b, &mut s.runs, k)?;
        if b.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        #[cfg(feature = "trace")]
        trace::mark_sized(
            trace::Kind::InvertStart,
            trace::NONE,
            n as u64,
            trace::UNREAD,
        );
        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if done {
            #[cfg(any(test, feature = "trace"))]
            s.record_allocation(
                if s.inverse.took_cells() {
                    trace::OutputRoute::Cells
                } else {
                    trace::OutputRoute::Runs
                },
                n,
                b.max_len,
                k,
            );
            return finish_or_defer_buf(&mut s.ll, &mut s.rle_runs, b.crc, k, out, false);
        }
        debug_assert!(false, "the run records don't tile the block");
    }
    let n = if cooperative {
        mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
    } else {
        mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?
    };
    if b.orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    #[cfg(feature = "trace")]
    trace::mark_sized(
        trace::Kind::InvertStart,
        trace::NONE,
        n as u64,
        trace::UNREAD,
    );
    let in_place = !cooperative && s.inverse.invert_in_place(&mut s.ll, &s.counts, b.orig_ptr);
    if cooperative {
        let cps = &s.checkpoints;
        s.inverse
            .invert_checkpointed(&s.ll, &s.counts, cps, b.orig_ptr, &mut s.rle);
    } else if !in_place {
        s.inverse.invert(&s.ll, &s.counts, b.orig_ptr, &mut s.rle);
    }
    #[cfg(feature = "trace")]
    trace::mark(trace::Kind::InvertEnd, trace::NONE);
    #[cfg(any(test, feature = "trace"))]
    s.record_allocation(
        if in_place {
            trace::OutputRoute::ColumnInPlace
        } else {
            trace::OutputRoute::ColumnSeparate
        },
        n,
        b.max_len,
        k,
    );
    #[cfg(not(any(test, feature = "trace")))]
    let _ = n;
    if in_place {
        finish_or_defer_buf(&mut s.ll, &mut s.rle_runs, b.crc, k, out, false)
    } else {
        finish_or_defer_buf(&mut s.rle, &mut s.rle_runs, b.crc, k, out, true)
    }
}

fn finish_or_defer_buf(
    buf: &mut Vec<u8>,
    rle_runs: &mut Vec<rle::Run>,
    stored: u32,
    k: Kernels,
    out: &mut Vec<u8>,
    from_rle: bool,
) -> Result<SeqBlock, ErrorKind> {
    let start = out.len();
    let limit = rle::high_exp_limit(buf.len());
    match rle::unrle_bounded(buf, out, k, limit) {
        Ok(true) => {
            let computed = crc::crc32(&out[start..], k);
            if computed != stored {
                out.truncate(start);
                return Err(ErrorKind::BlockCrc { stored, computed });
            }
            Ok(SeqBlock::Appended)
        }
        Ok(false) => {
            let (expanded_len, computed) = rle::plan_and_crc(buf, rle_runs, k)?;
            if computed != stored {
                return Err(ErrorKind::BlockCrc { stored, computed });
            }
            let rle_buf = std::mem::take(buf);
            let runs = std::mem::take(rle_runs);
            Ok(SeqBlock::Deferred(
                rle::DeferredRle::new(rle_buf, runs, expanded_len),
                from_rle,
            ))
        }
        Err(kind) => {
            out.truncate(start);
            Err(kind)
        }
    }
}

/// Internal compact-symbol twin of [`decode_block`], used by calling-thread entry points
/// (`decode`, `decode_with`, `decode_blocks`, sequential `BzReader`).
pub(crate) fn decode_block_compact<I: bwt::InverseBwt>(
    b: &block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<I>,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    let cooperative = s.inverse.wants_checkpoints();
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    if queue_ranks(b, k, s) {
        // (the walk's bytes go to `ll`, as `invert_runs`' do below)
        let mut ll = std::mem::take(&mut s.ll);
        match invert_queued(s, k, false, &mut |_| std::mem::take(&mut ll)) {
            Some((rows, _)) => {
                s.ll = rows;
                #[cfg(any(test, feature = "trace"))]
                s.record_allocation(trace::OutputRoute::Cells, s.ll.len(), b.max_len, k);
                return finish(&s.ll, b.crc, k, out);
            }
            None => s.ll = ll,
        }
    }
    if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
        let n = runs::front_compact(b, &mut s.runs, k)?;
        if b.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        #[cfg(feature = "trace")]
        trace::mark_sized(
            trace::Kind::InvertStart,
            trace::NONE,
            n as u64,
            trace::UNREAD,
        );
        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if done {
            #[cfg(any(test, feature = "trace"))]
            s.record_allocation(
                if s.inverse.took_cells() {
                    trace::OutputRoute::Cells
                } else {
                    trace::OutputRoute::Runs
                },
                n,
                b.max_len,
                k,
            );
            return finish(&s.ll, b.crc, k, out);
        }
        debug_assert!(false, "the run records don't tile the block");
    }
    let n = if cooperative {
        mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
    } else {
        mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?
    };
    if b.orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    column(s, n, b.orig_ptr, b.crc, b.max_len, k, out)
}

/// `settled-ranks`: the block's retained ranks queued in the scratch by the front itself, with no
/// run records and no first pass (`runs::ranks`). False, with nothing of the block's kept, where
/// it declines: the shipped path decides from the symbols, its errors included.
#[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
fn queue_ranks<I: bwt::InverseBwt>(
    b: &block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<I>,
) -> bool {
    /// Refusals in a row after which a worker stops asking, and the count at which it asks again:
    /// one block in 14 on a file the open kernel keeps refusing
    const PAUSE: u8 = 2;
    const RESUME: u8 = 16;
    #[cfg(test)]
    if settled_ranks_test::OFF.get() {
        return false;
    }
    // (the builds that record or replay the stages this removes keep the shipped path)
    if cfg!(any(
        feature = "ideal-mtf",
        feature = "ideal-rle1",
        feature = "ideal-construction",
        feature = "census"
    )) || !s.inverse.takes_ranks()
        || b.max_len < 65_536
        || !runs::takes_runs_compact(b)
        || !runs::ranks::admits(b, k)
    {
        return false;
    }
    // The open kernel's row cap is known only near a block's end, so its refusal costs the front's
    // whole pass, and a block the constructor then declines (`invert_queued`) is read twice too.
    // Blocks of one file tend to be refused together.
    let q = s.settled.get_or_insert_with(Box::default);
    if q.refused >= PAUSE {
        q.refused += 1;
        if q.refused < RESUME {
            return false;
        }
        q.refused = PAUSE - 1;
    }
    let queued = runs::ranks::try_front(b, &mut q.ranks, &mut q.queues, k, true)
        .is_some_and(|n| n >= 65_536);
    if !queued {
        q.refused += 1;
    }
    queued
}

/// `settled-ranks`: the block `queue_ranks` queued (`InverseBwt::invert_ranks`)
#[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
fn invert_queued<I: bwt::InverseBwt>(
    s: &mut Scratch<I>,
    k: Kernels,
    settle: bool,
    take: &mut dyn FnMut(usize) -> Vec<u8>,
) -> Option<(Vec<u8>, Option<u32>)> {
    let q = s.settled.as_mut().expect("queued");
    #[cfg(feature = "trace")]
    trace::mark_sized(
        trace::Kind::InvertStart,
        trace::NONE,
        q.ranks.n as u64,
        trace::UNREAD,
    );
    let done = s
        .inverse
        .invert_ranks(&q.ranks, &mut q.queues, &mut s.rle_runs, k, settle, take);
    #[cfg(feature = "trace")]
    trace::mark(trace::Kind::InvertEnd, trace::NONE);
    // only a block built from its queues ends a row of refusals (`queue_ranks`)
    q.refused = if done.is_some() { 0 } else { q.refused + 1 };
    done
}

/// Research only (`mtf-fold`): `decode_owned`'s run route for a kernel that folds
/// (`InverseBwt::folds`): the block inverted straight from its symbols, its first pass fed by
/// the MTF/RLE2 front with no run records (`runs::fold`), then its RLE1 undone in place and its
/// CRC checked as `decode_owned` does. None, with nothing handed over and `take` not called,
/// where the fold doesn't finish the block: `decode_owned` then takes the shipped path, as
/// shipped.
///
/// **The buffers:** the fold works in the worker's scratch buffer (`ll`), since the block's
/// output buffer is taken only once its rows are known. Once the first pass has admitted the
/// block, `take(n, syms)` is called as the shipped path calls it (the symbols handed back, the
/// output buffer taken for `n` rows); when the walk is done the two buffers swap, so the
/// block's bytes leave in the scratch buffer and the one taken becomes the worker's scratch.
/// No byte is copied.
#[cfg(feature = "mtf-fold")]
fn decode_folded<I: bwt::InverseBwt, T: FnOnce(usize, block::SymBuf) -> Vec<u8>>(
    b: &mut block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<I>,
    take: &mut Option<T>,
) -> Option<Result<Vec<u8>, ErrorKind>> {
    use runs::fold::{self, Outcome};
    let crc = b.crc;
    let mut buf = std::mem::take(&mut s.ll);
    let mut taken: Option<Vec<u8>> = None;
    #[cfg(feature = "trace")]
    trace::mark_sized(
        trace::Kind::InvertStart,
        trace::NONE,
        b.max_len as u64,
        trace::UNREAD,
    );
    let outcome = s
        .inverse
        .fold_runs(b, &mut s.runs, &mut buf, k, &mut |n, syms| {
            if let Some(take) = take.take() {
                taken = Some(take(n, syms));
            }
        });
    fold::count(outcome);
    let (Outcome::Done(n), Some(mut out)) = (outcome, taken) else {
        debug_assert!(
            !matches!(outcome, Outcome::Done(_)),
            "folded with no buffer taken"
        );
        s.ll = buf;
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        return None;
    };
    std::mem::swap(&mut out, &mut buf);
    s.ll = buf;
    #[cfg(feature = "trace")]
    trace::mark(trace::Kind::InvertEnd, trace::NONE);
    #[cfg(any(test, feature = "trace"))]
    let ll_before = s.ll.as_ptr();
    let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);
    #[cfg(any(test, feature = "trace"))]
    {
        let route = if s.inverse.took_cells() {
            trace::OutputRoute::Cells
        } else {
            trace::OutputRoute::Runs
        };
        let staged = s.ll.as_ptr() != ll_before;
        s.record_owned(route, n, b.max_len, k, Some(&out), staged);
    }
    #[cfg(not(any(test, feature = "trace")))]
    let _ = n;
    Some(computed.and_then(|computed| {
        if computed != crc {
            return Err(ErrorKind::BlockCrc {
                stored: crc,
                computed,
            });
        }
        Ok(out)
    }))
}

/// `decode_block` into a buffer of the block's own, for the parallel workers: the block's
/// bytes are the whole of the buffer returned, the bytes and the errors exactly
/// `decode_block`'s. `take(n, syms)` gives that buffer once the block's `n` rows are known,
/// and is handed `b`'s symbols' buffer, which nothing reads after that (`b.syms` is left
/// empty); where `decode_block` errs before (the move-to-front's errors, `BadOrigPtr`), it
/// is not called, and `b.syms` is left as it was.
///
/// The buffer's contents are overwritten. On the records' route (`runs::takes_runs_compact`, for a
/// kernel that reads them) the block is inverted straight into it, not into `ll`, and its
/// RLE1 undone there in place, its CRC taken as the bytes are written
/// (`rle::unrle_in_place`). On the column's route, it is `decode_block`'s, into the buffer
/// emptied.
///
/// The one departure from `decode_block`: on the records' route, records that don't tile
/// the block (`invert_runs` refusing them, a bug in `runs::front_compact`, which a debug build
/// stops at) are the block's `Internal` error, where `decode_block` takes the column's route
/// instead. The symbols have been handed back by then. `runs::front_compact`'s records tile the
/// block by construction (its rows are their sum, and each byte's count its records' sum),
/// so no input reaches it.
/// Output of a worker decoding one block: either already expanded bytes, or a CRC-verified
/// high-expansion block kept compact until consumed (`DeferredRle`).
#[cfg_attr(test, derive(Clone, Debug, PartialEq, Eq))]
pub(crate) enum BlockOutput {
    Expanded(Vec<u8>),
    Deferred(rle::DeferredRle),
}

impl BlockOutput {
    #[cfg(feature = "trace")]
    #[inline]
    pub(crate) fn len(&self) -> usize {
        match self {
            BlockOutput::Expanded(v) => v.len(),
            BlockOutput::Deferred(d) => d.remaining(),
        }
    }

    #[cfg(feature = "trace")]
    #[inline]
    pub(crate) fn capacity(&self) -> usize {
        match self {
            BlockOutput::Expanded(v) => v.capacity(),
            BlockOutput::Deferred(d) => d.mem_bytes(),
        }
    }

    #[inline]
    pub(crate) fn mem_bytes(&self) -> usize {
        match self {
            BlockOutput::Expanded(v) => v.len(),
            BlockOutput::Deferred(d) => d.mem_bytes(),
        }
    }
}

pub(crate) fn decode_owned<I: bwt::InverseBwt>(
    b: &mut block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<I>,
    take: impl FnOnce(usize, block::SymBuf) -> Vec<u8>,
) -> Result<Vec<u8>, ErrorKind> {
    match decode_owned_output(b, k, s, take)? {
        BlockOutput::Expanded(v) => Ok(v),
        BlockOutput::Deferred(mut d) => {
            let mut out = Vec::new();
            d.expand_rest_into(&mut out);
            Ok(out)
        }
    }
}

pub(crate) fn decode_owned_output<I: bwt::InverseBwt>(
    b: &mut block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<I>,
    take: impl FnOnce(usize, block::SymBuf) -> Vec<u8>,
) -> Result<BlockOutput, ErrorKind> {
    #[cfg(feature = "mtf-fold")]
    let take = {
        let mut take = Some(take);
        if s.inverse.folds() && runs::fold::wants_compact(b) && runs::takes_runs_compact(b) {
            if let Some(res) = decode_folded(b, k, s, &mut take) {
                return res.map(BlockOutput::Expanded);
            }
        }
        take.expect("not taken: the fold handed nothing over")
    };
    let (crc, orig_ptr) = (b.crc, b.orig_ptr);
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    let take = {
        let mut take = Some(take);
        if queue_ranks(b, k, s) {
            #[cfg(any(test, feature = "trace"))]
            let rows = s.settled.as_ref().map_or(0, |q| q.ranks.n);
            let done = invert_queued(s, k, true, &mut |n| {
                (take.take().expect("taken once"))(n, std::mem::take(&mut b.syms))
            });
            if let Some((mut out, settled)) = done {
                #[cfg(any(test, feature = "trace"))]
                let ll_before = s.ll.as_ptr();
                let rle_res = match settled {
                    Some(c) => Ok(rle::InPlaceRle::Done(c)),
                    None => rle::unrle_in_place_or_defer(&mut out, &mut s.rle_runs, &mut s.ll, k),
                };
                #[cfg(any(test, feature = "trace"))]
                {
                    let staged = s.ll.as_ptr() != ll_before;
                    // (in the ledger's terms: built in the kernel's own buffers, not in `tt`)
                    let route = trace::OutputRoute::Cells;
                    s.record_owned(route, rows, b.max_len, k, Some(&out), staged);
                }
                return match rle_res? {
                    rle::InPlaceRle::Done(computed) => {
                        if computed != crc {
                            return Err(ErrorKind::BlockCrc {
                                stored: crc,
                                computed,
                            });
                        }
                        Ok(BlockOutput::Expanded(out))
                    }
                    rle::InPlaceRle::Deferred {
                        expanded_len,
                        crc: computed,
                    } => {
                        if computed != crc {
                            return Err(ErrorKind::BlockCrc {
                                stored: crc,
                                computed,
                            });
                        }
                        let runs = std::mem::take(&mut s.rle_runs);
                        Ok(BlockOutput::Deferred(rle::DeferredRle::new(
                            out,
                            runs,
                            expanded_len,
                        )))
                    }
                };
            }
        }
        take.expect("declined before a buffer was taken")
    };
    #[cfg(all(
        feature = "split-flatq",
        feature = "out-scratch-flat",
        not(feature = "ideal-mtf"),
        not(feature = "ideal-rle1")
    ))]
    if s.inverse.supports_split_flatq() && runs::takes_runs_compact(b) {
        if let Some(n) = runs::split16::try_front_split16_compact(b, &mut s.runs, k)? {
            let mut out = take(n, std::mem::take(&mut b.syms));
            #[cfg(feature = "trace")]
            trace::mark_sized(
                trace::Kind::InvertStart,
                trace::NONE,
                n as u64,
                trace::UNREAD,
            );
            let res = s.inverse.invert_and_unrle_split(
                &s.runs,
                n,
                orig_ptr,
                &mut out,
                &mut s.rle_runs,
                k,
            );
            match res {
                bwt::RunsInvertResult::FinishedCrc(computed) => {
                    #[cfg(feature = "trace")]
                    trace::mark(trace::Kind::InvertEnd, trace::NONE);
                    if computed != crc {
                        return Err(ErrorKind::BlockCrc {
                            stored: crc,
                            computed,
                        });
                    }
                    return Ok(BlockOutput::Expanded(out));
                }
                bwt::RunsInvertResult::Inverted => {
                    #[cfg(feature = "trace")]
                    trace::mark(trace::Kind::InvertEnd, trace::NONE);
                    let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k)?;
                    if computed != crc {
                        return Err(ErrorKind::BlockCrc {
                            stored: crc,
                            computed,
                        });
                    }
                    return Ok(BlockOutput::Expanded(out));
                }
                bwt::RunsInvertResult::NotHandled => {
                    // Rare fallback (tiny <8 KiB block, short cycle, >2n RLE1, or terminal quartet):
                    // materialize standard CAP=127 records from `s.runs.split` and run shipped `invert_runs`.
                    s.runs.materialize_split_to_cap127();
                    let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);
                    #[cfg(feature = "trace")]
                    trace::mark(trace::Kind::InvertEnd, trace::NONE);
                    if !done {
                        return Err(ErrorKind::Internal(
                            "the split run records don't tile the block".into(),
                        ));
                    }
                    let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k)?;
                    if computed != crc {
                        return Err(ErrorKind::BlockCrc {
                            stored: crc,
                            computed,
                        });
                    }
                    return Ok(BlockOutput::Expanded(out));
                }
            }
        }
    }
    #[cfg(feature = "ideal-mtf")]
    let replayed_mtf = if ideal::mtf::mode() == ideal::Mode::Replay {
        ideal::current_block().map(|idx| {
            ideal::mtf::replay(
                idx,
                s.inverse.reads_runs(),
                &mut s.runs,
                &mut s.ll,
                &mut s.counts,
                &mut s.checkpoints,
            )
        })
    } else {
        None
    };
    let runs_n: Option<usize> = {
        #[cfg(feature = "ideal-mtf")]
        match replayed_mtf {
            Some(ideal::mtf::Replay::Runs(n)) => Some(n),
            Some(ideal::mtf::Replay::Column(_)) => None,
            _ => {
                if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
                    ideal::mtf::count_executed();
                    let n = runs::front_compact(b, &mut s.runs, k)?;
                    if orig_ptr as usize >= n {
                        return Err(ErrorKind::BadOrigPtr);
                    }
                    if ideal::mtf::mode() == ideal::Mode::Record {
                        if let Some(idx) = ideal::current_block() {
                            ideal::mtf::record_runs(idx, n, &s.runs);
                        }
                    }
                    Some(n)
                } else {
                    None
                }
            }
        }
        #[cfg(not(feature = "ideal-mtf"))]
        if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
            Some(runs::front_compact(b, &mut s.runs, k)?)
        } else {
            None
        }
    };
    if let Some(n) = runs_n {
        if orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        let mut out = take(n, std::mem::take(&mut b.syms));
        #[cfg(feature = "trace")]
        trace::mark_sized(
            trace::Kind::InvertStart,
            trace::NONE,
            n as u64,
            trace::UNREAD,
        );
        #[cfg(not(feature = "ideal-rle1"))]
        let settled_crc = match s.inverse.invert_and_unrle_runs(
            &s.runs,
            n,
            orig_ptr,
            &mut out,
            &mut s.rle_runs,
            k,
        ) {
            bwt::RunsInvertResult::FinishedCrc(computed) => Some(computed),
            bwt::RunsInvertResult::Inverted => None,
            bwt::RunsInvertResult::NotHandled => {
                let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);
                if !done {
                    debug_assert!(false, "the run records don't tile the block");
                    return Err(ErrorKind::Internal(
                        "the run records don't tile the block".into(),
                    ));
                }
                None
            }
        };
        #[cfg(feature = "ideal-rle1")]
        let settled_crc: Option<u32> = {
            let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);
            if !done {
                debug_assert!(false, "the run records don't tile the block");
                return Err(ErrorKind::Internal(
                    "the run records don't tile the block".into(),
                ));
            }
            None
        };
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if let Some(computed) = settled_crc {
            #[cfg(any(test, feature = "trace"))]
            {
                let route = if s.inverse.took_cells() {
                    trace::OutputRoute::Cells
                } else {
                    trace::OutputRoute::Runs
                };
                s.record_owned(route, n, b.max_len, k, Some(&out), false);
            }
            if computed != crc {
                return Err(ErrorKind::BlockCrc {
                    stored: crc,
                    computed,
                });
            }
            return Ok(BlockOutput::Expanded(out));
        }
        #[cfg(feature = "ideal-rle1")]
        if ideal::rle1::mode() == ideal::Mode::Replay {
            if let Some(idx) = ideal::current_block() {
                if ideal::rle1::replay_replace(idx, &mut out) {
                    #[cfg(any(test, feature = "trace"))]
                    {
                        let route = if s.inverse.took_cells() {
                            trace::OutputRoute::Cells
                        } else {
                            trace::OutputRoute::Runs
                        };
                        s.record_owned(route, n, b.max_len, k, Some(&out), false);
                    }
                    return Ok(BlockOutput::Expanded(out));
                }
                match ideal::rle1::summary_in_place(idx, &mut out, &mut s.ll, crc, k) {
                    Some(Ok(())) => return Ok(BlockOutput::Expanded(out)),
                    Some(Err(e)) => return Err(e),
                    None => {}
                }
            }
        }
        #[cfg(feature = "ideal-rle1")]
        ideal::rle1::count_executed();
        #[cfg(any(test, feature = "trace"))]
        let ll_before = s.ll.as_ptr();
        #[cfg(not(feature = "ideal-rle1"))]
        let rle_res = rle::unrle_in_place_or_defer(&mut out, &mut s.rle_runs, &mut s.ll, k);
        #[cfg(feature = "ideal-rle1")]
        let rle_res =
            rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k).map(rle::InPlaceRle::Done);
        // (the footprint ledger's sample, after the RLE1, so that it sees the buffers the
        // block leaves: its own, and `ll` if its inverted bytes were staged there)
        #[cfg(any(test, feature = "trace"))]
        {
            let route = if s.inverse.took_cells() {
                trace::OutputRoute::Cells
            } else {
                trace::OutputRoute::Runs
            };
            let staged = s.ll.as_ptr() != ll_before;
            s.record_owned(route, n, b.max_len, k, Some(&out), staged);
        }
        return match rle_res? {
            rle::InPlaceRle::Done(computed) => {
                if computed != crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: crc,
                        computed,
                    });
                }
                #[cfg(feature = "ideal-rle1")]
                if ideal::rle1::mode() == ideal::Mode::Record {
                    if let Some(idx) = ideal::current_block() {
                        ideal::rle1::record(idx, &out);
                        ideal::rle1::record_summary(idx, &s.rle_runs, computed);
                    }
                }
                Ok(BlockOutput::Expanded(out))
            }
            rle::InPlaceRle::Deferred {
                expanded_len,
                crc: computed,
            } => {
                if computed != crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: crc,
                        computed,
                    });
                }
                let runs = std::mem::take(&mut s.rle_runs);
                Ok(BlockOutput::Deferred(rle::DeferredRle::new(
                    out,
                    runs,
                    expanded_len,
                )))
            }
        };
    }
    let cooperative = s.inverse.wants_checkpoints();
    let n = {
        #[cfg(feature = "ideal-mtf")]
        if let Some(ideal::mtf::Replay::Column(n)) = replayed_mtf {
            n
        } else {
            ideal::mtf::count_executed();
            let n = if cooperative {
                mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
            } else {
                mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?
            };
            if orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            if ideal::mtf::mode() == ideal::Mode::Record {
                if let Some(idx) = ideal::current_block() {
                    let cps: &[[u32; 256]] = if cooperative { &s.checkpoints } else { &[] };
                    ideal::mtf::record_column(idx, &s.ll, &s.counts, cps);
                }
            }
            n
        }
        #[cfg(not(feature = "ideal-mtf"))]
        if cooperative {
            mtf::mtf_checkpoints_compact(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
        } else {
            mtf::mtf_compact(b, &mut s.ll, &mut s.counts, k)?
        }
    };
    if orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    let mut out = take(n, std::mem::take(&mut b.syms));
    out.clear();
    column_owned_output(s, n, orig_ptr, crc, b.max_len, k, out)
}

/// Where `decode_inverted` left a block's inverted bytes (RLE1 not yet undone)
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Inverted {
    /// in the caller's buffer (`pre`)
    Pre,
    /// over the MTF stage's output (`Scratch::ll`)
    Ll,
    /// in `Scratch::rle`
    Rle,
}

/// Research only (`pooled-division`, the placed pool, `placed.rs`): `decode_owned`'s steps
/// up to and including the inverse BWT, with the RLE1 and the CRC check left to the caller.
/// The run route inverts into `pre` (reused as `decode_owned`'s `take` buffer is); the column
/// route into `s`'s own buffers. The research oracles (`ideal-*`, `mtf-fold`) are never
/// consulted: this path decodes for real.
pub(crate) fn decode_inverted<I: bwt::InverseBwt>(
    b: &mut block::Symbols,
    k: Kernels,
    s: &mut Scratch<I>,
    pre: &mut Vec<u8>,
) -> Result<Inverted, ErrorKind> {
    let orig_ptr = b.orig_ptr;
    let at = if s.inverse.reads_runs() && runs::takes_runs(b) {
        let n = runs::front(b, &mut s.runs, k)?;
        if orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        pre.reserve(n.saturating_sub(pre.len()));
        if !s.inverse.invert_runs(&s.runs, n, orig_ptr, pre, k) || pre.len() != n {
            return Err(ErrorKind::Internal(
                "the run records don't tile the block".into(),
            ));
        }
        Inverted::Pre
    } else {
        let cooperative = s.inverse.wants_checkpoints();
        let n = if cooperative {
            mtf::mtf_checkpoints(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
        } else {
            mtf::mtf(b, &mut s.ll, &mut s.counts, k)?
        };
        if orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        let in_place = !cooperative && s.inverse.invert_in_place(&mut s.ll, &s.counts, orig_ptr);
        if cooperative {
            let cps = &s.checkpoints;
            s.inverse
                .invert_checkpointed(&s.ll, &s.counts, cps, orig_ptr, &mut s.rle);
        } else if !in_place {
            s.inverse.invert(&s.ll, &s.counts, orig_ptr, &mut s.rle);
        }
        if in_place {
            Inverted::Ll
        } else {
            Inverted::Rle
        }
    };
    Ok(at)
}

/// `decode_block`'s column route after the move-to-front (`n` rows in `ll`): the inverse,
/// in place where the kernel can, then RLE1 and the CRC (`finish`), appended to `out`
fn column<I: bwt::InverseBwt>(
    s: &mut Scratch<I>,
    n: usize,
    orig_ptr: u32,
    crc: u32,
    _block_bound: usize,
    k: Kernels,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    let cooperative = s.inverse.wants_checkpoints();
    #[cfg(feature = "trace")]
    trace::mark_sized(
        trace::Kind::InvertStart,
        trace::NONE,
        n as u64,
        trace::UNREAD,
    );
    // in place where the kernel can (its output over `ll`), else into `rle`
    let in_place = !cooperative && s.inverse.invert_in_place(&mut s.ll, &s.counts, orig_ptr);
    if cooperative {
        let cps = &s.checkpoints;
        s.inverse
            .invert_checkpointed(&s.ll, &s.counts, cps, orig_ptr, &mut s.rle);
    } else if !in_place {
        s.inverse.invert(&s.ll, &s.counts, orig_ptr, &mut s.rle);
    }
    #[cfg(feature = "trace")]
    trace::mark(trace::Kind::InvertEnd, trace::NONE);
    #[cfg(any(test, feature = "trace"))]
    s.record_allocation(
        if in_place {
            trace::OutputRoute::ColumnInPlace
        } else {
            trace::OutputRoute::ColumnSeparate
        },
        n,
        _block_bound,
        k,
    );
    #[cfg(not(any(test, feature = "trace")))]
    let _ = n;
    let inverted: &[u8] = if in_place { &s.ll } else { &s.rle };
    finish(inverted, crc, k, out)
}

/// Column route for `decode_owned_output`: returns `BlockOutput::Deferred` when a block is
/// high-expansion (zero large intermediate allocation, algebraic CRC checked before delivery).
fn column_owned_output<I: bwt::InverseBwt>(
    s: &mut Scratch<I>,
    n: usize,
    orig_ptr: u32,
    stored: u32,
    _block_bound: usize,
    k: Kernels,
    mut out: Vec<u8>,
) -> Result<BlockOutput, ErrorKind> {
    let cooperative = s.inverse.wants_checkpoints();
    #[cfg(feature = "trace")]
    trace::mark_sized(
        trace::Kind::InvertStart,
        trace::NONE,
        n as u64,
        trace::UNREAD,
    );
    let in_place = !cooperative && s.inverse.invert_in_place(&mut s.ll, &s.counts, orig_ptr);
    if cooperative {
        let cps = &s.checkpoints;
        s.inverse
            .invert_checkpointed(&s.ll, &s.counts, cps, orig_ptr, &mut s.rle);
    } else if !in_place {
        s.inverse.invert(&s.ll, &s.counts, orig_ptr, &mut s.rle);
    }
    #[cfg(feature = "trace")]
    trace::mark(trace::Kind::InvertEnd, trace::NONE);
    #[cfg(any(test, feature = "trace"))]
    s.record_allocation(
        if in_place {
            trace::OutputRoute::ColumnInPlace
        } else {
            trace::OutputRoute::ColumnSeparate
        },
        n,
        _block_bound,
        k,
    );
    #[cfg(not(any(test, feature = "trace")))]
    let _ = n;
    let inverted_len = if in_place { s.ll.len() } else { s.rle.len() };
    let limit = rle::high_exp_limit(inverted_len);
    let fits = {
        let inverted: &[u8] = if in_place { &s.ll } else { &s.rle };
        rle::unrle_bounded(inverted, &mut out, k, limit)?
    };
    if fits {
        let computed = crc::crc32(&out, k);
        if computed != stored {
            return Err(ErrorKind::BlockCrc { stored, computed });
        }
        return Ok(BlockOutput::Expanded(out));
    }
    out.clear();
    let src_buf = if in_place {
        std::mem::replace(&mut s.ll, out)
    } else {
        std::mem::replace(&mut s.rle, out)
    };
    let (expanded_len, computed) = match rle::plan_and_crc(&src_buf, &mut s.rle_runs, k) {
        Ok(pair) => pair,
        Err(e) => {
            if in_place {
                s.ll = src_buf;
            } else {
                s.rle = src_buf;
            }
            return Err(e);
        }
    };
    if computed != stored {
        if in_place {
            s.ll = src_buf;
        } else {
            s.rle = src_buf;
        }
        return Err(ErrorKind::BlockCrc { stored, computed });
    }
    let runs = std::mem::take(&mut s.rle_runs);
    Ok(BlockOutput::Deferred(rle::DeferredRle::new(
        src_buf,
        runs,
        expanded_len,
    )))
}

/// RLE1 undone into `out` and the block's CRC checked against `stored` (`decode_block`'s
/// last steps): the CRC, or the error with `out` as it was
fn finish(inverted: &[u8], stored: u32, k: Kernels, out: &mut Vec<u8>) -> Result<u32, ErrorKind> {
    #[cfg(feature = "ideal-rle1")]
    if ideal::rle1::mode() == ideal::Mode::Replay {
        if let Some(idx) = ideal::current_block() {
            if ideal::rle1::replay_append(idx, inverted, out) {
                return Ok(stored);
            }
            if let Some(r) = ideal::rle1::summary_append(idx, inverted, out, stored, k) {
                return r;
            }
        }
    }
    #[cfg(feature = "ideal-rle1")]
    ideal::rle1::count_executed();
    let start = out.len();
    #[cfg(not(feature = "ideal-rle1"))]
    {
        let limit = rle::high_exp_limit(inverted.len());
        match rle::unrle_bounded(inverted, out, k, limit) {
            Ok(true) => {
                let computed = crc::crc32(&out[start..], k);
                if computed != stored {
                    out.truncate(start);
                    return Err(ErrorKind::BlockCrc { stored, computed });
                }
                Ok(computed)
            }
            Ok(false) => {
                let mut runs = Vec::new();
                let (expanded_len, computed) = rle::plan_and_crc(inverted, &mut runs, k)?;
                if computed != stored {
                    return Err(ErrorKind::BlockCrc { stored, computed });
                }
                rle::expand_all_into(inverted, &runs, out, expanded_len);
                Ok(computed)
            }
            Err(kind) => {
                out.truncate(start);
                Err(kind)
            }
        }
    }
    #[cfg(feature = "ideal-rle1")]
    {
        if let Err(kind) = rle::unrle(inverted, out, k) {
            out.truncate(start);
            return Err(kind);
        }
        let computed = crc::crc32(&out[start..], k);
        if computed != stored {
            out.truncate(start);
            return Err(ErrorKind::BlockCrc { stored, computed });
        }
        if ideal::rle1::mode() == ideal::Mode::Record {
            if let Some(idx) = ideal::current_block() {
                ideal::rle1::record(idx, &out[start..]);
                let runs = ideal::rle1::find_runs_for_record(inverted)?;
                ideal::rle1::record_summary(idx, &runs, computed);
            }
        }
        Ok(computed)
    }
}

/// A whole .bz2 (its streams one after another) decoded on this thread, every block's and
/// stream's CRC checked, with the fastest kernels this CPU has. Each block is routed per
/// `R_rec_sym` to OpenCells or Cells (with Segmented fallback).
pub fn decode(data: &[u8]) -> Result<Vec<u8>, Error> {
    let k = Kernels::detect();
    let mut sc = stream::Scanner::new(stream::SliceSource(data));
    let mut out = Vec::new();
    let mut s = Scratch::<open::SeqRouted>::default();
    let mut syms = block::SymBuf::default();
    loop {
        match sc.next_compact(syms)? {
            stream::CompactEvent::Block {
                index,
                bit,
                symbols,
                ..
            } => {
                decode_routed_block_compact(&symbols, k, &mut s, &mut out).map_err(|kind| {
                    Error {
                        kind,
                        block: Some(index),
                        bit: Some(bit),
                    }
                })?;
                syms = symbols.syms;
            }
            stream::CompactEvent::Done => return Ok(out),
        }
    }
}

/// Fast path for compact single-block streams (independent of file name or source):
/// returns `Some(res)` iff `data` is a single-block stream whose end marker and combined
/// CRC match EOF, decoding it on the calling thread with zero worker/scanner/copier threads.
/// Returns `None` for multi-block streams or any error so the caller keeps exact parity.
fn decode_single_block_if_exact(data: &[u8]) -> Option<Result<Vec<u8>, Error>> {
    let mut sc = stream::Scanner::new(stream::SliceSource(data));
    let stream::CompactEvent::Block {
        index,
        bit,
        end,
        symbols,
        ..
    } = sc.next_compact(block::SymBuf::default()).ok()?
    else {
        return None;
    };
    let total_bits = (data.len() as u64).saturating_mul(8);
    if total_bits < end.saturating_add(80) || total_bits > end.saturating_add(87) {
        return None;
    }
    if !matches!(
        sc.next_compact(block::SymBuf::default()),
        Ok(stream::CompactEvent::Done)
    ) {
        return None;
    }
    let k = Kernels::detect();
    let mut s = Scratch::<open::SeqRouted>::default();
    let mut out = Vec::new();
    Some(
        decode_routed_block_compact(&symbols, k, &mut s, &mut out)
            .map(|_| out)
            .map_err(|kind| Error {
                kind,
                block: Some(index),
                bit: Some(bit),
            }),
    )
}

/// A whole .bz2 decoded on `threads` threads (at least 1), in order, spent as
/// `StreamDecoder::new` plans them. The output is assembled on the calling thread while a
/// helper thread first-touches it ahead of the copies (`whole`)
pub fn decode_parallel(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    if !parallel::is_forced() {
        if threads <= 1 {
            return decode(data);
        }
        if data.len() <= (128 << 10) {
            if let Some(res) = decode_single_block_if_exact(data) {
                return res;
            }
        }
    }
    if let Some((out, _)) = decode_parallel_direct(data, threads) {
        return Ok(out);
    }
    decode_parallel_shaped(
        data,
        threads,
        whole::Shape::for_input_threads(data.len(), threads),
    )
}

/// Where the general dispatch admits the whole-block routes (`parallel::whole_output_workers`:
/// a shared affinity of at least `parallel::DIRECT_FROM_CORES` physical cores, at least as
/// many threads asked as cores, the AVX2 and CLMUL kernels and no CPU quota), one guarded
/// attempt decodes straight into one contiguous destination (`placed::contiguous::budget`,
/// #3486) on one worker a core, at most the threads asked. Any refusal drops the attempt
/// whole and production decides the result or the exact error. Returns the output and the
/// workers the attempt used.
pub(crate) fn decode_parallel_direct(data: &[u8], threads: usize) -> Option<(Vec<u8>, usize)> {
    let workers = parallel::whole_output_workers_here(threads, Kernels::detect())?;
    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT)
}

/// `decode_parallel` with the assembly's epoch and touch policy `shape` (the tests' tiny
/// shapes cross every boundary on small streams)
pub(crate) fn decode_parallel_shaped(
    data: &[u8],
    threads: usize,
    shape: whole::Shape,
) -> Result<Vec<u8>, Error> {
    let dec = StreamDecoder::new(
        threads,
        parallel::SLOTS_PER_THREAD * threads.max(1),
        Kernels::detect(),
    );
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                // (a chunk the scanner is done with, where there is one)
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        // each block copied or expanded directly into `out`, its buffer given back for the next
        let res = whole::assemble_output(shape, |spent| dec.read_block_output(spent).transpose());
        dec.cancel();
        res
    })
}

/// `decode` with the kernels `k` and the inverse-BWT kernel `I`: `bwt::Cells` is
/// the calling-thread default; `bwt::Segmented` is its fallback and reference,
/// and `bwt::Plain` is the plain walk.
pub fn decode_with<I: bwt::InverseBwt>(data: &[u8], k: Kernels) -> Result<Vec<u8>, Error> {
    let mut sc = stream::Scanner::new(stream::SliceSource(data));
    let mut out = Vec::new();
    let mut s = Scratch::<I>::default();
    let mut syms = block::SymBuf::default();
    loop {
        match sc.next_compact(syms)? {
            stream::CompactEvent::Block {
                index,
                bit,
                symbols,
                ..
            } => {
                decode_block_compact(&symbols, k, &mut s, &mut out).map_err(|kind| Error {
                    kind,
                    block: Some(index),
                    bit: Some(bit),
                })?;
                syms = symbols.syms;
            }
            stream::CompactEvent::Done => return Ok(out),
        }
    }
}

/// What `decode_blocks` read: each block's bit range and CRC, and where it stopped
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Range {
    /// each block's (start bit, end bit, CRC), in order
    pub blocks: Vec<(u64, u64, u32)>,
    /// the bit after the last item read: `end_bit`, or the bit after a stream's end
    /// marker and its CRC, where the range met one
    pub end: u64,
    /// whether it met the stream's end marker (then `stored_combined` is its CRC)
    pub stream_end: bool,
    pub stored_combined: u32,
}

/// The blocks of `data` from `start_bit` (a block header's first bit) to `end_bit` (the
/// next block's first bit, or a stream end marker's), in a stream of `level` (1-9),
/// appended to `out`, each block's CRC checked; a range that meets its stream's end marker
/// stops there. For a reader that finds block boundaries itself and decodes ranges of
/// blocks in parallel (the sweep reader's block-aligned segments, which today take
/// `lbzip2 -n1` each): it can combine the returned CRCs (`combine`) to check its stream's.
/// This calling-thread range API routes each block per `R_rec_sym` to OpenCells or Cells
/// (with Segmented fallback).
pub fn decode_blocks(
    data: &[u8],
    start_bit: u64,
    end_bit: u64,
    level: u32,
    k: Kernels,
    out: &mut Vec<u8>,
) -> Result<Range, Error> {
    let mut s = Scratch::<open::SeqRouted>::default();
    let mut syms = block::SymBuf::default();
    let mut range = Range {
        end: start_bit,
        ..Range::default()
    };
    let mut bit = start_bit;
    while bit < end_bit {
        let index = range.blocks.len() as u64;
        let at = |kind| Error {
            kind,
            block: Some(index),
            bit: Some(bit),
        };
        let mut br = bits::Bits::at(data, bit);
        let item = block::read_item_compact(&mut br, level, syms);
        if br.overran() {
            return Err(at(ErrorKind::Truncated));
        }
        let next = br.bit_pos();
        match item.map_err(|(kind, _)| at(kind))?.0 {
            block::CompactItem::End(crc) => {
                range.stream_end = true;
                range.stored_combined = crc;
                range.end = next;
                return Ok(range);
            }
            block::CompactItem::Block(b) => {
                if next > end_bit {
                    return Err(at(ErrorKind::RangeOvershoot));
                }
                let crc = decode_routed_block_compact(&b, k, &mut s, out).map_err(at)?;
                range.blocks.push((bit, next, crc));
                syms = b.syms;
            }
        }
        bit = next;
        range.end = bit;
    }
    Ok(range)
}

/// A stream's combined CRC from its blocks' CRCs, in order
pub fn combine(crcs: impl IntoIterator<Item = u32>) -> u32 {
    crcs.into_iter().fold(0, |c, b| c.rotate_left(1) ^ b)
}

impl<const F: bool> Scratch<bwt::CellsKernel<F>> {
    /// Experimental route coverage, used by the forced-route fuzzer.
    #[doc(hidden)]
    pub fn cells_counts(&self) -> bwt::CellsCounts {
        self.inverse.counts()
    }
}

impl<const V: u8, const F: bool> Scratch<bwt::CellsVariant<V, F>> {
    /// The lazy kernel's route coverage (and, research only, the staged kernel's), for the
    /// fuzzer.
    #[doc(hidden)]
    pub fn cells_counts(&self) -> bwt::CellsCounts {
        self.inverse.counts()
    }
    /// The most slots the last lazy induction took from each pool, and that block's
    /// letters.
    #[doc(hidden)]
    pub fn lazy_pool(&self) -> (usize, usize) {
        self.inverse.pool()
    }
}

#[cfg(test)]
impl Scratch<open::SeqRouted> {
    pub(crate) fn cells_counts(&self) -> bwt::CellsCounts {
        self.inverse.cells_counts()
    }
    pub(crate) fn open_blocks(&self) -> usize {
        self.inverse.open_blocks
    }
    pub(crate) fn cells_blocks(&self) -> usize {
        self.inverse.cells_blocks
    }
    pub(crate) fn open_opened(&self) -> usize {
        self.inverse.open_opened()
    }
    pub(crate) fn open_capped(&self) -> usize {
        self.inverse.open_capped()
    }
}
