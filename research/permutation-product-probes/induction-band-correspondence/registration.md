# Registration: induction-band correspondence and upstream supply of derived columns

Frozen before any checker output. Investigation
`permutation-product-discovery--induction-band-correspondence`, mechanism
`last-column-induction-context-section-correspondence`. Diagnostics and mathematics only:
no timing, no constructor, no decoder change.

## Relation to the running constructor claim

`derived-column-rle-constructor` (branch `claude/derived-column-rle-constructor` at
`d76065b846e0c958879b6e7207402c91e1686f56`) measured block by block that `v4d`'s 741,512
surviving bands are `r_D + 111 + 2` with no non-maximal band. This investigation does not
repeat that census. It asks why the identity holds, which hypotheses it needs, and what the
correction term is in general.

## Question 1 (correspondence)

Contract. Cyclic BWT of a text (primitive single cycle first; non-primitive and multi-cycle
reported separately). `FL` given by its maximal labelled bands (one per run of `L`, label the
`F` byte). Section `A` a row interval, in particular a context section `I(w)`, optionally with
the marked row `p` added as in `v4d` (`A' = I(w) ∪ {p}` in compact order). Endpoint induction is
the Stage 1 reference `endpoint_first_return` of
`research/permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py`, which `v4d`
matches per anchor on 431/431 blocks.

Claims to prove or refute:

- (a) On an interval `A`, the surviving Side-0 bands are exactly the maximal labelled slope-1
  bands of the first-return map `T_A`.
- (b) On `A = I(w)`, their number is the number of runs of the derived column `L_D`.
- (c) The cut points are the projections, along backward orbits onto `A`, of the parent band
  starts plus the two preimages of `A`'s boundaries; hence `r(L_D) <= r(L) + 2`.
- (d) With `p` outside `I(w)` on the same cycle: `bands = r_D + 1 + δ`, `δ ∈ {0,1,2}` the
  number of same-band neighbours of the split anchor; and whether the result is always maximal
  on `A'`.

Smallest falsifier: one finite text, context and marked row where the reference induction's
band count differs from the predicted count, or (a) fails on an interval.

Check: exhaustive over all binary cyclic texts of length 2..14 and ternary of length 2..9,
every context `w` with `|w| <= 3` occurring at least once, every marked row; plus 2,000 seeded
texts of length 15..200 over alphabets of size 2..6. Words compared as byte strings; derived
column computed independently by spelling excursions and sorting complete return words.
Counterexamples are retained verbatim.

## Question 2 (upstream supply)

Whether the run boundaries of `L_D`, `L_D` itself, or the cyclic orders within first-letter
sections can be read from MTF/Huffman symbols or from Open's bands without an `LF` walk.
Output: a stated computational model, what each upstream object determines, a reduction or a
counterexample pair where upstream data agree and the target differs, and a price against a walk
using existing measured counts only (`v4d` census: 103,421.7 steps/block, 900,000 rows/block;
Open four-lane timings from the receipts). No new timing.

## Budget

One session, about two hours of compute in Python. Exhaustive suites stop at the stated sizes.
