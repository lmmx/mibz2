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
