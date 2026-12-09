# Two successor edits change at most two anchored return records

**Operation:** `two-edge-swap-return-repair`. **Disposition:** conditional exact
reference operation, local-edit theorem, and two information-loss counterexamples.
No decoder price, BWT-validity preservation, compact constructor or adoption claim.

## Contract and use

Let p be a permutation on original coordinates [0,n), with a finite byte word
L(v) emitted on leaving row v. Words may be empty or multibyte. A nonempty fixed
anchor set A meets every cycle of p. Its labelled first-return record at a is
(a, next anchor, positive original-edge count, ordered emitted word).

Swap p(x) and p(y), for distinct source rows x and y, leaving source labels fixed.
The product is again a permutation p'. Given exact old first-return records and
certified locations of x and y within their old return paths, the operation
repairs at most two source-anchor records. It also returns the exact labelled
cycle detached from old-anchor coverage, when one is created. A supplied marked
row keeps its original coordinate; a marked row in the detached fragment no
longer belongs to any old-anchor return path. The operation does not infer a
marked stream length, convert arbitrary permutations into valid BWT instances,
or claim that all cycles should be emitted as one decoder stream.

The [reference](../../../research/permutation-product-probes/return-edge-swap/repair.py)
accepts a map of certified old records and two `Location` witnesses: preceding
anchor, original-step offset, edited source row and old successor. Return words
are persistent concatenation DAGs with positive step counts, allowing cuts by
original edges even when some labels are empty. A homogeneous leaf stores one
source word and its repetition count. The operation returns only changed records
and an optional detached-cycle record; it does not copy the whole input map,
traverse a permutation, materialise rows or expand emitted bytes.

This is a reusable edit adapter for controlled finite-permutation perturbations
and already-labelled return products. It complements the existing
[first-return contract](2026-11-30-labelled-return-bands.md) and
[stopping/coverage distinction](2026-12-02-stopped-return-composition.md).
Persistent sequence concatenation and splitting are standard primitives, not
novel results claimed here. Interior-coordinate discovery remains a separate
obligation; the operation does not supply a free locator.

## Repair theorem

Old first-return paths partition the source rows: every row lies on one cycle,
every cycle meets A, and consecutive anchors cut that cycle into disjoint paths.
Write a path's sequence as the rows whose labels it emits, excluding its target
anchor. Each edited row therefore belongs to exactly one preceding anchor.

**Different preceding anchors.** Write the two paths as X | U and Y | V, where
X ends at x and Y ends at y. If their old targets are b and d, the new paths are
X | V -> d and Y | U -> b. Every internal adjacency is unchanged; the two
new concatenation seams are precisely x -> p(y) and y -> p(x). No interior
row is an anchor. All other anchored paths contain neither edited source and
remain unchanged. The two new paths redistribute the same source rows, so every
new cycle still meets A. The return permutation on A simply exchanges the two
old targets, with correspondingly ordered labels.

**Same preceding anchor.** Order the edited positions so x occurs before y.
Write the old path X | M | V, with X ending at x and M ending at y. Then M
starts at z = old p(x), is nonempty and contains no anchor. The repaired anchor
path is X | V with its old target, and M is a closed cycle starting and ending
at z. Only one old-anchor record changes. Exactly the rows of M lose coverage;
no other cycle can lose coverage because every other adjacency is unchanged.
Adding the single new anchor z restores complete coverage, represented by the
returned cycle record. Under the fixed old set A the cycle remains explicitly
uncovered, rather than silently discarded. This also covers adjacent edited
rows (a detached fixed point), an edited last edge, and one-anchor cycles.

The proof is independent of label equality and word length. Step counts remain
positive although emitted words may be empty. It establishes a constant bound
on **changed return records**, not on their emitted byte lengths, old-word
construction, band fragments, coordinate search or compressed space.

## Two necessary information qualifications

Coverage is substantive. With A={0} and labels a,b,c,d, permutations
p=[1,0,3,2] and q=[1,0,2,3] have the same old record at zero, emitting `ab` and
returning to zero. Swap the successors at rows 1 and 2. Their new zero returns
emit `abdc` and `abc`, respectively: the omitted cycle's contents matter.
The local operation requires full old coverage (or a separately supplied exact
summary of omitted cycles); the visible old anchor map alone cannot repair this
case. The reference rejects a location whose preceding anchor is absent, but
cannot certify global coverage from local records.

Even full coverage does not reveal interior row locations. On three rows with
all source labels `a`, p=[1,2,0] and q=[2,0,1], A={0}, both old records are
(0,0,3,`aaa`). Swapping successors at source rows 0 and 1 gives zero returns of
two and one steps. Thus endpoints, edge counts and complete emitted words are
insufficient by themselves. Location witnesses and original-step boundaries are
real extra inputs, not metadata recoverable from label equality. The reference's
local checks reject detectable shape contradictions; they deliberately do not
claim to certify an adversarial location or word DAG against an absent p.

## Costs and evidence

Each different-path update splits two persistent words and concatenates two
pairs. A same-path update makes two cuts and one concatenation. With valid DAGs
of heights h_x and h_y, the operation uses O(h_x+h_y) node visits and newly
allocated nodes, plus constant map lookups/records. The split is iterative, so
an unbalanced tree costs linear height without Python call-stack recursion.
There is no unconditional logarithmic claim. A homogeneous run leaf supports
its cuts in constant node work, even with a huge count. Output expansion still
costs the entire emitted size; empty labels do not erase original-step metadata.

Charge all original arenas and literal payloads, step counts, record and hash-map
storage, location discovery/certification, simultaneous old/new nodes, detached
fragments and any additional anchor directory entry. Python object overhead and
arbitrary-precision integer costs are real. The reference does not claim a packed
layout, measured memory saving or transcript-free construction of its input.
Dense row paths appear only in the checker that constructs fixtures and the
independent traversal oracle, never in the repair API. No full decoded transcript
is offered as a compact permutation representation.

The question, finite falsifier and budget were frozen at `a2e2f515`; baseline
`9a4df7bc2a169fa81d2b1e7863b30d07917d135e`. The
[investigation](../../../research/permutation-product-probes/return-edge-swap/INVESTIGATION.md)
and [raw deterministic result](../../../research/permutation-product-probes/return-edge-swap/data/finite.json)
preserve scope. Exhaustive permutations, every covering anchor subset and every
unordered source pair through n=6 were checked with two label regimes (distinct
single bytes, and repeated/empty/multibyte words). Five hundred seeded random
cases through n=64 add 12 swaps each. Across 738,056 edits:

- 2,593,224 anchor-record comparisons matched targets, step lengths and bytes.
- 538,447 different-segment edits preserved complete old-anchor coverage.
- 199,609 same-segment edits returned precisely the missing cycle; promoting its
  start restored coverage without modifying the other repaired records.
- Fifteen malformed local fixtures were rejected. Both missing-information
  counterexamples and the analytical homogeneous 2^60-step rotation passed.
- A 1,500-step skew DAG split retained exact step counts without recursive calls.

Zero failures. Reproduce with
`python3 research/permutation-product-probes/return-edge-swap/check.py --check`.
The source manifest and checker resource record are in that directory's `data/`.
Resource observations describe finite validation, not operation throughput.

This operation can support controlled successor-swap falsifiers without
rebuilding every old anchored summary, **when true location witnesses are
already available**. Whether useful perturbations preserve BWT structure, or a
paid row locator can make this economical, remains unmeasured. No mandatory
constructor, catalogue import or workstation run is created by this receipt.
