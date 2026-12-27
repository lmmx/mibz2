module

public import LeanBwt.BackEnd.Error
public import LeanBwt.BackEnd.Rle1
public import LeanBwt.BackEnd.Crc32
public import LeanBwt.BackEnd.BlockCompose
public import LeanBwt.BackEnd.Stream

/-!
# Kernel-Checked Executable Reference Witnesses for `LeanBwt.BackEnd`

Every theorem in this file is proved purely by kernel reduction (`rfl` / `decide` / `simp`) or
by applying the general algebraic theorems — **zero `native_decide`, zero `sorry`,
and standard Lean axioms only**.

Covers:
1. Standard CRC-32/BZIP2 check value (`"123456789"` → `0xFC891918`, empty → `0x00000000`)
   across bitwise, LUT, slice-by-16/8/1, and CLMUL/PMULL paths (`src/crc.rs:607`).
2. RLE1 edge cases mirroring `src/rle.rs:miri_edge_runs` (0/3/4/5/101/259 runs, `RunUnfinished`,
   in-place equivalence, clean-RLE1 quartet detection, and `rle1Encode` roundtrips).
3. Concrete byte-level bzip2 stream framing and malformed-input witnesses mirroring
   `src/stream.rs` and `src/read.rs` (`Empty`, `NotBz2`, `TrailingData`, `Truncated`,
   `StreamCrc`, `BadBlockMagic`, `Randomised`, `BadOrigPtr`, valid empty stream, and
   concatenated multi-stream decoding).
-/

@[expose] public section

namespace LeanBwt.BackEnd.Tests

/-! ## 1. CRC-32/BZIP2 Standard Check Values (`src/crc.rs:607`) -/

/-- Standard ASCII `"123456789"` byte vector. -/
def crcCheckBytes : List UInt8 :=
  [0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39]

theorem crc32Bitwise_empty : crc32Bitwise [] = 0x00000000 := by
  decide

private theorem step_0x31 : crcByteBitwise crcInit 0x31 = 0x9EFBCF93 := by decide
private theorem step_0x32 : crcByteBitwise 0x9EFBCF93 0x32 = 0x3FEC5E6A := by decide
private theorem step_0x33 : crcByteBitwise 0x3FEC5E6A 0x33 = 0xD952F164 := by decide
private theorem step_0x34 : crcByteBitwise 0xD952F164 0x34 = 0xA695C4AA := by decide
private theorem step_0x35 : crcByteBitwise 0xA695C4AA 0x35 = 0xBD9AB747 := by decide
private theorem step_0x36 : crcByteBitwise 0xBD9AB747 0x36 = 0xD8F06C8F := by decide
private theorem step_0x37 : crcByteBitwise 0xD8F06C8F 0x37 = 0x0D8A14C4 := by decide
private theorem step_0x38 : crcByteBitwise 0x0D8A14C4 0x38 = 0x49E3C2FB := by decide
private theorem step_0x39 : crcByteBitwise 0x49E3C2FB 0x39 = 0x0376E6E7 := by decide

theorem crc32Bitwise_check_value : crc32Bitwise crcCheckBytes = 0xFC891918 := by
  unfold crc32Bitwise crcUpdateBitwise crcCheckBytes
  simp only [List.foldl_cons, List.foldl_nil,
    step_0x31, step_0x32, step_0x33, step_0x34, step_0x35,
    step_0x36, step_0x37, step_0x38, step_0x39]
  decide

theorem crc32Lut_check_value : crc32Lut crcCheckBytes = 0xFC891918 := by
  rw [crc32Lut_eq_bitwise]
  exact crc32Bitwise_check_value

theorem crc32Sliced_check_value : crc32Sliced crcCheckBytes = 0xFC891918 := by
  rw [crc32Sliced_eq_bitwise]
  exact crc32Bitwise_check_value

theorem clmulUpdate_check_value :
    crcFinalize (clmulUpdate crcInit crcCheckBytes) = 0xFC891918 := by
  rw [clmulUpdate_eq_bitwise]
  exact crc32Bitwise_check_value

