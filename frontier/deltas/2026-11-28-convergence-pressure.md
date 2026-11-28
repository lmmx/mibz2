claim: convergence-pressure
by: claude-code
outcome: partial
evidence: fixtures frozen at edb58417 before any sensor code (frontier/convergence/fixtures.json, replay.json); frontier/tools/convergence.py; tests/test_convergence.py 8/8; live run on master 1ed42789 at 2026-11-28T23:5xZ; hold-ref history (refs/heads/hold/*, 245 distinct acquisitions, unshallowed)

**What was asked:** sense mature software and release chains that are not converging, and derive reversible pressure toward their smallest legitimate next disposition. It must stay read-only, deterministic and fail-closed, and it must never accept, waive or assign.
**What I found:**
- **Pickup can be observed without prose.** Every `hold/*` commit is `hold <claim>: <holder> <session>`. The first commit per (claim, session) is an acquisition, so "passed over" means distinct acquisitions of *other* work after a next action became eligible and unheld. It is an observation, not an age threshold.
- **Replay: release-0-5-18.** At 09:30Z its next gate, review of preflight #1256, had been eligible since 00:07Z. In that time 38 other acquisitions landed (41 by 09:59Z, when prep finally ran). The sensor would have flagged it all night. Coordination latency was about 9.9 h; the i9 execution it waited for took about 1 h. At 13:38Z (published and reported), pressure decays to `dispositioned`.
- **Replay: four-lane adoption.** Each of its three required follow-ons (adopt, the bounded-slab rescue, the promote decision) was caused by a recorded verdict (e98948b6, ccfa473f, 22f2d7d6). Its two pins (9875c712, 575fa98a) changed code. So the "one more thing" pattern here is **justified correction, not unjustified scope growth**, and the sensor says so. What remains is an owner-only gate: no agent pressure, `DO NOT ADOPT` preserved verbatim, the decision listed once. 26 acquisitions since 17:40Z show the swarm working around it, not stalling on it. The sensor cannot turn that gate into agent work, and it should not.
- **Live, now:**
  - release-0-5-19: both bundles returned unread (0305d868, 54767187), next action read/verify/judge, `held` by a sibling.
  - scanner-a3-k3: `moving` (awaiting its i9 bundle).
  - Five owner gates, oldest three-arm-experiment at 57.6 h.
  - No chain carries pressure right now.
**What changed:**
- `frontier/tools/convergence.py`: a pure `sense(chains, env)`, plus a live adapter that reuses result_to_release, holds, queue and evidence read-only, and a CLI (`python3 frontier/tools/convergence.py [--json] [--can …]`).
- `tests/test_convergence.py`, wired into `.github/workflows/frontier.yml`.
- One paragraph in `frontier/sensate-backpressure.md`.
- The claim's `owned_paths`.
- No change to `frontier.py` (leased by ship-completion-pressure, #1341). No claim priorities, queue entries, tags, merges or dispatches.
**What's next:** (PR #1482, claim at `review`)
- Independent exact-head review of this PR (the claim's done_when).
- After #1341 merges and its hold is released, a small follow-on prints `format_lines` under brief/status. The release chain then reads #1341's structured next gate in place of "returned evidence or unknown".
**Caveats:**
- Ready tags keep no history, so the live view cannot see re-pinning. The re-pin signal is fixture-tested only.
- Acquisitions include renewals by new sessions and are counted swarm-wide. Being passed over shows the work was not picked, not why.
- Replay inputs are hand-normalised from the cited records.
- Nothing here measures whether the pressure would have changed behaviour.
**Incidents:** none (my first claim attempt failed on a missing repo-local git identity; set per CLAUDE.md and retried).
**Utility:** 2 | the overnight release stall now has a mechanical, non-age signal; the four-lane case is shown to be an owner gate, not drift.
