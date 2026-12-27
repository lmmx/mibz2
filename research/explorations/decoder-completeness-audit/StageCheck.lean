import LeanBwt.FrontEnd.BlockFrontEnd
import LeanBwt.BackEnd.Crc32

/- Short checks on the scope of the eight stage descriptions. -/
namespace Audit.Stage
open LeanBwt

/-- Unary selector ranks 1,0 pick tables 1,1. -/
theorem selectors :
    FrontEnd.decodeSelectorsRef [128] 0 2 2 = .ok ([1,1],3) := by decide +kernel

/-- Symbol 1 is RUNB. It emits two copies of the current head without
    rotating, so the next index-one literal still picks B. -/
theorem runB :
    FrontEnd.decodeMtfRle2 [65,66] 100000 3 [1,2,3] = .ok [65,65,66] := by decide +kernel

/-- First split of a single maximal run. -/
theorem cap :
    FrontEnd.closeRun 65 128 = [(65,127),(65,1)] := by decide +kernel

/-- Finalised per-block CRC is not zero-preserving at fixed byte length. -/
theorem zero :
    BackEnd.crc32Bitwise [0] = 0xb1f7404b ∧
    BackEnd.crc32Bitwise [0] ≠ 0 := by decide +kernel

end Audit.Stage
#print axioms Audit.Stage.selectors
#print axioms Audit.Stage.runB
#print axioms Audit.Stage.cap
#print axioms Audit.Stage.zero
