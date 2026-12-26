import CfeLanes.PackedAcc

/-!
# `RUNEND` Giveback Exactness (`bswap`, `neg/shl/shrx`, `cmovb 64/128`)

Formalizes `lanes/src/lanes.s:61-77` and `lanes/src/three.s:55-74`.
-/

namespace CfeLanes

/-- Root entry layout of `tree.rs:21,149` after `bswap eax` (`lanes.s:40`):
    byte 0 = `s0`, byte 1 = `s1`, byte 2 = `s2`, byte 3 = `metaB`. -/
def bswappedRoot (s0 s1 s2 metaB : BitVec 8) : BitVec 32 :=
  metaB.setWidth 32 <<< 24 |||
  s2.setWidth 32 <<< 16 |||
  s1.setWidth 32 <<< 8 |||
  s0.setWidth 32

/-- Low 8 bits (`al`) of a 32-bit word. -/
def loByte (w : BitVec 32) : BitVec 8 := w.truncate 8

/-- Next 8 bits (`ah`) of a 32-bit word. -/
def hiByte (w : BitVec 32) : BitVec 8 := (w >>> 8).truncate 8

/-- Model of `RUNEND`'s exact `neg ebx; shl ebx, 3; shrx eax, eax, ebx; cmovb` sequence. -/
def runEndGiveback (lenOf : BitVec 8 → Nat) (w : BitVec 32)
    (place : Int) (surplus kAfter : Nat) : Nat :=
  let shiftBits := (-place).toNat * 8
  let shifted := w >>> shiftBits
  let b0 := lenOf (loByte shifted)
  let b1 := lenOf (hiByte shifted)
  let acc := packAcc (surplus : Int) kAfter
  let effB1 := if acc.toNat < 128 then 0 else b1
  let effB0 := if acc.toNat < 64 then 0 else b0
  effB1 + effB0

private theorem bit_bswappedRoot_get (s0 s1 s2 metaB : BitVec 8) (j : Nat) (hj : j < 32) :
    (bswappedRoot s0 s1 s2 metaB).getLsbD j =
      if j < 8 then s0.getLsbD j
      else if j < 16 then s1.getLsbD (j - 8)
      else if j < 24 then s2.getLsbD (j - 16)
      else metaB.getLsbD (j - 24) := by
  unfold bswappedRoot
  rw [BitVec.getLsbD_or, BitVec.getLsbD_or, BitVec.getLsbD_or]
  rw [BitVec.getLsbD_shiftLeft, BitVec.getLsbD_shiftLeft, BitVec.getLsbD_shiftLeft]
  simp only [hj, decide_true, Bool.true_and, BitVec.getLsbD_setWidth]
  by_cases h8 : j < 8
  · simp [h8, show j < 16 by omega, show j < 24 by omega]
  · by_cases h16 : j < 16
    · have hf : s0.getLsbD j = false := BitVec.getLsbD_of_ge s0 j (by omega)
      simp [h8, h16, show j < 24 by omega, show j - 8 < 8 by omega, show j - 8 < 32 by omega, hf]
    · by_cases h24 : j < 24
      · have hf0 : s0.getLsbD j = false := BitVec.getLsbD_of_ge s0 j (by omega)
        have hf1 : s1.getLsbD (j - 8) = false := BitVec.getLsbD_of_ge s1 (j - 8) (by omega)
        simp [h8, h16, h24, show j - 16 < 8 by omega, show j - 16 < 32 by omega, hf0, hf1]
      · have hf0 : s0.getLsbD j = false := BitVec.getLsbD_of_ge s0 j (by omega)
        have hf1 : s1.getLsbD (j - 8) = false := BitVec.getLsbD_of_ge s1 (j - 8) (by omega)
        have hf2 : s2.getLsbD (j - 16) = false := BitVec.getLsbD_of_ge s2 (j - 16) (by omega)
        simp [h8, h16, h24, show j - 24 < 8 by omega, show j - 24 < 32 by omega, hf0, hf1, hf2]

/-- Helper: shifting `bswappedRoot s0 s1 s2 metaB` right by `8` puts `s1` in `al` and `s2` in `ah`. -/
theorem bswappedRoot_shr8 (s0 s1 s2 metaB : BitVec 8) :
    loByte (bswappedRoot s0 s1 s2 metaB >>> 8) = s1 ∧
    hiByte (bswappedRoot s0 s1 s2 metaB >>> 8) = s2 := by
  constructor
  · apply BitVec.eq_of_getLsbD_eq
    intro i hi
    unfold loByte
    rw [BitVec.truncate_eq_setWidth, BitVec.getLsbD_setWidth, BitVec.getLsbD_ushiftRight]
    simp only [hi, decide_true, Bool.true_and]
    rw [bit_bswappedRoot_get s0 s1 s2 metaB (8 + i) (by omega)]
    simp [show ¬(8 + i < 8) by omega, show 8 + i < 16 by omega]
  · apply BitVec.eq_of_getLsbD_eq
    intro i hi
    unfold hiByte
    rw [BitVec.truncate_eq_setWidth, BitVec.getLsbD_setWidth,
      BitVec.getLsbD_ushiftRight, BitVec.getLsbD_ushiftRight]
    simp only [hi, decide_true, Bool.true_and]
    rw [bit_bswappedRoot_get s0 s1 s2 metaB (8 + (8 + i)) (by omega)]
    simp [show ¬(8 + (8 + i) < 8) by omega, show ¬(8 + (8 + i) < 16) by omega,
      show 8 + (8 + i) < 24 by omega, show 8 + (8 + i) - 16 = i by omega]

