claim: decode-into-r5-i9-queue
by: claude-code
outcome: done
evidence: docs/journal/2026-12-23-decode-into-r5-readback.md; research/whole-output-provisioning/r5/results/i9/verdict.txt; receipts/bench-decode-into-r5-i9/20261223T145042Z-130f39a871f7

# `decode_parallel_into`: the fallback without `mremap` has no loss after its fix; at 10 threads the call beats the in-memory reader into a reused `Vec`

- **Classes:** fallbacks NO LOSS (first call at 4 threads 1.000, was 3.180); `decode_parallel` UNCHANGED on both routes; later calls MATERIAL (0.845, 0.898); first call NO COST; sequences HOLDS; peak RSS WITHIN; small outputs UNCLEAR, on one cell that is noisy in every arm.
- **Beside the existing reader and a reused `Vec`:** later calls 0.749 and 0.879 at 10 threads, 1.001 at 4. Not judged.

Next: the owner decides on merging and the version (`needs_louis` on `whole-output-provisioning`). The row stays in the queue file until the mechanism is free; its receipt stops a second run. Repeat calls only; no claim about fresh-buffer throughput.

incidents: none
