/-
R6 a-ind-census: the two counting lemmas behind the bounds (core Lean 4, no Mathlib).

(1) potential_bound: if a potential Phi on states drops by at most one per step and the run ends at
    Phi = 0, the run has at least Phi(start) steps. Applied with Phi = number of overlay cells that hold a
    needed residual row (needed = non-head for (pi_H, d); non-(head or tail) for R = H u Tails): every
    cell step removes exactly one overlay cell and splits at most one, so Phi(k) <= Phi(k+1) + 1, and
    (pi_H, d) is fixed exactly when Phi = 0. Phi(0) = N2 (x1: 6,639,422) resp. N2T (4,745,002).

(2) interval_bound: in an interval order (right end, left end, two-sided, Zorich batches) each step
    removes at most one piece; at full fixation the residual interval lies inside one block of
    consecutive heads, so the final piece count is at most that block's length B; hence steps >= P0 - B.
-/

theorem potential_bound (Phi : Nat → Nat) (K : Nat)
    (hstep : ∀ k, k < K → Phi k ≤ Phi (k + 1) + 1) (hend : Phi K = 0) : Phi 0 ≤ K := by
  have key : ∀ j, j ≤ K → Phi (K - j) ≤ j := by
    intro j
    induction j with
    | zero => intro _; simp [hend]
    | succ j ih =>
      intro hj
      have hj' : j ≤ K := Nat.le_of_succ_le hj
      have hlt : K - (j + 1) < K := by omega
      have h1 := hstep (K - (j + 1)) hlt
      have h2 : K - (j + 1) + 1 = K - j := by omega
      rw [h2] at h1
      have h3 := ih hj'
      omega
  have := key K (Nat.le_refl K)
  simpa using this

theorem interval_bound (P : Nat → Nat) (K B : Nat)
    (hstep : ∀ k, k < K → P k ≤ P (k + 1) + 1) (hend : P K ≤ B) : P 0 - B ≤ K := by
  have key : ∀ j, j ≤ K → P (K - j) ≤ B + j := by
    intro j
    induction j with
    | zero => intro _; simpa using hend
    | succ j ih =>
      intro hj
      have hj' : j ≤ K := Nat.le_of_succ_le hj
      have hlt : K - (j + 1) < K := by omega
      have h1 := hstep (K - (j + 1)) hlt
      have h2 : K - (j + 1) + 1 = K - j := by omega
      rw [h2] at h1
      have h3 := ih hj'
      omega
  have := key K (Nat.le_refl K)
  simp at this
  omega
