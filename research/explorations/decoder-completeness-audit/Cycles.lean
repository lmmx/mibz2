import Image

/- A last column is genuine exactly when all its forward n-walks are
   rotations of one word. Ties and multiple cycles are permitted. -/
namespace Audit.Image
open LeanBwt
variable {n : ℕ} [NeZero n] {B : Type} [LinearOrder B] (L : Fin n → B)

omit [NeZero n] in
/-- Even a malformed column produces lexicographically ordered walks. -/
theorem ordered : Monotone (fun i => toLex (invertBWT L i)) := by
  intro i j ij
  by_contra bad
  obtain ⟨k,pre,lt⟩ := lt_of_not_ge bad
  let ψ := Tuple.sort L
  have bound (d : ℕ) (hd : d ≤ k.val) : ψ^[d] i ≤ ψ^[d] j := by
    induction d with
    | zero => exact ij
    | succ d ih =>
      have le := ih (by omega)
      have eq : invertBWT L j ⟨d,by omega⟩ = invertBWT L i ⟨d,by omega⟩ :=
        pre _ (show d < k.val from hd)
      rw [invertBWT_eq_walk,invertBWT_eq_walk] at eq
      by_contra! h
      have wrong := (lf_lt_lf_iff L _ _).mpr (Or.inr ⟨eq,h⟩)
      change lf L (ψ^[d+1] j) < lf L (ψ^[d+1] i) at wrong
      rw [Function.iterate_succ_apply',Function.iterate_succ_apply'] at wrong
      exact (not_lt.mpr le) (by simpa [lf,ψ] using wrong)
  have le : invertBWT L i k ≤ invertBWT L j k := by
    rw [invertBWT_eq_walk,invertBWT_eq_walk,
      Function.iterate_succ_apply',Function.iterate_succ_apply']
    exact Tuple.monotone_sort L (bound k.val le_rfl)
  exact not_lt.mpr le lt

def Common (t : Fin n → B) := ∀ i, ∃ d, ∀ k, invertBWT L i k = t (d+k)

private theorem mass {t : Fin n → B} (h : Common L t) (f : B → ℕ) (i : Fin n) :
    ∑ j, f (invertBWT L i j) = ∑ j, f (t j) := by
  obtain ⟨d,e⟩ := h i
  exact Fintype.sum_equiv (Equiv.addLeft d) _ _ (fun j => congrArg f (e j))

/-- Consecutive walks overlap in n−1 letters. Equal multiplicities force
    the final letter too. No closure of the permutation is assumed. -/
