/-!
# Mathematical and Algorithmic Foundations of Separator-Parse Inverse BWT (SPI)

Standalone, Mathlib-free Lean 4.37.1 formalization of:
1. Finite permutations, first-return maps `π_X`, and forward-order return words
   (mirroring `research/lean-bwt/LeanBwt/FirstReturn.lean`).
2. Exact tour equivalence: walking `Ψ_X = π_X⁻¹` and concatenating `returnWord`
   reproduces the full `Ψ`-walk byte for byte for arbitrary bytes, non-JSON blocks,
   absent separators (`V = 1`), all-separator blocks (`V = n`), and `p_extra ∈ {false, true}`.
3. Single-cycle reachability law (`spi_covers_all_of_single_cycle`) and exact
   counterexamples showing both `sumTau = n` alone and `Ψ_X` single-cycle alone
   are insufficient to certify a single cycle of length `n`.
4. Prefix-freeness of separator-terminated return words (`sep_returnWords_prefix_free`),
   `LF` order preservation (`lfCount_strict_mono_same_byte`, `lfCount_step_eq_add_one`,
   `returnWord_lf_mono`), and executable counterexamples for `p_extra` and for
   multi-separator intervening `X`-rows (`Q'` splits).
5. Exact interval-partition refinement lower bounds:
   - `refines_card_ge`: `|C| ≥ |P|` whenever `C` refines `P`
   - `common_refinement_card_eq`: `|P ⊓ Q| + shared(P, Q) + 1 = |P| + |Q|`
   - `bwd_cells_ge_max`: `E_bwd ≥ max(r, N_frag)`
   - `mixed_cover_width_lb`: `n ≤ |C| · max_width` for any mixed `P_L ∪ P_F` cover
   - `run_byte_mutation_distinct`: mutating any byte/run changes `L` (`Ω(r)` read bound)
6. Executable reference semantics (`spiDecodeRef`, `fullPsiDecodeRef`) with proper-divisor
   cycle detection and explicit malformed-input refusal (`empty_input`, `bad_primary`,
   `multi_cycle`, `psi_cover_mismatch`).
-/

set_option autoImplicit false

namespace SpiFoundations

/-! ## Section 1: Finite Permutations and First-Return Maps -/

/-- Iterate a function `k` times. -/
def iter {α : Type} (f : α → α) : Nat → α → α
  | 0, x => x
  | k + 1, x => f (iter f k x)

theorem iter_zero {α : Type} (f : α → α) (x : α) : iter f 0 x = x := rfl

theorem iter_succ {α : Type} (f : α → α) (k : Nat) (x : α) :
    iter f (k + 1) x = f (iter f k x) := rfl

theorem iter_succ_right {α : Type} (f : α → α) (k : Nat) (x : α) :
    iter f (k + 1) x = iter f k (f x) := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    change f (iter f (k + 1) x) = f (iter f k (f x))
    rw [ih]

theorem iter_add {α : Type} (f : α → α) (a b : Nat) (x : α) :
    iter f (a + b) x = iter f a (iter f b x) := by
  induction a with
  | zero => simp [iter]
  | succ a ih =>
    rw [Nat.succ_add, iter_succ, ih, iter_succ]

/-- A bijection on `Fin n`, stored constructively with its explicit inverse. -/
structure FinPerm (n : Nat) where
  toFun : Fin n → Fin n
  invFun : Fin n → Fin n
  left_inv : ∀ x, invFun (toFun x) = x
  right_inv : ∀ x, toFun (invFun x) = x

namespace FinPerm

def symm {n : Nat} (π : FinPerm n) : FinPerm n where
  toFun := π.invFun
  invFun := π.toFun
  left_inv := π.right_inv
  right_inv := π.left_inv

theorem toFun_injective {n : Nat} (π : FinPerm n) {x y : Fin n}
    (h : π.toFun x = π.toFun y) : x = y := by
  have := congrArg π.invFun h
  simpa [π.left_inv] using this

theorem iter_injective {n : Nat} (π : FinPerm n) (k : Nat) {x y : Fin n}
    (h : iter π.toFun k x = iter π.toFun k y) : x = y := by
  induction k with
  | zero => exact h
  | succ k ih => exact ih (π.toFun_injective h)

theorem inv_iter_cancel {n : Nat} (π : FinPerm n) (k : Nat) (x : Fin n) :
    iter π.invFun k (iter π.toFun k x) = x := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    rw [iter_succ_right π.toFun k x, iter_succ π.invFun k, ih, π.left_inv]

theorem iter_inv_cancel {n : Nat} (π : FinPerm n) (k : Nat) (x : Fin n) :
    iter π.toFun k (iter π.invFun k x) = x :=
  π.symm.inv_iter_cancel k x

theorem inv_iter_sub {n : Nat} (π : FinPerm n) {a b : Nat} (h : b ≤ a) (x : Fin n) :
    iter π.invFun b (iter π.toFun a x) = iter π.toFun (a - b) x := by
  have h1 : iter π.toFun a x = iter π.toFun b (iter π.toFun (a - b) x) := by
    rw [← iter_add, show b + (a - b) = a by omega]
  rw [h1]
  exact π.inv_iter_cancel b (iter π.toFun (a - b) x)

theorem iter_sub_inv {n : Nat} (π : FinPerm n) {a b : Nat} (h : b ≤ a) (x : Fin n) :
    iter π.toFun b (iter π.invFun a x) = iter π.invFun (a - b) x :=
  π.symm.inv_iter_sub h x

end FinPerm

/-- Direct characterization of `List.contains` on `List Nat`. -/
private theorem contains_nat_iff (xs : List Nat) (x : Nat) :
    xs.contains x = true ↔ x ∈ xs :=
  List.contains_iff_mem

/-- Helper for finite pigeonhole on `List Nat`. -/
private def hasDup : List Nat → Bool
  | [] => false
  | x :: xs => xs.contains x || hasDup xs

private theorem nodup_of_hasDup_false : ∀ {l : List Nat}, hasDup l = false → l.Nodup
  | [], _ => List.nodup_nil
  | x :: xs, h => by
    simp only [hasDup, Bool.or_eq_false_iff] at h
    refine List.nodup_cons.mpr ⟨?_, nodup_of_hasDup_false h.2⟩
    intro hmem
    have hcont : xs.contains x = true := (contains_nat_iff xs x).mpr hmem
    rw [hcont] at h
    exact Bool.noConfusion h.1

private theorem hasDup_of_not_nodup {l : List Nat} (h : ¬ l.Nodup) : hasDup l = true := by
  cases hd : hasDup l with
  | true => rfl
  | false => exact absurd (nodup_of_hasDup_false hd) h

private theorem nodup_map_of_injOn {α β : Type} {f : α → β} :
    ∀ {l : List α}, l.Nodup → (∀ a ∈ l, ∀ b ∈ l, f a = f b → a = b) → (l.map f).Nodup
  | [], _, _ => List.nodup_nil
  | x :: xs, hnd, hinj => by
    have ⟨hx_not, hxs_nd⟩ := List.nodup_cons.mp hnd
    refine List.nodup_cons.mpr ⟨?_, ?_⟩
    · intro hmem
      obtain ⟨y, hy, hfy⟩ := List.mem_map.mp hmem
      have hyx : y = x := hinj y (List.mem_cons_of_mem x hy) x (by simp) hfy
      exact hx_not (hyx ▸ hy)
    · exact nodup_map_of_injOn hxs_nd (fun a ha b hb h =>
        hinj a (List.mem_cons_of_mem x ha) b (List.mem_cons_of_mem x hb) h)

