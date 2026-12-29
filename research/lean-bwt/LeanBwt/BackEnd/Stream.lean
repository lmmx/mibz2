module

public import LeanBwt.BackEnd.Error
public import LeanBwt.BackEnd.Rle1
public import LeanBwt.BackEnd.Crc32
public import LeanBwt.BackEnd.BlockCompose

/-!
# Bzip2 Stream Framing, Concatenated Streams, Range Partitioning, and Malformed-Input Semantics

This module formalizes the stream framing state machine in `src/stream.rs` (`Scanner::next`,
`Scanner::next_compact`, `State::Header`/`Stream`/`Done`), the single-stream / multi-stream
entry points in `src/lib.rs` (`decode`, `decode_parallel`, `decode_blocks`, `combine`, `Range`),
and the streaming reader invariants in `src/read.rs`:

1. **MSB-first bitstream cursor & byte alignment (`alignToByte`)**:
   exact match for `src/bits.rs` and `src/stream.rs:191, 302` (`self.bit.div_ceil(8) * 8`),
   including the padding-bit skipping rule between concatenated streams.
2. **Concrete stream header & block/EOS header parser**:
   - `BZh[1-9]` header validation (`ErrorKind.empty`, `ErrorKind.notBz2`, `ErrorKind.trailingData`).
   - 48-bit `BLOCK_MAGIC` (`0x3141_5926_5359`) and `END_MAGIC` (`0x1772_4538_5090`) dispatch
     with `ErrorKind.badBlockMagic`, `ErrorKind.randomised`, `ErrorKind.badOrigPtr`, and
     overrun-to-`ErrorKind.truncated` precedence (`src/stream.rs:163-165, 275-277`).
   - Pluggable front-end body decoder attachment point for `LeanBwt/FrontEnd/` (Huffman + MTF + RLE2),
     while executing completely concretely on empty streams, malformed headers, EOS markers,
     and concatenated streams.
3. **Stored-CRC vs. Computed-CRC Coupling Theorem (`src/stream.rs:196-200`)**:
   proves that `Scanner`'s accumulation of `combined = combined.rotate_left(1) ^ block.stored_crc`
   agrees with `combineCrcs` over computed block CRCs whenever every block passes `finishBlock`.
4. **Concatenated-stream composition & parallel range-combine (`src/lib.rs:decode_blocks`, `combine`)**:
   proves exact output + combined-CRC equivalence when splitting a stream's blocks across
   arbitrary ranges and combining via `rotlN (rhsBlocks % 32) lhsCrc ^^^ rhsCrc`, plus
   explicit `ErrorKind.rangeOvershoot` semantics.
-/

@[expose] public section

namespace LeanBwt.BackEnd

/-! ## 1. Bit-Level Cursor and Byte Alignment (`src/bits.rs`, `src/stream.rs:191`) -/

/-- Next byte boundary at or after bit offset `bit`: `bit.div_ceil(8) * 8` (`src/stream.rs:191`). -/
def alignToByte (bit : Nat) : Nat :=
  ((bit + 7) / 8) * 8

theorem alignToByte_ge (bit : Nat) : bit ≤ alignToByte bit := by
  unfold alignToByte; omega

theorem alignToByte_lt (bit : Nat) : alignToByte bit < bit + 8 := by
  unfold alignToByte; omega

theorem alignToByte_dvd (bit : Nat) : 8 ∣ alignToByte bit := by
  unfold alignToByte; exact ⟨(bit + 7) / 8, by omega⟩

theorem alignToByte_of_mul8 (n : Nat) : alignToByte (8 * n) = 8 * n := by
  unfold alignToByte; omega

theorem alignToByte_monotone {a b : Nat} (h : a ≤ b) : alignToByte a ≤ alignToByte b := by
  unfold alignToByte; omega

/-- Read a single MSB-first bit from `data` at bit offset `bit` (`src/bits.rs`). -/
def readBitAt (data : List UInt8) (bit : Nat) : Option Bool :=
  match data[bit / 8]? with
  | none => none
  | some byte => some (byte.toBitVec.getLsbD (7 - bit % 8))

/-- Read `count` MSB-first bits starting at `bit` into a `UInt64`, returning `none` on EOF overrun. -/
def readBitsAt (data : List UInt8) (bit : Nat) : Nat → Option UInt64
  | 0 => some 0
  | count + 1 =>
    match readBitAt data bit, readBitsAt data (bit + 1) count with
    | some b, some rest =>
      let bVal : UInt64 := if b then 1 else 0
      some ((bVal <<< UInt64.ofNat count) ||| rest)
    | _, _ => none

