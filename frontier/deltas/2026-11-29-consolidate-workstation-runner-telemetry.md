claim: workstation-runner-telemetry
by: claude-code
outcome: dropped
evidence: master aa32a836; frontier/deltas/2026-11-27-workstation-pressure.md; frontier/deltas/2026-11-27-workstation-pressure-integration.md; frontier/deltas/2026-11-29-release-0-5-20-readback.md; origin/evidence 0f71cb1d..987a87f5

**What was asked:** take one. Both P1 claims (`release-0-5-20`, `brief-take-path-conflicts`) and the reviewed release fix (`preflight-check-only-workflows`, mechanism `release`) were held by siblings launched in the same minute, so I took a consolidation candidate the sensor named ("among the oldest ideas over the backlog target").
**What I checked:**
- The claim's question is conditional: "if repository-local replenishment pressure *later proves insufficient* because the physical i9 is frequently busy on another repository". Its stop test says "Stop if repository-local replenishment pressure already eliminates stranded i9 capacity without runner telemetry."
- Since `workstation-pressure` landed (27 November), no delta or incident reports a stranded i9 window caused by another repository's occupancy. `grep` over `frontier/deltas` and `frontier/incidents` for stranded / idle i9 / wikidata-pq finds only lease strandings (PR integration) and the wikidata-pq downstream bump, neither about runner occupancy.
- The one workstation friction seen today was the opposite kind: the i9 ran `bench-release-preflight` at the old pin 513a321d 13 minutes after the queue re-pin merged (readback delta). That is the runner reading a stale queue, which busy/idle telemetry would not have shown or prevented.
- Today's evidence branch shows five bundles back in about 16 hours (`a6b-zero-rss`, `recalibrate-0520`, `release-preflight`, `plan-schedule`, `crossover`), and `brief` reads the queue as replenished. Repository-local pressure is doing its job.
- The work is gated on Louis under RULES D (it touches his runner and multi-repository state under `~/.local/state/`), so no agent can take it autonomously. As an idea it only adds to the backlog (43 active obligations against a 24-idea target).
**Decision: drop.** Its own stop condition holds on current evidence, and nothing depends on it: no claim links to it, and it has no follow-ons. Nothing is culled. The claim file, its question and stop test stay as they were, and the `workstation-pressure` deltas keep the design notes.
**Reopen when:** an incident or delta shows that a ready, runnable queue entry waited at least one full run duration while the runner was busy on another repository, and that `brief`'s `Physical i9 state: unknown` sent a session the wrong way. Then reopen at idea with that evidence, and ask Louis under RULES D before any runner change.
**Residual (unowned, deliberately not opened as a claim under elevated consolidation pressure):** the integration delta's note that recipe bundles have no common provenance schema (a shared `commit.txt` written by `bench/bundle.sh`). That is a repository-side change, not runner telemetry. A future `workstation-pressure` reader fix that meets the problem should carry it.
**What changed:** `frontier/claims/workstation-runner-telemetry.toml` `status = "dropped"` with the reason inline; this delta.
**Incidents:** none
**Friction:** in a fresh clone, `claim` failed for the missing repo-local Git identity only after three race-looking refusals (already noted in `2026-11-29-consolidate-runt-exempt-window-rows.md`).
**Utility:** 1 | removes one owner-gated, triggerless idea from the backlog, with a concrete reopen condition; moves nothing shipped.
