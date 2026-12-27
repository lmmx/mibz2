import LeanBwt.BackEnd.Rle1
import LeanBwt.Observability.ChaseSpelling

/- Read-only integration test against the pinned external checkpoint. -/
namespace Audit.Backend
open LeanBwt.BackEnd LeanBwt.Observability

def project : Except ErrorKind (List UInt8) → Option (List ℕ)
  | .ok out => some (out.map UInt8.toNat)
  | .error _ => none

private theorem prepend (xs : List UInt8) (e : Except ErrorKind (List UInt8)) :
    project (e.map (xs ++ ·)) = (project e).map (xs.map UInt8.toNat ++ ·) := by
  cases e <;> simp [Except.map, project]

/-- The checkpoint's byte-valued RLE1 and the older natural-list model
    coincide for all byte inputs, after forgetting the error payload. -/
theorem agree : ∀ xs : List UInt8, project (unrle xs) = unrleList (xs.map UInt8.toNat)
  | [] => by simp [unrle, project, unrleList]
  | [a] => by simp [unrle, project, unrleList]
  | [a,b] => by simp [unrle, project, unrleList]
  | [a,b,c] => by simp [unrle, project, unrleList]
  | [a,b,c,d] => by
    by_cases h : b = a ∧ c = a ∧ d = a
    · obtain ⟨rfl,rfl,rfl⟩ := h
      simp [unrle_quartet_nil, project, unrleList]
    · have ne : ¬(a = b ∧ b = c ∧ c = d) := by
        rintro ⟨rfl,rfl,rfl⟩; exact h (by simp)
      rw [unrle_lit_ne _ _ _ _ [] ne]
      simp [unrle, project, unrleList, Except.map, UInt8.toNat_inj, and_assoc, h]
  | a::b::c::d::k::xs => by
    by_cases h : b = a ∧ c = a ∧ d = a
    · obtain ⟨rfl,rfl,rfl⟩ := h
      rw [unrle_quartet_cons, prepend, agree xs]
      simp [unrleList]
    · have ne : ¬(a = b ∧ b = c ∧ c = d) := by
        rintro ⟨rfl,rfl,rfl⟩; exact h (by simp)
      rw [unrle_lit_ne _ _ _ _ (k::xs) ne]
      rw [show (fun l : List UInt8 => a :: l) = ([a] ++ ·) from rfl,
        prepend, agree (b::c::d::k::xs)]
      simp only [List.map_cons, unrleList, Bool.and_eq_true, decide_eq_true_eq,
        UInt8.toNat_inj, and_assoc, h, ↓reduceIte]
      rfl

/-- Model the full-buffer obligation of fill_next in addition to the
    saturating take operation in the checkpoint. -/
def full (xs : List UInt8) (st : ExpandState) : List ℕ → Prop
  | [] => True
  | k :: ks =>
    let r := expandTake xs st k
    r.1.length = k ∧ full xs r.2 ks

theorem fit (xs : List UInt8) (st : ExpandState) (ks : List ℕ)
    (sp : RunsSpaced st.src xs.length st.runs) :
    full xs st ks ↔ ks.sum ≤ (expandRemaining xs st).length := by
  induction ks generalizing st with
  | nil => simp [full]
  | cons k ks ih =>
    obtain ⟨chunk, rest, sp'⟩ := expandTake_spec xs st k sp
    simp only [full, chunk, ih _ sp', rest, List.length_take, List.length_drop, List.sum_cons]
    omega

theorem exact_requests (xs : List UInt8) (rs : List RleRun) (out : List UInt8)
    (hr : findRuns xs = .ok rs) (ho : unrle xs = .ok out) (ks : List ℕ) :
    let st : ExpandState := { src := 0, runs := rs }
    full xs st ks ∧ expandChunks xs st ks = out ↔ ks.sum = out.length := by
  intro st
  have sp : RunsSpaced st.src xs.length st.runs := by
    simpa [st] using findRunsAux_spaced 0 xs hr
  have rem : expandRemaining xs st = out := by
    have eq := findRuns_expand_eq_unrle xs hr
    rw [ho] at eq
    cases eq
    simp [expandRemaining, st, expandFromRuns]
  rw [fit xs st ks sp, expandChunks_eq_take xs st ks sp, rem]
  constructor
  · rintro ⟨le,h⟩
    have lens := congrArg List.length h
    rw [List.length_take] at lens
    omega
  · intro h
    exact ⟨h.le, List.take_of_length_le h.ge⟩

theorem overrequest :
    let st : ExpandState := { src := 0, runs := [] }
    expandChunks [65] st [2] = [65] ∧ ¬full [65] st [2] := by
  simp [full, expandChunks, expandTake]

theorem shift_refusal :
    (foldGrowthShift (0,0) [⟨0,65,7⟩]).2 > (5 : Int) ∧
      unrleInPlace [65,65,65,65,7] = .ok (List.replicate 11 65) := by
  constructor
  · decide +kernel
  rw [unrleInPlace_eq_unrle, unrle_quartet_cons, unrle_nil]
  rfl

end Audit.Backend
#print axioms Audit.Backend.agree
#print axioms Audit.Backend.fit
#print axioms Audit.Backend.exact_requests
#print axioms Audit.Backend.overrequest
#print axioms Audit.Backend.shift_refusal
#print axioms LeanBwt.BackEnd.unrleScalarFrom_eq_unrle
#print axioms LeanBwt.BackEnd.unrle_rle1Encode
#print axioms LeanBwt.BackEnd.planLength_eq_unrle_length
#print axioms LeanBwt.BackEnd.unrleInPlace_eq_unrle
#print axioms LeanBwt.BackEnd.expandChunks_eq_unrle
#print axioms LeanBwt.BackEnd.hasRle1Quartet_append
#print axioms LeanBwt.BackEnd.cross_seam_bits

open LeanBwt.BackEnd in
theorem Audit.Backend.encode256 :
    rle1Encode (List.replicate 256 65) = [65,65,65,65,252] := by
  rw [List.replicate_succ, rle1Encode]
  have h : countLeading 65 (List.replicate 255 65) = 255 := by decide +kernel
  dsimp only
  rw [h, show min 258 255 = 255 by decide, ite_eq_right (by decide),
    List.drop_replicate, Nat.sub_self, List.replicate_zero, rle1Encode]
  rfl
#print axioms Audit.Backend.encode256