theorem readBitAt_isSome_iff (data : List UInt8) (bit : Nat) :
    (readBitAt data bit).isSome ↔ bit < 8 * data.length := by
  unfold readBitAt
  cases h : data[bit / 8]? with
  | none =>
    have hge : data.length ≤ bit / 8 := List.getElem?_eq_none_iff.mp h
    simp only [Option.isSome_none, Bool.false_eq_true, false_iff]
    omega
  | some b =>
    have hlt : bit / 8 < data.length := (List.getElem?_eq_some_iff.mp h).1
    simp only [Option.isSome_some, true_iff]
    omega

/-- Exact EOF-overrun characterization of `readBitsAt`:
reading `count` bits at `bit` succeeds iff `count = 0` or `bit + count ≤ 8 * data.length`. -/
theorem readBitsAt_isSome_iff (data : List UInt8) (bit count : Nat) :
    (readBitsAt data bit count).isSome ↔ count = 0 ∨ bit + count ≤ 8 * data.length := by
  induction count generalizing bit with
  | zero =>
    simp [readBitsAt]
  | succ count ih =>
    simp only [readBitsAt]
    have h1 := readBitAt_isSome_iff data bit
    have h2 := ih (bit + 1)
    cases hb : readBitAt data bit with
    | none =>
      rw [hb] at h1
      simp only [Option.isSome_none, Bool.false_eq_true, false_iff] at h1 ⊢
      omega
    | some b =>
      rw [hb] at h1
      simp only [Option.isSome_some, true_iff] at h1
      cases hr : readBitsAt data (bit + 1) count with
      | none =>
        rw [hr] at h2
        simp only [Option.isSome_none, Bool.false_eq_true, false_iff] at h2 ⊢
        omega
      | some rest =>
        rw [hr] at h2
        simp only [Option.isSome_some, true_iff] at h2 ⊢
        rcases h2 with rfl | hle
        · exact Or.inr (by omega)
        · exact Or.inr (by omega)

/-- Reading `count` bits strictly inside `a` is unaffected by appending `b`. -/
theorem readBitAt_append_left (a b : List UInt8) (bit : Nat) (h : bit < 8 * a.length) :
    readBitAt (a ++ b) bit = readBitAt a bit := by
  unfold readBitAt
  have hidx : bit / 8 < a.length := by omega
  rw [List.getElem?_append_left hidx]

theorem readBitsAt_append_left (a b : List UInt8) (bit count : Nat)
    (h : bit + count ≤ 8 * a.length) :
    readBitsAt (a ++ b) bit count = readBitsAt a bit count := by
  induction count generalizing bit with
  | zero => rfl
  | succ count ih =>
    simp only [readBitsAt]
    rw [readBitAt_append_left a b bit (by omega), ih (bit + 1) (by omega)]

/-- Reading `count` bits from `a ++ b` starting at `8 * a.length + bit` equals reading from `b` at `bit`. -/
theorem readBitAt_append_right (a b : List UInt8) (bit : Nat) :
    readBitAt (a ++ b) (8 * a.length + bit) = readBitAt b bit := by
  unfold readBitAt
  have hdiv : (8 * a.length + bit) / 8 = a.length + bit / 8 := by omega
  have hmod : (8 * a.length + bit) % 8 = bit % 8 := by omega
  rw [hdiv, hmod, List.getElem?_append_right (by omega), Nat.add_sub_cancel_left]

theorem readBitsAt_append_right (a b : List UInt8) (bit count : Nat) :
    readBitsAt (a ++ b) (8 * a.length + bit) count = readBitsAt b bit count := by
  induction count generalizing bit with
  | zero => rfl
  | succ count ih =>
    simp only [readBitsAt]
    rw [readBitAt_append_right, show 8 * a.length + bit + 1 = 8 * a.length + (bit + 1) by omega,
        ih (bit + 1)]

/-- Read a 48-bit magic marker (`BLOCK_MAGIC` or `END_MAGIC`). -/
def readMagic48 (data : List UInt8) (bit : Nat) : Option UInt64 :=
  readBitsAt data bit 48

/-- Read a 32-bit big-endian unsigned integer from an arbitrary bit position. -/
def readU32BeBits (data : List UInt8) (bit : Nat) : Option UInt32 :=
  (readBitsAt data bit 32).map UInt64.toUInt32

/-- Read a 24-bit unsigned integer (`orig_ptr`) from an arbitrary bit position. -/
def readU24BeBits (data : List UInt8) (bit : Nat) : Option Nat :=
  (readBitsAt data bit 24).map UInt64.toNat

/-! ## 2. Stream Header Parser (`src/stream.rs:108-146, 225-256`) -/

