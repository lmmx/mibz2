# Decoder algebra, 20 December 2026

## Entry and frozen comparison

Acquired decoder-composition--decoder-algebra on 0d7c670ecc10a750bbc5dc58b1eb51f91f79cbbe.
The investigation lives under research/composition-probes/decoder-algebra.
Rust 1.99.1 verified. Lean v4.37.1 cache and baseline build pending.
Stop if that proof gate is blocked. Budget ends 21 December at 15:52 UTC.

Can proved compositions recover the known wins and reduce paid i9-10900K
Wikidata x4 wall towards 83.88 ms? Calibrate spell/settle, split queues,
retained ranks, non-Open waste and add-ons before searching. Preserve output,
CRC and errors. Charge construction, traffic, consumption, fallback and
overlap against the actual parent. Only a new paper saving of at least 3%
can advance to 233/233 validation, prototype and recipe. No production edits
or physical runs under this investigation.

Read atlas work at 41c34c32e, mathematical sourcing at 2bcd463b3 and the
available big-leap journal (19 December, 5a96151f0). Avoid their kernels.
Import landed Observability laws without duplicating the quotient proofs.

## Setup

Cache get decompressed 9,211 files. The baseline lake build completed 1,869
jobs with no proof holes. The newly landed #3811 supplies fallback pricing.
Keep Lean files under the acquired path and check them in the existing Lake
environment. No changes to shared library roots.

## 1. Specification

Decoder.lean checks with warnings fatal. The common input is a block of
Huffman symbols through EOB with its alphabet, length limit, primary and
expected CRC. MTF/RLE2 produces runs. Pass 1 uses WordIET.ofColumn, induction
uses elimToWidth, links use flip.eval and the finite chase uses readoutTourLength.
The initial suffix and final take matter. The proof composes the existing
representation, start-row, tour-length, walk and BWT theorems. A missed orbit
takes the plain walk. Both routes feed the same streaming RLE1 and CRC-32/BZIP2
sink, including an unfinished-count error. decode_eq includes errors.

Scope is one non-randomized block with a valid header and alphabet. This is
a specification of inverse semantics, not a verification of Rust, the router,
header parsing or buffer bounds. Prefix elimination and production thin-row
selection have different step counts. Keep measured production counts separate.

## 2. Laws

Laws.lean and Program.lean pass with warnings fatal. Fold fusion, sharing,
ordered append, independent counter reordering and refinement are schemas.
Only instantiated, checked equalities enter extraction. splitMTF pushes the
primary-aware split through each move, including zero-width starts and the
last pending run. unpack_split proves the byte abstraction. pass_eq uses the
existing arena_eq for both orders. par_fused transports a bounded settlement
fold through the word list. correct lifts each combination to the checked
block result, even on errors. No claim about scheduling parallel lanes.

Cost.lean counts steps, tour visits and spelled length. They stay invariant
under these interface laws. work_spelled proves the length at the actual
induced state. Traffic records additional logical materializations, with
separate equations for capped records, two absolute strip passes, staged
bytes and row codes. No law proves a cycle saving. These are logical events,
not cache misses. The arena is an exported interface, the ghost column is
used to interpret it, and the existing proof covers both labelled lists.
A Rust arena-to-WordIET simulation remains outside this specification.

## 3. Calibration before extraction

calibrate.py joined both censuses by block ID. All 233 agree on widths,
visits, emitted bytes, strips, capped records and node counts. The x1 ledger
has 2,668,970 steps, 26,567,581 visits and 209,697,662 spelled bytes.
The production removed_sum convention includes sealing and is not the
abstract prefix-width subtraction. No inferred reduction in steps.

* spell_chase → clip → join → stream_spell removes one full intermediate
  of 209,697,662 bytes. #3762 direct → par_fused measured 182.53 → 109.08 ms,
  model 193.56 → 110.04. This comparison includes buffer reuse, scheduling
  and page effects. The law proves the worker transformation only.
* issue_append → splitMTF → unpack_split replaces 16,320,934 CAP records
  (1,179,332 continuations) by 14,386,594 thin runs and 755,021 corrected
  strips. #3800 measured 102.4245 → 101.5305 ms. #3811's fitted replay
  yields 101.7142, including 150 wasted calls and 0.190 ms fallback waste.
  No L2 bonus. The runs guardrail predicts +4.24%, measured +14.59%
  paired, 0/1 Open. Preserve STOP. Fitted replay is not held-out validation.
* arena_eq → pass_eq removes 1,510,042 absolute-strip pass visits.
  The independent rank-gap ns/strip forecast rebased to the #3786 paired
  parent gives 98.614 → 95.063, observed 94.494 (KEEP). Same split SHA,
  different harness from #3800. Never subtract their absolute medians.
* C3's four-byte spans grow the queue by 4,411,214 bytes before expansion.
  A conjugation add-on costs +52.05 ms even granting free chase in plan.py.
  These price loss controls, not candidate admissions.

Exact pins and all six corpus replays are in calibration.json.

## 4. Search

The finite ground term algebra has four front/arena compositions and three
readout compositions. Lean specializes contextual equalities before search.
Twenty bidirectional edges saturate to twelve whole terms. Both exported
edges and block correctness depend only on propext, Classical.choice and
Quot.sound. Capped packets now have an explicit chunk count and inverse.
A previously hidden crossover applies arena_eq at ordinary Pass 1, where
src/open.rs Pass::piece already sees m and thin[a]. This skips the absolute
index while retaining CAP and OutQ. It has no split finishing pass to remove.

The additive minimum is rank/inline. Repricing all members with plan.py
restores rank/tile to first. On the #3786 default feature parent the new
capRank/tile is projected at 96.067 ms versus 94.494. On its direct
non-split #3800 parent it is 99.736 versus 102.4245, short of 99.352 even
granting the entire index and build transfer with no added cost. No gate
crossing. Ground trace, forecast and evidence limitations to follow.

## 4b. Search coverage and robustness

