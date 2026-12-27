module

public import LeanBwt.EndToEnd.Bridge

/-!
# End-to-End Bitstream-to-Verified-Output Theorems for `mibz2`

Instantiates `Parallel.BlockOracle` concretely from `LeanBwt.EndToEnd.Bridge`
(`BackEnd.parseBitstreamItem parseFrontEndBody` + `decodeBlockExecutable`), proves exact
equivalence between `BackEnd.Stream.decodeBzip2Streams`, computable `decodeStreamsExecutable`,
and `Parallel.seqDecode`, establishes an exact bit-consumption characterization from bit `0`
to `8 * data.length`, and proves a single unified bitstream-to-verified-output theorem across
every shipped entry point of `mibz2`:

- `decode` (sequential full stream & concatenated streams)
- `decode_parallel` / `decode_parallel_direct` (deferred exact-length placement)
- `decode_parallel_shaped` (`ReadyRing` out-of-order completions + `whole::assemble`)
- `decode_pooled` / `par_fused` (speculative chain walk, false-positive magic skipping, fallback)
- `BzReader::seq` and `BzReader::parallel_in_memory` (arbitrary chunked `read(cap)` schedules)
- `decode_blocks` / `scan` (range partitioning, associative combined-CRC folding, `rangeOvershoot`)
- Every single-block BWT inversion route (`Routes`, `CellsLanes`, `Parallel.openInvertBWT`)
  and RLE1/CRC-32 finisher (`BackEnd.finishBlock*` and `Settlement.PageSettlement`).
-/

@[expose] public section

namespace LeanBwt.EndToEnd

open LeanBwt.Bzip2

/-! ## 1. Concrete `Parallel.BlockOracle` Instantiation -/

/-- Bounds and magic proof for EOS items emitted by `BackEnd.parseBitstreamItem parseFrontEndBody`. -/
theorem parseBitstreamItem_eos_spec (data : List UInt8) (bit level : Nat)
    {stored : UInt32} {used : Nat}
    (h : BackEnd.parseBitstreamItem parseFrontEndBody data bit level =
      .ok (.endOfStream stored used)) :
    used = 80 ∧ bit + 80 ≤ 8 * data.length ∧ Parallel.read48 data bit = some Parallel.END_MAGIC := by
  unfold BackEnd.parseBitstreamItem at h
  cases hm : BackEnd.readMagic48 data bit with
  | none => rw [hm] at h; cases h
  | some magic =>
    rw [hm] at h
    dsimp only at h
    by_cases hend : (magic == BackEnd.endMagic) = true
    · simp only [hend, ↓reduceIte] at h
      cases h32 : BackEnd.readU32BeBits data (bit + 48) with
      | none => rw [h32] at h; cases h
      | some st =>
        rw [h32] at h
        simp only [BackEnd.ItemParseOutcome.ok.injEq, BackEnd.ParsedItem.endOfStream.injEq] at h
        rcases h with ⟨_, rfl⟩
        have hmagic_eq : magic = BackEnd.endMagic := beq_iff_eq.mp hend
        have h32_some : (BackEnd.readBitsAt data (bit + 48) 32).isSome = true := by
          unfold BackEnd.readU32BeBits at h32
          cases hr : BackEnd.readBitsAt data (bit + 48) 32 with
          | none => rw [hr] at h32; cases h32
          | some _ => rfl
        have hfit := (BackEnd.readBitsAt_isSome_iff data (bit + 48) 32).mp h32_some
        refine ⟨rfl, by omega, ?_⟩
        rw [parallel_read48_eq_backEnd_readMagic48, hm, hmagic_eq]
        rfl
    · simp only [hend, Bool.false_eq_true, ↓reduceIte] at h
      by_cases hblk : (magic == BackEnd.blockMagic) = true
      · simp only [hblk, ↓reduceIte] at h
        cases h1 : BackEnd.readU32BeBits data (bit + 48) with
        | none => rw [h1] at h; cases h
        | some _ =>
          rw [h1] at h
          cases h2 : BackEnd.readBitAt data (bit + 80) with
          | none => rw [h2] at h; cases h
          | some rand =>
            rw [h2] at h
            cases h3 : BackEnd.readU24BeBits data (bit + 81) with
            | none => rw [h3] at h; cases h
            | some origPtr =>
              rw [h3] at h
              dsimp only at h
              cases rand with
              | true => simp at h
              | false =>
                simp only [Bool.false_eq_true, ↓reduceIte] at h
                by_cases hop : origPtr > 10 + BackEnd.maxBlockLen level
                · simp only [hop, ↓reduceIte] at h; cases h
                · simp only [hop, ↓reduceIte] at h
                  cases hb : parseFrontEndBody data (bit + 105) level with
                  | overran _ => rw [hb] at h; cases h
                  | err _ _ => rw [hb] at h; cases h
                  | ok _ _ => rw [hb] at h; cases h
      · simp only [hblk, Bool.false_eq_true, ↓reduceIte] at h; cases h

/-- Bounds and magic proof for block items emitted by `BackEnd.parseBitstreamItem parseFrontEndBody`. -/
theorem parseBitstreamItem_block_spec (data : List UInt8) (bit level : Nat)
    {blk : BackEnd.BlockInput} {used : Nat}
    (h : BackEnd.parseBitstreamItem parseFrontEndBody data bit level =
      .ok (.block blk used)) :
    139 ≤ used ∧ bit + used ≤ 8 * data.length ∧
    Parallel.read48 data bit = some Parallel.BLOCK_MAGIC := by
  unfold BackEnd.parseBitstreamItem at h
  cases hm : BackEnd.readMagic48 data bit with
  | none => rw [hm] at h; cases h
  | some magic =>
    rw [hm] at h
    dsimp only at h
    by_cases hend : (magic == BackEnd.endMagic) = true
    · simp only [hend, ↓reduceIte] at h
      cases h32 : BackEnd.readU32BeBits data (bit + 48) with
      | none => rw [h32] at h; cases h
      | some _ => rw [h32] at h; cases h
    · simp only [hend, Bool.false_eq_true, ↓reduceIte] at h
      by_cases hblk : (magic == BackEnd.blockMagic) = true
      · simp only [hblk, ↓reduceIte] at h
        have hmagic_eq : magic = BackEnd.blockMagic := beq_iff_eq.mp hblk
        cases h1 : BackEnd.readU32BeBits data (bit + 48) with
        | none => rw [h1] at h; cases h
        | some crc =>
          rw [h1] at h
          cases h2 : BackEnd.readBitAt data (bit + 80) with
          | none => rw [h2] at h; cases h
          | some rand =>
            rw [h2] at h
            cases h3 : BackEnd.readU24BeBits data (bit + 81) with
            | none => rw [h3] at h; cases h
            | some origPtr =>
              rw [h3] at h
              dsimp only at h
              cases rand with
              | true => simp at h
              | false =>
                simp only [Bool.false_eq_true, ↓reduceIte] at h
                by_cases hop : origPtr > 10 + BackEnd.maxBlockLen level
                · simp only [hop, ↓reduceIte] at h; cases h
                · simp only [hop, ↓reduceIte] at h
                  cases hb : parseFrontEndBody data (bit + 105) level with
                  | overran _ => rw [hb] at h; cases h
                  | err _ _ => rw [hb] at h; cases h
                  | ok col b =>
                    rw [hb] at h
                    simp only [BackEnd.ItemParseOutcome.ok.injEq,
                      BackEnd.ParsedItem.block.injEq] at h
                    rcases h with ⟨_, rfl⟩
                    have ⟨hge, hfit⟩ := parseFrontEndBody_bounds data (bit + 105) level hb
                    refine ⟨by omega, by omega, ?_⟩
                    rw [parallel_read48_eq_backEnd_readMagic48, hm, hmagic_eq]
                    rfl
      · simp only [hblk, Bool.false_eq_true, ↓reduceIte] at h; cases h

