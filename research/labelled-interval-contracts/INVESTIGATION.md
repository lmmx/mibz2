# Selective labelled first returns

## Frozen before implementation and data — 2026-12-02

Baseline: `916e47c5` (full revision recorded by the evidence runner). Claim:
`labelled-interval-capability`. This extends the existing sparse-coordinate probe
at `research/permutation-product-probes/sparse-labelled-coordinates/check.py`;
it does not reimplement its Band, Domain, word arena, validation or adapters.
The existing sparse adapter already discharges that part of the claim's premise.

Operation: given a validated labelled permutation p of a nonempty sparse domain
D in original integer coordinates, and a nonempty interval-union A contained in
D, produce p's positive first-return permutation on A. A source emits its word
before taking the edge; concatenation follows traversal order. Return to the same
anchor is legal. Cycles missing A contribute nothing. No entry information for
an unanchored start is invented. Half-open intervals and displacements retain
original coordinates. Empty emitted words are legal; empty D or A, nonmaximal or
overlapping intervals, bad covers/images, bad word IDs and out-of-domain anchors
are errors. Words share the existing arena, which the operation may append to.

Implementation candidate: advance only unresolved anchor-source intervals through
the input bands, splitting at their image intersections and destination anchor
boundaries. Freeze a fragment at its first return; never compose it further.
Keep a word DAG instead of copying intermediate words. No dense coordinate table
or row enumeration inside the operation. This is a reference capability, not a
speed claim against the existing backwards trie or a new generic library.

Named consumer: the `top_3gram_flat_c32_1lane` first-return product in
`frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md`.
An application adapter will select the same lexicographic top-three-gram interval
(tie: first maximum) from an explicit FL/F fixture and add orig_ptr. Its dense
selection and materialisation costs are explicit; they are not an online
replacement for the Rust O(r) discovery. Check per-anchor edges/words and an
exactly n-byte marked-row replay, including periodic/multicycle L columns.

Decision: accept the operation as usable only if every destination, ordered word,
induced cycle and marked replay agrees with an independently implemented explicit
row chase; otherwise repair within this same record or report the counterexample.
Exhaust all permutations, binary labels and nonempty anchors through n=5; seeded
sparse cases with multibyte/empty words; invalid boundaries; all binary L columns
through n=7 and all marked rows; explicit singleton, full-anchor and missed-cycle
cases. Check operation counters and no-row-enumeration source structure. Compare
no elapsed-time speedups. Record raw deterministic results, source hashes and
budget observations. One checker run is bounded to 120 CPU seconds / 256 MiB;
reduce enumeration only by appending a new scope and preserving any earlier
failure, never by describing reduced evidence as the original complete screen.

Budget: six cumulative active hours per claim, shorter lifecycle bounds bind.
At freeze approximately 0.15 active hours consumed, 5.85 remain; local resources
only, no workstation runs, external publication, production edits or new peers.
Source/code/fixtures, DAG nodes and payload, band/anchor metadata, live temporary
records and output materialisation will be accounted explicitly. The smallest
next consuming operation is a matched packed implementation against the existing
backward-trie constructor, only if its independently frozen cost test warrants it.

## Result — same frozen operation and comparison

The implementation passed all 125,162 exhaustive generic cases, 1,000 seeded
sparse cases and 1,538 named consumer cases; 26 invalid cases were rejected.
No failed algorithm variant or weakened gate occurred. A preliminary resource
wrapper could not start because `/usr/bin/time` is absent; its exact stderr is
retained in `data/budget.txt`. The checker then ran once through Python's standard
`resource`/`subprocess` wrapper, with raw output in `data/finite.json`, empty stderr
in `data/run.stderr` and resource observations in `data/budget-python.txt`.
No code or data ran in the failed wrapper attempt. This is a tool availability
limitation, not a negative or rerun performance result.

Structural counters establish the limit as well as the operation: one anchor on
a 1,024-cycle still costs 1,024 advances and retains 1,025 DAG nodes. The reference
is usable as an oracle; no online or consumer speed improvement is asserted.
The adapter's actual Python retention and allocation peaks are separately in
`data/memory.json`, with synthetic input/output and runner hashes. Code, proof
scope, resource accounting and exact consuming dependency are in README.md.

Effort checkpoint: approximately 0.6 active hours consumed of the six-hour bound;
5.4 remain if later integration repair is required. The coherent reference and
adapter contribution is complete; no further variation is justified just to add
measurements. Integration remains the current holder's next action.
