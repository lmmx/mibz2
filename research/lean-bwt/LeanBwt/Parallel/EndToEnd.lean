module

public import LeanBwt.Inversion
public import LeanBwt.Parallel.OrderedOutput

/-!
# End-to-End Composition with `LeanBwt.Inversion`, Route Equivalence, and Executable Witnesses

Composes:
- Existing `LeanBwt` (`BWT`, `FirstReturn`, `IET`, `Elimination`, `Inversion`, `HillClimbCounts`)
- `LeanBwt.Parallel.MagicScan` (48-bit MSB-first extraction, stride-4 / stride-2 AVX2 bloom, parallel stripes)
- `LeanBwt.Parallel.SpeculativeRecovery` (multi-stream reference, speculative chain walk, prefix soundness, recovery)
- `LeanBwt.Parallel.Placement` (deferred exact-length placement, contiguous `valid` gate, `growToward`, multi-epoch rebinding, `whole::assemble`, paged ring pieces)
- `LeanBwt.Parallel.OrderedOutput` (`ReadyRing` reorder buffer, first-error-in-stream-order, chunked `BzReader` delivery, `scan`/`decode_blocks`)

into unified end-to-end equivalence theorems covering every parallel entry point of `mibz2`,
plus kernel-checked executable differential witnesses across concatenated streams, embedded
false-positive magics, malformed inputs, out-of-order multi-error completions, `wholeAssemble`,
and `growToward`.
-/

@[expose] public section

namespace LeanBwt.Parallel

/-! ## 1. Composing Open (`WordIET` / `elimToPrefix` / `tourReadout`) and Fallback BWT Inversion -/

/-- Reference forward `Ψ`-walk BWT inversion (`src/bwt.rs` fallback semantics) over any
linearly ordered symbol alphabet `α` (instantiated at byte alphabet `Fin 256`). -/
noncomputable def fallbackInvertBWT {α : Type*} [LinearOrder α] {n : ℕ}
    (L : Fin n → α) (origPtr : Fin n) : List α :=
  List.ofFn fun j : Fin n => L ((Tuple.sort L)^[j.val + 1] origPtr)

/-- Open partial-elimination BWT inversion to retained prefix `target` (`src/open.rs`,
composed directly from `LeanBwt.Inversion.elimToPrefix` and `tourReadout`). -/
noncomputable def openInvertBWT {α : Type*} [LinearOrder α] {n : ℕ}
    (target : ℕ) (L : Fin n → α) (origPtr : Fin n) : List α :=
  let hp : origPtr.val < (WordIET.ofColumn L).totalWidth := by
    rw [WordIET.ofColumn_totalWidth]; exact origPtr.isLt
  let res := elimToPrefix target (WordIET.ofColumn L) (WordIET.ofColumn_wellFormed L) origPtr.val 0 hp
  tourReadout res.1 res.2.1 res.2.2 n

/-- **Theorem (`openInvertBWT_eq_fallbackInvertBWT`)**: for EVERY column `L : Fin n → α`,
every valid `origPtr : Fin n`, and EVERY Open prefix target `target : ℕ`, partial `WordIET`
elimination + `tourReadout` produces the exact same symbol sequence as the forward `Ψ`-walk
fallback (`fallbackInvertBWT`). -/
theorem openInvertBWT_eq_fallbackInvertBWT {α : Type*} [LinearOrder α] {n : ℕ}
    (target : ℕ) (L : Fin n → α) (origPtr : Fin n) :
    openInvertBWT target L origPtr = fallbackInvertBWT L origPtr := by
  unfold openInvertBWT fallbackInvertBWT
  have hp : origPtr.val < (WordIET.ofColumn L).totalWidth := by
    rw [WordIET.ofColumn_totalWidth]; exact origPtr.isLt
  obtain ⟨hrep, hw', hp', hr', hq'⟩ :=
    elimToPrefix_spec target (WordIET.ofColumn_represents L) (fun _ => WordIET.ofColumn_word_pos L)
      hp (by rw [WordIET.ofColumn_wordAt L origPtr]; exact Nat.zero_lt_one)
      (rfl : (lf L)^[0] origPtr = origPtr)
  simpa [lf] using tourReadout_eq_walk hrep hw' hp' hr' hq'

/-- **Theorem (`routedInvertBWT_eq_fallback`)**: any per-block Open-vs-fallback routing policy
(`some target` → Open `WordIET` partial elimination; `none` → fallback `Ψ`-walk) produces
identical pre-RLE1 symbols to the reference `fallbackInvertBWT` on every block. -/
theorem routedInvertBWT_eq_fallback {α : Type*} [LinearOrder α] {n : ℕ}
    (route : Option ℕ) (L : Fin n → α) (origPtr : Fin n) :
    (match route with
     | some target => openInvertBWT target L origPtr
     | none => fallbackInvertBWT L origPtr) = fallbackInvertBWT L origPtr := by
  cases route with
  | none => rfl
  | some target => exact openInvertBWT_eq_fallbackInvertBWT target L origPtr

