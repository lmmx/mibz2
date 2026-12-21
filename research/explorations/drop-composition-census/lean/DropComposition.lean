/-
Drop composition, exactness. Checked against research/lean-bwt (Lean 4.37.1, Mathlib as
pinned there) with `lake env lean <this file>` from research/lean-bwt. Outside the library
target, so the library's zero-`sorry` receipt is untouched.

Convention: `WiredGraph` attaches a word to the row it *arrives* at (`graphWalk`).
Absorbing a row `t` sends its unique predecessor `k = psi⁻¹ t` straight to `u = psi t`
and lets `u` carry `word t ++ word u`; `t` becomes a fixed point that the walk from `p₀`
never meets again. A one-pass writer that composes at drops (the target's link already
final when the row is written) performs a sequence of such absorptions. Exactness does
not depend on the order, which is a scheduling matter only.
-/
import LeanBwt.Observability.WiringChase

namespace LeanBwt.DropComposition

open LeanBwt.Observability

variable {m : ℕ} {α : Type*}

/-- Absorb row `t` into its predecessor's link. -/
def absorb (g : WiredGraph m α) (t : Fin m) : WiredGraph m α where
  psi := (Equiv.swap (g.psi.symm t) t).trans g.psi
  word := fun x => if x = g.psi t then g.word t ++ g.word x else g.word x
  p₀ := g.p₀
  r₀ := g.r₀

theorem absorb_psi_pred (g : WiredGraph m α) (t : Fin m) :
    (absorb g t).psi (g.psi.symm t) = g.psi t := by
  simp [absorb, Equiv.swap_apply_left]

theorem absorb_psi_self (g : WiredGraph m α) (t : Fin m) :
    (absorb g t).psi t = t := by
  simp [absorb, Equiv.swap_apply_right]

theorem absorb_psi_other (g : WiredGraph m α) (t q : Fin m) (hk : q ≠ g.psi.symm t)
    (ht : q ≠ t) : (absorb g t).psi q = g.psi q := by
  simp [absorb, Equiv.swap_apply_of_ne_of_ne hk ht]

/-- A walk of `j` steps after absorption is an original walk of at least `j` steps. -/
theorem graphWalk_absorb (g : WiredGraph m α) (t : Fin m) (hfix : g.psi t ≠ t) :
    ∀ (j : ℕ) (q : Fin m), q ≠ t →
      ∃ j', j ≤ j' ∧ graphWalk (absorb g t) q j = graphWalk g q j' := by
  intro j
  induction j with
  | zero => intro q _; exact ⟨0, le_rfl, rfl⟩
  | succ j ih =>
    intro q hq
    by_cases hk : q = g.psi.symm t
    · subst hk
      obtain ⟨j', hj, he⟩ := ih (g.psi t) hfix
      refine ⟨j' + 2, by omega, ?_⟩
      have h1 : (absorb g t).psi (g.psi.symm t) = g.psi t := absorb_psi_pred g t
      have hw : (absorb g t).word (g.psi t) = g.word t ++ g.word (g.psi t) := by
        simp [absorb]
      simp only [graphWalk, h1, hw, he, Equiv.apply_symm_apply, List.append_assoc]
    · have h1 : (absorb g t).psi q = g.psi q := absorb_psi_other g t q hk hq
      have hq' : g.psi q ≠ t := by
        intro h; exact hk (by rw [← h, Equiv.symm_apply_apply])
      have hu : g.psi q ≠ g.psi t := fun h => hq (g.psi.injective h)
      obtain ⟨j', hj, he⟩ := ih (g.psi q) hq'
      refine ⟨j' + 1, by omega, ?_⟩
      have hw : (absorb g t).word (g.psi q) = g.word (g.psi q) := by
        simp [absorb, hu]
      simp only [graphWalk, h1, hw, he]

theorem graphWalk_prefix (g : WiredGraph m α) :
    ∀ (a b : ℕ) (q : Fin m), a ≤ b → graphWalk g q a <+: graphWalk g q b := by
  intro a
  induction a with
  | zero => intro b q _; exact List.nil_prefix
  | succ a ih =>
    intro b q h
    obtain ⟨b, rfl⟩ : ∃ b', b = b' + 1 := ⟨b - 1, by omega⟩
    simp only [graphWalk]
    exact (List.prefix_append_right_inj _).2 (ih b _ (by omega))

theorem length_graphWalk (g : WiredGraph m α) (hne : ∀ x, g.word x ≠ []) :
    ∀ (j : ℕ) (q : Fin m), j ≤ (graphWalk g q j).length := by
  intro j
  induction j with
  | zero => intro q; simp [graphWalk]
  | succ j ih =>
    intro q
    simp only [graphWalk, List.length_append]
    have := List.length_pos_of_ne_nil (hne (g.psi q))
    have := ih (g.psi q)
    omega

