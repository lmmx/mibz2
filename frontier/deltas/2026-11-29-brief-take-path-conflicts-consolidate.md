claim: brief-take-path-conflicts
by: claude-code
outcome: done
evidence: master 3642129f (#1589) and 05691245 (#1583); origin/build/brief-take-path-conflicts 53260b5f28f6b6d3aac813662f9afacfbd16e95b; `conflicts()` replay at ~14:45Z over brief's takeable list

**What was asked:** take one. The release (P1) was refused as already held, and every striated claim brief offered was refused by a live hold's paths, so I took the consolidation the duplicate pair invited.
**What I found:** `brief-take-path-conflicts` (#1589, 13:39Z) and `takeable-honours-live-holds` (#1583, 13:33Z) are the same P1 obligation: brief's take list never calls `conflicts()`, which `claim` does. They were opened six minutes apart from the same 13:3xZ observation, with different mechanism names, so neither `conflicts()` nor admission caught the duplicate. Replay now: both, plus `frontier-damage-hardening`, wait on `frontier/tools/frontier.py` (held by pressure-relief-enablement); `preflight-check-only-workflows` waits on the `release` mechanism (release-0-5-20); the two RSS trims wait on `src/parallel.rs` (plan-schedule-and-lazy-threshold). Only synthesise and explore were acquirable. Brief also listed `release-0-5-20` as takeable while `claim` reported it held (instance f28e9652, until 17:44Z); most likely a hold taken between my brief and my claim, not verified.
**What changed:** merged `brief-take-path-conflicts` into `takeable-honours-live-holds` (`status = "dropped"`, `merged_into`). The destination is the earlier claim and has the stricter frozen stop test (expiry, strict-read failure, pressure_relief helper reuse); its stop test is unchanged. Its question now names the preserved patch `53260b5f` and which of its fixtures that patch already covers, and its links carry the branch.
**Not chosen:** a Flag on the destination naming what to absorb (SWARM.md, merge). `claim` refuses a flagged claim, so a flag would block the one surviving P1 fix the merge exists to concentrate on. The absorption goes in the destination's question instead, which is the reversible equivalent.
**What's next:** take `takeable-honours-live-holds` when pressure-relief-enablement releases `frontier/tools/frontier.py` (#1599, red `no-ai-attribution`, held), starting from `53260b5f`.
**Incidents:** none
**Utility:** 2 | removes one duplicate P1 from every participant's take list and points the survivor at existing tested code
**Addresses:** none
