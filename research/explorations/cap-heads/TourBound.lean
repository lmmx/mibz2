import LeanBwt.Cost
import CapHeads

/-!
## From the admission counter to the number of readout transitions

The bridge is conditional. A represented retained permutation must have the
marked width. We do not identify arbitrary thin sets with an LF prefix.
Periodic/multicycle inputs still satisfy the gate proof, but require other
readout reasoning. No theorem about the Rust compiler or elapsed time.
-/

namespace LeanBwt.CapHeads

theorem reads_from_records {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (cyc : ∀ u v : Fin n, ∃ k : ℕ, π.symm^[k] u = v)
    {p : Fin n} (hp : p.val < S.totalWidth) {r : ℕ} (hr : r < (S.wordAt p.val).length)
    (ws : List Nat) (primary : Nat)
    (retained : S.totalWidth = (marked ws primary).1) :
    let m := (localSum (ws.flatMap emit)).1
    let reads := readoutTourLength S h.wf hw p.val hp r n
    m ≤ reads ∧ reads ≤ m + 1 := by
  have t := (tourLength_eq_totalWidth_of_singleCycle h hw cyc hp hr).2
  have b := record_bound ws primary
  dsimp only
  rw [t, retained]
  exact ⟨b.1, b.2.1⟩

end LeanBwt.CapHeads