private theorem list_len_le_of_lt_bound : ∀ {l : List Nat} {n : Nat},
    l.Nodup → (∀ x ∈ l, x < n) → l.length ≤ n
  | [], _, _, _ => Nat.zero_le _
  | x :: xs, n, hnd, hb => by
    match n with
    | 0 =>
      have := hb x (by simp)
      omega
    | n + 1 =>
      have ⟨hx_not, hxs_nd⟩ := List.nodup_cons.mp hnd
      have hx_lt : x < n + 1 := hb x (by simp)
      let remap : Nat → Nat := fun y => if y = n then x else y
      have hsub_lt : ∀ y ∈ xs.map remap, y < n := by
        intro y hy
        obtain ⟨z, hz, rfl⟩ := List.mem_map.mp hy
        have hz_lt : z < n + 1 := hb z (List.mem_cons_of_mem x hz)
        have hzx : z ≠ x := fun h => hx_not (h ▸ hz)
        dsimp only [remap]
        by_cases hzn : z = n
        · simp only [hzn, ↓reduceIte]
          have hxn : x ≠ n := fun h => hzx (hzn.trans h.symm)
          omega
        · simp only [hzn, ↓reduceIte]; omega
      have hsub_nd : (xs.map remap).Nodup := by
        refine nodup_map_of_injOn hxs_nd ?_
        intro a ha b hb_mem heq
        have hax : a ≠ x := fun h => hx_not (h ▸ ha)
        have hbx : b ≠ x := fun h => hx_not (h ▸ hb_mem)
        dsimp only [remap] at heq
        by_cases han : a = n <;> by_cases hbn : b = n
        · exact han.trans hbn.symm
        · simp only [han, hbn, ↓reduceIte] at heq; exact absurd heq.symm hbx
        · simp only [han, hbn, ↓reduceIte] at heq; exact absurd heq hax
        · simp only [han, hbn, ↓reduceIte] at heq; exact heq
      have hlen : (xs.map remap).length ≤ n := list_len_le_of_lt_bound hsub_nd hsub_lt
      simp only [List.length_map] at hlen
      simp only [List.length_cons]
      omega

