import Program

open Decoder

-- A finite ground instance of equality saturation. Expand context variables
-- in Lean, so no matcher or side-condition oracle is trusted by the search.
abbrev Term := Producer × Consumer

def readsLike (a b : Term) : Prop :=
  ∀ o t x, program a.1 a.2 o t x = program b.1 b.2 o t x

theorem viaSpec (a b : Term) : readsLike a b := by
  intro o t x
  rw [correct, correct]

structure Edge where
  name : String
  src : Term
  dst : Term
  proof : readsLike src dst
  restore : Work → Traffic → Traffic
  counts : ∀ w, traffic w src.1 src.2 = restore w (traffic w dst.1 dst.2)

def atConsumer (c : Consumer) : List Edge :=
  [⟨"splitMTF", (.capped,c), (.split16,c), viaSpec _ _,
    fun w a => {a with cappedRecords := w.cap127, stripPasses := w.strips},
    fun w => cost_split w c⟩,
   ⟨"retained", (.split16,c), (.ranks,c), viaSpec _ _,
    fun w a => {a with stripPasses := 2*w.strips}, fun w => cost_rank w c⟩,
   ⟨"retainedAtPass1", (.capped,c), (.cappedRanks,c), viaSpec _ _,
    fun w a => {a with stripPasses := w.strips}, fun w => cost_cappedRank w c⟩,
   ⟨"splitAfterRank", (.cappedRanks,c), (.ranks,c), viaSpec _ _,
    fun w a => {a with cappedRecords := w.cap127}, fun w => cost_splitAfterRank w c⟩]

def atProducer (d : Producer) : List Edge :=
  [⟨"par_fused", (d,.buffered), (d,.fused), viaSpec _ _,
    fun w a => {a with stagedBytes := w.spelled}, fun w => cost_fused w d⟩,
   ⟨"inline_eq", (d,.fused), (d,.streamed), viaSpec _ _,
    fun w a => {a with rowCodes := w.tour}, fun w => cost_stream w d⟩]

def edges := [.buffered, .fused, .streamed].flatMap atConsumer ++
  [.capped, .split16, .ranks, .cappedRanks].flatMap atProducer

def tag (a : Term) : String :=
  let p := match a.1 with
    | .capped => "cap"
    | .split16 => "split"
    | .ranks => "rank"
    | .cappedRanks => "capRank"
  let c := match a.2 with
    | .buffered => "buffer"
    | .fused => "tile"
    | .streamed => "inline"
  p ++ "/" ++ c

def render (w : Work) (a : Term) : String :=
  let x := traffic w a.1 a.2
  String.intercalate "," [tag a, toString x.steps, toString x.visits, toString x.bytes,
    toString x.cappedRecords, toString x.stripPasses, toString x.rowCodes, toString x.stagedBytes]

def main (args : List String) : IO Unit := do
  let [steps, tour, emitted, cap, strips] := args.filterMap String.toNat?
    | throw (IO.userError "expected steps tour spelled cap127 strips")
  let w : Work := ⟨steps, tour, emitted, cap, strips⟩
  for e in edges do
    IO.println (e.name ++ " " ++ render w e.src ++ " " ++ render w e.dst)

#print axioms edges
#print axioms Decoder.correct