theorem xpowMod_32_eq_poly : xpowMod 32 = crcPolyBV := by
  unfold xpowMod
  have h1 : crcBitStepNBV 16 1#32 = 0x00010000#32 := by decide
  have h2 : crcBitStepNBV 16 0x00010000#32 = crcPolyBV := by decide
  change crcBitStepNBV (16 + 16) 1#32 = crcPolyBV
  rw [crcBitStepNBV_add, h1, h2]

/-! ## 2. RLE1 Edge Cases (`src/rle.rs:miri_edge_runs`) -/

theorem unrle_empty_witness : unrle [] = .ok [] := by
  rw [unrle.eq_def]

theorem unrle_three_equal_no_run :
    unrle [0x61, 0x61, 0x61] = .ok [0x61, 0x61, 0x61] := by
  rw [unrle.eq_def]

theorem unrle_four_equal_eof_unfinished :
    unrle [0x61, 0x61, 0x61, 0x61] = .error .runUnfinished := by
  rw [unrle.eq_def]; simp

theorem unrle_four_plus_zero_shrinks :
    unrle [0x61, 0x61, 0x61, 0x61, 0] = .ok [0x61, 0x61, 0x61, 0x61] := by
  rw [unrle.eq_def]
  simp only [beq_self_eq_true, Bool.and_self, ↓reduceIte]
  rw [unrle.eq_def]
  simp [Except.map]

theorem unrle_four_plus_one :
    unrle [0x61, 0x61, 0x61, 0x61, 1] = .ok [0x61, 0x61, 0x61, 0x61, 0x61] := by
  rw [unrle.eq_def]
  simp only [beq_self_eq_true, Bool.and_self, ↓reduceIte]
  rw [unrle.eq_def]
  simp [Except.map]

/-- Five `'a'` bytes: the 5th `'a'` (`0x61 = 97`) is interpreted as the extra count,
yielding `4 + 97 = 101` copies of `'a'`. -/
theorem unrle_five_a_is_101_bytes :
    (unrle [0x61, 0x61, 0x61, 0x61, 0x61]).map List.length = .ok 101 := by
  rw [unrle.eq_def]
  simp only [beq_self_eq_true, Bool.and_self, ↓reduceIte]
  rw [unrle.eq_def]
  simp only [Except.map, List.append_nil, List.length_replicate]
  rfl

/-- Maximum single-run expansion: `4 + 255 = 259` copies. -/
theorem unrle_four_plus_255_is_259_bytes :
    (unrle [0x42, 0x42, 0x42, 0x42, 0xFF]).map List.length = .ok 259 := by
  rw [unrle.eq_def]
  simp only [beq_self_eq_true, Bool.and_self, ↓reduceIte]
  rw [unrle.eq_def]
  simp only [Except.map, List.append_nil, List.length_replicate]
  rfl

theorem unrleInPlace_adjacent_runs :
    unrleInPlace [0x61, 0x61, 0x61, 0x61, 2, 0x62, 0x62, 0x62, 0x62, 0, 0x63] =
      .ok [0x61, 0x61, 0x61, 0x61, 0x61, 0x61, 0x62, 0x62, 0x62, 0x62, 0x63] := by
  rw [unrleInPlace_eq_unrle, unrle.eq_def]
  simp only [beq_self_eq_true, Bool.and_self, ↓reduceIte]
  rw [unrle.eq_def]
  simp only [beq_self_eq_true, Bool.and_self, ↓reduceIte]
  rw [unrle.eq_def]
  simp [Except.map]

theorem hasRle1Quartet_three_false : hasRle1Quartet [1, 1, 1, 2, 2, 2] = false := rfl

theorem hasRle1Quartet_four_true : hasRle1Quartet [1, 2, 2, 2, 2, 3] = true := rfl

theorem rle1Encode_roundtrip_concrete :
    unrle (rle1Encode [1, 1, 1, 1, 1, 2, 3, 3, 3, 3, 4]) =
      .ok [1, 1, 1, 1, 1, 2, 3, 3, 3, 3, 4] :=
  unrle_rle1Encode [1, 1, 1, 1, 1, 2, 3, 3, 3, 3, 4]

