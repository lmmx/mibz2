/-
  compressed-permutation-ops (R1): the two lemmas behind the scoped impossibility. Core Lean only.

  T1 (no rigid run-level quotient of a single cycle).  If a power f^[lam] (lam > 0) maps an integer interval
  [a, a+w) into itself as a translation x |-> x + c, then c = 0, so f^[lam] fixes the interval pointwise and every
  cycle through it has length <= lam.  With a rigid interval partition of q parts (each part carried onto a part
  by a translation), lam is the length of the part's orbit under the induced permutation of parts, so lam <= q:
  a single N-cycle forces q >= N (all parts are points); T = u^k forces q >= n/k.

  T2 (single-seed bulk propagation).  If the known times form an interval [lo, hi] and an operation adds the
  times t +- 1 of known elements (whatever piece, whatever subset), the new known set lies in [lo-1, hi+1];
  after j operations at most 2j+1 times are known: N elements need >= (N-1)/2 operations.
-/

-- T1 arithmetic core: a translation of a nonempty interval into itself is the zero shift.
theorem shift_into_self_zero (a w c : Int) (hw : 0 < w)
    (h : ∀ x : Int, a ≤ x → x < a + w → a ≤ x + c ∧ x + c < a + w) : c = 0 := by
  have h1 := h a (Int.le_refl a) (by omega)
  have h2 := h (a + w - 1) (by omega) (by omega)
  omega

-- local iterate (core Lean has no Nat.iterate): iter f j x = f (f (... (f x)))
def iter (f : Int → Int) : Nat → Int → Int
  | 0, x => x
  | j + 1, x => f (iter f j x)

-- iterate of a map that acts on a chain of parts by translations is a translation by the sum of shifts
def shiftSum (c : Nat → Int) : Nat → Int
  | 0 => 0
  | j + 1 => shiftSum c j + c j

theorem iterate_translation (f : Int → Int) (c : Nat → Int) (part : Nat → Int → Prop)
    (hstep : ∀ i x, part i x → f x = x + c i ∧ part (i + 1) (f x)) :
    ∀ j x, part 0 x → iter f j x = x + shiftSum c j ∧ part j (iter f j x) := by
  intro j
  induction j with
  | zero => intro x hx; exact ⟨by simp [iter, shiftSum], hx⟩
  | succ k ih =>
    intro x hx
    have ⟨e, hp⟩ := ih x hx
    have ⟨e2, hp2⟩ := hstep k _ hp
    have hit : iter f (k + 1) x = f (iter f k x) := rfl
    refine ⟨?_, ?_⟩
    · rw [hit, e2, e]; simp [shiftSum]; omega
    · rw [hit]; exact hp2

-- T1: when the chain of parts closes after lam steps on the interval [a, a+w), f^[lam] is the identity there,
-- and a cycle of least length N through any point of the interval has N <= lam.
theorem rigid_quotient_period (f : Int → Int) (c : Nat → Int) (part : Nat → Int → Prop) (a w : Int) (lam N : Nat)
    (hw : 0 < w) (hlam : 0 < lam)
    (h0 : ∀ x, part 0 x ↔ (a ≤ x ∧ x < a + w))
    (hclose : ∀ x, part lam x ↔ part 0 x)
    (hstep : ∀ i x, part i x → f x = x + c i ∧ part (i + 1) (f x))
    (x : Int) (hx : part 0 x)
    (hmin : ∀ j, 0 < j → j < N → iter f j x ≠ x) :
    iter f lam x = x ∧ N ≤ lam := by
  have hall := iterate_translation f c part hstep lam
  have hc : shiftSum c lam = 0 := by
    apply shift_into_self_zero a w _ hw
    intro y hy1 hy2
    have ⟨e, hp⟩ := hall y ((h0 y).2 ⟨hy1, hy2⟩)
    have := (h0 _).1 ((hclose _).1 hp)
    rw [e] at this
    exact this
  have hfix : iter f lam x = x := by
    have ⟨e, _⟩ := hall x hx
    rw [e, hc]; simp
  refine ⟨hfix, ?_⟩
  apply Nat.le_of_not_lt
  intro hlt
  exact hmin lam hlam hlt hfix

-- T2: arc growth under +-1 propagation from known times.
theorem arc_step (lo hi : Int) (S : Int → Prop) (hS : ∀ t, S t → lo ≤ t ∧ t ≤ hi) :
    ∀ t, (S (t - 1) ∨ S (t + 1) ∨ (lo ≤ t ∧ t ≤ hi)) → lo - 1 ≤ t ∧ t ≤ hi + 1 := by
  intro t ht
  rcases ht with h | h | h
  · have := hS _ h; omega
  · have := hS _ h; omega
  · omega

theorem arc_count (lo hi : Nat → Int) (h0 : lo 0 = 0 ∧ hi 0 = 0)
    (hstep : ∀ j, lo j - 1 ≤ lo (j + 1) ∧ hi (j + 1) ≤ hi j + 1) : ∀ j, hi j - lo j ≤ 2 * (j : Int) := by
  intro j
  induction j with
  | zero => omega
  | succ k ih => have := hstep k; push_cast; omega

-- forward-only propagation (times only increase): after j ops at most j+1 elements known
theorem arc_count_forward (hi : Nat → Int) (h0 : hi 0 = 0)
    (hstep : ∀ j, hi (j + 1) ≤ hi j + 1) : ∀ j, hi j ≤ (j : Int) := by
  intro j
  induction j with
  | zero => omega
  | succ k ih => have := hstep k; push_cast; omega
