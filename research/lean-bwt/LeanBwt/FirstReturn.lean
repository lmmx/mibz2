module

public import Mathlib.Data.Fintype.Basic
public import Mathlib.Data.Fintype.Pigeonhole
public import Mathlib.Data.Nat.ModEq
public import Mathlib.Dynamics.PeriodicPts.Defs
public import Mathlib.GroupTheory.Perm.Basic

/-!
# First-Return Maps and Orbit Return Words

## Role in the proof

mibz2 speeds up BWT inversion by repeatedly shrinking the active row interval `[0, m)` while
preserving the exact orbit structure of `LF`. This module develops the abstract dynamical-systems
backbone for that reduction, independent of both BWT and interval exchanges.

Given any permutation `π` on a finite type `α`, any label map `L : α → β`, and any subset `S ⊆ α`:

1. **First-return time and bijection (`exists_return`, `firstReturnTime`, `firstReturn`)**: by the
   pigeonhole principle every `x ∈ S` returns to `S` under positive iterates of `π`; taking the
   least positive return time `r_S(x)` yields a bijection `π_S : Equiv.Perm S`, whose inverse is
   the first-return map of `π⁻¹` to `S`.
2. **Forward-order return words (`returnWord`)**: along each excursion `x, π(x), …, π^{r-1}(x)`
   we collect the labels `L(π^j(x))` in reverse order, so that walking forwards along `π⁻¹ = Ψ`
   emits each return word left-to-right.
3. **One- and two-step tower laws (`firstReturn_subset_one`, `firstReturn_subset_two`)**: when
   shrinking `S` to a subset `T ⊆ S`, any point `x ∈ T` whose `π_S`-image stays in `T` keeps the
   same image and word, while any point whose `π_S`-image leaves `T` and returns in one further
   `π_S`-step composes its image to `π_S(π_S(x))` and concatenates its word as
   `returnWord(π_S(x)) ++ returnWord(x)`. This exact concatenation order is what
   `FlatSliceElim::eliminate` (`src/open/endpoint/out_scratch_flat.rs`) and `Elim::eliminate`
   (`src/open/endpoint.rs`) maintain when composing pieces.
4. **Closed-orbit readout (`firstReturnTime_eq_minimalPeriod_of_fixed`, `returnWord_fixed_getElem`)**:
   if `x ∈ S` is fixed by `π_S`, its return time is its full orbit length `minimalPeriod π x` and
   its return word spells out the entire `π⁻¹`-orbit cyclically.
-/

@[expose] public section

namespace LeanBwt

section FirstReturn

variable {α β : Type*} [Fintype α]

/-- Every element of a subset `S` returns to `S` in finitely many positive iterates of a
permutation `π` on a finite type. -/
theorem exists_return (π : Equiv.Perm α) {S : Set α} {x : α} (hx : x ∈ S) :
    ∃ k : ℕ, 0 < k ∧ π^[k] x ∈ S := by
  obtain ⟨a, b, hne, hab⟩ := Finite.exists_ne_map_eq_of_infinite (fun k : ℕ => π^[k] x)
  wlog hlt : a < b generalizing a b
  · exact this b a hne.symm hab.symm (lt_of_le_of_ne (not_lt.mp hlt) hne.symm)
  refine ⟨b - a, Nat.sub_pos_of_lt hlt, ?_⟩
  have h1 : π^[a] (π^[b - a] x) = π^[a] x := by
    rw [← Function.iterate_add_apply, Nat.add_sub_of_le hlt.le, hab.symm]
  rwa [(π.injective.iterate a) h1]

