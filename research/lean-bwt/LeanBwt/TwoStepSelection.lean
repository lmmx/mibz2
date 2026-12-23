module

public import LeanBwt.BWT
public import LeanBwt.FirstReturn

/-!
# Two-Step Literal Elimination, Oracle Non-Locality, and De Bruijn Bipartite Selection

Formalises the exact combinatorial structure of `D_alt_2step_lit_oracle` and its local
streaming approximations on any retained subset `S` of a BWT column `L`:

1. **Valid two-step literal elimination (`IsTwoStepLitElim`, `twoStepLitElim_valid`,
   `subsetTour_bwt`)**: removing an independent set `E ⊆ S \ {mark}` of literal-in /
   literal-out rows preserves `mark ∈ R := S \ E`, yields a well-defined first-return
   permutation `firstReturn π R` in which every surviving row either keeps its exact
   return word or jumps 2 steps across a single eliminated literal with a 2-symbol
   concatenated return word, and recovers the exact original block `t` via forward
   `firstReturn`-tour readout.
2. **Canonical alternating literal-pair oracle (`oracleAltElim`,
   `oracleAltElim_isTwoStepLitElim`)**: exact formalisation of the greedy alternating
   elimination along `mark`'s forward first-return cycle, proved to satisfy
   `IsTwoStepLitElim`.
3. **Non-locality obstruction (`oracleAltElim_not_local_LF`)**: verified counterexample
   on the 6-symbol block `t = "$abxab"` where two adjacent rows `3` and `4` lie in the
   same maximal `L`-run and the same `F`-bucket, yet receive opposite oracle labels.
   Hence no predicate of `(L, F)` or `L`-runs can compute the oracle.
4. **Local 1-gram and 2-gram De Bruijn bipartite selections (`bipartite1Elim`,
   `debruijn2Elim`) and Zero-Hole Predecessor Theorems**: disjoint bipartitions
   `A ∩ B = ∅` on 1-grams and `A₂ ∩ B₂ = ∅` on 2-grams unconditionally satisfy
   `IsTwoStepLitElim`, and every predecessor sub-interval in `A` (respectively `A₂`)
   is completely hole-free (`∉ E`), justifying direct zero-`new_id` predecessor addressing.
-/

@[expose] public section

namespace LeanBwt

section SubsetTour

variable {α β : Type*} [Fintype α]

/-- Walk the forward first-return map `(firstReturn π R).symm` for `k` steps from `x ∈ R`,
concatenating the forward-order return word of each visited row. -/
def subsetTourWords (π : Equiv.Perm α) (L : α → β) (R : Set α) [DecidablePred (· ∈ R)] :
    (x : R) → ℕ → List β
  | _, 0 => []
  | x, k + 1 =>
    let x' := (firstReturn π R).symm x
    returnWord π L R x'.1 x'.2 ++ subsetTourWords π L R x' k

