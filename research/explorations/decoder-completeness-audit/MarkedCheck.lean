import Marked
import OracleCheck
import RouteCheck
import CellsCheck
import SpiralCheck

/- Substitute the proved, occurrence-labelled exchange for the Plain
   placeholder at the successful FrontEnd interface. -/
namespace Audit.Marked
open LeanBwt Parallel RankGaps Slots Pieces Labelled

theorem sorting {n : ℕ} (L : Fin n → UInt8) :
    Tuple.sort (fun i => (L i).toNat) = Tuple.sort L := by
  suffices lf (fun i => (L i).toNat) = lf L by exact congrArg Equiv.symm this
  ext i
  simp only [lf_val_eq_count,UInt8.toNat_inj,UInt8.lt_iff_toNat_lt]

private theorem lift {n m o : ℕ} (L : Fin n → UInt8) (N : Fin m → ℕ)
    (hn : o < n) (hm : o < m) (len : m = n)
    (align : ∀ (i : ℕ) (a : i < n) (b : i < m), N ⟨i,b⟩ = (L ⟨i,a⟩).toNat) :
    (Decoder.walk N ⟨o,hm⟩).map UInt8.ofNat =
      List.ofFn (fun i : Fin n => L ((Tuple.sort L)^[i.val+1] ⟨o,hn⟩)) := by
  subst m
  rw [show N = fun i => (L i).toNat from funext fun i => align _ i.isLt i.isLt]
  simp [Decoder.walk,sorting,Function.comp_def]

noncomputable def inverse (L : List UInt8) (k o : ℕ) : Except Routes.InvertError (List UInt8) :=
  let xs := L.map UInt8.toNat
  if valid : o < xs.length then
    .ok (((raw xs k o valid).take xs.length).map UInt8.ofNat)
  else .error .badOrigPtr

theorem plain (L : List UInt8) (k o : ℕ) : inverse L k o = Routes.walkPlain L o := by
  rw [Routes.walkPlain_eq_refCheckedInvert]
  by_cases ok : o < L.length
  · have h : o < (L.map UInt8.toNat).length := by simpa using ok
    rw [Routes.refCheckedInvert_eq_refForwardWalk _ ok]
    unfold inverse
    dsimp only
    rw [dite_eq_left h,clipped]
    exact congrArg Except.ok (lift (Routes.colOfList L) _ ok h (List.length_map (f := UInt8.toNat))
      (by intros; simp [Routes.colOfList]))
  · simp [inverse,Routes.refCheckedInvert,ok]

noncomputable def interpret (k : ℕ) (b : FrontEnd.BwtBlockInput) :=
  match inverse b.columnL k b.origPtr with
  | .error _ => Except.error BackEnd.ErrorKind.badOrigPtr
  | .ok raw => BackEnd.finishBlock raw b.blockCrc.toUInt32

theorem block_result (k : ℕ) (b : FrontEnd.BwtBlockInput) :
    interpret k b = Join.finish b := by
  rw [interpret,plain]; rfl

noncomputable def parse (k : ℕ) (d : List UInt8) (p l : ℕ) : Except ErrorKind StreamItem :=
  match FrontEnd.decodeBlockToBwtInput d p l with
  | .error e => .error (Join.front e)
  | .ok (.endOfStream c e) => .ok (.endStream c.toUInt32 e)
  | .ok (.block b) => .ok (.block b.nextBitPos b.blockCrc.toUInt32 (Join.settle (interpret k b)))

theorem agrees (k : ℕ) : parse k = Join.parse := by
  funext d p l
  unfold parse Join.parse
  cases FrontEnd.decodeBlockToBwtInput d p l with
  | error => rfl
  | ok r =>
    cases r with
    | endOfStream => rfl
    | block => simp only [block_result,Join.adapt]

noncomputable def oracle (k : ℕ) : BlockOracle where
  parseAndDecode := parse k
  strict_advance := by rw [agrees]; exact Join.oracle.strict_advance
  block_implies_magic := by rw [agrees]; exact Join.oracle.block_implies_magic
  endStream_implies_magic := by rw [agrees]; exact Join.oracle.endStream_implies_magic