/-- **Theorem (`routedInvertBWT_bwt`)**: on any valid non-empty BWT output `(bwtLast t, bwtOrigPtr t)`,
both Open (for any `target`) and fallback recover `List.ofFn t` verbatim. -/
theorem routedInvertBWT_bwt {α : Type*} [LinearOrder α] {n : ℕ} [NeZero n]
    (route : Option ℕ) (t : Fin n → α) :
    (match route with
     | some target => openInvertBWT target (bwtLast t) (bwtOrigPtr t)
     | none => fallbackInvertBWT (bwtLast t) (bwtOrigPtr t)) = List.ofFn t := by
  rw [routedInvertBWT_eq_fallback]
  unfold fallbackInvertBWT
  apply List.ext_getElem
  · simp
  · intro i hi1 hi2
    simp only [List.getElem_ofFn]
    exact bwtLast_iterate_psi_origPtr t ⟨i, by simpa using hi2⟩

/-- Byte-alphabet specialization (`α = Fin 256`) of `routedInvertBWT_bwt`. -/
theorem routedInvertBWT_bytes {n : ℕ} [NeZero n] (route : Option ℕ) (t : Fin n → Fin 256) :
    (match route with
     | some target => openInvertBWT target (bwtLast t) (bwtOrigPtr t)
     | none => fallbackInvertBWT (bwtLast t) (bwtOrigPtr t)) = List.ofFn t :=
  routedInvertBWT_bwt route t

/-! ## 2. Unified Parallel Entry-Point Equivalence Theorems -/

