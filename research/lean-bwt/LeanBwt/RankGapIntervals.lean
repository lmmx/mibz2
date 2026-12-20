module

public import LeanBwt.RankGaps
public import LeanBwt.TwoStepSelection

/-!
# Two-letter intervals from the two retained orders

Let H cover wide enough runs with a constant pair of letters, after
checking both incident edges. One cut admits whole runs. The other
splits them at conflicts and rechecks the width threshold. The same
sufficient condition proves independence for either partition.
-/

@[expose] public section

namespace LeanBwt.RankGapIntervals

variable {α : Type*}

/-- Candidate vertices, before checking whether their predecessor is retained
by the new cut. No mark and no incident nonliteral edges are permitted. -/
def eligible (π : Equiv.Perm α) (S : Set α) (p : α) : Set α :=
  {x | x ∈ S ∧ x ≠ p ∧ π x ∈ S ∧ π.symm x ∈ S}

/-- Admit any subset of the wide candidates whose predecessors are outside
the *entire* candidate set. In particular dropping further short fragments
never creates an adjacency. Use `twoStepLitElim_valid` for the return words. -/
theorem intervalCut_valid {π : Equiv.Perm α} {S H E : Set α} {p : α}
    (mask : H ⊆ eligible π S p) (part : E ⊆ H)
    (cut : ∀ x ∈ E, π x ∉ H) : IsTwoStepLitElim π S p E where
  subset := fun _ h => (mask (part h)).1
  not_mark := fun h => (mask (part h)).2.1 rfl
  lit_in := fun _ h => (mask (part h)).2.2.1
  lit_out := fun _ h => (mask (part h)).2.2.2
  indep := fun x h h' => cut x h (part h')

/-- An eligible row in domain order, carrying absolute LF position and
the two letters emitted by its predecessor on contraction. -/
structure Row where
  v : ℕ
  u : ℕ
  pair : ℕ × ℕ
  deriving Repr, DecidableEq

/-- A gap in the domain or a change to either letter ends an interval. -/
def groups (rows : List Row) : List (List Row) :=
  rows.foldr (fun r acc => match acc with
    | (s :: ss) :: gs =>
      if r.v + 1 = s.v ∧ r.pair = s.pair then (r :: s :: ss) :: gs
      else [r] :: (s :: ss) :: gs
    | other => [r] :: other) []

/-- Construct the small-column specification from an independent stable
sort of all row indices. The inverse of the sorted list gives LF. -/
def prepare (limit p : ℕ) (xs : List ℕ) : ℕ × List (List Row) :=
  let rows := List.range xs.length
  let xs' := xs.toArray
  let fl := rows.mergeSort (fun i j => decide (xs'[i]! ≤ xs'[j]!))
  let mask := ((RankGaps.split limit p 0 (RankGaps.runs xs)).flatMap
    (fun r => List.replicate r.width r.keep)).toArray
  let selected := (rows.zip fl).filterMap fun (v, w) =>
    let u := fl.idxOf v
    if v != p && mask[v]! && mask[u]! && mask[w]! then
      some (Row.mk v u (xs'[v]!, xs'[w]!))
    else none
  (mask.toList.count true, groups selected)

/-- B1 drops conflicting intervals. B2 cuts at all conflicts, keeping
only the long fragments. Both test against H before either cut. -/
def cut (k : ℕ) (spans : List (List Row)) :
    List (List Row) × List (List Row) × List (List Row) :=
  let long := fun (g : List Row) => decide (k ≤ g.length)
  let h := spans.filter long
  let covered := h.flatten.map Row.v
  let ok := fun r : Row => !(covered.contains r.u)
  let whole := h.filter (fun g => g.all ok)
  let pieces := h.flatMap fun g => (groups (g.filter ok)).filter long
  (h, whole, pieces)

/-- Number of descriptors, scatter rows and distinct two-letter labels. -/
def cost (g : List (List Row)) : List ℕ :=
  [g.length, g.flatten.length, (g.flatten.map Row.pair).eraseDups.length]

/-- Count all candidate and accepted intervals, including the unfiltered
retained mass used to price the downstream steps. -/
def counts (k : ℕ) (input : ℕ × List (List Row)) : List ℕ :=
  let (m, spans) := input
  let (h, a, b) := cut k spans
  [m] ++ cost spans ++ cost h ++ cost a ++ cost b

end LeanBwt.RankGapIntervals
