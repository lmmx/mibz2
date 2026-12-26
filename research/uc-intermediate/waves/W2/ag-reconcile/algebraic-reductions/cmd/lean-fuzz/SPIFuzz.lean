/-!
# Separator-Parse Inverse BWT (SPI): Executable Reference Semantics and Verified Laws

Self-contained Lean 4.37.1 formalization (zero external dependencies, zero `sorry`,
standard axioms only) aligned with the conventions of `research/lean-bwt`:

- `L : Fin n → Nat` is the BWT last column (arbitrary, NOT assumed valid).
- `F = sort(L)` is the sorted first column.
- `LF : Fin n → Fin n` is the stable rank map `LF(i) = #{j | L j < L i} + #{j < i | L j = L i}`.
- `Ψ = LF⁻¹` is the forward permutation (`F[x] = L[Ψ(x)]`).
- Forward text from primary row `p`: `T[k] = F[Ψ^k(p)]`.
- Retained separator-following rows: `X = {x | x = p ∨ isSep (L x)}`.

Main proved results (zero `sorry`, zero stubs, standard Lean axioms only):
1. `lf_lt_lf_iff`, `lf_injective`, `lf_step_const_L`, `lf_run_translate`
2. `lf_mem_bucket`, `lf_mono_on_sep`, `lf_sub_bucketStart_eq_rank` (F-bucket coordinate isomorphism)
3. `psi_mono_of_eq_F_spec`, `psi_iter_lt_of_same_prefix` (order-preservation on equal words, ANY `L`)
4. `origPtr_retained`, `absent_sep_singleton` (general run-BWT reduction)
5. `IsFirstReturn.unique`, `tower_one_step`, `tower_two_step`, `elimChain_isFirstReturn`,
   `rawWord_add`, `elimChainWord_eq_rawWord` (Schur-complement / IET elimination law)
6. `singleCycle_exact_period` (exact minimal-period guarantee of `raw_n == n ∧ trace_cycle == V`)
7. `sortedUnion_add_sortedInter`, `common_refinement_bounds` (exact common-refinement lower bounds)

Plus executable `spiReference`, `spiSchur` (Byte-Class Schur Complement / IET elimination),
RLE1 cross-separator witness, wraparound strict-prefix witness, and adversarial checks.
-/

namespace SPI

/-- Simple total function iteration (avoids Mathlib dependency). -/
def iterFn {α : Type _} (f : α → α) : Nat → α → α
  | 0, x => x
  | k + 1, x => iterFn f k (f x)

theorem iterFn_succ_right {α : Type _} (f : α → α) (k : Nat) (x : α) :
    iterFn f (k + 1) x = f (iterFn f k x) := by
  induction k generalizing x with
  | zero => rfl
  | succ m ih => exact ih (f x)

theorem iterFn_add {α : Type _} (f : α → α) (a b : Nat) (x : α) :
    iterFn f (a + b) x = iterFn f b (iterFn f a x) := by
  induction a generalizing x with
  | zero => simp [iterFn]
  | succ m ih =>
    rw [Nat.succ_add]
    exact ih (f x)

/-! ## 1. Counting-sort LF and Ψ on arbitrary columns -/

section Core

variable {n : Nat}

def countFin (n : Nat) (p : Fin n → Bool) : Nat :=
  (List.finRange n).countP p

def lfVal (L : Fin n → Nat) (i : Fin n) : Nat :=
  countFin n (fun j => decide (L j < L i)) +
  countFin n (fun j => decide (L j = L i ∧ j.val < i.val))

def lfPred (L : Fin n → Nat) (i j : Fin n) : Bool :=
  decide (L j < L i ∨ (L j = L i ∧ j.val < i.val))

theorem countFin_lfPred_eq_lfVal (L : Fin n → Nat) (i : Fin n) :
    countFin n (lfPred L i) = lfVal L i := by
  unfold countFin lfVal lfPred
  suffices ∀ (xs : List (Fin n)),
      xs.countP (fun j => decide (L j < L i ∨ (L j = L i ∧ j.val < i.val))) =
      xs.countP (fun j => decide (L j < L i)) +
      xs.countP (fun j => decide (L j = L i ∧ j.val < i.val)) from this (List.finRange n)
  intro xs
  induction xs with
  | nil => simp
  | cons x xs ih =>
    simp only [List.countP_cons, ih]
    by_cases h1 : L x < L i
    · have h2 : ¬(L x = L i ∧ x.val < i.val) := by omega
      simp [h1, h2]; omega
    · by_cases h2 : L x = L i ∧ x.val < i.val
      · simp [h2]; omega
      · simp [h1, h2]

theorem lfVal_lt_n (L : Fin n → Nat) (i : Fin n) : lfVal L i < n := by
  rw [← countFin_lfPred_eq_lfVal]
  unfold countFin
  have hmem : i ∈ List.finRange n := List.mem_finRange i
  have hfalse : lfPred L i i = false := by unfold lfPred; simp
  have hlt : (List.finRange n).countP (lfPred L i) < (List.finRange n).length := by
    suffices ∀ (xs : List (Fin n)), i ∈ xs →
        xs.countP (lfPred L i) < xs.length from this (List.finRange n) hmem
    intro xs hi
    induction xs with
    | nil => cases hi
    | cons x xs ih =>
      simp only [List.countP_cons, List.length_cons]
      rcases List.mem_cons.mp hi with rfl | hrest
      · rw [hfalse]
        have hle := List.countP_le_length (l := xs) (p := lfPred L i)
        simp only [Bool.false_eq_true, ↓reduceIte]
        omega
      · have hih := ih hrest
        cases hp : lfPred L i x <;> simp <;> omega
  simpa [List.length_finRange] using hlt

def lf (L : Fin n → Nat) (i : Fin n) : Fin n :=
  ⟨lfVal L i, lfVal_lt_n L i⟩

private theorem countP_mono_of_imp {α : Type _} (xs : List α) (p q : α → Bool)
    (h : ∀ x, p x = true → q x = true) :
    xs.countP p ≤ xs.countP q := by
  induction xs with
  | nil => simp
  | cons x xs ih =>
    simp only [List.countP_cons]
    cases hp : p x
    · cases hq : q x <;> simp <;> omega
    · have hq := h x hp
      simp [hq]; omega

