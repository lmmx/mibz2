# Protocol — last-column induction onto first-column context sections

Investigation `permutation-product-discovery--context-section-band-correspondence`.
Frozen before any check was run. Diagnostics and mathematics only: no timing,
no Wikidata decoding, no per-block band check (that is the first check of
`derived-column-rle-constructor`, which this explains rather than duplicates).

## Question

`v4d_endpoint_direct7` induces forward `FL`, given as a labelled interval
exchange whose pieces are the maximal last-column runs (`L`-runs), onto
`A = I(w) ∪ {p}` (`w` the top trigram, `I(w)` the first-column interval of
rows whose rotation begins with `w`, `p` the primary row). On the 116
held-out blocks it leaves 741,512 surviving bands; `derived-column-routing`
reports `r(L_D) = 741,399` runs of the derived column on the same blocks.

## Predictions (stated before checking)

P1. With `A = I(w)` the surviving bands of endpoint induction are in
bijection with the maximal runs of `L_D`: `S = r(L_D)`.

P2. With `A = I(w) ∪ {p}`, `p ∉ I(w)`, `p` on a cycle meeting `I(w)`, and `s`
the unique `w`-row whose forward return passes through `p`:
`S = r(L_D) + 1 + ν(s)`, where `ν(s) ∈ {0,1,2}` counts the neighbours of `s`
(in row order) that lie in the same coarsest derived band as `s`.
If `p ∈ I(w)`: `S = r(L_D)`.

P3. The coarsest band partition of the induced map on `I(w)` (maximal
intervals of constant label and unit-slope image) has exactly `r(L_D)`
pieces, i.e. the itinerary partition produced by elimination is never finer
than the coarsest one on a context section.

## Oracle and cases

- Elimination: the frozen v4 Stage 1 reference
  `research/permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py`
  (`endpoint_first_return`, spirals on and off), counting `surviving_nodes`.
- `L_D`: computed independently by walking `LF` backwards from each `w`-row to
  the previous `w`-row; runs counted on byte strings.
- Cases: every primitive cyclic word up to length 12 over alphabets of size
  2 and 3 (one representative per conjugacy class, every rotation tried as the
  primary row), every factor `w` of length 1..3 occurring at least once;
  plus seeded random primitive texts up to length 400, and non-primitive /
  multi-cycle columns recorded separately (P2 is not claimed for them).

## Decision rule

Any case where P1, P2 or P3 fails is a counterexample, kept verbatim in
`data/` and reported; the theorem is then restated to the largest class
that passes. No case is discarded.
