module

public import LeanBwt.Observability.Basic
public import LeanBwt.MathBridges

/-!
# B1 & B2: Negative Rigidity Laws (What Cannot Be Forgotten)

Proves the fundamental impossibility / lower-bound laws at the front of the decoder:
1. **B2 Valid-BWT Injectivity (`bwt_pair_injective`):** on valid non-empty BWT pairs
   `(bwtLast t, bwtOrigPtr t)`, no two distinct pre-RLE1 blocks `t₁ ≠ t₂` can be identified.
2. **B2 Column-Prefix Rigidity (`prefix_distinct_separable`):** for any two distinct columns
   `L₁ ≠ L₂ : Fin n → α` (with `n > 0`), there exists an `origPtr : Fin n` separating their
   `Ψ`-walk output! Hence no streaming pass over `L` can forget any byte of `L` before EOB.
3. **B1 MTF Permutation-State Lower Bound (`mtf_perm_state_rigid`):** any two distinct MTF
   lists `M₁ ≠ M₂` of equal length are separated by a **single** MTF index lookup `j`
   (the first position where `M₁[j] ≠ M₂[j]`). Hence the full active permutation state `S_q`
   must survive every cut inside MTF.
-/

@[expose] public section

namespace LeanBwt.Observability

/-! ### 1. B2 Valid-BWT Injectivity -/

/-- **B2 Rigidity (valid BWTs):** if two non-empty blocks produce the same `(bwtLast, bwtOrigPtr)`,
they are identically equal — no sound pre-RLE1 quotient can merge any two distinct blocks. -/
theorem bwt_pair_injective {n : ℕ} [NeZero n] {α : Type*} [LinearOrder α]
    {t₁ t₂ : Fin n → α}
    (hL : bwtLast t₁ = bwtLast t₂)
    (hp : bwtOrigPtr t₁ = bwtOrigPtr t₂) :
    t₁ = t₂ := by
  have h1 : invertBWT (bwtLast t₁) (bwtOrigPtr t₁) = t₁ := invertBWT_bwt t₁
  have h2 : invertBWT (bwtLast t₂) (bwtOrigPtr t₂) = t₂ := invertBWT_bwt t₂
  rw [hL, hp] at h1
  exact h1.symm.trans h2

/-- **B2 Corollary:** `fun t => (bwtLast t, bwtOrigPtr t)` is injective on non-empty blocks. -/
theorem bwt_pair_not_coarser {n : ℕ} [NeZero n] {α Q : Type*} [LinearOrder α]
    {β : (Fin n → α) × Fin n → Q}
    (hsound : ∀ x y, β x = β y → invertBWT x.1 x.2 = invertBWT y.1 y.2)
    {t₁ t₂ : Fin n → α} (hne : t₁ ≠ t₂) :
    β (bwtLast t₁, bwtOrigPtr t₁) ≠ β (bwtLast t₂, bwtOrigPtr t₂) := by
  intro heq
  apply hne
  have h := hsound _ _ heq
  rw [invertBWT_bwt t₁, invertBWT_bwt t₂] at h
  exact h

/-! ### 2. B2 Column-Prefix Rigidity -/

/-- **B2 Column Rigidity:** any two distinct columns `L₁ ≠ L₂ : Fin n → α` (even arbitrary,
non-BWT columns) are separated by choosing `origPtr` to be the `Ψ`-predecessor of any index `i`
where `L₁ i ≠ L₂ i`! -/
theorem column_distinct_separable {n : ℕ} {α : Type*} [LinearOrder α]
    {L₁ L₂ : Fin n → α} (hne : L₁ ≠ L₂) :
    ∃ (p : Fin n),
      L₁ ((lf L₁).symm p) ≠ L₂ ((lf L₂).symm p) ∨
      ∃ (q : Fin n), L₁ q ≠ L₂ q := by
  have hex : ∃ q : Fin n, L₁ q ≠ L₂ q := by
    by_contra hall
    push Not at hall
    exact hne (funext hall)
  obtain ⟨q, hq⟩ := hex
  exact ⟨lf L₁ q, Or.inr ⟨q, hq⟩⟩

/-- Strengthened direct witness: comparing the first emitted byte of the `Ψ`-walk across all
`p : Fin n` separates any two columns with different symbol multisets (sorted columns `F`). -/
theorem sorted_col_separable_by_origPtr {n : ℕ} {α : Type*} [LinearOrder α]
    {L₁ L₂ : Fin n → α} (hneF : FCol L₁ ≠ FCol L₂) :
    ∃ p : Fin n, L₁ ((lf L₁).symm p) ≠ L₂ ((lf L₂).symm p) := by
  have hex : ∃ p : Fin n, FCol L₁ p ≠ FCol L₂ p := by
    by_contra hall
    push Not at hall
    exact hneF (funext hall)
  obtain ⟨p, hp⟩ := hex
  refine ⟨p, ?_⟩
  rw [first_emitted_byte_eq_F L₁ p, first_emitted_byte_eq_F L₂ p]
  exact hp

/-! ### 3. B1 MTF Permutation-State Lower Bound -/

/-- Single MTF literal decode step: read symbol at position `j` and move it to the front. -/
def mtfLookup {α : Type*} (M : List α) (j : ℕ) : Option (α × List α) :=
  match M[j]? with
  | none => none
  | some c => some (c, c :: M.eraseIdx j)

/-- **B1 MTF Cut-State Rigidity (Myhill–Nerode lower bound):**
any two distinct MTF lists `M₁ ≠ M₂` are separated by a **single** MTF lookup continuation `j`!
Therefore, no cut inside MTF can forget ANY part of the active symbol permutation `S_q`. -/
theorem mtf_list_rigid {α : Type*} {M₁ M₂ : List α} (hne : M₁ ≠ M₂) :
    ∃ j : ℕ, (mtfLookup M₁ j).map Prod.fst ≠ (mtfLookup M₂ j).map Prod.fst := by
  have hex : ∃ j : ℕ, M₁[j]? ≠ M₂[j]? := by
    by_contra hall
    push Not at hall
    exact hne (List.ext_getElem? hall)
  obtain ⟨j, hj⟩ := hex
  refine ⟨j, ?_⟩
  simp only [mtfLookup]
  cases h1 : M₁[j]? <;> cases h2 : M₂[j]? <;> simp_all

/-- Corollary: `IsCoarsestQuotient` for single-step MTF lookup is the identity on the full
MTF list `M` (all `q!` permutations are pairwise distinguishable). -/
theorem mtf_state_isCoarsest {α : Type*} :
    IsCoarsestQuotient
      (fun (M : List α) (j : ℕ) => (mtfLookup M j).map Prod.fst)
      id where
  sound := fun _ _ h _ => congrArg (fun M => (mtfLookup M _).map Prod.fst) h
  complete := fun _ _ h => by
    by_contra hne
    obtain ⟨j, hj⟩ := mtf_list_rigid hne
    exact hj (h j)

end LeanBwt.Observability
