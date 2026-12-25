//! The fixtures: everything the film shows about data is read from here, once.
//!
//! `trace/make_fixtures.py` writes the files and `trace/check_fixtures.py` checks them against
//! references that did not produce them; `trace/SCHEMA.md` describes every field.

use serde::Deserialize;

/// A small block with everything about it: the bits, the columns, the walk and every step.
#[derive(Debug, Clone, Deserialize)]
pub struct Miniature {
    pub text: String,
    pub stream: String,
    pub n: usize,
    pub block: Vec<u8>,
    pub rle1: Vec<Rle1>,
    pub primary: usize,
    pub first: Vec<u8>,
    pub last: Vec<u8>,
    pub psi: Vec<usize>,
    pub lf: Vec<usize>,
    pub walk: Vec<usize>,
    pub loops: Vec<Vec<usize>>,
    pub alphabet: Vec<u8>,
    pub codebooks: Vec<Vec<u8>>,
    pub selectors: Vec<usize>,
    pub payload_bits: usize,
    pub symbols: Vec<Symbol>,
    pub runs: Vec<Run>,
    pub crc: String,
    pub stream_crc: String,
    pub open: Open,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rle1 {
    pub text_at: usize,
    pub block_at: usize,
    pub byte: u8,
    pub length: usize,
    pub count: u8,
}

/// One Huffman symbol and what it did.
#[derive(Debug, Clone, Deserialize)]
pub struct Symbol {
    /// Bit offset from the first payload bit.
    pub at: usize,
    pub code: String,
    pub table: usize,
    pub symbol: usize,
    /// The move-to-front list before the symbol. Empty in the genuine block's excerpt.
    #[serde(default)]
    pub front: Vec<u8>,
    /// `A`, `B` (run digits), a rank, or `END`.
    pub name: String,
    pub byte: Option<u8>,
    /// First row it writes, and how many.
    pub row: usize,
    pub rows: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Run {
    pub row: usize,
    pub width: usize,
    pub byte: u8,
}

/// The constructor's input, every step, and what it hands on.
#[derive(Debug, Clone, Deserialize)]
pub struct Open {
    pub limit: usize,
    pub m: usize,
    pub retained: Vec<usize>,
    pub strips: Vec<Strip>,
    pub ribbons: Vec<RibbonSpec>,
    pub lands: Vec<usize>,
    pub leaves: Vec<usize>,
    pub steps: Vec<Step>,
    pub final_lands: Vec<usize>,
    pub final_leaves: Vec<usize>,
    pub final_width: Vec<usize>,
    pub final_word: Vec<Vec<u8>>,
    pub tape: Vec<u8>,
    pub bands: Vec<Band>,
    /// Retained rank to (next retained rank, band).
    pub links: Vec<(usize, usize)>,
    pub tour: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Strip {
    pub row: usize,
    pub width: usize,
    pub byte: u8,
    /// The rows it comes from: LF of its first row.
    pub from: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RibbonSpec {
    pub id: usize,
    pub kind: Kind,
    pub width: usize,
    pub word: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Strip,
    FromDock,
    ToDock,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Step {
    pub kind: StepKind,
    pub into: usize,
    pub out: usize,
    pub into_width: usize,
    pub out_width: usize,
    pub rows: usize,
    pub first_row: isize,
    pub into_word: Vec<u8>,
    pub out_word: Vec<u8>,
    pub joined: Vec<u8>,
    /// (offset, length) on the tape, when the join had to copy.
    pub tape: Option<(usize, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepKind {
    /// Both ribbons end on the same rows.
    Equal,
    /// The ribbon that leaves was wider: it is cut.
    CutOut,
    /// The ribbon that lands was wider: it is cut.
    CutIn,
    /// A ribbon that lands where it leaves.
    Loop,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Band {
    pub at: usize,
    pub width: usize,
    pub source: usize,
    pub letter: u8,
    pub word: Vec<u8>,
}

/// Block 1 of the Wikidata corpus: counts, samples and its whole first diagram.
#[derive(Debug, Clone, Deserialize)]
pub struct Block {
    pub n: usize,
    pub out_bytes: usize,
    pub primary: usize,
    pub crc: String,
    pub alphabet: Vec<u8>,
    pub codebooks: Vec<Vec<u8>>,
    pub selectors: usize,
    pub selectors_first: Vec<usize>,
    pub payload_bits: usize,
    pub symbol_count: usize,
    /// Index of the first symbol listed in `symbols`.
    pub symbols_first: usize,
    pub symbols: Vec<Symbol>,
    pub runs: Runs,
    pub open: BlockOpen,
    pub codes: PerCode,
    pub code_bytes: PerCode,
    pub walk_first: Vec<usize>,
    pub walk_new_line: usize,
    pub walk_new_page: usize,
    pub left: Vec<usize>,
    /// (first row, width, letter) of each thick run, and the first row it comes from.
    pub strips: Vec<(usize, usize, u8)>,
    pub strip_from: Vec<usize>,
    pub exchange: BlockExchange,
    pub words: Vec<Word>,
    pub parts: Parts,
    pub tour_first: Vec<(usize, String, usize)>,
    pub text_first: String,
}

/// The tour as the shipped code takes it: 96 parts from evenly spaced kept rows.
#[derive(Debug, Clone, Deserialize)]
pub struct Parts {
    /// Hops of each part, in the order the walkers take them.
    pub hops: Vec<usize>,
    /// The parts in the order their words are written.
    pub order: Vec<usize>,
}

impl Block {
    /// The first row of the strip that lands on `row`: LF of `row`, whose last letter is `byte`.
    pub fn from(&self, row: usize, byte: u8) -> usize {
        self.strips
            .binary_search_by_key(&row, |s| s.0)
            .ok()
            .filter(|&i| self.strips[i].2 == byte)
            .map(|i| self.strip_from[i])
            .expect("a strip starts there")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Runs {
    pub all: usize,
    pub thin: usize,
    pub thick: usize,
    pub thin_rows: usize,
    pub thick_rows: usize,
    pub longest: usize,
    /// Run records as the decoder counts them: one for every 127 rows of a run.
    pub records: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BlockOpen {
    pub limit: usize,
    pub m: usize,
    pub strips: usize,
    pub ribbons: usize,
    pub steps: usize,
    pub equal: usize,
    pub cut_out: usize,
    pub cut_in: usize,
    #[serde(rename = "loop")]
    pub loops: usize,
    pub removed_mean: f64,
    pub removed_median: usize,
    pub removed_max: usize,
    pub copies: usize,
    pub tape_bytes: usize,
    pub bands: usize,
    pub hops: usize,
    pub distinct_words: usize,
    pub distinct_bytes: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PerCode {
    pub letter: usize,
    pub short: usize,
    pub long: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BlockExchange {
    pub width: Vec<usize>,
    pub kind: String,
    pub lands: Vec<usize>,
    pub leaves: Vec<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Word {
    /// How often the tour writes it.
    pub links: usize,
    pub bytes: usize,
    pub text: String,
    /// The bands of neighbouring kept rows that have this word: each is stored as one.
    pub bands: Vec<usize>,
    /// Where each copy starts, in the block's bytes.
    pub at: Vec<usize>,
}

/// Benchmark figures, recomputed from the release's raw runs by `trace/make_bench.py`.
#[derive(Debug, Clone, Deserialize)]
pub struct Bench {
    pub machine: String,
    /// Decoded bytes of one copy of the corpus.
    pub copy_bytes: usize,
    pub copy_compressed: usize,
    pub readers: Readers,
    pub scanner: Scanner,
    pub whole: Whole,
    pub changed: Changed,
    pub touch: Touch,
    pub load: Load,
    pub process: Process,
    pub first: First,
    pub costs: Costs,
}

/// The first release with the shorter walk against the one before it: how many times as fast, by thread count.
#[derive(Debug, Clone, Deserialize)]
pub struct First {
    pub version: String,
    pub before: String,
    pub threads: Vec<usize>,
    pub ratio: Vec<f32>,
}

/// The two readers over the same four copies in memory, blocks lent: GB/s by thread count.
#[derive(Debug, Clone, Deserialize)]
pub struct Readers {
    pub copies: usize,
    pub threads: Vec<usize>,
    /// Up to so many threads, each was pinned to a core of its own; with more, none was.
    pub pinned: usize,
    pub stream: Vec<f32>,
    /// Workers behind the stream's one reader.
    pub stream_workers: Vec<usize>,
    pub in_memory: Vec<f32>,
    pub in_memory_read_10: f32,
    pub stream_megabytes: usize,
    pub in_memory_megabytes: usize,
    pub stream_cores_busy: f32,
    pub in_memory_cores_busy: f32,
}

/// The stream's one scanner thread: its time for four copies, and the rate that allows.
#[derive(Debug, Clone, Deserialize)]
pub struct Scanner {
    pub milliseconds: f32,
    pub ceiling: f32,
    pub workers: usize,
    pub scan_cpu_s: f32,
    pub work_cpu_s: f32,
    pub version: String,
}

/// `decode_parallel` by output size: v0.5.35 and v0.5.36, in GB/s.
#[derive(Debug, Clone, Deserialize)]
pub struct Whole {
    pub threads: usize,
    pub limit_bytes: usize,
    pub sizes: Vec<Size>,
    pub megabytes_x4: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Size {
    pub copies: usize,
    pub bytes: usize,
    pub before: f32,
    pub after: f32,
    pub megabytes: usize,
}

/// v0.5.36's time over v0.5.35's.
#[derive(Debug, Clone, Deserialize)]
pub struct Changed {
    pub copies: usize,
    pub stream_10: f32,
    pub in_memory: Vec<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Touch {
    pub copies: usize,
    pub page_faults: usize,
    pub output_pages: usize,
    pub pool_page_faults: usize,
}

/// A load that needs the last one's answer, in a table a little larger than a full block's.
#[derive(Debug, Clone, Deserialize)]
pub struct Load {
    pub bytes: usize,
    pub nanoseconds: f32,
    pub cycles: f32,
    pub clock_ghz: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Process {
    pub copies: usize,
    pub threads: Vec<usize>,
    pub mibz2_ms: Vec<usize>,
    pub lbzip2_ms: Vec<usize>,
}

/// Where one thread's cycles go, in per cent. Counted on `version`, not on the release shown.
#[derive(Debug, Clone, Deserialize)]
pub struct Costs {
    pub version: String,
    pub copies: usize,
    pub threads: usize,
    pub cycles: u64,
    pub share: Share,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Share {
    pub huffman: f32,
    pub mtf: f32,
    pub pass1: f32,
    pub induction: f32,
    pub wiring: f32,
    pub chase: f32,
    pub spelling: f32,
    pub settle: f32,
    pub other: f32,
}

#[derive(Debug, Clone)]
pub struct Trace {
    pub mini: Miniature,
    pub cycle: Miniature,
    pub block: Block,
    pub bench: Bench,
}

impl Trace {
    pub fn load() -> Self {
        fn read<T: serde::de::DeserializeOwned>(name: &str, json: &str) -> T {
            serde_json::from_str(json).unwrap_or_else(|e| panic!("fixtures/{name}: {e}"))
        }
        Self {
            mini: read("mini.json", include_str!("../fixtures/mini.json")),
            cycle: read("loop.json", include_str!("../fixtures/loop.json")),
            block: read("block.json", include_str!("../fixtures/block.json")),
            bench: read("bench.json", include_str!("../fixtures/bench.json")),
        }
    }
}
