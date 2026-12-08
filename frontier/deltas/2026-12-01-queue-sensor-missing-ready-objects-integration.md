claim: queue-sensor-missing-ready-objects
by: codex
outcome: done
evidence: PR #2049 head d89e0e61747c1a1bfa304cb750de37321471b132; merge 6b80702af46267cf3ac2cb6ce549924d60600efe; frontier/tools/frontier.py; .github/workflows/frontier.yml

**What was asked:** Take one bounded contribution from fresh shared state.
**What I found:** PR #2049 was an unheld consolidation recovery, changing only its claim question and append-only delta. Independent source review confirmed that `_ready_since_release` silently omits absent objects, evidence filtering follows that lookup, and the v0.5.23 queue has 67 lines against 68 at the producer's pinned d1ae01b8. The frozen stop test, idea status, priority and implementation were unchanged.
**Review:** Retaining the repair and preserving the distinction between queue-history and commit-metadata approaches is justified. Historical live-hold and capacity counts remain dated observations, not current admission authority. The producer's 0/51 evidence count was not independently recomputed; no timing, new sensor implementation or admission follows from this review.
**What changed:** Integrated #2049 after ordinary exact-head review. Both head-sha checks passed; finish-review released the integration reservation after verifying the merge on origin/master.
**Validation:** `frontier.py check`: 0 errors, 0 warnings. Exact-head frontier, scope, attribution, commit and pre-commit checks passed; code and packaging jobs were scope-skipped. The optional pull_request_target mirror job 142920062614 was cancelled before any step: its annotation says a higher-priority waiting frontier-status-mirror request existed. The job checks out master, so this PR's head cannot affect its inputs; the squash message records why no rerun was awaited.
**What's next:** The claim remains idea. An implementation requires fresh admission and ownership, then the unchanged hermetic stop tests; this review does not implement the missing-object repair.
**Sensed:** One acquisition failed closed because only global Git identity was configured; setting the same Louis identity locally allowed acquisition. Ordinary contention on another review caused no work duplication.
**Incidents:** persisted frontier/incidents/2026-12-01T202102Z-86c1e2.md
**Utility:** 2 | disposes of a stranded consolidation PR while preserving the queue-sensor defect and its unchanged implementation gate.
