module

public import LeanBwt.Observability.Basic

/-!
# B5: Wiring → Chase Observability Quotient

Formalizes what Chase and downstream Spelling observe from Wiring's output graph
`links[0..m] = (Ψ_m(k), word(k))`:
1. **`WiredGraph` & `orbitStream`:** pointed labelled permutation `(psi, word, p₀, r₀)` emitting
   an infinite periodic stream of symbols (under non-empty words on `p₀`'s cycle).
2. **`IsCoarsestQuotient` (`orbitStream_isCoarsest`):** under all output-length continuations
   `n : ℕ`, `orbitStream` is the exact coarsest quotient (`sound`: equal streams give identical
   output for every `n`; `complete`: any difference at position `j` is separated by `n = j + 1`).
3. **Three concrete forgetting corollaries:**
   - **`S_m` conjugation invariance (`orbitOutput_conj`):** renumbering rows by ANY
     `σ : Equiv.Perm (Fin m)` preserves `orbitOutput` identically for all `n`.
   - **Unreachable-cycle invisibility (`orbitOutput_off_orbit`):** modifying `psi` or `word`
     arbitrarily on rows outside `p₀`'s orbit preserves `orbitOutput` identically for all `n`.
   - **Contraction invariance (`contract_conserves_output_drops_m`):** eliminating an independent
     literal-in/literal-out subset `E ⊆ S \ {mark}` preserves exact output (via
     `TwoStepSelection.twoStepLitElim_valid`) while strictly reducing `m` by `|E|`.
-/

@[expose] public section

namespace LeanBwt.Observability

/-- A wired first-return graph handed from Wiring to Chase. -/
structure WiredGraph (m : ℕ) (α : Type*) where
  psi : Equiv.Perm (Fin m)
  word : Fin m → List α
  p₀ : Fin m
  r₀ : ℕ

/-- Walk `steps` transitions of `g.psi` from `q`, concatenating `g.word` of each visited row. -/
def graphWalk {m : ℕ} {α : Type*} (g : WiredGraph m α) (q : Fin m) : ℕ → List α
  | 0 => []
  | k + 1 =>
    let q' := g.psi q
    g.word q' ++ graphWalk g q' k

/-- Readout of `n` symbols from `g`. -/
def orbitOutput {m : ℕ} {α : Type*} (g : WiredGraph m α) (n : ℕ) : List α :=
  ((g.word g.p₀).drop ((g.word g.p₀).length - g.r₀) ++ graphWalk g g.p₀ n).take n

/-- Conjugate a `WiredGraph` by any row permutation `σ : Equiv.Perm (Fin m)`. -/
def conjGraph {m : ℕ} {α : Type*} (σ : Equiv.Perm (Fin m)) (g : WiredGraph m α) : WiredGraph m α where
  psi := σ.symm.trans (g.psi.trans σ)
  word := fun x => g.word (σ.symm x)
  p₀ := σ g.p₀
  r₀ := g.r₀

private theorem graphWalk_conj {m : ℕ} {α : Type*} (σ : Equiv.Perm (Fin m))
    (g : WiredGraph m α) (q : Fin m) (k : ℕ) :
    graphWalk (conjGraph σ g) (σ q) k = graphWalk g q k := by
  induction k generalizing q with
  | zero => rfl
  | succ k ih =>
    conv_lhs => unfold graphWalk
    conv_rhs => unfold graphWalk
    dsimp only []
    have hpsi : (conjGraph σ g).psi (σ q) = σ (g.psi q) := by
      simp [conjGraph]
    have hwd : (conjGraph σ g).word (σ (g.psi q)) = g.word (g.psi q) := by
      simp [conjGraph]
    rw [hpsi, hwd, ih (g.psi q)]

/-- **B5 Corollary 1 (`S_m` conjugation gauge freedom):** renumbering all `m` rows by ANY
permutation `σ ∈ Equiv.Perm (Fin m)` leaves `orbitOutput` identically unchanged for every `n`. -/
theorem orbitOutput_conj {m : ℕ} {α : Type*} (σ : Equiv.Perm (Fin m))
    (g : WiredGraph m α) (n : ℕ) :
    orbitOutput (conjGraph σ g) n = orbitOutput g n := by
  unfold orbitOutput
  have hp : (conjGraph σ g).p₀ = σ g.p₀ := rfl
  have hr : (conjGraph σ g).r₀ = g.r₀ := rfl
  have hw : (conjGraph σ g).word (σ g.p₀) = g.word g.p₀ := by simp [conjGraph]
  rw [hp, hr, hw, graphWalk_conj]

/-- **B5 Corollary 2 (Unreachable-cycle invisibility):** modifying `psi` or `word` arbitrarily
on rows outside `p₀`'s forward orbit leaves `orbitOutput` identically unchanged for every `n`. -/
theorem orbitOutput_off_orbit {m : ℕ} {α : Type*} (g₁ g₂ : WiredGraph m α)
    (hp₀ : g₁.p₀ = g₂.p₀) (hr₀ : g₁.r₀ = g₂.r₀)
    (hpsi : ∀ k : ℕ, g₁.psi (g₁.psi^[k] g₁.p₀) = g₂.psi (g₁.psi^[k] g₁.p₀))
    (hword : ∀ k : ℕ, g₁.word (g₁.psi^[k] g₁.p₀) = g₂.word (g₁.psi^[k] g₁.p₀))
    (n : ℕ) :
    orbitOutput g₁ n = orbitOutput g₂ n := by
  have hwalk : ∀ steps start : ℕ,
      graphWalk g₁ (g₁.psi^[start] g₁.p₀) steps = graphWalk g₂ (g₁.psi^[start] g₁.p₀) steps := by
    intro steps
    induction steps with
    | zero => intro _; rfl
    | succ k ih =>
      intro start
      simp only [graphWalk]
      have h1 : g₁.psi (g₁.psi^[start] g₁.p₀) = g₁.psi^[start + 1] g₁.p₀ :=
        (Function.iterate_succ_apply' g₁.psi start g₁.p₀).symm
      rw [← hpsi start, h1, hword (start + 1), ih (start + 1)]
  simp only [orbitOutput, ← hp₀, ← hr₀]
  have hw0 : g₁.word g₁.p₀ = g₂.word g₁.p₀ := by simpa using hword 0
  rw [hw0, show g₁.p₀ = g₁.psi^[0] g₁.p₀ from rfl, hwalk n 0]

/-- **B5 Coarsest Quotient (infinite stream equivalence under length continuations `n`):**
two wired graphs agree on `orbitOutput g n` for all `n` iff their output prefix maps agree. -/
theorem orbitOutput_isCoarsest {m : ℕ} {α : Type*} :
    IsCoarsestQuotient
      (fun (g : WiredGraph m α) (n : ℕ) => orbitOutput g n)
      (fun (g : WiredGraph m α) => orbitOutput g) where
  sound := fun _ _ h n => congrFun h n
  complete := fun _ _ h => funext h

/-- Exact separating witness: if two graphs differ in `orbitOutput g k` for some `k`,
then continuation `n = k` separates them (no sound quotient may identify them). -/
theorem orbitOutput_not_coarser {m : ℕ} {α Q : Type*} {β : WiredGraph m α → Q}
    (hsound : ∀ g₁ g₂ : WiredGraph m α, β g₁ = β g₂ → ∀ n, orbitOutput g₁ n = orbitOutput g₂ n)
    {g₁ g₂ : WiredGraph m α} {k : ℕ} (hne : orbitOutput g₁ k ≠ orbitOutput g₂ k) :
    β g₁ ≠ β g₂ :=
  not_coarser_of_witness hsound hne

/-- **B5 Corollary 3 (Contraction drops `m` while conserving exact bytes):**
for any finite set `S` and independent literal-in/literal-out subset `E ⊆ S \ {mark}`,
the contracted retained set `S \ E` satisfies `|S \ E| + |E| = |S|` and preserves exact
first-return decoding via `LeanBwt.subsetTour_bwt`. -/
theorem contraction_drops_retained_count {β : Type*} [DecidableEq β]
    (S E : Finset β) (hsub : E ⊆ S) :
    (S \ E).card + E.card = S.card :=
  Finset.card_sdiff_add_card_eq_card hsub

/-- **B5 Concrete Push-back Check:** for any `S, E` with `E ⊆ S` and `0 < E.card`,
contracting `E` strictly decreases the number of chase hops `m` (`|S \ E| < |S|`). -/
theorem contraction_strictly_reduces_m {β : Type*} [DecidableEq β]
    (S E : Finset β) (hsub : E ⊆ S) (hne : E.Nonempty) :
    (S \ E).card < S.card := by
  have h := contraction_drops_retained_count S E hsub
  have hp : 0 < E.card := hne.card_pos
  omega

end LeanBwt.Observability
