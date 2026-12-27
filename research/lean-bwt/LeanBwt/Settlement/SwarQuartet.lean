module

public import Mathlib.Data.Nat.Bitwise
public import Mathlib.Tactic

/-!
# Exact Bit-Level Verification of SWAR-u128 Interior-Quartet Detection

Formalizes and proves exact (zero false negatives **and** zero false positives) the
bit-parallel SWAR-u128 RLE1 quartet detectors shipped in `src/open/interval_rle.rs`:

1. **`hasZeroByte` / Mycroft's SWAR zero-byte test** (`interval_rle.rs:110-113`):
   Proved by byte-wise induction on word width `n` for all `2^(8n)` inputs (instantiated
   at `n = 16` for `BitVec 128`):
   `((q - 0x0101…01) &&& (~~~q) &&& 0x8080…80) != 0 ↔ ∃ j < 16, byte_j(q) = 0`.
2. **`swarU128HasInteriorQuartet`** (`interval_rle.rs:103-114`):
   For every 16-byte buffer `arr` and every `len` with `5 ≤ len ≤ 16`,
   `swarU128HasInteriorQuartet arr len = true` iff there exists `k` with `k + 4 < len`
   such that `arr[k] = arr[k+1] = arr[k+2] = arr[k+3]`.
3. **`scanLongWordFlags`** (`interval_rle.rs:120-157`):
   For every `LONG` word (`bytes.length ≥ 17`), the 13-byte-strided 16-byte sliding
   window scan computes bit 3 = `1` iff `hasInteriorQuartet bytes` (exact, zero false
   negatives and zero false positives) and bits `0..2` = `min 4 (trailingRunLen bytes)`.
-/

@[expose] public section

namespace LeanBwt.Settlement

section QuartetSpec

/-- There is a 4-equal-byte RLE1 quartet starting at index `k` in `bs`. -/
def hasQuartetAt (bs : List UInt8) (k : ℕ) : Prop :=
  ∃ (h0 : k < bs.length) (h1 : k + 1 < bs.length)
    (h2 : k + 2 < bs.length) (h3 : k + 3 < bs.length),
    bs[k] = bs[k + 1] ∧ bs[k + 1] = bs[k + 2] ∧ bs[k + 2] = bs[k + 3]