/-- One forward step under `(firstReturn π R).symm`: its return word has positive length `k'`,
stepping `k'` times by `π.symm` from `x` reaches `x'`, and symbol `u` is `L (π.symm^[u + 1] x)`. -/
private theorem subsetTour_step_spec (π : Equiv.Perm α) (L : α → β) (R : Set α)
    [DecidablePred (· ∈ R)] (x : R) :
    0 < (returnWord π L R ((firstReturn π R).symm x).1 ((firstReturn π R).symm x).2).length ∧
    π.symm^[(returnWord π L R ((firstReturn π R).symm x).1
      ((firstReturn π R).symm x).2).length] x.1 = ((firstReturn π R).symm x).1 ∧
    ∀ u (hu : u < (returnWord π L R ((firstReturn π R).symm x).1
      ((firstReturn π R).symm x).2).length),
      (returnWord π L R ((firstReturn π R).symm x).1 ((firstReturn π R).symm x).2)[u] =
        L (π.symm^[u + 1] x.1) := by
  set x' := (firstReturn π R).symm x
  set w := returnWord π L R x'.1 x'.2
  have hlen : w.length = firstReturnTime π R x'.1 x'.2 := returnWord_length π L R x'.1 x'.2
  have hpos : 0 < w.length := hlen ▸ firstReturnTime_pos π R x'.1 x'.2
  have hret : firstReturn π R x' = x := (firstReturn π R).apply_symm_apply x
  have hiter : π^[w.length] x'.1 = x.1 := by
    rw [hlen]
    exact congrArg Subtype.val hret
  refine ⟨hpos, ?_, ?_⟩
  · rw [← hiter, perm_symm_iterate_iterate]
  · intro u hu
    rw [returnWord_getElem]
    congr 1
    rw [← hiter, symm_iterate_iterate_eq π (Nat.succ_le_of_lt hu) x'.1, hlen]
    congr 1
    omega

/-- Concatenating `steps` return words along `(firstReturn π R).symm` from `x ∈ R` yields at least
`steps` symbols, with index `u` equal to `L (π.symm^[u + 1] x)`. -/
theorem subsetTourWords_spec (π : Equiv.Perm α) (L : α → β) (R : Set α)
    [DecidablePred (· ∈ R)] (steps : ℕ) :
    ∀ x : R,
      steps ≤ (subsetTourWords π L R x steps).length ∧
      ∀ u (hu : u < (subsetTourWords π L R x steps).length),
        (subsetTourWords π L R x steps)[u] = L (π.symm^[u + 1] x.1) := by
  induction steps with
  | zero =>
    intro x
    exact ⟨Nat.zero_le _, fun u hu => by simp [subsetTourWords] at hu⟩
  | succ k ih =>
    intro x
    obtain ⟨hpos, hstep, hget⟩ := subsetTour_step_spec π L R x
    have ⟨hlen_tl, hget_tl⟩ := ih ((firstReturn π R).symm x)
    refine ⟨?_, ?_⟩
    · simp only [subsetTourWords, List.length_append]
      omega
    · intro u hu
      simp only [subsetTourWords] at hu ⊢
      rw [List.getElem_append]
      split_ifs with hlt
      · exact hget u hlt
      · set len := (returnWord π L R ((firstReturn π R).symm x).1
            ((firstReturn π R).symm x).2).length
        have hge : len ≤ u := not_lt.mp hlt
        have htl := hget_tl (u - len) (by rw [List.length_append] at hu; omega)
        rw [htl]
        have hstep' : π.symm^[len] x.1 = ((firstReturn π R).symm x).1 := hstep
        have harg : π.symm^[u - len + 1] ((firstReturn π R).symm x).1 = π.symm^[u + 1] x.1 := by
          rw [← hstep', ← Function.iterate_add_apply]
          congr 1
          omega
        exact congrArg L harg

/-- Exact BWT inversion for any retained subset `R` containing `bwtOrigPtr t`: taking the first `n`
symbols of the forward `firstReturn`-tour from `bwtOrigPtr t` recovers `List.ofFn t`. -/
theorem subsetTour_bwt {n : ℕ} [NeZero n] {γ : Type*} [LinearOrder γ]
    (t : Fin n → γ) (R : Set (Fin n)) [DecidablePred (· ∈ R)]
    (hmark : bwtOrigPtr t ∈ R) :
    (subsetTourWords (lf (bwtLast t)) (bwtLast t) R ⟨bwtOrigPtr t, hmark⟩ n).take n =
      List.ofFn t := by
  obtain ⟨hlen, hget⟩ := subsetTourWords_spec (lf (bwtLast t)) (bwtLast t) R n ⟨bwtOrigPtr t, hmark⟩
  apply List.ext_getElem
  · simp [List.length_take, hlen]
  · intro u hu1 hu2
    have hu_n : u < n := by simpa using hu2
    simp only [List.getElem_take, List.getElem_ofFn]
    rw [hget u (lt_of_lt_of_le hu_n hlen)]
    exact bwtLast_iterate_psi_origPtr t ⟨u, hu_n⟩

end SubsetTour

section TwoStepElim

variable {α β : Type*} [Fintype α]

/-- A subset `E ⊆ S` is a valid two-step literal elimination relative to `(π, S, mark)` if:
- `E ⊆ S` and `mark ∉ E`;
- every `x ∈ E` has a literal backward predecessor `π x ∈ S` and literal forward successor
  `π.symm x ∈ S`;
- `E` is an independent set under `π` (no two consecutive rows along the orbit are eliminated). -/
structure IsTwoStepLitElim (π : Equiv.Perm α) (S : Set α) (mark : α) (E : Set α) : Prop where
  subset : E ⊆ S
  not_mark : mark ∉ E
  lit_in : ∀ x ∈ E, π x ∈ S
  lit_out : ∀ x ∈ E, π.symm x ∈ S
  indep : ∀ x ∈ E, π x ∉ E

/-- If `x ∈ S` and `π x ∈ S`, then `firstReturnTime π S x = 1`, `firstReturn π S x = π x`, and
`returnWord π L S x = [L x]`. -/
theorem firstReturn_eq_one_of_mem (π : Equiv.Perm α) (L : α → β) {S : Set α}
    [DecidablePred (· ∈ S)] {x : α} (hx : x ∈ S) (hpx : π x ∈ S) :
    firstReturnTime π S x hx = 1 ∧
    (firstReturn π S ⟨x, hx⟩).val = π x ∧
    returnWord π L S x hx = [L x] := by
  have ht : firstReturnTime π S x hx = 1 :=
    firstReturnTime_eq_of_spec π S hx Nat.zero_lt_one (by simpa using hpx)
      (fun _ h0 h1 => by omega)
  refine ⟨ht, ?_, ?_⟩
  · simp [firstReturn, ht]
  · simp [returnWord, ht]

omit [Fintype α] in
/-- Forward independence follows from backward independence for any `IsTwoStepLitElim`. -/
theorem IsTwoStepLitElim.indep_symm {π : Equiv.Perm α} {S : Set α} {mark : α} {E : Set α}
    (hE : IsTwoStepLitElim π S mark E) {x : α} (hx : x ∈ E) : π.symm x ∉ E := by
  intro hmem
  have h := hE.indep (π.symm x) hmem
  rw [Equiv.apply_symm_apply] at h
  exact h hx

/-- **Two-Step Literal Elimination Validity Theorem**: for any `hE : IsTwoStepLitElim π S mark E`,
setting `R := S \ E` preserves `mark ∈ R` (when `mark ∈ S`) and every surviving row `z ∈ R` either:
1. keeps its exact first-return time, destination, and return word (when `π_S(z) ∈ R`), or
2. skips a single eliminated literal `y = π z ∈ E`, yielding `firstReturnTime = 2`,
   `firstReturn π R z = π y ∈ R`, and `returnWord π L R z = [L y, L z]`. -/
theorem twoStepLitElim_valid (π : Equiv.Perm α) (L : α → β) {S E : Set α} {mark : α}
    [DecidablePred (· ∈ S)] [DecidablePred (· ∈ E)]
    (hE : IsTwoStepLitElim π S mark E) (hmark : mark ∈ S) :
    let R : Set α := S \ E
    mark ∈ R ∧
    ∀ (z : α) (hz : z ∈ R),
      let y := (firstReturn π S ⟨z, hz.1⟩).val
      (y ∈ R →
        firstReturnTime π R z hz = firstReturnTime π S z hz.1 ∧
        (firstReturn π R ⟨z, hz⟩).val = y ∧
        returnWord π L R z hz = returnWord π L S z hz.1) ∧
      (y ∈ E →
        y = π z ∧
        π y ∈ R ∧
        firstReturnTime π R z hz = 2 ∧
        (firstReturn π R ⟨z, hz⟩).val = π y ∧
        returnWord π L R z hz = [L y, L z]) := by
  intro R
  have hRS : R ⊆ S := Set.sdiff_subset
  refine ⟨⟨hmark, hE.not_mark⟩, fun z hz => ?_⟩
  set ySub := firstReturn π S ⟨z, hz.1⟩
  have hy_mem_S : ySub.val ∈ S := ySub.2
  refine ⟨fun hyR => firstReturn_subset_one π L hRS hz hyR, fun hyE => ?_⟩
  have hz_eq : π.symm ySub.val = z := by
    have hpy_mem : π.symm ySub.val ∈ S := hE.lit_out ySub.val hyE
    have h1 := (firstReturn_eq_one_of_mem π.symm L hy_mem_S hpy_mem).2.1
    have hinv : (firstReturn π S).symm ySub = ⟨z, hz.1⟩ := (firstReturn π S).symm_apply_apply _
    have hsymm_val : ((firstReturn π S).symm ySub).val =
        (firstReturn π.symm S ⟨ySub.val, hy_mem_S⟩).val := rfl
    have h2 : z = (firstReturn π.symm S ⟨ySub.val, hy_mem_S⟩).val := by
      rw [← hsymm_val, hinv]
    exact h1.symm.trans h2.symm
  have hy_eq : ySub.val = π z := by
    rw [← hz_eq, Equiv.apply_symm_apply]
  have hz_lit : π z ∈ S := hy_eq ▸ hy_mem_S
  have hy_lit : π ySub.val ∈ S := hE.lit_in ySub.val hyE
  have hpy_R : π ySub.val ∈ R := ⟨hy_lit, hE.indep ySub.val hyE⟩
  have hz1 := firstReturn_eq_one_of_mem π L hz.1 hz_lit
  have hy1 := firstReturn_eq_one_of_mem π L hy_mem_S hy_lit
  have h1 : ySub.val ∉ R := fun h => h.2 hyE
  have h2 : (firstReturn π S ySub).val ∈ R := by
    have : (firstReturn π S ySub).val = π ySub.val := hy1.2.1
    rw [this]
    exact hpy_R
  have htwo := firstReturn_subset_two π L hRS hz h1 h2
  refine ⟨hy_eq, hpy_R, ?_, ?_, ?_⟩
  · rw [htwo.1, hz1.1, hy1.1]
  · rw [htwo.2.1, hy1.2.1]
  · rw [htwo.2.2, hy1.2.2, hz1.2.2]
    rfl

end TwoStepElim

section AlternatingOracle

variable {α : Type*} [Fintype α] [DecidableEq α]

/-- Forward first-return permutation `Ψ_S = (firstReturn π S).symm` on `S`. -/
def fwdReturn (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)] : Equiv.Perm S :=
  (firstReturn π S).symm

/-- Predicate indicating that `x ∈ S` has a 1-step forward literal edge (`π.symm x ∈ S`). -/
def isLitOutBool (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)] (x : S) : Bool :=
  decide (π.symm x.val ∈ S)

