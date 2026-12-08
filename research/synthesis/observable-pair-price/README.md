# Exact pre-move pricing of observable pair rounds

Claim: `grothendieckian-synthesis--observable-pair-price`.

## Frozen question and scope (8 December 2026)

Journal task T23 asks for an exact pre-move price on itinerary bands, although
its 18:12Z result reports equality in 616/620 pair rounds and only an upper bound
in the other four. Can a scan of the old interval overlay recover the exact
maximal observable-band count, including those equal-itinerary joins?

Source pin: `c3f6f0b5fb08df07b56e0ce61980139085f91b16`, especially
`docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py`
and `phase_rounds.py`; closest result is the journal's 18:12Z price check.
This investigation adds a predictor rather than a new induction policy.
The source formulas and historical verdicts are unchanged.

Contract: a permutation on a finite ordered row set, represented by maximal
translation bands carrying an exact constant monoid observable; a non-chaining
selection of whole overlay atoms (sources in P, targets outside P). Predict the
maximal band count after deleting those atoms and taking first return. Inputs
may have several cycles; non-chaining ensures every removed row immediately
returns to the kept set. No block/power rounds are covered by this formula.

Before running comparisons: use an interval-only predictor, with no call to
row-wise induction, and compare both the predicted map/word and band count
against independent row-wise first return. Test every binary column through
length 9 and every ternary column through length 6, every partition of its
bands, with full, corner and stretch selections. Then test intermediate
itinerary states on the journal synthetic corpus, tiers k=4,8,16,32 and seeded
random permutation cycles (seed 1729). Include height observables as a coarser
control. The finite budget is 90 minutes of work and 10 CPU minutes for checks;
stop at the budget and preserve any partial coverage. No workstation run,
production change or throughput claim.

Decision: any disagreement falsifies the predictor until repaired, retaining
the witness. Report exact comparison counts, strict upper-bound cases and a
small reproducible witness; absence of strictness on initial unique run labels
does not answer the intermediate-state question. A proof and checked operation
are the result, not a claim of a fast decoder. All interval ordering, observable
concatenation/equality, and rank-coordinate conversion costs must be stated.

## Progress

- Ownership verified before implementation. Recovery PR #2253 was refused
  because its paths overlap the live bootstrap-recovery-admission reservation.
- T29 was already acquired elsewhere; no lifetime implementation was begun.

### Bounded witness follow-up

After the first complete comparison (196,408 rounds, zero disagreements),
retain that matrix unchanged. An additional diagnostic searches the same four
policies on `L_k`, k=1..25, itinerary mode only, to reduce the 77-live-row
reachable witness. Budget: 60 seconds CPU. This search changes no verdict rule.

## Result: exact interval prediction, and a strict upper-bound witness

The predictor matched the row-wise map, every observable, and maximal band
count in **196,408 comparisons**, with zero disagreements. The original
contact count also agreed with the row-wise contact scan in every comparison.
These are exhaustive or seeded checks, not independent statistical samples.

| Matrix | Pair-round comparisons | Old price strict | Largest overestimate |
|---|---:|---:|---:|
| All 2,114 initial binary/ternary columns, all band bipartitions, three selectors | 188,400 | 0 | 0 |
| Intermediate itinerary states, four selectors | 4,004 | 7 | 1 |
| Intermediate height states, four selectors | 4,004 | 482 | 25 |

The 928 trajectories cover the journal corpus, the stated tier/binary families,
and 100 seeded random cycles. The additional 974-pair-round binary-family
search also had zero disagreements. Its smallest witness has 40 live rows:
`L_13/full/round-6`, old price **22**, exact count **21**. It is an intermediate
state reachable from the journal's single-cycle binary LF, with the original
run labels retained. Full rows, old words, selected cells and predicted output
are in `small_witness.json`; “smallest” refers only to this finite search.

A separate four-row *abstract observable* witness makes the mechanism visible:

- Old permutation: `(1, 2, 3, 0)`; row words: `(A, B, AB, C)`.
- Remove row 1, the whole cell from source band 0 into target band 1.
- Old band count `d=4`; the cell has two corner endpoints and `T=0`.
  Thus `d + (1-c) - T = 3`.
- The survivors have permutation `(1, 2, 0)` and words `(AB, AB, C)`.
  The first two rows now form one band, so the exact count is **2**.

