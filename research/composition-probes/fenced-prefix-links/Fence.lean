import LeanBwt.Cost

/-!
# Counting a prefix-closed link table

Only one primitive here knows about BWT or a particular elimination.
The rest holds on any graph of packed commands whose successor is a
permutation. Layer zero is opaque. A pin must remain a source.
-/

open LeanBwt
open scoped Classical

namespace Fenced

/-- An eligible suffix occupies an integer interval strictly below the fence.
The payload digits are independent: v is the old destination and w the
destination *of* v's already assembled word. -/
theorem min_add {stride c f v w : ℕ} (base : ℕ)
    (hv : v < stride) (hw : w < stride) (gap : c ≠ f) :
    base * stride + min (c * stride + w) (f * stride + v) =
      if c < f then (base + c) * stride + w else (base + f) * stride + v := by
  split
  next h =>
    have le := Nat.mul_le_mul_right stride (show c + 1 ≤ f by omega)
    rw [Nat.succ_mul] at le
    rw [min_eq_left (by omega), Nat.add_mul, Nat.add_assoc]
  next h =>
    have le := Nat.mul_le_mul_right stride (show f + 1 ≤ c by omega)
    rw [Nat.succ_mul] at le
    rw [min_eq_right (by omega), Nat.add_mul, Nat.add_assoc]

/-- A code at the threshold can keep its wrong payload. -/
theorem missing_gap : min (1 * 4 + 0) (1 * 4 + 1 : ℕ) ≠ 1 * 4 + 1 := by decide

/-- A partial final OutQ epoch admits an equally wide frame inside m.
No modulo operation discards a bit of any valid rebased rank. -/
theorem frame {m width epoch v : ℕ} (size : width ≤ m)
    (lo : epoch ≤ v) (hi : v < epoch + width) (legal : v < m) :
    let start := min epoch (m - width)
    start + width ≤ m ∧ (epoch - start) + (v - epoch) < width ∧
      start + ((epoch - start) + (v - epoch)) = v := by
  dsimp
  omega

/-- If b strictly follows the first command in a merged slot then b differs
from its first letter a. The landing rank y is outside the bucket of a.
Any replacement on the same side answers both bounds of each subquery. -/
theorem exterior {left right lo hi y z : ℕ}
    (below : left ≤ lo) (inside : lo ≤ hi) (above : hi ≤ right)
    (side : (y < left ∧ z < left) ∨ (right ≤ y ∧ right ≤ z)) :
    (y < lo ↔ z < lo) ∧ (y < hi ↔ z < hi) ∧ ¬(lo ≤ y ∧ y < hi) := by
  omega

section
variable {α : Type*} (π : Equiv.Perm α) (layer : α → ℕ) (pins : Set α)

/-- The entries whose target is hidden when the previous layers are complete. -/
def takes (x : α) : Prop :=
  π x ∉ pins ∧ 0 < layer (π x) ∧ layer (π x) < layer x

def heads : Set α := {x | ¬takes π layer pins (π.symm x)}

theorem pin_visible {x : α} (h : x ∈ pins) : x ∈ heads π layer pins := by
  simp [heads, takes, h]

theorem hidden (x : α) :
    π x ∉ heads π layer pins ↔ takes π layer pins x := by
  simp [heads]

variable [Fintype α]

noncomputable def cuts : ℕ := (Finset.univ.filter (takes π layer pins)).card
noncomputable def vertices : ℕ :=
  (Finset.univ.filter (fun x => x ∈ heads π layer pins)).card

/-- Exact logical work. In particular, a suffix present in two stored words
is charged as a deletion only once. No single-cycle hypothesis here. -/
theorem balance :
    vertices π layer pins + cuts π layer pins = Fintype.card α := by
  have eq : vertices π layer pins =
      (Finset.univ.filter (fun x => ¬takes π layer pins x)).card := by
    unfold vertices
    rw [Finset.card_filter, Finset.card_filter]
    rw [← π.symm.sum_comp (fun x => if ¬takes π layer pins x then (1 : ℕ) else 0)]
    apply Finset.sum_congr rfl
    intro i _
    by_cases hi : takes π layer pins (π.symm i) <;> simp [heads, hi]
  rw [eq, Nat.add_comm]
  exact Finset.card_filter_add_card_filter_not (takes π layer pins)

