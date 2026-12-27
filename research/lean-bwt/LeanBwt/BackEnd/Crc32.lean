module

public import Mathlib.Algebra.Polynomial.Div
public import Mathlib.Data.ZMod.Basic
public import Mathlib.Data.Finset.Basic
public import Mathlib.Algebra.BigOperators.Group.Finset.Basic
public import Mathlib.Tactic.IntervalCases
public import Mathlib.Tactic.Abel

/-!
# CRC-32/BZIP2 Algebraic Specification and Implementation Equivalence

This module provides the executable reference specification and formal verification
of every CRC-32/BZIP2 computation path shipped in `src/crc.rs`, `src/stream.rs`,
and `src/lib.rs`:

1. **Bit-level specification**: MSB-first (non-reflected) polynomial
   `POLY = 0x04C1_1DB7`, initial state `0xFFFF_FFFF`, final XOR `0xFFFF_FFFF`.
2. **GF(2) linearity & LUT equivalence**: exact proof that the 256-entry lookup table
   (`table0`) and the 16-table slice-by-16 recurrence (`tableJ`, `src/crc.rs:27-38`)
   match iterated bit-stepping (`crcBitStepN`), with zero `native_decide` or
   non-standard axioms.
3. **Slice-by-8 and Slice-by-16 equivalence**: exact proof that the shipped
   `update` loop (`src/crc.rs:76-107`) — processing 16-byte chunks, an 8-byte chunk,
   and bytewise tail — equals the bit-level specification on every state and byte slice.