/-- Parse a 4-byte `BZh[1-9]` stream header at byte offset `byteOff`.
- At EOF (`byteOff ≥ data.length`): returns `ErrorKind.empty` if `first = true`,
  or `.ok none` (`State::Done`) if `first = false`.
- On valid `BZh[1-9]`: returns `.ok (some level)` with `1 ≤ level ≤ 9`.
- Otherwise (including < 4 remaining bytes or bad magic/level): returns `ErrorKind.notBz2`
  if `first = true`, or `ErrorKind.trailingData` if `first = false` (`src/stream.rs:138-143`). -/
def parseStreamHeaderAt (data : List UInt8) (byteOff : Nat) (first : Bool) :
    Except DecodeError (Option Nat) :=
  let atBit := 8 * byteOff
  let mkErr (k : ErrorKind) : DecodeError := { kind := k, block := none, bit := some atBit }
  let tail := data.drop byteOff
  match tail with
  | [] =>
    if first then .error (mkErr .empty) else .ok none
  | _ :: _ =>
    match parseHeaderLevel tail with
    | some level => .ok (some level)
    | none => .error (mkErr (if first then .notBz2 else .trailingData))

theorem parseStreamHeaderAt_empty (first : Bool) :
    parseStreamHeaderAt [] 0 first =
      if first then .error { kind := .empty, block := none, bit := some 0 } else .ok none := by
  cases first <;> rfl

theorem parseStreamHeaderAt_bzh (lvl : Nat) (h1 : 1 ≤ lvl) (h9 : lvl ≤ 9)
    (rest : List UInt8) (first : Bool) :
    parseStreamHeaderAt (0x42 :: 0x5A :: 0x68 :: UInt8.ofNat (0x30 + lvl) :: rest) 0 first =
      .ok (some lvl) := by
  unfold parseStreamHeaderAt
  simp only [List.drop_zero, parseHeaderLevel_bzh lvl h1 h9 rest]

/-- Padding bits strictly before `byteOff * 8` do not affect `parseStreamHeaderAt` at `byteOff`. -/
theorem parseStreamHeaderAt_drop_eq (a b : List UInt8) (byteOff : Nat) (first : Bool)
    (h : a.drop byteOff = b.drop byteOff) :
    parseStreamHeaderAt a byteOff first = parseStreamHeaderAt b byteOff first := by
  unfold parseStreamHeaderAt
  rw [h]

/-! ## 3. Bitstream Item Parser and Front-End Attachment Interface -/

/-- Decoded stream item emitted by the front-end parser (`src/block.rs:Item`). -/
inductive ParsedItem where
  | endOfStream (storedCrc : UInt32) (bitsUsed : Nat)
  | block (input : BlockInput) (bitsUsed : Nat)
  deriving DecidableEq, Repr

/-- Outcome of attempting to parse one stream item at `(data, bit, level)`.
Explicitly distinguishes `.overran` from `.err` so `Scanner`'s overrun-precedence rule
(`src/stream.rs:163-165, 275-277`) is exact. -/
inductive ItemParseOutcome where
  | ok (item : ParsedItem)
  | overran (bitsUsed : Nat)
  | err (kind : ErrorKind) (bitsUsed : Nat)
  deriving DecidableEq, Repr

/-- Outcome of parsing a block's front-end body (symbol map, Huffman tables, selectors,
MTF/RLE2) starting immediately after the 105-bit block header (`magic + crc + rand + orig_ptr`).
This is the exact attachment interface to `LeanBwt/FrontEnd/`. -/
inductive BodyParseOutcome where
  | ok (bwtColumn : List UInt8) (bodyBits : Nat)
  | overran (bodyBits : Nat)
  | err (kind : ErrorKind) (bodyBits : Nat)
  deriving DecidableEq, Repr

/-- Concrete bitstream item parser matching `src/block.rs:read_item` header dispatch:
- Reads 48-bit magic; returns `.overran` on EOF.
- On `END_MAGIC`: reads 32-bit stored stream CRC; returns `.endOfStream crc 80` (or `.overran`).
- On `BLOCK_MAGIC`: reads 32-bit block CRC, 1-bit `randomised`, 24-bit `orig_ptr` (105 bits total);
  rejects `randomised = true` (`ErrorKind.randomised`) and `orig_ptr > 10 + maxBlockLen level`
  (`ErrorKind.badOrigPtr`), then calls `parseBody data (bit + 105) level`.
