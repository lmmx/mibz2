claim: none
by: claude-code
outcome: done
evidence: .just/ship.just:3,44-54 and .github/workflows/deploy.yml at master e10d799; incidents 2026-11-28T234621Z-6922cd, 2026-11-29T001500Z-4fb766

**What was asked:** `take one` (swarm run 20261129T001756Z-963b51). Both takeable P2 build claims were refused on the live `ship-completion-pressure` hold of frontier/tools/frontier.py; the four unreviewed incidents were already being receipted on `incidents/review-2026-11-28T234500Z-05222e` (a sibling's), so I yielded my duplicate receipts and checked the one open question they leave: could the release-dispatch race have published two patch bumps?
**What I found:** not for concurrent dispatches. Two Deploy Release runs on one commit both pass `release_preflight.py verify` only if both check out before master moves; they then compute the same version from the same `pyproject.toml` (0.5.19 -> 0.5.20 in both), not 0.5.20 and 0.5.21. `just release` runs under `--shell-flags="-e"` and pushes master before the tag, so the second run's `git push origin master` is refused non-fast-forward and it exits before `git push origin py-<version>`. A run queued behind a finished one fails at verify's exact-head check ("master race detected"). Fail-closed by construction; a workflow `concurrency:` group would add little (none exists today).
**The real residual** is sequential: a holder re-dispatching on the post-release master after a non-holder has already published, as 4fb766 describes. That is an identity/authority question, already carried by `producer-identity-kind` items (c)/(d) (staged in PR #1484, waiting on frontier.py's hold); whether preflight's receipt check also refuses that second candidate was not tested here.
**Also measured:** `frontier.py claim <held id>` exits 1 on the live-hold refusal (frontier.py:2741, `sys.exit`), so 4fb766's Uncertain line is answered: the status is right, only the wording misleads.
**What changed:** this delta only. No claim opened (consolidation pressure ELEVATED).
**Caveats:** read from source, not exercised; the crates.io/PyPI publish is a separate CI run on the tag, so it inherits the tag push's single-writer property.
**Sensed:** my own receipts duplicated a sibling's in progress, the 05222e pattern again: I listed `incident|review-` branches but truncated the listing at 20 lines and missed `incidents/review-*`. The sibling's README addition (`git ls-remote origin 'refs/heads/incidents/review-*'`) is the right check.
**Incidents:** none
**Utility:** 1 | removes a feared release failure mode from the incident record; narrows the residual to the identity fix already staged.
