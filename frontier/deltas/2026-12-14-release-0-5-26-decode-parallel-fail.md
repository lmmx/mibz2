claim: release-0-5-26
by: claude-code
outcome: partial
evidence: bench-release-0526-decode-parallel-i9/20261214T120933Z-37affa439f22 on origin/evidence (batch-0000 sha256 5899fbe7…560d, final batch-0001 sha256 2027a69e50df858b8fc6b59fc5d0c7587e6f70f983513ae13efa35be1d925e91, re-verified; ended exit 0, COMPLETE registered grid); scored by research/composition-probes/release-0526-decode-parallel/score.py at 37affa43 (verify_grid ok, 576 runs)

**Verdict: FAIL** (frozen RELEASE reading: a primary wall regression beyond noise at any cell fails). These are `mibz2-whole` (production `decode_parallel`, first-touch) over `mibz2-whole-append` (0.5.25's body), unpinned:

| corpus | 2T | 4T | 8T | 10T | 12T | 20T |
|---|---|---|---|---|---|---|
| Wikidata | 1.0086 [0.9897, 1.0279] | 0.9592 [0.9452, 0.9734] | 0.7799 [0.7626, 0.7976] | 0.7846 [0.7624, 0.8075] | 0.7721 [0.7523, 0.7926] | 0.7830 [0.7649, 0.8016] |
| text | **1.0322 [1.0086, 1.0564]** | 0.9948 [0.9787, 1.0111] | 1.0168 [0.9978, 1.0361] | 1.0264 [0.9997, 1.0538] | **1.0135 [1.0006, 1.0265]** | **1.0328 [1.0041, 1.0623]** |
| random | 1.0152 | 1.0167 | 1.0091 | 1.0205 | 1.0242 | 1.0229 |

- **Absolute effect:** text costs about +0.3–0.6 ms on an ~18 ms decode. Wikidata saves about 25 ms on about 112 ms at 8–20T. Random's ≤2.4% is within rule 3's 5%.
- **Memory:** VmHWM rises by at most +3.1 MiB on every cell, within rule 4.
- **CPU:** Wikidata CPU is +7.5–9.2% where its wall falls 21–23% (§2d, proportionate). Text and random CPU is +1–4.7% with no wall gain.
**Why #3294's own screen read text as neutral:** it ran `--spread` (pinned one CPU a core). Unpinned, Python's default, the first-touch helper is an extra runnable thread beside the asked threads. On text's small output it buys no page-fault time and costs scheduling. This is consistent with #3294's own readback, which noted a CPU cost on small outputs with no wall gain.
**Disposition:** publication of 0.5.26 is blocked (the registration's rule: "A FAIL blocks publication. The offending candidate is reverted or repaired ... never repeated to chase a pass"). #3312 already failed §3.5 and is being reverted (#3334). With #3294 failing too, no 0.5.26 candidate currently passes its release gates.
**Owner decision (needs_louis on release-0-5-26):** PERFORMANCE-POLICY §2 rule 2 forbids a primary loss beyond noise, and no delegated trade exists, so shipping first-touch as is needs an owner exception. Options:
- (a) An owner exception: ship first-touch for Wikidata −22% wall at 8–20T unpinned, against text +1.4–3.3% at 2/12/20T, about half a millisecond.
- (b) A repair under the existing rules: run the helper only where the output is large enough for touch-ahead to pay. That is an adaptive dispatch on observed output scale (§2 allows it). It is #3294's own recorded follow-up. It needs new code, a frozen registration with held-out validation of its line, and a fresh run of this screen and §3.5. That is about 1.5–2 hours, with no guarantee.
- (c) Defer 0.5.26.
Recommendation: (b), with (a) available if the owner prefers to ship now. The text cost is real but tiny in absolute terms, and the Wikidata gain is large. That trade is the owner's to make, not the release holder's.
**Incidents:** none
