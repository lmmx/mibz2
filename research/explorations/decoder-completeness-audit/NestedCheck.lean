import OracleCheck

/- A full, verified item inside the symbol payload of a different item. -/
namespace Audit.Nested
open LeanBwt LeanBwt.Parallel

def data : List UInt8 := [
  66,90,104,49,49,65,89,38,83,89,144,113,196,121,0,0,2,192,0,126,
  0,32,0,64,192,6,1,12,80,86,73,148,214,117,171,84,22,128,0,0,
  8,0,0,2,8,0,8,64,64,156,93,201,20,225,66,66,65,199,17,228]

theorem inside :
    Join.oracle.parseAndDecode data 218 1 = .ok (.block 394 0xd6ad505a (.ok [27])) := by
  decide +kernel

theorem candidate (workers : ℕ) : 218 ∈ blockMagicsParallel data workers := by
  exact blockMagicsParallel_supplies_complete_cands _ _ _
    (Join.oracle.block_implies_magic _ _ _ _ _ _ inside)

def endAt (p : ℕ) : Option (ℕ × ℕ) :=
  match FrontEnd.decodeBlockItemRef data p 1 with
  | .ok (.block _ syms e) => some (syms.length, e)
  | _ => none

theorem crossed :
    endAt 32 = some (61,398) ∧ 32 < 218 ∧ 394 < 398 := by decide +kernel

end Audit.Nested
#print axioms Audit.Nested.inside
#print axioms Audit.Nested.candidate
#print axioms Audit.Nested.crossed
