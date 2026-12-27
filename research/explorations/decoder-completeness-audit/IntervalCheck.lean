import LeanBwt.Settlement
import LeanBwt.BackEnd

/- Independent comparison of the two published settlement definitions. -/
namespace Audit.Pages
open LeanBwt

private def liftError : Except Settlement.RleError (List UInt8) → Except BackEnd.ErrorKind (List UInt8)
  | .error .runUnfinished => .error .runUnfinished
  | .ok bs => .ok bs

private theorem liftMap (e : Except Settlement.RleError (List UInt8))
    (f : List UInt8 → List UInt8) : liftError (e.map f) = (liftError e).map f := by
  cases e with
  | ok => rfl
  | error k => cases k; rfl

theorem rle : ∀ bs : List UInt8, liftError (Settlement.unrleRef bs) = BackEnd.unrle bs
  | [] => by simp [BackEnd.unrle, Settlement.unrleRef, liftError]
  | [a] => by simp [BackEnd.unrle, Settlement.unrleRef, liftError]
  | [a,b] => by simp [BackEnd.unrle, Settlement.unrleRef, liftError]
  | [a,b,c] => by simp [BackEnd.unrle, Settlement.unrleRef, liftError]
  | a::b::c::d::rest => by
    by_cases h : a = b ∧ b = c ∧ c = d
    · obtain ⟨rfl,rfl,rfl⟩ := h
      cases rest with
      | nil => simp [Settlement.unrleRef, BackEnd.unrle_quartet_nil, liftError]
      | cons x xs =>
        rw [BackEnd.unrle_quartet_cons, ← rle xs]
        simp [Settlement.unrleRef, liftMap]
    · rw [BackEnd.unrle_lit_ne a b c d rest h, ← rle (b::c::d::rest)]
      cases rest <;> simp only [Settlement.unrleRef, h, ↓reduceIte, liftMap]

theorem checksum (bs : List UInt8) : Settlement.crc32 bs = BackEnd.crc32Bitwise bs := by
  have bit (x : UInt32) : (x ^^^ 0xFFFFFFFF) = ~~~x := by
    apply UInt32.eq_of_toBitVec_eq
    change x.toBitVec ^^^ BitVec.allOnes 32 = ~~~x.toBitVec
    exact BitVec.xor_allOnes
  rw [Settlement.crc32, bit]
  rfl

/-- No BWT-image or orbit condition is needed once the chunks are correct. -/
theorem chunks (xs : List (List UInt8)) :
    match Settlement.settleChunks xs with
    | .finished out crc => BackEnd.unrle xs.flatten = .ok out ∧ crc = BackEnd.crc32Bitwise out
    | .retryFromRuns => BackEnd.unrle xs.flatten = .error .runUnfinished
    | .notApplied => False := by
  have start := Settlement.SettleState.init_inv xs.flatten
  have inv := Settlement.settleChunks_foldl_inv _ xs [] _ (by simpa using start :
    Settlement.SettleState.init.Inv (xs.flatten ++ []) xs.flatten)
  have ok := Settlement.SettleState.complete_sound inv
  rw [← rle]
  unfold Settlement.settleChunks
  split at ok <;> simp_all [liftError, checksum]

/-- A complete group with count seven grows past the Rust 2n guard. -/
theorem beyond :
    let x : List UInt8 := [65,65,65,65,7]
    BackEnd.unrle x = .ok (List.replicate 11 65) ∧
    x.length + (7 - 1) > 2*x.length ∧
    Settlement.settleChunks [x] ≠ .retryFromRuns := by
  intro x
  have e : BackEnd.unrle x = .ok (List.replicate 11 65) := by decide +kernel
  refine ⟨e, by decide, fun h => ?_⟩
  have a := chunks [x]
  simp [h, e] at a

/-- Marking every syntactic quartet is not a greedy parse without the guards. -/
theorem counts_overlap :
    let a : List UInt8 := [65,65,65,65,65,0]
    let b : List UInt8 := [65,65,65,65,66,66,66,66,0]
    Settlement.unrleRef a = .ok (List.replicate 69 65 ++ [0]) ∧
    Settlement.countOnlyEdit a (fun i => i == 4 || i == 5) = List.replicate 69 65 ∧
    Settlement.unrleRef b = .ok (List.replicate 70 65 ++ [66,66,66,0]) ∧
    Settlement.countOnlyEdit b (fun i => i == 4 || i == 8) =
      List.replicate 70 65 ++ [66,66,66] := by decide +kernel

end Audit.Pages
#print axioms LeanBwt.Settlement.spiralStep_eq_iterate_step
#print axioms LeanBwt.Settlement.spiralElim_intervalRle_endToEnd
#print axioms LeanBwt.Settlement.spiralElim_pageSettlement_endToEnd
#print axioms LeanBwt.Settlement.countOnlyEdit_eq_unrleRef
#print axioms LeanBwt.Settlement.prefix_crc_guard_necessary
#print axioms Audit.Pages.chunks
#print axioms Audit.Pages.beyond
#print axioms Audit.Pages.counts_overlap
