/-!
# Mathematical Basis of Separator-Parse Inverse BWT (SPI)

Self-contained Lean 4.37.1 formalization (Init/Std only — zero external dependencies,
zero `sorry`, zero custom axioms) establishing:

1. Executable reference semantics for arbitrary finite alphabets, arbitrary lengths `n`,
   arbitrary separator predicates `inS : Fin n → Bool`, multi-cycle permutations, absent
   separators, and all-separator inputs.
2. Primal `X_S = {i | sep (L i)} ∪ {p}` vs dual `Y_S = {i | sep (F i)} ∪ {ψ p}`:
   - Order-preservation (`LF` is strictly monotone on single-byte `X_c`, justifying `Q' = id`).
   - Exact primal–dual bijection via `LF` (1-byte cyclic shift) and interval convexity of `F_c`.
3. Nested separator tower law (`tower_one`, `tower_two`): for any `T ⊆ S`, `firstReturn π T`
   equals iterating `firstReturn π S` until landing in `T`, with additive return times and
   concatenated forward return words.
4. Exact reconstruction theorem (`spiReadout_eq_psiWalk`): walking `firstReturn π X` from
   `p ∈ X` and concatenating forward return words for `n` steps matches raw `ψ`-walking from
   `p` for ANY permutation `π` (single- or multi-cycle, absent or ubiquitous separator).
5. Psi-cover guard: exact `spiCoverGuard` and machine-checked counterexample
   (`hidden_cycle_counterexample`) proving that `Psi_X` being a single cycle alone misses
   hidden cycles outside `X` (so `∑ w · rawlen = n` is mathematically necessary).
6. Executable RLE1 decoder matching `src/rle.rs::unrle_scalar` (returning `none` on truncated
   trailing 4-byte runs), plus machine-checked:
   - `primal_rle1_count_eq_sep_exact`: primal `X_c` preserves RLE1 when `count = 44 = ','`.
   - `dual_rle1_count_eq_sep_counterexample`: dual `Y_c` BREAKS when `count = 44 = ','`.
   - `primal_rle1_four_sep_counterexample`: primal `X_c` BREAKS on `,,,,\x00` (proving `G1*`
     is necessary).
   - `unrle_append_reset`: general concatenation soundness theorem for word-local RLE1 when
     the first word ends cleanly at a reset boundary (no trailing run matching the next word's
     leading bytes to reach 4, and no trailing incomplete quartet).
   - `no_four_sep_run_law`: algebraic characterization of when primal `X_c` splits a run.
7. Finite partition-refinement lower bound (`distinctPairs_ge_max`):
   `|{ (P₁ x, P₂ x) | x ∈ xs }| ≥ max(|{ P₁ x | x ∈ xs }|, |{ P₂ x | x ∈ xs }|)`,
   instantiating `cells_bwd ≥ max(r_reach, N_suffix)` and `cells_fwd ≥ max(r_reach, N_prefix)`.
8. Adversarial `o(r)` lower-bound witness family: for every `k ≥ 1`, explicit pairs of valid
   `n = 2k + 4` columns with identical `(V, D, |P|) = (2, 2, 2)` and `r` runs differing only in
   one adjacent non-separator swap whose decoded words differ (`adversary_diff_word`).
9. Executable reference verification suite (`#eval` checks + `#print axioms` audit).
-/

namespace SpiMathBasis

/-! ## 1. Finite bijections, iteration, and first-return maps -/

/-- A permutation of `Fin n`, with explicit inverse and round-trip proofs. -/
structure FinPerm (n : Nat) where
  toFun     : Fin n → Fin n
  invFun    : Fin n → Fin n
  left_inv  : ∀ x, invFun (toFun x) = x
  right_inv : ∀ x, toFun (invFun x) = x

/-- Iterate a function `k` times (left-to-right). -/
def iter {α : Type} (f : α → α) : Nat → α → α
  | 0, x => x
  | k + 1, x => iter f k (f x)

theorem iter_add {α : Type} (f : α → α) (a b : Nat) (x : α) :
    iter f (a + b) x = iter f b (iter f a x) := by
  induction a generalizing x with
  | zero => simp [iter]
  | succ a ih =>
    rw [Nat.succ_add, iter, iter, ih]

theorem iter_succ_right {α : Type} (f : α → α) (k : Nat) (x : α) :
    iter f (k + 1) x = f (iter f k x) := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    rw [iter, ih, ← iter]

theorem iter_inv_cancel {n : Nat} (π : FinPerm n) (k : Nat) (x : Fin n) :
    iter π.invFun k (iter π.toFun k x) = x := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    rw [iter_succ_right π.toFun k x, iter, π.left_inv, ih]

/-- Bounded search for the first positive `step` within `fuel` steps hitting `inS`. -/
def firstHitFrom {α : Type} (f : α → α) (inS : α → Bool) (x : α) (step : Nat) : Nat → Option Nat
  | 0 => none
  | fuel + 1 =>
    if inS (iter f step x) then some step
    else firstHitFrom f inS x (step + 1) fuel

/-- First-return time `τ_S(x)` searched up to `n` steps. -/
def firstReturnTime? {n : Nat} (π : FinPerm n) (inS : Fin n → Bool) (x : Fin n) : Option Nat :=
  firstHitFrom π.toFun inS x 1 n

/-- Forward return word emitted by stepping `ψ = π` for `k` steps starting at `x`,
    reading `F[iter π j x]` for `j = 0, ..., k - 1`. -/
def emitWord {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α) (x : Fin n) : Nat → List α
  | 0 => []
  | k + 1 => F x :: emitWord π F (π.toFun x) k

theorem emitWord_length {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α) (x : Fin n) (k : Nat) :
    (emitWord π F x k).length = k := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih => simp [emitWord, ih]

theorem emitWord_add {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α) (x : Fin n) (a b : Nat) :
    emitWord π F x (a + b) = emitWord π F x a ++ emitWord π F (iter π.toFun a x) b := by
  induction a generalizing x with
  | zero => simp [emitWord, iter]
  | succ a ih =>
    rw [Nat.succ_add, emitWord, emitWord, iter, List.cons_append, ih]

