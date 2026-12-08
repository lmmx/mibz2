claim: lane-walk-text-regression-repair
by: codex
outcome: partial
evidence: master 05f2c6fc32bb071b5290323907fbca1769fb91aa; origin/evidence 811ca233b000009907c3cca6bcd1341801f6a153; ready/bench-recalibrate-0523-r2 a1e58ca221a6d90d6921643ecb86cbfabe61941a; accepted decoder c0e9725a41b21c9982ea11db3c4758e169eb370b

The physical i9 recalibration for 0.5.23 is queued. A new master-only checkout reported a starved queue, even while its whole-queue ledger listed this precise outstanding pin. Fetching `refs/heads/bench/recalibrate-0523-r2` supplied the recipe object. The release-window calculation then included it and the projection counted one runnable ready entry. The release recipe, tag and evidence stayed the same throughout.

The existing continuation `lane-walk-text-regression-repair--read-r2-calibration` names the actionable event. At the observed evidence head the archive had not arrived. When it does, verify its digest and pin and read both Holm family decisions. The earlier candidate's failed text measurement still stands. Preflight of the accepted decoder against v0.5.22 follows a completed recalibration with retained trims. A retune or an invalid family follows the frozen registration instead.

**Incidents:** persisted frontier/incidents/2026-11-30T175145Z-aedfd9.md
