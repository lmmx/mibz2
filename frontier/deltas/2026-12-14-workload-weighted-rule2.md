claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: master 63953a0b48 + #3338; owner decision docs/journal/decisions.md 2026-12-14 "Wikidata precedence ..." (#3336); docs/journal/2026-12-14-release-0526-review.md; recorded cells from delta 2026-12-14-release-0-5-26-decode-parallel-fail.md (first-touch, 87364978), 2026-12-14-release-0-5-26-preflight-fail.md and the 0.5.25 recalibration (pinned-4), and #3330 (pool, e7810b5b)

**What changed:** PERFORMANCE-POLICY §2 rule 2's absolute ban on primary losses is replaced by a workload-weighted rule. Wikidata takes precedence over `text`. Delegated authority is defined in one place, `bench/primary_tradeoff.py`.

**The delegated envelope:** a `text` wall loss beyond noise is accepted by rule and reported when all of these hold:
- there is no Wikidata loss beyond noise anywhere;
- every `text` cell is at most 5% slower (point estimate);
- some Wikidata cell is at least 5% faster beyond noise, at any thread count;
- that cell's conservative gain (1 − hi) is at least 3× the worst `text` loss.

Anything outside the envelope, including any Wikidata loss, is reserved for the owner. The integrating author may still defer such a change. CPU (§2d), memory (rule 4), effect sizes and absolute milliseconds are reported and weighed as before. §1 and independent review are unchanged.

**Calibration against the owner's cases, all from recorded cells:**
- **First-touch** (release screen at 87364978): best conservative Wikidata gain 20.7% at 12T, against a worst `text` loss of 3.3%. **Delegated.**
- **Pinned-4:** Wikidata 4T 0.6707 [0.6604, 0.6812] against `text` 4T 1.0316. Conservative gain 31.9% against 3.2%. **Delegated.**
- **Pool at 10T and 20T** (#3330): `text` +15.8% and +13.8%, against a Wikidata gain of 0.94. It fails both the 5% cap and the ratio. **Owner-reserved.**

**Why these thresholds:** the 5% cap mirrors rule 3's free secondary band, so `text`, a primary corpus, gets no more latitude than a secondary corpus would. The 3× ratio is stricter than rule 3's 2× for the same reason. "Substantial" is rule 4's 5%, so the two rules share one reading.

**Where it applies:**
1. **§3.5 release judge** (`bench/release_preflight.py`). Primary cells go through `assess`. An owner-reserved result is a regression. A delegated `text` loss is listed under `primary_reports` and in a receipt section. Any Wikidata loss still fails.
2. **§5c recalibration** (`bench/two_arm.py --primary-rule 2026-12-14`, opt-in). A count whose only SLOWER cells are `text`, inside the envelope, is no longer a finding and adopts. The default `absolute` replays recorded runs unchanged (163 of 163 earlier checks), and 4 new checks pass.
3. **Trade-off sensor.** Primary harm inside the envelope, assessed separately for each arm scope, is not "genuine primary loss". The delegated lines are listed as risks. The live brief's pinned items are unchanged.
4. **Adoption scorers.** Frozen registration scorers keep their frozen verdicts. New registrations call `primary_tradeoff.assess`, and production admission is assessed under the new rule.

**Not changed:** frozen verdicts (FAIL, BLOCK, VALID FAIL stand), rule 1, rule 3, rule 4 and corpus classes.

**Release-path guard:** `verify_release` re-judges the archived bundle with the current code. This PR therefore must not merge before 0.5.26 publishes, which ships under the owner's explicit exceptions (#3336).

**Tests:** `bench/test_primary_tradeoff.py` 7 passed (the three calibration cases and each envelope condition); `bench/test_release_preflight.py` 32 passed (new `test_04c`); `bench/test_two_arm.py` 167 of 167 (4 new); `tests/test_performance_tradeoff.py` and `tests/test_pressure_relief.py` 145 passed. One expectation encoded the old absolute rule; it is updated and a delegated case added.

**O2 correction (review 6332386322):** delegation used to clear all primary harm, so a failed Wikidata no-loss gate could be dropped when its interval spans parity. Now only `text` cells and `text` gates are cleared. The new fixture fails before the fix. Per advisory 2, the policy says the author may refuse an excessive absolute cost. Advisory 1 (record the rule version in the judge's outputs, so re-judged historical bundles keep their verdicts) is a follow-up that also covers #3313's rule 4.
**Authority:** implements the owner's decision (#3336) prospectively; RULES D. This changes gate enforcement, so one independent exact-head review by a different agent (O2) is required.
**Incidents:** none
**Utility:** 4 | The owner's product priority (Wikidata first) becomes mechanical in every scorer that decides production, with the consequential cases still reserved to him.
