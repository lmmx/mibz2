# Searching the checked decoder

**No new program clears 3%.** On Wikidata ×4, default ten-thread i9-10900K,
the cheapest of 20 terms is still the retained-rank, split-queue worker with
tiled settlement. Its measured **94.494 ms** leaves 10.614 ms to 83.88 ms.
This is an opt-in research result. No default-path performance claim follows.

## Reproduce

From the repository root with the pinned Lean toolchain and Python 3.11+ available

```sh
(cd research/lean-bwt && lake exe cache get && lake build)
cd research/composition-probes/decoder-algebra
python3 search.py
python3 -m unittest -v
git diff --exit-code -- calibration.json equations.txt ranking.json
```

The command first reconciles both x1 censuses and replays the controls.
It then builds the Lean library and checks the local modules with warnings
fatal. Before the Observability library is on the base branch, check.sh
reads its exact sibling commit (fetching the object if absent), extracts only
those six modules into a temporary directory and compiles them against the
current library. It never writes into shared Lean sources. Once present in
the checkout the modules are imported locally. Rust 1.99.1 was used for the
underlying evidence. The search requires no Rust build, corpus download or
workstation run.

## Derivation and ranking

The common source is a checked block with explicit EOB. The seed is
`cap/buffer`. Each row includes Pass 1, induction, wiring, chase, spelling,
settlement and the non-Open alternative. The parent in the table is the
**#3786 A1 source** `b607368cb83d9449b9428da01ed86b6e6b2c4481`, with
`par-fused,worker-kernel-stack,split-flatq,retained-ranks`, registration
`2f939084a13dd0a2a54f767e7465065bff2cfdbf`. The gate is 91.659 ms.
Only the parent is a measurement here. All other entries are conditional
forecasts using the parent's full-decode intercept. They need not reproduce
a different harness's medians.

| Paid rank | Term | Additive rank | Wall ms | Laws from seed |
|---:|---|---:|---:|---|
| 1 | `rank/tile` | 2 | 94.494 | splitMTF → retained → par_fused |
| 2 | `capRank/tile` | 6 | 96.067 | retainedAtPass1 → par_fused |
| 3 | `split/tile` | 4 | 98.045 | splitMTF → par_fused |
| 4 | `cap/tile` | 9 | 98.755 | par_fused |
| 5 | `rank/lanes` | 7 | 111.043 | splitMTF → retained → par_fused → lane_law |
| 6 | `capRank/lanes` | 11 | 112.615 | retainedAtPass1 → par_fused → lane_law |
| 7 | `split/lanes` | 10 | 114.593 | splitMTF → par_fused → lane_law |
| 8 | `cap/lanes` | 12 | 115.304 | par_fused → lane_law |
| 9 | `rank/buffer` | 13 | 123.510 | splitMTF → retained |
| 10 | `capRank/buffer` | 15 | 125.083 | retainedAtPass1 |
| 11 | `split/buffer` | 14 | 127.061 | splitMTF |
| 12 | `cap/buffer` | 16 | 127.771 | identity |
| 13 | `rank/inline` | 1 | 179.327 | splitMTF → retained → par_fused → inline_eq |
| 14 | `capRank/inline` | 5 | 180.900 | retainedAtPass1 → par_fused → inline_eq |
| 15 | `split/inline` | 3 | 182.878 | splitMTF → par_fused → inline_eq |
| 16 | `cap/inline` | 8 | 183.588 | par_fused → inline_eq |
| 17 | `rank/permute` | 17 | 190.928 | splitMTF → retained → -renumber |
| 18 | `capRank/permute` | 19 | 192.501 | retainedAtPass1 → -renumber |
| 19 | `split/permute` | 18 | 194.479 | splitMTF → -renumber |
| 20 | `cap/permute` | 20 | 195.189 | -renumber |

A leading minus denotes the reverse equality. [ranking.json](ranking.json)
also gives paths **from the measured parent**, individual CPU differences,
overlap charges and counts. The two halves of a name determine what is paid.

| Front | Deletes and adds on Open, x1 | Non-Open |
|---|---|---|
| cap | MTF emits 16,320,934 capped records. Rejoin, classify, queue thin ranks, index absolute strips. | Plain walk, no split attempt |
| split | Issue 14,386,594 thin runs and 755,021 corrected strips at MTF. Remove CAP, merge and chunked queues. Add FlatQ and finish plus index. | Retry on rejected attempts |
| rank | Split plus retained gap coordinates. Remove finish and index passes over the absolute strip array. Still scatter and link nodes. | Same retry as split |
| capRank | Keep CAP and ordinary queues. Reuse Pass 1's global and same-byte thin ranks, omit absolute indexing. No split finish to save. | Same as cap |