/-- Concrete executable single-item parser + block decoder backing `concreteBlockOracle`.
Composed directly from `BackEnd.parseBitstreamItem parseFrontEndBody` and `decodeBlockExecutable`
(`FrontEnd` → `Routes.walkPlain` → `BackEnd.finishBlock`). -/
def concreteParseAndDecode (data : List UInt8) (bit level : Nat) :
    Except ErrorKind Parallel.StreamItem :=
  match BackEnd.parseBitstreamItem parseFrontEndBody data bit level with
  | .overran _ => .error .truncated
  | .err k _ => .error k
  | .ok (.endOfStream stored used) => .ok (.endStream stored (bit + used))
  | .ok (.block blk used) => .ok (.block (bit + used) blk.storedCrc (decodeBlockExecutable blk))

/-- **Concrete executable `Parallel.BlockOracle` instantiation** with all three contract
obligations (`strict_advance`, `endStream_implies_magic`, `block_implies_magic`) proved in
the Lean kernel from the concrete `FrontEnd` + `Routes` + `BackEnd` models. -/
def concreteBlockOracle : Parallel.BlockOracle where
  parseAndDecode := concreteParseAndDecode
  strict_advance := by
    intro data bit level item h
    unfold concreteParseAndDecode at h
    cases hp : BackEnd.parseBitstreamItem parseFrontEndBody data bit level with
    | overran _ => rw [hp] at h; cases h
    | err _ _ => rw [hp] at h; cases h
    | ok pitem =>
      rw [hp] at h
      cases pitem with
      | endOfStream stored used =>
        simp only [Except.ok.injEq] at h
        subst h
        have ⟨hu, hfit, _⟩ := parseBitstreamItem_eos_spec data bit level hp
        omega
      | block blk used =>
        simp only [Except.ok.injEq] at h
        subst h
        have ⟨hu, hfit, _⟩ := parseBitstreamItem_block_spec data bit level hp
        omega
  endStream_implies_magic := by
    intro data bit level stored endBit h
    unfold concreteParseAndDecode at h
    cases hp : BackEnd.parseBitstreamItem parseFrontEndBody data bit level with
    | overran _ => rw [hp] at h; cases h
    | err _ _ => rw [hp] at h; cases h
    | ok pitem =>
      rw [hp] at h
      cases pitem with
      | endOfStream st used =>
        exact (parseBitstreamItem_eos_spec data bit level hp).2.2
      | block _ _ => cases h
  block_implies_magic := by
    intro data bit level endBit crc dec h
    unfold concreteParseAndDecode at h
    cases hp : BackEnd.parseBitstreamItem parseFrontEndBody data bit level with
    | overran _ => rw [hp] at h; cases h
    | err _ _ => rw [hp] at h; cases h
    | ok pitem =>
      rw [hp] at h
      cases pitem with
      | endOfStream _ _ => cases h
      | block blk used =>
        exact (parseBitstreamItem_block_spec data bit level hp).2.2

/-! ## 2. Exact Equivalence of `BackEnd.Stream` and `Parallel.seqDecode` -/

