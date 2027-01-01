# A1 — Induction and wiring cost reduction

**1 January 2027 · Inquiry, no measured outcome yet.**

Current [0.5.42 stage account](https://lmmx.github.io/mibz2/benchmarks/performance-model/) for i9 Wikidata ×4 whole output at 10 threads attributes 118.67 ms CPU (11.84%) to induction and 97.33 ms CPU (9.71%) to wiring. The corresponding bad-speculation pipeline-slot shares are 30.11% and 23.11%; these are slots, not percentages of elapsed time. The two stages account for about 21.6% of the aggregate CPU budget. This suggests an opportunity to remove data-dependent branches or redundant operations, not a measured defect or an automatic 21.6% wall-time gain.

Price alternatives from counted work, dependencies, branch profiles and concrete layout costs. Use a matched full-decoder boundary; an isolated constructor or counting improvement does not establish a faster decoder. Leave the complementary spelling/traversal research and #4233 unchanged. Aim for 5–10% end-to-end gain where the work is exposed, with ordinary and difficult blocks, parity, memory and portability guards. No source changes to other in-flight candidates. A no-gain result is valuable if the measured obstruction is recorded.

## Evidence and stopping rule

Start from the exact published release, pin the source and build configuration, and keep each investigation on its own branch. Record what was counted, what was measured, what is forecast, and what remains unknown. Freeze the forecast before a candidate or held-out timing trial. Use matched default and JCC32 layouts where appropriate, complete output/error parity and memory guards. Preserve negative results and existing frozen verdicts. Assess the best remaining mechanism after roughly 60 minutes; stop by 90 minutes if no material, falsifiable gain remains. Research that needs a physical measurement can finish with a dry-tested recipe and precise handoff instead of waiting for the machine.

A VM screen is not an i9 qualification. A model improvement is not a decoder speedup. A reviewed candidate must pass the normal independent review, registration, workstation and release process before adoption. Account for the shared workstation and do not disturb an active run; do not use a new research line to block a release already qualified. Ordinary engineering steps need no additional owner sign-off, but correctness and evidence integrity are non-waivable. Assess performance trade-offs proportionately and keep the originally scored verdict.

## Original investigation brief

Start from exact published mibz2 0.5.42. The current i9 whole-output stage account attributes 11.8% of CPU time to induction and 9.7% to wiring, with substantial branch misprediction costs. Investigate these two stages specifically, independently of the active C4 spelling/traversal and #4233 streaming research.

Use measured counts, instruction dependency structure and branch/control-flow profiles to price a small set of alternatives. Seek a genuine reduction in operations or dependent branches, not merely layout luck. Freeze the expected wall-time benefit before coding. Implement the strongest mechanism on a separate branch. Compare both D/J layouts, ordinary and difficult blocks, full APIs, error/byte parity and RAM. No new unsafe or corpus-specific dispatch. Aim for at least 5–10% end-to-end improvement where these stages are exposed.

At 60 minutes reassess the remaining priced opportunity; stop by 90 minutes if no substantial falsifiable gain is in sight. Push exact code, frozen forecast, reproducible evidence and a candidate handoff or STOP. Do not request i9 time without independent review.