private theorem countP_lt_of_imp_witness {α : Type _} (xs : List α) (p q : α → Bool) (w : α)
    (himp : ∀ x, p x = true → q x = true) (hmem : w ∈ xs)
    (hpw : p w = false) (hqw : q w = true) :
    xs.countP p < xs.countP q := by
  induction xs with
  | nil => cases hmem
  | cons x xs ih =>
    simp only [List.countP_cons]
    rcases List.mem_cons.mp hmem with rfl | hrest
    · have hle := countP_mono_of_imp xs p q himp
      simp [hpw, hqw]; omega
    · have hlt := ih hrest
      cases hp : p x
      · cases hq : q x <;> simp <;> omega
      · have hq := himp x hp
        simp [hq]; omega

private theorem stable_trichotomy (L : Fin n → Nat) (j i : Fin n) :
    (L j < L i ∨ (L j = L i ∧ j.val < i.val)) ∨
    (L i < L j ∨ (L i = L j ∧ i.val < j.val)) ∨
    j = i := by
  by_cases h1 : L j < L i
  · exact Or.inl (Or.inl h1)
  · by_cases h2 : L i < L j
    · exact Or.inr (Or.inl (Or.inl h2))
    · have hEq : L j = L i := by omega
      by_cases h3 : j.val < i.val
      · exact Or.inl (Or.inr ⟨hEq, h3⟩)
      · by_cases h4 : i.val < j.val
        · exact Or.inr (Or.inl (Or.inr ⟨hEq.symm, h4⟩))
        · exact Or.inr (Or.inr (Fin.ext (by omega)))

private theorem lfVal_lt_of_stable (L : Fin n → Nat) {j i : Fin n}
    (hji : L j < L i ∨ (L j = L i ∧ j.val < i.val)) :
    lfVal L j < lfVal L i := by
  rw [← countFin_lfPred_eq_lfVal, ← countFin_lfPred_eq_lfVal]
  unfold countFin
  refine countP_lt_of_imp_witness (List.finRange n) (lfPred L j) (lfPred L i) j ?_
    (List.mem_finRange j) ?_ ?_
  · intro x hx
    unfold lfPred at hx ⊢
    simp only [decide_eq_true_eq] at hx ⊢
    rcases hji with h1 | ⟨h2, h3⟩ <;> rcases hx with hx1 | ⟨hx2, hx3⟩
    · exact Or.inl (by omega)
    · exact Or.inl (by omega)
    · exact Or.inl (by omega)
    · exact Or.inr ⟨by omega, by omega⟩
  · unfold lfPred; simp
  · unfold lfPred; simp [hji]

/-- Exact strict order characterization of `LF`. -/
theorem lf_lt_lf_iff (L : Fin n → Nat) (j i : Fin n) :
    (lf L j).val < (lf L i).val ↔ L j < L i ∨ (L j = L i ∧ j.val < i.val) := by
  change lfVal L j < lfVal L i ↔ _
  constructor
  · intro hlt
    rcases stable_trichotomy L j i with hji | hij | rfl
    · exact hji
    · have := lfVal_lt_of_stable L hij; omega
    · omega
  · exact lfVal_lt_of_stable L

/-- `LF` is strictly injective on `Fin n` for ANY column `L`. -/
theorem lf_injective (L : Fin n → Nat) : Function.Injective (lf L) := by
  intro i j hij
  have heq : (lf L i).val = (lf L j).val := congrArg Fin.val hij
  rcases stable_trichotomy L i j with h1 | h2 | h3
  · have := (lf_lt_lf_iff L i j).mpr h1; omega
  · have := (lf_lt_lf_iff L j i).mpr h2; omega
  · exact h3

/-- Within an equal-symbol run of `L`, `LF` increases by exactly `+1`. -/
theorem lf_step_const_L (L : Fin n → Nat) (i : Fin n) (h : i.val + 1 < n)
    (heq : L i = L ⟨i.val + 1, h⟩) :
    (lf L ⟨i.val + 1, h⟩).val = (lf L i).val + 1 := by
  change lfVal L ⟨i.val + 1, h⟩ = lfVal L i + 1
  rw [← countFin_lfPred_eq_lfVal, ← countFin_lfPred_eq_lfVal]
  unfold countFin
  have hcount : ∀ (xs : List (Fin n)), xs.Nodup →
      xs.countP (lfPred L ⟨i.val + 1, h⟩) =
      xs.countP (lfPred L i) + if i ∈ xs then 1 else 0 := by
    intro xs hnd
    induction xs with
    | nil => simp
    | cons x xs ih =>
      have ⟨hxnot, hndxs⟩ := List.nodup_cons.mp hnd
      have hih := ih hndxs
      by_cases hxi : x = i
      · subst hxi
        have h1 : lfPred L ⟨x.val + 1, h⟩ x = true := by unfold lfPred; simp [heq]
        have h2 : lfPred L x x = false := by unfold lfPred; simp
        simp [h1, h2, hih, hxnot]
      · have hsame : lfPred L ⟨i.val + 1, h⟩ x = lfPred L i x := by
          unfold lfPred
          have hxv : x.val ≠ i.val := fun hv => hxi (Fin.ext hv)
          apply Bool.eq_iff_iff.mpr
          simp only [decide_eq_true_eq, ← heq]
          constructor
          · rintro (h1 | ⟨h2, h3⟩)
            · exact Or.inl h1
            · exact Or.inr ⟨h2, by omega⟩
          · rintro (h1 | ⟨h2, h3⟩)
            · exact Or.inl h1
            · exact Or.inr ⟨h2, by omega⟩
        simp only [List.countP_cons, hsame, hih, List.mem_cons]
        by_cases hmem : i ∈ xs <;> cases hp : lfPred L i x <;> simp [hmem] <;> omega
  have hnd : (List.finRange n).Nodup := List.nodup_finRange n
  have hmem : i ∈ List.finRange n := List.mem_finRange i
  simpa [hmem] using hcount (List.finRange n) hnd

/-- Piecewise translation: on a constant-symbol interval `[start, start+len)`,
    `LF(start + d) = LF(start) + d`. -/
