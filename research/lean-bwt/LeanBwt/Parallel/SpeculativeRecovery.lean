module

public import Batteries.Data.Except
public import LeanBwt.Parallel.MagicScan

/-!
# Multi-Stream Reference Semantics, Speculative Chain Walk, and Exact Recovery

Formalizes the sequential multi-stream decoder (`src/stream.rs`, `src/lib.rs`) and proves
exact equivalence with the speculative whole-block pool chain walk and fallback recovery
(`src/pooled.rs`, `src/pooled/par_fused.rs`, `src/read.rs::PoolRead`).

## Key Invariants Proved

1. `walkChain_accepted_eq_seq`: whenever the speculative chain accepts a stream (single or
   concatenated, arbitrary false-positive magic hits skipped along the way), the emitted
   blocks match `seqDecodePrefix` block-for-block with `none` error, and `blocks.flatten`
   equals `seqDecode`.
2. `walkChain_fellBack_prefix`: whenever the speculative chain falls back at any point
   (wrong guessed level, missing candidate, worker failure/panic, bad CRC, truncation,
   trailing bytes, empty input), the prefix of blocks already delivered to the caller is
   an exact prefix of `seqDecodePrefix`'s emitted blocks. Consequently, the "stream decoder
   ended before the pool's delivered prefix" error branches at `src/read.rs:95` and
   `src/pooled/par_fused.rs:600` are mathematically unreachable.
3. `pooledRecover_eq_seqDecode`: whole-output recovery (`decode_pooled`, `placed::contiguous`)
   produces the exact same `Except BzError (List UInt8)` (exact bytes on success, and exact
   `ErrorKind`, `block`, and `bit` on failure) as `seqDecode` on every input.
4. `streamFallback_eq_seqDecodePrefix`: streaming prefix-skipping fallback
   (`decode_pooled_into`, `par_fused::decode_into`, `PoolRead::hand_over`) produces the exact
   same `(emittedBytes, Option BzError)` as `seqDecodePrefix` on every valid and malformed input.
5. `complete_pool_accepts_without_fallback`: on any valid single- or multi-stream input whose
   candidates come from `blockMagicsParallel` (or any superset of `referenceBitScan`) and
   whose workers decode every true block at its true stream level, `walkChain` succeeds
   directly with zero fallback, even in the presence of arbitrary false-positive magics inside
   block payloads.
-/

@[expose] public section

namespace LeanBwt.Parallel

/-! ## 1. Explicit Error Taxonomy (`src/lib.rs:333-417`) -/

/-- Exact malformed-input and runtime error taxonomy matching `src/lib.rs:333-370`. -/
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
  deriving DecidableEq, Repr

/-- Exact located error matching `src/lib.rs:413-417` (`Error { kind, block, bit }`). -/
structure BzError where
  kind : ErrorKind
  block : Option ℕ := none
  bit : Option ℕ := none
  deriving DecidableEq, Repr

/-! ## 2. Stream Framing Helpers (`src/stream.rs`, `src/lib.rs:1560`) -/

/-- 32-bit rotate-left by 1 bit (`combined.rotate_left(1)`). -/
def rotl32 (x : UInt32) : UInt32 :=
  (x <<< 1) ||| (x >>> 31)

/-- One stream combined-CRC update step (`src/stream.rs:200`, `src/lib.rs:1561`). -/
def combineStep (combined blockCrc : UInt32) : UInt32 :=
  rotl32 combined ^^^ blockCrc

/-- Stream combined CRC across a list of block CRCs (`src/lib.rs:1560`). -/
def combineCrcs (crcs : List UInt32) : UInt32 :=
  crcs.foldl combineStep 0

/-- Round a bit position up to the next byte boundary (`bit.div_ceil(8) * 8`,
`src/stream.rs:191`, `src/pooled.rs:508`). -/
def alignByte (bit : ℕ) : ℕ :=
  ((bit + 7) / 8) * 8

theorem alignByte_ge (bit : ℕ) : bit ≤ alignByte bit := by
  unfold alignByte; omega

theorem alignByte_le_mul8 {bit n : ℕ} (h : bit ≤ 8 * n) : alignByte bit ≤ 8 * n := by
  unfold alignByte; omega

theorem alignByte_mod8 (bit : ℕ) : alignByte bit % 8 = 0 := by
  unfold alignByte; omega