/-- **End-to-End Theorem 1 (`decode_parallel_direct_eq_sequential`)**:
models `src/lib.rs::decode_parallel` / `decode_parallel_direct` (`boundedCandidates` +
multi-epoch deferred exact-length placement in arbitrary worker completion order +
`contiguousValid` + `contiguousRecover`):
for EVERY input (valid single stream, concatenated multi-stream, embedded false-positive
magics, or malformed/truncated/corrupt input), returns the exact `Except BzError (List UInt8)`
of `seqDecode O data`. -/
theorem decode_parallel_direct_eq_sequential (O : BlockOracle) (data : List UInt8)
    (workers maxBlocks : ℕ)
    (plans : List (Option BlockPlan)) (blks : List (List UInt8))
    (ws : List (ℕ × List UInt8)) (buf : List UInt8)
    (attempt : Option (List UInt8))
    (hattempt : ∀ out, attempt = some out →
      ∃ bits,
        boundedCandidates data workers maxBlocks = some bits ∧
        ∃ (hlp : plans.length = bits.length) (hlb : blks.length = bits.length),
          (∀ i (hi : i < bits.length), ∀ p, plans[i]'(by omega) = some p →
            O.parseAndDecode data (bits[i]'hi) p.level =
              .ok (.block p.endBit p.crc (.ok (blks[i]'(by omega))))) ∧
          contiguousValid O data bits plans = true ∧
          ws.Perm (prefixWrites blks) ∧
          blks.flatten.length ≤ buf.length ∧
          out = (applyWrites buf ws).take blks.flatten.length) :
    contiguousRecover O data attempt = seqDecode O data := by
  apply contiguousRecover_eq_seqDecode
  intro out hout
  obtain ⟨bits, _, hlp, hlb, hfin, hval, hperm, hfit, rfl⟩ := hattempt out hout
  have hseq := (contiguousValid_sound O data bits plans blks hlp hlb hfin hval).2
  have hpl := (deferred_placement_any_order_eq_concat blks ws hperm buf hfit).1
  rw [hpl, hseq]

/-- **End-to-End Theorem 2 (`decode_parallel_shaped_eq_sequential`)**:
models `src/lib.rs::decode_parallel_shaped` (`StreamDecoder` with `ReadyRing` out-of-order
worker completions + `whole::assemble` piece-carved multi-epoch assembly):
when workers insert `outcomes` into `ReadyRing` in ANY permutation order `sched`, draining
via `drainReady` and assembling via `wholeAssemble` returns the exact `Except BzError (List UInt8)`
of `seqOutcomes outcomes`. -/
theorem decode_parallel_shaped_eq_sequential (slots piece first : ℕ)
    (outcomes : List BlockRes) (sched : List (ℕ × BlockRes))
    (hperm : sched.Perm (indexedOutcomes outcomes)) :
    let drained := drainReady (insertAll (ReadyRing.empty slots) sched) 0 outcomes.length
    (match drained.2 with
     | none => (Except.ok (wholeAssemble piece first ⟨[], drained.1⟩ []) : Except BzError (List UInt8))
     | some e => Except.error e) =
    (let seq := seqOutcomes outcomes
     match seq.2 with
     | none => Except.ok seq.1.flatten
     | some e => Except.error e) := by
  dsimp only
  rw [drainReady_any_perm_eq_seq slots outcomes sched hperm]
  cases (seqOutcomes outcomes).2 with
  | some e => rfl
  | none =>
    dsimp only
    rw [wholeAssemble_blocks_eq_flatten]

/-- **End-to-End Theorem 3 (`decode_pooled_and_par_fused_eq_sequential`)**:
models `src/pooled.rs::decode_pooled_into` / `decode_pooled` and
`src/pooled/par_fused.rs::decode_into`:
1. Whole-output `pooledRecover` equals `seqDecode O data` on every input;
2. Streaming `streamFallback` equals `((seqDecodePrefix O data).1.flatten, (seqDecodePrefix O data).2)`
   on every input;
3. On any valid input where `pool` uses `blockMagicsParallel` (or `findBlocksStride2`) and
   decodes every true block at its true stream level, `walkChain` accepts directly with zero
   fallback, even with arbitrary false-positive magics inside payloads. -/
theorem decode_pooled_and_par_fused_eq_sequential (O : BlockOracle) (data : List UInt8)
    (pool : SpecPool O data) :
    pooledRecover O data pool = seqDecode O data ∧
    streamFallback O data pool =
      ((seqDecodePrefix O data).1.flatten, (seqDecodePrefix O data).2) ∧
    (pool.IsCompleteFor → (seqDecodePrefix O data).2 = none →
      walkChain O data pool = .accepted (seqDecodePrefix O data).1) :=
  ⟨pooledRecover_eq_seqDecode O data pool,
   streamFallback_eq_seqDecodePrefix O data pool,
   complete_pool_accepts_without_fallback O data pool⟩

/-- **End-to-End Theorem 4 (`bzreader_parallel_in_memory_eq_sequential`)**:
models `src/read.rs::BzReader::parallel_in_memory` (`PoolRead` + `hand_over` + arbitrary
caller `read(cap)` schedule `caps`):
for ANY valid or malformed input and ANY caller read-size schedule `caps` that drains to
completion, the concatenated bytes read and terminal `Option BzError` equal `seqDecodePrefix`. -/
theorem bzreader_parallel_in_memory_eq_sequential (O : BlockOracle) (data : List UInt8)
    (pool : SpecPool O data) (caps : List ℕ)
    (hdone :
      let sf := streamFallback O data pool
      let res := runReadSchedule (ReaderState.ofStream [sf.1] sf.2) caps
      res.2.1.isSome = true ∨ (res.2.2.remBytes = [] ∧ sf.2 = none)) :
    let sf := streamFallback O data pool
    let res := runReadSchedule (ReaderState.ofStream [sf.1] sf.2) caps
    res.1 = (seqDecodePrefix O data).1.flatten ∧
    res.2.1 = (seqDecodePrefix O data).2 := by
  dsimp only at hdone ⊢
  have hd := drainReader_to_completion_eq [(streamFallback O data pool).1]
    (streamFallback O data pool).2 caps hdone
  simp only [List.flatten_cons, List.flatten_nil, List.append_nil] at hd
  have hsf := streamFallback_eq_seqDecodePrefix O data pool
  exact ⟨hd.1.trans (congrArg Prod.fst hsf), hd.2.trans (congrArg Prod.snd hsf)⟩

/-! ## 3. Concrete Executable Multi-Stream + False-Positive + Malformed-Input Witness -/

/-- Simple XOR+rotate 32-bit byte checksum for the concrete executable stream witness. -/
def toyCrc (bs : List UInt8) : UInt32 :=
  bs.foldl (fun acc b => rotl32 acc ^^^ b.toUInt32) 0x12345678

/-- Read 32 big-endian bits at bit offset `bit` (`none` if `bit + 32 > 8 * data.length`). -/
def read32BE (data : List UInt8) (bit : ℕ) : Option UInt32 :=
  if bit + 32 ≤ 8 * data.length then
    some (UInt32.ofNat (readBitsNat data bit 32))
  else
    none

/-- Read `len` consecutive MSB-first bytes starting at arbitrary bit offset `bit`. -/
def readPayloadBytes (data : List UInt8) (bit : ℕ) : ℕ → List UInt8
  | 0 => []
  | k + 1 => UInt8.ofNat (readBitsNat data bit 8) :: readPayloadBytes data (bit + 8) k

/-- Concrete executable framed-bzip2 block oracle using real 48-bit `BLOCK_MAGIC`
(`0x314159265359`), 48-bit `END_MAGIC` (`0x177245385090`), 32-bit block/stream CRCs, and
length-prefixed byte payloads (so block payloads can embed literal false-positive `BLOCK_MAGIC`
sequences!). Used for kernel-checked differential tests of the full parallel orchestration stack. -/
def toyParseAndDecode (data : List UInt8) (bit level : ℕ) : Except ErrorKind StreamItem :=
  match read48 data bit with
  | none => .error .truncated
  | some m =>
    if m == END_MAGIC then
      match read32BE data (bit + 48) with
      | none => .error .truncated
      | some stored => .ok (.endStream stored (bit + 80))
    else if m == BLOCK_MAGIC then
      match read32BE data (bit + 48) with
      | none => .error .truncated
      | some storedCrc =>
        if bit + 88 ≤ 8 * data.length then
          let payloadLen := readBitsNat data (bit + 80) 8
          let endBit := bit + 88 + 8 * payloadLen
          if endBit ≤ 8 * data.length then
            if payloadLen > level * 100 then
              .ok (.block endBit storedCrc (.error .blockTooLong))
            else
              let payload := readPayloadBytes data (bit + 88) payloadLen
              let computed := toyCrc payload
              if computed == storedCrc then
                .ok (.block endBit storedCrc (.ok payload))
              else
                .ok (.block endBit storedCrc (.error (.blockCrc storedCrc computed)))
          else
            .error .truncated
        else
          .error .truncated
    else
      .error .badBlockMagic

/-- Concrete executable `BlockOracle` instance with all invariants proved in the Lean kernel. -/
def toyOracle : BlockOracle where
  parseAndDecode := toyParseAndDecode
  strict_advance := by
    intro data bit level item h
    unfold toyParseAndDecode at h
    cases hr : read48 data bit with
    | none => rw [hr] at h; cases h
    | some m =>
      rw [hr] at h
      dsimp only at h
      by_cases hend : (m == END_MAGIC) = true
      · simp only [hend, ite_true] at h
        cases h32 : read32BE data (bit + 48) with
        | none => rw [h32] at h; cases h
        | some stored =>
          rw [h32] at h; cases h
          unfold read32BE at h32
          by_cases hle : bit + 48 + 32 ≤ 8 * data.length
          · exact ⟨by omega, by omega⟩
          · simp [hle] at h32
      · have hend' : (m == END_MAGIC) = false := Bool.eq_false_iff.mpr hend
        simp only [hend', Bool.false_eq_true, ite_false] at h
        by_cases hblk : (m == BLOCK_MAGIC) = true
        · simp only [hblk, ite_true] at h
          cases h32 : read32BE data (bit + 48) with
          | none => rw [h32] at h; cases h
          | some storedCrc =>
            rw [h32] at h
            dsimp only at h
            by_cases h88 : bit + 88 ≤ 8 * data.length
            · simp only [h88, ite_true] at h
              by_cases hendb : bit + 88 + 8 * readBitsNat data (bit + 80) 8 ≤ 8 * data.length
              · simp only [hendb, ite_true] at h
                split_ifs at h <;> cases h <;> exact ⟨by omega, by omega⟩
              · simp [hendb] at h
            · simp [h88] at h
        · have hblk' : (m == BLOCK_MAGIC) = false := Bool.eq_false_iff.mpr hblk
          simp only [hblk', Bool.false_eq_true, ite_false] at h; cases h
  endStream_implies_magic := by
    intro data bit level stored endBit h
    unfold toyParseAndDecode at h
    cases hr : read48 data bit with
    | none => rw [hr] at h; cases h
    | some m =>
      rw [hr] at h
      dsimp only at h
      by_cases hend : (m == END_MAGIC) = true
      · exact congrArg some (beq_iff_eq.mp hend)
      · have hend' : (m == END_MAGIC) = false := Bool.eq_false_iff.mpr hend
        simp only [hend', Bool.false_eq_true, ite_false] at h
        by_cases hblk : (m == BLOCK_MAGIC) = true
        · simp only [hblk, ite_true] at h
          cases h32 : read32BE data (bit + 48) with
          | none => rw [h32] at h; cases h
          | some _ => rw [h32] at h; dsimp only at h; split_ifs at h <;> cases h
        · have hblk' : (m == BLOCK_MAGIC) = false := Bool.eq_false_iff.mpr hblk
          simp only [hblk', Bool.false_eq_true, ite_false] at h; cases h
  block_implies_magic := by
    intro data bit level endBit crc dec h
    unfold toyParseAndDecode at h
    cases hr : read48 data bit with
    | none => rw [hr] at h; cases h
    | some m =>
      rw [hr] at h
      dsimp only at h
      by_cases hend : (m == END_MAGIC) = true
      · simp only [hend, ite_true] at h
        cases h32 : read32BE data (bit + 48) with
        | none => rw [h32] at h; cases h
        | some _ => rw [h32] at h; cases h
      · have hend' : (m == END_MAGIC) = false := Bool.eq_false_iff.mpr hend
        simp only [hend', Bool.false_eq_true, ite_false] at h
        by_cases hblk : (m == BLOCK_MAGIC) = true
        · exact congrArg some (beq_iff_eq.mp hblk)
        · have hblk' : (m == BLOCK_MAGIC) = false := Bool.eq_false_iff.mpr hblk
          simp only [hblk', Bool.false_eq_true, ite_false] at h; cases h

/-- Encode a 48-bit magic to 6 big-endian bytes. -/
def magicToBytes (m : UInt64) : List UInt8 :=
  [UInt8.ofNat ((m.toNat / 2 ^ 40) % 256),
   UInt8.ofNat ((m.toNat / 2 ^ 32) % 256),
   UInt8.ofNat ((m.toNat / 2 ^ 24) % 256),
   UInt8.ofNat ((m.toNat / 2 ^ 16) % 256),
   UInt8.ofNat ((m.toNat / 2 ^ 8) % 256),
   UInt8.ofNat (m.toNat % 256)]

/-- Encode a 32-bit integer to 4 big-endian bytes. -/
def u32ToBytes (x : UInt32) : List UInt8 :=
  [UInt8.ofNat ((x.toNat / 2 ^ 24) % 256),
   UInt8.ofNat ((x.toNat / 2 ^ 16) % 256),
   UInt8.ofNat ((x.toNat / 2 ^ 8) % 256),
   UInt8.ofNat (x.toNat % 256)]

/-- Encode one concrete toy block (`BLOCK_MAGIC ++ crc ++ len ++ payload`). -/
def encodeToyBlock (payload : List UInt8) : List UInt8 × UInt32 :=
  let crc := toyCrc payload
  (magicToBytes BLOCK_MAGIC ++ u32ToBytes crc ++ [UInt8.ofNat payload.length] ++ payload, crc)

/-- Encode one concrete stream (`"BZh" ++ level ++ blocks ++ END_MAGIC ++ combinedCrc`). -/
def encodeToyStream (level : ℕ) (blocks : List (List UInt8)) : List UInt8 :=
  let hdr : List UInt8 := [0x42, 0x5A, 0x68, UInt8.ofNat (0x30 + level)]
  let encoded := blocks.map encodeToyBlock
  let combined := combineCrcs (encoded.map Prod.snd)
  hdr ++ (encoded.map Prod.fst).flatten ++ magicToBytes END_MAGIC ++ u32ToBytes combined

/-- Block 0's payload literally embeds a **false-positive `BLOCK_MAGIC`** (`"1AY&SY"`) inside
its uncompressed data! -/
def fpPayload0 : List UInt8 := [0x41] ++ magicToBytes BLOCK_MAGIC ++ [0x42]
def fpPayload1 : List UInt8 := [0x43, 0x44]
def fpPayload2 : List UInt8 := [0x45, 0x46, 0x47]

/-- Concatenated 2-stream witness (`BZh1` with embedded false-positive magic in block 0, followed
by `BZh9` with 1 block). -/
def concatFpStream : List UInt8 :=
  encodeToyStream 1 [fpPayload0, fpPayload1] ++ encodeToyStream 9 [fpPayload2]

/-- Construct the concrete `SpecPool` from `blockMagicsParallel` and `guessLevels` on `data`. -/
def mkToyPool (data : List UInt8) (workers : ℕ) : SpecPool toyOracle data :=
  let cands := blockMagicsParallel data workers
  let lvls := guessLevels data cands
  let pairs := cands.zip lvls
  { cands := cands
    results := fun bit =>
      match pairs.lookup bit with
      | none => none
      | some lvl =>
        match toyOracle.parseAndDecode data bit lvl with
        | .ok (.block endBit crc (.ok bytes)) => some ⟨endBit, lvl, bytes, crc⟩
        | _ => none
    pool_sound := by
      intro bit d hres
      cases hlu : pairs.lookup bit with
      | none => rw [hlu] at hres; cases hres
      | some lvl =>
        rw [hlu] at hres
        dsimp only at hres
        cases hdec : toyOracle.parseAndDecode data bit lvl with
        | error _ => rw [hdec] at hres; cases hres
        | ok item =>
          cases item with
          | endStream _ _ => rw [hdec] at hres; cases hres
          | block endBit crc dec =>
            cases dec with
            | error _ => rw [hdec] at hres; cases hres
            | ok bytes =>
              rw [hdec] at hres
              cases hres
              exact hdec }

/-! ### Kernel-Checked Concrete Differential Witnesses -/

private theorem toyOracle_endStream_of_reads (data : List UInt8) (bit level : ℕ) (stored : UInt32)
    (h1 : read48 data bit = some END_MAGIC)
    (h2 : read32BE data (bit + 48) = some stored) :
    toyOracle.parseAndDecode data bit level = .ok (.endStream stored (bit + 80)) := by
  change toyParseAndDecode data bit level = _
  unfold toyParseAndDecode
  simp only [h1, beq_self_eq_true, ite_true, h2]

/-- Witness 1: On the concatenated 2-stream input with an embedded false-positive `BLOCK_MAGIC`
inside block 0's payload:
- `blockMagicsParallel` finds all 4 magic occurrences (3 real blocks + 1 false positive at bit 128);
- `walkChain` skips the false positive and accepts directly with zero fallback;
- `seqDecode` and `pooledRecover` produce the exact concatenated output. -/
theorem witness_concat_false_positive :
    blockMagicsParallel concatFpStream 3 = [32, 128, 184, 400] ∧
    walkChain toyOracle concatFpStream (mkToyPool concatFpStream 3) =
      .accepted [fpPayload0, fpPayload1, fpPayload2] ∧
    seqDecode toyOracle concatFpStream = .ok (fpPayload0 ++ fpPayload1 ++ fpPayload2) ∧
    pooledRecover toyOracle concatFpStream (mkToyPool concatFpStream 3) =
      .ok (fpPayload0 ++ fpPayload1 ++ fpPayload2) := by
  have hcands : blockMagicsParallel concatFpStream 3 = [32, 128, 184, 400] := by decide
  have hwalk : walkChain toyOracle concatFpStream (mkToyPool concatFpStream 3) =
      .accepted [fpPayload0, fpPayload1, fpPayload2] := by
    have hlen : concatFpStream.length = 74 := by decide
    have hhdr1 : parseStreamHeader concatFpStream 0 = some 1 := by decide
    have hhdr2 : parseStreamHeader concatFpStream 46 = some 9 := by decide
    have hread32 : read48 concatFpStream 32 = some BLOCK_MAGIC := by decide
    have hread184 : read48 concatFpStream 184 = some BLOCK_MAGIC := by decide
    have hread288 : read48 concatFpStream 288 = some END_MAGIC := by decide
    have hread400 : read48 concatFpStream 400 = some BLOCK_MAGIC := by decide
    have hread512 : read48 concatFpStream 512 = some END_MAGIC := by decide
    have hres32 : (mkToyPool concatFpStream 3).results 32 =
        some ⟨184, 1, fpPayload0, toyCrc fpPayload0⟩ := by decide
    have hres184 : (mkToyPool concatFpStream 3).results 184 =
        some ⟨288, 1, fpPayload1, toyCrc fpPayload1⟩ := by decide
    have hres400 : (mkToyPool concatFpStream 3).results 400 =
        some ⟨512, 9, fpPayload2, toyCrc fpPayload2⟩ := by decide
    have hend288 : toyOracle.parseAndDecode concatFpStream 288 1 =
        .ok (.endStream (combineCrcs [toyCrc fpPayload0, toyCrc fpPayload1]) 368) :=
      toyOracle_endStream_of_reads concatFpStream 288 1 _ hread288 (by decide)
    have hend512 : toyOracle.parseAndDecode concatFpStream 512 9 =
        .ok (.endStream (combineCrcs [toyCrc fpPayload2]) 592) :=
      toyOracle_endStream_of_reads concatFpStream 512 9 _ hread512 (by decide)
    have hc1 : combineStep (combineStep 0 (toyCrc fpPayload0)) (toyCrc fpPayload1) =
        combineCrcs [toyCrc fpPayload0, toyCrc fpPayload1] := rfl
    have hc2 : combineStep 0 (toyCrc fpPayload2) = combineCrcs [toyCrc fpPayload2] := rfl
    have hne : (BLOCK_MAGIC == END_MAGIC) = false := by decide
    have hmem32 : 32 ∈ (mkToyPool concatFpStream 3).cands := by
      change 32 ∈ blockMagicsParallel concatFpStream 3; rw [hcands]; decide
    have hmem184 : 184 ∈ (mkToyPool concatFpStream 3).cands := by
      change 184 ∈ blockMagicsParallel concatFpStream 3; rw [hcands]; decide
    have hmem400 : 400 ∈ (mkToyPool concatFpStream 3).cands := by
      change 400 ∈ blockMagicsParallel concatFpStream 3; rw [hcands]; decide
    unfold walkChain
    -- Step 1: stream 1 header at bit 0 -> bit 32
    rw [walkChainAux]; simp only [hlen, hhdr1, Nat.zero_div, show (0 == 74) = false by decide,
      Bool.false_and, Bool.false_eq_true, ite_false, show 0 + 32 ≤ 8 * 74 by omega, ite_true]
    -- Step 2: block 0 at bit 32 -> bit 184 (false positive at bit 128 skipped!)
    rw [walkChainAux]; simp only [hread32, hne, Bool.false_eq_true, ite_false, beq_self_eq_true,
      ite_true, hmem32, hres32, hlen, show 1 = 1 ∧ 32 < 184 ∧ 184 ≤ 8 * 74 by omega]
    -- Step 3: block 1 at bit 184 -> bit 288
    rw [walkChainAux]; simp only [hread184, hne, Bool.false_eq_true, ite_false, beq_self_eq_true,
      ite_true, hmem184, hres184, hlen, show 1 = 1 ∧ 184 < 288 ∧ 288 ≤ 8 * 74 by omega]
    -- Step 4: END_MAGIC 1 at bit 288 -> alignByte 368 = 368
    rw [walkChainAux]; simp only [hread288, beq_self_eq_true, ite_true, hend288, hc1, hlen,
      show alignByte 368 = 368 by decide, show 288 < 368 ∧ 368 ≤ 8 * 74 by omega]
    -- Step 5: stream 2 header at bit 368 (byte 46) -> bit 400
    rw [walkChainAux]; simp only [hlen, show 368 / 8 = 46 by omega, hhdr2,
      show (46 == 74) = false by decide, Bool.false_and, Bool.false_eq_true, ite_false,
      show 368 + 32 ≤ 8 * 74 by omega, ite_true]
    -- Step 6: block 2 at bit 400 -> bit 512
    rw [walkChainAux]; simp only [hread400, hne, Bool.false_eq_true, ite_false, beq_self_eq_true,
      ite_true, hmem400, hres400, hlen, show 9 = 9 ∧ 400 < 512 ∧ 512 ≤ 8 * 74 by omega]
    -- Step 7: END_MAGIC 2 at bit 512 -> alignByte 592 = 592
    rw [walkChainAux]; simp only [hread512, beq_self_eq_true, ite_true, hend512, hc2, hlen,
      show alignByte 592 = 592 by decide, show 512 < 592 ∧ 592 ≤ 8 * 74 by omega]
    -- Step 8: EOF at bit 592 (byte 74)
    rw [walkChainAux]; simp only [hlen, show 592 / 8 = 74 by omega, beq_self_eq_true,
      Bool.not_false, Bool.and_self, ite_true]
    simp
  have hseq := (walkChain_accepted_eq_seq toyOracle concatFpStream (mkToyPool concatFpStream 3) _ hwalk).2
  have hflat : [fpPayload0, fpPayload1, fpPayload2].flatten = fpPayload0 ++ fpPayload1 ++ fpPayload2 := by
    simp [List.append_assoc]
  rw [hflat] at hseq
  refine ⟨hcands, hwalk, hseq, ?_⟩
  rw [pooledRecover_eq_seqDecode, hseq]

/-- Witness 2: Malformed-input exact `ErrorKind` parity (`Empty`, `NotBz2`, `TrailingData`)
across `seqDecode`, `pooledRecover`, and `streamFallback`. -/
theorem witness_malformed_parity :
    seqDecode toyOracle [] = .error ⟨.empty, none, some 0⟩ ∧
    seqDecode toyOracle [0x00, 0x01, 0x02, 0x03] = .error ⟨.notBz2, none, some 0⟩ ∧
    (let badTrail := encodeToyStream 1 [fpPayload1] ++ [0xFF]
     seqDecode toyOracle badTrail =
       .error ⟨.trailingData, none, some (8 * (encodeToyStream 1 [fpPayload1]).length)⟩ ∧
     pooledRecover toyOracle badTrail (mkToyPool badTrail 2) = seqDecode toyOracle badTrail ∧
     streamFallback toyOracle badTrail (mkToyPool badTrail 2) =
       (fpPayload1, some ⟨.trailingData, none, some (8 * (encodeToyStream 1 [fpPayload1]).length)⟩)) := by
  have hempty : seqDecode toyOracle [] = .error ⟨.empty, none, some 0⟩ := by
    unfold seqDecode seqDecodePrefix
    rw [seqDecodeAux]; simp
  have hnotbz2 : seqDecode toyOracle [0x00, 0x01, 0x02, 0x03] = .error ⟨.notBz2, none, some 0⟩ := by
    have hhdr : parseStreamHeader [0x00, 0x01, 0x02, 0x03] 0 = none := by decide
    unfold seqDecode seqDecodePrefix
    rw [seqDecodeAux]; simp [hhdr]
  refine ⟨hempty, hnotbz2, ?_⟩
  dsimp only
  set badTrail := encodeToyStream 1 [fpPayload1] ++ [0xFF]
  have hpref_len : (encodeToyStream 1 [fpPayload1]).length = 27 := by decide
  have hbt_len : badTrail.length = 28 := by decide
  have hhdr0 : parseStreamHeader badTrail 0 = some 1 := by decide
  have hhdr27 : parseStreamHeader badTrail 27 = none := by decide
  have hblk32 : toyOracle.parseAndDecode badTrail 32 1 =
      .ok (.block 136 (toyCrc fpPayload1) (.ok fpPayload1)) := by
    have h : (mkToyPool badTrail 2).results 32 =
        some ⟨136, 1, fpPayload1, toyCrc fpPayload1⟩ := by decide
    exact (mkToyPool badTrail 2).pool_sound 32 _ h
  have hend136 : toyOracle.parseAndDecode badTrail 136 1 =
      .ok (.endStream (combineStep 0 (toyCrc fpPayload1)) 216) :=
    toyOracle_endStream_of_reads badTrail 136 1 _ (by decide) (by decide)
  have hseqPfx : seqDecodePrefix toyOracle badTrail =
      ([fpPayload1], some ⟨.trailingData, none, some 216⟩) := by
    unfold seqDecodePrefix
    rw [seqDecodeAux]; simp only [hbt_len, hhdr0, Nat.zero_div,
      show (0 == 28) = false by decide, Bool.false_eq_true, ite_false,
      show 0 + 32 ≤ 8 * 28 by omega, ite_true]
    rw [seqDecodeAux]; simp only [hblk32, hbt_len, show 32 < 136 ∧ 136 ≤ 8 * 28 by omega]
    rw [seqDecodeAux]; simp only [hend136, beq_self_eq_true, ite_true, hbt_len,
      show alignByte 216 = 216 by decide, show 136 < 216 ∧ 216 ≤ 8 * 28 by omega]
    rw [seqDecodeAux]; simp only [hbt_len, show 216 / 8 = 27 by omega,
      show (27 == 28) = false by decide, Bool.false_eq_true, ite_false, hhdr27]
    simp
  have hseqDec : seqDecode toyOracle badTrail = .error ⟨.trailingData, none, some 216⟩ := by
    unfold seqDecode; rw [hseqPfx]
  rw [hpref_len]
  refine ⟨hseqDec, pooledRecover_eq_seqDecode toyOracle badTrail _, ?_⟩
  rw [streamFallback_eq_seqDecodePrefix, hseqPfx]
  simp

/-- Witness 3: Out-of-order `ReadyRing` completion with multiple simultaneous errors
(worker 2 fails before worker 1 fails before worker 0 succeeds) surfaces worker 0's bytes
followed by worker 1's earlier error (first-error-in-stream-order), and chunked reading with
schedule `[0, 1, 1, 5]` drains the exact same bytes and sticky error. -/
theorem witness_out_of_order_first_error_and_chunks :
    let e1 : BzError := ⟨.runUnfinished, some 1, some 200⟩
    let e2 : BzError := ⟨.blockCrc 1 2, some 2, some 400⟩
    let revSched : List (ℕ × BlockRes) := [(2, .error e2), (1, .error e1), (0, .ok [65, 66])]
    let drained := drainReady (insertAll (ReadyRing.empty 4) revSched) 0 3
    drained = ([[65, 66]], some e1) ∧
    (let r := runReadSchedule (ReaderState.ofStream drained.1 drained.2) [0, 1, 1, 5]
     r.1 = [65, 66] ∧ r.2.1 = some e1) := by
  dsimp only
  set e1 : BzError := ⟨.runUnfinished, some 1, some 200⟩
  set e2 : BzError := ⟨.blockCrc 1 2, some 2, some 400⟩
  set outcomes : List BlockRes := [.ok [65, 66], .error e1, .error e2]
  set revSched : List (ℕ × BlockRes) := [(2, .error e2), (1, .error e1), (0, .ok [65, 66])]
  have hperm : revSched.Perm (indexedOutcomes outcomes) := by
    change ([(2, Except.error e2), (1, Except.error e1), (0, Except.ok [65, 66])] : List (ℕ × BlockRes)).Perm
           [(0, Except.ok [65, 66]), (1, Except.error e1), (2, Except.error e2)]
    exact List.Perm.trans (List.Perm.swap _ _ _)
      (List.Perm.trans (List.Perm.cons _ (List.Perm.swap _ _ _)) (List.Perm.swap _ _ _))
  have hdrain : drainReady (insertAll (ReadyRing.empty 4) revSched) 0 3 = ([[65, 66]], some e1) := by
    simpa [outcomes, seqOutcomes] using drainReady_any_perm_eq_seq 4 outcomes revSched hperm
  refine ⟨hdrain, ?_⟩
  rw [hdrain]
  simp only [runReadSchedule, ReaderState.ofStream]
  rw [readStep]; simp only [beq_self_eq_true, ite_true]
  rw [readStep]; simp only [show (1 == 0) = false by decide, Bool.false_eq_true, ite_false]
  rw [readStep]; simp only [List.take, List.drop]
  rw [readStep]; simp only [List.take, List.drop]
  rw [readStep]; simp only [show (5 == 0) = false by decide, Bool.false_eq_true, ite_false]
  simp

/-- Witness 4: `wholeAssemble` across tiny piece/epoch boundaries (`piece = 2, first = 3`,
including an empty block) and `growToward` halving retry under an address-space ceiling. -/
theorem witness_whole_and_growToward :
    wholeAssemble 2 3 ⟨[], [[1, 2, 3, 4, 5], [], [6, 7, 8, 9]]⟩ [] =
      [1, 2, 3, 4, 5, 6, 7, 8, 9] ∧
    growToward 100 1000 (fun n => decide (n ≤ 150)) = some 128 ∧
    growToward 100 1000 (fun n => decide (n ≤ 99)) = none := by
  refine ⟨?_, ?_, ?_⟩
  · rw [wholeAssemble_blocks_eq_flatten]; rfl
  · (repeat (rw [growToward]; simp only [decide_eq_true_eq]; split_ifs <;> try omega)); decide
  · (repeat (rw [growToward]; simp only [decide_eq_true_eq]; split_ifs <;> try omega)); rfl

end LeanBwt.Parallel
