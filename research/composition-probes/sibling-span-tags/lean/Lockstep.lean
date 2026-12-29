/-
  The invariant every sibling span tag record relies on (PLAN.md), in core Lean, no Mathlib.

  Ranks are naturals, `link` the next retained rank and `word` the rank's word. Ranks x and x + 1 are a
  lockstep pair when they have one word and consecutive links. A right span of d at x is d consecutive
  pairs from x. If, at each of the first k visits of a strand from x0, the visited rank has a right span
  of d (resp. the rank d below it has), then the strand from x0 + d (resp. x0 - d) spells the same k words
  and its k-th rank is the recorder's k-th rank plus d (resp. minus d). This is what a record (source,
  k, exit = x_k ± d) asserts. It says nothing about the Rust.
-/
namespace SiblingSpanTags

variable {α : Type}

/-- `iter f k x` is f applied k times to x -/
def iter (f : Nat → Nat) : Nat → Nat → Nat
  | 0, x => x
  | k + 1, x => iter f k (f x)

theorem iter_succ' (f : Nat → Nat) (k x : Nat) : iter f (k + 1) x = f (iter f k x) := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih => simp only [iter] at *; exact ih (f x)

def Pair (link : Nat → Nat) (word : Nat → α) (x : Nat) : Prop :=
  word (x + 1) = word x ∧ link (x + 1) = link x + 1

/-- d consecutive lockstep pairs starting at x -/
def SpanR (link : Nat → Nat) (word : Nat → α) (x d : Nat) : Prop :=
  ∀ i, i < d → Pair link word (x + i)

theorem span_shift (link : Nat → Nat) (word : Nat → α) (x d : Nat) (h : SpanR link word x d) :
    link (x + d) = link x + d ∧ word (x + d) = word x := by
  induction d with
  | zero => exact ⟨rfl, rfl⟩
  | succ d ih =>
    have h' : SpanR link word x d := fun i hi => h i (Nat.lt_succ_of_lt hi)
    obtain ⟨hl, hw⟩ := ih h'
    obtain ⟨pw, pl⟩ := h d (Nat.lt_succ_self d)
    refine ⟨?_, ?_⟩
    · rw [← Nat.add_assoc, pl, hl, Nat.add_assoc]
    · rw [← Nat.add_assoc, pw, hw]

/-- A sibling d above the recorder: k visits of lockstep give the same words and exit x_k + d. -/
theorem lockstep_right (link : Nat → Nat) (word : Nat → α) (x0 d k : Nat)
    (h : ∀ j, j < k → SpanR link word (iter link j x0) d) :
    iter link k (x0 + d) = iter link k x0 + d ∧
      ∀ j, j < k → word (iter link j (x0 + d)) = word (iter link j x0) := by
  induction k with
  | zero => exact ⟨rfl, fun j hj => absurd hj (Nat.not_lt_zero j)⟩
  | succ k ih =>
    have h' : ∀ j, j < k → SpanR link word (iter link j x0) d := fun j hj => h j (Nat.lt_succ_of_lt hj)
    obtain ⟨hr, hws⟩ := ih h'
    obtain ⟨sl, sw⟩ := span_shift link word _ d (h k (Nat.lt_succ_self k))
    refine ⟨?_, ?_⟩
    · rw [iter_succ', iter_succ', hr, sl]
    · intro j hj
      rcases Nat.lt_succ_iff_lt_or_eq.mp hj with hj | hj
      · exact hws j hj
      · subst hj; rw [hr, sw]

/-- A sibling d below the recorder: the rank d below each visited rank starts d lockstep pairs. -/
theorem lockstep_left (link : Nat → Nat) (word : Nat → α) (x0 d k : Nat) (h0 : d ≤ x0)
    (h : ∀ j, j < k → d ≤ iter link j x0 ∧ SpanR link word (iter link j x0 - d) d) :
    d ≤ iter link k x0 ∧ iter link k (x0 - d) = iter link k x0 - d ∧
      ∀ j, j < k → word (iter link j (x0 - d)) = word (iter link j x0) := by
  induction k with
  | zero => exact ⟨h0, rfl, fun j hj => absurd hj (Nat.not_lt_zero j)⟩
  | succ k ih =>
    have h' : ∀ j, j < k → d ≤ iter link j x0 ∧ SpanR link word (iter link j x0 - d) d :=
      fun j hj => h j (Nat.lt_succ_of_lt hj)
    obtain ⟨_, hr, hws⟩ := ih h'
    obtain ⟨hd, hs⟩ := h k (Nat.lt_succ_self k)
    obtain ⟨sl, sw⟩ := span_shift link word _ d hs
    rw [Nat.sub_add_cancel hd] at sl sw
    have hle : d ≤ link (iter link k x0) := by rw [sl]; exact Nat.le_add_left d _
    refine ⟨?_, ?_, ?_⟩
    · rw [iter_succ']; exact hle
    · rw [iter_succ', iter_succ', hr, sl, Nat.add_sub_cancel]
    · intro j hj
      rcases Nat.lt_succ_iff_lt_or_eq.mp hj with hj | hj
      · exact hws j hj
      · subst hj; rw [hr, sw]

end SiblingSpanTags