The e-graph factors the twenty ground certificates into four local equations
by removing unchanged contexts. Hash-consing and congruence closure yield
17 enodes in 13 classes. Extraction from every seed gives the same 12
members as proof replay. The Lean exhaustive theorem checks coverage of
every typed front/back pair. Missing contexts and inconsistent counts fail
closed. Six unit tests and all three cost-map suites passed. Stream.lean
also checks a product fold with metered visits and ordered block splitting,
including the combined CRC. Removing the pairing's second traversal still
pays both updates.

At the #3786 split parent, stage-separated retained construction with the
overlap term predicts 95.646 ms (0.583 penalty). The 95.063 calibration
above transports the original single fixed charge. The new capped variant
also misses on JCC32, 100.534 vs 99.699 required. Even perfectly skipping
all predicted non-Open split waste saves just 0.190 ms on Wikidata.

Read the new big-leaps journal at 683681f10. Its L06 uses per-lane CRCs,
which a serial fold cannot express. Read backward-observability at 58ec931e9.
It has a census and proof plan, no importable Lean module at this pin. Keep
the distinction between induction-only and joint wiring observations.

## 4c. Observability integration

The parallel checkpoint 311fc159ba95b5a3639de98bd0ca64917fc31672 published
six modules, imported and checked without changing their tree. check.sh
prefers landed local sources and otherwise compiles that exact pin in
scratch. Audit.payload closes the valid-payload theorem. The adapters in
GraphView.lean and Refinements.lean link the real inverse IET permutation,
tour, bounded initial suffix, packet counts and settlement to those laws.
Rigidity at B1/B2 and the dropped-zero witness at B3 restrict rewriting.
The induction-only domain fold cannot erase the queues required by Wiring.
B4 band membership preservation needs a producer of coherent bands.
B6 code merging needs the existing concatenated dictionary word. B7's
fresh-state collision fails with a pending count. No unproved substitution.

B5 renumbering now participates in saturation as a buffered loss control.
Five local laws, 28 ground equalities, 18 enodes in 13 classes, 16 full
programs, unchanged best. An arbitrary permutation is legal. The exported
instance reverses row labels. Its price models a generic materialized
conjugation, not an optimized reverse loop. The 6cad4b61 B3-fuse proposal
belongs to the parallel investigation. A domain-only observation is
insufficient to admit its entire joint constructor here.

The method reading the counters in §4 is Pass::piece, using
the First struct. StripState::push_strip also sees the same-byte thin count.

## 5. Output and frontier disposition

[Ranked list, law paths, prices, deletions, additions, fallback and proof scope](../../research/composition-probes/decoder-algebra/README.md).
The cheapest extracted term is the existing opt-in A1 parent, 94.494 ms
measured (8.877 GB/s). The closest new term is capRank/tile. It loses
1.573 ms to A1 and misses its own unsplit parent gate by 0.384 ms even
using an optimistic transfer. No new 3% winner. Preserve the parallel
investigation's B3 lead and its own gate. No prototype, queue or adoption.

The 10.614 ms remaining gap needs work beyond this finite law set. In
particular, a joint constructor proof must supply the thin wiring order
without paying another traversal. A lane-preserving chase fusion needs an
ordered settlement-state composition and lane price. Neither follows from
the serial fold. The 16-term coverage theorem makes no optimality claim
outside these alternatives.

## 6. Ordered lane settlement, second investigation

Acquired decoder-composition--ordered-lane-settlement on
58dfb8f7e938902d1ef8ef88a8b1db47ab62d562. Read the backward-observability
journal and all six proofs on 64da1032e47e4a506b9e5410a3fccf7b06937072.
Tree c26cfdf9275a415c6f546c289b2c3041bdc937f1 matches the import.
Leave B3 to that investigation. Review B4 independently. Big-leaps L06
and L06-R priced direct emission and ring stitching. Here the object is
the exact action of a lane entered in an unknown RLE1 state, with
a synchronizing prefix, independent tail and ordered CRC transport.

### Freeze before data

Parent b607368cb83d9449b9428da01ed86b6e6b2c4481 (#3786 A1, Rust 1.99.1,
par-fused,worker-kernel-stack,split-flatq,retained-ranks), measured default
94.494 ms at ten threads on i9-10900K, Wikidata ×4, gate 91.65918 ms.
No new target timing. Baseline library and price map 58dfb8f7e. Lake cache
and build passed. Budget through 21 December 16:50 UTC, at most 3 local
kernel designs and 15 scored paired rounds per design, no physical spend.

Prediction F1 for a direct ordered eight-lane consumer with 96 cuts per
Open block. Relative to buffered chase and tiled settle assume 0.50 ns
added per row for scattering to lane buffers, 100 ns/cut for composition,
credit 4 bytes/row at 0.006 ns/byte. With 26,567,581 rows and 233 Open
blocks per copy, four copies and 0.104 wall/core-ms the change is about
+6.19 ms (100.68 ms). Regressions get zero overlap credit. F0 free
action control saving only code traffic projects 94.23 ms before overlap.
Non-Open unchanged. Freeze each built kernel pin before timing. Use paired
rotated medians, require byte and block CRC equality to the reference,
include local buffers, ordered placement and stitching. Compare the
measured consumer ratio transported to the planner's chase and spell
shares with overlap charged on multi-stage gains. Do not treat local
single-core timings as i9 measurements. Never promote below 3% paid.

B4 test on the same 233 Open IDs. Separately reconstruct put traffic,
empty-operand forwarding, final references, and read-before-discard.
Check against the independent production put census per block. Count
payload bytes, not hardware stores. Do not infer savings from reachability.

### Dispatch correction, still before timing

At the same b607368cb83d9449b9428da01ed86b6e6b2c4481 parent,
worker-kernel-stack enables chase-wide-const-bits (out_tail_tour.rs:857).
Make the primary comparison F2 wide (12 lanes for 17/18 bits, 8
otherwise), 96 cuts. F1 fixed 8 remains diagnostic. Forecast +0.65 ns
per visit plus the F1 join/deletion terms, +7.849 ms or 102.343 ms.
Use 11 scored complete block sweeps per pair alternating first arm
after validation and warmup. The median paired candidate/control ratio
replaces both chase and spell/settle stage prices for transport. Charge
neither the credited traffic nor the join a second time. Include the
planner's overlap on a multi-stage saving. Input x1 compressed SHA256
82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915.
Use no externally stored graph, cut order or action data.

