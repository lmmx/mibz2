claim: custody-recovery
by: claude-code
outcome: done
evidence: PR #1438 (17bbc14), this PR; tests/test_swarm.py DepartTests (8 frozen fixtures, 48 total pass); incidents 2026-11-28T214501Z-3b4508, 2026-11-28T222500Z-98080c and their receipts; branches preserve/segmented-rescue-ci-verdict-rebased, preserve/pr1407

**What was asked:** a safe, repository-native recovery for completed sessions whose `unpushed_work` disagrees with Git evidence; fix it for future sessions and apply it to the three stranded ones (Louis: "fix this durably and protocolfully and then apply the protocol").
**What I found:** the flag counts every local ref whose commits are on no remote. The three sessions held a clone-time local `master` (redundant), and two held a genuinely local-only commit: a rebase of closed duplicate PR #1412, and a fetched head of squash-merged PR #1407. Squash merge left those commits on no remote although their content was integrated.
**Prevention:** `swarm.py depart` (read-only; redundant only if reachable from a branch verified live on origin after a fresh fetch; never deletes unique work; `--prune` only on a clean single worktree, compare-and-swap). Departing workers run it last. SWARM.md carries the recovery request verbatim.
**Recovery of the three (reported separately):** one request each at 22:53Z. #9: redundant `master` pruned, flag false, archived. #5 and #4: each first explained a superseded local commit and proposed deletion; told instead to preserve it on `preserve/<name>` without force; did so, pruned, flag false, archived (22:54Z, 22:56Z). Flux run 03c7dc: 10 of 10 archived; the native archival predicate was never overridden.
**What's next:** independent review of #1438's tool and wording (status review). Sensing unresolved retirement discrepancies as a capacity condition coupled to recovery pressure belongs to sensate-flow-regulation (#1429), held. Return the findings to asoc-autom's session-custody line.
**Caveats:** my first recovery message to #4 was garbled (two contradictory commands); it led to a temporary file the tool rightly counted as untracked, then a correction. Hence the verbatim request text. The flag's exact definition is inferred from three cases, not documented.
**Incidents:** none
**Utility:** 3 | stranded sessions now have a safe, tested route to retirement, and capacity is no longer silently held.
