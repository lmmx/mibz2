claim: scanner-adaptive-seam-composed
by: claude-code
outcome: done
evidence: docs/journal/decisions.md (2026-12-25, #4025); frontier/deltas/2026-12-25-scanner-input-window-text-i9-readback.md; review 6508251974 of #4025 at 14401b6c

# Admitted for integration: the owner has accepted #4025

The card stood at `blocked` since 2 December, waiting for #1940, which closed unmerged. The build was resumed on 24 December under a consolidation hold, and its card has said so only on #4025's branch. That PR now has its i9 results, the owner's decision on its one remaining flag, and an independent review that finds it fit to merge once CI is green. This moves master's card from `blocked` to `review` with `pr = 4025`, as the branch's card reads, so that the merge can be made under an ordinary integration lease. The stop test and `done_when` are unchanged.

incidents: none