### 7. B4 independent review

Reviewed LeanBwt/Observability/InductionWiring.lean at
998e47f1e3842c5e3c43060e8ab4f9e17e8f0466, same six-module proof
tree. Imported its one-step bound into TapeAudit.trace_bound and
telescoped it over elimToWidth. SameFuncView is sound for a well-formed
exchange, common in-range start and offset. The direct observer in
funcView_isCoarsest already returns every queried successor and word.
It cannot establish minimality for readout alone. TapeAudit.map_not_observable
proves identity and swap with equal constant words give the same text
for all starts, offsets and lengths. Band coalescing preserves the
mapping relation. A packed writer still owes complete coverage.
dead_tape_strict_gap_witness proves arithmetic on 2 + 3. The additional
overwritten_live checks a real equal/equal trace. Losing the intermediate
[2,1] changes text even though only [2,1,0] reaches wiring.

Independent birth-ID replay (ordered-lane-settlement/audit.rs, tape.tsv,
Wikidata x1) matched every Open block on m, strips, initial and final
nodes, steps, self-close, put count and bytes against block-costs.tsv.
All 233 block outputs checked by ordinary Psi walk, RLE1 and header CRC.
All widths within A1's no-spiral certificate, no self-closes. Survey
drops short fragments around the primary, A1 keeps them thick. Zero
blocks differ here. The survey writes even when one operand is empty.

| logical bytes | survey | A1 forwarding |
| --- | ---: | ---: |
| put | 35,940,635 | 32,908,218 |
| consumed before seal only | 24,696,172 | 21,812,236 |
| both consumed and sealed | 0 | 274,507 |
| sealed only | 11,244,463 | 10,821,475 |
| neither | 0 | 0 |

The 68.71% is real in that survey. On A1, 66.28% of put bytes disappear
at seal. The 11,244,463 B of active words also include initial atoms
and repeated references. Every disappearing put feeds a later put.
No dead-store deletion is justified in the current loop. Forwarding
empty operands already avoids 573,838 writes. Single-use, unsealed
puts account for 18,665,141 B, only 95,125 consumed on the very next
step. A different online representation might fuse selected producers
with their uses, with a proof of last use and storage for pending
payloads. Deferring via concatenation nodes requires walking the nodes
to spell. No general lower bound on all representations. No credit
against the 237.13 ms x4 CPU span. These are logical bytes, excluding
wide inline overstores, escape headers, node and wiring work.

### 8. State and sharpness

Settlement, Separation, Synchronize and the laneQuotient adapter build
with warnings fatal. The only proof dependencies are subsets of
propext, Classical.choice and Quot.sound. A complete segment represents
a function from each reachable phase to emitted bytes and exit phase.
The 1,025 byte phases are idle, or a byte and streak 1, 2, 3 or pending
count. Stale last in idle is immaterial. Compose by feeding the left
exit to the right and appending payloads, with no intermediate finish.
Carry the remaining pre-RLE1 budget for clipping. Decoded length and
zero-seeded CRC are derived. Transport a running uncomplemented register
by shifting through that many zero bytes and XORing the zero-seeded
contribution. Complement once at the end.

Lane.coarsest and bytes_coarsest observe the actual checked block result.
Any distinct actions on legal byte phases can be separated with at
most four prefix bytes, three suffix bytes and an expected CRC. This
is extensional minimality, not a storage lower bound. The fixed-length
B7 collision has identical idle bytes, exit and CRC but differs when
a count is pending. order_matters rules out reordering joins. For two
consecutive changes x ≠ y and y ≠ z, the z step agrees exactly with
a fresh start. Store the undecided prefix through y, independently
settle from z. No reset point requires whole-prefix replay. No assumed
finite lookahead and no restriction to a canonical encoder.

### 9. Lane law in the grammar

Lane.segment traverses and consumes return words without allocating
a tour. Lane.lane_law permits every sequence of cut lengths summing to
the prescribed chase count. Anchors and follower order form an itinerary
witness, not an instruction to prewalk the graph. Slot renaming is legal
when the order is restored. The implementation must check coverage.
compose_offer carries remaining input, including the initial offset
and a clipped last word. stitch_eq proves the incremental CRC and
payload join for arbitrary summary lists.

Added Consumer.lanes and a lane_law edge in each producer context.
On the A1 context the checked export keeps 2,668,970 steps, 26,567,581
visits and 209,697,662 spelled bytes x1, removes 26,567,581 persistent
u16 row codes and adds 22,368 joins. Scratch, traffic and placement
are charged inside the paired consumer price. Four ground edges checked
with the full route, fallback and CRC result. No B3 rewrite added.
Next use a private in-memory observation point in an exported A1 source
tree to time its own Arena::try_walk_settle against independent lanes on
the exact same packed links, root, slots and long words.

### 10. Kernel, before timing

Built Rust 1.99.1 on a private A1 archive. Instrumentation copies live
wired inputs in memory before its own try_walk_settle. Control calls
that same function. Lane arm dispatches over the same anchors, packed
u32 links, dictionary, 32-code batch size, vector speller and checked
feature detection. Each completed segment immediately evaluates its
summary. Place output in the recovered follower order and charge all
joins. Validate every dictionary entry, single-cycle coverage, length
and root before running. No production edit, saved index or new unsafe
code. The probe is for the admitted single-cycle population.

Before any scoring, both builds passed all 233 Open blocks for exact
bytes and CRC versus a full stable Psi walk and block header. The wide
parent uses 12 lanes for 232 blocks. Of 209,697,662 input bytes only
47,566 enter undecided prefixes. 26 of 22,368 segments require full
replay. Scratch at high water is substantial, 9,266,520 B for wide
and 9,716,376 B for eight. Empty cuts, count extremes, every short
binary word through length 11 at all cuts and every incoming phase
in the test suite agree with the scalar decoder and bytewise CRC.