/-- Computable top-level bzip2 stream decoder (`FrontEnd` + `Routes.walkPlain` + `BackEnd`). -/
def decodeStreamsExecutable (data : List UInt8) : Except DecodeError (List UInt8) :=
  BackEnd.decodeStreams (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable data

private theorem decodeStreamsAux_decodeBlk_congr
    (parseItem : List UInt8 → Nat → Nat → BackEnd.ItemParseOutcome)
    (d1 d2 : BackEnd.BlockInput → Except ErrorKind (List UInt8))
    (hd : ∀ blk, d1 blk = d2 blk)
    (data : List UInt8) (fuel : Nat) (state : BackEnd.ScannerState)
    (bit blocks streams : Nat) (acc : List UInt8) :
    BackEnd.decodeStreamsAux parseItem d1 data fuel state bit blocks streams acc =
    BackEnd.decodeStreamsAux parseItem d2 data fuel state bit blocks streams acc := by
  have hfun : d1 = d2 := funext hd
  subst hfun
  rfl

/-- Exact equivalence of computable `decodeStreamsExecutable` and mathematical
`BackEnd.decodeBzip2Streams parseFrontEndBody` on every byte stream. -/
theorem decodeStreamsExecutable_eq_decodeBzip2Streams (data : List UInt8) :
    decodeStreamsExecutable data = BackEnd.decodeBzip2Streams parseFrontEndBody data :=
  decodeStreamsAux_decodeBlk_congr (BackEnd.parseBitstreamItem parseFrontEndBody)
    decodeBlockExecutable BackEnd.decodeBlockFull decodeBlockExecutable_eq_decodeBlockFull
    data (8 * data.length + 2) (.header true) 0 0 0 []

private theorem concreteBlockOracle_parse :
    concreteBlockOracle.parseAndDecode = concreteParseAndDecode := rfl

/-- Core state-machine lockstep equivalence between `BackEnd.decodeStreamsAux` and
`Parallel.seqDecodeAux concreteBlockOracle` at every reachable cursor state. -/
theorem decodeStreamsAux_eq_seqDecodeAux (data : List UInt8) :
    ∀ rem bit first stream blocks streams fuel acc,
      8 * data.length - bit = rem →
      bit ≤ 8 * data.length →
      (stream = none → 8 ∣ bit) →
      rem + 2 ≤ fuel →
      BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
        data fuel
        (match stream with | none => .header first | some (lvl, comb) => .stream lvl comb)
        bit blocks streams acc =
      match Parallel.seqDecodeAux concreteBlockOracle data bit first stream blocks with
      | (blks, none) => .ok (acc ++ blks.flatten)
      | (_, some e) => .error e := by
  intro rem
  induction rem using Nat.strong_induction_on with
  | _ rem ih =>
    intro bit first stream blocks streams fuel acc hrem hbit halign hfuel
    cases fuel with
    | zero => omega
    | succ fuel' =>
      rw [Parallel.seqDecodeAux.eq_def]
      cases stream with
      | none =>
        have hdvd : 8 ∣ bit := halign rfl
        have hmul : 8 * (bit / 8) = bit := by omega
        unfold BackEnd.decodeStreamsAux BackEnd.parseStreamHeaderAt
        dsimp only
        by_cases heof : bit / 8 = data.length
        · have hdrop : data.drop (bit / 8) = [] := List.drop_eq_nil_iff.mpr (by omega)
          have hbeq : (bit / 8 == data.length) = true := beq_iff_eq.mpr heof
          rw [hdrop, hmul]
          simp only [hbeq, ↓reduceIte]
          cases first with
          | true => rfl
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte, List.flatten_nil, List.append_nil]
            cases fuel' with
            | zero => omega
            | succ fuel'' => rfl
        · have hlt : bit / 8 < data.length := by omega
          have hbeq : (bit / 8 == data.length) = false := beq_false_of_ne heof
          have hdrop_ne : data.drop (bit / 8) ≠ [] := by
            intro hnil
            have := List.drop_eq_nil_iff.mp hnil
            omega
          simp only [hbeq, Bool.false_eq_true, ↓reduceIte]
          cases hdrop : data.drop (bit / 8) with
          | nil => exact absurd hdrop hdrop_ne
          | cons b rest =>
            dsimp only
            have hhdr : BackEnd.parseHeaderLevel (b :: rest) = Parallel.parseStreamHeader data (bit / 8) := by
              rw [← hdrop]
              exact backEnd_parseHeaderLevel_eq_parallel_parseStreamHeader data (bit / 8)
            rw [hhdr, hmul]
            cases hsh : Parallel.parseStreamHeader data (bit / 8) with
            | none => rfl
            | some level =>
              have ⟨h4, _, _⟩ := Parallel.parseStreamHeader_some_bounds hsh
              have h32 : bit + 32 ≤ 8 * data.length := by omega
              simp only [h32, ↓reduceIte]
              have hlt_rem : 8 * data.length - (bit + 32) < rem := by omega
              exact ih (8 * data.length - (bit + 32)) hlt_rem (bit + 32) false
                (some (level, 0)) blocks streams fuel' acc rfl h32 (fun h => by cases h) (by omega)
      | some lc =>
        rcases lc with ⟨level, combined⟩
        unfold BackEnd.decodeStreamsAux
        dsimp only
        rw [concreteBlockOracle_parse]
        unfold concreteParseAndDecode
        cases hp : BackEnd.parseBitstreamItem parseFrontEndBody data bit level with
        | overran _ => rfl
        | err k _ => rfl
        | ok item =>
          cases item with
          | endOfStream stored used =>
            dsimp only
            have ⟨hused, hfit, _⟩ := parseBitstreamItem_eos_spec data bit level hp
            subst hused
            have hnotgt : ¬(bit + 80 > 8 * data.length) := by omega
            simp only [hnotgt, ↓reduceIte]
            by_cases hcrc : stored = combined
            · subst hcrc
              have hne_f : (stored != stored) = false := by simp
              have heq_t : (stored == stored) = true := by simp
              simp only [hne_f, Bool.false_eq_true, ↓reduceIte, heq_t]
              have hnext_ge : bit + 80 ≤ BackEnd.alignToByte (bit + 80) := BackEnd.alignToByte_ge _
              have hnext_le : BackEnd.alignToByte (bit + 80) ≤ 8 * data.length := by
                rw [backEnd_alignToByte_eq_parallel_alignByte]
                exact Parallel.alignByte_le_mul8 hfit
              have hnext_cond : bit < Parallel.alignByte (bit + 80) ∧
                  Parallel.alignByte (bit + 80) ≤ 8 * data.length := by
                rw [← backEnd_alignToByte_eq_parallel_alignByte]
                omega
              simp only [hnext_cond, and_self, ↓reduceIte]
              rw [← backEnd_alignToByte_eq_parallel_alignByte]
              have hlt_rem : 8 * data.length - BackEnd.alignToByte (bit + 80) < rem := by omega
              exact ih (8 * data.length - BackEnd.alignToByte (bit + 80)) hlt_rem
                (BackEnd.alignToByte (bit + 80)) false none blocks (streams + 1) fuel' acc
                rfl hnext_le (fun _ => BackEnd.alignToByte_dvd _) (by omega)
            · have hne_t : (stored != combined) = true := by simp [bne, beq_false_of_ne hcrc]
              have heq_f : (stored == combined) = false := beq_false_of_ne hcrc
              simp only [hne_t, ↓reduceIte, heq_f, Bool.false_eq_true]
          | block blk used =>
            dsimp only
            have ⟨hused, hfit, _⟩ := parseBitstreamItem_block_spec data bit level hp
            have hnotgt : ¬(bit + used > 8 * data.length) := by omega
            simp only [hnotgt, ↓reduceIte]
            cases hdec : decodeBlockExecutable blk with
            | error k => rfl
            | ok raw =>
              have hcond : bit < bit + used ∧ bit + used ≤ 8 * data.length := by omega
              simp only [hcond, and_self, ↓reduceIte]
              have hlt_rem : 8 * data.length - (bit + used) < rem := by omega
              have hrec := ih (8 * data.length - (bit + used)) hlt_rem
                (bit + used) false (some (level, BackEnd.combineStep combined blk.storedCrc))
                (blocks + 1) streams fuel' (acc ++ raw) rfl hfit (fun h => by cases h) (by omega)
              dsimp only at hrec
              rw [hrec, ← backEnd_combineStep_eq_parallel_combineStep]
              cases Parallel.seqDecodeAux concreteBlockOracle data (bit + used) false
                  (some (level, BackEnd.combineStep combined blk.storedCrc)) (blocks + 1) with
              | mk restBlks restErr =>
                cases restErr with
                | none => simp [List.append_assoc]
                | some e => rfl

/-- **Exact Stream Decoder Unification Theorem**:
for EVERY byte stream `data : List UInt8` (valid single stream, concatenated multi-stream,
empty, truncated, trailing data, bad magic, bad Huffman/MTF/RLE1, or CRC mismatch),
1. `BackEnd.decodeBzip2Streams parseFrontEndBody data`
2. computable `decodeStreamsExecutable data`
3. `Parallel.seqDecode concreteBlockOracle data`
produce the **exact same `Except DecodeError (List UInt8)`** (exact bytes on success, and
exact `ErrorKind`, 0-based `block` index, and starting `bit` offset on failure). -/
theorem backEnd_decodeStreams_eq_parallel_seqDecode (data : List UInt8) :
    BackEnd.decodeBzip2Streams parseFrontEndBody data =
      Parallel.seqDecode concreteBlockOracle data ∧
    decodeStreamsExecutable data =
      Parallel.seqDecode concreteBlockOracle data := by
  have hexec : decodeStreamsExecutable data = Parallel.seqDecode concreteBlockOracle data := by
    unfold decodeStreamsExecutable BackEnd.decodeStreams Parallel.seqDecode Parallel.seqDecodePrefix
    have h := decodeStreamsAux_eq_seqDecodeAux data (8 * data.length) 0 true none 0 0
      (8 * data.length + 2) [] (by omega) (by omega) (fun _ => ⟨0, rfl⟩) (by omega)
    dsimp only at h
    rw [h]
    cases Parallel.seqDecodeAux concreteBlockOracle data 0 true none 0 with
    | mk blks err =>
      cases err with
      | none => simp
      | some e => rfl
  exact ⟨(decodeStreamsExecutable_eq_decodeBzip2Streams data).symm.trans hexec, hexec⟩

/-! ## 3. Exact Bit-Consumption Specification (Bit `0` to `8 * data.length`) -/

/-- Exact bit-by-bit consumption relation for valid single- and concatenated-stream bzip2 inputs:
witnesses every 32-bit `BZh[1-9]` header, every block's exact `[bit, endBit)` span decoded
via `parseBitstreamItem parseFrontEndBody` + `BackEnd.decodeBlockFull`, every 80-bit verified
EOS marker + byte-alignment padding, and exact termination at `endBit = 8 * data.length`
with zero trailing bytes. -/
inductive ValidBzip2Trace (data : List UInt8) :
    Nat → Bool → Option (Nat × UInt32) → Nat → List UInt8 → Prop where
  | eof (bit : Nat)
      (halign : 8 ∣ bit) (hend : bit = 8 * data.length) :
      ValidBzip2Trace data bit false none bit []
  | header (bit level endBit : Nat) (first : Bool) (out : List UInt8)
      (halign : 8 ∣ bit)
      (hhdr : Parallel.parseStreamHeader data (bit / 8) = some level)
      (h32 : bit + 32 ≤ 8 * data.length)
      (hrest : ValidBzip2Trace data (bit + 32) false (some (level, 0)) endBit out) :
      ValidBzip2Trace data bit first none endBit out
  | eos (bit level endBit : Nat) (combined : UInt32) (out : List UInt8)
      (heos : BackEnd.parseBitstreamItem parseFrontEndBody data bit level =
        .ok (.endOfStream combined 80))
      (hfit : bit + 80 ≤ 8 * data.length)
      (hrest : ValidBzip2Trace data (BackEnd.alignToByte (bit + 80)) false none endBit out) :
      ValidBzip2Trace data bit false (some (level, combined)) endBit out
  | block (bit level used endBit : Nat) (combined : UInt32)
      (blk : BackEnd.BlockInput) (raw rest : List UInt8)
      (hblk : BackEnd.parseBitstreamItem parseFrontEndBody data bit level = .ok (.block blk used))
      (hfit : bit + used ≤ 8 * data.length)
      (hdec : BackEnd.decodeBlockFull blk = .ok raw)
      (hrest : ValidBzip2Trace data (bit + used) false
        (some (level, BackEnd.combineStep combined blk.storedCrc)) endBit rest) :
      ValidBzip2Trace data bit false (some (level, combined)) endBit (raw ++ rest)

