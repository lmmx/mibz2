/-!
# Separator-Parse Inverse BWT (SPI): Executable Reference Semantics & Checked Laws

Pure Lean 4 (v4.37.1, zero Mathlib, zero `sorry`, zero `axiom`) specification and proofs
for separator-parse inverse BWT (`psiX`, `lfX`) over arbitrary byte columns `L : List UInt8`,
primary index `p : Nat`, and arbitrary separator predicate `isSep : UInt8 -> Bool`.

Conventions match `src/open.rs`, `research/uc-intermediate/tools/blocks.py`, and `LeanBwt.BWT`:
- `F = sorted(L)` (via byte counts `countLt` / `countEq`).
- `lf L i = countLt L L[i] + rankBefore L i L[i]`.
- `psi L j = selectEq L (fAt L j) (j - countLt L (fAt L j))` (`lf L (psi L j) = j`).
- `X = {x < n | x = p ∨ isSep L[x]}`.
- `x_0 = p`, `x_{t+1} = psi L x_t`, `T[t] = fAt L x_t`, `L[i] = T[(sa[i] - 1) mod n]`.
-/

namespace SpiSpec

/-! ## Section 1: Counting, `lf`, `fAt`, `psi`, and Bijection Laws -/

def countLt (L : List UInt8) (b : UInt8) : Nat :=
  match L with
  | [] => 0
  | x :: xs => (if x.toNat < b.toNat then 1 else 0) + countLt xs b

def countEq (L : List UInt8) (b : UInt8) : Nat :=
  match L with
  | [] => 0
  | x :: xs => (if x == b then 1 else 0) + countEq xs b

def rankBefore (L : List UInt8) (i : Nat) (b : UInt8) : Nat :=
  match L, i with
  | [], _ => 0
  | _, 0 => 0
  | x :: xs, k + 1 => (if x == b then 1 else 0) + rankBefore xs k b

def selectEqAux (L : List UInt8) (b : UInt8) (k : Nat) (offset : Nat) : Nat :=
  match L with
  | [] => offset
  | x :: xs =>
    if x == b then
      if k == 0 then offset else selectEqAux xs b (k - 1) (offset + 1)
    else
      selectEqAux xs b k (offset + 1)

def selectEq (L : List UInt8) (b : UInt8) (k : Nat) : Nat :=
  selectEqAux L b k 0

theorem countLt_eq_zero_of_le (L : List UInt8) (b : UInt8)
    (h : ∀ x ∈ L, b.toNat ≤ x.toNat) : countLt L b = 0 := by
  induction L with
  | nil => rfl
  | cons x xs ih =>
    have hx := h x List.mem_cons_self
    have hxs := ih (fun y hy => h y (List.mem_cons_of_mem x hy))
    simp only [countLt, hxs, Nat.add_zero]
    split <;> omega

theorem countLt_add_countEq_le (L : List UInt8) (b : UInt8) :
    countLt L b + countEq L b ≤ L.length := by
  induction L with
  | nil => simp [countLt, countEq]
  | cons x xs ih =>
    simp only [countLt, countEq, List.length_cons]
    by_cases hlt : x.toNat < b.toNat
    · have hne : (x == b) = false := by
        cases h : (x == b)
        · rfl
        · have : x = b := eq_of_beq h; subst this; omega
      simp only [hlt, ↓reduceIte, hne, Bool.false_eq_true]; omega
    · simp only [hlt, ↓reduceIte]
      by_cases heq : (x == b) = true
      · simp only [heq, ↓reduceIte]; omega
      · have hne : (x == b) = false := by cases h : (x == b) <;> simp_all
        simp only [hne, Bool.false_eq_true, ↓reduceIte]; omega

theorem countLt_add_countEq_le_countLt_of_lt (L : List UInt8) {a b : UInt8}
    (h : a.toNat < b.toNat) :
    countLt L a + countEq L a ≤ countLt L b := by
  induction L with
  | nil => simp [countLt, countEq]
  | cons x xs ih =>
    simp only [countLt, countEq]
    by_cases hxlt : x.toNat < a.toNat
    · have hxltb : x.toNat < b.toNat := Nat.lt_trans hxlt h
      have hne : (x == a) = false := by
        cases hx : (x == a)
        · rfl
        · have : x = a := eq_of_beq hx; subst this; omega
      simp only [hxlt, hxltb, hne, Bool.false_eq_true, ↓reduceIte]; omega
    · by_cases hxeq : (x == a) = true
      · have hxa : x = a := eq_of_beq hxeq
        subst hxa
        simp only [hxlt, hxeq, h, ↓reduceIte]; omega
      · have hxeq_f : (x == a) = false := by cases hx : (x == a) <;> simp_all
        simp only [hxlt, hxeq_f, Bool.false_eq_true, ↓reduceIte]
        by_cases hxltb : x.toNat < b.toNat
        · simp only [hxltb, ↓reduceIte]; omega
        · simp only [hxltb, ↓reduceIte]; omega

theorem rankBefore_lt_countEq (L : List UInt8) (i : Nat) (b : UInt8)
    (hi : i < L.length) (hb : L[i] = b) :
    rankBefore L i b < countEq L b := by
  induction L generalizing i with
  | nil => simp at hi
  | cons x xs ih =>
    cases i with
    | zero =>
      simp only [List.getElem_cons_zero] at hb
      subst hb
      simp only [rankBefore, countEq, beq_self_eq_true, ↓reduceIte]; omega
    | succ k =>
      simp only [List.length_cons] at hi
      simp only [List.getElem_cons_succ] at hb
      have hih := ih k (by omega) hb
      simp only [rankBefore, countEq]
      split <;> omega

