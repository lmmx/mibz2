import LeanBwt.Cost
import LeanBwt.LiteralMonotone
import Mathlib.Data.Finset.Card

/-!
A directed neighbour pair buys one continuation. A queue cover is represented
by its set of internal directed pairs. Any subset of an order is a queue
cover, obtained by cutting that order at the missing pairs. This convention
includes isolated vertices. No adjacency wraps from the last row to the first.
-/

set_option autoImplicit false

namespace LeanBwt.SharedQueue

open Finset

section Counts
variable {E : Type*} [DecidableEq E]

/-- Common continuation count subtracted from the number of rows. -/
def pieces (m : ℕ) (X Q : Finset E) := m - (X ∩ Q).card

/-- Exact slack. A continuation in neither map wastes one slot. A common
continuation outside the chart also costs one. -/
theorem account (m : ℕ) (X Y Q : Finset E) (hx : X.card ≤ m)
    (hy : Y.card ≤ m) (hq : Q.card ≤ m) :
    pieces m X Q + pieces m Y Q =
    pieces m X Y + (m - Q.card) + ((X ∩ Y) \ Q).card + (Q \ (X ∪ Y)).card := by
  have ht : (X ∩ Q) ∩ (Y ∩ Q) = (X ∩ Y) ∩ Q := by
    ext e
    simp only [mem_inter]
    tauto
  have hu : (X ∩ Q) ∪ (Y ∩ Q) = Q ∩ (X ∪ Y) := by
    ext e
    simp only [mem_union, mem_inter]
    tauto
  have h := card_union_add_card_inter (X ∩ Q) (Y ∩ Q)
  rw [ht, hu] at h
  have a := card_sdiff_add_card_inter (X ∩ Y) Q
  have b := card_sdiff_add_card_inter Q (X ∪ Y)
  have c := card_le_card (inter_subset_left (s₁ := X) (s₂ := Q))
  have d := card_le_card (inter_subset_left (s₁ := Y) (s₂ := Q))
  have e := card_le_card (inter_subset_left (s₁ := X) (s₂ := Y))
  unfold pieces
  omega

theorem common (m : ℕ) (X Y Q : Finset E) (hx : X.card ≤ m)
    (hy : Y.card ≤ m) (hq : Q.card ≤ m) :
    (m - Q.card) + max (m - Q.card) (pieces m X Y) ≤
      pieces m X Q + pieces m Y Q := by
  have h := account m X Y Q hx hy hq
  have a := card_le_card (inter_subset_right (s₁ := X) (s₂ := Q))
  have b := card_le_card (inter_subset_right (s₁ := Y) (s₂ := Q))
  unfold pieces at *
  omega

/-- A cut of X attains the unrestricted minimum for any positive queue
count q. Covers constrained by byte membership need not attain it. -/
theorem sharp (m q : ℕ) (X Y : Finset E) (hx : X.card + 1 = m)
    (hy : Y.card + 1 = m) (hq : 1 ≤ q) (hm : q ≤ m) :
    ∃ Q ⊆ X, Q.card = m - q ∧ pieces m X Q = q ∧
      pieces m Y Q = max q (pieces m X Y) := by
  have hxy : X ∩ Y ⊆ X := inter_subset_left
  by_cases h : (X ∩ Y).card ≤ m - q
  · obtain ⟨Q,h1,h2,h3⟩ := exists_subsuperset_card_eq hxy h (by omega)
    have h4 : Y ∩ Q = X ∩ Y := by
      apply Subset.antisymm
      · exact fun _ he => mem_inter.mpr ⟨h2 (mem_inter.mp he).2, (mem_inter.mp he).1⟩
      · exact fun _ he => mem_inter.mpr ⟨(mem_inter.mp he).2, h1 he⟩
    refine ⟨Q,h2,h3,?_⟩
    unfold pieces
    rw [inter_eq_right.mpr h2, h4]
    omega
  · obtain ⟨Q,h1,h2⟩ := exists_subset_card_eq (Nat.le_of_not_le h)
    have a : Q ⊆ X := h1.trans hxy
    have b : Q ⊆ Y := h1.trans inter_subset_right
    refine ⟨Q,a,h2,?_⟩
    unfold pieces
    rw [inter_eq_right.mpr a,inter_eq_right.mpr b]
    omega

