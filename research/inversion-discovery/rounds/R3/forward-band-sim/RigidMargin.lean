/-! Forward band simulation: margin laws used by fsim.py / ftower.py (core Lean 4, `omega` only).
Rows are integers.  A strip piece P = [ps, pe) maps by the translation y ↦ y + d onto its fragment [ps+d, pe+d).
P is *rigid* when the fragment lies inside one F-piece Q = [qs, qe). -/

/-- Rigid steps never bind the right margin: the margin after a rigid step is at least the margin before it. -/
theorem rigid_margin_nonbinding (ps pe d qs qe y : Int)
    (hy : ps ≤ y ∧ y < pe) (hrigid : qs ≤ ps + d ∧ pe + d ≤ qe) :
    pe - y - 1 ≤ qe - (y + d) - 1 := by omega

/-- A rigid step keeps the whole interval [y, y+h) ⊆ P inside Q: no split. -/
theorem rigid_no_split (ps pe d qs qe y h : Int)
    (hy : ps ≤ y ∧ y + h ≤ pe) (hrigid : qs ≤ ps + d ∧ pe + d ≤ qe) :
    qs ≤ y + d ∧ y + d + h ≤ qe := by omega

/-- Band width from x: rows x+k (k ≥ 0) stay on x's itinerary at step j iff y_j + k < pe_j; so the
    band is [x, x + min_j (pe_j - y_j - 1)] (the min also taken with the component end). -/
theorem margin_step (pe y k : Int) (hk : 0 ≤ k) : (y + k < pe) ↔ (k ≤ pe - y - 1) := by omega

/-- Composition of a rigid chain: offsets add (zadd(Q) = d(Q) + zadd(T)). -/
theorem chain_offset (z d1 d2 : Int) : (z + d1) + d2 = z + (d1 + d2) := by omega
