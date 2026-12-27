module

public import LeanBwt.Bzip2.Error

/-!
# bzip2 Back-End Error Taxonomy and Framing Constants

Exact Lean 4 mirror of the shipped error taxonomy (`ErrorKind`, `Error`) and framing
constants from `src/lib.rs`, `src/block.rs`, and `src/stream.rs`.

Every variant of `src/lib.rs:ErrorKind` (lines 333–370) is preserved verbatim via
`LeanBwt.Bzip2.ErrorKind` so that malformed-input theorems in `LeanBwt.BackEnd.Rle1`,
`LeanBwt.BackEnd.Crc32`, `LeanBwt.BackEnd.BlockCompose`, and `LeanBwt.BackEnd.Stream` can
distinguish every shipped failure mode.
-/

@[expose] public section

namespace LeanBwt.BackEnd

/-- Exact mirror of `src/lib.rs:ErrorKind` (all 24 variants), unified via `LeanBwt.Bzip2.ErrorKind`. -/
abbrev ErrorKind := LeanBwt.Bzip2.ErrorKind

namespace ErrorKind
export LeanBwt.Bzip2.ErrorKind (empty notBz2 badBlockMagic randomised badOrigPtr noSymbols
  badGroups badSelectors badSelector badCodeLength badHuffmanCode selectorOverrun runTooLong
  blockTooLong runUnfinished blockCrc streamCrc truncated trailingData blockTooLarge
  rangeOvershoot cancelled io internal)
end ErrorKind

/-- Exact mirror of `src/lib.rs:Error` (`kind`, 0-based cross-stream block index, bit offset),
unified via `LeanBwt.Bzip2.DecodeError`. -/
abbrev DecodeError := LeanBwt.Bzip2.DecodeError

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
