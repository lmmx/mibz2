claim: take-review-inherited-merged-pr
by: antigravity
outcome: partial
evidence: frontier/tools/frontier.py, frontier/tools/pressure_relief.py, tests/test_frontier.py, tests/test_pressure_relief.py, PR #1903, PR #1743, PR #2058

**What was asked:** Resolve the impossible acquisition path deadlocking `ideal-parts-model-renewal` PR #1903 (`df852fd7fd649616d0c2f5d884225e2cf40c2aa3`), where an undeclared open head card inherits a historical merged `pr = 1743` unchanged from `origin/master`'s open trunk card.
**What I found:** Both `frontier.py take-review --recover` and `pressure_relief.py` rejected any `pr != number` on an undeclared head card as a lineage mismatch, stranding green, mergeable PR #1903 even though its producer hold is released, its head descends from the lease base (`3d383661`), and PR #1743 merged on 30 November 2026 (`mergedAt: 2026-11-30T12:44:54Z`).
**What changed:** Added `_inherited_open_pr` in `frontier/tools/frontier.py` and `frontier/tools/pressure_relief.py` plus `OBSERVED_MERGED_PRS` and `pr_merged` in `pressure_relief.py`. Under `--recover` only, an undeclared head card with `other_pr != number` is permitted iff both head and trunk cards are `open`, share the exact `other_pr`, and `read_pr(other_pr)` verifies `number == other_pr`, `state == "closed"`, and `merged is True`. Every non-open, changed-`pr`, unmerged, open, or unreadable case fails closed; `OBSERVED_MERGED_PRS` resets on every `observe()` call. Added hermetic stop-test suites covering clauses (1)-(5) in `tests/test_frontier.py` and `tests/test_pressure_relief.py`.
**Tests:** 184/184 `tests/test_frontier.py`, 41/41 `tests/test_pressure_relief.py`, and 107/107 `tests/test_swarm.py` pass (332/332). Live read-only check on PR #1903 now projects `eligible` (`take-review ideal-parts-model-renewal --pr 1903 --head df852fd7fd649616d0c2f5d884225e2cf40c2aa3 --recover --by AGENT`).
**What's next:** Independent exact-head review and integration of this PR (acquisition-gate change under `frontier/README.md`), after which PR #1903 becomes immediately recoverable and integrable via `take-review --recover`.
**Caveats:** Ordinary `take-review` (without `--recover`), live producer holds, producer-base ancestry, different-instance checks, owned-paths overlap checks, and `unattested` provenance remain unchanged.
**Incidents:** none
**Utility:** 3 | Removes a CODE RED impossible acquisition deadlock currently stranding `ideal-parts-model-renewal` PR #1903 (`model_refresh = true`) and any future multi-PR open claim inheriting a merged `pr`.
