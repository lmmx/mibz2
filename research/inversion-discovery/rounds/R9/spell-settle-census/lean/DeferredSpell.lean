/-
R9 spell-settle-census: exactness of deferred LONG copies (core Lean 4, no Mathlib).

A write covers [lo, hi) and stores `val x` at each covered x. Emission runs a list of writes in order.
`last_writer`: the value at x is that of the last write covering x.
`deferred_short` / `deferred_long`: in the schedule "every visit's 16 B blind store in tour order, then the
LONG copies in any order", a position x in visit v's true region holds v's byte provided
  (short v) every later blind store starts after x, and no LONG copy covers x (true regions are disjoint);
  (long v)  no other LONG copy covers x.
Both side conditions are facts of the tour (e_{v+1} = e_v + len_v > x; LONG copies write exactly their own region).
-/
structure W where
  lo : Nat
  hi : Nat
  val : Nat → Nat

def W.covers (w : W) (x : Nat) : Prop := w.lo ≤ x ∧ x < w.hi

instance (w : W) (x : Nat) : Decidable (w.covers x) := by unfold W.covers; exact inferInstance

def apply (m : Nat → Nat) (w : W) : Nat → Nat := fun x => if w.covers x then w.val x else m x

def run (m : Nat → Nat) (ws : List W) : Nat → Nat := ws.foldl apply m

theorem run_append (m : Nat → Nat) (a b : List W) : run m (a ++ b) = run (run m a) b := by
  simp [run, List.foldl_append]

theorem run_untouched (m : Nat → Nat) (ws : List W) (x : Nat)
    (h : ∀ w, w ∈ ws → ¬ w.covers x) : run m ws x = m x := by
  induction ws generalizing m with
  | nil => rfl
  | cons w ws ih =>
    have h1 : ¬ w.covers x := h w (by simp)
    have h2 : ∀ w', w' ∈ ws → ¬ w'.covers x := fun w' hw' => h w' (by simp [hw'])
    show run (apply m w) ws x = m x
    rw [ih (apply m w) h2]
    simp [apply, h1]

theorem last_writer (m : Nat → Nat) (pre post : List W) (w : W) (x : Nat)
    (hw : w.covers x) (hpost : ∀ u, u ∈ post → ¬ u.covers x) :
    run m (pre ++ [w] ++ post) x = w.val x := by
  rw [run_append, run_untouched _ _ _ hpost, run_append]
  show apply (run m pre) w x = w.val x
  simp [apply, hw]

/-- a visit's own blind store wins at x when every later blind store starts after x and no LONG copy covers x -/
theorem deferred_short (m : Nat → Nat) (pre post longs : List W) (w : W) (x : Nat)
    (hw : w.covers x) (hpost : ∀ u, u ∈ post → x < u.lo) (hlong : ∀ u, u ∈ longs → ¬ u.covers x) :
    run m (pre ++ [w] ++ (post ++ longs)) x = w.val x := by
  apply last_writer _ _ _ _ _ hw
  intro u hu
  rcases List.mem_append.mp hu with h | h
  · intro hc; exact Nat.lt_irrefl _ (Nat.lt_of_lt_of_le (hpost u h) hc.1)
  · exact hlong u h

/-- a LONG copy wins at x when no other LONG copy (and nothing after it) covers x -/
theorem deferred_long (m : Nat → Nat) (shorts lpre lpost : List W) (w : W) (x : Nat)
    (hw : w.covers x) (hpost : ∀ u, u ∈ lpost → ¬ u.covers x) :
    run m ((shorts ++ lpre) ++ [w] ++ lpost) x = w.val x :=
  last_writer _ _ _ _ _ hw hpost

-- tiny instance: "ab" short (blind 4 B store writes junk 9 at 2,3), then LONG "cd" at [2,4) deferred
def s0 : W := ⟨0, 4, fun x => if x = 0 then 1 else if x = 1 then 2 else 9⟩
def l1 : W := ⟨2, 4, fun x => if x = 2 then 3 else 4⟩
example : (List.range 4).map (run (fun _ => 0) [s0, l1]) = [1, 2, 3, 4] := by decide
-- counterexample: LONG copy first, then the short's blind store overwrites it with junk (order matters)
example : (List.range 4).map (run (fun _ => 0) [l1, s0]) = [1, 2, 9, 9] := by decide
