# Homogeneous translation excursions: frozen investigation

Claim: permutation-product-discovery--homogeneous-return-skip.
Source baseline: ed9ce09139c2015fc86a993a9ee80ada61a710e8.

The nested-return-induction receipt ends with a concrete missing primitive:
skip long homogeneous translation intervals while retaining compact repeated
words. This investigation tests a point-query operation for that purpose.
It does not build a complete interval return map or claim decoder speed.

Contract: a validated finite permutation on [0,n), represented by disjoint
translation bands with a constant finite source byte word and positive original
step weight on each band; sorted disjoint anchor intervals; an original marked
row; a positive transition horizon. Return the first positive anchor arrival
within the horizon, or the exact truncated nonhit, with destination, transition
count, summed original-step weight and an ordered run list of repeated words.
Empty words, multiple cycles, zero/negative translations and empty anchors are
allowed. Horizon n suffices to classify absence of an anchor on this cycle.

Mechanism: compute how many consecutive source rows stay inside one homogeneous
band; solve arithmetic-progression/anchor-interval intersections exactly; take
the first hit or whole excursion; append one repetition record. All anchor
intersections, validation, band lookup, repeated-word records and eventual full
output expansion are charged. Large integer arithmetic is not constant bit cost.

Frozen falsifier and decision rule, before implementation or execution:
- Compare every permutation and anchor subset through n=5 at every start with a
  row-walk oracle, using constant and empty/multibyte labels and positive weights.
- Add 500 seeded cases through n=128 and malformed input rejection fixtures.
- Check truncation separately from full first returns and empty-anchor cycles.
- At n=2^60, +/-1 rotations with singleton anchor must return exactly after n
  transitions in at most two excursions without expanding output.
- Record the exact excursion count for rotations n=31,127,511 with step
  (n-1)/2 and singleton anchor. At least n/2 excursions falsifies a universal
  sublinear bound for this implementation; it does not falsify other methods.
- Check residue-missing anchor intervals: an interval crossed geometrically
  need not contain an actual progression point.
- Any semantic mismatch fails the operation until repaired and rerun; preserve
  failed outputs. No timings will be interpreted as comparative performance.

Budget: at most 300 cumulative CPU seconds for executable checks, 512 MiB peak
RSS, and one bounded implementation/proof contribution. No corpus download,
workstation run, production change, catalogue import or adoption registration.
The useful deliverable is the exact operation, proof and cost limitation, with
raw results and one receipt. Earlier frozen negative results remain unchanged.

## Initial result and bounded extension

Implementation cd68b16c passed 83,588 exhaustive and 4,000 seeded queries,
17 malformed fixtures and both huge certificates in run2 (2.634 CPU seconds,
12,544 KiB RSS). The alternating rotations required n-1 excursions, retaining
the negative finding. Run1 did not execute: /usr/bin/time was unavailable; its
stderr is retained and run2 used Python's standard-library resource accounting.

Before further execution, extend the same operation to a sparse original-row
domain D described by its source bands, because nested-return-induction retains
original sparse coordinates. Images must partition exactly D; no rank mapping
is hidden. A coordinate interval anchor set denotes its intersection with D.
Default horizon becomes |D|, not the coordinate universe bound. Freeze 500
seeded sparse relabellings x -> 3*x+7 against the dense oracle, gap-start rejection,
and a two-component huge cyclic walk whose 2*m transitions use four excursions.
No new timing claim, criterion relaxation or budget reset. Remove optional
word coalescing so query metadata work does not hide arbitrary byte comparisons;
one nonempty repetition record per excursion is an adequate exact contract.
