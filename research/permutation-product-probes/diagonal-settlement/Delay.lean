import Std

/- A token-start predicate on an infinite forward spelling. Only windows
   entirely inside the requested prefix influence settle. -/
namespace Delayed

abbrev Hint := Nat → Option Nat

def label (a : Nat) (candidate : Option Nat) : List Nat :=
  match candidate with
  | none => [a]
  | some b => List.replicate a b

def spelling (f : Nat → Nat) (d : Hint) (i : Nat) : Nat → List Nat
  | 0 => []
  | n + 1 => label (f i) (d i) ++ spelling f d (i+1) n

-- The last pair of lists (input labels, delayed count edits) is consumed
-- by ordinary concatenation. A pending edit at the right endpoint is an
-- unfinished greedy run.
def emitted (f : Nat → Nat) (d : Hint) (i n : Nat) : Option (List Nat) :=
  if d (i+n) = none then some (spelling f d i n) else none

-- Ordinary greedy consumption with start hints. For a quartet starting at
-- position i, q i = some (f i). A hint may extend beyond the finite cut.
def greedy (f : Nat → Nat) (q : Hint) (i n : Nat) : Option (List Nat) :=
  match n with
  | 0 => some []
  | k+1 =>
    match q i with
    | none => (greedy f q (i+1) k).map (f i :: ·)
    | some a =>
      if k < 3 then some (spelling f (fun _ => none) i (k+1))
      else if k = 3 then none
      else (greedy f q (i+5) (k-4)).map
        ([f i, f (i+1), f (i+2), f (i+3)] ++ List.replicate (f (i+4)) a ++ ·)
termination_by n

def Isolated (q : Hint) : Prop :=
  ∀ i, q i ≠ none → ∀ j, i < j → j ≤ i+4 → q j = none

def Clear (d : Hint) (i : Nat) : Prop :=
  d i = none ∧ d (i+1) = none ∧ d (i+2) = none ∧ d (i+3) = none

theorem delay_correct (f : Nat → Nat) (q d : Hint) (isolated : Isolated q)
    (lag : ∀ t, d (t+4) = q t) (i n : Nat) (fresh : Clear d i) :
    greedy f q i n = emitted f d i n := by
  obtain ⟨d0, d1, d2, d3⟩ := fresh
  rw [greedy.eq_def]
  cases n with
  | zero => simp [emitted, spelling, d0]
  | succ k =>
    cases h : q i with
    | none =>
      have next : Clear d (i+1) := ⟨d1,d2,d3,(lag i).trans h⟩
      simp only
      rw [delay_correct f q d isolated lag (i+1) k next]
      have e : i+1+k = i+(k+1) := by omega
      simp [emitted, spelling, d0, label, e]
    | some a =>
      have d4 := (lag i).trans h
      have next : Clear d (i+5) := by
        have sep := isolated i (by simp [h])
        exact ⟨(lag (i+1)).trans (sep (i+1) (by omega) (by omega)),
               (lag (i+2)).trans (sep (i+2) (by omega) (by omega)),
               (lag (i+3)).trans (sep (i+3) (by omega) (by omega)),
               (lag (i+4)).trans (sep (i+4) (by omega) (by omega))⟩
      match hk : k with
      | 0 | 1 | 2 | 3 => simp [emitted, spelling, d0, d1, d2, d3, d4, label]
      | t+4 =>
        have e : i+5+t = i+(t+4+1) := by omega
        have recH := delay_correct f q d isolated lag (i+5) t next
        simp [recH, emitted, spelling, d0, d1, d2, d3, d4, label, e]
        omega
termination_by n
decreasing_by all_goals omega

end Delayed