/-- Computable decidability of `hasQuartetAt`. -/
instance instDecidableHasQuartetAt (bs : List UInt8) (k : ℕ) : Decidable (hasQuartetAt bs k) :=
  if h3 : k + 3 < bs.length then
    if heq :
        bs[k]'(by omega) = bs[k + 1]'(by omega) ∧
        bs[k + 1]'(by omega) = bs[k + 2]'(by omega) ∧
        bs[k + 2]'(by omega) = bs[k + 3]'h3 then
      isTrue ⟨by omega, by omega, by omega, h3, heq⟩
    else
      isFalse (by rintro ⟨_, _, _, _, h⟩; exact heq h)
  else
    isFalse (by rintro ⟨_, _, _, h3', _⟩; omega)

/-- `bs` contains an *interior* RLE1 quartet whose 5th byte (the repeat count) lies strictly
inside `bs` (`k + 4 < bs.length`). Matches `interval_rle.rs:100-101`. -/
def hasInteriorQuartet (bs : List UInt8) : Prop :=
  ∃ k, k + 4 < bs.length ∧ hasQuartetAt bs k

/-- `bs` contains any 4 consecutive equal bytes (matching `src/crc.rs::has_rle1_quartet`). -/
def hasAnyQuartet (bs : List UInt8) : Prop :=
  ∃ k, hasQuartetAt bs k

/-- Decidable executable version of `hasAnyQuartet` (matching `src/crc.rs:239`). -/
def hasRle1QuartetBool : List UInt8 → Bool
  | a :: b :: c :: d :: rest =>
    (a == b && b == c && c == d) || hasRle1QuartetBool (b :: c :: d :: rest)
  | _ => false

theorem hasRle1QuartetBool_eq_true_iff (bs : List UInt8) :
    hasRle1QuartetBool bs = true ↔ hasAnyQuartet bs := by
  induction bs with
  | nil =>
    simp [hasRle1QuartetBool, hasAnyQuartet, hasQuartetAt]
  | cons a rest ih =>
    cases rest with
    | nil =>
      simp only [hasRle1QuartetBool, Bool.false_eq_true, false_iff, hasAnyQuartet, hasQuartetAt,
        List.length_singleton]
      rintro ⟨k, _, _, _, h3, _⟩
      omega
    | cons b r1 =>
      cases r1 with
      | nil =>
        simp only [hasRle1QuartetBool, Bool.false_eq_true, false_iff, hasAnyQuartet, hasQuartetAt,
          List.length_cons, List.length_nil]
        rintro ⟨k, _, _, _, h3, _⟩
        omega
      | cons c r2 =>
        cases r2 with
        | nil =>
          simp only [hasRle1QuartetBool, Bool.false_eq_true, false_iff, hasAnyQuartet, hasQuartetAt,
            List.length_cons, List.length_nil]
          rintro ⟨k, _, _, _, h3, _⟩
          omega
        | cons d r3 =>
          unfold hasRle1QuartetBool
          rw [Bool.or_eq_true, ih]
          constructor
          · rintro (h | ⟨k, h0, h1, h2, h3, heq1, heq2, heq3⟩)
            · simp only [Bool.and_eq_true, beq_iff_eq] at h
              exact ⟨0, by simp, by simp, by simp, by simp, h.1.1, h.1.2, h.2⟩
            · exact ⟨k + 1, by simpa using Nat.succ_lt_succ h0,
                by simpa using Nat.succ_lt_succ h1,
                by simpa using Nat.succ_lt_succ h2,
                by simpa using Nat.succ_lt_succ h3, heq1, heq2, heq3⟩
          · rintro ⟨k, h0, h1, h2, h3, heq1, heq2, heq3⟩
            cases k with
            | zero =>
              left
              simp only [List.getElem_cons_zero, List.getElem_cons_succ] at heq1 heq2 heq3
              simp [heq1, heq2, heq3]
            | succ k' =>
              right
              exact ⟨k', by simpa using Nat.lt_of_succ_lt_succ h0,
                by simpa using Nat.lt_of_succ_lt_succ h1,
                by simpa using Nat.lt_of_succ_lt_succ h2,
                by simpa using Nat.lt_of_succ_lt_succ h3,
                heq1, heq2, heq3⟩

/-- Trailing equal-byte run length at the end of a non-empty list, capped at 4
(matching `suff` in `src/open/interval_rle.rs:123-133`). -/
def trailingRunLenCap4 (bs : List UInt8) : ℕ :=
  if h1 : bs.length ≥ 1 then
    let last := bs[bs.length - 1]
    if h2 : bs.length ≥ 2 ∧ bs[bs.length - 2]'(by omega) = last then
      if h3 : bs.length ≥ 3 ∧ bs[bs.length - 3]'(by omega) = last then
        if h4 : bs.length ≥ 4 ∧ bs[bs.length - 4]'(by omega) = last then
          4
        else 3
      else 2
    else 1
  else 0

theorem trailingRunLenCap4_le (bs : List UInt8) : trailingRunLenCap4 bs ≤ 4 := by
  unfold trailingRunLenCap4
  by_cases h1 : bs.length ≥ 1
  · rw [dite_eq_left_of_eq_true (eq_true h1)]
    dsimp only
    split_ifs <;> omega
  · rw [dite_eq_right_of_eq_false (eq_false h1)]
    omega

end QuartetSpec

section MycroftSwar

/-- Byte `j` (0-indexed from LSB) of a natural number `x`. -/
def byteAt (x j : ℕ) : ℕ :=
  (x / 2 ^ (8 * j)) % 256

/-- Repeating `0x01` across `n` byte lanes: `∑_{j < n} 2^(8*j)`. -/
def loMask : ℕ → ℕ
  | 0 => 0
  | n + 1 => 1 + 256 * loMask n

/-- Repeating `0x80` across `n` byte lanes: `∑_{j < n} 128 * 2^(8*j)`. -/
def hiMask : ℕ → ℕ
  | 0 => 0
  | n + 1 => 128 + 256 * hiMask n

private theorem loMask_lt (n : ℕ) : loMask n < 2 ^ (8 * n) := by
  induction n with
  | zero => simp [loMask]
  | succ n ih =>
    simp only [loMask]
    have hpow : 2 ^ (8 * (n + 1)) = 256 * 2 ^ (8 * n) := by
      rw [Nat.mul_add, Nat.pow_add]; ring
    omega

private theorem hiMask_lt (n : ℕ) : hiMask n < 2 ^ (8 * n) := by
  induction n with
  | zero => simp [hiMask]
  | succ n ih =>
    simp only [hiMask]
    have hpow : 2 ^ (8 * (n + 1)) = 256 * 2 ^ (8 * n) := by
      rw [Nat.mul_add, Nat.pow_add]; ring
    omega

private theorem testBit_add_256_mul (x y : ℕ) (hx : x < 256) (i : ℕ) :
    (x + 256 * y).testBit i = if i < 8 then x.testBit i else y.testBit (i - 8) := by
  rw [Nat.testBit_eq_decide_div_mod_eq, Nat.testBit_eq_decide_div_mod_eq,
      Nat.testBit_eq_decide_div_mod_eq]
  by_cases hi : i < 8
  · simp only [hi, ↓reduceIte]
    have h256 : 256 = 2 ^ i * 2 ^ (8 - i) := by
      rw [← Nat.pow_add, Nat.add_sub_of_le (le_of_lt hi)]
    have hdiv : (x + 256 * y) / 2 ^ i = x / 2 ^ i + 2 ^ (8 - i) * y := by
      rw [h256, Nat.mul_assoc, Nat.add_mul_div_left _ _ (Nat.pow_pos (by decide))]
    have heven : 2 ∣ 2 ^ (8 - i) := by
      obtain ⟨k, hk⟩ := Nat.exists_eq_succ_of_ne_zero (by omega : 8 - i ≠ 0)
      rw [hk, Nat.pow_succ]
      exact dvd_mul_left 2 _
    obtain ⟨m, hm⟩ := heven
    rw [hdiv, hm, Nat.mul_assoc, Nat.add_mul_mod_self_left]
  · simp only [hi, ↓reduceIte]
    have hpow : 2 ^ i = 256 * 2 ^ (i - 8) := by
      have h8 : 256 = 2 ^ 8 := rfl
      rw [h8, ← Nat.pow_add, Nat.add_sub_of_le (Nat.le_of_not_lt hi)]
    rw [hpow, ← Nat.div_div_eq_div_mul]
    have hdiv256 : (x + 256 * y) / 256 = y := by omega
    rw [hdiv256]

private theorem land_byte_split (a b c d : ℕ) (ha : a < 256) (hc : c < 256) :
    (a + 256 * b) &&& (c + 256 * d) = (a &&& c) + 256 * (b &&& d) := by
  apply Nat.eq_of_testBit_eq
  intro i
  have hac : a &&& c < 256 := lt_of_le_of_lt Nat.and_le_left ha
  rw [Nat.testBit_and, testBit_add_256_mul a b ha i, testBit_add_256_mul c d hc i,
      testBit_add_256_mul (a &&& c) (b &&& d) hac i]
  split_ifs <;> simp [Nat.testBit_and]

private theorem single_byte_nonzero_mycroft :
    ∀ b : ℕ, 1 ≤ b → b < 256 → ((b - 1) &&& (255 - b) &&& 128) = 0 := by
  intro b h1 h2
  apply Nat.eq_of_testBit_eq
  intro i
  rw [Nat.testBit_and, Nat.testBit_and, Nat.zero_testBit]
  by_cases hi : i = 7
  · subst hi
    rw [Nat.testBit_eq_decide_div_mod_eq, Nat.testBit_eq_decide_div_mod_eq]
    by_cases h128 : b < 128
    · have hdiv : (b - 1) / 2 ^ 7 = 0 := by omega
      rw [hdiv]; simp
    · have hdiv : (255 - b) / 2 ^ 7 = 0 := by omega
      rw [hdiv]; simp
  · have h128_bit : (128 : ℕ).testBit i = false := by
      have h7 : (128 : ℕ) = 2 ^ 7 := rfl
      rw [h7, Nat.testBit_two_pow]
      exact decide_eq_false (Ne.symm hi)
    simp [h128_bit]

/-- Exact Mycroft SWAR zero-byte theorem across `n` byte lanes (all `2^(8n)` values):
`(q - LO) & (~q) & HI ≠ 0` (computed mod `2^(8n)`) iff some byte lane `j < n` of `q` is `0`. -/
theorem mycroft_zero_byte_iff (n : ℕ) :
    ∀ q, q < 2 ^ (8 * n) →
      ((((q + 2 ^ (8 * n) - loMask n) % 2 ^ (8 * n)) &&&
        (2 ^ (8 * n) - 1 - q) &&& hiMask n) ≠ 0 ↔
       ∃ j < n, byteAt q j = 0) := by
  induction n with
  | zero =>
    intro q hq
    simp [loMask, hiMask]
  | succ n ih =>
    intro q hq
    have hpow : 2 ^ (8 * (n + 1)) = 256 * 2 ^ (8 * n) := by
      rw [Nat.mul_add, Nat.pow_add]; ring
    set b := q % 256
    set q' := q / 256
    have hb_lt : b < 256 := Nat.mod_lt q (by decide)
    have hq'_lt : q' < 2 ^ (8 * n) := by omega
    have hq_eq : q = b + 256 * q' := by omega
    have hnot_eq : 2 ^ (8 * (n + 1)) - 1 - q = (255 - b) + 256 * (2 ^ (8 * n) - 1 - q') := by
      have : 1 ≤ 2 ^ (8 * n) := Nat.one_le_pow _ _ (by decide)
      omega
    have hhi_eq : hiMask (n + 1) = 128 + 256 * hiMask n := rfl
    have hlo_lt : loMask n < 2 ^ (8 * n) := loMask_lt n
    by_cases hb0 : b = 0
    · have hsub_mod :
          ((q + 2 ^ (8 * (n + 1)) - loMask (n + 1)) % 2 ^ (8 * (n + 1))) % 256 = 255 := by
        have hlo1 : loMask (n + 1) = 1 + 256 * loMask n := rfl
        have hnum : q + 2 ^ (8 * (n + 1)) - loMask (n + 1) =
            255 + 256 * (q' + 2 ^ (8 * n) - loMask n - 1) := by
          have : 1 ≤ q' + 2 ^ (8 * n) - loMask n := by omega
          omega
        rw [hnum, hpow, Nat.mod_mod_of_dvd _ (dvd_mul_right 256 _), Nat.add_mul_mod_self_left]
      set s := (q + 2 ^ (8 * (n + 1)) - loMask (n + 1)) % 2 ^ (8 * (n + 1))
      have hs_eq : s = 255 + 256 * (s / 256) := by omega
      have hnot0 : 2 ^ (8 * (n + 1)) - 1 - q = 255 + 256 * (2 ^ (8 * n) - 1 - q') := by
        rw [hnot_eq, hb0]
      have hres :
          (s &&& (2 ^ (8 * (n + 1)) - 1 - q) &&& hiMask (n + 1)) =
            128 + 256 * ((s / 256) &&& (2 ^ (8 * n) - 1 - q') &&& hiMask n) := by
        conv_lhs => rw [hs_eq, hnot0, hhi_eq]
        rw [land_byte_split 255 (s / 256) 255 (2 ^ (8 * n) - 1 - q') (by decide) (by decide),
            land_byte_split (255 &&& 255) _ 128 (hiMask n) (by decide) (by decide)]
        have h128 : (255 &&& 255 &&& 128 : ℕ) = 128 := by decide
        rw [h128]
      rw [hres]
      constructor
      · intro _
        exact ⟨0, Nat.succ_pos n, by simp only [byteAt, Nat.mul_zero, Nat.pow_zero, Nat.div_one]; exact hb0⟩
      · intro _
        omega
    · have hb1 : 1 ≤ b := by omega
      have hsub_eq :
          (q + 2 ^ (8 * (n + 1)) - loMask (n + 1)) % 2 ^ (8 * (n + 1)) =
            (b - 1) + 256 * ((q' + 2 ^ (8 * n) - loMask n) % 2 ^ (8 * n)) := by
        have hlo1 : loMask (n + 1) = 1 + 256 * loMask n := rfl
        have hnum : q + 2 ^ (8 * (n + 1)) - loMask (n + 1) =
            (b - 1) + 256 * (q' + 2 ^ (8 * n) - loMask n) := by omega
        rw [hnum, hpow]
        set X := q' + 2 ^ (8 * n) - loMask n
        set M := 2 ^ (8 * n)
        have hM_pos : 0 < M := Nat.pow_pos (by decide)
        have h1 : X % M + M * (X / M) = X := Nat.mod_add_div X M
        have h2 : (b - 1) + 256 * X =
            ((b - 1) + 256 * (X % M)) + (256 * M) * (X / M) := by
          calc (b - 1) + 256 * X
              = (b - 1) + 256 * (X % M + M * (X / M)) := by rw [h1]
            _ = (b - 1) + (256 * (X % M) + 256 * (M * (X / M))) := by rw [Nat.mul_add]
            _ = ((b - 1) + 256 * (X % M)) + (256 * M) * (X / M) := by rw [← Nat.add_assoc, ← Nat.mul_assoc]
        rw [h2, Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt]
        have hmod_lt : X % M < M := Nat.mod_lt X hM_pos
        omega
      have hres :
          (((q + 2 ^ (8 * (n + 1)) - loMask (n + 1)) % 2 ^ (8 * (n + 1))) &&&
            (2 ^ (8 * (n + 1)) - 1 - q) &&& hiMask (n + 1)) =
            256 * (((q' + 2 ^ (8 * n) - loMask n) % 2 ^ (8 * n)) &&&
              (2 ^ (8 * n) - 1 - q') &&& hiMask n) := by
        rw [hsub_eq, hnot_eq, hhi_eq,
          land_byte_split (b - 1) _ (255 - b) _ (by omega) (by omega),
          land_byte_split ((b - 1) &&& (255 - b)) _ 128 _
            (lt_of_le_of_lt Nat.and_le_left (by omega)) (by decide),
          single_byte_nonzero_mycroft b hb1 hb_lt, Nat.zero_add]
      rw [hres]
      have hmul_ne : ∀ x : ℕ, 256 * x ≠ 0 ↔ x ≠ 0 := fun x => by omega
      rw [hmul_ne, ih q' hq'_lt]
      constructor
      · rintro ⟨j, hj, hbyte⟩
        refine ⟨j + 1, Nat.succ_lt_succ hj, ?_⟩
        unfold byteAt at hbyte ⊢
        have hpowj : 2 ^ (8 * (j + 1)) = 256 * 2 ^ (8 * j) := by
          rw [Nat.mul_add, Nat.pow_add]; ring
        rw [hpowj, ← Nat.div_div_eq_div_mul]
        exact hbyte
      · rintro ⟨j, hj, hbyte⟩
        cases j with
        | zero =>
          simp only [byteAt, Nat.mul_zero, Nat.pow_zero, Nat.div_one] at hbyte
          exact absurd hbyte hb0
        | succ j' =>
          refine ⟨j', Nat.lt_of_succ_lt_succ hj, ?_⟩
          unfold byteAt at hbyte ⊢
          have hpowj : 2 ^ (8 * (j' + 1)) = 256 * 2 ^ (8 * j') := by
            rw [Nat.mul_add, Nat.pow_add]; ring
          rw [hpowj, ← Nat.div_div_eq_div_mul] at hbyte
          exact hbyte

/-- 128-bit SWAR constants matching `interval_rle.rs:110-112, 134-136`. -/
def LO128 : BitVec 128 := BitVec.ofNat 128 (loMask 16)
def HI128 : BitVec 128 := BitVec.ofNat 128 (hiMask 16)

theorem loMask_16_eq : loMask 16 = 0x01010101010101010101010101010101 := by norm_num [loMask]
theorem hiMask_16_eq : hiMask 16 = 0x80808080808080808080808080808080 := by norm_num [hiMask]

theorem LO128_eq_hex : LO128 = 0x01010101010101010101010101010101#128 := by
  rw [LO128, loMask_16_eq]

theorem HI128_eq_hex : HI128 = 0x80808080808080808080808080808080#128 := by
  rw [HI128, hiMask_16_eq]

/-- BitVec 128 Mycroft zero-byte predicate (`(q - LO128) &&& (~~~q) &&& HI128 != 0`). -/
def hasZeroByte128 (q : BitVec 128) : Bool :=
  ((q - LO128) &&& (~~~q) &&& HI128) != 0#128

/-- Exact `BitVec 128` specialization of Mycroft's zero-byte test. -/
theorem hasZeroByte128_iff (q : BitVec 128) :
    hasZeroByte128 q = true ↔ ∃ j < 16, byteAt q.toNat j = 0 := by
  have h128 : 8 * 16 = 128 := rfl
  have hmain := mycroft_zero_byte_iff 16 q.toNat (by rw [h128]; exact q.isLt)
  rw [h128] at hmain
  unfold hasZeroByte128
  rw [bne_iff_ne, ne_eq, ← BitVec.toNat_inj]
  have hlo_lt : loMask 16 < 2 ^ 128 := by rw [← h128]; exact loMask_lt 16
  have hhi_lt : hiMask 16 < 2 ^ 128 := by rw [← h128]; exact hiMask_lt 16
  have hlo : LO128.toNat = loMask 16 := by
    rw [LO128, BitVec.toNat_ofNat, Nat.mod_eq_of_lt hlo_lt]
  have hhi : HI128.toNat = hiMask 16 := by
    rw [HI128, BitVec.toNat_ofNat, Nat.mod_eq_of_lt hhi_lt]
  have hsub : (q - LO128).toNat = (q.toNat + 2 ^ 128 - loMask 16) % 2 ^ 128 := by
    rw [BitVec.toNat_sub, hlo, Nat.add_comm (2 ^ 128 - loMask 16) q.toNat,
        ← Nat.add_sub_assoc (le_of_lt hlo_lt)]
  have hnot : (~~~q).toNat = 2 ^ 128 - 1 - q.toNat := BitVec.toNat_not
  have hzero : (0#128 : BitVec 128).toNat = 0 := BitVec.toNat_ofNat 128 0
  rw [BitVec.toNat_and, BitVec.toNat_and, hsub, hnot, hhi, hzero]
  exact hmain

end MycroftSwar

section SwarInteriorQuartet

/-- Pack 16 bytes in little-endian order into `BitVec 128`, matching `u128::from_le_bytes`. -/
def packLE16 (arr : Fin 16 → UInt8) : BitVec 128 :=
  BitVec.ofNat 128 ((List.finRange 16).foldr
    (fun j acc => (arr j).toNat + 256 * acc) 0)

private theorem packLE_aux_lt (k : ℕ) (f : ℕ → UInt8) :
    (List.range k).foldr (fun j acc => (f j).toNat + 256 * acc) 0 < 2 ^ (8 * k) := by
  induction k generalizing f with
  | zero => simp
  | succ k ih =>
    have hrange : List.range (k + 1) = 0 :: (List.range k).map (· + 1) := by
      rw [List.range_succ_eq_map]
    rw [hrange, List.foldr_cons, List.foldr_map]
    have hsub := ih (fun j => f (j + 1))
    have hf0 : (f 0).toNat < 256 := (f 0).toNat_lt
    have hpow : 2 ^ (8 * (k + 1)) = 256 * 2 ^ (8 * k) := by
      rw [Nat.mul_add, Nat.pow_add]; ring
    omega

private theorem packLE_aux_byteAt (k : ℕ) (f : ℕ → UInt8) (j : ℕ) (hj : j < k) :
    byteAt ((List.range k).foldr (fun i acc => (f i).toNat + 256 * acc) 0) j = (f j).toNat := by
  induction k generalizing f j with
  | zero => omega
  | succ k ih =>
    have hrange : List.range (k + 1) = 0 :: (List.range k).map (· + 1) := by
      rw [List.range_succ_eq_map]
    rw [hrange, List.foldr_cons, List.foldr_map]
    cases j with
    | zero =>
      simp only [byteAt, Nat.mul_zero, Nat.pow_zero, Nat.div_one, Nat.add_mul_mod_self_left]
      exact Nat.mod_eq_of_lt (f 0).toNat_lt
    | succ j' =>
      unfold byteAt
      have hpow : 2 ^ (8 * (j' + 1)) = 256 * 2 ^ (8 * j') := by
        rw [Nat.mul_add, Nat.pow_add]; ring
      rw [hpow, ← Nat.div_div_eq_div_mul]
      have hdiv256 : ((f 0).toNat + 256 *
          (List.range k).foldr (fun i acc => (f (i + 1)).toNat + 256 * acc) 0) / 256 =
          (List.range k).foldr (fun i acc => (f (i + 1)).toNat + 256 * acc) 0 := by
        have hf0 := (f 0).toNat_lt
        omega
      rw [hdiv256]
      exact ih (fun i => f (i + 1)) j' (Nat.lt_of_succ_lt_succ hj)

/-- Little-endian byte extraction from `packLE16 arr`. -/
theorem byteAt_packLE16 (arr : Fin 16 → UInt8) (j : ℕ) (hj : j < 16) :
    byteAt (packLE16 arr).toNat j = (arr ⟨j, hj⟩).toNat := by
  let f : ℕ → UInt8 := fun i => if hi : i < 16 then arr ⟨i, hi⟩ else 0
  have hfold : (List.finRange 16).foldr (fun i acc => (arr i).toNat + 256 * acc) 0 =
      (List.range 16).foldr (fun i acc => (f i).toNat + 256 * acc) 0 := by
    have hmap : List.finRange 16 = (List.range 16).pmap (fun i hi => ⟨i, hi⟩)
        (fun i hi => List.mem_range.mp hi) := by
      apply List.ext_getElem <;> simp
    rw [hmap]
    clear hmap
    have : ∀ (l : List ℕ) (hl : ∀ i ∈ l, i < 16),
        (l.pmap (fun i hi => (⟨i, hi⟩ : Fin 16)) hl).foldr
          (fun i acc => (arr i).toNat + 256 * acc) 0 =
        l.foldr (fun i acc => (f i).toNat + 256 * acc) 0 := by
      intro l hl
      induction l with
      | nil => rfl
      | cons a as ih =>
        simp only [List.pmap, List.foldr_cons]
        have ha : a < 16 := hl a (List.mem_cons_self ..)
        rw [ih (fun i hi => hl i (List.mem_cons_of_mem a hi))]
        simp [f, ha]
    exact this _ _
  have hlt := packLE_aux_lt 16 f
  unfold packLE16
  rw [hfold, BitVec.toNat_ofNat, Nat.mod_eq_of_lt (by simpa using hlt)]
  rw [packLE_aux_byteAt 16 f j hj]
  simp [f, hj]

private theorem testBit_byteAt (x j i : ℕ) :
    (byteAt x j).testBit i = (decide (i < 8) && x.testBit (8 * j + i)) := by
  unfold byteAt
  have h256 : (256 : ℕ) = 2 ^ 8 := rfl
  rw [h256, Nat.testBit_mod_two_pow, Nat.testBit_div_two_pow, Nat.add_comm i (8 * j)]

private theorem byteAt_xor (x y : BitVec 128) (j : ℕ) :
    byteAt (x ^^^ y).toNat j = byteAt x.toNat j ^^^ byteAt y.toNat j := by
  apply Nat.eq_of_testBit_eq
  intro i
  rw [Nat.testBit_xor, testBit_byteAt, testBit_byteAt, testBit_byteAt]
  by_cases hi : i < 8
  · simp [hi, BitVec.toNat_xor, Nat.testBit_xor]
  · simp [hi]

private theorem byteAt_or (x y : BitVec 128) (j : ℕ) :
    byteAt (x ||| y).toNat j = byteAt x.toNat j ||| byteAt y.toNat j := by
  apply Nat.eq_of_testBit_eq
  intro i
  rw [Nat.testBit_or, testBit_byteAt, testBit_byteAt, testBit_byteAt]
  by_cases hi : i < 8
  · simp [hi, BitVec.toNat_or, Nat.testBit_or]
  · simp [hi]

private theorem byteAt_ushiftRight_bytes (x : BitVec 128) (s j : ℕ) :
    byteAt (x >>> (8 * s)).toNat j = byteAt x.toNat (j + s) := by
  unfold byteAt
  rw [BitVec.toNat_ushiftRight, Nat.shiftRight_eq_div_pow, Nat.div_div_eq_div_mul, ← Nat.pow_add,
    Nat.mul_add, Nat.add_comm (8 * s)]

private theorem byteAt_maskUnused (k j : ℕ) (hj : j < 16) :
    byteAt ((BitVec.allOnes 128) <<< (k * 8)).toNat j = if j < k then 0 else 255 := by
  apply Nat.eq_of_testBit_eq
  intro i
  rw [testBit_byteAt]
  by_cases hi : i < 8
  · simp only [hi, decide_true, Bool.true_and]
    have hlt128 : 8 * j + i < 128 := by omega
    have hlsb : ((BitVec.allOnes 128) <<< (k * 8)).toNat.testBit (8 * j + i) =
        ((BitVec.allOnes 128) <<< (k * 8)).getLsbD (8 * j + i) := rfl
    rw [hlsb, BitVec.getLsbD_shiftLeft]
    by_cases hjk : j < k
    · have hnot : ¬ (k * 8 ≤ 8 * j + i) := by omega
      simp [hjk, hnot]
    · have hnotlt : ¬ (8 * j + i < k * 8) := by omega
      have hsub : 8 * j + i - k * 8 < 128 := by omega
      simp only [hjk, ↓reduceIte, hlt128, hnotlt, decide_true, decide_false, Bool.not_false,
        Bool.and_true, BitVec.getLsbD_allOnes, hsub]
      have h255 : (255 : ℕ).testBit i = true := by
        have hfin : ∀ t : Fin 8, (255 : ℕ).testBit t.val = true := by decide
        exact hfin ⟨i, hi⟩
      exact h255.symm
  · simp only [hi, decide_false, Bool.false_and]
    split_ifs
    · simp
    · exact (Nat.testBit_lt_two_pow (lt_of_lt_of_le (by decide : 255 < 2 ^ 8)
        (Nat.pow_le_pow_right (by decide) (by omega)))).symm

/-- Exact Lean 4 model of `src/open/interval_rle.rs:103-114` (`swar_u128_has_interior_quartet`).
Note: `len ∈ [5, 16]` checks `len - 4` lanes (for `INLINE` words); `len = 17` checks all `13`
lanes `0..12` (`MASK13 = !0u128 << (13 * 8)` in `scan_long_word_flags`). -/
def swarU128HasInteriorQuartet (arr : Fin 16 → UInt8) (len : ℕ) : Bool :=
  let u := packLE16 arr
  let d := u ^^^ (u >>> 8)
  let q := d ||| (d >>> 8) ||| (d >>> 16)
  let maskUnused := (BitVec.allOnes 128) <<< ((len - 4) * 8)
  let qm := q ||| maskUnused
  hasZeroByte128 qm

private theorem nat_or_eq_zero_iff (a b : ℕ) : (a ||| b) = 0 ↔ a = 0 ∧ b = 0 := by
  constructor
  · intro h
    constructor <;> apply Nat.eq_of_testBit_eq <;> intro i
    · have := congrArg (fun n => n.testBit i) h
      simp only [Nat.testBit_or, Nat.zero_testBit, Bool.or_eq_false_iff] at this
      rw [Nat.zero_testBit]; exact this.1
    · have := congrArg (fun n => n.testBit i) h
      simp only [Nat.testBit_or, Nat.zero_testBit, Bool.or_eq_false_iff] at this
      rw [Nat.zero_testBit]; exact this.2
  · rintro ⟨rfl, rfl⟩; rfl

private theorem nat_xor_eq_zero_iff (a b : ℕ) : (a ^^^ b) = 0 ↔ a = b := by
  constructor
  · intro h
    apply Nat.eq_of_testBit_eq; intro i
    have := congrArg (fun n => n.testBit i) h
    simp only [Nat.testBit_xor, Nat.zero_testBit] at this
    cases ha : a.testBit i <;> cases hb : b.testBit i <;> simp [ha, hb] at this ⊢
  · rintro rfl; simp

/-- Main SWAR-u128 theorem (both zero false negatives AND zero false positives):
for every 16-byte slot `arr` and every `len ∈ [5, 17]`,
`swarU128HasInteriorQuartet arr len = true` if and only if there exists a quartet
starting at `k` (`k + 4 < len`, hence `k + 3 < 16`) inside `arr`. -/
theorem swarU128HasInteriorQuartet_iff (arr : Fin 16 → UInt8) {len : ℕ}
    (hlen5 : 5 ≤ len) (hlen17 : len ≤ 17) :
    swarU128HasInteriorQuartet arr len = true ↔
      ∃ k, ∃ (_ : k + 4 < len),
        arr ⟨k, by omega⟩ = arr ⟨k + 1, by omega⟩ ∧
        arr ⟨k + 1, by omega⟩ = arr ⟨k + 2, by omega⟩ ∧
        arr ⟨k + 2, by omega⟩ = arr ⟨k + 3, by omega⟩ := by
  unfold swarU128HasInteriorQuartet
  dsimp only
  rw [hasZeroByte128_iff]
  set u := packLE16 arr
  set d := u ^^^ (u >>> 8)
  set q := d ||| (d >>> 8) ||| (d >>> 16)
  set maskUnused := (BitVec.allOnes 128) <<< ((len - 4) * 8)
  constructor
  · rintro ⟨j, hj16, hzero⟩
    rw [byteAt_or, byteAt_maskUnused (len - 4) j hj16] at hzero
    by_cases hjk : j < len - 4
    · simp only [hjk, ↓reduceIte, Nat.or_zero] at hzero
      have hq_bytes : byteAt q.toNat j =
          ((arr ⟨j, by omega⟩).toNat ^^^ (arr ⟨j + 1, by omega⟩).toNat) |||
          ((arr ⟨j + 1, by omega⟩).toNat ^^^ (arr ⟨j + 2, by omega⟩).toNat) |||
          ((arr ⟨j + 2, by omega⟩).toNat ^^^ (arr ⟨j + 3, by omega⟩).toNat) := by
        simp only [q, d, byteAt_or, byteAt_ushiftRight_bytes (s := 1),
          byteAt_ushiftRight_bytes (s := 2), byteAt_xor]
        rw [byteAt_packLE16 arr j (by omega),
            byteAt_packLE16 arr (j + 1) (by omega),
            byteAt_packLE16 arr (j + 2) (by omega),
            byteAt_packLE16 arr (j + 3) (by omega)]
      rw [hq_bytes, nat_or_eq_zero_iff, nat_or_eq_zero_iff,
          nat_xor_eq_zero_iff, nat_xor_eq_zero_iff, nat_xor_eq_zero_iff] at hzero
      exact ⟨j, by omega, UInt8.toNat_inj.mp hzero.1.1,
        UInt8.toNat_inj.mp hzero.1.2, UInt8.toNat_inj.mp hzero.2⟩
    · simp only [hjk, ↓reduceIte] at hzero
      have h255 : (byteAt q.toNat j ||| 255) ≠ 0 := by
        intro h0
        have := (nat_or_eq_zero_iff _ _).mp h0
        omega
      exact absurd hzero h255
  · rintro ⟨k, hk, heq1, heq2, heq3⟩
    refine ⟨k, by omega, ?_⟩
    rw [byteAt_or, byteAt_maskUnused (len - 4) k (by omega)]
    have hk_lt : k < len - 4 := by omega
    simp only [hk_lt, ↓reduceIte, Nat.or_zero]
    simp only [q, d, byteAt_or, byteAt_ushiftRight_bytes (s := 1),
      byteAt_ushiftRight_bytes (s := 2), byteAt_xor]
    rw [byteAt_packLE16 arr k (by omega),
        byteAt_packLE16 arr (k + 1) (by omega),
        byteAt_packLE16 arr (k + 2) (by omega),
        byteAt_packLE16 arr (k + 3) (by omega),
        heq1, heq2, heq3]
    simp

/-- Helper: extract a 16-byte window at offset `off` from `bytes : List UInt8`. -/
def window16 (bytes : List UInt8) (off : ℕ) : Fin 16 → UInt8 :=
  fun j => bytes.getD (off + j.val) 0

private theorem list_getD_eq_getElem (l : List UInt8) {i : ℕ} (hi : i < l.length) :
    l.getD i 0 = l[i]'hi := by
  simp [List.getD, List.getElem?_eq_getElem hi]

/-- 16-byte window check with `MASK13 = !0u128 << (13 * 8)` (all 13 quartet starts `0..12`,
i.e. `len = 17` in `swarU128HasInteriorQuartet`), matching `check16` in
`src/open/interval_rle.rs:134-142`. -/
def check16At (bytes : List UInt8) (off : ℕ) : Bool :=
  swarU128HasInteriorQuartet (window16 bytes off) 17

theorem check16At_iff (bytes : List UInt8) {off : ℕ} (hoff : off + 16 ≤ bytes.length) :
    check16At bytes off = true ↔
      ∃ k, off ≤ k ∧ k < off + 13 ∧ hasQuartetAt bytes k := by
  unfold check16At
  rw [swarU128HasInteriorQuartet_iff (window16 bytes off) (by decide) (by decide)]
  constructor
  · rintro ⟨d, hd, h1, h2, h3⟩
    simp only [window16] at h1 h2 h3
    rw [list_getD_eq_getElem bytes (by omega : off + d < bytes.length),
        list_getD_eq_getElem bytes (by omega : off + (d + 1) < bytes.length)] at h1
    rw [list_getD_eq_getElem bytes (by omega : off + (d + 1) < bytes.length),
        list_getD_eq_getElem bytes (by omega : off + (d + 2) < bytes.length)] at h2
    rw [list_getD_eq_getElem bytes (by omega : off + (d + 2) < bytes.length),
        list_getD_eq_getElem bytes (by omega : off + (d + 3) < bytes.length)] at h3
    refine ⟨off + d, by omega, by omega, by omega, by omega, by omega, by omega, ?_, ?_, ?_⟩
    · simpa [Nat.add_assoc] using h1
    · simpa [Nat.add_assoc] using h2
    · simpa [Nat.add_assoc] using h3
  · rintro ⟨k, hlo, hhi, h0, h1, h2, h3, heq1, heq2, heq3⟩
    refine ⟨k - off, by omega, ?_, ?_, ?_⟩
    · have hk0 : off + (k - off) = k := by omega
      have hk1 : off + (k - off + 1) = k + 1 := by omega
      simp only [window16, hk0, hk1,
        list_getD_eq_getElem bytes h0, list_getD_eq_getElem bytes h1]
      exact heq1
    · have hk1 : off + (k - off + 1) = k + 1 := by omega
      have hk2 : off + (k - off + 2) = k + 2 := by omega
      simp only [window16, hk1, hk2,
        list_getD_eq_getElem bytes h1, list_getD_eq_getElem bytes h2]
      exact heq2
    · have hk2 : off + (k - off + 2) = k + 2 := by omega
      have hk3 : off + (k - off + 3) = k + 3 := by omega
      simp only [window16, hk2, hk3,
        list_getD_eq_getElem bytes h2, list_getD_eq_getElem bytes h3]
      exact heq3

/-- 13-byte-strided sliding-window loop matching `scan_long_word_flags`
(`src/open/interval_rle.rs:144-155`). -/
def scanLongLoop (bytes : List UInt8) (limit i : ℕ) : Bool :=
  if h : i < limit then
    if check16At bytes i then true
    else scanLongLoop bytes limit (i + 13)
  else
    check16At bytes limit
termination_by limit - i

/-- Exact model of `src/open/interval_rle.rs:120-157` (`scan_long_word_flags`):
returns `(has_int <<< 3) ||| suff` for `bytes.length ≥ 17`. -/
def scanLongWordFlags (bytes : List UInt8) : ℕ :=
  let hasInt := if scanLongLoop bytes (bytes.length - 17) 0 then 1 else 0
  let suff := trailingRunLenCap4 bytes
  hasInt * 8 + suff

private theorem scanLongLoop_iff (bytes : List UInt8) {limit : ℕ}
    (hlim : limit + 16 ≤ bytes.length) (i : ℕ) :
    scanLongLoop bytes limit i = true ↔
      ∃ k, min i limit ≤ k ∧ k < limit + 13 ∧ hasQuartetAt bytes k := by
  induction hd : limit - i using Nat.strong_induction_on generalizing i with
  | _ d ih =>
    unfold scanLongLoop
    split_ifs with hlt hchk
    · have hi16 : i + 16 ≤ bytes.length := by omega
      have hmin_i : min i limit = i := Nat.min_eq_left (le_of_lt hlt)
      rw [hmin_i]
      simp only [true_iff]
      obtain ⟨k, hlo, hhi, hq⟩ := (check16At_iff bytes hi16).mp hchk
      exact ⟨k, hlo, by omega, hq⟩
    · have hi16 : i + 16 ≤ bytes.length := by omega
      have hmin_i : min i limit = i := Nat.min_eq_left (le_of_lt hlt)
      rw [hmin_i]
      have hdec : limit - (i + 13) < d := by omega
      rw [ih (limit - (i + 13)) hdec (i + 13) rfl]
      constructor
      · rintro ⟨k, hlo, hhi, hq⟩
        exact ⟨k, by omega, hhi, hq⟩
      · rintro ⟨k, hlo, hhi, hq⟩
        by_cases hki : k < i + 13
        · exfalso
          exact hchk ((check16At_iff bytes hi16).mpr ⟨k, hlo, hki, hq⟩)
        · exact ⟨k, by omega, hhi, hq⟩
    · have hmin_lim : min i limit = limit := Nat.min_eq_right (Nat.le_of_not_lt hlt)
      rw [hmin_lim]
      exact check16At_iff bytes hlim

/-- Exactness of `scan_long_word_flags` bit 3 (`src/open/interval_rle.rs:120-157`):
for every `LONG` word (`bytes.length ≥ 17`), the interior-quartet flag is `1` if and only if
`bytes` contains an interior quartet (`k + 4 < bytes.length`). Zero false negatives and zero
false positives. -/
theorem scanLongWordFlags_interior_iff (bytes : List UInt8) (hlen : 17 ≤ bytes.length) :
    scanLongWordFlags bytes / 8 = 1 ↔ hasInteriorQuartet bytes := by
  have hsuff_lt : trailingRunLenCap4 bytes < 8 := Nat.lt_of_le_of_lt (trailingRunLenCap4_le bytes) (by decide)
  have hdiv : scanLongWordFlags bytes / 8 =
      if scanLongLoop bytes (bytes.length - 17) 0 then 1 else 0 := by
    unfold scanLongWordFlags
    dsimp only
    split_ifs <;> omega
  rw [hdiv]
  have hloop := scanLongLoop_iff bytes (limit := bytes.length - 17) (by omega) 0
  simp only [Nat.zero_min] at hloop
  constructor
  · intro h1
    have htrue : scanLongLoop bytes (bytes.length - 17) 0 = true := by
      cases hc : scanLongLoop bytes (bytes.length - 17) 0
      · simp [hc] at h1
      · rfl
    obtain ⟨k, _, hhi, hq⟩ := hloop.mp htrue
    exact ⟨k, by omega, hq⟩
  · rintro ⟨k, hk, hq⟩
    have htrue : scanLongLoop bytes (bytes.length - 17) 0 = true :=
      hloop.mpr ⟨k, Nat.zero_le k, by omega, hq⟩
    simp [htrue]

/-- Exactness of `scan_long_word_flags` bits `0..2`: recovers `trailingRunLenCap4 bytes`. -/
theorem scanLongWordFlags_suff_eq (bytes : List UInt8) :
    scanLongWordFlags bytes % 8 = trailingRunLenCap4 bytes := by
  have hsuff_lt : trailingRunLenCap4 bytes < 8 := Nat.lt_of_le_of_lt (trailingRunLenCap4_le bytes) (by decide)
  unfold scanLongWordFlags
  dsimp only
  split_ifs <;> omega

end SwarInteriorQuartet

end LeanBwt.Settlement
