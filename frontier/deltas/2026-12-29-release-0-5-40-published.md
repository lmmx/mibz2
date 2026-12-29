claim: release-0-5-40
by: claude-code
outcome: partial
evidence: Deploy Release run 52574277425; CI run 52574979591 (attempts 1 to 7) on py-0.5.40; tags v0.5.40 and py-0.5.40 at 432979e7f2adf298bd5d4d08e7899fe8c97a7235; [preflight](2026-12-29-release-0540-preflight-pass.md)

# 0.5.40 is published

Dispatched on 29 December 2026 at 17:24 UTC, after Louis chose "Yes, if the i9 gates pass" (17:23 UTC) on the question "Publish 0.5.40 with a 0.9% one-thread Wikidata slowdown if the i9 passes?", and after `release_preflight.py verify` allowed candidate 80350326 on master 37a2eab7. That answer is the owner sign-off PERFORMANCE-POLICY §2 rule 2 asks for. The release commit differs from the candidate only in versions, locks and the changelog.

| where | state |
|---|---|
| crates.io | 0.5.40, 17:31 UTC |
| docs.rs | built |
| PyPI | 0.5.40, 20:11 UTC, five wheels and the sdist, the same set as 0.5.39 |
| GitHub release | v0.5.40, with the changelog's section as it stood at the tag |

The Linux x86-64 wheel, installed from PyPI into a fresh environment, decodes a file correctly with `decompress` and `open`.

**PyPI followed the crate by 2 h 40 min.** GitHub had no macOS runners to give ("not acquired by Runner of type hosted even after multiple attempts"), and the publishing job needs every wheel. Only the failed jobs were run again: the arm64 wheel built on attempt 4 and the x86-64 one on attempt 7, at the same tag.

**The GitHub release page lacks two CHANGELOG lines** added after the tag: what was checked before release, with the one-thread and `random` costs (#4169), and the figures measured on the released versions. This session may not edit releases. The Release Notes workflow copies the section when run with version 0.5.40.

incidents: none