- On any other 48-bit magic: returns `.err .badBlockMagic 48`. -/
def parseBitstreamItem (parseBody : List UInt8 → Nat → Nat → BodyParseOutcome)
    (data : List UInt8) (bit : Nat) (level : Nat) : ItemParseOutcome :=
  match readMagic48 data bit with
  | none => .overran (8 * data.length - bit)
  | some magic =>
    if magic == endMagic then
      match readU32BeBits data (bit + 48) with
      | none => .overran (8 * data.length - bit)
      | some stored => .ok (.endOfStream stored 80)
    else if magic == blockMagic then
      match readU32BeBits data (bit + 48), readBitAt data (bit + 80), readU24BeBits data (bit + 81) with
      | some crc, some rand, some origPtr =>
        if rand then
          .err .randomised 105
        else if origPtr > 10 + maxBlockLen level then
          .err .badOrigPtr 105
        else
          match parseBody data (bit + 105) level with
          | .overran b => .overran (105 + b)
          | .err k b => .err k (105 + b)
          | .ok col b =>
            .ok (.block { level := level, storedCrc := crc, randomised := false,
                          origPtr := origPtr, bwtColumn := col } (105 + b))
      | _, _, _ => .overran (8 * data.length - bit)
    else
      .err .badBlockMagic 48

/-! ## 4. Scanner State Machine and Concatenated-Stream Decoder (`src/stream.rs`) -/

/-- Exact mirror of `src/stream.rs:State`. -/
inductive ScannerState where
  | header (first : Bool)
  | stream (level : Nat) (combined : UInt32)
  | done
  deriving DecidableEq, Repr

/-- Complete single- and multi-stream decoder loop matching `src/stream.rs:Scanner`
composed with block decoding (`src/lib.rs:decode`).
Every `State::Header` consumes 32 bits (`BZh[1-9]`), and every `State::Stream` item
must consume at least 1 bit (`bitsUsed > 0`) and not exceed `8 * data.length`
(otherwise EOF overrun yields `ErrorKind.truncated`). -/
def decodeStreamsAux
    (parseItem : List UInt8 → Nat → Nat → ItemParseOutcome)
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (data : List UInt8)
    (fuel : Nat)
    (state : ScannerState) (bit blocks streams : Nat) (acc : List UInt8) :
    Except DecodeError (List UInt8) :=
  match fuel with
  | 0 => .error { kind := .truncated, block := none, bit := some bit }
  | fuel' + 1 =>
    match state with
    | .done => .ok acc
    | .header first =>
      match parseStreamHeaderAt data (bit / 8) first with
      | .error e => .error e
      | .ok none => decodeStreamsAux parseItem decodeBlk data fuel' .done bit blocks streams acc
      | .ok (some level) =>
        decodeStreamsAux parseItem decodeBlk data fuel'
          (.stream level 0) (bit + 32) blocks streams acc
    | .stream level combined =>
      let mkErr (k : ErrorKind) : DecodeError :=
        { kind := k, block := some blocks, bit := some bit }
      match parseItem data bit level with
      | .overran _ =>
        -- Overrun at EOF always maps to `ErrorKind.truncated` (`src/stream.rs:163-165, 275-277`).
        .error (mkErr .truncated)
      | .err k _ =>
        .error (mkErr k)
      | .ok (.endOfStream stored used) =>
        if bit + used > 8 * data.length then
          .error (mkErr .truncated)
        else if stored != combined then
          .error (mkErr (.streamCrc stored combined))
        else
          decodeStreamsAux parseItem decodeBlk data fuel'
            (.header false) (alignToByte (bit + used)) blocks (streams + 1) acc
      | .ok (.block blk used) =>
        if bit + used > 8 * data.length then
          .error (mkErr .truncated)
        else
          match decodeBlk blk with
          | .error k => .error (mkErr k)
          | .ok raw =>
            decodeStreamsAux parseItem decodeBlk data fuel'
              (.stream level (combineStep combined blk.storedCrc))
              (bit + used) (blocks + 1) streams (acc ++ raw)

/-- Top-level concatenated-stream decoder with canonical sufficient fuel `8 * data.length + 2`
(since every transition either finishes, consumes ≥ 1 bit, or moves to `.done` once at EOF). -/
def decodeStreams
    (parseItem : List UInt8 → Nat → Nat → ItemParseOutcome)
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (data : List UInt8) : Except DecodeError (List UInt8) :=
  decodeStreamsAux parseItem decodeBlk data (8 * data.length + 2) (.header true) 0 0 0 []

/-- Canonical full back-end stream decoder using `parseBitstreamItem` and `decodeBlockFull`. -/
noncomputable def decodeBzip2Streams
    (parseBody : List UInt8 → Nat → Nat → BodyParseOutcome)
    (data : List UInt8) : Except DecodeError (List UInt8) :=
  decodeStreams (parseBitstreamItem parseBody) decodeBlockFull data

/-! ## 5. Malformed-Input Semantics Theorems (`src/stream.rs`, `src/lib.rs`) -/

