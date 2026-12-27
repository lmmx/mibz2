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

namespace Audit
open LeanBwt.RankGaps

/-- A nonempty symbol list missing its EOB. The scalar Rust helper
    relies on its caller to rule this out, the abstract front does not. -/
theorem missing_end :
    mtf ⟨[65],[0],100000,0,0⟩ = .error .missingEnd := by rfl

/-- Without alphabet injectivity the MTF output run list need not be
    maximal. At threshold 16 this changes the actual retained set. -/
theorem duplicate_alphabet :
    let rs := [(65,15),(65,2)]
    mtf ⟨[65,65],[0,0,0,0,2,0,3],100000,8,0⟩ = .ok rs ∧
    expand rs = List.replicate 17 65 ∧
    thin (LeanBwt.RankGaps.split 16 8 0 rs) = 17 ∧
    (count 16 8 (expand rs)).m = 1 := by
  exact ⟨rfl,rfl,rfl,rfl⟩

/-- Natural literals can pass the checksum even outside the byte type. -/
theorem wide_literal :
    mtf ⟨[321],[0,2],100000,0,0x81b02d8b⟩ = .ok [(321,1)] ∧
    consume 0x81b02d8b [321] = .ok ([321],0x81b02d8b) := by
  exact ⟨rfl,rfl⟩
end Audit
#print axioms Audit.missing_end
#print axioms Audit.duplicate_alphabet
#print axioms Audit.wide_literal

/- Recover the actual maximal column runs under the alphabet invariant. -/
namespace Audit
open Decoder LeanBwt.RankGaps

private theorem run_head (c w : ℕ) (rs : List Decoder.Run) (pos : 0 < w)
    (norm : runs (expand rs) = rs)
    (diff : ∀ d k ts, rs = (d,k)::ts → c ≠ d) :
    runs (expand ((c,w)::rs)) = (c,w)::rs := by
  induction w with
  | zero => omega
  | succ w ih =>
    change runs (List.replicate (w+1) c ++ expand rs) = _
    rw [List.replicate_succ, List.cons_append, runs, List.foldr_cons]
    by_cases z : w = 0
    · subst w
      unfold runs at norm
      rw [List.replicate_zero, List.nil_append, norm]
      cases rs with
      | nil => rfl
      | cons p ps =>
        obtain ⟨d,k⟩ := p
        simp [diff d k ps rfl]
    · specialize ih (by omega)
      change runs (List.replicate w c ++ expand rs) = _ at ih
      unfold runs at ih
      rw [ih]
      simp

private def Maximal (s : Mtf) (rs : List Decoder.Run) : Prop :=
  runs (expand rs) = rs ∧
    (0 < s.width → ∃ w ts, rs = (s.table.headD 0,w)::ts)

private theorem flushed (s : Mtf) (rs : List Decoder.Run) (norm : runs (expand rs) = rs)
    (diff : ∀ d k ts, rs = (d,k)::ts → s.table.headD 0 ≠ d) :
    Maximal s (flush s ++ rs) := by
  by_cases z : s.width = 0
  · simpa [Maximal, flush, z] using norm
  simp only [flush, ite_eq_right z, List.singleton_append]
  exact ⟨run_head _ _ _ (by omega) norm diff, fun _ => ⟨_,_,rfl⟩⟩

private theorem hd_eq (xs : List ℕ) (h : 0 < xs.length) : xs.headD 0 = xs[0] := by
  cases xs with
  | nil => contradiction
  | cons => rfl