/-! ## 3. Stream Framing and Malformed-Input Byte Witnesses (`src/stream.rs`) -/

/-- Stub body parser for header/EOS-only concrete tests (never invoked on header/EOS errors). -/
def stubBody (_data : List UInt8) (_bit _level : Nat) : BodyParseOutcome :=
  .err .badBlockMagic 0

def stubDecodeBlk (_blk : BlockInput) : Except ErrorKind (List UInt8) :=
  .ok []

theorem stream_empty_input :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk [] =
      .error { kind := .empty, block := none, bit := some 0 } := rfl

theorem stream_not_bz2_hello :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk [0x68, 0x65, 0x6C, 0x6C, 0x6F] =
      .error { kind := .notBz2, block := none, bit := some 0 } := rfl

theorem stream_bad_level_zero :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk
      [0x42, 0x5A, 0x68, 0x30, 0x17, 0x72, 0x45, 0x38, 0x50, 0x90, 0x00, 0x00, 0x00, 0x00] =
      .error { kind := .notBz2, block := none, bit := some 0 } := rfl

theorem stream_valid_empty_level9 :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk (emptyBzip2Stream 9) = .ok [] :=
  decodeStreams_emptyBzip2Stream stubBody stubDecodeBlk 9 (by decide) (by decide)

theorem stream_concatenated_two_empty :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk
      (emptyBzip2Stream 9 ++ emptyBzip2Stream 1) = .ok [] := rfl

theorem stream_trailing_data_rejected :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk
      (emptyBzip2Stream 9 ++ [0x58, 0x59, 0x5A]) =
      .error { kind := .trailingData, block := none, bit := some 112 } := rfl

theorem stream_truncated_after_header :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk
      [0x42, 0x5A, 0x68, 0x39, 0x17, 0x72] =
      .error { kind := .truncated, block := some 0, bit := some 32 } := rfl

theorem stream_bad_combined_crc :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk
      [0x42, 0x5A, 0x68, 0x39, 0x17, 0x72, 0x45, 0x38, 0x50, 0x90, 0x00, 0x00, 0x00, 0x01] =
      .error { kind := .streamCrc 1 0, block := some 0, bit := some 32 } := rfl

theorem stream_bad_block_magic :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk
      [0x42, 0x5A, 0x68, 0x39, 0xDE, 0xAD, 0xBE, 0xEF, 0x12, 0x34] =
      .error { kind := .badBlockMagic, block := some 0, bit := some 32 } := rfl

/-- Block header with `BLOCK_MAGIC` (`0x314159265359`), CRC `0`, `randomised = 1`, `orig_ptr = 0`
(total 105 bits = 13 bytes + 1 bit → 14 bytes after `BZh1`). -/
theorem stream_randomised_block_rejected :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk
      [0x42, 0x5A, 0x68, 0x31,
       0x31, 0x41, 0x59, 0x26, 0x53, 0x59,
       0x00, 0x00, 0x00, 0x00,
       0x80, 0x00, 0x00, 0x00] =
      .error { kind := .randomised, block := some 0, bit := some 32 } := rfl

/-- Block header at level 1 (`maxBlockLen 1 = 100_000`) with `randomised = 0` and
`orig_ptr = 0x1FFFFF > 100_010` yields `ErrorKind.badOrigPtr`. -/
theorem stream_bad_orig_ptr_header_rejected :
    decodeStreams (parseBitstreamItem stubBody) stubDecodeBlk
      [0x42, 0x5A, 0x68, 0x31,
       0x31, 0x41, 0x59, 0x26, 0x53, 0x59,
       0x00, 0x00, 0x00, 0x00,
       0x1F, 0xFF, 0xFF, 0x80] =
      .error { kind := .badOrigPtr, block := some 0, bit := some 32 } := rfl

end LeanBwt.BackEnd.Tests