/-- The first-return time `r_S(x) = min { k ≥ 1 | π^[k] x ∈ S }` of `x ∈ S` under `π`. -/
def firstReturnTime (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    (x : α) (hx : x ∈ S) : ℕ :=
  Nat.find (exists_return π hx)

/-- `firstReturnTime` is strictly positive. -/
theorem firstReturnTime_pos (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    (x : α) (hx : x ∈ S) : 0 < firstReturnTime π S x hx :=
  (Nat.find_spec (exists_return π hx)).1

/-- Applying `π` `firstReturnTime` times lands back in `S`. -/
theorem iterate_firstReturnTime_mem (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    (x : α) (hx : x ∈ S) : π^[firstReturnTime π S x hx] x ∈ S :=
  (Nat.find_spec (exists_return π hx)).2

/-- No strictly earlier positive iterate lands in `S`. -/
theorem iterate_notMem_of_lt_firstReturnTime (π : Equiv.Perm α) (S : Set α)
    [DecidablePred (· ∈ S)] {x : α} (hx : x ∈ S) {j : ℕ}
    (hj0 : 0 < j) (hj : j < firstReturnTime π S x hx) : π^[j] x ∉ S :=
  fun hmem => Nat.find_min (exists_return π hx) hj ⟨hj0, hmem⟩

/-- Uniqueness characterization of `firstReturnTime`. -/
theorem firstReturnTime_eq_of_spec (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    {x : α} (hx : x ∈ S) {k : ℕ} (hk0 : 0 < k) (hk : π^[k] x ∈ S)
    (hmin : ∀ j, 0 < j → j < k → π^[j] x ∉ S) :
    firstReturnTime π S x hx = k := by
  apply le_antisymm
  · exact Nat.find_min' (exists_return π hx) ⟨hk0, hk⟩
  · by_contra hlt
    exact hmin _ (firstReturnTime_pos π S x hx) (not_le.mp hlt)
      (iterate_firstReturnTime_mem π S x hx)

omit [Fintype α] in
/-- Cancelling `j` forward and backward iterates of a permutation. -/
theorem perm_iterate_symm_iterate (π : Equiv.Perm α) (j : ℕ) (x : α) :
    π^[j] (π.symm^[j] x) = x :=
  π.right_inv.iterate j x

omit [Fintype α] in
/-- Cancelling `j` backward and forward iterates of a permutation. -/
theorem perm_symm_iterate_iterate (π : Equiv.Perm α) (j : ℕ) (x : α) :
    π.symm^[j] (π^[j] x) = x :=
  π.left_inv.iterate j x

omit [Fintype α] in
/-- `π.symm^[j] (π^[k] x) = π^[k - j] x` whenever `j ≤ k`. -/
theorem symm_iterate_iterate_eq (π : Equiv.Perm α) {j k : ℕ} (hjk : j ≤ k) (x : α) :
    π.symm^[j] (π^[k] x) = π^[k - j] x := by
  apply (π.injective.iterate j)
  rw [perm_iterate_symm_iterate, ← Function.iterate_add_apply, Nat.add_sub_of_le hjk]

/-- Reversibility of first return: `firstReturnTime π.symm S (π^[r] x) = r` and `π.symm^[r]`
returns to `x`. -/
theorem firstReturn_symm_comp (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)]
    (x : α) (hx : x ∈ S) :
    let k := firstReturnTime π S x hx
    let hy := iterate_firstReturnTime_mem π S x hx
    π.symm^[firstReturnTime π.symm S (π^[k] x) hy] (π^[k] x) = x := by
  intro k hy
  have hk_eq : firstReturnTime π.symm S (π^[k] x) hy = k := by
    refine firstReturnTime_eq_of_spec π.symm S hy (firstReturnTime_pos π S x hx) ?_ ?_
    · rw [symm_iterate_iterate_eq π le_rfl x, Nat.sub_self]
      simpa using hx
    · intro j hj0 hjk
      rw [symm_iterate_iterate_eq π hjk.le x]
      exact iterate_notMem_of_lt_firstReturnTime π S hx (Nat.sub_pos_of_lt hjk)
        (Nat.sub_lt (firstReturnTime_pos π S x hx) hj0)
  rw [hk_eq, symm_iterate_iterate_eq π le_rfl x, Nat.sub_self]
  rfl

/-- The first-return map `π_S : Equiv.Perm S` sending each `x ∈ S` to `π^[r_S(x)] x`.
Its inverse is the first-return map of `π.symm` to `S`. -/
def firstReturn (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)] : Equiv.Perm S where
  toFun x := ⟨π^[firstReturnTime π S x.1 x.2] x.1, iterate_firstReturnTime_mem π S x.1 x.2⟩
  invFun x :=
    ⟨π.symm^[firstReturnTime π.symm S x.1 x.2] x.1, iterate_firstReturnTime_mem π.symm S x.1 x.2⟩
  left_inv x := Subtype.ext (firstReturn_symm_comp π S x.1 x.2)
  right_inv x := Subtype.ext (by simpa using firstReturn_symm_comp π.symm S x.1 x.2)

/-- The forward-order return word carried by `x ∈ S`: the labels `L (π^[j] x)` for
`0 ≤ j < firstReturnTime π S x hx`, reversed so that stepping backwards along `π = LF`
reads the word in reverse and stepping forwards along `π⁻¹ = Ψ` reads it forwards. -/
def returnWord (π : Equiv.Perm α) (L : α → β) (S : Set α) [DecidablePred (· ∈ S)]
    (x : α) (hx : x ∈ S) : List β :=
  (List.ofFn fun j : Fin (firstReturnTime π S x hx) => L (π^[j.val] x)).reverse

/-- The length of `returnWord` equals `firstReturnTime`. -/
@[simp]
theorem returnWord_length (π : Equiv.Perm α) (L : α → β) (S : Set α) [DecidablePred (· ∈ S)]
    (x : α) (hx : x ∈ S) : (returnWord π L S x hx).length = firstReturnTime π S x hx := by
  simp [returnWord]

/-- Indexing into `returnWord`: position `u` holds `L (π^[r - 1 - u] x)`. -/
theorem returnWord_getElem (π : Equiv.Perm α) (L : α → β) (S : Set α) [DecidablePred (· ∈ S)]
    (x : α) (hx : x ∈ S) (u : ℕ) (hu : u < (returnWord π L S x hx).length) :
    (returnWord π L S x hx)[u] = L (π^[firstReturnTime π S x hx - 1 - u] x) := by
  simp [returnWord, List.getElem_reverse]

/-- On `Set.univ`, the first-return time is `1`, the first-return map is `π`, and the return
word is the singleton `[L x]`. -/
theorem firstReturnTime_univ (π : Equiv.Perm α) (x : α) :
    firstReturnTime π Set.univ x trivial = 1 :=
  firstReturnTime_eq_of_spec π Set.univ trivial Nat.zero_lt_one trivial (fun _ h0 h1 => by omega)

/-- On `Set.univ`, the first-return map agrees with `π`. -/
theorem firstReturn_univ_val (π : Equiv.Perm α) (x : α) :
    (firstReturn π Set.univ ⟨x, trivial⟩).val = π x := by
  simp [firstReturn, firstReturnTime_univ]

/-- On `Set.univ`, the return word is the singleton `[L x]`. -/
theorem returnWord_univ (π : Equiv.Perm α) (L : α → β) (x : α) :
    returnWord π L Set.univ x trivial = [L x] := by
  simp [returnWord, firstReturnTime_univ]

/-- Tower property (one-step case): if `T ⊆ S`, `x ∈ T`, and the first return of `x` to `S`
already lies in `T`, then the first-return time, destination, and return word to `T` are
unchanged from `S`. Justifies leaving unaffected intervals untouched in `FlatSliceElim::eliminate`
(`src/open/endpoint/out_scratch_flat.rs`) and `Elim::eliminate` (`src/open/endpoint.rs`). -/
theorem firstReturn_subset_one (π : Equiv.Perm α) (L : α → β) {S T : Set α}
    [DecidablePred (· ∈ S)] [DecidablePred (· ∈ T)] (hTS : T ⊆ S) {x : α} (hx : x ∈ T)
    (h1 : (firstReturn π S ⟨x, hTS hx⟩).val ∈ T) :
    firstReturnTime π T x hx = firstReturnTime π S x (hTS hx) ∧
    (firstReturn π T ⟨x, hx⟩).val = (firstReturn π S ⟨x, hTS hx⟩).val ∧
    returnWord π L T x hx = returnWord π L S x (hTS hx) := by
  have htime : firstReturnTime π T x hx = firstReturnTime π S x (hTS hx) :=
    firstReturnTime_eq_of_spec π T hx (firstReturnTime_pos π S x (hTS hx)) h1
      (fun j hj0 hjk hmem => iterate_notMem_of_lt_firstReturnTime π S (hTS hx) hj0 hjk (hTS hmem))
  refine ⟨htime, ?_, ?_⟩
  · simp [firstReturn, htime]
  · apply List.ext_getElem
    · simp [htime]
    · intro u hu _
      rw [returnWord_getElem, returnWord_getElem, htime]

/-- Tower property (two-step case): if `T ⊆ S`, `x ∈ T`, `y = π_S(x) ∉ T`, and `π_S(y) ∈ T`,
then `π_T(x) = π_S(π_S(x))`, return times add, and the forward-order return word concatenates
as `returnWord(y) ++ returnWord(x)`. Justifies the word-concatenation order (`word x ++ word y`)
in `FlatSlice::put` / `FlatSliceElim::eliminate` (`src/open/endpoint/out_scratch_flat.rs`) and
`Elim::eliminate` (`src/open/endpoint.rs`). -/
theorem firstReturn_subset_two (π : Equiv.Perm α) (L : α → β) {S T : Set α}
    [DecidablePred (· ∈ S)] [DecidablePred (· ∈ T)] (hTS : T ⊆ S) {x : α} (hx : x ∈ T)
    (h1 : (firstReturn π S ⟨x, hTS hx⟩).val ∉ T)
    (h2 : (firstReturn π S (firstReturn π S ⟨x, hTS hx⟩)).val ∈ T) :
    let y := firstReturn π S ⟨x, hTS hx⟩
    firstReturnTime π T x hx = firstReturnTime π S x (hTS hx) + firstReturnTime π S y.1 y.2 ∧
    (firstReturn π T ⟨x, hx⟩).val = (firstReturn π S y).val ∧
    returnWord π L T x hx = returnWord π L S y.1 y.2 ++ returnWord π L S x (hTS hx) := by
  intro y
  set k₁ := firstReturnTime π S x (hTS hx)
  set k₂ := firstReturnTime π S y.1 y.2
  have hy_val : y.1 = π^[k₁] x := rfl
  have htime : firstReturnTime π T x hx = k₁ + k₂ := by
    refine firstReturnTime_eq_of_spec π T hx (Nat.add_pos_left (firstReturnTime_pos π S x _) _)
      ?_ ?_
    · rw [Nat.add_comm, Function.iterate_add_apply]
      exact h2
    · intro j hj0 hjk hmem
      rcases lt_trichotomy j k₁ with hlt | rfl | hgt
      · exact iterate_notMem_of_lt_firstReturnTime π S (hTS hx) hj0 hlt (hTS hmem)
      · exact h1 hmem
      · have hj' : π^[j - k₁] y.1 = π^[j] x := by
          rw [hy_val, ← Function.iterate_add_apply, Nat.sub_add_cancel hgt.le]
        exact iterate_notMem_of_lt_firstReturnTime π S y.2 (Nat.sub_pos_of_lt hgt) (by omega)
          (hj'.symm ▸ hTS hmem)
  refine ⟨htime, ?_, ?_⟩
  · change π^[firstReturnTime π T x hx] x = π^[k₂] y.1
    rw [htime, Nat.add_comm, Function.iterate_add_apply, ← hy_val]
  · apply List.ext_getElem
    · rw [returnWord_length, List.length_append, returnWord_length, returnWord_length, htime]
      omega
    · intro u hu _
      rw [returnWord_getElem, htime, List.getElem_append]
      split_ifs with hlt
      · rw [returnWord_getElem]
        have hlt' : u < k₂ := by simpa [k₂] using hlt
        change L (π^[k₁ + k₂ - 1 - u] x) = L (π^[k₂ - 1 - u] y.1)
        rw [hy_val, ← Function.iterate_add_apply]
        congr 2
        omega
      · rw [returnWord_getElem]
        have hge' : k₂ ≤ u := by simpa [k₂] using hlt
        simp only [returnWord_length]
        change L (π^[k₁ + k₂ - 1 - u] x) = L (π^[k₁ - 1 - (u - k₂)] x)
        congr 2
        omega

/-- A fixed point `x ∈ S` of the first-return map `firstReturn π S` has first-return time equal
to its full orbit length `Function.minimalPeriod π x`. -/
theorem firstReturnTime_eq_minimalPeriod_of_fixed (π : Equiv.Perm α) (S : Set α)
    [DecidablePred (· ∈ S)] {x : α} (hx : x ∈ S)
    (hfix : firstReturn π S ⟨x, hx⟩ = ⟨x, hx⟩) :
    firstReturnTime π S x hx = Function.minimalPeriod π x := by
  have hper : Function.IsPeriodicPt π (firstReturnTime π S x hx) x := congrArg Subtype.val hfix
  have hpos := firstReturnTime_pos π S x hx
  apply le_antisymm
  · have hmpos := hper.minimalPeriod_pos hpos
    by_contra hgt
    have hlt := not_le.mp hgt
    have hmem : π^[Function.minimalPeriod π x] x ∈ S := by
      rw [Function.iterate_minimalPeriod]; exact hx
    exact iterate_notMem_of_lt_firstReturnTime π S hx hmpos hlt hmem
  · exact hper.minimalPeriod_le hpos

/-- Reading out a closed orbit: if `x ∈ S` is a fixed point of `firstReturn π S` with return
word `w` and `q = π^[r] x` with `r < w.length`, then stepping forward from `q` by `π.symm`
reads `w` cyclically starting at index `(w.length - r) % w.length`. -/
theorem returnWord_fixed_getElem (π : Equiv.Perm α) (L : α → β) (S : Set α)
    [DecidablePred (· ∈ S)] {x q : α} (hx : x ∈ S)
    (hfix : firstReturn π S ⟨x, hx⟩ = ⟨x, hx⟩) {r : ℕ}
    (hr : r < (returnWord π L S x hx).length) (hq : π^[r] x = q) (j : ℕ) :
    let w := returnWord π L S x hx
    w[(w.length - r + j) % w.length]'(Nat.mod_lt _ (Nat.lt_of_le_of_lt (Nat.zero_le r) hr)) =
      L (π.symm^[j + 1] q) := by
  intro w
  set p := firstReturnTime π S x hx
  have hp_len : w.length = p := returnWord_length π L S x hx
  have hr' : r < p := hp_len ▸ hr
  have hp_pos : 0 < p := firstReturnTime_pos π S x hx
  have hper : Function.IsPeriodicPt π p x := congrArg Subtype.val hfix
  set u := (w.length - r + j) % w.length
  have hu : u < p := hp_len ▸ Nat.mod_lt _ (hp_len.symm ▸ hp_pos)
  rw [returnWord_getElem]
  congr 1
  have hmod : j + 1 + (p - 1 - u) ≡ r [MOD p] := by
    have h1 : u ≡ p - r + j [MOD p] := by
      simpa [u, hp_len] using Nat.mod_modEq (p - r + j) p
    have h2 : j + 1 + (p - 1 - u) + u ≡ r + (p - r + j) [MOD p] := by
      have hsum : j + 1 + (p - 1 - u) + u = r + (p - r + j) := by omega
      rw [hsum]
    exact Nat.ModEq.add_right_cancel' u (h2.trans (h1.symm.add_left r))
  have hEq : π^[j + 1] (π^[p - 1 - u] x) = q := by
    rw [← Function.iterate_add_apply, ← hper.iterate_mod_apply, hmod, hper.iterate_mod_apply, hq]
  rw [← hEq, perm_symm_iterate_iterate]

end FirstReturn

end LeanBwt
