module

public import LeanBwt.Cost

/-!
# Backward Observability Quotients (Myhill–Nerode Framework)

Shared interface for the algebra-of-forgetting data-refinement laws across mibz2's
decoder boundaries. Compatible with `decoder-algebra`'s `refineData` schema.

Definitions:
- `ObsEquiv obs s₁ s₂`: two intermediate states agree under every continuation `c : C`.
- `obsSetoid obs`: the induced Myhill–Nerode equivalence relation.
- `IsCoarsestQuotient obs α`: `α : S → Q` identifies exactly the `ObsEquiv`-equivalent states
  (`sound` and `complete`).
- `not_coarser_of_witness`: a single separating continuation proves a quotient cannot identify
  two states.
- `PushbackLaw`: an upstream stage computes `α ∘ stage` directly via `direct` without
  materializing the larger intermediate.
- `CongruenceLaw`: `α` is preserved under a binary composition operator.
-/

@[expose] public section

namespace LeanBwt.Observability

/-- Two states are observationally equivalent under observer `obs` when no continuation
`c : C` separates them. -/
def ObsEquiv {S C O : Type*} (obs : S → C → O) (s₁ s₂ : S) : Prop :=
  ∀ c : C, obs s₁ c = obs s₂ c

/-- Myhill–Nerode setoid induced by `obs`. -/
def obsSetoid {S C O : Type*} (obs : S → C → O) : Setoid S where
  r := ObsEquiv obs
  iseqv :=
    { refl := fun _ _ => rfl
      symm := fun h c => (h c).symm
      trans := fun h₁ h₂ c => (h₁ c).trans (h₂ c) }

/-- `α : S → Q` is a coarsest observability quotient for `obs` iff it identifies exactly
those pairs of states that agree under every continuation. -/
structure IsCoarsestQuotient {S C O Q : Type*} (obs : S → C → O) (α : S → Q) : Prop where
  /-- Equal abstractions imply identical observable behaviour under every continuation. -/
  sound : ∀ s₁ s₂ : S, α s₁ = α s₂ → ObsEquiv obs s₁ s₂
  /-- Identical observable behaviour implies equal abstractions (nothing coarser works). -/
  complete : ∀ s₁ s₂ : S, ObsEquiv obs s₁ s₂ → α s₁ = α s₂

/-- Any concrete continuation separating `s₁` and `s₂` rules out identifying them in any sound
abstraction `β`. -/
theorem not_coarser_of_witness {S C O Q : Type*} {obs : S → C → O} {β : S → Q}
    (hsound : ∀ x y : S, β x = β y → ObsEquiv obs x y)
    {s₁ s₂ : S} {c : C} (hsep : obs s₁ c ≠ obs s₂ c) :
    β s₁ ≠ β s₂ :=
  fun heq => hsep (hsound s₁ s₂ heq c)

/-- A sound abstraction refines any downstream continuation factored through `α`. -/
theorem factor_sound {S C O Q : Type*} {obs : S → C → O} {α : S → Q}
    (h : IsCoarsestQuotient obs α) {s₁ s₂ : S} (heq : α s₁ = α s₂) (c : C) :
    obs s₁ c = obs s₂ c :=
  h.sound s₁ s₂ heq c

/-- Push-back (data-refinement) law: computing `α ∘ stage` directly via `direct` avoids
materializing `S`, matching `decoder-algebra`'s `refineData`. -/
def PushbackLaw {A S Q : Type*} (stage : A → S) (α : S → Q) (direct : A → Q) : Prop :=
  ∀ a : A, α (stage a) = direct a

/-- Lifting a push-back law through any observer that factors through `α`. -/
theorem pushback_preserves_obs {A S Q C O : Type*}
    {stage : A → S} {α : S → Q} {direct : A → Q} {obsQ : Q → C → O}
    (hpush : PushbackLaw stage α direct) (a : A) (c : C) :
    obsQ (α (stage a)) c = obsQ (direct a) c :=
  congrArg (fun q => obsQ q c) (hpush a)

/-- Congruence law: `α` is preserved under binary composition `op`. -/
def CongruenceLaw {S Q : Type*} (α : S → Q) (op : S → S → S) : Prop :=
  ∀ x₁ x₂ y₁ y₂ : S, α x₁ = α x₂ → α y₁ = α y₂ → α (op x₁ y₁) = α (op x₂ y₂)

/-- Unary congruence: a step transformation `step` respects `α`. -/
def StepCongruence {S Q : Type*} (α : S → Q) (step : S → S) : Prop :=
  ∀ x₁ x₂ : S, α x₁ = α x₂ → α (step x₁) = α (step x₂)

/-- Iterating a step congruence preserves equality of abstractions. -/
theorem iterate_stepCongruence {S Q : Type*} {α : S → Q} {step : S → S}
    (h : StepCongruence α step) (k : ℕ) {x₁ x₂ : S} (hx : α x₁ = α x₂) :
    α (step^[k] x₁) = α (step^[k] x₂) := by
  induction k generalizing x₁ x₂ with
  | zero => exact hx
  | succ k ih =>
    simp only [Function.iterate_succ_apply]
    exact ih (h x₁ x₂ hx)

end LeanBwt.Observability
