# T113: class means do not price the skipped subset

The next physical readback needs the joint observation **eligible skipped ×
reuse class × edge-load outcome**, or an explicitly qualified bound. Exact near
and far miss rates alone do not identify the cost of the eligible skipped visits.
This is a mathematical prerequisite for T113, not a Wikidata census, i9 result,
proof that copies are cheap, or production recommendation.

## Result and proof

For any disjoint class with N visits, M baseline edge-load misses and D visits
eligible for skipping, the number X of misses inside that subset obeys the sharp
bounds

```
max(0, M + D - N) <= X <= min(M, D).
```

The lower bound follows because at most N-D misses fit outside the subset. The
upper bound follows from its size and the total misses. Every integer inside the
interval is realizable: choose X miss positions inside the first D visits and
M-X positions outside. `audit.witness` constructs the positions. For disjoint
classes the summed extrema are attainable independently. Classes must partition
the census; do not sum overlapping same/cross and near/far marginal tables.

The synthetic witness in `results.json` has:

| Class | Visits | Misses | Eligible skipped | Miss rate |
|---|---:|---:|---:|---:|
| near | 900 | 90 | 90 | 10% |
| far | 100 | 50 | 10 | 50% |

Near visits are five times cheaper by this miss-rate measure. Yet all 100 eligible
skips can be hits, or all 100 can be misses, with precisely these same inputs.
The overall miss count is 140 in both populations. `miss_indices` records the
explicit populations, where `[0,D)` is eligible. Multiplying D by the class mean
would give 14 missed visits, but requires an exchangeability assumption about
eligibility that these data do not establish. The example addresses the gated
T113 statement that near-reuse visits being cheaper settles the skipped work.
It neither contradicts the historical precopy loss nor changes a frozen verdict.

The checker exhausts all binary miss assignments through N=8, every eligible
prefix length, and every feasible overlap witness: **4,097 assignment/prefix
checks pass**. Its small address trace also verifies that adjacent packed-u32
ranks can cross a 64-byte boundary, another physical core does not warm the
current private domain, 4,096 touches of one intervening line count as one
distinct line, and a hypothetical skipped probe does not update the touch
history. SMT siblings sharing a physical L2 must use the same domain key.

These bounds apply to *baseline* misses on selected visits. They do not bound
net misses after skipping: removal, copy traffic, metadata, changed scheduling,
prefetch and coherence can change the outcomes of retained visits. Miss count
is not stall time; four lanes overlap loads. A miss can be hidden by other work.

## Source audit

Pins: old proxy `4bdc83fcd77be130e06ac7697fcd1c28f59d10ee`, reviewed current
source `c8acabb57223ce6cfc0ae3a181d402dcb99fbf19`. No production source is edited.

- `open_walk_skip/retained_skip_gap.cpp` uses `tick - vt[x-1]` once at dispatch
  and assigns the entire jump to that bin. Its text-position anchors and table
  clearing are not Open's physical four-lane schedule.
- `src/open/lanes.rs:333` samples anchors in **retained rank**, from the marked
  rank; `start` consumes an anchor edge directly. Segment succession follows
  completion, not fixed equal text lengths.
- `Walk::run` loads **all K edges** before testing whether any is tagged. On a
  tag, `done` does not advance, and `hit` subsequently reads next edges again.
  `start`, `hit`, and the final budget check also load edges. Therefore a trace
  with one touch per consumed logical visit can omit real warming loads. Check
  generated assembly for the chosen compiler: source reads are not a claim
  about retired instruction multiplicity.
- Four lanes of this walk run in one worker thread. Their edge touches share
  that worker's physical-core history. Threads on another physical core cannot
  be credited with private-L2 warmth. A core migration needs a different domain;
  a second block/allocation must not accidentally reuse a logical rank identity.

The T115 investigation `grothendieckian-synthesis--open-lockstep-line-reuse` was
live and held at entry. It owns the main four-lane census. This contribution
supplies an independent falsifier and readback requirements, without modifying
its replay, the earlier exchange, or T113/T115's task records.

## Reproduce

From the repository root:

```sh
python3 research/composition-probes/open-t113-reuse-contract/audit.py > /tmp/t113-audit.json
diff -u research/composition-probes/open-t113-reuse-contract/results.json /tmp/t113-audit.json
```

For an **exact complete** census, provide a JSON array whose disjoint cells have
`visits`, `misses`, and `skipped` integer counts:

```sh
python3 research/composition-probes/open-t113-reuse-contract/audit.py --counts counts.json
```

The small `Reuse` reference is intentionally quadratic in distinct lines; it is
an oracle for trace falsification, not a recommended full-corpus profiler. It
returns intervening actual touches and distinct lines separately. It measures
only the recorded trace, excluding unrecorded traffic. The formula uses exact
population counts, not sampled/scaled PMU counts or `l2_rqsts` request totals.

## Reproducible T113 acquisition handoff

