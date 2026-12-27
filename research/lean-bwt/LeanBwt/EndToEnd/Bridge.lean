module

public import LeanBwt.Bzip2.Error
public import LeanBwt.Bzip2.Order
public import LeanBwt.FrontEnd.BlockFrontEnd
public import LeanBwt.CellsLanes
public import LeanBwt.Parallel
public import LeanBwt.BackEnd
public import LeanBwt.Routes
public import LeanBwt.Settlement

/-!
# End-to-End Seam Bridges Across All Six Lean Bzip2 Tranches

Connects the six independently verified Lean tranches into one coherent executable and
mathematical foundation with zero abstract gaps:

1. **Bit-reader & framing unification (`FrontEnd` ↔ `BackEnd` ↔ `Parallel`)**:
   - Exact equality of MSB-first bit readers (`FrontEnd.bitAt`/`readBits`,
     `BackEnd.readBitAt`/`readBitsAt`/`readMagic48`/`readU32BeBits`/`readU24BeBits`,
     `Parallel.getBit`/`readBitsNat`/`read48`) on every in-bounds bit window.
   - Definitional equality of byte-alignment (`BackEnd.alignToByte = Parallel.alignByte`),
     combined-CRC folding (`BackEnd.combineStep = Parallel.combineStep`,
     `BackEnd.combineCrcs = Parallel.combineCrcs`), and stream-header parsing
     (`BackEnd.parseHeaderLevel` ↔ `Parallel.parseStreamHeader`).
2. **Settlement ↔ BackEnd RLE1 & CRC-32/BZIP2 unification**:
   - Exact equality `Settlement.crc32 = BackEnd.crc32Bitwise` and
     `Settlement.unrleRef` ↔ `BackEnd.unrle` (lifting `RleError.runUnfinished ↦ ErrorKind.runUnfinished`).
   - Exact equivalence of `Settlement.resolveSettleOutcome` (+ stored-CRC check) with
     `BackEnd.finishBlock` on every valid and malformed block.
3. **Concrete `BackEnd.BodyParseOutcome` instantiation (`parseFrontEndBody`)**:
   - Instantiates `BackEnd.Stream`'s pluggable `parseBody` directly with the executable
     `FrontEnd` decoder (`decodeInUseBitmap`, `decodeSelectorsRef`, `readAllTables`,
     `decodeGroupsRef`, `decodeMtfRle2`).
   - Proves strict positive bit consumption (`34 ≤ bodyBits`, `pos4 + bodyBits ≤ 8 * data.length`)
     and exact agreement of `BackEnd.parseBitstreamItem parseFrontEndBody` with
     `FrontEnd.decodeBlockToBwtInput` (including exact `nextBitPos` consumption).
4. **Single-block unification across ALL shipped BWT inversion & finishing routes**:
   - Concrete executable `decodeBlockExecutable` (`Routes.walkPlain` + `BackEnd.finishBlock`),
     proved equal to `BackEnd.decodeBlockFull` on every `BlockInput`.
   - Unified equivalence proving `BackEnd.decodeBlockFull`, `decodeBlockExecutable`, every
     `Routes.ShippedRoute`, every `CellsLanes.ShippedEngine` (with concrete non-vacuous
     `EngineFastPaths`), `Parallel.openInvertBWT`/`fallbackInvertBWT`, every `BackEnd.finishBlock*`
     variant (`Sliced`, `Clmul`, `InPlaceTiled`, `CleanFastPath`), and `Settlement.PageSettlement`
     (`settleChunks`/`resolveSettleOutcome`/`finishViaSettlement`) all yield the exact same
     `Except ErrorKind (List UInt8)`.
-/

@[expose] public section

namespace LeanBwt.EndToEnd

open LeanBwt.Bzip2

/-! ## 1. Bit-Reader and Framing Unification (`FrontEnd` ↔ `BackEnd` ↔ `Parallel`) -/

theorem frontEnd_getByte_eq_getD (data : List UInt8) (idx : Nat) :
    FrontEnd.getByte data idx = data.getD idx 0 := by
  unfold FrontEnd.getByte
  simp [List.getD_eq_getElem?_getD]

theorem frontEnd_bitAt_eq_parallel_getBit_ne_zero (data : List UInt8) (pos : Nat) :
    FrontEnd.bitAt data pos = (Parallel.getBit data pos != 0) := by
  unfold FrontEnd.bitAt Parallel.getBit
  rw [frontEnd_getByte_eq_getD]
  have htb : ∀ (n k : Nat), n.testBit k = (((n >>> k) &&& 1) != 0) := by
    intro n k
    rw [Nat.testBit_eq_decide_div_mod_eq, Nat.shiftRight_eq_div_pow, Nat.and_one_is_mod]
    cases h : (n / 2 ^ k) % 2 with
    | zero => rfl
    | succ m =>
      have hlt : (n / 2 ^ k) % 2 < 2 := Nat.mod_lt _ (by decide)
      have hm : m = 0 := by omega
      subst hm
      rfl
  exact htb (data.getD (pos / 8) 0).toNat (7 - pos % 8)

theorem parallel_getBit_eq_frontEnd_bitAt (data : List UInt8) (pos : Nat) :
    Parallel.getBit data pos = if FrontEnd.bitAt data pos then 1 else 0 := by
  rw [frontEnd_bitAt_eq_parallel_getBit_ne_zero]
  have hlt := Parallel.getBit_lt_two data pos
  cases h : Parallel.getBit data pos with
  | zero => rfl
  | succ m =>
    have hm : m = 0 := by omega
    subst hm
    rfl

/-- Exact equality between `Parallel.readBitsNat` and `FrontEnd.readBits` on every bit window. -/
theorem parallel_readBitsNat_eq_frontEnd_readBits (data : List UInt8) (bit k : Nat) :
    Parallel.readBitsNat data bit k = FrontEnd.readBits data bit k := by
  induction k with
  | zero => rfl
  | succ k ih =>
    simp only [Parallel.readBitsNat, FrontEnd.readBits, ih, parallel_getBit_eq_frontEnd_bitAt]

/-- Exact agreement of `BackEnd.readBitAt` and `FrontEnd.bitAt` whenever `bit < 8 * data.length`. -/
theorem backEnd_readBitAt_eq_frontEnd_bitAt (data : List UInt8) (bit : Nat)
    (h : bit < 8 * data.length) :
    BackEnd.readBitAt data bit = some (FrontEnd.bitAt data bit) := by
  unfold BackEnd.readBitAt FrontEnd.bitAt
  rw [frontEnd_getByte_eq_getD]
  have hidx : bit / 8 < data.length := by omega
  simp only [List.getElem?_eq_getElem hidx, List.getD_eq_getElem?_getD, Option.getD_some,
    Option.some.injEq]
  rfl