theorem lf_run_translate (L : Fin n → Nat) {start len : Nat} (hlen : start + len ≤ n)
    (hconst : ∀ d (hd : d < len), L ⟨start + d, by omega⟩ = L ⟨start, by omega⟩)
    (d : Nat) (hd : d < len) :
    (lf L ⟨start + d, by omega⟩).val = (lf L ⟨start, by omega⟩).val + d := by
  induction d with
  | zero => simp
  | succ k ih =>
    have hk : k < len := by omega
    have hlt1 : start + k + 1 < n := by omega
    have heq : L ⟨start + k, by omega⟩ = L ⟨start + k + 1, hlt1⟩ := by
      have h1 := hconst k hk
      have h2 := hconst (k + 1) hd
      have hf : (⟨start + (k + 1), by omega⟩ : Fin n) = ⟨start + k + 1, hlt1⟩ :=
        Fin.ext (by dsimp; omega)
      rw [← hf]; exact h1.trans h2.symm
    have hstep := lf_step_const_L L ⟨start + k, by omega⟩ hlt1 heq
    have hf : (⟨start + (k + 1), by omega⟩ : Fin n) = ⟨start + k + 1, hlt1⟩ :=
      Fin.ext (by dsimp; omega)
    rw [hf, hstep, ih hk]
    omega

def bucketStart (L : Fin n → Nat) (c : Nat) : Nat :=
  countFin n (fun j => decide (L j < c))

def bucketCount (L : Fin n → Nat) (c : Nat) : Nat :=
  countFin n (fun j => decide (L j = c))

/-- **F-bucket membership theorem**. -/
theorem lf_mem_bucket (L : Fin n → Nat) (i : Fin n) :
    bucketStart L (L i) ≤ (lf L i).val ∧
    (lf L i).val < bucketStart L (L i) + bucketCount L (L i) := by
  change bucketStart L (L i) ≤ lfVal L i ∧ lfVal L i < bucketStart L (L i) + bucketCount L (L i)
  unfold bucketStart bucketCount lfVal countFin
  constructor
  · omega
  · have hlt := countP_lt_of_imp_witness (List.finRange n)
      (fun j => decide (L j = L i ∧ j.val < i.val))
      (fun j => decide (L j = L i)) i
      (by intro x hx; simp only [decide_eq_true_eq] at hx ⊢; exact hx.1)
      (List.mem_finRange i) (by simp) (by simp)
    omega

/-- **F-bucket strict monotonicity on a separator class**. -/
theorem lf_mono_on_sep (L : Fin n → Nat) {c : Nat} {i j : Fin n}
    (hi : L i = c) (hj : L j = c) (hlt : i.val < j.val) :
    (lf L i).val < (lf L j).val :=
  (lf_lt_lf_iff L i j).mpr (Or.inr ⟨hi.trans hj.symm, hlt⟩)

/-- **F-bucket rank identity**: `LF(i) - C(c) = #{j < i | L j = c}`. -/
theorem lf_sub_bucketStart_eq_rank (L : Fin n → Nat) (i : Fin n) :
    (lf L i).val - bucketStart L (L i) =
      countFin n (fun j => decide (L j = L i ∧ j.val < i.val)) := by
  change lfVal L i - bucketStart L (L i) = _
  unfold lfVal bucketStart
  omega

/-- Forward order-preservation law: if `x < y` and `F[x] = F[y]`, then `ψ[x] < ψ[y]`. -/
theorem psi_mono_of_eq_F_spec (L : Fin n → Nat) (psi : Fin n → Fin n)
    (hinv : ∀ k, lf L (psi k) = k)
    {x y : Fin n} (hxy : x.val < y.val) (hF : L (psi x) = L (psi y)) :
    (psi x).val < (psi y).val := by
  have hlt : (lf L (psi x)).val < (lf L (psi y)).val := by
    rw [hinv x, hinv y]; exact hxy
  rcases (lf_lt_lf_iff L (psi x) (psi y)).mp hlt with h1 | ⟨_, h2⟩
  · omega
  · exact h2

/-- **Word-level order preservation theorem (ANY column `L`, even invalid/multi-cycle)**:
    if `x < y` share the first `k` forward symbols `F[ψ^j(x)] = F[ψ^j(y)]` for `0 ≤ j < k`,
    then `ψ^k(x) < ψ^k(y)`. -/
theorem psi_iter_lt_of_same_prefix (L : Fin n → Nat) (psi : Fin n → Fin n)
    (hinv : ∀ z, lf L (psi z) = z)
    (k : Nat) {x y : Fin n} (hxy : x.val < y.val)
    (hpre : ∀ j, j < k → L (iterFn psi (j + 1) x) = L (iterFn psi (j + 1) y)) :
    (iterFn psi k x).val < (iterFn psi k y).val := by
  induction k with
  | zero => exact hxy
  | succ m ih =>
    have hm := ih (fun j hj => hpre j (by omega))
    have hF : L (psi (iterFn psi m x)) = L (psi (iterFn psi m y)) := by
      have h1 := iterFn_succ_right psi m x
      have h2 := iterFn_succ_right psi m y
      rw [← h1, ← h2]
      exact hpre m (by omega)
    have hstep := psi_mono_of_eq_F_spec L psi hinv hm hF
    rw [iterFn_succ_right, iterFn_succ_right]
    exact hstep

end Core

/-! ## 2. First-Return Maps, Tower / Schur Elimination, and Single-Cycle Equivalence -/

section FirstReturn

def isRetained (L : Array Nat) (p : Nat) (isSep : Nat → Bool) (x : Nat) : Bool :=
  (x == p) || isSep (L[x]!)

theorem origPtr_retained (L : Array Nat) (p : Nat) (isSep : Nat → Bool) :
    isRetained L p isSep p = true := by
  simp [isRetained]

/-- **General Run-BWT Reduction Theorem**: absent separator implies `X = {p}`. -/
theorem absent_sep_singleton {n : Nat} (L : Fin n → Nat) (p : Fin n) (isSep : Nat → Bool)
    (habs : ∀ i : Fin n, isSep (L i) = false) (x : Fin n) :
    (x = p ∨ isSep (L x) = true) ↔ x = p := by
  simp [habs x]

/-- Exact specification of first-return time under `iterFn ψ`. -/
structure IsFirstReturn {α : Type _} (ψ : α → α) (S : α → Prop) (x : α) (k : Nat) : Prop where
  pos : 0 < k
  hits : S (iterFn ψ k x)
  minimal : ∀ j, 0 < j → j < k → ¬ S (iterFn ψ j x)