/-- **Empty input yields `ErrorKind.empty` at bit 0 (`src/stream.rs:124`)**. -/
theorem decodeStreams_empty
    (parseItem : List UInt8 → Nat → Nat → ItemParseOutcome)
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8)) :
    decodeStreams parseItem decodeBlk [] =
      .error { kind := .empty, block := none, bit := some 0 } := by
  rfl

/-- **Bad initial header yields `ErrorKind.notBz2` at bit 0 (`src/stream.rs:139`)**. -/
theorem decodeStreams_notBz2
    (parseItem : List UInt8 → Nat → Nat → ItemParseOutcome)
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (data : List UInt8) (hne : data ≠ [])
    (hbad : parseHeaderLevel data = none) :
    decodeStreams parseItem decodeBlk data =
      .error { kind := .notBz2, block := none, bit := some 0 } := by
  unfold decodeStreams
  have hfuel : 8 * data.length + 2 = (8 * data.length + 1) + 1 := rfl
  rw [hfuel]
  unfold decodeStreamsAux parseStreamHeaderAt
  cases data with
  | nil => exact absurd rfl hne
  | cons b rest =>
    simp only [Nat.zero_div, List.drop_zero, Nat.mul_zero, hbad, ↓reduceIte]

/-- **Overrun-to-`Truncated` Precedence Theorem (`src/stream.rs:163-165, 275-277`)**:
whenever the bitstream parser overruns EOF on an item at `(bit, blocks)`, the stream
decoder returns `ErrorKind.truncated` (taking precedence over any parse error). -/
theorem decodeStreamsAux_overran_truncated
    (parseItem : List UInt8 → Nat → Nat → ItemParseOutcome)
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (data : List UInt8) (fuel level : Nat) (combined : UInt32) (bit blocks streams : Nat)
    (acc : List UInt8) (used : Nat)
    (hov : parseItem data bit level = .overran used) :
    decodeStreamsAux parseItem decodeBlk data (fuel + 1) (.stream level combined) bit blocks streams acc =
      .error { kind := .truncated, block := some blocks, bit := some bit } := by
  simp [decodeStreamsAux, hov]

/-- **Stream-CRC Mismatch Theorem (`src/stream.rs:184-189, 296-301`)**:
an EOS item whose stored combined CRC differs from `combined` returns
`ErrorKind.streamCrc stored combined` with `block := some blocks, bit := some bit`. -/
theorem decodeStreamsAux_streamCrc_mismatch
    (parseItem : List UInt8 → Nat → Nat → ItemParseOutcome)
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (data : List UInt8) (fuel level : Nat) (combined stored : UInt32)
    (bit blocks streams used : Nat) (acc : List UInt8)
    (hitem : parseItem data bit level = .ok (.endOfStream stored used))
    (hfit : bit + used ≤ 8 * data.length)
    (hne : stored ≠ combined) :
    decodeStreamsAux parseItem decodeBlk data (fuel + 1) (.stream level combined) bit blocks streams acc =
      .error { kind := .streamCrc stored combined, block := some blocks, bit := some bit } := by
  unfold decodeStreamsAux
  dsimp only
  rw [hitem]
  have hnotgt : ¬(bit + used > 8 * data.length) := by omega
  have hbne : (stored != combined) = true := by simp [bne, beq_false_of_ne hne]
  simp [hnotgt, hbne]

/-- **Trailing-Data Rejection Theorem (`src/stream.rs:141, 252`)**:
after a valid stream ends (`first = false`), any remaining non-empty bytes that do not begin
with a valid `BZh[1-9]` header return `ErrorKind.trailingData` (the documented intentional
divergence from libbzip2). -/
theorem decodeStreamsAux_trailingData
    (parseItem : List UInt8 → Nat → Nat → ItemParseOutcome)
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (data : List UInt8) (fuel byteOff blocks streams : Nat) (acc : List UInt8)
    (hne : data.drop byteOff ≠ [])
    (hbad : parseHeaderLevel (data.drop byteOff) = none) :
    decodeStreamsAux parseItem decodeBlk data (fuel + 1) (.header false) (8 * byteOff) blocks streams acc =
      .error { kind := .trailingData, block := none, bit := some (8 * byteOff) } := by
  unfold decodeStreamsAux parseStreamHeaderAt
  have hdiv : 8 * byteOff / 8 = byteOff := by omega
  rw [hdiv]
  cases hd : data.drop byteOff with
  | nil => exact absurd hd hne
  | cons b rest =>
    rw [hd] at hbad
    simp only [hbad, Bool.false_eq_true, ↓reduceIte]

