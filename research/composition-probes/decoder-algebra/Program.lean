import GraphView
import Lanes
namespace Decoder
open LeanBwt RankGaps
inductive Producer where
  | capped | split16 | ranks | cappedRanks
  deriving Repr, DecidableEq
inductive Consumer where
  | buffered | fused | streamed | permuted | lanes
  deriving Repr, DecidableEq

-- The constructor interface exports BOTH labelled lists to any continuation.
-- The specification also keeps the uncompressed pieces as a ghost column
-- for the semantic bridge. No claim that the Rust arena implements ofColumn.
abbrev Handoff := List Piece × Arena

-- One packet per maximal run. The partition into packets is a ghost
-- boundary (CAP continuations are adjacent). A final full packet has
-- width 127, not an extra zero record.
def chunks (w : ℕ) : List ℕ :=
  List.replicate (w / 127) 127 ++ (if w % 127 = 0 then [] else [w % 127])

theorem chunk_length (w : ℕ) : (chunks w).length = (w+126)/127 := by
  unfold chunks
  split <;> simp <;> omega

theorem chunk_sum (w : ℕ) : (chunks w).sum = w := by
  unfold chunks
  split <;> simp [List.sum_replicate] <;> omega

def packet (r : Run) := (r.1, chunks r.2)
def mergePacket (r : ℕ × List ℕ) : Run := (r.1, r.2.sum)
theorem packets (rs : List Run) : (rs.map packet).map mergePacket = rs := by
  induction rs with
  | nil => rfl
  | cons r rs ih => simp only [List.map_cons, ih]; simp [mergePacket, packet, chunk_sum]

def prepare (d : Producer) (b : Block) : Except Error (List Piece) :=
  match d with
  | .capped | .cappedRanks => (mtf b).map fun rs =>
      split 16 b.primary 0 ((rs.map packet).map mergePacket)
  | _ => if b.alphabet.isEmpty then .error .symbol
         else direct b {table := b.alphabet} b.symbols

def pass (d : Producer) (b : Block) : Except Error Handoff :=
  (prepare d b).map fun xs => (xs, arena (d == .ranks || d == .cappedRanks) xs)

theorem prepare_eq (d : Producer) (b : Block) :
    prepare d b = (mtf b).map (split 16 b.primary 0) := by
  cases d <;> simp only [prepare, packets, mtf, splitMTF]
  all_goals split <;> rfl

theorem pass_eq (d : Producer) (b : Block) : pass d b = pass .capped b := by
  simp only [pass, prepare_eq]
  have a (u : Bool) (xs : List Piece) : arena u xs = arena true xs := by
    cases u
    · exact arena_eq _
    · rfl
  exact congrArg (fun f => Except.map f ((mtf b).map (split 16 b.primary 0)))
    (funext fun xs => Prod.ext rfl ((a _ xs).trans (a _ xs).symm))

theorem abstract_pass (d : Producer) (b : Block) :
    (pass d b).map (fun z => unpack z.1) = (mtf b).map expand := by
  rw [pass_eq]
  simp only [pass, prepare_eq]
  cases mtf b with
  | error => rfl
  | ok rs => exact congrArg Except.ok (unpack_split ..)

def sink (c : Consumer) (s : State) (p r k n : ℕ) (crc : UInt32) : Result :=
  match c with
  | .buffered | .permuted => consume crc (read s p r k n)
  | .fused => finish crc (tiled s p r k n).2
  | .lanes => Lane.sink s p r k n crc
  | .streamed => finish crc
      (inlineChase s p ((initial s p r).foldl limited (n,{})) k).2

theorem sink_eq (c : Consumer) (s : State) (p r k n : ℕ) (crc : UInt32) :
    sink c s p r k n crc = consume crc (read s p r k n) := by
  cases c with
  | buffered | permuted => rfl
  | fused => exact (par_fused ..).symm
  | lanes => exact Lane.sink_eq ..
  | streamed => simp only [sink, par_fused, tiled, inline_eq]

-- A separate representation choice with a well-formedness guard.
-- Renumbering is a loss control. The graph still has every original row.
def checkedSink (c : Consumer) (s : State) (wf : s.WellFormed)
    (hw : ∀ a ∈ s.top, 0 < (s.word a).length) (p : Fin s.totalWidth)
    (r n : ℕ) (crc : UInt32) : Result :=
  if c = .permuted then
    consume crc (Observability.orbitOutput
      (Observability.conjGraph Fin.revPerm (graph s wf p r)) n)
  else sink c s p.val r (readoutTourLength s wf hw p.val p.isLt r n) n crc