private theorem seqDecodeAux_ok_iff_validTrace (data : List UInt8) :
    ∀ rem bit first stream blockIdx out,
      8 * data.length - bit = rem →
      bit ≤ 8 * data.length →
      (stream = none → 8 ∣ bit) →
      (stream.isSome → first = false) →
      ((∃ blks, Parallel.seqDecodeAux concreteBlockOracle data bit first stream blockIdx = (blks, none) ∧
          blks.flatten = out) ↔
        ValidBzip2Trace data bit first stream (8 * data.length) out) := by
  intro rem
  induction rem using Nat.strong_induction_on with
  | _ rem ih =>
    intro bit first stream blockIdx out hrem hbit halign hfirst
    constructor
    · rintro ⟨blks, hseq, rfl⟩
      rw [Parallel.seqDecodeAux.eq_def] at hseq
      cases stream with
      | none =>
        have hdvd := halign rfl
        dsimp only at hseq
        by_cases heof : bit / 8 = data.length
        · have hbeq : (bit / 8 == data.length) = true := beq_iff_eq.mpr heof
          simp only [hbeq, ↓reduceIte] at hseq
          cases first with
          | true => simp at hseq
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte, Prod.mk.injEq] at hseq
            rcases hseq with ⟨rfl, _⟩
            have hbit_eq : bit = 8 * data.length := by omega
            simpa [hbit_eq] using ValidBzip2Trace.eof (data := data) (8 * data.length)
              (hbit_eq ▸ hdvd) rfl
        · have hbeq : (bit / 8 == data.length) = false := beq_false_of_ne heof
          simp only [hbeq, Bool.false_eq_true, ↓reduceIte] at hseq
          cases hsh : Parallel.parseStreamHeader data (bit / 8) with
          | none => rw [hsh] at hseq; simp at hseq
          | some level =>
            rw [hsh] at hseq
            have ⟨h4, _, _⟩ := Parallel.parseStreamHeader_some_bounds hsh
            have h32 : bit + 32 ≤ 8 * data.length := by omega
            simp only [h32, ↓reduceIte] at hseq
            have htr := (ih (8 * data.length - (bit + 32)) (by omega) (bit + 32) false
              (some (level, 0)) blockIdx blks.flatten rfl h32 (fun h => by cases h) (fun _ => rfl)).mp
              ⟨blks, hseq, rfl⟩
            exact .header bit level (8 * data.length) first blks.flatten hdvd hsh h32 htr
      | some lc =>
        rcases lc with ⟨level, combined⟩
        have hf : first = false := hfirst rfl
        subst hf
        dsimp only at hseq
        rw [concreteBlockOracle_parse] at hseq
        unfold concreteParseAndDecode at hseq
        cases hp : BackEnd.parseBitstreamItem parseFrontEndBody data bit level with
        | overran _ => rw [hp] at hseq; simp at hseq
        | err _ _ => rw [hp] at hseq; simp at hseq
        | ok item =>
          rw [hp] at hseq
          cases item with
          | endOfStream stored used =>
            dsimp only at hseq
            have ⟨hused, hfit, _⟩ := parseBitstreamItem_eos_spec data bit level hp
            subst hused
            by_cases hcrc : stored = combined
            · subst hcrc
              simp only [beq_self_eq_true, ↓reduceIte] at hseq
              have hnext_ge : bit + 80 ≤ BackEnd.alignToByte (bit + 80) := BackEnd.alignToByte_ge _
              have hnext_le : BackEnd.alignToByte (bit + 80) ≤ 8 * data.length := by
                rw [backEnd_alignToByte_eq_parallel_alignByte]
                exact Parallel.alignByte_le_mul8 hfit
              have hcond : bit < Parallel.alignByte (bit + 80) ∧
                  Parallel.alignByte (bit + 80) ≤ 8 * data.length := by
                rw [← backEnd_alignToByte_eq_parallel_alignByte]; omega
              simp only [hcond, and_self, ↓reduceIte] at hseq
              rw [← backEnd_alignToByte_eq_parallel_alignByte] at hseq
              have htr := (ih (8 * data.length - BackEnd.alignToByte (bit + 80)) (by omega)
                (BackEnd.alignToByte (bit + 80)) false none blockIdx blks.flatten rfl hnext_le
                (fun _ => BackEnd.alignToByte_dvd _) (fun h => by cases h)).mp ⟨blks, hseq, rfl⟩
              exact .eos bit level (8 * data.length) stored blks.flatten hp hfit htr
            · have heq_f : (stored == combined) = false := beq_false_of_ne hcrc
              simp only [heq_f, Bool.false_eq_true, ↓reduceIte] at hseq
              cases hseq
          | block blk used =>
            dsimp only at hseq
            have ⟨hused, hfit, _⟩ := parseBitstreamItem_block_spec data bit level hp
            cases hdec : decodeBlockExecutable blk with
            | error _ => rw [hdec] at hseq; simp at hseq
            | ok raw =>
              rw [hdec] at hseq
              have hcond : bit < bit + used ∧ bit + used ≤ 8 * data.length := by omega
              simp only [hcond, and_self, ↓reduceIte] at hseq
              cases htail : Parallel.seqDecodeAux concreteBlockOracle data (bit + used) false
                  (some (level, Parallel.combineStep combined blk.storedCrc)) (blockIdx + 1) with
              | mk restBlks restErr =>
                rw [htail] at hseq
                simp only [Prod.mk.injEq] at hseq
                rcases hseq with ⟨rfl, rfl⟩
                have htr := (ih (8 * data.length - (bit + used)) (by omega)
                  (bit + used) false (some (level, BackEnd.combineStep combined blk.storedCrc))
                  (blockIdx + 1) restBlks.flatten rfl hfit (fun h => by cases h) (fun _ => rfl)).mp
                  ⟨restBlks, htail, rfl⟩
                have hdecFull : BackEnd.decodeBlockFull blk = .ok raw :=
                  (decodeBlockExecutable_eq_decodeBlockFull blk).symm.trans hdec
                simpa [List.flatten_cons] using
                  ValidBzip2Trace.block bit level used (8 * data.length) combined blk raw
                    restBlks.flatten hp hfit hdecFull htr
    · intro htr
      cases htr with
      | eof _ hdvd hend =>
        refine ⟨[], ?_, rfl⟩
        rw [Parallel.seqDecodeAux.eq_def]
        simp
      | header _ level _ _ _ hdvd hsh h32 hrest =>
        obtain ⟨blks, hseq, hflat⟩ := (ih (8 * data.length - (bit + 32)) (by omega) (bit + 32) false
          (some (level, 0)) blockIdx out rfl h32 (fun h => by cases h) (fun _ => rfl)).mpr hrest
        refine ⟨blks, ?_, hflat⟩
        rw [Parallel.seqDecodeAux.eq_def]
        have ⟨h4, _, _⟩ := Parallel.parseStreamHeader_some_bounds hsh
        have hne : (bit / 8 == data.length) = false := beq_false_of_ne (by omega)
        simp only [hne, Bool.false_eq_true, ↓reduceIte, hsh, h32, ↓reduceIte]
        exact hseq
      | eos _ level _ combined _ heos hfit hrest =>
        have hnext_ge : bit + 80 ≤ BackEnd.alignToByte (bit + 80) := BackEnd.alignToByte_ge _
        have hnext_le : BackEnd.alignToByte (bit + 80) ≤ 8 * data.length := by
          rw [backEnd_alignToByte_eq_parallel_alignByte]
          exact Parallel.alignByte_le_mul8 hfit
        obtain ⟨blks, hseq, hflat⟩ := (ih (8 * data.length - BackEnd.alignToByte (bit + 80)) (by omega)
          (BackEnd.alignToByte (bit + 80)) false none blockIdx out rfl hnext_le
          (fun _ => BackEnd.alignToByte_dvd _) (fun h => by cases h)).mpr hrest
        refine ⟨blks, ?_, hflat⟩
        rw [Parallel.seqDecodeAux.eq_def]
        dsimp only
        rw [concreteBlockOracle_parse]
        unfold concreteParseAndDecode
        rw [heos]
        have hcond : bit < Parallel.alignByte (bit + 80) ∧
            Parallel.alignByte (bit + 80) ≤ 8 * data.length := by
          rw [← backEnd_alignToByte_eq_parallel_alignByte]; omega
        simp only [beq_self_eq_true, ↓reduceIte, hcond, and_self]
        rw [← backEnd_alignToByte_eq_parallel_alignByte]
        exact hseq
      | block _ level used _ combined blk raw rest hblk hfit hdecFull hrest =>
        have ⟨hused, _, _⟩ := parseBitstreamItem_block_spec data bit level hblk
        obtain ⟨restBlks, hseq, hflat⟩ := (ih (8 * data.length - (bit + used)) (by omega)
          (bit + used) false (some (level, BackEnd.combineStep combined blk.storedCrc))
          (blockIdx + 1) rest rfl hfit (fun h => by cases h) (fun _ => rfl)).mpr hrest
        refine ⟨raw :: restBlks, ?_, by simp [List.flatten_cons, hflat]⟩
        rw [Parallel.seqDecodeAux.eq_def]
        dsimp only
        rw [concreteBlockOracle_parse]
        unfold concreteParseAndDecode
        rw [hblk]
        dsimp only
        have hdecExec : decodeBlockExecutable blk = .ok raw :=
          (decodeBlockExecutable_eq_decodeBlockFull blk).trans hdecFull
        rw [hdecExec]
        have hcond : bit < bit + used ∧ bit + used ≤ 8 * data.length := by omega
        simp only [hcond, and_self, ↓reduceIte]
        rw [← backEnd_combineStep_eq_parallel_combineStep, hseq]

