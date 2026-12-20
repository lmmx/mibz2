import Laws
namespace Decoder
open LeanBwt RankGaps
inductive Producer where
  | capped | split16 | ranks
  deriving Repr, DecidableEq
inductive Consumer where
  | buffered | fused | streamed
  deriving Repr, DecidableEq

-- The constructor interface exports BOTH labelled lists to any continuation.
-- The specification also keeps the uncompressed pieces as a ghost column
-- for the semantic bridge. No claim that the Rust arena implements ofColumn.
abbrev Handoff := List Piece × Arena

def pass (d : Producer) (b : Block) : Except Error Handoff :=
  let ps := match d with
    | .capped => (mtf b).map (split 16 b.primary 0)
    | _ => if b.alphabet.isEmpty then .error .symbol
           else direct b {table := b.alphabet} b.symbols
  ps.map fun xs => (xs, arena (d == .ranks) xs)

theorem pass_eq (d : Producer) (b : Block) : pass d b = pass .capped b := by
  cases d <;> simp only [pass, mtf, splitMTF]
  all_goals split <;> try rfl
  cases front b {table := b.alphabet} b.symbols with
    | error => rfl
    | ok rs => simp [Except.map, show (Producer.capped == Producer.ranks) = false by rfl, arena_eq]

theorem abstract_pass (d : Producer) (b : Block) :
    (pass d b).map (fun z => unpack z.1) = (mtf b).map expand := by
  rw [pass_eq]
  unfold pass
  cases mtf b with
  | error => rfl
  | ok rs => exact congrArg Except.ok (unpack_split ..)

def sink (c : Consumer) (s : State) (p r k n : ℕ) (crc : UInt32) : Result :=
  match c with
  | .buffered => consume crc (read s p r k n)
  | .fused => finish crc (tiled s p r k n).2
  | .streamed => finish crc
      (inlineChase s p ((initial s p r).foldl limited (n,{})) k).2

theorem sink_eq (c : Consumer) (s : State) (p r k n : ℕ) (crc : UInt32) :
    sink c s p r k n crc = consume crc (read s p r k n) := by
  cases c with
  | buffered => rfl
  | fused => exact (par_fused ..).symm
  | streamed => simp only [sink, par_fused, tiled, inline_eq]

noncomputable section
-- Lift both interfaces back into the checked decoder, including errors.
def runRoute (c : Consumer) (target : ℕ) (b : Block) (xs : List ℕ) : Result := by
  classical
  exact if valid : b.primary < xs.length then
    let q : Fin xs.length := ⟨b.primary,valid⟩
    let s := (induce xs.get target).1
    have hs := elimToWidth_represents target (WordIET.ofColumn_represents xs.get)
      (fun _ => WordIET.ofColumn_word_pos xs.get)
    if h : ∃ i : ℕ, ((lf xs.get).symm^[i] q).val < s.totalWidth then
      let p := startRow (lf xs.get) s.totalWidth q h
      let r := startOffset (lf xs.get) s.totalWidth q h
      let hp := (startRow_spec hs.1 q h).1
      sink c s p.val r (readoutTourLength s hs.1.wf hs.2 p.val hp r xs.length)
        xs.length b.expected
    else consume b.expected (walk xs.get q)
  else .error .primary

theorem runRoute_eq (c : Consumer) (t : ℕ) (b : Block) (xs : List ℕ) :
    runRoute c t b xs = downstream true t b xs := by
  unfold runRoute downstream
  split
  · simp only [route, ↓reduceIte, sink_eq]
    split <;> rfl
  · rfl

def program (d : Producer) (c : Consumer) (o : Bool) (t : ℕ) (b : Block) : Result :=
  if o then ((pass d b).map (fun z => unpack z.1)).bind (runRoute c t b)
  else decode false t b

theorem correct (d : Producer) (c : Consumer) (o : Bool) (t : ℕ) (b : Block) :
    program d c o t b = decode o t b := by
  cases o with
  | false => rfl
  | true =>
    simp only [program, ↓reduceIte, abstract_pass, funext (runRoute_eq c t b), decode]
    cases mtf b <;> rfl

-- Count effects are schedules for the laws above. Steps, tour length and
-- spelled length come from Cost.lean. Interface touches extend those
-- observables. They are not hardware events or timing theorems.
structure Work where
  steps : ℕ
  tour : ℕ
  spelled : ℕ
  cap127 : ℕ
  strips : ℕ

def work {n : ℕ} (L : Fin n → ℕ) (t : ℕ) (q : Fin n)
    (h : ∃ k : ℕ, ((lf L).symm^[k] q).val < (induce L t).1.totalWidth) : Work :=
  let s := (induce L t).1
  have hs := elimToWidth_represents t (WordIET.ofColumn_represents L)
    (fun _ => WordIET.ofColumn_word_pos L)
  let p := startRow (lf L) s.totalWidth q h
  let r := startOffset (lf L) s.totalWidth q h
  let hp := (startRow_spec hs.1 q h).1
  let a := count 16 q.val (List.ofFn L)
  ⟨(induce L t).2.steps, readoutTourLength s hs.1.wf hs.2 p.val hp r n,
    spelledLength s p.val r n, a.cap127, a.strips⟩

theorem work_spelled {n : ℕ} (L : Fin n → ℕ) (t : ℕ) (q : Fin n)
    (h : ∃ k : ℕ, ((lf L).symm^[k] q).val < (induce L t).1.totalWidth) :
    (work L t q h).spelled = n := by
  have hs := elimToWidth_represents t (WordIET.ofColumn_represents L)
    (fun _ => WordIET.ofColumn_word_pos L)
  obtain ⟨hp, hr, hq⟩ := startRow_spec hs.1 q h
  exact spelledLength_eq hs.1 hs.2 hp hr hq

structure Traffic where
  steps : ℕ
  visits : ℕ
  bytes : ℕ
  cappedRecords : ℕ
  stripPasses : ℕ
  rowCodes : ℕ
  stagedBytes : ℕ
  deriving DecidableEq, Repr

def traffic (w : Work) (d : Producer) (c : Consumer) : Traffic :=
  ⟨w.steps, w.tour, w.spelled, if d == .capped then w.cap127 else 0,
   if d == .ranks then 0 else 2*w.strips,
   if c == .streamed then 0 else w.tour, if c == .buffered then w.spelled else 0⟩

theorem cost_split (w : Work) (c : Consumer) :
    traffic w .capped c = {traffic w .split16 c with cappedRecords := w.cap127} := rfl
theorem cost_rank (w : Work) (c : Consumer) :
    traffic w .split16 c = {traffic w .ranks c with stripPasses := 2*w.strips} := rfl
theorem cost_fused (w : Work) (d : Producer) :
    traffic w d .buffered = {traffic w d .fused with stagedBytes := w.spelled} := rfl
theorem cost_stream (w : Work) (d : Producer) :
    traffic w d .fused = {traffic w d .streamed with rowCodes := w.tour} := rfl

end
end Decoder
