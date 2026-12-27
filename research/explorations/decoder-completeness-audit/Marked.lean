import Ends
import SettlementBridge

/- Close the logical path through the real split, cut, queue, word order,
   marked read and decoder-algebra block check. -/
namespace Audit.Marked
open LeanBwt RankGaps Slots Pieces Labelled

variable (xs : List ℕ) (k o : ℕ)

noncomputable def sealedMap := (elimToWidth (count k o xs).m (build (parts xs k o)) (wf xs k o)).1

theorem sealed_ok :
    (sealedMap xs k o).WellFormed ∧ (sealedMap xs k o).totalWidth = (count k o xs).m :=
  ⟨(elimToWidth_spec _ _ (wf xs k o)).1,
    exactCut _ (wf xs k o) (cuts _).1 (cuts _).2⟩

noncomputable def next :=
  (destinations xs k o (sealedMap xs k o) (sealed_ok xs k o).1 (sealed_ok xs k o).2).symm

noncomputable def edge (r : R xs k o) : List ℕ :=
  let q := next xs k o r
  (sealedMap xs k o).wordAt (lf (letter xs k o) q) ++ [letter xs k o q]

theorem writes (c j : ℕ) (r y : R xs k o)
    (h : popAt xs k o (sealedMap xs k o).eval y.val (c,j,r.val)) :
    next xs k o y = r ∧ edge xs k o y = (sealedMap xs k o).wordAt (start xs k o c + j) ++ [c] :=
  fill xs k o _ (sealed_ok xs k o).1 (sealed_ok xs k o).2 c j r y h

theorem scatter (x : S xs k o) (y : R xs k o)
    (h : (sealedMap xs k o).eval (slot xs k o x) = y.val) :
    next xs k o y = rank xs k o x ∧
      edge xs k o y = (sealedMap xs k o).wordAt (slot xs k o x) ++ [xs.get x.val] := by
  let r := rank xs k o x
  let c := letter xs k o r
  have hit : popAt xs k o (sealedMap xs k o).eval y.val (token xs k o r) :=
    (pop_iff xs k o _ _ _).mpr ⟨r,rfl,h.symm⟩
  have byte : c = xs.get x.val := congrArg (fun z : S xs k o => xs.get z.val)
    ((enumeration xs k o).apply_symm_apply x)
  have e := writes xs k o c (ordinal xs k o r) r y hit
  rwa [show start xs k o c + ordinal xs k o r = (slot xs k o x).val from position xs k o r,
        byte] at e

def origin (valid : o < xs.length) : R xs k o :=
  ⟨(count k o xs).mark, ((admission xs k o).2.2.1.mpr valid)⟩

noncomputable def raw (valid : o < xs.length) :=
  spell (next xs k o) (edge xs k o) (origin xs k o valid) xs.length

theorem at_byte (valid : o < xs.length) (i : Fin xs.length) :
    (raw xs k o valid)[i.val]? = some (xs.get ((lf xs.get).symm^[i.val+1] ⟨o,valid⟩)) :=
  Slots.read xs k o valid _ (wf xs k o) (cuts _).1 (cuts _).2
    (fun x => (terminals xs k o x).1) (fun x => (terminals xs k o x).2)
    (strip xs k o) _ _ (writes xs k o) i

theorem clipped (valid : o < xs.length) :
    (raw xs k o valid).take xs.length = Decoder.walk xs.get ⟨o,valid⟩ := by
  apply List.ext_getElem?
  intro i
  rw [List.getElem?_take, Decoder.walk,List.getElem?_ofFn]
  by_cases lt : i < xs.length
  · rw [ite_eq_left lt,dite_eq_left lt]
    exact at_byte xs k o valid ⟨i,lt⟩
  · simp [lt]

/-- In the sibling model this uses the same pieces as every producer.
    Any checksum or unfinished-quartet failure is preserved. -/
theorem block (d : Decoder.Producer) (b : Decoder.Block) (rs : List Decoder.Run)
    (nd : b.alphabet.Nodup) (ok : Decoder.mtf b = .ok rs)
    (hp : b.primary < (Decoder.expand rs).length) :
    let col := Decoder.expand rs
    Decoder.prepare d b = .ok (parts col 16 b.primary) ∧
    ∀ c route target, Decoder.consume b.expected ((raw col 16 b.primary hp).take col.length) =
      Decoder.program d c route target b :=
  ⟨prepared d b rs nd ok, fun c r t => from_read d c r t b rs ok hp _ (at_byte _ 16 _ hp)⟩

end Audit.Marked
#print axioms Audit.Marked.writes
#print axioms Audit.Marked.scatter
#print axioms Audit.Marked.clipped
#print axioms Audit.Marked.block
