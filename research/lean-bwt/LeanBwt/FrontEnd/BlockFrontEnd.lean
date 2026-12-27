module

public import LeanBwt.FrontEnd.Huffman

/-!
# End-to-End bzip2 Block Front-End Specification, Composition, and Executable Verification

Composes the complete `mibz2` front-end pipeline:
1. Stream header parsing (`BZh[1-9]`, `src/stream.rs:116–139`),
2. Block header parsing (`BLOCK_MAGIC`/`END_MAGIC`, `blockCrc`, `randomised`, `origPtr`,
   `in_use` bitmap, `nGroups`, `nSel`, selector MTF, delta-coded Huffman code lengths,
   `src/block.rs:558–649`),
3. Huffman symbol group decoding with exact `overran`-first error precedence
   (`src/block.rs:656–706`, `src/lib.rs:1532–1537`, `src/stream.rs:160–162`),
4. MTF + bijective base-2 RLE2 decoding to both the BWT last column `L` and the CAP-127
   run stream `Runs` (`src/mtf.rs`, `src/runs.rs`, `src/lib.rs:585–636`),
5. Direct formal composition into `LeanBwt.invertBWT` (`LeanBwt/Inversion.lean`).

Also provides kernel-checked (`decide`) executable verification against real `bzip2`
streams (`"hello"`, `"banana"`, `"aaaaaaabbbbbbb"`, `"abracadabra"`, empty `""`) and
adversarial malformed-input vectors covering every front-end `ErrorKind`.
-/

@[expose] public section

namespace LeanBwt.FrontEnd

/-! ## 1. Stream Header (`BZh[1-9]`, `src/stream.rs:116–139`) -/

/-- Parse the 4-byte bzip2 stream header `BZh[1-9]` starting at `byteOffset`, matching
`src/stream.rs:116–139`. Returns `(level, nextBitPos)` where `level ∈ 1..=9` and
`nextBitPos = 8 * (byteOffset + 4)`. -/
def parseStreamHeader (data : List UInt8) (byteOffset : Nat := 0) (first : Bool := true) :
    Except ErrorKind (Nat × Nat) :=
  if byteOffset ≥ data.length then
    if first then Except.error ErrorKind.empty else Except.error ErrorKind.trailingData
  else if byteOffset + 4 > data.length then
    if first then Except.error ErrorKind.notBz2 else Except.error ErrorKind.trailingData
  else
    let b0 := (getByte data byteOffset).toNat
    let b1 := (getByte data (byteOffset + 1)).toNat
    let b2 := (getByte data (byteOffset + 2)).toNat
    let b3 := (getByte data (byteOffset + 3)).toNat
    if b0 = 0x42 ∧ b1 = 0x5A ∧ b2 = 0x68 ∧ 0x31 ≤ b3 ∧ b3 ≤ 0x39 then
      Except.ok (b3 - 0x30, 8 * (byteOffset + 4))
    else
      if first then Except.error ErrorKind.notBz2 else Except.error ErrorKind.trailingData

theorem parseStreamHeader_bounds (data : List UInt8) (byteOffset : Nat) (first : Bool)
    {level nextBit : Nat}
    (h : parseStreamHeader data byteOffset first = Except.ok (level, nextBit)) :
    1 ≤ level ∧ level ≤ 9 ∧ nextBit = 8 * (byteOffset + 4) ∧ nextBit ≤ 8 * data.length := by
  unfold parseStreamHeader at h
  split at h
  · split at h <;> cases h
  · split at h
    · split at h <;> cases h
    · next hge hlt =>
      dsimp only at h
      split at h
      · next hhdr =>
        simp only [Except.ok.injEq, Prod.mk.injEq] at h
        rcases h with ⟨rfl, rfl⟩
        omega
      · split at h <;> cases h

/-! ## 2. Code-Length Table Loop & Symbol Alphabet Bounds -/

/-- Length invariant for `readLengthsLoop`. -/
theorem readLengthsLoop_length (data : List UInt8) :
    ∀ rem pos curr lens pos' curr',
      readLengthsLoop data rem pos curr = Except.ok (lens, pos', curr') →
      lens.length = rem := by
  intro rem
  induction rem with
  | zero =>
    intro _ _ lens _ _ h
    simp only [readLengthsLoop, Except.ok.injEq, Prod.mk.injEq] at h
    rcases h with ⟨rfl, _, _⟩
    rfl
  | succ rem ih =>
    intro pos curr lens pos' curr' h
    unfold readLengthsLoop at h
    cases h1 : readOneLength data pos curr with
    | error e => rw [h1] at h; cases h
    | ok lp =>
      rcases lp with ⟨len, p1⟩
      rw [h1] at h
      dsimp only at h
      cases h2 : readLengthsLoop data rem p1 len with
      | error e => rw [h2] at h; cases h
      | ok res =>
        rcases res with ⟨rest, p2, c2⟩
        rw [h2] at h
        simp only [Except.ok.injEq, Prod.mk.injEq] at h
        rcases h with ⟨rfl, _, _⟩
        have hlen := ih p1 len rest p2 c2 h2
        simp [hlen]

