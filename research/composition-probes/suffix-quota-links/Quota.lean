import Fence

/-!
# Selectively extensible words

The original table contains one command per retained row. A protected
target cannot be hidden. On a decreasing unprotected arrow the successor
is taken unless it is already a compound whose leading letter forbids
further extension. This gives a local rule, an alternating expansion and
a cheap pair-minus-triple objective on any finite permutation.
-/
open LeanBwt
open scoped Classical
namespace Quota

section
variable {α : Type*} (π : Equiv.Perm α) (t : α → ℕ) (pins : Set α)
    (cold : α → Prop)

abbrev arc := Fenced.takes π t pins

/-- A decision at every source, including sources which are themselves
hidden. Only the child's *own* decision matters. -/
def solves (d : α → Prop) : Prop :=
  ∀ x, d x ↔ arc π t pins x ∧ ¬(cold (π x) ∧ d (π x))

/-- This intentionally slow evaluator uses depth as fuel. At each
decreasing edge the remaining required fuel falls by at least one. -/
def eval : ℕ → α → Prop
  | 0, _ => False
  | k+1, x => arc π t pins x ∧ ¬(cold (π x) ∧ eval k (π x))

theorem stable {k : ℕ} {x : α} (h : t x ≤ k) :
    eval π t pins cold k x ↔ eval π t pins cold (k+1) x := by
  induction k generalizing x with
  | zero =>
    have no : ¬arc π t pins x := by
      intro a
      obtain ⟨_, _, _⟩ := a
      omega
    simp [eval, no]
  | succ k ih =>
    by_cases ok : arc π t pins x
    · have lt := ok.2.2
      have e := ih (x := π x) (by omega)
      have he : ∀ l, eval π t pins cold (l+1) x ↔ (arc π t pins x ∧ ¬(cold (π x) ∧ eval π t pins cold l (π x))) := by intro l; rw [eval]
      rw [he k, he (k+1), e]
    · simp [eval, ok]

theorem exists_rule (n : ℕ) (ht : ∀ x, t x ≤ n) :
    solves π t pins cold (eval π t pins cold n) := by
  intro x
  rw [stable π t pins cold (ht x), eval]

/-- The algebraic decision turns terminal compounds into additional
proof pins. No array of these additional pins has to be made. -/
def extra (d : α → Prop) : Set α := {y | y ∈ pins ∨ (cold y ∧ d y)}

variable {π t pins cold} {d : α → Prop}
theorem edge (rule : solves π t pins cold d) (x : α) :
    Fenced.takes π t (extra pins cold d) x ↔ d x := by
  rw [rule x]
  simp only [Fenced.takes, arc, extra, Set.mem_ofPred_eq]
  tauto

theorem pin_kept (x : α) (h : x ∈ pins) :
    x ∈ Fenced.heads π t (extra pins cold d) :=
  Fenced.pin_visible _ _ _ (Or.inl h)

/-- Quota coding needs the correct local suffix-append equation even
at inactive rows. The reusable result is the marked first return. -/
theorem readout {β : Type*} [Fintype α] {L W : α → List β} {J : α → α}
    (rule : solves π t pins cold d)
    (join : ∀ x, (W x, J x) = if d x then (L x ++ W (π x), J (π x)) else (L x, π x))
    {x : α} (hx : x ∈ Fenced.heads π t (extra pins cold d)) :
    (W x, J x) =
      (Fenced.expand π L x (firstReturnTime π (Fenced.heads π t (extra pins cold d)) x hx),
       (firstReturn π (Fenced.heads π t (extra pins cold d)) ⟨x,hx⟩).val) := by
  apply Fenced.live_step π t _ _ hx
  intro u
  rw [edge rule, join u]

end

section
variable {α : Type*} (π : Equiv.Perm α) (t : α → ℕ) (pins : Set α)
    (cold d : α → Prop)

/-- `path j` has j+1 arrows with j non-extensible interior labels. -/
def path : ℕ → α → Prop
  | 0, x => arc π t pins x
  | j+1, x => arc π t pins x ∧ cold (π x) ∧ path j (π x)

/-- The suffix of a possible path for which the last arrow is
actually selected. -/
def actual : ℕ → α → Prop
  | 0, x => d x
  | j+1, x => arc π t pins x ∧ cold (π x) ∧ actual j (π x)

