/-!
# Packed `acc` Register (`place * 64 + k`) on 64-bit Two's Complement

Formalizes the exact x86-64 register encoding used in `lanes/src/lanes.s` and `lanes/src/three.s`:
`acc = packAcc place k = BitVec.ofInt 64 (place * 64 + k)`
where `place : Int` is `(next_symbol_ptr - stop_ptr)` and `k < 64`.
-/

namespace CfeLanes

/-- The maximum number of symbols a bzip2 block can hold (`18002 * 50`). -/
def MAX_OUT : Nat := 18002 * 50

/-- Pack `(place, k)` into a 64-bit two's-complement register: `place * 64 + k`. -/
def packAcc (place : Int) (k : Nat) : BitVec 64 :=
  BitVec.ofInt 64 (place * 64 + k)

/-- Valid range for `place` during decoding (well inside `[-2^56, 2^56)`). -/
def PlaceOk (place : Int) : Prop :=
  -(MAX_OUT : Int) ≤ place ∧ place ≤ 2

theorem packAcc_toInt (place : Int) (k : Nat)
    (hp : -(2^56 : Int) ≤ place ∧ place < 2^56) (hk : k < 64) :
    (packAcc place k).toInt = place * 64 + k := by
  unfold packAcc
  rw [BitVec.toInt_ofInt]
  exact Int.bmod_eq_of_le (by omega) (by omega)

theorem packAcc_getLsbD_low6 (place : Int) (k i : Nat) (hk : k < 64) (hi : i < 6) :
    (packAcc place k).getLsbD i = k.testBit i := by
  unfold packAcc
  have h1 : (BitVec.ofInt 64 (place * 64 + k)).getLsbD i =
      (BitVec.ofInt 64 (place * 64 + k)).toNat.testBit i := rfl
  rw [h1, BitVec.toNat_ofInt]
  have hmod : ((place * 64 + (k : Int)) % (2 ^ 64)).toNat % (2 ^ 6) = k := by omega
  have htb := Nat.testBit_mod_two_pow (x := ((place * 64 + (k : Int)) % (2 ^ 64)).toNat) 6 i
  rw [hmod] at htb
  rw [htb]
  simp [hi]

theorem testBit_63_of_lt6 (i : Nat) (hi : i < 6) : (63 : Nat).testBit i = true := by
  match i, hi with
  | 0, _ | 1, _ | 2, _ | 3, _ | 4, _ | 5, _ => decide

theorem testBit_63_of_ge6 (i : Nat) (hi : 6 ≤ i) : (63 : Nat).testBit i = false :=
  Nat.testBit_lt_two_pow (by have := Nat.pow_le_pow_right (by omega : 1 ≤ 2) hi; omega)

theorem testBit_7_of_lt3 (i : Nat) (hi : i < 3) : (7 : Nat).testBit i = true := by
  match i, hi with
  | 0, _ | 1, _ | 2, _ => decide

theorem testBit_7_of_ge3 (i : Nat) (hi : 3 ≤ i) : (7 : Nat).testBit i = false :=
  Nat.testBit_lt_two_pow (by have := Nat.pow_le_pow_right (by omega : 1 ≤ 2) hi; omega)

/-- Exactness of `and acc, 63`: extracts `k`. -/
theorem packAcc_and_63 (place : Int) (k : Nat) (hk : k < 64) :
    packAcc place k &&& (63 : BitVec 64) = BitVec.ofNat 64 k := by
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  rw [BitVec.getLsbD_and, BitVec.getLsbD_ofNat]
  have h63 : (63 : BitVec 64).getLsbD i = (63 : Nat).testBit i := rfl
  rw [h63]
  by_cases h6 : i < 6
  · rw [packAcc_getLsbD_low6 place k i hk h6, testBit_63_of_lt6 i h6]
    simp [hi]
  · rw [testBit_63_of_ge6 i (by omega)]
    have hkf : k.testBit i = false :=
      Nat.testBit_lt_two_pow (by have := Nat.pow_le_pow_right (by omega : 1 ≤ 2) (by omega : 6 ≤ i); omega)
    simp [hkf, hi]