private theorem exists_dup_lt_bound {n : Nat} (f : Nat → Nat)
    (hb : ∀ i, i < n + 1 → f i < n) :
    ∃ i j, i < j ∧ j < n + 1 ∧ f i = f j := by
  let l := (List.range (n + 1)).map f
  have hlen : l.length = n + 1 := by simp [l]
  have hnot_nd : ¬ l.Nodup := by
    intro hnd
    have hle := list_len_le_of_lt_bound hnd (by
      intro y hy
      obtain ⟨i, hi, rfl⟩ := List.mem_map.mp hy
      exact hb i (List.mem_range.mp hi))
    omega
  have extract : ∀ {xs : List Nat}, hasDup xs = true →
      ∃ a b, a < b ∧ b < xs.length ∧ xs[a]? = xs[b]? := by
    intro xs
    induction xs with
    | nil => intro h; simp [hasDup] at h
    | cons x rest ih =>
      intro h
      simp only [hasDup, Bool.or_eq_true] at h
      cases h with
      | inl hcont =>
        have hmem : x ∈ rest := (contains_nat_iff rest x).mp hcont
        obtain ⟨k, hk, hget⟩ := List.mem_iff_getElem.mp hmem
        refine ⟨0, k + 1, by omega, by simp; omega, ?_⟩
        rw [List.getElem?_cons_zero, List.getElem?_cons_succ, List.getElem?_eq_getElem hk, hget]
      | inr hrest =>
        obtain ⟨a, b, hab, hblt, heq⟩ := ih hrest
        refine ⟨a + 1, b + 1, by omega, by simp; omega, ?_⟩
        simpa using heq
  obtain ⟨i, j, hij, hjlt, hget⟩ := extract (hasDup_of_not_nodup hnot_nd)
  have hjlt' : j < n + 1 := by simpa [hlen] using hjlt
  have hilt' : i < n + 1 := by omega
  have hfi : l[i]? = some (f i) := by
    simp [l, List.getElem?_map, List.getElem?_range hilt']
  have hfj : l[j]? = some (f j) := by
    simp [l, List.getElem?_map, List.getElem?_range hjlt']
  rw [hfi, hfj] at hget
  exact ⟨i, j, hij, hjlt', Option.some.inj hget⟩

/-- Every element `x ∈ X` of a finite permutation returns to `X` within `[1, n]` steps. -/
theorem exists_return_le_n {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : Fin n) (hx : inX x = true) :
    ∃ k, 0 < k ∧ k ≤ n ∧ inX (iter π.toFun k x) = true := by
  have ⟨i, j, hij, hjlt, heq⟩ :=
    exists_dup_lt_bound (n := n) (fun t => (iter π.toFun t x).val) (fun t _ => (iter π.toFun t x).isLt)
  have hfin : iter π.toFun i x = iter π.toFun j x := Fin.ext heq
  have hback : x = iter π.toFun (j - i) x := by
    have := congrArg (iter π.invFun i) hfin
    rw [π.inv_iter_cancel i x, π.inv_iter_sub (Nat.le_of_lt hij) x] at this
    exact this
  refine ⟨j - i, by omega, by omega, ?_⟩
  rw [← hback]
  exact hx

/-- Computable bounded search for the first positive return time to `inX`. -/
def findReturnAux {n : Nat} (f : Fin n → Fin n) (inX : Fin n → Bool)
    (cur : Fin n) (step rem : Nat) : Nat :=
  match rem with
  | 0 => step
  | r + 1 =>
    let nxt := f cur
    if inX nxt then step else findReturnAux f inX nxt (step + 1) r

theorem findReturnAux_spec {n : Nat} (f : Fin n → Fin n) (inX : Fin n → Bool)
    (start : Fin n) (step rem : Nat)
    (hex : ∃ d, d < rem ∧ inX (iter f (d + 1) start) = true) :
    let res := findReturnAux f inX start step rem
    step ≤ res ∧ res < step + rem ∧
    inX (iter f (res - step + 1) start) = true ∧
    ∀ j, j < res - step → inX (iter f (j + 1) start) = false := by
  induction rem generalizing start step with
  | zero =>
    obtain ⟨d, hd, _⟩ := hex
    omega
  | succ r ih =>
    dsimp only [findReturnAux]
    cases h1 : inX (f start) with
    | true =>
      simp only [↓reduceIte]
      refine ⟨Nat.le_refl _, by omega, ?_, ?_⟩
      · simpa [iter] using h1
      · intro j hj; omega
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte]
      have hex' : ∃ d, d < r ∧ inX (iter f (d + 1) (f start)) = true := by
        obtain ⟨d, hd, hmem⟩ := hex
        match d with
        | 0 =>
          simp [iter] at hmem
          rw [h1] at hmem
          exact Bool.noConfusion hmem
        | d' + 1 =>
          refine ⟨d', by omega, ?_⟩
          have : iter f (d' + 1 + 1) start = iter f (d' + 1) (f start) :=
            iter_succ_right f (d' + 1) start
          rw [← this]
          exact hmem
      have ⟨hge, hlt, hmem, hmin⟩ := ih (f start) (step + 1) hex'
      refine ⟨by omega, by omega, ?_, ?_⟩
      · have hsub : findReturnAux f inX (f start) (step + 1) r - step + 1 =
            (findReturnAux f inX (f start) (step + 1) r - (step + 1) + 1) + 1 := by omega
        rw [hsub, iter_succ_right]
        exact hmem
      · intro j hj
        match j with
        | 0 => simpa [iter] using h1
        | j' + 1 =>
          rw [iter_succ_right]
          exact hmin j' (by omega)

/-- Exact computable first-return time `τ_X(x) ≥ 1`. -/
def firstReturnTime {n : Nat} (π : FinPerm n) (inX : Fin n → Bool) (x : Fin n) : Nat :=
  findReturnAux π.toFun inX x 1 n

theorem firstReturnTime_spec {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : Fin n) (hx : inX x = true) :
    let τ := firstReturnTime π inX x
    0 < τ ∧ τ ≤ n ∧
    inX (iter π.toFun τ x) = true ∧
    ∀ j, 0 < j → j < τ → inX (iter π.toFun j x) = false := by
  have ⟨k, hk0, hkle, hkmem⟩ := exists_return_le_n π inX x hx
  have hex : ∃ d, d < n ∧ inX (iter π.toFun (d + 1) x) = true :=
    ⟨k - 1, by omega, by rwa [show k - 1 + 1 = k by omega]⟩
  have ⟨hge, hlt, hmem, hmin⟩ := findReturnAux_spec π.toFun inX x 1 n hex
  change 0 < findReturnAux π.toFun inX x 1 n ∧ findReturnAux π.toFun inX x 1 n ≤ n ∧
    inX (iter π.toFun (findReturnAux π.toFun inX x 1 n) x) = true ∧
    ∀ j, 0 < j → j < findReturnAux π.toFun inX x 1 n → inX (iter π.toFun j x) = false
  refine ⟨by omega, by omega, ?_, ?_⟩
  · have : findReturnAux π.toFun inX x 1 n - 1 + 1 = findReturnAux π.toFun inX x 1 n := by omega
    rwa [this] at hmem
  · intro j hj0 hjlt
    have := hmin (j - 1) (by omega)
    rwa [show j - 1 + 1 = j by omega] at this

theorem firstReturnTime_eq_of_spec {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : Fin n) (hx : inX x = true) (k : Nat)
    (hk0 : 0 < k) (hmem : inX (iter π.toFun k x) = true)
    (hmin : ∀ j, 0 < j → j < k → inX (iter π.toFun j x) = false) :
    firstReturnTime π inX x = k := by
  have ⟨hτ0, _, hτmem, hτmin⟩ := firstReturnTime_spec π inX x hx
  by_cases hlt : firstReturnTime π inX x < k
  · have := hmin _ hτ0 hlt; rw [hτmem] at this; exact Bool.noConfusion this
  · by_cases hgt : k < firstReturnTime π inX x
    · have := hτmin _ hk0 hgt; rw [hmem] at this; exact Bool.noConfusion this
    · omega

theorem firstReturn_inv_comp {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : Fin n) (hx : inX x = true) :
    let τ := firstReturnTime π inX x
    let y := iter π.toFun τ x
    firstReturnTime π.symm inX y = τ ∧ iter π.invFun τ y = x := by
  intro τ y
  have ⟨hτ0, _, hτmem, hτmin⟩ := firstReturnTime_spec π inX x hx
  have hback : iter π.invFun τ y = x := π.inv_iter_cancel τ x
  refine ⟨firstReturnTime_eq_of_spec π.symm inX y hτmem τ hτ0 (hback.symm ▸ hx) ?_, hback⟩
  intro j hj0 hjlt
  have hstep : iter π.symm.toFun j y = iter π.toFun (τ - j) x :=
    π.inv_iter_sub (Nat.le_of_lt hjlt) x
  rw [hstep]
  exact hτmin (τ - j) (by omega) (by omega)

/-- The first-return map `π_X` is a bijection on `X = {x // inX x = true}`. -/
def firstReturnPerm {n : Nat} (π : FinPerm n) (inX : Fin n → Bool) :
    { x : Fin n // inX x = true } → { x : Fin n // inX x = true } :=
  fun x => ⟨iter π.toFun (firstReturnTime π inX x.1) x.1,
    (firstReturnTime_spec π inX x.1 x.2).2.2.1⟩

def firstReturnInv {n : Nat} (π : FinPerm n) (inX : Fin n → Bool) :
    { x : Fin n // inX x = true } → { x : Fin n // inX x = true } :=
  firstReturnPerm π.symm inX

theorem firstReturn_left_inv {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : { x : Fin n // inX x = true }) :
    firstReturnInv π inX (firstReturnPerm π inX x) = x := by
  apply Subtype.ext
  have ⟨ht, hb⟩ := firstReturn_inv_comp π inX x.1 x.2
  change iter π.invFun (firstReturnTime π.symm inX (iter π.toFun (firstReturnTime π inX x.1) x.1))
    (iter π.toFun (firstReturnTime π inX x.1) x.1) = x.1
  rw [ht, hb]

theorem firstReturn_right_inv {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : { x : Fin n // inX x = true }) :
    firstReturnPerm π inX (firstReturnInv π inX x) = x := by
  simpa [firstReturnInv, FinPerm.symm] using firstReturn_left_inv π.symm inX x

/-! ## Section 2: Return Words and Exact Tour Equivalence -/

/-- Forward-order return word carried by `x ∈ X`:
`[L(π^(τ-1)(x)), ..., L(π(x)), L(x)]`, ending with `L(x)` (matching `LeanBwt.FirstReturn`). -/
def returnWord {n : Nat} {α : Type} (π : FinPerm n) (L : Fin n → α)
    (inX : Fin n → Bool) (x : Fin n) : List α :=
  ((List.range (firstReturnTime π inX x)).map fun j => L (iter π.toFun j x)).reverse

theorem returnWord_length {n : Nat} {α : Type} (π : FinPerm n) (L : Fin n → α)
    (inX : Fin n → Bool) (x : Fin n) :
    (returnWord π L inX x).length = firstReturnTime π inX x := by
  simp [returnWord]

theorem returnWord_getElem {n : Nat} {α : Type} (π : FinPerm n) (L : Fin n → α)
    (inX : Fin n → Bool) (x : Fin n) (u : Nat)
    (hu : u < (returnWord π L inX x).length) :
    (returnWord π L inX x)[u] =
      L (iter π.toFun (firstReturnTime π inX x - 1 - u) x) := by
  have hu' : u < firstReturnTime π inX x := by simpa [returnWord] using hu
  simp [returnWord, List.getElem_reverse, List.getElem_map, List.getElem_range]

/-- Forward `Ψ`-walk bytes emitted starting from `x` for `k` steps:
`[L(π⁻¹(x)), L(π⁻²(x)), ..., L(π⁻ᵏ(x))]`. -/
def psiWalkBytes {n : Nat} {α : Type} (π : FinPerm n) (L : Fin n → α)
    (x : Fin n) (k : Nat) : List α :=
  (List.range k).map fun u => L (iter π.invFun (u + 1) x)

theorem psiWalkBytes_add {n : Nat} {α : Type} (π : FinPerm n) (L : Fin n → α)
    (x : Fin n) (a b : Nat) :
    psiWalkBytes π L x (a + b) =
      psiWalkBytes π L x a ++ psiWalkBytes π L (iter π.invFun a x) b := by
  unfold psiWalkBytes
  rw [List.range_add, List.map_append, List.map_map]
  congr 1
  apply List.map_congr_left
  intro u _
  dsimp only [Function.comp_def]
  have hiter : iter π.invFun (a + u + 1) x = iter π.invFun (u + 1) (iter π.invFun a x) := by
    rw [show a + u + 1 = (u + 1) + a by omega, iter_add]
  exact congrArg L hiter

/-- One-step tour equivalence: if `y = π_X(x)` (so `x = Ψ_X(y)`), then `returnWord x`
equals the exact bytes emitted by stepping `Ψ = π⁻¹` forward `τ_X(x)` times from `y`. -/
theorem returnWord_eq_psiWalkBytes {n : Nat} {α : Type} (π : FinPerm n) (L : Fin n → α)
    (inX : Fin n → Bool) (x : Fin n) (_hx : inX x = true) :
    let y := iter π.toFun (firstReturnTime π inX x) x
    returnWord π L inX x = psiWalkBytes π L y (firstReturnTime π inX x) := by
  intro y
  apply List.ext_getElem
  · simp [returnWord, psiWalkBytes]
  · intro u hu _
    have hu' : u < firstReturnTime π inX x := by simpa [returnWord] using hu
    rw [returnWord_getElem]
    simp only [psiWalkBytes, List.getElem_map, List.getElem_range]
    have hidx : firstReturnTime π inX x - 1 - u = firstReturnTime π inX x - (u + 1) := by omega
    rw [hidx]
    exact congrArg L (π.inv_iter_sub (by omega : u + 1 ≤ firstReturnTime π inX x) x).symm

/-- Recursive SPI tour over `s` steps of `Ψ_X = firstReturnInv`, emitting bytes and total length. -/
def spiTourBytes {n : Nat} {α : Type} (π : FinPerm n) (L : Fin n → α)
    (inX : Fin n → Bool) (x : { z : Fin n // inX z = true }) : Nat → List α
  | 0 => []
  | s + 1 =>
    let x' := firstReturnInv π inX x
    returnWord π L inX x'.1 ++ spiTourBytes π L inX x' s

def spiTourLen {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : { z : Fin n // inX z = true }) : Nat → Nat
  | 0 => 0
  | s + 1 =>
    let x' := firstReturnInv π inX x
    firstReturnTime π inX x'.1 + spiTourLen π inX x' s

def spiTourEnd {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : { z : Fin n // inX z = true }) : Nat → { z : Fin n // inX z = true }
  | 0 => x
  | s + 1 => spiTourEnd π inX (firstReturnInv π inX x) s

/-- **Main Exactness Theorem (`spi_tour_eq_psi_walk`):**
For ANY finite permutation `π`, arbitrary label function `L` (any byte alphabet,
non-JSON, absent/all separators, `p_extra ∈ {false, true}`), any predicate `inX`,
and any starting row `x ∈ X`, concatenating `returnWord` along `s` steps of `Ψ_X`
reproduces the full `Ψ`-walk byte-for-byte with zero exceptions. -/
theorem spi_tour_eq_psi_walk {n : Nat} {α : Type} (π : FinPerm n) (L : Fin n → α)
    (inX : Fin n → Bool) (x : { z : Fin n // inX z = true }) (s : Nat) :
    spiTourBytes π L inX x s = psiWalkBytes π L x.1 (spiTourLen π inX x s) ∧
    (spiTourEnd π inX x s).1 = iter π.invFun (spiTourLen π inX x s) x.1 := by
  induction s generalizing x with
  | zero =>
    simp [spiTourBytes, spiTourLen, spiTourEnd, psiWalkBytes, iter]
  | succ s ih =>
    let x' := firstReturnInv π inX x
    have hcomp := firstReturn_inv_comp π.symm inX x.1 x.2
    have hx'_eq : x'.1 = iter π.invFun (firstReturnTime π.symm inX x.1) x.1 := rfl
    have hτ_eq : firstReturnTime π inX x'.1 = firstReturnTime π.symm inX x.1 := hcomp.1
    have hy_eq : iter π.toFun (firstReturnTime π inX x'.1) x'.1 = x.1 := by
      rw [hτ_eq, hx'_eq]; exact π.iter_inv_cancel _ x.1
    have hw : returnWord π L inX x'.1 = psiWalkBytes π L x.1 (firstReturnTime π inX x'.1) := by
      have h := returnWord_eq_psiWalkBytes π L inX x'.1 x'.2
      simpa [hy_eq] using h
    have hx'_iter : x'.1 = iter π.invFun (firstReturnTime π inX x'.1) x.1 := by
      rw [hτ_eq]; exact hx'_eq
    obtain ⟨ihb, ihe⟩ := ih x'
    refine ⟨?_, ?_⟩
    · change returnWord π L inX x'.1 ++ spiTourBytes π L inX x' s =
        psiWalkBytes π L x.1 (firstReturnTime π inX x'.1 + spiTourLen π inX x' s)
      rw [psiWalkBytes_add, hw, ← hx'_iter, ihb]
    · change (spiTourEnd π inX x' s).1 =
        iter π.invFun (firstReturnTime π inX x'.1 + spiTourLen π inX x' s) x.1
      rw [ihe, hx'_iter, ← iter_add π.invFun, Nat.add_comm]
      congr 1
      rw [← hx'_iter]

private theorem spiTourEnd_succ_right {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x : { z : Fin n // inX z = true }) (s : Nat) :
    spiTourEnd π inX x (s + 1) = firstReturnInv π inX (spiTourEnd π inX x s) := by
  induction s generalizing x with
  | zero => rfl
  | succ s ih =>
    change spiTourEnd π inX (firstReturnInv π inX x) (s + 1) =
      firstReturnInv π inX (spiTourEnd π inX (firstReturnInv π inX x) s)
    exact ih (firstReturnInv π inX x)

/-- **Single-cycle reachability law:** if `x₀ ∈ X` reaches every element of `Fin n`
under `π⁻¹`, then `Ψ_X` from `x₀` visits every element of `X`. -/
theorem spi_covers_all_of_single_cycle {n : Nat} (π : FinPerm n) (inX : Fin n → Bool)
    (x₀ : { z : Fin n // inX z = true })
    (hreach : ∀ y : Fin n, ∃ k, k < n ∧ iter π.invFun k x₀.1 = y) :
    ∀ x : { z : Fin n // inX z = true }, ∃ s, spiTourEnd π inX x₀ s = x := by
  have aux : ∀ k : Nat, ∀ x : { z : Fin n // inX z = true },
      iter π.invFun k x₀.1 = x.1 → ∃ s, spiTourEnd π inX x₀ s = x := by
    intro k
    induction k using Nat.strongRecOn with
    | ind k ih =>
      intro x hk
      cases k with
      | zero =>
        exact ⟨0, Subtype.ext (by simpa [spiTourEnd, iter] using hk)⟩
      | succ k' =>
        have hx_mem : inX x.1 = true := x.2
        have ⟨hτ0, _, hτmem, hτmin⟩ := firstReturnTime_spec π inX x.1 hx_mem
        let τ := firstReturnTime π inX x.1
        by_cases hτle : τ ≤ k' + 1
        · let prev : { z : Fin n // inX z = true } :=
            ⟨iter π.invFun (k' + 1 - τ) x₀.1, by
              have heq : iter π.invFun (k' + 1 - τ) x₀.1 = iter π.toFun τ x.1 := by
                rw [← hk, π.iter_sub_inv hτle x₀.1]
              rw [heq]; exact hτmem⟩
          have ⟨s, hs⟩ := ih (k' + 1 - τ) (by omega) prev rfl
          refine ⟨s + 1, ?_⟩
          rw [spiTourEnd_succ_right, hs]
          apply Subtype.ext
          have hprev_eq : prev.1 = iter π.toFun τ x.1 := by
            rw [← hk]; exact (π.iter_sub_inv hτle x₀.1).symm
          have ⟨ht, hb⟩ := firstReturn_inv_comp π inX x.1 hx_mem
          change iter π.invFun (firstReturnTime π.symm inX prev.1) prev.1 = x.1
          rw [hprev_eq, ht, hb]
        · exfalso
          have hstep : iter π.toFun (k' + 1) x.1 = x₀.1 := by
            rw [← hk, π.iter_inv_cancel (k' + 1) x₀.1]
          have := hτmin (k' + 1) (by omega) (by omega)
          rw [hstep, x₀.2] at this
          exact Bool.noConfusion this
  intro x
  obtain ⟨k, _, hk⟩ := hreach x.1
  exact aux k x hk

/-! ## Section 3: Prefix-Freeness, Separator Semantics, and LF Order Preservation -/

/-- For any `x ∈ X` with `isSep (L x) = true`, every strictly earlier byte of `returnWord x`
is a non-separator, and the last byte IS a separator. -/
theorem returnWord_sep_structure {n : Nat} (π : FinPerm n) (L : Fin n → UInt8)
    (isSep : UInt8 → Bool) (p : Fin n)
    (x : Fin n) (hsep : isSep (L x) = true) :
    let inX : Fin n → Bool := fun z => decide (z = p) || isSep (L z)
    let w := returnWord π L inX x
    (∀ u (hu : u + 1 < w.length), isSep (w[u]'(by omega)) = false) ∧
    (∀ hpos : 0 < w.length, isSep (w[w.length - 1]'(by omega)) = true) := by
  intro inX w
  have hx : inX x = true := by simp [inX, hsep]
  have hlen : w.length = firstReturnTime π inX x := returnWord_length π L inX x
  have hτ_min := (firstReturnTime_spec π inX x hx).2.2.2
  refine ⟨?_, ?_⟩
  · intro u hu
    rw [returnWord_getElem]
    have hj0 : 0 < firstReturnTime π inX x - 1 - u := by omega
    have hjlt : firstReturnTime π inX x - 1 - u < firstReturnTime π inX x := by omega
    have hnotX := hτ_min _ hj0 hjlt
    simp only [inX, Bool.or_eq_false_iff] at hnotX
    exact hnotX.2
  · intro hpos
    rw [returnWord_getElem]
    have hidx : firstReturnTime π inX x - 1 - (w.length - 1) = 0 := by omega
    rw [hidx, iter_zero]
    exact hsep

/-- **Prefix-Freeness Theorem:** for `X = {z | isSep (L z)} ∪ {p}`, no two separator-terminated
return words can have one as a strict prefix of the other. -/
theorem sep_returnWords_prefix_free {n : Nat} (π : FinPerm n) (L : Fin n → UInt8)
    (isSep : UInt8 → Bool) (p : Fin n)
    (x y : Fin n) (hx_sep : isSep (L x) = true) (hy_sep : isSep (L y) = true)
    (hpre : List.IsPrefix (returnWord π L (fun z => decide (z = p) || isSep (L z)) x)
                          (returnWord π L (fun z => decide (z = p) || isSep (L z)) y)) :
    returnWord π L (fun z => decide (z = p) || isSep (L z)) x =
    returnWord π L (fun z => decide (z = p) || isSep (L z)) y := by
  let inX : Fin n → Bool := fun z => decide (z = p) || isSep (L z)
  let wx := returnWord π L inX x
  let wy := returnWord π L inX y
  have hx_in : inX x = true := by simp [inX, hx_sep]
  have hx_pos : 0 < wx.length := by
    rw [returnWord_length]; exact (firstReturnTime_spec π inX x hx_in).1
  have hx_last := (returnWord_sep_structure π L isSep p x hx_sep).2 hx_pos
  have hy_early := (returnWord_sep_structure π L isSep p y hy_sep).1
  obtain ⟨rest, hrest⟩ := hpre
  change wx ++ rest = wy at hrest
  have hlen_eq : wx.length + rest.length = wy.length := by
    have := congrArg List.length hrest
    simpa [List.length_append] using this
  by_cases hlt : wx.length < wy.length
  · have hget_opt : (wx ++ rest)[wx.length - 1]? = wy[wx.length - 1]? :=
      congrArg (fun l => l[wx.length - 1]?) hrest
    have hidx_x : wx.length - 1 < wx.length := by omega
    have hidx_y : wx.length - 1 < wy.length := by omega
    rw [List.getElem?_append_left hidx_x,
        List.getElem?_eq_getElem hidx_x,
        List.getElem?_eq_getElem hidx_y] at hget_opt
    have heq_elem : wx[wx.length - 1]'hidx_x = wy[wx.length - 1]'hidx_y :=
      Option.some.inj hget_opt
    have hy_step : (wx.length - 1) + 1 < wy.length := by omega
    have hf := hy_early (wx.length - 1) hy_step
    rw [← heq_elem, hx_last] at hf
    exact Bool.noConfusion hf
  · have hrest_nil : rest = [] := List.eq_nil_of_length_eq_zero (by omega)
    rw [hrest_nil, List.append_nil] at hrest
    exact hrest

/-- Pure specification of the LF-mapping count on `L : List UInt8` (stable sort rank). -/
def lfCount (L : List UInt8) (i : Nat) : Nat :=
  let c := L[i]!
  let less := (List.range L.length).countP fun j => decide (L[j]! < c)
  let eqBefore := (List.range i).countP fun j => decide (L[j]! == c)
  less + eqBefore

/-- **LF Order-Preservation within equal-byte rows:** if `L[i] = L[j]` and `i < j`,
then `lfCount L i < lfCount L j`. -/
theorem lfCount_strict_mono_same_byte (L : List UInt8) {i j : Nat}
    (hij : i < j) (hbyte : L[i]! = L[j]!) :
    lfCount L i < lfCount L j := by
  change (List.range L.length).countP (fun k => decide (L[k]! < L[i]!)) +
         (List.range i).countP (fun k => decide (L[k]! == L[i]!)) <
         (List.range L.length).countP (fun k => decide (L[k]! < L[j]!)) +
         (List.range j).countP (fun k => decide (L[k]! == L[j]!))
  rw [hbyte]
  have hmono : ∀ a b, a ≤ b →
      (List.range a).countP (fun k => decide (L[k]! == L[j]!)) ≤
      (List.range b).countP (fun k => decide (L[k]! == L[j]!)) := by
    intro a b hab
    have hsplit : b = a + (b - a) := by omega
    rw [hsplit, List.range_add, List.countP_append]
    omega
  have hstep : (List.range i).countP (fun k => decide (L[k]! == L[j]!)) + 1 =
      (List.range (i + 1)).countP (fun k => decide (L[k]! == L[j]!)) := by
    rw [List.range_succ, List.countP_append]
    simp only [List.countP_cons, List.countP_nil, hbyte, beq_self_eq_true, decide_true,
      ↓reduceIte, Nat.zero_add]
  have hfinal := hmono (i + 1) j hij
  omega

/-- **LF Run-Translation Law:** within an equal-byte run (`L[i] = L[i+1]`),
`LF(i + 1) = LF(i) + 1`. -/
theorem lfCount_step_eq_add_one (L : List UInt8) (i : Nat) (hbyte : L[i]! = L[i + 1]!) :
    lfCount L (i + 1) = lfCount L i + 1 := by
  change (List.range L.length).countP (fun k => decide (L[k]! < L[i + 1]!)) +
         (List.range (i + 1)).countP (fun k => decide (L[k]! == L[i + 1]!)) =
         ((List.range L.length).countP (fun k => decide (L[k]! < L[i]!)) +
          (List.range i).countP (fun k => decide (L[k]! == L[i]!))) + 1
  rw [hbyte, List.range_succ, List.countP_append]
  have hself : decide ((L[i]! == L[i + 1]!) = true) = true := by
    rw [hbyte]; simp
  simp only [List.countP_cons, List.countP_nil, hself, ↓reduceIte, Nat.zero_add]
  omega

/-- **Word-level `LF_X` order preservation:** if `x < y` in `X` share the same
`returnWord` `w` of length `k`, then `LF^k(x) < LF^k(y)` (where `π` is LF-monotone). -/
theorem returnWord_lf_mono {n : Nat} (π : FinPerm n) (L : Fin n → UInt8)
    (hmono : ∀ a b : Fin n, L a = L b → a.val < b.val → (π.toFun a).val < (π.toFun b).val)
    (k : Nat) (x y : Fin n)
    (hxy : x.val < y.val)
    (hbytes : ∀ j, j < k → L (iter π.toFun j x) = L (iter π.toFun j y)) :
    (iter π.toFun k x).val < (iter π.toFun k y).val := by
  induction k with
  | zero => exact hxy
  | succ k ih =>
    have hlt := ih (fun j hj => hbytes j (by omega))
    have heq := hbytes k (by omega)
    exact hmono _ _ heq hlt

/-! ## Section 4: Exact Interval-Partition Refinement Lower Bounds -/

/-- Prefix interior boundaries strictly inside `(0, n)` of a list of segment widths. -/
def interiorBoundsAux (acc : Nat) : List Nat → List Nat
  | [] => []
  | [_] => []
  | w :: ws => (acc + w) :: interiorBoundsAux (acc + w) ws

def interiorBounds (P : List Nat) : List Nat := interiorBoundsAux 0 P

theorem interiorBoundsAux_length (acc : Nat) (P : List Nat) :
    (interiorBoundsAux acc P).length = P.length - 1 := by
  induction P generalizing acc with
  | nil => simp [interiorBoundsAux]
  | cons w ws ih =>
    cases ws with
    | nil => simp [interiorBoundsAux]
    | cons w2 ws2 =>
      simp [interiorBoundsAux, ih]

theorem interiorBounds_length (P : List Nat) :
    (interiorBounds P).length = P.length - 1 :=
  interiorBoundsAux_length 0 P

theorem interiorBoundsAux_strictMono (acc : Nat) : ∀ {P : List Nat},
    (∀ w ∈ P, 0 < w) → List.Pairwise (· < ·) (interiorBoundsAux acc P)
  | [], _ => List.Pairwise.nil
  | [_], _ => List.Pairwise.nil
  | w :: w2 :: ws, hpos => by
    have htail_pos : ∀ v ∈ w2 :: ws, 0 < v := fun v hv => hpos v (List.mem_cons_of_mem w hv)
    have hgt : ∀ b ∈ interiorBoundsAux (acc + w) (w2 :: ws), acc + w < b := by
      have aux : ∀ a (Q : List Nat), (∀ v ∈ Q, 0 < v) →
          ∀ b ∈ interiorBoundsAux a Q, a < b := by
        intro a Q hq
        induction Q generalizing a with
        | nil => intro b hb; simp [interiorBoundsAux] at hb
        | cons u us ihq =>
          cases us with
          | nil => intro b hb; simp [interiorBoundsAux] at hb
          | cons u2 us2 =>
            intro b hb
            simp only [interiorBoundsAux, List.mem_cons] at hb
            have hu : 0 < u := hq u (by simp)
            cases hb with
            | inl h => omega
            | inr hr =>
              have := ihq (a + u) (fun v hv => hq v (List.mem_cons_of_mem u hv)) b hr
              omega
      exact aux (acc + w) (w2 :: ws) htail_pos
    exact List.pairwise_cons.mpr ⟨hgt, interiorBoundsAux_strictMono (acc + w) htail_pos⟩

theorem interiorBounds_nodup {P : List Nat} (hpos : ∀ w ∈ P, 0 < w) :
    (interiorBounds P).Nodup :=
  (interiorBoundsAux_strictMono 0 hpos).imp (fun h => Nat.ne_of_lt h)

private theorem nodup_len_le_of_subset {l₁ l₂ : List Nat}
    (hnd : l₁.Nodup) (hsub : ∀ x ∈ l₁, x ∈ l₂) : l₁.length ≤ l₂.length := by
  induction l₁ generalizing l₂ with
  | nil => simp
  | cons a as ih =>
    have ⟨ha_not, has_nd⟩ := List.nodup_cons.mp hnd
    have ha_in : a ∈ l₂ := hsub a (by simp)
    have hsub' : ∀ x ∈ as, x ∈ l₂.erase a := by
      intro x hx
      have hne : x ≠ a := fun h => ha_not (h ▸ hx)
      exact (List.mem_erase_of_ne hne).mpr (hsub x (List.mem_cons_of_mem a hx))
    have hlen := ih has_nd hsub'
    have herase : (l₂.erase a).length = l₂.length - 1 := List.length_erase_of_mem ha_in
    have hl2_pos : 0 < l₂.length := List.length_pos_of_mem ha_in
    simp only [List.length_cons]
    omega

/-- **Exact Partition-Refinement Lower Bound:** if interval partition `C` refines `P`
(every interior boundary of `P` is an interior boundary of `C`), then `|C| ≥ |P|`. -/
theorem refines_card_ge {P C : List Nat}
    (hP_pos : ∀ w ∈ P, 0 < w) (hP_ne : 0 < P.length) (hC_ne : 0 < C.length)
    (href : ∀ b ∈ interiorBounds P, b ∈ interiorBounds C) :
    P.length ≤ C.length := by
  have hle := nodup_len_le_of_subset (interiorBounds_nodup hP_pos) href
  rw [interiorBounds_length, interiorBounds_length] at hle
  omega

/-- Deduplicated union of two lists of interior boundary positions. -/
def unionBounds (a b : List Nat) : List Nat :=
  a ++ b.filter (fun x => !a.contains x)

theorem unionBounds_nodup {a b : List Nat} (ha : a.Nodup) (hb : b.Nodup) :
    (unionBounds a b).Nodup := by
  unfold unionBounds
  rw [List.nodup_append]
  refine ⟨ha, hb.filter _, ?_⟩
  intro x hxa y hyb hxy
  subst hxy
  have hx := (List.mem_filter.mp hyb).2
  have hc : a.contains x = true := (contains_nat_iff a x).mpr hxa
  rw [hc] at hx
  exact Bool.noConfusion hx

private theorem filter_len_eq_countP (l : List Nat) (p : Nat → Bool) :
    (l.filter p).length = l.countP p := by
  induction l with
  | nil => simp
  | cons x xs ih =>
    rw [List.filter_cons, List.countP_cons]
    cases hp : p x
    · simp only [Bool.false_eq_true, ↓reduceIte, Nat.add_zero]; exact ih
    · simp only [↓reduceIte, List.length_cons, ih]

/-- **Exact Common-Refinement Cardinality Identity:**
`|P ⊓ Q| + shared(P, Q) + 1 = |P| + |Q|`, where `|P ⊓ Q| = |unionBounds| + 1`. -/
theorem common_refinement_card_eq {P Q : List Nat}
    (hP_ne : 0 < P.length) (hQ_ne : 0 < Q.length) :
    let a := interiorBounds P
    let b := interiorBounds Q
    let shared := b.countP (fun x => a.contains x)
    (unionBounds a b).length + 1 + shared + 1 = P.length + Q.length := by
  intro a b shared
  have hpart : ∀ (l : List Nat) (p : Nat → Bool),
      l.countP p + l.countP (fun x => !p x) = l.length := by
    intro l p
    induction l with
    | nil => simp
    | cons x xs ih =>
      rw [List.countP_cons, List.countP_cons, List.length_cons]
      cases p x <;> simp <;> omega
  have hfilt : (b.filter (fun x => !a.contains x)).length =
      b.countP (fun x => !a.contains x) :=
    filter_len_eq_countP b _
  have hlenU : (unionBounds a b).length = a.length + b.countP (fun x => !a.contains x) := by
    simp only [unionBounds, List.length_append, hfilt]
  have hpb := hpart b (fun x => a.contains x)
  have ha : a.length = P.length - 1 := interiorBounds_length P
  have hb : b.length = Q.length - 1 := interiorBounds_length Q
  omega

/-- **Corollary (Event Lower Bound `E_bwd ≥ max(r, N_frag)`):**
Any common refinement `C` of `lRuns` and `fragments` has cardinality `≥ max(|lRuns|, |fragments|)`. -/
theorem bwd_cells_ge_max {lRuns fragments C : List Nat}
    (hL_pos : ∀ w ∈ lRuns, 0 < w) (hL_ne : 0 < lRuns.length)
    (hF_pos : ∀ w ∈ fragments, 0 < w) (hF_ne : 0 < fragments.length)
    (hC_ne : 0 < C.length)
    (hCL : ∀ b ∈ interiorBounds lRuns, b ∈ interiorBounds C)
    (hCF : ∀ b ∈ interiorBounds fragments, b ∈ interiorBounds C) :
    max lRuns.length fragments.length ≤ C.length :=
  Nat.max_le.mpr
    ⟨refines_card_ge hL_pos hL_ne hC_ne hCL,
     refines_card_ge hF_pos hF_ne hC_ne hCF⟩

/-- **Corollary (Mixed `P_L ∪ P_F` Interval-Cover Lower Bound):**
If `n` rows are covered by intervals each of width at most `W`, then `n ≤ |C| · W`. -/
theorem mixed_cover_width_lb (widths : List Nat) (n W : Nat)
    (hcov : n ≤ widths.sum) (hmax : ∀ w ∈ widths, w ≤ W) :
    n ≤ widths.length * W := by
  have hsum : ∀ (ws : List Nat), (∀ w ∈ ws, w ≤ W) → ws.sum ≤ ws.length * W := by
    intro ws
    induction ws with
    | nil => intro _; simp
    | cons w ws ih =>
      intro hm
      simp only [List.sum_cons, List.length_cons]
      have hw : w ≤ W := hm w (by simp)
      have hws : ws.sum ≤ ws.length * W := ih (fun v hv => hm v (List.mem_cons_of_mem w hv))
      have hmul : (ws.length + 1) * W = ws.length * W + W := by
        rw [Nat.add_mul, Nat.one_mul]
      omega
  exact Nat.le_trans hcov (hsum widths hmax)

/-- **Input-Sensitivity Lower Bound (`Ω(r)`):** mutating the byte of ANY position `j`
(in particular, any non-empty run of `L`) strictly changes `L`. -/
theorem run_byte_mutation_distinct (L : List UInt8) (j : Nat) (hj : j < L.length)
    (newByte : UInt8) (hne : newByte ≠ L[j]) :
    L.set j newByte ≠ L := by
  intro heq
  have hget := congrArg (fun xs => xs[j]?) heq
  rw [List.getElem?_set_self hj] at hget
  rw [List.getElem?_eq_getElem hj] at hget
  exact hne (Option.some.inj hget)

/-! ## Section 5: Executable Reference Semantics (Arbitrary Bytes, Malformed Safety) -/

/-- Build the `LF` permutation array from an arbitrary byte column `L` (O(n + 256)). -/
def buildLfArray (L : Array UInt8) : Array Nat := Id.run do
  let n := L.size
  let mut cnt : Array Nat := Array.replicate 256 0
  for i in [0:n] do
    let b := L[i]!.toNat
    cnt := cnt.set! b (cnt[b]! + 1)
  let mut pref : Array Nat := Array.replicate 256 0
  let mut acc := 0
  for b in [0:256] do
    pref := pref.set! b acc
    acc := acc + cnt[b]!
  let mut lf : Array Nat := Array.replicate n 0
  for i in [0:n] do
    let b := L[i]!.toNat
    let pos := pref[b]!
    lf := lf.set! i pos
    pref := pref.set! b (pos + 1)
  return lf

/-- Invert a permutation array `lf` to obtain `ψ = lf⁻¹`. -/
def invertPermArray (lf : Array Nat) : Array Nat := Id.run do
  let n := lf.size
  let mut psi : Array Nat := Array.replicate n 0
  for i in [0:n] do
    psi := psi.set! lf[i]! i
  return psi

/-- Full `Ψ`-walk reference decoder (checks `n > 0`, `p < n`, and `minimalPeriod = n`). -/
def fullPsiDecodeRef (L : Array UInt8) (p : Nat) : Except String (List UInt8) := Id.run do
  let n := L.size
  if n == 0 then return .error "empty_input"
  if p >= n then return .error "bad_primary"
  let lf := buildLfArray L
  let psi := invertPermArray lf
  let mut cur := p
  let mut out : Array UInt8 := Array.mkEmpty n
  for step in [0:n] do
    cur := psi[cur]!
    out := out.push L[cur]!
    if cur == p && step + 1 < n then
      return .error "multi_cycle"
  if cur != p then return .error "multi_cycle"
  return .ok out.toList

structure SpiStats where
  n : Nat
  v : Nat
  pieces : Nat
  distinctWords : Nat
  dictBytes : Nat
  emitted : Nat
  deriving Repr, DecidableEq

/-- Executable SPI reference decoder with explicit malformed-input refusal:
handles arbitrary bytes, non-JSON blocks, absent separators (`V = 1`),
all-separator blocks (`V = n`), and `p_extra ∈ {false, true}`. -/
def spiDecodeRef (L : Array UInt8) (p : Nat) (isSep : UInt8 → Bool) :
    Except String (List UInt8 × SpiStats) := Id.run do
  let n := L.size
  if n == 0 then return .error "empty_input"
  if p >= n then return .error "bad_primary"
  let lf := buildLfArray L
  let psi := invertPermArray lf
  let mut inX : Array Bool := Array.replicate n false
  let mut v := 0
  for i in [0:n] do
    if i == p || isSep L[i]! then
      inX := inX.set! i true
      v := v + 1
  let mut xRows : Array Nat := Array.mkEmpty v
  let mut xRank : Array Nat := Array.replicate n 0
  for i in [0:n] do
    if inX[i]! then
      xRank := xRank.set! i xRows.size
      xRows := xRows.push i
  let mut nextRank : Array Nat := Array.replicate v 0
  let mut words : Array (List UInt8) := Array.replicate v []
  let mut sumTau := 0
  for rx in [0:v] do
    let start := xRows[rx]!
    let mut cur := start
    let mut w : List UInt8 := []
    let mut steps := 0
    let mut ok := false
    for _ in [0:n] do
      cur := psi[cur]!
      w := w ++ [L[cur]!]
      steps := steps + 1
      if inX[cur]! then
        ok := true
        break
    if !ok then return .error "psi_cover_mismatch"
    nextRank := nextRank.set! rx xRank[cur]!
    words := words.set! rx w
    sumTau := sumTau + steps
  if sumTau != n then return .error "psi_cover_mismatch"
  let mut pieces := 0
  for rx in [0:v] do
    if rx == 0 then
      pieces := 1
    else
      if nextRank[rx]! != nextRank[rx - 1]! + 1 || words[rx]! != words[rx - 1]! then
        pieces := pieces + 1
  let mut uniq : List (List UInt8) := []
  let mut dictBytes := 0
  for rx in [0:v] do
    let w := words[rx]!
    if !uniq.contains w then
      uniq := w :: uniq
      dictBytes := dictBytes + w.length
  let pRank := xRank[p]!
  let mut curR := pRank
  let mut out : List UInt8 := []
  for _ in [0:v] do
    out := out ++ words[curR]!
    curR := nextRank[curR]!
    if curR == pRank then
      break
  if curR != pRank || out.length != n then return .error "psi_cover_mismatch"
  return .ok (out, { n := n, v := v, pieces := pieces,
                     distinctWords := uniq.length, dictBytes := dictBytes,
                     emitted := out.length })

/-! ## Section 6: Counterexamples & Pure Kernel-Verified Witnesses -/

def bwtOf (s : List UInt8) : Array UInt8 × Nat := Id.run do
  let n := s.length
  let rots : List (List UInt8 × Nat) := (List.range n).map fun i =>
    (s.drop i ++ s.take i, i)
  let sorted := rots.mergeSort fun a b => decide (a.1 < b.1)
  let mut last : Array UInt8 := Array.mkEmpty n
  let mut p := 0
  let mut idx := 0
  for (rot, orig) in sorted do
    last := last.push rot.getLast!
    if orig == 0 then p := idx
    idx := idx + 1
  return (last, p)

def strBytes (s : String) : Array UInt8 := s.toUTF8.data
def isComma (b : UInt8) : Bool := b == 44
def isCommaOrColon (b : UInt8) : Bool := b == 44 || b == 58

-- CE1: L = ['b','b',',',',','a','a'] has two disjoint 3-cycles, BOTH hitting ',':
--   0('b')->4('a')->2(',')->0  and  1('b')->5('a')->3(',')->1
-- So every cycle meets X = {2, 3}, ∑ τ = 3 + 3 = 6 = n, yet LF is NOT a single cycle.
def ce1_two_3cycles : List UInt8 := [98, 98, 44, 44, 97, 97]
theorem ce1_two_3cycles_sum_eq_n :
    lfCount ce1_two_3cycles 0 = 4 ∧ lfCount ce1_two_3cycles 4 = 2 ∧ lfCount ce1_two_3cycles 2 = 0 ∧
    lfCount ce1_two_3cycles 1 = 5 ∧ lfCount ce1_two_3cycles 5 = 3 ∧ lfCount ce1_two_3cycles 3 = 1 ∧
    (3 + 3 = ce1_two_3cycles.length) ∧ isComma ce1_two_3cycles[2]! = true ∧
    isComma ce1_two_3cycles[3]! = true ∧ isComma ce1_two_3cycles[0]! = false := by decide

-- CE2: L = [',','a','b'] has 3 fixed points; with p = 1 ('a'), X = {0, 1} misses cycle {2}.
-- ∑_{x ∈ X} τ(x) = 1 + 1 = 2 < 3 = n.
def ce2_L : List UInt8 := [44, 97, 98]
theorem ce2_hidden_cycle_witness :
    lfCount ce2_L 0 = 0 ∧ lfCount ce2_L 1 = 1 ∧ lfCount ce2_L 2 = 2 ∧
    isComma ce2_L[2]! = false ∧ 1 + 1 < ce2_L.length := by decide

/-- Executable test suite for `spiDecodeRef` vs `fullPsiDecodeRef`. -/
def runAllChecks : IO Unit := do
  let checkPair (label : String) (L : Array UInt8) (p : Nat) (pred : UInt8 → Bool) : IO Unit := do
    match spiDecodeRef L p pred, fullPsiDecodeRef L p with
    | .ok (o, st), .ok r =>
      if o != r then throw <| IO.userError s!"MISMATCH on {label}"
      IO.println s!"OK {label}: n={st.n} V={st.v} pieces={st.pieces} D={st.distinctWords} Lambda={st.dictBytes}"
    | .error e1, .error e2 =>
      IO.println s!"REFUSE {label}: spi={e1} full={e2}"
    | e1, e2 =>
      throw <| IO.userError s!"DISAGREE on {label}: spi={repr (e1.map (·.2))} full={repr (e2.map (·.length))}"
  for (lbl, txt, pred) in [
    ("json_comma", "{\"a\":1,\"b\":2,\"c\":1},", isComma),
    ("json_comma_colon", "{\"a\":1,\"b\":2,\"c\":1},", isCommaOrColon),
    ("absent_sep", "no separators at all here", isComma),
    ("all_sep_periodic_refused", ",,,,,,,,", isComma),
    ("all_sep_valid_cycle", "abcdefgh", fun _ => true),
    ("single_nonsep", "a", isComma),
    ("single_sep", ",", isComma),
    ("repeated_words", "ab,ab,ab,cd,cd,ef,", isComma),
    ("runs_and_seps", "aaaabbbbccccdddd,,,,", isComma),
    ("p_extra_prefix", "ab,abx,", isComma),
    ("multisep_gap", "ab,ab:ac,ab,ac:ab,", isCommaOrColon)
  ] do
    let (L, p) := bwtOf (strBytes txt).toList
    checkPair lbl L p pred
  let bin : List UInt8 := [0, 1, 255, 44, 128, 0, 255, 44, 127, 44, 1, 2, 3, 254, 44]
  let (Lb, pb) := bwtOf bin
  checkPair "binary_00_ff" Lb pb isComma
  checkPair "empty" #[] 0 isComma
  checkPair "bad_primary" (strBytes "a,") 2 isComma
  checkPair "ce1_two_3cycles_sum_eq_n" ce1_two_3cycles.toArray 0 isComma
  checkPair "ce2_hidden_cycle" ce2_L.toArray 1 isComma
  -- CE3: p_extra breaks prefix-freeness on valid BWT("x,abx,ab")
  let (L3, p3) := bwtOf (strBytes "x,abx,ab").toList
  let lf3 := buildLfArray L3
  let psi3 := invertPermArray lf3
  let mut inX3 : Array Bool := Array.replicate L3.size false
  for i in [0:L3.size] do
    if i == p3 || isComma L3[i]! then inX3 := inX3.set! i true
  let mut ws3 : List (List UInt8) := []
  for i in [0:L3.size] do
    if inX3[i]! then
      let mut cur := i
      let mut w : List UInt8 := []
      for _ in [0:L3.size] do
        cur := psi3[cur]!
        w := w ++ [L3[cur]!]
        if inX3[cur]! then break
      ws3 := w :: ws3
  let mut hasStrictPrefix := false
  for w1 in ws3 do
    for w2 in ws3 do
      if w1.length < w2.length && w1.isPrefixOf w2 then hasStrictPrefix := true
  IO.println s!"CE3 p_extra_breaks_prefix_free: L[p]={L3[p3]!} isSep={isComma L3[p3]!} strictPrefix={hasStrictPrefix}"
  if isComma L3[p3]! || !hasStrictPrefix then
    throw <| IO.userError "CE3 failed"
  -- CE4: verify domain contiguity vs IMAGE-side gap on valid BWT("ab,aa,ab,ac,")
  -- On domain side, separator-terminated equal-word rows are contiguous (prefix-free!);
  -- on image side, equal-word rows can be split by a different word's target row.
  let (L4, p4) := bwtOf (strBytes "ab,aa:ab,ac:ab,ad,").toList
  let lf4 := buildLfArray L4
  let psi4 := invertPermArray lf4
  let mut inX4 : Array Bool := Array.replicate L4.size false
  let mut xr4 : Array Nat := #[]
  let mut xrk4 : Array Nat := Array.replicate L4.size 0
  for i in [0:L4.size] do
    if i == p4 || isCommaOrColon L4[i]! then
      xrk4 := xrk4.set! i xr4.size
      inX4 := inX4.set! i true
      xr4 := xr4.push i
  let mut ws4 : Array (List UInt8) := #[]
  let mut imgs4 : Array Nat := #[]
  for x in xr4 do
    let mut cur := x
    let mut w : List UInt8 := []
    for _ in [0:L4.size] do
      cur := psi4[cur]!
      w := w ++ [L4[cur]!]
      if inX4[cur]! then break
    ws4 := ws4.push w
    imgs4 := imgs4.push xrk4[cur]!
  let mut hasImgGap := false
  let mut hasDomGap := false
  for i in [0:xr4.size] do
    for k in [i+1:xr4.size] do
      if ws4[i]! == ws4[k]! then
        for j in [i+1:k] do
          if ws4[j]! != ws4[i]! then hasDomGap := true
        -- Check image-side interleaving: a different-word row z has img between img[i] and img[k]
        let lo := min imgs4[i]! imgs4[k]!
        let hi := max imgs4[i]! imgs4[k]!
        for j in [0:xr4.size] do
          if ws4[j]! != ws4[i]! && lo < imgs4[j]! && imgs4[j]! < hi then hasImgGap := true
  IO.println s!"CE4 dom_vs_img_gap: hasDomGap={hasDomGap} hasImgGap={hasImgGap}"
  if hasDomGap || !hasImgGap then
    throw <| IO.userError "CE4 failed"

#eval runAllChecks

#print axioms spi_tour_eq_psi_walk
#print axioms spi_covers_all_of_single_cycle
#print axioms sep_returnWords_prefix_free
#print axioms lfCount_strict_mono_same_byte
#print axioms lfCount_step_eq_add_one
#print axioms returnWord_lf_mono
#print axioms refines_card_ge
#print axioms common_refinement_card_eq
#print axioms bwd_cells_ge_max
#print axioms mixed_cover_width_lb
#print axioms run_byte_mutation_distinct
#print axioms ce1_two_3cycles_sum_eq_n
#print axioms ce2_hidden_cycle_witness


/-! ## Independent audit additions (W2 reconcile; not part of the checkpoint) -/

-- Axioms of every non-private public theorem not printed by the checkpoint.
#print axioms exists_return_le_n
#print axioms firstReturnTime_spec
#print axioms firstReturn_left_inv
#print axioms firstReturn_right_inv
#print axioms returnWord_eq_psiWalkBytes
#print axioms returnWord_sep_structure
#print axioms interiorBounds_nodup
#print axioms unionBounds_nodup

-- A1: CE1's column is the BWT of the PERIODIC text ",ab,ab" with primary 0: a valid
-- cyclic-rotation block, not a malformed one. Walking psi n steps from p (the shipped
-- decoder's walk, which does not check cycles) reproduces the text exactly.
def walkN (L : Array UInt8) (p : Nat) : List UInt8 := Id.run do
  let psi := invertPermArray (buildLfArray L)
  let mut cur := p
  let mut out : Array UInt8 := #[]
  for _ in [0:L.size] do
    cur := psi[cur]!
    out := out.push L[cur]!
  return out.toList

-- (kernel `decide` cannot reduce `String.toUTF8`/`mergeSort`; checked by evaluation instead)
#eval (bwtOf (strBytes ",ab,ab").toList)
#eval ((bwtOf (strBytes ",ab,ab").toList).1 == ce1_two_3cycles.toArray)

#eval (walkN ce1_two_3cycles.toArray 0 == (strBytes ",ab,ab").toList)
#eval (let (L, p) := bwtOf (strBytes ",,,,,,,,").toList; (walkN L p == (strBytes ",,,,,,,,").toList, p))
#eval (let (L, p) := bwtOf (strBytes "ab,ab,").toList; (walkN L p == (strBytes "ab,ab,").toList, fullPsiDecodeRef L p |>.isOk, (spiDecodeRef L p isComma).isOk))

-- A2: CE2 with p = 1: X = {0, 1} and Psi_X is the identity on X (two fixed points), so
-- Psi_X is NOT a single cycle on X (the prose claims it is). The witness for
-- "Psi_X single-cycle alone is insufficient" needs p = 0 (X = {0}).
def psiXNext (L : Array UInt8) (p : Nat) (isSep : UInt8 → Bool) (x : Nat) : Nat := Id.run do
  let psi := invertPermArray (buildLfArray L)
  let mut cur := psi[x]!
  for _ in [0:L.size] do
    if cur == p || isSep L[cur]! then break
    cur := psi[cur]!
  return cur
#eval ((psiXNext ce2_L.toArray 1 isComma 0, psiXNext ce2_L.toArray 1 isComma 1),
       (spiDecodeRef ce2_L.toArray 1 isComma).isOk)
#eval ((psiXNext ce2_L.toArray 0 isComma 0), (spiDecodeRef ce2_L.toArray 0 isComma).isOk)

-- A3: randomized differential test of spiDecodeRef against fullPsiDecodeRef (valid BWTs of random texts over a
-- 4-letter alphabet with ',' and random malformed columns with random primaries), 400 + 400 cases, n <= 24.
def lcg (s : Nat) : Nat := (s * 1103515245 + 12345) % 2147483648
def randBytes (seed n : Nat) (alpha : Array UInt8) : List UInt8 × Nat := Id.run do
  let mut s := seed
  let mut out : List UInt8 := []
  for _ in [0:n] do
    s := lcg s
    out := alpha[(s / 65536) % alpha.size]! :: out
  return (out, s)
def diffTest : IO Unit := do
  let alpha : Array UInt8 := #[97, 98, 44, 99]
  let mut agree := 0
  let mut okBoth := 0
  let mut refBoth := 0
  let mut seed := 12345
  for k in [0:800] do
    let n := 1 + k % 24
    let (txt, s1) := randBytes seed n alpha
    seed := s1
    let (L, p) := if k < 400 then bwtOf txt else (txt.toArray, (lcg s1 / 65536) % n)
    match spiDecodeRef L p isComma, fullPsiDecodeRef L p with
    | .ok (o, _), .ok r =>
      if o != r then throw <| IO.userError s!"MISMATCH {k}"
      agree := agree + 1
      okBoth := okBoth + 1
    | .error _, .error _ =>
      agree := agree + 1
      refBoth := refBoth + 1
    | _, _ => throw <| IO.userError s!"DISAGREE {k}"
  IO.println s!"A3 differential: agree {agree}/800 (both ok {okBoth}, both refuse {refBoth})"
#eval diffTest

end SpiFoundations
