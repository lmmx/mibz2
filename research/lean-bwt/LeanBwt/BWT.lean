module

public import Mathlib.Data.Fin.Tuple.Sort
public import Mathlib.Data.Fintype.BigOperators
public import Mathlib.Logic.Equiv.Fin.Rotate
public import Mathlib.Order.Interval.Finset.Fin
public import Mathlib.Order.PiLex

/-!
# Burrows–Wheeler Transform (BWT) and the LF Mapping

Core definitions and properties of the Burrows–Wheeler transform of a block over any
linearly ordered alphabet `α`, built directly on Mathlib's `Tuple.sort`, `Lex`, and
`Equiv.Perm`.

## Attachment points for later bzip2 layers

- **RLE1 (initial run-length encoding)** sits strictly *outside* this module: a bzip2 block
  is first encoded as `t = rle1 raw` before `bwtLast` and `bwtOrigPtr` are formed, so
  RLE1 decoding composes on the output of `invertBWT`.
- **MTF + RLE2 + Huffman** sit strictly *before* `bwtLast`: they serialize and deserialize
  the column `L = bwtLast t` (equivalently its maximal equal-symbol runs).
- **Block seams** (multi-block stream concatenation and per-block CRCs) compose over
  independent blocks `(L, origPtr)` at the stream level above `invertBWT`.
-/

@[expose] public section

namespace LeanBwt

section BWT

variable {n : ℕ} {α : Type*} [LinearOrder α]

/-- The `k`-th cyclic rotation of a block `t : Fin n → α`, viewed in the lexicographic order
`Lex (Fin n → α)`. -/
def rotation (t : Fin n → α) (k : Fin n) : Lex (Fin n → α) :=
  toLex fun j => t (k + j)

/-- The stable permutation `Equiv.Perm (Fin n)` that sorts the cyclic rotations of `t` into
nondecreasing lexicographic order. Row `i` of the BWT matrix is `rotation t (bwtPerm t i)`. -/
noncomputable def bwtPerm (t : Fin n → α) : Equiv.Perm (Fin n) :=
  Tuple.sort (rotation t)

/-- The BWT last column `L` of a non-empty block `t`: the last symbol of each sorted rotation. -/
noncomputable def bwtLast [NeZero n] (t : Fin n → α) : Fin n → α :=
  fun i => t (bwtPerm t i - 1)

/-- The row index `orig_ptr` of the unrotated block `t` (`rotation t 0`) in the sorted BWT
matrix. -/
noncomputable def bwtOrigPtr [NeZero n] (t : Fin n → α) : Fin n :=
  (bwtPerm t).symm 0

/-- The Last-to-First permutation `LF` of an arbitrary column `L : Fin n → α`, defined directly
as `(Tuple.sort L).symm`. Its inverse `Tuple.sort L` is the forward permutation `Ψ`. -/
noncomputable abbrev lf (L : Fin n → α) : Equiv.Perm (Fin n) :=
  (Tuple.sort L).symm

