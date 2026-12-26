/-!
# Suffix-table composition, layout bijections, `bare`/`halve`, and exact 2,294-cell bound

Pure core Lean 4 formalization (zero Mathlib, zero `sorry`, zero native/custom axioms) of:
- `tables/src/lib.rs` (`Wide`, `Lean`, `Flip` layouts & `cell`/`literal`/`bare`)
- `tables/src/fast.rs` (`halve`, `strike`, `build`, `L::BARE`, `u16` cell encoding)
- `lanes/src/tree.rs` (`Tree::SUB` capacity bound)
-/

namespace CfeTables.Tables

/-- Helper: bitwise OR of non-overlapping shifted fields equals ordinary `Nat` addition. -/
theorem or_eq_add_of_lt (a b n : Nat) (hb : b < 2 ^ n) :
    (a <<< n) ||| b = a * 2 ^ n + b := by
  induction n generalizing b with
  | zero =>
    have : b = 0 := by omega
    subst this
    simp
  | succ k ih =>
    have hlow : (a <<< (k + 1)) ||| b = 2 * ((a <<< k) ||| (b / 2)) + b % 2 := by
      apply Nat.eq_of_testBit_eq
      intro i
      cases i with
      | zero =>
        simp [Nat.testBit_zero]
      | succ j =>
        have hd : ∀ x : Nat, (2 * x + b % 2).testBit (j + 1) = x.testBit j := by
          intro x
          rw [Nat.testBit_eq_decide_div_mod_eq, Nat.testBit_eq_decide_div_mod_eq, Nat.pow_succ]
          rw [show 2 * x + b % 2 = b % 2 + x * 2 by omega,
              Nat.mul_comm (2 ^ j) 2,
              ← Nat.div_div_eq_div_mul (b % 2 + x * 2) 2 (2 ^ j),
              Nat.add_mul_div_right _ _ (by decide),
              Nat.div_eq_of_lt (by omega : b % 2 < 2), Nat.zero_add]
        rw [hd, Nat.testBit_or, Nat.testBit_or, Nat.testBit_shiftLeft, Nat.testBit_shiftLeft]
        have hbt : b.testBit (j + 1) = (b / 2).testBit j := by
          rw [Nat.testBit_eq_decide_div_mod_eq, Nat.testBit_eq_decide_div_mod_eq,
              Nat.div_div_eq_div_mul, Nat.pow_succ, Nat.mul_comm]
        rw [hbt]
        by_cases hj : k ≤ j <;> simp [hj, show k + 1 ≤ j + 1 ↔ k ≤ j by omega,
          show j + 1 - (k + 1) = j - k by omega]
    rw [hlow, ih (b / 2) (by rw [Nat.pow_succ] at hb; omega), Nat.pow_succ]
    rw [← Nat.mul_assoc]; omega

/-- Helper: extracting a shifted `w`-bit field from `hi * 2^(k+w) + mid * 2^k + lo`. -/
theorem extract_field (hi mid lo k w : Nat) (hlo : lo < 2 ^ k) (hmid : mid < 2 ^ w) :
    ((hi * 2 ^ (k + w) + mid * 2 ^ k + lo) >>> k) &&& (2 ^ w - 1) = mid := by
  have hpk : 0 < 2 ^ k := Nat.pow_pos (by decide)
  have hpw : 2 ^ (k + w) = 2 ^ w * 2 ^ k := by rw [Nat.pow_add, Nat.mul_comm]
  have hdiv : (hi * 2 ^ (k + w) + mid * 2 ^ k + lo) / 2 ^ k = hi * 2 ^ w + mid := by
    rw [hpw, show hi * (2 ^ w * 2 ^ k) + mid * 2 ^ k + lo = lo + (hi * 2 ^ w + mid) * 2 ^ k by
      rw [Nat.add_mul, Nat.mul_assoc]; omega]
    rw [Nat.add_mul_div_right _ _ hpk, Nat.div_eq_of_lt hlo, Nat.zero_add]
  rw [Nat.shiftRight_eq_div_pow, hdiv, Nat.and_two_pow_sub_one_eq_mod,
      Nat.add_comm, Nat.add_mul_mod_self_right, Nat.mod_eq_of_lt hmid]

