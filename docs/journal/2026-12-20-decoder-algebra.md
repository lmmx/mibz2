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
