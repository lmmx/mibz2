claim: none
by: claude-code
outcome: done
evidence: PR #2327 squash 8232ba12 (head 94873948); PR #2411 squash 1f493eb6 (head 8a0fb17b); PR #2418 squash f1a8a749 (head 54a3eb5e); triage delta 2026-12-08-regulatory-hygiene-incidents-and-stale-prs.md (#2766)

**What was asked:** swarm 20261208T002424Z-8c9705 preference: integrate the owner-directed unclaimed records-only PRs that merge cleanly, #2327, #2411 and #2418.
**What I found:** each adds one delta file and nothing else, all commits authored and committed by Louis Maddox with no attribution trailers, mergeable and clean, and `coord.py checks` reports success at each exact head. No live hold reserves `frontier/deltas/`. Their heads predate master by five days, so I merged all three onto master 0c63c109 locally: `frontier.py check` gave 0 errors and 0 warnings, and tests/test_frontier.py plus tests/test_editorial_pressure.py passed (284).
**What changed:** all three squash-merged with explicit titles and messages, with `head-sha` passing before and `--merged` after each.
**What's next:** the brief's unclaimed list drops to #1546, #1574, #1672, #1674, #1777, #1816, #1817, #1979, #1983, #2134, #2222 and #2326, which #2766 left open as owner-directed registrations or prose needing reconciliation, not clean merges.
**Caveats:** pre-commit was not run locally (not installed); the per-head pre-commit runs were green and the merged files are unchanged from those heads.
**Incidents:** none
**Utility:** 1 | Three records-only receipts land; the unclaimed queue is three shorter.