/-- Helper: masking `(hi * 2^k + lo)` with `((2^w - 1) <<< k)` yields `hi * 2^k`. -/
theorem mask_high_eq (hi lo k w : Nat) (hlo : lo < 2 ^ k) (hhi : hi < 2 ^ w) :
    (hi * 2 ^ k + lo) &&& ((2 ^ w - 1) <<< k) = hi * 2 ^ k := by
  apply Nat.eq_of_testBit_eq
  intro i
  simp only [Nat.testBit_and, Nat.testBit_shiftLeft]
  by_cases h1 : i < k
  · have hm : (hi * 2 ^ k).testBit i = false := by
      rw [← Nat.shiftLeft_eq, Nat.testBit_shiftLeft]; simp [show ¬ (k ≤ i) by omega]
    simp [show ¬ (k ≤ i) by omega, hm]
  · by_cases h2 : i - k < w
    · have hmask : (2 ^ w - 1).testBit (i - k) = true := by
        rw [Nat.testBit_two_pow_sub_one]; exact decide_eq_true h2
      have hsum : (hi * 2 ^ k + lo).testBit i = (hi * 2 ^ k).testBit i := by
        rw [← or_eq_add_of_lt hi lo k hlo, Nat.testBit_or,
            Nat.testBit_lt_two_pow (Nat.lt_of_lt_of_le hlo (Nat.pow_le_pow_right (by decide) (by omega)))]
        simp [Nat.shiftLeft_eq]
      simp [show k ≤ i by omega, hmask, hsum]
    · have hlt : hi * 2 ^ k < 2 ^ i := by
        have h1' : hi * 2 ^ k < 2 ^ w * 2 ^ k := Nat.mul_lt_mul_of_pos_right hhi (Nat.pow_pos (by decide))
        rw [← Nat.pow_add] at h1'
        exact Nat.lt_of_lt_of_le h1' (Nat.pow_le_pow_right (by decide) (by omega))
      have hmask : (2 ^ w - 1).testBit (i - k) = false := by
        rw [Nat.testBit_two_pow_sub_one]; exact decide_eq_false (by omega)
      simp [show k ≤ i by omega, hmask, Nat.testBit_lt_two_pow hlt]

/-- Shipped `Wide` root encoding (`src/huff.rs` lines 19-42, `tables/src/lib.rs` lines 123-156). -/
def encodeWide (cnt s1 s2 s3 bits : Nat) : Nat :=
  cnt * 2 ^ 30 + s3 * 2 ^ 22 + s2 * 2 ^ 14 + s1 * 2 ^ 6 + bits

/-- `Lean` root encoding (`tables/src/lib.rs` lines 169-209). -/
def encodeLean (cnt s1 s2 s3 bits : Nat) : Nat :=
  s3 * 2 ^ 24 + s2 * 2 ^ 16 + s1 * 2 ^ 8 + cnt * 2 ^ 6 + bits

/-- `Flip` root encoding (`tables/src/lib.rs` lines 216-253, `lanes/src/tree.rs` lines 21-23). -/
def encodeFlip (cnt s1 s2 s3 bits : Nat) : Nat :=
  s1 * 2 ^ 24 + s2 * 2 ^ 16 + s3 * 2 ^ 8 + cnt * 2 ^ 6 + bits

/-- `tables/src/bin/check.rs::lean_of`: converts a `Wide` entry to a `Lean` entry. -/
def leanOfWide (w : Nat) : Nat :=
  let n := w >>> 30
  let bits := w &&& 15
  let s1 := (w >>> 6) &&& 255
  let s2 := (w >>> 14) &&& 255
  let s3 := (w >>> 22) &&& 255
  s3 * 2 ^ 24 + s2 * 2 ^ 16 + s1 * 2 ^ 8 + n * 2 ^ 6 + bits

