# Performance research programme — 1 January 2027

This programme separates **A. improvements to the decoder** from **B. improvements to the model used to choose decoder changes**. The objective is more useful work reduction, not a larger collection of speculative candidates. The goal for ordinary streaming remains 8 GB/s on Wikidata ×1; the separate whole-output target is 10 GB/s on Wikidata ×4.

## Starting position

- Published 0.5.42 includes the C4 fresh-output work. The [History](https://lmmx.github.io/mibz2/benchmarks/history/) shows ordinary streaming ×1 at approximately 5.36 GB/s (10 workers) and whole-output ×4 at about 8.10 GB/s peak. These are different contracts and corpora, not interchangeable milestones.
- The [latest measured release model](https://lmmx.github.io/mibz2/benchmarks/performance-model/) reports ×4, 10-thread streaming 137.89 ms and approximately 6.21 occupied processors; whole-output 103.97 ms and approximately 9.64 occupied processors. A busy processor can still stall on memory. The observation alone does not price exposed stalls.
- The two StreamPool attempts ([#4199](https://github.com/lmmx/mibz2/pull/4199)) were scored LOSS, not adopted. The second delivered only a modest primary gain with disproportionate memory growth. Both receipts remain.
- The [two-sweep inverse-BWT inquiry](https://github.com/lmmx/mibz2/pull/4232) removed 58.96% of dependent visits on Wikidata ×1, but even free construction projected only 0.27–0.86% ordinary Read wall-time improvement. Ordered delivery hid the worker savings. It stopped; no physical candidate.
- [#4233](https://github.com/lmmx/mibz2/pull/4233), chunk-indexed self-feeding streaming, is distinct: it removes the serial Huffman scanner and cross-core symbol double pass. Its 4-thread paired VM time ratio on Wikidata ×1 was 0.778 [0.709, 0.853], RSS 30.0 → 25.1 MiB. Frozen i9 forecast is 7.11–7.91 GB/s ×1, not measured. The memory and generated-pattern guards have been incorporated, [#4234](https://github.com/lmmx/mibz2/pull/4234) registered the reviewed recipe, and [#4235](https://github.com/lmmx/mibz2/pull/4235) prepares its queue entry (observed 11:03 UTC; not a physical receipt). Keep that qualification separate from the new inquiries.
- The complete [competitor comparison](https://lmmx.github.io/mibz2/benchmarks/alternatives/) has 218 clear leads, 33 unresolved cells and 29 losses across 280 matched cells. Losses are concentrated on one-byte and random-length runs. The CI competitor clock has a separate known cleanup-timing bias, which must not be silently applied to physical measurements.

## New A/B entries

| ID | Entry | Question |
|---|---|---|
| A1 | [Induction and wiring](a1-induction-wiring.md) | Can branch-heavy work be reduced at the actual output boundary? |
| A2 | [Single-worker expansion and first touch](a2-expansion-first-touch.md) | What causes the large kernel-inclusive expansion cost, and what is avoidable? |
| B1 | [Current cost planner and memory exposure](b1-cost-planner.md) | Can the registered prices become current and quantify exposed per-kernel latency? |
| B2 | [Critical path and overlap](b2-overlap.md) | Can a frozen model predict which worker savings reach the caller? |

Earlier complementary lines remain separate: investigate the whole-output 10 GB/s target from the C4 route (especially spelling/traversal); explain short-stream latency using one-byte/runs competitor evidence; investigate in-memory/lent delivery and ownership without changing C4 or #4233. These are scopes for independent experiments, not claims that a candidate exists. Check current claims and exact source before taking any overlapping work.

## Evidence and stopping rule

Start from the exact published release, pin the source and build configuration, and keep each investigation on its own branch. Record what was counted, what was measured, what is forecast, and what remains unknown. Freeze the forecast before a candidate or held-out timing trial. Use matched default and JCC32 layouts where appropriate, complete output/error parity and memory guards. Preserve negative results and existing frozen verdicts. Assess the best remaining mechanism after roughly 60 minutes; stop by 90 minutes if no material, falsifiable gain remains. Research that needs a physical measurement can finish with a dry-tested recipe and precise handoff instead of waiting for the machine.

A VM screen is not an i9 qualification. A model improvement is not a decoder speedup. A reviewed candidate must pass the normal independent review, registration, workstation and release process before adoption. Account for the shared workstation and do not disturb an active run; do not use a new research line to block a release already qualified. Ordinary engineering steps need no additional owner sign-off, but correctness and evidence integrity are non-waivable. Assess performance trade-offs proportionately and keep the originally scored verdict.

## Readback for subsequent entries

Use a stable inquiry ID and append dated readbacks rather than replacing the original rationale. Each readback should identify the exact branch/head, baseline, corpus, contract, worker count, model version and forecast; measured wall/CPU/RSS and correctness; whether the observation is VM or physical; outcome (candidate, STOP, LOSS, PASS, shipped); and the next independent action if one is warranted. Record a cross-inquiry dependency only when evidenced. A model price fitting measurement is not held-out validation.

## Readbacks

- [1 January 2027, 12:50 UTC](readback-2027-01-01.md): A1, A2, B2 and the whole-output line stopped, B1 finished without a new i9 price, and two candidates are in review.
- [1 January 2027, 13:16 UTC](readback-2027-01-01-2.md): both candidates are registered for the i9 but not queued, and two separate streaming rescues follow #4233's LOSS.
- [1 January 2027, 14:45 UTC](readback-2027-01-01-3.md): output pages and the concurrency limit stopped, long runs have a form with no new `unsafe`, and no candidate has run on the i9 since #4233.
- [2 January 2027, 03:45 UTC](readback-2027-01-02.md): four i9 results on decoder changes (two PASS, two LOSS), what the performance-model runs found, and the first evening branches.
- [Successors](successors.md): what follows each promising finding, what would prove it wrong, and when to look again.

### 1 January 2027: afternoon handoff

[Afternoon readback and successor decisions](./afternoon-readback-and-successors.md): results, review corrections, release priorities, and the next independent experiments. This dated snapshot supplements rather than replaces the earlier entries.
