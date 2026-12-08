# Itinerary bands and block compounding

Investigation: `grothendieckian-synthesis--itinerary-block-compounding`.
Source: `c3f6f0b5fb08df07b56e0ce61980139085f91b16`, especially the
18:12 and 18:25 entries in `docs/journal/2026-12-08-routing-and-spelling/`
and `observable_recompression_check.py`. This addresses journal T24.

## Frozen question and contract

Does the three-run block-compounding certificate survive exact itinerary
bands and legal stretch selection? Can a bounded finite search produce a
smaller witness, or distinguish the maximum-mass policy from arbitrary
legal stretch moves?

The input is a finite, single-cycle LF permutation of a column. Original
run IDs are the labels. At every retained original row the observable is
the exact tuple of labels on the first-return path, including its source
and excluding its target. Bands require both consecutive images in the
current row order and equal tuples. Block rounds remove all self-atoms;
pair rounds remove non-chaining P-to-Q atoms under the archived stretch
criterion. At least one row must remain. Every state is checked against
direct first return in the original permutation, independently of the
incremental induction code.

Before any new results: replay `c^9 b^36 a^35` three ways: the archived
translation certificate as control; the same numeric masks with current
itinerary bands; and the same original-row removal sets with a lifted
partition, recording whether they are admissible stretches. Any claimed
counterexample to `max d <= 2 d0` must include the complete column and
move sequence, exact itinerary checks, and its selection policy. A
certificate under arbitrary admissible batches does not refute a
globally maximum-mass policy.

Bounded search: single-cycle binary columns through length 9 and ternary
columns through length 7; reversed three-run columns of total length at
most 80; at most 100,000 search states, at most 20,000 sampled trajectories
with recorded seed, and at most 20 minutes CPU for the search. Search may
stop early on a verified witness. These are combinatorial operation
counts, not physical decoder performance measurements. No corpus,
workstation, production, unsafe code, or spending changes.

Decision: one exact witness suffices to refute a stated policy invariant;
exhausted finite search establishes only that search's negative result.
Preserve every attempted arm and distinguish the stronger policy if it
survives. Finish with the reproducible checker, raw results, source and
code pins, scope of the result, and a concise delta.

The closest prior attempt is the 18:12 translation-band certificate.
Itinerary refinement and explicit stretch admissibility are the changed
mechanisms being checked; existing production-count corrections are
retained. The programme's STOPs concern other mechanisms (cut/glue drain
pricing, periodic residual generation, row-ordered frontier emission and
CRC-carrying wavefronts), none of which is reopened here.
