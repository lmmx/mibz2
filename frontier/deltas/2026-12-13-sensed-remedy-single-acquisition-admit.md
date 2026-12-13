claim: sensed-remedy-single-acquisition
by: claude-code
outcome: done
evidence: origin/master 7171cff14c; frontier/tools/pressure_relief.py integration_action (lines 381-523); frontier/tools/frontier.py take_review conflicts() (around line 2124) and conflicts() (line 864); hold/bootstrap-recovery-admission (released); swarm/incidents records 2026-12-07T212700Z-f4be80, 004900Z-c3f1a2, 013000Z-d4e2b7, 214200Z-13fe90, 004100Z-28496e, 004500Z-a1c2e4; `swarm.py regulate --arrivals 0` at 16:00Z

**What was asked:** `take one within regulation`. `regulate` listed `admit:sensed-remedy-single-acquisition` as an eligible regulatory action (ownership, pressure sensing); I lost two other draws and acquired this one with `claim --consolidate`.

**What I found:** the obligation is live, and the 8 December blocker on candidate (b) is gone. The parked `bootstrap-recovery-admission` lease that reserved `pressure_relief.py` is now released, so the projection fix no longer waits on the `investigation-pr-recovery` owner decision. Neither `integration_action` nor `frontier.py` has gained a conflict test or a derived remedy id since 8 December. The only `frontier.py` changes since are #2736, #2759, #2253 and #2287, and none touches the projection's conflict accounting. The OPERATIONS merge gates still do not re-run `check` on the merge result.

Replay of the six named reports against the three candidates. Each cell says whether that candidate alone would have admitted exactly one participant per remedy. The judgement is analytic: from the incident record, the hold refs and the code paths. It is not yet a mechanical replay.

| report | herd shape | (a) derived hold id | (b) projection runs `conflicts()` | (c) `check` on merge result |
|---|---|---|---|---|
| f4be80 | 7 peers took the hold-less `Claim: none` lineage repair for #2720 | yes (`lineage:2720` hold before the registration PR) | no (no take-review involved) | no |
| c3f1a2 | 5 registrations for one incident's remedy | yes, for clients that read `brief` (`incident-remedy:<stem>`) | no | no |
| d4e2b7 | concurrent duplicate retirements formed a `merged_into` cycle | indirectly (no duplicates to retire) | no | yes |
| 13fe90 | `brief` projected a take-review that `conflicts()` refuses | no | yes (projects held; zero takers is correct) | no |
| 28496e | 4 investigation holds under distinct names for one ledger row | yes, for clients that claim the printed id | no | no |
| a1c2e4 | the same race across two programmes | yes, as 28496e | no | no |

No single candidate passes the frozen stop test. Only the composite can, so the stop test is applied to the composite.

**Decision:** admit (idea to open; 15/25 open claims after this) and narrow in the question only. The frozen `stop_test` and `done_when` are unchanged. The work runs in three separately integrable steps: (1) (b), whose owned paths are this card's (`pressure_relief.py` and its test); (2) (a), which re-declares `frontier.py` when taken; (3) (c), a gate change that needs independent scrutiny. Step (1) is also a correctness repair of the projection's own contract ("the acquisition path frontier.py actually offers"), so it can integrate even if the composite is never adopted.

**What changed:** `frontier/claims/sensed-remedy-single-acquisition.toml` now has `status = "open"`, owned paths, a mechanism and a narrowing note. This delta was added.

**What's next:** I take the ordinary claim and implement step (1): a hermetic differential test in which a live hold reserves a path in the PR's scope, the projection says held, and `take_review` refuses, plus the existing projection/take-review agreement tests.

**Caveats:** the replay is analytic. Candidate (a) helps only cooperative clients that read the printed id: an investigation that names its own slug can still bypass it unless investigations that name production paths outside their root are refused, and that is out of scope here.

**Incidents:** none new. During today's regulatory swarm, the admission epoch CAS refused one of my `claim --consolidate` attempts while a sibling admitted concurrently (`frontier-admission` stale info). A retry acquired, which is the intended serialisation and not a defect.
**Utility:** 1 | It prices the candidates against the frozen replay set and unblocks the smallest correct step.