theorem successor {t : Fin n → B} (h : Common L t) (i j : Fin n) :
    invertBWT L (Tuple.sort L i) j = invertBWT L i (1+j) := by
  let u := invertBWT L (Tuple.sort L i)
  let v := fun k => invertBWT L i (1+k)
  have ok (k : Fin n) (hk : k.val + 1 < n) : u k = v k := by
    unfold u v
    rw [invertBWT_eq_walk,invertBWT_eq_walk, ← Function.iterate_succ_apply]
    have val : (1+k).val = k.val+1 := by
      rw [add_comm,Fin.val_add,Fin.val_one',Nat.add_mod_mod,Nat.mod_eq_of_lt hk]
    rw [val]
  by_cases inside : j.val + 1 < n
  · exact ok _ inside
  let f (b : B) : ℕ := if b = u j then 1 else 0
  have m : ∑ k, f (u k) = ∑ k, f (v k) := by
    rw [show ∑ k, f (u k) = ∑ k, f (t k) from mass L h f _,
      ←mass L h f i]
    exact (Fintype.sum_equiv (Equiv.addLeft (1 : Fin n)) _ _ (fun k => rfl)).symm
  have rest : ∑ k ∈ Finset.univ.erase j, f (u k) = ∑ k ∈ Finset.univ.erase j, f (v k) :=
    Finset.sum_congr rfl fun k hk => congrArg f (ok k (by
      have ne := (Finset.mem_erase.mp hk).1
      omega))
  rw [← Finset.sum_erase_add _ _ (Finset.mem_univ j),
    ← Finset.sum_erase_add _ (fun k => f (v k)) (Finset.mem_univ j), rest] at m
  have e : f (u j) = f (v j) := Nat.add_left_cancel m
  by_contra bad
  simp [f,show v j ≠ u j from Ne.symm bad] at e

private theorem rotate {t : Fin n → B} (h : Common L t) (i : Fin n) (d : ℕ) :
    toLex (invertBWT L ((Tuple.sort L)^[d] i)) = rotation (invertBWT L i) (Fin.ofNat n d) := by
  induction d with
  | zero => simp [rotation]
  | succ d ih =>
    apply congrArg toLex
    funext j
    rw [Function.iterate_succ_apply', successor L h]
    have eq := congrFun (congrArg ofLex ih) (1+j)
    have next : Fin.ofNat n (d+1) = Fin.ofNat n d + 1 := by ext; simp [Fin.val_add]
    rw [next,add_assoc]
    exact eq

/-- Count a row by the starting row, then by the displacement. For fixed
    displacement Ψ^d permutes the rows. For fixed starting row the shifts
    range over all rotations of t, with repetitions. -/
private theorem counts {t : Fin n → B} (h : Common L t) (f : Lex (Fin n → B) → ℕ) :
    (∑ i, f (toLex (invertBWT L i))) = ∑ i, f (rotation t (bwtPerm t i)) := by
  let a := fun i => f (toLex (invertBWT L i))
  let b := fun k => f (rotation t k)
  let g (i k : Fin n) := f (rotation (invertBWT L i) k)
  have rows (i : Fin n) : ∑ k, g i k = ∑ k, b k := by
    obtain ⟨d,e⟩ := h i
    refine Fintype.sum_equiv (Equiv.addLeft d) _ _ (fun k => congrArg f ?_)
    apply congrArg toLex
    funext j
    change invertBWT L i (k+j) = t (d+k+j)
    rw [e,add_assoc]
  have cols (k : Fin n) : ∑ i, g i k = ∑ i, a i := by
    rw [← ((Tuple.sort L).bijective.iterate k.val).sum_comp a]
    refine Finset.sum_congr rfl fun i _ => ?_
    unfold a g
    rw [rotate L h,show Fin.ofNat n k.val = k by ext; simp]
  have double := Finset.sum_comm (s := Finset.univ) (t := Finset.univ) (f := g)
  simp only [rows,cols,Finset.sum_const,Finset.card_univ,Fintype.card_fin,smul_eq_mul] at double
  exact (Nat.mul_left_cancel (NeZero.pos n) double.symm).trans (Equiv.sum_comp (bwtPerm t) b).symm

omit [NeZero n] in
private theorem orderList {A : Type} [LinearOrder A] (f : Fin n → A) (hf : Monotone f) :
    (List.ofFn f).Pairwise (· ≤ ·) := by
  rw [List.pairwise_iff_getElem]
  intro i j hi hj ij
  rw [List.getElem_ofFn,List.getElem_ofFn]
  exact hf (Fin.le_def.mpr ij.le)

omit [NeZero n] in
private theorem matching {A : Type} [DecidableEq A] (a b : Fin n → A)
    (totals : ∀ f : A → ℕ, (∑ i, f (a i)) = ∑ i, f (b i)) :
    (List.ofFn a).Perm (List.ofFn b) := by
  rw [List.perm_iff_count]
  intro r
  rw [List.count_ofFn,List.count_ofFn]
  simpa [←Finset.sum_filter] using totals (fun x => if x = r then 1 else 0)

theorem of_common {t : Fin n → B} (h : Common L t) : bwtLast t = L := by
  let a := fun i => toLex (invertBWT L i)
  let b := rotation t ∘ bwtPerm t
  have perm := matching a b (counts L h)
  have eq : a = b := List.ofFn_injective
    (List.Perm.eq_of_pairwise' (orderList a (ordered L))
      (orderList b (Tuple.monotone_sort _)) perm)
  funext i
  obtain ⟨j,rfl⟩ := (Tuple.sort L).surjective i
  have last : bwtLast t (Tuple.sort L j) = invertBWT L (Tuple.sort L j) (-1) := by
    simpa [a,b,bwtLast,rotation,sub_eq_add_neg] using
      congrFun (congrArg ofLex (congrFun eq.symm (Tuple.sort L j))) (-1)
  rw [last,successor L h,add_neg_cancel,invertBWT_eq_walk]
  rfl

theorem all_rows (o : Fin n) : (∃ t, bwtLast t = L) ↔ Common L (invertBWT L o) :=
  ⟨fun h i => one_necklace L h i o,fun h => ⟨_,of_common L h⟩⟩

end Audit.Image
#print axioms Audit.Image.ordered
#print axioms Audit.Image.successor
#print axioms Audit.Image.all_rows
