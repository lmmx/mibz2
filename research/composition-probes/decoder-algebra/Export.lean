import PaidPairs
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

namespace Paid
open Decoder.FlatPairs

-- A single eager baseline for all three threshold bills. A symbolic
-- induction gives one such profile. A measured aggregate is also
-- accepted after checking the same accounting hypotheses.
structure Profile where
  bill : Cut → Bill
  shared : ∀ c, (bill c).eager = (bill .k33).eager
  valid : ∀ c, (bill c).emitted + (bill c).deferred = (bill c).eager

def fromState (s : State) (wf : s.WellFormed) (target : ℕ) : Profile :=
  ⟨fun c => (result (threshold c) target s).2,
    fun _ => same_base _ _ target s wf, fun _ => (paid _ target s wf).2.1⟩

abbrev Choice := Term × Option Cut
abbrev Expense := Traffic × Bytes

def charge (p : Profile) : Option Cut → Bytes
  | none => (p.bill .k33).eagerCharge
  | some c => (p.bill c).charge

def tally (w : Work) (p : Profile) (t : Choice) : Expense :=
  (traffic w t.1.1 t.1.2, charge p t.2)

-- Undo the pair rewrite on measured logical traffic. Recover the eager
-- payload from the paid payload, including the copies at assignment.
def undo (b : Bill) (x : Bytes) : Bytes :=
  {payload := x.payload + b.deferred - b.sealed}

theorem undo_charge (p : Profile) (c : Cut) :
    charge p none = undo (p.bill c) (charge p (some c)) := by
  have h := balance _ (p.valid c)
  simp only [charge, undo, h, Bill.eagerCharge, Nat.add_sub_cancel, p.shared c]

noncomputable def run (a : Choice) := pipeline a.2 a.1.1 a.1.2

structure Law where
  name : String
  src : Choice
  dst : Choice
  proof : ∀ o t x, run src o t x = run dst o t x
  restore : Work → Profile → Expense → Expense
  counts : ∀ w p, tally w p src = restore w p (tally w p dst)

def lift (c : Option Cut) (e : Edge) : Law :=
  ⟨e.name, (e.src, c), (e.dst, c), by
     intro o t x
     simp only [run, pipeline_eq]
     exact e.proof o t x,
   fun w _ y => (e.restore w y.1, y.2),
   fun w _ => Prod.ext (e.counts w) rfl⟩

def pair (t : Term) (c : Cut) : Law :=
  ⟨"twoFlat" ++ toString (threshold c), (t, none), (t, some c), by
     intro o target b
     simp only [run, pipeline_eq],
   fun _ p y => (y.1, undo (p.bill c) y.2),
   fun _ p => Prod.ext rfl (undo_charge p c)⟩

def terms : List Term := [.capped, .split16, .ranks, .cappedRanks].flatMap fun d =>
  [.buffered, .fused, .streamed, .permuted, .lanes].map fun c => (d,c)
def cuts : List Cut := [.k17, .k33, .k65]
def laws := (none :: cuts.map some).flatMap (fun c => edges.map (lift c)) ++
  terms.flatMap (fun a => cuts.map (pair a))

-- Every old term has a one-step extension at every finite cutoff.
theorem cover (d : Producer) (c : Consumer) (k : Cut) :
    ∃ e ∈ laws, e.src = ((d,c), none) ∧ e.dst = ((d,c), some k) := by
  have ht : (d,c) ∈ terms := by cases d <;> cases c <;> decide
  have hc : k ∈ cuts := by cases k <;> decide
  exact ⟨pair (d,c) k,
    List.mem_append_right _ (List.mem_flatMap.mpr ⟨_, ht, List.mem_map.mpr ⟨_, hc, rfl⟩⟩),
    rfl, rfl⟩

def showChoice (w : Work) (p : Profile) (t : Choice) : String :=
  let base := render w t.1
  let s := match t.2 with
    | none => base
    | some k =>
      let n := toString (threshold k)
      (base.replace (tag t.1 ++ ",") (tag t.1 ++ "/P" ++ n ++ ",")).replace
        ".induce." (".pair" ++ n ++ ".")
  let x := charge p t.2
  String.intercalate "," [s, toString x.payload, toString x.tableReads, toString x.tableWrites,
    toString x.nodeReads, toString x.nodeWrites]

def parseBill (xs : List ℕ) : Option Bill :=
  match xs with
  | [a,b,c,d,e,f,g,h,i] => some ⟨a,b,c,d,e,f,g,h,i⟩
  | _ => none

def readProfile (xs : List ℕ) : Option Profile := do
  let a ← parseBill (xs.take 9)
  let b ← parseBill ((xs.drop 9).take 9)
  let c ← parseBill (xs.drop 18)
  if h : a.eager = b.eager ∧ c.eager = b.eager ∧
      a.emitted + a.deferred = a.eager ∧ b.emitted + b.deferred = b.eager ∧
      c.emitted + c.deferred = c.eager then
    return ⟨fun k => match k with | .k17 => a | .k33 => b | .k65 => c,
      by intro k; cases k; exact h.1; rfl; exact h.2.1,
      by intro k; cases k; exact h.2.2.1; exact h.2.2.2.1; exact h.2.2.2.2⟩
  else none

end Paid

def main (args : List String) : IO Unit := do
  let some (steps :: tour :: emitted :: cap :: strips :: width :: openBlocks :: bills) :=
    args.mapM String.toNat?
    | throw (IO.userError "expected steps tour spelled cap127 strips width openBlocks [3 bills]")
  let w : Work := ⟨steps, tour, emitted, cap, strips, width, openBlocks⟩
  if bills.isEmpty then
    for e in edges do
      IO.println (e.name ++ " " ++ render w e.src ++ " " ++ render w e.dst)
  else
    let some p := Paid.readProfile bills | throw (IO.userError "missing or inconsistent pair bills")
    for e in Paid.laws do
      IO.println (e.name ++ " " ++ Paid.showChoice w p e.src ++ " " ++ Paid.showChoice w p e.dst)

#print axioms Paid.laws
#print axioms Paid.cover
#print axioms Paid.fromState
#print axioms Decoder.FlatPairs.scan_ok
#print axioms Decoder.FlatPairs.order
#print axioms Decoder.FlatPairs.same_base
#print axioms Decoder.FlatPairs.paid
#print axioms Decoder.FlatPairs.through_crc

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
