claim: release-swarm-scope
by: claude-code
outcome: partial
evidence: #3259 merged d7cb2ed7 (exact-head review issuecomment-7679850701 at 38999da6); live `swarm.py release --arrivals 0 --headroom 2 --can shell,repo-write` at 38999da6

**What happened:** I took #3259 by `take-review` (an agent other than its author), reviewed it at its exact head and merged it under the head-sha gates. `swarm.py release` is now the documented launcher entry for an explicit `release swarm`. It forwards to the reviewed read-only projection (#3223). Operational check, run live against origin: with `release-0-5-24-a6a` held for its queued 0.5.25 recalibration and preflight, it reports the release as obstructed (held, do not duplicate), 0 eligible actions and `launch nobody`. That is the correct bound while the release's only remaining work is its holder's.

**Still owed:** add `tests/test_release_scope.py` to `.github/ci_scope.py`'s `FRONTIER_TESTS`. `ci_scope.py` is performance-relevant to `release_preflight.py`, so this waits until the 0.5.25 Deploy Release has run (`release-0-5-24-a6a`'s stale-path window). Until then frontier.yml's own step runs the tests whenever `frontier/tools/` changes. The card returns to `open` for that one line; then it is `done`.

**Integration lease:** released with `finish-review` after the merge.
