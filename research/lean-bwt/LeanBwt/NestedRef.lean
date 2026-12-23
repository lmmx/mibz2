module

public import LeanBwt.Cost

/-!
# Nested Referenced First-Return Induction and Reference-Chasing Conservation

Formalizes two-level (nested) first-return induction where level-2 words store
**references** (`RefWord ι₁ := List ι₁`, i.e. `WordIET ι₁ ι₂` over token alphabet `ι₁`)
into level-1's return-word dictionary instead of expanding them into a second byte dictionary.

Key definitions and theorems (zero `sorry`):
- `RefWord ι₁ := List ι₁` and `expandRef dict₁ r := r.flatMap dict₁`.
- `expandRef_nil`, `expandRef_singleton`, `expandRef_append`, `expandRef_length`: exact
  monoid homomorphism laws allowing level-2 elimination to compose references without
  expanding level-1 bytes.
- `nested_returnWord_exact`: for any nested subsets `T ⊆ S ⊆ β` and any token labelling
  `tok₁ : S → ι₁` with `dict₁ (tok₁ y) = returnWord π L S y`, the level-2 return word in `T`
  is the exact `expandRef dict₁` of the level-2 reference word over `S`.
- `sum_firstReturnTime_eq_card_of_singleCycle`: for any permutation `φ` acting transitively
  as a single cycle on a finite type `β` and any non-empty subset `T ⊆ β`, the sum of
  first-return times over `T` equals `Fintype.card β`.
- `nestedRef_chases_eq_m1`: corollary for `T = B₂ ⊆ B₁` on a single-cycle level-1 map —
  even when level-2 reduces dependent hops from `m₁ = |B₁|` to `m₂ = |B₂|`, the total number
  of level-1 token references dereferenced across one full level-2 tour equals `m₁` identically.
- `refWordIET_wordAt_expand` and `refWordIET_step_expand`: expanding a `WordIET ι₁ ι₂`
  via `expandRef dict₁` commutes identically with both `wordAt` and `WordIET.step`.
-/

@[expose] public section

namespace LeanBwt

/-- A non-expanding level-2 return word storing a sequence of level-1 dictionary references. -/
abbrev RefWord (ι₁ : Type*) := List ι₁

/-- Expand a sequence of level-1 token references through `dict₁` into output symbols. -/
def expandRef {α ι₁ : Type*} (dict₁ : ι₁ → List α) (r : RefWord ι₁) : List α :=
  r.flatMap dict₁

@[simp]
theorem expandRef_nil {α ι₁ : Type*} (dict₁ : ι₁ → List α) :
    expandRef dict₁ [] = [] := rfl

@[simp]
theorem expandRef_singleton {α ι₁ : Type*} (dict₁ : ι₁ → List α) (t : ι₁) :
    expandRef dict₁ [t] = dict₁ t := by
  simp [expandRef]

/-- Concatenating reference words commutes with expansion (`expandRef` is a monoid morphism). -/
theorem expandRef_append {α ι₁ : Type*} (dict₁ : ι₁ → List α) (r₁ r₂ : RefWord ι₁) :
    expandRef dict₁ (r₁ ++ r₂) = expandRef dict₁ r₁ ++ expandRef dict₁ r₂ := by
  simp [expandRef, List.flatMap_append]

/-- Expanded byte length is the sum of the referenced level-1 word lengths. -/
theorem expandRef_length {α ι₁ : Type*} (dict₁ : ι₁ → List α) (r : RefWord ι₁) :
    (expandRef dict₁ r).length = (r.map (fun t => (dict₁ t).length)).sum := by
  induction r with
  | nil => simp [expandRef]
  | cons t ts ih =>
    simp only [expandRef, List.flatMap_cons, List.length_append, List.map_cons, List.sum_cons]
    have : ts.flatMap dict₁ = expandRef dict₁ ts := rfl
    rw [this, ih]

