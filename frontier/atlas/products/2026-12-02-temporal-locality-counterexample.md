# Equal transition matrices can hide an arbitrarily large temporal-locality gap

**Operation:** `equal-transition-euler-cache-gap`. **Disposition:** constructive
obstruction and exact reference oracle in an explicit block-cache model. This
is not a measured decoder speedup or a BWT-realizability result.

The near-Monge and coarsened partition investigations compute exact coarse
transition matrices and internal-edge objectives. Those quantities do not
specify temporal reuse. The construction below fixes the *entire* three-slab
transition matrix, every slab size, a single cycle, marked row, dense table bytes
and emitted output, while varying two-slot LRU misses by a factor of k.
It preserves the prior receipts' exact objectives and frozen consumer verdicts.

## Model and original-coordinate contract

Let k be any positive integer, n=6k, with contiguous slabs
A=[0,2k), B=[2k,4k), C=[4k,6k). Each slab is one atomic block in a fully
associative, demand-only cache holding two blocks with LRU replacement. A step
accesses the current row's block, emits its one-byte source label, then applies
p. The labels are all byte 120. Both permutations start at row 0, have one
n-cycle, and emit exactly n bytes per lap. A cold lap begins empty. A steady lap
begins with the state left by a complete previous lap; misses on subsequent laps
are identical.

This is a block-transfer model, not an i9 cache model. Block size is 2k rows and
grows with k; the unbounded ratio does **not** hold with fixed hardware line
size merely by making the permutation larger. For u32 destinations k=8 has
three 64-byte blocks and provides a finite 8:1 steady-miss witness in this
idealized two-line cache. It predicts no actual timing ratio: prefetch, label and
output interference, associativity and execution overlap are absent.

The product is the ordinary dense p array and one source byte per row, in the
original coordinates: 4n+n=30k bytes when n fits u32, plus identical marked-row
and slab-boundary metadata. No compressed representation, transcript lookup,
coordinate conversion or output elision is used by the conceptual consumer.
Python object storage in the reference is larger; these are explicit packed
field counts, not measured allocations. The mathematical family has no u32
restriction; fixed-width byte accounting applies only to its stated range.

## Constructive pair and proof

Use symbols A,B,C for slab names. Define these *circular source sequences*:

    high(k) = (ABCACB)^k
    low(k)  = AB(CB)^k A(BA)^(k-1)(CA)^k, with the final A deleted

The deleted A is the endpoint of the closed Euler walk, not a lost source
visit. In either sequence, assign the j-th occurrence of a symbol its j-th row
inside that symbol's slab, beginning at j=0. Wire each assigned row to the next,
including the final-to-first edge. This uses every row exactly once and therefore
constructs a bijection with one n-cycle. The first A is row 0. This occurrence
assignment is a constructor specification; the resulting consumer navigates p
directly, and the constructor's temporary row-order list is charged scratch.

Each word contains 2k occurrences of each symbol. Each of AB,BA,AC,CA,BC,CB occurs
exactly k times, including the wrap; AA,BB,CC never occur. For high this follows
from its six-edge motif. For low, start with the k round trips AB/BA and k round
trips AC/CA at A, and insert k round trips BC/CB at the first B. Thus both have
exactly

    W = [[0,k,k], [k,0,k], [k,k,0]].

Every union of j of the three slabs has exactly k*j*(j-1) internal edges in
both arms. Consequently every contiguous coarsening of these three slabs has
the same internal-edge objective and the same size-derived penalty, HHI or
random-mixing null. This does not assert equality of finer row-level objectives.

For a circular trace with unequal adjacent symbols, a two-slot cache contains
exactly the previous two symbols, which are distinct. The next access misses
iff it differs from the symbol two positions back. In high, the cyclic miss
pattern for the motif ABCACB is `miss,hit,miss,miss,hit,miss`: four per motif,
hence **4k**. In low there are only four changes introducing the third symbol
into the current alternating pair: the first B, first C, A after the BC run,
and C after the AB run. All remaining accesses alternate within the resident
pair. Hence there are **4** misses. This argument includes k=1, where the
middle AB repetition is empty.

The first cold lap adds one miss in each arm: high's first B, or low's initial A.
The exact cold counts are **4k+1** and **5**. The steady ratio is therefore k,
and the cold ratio is (4k+1)/5. Rotation of the marked start leaves the *steady*
count unchanged; it need not preserve the stated cold formulas. Reversal also
preserves the steady count, since the all-distinct triple condition is symmetric.
One-slot LRU misses on every access in both arms; three-slot LRU has three cold
misses and zero steady misses. These controls locate the distinction at two slots.