/-- **Exact Consumption Equivalence Theorem**:
`BackEnd.decodeBzip2Streams parseFrontEndBody data = .ok out` IF AND ONLY IF there exists
a complete `ValidBzip2Trace` consuming every bit from `0` to `8 * data.length` with verified
stream headers, exact block spans, verified BWT+RLE1+CRC block outputs, verified EOS CRCs,
and zero unconsumed trailing bytes. -/
theorem decodeBzip2Streams_ok_iff_exact_consumption (data out : List UInt8) :
    BackEnd.decodeBzip2Streams parseFrontEndBody data = .ok out ↔
      ValidBzip2Trace data 0 true none (8 * data.length) out := by
  rw [(backEnd_decodeStreams_eq_parallel_seqDecode data).1]
  unfold Parallel.seqDecode Parallel.seqDecodePrefix
  rw [← seqDecodeAux_ok_iff_validTrace data (8 * data.length) 0 true none 0 out
    (by omega) (by omega) (fun _ => ⟨0, rfl⟩) (fun h => by cases h)]
  cases h : Parallel.seqDecodeAux concreteBlockOracle data 0 true none 0 with
  | mk blks err =>
    cases err with
    | none =>
      simp only [Except.ok.injEq, Prod.mk.injEq, and_true, exists_eq_left']
    | some e =>
      simp

/-! ## 3b. Non-Vacuous Trace-Specific Speculative Completeness (`PoolCoversValidTrace`) -/

/-- A speculative pool `pool` covers a valid bzip2 trace of `data` when every true block step
`(bit, level, used, blk, raw)` along that trace is present in `pool.cands` and matched by
`pool.results bit = some ⟨bit + used, level, raw, blk.storedCrc⟩`.
Unlike the over-quantified `Parallel.SpecPool.IsCompleteFor` (which quantifies universally over
all `level : Nat` simultaneously, even though `concreteBlockOracle` accepts a valid block at both
`level` and `level + 1`), `PoolCoversValidTrace` only requires matching the actual stream
`(bit, level)` pairs along the trace and is genuinely inhabited by real `bz2.compress` pools. -/
inductive PoolCoversValidTrace (data : List UInt8)
    (pool : Parallel.SpecPool concreteBlockOracle data) :
    Nat → Bool → Option (Nat × UInt32) → Nat → List UInt8 → Prop where
  | eof (bit : Nat)
      (halign : 8 ∣ bit) (hend : bit = 8 * data.length) :
      PoolCoversValidTrace data pool bit false none bit []
  | header (bit level endBit : Nat) (first : Bool) (out : List UInt8)
      (halign : 8 ∣ bit)
      (hhdr : Parallel.parseStreamHeader data (bit / 8) = some level)
      (h32 : bit + 32 ≤ 8 * data.length)
      (hrest : PoolCoversValidTrace data pool (bit + 32) false (some (level, 0)) endBit out) :
      PoolCoversValidTrace data pool bit first none endBit out
  | eos (bit level endBit : Nat) (combined : UInt32) (out : List UInt8)
      (heos : BackEnd.parseBitstreamItem parseFrontEndBody data bit level =
        .ok (.endOfStream combined 80))
      (hfit : bit + 80 ≤ 8 * data.length)
      (hrest : PoolCoversValidTrace data pool (BackEnd.alignToByte (bit + 80)) false none endBit out) :
      PoolCoversValidTrace data pool bit false (some (level, combined)) endBit out
  | block (bit level used endBit : Nat) (combined : UInt32)
      (blk : BackEnd.BlockInput) (raw rest : List UInt8)
      (hblk : BackEnd.parseBitstreamItem parseFrontEndBody data bit level = .ok (.block blk used))
      (hfit : bit + used ≤ 8 * data.length)
      (hdec : BackEnd.decodeBlockFull blk = .ok raw)
      (hmem : bit ∈ pool.cands)
      (hres : pool.results bit = some ⟨bit + used, level, raw, blk.storedCrc⟩)
      (hrest : PoolCoversValidTrace data pool (bit + used) false
        (some (level, BackEnd.combineStep combined blk.storedCrc)) endBit rest) :
      PoolCoversValidTrace data pool bit false (some (level, combined)) endBit (raw ++ rest)

/-- Every covered trace forgets directly to a `ValidBzip2Trace`. -/
theorem PoolCoversValidTrace.toValidTrace {data : List UInt8}
    {pool : Parallel.SpecPool concreteBlockOracle data}
    {bit first state endBit out}
    (h : PoolCoversValidTrace data pool bit first state endBit out) :
    ValidBzip2Trace data bit first state endBit out := by
  induction h with
  | eof bit halign hend => exact .eof bit halign hend
  | header bit level endBit first out halign hhdr h32 _ ih =>
    exact .header bit level endBit first out halign hhdr h32 ih
  | eos bit level endBit combined out heos hfit _ ih =>
    exact .eos bit level endBit combined out heos hfit ih
  | block bit level used endBit combined blk raw rest hblk hfit hdec _ _ _ ih =>
    exact .block bit level used endBit combined blk raw rest hblk hfit hdec ih

private theorem walkChainAux_accepted_of_poolCoversValidTrace {data : List UInt8}
    (pool : Parallel.SpecPool concreteBlockOracle data)
    {bit first state endBit out}
    (hcov : PoolCoversValidTrace data pool bit first state endBit out)
    (hendBit : endBit = 8 * data.length) :
    ∃ blocks, Parallel.walkChainAux concreteBlockOracle data pool bit first state = .accepted blocks ∧
      blocks.flatten = out := by
  induction hcov with
  | eof bit halign hend =>
    refine ⟨[], ?_, rfl⟩
    rw [Parallel.walkChainAux.eq_def]
    have heof : bit / 8 = data.length := by omega
    simp [beq_iff_eq.mpr heof]
  | header bit level _ first out halign hhdr h32 _ ih =>
    obtain ⟨blocks, hwalk, hflat⟩ := ih hendBit
    refine ⟨blocks, ?_, hflat⟩
    rw [Parallel.walkChainAux.eq_def]
    have ⟨h4, _, _⟩ := Parallel.parseStreamHeader_some_bounds hhdr
    have hne : (bit / 8 == data.length) = false := beq_false_of_ne (by omega)
    simp only [hne, Bool.false_and, Bool.false_eq_true, ↓reduceIte, hhdr, h32]
    exact hwalk
  | eos bit level _ combined out heos hfit _ ih =>
    obtain ⟨blocks, hwalk, hflat⟩ := ih hendBit
    refine ⟨blocks, ?_, hflat⟩
    have ⟨_, _, hmag⟩ := parseBitstreamItem_eos_spec data bit level heos
    have hnext_ge : bit + 80 ≤ BackEnd.alignToByte (bit + 80) := BackEnd.alignToByte_ge _
    have hnext_le : BackEnd.alignToByte (bit + 80) ≤ 8 * data.length := by
      rw [backEnd_alignToByte_eq_parallel_alignByte]
      exact Parallel.alignByte_le_mul8 hfit
    have hcond : bit < Parallel.alignByte (bit + 80) ∧
        Parallel.alignByte (bit + 80) ≤ 8 * data.length := by
      rw [← backEnd_alignToByte_eq_parallel_alignByte]; omega
    have ho : concreteBlockOracle.parseAndDecode data bit level =
        .ok (.endStream combined (bit + 80)) := by
      rw [concreteBlockOracle_parse]
      unfold concreteParseAndDecode
      rw [heos]
    rw [Parallel.walkChainAux.eq_def]
    simp only [hmag, beq_self_eq_true, ↓reduceIte, ho, hcond, and_self]
    rw [← backEnd_alignToByte_eq_parallel_alignByte]
    exact hwalk
  | block bit level used _ combined blk raw rest hblk hfit hdec hmem hres _ ih =>
    obtain ⟨restBlks, hwalk, hflat⟩ := ih hendBit
    refine ⟨raw :: restBlks, ?_, by simp [List.flatten_cons, hflat]⟩
    have ⟨hused, _, hmag⟩ := parseBitstreamItem_block_spec data bit level hblk
    have hne : (Parallel.BLOCK_MAGIC == Parallel.END_MAGIC) = false := by decide
    have hcond : bit < bit + used ∧ bit + used ≤ 8 * data.length := by omega
    rw [Parallel.walkChainAux.eq_def]
    simp only [hmag, hne, Bool.false_eq_true, ↓reduceIte, hmem, hres, beq_self_eq_true,
      hcond, and_self]
    rw [← backEnd_combineStep_eq_parallel_combineStep, hwalk]

/-- **Non-Vacuous Zero-Fallback Speculative Acceptance Theorem**:
whenever `pool` covers a valid trace of `data` producing `out` (regardless of any injected
false-positive magic candidates in `pool.cands`), `Parallel.walkChain` accepts directly with zero
fallback and flattens to `out`. -/
theorem walkChain_accepted_of_poolCoversValidTrace {data out : List UInt8}
    (pool : Parallel.SpecPool concreteBlockOracle data)
    (hcov : PoolCoversValidTrace data pool 0 true none (8 * data.length) out) :
    ∃ blocks, Parallel.walkChain concreteBlockOracle data pool = .accepted blocks ∧
      blocks.flatten = out :=
  walkChainAux_accepted_of_poolCoversValidTrace pool hcov rfl

/-! ## 4. Master Bitstream-to-Verified-Output Theorem Across Every Shipped Entry Point -/

/-- Canonical top-level mathematical specification of `mibz2`: full bzip2 bitstream decoding
from raw bytes `data : List UInt8` to verified output bytes or exact located `DecodeError`. -/
noncomputable def mibz2Spec (data : List UInt8) : Except DecodeError (List UInt8) :=
  BackEnd.decodeBzip2Streams parseFrontEndBody data

/-- **Master End-to-End Bitstream-to-Verified-Output Theorem (`mibz2_end_to_end_spec`)**:
For EVERY input byte slice `data : List UInt8` (valid single stream, concatenated multi-stream,
empty stream, embedded false-positive block magics, or arbitrary malformed/truncated/corrupt
bytes), EVERY shipped entry point of `mibz2` agrees identically with `mibz2Spec data`:

1. **Sequential `decode` (`src/lib.rs::decode`)**:
   both computable `decodeStreamsExecutable data` and `Parallel.seqDecode concreteBlockOracle data`
   equal `mibz2Spec data`.
2. **Exact bit consumption (`0 .. 8 * data.length`)**:
   `mibz2Spec data = .ok out ↔ ValidBzip2Trace data 0 true none (8 * data.length) out`.
3. **`decode_parallel` / `decode_parallel_direct` (`src/lib.rs`, `src/placed/contiguous.rs`)**:
   `Parallel.contiguousRecover concreteBlockOracle data attempt = mibz2Spec data` for any
   deferred exact-length placement attempt in any worker completion permutation.
4. **`decode_parallel_shaped` (`src/lib.rs`, `ReadyRing` + `whole::assemble`)**:
   draining any out-of-order permutation `sched` of stream-matching `outcomes` through `ReadyRing`
   and assembling via `wholeAssemble` equals `mibz2Spec data`.
5. **`decode_pooled` & `par_fused` (`src/pooled.rs`, `src/pooled/par_fused.rs`)**:
   - whole-output `pooledRecover` equals `mibz2Spec data`;
   - streaming `streamFallback` equals `((seqDecodePrefix ...).1.flatten, (seqDecodePrefix ...).2)`;
   - whenever `pool` covers a valid trace of `data` (`PoolCoversValidTrace`, even with
     arbitrary false-positive `BLOCK_MAGIC`s inside payloads), `walkChain` accepts directly with
     zero fallback and exact flattened output `out`.
6. **`BzReader::parallel_in_memory` & `BzReader::seq` (`src/read.rs`)**:
   under ANY caller read-size schedule `caps` that drains to completion, `runReadSchedule`
   emits exact bytes `(seqDecodePrefix concreteBlockOracle data).1.flatten` and exact terminal
   error `(seqDecodePrefix concreteBlockOracle data).2`.
7. **`decode_blocks` / `scan` (`src/lib.rs::decode_blocks`, `combine`)**:
   single-span `Parallel.decodeBlocksRange concreteBlockOracle` matches `concreteBlockOracle`
   directly and `Parallel.combineCrcs` composes associatively across concatenated spans. -/
theorem mibz2_end_to_end_spec (data : List UInt8)
    -- `decode_parallel_direct` parameters
    (workers maxBlocks : Nat)
    (plans : List (Option Parallel.BlockPlan)) (blks : List (List UInt8))
    (ws : List (Nat × List UInt8)) (buf : List UInt8)
    (attempt : Option (List UInt8))
    (hattempt : ∀ out, attempt = some out →
      ∃ bits,
        Parallel.boundedCandidates data workers maxBlocks = some bits ∧
        ∃ (hlp : plans.length = bits.length) (hlb : blks.length = bits.length),
          (∀ i (hi : i < bits.length), ∀ p, plans[i]'(by omega) = some p →
            concreteBlockOracle.parseAndDecode data (bits[i]'hi) p.level =
              .ok (.block p.endBit p.crc (.ok (blks[i]'(by omega))))) ∧
          Parallel.contiguousValid concreteBlockOracle data bits plans = true ∧
          ws.Perm (Parallel.prefixWrites blks) ∧
          blks.flatten.length ≤ buf.length ∧
          out = (Parallel.applyWrites buf ws).take blks.flatten.length)
    -- `decode_parallel_shaped` parameters (coupled to `data`'s stream prefix)
    (slots piece first : Nat)
    (outcomes : List Parallel.BlockRes) (sched : List (Nat × Parallel.BlockRes))
    (hperm : sched.Perm (Parallel.indexedOutcomes outcomes))
    (houtcomes : Parallel.seqOutcomes outcomes = Parallel.seqDecodePrefix concreteBlockOracle data)
    -- `decode_pooled` / `par_fused` / `BzReader::parallel_in_memory` parameters
    (pool : Parallel.SpecPool concreteBlockOracle data)
    (caps : List Nat)
    (hdone :
      let sf := Parallel.streamFallback concreteBlockOracle data pool
      let res := Parallel.runReadSchedule (Parallel.ReaderState.ofStream [sf.1] sf.2) caps
      res.2.1.isSome = true ∨ (res.2.2.remBytes = [] ∧ sf.2 = none)) :
    -- (1) Sequential executable & Parallel reference agree with mathematical spec
    (decodeStreamsExecutable data = mibz2Spec data ∧
     Parallel.seqDecode concreteBlockOracle data = mibz2Spec data) ∧
    -- (2) Exact bit-for-bit consumption from bit 0 to 8 * data.length
    (∀ out, mibz2Spec data = .ok out ↔ ValidBzip2Trace data 0 true none (8 * data.length) out) ∧
    -- (3) `decode_parallel` / `decode_parallel_direct`
    (Parallel.contiguousRecover concreteBlockOracle data attempt = mibz2Spec data) ∧
    -- (4) `decode_parallel_shaped` (`ReadyRing` + `whole::assemble`) coupled directly to `mibz2Spec data`
    (let drained := Parallel.drainReady (Parallel.insertAll (Parallel.ReadyRing.empty slots) sched) 0 outcomes.length
     (match drained.2 with
      | none => (Except.ok (Parallel.wholeAssemble piece first ⟨[], drained.1⟩ []) : Except DecodeError (List UInt8))
      | some e => Except.error e) = mibz2Spec data) ∧
    -- (5) `decode_pooled` / `par_fused` + non-vacuous zero-fallback speculative acceptance
    (Parallel.pooledRecover concreteBlockOracle data pool = mibz2Spec data ∧
     Parallel.streamFallback concreteBlockOracle data pool =
       ((Parallel.seqDecodePrefix concreteBlockOracle data).1.flatten,
        (Parallel.seqDecodePrefix concreteBlockOracle data).2) ∧
     (∀ out, PoolCoversValidTrace data pool 0 true none (8 * data.length) out →
       ∃ blocks, Parallel.walkChain concreteBlockOracle data pool = .accepted blocks ∧
         blocks.flatten = out)) ∧
    -- (6) `BzReader::parallel_in_memory` / `BzReader::seq` under arbitrary read schedule
    (let sf := Parallel.streamFallback concreteBlockOracle data pool
     let res := Parallel.runReadSchedule (Parallel.ReaderState.ofStream [sf.1] sf.2) caps
     res.1 = (Parallel.seqDecodePrefix concreteBlockOracle data).1.flatten ∧
     res.2.1 = (Parallel.seqDecodePrefix concreteBlockOracle data).2) ∧
    -- (7) `decode_blocks` / `scan` single-span decoding and associative combined-CRC folding
    ((∀ sp : Parallel.BlockSpan, ∀ bytes : List UInt8,
       concreteBlockOracle.parseAndDecode data sp.startBit sp.level =
         .ok (.block sp.endBit sp.crc (.ok bytes)) →
       Parallel.decodeBlocksRange concreteBlockOracle data sp.startBit sp.endBit sp.level =
         .ok ([bytes], [sp.crc])) ∧
     (∀ c₁ c₂ : List UInt32,
       Parallel.combineCrcs (c₁ ++ c₂) = c₂.foldl Parallel.combineStep (Parallel.combineCrcs c₁))) := by
  have ⟨hseq, hexec⟩ := backEnd_decodeStreams_eq_parallel_seqDecode data
  have hdirect := Parallel.decode_parallel_direct_eq_sequential concreteBlockOracle data
    workers maxBlocks plans blks ws buf attempt hattempt
  have hshaped := Parallel.decode_parallel_shaped_eq_sequential slots piece first outcomes sched hperm
  have hshaped_spec :
      (let drained := Parallel.drainReady (Parallel.insertAll (Parallel.ReadyRing.empty slots) sched) 0 outcomes.length
       match drained.2 with
       | none => (Except.ok (Parallel.wholeAssemble piece first ⟨[], drained.1⟩ []) : Except DecodeError (List UInt8))
       | some e => Except.error e) = mibz2Spec data := by
    refine hshaped.trans ?_
    dsimp only
    rw [houtcomes]
    exact hseq.symm
  have ⟨hpool1, hpool2, _⟩ := Parallel.decode_pooled_and_par_fused_eq_sequential
    concreteBlockOracle data pool
  have hreader := Parallel.bzreader_parallel_in_memory_eq_sequential concreteBlockOracle data pool
    caps hdone
  refine ⟨⟨hexec.trans hseq.symm, hseq.symm⟩,
    fun out => decodeBzip2Streams_ok_iff_exact_consumption data out,
    hdirect.trans hseq.symm,
    hshaped_spec,
    ⟨hpool1.trans hseq.symm, hpool2, fun _ hcov => walkChain_accepted_of_poolCoversValidTrace pool hcov⟩,
    hreader,
    ⟨fun sp bytes hdec => Parallel.decodeBlocksRange_single_span concreteBlockOracle data sp bytes hdec,
     fun c₁ c₂ => Parallel.combineCrcs_append_fold c₁ c₂⟩⟩

/-! ## 5. Malformed-Input Semantics and Range-Combine Corollaries -/

/-- **Unified Malformed-Input Semantics Theorem (`mibz2_malformed_input_spec`)**:
explicitly characterizes the shipped malformed-input behavior of `mibz2Spec` (and equivalently
`decodeStreamsExecutable`, `Parallel.seqDecode concreteBlockOracle`, `pooledRecover`, and
`contiguousRecover`):
1. Empty input → `ErrorKind.empty` at bit 0.
2. Non-empty input without `BZh[1-9]` header → `ErrorKind.notBz2` at bit 0.
3. Valid empty bzip2 stream (`BZh[1-9] + END_MAGIC + 0x00000000`) → `.ok []`.
4. Overrun-to-`truncated` precedence at any stream cursor.
5. Stream-CRC mismatch at EOS → `ErrorKind.streamCrc stored combined`.
6. Trailing non-`BZh[1-9]` bytes after a completed stream → `ErrorKind.trailingData`.
7. `decode_blocks` range splitting preserves concatenated bytes & associative combined CRC,
   and rejects blocks overshooting `endBit` with `ErrorKind.rangeOvershoot`. -/
theorem mibz2_malformed_input_spec :
    (mibz2Spec [] = .error { kind := .empty, block := none, bit := some 0 }) ∧
    (∀ data : List UInt8, data ≠ [] → BackEnd.parseHeaderLevel data = none →
      mibz2Spec data = .error { kind := .notBz2, block := none, bit := some 0 }) ∧
    (∀ lvl, 1 ≤ lvl → lvl ≤ 9 → mibz2Spec (BackEnd.emptyBzip2Stream lvl) = .ok []) ∧
    (∀ data fuel level combined bit blocks streams acc used,
      BackEnd.parseBitstreamItem parseFrontEndBody data bit level = .overran used →
      BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
        data (fuel + 1) (.stream level combined) bit blocks streams acc =
        .error { kind := .truncated, block := some blocks, bit := some bit }) ∧
    (∀ data fuel level combined stored bit blocks streams used acc,
      BackEnd.parseBitstreamItem parseFrontEndBody data bit level = .ok (.endOfStream stored used) →
      bit + used ≤ 8 * data.length → stored ≠ combined →
      BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
        data (fuel + 1) (.stream level combined) bit blocks streams acc =
        .error { kind := .streamCrc stored combined, block := some blocks, bit := some bit }) ∧
    (∀ data fuel byteOff blocks streams acc,
      data.drop byteOff ≠ [] → BackEnd.parseHeaderLevel (data.drop byteOff) = none →
      BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
        data (fuel + 1) (.header false) (8 * byteOff) blocks streams acc =
        .error { kind := .trailingData, block := none, bit := some (8 * byteOff) }) ∧
    (∀ (rangeEndBit : Nat) (lhs rhs : List BackEnd.PositionedBlock)
        (lhsOut rhsOut : BackEnd.RangeOutput),
      BackEnd.decodeBlockRange decodeBlockExecutable rangeEndBit lhs = .ok lhsOut →
      BackEnd.decodeBlockRange decodeBlockExecutable rangeEndBit rhs = .ok rhsOut →
      BackEnd.decodeBlockRange decodeBlockExecutable rangeEndBit (lhs ++ rhs) =
        .ok (BackEnd.combineRangeOutputs lhsOut rhsOut)) ∧
    (∀ (rangeEndBit : Nat) (pb : BackEnd.PositionedBlock) (rest : List BackEnd.PositionedBlock),
      pb.endBit > rangeEndBit →
      BackEnd.decodeBlockRange decodeBlockExecutable rangeEndBit (pb :: rest) =
        .error .rangeOvershoot) := by
  refine ⟨
    BackEnd.decodeStreams_empty (BackEnd.parseBitstreamItem parseFrontEndBody) BackEnd.decodeBlockFull,
    fun data hne hbad =>
      BackEnd.decodeStreams_notBz2 (BackEnd.parseBitstreamItem parseFrontEndBody) BackEnd.decodeBlockFull data hne hbad,
    fun lvl h1 h9 =>
      BackEnd.decodeStreams_emptyBzip2Stream parseFrontEndBody BackEnd.decodeBlockFull lvl h1 h9,
    fun data fuel level combined bit blocks streams acc used hov =>
      BackEnd.decodeStreamsAux_overran_truncated _ _ data fuel level combined bit blocks streams acc used hov,
    fun data fuel level combined stored bit blocks streams used acc hitem hfit hne =>
      BackEnd.decodeStreamsAux_streamCrc_mismatch _ _ data fuel level combined stored bit blocks streams used acc hitem hfit hne,
    fun data fuel byteOff blocks streams acc hne hbad =>
      BackEnd.decodeStreamsAux_trailingData _ _ data fuel byteOff blocks streams acc hne hbad,
    fun rangeEndBit lhs rhs lhsOut rhsOut hl hr =>
      BackEnd.decodeBlockRange_append decodeBlockExecutable rangeEndBit lhs rhs lhsOut rhsOut hl hr,
    fun rangeEndBit pb rest hov =>
      BackEnd.decodeBlockRange_overshoot decodeBlockExecutable rangeEndBit pb rest hov
  ⟩

/-- **Single-Block End-to-End Roundtrip Corollary**:
for any non-empty raw byte block `raw` fitting in `10 + maxBlockLen level`, encoding via
`rle1Encode` → `bwtLast` / `bwtOrigPtr` → `crc32Bitwise` and decoding through ANY shipped
route (`decodeBlockExecutable`, `Routes.ShippedRoute`, `CellsLanes.ShippedEngine`,
`Parallel.openInvertBWT`, or any `BackEnd.finishBlock*` variant) recovers `.ok raw` verbatim. -/
theorem mibz2_single_block_roundtrip_spec (level : Nat) (raw : List UInt8) (hne : raw ≠ [])
    (hfit : (BackEnd.rle1Encode raw).length ≤ 10 + BackEnd.maxBlockLen level)
    (route : Routes.ShippedRoute
      (BackEnd.encodeBlockForBwt level raw hne).bwtColumn
      (BackEnd.encodeBlockForBwt level raw hne).origPtr)
    (engine : CellsLanes.ShippedEngine)
    (openRoute : Option Nat) (tileSize : Nat) :
    let blk := BackEnd.encodeBlockForBwt level raw hne
    decodeBlockExecutable blk = .ok raw ∧
    decodeBlockViaRoute blk route BackEnd.finishBlock = .ok raw ∧
    decodeBlockViaRoute blk route BackEnd.finishBlockSliced = .ok raw ∧
    decodeBlockViaRoute blk route BackEnd.finishBlockClmul = .ok raw ∧
    decodeBlockViaRoute blk route (BackEnd.finishBlockInPlaceTiled tileSize) = .ok raw ∧
    decodeBlockViaRoute blk route BackEnd.finishBlockCleanFastPath = .ok raw ∧
    decodeBlockViaEngine blk engine (concreteEngineFastPaths blk.bwtColumn blk.origPtr) = .ok raw ∧
    decodeBlockViaOpenOrFallback blk openRoute = .ok raw := by
  dsimp only
  have hfull : BackEnd.decodeBlockFull (BackEnd.encodeBlockForBwt level raw hne) = .ok raw :=
    BackEnd.decodeBlockFull_encodeBlock level raw hne hfit
  have ⟨h1, h2, h3, h4, h5, h6, h7, h8⟩ :=
    decodeBlock_all_routes_eq (BackEnd.encodeBlockForBwt level raw hne) route engine openRoute tileSize
  exact ⟨h1.trans hfull, h2.trans hfull, h3.trans hfull, h4.trans hfull,
    h5.trans hfull, h6.trans hfull, h7.trans hfull, h8.trans hfull⟩

end LeanBwt.EndToEnd