variable {π t pins cold d}
theorem pair (rule : solves π t pins cold d) (j : ℕ) (x : α) :
    (path π t pins cold j x ↔ actual π t pins cold d j x ∨ actual π t pins cold d (j+1) x) ∧
    ¬(actual π t pins cold d j x ∧ actual π t pins cold d (j+1) x) := by
  induction j generalizing x with
  | zero =>
    have h := rule x
    simp only [path, actual]
    tauto
  | succ j ih =>
    have h := ih (π x)
    have ha : ∀ l, actual π t pins cold d (l+1) x ↔ (arc π t pins x ∧ cold (π x) ∧ actual π t pins cold d l (π x)) := by intro l; rw [actual]
    rw [path, ha j, ha (j+1)]
    tauto

theorem descent (j : ℕ) (x : α) (p : path π t pins cold j x) : j+1 < t x := by
  induction j generalizing x with
  | zero =>
    rw [path] at p
    obtain ⟨_, _, _⟩ := p
    omega
  | succ j ih =>
    rw [path] at p
    have := ih _ p.2.2
    have lt := p.1.2.2
    omega

variable [Fintype α]
noncomputable def count (p : α → Prop) : ℕ := (Finset.univ.filter p).card

theorem split (rule : solves π t pins cold d) (j : ℕ) :
    count (path π t pins cold j) = count (actual π t pins cold d j) +
      count (actual π t pins cold d (j+1)) := by
  simp only [count, Finset.card_filter, ← Finset.sum_add_distrib]
  apply Finset.sum_congr rfl
  intro x _
  have h := pair rule j x
  split_ifs <;> first | rfl | tauto

theorem two (rule : solves π t pins cold d) :
    count (path π t pins cold 0) - count (path π t pins cold 1) ≤ count d ∧
      count d ≤ count (path π t pins cold 0) := by
  have eq : actual π t pins cold d 0 = d := by funext x; rw [actual]
  rw [split rule 0, split rule 1, eq, Nat.zero_add]
  omega

/-- All alternating prefixes over the *same* graph, with no need to
tabulate which joins are consumed during the marked walk. -/
noncomputable def alternating (σ : Equiv.Perm α) (rank : α → ℕ) (P : Set α)
    (stop : α → Prop) : ℕ → ℕ → ℤ
  | 0, _ => 0
  | k+1, j => (count (path σ rank P stop j) : ℤ) - alternating σ rank P stop k (j+1)

theorem exact_count (rule : solves π t pins cold d) (k j : ℕ)
    (bounded : ∀ x, t x ≤ j+k+1) :
    alternating π t pins cold k j = (count (actual π t pins cold d j) : ℤ) := by
  induction k generalizing j with
  | zero =>
    have eq : actual π t pins cold d j = fun _ => False := by
      funext x
      apply propext
      constructor
      · intro h
        have := descent j x ((pair rule j x).1.mpr (.inl h))
        have := bounded x
        omega
      · simp
    simp [alternating, eq, count]
  | succ k ih =>
    rw [alternating, split rule, ih (j+1) (by intro x; have := bounded x; omega)]
    omega

theorem ledger (rule : solves π t pins cold d) (k : ℕ) (bounded : ∀ x, t x ≤ k+1) :
    Fenced.vertices π t (extra pins cold d) + alternating π t pins cold k 0 =
      (Fintype.card α : ℤ) := by
  have eq : actual π t pins cold d 0 = Fenced.takes π t (extra pins cold d) := by
    funext x
    rw [actual, edge rule]
  rw [exact_count rule k 0 (by simpa), eq]
  have h := Fenced.balance π t (extra pins cold d)
  change _ + (count (Fenced.takes π t (extra pins cold d)) : ℤ) = _
  unfold Fenced.cuts at h
  unfold count
  omega

end

/-- There is no special equality hole in a comparison-and-select.
Wraparound of the speculative add is immaterial on a miss. -/
theorem select {s c q w : ℕ} (base single v : ℕ) (hw : w < s) :
    (if c*s+w < q*s then (c*s+w)+base*s else single*s+v) =
    if c < q then (c+base)*s+w else single*s+v := by
  by_cases h : c < q
  · have m := Nat.mul_le_mul_right s (show c + 1 ≤ q by omega)
    rw [Nat.succ_mul] at m
    rw [ite_eq_left (by omega), ite_eq_left h, Nat.add_mul]
    omega
  · have m := Nat.mul_le_mul_right s (show q ≤ c by omega)
    rw [ite_eq_right (by omega), ite_eq_right h]

theorem slots {live hidden n p : ℕ} (hp : p ≤ n) :
    (live+n+p*live) + (hidden+(n-p)*live) = (live+hidden)+n*(live+1) := by
  rw [Nat.sub_mul, Nat.mul_add, Nat.mul_one]
  have := Nat.mul_le_mul_right live hp
  omega
end Quota
