/-
R8 intra-block-chains: the B2 first-visit law (R5 parse-vs-ranks) in an ARBITRARY decode order tau.
A multi-chain decoder computes position q either by a select, or (non-crossing copy step) from a source
position s decoded earlier (tau s < tau q) whose row lies in the same L-run as q's row.
Then every tau-first visit of a run that is not an anchor (a chain start with its row given) is a select.
-/

/-- pointwise: a tau-first visit has no earlier-decoded position in its run, so no non-crossing source. -/
theorem tau_first_visit_no_source {β : Type} (tau : Nat → Nat) (run : Nat → β) (q : Nat)
    (hfirst : ∀ t, tau t < tau q → run t ≠ run q) :
    ¬ ∃ s, tau s < tau q ∧ run s = run q := by
  intro ⟨s, hs, hr⟩
  exact hfirst s hs hr

/-- decoder contract: every non-anchor position is a select or a non-crossing copy step. -/
theorem tau_first_visit_is_select {β : Type} (tau : Nat → Nat) (run : Nat → β)
    (anchor select : Nat → Prop) (q : Nat)
    (hdec : ¬ anchor q → select q ∨ ∃ s, tau s < tau q ∧ run s = run q)
    (hfirst : ∀ t, tau t < tau q → run t ≠ run q) (hna : ¬ anchor q) : select q := by
  rcases hdec hna with h | h
  · exact h
  · exact absurd h (tau_first_visit_no_source tau run q hfirst)

/-- counting step over any list of positions: (# non-anchor tau-first visits) <= (# selects). -/
theorem tau_first_visits_le_selects {β : Type} (tau : Nat → Nat) (run : Nat → β)
    (anchor select first : Nat → Bool) (ps : List Nat)
    (hdec : ∀ q ∈ ps, anchor q = false → select q = true ∨ ∃ s, tau s < tau q ∧ run s = run q)
    (hfirst : ∀ q ∈ ps, first q = true → ∀ t, tau t < tau q → run t ≠ run q) :
    ps.countP (fun q => first q && !anchor q) ≤ ps.countP select := by
  apply List.countP_mono_left
  intro q hq h
  simp only [Bool.and_eq_true, Bool.not_eq_true'] at h
  have hs := tau_first_visit_is_select tau run (fun x => anchor x = true) (fun x => select x = true) q
    (by intro hna; exact hdec q hq (by simpa using hna)) (hfirst q hq h.1) (by simp [h.2])
  exact hs