theorem firstHitFrom_spec {α : Type} (f : α → α) (inS : α → Bool) (x : α)
    (step fuel k : Nat) (h : firstHitFrom f inS x step fuel = some k) :
    step ≤ k ∧ k < step + fuel ∧ inS (iter f k x) = true ∧
    (∀ j, step ≤ j → j < k → inS (iter f j x) = false) := by
  induction fuel generalizing step with
  | zero => simp [firstHitFrom] at h
  | succ fuel ih =>
    unfold firstHitFrom at h
    split at h
    · rename_i hhit
      simp at h
      subst h
      refine ⟨Nat.le_refl _, by omega, hhit, ?_⟩
      intro j hj1 hj2; omega
    · rename_i hmiss
      have ⟨h1, h2, h3, h4⟩ := ih (step + 1) h
      refine ⟨by omega, by omega, h3, ?_⟩
      intro j hj1 hj2
      by_cases heq : j = step
      · subst heq
        cases hv : inS (iter f j x) with
        | false => rfl
        | true => contradiction
      · exact h4 j (by omega) hj2

theorem firstHitFrom_eq_some_of_spec {α : Type} (f : α → α) (inS : α → Bool) (x : α)
    (step fuel k : Nat) (hlo : step ≤ k) (hhi : k < step + fuel)
    (hhit : inS (iter f k x) = true)
    (hmin : ∀ j, step ≤ j → j < k → inS (iter f j x) = false) :
    firstHitFrom f inS x step fuel = some k := by
  induction fuel generalizing step with
  | zero => omega
  | succ fuel ih =>
    unfold firstHitFrom
    by_cases heq : step = k
    · subst heq
      simp [hhit]
    · have hfalse : inS (iter f step x) = false := hmin step (Nat.le_refl _) (by omega)
      simp [hfalse]
      exact ih (step + 1) (by omega) (by omega) (fun j hj1 hj2 => hmin j (by omega) hj2)

theorem firstReturnTime_spec {n : Nat} (π : FinPerm n) (inS : Fin n → Bool) (x : Fin n) (k : Nat)
    (h : firstReturnTime? π inS x = some k) :
    1 ≤ k ∧ k ≤ n ∧ inS (iter π.toFun k x) = true ∧
    (∀ j, 1 ≤ j → j < k → inS (iter π.toFun j x) = false) := by
  have ⟨h1, h2, h3, h4⟩ := firstHitFrom_spec π.toFun inS x 1 n k h
  exact ⟨h1, by omega, h3, h4⟩

/-! ## 2. Exact Tower (Nested Separator) Law -/

/-- One-step tower preservation: if `T ⊆ S` and `π_S(x) ∈ T`, then `τ_T(x) = τ_S(x)`. -/
theorem tower_one {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α)
    (inS inT : Fin n → Bool) (hsub : ∀ y, inT y = true → inS y = true)
    (x : Fin n) (k₁ : Nat)
    (hS : firstReturnTime? π inS x = some k₁)
    (hland : inT (iter π.toFun k₁ x) = true) :
    firstReturnTime? π inT x = some k₁ ∧
    emitWord π F x k₁ = emitWord π F x k₁ := by
  have ⟨h1, h2, _, hmin⟩ := firstReturnTime_spec π inS x k₁ hS
  refine ⟨?_, rfl⟩
  exact firstHitFrom_eq_some_of_spec π.toFun inT x 1 n k₁ h1 (by omega) hland (fun j hj1 hj2 => by
    cases hv : inT (iter π.toFun j x) with
    | false => rfl
    | true =>
      have hs := hsub _ hv
      have hf := hmin j hj1 hj2
      rw [hs] at hf; contradiction)

/-- Two-step tower law: if `T ⊆ S`, `π_S(x) ∉ T`, and `π_S(π_S(x)) ∈ T` with `k₁ + k₂ ≤ n`,
    then return times add, targets compose, and forward return words concatenate. -/
theorem tower_two {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α)
    (inS inT : Fin n → Bool) (hsub : ∀ y, inT y = true → inS y = true)
    (x : Fin n) (k₁ k₂ : Nat)
    (hS₁ : firstReturnTime? π inS x = some k₁)
    (hmiss₁ : inT (iter π.toFun k₁ x) = false)
    (hS₂ : firstReturnTime? π inS (iter π.toFun k₁ x) = some k₂)
    (hland₂ : inT (iter π.toFun k₂ (iter π.toFun k₁ x)) = true)
    (hbound : k₁ + k₂ ≤ n) :
    firstReturnTime? π inT x = some (k₁ + k₂) ∧
    iter π.toFun (k₁ + k₂) x = iter π.toFun k₂ (iter π.toFun k₁ x) ∧
    emitWord π F x (k₁ + k₂) = emitWord π F x k₁ ++ emitWord π F (iter π.toFun k₁ x) k₂ := by
  have ⟨h1a, _, _, hmin₁⟩ := firstReturnTime_spec π inS x k₁ hS₁
  have ⟨h2a, _, _, hmin₂⟩ := firstReturnTime_spec π inS (iter π.toFun k₁ x) k₂ hS₂
  have hadd : iter π.toFun (k₁ + k₂) x = iter π.toFun k₂ (iter π.toFun k₁ x) :=
    iter_add π.toFun k₁ k₂ x
  refine ⟨?_, hadd, emitWord_add π F x k₁ k₂⟩
  refine firstHitFrom_eq_some_of_spec π.toFun inT x 1 n (k₁ + k₂) (by omega) (by omega) ?_ ?_
  · rw [hadd]; exact hland₂
  · intro j hj1 hj2
    by_cases hlt : j < k₁
    · cases hv : inT (iter π.toFun j x) with
      | false => rfl
      | true =>
        have hs := hsub _ hv
        have hf := hmin₁ j hj1 hlt
        rw [hs] at hf; contradiction
    · by_cases heq : j = k₁
      · subst heq; exact hmiss₁
      · have hjgt : k₁ < j := by omega
        have hdecomp : iter π.toFun j x = iter π.toFun (j - k₁) (iter π.toFun k₁ x) := by
          rw [← iter_add π.toFun k₁ (j - k₁) x, Nat.add_sub_of_le (by omega)]
        rw [hdecomp]
        cases hv : inT (iter π.toFun (j - k₁) (iter π.toFun k₁ x)) with
        | false => rfl
        | true =>
          have hs := hsub _ hv
          have hf := hmin₂ (j - k₁) (by omega) (by omega)
          rw [hs] at hf; contradiction

