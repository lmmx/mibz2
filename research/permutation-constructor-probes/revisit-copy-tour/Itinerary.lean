import Mathlib.Logic.Function.Iterate

/-!
# Itinerary classes are intervals, and a copy resumes by a translation

The revisit-copy tour copies a row's text from an earlier row and resumes at the earlier exit
plus the row offset. This file proves the two facts that make that exact, for any map that is a
translation on each piece of a tiling of the rows by intervals (stable `psi` on the first-column
images of the last column's runs, or stable `LF` on the runs themselves, `LeanBwt.BWT`).

* `iter_translate`: if rows `y ≤ y'` lie in the same piece at each of the first `k` steps, every
  row `z` between them does too, and after `k` steps all three are still offset by their
  starting offsets. So the rows sharing an itinerary form an interval, the class.
* `same_bytes`: rows of one class spell the same bytes, since each step's byte is the piece's.

Checked with `lake env lean Itinerary.lean` against the repository's Lean toolchain.
-/

namespace RevisitCopy

/-- A piece: rows `[a, a + w)` translated to `[s, s + w)`. -/
structure Piece where
  a : ℕ
  w : ℕ
  s : ℕ
deriving DecidableEq

/-- `pc` tiles the rows by intervals and `f` translates each one. -/
def Tiled (pc : ℕ → Piece) (f : ℕ → ℕ) : Prop :=
  ∀ y, (pc y).a ≤ y ∧ y < (pc y).a + (pc y).w ∧ f y = (pc y).s + (y - (pc y).a) ∧
    ∀ y', (pc y).a ≤ y' → y' < (pc y).a + (pc y).w → pc y' = pc y

variable {pc : ℕ → Piece} {f : ℕ → ℕ}

/-- A row between two rows of one piece lies in that piece. -/
theorem between_same_piece (h : Tiled pc f) {y z y' : ℕ} (hyz : y ≤ z) (hzy : z ≤ y')
    (hp : pc y' = pc y) : pc z = pc y := by
  obtain ⟨ha, -, -, hall⟩ := h y
  obtain ⟨-, hw', -, -⟩ := h y'
  rw [hp] at hw'
  exact hall z (Nat.le_trans ha hyz) (Nat.lt_of_le_of_lt hzy hw')

/-- One step translates rows of one piece by their offset. -/
theorem step_translate (h : Tiled pc f) {y z : ℕ} (hyz : y ≤ z) (hp : pc z = pc y) :
    f z = f y + (z - y) := by
  obtain ⟨ha, -, hf, -⟩ := h y
  obtain ⟨-, -, hfz, -⟩ := h z
  rw [hp] at hfz
  rw [hfz, hf]
  omega

/-- Shared itineraries are intervals, and `k` steps keep the offsets. -/
theorem iter_translate (h : Tiled pc f) {y z y' : ℕ} (hyz : y ≤ z) (hzy : z ≤ y') :
    ∀ k, (∀ t < k, pc (f^[t] y') = pc (f^[t] y)) →
      (∀ t < k, pc (f^[t] z) = pc (f^[t] y)) ∧
      f^[k] z = f^[k] y + (z - y) ∧ f^[k] y' = f^[k] y + (y' - y) := by
  intro k
  induction k with
  | zero =>
    intro _
    refine ⟨fun t ht => absurd ht (Nat.not_lt_zero t), ?_, ?_⟩ <;> simp <;> omega
  | succ k ih =>
    intro hk
    obtain ⟨hz, ez, ey'⟩ := ih (fun t ht => hk t (Nat.lt_succ_of_lt ht))
    have hpk : pc (f^[k] y') = pc (f^[k] y) := hk k (Nat.lt_succ_self k)
    have hle1 : f^[k] y ≤ f^[k] z := by rw [ez]; omega
    have hle2 : f^[k] z ≤ f^[k] y' := by rw [ez, ey']; omega
    have hzk : pc (f^[k] z) = pc (f^[k] y) := between_same_piece h hle1 hle2 hpk
    refine ⟨?_, ?_, ?_⟩
    · intro t ht
      rcases Nat.lt_succ_iff_lt_or_eq.mp ht with ht | rfl
      · exact hz t ht
      · exact hzk
    · rw [Function.iterate_succ_apply', Function.iterate_succ_apply',
        step_translate h hle1 hzk, ez]
      omega
    · have hle3 : f^[k] y ≤ f^[k] y' := Nat.le_trans hle1 hle2
      rw [Function.iterate_succ_apply', Function.iterate_succ_apply',
        step_translate h hle3 hpk, ey']
      omega

/-- Rows of one class spell the same bytes when each step's byte is its piece's. -/
theorem same_bytes (h : Tiled pc f) {α : Type} (byte : Piece → α) {y z y' : ℕ}
    (hyz : y ≤ z) (hzy : z ≤ y') (k : ℕ) (hk : ∀ t < k, pc (f^[t] y') = pc (f^[t] y)) :
    ∀ t < k, byte (pc (f^[t] z)) = byte (pc (f^[t] y)) := by
  intro t ht
  rw [(iter_translate h hyz hzy k hk).1 t ht]

end RevisitCopy