/-- Canonical 14-byte empty bzip2 stream at compression level `lvl ∈ 1..=9`:
`BZh<lvl> + END_MAGIC + 0x00000000`. -/
def emptyBzip2Stream (lvl : Nat) : List UInt8 :=
  [0x42, 0x5A, 0x68, UInt8.ofNat (0x30 + lvl),
   0x17, 0x72, 0x45, 0x38, 0x50, 0x90, 0x00, 0x00, 0x00, 0x00]

/-- **Concrete Empty Valid Bzip2 Stream Theorem (`BZh[1-9] + END_MAGIC + 0x00000000`)**:
for any compression level `1 ≤ lvl ≤ 9`, the canonical 14-byte empty bzip2 stream
decodes to `.ok []` regardless of the front-end block body parser. -/
theorem decodeStreams_emptyBzip2Stream
    (parseBody : List UInt8 → Nat → Nat → BodyParseOutcome)
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (lvl : Nat) (h1 : 1 ≤ lvl) (h9 : lvl ≤ 9) :
    decodeStreams (parseBitstreamItem parseBody) decodeBlk (emptyBzip2Stream lvl) = .ok [] := by
  have h4 : emptyBzip2Stream lvl =
      [0x42, 0x5A, 0x68, UInt8.ofNat (0x30 + lvl)] ++
      [0x17, 0x72, 0x45, 0x38, 0x50, 0x90, 0x00, 0x00, 0x00, 0x00] := rfl
  have hmagic : readMagic48 (emptyBzip2Stream lvl) 32 = some endMagic := by
    unfold readMagic48
    rw [h4, show (32 : Nat) = 8 * [0x42, 0x5A, 0x68, UInt8.ofNat (0x30 + lvl)].length + 0 by simp,
        readBitsAt_append_right]
    decide
  have hcrc : readU32BeBits (emptyBzip2Stream lvl) 80 = some 0 := by
    unfold readU32BeBits
    rw [h4, show (80 : Nat) = 8 * [0x42, 0x5A, 0x68, UInt8.ofNat (0x30 + lvl)].length + 48 by simp,
        readBitsAt_append_right]
    decide
  have hitem : ∀ level,
      parseBitstreamItem parseBody (emptyBzip2Stream lvl) 32 level = .ok (.endOfStream 0 80) := by
    intro level
    unfold parseBitstreamItem
    rw [hmagic]
    simp only [beq_self_eq_true, ↓reduceIte]
    rw [show (32 : Nat) + 48 = 80 by decide, hcrc]
  unfold decodeStreams
  have hlen : (emptyBzip2Stream lvl).length = 14 := rfl
  rw [hlen]
  -- Step 1: parse `BZh<lvl>` header at bit 0
  unfold decodeStreamsAux
  dsimp only
  have hhdr : parseStreamHeaderAt (emptyBzip2Stream lvl) 0 true = .ok (some lvl) :=
    parseStreamHeaderAt_bzh lvl h1 h9 _ true
  rw [show (0 : Nat) / 8 = 0 from rfl, hhdr]
  -- Step 2: parse EOS at bit 32
  unfold decodeStreamsAux
  dsimp only
  rw [hitem lvl]
  simp only [hlen, show ¬(32 + 80 > 8 * 14) by decide, ↓reduceIte, bne_self_eq_false,
    Bool.false_eq_true]
  -- Step 3: align to bit 112 (byte 14 = EOF), parse header with `first = false` -> `.ok none`
  unfold decodeStreamsAux
  dsimp only
  have halign : alignToByte (32 + 80) = 112 := by decide
  rw [halign]
  have heof : parseStreamHeaderAt (emptyBzip2Stream lvl) (112 / 8) false = .ok none := by
    unfold parseStreamHeaderAt
    have hdrop : (emptyBzip2Stream lvl).drop (112 / 8) = [] :=
      List.drop_eq_nil_of_le (by rw [hlen])
    rw [hdrop]
    rfl
  rw [heof]
  -- Step 4: `.done` -> `.ok []`
  rfl

/-! ## 6. Stored-CRC vs. Computed-CRC Coupling Theorem (`src/stream.rs:196-200`) -/

