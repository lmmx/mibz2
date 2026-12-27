import CursorCheck
import FrontCheck
import IntervalCheck

/- An adapter between published item-level functions and the abstract
   sequential/speculative consumer. No new decoding algorithm. -/
namespace Audit.Join
open LeanBwt LeanBwt.Parallel

def front : FrontEnd.ErrorKind → ErrorKind
  | .empty => .empty
  | .notBz2 => .notBz2
  | .badBlockMagic => .badBlockMagic
  | .randomised => .randomised
  | .badOrigPtr => .badOrigPtr
  | .noSymbols => .noSymbols
  | .badGroups => .badGroups
  | .badSelectors => .badSelectors
  | .badSelector => .badSelector
  | .badCodeLength => .badCodeLength
  | .badHuffmanCode => .badHuffmanCode
  | .selectorOverrun => .selectorOverrun
  | .runTooLong => .runTooLong
  | .blockTooLong => .blockTooLong
  | .runUnfinished => .runUnfinished
  | .blockCrc s c => .blockCrc s c
  | .streamCrc s c => .streamCrc s c
  | .truncated => .truncated
  | .trailingData => .trailingData
  | .blockTooLarge => .blockTooLarge
  | .rangeOvershoot => .rangeOvershoot
  | .cancelled => .cancelled
  | .io msg => .io msg
  | .internal msg => .internal msg

/-- Only the common sublanguage of finish errors is needed. In particular,
    BackEnd.io has two strings while Parallel.io has only one. -/
def settle : Except BackEnd.ErrorKind (List UInt8) → Except ErrorKind (List UInt8)
  | .ok out => .ok out
  | .error .runUnfinished => .error .runUnfinished
  | .error (.blockCrc s c) => .error (.blockCrc s c)
  | .error .badOrigPtr => .error .badOrigPtr
  | .error _ => .error (.internal "outside the finishBlock codomain")

theorem finish_errors (bs : List UInt8) (s : UInt32) (e : BackEnd.ErrorKind)
    (h : BackEnd.finishBlock bs s = .error e) :
    e = .runUnfinished ∨ ∃ c, e = .blockCrc s c := by
  unfold BackEnd.finishBlock at h
  rw [← Pages.rle] at h
  cases hsr : Settlement.unrleRef bs with
  | error k =>
    rw [hsr] at h
    cases k
    exact Or.inl (Except.error.inj h).symm
  | ok out =>
    rw [hsr] at h
    change (if BackEnd.crc32Bitwise out == s then Except.ok out else
      Except.error (BackEnd.ErrorKind.blockCrc s (BackEnd.crc32Bitwise out))) = _ at h
    split_ifs at h
    exact .inr ⟨_,(Except.error.inj h).symm⟩

def finish (b : FrontEnd.BwtBlockInput) : Except BackEnd.ErrorKind (List UInt8) :=
  match Routes.walkPlain b.columnL b.origPtr with
  | .error _ => .error .badOrigPtr
  | .ok raw => BackEnd.finishBlock raw b.blockCrc.toUInt32

theorem finish_eq (d : List UInt8) (p l : ℕ) (b : FrontEnd.BwtBlockInput)
    (h : FrontEnd.decodeBlockToBwtInput d p l = .ok (.block b)) :
    finish b = BackEnd.decodeBlockFull ⟨l,b.blockCrc.toUInt32,false,b.origPtr,b.columnL⟩ :=
  (Items.routed _ _ _ _ h .plain).symm

def adapt : Except FrontEnd.ErrorKind FrontEnd.BwtStreamItem → Except ErrorKind StreamItem
  | .error k => .error (front k)
  | .ok (.endOfStream c e) => .ok (.endStream c.toUInt32 e)
  | .ok (.block b) => .ok (.block b.nextBitPos b.blockCrc.toUInt32 (settle (finish b)))

def parse (d : List UInt8) (p l : ℕ) := adapt (FrontEnd.decodeBlockToBwtInput d p l)

def Contract (d : List UInt8) (p : ℕ) : StreamItem → Prop
  | .endStream _ e => (p < e ∧ e ≤ 8*d.length) ∧ read48 d p = some END_MAGIC
  | .block e _ _ => (p < e ∧ e ≤ 8*d.length) ∧ read48 d p = some BLOCK_MAGIC

theorem contract (d : List UInt8) (p l : ℕ) (r : StreamItem)
    (h : parse d p l = .ok r) : Contract d p r := by
  unfold parse at h
  cases hh : FrontEnd.decodeBlockToBwtInput d p l with
  | error => rw [hh] at h; cases h
  | ok v =>
    have step := Cursor.progress d p l v hh
    rw [hh] at h
    cases v with
    | endOfStream c e =>
      simp only [adapt, Except.ok.injEq] at h
      subst r
      obtain ⟨a,b,c⟩ := step
      exact ⟨⟨by omega,b⟩,c⟩
    | block b =>
      simp only [adapt, Except.ok.injEq] at h
      subst r
      obtain ⟨a,hb,c⟩ := step
      exact ⟨⟨by omega,hb⟩,c⟩

def oracle : BlockOracle where
  parseAndDecode := parse
  strict_advance := by
    intro d p l r h
    have s := contract d p l r h
    cases r <;> exact s.1
  endStream_implies_magic := fun _ _ _ _ _ h => (contract _ _ _ _ h).2
  block_implies_magic := fun _ _ _ _ _ _ h => (contract _ _ _ _ h).2

theorem recovery (d : List UInt8) (pool : SpecPool oracle d) :
    streamFallback oracle d pool = ((seqDecodePrefix oracle d).1.flatten,
                                    (seqDecodePrefix oracle d).2) :=
  streamFallback_eq_seqDecodePrefix _ _ _

end Audit.Join
#print axioms Audit.Join.finish_errors
#print axioms Audit.Join.finish_eq
#print axioms Audit.Join.contract
#print axioms Audit.Join.recovery