An estimator seeing only W, sizes, cycle length, marked row, constant labels and
dense bytes cannot determine these miss counts. More strongly, no fixed
multiplicative approximation factor c can cover both for every k: the intervals
[4/c,4c] and [4k/c,4kc] are disjoint once k>c^2. This is an information obstruction
for that descriptor/model, not a universal decoder or constructor lower bound.

## A usable exact repair to the descriptor

`cyclic_two_slot_misses(word)` first collapses adjacent equal symbols, also
merging the first and last runs. Repeated accesses inside a run do not change
LRU state after the first access. With at most two distinct symbols, steady
misses are zero. Otherwise, apply the preceding distinct-triple test to the
circular run sequence. This is an exact two-slot miss oracle, including self
transitions and cycles that omit one or two slabs. Its reference costs O(n)
time and O(number of runs) scratch; a streaming implementation could retain
boundary state, but is not implemented here.

When every permutation step changes slab, `no_self_row_misses(p, slabs)`
computes the same value without materializing cycle order:

    M = sum_x [ slab(x) != slab(p(p(x))) ].

It uses two destination reads per row and O(1) counter storage after validation.
The reference validates the bijection by sorting, paying O(n log n) time and
O(n) scratch. For multiple cycles the sum refers to each cycle warmed separately;
it makes no assertion about interleaving or transferring cache state between
cycles. A two-cycle fixture checks that distinction. The oracle rejects self
transitions rather than silently applying the shortcut outside its contract.

Thus ordered triples (or run-collapsed triples when there are self transitions)
supply information genuinely missing from W. Computing them from a real decoder
representation is additional paid work; no cheap selection mechanism or useful
hardware correlation has been established.

## Verification, provenance and limits

Sources read at `458294d5dd2712301973ccf472074c7c0b28c544`:
[near-Monge partitions](2026-12-02-near-monge-permutation-partitions.md) and
[coarse-near-Monge consumers](2026-12-02-coarse-near-monge-consumer.md).
The [frozen contract](../../../research/permutation-product-probes/temporal-locality-counterexample/registration.md)
is commit `1b835da87bfff0be31c4858ad6d5945f8509f268`.
Implementation and raw evidence are pinned by commit `7446a297` on
`research/temporal-locality-counterexample` (full SHA in the delta).
Run:

    python3 research/permutation-product-probes/temporal-locality-counterexample/check.py

The checker uses no external dependencies. Its timestamp-based LRU simulator is
independent of the run/trigram formula. The deterministic
[raw JSON](../../../research/permutation-product-probes/temporal-locality-counterexample/data/finite.json)
has SHA-256 `ab7133c4a50c2b0270fb2d4933afdfde7e87c75df419d51faa5fccc1d23bc5cf`.

- 262 family instances: both arms for k=1..128,256,1024,4096; exact single cycles,
  matrices, all eight slab unions, labels, footprints and both orientations.
- 936 marked rotations for k<=12, all with invariant steady misses.
- All 29,523 ternary words of lengths 1..9: oracle equals the independent LRU
  simulation, and lifting preserves the exact original word.
- 15 invalid fixtures rejected; empty trace and a separate multi-cycle fixture
  handled; zero failures. Recorded budget use: 1.1373 CPU seconds, 16,224 KiB
  maximum RSS for the final checker invocation (not a consumer benchmark).

| k | rows | low cold / steady | high cold / steady | steady ratio |
|---:|---:|---:|---:|---:|
| 1 | 6 | 5 / 4 | 5 / 4 | 1 |
| 8 | 48 | 5 / 4 | 33 / 32 | 8 |
| 128 | 768 | 5 / 4 | 513 / 512 | 128 |
| 4096 | 24576 | 5 / 4 | 16385 / 16384 | 4096 |

Band counts are deliberately **not** matched: at k=8, low has 8 translation
bands and high has 47; the JSON records every count. This precludes treating the
pair as a band-count-controlled experiment, or predicting compressed consumer
costs from it. The constant-label, single-cycle permutations are arbitrary
labelled bijections, not asserted BWT-derived instances; in particular constant
labels impose strong additional constraints in a genuine BWT transform.

The useful next question is whether an already available BWT/run-space primitive
can expose temporal reuse information at acceptable paid cost under a realistic
cache model. This receipt supplies a falsifier and exact reference for that
question, without opening a new adoption or hardware obligation.