theorem checkedSink_eq (c : Consumer) (s : State) (wf : s.WellFormed)
    (hw : ∀ a ∈ s.top, 0 < (s.word a).length) (p : Fin s.totalWidth)
    (r n : ℕ) (crc : UInt32) (hr : r ≤ (s.wordAt p.val).length) :
    checkedSink c s wf hw p r n crc =
    consume crc (read s p.val r (readoutTourLength s wf hw p.val p.isLt r n) n) := by
  unfold checkedSink
  split
  · rw [renumber, tourReadout_eq_take_tourLength _ wf hw p.isLt hr]
    unfold read initial
    rw [spell_chase]
  · exact sink_eq ..

noncomputable section
-- Lift both interfaces back into the checked decoder, including errors.
-- A checked induction implementation may change the representation
-- internally. Its abstraction at wiring supplies the same state.
abbrev Inductor := (xs : List ℕ) → (t : ℕ) → {s : State // s = (induce xs.get t).1}

def eager : Inductor := fun xs t => ⟨(induce xs.get t).1, rfl⟩

theorem inductor_eq (engine : Inductor) : engine = eager := by
  funext xs t
  exact Subtype.ext (engine xs t).property

def runWith (engine : Inductor) (c : Consumer) (target : ℕ) (b : Block) (xs : List ℕ) : Result := by
  classical
  exact if valid : b.primary < xs.length then
    let q : Fin xs.length := ⟨b.primary,valid⟩
    let s := (engine xs target).val
    have hs : s.Represents (lf xs.get) xs.get ∧ ∀ i ∈ s.top, 0 < (s.word i).length := by
      dsimp only [s]
      rw [(engine xs target).property]
      exact elimToWidth_represents target (WordIET.ofColumn_represents xs.get)
        (fun _ => WordIET.ofColumn_word_pos xs.get)
    if h : ∃ i : ℕ, ((lf xs.get).symm^[i] q).val < s.totalWidth then
      let p := startRow (lf xs.get) s.totalWidth q h
      let r := startOffset (lf xs.get) s.totalWidth q h
      let hp := (startRow_spec hs.1 q h).1
      checkedSink c s hs.1.wf hs.2 ⟨p.val,hp⟩ r xs.length b.expected
    else consume b.expected (walk xs.get q)
  else .error .primary

def runRoute := runWith eager

theorem runRoute_eq (c : Consumer) (t : ℕ) (b : Block) (xs : List ℕ) :
    runRoute c t b xs = downstream true t b xs := by
  unfold runRoute runWith eager downstream
  split
  · simp only [route, ↓reduceIte]
    split
    · rename_i h
      apply checkedSink_eq
      exact (startRow_spec (elimToWidth_represents t (WordIET.ofColumn_represents xs.get)
        (fun _ => WordIET.ofColumn_word_pos xs.get)).1 _ h).2.1.le
    · rfl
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
  width : ℕ
  openBlocks : ℕ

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
    spelledLength s p.val r n, a.cap127, a.strips, s.totalWidth, 1⟩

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
  conjugated : ℕ
  laneJoins : ℕ
  laneRaw : ℕ
  deriving DecidableEq, Repr

def traffic (w : Work) (d : Producer) (c : Consumer) : Traffic :=
  ⟨w.steps, w.tour, w.spelled, if d == .capped || d == .cappedRanks then w.cap127 else 0,
   (match d with | .capped => w.strips | .split16 => 2*w.strips | _ => 0),
   if c == .streamed || c == .lanes then 0 else w.tour, if c == .buffered || c == .permuted then w.spelled else 0,
   if c == .permuted then w.width else 0, if c == .lanes then 96*w.openBlocks else 0,
   if c == .lanes then w.spelled else 0⟩

theorem cost_split (w : Work) (c : Consumer) :
    traffic w .capped c = {traffic w .split16 c with cappedRecords := w.cap127, stripPasses := w.strips} := rfl
theorem cost_cappedRank (w : Work) (c : Consumer) :
    traffic w .capped c = {traffic w .cappedRanks c with stripPasses := w.strips} := rfl
theorem cost_splitAfterRank (w : Work) (c : Consumer) :
    traffic w .cappedRanks c = {traffic w .ranks c with cappedRecords := w.cap127} := rfl
theorem cost_rank (w : Work) (c : Consumer) :
    traffic w .split16 c = {traffic w .ranks c with stripPasses := 2*w.strips} := rfl
theorem cost_permute (w : Work) (d : Producer) :
    traffic w d .permuted = {traffic w d .buffered with conjugated := w.width} := rfl
theorem cost_fused (w : Work) (d : Producer) :
    traffic w d .buffered = {traffic w d .fused with stagedBytes := w.spelled} := rfl
theorem cost_stream (w : Work) (d : Producer) :
    traffic w d .fused = {traffic w d .streamed with rowCodes := w.tour} := rfl

theorem cost_lanes (w : Work) (d : Producer) :
    traffic w d .lanes =
      {traffic w d .fused with rowCodes := 0, laneJoins := 96*w.openBlocks, laneRaw := w.spelled} := rfl

end
end Decoder
