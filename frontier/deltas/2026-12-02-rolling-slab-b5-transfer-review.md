claim: decoder-composition--rolling-slab-b5-review
by: codex
outcome: partial
evidence: PR #2398 bb923006952dff2b007d4e68684ea830766f2f81; research/composition-probes/direct-mtf-rolling-slab-open/review/README.md; frontier/flags/2026-12-02-rolling-slab-column-reserve.md

Independent B5 review found an unsafe output-allocation invariant failure in
flush_chunk_column_avx2. The safe Rust witness leaves capacity 100000 after the
registered reserve logic; a legal in-chunk run of 131071 passes its guards but
would exceed allocation by 31071 bytes. No unsafe candidate was executed.
The review records a scoped B5/B6 HOLD and the exact repair/test/independent
readback needed to lift it, including missing Miri and mutation evidence.
PR #2404's same-defect repair excludes this standalone copy; reuse its approach.

Transfer readback distinguishes the 1T CLOCK_THREAD_CPUTIME_ID ratios and
CPU-derived MB/s from elapsed wall evidence. Physical i9 transfer is unknown;
the 2T paired wall results do not establish consistent overlap improvement.
Preserved all frozen verdicts and source, with no benchmark rerun or queue edit.
The held composition-i9-transfer-screen already covers #2391/#2392; after safety
repair the next participant should assess exact-source overlap and reuse that
machinery before registering any distinct #2398 screen. The original investigation
and PR carry that unfinished obligation; this review is not production acceptance.

**Validation:** Safe witness compiled and passed with rustc 1.99.1. Historical
unsafe test outcomes were read, not represented as independently rerun.
**Utility:** 3 | Prevented a memory-unsafe research candidate reaching physical validation and made its missing elapsed-wall evidence explicit.

The original candidate investigation was released after filing the safety objection.
This separate review investigation owns only the review artifacts so publishing
the hold cannot be mistaken for proceeding with the held unsafe candidate.
