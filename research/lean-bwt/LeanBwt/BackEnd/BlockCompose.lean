module

public import LeanBwt.Inversion
public import LeanBwt.BackEnd.Error
public import LeanBwt.BackEnd.Rle1
public import LeanBwt.BackEnd.Crc32

/-!
# End-to-End Single-Block Composition: BWT Inversion + RLE1 + CRC-32/BZIP2

This module formally composes the existing `LeanBwt` BWT / `WordIET` / first-return /
inversion theorems (`LeanBwt.BWT`, `LeanBwt.Inversion`) with the concrete RLE1 and
CRC-32/BZIP2 back-end models (`LeanBwt.BackEnd.Rle1`, `LeanBwt.BackEnd.Crc32`),
matching every block-finishing and validation path shipped in `src/lib.rs` and `src/block.rs`:

1. **`finishBlock` (`src/lib.rs:finish`, `decode_block`)**:
   applies `unrle` to the BWT-inverted byte list, computes CRC-32/BZIP2, and checks
   `computed == stored` (returning `ErrorKind.runUnfinished` or `ErrorKind.blockCrc` on failure).
2. **Equivalence of all shipped finishing implementations**:
   - `finishBlockSliced` (slice-by-16/8/1 LUT CRC, `src/crc.rs:76-107`);
   - `finishBlockClmul` (4-lane 512-bit CLMUL/PMULL CRC, `src/crc.rs:136-235`);
   - `finishBlockInPlaceTiled` (`unrle_in_place` + arbitrary tile-size CRC folding,
     mirroring `decode_owned`'s 64 KiB tiles in `src/lib.rs:582-620`);
   - `finishBlockCleanFastPath` (fused clean-RLE1 quartet filter skipping RLE1 expansion
     when `!hasRle1Quartet`, mirroring `src/crc.rs:try_update_clean_rle1_with`).
3. **Block header / pre-inversion guards (`src/block.rs:132-160`, `src/lib.rs:514-567`)**:
   explicit `Randomised` and `BadOrigPtr` (both `orig_ptr > 10 + max_len` and `orig_ptr >= n`,
   including empty `n = 0`) validation semantics.
4. **End-to-End Single-Block Roundtrip Theorems**:
   - **Full-elimination (`invertBWT`) roundtrip**: for any non-empty `raw : List UInt8`,
     encoding via `rle1Encode` → `bwtLast` / `bwtOrigPtr` → `invertBWT` → `finishBlock`
     recovers `.ok raw`.
   - **Open retained-prefix (`tourReadout`) roundtrip**: for any `S : WordIET UInt8 ι`
     representing `(lf (bwtLast t), bwtLast t)` on `[0, m)` meeting `bwtOrigPtr t`'s orbit,
     `tourReadout` composed with `finishBlock` recovers `.ok raw`.
   - **Partial-elimination (`elimToPrefix target`) roundtrip**: for any prefix retention
     threshold `target : Nat`, partial elimination composed with `tourReadout` and
     `finishBlock` recovers `.ok raw`.
-/

@[expose] public section

namespace LeanBwt.BackEnd

/-! ## 1. `LinearOrder UInt8` Bridge (for composing `UInt8` blocks with `LeanBwt.BWT`) -/

/-- `UInt8` inherits a linear order from its canonical `toNat : UInt8 → Nat` embedding. -/
instance instLinearOrderUInt8 : LinearOrder UInt8 :=
  LinearOrder.lift' UInt8.toNat (fun _ _ h => UInt8.eq_of_toBitVec_eq (BitVec.eq_of_toNat_eq h))

/-! ## 2. Block Finishing Paths (`src/lib.rs:finish`, `decode_owned`, clean-RLE1 fast path) -/

/-- Canonical block finisher (`src/lib.rs:finish`):
expand RLE1, compute CRC-32/BZIP2, and verify against the block header's stored CRC. -/
def finishBlock (inverted : List UInt8) (storedCrc : UInt32) : Except ErrorKind (List UInt8) :=
  match unrle inverted with
  | .error e => .error e
  | .ok raw =>
    let computed := crc32Bitwise raw
    if computed == storedCrc then
      .ok raw
    else
      .error (.blockCrc storedCrc computed)

/-- Slice-by-16/8/1 block finisher (`src/crc.rs:76-107`). -/
def finishBlockSliced (inverted : List UInt8) (storedCrc : UInt32) : Except ErrorKind (List UInt8) :=
  match unrleScalarFrom inverted 0 with
  | .error e => .error e
  | .ok raw =>
    let computed := crc32Sliced raw
    if computed == storedCrc then
      .ok raw
    else
      .error (.blockCrc storedCrc computed)

/-- 4-lane CLMUL/PMULL block finisher (`src/crc.rs:136-235`). -/
def finishBlockClmul (inverted : List UInt8) (storedCrc : UInt32) : Except ErrorKind (List UInt8) :=
  match unrle inverted with
  | .error e => .error e
  | .ok raw =>
    let computed := crcFinalize (clmulUpdate crcInit raw)
    if computed == storedCrc then
      .ok raw
    else
      .error (.blockCrc storedCrc computed)

/-- Partition a list into fixed-size tiles of `tileSize` bytes (modeling the 64 KiB
CRC tiling loop in `src/lib.rs:582-620`). -/
def chunkList (tileSize : Nat) (xs : List UInt8) : List (List UInt8) :=
  if _h : tileSize = 0 then
    if xs.isEmpty then [] else [xs]
  else if _hne : xs.isEmpty then
    []
  else
    xs.take tileSize :: chunkList tileSize (xs.drop tileSize)
termination_by xs.length
decreasing_by
  have hpos : 0 < xs.length := by
    cases xs with
    | nil => simp at _hne
    | cons _ _ => simp
  simp only [List.length_drop]
  omega

theorem chunkList_flatten (tileSize : Nat) (xs : List UInt8) :
    (chunkList tileSize xs).flatten = xs := by
  induction hn : xs.length using Nat.strong_induction_on generalizing xs with
  | _ n ih =>
    rw [chunkList.eq_def]
    by_cases ht : tileSize = 0
    · simp only [ht, ↓reduceDIte]
      cases xs <;> simp
    · simp only [ht, ↓reduceDIte]
      cases xs with
      | nil => simp
      | cons x rest =>
        simp only [List.isEmpty_cons, Bool.false_eq_true, ↓reduceDIte, List.flatten_cons]
        have hlt : ((x :: rest).drop tileSize).length < n := by
          simp only [List.length_drop, List.length_cons] at hn ⊢; omega
        rw [ih _ hlt _ rfl, List.take_append_drop]

/-- In-place shifted RLE1 + tiled CRC block finisher (`src/lib.rs:decode_owned`, `src/rle.rs:unrle_in_place`). -/
def finishBlockInPlaceTiled (tileSize : Nat) (inverted : List UInt8) (storedCrc : UInt32) :
    Except ErrorKind (List UInt8) :=
  match unrleInPlace inverted with
  | .error e => .error e
  | .ok raw =>
    let crcState := (chunkList tileSize raw).foldl crcUpdateSliced crcInit
    let computed := crcFinalize crcState
    if computed == storedCrc then
      .ok raw
    else
      .error (.blockCrc storedCrc computed)

/-- Clean-RLE1 fast-path block finisher (`src/crc.rs:try_update_clean_rle1_with`):
when `inverted` contains no 4-equal-byte quartet, skip RLE1 expansion completely and
verify CRC directly on `inverted`; otherwise fall back to `finishBlock`. -/
def finishBlockCleanFastPath (inverted : List UInt8) (storedCrc : UInt32) :
    Except ErrorKind (List UInt8) :=
  if !hasRle1Quartet inverted then
    let computed := crcFinalize (clmulUpdate crcInit inverted)
    if computed == storedCrc then
      .ok inverted
    else
      .error (.blockCrc storedCrc computed)
  else
    finishBlock inverted storedCrc

/-- **Equivalence: Slice-by-16/8/1 + scalar RLE1 finisher equals canonical `finishBlock`**. -/
theorem finishBlockSliced_eq (inverted : List UInt8) (storedCrc : UInt32) :
    finishBlockSliced inverted storedCrc = finishBlock inverted storedCrc := by
  unfold finishBlockSliced finishBlock
  rw [unrleScalarFrom_zero]
  cases unrle inverted with
  | error e => rfl
  | ok raw => simp only [crc32Sliced_eq_bitwise]

/-- **Equivalence: 4-lane CLMUL/PMULL finisher equals canonical `finishBlock`**. -/
theorem finishBlockClmul_eq (inverted : List UInt8) (storedCrc : UInt32) :
    finishBlockClmul inverted storedCrc = finishBlock inverted storedCrc := by
  unfold finishBlockClmul finishBlock
  cases unrle inverted with
  | error e => rfl
  | ok raw => simp only [clmulUpdate_eq_bitwise, crc32Bitwise]; rfl

/-- **Equivalence: `unrle_in_place` + tiled CRC finisher (`decode_owned`) equals `finishBlock`**. -/
theorem finishBlockInPlaceTiled_eq (tileSize : Nat) (inverted : List UInt8) (storedCrc : UInt32) :
    finishBlockInPlaceTiled tileSize inverted storedCrc = finishBlock inverted storedCrc := by
  unfold finishBlockInPlaceTiled finishBlock
  rw [unrleInPlace_eq_unrle]
  cases unrle inverted with
  | error e => rfl
  | ok raw =>
    have hfold : (chunkList tileSize raw).foldl crcUpdateSliced crcInit =
        crcUpdateBitwise crcInit raw := by
      have hfn : crcUpdateSliced = crcUpdateBitwise := by
        funext s bs; exact crcUpdateSliced_eq_bitwise s bs
      rw [hfn, crcUpdateBitwise_flatten, chunkList_flatten]
    simp only [hfold, crc32Bitwise]; rfl

/-- **Equivalence: Clean-RLE1 fast path (`try_update_clean_rle1_with`) equals `finishBlock`**. -/
theorem finishBlockCleanFastPath_eq (inverted : List UInt8) (storedCrc : UInt32) :
    finishBlockCleanFastPath inverted storedCrc = finishBlock inverted storedCrc := by
  unfold finishBlockCleanFastPath
  cases hq : hasRle1Quartet inverted with
  | true => simp
  | false =>
    simp only [Bool.not_false, ↓reduceIte]
    unfold finishBlock
    rw [unrle_of_not_hasRle1Quartet inverted hq, clmulUpdate_eq_bitwise]
    rfl

/-! ## 3. Block Header Validation and Inversion Dispatch (`src/block.rs`, `src/lib.rs`) -/

/-- Decoded front-end block payload handed from the bitstream / Huffman / MTF / RLE2
front-end into the BWT inversion + RLE1 + CRC back-end. -/
structure BlockInput where
  level : Nat
  storedCrc : UInt32
  randomised : Bool
  origPtr : Nat
  bwtColumn : List UInt8
  deriving DecidableEq, Repr

/-- Convert a list `xs` to a function `Fin xs.length → UInt8`. -/
def listToFin (xs : List UInt8) : Fin xs.length → UInt8 :=
  fun i => xs[i.val]

theorem ofFn_listToFin (xs : List UInt8) : List.ofFn (listToFin xs) = xs := by
  apply List.ext_getElem
  · simp
  · intro i h1 h2
    simp [listToFin]

/-- Full single-block back-end decoder (`src/block.rs:132-160`, `src/lib.rs:decode_block`):
1. Reject `randomised = true` (`ErrorKind.randomised`).
2. Reject header-level `origPtr > 10 + maxBlockLen level` (`ErrorKind.badOrigPtr`).
3. Reject post-MTF `origPtr ≥ bwtColumn.length` (`ErrorKind.badOrigPtr`, including `n = 0`).
4. Invert BWT via `LeanBwt.invertBWT`.
5. Expand RLE1 and verify CRC-32/BZIP2 via `finishBlock`. -/
noncomputable def decodeBlockFull (blk : BlockInput) : Except ErrorKind (List UInt8) :=
  if blk.randomised then
    .error .randomised
  else if blk.origPtr > 10 + maxBlockLen blk.level then
    .error .badOrigPtr
  else if h : blk.origPtr < blk.bwtColumn.length then
    let L := listToFin blk.bwtColumn
    let inv := List.ofFn (LeanBwt.invertBWT L ⟨blk.origPtr, h⟩)
    finishBlock inv blk.storedCrc
  else
    .error .badOrigPtr

theorem decodeBlockFull_randomised (blk : BlockInput) (hr : blk.randomised = true) :
    decodeBlockFull blk = .error .randomised := by
  simp [decodeBlockFull, hr]

theorem decodeBlockFull_badOrigPtr_empty (blk : BlockInput)
    (hr : blk.randomised = false) (he : blk.bwtColumn = []) :
    decodeBlockFull blk = .error .badOrigPtr := by
  unfold decodeBlockFull
  simp only [hr, Bool.false_eq_true, ↓reduceIte, he, List.length_nil, Nat.not_lt_zero, ↓reduceDIte]
  split_ifs <;> rfl

theorem decodeBlockFull_badOrigPtr_ge (blk : BlockInput)
    (hr : blk.randomised = false) (hge : blk.bwtColumn.length ≤ blk.origPtr) :
    decodeBlockFull blk = .error .badOrigPtr := by
  unfold decodeBlockFull
  have hnot : ¬(blk.origPtr < blk.bwtColumn.length) := by omega
  simp only [hr, Bool.false_eq_true, ↓reduceIte, hnot, ↓reduceDIte]
  split_ifs <;> rfl

theorem decodeBlockFull_crc_mismatch (blk : BlockInput) (raw : List UInt8)
    (hr : blk.randomised = false)
    (hmax : blk.origPtr ≤ 10 + maxBlockLen blk.level)
    (hlt : blk.origPtr < blk.bwtColumn.length)
    (hunrle : unrle (List.ofFn (LeanBwt.invertBWT (listToFin blk.bwtColumn) ⟨blk.origPtr, hlt⟩)) = .ok raw)
    (hne : crc32Bitwise raw ≠ blk.storedCrc) :
    decodeBlockFull blk = .error (.blockCrc blk.storedCrc (crc32Bitwise raw)) := by
  unfold decodeBlockFull finishBlock
  have hnotmax : ¬(blk.origPtr > 10 + maxBlockLen blk.level) := by omega
  simp only [hr, Bool.false_eq_true, ↓reduceIte, hnotmax, hlt, ↓reduceDIte, hunrle]
  have hbeq : (crc32Bitwise raw == blk.storedCrc) = false := beq_false_of_ne hne
  simp [hbeq]

theorem decodeBlockFull_runUnfinished (blk : BlockInput)
    (hr : blk.randomised = false)
    (hmax : blk.origPtr ≤ 10 + maxBlockLen blk.level)
    (hlt : blk.origPtr < blk.bwtColumn.length)
    (herr : unrle (List.ofFn (LeanBwt.invertBWT (listToFin blk.bwtColumn) ⟨blk.origPtr, hlt⟩)) = .error .runUnfinished) :
    decodeBlockFull blk = .error .runUnfinished := by
  unfold decodeBlockFull finishBlock
  have hnotmax : ¬(blk.origPtr > 10 + maxBlockLen blk.level) := by omega
  simp only [hr, Bool.false_eq_true, ↓reduceIte, hnotmax, hlt, ↓reduceDIte, herr]

/-! ## 4. End-to-End Single-Block Roundtrip Theorems -/

theorem rle1Encode_ne_nil (raw : List UInt8) (hne : raw ≠ []) :
    rle1Encode raw ≠ [] := by
  intro hnil
  have h := unrle_rle1Encode raw
  rw [hnil] at h
  simp [unrle] at h
  exact hne h

/-- Construct the canonical BWT-encoded `BlockInput` from a non-empty raw block `raw` at
compression level `level` (requiring `rle1Encode raw` fits within `10 + maxBlockLen level`,
which is always true for valid bzip2 blocks whose post-RLE1 length is `≤ 100_000 * level`). -/
noncomputable def encodeBlockForBwt (level : Nat) (raw : List UInt8) (hne : raw ≠ []) :
    BlockInput :=
  let tList := rle1Encode raw
  have hpos : 0 < tList.length := List.length_pos_of_ne_nil (rle1Encode_ne_nil raw hne)
  haveI : NeZero tList.length := ⟨Nat.ne_of_gt hpos⟩
  let t : Fin tList.length → UInt8 := listToFin tList
  { level := level
    storedCrc := crc32Bitwise raw
    randomised := false
    origPtr := (LeanBwt.bwtOrigPtr t).val
    bwtColumn := List.ofFn (LeanBwt.bwtLast t) }

/-- **End-to-End Single-Block Roundtrip Theorem (Full Elimination `invertBWT`)**:
for any non-empty raw block `raw` whose RLE1-encoded length fits in `10 + maxBlockLen level`,
encoding via `rle1Encode` → `bwtLast`/`bwtOrigPtr` → `crc32Bitwise` and decoding via
`decodeBlockFull` (`invertBWT` → `unrle` → CRC check) recovers `.ok raw` identically. -/
theorem decodeBlockFull_encodeBlock (level : Nat) (raw : List UInt8) (hne : raw ≠ [])
    (hfit : (rle1Encode raw).length ≤ 10 + maxBlockLen level) :
    decodeBlockFull (encodeBlockForBwt level raw hne) = .ok raw := by
  unfold encodeBlockForBwt decodeBlockFull
  dsimp only
  set tList := rle1Encode raw
  have hpos : 0 < tList.length := List.length_pos_of_ne_nil (rle1Encode_ne_nil raw hne)
  have : NeZero tList.length := ⟨Nat.ne_of_gt hpos⟩
  set t : Fin tList.length → UInt8 := listToFin tList
  have hlt : (LeanBwt.bwtOrigPtr t).val < (List.ofFn (LeanBwt.bwtLast t)).length := by
    simp only [List.length_ofFn]
    exact (LeanBwt.bwtOrigPtr t).isLt
  have hmax : ¬((LeanBwt.bwtOrigPtr t).val > 10 + maxBlockLen level) := by
    have := (LeanBwt.bwtOrigPtr t).isLt
    omega
  have hinv : List.ofFn (LeanBwt.invertBWT (listToFin (List.ofFn (LeanBwt.bwtLast t)))
      ⟨(LeanBwt.bwtOrigPtr t).val, hlt⟩) = tList := by
    have hwalk : ∀ (j : Fin (List.ofFn (LeanBwt.bwtLast t)).length),
        LeanBwt.invertBWT (listToFin (List.ofFn (LeanBwt.bwtLast t)))
          ⟨(LeanBwt.bwtOrigPtr t).val, hlt⟩ j =
        t ⟨j.val, by simpa using j.isLt⟩ := by
      intro j
      have hlen : (List.ofFn (LeanBwt.bwtLast t)).length = tList.length := List.length_ofFn
      have hheq : ∀ (m : Nat) (hm : m = tList.length)
          (L' : Fin m → UInt8) (hL' : ∀ i : Fin m, L' i = LeanBwt.bwtLast t ⟨i.val, hm ▸ i.isLt⟩)
          (p' : Fin m) (hp' : p'.val = (LeanBwt.bwtOrigPtr t).val)
          (j' : Fin m),
          LeanBwt.invertBWT L' p' j' = t ⟨j'.val, hm ▸ j'.isLt⟩ := by
        intro m hm
        subst hm
        intro L' hL' p' hp' j'
        have hLeq : L' = LeanBwt.bwtLast t := funext (fun i => hL' i)
        have hpeq : p' = LeanBwt.bwtOrigPtr t := Fin.ext hp'
        subst hLeq; subst hpeq
        exact congrFun (LeanBwt.invertBWT_bwt t) j'
      exact hheq _ hlen (listToFin (List.ofFn (LeanBwt.bwtLast t)))
        (fun i => by simp [listToFin]) ⟨(LeanBwt.bwtOrigPtr t).val, hlt⟩ rfl j
    apply List.ext_getElem
    · simp
    · intro i h1 h2
      simp only [List.getElem_ofFn]
      rw [hwalk ⟨i, by simpa using h1⟩]
      rfl
  dsimp only [t, tList] at hmax hlt hinv
  simp only [Bool.false_eq_true, ↓reduceIte, hmax, hlt, ↓reduceDIte]
  rw [hinv]
  unfold finishBlock
  rw [unrle_rle1Encode raw]
  simp

/-- **End-to-End Single-Block Roundtrip Theorem (Open Retained-Prefix `tourReadout`)**:
for any non-empty raw block `raw` (`t = listToFin (rle1Encode raw)`) and ANY `WordIET` state `S`
representing `(lf (bwtLast t), bwtLast t)` on a retained prefix `[0, m)` that meets
`bwtOrigPtr t`'s orbit (modeling mibz2's Open algorithm stopping at any prefix width `m`),
composing `tourReadout` with `finishBlock` (or equivalently `finishBlockInPlaceTiled`,
`finishBlockSliced`, `finishBlockClmul`, `finishBlockCleanFastPath`) recovers `.ok raw`. -/
theorem finishBlock_tourReadout_bwt {ι : Type*} [DecidableEq ι]
    (raw : List UInt8) (hne : raw ≠ [])
    (S : LeanBwt.WordIET UInt8 ι) :
    let tList := rle1Encode raw
    have hpos : 0 < tList.length := List.length_pos_of_ne_nil (rle1Encode_ne_nil raw hne)
    have : NeZero tList.length := ⟨Nat.ne_of_gt hpos⟩
    let t : Fin tList.length → UInt8 := listToFin tList
    S.Represents (LeanBwt.lf (LeanBwt.bwtLast t)) (LeanBwt.bwtLast t) →
    (∀ a ∈ S.top, 0 < (S.word a).length) →
    ∀ (hmeet : ∃ k : ℕ, ((Tuple.sort (LeanBwt.bwtLast t))^[k] (LeanBwt.bwtOrigPtr t)).val < S.totalWidth),
      finishBlock
        (LeanBwt.tourReadout S
          (LeanBwt.startRow (LeanBwt.lf (LeanBwt.bwtLast t)) S.totalWidth (LeanBwt.bwtOrigPtr t) hmeet).val
          (LeanBwt.startOffset (LeanBwt.lf (LeanBwt.bwtLast t)) S.totalWidth (LeanBwt.bwtOrigPtr t) hmeet)
          tList.length)
        (crc32Bitwise raw) = .ok raw := by
  intro tList hpos _ t hrep hw hmeet
  rw [LeanBwt.tourReadout_bwt hrep hw hmeet]
  change finishBlock (List.ofFn (listToFin (rle1Encode raw))) (crc32Bitwise raw) = .ok raw
  rw [ofFn_listToFin]
  unfold finishBlock
  rw [unrle_rle1Encode raw]
  simp

/-- **End-to-End Single-Block Roundtrip Theorem (Arbitrary Partial Elimination `elimToPrefix target`)**:
for any non-empty raw block `raw` and any retained-prefix threshold `target : Nat`,
running `elimToPrefix target` on `WordIET.ofColumn (bwtLast t)` from `(bwtOrigPtr t, 0)`
and composing `tourReadout` with `finishBlockInPlaceTiled` recovers `.ok raw`. -/
theorem finishBlockInPlaceTiled_elimToPrefix_bwt (tileSize target : Nat)
    (raw : List UInt8) (hne : raw ≠ []) :
    let tList := rle1Encode raw
    have hpos : 0 < tList.length := List.length_pos_of_ne_nil (rle1Encode_ne_nil raw hne)
    have : NeZero tList.length := ⟨Nat.ne_of_gt hpos⟩
    let t : Fin tList.length → UInt8 := listToFin tList
    let L := LeanBwt.bwtLast t
    let origPtr := LeanBwt.bwtOrigPtr t
    let hp : origPtr.val < (LeanBwt.WordIET.ofColumn L).totalWidth := by
      rw [LeanBwt.WordIET.ofColumn_totalWidth]; exact origPtr.isLt
    let res := LeanBwt.elimToPrefix target (LeanBwt.WordIET.ofColumn L)
      (LeanBwt.WordIET.ofColumn_wellFormed L) origPtr.val 0 hp
    finishBlockInPlaceTiled tileSize (LeanBwt.tourReadout res.1 res.2.1 res.2.2 tList.length)
      (crc32Bitwise raw) = .ok raw := by
  intro tList hpos _ t L origPtr hp res
  rw [finishBlockInPlaceTiled_eq]
  have hspec := LeanBwt.elimToPrefix_spec target
    (LeanBwt.WordIET.ofColumn_represents L)
    (fun _ => LeanBwt.WordIET.ofColumn_word_pos L)
    hp
    (by rw [LeanBwt.WordIET.ofColumn_wordAt L origPtr]; exact Nat.zero_lt_one)
    (rfl : (LeanBwt.lf L)^[0] origPtr = origPtr)
  obtain ⟨hrep, hw, hp', hr', hq'⟩ := hspec
  have hwalk := LeanBwt.tourReadout_eq_walk hrep hw hp' hr' hq'
  have hEq : LeanBwt.tourReadout res.1 res.2.1 res.2.2 tList.length = List.ofFn t := by
    rw [hwalk]
    congr 1
    funext j
    exact LeanBwt.bwtLast_iterate_psi_origPtr t j
  rw [hEq, ofFn_listToFin]
  unfold finishBlock
  rw [unrle_rle1Encode raw]
  simp

end LeanBwt.BackEnd