/-- Order characterization of `lf L`: `lf L j < lf L i` iff `L j < L i`, or `L j = L i` and
`j < i`. -/
theorem lf_lt_lf_iff (L : Fin n → α) (j i : Fin n) :
    lf L j < lf L i ↔ L j < L i ∨ (L j = L i ∧ j < i) := by
  have hmono := Tuple.monotone_sort L
  have hstab := (Tuple.isStable_iff L (Tuple.sort L)).mp (Tuple.isStable_sort L)
  constructor
  · intro hlt
    have hle : L j ≤ L i := by
      simpa [lf] using hmono hlt.le
    rcases hle.lt_or_eq with h | heq
    · exact Or.inl h
    · refine Or.inr ⟨heq, lt_of_le_of_ne ((hstab heq).mpr hlt.le) ?_⟩
      rintro rfl
      exact lt_irrefl _ hlt
  · rintro (h | ⟨heq, hji⟩)
    · by_contra hge
      have hle : L i ≤ L j := by
        simpa [lf] using hmono (not_lt.mp hge)
      exact not_lt_of_ge hle h
    · refine lt_of_le_of_ne ((hstab heq).mp hji.le) ?_
      intro heq'
      exact hji.ne ((lf L).injective heq')

/-- Standard counting-sort formula for `LF`: `(lf L i).val` equals the number of entries strictly
smaller than `L i` plus the number of earlier occurrences of `L i`. -/
theorem lf_val_eq_count (L : Fin n → α) (i : Fin n) :
    (lf L i).val =
      (Finset.univ.filter fun j : Fin n => L j < L i).card +
      (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i).card := by
  have hcard : (lf L i).val = (Finset.univ.filter fun k : Fin n => k < lf L i).card := by
    have := Fin.card_Iio (lf L i)
    rw [show Finset.Iio (lf L i) = Finset.univ.filter (fun k : Fin n => k < lf L i) by
      ext; simp] at this
    exact this.symm
  have hbij : (Finset.univ.filter fun k : Fin n => k < lf L i).card =
      (Finset.univ.filter fun j : Fin n => lf L j < lf L i).card := by
    refine Finset.card_bij (fun k _ => Tuple.sort L k) (fun k hk => ?_)
      (fun _ _ _ _ h => (Tuple.sort L).injective h) (fun j hj => ?_)
    · simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hk ⊢
      simpa [lf] using hk
    · refine ⟨lf L j, ?_, by simp [lf]⟩
      simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hj ⊢
      exact hj
  have hunion :
      (Finset.univ.filter fun j : Fin n => lf L j < lf L i) =
      (Finset.univ.filter fun j : Fin n => L j < L i) ∪
      (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i) := by
    ext j
    simp [lf_lt_lf_iff]
  have hdisj : Disjoint
      (Finset.univ.filter fun j : Fin n => L j < L i)
      (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i) := by
    rw [Finset.disjoint_filter]
    intro j _ hlt ⟨heq, _⟩
    exact hlt.ne heq
  rw [hcard, hbij, hunion, Finset.card_union_of_disjoint hdisj]

/-- Within an equal-symbol run of `L`, `LF` shifts consecutive row indices by `+1`. -/
theorem lf_step_eq_add_one (L : Fin n → α) (i : Fin n) (h : i.val + 1 < n)
    (heq : L i = L ⟨i.val + 1, h⟩) :
    (lf L ⟨i.val + 1, h⟩).val = (lf L i).val + 1 := by
  rw [lf_val_eq_count L ⟨i.val + 1, h⟩, lf_val_eq_count L i, ← heq]
  have hset :
      (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < ⟨i.val + 1, h⟩) =
      insert i (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i) := by
    ext j
    simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_insert, Fin.lt_def]
    constructor
    · rintro ⟨hj, hlt⟩
      rcases Nat.lt_succ_iff_lt_or_eq.mp hlt with h1 | h2
      · exact Or.inr ⟨hj, h1⟩
      · exact Or.inl (Fin.ext h2)
    · rintro (rfl | ⟨hj, hlt⟩)
      · exact ⟨rfl, Nat.lt_succ_self _⟩
      · exact ⟨hj, Nat.lt_succ_of_lt hlt⟩
  have hnot : i ∉ Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i := by simp
  rw [hset, Finset.card_insert_of_notMem hnot, Nat.add_assoc]

/-- Piecewise translation property: on any contiguous interval `[start, start + len)` where `L`
is constant, `LF` acts by a single uniform translation. -/
theorem lf_const_run_translate (L : Fin n → α) {start len : ℕ} (hlen : start + len ≤ n)
    (hconst : ∀ d (hd : d < len), L ⟨start + d, by omega⟩ = L ⟨start, by omega⟩)
    (d : ℕ) (hd : d < len) :
    (lf L ⟨start + d, by omega⟩).val = (lf L ⟨start, by omega⟩).val + d := by
  induction d with
  | zero => simp
  | succ k ih =>
    have hk : k < len := Nat.lt_of_succ_lt hd
    have hk1 : start + k + 1 < n := by omega
    have heq : L ⟨start + k, by omega⟩ = L ⟨start + k + 1, hk1⟩ := by
      have h1 := hconst k hk
      have h2 := hconst (k + 1) hd
      exact h1.trans h2.symm
    have hstep := lf_step_eq_add_one L ⟨start + k, by omega⟩ hk1 heq
    have hfin : (⟨start + (k + 1), by omega⟩ : Fin n) = ⟨start + k + 1, hk1⟩ := by
      ext; dsimp; omega
    rw [hfin, hstep, ih hk]
    omega

