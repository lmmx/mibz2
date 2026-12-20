import Laws
import LeanBwt.Observability.WiringChase
import Mathlib.Data.Fin.Rev
namespace Decoder
open LeanBwt Observability

-- B5: the actual flip.eval links are the inverse of the IET permutation.
def graph (s : State) (wf : s.WellFormed) (p : Fin s.totalWidth) (r : ℕ) :
    WiredGraph s.totalWidth ℕ :=
  ⟨(s.toPerm wf).symm, fun i => s.wordAt i.val, p, r⟩

theorem graph_words (s : State) (wf : s.WellFormed) (p q : Fin s.totalWidth) (r k : ℕ) :
    graphWalk (graph s wf p r) q k = tourWords s q.val k := by
  induction k generalizing q with
  | zero => rfl
  | succ k ih =>
    simp only [graphWalk, tourWords, ih]
    rfl

theorem renumber (s : State) (wf : s.WellFormed) (p : Fin s.totalWidth)
    (r n : ℕ) (σ : Equiv.Perm (Fin s.totalWidth)) (crc : UInt32) :
    consume crc (orbitOutput (conjGraph σ (graph s wf p r)) n) =
      consume crc (tourReadout s p.val r n) := by
  rw [orbitOutput_conj, orbitOutput, graph_words]
  rfl

end Decoder
