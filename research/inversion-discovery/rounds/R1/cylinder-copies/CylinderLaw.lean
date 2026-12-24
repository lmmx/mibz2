/-
R1 cylinder-copies: exactness law of cylinder copies (core Lean 4, no Mathlib).

f : Nat -> Nat is the retained first-return map psiR in one coordinate (D-ranks), w a row's
return word (any type).  A pair (a, a+1) is a twin when f is a translation on it and both rows
emit the same word.  `tw k a` = the pair stays a twin for k consecutive steps (the k-cylinder is
unbroken at a).  Laws:
  * tw_iff        : tw k a  <->  every one of the first k images of a is a twin
                    (so the horizon of the pair is a run length of twin flags along the orbit;
                    in the tour, f^[s] x_j = x_{j+s}: cyl2.py's h)
  * interval_law  : if every pair of [lo, lo+d] is unbroken for k steps then the k-step map is the
                    translation by d on it ...
  * interval_words: ... and the k visits from lo+d emit word for word what the k visits from lo do.
  * copy_exact    : two rows x, y of one k-cylinder emit identical k-visit outputs and
                    f^[k] x + (y - lo) = f^[k] y + (x - lo): copying y's output and resuming at
                    f^[k] y + (x - y) is exactly what k chase steps from x produce.
-/

def it (f : Nat → Nat) : Nat → Nat → Nat
  | 0, a => a
  | k + 1, a => it f k (f a)

def twin {α : Type} (f : Nat → Nat) (w : Nat → α) (a : Nat) : Prop :=
  f (a + 1) = f a + 1 ∧ w (a + 1) = w a

def tw {α : Type} (f : Nat → Nat) (w : Nat → α) : Nat → Nat → Prop
  | 0, _ => True
  | k + 1, a => twin f w a ∧ tw f w k (f a)

theorem tw_iff {α : Type} (f : Nat → Nat) (w : Nat → α) :
    ∀ k a, tw f w k a ↔ ∀ s, s < k → twin f w (it f s a) := by
  intro k
  induction k with
  | zero => intro a; simp [tw]
  | succ k ih =>
    intro a
    constructor
    · intro h s hs
      cases s with
      | zero => exact h.1
      | succ s => exact (ih (f a)).1 h.2 s (by omega)
    · intro h
      refine ⟨h 0 (by omega), (ih (f a)).2 ?_⟩
      intro s hs
      exact h (s + 1) (by omega)

theorem pair_law {α : Type} (f : Nat → Nat) (w : Nat → α) :
    ∀ k a, tw f w k a → ∀ s, s ≤ k → it f s (a + 1) = it f s a + 1 := by
  intro k
  induction k with
  | zero =>
    intro a _ s hs
    have : s = 0 := by omega
    subst this
    rfl
  | succ k ih =>
    intro a h s hs
    cases s with
    | zero => rfl
    | succ s =>
      show it f s (f (a + 1)) = it f s (f a) + 1
      rw [h.1.1]
      exact ih (f a) h.2 s (by omega)

theorem pair_words {α : Type} (f : Nat → Nat) (w : Nat → α) :
    ∀ k a, tw f w k a → ∀ s, s < k → w (it f s (a + 1)) = w (it f s a) := by
  intro k
  induction k with
  | zero => intro a _ s hs; omega
  | succ k ih =>
    intro a h s hs
    cases s with
    | zero => exact h.1.2
    | succ s =>
      show w (it f s (f (a + 1))) = w (it f s (f a))
      rw [h.1.1]
      exact ih (f a) h.2 s (by omega)

theorem interval_law {α : Type} (f : Nat → Nat) (w : Nat → α) (k lo : Nat) :
    ∀ d, (∀ i, i < d → tw f w k (lo + i)) → ∀ s, s ≤ k → it f s (lo + d) = it f s lo + d := by
  intro d
  induction d with
  | zero => intro _ s _; rfl
  | succ d ih =>
    intro h s hs
    have hd : tw f w k (lo + d) := h d (by omega)
    have h1 : it f s (lo + d + 1) = it f s (lo + d) + 1 := pair_law f w k (lo + d) hd s hs
    have h2 : it f s (lo + d) = it f s lo + d := ih (fun i hi => h i (by omega)) s hs
    rw [show lo + (d + 1) = lo + d + 1 by omega, h1, h2]
    omega

theorem interval_words {α : Type} (f : Nat → Nat) (w : Nat → α) (k lo : Nat) :
    ∀ d, (∀ i, i < d → tw f w k (lo + i)) → ∀ s, s < k → w (it f s (lo + d)) = w (it f s lo) := by
  intro d
  induction d with
  | zero => intro _ s _; rfl
  | succ d ih =>
    intro h s hs
    have hd : tw f w k (lo + d) := h d (by omega)
    have h1 := pair_words f w k (lo + d) hd s hs
    have h2 := ih (fun i hi => h i (by omega)) s hs
    rw [show lo + (d + 1) = lo + d + 1 by omega, h1, h2]

/-- Copy exactness: rows lo+dx and lo+dy of one unbroken k-cylinder [lo, lo+D] emit the same k
words and their k-step images differ by the same offset. -/
theorem copy_exact {α : Type} (f : Nat → Nat) (w : Nat → α) (k lo D dx dy : Nat)
    (hcyl : ∀ i, i < D → tw f w k (lo + i)) (hx : dx ≤ D) (hy : dy ≤ D) :
    (∀ s, s < k → w (it f s (lo + dx)) = w (it f s (lo + dy))) ∧
    it f k (lo + dx) + dy = it f k (lo + dy) + dx := by
  have cx : ∀ i, i < dx → tw f w k (lo + i) := fun i hi => hcyl i (by omega)
  have cy : ∀ i, i < dy → tw f w k (lo + i) := fun i hi => hcyl i (by omega)
  refine ⟨?_, ?_⟩
  · intro s hs
    rw [interval_words f w k lo dx cx s hs, interval_words f w k lo dy cy s hs]
  · rw [interval_law f w k lo dx cx k (Nat.le_refl k), interval_law f w k lo dy cy k (Nat.le_refl k)]
    omega

/-- Nesting: a (k+1)-cylinder is unbroken at level k (cylinders refine as k grows, so the
deepest level with an earlier source is well defined: cyl2.py's monotone c(j)). -/
theorem tw_mono {α : Type} (f : Nat → Nat) (w : Nat → α) :
    ∀ k a, tw f w (k + 1) a → tw f w k a := by
  intro k a h
  rw [tw_iff] at h ⊢
  intro s hs
  exact h s (by omega)