/-- Auxiliary lemma: `π₁`-iterates of a subtype element advance `π` by the sum of
level-1 first-return times, and concatenating the reversed level-1 return words recovers
the reversed ground-level symbol sequence. -/
private theorem iterate_firstReturn_advance {β α : Type*} [Fintype β]
    (π : Equiv.Perm β) (S : Set β) [DecidablePred (· ∈ S)]
    (L : β → α) (k : ℕ) :
    ∀ (x : S),
      let r := (firstReturn π S)^[k] x
      ∃ (total : ℕ),
        total = ((List.ofFn fun j : Fin k =>
          firstReturnTime π S ((firstReturn π S)^[j.val] x).val
            ((firstReturn π S)^[j.val] x).2).sum) ∧
        π^[total] x.val = r.val ∧
        (List.ofFn fun j : Fin k =>
          returnWord π L S ((firstReturn π S)^[j.val] x).val
            ((firstReturn π S)^[j.val] x).2).reverse.flatten =
          (List.ofFn fun u : Fin total => L (π^[u.val] x.val)).reverse := by
  induction k with
  | zero =>
    intro x
    exact ⟨0, by simp, rfl, by simp⟩
  | succ k ih =>
    intro x
    let y := firstReturn π S x
    set t₀ := firstReturnTime π S x.val x.2
    have hy_val : y.val = π^[t₀] x.val := rfl
    obtain ⟨tot', htot'_eq, hpi', hwd'⟩ := ih y
    refine ⟨t₀ + tot', ?_, ?_, ?_⟩
    · rw [List.ofFn_succ, List.sum_cons, htot'_eq]
      have h0 : firstReturnTime π S ((firstReturn π S)^[(0 : Fin (k + 1)).val] x).val
          ((firstReturn π S)^[(0 : Fin (k + 1)).val] x).2 = t₀ := rfl
      rw [h0]
      simp [y, Function.iterate_succ_apply]
    · rw [Nat.add_comm, Function.iterate_add_apply, ← hy_val, hpi',
        Function.iterate_succ_apply]
    · rw [List.ofFn_succ, List.reverse_cons, List.flatten_append, List.flatten_singleton]
      have hhead :
          (List.ofFn fun j : Fin k =>
            returnWord π L S ((firstReturn π S)^[j.val + 1] x).val
              ((firstReturn π S)^[j.val + 1] x).2).reverse.flatten =
          (List.ofFn fun j : Fin k =>
            returnWord π L S ((firstReturn π S)^[j.val] y).val
              ((firstReturn π S)^[j.val] y).2).reverse.flatten := by
        simp [y, Function.iterate_succ_apply]
      rw [show (fun i : Fin k =>
            returnWord π L S ((firstReturn π S)^[(Fin.succ i).val] x).val
              ((firstReturn π S)^[(Fin.succ i).val] x).2) =
          (fun j : Fin k =>
            returnWord π L S ((firstReturn π S)^[j.val + 1] x).val
              ((firstReturn π S)^[j.val + 1] x).2) from rfl]
      rw [hhead, hwd']
      simp only [returnWord, Fin.val_zero, Function.iterate_zero, id_eq]
      rw [← List.reverse_append]
      congr 1
      apply List.ext_getElem
      · simp [t₀]
      · intro u hu _
        rw [List.getElem_append]
        split_ifs with hlt
        · simp only [List.getElem_ofFn]
        · simp only [List.getElem_ofFn, List.length_ofFn] at hlt ⊢
          rw [hy_val, ← Function.iterate_add_apply]
          congr 2
          omega

private theorem reverse_flatMap_eq {α β : Type*} (l : List α) (f : α → List β) :
    l.reverse.flatMap f = (l.map f).reverse.flatten := by
  induction l with
  | nil => simp
  | cons a as ih => simp [List.reverse_cons, List.flatMap_append, ih]

/-- Transitivity of first-return times and return words through a reference dictionary:
for any `T ⊆ S ⊆ β` and any `tok₁ : S → ι₁` with `dict₁ (tok₁ y) = returnWord π L S y.val y.2`,
the level-2 return word in `T` is the exact `expandRef dict₁` of the level-2 reference word
over `S`. -/
theorem nested_returnWord_exact {β α ι₁ : Type*} [Fintype β]
    (π : Equiv.Perm β) (L : β → α)
    {S T : Set β} [DecidablePred (· ∈ S)] [DecidablePred (· ∈ T)]
    (hTS : T ⊆ S)
    (tok₁ : S → ι₁) (dict₁ : ι₁ → List α)
    (hdict : ∀ y : S, dict₁ (tok₁ y) = returnWord π L S y.val y.2)
    {x : β} (hx : x ∈ T) :
    let π₁ := firstReturn π S
    let T' : Set S := {y | y.val ∈ T}
    let x' : S := ⟨x, hTS hx⟩
    let k := firstReturnTime π₁ T' x' hx
    firstReturnTime π T x hx =
      ((List.ofFn fun j : Fin k =>
        firstReturnTime π S (π₁^[j.val] x').val (π₁^[j.val] x').2).sum) ∧
    (firstReturn π T ⟨x, hx⟩).val = (firstReturn π₁ T' ⟨x', hx⟩).val.val ∧
    returnWord π L T x hx = expandRef dict₁ (returnWord π₁ tok₁ T' x' hx) := by
  intro π₁ T' x' k
  have hk_pos : 0 < k := firstReturnTime_pos π₁ T' x' hx
  obtain ⟨total, htot_eq, hpi_tot, hwd_tot⟩ := iterate_firstReturn_advance π S L k x'
  have htot_pos : 0 < total := by
    rw [htot_eq]
    obtain ⟨k', hk'⟩ : ∃ k', k = k' + 1 := ⟨k - 1, by omega⟩
    rw [hk', List.ofFn_succ, List.sum_cons]
    simp only [Fin.val_zero, Function.iterate_zero, id_eq]
    have h0 := firstReturnTime_pos π S x'.val x'.2
    omega
  have hmem_tot : π^[total] x ∈ T := by
    rw [show x = x'.val from rfl, hpi_tot]
    exact iterate_firstReturnTime_mem π₁ T' x' hx
  have hmin_tot : ∀ u, 0 < u → u < total → π^[u] x ∉ T := by
    intro u hu0 hult hmem_u
    have hstep_mem : ∀ m ≤ k, ∃ tm : ℕ,
        tm = ((List.ofFn fun j : Fin m =>
          firstReturnTime π S (π₁^[j.val] x').val (π₁^[j.val] x').2).sum) ∧
        π^[tm] x = (π₁^[m] x').val := by
      intro m _
      obtain ⟨tm, htm, hpm, _⟩ := iterate_firstReturn_advance π S L m x'
      exact ⟨tm, htm, hpm⟩
    have hno_hit : ∀ m, m < k → ∀ v,
        v < ((List.ofFn fun j : Fin (m + 1) =>
          firstReturnTime π S (π₁^[j.val] x').val (π₁^[j.val] x').2).sum) →
        0 < v → π^[v] x ∉ T := by
      intro m
      induction m with
      | zero =>
        intro _ v hvlt hv0 hmemv
        simp only [List.ofFn_succ, List.ofFn_zero, List.sum_cons, List.sum_nil, Nat.add_zero,
          Fin.val_zero, Function.iterate_zero, id_eq] at hvlt
        exact iterate_notMem_of_lt_firstReturnTime π S x'.2 hv0 hvlt (hTS hmemv)
      | succ m ihm =>
        intro hm1 v hvlt hv0 hmemv
        set tm := (List.ofFn fun j : Fin (m + 1) =>
          firstReturnTime π S (π₁^[j.val] x').val (π₁^[j.val] x').2).sum
        have htm_split :
            (List.ofFn fun j : Fin (m + 2) =>
              firstReturnTime π S (π₁^[j.val] x').val (π₁^[j.val] x').2).sum =
            tm + firstReturnTime π S (π₁^[m + 1] x').val (π₁^[m + 1] x').2 := by
          rw [List.ofFn_succ_last, List.sum_append, List.sum_singleton]
          rfl
        by_cases hlt_tm : v < tm
        · exact ihm (Nat.lt_of_succ_lt hm1) v hlt_tm hv0 hmemv
        · by_cases heq_tm : v = tm
          · subst heq_tm
            obtain ⟨tm', htm', hpm'⟩ := hstep_mem (m + 1) (Nat.le_of_lt hm1)
            have : (π₁^[m + 1] x').val ∈ T := by
              rw [← hpm', htm']; exact hmemv
            exact iterate_notMem_of_lt_firstReturnTime π₁ T' hx (Nat.succ_pos m) hm1 this
          · have hgt_tm : tm < v := by omega
            have hlt_rem : v - tm < firstReturnTime π S (π₁^[m + 1] x').val (π₁^[m + 1] x').2 := by
              rw [htm_split] at hvlt; omega
            obtain ⟨tm', htm', hpm'⟩ := hstep_mem (m + 1) (Nat.le_of_lt hm1)
            have hshift : π^[v - tm] (π₁^[m + 1] x').val = π^[v] x := by
              rw [← hpm', htm', ← Function.iterate_add_apply, Nat.sub_add_cancel hgt_tm.le]
            exact iterate_notMem_of_lt_firstReturnTime π S (π₁^[m + 1] x').2
              (Nat.sub_pos_of_lt hgt_tm) hlt_rem (hshift.symm ▸ hTS hmemv)
    obtain ⟨k', hk'⟩ : ∃ k', k = k' + 1 := ⟨k - 1, by omega⟩
    exact hno_hit k' (by omega) u (by rw [← hk', ← htot_eq]; exact hult) hu0 hmem_u
  have htime : firstReturnTime π T x hx = total :=
    firstReturnTime_eq_of_spec π T hx htot_pos hmem_tot hmin_tot
  refine ⟨htime.trans htot_eq, ?_, ?_⟩
  · change π^[firstReturnTime π T x hx] x = (π₁^[k] x').val
    rw [htime, show x = x'.val from rfl, hpi_tot]
  · simp only [returnWord, expandRef]
    rw [reverse_flatMap_eq, List.map_ofFn]
    have hfun : (fun j : Fin k => dict₁ (tok₁ (π₁^[j.val] x'))) =
        (fun j : Fin k => returnWord π L S (π₁^[j.val] x').val (π₁^[j.val] x').2) := by
      funext j; exact hdict (π₁^[j.val] x')
    change (List.ofFn fun u : Fin (firstReturnTime π T x hx) => L (π^[u.val] x)).reverse =
      (List.ofFn fun j : Fin k => dict₁ (tok₁ (π₁^[j.val] x'))).reverse.flatten
    rw [hfun, hwd_tot]
    congr 1
    apply List.ext_getElem
    · simp [htime]
    · intro u hu _
      simp [x']

/-- On any finite type `β`, if `φ : Equiv.Perm β` acts as a single cycle (`∀ u v, ∃ k, φ^[k] u = v`)
and `T : Set β` is non-empty, then the sum of `firstReturnTime φ T` over `T` equals `Fintype.card β`. -/
theorem sum_firstReturnTime_eq_card_of_singleCycle {β : Type*} [Fintype β]
    (φ : Equiv.Perm β) (T : Set β) [DecidablePred (· ∈ T)] [Fintype T]
    (hne : ∃ x : β, x ∈ T)
    (hcyc : ∀ u v : β, ∃ k : ℕ, φ^[k] u = v) :
    (∑ x : T, firstReturnTime φ T x.val x.2) = Fintype.card β := by
  let S := Σ x : T, Fin (firstReturnTime φ T x.val x.2)
  let f : S → β := fun ⟨x, j⟩ => φ^[j.val] x.val
  have hcardS : Fintype.card S = ∑ x : T, firstReturnTime φ T x.val x.2 := by
    simp [S, Fintype.card_sigma]
  rw [← hcardS]
  have hbij : Function.Bijective f := by
    constructor
    · rintro ⟨x₁, j₁⟩ ⟨x₂, j₂⟩ heq
      dsimp only [f] at heq
      wlog hle : j₁.val ≤ j₂.val generalizing x₁ j₁ x₂ j₂
      · exact (this x₂ j₂ x₁ j₁ heq.symm (by omega)).symm
      by_cases hjeq : j₁.val = j₂.val
      · have heq' : φ^[j₁.val] x₁.val = φ^[j₁.val] x₂.val := by rw [heq, hjeq]
        have hx : x₁.val = x₂.val := (φ.injective.iterate j₁.val) heq'
        have hxe : x₁ = x₂ := Subtype.ext hx
        subst hxe
        have hj : j₁ = j₂ := Fin.ext hjeq
        subst hj
        rfl
      · have hpos : 0 < j₂.val - j₁.val := by omega
        have hlt : j₂.val - j₁.val < firstReturnTime φ T x₂.val x₂.2 := by omega
        have hmem : φ^[j₂.val - j₁.val] x₂.val = x₁.val := by
          apply (φ.injective.iterate j₁.val)
          rw [← Function.iterate_add_apply, Nat.add_sub_of_le hle, heq]
        exact absurd (show φ^[j₂.val - j₁.val] x₂.val ∈ T by rw [hmem]; exact x₁.2)
          (iterate_notMem_of_lt_firstReturnTime φ T x₂.2 hpos hlt)
    · intro v
      obtain ⟨x₀, hx₀⟩ := hne
      have hhit : ∃ r : ℕ, φ.symm^[r] v ∈ T := by
        obtain ⟨k, hk⟩ := hcyc x₀ v
        exact ⟨k, by rw [← hk, perm_symm_iterate_iterate]; exact hx₀⟩
      let r := Nat.find hhit
      have hr_mem : φ.symm^[r] v ∈ T := Nat.find_spec hhit
      let x : T := ⟨φ.symm^[r] v, hr_mem⟩
      have hr_lt : r < firstReturnTime φ T x.val x.2 := by
        by_contra hge
        have hle : firstReturnTime φ T x.val x.2 ≤ r := not_lt.mp hge
        set t := firstReturnTime φ T x.val x.2
        have ht_pos : 0 < t := firstReturnTime_pos φ T x.val x.2
        have ht_mem : φ^[t] x.val ∈ T := iterate_firstReturnTime_mem φ T x.val x.2
        have ht_eq : φ^[t] x.val = φ.symm^[r - t] v := by
          simpa [x] using symm_iterate_iterate_eq φ.symm hle v
        exact Nat.find_min hhit (by omega : r - t < r) (ht_eq ▸ ht_mem)
      refine ⟨⟨x, ⟨r, hr_lt⟩⟩, ?_⟩
      change φ^[r] (φ.symm^[r] v) = v
      exact perm_iterate_symm_iterate φ r v
  exact Fintype.card_of_bijective hbij

/-- **Reference-chasing conservation law for nested first-return induction:**
for any single-cycle level-1 permutation `π₁` on `B₁` (of size `m₁ = |B₁|`) and any non-empty
level-2 subset `B₂ ⊆ B₁` with any token labelling `tok₁ : B₁ → ι₁`, the sum of reference-word
lengths over all `x ∈ B₂` equals `|B₁|` identically.

Economic consequence: nested referenced induction can eliminate `|B₁| - |B₂|` random hops on
`links`, but **cannot** reduce the total number of level-1 token references dereferenced
(`∑ |r₂(x)| = |B₁|`) or the number of `dict₁` lookups during emission. -/
theorem nestedRef_chases_eq_m1 {β ι₁ : Type*} [Fintype β]
    (π₁ : Equiv.Perm β) (T : Set β) [DecidablePred (· ∈ T)] [Fintype T]
    (tok₁ : β → ι₁)
    (hne : ∃ x : β, x ∈ T)
    (hcyc : ∀ u v : β, ∃ k : ℕ, π₁^[k] u = v) :
    (∑ x : T, (returnWord π₁ tok₁ T x.val x.2).length) = Fintype.card β := by
  have hlen : ∀ x : T, (returnWord π₁ tok₁ T x.val x.2).length = firstReturnTime π₁ T x.val x.2 :=
    fun x => returnWord_length π₁ tok₁ T x.val x.2
  simp_rw [hlen]
  exact sum_firstReturnTime_eq_card_of_singleCycle π₁ T hne hcyc

/-- Expanding a `WordIET ι₁ ι₂` (whose piece words are `RefWord ι₁`) through `dict₁` yields
a byte-level `WordIET α ι₂` with the same `top`, `bot`, and `width`. -/
def expandIET {α ι₁ ι₂ : Type*} (dict₁ : ι₁ → List α) (S : WordIET ι₁ ι₂) : WordIET α ι₂ :=
  { top := S.top
    bot := S.bot
    width := S.width
    word := fun i => expandRef dict₁ (S.word i) }

/-- Expanding a `WordIET` over token alphabet `ι₁` commutes identically with `wordAt`. -/
theorem refWordIET_wordAt_expand {α ι₁ ι₂ : Type*} [DecidableEq ι₂]
    (dict₁ : ι₁ → List α) (S : WordIET ι₁ ι₂) (k : ℕ) :
    expandRef dict₁ (S.wordAt k) = (expandIET dict₁ S).wordAt k := by
  unfold WordIET.wordAt expandIET
  cases locate S.width S.top k with
  | none => rfl
  | some q => rfl

/-- Applying `WordIET.step` directly on token references commutes identically with `expandIET`:
level-2 elimination never needs to expand level-1 bytes while composing words. -/
theorem refWordIET_step_expand {α ι₁ ι₂ : Type*} [DecidableEq ι₂]
    (dict₁ : ι₁ → List α) (S : WordIET ι₁ ι₂) :
    expandIET dict₁ S.step = (expandIET dict₁ S).step := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => rfl
  | cons a as =>
    cases bot with
    | nil => rfl
    | cons b bs =>
      unfold WordIET.step expandIET
      dsimp only []
      set x := (a :: as).getLast (by simp)
      set y := (b :: bs).getLast (by simp)
      by_cases hxy : x = y
      · simp [hxy]
      · simp only [hxy, ↓reduceIte]
        by_cases hlt : width x < width y
        · simp only [hlt, ↓reduceIte]
          congr 1; funext i
          by_cases hi : i = x
          · simp [hi, expandRef_append]
          · simp [hi]
        · simp only [hlt, ↓reduceIte]
          by_cases hgt : width y < width x
          · simp only [hgt, ↓reduceIte]
            congr 1; funext i
            by_cases hi : i = y
            · simp [hi, expandRef_append]
            · simp [hi]
          · simp only [hgt, ↓reduceIte]
            congr 1; funext i
            by_cases hi : i = x
            · simp [hi, expandRef_append]
            · simp [hi]

/-- Corollary: `wordAt` after one reference-level elimination step equals `wordAt` after one
byte-level elimination step. -/
theorem refWordIET_step_wordAt_expand {α ι₁ ι₂ : Type*} [DecidableEq ι₂]
    (dict₁ : ι₁ → List α) (S : WordIET ι₁ ι₂) (k : ℕ) :
    expandRef dict₁ (S.step.wordAt k) = (expandIET dict₁ S).step.wordAt k := by
  rw [refWordIET_wordAt_expand, refWordIET_step_expand]

end LeanBwt
