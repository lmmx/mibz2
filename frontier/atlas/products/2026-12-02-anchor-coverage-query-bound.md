# Cycle coverage has a tight point-query cost and a band certificate

**Operation:** `certify-anchor-coverage`. **Disposition:** proved scoped query
bound and an exact compressed certificate reference, with finite falsifiers.
No timing comparison, decoder price, corpus result or production adoption.

## Contract and why this is a separate operation

Let p be a permutation of integer coordinates [0,n), n>=1, and let A be a
known nonempty anchor set, a=|A|. Decide whether **every cycle intersects A**.
Equivalently, every non-anchor has a finite forward first arrival in A.
This fills a validation connection left explicit by
[stopped first-return composition](2026-12-02-stopped-return-composition.md):
returns on A always exist, but say nothing about cycles disjoint from A.

Coordinates and p are unchanged; source labels may be arbitrary and are not
read or altered. The result does not certify emitted words, BWT validity, the
marked start, requested output length or decoder stopping semantics. A periodic
BWT may legitimately decode from one repeated cycle. Therefore failure of this
stronger global property is **not a malformed-input rejection rule** for mibz2.
The arbitrary-permutation lower bound is not asserted for BWT-derived inputs.

## The exact deterministic point-oracle bound

Suppose bijectivity is promised and the only information about p comes from
queries x -> p(x). For fixed n and A, worst-case deterministic exact query
complexity is exactly n-a. Repeated queries give no new information. There are
no supplied cycle, inverse, interval or construction certificates in this model.
For a=n the answer is true without queries. A=empty is excluded: for n>0 its
answer is false without queries, so the formula would not apply.

**Upper bound.** Query each non-anchor once. In the resulting directed graph,
stop at anchors and detect cycles using ordinary path colours/memoisation.
The answer is true exactly when no cycle remains in the complement of A.
This uses n-a queries and O(n-a) stored entries. On a positive instance it also
computes the exact first-arrival distance D(x), between 1 and n-a.
No anchor's outgoing edge is needed. Validating the bijection itself is outside
this promised-oracle bound.

**Lower bound.** Answer fresh queries while maintaining a disjoint union of
directed paths, initially n singleton paths. A fresh query always asks for the
outgoing edge of a path tail. Answer with the head of a different path; this
joins two paths without making a cycle, preserving a partial bijection.
Initially n-a paths contain no anchor. Each answer reduces the number of
anchor-free paths by at most one. After q<n-a answers there is still an
anchor-free path, and at least two paths in total.

There are then two completions agreeing with every answer. Joining all paths
cyclically gives one cycle meeting A. Closing an anchor-free path on itself
and closing all remaining paths gives a permutation with a missed cycle.
Both are valid permutations of the same coordinates with the same labels.
Thus no exact deterministic algorithm can decide before n-a answers on this
adversarial transcript. The adversary may answer adaptively; the two final
completions establish consistency, not a change to a fixed observed input.
This is a query-model theorem, not a claim of a universal linear constructor
floor or a bounded-error randomised lower bound.

## A compressed input can escape that model

Supply p explicitly as B translation bands (lo,hi,delta), and a full partition
into T ranking records. A record either marks an anchor interval or stores
an integral affine expression D(x)=s*x+t on a non-anchor interval. Anchor
records use D=0. These ranking records define A; callers with an independently
specified anchor set must first check that their marked intervals agree.

The standalone reference validates source partitions and p's bijection by
sorting its translated image intervals and checking they partition [0,n).
It then checks positivity of D on non-anchor records and the recurrence

    D(x) = 1                       if p(x) is an anchor
    D(x) = 1 + D(p(x))              otherwise.

Refine at p's source boundaries, ranking source boundaries, and preimages of
ranking destination boundaries. On each piece both sides are affine, so equality
at its first and last integer rows suffices; positivity likewise needs endpoints.
Singleton pieces are checked at their one row. There is no row enumeration in
`certify`, and all arithmetic is exact integer arithmetic.

A positive integral D strictly decreases at every non-anchor transition, so a
missed cycle is impossible. Recurrence then identifies D with the actual first
arrival time. Conversely, if every cycle meets A, the dense first-arrival
distances always give a valid singleton certificate. Compactness is conditional:
this existence result alone does not promise few affine records.

There are at most B+T-1 pieces after source refinement. Since p is a bijection,
each of the T-1 interior destination boundaries adds at most one internal
preimage cut. The total K therefore satisfies

    K <= min(n, B + 2*T - 2).

This is the same interval-refinement principle as the
[sparse-coordinate adapter](2026-12-01-sparse-labelled-coordinates.md), applied
to a ranking certificate, not a new composition theorem. Sorting/lookup in the
reference costs O(B log B + (B+T) log(B+T)) record operations and O(B+T) scratch;
integer arithmetic also pays the actual coefficient bit lengths. It retains
B map records and T ranking records, endpoints, flags and every coefficient;
no dense coordinate or distance vector is hidden in the certificate checker.
The dense constructor in the falsifier is test scaffolding, explicitly O(n).
Construction, conversion and any eventual labels/consumer remain additional
paid costs. Python memory below is an execution-budget observation, not a packed
representation measurement or a speed result.

For p(x)=(x+1) mod n and A={n-1}, two map bands and two ranking records suffice:
D(x)=n-1-x on [0,n-1), and the final singleton is an anchor. Verification creates
three pieces even for n=10^12. This demonstrates a concrete escape through
explicit structure, not a fast method for discovering that structure on corpora.

## Reproducible evidence and next use

Source-receipt snapshot: `f9113c954811e66c2ed2142f51a298cb6a5c780b`.
Checkout base: `7c32a375bcde1c42ee4473f7c26124de9abc6935`; the reference is
standalone and imports no decoder or other probe code.
The [frozen investigation](../../../research/permutation-product-probes/anchor-coverage-query-bound/investigation.md)
is committed at `e0da8fdc9`; the executable falsifier before data is `87d7a7272`.
Run `python3 research/permutation-product-probes/anchor-coverage-query-bound/check.py`.
Raw outputs and resource observations are in the adjacent `data/` directory.
Post-result workspace audit replaced a transient n-entry complement construction
with a filtered comprehension at `b1173958d`; Run 3 repeats the same checks.

- 49,489 permutation/nonempty-anchor cases through n=6 agree with independent
  cycle decomposition and use exactly n-a point queries.
- All 25,181 positive cases yield accepted affine certificates. All 24,308
  negative cases reject fabricated positive distances; 24,308 shifted positive
  certificates are also rejected. Twelve malformed input fixtures are rejected.
- 7,182 distinct acyclic adversary transcripts cover every fresh query choice
  below n-a answers through n=6. Each has an agreeing positive and negative
  permutation completion. Repeated queries are omitted as information-free.
- The trillion-row rotation verifies with B=2, T=2 and K=3. Zero failures.
- Run 1 never executed because `/usr/bin/time` was absent. Run 2 completed in
  1.343 CPU seconds, with 9,216 KiB maximum RSS, inside the frozen 120 aggregate
  CPU-second/256 MiB limit. Run 3 reproduces every count after the workspace
  correction in 1.811 CPU seconds and 9,216 KiB max RSS; aggregate checker CPU
  is 3.154 seconds. No comparative performance inference follows.

This can be used as a coverage checker where a constructor already produces
compact first-hit distances, or as a falsifier for claims of sublinear global
coverage validation from point queries alone. Obtaining compact certificates
from upstream run/band construction remains unmeasured and conditional. There
is no request for another scan, hardware run or mandatory new claim. No novelty
claim is made for ranking functions or path-merging adversaries themselves.