4. **Concatenation / tiling homomorphism**: exact proof that updating CRC across
   arbitrary chunks (such as `unrle_in_place`'s 64 KiB tiles in `src/lib.rs:582-620`)
   produces the identical CRC state.
5. **GF(2) polynomial model & 4-lane 512-bit CLMUL/PMULL folding**:
   formal homomorphism into `(ZMod 2)[X] / (X^32 + POLY)`, proving:
   - `xpowMod n` computes `X^n mod P` (`src/crc.rs:119-130`);
   - `crcUpdateBitwise s bs` computes `(poly(s) * X^(8*len) + poly(bs) * X^32) mod P`;
   - 4×128-bit lane folding with `K_HI = xpowMod 576`, `K_LO = xpowMod 512`
     (`clmul_update` at `src/crc.rs:136-177` and `pmull_update` at `src/crc.rs:188-235`)
     preserves congruence mod `P` and equals `crcUpdateBitwise` for every `data.length ≥ 128`.
6. **Combined stream CRC (`src/stream.rs:284`, `src/lib.rs:1463-1474`)**:
   `combined = combined.rotate_left(1) ^ block_crc` and its associative range-combining
   identity `combineCrcs (a ++ b) = rotlN b.length (combineCrcs a) ^^^ combineCrcs b`.
-/

@[expose] public section

namespace LeanBwt.BackEnd

open Polynomial

/-! ## 0. Elementary `BitVec` / `UInt32` / `UInt8` Bit-Access Helpers -/

private theorem bv_getLsbD_ge {n : Nat} (v : BitVec n) (i : Nat) (hi : n ≤ i) :
    v.getLsbD i = false := by
  have hlt : v.toNat < 2 ^ i :=
    lt_of_lt_of_le v.isLt (Nat.pow_le_pow_right (by omega) hi)
  change v.toNat.testBit i = false
  rw [Nat.testBit_eq_decide_div_mod_eq, Nat.div_eq_of_lt hlt]
  decide

private theorem uint32_shl_getLsbD (x k : UInt32) (hk : k.toNat < 32) (i : Nat) (hi : i < 32) :
    (x <<< k).toBitVec.getLsbD i =
      (!decide (i < k.toNat) && x.toBitVec.getLsbD (i - k.toNat)) := by
  have hk_mod : k.toNat % 32 = k.toNat := Nat.mod_eq_of_lt hk
  have hnat : (x <<< k).toNat = (x.toNat <<< k.toNat) % 2 ^ 32 := by
    rw [UInt32.toNat_shiftLeft, hk_mod]
  change (x <<< k).toNat.testBit i = (!decide (i < k.toNat) && x.toNat.testBit (i - k.toNat))
  rw [hnat, Nat.testBit_mod_two_pow, Nat.testBit_shiftLeft]
  by_cases hlt : i < k.toNat
  · simp [hi, hlt, show ¬(k.toNat ≤ i) by omega]
  · simp [hi, hlt, show k.toNat ≤ i by omega]

private theorem uint32_shr_getLsbD (x k : UInt32) (hk : k.toNat < 32) (i : Nat) :
    (x >>> k).toBitVec.getLsbD i = x.toBitVec.getLsbD (i + k.toNat) := by
  have hk_mod : k.toNat % 32 = k.toNat := Nat.mod_eq_of_lt hk
  have hnat : (x >>> k).toNat = x.toNat >>> k.toNat := by
    rw [UInt32.toNat_shiftRight, hk_mod]
  change (x >>> k).toNat.testBit i = x.toNat.testBit (i + k.toNat)
  rw [hnat, Nat.testBit_shiftRight]
  congr 1; omega

private theorem uint32_toUInt8_getLsbD (x : UInt32) (i : Nat) (hi : i < 8) :
    x.toUInt8.toBitVec.getLsbD i = x.toBitVec.getLsbD i := by
  change (x.toNat % 2 ^ 8).testBit i = x.toNat.testBit i
  rw [Nat.testBit_mod_two_pow]
  simp [hi]

private theorem uint8_toUInt32_getLsbD (b : UInt8) (i : Nat) :
    b.toUInt32.toBitVec.getLsbD i = (decide (i < 8) && b.toBitVec.getLsbD i) := by
  by_cases hi : i < 8
  · simp only [hi, decide_true, Bool.true_and]
    change b.toNat.testBit i = b.toNat.testBit i; rfl
  · simp only [hi, decide_false, Bool.false_and]
    have hlt : b.toNat < 2 ^ i := by
      have hb : b.toNat < 2 ^ 8 := b.toBitVec.isLt
      exact lt_of_lt_of_le hb (Nat.pow_le_pow_right (by omega) (by omega))
    change b.toNat.testBit i = false
    rw [Nat.testBit_eq_decide_div_mod_eq, Nat.div_eq_of_lt hlt]
    decide

private theorem uint8_toUInt32_getLsbD_high (b : UInt8) (i : Nat) (hi : 8 ≤ i) :
    b.toUInt32.toBitVec.getLsbD i = false := by
  rw [uint8_toUInt32_getLsbD]
  simp [show ¬(i < 8) by omega]

/-! ## 1. Constants and Bit-Level CRC-32/BZIP2 Specification -/

/-- Normal (MSB-first, non-reflected) CRC-32/BZIP2 generator polynomial without `x^32`:
`0x04C1_1DB7` (`src/crc.rs:8`). -/
def crcPoly : UInt32 := 0x04C11DB7

/-- `crcPoly` as a 32-bit bitvector. -/
def crcPolyBV : BitVec 32 := crcPoly.toBitVec

/-- Initial CRC-32/BZIP2 register state (`!0u32 = 0xFFFF_FFFF`). -/
def crcInit : UInt32 := 0xFFFFFFFF

/-- Final CRC-32/BZIP2 XOR (`!s`). -/
def crcFinalize (s : UInt32) : UInt32 := ~~~s

/-- Single MSB-first bit step on `BitVec 32`. -/
def crcBitStepBV (r : BitVec 32) : BitVec 32 :=
  if r.msb then (r <<< 1) ^^^ crcPolyBV else r <<< 1

/-- Iterate `crcBitStepBV` `k` times. -/
def crcBitStepNBV : Nat → BitVec 32 → BitVec 32
  | 0, r => r
  | k + 1, r => crcBitStepBV (crcBitStepNBV k r)

/-- Single MSB-first bit step on `UInt32`, matching `src/crc.rs:15-19`. -/
def crcBitStep (r : UInt32) : UInt32 :=
  if (r &&& 0x80000000) != 0 then (r <<< 1) ^^^ crcPoly else r <<< 1

/-- Iterate `crcBitStep` `k` times. -/
def crcBitStepN : Nat → UInt32 → UInt32
  | 0, r => r
  | k + 1, r => crcBitStep (crcBitStepN k r)

private theorem bv_and_msb_ne_zero (r : BitVec 32) :
    ((r &&& 0x80000000#32) != 0#32) = r.msb := by
  have hmask : ∀ i : Nat, i < 32 → (0x80000000#32).getLsbD i = decide (i = 31) := by
    intro i hi
    interval_cases i <;> rfl
  cases hmsb : r.msb with
  | false =>
    have hzero : (r &&& 0x80000000#32) = 0#32 := by
      apply BitVec.eq_of_getLsbD_eq
      intro i hi
      rw [BitVec.getLsbD_and, BitVec.getLsbD_zero, hmask i hi]
      by_cases h31 : i = 31
      · subst h31
        have hr31 : r.getLsbD 31 = false := by
          simpa [BitVec.msb_eq_getLsbD_last] using hmsb
        rw [hr31]; decide
      · simp [h31]
    rw [hzero]; rfl
  | true =>
    have hne : (r &&& 0x80000000#32) ≠ 0#32 := by
      intro heq
      have hbit := congrArg (fun v : BitVec 32 => v.getLsbD 31) heq
      rw [BitVec.getLsbD_and, BitVec.getLsbD_zero, hmask 31 (by omega)] at hbit
      have hr31 : r.getLsbD 31 = true := by
        simpa [BitVec.msb_eq_getLsbD_last] using hmsb
      rw [hr31] at hbit
      exact Bool.noConfusion hbit
    simp [hne]

theorem crcBitStep_toBitVec (r : UInt32) :
    (crcBitStep r).toBitVec = crcBitStepBV r.toBitVec := by
  unfold crcBitStep crcBitStepBV
  have hcond : ((r &&& 0x80000000) != 0) = r.toBitVec.msb := by
    have h1 : ((r &&& 0x80000000) != 0) = ((r.toBitVec &&& 0x80000000#32) != 0#32) := by
      simp [bne, BEq.beq, UInt32.toBitVec_and, UInt32.eq_iff_toBitVec_eq]
    rw [h1, bv_and_msb_ne_zero]
  rw [hcond]
  cases r.toBitVec.msb <;> simp [crcPolyBV]

theorem crcBitStepN_toBitVec (k : Nat) (r : UInt32) :
    (crcBitStepN k r).toBitVec = crcBitStepNBV k r.toBitVec := by
  induction k with
  | zero => rfl
  | succ k ih =>
    simp only [crcBitStepN, crcBitStepNBV, crcBitStep_toBitVec, ih]

/-! ## 2. GF(2) Linearity of Bit-Stepping -/

theorem crcBitStepBV_zero : crcBitStepBV 0#32 = 0#32 := by
  rfl

theorem crcBitStepBV_xor (a b : BitVec 32) :
    crcBitStepBV (a ^^^ b) = crcBitStepBV a ^^^ crcBitStepBV b := by
  unfold crcBitStepBV
  rw [BitVec.msb_xor, BitVec.shiftLeft_xor_distrib]
  cases a.msb <;> cases b.msb <;>
    simp only [Bool.xor_false, Bool.xor_true, Bool.not_false, Bool.not_true,
      Bool.false_eq_true, ↓reduceIte]
  · rw [BitVec.xor_assoc]
  · rw [BitVec.xor_assoc, BitVec.xor_comm (b <<< 1) crcPolyBV, ← BitVec.xor_assoc]
  · rw [BitVec.xor_assoc, BitVec.xor_comm crcPolyBV ((b <<< 1) ^^^ crcPolyBV),
        BitVec.xor_assoc, BitVec.xor_self, BitVec.xor_zero]

theorem crcBitStepNBV_zero (k : Nat) : crcBitStepNBV k 0#32 = 0#32 := by
  induction k with
  | zero => rfl
  | succ k ih => simp [crcBitStepNBV, ih, crcBitStepBV_zero]

theorem crcBitStepNBV_xor (k : Nat) (a b : BitVec 32) :
    crcBitStepNBV k (a ^^^ b) = crcBitStepNBV k a ^^^ crcBitStepNBV k b := by
  induction k with
  | zero => rfl
  | succ k ih => simp [crcBitStepNBV, ih, crcBitStepBV_xor]

theorem crcBitStepNBV_add (j k : Nat) (r : BitVec 32) :
    crcBitStepNBV (j + k) r = crcBitStepNBV k (crcBitStepNBV j r) := by
  induction k with
  | zero => rfl
  | succ k ih =>
    rw [← Nat.add_assoc, crcBitStepNBV, crcBitStepNBV, ih]

theorem crcBitStepN_zero (k : Nat) : crcBitStepN k 0 = 0 := by
  apply UInt32.eq_of_toBitVec_eq
  rw [crcBitStepN_toBitVec]
  exact crcBitStepNBV_zero k

theorem crcBitStepN_xor (k : Nat) (a b : UInt32) :
    crcBitStepN k (a ^^^ b) = crcBitStepN k a ^^^ crcBitStepN k b := by
  apply UInt32.eq_of_toBitVec_eq
  simp only [crcBitStepN_toBitVec, UInt32.toBitVec_xor]
  exact crcBitStepNBV_xor k a.toBitVec b.toBitVec

theorem crcBitStepN_add (j k : Nat) (r : UInt32) :
    crcBitStepN (j + k) r = crcBitStepN k (crcBitStepN j r) := by
  apply UInt32.eq_of_toBitVec_eq
  simp only [crcBitStepN_toBitVec]
  exact crcBitStepNBV_add j k r.toBitVec

/-- When the top `k` bits of `r` are zero, `k` CRC bit-steps never trigger polynomial
reduction and reduce to a pure left shift by `k`. -/
theorem crcBitStepNBV_of_high_zero (k : Nat) (hk : k ≤ 32) (r : BitVec 32)
    (h : ∀ j, j < k → r.getLsbD (31 - j) = false) :
    crcBitStepNBV k r = r <<< k := by
  induction k with
  | zero => simp [crcBitStepNBV]
  | succ k ih =>
    have hprev : crcBitStepNBV k r = r <<< k :=
      ih (by omega) (fun j hj => h j (by omega))
    simp only [crcBitStepNBV, hprev, crcBitStepBV]
    have hmsb : (r <<< k).msb = false := by
      rw [BitVec.msb_eq_getLsbD_last]
      change (r <<< k).getLsbD 31 = false
      rw [BitVec.getLsbD_shiftLeft]
      have hlt : ¬ (31 < k) := by omega
      simp only [show (31 < (32 : Nat)) = true by decide, hlt]
      exact h k (by omega)
    rw [hmsb]
    simp only [Bool.false_eq_true, ↓reduceIte]
    apply BitVec.eq_of_getLsbD_eq
    intro i hi
    simp only [BitVec.getLsbD_shiftLeft]
    by_cases h1 : i < k + 1
    · by_cases h0 : i = 0
      · subst h0; simp
      · have hlt : i - 1 < k := by omega
        simp [hi, h1, h0, hlt, show i - 1 < 32 by omega]
    · have h0 : ¬ (i < 1) := by omega
      have hge : ¬ (i - 1 < k) := by omega
      have heq : i - 1 - k = i - (k + 1) := by omega
      simp [hi, h1, h0, hge, show i - 1 < 32 by omega, heq]

/-! ## 3. Byte-Level Bitwise Spec, Lookup Table `table0`, and 16-Table `tableJ` -/

/-- Bitwise CRC-32/BZIP2 byte update: XOR byte `b` into the top 8 bits of `s` and step 8 bits. -/
def crcByteBitwise (s : UInt32) (b : UInt8) : UInt32 :=
  crcBitStepN 8 (s ^^^ (b.toUInt32 <<< 24))

/-- Bitwise CRC-32/BZIP2 update over a list of bytes. -/
def crcUpdateBitwise (s : UInt32) (bs : List UInt8) : UInt32 :=
  bs.foldl crcByteBitwise s

/-- Full CRC-32/BZIP2 checksum of `bs` (bitwise reference). -/
def crc32Bitwise (bs : List UInt8) : UInt32 :=
  crcFinalize (crcUpdateBitwise crcInit bs)

/-- Primary 256-entry lookup table `t[0][i]` (`src/crc.rs:12-21`). -/
def table0 (i : UInt8) : UInt32 :=
  crcBitStepN 8 (i.toUInt32 <<< 24)

/-- Single-byte table lookup step (`src/crc.rs:112`). -/
def crcByteLut (s : UInt32) (b : UInt8) : UInt32 :=
  (s <<< 8) ^^^ table0 ((s >>> 24).toUInt8 ^^^ b)

/-- Bytewise table-lookup update (`src/crc.rs:109-115`). -/
def crcUpdateLut (s : UInt32) (bs : List UInt8) : UInt32 :=
  bs.foldl crcByteLut s

/-- Full CRC-32/BZIP2 checksum via `table0`. -/
def crc32Lut (bs : List UInt8) : UInt32 :=
  crcFinalize (crcUpdateLut crcInit bs)

/-- 16-table slice-by-16 recurrence `t[j][i]` (`src/crc.rs:27-38`). -/
def tableJ : Nat → UInt8 → UInt32
  | 0, i => table0 i
  | j + 1, i =>
    let prev := tableJ j i
    (prev <<< 8) ^^^ table0 (prev >>> 24).toUInt8

private theorem top_byte_split_bv (s : UInt32) (b : UInt8) :
    (s ^^^ (b.toUInt32 <<< 24)).toBitVec =
      ((((s >>> 24).toUInt8 ^^^ b).toUInt32 <<< 24)).toBitVec ^^^
        (s.toBitVec &&& 0x00FFFFFF#32) := by
  have hmask : ∀ i : Nat, i < 32 → (0x00FFFFFF#32).getLsbD i = decide (i < 24) := by
    intro i hi
    interval_cases i <;> rfl
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  simp only [UInt32.toBitVec_xor, BitVec.getLsbD_xor, BitVec.getLsbD_and, hmask i hi]
  rw [uint32_shl_getLsbD b.toUInt32 24 (by decide) i hi,
      uint32_shl_getLsbD ((s >>> 24).toUInt8 ^^^ b).toUInt32 24 (by decide) i hi]
  have h24 : (24 : UInt32).toNat = 24 := rfl
  rw [h24]
  by_cases hlt : i < 24
  · simp [hlt]
  · have hsub : i - 24 < 8 := by omega
    rw [uint8_toUInt32_getLsbD b (i - 24),
        uint8_toUInt32_getLsbD ((s >>> 24).toUInt8 ^^^ b) (i - 24)]
    simp only [hlt, decide_false, Bool.not_false, Bool.true_and, Bool.and_false, Bool.xor_false,
      hsub, decide_true, UInt8.toBitVec_xor, BitVec.getLsbD_xor]
    rw [uint32_toUInt8_getLsbD (s >>> 24) (i - 24) hsub,
        uint32_shr_getLsbD s 24 (by decide) (i - 24), h24,
        show i - 24 + 24 = i by omega]

private theorem low24_step8_eq_shl8 (s : UInt32) :
    crcBitStepNBV 8 (s.toBitVec &&& 0x00FFFFFF#32) = (s <<< 8).toBitVec := by
  have hmask : ∀ i : Nat, i < 32 → (0x00FFFFFF#32).getLsbD i = decide (i < 24) := by
    intro i hi
    interval_cases i <;> rfl
  rw [crcBitStepNBV_of_high_zero 8 (by omega) _ (fun j hj => by
    simp [BitVec.getLsbD_and, hmask (31 - j) (by omega), show ¬(31 - j < 24) by omega])]
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  rw [BitVec.getLsbD_shiftLeft, uint32_shl_getLsbD s 8 (by decide) i hi]
  have h8 : (8 : UInt32).toNat = 8 := rfl
  rw [h8]
  by_cases hlt : i < 8
  · simp [hi, hlt]
  · simp [hi, hlt, BitVec.getLsbD_and, hmask (i - 8) (by omega), show i - 8 < 24 by omega]

/-- **256-entry LUT Equivalence (`src/crc.rs:12-21, 109-115`)**:
table-driven byte stepping equals bit-level CRC-32/BZIP2 byte stepping for every `(s, b)`. -/
theorem crcByteLut_eq_bitwise (s : UInt32) (b : UInt8) :
    crcByteLut s b = crcByteBitwise s b := by
  apply UInt32.eq_of_toBitVec_eq
  unfold crcByteLut crcByteBitwise table0
  rw [crcBitStepN_toBitVec, top_byte_split_bv s b, crcBitStepNBV_xor, low24_step8_eq_shl8]
  simp only [UInt32.toBitVec_xor, crcBitStepN_toBitVec]
  rw [BitVec.xor_comm]

theorem crcUpdateLut_eq_bitwise (s : UInt32) (bs : List UInt8) :
    crcUpdateLut s bs = crcUpdateBitwise s bs := by
  unfold crcUpdateLut crcUpdateBitwise
  induction bs generalizing s with
  | nil => rfl
  | cons b bs ih =>
    simp only [List.foldl_cons, crcByteLut_eq_bitwise]
    exact ih _

theorem crc32Lut_eq_bitwise (bs : List UInt8) :
    crc32Lut bs = crc32Bitwise bs := by
  simp only [crc32Lut, crc32Bitwise, crcUpdateLut_eq_bitwise]

/-- **16-Table Recurrence Identity (`src/crc.rs:27-38`)**:
entry `t[j][i]` equals `8 * (j + 1)` bit-steps applied to `i << 24`. -/
theorem tableJ_eq_stepN (j : Nat) (i : UInt8) :
    tableJ j i = crcBitStepN (8 * (j + 1)) (i.toUInt32 <<< 24) := by
  induction j with
  | zero => rfl
  | succ j ih =>
    unfold tableJ
    rw [ih]
    have hstep : ((crcBitStepN (8 * (j + 1)) (i.toUInt32 <<< 24) <<< 8) ^^^
        table0 ((crcBitStepN (8 * (j + 1)) (i.toUInt32 <<< 24) >>> 24).toUInt8)) =
        crcByteLut (crcBitStepN (8 * (j + 1)) (i.toUInt32 <<< 24)) 0 := by
      unfold crcByteLut
      simp
    rw [hstep, crcByteLut_eq_bitwise]
    unfold crcByteBitwise
    have hzero : (0 : UInt8).toUInt32 <<< 24 = 0 := by decide
    rw [hzero, UInt32.xor_zero, ← crcBitStepN_add]
    congr 1

/-! ## 4. Concatenation / Tiling Homomorphism and Affine Linearity -/

/-- **Chunk / Tile Concatenation Theorem (`src/lib.rs:582-620`)**:
updating CRC across `a ++ b` equals updating across `a` then `b`. -/
theorem crcUpdateBitwise_append (s : UInt32) (a b : List UInt8) :
    crcUpdateBitwise s (a ++ b) = crcUpdateBitwise (crcUpdateBitwise s a) b := by
  unfold crcUpdateBitwise
  exact List.foldl_append

/-- Updating CRC across arbitrary chunks (e.g. 64 KiB tiles) equals updating across their concatenation. -/
theorem crcUpdateBitwise_flatten (s : UInt32) (chunks : List (List UInt8)) :
    chunks.foldl crcUpdateBitwise s = crcUpdateBitwise s chunks.flatten := by
  induction chunks generalizing s with
  | nil => rfl
  | cons c cs ih =>
    simp only [List.foldl_cons, List.flatten_cons, crcUpdateBitwise_append]
    exact ih _

/-- **GF(2) Affine Linearity Theorem**:
`crcUpdateBitwise (a ^^^ b) bs = crcBitStepN (8 * bs.length) a ^^^ crcUpdateBitwise b bs`. -/
theorem crcUpdateBitwise_xor_linear (a b : UInt32) (bs : List UInt8) :
    crcUpdateBitwise (a ^^^ b) bs =
      crcBitStepN (8 * bs.length) a ^^^ crcUpdateBitwise b bs := by
  induction bs generalizing a b with
  | nil => simp [crcUpdateBitwise, crcBitStepN]
  | cons x xs ih =>
    simp only [crcUpdateBitwise, List.foldl_cons, List.length_cons]
    have hstep : crcByteBitwise (a ^^^ b) x = crcBitStepN 8 a ^^^ crcByteBitwise b x := by
      unfold crcByteBitwise
      rw [UInt32.xor_assoc, crcBitStepN_xor]
    rw [hstep]
    change crcUpdateBitwise (crcBitStepN 8 a ^^^ crcByteBitwise b x) xs = _
    rw [ih (crcBitStepN 8 a) (crcByteBitwise b x), ← crcBitStepN_add]
    congr 1
    · congr 1; omega

theorem crcUpdateBitwise_from_zero (s : UInt32) (bs : List UInt8) :
    crcUpdateBitwise s bs = crcBitStepN (8 * bs.length) s ^^^ crcUpdateBitwise 0 bs := by
  simpa [UInt32.xor_zero] using crcUpdateBitwise_xor_linear s 0 bs

/-! ## 5. Slice-by-8 and Slice-by-16 Exactness (`src/crc.rs:76-107`) -/

/-- Big-endian 4-byte pack (`u32::from_be_bytes`). -/
def fromBeBytes4 (b0 b1 b2 b3 : UInt8) : UInt32 :=
  (b0.toUInt32 <<< 24) ^^^ (b1.toUInt32 <<< 16) ^^^ (b2.toUInt32 <<< 8) ^^^ b3.toUInt32

/-- Extract big-endian bytes of a `UInt32`: byte 3 is MSB (`x >>> 24`), byte 0 is LSB (`x`). -/
def u32Byte3 (x : UInt32) : UInt8 := (x >>> 24).toUInt8
def u32Byte2 (x : UInt32) : UInt8 := (x >>> 16).toUInt8
def u32Byte1 (x : UInt32) : UInt8 := (x >>> 8).toUInt8
def u32Byte0 (x : UInt32) : UInt8 := x.toUInt8

theorem u32_eq_fromBeBytes4 (x : UInt32) :
    x = fromBeBytes4 (u32Byte3 x) (u32Byte2 x) (u32Byte1 x) (u32Byte0 x) := by
  apply UInt32.eq_of_toBitVec_eq
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  unfold fromBeBytes4 u32Byte3 u32Byte2 u32Byte1 u32Byte0
  simp only [UInt32.toBitVec_xor, BitVec.getLsbD_xor]
  rw [uint32_shl_getLsbD _ 24 (by decide) i hi,
      uint32_shl_getLsbD _ 16 (by decide) i hi,
      uint32_shl_getLsbD _ 8 (by decide) i hi]
  have h24 : (24 : UInt32).toNat = 24 := rfl
  have h16 : (16 : UInt32).toNat = 16 := rfl
  have h8 : (8 : UInt32).toNat = 8 := rfl
  rw [h24, h16, h8,
      uint8_toUInt32_getLsbD _ (i - 24),
      uint8_toUInt32_getLsbD _ (i - 16),
      uint8_toUInt32_getLsbD _ (i - 8),
      uint8_toUInt32_getLsbD _ i]
  by_cases hi8 : i < 8
  · simp [hi8, show i < 16 by omega, show i < 24 by omega]
  · by_cases hi16 : i < 16
    · have hsub : i - 8 < 8 := by omega
      simp [hi8, hi16, show i < 24 by omega, hsub]
      congr 1; omega
    · by_cases hi24 : i < 24
      · have hsub : i - 16 < 8 := by omega
        simp [hi8, hi16, hi24, hsub, show ¬(i - 8 < 8) by omega]
        congr 1; omega
      · have hsub : i - 24 < 8 := by omega
        simp [hi8, hi16, hi24, hsub, show ¬(i - 16 < 8) by omega, show ¬(i - 8 < 8) by omega]
        congr 1; omega

private theorem crcBitStepN_shift_byte (b : UInt8) (sh : UInt32) (k : Nat)
    (hsh : sh.toNat + k = 24) :
    crcBitStepN k (b.toUInt32 <<< sh) = b.toUInt32 <<< 24 := by
  apply UInt32.eq_of_toBitVec_eq
  rw [crcBitStepN_toBitVec]
  rw [crcBitStepNBV_of_high_zero k (by omega) _ (fun j hj => by
    rw [uint32_shl_getLsbD b.toUInt32 sh (by omega) (31 - j) (by omega)]
    by_cases hlt : 31 - j < sh.toNat
    · simp [hlt]
    · have hhi : b.toUInt32.toBitVec.getLsbD (31 - j - sh.toNat) = false :=
        uint8_toUInt32_getLsbD_high b (31 - j - sh.toNat) (by omega)
      rw [hhi]; simp [hlt])]
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  rw [BitVec.getLsbD_shiftLeft, uint32_shl_getLsbD b.toUInt32 24 (by decide) i hi]
  have h24 : (24 : UInt32).toNat = 24 := rfl
  rw [h24]
  by_cases hlt_k : i < k
  · simp [hi, hlt_k, show i < 24 by omega]
  · simp only [hi, hlt_k, decide_true, decide_false, Bool.not_false, Bool.true_and]
    rw [uint32_shl_getLsbD b.toUInt32 sh (by omega) (i - k) (by omega)]
    by_cases hlt24 : i < 24
    · simp [hlt24, show i - k < sh.toNat by omega]
    · simp [hlt24, show ¬(i - k < sh.toNat) by omega, show i - k - sh.toNat = i - 24 by omega]

private theorem crcBitStepN_8_shl16 (b : UInt8) :
    crcBitStepN 8 (b.toUInt32 <<< 16) = b.toUInt32 <<< 24 :=
  crcBitStepN_shift_byte b 16 8 (by decide)

private theorem crcBitStepN_16_shl8 (b : UInt8) :
    crcBitStepN 16 (b.toUInt32 <<< 8) = b.toUInt32 <<< 24 :=
  crcBitStepN_shift_byte b 8 16 (by decide)

private theorem crcBitStepN_24_self (b : UInt8) :
    crcBitStepN 24 b.toUInt32 = b.toUInt32 <<< 24 := by
  have h := crcBitStepN_shift_byte b 0 24 (by decide)
  have h0 : b.toUInt32 <<< 0 = b.toUInt32 := by
    apply UInt32.eq_of_toBitVec_eq; simp
  rwa [h0] at h

/-- Four-byte CRC update reduces to `crcBitStepN 32 (s ^^^ fromBeBytes4 b0 b1 b2 b3)`. -/
theorem crcUpdateBitwise_fourBytes (s : UInt32) (b0 b1 b2 b3 : UInt8) :
    crcUpdateBitwise s [b0, b1, b2, b3] =
      crcBitStepN 32 (s ^^^ fromBeBytes4 b0 b1 b2 b3) := by
  simp only [crcUpdateBitwise, List.foldl_cons, List.foldl_nil, crcByteBitwise]
  rw [← crcBitStepN_8_shl16 b1, ← crcBitStepN_xor, ← crcBitStepN_add]
  rw [← crcBitStepN_16_shl8 b2, ← crcBitStepN_xor, ← crcBitStepN_add]
  rw [← crcBitStepN_24_self b3, ← crcBitStepN_xor, ← crcBitStepN_add]
  unfold fromBeBytes4
  simp only [UInt32.xor_assoc]

/-- Stepping any 32-bit word `x` by `8 * k` bits (`k ≥ 4`) decomposes into 4 lookups in `tableJ`. -/
theorem crcBitStepN_fourBytes (k : Nat) (hk : 4 ≤ k) (x : UInt32) :
    crcBitStepN (8 * k) x =
      tableJ (k - 1) (u32Byte3 x) ^^^
      tableJ (k - 2) (u32Byte2 x) ^^^
      tableJ (k - 3) (u32Byte1 x) ^^^
      tableJ (k - 4) (u32Byte0 x) := by
  conv_lhs => rw [u32_eq_fromBeBytes4 x]
  unfold fromBeBytes4
  simp only [crcBitStepN_xor]
  have h3 : crcBitStepN (8 * k) ((u32Byte3 x).toUInt32 <<< 24) = tableJ (k - 1) (u32Byte3 x) := by
    rw [tableJ_eq_stepN]; congr 1; omega
  have h2 : crcBitStepN (8 * k) ((u32Byte2 x).toUInt32 <<< 16) = tableJ (k - 2) (u32Byte2 x) := by
    rw [show 8 * k = 8 + 8 * (k - 1) by omega, crcBitStepN_add,
        crcBitStepN_8_shl16, tableJ_eq_stepN]
    congr 1; omega
  have h1 : crcBitStepN (8 * k) ((u32Byte1 x).toUInt32 <<< 8) = tableJ (k - 3) (u32Byte1 x) := by
    rw [show 8 * k = 16 + 8 * (k - 2) by omega, crcBitStepN_add,
        crcBitStepN_16_shl8, tableJ_eq_stepN]
    congr 1; omega
  have h0 : crcBitStepN (8 * k) (u32Byte0 x).toUInt32 = tableJ (k - 4) (u32Byte0 x) := by
    rw [show 8 * k = 24 + 8 * (k - 3) by omega, crcBitStepN_add,
        crcBitStepN_24_self, tableJ_eq_stepN]
    congr 1; omega
  rw [h3, h2, h1, h0]

/-- Stepping `fromBeBytes4 b0 b1 b2 b3` by `8 * k` bits (`k ≥ 4`) directly yields
4 lookups in `tableJ` on `(b0, b1, b2, b3)`. -/
theorem crcBitStepN_fromBeBytes4 (k : Nat) (hk : 4 ≤ k) (b0 b1 b2 b3 : UInt8) :
    crcBitStepN (8 * k) (fromBeBytes4 b0 b1 b2 b3) =
      tableJ (k - 1) b0 ^^^ tableJ (k - 2) b1 ^^^ tableJ (k - 3) b2 ^^^ tableJ (k - 4) b3 := by
  unfold fromBeBytes4
  simp only [crcBitStepN_xor]
  have h3 : crcBitStepN (8 * k) (b0.toUInt32 <<< 24) = tableJ (k - 1) b0 := by
    rw [tableJ_eq_stepN]; congr 1; omega
  have h2 : crcBitStepN (8 * k) (b1.toUInt32 <<< 16) = tableJ (k - 2) b1 := by
    rw [show 8 * k = 8 + 8 * (k - 1) by omega, crcBitStepN_add,
        crcBitStepN_8_shl16, tableJ_eq_stepN]
    congr 1; omega
  have h1 : crcBitStepN (8 * k) (b2.toUInt32 <<< 8) = tableJ (k - 3) b2 := by
    rw [show 8 * k = 16 + 8 * (k - 2) by omega, crcBitStepN_add,
        crcBitStepN_16_shl8, tableJ_eq_stepN]
    congr 1; omega
  have h0 : crcBitStepN (8 * k) b3.toUInt32 = tableJ (k - 4) b3 := by
    rw [show 8 * k = 24 + 8 * (k - 3) by omega, crcBitStepN_add,
        crcBitStepN_24_self, tableJ_eq_stepN]
    congr 1; omega
  rw [h3, h2, h1, h0]

/-- Single slice-by-8 step matching `src/crc.rs:101-106`. -/
def crcSlice8Step (s : UInt32) (b0 b1 b2 b3 b4 b5 b6 b7 : UInt8) : UInt32 :=
  let s' := s ^^^ fromBeBytes4 b0 b1 b2 b3
  tableJ 7 (u32Byte3 s') ^^^ tableJ 6 (u32Byte2 s') ^^^
  tableJ 5 (u32Byte1 s') ^^^ tableJ 4 (u32Byte0 s') ^^^
  tableJ 3 b4 ^^^ tableJ 2 b5 ^^^ tableJ 1 b6 ^^^ tableJ 0 b7

/-- Single slice-by-16 step matching `src/crc.rs:84-99`. -/
def crcSlice16Step (s : UInt32)
    (b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 b10 b11 b12 b13 b14 b15 : UInt8) : UInt32 :=
  let s' := s ^^^ fromBeBytes4 b0 b1 b2 b3
  tableJ 15 (u32Byte3 s') ^^^ tableJ 14 (u32Byte2 s') ^^^
  tableJ 13 (u32Byte1 s') ^^^ tableJ 12 (u32Byte0 s') ^^^
  tableJ 11 b4 ^^^ tableJ 10 b5 ^^^ tableJ 9 b6 ^^^ tableJ 8 b7 ^^^
  tableJ 7 b8 ^^^ tableJ 6 b9 ^^^ tableJ 5 b10 ^^^ tableJ 4 b11 ^^^
  tableJ 3 b12 ^^^ tableJ 2 b13 ^^^ tableJ 1 b14 ^^^ tableJ 0 b15

private theorem crcUpdateBitwise_zero_fourBytes (b0 b1 b2 b3 : UInt8) :
    crcUpdateBitwise 0 [b0, b1, b2, b3] =
      tableJ 3 b0 ^^^ tableJ 2 b1 ^^^ tableJ 1 b2 ^^^ tableJ 0 b3 := by
  rw [crcUpdateBitwise_fourBytes, UInt32.zero_xor]
  exact crcBitStepN_fromBeBytes4 4 (by omega) b0 b1 b2 b3

/-- **Slice-by-8 Exactness (`src/crc.rs:101-106`)**. -/
theorem crcSlice8Step_eq_bitwise (s : UInt32) (b0 b1 b2 b3 b4 b5 b6 b7 : UInt8) :
    crcSlice8Step s b0 b1 b2 b3 b4 b5 b6 b7 =
      crcUpdateBitwise s [b0, b1, b2, b3, b4, b5, b6, b7] := by
  have hsplit : [b0, b1, b2, b3, b4, b5, b6, b7] = [b0, b1, b2, b3] ++ [b4, b5, b6, b7] := rfl
  rw [hsplit, crcUpdateBitwise_append, crcUpdateBitwise_fourBytes s b0 b1 b2 b3,
      crcUpdateBitwise_from_zero _ [b4, b5, b6, b7], ← crcBitStepN_add]
  have hlen : 32 + 8 * [b4, b5, b6, b7].length = 8 * 8 := by simp
  rw [hlen, crcBitStepN_fourBytes 8 (by omega), crcUpdateBitwise_zero_fourBytes]
  unfold crcSlice8Step
  simp only [UInt32.xor_assoc]

/-- **Slice-by-16 Exactness (`src/crc.rs:84-99`)**. -/
theorem crcSlice16Step_eq_bitwise (s : UInt32)
    (b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 b10 b11 b12 b13 b14 b15 : UInt8) :
    crcSlice16Step s b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 b10 b11 b12 b13 b14 b15 =
      crcUpdateBitwise s [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15] := by
  have hsplit : [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15] =
      ([b0, b1, b2, b3] ++ [b4, b5, b6, b7]) ++ ([b8, b9, b10, b11] ++ [b12, b13, b14, b15]) := rfl
  rw [hsplit, crcUpdateBitwise_append, crcUpdateBitwise_append, crcUpdateBitwise_append]
  rw [crcUpdateBitwise_fourBytes s b0 b1 b2 b3]
  rw [crcUpdateBitwise_from_zero _ [b4, b5, b6, b7], ← crcBitStepN_add]
  rw [crcUpdateBitwise_from_zero _ [b8, b9, b10, b11], crcBitStepN_xor, ← crcBitStepN_add]
  rw [crcUpdateBitwise_from_zero _ [b12, b13, b14, b15], crcBitStepN_xor, crcBitStepN_xor,
      ← crcBitStepN_add]
  have h16 : 32 + 8 * [b4, b5, b6, b7].length + 8 * [b8, b9, b10, b11].length +
      8 * [b12, b13, b14, b15].length = 8 * 16 := by simp
  rw [h16, crcBitStepN_fourBytes 16 (by omega)]
  have hmid1 : crcBitStepN (8 * [b12, b13, b14, b15].length)
      (crcBitStepN (8 * [b8, b9, b10, b11].length) (crcUpdateBitwise 0 [b4, b5, b6, b7])) =
      tableJ 11 b4 ^^^ tableJ 10 b5 ^^^ tableJ 9 b6 ^^^ tableJ 8 b7 := by
    rw [← crcBitStepN_add, crcUpdateBitwise_fourBytes 0 b4 b5 b6 b7, UInt32.zero_xor,
        ← crcBitStepN_add]
    have h12 : 32 + (8 * [b8, b9, b10, b11].length + 8 * [b12, b13, b14, b15].length) = 8 * 12 := by
      simp
    rw [h12]
    exact crcBitStepN_fromBeBytes4 12 (by omega) b4 b5 b6 b7
  have hmid2 : crcBitStepN (8 * [b12, b13, b14, b15].length)
      (crcUpdateBitwise 0 [b8, b9, b10, b11]) =
      tableJ 7 b8 ^^^ tableJ 6 b9 ^^^ tableJ 5 b10 ^^^ tableJ 4 b11 := by
    rw [crcUpdateBitwise_fourBytes 0 b8 b9 b10 b11, UInt32.zero_xor, ← crcBitStepN_add]
    have h8 : 32 + 8 * [b12, b13, b14, b15].length = 8 * 8 := by simp
    rw [h8]
    exact crcBitStepN_fromBeBytes4 8 (by omega) b8 b9 b10 b11
  rw [hmid1, hmid2, crcUpdateBitwise_zero_fourBytes]
  unfold crcSlice16Step
  simp only [UInt32.xor_assoc]

/-- Exact mirror of `src/crc.rs:76-107` (`update`):
slice-by-16 loop, followed by at most one slice-by-8 step, followed by bytewise `table0` tail. -/
def crcUpdateSliced (s : UInt32) : List UInt8 → UInt32
  | b0 :: b1 :: b2 :: b3 :: b4 :: b5 :: b6 :: b7 ::
    b8 :: b9 :: b10 :: b11 :: b12 :: b13 :: b14 :: b15 :: rest =>
    crcUpdateSliced (crcSlice16Step s b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 b10 b11 b12 b13 b14 b15) rest
  | b0 :: b1 :: b2 :: b3 :: b4 :: b5 :: b6 :: b7 :: rest =>
    crcUpdateLut (crcSlice8Step s b0 b1 b2 b3 b4 b5 b6 b7) rest
  | rest =>
    crcUpdateLut s rest

/-- Full CRC-32/BZIP2 checksum via `crcUpdateSliced`. -/
def crc32Sliced (bs : List UInt8) : UInt32 :=
  crcFinalize (crcUpdateSliced crcInit bs)

/-- **End-to-End Slice-by-16/8/1 Equivalence Theorem (`src/crc.rs:76-107`)**:
for every initial state `s` and byte list `bs`, `crcUpdateSliced` equals `crcUpdateBitwise`. -/
theorem crcUpdateSliced_eq_bitwise (s : UInt32) (bs : List UInt8) :
    crcUpdateSliced s bs = crcUpdateBitwise s bs := by
  induction hn : bs.length using Nat.strong_induction_on generalizing s bs with
  | _ n ih =>
    match bs with
    | b0 :: b1 :: b2 :: b3 :: b4 :: b5 :: b6 :: b7 ::
      b8 :: b9 :: b10 :: b11 :: b12 :: b13 :: b14 :: b15 :: rest =>
      rw [crcUpdateSliced.eq_def]
      dsimp only
      have hlen : rest.length < n := by simp only [List.length_cons] at hn; omega
      rw [ih rest.length hlen _ rest rfl, crcSlice16Step_eq_bitwise, ← crcUpdateBitwise_append]
      rfl
    | [b0, b1, b2, b3, b4, b5, b6, b7] =>
      simp only [crcUpdateSliced, crcUpdateLut_eq_bitwise, crcSlice8Step_eq_bitwise,
        crcUpdateBitwise, List.foldl_nil]
    | [b0, b1, b2, b3, b4, b5, b6, b7, b8] =>
      simp only [crcUpdateSliced, crcUpdateLut_eq_bitwise, crcSlice8Step_eq_bitwise,
        ← crcUpdateBitwise_append]; rfl
    | [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9] =>
      simp only [crcUpdateSliced, crcUpdateLut_eq_bitwise, crcSlice8Step_eq_bitwise,
        ← crcUpdateBitwise_append]; rfl
    | [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10] =>
      simp only [crcUpdateSliced, crcUpdateLut_eq_bitwise, crcSlice8Step_eq_bitwise,
        ← crcUpdateBitwise_append]; rfl
    | [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11] =>
      simp only [crcUpdateSliced, crcUpdateLut_eq_bitwise, crcSlice8Step_eq_bitwise,
        ← crcUpdateBitwise_append]; rfl
    | [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12] =>
      simp only [crcUpdateSliced, crcUpdateLut_eq_bitwise, crcSlice8Step_eq_bitwise,
        ← crcUpdateBitwise_append]; rfl
    | [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13] =>
      simp only [crcUpdateSliced, crcUpdateLut_eq_bitwise, crcSlice8Step_eq_bitwise,
        ← crcUpdateBitwise_append]; rfl
    | [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14] =>
      simp only [crcUpdateSliced, crcUpdateLut_eq_bitwise, crcSlice8Step_eq_bitwise,
        ← crcUpdateBitwise_append]; rfl
    | [] => exact crcUpdateLut_eq_bitwise s []
    | [b0] => exact crcUpdateLut_eq_bitwise s [b0]
    | [b0, b1] => exact crcUpdateLut_eq_bitwise s [b0, b1]
    | [b0, b1, b2] => exact crcUpdateLut_eq_bitwise s [b0, b1, b2]
    | [b0, b1, b2, b3] => exact crcUpdateLut_eq_bitwise s [b0, b1, b2, b3]
    | [b0, b1, b2, b3, b4] => exact crcUpdateLut_eq_bitwise s [b0, b1, b2, b3, b4]
    | [b0, b1, b2, b3, b4, b5] => exact crcUpdateLut_eq_bitwise s [b0, b1, b2, b3, b4, b5]
    | [b0, b1, b2, b3, b4, b5, b6] => exact crcUpdateLut_eq_bitwise s [b0, b1, b2, b3, b4, b5, b6]

theorem crc32Sliced_eq_bitwise (bs : List UInt8) :
    crc32Sliced bs = crc32Bitwise bs := by
  simp only [crc32Sliced, crc32Bitwise, crcUpdateSliced_eq_bitwise]

/-! ## 6. GF(2)[X] Polynomial Homomorphism and 4-Lane CLMUL/PMULL Folding -/

/-- Polynomial representation of an `n`-bit bitvector in `(ZMod 2)[X]`:
bit `i` is the coefficient of `X^i`. -/
noncomputable def bvToPoly {n : Nat} (v : BitVec n) : Polynomial (ZMod 2) :=
  ∑ i ∈ Finset.range n, if v.getLsbD i then (X : Polynomial (ZMod 2)) ^ i else 0

/-- Generator polynomial `P(X) = X^32 + poly(0x04C1_1DB7)` in `(ZMod 2)[X]`. -/
noncomputable def crcModPoly : Polynomial (ZMod 2) :=
  (X : Polynomial (ZMod 2)) ^ 32 + bvToPoly crcPolyBV

/-- Big-endian polynomial of a byte list (first byte is highest degree, `src/crc.rs:141`). -/
noncomputable def bytesToPoly : List UInt8 → Polynomial (ZMod 2)
  | [] => 0
  | b :: bs => bvToPoly b.toBitVec * (X : Polynomial (ZMod 2)) ^ (8 * bs.length) + bytesToPoly bs

private theorem zmod2_add_self (x : ZMod 2) : x + x = 0 := by
  fin_cases x <;> decide

private theorem poly_zmod2_add_self (p : Polynomial (ZMod 2)) : p + p = 0 := by
  ext n
  simp [zmod2_add_self]

theorem bvToPoly_zero (n : Nat) : bvToPoly (0#n) = 0 := by
  unfold bvToPoly
  simp

theorem bvToPoly_one (n : Nat) (hn : 0 < n) : bvToPoly (1#n) = 1 := by
  unfold bvToPoly
  rw [Finset.sum_eq_single 0]
  · simp [hn]
  · intro b hb hne
    have hlt : b < n := Finset.mem_range.mp hb
    have hbit : (1#n).getLsbD b = false := by
      rw [BitVec.getLsbD_ofNat]
      simp only [hlt, decide_true, Bool.true_and, Nat.testBit_eq_decide_div_mod_eq]
      have hpow : 1 < 2 ^ b := Nat.one_lt_two_pow hne
      rw [Nat.div_eq_of_lt hpow]
      decide
    simp [hbit]
  · intro h; exact absurd (Finset.mem_range.mpr hn) h

theorem bvToPoly_xor {n : Nat} (a b : BitVec n) :
    bvToPoly (a ^^^ b) = bvToPoly a + bvToPoly b := by
  unfold bvToPoly
  rw [← Finset.sum_add_distrib]
  refine Finset.sum_congr rfl (fun i _ => ?_)
  rw [BitVec.getLsbD_xor]
  cases a.getLsbD i <;> cases b.getLsbD i <;> simp [poly_zmod2_add_self]

theorem bvToPoly_degree_lt {n : Nat} (v : BitVec n) :
    (bvToPoly v).degree < (n : WithBot ℕ) := by
  unfold bvToPoly
  refine lt_of_le_of_lt (Polynomial.degree_sum_le _ _) ?_
  rw [Finset.sup_lt_iff (by simp : (⊥ : WithBot ℕ) < (n : WithBot ℕ))]
  intro i hi
  have hlt : i < n := Finset.mem_range.mp hi
  split_ifs
  · rw [Polynomial.degree_X_pow]
    exact WithBot.coe_lt_coe.mpr hlt
  · simp

theorem crcModPoly_monic : crcModPoly.Monic := by
  unfold crcModPoly
  refine (Polynomial.monic_X_pow 32).add_of_left ?_
  rw [Polynomial.degree_X_pow]
  exact bvToPoly_degree_lt crcPolyBV

theorem crcModPoly_degree : crcModPoly.degree = (32 : WithBot ℕ) := by
  unfold crcModPoly
  rw [Polynomial.degree_add_eq_left_of_degree_lt]
  · exact Polynomial.degree_X_pow 32
  · rw [Polynomial.degree_X_pow]
    exact bvToPoly_degree_lt crcPolyBV

theorem bvToPoly_mod_eq_self (v : BitVec 32) :
    bvToPoly v %ₘ crcModPoly = bvToPoly v := by
  rw [Polynomial.modByMonic_eq_self_iff crcModPoly_monic]
  rw [crcModPoly_degree]
  exact bvToPoly_degree_lt v

private theorem modByMonic_idem (p : Polynomial (ZMod 2)) :
    (p %ₘ crcModPoly) %ₘ crcModPoly = p %ₘ crcModPoly := by
  rw [Polynomial.modByMonic_eq_self_iff crcModPoly_monic]
  exact Polynomial.degree_modByMonic_lt p crcModPoly_monic

private theorem modByMonic_mul_self_left (k : Polynomial (ZMod 2)) :
    (crcModPoly * k) %ₘ crcModPoly = 0 := by
  rw [Polynomial.modByMonic_eq_zero_iff_dvd crcModPoly_monic]
  exact dvd_mul_right crcModPoly k

theorem modByMonic_mul_congr (a b c : Polynomial (ZMod 2))
    (h : a %ₘ crcModPoly = b %ₘ crcModPoly) :
    (a * c) %ₘ crcModPoly = (b * c) %ₘ crcModPoly := by
  have hred : ∀ p : Polynomial (ZMod 2), (p * c) %ₘ crcModPoly = ((p %ₘ crcModPoly) * c) %ₘ crcModPoly := by
    intro p
    conv_lhs => rw [← Polynomial.modByMonic_add_div p crcModPoly]
    rw [add_mul, mul_assoc, Polynomial.add_modByMonic, modByMonic_mul_self_left, add_zero]
  rw [hred a, hred b, h]

theorem modByMonic_add_congr (a₁ b₁ a₂ b₂ : Polynomial (ZMod 2))
    (h1 : a₁ %ₘ crcModPoly = b₁ %ₘ crcModPoly)
    (h2 : a₂ %ₘ crcModPoly = b₂ %ₘ crcModPoly) :
    (a₁ + a₂) %ₘ crcModPoly = (b₁ + b₂) %ₘ crcModPoly := by
  rw [Polynomial.add_modByMonic, h1, h2, ← Polynomial.add_modByMonic]

theorem bvToPoly_shl1_add_msb (r : BitVec 32) :
    bvToPoly (r <<< 1) + (if r.msb then (X : Polynomial (ZMod 2)) ^ 32 else 0) =
      bvToPoly r * X := by
  unfold bvToPoly
  rw [Finset.sum_mul]
  conv_lhs => rw [Finset.sum_range_succ']
  have h0 : (r <<< 1).getLsbD 0 = false := by simp
  rw [h0]
  simp only [Bool.false_eq_true, ↓reduceIte, add_zero]
  conv_rhs => rw [Finset.sum_range_succ]
  have hmsb : r.msb = r.getLsbD 31 := BitVec.msb_eq_getLsbD_last r
  rw [hmsb]
  have hsum :
      (∑ k ∈ Finset.range 31, if (r <<< 1).getLsbD (k + 1) then (X : Polynomial (ZMod 2)) ^ (k + 1) else 0) =
      (∑ k ∈ Finset.range 31, (if r.getLsbD k then (X : Polynomial (ZMod 2)) ^ k else 0) * X) := by
    refine Finset.sum_congr rfl (fun k hk => ?_)
    have hk31 : k < 31 := Finset.mem_range.mp hk
    have hbit : (r <<< 1).getLsbD (k + 1) = r.getLsbD k := by
      rw [BitVec.getLsbD_shiftLeft]
      simp only [show k + 1 < 32 by omega, show ¬(k + 1 < 1) by omega,
        decide_true, decide_false, Bool.not_false, Bool.true_and, Nat.add_sub_cancel]
    rw [hbit]
    cases r.getLsbD k <;> simp [pow_succ]
  rw [hsum]
  cases r.getLsbD 31 <;> simp [pow_succ]

/-- **Single-Step Polynomial Reduction Theorem**:
`bvToPoly (crcBitStepBV r) = (bvToPoly r * X) %ₘ crcModPoly`. -/
theorem bvToPoly_crcBitStepBV (r : BitVec 32) :
    bvToPoly (crcBitStepBV r) = (bvToPoly r * X) %ₘ crcModPoly := by
  rw [← bvToPoly_mod_eq_self (crcBitStepBV r), ← bvToPoly_shl1_add_msb r]
  unfold crcBitStepBV
  cases r.msb with
  | false => simp
  | true =>
    simp only [↓reduceIte, bvToPoly_xor]
    have hpoly : (X : Polynomial (ZMod 2)) ^ 32 = bvToPoly crcPolyBV + crcModPoly := by
      unfold crcModPoly
      rw [← add_assoc, add_comm (bvToPoly crcPolyBV) (X ^ 32), add_assoc,
          poly_zmod2_add_self, add_zero]
    rw [hpoly, ← add_assoc]
    have hself : crcModPoly %ₘ crcModPoly = 0 := by
      simpa using modByMonic_mul_self_left 1
    conv_rhs => rw [Polynomial.add_modByMonic, hself, add_zero]

/-- **Iterated Bit-Step Polynomial Theorem**:
`bvToPoly (crcBitStepNBV k r) = (bvToPoly r * X ^ k) %ₘ crcModPoly`. -/
theorem bvToPoly_crcBitStepNBV (k : Nat) (r : BitVec 32) :
    bvToPoly (crcBitStepNBV k r) = (bvToPoly r * X ^ k) %ₘ crcModPoly := by
  induction k with
  | zero =>
    simp only [crcBitStepNBV, pow_zero, mul_one]
    exact (bvToPoly_mod_eq_self r).symm
  | succ k ih =>
    simp only [crcBitStepNBV, bvToPoly_crcBitStepBV, ih, pow_succ, ← mul_assoc]
    exact modByMonic_mul_congr _ _ X (modByMonic_idem _)

/-- `x^n mod P` (`src/crc.rs:119-130`), defined via `crcBitStepNBV n 1#32`. -/
def xpowMod (n : Nat) : BitVec 32 :=
  crcBitStepNBV n 1#32

/-- **Exactness of `xpow_mod` (`src/crc.rs:119-130`)**:
`bvToPoly (xpowMod n) = X ^ n %ₘ crcModPoly`. -/
theorem bvToPoly_xpowMod (n : Nat) :
    bvToPoly (xpowMod n) = (X : Polynomial (ZMod 2)) ^ n %ₘ crcModPoly := by
  unfold xpowMod
  rw [bvToPoly_crcBitStepNBV, bvToPoly_one 32 (by decide), one_mul]

private theorem bvToPoly_byte_shl24 (b : UInt8) :
    bvToPoly (b.toUInt32 <<< 24).toBitVec = bvToPoly b.toBitVec * (X : Polynomial (ZMod 2)) ^ 24 := by
  unfold bvToPoly
  have h24 : (24 : UInt32).toNat = 24 := rfl
  rw [Finset.sum_mul, show Finset.range 32 = Finset.range (24 + 8) from rfl, Finset.sum_range_add]
  have hlow : (∑ x ∈ Finset.range 24,
      if (b.toUInt32 <<< 24).toBitVec.getLsbD x then (X : Polynomial (ZMod 2)) ^ x else 0) = 0 := by
    refine Finset.sum_eq_zero (fun x hx => ?_)
    have hlt : x < 24 := Finset.mem_range.mp hx
    rw [uint32_shl_getLsbD b.toUInt32 24 (by decide) x (by omega), h24]
    simp [hlt]
  rw [hlow, zero_add]
  refine Finset.sum_congr rfl (fun k hk => ?_)
  have hk8 : k < 8 := Finset.mem_range.mp hk
  rw [uint32_shl_getLsbD b.toUInt32 24 (by decide) (24 + k) (by omega), h24,
      show 24 + k - 24 = k by omega, uint8_toUInt32_getLsbD b k]
  simp only [show ¬(24 + k < 24) by omega, decide_false, Bool.not_false, Bool.true_and,
    hk8, decide_true]
  cases b.toBitVec.getLsbD k <;> simp [pow_add, mul_comm]

theorem bytesToPoly_append (a b : List UInt8) :
    bytesToPoly (a ++ b) = bytesToPoly a * (X : Polynomial (ZMod 2)) ^ (8 * b.length) + bytesToPoly b := by
  induction a with
  | nil => simp [bytesToPoly]
  | cons x xs ih =>
    simp only [List.cons_append, bytesToPoly, List.length_append, ih, add_mul, mul_assoc,
      ← pow_add]
    rw [show 8 * xs.length + 8 * b.length = 8 * (xs.length + b.length) by omega, add_assoc]

/-- **Message Polynomial Theorem for CRC-32/BZIP2**:
`bvToPoly (crcUpdateBitwise s bs) = (bvToPoly s * X^(8*len) + bytesToPoly bs * X^32) %ₘ crcModPoly`. -/
theorem bvToPoly_crcUpdateBitwise (s : UInt32) (bs : List UInt8) :
    bvToPoly (crcUpdateBitwise s bs).toBitVec =
      (bvToPoly s.toBitVec * (X : Polynomial (ZMod 2)) ^ (8 * bs.length) +
        bytesToPoly bs * (X : Polynomial (ZMod 2)) ^ 32) %ₘ crcModPoly := by
  induction bs generalizing s with
  | nil =>
    simp only [crcUpdateBitwise, List.foldl_nil, List.length_nil, Nat.mul_zero, pow_zero, mul_one,
      bytesToPoly, zero_mul, add_zero]
    exact (bvToPoly_mod_eq_self s.toBitVec).symm
  | cons b bs ih =>
    simp only [crcUpdateBitwise, List.foldl_cons, List.length_cons, bytesToPoly]
    change bvToPoly (crcUpdateBitwise (crcByteBitwise s b) bs).toBitVec = _
    rw [ih (crcByteBitwise s b)]
    have hstep : bvToPoly (crcByteBitwise s b).toBitVec =
        ((bvToPoly s.toBitVec + bvToPoly b.toBitVec * X ^ 24) * X ^ 8) %ₘ crcModPoly := by
      unfold crcByteBitwise
      rw [crcBitStepN_toBitVec, bvToPoly_crcBitStepNBV, UInt32.toBitVec_xor, bvToPoly_xor,
          bvToPoly_byte_shl24]
    rw [hstep]
    have hmul := modByMonic_mul_congr
      (((bvToPoly s.toBitVec + bvToPoly b.toBitVec * X ^ 24) * X ^ 8) %ₘ crcModPoly)
      ((bvToPoly s.toBitVec + bvToPoly b.toBitVec * X ^ 24) * X ^ 8)
      (X ^ (8 * bs.length))
      (modByMonic_idem _)
    rw [modByMonic_add_congr _ _ _ _ hmul rfl]
    congr 1
    rw [show 8 * (bs.length + 1) = 8 + 8 * bs.length by omega,
        pow_add, add_mul, add_mul, add_mul, mul_assoc, mul_assoc, mul_assoc,
        ← pow_add, ← pow_add, add_assoc]
    have h8_len : (X : Polynomial (ZMod 2)) ^ (8 * bs.length) * X ^ 32 =
        X ^ (24 + (8 + 8 * bs.length)) := by
      rw [← pow_add]; congr 1; omega
    rw [mul_assoc (bvToPoly b.toBitVec), h8_len]

/-- Carryless multiplication over GF(2) of two 64-bit bitvectors into a 128-bit bitvector,
matching x86-64 `_mm_clmulepi64_si128` and ARMv8 `vmull_p64`/`vmull_high_p64`. -/
def clmul64 (a b : BitVec 64) : BitVec 128 :=
  (List.range 64).foldl
    (fun acc i => if a.getLsbD i then acc ^^^ ((b.zeroExtend 128) <<< i) else acc)
    0#128

private theorem bvToPoly_zeroExtend_shl (b : BitVec 64) (k : Nat) (hk : k < 64) :
    bvToPoly ((b.zeroExtend 128) <<< k) = bvToPoly b * (X : Polynomial (ZMod 2)) ^ k := by
  unfold bvToPoly
  rw [Finset.sum_mul,
      show Finset.range 128 = Finset.range (k + (64 + (64 - k))) by congr 1; omega,
      Finset.sum_range_add, Finset.sum_range_add]
  have hlow : (∑ x ∈ Finset.range k,
      if ((b.zeroExtend 128) <<< k).getLsbD x then (X : Polynomial (ZMod 2)) ^ x else 0) = 0 := by
    refine Finset.sum_eq_zero (fun x hx => ?_)
    have hlt : x < k := Finset.mem_range.mp hx
    simp [BitVec.getLsbD_shiftLeft, hlt]
  have hhigh : (∑ x ∈ Finset.range (64 - k),
      if ((b.zeroExtend 128) <<< k).getLsbD (k + (64 + x)) then
        (X : Polynomial (ZMod 2)) ^ (k + (64 + x)) else 0) = 0 := by
    refine Finset.sum_eq_zero (fun x _ => ?_)
    have hbit : ((b.zeroExtend 128) <<< k).getLsbD (k + (64 + x)) = false := by
      rw [BitVec.getLsbD_shiftLeft]
      simp only [show k + (64 + x) - k = 64 + x by omega]
      have hge : (b.zeroExtend 128).getLsbD (64 + x) = false := by
        simp
      simp [hge]
    simp [hbit]
  rw [hlow, zero_add, hhigh, add_zero]
  refine Finset.sum_congr rfl (fun i hi => ?_)
  have hi64 : i < 64 := Finset.mem_range.mp hi
  have hbit : ((b.zeroExtend 128) <<< k).getLsbD (k + i) = b.getLsbD i := by
    rw [BitVec.getLsbD_shiftLeft]
    simp [show k + i < 128 by omega, show ¬(k + i < k) by omega, show i < 128 by omega]
  rw [hbit]
  cases b.getLsbD i <;> simp [pow_add, mul_comm]

/-- **CLMUL Polynomial Homomorphism**:
for any two 64-bit bitvectors `a, b`, `bvToPoly (clmul64 a b) = bvToPoly a * bvToPoly b`. -/
theorem bvToPoly_clmul64 (a b : BitVec 64) :
    bvToPoly (clmul64 a b) = bvToPoly a * bvToPoly b := by
  have hgen : ∀ m (hm : m ≤ 64) (init : BitVec 128),
      bvToPoly ((List.range m).foldl
        (fun acc i => if a.getLsbD i then acc ^^^ ((b.zeroExtend 128) <<< i) else acc) init) =
      bvToPoly init +
        (∑ i ∈ Finset.range m, if a.getLsbD i then (X : Polynomial (ZMod 2)) ^ i else 0) *
          bvToPoly b := by
    intro m
    induction m with
    | zero => intro _ init; simp
    | succ m ih =>
      intro hm init
      rw [List.range_succ, List.foldl_append, List.foldl_cons, List.foldl_nil]
      rw [Finset.sum_range_succ, add_mul]
      cases ha : a.getLsbD m with
      | false =>
        simp only [Bool.false_eq_true, ↓reduceIte, zero_mul, add_zero]
        exact ih (by omega) init
      | true =>
        simp only [↓reduceIte, bvToPoly_xor, bvToPoly_zeroExtend_shl b m (by omega),
          ih (by omega) init]
        rw [add_assoc, mul_comm (bvToPoly b) (X ^ m)]
  unfold clmul64
  rw [hgen 64 (le_refl 64) 0#128, bvToPoly_zero, zero_add]
  rfl

/-- Split a 128-bit lane into its upper 64 bits (`x_hi`) and lower 64 bits (`x_lo`). -/
def laneHi64 (x : BitVec 128) : BitVec 64 := (x >>> 64).truncate 64
def laneLo64 (x : BitVec 128) : BitVec 64 := x.truncate 64

theorem bvToPoly_lane_split (x : BitVec 128) :
    bvToPoly x = bvToPoly (laneHi64 x) * (X : Polynomial (ZMod 2)) ^ 64 + bvToPoly (laneLo64 x) := by
  unfold bvToPoly laneHi64 laneLo64
  rw [show Finset.range 128 = Finset.range (64 + 64) from rfl,
      Finset.sum_range_add, Finset.sum_mul, add_comm]
  apply congrArg₂ (· + ·)
  · refine Finset.sum_congr rfl (fun i hi => ?_)
    have hi64 : i < 64 := Finset.mem_range.mp hi
    have hbit : ((x >>> 64).truncate 64).getLsbD i = x.getLsbD (64 + i) := by
      simp [hi64]
    rw [hbit]
    cases x.getLsbD (64 + i) <;> simp [pow_add, mul_comm]
  · refine Finset.sum_congr rfl (fun i hi => ?_)
    have hi64 : i < 64 := Finset.mem_range.mp hi
    have hbit : (x.truncate 64).getLsbD i = x.getLsbD i := by simp [hi64]
    rw [hbit]

/-- Folding constants `K_HI = x^(512+64) mod P` and `K_LO = x^512 mod P` (`src/crc.rs:138-139`). -/
def clmulKHi : BitVec 64 := (xpowMod (512 + 64)).zeroExtend 64
def clmulKLo : BitVec 64 := (xpowMod 512).zeroExtend 64

/-- Single 128-bit lane fold across 512 bits (`src/crc.rs:154-158`, `212-220`). -/
def clmulFold512 (x y : BitVec 128) : BitVec 128 :=
  clmul64 (laneHi64 x) clmulKHi ^^^ clmul64 (laneLo64 x) clmulKLo ^^^ y

private theorem bvToPoly_zeroExtend_32_64 (v : BitVec 32) :
    bvToPoly (v.zeroExtend 64) = bvToPoly v := by
  unfold bvToPoly
  rw [show Finset.range 64 = Finset.range (32 + 32) from rfl, Finset.sum_range_add]
  have hhigh : (∑ i ∈ Finset.range 32,
      if (v.zeroExtend 64).getLsbD (32 + i) then (X : Polynomial (ZMod 2)) ^ (32 + i) else 0) = 0 := by
    refine Finset.sum_eq_zero (fun i _ => ?_)
    have hbit : (v.zeroExtend 64).getLsbD (32 + i) = false := by
      simp
    simp [hbit]
  rw [hhigh, add_zero]
  refine Finset.sum_congr rfl (fun i hi => ?_)
  have hi32 : i < 32 := Finset.mem_range.mp hi
  have hbit : (v.zeroExtend 64).getLsbD i = v.getLsbD i := by simp [show i < 64 by omega]
  rw [hbit]

/-- **512-Bit CLMUL/PMULL Lane Fold Congruence Theorem (`src/crc.rs:154-158, 212-220`)**:
folding lane `x` by 512 bits into lane `y` preserves congruence modulo `crcModPoly`:
`bvToPoly (clmulFold512 x y) ≡ bvToPoly x * X^512 + bvToPoly y (mod P)`. -/
theorem bvToPoly_clmulFold512_mod (x y : BitVec 128) :
    bvToPoly (clmulFold512 x y) %ₘ crcModPoly =
      (bvToPoly x * (X : Polynomial (ZMod 2)) ^ 512 + bvToPoly y) %ₘ crcModPoly := by
  unfold clmulFold512
  rw [bvToPoly_xor, bvToPoly_xor, bvToPoly_clmul64, bvToPoly_clmul64]
  have hhi : bvToPoly clmulKHi = (X : Polynomial (ZMod 2)) ^ (512 + 64) %ₘ crcModPoly := by
    unfold clmulKHi
    rw [bvToPoly_zeroExtend_32_64, bvToPoly_xpowMod]
  have hlo : bvToPoly clmulKLo = (X : Polynomial (ZMod 2)) ^ 512 %ₘ crcModPoly := by
    unfold clmulKLo
    rw [bvToPoly_zeroExtend_32_64, bvToPoly_xpowMod]
  rw [hhi, hlo]
  have h1 : (bvToPoly (laneHi64 x) * ((X : Polynomial (ZMod 2)) ^ (512 + 64) %ₘ crcModPoly)) %ₘ crcModPoly =
      (bvToPoly (laneHi64 x) * (X : Polynomial (ZMod 2)) ^ (512 + 64)) %ₘ crcModPoly := by
    rw [mul_comm, mul_comm (bvToPoly (laneHi64 x)) (X ^ (512 + 64))]
    exact modByMonic_mul_congr _ _ _ (modByMonic_idem _)
  have h2 : (bvToPoly (laneLo64 x) * ((X : Polynomial (ZMod 2)) ^ 512 %ₘ crcModPoly)) %ₘ crcModPoly =
      (bvToPoly (laneLo64 x) * (X : Polynomial (ZMod 2)) ^ 512) %ₘ crcModPoly := by
    rw [mul_comm, mul_comm (bvToPoly (laneLo64 x)) (X ^ 512)]
    exact modByMonic_mul_congr _ _ _ (modByMonic_idem _)
  rw [modByMonic_add_congr _ _ _ _ (modByMonic_add_congr _ _ _ _ h1 h2) rfl]
  rw [bvToPoly_lane_split x, add_mul, mul_assoc, ← pow_add, show 64 + 512 = 512 + 64 by decide]

/-- Pack 16 big-endian bytes into a 128-bit lane (`ld` with byte-reversal in `src/crc.rs:145, 201`). -/
def bytes16ToLane (bs : List UInt8) : BitVec 128 :=
  bs.foldl (fun acc b => (acc <<< 8) ||| b.toBitVec.zeroExtend 128) 0#128

/-- Unpack a 128-bit lane back into 16 big-endian bytes (`store` with byte-reversal in `src/crc.rs:170-173`). -/
def laneToBytes16 (x : BitVec 128) : List UInt8 :=
  (List.range 16).map (fun i => UInt8.ofBitVec ((x >>> (8 * (15 - i))).truncate 8))

private theorem bvToPoly_bytes16ToLane_aux (acc : BitVec 128) (bs : List UInt8)
    (hacc : ∀ j, 128 - 8 * bs.length ≤ j → acc.getLsbD j = false) (hlen : 8 * bs.length ≤ 128) :
    bvToPoly (bs.foldl (fun a b => (a <<< 8) ||| b.toBitVec.zeroExtend 128) acc) =
      bvToPoly acc * (X : Polynomial (ZMod 2)) ^ (8 * bs.length) + bytesToPoly bs := by
  induction bs generalizing acc with
  | nil => simp [bytesToPoly]
  | cons b bs ih =>
    simp only [List.foldl_cons, List.length_cons, bytesToPoly]
    have hnext_hi : ∀ j, 128 - 8 * bs.length ≤ j →
        ((acc <<< 8) ||| b.toBitVec.zeroExtend 128).getLsbD j = false := by
      intro j hj
      have hj8 : ¬(j < 8) := by simp only [List.length_cons] at hlen; omega
      have hb0 : (b.toBitVec.zeroExtend 128).getLsbD j = false := by
        simp [bv_getLsbD_ge b.toBitVec j (by omega)]
      rw [BitVec.getLsbD_or, hb0, Bool.or_false, BitVec.getLsbD_shiftLeft]
      by_cases hlt128 : j < 128
      · have h1 := hacc (j - 8) (by simp only [List.length_cons] at hlen ⊢; omega)
        simp [hlt128, hj8, h1]
      · simp [hlt128]
    have hstep_poly : bvToPoly ((acc <<< 8) ||| b.toBitVec.zeroExtend 128) =
        bvToPoly acc * (X : Polynomial (ZMod 2)) ^ 8 + bvToPoly b.toBitVec := by
      have hor_xor : (acc <<< 8) ||| b.toBitVec.zeroExtend 128 =
          (acc <<< 8) ^^^ b.toBitVec.zeroExtend 128 := by
        apply BitVec.eq_of_getLsbD_eq
        intro i hi
        rw [BitVec.getLsbD_or, BitVec.getLsbD_xor, BitVec.getLsbD_shiftLeft]
        by_cases hi8 : i < 8
        · simp [hi, hi8]
        · have hb0 : (b.toBitVec.zeroExtend 128).getLsbD i = false := by
            simp [bv_getLsbD_ge b.toBitVec i (by omega)]
          simp [hb0]
      rw [hor_xor, bvToPoly_xor]
      congr 1
      · unfold bvToPoly
        rw [Finset.sum_mul]
        conv_lhs => rw [show Finset.range 128 = Finset.range (8 + 120) from rfl, Finset.sum_range_add]
        have hlow : (∑ x ∈ Finset.range 8,
            if (acc <<< 8).getLsbD x then (X : Polynomial (ZMod 2)) ^ x else 0) = 0 := by
          refine Finset.sum_eq_zero (fun x hx => ?_)
          have hlt : x < 8 := Finset.mem_range.mp hx
          simp [BitVec.getLsbD_shiftLeft, hlt]
        rw [hlow, zero_add]
        conv_rhs => rw [show Finset.range 128 = Finset.range (120 + 8) from rfl, Finset.sum_range_add]
        have hhi : (∑ x ∈ Finset.range 8,
            (if acc.getLsbD (120 + x) then (X : Polynomial (ZMod 2)) ^ (120 + x) else 0) * X ^ 8) = 0 := by
          refine Finset.sum_eq_zero (fun x _ => ?_)
          have h0 := hacc (120 + x) (by simp only [List.length_cons] at hlen ⊢; omega)
          simp [h0]
        rw [hhi, add_zero]
        refine Finset.sum_congr rfl (fun k hk => ?_)
        have hk120 : k < 120 := Finset.mem_range.mp hk
        have hbit : (acc <<< 8).getLsbD (8 + k) = acc.getLsbD k := by
          rw [BitVec.getLsbD_shiftLeft]
          simp [show 8 + k < 128 by omega]
        rw [hbit]
        cases acc.getLsbD k <;> simp [pow_add, mul_comm]
      · unfold bvToPoly
        rw [show Finset.range 128 = Finset.range (8 + 120) from rfl, Finset.sum_range_add]
        have hhi : (∑ x ∈ Finset.range 120,
            if (b.toBitVec.zeroExtend 128).getLsbD (8 + x) then
              (X : Polynomial (ZMod 2)) ^ (8 + x) else 0) = 0 := by
          refine Finset.sum_eq_zero (fun x _ => ?_)
          have hbit : (b.toBitVec.zeroExtend 128).getLsbD (8 + x) = false := by
            simp
          simp [hbit]
        rw [hhi, add_zero]
        refine Finset.sum_congr rfl (fun k hk => ?_)
        have hk8 : k < 8 := Finset.mem_range.mp hk
        have hbit : (b.toBitVec.zeroExtend 128).getLsbD k = b.toBitVec.getLsbD k := by
          simp [show k < 128 by omega]
        rw [hbit]
    rw [ih _ hnext_hi (by simp only [List.length_cons] at hlen; omega), hstep_poly]
    rw [show 8 * (bs.length + 1) = 8 + 8 * bs.length by omega, pow_add, add_mul, mul_assoc,
        add_assoc]

theorem bvToPoly_bytes16ToLane (bs : List UInt8) (hlen : bs.length = 16) :
    bvToPoly (bytes16ToLane bs) = bytesToPoly bs := by
  unfold bytes16ToLane
  rw [bvToPoly_bytes16ToLane_aux 0#128 bs (fun _ _ => by simp) (by omega),
      bvToPoly_zero, zero_mul, zero_add]

theorem laneToBytes16_length (x : BitVec 128) : (laneToBytes16 x).length = 16 := by
  simp [laneToBytes16]

theorem bytesToPoly_laneToBytes16 (x : BitVec 128) :
    bytesToPoly (laneToBytes16 x) = bvToPoly x := by
  have hgen : ∀ (m : Nat) (hm : m ≤ 16),
      bytesToPoly ((List.range m).map (fun i => UInt8.ofBitVec ((x >>> (8 * (m - 1 - i))).truncate 8))) =
        ∑ k ∈ Finset.range (8 * m), if x.getLsbD k then (X : Polynomial (ZMod 2)) ^ k else 0 := by
    intro m
    induction m with
    | zero => intro _; simp [bytesToPoly]
    | succ m ih =>
      intro hm
      have hmap :
          (List.range (m + 1)).map (fun i => UInt8.ofBitVec ((x >>> (8 * (m - i))).truncate 8)) =
            UInt8.ofBitVec ((x >>> (8 * m)).truncate 8) ::
              (List.range m).map (fun i => UInt8.ofBitVec ((x >>> (8 * (m - 1 - i))).truncate 8)) := by
        rw [List.range_succ_eq_map, List.map_cons, List.map_map]
        simp only [Nat.sub_zero]
        congr 1
        refine List.map_congr_left (fun i hi => ?_)
        have hi_lt : i < m := List.mem_range.mp hi
        dsimp only [Function.comp_apply]
        have hsub : m - (i + 1) = m - 1 - i := by omega
        rw [hsub]
      simp only [Nat.add_sub_cancel]
      rw [hmap, bytesToPoly, List.length_map, List.length_range, ih (by omega)]
      rw [show 8 * (m + 1) = 8 * m + 8 by omega, Finset.sum_range_add, add_comm]
      congr 1
      unfold bvToPoly
      rw [Finset.sum_mul]
      refine Finset.sum_congr rfl (fun j hj => ?_)
      have hj8 : j < 8 := Finset.mem_range.mp hj
      have hbit : (UInt8.ofBitVec ((x >>> (8 * m)).truncate 8)).toBitVec.getLsbD j =
          x.getLsbD (8 * m + j) := by
        simp [hj8]
      rw [hbit]
      cases x.getLsbD (8 * m + j) <;> simp [pow_add, mul_comm]
  simpa [laneToBytes16, bvToPoly] using hgen 16 (le_refl 16)

/-- 4-lane state for 512-bit CLMUL / PMULL folding (`src/crc.rs:147-176, 203-234`). -/
structure ClmulLanes where
  x0 : BitVec 128
  x1 : BitVec 128
  x2 : BitVec 128
  x3 : BitVec 128
  deriving DecidableEq, Repr

/-- Concatenate the 4 lanes into the 64-byte tail buffer (`src/crc.rs:168-174`). -/
def ClmulLanes.toBytes64 (L : ClmulLanes) : List UInt8 :=
  laneToBytes16 L.x0 ++ laneToBytes16 L.x1 ++ laneToBytes16 L.x2 ++ laneToBytes16 L.x3

/-- Load a 64-byte block into 4 lanes (`src/crc.rs:147-150`). -/
def loadLanes64 (blk : List UInt8) : ClmulLanes :=
  { x0 := bytes16ToLane (blk.take 16)
    x1 := bytes16ToLane ((blk.drop 16).take 16)
    x2 := bytes16ToLane ((blk.drop 32).take 16)
    x3 := bytes16ToLane ((blk.drop 48).take 16) }

/-- Fold 4 lanes by 512 bits into the next 64-byte block (`src/crc.rs:161-164`). -/
def foldLanes64 (L next : ClmulLanes) : ClmulLanes :=
  { x0 := clmulFold512 L.x0 next.x0
    x1 := clmulFold512 L.x1 next.x1
    x2 := clmulFold512 L.x2 next.x2
    x3 := clmulFold512 L.x3 next.x3 }

theorem ClmulLanes.bytesToPoly_toBytes64 (L : ClmulLanes) :
    bytesToPoly L.toBytes64 =
      bvToPoly L.x0 * (X : Polynomial (ZMod 2)) ^ 384 +
      bvToPoly L.x1 * (X : Polynomial (ZMod 2)) ^ 256 +
      bvToPoly L.x2 * (X : Polynomial (ZMod 2)) ^ 128 +
      bvToPoly L.x3 := by
  unfold ClmulLanes.toBytes64
  simp only [bytesToPoly_append, bytesToPoly_laneToBytes16, laneToBytes16_length,
    add_mul, mul_assoc, ← pow_add]

theorem bytesToPoly_loadLanes64 (blk : List UInt8) (hlen : blk.length = 64) :
    bytesToPoly (loadLanes64 blk).toBytes64 = bytesToPoly blk := by
  rw [ClmulLanes.bytesToPoly_toBytes64]
  unfold loadLanes64
  dsimp only
  have h0 : (blk.take 16).length = 16 := by simp [hlen]
  have h1 : ((blk.drop 16).take 16).length = 16 := by simp [hlen]
  have h2 : ((blk.drop 32).take 16).length = 16 := by simp [hlen]
  have h3 : ((blk.drop 48).take 16).length = 16 := by simp [hlen]
  rw [bvToPoly_bytes16ToLane _ h0, bvToPoly_bytes16ToLane _ h1,
      bvToPoly_bytes16ToLane _ h2, bvToPoly_bytes16ToLane _ h3]
  have hsplit : blk =
      blk.take 16 ++ (blk.drop 16).take 16 ++ (blk.drop 32).take 16 ++ (blk.drop 48).take 16 := by
    have h48 : (blk.drop 48).take 16 = blk.drop 48 := List.take_of_length_le (by simp [hlen])
    rw [h48]
    have h32 : (blk.drop 32).take 16 ++ blk.drop 48 = blk.drop 32 := by
      have : blk.drop 48 = (blk.drop 32).drop 16 := by rw [List.drop_drop]
      rw [this, List.take_append_drop]
    have h16 : (blk.drop 16).take 16 ++ blk.drop 32 = blk.drop 16 := by
      have : blk.drop 32 = (blk.drop 16).drop 16 := by rw [List.drop_drop]
      rw [this, List.take_append_drop]
    rw [List.append_assoc, List.append_assoc, h32, h16, List.take_append_drop]
  conv_rhs => rw [hsplit]
  simp only [bytesToPoly_append, h1, h2, h3, add_mul, mul_assoc, ← pow_add]

/-- **4-Lane Block Fold Congruence Theorem**:
`bytesToPoly (foldLanes64 L next).toBytes64 ≡ bytesToPoly L.toBytes64 * X^512 + bytesToPoly next.toBytes64 (mod P)`. -/
theorem bytesToPoly_foldLanes64_mod (L next : ClmulLanes) :
    bytesToPoly (foldLanes64 L next).toBytes64 %ₘ crcModPoly =
      (bytesToPoly L.toBytes64 * (X : Polynomial (ZMod 2)) ^ 512 +
        bytesToPoly next.toBytes64) %ₘ crcModPoly := by
  rw [ClmulLanes.bytesToPoly_toBytes64, ClmulLanes.bytesToPoly_toBytes64,
      ClmulLanes.bytesToPoly_toBytes64]
  unfold foldLanes64
  dsimp only
  have f0 := modByMonic_mul_congr _ _ ((X : Polynomial (ZMod 2)) ^ 384) (bvToPoly_clmulFold512_mod L.x0 next.x0)
  have f1 := modByMonic_mul_congr _ _ ((X : Polynomial (ZMod 2)) ^ 256) (bvToPoly_clmulFold512_mod L.x1 next.x1)
  have f2 := modByMonic_mul_congr _ _ ((X : Polynomial (ZMod 2)) ^ 128) (bvToPoly_clmulFold512_mod L.x2 next.x2)
  have f3 := bvToPoly_clmulFold512_mod L.x3 next.x3
  have hsum := modByMonic_add_congr _ _ _ _
    (modByMonic_add_congr _ _ _ _ (modByMonic_add_congr _ _ _ _ f0 f1) f2) f3
  rw [hsum]
  congr 1
  simp only [add_mul, mul_assoc, ← pow_add]
  have e384 : (512 : Nat) + 384 = 384 + 512 := by decide
  have e256 : (512 : Nat) + 256 = 256 + 512 := by decide
  have e128 : (512 : Nat) + 128 = 128 + 512 := by decide
  rw [e384, e256, e128]
  abel

/-- Fold loop over remaining 64-byte blocks (`src/crc.rs:159-165, 221-227`). -/
def clmulFoldLoop (L : ClmulLanes) (rest : List UInt8) : ClmulLanes × List UInt8 :=
  if _h : 64 ≤ rest.length then
    clmulFoldLoop (foldLanes64 L (loadLanes64 (rest.take 64))) (rest.drop 64)
  else
    (L, rest)
termination_by rest.length
decreasing_by
  simp only [List.length_drop]
  omega

/-- Executable 4-lane CLMUL/PMULL CRC-32/BZIP2 update matching `src/crc.rs:136-235`. -/
def clmulUpdate (s : UInt32) (data : List UInt8) : UInt32 :=
  if data.length < 128 then
    crcUpdateSliced s data
  else
    let init0 := loadLanes64 (data.take 64)
    let x0Init := init0.x0 ^^^ (s.toBitVec.zeroExtend 128 <<< 96)
    let L0 : ClmulLanes := { init0 with x0 := x0Init }
    let (Lfinal, tailRem) := clmulFoldLoop L0 (data.drop 64)
    let mid := crcUpdateSliced 0 Lfinal.toBytes64
    crcUpdateSliced mid tailRem

private theorem bvToPoly_state_shl96 (s : UInt32) :
    bvToPoly (s.toBitVec.zeroExtend 128 <<< 96) =
      bvToPoly s.toBitVec * (X : Polynomial (ZMod 2)) ^ 96 := by
  unfold bvToPoly
  rw [Finset.sum_mul, show Finset.range 128 = Finset.range (96 + 32) from rfl, Finset.sum_range_add]
  have hlow : (∑ x ∈ Finset.range 96,
      if (s.toBitVec.zeroExtend 128 <<< 96).getLsbD x then
        (X : Polynomial (ZMod 2)) ^ x else 0) = 0 := by
    refine Finset.sum_eq_zero (fun x hx => ?_)
    have hlt : x < 96 := Finset.mem_range.mp hx
    simp [BitVec.getLsbD_shiftLeft, hlt]
  rw [hlow, zero_add]
  refine Finset.sum_congr rfl (fun i hi => ?_)
  have hi32 : i < 32 := Finset.mem_range.mp hi
  have hbit : (s.toBitVec.zeroExtend 128 <<< 96).getLsbD (96 + i) = s.toBitVec.getLsbD i := by
    rw [BitVec.getLsbD_shiftLeft]
    simp [show 96 + i < 128 by omega, show ¬(96 + i < 96) by omega, show i < 128 by omega]
  rw [hbit]
  cases s.toBitVec.getLsbD i <;> simp [pow_add, mul_comm]

private theorem clmulFoldLoop_spec (L : ClmulLanes) (rest : List UInt8) :
    let (Lf, rem) := clmulFoldLoop L rest
    ∃ (blocks : Nat),
      64 * blocks + rem.length = rest.length ∧
      bytesToPoly (Lf.toBytes64 ++ rem) %ₘ crcModPoly =
        (bytesToPoly L.toBytes64 * (X : Polynomial (ZMod 2)) ^ (512 * blocks + 8 * rem.length) +
          bytesToPoly rest) %ₘ crcModPoly := by
  induction hn : rest.length using Nat.strong_induction_on generalizing L rest with
  | _ n ih =>
    rw [clmulFoldLoop.eq_def]
    by_cases h64 : 64 ≤ rest.length
    · simp only [h64, ↓reduceDIte]
      have hdrop_lt : (rest.drop 64).length < n := by simp [hn]; omega
      have hsub := ih (rest.drop 64).length hdrop_lt
        (foldLanes64 L (loadLanes64 (rest.take 64))) (rest.drop 64) rfl
      rcases hsub with ⟨blocks, hlen, hmod⟩
      refine ⟨blocks + 1, by simp at hlen ⊢; omega, ?_⟩
      rw [hmod]
      have hfold := bytesToPoly_foldLanes64_mod L (loadLanes64 (rest.take 64))
      have hload : bytesToPoly (loadLanes64 (rest.take 64)).toBytes64 = bytesToPoly (rest.take 64) :=
        bytesToPoly_loadLanes64 (rest.take 64) (by simp; omega)
      rw [hload] at hfold
      have hmul := modByMonic_mul_congr _ _
        ((X : Polynomial (ZMod 2)) ^ (512 * blocks + 8 * (clmulFoldLoop
          (foldLanes64 L (loadLanes64 (rest.take 64))) (rest.drop 64)).2.length)) hfold
      rw [modByMonic_add_congr _ _ _ _ hmul rfl]
      have hrest : bytesToPoly rest =
          bytesToPoly (rest.take 64) * (X : Polynomial (ZMod 2)) ^ (8 * (rest.drop 64).length) +
            bytesToPoly (rest.drop 64) := by
        conv_lhs => rw [← List.take_append_drop 64 rest]
        exact bytesToPoly_append (rest.take 64) (rest.drop 64)
      have hexp : 8 * (rest.drop 64).length =
          512 * blocks + 8 * (clmulFoldLoop
            (foldLanes64 L (loadLanes64 (rest.take 64))) (rest.drop 64)).2.length := by
        simp only [List.length_drop] at hlen ⊢; omega
      rw [hrest, hexp]
      congr 1
      have hpow : 512 * (blocks + 1) +
          8 * (clmulFoldLoop (foldLanes64 L (loadLanes64 (rest.take 64))) (rest.drop 64)).2.length =
          512 + (512 * blocks +
            8 * (clmulFoldLoop (foldLanes64 L (loadLanes64 (rest.take 64))) (rest.drop 64)).2.length) := by
        omega
      rw [hpow, add_mul, mul_assoc, ← pow_add, add_assoc]
    · simp only [h64, ↓reduceDIte]
      refine ⟨0, by omega, ?_⟩
      simp only [bytesToPoly_append, Nat.mul_zero, zero_add]

private theorem coeff_finset_sum {ι : Type*} (s : Finset ι) (f : ι → Polynomial (ZMod 2)) (i : Nat) :
    (∑ a ∈ s, f a).coeff i = ∑ a ∈ s, (f a).coeff i := by
  classical
  induction s using Finset.induction_on with
  | empty => simp
  | insert a s ha ih =>
    rw [Finset.sum_insert ha, Finset.sum_insert ha, Polynomial.coeff_add, ih]

theorem bvToPoly_inj {n : Nat} (a b : BitVec n) (h : bvToPoly a = bvToPoly b) : a = b := by
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  have hcoeff := congrArg (fun p : Polynomial (ZMod 2) => p.coeff i) h
  have hget : ∀ (v : BitVec n), (bvToPoly v).coeff i = if v.getLsbD i then 1 else 0 := by
    intro v
    unfold bvToPoly
    rw [coeff_finset_sum, Finset.sum_eq_single i]
    · cases v.getLsbD i <;> simp
    · intro j _ hne
      cases v.getLsbD j <;> simp [Polynomial.coeff_X_pow, Ne.symm hne]
    · intro hmem; exact absurd (Finset.mem_range.mpr hi) hmem
  rw [hget a, hget b] at hcoeff
  cases ha : a.getLsbD i <;> cases hb : b.getLsbD i <;> simp [ha, hb] at hcoeff ⊢

/-- **End-to-End 4-Lane CLMUL / PMULL Equivalence Theorem (`src/crc.rs:136-235`)**:
for every initial CRC state `s` and byte list `data`, the 4×128-bit 512-bit-folding
CLMUL/PMULL algorithm produces the exact same 32-bit CRC state as `crcUpdateBitwise`. -/
theorem clmulUpdate_eq_bitwise (s : UInt32) (data : List UInt8) :
    clmulUpdate s data = crcUpdateBitwise s data := by
  unfold clmulUpdate
  by_cases hlt : data.length < 128
  · simp only [hlt, ↓reduceIte]
    exact crcUpdateSliced_eq_bitwise s data
  · simp only [hlt, ↓reduceIte]
    set init0 := loadLanes64 (data.take 64)
    set L0 : ClmulLanes := { init0 with x0 := init0.x0 ^^^ (s.toBitVec.zeroExtend 128 <<< 96) }
    have hloop := clmulFoldLoop_spec L0 (data.drop 64)
    set res := clmulFoldLoop L0 (data.drop 64)
    rcases hloop with ⟨blocks, hlen, hmod⟩
    simp only [crcUpdateSliced_eq_bitwise, ← crcUpdateBitwise_append]
    apply UInt32.eq_of_toBitVec_eq
    apply bvToPoly_inj
    rw [bvToPoly_crcUpdateBitwise, bvToPoly_crcUpdateBitwise,
        show (0 : UInt32).toBitVec = 0#32 from rfl, bvToPoly_zero, zero_mul, zero_add]
    have hL0 : bytesToPoly L0.toBytes64 =
        bvToPoly s.toBitVec * (X : Polynomial (ZMod 2)) ^ 480 + bytesToPoly (data.take 64) := by
      have h0 := bytesToPoly_loadLanes64 (data.take 64) (by simp; omega)
      rw [ClmulLanes.bytesToPoly_toBytes64] at h0 ⊢
      simp only [L0, bvToPoly_xor, bvToPoly_state_shl96]
      rw [← h0, add_mul, mul_assoc, ← pow_add, show 96 + 384 = 480 by decide]
      abel
    have hmul := modByMonic_mul_congr _ _ ((X : Polynomial (ZMod 2)) ^ 32) hmod
    dsimp only [res]
    rw [hmul, hL0]
    have hdata : bytesToPoly data =
        bytesToPoly (data.take 64) * (X : Polynomial (ZMod 2)) ^ (8 * (data.drop 64).length) +
          bytesToPoly (data.drop 64) := by
      conv_lhs => rw [← List.take_append_drop 64 data]
      exact bytesToPoly_append (data.take 64) (data.drop 64)
    have hexp1 : 8 * (data.drop 64).length =
        512 * blocks + 8 * (clmulFoldLoop L0 (data.drop 64)).2.length := by
      simp only [List.length_drop] at hlen ⊢; omega
    have hexp2 : 8 * data.length =
        480 + (512 * blocks + 8 * (clmulFoldLoop L0 (data.drop 64)).2.length) + 32 := by
      simp only [List.length_drop] at hlen; omega
    rw [hdata, hexp1, hexp2]
    congr 1
    rw [add_mul, add_mul, add_mul, add_mul, mul_assoc, mul_assoc, ← pow_add, ← pow_add,
        add_assoc, Nat.add_assoc]
    rw [show 480 + (512 * blocks + (8 * (clmulFoldLoop L0 (data.drop 64)).2.length + 32)) =
        480 + (512 * blocks + 8 * (clmulFoldLoop L0 (data.drop 64)).2.length) + 32 by omega]

/-! ## 7. Combined Stream CRC (`src/stream.rs:284`, `src/lib.rs:1463-1474`) -/

/-- Rotate a 32-bit unsigned integer left by 1 bit (`u32::rotate_left(1)`). -/
def rotl1 (x : UInt32) : UInt32 :=
  (x <<< 1) ||| (x >>> 31)

/-- Iterate 1-bit left rotation `n` times (`u32::rotate_left(n as u32)`). -/
def rotlN : Nat → UInt32 → UInt32
  | 0, x => x
  | n + 1, x => rotl1 (rotlN n x)

/-- Single bzip2 combined-CRC accumulation step (`src/stream.rs:284`):
`combined = combined.rotate_left(1) ^ block_crc`. -/
def combineStep (acc blkCrc : UInt32) : UInt32 :=
  rotl1 acc ^^^ blkCrc

/-- Combined stream CRC over a list of per-block CRCs (starting from `0`). -/
def combineCrcs (crcs : List UInt32) : UInt32 :=
  crcs.foldl combineStep 0

theorem rotl1_getLsbD (x : UInt32) (i : Nat) (hi : i < 32) :
    (rotl1 x).toBitVec.getLsbD i = x.toBitVec.getLsbD ((i + 31) % 32) := by
  unfold rotl1
  rw [UInt32.toBitVec_or, BitVec.getLsbD_or,
      uint32_shl_getLsbD x 1 (by decide) i hi,
      uint32_shr_getLsbD x 31 (by decide) i]
  have h1 : (1 : UInt32).toNat = 1 := rfl
  have h31 : (31 : UInt32).toNat = 31 := rfl
  rw [h1, h31]
  by_cases hi0 : i = 0
  · subst hi0; simp
  · have hge : ¬(i < 1) := by omega
    have hoom : x.toBitVec.getLsbD (i + 31) = false := bv_getLsbD_ge _ _ (by omega)
    have hmod : (i + 31) % 32 = i - 1 := by omega
    rw [hoom, hmod]
    simp [hge]

theorem rotl1_zero : rotl1 0 = 0 := by decide

theorem rotl1_xor (a b : UInt32) : rotl1 (a ^^^ b) = rotl1 a ^^^ rotl1 b := by
  apply UInt32.eq_of_toBitVec_eq
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  simp only [UInt32.toBitVec_xor, BitVec.getLsbD_xor, rotl1_getLsbD _ i hi]

theorem rotlN_getLsbD (n : Nat) (x : UInt32) (i : Nat) (hi : i < 32) :
    (rotlN n x).toBitVec.getLsbD i = x.toBitVec.getLsbD ((i + 32 - n % 32) % 32) := by
  induction n generalizing i with
  | zero => simp [rotlN, show (i + 32) % 32 = i by omega]
  | succ n ih =>
    rw [rotlN, rotl1_getLsbD _ i hi, ih ((i + 31) % 32) (by omega)]
    congr 1
    omega

theorem rotlN_zero (n : Nat) : rotlN n 0 = 0 := by
  induction n with
  | zero => rfl
  | succ n ih => simp [rotlN, ih, rotl1_zero]

theorem rotlN_xor (n : Nat) (a b : UInt32) :
    rotlN n (a ^^^ b) = rotlN n a ^^^ rotlN n b := by
  induction n with
  | zero => rfl
  | succ n ih => simp [rotlN, ih, rotl1_xor]

theorem rotlN_add (m n : Nat) (x : UInt32) :
    rotlN (m + n) x = rotlN n (rotlN m x) := by
  induction n with
  | zero => rfl
  | succ n ih => rw [← Nat.add_assoc, rotlN, rotlN, ih]

/-- Rotation periodicity mod 32, justifying `src/lib.rs:combine`'s `(n % 32) as u32`. -/
theorem rotlN_mod32 (n : Nat) (x : UInt32) :
    rotlN (n % 32) x = rotlN n x := by
  apply UInt32.eq_of_toBitVec_eq
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  rw [rotlN_getLsbD _ x i hi, rotlN_getLsbD _ x i hi, Nat.mod_mod]

/-- **Associative Combined-CRC Range-Merging Theorem (`src/lib.rs:1463-1474`)**:
splitting a block sequence into two sub-ranges `a` and `b` and combining them via
`rotlN b.length (combineCrcs a) ^^^ combineCrcs b` equals `combineCrcs (a ++ b)`. -/
theorem combineCrcs_append (a b : List UInt32) :
    combineCrcs (a ++ b) = rotlN b.length (combineCrcs a) ^^^ combineCrcs b := by
  have hgen : ∀ (acc : UInt32) (xs : List UInt32),
      xs.foldl combineStep acc = rotlN xs.length acc ^^^ combineCrcs xs := by
    intro acc xs
    induction xs generalizing acc with
    | nil => simp [combineCrcs, rotlN]
    | cons x xs ih =>
      simp only [List.foldl_cons, List.length_cons, combineStep, combineCrcs]
      rw [ih (rotl1 acc ^^^ x), ih (rotl1 0 ^^^ x), rotl1_zero, UInt32.zero_xor,
          rotlN_xor, UInt32.xor_assoc]
      congr 1
      rw [show xs.length + 1 = 1 + xs.length by omega, rotlN_add]
      rfl
  unfold combineCrcs
  rw [List.foldl_append]
  exact hgen _ b

end LeanBwt.BackEnd
