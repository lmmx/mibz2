import LeanBwt.Inversion
import LeanBwt.AnnealBridge

/- Independent interface results. No executable decoder or Rust axioms. -/
open LeanBwt
namespace Audit

variable {n : ℕ} {α : Type} [LinearOrder α]

/-- Sorted rotations may break ties differently. Their last columns agree. -/
theorem last_of_sorted [NeZero n] (t : Fin n → α) (σ : Equiv.Perm (Fin n))
    (sorted : Monotone (rotation t ∘ σ)) :
    (fun i => t (σ i - 1)) = bwtLast t := by
  have eq : rotation t ∘ σ = rotation t ∘ bwtPerm t :=
    Tuple.unique_monotone sorted (Tuple.monotone_sort _)
  funext i
  simpa [rotation, bwtLast, sub_eq_add_neg] using
    congrFun (congrArg ofLex (congrFun eq i)) (-1)

/-- Any row with the right rotation works, even if its orbit misses the canonical row. -/
theorem tied_origin [NeZero n] (t : Fin n → α) (o : Fin n)
    (tie : rotation t (bwtPerm t o) = rotation t 0) :
    invertBWT (bwtLast t) o = t := by
  funext j
  rw [invertBWT_eq_walk]
  let x := (Tuple.sort (bwtLast t))^[j.val+1] o
  have h := rotation_bwtPerm_iterate_lf t (j.val+1) x
  have cancel : (lf (bwtLast t))^[j.val+1] x = o :=
    perm_iterate_symm_iterate (lf (bwtLast t)) _ _
  rw [cancel, tie] at h
  have h' := congrFun (congrArg ofLex h.symm) j
  have hn : Fin.ofNat n (j.val+1) = j + 1 := by
    ext
    simp [Fin.val_add]
  change t (bwtPerm t x - Fin.ofNat n (j.val+1) + j) = t (0 + j) at h'
  rw [hn, add_comm j, ← sub_sub, sub_add_cancel, zero_add] at h'
  exact h'

theorem any_sort [NeZero n] (t : Fin n → α) (σ : Equiv.Perm (Fin n))
    (sorted : Monotone (rotation t ∘ σ)) :
    invertBWT (fun i => t (σ i - 1)) (σ.symm 0) = t := by
  rw [last_of_sorted t σ sorted]
  apply tied_origin
  have eq : rotation t ∘ σ = rotation t ∘ bwtPerm t :=
    Tuple.unique_monotone sorted (Tuple.monotone_sort _)
  simpa using congrFun eq.symm (σ.symm 0)

section
variable {X B : Type} [Fintype X] (π : Equiv.Perm X) (L : X → B)
  (S : Set X) [DecidablePred (· ∈ S)] {R : Type}

/-- Edges carry the destination's reverse-LF word. R may be a dense rank type. -/
def spell (next : R → R) (edge : R → List B) (r : R) : ℕ → List B
  | 0 => []
  | k+1 => edge r ++ spell next edge (next r) k

theorem ranked (row : R → S) (next : R → R) (edge : R → List B)
    (wire : ∀ r, firstReturn π S (row (next r)) = row r)
    (words : ∀ r, edge r = returnWord π L S (row (next r)).val (row (next r)).property)
    (k : ℕ) (r : R) (i : ℕ) (hi : i < k) :
    (spell next edge r k)[i]? = some (L (π.symm^[i+1] (row r).val)) := by
  induction k generalizing r i with
  | zero => omega
  | succ k ih =>
    let y := row (next r)
    let d := firstReturnTime π S y.val y.property
    have hd : 0 < d := firstReturnTime_pos π S _ _
    have len : (edge r).length = d := by rw [words, returnWord_length]
    have stop : π^[d] y.val = (row r).val := congrArg Subtype.val (wire r)
    rw [spell, ← stop]
    by_cases small : i < (edge r).length
    · rw [List.getElem?_append_left small]
      rw [words] at small ⊢
      rw [List.getElem?_eq_getElem small, returnWord_getElem, symm_iterate_iterate_eq π (show i+1 ≤ d by
        rw [returnWord_length] at small; exact small)]
      rw [show d - (i+1) = d - 1 - i by omega]
    · rw [List.getElem?_append_right (by omega), len, ih _ _ (by omega)]
      rw [show i+1 = i-d+1+d by omega, Function.iterate_add_apply _ (i-d+1) d, perm_symm_iterate_iterate]

end
end Audit
#print axioms Audit.any_sort
#print axioms Audit.ranked