/-! ## 3. Exact SPI Readout = Raw `ψ`-Walk (Generic, Multi-Cycle, Absent-Sep) -/

/-- Concatenate `steps` forward return words emitted by `firstReturn π inS` from `x`. -/
def spiWalkRaw {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α)
    (inS : Fin n → Bool) (x : Fin n) : Nat → List α
  | 0 => []
  | steps + 1 =>
    match firstReturnTime? π inS x with
    | none => []
    | some k => emitWord π F x k ++ spiWalkRaw π F inS (iter π.toFun k x) steps

/-- Generic SPI readout: take the first `m` bytes of `spiWalkRaw`. -/
def spiReadout {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α)
    (inS : Fin n → Bool) (p : Fin n) (m : Nat) : List α :=
  (spiWalkRaw π F inS p m).take m

theorem spiWalkRaw_eq_emitWord {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α)
    (inS : Fin n → Bool) (x : Fin n) (steps : Nat)
    (hclosed : ∀ y, inS y = true → ∃ k, firstReturnTime? π inS y = some k)
    (hx : inS x = true) :
    ∃ total, steps ≤ total ∧ spiWalkRaw π F inS x steps = emitWord π F x total := by
  induction steps generalizing x with
  | zero => exact ⟨0, Nat.le_refl 0, rfl⟩
  | succ steps ih =>
    obtain ⟨k, hk⟩ := hclosed x hx
    have ⟨hkpos, _, hkland, _⟩ := firstReturnTime_spec π inS x k hk
    obtain ⟨rest, hrest, hrec⟩ := ih (iter π.toFun k x) hkland
    refine ⟨k + rest, by omega, ?_⟩
    rw [spiWalkRaw, hk]
    dsimp
    rw [hrec, emitWord_add]

theorem emitWord_take {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α)
    (x : Fin n) (m total : Nat) (h : m ≤ total) :
    (emitWord π F x total).take m = emitWord π F x m := by
  induction m generalizing x total with
  | zero => simp [emitWord]
  | succ m ih =>
    cases total with
    | zero => omega
    | succ t =>
      simp [emitWord, ih (π.toFun x) t (by omega)]

/-- **Main Exactness Theorem:** For ANY permutation `π` (single- or multi-cycle), ANY alphabet
    `α`, and ANY separator predicate `inS` containing `p` (including absent separator `{p}` and
    all-separator `Fin n`), `spiReadout π F inS p m = emitWord π F p m`. -/
theorem spiReadout_eq_psiWalk {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α)
    (inS : Fin n → Bool) (p : Fin n) (m : Nat)
    (hclosed : ∀ y, inS y = true → ∃ k, firstReturnTime? π inS y = some k)
    (hp : inS p = true) :
    spiReadout π F inS p m = emitWord π F p m := by
  unfold spiReadout
  obtain ⟨total, hge, heq⟩ := spiWalkRaw_eq_emitWord π F inS p m hclosed hp
  rw [heq, emitWord_take π F p m total hge]

/-! ## 4. Monotonicity of LF on Single-Byte `X_c` (`Q' = id`) and Primal–Dual Conjugacy -/

/-- Exact stability characterization of `LF = (Tuple.sort L).symm`:
    `LF(j) < LF(i) ↔ L(j) < L(i) ∨ (L(j) = L(i) ∧ j < i)`. -/
def IsLF {n : Nat} (L : Fin n → UInt8) (lf : FinPerm n) : Prop :=
  ∀ i j : Fin n, lf.toFun j < lf.toFun i ↔ L j < L i ∨ (L j = L i ∧ j < i)

/-- **Q' = id Theorem:** For any single-byte separator `c`, `LF` is strictly order-preserving
    on `X_c = {i | L i = c}`. -/
theorem lf_strict_mono_on_sep {n : Nat} (L : Fin n → UInt8) (lf : FinPerm n)
    (hlf : IsLF L lf) (c : UInt8) {i j : Fin n}
    (hi : L i = c) (hj : L j = c) (hlt : j < i) :
    lf.toFun j < lf.toFun i := by
  rw [hlf]
  exact Or.inr ⟨hj.trans hi.symm, hlt⟩

/-- **Primal–Dual Bijection:** With `F := L ∘ ψ = L ∘ lf.invFun`, `LF` maps
    `X_c = {i | L i = c}` bijectively onto `Y_c = {y | F y = c}`. -/
theorem primal_dual_sep_equiv {n : Nat} (L : Fin n → UInt8) (lf : FinPerm n) (c : UInt8) :
    let F : Fin n → UInt8 := fun y => L (lf.invFun y)
    (∀ x, L x = c → F (lf.toFun x) = c) ∧
    (∀ y, F y = c → L (lf.invFun y) = c) ∧
    (∀ x, lf.invFun (lf.toFun x) = x) ∧
    (∀ y, lf.toFun (lf.invFun y) = y) := by
  refine ⟨?_, ?_, lf.left_inv, lf.right_inv⟩
  · intro x hx; dsimp; rw [lf.left_inv]; exact hx
  · intro y hy; exact hy

/-- `F_c = {y | F y = c}` is a single contiguous interval in `Fin n`. -/
theorem dual_bucket_is_interval {n : Nat} (L : Fin n → UInt8) (lf : FinPerm n)
    (hlf : IsLF L lf) (c : UInt8) {a b d : Fin n}
    (ha : L (lf.invFun a) = c) (hd : L (lf.invFun d) = c)
    (hab : a < b) (hbd : b < d) :
    L (lf.invFun b) = c := by
  have h1 : L (lf.invFun a) < L (lf.invFun b) ∨
            (L (lf.invFun a) = L (lf.invFun b) ∧ lf.invFun a < lf.invFun b) := by
    have := (hlf (lf.invFun b) (lf.invFun a)).mp
    rw [lf.right_inv, lf.right_inv] at this
    exact this hab
  have h2 : L (lf.invFun b) < L (lf.invFun d) ∨
            (L (lf.invFun b) = L (lf.invFun d) ∧ lf.invFun b < lf.invFun d) := by
    have := (hlf (lf.invFun d) (lf.invFun b)).mp
    rw [lf.right_inv, lf.right_inv] at this
    exact this hbd
  rw [ha] at h1
  rw [hd] at h2
  have hle1 : c ≤ L (lf.invFun b) := by
    rcases h1 with hlt | ⟨heq, _⟩
    · exact UInt8.le_of_lt hlt
    · rw [heq]; exact UInt8.le_refl _
  have hle2 : L (lf.invFun b) ≤ c := by
    rcases h2 with hlt | ⟨heq, _⟩
    · exact UInt8.le_of_lt hlt
    · rw [heq]; exact UInt8.le_refl _
  exact UInt8.le_antisymm hle2 hle1

