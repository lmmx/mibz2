/-
R5 qfree-consumer, consumer (A): exactness of inverse-G wiring (core Lean 4, no Mathlib).

Open's wiring writes, for every retained D-rank d, links d = (code d, Q (G d)), where G is the band IET
(D-rank -> I-rank of the successor), Q the per-byte queue (I-rank -> D-rank) and code d the band's code.
Pass 1b instead visits every I-slot i once (the thin row of I-rank i, with its D-rank Q i, arriving in
L order) and writes next (Ginv i) := (code (Ginv i), Q i).  With Ginv a left inverse of G the result is
Open's link table on every row (`inverse_wiring_law`).  Within one byte bucket the slots arrive in
increasing order, so the index of the band containing the slot (number of band starts <= slot) never
decreases (`cursor_monotone`): one forward cursor per byte suffices, and the number of cursor advances
in a bucket is at most its number of band starts (`cursor_bounded`).
-/

theorem inverse_wiring_law {α β γ δ : Type} (G : α → β) (Ginv : β → α) (Q : β → γ) (code : α → δ)
    (next : α → δ × γ) (hleft : ∀ d, Ginv (G d) = d)
    (hwrite : ∀ i, next (Ginv i) = (code (Ginv i), Q i)) :
    ∀ d, next d = (code d, Q (G d)) := by
  intro d
  have h := hwrite (G d)
  rw [hleft d] at h
  exact h

/-- band index of slot `i` in a bucket whose band starts are `l`: the number of starts `<= i` -/
def bandIdx (l : List Nat) (i : Nat) : Nat := (l.filter (fun s => decide (s ≤ i))).length

theorem cursor_monotone (l : List Nat) {i j : Nat} (h : i ≤ j) : bandIdx l i ≤ bandIdx l j := by
  induction l with
  | nil => simp [bandIdx]
  | cons s t ih =>
    unfold bandIdx at *
    by_cases hs : s ≤ i
    · have hj : s ≤ j := Nat.le_trans hs h
      simp [hs, hj]
      exact ih
    · by_cases hj : s ≤ j
      · simp [hs, hj]
        exact Nat.le_succ_of_le ih
      · simp [hs, hj]
        exact ih

theorem cursor_bounded (l : List Nat) (i : Nat) : bandIdx l i ≤ l.length := by
  unfold bandIdx
  exact List.length_filter_le _ _
