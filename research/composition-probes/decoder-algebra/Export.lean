import FlatPairs
import TapeAudit
import Refinements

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
  [⟨"renumber", (d,.permuted), (d,.buffered), viaSpec _ _,
    fun w a => {a with conjugated := w.width}, fun w => cost_permute w d⟩,
   ⟨"par_fused", (d,.buffered), (d,.fused), viaSpec _ _,
    fun w a => {a with stagedBytes := w.spelled}, fun w => cost_fused w d⟩,
   ⟨"inline_eq", (d,.fused), (d,.streamed), viaSpec _ _,
    fun w a => {a with rowCodes := w.tour}, fun w => cost_stream w d⟩,
   ⟨"lane_law", (d,.fused), (d,.lanes), viaSpec _ _,
    fun w a => {a with rowCodes := w.tour, laneJoins := 0, laneRaw := 0},
    fun w => by rw [cost_lanes]; rfl⟩]

def edges := [.buffered, .fused, .streamed, .permuted, .lanes].flatMap atConsumer ++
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
    | .permuted => "permute"
    | .lanes => "lanes"
    | .streamed => "inline"
  p ++ "/" ++ c

-- Prefixes are sorted by their interface. Non-Open always uses the same
-- checked walk. The Open orbit guard and initial suffix are inside readout.
def syntaxOf (a : Term) : String :=
  let front := match a.1 with
    | .capped | .cappedRanks => "mtf.cap127.merge.split16"
    | .split16 | .ranks => "issue16"
  let orders := match a.1 with
    | .capped | .split16 => "absolute"
    | .ranks | .cappedRanks => "retained"
  let back := match a.2 with
    | .buffered => "chase.spell.settle"
    | .fused => "chase.tiledSettle"
    | .permuted => "renumberRead"
    | .lanes => "orderedLaneSettle"
    | .streamed => "inlineSettle"
  String.intercalate "." ["symbols", front, orders, "induce", "wire", back,
    "checkCRC", "orCheckedWalk"]

def render (w : Work) (a : Term) : String :=
  let x := traffic w a.1 a.2
  String.intercalate "," [tag a, syntaxOf a, toString x.steps, toString x.visits, toString x.bytes,
    toString x.cappedRecords, toString x.stripPasses, toString x.rowCodes, toString x.stagedBytes, toString x.conjugated, toString x.laneJoins, toString x.laneRaw]

def main (args : List String) : IO Unit := do
  let [steps, tour, emitted, cap, strips, width, openBlocks] := args.filterMap String.toNat?
    | throw (IO.userError "expected steps tour spelled cap127 strips width openBlocks")
  let w : Work := ⟨steps, tour, emitted, cap, strips, width, openBlocks⟩
  for e in edges do
    IO.println (e.name ++ " " ++ render w e.src ++ " " ++ render w e.dst)

-- Check finite coverage independently of the external extractor. There's
-- a path of length at most four from the specification to each member.
def grow (xs : List Term) := (xs ++ edges.filterMap fun e =>
  if xs.contains e.src then some e.dst else if xs.contains e.dst then some e.src else none).eraseDups

def closure := grow (grow (grow (grow [(.capped, .buffered)])))

theorem exhaustive (d : Producer) (c : Consumer) : (d,c) ∈ closure := by
  cases d <;> cases c <;> decide

#print axioms Decoder.Lane.clipped_bytes
#print axioms Decoder.Lane.full_not_clipped
#print axioms Decoder.Lane.follower_law
#print axioms Decoder.Lane.lane_law
#print axioms Decoder.Lane.joins96
#print axioms Decoder.Lane.pooled
#print axioms Decoder.Lane.slot_order
#print axioms Decoder.laneQuotient
#print axioms Decoder.Lane.bytes_coarsest
#print axioms Decoder.Lane.fresh_insufficient
#print axioms Decoder.Lane.order_matters
#print axioms Decoder.Lane.stitch_eq
#print axioms Decoder.Lane.glue_eq
#print axioms Decoder.Lane.cut_sound
#print axioms Decoder.FlatPairs.four
#print axioms Decoder.FlatPairs.audit
#print axioms Decoder.FlatPairs.seal_view
#print axioms Decoder.TapeAudit.immediate
#print axioms Decoder.TapeAudit.trace_bound
#print axioms Decoder.TapeAudit.overwritten_live
#print axioms Decoder.TapeAudit.map_not_observable
#print axioms Decoder.renumber
#print axioms Decoder.packet_charge
#print axioms Decoder.domain_fold
#print axioms Decoder.view_sink
#print axioms Decoder.coalesce
#print axioms Decoder.tape_read
#print axioms Decoder.mergeCodes
#print axioms LeanBwt.Observability.mtf_list_rigid
#print axioms LeanBwt.Observability.bwt_pair_injective
#print axioms LeanBwt.Observability.dropped_zero_gaps_not_sound
#print axioms LeanBwt.Observability.preRLE1_strictly_finer_than_postRLE1
#print axioms Decoder.payload
#print axioms exhaustive
#print axioms Decoder.stream_split
#print axioms edges
#print axioms Decoder.correct
