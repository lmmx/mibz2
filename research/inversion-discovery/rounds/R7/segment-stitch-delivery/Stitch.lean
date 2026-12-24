/-
R7 segment-stitch-delivery: core-Lean laws for text-order delivery by anchor segments.
Core Lean 4 only (no Mathlib). Check: `lean Stitch.lean` (silent = checked).

Model: rows of type `α`, a successor map `f` (psi in the walk convention x_{t+1} = psi x_t),
`walk f x k` = the k rows x, f x, ..., f^(k-1) x (text order from x).

1. `walk_add`: a walk splits at any time a into the walk to a and the walk from f^a x.
2. `stitch`: segments that each walk l_j steps from their anchor and hand over to the row they reach
   (the follower) concatenate to the walk of total length: delivery by anchor segments is exact for
   any anchor choice and any segment lengths.
3. `anchor_base`: the j-th anchor is f^(base_j) x with base_j = the prefix sum of the earlier segment
   lengths: absolute positions are prefix sums of segment lengths (the stitch).
4. `jump_succ`: in a parse whose records have lengths l_i, the successor of record i is f^(l_i)
   applied to its start row: the segment-local order IS the resume row (phrase-end rank).
5. `walk_period` / `walk_repeat`: if the walk returns to x after c steps (p's cycle closes, as on a
   periodic or crafted multi-cycle column), the reference output of length n is the first c rows
   repeated: the lanes.rs `repeat` rule is exact.
-/

namespace SegStitch

/-- f iterated k times -/
def iter {α : Type} (f : α → α) : Nat → α → α
  | 0, x => x
  | k + 1, x => iter f k (f x)

/-- the walk of k rows from x -/
def walk {α : Type} (f : α → α) : α → Nat → List α
  | _, 0 => []
  | x, k + 1 => x :: walk f (f x) k

/-- sum of a list of lengths -/
def total : List Nat → Nat
  | [] => 0
  | l :: ls => l + total ls

theorem iter_add {α : Type} (f : α → α) (a b : Nat) (x : α) :
    iter f (a + b) x = iter f b (iter f a x) := by
  induction a generalizing x with
  | zero => simp [iter]
  | succ a ih =>
    have h : a + 1 + b = (a + b) + 1 := by omega
    rw [h]
    simp only [iter]
    exact ih (f x)

theorem walk_length {α : Type} (f : α → α) (x : α) (k : Nat) : (walk f x k).length = k := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih => simp [walk, ih]

theorem walk_add {α : Type} (f : α → α) (x : α) (a b : Nat) :
    walk f x (a + b) = walk f x a ++ walk f (iter f a x) b := by
  induction a generalizing x with
  | zero => simp [walk, iter]
  | succ a ih =>
    have h : a + 1 + b = (a + b) + 1 := by omega
    rw [h]
    simp only [walk, iter, List.cons_append]
    rw [ih (f x)]

/-- anchor segments: each walks `l` rows from its anchor; the next anchor is the row it reaches -/
def segs {α : Type} (f : α → α) : α → List Nat → List (List α)
  | _, [] => []
  | x, l :: ls => walk f x l :: segs f (iter f l x) ls

/-- the stitch law: concatenating the segments in follower order gives the walk of total length -/
theorem stitch {α : Type} (f : α → α) (x : α) (ls : List Nat) :
    (segs f x ls).flatten = walk f x (total ls) := by
  induction ls generalizing x with
  | nil => simp [segs, total, walk]
  | cons l ls ih =>
    simp only [segs, total, List.flatten_cons]
    rw [ih (iter f l x), walk_add]

/-- the j-th anchor reached along the follower chain -/
def anchor {α : Type} (f : α → α) : α → List Nat → Nat → α
  | x, _, 0 => x
  | x, [], _ + 1 => x
  | x, l :: ls, j + 1 => anchor f (iter f l x) ls j

/-- anchors sit at the prefix sums of the earlier segment lengths (the segment bases) -/
theorem anchor_base {α : Type} (f : α → α) (x : α) (ls : List Nat) (j : Nat)
    (hj : j ≤ ls.length) : anchor f x ls j = iter f (total (ls.take j)) x := by
  induction ls generalizing x j with
  | nil =>
    cases j with
    | zero => simp [anchor, total, iter]
    | succ j => simp at hj
  | cons l ls ih =>
    cases j with
    | zero => simp [anchor, total, iter]
    | succ j =>
      simp only [anchor, List.take_succ_cons, total]
      have hj' : j ≤ ls.length := by simp at hj; omega
      rw [ih (iter f l x) j hj', iter_add]

/-- records of a parse with lengths `ls` from the start row x: the start row of record i+1 is
    f^(l_i) of the start row of record i, i.e. a record's successor is its resume row -/
theorem jump_succ {α : Type} (f : α → α) (x : α) (ls : List Nat) (i : Nat)
    (hi : i + 1 ≤ ls.length) (l : Nat) (hl : ls[i]? = some l) :
    anchor f x ls (i + 1) = iter f l (anchor f x ls i) := by
  induction ls generalizing x i with
  | nil => simp at hi
  | cons a ls ih =>
    cases i with
    | zero =>
      simp at hl
      subst hl
      cases ls with
      | nil => simp [anchor]
      | cons b ls => simp [anchor]
    | succ i =>
      simp only [anchor]
      have hi' : i + 1 ≤ ls.length := by simp at hi; omega
      have hl' : ls[i]? = some l := by simpa using hl
      exact ih (iter f a x) i hi' hl'

/-- a closed cycle repeats: if f^c x = x then the walk of c + k rows is the c-cycle then the walk of k -/
theorem walk_period {α : Type} (f : α → α) (x : α) (c k : Nat) (h : iter f c x = x) :
    walk f x (c + k) = walk f x c ++ walk f x k := by
  rw [walk_add, h]

/-- the reference output on a closed cycle of length c: q full copies of the cycle, then a prefix -/
theorem walk_repeat {α : Type} (f : α → α) (x : α) (c s : Nat) (h : iter f c x = x) :
    ∀ q : Nat, walk f x (q * c + s) = (List.replicate q (walk f x c)).flatten ++ walk f x s := by
  intro q
  induction q with
  | zero => simp
  | succ q ih =>
    have e : (q + 1) * c + s = c + (q * c + s) := by
      rw [Nat.succ_mul, Nat.add_comm (q * c) c, Nat.add_assoc]
    rw [e, walk_period f x c _ h, ih]
    simp [List.replicate_succ, List.flatten_cons, List.append_assoc]

end SegStitch