theorem readLengthsRef_length (data : List UInt8) (pos alpha : Nat)
    {lens : List Nat} {pos' : Nat}
    (h : readLengthsRef data pos alpha = Except.ok (lens, pos')) :
    lens.length = alpha := by
  unfold readLengthsRef at h
  dsimp only at h
  cases h2 : readLengthsLoop data alpha (pos + 5) (readBits data pos 5) with
  | error e => rw [h2] at h; cases h
  | ok res =>
    rcases res with ⟨ls, p', c'⟩
    rw [h2] at h
    simp only [Except.ok.injEq, Prod.mk.injEq] at h
    rcases h with ⟨rfl, _⟩
    exact readLengthsLoop_length data alpha (pos + 5) (readBits data pos 5) ls p' c' h2

/-- Range invariant: every code length emitted by `readOneLengthFuel` lies in `1..=20`. -/
private theorem readOneLengthFuel_bounds (data : List UInt8) :
    ∀ fuel pos curr len pos',
      readOneLengthFuel data fuel pos curr = Except.ok (len, pos') →
      1 ≤ len ∧ len ≤ maxCodeLen := by
  intro fuel
  induction fuel with
  | zero => intro _ _ _ _ h; cases h
  | succ fuel ih =>
    intro pos curr len pos' h
    unfold readOneLengthFuel at h
    by_cases hbad : curr < 1 ∨ curr > maxCodeLen
    · simp only [hbad, ↓reduceIte] at h; cases h
    · simp only [hbad, ↓reduceIte] at h
      cases hb : bitAt data pos
      · simp only [hb, Bool.not_false, ↓reduceIte, Except.ok.injEq, Prod.mk.injEq] at h
        rcases h with ⟨rfl, _⟩
        omega
      · simp only [hb, Bool.not_true, Bool.false_eq_true, ↓reduceIte] at h
        by_cases hover : pos + 2 > 8 * data.length
        · simp only [hover, ↓reduceIte] at h; cases h
        · simp only [hover, ↓reduceIte] at h
          exact ih _ _ len pos' h

theorem readLengthsLoop_bounds (data : List UInt8) :
    ∀ rem pos curr lens pos' curr',
      readLengthsLoop data rem pos curr = Except.ok (lens, pos', curr') →
      ∀ l ∈ lens, 1 ≤ l ∧ l ≤ maxCodeLen := by
  intro rem
  induction rem with
  | zero =>
    intro _ _ lens _ _ h l hl
    simp only [readLengthsLoop, Except.ok.injEq, Prod.mk.injEq] at h
    rcases h with ⟨rfl, _, _⟩
    cases hl
  | succ rem ih =>
    intro pos curr lens pos' curr' h l hl
    unfold readLengthsLoop at h
    cases h1 : readOneLength data pos curr with
    | error e => rw [h1] at h; cases h
    | ok lp =>
      rcases lp with ⟨len, p1⟩
      rw [h1] at h
      dsimp only at h
      cases h2 : readLengthsLoop data rem p1 len with
      | error e => rw [h2] at h; cases h
      | ok res =>
        rcases res with ⟨rest, p2, c2⟩
        rw [h2] at h
        simp only [Except.ok.injEq, Prod.mk.injEq] at h
        rcases h with ⟨rfl, _, _⟩
        rcases List.mem_cons.mp hl with rfl | hrest
        · exact readOneLengthFuel_bounds data _ pos curr l p1 h1
        · exact ih p1 len rest p2 c2 h2 l hrest

theorem readLengthsRef_bounds (data : List UInt8) (pos alpha : Nat)
    {lens : List Nat} {pos' : Nat}
    (h : readLengthsRef data pos alpha = Except.ok (lens, pos')) :
    ∀ l ∈ lens, 1 ≤ l ∧ l ≤ maxCodeLen := by
  unfold readLengthsRef at h
  dsimp only at h
  cases h2 : readLengthsLoop data alpha (pos + 5) (readBits data pos 5) with
  | error e => rw [h2] at h; cases h
  | ok res =>
    rcases res with ⟨ls, p', c'⟩
    rw [h2] at h
    simp only [Except.ok.injEq, Prod.mk.injEq] at h
    rcases h with ⟨rfl, _⟩
    exact readLengthsLoop_bounds data alpha (pos + 5) (readBits data pos 5) ls p' c' h2

/-- Every symbol placed into `buildPerm lens` is strictly less than `lens.length`. -/
theorem buildPerm_mem_lt (lens : List Nat) {s : Nat} (hs : s ∈ buildPerm lens) :
    s < lens.length := by
  unfold buildPerm at hs
  rw [List.mem_flatMap] at hs
  rcases hs with ⟨_, _, hmem⟩
  rw [List.mem_filter] at hmem
  exact List.mem_range.mp hmem.1

/-- Every symbol emitted by `HuffTable.decodeSlow` belongs to `t.perm`. -/
theorem decodeSlow_mem_perm (t : HuffTable) (data : List UInt8) (pos : Nat)
    {s pos' : Nat} (h : t.decodeSlow data pos = Except.ok (s, pos')) :
    s ∈ t.perm := by
  have hloop : ∀ f z, t.decodeSlowLoop data pos f z = Except.ok (s, pos') → s ∈ t.perm := by
    intro f
    induction f with
    | zero => intro _ hl; cases hl
    | succ f ih =>
      intro z hl
      unfold HuffTable.decodeSlowLoop at hl
      split at hl
      · cases hl
      · dsimp only at hl
        split at hl
        · cases hs : t.symbolAt z (readBits data pos z) with
          | none => rw [hs] at hl; cases hl
          | some s' =>
            rw [hs] at hl
            simp only [Except.ok.injEq, Prod.mk.injEq] at hl
            rcases hl with ⟨rfl, _⟩
            unfold HuffTable.symbolAt at hs
            dsimp only at hs
            split at hs
            · exact List.mem_of_getElem? hs
            · cases hs
        · exact ih (z + 1) hl
  exact hloop (maxCodeLen + 1) t.minLen h

/-- Every symbol emitted by `decodeTableCount` belongs to `accRev` or `t.perm`. -/
theorem decodeTableCount_mem_perm (t : HuffTable) (data : List UInt8) :
    ∀ n pos accRev hit syms pos',
      decodeTableCount t data n pos accRev = Except.ok (hit, syms, pos') →
      ∀ s ∈ syms, s ∈ accRev ∨ s ∈ t.perm := by
  intro n
  induction n with
  | zero =>
    intro pos accRev hit syms pos' h s hs
    simp only [decodeTableCount, Except.ok.injEq, Prod.mk.injEq] at h
    rcases h with ⟨_, rfl, _⟩
    exact Or.inl (List.mem_reverse.mp hs)
  | succ n ih =>
    intro pos accRev hit syms pos' h s hs
    unfold decodeTableCount at h
    cases hd : t.decodeSlow data pos with
    | error e => rw [hd] at h; cases h
    | ok sp =>
      rcases sp with ⟨s0, p1⟩
      rw [hd] at h
      have hs0_perm := decodeSlow_mem_perm t data pos hd
      by_cases heob : s0 = t.eob
      · simp only [heob, ↓reduceIte, Except.ok.injEq, Prod.mk.injEq] at h
        rcases h with ⟨_, rfl, _⟩
        rw [List.mem_reverse, List.mem_cons] at hs
        rcases hs with rfl | hacc
        · exact Or.inr (heob ▸ hs0_perm)
        · exact Or.inl hacc
      · simp only [heob, ↓reduceIte] at h
        rcases ih p1 (s0 :: accRev) hit syms pos' h s hs with hacc | hperm
        · rcases List.mem_cons.mp hacc with rfl | hrest
          · exact Or.inr hs0_perm
          · exact Or.inl hrest
        · exact Or.inr hperm

/-- Every symbol emitted by `decodeGroupsRef` is strictly less than `alpha` whenever every
table in `tables` has `∀ s ∈ t.perm, s < alpha`, and the final bit offset is `≤ 8 * data.length`. -/
theorem decodeGroupsRef_spec (tables : List HuffTable) (data : List UInt8) (alpha : Nat)
    (htabs : ∀ t ∈ tables, ∀ s ∈ t.perm, s < alpha) :
    ∀ sels pos acc syms pos',
      (∀ s ∈ acc, s < alpha) →
      decodeGroupsRef tables data sels pos acc = Except.ok (syms, pos') →
      (∀ s ∈ syms, s < alpha) ∧ pos' ≤ 8 * data.length := by
  intro sels
  induction sels with
  | nil => intro _ _ _ _ _ h; cases h
  | cons g rest ih =>
    intro pos acc syms pos' hacc h
    unfold decodeGroupsRef at h
    cases hg : tables[g]? with
    | none => rw [hg] at h; cases h
    | some t =>
      rw [hg] at h
      dsimp only at h
      have ht_mem : t ∈ tables := List.mem_of_getElem? hg
      cases hd : decodeTableCount t data groupSize pos [] with
      | error e => rw [hd] at h; cases h
      | ok res =>
        rcases res with ⟨hit, grpSyms, p1⟩
        rw [hd] at h
        have hgrp_lt : ∀ s ∈ grpSyms, s < alpha := by
          intro s hs
          rcases decodeTableCount_mem_perm t data groupSize pos [] hit grpSyms p1 hd s hs with hnil | hperm
          · cases hnil
          · exact htabs t ht_mem s hperm
        have hacc' : ∀ s ∈ acc ++ grpSyms, s < alpha := by
          intro s hs
          rcases List.mem_append.mp hs with h1 | h2
          · exact hacc s h1
          · exact hgrp_lt s h2
        cases hit with
        | true =>
          by_cases hover : p1 > 8 * data.length
          · simp only [hover, ↓reduceIte] at h; cases h
          · simp only [hover, ↓reduceIte, Except.ok.injEq, Prod.mk.injEq] at h
            rcases h with ⟨rfl, rfl⟩
            exact ⟨hacc', by omega⟩
        | false =>
          by_cases hover : p1 > 8 * data.length
          · simp only [hover, ↓reduceIte] at h; cases h
          · simp only [hover, ↓reduceIte] at h
            exact ih p1 (acc ++ grpSyms) syms pos' hacc' h

/-- Read `rem` Huffman code-length tables of alphabet size `alpha`, matching `src/block.rs:629–637`. -/
def readAllTables (data : List UInt8) (alpha : Nat) :
    Nat → Nat → List HuffTable → Except ErrorKind (List HuffTable × Nat)
  | 0, pos, accRev => Except.ok (accRev.reverse, pos)
  | rem + 1, pos, accRev =>
    match readLengthsRef data pos alpha with
    | Except.error e => Except.error e
    | Except.ok (lens, pos') =>
      readAllTables data alpha rem pos' (HuffTable.ofLens lens :: accRev)

theorem readAllTables_spec (data : List UInt8) (alpha : Nat) :
    ∀ rem pos accRev tables pos',
      (∀ t ∈ accRev, t.alpha = alpha ∧ t.eob = alpha - 1 ∧ ∀ s ∈ t.perm, s < alpha) →
      readAllTables data alpha rem pos accRev = Except.ok (tables, pos') →
      ∀ t ∈ tables, t.alpha = alpha ∧ t.eob = alpha - 1 ∧ ∀ s ∈ t.perm, s < alpha := by
  intro rem
  induction rem with
  | zero =>
    intro pos accRev tables pos' hacc h t ht
    simp only [readAllTables, Except.ok.injEq, Prod.mk.injEq] at h
    rcases h with ⟨rfl, _⟩
    exact hacc t (List.mem_reverse.mp ht)
  | succ rem ih =>
    intro pos accRev tables pos' hacc h
    unfold readAllTables at h
    cases hr : readLengthsRef data pos alpha with
    | error e => rw [hr] at h; cases h
    | ok lp =>
      rcases lp with ⟨lens, p1⟩
      rw [hr] at h
      have hlen : lens.length = alpha := readLengthsRef_length data pos alpha hr
      apply ih p1 (HuffTable.ofLens lens :: accRev) tables pos' _ h
      intro t ht
      rcases List.mem_cons.mp ht with rfl | hrest
      · refine ⟨hlen, by simp [HuffTable.ofLens, hlen], ?_⟩
        intro s hs
        rw [← hlen]
        exact buildPerm_mem_lt lens hs
      · exact hacc t hrest

/-! ## 3. Full Block Header & Item Decoder (`src/block.rs:558–706`, `src/lib.rs:1532–1537`) -/

/-- Decoded bzip2 block header (`src/block.rs:558–649`). -/
structure BlockHeader where
  blockCrc : Nat
  origPtr : Nat
  seqToUnseq : List UInt8
  eob : Nat
  maxLen : Nat
  tables : List HuffTable
  selectors : List Nat
  deriving DecidableEq, Repr, BEq

/-- One parsed stream item at a block boundary (`src/block.rs:Item`). -/
inductive BlockItem where
  | endOfStream (combinedCrc : Nat) (nextBitPos : Nat)
  | block (header : BlockHeader) (syms : List Nat) (nextBitPos : Nat)
  deriving DecidableEq, Repr, BEq

/-- Raw block header parser returning `(result, cursorBitPos)` so callers can enforce
`mibz2`'s exact `overran`-first precedence (`src/lib.rs:1532–1535`, `src/stream.rs:160–162`). -/
def parseBlockHeaderRaw (data : List UInt8) (pos level : Nat) :
    Except ErrorKind (Sum (Nat × Nat) (BlockHeader × Nat)) × Nat :=
  let magic := readBits data pos 48
  let pos1 := pos + 48
  if magic = endMagic then
    let storedCrc := readBits data pos1 32
    (Except.ok (Sum.inl (storedCrc, pos1 + 32)), pos1 + 32)
  else if magic ≠ blockMagic then
    (Except.error ErrorKind.badBlockMagic, pos1)
  else
    let crc := readBits data pos1 32
    let pos2 := pos1 + 32
    if bitAt data pos2 then
      (Except.error ErrorKind.randomised, pos2 + 1)
    else
      let pos3 := pos2 + 1
      let origPtr := readBits data pos3 24
      let pos4 := pos3 + 24
      let maxLen := maxBlockLen level
      if origPtr > 10 + maxLen then
        (Except.error ErrorKind.badOrigPtr, pos4)
      else
        match decodeInUseBitmap data pos4 with
        | Except.error e =>
          -- `decodeInUseBitmap` advances at least 16 bits (`in_use16`)
          (Except.error e, pos4 + 16)
        | Except.ok (s2u, pos5) =>
          let alpha := s2u.length + 2
          let nGroups := readBits data pos5 3
          let pos6 := pos5 + 3
          if nGroups < minGroups ∨ nGroups > maxGroups then
            (Except.error ErrorKind.badGroups, pos6)
          else
            let nSel := readBits data pos6 15
            let pos7 := pos6 + 15
            if nSel < 1 then
              (Except.error ErrorKind.badSelectors, pos7)
            else
              match decodeSelectorsRef data pos7 nGroups nSel with
              | Except.error e => (Except.error e, pos7)
              | Except.ok (sels, pos8) =>
                match readAllTables data alpha nGroups pos8 [] with
                | Except.error e => (Except.error e, pos8)
                | Except.ok (tables, pos9) =>
                  let hdr : BlockHeader := {
                    blockCrc := crc
                    origPtr := origPtr
                    seqToUnseq := s2u
                    eob := alpha - 1
                    maxLen := maxLen
                    tables := tables
                    selectors := sels
                  }
                  (Except.ok (Sum.inr (hdr, pos9)), pos9)

/-- Exact reference block-item decoder matching `src/block.rs:656–706` + `src/lib.rs:1532–1537`
(including `overran`-first precedence when the cursor crosses `8 * data.length`). -/
def decodeBlockItemRef (data : List UInt8) (pos level : Nat) : Except ErrorKind BlockItem :=
  let (hdrRes, hdrPos) := parseBlockHeaderRaw data pos level
  if hdrPos > 8 * data.length then
    Except.error ErrorKind.truncated
  else
    match hdrRes with
    | Except.error e => Except.error e
    | Except.ok (Sum.inl (storedCrc, endPos)) =>
      Except.ok (BlockItem.endOfStream storedCrc endPos)
    | Except.ok (Sum.inr (hdr, symStart)) =>
      match decodeGroupsRef hdr.tables data hdr.selectors symStart [] with
      | Except.error e => Except.error e
      | Except.ok (syms, nextPos) =>
        if nextPos > 8 * data.length then
          Except.error ErrorKind.truncated
        else
          Except.ok (BlockItem.block hdr syms nextPos)

/-! ## 4. Complete Front-End to BWT Input & `LeanBwt.invertBWT` Composition -/

/-- Exact handoff contract from the front-end (`bits`, `block`, `huff`, `mtf`, `runs`)
to the BWT inversion backend (`LeanBwt.BWT`/`IET`/`Inversion`, Open/Cells/Fallback). -/
structure BwtBlockInput where
  blockCrc : Nat
  origPtr : Nat
  seqToUnseq : List UInt8
  columnL : List UInt8
  runs : List (UInt8 × Nat)
  nextBitPos : Nat
  deriving DecidableEq, Repr, BEq

/-- Top-level front-end item: either end-of-stream with stored combined CRC, or a fully
validated BWT block input carrying both `columnL` and its equivalent CAP-127 `runs`. -/
inductive BwtStreamItem where
  | endOfStream (combinedCrc : Nat) (nextBitPos : Nat)
  | block (input : BwtBlockInput)
  deriving DecidableEq, Repr, BEq

/-- Complete executable bzip2 front-end decoder for one item (`src/block.rs` + `src/huff.rs`
+ `src/mtf.rs` + `src/runs.rs` + `src/lib.rs:585–636`). -/
def decodeBlockToBwtInput (data : List UInt8) (pos level : Nat) : Except ErrorKind BwtStreamItem :=
  match decodeBlockItemRef data pos level with
  | Except.error e => Except.error e
  | Except.ok (BlockItem.endOfStream crc nextPos) =>
    Except.ok (BwtStreamItem.endOfStream crc nextPos)
  | Except.ok (BlockItem.block hdr syms nextPos) =>
    match decodeMtfRle2 hdr.seqToUnseq hdr.maxLen hdr.eob syms with
    | Except.error e => Except.error e
    | Except.ok colL =>
      if hdr.origPtr ≥ colL.length then
        Except.error ErrorKind.badOrigPtr
      else
        match decodeMtfRuns hdr.seqToUnseq hdr.maxLen hdr.eob syms with
        | Except.error e => Except.error e
        | Except.ok rs =>
          Except.ok (BwtStreamItem.block {
            blockCrc := hdr.blockCrc
            origPtr := hdr.origPtr
            seqToUnseq := hdr.seqToUnseq
            columnL := colL
            runs := rs
            nextBitPos := nextPos
          })

/-- Structural invariants guaranteed by `parseBlockHeaderRaw` on every accepted block header. -/
private theorem parseBlockHeaderRaw_block_spec (data : List UInt8) (pos level : Nat)
    {hdr : BlockHeader} {symStart hdrPos : Nat}
    (h : parseBlockHeaderRaw data pos level = (Except.ok (Sum.inr (hdr, symStart)), hdrPos)) :
    hdr.seqToUnseq.Pairwise (· < ·) ∧
    hdr.seqToUnseq.Nodup ∧
    1 ≤ hdr.seqToUnseq.length ∧
    hdr.seqToUnseq.length ≤ 256 ∧
    hdr.eob = hdr.seqToUnseq.length + 1 ∧
    hdr.maxLen = maxBlockLen level ∧
    (∀ t ∈ hdr.tables, ∀ s ∈ t.perm, s < hdr.seqToUnseq.length + 2) := by
  unfold parseBlockHeaderRaw at h
  dsimp only at h
  by_cases hm1 : readBits data pos 48 = endMagic
  · simp only [hm1, ↓reduceIte, Prod.mk.injEq] at h; cases h.1
  · simp only [hm1, ↓reduceIte] at h
    by_cases hm2 : readBits data pos 48 = blockMagic
    · simp only [hm2, ne_eq, not_true_eq_false, ↓reduceIte] at h
      cases hrand : bitAt data (pos + 48 + 32)
      · rw [hrand] at h
        simp only [Bool.false_eq_true, ↓reduceIte] at h
        by_cases hop : readBits data (pos + 48 + 32 + 1) 24 > 10 + maxBlockLen level
        · simp only [hop, ↓reduceIte, Prod.mk.injEq] at h; cases h.1
        · simp only [hop, ↓reduceIte] at h
          cases hiu : decodeInUseBitmap data (pos + 48 + 32 + 1 + 24) with
          | error e => rw [hiu] at h; simp only [Prod.mk.injEq] at h; cases h.1
          | ok sp =>
            rcases sp with ⟨s2u, pos5⟩
            rw [hiu] at h
            dsimp only at h
            by_cases hgrp : readBits data pos5 3 < minGroups ∨ readBits data pos5 3 > maxGroups
            · simp only [hgrp, ↓reduceIte, Prod.mk.injEq] at h; cases h.1
            · simp only [hgrp, ↓reduceIte] at h
              by_cases hsel0 : readBits data (pos5 + 3) 15 < 1
              · simp only [hsel0, ↓reduceIte, Prod.mk.injEq] at h; cases h.1
              · simp only [hsel0, ↓reduceIte] at h
                cases hsels : decodeSelectorsRef data (pos5 + 3 + 15) (readBits data pos5 3) (readBits data (pos5 + 3) 15) with
                | error e => rw [hsels] at h; simp only [Prod.mk.injEq] at h; cases h.1
                | ok sp8 =>
                  rcases sp8 with ⟨sels, pos8⟩
                  rw [hsels] at h
                  dsimp only at h
                  cases htabs : readAllTables data (s2u.length + 2) (readBits data pos5 3) pos8 [] with
                  | error e => rw [htabs] at h; simp only [Prod.mk.injEq] at h; cases h.1
                  | ok tp9 =>
                    rcases tp9 with ⟨tables, pos9⟩
                    rw [htabs] at h
                    simp only [Prod.mk.injEq, Except.ok.injEq, Sum.inr.injEq] at h
                    rcases h with ⟨⟨rfl, _⟩, _⟩
                    have hpw := decodeInUseBitmap_pairwise_lt data _ hiu
                    have hnd := decodeInUseBitmap_nodup data _ hiu
                    have ⟨hlo, hhi⟩ := decodeInUseBitmap_len_bounds data _ hiu
                    have htabSpec := readAllTables_spec data (s2u.length + 2)
                      (readBits data pos5 3) pos8 [] tables pos9 (by intro _ hm; cases hm) htabs
                    refine ⟨hpw, hnd, hlo, hhi, by dsimp only; omega, rfl, ?_⟩
                    intro t ht s hs
                    exact (htabSpec t ht).2.2 s hs
      · rw [hrand] at h
        simp only [↓reduceIte, Prod.mk.injEq] at h; cases h.1
    · simp only [hm2, ne_eq, not_false_eq_true, ↓reduceIte, Prod.mk.injEq] at h; cases h.1

/-- **Master Front-End Specification Theorem**:
Every block accepted by `decodeBlockToBwtInput data pos level` satisfies ALL structural,
bounds, run-equivalence, maximal-run, byte-count, and cursor invariants required by
downstream BWT inversion (`LeanBwt.BWT`/`IET`/`Inversion`, Open/Cells/Fallback):
1. `out.seqToUnseq` is strictly ascending and duplicate-free, with `1 ≤ length ≤ 256`;
2. `out.origPtr < out.columnL.length` and `out.columnL.length ≤ maxBlockLen level`;
3. `flattenRuns out.runs = out.columnL` with every run width in `1..=127` (`runCap`);
4. `RunsCapMaximal out.runs` (discharging `src/runs.rs`'s `injective` invariant automatically);
5. `runsByteCount out.runs b = byteCount out.columnL b` for every byte `b`;
6. `out.nextBitPos ≤ 8 * data.length` (no silent EOF overrun). -/
theorem decodeBlockToBwtInput_spec (data : List UInt8) (pos level : Nat)
    {out : BwtBlockInput}
    (h : decodeBlockToBwtInput data pos level = Except.ok (BwtStreamItem.block out)) :
    out.seqToUnseq.Pairwise (· < ·) ∧
    out.seqToUnseq.Nodup ∧
    1 ≤ out.seqToUnseq.length ∧
    out.seqToUnseq.length ≤ 256 ∧
    out.origPtr < out.columnL.length ∧
    out.columnL.length ≤ maxBlockLen level ∧
    flattenRuns out.runs = out.columnL ∧
    (∀ r ∈ out.runs, 1 ≤ r.2 ∧ r.2 ≤ runCap) ∧
    RunsCapMaximal out.runs ∧
    (∀ b : UInt8, runsByteCount out.runs b = byteCount out.columnL b) ∧
    out.nextBitPos ≤ 8 * data.length := by
  unfold decodeBlockToBwtInput at h
  cases hitem : decodeBlockItemRef data pos level with
  | error e => rw [hitem] at h; cases h
  | ok item =>
    rw [hitem] at h
    cases item with
    | endOfStream _ _ => cases h
    | block hdr syms nextPos =>
      dsimp only at h
      unfold decodeBlockItemRef at hitem
      cases hraw : parseBlockHeaderRaw data pos level with
      | mk hdrRes hdrPos =>
        rw [hraw] at hitem
        dsimp only at hitem
        by_cases hoverH : hdrPos > 8 * data.length
        · simp only [hoverH, ↓reduceIte] at hitem; cases hitem
        · simp only [hoverH, ↓reduceIte] at hitem
          cases hdrRes with
          | error e => cases hitem
          | ok sres =>
            cases sres with
            | inl _ => cases hitem
            | inr hp =>
              rcases hp with ⟨hdr', symStart⟩
              dsimp only at hitem
              cases hgrp : decodeGroupsRef hdr'.tables data hdr'.selectors symStart [] with
              | error e => rw [hgrp] at hitem; cases hitem
              | ok sp =>
                rcases sp with ⟨syms', nextPos'⟩
                rw [hgrp] at hitem
                dsimp only at hitem
                by_cases hoverS : nextPos' > 8 * data.length
                · simp only [hoverS, ↓reduceIte] at hitem; cases hitem
                · simp only [hoverS, ↓reduceIte, Except.ok.injEq, BlockItem.block.injEq] at hitem
                  rcases hitem with ⟨rfl, rfl, rfl⟩
                  have ⟨hpw, hnd, hlo, hhi, heob, hmaxLen, htabs⟩ :=
                    parseBlockHeaderRaw_block_spec data pos level hraw
                  have ⟨hsyms_lt, hpos_le⟩ :=
                    decodeGroupsRef_spec hdr'.tables data (hdr'.seqToUnseq.length + 2) htabs
                      hdr'.selectors symStart [] syms' nextPos' (by intro _ hm; cases hm) hgrp
                  have hsyms_le : ∀ s ∈ syms', s ≤ hdr'.eob := by
                    intro s hs; have := hsyms_lt s hs; omega
                  cases hmtf : decodeMtfRle2 hdr'.seqToUnseq hdr'.maxLen hdr'.eob syms' with
                  | error e => rw [hmtf] at h; cases h
                  | ok colL =>
                    rw [hmtf] at h
                    dsimp only at h
                    by_cases hop : hdr'.origPtr ≥ colL.length
                    · simp only [hop, ↓reduceIte] at h; cases h
                    · simp only [hop, ↓reduceIte] at h
                      cases hruns : decodeMtfRuns hdr'.seqToUnseq hdr'.maxLen hdr'.eob syms' with
                      | error e => rw [hruns] at h; cases h
                      | ok rs =>
                        rw [hruns] at h
                        simp only [Except.ok.injEq, BwtStreamItem.block.injEq] at h
                        subst h
                        have hcolLen := decodeMtfRle2_length_le hdr'.seqToUnseq hdr'.maxLen hdr'.eob syms' hmtf
                        have heqRuns := decodeMtfRuns_eq_decodeMtfRle2 hdr'.seqToUnseq hdr'.maxLen hdr'.eob syms'
                        rw [hruns, hmtf] at heqRuns
                        rcases heqRuns with ⟨hflat, hbounds⟩
                        have hcapMax := decodeMtfRuns_injective_maximal hdr'.seqToUnseq hdr'.maxLen hdr'.eob
                          syms' hnd heob hhi hsyms_le hruns
                        refine ⟨hpw, hnd, hlo, hhi, by dsimp only; omega, by dsimp only; omega,
                          hflat, hbounds, hcapMax, ?_, hpos_le⟩
                        intro b
                        rw [runsByteCount_eq_count_flatten rs b, hflat]

/-- **End-to-End Front-End to `LeanBwt.invertBWT` Composition Theorem**:
For any valid bzip2 block accepted by `decodeBlockToBwtInput`, composing its decoded
`(columnL, origPtr)` directly with `LeanBwt.invertBWT` equals the exact reference forward
`Ψ`-walk of `WordIET.ofColumn (columnFn out.columnL)` starting at `out.origPtr`. -/
theorem decodeBlockToBwtInput_invertBWT_eq_walk (data : List UInt8) (pos level : Nat)
    {out : BwtBlockInput}
    (h : decodeBlockToBwtInput data pos level = Except.ok (BwtStreamItem.block out)) :
    have horig : out.origPtr < out.columnL.length :=
      (decodeBlockToBwtInput_spec data pos level h).2.2.2.2.1
    have : NeZero out.columnL.length :=
      ⟨Nat.ne_of_gt (Nat.lt_of_le_of_lt (Nat.zero_le _) horig)⟩
    LeanBwt.invertBWT (columnFn out.columnL) ⟨out.origPtr, horig⟩ =
      fun j : Fin out.columnL.length =>
        columnFn out.columnL ((Tuple.sort (columnFn out.columnL))^[j.val + 1] ⟨out.origPtr, horig⟩) := by
  have horig : out.origPtr < out.columnL.length :=
    (decodeBlockToBwtInput_spec data pos level h).2.2.2.2.1
  exact mtfColumn_invertBWT_eq_walk out.columnL horig

/-- **End-to-End Front-End + Inverse BWT Exact Recovery Theorem**:
Whenever a decoded bzip2 block carries the BWT last column `bwtLast t` and primary index
`bwtOrigPtr t` of a non-empty pre-BWT (post-RLE1) block `t : Fin n → Fin 256`, passing the
front-end's output `(columnL, origPtr)` into `LeanBwt.invertBWT` recovers `t` byte for byte. -/
theorem decodeBlockToBwtInput_bwt_roundtrip (data : List UInt8) (pos level : Nat)
    {out : BwtBlockInput}
    (h : decodeBlockToBwtInput data pos level = Except.ok (BwtStreamItem.block out))
    {n : Nat} [NeZero n] (t : Fin n → Fin 256)
    (hlen : out.columnL.length = n)
    (hcol : ∀ i : Fin n, byteToFin (out.columnL[i.val]'(by omega)) = bwtLast t i)
    (hop : out.origPtr = (bwtOrigPtr t).val)
    (j : Fin n) :
    have horig : out.origPtr < out.columnL.length :=
      (decodeBlockToBwtInput_spec data pos level h).2.2.2.2.1
    have : NeZero out.columnL.length :=
      ⟨Nat.ne_of_gt (Nat.lt_of_le_of_lt (Nat.zero_le _) horig)⟩
    LeanBwt.invertBWT (columnFn out.columnL) ⟨out.origPtr, horig⟩ ⟨j.val, by omega⟩ = t j := by
  subst hlen
  have hfn : columnFn out.columnL = bwtLast t := by
    funext i
    exact hcol i
  have hfin : (⟨out.origPtr, (decodeBlockToBwtInput_spec data pos level h).2.2.2.2.1⟩ :
      Fin out.columnL.length) = bwtOrigPtr t := by
    ext; exact hop
  dsimp only
  rw [hfn, hfin]
  simpa using congrFun (LeanBwt.invertBWT_bwt t) j

/-! ## 5. Executable Verification Against Real `bzip2` Streams & Malformed Inputs -/

namespace TestVectors

/-- Convert a list of byte literals into `List UInt8`. -/
def bytes (xs : List Nat) : List UInt8 := xs.map UInt8.ofNat

/-- Real `bz2.compress(b"hello", compresslevel=1)` (41 bytes). -/
def bz2Hello : List UInt8 := bytes
  [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 25, 49, 101, 61, 0, 0, 0, 129, 0, 2,
   68, 160, 0, 33, 154, 104, 51, 77, 7, 51, 139, 185, 34, 156, 40, 72, 12, 152, 178, 158, 128]

/-- Real `bz2.compress(b"banana", compresslevel=1)` (39 bytes). -/
def bz2Banana : List UInt8 := bytes
  [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 239, 182, 236, 1, 0, 0, 1, 129, 0, 48,
   1, 32, 0, 48, 204, 12, 122, 136, 94, 46, 228, 138, 112, 161, 33, 223, 109, 216, 2]

/-- Real `bz2.compress(b"aaaaaaabbbbbbb", compresslevel=1)` (42 bytes; exercises RLE1 bytes). -/
def bz2Runs : List UInt8 := bytes
  [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 172, 6, 109, 208, 0, 0, 2, 193, 0, 8,
   0, 48, 0, 32, 0, 33, 143, 80, 102, 9, 11, 184, 187, 146, 41, 194, 132, 133, 96, 51, 110, 128]

/-- Real `bz2.compress(b"abracadabra", compresslevel=1)` (45 bytes). -/
def bz2Abracadabra : List UInt8 := bytes
  [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 35, 109, 75, 216, 0, 0, 1, 1, 128, 60,
   0, 16, 0, 32, 0, 48, 205, 0, 148, 122, 158, 165, 44, 132, 120, 187, 146, 41, 194,
   132, 129, 27, 106, 94, 192]

/-- Real `bz2.compress(b"", compresslevel=1)` (14 bytes). -/
def bz2Empty : List UInt8 := bytes
  [66, 90, 104, 49, 23, 114, 69, 56, 80, 144, 0, 0, 0, 0]

/-- Helper that parses the stream header, one block, and checks the immediately following EOS item. -/
def runSingleBlockStream (data : List UInt8) :
    Except ErrorKind (Nat × Nat × Nat × List UInt8 × List UInt8 × Bool) := do
  let (level, pos0) ← parseStreamHeader data 0 true
  match ← decodeBlockToBwtInput data pos0 level with
  | BwtStreamItem.endOfStream _ _ => Except.error ErrorKind.empty
  | BwtStreamItem.block blk =>
    match ← decodeBlockToBwtInput data blk.nextBitPos level with
    | BwtStreamItem.endOfStream eosCrc _ =>
      Except.ok (level, blk.origPtr, blk.blockCrc, blk.seqToUnseq, blk.columnL, eosCrc == blk.blockCrc)
    | BwtStreamItem.block _ => Except.error ErrorKind.trailingData

/-- Kernel-verified decode of real `bz2.compress(b"hello")`. -/
theorem test_bz2Hello :
    runSingleBlockStream bz2Hello =
      Except.ok (1, 1, 0x1931653d, bytes [101, 104, 108, 111], bytes [104, 111, 101, 108, 108], true) := rfl

/-- Kernel-verified decode of real `bz2.compress(b"banana")`. -/
theorem test_bz2Banana :
    runSingleBlockStream bz2Banana =
      Except.ok (1, 3, 0xefb6ec01, bytes [97, 98, 110], bytes [110, 110, 98, 97, 97, 97], true) := rfl

/-- Kernel-verified decode of real `bz2.compress(b"aaaaaaabbbbbbb")`. -/
theorem test_bz2Runs :
    runSingleBlockStream bz2Runs =
      Except.ok (1, 5, 0xac066dd0, bytes [3, 97, 98], bytes [98, 97, 97, 97, 97, 3, 98, 98, 98, 3], true) := rfl

/-- Kernel-verified decode of real `bz2.compress(b"abracadabra")`. -/
theorem test_bz2Abracadabra :
    runSingleBlockStream bz2Abracadabra =
      Except.ok (1, 2, 0x236d4bd8, bytes [97, 98, 99, 100, 114],
        bytes [114, 100, 97, 114, 99, 97, 97, 97, 97, 98, 98], true) := rfl

/-- Kernel-verified decode of real empty bzip2 stream `bz2.compress(b"")`. -/
theorem test_bz2Empty :
    (do
      let (level, pos0) ← parseStreamHeader bz2Empty 0 true
      decodeBlockToBwtInput bz2Empty pos0 level) =
    Except.ok (BwtStreamItem.endOfStream 0 112) := rfl

/-! ### Malformed-Input Error-Semantics Vectors -/

theorem test_err_empty :
    parseStreamHeader [] 0 true = Except.error ErrorKind.empty := rfl

theorem test_err_notBz2 :
    parseStreamHeader (bytes [0x42, 0x5A, 0x68, 0x30]) 0 true = Except.error ErrorKind.notBz2 := rfl

theorem test_err_trailingData :
    parseStreamHeader (bytes [0x00, 0x01, 0x02, 0x03]) 0 false = Except.error ErrorKind.trailingData := rfl

/-- Truncated stream after `BZh1` triggers `overran`-first precedence → `truncated` (not `badBlockMagic`). -/
theorem test_err_truncated_magic :
    decodeBlockToBwtInput (bytes [66, 90, 104, 49, 49, 65]) 32 1 =
      Except.error ErrorKind.truncated := rfl

/-- Full 6-byte wrong magic with plenty of trailing bytes → `badBlockMagic`. -/
theorem test_err_badBlockMagic :
    decodeBlockToBwtInput (bytes [66, 90, 104, 49, 0, 0, 0, 0, 0, 0, 0, 0]) 32 1 =
      Except.error ErrorKind.badBlockMagic := rfl

/-- Block header with `randomised = 1` bit set → `randomised`. -/
theorem test_err_randomised :
    let d := bytes [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 0, 0, 0, 0, 0x80, 0, 0, 0]
    decodeBlockToBwtInput d 32 1 = Except.error ErrorKind.randomised := rfl

/-- Block header with `origPtr = 0x7FFFFF > 10 + 100000` → `badOrigPtr` (header check). -/
theorem test_err_badOrigPtr_header :
    let d := bytes [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 0, 0, 0, 0, 0x7F, 0xFF, 0xFF, 0, 0, 0]
    decodeBlockToBwtInput d 32 1 = Except.error ErrorKind.badOrigPtr := rfl

/-- Block header with `in_use16 = 0` → `noSymbols`. -/
theorem test_err_noSymbols :
    let d := bytes [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    decodeBlockToBwtInput d 32 1 = Except.error ErrorKind.noSymbols := rfl

/-- Block header with 1 byte in use (`0x8000`, `0x8000`) and `nGroups = 1 < 2` → `badGroups`. -/
theorem test_err_badGroups :
    let d := bytes [49, 65, 89, 38, 83, 89, 0, 0, 0, 0, 0, 0, 0, 0x40, 0x00, 0x40, 0x00, 0x10, 0, 0]
    decodeBlockToBwtInput d 0 1 = Except.error ErrorKind.badGroups := rfl

/-- Block header with `nGroups = 2` and `nSel = 0 < 1` → `badSelectors`. -/
theorem test_err_badSelectors :
    let d := bytes [49, 65, 89, 38, 83, 89, 0, 0, 0, 0, 0, 0, 0, 0x40, 0x00, 0x40, 0x00, 0x20, 0, 0, 0]
    decodeBlockToBwtInput d 0 1 = Except.error ErrorKind.badSelectors := rfl

/-- Selector unary run `>= nGroups` → `badSelector`. -/
theorem test_err_badSelector :
    decodeSelectorsRef (bytes [0xFF, 0xFF]) 0 2 1 = Except.error ErrorKind.badSelector := rfl

/-- Code length delta stepping to `0` (or `21`) → `badCodeLength`. -/
theorem test_err_badCodeLength :
    readLengthsRef (bytes [0x0E, 0x00]) 0 3 = Except.error ErrorKind.badCodeLength := rfl

/-- Unmapped prefix in incomplete Huffman table → `badHuffmanCode`. -/
theorem test_err_badHuffmanCode :
    (HuffTable.ofLens [2, 2]).decodeSlow (bytes [0xC0]) 0 = Except.error ErrorKind.badHuffmanCode := rfl

/-- Running out of selectors before EOB → `selectorOverrun`. -/
theorem test_err_selectorOverrun :
    decodeGroupsRef [HuffTable.ofLens [1, 1]] (bytes [0x00, 0x00]) [] 0 [] =
      Except.error ErrorKind.selectorOverrun := rfl

/-- RLE2 run exceeding `weight >= 2^21` (22 consecutive `RUNA` symbols) → `runTooLong`. -/
theorem test_err_runTooLong :
    decodeMtfRle2 (bytes [65]) 100000 2 (List.replicate 22 0) =
      Except.error ErrorKind.runTooLong := rfl

/-- Decoded block exceeding `maxLen` → `blockTooLong`. -/
theorem test_err_blockTooLong :
    decodeMtfRle2 (bytes [65]) 2 2 [1, 1, 2] = Except.error ErrorKind.blockTooLong := rfl

/-- Real `bz2Hello` with `origPtr` mutated from `1` to `5` (`>= L.length = 5`, but `<= 10 + 100000`) → post-MTF `badOrigPtr`. -/
theorem test_err_badOrigPtr_postMtf :
    let mutated := bz2Hello.set 16 (UInt8.ofNat 2)
    decodeBlockToBwtInput mutated 32 1 = Except.error ErrorKind.badOrigPtr := rfl

end TestVectors

end LeanBwt.FrontEnd