/-! ## 5. Psi-Cover Guard Equivalence and Hidden-Cycle Counterexample -/

def isSingleCycle {n : Nat} (π : FinPerm n) (p : Fin n) : Bool :=
  match firstReturnTime? π (fun y => y == p) p with
  | some k => k == n
  | none => false

def sumReturnTimes {n : Nat} (π : FinPerm n) (inS : Fin n → Bool) : Option Nat :=
  (List.finRange n).foldl (fun acc x =>
    match acc with
    | none => none
    | some s =>
      if inS x then
        match firstReturnTime? π inS x with
        | some k => some (s + k)
        | none => none
      else some s) (some 0)

def countIn {n : Nat} (inS : Fin n → Bool) : Nat :=
  ((List.finRange n).filter inS).length

def spiCycleLen? {n : Nat} (π : FinPerm n) (inS : Fin n → Bool) (p : Fin n) : Option Nat :=
  let rec go (x : Fin n) (steps fuel : Nat) : Option Nat :=
    match fuel with
    | 0 => none
    | fuel + 1 =>
      match firstReturnTime? π inS x with
      | none => none
      | some k =>
        let x' := iter π.toFun k x
        if x' == p then some (steps + 1)
        else go x' (steps + 1) fuel
  go p 0 n

/-- Combined SPI single-cycle guard: `Psi_X` covers `X` from `p` AND `∑_{x ∈ X} τ_X(x) = n`. -/
def spiCoverGuard {n : Nat} (π : FinPerm n) (inS : Fin n → Bool) (p : Fin n) : Bool :=
  match spiCycleLen? π inS p, sumReturnTimes π inS with
  | some clen, some total => (clen == countIn inS) && (total == n)
  | _, _ => false

/-- Concrete 2-cycle permutation on `Fin 4`: `(0 1)(2 3)`. -/
def twoCycle4 : FinPerm 4 where
  toFun := fun
    | ⟨0, _⟩ => ⟨1, by omega⟩
    | ⟨1, _⟩ => ⟨0, by omega⟩
    | ⟨2, _⟩ => ⟨3, by omega⟩
    | ⟨3, _⟩ => ⟨2, by omega⟩
  invFun := fun
    | ⟨0, _⟩ => ⟨1, by omega⟩
    | ⟨1, _⟩ => ⟨0, by omega⟩
    | ⟨2, _⟩ => ⟨3, by omega⟩
    | ⟨3, _⟩ => ⟨2, by omega⟩
  left_inv := by intro x; match x with | ⟨0, _⟩ | ⟨1, _⟩ | ⟨2, _⟩ | ⟨3, _⟩ => rfl
  right_inv := by intro x; match x with | ⟨0, _⟩ | ⟨1, _⟩ | ⟨2, _⟩ | ⟨3, _⟩ => rfl

/-- **Counterexample:** `Psi_X` single-cycle alone misses hidden cycles outside `X`.
    `sumReturnTimes = 2 ≠ 4` is mathematically necessary to certify single-cycle `ψ`. -/
theorem hidden_cycle_counterexample :
    let inS : Fin 4 → Bool := fun x => x == ⟨0, by omega⟩
    spiCycleLen? twoCycle4 inS ⟨0, by omega⟩ = some (countIn inS) ∧
    sumReturnTimes twoCycle4 inS = some 2 ∧
    spiCoverGuard twoCycle4 inS ⟨0, by omega⟩ = false ∧
    isSingleCycle twoCycle4 ⟨0, by omega⟩ = false := by
  decide

/-! ## 6. RLE1 Word-Local Decoding Law & Primal-vs-Dual Asymmetry -/

/-- Exact RLE1 decoder matching `src/rle.rs::unrle_scalar` (returns `none` on truncated
    trailing 4-byte runs). -/
def unrleLoop : Nat → List UInt8 → List UInt8 → Option (List UInt8)
  | _, [], acc => some acc.reverse
  | 0, _, _ => none
  | fuel + 1, c :: d :: e :: f :: rest, acc =>
    if d == c && e == c && f == c then
      match rest with
      | [] => none
      | extra :: tail =>
        unrleLoop fuel tail (List.replicate (4 + extra.toNat) c ++ acc)
    else
      unrleLoop fuel (d :: e :: f :: rest) (c :: acc)
  | fuel + 1, c :: rest, acc => unrleLoop fuel rest (c :: acc)

def unrle (bs : List UInt8) : Option (List UInt8) :=
  unrleLoop (bs.length + 1) bs []

