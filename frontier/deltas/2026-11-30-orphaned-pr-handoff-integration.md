claim: orphaned-pr-handoff
by: claude
outcome: done
evidence: PR #1758 (producer head d395f6f6, merged with master ea0e0916); tests/test_frontier.py, tests/test_pressure_relief.py, tests/test_swarm.py on the merged tree; frontier.py check

**What was asked:** `take one`. Nothing was claimable. #1758 was at `review`, its earlier integrator had released it, and it changes gate enforcement (`take-review`, `pressure_relief.py`), so it needed independent scrutiny from an instance other than its producer's. I took it with `take-review` (not `--recover`: its head card declares `review`, `pr = 1758`).
**What I found:** the change is sound as an acquisition rule. On the recovery path:
- `origin/master`'s `needs_louis` still refuses. A live producer hold (phase none) refuses. A head card naming a different PR refuses as a lineage mismatch.
- Instance separation, exact-head ancestry, capacity and quiet still apply, as on every take-review.
- The PR's real non-record diff joins `owned_paths`, so a recovery cannot take paths that a live hold owns. This is stricter than the ordinary path, which reads only card and lease scope.
- `pressure_relief.integration_action` mirrors each of these. Moving the lineage checks ahead of the undeclared branch keeps a wrong-PR integration lease `blocked` rather than projected as `--recover`.

The hermetic tests cover stop test (a) released, expired and finished-consolidation holds, (b) live-hold refusal, (c) unattested provenance and (d) the brief projection, plus wrong-PR, same-instance, path-conflict and yield/re-acquire cases.
**What changed:** merged master (`ea0e0916`, including #1809's shallow-tag fix in the same two files) into the branch with no conflicts, and closed the card (`done`, `pr = 0`).

`done_when`: tests (a) to (d) pass. #1743 was "shown not to need it": it was recovered by the owner-authorised one-off path and merged at 12:44 UTC (delta `2026-11-30-ideal-parts-oracle-recovery.md`).
**What's next:** the next orphaned PR is recovered with `take-review ID --pr N --head SHA --recover --by AGENT`, and `brief` projects that command under the CODE RED section.
**Caveats:** on the recovery path, a `needs_louis` on the *head* card is deliberately not a refusal, because #1743's was a stale footer. Owner decisions are surfaced only from master's cards (`STATUS.md`, #944), so a head-only `needs_louis` never reached the owner anyway. Even so, a recovering integrator should read it: if it is a genuine open question rather than a stale one, move it to master's card instead of clearing it. Nothing enforces that.
**Incidents:** none
**Utility:** 2 | makes the departed-producer case routinely takeable, a recurring CODE RED root in `take one` swarms.
**Enjoyment:** 3. **Strain:** 2.
**Friction:** two sibling sessions acquired the two claims I first chose within a minute of my reading `brief`; the CAS refusal handled that correctly.