### 11. Scoring lock

Freeze F2 and F1 at b7130bdb93c0bdd586d843796f3ac5689e1ae70e versus
b607368cb83d9449b9428da01ed86b6e6b2c4481. See measurement.json for
binary hashes and parameters. F2 102.343 ms (+7.849), F1 100.685 ms
(+6.191), gate 91.65918. Wide primary before fixed-eight diagnostic.
Two unscored warmup sweeps per arm, 11 scored pairs on one logical
core. Start with parent first and alternate, rotate block start by 37.
Count the entire consumer with a warmed scratch allocation and CRC
shift basis. Fresh graph reset and independent checks outside timing.
No wall time exemption for output or stitching. Transfer the median
of paired ratios to the 379.4025005 CPU ms x4 planner span and re-anchor
the planner delta to 94.494. With alpha 0.1641 the ratio must be at
most 0.914052 for the 3% gate and 0.678196 to reach 83.88 by itself.
Keep eight diagnostic even if faster. No replacement sampling.

### 12. Readback of b7130bdb9

Both exact builds and the corpus passed SHA256 checks before scoring
on logical core 2. All 11 pairs retained for each. Raw x1 sweeps in
wide.tsv and eight.tsv, with counts in the adjacent .check files.
The primary wide control cost 4.516 ns/visit, lanes 6.357. Median
of paired differences +1.892 ns/visit, median ratio 1.419404
(range 1.190364–1.543830, parent-first 1.417392, lanes-first
1.448400). Zero wins. Fixed eight diagnostic 4.740 vs 6.250 ns,
ratio 1.315716 (1.178884–1.623457), also zero wins. These figures
include spelling, RLE1, output placement and CRC. Per-arm medians
and the median of differences should not be subtracted interchangeably.

The 47,566-byte replay total rules out a *large replay volume*. This
implementation still stages 209,697,662 encoded bytes across slots,
expands 48,158,177 bytes of dirty tails in separate storage and places
209,691,304 output bytes in order. Measurements alone do not isolate
the costs of the safety checks, the speller cadence, the scattered
stores and the join. Do not generalize this negative timing to every
representation.

### 13. Extraction and price

Ran the proof export, calibration, saturation and eight Python tests.
36 certified ground equalities, 20 terms, 19 enodes, 13 classes. Removing
lane_law recovers the original 16 terms. Added laneRaw to capture the
209,697,662 bytes written into segment-local scratch, separately from
buffered two-stage settlement. First pass uses the frozen scatter and
join prices. Second pass substitutes the paired ratio for both changed
stage prices. This is a sensitivity transfer from the planner's generic
span, not an observation of A1's internal i9 stage split. All other
prices and the measured 94.494 ms A1 intercept remain fixed.

The primary rank/lanes moves from additive rank 7 to paid rank 5.
Projected 111.043 ms (+16.549), 8.700 ms above F2. x4 changes +61.965
and +97.158 CPU ms, overlap charged 0 because this is a regression.
Even the best observed pair maps to 102.005 ms. The 8-lane diagnostic
maps to 106.951 ms with its own control, not a candidate against A1.
At the 3% gate the planner adds back 0.557 ms of overlap. At 83.88
it adds 2.084 ms. CapRank, split and cap with lanes also lose at
112.615, 114.593 and 115.304 ms. All non-Open paths are unchanged by
the lane law. No eligible full-decode prototype or bench action.
Check whether smaller live storage changes this result and time the
join in a separate local diagnostic. No selection on diagnostic timings.

### 14. Diagnostic decision, before measurement

Test whether the per-segment capacity high water is the main obstruction.
F3 compares the same 96 summaries backed by append-only slices per
physical lane to A1 b607368cb83d9449b9428da01ed86b6e6b2c4481 under
the wide dispatch. Expect scratch under 4 MiB and paid ratio 1.30,
or about 106.33 ms. Separately clock summary construction and ordered
join, including clock overhead in the paid total. Expect placement
plus CRC transport to consume at least 10 ms local x1. If even removing
the entire join fails the 0.914052 ratio, the remaining schedule needs
a different law or implementation. Eleven pairs as above, no additional
prototype and no replacing the preregistered search price. This is a
local mechanism check. Freeze source and binary pins before timing.

### 15. Pooled layout validation

Changed storage only in the --pool and --profile diagnostic. Accumulate
each physical lane in an append-only buffer and identify a completed
segment by its lane and half-open slice. Lane.pooled proves slice
abstraction preserves ordered stitch for any summarizer and keeps the
encoded byte count. Recompiled privately with the same wide parent.
Validation before timing matches all F2 counts, all 233 outputs and
CRCs. Scratch now 3,042,944 B per worker versus 9,266,520 B. Clock
summary construction on completion and the entire ordered join once
per block. Initial results remain pinned to b7130bdb9, which used
one Vec per segment. The shared code now supports both layouts.

### 16. F3 scoring lock

Source 8cea99c87789c62a2a9ba85a49e9ad39d057bde5 vs
b607368cb83d9449b9428da01ed86b6e6b2c4481, binary SHA256 in
profile.json. F3 1.30× or 106.331 ms at the F2 span, gate unchanged.
Eleven wide pairs, --profile, logical core 2. Report the full charged
median of paired ratios and the hypothetical ratio with the measured
join interval removed. The latter is diagnostic, never an extraction.
This ends the scored local kernel budget.

### 17. Profile readback

All 11 F3 pairs retained, including round 6 at 2.127×. Parent and lane
arm medians 123.704 and 161.902 ms per x1 sweep. Median paired ratio
1.299864 (0/11 wins), paid transfer 106.326 ms. The interval around
summary construction totals 27.114 ms at the median, the complete
ordered join 17.496 ms. These include timer overhead and do not imply
independent counterfactual savings. Removing each pair's entire join
time arithmetically leaves median ratio 1.165096, 101.008 ms. Even
that hypothetical path loses every pair. Removing summary time too
leaves 0.952494, still above 0.914052. The batching, lane-local
spelling, bounds checks, storage and lane management already consume
too much of this budget. Neither scratch pooling nor a free CRC
combiner would suffice. This is a diagnosis of the measured schedule,
not a universal time lower bound for the transfer law.

