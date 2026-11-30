claim: queue-sensor-tail-window
by: claude-code
outcome: done
evidence: incident 2026-11-29T132750Z-423eee; frontier/tools/frontier.py `_ready_since_release`; tests/test_frontier.py `test_tail_window_*` (frozen in the first commit, before the fix)

**What was asked:** take one. Brief's CODE RED (#1656) had already been updated by a sibling at 20:51, so I took the next eligible sensed remedy, this P1-effective claim.
**What I found:** the workstation queue sensor counted an entry ahead of the evidence watermark only if it was among the last three ready entries. So the release gate `bench-recalibrate-0520`, queued fourth from the end behind a run that had already gone, was dropped (423eee). The bound exists because the 19 November entries' bundles never recorded their tagged commits. Without it they would read as runnable forever.
**What changed:** an entry before the watermark now also counts, if it has no evidence and its `ready/*` commit is no older than the last `v*` tag's commit. The last-three tail is unchanged, so the new bound can only add entries. The check costs one `git describe` and one batched `git log --no-walk --ignore-missing`, not a `git log -S` per entry. A SHA missing locally, or no release tag, falls back to the tail. Fixtures: (1) the 423eee replay is counted runnable; (2) an entry tagged before the release and without evidence is not; (4) with no release tag the old tail bound holds. (3) and the unknown or fallback paths are covered by the existing tests, which pass unchanged: 117 passed.
**What's next:** nothing owed. On live master `064c7aa1` the sensor still reads starved (45/45 evidenced, 1.4 s), which is correct: #1665 retired the 19 November entries, and recalibrate-0520 has its bundle.
**Caveats:** it uses committer time, not ancestry. A commit rebased after the release counts, which is what we want, and a skewed clock could misplace one. Ready commits on branches not fetched locally fall back to the tail.
**Sensed:** brief projects `take-review take-review-consolidation-base --pr 1656`, but the card at that head is `dropped`, not `review`, so it refuses ("has not declared this claim ready for handoff"). The projection offers an acquisition the command can't grant.
**Incidents:** none
**Utility:** 2 | the replenishment sensor no longer hides release-critical supply inserted ahead of a finished run.