/-- Exact `Wide` `Layout::literal` matching `tables/src/lib.rs` lines 68-71 & 123-147. -/
def wideLit (k s l : Nat) : Nat :=
  let place := match k with | 0 => 0 | 1 => 8 | _ => 16
  let cell := (s <<< 6) ||| l
  ((cell &&& 0xffc0) <<< place) ||| (cell &&& 0x3f) ||| (1 <<< 30)

/-- Exact `Lean` `Layout::literal` matching `tables/src/lib.rs` lines 68-71 & 174-200. -/
def leanLit (k s l : Nat) : Nat :=
  let place := match k with | 0 => 0 | 1 => 8 | _ => 16
  let cell := (s <<< 8) ||| (1 <<< 6) ||| l
  ((cell &&& 0xff00) <<< place) ||| (cell &&& 0xff)

/-- Exact `Flip` `Layout::literal` matching `tables/src/lib.rs` lines 68-71 & 218-242. -/
def flipLit (k s l : Nat) : Nat :=
  let place := match k with | 0 => 16 | 1 => 8 | _ => 0
  let cell := (s <<< 8) ||| (1 <<< 6) ||| l
  ((cell &&& 0xff00) <<< place) ||| (cell &&& 0xff)

theorem wideLit_eq (k s l : Nat) (hs : s < 256) (hl : l ≤ 10) :
    wideLit k s l = 2 ^ 30 + s * 2 ^ (6 + match k with | 0 => 0 | 1 => 8 | _ => 16) + l := by
  have hc : (s <<< 6) ||| l = s * 2 ^ 6 + l := or_eq_add_of_lt s l 6 (by omega)
  have hm : ((s * 2 ^ 6 + l) &&& 0x3f) = l := by
    rw [show 0x3f = 2 ^ 6 - 1 by decide, Nat.and_two_pow_sub_one_eq_mod,
        Nat.add_comm, Nat.add_mul_mod_self_right, Nat.mod_eq_of_lt (by omega)]
  have hh : ((s * 2 ^ 6 + l) &&& 0xffc0) = s * 2 ^ 6 := by
    have := mask_high_eq s l 6 10 (by omega) (by omega : s < 2 ^ 10)
    simpa [show ((2 ^ 10 - 1) <<< 6) = 0xffc0 by decide] using this
  have h1 : ∀ p : Nat, (p = 0 ∨ p = 8 ∨ p = 16) →
      (((s * 2 ^ 6) <<< p) ||| l) ||| (1 <<< 30) = 2 ^ 30 + s * 2 ^ (6 + p) + l := by
    intro p hp
    have hmul : (s * 2 ^ 6) <<< p = s <<< (6 + p) := by
      simp [Nat.shiftLeft_eq, Nat.pow_add, Nat.mul_assoc]
    have hl_lt : l < 2 ^ (6 + p) := by rcases hp with rfl | rfl | rfl <;> omega
    have hinner : ((s * 2 ^ 6) <<< p) ||| l = s * 2 ^ (6 + p) + l := by
      rw [hmul]; exact or_eq_add_of_lt s l (6 + p) hl_lt
    have hall_lt : s * 2 ^ (6 + p) + l < 2 ^ 30 := by rcases hp with rfl | rfl | rfl <;> omega
    rw [hinner, Nat.or_comm, or_eq_add_of_lt 1 (s * 2 ^ (6 + p) + l) 30 hall_lt]
    omega
  simp only [wideLit, hc, hh, hm]
  cases k with
  | zero => exact h1 0 (Or.inl rfl)
  | succ k' =>
    cases k' with
    | zero => exact h1 8 (Or.inr (Or.inl rfl))
    | succ _ => exact h1 16 (Or.inr (Or.inr rfl))

