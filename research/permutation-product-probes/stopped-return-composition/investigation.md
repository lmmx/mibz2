# Stopped first-return composition: frozen question and budget

Baseline: cb6fc017f0441e3878387bc6c75c908c36661396. Sources: the labelled-band
composition and sparse-labelled-coordinate receipts. Their additive refinement
bounds require injective first-map images. This investigation asks whether
absorbing first-return doubling retains that precondition, and supplies an exact
alternative if it does not. It does not repeat ordinary permutation composition
or implement another decoder constructor.

## Contract frozen before execution

A total interval translation map partitions [0,n) into bands with in-domain
images and constant emitted byte words; images may overlap. Compose f then g,
emitting U(x) followed by V(f(x)). Test the proposed exact raw fragment formula
B_out = B_f + sum over internal g boundaries c of #{f bands with image lo<c<hi}.
This implies B_out <= min(n, B_f B_g), with an overlap-sensitive refinement.
Compare to the existing injective additive bound and seek a strict counterexample
within absorbing powers of permutations (not merely arbitrary functions).

For permutation p and anchors A, define absorbing g(x)=x, word empty on A;
g(x)=p(x), word label(x) elsewhere. Start an anchor return with one p edge,
then apply g^(2^j), stopping emission on entering A. Require exact destinations,
ordered labels, and return times against a dense one-edge oracle, including
fixed points, multiple cycles, cycles disjoint from A and marked starts outside A.
The latter must be classified unreachable rather than silently accepted.

## Finite falsifier and disposition

Before running: exhaustive permutations/nonempty anchor subsets through n=6
with deterministic row-distinct and repeated labels; exhaustive general maps
and binary labels through n=3 for composition; 1,000 seeded arbitrary cases
through n=64. Search absorbing powers through n=7 for a strict violation of the
old additive bound; a bounded search with no witness is only a scoped negative.
Reject malformed source covers, out-of-domain images and missing anchors.
Any failed exactness assertion blocks a positive result until repaired and
recorded. Preserve failed runs and amendments. No runtime-speed claim.

Budget: 45 minutes implementation/analysis; 300 CPU seconds and 512 MiB per
checker invocation, at most three invocations after implementation. Report
representation and scratch costs, including DAG/word bytes. No production,
workstation, catalogue, unsafe-code or permission change.

## Pre-run refinement from proof analysis

The absent bijection does not alone refute the additive bound: every non-anchor
has at most one preimage under an absorbing power, and a source boundary inside
an anchor component is removable (identity, empty word). Therefore any interior
boundary of an anchor-coalesced second power has at least one non-anchor neighbour,
so at most one first-map image crosses it. Proposed stronger result: additive
composition survives for absorbing powers after anchor identity coalescing.
Test this positive theorem, retain a general-map counterexample as the contrast,
and bound the n=7 search to its first 256 permutations (32,512 anchor cases),
rather than spend the budget searching against a proved invariant. This amendment
precedes all checker execution; original contract and budget remain intact.

## Run 1 and follow-through

Run 1 passed: 398,595 absorbing squares, 422,329 anchor returns, 5,898 general
map pairs; no additive-bound violation for absorbing maps; the explicit general
map witness has 4 output bands against the old bound of 3. Resource use was
17.99 CPU seconds / 11,736 KiB. Preserve this result as run1-finite.json.
The mathematical result warrants a reusable entry point: add band-only anchor
freezing and first_returns, validate anchor intervals, and rerun the same suite
against the entry point as invocation 2. No changed verdict or decision rule.

## Run 2 and final cost falsifier

The band-only entry point passes the unchanged finite suite, plus eleven invalid
map/anchor fixtures (31.50 CPU seconds / 12,032 KiB). The proof also exposes a
separate limitation: absorption can make all intermediate maps require n
translation records although the final return on one anchor is one record.
Invocation 3 checks the analytical rotation family n=2..64, k=1..2n only; it
is a representation-size witness, not a timing comparison or new constructor.
