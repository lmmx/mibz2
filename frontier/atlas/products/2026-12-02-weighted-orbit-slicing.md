# Output-boundary queries need lengths, not composed words

**Operation:** `weighted-orbit-slicing`. **Disposition:** exact reference operation
and structural witness; no measured consumer speed, current decoder price or
production adoption. This applies weighted binary lifting to the existing labelled
interval contract, without a novelty claim for binary lifting itself.

## Contract

A permutation `p` of original coordinates `[0,n)` is represented by translation
bands. A base row `x` emits an externally owned finite word `U(x)`, possibly empty;
its certified nonnegative length is `w(x)`. Weights and displacements are constant
within each weighted band. Different words with the same length may share a band.
Lengths are a trusted input contract: the weights-only constructor cannot verify
an unrelated external word store. The finite checker derives every weight from
its actual word. A DAG adapter would need to retain or validate the corresponding
length certificates and all word-store costs.

Given start row `x`, explicit visit horizon `H` and byte offset `q` between zero
and the finite trace length, return `(s, p^s(x), t)`. Here `s` is the largest prefix
visit count at most `H` whose emitted length is at most `q`, and `t` is the residual
within the next word. At the total length, return the exact endpoint `(H,p^H(x),0)`,
even after trailing empty words. Interior offsets therefore point to a positive
word. Arbitrary cycles, fixed points, revisits, all-empty traces and `H=0` are valid.

An output interval `[a,b)` is consumed as lazy `(original row, word begin, word end)`
slices. The original words supply the requested bytes. A new boundary query after
each positive fragment jumps over empty runs. The iterator stores no decoded
transcript, and query construction never reads the emitted payloads.

The horizon and visit count cannot be replaced by a row-only stop rule: on a
fixed point emitting `a`, offsets 0 and 2 of a two-visit trace have the same row
and within-word offset, but delimit two bytes. Nor can equal weights certify
word equality: identity rows emitting `a` and `b` merge as one weighted band but
must still emit distinct bytes. This index is an exact quotient for **boundary
queries**, not a replacement for labelled emission or an RLE1 state summary.

## Construction and proof

The primary source is [labelled interval composition](2026-12-01-labelled-band-composition.md),
pinned by the acquisition to `460bed2c5f6de1b773fa58e0aeee76ccff84b551`.
Replace ordered word concatenation by integer addition. For `q(p(x))` the new
weight is `w_p(x)+w_q(p(x))`: this is the length homomorphism of the original
operation. Intersect sorted first-image and second-source intervals, translate
pieces back into original coordinates, then merge adjacent pieces with identical
`(displacement, weight)`. Coverage and bijection follow from the same partition
refinement proof. Coalescing preserves exactly the two observations needed here.
No word identifier, concatenation DAG or semantic word comparison is constructed.

Table `j` represents `2^j` base visits, their destination and their total emitted
length. Squaring proves that invariant inductively. To advance `H` visits, apply
the tables for the set bits of `H` at the evolving original row. To locate `q`,
consider powers in descending order and accept a prefix extension precisely when
its visits stay within `H` and its weight is at most the remaining offset.
Nonnegative lengths make feasible prefix lengths downward closed. Standard binary
lifting therefore reaches the largest feasible prefix; zeros are accepted, not
mistaken for a stopping condition. The next base weight is positive for an interior
query, since otherwise that prefix would not be maximal. Cycle splitting by powers
never changes this finite original-orbit invariant.

## Costs and structural limits

Let `L=max(1,bit_length(Hmax))`, `B_j` be the coalesced band count in table `j`,
and `T=sum B_j`. The comparison-based reference sorts image intervals at each
squaring and validates covers: construction is `O(sum B_j log B_j)` record work,
with linear transient records for each composition. Retained storage is `O(T)`
weighted records plus one source-endpoint directory per table. In a unit-cost
integer model, a boundary query takes at most `2 bit_length(H)+1` table lookups,
each `O(log B_j)`. A nonempty slice with `F` positive base-word fragments uses
`O((F+1)L log(max B_j))` navigation plus the requested byte copying and the
external word access cost. It need not visit zero-length words individually.

