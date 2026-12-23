import LeanBwt.Observability.InductionWiring
import Mathlib.Algebra.BigOperators.Group.Finset.Basic

/- The B4 two-flat representation and logical tape accounting. No recursive
   operands: a pair contains exactly two flat slices. The final sweep
   may encounter a pair more than once via empty-operand forwarding. -/
namespace Decoder.FlatPairs
open LeanBwt Observability

variable {α ι : Type*}

inductive View (α : Type*) where
  | flat (xs : List α)
  | pair (xs ys : List α)

def pieces : View α → List (List α)
  | .flat xs => [xs]
  | .pair xs ys => [xs,ys]

def value (v : View α) := (pieces v).flatten

theorem four (x y : View α) : (pieces x ++ pieces y).length ≤ 4 ∧
    (pieces x ++ pieces y).flatten = value x ++ value y := by
  cases x <;> cases y <;> simp [value, pieces]

-- The tag and the two operand lengths suffice to decide this predicate.
def defer (t : ℕ) : View α → View α → Bool
  | .flat xs, .flat ys => decide (t ≤ xs.length + ys.length)
  | _, _ => false

def refs : View α → ℕ
  | .flat _ => 0
  | .pair _ _ => 1

structure Tape (α ι : Type*) where
  word : ι → View α
  forwarded : ℕ := 0
  eager : ℕ := 0
  emitted : ℕ := 0
  deferred : ℕ := 0
  -- Only pairs have a positive identifier. A forwarded pair keeps
  -- the original identifier even if its source is later overwritten.
  tag : ι → ℕ := fun _ => 0
  slots : ℕ → View α := fun _ => .flat []
  issued : ℕ := 0
  reads : ℕ := 0

def Agree (m : Tape α ι) (w : ι → List α) :=
  (∀ i, value (m.word i) = w i) ∧ m.emitted + m.deferred = m.eager

variable [DecidableEq ι]

-- Never charge a new put for a forwarded handle, even when it is a pair.
def put (t : ℕ) (m : Tape α ι) (x y d : ι) : Tape α ι :=
  let a := m.word x
  let b := m.word y
  let n := (value a).length + (value b).length
  if (value a).isEmpty then
    {m with
      word := Function.update m.word d b, tag := Function.update m.tag d (m.tag y),
      forwarded := m.forwarded + n}
  else if (value b).isEmpty then
    {m with
      word := Function.update m.word d a, tag := Function.update m.tag d (m.tag x),
      forwarded := m.forwarded + n}
  else if defer t a b then
    {m with
      word := Function.update m.word d (.pair (value a) (value b)),
      tag := Function.update m.tag d (m.issued + 1),
      slots := Function.update m.slots (m.issued + 1) (.pair (value a) (value b)),
      issued := m.issued + 1,
      eager := m.eager + n, deferred := m.deferred + n}
  else
    {m with
      word := Function.update m.word d (.flat (pieces a ++ pieces b).flatten),
      tag := Function.update m.tag d 0, reads := m.reads + refs a + refs b,
      eager := m.eager + n, emitted := m.emitted + n}

theorem put_ok (t : ℕ) (m : Tape α ι) {w : ι → List α} (h : Agree m w) (x y d : ι) :
    Agree (put t m x y d) (Function.update w d (w x ++ w y)) := by
  obtain ⟨words, cost⟩ := h
  unfold put
  dsimp only
  split_ifs with hx hy hd <;> constructor
  all_goals try dsimp only; omega
  all_goals
    intro i
    by_cases hi : i = d
    · subst i
      simp only [Function.update_self]
      try rw [(four (m.word x) (m.word y)).2]
      simp only [value, pieces, List.flatten_cons, List.flatten_nil, List.append_nil] at *
      simp_all
    · simp only [Function.update_of_ne hi]
      exact words i

-- Read only the two orders and widths. The empty-labelled exchange
-- supplies their transitions without constructing the eager payload.
def blank (s : WordIET α ι) : WordIET α ι := {s with word := fun _ => []}

def advance (t : ℕ) (s : WordIET α ι) (m : Tape α ι) : Tape α ι :=
  match ht : s.top, hb : s.bot with
  | [], _ => m
  | _, [] => m
  | _ :: _, _ :: _ =>
    let x := s.top.getLast (by simp [ht])
    let y := s.bot.getLast (by simp [hb])
    if x = y then m
    else if s.width x < s.width y then put t m x y x
    else if s.width y < s.width x then put t m x y y
    else put t m x y x