| Readout | Deletes and adds on Open, x1 | Non-Open |
|---|---|---|
| buffer | Materialize 26,567,581 codes and 209,697,662 pre-RLE1 bytes. Settle separately. | Plain walk and checked sink |
| tile | Keep codes, replace the full byte buffer by a bounded streaming fold. | Unchanged |
| inline | Also omit one u16 code store and load per visit. Pay for a single dependent link chain. | Unchanged |
| lanes | Remove persistent codes. Stage 209,697,662 bytes across segments, maintain parallel chase, join 22,368 summaries in text order. | Unchanged |
| permute | Buffered loss control. Renumber the graph and its start before reading it. Add a row remap for every retained row. | Unchanged |

### Price interpretation

* [calibration.json](calibration.json) joins the 233 Open IDs in
  [the production census](../../cost-map/results/block-costs.tsv) to the
  [rank census](../rank-gap-streams/results/rust-1.99.1/counts.tsv). The
  remaining 198 blocks stay in the parent wall. The shared #3811 model
  predicts 150 wasted speculative entries on Wikidata. A perfect free gate
  saves only 0.190 ms. On the single non-Open runs block the model predicts
  +4.24%, below the observed +14.59% paired regression. Preserve the
  [#3800 STOP](../../../frontier/deltas/2026-12-20-worker-stack-split-flatq-readback.md).
* The first extraction charges the [producer estimate](../../whole-span/i9/prediction.json),
  [index/build/finish prices](../rank-gap-streams/results/rust-1.99.1/prediction.json)
  and code traffic at the L1/L2 read price for both directions. The second
  substitutes #3811's fitted split delta including fallback and no L2 bonus.
  The flat queue's footprint improved, measured L2 misses did not. A
  smaller working set alone earns no additional credit.
* [plan.py](../../cost-map/plan.py) receives each changed stage's CPU
  difference as a unit price change. The result added to the pinned parent
  is the predicted **delta**, with the planner's 0.1641 overlap attenuation
  on positive multi-stage savings. Regressions pay in full. For example the
  known split → retained pair at 98.614 ms gives 95.063 ms additive, 95.646
  after overlap and 94.494 measured. The fitted replay is not independent
  evidence. The second-pass winner has zero delta. There is no overlap
  credit on any losing extraction.
* Buffering uses just the direct spelling, RLE1 and CRC stage difference
  against fused settlement. It does not substitute the direct harness wall.
  Inline uses the R0 hit fractions 0.13/0.55/0.32 and single-lane 32 KiB,
  128 KiB and 1 MiB prices. Even pricing every L3 hit as L2 gives 117.931 ms
  with rank. This is a sensitivity test, not a bound on a different
  multi-lane algorithm. The generic conjugation charge is a proxy for a
  separate gather/scatter. The proof works for any permutation. An address
  transformation fused into construction needs a new price.
* **Nearest new crossover.** Price capRank directly on the unsplit #3800
  control `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de` with
  `par-fused,worker-kernel-stack`. At `Pass::piece` and
  `StripState::push_strip`, the constructor can use the thin counters before
  adding the thick prefix. Even transferring all the index and build savings
  without new cost gives 8.559 ns/strip against 9.783 needed. Default goes
  from 102.4245 to 99.736 ms (gate 99.352), JCC32 from 102.782 to 100.534
  (gate 99.699). The 96.067 ms figure above answers a different comparison,
  replacing the front of the faster A1 worker. Never subtract the medians of
  these two experiments.

### Ordered lane settlement

The [paired experiment](../ordered-lane-settlement/README.md) uses the
actual A1 graph, speller and control. All 233 Open blocks matched
reference bytes and block CRC. The 198 non-Open blocks keep their
existing path. The primary local ratio is **1.419404**. With the two
affected planner shares scaled together the projected full wall rises
from 94.494 to **111.043 ms**. The 3% gate needs a ratio of 0.914052.
The eight-lane control and the pooled storage profile are diagnostics.
Neither enters selection.

[Settlement](Settlement.lean) proves the RLE1 transfer monoid and CRC
transport. [Separation](Separation.lean) proves exact minimality against
the checked block observer, including byte-bounded witnesses.
[Synchronize](Synchronize.lean) shows how to evaluate a suffix before
the incoming phase is available. [Lanes](Lanes.lean) recovers order
from successor anchors, handles the initial word and the input limit,
and proves the result against the same readout as tiled settlement.

The first pass charges 0.65 ns per row plus 100 ns per join and credits
4 bytes of code traffic per visit at 0.006 ns/byte. The second pass
replaces this entire prior by the paired ratio. The exported `lane_raw`
counts writes of encoded bytes during lane-local spelling. `staged`
counts the separate whole-block spelling stage in `buffer` and
`permute`. All prices for `lanes` include the actual placement,
prefix replay, staging and CRC work in the measured consumer ratio.

## Proof and search boundaries

[Decoder](Decoder.lean) consumes a non-randomized block with a valid header,
byte alphabet, length bound, primary and expected checksum. A missed orbit
falls back to the full walk. [Audit](Audit.lean) proves the valid-payload
result from the actual decoded last column and primary and relates list
lengths to the cost observables. [Laws](Laws.lean) covers split and fusion.
[Program](Program.lean) proves every alternative equal including errors.
[Stream](Stream.lean) handles ordered joins, stream CRC and shared folds.
These proofs do not verify the Rust header parser, physical buffers, hardware
dispatch, malformed partial writes or the production arena implementation.
The two labelled orders are equal at the exported handoff. The inverse
specification uses the pieces' byte abstraction and WordIET.ofColumn.
Prefix elimination and the implementation's thin-row elimination have
different traces. The x1 production counts instantiate the schedule model,
not a theorem that those two step traces coincide.

[GraphView](GraphView.lean) and [Refinements](Refinements.lean) import the
[parallel proof tree](https://github.com/lmmx/mibz2/tree/998e47f1e3842c5e3c43060e8ab4f9e17e8f0466/research/lean-bwt/LeanBwt/Observability).
The law set keeps conditional facts apart from unconditional equations.

| Boundary | Rule or restriction | Count consequence |
|---|---|---|
| B1/B2 | mtf_list_rigid, bwt_pair_injective and moveLookup preserve the active lookup interface and valid transform pair. | No generic reduction in active symbols or column width |
| B3 | domain_fold uses mtfToDomGap_eq_scanDom. packet_charge imports the continuation identity. Keep zero gap slots and the separate wiring information. | One visit per maximal run, 1,179,332 fewer CAP continuations. No automatic deletion of all Pass 1 work |
| B4 | view_sink transports SameFuncView. coalesce preserves band membership. | Non-increasing band count. [TapeAudit](TapeAudit.lean) separates live intermediate reads from final observation. [FlatPairs](FlatPairs.lean) proves bounded deferral and the charge for distinct surviving pairs |
| B5 | graph_words and renumber connect the inverse IET permutation to orbitOutput_conj. | Unchanged width and output. Charge the materialized permutation |
| B6 | tape_read includes the initial partial word. mergeCodes requires a dictionary entry spelling exactly both words. | One fewer code per proven pair. No free dictionary synthesis |
| B7 | Transfer equality is exact for completed segments. Arbitrary future clipping makes every byte observable. | One ordered join per segment, keep the undecided prefix |
| B8 | The non-Open inverse uses the same stable-sort walk and settlement. | No change to its visits. Charge speculative calls separately |

[Export](Export.lean) requires a semantic proof and a count equation per
edge. [egraph.py](egraph.py) strips common context, hash-conses unary stage
applications and closes under equality and congruence. Every local use in
every extracted context must have its own Lean certificate. The independent
ground traversal records shortest proof paths. Lean proves all typed pairs
reachable. The tests remove laws, tamper with counts and delete a context.
No unverified rule list is loaded by the production search.

The bounded language has 36 certified ground equations. Disabling
`lane_law` recovers the original 16 programs. All 20 keep 2,668,970
elimination steps and 26,567,581 visits. The new law solves state
composition. It leaves scattered spelling, destination order and
placement to the implementation. A different way of producing ordered
bytes would need a placement proof and a measured traffic price.
The [B4 replay](../ordered-lane-settlement/README.md#how-much-can-be-bypassed-online)
changes materialization without changing the step schedule. Its logical
traffic has no measured price, so it stays out of scored extraction.
Induction schedule changes and a joint queue-free constructor remain
outside the language. The parallel B3 investigation retains that boundary.