### 18. What could B4 skip without a second traversal?

A small constructive exception to the blanket deletion idea. Defer
one two-input put as a pair of handles. If the very next step uses it
as a retiring operand in another nonempty put (smaller width or tie),
the new word is still private and dies in this step. Copy the three
operands to the new destination in order. Otherwise flush as usual.
Take disjoint pairs only. TapeAudit.immediate proves the word equation,
unchanged lookup for every surviving name and the payload delta.
The online decision uses just births, widths and the current tails.
The independent replay separately verifies unique use, next-step
consumption and absence at seal for every selected put.

1,626 disjoint pairs per copy would avoid 80,529 B, or 0.245% of A1
put payloads, before overhead. This is a count, not a demonstrated
time saving or a ceiling on other schemes. It does not recover the
21.81 MB of absent-at-seal bytes. No direct deletion follows for any
of them from SameFuncView alone. No change to production.

### 19. Clipping, traversal and reproducible sensitivity

Lane.follower_law takes physical slots, next-anchor links and a root.
The only local link premise is that the recorded visit count reaches
the successor's anchor. Following these links instantiates lane_law
without a prepass. The kernel separately checks coverage and closure.
The 96-cut itinerary in the finite grammar is a specification witness.

A sharper distinction for future extractions. Full-lane transfers
can identify distinct raw words. Lane.full_not_clipped gives such a
pair with different eight-byte prefixes after settlement. If the
consumer can retroactively clip at any encoded byte, *every* raw
byte becomes observable. Lane.clipped_bytes proves rigidity using
the same four-byte prefix and three-byte suffix bounds, with a choice
of clipping point and expected CRC. A carryable final-word budget or
the ability to replay the clipped part matters. Use precomputed
whole-lane summaries only for complete spans.

Replayed the pooled profile through the same planner, keeping it
outside selection. The artificial removal of both measured intervals
gives 92.927 ms including +0.308 overlap, above the gate even before
restoring the essential work. The primary price remains 111.043 ms.

### 20. Verification and handoff

Rebuilt the main Lean tree after lake exe cache get (1,869 jobs).
Compiled a separate integration copy with the current sibling branch
1629249f973055a2467bcb28e5ea5e0e57684895, BigLeaps and Observability
(1,883 jobs). Both exported byte-identical sets of 36 equations, zero
sorry and no native proof axioms. Rebuilt the ranking and calibration,
no file drift. Eight search tests and three Rust suites pass. Rebuilt
both dispatch arms and the pool, repeated all byte and CRC checks and
matched the B4 census exactly. The common profile code at the later
pin adds 2,344 B of metadata in unpooled mode, recorded separately
from the locked measurements.

The search and ordered-lane-settlement READMEs give reproduction,
price interpretation, limits, exact pins and the per-term ranking.
The paid 3% gate rejects every new extraction. Preserve the law for
later representations. No new physical timing, unsafe code, B3 work,
queue, route or adoption change.

### 21. A stronger online check, before the count

The one-step exception does not answer how much of the 21,812,236 B
can be bypassed if a handle may survive until a later step. Extend
the same B4 audit, with no additional timing or lane variants. Keep
two *flat* references only. Never defer a concatenation whose input is
already a pair. Copy up to four flat pieces directly for that result.
Empty-operand forwarding keeps the original handle. Resolve a surviving
pair once during the existing assignment of bottom positions and cache
the result there for aliases. No recursive concatenation nodes, history
scan or liveness oracle. Leave the actual wiring and speller unchanged.

Count forecast against A1 b607368cb83d9449b9428da01ed86b6e6b2c4481,
audit baseline bf35edff41fa2f8d3e75d4cedf16f9c280688838. Expect the
unconditional rule to avoid at least a quarter of A1's absent payload,
but to add more descriptor reads and writes than the payload stores
saved. Also count a minimum length of 9, 17, 33 and 65 bytes, using
a flat byte threshold known before each put. A useful positive answer
requires exact words and endpoints, less payload after seal and no
extra pass. Separately compare added descriptor traffic to saved
logical payload traffic. Neither comparison predicts a speedup. Use
the same 233 blocks, one deterministic census and a replay, no new
scored kernels or physical spend. Pin the checker before reading it.

### 22. Flat-pair audit pin

Checker 7eb0bccc8f1072e2994cf3ad9fb00cb8e232b078 (Rust 1.99.1) on the same A1 and
x1 input as F2. Include the additional tag reads in assign_bottom and
the 4-byte handle rewrites, separately from 8-byte pair entries. Check
every new word against eager concatenation, every sealed successor and
word against the unreduced LF and every count identity per block. The
extra LF walk is validation only. The policy sees the current operands
and the existing assign_bottom visit.

### 23. Flat-pair readback

The first run at 7eb0bccc8 matched every eager update and LF successor
and word, over 26,567,581 retained rows and 209,697,662 visited bytes
in 233 Open blocks. Unconditional deferral bypassed 8,447,605 B
(38.73% of absent payload, 25.67% of all A1 put payload) including
2,996,973 B paid back at seal. Both count forecasts passed. Descriptor
traffic 16,209,704 B, plus 3,674,932 B of node checks and updates,
exceeds the saved logical reads and writes by 2,989,426 B.

At minimum length 33 the same one-pass policy avoids 6,405,384 B in
83,704 puts after seal. Against twice the saved payload, 2,498,312 B
of descriptor traffic and 3,420,188 B of node traffic leave a net
6,892,268 B reduction, the largest of the five. This is a stronger
constructive answer to B4 than the immediate rule. It does not skip
all 21,812,236 B. See pairs.tsv. The counts ignore SIMD overstores,
extra decisions, alignment, cache and dependency costs. No time
credit. Next prove this refinement against the real IET update, then
replay the audit and recheck integration on the updated PR head.