/-- Helper: shifting `bswappedRoot s0 s1 s2 metaB` right by `16` puts `s2` in `al`. -/
theorem bswappedRoot_shr16_lo (s0 s1 s2 metaB : BitVec 8) :
    loByte (bswappedRoot s0 s1 s2 metaB >>> 16) = s2 := by
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  unfold loByte
  rw [BitVec.truncate_eq_setWidth, BitVec.getLsbD_setWidth, BitVec.getLsbD_ushiftRight]
  simp only [hi, decide_true, Bool.true_and]
  rw [bit_bswappedRoot_get s0 s1 s2 metaB (16 + i) (by omega)]
  simp [show ¬(16 + i < 8) by omega, show ¬(16 + i < 16) by omega,
    show 16 + i < 24 by omega]

/-- Expected surplus bit length given `(place, nsym, l0, l1, l2)`. -/
def expectedSurplus (place : Int) (nsym _l0 l1 l2 : Nat) : Nat :=
  match place, nsym with
  | -1, 1 => 0
  | -1, 2 => l1
  | -1, 3 => l1 + l2
  | -2, 2 => 0
  | -2, 3 => l2
  | -3, 3 => 0
  | _, _ => 0

/-- Expected kept bit length given `(place, nsym, l0, l1, l2)`. -/
def expectedKept (place : Int) (nsym l0 l1 l2 : Nat) : Nat :=
  match place, nsym with
  | -1, 1 => l0
  | -1, 2 => l0
  | -1, 3 => l0
  | -2, 2 => l0 + l1
  | -2, 3 => l0 + l1
  | -3, 3 => l0 + l1 + l2
  | _, _ => 0

/-- Total bits of a root entry with `nsym ∈ {1, 2, 3}` symbols. -/
def entryTotalBits (nsym l0 l1 l2 : Nat) : Nat :=
  match nsym with
  | 1 => l0
  | 2 => l0 + l1
  | 3 => l0 + l1 + l2
  | _ => 0

/-- Main `RUNEND` giveback exactness theorem for ALL 6 carrying `(place, nsym)` pairs:
    `runEndGiveback` equals the exact sum of the surplus symbols' lengths,
    so `k_after - giveback = k_before + kept` and `k_before ≤ k_new ≤ k_after ≤ 53`. -/
