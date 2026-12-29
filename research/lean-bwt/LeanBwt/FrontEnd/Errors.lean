module

/-!
# bzip2 / mibz2 Error Semantics and Format Constants

Exact Lean 4 mirror of the error taxonomy (`ErrorKind`, `Error`) in `src/lib.rs` and the
front-end format bounds in `src/block.rs`, `src/huff.rs`, `src/mtf.rs`, and `src/runs.rs`.

This module is pure and zero-dependency (imports nothing from Mathlib), so both executable
reference decoders and downstream proof modules can depend on it cheaply.
-/

@[expose] public section

namespace LeanBwt.FrontEnd

/-- Exact mirror of `mibz2`'s `ErrorKind` (`src/lib.rs`). Every malformed-input condition
across stream framing, block header, Huffman coding, MTF/RLE2, BWT primary index, RLE1,
CRC checks, and range/reader boundaries is represented explicitly. -/
inductive ErrorKind where
  | empty
  | notBz2
  | badBlockMagic
  | randomised
  | badOrigPtr
  | noSymbols
  | badGroups
  | badSelectors
  | badSelector
  | badCodeLength
  | badHuffmanCode
  | selectorOverrun
  | runTooLong
  | blockTooLong
  | runUnfinished
  | blockCrc (stored computed : UInt32)
  | streamCrc (stored computed : UInt32)
  | truncated
  | trailingData
  | blockTooLarge
  | rangeOvershoot
  | cancelled
  | io (msg : String)
  | internal (msg : String)
  deriving DecidableEq, Repr, BEq

/-- Exact mirror of `mibz2`'s `Error` (`src/lib.rs`), pairing an `ErrorKind` with optional
block number and starting bit offset in the input stream. -/
structure DecodeError where
  kind : ErrorKind
  block : Option Nat := none
  bit : Option Nat := none
  deriving DecidableEq, Repr, BEq

/-- 48-bit bzip2 block header magic (`0x314159265359`, ASCII `"1AY&SY"`, digits of π). -/
def blockMagic : Nat := 0x314159265359

/-- 48-bit bzip2 end-of-stream magic (`0x177245385090`, digits of √π). -/
def endMagic : Nat := 0x177245385090

/-- Maximum number of Huffman tables per bzip2 block (`src/block.rs: MAX_GROUPS`). -/
def maxGroups : Nat := 6

/-- Minimum number of Huffman tables per bzip2 block (`src/block.rs`). -/
def minGroups : Nat := 2

/-- Maximum number of retained selectors per block (`src/block.rs: MAX_SELECTORS`).
Selectors beyond this count are still read and validated (for unary range and overrun)
before being dropped, matching libbzip2 1.0.8 and `src/block.rs:390`. -/
def maxSelectors : Nat := 18002

/-- Number of Huffman-coded symbols governed by each selector (`src/huff.rs: GROUP`). -/
def groupSize : Nat := 50

/-- Maximum number of symbols in a block (`MAX_SELECTORS * GROUP`). -/
def maxSyms : Nat := maxSelectors * groupSize

/-- Maximum Huffman code length allowed by bzip2 (`src/block.rs:522`, `src/huff.rs:936`). -/
def maxCodeLen : Nat := 20

/-- Maximum Huffman alphabet size (`256 + 2 = 258`: `RUNA`, `RUNB`, up to 255 MTF moves, `EOB`). -/
def maxAlpha : Nat := 258

/-- Root LUT bit width in `src/huff.rs` (`LUT_BITS = 10`, 1024 entries). -/
def lutBits : Nat := 10

/-- Root LUT entry count (`2^10 = 1024`). -/
def lutLen : Nat := 1 <<< lutBits

/-- Second-level `SubLut` capacity in `src/huff.rs` (`SUB_CAP = 1024`). -/
def subCap : Nat := 1024

/-- Exclusive upper bound on RLE2 run weight `weight` (`2^21`, `src/mtf.rs: MAX_RUN_WEIGHT`). -/
def maxRunWeight : Nat := 2 * 1024 * 1024

/-- Maximum run length per run record in `src/runs.rs` (`CAP = 127`). -/
def runCap : Nat := 127

/-- Block-size multiplier per compression level `1..=9` (`100_000 * level`). -/
def blockSizeUnit : Nat := 100000

/-- Maximum decoded BWT block length for compression level `level`. -/
def maxBlockLen (level : Nat) : Nat := blockSizeUnit * level

end LeanBwt.FrontEnd