/-- Exact greedy alternating recurrence along `mark`'s forward cycle in `S`, matching
`eval_alternating_2step_oracle` (`rank3_row_search.rs:607-616`):
returns `(eliminated_at_k, prev_was_kept_lit_after_k)`. -/
def oracleState (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    (mark : S) : ℕ → Bool × Bool
  | 0 => (false, isLitOutBool π S mark)
  | k + 1 =>
    let prevKeptLit := (oracleState π S mark k).2
    let cur := (fwdReturn π S)^[k + 1] mark
    let isLit := isLitOutBool π S cur
    if isLit && prevKeptLit && decide (cur ≠ mark) then
      (true, false)
    else
      (false, isLit)

/-- The canonical alternating 2-step literal-pair oracle `D_alt_2step_lit_oracle`:
rows along `mark`'s forward first-return cycle eliminated by `oracleState`. -/
def oracleAltElim (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    (mark : S) : Set α :=
  { x | ∃ k < Function.minimalPeriod (fwdReturn π S) mark,
      ((fwdReturn π S)^[k] mark).val = x ∧ (oracleState π S mark k).1 = true }

private theorem oracleState_elim_spec (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    (mark : S) {k : ℕ} (hk : (oracleState π S mark k).1 = true) :
    ∃ j, k = j + 1 ∧
      isLitOutBool π S ((fwdReturn π S)^[j + 1] mark) = true ∧
      (oracleState π S mark j).2 = true ∧
      (fwdReturn π S)^[j + 1] mark ≠ mark := by
  cases k with
  | zero => simp [oracleState] at hk
  | succ j =>
    refine ⟨j, rfl, ?_⟩
    dsimp only [oracleState] at hk
    by_cases hcond :
        (isLitOutBool π S ((fwdReturn π S)^[j + 1] mark) &&
          (oracleState π S mark j).2 &&
          decide ((fwdReturn π S)^[j + 1] mark ≠ mark)) = true
    · simp only [Bool.and_eq_true, decide_eq_true_eq] at hcond
      exact ⟨hcond.1.1, hcond.1.2, hcond.2⟩
    · simp only [hcond] at hk
      exact absurd hk Bool.false_ne_true

private theorem oracleState_prevKeptLit_imp_lit (π : Equiv.Perm α) (S : Set α)
    [DecidablePred (· ∈ S)] (mark : S) (j : ℕ)
    (h : (oracleState π S mark j).2 = true) :
    isLitOutBool π S ((fwdReturn π S)^[j] mark) = true := by
  cases j with
  | zero => exact h
  | succ i =>
    dsimp only [oracleState] at h
    by_cases hcond :
        (isLitOutBool π S ((fwdReturn π S)^[i + 1] mark) &&
          (oracleState π S mark i).2 &&
          decide ((fwdReturn π S)^[i + 1] mark ≠ mark)) = true
    · simp only [hcond, ↓reduceIte] at h
      exact absurd h Bool.false_ne_true
    · simp only [hcond] at h
      exact h

private theorem oracleState_not_elim_of_prevKeptLit (π : Equiv.Perm α) (S : Set α)
    [DecidablePred (· ∈ S)] (mark : S) (j : ℕ)
    (h : (oracleState π S mark j).2 = true) :
    (oracleState π S mark j).1 = false := by
  cases j with
  | zero => rfl
  | succ i =>
    dsimp only [oracleState] at h ⊢
    by_cases hcond :
        (isLitOutBool π S ((fwdReturn π S)^[i + 1] mark) &&
          (oracleState π S mark i).2 &&
          decide ((fwdReturn π S)^[i + 1] mark ≠ mark)) = true
    · simp only [hcond, ↓reduceIte] at h
      exact absurd h Bool.false_ne_true
    · simp only [hcond]
      rfl

omit [DecidableEq α] in
private theorem fwdReturn_iterate_inj {π : Equiv.Perm α} {S : Set α} [DecidablePred (· ∈ S)]
    {mark : S} {a b : ℕ}
    (ha : a < Function.minimalPeriod (fwdReturn π S) mark)
    (hb : b < Function.minimalPeriod (fwdReturn π S) mark)
    (heq : (fwdReturn π S)^[a] mark = (fwdReturn π S)^[b] mark) : a = b := by
  by_contra hne
  wlog hlt : a < b generalizing a b
  · exact this hb ha heq.symm (Ne.symm hne) (lt_of_le_of_ne (not_lt.mp hlt) (Ne.symm hne))
  have hper : Function.IsPeriodicPt (fwdReturn π S) (b - a) mark := by
    apply ((fwdReturn π S).injective.iterate a)
    rw [← Function.iterate_add_apply, Nat.add_sub_of_le hlt.le, heq]
  have hle := hper.minimalPeriod_le (Nat.sub_pos_of_lt hlt)
  omega

/-- **Oracle Validity Theorem**: `oracleAltElim` unconditionally satisfies `IsTwoStepLitElim`
(and hence by `twoStepLitElim_valid` and `subsetTour_bwt` defines a valid 2-step first-return
representation of exact BWT inversion). -/
theorem oracleAltElim_isTwoStepLitElim (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    (mark : S) :
    IsTwoStepLitElim π S mark.val (oracleAltElim π S mark) where
  subset := by
    rintro x ⟨k, _, rfl, _⟩
    exact ((fwdReturn π S)^[k] mark).2
  not_mark := by
    rintro ⟨k, _, hk_eq, hk_elim⟩
    obtain ⟨j, rfl, _, _, hne⟩ := oracleState_elim_spec π S mark hk_elim
    exact hne (Subtype.ext hk_eq)
  lit_in := by
    rintro x ⟨k, _, rfl, hk_elim⟩
    obtain ⟨j, rfl, _, hj_kept, _⟩ := oracleState_elim_spec π S mark hk_elim
    have hj_lit : π.symm ((fwdReturn π S)^[j] mark).val ∈ S :=
      of_decide_eq_true (oracleState_prevKeptLit_imp_lit π S mark j hj_kept)
    have hstep_eq : ((fwdReturn π S)^[j + 1] mark).val =
        π.symm ((fwdReturn π S)^[j] mark).val := by
      rw [Function.iterate_succ_apply']
      exact (firstReturn_eq_one_of_mem π.symm (fun _ => ())
        ((fwdReturn π S)^[j] mark).2 hj_lit).2.1
    rw [hstep_eq, Equiv.apply_symm_apply]
    exact ((fwdReturn π S)^[j] mark).2
  lit_out := by
    rintro x ⟨k, _, rfl, hk_elim⟩
    obtain ⟨j, rfl, hlit, _, _⟩ := oracleState_elim_spec π S mark hk_elim
    exact of_decide_eq_true hlit
  indep := by
    rintro x ⟨k, hk_lt, rfl, hk_elim⟩ ⟨t, ht_lt, ht_eq, ht_elim⟩
    obtain ⟨j, rfl, _, hj_kept, _⟩ := oracleState_elim_spec π S mark hk_elim
    have hj_lit : π.symm ((fwdReturn π S)^[j] mark).val ∈ S :=
      of_decide_eq_true (oracleState_prevKeptLit_imp_lit π S mark j hj_kept)
    have hstep_eq : ((fwdReturn π S)^[j + 1] mark).val =
        π.symm ((fwdReturn π S)^[j] mark).val := by
      rw [Function.iterate_succ_apply']
      exact (firstReturn_eq_one_of_mem π.symm (fun _ => ())
        ((fwdReturn π S)^[j] mark).2 hj_lit).2.1
    have hprev : ((fwdReturn π S)^[t] mark) = (fwdReturn π S)^[j] mark := by
      apply Subtype.ext
      rw [ht_eq, hstep_eq, Equiv.apply_symm_apply]
    have htj : t = j := fwdReturn_iterate_inj ht_lt (Nat.lt_of_succ_lt hk_lt) hprev
    subst htj
    have hfalse := oracleState_not_elim_of_prevKeptLit π S mark t hj_kept
    rw [hfalse] at ht_elim
    cases ht_elim

end AlternatingOracle

section FirstSecondColumns

variable {n : ℕ} {α : Type*} [LinearOrder α]

/-- The BWT first column `F` of a last column `L`: `F(i) = L(Ψ(i)) = L(Tuple.sort L i)`. -/
noncomputable def bwtFirst (L : Fin n → α) (i : Fin n) : α :=
  L (Tuple.sort L i)

/-- The BWT second column `F₂` of a last column `L`: `F₂(i) = F(Ψ(i))`. -/
noncomputable def bwtSecond (L : Fin n → α) (i : Fin n) : α :=
  bwtFirst L (Tuple.sort L i)

/-- Shifting `L` forward by `Ψ = Tuple.sort L` recovers `F`. -/
theorem bwtLast_psi_eq_bwtFirst (L : Fin n → α) (i : Fin n) :
    L (Tuple.sort L i) = bwtFirst L i := rfl

/-- Shifting `(L, F)` forward by `Ψ = Tuple.sort L` yields `(F, F₂)`. -/
theorem bwtLF_psi_eq_bwtFF2 (L : Fin n → α) (i : Fin n) :
    (L (Tuple.sort L i), bwtFirst L (Tuple.sort L i)) = (bwtFirst L i, bwtSecond L i) := rfl

/-- Shifting `(F, F₂)` backward by `LF = lf L` yields `(L, F)`. -/
theorem bwtFF2_lf_eq_bwtLF (L : Fin n → α) (i : Fin n) :
    (bwtFirst L (lf L i), bwtSecond L (lf L i)) = (L i, bwtFirst L i) := by
  simp only [bwtFirst, bwtSecond, lf, Equiv.apply_symm_apply]

end FirstSecondColumns

section NonLocalityCounterexample

/-- The 6-symbol witness block `t = "$abxab"` over `Fin 4` (`$ = 0, a = 1, b = 2, x = 3`). -/
def witnessText : Fin 6 → Fin 4 := ![0, 1, 2, 3, 1, 2]

/-- The expected sorted rotation permutation `bwtPerm witnessText`. -/
private def witnessBwtPerm : Equiv.Perm (Fin 6) where
  toFun := ![0, 4, 1, 5, 2, 3]
  invFun := ![0, 2, 4, 5, 1, 3]
  left_inv := by decide
  right_inv := by decide

/-- The explicit BWT last column `L = "bx$aab"` of `witnessText`. -/
def witnessL : Fin 6 → Fin 4 := ![2, 3, 0, 1, 1, 2]

/-- The explicit forward `Ψ` permutation `0 ↦ 2 ↦ 4 ↦ 5 ↦ 1 ↦ 3 ↦ 0` of `witnessL`. -/
private def witnessPsi : Equiv.Perm (Fin 6) where
  toFun := ![2, 3, 4, 0, 5, 1]
  invFun := ![3, 5, 0, 1, 2, 4]
  left_inv := by decide
  right_inv := by decide

private theorem witness_rot_lt_step (k : Fin 5) :
    rotation witnessText (witnessBwtPerm k.castSucc) <
      rotation witnessText (witnessBwtPerm k.succ) := by
  have hlt : ∀ a b : Fin 6,
      (∃ j : Fin 6, (∀ i : Fin 6, i < j → witnessText (a + i) = witnessText (b + i)) ∧
        witnessText (a + j) < witnessText (b + j)) →
      rotation witnessText a < rotation witnessText b := by
    rintro a b ⟨j, hpre, hlt_j⟩
    exact ⟨j, fun i hi => hpre i hi, hlt_j⟩
  apply hlt
  revert k
  decide

private theorem witness_rot_strictMono :
    StrictMono (rotation witnessText ∘ witnessBwtPerm) := by
  intro a b hab
  have haux : ∀ d : ℕ, ∀ i : Fin 6, (hi : i.val + d + 1 < 6) →
      rotation witnessText (witnessBwtPerm i) <
        rotation witnessText (witnessBwtPerm ⟨i.val + d + 1, hi⟩) := by
    intro d
    induction d with
    | zero =>
      intro i hi
      exact witness_rot_lt_step ⟨i.val, by omega⟩
    | succ d ih =>
      intro i hi
      have h1 := ih i (by omega)
      have h2 := witness_rot_lt_step ⟨i.val + d + 1, by omega⟩
      exact lt_trans h1 h2
  have hbd : a.val + (b.val - a.val - 1) + 1 < 6 := by omega
  have hfin : (⟨a.val + (b.val - a.val - 1) + 1, hbd⟩ : Fin 6) = b := by
    ext; dsimp; omega
  change rotation witnessText (witnessBwtPerm a) < rotation witnessText (witnessBwtPerm b)
  rw [← hfin]
  exact haux (b.val - a.val - 1) a hbd

private theorem witness_bwtPerm_eq : bwtPerm witnessText = witnessBwtPerm := by
  have huniq := Tuple.unique_monotone (Tuple.monotone_sort (rotation witnessText))
    witness_rot_strictMono.monotone
  have hinj : Function.Injective (rotation witnessText) := by
    intro x y hxy
    have := witness_rot_strictMono.injective
      (show (rotation witnessText ∘ witnessBwtPerm) (witnessBwtPerm.symm x) =
          (rotation witnessText ∘ witnessBwtPerm) (witnessBwtPerm.symm y) by
        simpa using hxy)
    exact witnessBwtPerm.symm.injective this
  apply Equiv.ext
  intro i
  exact hinj (congrFun huniq i)

/-- The BWT last column of `witnessText` is `witnessL = ![2, 3, 0, 1, 1, 2]`. -/
theorem witness_bwtLast : bwtLast witnessText = witnessL := by
  funext i
  simp only [bwtLast, witness_bwtPerm_eq]
  revert i
  decide

/-- The BWT origin row of `witnessText` is row `0`. -/
theorem witness_bwtOrigPtr : bwtOrigPtr witnessText = 0 := by
  simp [bwtOrigPtr, witness_bwtPerm_eq, witnessBwtPerm]

private theorem witness_sort_eq : Tuple.sort witnessL = witnessPsi := by
  have hlt_iff : ∀ p q : Fin 6,
      lf witnessL p < lf witnessL q ↔ witnessPsi.symm p < witnessPsi.symm q := by
    intro p q
    rw [lf_lt_lf_iff]
    revert p q
    decide
  have hsymm_eq : lf witnessL = witnessPsi.symm := by
    apply Equiv.ext
    intro p
    apply Fin.ext
    have h1' : (lf witnessL p).val =
        (Finset.univ.filter fun q : Fin 6 => lf witnessL q < lf witnessL p).card := by
      have := Fin.card_Iio (lf witnessL p)
      rw [show Finset.Iio (lf witnessL p) =
        Finset.univ.filter (fun k : Fin 6 => k < lf witnessL p) by ext; simp] at this
      rw [← this]
      refine Finset.card_bij (fun k _ => Tuple.sort witnessL k) (fun k hk => ?_)
        (fun _ _ _ _ h => (Tuple.sort witnessL).injective h) (fun q hq => ?_)
      · simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hk ⊢
        simpa [lf] using hk
      · refine ⟨lf witnessL q, ?_, by simp [lf]⟩
        simpa using hq
    have h2' : (witnessPsi.symm p).val =
        (Finset.univ.filter fun q : Fin 6 => witnessPsi.symm q < witnessPsi.symm p).card := by
      have := Fin.card_Iio (witnessPsi.symm p)
      rw [show Finset.Iio (witnessPsi.symm p) =
        Finset.univ.filter (fun k : Fin 6 => k < witnessPsi.symm p) by ext; simp] at this
      rw [← this]
      refine Finset.card_bij (fun k _ => witnessPsi k) (fun k hk => ?_)
        (fun _ _ _ _ h => witnessPsi.injective h) (fun q hq => ?_)
      · simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hk ⊢
        simpa using hk
      · refine ⟨witnessPsi.symm q, ?_, by simp⟩
        simpa using hq
    rw [h1', h2']
    congr 1
    ext q
    simp [hlt_iff]
  simpa [lf] using congrArg Equiv.symm hsymm_eq

private theorem fwdReturn_univ_val {γ : Type*} [Fintype γ] (π : Equiv.Perm γ) (x : γ) :
    (fwdReturn π Set.univ ⟨x, trivial⟩).val = π.symm x :=
  firstReturn_univ_val π.symm x

private theorem fwdReturn_univ_iterate_val {γ : Type*} [Fintype γ] (π : Equiv.Perm γ)
    (k : ℕ) (x : γ) :
    ((fwdReturn π Set.univ)^[k] ⟨x, trivial⟩).val = π.symm^[k] x := by
  induction k with
  | zero => rfl
  | succ k ih =>
    rw [Function.iterate_succ_apply', Function.iterate_succ_apply']
    have h1 : (fwdReturn π Set.univ ((fwdReturn π Set.univ)^[k] ⟨x, trivial⟩)).val =
        π.symm ((fwdReturn π Set.univ)^[k] ⟨x, trivial⟩).val :=
      fwdReturn_univ_val π _
    rw [h1, ih]

private theorem witness_minimalPeriod :
    Function.minimalPeriod (fwdReturn (lf witnessL) Set.univ) ⟨0, trivial⟩ = 6 := by
  have hper : Function.IsPeriodicPt (fwdReturn (lf witnessL) Set.univ) 6 ⟨0, trivial⟩ := by
    apply Subtype.ext
    rw [fwdReturn_univ_iterate_val]
    change (Tuple.sort witnessL)^[6] 0 = 0
    rw [witness_sort_eq]
    decide
  apply le_antisymm
  · exact hper.minimalPeriod_le (by omega)
  · by_contra hlt
    have hlt' : Function.minimalPeriod (fwdReturn (lf witnessL) Set.univ) ⟨0, trivial⟩ < 6 :=
      not_le.mp hlt
    have hpos : 0 < Function.minimalPeriod (fwdReturn (lf witnessL) Set.univ) ⟨0, trivial⟩ :=
      hper.minimalPeriod_pos (by omega)
    have hfix : (Tuple.sort witnessL)^[
        Function.minimalPeriod (fwdReturn (lf witnessL) Set.univ) ⟨0, trivial⟩] 0 = 0 := by
      have h := congrArg Subtype.val
        (Function.iterate_minimalPeriod (f := fwdReturn (lf witnessL) Set.univ) (x := ⟨0, trivial⟩))
      rwa [fwdReturn_univ_iterate_val] at h
    rw [witness_sort_eq] at hfix
    generalize Function.minimalPeriod (fwdReturn (lf witnessL) Set.univ) ⟨0, trivial⟩ = m
      at hlt' hpos hfix
    match m with
    | 0 => omega
    | 1 | 2 | 3 | 4 | 5 => exact absurd hfix (by decide)
    | _ + 6 => omega

private theorem witness_oracleState_val (k : ℕ) (hk : k < 6) :
    oracleState (lf witnessL) Set.univ ⟨0, trivial⟩ k =
      if k % 2 = 1 then (true, false) else (false, true) := by
  have hlit : ∀ x : (Set.univ : Set (Fin 6)), isLitOutBool (lf witnessL) Set.univ x = true := by
    intro x; simp [isLitOutBool]
  have hne : ∀ j, j < 5 →
      (fwdReturn (lf witnessL) Set.univ)^[j + 1] ⟨0, trivial⟩ ≠ ⟨0, trivial⟩ := by
    intro j hj hEq
    have hv := congrArg Subtype.val hEq
    rw [fwdReturn_univ_iterate_val] at hv
    change (Tuple.sort witnessL)^[j + 1] 0 = 0 at hv
    rw [witness_sort_eq] at hv
    match j with
    | 0 | 1 | 2 | 3 | 4 => exact absurd hv (by decide)
    | _ + 5 => omega
  induction k with
  | zero => simp [oracleState, hlit]
  | succ j ih =>
    dsimp only [oracleState]
    rw [ih (by omega), hlit, decide_eq_true (hne j (by omega))]
    by_cases hodd : j % 2 = 1
    · have hnext : ¬ (j + 1) % 2 = 1 := by omega
      simp [hodd, hnext]
    · have hnext : (j + 1) % 2 = 1 := by omega
      simp [hodd, hnext]

/-- **Non-Locality Obstruction Theorem**: on the 6-symbol BWT `witnessText = "$abxab"` (with all
rows literal, `S = Set.univ`), adjacent rows `3` and `4` lie in the same maximal `L`-run
(`L 2 ≠ L 3 = L 4 ≠ L 5`) and the same `F`-bucket (`F 3 = F 4`), yet `3` is eliminated by
`oracleAltElim` while `4` is kept. Consequently, `D_alt_2step_lit_oracle` is not a local function
of `(L, F)` or of maximal `L`-runs. -/
theorem oracleAltElim_not_local_LF :
    let L := bwtLast witnessText
    let mark : (Set.univ : Set (Fin 6)) := ⟨bwtOrigPtr witnessText, trivial⟩
    L 2 ≠ L 3 ∧
    L 3 = L 4 ∧
    L 4 ≠ L 5 ∧
    bwtFirst L 3 = bwtFirst L 4 ∧
    (3 : Fin 6) ∈ oracleAltElim (lf L) Set.univ mark ∧
    (4 : Fin 6) ∉ oracleAltElim (lf L) Set.univ mark := by
  dsimp only
  rw [witness_bwtLast, witness_bwtOrigPtr]
  refine ⟨by decide, by decide, by decide, ?_, ?_, ?_⟩
  · simp only [bwtFirst, witness_sort_eq]; decide
  · refine ⟨5, by rw [witness_minimalPeriod]; omega, ?_, ?_⟩
    · rw [fwdReturn_univ_iterate_val]
      change (Tuple.sort witnessL)^[5] 0 = 3
      rw [witness_sort_eq]; decide
    · rw [witness_oracleState_val 5 (by omega)]; rfl
  · rintro ⟨k, hk_lt, hk_eq, hk_elim⟩
    rw [witness_minimalPeriod] at hk_lt
    rw [fwdReturn_univ_iterate_val] at hk_eq
    change (Tuple.sort witnessL)^[k] 0 = 4 at hk_eq
    rw [witness_sort_eq] at hk_eq
    have hk2 : k = 2 := by
      match k with
      | 2 => rfl
      | 0 | 1 | 3 | 4 | 5 => exact absurd hk_eq (by decide)
      | _ + 6 => omega
    subst hk2
    rw [witness_oracleState_val 2 (by omega)] at hk_elim
    simp at hk_elim

/-- Corollary: no predicate depending only on `(L i, F i)` can agree with `oracleAltElim` on
`witnessText`. -/
theorem oracleAltElim_ne_any_LF_pred :
    let L := bwtLast witnessText
    let mark : (Set.univ : Set (Fin 6)) := ⟨bwtOrigPtr witnessText, trivial⟩
    ¬ ∃ P : Fin 4 → Fin 4 → Prop,
        ∀ i : Fin 6, i ∈ oracleAltElim (lf L) Set.univ mark ↔ P (L i) (bwtFirst L i) := by
  dsimp only
  rintro ⟨P, hP⟩
  have ⟨_, hL34, _, hF34, h3_in, h4_out⟩ := oracleAltElim_not_local_LF
  exact h4_out ((hP 4).mpr (hL34 ▸ hF34 ▸ (hP 3).mp h3_in))

end NonLocalityCounterexample

section LocalBipartiteSelections

variable {n : ℕ} {α : Type*} [LinearOrder α]

/-- Local 1-gram bipartite elimination: eliminate literal-in / literal-out non-`mark` rows `x ∈ S`
with `L x ∈ A` and `F x ∈ B`. -/
def bipartite1Elim (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n)
    (A B : Set α) : Set (Fin n) :=
  { x ∈ S | x ≠ mark ∧ lf L x ∈ S ∧ Tuple.sort L x ∈ S ∧ L x ∈ A ∧ bwtFirst L x ∈ B }

/-- Any disjoint 1-gram bipartition `Disjoint A B` yields a valid two-step literal elimination. -/
theorem bipartite1Elim_isTwoStepLitElim (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n)
    {A B : Set α} (hAB : Disjoint A B) :
    IsTwoStepLitElim (lf L) S mark (bipartite1Elim L S mark A B) where
  subset _ hx := hx.1
  not_mark h := h.2.1 rfl
  lit_in _ hx := hx.2.2.1
  lit_out _ hx := hx.2.2.2.1
  indep x hx hpx := by
    have hLA : L x ∈ A := hx.2.2.2.2.1
    have hFB : bwtFirst L (lf L x) ∈ B := hpx.2.2.2.2.2
    have hFL : bwtFirst L (lf L x) = L x := by simp [bwtFirst, lf]
    exact Set.disjoint_left.mp hAB hLA (hFL ▸ hFB)

/-- **1-Gram Zero-Hole Predecessor Theorem**: when `Disjoint A B`, no row `u` in any `F`-bucket
`F u ∈ A` is eliminated. Every predecessor `u = LF(v)` of an eliminated row `v` lives in a
completely hole-free `F`-bucket. -/
theorem bipartite1Elim_zero_hole_pred (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n)
    {A B : Set α} (hAB : Disjoint A B) {u : Fin n} (hu : bwtFirst L u ∈ A) :
    u ∉ bipartite1Elim L S mark A B :=
  fun hmem => Set.disjoint_left.mp hAB hu hmem.2.2.2.2.2

/-- Local 2-gram De Bruijn bipartite elimination: eliminate literal-in / literal-out non-`mark`
rows `x ∈ S` with `(L x, F x) ∈ A₂` and `(F x, F₂ x) ∈ B₂`. -/
def debruijn2Elim (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n)
    (A₂ B₂ : Set (α × α)) : Set (Fin n) :=
  { x ∈ S | x ≠ mark ∧ lf L x ∈ S ∧ Tuple.sort L x ∈ S ∧
      (L x, bwtFirst L x) ∈ A₂ ∧ (bwtFirst L x, bwtSecond L x) ∈ B₂ }

/-- Any disjoint 2-gram De Bruijn bipartition `Disjoint A₂ B₂` yields a valid two-step literal
elimination. -/
theorem debruijn2Elim_isTwoStepLitElim (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n)
    {A₂ B₂ : Set (α × α)} (hAB : Disjoint A₂ B₂) :
    IsTwoStepLitElim (lf L) S mark (debruijn2Elim L S mark A₂ B₂) where
  subset _ hx := hx.1
  not_mark h := h.2.1 rfl
  lit_in _ hx := hx.2.2.1
  lit_out _ hx := hx.2.2.2.1
  indep x hx hpx := by
    have hA : (L x, bwtFirst L x) ∈ A₂ := hx.2.2.2.2.1
    have hB : (bwtFirst L (lf L x), bwtSecond L (lf L x)) ∈ B₂ := hpx.2.2.2.2.2
    rw [bwtFF2_lf_eq_bwtLF] at hB
    exact Set.disjoint_left.mp hAB hA hB

/-- **2-Gram Zero-Hole Predecessor Theorem**: when `Disjoint A₂ B₂`, no row `u` in any 2-gram
sub-interval `(F u, F₂ u) ∈ A₂` is eliminated. Since every eliminated row `v` has predecessor
`u = LF(v)` satisfying `(F u, F₂ u) = (L v, F v) ∈ A₂`, every predecessor sub-interval `I_{a,b}`
for `(a, b) ∈ A₂` is 100% hole-free, justifying direct zero-`new_id` predecessor addressing. -/
theorem debruijn2Elim_zero_hole_pred (L : Fin n → α) (S : Set (Fin n)) (mark : Fin n)
    {A₂ B₂ : Set (α × α)} (hAB : Disjoint A₂ B₂) {u : Fin n}
    (hu : (bwtFirst L u, bwtSecond L u) ∈ A₂) :
    u ∉ debruijn2Elim L S mark A₂ B₂ :=
  fun hmem => Set.disjoint_left.mp hAB hu hmem.2.2.2.2.2

end LocalBipartiteSelections

end LeanBwt
