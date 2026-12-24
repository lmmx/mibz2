import LeanBwt.LiteralMonotone

/-!
# Alphabet-DAG literal-chain contraction and co-lexicographic monotonicity

The static deletion predicate makes L-rank strictly increase along
each hidden step. The order theorem below also takes the actual
returnWord lists as its only label hypothesis.

The finite checker `verify_theorems.py` covers the following panels.
- Co-lex LF-iterate theorem & equal-word strict monotonicity: 112,568 (L, S) cases,
  139,807 same-F pairs, 0 violations.
- Alphabet-DAG contraction (all-in & lit-in, bounded K = 1,2,3,inf, multi-cycle):
  102,396 cases, 0 violations.

Conventions from `LeanBwt/LiteralMonotone.lean`
- `lf L` is the backward map `LF`, `(lf L).symm` is the forward map `Ψ`.
- `firstReturn (lf L) S : Perm S` is `LF_m`, and `psi_m := (firstReturn (lf L) S).symm` is `Ψ_m`.
- `FCol L i = L ((lf L).symm i)` is the `F`-column byte at row `i`.
-/

namespace LeanBwt.AlphabetDagElim

open LeanBwt
open LeanBwt.LiteralMonotone

variable {n : ℕ} {α : Type*} [LinearOrder α]

/-- **Alphabet-DAG forward-literal elimination (all-in).**
Given any ranking `ρ : α → ℕ`, delete every non-`mark` forward-literal row `x ∈ S`
whose transition byte pair strictly increases in `ρ`: `ρ (L x) < ρ (FCol L x)`.
Unlike `bipartite1Elim`, chains of arbitrary length are allowed because `ρ` prevents
any cycle of deleted vertices. -/
def dagOrderElim (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n) (ρ : α → ℕ) : Set (Fin n) :=
  { x ∈ S | x ≠ mark ∧ (lf L).symm x ∈ S ∧ ρ (L x) < ρ (FCol L x) }

/-- **Alphabet-DAG forward-literal elimination (lit-in).**
Adds `lf L x ∈ S` so only pure literal chains merge; no non-literal `WordIET` word is
extended or re-minted. -/
def dagOrderElimLitIn (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n) (ρ : α → ℕ) : Set (Fin n) :=
  { x ∈ S | x ≠ mark ∧ lf L x ∈ S ∧ (lf L).symm x ∈ S ∧ ρ (L x) < ρ (FCol L x) }

/-- Every element of `dagOrderElimLitIn` is in `dagOrderElim`. -/
theorem dagOrderElimLitIn_subset (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n) (ρ : α → ℕ) :
    dagOrderElimLitIn L S mark ρ ⊆ dagOrderElim L S mark ρ := by
  intro x hx
  exact ⟨hx.1, hx.2.1, hx.2.2.2.1, hx.2.2.2.2⟩

