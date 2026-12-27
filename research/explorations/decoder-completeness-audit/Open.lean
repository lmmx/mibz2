import Interfaces
import Cut

/- Connect the zero-word auxiliary exchange to original LF excursions. -/
open LeanBwt
namespace Audit
variable {B I : Type}

private theorem propagate {m : ℕ} {f : ℕ → ℕ} {w : ℕ → List B}
    (pre post : ℕ → List B → Prop)
    (step : ∀ i a, pre i a → post (f i) (w i ++ a))
    (middle : ∀ i a, post i a → m ≤ i → pre i a)
    {i j : ℕ} {u : List B} (path : Excursion f w m i j u)
    (a : List B) (start : pre i a) : post j (u ++ a) := by
  induction path generalizing a with
  | one => exact step _ _ start
  | join _ outside _ left right =>
    rw [List.append_assoc]
    exact right _ (middle _ _ (left _ start) outside)

variable [DecidableEq I] {n m : ℕ}
  (π : Equiv.Perm (Fin n)) (L : Fin n → B) (S : Set (Fin n)) [DecidablePred (· ∈ S)]

/-- One sealed band entry. k is the stable image slot of x, rank is
    domain rank. Only the local prefix entry at k is needed. -/
theorem band (s : WordIET B I) (wf : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m)
    (rank : S → Fin m) (x : S) (k : Fin m)
    (entry : s.eval k = m + (π x).val ∧ s.wordAt k = [])
    (exitRow : ∀ y : S, s.eval (m + y.val.val) = rank y ∧ s.wordAt (m + y.val.val) = [])
    (strip : ∀ y : Fin n, y ∉ S →
      s.eval (m + y.val) = m + (π y).val ∧ s.wordAt (m + y.val) = [L y]) :
    let t := (elimToWidth m s wf).1
    t.eval k = rank (firstReturn π S x) ∧
      t.wordAt k ++ [L x] = returnWord π L S x x.property := by
  intro t
  have cut : t.totalWidth = m := exactCut s wf ht hb
  have h := weighted s wf m k.val (k.isLt.trans_eq cut.symm)
  change t.eval k < t.totalWidth ∧ Excursion _ _ t.totalWidth _ _ _ at h
  rw [cut] at h
  let d := firstReturnTime π S x x.property
  let atRow := fun j : ℕ => π^[j] x.val
  let acc := fun j : ℕ => (List.ofFn fun u : Fin j => L (atRow u.val)).reverse
  let inside := fun i a => ∃ j, 0 < j ∧ j ≤ d ∧ i = m + (atRow j).val ∧ a = acc j
  let pre := fun i a => (i = k.val ∧ a = [L x]) ∨ inside i a
  let post := fun i a => (i = (rank (firstReturn π S x)).val ∧ a = acc d) ∨ inside i a
  have step : ∀ i a, pre i a → post (s.eval i) (s.wordAt i ++ a) := by
    rintro i a (⟨rfl,rfl⟩|⟨j,hj,le,rfl,rfl⟩)
    · rw [entry.1, entry.2]
      exact Or.inr ⟨1, by decide, firstReturnTime_pos π S _ _, rfl, rfl⟩
    · rcases le.eq_or_lt with rfl | lt
      · have e := exitRow (firstReturn π S x)
        exact Or.inl ⟨e.1, by rw [show s.wordAt (m + (atRow d).val) = [] from e.2]; rfl⟩
      · have a := strip (atRow j) (iterate_notMem_of_lt_firstReturnTime π S x.property hj lt)
        refine Or.inr ⟨j+1, by omega, lt, ?_, ?_⟩
        · rw [a.1]
          simp [atRow, Function.iterate_succ_apply']
        · rw [a.2]
          unfold acc
          rw [List.ofFn_succ_last, List.reverse_append]
          rfl
  have middle : ∀ i a, post i a → m ≤ i → pre i a := by
    rintro i a (⟨rfl,_⟩|next) out
    · exact False.elim (Nat.not_le.mpr (rank (firstReturn π S x)).isLt out)
    · exact Or.inr next
  rcases propagate pre post step middle h.2 [L x] (Or.inl ⟨rfl,rfl⟩) with done | ⟨j,_,_,he,_⟩
  · exact done
  · exact False.elim ((Nat.not_le.mpr h.1) (he.symm ▸ Nat.le_add_right _ _))
end Audit
#print axioms Audit.band

namespace Audit
variable {n m : ℕ} {I B : Type} [DecidableEq I]
  (π : Equiv.Perm (Fin n)) (L : Fin n → B) (S : Set (Fin n)) [DecidablePred (· ∈ S)]

/-- Abstract open route through the marked byte. The slot enumeration
    may be arbitrary provided construction and scatter use the same one.
    The physical implementation must produce these arrays. -/
theorem open_read (s : WordIET B I) (wf : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m)
    (rank slot : S ≃ Fin m)
    (entry : ∀ x : S, s.eval (slot x) = m + (π x).val ∧ s.wordAt (slot x) = [])
    (exitRow : ∀ y : S, s.eval (m + y.val.val) = rank y ∧ s.wordAt (m + y.val.val) = [])
    (strip : ∀ y : Fin n, y ∉ S →
      s.eval (m + y.val) = m + (π y).val ∧ s.wordAt (m + y.val) = [L y])
    (next : Fin m → Fin m) (edge : Fin m → List B)
    (scatter : ∀ (x : S) (r : Fin m),
      let t := (elimToWidth m s wf).1
      t.eval (slot x) = r.val →
        next r = rank x ∧ edge r = t.wordAt (slot x) ++ [L x])
    (o : S) (i : Fin n) :
    (spell next edge (rank o) n)[i.val]? = some (L (π.symm^[i.val+1] o.val)) := by
  have links (r : Fin m) :
      firstReturn π S (rank.symm (next r)) = rank.symm r ∧
      edge r = returnWord π L S (rank.symm (next r)).val (rank.symm (next r)).property := by
    let x := (firstReturn π S).symm (rank.symm r)
    have back : firstReturn π S x = rank.symm r := Equiv.apply_symm_apply _ _
    obtain ⟨dest,word⟩ := band π L S s wf ht hb rank x (slot x) (entry x) exitRow strip
    rw [back, rank.apply_symm_apply] at dest
    obtain ⟨a,b⟩ := scatter x r dest
    rw [a, rank.symm_apply_apply]
    exact ⟨back, b.trans word⟩
  simpa only [rank.symm_apply_apply] using
    ranked π L S rank.symm next edge (fun r => (links r).1) (fun r => (links r).2)
      n (rank o) i.val i.isLt
end Audit
#print axioms Audit.open_read