theorem replace (k : ℕ) : oracle k = Join.oracle := by
  unfold oracle
  simp only [agrees]
  rfl

/-- All finite inputs, including failures. A statement relative to the
    published reference functions and their error priority. -/
theorem streams (k : ℕ) (d : List UInt8) (pool : SpecPool (oracle k) d) :
    seqDecodePrefix (oracle k) d = seqDecodePrefix Join.oracle d ∧
    streamFallback (oracle k) d pool =
      ((seqDecodePrefix Join.oracle d).1.flatten,(seqDecodePrefix Join.oracle d).2) := by
  rw [streamFallback_eq_seqDecodePrefix,replace]
  exact ⟨rfl,rfl⟩

end Audit.Marked
#print axioms Audit.Marked.plain
#print axioms Audit.Marked.replace
#print axioms Audit.Marked.streams

namespace Audit.Marked
open LeanBwt RankGaps Slots Pieces Labelled

variable (xs : List ℕ) (k o : ℕ)
open scoped Classical

/-- The published batched stopping rule cannot cross this particular cut. -/
theorem batched :
    Settlement.spiralElimToWidth (count k o xs).m (build (parts xs k o)) (wf xs k o) =
      sealedMap xs k o := Batch.same _ (wf xs k o) (cuts _).1 (cuts _).2

noncomputable def graph (valid : o < xs.length) : Routes.WiredOpenGraph ℕ (count k o xs).m :=
  ⟨next xs k o,edge xs k o,origin xs k o valid⟩

theorem represented (valid : o < xs.length) :
    Nonempty ((graph xs k o valid).Represents (lf xs.get) xs.get (S xs k o) ⟨o,valid⟩) := by
  obtain ⟨x,hx,hr⟩ := Slots.mark xs k o valid
  have orig : x.val = ⟨o,valid⟩ := Fin.ext hx
  rw [←orig]
  exact ⟨Audit.represents _ _ _ _ (wf xs k o) (cuts _).1 (cuts _).2 _ (slot xs k o)
    (fun z => (terminals xs k o z).1) (fun z => (terminals xs k o z).2)
    (strip xs k o) _ x (Fin.ext hr) (scatter xs k o)⟩

theorem repeated (valid : o < xs.length) :
    Routes.repeatDoubling xs.length (graph xs k o valid).markCycleWord =
      (raw xs k o valid).take xs.length := by
  obtain ⟨rep⟩ := represented xs k o valid
  rw [clipped]
  exact rep.markCycleWord_repeat_eq_walk

/-- Execute a complete marked anchor cycle on the constructed permutation.
    Other cycles may exist. The anchors are otherwise arbitrary. -/
theorem anchored (valid : o < xs.length) (A : Set (R xs k o)) [dec : DecidablePred (· ∈ A)]
    (ha : origin xs k o valid ∈ A) :
    let q := Function.minimalPeriod (firstReturn (next xs k o) A) ⟨origin xs k o valid,ha⟩
    CellsLanes.repeatDoubling xs.length (CellsLanes.cycleSegWords
      (next xs k o) (edge xs k o) A (origin xs k o valid) ha q) =
      (raw xs k o valid).take xs.length := by
  obtain ⟨x,hx,hr⟩ := Slots.mark xs k o valid
  have orig : x.val = ⟨o,valid⟩ := Fin.ext hx
  have mark : rank xs k o x = origin xs k o valid := Fin.ext hr
  obtain ⟨τ,eq,read⟩ := stitched (lf xs.get) xs.get (S xs k o) _ (wf xs k o)
    (cuts _).1 (cuts _).2 (rank xs k o) (slot xs k o) (fun z => (terminals xs k o z).1)
    (fun z => (terminals xs k o z).2) (strip xs k o) _ _ (scatter xs k o)
  have e : τ = next xs k o := Equiv.ext eq
  subst τ
  have h : rank xs k o x ∈ A := mark.symm ▸ ha
  have law := @read x A dec h
  rw [clipped]
  rw [orig] at law
  revert ha
  rw [←mark]
  intro ha

  exact law

end Audit.Marked
#print axioms Audit.Marked.batched
#print axioms Audit.Marked.repeated
#print axioms Audit.Marked.anchored
