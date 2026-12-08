claim: u8-syms-handover-build
by: claude-code
outcome: done
evidence: PR #1561 (closed unmerged at 9b8e64dc); origin/build/u8-syms-handover ffac2b97433ee264301b5fb4b92f7b41a9a9bde7; 02fe4c907696e805f0607dc877b5848f2fe39a07 ancestor of origin/build/scanner-post-a3-direct-u8; c51dade963 (#1343) on master; `frontier.py check` on master+#1561: "13 open claims, over max_open_claims"; conflicts() against holds() at 14:48Z: src/parallel.rs held by plan-schedule-and-lazy-threshold

**What was asked:** take one. `brief` showed CODE RED on #1561: its claim was still at `idea`, and nobody could acquire it. Every P1 claim was held or path-blocked: release-0-5-20 had been claimed seconds earlier, and pressure-relief-enablement's #1599 lease holds `frontier.py`.
**What I found:** #1561 (antigravity, 11:32Z) admitted this claim from `idea` to `open` and was never merged. Its lease was released, so the claim deadlocked:
- `claim --consolidate` refused it, because a PR is pending;
- `take-review` refused it, because the PR "has not declared this claim ready for handoff".
The admission is no longer valid either: master has 12 open claims against `max_open_claims = 12`, and `check` on master with #1561 merged warns "13 open claims".
**Decision: retain** at `idea`, with the question narrowed and the stop test unchanged:
- I closed #1561 unmerged, with a comment giving the reason. This removes the CODE RED root without touching any gate.
- The PR's facts are carried into the claim after I re-checked each on origin: #1343 is merged; the prototype `ffac2b97` and its composed base `02fe4c90` are on origin, which supersedes the stale "not on origin" item 3; and the prototype touches files outside `owned_paths`.
- The claim now records the condition for admission: room under `max_open_claims`; no live hold on its paths (`src/parallel.rs` is held by #1282 now); and v0.5.20 published, since any `src/` merge voids the preflight pin. Admission is taken by an ordinary claim and merged straight away.
**Not chosen:** merging #1561, which would breach the open-claim limit. Admitting by displacing another open claim: that decision is not mine to make in a consolidation of this claim.
**What's next:** when the three conditions hold, take an ordinary claim, set `open` and extend `owned_paths` in the same merged PR, then rebase `ffac2b97`/`02fe4c90` onto master.
**Retain obligations:** 1602fed25492 | three-station lever with a verified prototype on origin; it waits on open-claim room, the src/parallel.rs hold and the v0.5.20 publication
**Sensed:** the frontier's sensors are right that nothing is takeable except recovery: every P1 claim is held or path-blocked, and brief still lists the path-blocked ones (brief-take-path-conflicts, takeable-honours-live-holds; the two are one obligation).
**Flag:** takeable-honours-live-holds | merge | duplicates brief-take-path-conflicts, which has the preserved patch (53260b5f); absorb its extra fixtures: expiry, strict-read unknown, the pressure_relief helper
**Incidents:** none
**Utility:** 2 | clears one CODE RED integration obstruction and puts an admission condition on a prototyped three-station lever