/-- Reordering the second chart needs a conversion. Charge its
maximal consecutive pieces, including the heads of the new queues. -/
theorem bridge (m : ℕ) (X Y Q R : Finset E) (hx : X.card ≤ m)
    (hy : Y.card ≤ m) (hq : Q.card ≤ m) (hr : R.card ≤ m) :
    pieces m X Y + (m - Q.card) + (m - R.card) ≤
      pieces m X Q + pieces m Q R + pieces m Y R := by
  have a := account m X Y Q hx hy hq
  have b := account m Y Q R hy hq hr
  omega

end Counts

section Images

variable {V : Type*}

def edges (p : Equiv.Perm V) (A : Finset (V × V)) :=
  A.map (Equiv.prodCongr p p).toEmbedding

@[simp] theorem edge_count (p : Equiv.Perm V) (A : Finset (V × V)) :
    (edges p A).card = A.card := by simp [edges]

theorem edges_comp (f g : Equiv.Perm V) (A : Finset (V × V)) :
    edges (g.trans f) A = edges f (edges g A) := by
  unfold edges
  rw [map_map]
  rfl

variable [DecidableEq V]

theorem overlap (m : ℕ) (f g : Equiv.Perm V) (A : Finset (V × V)) :
    pieces m (edges f A) (edges (g.trans f) A) = pieces m A (edges g A) := by
  rw [edges_comp]
  unfold pieces
  change m - ((A.map (Equiv.prodCongr f f).toEmbedding) ∩
    ((edges g A).map (Equiv.prodCongr f f).toEmbedding)).card = _
  rw [← map_inter, card_map]

/-- A is the fixed source order, f and f ∘ g are the two maps.
Q is arbitrary, with one slot per allowed output continuation. -/
theorem composed (m : ℕ) (f g : Equiv.Perm V) (A Q : Finset (V × V))
    (ha : A.card + 1 = m) (hq : Q.card ≤ m) :
    (m - Q.card) + max (m - Q.card) (pieces m A (edges g A)) ≤
    pieces m (edges f A) Q + pieces m (edges (g.trans f) A) Q := by
  rw [← overlap m f g A]
  exact common _ _ _ _ (by rw [edge_count]; omega) (by rw [edge_count]; omega) hq

theorem attained (m q : ℕ) (f g : Equiv.Perm V) (A : Finset (V × V))
    (ha : A.card + 1 = m) (hq : 1 ≤ q) (hm : q ≤ m) :
    ∃ Q ⊆ edges f A, Q.card = m - q ∧ pieces m (edges f A) Q = q ∧
    pieces m (edges (g.trans f) A) Q = max q (pieces m A (edges g A)) := by
  rw [← overlap m f g A]
  exact sharp m q _ _ (by simpa) (by simpa) hq hm

/-- Recover the original subadditivity upper bound from the same identity. -/
theorem upper (m : ℕ) (f g : Equiv.Perm V) (A Q : Finset (V × V))
    (ha : A.card + 1 = m) (hq : Q.card ≤ m) :
    pieces m (edges (g.trans f) A) Q + 1 ≤
      pieces m A (edges g A) + pieces m (edges f A) Q := by
  have h := account m (edges (g.trans f) A) Q (edges f A)
    (by rw [edge_count]; omega) hq (by rw [edge_count]; omega)
  have a : pieces m (edges (g.trans f) A) (edges f A) = pieces m A (edges g A) := by
    rw [← overlap m f g A]
    unfold pieces
    rw [inter_comm]
  have b : pieces m Q (edges f A) = pieces m (edges f A) Q := by
    unfold pieces
    rw [inter_comm]
  rw [a,b,edge_count] at h
  omega

end Images

end LeanBwt.SharedQueue

namespace LeanBwt.SharedQueue
variable {n : ℕ} {α : Type*} [LinearOrder α]

/-- Matching a *flat* byte sequence. No internal word cuts appear. -/
def spells (L : Fin n → α) : Fin n → List α → Fin n → Prop
  | x, [], y => x = y
  | x, a :: w, y => a = L ((lf L).symm x) ∧ spells L ((lf L).symm x) w y