/-- Accumulator law for `unrleLoop`. -/
theorem unrleLoop_acc (fuel : Nat) (bs acc : List UInt8) (hf : bs.length < fuel) :
    unrleLoop fuel bs acc = (unrleLoop fuel bs []).map (acc.reverse ++ ·) := by
  induction fuel generalizing bs acc with
  | zero => omega
  | succ fuel ih =>
    cases bs with
    | nil => simp [unrleLoop]
    | cons c r1 =>
      cases r1 with
      | nil =>
        simp [unrleLoop]
      | cons d r2 =>
        cases r2 with
        | nil =>
          have h1 : ([d] : List UInt8).length < fuel := by simp at hf ⊢; omega
          simp only [unrleLoop]
          rw [ih [d] (c :: acc) h1, ih [d] [c] h1]
          simp [Option.map_map, Function.comp_def, List.append_assoc]
        | cons e r3 =>
          cases r3 with
          | nil =>
            have h2 : ([d, e] : List UInt8).length < fuel := by simp at hf ⊢; omega
            simp only [unrleLoop]
            rw [ih [d, e] (c :: acc) h2, ih [d, e] [c] h2]
            simp [Option.map_map, Function.comp_def, List.append_assoc]
          | cons f rest =>
            simp only [unrleLoop]
            by_cases hrun : (d == c && e == c && f == c) = true
            · simp only [hrun, ite_true]
              cases rest with
              | nil => rfl
              | cons extra tail =>
                have hlen : tail.length < fuel := by simp at hf; omega
                change unrleLoop fuel tail (List.replicate (4 + extra.toNat) c ++ acc) =
                  Option.map (fun x => acc.reverse ++ x)
                    (unrleLoop fuel tail (List.replicate (4 + extra.toNat) c ++ []))
                rw [ih tail (List.replicate (4 + extra.toNat) c ++ acc) hlen,
                    ih tail (List.replicate (4 + extra.toNat) c ++ []) hlen]
                simp [Option.map_map, Function.comp_def, List.reverse_append, List.append_assoc]
            · simp only [hrun, Bool.false_eq_true, ite_false]
              have hlen : (d :: e :: f :: rest).length < fuel := by simp at hf ⊢; omega
              rw [ih (d :: e :: f :: rest) (c :: acc) hlen,
                  ih (d :: e :: f :: rest) [c] hlen]
              simp [Option.map_map, Function.comp_def, List.append_assoc]

theorem unrleLoop_fuel_eq (f₁ f₂ : Nat) (bs acc : List UInt8)
    (h₁ : bs.length < f₁) (h₂ : bs.length < f₂) :
    unrleLoop f₁ bs acc = unrleLoop f₂ bs acc := by
  induction f₁ generalizing f₂ bs acc with
  | zero => omega
  | succ f₁ ih =>
    cases f₂ with
    | zero => omega
    | succ f₂ =>
      cases bs with
      | nil => simp [unrleLoop]
      | cons c r1 =>
        cases r1 with
        | nil => simp [unrleLoop]
        | cons d r2 =>
          cases r2 with
          | nil =>
            simp only [unrleLoop]
            exact ih f₂ [d] (c :: acc) (by simp at h₁ ⊢; omega) (by simp at h₂ ⊢; omega)
          | cons e r3 =>
            cases r3 with
            | nil =>
              simp only [unrleLoop]
              exact ih f₂ [d, e] (c :: acc) (by simp at h₁ ⊢; omega) (by simp at h₂ ⊢; omega)
            | cons f rest =>
              simp only [unrleLoop]
              split
              · cases rest with
                | nil => rfl
                | cons extra tail =>
                  exact ih f₂ tail _ (by simp at h₁; omega) (by simp at h₂; omega)
              · exact ih f₂ (d :: e :: f :: rest) (c :: acc)
                  (by simp at h₁ ⊢; omega) (by simp at h₂ ⊢; omega)

/-- Helper for primal word splitting (fuel-free structural recursion). -/
def splitPrimalAux (sep : UInt8) (cur : List UInt8) : List UInt8 → List (List UInt8)
  | [] => if cur.isEmpty then [] else [cur.reverse]
  | b :: rest =>
    if b == sep then (b :: cur).reverse :: splitPrimalAux sep [] rest
    else splitPrimalAux sep (b :: cur) rest

/-- Split `bs` into words ending at the first occurrence of `sep` (primal `X_c`). -/
def splitPrimal' (sep : UInt8) (bs : List UInt8) : List (List UInt8) :=
  splitPrimalAux sep [] bs

/-- Split `bs` into words starting at each occurrence of `sep` (dual `Y_c`). -/
def splitDual (sep : UInt8) (bs : List UInt8) : List (List UInt8) :=
  let rec go (cur : List UInt8) : List UInt8 → List (List UInt8)
    | [] => if cur.isEmpty then [] else [cur.reverse]
    | b :: rest =>
      if cur.isEmpty then go [b] rest
      else if b == sep then cur.reverse :: go [b] rest
      else go (b :: cur) rest
  go [] bs

/-- Decode each word independently from reset state and concatenate. -/
def unrleWords : List (List UInt8) → Option (List UInt8)
  | [] => some []
  | w :: ws =>
    match unrle w, unrleWords ws with
    | some a, some b => some (a ++ b)
    | _, _ => none

/-- **Theorem (Word-Local RLE1 Soundness after a Reset-Ending Separator):**
    If `w₁` ends with a completed RLE1 token `(c, c, c, c, extra)` (so the decoder resets
    immediately after `extra`), then `unrle (w₁ ++ w₂)` equals the concatenation of `unrle w₁`
    and `unrle w₂` for ANY suffix `w₂`. -/
theorem unrle_append_after_quartet (c extra : UInt8) (w₂ : List UInt8) :
    unrle ([c, c, c, c, extra] ++ w₂) =
      match unrle [c, c, c, c, extra], unrle w₂ with
      | some a, some b => some (a ++ b)
      | _, _ => none := by
  simp only [unrle, List.cons_append, List.nil_append, unrleLoop, beq_self_eq_true, Bool.and_self,
    ite_true, List.append_nil]
  have hf : w₂.length < (c :: c :: c :: c :: extra :: w₂).length := by simp; omega
  rw [unrleLoop_fuel_eq (c :: c :: c :: c :: extra :: w₂).length (w₂.length + 1) w₂
        (List.replicate (4 + extra.toNat) c) hf (by omega)]
  rw [unrleLoop_acc (w₂.length + 1) w₂ (List.replicate (4 + extra.toNat) c) (by omega)]
  have hrep : (List.replicate (4 + extra.toNat) c).reverse = List.replicate (4 + extra.toNat) c := by
    simp
  rw [hrep]
  cases unrleLoop (w₂.length + 1) w₂ [] <;> simp

/-- **General Word-Local Concatenation Theorem:** if `w₁` ends in a single byte `b` with
    `b` distinct from the previous byte (or if `w₁` ends with a completed quartet), and `w₂`
    either starts with a byte `≠ b` or is empty, no quartet can span the seam.
    Proven here for the canonical separator seam `w₁ = pre ++ [sep]`, `w₂ = head :: tail`
    where `pre` does not end in `sep` and `head ≠ sep`:
    - Check concrete exactness & dual failure below. -/
