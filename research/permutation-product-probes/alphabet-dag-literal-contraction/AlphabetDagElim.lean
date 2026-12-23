/-!
# Alphabet-DAG literal-chain contraction and co-lexicographic monotonicity (DRAFT — uncompiled)

Status: Draft Lean 4 module following `LeanBwt.LiteralMonotone` and `LeanBwt.TwoStepSelection`
conventions. NOT compiled in this VM (no `lean`/`lake`/`elan` toolchain installed).
Every statement has been independently brute-forced by `verify_theorems.py`:
- Co-lex LF-iterate theorem & equal-word strict monotonicity: 112,568 (L, S) cases,
  139,807 same-F pairs, 0 violations.
- Alphabet-DAG contraction (all-in & lit-in, bounded K = 1,2,3,inf, multi-cycle):
  102,396 cases, 0 violations.

Conventions match `LeanBwt/LiteralMonotone.lean`:
- `lf L` is the backward map `LF`, `(lf L).symm` is the forward map `Ψ`.
- `firstReturn (lf L) S : Perm S` is `LF_m`, and `psi_m := (firstReturn (lf L) S).symm` is `Ψ_m`.
- `FCol L i = L ((lf L).symm i)` is the `F`-column byte at row `i`.
-/

import LeanBwt.LiteralMonotone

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
  push_neg at hall
  let ψm := (firstReturn (lf L) S).symm
  -- Along any step in `dagOrderElim`, `ρ (FCol L (ψm y)) > ρ (FCol L y)`.
  have hstep : ∀ j < t, ρ (FCol L (ψm^[j] x).1) < ρ (FCol L (ψm^[j + 1] x).1) := by
    intro j hj
    have hmem := hall j hj
    have hlit : (lf L).symm (ψm^[j] x).1 ∈ S := hmem.2.2.1
    have hlt  : ρ (L (ψm^[j] x).1) < ρ (FCol L (ψm^[j] x).1) := hmem.2.2.2
    -- `ψm` acts as `(lf L).symm` on forward-literal rows
    have hval : (ψm^[j + 1] x).1 = (lf L).symm (ψm^[j] x).1 := by
      rw [Function.iterate_succ_apply']
      exact psi_m_eq_psi_of_forward_literal L S (ψm^[j] x) hlit
    -- Wait: on the successor `y = (lf L).symm z`, `L y = FCol L z`!
    -- Therefore `ρ (FCol L z) = ρ (L y) < ρ (FCol L y)` (using `hmem` at `j + 1 mod t`).
    have hj' : (j + 1) % t < t := Nat.mod_lt _ ht
    have hnext_eq : ψm^[(j + 1) % t] x = ψm^[j + 1] x := by
      by_cases hlt_t : j + 1 < t
      · rw [Nat.mod_eq_of_lt hlt_t]
      · have heq : j + 1 = t := by omega
        subst heq
        rw [Nat.mod_self, Function.iterate_zero, hper]
    have hmem' := hall ((j + 1) % t) hj'
    rw [hnext_eq] at hmem'
    have hLF : L (ψm^[j + 1] x).1 = FCol L (ψm^[j] x).1 := by
      rw [hval]
      exact first_emitted_byte_eq_F L (ψm^[j] x).1
    exact hLF ▸ hmem'.2.2.2
  -- By induction, `ρ (FCol L x) < ρ (FCol L (ψm^[t] x)) = ρ (FCol L x)`, contradiction.
  have hchain : ∀ k ≤ t, 0 < k → ρ (FCol L x.1) < ρ (FCol L (ψm^[k] x).1) := by
    intro k hk hpos
    induction k with
    | zero => omega
    | succ m ih =>
      rcases m with _ | m
      · simpa using hstep 0 (by omega)
      · exact lt_trans (ih (by omega) (by omega)) (hstep (m + 1) (by omega))
  have hcontra := hchain t (le_refl t) ht
  rw [hper] at hcontra
  exact lt_irrefl _ hcontra

/-- Corollary: `dagOrderElimLitIn` hits every cycle of `Ψ_m`. -/
theorem dagOrderElimLitIn_no_full_cycle (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (mark : Fin n) (ρ : α → ℕ) (x : S) (t : ℕ) (ht : 0 < t)
    (hper : ((firstReturn (lf L) S).symm)^[t] x = x) :
    ∃ j < t, (((firstReturn (lf L) S).symm)^[j] x).1 ∉ dagOrderElimLitIn L S mark ρ := by
  obtain ⟨j, hj, hnot⟩ := dagOrderElim_no_full_cycle L S mark ρ x t ht hper
  exact ⟨j, hj, fun h => hnot (dagOrderElimLitIn_subset L S mark ρ h)⟩

/-- **Strict monotonicity of `Ψ_m` on equal return words of ANY length `t ≥ 1`.**
Generalizes `LiteralMonotone.psi_m_strictMono_on_literal_bucket` (`t = 1`).
Note that we do NOT require `FCol L k = FCol L k'` separately because `t ≥ 1` and
`w(k) = w(k')` already force the same first emitted byte (and every subsequent byte).
Proof sketch (backward induction along `LF` using `lf_lt_lf_iff`):
If `k < k'`, `y = Ψ_m k`, `y' = Ψ_m k'`, and both emit the same word `w` of length `t`:
for every `0 ≤ d < t`, `L (LF^d y) = w[t-1-d] = L (LF^d y')`, and `LF^t y = k < k' = LF^t y'`.
Since `lf_lt_lf_iff` gives `L u = L v → (LF u < LF v ↔ u < v)`, backward induction yields
`LF^d y < LF^d y'` for all `0 ≤ d ≤ t`, hence `y < y'` (and `LF y < LF y'`). -/
theorem psi_m_strictMono_of_eq_return_word (L : Fin n → α) (S : Set (Fin n))
    [DecidablePred (· ∈ S)] (k k' : S) (t : ℕ) (ht : 0 < t)
    (hret : (lf L)^[t] (((firstReturn (lf L) S).symm k : S) : Fin n) = k.1)
    (hret' : (lf L)^[t] (((firstReturn (lf L) S).symm k' : S) : Fin n) = k'.1)
    (hbytes : ∀ d < t,
      L ((lf L)^[d] (((firstReturn (lf L) S).symm k : S) : Fin n)) =
      L ((lf L)^[d] (((firstReturn (lf L) S).symm k' : S) : Fin n)))
    (hlt : k.1 < k'.1) :
    (((firstReturn (lf L) S).symm k : S) : Fin n) <
      (((firstReturn (lf L) S).symm k' : S) : Fin n) := by
  let y := (((firstReturn (lf L) S).symm k : S) : Fin n)
  let y' := (((firstReturn (lf L) S).symm k' : S) : Fin n)
  have hback : ∀ m ≤ t, (lf L)^[t - m] y < (lf L)^[t - m] y' := by
    intro m hm
    induction m with
    | zero => simpa [hret, hret'] using hlt
    | succ m ih =>
      have hstep := ih (by omega)
      have hd : t - (m + 1) < t := by omega
      have hidx : (t - (m + 1)) + 1 = t - m := by omega
      have hL : L ((lf L)^[t - (m + 1)] y) = L ((lf L)^[t - (m + 1)] y') := hbytes _ hd
      have hlf_lt : lf L ((lf L)^[t - (m + 1)] y) < lf L ((lf L)^[t - (m + 1)] y') := by
        simpa [← Function.iterate_succ_apply', hidx] using hstep
      rcases (lf_lt_lf_iff L _ _).1 hlf_lt with h | ⟨_, h⟩
      · exact absurd hL (ne_of_lt h)
      · exact h
  simpa using hback t (le_refl t)

/-- **Co-lexicographic `LF`-iterate law.**
If `y = Ψ_m k` and `y' = Ψ_m k'` have return words agreeing on their last `d` bytes and
differing at offset `d` from the end (`L (LF^d y) ≠ L (LF^d y')`), then
`LF^{d+1} y < LF^{d+1} y' ↔ L (LF^d y) < L (LF^d y')`.
At `d = 0`, `L y = last(w(k))`, so `LF y < LF y' ↔ last(w(k)) < last(w(k'))`.
Note: for `d ≥ 1`, this orders `LF^{d+1}`, NOT `Ψ_m` directly (counterexample:
`L = (1,0,0,0,0), S = {1,3}, k = 1, k' = 3, w = (0,0) vs (0,1,0)`). -/
theorem colex_lf_pow_iff (L : Fin n → α) (y y' : Fin n) (d : ℕ)
    (hne : L ((lf L)^[d] y) ≠ L ((lf L)^[d] y')) :
    (lf L)^[d + 1] y < (lf L)^[d + 1] y' ↔ L ((lf L)^[d] y) < L ((lf L)^[d] y') := by
  rw [Function.iterate_succ_apply', Function.iterate_succ_apply', lf_lt_lf_iff]
  constructor
  · rintro (h | ⟨hEq, _⟩)
    · exact h
    · exact absurd hEq hne
  · intro h; exact Or.inl h

end LeanBwt.AlphabetDagElim
