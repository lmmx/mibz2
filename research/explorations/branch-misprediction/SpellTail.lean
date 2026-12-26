import LeanBwt.Cost

/-!
# Spelling branch counts on a finite first return

Let T be the complement of the retained rows S. H k counts starts of
k consecutive T rows, and L k counts retained rows whose unedited
return words exceed k. No transitivity hypothesis is needed for the
row-count identity. A marked orbit may be smaller than that population.
-/

namespace LeanBwt.SpellTail

variable {α β : Type} [Fintype α] (π : Equiv.Perm α)
  (S : Set α) [DecidablePred (· ∈ S)]

def outside (k : ℕ) (x : α) : ℕ :=
  if ∀ j : Fin k, π^[j.val] x ∉ S then 1 else 0

def H (k : ℕ) : ℕ := ∑ x, outside π S k x

def onLong (b : α → β) (k : ℕ) (x : α) : ℕ :=
  if h : x ∈ S then if k < (returnWord π b S x h).length then 1 else 0 else 0

def L (b : α → β) (k : ℕ) : ℕ := ∑ x, onLong π S b k x

/-- The k thick successors of a retained row precede its first return. -/
theorem successors (k : ℕ) (x : α) (hx : x ∈ S) :
    (∀ j : Fin k, π^[j.val] (π x) ∉ S) ↔ k < firstReturnTime π S x hx := by
  constructor
  · intro h
    by_contra hle
    have hp := firstReturnTime_pos π S x hx
    let j : Fin k := ⟨firstReturnTime π S x hx - 1, by omega⟩
    apply h j
    rw [← Function.iterate_succ_apply, show j.val.succ = firstReturnTime π S x hx by
      dsimp [j]; omega]
    exact iterate_firstReturnTime_mem π S x hx
  · intro h j
    rw [← Function.iterate_succ_apply]
    exact iterate_notMem_of_lt_firstReturnTime π S hx (by omega) (by omega)

/-- Split the predecessors of all k-windows into retained and thick. -/
theorem split (b : α → β) (k : ℕ) (x : α) :
    outside π S (k+1) x + onLong π S b k x = outside π S k (π x) := by
  have h : (∀ j : Fin (k+1), π^[j.val] x ∉ S) ↔
      x ∉ S ∧ ∀ j : Fin k, π^[j.val] (π x) ∉ S := by
    constructor
    · exact fun h => ⟨h 0, fun j => h j.succ⟩
    · rintro ⟨h0,hs⟩
      exact Fin.cases h0 hs
  by_cases hx : x ∈ S
  · simp [outside, onLong, h, hx, successors π S k x hx]
  · simp [outside, onLong, h, hx]

theorem survival (b : α → β) (k : ℕ) :
    H π S (k+1) + L π S b k = H π S k := by
  unfold H L
  rw [← Finset.sum_add_distrib]
  simp_rw [split π S b k]
  exact Equiv.sum_comp π (outside π S k)

/-- The width eliminated by Cost.lean gives a first moment. Every LONG
    dispatch consumes at least k of those eliminated rows. -/
theorem budget (b : α → β) (k : ℕ) :
    H π S (k+1) + k * L π S b k ≤ H π S 1 := by
  induction k with
  | zero => simp
  | succ k ih =>
    have hmono : L π S b (k+1) ≤ L π S b k := by
      have hm (x : α) : onLong π S b (k+1) x ≤ onLong π S b k x := by
        unfold onLong
        split
        · split <;> split <;> omega
        · exact Nat.le_refl _
      let gap := fun x => onLong π S b k x - onLong π S b (k+1) x
      have hsum : L π S b k = L π S b (k+1) + ∑ x, gap x := by
        unfold L
        rw [← Finset.sum_add_distrib]
        exact Finset.sum_congr rfl fun x _ => (Nat.add_sub_of_le (hm x)).symm
      omega
    have hm := Nat.mul_le_mul_left k hmono
    have h := survival π S b (k+1)
    rw [Nat.succ_mul]
    omega

/-- Specialise to the *actual* WordIET labels returned by Cost.elimToWidth.
    The representation theorem connects the row count to the return map. -/
theorem elimTail {n : ℕ} {ι : Type} [DecidableEq ι] {p : Equiv.Perm (Fin n)}
    {b : Fin n → β} {A : WordIET β ι} (h : A.Represents p b)
    (hw : ∀ a ∈ A.top, 0 < (A.word a).length) (target k : ℕ) :
    let B := (elimToWidth target A h.wf).1
    let K := WordIET.activePrefix n B.totalWidth
    H p K (k+1) + (∑ i : Fin n, if i.val < B.totalWidth then
      if k < (B.wordAt i.val).length then 1 else 0 else 0) = H p K k := by
  let B := (elimToWidth target A h.wf).1
  have hb : B.Represents p b := (elimToWidth_represents target h hw).1
  change H p _ _ + _ = H p _ _
  refine Eq.trans ?_ (survival p (WordIET.activePrefix n B.totalWidth) b k)
  congr 1
  apply Finset.sum_congr rfl
  intro i _
  change (if i.val < B.totalWidth then
      if k < (B.wordAt i.val).length then 1 else 0 else 0) =
    onLong p (WordIET.activePrefix n B.totalWidth) b k i
  by_cases hi : i.val < B.totalWidth
  · have mem : i ∈ WordIET.activePrefix n B.totalWidth := hi
    simp only [hi, ite_true, hb.wordAt_eq i hi, onLong, mem, dite_true]
  · have no : i ∉ WordIET.activePrefix n B.totalWidth := hi
    simp only [hi, ite_false, onLong, no, dite_false]

/-- Number of iterations before the final 64-byte tail. -/
def trips64 (w : ℕ) : ℕ := (w-1)/64

/-- PB8 removes a test from the copy loop only for widths 65..128,
    although *all* widths over 64 pay its added dispatch. -/
theorem unroll128 (w : ℕ) :
    trips64 w = (if 128 < w then trips64 w else 0) +
      (if 64 < w then 1 else 0) - (if 128 < w then 1 else 0) := by
  unfold trips64
  split <;> split <;> omega

/-- Source-level decisions after len > 64, including the final failed while test. -/
def tests64 (w : ℕ) : ℕ := if 64 < w then trips64 w + 1 else 0
def tests128 (w : ℕ) : ℕ :=
  (if 64 < w then 1 else 0) + (if 128 < w then trips64 w + 1 else 0)

/-- Sum over lengths (or multiply by band widths and sum).
    There are fewer tests iff more than half the >64 words fit in 128. -/
theorem test_balance (w : ℕ) :
    tests128 w + (if 64 < w then 1 else 0) =
      tests64 w + 2 * (if 128 < w then 1 else 0) := by
  unfold tests64 tests128 trips64
  split <;> split <;> omega

/-- Any additive observable f of a spelled length can be charged once
    per (multiplicity, length) band instead of once per retained row. -/
theorem bandCount (f : ℕ → ℕ) (bands : List (ℕ × ℕ)) :
    ((bands.flatMap fun bw => List.replicate bw.1 bw.2).map f).sum =
    (bands.map fun bw => bw.1 * f bw.2).sum := by
  induction bands with
  | nil => rfl
  | cons bw rest ih =>
    simp [List.map_replicate, List.sum_replicate, ih]

#guard tests64 65 == 2 && tests128 65 == 1
#guard tests64 129 == 3 && tests128 129 == 4

end LeanBwt.SpellTail