theorem rankBefore_strict_mono (L : List UInt8) {i j : Nat} {b : UInt8}
    (hij : i < j) (hj : j < L.length) (hi_b : L[i] = b) :
    rankBefore L i b < rankBefore L j b := by
  induction L generalizing i j with
  | nil => simp at hj
  | cons x xs ih =>
    cases i with
    | zero =>
      cases j with
      | zero => omega
      | succ j' =>
        simp only [List.getElem_cons_zero] at hi_b
        subst hi_b
        simp only [rankBefore, beq_self_eq_true, ↓reduceIte]; omega
    | succ i' =>
      cases j with
      | zero => omega
      | succ j' =>
        simp only [List.length_cons] at hj
        simp only [List.getElem_cons_succ] at hi_b
        have hih := ih (by omega : i' < j') (by omega : j' < xs.length) hi_b
        simp only [rankBefore]
        split <;> omega

theorem selectEqAux_spec (L : List UInt8) (b : UInt8) (k offset : Nat) (hk : k < countEq L b) :
    ∃ r, ∃ hr : r < L.length,
      selectEqAux L b k offset = offset + r ∧
      L[r]'hr = b ∧
      rankBefore L r b = k := by
  induction L generalizing k offset with
  | nil => simp [countEq] at hk
  | cons x xs ih =>
    simp only [countEq] at hk
    unfold selectEqAux
    by_cases hxb : (x == b) = true
    · simp only [hxb, ↓reduceIte] at hk ⊢
      have hxeqb : x = b := eq_of_beq hxb
      by_cases hk0 : k = 0
      · subst hk0
        exact ⟨0, Nat.zero_lt_succ _, by simp, by simp [hxeqb], by simp [rankBefore]⟩
      · have hk0b : (k == 0) = false := by cases h : (k == 0) <;> simp_all
        simp only [hk0b, Bool.false_eq_true, ↓reduceIte]
        obtain ⟨r, hr_lt, hsel, hLr, hrank⟩ := ih (k - 1) (offset + 1) (by omega)
        refine ⟨r + 1, by simp; omega, ?_, by simp [hLr], ?_⟩
        · rw [hsel]; omega
        · simp only [rankBefore, hxb, ↓reduceIte, hrank]; omega
    · have hxb_f : (x == b) = false := by cases h : (x == b) <;> simp_all
      simp only [hxb_f, Bool.false_eq_true, ↓reduceIte] at hk ⊢
      obtain ⟨r, hr_lt, hsel, hLr, hrank⟩ := ih k (offset + 1) (by omega)
      refine ⟨r + 1, by simp; omega, ?_, by simp [hLr], ?_⟩
      · rw [hsel]; omega
      · simp only [rankBefore, hxb_f, Bool.false_eq_true, ↓reduceIte, hrank]; omega

theorem selectEq_spec (L : List UInt8) (b : UInt8) (k : Nat) (hk : k < countEq L b) :
    ∃ hlt : selectEq L b k < L.length,
      L[selectEq L b k]'hlt = b ∧
      rankBefore L (selectEq L b k) b = k := by
  obtain ⟨r, hr, hsel, hLr, hrank⟩ := selectEqAux_spec L b k 0 hk
  have heq : selectEq L b k = r := by unfold selectEq; rw [hsel]; omega
  refine ⟨by rw [heq]; exact hr, ?_, ?_⟩
  · simp only [heq]; exact hLr
  · rw [heq]; exact hrank

theorem selectEq_rankBefore (L : List UInt8) (i : Nat) (hi : i < L.length) :
    selectEq L L[i] (rankBefore L i L[i]) = i := by
  have hk := rankBefore_lt_countEq L i L[i] hi rfl
  obtain ⟨hs_lt, hs_b, hs_rank⟩ := selectEq_spec L L[i] (rankBefore L i L[i]) hk
  by_cases h1 : selectEq L L[i] (rankBefore L i L[i]) < i
  · have := rankBefore_strict_mono L h1 hi hs_b; omega
  · by_cases h2 : i < selectEq L L[i] (rankBefore L i L[i])
    · have := rankBefore_strict_mono L h2 hs_lt rfl; omega
    · omega

/-- Total LF-mapping (returns 0 if `i ≥ L.length`). -/
def lf (L : List UInt8) (i : Nat) : Nat :=
  match L[i]? with
  | some b => countLt L b + rankBefore L i b
  | none => 0

theorem lf_eq (L : List UInt8) (i : Nat) (hi : i < L.length) :
    lf L i = countLt L L[i] + rankBefore L i L[i] := by
  simp [lf, List.getElem?_eq_getElem hi]

theorem lf_lt (L : List UInt8) (i : Nat) (hi : i < L.length) :
    lf L i < L.length := by
  rw [lf_eq L i hi]
  have h1 := rankBefore_lt_countEq L i L[i] hi rfl
  have h2 := countLt_add_countEq_le L L[i]
  omega

theorem lf_strict_mono_same_byte (L : List UInt8) {i j : Nat}
    (hij : i < j) (hj : j < L.length) (heq : L[i]'(Nat.lt_trans hij hj) = L[j]) :
    lf L i < lf L j := by
  have hi : i < L.length := Nat.lt_trans hij hj
  rw [lf_eq L i hi, lf_eq L j hj, heq]
  have := rankBefore_strict_mono L hij hj heq
  omega

theorem lf_lt_of_byte_lt (L : List UInt8) {i j : Nat}
    (hi : i < L.length) (hj : j < L.length) (hlt : L[i].toNat < L[j].toNat) :
    lf L i < lf L j := by
  rw [lf_eq L i hi, lf_eq L j hj]
  have h1 := rankBefore_lt_countEq L i L[i] hi rfl
  have h2 := countLt_add_countEq_le_countLt_of_lt L hlt
  omega

theorem lf_injective (L : List UInt8) {i j : Nat}
    (hi : i < L.length) (hj : j < L.length) (heq : lf L i = lf L j) : i = j := by
  by_cases hlt : L[i].toNat < L[j].toNat
  · have := lf_lt_of_byte_lt L hi hj hlt; omega
  · by_cases hgt : L[j].toNat < L[i].toNat
    · have := lf_lt_of_byte_lt L hj hi hgt; omega
    · have hbyte : L[i] = L[j] := UInt8.toNat_inj.mp (by omega)
      by_cases hij : i < j
      · have := lf_strict_mono_same_byte L hij hj hbyte; omega
      · by_cases hji : j < i
        · have := lf_strict_mono_same_byte L hji hi hbyte.symm; omega
        · omega

/-- Find the byte `b` in `F = sorted(L)` at row `j`, scanning `0..255`. -/
def fAtAux (L : List UInt8) (j : Nat) (cand : Nat) : UInt8 :=
  let b := UInt8.ofNat cand
  if j < countLt L b + countEq L b then b
  else if cand < 255 then fAtAux L j (cand + 1)
  else 255
termination_by 255 - cand

def fAt (L : List UInt8) (j : Nat) : UInt8 :=
  fAtAux L j 0

private theorem uint8_ofNat_toNat (c : Nat) (hc : c < 256) : (UInt8.ofNat c).toNat = c := by
  simp [Nat.mod_eq_of_lt hc]

theorem countLt_succ (L : List UInt8) (c : Nat) (hc : c < 255) :
    countLt L (UInt8.ofNat c) + countEq L (UInt8.ofNat c) = countLt L (UInt8.ofNat (c + 1)) := by
  induction L with
  | nil => simp [countLt, countEq]
  | cons x xs ih =>
    simp only [countLt, countEq]
    have hc1 : (UInt8.ofNat c).toNat = c := uint8_ofNat_toNat c (by omega)
    have hc2 : (UInt8.ofNat (c + 1)).toNat = c + 1 := uint8_ofNat_toNat (c + 1) (by omega)
    have heq_iff : (x == UInt8.ofNat c) = true ↔ x.toNat = c := by
      constructor
      · intro h; have := eq_of_beq h; subst this; exact hc1
      · intro h; apply beq_iff_eq.mpr; exact UInt8.toNat_inj.mp (by rw [h, hc1])
    by_cases hxlt : x.toNat < c
    · have hne : (x == UInt8.ofNat c) = false := by
        cases h : (x == UInt8.ofNat c)
        · rfl
        · have := heq_iff.mp h; omega
      have hxlt1 : x.toNat < c + 1 := by omega
      simp only [hc1, hc2, hxlt, hxlt1, hne, Bool.false_eq_true, ↓reduceIte]; omega
    · by_cases hxeq : x.toNat = c
      · have htrue : (x == UInt8.ofNat c) = true := heq_iff.mpr hxeq
        have hxlt1 : x.toNat < c + 1 := by omega
        simp only [hc1, hc2, hxlt, hxlt1, htrue, ↓reduceIte]; omega
      · have hne : (x == UInt8.ofNat c) = false := by
          cases h : (x == UInt8.ofNat c)
          · rfl
          · have := heq_iff.mp h; omega
        have hnlt1 : ¬(x.toNat < c + 1) := by omega
        simp only [hc1, hc2, hxlt, hnlt1, hne, Bool.false_eq_true, ↓reduceIte]; omega

theorem countLt_255_add_countEq (L : List UInt8) :
    countLt L 255 + countEq L 255 = L.length := by
  induction L with
  | nil => simp [countLt, countEq]
  | cons x xs ih =>
    simp only [countLt, countEq, List.length_cons]
    have hxlt256 : x.toNat < 256 := x.toNat_lt
    have h255 : (255 : UInt8).toNat = 255 := by decide
    by_cases hx : x.toNat < 255
    · have hne : (x == (255 : UInt8)) = false := by
        cases h : (x == (255 : UInt8))
        · rfl
        · have := eq_of_beq h; subst this; rw [h255] at hx; omega
      simp only [h255, hx, hne, Bool.false_eq_true, ↓reduceIte]; omega
    · have hxeq : x = 255 := UInt8.toNat_inj.mp (by rw [h255]; omega)
      subst hxeq
      simp only [h255, show ¬(255 < 255) by omega, beq_self_eq_true, ↓reduceIte]; omega

theorem fAtAux_spec (L : List UInt8) (j cand : Nat)
    (hcand : cand ≤ 255) (hlo : countLt L (UInt8.ofNat cand) ≤ j) (hhi : j < L.length) :
    countLt L (fAtAux L j cand) ≤ j ∧
      j < countLt L (fAtAux L j cand) + countEq L (fAtAux L j cand) := by
  rw [fAtAux]
  dsimp only
  split
  · exact ⟨hlo, by assumption⟩
  · rename_i hge
    by_cases hc : cand < 255
    · simp only [hc, ↓reduceIte]
      have hnext : countLt L (UInt8.ofNat (cand + 1)) ≤ j := by
        rw [← countLt_succ L cand hc]; omega
      exact fAtAux_spec L j (cand + 1) (by omega) hnext hhi
    · simp only [hc, ↓reduceIte]
      have h255 : cand = 255 := by omega
      subst h255
      have hsum := countLt_255_add_countEq L
      have heq255 : UInt8.ofNat 255 = (255 : UInt8) := rfl
      rw [heq255] at hge
      omega
termination_by 255 - cand

theorem fAt_spec (L : List UInt8) (j : Nat) (hj : j < L.length) :
    countLt L (fAt L j) ≤ j ∧ j < countLt L (fAt L j) + countEq L (fAt L j) := by
  apply fAtAux_spec L j 0 (by omega) _ hj
  rw [countLt_eq_zero_of_le]
  · omega
  · intro x _; rw [uint8_ofNat_toNat 0 (by omega)]; omega

theorem fAt_unique (L : List UInt8) (j : Nat) (b : UInt8)
    (hlo : countLt L b ≤ j) (hhi : j < countLt L b + countEq L b) (hj : j < L.length) :
    fAt L j = b := by
  obtain ⟨hflo, hfhi⟩ := fAt_spec L j hj
  by_cases h1 : (fAt L j).toNat < b.toNat
  · have := countLt_add_countEq_le_countLt_of_lt L h1; omega
  · by_cases h2 : b.toNat < (fAt L j).toNat
    · have := countLt_add_countEq_le_countLt_of_lt L h2; omega
    · exact UInt8.toNat_inj.mp (by omega)

theorem fAt_lf (L : List UInt8) (i : Nat) (hi : i < L.length) :
    fAt L (lf L i) = L[i] := by
  apply fAt_unique L (lf L i) L[i]
  · rw [lf_eq L i hi]; omega
  · rw [lf_eq L i hi]; have := rankBefore_lt_countEq L i L[i] hi rfl; omega
  · exact lf_lt L i hi

theorem fAt_mono (L : List UInt8) {j₁ j₂ : Nat} (h12 : j₁ ≤ j₂) (h2 : j₂ < L.length) :
    (fAt L j₁).toNat ≤ (fAt L j₂).toNat := by
  obtain ⟨h1lo, h1hi⟩ := fAt_spec L j₁ (Nat.lt_of_le_of_lt h12 h2)
  obtain ⟨h2lo, h2hi⟩ := fAt_spec L j₂ h2
  by_cases hgt : (fAt L j₂).toNat < (fAt L j₁).toNat
  · have := countLt_add_countEq_le_countLt_of_lt L hgt; omega
  · omega

/-- Exact inverse `psi = lf⁻¹` on `[0, L.length)`. -/
def psi (L : List UInt8) (j : Nat) : Nat :=
  let b := fAt L j
  selectEq L b (j - countLt L b)

theorem psi_lt (L : List UInt8) (j : Nat) (hj : j < L.length) :
    psi L j < L.length := by
  obtain ⟨hlo, hhi⟩ := fAt_spec L j hj
  exact (selectEq_spec L (fAt L j) (j - countLt L (fAt L j)) (by omega)).1

theorem lf_psi (L : List UInt8) (j : Nat) (hj : j < L.length) :
    lf L (psi L j) = j := by
  obtain ⟨hlo, hhi⟩ := fAt_spec L j hj
  obtain ⟨hslt, hsb, hsrank⟩ := selectEq_spec L (fAt L j) (j - countLt L (fAt L j)) (by omega)
  unfold psi
  dsimp only
  rw [lf_eq L _ hslt, hsb, hsrank]
  omega

theorem psi_lf (L : List UInt8) (i : Nat) (hi : i < L.length) :
    psi L (lf L i) = i := by
  unfold psi
  dsimp only
  rw [fAt_lf L i hi, lf_eq L i hi]
  have hsub : countLt L L[i] + rankBefore L i L[i] - countLt L L[i] = rankBefore L i L[i] := by omega
  rw [hsub]
  exact selectEq_rankBefore L i hi

theorem psi_injective (L : List UInt8) {j₁ j₂ : Nat}
    (h1 : j₁ < L.length) (h2 : j₂ < L.length) (heq : psi L j₁ = psi L j₂) : j₁ = j₂ := by
  have := congrArg (lf L) heq
  rwa [lf_psi L j₁ h1, lf_psi L j₂ h2] at this

theorem psi_strict_mono_same_F (L : List UInt8) {j₁ j₂ : Nat}
    (h12 : j₁ < j₂) (h2 : j₂ < L.length) (hF : fAt L j₁ = fAt L j₂) :
    psi L j₁ < psi L j₂ := by
  have h1 : j₁ < L.length := Nat.lt_trans h12 h2
  have hl1 := lf_psi L j₁ h1
  have hl2 := lf_psi L j₂ h2
  have hp1 := psi_lt L j₁ h1
  have hp2 := psi_lt L j₂ h2
  have hb1 : L[psi L j₁]'hp1 = fAt L j₁ := by
    rw [← fAt_lf L (psi L j₁) hp1, hl1]
  have hb2 : L[psi L j₂]'hp2 = fAt L j₂ := by
    rw [← fAt_lf L (psi L j₂) hp2, hl2]
  by_cases hlt : psi L j₂ < psi L j₁
  · have := lf_strict_mono_same_byte L hlt hp1 (by rw [hb2, hb1, hF]); omega
  · by_cases heq : psi L j₁ = psi L j₂
    · have : j₁ = j₂ := by rw [← hl1, ← hl2, heq]
      omega
    · omega

/-! ## Section 2: Generic First-Return Map `psiX`, `lfX`, Spelling & Tower Laws -/

def inX (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) (x : Nat) : Bool :=
  (x == p) || match L[x]? with
    | some b => isSep b
    | none => false

def xRows (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) : List Nat :=
  (List.range L.length).filter (fun x => inX L p isSep x)

theorem mem_xRows_iff (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) (x : Nat) :
    x ∈ xRows L p isSep ↔ x < L.length ∧ inX L p isSep x = true := by
  simp [xRows, List.mem_filter, List.mem_range]

theorem p_mem_xRows (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) (hp : p < L.length) :
    p ∈ xRows L p isSep := by
  rw [mem_xRows_iff]
  exact ⟨hp, by simp [inX]⟩

def iter (f : Nat → Nat) : Nat → Nat → Nat
  | 0, x => x
  | k + 1, x => iter f k (f x)

theorem iter_succ_right (f : Nat → Nat) (k x : Nat) :
    iter f (k + 1) x = f (iter f k x) := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih => exact ih (f x)

theorem iter_add (f : Nat → Nat) (a b x : Nat) :
    iter f (a + b) x = iter f b (iter f a x) := by
  induction a generalizing x with
  | zero => simp [iter]
  | succ a ih => simp only [Nat.succ_add, iter]; exact ih (f x)

theorem iter_psi_lt (L : List UInt8) (k x : Nat) (hx : x < L.length) :
    iter (psi L) k x < L.length := by
  induction k generalizing x with
  | zero => exact hx
  | succ k ih => exact ih (psi L x) (psi_lt L x hx)

theorem iter_lf_lt (L : List UInt8) (k x : Nat) (hx : x < L.length) :
    iter (lf L) k x < L.length := by
  induction k generalizing x with
  | zero => exact hx
  | succ k ih => exact ih (lf L x) (lf_lt L x hx)

theorem iter_lf_iter_psi (L : List UInt8) (k x : Nat) (hx : x < L.length) :
    iter (lf L) k (iter (psi L) k x) = x := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    have hstep : iter (lf L) (k + 1) (iter (psi L) (k + 1) x) =
        iter (lf L) k (lf L (psi L (iter (psi L) k x))) := by
      rw [iter_succ_right (psi L) k x, iter]
    rw [hstep, lf_psi L _ (iter_psi_lt L k x hx)]
    exact ih x hx

theorem iter_psi_iter_lf (L : List UInt8) (k x : Nat) (hx : x < L.length) :
    iter (psi L) k (iter (lf L) k x) = x := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    have hstep : iter (psi L) (k + 1) (iter (lf L) (k + 1) x) =
        iter (psi L) k (psi L (lf L (iter (lf L) k x))) := by
      rw [iter_succ_right (lf L) k x, iter]
    rw [hstep, psi_lf L _ (iter_lf_lt L k x hx)]
    exact ih x hx

def firstReturnStep (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (fuel : Nat) (cur : Nat) (steps : Nat) (accRev : List UInt8) : Option (Nat × Nat × List UInt8) :=
  match fuel with
  | 0 => none
  | f + 1 =>
    let nxt := psi L cur
    let acc' := fAt L cur :: accRev
    if inX L p isSep nxt then
      some (nxt, steps + 1, acc'.reverse)
    else
      firstReturnStep L p isSep f nxt (steps + 1) acc'

def firstReturn (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) (x : Nat) :
    Option (Nat × Nat × List UInt8) :=
  firstReturnStep L p isSep L.length x 0 []

theorem firstReturnStep_sound (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (fuel cur steps : Nat) (accRev : List UInt8) {y k : Nat} {w : List UInt8}
    (h : firstReturnStep L p isSep fuel cur steps accRev = some (y, k, w)) :
    ∃ m, 0 < m ∧ m ≤ fuel ∧
      k = steps + m ∧
      y = iter (psi L) m cur ∧
      inX L p isSep y = true ∧
      (∀ j, 0 < j → j < m → inX L p isSep (iter (psi L) j cur) = false) ∧
      w = accRev.reverse ++ (List.range m).map (fun t => fAt L (iter (psi L) t cur)) := by
  induction fuel generalizing cur steps accRev with
  | zero => simp [firstReturnStep] at h
  | succ f ih =>
    unfold firstReturnStep at h
    by_cases hhit : inX L p isSep (psi L cur) = true
    · simp only [hhit, ↓reduceIte, Option.some.injEq, Prod.mk.injEq] at h
      obtain ⟨hy, hk, hw⟩ := h
      refine ⟨1, by omega, by omega, by omega, by simpa [iter] using hy.symm, ?_, ?_, ?_⟩
      · subst hy; exact hhit
      · intro j hj0 hj1; omega
      · subst hw; simp [List.reverse_cons, List.range_succ, iter]
    · have hhit_f : inX L p isSep (psi L cur) = false := by
        cases h' : inX L p isSep (psi L cur) <;> simp_all
      simp only [hhit_f, Bool.false_eq_true, ↓reduceIte] at h
      obtain ⟨m, hm0, hmf, hk, hy, hinY, hmin, hw⟩ := ih (psi L cur) (steps + 1) (fAt L cur :: accRev) h
      refine ⟨m + 1, by omega, by omega, by omega, ?_, hinY, ?_, ?_⟩
      · rw [iter]; exact hy
      · intro j hj0 hjm
        cases j with
        | zero => omega
        | succ j' =>
          rw [iter]
          by_cases hj'0 : j' = 0
          · subst hj'0; simpa [iter] using hhit_f
          · exact hmin j' (by omega) (by omega)
      · rw [hw, List.reverse_cons, List.append_assoc, List.singleton_append]
        congr 1
        rw [List.range_succ_eq_map, List.map_cons, List.map_map]
        rfl

theorem firstReturnStep_none_iff (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (fuel cur steps : Nat) (accRev : List UInt8) :
    firstReturnStep L p isSep fuel cur steps accRev = none ↔
      ∀ j, 0 < j → j ≤ fuel → inX L p isSep (iter (psi L) j cur) = false := by
  induction fuel generalizing cur steps accRev with
  | zero =>
    simp only [firstReturnStep, true_iff]
    intro j hj0 hj1; omega
  | succ f ih =>
    unfold firstReturnStep
    by_cases hhit : inX L p isSep (psi L cur) = true
    · simp only [hhit, ↓reduceIte, reduceCtorEq, false_iff]
      intro hall
      have := hall 1 (by omega) (by omega)
      simp [iter, hhit] at this
    · have hhit_f : inX L p isSep (psi L cur) = false := by
        cases h' : inX L p isSep (psi L cur) <;> simp_all
      simp only [hhit_f, Bool.false_eq_true, ↓reduceIte, ih]
      constructor
      · intro hall j hj0 hjm
        cases j with
        | zero => omega
        | succ j' =>
          by_cases hj'0 : j' = 0
          · subst hj'0; simpa [iter] using hhit_f
          · rw [iter]; exact hall j' (by omega) (by omega)
      · intro hall j hj0 hjm
        have := hall (j + 1) (by omega) (by omega)
        simpa [iter] using this

private theorem nodup_length_le_bound (ys : List Nat) (k : Nat)
    (hnd : ys.Nodup) (hlt : ∀ z ∈ ys, z < k) : ys.length ≤ k := by
  induction k generalizing ys with
  | zero =>
    cases ys with
    | nil => simp
    | cons z zs => have := hlt z List.mem_cons_self; omega
  | succ k ih =>
    by_cases hmem : k ∈ ys
    · have hnd' : (ys.erase k).Nodup := hnd.erase k
      have hlt' : ∀ z ∈ ys.erase k, z < k := by
        intro z hz
        have hne : z ≠ k := by
          intro heq; subst heq
          exact (List.Nodup.mem_erase_iff hnd).mp hz |>.1 rfl
        have := hlt z (List.mem_of_mem_erase hz)
        omega
      have hlen := ih (ys.erase k) hnd' hlt'
      have her : (ys.erase k).length = ys.length - 1 := List.length_erase_of_mem hmem
      omega
    · exact Nat.le_succ_of_le (ih ys hnd (fun z hz => by
        have := hlt z hz
        have hne : z ≠ k := fun heq => hmem (heq ▸ hz)
        omega))

private theorem iter_lt_gen (n : Nat) (g : Nat → Nat) (hg : ∀ x, x < n → g x < n)
    (k x : Nat) (hx : x < n) : iter g k x < n := by
  induction k generalizing x with
  | zero => exact hx
  | succ k ih => exact ih (g x) (hg x hx)

private theorem exists_dup_go (n : Nat) (g : Nat → Nat) (hg : ∀ x, x < n → g x < n)
    (x0 : Nat) (hx0 : x0 < n) (xs : List Nat) (rem : Nat)
    (hxs_len : xs.length + rem = n + 1)
    (hxs_nd : xs.Nodup)
    (hxs_lt : ∀ z ∈ xs, z < n)
    (hxs_iter : ∀ i (hi : i < xs.length), xs[i] = iter g i x0) :
    ∃ a b, a < b ∧ b ≤ n ∧ iter g a x0 = iter g b x0 := by
  induction rem generalizing xs with
  | zero =>
    have hcard := nodup_length_le_bound xs n hxs_nd hxs_lt
    omega
  | succ r ih =>
    let next := iter g xs.length x0
    have hnext_lt : next < n := iter_lt_gen n g hg xs.length x0 hx0
    by_cases hmem : next ∈ xs
    · obtain ⟨i, hi, hxi⟩ := List.getElem_of_mem hmem
      exact ⟨i, xs.length, hi, by omega, by rw [← hxs_iter i hi, hxi]⟩
    · have hnd' : (xs ++ [next]).Nodup := by
        rw [List.nodup_append]
        refine ⟨hxs_nd, by simp, ?_⟩
        intro a ha b hb
        simp only [List.mem_singleton] at hb; subst hb
        intro heq; subst heq; exact hmem ha
      exact ih (xs ++ [next]) (by simp; omega) hnd'
        (fun z hz => by
          rcases List.mem_append.mp hz with h | h
          · exact hxs_lt z h
          · simp at h; subst h; exact hnext_lt)
        (fun i hi => by
          simp only [List.length_append, List.length_singleton] at hi
          by_cases hlt : i < xs.length
          · rw [List.getElem_append_left hlt]; exact hxs_iter i hlt
          · have heq : i = xs.length := by omega
            subst heq
            simp [next])

theorem exists_dup_lt (n : Nat) (g : Nat → Nat) (hg : ∀ x, x < n → g x < n)
    (x0 : Nat) (hx0 : x0 < n) :
    ∃ a b, a < b ∧ b ≤ n ∧ iter g a x0 = iter g b x0 :=
  exists_dup_go n g hg x0 hx0 [x0] n (by simp; omega) (by simp)
    (fun z hz => by simp at hz; subst hz; exact hx0)
    (fun i hi => by simp at hi; subst hi; rfl)

theorem exists_return_psi (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (x : Nat) (hx : x < L.length) (hin : inX L p isSep x = true) :
    ∃ k, 0 < k ∧ k ≤ L.length ∧ inX L p isSep (iter (psi L) k x) = true := by
  obtain ⟨a, b, hab, hbn, heq⟩ := exists_dup_lt L.length (psi L) (psi_lt L) x hx
  have h1 : iter (psi L) a (iter (psi L) (b - a) x) = iter (psi L) a x := by
    rw [← iter_add, show (b - a) + a = b by omega, heq.symm]
  have hret : iter (psi L) (b - a) x = x := by
    have := congrArg (iter (lf L) a) h1
    rw [iter_lf_iter_psi L a _ (iter_psi_lt L (b - a) x hx), iter_lf_iter_psi L a _ hx] at this
    exact this
  exact ⟨b - a, by omega, by omega, by rw [hret]; exact hin⟩

theorem firstReturn_exists (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (x : Nat) (hx : x < L.length) (hin : inX L p isSep x = true) :
    ∃ y k w, firstReturn L p isSep x = some (y, k, w) := by
  cases h : firstReturn L p isSep x with
  | some triple => exact ⟨triple.1, triple.2.1, triple.2.2, rfl⟩
  | none =>
    have hnone := (firstReturnStep_none_iff L p isSep L.length x 0 []).mp h
    obtain ⟨k, hk0, hkn, hkX⟩ := exists_return_psi L p isSep x hx hin
    have := hnone k hk0 hkn
    simp [hkX] at this

def psiX (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) (x : Nat) : Nat :=
  match firstReturn L p isSep x with
  | some (y, _, _) => y
  | none => x

def returnTime (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) (x : Nat) : Nat :=
  match firstReturn L p isSep x with
  | some (_, k, _) => k
  | none => 0

def returnWord (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) (x : Nat) : List UInt8 :=
  match firstReturn L p isSep x with
  | some (_, _, w) => w
  | none => []

theorem firstReturn_spec (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (x : Nat) (hx : x < L.length) (hin : inX L p isSep x = true) :
    0 < returnTime L p isSep x ∧
      returnTime L p isSep x ≤ L.length ∧
      psiX L p isSep x = iter (psi L) (returnTime L p isSep x) x ∧
      psiX L p isSep x < L.length ∧
      inX L p isSep (psiX L p isSep x) = true ∧
      (∀ j, 0 < j → j < returnTime L p isSep x → inX L p isSep (iter (psi L) j x) = false) ∧
      returnWord L p isSep x =
        (List.range (returnTime L p isSep x)).map (fun t => fAt L (iter (psi L) t x)) := by
  obtain ⟨y, k, w, h⟩ := firstReturn_exists L p isSep x hx hin
  obtain ⟨m, hm0, hmf, hk, hy, hinY, hmin, hw⟩ := firstReturnStep_sound L p isSep L.length x 0 [] h
  simp only [Nat.zero_add] at hk; subst hk
  simp only [List.reverse_nil, List.nil_append] at hw
  simp only [psiX, returnTime, returnWord, h]
  refine ⟨hm0, hmf, hy, ?_, hinY, hmin, hw⟩
  rw [hy]; exact iter_psi_lt L k x hx

def firstReturnBackStep (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (fuel : Nat) (cur : Nat) (steps : Nat) : Option (Nat × Nat) :=
  match fuel with
  | 0 => none
  | f + 1 =>
    let nxt := lf L cur
    if inX L p isSep nxt then some (nxt, steps + 1)
    else firstReturnBackStep L p isSep f nxt (steps + 1)

def lfX (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) (y : Nat) : Nat :=
  match firstReturnBackStep L p isSep L.length y 0 with
  | some (x, _) => x
  | none => y

theorem firstReturnBackStep_eq_of_spec (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (fuel cur steps k : Nat)
    (hk0 : 0 < k) (hkf : k ≤ fuel)
    (hhit : inX L p isSep (iter (lf L) k cur) = true)
    (hmin : ∀ j, 0 < j → j < k → inX L p isSep (iter (lf L) j cur) = false) :
    firstReturnBackStep L p isSep fuel cur steps = some (iter (lf L) k cur, steps + k) := by
  induction fuel generalizing cur steps k with
  | zero => omega
  | succ f ih =>
    unfold firstReturnBackStep
    cases k with
    | zero => omega
    | succ k' =>
      cases k' with
      | zero =>
        simp only [iter] at hhit ⊢
        simp [hhit]
      | succ k'' =>
        have h1 : inX L p isSep (lf L cur) = false := by
          simpa [iter] using hmin 1 (by omega) (by omega)
        simp only [h1, Bool.false_eq_true, ↓reduceIte]
        have hrec := ih (lf L cur) (steps + 1) (k'' + 1) (by omega) (by omega)
          (by simpa [iter] using hhit)
          (fun j hj0 hjk => by simpa [iter] using hmin (j + 1) (by omega) (by omega))
        simpa [iter, Nat.add_assoc, Nat.add_comm, Nat.add_left_comm] using hrec

theorem lfX_psiX (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (x : Nat) (hx : x < L.length) (hin : inX L p isSep x = true) :
    lfX L p isSep (psiX L p isSep x) = x := by
  obtain ⟨hk0, hkn, hpy, _, _, hmin, _⟩ := firstReturn_spec L p isSep x hx hin
  have hback : ∀ j, 0 < j → j < returnTime L p isSep x →
      inX L p isSep (iter (lf L) j (psiX L p isSep x)) = false := by
    intro j hj0 hjk
    have hsplit : psiX L p isSep x =
        iter (psi L) j (iter (psi L) (returnTime L p isSep x - j) x) := by
      rw [hpy, ← iter_add, show (returnTime L p isSep x - j) + j = returnTime L p isSep x by omega]
    rw [hsplit, iter_lf_iter_psi L j _ (iter_psi_lt L (returnTime L p isSep x - j) x hx)]
    exact hmin (returnTime L p isSep x - j) (by omega) (by omega)
  have hback_hit : iter (lf L) (returnTime L p isSep x) (psiX L p isSep x) = x := by
    rw [hpy, iter_lf_iter_psi L (returnTime L p isSep x) x hx]
  have heq := firstReturnBackStep_eq_of_spec L p isSep L.length (psiX L p isSep x) 0
    (returnTime L p isSep x) hk0 hkn (by rw [hback_hit]; exact hin) hback
  simp [lfX, heq, hback_hit]

theorem psiX_injective (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    {x₁ x₂ : Nat} (h1 : x₁ < L.length) (hin1 : inX L p isSep x₁ = true)
    (h2 : x₂ < L.length) (hin2 : inX L p isSep x₂ = true)
    (heq : psiX L p isSep x₁ = psiX L p isSep x₂) : x₁ = x₂ := by
  have := congrArg (lfX L p isSep) heq
  rwa [lfX_psiX L p isSep x₁ h1 hin1, lfX_psiX L p isSep x₂ h2 hin2] at this

def spellPsi (L : List UInt8) (x : Nat) (steps : Nat) : List UInt8 :=
  match steps with
  | 0 => []
  | s + 1 => fAt L x :: spellPsi L (psi L x) s

theorem spellPsi_add (L : List UInt8) (x a b : Nat) :
    spellPsi L x (a + b) = spellPsi L x a ++ spellPsi L (iter (psi L) a x) b := by
  induction a generalizing x with
  | zero => simp [spellPsi, iter]
  | succ a ih =>
    simp only [Nat.succ_add, spellPsi, iter, List.cons_append]
    rw [ih (psi L x)]

theorem spellPsi_eq_range (L : List UInt8) (x k : Nat) :
    spellPsi L x k = (List.range k).map (fun t => fAt L (iter (psi L) t x)) := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    simp only [spellPsi, List.range_succ_eq_map, List.map_cons, List.map_map, iter]
    congr 1
    rw [ih (psi L x)]
    rfl

def spellPsiX (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (x : Nat) (visits : Nat) : List UInt8 × Nat :=
  match visits with
  | 0 => ([], 0)
  | v + 1 =>
    let w := returnWord L p isSep x
    let k := returnTime L p isSep x
    let nxt := psiX L p isSep x
    let (rest, rsteps) := spellPsiX L p isSep nxt v
    (w ++ rest, k + rsteps)

/-- Exact inversion equivalence: SPI word-level spelling emits the exact same bytes as `psi`. -/
theorem spellPsiX_eq_spellPsi (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool)
    (x : Nat) (visits : Nat) (hx : x < L.length) (hin : inX L p isSep x = true) :
    (spellPsiX L p isSep x visits).1 = spellPsi L x (spellPsiX L p isSep x visits).2 := by
  induction visits generalizing x with
  | zero => simp [spellPsiX, spellPsi]
  | succ v ih =>
    obtain ⟨_, _, hpy, hylt, hyin, _, hw⟩ := firstReturn_spec L p isSep x hx hin
    unfold spellPsiX
    dsimp only
    rw [spellPsi_add, ← hpy, ← ih (psiX L p isSep x) hylt hyin, spellPsi_eq_range, hw]

/-- Guarded SPI cycle checker (matches `spi-consumer.md` `taken == V ∧ rawSum == n`). -/
def psiXOrbit (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) : List Nat :=
  let xs := xRows L p isSep
  let rec go (fuel cur : Nat) (acc : List Nat) : List Nat :=
    match fuel with
    | 0 => acc.reverse
    | f + 1 =>
      let nxt := psiX L p isSep cur
      if nxt == p then (cur :: acc).reverse
      else go f nxt (cur :: acc)
  if p < L.length then go xs.length p [] else []

def psiCoverOk (L : List UInt8) (p : Nat) (isSep : UInt8 → Bool) : Bool :=
  let xs := xRows L p isSep
  let rawSum := (xs.map (fun x => returnTime L p isSep x)).sum
  let taken := (psiXOrbit L p isSep).length
  (p < L.length) && (taken == xs.length) && (rawSum == L.length)

def psiOrbit (L : List UInt8) (p : Nat) : List Nat :=
  let rec go (fuel cur : Nat) (acc : List Nat) : List Nat :=
    match fuel with
    | 0 => acc.reverse
    | f + 1 =>
      let nxt := psi L cur
      if nxt == p then (cur :: acc).reverse
      else go f nxt (cur :: acc)
  if p < L.length then go L.length p [] else []

def isSingleCycle (L : List UInt8) (p : Nat) : Bool :=
  (p < L.length) && ((psiOrbit L p).length == L.length)

/-! ## Section 3: Single-Byte Separator `X_c`, Prefix-Free Words, and Exact Monotonicity -/

def sepByte (c : UInt8) : UInt8 → Bool := fun b => b == c

theorem returnWord_single_byte_last (L : List UInt8) (p : Nat) (c : UInt8)
    (x : Nat) (hx : x < L.length) (hin : inX L p (sepByte c) x = true)
    (hne_p : psiX L p (sepByte c) x ≠ p) :
    let w := returnWord L p (sepByte c) x
    w.length = returnTime L p (sepByte c) x ∧
      (∀ t (ht : t + 1 < w.length), w[t]'(by omega) ≠ c) ∧
      (∀ (hw : 0 < w.length), w[w.length - 1]'(by omega) = c) := by
  obtain ⟨hk0, _, hpy, hylt, hyin, hmin, hw⟩ := firstReturn_spec L p (sepByte c) x hx hin
  have hlen : (returnWord L p (sepByte c) x).length = returnTime L p (sepByte c) x := by
    simp [hw]
  refine ⟨hlen, ?_, ?_⟩
  · intro t ht
    have htk : t + 1 < returnTime L p (sepByte c) x := by omega
    have hnotX := hmin (t + 1) (by omega) htk
    have hlt1 : iter (psi L) (t + 1) x < L.length := iter_psi_lt L (t + 1) x hx
    have hLne : L[iter (psi L) (t + 1) x]'hlt1 ≠ c := by
      simp [inX, sepByte, List.getElem?_eq_getElem hlt1] at hnotX
      exact hnotX.2
    have hFeq : fAt L (iter (psi L) t x) = L[iter (psi L) (t + 1) x]'hlt1 := by
      have hstep : iter (psi L) (t + 1) x = psi L (iter (psi L) t x) := iter_succ_right _ t x
      have := fAt_lf L (iter (psi L) (t + 1) x) hlt1
      have hlf_eq : lf L (iter (psi L) (t + 1) x) = iter (psi L) t x := by
        rw [hstep, lf_psi L _ (iter_psi_lt L t x hx)]
      rwa [hlf_eq] at this
    have hwt : (returnWord L p (sepByte c) x)[t]'(by omega) = fAt L (iter (psi L) t x) := by
      simp [hw]
    rw [hwt, hFeq]; exact hLne
  · intro _
    have hk_lt : iter (psi L) (returnTime L p (sepByte c) x) x < L.length := by
      rw [← hpy]; exact hylt
    have hlast_eq : L[iter (psi L) (returnTime L p (sepByte c) x) x]'hk_lt = c := by
      have hyt : iter (psi L) (returnTime L p (sepByte c) x) x ≠ p := by
        rw [← hpy]; exact hne_p
      simp only [inX, sepByte, Bool.or_eq_true, beq_iff_eq] at hyin
      rcases hyin with hp_eq | hc_eq
      · exact absurd (hpy ▸ hp_eq) hyt
      · simp only [List.getElem?_eq_getElem hylt, beq_iff_eq] at hc_eq
        simpa [hpy] using hc_eq
    have hFeq : fAt L (iter (psi L) (returnTime L p (sepByte c) x - 1) x) =
        L[iter (psi L) (returnTime L p (sepByte c) x) x]'hk_lt := by
      have hk_split : returnTime L p (sepByte c) x = (returnTime L p (sepByte c) x - 1) + 1 := by
        omega
      have hlf_eq : lf L (iter (psi L) (returnTime L p (sepByte c) x) x) =
          iter (psi L) (returnTime L p (sepByte c) x - 1) x := by
        calc lf L (iter (psi L) (returnTime L p (sepByte c) x) x)
            = lf L (iter (psi L) ((returnTime L p (sepByte c) x - 1) + 1) x) := by rw [← hk_split]
          _ = lf L (psi L (iter (psi L) (returnTime L p (sepByte c) x - 1) x)) := by
              rw [iter_succ_right]
          _ = iter (psi L) (returnTime L p (sepByte c) x - 1) x :=
              lf_psi L _ (iter_psi_lt L (returnTime L p (sepByte c) x - 1) x hx)
      have := fAt_lf L (iter (psi L) (returnTime L p (sepByte c) x) x) hk_lt
      rwa [hlf_eq] at this
    have hwt : (returnWord L p (sepByte c) x)[(returnWord L p (sepByte c) x).length - 1]'(by omega) =
        fAt L (iter (psi L) (returnTime L p (sepByte c) x - 1) x) := by
      simp [hw]
    rw [hwt, hFeq, hlast_eq]

/-- Distinct `p`-avoiding return words of a single-byte separator parse are prefix-free. -/
theorem single_byte_prefix_free (L : List UInt8) (p : Nat) (c : UInt8)
    {x₁ x₂ : Nat}
    (h1 : x₁ < L.length) (hin1 : inX L p (sepByte c) x₁ = true) (hp1 : psiX L p (sepByte c) x₁ ≠ p)
    (h2 : x₂ < L.length) (hin2 : inX L p (sepByte c) x₂ = true) (hp2 : psiX L p (sepByte c) x₂ ≠ p)
    (hpre : returnWord L p (sepByte c) x₁ <+: returnWord L p (sepByte c) x₂) :
    returnWord L p (sepByte c) x₁ = returnWord L p (sepByte c) x₂ := by
  obtain ⟨hlen1, _, hlast1⟩ := returnWord_single_byte_last L p c x₁ h1 hin1 hp1
  obtain ⟨_, hno2, _⟩ := returnWord_single_byte_last L p c x₂ h2 hin2 hp2
  obtain ⟨hk1, _, _, _, _, _, _⟩ := firstReturn_spec L p (sepByte c) x₁ h1 hin1
  have h1pos : 0 < (returnWord L p (sepByte c) x₁).length := by omega
  obtain ⟨rest, hrest⟩ := hpre
  have hle : (returnWord L p (sepByte c) x₁).length ≤ (returnWord L p (sepByte c) x₂).length := by
    rw [← hrest, List.length_append]; omega
  by_cases hlt : (returnWord L p (sepByte c) x₁).length < (returnWord L p (sepByte c) x₂).length
  · have hidx1 := hlast1 h1pos
    have hidx2 := hno2 ((returnWord L p (sepByte c) x₁).length - 1) (by omega)
    have hmatch : (returnWord L p (sepByte c) x₂)[(returnWord L p (sepByte c) x₁).length - 1]'(by omega) =
        (returnWord L p (sepByte c) x₁)[(returnWord L p (sepByte c) x₁).length - 1]'(by omega) := by
      have happ := List.getElem_append_left (as := returnWord L p (sepByte c) x₁) (bs := rest)
        (i := (returnWord L p (sepByte c) x₁).length - 1) (by omega)
        (h' := by rw [List.length_append]; omega)
      have hsub : (returnWord L p (sepByte c) x₁ ++ rest)[(returnWord L p (sepByte c) x₁).length - 1]'(by
          rw [List.length_append]; omega) =
          (returnWord L p (sepByte c) x₂)[(returnWord L p (sepByte c) x₁).length - 1]'(by omega) := by
        simp [hrest]
      rw [← hsub, happ]
    exact absurd (hmatch.trans hidx1) hidx2
  · have hrem : rest.length = 0 := by
      have := congrArg List.length hrest
      simp only [List.length_append] at this; omega
    have hnil : rest = [] := List.eq_nil_of_length_eq_zero hrem
    rw [← hrest, hnil, List.append_nil]

/-- `Q'` structure law: on `X_c`, `L` equals `c` at every row except possibly the single index `p`. -/
theorem Q_prime_constant_except_p (L : List UInt8) (p : Nat) (c : UInt8) (x : Nat)
    (hx : x ∈ xRows L p (sepByte c)) (hne : x ≠ p) :
    L[x]'(mem_xRows_iff L p (sepByte c) x |>.mp hx).1 = c := by
  obtain ⟨hlt, hin⟩ := (mem_xRows_iff L p (sepByte c) x).mp hx
  simp only [inX, sepByte, List.getElem?_eq_getElem hlt, Bool.or_eq_true, beq_iff_eq] at hin
  rcases hin with hp | hc
  · exact absurd hp hne
  · exact hc

/-- Monotonicity sandwich along equal-word excursions. -/
theorem psi_sandwich (L : List UInt8) {x₁ z x₂ k : Nat}
    (h1z : x₁ < z) (hz2 : z < x₂) (h2n : x₂ < L.length)
    (hF : ∀ t, t < k → fAt L (iter (psi L) t x₁) = fAt L (iter (psi L) t x₂)) :
    ∀ t, t ≤ k →
      iter (psi L) t x₁ < iter (psi L) t z ∧
      iter (psi L) t z < iter (psi L) t x₂ ∧
      (∀ (_ht : t < k), fAt L (iter (psi L) t z) = fAt L (iter (psi L) t x₁)) := by
  intro t _ht
  induction t with
  | zero =>
    refine ⟨h1z, hz2, ?_⟩
    intro h0
    have h1 := fAt_mono L (Nat.le_of_lt h1z) (Nat.lt_trans hz2 h2n)
    have h2 := fAt_mono L (Nat.le_of_lt hz2) h2n
    have heq := congrArg UInt8.toNat (hF 0 h0)
    simp only [iter] at heq ⊢
    exact UInt8.toNat_inj.mp (by omega)
  | succ t ih =>
    obtain ⟨h1zt, hz2t, hFz⟩ := ih (by omega)
    have htk : t < k := by omega
    have hzlt := iter_psi_lt L t z (Nat.lt_trans hz2 h2n)
    have h2lt := iter_psi_lt L t x₂ h2n
    have hF1z : fAt L (iter (psi L) t x₁) = fAt L (iter (psi L) t z) := (hFz htk).symm
    have hFz2 : fAt L (iter (psi L) t z) = fAt L (iter (psi L) t x₂) := (hFz htk).trans (hF t htk)
    have hstep1 : iter (psi L) (t + 1) x₁ < iter (psi L) (t + 1) z := by
      rw [iter_succ_right, iter_succ_right]
      exact psi_strict_mono_same_F L h1zt hzlt hF1z
    have hstep2 : iter (psi L) (t + 1) z < iter (psi L) (t + 1) x₂ := by
      rw [iter_succ_right, iter_succ_right]
      exact psi_strict_mono_same_F L hz2t h2lt hFz2
    refine ⟨hstep1, hstep2, ?_⟩
    intro hstk
    have h1s := fAt_mono L (Nat.le_of_lt hstep1) (iter_psi_lt L (t + 1) z (Nat.lt_trans hz2 h2n))
    have h2s := fAt_mono L (Nat.le_of_lt hstep2) (iter_psi_lt L (t + 1) x₂ h2n)
    have heq := congrArg UInt8.toNat (hF (t + 1) hstk)
    exact UInt8.toNat_inj.mp (by omega)

/-- Exact domain-monotonicity theorem for `psiX` on single-byte `X_c`:
    if `x₁ < x₂` in `X_c` share the same return word and avoid `p`, then every
    `z ∈ X_c` with `x₁ < z < x₂` has the exact same return time, same return word,
    and satisfies `psiX x₁ < psiX z < psiX x₂`.
    (Image contiguity does NOT follow from `Q' = constant` alone; it holds precisely
    on maximal `L_word`-runs! See the checked counterexample `ce_not_contiguous` below.) -/
theorem psiX_same_word_mono (L : List UInt8) (p : Nat) (c : UInt8)
    {x₁ x₂ : Nat}
    (h12 : x₁ < x₂) (h2n : x₂ < L.length)
    (hin1 : inX L p (sepByte c) x₁ = true)
    (hin2 : inX L p (sepByte c) x₂ = true)
    (hword : returnWord L p (sepByte c) x₁ = returnWord L p (sepByte c) x₂)
    (havoid_p : ∀ t, 0 < t → t ≤ returnTime L p (sepByte c) x₁ →
      p < iter (psi L) t x₁ ∨ iter (psi L) t x₂ < p) :
    ∀ z, x₁ < z → z < x₂ → inX L p (sepByte c) z = true →
      returnTime L p (sepByte c) z = returnTime L p (sepByte c) x₁ ∧
      returnWord L p (sepByte c) z = returnWord L p (sepByte c) x₁ ∧
      psiX L p (sepByte c) x₁ < psiX L p (sepByte c) z ∧
      psiX L p (sepByte c) z < psiX L p (sepByte c) x₂ := by
  have h1n : x₁ < L.length := Nat.lt_trans h12 h2n
  obtain ⟨hk1_0, _, hp1, hy1_lt, hy1_in, hmin1, hw1⟩ := firstReturn_spec L p (sepByte c) x₁ h1n hin1
  obtain ⟨_, _, hp2, _, _, _, hw2⟩ := firstReturn_spec L p (sepByte c) x₂ h2n hin2
  have hk_eq : returnTime L p (sepByte c) x₂ = returnTime L p (sepByte c) x₁ := by
    have := congrArg List.length hword
    rw [hw1, hw2] at this
    simpa using this.symm
  have hF : ∀ t, t < returnTime L p (sepByte c) x₁ →
      fAt L (iter (psi L) t x₁) = fAt L (iter (psi L) t x₂) := by
    intro t htk
    have hidx := congrArg (fun l => l[t]?) hword
    rw [hw1, hw2, hk_eq] at hidx
    simpa [List.getElem?_eq_getElem (by simp; omega : t < (List.range (returnTime L p (sepByte c) x₁)).length),
      htk] using hidx
  have hL_match : ∀ z (h1z : x₁ < z) (hz2 : z < x₂) t (ht0 : 0 < t)
      (htk : t ≤ returnTime L p (sepByte c) x₁),
      L[iter (psi L) t z]'(iter_psi_lt L t z (Nat.lt_trans hz2 h2n)) =
      L[iter (psi L) t x₁]'(iter_psi_lt L t x₁ h1n) := by
    intro z h1z hz2 t ht0 htk
    have hprev := (psi_sandwich L h1z hz2 h2n hF (t - 1) (by omega)).2.2 (by omega)
    have hts : t = (t - 1) + 1 := by omega
    have hz_eq : L[iter (psi L) t z]'(iter_psi_lt L t z (Nat.lt_trans hz2 h2n)) =
        fAt L (iter (psi L) (t - 1) z) := by
      have hlf_eq : lf L (iter (psi L) t z) = iter (psi L) (t - 1) z := by
        calc lf L (iter (psi L) t z)
            = lf L (iter (psi L) ((t - 1) + 1) z) := by rw [← hts]
          _ = lf L (psi L (iter (psi L) (t - 1) z)) := by rw [iter_succ_right]
          _ = iter (psi L) (t - 1) z := lf_psi L _ (iter_psi_lt L (t - 1) z (Nat.lt_trans hz2 h2n))
      have := fAt_lf L (iter (psi L) t z) (iter_psi_lt L t z (Nat.lt_trans hz2 h2n))
      rw [hlf_eq] at this; exact this.symm
    have h1_eq : L[iter (psi L) t x₁]'(iter_psi_lt L t x₁ h1n) =
        fAt L (iter (psi L) (t - 1) x₁) := by
      have hlf_eq : lf L (iter (psi L) t x₁) = iter (psi L) (t - 1) x₁ := by
        calc lf L (iter (psi L) t x₁)
            = lf L (iter (psi L) ((t - 1) + 1) x₁) := by rw [← hts]
          _ = lf L (psi L (iter (psi L) (t - 1) x₁)) := by rw [iter_succ_right]
          _ = iter (psi L) (t - 1) x₁ := lf_psi L _ (iter_psi_lt L (t - 1) x₁ h1n)
      have := fAt_lf L (iter (psi L) t x₁) (iter_psi_lt L t x₁ h1n)
      rw [hlf_eq] at this; exact this.symm
    rw [hz_eq, h1_eq, hprev]
  intro z h1z hz2 hzin
  have hzn : z < L.length := Nat.lt_trans hz2 h2n
  obtain ⟨hkz0, _, hpz, _, hzy_in, hminz, hwz⟩ := firstReturn_spec L p (sepByte c) z hzn hzin
  have hnot_lt : ∀ t, 0 < t → t < returnTime L p (sepByte c) x₁ →
      inX L p (sepByte c) (iter (psi L) t z) = false := by
    intro t ht0 htk
    have hs := psi_sandwich L h1z hz2 h2n hF t (Nat.le_of_lt htk)
    have hne_p : iter (psi L) t z ≠ p := by
      rcases havoid_p t ht0 (Nat.le_of_lt htk) with hp | hp <;> omega
    have hLm := hL_match z h1z hz2 t ht0 (Nat.le_of_lt htk)
    have h1_not := hmin1 t ht0 htk
    have h1lt := iter_psi_lt L t x₁ h1n
    have hzlt := iter_psi_lt L t z hzn
    simp only [inX, sepByte, List.getElem?_eq_getElem h1lt, Bool.or_eq_false_iff,
      beq_eq_false_iff_ne] at h1_not
    simp only [inX, sepByte, List.getElem?_eq_getElem hzlt, Bool.or_eq_false_iff,
      beq_eq_false_iff_ne]
    exact ⟨hne_p, by rw [hLm]; exact h1_not.2⟩
  have hhit_k : inX L p (sepByte c) (iter (psi L) (returnTime L p (sepByte c) x₁) z) = true := by
    have hLm := hL_match z h1z hz2 (returnTime L p (sepByte c) x₁) hk1_0 (Nat.le_refl _)
    have h1_hit : inX L p (sepByte c) (iter (psi L) (returnTime L p (sepByte c) x₁) x₁) = true := by
      rw [← hp1]; exact hy1_in
    have h1_nep : iter (psi L) (returnTime L p (sepByte c) x₁) x₁ ≠ p := by
      rcases havoid_p (returnTime L p (sepByte c) x₁) hk1_0 (Nat.le_refl _) with hp | hp
      · omega
      · have hs := psi_sandwich L h1z hz2 h2n hF (returnTime L p (sepByte c) x₁) (Nat.le_refl _)
        omega
    have h1lt := iter_psi_lt L (returnTime L p (sepByte c) x₁) x₁ h1n
    have hzlt := iter_psi_lt L (returnTime L p (sepByte c) x₁) z hzn
    simp only [inX, sepByte, List.getElem?_eq_getElem h1lt, Bool.or_eq_true, beq_iff_eq] at h1_hit
    rcases h1_hit with hp | hc
    · exact absurd hp h1_nep
    · simp only [inX, sepByte, List.getElem?_eq_getElem hzlt, Bool.or_eq_true, beq_iff_eq]
      exact Or.inr (by rw [hLm]; exact hc)
  have hkz_eq : returnTime L p (sepByte c) z = returnTime L p (sepByte c) x₁ := by
    by_cases h1 : returnTime L p (sepByte c) z < returnTime L p (sepByte c) x₁
    · have := hnot_lt _ hkz0 h1; rw [← hpz] at this; rw [hzy_in] at this; cases this
    · by_cases h2 : returnTime L p (sepByte c) x₁ < returnTime L p (sepByte c) z
      · have := hminz _ hk1_0 h2; rw [hhit_k] at this; cases this
      · omega
  have hs := psi_sandwich L h1z hz2 h2n hF (returnTime L p (sepByte c) x₁) (Nat.le_refl _)
  have hp2' : psiX L p (sepByte c) x₂ = iter (psi L) (returnTime L p (sepByte c) x₁) x₂ := by
    rw [hp2, hk_eq]
  refine ⟨hkz_eq, ?_, ?_, ?_⟩
  · rw [hwz, hkz_eq, hw1]
    apply List.map_congr_left
    intro t ht
    exact (psi_sandwich L h1z hz2 h2n hF t (by simp at ht; omega)).2.2 (by simp at ht; omega)
  · rw [hp1, hpz, hkz_eq]; exact hs.1
  · rw [hpz, hkz_eq, hp2']; exact hs.2.1

/-! ## Section 4: RLE1 Word-Local Invariance (`G1*`) -/

/-- Exact bzip2 RLE1 decoder state machine (`prev`, `runLen` in `{0, 1, 2, 3, 4}`).
    When `runLen == 4`, the next byte is a repeat count `cnt` emitting `cnt` more copies
    of `prev` and resetting to `(0, 0)`. -/
def unrle1Aux (prev : UInt8) (run : Nat) (accRev : List UInt8) : List UInt8 → List UInt8
  | [] => accRev.reverse
  | b :: bs =>
    if run == 4 then
      unrle1Aux 0 0 (List.replicate b.toNat prev ++ accRev) bs
    else if run > 0 && b == prev then
      unrle1Aux b (run + 1) (b :: accRev) bs
    else
      unrle1Aux b 1 (b :: accRev) bs

def unrle1 (bs : List UInt8) : List UInt8 :=
  unrle1Aux 0 0 [] bs

/-- `unrle1Aux` distributes cleanly over accumulator prefix. -/
theorem unrle1Aux_acc (prev : UInt8) (run : Nat) (acc : List UInt8) (bs : List UInt8) :
    unrle1Aux prev run acc bs = acc.reverse ++ unrle1Aux prev run [] bs := by
  induction bs generalizing prev run acc with
  | nil => simp [unrle1Aux]
  | cons b bs ih =>
    unfold unrle1Aux
    split
    · rw [List.append_nil, ih (0) (0) (List.replicate b.toNat prev ++ acc),
        ih (0) (0) (List.replicate b.toNat prev), List.reverse_append, List.append_assoc]
    · split
      · rw [ih, ih b (run + 1) [b]]; simp [List.reverse_cons, List.append_assoc]
      · rw [ih, ih b 1 [b]]; simp [List.reverse_cons, List.append_assoc]

/-- Word-local RLE1 lemma: if a word `w` ends at its FIRST occurrence of `c`
    (so `c` appears only at the last byte of `w`), and `unrle1Aux` finishes `w`
    in a state `(prev, run)` with `run < 4` and `(run == 0 ∨ prev == c)`,
    then starting `w₂` from `unrle1Aux prev run` equals starting `w₂` from reset `(0, 0)`
    PROVIDED `w₂` does NOT begin with `c`! -/
theorem unrle1_word_boundary_reset (prev : UInt8) (run : Nat) (hrun : run < 4)
    (b : UInt8) (bs : List UInt8) (hdiff : run == 0 || b != prev) :
    unrle1Aux prev run [] (b :: bs) = unrle1 (b :: bs) := by
  unfold unrle1 unrle1Aux
  have hne4 : (run == 4) = false := by
    cases h : (run == 4)
    · rfl
    · have := eq_of_beq h; omega
  simp only [hne4, Bool.false_eq_true, ↓reduceIte]
  have hfalse : (run > 0 && b == prev) = false := by
    cases hr : run == 0
    · simp only [hr, Bool.false_or] at hdiff
      have hbp : (b == prev) = false := by
        cases h : (b == prev) <;> simp_all
      simp [hbp]
    · have : run = 0 := eq_of_beq hr; subst this; simp
  simp only [hfalse, Bool.false_eq_true, ↓reduceIte]
  simp

/-! ## Section 5: Tight Lower-Bound & WordIET Elimination Theorems -/

/-- Interval common-refinement lower & upper bounds on sorted positive-width lists:
    `max |P| |Q| ≤ |P ∨ Q| ≤ |P| + |Q| - 1`. -/
def refineCount (p q : List Nat) : Nat :=
  match p, q with
  | [], _ => 0
  | _, [] => 0
  | x :: xs, y :: ys =>
    if x < y then 1 + refineCount xs ((y - x) :: ys)
    else if y < x then 1 + refineCount ((x - y) :: xs) ys
    else 1 + refineCount xs ys
termination_by p.length + q.length

theorem refineCount_le_sum_sub_one (p q : List Nat)
    (hp : p ≠ []) (hq : q ≠ []) :
    refineCount p q ≤ p.length + q.length - 1 := by
  match p, q with
  | [], _ => exact absurd rfl hp
  | _, [] => exact absurd rfl hq
  | [x], [y] =>
    unfold refineCount
    split
    · simp [refineCount]
    · split <;> simp [refineCount]
  | x :: xs, y :: ys =>
    unfold refineCount
    split
    · cases xs with
      | nil =>
        simp only [refineCount, List.length_cons, List.length_nil]
        omega
      | cons x' xs' =>
        have ih := refineCount_le_sum_sub_one (x' :: xs') ((y - x) :: ys) (by simp) (by simp)
        simp only [List.length_cons] at ih ⊢; omega
    · split
      · cases ys with
        | nil =>
          simp only [refineCount, List.length_cons, List.length_nil]; omega
        | cons y' ys' =>
          have ih := refineCount_le_sum_sub_one ((x - y) :: xs) (y' :: ys') (by simp) (by simp)
          simp only [List.length_cons] at ih ⊢; omega
      · cases xs with
        | nil =>
          simp only [refineCount, List.length_cons, List.length_nil]; omega
        | cons x' xs' =>
          cases ys with
          | nil => simp only [refineCount, List.length_cons, List.length_nil]; omega
          | cons y' ys' =>
            have ih := refineCount_le_sum_sub_one (x' :: xs') (y' :: ys') (by simp) (by simp)
            simp only [List.length_cons] at ih ⊢; omega
termination_by p.length + q.length

theorem refineCount_ge_left (p q : List Nat)
    (hpos : ∀ x ∈ p, 0 < x)
    (hsum : p.sum = q.sum) :
    p.length ≤ refineCount p q := by
  match p, q with
  | [], _ => simp [refineCount]
  | x :: xs, [] =>
    have hx : 0 < x := hpos x List.mem_cons_self
    simp only [List.sum_cons, List.sum_nil] at hsum
    omega
  | x :: xs, y :: ys =>
    unfold refineCount
    simp only [List.sum_cons] at hsum
    have hxs_pos : ∀ z ∈ xs, 0 < z := fun z hz => hpos z (List.mem_cons_of_mem x hz)
    split
    · have ih := refineCount_ge_left xs ((y - x) :: ys) hxs_pos (by simp; omega)
      simp only [List.length_cons]; omega
    · split
      · have hpos' : ∀ z ∈ ((x - y) :: xs), 0 < z := by
          intro z hz
          rcases List.mem_cons.mp hz with rfl | hmem
          · omega
          · exact hxs_pos z hmem
        have ih := refineCount_ge_left ((x - y) :: xs) ys hpos' (by simp; omega)
        simp only [List.length_cons] at ih ⊢; omega
      · have hxy : x = y := by omega
        have ih := refineCount_ge_left xs ys hxs_pos (by omega)
        simp only [List.length_cons]; omega
termination_by p.length + q.length

/-- WordIET elimination piece-count theorem: eliminating a run with `d_in` incoming and
    `d_out` outgoing pieces replaces them by at most `d_in + d_out - 1` pieces; hence
    whenever `d_in = 1 ∨ d_out = 1`, net piece growth is `≤ 0`. -/
theorem elim_unary_no_growth (p q : List Nat) (hp : p ≠ []) (hq : q ≠ [])
    (hunary : p.length = 1 ∨ q.length = 1) :
    refineCount p q ≤ max p.length q.length := by
  have h := refineCount_le_sum_sub_one p q hp hq
  rcases hunary with h1 | h1 <;> omega

/-! ## Section 6: Executable `#guard` / `decide` Suite & Counterexamples -/

private def bytesOfStr (s : String) : List UInt8 :=
  s.toUTF8.toList

private def comma : UInt8 := 44

-- Helper: BWT construction for small executable tests
private def bwtOf (bs : List UInt8) : List UInt8 × Nat :=
  let n := bs.length
  let rots := (List.range n).map (fun i => (bs.drop i ++ bs.take i, i))
  let sorted := rots.toArray.qsort (fun a b => a.1 < b.1) |>.toList
  let L := sorted.map (fun (_, i) => bs[(i + n - 1) % n]!)
  let p := sorted.findIdx (fun (_, i) => i == 0)
  (L, p)

-- 1. Non-JSON text ("banana$") with separator 'a'
#guard
  let (L, p) := bwtOf (bytesOfStr "banana$")
  let orig := bytesOfStr "banana$"
  isSingleCycle L p &&
  psiCoverOk L p (sepByte 97) &&
  (spellPsiX L p (sepByte 97) p (xRows L p (sepByte 97)).length).1 == orig

-- 2. Absent separator: X = {p}, V = 1, single word = entire block
#guard
  let (L, p) := bwtOf (bytesOfStr "hello world!")
  let X := xRows L p (sepByte comma)
  X == [p] &&
  psiX L p (sepByte comma) p == p &&
  returnWord L p (sepByte comma) p == bytesOfStr "hello world!" &&
  psiCoverOk L p (sepByte comma)

-- 3. All-separator block: X = [0, n), V = n, every word length = 1
#guard
  let L : List UInt8 := [comma, comma, comma, comma]
  xRows L 0 (sepByte comma) == [0, 1, 2, 3] &&
  (xRows L 0 (sepByte comma)).all (fun x => (returnWord L 0 (sepByte comma) x).length == 1) &&
  !psiCoverOk L 0 (sepByte comma)   -- 4 fixed points, caught as multi-cycle!

-- 4. Single-byte block (n = 1, p = 0)
#guard
  let L : List UInt8 := [0xFF]
  isSingleCycle L 0 &&
  psiCoverOk L 0 (sepByte comma) &&
  (spellPsiX L 0 (sepByte comma) 0 1).1 == [0xFF]

-- 5. Arbitrary binary bytes (including 0x00 and 0xFF), separator = 0x00
#guard
  let orig : List UInt8 := [0xFF, 0x00, 0x80, 0x01, 0x00, 0xFE, 0xFF, 0x00]
  let (L, p) := bwtOf orig
  isSingleCycle L p &&
  psiCoverOk L p (sepByte 0x00) &&
  (spellPsiX L p (sepByte 0x00) p (xRows L p (sepByte 0x00)).length).1 == orig

-- 6. Multi-cycle corrupt BWT Case A: taken == V (all sep in p's cycle), caught by rawSum < n!
-- L = [0, 1, 2], F = [0, 1, 2] -> psi = id; no, use L = [1, 0, 2] (cycle (0 1) and fixed point (2))
#guard
  let L : List UInt8 := [1, 0, 2]  -- psi(0)=1, psi(1)=0, psi(2)=2; sep = 1 -> X = {0} (since L[0]=1, p=0)
  let xs := xRows L 0 (sepByte 1)
  xs == [0] &&
  (psiXOrbit L 0 (sepByte 1)).length == xs.length &&   -- taken == V!
  ((xs.map (fun x => returnTime L 0 (sepByte 1) x)).sum == 2) &&  -- rawSum = 2 < 3 = n!
  !psiCoverOk L 0 (sepByte 1)

-- 7. Multi-cycle corrupt BWT Case B: rawSum == n (every cycle hits X), caught by taken < V!
#guard
  let L : List UInt8 := [1, 0, 2]  -- sep = 2 -> X = {0, 2} (p=0, L[2]=2)
  let xs := xRows L 0 (sepByte 2)
  xs == [0, 2] &&
  ((xs.map (fun x => returnTime L 0 (sepByte 2) x)).sum == 3) &&  -- rawSum == n!
  (psiXOrbit L 0 (sepByte 2)).length == 1 &&                      -- taken = 1 < 2 = V!
  !psiCoverOk L 0 (sepByte 2)

-- 8. Exact counterexample to naive "Q' = 1 => psiX contiguous on SA(u) ∩ X_c":
-- T = "ab,a,ab,b,ab,c,", L = "bcabbb,,,,a,aa,", p = 7 (L[p] = ',' so Q' has ONLY 1 piece!)
-- Rows 7 and 8 both emit "ab," and map to rows 6 and 11, yet row 7's image (6) and row 8's
-- image (11) are separated by row 7 = psiX(14) whose preceding word is "c," ≠ "ab,"!
#guard
  let L := bytesOfStr "bcabbb,,,,a,aa,"
  let p := 7
  isSingleCycle L p &&
  psiCoverOk L p (sepByte comma) &&
  (xRows L p (sepByte comma)).all (fun x => L[x]! == comma) &&    -- Q' is literally 1 piece!
  returnWord L p (sepByte comma) 7 == bytesOfStr "ab," &&
  returnWord L p (sepByte comma) 8 == bytesOfStr "ab," &&
  psiX L p (sepByte comma) 7 == 6 &&
  psiX L p (sepByte comma) 8 == 11 &&
  inX L p (sepByte comma) 7 &&
  returnWord L p (sepByte comma) (lfX L p (sepByte comma) 7) == bytesOfStr "c,"

-- 9. Exact RLE1 cross-word-boundary counterexample (G1* is necessary!):
-- "a,,,,\x02b" split at first comma gives ["a,", ",", ",", ",", "\x02b"].
-- Whole-block unrle1 expands 4 commas + count 2 -> 6 commas + 'b'.
-- Word-local unrle1 leaves 4 commas + '\x02' + 'b' (WRONG bytes!).
#guard
  let w1 := bytesOfStr "a,"
  let w2 := [comma]
  let w3 := [comma]
  let w4 := [comma]
  let w5 : List UInt8 := [2, 98]
  let words := [w1, w2, w3, w4, w5]
  unrle1 words.flatten != (words.map unrle1).flatten

-- 10. Count byte == separator (44 = ',') stays strictly word-local!
-- "aaaa,b" -> 4 'a's + count 44 -> 48 'a's + 'b'; word-local matches whole-block!
#guard
  let w1 := bytesOfStr "aaaa,"
  let w2 := bytesOfStr "b,"
  let words := [w1, w2]
  unrle1 words.flatten == (words.map unrle1).flatten &&
  (unrle1 words.flatten).length == 48 + 2

-- 11. Adversary lower-bound witness pair: two valid single-cycle BWTs differing only
-- in a non-separator byte produce distinct psi_X return words.
#guard
  let (L1, p1) := bwtOf (bytesOfStr "ax,by,")
  let (L2, p2) := bwtOf (bytesOfStr "az,by,")
  isSingleCycle L1 p1 && isSingleCycle L2 p2 &&
  returnWord L1 p1 (sepByte comma) p1 != returnWord L2 p2 (sepByte comma) p2

#print axioms countLt_eq_zero_of_le
#print axioms countLt_add_countEq_le
#print axioms countLt_add_countEq_le_countLt_of_lt
#print axioms rankBefore_lt_countEq
#print axioms rankBefore_strict_mono
#print axioms selectEqAux_spec
#print axioms selectEq_spec
#print axioms selectEq_rankBefore
#print axioms lf_eq
#print axioms lf_lt
#print axioms lf_strict_mono_same_byte
#print axioms lf_lt_of_byte_lt
#print axioms lf_injective
#print axioms uint8_ofNat_toNat
#print axioms countLt_succ
#print axioms countLt_255_add_countEq
#print axioms fAtAux_spec
#print axioms fAt_spec
#print axioms fAt_unique
#print axioms fAt_lf
#print axioms fAt_mono
#print axioms psi_lt
#print axioms lf_psi
#print axioms psi_lf
#print axioms psi_injective
#print axioms psi_strict_mono_same_F
#print axioms mem_xRows_iff
#print axioms p_mem_xRows
#print axioms iter_succ_right
#print axioms iter_add
#print axioms iter_psi_lt
#print axioms iter_lf_lt
#print axioms iter_lf_iter_psi
#print axioms iter_psi_iter_lf
#print axioms firstReturnStep_sound
#print axioms firstReturnStep_none_iff
#print axioms nodup_length_le_bound
#print axioms iter_lt_gen
#print axioms exists_dup_go
#print axioms exists_dup_lt
#print axioms exists_return_psi
#print axioms firstReturn_exists
#print axioms firstReturn_spec
#print axioms firstReturnBackStep_eq_of_spec
#print axioms lfX_psiX
#print axioms psiX_injective
#print axioms spellPsi_add
#print axioms spellPsi_eq_range
#print axioms spellPsiX_eq_spellPsi
#print axioms returnWord_single_byte_last
#print axioms single_byte_prefix_free
#print axioms Q_prime_constant_except_p
#print axioms psi_sandwich
#print axioms psiX_same_word_mono
#print axioms unrle1Aux_acc
#print axioms unrle1_word_boundary_reset
#print axioms refineCount_le_sum_sub_one
#print axioms refineCount_ge_left
#print axioms elim_unary_no_growth
end SpiSpec