theorem runEndGiveback_exact (lenOf : BitVec 8 → Nat) (s0 s1 s2 metaB : BitVec 8)
    (place : Int) (nsym kBefore : Nat)
    (hplace : place = -1 ∨ place = -2 ∨ place = -3)
    (hnsym : nsym = 1 ∨ nsym = 2 ∨ nsym = 3)
    (hcarry : 0 ≤ place + (nsym : Int))
    (hk : kBefore + entryTotalBits nsym (lenOf s0) (lenOf s1) (lenOf s2) ≤ 53) :
    let l0 := lenOf s0
    let l1 := lenOf s1
    let l2 := lenOf s2
    let bits := entryTotalBits nsym l0 l1 l2
    let surplus := (place + (nsym : Int)).toNat
    let kAfter := kBefore + bits
    let gb := runEndGiveback lenOf (bswappedRoot s0 s1 s2 metaB) place surplus kAfter
    gb = expectedSurplus place nsym l0 l1 l2 ∧
    gb ≤ bits ∧
    gb ≤ kAfter ∧
    kAfter - gb = kBefore + expectedKept place nsym l0 l1 l2 ∧
    kBefore ≤ kAfter - gb ∧
    kAfter - gb ≤ 53 := by
  have ⟨hshr8_lo, hshr8_hi⟩ := bswappedRoot_shr8 s0 s1 s2 metaB
  have hshr16_lo := bswappedRoot_shr16_lo s0 s1 s2 metaB
  rcases hplace with rfl | rfl | rfl <;> rcases hnsym with rfl | rfl | rfl
  · -- place = -1, nsym = 1, surplus = 0
    simp only [entryTotalBits, expectedSurplus, expectedKept, runEndGiveback] at *
    have hsup : ((-1 : Int) + ((1 : Nat) : Int)).toNat = 0 := by decide
    rw [hsup]
    have hlt64 : (packAcc (↑0) (kBefore + lenOf s0)).toNat < 64 := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    have hlt128 : (packAcc (↑0) (kBefore + lenOf s0)).toNat < 128 := by omega
    simp [hlt64, hlt128]
    omega
  · -- place = -1, nsym = 2, surplus = 1
    simp only [entryTotalBits, expectedSurplus, expectedKept, runEndGiveback] at *
    have hsup : ((-1 : Int) + ((2 : Nat) : Int)).toNat = 1 := by decide
    have hshift : ((-(-1 : Int)).toNat * 8) = 8 := by decide
    rw [hsup, hshift, hshr8_lo]
    have hlt64 : ¬((packAcc (↑1) (kBefore + (lenOf s0 + lenOf s1))).toNat < 64) := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    have hlt128 : (packAcc (↑1) (kBefore + (lenOf s0 + lenOf s1))).toNat < 128 := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    simp [hlt64, hlt128]
    omega
  · -- place = -1, nsym = 3, surplus = 2
    simp only [entryTotalBits, expectedSurplus, expectedKept, runEndGiveback] at *
    have hsup : ((-1 : Int) + ((3 : Nat) : Int)).toNat = 2 := by decide
    have hshift : ((-(-1 : Int)).toNat * 8) = 8 := by decide
    rw [hsup, hshift, hshr8_lo, hshr8_hi]
    have hlt64 : ¬((packAcc (↑2) (kBefore + (lenOf s0 + lenOf s1 + lenOf s2))).toNat < 64) := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    have hlt128 : ¬((packAcc (↑2) (kBefore + (lenOf s0 + lenOf s1 + lenOf s2))).toNat < 128) := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    simp [hlt64, hlt128]
    omega
  · -- place = -2, nsym = 1: cannot carry
    omega
  · -- place = -2, nsym = 2, surplus = 0
    simp only [entryTotalBits, expectedSurplus, expectedKept, runEndGiveback] at *
    have hsup : ((-2 : Int) + ((2 : Nat) : Int)).toNat = 0 := by decide
    rw [hsup]
    have hlt64 : (packAcc (↑0) (kBefore + (lenOf s0 + lenOf s1))).toNat < 64 := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    have hlt128 : (packAcc (↑0) (kBefore + (lenOf s0 + lenOf s1))).toNat < 128 := by omega
    simp [hlt64, hlt128]
    omega
  · -- place = -2, nsym = 3, surplus = 1
    simp only [entryTotalBits, expectedSurplus, expectedKept, runEndGiveback] at *
    have hsup : ((-2 : Int) + ((3 : Nat) : Int)).toNat = 1 := by decide
    have hshift : ((-(-2 : Int)).toNat * 8) = 16 := by decide
    rw [hsup, hshift, hshr16_lo]
    have hlt64 : ¬((packAcc (↑1) (kBefore + (lenOf s0 + lenOf s1 + lenOf s2))).toNat < 64) := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    have hlt128 : (packAcc (↑1) (kBefore + (lenOf s0 + lenOf s1 + lenOf s2))).toNat < 128 := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    simp [hlt64, hlt128]
    omega
  · -- place = -3, nsym = 1: cannot carry
    omega
  · -- place = -3, nsym = 2: cannot carry
    omega
  · -- place = -3, nsym = 3, surplus = 0
    simp only [entryTotalBits, expectedSurplus, expectedKept, runEndGiveback] at *
    have hsup : ((-3 : Int) + ((3 : Nat) : Int)).toNat = 0 := by decide
    rw [hsup]
    have hlt64 : (packAcc (↑0) (kBefore + (lenOf s0 + lenOf s1 + lenOf s2))).toNat < 64 := by unfold packAcc; rw [BitVec.toNat_ofInt]; omega
    have hlt128 : (packAcc (↑0) (kBefore + (lenOf s0 + lenOf s1 + lenOf s2))).toNat < 128 := by omega
    simp [hlt64, hlt128]
    omega

/-- Safety of `ODD` jumping directly to `RUNEND` (`lanes.s:120`, `three.s:124`):
    even with arbitrary stale `eax` in `lanes.s`, `surplus = 0` and `kAfter ≤ 27 < 64`,
    so both `cmovb` fire and giveback is identically `0`! -/
theorem odd_runend_giveback_zero (lenOf : BitVec 8 → Nat) (anyEax : BitVec 32)
    (kAfter : Nat) (hk : kAfter ≤ 27) :
    runEndGiveback lenOf anyEax (-1) 0 kAfter = 0 := by
  unfold runEndGiveback
  have hlt64 : (packAcc 0 kAfter).toNat < 64 :=
    (packAcc_surplus_lt_64 0 kAfter (by omega) (by omega)).mpr rfl
  have hlt128 : (packAcc 0 kAfter).toNat < 128 := by omega
  simp [hlt64, hlt128]

/-- In `RUNEND`, the table length reads `len[al]` and `len[ah]` are always `< 256`,
    regardless of `eax` (even when entered from `ODD`). -/
theorem runend_len_lookup_in_bounds (w : BitVec 32) (shift : Nat) :
    (loByte (w >>> shift)).toNat < 256 ∧ (hiByte (w >>> shift)).toNat < 256 := by
  exact ⟨(loByte (w >>> shift)).isLt, (hiByte (w >>> shift)).isLt⟩

end CfeLanes
