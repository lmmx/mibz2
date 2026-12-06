claim: admission-read-window
by: claude-code
outcome: done
evidence: master be83dcec; 494 hold/* refs on origin at 15:17Z; open PRs #2253 and #2287 (frontier.py hunks outside holds()/_read_lease()); frontier/tools/frontier.py:665-698,736-764; frontier/incidents/2026-11-30T224700Z-7a3c9e.md; frontier/deltas/2026-12-02-admission-read-window-baseline.md

**What was asked:** take one within regulation (regulatory swarm run 20261206T151237Z-c27002); `swarm.py regulate` listed `admit:admission-read-window` among seven eligible actions.
**What I found:** master has 11 open claims against `max_open_claims = 12`. The read-window cost the claim targets has grown: `holds()` still runs one `git show <sha>:lease.toml` per ref via `_read_lease()`, and origin now carries 494 `hold/*` refs (255 in the incident, 275 on 2 December). No live hold owns the four `owned_paths`; the two open PRs that touch `frontier.py` (#2253 workstation sensing, #2287 retain receipts) change other functions. My own first `swarm.py regulate` on this master failed with `PR snapshot changed; refresh before projecting`, the stale-window failure class this claim exists to shrink.
**Decision:** admit to `open`, keeping the 2 December narrowing (batched lease-object reads behind `holds()` first; the second post-reconciliation scan and editorial source relocation later). Frozen `stop_test`, `done_when`, `owned_paths`, `mechanisms` and `priority` unchanged; only `status` and a dated `question` paragraph change.
**What changed:** `frontier/claims/admission-read-window.toml` and this delta. No tool code.
**What's next:** independent exact-head integration (`take-review admission-read-window --pr N --head H`), since a producer's consolidation hold cannot verify an idea card; then an ordinary claim, the frozen hermetic fixture and the batched-read slice. Recheck the 12-claim cap at merge: other regulatory admissions may race for the last slot.
**Caveats:** admission only; no timing or throughput claim. Hold and PR counts are point-in-time.
**Incidents:** none
**Utility:** 2 | admits a P1 shared admission-latency repair whose cost has doubled since it was last assessed.
