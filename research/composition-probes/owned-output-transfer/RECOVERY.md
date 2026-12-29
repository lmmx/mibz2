# Additional stage-order and placement evidence

Use `git fetch origin research/direct-plan-finish-split research/ten-worker-l3-residency`.

* 0d055ac57:frontier/deltas/2026-12-26-direct-plan-finish-split.md.
  Wave K=40 had 37–40 ms barrier tax. Two-phase +77,868 faults, +375 ms
  CPU, +35–43 MiB RSS, 311.99 MiB pending. Fixed 6+4 and 7+3
  mismatched. All STOP. SMT candidate is separate. See also the current
  frontier/deltas/2026-12-28-direct-lifecycle-parked.md.
* 68dcc9748:research/composition-probes/ten-worker-l3-residency/README.md
  used simulated effective cache slices. The 307 KiB overflow estimate
  does not establish physical misses. K2 extra-tile streaming STOP and
  #3936 flush behind 1.065 [1.035,1.097] are reasons to avoid a staging
  copy or explicit cache eviction.
* Q3, docs/journal/2026-12-17-bwt-interval-rle1-tilecrc-spell-readback.md,
  early length and local finish 1.0046 x4, 1.0126 x1. No change here to
  ordering, workers, scheduling, validation or program representation.
* Model renewal outstanding at entry. The coupled costs here are measured
  on the pinned direct attempt, never inferred by adding stage savings.

## Oracle records

results/oracle.jsonl is partial. The next case was valid with two workers
(the input has two blocks), but the first harness required precisely four.
results/oracle2.jsonl accepts the actual shape, 1 through 4. No variant saw
these numbers. Both runs overlapped fixture preparation, use counts only.
The 8,892 small bytes on x1 coincide with 32.7–33.9 MB lost initialized
length and 34.8–36.1 MB actual page-tape resize. The whole 240,578,728 B
initial result request needed only microseconds. No prefix traffic on x1,
logs, compact or huge_run. Compact and huge_run start too small even for
the first block so the replacement has nothing to copy. A first small
reservation alone is not evidence of a cost.

## Which cost is still open on the target?

At the actual source generation, frontier/deltas/2026-12-28-release-0-5-39-done.md
reports 124.5 ms x4, 10 unrestricted, or 6.736 GB/s. 83.88 ms would take
another 40.62 ms. The earlier pay-once ledger's **historical** matched
0.5.35 repeat was 137.9 ms fresh vs 123.4 with output kept. Its 38–45 ms
caller free lay outside the call. Neither figure is a candidate baseline.
See docs/journal/2026-12-23-contended-first-touch.md. The paced subtraction
depends on the populated baseline. Absolute fresh cost rose from 4,738
cycles alone to 5,323 together, contention about 2.4–3.2 ms, below the
7.18 ms test. Separate mappings recovered 0.8 ms. Unpaced fresh **won**
33.2 vs 52.3 ms, with about 1.05 KiB vs 4 KiB read per page. Kernel zeroing
changes ownership traffic. Prewriting, warming or charging zeroing separately
and adding it to placement would give a misleading result.

The more recent idle-SMT lifecycle proposal #4113 (readback in
frontier/deltas/2026-12-27-direct-lifecycle-readback.md) got x4 0.9844,
distinct 1.016 and pattern peak 1.110. Parked by owner. Its t16 tile
comparison x4 0.9997 / 0.9988 was unresolved. No worker or window change
here. A late growth miss and loss of initialized storage are distinct
events. Savings on the former do not price the latter.