theorem advance_ok (t : ℕ) (s : WordIET α ι) (m : Tape α ι) (h : Agree m s.word) :
    blank (blank s).step = blank s.step ∧
    Agree (advance t (blank s) m) s.step.word := by
  cases s with
  | mk top bot width word =>
    cases top <;> cases bot <;> dsimp only [blank, advance, WordIET.step] at *
    all_goals try exact ⟨rfl, h⟩
    split_ifs <;> exact ⟨rfl, by first | exact h | exact put_ok _ _ h _ _ _⟩

def replay (t target : ℕ) : ℕ → WordIET α ι → Tape α ι → Tape α ι
  | 0, _, m => m
  | k+1, s, m =>
    if s.totalWidth ≤ target then m
    else replay t target k (blank s.step) (advance t s m)

theorem replay_ok (t target : ℕ) (s : WordIET α ι) (wf : s.WellFormed)
    (m : Tape α ι) (h : Agree m s.word) (k : ℕ) (enough : s.totalWidth ≤ k) :
    Agree (replay t target k (blank s) m) (elimToWidth target s wf).1.word := by
  induction k generalizing s m with
  | zero =>
    have stop : s.totalWidth ≤ target := by omega
    simpa only [replay, elimToWidth, stop, ↓reduceDIte] using h
  | succ k ih =>
    rw [replay, elimToWidth]
    have eq : (blank s).totalWidth = s.totalWidth := rfl
    rw [eq]
    split_ifs with stop
    · exact h
    have pos : 0 < s.totalWidth := by omega
    have top : s.top ≠ [] := fun ht => by simp [WordIET.totalWidth, ht] at pos
    have bot : s.bot ≠ [] := fun hb =>
      top (List.eq_nil_of_length_eq_zero (by rw [wf.2.2.1.length_eq, hb]; rfl))
    have less := (WordIET.step_totalWidth wf top bot).2
    obtain ⟨shape, words⟩ := advance_ok t s m h
    rw [shape]
    exact ih s.step (WordIET.step_wellFormed wf) _ words (by omega)

-- The sibling counter includes appends which A1 forwards. Link all
-- three choices back to it, including empty inputs and self-closures.
def volume (m : Tape α ι) := m.eager + m.forwarded

theorem put_volume (t : ℕ) (m : Tape α ι) {w : ι → List α} (h : Agree m w) (x y d : ι) :
    volume (put t m x y d) = volume m + ((w x).length + (w y).length) := by
  simp only [volume, put, h.1]
  split_ifs <;> dsimp only <;> omega

theorem advance_volume (t : ℕ) (s : WordIET α ι) (m : Tape α ι) (h : Agree m s.word)
    (ht : s.top ≠ []) (hb : s.bot ≠ []) :
    let x := s.top.getLast ht
    let y := s.bot.getLast hb
    volume (advance t (blank s) m) = volume m +
      (if x = y then 0 else (s.word x).length + (s.word y).length) := by
  cases s with
  | mk top bot width word =>
    cases top <;> cases bot <;> try contradiction
    dsimp only [blank, advance] at *
    split_ifs
    · simp
    all_goals exact put_volume _ _ h _ _ _

theorem replay_volume (t target : ℕ) (s : WordIET α ι) (wf : s.WellFormed)
    (m : Tape α ι) (h : Agree m s.word) (k : ℕ) (enough : s.totalWidth ≤ k) :
    volume (replay t target k (blank s) m) = volume m + elimPutBytes target s wf := by
  induction k generalizing s m with
  | zero =>
    have stop : s.totalWidth ≤ target := by omega
    rw [replay, elimPutBytes, dite_eq_left stop, Nat.add_zero]
  | succ k ih =>
    rw [replay, elimPutBytes, show (blank s).totalWidth = s.totalWidth from rfl]
    split_ifs with stop
    · simp
    have pos : 0 < s.totalWidth := by omega
    have top : s.top ≠ [] := fun ht => by simp [WordIET.totalWidth, ht] at pos
    have bot : s.bot ≠ [] := fun hb =>
      top (List.eq_nil_of_length_eq_zero (by rw [wf.2.2.1.length_eq, hb]; rfl))
    have less := (WordIET.step_totalWidth wf top bot).2
    obtain ⟨shape, words⟩ := advance_ok t s m h
    rw [shape, ih s.step (WordIET.step_wellFormed wf) _ words (by omega),
      advance_volume t s m h top bot, Nat.add_assoc]