No physical run is queued by this contribution. The missing operation is a
research-only acquisition adapter with a validated visit-to-load mapping. Freeze
its build/corpus pin and measurement decision before spending a workstation run.
Use `wikidata-x4`, the actual shipped build and declared worker/core plan; archive
compiler version/flags, binary digest and edge-load disassembly, the 233-block
input digest (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`
for the underlying `wikidata.bz2`), selected event encodings and `perf list` output,
physical topology, allocation epochs and address bases. A different placement
is a separate regime. Initial construction/anchor-tagging may warm edges;
record the initial state or call the walk-only first-touch class **unseen in
trace**, not cold in hardware.

The acquisition has two complementary outputs:

1. A correctness-only trace carrying block/allocation epoch, worker, logical CPU
   and physical-core domain, lane, segment, consumed-visit ordinal, actual edge
   address, event kind (startup, consumed edge, tag/control read), and ordered
   prior actual touches. Certificates carry donor/destination segment, issue and
   publication order, eligibility, and per-edge skip membership. Compute actual
   lines as `floor(address/64)`; retain the real base alignment and boundary
   pairs. Record eligible same/cross subsets and all visits in joint reuse cells.
   Classify unobserved and future donor touches separately. Descriptor probes,
   publication and fix-up reads/writes remain separately counted costs.
2. A matched uninstrumented performance comparison and an attribution run.
   Record wall/CPU, output hash, counters, event running/enabled time and sample
   loss. Aggregate `l2_rqsts` cannot attribute a miss to an edge-load PC or to a
   consumed visit; its request definition is also not a binary per-visit miss.
   A supported retired-load sampling mode may attribute load PC/address/data
   source, but it is an estimator. Verify its exact i9 event semantics and
   ability to join samples to allocation epoch/visit/reuse class; reject
   ambiguous samples rather than invent an ordinal from address alone. Exact
   trace ordinals from a different scheduling run are not automatically a
   lossless join. If that mapping cannot be established, return **UNIDENTIFIED**
   with measured aggregate counters and the trace separately.

Before interpreting the attribution, verify byte equality and trace accounting,
include tag/control reads in the history, reject migrations not represented in
the trace and unreported multiplex/sample loss, and compare instrumentation on
and off in matched rounds. Archive the raw paired rows rather than only a score.
Report perturbation; a heavily instrumented per-edge timing loop does not price
the shipped walk. A sampled miss fraction needs uncertainty and cannot be fed
as exact M to the integer bound. Event-level latency samples, if supported and
validated, still do not directly yield wall time saved under four-lane overlap.

The narrow decision is whether eligible same/cross subsets carry distinguishable
baseline miss/service cost relative to all visits, under a validated mapping.
Report an unresolved interval as unresolved. A candidate's acceptance additionally
needs fully paid paired wall time and memory: construction/validation, membership
probes, publication, scheduling, output storage, fix-up copies and RLE1/CRC. Keep
those costs separate so the result can identify what consumed any gross saving.

The checker and witness complete this prerequisite. Actual i9 attribution,
T115's corpus census, a skip implementation, and a speedup remain unmeasured.

## Independent integration review, 10 December 2026, 14:14 UTC

Reviewed original PR #2999 head `7d5b7e275cce0b009e1a61f011ee258a2923ba4a`
against journal master `6a77f0a84d2e9cb93c20c315baa6df849e63e77d`. The archived
JSON reproduces byte for byte, including all 4,097 assignment/prefix checks;
the sharp-overlap construction and source-level startup/tag/control-read audit
stand. No new physical measurement was made by this review.

The acquisition handoff above is now **historical, not a request to run T113**.
[Round 70](https://github.com/lmmx/mibz2/blob/6a77f0a84d2e9cb93c20c315baa6df849e63e77d/docs/journal/2026-12-08-exchange/round-map.md)
and the [13:55 instruction readback](https://github.com/lmmx/mibz2/blob/3b757404d/docs/journal/2026-12-08-exchange/2026-12-10-ir-floor-claude.md)
supersede its next-step priority: T113 is STOP for walk-time observation after
the container instruction screen. That is not an i9 loss, and it does not
invalidate the finite-population bounds or prove a universal impossibility for
static offers. No dense publication table, compact-tag implementation or i9
queue action is part of this integration.

Keep the evidence layers distinct. Storage/byte correctness establishes that a
representation can reconstruct the intended bytes. A recorded-touch cache
model estimates fills under its stated scheduling and address assumptions.
Container instruction counts price the tested implementation's work. None is
paired physical decoder wall time, and the latter cannot be inferred by
multiplying eligible skips by class-average misses. The supplied bounds still
apply to exact baseline subsets; they do not predict counterfactual cache
misses after deleting accesses.

The remaining copy dependency in that journal is a cheap pre-walk static-offer
catalogue from already-built structures, with acquisition and assembly charged.
The separate T116 lane-count question compares refills with overlap without
copies. These are existing research directions, not additional work registered
or queued by this completed attribution prerequisite.

The subsequent [14:10 journal](https://github.com/lmmx/mibz2/blob/f5a6a26855acb0006303d4200a27974bb1fdd95b/docs/journal/2026-12-08-exchange/2026-12-10-gap-catalogue-chatgpt.md)
resolves catalogue existence with exact gap induction but prices its inner joins
at 224.90M instructions before preparation: T113 remains stopped. It also
qualifies the earlier logical-operation floor as implementation-dependent.
The current next comparison is plain Rust M2 at four versus eight lanes, with
unrolled sixteen as a sensitivity control; the C++ instruction counts and
assumed miss-service overlap do not establish that Rust or hardware outcome.
This review reads those results as superseding evidence; it does not claim to
have independently reproduced the new catalogue or lane-width measurements.