/-- Parse a 4-byte `"BZh1"`..`"BZh9"` stream header starting at byte offset `atByte`
(`src/stream.rs:124-129`, `src/pooled.rs:488-490`). -/
def parseStreamHeader (data : List UInt8) (atByte : ℕ) : Option ℕ :=
  if atByte + 4 ≤ data.length then
    let b0 := data.getD atByte 0
    let b1 := data.getD (atByte + 1) 0
    let b2 := data.getD (atByte + 2) 0
    let b3 := data.getD (atByte + 3) 0
    if b0 == 0x42 && b1 == 0x5A && b2 == 0x68 && 0x31 ≤ b3 && b3 ≤ 0x39 then
      some (b3.toNat - 0x30)
    else none
  else none

theorem parseStreamHeader_some_bounds {data : List UInt8} {atByte level : ℕ}
    (h : parseStreamHeader data atByte = some level) :
    atByte + 4 ≤ data.length ∧ 1 ≤ level ∧ level ≤ 9 := by
  unfold parseStreamHeader at h
  by_cases hlen : atByte + 4 ≤ data.length
  · simp only [hlen, ite_true, Option.ite_none_right_eq_some, Option.some.injEq,
               Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at h
    rcases h with ⟨⟨⟨⟨⟨_, _⟩, _⟩, hlo⟩, hhi⟩, rfl⟩
    have h49 : (0x31 : UInt8).toNat = 49 := by decide
    have h57 : (0x39 : UInt8).toNat = 57 := by decide
    have hlo' : (0x31 : UInt8).toNat ≤ (data.getD (atByte + 3) 0).toNat := hlo
    have hhi' : (data.getD (atByte + 3) 0).toNat ≤ (0x39 : UInt8).toNat := hhi
    exact ⟨hlen, by omega, by omega⟩
  · simp [hlen] at h

theorem headerLevel_eq_parseStreamHeader (data : List UInt8) (atByte : ℕ) :
    headerLevel data (8 * atByte + 32) = parseStreamHeader data atByte := by
  unfold headerLevel parseStreamHeader
  have hmod : (8 * atByte + 32) % 8 = 0 := by omega
  have hge : 32 ≤ 8 * atByte + 32 := by omega
  have hdiv : (8 * atByte + 32) / 8 = atByte + 4 := by omega
  simp only [hmod, beq_self_eq_true, hge, decide_true, Bool.and_self, ite_true, hdiv,
             show atByte + 4 - 4 = atByte by omega,
             show atByte + 4 - 3 = atByte + 1 by omega,
             show atByte + 4 - 2 = atByte + 2 by omega,
             show atByte + 4 - 1 = atByte + 3 by omega]

/-! ## 3. Single-Item / Single-Block Oracle Interface -/

/-- The result of parsing and decoding one bzip2 stream item at `(data, bit, level)`.
Discharged end-to-end by composing the FrontEnd (`bits`/`huff`/`mtf`/`runs`), BWT inversion
(`LeanBwt.Inversion` / fallback), and BackEnd (`rle`/`crc`). -/
inductive StreamItem where
  | endStream (storedCrc : UInt32) (endBit : ℕ)
  | block (endBit : ℕ) (storedCrc : UInt32) (decoded : Except ErrorKind (List UInt8))
  deriving DecidableEq, Repr

/-- Clean mathematical contract of the single-item parser + block decoder used identically
by sequential `Scanner` + `decode_block`, `StreamDecoder`, `pooled::Walk`, and `placed::contiguous`. -/
structure BlockOracle where
  parseAndDecode : List UInt8 → ℕ → ℕ → Except ErrorKind StreamItem
  strict_advance : ∀ data bit level item,
    parseAndDecode data bit level = .ok item →
    match item with
    | .endStream _ endBit => bit < endBit ∧ endBit ≤ 8 * data.length
    | .block endBit _ _ => bit < endBit ∧ endBit ≤ 8 * data.length
  endStream_implies_magic : ∀ data bit level stored endBit,
    parseAndDecode data bit level = .ok (.endStream stored endBit) →
    read48 data bit = some END_MAGIC
  block_implies_magic : ∀ data bit level endBit crc dec,
    parseAndDecode data bit level = .ok (.block endBit crc dec) →
    read48 data bit = some BLOCK_MAGIC

/-! ## 4. Reference Sequential Multi-Stream Semantics (`src/stream.rs`, `src/lib.rs`) -/

/-- Exact sequential multi-stream decoder returning `(emittedBlocks, terminalError)`, matching
`src/stream.rs::Scanner` + `src/lib.rs::decode` / `src/read.rs::BzReader::Seq`. -/
def seqDecodeAux (O : BlockOracle) (data : List UInt8)
    (bit : ℕ) (first : Bool) (stream : Option (ℕ × UInt32)) (blockIdx : ℕ) :
    List (List UInt8) × Option BzError :=
  match stream with
  | none =>
    let atByte := bit / 8
    if atByte == data.length then
      if first then ([], some ⟨.empty, none, some bit⟩)
      else ([], none)
    else
      match parseStreamHeader data atByte with
      | some level =>
        if bit + 32 ≤ 8 * data.length then
          seqDecodeAux O data (bit + 32) false (some (level, 0)) blockIdx
        else
          ([], some ⟨if first then .notBz2 else .trailingData, none, some bit⟩)
      | none =>
        ([], some ⟨if first then .notBz2 else .trailingData, none, some bit⟩)
  | some (level, combined) =>
    match O.parseAndDecode data bit level with
    | .error k => ([], some ⟨k, some blockIdx, some bit⟩)
    | .ok (.endStream stored endBit) =>
      if stored == combined then
        let nextBit := alignByte endBit
        if bit < nextBit ∧ nextBit ≤ 8 * data.length then
          seqDecodeAux O data nextBit false none blockIdx
        else ([], none)
      else
        ([], some ⟨.streamCrc stored combined, some blockIdx, some bit⟩)
    | .ok (.block endBit storedCrc decoded) =>
      match decoded with
      | .error k => ([], some ⟨k, some blockIdx, some bit⟩)
      | .ok bytes =>
        if bit < endBit ∧ endBit ≤ 8 * data.length then
          let rest := seqDecodeAux O data endBit false
            (some (level, combineStep combined storedCrc)) (blockIdx + 1)
          (bytes :: rest.1, rest.2)
        else ([], none)
termination_by 8 * data.length - bit
decreasing_by
  all_goals omega

/-- Sequential streaming reference: all valid blocks before EOF or the first error, plus
the exact first `BzError` (if any). -/
def seqDecodePrefix (O : BlockOracle) (data : List UInt8) :
    List (List UInt8) × Option BzError :=
  seqDecodeAux O data 0 true none 0

/-- Sequential whole-output reference (`src/lib.rs::decode`): returns `.ok bytes` if every
stream and block succeeds, or `.error e` with the exact first error. -/
def seqDecode (O : BlockOracle) (data : List UInt8) : Except BzError (List UInt8) :=
  let res := seqDecodePrefix O data
  match res.2 with
  | none => .ok res.1.flatten
  | some e => .error e

/-! ## 5. Speculative Whole-Block Pool and Chain Walk (`src/pooled.rs`, `src/pooled/par_fused.rs`) -/

/-- A single speculatively decoded block candidate (`src/pooled.rs:221`, `par_fused.rs:68`). -/
structure SpecDone where
  endBit : ℕ
  level : ℕ
  bytes : List UInt8
  crc : UInt32
  deriving DecidableEq, Repr

/-- Speculative pool snapshot: a candidate list (may contain arbitrary false positives or
omissions) and per-candidate worker outputs (may be `none` on panic/error/overrun/halt,
or decoded at a wrong speculative level). The sole soundness hypothesis is that any worker
claiming `some d` at `bit` executed `O.parseAndDecode data bit d.level`. -/
structure SpecPool (O : BlockOracle) (data : List UInt8) where
  cands : List ℕ
  results : ℕ → Option SpecDone
  pool_sound : ∀ bit d, results bit = some d →
    O.parseAndDecode data bit d.level = .ok (.block d.endBit d.crc (.ok d.bytes))

/-- Outcome of following the speculative chain from the current cursor (`src/pooled.rs:478`,
`src/pooled/par_fused.rs:505`). -/
inductive WalkResult where
  | accepted (blocks : List (List UInt8))
  | fellBack (prefixBlocks : List (List UInt8))
  deriving DecidableEq, Repr

/-- Exact functional model of `pooled::Walk::next` / `par_fused::Walk::try_next` looped to
completion or first `Fallback`. -/
def walkChainAux (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data)
    (bit : ℕ) (first : Bool) (stream : Option (ℕ × UInt32)) : WalkResult :=
  match stream with
  | none =>
    let atByte := bit / 8
    if atByte == data.length && !first then
      .accepted []
    else
      match parseStreamHeader data atByte with
      | some level =>
        if bit + 32 ≤ 8 * data.length then
          walkChainAux O data pool (bit + 32) false (some (level, 0))
        else
          .fellBack []
      | none => .fellBack []
  | some (level, combined) =>
    match read48 data bit with
    | some m =>
      if m == END_MAGIC then
        match O.parseAndDecode data bit level with
        | .ok (.endStream stored endBit) =>
          if stored == combined then
            let nextBit := alignByte endBit
            if bit < nextBit ∧ nextBit ≤ 8 * data.length then
              walkChainAux O data pool nextBit false none
            else .fellBack []
          else
            .fellBack []
        | _ => .fellBack []
      else if m == BLOCK_MAGIC then
        if bit ∈ pool.cands then
          match pool.results bit with
          | some d =>
            if d.level = level ∧ bit < d.endBit ∧ d.endBit ≤ 8 * data.length then
              match walkChainAux O data pool d.endBit false
                  (some (level, combineStep combined d.crc)) with
              | .accepted rest => .accepted (d.bytes :: rest)
              | .fellBack rest => .fellBack (d.bytes :: rest)
            else
              .fellBack []
          | none => .fellBack []
        else
          .fellBack []
      else
        .fellBack []
    | none => .fellBack []
termination_by 8 * data.length - bit
decreasing_by
  all_goals omega

/-- Follow the speculative chain from bit 0 (`src/pooled.rs:533`). -/
def walkChain (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data) : WalkResult :=
  walkChainAux O data pool 0 true none

/-! ## 6. Core Soundness & Prefix-Equivalence Theorems -/

/-- **Main Prefix Soundness Theorem (`walkChainAux_sound`)**:
from any cursor state `(bit, first, stream, blockIdx)`,
1. if `walkChainAux` returns `.accepted blocks`, then `seqDecodeAux` produces `(blocks, none)`;
2. if `walkChainAux` returns `.fellBack pfx`, then `pfx` is an exact block prefix of
   `(seqDecodeAux ...).1`. -/
theorem walkChainAux_sound (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data)
    (bit : ℕ) (first : Bool) (stream : Option (ℕ × UInt32)) (blockIdx : ℕ) :
    match walkChainAux O data pool bit first stream with
    | .accepted blocks =>
      seqDecodeAux O data bit first stream blockIdx = (blocks, none)
    | .fellBack pfx =>
      ∃ rest, (seqDecodeAux O data bit first stream blockIdx).1 = pfx ++ rest := by
  unfold walkChainAux seqDecodeAux
  cases stream with
  | none =>
    dsimp only
    by_cases heof : (bit / 8 == data.length) = true
    · simp only [heof, ite_true]
      cases first with
      | true =>
        simp only [Bool.not_true, Bool.and_false, ite_true]
        have hlen : ¬ (bit / 8 + 4 ≤ data.length) := by
          simp only [beq_iff_eq] at heof; omega
        have hhdr : parseStreamHeader data (bit / 8) = none := by
          unfold parseStreamHeader; simp [hlen]
        simp only [hhdr]
        exact ⟨[], rfl⟩
      | false =>
        simp
    · have heof' : (bit / 8 == data.length) = false := Bool.eq_false_iff.mpr heof
      simp only [heof', Bool.false_and, Bool.false_eq_true, ite_false]
      cases hhdr : parseStreamHeader data (bit / 8) with
      | none => exact ⟨[], rfl⟩
      | some level =>
        dsimp only
        by_cases hnext : bit + 32 ≤ 8 * data.length
        · simp only [hnext, ite_true]
          exact walkChainAux_sound O data pool (bit + 32) false (some (level, 0)) blockIdx
        · simp only [hnext, ite_false]
          exact ⟨[], rfl⟩
  | some lc =>
    rcases lc with ⟨level, combined⟩
    dsimp only
    cases hread : read48 data bit with
    | none => exact ⟨_, rfl⟩
    | some m =>
      dsimp only
      by_cases hend : m = END_MAGIC
      · simp only [hend, beq_self_eq_true, ite_true]
        cases hitem : O.parseAndDecode data bit level with
        | error k => exact ⟨_, rfl⟩
        | ok item =>
          cases item with
          | block endBit storedCrc dec => exact ⟨_, rfl⟩
          | endStream stored endBit =>
            dsimp only
            by_cases hcrc : (stored == combined) = true
            · simp only [hcrc, ite_true]
              have hadv := O.strict_advance data bit level _ hitem
              have hnext : bit < alignByte endBit ∧ alignByte endBit ≤ 8 * data.length :=
                ⟨lt_of_lt_of_le hadv.1 (alignByte_ge endBit), alignByte_le_mul8 hadv.2⟩
              simp only [hnext, and_self, ite_true]
              exact walkChainAux_sound O data pool (alignByte endBit) false none blockIdx
            · simp only [hcrc]
              exact ⟨[], rfl⟩
      · have hne : (m == END_MAGIC) = false := beq_eq_false_iff_ne.mpr hend
        simp only [hne, Bool.false_eq_true, ite_false]
        by_cases hblk : m = BLOCK_MAGIC
        · simp only [hblk, beq_self_eq_true, ite_true]
          by_cases hmem : bit ∈ pool.cands
          · simp only [hmem, ite_true]
            cases hres : pool.results bit with
            | none => exact ⟨_, rfl⟩
            | some d =>
              dsimp only
              by_cases hcond : d.level = level ∧ bit < d.endBit ∧ d.endBit ≤ 8 * data.length
              · simp only [hcond]
                have hdec : O.parseAndDecode data bit level =
                    .ok (.block d.endBit d.crc (.ok d.bytes)) := by
                  rw [← hcond.1]; exact pool.pool_sound bit d hres
                have hadv : bit < d.endBit ∧ d.endBit ≤ 8 * data.length := hcond.2
                have ih := walkChainAux_sound O data pool d.endBit false
                  (some (level, combineStep combined d.crc)) (blockIdx + 1)
                simp only [hdec, hadv, and_self, ite_true]
                cases hwalk : walkChainAux O data pool d.endBit false
                    (some (level, combineStep combined d.crc)) with
                | accepted rest =>
                  rw [hwalk] at ih
                  simp [ih]
                | fellBack rest =>
                  rw [hwalk] at ih
                  rcases ih with ⟨tail, htail⟩
                  exact ⟨tail, by simp [htail]⟩
              · simp only [hcond, ite_false]
                exact ⟨_, rfl⟩
          · simp only [hmem, ite_false]
            exact ⟨_, rfl⟩
        · have hne2 : (m == BLOCK_MAGIC) = false := beq_eq_false_iff_ne.mpr hblk
          simp only [hne2, Bool.false_eq_true, ite_false]
          exact ⟨_, rfl⟩
termination_by 8 * data.length - bit
decreasing_by
  all_goals omega

/-- **Corollary 1 (`walkChain_accepted_eq_seq`)**: if `walkChain` accepts `blocks`, then
`seqDecodePrefix` returns `(blocks, none)` and `seqDecode` returns `.ok blocks.flatten`. -/
theorem walkChain_accepted_eq_seq (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data)
    (blocks : List (List UInt8)) (h : walkChain O data pool = .accepted blocks) :
    seqDecodePrefix O data = (blocks, none) ∧ seqDecode O data = .ok blocks.flatten := by
  have hs := walkChainAux_sound O data pool 0 true none 0
  unfold walkChain at h
  rw [h] at hs
  refine ⟨hs, ?_⟩
  unfold seqDecode seqDecodePrefix
  rw [hs]

/-- **Corollary 2 (`walkChain_fellBack_prefix`)**: if `walkChain` falls back after delivering
`pfx`, then `pfx.flatten` is a byte prefix of `(seqDecodePrefix O data).1.flatten`. In
particular, `delivered = pfx.flatten.length ≤ (seqDecodePrefix O data).1.flatten.length`, so
the fallback stream never ends before the already-delivered prefix (`src/read.rs:95`,
`src/pooled/par_fused.rs:600`). -/
theorem walkChain_fellBack_prefix (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data)
    (pfx : List (List UInt8)) (h : walkChain O data pool = .fellBack pfx) :
    ∃ restBytes, (seqDecodePrefix O data).1.flatten = pfx.flatten ++ restBytes := by
  have hs := walkChainAux_sound O data pool 0 true none 0
  unfold walkChain at h
  rw [h] at hs
  rcases hs with ⟨rest, hrest⟩
  exact ⟨rest.flatten, by unfold seqDecodePrefix; rw [hrest, List.flatten_append]⟩

/-! ## 7. Exact Whole-Output & Streaming Recovery Equivalence -/

/-- Whole-output speculative decode with production fallback (`src/pooled.rs:883`,
`src/placed/contiguous.rs:644`): returns the speculative output if accepted, else replays
the sequential decoder. -/
def pooledRecover (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data) :
    Except BzError (List UInt8) :=
  match walkChain O data pool with
  | .accepted blocks => .ok blocks.flatten
  | .fellBack _ => seqDecode O data

/-- **Theorem (`pooledRecover_eq_seqDecode`)**: whole-output speculative decode with fallback
returns the **exact same `Except BzError (List UInt8)`** (exact bytes on success, and exact
`ErrorKind`, `block`, and `bit` on failure) as `seqDecode` for every input and every sound pool. -/
theorem pooledRecover_eq_seqDecode (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data) :
    pooledRecover O data pool = seqDecode O data := by
  unfold pooledRecover
  cases h : walkChain O data pool with
  | accepted blocks =>
    exact (walkChain_accepted_eq_seq O data pool blocks h).2.symm
  | fellBack _ => rfl

/-- Streaming prefix-skipping speculative decode with fallback (`src/pooled.rs:614-618`,
`src/pooled/par_fused.rs:563-616`, `src/read.rs:86-106`): emits `pfx.flatten` directly during
the speculative walk, and on `Fallback` drains the sequential fallback skipping the first
`delivered = pfx.flatten.length` bytes, surfacing the exact fallback error if any. -/
def streamFallback (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data) :
    List UInt8 × Option BzError :=
  match walkChain O data pool with
  | .accepted blocks => (blocks.flatten, none)
  | .fellBack pfx =>
    let delivered := pfx.flatten
    let seq := seqDecodePrefix O data
    (delivered ++ seq.1.flatten.drop delivered.length, seq.2)

/-- **Theorem (`streamFallback_eq_seqDecodePrefix`)**: streaming prefix-skipping recovery
emits the exact same byte stream and surfaces the exact same terminal `Option BzError` as
`seqDecodePrefix` on every valid and malformed input (single or concatenated). -/
theorem streamFallback_eq_seqDecodePrefix (O : BlockOracle) (data : List UInt8)
    (pool : SpecPool O data) :
    streamFallback O data pool = ((seqDecodePrefix O data).1.flatten, (seqDecodePrefix O data).2) := by
  unfold streamFallback
  cases h : walkChain O data pool with
  | accepted blocks =>
    have hseq := (walkChain_accepted_eq_seq O data pool blocks h).1
    rw [hseq]
  | fellBack pfx =>
    rcases walkChain_fellBack_prefix O data pool pfx h with ⟨rest, hrest⟩
    simp only [hrest, List.drop_left]

/-! ## 8. Zero-Fallback Completeness on Valid Inputs with `blockMagicsParallel` -/

/-- A pool is *complete* on `data` if `cands` contains every `BLOCK_MAGIC` bit offset
(for example `blockMagicsParallel data workers`) and every valid block decodes at its true
stream level. -/
def SpecPool.IsCompleteFor {O : BlockOracle} {data : List UInt8} (pool : SpecPool O data) : Prop :=
  (∀ b, read48 data b = some BLOCK_MAGIC → b ∈ pool.cands) ∧
  (∀ b level endBit crc bytes,
    O.parseAndDecode data b level = .ok (.block endBit crc (.ok bytes)) →
    pool.results b = some ⟨endBit, level, bytes, crc⟩)

private theorem walkChainAux_complete (O : BlockOracle) (data : List UInt8) (pool : SpecPool O data)
    (hcomp : pool.IsCompleteFor)
    (bit : ℕ) (first : Bool) (stream : Option (ℕ × UInt32)) (blockIdx : ℕ)
    (hok : (seqDecodeAux O data bit first stream blockIdx).2 = none) :
    walkChainAux O data pool bit first stream =
      .accepted (seqDecodeAux O data bit first stream blockIdx).1 := by
  unfold seqDecodeAux at hok ⊢
  unfold walkChainAux
  cases stream with
  | none =>
    dsimp only at hok ⊢
    by_cases heof : (bit / 8 == data.length) = true
    · simp only [heof, ite_true] at hok ⊢
      cases first with
      | true => simp at hok
      | false => simp
    · have heof' : (bit / 8 == data.length) = false := Bool.eq_false_iff.mpr heof
      simp only [heof', Bool.false_and, Bool.false_eq_true, ite_false] at hok ⊢
      cases hhdr : parseStreamHeader data (bit / 8) with
      | none => simp [hhdr] at hok
      | some level =>
        simp only [hhdr] at hok ⊢
        by_cases hnext : bit + 32 ≤ 8 * data.length
        · simp only [hnext, ite_true] at hok ⊢
          exact walkChainAux_complete O data pool hcomp (bit + 32) false (some (level, 0))
            blockIdx hok
        · simp [hnext] at hok
  | some lc =>
    rcases lc with ⟨level, combined⟩
    dsimp only at hok ⊢
    cases hitem : O.parseAndDecode data bit level with
    | error k => simp [hitem] at hok
    | ok item =>
      cases item with
      | endStream stored endBit =>
        have hmag := O.endStream_implies_magic data bit level stored endBit hitem
        have hadv := O.strict_advance data bit level _ hitem
        have hnext : bit < alignByte endBit ∧ alignByte endBit ≤ 8 * data.length :=
          ⟨lt_of_lt_of_le hadv.1 (alignByte_ge endBit), alignByte_le_mul8 hadv.2⟩
        simp only [hitem] at hok ⊢
        simp only [hmag, beq_self_eq_true, ite_true]
        by_cases hcrc : (stored == combined) = true
        · simp only [hcrc, ite_true, hnext, and_self] at hok ⊢
          exact walkChainAux_complete O data pool hcomp (alignByte endBit) false none blockIdx hok
        · simp [hcrc] at hok
      | block endBit storedCrc dec =>
        have hmag := O.block_implies_magic data bit level endBit storedCrc dec hitem
        have hadv := O.strict_advance data bit level _ hitem
        simp only [hitem] at hok ⊢
        cases dec with
        | error k => simp at hok
        | ok bytes =>
          simp only [hadv, and_self, ite_true] at hok ⊢
          have hmem : bit ∈ pool.cands := hcomp.1 bit hmag
          have hres := hcomp.2 bit level endBit storedCrc bytes hitem
          have hne : (BLOCK_MAGIC == END_MAGIC) = false := by decide
          simp only [hmag, hne, Bool.false_eq_true, ite_false, beq_self_eq_true, ite_true,
                     hmem, hres, hadv, and_self]
          have ih := walkChainAux_complete O data pool hcomp endBit false
            (some (level, combineStep combined storedCrc)) (blockIdx + 1) hok
          rw [ih]
termination_by 8 * data.length - bit
decreasing_by
  all_goals omega

/-- **Theorem (`complete_pool_accepts_without_fallback`)**: on any valid single- or
concatenated-stream input, if `pool` uses `blockMagicsParallel` (or any superset of
`referenceBitScan`, even with arbitrary false-positive magic hits inside block payloads)
and decodes every true block at its true stream level, `walkChain` accepts directly with
**zero fallback**. -/
theorem complete_pool_accepts_without_fallback (O : BlockOracle) (data : List UInt8)
    (pool : SpecPool O data) (hcomp : pool.IsCompleteFor)
    (hvalid : (seqDecodePrefix O data).2 = none) :
    walkChain O data pool = .accepted (seqDecodePrefix O data).1 :=
  walkChainAux_complete O data pool hcomp 0 true none 0 hvalid

/-- **Theorem (`blockMagicsParallel_supplies_complete_cands`)**: `blockMagicsParallel data workers`
satisfies the candidate-coverage precondition of `SpecPool.IsCompleteFor` for any `workers`. -/
theorem blockMagicsParallel_supplies_complete_cands (data : List UInt8) (workers : ℕ) :
    ∀ b, read48 data b = some BLOCK_MAGIC → b ∈ blockMagicsParallel data workers := by
  intro b hr
  rw [blockMagicsParallel_eq_reference, mem_referenceBitScan_iff]
  exact hr

end LeanBwt.Parallel