/-- **Drop composition is exact.** Absorbing any row other than the start, on a graph whose
rows all carry nonempty words and whose start row's readable suffix fits its word, leaves
the decoded output unchanged. -/
theorem orbitOutput_absorb (g : WiredGraph m α) (t : Fin m) (n : ℕ)
    (ht : t ≠ g.p₀) (hfix : g.psi t ≠ t) (hne : ∀ x, g.word x ≠ [])
    (hr : g.r₀ ≤ (g.word g.p₀).length) :
    orbitOutput (absorb g t) n = orbitOutput g n := by
  -- the start row's readable suffix is unchanged
  have hpre : ((absorb g t).word g.p₀).drop (((absorb g t).word g.p₀).length - g.r₀) =
      (g.word g.p₀).drop ((g.word g.p₀).length - g.r₀) := by
    by_cases hu : g.p₀ = g.psi t
    · have hw : (absorb g t).word g.p₀ = g.word t ++ g.word g.p₀ := by
        simp [absorb, hu]
      rw [hw, List.drop_append, List.length_append]
      have : (g.word t).length + (g.word g.p₀).length - g.r₀ - (g.word t).length =
          (g.word g.p₀).length - g.r₀ := by omega
      rw [this, List.drop_eq_nil_of_le (by omega), List.nil_append]
    · simp [absorb, hu]
  obtain ⟨j', hj, he⟩ := graphWalk_absorb g t hfix n g.p₀ (Ne.symm ht)
  have hpfx := graphWalk_prefix g n j' g.p₀ hj
  have hlen := length_graphWalk g hne n g.p₀
  unfold orbitOutput
  change List.take n (((absorb g t).word g.p₀).drop
      (((absorb g t).word g.p₀).length - g.r₀) ++ graphWalk (absorb g t) g.p₀ n) = _
  rw [hpre, he]
  set P := (g.word g.p₀).drop ((g.word g.p₀).length - g.r₀)
  have hp : P ++ graphWalk g g.p₀ n <+: P ++ graphWalk g g.p₀ j' :=
    (List.prefix_append_right_inj P).2 hpfx
  rw [List.prefix_iff_eq_take] at hp
  conv_rhs => rw [hp, List.take_take]
  congr 1
  simp only [List.length_append]
  omega

/-- Iterated absorption, as a one-pass writer performs it (any schedule). -/
def absorbAll (g : WiredGraph m α) : List (Fin m) → WiredGraph m α
  | [] => g
  | t :: ts => absorbAll (absorb g t) ts

/-- Every step of a schedule absorbs a row that is neither the start nor a fixed point of
the current graph. On Open blocks (one cycle) the second condition says only that no row
is absorbed twice. -/
def Admissible : WiredGraph m α → List (Fin m) → Prop
  | _, [] => True
  | g, t :: ts => t ≠ g.p₀ ∧ g.psi t ≠ t ∧ Admissible (absorb g t) ts

theorem absorb_word_ne_nil (g : WiredGraph m α) (t : Fin m) (hne : ∀ x, g.word x ≠ []) :
    ∀ x, (absorb g t).word x ≠ [] := by
  intro x
  by_cases h : x = g.psi t <;> simp [absorb, h, hne]

theorem absorb_r₀_le (g : WiredGraph m α) (t : Fin m)
    (hr : g.r₀ ≤ (g.word g.p₀).length) :
    (absorb g t).r₀ ≤ ((absorb g t).word (absorb g t).p₀).length := by
  show g.r₀ ≤ ((absorb g t).word g.p₀).length
  by_cases h : g.p₀ = g.psi t
  · simp only [absorb, h, ite_true, List.length_append]; rw [← h]; omega
  · simpa [absorb, h] using hr

/-- **The whole sweep is exact**: any admissible schedule of drop compositions leaves the
`n`-byte readout unchanged. -/
theorem orbitOutput_absorbAll (n : ℕ) :
    ∀ (ts : List (Fin m)) (g : WiredGraph m α), Admissible g ts → (∀ x, g.word x ≠ []) →
      g.r₀ ≤ (g.word g.p₀).length → orbitOutput (absorbAll g ts) n = orbitOutput g n := by
  intro ts
  induction ts with
  | nil => intro g _ _ _; rfl
  | cons t ts ih =>
    intro g ha hne hr
    obtain ⟨ht, hfix, hrest⟩ := ha
    simp only [absorbAll]
    rw [ih (absorb g t) hrest (absorb_word_ne_nil g t hne) (absorb_r₀_le g t hr)]
    exact orbitOutput_absorb g t n ht hfix hne hr

end LeanBwt.DropComposition