/-- The increase holds even on the last hidden step into a kept row.
No hypothesis about the successor's own deletion is needed. -/
theorem dagOrderElim_growth (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (mark : Fin n) (ρ : α → ℕ) (x : S) (t : ℕ)
    (h : ∀ j < t, (((firstReturn (lf L) S).symm)^[j] x).1 ∈ dagOrderElim L S mark ρ) :
    ρ (L x.1) + t ≤ ρ (L ((((firstReturn (lf L) S).symm)^[t] x).1)) := by
  induction t with
  | zero => exact le_rfl
  | succ t ih =>
    have step := h t (Nat.lt_succ_self _)
    have bound := ih fun j hj => h j (Nat.lt_succ_of_lt hj)
    rw [Function.iterate_succ_apply',
      psi_m_eq_psi_of_forward_literal L S _ step.2.2.1, first_emitted_byte_eq_F L _]
    exact Nat.succ_le_of_lt (lt_of_le_of_lt bound step.2.2.2)

/-- At most b−1 hidden transitions with a b-level table. No
single-cycle, one-to-one ranking or clipping assumption. -/
theorem dagOrderElim_bound (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (mark : Fin n) (ρ : α → ℕ) (x : S) (t b : ℕ)
    (limit : ∀ a, ρ a < b)
    (h : ∀ j < t, (((firstReturn (lf L) S).symm)^[j] x).1 ∈ dagOrderElim L S mark ρ) :
    t < b := by
  have hlen := dagOrderElim_growth L S mark ρ x t h
  exact lt_of_le_of_lt (le_trans (Nat.le_add_left t _) hlen) (limit _)

/-- **Cycle-hitting theorem for `dagOrderElim`.**
For any `x ∈ S` in a finite orbit of `Ψ_m`, not every element of its orbit can lie in
`dagOrderElim L S mark ρ`. Equivalently, every cycle of `Ψ_m` retains at least one vertex,
so taking the further first return of `Ψ_m` onto `S \ E` preserves every cycle and the exact
spelled cyclic text (`subsetTour_bwt` / `subsetTourWords_spec` interface). -/
theorem dagOrderElim_no_full_cycle (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (mark : Fin n) (ρ : α → ℕ) (x : S) (t : ℕ) (ht : 0 < t)
    (hper : ((firstReturn (lf L) S).symm)^[t] x = x) :
    ∃ j < t, (((firstReturn (lf L) S).symm)^[j] x).1 ∉ dagOrderElim L S mark ρ := by
  by_contra hall
  push Not at hall
  have bound := dagOrderElim_growth L S mark ρ x t hall
  rw [hper] at bound
  omega

/-- Every cycle of `Ψ_m` retains a row outside `dagOrderElimLitIn`. -/
theorem dagOrderElimLitIn_no_full_cycle (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (mark : Fin n) (ρ : α → ℕ) (x : S) (t : ℕ) (ht : 0 < t)
    (hper : ((firstReturn (lf L) S).symm)^[t] x = x) :
    ∃ j < t, (((firstReturn (lf L) S).symm)^[j] x).1 ∉ dagOrderElimLitIn L S mark ρ := by
  obtain ⟨j, hj, hnot⟩ := dagOrderElim_no_full_cycle L S mark ρ x t ht hper
  exact ⟨j, hj, fun h => hnot (dagOrderElimLitIn_subset L S mark ρ h)⟩

/-- In bench_dag a nonliteral predecessor may take any ready
suffix. A letter comparison is required only if LF x is retained. -/
def afterNonliteral (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n) (ρ : α → ℕ) :
    Set (Fin n) :=
  {x ∈ S | x ≠ mark ∧ (lf L).symm x ∈ S ∧
    (lf L x ∈ S → ρ (L x) < ρ (FCol L x))}

/-- The census predicate and the larger packed predicate agree
on every literal-to-literal join. -/
theorem same_if_incoming_literal (L : Fin n → α) (S : Set (Fin n))
    (mark x : Fin n) (ρ : α → ℕ) (h : lf L x ∈ S) :
    x ∈ afterNonliteral L S mark ρ ↔ x ∈ dagOrderElim L S mark ρ := by
  simp [afterNonliteral, dagOrderElim, h]

/-- Reserve zero for words arriving on a nonliteral edge. -/
noncomputable def level (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (ρ : α → ℕ) (x : Fin n) : ℕ :=
  if lf L x ∈ S then ρ (L x) + 1 else 0

theorem afterNonliteral_growth (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (mark : Fin n) (ρ : α → ℕ) (x : S) (t : ℕ)
    (h : ∀ j < t, (((firstReturn (lf L) S).symm)^[j] x).1 ∈ afterNonliteral L S mark ρ) :
    level L S ρ x.1 + t ≤
      level L S ρ ((((firstReturn (lf L) S).symm)^[t] x).1) := by
  induction t with
  | zero => exact le_rfl
  | succ t ih =>
    let y := ((firstReturn (lf L) S).symm)^[t] x
    have hy : y.1 ∈ afterNonliteral L S mark ρ := h t (Nat.lt_succ_self _)
    have step : level L S ρ y.1 <
        level L S ρ (((firstReturn (lf L) S).symm y).1) := by
      rw [psi_m_eq_psi_of_forward_literal L S y hy.2.2.1]
      unfold level
      rw [Equiv.apply_symm_apply, ite_eq_left y.2, first_emitted_byte_eq_F L _]
      split
      · exact Nat.succ_lt_succ (hy.2.2.2 ‹_›)
      · exact Nat.zero_lt_succ _
    rw [Function.iterate_succ_apply']
    exact Nat.succ_le_of_lt (lt_of_le_of_lt (ih fun j hj => h j (Nat.lt_succ_of_lt hj)) step)

/-- Also covers capped deletion, or additional protected rows, by
inclusion. Every retained cycle still has a survivor. -/
theorem afterNonliteral_cycle (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (mark : Fin n) (ρ : α → ℕ) (x : S) (t : ℕ) (ht : 0 < t)
    (gone : Set (Fin n)) (hg : gone ⊆ afterNonliteral L S mark ρ)
    (hper : ((firstReturn (lf L) S).symm)^[t] x = x) :
    ∃ j < t, (((firstReturn (lf L) S).symm)^[j] x).1 ∉ gone := by
  by_contra hall
  push Not at hall
  have bound := afterNonliteral_growth L S mark ρ x t fun j hj => hg (hall j hj)
  rw [hper] at bound
  omega

/-- Iterated stable sorting preserves and reflects every strict order
among rows with identical label histories. -/
theorem lf_pow_order (L : Fin n → α) (x y : Fin n) (t : ℕ)
    (h : ∀ j < t, L ((lf L)^[j] x) = L ((lf L)^[j] y)) :
    ((lf L)^[t] x < (lf L)^[t] y ↔ x < y) := by
  induction t with
  | zero => rfl
  | succ t ih =>
    rw [Function.iterate_succ_apply', Function.iterate_succ_apply', lf_lt_lf_iff,
      h t (Nat.lt_succ_self _)]
    simpa using
      (ih fun j hj => h j (Nat.lt_succ_of_lt hj))

/-- The literal-bucket monotonicity theorem for arbitrary equal
lengths. The hypotheses cover the entire backward label history.
The list interface below derives these facts from returnWord. -/
theorem psi_m_strictMono_of_eq_return_word (L : Fin n → α) (S : Set (Fin n))
    [DecidablePred (· ∈ S)] (k k' : S) (t : ℕ) (_ht : 0 < t)
    (hret : (lf L)^[t] (((firstReturn (lf L) S).symm k : S) : Fin n) = k.1)
    (hret' : (lf L)^[t] (((firstReturn (lf L) S).symm k' : S) : Fin n) = k'.1)
    (hbytes : ∀ d < t,
      L ((lf L)^[d] (((firstReturn (lf L) S).symm k : S) : Fin n)) =
      L ((lf L)^[d] (((firstReturn (lf L) S).symm k' : S) : Fin n)))
    (hlt : k.1 < k'.1) :
    (((firstReturn (lf L) S).symm k : S) : Fin n) <
      (((firstReturn (lf L) S).symm k' : S) : Fin n) := by
  apply (lf_pow_order L _ _ t hbytes).mp
  rw [hret, hret']
  exact hlt

/-- Actual ordered forward words, including variable-length returns.
Both the successor and its first LF image occur in the same order. -/
theorem order_of_equal_words (L : Fin n → α) (S : Set (Fin n))
    [DecidablePred (· ∈ S)] (y z : S)
    (hw : returnWord (lf L) L S y.1 y.2 = returnWord (lf L) L S z.1 z.2)
    (hlt : (firstReturn (lf L) S y).1 < (firstReturn (lf L) S z).1) :
    y.1 < z.1 ∧ lf L y.1 < lf L z.1 := by
  have len := congrArg List.length hw
  simp only [returnWord_length] at len
  have hist : ∀ j < firstReturnTime (lf L) S y.1 y.2,
      L ((lf L)^[j] y.1) = L ((lf L)^[j] z.1) := by
    intro j hj
    have hrev := congrArg List.reverse hw
    simp only [returnWord, List.reverse_reverse] at hrev
    have hidx := congrArg (fun a => a[j]?) hrev
    have hj' := len ▸ hj
    rw [List.getElem?_eq_getElem (by simpa only [List.length_ofFn] using hj),
      List.getElem?_eq_getElem (by simpa only [List.length_ofFn] using hj')] at hidx
    simpa only [List.getElem_ofFn, Option.some.injEq] using hidx
  change (lf L)^[firstReturnTime (lf L) S y.1 y.2] y.1 <
    (lf L)^[firstReturnTime (lf L) S z.1 z.2] z.1 at hlt
  rw [← len] at hlt
  have hyz := (lf_pow_order L _ _ _ hist).mp hlt
  have first : L y.1 = L z.1 := hist 0 (firstReturnTime_pos _ _ _ _)
  exact ⟨hyz, (lf_lt_lf_iff L _ _).mpr (Or.inr ⟨first, hyz⟩)⟩

/-- Distinct labels at reverse offset d control the order of the
(d+1)st LF images. The order of the starting rows can differ. -/
theorem colex_lf_pow_iff (L : Fin n → α) (y y' : Fin n) (d : ℕ)
    (hne : L ((lf L)^[d] y) ≠ L ((lf L)^[d] y')) :
    (lf L)^[d + 1] y < (lf L)^[d + 1] y' ↔ L ((lf L)^[d] y) < L ((lf L)^[d] y') := by
  rw [Function.iterate_succ_apply', Function.iterate_succ_apply', lf_lt_lf_iff]
  constructor
  · rintro (h | ⟨hEq, _⟩)
    · exact h
    · exact absurd hEq hne
  · exact Or.inl

end LeanBwt.AlphabetDagElim
