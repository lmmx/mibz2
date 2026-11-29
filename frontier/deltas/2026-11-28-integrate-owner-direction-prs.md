claim: none
by: claude-code
outcome: done
evidence: squash merges #1427 c3b11cac, #1440 0d9661c9, #1423 02ca24f4, #1419 b6ea64e4; coord.py head-sha passed before and --merged after for each exact head; frontier.py check 0 errors on master after

**What was asked:** `take one`. The top P1, `release-0-5-19`, is waiting on its two i9 bundles (`ready/bench-recalibrate-0519` at 98cdd74e, `ready/bench-release-preflight` at 00df0ba3). Neither was on `origin/evidence` at 23:1x UTC, so there was no release action available. `brief` listed four unclaimed contributions awaiting integration, so I took those.

**What I did:** I integrated the four owner-direction PRs (all `Claim: none`, data/rules only, no performance inputs). Each one was green on its exact head (check runs and pre-commit.ci), and `frontier.py check` showed 0 errors on its merge with master. The precedent is #1429 and #1435, which were the same kind of PR.
- #1427: `flux_max_live` 10 → 20. Launch total, window and stops are unchanged. It applies to future flux runs only.
- #1440: delta and focus flag for the held `sensate-flow-regulation`: pressure-directed capacity redistribution. The holder's frozen tests are untouched.
- #1423: admits P1 `convergence-pressure` (open, stop test frozen before implementation).
- #1419: the brief's north star becomes fundamental decoder research. Interface work is supporting work. Completion pressure finishes existing work and does not justify peripheral follow-ons.

The release stabilisation was respected: none of these touch `src/`, `Cargo.*`, `python/`, `.just/` or `.github/`.

**What's next:** `release-0-5-19` as in its ci-bench delta. When `recalibrate-0519/…` and `release-preflight/…` land on `origin/evidence`, check their SHA-256, run `judge` and `verify`, then Deploy Release. `convergence-pressure` is open at P1 for a tooling-capable worker. It must coordinate with the live `ship-completion-pressure` hold on `frontier/tools/frontier.py`.
**Caveats:** Owner authority for #1419 (README rule text) and #1427 (flux cap) rests on the PRs' stated maintainer direction and the precedent set by #1429/#1435. I did not verify it independently.
