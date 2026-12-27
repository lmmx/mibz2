import OracleCheck
import LeanBwt.Parallel.OrderedOutput

/- Whole-stream observations cannot determine the range contract. -/
open LeanBwt LeanBwt.Parallel
namespace Audit.Ranges

def early : Except ErrorKind StreamItem → Except ErrorKind StreamItem
  | .ok (.block _ _ (.error k)) => .error k
  | r => r

private theorem ok {x : Except ErrorKind StreamItem} {y : StreamItem}
    (h : early x = .ok y) : x = .ok y := by
  unfold early at h
  split at h
  · cases h
  exact h

/-- Changing a block decode error into a parse error erases the cursor
    on failure, yet preserves all required laws of a BlockOracle. -/
def eager (O : BlockOracle) : BlockOracle where
  parseAndDecode d p l := early (O.parseAndDecode d p l)
  strict_advance d p l i h := O.strict_advance d p l i (ok h)
  endStream_implies_magic d p l c e h := O.endStream_implies_magic d p l c e (ok h)
  block_implies_magic d p l e c b h := O.block_implies_magic d p l e c b (ok h)

private theorem apply_eager (O : BlockOracle) (d : List UInt8) (p l : ℕ) :
    (eager O).parseAndDecode d p l = early (O.parseAndDecode d p l) := rfl

theorem same_aux (O : BlockOracle) (d : List UInt8) (p : ℕ) (b : Bool)
    (st : Option (ℕ × UInt32)) (i : ℕ) :
    seqDecodeAux (eager O) d p b st i = seqDecodeAux O d p b st i := by
  induction p, b, st, i using seqDecodeAux.induct O d <;>
    (conv_lhs => rw [seqDecodeAux]) <;> (conv_rhs => rw [seqDecodeAux]) <;>
    simp_all +zetaDelta [apply_eager,early] <;> split <;> first | rfl | omega

theorem same (O : BlockOracle) (d : List UInt8) :
    seqDecodePrefix (eager O) d = seqDecodePrefix O d :=
  same_aux O d 0 true none 0

theorem distinguish (O : BlockOracle) (d : List UInt8) (p l e q : ℕ) (c : UInt32) (k : ErrorKind)
    (err : O.parseAndDecode d p l = .ok (.block e c (.error k)))
    (left : p < q) (crosses : q < e) :
    decodeBlocksRange O d p q l = .error ⟨.rangeOvershoot,none,some p⟩ ∧
    decodeBlocksRange (eager O) d p q l = .error ⟨k,none,some p⟩ := by
  constructor <;> rw [decodeBlocksRange] <;> simp [apply_eager,early,err,left,crosses]

def badCrc : List UInt8 := [
  66,90,104,49,49,65,89,38,83,89,140,243,11,82,0,0,0,4,0,32,0,32,0,33,1,2]

def badOrigin : List UInt8 := [
  66,90,104,49,49,65,89,38,83,89,129,176,45,139,0,0,0,132,0,32,0,32,0,33,1,2]

theorem different :
    decodeBlocksRange Join.oracle badCrc 32 33 1 = .error ⟨.rangeOvershoot,none,some 32⟩ ∧
    decodeBlocksRange (eager Join.oracle) badCrc 32 33 1 =
      .error ⟨.blockCrc 0x8cf30b52 0x81b02d8b,none,some 32⟩ := by
  apply distinguish _ _ _ _ 208 _ 0x8cf30b52 _ _ (by decide) (by decide)
  decide +kernel

def parsedEnd (d : List UInt8) :=
  match FrontEnd.decodeBlockItemRef d 32 1 with
  | .ok (.block _ _ e) => some e
  | _ => none

/-- Join.oracle itself moves an MTF/primary error before the range check. -/
theorem primary :
    parsedEnd badOrigin = some 208 ∧
    decodeBlocksRange Join.oracle badOrigin 32 33 1 = .error ⟨.badOrigPtr,none,some 32⟩ := by
  have h : Join.oracle.parseAndDecode badOrigin 32 1 = .error .badOrigPtr := by decide +kernel
  exact ⟨by decide +kernel,by rw [decodeBlocksRange]; simp [h]⟩

theorem separation :
    ∃ O O' : BlockOracle, (∀ d, seqDecodePrefix O d = seqDecodePrefix O' d) ∧
      decodeBlocksRange O badCrc 32 33 1 ≠ decodeBlocksRange O' badCrc 32 33 1 := by
  refine ⟨eager Join.oracle,Join.oracle,same _,?_⟩
  rw [different.1,different.2]
  decide

/-- A sufficient input for a successful multi-block range. Cursors and
    CRCs come from actual oracle applications and the level is fixed. -/
inductive Chain (O : BlockOracle) (d : List UInt8) (l : ℕ) :
    ℕ → ℕ → List (List UInt8) → List UInt32 → Prop
  | nil (p : ℕ) : Chain O d l p p [] []
  | cons {p q e c b bs cs} :
    O.parseAndDecode d p l = .ok (.block q c (.ok b)) → Chain O d l q e bs cs →
    Chain O d l p e (b::bs) (c::cs)

theorem consecutive {O : BlockOracle} {d : List UInt8} {l p e : ℕ} {bs cs}
    (h : Chain O d l p e bs cs) :
    p ≤ e ∧ decodeBlocksRange O d p e l = .ok (bs,cs) := by
  induction h with
  | nil p => exact ⟨le_rfl,by rw [decodeBlocksRange]; simp⟩
  | @cons p q e c b bs cs ok _ ih =>
    have hq : p < q ∧ q ≤ 8 * d.length := O.strict_advance _ _ _ _ ok
    have lt := hq.1.trans_le ih.1
    refine ⟨lt.le, ?_⟩
    rw [decodeBlocksRange]
    simp [lt,ok,not_lt.mpr ih.1,hq.1,hq.2,ih.2]

end Audit.Ranges
#print axioms Audit.Ranges.same
#print axioms Audit.Ranges.separation
#print axioms Audit.Ranges.primary
#print axioms Audit.Ranges.consecutive
