module

/-!
# bzip2 Back-End Error Taxonomy and Framing Constants

Exact Lean 4 mirror of the shipped error taxonomy (`ErrorKind`, `Error`) and framing
constants from `src/lib.rs`, `src/block.rs`, and `src/stream.rs`.

Every variant of `src/lib.rs:ErrorKind` (lines 333–370) is preserved verbatim so that
malformed-input theorems in `LeanBwt.BackEnd.Rle1`, `LeanBwt.BackEnd.Crc32`,
`LeanBwt.BackEnd.BlockCompose`, and `LeanBwt.BackEnd.Stream` can distinguish every
shipped failure mode (`Empty`, `NotBz2`, `BadBlockMagic`, `Randomised`, `BadOrigPtr`,
`RunUnfinished`, `BlockCrc`, `StreamCrc`, `Truncated`, `TrailingData`, `BlockTooLarge`,
`RangeOvershoot`, etc.).
-/

@[expose] public section

namespace LeanBwt.BackEnd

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
  /-- Underlying `Read` I/O failure (`src/read.rs`). -/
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

/-- 48-bit block header magic (`0x314159265359`, ASCII `"1AY&SY"`, digits of π). -/
def blockMagic : UInt64 := 0x314159265359

/-- 48-bit end-of-stream magic (`0x177245385090`, digits of √π). -/
def endMagic : UInt64 := 0x177245385090

/-- Maximum uncompressed (pre-RLE1) BWT block length for compression level `level ∈ 1..=9`. -/
def maxBlockLen (level : Nat) : Nat := 100000 * level

/-- Maximum compressed item size (`64 MiB`, `src/stream.rs:MAX_ITEM`). -/
def maxCompressedItemBytes : Nat := 64 * 1024 * 1024

/-- bzip2 stream header prefix bytes `"BZh"` (`[0x42, 0x5A, 0x68]`). -/
def headerPrefix : List UInt8 := [0x42, 0x5A, 0x68]

/-- Validate a 4-byte stream header slice, returning the compression level `1..=9` iff valid. -/
def parseHeaderLevel : List UInt8 → Option Nat
  | 0x42 :: 0x5A :: 0x68 :: lvl :: _ =>
    if 0x31 ≤ lvl.toNat ∧ lvl.toNat ≤ 0x39 then some (lvl.toNat - 0x30) else none
  | _ => none

theorem parseHeaderLevel_bounds {bs : List UInt8} {lvl : Nat}
    (h : parseHeaderLevel bs = some lvl) : 1 ≤ lvl ∧ lvl ≤ 9 := by
  unfold parseHeaderLevel at h
  split at h
  · split at h
    · rename_i hc
      cases h
      omega
    · cases h
  · cases h

theorem parseHeaderLevel_bzh (lvl : Nat) (h1 : 1 ≤ lvl) (h9 : lvl ≤ 9) (rest : List UInt8) :
    parseHeaderLevel (0x42 :: 0x5A :: 0x68 :: UInt8.ofNat (0x30 + lvl) :: rest) = some lvl := by
  have hlt : 0x30 + lvl < UInt8.size := by change 0x30 + lvl < 256; omega
  have htoNat : (UInt8.ofNat (0x30 + lvl)).toNat = 0x30 + lvl :=
    UInt8.toNat_ofNat_of_lt hlt
  simp only [parseHeaderLevel, htoNat]
  split
  · congr 1; omega
  · omega

end LeanBwt.BackEnd
