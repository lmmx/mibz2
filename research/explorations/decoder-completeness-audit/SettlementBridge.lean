import Stream
import LeanBwt.Observability.Pass1Induction
import LeanBwt.Observability.ChaseSpelling

/- Bridge the two independently defined RLE1 consumers already in this repository. -/
open Decoder Decoder.Lane LeanBwt.Observability
namespace Audit

private def run (q : Phase) (xs : List ℕ) := observe (act xs q)

private theorem cons (q : Phase) (x : ℕ) (xs : List ℕ) :
    run q (x :: xs) =
      (run (byte x q).exit xs).map ((byte x q).out ++ ·) := by
  simp [run, act, thenDo, observe]
  split <;> simp_all

private theorem noFour (a b c d : ℕ) (xs : List ℕ)
    (h : ¬(b = a ∧ c = a ∧ d = a)) :
    run .idle (a::b::c::d::xs) = (run .idle (b::c::d::xs)).map (a :: ·) := by
  by_cases hb : b = a
  · subst b
    by_cases hc : c = a
    · subst c
      have hd : d ≠ a := fun e => h ⟨rfl,rfl,e⟩
      simp [cons, byte, hd, Function.comp_def]
    · simp [cons, byte, hc, Function.comp_def]
  · simp [cons, byte, hb, Function.comp_def]

private theorem run_idle : ∀ xs, run .idle xs = unrleList xs
  | [] => rfl
  | [a] => by simp [run, act, observe, thenDo, byte, empty, pending, unrleList]
  | [a,b] => by
    by_cases h : b = a <;>
      simp [run, act, observe, thenDo, byte, empty, pending, unrleList, h]
  | [a,b,c] => by
    by_cases h : b = a <;> by_cases j : c = a <;> by_cases l : c = b <;>
      simp_all [run, act, observe, thenDo, byte, empty, pending, unrleList]
  | [a,b,c,d] => by
    by_cases h : b = a ∧ c = a ∧ d = a
    · obtain ⟨rfl,rfl,rfl⟩ := h
      simp [run, act, observe, thenDo, byte, empty, pending, unrleList]
    · rw [noFour a b c d [] h, run_idle [b,c,d]]
      simp [unrleList, and_assoc, h]
  | a::b::c::d::k::xs => by
    by_cases h : b = a ∧ c = a ∧ d = a
    · obtain ⟨rfl,rfl,rfl⟩ := h
      simp [cons, byte, Function.comp_def, run_idle xs, unrleList, List.replicate_add]
    · rw [noFour a b c d (k::xs) h, run_idle (b::c::d::k::xs)]
      simp only [unrleList, Bool.and_eq_true, decide_eq_true_eq, and_assoc, h, ↓reduceIte]

theorem settlement (xs : List ℕ) (expected : UInt32) :
    consume expected xs = check expected (unrleList xs) := by
  rw [consume_eq, ← run_idle]
  rfl

/-- Forget the choice of abstract constructor, consumer, target and route.
    The input here is still a Decoder.Block, not compressed bits. -/
theorem program_spec (d : Producer) (c : Consumer) (o : Bool) (target : ℕ)
    (b : Block) :
    program d c o target b = (mtf b).bind fun rs =>
      let xs := expand rs
      if h : b.primary < xs.length then
        check b.expected (unrleList (walk xs.get ⟨b.primary,h⟩))
      else .error .primary := by
  rw [correct]
  simp only [decode, downstream, route_eq, settlement]

/-- The post-Huffman model stops at EOB. Decoding cannot establish that the
    producer supplied a canonical symbol list or an exact bit offset. -/
theorem unused_suffix (tail : List ℕ) :
    mtf ⟨[65], 0 :: 2 :: tail, 100000, 0, 0x81b02d8b⟩ = .ok [(65,1)] := by
  rfl

abbrev DoneBlock := List ℕ × UInt32
def roll (v c : UInt32) := ((v <<< 1) ||| (v >>> 31)) ^^^ c

private theorem accumulated (bs : List DoneBlock) (out : List ℕ) (v : UInt32) :
    (bs.map Except.ok).foldl combine (.ok (out, v)) =
      .ok (out ++ (bs.map Prod.fst).flatten, (bs.map Prod.snd).foldl roll v) := by
  induction bs generalizing out v with
  | nil => simp
  | cons b bs ih =>
    rcases b with ⟨xs,c⟩
    simp only [List.map_cons, List.foldl_cons, List.flatten_cons]
    rw [show combine (.ok (out,v)) (.ok (xs,c)) = .ok (out ++ xs,roll v c) from rfl, ih,
      List.append_assoc]

theorem verified (bs : List DoneBlock) (expected : UInt32) :
    verifyStream expected (bs.map Except.ok) =
      let value := (bs.map Prod.snd).foldl roll 0
      if value = expected then .ok ((bs.map Prod.fst).flatten, value) else .error .crc := by
  unfold verifyStream
  rw [accumulated, List.nil_append]
  rfl

theorem first_error (bs : List DoneBlock) (bad : Decoder.Error) (rest : List Result)
    (expected : UInt32) :
    verifyStream expected (bs.map Except.ok ++ .error bad :: rest) = .error bad := by
  have absorb : rest.foldl combine (.error bad) = .error bad := by
    induction rest with
    | nil => rfl
    | cons x xs ih => exact ih
  unfold verifyStream
  rw [List.foldl_append, accumulated, List.foldl_cons]
  change (do
    let (bytes,c) ← rest.foldl combine (.error bad)
    if c = expected then return (bytes,c) else throw Decoder.Error.crc) = _
  rw [absorb]
  rfl
end Audit
#print axioms Audit.settlement
#print axioms Audit.program_spec
#print axioms Audit.unused_suffix
#print axioms Audit.verified
#print axioms Audit.first_error
#print axioms Decoder.stream_split
#print axioms Decoder.Lane.crc_affine

namespace Audit
open LeanBwt.RankGaps
/-- For these two examples the primary lies in an already thin singleton.
    Scan the sorted pieces without re-merging their equal byte values. -/
def imageGaps1 (xs : List ℕ) (o : ℕ) :=
  let ds := LeanBwt.RankGaps.split 1 o 0 (runs xs)
  -- Stable binary buckets, independently of the library merge sort.
  let ps := ds.filter (·.byte == 0) ++ ds.filter (·.byte == 1)
  (scanDom 1 (ps.map fun p => (p.byte, p.width))).2

def corrected : GapProfile := { witnessL2 with imgGaps := [0,0,1,1] }

theorem image_correction :
    imageGaps1 [0,0,1,0,1,1,0,0] 2 = witnessL1.imgGaps ∧
    imageGaps1 [0,0,1,1,0,0,1,0] 6 = corrected.imgGaps ∧
    corrected.imgGaps ≠ witnessL2.imgGaps := by decide +kernel

theorem corrected_separation :
    dropZeroGaps witnessL1 = dropZeroGaps corrected ∧
    elimTraceOfProfile witnessL1 ≠ elimTraceOfProfile corrected := by decide
end Audit
#print axioms Audit.image_correction
#print axioms Audit.corrected_separation
