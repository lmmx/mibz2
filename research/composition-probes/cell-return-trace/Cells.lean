import Mathlib.Algebra.BigOperators.Group.Finset.Piecewise
import LeanBwt.Cost
import Mathlib.Data.Fintype.BigOperators

/-!
The actions in an indexed first exit are charged once per representative,
including its terminal. This file bounds their number without a single
cycle assumption, describes the precise right-slack rule used when
grouping starts and counts the additional reads of the left-edge index.
-/

open LeanBwt

namespace Cells
section Excursion
variable {α β : Type*} [Fintype α] (π : Equiv.Perm α)
  (S : Set α) [DecidablePred (· ∈ S)]

/-- Before their first returns two walks cannot share a position at
different positive times, including the terminal of either walk. -/
theorem same_time {x y : α} (hx : x ∈ S) (hy : y ∈ S)
    {i j : ℕ} (hi : i < firstReturnTime π S x hx) (hj : j < firstReturnTime π S y hy)
    (he : π^[i+1] x = π^[j+1] y) : i = j := by
  have aux : ∀ {a b : α} (ha : a ∈ S) (hb : b ∈ S) {k l : ℕ},
      l < firstReturnTime π S b hb → π^[k+1] a = π^[l+1] b → l ≤ k := by
    intro a b ha hb k l hl h
    by_contra! hlt
    have heq : a = π^[l-k] b := by
      apply π.injective.iterate (k+1)
      rw [← Function.iterate_add_apply, show k + 1 + (l - k) = l + 1 by omega]
      exact h
    exact iterate_notMem_of_lt_firstReturnTime π S hb (Nat.sub_pos_of_lt hlt)
      (lt_of_le_of_lt (Nat.sub_le l k) hl) (heq ▸ ha)
  exact Nat.le_antisymm (aux hy hx hi he.symm) (aux hx hy hj he)

variable (root : β → α) (keep : ∀ i, root i ∈ S)

/-- Choose any distinct retained representatives, including the case
where the entire retained set is used. A slot indexes a lookup in a
walk from one of them. -/
abbrev Slot := Σ i, Fin (firstReturnTime π S (root i) (keep i))

def row (s : Slot π S root keep) : α := π^[s.2.val+1] (root s.1)

theorem unique_slot (h : Function.Injective root) :
    Function.Injective (row π S root keep) := by
  rintro ⟨a, i, hi⟩ ⟨b, j, hj⟩ he
  change π^[i+1] (root a) = π^[j+1] (root b) at he
  have eq := same_time π S (keep a) (keep b) hi hj he
  subst j
  have eq := h ((π.injective.iterate (i+1)) he)
  subst b
  rfl

/-- The n-slot arena also suffices on a union of cycles missing S. -/
theorem arena [Fintype β] (h : Function.Injective root) :
    ∑ i, firstReturnTime π S (root i) (keep i) ≤ Fintype.card α := by
  have bound := Fintype.card_le_of_injective _ (unique_slot π S root keep h)
  simpa only [Slot, Fintype.card_sigma, Fintype.card_fin] using bound

end Excursion

/-- A sector is either a thick strip or the affine map from a thin
gap to its consecutive ranks. The final sector of a path is the exit. -/
structure Sector where
  lo : ℕ
  hi : ℕ
  dst : ℕ

def Sector.go (s : Sector) (x : ℕ) := s.dst + (x - s.lo)

theorem thin_rank {lo removed x : ℕ} (hl : removed ≤ lo) (hx : lo ≤ x) :
    lo - removed + (x - lo) = x - removed := by omega

/-- A 20-bit delta, including negative translations, decodes exactly. -/
theorem packed (s : Sector) (x : ℕ) (hx : s.lo ≤ x) (hl : s.lo < 1048576)
    (hy : s.go x < 1048576) :
    (x + (1048576 - s.lo + s.dst) % 1048576) % 1048576 = s.go x := by
  unfold Sector.go at *
  omega

def follows (x : ℕ) : List Sector → Prop
  | [] => True
  | s :: ss => (s.lo ≤ x ∧ x < s.hi) ∧ follows (s.go x) ss

def land (x : ℕ) : List Sector → ℕ
  | [] => x
  | s :: ss => land (s.go x) ss

/-- Exactly the running minimum in trace. Start cap at the available
rows in the current root gap, clipped to the root's byte bucket. -/
def slack (x : ℕ) : List Sector → ℕ → ℕ
  | [], cap => cap
  | s :: ss, cap => slack (s.go x) ss (min cap (s.hi - x))

theorem translates (s : Sector) (x d : ℕ) (h : s.lo ≤ x) :
    s.go (x + d) = s.go x + d := by
  unfold Sector.go
  omega

theorem width_exact (path : List Sector) (x d cap : ℕ) (h : follows x path) :
    d < slack x path cap ↔ d < cap ∧ follows (x + d) path := by
  induction path generalizing x cap with
  | nil => simp [slack, follows]
  | cons s ss ih =>
    obtain ⟨⟨hl, _⟩, ht⟩ := h
    rw [slack, ih _ _ ht, follows, translates _ _ _ hl]
    constructor
    · rintro ⟨hd, ht'⟩
      exact ⟨by omega, ⟨by omega, by omega⟩, ht'⟩
    · rintro ⟨hd, ⟨_, hu⟩, ht'⟩
      exact ⟨by omega, ht'⟩

theorem positive_width (path : List Sector) (x cap : ℕ) (h : follows x path)
    (hc : 0 < cap) : 0 < slack x path cap :=
  (width_exact path x 0 cap h).mpr ⟨hc, h⟩

theorem consecutive_landing (path : List Sector) (x d : ℕ) (h : follows x path) :
    land (x + d) path = land x path + d := by
  induction path generalizing x with
  | nil => rfl
  | cons s ss ih =>
    obtain ⟨⟨hl, _⟩, ht⟩ := h
    rw [land, land, translates _ _ _ hl, ih _ ht]

/-- A's ordinal increment equals the number of cuts in (origin,x].
Each interior cut is counted exactly at its right-side event rows. -/
def cutsTo (cuts : Finset ℕ) (x : ℕ) := (cuts.filter (· ≤ x)).card

theorem cut_increment (cuts : Finset ℕ) {o x : ℕ} (h : o ≤ x) :
    cutsTo cuts x - cutsTo cuts o =
      ∑ t ∈ cuts, if o < t ∧ t ≤ x then 1 else 0 := by
  have add : cutsTo cuts o + ∑ t ∈ cuts, (if o < t ∧ t ≤ x then 1 else 0) =
      cutsTo cuts x := by
    unfold cutsTo
    simp only [Finset.card_filter]
    rw [← Finset.sum_add_distrib]
    apply Finset.sum_congr rfl
    intro t _
    split_ifs <;> omega
  omega

theorem correction_reads (events cuts : Finset ℕ) (origin : ℕ → ℕ)
    (h : ∀ x, origin x ≤ x) :
    ∑ x ∈ events, (cutsTo cuts x - cutsTo cuts (origin x)) =
      ∑ t ∈ cuts, (events.filter fun x => origin x < t ∧ t ≤ x).card := by
  simp_rw [cut_increment cuts (h _)]
  rw [Finset.sum_comm]
  simp_rw [Finset.card_filter]

end Cells