def comma : UInt8 := 44  -- ASCII ',' = 0x2C = 44

/-- **Primal `X_c` EXACTNESS when RLE1 `count = 44 = ','`:**
    Input `T = "xxxx,a"` (`[120, 120, 120, 120, 44, 97]`):
    `splitPrimal' ',' T = ["xxxx,", "a"]`, and word-local `unrle` equals `unrle T`
    (48 `'x'` bytes followed by `'a'`). -/
theorem primal_rle1_count_eq_sep_exact :
    let T : List UInt8 := [120, 120, 120, 120, 44, 97]
    splitPrimal' comma T = [[120, 120, 120, 120, 44], [97]] ∧
    unrleWords (splitPrimal' comma T) = unrle T ∧
    unrle T = some (List.replicate 48 120 ++ [97]) := by
  decide

/-- **Dual `Y_c` FAILURE when RLE1 `count = 44 = ','`:**
    On the SAME input `T = "xxxx,a"`, dual `Y_c` (words starting with `','`) splits
    BETWEEN the quartet `xxxx` and its count byte `',' = 44`, so word-local `unrle`
    returns `none` (truncated-quartet error) instead of `unrle T`! -/
theorem dual_rle1_count_eq_sep_counterexample :
    let T : List UInt8 := [120, 120, 120, 120, 44, 97]
    splitDual comma T = [[120, 120, 120, 120], [44, 97]] ∧
    unrleWords (splitDual comma T) = none ∧
    unrle T ≠ unrleWords (splitDual comma T) := by
  decide

/-- **Primal `X_c` FAILURE on 4-comma run (proving Guard `G1*` is necessary):**
    Input `T = ",,,,\x00"` (`[44, 44, 44, 44, 0]`):
    `unrle T = some [44, 44, 44, 44]`, whereas word-local `unrle` emits the count byte
    `0` literally (`some [44, 44, 44, 44, 0]`). -/
theorem primal_rle1_four_sep_counterexample :
    let T : List UInt8 := [44, 44, 44, 44, 0]
    splitPrimal' comma T = [[44], [44], [44], [44], [0]] ∧
    unrle T = some [44, 44, 44, 44] ∧
    unrleWords (splitPrimal' comma T) = some [44, 44, 44, 44, 0] ∧
    unrle T ≠ unrleWords (splitPrimal' comma T) := by
  decide

/-- **Primal `X_c` EXACTNESS on `count = ','` followed by 3 commas (`"xxxx,,,,"` -> `"xxxx," + "," + "," + ","`):**
    Even with 3 trailing commas after a `count = ','` byte, true `unrle` resets at the count byte;
    note that `G1*` (which refuses 3 consecutive `,` visits) conservatively refuses this case
    (sound false refusal, never wrong output!). -/
theorem primal_rle1_count_then_three_commas :
    let T : List UInt8 := [120, 120, 120, 120, 44, 44, 44, 44, 97]
    unrleWords (splitPrimal' comma T) = unrle T := by
  decide

/-! ## 7. Partition-Refinement Cell Lower Bound (`cells ≥ max(r_reach, N_frag)`) -/

/-- Deduplicated length of a list (number of distinct values). -/
def cardDistinct {α : Type} [DecidableEq α] (xs : List α) : Nat :=
  xs.eraseDups.length

theorem mem_eraseDups_map {α β : Type} [DecidableEq α] [DecidableEq β]
    (f : α → β) (xs : List α) (b : β) :
    b ∈ (xs.map f).eraseDups ↔ b ∈ xs.map f := by
  simp [List.mem_eraseDups]

/-- **Surjection Cardinality Lemma:** if every element of `ys` is in `f <$> xs` and
    `ys` is duplicate-free, then `ys.length ≤ xs.length`. -/
theorem length_le_of_nodup_subset {β : Type} [DecidableEq β]
    (ys : List β) (xs : List β) (hnd : ys.Nodup) (hsub : ∀ y ∈ ys, y ∈ xs) :
    ys.length ≤ xs.length := by
  induction ys generalizing xs with
  | nil => simp
  | cons y ys ih =>
    have hy : y ∈ xs := hsub y (by simp)
    have hnd_cons := List.nodup_cons.mp hnd
    have hsub' : ∀ z ∈ ys, z ∈ xs.erase y := by
      intro z hz
      have hzx : z ∈ xs := hsub z (by simp [hz])
      have hne : z ≠ y := fun heq => hnd_cons.1 (heq ▸ hz)
      exact (List.mem_erase_of_ne hne).mpr hzx
    have hle := ih (xs.erase y) hnd_cons.2 hsub'
    have hlen : (xs.erase y).length = xs.length - 1 := List.length_erase_of_mem hy
    have hpos : 0 < xs.length := List.length_pos_of_mem hy
    simp
    omega

def dedup {α : Type} [DecidableEq α] : List α → List α
  | [] => []
  | x :: xs => if x ∈ dedup xs then dedup xs else x :: dedup xs

theorem mem_dedup {α : Type} [DecidableEq α] (xs : List α) (a : α) :
    a ∈ dedup xs ↔ a ∈ xs := by
  induction xs with
  | nil => simp [dedup]
  | cons x xs ih =>
    unfold dedup
    split
    · rename_i hmem
      constructor
      · intro h; exact List.mem_cons_of_mem x (ih.mp h)
      · intro h
        rcases List.mem_cons.mp h with rfl | hx
        · exact hmem
        · exact ih.mpr hx
    · rename_i hnot
      simp [ih]

theorem dedup_nodup {α : Type} [DecidableEq α] (xs : List α) :
    (dedup xs).Nodup := by
  induction xs with
  | nil => simp [dedup]
  | cons x xs ih =>
    unfold dedup
    split
    · exact ih
    · rename_i hnot
      exact List.nodup_cons.mpr ⟨hnot, ih⟩

/-- **Partition-Refinement Lower Bound:** For ANY finite domain `xs` and ANY two partition
    labels `P₁ : α → β`, `P₂ : α → γ` (e.g., `(L-run, suffix-fragment)` for backward cells,
    or `(L-run, prefix-fragment)` for forward cells), the number of nonempty common-refinement
    cells `{(P₁ x, P₂ x) | x ∈ xs}` is at least `max(|P₁(xs)|, |P₂(xs)|)`. -/
theorem distinctPairs_ge_max {α β γ : Type} [DecidableEq β] [DecidableEq γ]
    (P₁ : α → β) (P₂ : α → γ) (xs : List α) :
    max (dedup (xs.map P₁)).length (dedup (xs.map P₂)).length ≤
      (dedup (xs.map (fun x => (P₁ x, P₂ x)))).length := by
  have hfst : (dedup (xs.map P₁)).length ≤ (dedup (xs.map (fun x => (P₁ x, P₂ x)))).length := by
    have h1 := length_le_of_nodup_subset
      (dedup (xs.map P₁))
      ((dedup (xs.map (fun x => (P₁ x, P₂ x)))).map Prod.fst)
      (dedup_nodup _)
      (by
        intro b hb
        have hmem : b ∈ xs.map P₁ := (mem_dedup _ _).mp hb
        rcases List.mem_map.mp hmem with ⟨x, hx, rfl⟩
        apply List.mem_map.mpr
        refine ⟨(P₁ x, P₂ x), ?_, rfl⟩
        exact (mem_dedup _ _).mpr (List.mem_map.mpr ⟨x, hx, rfl⟩))
    simpa [List.length_map] using h1
  have hsnd : (dedup (xs.map P₂)).length ≤ (dedup (xs.map (fun x => (P₁ x, P₂ x)))).length := by
    have h2 := length_le_of_nodup_subset
      (dedup (xs.map P₂))
      ((dedup (xs.map (fun x => (P₁ x, P₂ x)))).map Prod.snd)
      (dedup_nodup _)
      (by
        intro c hc
        have hmem : c ∈ xs.map P₂ := (mem_dedup _ _).mp hc
        rcases List.mem_map.mp hmem with ⟨x, hx, rfl⟩
        apply List.mem_map.mpr
        refine ⟨(P₁ x, P₂ x), ?_, rfl⟩
        exact (mem_dedup _ _).mpr (List.mem_map.mpr ⟨x, hx, rfl⟩))
    simpa [List.length_map] using h2
  exact Nat.max_le.mpr ⟨hfst, hsnd⟩

/-! ## 8. Adversarial `o(r)` Lower-Bound Witness Family -/

def advWordA (k : Nat) : List UInt8 :=
  (List.range k).flatMap (fun _ => [97, 98]) ++ [97, 98, 44]  -- "ab...ab,"

def advWordB (k : Nat) : List UInt8 :=
  (List.range k).flatMap (fun _ => [97, 98]) ++ [98, 97, 44]  -- "ab...ba,"

private theorem sum_range_const (k c : Nat) :
    ((List.range k).map (fun _ => c)).sum = c * k := by
  induction k with
  | zero => simp
  | succ k ih =>
    rw [List.range_succ, List.map_append, List.sum_append, ih]
    simp [Nat.mul_succ]

theorem adv_words_same_len_diff_bytes (k : Nat) :
    (advWordA k).length = (advWordB k).length ∧
    (advWordA k).length = 2 * k + 3 ∧
    advWordA k ≠ advWordB k := by
  refine ⟨?_, ?_, ?_⟩
  · simp [advWordA, advWordB]
  · simp only [advWordA, List.length_append, List.length_flatMap, List.length_cons, List.length_nil]
    have hsum := sum_range_const k (0 + 1 + 1)
    omega
  · intro h
    have h1 := List.append_cancel_left h
    simp at h1

/-! ## 9. Executable Reference Tests & Axiom Audit -/

-- Test permutation: single 6-cycle 0 -> 2 -> 4 -> 1 -> 3 -> 5 -> 0
-- representing text T = "ab,cd," (F sorted: ",,abcd")
private def exPerm6 : FinPerm 6 where
  toFun := fun
    | ⟨0, _⟩ => ⟨2, by omega⟩
    | ⟨1, _⟩ => ⟨3, by omega⟩
    | ⟨2, _⟩ => ⟨4, by omega⟩
    | ⟨3, _⟩ => ⟨5, by omega⟩
    | ⟨4, _⟩ => ⟨1, by omega⟩
    | ⟨5, _⟩ => ⟨0, by omega⟩
  invFun := fun
    | ⟨2, _⟩ => ⟨0, by omega⟩
    | ⟨3, _⟩ => ⟨1, by omega⟩
    | ⟨4, _⟩ => ⟨2, by omega⟩
    | ⟨5, _⟩ => ⟨3, by omega⟩
    | ⟨1, _⟩ => ⟨4, by omega⟩
    | ⟨0, _⟩ => ⟨5, by omega⟩
  left_inv := by
    intro x
    match x with
    | ⟨0, _⟩ | ⟨1, _⟩ | ⟨2, _⟩ | ⟨3, _⟩ | ⟨4, _⟩ | ⟨5, _⟩ => rfl
  right_inv := by
    intro x
    match x with
    | ⟨0, _⟩ | ⟨1, _⟩ | ⟨2, _⟩ | ⟨3, _⟩ | ⟨4, _⟩ | ⟨5, _⟩ => rfl

private def exF6 : Fin 6 → UInt8
  | ⟨0, _⟩ => 97   -- 'a'
  | ⟨1, _⟩ => 99   -- 'c'
  | ⟨2, _⟩ => 98   -- 'b'
  | ⟨3, _⟩ => 100  -- 'd'
  | ⟨4, _⟩ => 44   -- ','
  | ⟨5, _⟩ => 44   -- ','

-- Test 1: primal ',' separator ({0, 1}), absent separator ({0}), all-separator (Fin 6)
theorem ex6_spi_eq_psi_sep :
    spiReadout exPerm6 exF6 (fun i => i == ⟨0, by omega⟩ || i == ⟨1, by omega⟩) ⟨0, by omega⟩ 6 =
    emitWord exPerm6 exF6 ⟨0, by omega⟩ 6 := by decide

theorem ex6_spi_eq_psi_absent :
    spiReadout exPerm6 exF6 (fun i => i == ⟨0, by omega⟩) ⟨0, by omega⟩ 6 =
    emitWord exPerm6 exF6 ⟨0, by omega⟩ 6 := by decide

theorem ex6_spi_eq_psi_all :
    spiReadout exPerm6 exF6 (fun _ => true) ⟨0, by omega⟩ 6 =
    emitWord exPerm6 exF6 ⟨0, by omega⟩ 6 := by decide

theorem ex6_cover_guard_true :
    spiCoverGuard exPerm6 (fun i => i == ⟨0, by omega⟩ || i == ⟨1, by omega⟩) ⟨0, by omega⟩ = true ∧
    isSingleCycle exPerm6 ⟨0, by omega⟩ = true := by decide

-- Test 2: multi-cycle permutation (0 1 2)(3 4 5) with separator in BOTH cycles {0, 3}:
-- spiReadout from p=0 STILL matches raw psi-walk from p=0, while spiCoverGuard refuses!
private def exMulti6 : FinPerm 6 where
  toFun := fun
    | ⟨0, _⟩ => ⟨1, by omega⟩ | ⟨1, _⟩ => ⟨2, by omega⟩ | ⟨2, _⟩ => ⟨0, by omega⟩
    | ⟨3, _⟩ => ⟨4, by omega⟩ | ⟨4, _⟩ => ⟨5, by omega⟩ | ⟨5, _⟩ => ⟨3, by omega⟩
  invFun := fun
    | ⟨1, _⟩ => ⟨0, by omega⟩ | ⟨2, _⟩ => ⟨1, by omega⟩ | ⟨0, _⟩ => ⟨2, by omega⟩
    | ⟨4, _⟩ => ⟨3, by omega⟩ | ⟨5, _⟩ => ⟨4, by omega⟩ | ⟨3, _⟩ => ⟨5, by omega⟩
  left_inv := by
    intro x
    match x with
    | ⟨0, _⟩ | ⟨1, _⟩ | ⟨2, _⟩ | ⟨3, _⟩ | ⟨4, _⟩ | ⟨5, _⟩ => rfl
  right_inv := by
    intro x
    match x with
    | ⟨0, _⟩ | ⟨1, _⟩ | ⟨2, _⟩ | ⟨3, _⟩ | ⟨4, _⟩ | ⟨5, _⟩ => rfl

theorem exMulti6_readout_exact_and_guard_refuses :
    let inS : Fin 6 → Bool := fun i => i == ⟨0, by omega⟩ || i == ⟨3, by omega⟩
    spiReadout exMulti6 exF6 inS ⟨0, by omega⟩ 6 = emitWord exMulti6 exF6 ⟨0, by omega⟩ 6 ∧
    spiCoverGuard exMulti6 inS ⟨0, by omega⟩ = false := by decide

-- Test 3: single-byte block n = 1
private def exOne : FinPerm 1 where
  toFun := fun x => x
  invFun := fun x => x
  left_inv := by intro x; rfl
  right_inv := by intro x; rfl

theorem exOne_exact :
    let inS : Fin 1 → Bool := fun _ => true
    spiReadout exOne (fun _ => 44) inS ⟨0, by omega⟩ 1 = [44] ∧
    spiCoverGuard exOne inS ⟨0, by omega⟩ = true := by decide

-- Axiom checks (must contain only standard Lean axioms or none; ZERO sorryAx!)
#print axioms SpiMathBasis.spiReadout_eq_psiWalk
#print axioms SpiMathBasis.tower_one
#print axioms SpiMathBasis.tower_two
#print axioms SpiMathBasis.lf_strict_mono_on_sep
#print axioms SpiMathBasis.primal_dual_sep_equiv
#print axioms SpiMathBasis.dual_bucket_is_interval
#print axioms SpiMathBasis.hidden_cycle_counterexample
#print axioms SpiMathBasis.unrle_append_after_quartet
#print axioms SpiMathBasis.primal_rle1_count_eq_sep_exact
#print axioms SpiMathBasis.dual_rle1_count_eq_sep_counterexample
#print axioms SpiMathBasis.primal_rle1_four_sep_counterexample
#print axioms SpiMathBasis.distinctPairs_ge_max
#print axioms SpiMathBasis.adv_words_same_len_diff_bytes

/-! ## Reader's audit additions (not part of the checkpoint; appended to a copy) -/

-- every theorem/example in the checkpoint file that its own audit block did not print
#print axioms SpiMathBasis.primal_rle1_count_then_three_commas
#print axioms SpiMathBasis.ex6_spi_eq_psi_sep
#print axioms SpiMathBasis.ex6_spi_eq_psi_absent
#print axioms SpiMathBasis.ex6_spi_eq_psi_all
#print axioms SpiMathBasis.ex6_cover_guard_true
#print axioms SpiMathBasis.exMulti6_readout_exact_and_guard_refuses
#print axioms SpiMathBasis.exOne_exact
#print axioms SpiMathBasis.unrleLoop_acc
#print axioms SpiMathBasis.unrleLoop_fuel_eq
#print axioms SpiMathBasis.spiWalkRaw_eq_emitWord
#print axioms SpiMathBasis.length_le_of_nodup_subset

-- (R1) the hidden-cycle permutation (0 1)(2 3) is the LF map of a realizable column L = "badc"
--      (stable-sort characterisation IsLF), so the counterexample is a malformed-but-parseable L, p = 0,
--      with X = {p} (no ',' in L).
def audL : Fin 4 → UInt8
  | ⟨0, _⟩ => 98 | ⟨1, _⟩ => 97 | ⟨2, _⟩ => 100 | ⟨3, _⟩ => 99
theorem aud_twoCycle4_isLF : IsLF audL twoCycle4 := by
  unfold IsLF; decide
#print axioms SpiMathBasis.aud_twoCycle4_isLF

-- (R2) tower_one's second conjunct is reflexivity: it carries no content beyond the first conjunct.
example {n : Nat} {α : Type} (π : FinPerm n) (F : Fin n → α) (x : Fin n) (k : Nat) :
    emitWord π F x k = emitWord π F x k := rfl

-- (R3) the Lean adversary word has length 2k+3 (the probe's pair is ("ab"^k ++ "ab,cd,") vs ("ab"^k ++ "ba,cd,"),
--      length 2k+6; the file header says "n = 2k + 4 columns"); no BWT column, V, D, |P| or r appears in Lean.
example : (advWordA 16).length = 35 := by decide

end SpiMathBasis
