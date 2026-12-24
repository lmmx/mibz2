# Put the head command in the incoming address

**STOP at construction.** On the held 116 Wikidata Open blocks,
one third of visits disappeared, but fewer than one quarter of
code emissions. Under the reconciled 0.5.35 prices this pays at
most **0.549519 ns per physical row** for a 3% gain. The queue
constructor alone added **0.584787 / 0.586883**. This is a
conditional machine-price screen. There is no measured whole-call
speedup, physical result or decoder change.

[Registration and lock](REGISTER.md) · [proofs](Adjacent.lean) ·
[raw graph counts](oracle.txt) · [paired charges](measured.txt) ·
[decision boundaries](sensitivity.txt)

## Output first

The inverse must deliver the original bytes in primary order, apply
RLE1, check length, block and combined CRCs, and preserve errors,
bounds and all resource refusals. A complete program must also handle
the marked component or take the original fallback on a disconnected
permutation. A one-to-one correspondence between physical graph rows,
dependent visits and writer commands is unnecessary.

Start with a permutation π on m rows and arbitrary command words W.
A row x currently stores its own code and its next address π(x).
The tape gets only the code. If a closed link at y contains
`(target, suffix)` then a predecessor x can reuse that link, even
for a long suffix, without encoding every possible pair of words.
The preceding tape item already has **x** in its low field. Store
`W(x)` in a side array addressed by x and use the *entire* outgoing
payload for y. The mark seeds the first item. Keep the last target
across page and segment boundaries. This moves one lookup off the
dependent chain and adds logical traffic. The previous item must be
available in actual readout order.

This differs from [a fixed graph with a narrower link](../wired-link-encoding/)
and from [a complete literal vocabulary](../fenced-prefix-links/).
The difficult part of [ordered literal contraction](../../permutation-product-probes/alphabet-dag-literal-contraction/)
was paying for a separate pass. Here the only graph constructor is
the original per-letter queue traversal in a different order.

## A reusable two-count cost map

Let t be a stage assignment, with final stage h. Stage zero is an
opaque explicit command. Positive earlier stages are closed literal
intervals. Stage h is implicit and includes *all* commands in a chosen
queue. Queues are ordered by last letter, which can differ from the
first letter. Let P include every physical anchor. For y = π(x), cut
the arrow x → y exactly when

```text
y ∉ P   and   t(y) < t(x)   and   (t(x) = h or t(y) > 0).
```

Let E count those cuts from earlier x, J the cuts from final x,
Q the number of gathers and H the number of final sources. Every
cut hides its unique target once. Each maximal path terminates,
including on disconnected cycles. Every final source survives.
Writing V for visits and I for separately emitted dictionary codes,

```text
V + E + J = m
I = V + J
I + E = m
```

A late miss writes only the implicit head. A hit also writes the
explicit suffix. All other surviving words issue one code each.
The true byte count is unchanged. Recovered words and visit count
remain separate from the edits and expanded length.

[Adjacent.lean](Adjacent.lean) reduces the eligibility predicate to
the first-return equations of [Fence.lean](../fenced-prefix-links/Fence.lean).
Raise every stage by one and additionally protect a zero when its
unique predecessor is outside h. These are mathematical pins only.
The reduction proves the two balances and inherits exact first-return
spelling for any solution of the local equations. Adjacent readout
then has its own induction over arbitrary linked tapes with a supplied
seed. These theorems concern the model. They do not assert correctness
of an unimplemented edited writer.

For training and for any proposed colouring use two sparse measures
on pairs of **queue letters**, dropping pinned targets. R counts all
arrows and S counts literal to literal. Let A and B count all and
literal sources per queue. Write c for queue colour. Then

```text
E = Σ S[a,b]  [0 < c(b) < c(a) < h]
J = Σ R[a,b]  [c(a) = h, c(b) ≠ h]
H = Σ A[a]    [c(a) = h]
Q = H + Σ B[a] [1 < c(a) < h]
```

This charges unsuccessful reads and all copies of a word, including
at hidden sources. [measures.rs](measures.rs) is executable. Local
search in [fit.rs](fit.rs) uses only the first 117 enabled blocks.
Every prediction on every enabled block is checked against a walk
of the original arrows in [book.rs](book.rs).

## Building the graph

The literal book starts empty. For each positive early layer whose
size is a, let w be the previous number of slots. Allocate a gap
at w if w > 0 and a sequence of a intervals of width w+1. In each,
IDs below the final singleton prepend that letter to a previous word.
Holes remain unused. If the final size is D, original opaque
commands are shifted by D. For g original codes let F = D+g.
The last layer starts at F+1. A failed final lookup uses 2F+1.
Require that value strictly below the original stop. On B, D = 4,010.

Initialise unfilled rows to all ones. For a source with original
target y, a threshold f and base k, write

```text
(k << bits) + min_unsigned(edge[y], (f << bits) + y)
```

Final sources use k = F+1 and f = F, and store the unmodified
u16 code in `side[x]`. Protect all 96 pins between stages, including
after stage zero. The gap avoids ties that silently choose a wrong
low field. Count actual selections in eight accumulators plus a
scalar tail, including partial epochs. Reorder AA groups back to
original queue order. Preserve the original first and last target
of each band. This alone would **not** implement edits inside a
changed interval. See the explicit obstruction below.

