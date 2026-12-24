/-
R5 parse-vs-ranks: the first-visit law, abstract core (core Lean 4, no Mathlib).

Times are naturals. `run u` is the maximal L-run of the row visited at time u (x_u). A phrase copies the
target times t+1 .. t+l from the source times s+1 .. s+l with s < t (an earlier source); the target time
q = t + d (1 <= d <= l) reads the source time s + d. A crossing at q: the two rows lie in different runs
(gap arithmetic must re-select there). A stepped time costs one select anyway.
-/

/-- the source time of any earlier-source copy lies in [1, q-1] -/
theorem source_time_earlier (s t d : Nat) (hst : s < t) (hd : 1 ≤ d) :
    1 ≤ s + d ∧ s + d < t + d :=
  ⟨Nat.le_trans hd (Nat.le_add_left d s), Nat.add_lt_add_right hst d⟩

/-- pointwise law: the first visit (among times >= 1) of a run inside a copy is a crossing -/
theorem first_visit_is_crossing (run : Nat → Nat) (s t d : Nat) (hst : s < t) (hd : 1 ≤ d)
    (hfirst : ∀ u, 1 ≤ u → u < t + d → run u ≠ run (t + d)) :
    run (s + d) ≠ run (t + d) :=
  let h := source_time_earlier s t d hst hd
  hfirst (s + d) h.1 h.2

/-- counting: over any list of target times, (#first visits) <= (#stepped or crossing), given the
    pointwise implication -/
theorem first_visits_le_selects (l : List Nat) (fv sel : Nat → Bool)
    (h : ∀ x, fv x = true → sel x = true) : l.countP fv ≤ l.countP sel := by
  induction l with
  | nil => exact Nat.le_refl 0
  | cons x xs ih =>
    rw [List.countP_cons, List.countP_cons]
    cases hx : fv x with
    | false =>
      cases sel x <;> simp <;> omega
    | true =>
      have hs : sel x = true := h x hx
      rw [hs]
      simp
      omega