private theorem lean_cell_fields (s l : Nat) (hs : s < 256) (hl : l ≤ 10) :
    (((s <<< 8) ||| (1 <<< 6) ||| l) &&& 0xff00) = s * 2 ^ 8 ∧
    (((s <<< 8) ||| (1 <<< 6) ||| l) &&& 0xff) = 64 + l := by
  have hc1 : (1 <<< 6) ||| l = 64 + l := by
    have := or_eq_add_of_lt 1 l 6 (by omega); simpa using this
  have hc : (s <<< 8) ||| (1 <<< 6) ||| l = s * 2 ^ 8 + (64 + l) := by
    rw [Nat.or_assoc, hc1]; exact or_eq_add_of_lt s (64 + l) 8 (by omega)
  have hm : ((s * 2 ^ 8 + (64 + l)) &&& 0xff) = 64 + l := by
    rw [show 0xff = 2 ^ 8 - 1 by decide, Nat.and_two_pow_sub_one_eq_mod,
        Nat.add_comm, Nat.add_mul_mod_self_right, Nat.mod_eq_of_lt (by omega)]
  have hh : ((s * 2 ^ 8 + (64 + l)) &&& 0xff00) = s * 2 ^ 8 := by
    have := mask_high_eq s (64 + l) 8 8 (by omega) (by omega : s < 2 ^ 8)
    simpa [show ((2 ^ 8 - 1) <<< 8) = 0xff00 by decide] using this
  exact ⟨by rw [hc]; exact hh, by rw [hc]; exact hm⟩

private theorem lean_shift_or (s l p : Nat) (hl : l ≤ 10) :
    ((s * 2 ^ 8) <<< p) ||| (64 + l) = s * 2 ^ (8 + p) + 64 + l := by
  have hmul : (s * 2 ^ 8) <<< p = s <<< (8 + p) := by
    simp [Nat.shiftLeft_eq, Nat.pow_add, Nat.mul_assoc]
  have hlt : 64 + l < 2 ^ (8 + p) :=
    Nat.lt_of_lt_of_le (by omega : 64 + l < 2 ^ 8) (Nat.pow_le_pow_right (by decide) (by omega))
  rw [hmul, or_eq_add_of_lt s (64 + l) (8 + p) hlt]; omega

theorem leanLit_eq (k s l : Nat) (hs : s < 256) (hl : l ≤ 10) :
    leanLit k s l = s * 2 ^ (8 + match k with | 0 => 0 | 1 => 8 | _ => 16) + 64 + l := by
  have ⟨hh, hm⟩ := lean_cell_fields s l hs hl
  unfold leanLit
  dsimp only
  rw [hh, hm]
  exact lean_shift_or s l _ hl

theorem flipLit_eq (k s l : Nat) (hs : s < 256) (hl : l ≤ 10) :
    flipLit k s l = s * 2 ^ (8 + match k with | 0 => 16 | 1 => 8 | _ => 0) + 64 + l := by
  have ⟨hh, hm⟩ := lean_cell_fields s l hs hl
  unfold flipLit
  dsimp only
  rw [hh, hm]
  exact lean_shift_or s l _ hl

/-- Zero-carry additive composition for `Wide` (pure kernel proof). -/
theorem wide_additive_eq (s1 s2 s3 l1 l2 l3 : Nat)
    (hs1 : s1 < 256) (hs2 : s2 < 256) (hs3 : s3 < 256)
    (hl1 : l1 ≤ 10) (hl2 : l2 ≤ 10) (hl3 : l3 ≤ 10) :
    wideLit 0 s1 l1 + wideLit 1 s2 l2 + wideLit 2 s3 l3 =
    encodeWide 3 s1 s2 s3 (l1 + l2 + l3) := by
  rw [wideLit_eq 0 s1 l1 hs1 hl1, wideLit_eq 1 s2 l2 hs2 hl2, wideLit_eq 2 s3 l3 hs3 hl3]
  simp only [encodeWide]
  omega

/-- Zero-carry additive composition for `Lean` (pure kernel proof). -/
theorem lean_additive_eq (s1 s2 s3 l1 l2 l3 : Nat)
    (hs1 : s1 < 256) (hs2 : s2 < 256) (hs3 : s3 < 256)
    (hl1 : l1 ≤ 10) (hl2 : l2 ≤ 10) (hl3 : l3 ≤ 10) :
    leanLit 0 s1 l1 + leanLit 1 s2 l2 + leanLit 2 s3 l3 =
    encodeLean 3 s1 s2 s3 (l1 + l2 + l3) := by
  rw [leanLit_eq 0 s1 l1 hs1 hl1, leanLit_eq 1 s2 l2 hs2 hl2, leanLit_eq 2 s3 l3 hs3 hl3]
  simp only [encodeLean]
  omega