The common-refinement bound still permits
`B_j <= min(n, 1+2^j(B_0-1))`. Thus worst-case storage is `O(nL)`, not a general
compactness or cheap-construction theorem. A hypothetical packed layout with
32-bit endpoints, signed 64-bit displacement and unsigned 64-bit weight uses
24 bytes per band plus a 4-byte source-start directory entry: `28T` bytes, before
container metadata, alignment, table offsets, original word IDs/payload/DAG,
allocation overhead and construction scratch. No image-order directory is
retained. The actual Python tuples/objects are not this packed layout.

Arithmetic is exact Python integer arithmetic; its bit costs must also be charged.
The large-horizon fixture's total exceeds 64 bits, so that fixture specifically
**does not qualify** for the 28-byte packed estimate. Any fixed-width implementation
must check every accumulated weight and validate its label-length certificates.

A strict structural separation exists from full labelled powers. For rotation
`p(x)=(x+1) mod n`, all words have length one, with `b` at row `n-1` and `a` elsewhere.
Every weighted power has uniform weight `k`: its canonical map has two bands, or
one when `k` is divisible by `n`. The full labelled operation needs
`min(n,k+1)` bands because the exceptional byte occurs at different word positions.
At `n=64,k=32`, the recorded counts are 2 versus 33; at `k=64`, 1 versus 64.
This is a count comparison, not a timing or memory measurement of two packed
consumers. The full-reference raw counts agree with the earlier receipt's semantic
minimum on this family; no such minimality is inferred for other fixtures.

## Frozen evidence

Registration: `9935780f`; tested implementation and checker: `812a1db2`.
The [probe directory](../../../research/permutation-product-probes/weighted-orbit-slicing/)
contains the registration, implementation, checker, resource record and raw JSON.
The source hashes and exact tested commit are embedded in `data/finite.json`.

- 2,127 exhaustive permutation/weight assignments through `n=4`, weights `{0,1,2}`;
  all starts, visit horizons `0..2n+1` and every output boundary.
- 500 seeded heterogeneous-word inputs through `n=32`, including arbitrary cycles.
- 82,376 finite traces, 452,239 boundary checks, 703,306 interval emissions;
  1,919,292 requested bytes compared with an independent dense oracle.
- All intervals on the exhaustive cases through `n=3`; every single-byte interval,
  complete interval and a middle interval for `n=4`; additional seeded intervals.
- 16 malformed domain/image/weight/horizon/query fixtures refused; zero failures.
- Rotation guards for `n=2..64`: equal-length distinct labels, all-empty labels and
  unequal-length runs match the independently expanded labelled reference at every row.
- A 257-row rotation with 256 empty words and one word of length `10^12`, over
  `2^40` visits, uses 41 two-band tables. Four interior queries use 43 table lookups
  each, and the endpoint uses one, without allocating the hypothetical payload.
  This is a weight-only arithmetic fixture, not evidence of storing or emitting
  a trillion-byte word.

The finite run used 7.32 seconds and 14,336 KiB maximum RSS, within the frozen
600-second/512-MiB cap. Those are checker resources, not constructor/consumer
benchmark timings. The unavailable shell timing wrapper was replaced before the
first probe execution; no assertion or frozen rule was changed.

## Reusable connection and remaining question

The result supplies exact byte-boundary descriptors for a finite labelled walk,
including zero-weight plateaus and periodic visits. Constructor and decoder-
composition work can use it to compare byte-balanced chunk seeds against existing
visit-balanced lanes without constructing full shortcut words. It does not provide
RLE1 boundary state, CRC state, output allocation, cheap seed construction, or a
paid parallel-decoder win. The next discriminating question is whether real retained
Open/band maps keep weighted power tables small enough to pay for chunk seeds;
that empirical construction/consumer comparison belongs to the existing programmes.
No new adoption task or catalogue price is created from this unpriced operation.