/-- **Stored-vs-Computed Combined-CRC Soundness Theorem (`src/stream.rs:196-200`)**:
`Scanner` computes the running stream CRC from each block's *header-stored* CRC (`symbols.crc`),
while workers check `crc32(decoded_raw) == stored_crc` via `finishBlock`.
Whenever every block in a stream succeeds under `finishBlock`, the scanner's stored combined CRC
equals the true combined CRC over the actual decoded block bytes. -/
theorem stored_eq_computed_combined_crc
    (blocks : List (List UInt8 × UInt32)) (decoded : List (List UInt8))
    (hlen : blocks.length = decoded.length)
    (hok : ∀ (i : Nat) (h1 : i < blocks.length) (h2 : i < decoded.length),
      finishBlock blocks[i].1 blocks[i].2 = .ok decoded[i]) :
    combineCrcs (blocks.map Prod.snd) =
      combineCrcs (decoded.map crc32Bitwise) := by
  have heq : blocks.map Prod.snd = decoded.map crc32Bitwise := by
    apply List.ext_getElem
    · simp [hlen]
    · intro i h1 h2
      simp only [List.getElem_map]
      have h1' : i < blocks.length := by simpa using h1
      have h2' : i < decoded.length := by simpa using h2
      have hfin := hok i h1' h2'
      unfold finishBlock at hfin
      cases hu : unrle blocks[i].1 with
      | error e => rw [hu] at hfin; simp at hfin
      | ok raw =>
        rw [hu] at hfin
        dsimp only at hfin
        by_cases hcrc : (crc32Bitwise raw == blocks[i].2) = true
        · rw [hcrc] at hfin
          simp only [↓reduceIte, Except.ok.injEq] at hfin
          subst hfin
          exact (eq_of_beq hcrc).symm
        · have hcf : (crc32Bitwise raw == blocks[i].2) = false := Bool.eq_false_iff.mpr hcrc
          rw [hcf] at hfin
          simp at hfin
  rw [heq]

/-! ## 7. Parallel Block-Range Decoding and Combine (`src/lib.rs:decode_blocks`, `combine`) -/

/-- A decoded block together with its bit span `[startBit, endBit)` inside a stream
(`src/lib.rs:Range`, `src/read.rs:BlockSpan`). -/
structure PositionedBlock where
  startBit : Nat
  endBit : Nat
  input : BlockInput
  deriving DecidableEq, Repr

/-- Result of decoding a contiguous range of blocks (`src/lib.rs:decode_blocks`). -/
structure RangeOutput where
  bytes : List UInt8
  combinedCrc : UInt32
  blockCount : Nat
  deriving DecidableEq, Repr

/-- Combine two adjacent range outputs (`src/lib.rs:1463-1474`, `combine`):
concatenate bytes, rotate left-hand combined CRC by `rhs.blockCount % 32` and XOR `rhs.combinedCrc`,
and add block counts. -/
def combineRangeOutputs (lhs rhs : RangeOutput) : RangeOutput :=
  { bytes := lhs.bytes ++ rhs.bytes
    combinedCrc := rotlN (rhs.blockCount % 32) lhs.combinedCrc ^^^ rhs.combinedCrc
    blockCount := lhs.blockCount + rhs.blockCount }

/-- Single fold step of `decodeBlockRange`. -/
def decodeBlockRangeStep
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (rangeEndBit : Nat)
    (acc : RangeOutput) (blk : PositionedBlock) : Except ErrorKind RangeOutput :=
  if blk.endBit > rangeEndBit then
    .error .rangeOvershoot
  else
    match decodeBlk blk.input with
    | .error e => .error e
    | .ok raw =>
      .ok { bytes := acc.bytes ++ raw
            combinedCrc := combineStep acc.combinedCrc blk.input.storedCrc
            blockCount := acc.blockCount + 1 }

/-- Decode a list of positioned blocks inside a range ending at `rangeEndBit`,
failing with `ErrorKind.rangeOvershoot` if any block extends past `rangeEndBit`
(`src/lib.rs:decode_blocks`), or propagating any block-decoding error. -/
def decodeBlockRange
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (rangeEndBit : Nat)
    (blocks : List PositionedBlock) : Except ErrorKind RangeOutput :=
  blocks.foldlM (decodeBlockRangeStep decodeBlk rangeEndBit)
    { bytes := [], combinedCrc := 0, blockCount := 0 }

private theorem decodeBlockRange_fold_exists
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (rangeEndBit : Nat) (blocks : List PositionedBlock) :
    ∀ (acc1 out1 : RangeOutput),
      blocks.foldlM (decodeBlockRangeStep decodeBlk rangeEndBit) acc1 = .ok out1 →
      ∀ (acc2 : RangeOutput), ∃ out2,
        blocks.foldlM (decodeBlockRangeStep decodeBlk rangeEndBit) acc2 = .ok out2 := by
  induction blocks with
  | nil => intro _ _ _ acc2; exact ⟨acc2, rfl⟩
  | cons b bs ih =>
    intro acc1 out1 h1 acc2
    simp only [List.foldlM_cons, decodeBlockRangeStep] at h1 ⊢
    by_cases hb : b.endBit > rangeEndBit
    · simp only [hb, ↓reduceIte, bind, Except.bind] at h1
      cases h1
    · simp only [hb, ↓reduceIte] at h1 ⊢
      cases hdb : decodeBlk b.input with
      | error e =>
        simp only [hdb, bind, Except.bind] at h1
        cases h1
      | ok r =>
        simp only [hdb, bind, Except.bind] at h1 ⊢
        exact ih _ _ h1 _