[paid.rs](paid.rs) uses safe stable Rust on the production queues.
The baseline and candidate use the same original m, dictionary,
bands and replay order. Both alignments show a stock dword widening
and a candidate vector gather, unsigned minimum and addition in the
[compiled loops](kernel.txt). The timed part includes clearing the
graph, side writes, grouping, pins and the true count. Allocations,
dictionary deployment, side reads, page growth, traversal, validation,
interval remapping, edits, CRC and fallback have no **added** cost in
this optimistic screen. All original work remains priced except for
the specified saved visits and emissions.

## What changes the decision

Use [ledger.py](ledger.py) to invert the *same* planner and overlap
as the [preceding study](../fenced-prefix-links/cost.py). On fresh
10T direct, M = 106,270,324 physical rows at ×4, 838,800,784 output
bytes. The common base is 146.807 ms on the model scale. The observed
137.843 ms reference is a different number. The 3% and 10 GB/s
targets require 0.476422 and 6.807078 net ns per physical row.
No refit, duplicate page charge, visit slope as kernel cost or
change of band count is involved.

Let c be the chase price, s the avoidable per-code part of spelling,
w the marginal wire price, r the paired constructor ratio, p the
fraction of successful late joins whose second emission is really
eliminated, and a all additional work in ns per physical row. The
decision inequality at a required net saving b is

```text
c (E+J)/m + s (E+pJ)/m  ≥  b + w (r−1) + a .
```

This is a machine-price statement, not a cycle lower bound. The
proposed writer has p = 0. The wire transfer follows the same
marginal convention throughout, including the sensitivity cases.
The constant per-band part gets no credit. The Python replay checks
the p = 0 wall result directly against the stage planner.

|Held-out B|Default|JCC32|
|---|---:|---:|
|Stock sum of medians, ms|7.904|7.953|
|Candidate sum of medians, ms|19.943|20.111|
|Ratio|2.523|2.529|
|Paired block bootstrap 95%|2.478–2.572|2.476–2.589|
|Maximum ratio for p = 0|2.431|2.431|
|Residual ns/m at p = 0|−0.0353|−0.0374|
|Minimum p even when a = 0|18.89%|20.01%|
|If p = 1, central residual|0.1515|0.1494|
|If p = 1, fixed 117 core-ms|−0.2155|−0.2176|
|If p = 1, earlier pair sensitivity|−0.3459|−0.3480|

The 10,000 block resamples describe heterogeneity conditional on
these VM pairs. They have no coverage guarantee on an i9. A marginal
wire price below 0.3608 / 0.3595 would reverse the p = 0 *constructor*
screen. At 0.294 the residuals are positive. At 0.453 both fail.
The current measured central 0.383914 is fixed in advance.

B gives m = 13,525,480, E = 3,266,220 and J = 1,242,359 held.
This leaves 9,016,901 visits and 10,259,260 emissions. Across the
canonical ×4 the corresponding pre-edit counts would be 70,685,076
and 80,164,808. These are logical counts from four copies. Every
one of the 233 enabled x1 programs fits, and the other 198 WD and
21 guard blocks in the production census get zero credit. This
constructor does not claim a new admission or guard timing.

[The sensitivity calculation](sensitivity.py) gives every pair with
a literal head and literal-only tail a free combined emission.
Even including all earlier literal compounds, at most 454,976 held
joins qualify. Remaining margin is 0.0331 / 0.0310 ns per row.
Relative to the already credited 2V-byte tape, writing and reading
4V instead and reading H side entries adds 4V+2H = 39,281,660
logical bytes. If serial, they would need 87.7 / 93.6 GB/s per
worker, before doing any combination or edit. This is a conditional
throughput requirement. It could change with overlap or a different
representation. It is not a claim that all bytes reach DRAM.
Side writes were already paid. Against the actual stock tape, raw
capacity changes by 4V−2m plus the 2m-byte side plane before page
rounding. The totals sum per-block requirements, not simultaneous
live memory. Even granting all joins as fused and all new readout
costs for free leaves over 656 core-ms to find for 10 GB/s.

## Obstructions and scope

[tiny.py](tiny.py) checks every permutation, six label types and
every pin subset through four rows, 508,332 cases. It validates each
component independently. The fixture 0 → 1 → 2 → 0 with side
command 257 at 0, literal 1 at 1 and side literal 4 at 2 must begin
with (257,1). Indexing by the **outgoing** address emits (4,1).
An unprotected zero can hide the mark. An unshielded empty code can
tie on the high field but choose the wrong destination. A shortened
jump from original rank 1 to rank 2 crosses the query [1,2). A
complete implementation would need original comparison semantics
and edits inside any absorbed word. A new mechanism must either
avoid the added address crossing or combine genuine mixed commands
at a measured price. No downstream consumer or physical review is
warranted for this constructor.

## Reproduction

Run `bash replay.sh` here for a deterministic local audit. Add
`--live` in a checkout with the pinned history, canonical
`corpora/wikidata.bz2`, Rust 1.99.1, Lean and mathlib. It regenerates
the training digest and table, checks every frozen row and compiles
both proofs with warnings fatal. [The observer](observer.rs) runs
only in a disposable export. The unmodified decoder still handles
the output and CRC. Candidate correctness here ends at the exact
pre-edit program and AA group boundaries.

`bash time.sh` makes a separate export and prints its path. Its
two TSV files are a **new** run. The frozen files are immutable.
To inspect both binaries run `python3 -B ../fenced-prefix-links/whole/asm.py
default=$t/default.s jcc32=$t/jcc32.s` with t set to that path.
One initial export failed to compile due to the stale name of the
capacity predicate. No pairs existed. The corrected source 9ceedb9cf
produced the sole timed run d24f6394f on CPU 2 of a Xeon Platinum
8573C VM with the Skylake target and LLVM 23.1.1.