theorem audit (t target : ℕ) (s : WordIET α ι) (wf : s.WellFormed) :
    let m := replay t target s.totalWidth (blank s) {word := fun i => .flat (s.word i)}
    (∀ i, value (m.word i) = (elimToWidth target s wf).1.word i) ∧
    m.emitted + m.deferred = m.eager ∧ m.eager + m.forwarded = elimPutBytes target s wf := by
  let initial : Tape α ι := {word := fun i => .flat (s.word i)}
  have h : Agree initial s.word := by simp [Agree, initial, value, pieces]
  have ok := replay_ok t target s wf initial h _ (le_refl _)
  refine ⟨ok.1, ok.2, ?_⟩
  exact (replay_volume t target s wf initial h _ (le_refl _)).trans (Nat.zero_add _)

-- A table keyed by handle (not label). Cache each resolved value at
-- its own index. A second reference therefore costs zero payload.
def due : View α → ℕ
  | .flat _ => 0
  | .pair xs ys => xs.length + ys.length

def resolve : List ι → (ι → View α) → (ι → View α) × ℕ
  | [], a => (a,0)
  | i :: is, a =>
    let r := resolve is (Function.update a i (.flat (value (a i))))
    (r.1, due (a i) + r.2)

theorem seal_ok (ids : List ι) (a : ι → View α) :
    (∀ i, (resolve ids a).1 i = if i ∈ ids then .flat (value (a i)) else a i) ∧
    (resolve ids a).2 = ∑ i ∈ ids.toFinset, due (a i) := by
  induction ids generalizing a with
  | nil => simp [resolve]
  | cons i is ih =>
    let b := Function.update a i (.flat (value (a i)))
    obtain ⟨words, charge⟩ := ih b
    have zero : due (b i) = 0 := by simp [b, due]
    have same (j : ι) (ne : j ≠ i) : b j = a j := by simp [b, ne]
    change (∀ j, (resolve is b).1 j = if j ∈ i :: is then .flat (value (a j)) else a j) ∧
      due (a i) + (resolve is b).2 = _
    constructor
    · intro j
      rw [words]
      by_cases e : j = i
      · subst j; simp [b, value, pieces]
      · simp [same j e, e]
    · rw [charge, List.toFinset_cons, ← Finset.sum_erase_add _ _ (Finset.mem_insert_self i _)]
      rw [Finset.erase_insert_eq_erase, add_comm]
      congr 1
      have drop : ∑ j ∈ is.toFinset, due (b j) =
          ∑ j ∈ is.toFinset.erase i, due (b j) := by
        by_cases hi : i ∈ is.toFinset
        · exact (show ∑ j ∈ is.toFinset.erase i, due (b j) = ∑ j ∈ is.toFinset, due (b j) by
            simpa only [zero, Nat.add_zero] using
              Finset.sum_erase_add (is.toFinset) (fun j => due (b j)) hi).symm
        · simp [Finset.erase_eq_of_notMem hi]
      rw [drop]
      apply Finset.sum_congr rfl
      intro j hj
      rw [same _ (Finset.mem_erase.mp hj).1]

-- Connect the memo to the sibling observer. The handle assignment can
-- alias arbitrarily, provided dereferencing it gives the current words.
theorem seal_view {κ : Type*} [DecidableEq κ] (s : WordIET α ι) (ref : ι → κ)
    (a : κ → View α) (link : ∀ i, value (a (ref i)) = s.word i) :
    let ids := s.bot.map ref
    let r := resolve ids a
    SameFuncView {s with word := fun i => value (r.1 (ref i))} s ∧
      r.2 = ∑ i ∈ ids.toFinset, due (a i) := by
  obtain ⟨words, bill⟩ := seal_ok (s.bot.map ref) a
  refine ⟨?_, bill⟩
  have eq : (fun i => value ((resolve (s.bot.map ref) a).1 (ref i))) = s.word := by
    funext i
    rw [words]
    split
    · simpa only [value, pieces, List.flatten_cons, List.flatten_nil, List.append_nil]
        using link i
    · exact link i
  rw [eq]
  exact ⟨rfl, fun _ _ => rfl, fun _ _ => rfl⟩

end Decoder.FlatPairs