private theorem uint64_ofNat_toNat_eq {n : Nat} (hn : n < 2 ^ 64) :
    (UInt64.ofNat n).toNat = n := by
  rw [UInt64.toNat_ofNat']
  exact Nat.mod_eq_of_lt hn

private theorem uint32_ofNat_toNat_eq {n : Nat} (hn : n < 2 ^ 32) :
    (UInt32.ofNat n).toNat = n := by
  rw [UInt32.toNat_ofNat']
  exact Nat.mod_eq_of_lt hn

private theorem ui64_shl_or_toNat (b : Bool) (count : Nat) (rest : UInt64)
    (hc : count < 64) (hr : rest.toNat < 2 ^ count) :
    (((if b then (1 : UInt64) else 0) <<< UInt64.ofNat count) ||| rest).toNat =
      (if b then 1 else 0) * 2 ^ count + rest.toNat := by
  cases b with
  | false =>
    simp only [Bool.false_eq_true, ↓reduceIte, Nat.zero_mul, Nat.zero_add]
    have h0 : ((0 : UInt64) <<< UInt64.ofNat count) = 0 := by
      apply UInt64.eq_of_toBitVec_eq
      simp
    simp [h0]
  | true =>
    simp only [↓reduceIte, Nat.one_mul]
    have hpow_lt : 2 ^ count < 2 ^ 64 := Nat.pow_lt_pow_right (by omega) hc
    have hc2 : count < 2 ^ 64 := lt_trans Nat.lt_two_pow_self hpow_lt
    have hmod : (UInt64.ofNat count).toNat % 64 = count := by
      rw [uint64_ofNat_toNat_eq hc2, Nat.mod_eq_of_lt hc]
    have hshl : ((1 : UInt64) <<< UInt64.ofNat count).toNat = 2 ^ count := by
      rw [UInt64.toNat_shiftLeft, hmod]
      change (1 <<< count) % 2 ^ 64 = 2 ^ count
      rw [Nat.shiftLeft_eq, Nat.one_mul, Nat.mod_eq_of_lt hpow_lt]
    rw [UInt64.toNat_or, hshl]
    apply Nat.eq_of_testBit_eq
    intro j
    rw [Nat.testBit_or, Nat.testBit_two_pow]
    have hadd : (2 ^ count + rest.toNat).testBit j =
        (if j < count then rest.toNat.testBit j else (1 : Nat).testBit (j - count)) := by
      rw [show 2 ^ count + rest.toNat = 2 ^ count * 1 + rest.toNat by omega]
      exact Nat.testBit_two_pow_mul_add (a := 1) (b := rest.toNat) hr j
    rw [hadd]
    by_cases hj : j < count
    · have hne : count ≠ j := by omega
      simp [hj, hne]
    · have hr0 : rest.toNat.testBit j = false := by
        have hlt2 : rest.toNat < 2 ^ j :=
          lt_of_lt_of_le hr (Nat.pow_le_pow_right (by omega) (by omega))
        rw [Nat.testBit_eq_decide_div_mod_eq, Nat.div_eq_of_lt hlt2]; rfl
      simp only [hj, ↓reduceIte, hr0, Bool.or_false]
      by_cases heq : count = j
      · subst heq; simp
      · have hpos : j - count ≠ 0 := by omega
        have h1 : (1 : Nat).testBit (j - count) = false := by
          rw [Nat.testBit_eq_decide_div_mod_eq]
          have hpow2 : 1 < 2 ^ (j - count) := by
            have : 1 ≤ j - count := by omega
            calc 1 < 2 ^ 1 := by decide
              _ ≤ 2 ^ (j - count) := Nat.pow_le_pow_right (by omega) this
          rw [Nat.div_eq_of_lt hpow2]; rfl
        simp [heq, h1]

/-- Exact agreement of `BackEnd.readBitsAt` and `FrontEnd.readBits` whenever `bit + count ≤ 8 * data.length`
and `count ≤ 64`. -/
theorem backEnd_readBitsAt_eq_frontEnd_readBits (data : List UInt8) (bit count : Nat)
    (hfit : bit + count ≤ 8 * data.length) (hc : count ≤ 64) :
    BackEnd.readBitsAt data bit count = some (UInt64.ofNat (FrontEnd.readBits data bit count)) := by
  induction count generalizing bit with
  | zero => rfl
  | succ count ih =>
    simp only [BackEnd.readBitsAt]
    rw [backEnd_readBitAt_eq_frontEnd_bitAt data bit (by omega)]
    rw [ih (bit + 1) (by omega) (by omega)]
    dsimp only
    congr 1
    apply UInt64.eq_of_toBitVec_eq
    apply BitVec.eq_of_toNat_eq
    change (((if FrontEnd.bitAt data bit then (1 : UInt64) else 0) <<< UInt64.ofNat count) |||
      UInt64.ofNat (FrontEnd.readBits data (bit + 1) count)).toNat =
      (UInt64.ofNat (FrontEnd.readBits data bit (count + 1))).toNat
    have hlt_rest : FrontEnd.readBits data (bit + 1) count < 2 ^ count :=
      FrontEnd.readBits_lt data (bit + 1) count
    have hpow_lt : 2 ^ count < 2 ^ 64 := Nat.pow_lt_pow_right (by omega) (by omega)
    have hrest_toNat : (UInt64.ofNat (FrontEnd.readBits data (bit + 1) count)).toNat =
        FrontEnd.readBits data (bit + 1) count :=
      uint64_ofNat_toNat_eq (lt_trans hlt_rest hpow_lt)
    rw [ui64_shl_or_toNat _ count _ (by omega) (by rw [hrest_toNat]; exact hlt_rest), hrest_toNat]
    have hlt_full : FrontEnd.readBits data bit (count + 1) < 2 ^ 64 :=
      lt_of_lt_of_le (FrontEnd.readBits_lt data bit (count + 1)) (Nat.pow_le_pow_right (by omega) hc)
    rw [uint64_ofNat_toNat_eq hlt_full, FrontEnd.readBits_succ_left data bit count]

/-- Exact equality between `Parallel.read48` and `BackEnd.readMagic48` on ALL inputs and bit offsets. -/
theorem parallel_read48_eq_backEnd_readMagic48 (data : List UInt8) (bit : Nat) :
    Parallel.read48 data bit = BackEnd.readMagic48 data bit := by
  unfold Parallel.read48 BackEnd.readMagic48
  by_cases hfit : bit + 48 ≤ 8 * data.length
  · simp only [hfit, ↓reduceIte]
    rw [parallel_readBitsNat_eq_frontEnd_readBits,
        backEnd_readBitsAt_eq_frontEnd_readBits data bit 48 hfit (by decide)]
  · simp only [hfit, ↓reduceIte]
    cases hr : BackEnd.readBitsAt data bit 48 with
    | none => rfl
    | some v =>
      have hsome : (BackEnd.readBitsAt data bit 48).isSome = true := by simp [hr]
      have hiff := (BackEnd.readBitsAt_isSome_iff data bit 48).mp hsome
      omega

theorem backEnd_readU32BeBits_eq_frontEnd (data : List UInt8) (bit : Nat)
    (hfit : bit + 32 ≤ 8 * data.length) :
    BackEnd.readU32BeBits data bit = some (UInt32.ofNat (FrontEnd.readBits data bit 32)) := by
  unfold BackEnd.readU32BeBits
  rw [backEnd_readBitsAt_eq_frontEnd_readBits data bit 32 hfit (by decide)]
  simp only [Option.map_some, Option.some.injEq]
  have hlt : FrontEnd.readBits data bit 32 < 2 ^ 32 := FrontEnd.readBits_lt data bit 32
  apply UInt32.eq_of_toBitVec_eq
  apply BitVec.eq_of_toNat_eq
  change (UInt64.ofNat (FrontEnd.readBits data bit 32)).toNat % 2 ^ 32 =
    (UInt32.ofNat (FrontEnd.readBits data bit 32)).toNat
  rw [uint64_ofNat_toNat_eq (lt_trans hlt (by decide)),
      uint32_ofNat_toNat_eq hlt, Nat.mod_eq_of_lt hlt]

theorem backEnd_readU24BeBits_eq_frontEnd (data : List UInt8) (bit : Nat)
    (hfit : bit + 24 ≤ 8 * data.length) :
    BackEnd.readU24BeBits data bit = some (FrontEnd.readBits data bit 24) := by
  unfold BackEnd.readU24BeBits
  rw [backEnd_readBitsAt_eq_frontEnd_readBits data bit 24 hfit (by decide)]
  simp only [Option.map_some, Option.some.injEq]
  have hlt : FrontEnd.readBits data bit 24 < 2 ^ 24 := FrontEnd.readBits_lt data bit 24
  exact uint64_ofNat_toNat_eq (lt_trans hlt (by decide))

theorem backEnd_alignToByte_eq_parallel_alignByte (bit : Nat) :
    BackEnd.alignToByte bit = Parallel.alignByte bit := rfl

theorem backEnd_combineStep_eq_parallel_combineStep (a b : UInt32) :
    BackEnd.combineStep a b = Parallel.combineStep a b := rfl

theorem backEnd_combineCrcs_eq_parallel_combineCrcs (crcs : List UInt32) :
    BackEnd.combineCrcs crcs = Parallel.combineCrcs crcs := rfl

theorem backEnd_parseHeaderLevel_eq_parallel_parseStreamHeader (data : List UInt8) (byteOff : Nat) :
    BackEnd.parseHeaderLevel (data.drop byteOff) = Parallel.parseStreamHeader data byteOff := by
  unfold Parallel.parseStreamHeader
  by_cases hlen : byteOff + 4 ≤ data.length
  · simp only [hlen, ↓reduceIte]
    have h0 : byteOff < data.length := by omega
    have h1 : byteOff + 1 < data.length := by omega
    have h2 : byteOff + 2 < data.length := by omega
    have h3 : byteOff + 3 < data.length := by omega
    have hdrop : data.drop byteOff =
        data[byteOff] :: data[byteOff + 1] :: data[byteOff + 2] :: data[byteOff + 3] ::
          data.drop (byteOff + 4) := by
      rw [List.drop_eq_getElem_cons h0, List.drop_eq_getElem_cons h1,
          List.drop_eq_getElem_cons h2, List.drop_eq_getElem_cons h3]
    rw [hdrop]
    simp only [List.getD_eq_getElem?_getD,
      List.getElem?_eq_getElem h0, List.getElem?_eq_getElem h1,
      List.getElem?_eq_getElem h2, List.getElem?_eq_getElem h3, Option.getD_some]
    generalize data[byteOff] = x0
    generalize data[byteOff + 1] = x1
    generalize data[byteOff + 2] = x2
    generalize data[byteOff + 3] = x3
    by_cases hb0 : x0 = 0x42
    · subst hb0
      by_cases hb1 : x1 = 0x5A
      · subst hb1
        by_cases hb2 : x2 = 0x68
        · subst hb2
          simp only [BackEnd.parseHeaderLevel, beq_self_eq_true, Bool.true_and, UInt8.le_iff_toNat_le]
          change (if 49 ≤ x3.toNat ∧ x3.toNat ≤ 57 then some (x3.toNat - 48) else none) =
            (if (decide (49 ≤ x3.toNat) && decide (x3.toNat ≤ 57)) = true
              then some (x3.toNat - 48) else none)
          by_cases hlo : 49 ≤ x3.toNat <;> by_cases hhi : x3.toNat ≤ 57 <;> simp [hlo, hhi]
        · have hb2' : (x2 == 0x68) = false := beq_false_of_ne hb2
          simp [BackEnd.parseHeaderLevel, hb2, hb2']
      · have hb1' : (x1 == 0x5A) = false := beq_false_of_ne hb1
        simp [BackEnd.parseHeaderLevel, hb1, hb1']
    · have hb0' : (x0 == 0x42) = false := beq_false_of_ne hb0
      simp [BackEnd.parseHeaderLevel, hb0, hb0']
  · simp only [hlen, ↓reduceIte]
    have hlt : (data.drop byteOff).length < 4 := by simp only [List.length_drop]; omega
    cases h : data.drop byteOff with
    | nil => simp [BackEnd.parseHeaderLevel]
    | cons a l1 =>
      cases l1 with
      | nil => simp [BackEnd.parseHeaderLevel]
      | cons b l2 =>
        cases l2 with
        | nil => simp [BackEnd.parseHeaderLevel]
        | cons c l3 =>
          cases l3 with
          | nil => simp [BackEnd.parseHeaderLevel]
          | cons d l4 =>
            rw [h] at hlt
            simp only [List.length_cons] at hlt
            omega

/-! ## 2. Settlement ↔ BackEnd RLE1 and CRC-32/BZIP2 Unification -/

theorem settlement_crcBit_eq_backEnd_crcBitStep (s : UInt32) :
    Settlement.crcBit s = BackEnd.crcBitStep s := rfl

theorem settlement_crcByte_eq_backEnd_crcByteBitwise (s : UInt32) (b : UInt8) :
    Settlement.crcByte s b = BackEnd.crcByteBitwise s b := rfl

theorem settlement_crcUpdate_eq_backEnd_crcUpdateBitwise (s : UInt32) (bs : List UInt8) :
    Settlement.crcUpdate s bs = BackEnd.crcUpdateBitwise s bs := rfl

theorem settlement_crc32_eq_backEnd_crc32Bitwise (bs : List UInt8) :
    Settlement.crc32 bs = BackEnd.crc32Bitwise bs := by
  unfold Settlement.crc32 BackEnd.crc32Bitwise BackEnd.crcFinalize BackEnd.crcInit
  rw [settlement_crcUpdate_eq_backEnd_crcUpdateBitwise]
  apply UInt32.eq_of_toBitVec_eq
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  have hall : (0xFFFFFFFF#32 : BitVec 32)[i] = true := by
    change (BitVec.allOnes 32)[i] = true
    exact BitVec.getElem_allOnes i hi
  simp [hi, hall]

/-- Map `Settlement.RleError` into the unified `LeanBwt.Bzip2.ErrorKind`. -/
def liftRleError : Settlement.RleError → ErrorKind
  | .runUnfinished => .runUnfinished

/-- Exact equality between `Settlement.unrleRef` and `BackEnd.unrle` on every byte list. -/
theorem settlement_unrleRef_eq_backEnd_unrle (xs : List UInt8) :
    (Settlement.unrleRef xs).mapError liftRleError = BackEnd.unrle xs := by
  induction hn : xs.length using Nat.strong_induction_on generalizing xs with
  | _ n ih =>
    match xs with
    | [] => simp [Settlement.unrleRef, BackEnd.unrle, Except.mapError]
    | [a] => simp [Settlement.unrleRef, BackEnd.unrle, Except.mapError]
    | [a, b] => simp [Settlement.unrleRef, BackEnd.unrle, Except.mapError]
    | [a, b, c] => simp [Settlement.unrleRef, BackEnd.unrle, Except.mapError]
    | a :: b :: c :: d :: rest =>
      rw [Settlement.unrleRef.eq_def, BackEnd.unrle.eq_def]
      dsimp only
      by_cases hq : a = b ∧ b = c ∧ c = d
      · rcases hq with ⟨rfl, rfl, rfl⟩
        simp only [and_self, ↓reduceIte, beq_self_eq_true, Bool.and_self]
        cases rest with
        | nil => rfl
        | cons extra tl =>
          dsimp only
          have hlt : tl.length < n := by simp only [List.length_cons] at hn; omega
          have hrec := ih tl.length hlt tl rfl
          cases h1 : Settlement.unrleRef tl with
          | error e =>
            cases e
            rw [h1] at hrec
            simp only [Except.mapError, liftRleError] at hrec
            rw [← hrec]
            rfl
          | ok out =>
            rw [h1] at hrec
            simp only [Except.mapError] at hrec
            rw [← hrec]
            rfl
      · have hqb : (a == b && b == c && c == d) = false := by
          by_contra hne
          have ht : (a == b && b == c && c == d) = true := by
            cases h : (a == b && b == c && c == d) <;> simp_all
          simp only [Bool.and_eq_true, beq_iff_eq] at ht
          exact hq ⟨ht.1.1, ht.1.2, ht.2⟩
        simp only [hq, ↓reduceIte, hqb, Bool.false_eq_true]
        have hlt : (b :: c :: d :: rest).length < n := by simp only [List.length_cons] at hn ⊢; omega
        have hrec := ih (b :: c :: d :: rest).length hlt (b :: c :: d :: rest) rfl
        cases h1 : Settlement.unrleRef (b :: c :: d :: rest) with
        | error e =>
          cases e
          rw [h1] at hrec
          simp only [Except.mapError, liftRleError] at hrec
          rw [← hrec]
          rfl
        | ok out =>
          rw [h1] at hrec
          simp only [Except.mapError] at hrec
          rw [← hrec]
          rfl

/-- Finish a block using `Settlement.resolveSettleOutcome` and verifying `storedCrc`. -/
def finishViaSettlement (outcome : Settlement.SettleOutcome) (inverted : List UInt8)
    (storedCrc : UInt32) : Except ErrorKind (List UInt8) :=
  match Settlement.resolveSettleOutcome outcome inverted with
  | .error .runUnfinished => .error .runUnfinished
  | .ok (raw, computed) =>
    if computed == storedCrc then .ok raw
    else .error (.blockCrc storedCrc computed)

/-- Exact equivalence of `finishViaSettlement` (with any sound `SettleOutcome`, e.g.
`Settlement.settleChunks chunks`) and `BackEnd.finishBlock` on every block. -/
theorem finishViaSettlement_eq_finishBlock (outcome : Settlement.SettleOutcome)
    (inverted : List UInt8) (storedCrc : UInt32)
    (hsound : ∀ out crc, outcome = .finished out crc →
      Settlement.unrleRef inverted = .ok out ∧ crc = Settlement.crc32 out) :
    finishViaSettlement outcome inverted storedCrc = BackEnd.finishBlock inverted storedCrc := by
  unfold finishViaSettlement BackEnd.finishBlock
  rw [Settlement.resolveSettleOutcome_sound outcome inverted hsound]
  have hunrle := settlement_unrleRef_eq_backEnd_unrle inverted
  cases h : Settlement.unrleRef inverted with
  | error e =>
    cases e
    rw [h] at hunrle
    simp only [Except.mapError, liftRleError] at hunrle
    rw [← hunrle]
    rfl
  | ok raw =>
    rw [h] at hunrle
    simp only [Except.mapError] at hunrle
    rw [← hunrle]
    simp only [Except.map, settlement_crc32_eq_backEnd_crc32Bitwise]

/-! ## 3. Front-End Cursor Monotonicity and Concrete `BodyParseOutcome` Instantiation -/

theorem decodeInUseGroups_pos_le (data : List UInt8) (inUse16 rem pos : Nat) :
    pos ≤ (FrontEnd.decodeInUseGroups data inUse16 rem pos).2 := by
  induction rem generalizing pos with
  | zero => simp [FrontEnd.decodeInUseGroups]
  | succ rem ih =>
    unfold FrontEnd.decodeInUseGroups
    dsimp only
    split
    · have h := ih (pos + 16)
      omega
    · exact ih pos

theorem decodeInUseBitmap_pos_ge (data : List UInt8) (pos : Nat) {s2u : List UInt8} {pos' : Nat}
    (h : FrontEnd.decodeInUseBitmap data pos = .ok (s2u, pos')) :
    pos + 16 ≤ pos' := by
  unfold FrontEnd.decodeInUseBitmap at h
  dsimp only at h
  split at h
  · cases h
  · simp only [Except.ok.injEq, Prod.mk.injEq] at h
    rcases h with ⟨_, rfl⟩
    exact decodeInUseGroups_pos_le data (FrontEnd.readBits data pos 16) 16 (pos + 16)

theorem decodeSelectorsLoop_pos_le (data : List UInt8) (nGroups rem : Nat) :
    ∀ i pos mtf accRev sels pos',
      FrontEnd.decodeSelectorsLoop data nGroups i rem pos mtf accRev = .ok (sels, pos') →
      pos ≤ pos' := by
  induction rem with
  | zero =>
    intro i pos mtf accRev sels pos' h
    simp only [FrontEnd.decodeSelectorsLoop, Except.ok.injEq, Prod.mk.injEq] at h
    omega
  | succ rem ih =>
    intro i pos mtf accRev sels pos' h
    unfold FrontEnd.decodeSelectorsLoop at h
    cases hu : FrontEnd.decodeUnary data pos nGroups 0 with
    | none => rw [hu] at h; cases h
    | some jp =>
      rcases jp with ⟨j, p1⟩
      rw [hu] at h
      dsimp only at h
      have ⟨_, _, hp1⟩ := FrontEnd.decodeUnary_lt data pos nGroups 0 j p1 hu
      by_cases hov : p1 > 8 * data.length
      · simp only [hov, ↓reduceIte] at h; cases h
      · simp only [hov, ↓reduceIte] at h
        by_cases hi : i < FrontEnd.maxSelectors
        · simp only [hi, ↓reduceIte] at h
          have hrec := ih (i + 1) p1 _ _ sels pos' h
          omega
        · simp only [hi, ↓reduceIte] at h
          have hrec := ih (i + 1) p1 _ _ sels pos' h
          omega

theorem decodeSelectorsRef_pos_le (data : List UInt8) (pos nGroups nSel : Nat)
    {sels : List Nat} {pos' : Nat}
    (h : FrontEnd.decodeSelectorsRef data pos nGroups nSel = .ok (sels, pos')) :
    pos ≤ pos' := by
  unfold FrontEnd.decodeSelectorsRef at h
  split at h
  · cases h
  · split at h
    · cases h
    · exact decodeSelectorsLoop_pos_le data nGroups nSel 0 pos (List.range nGroups) [] sels pos' h

theorem readOneLengthFuel_pos_le (data : List UInt8) (fuel : Nat) :
    ∀ pos curr len pos',
      FrontEnd.readOneLengthFuel data fuel pos curr = .ok (len, pos') →
      pos ≤ pos' := by
  induction fuel with
  | zero => intro _ _ _ _ h; cases h
  | succ fuel ih =>
    intro pos curr len pos' h
    unfold FrontEnd.readOneLengthFuel at h
    by_cases hbad : curr < 1 ∨ curr > FrontEnd.maxCodeLen
    · simp only [hbad, ↓reduceIte] at h; cases h
    · simp only [hbad, ↓reduceIte] at h
      cases hb : FrontEnd.bitAt data pos with
      | false =>
        simp only [hb, Bool.not_false, ↓reduceIte, Except.ok.injEq, Prod.mk.injEq] at h
        omega
      | true =>
        simp only [hb, Bool.not_true, Bool.false_eq_true, ↓reduceIte] at h
        by_cases hov : pos + 2 > 8 * data.length
        · simp only [hov, ↓reduceIte] at h; cases h
        · simp only [hov, ↓reduceIte] at h
          have hrec := ih (pos + 2) _ len pos' h
          omega

theorem readLengthsLoop_pos_le (data : List UInt8) (rem : Nat) :
    ∀ pos curr lens pos' curr',
      FrontEnd.readLengthsLoop data rem pos curr = .ok (lens, pos', curr') →
      pos ≤ pos' := by
  induction rem with
  | zero =>
    intro pos curr lens pos' curr' h
    simp only [FrontEnd.readLengthsLoop, Except.ok.injEq, Prod.mk.injEq] at h
    omega
  | succ rem ih =>
    intro pos curr lens pos' curr' h
    unfold FrontEnd.readLengthsLoop at h
    cases h1 : FrontEnd.readOneLength data pos curr with
    | error e => rw [h1] at h; cases h
    | ok lp =>
      rcases lp with ⟨len, p1⟩
      rw [h1] at h
      dsimp only at h
      have hp1 := readOneLengthFuel_pos_le data _ pos curr len p1 h1
      cases h2 : FrontEnd.readLengthsLoop data rem p1 len with
      | error e => rw [h2] at h; cases h
      | ok res =>
        rcases res with ⟨rest, p2, c2⟩
        rw [h2] at h
        simp only [Except.ok.injEq, Prod.mk.injEq] at h
        rcases h with ⟨_, rfl, _⟩
        have hp2 := ih p1 len rest p2 c2 h2
        omega

theorem readLengthsRef_pos_le (data : List UInt8) (pos alpha : Nat)
    {lens : List Nat} {pos' : Nat}
    (h : FrontEnd.readLengthsRef data pos alpha = .ok (lens, pos')) :
    pos ≤ pos' := by
  unfold FrontEnd.readLengthsRef at h
  dsimp only at h
  cases h2 : FrontEnd.readLengthsLoop data alpha (pos + 5) (FrontEnd.readBits data pos 5) with
  | error e => rw [h2] at h; cases h
  | ok res =>
    rcases res with ⟨ls, p', c'⟩
    rw [h2] at h
    simp only [Except.ok.injEq, Prod.mk.injEq] at h
    rcases h with ⟨_, rfl⟩
    have hp := readLengthsLoop_pos_le data alpha (pos + 5) (FrontEnd.readBits data pos 5) ls p' c' h2
    omega

theorem readAllTables_pos_le (data : List UInt8) (alpha rem : Nat) :
    ∀ pos accRev tables pos',
      FrontEnd.readAllTables data alpha rem pos accRev = .ok (tables, pos') →
      pos ≤ pos' := by
  induction rem with
  | zero =>
    intro pos accRev tables pos' h
    simp only [FrontEnd.readAllTables, Except.ok.injEq, Prod.mk.injEq] at h
    omega
  | succ rem ih =>
    intro pos accRev tables pos' h
    unfold FrontEnd.readAllTables at h
    cases hr : FrontEnd.readLengthsRef data pos alpha with
    | error e => rw [hr] at h; cases h
    | ok lp =>
      rcases lp with ⟨lens, p1⟩
      rw [hr] at h
      dsimp only at h
      have hp1 := readLengthsRef_pos_le data pos alpha hr
      have hp2 := ih p1 _ tables pos' h
      omega

theorem decodeSlowLoop_pos_le (t : FrontEnd.HuffTable) (data : List UInt8) (pos : Nat) :
    ∀ fuel zn s pos',
      t.decodeSlowLoop data pos fuel zn = .ok (s, pos') →
      pos ≤ pos' := by
  intro fuel
  induction fuel with
  | zero => intro _ _ _ h; cases h
  | succ fuel ih =>
    intro zn s pos' h
    unfold FrontEnd.HuffTable.decodeSlowLoop at h
    split at h
    · cases h
    · dsimp only at h
      split at h
      · cases hs : t.symbolAt zn (FrontEnd.readBits data pos zn) with
        | none => rw [hs] at h; cases h
        | some sym =>
          rw [hs] at h
          simp only [Except.ok.injEq, Prod.mk.injEq] at h
          omega
      · exact ih (zn + 1) s pos' h

theorem decodeTableCount_pos_le (t : FrontEnd.HuffTable) (data : List UInt8) :
    ∀ n pos accRev hit syms pos',
      FrontEnd.decodeTableCount t data n pos accRev = .ok (hit, syms, pos') →
      pos ≤ pos' := by
  intro n
  induction n with
  | zero =>
    intro pos accRev hit syms pos' h
    simp only [FrontEnd.decodeTableCount, Except.ok.injEq, Prod.mk.injEq] at h
    omega
  | succ n ih =>
    intro pos accRev hit syms pos' h
    unfold FrontEnd.decodeTableCount at h
    cases hd : t.decodeSlow data pos with
    | error e => rw [hd] at h; cases h
    | ok sp =>
      rcases sp with ⟨s0, p1⟩
      rw [hd] at h
      dsimp only at h
      have hp1 := decodeSlowLoop_pos_le t data pos _ t.minLen s0 p1 hd
      by_cases heob : s0 = t.eob
      · simp only [heob, ↓reduceIte, Except.ok.injEq, Prod.mk.injEq] at h; omega
      · simp only [heob, ↓reduceIte] at h
        have hp2 := ih p1 (s0 :: accRev) hit syms pos' h; omega

theorem decodeGroupsRef_pos_le (tables : List FrontEnd.HuffTable) (data : List UInt8) :
    ∀ sels pos acc syms pos',
      FrontEnd.decodeGroupsRef tables data sels pos acc = .ok (syms, pos') →
      pos ≤ pos' ∧ pos' ≤ 8 * data.length := by
  intro sels
  induction sels with
  | nil => intro _ _ _ _ h; cases h
  | cons g rest ih =>
    intro pos acc syms pos' h
    unfold FrontEnd.decodeGroupsRef at h
    cases hg : tables[g]? with
    | none => rw [hg] at h; cases h
    | some t =>
      rw [hg] at h
      dsimp only at h
      cases hd : FrontEnd.decodeTableCount t data FrontEnd.groupSize pos [] with
      | error e => rw [hd] at h; cases h
      | ok res =>
        rcases res with ⟨hit, grpSyms, p1⟩
        rw [hd] at h
        have hp1 := decodeTableCount_pos_le t data FrontEnd.groupSize pos [] hit grpSyms p1 hd
        cases hit with
        | true =>
          by_cases hov : p1 > 8 * data.length
          · simp only [hov, ↓reduceIte] at h; cases h
          · simp only [hov, ↓reduceIte, Except.ok.injEq, Prod.mk.injEq] at h
            rcases h with ⟨_, rfl⟩
            exact ⟨hp1, by omega⟩
        | false =>
          by_cases hov : p1 > 8 * data.length
          · simp only [hov, ↓reduceIte] at h; cases h
          · simp only [hov, ↓reduceIte] at h
            have ⟨hp2, hfit⟩ := ih p1 (acc ++ grpSyms) syms pos' h
            exact ⟨by omega, hfit⟩

/-- **Concrete executable `BackEnd.BodyParseOutcome` instantiation** built directly from
`LeanBwt.FrontEnd` (`decodeInUseBitmap`, `decodeSelectorsRef`, `readAllTables`,
`decodeGroupsRef`, `decodeMtfRle2`). Parses the entire bzip2 block body starting immediately
after the 105-bit block header (`pos4 = bit + 105`), returning exact `bodyBits = nextPos - pos4`
and preserving `mibz2`'s `overran`-first precedence. -/
def parseFrontEndBody (data : List UInt8) (pos4 level : Nat) : BackEnd.BodyParseOutcome :=
  match FrontEnd.decodeInUseBitmap data pos4 with
  | .error e =>
    if pos4 + 16 > 8 * data.length then .overran 16 else .err e 16
  | .ok (s2u, pos5) =>
    let alpha := s2u.length + 2
    let nGroups := FrontEnd.readBits data pos5 3
    let pos6 := pos5 + 3
    if nGroups < FrontEnd.minGroups ∨ nGroups > FrontEnd.maxGroups then
      if pos6 > 8 * data.length then .overran (pos6 - pos4) else .err .badGroups (pos6 - pos4)
    else
      let nSel := FrontEnd.readBits data pos6 15
      let pos7 := pos6 + 15
      if nSel < 1 then
        if pos7 > 8 * data.length then .overran (pos7 - pos4) else .err .badSelectors (pos7 - pos4)
      else
        match FrontEnd.decodeSelectorsRef data pos7 nGroups nSel with
        | .error e =>
          if e == .truncated ∨ pos7 > 8 * data.length then .overran (pos7 - pos4)
          else .err e (pos7 - pos4)
        | .ok (sels, pos8) =>
          match FrontEnd.readAllTables data alpha nGroups pos8 [] with
          | .error e =>
            if e == .truncated ∨ pos8 > 8 * data.length then .overran (pos8 - pos4)
            else .err e (pos8 - pos4)
          | .ok (tables, pos9) =>
            if pos9 > 8 * data.length then
              .overran (pos9 - pos4)
            else
              match FrontEnd.decodeGroupsRef tables data sels pos9 [] with
              | .error e =>
                if e == .truncated then .overran (pos9 - pos4) else .err e (pos9 - pos4)
              | .ok (syms, nextPos) =>
                if nextPos > 8 * data.length then
                  .overran (nextPos - pos4)
                else
                  match FrontEnd.decodeMtfRle2 s2u (FrontEnd.maxBlockLen level) (alpha - 1) syms with
                  | .error e => .err e (nextPos - pos4)
                  | .ok colL => .ok colL (nextPos - pos4)

/-- Strict positive bit-consumption and EOF-bound theorem for `parseFrontEndBody`:
every accepted block body consumes at least 34 bits (`16` in_use16 + `3` nGroups + `15` nSel)
and finishes at `pos4 + bodyBits ≤ 8 * data.length`. -/
theorem parseFrontEndBody_bounds (data : List UInt8) (pos4 level : Nat)
    {col : List UInt8} {bodyBits : Nat}
    (h : parseFrontEndBody data pos4 level = .ok col bodyBits) :
    34 ≤ bodyBits ∧ pos4 + bodyBits ≤ 8 * data.length := by
  unfold parseFrontEndBody at h
  cases hiu : FrontEnd.decodeInUseBitmap data pos4 with
  | error e => rw [hiu] at h; dsimp only at h; split at h <;> cases h
  | ok sp5 =>
    rcases sp5 with ⟨s2u, pos5⟩
    rw [hiu] at h
    dsimp only at h
    have hp5 := decodeInUseBitmap_pos_ge data pos4 hiu
    split at h
    · split at h <;> cases h
    · split at h
      · split at h <;> cases h
      · cases hsels : FrontEnd.decodeSelectorsRef data (pos5 + 3 + 15)
            (FrontEnd.readBits data pos5 3) (FrontEnd.readBits data (pos5 + 3) 15) with
        | error e => rw [hsels] at h; dsimp only at h; split at h <;> cases h
        | ok sp8 =>
          rcases sp8 with ⟨sels, pos8⟩
          rw [hsels] at h
          dsimp only at h
          have hp8 := decodeSelectorsRef_pos_le data (pos5 + 3 + 15) _ _ hsels
          cases htabs : FrontEnd.readAllTables data (s2u.length + 2)
              (FrontEnd.readBits data pos5 3) pos8 [] with
          | error e => rw [htabs] at h; dsimp only at h; split at h <;> cases h
          | ok tp9 =>
            rcases tp9 with ⟨tables, pos9⟩
            rw [htabs] at h
            dsimp only at h
            have hp9 := readAllTables_pos_le data (s2u.length + 2) _ pos8 [] tables pos9 htabs
            split at h
            · cases h
            · cases hgrp : FrontEnd.decodeGroupsRef tables data sels pos9 [] with
              | error e => rw [hgrp] at h; dsimp only at h; split at h <;> cases h
              | ok spn =>
                rcases spn with ⟨syms, nextPos⟩
                rw [hgrp] at h
                dsimp only at h
                have ⟨hpn, hfit⟩ := decodeGroupsRef_pos_le tables data sels pos9 [] syms nextPos hgrp
                split at h
                · cases h
                · cases hmtf : FrontEnd.decodeMtfRle2 s2u (FrontEnd.maxBlockLen level)
                      (s2u.length + 2 - 1) syms with
                  | error e => rw [hmtf] at h; cases h
                  | ok colL =>
                    rw [hmtf] at h
                    simp only [BackEnd.BodyParseOutcome.ok.injEq] at h
                    rcases h with ⟨_, rfl⟩
                    omega

/-- **Exact FrontEnd ↔ BackEnd Item Consumption Agreement**:
whenever `FrontEnd.decodeBlockToBwtInput data bit level` succeeds with a block `blk`,
`BackEnd.parseBitstreamItem parseFrontEndBody data bit level` produces the exact same
block `(level, storedCrc, origPtr, columnL)` and consumes exact `used = blk.nextBitPos - bit`
bits with `bit + used = blk.nextBitPos ≤ 8 * data.length`. -/
theorem parseBitstreamItem_of_decodeBlockToBwtInput_block (data : List UInt8) (bit level : Nat)
    {blk : FrontEnd.BwtBlockInput}
    (h : FrontEnd.decodeBlockToBwtInput data bit level = .ok (.block blk)) :
    BackEnd.parseBitstreamItem parseFrontEndBody data bit level =
      .ok (.block {
        level := level
        storedCrc := UInt32.ofNat blk.blockCrc
        randomised := false
        origPtr := blk.origPtr
        bwtColumn := blk.columnL
      } (blk.nextBitPos - bit)) ∧
    bit + 139 ≤ blk.nextBitPos ∧
    blk.nextBitPos ≤ 8 * data.length := by
  unfold FrontEnd.decodeBlockToBwtInput FrontEnd.decodeBlockItemRef at h
  cases hraw : FrontEnd.parseBlockHeaderRaw data bit level with
  | mk hdrRes hdrPos =>
    rw [hraw] at h
    dsimp only at h
    by_cases hovH : hdrPos > 8 * data.length
    · simp only [hovH, ↓reduceIte] at h; cases h
    · simp only [hovH, ↓reduceIte] at h
      cases hdrRes with
      | error e => cases h
      | ok sres =>
        cases sres with
        | inl _ => cases h
        | inr hp =>
          rcases hp with ⟨hdr, symStart⟩
          dsimp only at h
          cases hgrp : FrontEnd.decodeGroupsRef hdr.tables data hdr.selectors symStart [] with
          | error e => rw [hgrp] at h; cases h
          | ok sp =>
            rcases sp with ⟨syms, nextPos⟩
            rw [hgrp] at h
            dsimp only at h
            by_cases hovS : nextPos > 8 * data.length
            · simp only [hovS, ↓reduceIte] at h; cases h
            · simp only [hovS, ↓reduceIte] at h
              cases hmtf : FrontEnd.decodeMtfRle2 hdr.seqToUnseq hdr.maxLen hdr.eob syms with
              | error e => rw [hmtf] at h; cases h
              | ok colL =>
                rw [hmtf] at h
                dsimp only at h
                by_cases hop : hdr.origPtr ≥ colL.length
                · simp only [hop, ↓reduceIte] at h; cases h
                · simp only [hop, ↓reduceIte] at h
                  cases hruns : FrontEnd.decodeMtfRuns hdr.seqToUnseq hdr.maxLen hdr.eob syms with
                  | error e => rw [hruns] at h; cases h
                  | ok rs =>
                    rw [hruns] at h
                    simp only [Except.ok.injEq, FrontEnd.BwtStreamItem.block.injEq] at h
                    subst h
                    unfold FrontEnd.parseBlockHeaderRaw at hraw
                    dsimp only at hraw
                    by_cases hm1 : FrontEnd.readBits data bit 48 = FrontEnd.endMagic
                    · simp only [hm1, ↓reduceIte, Prod.mk.injEq] at hraw; cases hraw.1
                    · simp only [hm1, ↓reduceIte] at hraw
                      by_cases hm2 : FrontEnd.readBits data bit 48 = FrontEnd.blockMagic
                      · simp only [hm2, ne_eq, not_true_eq_false, ↓reduceIte] at hraw
                        cases hrand : FrontEnd.bitAt data (bit + 48 + 32) with
                        | true => simp only [hrand, ↓reduceIte, Prod.mk.injEq] at hraw; cases hraw.1
                        | false =>
                          simp only [hrand, Bool.false_eq_true, ↓reduceIte] at hraw
                          by_cases hop2 : FrontEnd.readBits data (bit + 48 + 32 + 1) 24 >
                              10 + FrontEnd.maxBlockLen level
                          · simp only [hop2, ↓reduceIte, Prod.mk.injEq] at hraw; cases hraw.1
                          · simp only [hop2, ↓reduceIte] at hraw
                            cases hiu : FrontEnd.decodeInUseBitmap data (bit + 48 + 32 + 1 + 24) with
                            | error e => rw [hiu] at hraw; simp only [Prod.mk.injEq] at hraw; cases hraw.1
                            | ok sp5 =>
                              rcases sp5 with ⟨s2u, pos5⟩
                              rw [hiu] at hraw; dsimp only at hraw
                              have hp5 := decodeInUseBitmap_pos_ge data (bit + 48 + 32 + 1 + 24) hiu
                              by_cases hng : FrontEnd.readBits data pos5 3 < FrontEnd.minGroups ∨
                                  FrontEnd.readBits data pos5 3 > FrontEnd.maxGroups
                              · simp only [hng, ↓reduceIte, Prod.mk.injEq] at hraw; cases hraw.1
                              · simp only [hng, ↓reduceIte] at hraw
                                by_cases hns : FrontEnd.readBits data (pos5 + 3) 15 < 1
                                · simp only [hns, ↓reduceIte, Prod.mk.injEq] at hraw; cases hraw.1
                                · simp only [hns, ↓reduceIte] at hraw
                                  cases hsels : FrontEnd.decodeSelectorsRef data (pos5 + 3 + 15)
                                      (FrontEnd.readBits data pos5 3) (FrontEnd.readBits data (pos5 + 3) 15) with
                                  | error e => rw [hsels] at hraw; simp only [Prod.mk.injEq] at hraw; cases hraw.1
                                  | ok sp8 =>
                                    rcases sp8 with ⟨sels, pos8⟩
                                    rw [hsels] at hraw; dsimp only at hraw
                                    have hp8 := decodeSelectorsRef_pos_le data (pos5 + 3 + 15) _ _ hsels
                                    cases htabs : FrontEnd.readAllTables data (s2u.length + 2)
                                        (FrontEnd.readBits data pos5 3) pos8 [] with
                                    | error e => rw [htabs] at hraw; simp only [Prod.mk.injEq] at hraw; cases hraw.1
                                    | ok tp9 =>
                                      rcases tp9 with ⟨tables, pos9⟩
                                      rw [htabs] at hraw
                                      simp only [Prod.mk.injEq, Except.ok.injEq, Sum.inr.injEq] at hraw
                                      rcases hraw with ⟨⟨rfl, rfl⟩, rfl⟩
                                      have hp9 := readAllTables_pos_le data (s2u.length + 2) _ pos8 [] tables pos9 htabs
                                      have ⟨hpn, hfit⟩ := decodeGroupsRef_pos_le tables data sels pos9 [] syms nextPos hgrp
                                      have h105 : bit + 105 ≤ 8 * data.length := by omega
                                      have h139 : bit + 139 ≤ nextPos := by omega
                                      have hmag : BackEnd.readMagic48 data bit = some BackEnd.blockMagic := by
                                        unfold BackEnd.readMagic48
                                        rw [backEnd_readBitsAt_eq_frontEnd_readBits data bit 48 (by omega) (by decide), hm2]
                                        rfl
                                      have hcrc : BackEnd.readU32BeBits data (bit + 48) =
                                          some (UInt32.ofNat (FrontEnd.readBits data (bit + 48) 32)) :=
                                        backEnd_readU32BeBits_eq_frontEnd data (bit + 48) (by omega)
                                      have hrb : BackEnd.readBitAt data (bit + 80) = some false := by
                                        rw [backEnd_readBitAt_eq_frontEnd_bitAt data (bit + 80) (by omega)]
                                        exact congrArg some hrand
                                      have hop3 : BackEnd.readU24BeBits data (bit + 81) =
                                          some (FrontEnd.readBits data (bit + 81) 24) :=
                                        backEnd_readU24BeBits_eq_frontEnd data (bit + 81) (by omega)
                                      have hbody : parseFrontEndBody data (bit + 105) level =
                                          .ok colL (nextPos - (bit + 105)) := by
                                        unfold parseFrontEndBody
                                        have hiu' : FrontEnd.decodeInUseBitmap data (bit + 105) = .ok (s2u, pos5) := hiu
                                        rw [hiu']
                                        dsimp only
                                        simp only [hng, ↓reduceIte, hns]
                                        rw [hsels]; dsimp only
                                        rw [htabs]; dsimp only
                                        simp only [hovH, ↓reduceIte]
                                        rw [hgrp]; dsimp only
                                        simp only [hovS, ↓reduceIte]
                                        rw [hmtf]
                                      refine ⟨?_, h139, hfit⟩
                                      unfold BackEnd.parseBitstreamItem
                                      rw [hmag]
                                      have hne : (BackEnd.blockMagic == BackEnd.endMagic) = false := by decide
                                      simp only [hne, Bool.false_eq_true, ↓reduceIte, beq_self_eq_true]
                                      rw [hcrc, hrb, hop3]
                                      dsimp only
                                      have hop2' : ¬(FrontEnd.readBits data (bit + 81) 24 >
                                          10 + BackEnd.maxBlockLen level) := by
                                        change ¬(FrontEnd.readBits data (bit + 81) 24 > 10 + 100000 * level)
                                        simp only [FrontEnd.maxBlockLen, FrontEnd.blockSizeUnit] at hop2
                                        omega
                                      simp only [Bool.false_eq_true, ↓reduceIte, hop2']
                                      rw [hbody]
                                      dsimp only
                                      have hsub : 105 + (nextPos - (bit + 105)) = nextPos - bit := by omega
                                      rw [hsub]
                      · simp only [hm2, ne_eq, not_false_eq_true, ↓reduceIte, Prod.mk.injEq] at hraw
                        cases hraw.1

/-- **Exact FrontEnd ↔ BackEnd EOS Consumption Agreement**:
whenever `FrontEnd.decodeBlockToBwtInput data bit level` returns `.endOfStream crc nextPos`,
`BackEnd.parseBitstreamItem parseFrontEndBody data bit level` returns
`.ok (.endOfStream (UInt32.ofNat crc) 80)` with `nextPos = bit + 80 ≤ 8 * data.length`. -/
theorem parseBitstreamItem_of_decodeBlockToBwtInput_eos (data : List UInt8) (bit level : Nat)
    {crc nextPos : Nat}
    (h : FrontEnd.decodeBlockToBwtInput data bit level = .ok (.endOfStream crc nextPos)) :
    BackEnd.parseBitstreamItem parseFrontEndBody data bit level =
      .ok (.endOfStream (UInt32.ofNat crc) 80) ∧
    nextPos = bit + 80 ∧
    nextPos ≤ 8 * data.length := by
  unfold FrontEnd.decodeBlockToBwtInput FrontEnd.decodeBlockItemRef at h
  cases hraw : FrontEnd.parseBlockHeaderRaw data bit level with
  | mk hdrRes hdrPos =>
    rw [hraw] at h
    dsimp only at h
    by_cases hovH : hdrPos > 8 * data.length
    · simp only [hovH, ↓reduceIte] at h; cases h
    · simp only [hovH, ↓reduceIte] at h
      cases hdrRes with
      | error e => cases h
      | ok sres =>
        cases sres with
        | inr hp =>
          rcases hp with ⟨hdr', symStart'⟩
          dsimp only at h
          cases hgrp : FrontEnd.decodeGroupsRef hdr'.tables data hdr'.selectors symStart' [] with
          | error _ => rw [hgrp] at h; cases h
          | ok sp =>
            rcases sp with ⟨syms, np⟩
            rw [hgrp] at h; dsimp only at h
            by_cases hovS : np > 8 * data.length
            · simp only [hovS, ↓reduceIte] at h; cases h
            · simp only [hovS, ↓reduceIte] at h
              cases hmtf : FrontEnd.decodeMtfRle2 hdr'.seqToUnseq hdr'.maxLen hdr'.eob syms with
              | error _ => rw [hmtf] at h; cases h
              | ok colL =>
                rw [hmtf] at h; dsimp only at h
                by_cases hop : hdr'.origPtr ≥ colL.length
                · simp only [hop, ↓reduceIte] at h; cases h
                · simp only [hop, ↓reduceIte] at h
                  cases hruns : FrontEnd.decodeMtfRuns hdr'.seqToUnseq hdr'.maxLen hdr'.eob syms with
                  | error _ => rw [hruns] at h; cases h
                  | ok _ => rw [hruns] at h; cases h
        | inl ep =>
          rcases ep with ⟨storedCrc, endPos⟩
          simp only [Except.ok.injEq, FrontEnd.BwtStreamItem.endOfStream.injEq] at h
          rcases h with ⟨rfl, rfl⟩
          unfold FrontEnd.parseBlockHeaderRaw at hraw
          dsimp only at hraw
          by_cases hm1 : FrontEnd.readBits data bit 48 = FrontEnd.endMagic
          · simp only [hm1, ↓reduceIte, Prod.mk.injEq, Except.ok.injEq, Sum.inl.injEq] at hraw
            rcases hraw with ⟨⟨rfl, rfl⟩, rfl⟩
            have hfit : bit + 80 ≤ 8 * data.length := by omega
            have hmag : BackEnd.readMagic48 data bit = some BackEnd.endMagic := by
              unfold BackEnd.readMagic48
              rw [backEnd_readBitsAt_eq_frontEnd_readBits data bit 48 (by omega) (by decide), hm1]
              rfl
            have hcrc : BackEnd.readU32BeBits data (bit + 48) =
                some (UInt32.ofNat (FrontEnd.readBits data (bit + 48) 32)) :=
              backEnd_readU32BeBits_eq_frontEnd data (bit + 48) (by omega)
            refine ⟨?_, by omega, hfit⟩
            unfold BackEnd.parseBitstreamItem
            rw [hmag]
            simp only [beq_self_eq_true, ↓reduceIte, hcrc]
          · simp only [hm1, ↓reduceIte] at hraw
            split at hraw
            · simp only [Prod.mk.injEq] at hraw; cases hraw.1
            · split at hraw
              · simp only [Prod.mk.injEq] at hraw; cases hraw.1
              · split at hraw
                · simp only [Prod.mk.injEq] at hraw; cases hraw.1
                · cases hiu : FrontEnd.decodeInUseBitmap data _ with
                  | error _ => rw [hiu] at hraw; simp only [Prod.mk.injEq] at hraw; cases hraw.1
                  | ok sp5 =>
                    rcases sp5 with ⟨s2u, pos5⟩
                    rw [hiu] at hraw; dsimp only at hraw
                    split at hraw
                    · simp only [Prod.mk.injEq] at hraw; cases hraw.1
                    · split at hraw
                      · simp only [Prod.mk.injEq] at hraw; cases hraw.1
                      · cases hsels : FrontEnd.decodeSelectorsRef data _ _ _ with
                        | error _ => rw [hsels] at hraw; simp only [Prod.mk.injEq] at hraw; cases hraw.1
                        | ok sp8 =>
                          rcases sp8 with ⟨sels, pos8⟩
                          rw [hsels] at hraw; dsimp only at hraw
                          cases htabs : FrontEnd.readAllTables data _ _ pos8 [] with
                          | error _ => rw [htabs] at hraw; simp only [Prod.mk.injEq] at hraw; cases hraw.1
                          | ok tp9 =>
                            rcases tp9 with ⟨tables, pos9⟩
                            rw [htabs] at hraw; simp only [Prod.mk.injEq] at hraw; cases hraw.1

/-! ## 4. Single-Block Unification Across All Shipped Inversion and Finishing Routes -/

/-- Lift `Routes.InvertError` into the unified `LeanBwt.Bzip2.ErrorKind`. -/
def liftInvertError : Routes.InvertError → ErrorKind
  | .badOrigPtr => .badOrigPtr

/-- Lift `CellsLanes.BwtEntryError` into the unified `LeanBwt.Bzip2.ErrorKind`. -/
def liftEntryError : CellsLanes.BwtEntryError → ErrorKind
  | .badOrigPtr => .badOrigPtr

/-- **Concrete executable single-block decoder** using `Routes.walkPlain` (`src/bwt.rs`)
followed by `BackEnd.finishBlock` (`src/rle.rs` + `src/crc.rs`). Computable inside the Lean
kernel with zero `noncomputable` dependencies. -/
def decodeBlockExecutable (blk : BackEnd.BlockInput) : Except ErrorKind (List UInt8) :=
  if blk.randomised then
    .error .randomised
  else if blk.origPtr > 10 + BackEnd.maxBlockLen blk.level then
    .error .badOrigPtr
  else
    match Routes.walkPlain blk.bwtColumn blk.origPtr with
    | .error .badOrigPtr => .error .badOrigPtr
    | .ok inv => BackEnd.finishBlock inv blk.storedCrc

/-- Exact equivalence between computable `decodeBlockExecutable` and mathematical
`BackEnd.decodeBlockFull` (`LeanBwt.invertBWT` + `finishBlock`) on every `BlockInput`. -/
theorem decodeBlockExecutable_eq_decodeBlockFull (blk : BackEnd.BlockInput) :
    decodeBlockExecutable blk = BackEnd.decodeBlockFull blk := by
  unfold decodeBlockExecutable BackEnd.decodeBlockFull
  cases h1 : blk.randomised with
  | true => simp
  | false =>
    simp only [Bool.false_eq_true, ↓reduceIte]
    by_cases h2 : blk.origPtr > 10 + BackEnd.maxBlockLen blk.level
    · simp [h2]
    · simp only [h2, ↓reduceIte]
      rw [Routes.walkPlain_eq_refCheckedInvert]
      unfold Routes.refCheckedInvert
      by_cases h3 : blk.origPtr < blk.bwtColumn.length
      · simp [h3]; rfl
      · simp [h3]

/-- Concrete non-vacuous `CellsLanes.EngineFastPaths UInt8` backed by executable `Routes.walkPlain`,
discharging `EngineFastPaths.Sound` with zero free assumptions. -/
def concreteEngineFastPaths (L : List UInt8) (origPtr : Nat) : CellsLanes.EngineFastPaths UInt8 :=
  match Routes.walkPlain L origPtr with
  | .ok out => { openAttempt := some out, cellsAttempt := .ok out, lazyAttempt := .ok out }
  | .error _ => { openAttempt := none, cellsAttempt := .error .invalid, lazyAttempt := .error .invalid }

theorem concreteEngineFastPaths_sound (L : List UInt8) {origPtr : Nat} (h : origPtr < L.length) :
    (concreteEngineFastPaths L origPtr).Sound L h := by
  unfold concreteEngineFastPaths CellsLanes.EngineFastPaths.Sound
  rw [Routes.walkPlain_eq_refCheckedInvert]
  unfold Routes.refCheckedInvert
  simp only [h, ↓reduceDIte]
  have hcol : Routes.colOfList L = (fun i : Fin L.length => L[i]) := rfl
  rw [hcol]
  exact ⟨fun _ ho => by cases ho; rfl, fun _ hc => by cases hc; rfl, fun _ hl => by cases hl; rfl⟩

/-- Execute a block using ANY `Routes.ShippedRoute` and ANY `BackEnd` finisher (`finishBlock`,
`finishBlockSliced`, `finishBlockClmul`, `finishBlockInPlaceTiled`, `finishBlockCleanFastPath`). -/
def decodeBlockViaRoute (blk : BackEnd.BlockInput)
    (route : Routes.ShippedRoute blk.bwtColumn blk.origPtr)
    (finisher : List UInt8 → UInt32 → Except ErrorKind (List UInt8)) :
    Except ErrorKind (List UInt8) :=
  if blk.randomised then .error .randomised
  else if blk.origPtr > 10 + BackEnd.maxBlockLen blk.level then .error .badOrigPtr
  else
    match Routes.evalShippedRoute route with
    | .error .badOrigPtr => .error .badOrigPtr
    | .ok inv => finisher inv blk.storedCrc

/-- Execute a block using ANY `CellsLanes.ShippedEngine` (`SeqRouted`, `OpenCells`, `Cells`,
`LazyCells`, `Cooperative`, `Segmented`) and `BackEnd.finishBlock`. -/
noncomputable def decodeBlockViaEngine (blk : BackEnd.BlockInput)
    (engine : CellsLanes.ShippedEngine)
    (fp : CellsLanes.EngineFastPaths UInt8 := concreteEngineFastPaths blk.bwtColumn blk.origPtr) :
    Except ErrorKind (List UInt8) :=
  if blk.randomised then .error .randomised
  else if blk.origPtr > 10 + BackEnd.maxBlockLen blk.level then .error .badOrigPtr
  else
    match CellsLanes.dispatchBlock engine fp blk.bwtColumn blk.origPtr with
    | .error .badOrigPtr => .error .badOrigPtr
    | .ok inv => BackEnd.finishBlock inv blk.storedCrc

/-- Execute a block using `Parallel.openInvertBWT` (Open `WordIET` partial elimination to
`target`) or `Parallel.fallbackInvertBWT` followed by `BackEnd.finishBlock`. -/
noncomputable def decodeBlockViaOpenOrFallback (blk : BackEnd.BlockInput)
    (route : Option Nat) : Except ErrorKind (List UInt8) :=
  if blk.randomised then .error .randomised
  else if blk.origPtr > 10 + BackEnd.maxBlockLen blk.level then .error .badOrigPtr
  else if h : blk.origPtr < blk.bwtColumn.length then
    let L := BackEnd.listToFin blk.bwtColumn
    let inv := match route with
      | some target => Parallel.openInvertBWT target L ⟨blk.origPtr, h⟩
      | none => Parallel.fallbackInvertBWT L ⟨blk.origPtr, h⟩
    BackEnd.finishBlock inv blk.storedCrc
  else
    .error .badOrigPtr

/-- **Single-Block All-Routes Equivalence Theorem**:
for EVERY `BlockInput` (valid, periodic, multi-cycle, or malformed), EVERY `Routes.ShippedRoute`,
EVERY `CellsLanes.ShippedEngine`, EVERY `Parallel` Open/fallback `target`, and EVERY `BackEnd`
finisher (`finishBlock`, `Sliced`, `Clmul`, `InPlaceTiled tileSize`, `CleanFastPath`),
all single-block pipelines return the **exact same `Except ErrorKind (List UInt8)`** as both
`decodeBlockExecutable` and `BackEnd.decodeBlockFull`. -/
theorem decodeBlock_all_routes_eq (blk : BackEnd.BlockInput)
    (route : Routes.ShippedRoute blk.bwtColumn blk.origPtr)
    (engine : CellsLanes.ShippedEngine)
    (openRoute : Option Nat) (tileSize : Nat) :
    decodeBlockExecutable blk = BackEnd.decodeBlockFull blk ∧
    decodeBlockViaRoute blk route BackEnd.finishBlock = BackEnd.decodeBlockFull blk ∧
    decodeBlockViaRoute blk route BackEnd.finishBlockSliced = BackEnd.decodeBlockFull blk ∧
    decodeBlockViaRoute blk route BackEnd.finishBlockClmul = BackEnd.decodeBlockFull blk ∧
    decodeBlockViaRoute blk route (BackEnd.finishBlockInPlaceTiled tileSize) = BackEnd.decodeBlockFull blk ∧
    decodeBlockViaRoute blk route BackEnd.finishBlockCleanFastPath = BackEnd.decodeBlockFull blk ∧
    decodeBlockViaEngine blk engine (concreteEngineFastPaths blk.bwtColumn blk.origPtr) =
      BackEnd.decodeBlockFull blk ∧
    decodeBlockViaOpenOrFallback blk openRoute = BackEnd.decodeBlockFull blk := by
  have hroute : ∀ fin, (∀ inv crc, fin inv crc = BackEnd.finishBlock inv crc) →
      decodeBlockViaRoute blk route fin = BackEnd.decodeBlockFull blk := by
    intro fin hfin
    unfold decodeBlockViaRoute BackEnd.decodeBlockFull
    cases h1 : blk.randomised with
    | true => simp
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte]
      by_cases h2 : blk.origPtr > 10 + BackEnd.maxBlockLen blk.level
      · simp [h2]
      · simp only [h2, ↓reduceIte]
        rw [Routes.all_shipped_routes_eq_refCheckedInvert]
        unfold Routes.refCheckedInvert
        by_cases h3 : blk.origPtr < blk.bwtColumn.length
        · simp only [h3, ↓reduceDIte]
          exact hfin _ _
        · simp [h3]
  refine ⟨decodeBlockExecutable_eq_decodeBlockFull blk,
    hroute _ (fun _ _ => rfl),
    hroute _ BackEnd.finishBlockSliced_eq,
    hroute _ BackEnd.finishBlockClmul_eq,
    hroute _ (BackEnd.finishBlockInPlaceTiled_eq tileSize),
    hroute _ BackEnd.finishBlockCleanFastPath_eq,
    ?_, ?_⟩
  · unfold decodeBlockViaEngine BackEnd.decodeBlockFull
    cases h1 : blk.randomised with
    | true => simp
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte]
      by_cases h2 : blk.origPtr > 10 + BackEnd.maxBlockLen blk.level
      · simp [h2]
      · simp only [h2, ↓reduceIte]
        rw [CellsLanes.dispatchBlock_eq_canonical engine _ blk.bwtColumn blk.origPtr
          (fun h => concreteEngineFastPaths_sound blk.bwtColumn h)]
        unfold CellsLanes.canonicalBwtInverse
        by_cases h3 : blk.origPtr < blk.bwtColumn.length
        · simp only [h3, ↓reduceDIte]; rfl
        · simp [h3]
  · unfold decodeBlockViaOpenOrFallback BackEnd.decodeBlockFull
    cases h1 : blk.randomised with
    | true => simp
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte]
      by_cases h2 : blk.origPtr > 10 + BackEnd.maxBlockLen blk.level
      · simp [h2]
      · simp only [h2, ↓reduceIte]
        by_cases h3 : blk.origPtr < blk.bwtColumn.length
        · simp only [h3, ↓reduceDIte]
          congr 1
          have hfb : Parallel.fallbackInvertBWT (BackEnd.listToFin blk.bwtColumn) ⟨blk.origPtr, h3⟩ =
              List.ofFn (invertBWT (BackEnd.listToFin blk.bwtColumn) ⟨blk.origPtr, h3⟩) := by
            unfold Parallel.fallbackInvertBWT
            apply List.ext_getElem
            · simp
            · intro j hj1 _
              simp only [List.getElem_ofFn]
              exact (LeanBwt.invertBWT_eq_walk (BackEnd.listToFin blk.bwtColumn) ⟨blk.origPtr, h3⟩
                ⟨j, by simpa using hj1⟩).symm
          cases openRoute with
          | none => exact hfb
          | some target =>
            dsimp only
            rw [Parallel.openInvertBWT_eq_fallbackInvertBWT]
            exact hfb
        · simp [h3]

end LeanBwt.EndToEnd
