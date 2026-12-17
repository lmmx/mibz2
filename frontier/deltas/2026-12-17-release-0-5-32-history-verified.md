claim: release-0-5-32
by: claude
outcome: done
verdict: history-verified
evidence: Documentation site run 49984505166 at 18b265d1, [runs recorded](2026-12-17-release-0-5-32-history-runs.md), [released x4](2026-12-17-release-0-5-32-x4-released.md), [preflight](2026-12-17-release-0-5-32-preflight-receipt.md), [recalibration](2026-12-16-release-0-5-32-recalibration.md)

# 0.5.32 published and verified

**Published.** Deploy Release (run 49947244351, 01:04Z, master 4503910d, candidate 631ac4bf, patch) tagged v0.5.32 and py-0.5.32 at 5d90372e, CI on the tag passed, and crates.io (0.5.32), PyPI (five wheels and the sdist), docs.rs (200) and the GitHub release show it. The release shipped without a `Changelog-Performance:` trailer, so its CHANGELOG section and GitHub release body were first the previous version's; #3603 and #3609 wrote the section and the Release Notes workflow replaced the body (now the released-tag figures).

**Gates.** Candidate checks green; paired CI bench (run 49922809918, head 05cf41cc against v0.5.31, EPYC 9V74, 4 cores): Wikidata 4T wall -6.8% (-8.8, -4.7), CPU -5.5%, one flagged cell (onebyte 4T +2.3%); section 5c sweep returned with all 43 decisions NOT ADOPTED and the frozen verdicts reproduced byte for byte; the section 3.5 i9 preflight VALID PASS; no research feature's retention changed (Cargo.toml features untouched since v0.5.31).

**Result (released tags, Wikidata x4, 838,800,784 B, whole-output decode_parallel, unrestricted 20 CPUs).** 0.5.32 over 0.5.31 at ten threads: API 0.9486 [0.9351, 0.9622], 170.8 to 160.6 ms, 4.912 to 5.222 GB/s; wall 0.9658, CPU 0.9483, RSS 0.9998. At twenty threads API 0.9540, 5.227 GB/s. Against 0.5.30 (184.5 ms) the two releases together are about 13% faster. This is the first shipped whole-output API above 5 GB/s on x4; the 5.5 GB/s stretch and the 10 GB/s destination are open.

**History.** The three post-release runs are recorded (#3609). The live History page (site run 49984505166, last modified 05:57Z; the first fetch after the deploy still served the 05:36Z build) lists the 0.5.32 records first in the Release scaling section (2026-12-17), in Whole-output decode_parallel ("0.5.32 against 0.5.31: whole-output decode_parallel, 2026-12-17") and in the In-memory reader section ("0.5.32: the public in-memory reader, 2026-12-17, release run"), read in headless Chromium in a fresh context and again on a second visit in the same context. Not exercised: switching between the hero's three views, so that each view keeps its own run is checked for 0.5.31 (2026-12-16-release-0-5-31-history-verified.md) and unchanged here; the x4 release comparison is deliberately not recorded under History, so the single-corpus series is not combined with it.

**Reader review (section 6a).** What is new for a user: whole-output decode_parallel on the large Wikidata output decodes about 5% faster and uses about 5% less CPU than 0.5.31 on a many-core machine, 5.2 GB/s on the i9-10900K; ordinary small or few-thread workloads are unchanged. A modest result: the CHANGELOG and the History page answer it, and no existing blog post describes the mechanism (direct-page spelling with a fused local RLE1 and CRC settlement), so there is nothing to correct or link forward from. No new post is warranted for a 5% step; the mechanism is recorded in the #3491 research record and the registration. No blog changes made.

**Downstream.** wikidata-pq PR 240 (mibz2 0.5.32): its PR-tier bench shows no end-to-end change beyond noise (0.99x, ETA 3h52m to 3h49m, parity passed), so by that repository's merge rule it stays open and unmerged; a comment records the result.

**Not done / continuations.** Candidates for 0.5.33 stay with their own claims: #3502 (HOLD at 4.974 GB/s on the screen), #3498 (not fit to queue), #3497, #3499, #3501, #3503 and #3478; #3527 and #3530 stay unfunded. The refusal-receipt and signal-ancestry reliability work (#3569, #3572) shipped alongside. The release claim closes with this delta.