### 24. The B4 count equation

FlatPairs.audit relates the bounded tape to elimToWidth at any threshold
on a well-formed initial exchange. Replay needs just the orders and
widths after initialisation. The control exchange carries empty words.
Every abstract word agrees pointwise, and emitted + deferred = eager,
eager + forwarded = Observability.elimPutBytes. FlatPairs.seal_view
uses a table keyed by handles rather than names. It preserves the
sibling SameFuncView and charges the sum of lengths over distinct
referenced pairs. It assumes each input handle resolves to the current
word. The Rust replay checks that representation invariant separately.

Rebuilt the proof export and reran calibration and all eight search tests.
The 36 equations and ranking are byte-identical. This independent
induction check has counts only and receives no automatic speed credit
in the timed language. No speculative lane re-pricing.

### 25. Reproduction and disposition

Rebuilt the A1 library and counters from the documented recipe.
Both tape.tsv and pairs.tsv reproduced byte for byte. The joint proof
tree at 1629249f973055a2467bcb28e5ea5e0e57684895 with the new proofs
also exported the identical equations. Ten Python tests now check
the full ranking, traffic conservation and the planner's inverse
gate. All three Rust suites passed. An additional local differential
check exercised 13,672 adversarial length, cut and CRC-seed cases
around the SIMD and tile boundaries. No scored measurements added.

For the 33-byte policy to reach 91.65918 ms from A1, induction alone
would need to save 27.258 CPU ms x4, 2.553 ns per step after all costs.
This is a break-even calculation. plan.py groups elimination and seal
within one stage. It has no independent price for the saved puts or
the new decisions. The traversal question has a constructive partial
answer. No qualified speed candidate follows. No B3 constructor taken.

## 26. B4 price, owner follow-up, freeze before running

Acquired decoder-composition--flat-pair-price at
5f031fb9c8fc0033c357823b1b77b0a2af350eb3. Rust 1.99.1 and Lean
4.37.1. Lake cache and 1,883-job build passed. No kernel timing yet.
[Forecast and all arms](../../research/composition-probes/flat-pair-price/forecast.json)
from [the frozen calculation](../../research/composition-probes/flat-pair-price/forecast.py).

The actionable worker is #3812 at 90c711f875f14a39f96aa0f709f6cbe6b8cb3410,
par-fused,worker-kernel-stack,retained-ranks on OutQ16 without FlatQ.
Keep its default/jcc32 **forecasts** 98.552/98.646 ms for i9-10900K
Wikidata ×4 full decode, 10 threads. Gates 95.59544/95.68662. Re-anchor
the same induction delta to #3786 b607368cb83d9449b9428da01ed86b6e6b2c4481,
94.494/94.980 ms, for historical continuity only. FlatQ is STOP.
No change to 198 non-Open blocks. Do not silently replace a forecast
with a later readback.

Use the materialization rule at **33** combined bytes and both its
neighbours 17 and 65 in the existing census. Two nonempty flat inputs
only. Any pair operand forces flat output on the next nonempty join.
Resolve live pairs once on the bottom assignment sweep. Charge forwarding,
table traffic, aliases, bottom positions, sealed words, hashes and band
destinations. All arms pay the #3812 retained constructor. Compare the
actual worker (ship) to a matched safe flat implementation (flat) and
its three P variants. Also replay the hill-climb k_b4_hybrid.rs at
31a59413c85186f56264b61d3a1120a9319de2d2 as D1_bm8, N1_hybrid32_dag
and N2_hybrid16_dag. H17/33/65 add the same pair rule in D1's BM8 and
tape-side seal context. Keep N's original max-operand rule distinct.
Use the same primary-row split, input IDs and complete seal contract for
all. Adapt the pointer code to safe slices, with no new unsafe code.

| Context | 17 D / J ms | 33 D / J ms | 65 D / J ms |
|---|---:|---:|---:|
| P vs ship | 100.405 / 100.531 | 100.055 / 100.181 | 99.782 / 99.908 |
| H vs ship | 99.858 / 99.961 | 99.508 / 99.611 | 99.235 / 99.338 |

Prior assumes a 5% safe-control tax and 1.5% D1 tax on the span.
Price each extra step check at 0.12 ns, node at 0.15 ns, new pair at
5 ns, reuse at 4 ns and seal copy at 7 ns, net logical traffic at
0.006 ns/B. These are hypotheses. No separate charge after measurement.
Predict the 33-byte rule removes 6,405,384 logical payload bytes per
copy and needs 122,434 pair entries and 38,730 resolutions. Record
instruction path and counts. No hardware cache or cycle attribution
without matching physical counters.

Use the median of within-round candidate/ship ratios for the entire
rank construction through sealed bands, including all representation
work. Apply once to a proxy for #3812 induction in plan.py. Derive it
from the published ten-thread induction shares, the V6b substage
ratios and #3786's build-only change per strip at its i9 scale. Do
not subtract finish or index work from induction. Proxy 150.406 /
156.545 CPU ms ×4. Gate ratios 0.810989 / 0.818227. Also show the
unadjusted planner span, raw local deltas ×4 and matched control ratios
as sensitivities. The intercept is fixed for the parent actually
changed. Apply the planner's overlap for multi-stage wins, zero for
one-stage changes. No local measurement is an i9 result.

One CPU (2), D then J with -x86-branches-within-32B-boundaries, identical
explicit x86-64 + AVX2 on all arms. Confirm the linked hot loops and
feature parity before timing either build. Require exact band coverage,
destinations, word bytes, block output and CRC on the 233 Open IDs
before timing. Input digest in forecast.json. Two unscored warmups,
then 22 complete paired sweeps per arm and build. Rotate starts by 37
blocks. Use an eleven-treatment balanced order with reversed rows.
Keep every round. No rescoring unchanged designs. Budget through
21 December 18:03 UTC, no additional candidate family. Freeze the
source and binaries before scoring. Only a paid whole-decode win of
at least 3% against the real parent advances to implementation and
an i9 recipe, with the applicable reviews. Otherwise publish the price,
rerun saturation and stop.