/-- Zero-carry additive composition for `Flip` (pure kernel proof). -/
theorem flip_additive_eq (s1 s2 s3 l1 l2 l3 : Nat)
    (hs1 : s1 < 256) (hs2 : s2 < 256) (hs3 : s3 < 256)
    (hl1 : l1 ≤ 10) (hl2 : l2 ≤ 10) (hl3 : l3 ≤ 10) :
    flipLit 0 s1 l1 + flipLit 1 s2 l2 + flipLit 2 s3 l3 =
    encodeFlip 3 s1 s2 s3 (l1 + l2 + l3) := by
  rw [flipLit_eq 0 s1 l1 hs1 hl1, flipLit_eq 1 s2 l2 hs2 hl2, flipLit_eq 2 s3 l3 hs3 hl3]
  simp only [encodeFlip]
  omega

/-- `leanOfWide` translates `encodeWide` identically to `encodeLean` (pure kernel proof). -/
theorem leanOfWide_exact (cnt s1 s2 s3 bits : Nat)
    (_hcnt : 1 ≤ cnt ∧ cnt ≤ 3)
    (hs1 : s1 < 256) (hs2 : s2 < 256) (hs3 : s3 < 256)
    (hb : bits ≤ 10) :
    leanOfWide (encodeWide cnt s1 s2 s3 bits) = encodeLean cnt s1 s2 s3 bits := by
  have hbits : encodeWide cnt s1 s2 s3 bits &&& 15 = bits := by
    simp only [encodeWide]
    rw [show (15 : Nat) = 2 ^ 4 - 1 by decide, Nat.and_two_pow_sub_one_eq_mod,
        show cnt * 2 ^ 30 + s3 * 2 ^ 22 + s2 * 2 ^ 14 + s1 * 2 ^ 6 + bits =
             bits + (cnt * 2 ^ 26 + s3 * 2 ^ 18 + s2 * 2 ^ 10 + s1 * 2 ^ 2) * 2 ^ 4 by omega,
        Nat.add_mul_mod_self_right, Nat.mod_eq_of_lt (by omega)]
  have hn : encodeWide cnt s1 s2 s3 bits >>> 30 = cnt := by
    simp only [encodeWide, Nat.shiftRight_eq_div_pow]
    rw [show cnt * 2 ^ 30 + s3 * 2 ^ 22 + s2 * 2 ^ 14 + s1 * 2 ^ 6 + bits =
             (s3 * 2 ^ 22 + s2 * 2 ^ 14 + s1 * 2 ^ 6 + bits) + cnt * 2 ^ 30 by omega,
        Nat.add_mul_div_right _ _ (by decide), Nat.div_eq_of_lt (by omega), Nat.zero_add]
  have h1 : (encodeWide cnt s1 s2 s3 bits >>> 6) &&& 255 = s1 := by
    have heq : encodeWide cnt s1 s2 s3 bits =
        (cnt * 2 ^ 16 + s3 * 2 ^ 8 + s2) * 2 ^ (6 + 8) + s1 * 2 ^ 6 + bits := by
      simp only [encodeWide]; omega
    rw [heq]; exact extract_field _ s1 bits 6 8 (by omega) hs1
  have h2 : (encodeWide cnt s1 s2 s3 bits >>> 14) &&& 255 = s2 := by
    have heq : encodeWide cnt s1 s2 s3 bits =
        (cnt * 2 ^ 8 + s3) * 2 ^ (14 + 8) + s2 * 2 ^ 14 + (s1 * 2 ^ 6 + bits) := by
      simp only [encodeWide]; omega
    rw [heq]; exact extract_field _ s2 _ 14 8 (by omega) hs2
  have h3 : (encodeWide cnt s1 s2 s3 bits >>> 22) &&& 255 = s3 := by
    have heq : encodeWide cnt s1 s2 s3 bits =
        cnt * 2 ^ (22 + 8) + s3 * 2 ^ 22 + (s2 * 2 ^ 14 + s1 * 2 ^ 6 + bits) := by
      simp only [encodeWide]; omega
    rw [heq]; exact extract_field _ s3 _ 22 8 (by omega) hs3
  simp only [leanOfWide, encodeLean, hn, hbits, h1, h2, h3]