private theorem decodeBlockRange_fold_shift
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (rangeEndBit : Nat) (blocks : List PositionedBlock)
    (init res : RangeOutput)
    (h : decodeBlockRange decodeBlk rangeEndBit blocks = .ok res) :
    blocks.foldlM (decodeBlockRangeStep decodeBlk rangeEndBit) init =
      .ok (combineRangeOutputs init res) := by
  induction blocks generalizing init res with
  | nil =>
    unfold decodeBlockRange at h
    simp only [List.foldlM_nil] at h
    have heq : { bytes := [], combinedCrc := 0, blockCount := 0 } = res := by
      injection h
    subst heq
    simp [pure, Except.pure, combineRangeOutputs, rotlN]
  | cons blk rest ih =>
    unfold decodeBlockRange at h
    simp only [List.foldlM_cons, decodeBlockRangeStep] at h ⊢
    by_cases hov : blk.endBit > rangeEndBit
    · simp only [hov, ↓reduceIte, bind, Except.bind] at h
      cases h
    · simp only [hov, ↓reduceIte] at h ⊢
      cases hd : decodeBlk blk.input with
      | error e =>
        simp only [hd, bind, Except.bind] at h
        cases h
      | ok raw =>
        simp only [hd, bind, Except.bind, List.nil_append] at h ⊢
        rcases decodeBlockRange_fold_exists decodeBlk rangeEndBit rest _ _ h
            { bytes := [], combinedCrc := 0, blockCount := 0 } with ⟨resRest, hrest⟩
        have h1 := ih { bytes := raw, combinedCrc := combineStep 0 blk.input.storedCrc, blockCount := 1 }
          resRest hrest
        have h2 := ih { bytes := init.bytes ++ raw,
                        combinedCrc := combineStep init.combinedCrc blk.input.storedCrc,
                        blockCount := init.blockCount + 1 }
          resRest hrest
        rw [h1] at h
        have hres : res = combineRangeOutputs
            { bytes := raw, combinedCrc := combineStep 0 blk.input.storedCrc, blockCount := 1 }
            resRest := by
          injection h with heq; exact heq.symm
        rw [h2, hres]
        congr 1
        unfold combineRangeOutputs combineStep
        simp only [List.append_assoc, rotlN_mod32, rotl1_zero, UInt32.zero_xor, rotlN_xor]
        refine RangeOutput.mk.injEq .. |>.mpr ⟨rfl, ?_, by omega⟩
        rw [rotlN_add, UInt32.xor_assoc]
        rfl

/-- **Range-Partition Equivalence Theorem (`src/lib.rs:decode_blocks`, `combine`)**:
if a stream's blocks are split into two contiguous ranges `lhs ++ rhs` bounded by `rangeEndBit`,
decoding each range independently and combining via `combineRangeOutputs` produces the exact
same output bytes, combined CRC, and block count as decoding `lhs ++ rhs` sequentially. -/
theorem decodeBlockRange_append
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (rangeEndBit : Nat) (lhs rhs : List PositionedBlock)
    (outL outR : RangeOutput)
    (hl : decodeBlockRange decodeBlk rangeEndBit lhs = .ok outL)
    (hr : decodeBlockRange decodeBlk rangeEndBit rhs = .ok outR) :
    decodeBlockRange decodeBlk rangeEndBit (lhs ++ rhs) =
      .ok (combineRangeOutputs outL outR) := by
  unfold decodeBlockRange
  rw [List.foldlM_append]
  unfold decodeBlockRange at hl
  rw [hl]
  simp only [bind, Except.bind]
  exact decodeBlockRange_fold_shift decodeBlk rangeEndBit rhs outL outR hr

/-- **Range-Overshoot Rejection Theorem (`src/lib.rs:decode_blocks`)**:
if the next block in a range has `endBit > rangeEndBit`, `decodeBlockRange` rejects with
`ErrorKind.rangeOvershoot`. -/
theorem decodeBlockRange_overshoot
    (decodeBlk : BlockInput → Except ErrorKind (List UInt8))
    (rangeEndBit : Nat) (blk : PositionedBlock) (rest : List PositionedBlock)
    (hov : blk.endBit > rangeEndBit) :
    decodeBlockRange decodeBlk rangeEndBit (blk :: rest) = .error .rangeOvershoot := by
  unfold decodeBlockRange
  simp [List.foldlM_cons, decodeBlockRangeStep, hov, bind, Except.bind]

end LeanBwt.BackEnd
