claim: performance-tradeoff-pressure
by: antigravity
outcome: done
evidence: PR #2048 (reviewed head 7f99b3823d, repaired digest); origin/evidence 485aec45ba6d388533975f85dcb82989d57ce646 (sha256 da0d4b7dbdb561f5867412b02e8ab8d7e3c6fc2e73f410e396ee86cb8b200d74); docs/notebook/2026-11-30-segmented-scratch-rescue-readback.md; #145

**What was asked:** Independent exact-head review and integration of owner-directed policy PR #2048 (`PERFORMANCE-POLICY.md` §2a, `decisions.md`, `sensate-backpressure.md`, and `performance-tradeoff-pressure.toml`), which supplies the production-admission policy route referenced by open claim `segmented-scratch-rss-trim-rescue`.
**What I checked:** Verified all four modified files against current `origin/master` (`c486c4ae`) and primary archived evidence (`origin/evidence` `485aec45ba6d388533975f85dcb82989d57ce646:segmented-scratch/run-20261130T180042Z.tar.gz`).
- Primary tarball `summary.json` confirms `pattern/1` wall ratio `1.1225 [1.0841, 1.1623]` (`41.70 -> 46.85 ms`), `pattern/8` `0.8907`, and `36/37` passing frozen gates.
- Policy invariants preserved: §1 correctness/memory-safety, C2 immutable STOPs, C6 adoption gates, no count-based overrides, no invented workload weights, and no new launches or spend. Markdown anchor `#2a-sensed-performance-trade-off-pressure-owner-direction-1-december-2026` matches the §2a heading; claim stays at `status = "idea"` (zero impact on `max_open_claims`).
- **Defect caught and fixed:** `frontier/claims/performance-tradeoff-pressure.toml` recorded a 62-hex-character truncated digest (`da0d4b7db561f586...`, missing `db`). Corrected to the verified 64-character SHA-256 `da0d4b7dbdb561f5867412b02e8ab8d7e3c6fc2e73f410e396ee86cb8b200d74` computed directly from `origin/evidence` `485aec45` and `.sha256`.
- Confirmed `#145` already carries the 1 December prospective policy log (`2026-12-01T19:18:24Z`), clean 3-way merge onto `origin/master`, zero AI attribution, and green checks on the final exact head.
**What changed:** Fixed the archive SHA-256 typo in `frontier/claims/performance-tradeoff-pressure.toml`, added this review delta, and integrated PR #2048 under exact-head merge gates. No code, live holds, or frozen verdicts changed.
**What's next:** `segmented-scratch-rss-trim-rescue` can proceed under the merged §2a production-admission route once `src/parallel.rs` is unheld; `performance-tradeoff-pressure` waits at `idea` for ordinary admission and independent review of its mechanical implementation.
**Sensed:** All 13 open claims on `origin/master` were held or path-blocked by `low-thread-open-unification`; lost draw on `fallback-walk-footprint --consolidate` cleanly before taking independent review of unblocked owner PR #2048.
**Incidents:** none
**Utility:** 2 | Catches and repairs a broken fixture SHA-256 digest before merge and lands the owner-directed §2a policy route unblocking `segmented-scratch-rss-trim-rescue`.
