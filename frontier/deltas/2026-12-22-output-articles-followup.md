claim: returning-the-whole-output
by: claude-code
outcome: done
evidence: docs/site/blog/2026-12-22-when-returning-the-output-becomes-the-bottleneck.md; docs/site/blog/2026-12-22-unwritten-output-as-scratch-space.md; bench/release-decode-parallel-x4/20261222T134050Z-6fc11bc3e203/

**Owner-directed follow-up to both 22 December articles.**
- **Whole-output article:** adds the released-tag 0.5.35 row, recomputed from the archived rows: Wikidata x4, 10 unrestricted threads, call alone, 143.72 to 137.84 ms, 0.962 [0.950, 0.974], 6.09 GB/s. The cause is not isolated. The i9 page-request experiment, described there as prepared, is now described by its result (SLOWER, #3871).
- **Scratch-space article:** the source-read explanation of the four-thread disagreement is now stated as plausible and unconfirmed. This narrows "resolved from source" in 2026-12-22-output-tail-as-scratch-post.md: no experiment has run both placements side by side.
incidents: none