## 27. One induction-to-seal contract

Built the probe under `research/composition-probes/flat-pair-price/`.
Forecast 247224c9d2b88ba635220b1be2a70ec64d4458cc precedes all
implementation. The instrumenter makes a private git archive of #3812,
observes the OutQ16 handoff in `finish_with` and leaves the worker's
`induced_rank_edges` implementation intact. It extracts the register
schedule, splices, hash, DAG construction and flat long-word seal from
the pinned hill harness. All new Rust is safe. N1 and N2 retain the
32- and 16-byte inline widths respectively. Their iterative flattener
pays to initialize the writable output span in safe Rust. D1 and H
use 32-byte BM8, P and flat use the worker's 16-byte width.

Restore the raw strip header, output tail and edge capacity before
the clock. Include dictionary reset, rank gaps, links, tape, allocation
and reuse of metadata, bottom assignment and the complete worker band
and cursor contract under the clock. One warm work area for all arms.
The hill harness originally started at constructed nodes and emitted
only band codes. Its old timings would not pay this contract. The
new driver checks every arm via the same function pointers it prices.
Two independent front ends compare the compact worker to stable LF
on the full MTF column. Check the literal primary split, every
first-return edge and sealed word, every band boundary and destination,
the complete pre-RLE1 tour, output and header CRC. No timing yet.

### 27a. Untimed first build

Both first binaries (SHA-256 prefixes 9ec7249b1607 and 3881fca60902)
passed all 11 × 233 outputs, headers and tour checks. P33 had 122,434
pairs and 38,730 cached resolutions exactly. Disassembly revealed a
stack store and reload on one of the two inline vectors in each safe
arm. Before any timing, changed the two slice assignments to by-value
zips to keep those vectors in registers. Same operations, costs and
experiment. Require new exactness and instruction checks on the final
binaries. No timings for these builds.

## 28. Exact inputs, machine code and scoring lock

Source 84b78bba59d138c88dd096cbba8417b9b36455ed, forecast 247224c9d.
Rust 1.99.1, fat LTO, one codegen unit. From the same link check
`nm -nS` labels against LTO IR and `objdump -d -w -Mintel -C` in
`flat-pair-price/disassemble.py`. All 27 audited functions in each
binary including all 11 entry points have the same x86-64 + AVX2
permissions. D1, N1 and H move two YMM vectors in the inline put.
Ship, flat, N2 and P move two XMM. The safe loops hold both in
registers. Ship's own compiler-generated XMM spill stays in place.
The sum tests compile to 0x11, 0x21, 0x41. The N arms instead branch on
the two packed lengths, dispatch to push_dag and pay seal_dag. The
P/H arms dispatch to discharge and assign_pairs. Within the audited
functions 378 conditional jumps touch or cross a 32-byte boundary in
default and zero in jcc32. Linked byte digests, excerpts, feature set
and branch counts are in `results/{default,jcc32}.asm.txt`.

* Default SHA-256 `1e703b2cd807599a66454034525e49ca548825ce968b8d53a4871f99eb8864e2`
* Jcc32 SHA-256 `0e80ddbc2a040b2f57bb779ef83303371d86e42c9bcb4c1831c74da273b49859`

Both pass the independent 233/233 check on CPU 2 with identical
profiles. Each sweeps 755,021 strips, 2,668,970 steps, 827,858 bands,
26,567,581 retained rows, 209,697,662 pre-RLE1 bytes and 209,691,304
output bytes. P33 and H33 both save the predicted 6,405,384 tape
bytes net of 4,332,305 bytes resolved at seal. Peak tape plus live
table extent 238,541 B vs 313,398 B flat. This excludes allocator
capacity slack. Hashes may number codes differently. Sealed long
dictionary bytes total 6,853,183 with the worker hash and 6,853,878
with the D5 hash. Do not charge either dictionary again outside
this span. All scored sweeps still pending.

## 29. Through-seal price

Scored at a40ffcd0e235d15fd00877bc611dba030c83aee8 after pushing the
lock. Re-ran both disassembly checks after scoring. Byte-identical
to the archived checks. No rescoring. The 484 rows all passed the
planned order, block rotation, steps and band tests. Each treatment
occupies each slot twice, each distinct ordered adjacency occurs twice
within sweeps. The raw files, direct comparisons and full price
calculation are in `flat-pair-price/results/`. Local times are single
CPU x1. Both full-decode columns are model projections for x4.

| Arm | Local D/J ms | Paired vs ship D/J | #3812 D/J ms | #3786 history D/J ms |
|---|---:|---:|---:|---:|
| ship | 81.736 / 78.542 | 1 / 1 | 98.552 / 98.646 | 94.494 / 94.980 |
| flat | 84.693 / 88.175 | 1.0472 / 1.1639 | 99.291 / 101.314 | 95.233 / 97.648 |
| D1_bm8 | 79.161 / 80.415 | 0.9767 / 1.0393 | 98.188 / 99.286 | 94.130 / 95.620 |
| N1 | 84.596 / 85.189 | 1.0574 / 1.1001 | 99.449 / 100.276 | 95.391 / 96.610 |
| N2 | 90.670 / 93.049 | 1.0810 / 1.2033 | 99.820 / 101.956 | 95.762 / 98.290 |
| P17 | 93.312 / 92.665 | 1.1369 / 1.2474 | 100.693 / 102.674 | 96.635 / 99.008 |
| P33 | 87.663 / 89.567 | 1.0943 / 1.1697 | 100.027 / 101.408 | 95.969 / 97.742 |
| P65 | 86.752 / 90.583 | 1.0819 / 1.1787 | 99.833 / 101.555 | 95.775 / 97.889 |
| H17 | 86.803 / 92.372 | 1.0801 / 1.2178 | 99.805 / 102.191 | 95.747 / 98.525 |
| H33 | 83.305 / 83.995 | 0.9985 / 1.0890 | 98.529 / 100.095 | 94.471 / 96.429 |
| H65 | 86.069 / 83.736 | 1.0783 / 1.0679 | 99.776 / 99.752 | 95.718 / 96.086 |