private theorem maximalFront (b : Block) (s : Mtf) (is : List ℕ) (rs : List Decoder.Run)
    (nd : s.table.Nodup) (ok : front b s is = .ok rs) : Maximal s rs := by
  induction is generalizing s rs with
  | nil => cases ok
  | cons i is ih =>
    rw [front] at ok
    cases h : step b s i with
    | fail e => rw [h] at ok; cases ok
    | stop =>
      rw [h] at ok
      cases ok
      simpa using flushed s [] rfl (by simp)
    | more t =>
      rw [h] at ok
      have a := ih t rs
      unfold step at h
      split at h
      · split at h
        · contradiction
        cases h
        have u := a nd ok
        exact ⟨u.1, fun pos => u.2 (by dsimp; omega)⟩
      · repeat' first | contradiction | split at h
    | move t =>
      rw [h] at ok
      have trans : t.table.Nodup ∧ 0 < t.width ∧ s.table.headD 0 ≠ t.table.headD 0 := by
        unfold step at h
        split at h
        · split at h <;> contradiction
        next hi =>
          split at h
          · contradiction
          split at h
          · contradiction
          split at h
          · contradiction
          split at h
          · contradiction
          next c hc =>
            cases h
            obtain ⟨lt,rfl⟩ := List.getElem?_eq_some_iff.mp hc
            have a : 0 < s.table.length := by omega
            refine ⟨(List.getElem_cons_eraseIdx_perm lt).nodup_iff.mpr nd, Nat.one_pos, ?_⟩
            change s.table.headD 0 ≠ s.table[i-1]
            rw [hd_eq _ a]
            intro e
            have := nd.getElem_inj_iff.mp e
            omega
      change Except.map (flush s ++ ·) (front b t is) = .ok rs at ok
      cases tail : front b t is with
      | error => rw [tail] at ok; cases ok
      | ok tailRs =>
        rw [tail] at ok
        cases ok
        have a := ih t tailRs trans.1 tail
        apply flushed s tailRs a.1
        obtain ⟨w,ts,eq⟩ := a.2 trans.2.1
        intro d k rest e
        rw [eq] at e
        cases e
        exact trans.2.2

theorem maximal (b : Block) (rs : List Decoder.Run) (nd : b.alphabet.Nodup)
    (ok : mtf b = .ok rs) : runs (expand rs) = rs := by
  unfold mtf at ok
  split at ok
  · cases ok
  exact (maximalFront b _ _ _ nd ok).1
end Audit
#print axioms Audit.maximal

namespace Audit
open Decoder LeanBwt.RankGaps

/-- The producer really uses the split of the expanded column's maximal
    runs for any distinct alphabet. Hence admission and fifo apply. -/
theorem prepared (d : Producer) (b : Block) (rs : List Decoder.Run)
    (nd : b.alphabet.Nodup) (ok : mtf b = .ok rs) :
    prepare d b = .ok (LeanBwt.RankGaps.split 16 b.primary 0 (runs (expand rs))) := by
  rw [prepare_eq, ok, maximal b rs nd ok]
  rfl
end Audit
#print axioms Audit.prepared

namespace Audit
open LeanBwt (lf)

/-- Cut after n inverse bytes, before RLE1. The pointwise premise is
    exactly open_read instantiated with π = lf and the retained primary.
    Nothing is required about an unused suffix of the spelling. -/
theorem from_read (d : Producer) (c : Consumer) (o : Bool) (target : ℕ)
    (b : Block) (rs : List Decoder.Run) (ok : mtf b = .ok rs)
    (hp : b.primary < (expand rs).length) (raw : List ℕ)
    (read : ∀ i : Fin (expand rs).length, raw[i.val]? = some
      ((expand rs).get ((lf (expand rs).get).symm^[i.val+1] ⟨b.primary,hp⟩))) :
    consume b.expected (raw.take (expand rs).length) = program d c o target b := by
  have clip : raw.take (expand rs).length = walk (expand rs).get ⟨b.primary,hp⟩ := by
    apply List.ext_getElem?
    intro i
    rw [List.getElem?_take, walk, List.getElem?_ofFn]
    by_cases hi : i < (expand rs).length
    · rw [ite_eq_left hi, dite_eq_left hi]
      exact read ⟨i,hi⟩
    · simp [hi]
  rw [program_spec, ok, clip, settlement]
  simp only [Except.bind, dite_eq_left hp]
end Audit
#print axioms Audit.from_read