/-- A return path uses at most the initial layer count or one command. This bounds dictionary depth even for disconnected inputs. -/
theorem path_cap (x : α) (hx : x ∈ heads π layer pins) :
    firstReturnTime π (heads π layer pins) x hx ≤ max 1 (layer x) := by
  let r := firstReturnTime π (heads π layer pins) x hx
  have pos : 0 < r := firstReturnTime_pos π _ x hx
  have step : ∀ j, j < r →
      (j = 0 ∨ 0 < layer (π^[j] x)) ∧ layer (π^[j] x) + j ≤ layer x := by
    intro j
    induction j with
    | zero => simp
    | succ j ih =>
      intro hj
      have hiddenNext := iterate_notMem_of_lt_firstReturnTime π _ hx (Nat.succ_pos j) hj
      rw [Function.iterate_succ_apply'] at hiddenNext ⊢
      obtain ⟨_, positive, desc⟩ := (hidden π layer pins (π^[j] x)).mp hiddenNext
      have bound := (ih (by omega)).2
      exact ⟨Or.inr positive, by omega⟩
  change r ≤ max 1 (layer x)
  have last := step (r - 1) (by omega)
  omega

end

/-- Link the physical table size to the readout count of LeanBwt.Cost.
The table supplied to the constructor has one entry per original visit.
The arithmetic holds for any permutation in that space. Interpreting it
as this decoder's visits also requires that it be the wired successor. -/
theorem cost_partition {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : WordIET.Represents π L S)
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (cycle : ∀ u v : Fin n, ∃ k, π.symm^[k] u = v)
    {p : Fin n} (hp : p.val < S.totalWidth) {r : ℕ}
    (hr : r < (S.wordAt p.val).length)
    (succ : Equiv.Perm (Fin S.totalWidth)) (t : Fin S.totalWidth → ℕ)
    (a : Set (Fin S.totalWidth)) :
    vertices succ t a + cuts succ t a = readoutTourLength S h.wf hw p.val hp r n ∧
      (tourWords S p.val S.totalWidth).length = n := by
  obtain ⟨mass, visits⟩ := tourLength_eq_totalWidth_of_singleCycle h hw cycle hp hr
  rw [visits, balance, Fintype.card_fin]
  exact ⟨rfl, mass⟩

section
variable {α β : Type*} (π : Equiv.Perm α) (layer : α → ℕ) (pins : Set α)

/-- Uncontracted command stream, with arbitrary command words. -/
def expand (L : α → List β) (x : α) : ℕ → List β
  | 0 => []
  | k + 1 => L x ++ expand L (π x) k

/-- The local equation solved in increasing layer order, also at
nodes that will eventually be hidden. The underlying arrow must be
the true successor in command order. -/
def satisfies (L W : α → List β) (J : α → α) : Prop :=
  ∀ x, (W x, J x) = if takes π layer pins x then
    (L x ++ W (π x), J (π x)) else (L x, π x)

/-- Follow the local equations until the first visible destination.
The induction does not assume that the *current* command is visible. -/
theorem solve_until {L W : α → List β} {J : α → α}
    (hw : satisfies π layer pins L W J) {k : ℕ} {x : α}
    (pos : 0 < k) (stop : π^[k] x ∈ heads π layer pins)
    (interior : ∀ j, 0 < j → j < k → π^[j] x ∉ heads π layer pins) :
    (W x, J x) = (expand π L x k, π^[k] x) := by
  induction k generalizing x with
  | zero => omega
  | succ k ih =>
    rw [hw x, expand, Function.iterate_succ_apply]
    cases k with
    | zero =>
      change π x ∈ heads π layer pins at stop
      have h : ¬takes π layer pins x := mt (hidden π layer pins x).mpr (by simpa)
      simp [h, expand]
    | succ k =>
      have yes : takes π layer pins x := (hidden π layer pins x).mp
        (interior 1 (by omega) (by omega))
      rw [ite_eq_left yes]
      rw [Function.iterate_succ_apply] at stop
      have t := ih (x := π x) (by omega) stop (by
        intro j hj lt
        have step := interior (j + 1) (by omega) (by omega)
        rwa [Function.iterate_succ_apply] at step)
      obtain ⟨a, b⟩ := Prod.mk.inj t
      rw [a, b]

/-- Every surviving command spells exactly its old excursion and
lands at the first return. No connectedness or single-byte condition. -/
theorem live_step [Fintype α] {L W : α → List β} {J : α → α}
    (hw : satisfies π layer pins L W J) {x : α}
    (hx : x ∈ heads π layer pins) :
    (W x, J x) = (expand π L x (firstReturnTime π (heads π layer pins) x hx),
      (firstReturn π (heads π layer pins) ⟨x, hx⟩).val) := by
  apply solve_until π layer pins hw (firstReturnTime_pos π _ x hx)
    (iterate_firstReturnTime_mem π _ x hx)
  intro j hj lt
  exact iterate_notMem_of_lt_firstReturnTime π _ hx hj lt

end
end Fenced
