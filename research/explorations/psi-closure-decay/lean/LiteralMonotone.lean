/-
FROZEN SNAPSHOT of the module as first proved. The reviewed, library-integrated copy is
`research/lean-bwt/LeanBwt/LiteralMonotone.lean` (docstring wording of the third theorem corrected
after review; the proofs are identical).

Literal-pair monotonicity of the retained first-return map.

Checked against `research/lean-bwt` (Lean 4.37.1, Mathlib as pinned there) with
`lake env lean <this file>` from `research/lean-bwt`. It sits outside the library target, so the
library's zero-`sorry` receipt is untouched.

Convention (as in `LeanBwt/FirstReturn.lean`): `lf L` is the backward map `LF`, `(lf L).symm` the
forward map `Ψ`, `firstReturn (lf L) S : Perm S` is `LF_m`, and its inverse is `Ψ_m`.
A row `k ∈ S` is *forward-literal* when `Ψ k ∈ S`, i.e. `Ψ_m k = Ψ k` with return time 1
(a one-byte word).

Result: `Ψ_m` is strictly increasing on any two forward-literal rows of one `F`-bucket. No other
hypothesis is used: `S` is arbitrary, `mark`, thickness and the block's primary row play no part.
-/
import LeanBwt.MathBridges
import LeanBwt.TwoStepSelection

namespace LeanBwt.LiteralMonotone

open LeanBwt

variable {n : ℕ} {α : Type*} [LinearOrder α]

/-- On a forward-literal row the first-return map `Ψ_m` is the ground forward map `Ψ`. -/
theorem psi_m_eq_psi_of_forward_literal (L : Fin n → α) (S : Set (Fin n))
    [DecidablePred (· ∈ S)] (k : S) (hk : (lf L).symm k.1 ∈ S) :
    (((firstReturn (lf L) S).symm k : S) : Fin n) = (lf L).symm k.1 := by
  have h1 : (firstReturn (lf L) S ⟨(lf L).symm k.1, hk⟩).val = lf L ((lf L).symm k.1) :=
    (firstReturn_eq_one_of_mem (lf L) L hk (by simp)).2.1
  have h2 : firstReturn (lf L) S ⟨(lf L).symm k.1, hk⟩ = k :=
    Subtype.ext (by simpa using h1)
  have h3 : (firstReturn (lf L) S).symm k = ⟨(lf L).symm k.1, hk⟩ :=
    (Equiv.symm_apply_eq _).2 h2.symm
  rw [h3]

/-- **Literal-pair monotonicity.** If `k < k'` are rows of `S` in one `F`-bucket and both are
forward-literal (`Ψ k ∈ S`, `Ψ k' ∈ S`), then `Ψ_m k < Ψ_m k'`. -/
theorem psi_m_strictMono_on_literal_bucket (L : Fin n → α) (S : Set (Fin n))
    [DecidablePred (· ∈ S)] (k k' : S)
    (hk : (lf L).symm k.1 ∈ S) (hk' : (lf L).symm k'.1 ∈ S)
    (hF : FCol L k.1 = FCol L k'.1) (hlt : k.1 < k'.1) :
    (((firstReturn (lf L) S).symm k : S) : Fin n) <
      (((firstReturn (lf L) S).symm k' : S) : Fin n) := by
  rw [psi_m_eq_psi_of_forward_literal L S k hk, psi_m_eq_psi_of_forward_literal L S k' hk']
  set x := (lf L).symm k.1 with hx
  set y := (lf L).symm k'.1 with hy
  have hLx : L x = FCol L k.1 := first_emitted_byte_eq_F L k.1
  have hLy : L y = FCol L k'.1 := first_emitted_byte_eq_F L k'.1
  have hLxy : L x = L y := by rw [hLx, hLy, hF]
  have hlfx : lf L x = k.1 := by simp [hx]
  have hlfy : lf L y = k'.1 := by simp [hy]
  have h := (lf_lt_lf_iff L x y).1 (by rw [hlfx, hlfy]; exact hlt)
  rcases h with h | ⟨_, h⟩
  · exact absurd hLxy (ne_of_lt h)
  · exact h

/-- The statement a writer needs: two **adjacent** rows of one bucket, both forward-literal,
never form a descent of `Ψ_m`. -/
theorem no_descent_between_adjacent_literals (L : Fin n → α) (S : Set (Fin n))
    [DecidablePred (· ∈ S)] (k k' : S)
    (hk : (lf L).symm k.1 ∈ S) (hk' : (lf L).symm k'.1 ∈ S)
    (hF : FCol L k.1 = FCol L k'.1) (hlt : k.1 < k'.1) :
    ¬ (((firstReturn (lf L) S).symm k' : S) : Fin n) <
      (((firstReturn (lf L) S).symm k : S) : Fin n) :=
  not_lt_of_gt (psi_m_strictMono_on_literal_bucket L S k k' hk hk' hF hlt)

end LeanBwt.LiteralMonotone

#print axioms LeanBwt.LiteralMonotone.psi_m_eq_psi_of_forward_literal
#print axioms LeanBwt.LiteralMonotone.psi_m_strictMono_on_literal_bucket
#print axioms LeanBwt.LiteralMonotone.no_descent_between_adjacent_literals