/-- Exactness of `andn rbx, acc, -1` masked to 6 bits (what `shrx` reads): `63 - k`. -/
theorem not_and_63_eq_sub (m : Fin 64) :
    (~~~BitVec.ofNat 64 m.val) &&& (63 : BitVec 64) = BitVec.ofNat 64 (63 - m.val) := by
  have : ∀ x : BitVec 6, ((~~~x.setWidth 64) &&& (63 : BitVec 64)) = (63#6 - x).setWidth 64 := by
    decide
  have hx := this (BitVec.ofNat 6 m.val)
  have hm : (BitVec.ofNat 6 m.val).setWidth 64 = BitVec.ofNat 64 m.val := by
    apply BitVec.eq_of_toNat_eq
    simp only [BitVec.toNat_setWidth, BitVec.toNat_ofNat]
    omega
  have hr : (63#6 - BitVec.ofNat 6 m.val).setWidth 64 = BitVec.ofNat 64 (63 - m.val) := by
    apply BitVec.eq_of_toNat_eq
    simp only [BitVec.toNat_setWidth, BitVec.toNat_sub, BitVec.toNat_ofNat]
    omega
  rw [hm, hr] at hx
  exact hx

theorem packAcc_andn_neg1_low6 (place : Int) (k : Nat) (hk : k < 64) :
    ((~~~packAcc place k) &&& (63 : BitVec 64)) = BitVec.ofNat 64 (63 - k) := by
  have h1 : (~~~packAcc place k) &&& (63 : BitVec 64) =
      ~~~(packAcc place k &&& (63 : BitVec 64)) &&& (63 : BitVec 64) := by
    apply BitVec.eq_of_getLsbD_eq
    intro i hi
    simp only [BitVec.getLsbD_and, BitVec.getLsbD_not, hi, decide_true, Bool.true_and]
    cases (packAcc place k).getLsbD i <;> cases (63 : BitVec 64).getLsbD i <;> rfl
  rw [h1, packAcc_and_63 place k hk]
  exact not_and_63_eq_sub ⟨k, hk⟩

/-- Exactness of `rorx ebx, accd, 3; and ebx, 7`: yields `k / 8`. -/
theorem packAcc_rorx3_and7 (place : Int) (k : Nat) (hk : k < 64) :
    ((packAcc place k).truncate 32 |>.rotateRight 3) &&& (7 : BitVec 32) =
      BitVec.ofNat 32 (k / 8) := by
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  rw [BitVec.getLsbD_and, BitVec.getLsbD_ofNat]
  have h7 : (7 : BitVec 32).getLsbD i = (7 : Nat).testBit i := rfl
  rw [h7]
  by_cases h3 : i < 3
  · rw [testBit_7_of_lt3 i h3]
    have hrot : ((packAcc place k).truncate 32 |>.rotateRight 3).getLsbD i =
        (packAcc place k).getLsbD (i + 3) := by
      rw [BitVec.getLsbD_rotateRight]
      have hlt29 : i < 32 - 3 := by omega
      simp only [hlt29, ↓reduceIte, Nat.add_comm 3 i]
      rw [BitVec.truncate_eq_setWidth, BitVec.getLsbD_setWidth]
      simp [show i + 3 < 32 by omega]
    rw [hrot, packAcc_getLsbD_low6 place k (i + 3) hk (by omega)]
    simp only [Bool.and_true, hi, decide_true, Bool.true_and]
    rw [show k / 8 = k >>> 3 by omega, Nat.testBit_shiftRight, Nat.add_comm 3 i]
  · rw [testBit_7_of_ge3 i (by omega)]
    have hkd : (k / 8).testBit i = false :=
      Nat.testBit_lt_two_pow (by have := Nat.pow_le_pow_right (by omega : 1 ≤ 2) (by omega : 3 ≤ i); omega)
    simp [hkd, hi]

/-- Exactness of `and acc, -57` (mask `0xFFFF_FFFF_FFFF_FFC7`): replaces `k` with `k % 8`,
    preserving `place * 64` identically (for both negative and non-negative `place`). -/
theorem packAcc_and_neg57 (place : Int) (k : Nat) (hk : k < 64) :
    packAcc place k &&& BitVec.ofInt 64 (-57) = packAcc place (k % 8) := by
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  rw [BitVec.getLsbD_and]
  have hmask : (BitVec.ofInt 64 (-57)).getLsbD i = !(decide (3 ≤ i ∧ i < 6)) := by
    have : BitVec.ofInt 64 (-57) = ~~~(BitVec.ofNat 64 56) := by decide
    rw [this, BitVec.getLsbD_not, BitVec.getLsbD_ofNat]
    simp only [hi, decide_true, Bool.true_and]
    by_cases h3 : 3 ≤ i ∧ i < 6
    · have ht : (56 : Nat).testBit i = true := by
        match i, h3 with
        | 3, _ | 4, _ | 5, _ => decide
      simp [h3, ht]
    · have hf : (56 : Nat).testBit i = false := by
        by_cases h0 : i < 3
        · match i, h0 with
          | 0, _ | 1, _ | 2, _ => decide
        · exact Nat.testBit_lt_two_pow (by have := Nat.pow_le_pow_right (by omega : 1 ≤ 2) (by omega : 6 ≤ i); omega)
      simp [h3, hf]
  rw [hmask]
  by_cases h6 : i < 6
  · rw [packAcc_getLsbD_low6 place k i hk h6, packAcc_getLsbD_low6 place (k % 8) i (by omega) h6]
    by_cases h3 : 3 ≤ i
    · have hfalse : (k % 8).testBit i = false :=
        Nat.testBit_lt_two_pow (by have := Nat.pow_le_pow_right (by omega : 1 ≤ 2) h3; omega)
      simp [h3, h6, hfalse]
    · simp only [show ¬(3 ≤ i ∧ i < 6) by omega, decide_false, Bool.not_false, Bool.and_true]
      rw [show k % 8 = k % 2^3 by omega, Nat.testBit_mod_two_pow]
      simp [show i < 3 by omega]
  · simp only [show ¬(3 ≤ i ∧ i < 6) by omega, decide_false, Bool.not_false, Bool.and_true]
    change (packAcc place k).toNat.testBit i = (packAcc place (k % 8)).toNat.testBit i
    unfold packAcc
    rw [BitVec.toNat_ofInt, BitVec.toNat_ofInt]
    have hsh : ∀ x : Nat, x.testBit i = (x / 64).testBit (i - 6) := by
      intro x
      rw [show x / 64 = x >>> 6 by omega, Nat.testBit_shiftRight]
      congr 1; omega
    rw [hsh, hsh]
    congr 1
    omega

/-- Exactness of `sarx rbx, acc, 6`: extracts signed `place`. -/
theorem packAcc_sarx_6 (place : Int) (k : Nat)
    (hp : -(2^56 : Int) ≤ place ∧ place < 2^56) (hk : k < 64) :
    ((packAcc place k).sshiftRight 6).toInt = place := by
  rw [BitVec.toInt_sshiftRight, packAcc_toInt place k hp hk, Int.shiftRight_eq_div_pow]
  omega

/-- Exactness of `test acc, acc; js`: sign bit is set iff `place < 0`. -/
theorem packAcc_isNeg (place : Int) (k : Nat)
    (hp : -(2^56 : Int) ≤ place ∧ place < 2^56) (hk : k < 64) :
    (packAcc place k).msb = decide (place < 0) := by
  rw [BitVec.msb_eq_decide]
  unfold packAcc
  rw [BitVec.toNat_ofInt]
  by_cases hneg : place < 0
  · simp [hneg]; omega
  · simp [hneg]; omega

/-- Exactness of `add acc, (nsym * 64 + bits)`: adds `nsym` to `place` and `bits` to `k`. -/
theorem packAcc_add (place : Int) (k nsym bits : Nat) (_hno_ovf : k + bits < 64) :
    packAcc place k + BitVec.ofNat 64 (nsym * 64 + bits) =
      packAcc (place + nsym) (k + bits) := by
  unfold packAcc
  apply BitVec.eq_of_toNat_eq
  simp only [BitVec.toNat_add, BitVec.toNat_ofInt, BitVec.toNat_ofNat]
  omega

/-- Exactness of x86-64 unsigned carry flag (`CF`) on `add acc, rbp` in `STEP`. -/
theorem packAcc_add_carry_iff (place : Int) (k nsym bits : Nat)
    (hp_lo : -(2^56 : Int) ≤ place) (hp_neg : place < 0)
    (hnsym : nsym ≤ 3) (hno_ovf : k + bits < 64) :
    (packAcc place k).toNat + (BitVec.ofNat 64 (nsym * 64 + bits)).toNat ≥ 2^64 ↔
      0 ≤ place + (nsym : Int) := by
  have h1 : (packAcc place k).toNat = (2^64 + (place * 64 + k)).toNat := by
    unfold packAcc; rw [BitVec.toNat_ofInt]; omega
  have h2 : (BitVec.ofNat 64 (nsym * 64 + bits)).toNat = nsym * 64 + bits := by
    rw [BitVec.toNat_ofNat]; omega
  rw [h1, h2]
  omega

/-- Exactness of `sub acc, (syms << 6)` in `RUNEND` / `step`. -/
theorem packAcc_sub_syms (place : Int) (k syms : Nat) :
    packAcc place k - BitVec.ofNat 64 (syms * 64) =
      packAcc (place - syms) k := by
  unfold packAcc
  apply BitVec.eq_of_toNat_eq
  simp only [BitVec.toNat_sub, BitVec.toNat_ofInt, BitVec.toNat_ofNat]
  omega

/-- Exactness of `and accd, 63; sub accd, giveback` in `RUNEND`. -/
theorem packAcc_runend_sub_k (k giveback : Nat) (hk : k < 64) (hg : giveback ≤ k) :
    ((BitVec.ofNat 32 k - BitVec.ofNat 32 giveback).setWidth 64) =
      packAcc 0 (k - giveback) := by
  unfold packAcc
  apply BitVec.eq_of_toNat_eq
  rw [BitVec.toNat_setWidth, BitVec.toNat_sub, BitVec.toNat_ofNat, BitVec.toNat_ofNat,
    BitVec.toNat_ofInt]
  omega

/-- Unsigned `cmp acc, 64` / `cmp acc, 128` (`cmovb`) classify `surplus` (`0`, `1`, `2`) exactly. -/
theorem packAcc_surplus_lt_64 (surplus k : Nat) (hs : surplus ≤ 2) (hk : k < 64) :
    (packAcc (surplus : Int) k).toNat < 64 ↔ surplus = 0 := by
  unfold packAcc
  rw [BitVec.toNat_ofInt]
  omega

theorem packAcc_surplus_lt_128 (surplus k : Nat) (hs : surplus ≤ 2) (hk : k < 64) :
    (packAcc (surplus : Int) k).toNat < 128 ↔ surplus < 2 := by
  unfold packAcc
  rw [BitVec.toNat_ofInt]
  omega

/-- Exactness of `lea acc, [acc + len + 64]` in `ODD` `_256`. -/
theorem packAcc_odd_256 (place : Int) (k len : Nat) (_hno_ovf : k + len < 64) :
    packAcc place k + BitVec.ofNat 64 len + BitVec.ofNat 64 64 =
      packAcc (place + 1) (k + len) := by
  unfold packAcc
  apply BitVec.eq_of_toNat_eq
  simp only [BitVec.toNat_add, BitVec.toNat_ofInt, BitVec.toNat_ofNat]
  omega

end CfeLanes
