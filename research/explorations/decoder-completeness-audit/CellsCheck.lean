import LeanBwt.RankGaps
import LeanBwt.CellsLanes
import Open

/- Compose the general cycle lemma with retained ranks, not original row numbers. -/
namespace Audit
open LeanBwt LeanBwt.CellsLanes
variable {m n : ℕ} {B I : Type} [DecidableEq I]

private theorem walk_spell (τ : Equiv.Perm (Fin m)) (edge : Fin m → List B)
    (k : ℕ) (r : Fin m) : walkWords τ edge r k = spell τ edge r k := by
  induction k generalizing r with
  | zero => rfl
  | succ k ih => rw [walkWords_succ, spell, ih]

/-- Derive the permutation and positivity required for multi-lane stitching
    directly from the auxiliary exchange. Anchors are ranks in the retained
    set, no assumption that the primary is less than m in original coordinates. -/
theorem stitched (π : Equiv.Perm (Fin n)) (L : Fin n → B) (S : Set (Fin n))
    [DecidablePred (· ∈ S)] (s : WordIET B I) (wf : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m)
    (rank slot : S ≃ Fin m)
    (entry : ∀ x : S, s.eval (slot x) = m + (π x).val ∧ s.wordAt (slot x) = [])
    (exitRow : ∀ y : S, s.eval (m + y.val.val) = rank y ∧ s.wordAt (m + y.val.val) = [])
    (strip : ∀ y : Fin n, y ∉ S →
      s.eval (m + y.val) = m + (π y).val ∧ s.wordAt (m + y.val) = [L y])
    (next : Fin m → Fin m) (edge : Fin m → List B)
    (scatter : ∀ (x : S) (r : Fin m),
      let t := (elimToWidth m s wf).1
      t.eval (slot x) = r.val →
        next r = rank x ∧ edge r = t.wordAt (slot x) ++ [L x]) :
    ∃ τ : Equiv.Perm (Fin m), (∀ r, τ r = next r) ∧
    ∀ (o : S) (A : Set (Fin m)) [DecidablePred (· ∈ A)] (ha : rank o ∈ A),
      let q := Function.minimalPeriod (firstReturn τ A) ⟨rank o,ha⟩
      repeatDoubling n (cycleSegWords τ edge A (rank o) ha q) =
        List.ofFn fun i : Fin n => L (π.symm^[i.val+1] o.val) := by
  let τ := (rank.symm.trans (firstReturn π S).symm).trans rank
  have h (r : Fin m) : τ r = next r ∧ 0 < (edge r).length := by
    let x := (firstReturn π S).symm (rank.symm r)
    obtain ⟨dest,_⟩ := band π L S s wf ht hb rank x (slot x) (entry x) exitRow strip
    rw [show firstReturn π S x = rank.symm r from Equiv.apply_symm_apply _ _,
        rank.apply_symm_apply] at dest
    obtain ⟨dest',w⟩ := scatter x r dest
    exact ⟨dest'.symm, by simp [w]⟩
  refine ⟨τ, fun r => (h r).1, ?_⟩
  intro o A inst ha q
  have pos := fun r => (h r).2
  rw [repeatDoubling_cycleSegWords_eq_walkWords τ edge pos A (rank o) ha n]
  have atLeast := le_walkWords_length τ edge pos (rank o) n
  have eq : (τ : Fin m → Fin m) = next := funext fun r => (h r).1
  apply List.ext_getElem
  · simp [Nat.min_eq_left atLeast]
  · intro i hi hj
    have ilt : i < n := by simpa using hj
    have ok := open_read π L S s wf ht hb rank slot entry exitRow strip
      next edge scatter o ⟨i,ilt⟩
    simp only [List.getElem_take, List.getElem_ofFn]
    apply Option.some.inj
    rw [← List.getElem?_eq_getElem, walk_spell, eq]
    exact ok

/-- If fast successes can be wrong, the dispatcher's fallback is not enough. -/
theorem wrong_success :
    let fp : EngineFastPaths ℕ := ⟨some [66], .error .invalid, .error .invalid⟩
    dispatchBlock .openCells fp [65] 0 = .ok [66] ∧
      canonicalBwtInverse [65] 0 = .ok [65] := by
  refine ⟨rfl, ?_⟩
  simp [canonicalBwtInverse, List.ofFn_succ, invertBWT_eq_walk]

/-- Primary identification can fail even at the shipped 256-row lane cutoff. -/
theorem lane_mark :
    let xs := List.replicate 16 66 ++ [65] ++
      (List.range' 67 14).flatMap (List.replicate 16) ++ List.replicate 14 81 ++ List.replicate 17 48
    let c := LeanBwt.RankGaps.count 16 271 xs
    c.n = 272 ∧ c.m = 256 ∧ c.mark = 255 ∧ openMinRows ≤ c.m ∧ c.m ≤ 271 := by
  decide +kernel

end Audit
#print axioms Audit.lane_mark
#print axioms LeanBwt.CellsLanes.repeatDoubling_cycleSegWords_eq_walkWords
#print axioms LeanBwt.CellsLanes.openLanesPipeline_eq_tourReadout
#print axioms LeanBwt.CellsLanes.openLanesPipeline_bwt
#print axioms LeanBwt.CellsLanes.cellsStep_commutes_wordIET
#print axioms LeanBwt.CellsLanes.lazyStep_eq_eagerStep
#print axioms LeanBwt.CellsLanes.runCopyQueue_eq_target
#print axioms LeanBwt.CellsLanes.cooperative_eq_walk
#print axioms LeanBwt.CellsLanes.fusedBuild_allPassed_eq_psi
#print axioms LeanBwt.CellsLanes.dispatchBlock_eq_canonical
#print axioms Audit.stitched
#print axioms Audit.wrong_success
