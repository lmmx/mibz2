/-
R1 cut-orbit-copy-lengths: the twin-chain law (core Lean 4, no Mathlib).

`f` is any self-map of row ranks (the retained first return pi_R in R-order), `w` any word labelling
(the return word). If for k consecutive steps the strand pair (f^j a, f^j a + 1) has equal words and
adjacent images, then (1) after k steps the follower is exactly the translate of the leader (the copy
consumer keeps the tour state by translation: it resumes at leader-end + 1), and (2) the follower's k words
equal the leader's (the copy is exact). Conversely the co-travel length is the hitting time of the cut set
{b | not twin b}: `cotravel_stops` shows a cut at step k ends the translation of the next image.
-/

def it (f : Nat → Nat) : Nat → Nat → Nat
  | 0, x => x
  | n + 1, x => f (it f n x)

def Twin {α : Type} (f : Nat → Nat) (w : Nat → α) (b : Nat) : Prop :=
  w b = w (b + 1) ∧ f (b + 1) = f b + 1

theorem twin_chain {α : Type} (f : Nat → Nat) (w : Nat → α) (a : Nat) :
    ∀ k, (∀ j, j < k → Twin f w (it f j a)) →
      it f k (a + 1) = it f k a + 1 ∧ ∀ j, j < k → w (it f j (a + 1)) = w (it f j a) := by
  intro k
  induction k with
  | zero =>
    intro _
    exact ⟨rfl, fun j hj => absurd hj (Nat.not_lt_zero j)⟩
  | succ k ih =>
    intro h
    have hk : ∀ j, j < k → Twin f w (it f j a) := fun j hj => h j (Nat.lt_succ_of_lt hj)
    obtain ⟨hpos, hwords⟩ := ih hk
    have htk : Twin f w (it f k a) := h k (Nat.lt_succ_self k)
    refine ⟨?_, ?_⟩
    · show f (it f k (a + 1)) = f (it f k a) + 1
      rw [hpos]
      exact htk.2
    · intro j hj
      by_cases hjk : j < k
      · exact hwords j hjk
      · have hj' : j = k := by omega
        subst hj'
        rw [hpos]
        exact htk.1.symm

/-- the same law for the lower neighbour: copying from the strand below (pair (a-1, a)) -/
theorem twin_chain_lower {α : Type} (f : Nat → Nat) (w : Nat → α) (a : Nat) (k : Nat)
    (h : ∀ j, j < k → Twin f w (it f j a)) :
    ∀ j, j < k → w (it f j a) = w (it f j (a + 1)) :=
  fun j hj => ((twin_chain f w a k h).2 j hj).symm

/-- a cut (non-twin pair whose images are not adjacent) at step k ends the translation at step k+1 -/
theorem cotravel_stops {α : Type} (f : Nat → Nat) (w : Nat → α) (a k : Nat)
    (h : ∀ j, j < k → Twin f w (it f j a)) (hcut : f (it f k a + 1) ≠ f (it f k a) + 1) :
    it f (k + 1) (a + 1) ≠ it f (k + 1) a + 1 := by
  show f (it f k (a + 1)) ≠ f (it f k a) + 1
  rw [(twin_chain f w a k h).1]
  exact hcut

/-- Pointwise composition law for translation breaks: if `g` does not break at `i` and `f` does not break at
`g i`, then `f ∘ g` does not break at `i`. Hence breaks(f ∘ g) ⊆ breaks(g) ∪ g⁻¹(breaks f). Applied to
Q = pi_R ∘ tau⁻¹ (pi_R = Q ∘ tau, map/open-structure s1.6) it gives #breaks(Q) ≤ #breaks(tau⁻¹) + #breaks(pi_R),
i.e. the cut set of pi_R in R-order has at least runs(L_R) - 255 - pieces(tau) points (paper count). -/
theorem break_comp (f g : Nat → Nat) (i : Nat) (hg : g (i + 1) = g i + 1)
    (hf : f (g i + 1) = f (g i) + 1) : f (g (i + 1)) = f (g i) + 1 := by
  rw [hg]
  exact hf
