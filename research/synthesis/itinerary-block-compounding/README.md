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

## Result: the certificate survives, but maximum mass avoids it here

Protocol commit: `f7e94d7e5`. Run `python3
research/synthesis/itinerary-block-compounding/check.py --small` from the
repository root. The complete output is `results.json`; `SHA256SUMS`
pins the checker and output, and the output pins the imported reference
sources. This is a finite mathematical falsifier, not a decoder timing.

All three replays agree exactly: the original-row lifted certificate,
the same numeric masks under itinerary bands with the corner criterion,
and those masks under the stronger stretch criterion. Their bands are
already itinerary-homogeneous; refinement introduces no extra bands in
this example. Every block move is mandatory, and every pair move is the
**full selection returned by the archived stretch policy** for its mask.

| Operation | Live rows | Itinerary bands | Removed rows | Maximum legal pair mass |
|---|---:|---:|---:|---:|
| initial | 80 | 3 | — | — |
| Block | 70 | 4 | 10 | — |
| mask 1 | 61 | 4 | 9 | 35 |
| mask 2 | 51 | 4 | 10 | 26 |
| Block | 48 | 5 | 3 | — |
| mask 1 | 39 | 5 | 9 | 16 |
| mask 1 | 30 | 5 | 9 | 16 |
| Block | 28 | 6 | 2 | — |
| mask 54 | 26 | 6 | 2 | 14 |
| mask 29 | 18 | 6 | 8 | 12 |
| mask 62 | 15 | 6 | 3 | 7 |
| Block | 14 | **7** | 1 | — |

Thus `max d <= 2 d0` is false for **itinerary-preserving stretch rounds
with mandatory block priority**, already at `d0 = 3`. Each pair round
keeps the band count unchanged; the four block rounds each add one.
The witness is relevant to finite random sampling too: sampling the
same displayed mask on all 16 trials has positive probability at each
pair round. It does not say this outcome is likely or typical.

The hypothesis about a globally maximum-mass policy remains distinct.
Every pair move in this certificate is submaximal (table). Exhaustively
enumerating all maximum-mass mask choices and all resulting tie branches
on this same input visits **158 distinct retained sets**, reaches 48
singleton terminal sets with zero dead ends, and never exceeds **4 bands**.
Across all 158 states and every bipartition mask, `choose(..., 'stretch')`
encounters **zero interior-stretch mass ties at the selection cutoff**, so
this `max d <= 4` result on `c^9 b^36 a^35` is independent of interior-run
tie ordering; it still does not prove a bound for other inputs.

## Bounded searches and exactness

- All single-cycle binary columns through length 9 (125 columns, 12,715
  distinct retained states) and genuinely ternary columns through length 7
  (388 columns, 23,631 distinct retained states): **513 distinct columns
  and 36,346 retained states**, enumerating every mask at each non-block
  state and deduplicating equal successor retained sets, with zero dead
  ends. The initial `99a834b7` run reported 630 columns and 39,808 states
  because its `(3, 7)` loop also enumerated 117 two-symbol columns
  (39 verbatim `{0,1}` duplicates plus 78 order-isomorphic `{0,2}`/`{1,2}`
  relabellings, adding `3 x 1,154 = 3,462` duplicate states); `check.py`
  now asserts that every skipped two-symbol column has identical
  `(perm, labels)` to a `{0,1}` column already covered by `(2, 9)`. No
  state exceeds `2 d0`; the greatest ratio is 1.5, attained by `11000`,
  where one block round changes `(n,d)` from `(5,2)` to `(4,3)`. The
  entire planned small-column search completed.
- Coordinatewise shrinking of `(9,36,35)` under the fixed numeric-mask
  certificate tried **77** smaller positive widths. None retains a
  single-cycle, mandatory-block, positive-progress certificate with
  more than six bands. This is local irreducibility for that schedule,
  not minimality among columns or schedules. The broader reversed-run
  census was unnecessary once the exact witness was established.
- At every checked state, an independent walk of the **original** LF
  arrows reconstructs each retained row's target and full original-label
  word. Targets are a permutation of the retained set and total word
  length equals the original length. On every replay pair round, `check.py`
  also asserts exact partition equality `lab == geometric`, non-chaining
  (`U & f(U) == empty`), the exact price formula `d' = d + sum(1 - c) - T`
  (with `T = 0`), and band neutrality `d' <= d` (and asserts `d' <= d` and
  non-empty stretch choices on every explored pair move). There were zero
  assertion failures. This checks both composition order and coverage; it
  does not infer exactness from matching band counts.

## Consequence and remaining boundary

Keeping the required observable attached fixes the earlier production
accounting, but cannot rescue the `2d0` storage invariant. Stretch
neutrality controls each pair move only: new composites can acquire a
self-overlap later, so repeated block splits remain a separate resource
to budget. A constructor needs a proved schedule constraint, a paid
bound on split births/lifetimes, or an explicit dynamic-storage policy.
This witness supplies none of those bounds and makes no production
performance claim. Maximum-mass selection is an evidenced remaining
question, with its exponential selection cost explicitly unpriced.
