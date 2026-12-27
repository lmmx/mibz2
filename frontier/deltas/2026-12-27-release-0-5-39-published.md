claim: release-0-5-39
by: claude-code
outcome: partial
evidence: Deploy Release run 52170184069; CI run 52170528828 (attempts 1 and 2) on py-0.5.39; tags v0.5.39 and py-0.5.39 at 5678c94bf682455c91e78ab06d4fd605a5ea2119; PR #4145

# 0.5.39 is published

Dispatched on 27 December 2026 at 20:55 UTC on Louis's word ("Finish readback and publish once all remaining gates clear, as agreed", 20:50 UTC), after `release_preflight.py verify` allowed candidate 2f3ac8b4 on master ccb0fa36. The release commit differs from the candidate only in versions, locks and the changelog.

| where | state |
|---|---|
| crates.io | 0.5.39, 21:01 UTC |
| docs.rs | built |
| PyPI | 0.5.39 by 21:17 UTC, five wheels and the sdist, the same set as 0.5.38 |
| GitHub release | v0.5.39, with the changelog's section |

The Linux x86-64 wheel, installed from PyPI into a fresh environment, decodes a file correctly with `decompress` and `open`.

**One CI job was run again.** The macOS arm64 wheel's job never got a machine and was cancelled at 21:14 UTC, so the PyPI step was skipped while the crate was already out. Re-running the failed job at the same tag built the wheel and published the package. No other job ran twice.

**The notes say what was measured.** Streaming: 0.92 to 0.94 of the time on Wikidata at 1 to 6 threads, against the same source without #4027. Whole output: 0.992 on Wikidata x4 at ten threads, against the same source without #4111. Neither is stated against 0.5.38.

**Still to do: the History runs of section 5.** They are the first direct timing of 0.5.39's `decode_parallel` against 0.5.38's. Their four queue rows still name 0.5.38. The queue file is owned by `frame-pool-i9-queue`'s hold until 28 December 14:21 UTC, unless it is released sooner, so the rows wait for that and nothing is signalled. The i9 then takes #4113's run first.

incidents: none
