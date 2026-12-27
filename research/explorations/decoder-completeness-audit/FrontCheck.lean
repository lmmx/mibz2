import LeanBwt.FrontEnd.BlockFrontEnd
import LeanBwt.BackEnd
import LeanBwt.Routes

/- Compare published item interfaces without merging the other branches. -/
namespace Audit.Items
open LeanBwt
namespace F
open LeanBwt.FrontEnd

/-- The first complete randomisation bit. -/
def flag : List UInt8 := [66,90,104,49,49,65,89,38,83,89,129,176,45,139,128]

theorem flagged : decodeBlockToBwtInput flag 32 1 = .error .randomised := by rfl

/-- The upper bitmap is complete. The indicated group has only seven
    physical bits. Its missing eighth bit would select H. -/
def bitmap : List UInt8 := [66,90,104,49,49,65,89,38,83,89,163,121,221,132,0,0,0,4,0,0]

theorem lost_overrun :
    (parseBlockHeaderRaw bitmap 32 1).2 = 153 ∧
    (decodeInUseGroups bitmap (readBits bitmap 137 16) 16 153).2 = 169 ∧
    decodeBlockToBwtInput bitmap 32 1 = .error .noSymbols := by decide +kernel

theorem eof : parseStreamHeader [] 0 false = .error .trailingData := rfl

end F
open LeanBwt.BackEnd

/-- No body parser can fix this precedence difference at the item boundary. -/
theorem truncated_flag (body : List UInt8 → ℕ → ℕ → BodyParseOutcome) :
    parseBitstreamItem body F.flag 32 1 = .overran 88 ∧
    decodeBzip2Streams body F.flag = .error ⟨.truncated, some 0, some 32⟩ := by
  constructor <;> rfl

theorem eof : parseStreamHeaderAt [] 0 false = .ok none := rfl

/-- The independently chosen UInt8 orders agree extensionally. -/
theorem orders : Routes.instLinearOrderUInt8 = BackEnd.instLinearOrderUInt8 := by
  apply LinearOrder.ext
  intro a b
  rfl

/-- Match a successful frontend item to the inversion and settlement models.
    The result may be an RLE or checksum failure even after inversion. -/
theorem routed (data : List UInt8) (pos level : ℕ) (b : FrontEnd.BwtBlockInput)
    (h : FrontEnd.decodeBlockToBwtInput data pos level = .ok (.block b))
    (route : Routes.ShippedRoute b.columnL b.origPtr) :
    decodeBlockFull ⟨level,b.blockCrc.toUInt32,false,b.origPtr,b.columnL⟩ =
      match Routes.evalShippedRoute route with
      | .error _ => .error .badOrigPtr
      | .ok raw => finishBlock raw b.blockCrc.toUInt32 := by
  obtain ⟨_,_,_,_,hp,hl,_⟩ := FrontEnd.decodeBlockToBwtInput_spec _ _ _ h
  have hd : ¬ b.origPtr > 10 + maxBlockLen level := by
    change b.columnL.length ≤ maxBlockLen level at hl
    omega
  rw [Routes.all_shipped_routes_eq_refCheckedInvert]
  simp only [decodeBlockFull, hd, hp, Bool.false_eq_true, ↓reduceIte, Routes.refCheckedInvert]
  rw [orders]
  rfl

end Audit.Items
#print axioms LeanBwt.FrontEnd.decodeBlockToBwtInput_spec
#print axioms LeanBwt.FrontEnd.decodeBlockToBwtInput_invertBWT_eq_walk
#print axioms LeanBwt.FrontEnd.decodeBlockToBwtInput_bwt_roundtrip
#print axioms LeanBwt.BackEnd.decodeBlockFull_encodeBlock
#print axioms LeanBwt.BackEnd.finishBlockInPlaceTiled_eq
#print axioms LeanBwt.BackEnd.decodeBlockRange_append
#print axioms LeanBwt.Routes.all_shipped_routes_eq_refCheckedInvert
#print axioms Audit.Items.F.lost_overrun
#print axioms Audit.Items.truncated_flag
#print axioms Audit.Items.routed
