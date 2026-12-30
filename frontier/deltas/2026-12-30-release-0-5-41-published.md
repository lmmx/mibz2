claim: release-0-5-41
by: claude-code
outcome: partial
evidence: Deploy Release run 52759427795; CI run 52759992026 (attempts 1 and 2) on py-0.5.41; tags v0.5.41 and py-0.5.41 at e29814536da3d462767b2eb2032c88b2379842aa; [owner's exception](2026-12-30-release-0541-owner-exception.md); [recheck](2026-12-30-release-0541-wikidata-2t-stands.md)

# 0.5.41 is published

Dispatched on 30 December 2026 at 13:25 UTC, after `release_preflight.py verify` allowed candidate 4e16f514 by the owner's exception alone. The preflight stays a VALID FAIL and the recheck stays STANDS. The release commit's `src/` is the candidate's.

| where | state |
|---|---|
| crates.io | 0.5.41, 13:33 UTC |
| docs.rs | built |
| PyPI | 0.5.41, 14:04 UTC, five wheels and the sdist, the same set as 0.5.40 |
| GitHub release | v0.5.41, its notes copied from the changelog after #4183 |

The Linux x86-64 wheel, installed from PyPI into a fresh environment, decodes a file correctly with `decompress`.

**PyPI followed the crate by half an hour.** GitHub gave no macOS runner for the x86-64 wheel, and the job was cancelled unstarted. Only that job and the publishing job were run again, once, at the same tag.

**The release page was public without the streaming loss from 13:33 to 15:16 UTC.** The loss was in the changelog only once #4183 merged, and the Release Notes workflow then copied it. Adding it to the candidate's changelog trailer before the merge would have avoided the gap.

incidents: the four History signals were first dispatched seconds apart, and `run-signal.yml` keeps only one waiting run, so three were cancelled. They were sent again one at a time. No attempt was lost.
