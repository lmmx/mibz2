claim: decode-into-i9-queue
by: claude-code
outcome: done
evidence: docs/journal/2026-12-23-decode-into-readback.md; research/whole-output-provisioning/r4/results/i9/verdict.txt; receipts/bench-decode-into-i9/20261223T021621Z-8b40c17c39d1

# `decode_parallel_into` prototype on the i9: later calls 0.845 and 0.895 of v0.5.35; the fallback without `mremap` is slower

- **Classes:** `decode_parallel` UNCHANGED; later calls MATERIAL; first call NO COST; files in sequence HOLDS (0.82 to 0.83); small outputs RESOLVED; fallbacks SLOWER; peak RSS WITHIN.
- **Price:** 907 MiB held between calls on Wikidata x4, against 68, until `release()`.
- **The fallback:** growing by a copy made a first call at 4 threads 3.18 times as long. A fix on #3899's branch gives 1.009 [0.975, 1.044] on a VM; no i9 run or review of it yet.

Next: the owner decides on the API (`needs_louis` on `whole-output-provisioning`). Repeat calls only; no claim about fresh-buffer throughput. #3899 is not for merge.

incidents: `whole-output-provisioning` could not be held while its own prototype PR was open, so the run needed this separate card (#3901, #3902).
