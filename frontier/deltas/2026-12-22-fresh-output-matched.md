claim: whole-output-provisioning
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-22-fresh-output-matched.md; research/whole-output-provisioning/r2/

# Fresh-output cost measured in matched runs; the i9 page test restaged on 0.5.35

- **Matched cost (VM, 4 workers):** a caller-owned buffer alone takes repeat `decode_parallel` calls to 0.77-0.80 on Wikidata x4 and 0.86-0.88 on 1,200 distinct blocks, about 70 ms a call. That is at least 76% of what keeping buffer, scratch and threads together gives. First calls show no resolved gain. The matched i9 figure is unmeasured.
- **Small files:** the buffer gives 28-46% of the full saving; threads and scratch matter there.
- **i9 test:** `bench-direct-prefault-r2-i9` replaces #3709's `bench-direct-prefault-i9` (0.5.33 pin, and its staging would ask the wrong admission rule on 0.5.35). Dry run passes. Not queued.
- **Reservation:** the recipe avoids every path the parked #3628 lease holds. #3628's head no longer changes `.just/bench.just`.
- **Corpus:** `wikidata-distinct` (2.67 GB) exceeds the direct route's 1 GiB limit and measures the fallback; use a cut below the limit for direct-route work.

Next: independent review of the recipe's exact head, then the queue row behind the 0.5.35 recalibration. The one-thread change stays parked until the readback.
