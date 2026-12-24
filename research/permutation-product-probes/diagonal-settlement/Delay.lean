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

/-- Walk coordinates count input steps even for an empty output label. -/
def row {α : Type} (ψ : α → α) (p : α) : Nat → α
  | 0 => p
  | n+1 => ψ (row ψ p n)

def edit {α : Type} (lf : α → α) (q : α → Option Nat) (x : α) :=
  q (lf (lf (lf (lf x))))

def delayed {α : Type} (ψ lf : α → α) (q : α → Option Nat) (p : α) (i : Nat) :=
  if i < 4 then none else edit lf q (row ψ p i)

/-- Conjugate the quartet hints back to count rows. Neither transitivity
    nor a particular end coordinate is needed. -/
theorem row_correct {α : Type} (ψ lf : α → α) (cancel : ∀ x, lf (ψ x) = x)
    (f : α → Nat) (q : α → Option Nat) (p : α) (n : Nat)
    (isolated : Isolated (q ∘ row ψ p)) :
    greedy (f ∘ row ψ p) (q ∘ row ψ p) 0 n =
    emitted (f ∘ row ψ p) (delayed ψ lf q p) 0 n := by
  apply delay_correct _ _ _ isolated
  · intro t
    simp [delayed, edit, row, cancel]
    omega
  · simp [Clear, delayed]

/-- A first-return factorisation can cut at any encoded length, provided
    the second spelling keeps the elapsed input offset. -/
theorem spelling_append (f : Nat → Nat) (d : Hint) (i a b : Nat) :
    spelling f d i (a+b) = spelling f d i a ++ spelling f d (i+a) b := by
  induction a generalizing i with
  | zero => simp [spelling]
  | succ k ih =>
    have h : i+1+k = i+(k+1) := by omega
    simp [Nat.succ_add, spelling, ih, h]

def quartet (f : Nat → Nat) (i : Nat) : Option Nat :=
  if f i = f (i+1) ∧ f i = f (i+2) ∧ f i = f (i+3)
  then some (f i) else none

/-- The constructor tests separation at offsets one and four only. -/
theorem separation (f : Nat → Nat)
    (check : ∀ i, quartet f i ≠ none →
      quartet f (i+1) = none ∧ quartet f (i+4) = none) :
    Isolated (quartet f) := by
  intro i hi j hj hk
  obtain ⟨one, four⟩ := check i hi
  have cases : j = i+1 ∨ j = i+2 ∨ j = i+3 ∨ j = i+4 := by omega
  rcases cases with h | h | h | h <;> subst j
  · exact one
  · apply Classical.byContradiction
    intro two
    simp [quartet] at hi one two
    exact one (hi.1.symm.trans hi.2.1) (hi.1.symm.trans hi.2.2)
      ((hi.1.symm.trans hi.2.1).trans two.2.1)
  · apply Classical.byContradiction
    intro three
    simp [quartet] at hi one three
    exact one (hi.1.symm.trans hi.2.1) (hi.1.symm.trans hi.2.2)
      ((hi.1.symm.trans hi.2.2).trans three.1)
  · exact four

end Delayed