P33 wins 4/22 and 2/22 pairs against ship. Its 6th to 17th ordered
ratios are 1.044–1.168 and 1.096–1.246. Keep all outliers, including
2.438 in J. Paired medians do not divide marginal medians. D differs
from the prior by −0.028 ms, J by +1.227 ms. The large observed J
flat/ship difference cautions against attributing the entire loss to
pairing. Against the matched loop P33 costs 1.0681/1.0174 and H33
costs 1.0189/1.0634 against D1. All 12 matched threshold cells have
ratio above one. The near-tie H33 D wins only 11 of 22 against ship.
Every measured arm misses the stage ratios required by §26.

This tests a narrower claim than the 68.71% observation. The pair
rule avoids 19.46% of logical flat payload. It still tags joins,
maintains descriptors, discharges operands, checks every active name
and copies 4.33 MB at seal. Those costs come inside the measured price,
with no second traversal and no prediction of a microarchitectural
cause. Overlap enabled in `plan.py`, zero penalty on induction alone.
Next, charge the rule in all reachable contexts.

## 30. A paid law through CRC

`PaidPairs.lean` and the extended `FlatPairs.lean` check under Lean
with warnings as errors. The blank-word scan carries the actual
`ElimCost` trace from `Cost.lean`, a label-to-handle map and a fresh pair table.
`scan_ok` preserves the orders, widths, every branch and removed width,
and the invariant that a positive handle names the correct entry.
`seal_eq` relates cached dereference to the sibling observer and
recovers the complete exchange. `order` permits the worker's two-ended
visit. Hits charge occurrences, resolutions charge distinct handles.
No content equality merges independently issued pairs.

`paid` proves emitted + deferred = eager and total payload + deferred
= eager + sealed. `same_base` proves the physically relevant eager
denominator does not change with the cutoff. The parent still forwards
empty operands, so this denominator can be smaller than the sibling
specification's append volume. `Program.runWith` now accepts a checked
inductor. `through_crc` plugs the scan and cached seal into the existing
proof for every producer, consumer, target, input and routing choice.
The wire receives the same state. The abstract cost counts logical
touches. Measured kernels supply elapsed prices on the worker's thin
arena. As in §1 the proof does not identify that arena with ofColumn.

## 31. Re-extraction and decision

`pair_search.py` checks the prior and replays the raw timings. Lean
instantiates all previous rewrites under all four tape choices plus
one paid edge from eager to each cutoff for every old term. 204
proved ground equations, nine local laws, 22 e-nodes in 13 classes,
80 equivalent programs. The two flat-copy contexts P and H implement
the same three laws. With one eager price and six pair prices per
old term there are 140 priced rows per build. D1 and the two N
controls remain measurements. No unproved lazy-DAG rewrite.

Rank against each producer's own tiled pin. `capRank/tile` with
`retainedAtPass1 → par_fused` is #3812. `twoFlat33` is one step from
there. The old FlatQ parents stay STOP. Transfers to unmeasured
constructors are sensitivities. Of 35 rows on the actual parent,
the best default is H33 at 98.528697 ms (0.023303 ms ahead, 11/22).
The best J is ship itself. Best J pair H65 projects to 99.752264
ms. No reordering of the downstream choice rescues a pair. The
earlier consumers all cost more at the paid prices. The planner
groups construction, elimination and seal as one stage. Its 0.1641
penalty applies only to net savings with multiple changed stages.
No paid row has such savings. A synthetic combined saving test
exercises the nonzero branch and the corresponding regression.

Gate missed on all 280 rows. Even the lowest sixth order statistics
over the 22 rounds of any arm were 0.9089 and 0.9574, far above
0.8110 and 0.8182. P33 with the generic (unadjusted) span projects
to 100.406/102.014 ms, the raw ×4 CPU delta to 101.604/104.054 ms,
and transferring just the matched ratio to 99.617/98.930 ms.
Every sensitivity misses. Keep the proved rule and measured
price. Stop the representation here. No frontier candidate,
feature, prototype, queue entry, workstation recipe or owner decision.

Clean build 1,883 jobs. Axiom and warning checks on both exports,
no placeholders. The old 20-term export, calibration and ranking
reproduce unchanged. All 16 tests pass, including dropped certificates,
misordered and incomplete rounds, incorrect traffic, parent separation
and overlap. Machine-code checks reproduced after scoring.

## 32. Reusing a resolved reference

[Seal census, prices and derivation](../../research/composition-probes/seal-reference-census/README.md)
on the same 233 Open blocks. **STOP for a reference memo.** The
106,866 long bands split into 1,139 exact repeats including suffix,
41,449 equal strings at different references and 64,278 first strings.
A window of 13 preceding bands covers every exact repeat. Recursively
interning ordered child handles would catch 41,447 more at the cost
of issuing handles across 1,647,746 nonempty joins.

For a fixed visit order let H contain exactly the hits whose final
code is known before reading the word. If the gross CPU delta is D
including all existing caches, the most a memo can deduct is the sum
of the remaining resolution costs at H, less all probes, issues and
maintenance. With parent wall P it needs at least
D + 0.03 P / (0.104 f) active ms ×4, f = 1 for induction alone or
0.8359 for a composed win. In particular a hit on a pair already
materialized cannot refund its first copy. A price per distinct string
has no duplicate charge to remove. A splice before seal remains paid.

P33 has 215 exact code hits in 38,945 deferred requests after 38,730
bottom copies. It needs 42.62 CPU ms off on #3812 and 47.20 on #3814.
Even N2's 959 exact repeats among 91,008 roots avoid only 2,386 leaf
visits. Its favorable default #3812 case needs 40.62 ms off, leaving
7.03 ns/root under the generous DFS allocation. The
[break-even table](../../research/composition-probes/seal-reference-census/prices.tsv)
includes the original big-leaps and second-level dictionary bills,
both parent transfers, overlap and free sharing. No memo earns a
kernel or a factorial flag. A cheaper first resolution remains a
different question. These are conditional prices, no hardware result.
