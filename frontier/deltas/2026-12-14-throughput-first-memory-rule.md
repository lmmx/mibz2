claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: branch `frontier/throughput-first-memory-rule` (base 87130d53); tests/test_performance_tradeoff.py 78 passed, bench/test_release_preflight.py 31 passed, bench/test_two_arm.py 163 of 163; the brief's trade-off section is byte-identical before and after on the pinned manifest

**What was done:** consolidated the claim (retain, narrow, admit; its `blocked` state was stale because bootstrap-recovery-admission is done) and implemented the owner's amended PERFORMANCE-POLICY §2 rule 4 (decisions.md, 14 December 2026) in the two places that still enforced the former rule.
- `frontier/tools/performance_tradeoff.py`: `rss > 1.10` is no longer a hard "memory guard". A new `_memory` assessment blocks only on evidenced unbounded growth (`Evidence.allocation = "unbounded"`). Growth beyond 10% is reported per cell, in percent and in MiB where measured, and classed as accepted by rule (a primary corpus at least 5% faster beyond noise on any cell, bounded allocation, at most 64 MiB) or as the integrating author's weighing. Registered peak-RSS bounds from scorers (`rss <= x` gates, `rule 4:` findings, local `memory_losses`, pooled `rss_max`) classify as `auxiliary`, a target stricter than §2. Earlier evidence identities are unchanged; `allocation` enters the identity only when set.
- `bench/release_preflight.py` (the §3.5 gate): the former checks failed on growth over 10% on more than one corpus, on any secondary corpus, and on primary growth without a same-cell gain at most half the growth. They now report each such cell under `memory_reports` and in `preflight.md`, accepted by rule when some primary cell is at least 5% faster beyond noise and the growth is at most 64 MiB. Outside that envelope the gate still fails closed, and the failure says it needs the author's weighing, which a mechanical gate cannot do.

- `bench/two_arm.py` (the recalibration scorer, RELEASING §5c): a new opt-in `--memory-rule 2026-12-14` (with `--primary`). With it, a candidate ADOPTS BY TRADE when some primary corpus at that count is at least 5% faster beyond noise and every corpus above the gate, primary or secondary, grew by at most 64 MB. The default stays `558`, so recorded runs replay their frozen verdicts (all 159 earlier checks are unchanged; 4 new ones). A future recalibration registration opts in, so the 0.5.26 recalibration should pass `--memory-rule 2026-12-14`.

**Why it matters for 0.5.26:** whole-output first-touch (#3294) grows peak RSS 11–14% (about 3–4 MiB) on `text` 4T and `random` against a Wikidata 10T wall ratio of 0.818. Under the former preflight that composition would have failed §3.5 on memory alone, on two corpora, one of them secondary. Under the amended gate it passes with the growth reported (fixture `test_04b`, #3294's shape).

**Why handoff:** the preflight change is a substantive change to gate enforcement (RULES O2), so it needs one independent review by a different agent before merge. The claim is at `review`; the hold is released for `take-review`.

**What's next:**
1. Independent review of the PR at its exact head. Questions for the reviewer: is "≥5% beyond noise" right as `wall_hi95 < 1.0` with a point gain of at least 5%, as the sensor already reads substantial gain? Should growth above 64 MiB that a component's own PR already weighed and accepted still fail the release preflight (it fails closed here)? Then merge under the ordinary gates.
2. The 0.5.26 recalibration registration passes `--memory-rule 2026-12-14` to `two_arm.py`.
3. Slice (d): reliable ingestion of fresh benchmark evidence. The sensor reads only the four pinned manifest items (#1795, #1819, #2274, #2313); #3294's screen, #3296's pool-OSF result and the 0.5.25 recalibration never reach it. A receipt-driven adapter over workstation evidence bundles is the likely route.

**Incidents:** none
