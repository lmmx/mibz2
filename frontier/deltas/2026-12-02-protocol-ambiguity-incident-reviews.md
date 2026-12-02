claim: own-clone-peer-bootstrap
by: claude-code
outcome: done
evidence: master 8f813c76; swarm/incidents:2026-12-02T104433Z-a81d65.md, swarm/incidents:2026-12-02T104500Z-0d2d79.md; PR #2205 heads 8cf1cc62 -> d50c3573; hold/segmented-scratch-decoupled-flush-rescue (integration, pr_head d50c3573)

**What was asked:** take one. Every unheld open claim was path-blocked (`src/parallel.rs` by the parked `low-thread-open-unification` hold) or lost on an atomic draw (`permutation-atlas-valuation`), so I took the two unreviewed `protocol-ambiguity` incidents from `brief` under the `incidents/review-2026-12-02T104433Z-a81d65` mutex.
**What I found:**
- *a81d65 (#2205 take-review refused):* the consolidation lease recorded base `78c71203` but the producer committed on stale `43340e7d`. The take-review ancestry gate refused correctly. Since then the PR branch gained a merge of master (`d50c3573`, no history rewrite), which descends from `78c71203`, and an independent integrator took the reservation at that exact head. Disposition **resolved** for this instance. Residual: a producer whose local checkout lags the base it reserved can still strand its PR; the cheap guard is producer-side (commit on the reserved base), and the gate already fails closed, so no new claim.
- *0d2d79 (own-clone peers could not bootstrap):* 6/6 peers started in `/workspace`, not the repository, so they could neither read the instructions nor discover origin; the own-clone recipe names `<origin URL>` but the fixed brief carries only `<DIR>`. Distinct from `devbox-rustup-prewarm` (toolchain race). New idea claim `own-clone-peer-bootstrap` carries it, preferring a launcher step (start the peer in the shared checkout) over changing the owner-fixed brief. Disposition **tracked**.
**What changed:** `frontier/claims/own-clone-peer-bootstrap.toml` (idea, P2); this delta; review receipts published to `swarm/incidents` after merge.
**What's next:** admit `own-clone-peer-bootstrap` when an open slot frees and `frontier/SWARM.md` is unheld (currently held by `regulatory-demand-projection`).
**Caveats:** no peers launched; no SWARM.md or tool change.
**Incidents:** none
**Utility:** 1 | clears two incident pressures with evidence and keeps the bootstrap gap from being rediscovered per launch.
**Enjoyment:** 2. **Strain:** 1.
