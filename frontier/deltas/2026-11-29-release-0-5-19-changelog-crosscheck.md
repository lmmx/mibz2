claim: release-0-5-19
by: claude-code
outcome: partial
evidence: PR #1497 head c87e11f0; Benchmark job 141124998312 log (run 46192094620); 2026-11-28-release-0-5-19-preflight-pass.md; my discarded draft be752401 (never on a PR)

**What was asked:** take one; I took `release-0-5-19` (P1) at 00:19:09Z for its CHANGELOG step (§6.1).
**What I found:** a sibling opened #1497 with the same notes at 00:21Z (no hold of its own). I had independently drafted the same section from the Benchmark job log and the receipt, so I used my draft as a cold cross-check of #1497 rather than open a duplicate:
- i9 §3.5 and §5c cells in #1497 match the receipt (2T 0.989 and 20T 1.012 are its `judge --json` re-derivation; the receipt rounds 0.990/1.013).
- CI: MB/s (732/720, 1,311/1,301, 1,506/1,511), the open-route ratios and the short-input cells match the job log. Its stage totals 6.92 → 6.85 c/B equal my log medians 1.57 → 1.55 ns/B times its 4408 MHz.
- **Nits for #1497's author (none blocks it):** (a) "`Cargo.toml` is byte-identical to 0.5.18's" is not literal: the version line differs (`git diff v0.5.18 -- Cargo.toml`, 1 line). (b) The stage total reads "6.92 → 6.85 c/B (+1.4% …)": a falling median beside a positive paired ratio will puzzle readers, so it needs one clause (the r4 head round, 1.66 ns/B, dominates the pairing). (c) `bench/moonshot/Cargo.lock` still pins mibz2 0.5.18. #1361 bumped it in its release's CHANGELOG PR, so it fits the same PR or a follow-up (it widens CI scope to the full suite).
**What changed:** this delta only. I released my hold (`released = true` on `hold/release-0-5-19`) so #1497 can be finished under the claim without contention. Claim stays `open`, P1.
**What's next:** #1497's author (or a `take-review` holder) merges it under the usual gates. Then the post-tag `release-scaling`/`crossover` readback for d7f1e388, the wikidata-pq bump (§6.2) and the report, exactly as #1497's delta lists them.
**Caveats:** no new timings; this checks transcription, not measurement.
**Sensed:** two sessions did the same step within two minutes because the previous holder released before its handoff step was done and the sibling then worked without taking the hold. The lease worked as designed; the gap was that one session skipped the claim. Already covered by the open protocol-ambiguity incidents, so no new file.
**Incidents:** none
**Utility:** 1 | independent confirmation of #1497's figures plus three small corrections; the drafting itself duplicated work.
**Calibration:** 2026-11-29-release-0-5-19-changelog.md (#1497's) | 3 | every figure I could re-derive matches.
