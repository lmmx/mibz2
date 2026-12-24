import Fence

/-!
# A charge can disappear on one side of a representation boundary

An arbitrary permutation supplies the original commands. Stage zero
can be taken only by stage h. Stage h is implicit, occupies one visit
and can issue two separate commands. All lower stages are explicit.
The incoming address travels in the preceding link.
-/
open LeanBwt
open scoped Classical
namespace Adjacent

section
variable {α : Type*} (π : Equiv.Perm α) (t : α → ℕ) (h : ℕ) (P : Set α)

/-- Unique predecessor turns the final-only rule into extra pins. These
are proof pins, not additional physical stops. -/
def guard : Set α := {y | y ∈ P ∨ (t y = 0 ∧ t (π.symm y) ≠ h)}
def raised (x : α) := t x + 1

abbrev cutsAt := Fenced.takes π (raised t) (guard π t h P)
abbrev live := Fenced.heads π (raised t) (guard π t h P)

theorem rule (x : α) :
    cutsAt π t h P x ↔ π x ∉ P ∧ t (π x) < t x ∧ (t x = h ∨ 0 < t (π x)) := by
  by_cases p : π x ∈ P <;> by_cases c : t x = h <;> simp [cutsAt, Fenced.takes, guard, raised, p, c]
  omega

theorem last_live (bound : ∀ y, t y ≤ h) (x : α) (hx : t x = h) :
    x ∈ live π t h P := by
  change ¬cutsAt π t h P (π.symm x)
  rw [rule, Equiv.apply_symm_apply]
  have := bound (π.symm x)
  omega

variable [Fintype α]
noncomputable def taken : Finset α := Finset.univ.filter (cutsAt π t h P)
noncomputable def early := ((taken π t h P).filter fun x => t x ≠ h).card
noncomputable def late := ((taken π t h P).filter fun x => t x = h).card
noncomputable def visible : Finset α := Finset.univ.filter fun x => x ∈ live π t h P
noncomputable def issues :=
  ∑ x ∈ visible π t h P, (1 + if t x = h ∧ cutsAt π t h P x then 1 else 0 : ℕ)

theorem visit_balance : (visible π t h P).card + late π t h P + early π t h P =
    Fintype.card α := by
  unfold late early
  rw [Nat.add_assoc, Finset.card_filter_add_card_filter_not (fun x => t x = h)]
  exact Fenced.balance π (raised t) (guard π t h P)

theorem emission_balance (bound : ∀ y, t y ≤ h) :
    issues π t h P + early π t h P = Fintype.card α := by
  have set_eq : (visible π t h P).filter (fun x => t x = h ∧ cutsAt π t h P x) =
      (taken π t h P).filter fun x => t x = h := by
    ext x
    simp only [visible, taken, Finset.mem_filter, Finset.mem_univ, true_and]
    exact ⟨fun a => ⟨a.2.2, a.2.1⟩, fun a => ⟨last_live π t h P bound x a.2, a.2, a.1⟩⟩
  unfold issues
  rw [Finset.sum_add_distrib, ← Finset.card_filter, set_eq]
  simpa [late] using visit_balance π t h P

/-- The same first-return theorem for arbitrary command words and cycles.
The caller supplies the local word equations, including the missing
leading command when the top tier fires. -/
theorem readout {β : Type*} {L W : α → List β} {J : α → α}
    (hw : Fenced.satisfies π (raised t) (guard π t h P) L W J)
    {x : α} (hx : x ∈ live π t h P) :
    (W x, J x) = (Fenced.expand π L x (firstReturnTime π (live π t h P) x hx),
      (firstReturn π (live π t h P) ⟨x, hx⟩).val) :=
  Fenced.live_step π (raised t) (guard π t h P) hw hx

end

section
variable {α β γ : Type*} (edge : α → α × γ) (decode : α → γ → List β)

/-- Unshifted tape words in visitation order. -/
def tape (x : α) : ℕ → List (α × γ)
  | 0 => []
  | k+1 => edge x :: tape (edge x).1 k

/-- Carry one destination across any page or segment cut. -/
def play (x : α) : List (α × γ) → List β
  | [] => []
  | (y,c)::rest => decode x c ++ play y rest

variable (next : Equiv.Perm α)
theorem adjacent_readout (addr : ∀ x, (edge x).1 = next x) (L : α → List β) (eqn : ∀ x, decode x (edge x).2 = L x)
    (x : α) (k : ℕ) :
    play decode x (tape edge x k) =
      Fenced.expand next L x k := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    simp [tape, play, Fenced.expand, eqn, ih, addr]
end
end Adjacent
