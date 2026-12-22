claim: whole-output-provisioning
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-22-fresh-output-matched.md; research/whole-output-provisioning/r2/

# Fresh-output cost measured in matched runs; the i9 page test restaged on 0.5.35

- **Matched cost (VM, 4 workers):** a caller-owned buffer alone takes repeat `decode_parallel` calls to 0.77-0.80 on Wikidata x4 and 0.86-0.88 on 1,200 distinct blocks, about 70 ms a call. That is at least 76% of what keeping buffer, scratch and threads together gives. First calls show no resolved gain. The matched i9 figure is unmeasured.
- **Small files:** the buffer gives 28-46% of the full saving; threads and scratch matter there.
- **i9 test:** `bench-direct-prefault-r2-i9` replaces #3709's `bench-direct-prefault-i9` (0.5.33 pin, and its staging would ask the wrong admission rule on 0.5.35). It ran once on 22 December: **SLOWER**, call time 1.0373 [1.0181, 1.0568] on x4 and 1.0289 [1.0143, 1.0438] on distinct blocks, output exact, peak RSS unchanged. The whole-block request arm is closed (dead-ends row).
- **Reservation:** the recipe avoids every path the parked #3628 lease holds. #3628's head no longer changes `.just/bench.just`.
- **Corpus:** `wikidata-distinct` (2.67 GB) exceeds the direct route's 1 GiB limit and measures the fallback; use a cut below the limit for direct-route work.

- **Different files in sequence:** a caller's slice used as documented takes 0.87-0.91 of fresh total time largest first, 1.00-1.01 mixed and 1.65-1.66 smallest first, because a file that does not fit is decoded twice. The slice-only API is not proposed. A buffer with room from the start takes 0.84-0.91 in all three orders.
- **Pin:** the i9 recipe measures `f90814c8`, the 0.5.35 candidate.

Next: read the 128 KiB arm (#3884) against this result; measure the kept buffer on the i9, matched; test a buffer that grows without decoding twice before any API is chosen. The one-thread combination stays parked: its exploratory gain used the same whole-block request.
