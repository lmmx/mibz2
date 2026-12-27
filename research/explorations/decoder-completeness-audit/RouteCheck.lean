import LeanBwt.FrontEnd.BlockFrontEnd
import LeanBwt.Routes
import LeanBwt.CellsLanes
import Open

/- A representation theorem for links, independently of the canonical graph. -/
namespace Audit
open LeanBwt

def records (bs : List (UInt8 × ℕ)) : List Routes.RunRec :=
  bs.map fun p => ⟨p.1,p.2⟩

theorem records_eq (data : List UInt8) (pos level : ℕ) (b : FrontEnd.BwtBlockInput)
    (ok : FrontEnd.decodeBlockToBwtInput data pos level = .ok (.block b)) :
    Routes.expandRecords (records b.runs) = b.columnL := by
  obtain ⟨_,_,_,_,_,_,exp,_⟩ := FrontEnd.decodeBlockToBwtInput_spec _ _ _ ok
  rw [← exp]
  simp [records, Routes.expandRecords, FrontEnd.flattenRuns, List.flatMap_map]

/-- The two mathematical entry gates agree. This says nothing about
    the result of the ensuing openAttempt. -/
theorem gates (flag : Bool) (r n p : ℕ) :
    Routes.seqRoutedTakesOpen flag r n p = CellsLanes.seqRoutedTakesOpen flag r n p := by
  cases flag
  · rfl
  simp [Routes.seqRoutedTakesOpen, Routes.openCellsCap, Routes.lazyCountsAdmit,
    Routes.BZIP2_MAX_BLOCK, CellsLanes.seqRoutedTakesOpen, CellsLanes.openCellsCapAdmit]
  split_ifs <;> simp_all <;> try omega
  all_goals
    symm
    change _ = true
    simp
    omega

theorem preliminary_only :
    let rs : List Routes.RunRec := [⟨65,7⟩]
    Routes.seqRoutedTakesOpen true 1 7 0 = true ∧
    Routes.lazyCountsAdmit 1 7 = true ∧
    (Routes.openCapDense 7).m = 1 ∧
    Routes.withinCap rs 0 16 (Routes.openCapDense 7) = false := by decide +kernel

/-- The output slot rule, together with three equations on the auxiliary
    exchange, implies the published Routes graph contract. No assumption
    of canonical graph construction or single orbit. -/
def represents {B I : Type} [DecidableEq I] {n m : ℕ}
    (π : Equiv.Perm (Fin n)) (L : Fin n → B) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    (s : WordIET B I) (wf : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m)
    (rank slot : S ≃ Fin m)
    (entry : ∀ x : S, s.eval (slot x) = m + (π x).val ∧ s.wordAt (slot x) = [])
    (exitRow : ∀ y : S, s.eval (m + y.val.val) = rank y ∧ s.wordAt (m + y.val.val) = [])
    (strip : ∀ y : Fin n, y ∉ S →
      s.eval (m + y.val) = m + (π y).val ∧ s.wordAt (m + y.val) = [L y])
    (g : Routes.WiredOpenGraph B m) (o : S) (mark : rank o = g.mark)
    (scatter : ∀ (x : S) (r : Fin m),
      let t := (elimToWidth m s wf).1
      t.eval (slot x) = r.val →
        g.psi r = rank x ∧ g.edgeWord r = t.wordAt (slot x) ++ [L x]) :
    g.Represents π L S o.val := by
  have ok (y : S) : g.psi (rank y) = rank ((firstReturn π S).symm y) ∧
      g.edgeWord (rank y) = Routes.subsetEdgeWord π L S y := by
    let x := (firstReturn π S).symm y
    obtain ⟨d,w⟩ := band π L S s wf ht hb rank x (slot x) (entry x) exitRow strip
    rw [show firstReturn π S x = y from Equiv.apply_symm_apply _ _] at d
    obtain ⟨a,b⟩ := scatter x (rank y) d
    exact ⟨a,b.trans w⟩
  exact ⟨o.property,rank,mark,fun y => (ok y).1,fun y => (ok y).2⟩

end Audit
#print axioms LeanBwt.Routes.withinCap_iff_exact
#print axioms LeanBwt.Routes.runOpenEmitter_sound
#print axioms LeanBwt.Routes.mark_always_retained
#print axioms Audit.records_eq
#print axioms Audit.gates
#print axioms Audit.preliminary_only
#print axioms Audit.represents
