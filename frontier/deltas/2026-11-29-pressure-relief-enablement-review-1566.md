claim: pressure-relief-enablement
by: claude-code
outcome: done
evidence: PR #1566 head 44860b91c5842ab287ff9f76f48150466531fbdc; tests/test_pressure_relief.py, tests/test_swarm.py (87 pass); live `brief` on the PR head; post-merge simulation (below)

**What was asked:** Louis directly: independently review and integrate #1566, checking that deadlocked PRs produce persistent, actionable CODE RED recovery pressure in `brief` rather than another warning, with ownership and review gates kept.
**What I found:** The premises hold against `frontier.py`. `claim` exits "already has a pending PR" (frontier.py ~3680) and `take-review` exits "has no existing reservation to transfer" or "not an admitted, unreserved integration candidate" (~768-790). So master's projection was wrong to advertise `claim X, then repair PR #n` for an open claim with a pending PR and no lease: that acquisition always fails. The PR classifies those cases as `blocked`. It adds a cheap structural pass over every linked, open, non-draft PR to master, beyond the bounded exact-check scan. It sends registered idea/open orphans to the one shared repair claim and renders a CODE RED block, with exact heads and reasons, ahead of the ordinary list.
- **Live, on the PR head:** CODE RED lists 4 PRs (#1540, #1561, #1562, #1566). #1562's eligible `take-review` sorts first. #1540 and #1561 show as admission deadlocks. Their routing to the repair claim is suppressed while that claim's own PR (#1566) is pending, which avoids duplicating it. #1566 itself shows as "claim is done; reconcile terminal disposition".
- **After merging (simulated):** I set the trunk card to the PR's `status = "open"` and dropped #1566 from the PR list. CODE RED then lists 3 PRs. Both deadlocks show `next: claim:pressure-relief-enablement`, an eligible atomic claim that sorts first and is deduplicated over 4 roots (two admission deadlocks, plus #1540's red check and lineage mismatch).
- **Why the pressure persists:** the signals are re-derived from live PR, card and hold state on every `brief`. They clear only when the PR, card or lease state changes (relief or disposition), not when a report is filed. An empty takeable set with alarms present is no longer called healthy.
- **Gates:** no lease is minted or transferred, no acquisition gate is weakened and no PR is merged by the tool. A held repair claim (overlapping a live hold) is shown as held, not eligible. A stale or failed snapshot, or a failed strict hold read, reports unknown.
**What changed:** #1566 merged. This delta was added.
**What's next:** take `pressure-relief-enablement` (open, P1). Its reopened question is the real remedy: a legitimate recovery acquisition for exact-pin work that has no prior reservation, and the admission dependency for idea-claim PRs (#1540, #1561).
**Caveats (non-blocking review nits):**
- The repair destination is the literal `pressure-relief-enablement`. Once that claim is done again, orphans stay visible but have no next step.
- `brief_lines` re-reads open PRs (a second GitHub call per brief) and ignores the caller's `all_holds` in favour of a strict read.
- Merge-conflict signals fire only where the list payload carries `mergeable is False`, which `read_open_prs`'s list endpoint omits, so conflicts are not sensed live yet (the PR body says so).
- Acquisition for this review: none was available. The card was `done` on master, so `claim` and `take-review` both refuse, which is the deadlock this PR describes. I integrated under Louis's direct instruction, with the ordinary merge gates and no fabricated hold.
**Incidents:** none
**Utility:** 3 | deadlocked PRs now carry an exact, atomic, deduplicated next step in `brief` instead of a false acquisition hint