This abstract fixture is not asserted to be a reachable unique-run-labelled LF
state; the `L_13` witness supplies that separate qualification. The unchanged
raw journal formula is therefore an **upper bound** for maximal observable
bands. As the journal already notes, observable equality can make it strict.
T23 cannot assert its uncorrected equality on every round. The predictor is a
reusable correction that does not need to perform row-wise induction first.

## Operation and proof

Write band `i` as `(a_i,b_i,c_i,w_i)`, meaning
`f(x)=x+c_i-a_i` on `[a_i,b_i)` with constant word or monoid value `w_i`.
A selected overlay atom is an interval
`[l,h) = image(i) intersect domain(j)`, with `i` in `P` and `j` outside `P`.
Let `U` be the union of selected atom intervals and `V=f^-1(U)`.

**Non-chaining lemma.** `U` lies in target bands outside `P`, and `V` lies in
source bands inside `P`; hence `U` and `V` are disjoint and `f(U)` avoids `U`.
For any survivor, first return is consequently either one old step or two:

- `x` outside `U union V`: map `f(x)`, observable `w(x)`;
- `x` in `V`: map `f(f(x))`, observable `w(x) w(f(x))`.

This proof uses no single-cycle assumption. No cycle can be completely removed
by such a selection.

**Interval construction.** Split each old source band at endpoints of `U` and
`V`. Drop subintervals in `U`. On a subinterval in `V`, its selected atom fixes
both bands `i,j`, so add their translations and concatenate their observables.
On every other surviving subinterval, retain the old translation and value.
Convert source and destination coordinates through
`rho(x)=x-|U intersect [0,x)|`. Every fragment and its image avoid `U`, so
`rho` preserves its width and translation form. Finally scan fragments in
source order, joining adjacent fragments exactly when their images are
consecutive and their observables are equal.

These records give exactly the first-return map by the lemma. The final join
condition is precisely the definition of a maximal observable band. Therefore
one plus the number of failed join tests is the **exact pre-move price**.
`predict` receives only old band records and selected overlay intervals; it
never reads the row permutation or calls `induce`.

In the same interval sweep, label intervals in `U` by `(F, atom)` and those in
`V` by `(S, atom)`. Count adjacent distinct nonempty markers inside each old
band. This is `T` without inspecting individual rows. The checker compares
that count against the journal's independent row-level `price_T`.

The exact scan intentionally does not identify `old_bound - actual` with
*all* joins of its elementary fragments: some fragment joins are already
accounted for by the topological formula. `results.json` records both counts
separately. No subtraction of twice-counted joins is needed.

## Cost and computational relevance

For `d` supplied bands and `s` selected atoms there are at most `4s` endpoint
events, hence at most `d+4s` elementary fragments. This implementation sorts
interval endpoints and uses binary-search ranks: `O((d+s) log(d+s))` integer
operations and `O(d+s)` structural temporary records. Acquiring the overlay
from the old bands costs another image-order sort and merge scan unless that
order is already present. The reference `charts` adapter and direct verifier
are row-wise, `O(n)` before word costs; they are outside `predict`, not free
parts of a proposed decoder.

**Observable operations are charged separately.** The executable uses exact
Python tuples, so concatenation copies letters and equality can inspect the
whole word. Total word length/materialisation and equality work are additional
to the interval bound. An interned grammar could change that bill only with an
exact, paid equality mechanism. Height values use integer addition/equality,
whose bit cost also remains. The `2^40`-wide two-band fixture checks the
predictor's structural independence from row count; it is not a performance
benchmark.

This gives a selector an exact next band count without a row-wise trial move,
and lets a real-block recompression census assert the correct quantity.
It does not establish a faster selector, a bound on rounds or lifetime, or a
production decoder improvement. Block/power rounds require their own price;
no claim is made about the 233 Wikidata blocks. The T22 holder can apply this
operation to its acquired inputs without changing its induction policy.

## Reproduce

From the repository root, Python 3 standard library only:

```sh
python3 research/synthesis/observable-pair-price/check.py
python3 research/synthesis/observable-pair-price/find_witness.py
```

`check.py` writes `results.json`; its stdout is preserved in `report.txt`.
`find_witness.py` writes `small_witness.json`. The former records hashes of the
journal Python sources and of the exact 2,500-character corpus excerpt, to
make dependency drift visible. Its source pin is above; the final checker and
receipts are pinned by this contribution's commit. `--quick` is a separate
smaller smoke matrix, not the full result. Neither command changes production
or journal files. The frozen matrix was completed; no correctness repair was
required. The fixture and witness diagnostics were added within the budget.
