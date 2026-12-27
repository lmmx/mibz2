import LeanBwt.BackEnd.Crc32
import BackendCheck
import SettlementBridge

/- Join the independent byte-level backend to the baseline decoder algebra. -/
open LeanBwt.BackEnd
namespace Audit.Backend

theorem byte (s : UInt32) (b : UInt8) :
    crcByteBitwise s b = Decoder.crcByte s b.toNat := by
  have conv : b.toUInt32 = b.toNat.toUInt32 := by
    apply UInt32.toNat_inj.mp
    change b.toNat = b.toNat % 2 ^ 32
    have h : b.toNat < 256 := b.toBitVec.isLt
    exact (Nat.mod_eq_of_lt (by omega)).symm
  have step : crcBitStep = fun x : UInt32 =>
      if x &&& 0x80000000 == 0 then x <<< 1 else (x <<< 1) ^^^ 0x04c11db7 := by
    funext x
    simp [crcBitStep, crcPoly, bne]
  unfold crcByteBitwise Decoder.crcByte
  rw [conv]
  simp only [crcBitStepN, step]
  rfl

theorem fold (s : UInt32) (bs : List UInt8) :
    crcUpdateBitwise s bs = (bs.map UInt8.toNat).foldl Decoder.crcByte s := by
  induction bs generalizing s with
  | nil => rfl
  | cons b bs ih =>
    simp only [crcUpdateBitwise, List.map_cons, List.foldl_cons, byte] at *
    exact ih _

theorem consume (xs : List UInt8) (e : UInt32) :
    Decoder.consume e (xs.map UInt8.toNat) =
      match unrle xs with
      | .error _ => .error .unfinished
      | .ok bs =>
        if crc32Sliced bs = e then .ok (bs.map UInt8.toNat, crc32Sliced bs)
        else .error .crc := by
  rw [Audit.settlement, ← agree]
  cases unrle xs with
  | error => rfl
  | ok bs => simp [project, Decoder.Lane.check, crc32Sliced, crcFinalize, crcInit,
      crcUpdateSliced_eq_bitwise, fold]

theorem stream (bs : List DoneBlock) (e : UInt32) :
    Decoder.verifyStream e (bs.map Except.ok) =
      let c := combineCrcs (bs.map Prod.snd)
      if c = e then .ok ((bs.map Prod.fst).flatten, c) else .error .crc :=
  Audit.verified bs e

/-- Two block positions 32 places apart have the same rotation weight. -/
theorem distant_swap (x y : UInt32) (mid : List UInt32) (h : mid.length = 31) :
    combineCrcs ([x] ++ (mid ++ [y])) = combineCrcs ([y] ++ (mid ++ [x])) := by
  have one (z : UInt32) : combineCrcs [z] = z := by
    simp [combineCrcs, combineStep, rotl1_zero]
  have period (z : UInt32) : rotlN 32 z = z := (rotlN_mod32 32 z).symm
  rw [combineCrcs_append, combineCrcs_append [y], combineCrcs_append mid,
    combineCrcs_append mid, List.length_append, List.length_append, h]
  simp only [List.length_cons, List.length_nil, one, period]
  ac_rfl

theorem same_checksum :
    crc32Bitwise [65,66,67,68,69] = 0xc9421a8c ∧
    crc32Bitwise [64,70,130,89,242] = 0xc9421a8c := by decide +kernel

end Audit.Backend
#print axioms LeanBwt.BackEnd.crcUpdateSliced_eq_bitwise
#print axioms LeanBwt.BackEnd.clmulUpdate_eq_bitwise
#print axioms LeanBwt.BackEnd.combineCrcs_append
#print axioms Audit.Backend.consume
#print axioms Audit.Backend.stream
#print axioms Audit.Backend.distant_swap
#print axioms Audit.Backend.same_checksum
