# Synthesis 58: the constructor's rank timer is an entire elimination pass

The v7 directory experiment and synthesis 57 point to the same remaining
constructor opportunity, but its name hides the work. `rank_build_ns` includes
the complete thin-run elimination traversal, kept-bit initialisation, eliminated
row/span materialisation, exact-cut validation, packed rank-table construction,
prepacking the eliminated destinations, and remapping the primary row. The
archived measurements do **not** identify how much time the rank-table primitive
itself takes. A faster rank table cannot be credited with the whole timer.

This is a cold read of the [v7 receipt](../../../frontier/atlas/constructors/2026-12-01-band-bipartite-v7-coarse-directory.md),
its full raw rows and actual timed source, alongside
[synthesis 57](../2026-12-01-synthesis-fifty-seventh-pass/README.md),
the [v6 receipt](../../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v6-sampled-cut-direct-elim.md)
and the current surface/model. The [readback plan](registration.md) was committed
before the new calculations. No new timings or decoder prices were taken.

## What the timers can establish

In `run_band_bipartite_directory`, the timer begins at the comment
`Phase 3a: Single-pass L-order direct elimination`. The packed rank-table loop
starts much later, after elimination and the exact-cut fallback. The timer ends
only after prepacking eliminated destinations and computing `mark_final`.
The existing v6 next-lever text already names elimination/fusion; this source
read strengthens that distinction and limits what its displayed `rank` number
can support. It does not discover a newly measured subphase bottleneck.

The directory is built in `band_sort_ns`, then queried at two sites inside the
sampled census. Neither elimination/rank nor wiring queries it. Thus v7 directly
trades directory construction against census lookup correction. Its slower
baseline wiring is outside that changed data path; layout/scheduling can affect
it, but these records do not identify the cause. The existing frozen comparison
still charges every phase. The stale source comment says 64 rows, but the
actual wrappers instantiate shifts 5 and 7: v6 uses 32 and v7 uses 128 rows.

The independent calculation reproduces v7's phase gate at **1/8** primary cells
and full-cost gate at **5/8**. The scoped STOP stands; no native rerun or changed
acceptance rule is proposed.

## Even removing several whole phases leaves a residual ledger

Using the 224 retained candidate repeats, sum each repeat's C+E first, subtract
the named phases, and compare with the same-repeat four-lane control. `qdec` is
already inside census and is never counted again. The matched control is the
probe's mirrored online four-lane emitter, including its temporary lane buffers
and final copy, **not** the production bounded-slab consumer.

Across all 32 v6/v7 × product/lane-count × build/regime cells:

| Bookkeeping subtraction | Range of median repeat differences from the four-lane control |
|---|---:|
| Remove the entire rank-labelled phase | +44.29 to +81.69 ms |
| Remove rank, sorting and census together | +10.19 to +43.12 ms |

Every cell's median difference remains positive. These are **arithmetic
ledgers**, not executable oracles, predicted speedups, causal attributions or
lower bounds on a redesigned implementation. Removing a pass could change
other phases, cache behaviour, or the product itself. A true rank-only change
removes only an unknown portion of the first subtraction.

For a concrete cell, native WARM v6 LitOnly with four lanes measures median
C+E **287.94 ms**, against control **173.67 ms**. Removing the entire rank-labelled
phase from each candidate repeat leaves a **221.66 ms** median; additionally
removing sorting and census leaves **186.62 ms**. The median of the paired
remaining differences is **+10.19 ms**, not the difference of those displayed
medians. All seven remaining differences are positive in this cell
(**+6.08 to +20.57 ms**).

Do not generalise that sign to every individual observation: native EVICT64
has negative repeat differences and overlapping ranges, and 64 MiB eviction
is smaller than this machine's exposed LLC. The raw repetitions remain in
[repeats.csv](repeats.csv), all per-cell summaries and extrema in
[summary.csv](summary.csv). Nothing here establishes significance or certainty
for an unmeasured counterfactual.

## Consequence for the existing research paths

Synthesis 57 established that the previous v6 cell could not be paid for by
removing its rank-labelled phase alone. The newer matched v7 records extend
that bookkeeping result to both lane counts, both builds and both cache
regimes, and show that erasing sorting and census too still does not close the
median ledger. The code explains why replacing a rank primitive is a much
smaller claim than those already optimistic subtractions.

The existing `permutation-constructor-golf` claim can therefore price a distinct
**coupled pass reduction**: elimination/materialisation, upstream thin-run work,
and subsequent wiring, while retaining exact products and full paid costs.
If its next intervention targets a subphase, report that subphase separately
before attributing an enclosing timer's benefit. This is a useful measurement
choice for that intervention, not a new admission or acceptance gate, and no
new claim is needed. Existing `construction-oracle-lanes-replay` and
`ideal-parts-model-renewal` remain the dependency for current default prices.

No held constructor files, catalogue prices, surface rooms or frozen verdicts
were changed. v6's cross-build record remains unestablished and v7 remains a
scoped failure. The positive opportunity is reducing coupled constructor work,
not reclassifying either result.

## Reproduction

Run `python3 docs/notebook/2026-12-01-synthesis-fifty-eighth-pass/verify.py`.
The script checks four full SHA-256 digests, checks the source's timer/lookup
boundaries, requires all 40 held-out arm cells to contain exactly seven repeats,
reproduces both v7 primary gates and writes both CSVs. The source hashes and
scope are in [registration.md](registration.md); [verification.txt](verification.txt)
records this run. The script performs no benchmark and does not touch the
constructor or its archived evidence.
