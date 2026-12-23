# Queueing bench-long-visit-pmu-i9

Production lane, owner-approved 22 December 2026 (a queue-only branch, an independent exact-head review,
the ordinary signal):

- This branch carries the recipe and its unsignalled row in `bench/workstation-queue.txt` (claim
  `long-visit-pmu-i9-queue`, PR #3877); the registered predictions and the 5% rule are frozen in
  `PREDICTIONS.md` (unchanged since `51d34a00`).
- The queue-only branch adds the run card `frontier/claims/long-visit-pmu-i9-queue.toml` and replaces the
  row by its pinned form (`pin=` the reviewed head of this PR, `claim=`, `pr=3877`, `review=`), behind the
  release rows, after an independent `Verdict: FIT TO QUEUE` at that exact head and green CI.
- The card needs a live hold: `frontier.py claim long-visit-pmu-i9-queue`, which is refused while another
  session holds a claim sharing the `workstation-queue` mechanism (recorded in the journal).
- Evidence is read once at the exact pin; no retry at the same pin. The result is an exploratory-quality
  record by its nature (a research recipe); it qualifies no production change.

## Readings fixed before the run (review 6469749103 at 87e00ee9; PREDICTIONS.md unchanged)

The scorer's header states them; in short: transfer is fresh over warm price of `real - short` user
cycles, capped at 1 (a dearer fresh price does not lower Cf); "upper CI" is the 95th percentile of 2000
block resamples of the time-mode `fix64 - sorted64` price; CLOSE_AND_MERGE needs that upper bound under
0.05 on x1, c00 and c07; NAME_CANDIDATE needs a point Cf at or above 0.05; point below and upper at or
above is INCONCLUSIVE (nothing named, nothing merged on this reading, headroom recorded); a miss of
P1, P4 or P5 pre-empts both; missing counters are UNMEASURED. The looser ceiling `real - sorted64`
(entry plus length classes plus bytes) is printed beside the deciding tight one and is headroom only.
The recipe now refuses to start when `perf` cannot count every registered group.