theorem IsFirstReturn.unique {α : Type _} {ψ : α → α} {S : α → Prop} {x : α} {k₁ k₂ : Nat}
    (h₁ : IsFirstReturn ψ S x k₁) (h₂ : IsFirstReturn ψ S x k₂) : k₁ = k₂ := by
  rcases Nat.lt_trichotomy k₁ k₂ with hlt | heq | hgt
  · exact absurd h₁.hits (h₂.minimal k₁ h₁.pos hlt)
  · exact heq
  · exact absurd h₂.hits (h₁.minimal k₂ h₂.pos hgt)

theorem tower_one_step {α : Type _} {ψ : α → α} {S X : α → Prop} (hXS : ∀ z, X z → S z)
    {x : α} {k : Nat} (hS : IsFirstReturn ψ S x k) (hin : X (iterFn ψ k x)) :
    IsFirstReturn ψ X x k :=
  ⟨hS.pos, hin, fun j hj0 hjk hmem => hS.minimal j hj0 hjk (hXS _ hmem)⟩

theorem tower_two_step {α : Type _} {ψ : α → α} {S X : α → Prop} (hXS : ∀ z, X z → S z)
    {x : α} {k₁ k₂ : Nat}
    (h₁ : IsFirstReturn ψ S x k₁) (hmid : ¬ X (iterFn ψ k₁ x))
    (h₂ : IsFirstReturn ψ S (iterFn ψ k₁ x) k₂) (hend : X (iterFn ψ k₂ (iterFn ψ k₁ x))) :
    IsFirstReturn ψ X x (k₁ + k₂) := by
  refine ⟨by have := h₁.pos; omega, ?_, ?_⟩
  · rw [iterFn_add]; exact hend
  · intro j hj0 hjk hmem
    by_cases hlt : j < k₁
    · exact h₁.minimal j hj0 hlt (hXS _ hmem)
    · by_cases heq : j = k₁
      · subst heq; exact hmid hmem
      · have hstep : iterFn ψ (j - k₁) (iterFn ψ k₁ x) = iterFn ψ j x := by
          rw [← iterFn_add, Nat.add_sub_cancel' (by omega)]
        exact h₂.minimal (j - k₁) (by omega) (by omega) (hstep.symm ▸ hXS _ hmem)

/-- General multi-step Schur elimination chain from `S` down to `X ⊆ S`. -/
inductive ElimChain {α : Type _} (ψ : α → α) (S X : α → Prop) : α → Nat → α → Type _ where
  | stop {x k} : IsFirstReturn ψ S x k → X (iterFn ψ k x) → ElimChain ψ S X x k (iterFn ψ k x)
  | cont {x k₁ k₂ z} :
      IsFirstReturn ψ S x k₁ →
      ¬ X (iterFn ψ k₁ x) →
      ElimChain ψ S X (iterFn ψ k₁ x) k₂ z →
      ElimChain ψ S X x (k₁ + k₂) z

/-- **General multi-step Schur-complement elimination theorem**. -/
theorem elimChain_isFirstReturn {α : Type _} {ψ : α → α} {S X : α → Prop}
    (hXS : ∀ z, X z → S z) {x z : α} {k : Nat}
    (hc : ElimChain ψ S X x k z) :
    IsFirstReturn ψ X x k ∧ iterFn ψ k x = z := by
  induction hc with
  | stop hS hin => exact ⟨tower_one_step hXS hS hin, rfl⟩
  | @cont x₀ k₁ k₂ z₀ h₁ hmid _ ih =>
    have ⟨h₂, hz⟩ := ih
    refine ⟨⟨by have := h₁.pos; omega, ?_, ?_⟩, ?_⟩
    · rw [iterFn_add]; exact h₂.hits
    · intro j hj0 hjk hmem
      by_cases hlt : j < k₁
      · exact h₁.minimal j hj0 hlt (hXS _ hmem)
      · by_cases heq : j = k₁
        · subst heq; exact hmid hmem
        · have hstep : iterFn ψ (j - k₁) (iterFn ψ k₁ x₀) = iterFn ψ j x₀ := by
            rw [← iterFn_add, Nat.add_sub_cancel' (by omega)]
          exact h₂.minimal (j - k₁) (by omega) (by omega) (hstep.symm ▸ hmem)
    · rw [iterFn_add]; exact hz

/-- Forward return word of length `k` emitted from `x` along `ψ`. -/
def rawWord {α : Type _} (ψ : α → α) (F : α → Nat) (x : α) (k : Nat) : List Nat :=
  (List.range k).map (fun j => F (iterFn ψ j x))

/-- Forward return word concatenation law. -/
theorem rawWord_add {α : Type _} (ψ : α → α) (F : α → Nat) (x : α) (k₁ k₂ : Nat) :
    rawWord ψ F x (k₁ + k₂) = rawWord ψ F x k₁ ++ rawWord ψ F (iterFn ψ k₁ x) k₂ := by
  unfold rawWord
  rw [List.range_add, List.map_append, List.map_map]
  congr 1
  apply List.map_congr_left
  intro j _
  show F (iterFn ψ (k₁ + j) x) = F (iterFn ψ j (iterFn ψ k₁ x))
  rw [iterFn_add]

def elimChainWord {α : Type _} {ψ : α → α} {F : α → Nat} {S X : α → Prop}
    {x z : α} {k : Nat} (hc : ElimChain ψ S X x k z) : List Nat :=
  match hc with
  | @ElimChain.stop _ _ _ _ x k _ _ => rawWord ψ F x k
  | @ElimChain.cont _ _ _ _ x k₁ _ _ _ _ rest => rawWord ψ F x k₁ ++ elimChainWord (F := F) rest

theorem elimChainWord_eq_rawWord {α : Type _} {ψ : α → α} {F : α → Nat} {S X : α → Prop}
    {x z : α} {k : Nat} (hc : ElimChain ψ S X x k z) :
    elimChainWord (F := F) hc = rawWord ψ F x k := by
  induction hc with
  | stop _ _ => rfl
  | cont _ _ _ ih =>
    simp only [elimChainWord, ih]
    exact (rawWord_add ψ F _ _ _).symm

/-- **Single-cycle exact-period theorem**:
    If `Ψ_X` completes a cycle of `m` steps returning to `p` with cumulative return time `T_sum`,
    then no strictly earlier `0 < j < T_sum` visits `p` under `ψ`. -/
theorem singleCycle_exact_period {α : Type _} {ψ : α → α} {X : α → Prop} {p x : α}
    (hp : X p) {m T_sum : Nat}
    (hsteps : Nat → Nat)
    (hfr : ∀ t, t < m → IsFirstReturn ψ X (iterFn ψ (hsteps t) x) (hsteps (t + 1) - hsteps t))
    (hzero : hsteps 0 = 0)
    (hend : hsteps m = T_sum)
    (hmid : ∀ t, 0 < t → t < m → iterFn ψ (hsteps t) x ≠ p) :
    ∀ j, 0 < j → j < T_sum → iterFn ψ j x ≠ p := by
  intro j hj0 hjT hEq
  have hex : ∃ t, t < m ∧ hsteps t ≤ j ∧ j < hsteps (t + 1) := by
    have hrec : ∀ k, k ≤ m → j < hsteps k → ∃ t, t < k ∧ hsteps t ≤ j ∧ j < hsteps (t + 1) := by
      intro k hk hjk
      induction k with
      | zero => omega
      | succ s ih =>
        by_cases hjs : j < hsteps s
        · obtain ⟨t, ht, hlo, hhi⟩ := ih (by omega) hjs
          exact ⟨t, by omega, hlo, hhi⟩
        · exact ⟨s, by omega, by omega, hjk⟩
    exact hrec m (Nat.le_refl m) (hend ▸ hjT)
  obtain ⟨t, ht, hlo, hhi⟩ := hex
  by_cases hEqLo : j = hsteps t
  · subst hEqLo
    have ht0 : 0 < t := by
      by_cases h0 : t = 0
      · subst h0; omega
      · omega
    exact hmid t ht0 ht hEq
  · have hstep : iterFn ψ (j - hsteps t) (iterFn ψ (hsteps t) x) = iterFn ψ j x := by
      rw [← iterFn_add, Nat.add_sub_cancel' hlo]
    have hmem : X (iterFn ψ (j - hsteps t) (iterFn ψ (hsteps t) x)) :=
      hstep.symm ▸ (hEq.symm ▸ hp)
    exact (hfr t ht).minimal (j - hsteps t) (by omega) (by omega) hmem

end FirstReturn

/-! ## 3. Exact Common-Refinement Event Lower Bounds -/

section LowerBounds

def sortedUnion : List Nat → List Nat → List Nat
  | [], ys => ys
  | xs, [] => xs
  | x :: xs, y :: ys =>
    if x < y then x :: sortedUnion xs (y :: ys)
    else if y < x then y :: sortedUnion (x :: xs) ys
    else x :: sortedUnion xs ys
termination_by xs ys => xs.length + ys.length

def sortedInter : List Nat → List Nat → List Nat
  | [], _ => []
  | _, [] => []
  | x :: xs, y :: ys =>
    if x < y then sortedInter xs (y :: ys)
    else if y < x then sortedInter (x :: xs) ys
    else x :: sortedInter xs ys
termination_by xs ys => xs.length + ys.length

theorem sortedUnion_add_sortedInter (xs ys : List Nat) :
    (sortedUnion xs ys).length + (sortedInter xs ys).length = xs.length + ys.length := by
  match xs, ys with
  | [], ys => simp [sortedUnion, sortedInter]
  | x :: xs, [] => simp [sortedUnion, sortedInter]
  | x :: xs, y :: ys =>
    rw [sortedUnion.eq_3, sortedInter.eq_3]
    by_cases h1 : x < y
    · simp only [h1, ↓reduceIte, List.length_cons]
      have ih := sortedUnion_add_sortedInter xs (y :: ys)
      simp only [List.length_cons] at ih; omega
    · by_cases h2 : y < x
      · simp only [h1, h2, ↓reduceIte, List.length_cons]
        have ih := sortedUnion_add_sortedInter (x :: xs) ys
        simp only [List.length_cons] at ih; omega
      · simp only [h1, h2, ↓reduceIte, List.length_cons]
        have ih := sortedUnion_add_sortedInter xs ys; omega
termination_by xs.length + ys.length

theorem sortedUnion_ge_left (xs ys : List Nat) :
    xs.length ≤ (sortedUnion xs ys).length := by
  match xs, ys with
  | [], ys => simp [sortedUnion]
  | x :: xs, [] => simp [sortedUnion]
  | x :: xs, y :: ys =>
    rw [sortedUnion.eq_3]
    by_cases h1 : x < y
    · simp only [h1, ↓reduceIte, List.length_cons]
      have ih := sortedUnion_ge_left xs (y :: ys); omega
    · by_cases h2 : y < x
      · simp only [h1, h2, ↓reduceIte, List.length_cons]
        have ih := sortedUnion_ge_left (x :: xs) ys
        simp only [List.length_cons] at ih; omega
      · simp only [h1, h2, ↓reduceIte, List.length_cons]
        have ih := sortedUnion_ge_left xs ys; omega
termination_by xs.length + ys.length

theorem sortedUnion_ge_right (xs ys : List Nat) :
    ys.length ≤ (sortedUnion xs ys).length := by
  match xs, ys with
  | [], ys => simp [sortedUnion]
  | x :: xs, [] => simp [sortedUnion]
  | x :: xs, y :: ys =>
    rw [sortedUnion.eq_3]
    by_cases h1 : x < y
    · simp only [h1, ↓reduceIte, List.length_cons]
      have ih := sortedUnion_ge_right xs (y :: ys)
      simp only [List.length_cons] at ih; omega
    · by_cases h2 : y < x
      · simp only [h1, h2, ↓reduceIte, List.length_cons]
        have ih := sortedUnion_ge_right (x :: xs) ys; omega
      · simp only [h1, h2, ↓reduceIte, List.length_cons]
        have ih := sortedUnion_ge_right xs ys; omega
termination_by xs.length + ys.length

/-- **Exact common-refinement lower bound theorem** (backward `P_frag ∨ P_L` and forward `P_pref ∨ P_Ψ`). -/
theorem common_refinement_bounds (a b : List Nat) :
    let cells := (sortedUnion a b).length + 1
    cells + (sortedInter a b).length = (a.length + 1) + (b.length + 1) - 1 ∧
    cells ≥ max (a.length + 1) (b.length + 1) := by
  have h1 := sortedUnion_add_sortedInter a b
  have h2 := sortedUnion_ge_left a b
  have h3 := sortedUnion_ge_right a b
  dsimp only
  omega

end LowerBounds

/-! ## 4. Executable Generic SPI + Byte-Class Schur Complement + Adversarial Checks -/

section Executable

def psiArray (L : Array Nat) : Array Nat := Id.run do
  let n := L.size
  let mut psiArr := Array.replicate n 0
  for i in [0:n] do
    let li := L[i]!
    let mut ltCnt := 0
    let mut eqBefore := 0
    for j in [0:n] do
      let lj := L[j]!
      if lj < li then ltCnt := ltCnt + 1
      else if lj == li && j < i then eqBefore := eqBefore + 1
    psiArr := psiArr.set! (ltCnt + eqBefore) i
  return psiArr

def colF (L : Array Nat) (psi : Array Nat) : Array Nat :=
  psi.map (fun r => L[r]!)

structure Run where
  start : Nat
  len : Nat
  byte : Nat
  deriving Repr, BEq, Inhabited

def toRuns (L : Array Nat) : Array Run := Id.run do
  let n := L.size
  if n == 0 then return #[]
  let mut out : Array Run := #[]
  let mut st := 0
  let mut b := L[0]!
  for i in [1:n] do
    if L[i]! != b then
      out := out.push ⟨st, i - st, b⟩
      st := i
      b := L[i]!
  out := out.push ⟨st, n - st, b⟩
  return out

structure SpiPiece where
  dom : Nat
  img : Nat
  w : Nat
  word : List Nat
  deriving Repr, BEq, Inhabited

structure SpiResult where
  ok : Bool
  reason : String
  V : Nat
  rawSum : Nat
  pieces : Array SpiPiece
  dict : Array (List Nat)
  deriving Repr, Inhabited

def spiReference (L : Array Nat) (p : Nat) (isSep : Nat → Bool) : SpiResult := Id.run do
  let n := L.size
  if n == 0 then return ⟨false, "empty", 0, 0, #[], #[]⟩
  if p >= n then return ⟨false, "orig_ptr_oob", 0, 0, #[], #[]⟩
  let psi := psiArray L
  let F := colF L psi
  let mut xs : Array Nat := #[]
  let mut xRank := Array.replicate n 0
  let mut isX := Array.replicate n false
  for i in [0:n] do
    if i == p || isSep L[i]! then
      xRank := xRank.set! i xs.size
      xs := xs.push i
      isX := isX.set! i true
  let V := xs.size
  let mut imgOf := Array.replicate V 0
  let mut wordOf : Array (List Nat) := Array.replicate V []
  let mut rawSum := 0
  for xr in [0:V] do
    let start := xs[xr]!
    let mut cur := start
    let mut w : List Nat := []
    let mut steps := 0
    let mut hit := false
    while steps < n do
      w := w ++ [F[cur]!]
      cur := psi[cur]!
      steps := steps + 1
      if isX[cur]! then
        hit := true
        break
    if !hit then return ⟨false, "no_return", V, rawSum, #[], #[]⟩
    imgOf := imgOf.set! xr xRank[cur]!
    wordOf := wordOf.set! xr w
    rawSum := rawSum + steps
  let pr := xRank[p]!
  let mut cur := pr
  let mut seen := 0
  for _ in [0:V] do
    cur := imgOf[cur]!
    seen := seen + 1
    if cur == pr then break
  if rawSum != n then
    return ⟨false, "raw_n_mismatch", V, rawSum, #[], #[]⟩
  if seen != V then
    return ⟨false, "multi_cycle_in_X", V, rawSum, #[], #[]⟩
  let mut pieces : Array SpiPiece := #[]
  let mut dict : Array (List Nat) := #[]
  let mut i := 0
  while i < V do
    let w := wordOf[i]!
    let im := imgOf[i]!
    let mut j := i + 1
    while j < V && imgOf[j]! == im + (j - i) && wordOf[j]! == w do
      j := j + 1
    pieces := pieces.push ⟨i, im, j - i, w⟩
    if !dict.contains w then dict := dict.push w
    i := j
  return ⟨true, "ok", V, rawSum, pieces, dict⟩

structure IetPiece where
  dom : Nat
  img : Nat
  w : Nat
  word : List Nat
  deriving Repr, BEq, Inhabited

/-- Initial run-IET pieces in `F`-order: `dom = lfst_j`, `img = s_j`, `word = [F[lfst_j]] = [byte_j]`. -/
def initialIetPieces (L : Array Nat) : Array IetPiece := Id.run do
  let runs := toRuns L
  let mut maxB := 0
  for r in runs do
    if r.byte > maxB then maxB := r.byte
  let mut cnt := Array.replicate (maxB + 1) 0
  for r in runs do
    cnt := cnt.set! r.byte (cnt[r.byte]! + r.len)
  let mut off := Array.replicate (maxB + 1) 0
  let mut acc := 0
  for b in [0:(maxB + 1)] do
    off := off.set! b acc
    acc := acc + cnt[b]!
  let mut pieces : Array IetPiece := #[]
  for r in runs do
    let d := off[r.byte]!
    off := off.set! r.byte (d + r.len)
    pieces := pieces.push ⟨d, r.start, r.len, [r.byte]⟩
  return pieces.qsort (fun a b => a.dom < b.dom)

/-- Eliminate `[lo, hi)` (a contiguous non-`X` row interval) from the current `WordIET`
    by two-pointer linear merge of incoming `bot` pieces and outgoing `top` pieces. -/
def eliminateBucket (pieces : Array IetPiece) (lo hi : Nat) : Option (Array IetPiece) := Id.run do
  if lo >= hi then return some pieces
  let mut outB : Array IetPiece := #[]
  let mut rest : Array IetPiece := #[]
  for pc in pieces do
    let pLo := pc.dom
    let pHi := pc.dom + pc.w
    if pHi <= lo || pLo >= hi then
      rest := rest.push pc
    else
      if pLo < lo then rest := rest.push ⟨pLo, pc.img, lo - pLo, pc.word⟩
      let cLo := max pLo lo
      let cHi := min pHi hi
      outB := outB.push ⟨cLo, pc.img + (cLo - pLo), cHi - cLo, pc.word⟩
      if pHi > hi then rest := rest.push ⟨hi, pc.img + (hi - pLo), pHi - hi, pc.word⟩
  outB := outB.qsort (fun a b => a.dom < b.dom)
  let mut done : Array IetPiece := #[]
  let mut queue : Array IetPiece := #[]
  for pc in rest do
    let iLo := pc.img
    let iHi := pc.img + pc.w
    if iHi <= lo || iLo >= hi then
      done := done.push pc
    else
      if iLo < lo then done := done.push ⟨pc.dom, iLo, lo - iLo, pc.word⟩
      let cLo := max iLo lo
      let cHi := min iHi hi
      queue := queue.push ⟨pc.dom + (cLo - iLo), cLo, cHi - cLo, pc.word⟩
      if iHi > hi then done := done.push ⟨pc.dom + (hi - iLo), hi, iHi - hi, pc.word⟩
  let width := hi - lo
  let mut iters := 0
  while !queue.isEmpty do
    iters := iters + 1
    if iters > width + 1 then return none
    queue := queue.qsort (fun a b => a.img < b.img)
    let mut nextQ : Array IetPiece := #[]
    let mut j := 0
    for inc in queue do
      let mut iLo := inc.img
      let iHi := inc.img + inc.w
      let mut dCur := inc.dom
      while j < outB.size && (outB[j]!).dom + (outB[j]!).w <= iLo do
        j := j + 1
      let mut k := j
      while iLo < iHi do
        let ob : IetPiece := outB[k]!
        let segHi := min iHi (ob.dom + ob.w)
        let segW := segHi - iLo
        let newImg := ob.img + (iLo - ob.dom)
        let merged : IetPiece := ⟨dCur, newImg, segW, inc.word ++ ob.word⟩
        if newImg + segW <= lo || newImg >= hi then
          done := done.push merged
        else
          if newImg < lo then
            done := done.push ⟨dCur, newImg, lo - newImg, merged.word⟩
          let sLo := max newImg lo
          let sHi := min (newImg + segW) hi
          nextQ := nextQ.push ⟨dCur + (sLo - newImg), sLo, sHi - sLo, merged.word⟩
          if newImg + segW > hi then
            done := done.push ⟨dCur + (hi - newImg), hi, newImg + segW - hi, merged.word⟩
        dCur := dCur + segW
        iLo := segHi
        if segHi == ob.dom + ob.w then k := k + 1
    queue := nextQ
  return some (done.qsort (fun a b => a.dom < b.dom))

/-- Full executable Byte-Class Schur Complement SPI constructor.
    Note: `keep = isX` (row `i ∈ X` itself, NOT `LF(i)`!), because `dom` starts at `x ∈ X`
    and collects `[F[x], F[Ψ(x)], ..., F[Ψ^{k-1}(x)]]`! -/
def spiSchur (L : Array Nat) (p : Nat) (isSep : Nat → Bool) : Option (Array (Nat × Nat × List Nat)) := Id.run do
  let n := L.size
  if n == 0 || p >= n then return none
  let mut pcs := initialIetPieces L
  let mut isX := Array.replicate n false
  let mut xs : Array Nat := #[]
  for i in [0:n] do
    if i == p || isSep L[i]! then
      isX := isX.set! i true
      xs := xs.push i
  let mut lo := 0
  while lo < n do
    if isX[lo]! then
      lo := lo + 1
    else
      let mut hi := lo
      while hi < n && !isX[hi]! do
        hi := hi + 1
      match eliminateBucket pcs lo hi with
      | none => return none
      | some pcs' => pcs := pcs'
      lo := hi
  let mut xRank := Array.replicate n 0
  for xr in [0:xs.size] do
    xRank := xRank.set! xs[xr]! xr
  let mut pairs : Array (Nat × Nat × List Nat) := #[]
  for pc in pcs do
    for d in [0:pc.w] do
      let xDom := pc.dom + d
      let xImg := pc.img + d
      pairs := pairs.push (xRank[xDom]!, xRank[xImg]!, pc.word)
  return some (pairs.qsort (fun a b => a.1 < b.1))

def expandRef (r : SpiResult) : Array (Nat × Nat × List Nat) := Id.run do
  let mut out : Array (Nat × Nat × List Nat) := #[]
  for pc in r.pieces do
    for d in [0:pc.w] do
      out := out.push (pc.dom + d, pc.img + d, pc.word)
  return out

def bwtOf (T : Array Nat) : Array Nat × Nat := Id.run do
  let n := T.size
  let rots := (List.range n).toArray.qsort (fun a b => Id.run do
    for k in [0:n] do
      let ta := T[(a + k) % n]!
      let tb := T[(b + k) % n]!
      if ta != tb then return ta < tb
    return a < b)
  let mut L := Array.replicate n 0
  let mut p := 0
  for i in [0:n] do
    let s := rots[i]!
    if s == 0 then p := i
    L := L.set! i T[(s + n - 1) % n]!
  return (L, p)

def strBytes (s : String) : Array Nat :=
  (s.toUTF8.data.toList.map UInt8.toNat).toArray

def verifyBlock (name : String) (T : Array Nat) (isSep : Nat → Bool) : IO Unit := do
  let (L, p) := bwtOf T
  let ref := spiReference L p isSep
  let sch := spiSchur L p isSep
  let okSch := match sch with
    | some s => s == expandRef ref
    | none => false
  let okSpell := if !ref.ok then false else Id.run do
    let mut cur := 0
    let mut xr := 0
    for i in [0:L.size] do
      if i == p then cur := xr
      if i == p || isSep L[i]! then xr := xr + 1
    let mut spelled : List Nat := []
    let refFlat := expandRef ref
    for _ in [0:ref.V] do
      let (_, nxt, w) := refFlat[cur]!
      spelled := spelled ++ w
      cur := nxt
    return spelled == T.toList
  IO.println s!"[{name}] n={T.size} V={ref.V} pieces={ref.pieces.size} dict={ref.dict.size} ref={ref.ok} reason={ref.reason} spell_eq_T={okSpell} schur_eq_ref={okSch}"

#eval do
  let comma := fun b => b == ','.toNat
  verifyBlock "json" (strBytes "{\"a\":1,\"b\":2,\"a\":1,\"c\":3},") comma
  verifyBlock "english" (strBytes "to be or not to be, that is the question.") comma
  verifyBlock "absent_sep" (strBytes "banana") comma
  -- Periodic strings have non-single-cycle raw BWT (bzip2 RLE1 prevents all_a/all_sep >= 5)
  verifyBlock "all_sep_raw_periodic" (strBytes ",,,,,,") comma
  verifyBlock "all_sep_rle1" #[','.toNat, ','.toNat, ','.toNat, ','.toNat, 2] (fun b => b == ','.toNat || b == 2)
  verifyBlock "one_nonsep" #[65] comma
  verifyBlock "one_sep" #[','.toNat] comma
  verifyBlock "all_a_raw_periodic" #[97, 97, 97, 97, 97, 97] comma
  verifyBlock "all_a_rle1" #[97, 97, 97, 97, 2] comma
  verifyBlock "binary" #[0, 255, 44, 0, 128, 44, 255, 0, 1, 44, 255, 44] comma
  verifyBlock "rle1_cross_sep" (strBytes ",,,,X,a") comma
  let (lWrap, pWrap) := bwtOf (strBytes "ab,a")
  let rWrap := spiReference lWrap pWrap comma
  IO.println s!"[wrap_prefix] words={rWrap.dict.toList} ok={rWrap.ok}"
  let rM1 := spiReference #[1, 0, 2] 2 (fun b => b == 2)
  IO.println s!"[multi_no_sep_stray] ok={rM1.ok} reason={rM1.reason} V={rM1.V} rawSum={rM1.rawSum}"
  let rM2 := spiReference #[1, 0, 2] 2 (fun b => b == 0)
  IO.println s!"[multi_with_sep_stray] ok={rM2.ok} reason={rM2.reason} V={rM2.V} rawSum={rM2.rawSum}"
  let rE := spiReference #[] 0 comma
  let rO := spiReference #[65, 66] 5 comma
  IO.println s!"[empty] ok={rE.ok} reason={rE.reason}; [oob] ok={rO.ok} reason={rO.reason}"
  -- Verify F-bucket coordinate isomorphism on json block directly!
  let (lj, _) := bwtOf (strBytes "{\"a\":1,\"b\":2,\"a\":1,\"c\":3},")
  let psij := psiArray lj
  let mut lfArr := Array.replicate lj.size 0
  for i in [0:lj.size] do lfArr := lfArr.set! psij[i]! i
  let cStart := (lj.toList.filter (· < ','.toNat)).length
  let mut isoOk := true
  let mut rank := 0
  for i in [0:lj.size] do
    if lj[i]! == ','.toNat then
      if lfArr[i]! != cStart + rank then isoOk := false
      rank := rank + 1
  IO.println s!"[f_bucket_iso] ok={isoOk} count_comma={rank} cStart={cStart}"

end Executable

#print axioms lf_lt_lf_iff
#print axioms lf_injective
#print axioms lf_run_translate
#print axioms lf_mem_bucket
#print axioms lf_mono_on_sep
#print axioms lf_sub_bucketStart_eq_rank
#print axioms psi_iter_lt_of_same_prefix
#print axioms absent_sep_singleton
#print axioms elimChain_isFirstReturn
#print axioms elimChainWord_eq_rawWord
#print axioms singleCycle_exact_period
#print axioms common_refinement_bounds


/-! ## Reconciler's exhaustive fuzz of the executable semantics (appended to a copy; the checkpoint file is unchanged).
  (A) every text T over {a, b, ','} of length 1..7: BWT by `bwtOf`, then spiReference ok?, spelling == T?, and
      spiSchur == expandRef (per-element expansion);
  (B) every column L over {a, b, ','} of length 1..6 and every p < n (valid or not): when spiReference accepts,
      spiSchur must equal it; count acceptances and refusal reasons. -/
section Fuzz
open SPI

def allWords (alpha : List Nat) : Nat → List (List Nat)
  | 0 => [[]]
  | k + 1 => (allWords alpha k).flatMap (fun w => alpha.map (fun a => a :: w))

def spellOk (L : Array Nat) (p : Nat) (isSep : Nat → Bool) (ref : SpiResult) (T : List Nat) : Bool := Id.run do
  let mut cur := 0
  let mut xr := 0
  for i in [0:L.size] do
    if i == p then cur := xr
    if i == p || isSep L[i]! then xr := xr + 1
  let mut spelled : List Nat := []
  let refFlat := expandRef ref
  for _ in [0:ref.V] do
    let (_, nxt, w) := refFlat[cur]!
    spelled := spelled ++ w
    cur := nxt
  return spelled == T

#eval do
  let comma := fun b => b == 44
  let alpha := [97, 98, 44]
  let mut nT := 0; let mut refOk := 0; let mut spellGood := 0; let mut schurGood := 0; let mut refused := 0
  for k in [1:8] do
    for w in (allWords alpha k : List (List Nat)) do
      let T := List.toArray w
      let (L, p) := bwtOf T
      let ref := spiReference L p comma
      nT := nT + 1
      if ref.ok then
        refOk := refOk + 1
        if spellOk L p comma ref w then spellGood := spellGood + 1
        match spiSchur L p comma with
        | some s => if s == expandRef ref then schurGood := schurGood + 1
        | none => pure ()
      else refused := refused + 1
  IO.println s!"[fuzzA texts<=7] texts={nT} ref_ok={refOk} spell_eq_T={spellGood} schur_eq_ref={schurGood} refused(periodic)={refused}"
  let mut nL := 0; let mut acc := 0; let mut agree := 0; let mut rawMis := 0; let mut multi := 0; let mut other := 0
  for k in [1:7] do
    for w in (allWords alpha k : List (List Nat)) do
      let L := List.toArray w
      for p in [0:k] do
        nL := nL + 1
        let ref := spiReference L p comma
        if ref.ok then
          acc := acc + 1
          match spiSchur L p comma with
          | some s => if s == expandRef ref then agree := agree + 1
          | none => pure ()
        else if ref.reason == "raw_n_mismatch" then rawMis := rawMis + 1
        else if ref.reason == "multi_cycle_in_X" then multi := multi + 1
        else other := other + 1
  IO.println s!"[fuzzB columns<=6, all p] cases={nL} accepted={acc} schur_eq_ref_on_accepted={agree} raw_n_mismatch={rawMis} multi_cycle_in_X={multi} other={other}"

end Fuzz
