module

/-!
# Unified bzip2 / mibz2 Error Taxonomy (`src/lib.rs:333-417`)

Single canonical Lean 4 mirror of the 24-variant `ErrorKind` enum and located `DecodeError`
(`Error { kind, block, bit }`) from `src/lib.rs`, shared identically across:
- `LeanBwt.FrontEnd` (`LeanBwt/FrontEnd/Errors.lean`)
- `LeanBwt.BackEnd` (`LeanBwt/BackEnd/Error.lean`)
- `LeanBwt.Parallel` (`LeanBwt/Parallel/SpeculativeRecovery.lean`)
- `LeanBwt.EndToEnd` (end-to-end bitstream-to-verified-output composition)

This module is pure and zero-dependency (imports nothing from Mathlib), so executable
front-end, back-end, and parallel modules all share the exact same definitional error types.
-/

@[expose] public section

namespace LeanBwt.Bzip2

/-- Exact mirror of `src/lib.rs:ErrorKind` (all 24 variants). -/
inductive ErrorKind where
  /-- No input bytes at all (`src/stream.rs`: `first = true`, EOF). -/
  | empty
  /-- Input does not start with `BZh[1-9]` (`src/stream.rs`: `first = true`). -/
  | notBz2
  /-- 48-bit magic is neither `BLOCK_MAGIC` nor `END_MAGIC` (`src/block.rs`). -/
  | badBlockMagic
  /-- Deprecated bzip2 0.9.0 randomised block bit set (`src/block.rs`). -/
  | randomised
  /-- Primary BWT index `orig_ptr` exceeds `10 + max_len` or `n - 1` (`src/block.rs`, `src/lib.rs`). -/
  | badOrigPtr
  /-- Block declares zero in-use symbols (`src/block.rs`). -/
  | noSymbols
  /-- Number of Huffman tables is outside `2..=6` (`src/block.rs`). -/
  | badGroups
  /-- Block declares zero selectors (`src/block.rs`). -/
  | badSelectors
  /-- Unary MTF selector index `≥ n_groups` (`src/block.rs`). -/
  | badSelector
  /-- Delta-coded Huffman code length leaves `1..=20` (`src/block.rs`). -/
  | badCodeLength
  /-- Oversubscribed / unassigned Huffman bit pattern (`src/huff.rs`). -/
  | badHuffmanCode
  /-- Block symbols outrun declared selector count (`src/block.rs`). -/
  | selectorOverrun
  /-- RUNA/RUNB count overflows or exceeds block bound (`src/mtf.rs`, `src/runs.rs`). -/
  | runTooLong
  /-- Decoded MTF block exceeds `100_000 * level` (`src/mtf.rs`, `src/runs.rs`). -/
  | blockTooLong
  /-- Block ends immediately after 4 equal bytes with no RLE1 count byte (`src/rle.rs`). -/
  | runUnfinished
  /-- Block decoded CRC-32/BZIP2 disagrees with header's stored CRC (`src/lib.rs`). -/
  | blockCrc (stored computed : UInt32)
  /-- Stream EOS combined CRC disagrees with folded block CRCs (`src/stream.rs`). -/
  | streamCrc (stored computed : UInt32)
  /-- Bitstream overran EOF before completing the current item (`src/stream.rs`). -/
  | truncated
  /-- Non-`BZh[1-9]` bytes follow a completed stream (`src/stream.rs`: mibz2 rejects trailing data). -/
  | trailingData
  /-- Compressed item exceeded the 64 MiB `MAX_ITEM` lookahead ceiling (`src/stream.rs`). -/
  | blockTooLarge
  /-- A block in `decode_blocks` ran past `end_bit` (`src/lib.rs`). -/
  | rangeOvershoot
  /-- Decode cancelled by reader (`src/parallel.rs`). -/
  | cancelled
  /-- Underlying `Read` I/O failure (`src/read.rs`: `ErrorKind::Io(std::io::ErrorKind, String)`). -/
  | io (kind msg : String)
  /-- Internal invariant failure (`src/lib.rs`). -/
  | internal (msg : String)
  deriving BEq, DecidableEq, Repr

/-- Exact mirror of `src/lib.rs:Error` (`kind`, 0-based cross-stream block index, bit offset). -/
structure DecodeError where
  kind : ErrorKind
  block : Option Nat := none
  bit : Option Nat := none
  deriving BEq, DecidableEq, Repr

end LeanBwt.Bzip2