theorem append_spells {L : Fin n → α} {x y z : Fin n} {a b : List α}
    (h : spells L x a y) (i : spells L y b z) : spells L x (a ++ b) z := by
  induction a generalizing x with
  | nil =>
    change x = y at h
    subst x
    exact i
  | cons t w ih =>
    rw [spells] at h
    rw [List.cons_append, spells]
    exact ⟨h.1, ih h.2⟩

/-- Backwards first-return labels, in the order used by LeanBwt.returnWord. -/
theorem ground (L : Fin n → α) (y : Fin n) (r : ℕ) :
    spells L ((lf L)^[r] y)
      (List.ofFn fun j : Fin r => L ((lf L)^[j.val] y)).reverse y := by
  induction r generalizing y with
  | zero => simp [spells]
  | succ r ih =>
    rw [List.ofFn_succ, List.reverse_cons, Function.iterate_succ_apply]
    refine append_spells (y := lf L y) ?_ ?_
    · exact ih (lf L y)
    · simp [spells]

theorem strict {L : Fin n → α} {x y u v : Fin n} {w : List α}
    (h : spells L x w u) (i : spells L y w v) (lt : x < y) : u < v := by
  induction w generalizing x y with
  | nil =>
    change x = u at h
    change y = v at i
    exact h ▸ i ▸ lt
  | cons a w ih =>
    rw [spells] at h i
    apply ih h.2 i.2
    have al := h.1.symm.trans i.1
    have hz := (lf_lt_lf_iff L ((lf L).symm x) ((lf L).symm y)).1 (by simpa using lt)
    rcases hz with bad | ⟨_,good⟩
    · exact (bad.ne al).elim
    · exact good

variable (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]

/-- Emit the word of the arrival row at each forward return. -/
noncomputable def words : S → ℕ → List α
  | _, 0 => []
  | k, j+1 =>
    let y := (firstReturn (lf L) S).symm k
    returnWord (lf L) L S y.val y.property ++ words y j

theorem matches_return (x : S) (j : ℕ) :
    spells L x.val (words L S x j) (((firstReturn (lf L) S).symm^[j] x).val) := by
  induction j generalizing x with
  | zero => simp [words, spells]
  | succ j ih =>
    rw [words, Function.iterate_succ_apply]
    let y := (firstReturn (lf L) S).symm x
    apply append_spells _ (ih y)
    have h : ((lf L)^[firstReturnTime (lf L) S y.val y.property] y.val) = x.val :=
      congrArg Subtype.val ((firstReturn (lf L) S).apply_symm_apply x)
    have a := ground L y.val (firstReturnTime (lf L) S y.val y.property)
    rw [h] at a
    exact a

/-- Strict order for identical j-return concatenations, even if the split
positions differ. The actual inverse of the stable first return is used. -/
theorem equal_word_monotone (x y : S) (j : ℕ) (lt : x.val < y.val)
    (eq : words L S x j = words L S y j) :
    (((firstReturn (lf L) S).symm^[j] x).val) <
    (((firstReturn (lf L) S).symm^[j] y).val) := by
  have hx := matches_return L S x j
  rw [eq] at hx
  exact strict hx (matches_return L S y j) lt

end LeanBwt.SharedQueue

namespace LeanBwt.SharedQueue

/-- Use a common fixed-point time unit. An independently established bound
on pairs and a minimum price per descriptor are the economic hypotheses.
Allow all original wiring to be removed and other new operations to be free. -/
theorem charge {pieces₁ pieces₂ q d pairs m old value need price extra : ℕ}
    (floor : q + max q d ≤ pieces₁ + pieces₂)
    (two : 2 * pairs ≤ m)
    (miss : old + value * (m / 2) < need + price * (q + max q d)) :
    old + value * pairs < need + price * (pieces₁ + pieces₂) + extra := by
  have h₁ := Nat.mul_le_mul_left value (show pairs ≤ m / 2 by omega)
  have h₂ := Nat.mul_le_mul_left price floor
  omega

/-- If the first representation is capped, the product has an individual
floor too. Keeping the existing band count is an extra premise. -/
theorem cap {pieces₁ pieces₂ q d old : ℕ}
    (floor : q + max q d ≤ pieces₁ + pieces₂)
    (limit : pieces₁ ≤ old) : q + max q d - old ≤ pieces₂ := by omega

end LeanBwt.SharedQueue