omit [LinearOrder α] in
/-- Equal rotations remain equal when both offsets are shifted by the same amount. -/
private theorem rotation_add_eq {t : Fin n → α} {a b : Fin n} (h : rotation t a = rotation t b)
    (c : Fin n) : rotation t (a + c) = rotation t (b + c) := by
  apply ofLex.injective
  ext j
  have hj := congrFun (congrArg ofLex h) (c + j)
  simpa [rotation, add_assoc] using hj

private theorem neg_one_add_mk_succ [NeZero n] {m : ℕ} (hm : m + 1 < n) :
    (-1 : Fin n) + ⟨m + 1, hm⟩ = ⟨m, Nat.lt_of_succ_lt hm⟩ := by
  have h1 : (1 : Fin n) + ⟨m, Nat.lt_of_succ_lt hm⟩ = ⟨m + 1, hm⟩ := by
    ext
    rw [Fin.val_add, Fin.val_one', Nat.mod_add_mod, Nat.add_comm, Nat.mod_eq_of_lt hm]
  rw [← h1, neg_add_cancel_left]

/-- Comparing two shifted rotations `rotation t (u - 1)` and `rotation t (v - 1)` when their
last symbols `t (u - 1)` and `t (v - 1)` are equal and `rotation t u ≤ rotation t v`. -/
private theorem rotation_sub_one_le [NeZero n] {t : Fin n → α} {u v : Fin n}
    (hlast : t (u - 1) = t (v - 1)) (hle : rotation t u ≤ rotation t v) :
    rotation t (u - 1) ≤ rotation t (v - 1) := by
  rcases hle.eq_or_lt with heq | ⟨k, hpre, hlt_k⟩
  · exact le_of_eq (by simpa [sub_eq_add_neg] using rotation_add_eq heq (-1))
  · have hk_lt : k.val + 1 < n := by
      by_contra hge
      have hadd : k + 1 = 0 := by
        ext
        rw [Fin.val_add, Fin.val_one', Nat.add_mod_mod, show k.val + 1 = n by omega]
        simp
      have hk : k = -1 := eq_neg_of_add_eq_zero_left hadd
      subst hk
      have : t (u - 1) < t (v - 1) := by simpa [rotation, sub_eq_add_neg] using hlt_k
      exact lt_irrefl _ (hlast ▸ this)
    refine le_of_lt ⟨⟨k.val + 1, hk_lt⟩, fun j hj => ?_, ?_⟩
    · by_cases hj0 : j.val = 0
      · rw [show j = 0 from Fin.ext hj0]; simpa [rotation] using hlast
      · have hmlt : (⟨j.val - 1, by omega⟩ : Fin n) < k := by
          simp only [Fin.lt_def] at hj ⊢; omega
        have hj_eq : (⟨j.val - 1 + 1, by omega⟩ : Fin n) = j := Fin.ext (by dsimp; omega)
        have hstep : (-1 : Fin n) + j = ⟨j.val - 1, by omega⟩ := by
          conv_lhs => rw [← hj_eq]
          exact neg_one_add_mk_succ (by omega)
        simpa [rotation, sub_eq_add_neg, add_assoc, hstep] using hpre ⟨j.val - 1, by omega⟩ hmlt
    · simpa [rotation, sub_eq_add_neg, add_assoc, neg_one_add_mk_succ hk_lt] using hlt_k

/-- Fundamental LF property: for every row `i` of the BWT matrix of `t` (primitive or periodic),
applying `LF` moves the last symbol of row `i` to the front, yielding the rotation shifted
backwards by one position. -/
theorem rotation_bwtPerm_lf [NeZero n] (t : Fin n → α) (i : Fin n) :
    rotation t (bwtPerm t (lf (bwtLast t) i)) = rotation t (bwtPerm t i - 1) := by
  let σ := bwtPerm t
  let τ := Tuple.sort (bwtLast t)
  let ρ : Equiv.Perm (Fin n) := τ.trans (σ.trans (finRotate n).symm)
  have hρ_apply : ∀ k : Fin n, ρ k = σ (τ k) - 1 := fun k => by
    simp [ρ, finRotate_symm_apply]
  have hmono : Monotone (rotation t ∘ ρ) := by
    intro a b hab
    simp only [Function.comp_apply, hρ_apply]
    have hL : bwtLast t (τ a) ≤ bwtLast t (τ b) := Tuple.monotone_sort (bwtLast t) hab
    rcases hL.lt_or_eq with hlt | heq
    · exact le_of_lt ⟨0, fun j hj => absurd hj (Fin.not_lt_zero j), by
        simpa [rotation, bwtLast, σ] using hlt⟩
    · have hτ : τ a ≤ τ b := Tuple.isStable_sort (bwtLast t) hab heq
      have hrot : rotation t (σ (τ a)) ≤ rotation t (σ (τ b)) :=
        Tuple.monotone_sort (rotation t) hτ
      exact rotation_sub_one_le heq hrot
  have huniq : rotation t ∘ ρ = rotation t ∘ σ :=
    Tuple.unique_monotone hmono (Tuple.monotone_sort (rotation t))
  have hi := congrFun huniq (τ.symm i)
  simpa [Function.comp_apply, hρ_apply, lf, τ, σ] using hi.symm

/-- Iterating `LF` `k` times from row `i` visits the rotation shifted backwards by `k`. -/
theorem rotation_bwtPerm_iterate_lf [NeZero n] (t : Fin n → α) (k : ℕ) (i : Fin n) :
    rotation t (bwtPerm t ((lf (bwtLast t))^[k] i)) =
      rotation t (bwtPerm t i - Fin.ofNat n k) := by
  induction k generalizing i with
  | zero => simp
  | succ k ih =>
    rw [Function.iterate_succ_apply, ih]
    have h1 := rotation_add_eq (rotation_bwtPerm_lf t i) (-Fin.ofNat n k)
    have hsub : bwtPerm t i - 1 + -Fin.ofNat n k = bwtPerm t i - Fin.ofNat n (k + 1) := by
      have : (1 : Fin n) + Fin.ofNat n k = Fin.ofNat n (k + 1) := by
        ext
        simp [Fin.val_add, Nat.add_comm]
      rw [← sub_eq_add_neg, sub_sub, this]
    rw [sub_eq_add_neg, h1, hsub]

/-- Reference BWT walk inversion: stepping forward by `Ψ = LF⁻¹ = Tuple.sort L` from
`bwtOrigPtr t` recovers every symbol of the original block `t` in forward order. -/
theorem bwtLast_iterate_psi_origPtr [NeZero n] (t : Fin n → α) (j : Fin n) :
    bwtLast t ((Tuple.sort (bwtLast t))^[j.val + 1] (bwtOrigPtr t)) = t j := by
  let τ := Tuple.sort (bwtLast t)
  have hstep : ∀ i : Fin n,
      rotation t (bwtPerm t (τ i)) = rotation t (bwtPerm t i + 1) := by
    intro i
    have h := rotation_bwtPerm_lf t (τ i)
    simp only [lf, τ, Equiv.symm_apply_apply] at h
    simpa [sub_add_cancel] using (rotation_add_eq h 1).symm
  have hiter : ∀ k : ℕ, ∀ i : Fin n,
      rotation t (bwtPerm t (τ^[k] i)) = rotation t (bwtPerm t i + Fin.ofNat n k) := by
    intro k
    induction k with
    | zero => intro i; simp
    | succ k ih =>
      intro i
      rw [Function.iterate_succ_apply', hstep]
      have h1 := rotation_add_eq (ih i) 1
      have hadd : Fin.ofNat n k + 1 = Fin.ofNat n (k + 1) := by
        ext
        simp [Fin.val_add]
      rw [h1, add_assoc, hadd]
  have hrot := hiter (j.val + 1) (bwtOrigPtr t)
  have horig : bwtPerm t (bwtOrigPtr t) = 0 := by simp [bwtOrigPtr]
  rw [horig, zero_add] at hrot
  have hcoord : t (bwtPerm t (τ^[j.val + 1] (bwtOrigPtr t)) + (-1)) =
      t (Fin.ofNat n (j.val + 1) + (-1)) :=
    congrFun (congrArg ofLex hrot) (-1)
  have hj : Fin.ofNat n (j.val + 1) + (-1 : Fin n) = j := by
    have h2 : Fin.ofNat n (j.val + 1) = j + 1 := by
      ext
      simp [Fin.val_add]
    rw [h2, add_assoc, add_neg_cancel, add_zero]
  rw [hj, ← sub_eq_add_neg] at hcoord
  exact hcoord

end BWT

end LeanBwt
