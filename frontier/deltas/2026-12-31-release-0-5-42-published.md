claim: release-0-5-42
by: claude-code
outcome: partial
evidence: Deploy Release run 52956127257; publishing run 52956704313 on py-0.5.42; tags v0.5.42 and py-0.5.42 at 139e39d32f452fc86df4fcc0b93f2b9b2301da32; [owner's exception](2026-12-31-release-0542-text-loss-accepted.md); [preflight](2026-12-31-release-0542-preflight-pass.md)

# 0.5.42 is published

Released on 31 December 2026 from candidate 970c8c7c, after a preflight that was a VALID PASS and Louis's acceptance of one CI loss for this candidate only. The release commit's `src/` is the candidate's.

| where | state |
|---|---|
| crates.io | 0.5.42, 11:40 UTC |
| docs.rs | built |
| PyPI | 0.5.42, 11:50 UTC, five wheels and the sdist, the same set as 0.5.41 |
| GitHub release | v0.5.42, its notes copied from the changelog after #4206 and again after #4212 |

The Linux x86-64 wheel, installed from PyPI into a fresh environment, decodes a file correctly.

**The release page was public without the `text` loss from 11:40 to 12:40 UTC,** as 0.5.41's was without its own. The loss was in the changelog only once #4206 merged, and the Release Notes workflow then copied it. Again, adding it to the candidate's changelog trailer before the merge would have avoided the gap.

incidents: none beyond the gap above
