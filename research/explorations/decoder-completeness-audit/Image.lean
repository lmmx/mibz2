import Interfaces

/- Distinguish equality with the n-step walk from membership in the
   cyclic transform image, without assuming a primitive source. -/
namespace Audit.Image
open LeanBwt
variable {n : ℕ} [NeZero n] {B : Type} [LinearOrder B]

/-- Reading from an arbitrary row shifts the source by that row's actual
    rotation start. Ties need not preserve a row-number decrement. -/
theorem at_row (t : Fin n → B) (o : Fin n) :
    invertBWT (bwtLast t) o = (fun j => t (bwtPerm t o + j)) ∧
    bwtLast (fun j => t (bwtPerm t o + j)) = bwtLast t := by
  let p := bwtPerm t
  let u := fun j => t (p o + j)
  let σ := p.trans (Equiv.subRight (p o))
  have at0 : σ o = 0 := sub_self _
  have cancel (q z : Fin n) : p o + (q - p o + z) = q + z := by
    rw [← add_assoc,add_comm (p o),sub_add_cancel]
  have rot : rotation u ∘ σ = rotation t ∘ p := by
    funext i
    apply congrArg toLex
    funext j
    exact congrArg t (cancel _ _)
  have sorted : Monotone (rotation u ∘ σ) := by rw [rot]; exact Tuple.monotone_sort _
  have last : (fun i => u (σ i - 1)) = bwtLast t := by
    funext i
    rw [sub_eq_add_neg,bwtLast,sub_eq_add_neg]
    exact congrArg t (cancel _ _)
  have read := any_sort u σ sorted
  rw [last,←at0,σ.symm_apply_apply] at read
  exact ⟨read,(last_of_sorted _ _ sorted).symm.trans last⟩

/-- A single chosen origin suffices to test the image by re-encoding. -/
theorem criterion (L : Fin n → B) (o : Fin n) :
    (∃ t, bwtLast t = L) ↔ bwtLast (invertBWT L o) = L := by
  constructor
  · rintro ⟨t,rfl⟩
    rw [(at_row t o).1,(at_row t o).2]
  exact fun e => ⟨_,e⟩

private theorem tie (t : Fin n → B) {i j : Fin n} (lt : i < j)
    (eq : rotation t (bwtPerm t i) = rotation t (bwtPerm t j)) (d : ℕ) :
    (lf (bwtLast t))^[d] i < (lf (bwtLast t))^[d] j := by
  induction d with
  | zero => exact lt
  | succ d ih =>
    rw [Function.iterate_succ_apply',Function.iterate_succ_apply',lf_lt_lf_iff]
    right
    refine ⟨?_,ih⟩
    have e : rotation t (bwtPerm t ((lf (bwtLast t))^[d] i)) =
        rotation t (bwtPerm t ((lf (bwtLast t))^[d] j)) := by
      rw [rotation_bwtPerm_iterate_lf,rotation_bwtPerm_iterate_lf]
      apply congrArg toLex
      funext k
      simp only [sub_eq_add_neg,add_assoc]
      exact congrFun (congrArg ofLex eq) (-Fin.ofNat n d + k)
    simpa [bwtLast,rotation,sub_eq_add_neg] using congrFun (congrArg ofLex e) (-1)

/-- Exactly the same positive return times at every row of a genuine
    transform. In particular every cycle closes after n steps. -/
theorem fixes (t : Fin n → B) (i : Fin n) (d : ℕ) :
    (lf (bwtLast t))^[d] i = i ↔ ∀ k, t (k - Fin.ofNat n d) = t k := by
  let r := rotation t ∘ bwtPerm t
  let f := (lf (bwtLast t))^[d]
  constructor
  · intro h k
    have e := rotation_bwtPerm_iterate_lf t d i
    rw [h] at e
    have c := congrFun (congrArg ofLex e.symm) (k - bwtPerm t i)
    simpa [rotation,sub_eq_add_neg,add_assoc,add_comm,add_left_comm] using c
  intro periodic
  have shifts (j : Fin n) : r (f j) = r j := by
    unfold r f
    rw [Function.comp_apply,Function.comp_apply,rotation_bwtPerm_iterate_lf]
    apply congrArg toLex
    funext k
    rw [sub_eq_add_neg,add_right_comm,←sub_eq_add_neg]
    exact periodic _
  have mono : Monotone r := Tuple.monotone_sort _
  have inc : StrictMono f := by
    intro j k lt
    rcases (mono lt.le).lt_or_eq with h|h
    · exact mono.reflect_lt (by rw [shifts,shifts]; exact h)
    exact tie t lt h d
  exact congrFun inc.eq_id i

theorem closes (t : Fin n → B) (i : Fin n) : (lf (bwtLast t))^[n] i = i := by
  apply (fixes t i n).mpr
  simp

theorem one_necklace (L : Fin n → B) (h : ∃ t, bwtLast t = L) (i j : Fin n) :
    ∃ d, ∀ k, invertBWT L i k = invertBWT L j (d + k) := by
  obtain ⟨t,rfl⟩ := h
  rw [(at_row t i).1,(at_row t j).1]
  refine ⟨bwtPerm t i - bwtPerm t j, fun k => ?_⟩
  dsimp only
  rw [←add_assoc,add_comm (bwtPerm t j),sub_add_cancel]

/-- CBCABA. Every orbit has length three. All six n-step walks have the
    original column's histogram, yet the first two are not rotations. -/
def mixed : Fin 6 → ℕ := ![67,66,67,65,66,65]
def step : Fin 6 → Fin 6 := ![3,5,1,4,0,2]
def read (i j : Fin 6) : ℕ := mixed (step^[j.val+1] i)

theorem computed : (Tuple.sort mixed : Fin 6 → Fin 6) = step := by
  have back : ∀ i, (lf mixed (step i)).val = i.val := by
    simp only [lf_val_eq_count]
    decide +kernel
  funext i
  exact ((lf mixed).symm_apply_eq.mpr (Fin.ext (back i).symm))

theorem period :
    ∀ i, step i ≠ i ∧ step (step i) ≠ i ∧ step^[3] i = i := by decide +kernel

theorem balanced :
    ∀ i : Fin 6, (List.ofFn (read i)).Perm (List.ofFn mixed) := by
  decide +kernel

theorem malformed : ¬ ∃ t, bwtLast t = mixed := by
  intro h
  obtain ⟨d,eq⟩ := one_necklace mixed h 0 1
  have no : ¬ ∃ u : Fin 6, ∀ k, read 0 k = read 1 (u+k) := by decide +kernel
  refine no ⟨d,fun k => ?_⟩
  have e := eq k
  rw [invertBWT_eq_walk,invertBWT_eq_walk,computed] at e
  exact e

end Audit.Image
#print axioms Audit.Image.criterion
#print axioms Audit.Image.fixes
#print axioms Audit.Image.closes
#print axioms Audit.Image.period
#print axioms Audit.Image.balanced
#print axioms Audit.Image.malformed