/-- `fast.rs::build` (lines 633-642) `L::BARE` SIMD bitmask on a 16-bit cell:
    `x & (((x << 9) >>s 15) | 0xff00)`. -/
def flipBareMask (x : BitVec 16) : BitVec 16 :=
  let s := (x <<< 9).sshiftRight 15
  x &&& (s ||| 0xff00#16)

/-- `L::BARE` leaves every literal `Flip` cell (`s < 256`, `l ∈ 1..=20`) unchanged! -/
theorem flipBare_literal_id (s l : Nat) (_hs : s < 256) (hl : 1 ≤ l ∧ l ≤ 20) :
    let x := BitVec.ofNat 16 (s * 256 + 64 + l)
    flipBareMask x = x := by
  intro x
  have hbit6 : x.getLsbD 6 = true := by
    simp only [x, BitVec.getLsbD_ofNat, show (6 : Nat) < 16 by decide, decide_true, Bool.true_and]
    rw [show s * 256 + 64 + l = (s * 4 + 1) * 64 + l by omega, Nat.testBit_eq_decide_div_mod_eq,
        Nat.add_comm, show 2 ^ 6 = 64 by decide, Nat.add_mul_div_right _ _ (by decide),
        Nat.div_eq_of_lt (by omega : l < 64), Nat.zero_add]
    exact decide_eq_true (by omega)
  have hall : ∀ k : Fin 16, (0xffff#16 : BitVec 16).getLsbD k.val = true := by decide
  have hmsb : (x <<< 9).msb = true := by
    simp [BitVec.msb_eq_getLsbD_last, hbit6]
  have hs_all : (x <<< 9).sshiftRight 15 = 0xffff#16 := by
    apply BitVec.eq_of_getLsbD_eq
    intro i hi
    rw [BitVec.getLsbD_sshiftRight, hall ⟨i, hi⟩]
    simp only [show ¬ (16 ≤ i) by omega, decide_false, Bool.not_false, Bool.true_and]
    by_cases h0 : i = 0
    · subst h0; simp [hbit6]
    · simp [show ¬ (15 + i < 16) by omega, hmsb]
  simp only [flipBareMask, hs_all]
  apply BitVec.eq_of_getLsbD_eq
  intro i hi
  simp only [BitVec.getLsbD_and, BitVec.getLsbD_or, hall ⟨i, hi⟩, Bool.true_or, Bool.and_true]

/-- `L::BARE` clears byte 0 of `Flip::special(true, l)` (end symbol) to `0`. -/
theorem flipBare_special_end (l : Nat) (hl : 1 ≤ l ∧ l ≤ 20) :
    flipBareMask (BitVec.ofNat 16 l) = 0#16 := by
  have h1 : ∀ k : Fin 21, 1 ≤ k.val → flipBareMask (BitVec.ofNat 16 k.val) = 0#16 := by decide
  exact h1 ⟨l, by omega⟩ hl.1

/-- `L::BARE` clears byte 0 of `Flip::special(false, l)` (symbol 256) while keeping `l` in byte 1. -/
theorem flipBare_special_256 (l : Nat) (hl : 1 ≤ l ∧ l ≤ 20) :
    flipBareMask (BitVec.ofNat 16 (l * 256 + l)) = BitVec.ofNat 16 (l * 256) := by
  have h1 : ∀ k : Fin 21, 1 ≤ k.val →
      flipBareMask (BitVec.ofNat 16 (k.val * 256 + k.val)) = BitVec.ofNat 16 (k.val * 256) := by
    decide
  exact h1 ⟨l, by omega⟩ hl.1

/-- `L::BARE` preserves `NO_CELL = 0`. -/
theorem flipBare_no_cell : flipBareMask 0#16 = 0#16 := by decide

/-- `u16` cell encoding bounds:
    - `Wide::cell(s, l) = s * 64 + l` fits without wrapping for ALL `s ≤ 257, l ≤ 20`.
    - `Lean/Flip::cell(s, l) = s * 256 + 64 + l` fits for `s ≤ 255, l ≤ 20`, and
      STRICTLY WRAPS `u16` for `s ∈ {256, 257}` — proving that `MARKED` overwriting
      `end.place` and `odd[1].place` in `fast.rs` lines 461-467 is mandatory for soundness! -/
theorem wide_cell_no_wrap (s l : Nat) (hs : s ≤ 257) (hl : l ≤ 20) :
    s * 64 + l < 65536 := by omega

theorem lean_cell_no_wrap_lit (s l : Nat) (hs : s ≤ 255) (hl : l ≤ 20) :
    s * 256 + 64 + l < 65536 := by omega

theorem lean_cell_wraps_special (s l : Nat) (hs : 256 ≤ s ∧ s ≤ 257) (hl : 1 ≤ l ∧ l ≤ 20) :
    s * 256 + 64 + l ≥ 65536 := by omega

/-- `halve` step (`fast.rs` lines 270-278, 294-301):
    Given `one` and `two` entries for a pattern of `j+1` bits and target width `most = j`,
    drop entries whose low 5 bits (`len`) exceed `most`. -/
def halveOne (x most : Nat) : Nat := if (x &&& 31) > most then 0 else x
def halveTwo (x y most : Nat) : Nat := if (y &&& 31) > most then x else y

/-- Struck-zero preservation: when `strike` zeroes an entry `y = 0` in `two` (for `end` or `256`),
    `halveTwo` NEVER leaks the non-zero `alone` entry `x` into `two`, because `0 > most` is false! -/
theorem halve_preserves_struck_zero (x most : Nat) :
    halveTwo x 0 most = 0 := by
  simp [halveTwo]

/-- Exact `halve` soundness. -/
theorem halve_exact_two (x y j : Nat) (_hmono : (x &&& 31) ≤ (y &&& 31)) :
    halveTwo (halveOne x j) y j =
      if (y &&& 31) ≤ j then y
      else if (x &&& 31) ≤ j then x
      else 0 := by
  by_cases hy : (y &&& 31) ≤ j
  · have hny : ¬ ((y &&& 31) > j) := by omega
    simp [halveTwo, hny, hy]
  · have hgy : (y &&& 31) > j := by omega
    by_cases hx : (x &&& 31) ≤ j
    · have hnx : ¬ ((x &&& 31) > j) := by omega
      simp [halveTwo, halveOne, hgy, hnx, hy, hx]
    · have hgx : (x &&& 31) > j := by omega
      simp [halveTwo, halveOne, hgy, hgx, hy, hx]

/-- Exact second-level cell bound (telescoping potential proof)! -/
def rootCost (dPrev dExit : Nat) : Nat := 2 ^ dPrev + (dExit - dPrev)
def rootGain (dExit : Nat) : Nat := 2 ^ dExit
def psi (d : Nat) : Nat := 2 ^ d - d

theorem le_two_pow (d : Nat) : d ≤ 2 ^ d := by
  induction d with
  | zero => decide
  | succ k ih =>
    have hpos : 1 ≤ 2 ^ k := Nat.pow_pos (by decide)
    rw [Nat.pow_succ]
    omega

theorem root_potential_step (dPrev dExit : Nat) (hle : dPrev ≤ dExit) :
    rootGain dExit + psi dPrev = rootCost dPrev dExit + psi dExit := by
  have h1 := le_two_pow dPrev
  have h2 := le_two_pow dExit
  simp only [rootGain, rootCost, psi]
  omega

def chainGain : List (Nat × Nat) → Nat
  | [] => 0
  | (_, de) :: rest => rootGain de + chainGain rest

def chainCost : List (Nat × Nat) → Nat
  | [] => 0
  | (dp, de) :: rest => rootCost dp de + chainCost rest

inductive ValidChain : Nat → Nat → List (Nat × Nat) → Prop where
  | nil (d : Nat) : ValidChain d d []
  | cons {dStart dEnd dNext : Nat} {rest : List (Nat × Nat)}
      (hle : dStart ≤ dNext)
      (hrest : ValidChain dNext dEnd rest) :
      ValidChain dStart dEnd ((dStart, dNext) :: rest)

theorem validChain_telescope {dStart dEnd : Nat} {xs : List (Nat × Nat)}
    (hv : ValidChain dStart dEnd xs) :
    chainGain xs + psi dStart = chainCost xs + psi dEnd := by
  induction hv with
  | nil d => simp [chainGain, chainCost]
  | cons hle _ ih =>
    have hstep := root_potential_step _ _ hle
    simp only [chainGain, chainCost]
    omega

theorem psi_bounds (d : Nat) (hd : 1 ≤ d ∧ d ≤ 10) :
    1 ≤ psi d ∧ psi d ≤ 1014 := by
  match d, hd with
  | 1, _ => decide | 2, _ => decide | 3, _ => decide | 4, _ => decide | 5, _ => decide
  | 6, _ => decide | 7, _ => decide | 8, _ => decide | 9, _ => decide | 10, _ => decide

/-- Main exact upper bound theorem: `totalCells ≤ totalCodes + 2036`. -/
theorem total_cells_le_alpha_plus_2036
    {dStart dEnd : Nat} {xs : List (Nat × Nat)}
    (hv : ValidChain dStart dEnd xs)
    (hs : 1 ≤ dStart ∧ dStart ≤ 10)
    (he : 1 ≤ dEnd ∧ dEnd ≤ 10)
    (hasPartial : Bool) (dLast : Nat) (hl : 1 ≤ dLast ∧ dLast ≤ 10) :
    chainGain xs + (if hasPartial then rootGain dLast else 0) ≤
    chainCost xs + (if hasPartial then 1 else 0) + 2036 := by
  have htel := validChain_telescope hv
  have hps := (psi_bounds dStart hs).1
  have hpe := (psi_bounds dEnd he).2
  have hfg : chainGain xs ≤ chainCost xs + 1013 := by omega
  cases hasPartial with
  | false =>
    simp; omega
  | true =>
    have hpg : rootGain dLast ≤ 1024 := by
      simp only [rootGain]
      have : 2 ^ dLast ≤ 2 ^ 10 := Nat.pow_le_pow_right (by decide) hl.2
      omega
    simp; omega

theorem alpha_258_max_cells_le_2294
    {dStart dEnd : Nat} {xs : List (Nat × Nat)}
    (hv : ValidChain dStart dEnd xs)
    (hs : 1 ≤ dStart ∧ dStart ≤ 10)
    (he : 1 ≤ dEnd ∧ dEnd ≤ 10)
    (hasPartial : Bool) (dLast : Nat) (hl : 1 ≤ dLast ∧ dLast ≤ 10)
    (halpha : chainCost xs + (if hasPartial then 1 else 0) ≤ 258) :
    chainGain xs + (if hasPartial then rootGain dLast else 0) ≤ 2294 := by
  have h := total_cells_le_alpha_plus_2036 hv hs he hasPartial dLast hl
  omega

/-- Concrete witness achieving EXACTLY 2,294 cells at `alpha = 258`, proving sharpness! -/
def sharpWitness : List (Nat × Nat) :=
  [(1, 1), (1, 2), (2, 4), (4, 5), (5, 6), (6, 7), (7, 10)]

theorem sharpWitness_exact :
    ValidChain 1 10 sharpWitness ∧
    chainCost sharpWitness + 1 = 258 ∧
    chainGain sharpWitness + rootGain 10 = 2294 := by
  refine ⟨?_, by decide, by decide⟩
  repeat (first | apply ValidChain.cons (by decide) | apply ValidChain.nil)

end CfeTables.Tables
