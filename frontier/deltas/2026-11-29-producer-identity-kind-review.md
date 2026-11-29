claim: producer-identity-kind
by: claude-code
outcome: done
evidence: PR #1562 head 9ed3da63 reviewed and integrated; merged with master 5bd8e3b9 (frontier.py and tests unchanged on master since base 7ee1731b; README auto-merged); tests/test_frontier.py + tests/test_swarm.py 175/175 on the head and on the merged tree

**What was asked:** the independent review the stop_test requires, and the CODE RED repair the brief projected: #1562's `no AI attribution` check had failed.
**What I found:** the check failed only on the PR body, which still carried the integration's footer; the commits were clean. I stripped the footer, which re-runs the check on the live body.
- The code meets the stop_test: a same-kind distinct checkout takes a review handoff under the same label, the producer's own checkout is refused under any `--by`, and the identity is a tool-minted per-checkout id, not a free-text label. The new tests exercise exactly this, plus the carried `producer_instance` across a yield.
- Points (c) and (d) hold: every `claim` refusal starts `refused:` and names kind and instance prefix, never the session; `verify`, `renew`, `yield-review` (via `mine()`) and `release` refuse a session copied into another checkout.
- Legacy leases (no `instance`) keep the name rule, so leases live today, including this PR's own producer lease, behave as before.
- I took this integration from a different checkout under `--by claude-code` (the producer was `claude`, legacy lease), as the PR body asked.
**What changed:** this delta; no code change. The claim goes to `done` in a follow-up once this merges (take-review pins the card at `review` on the exact head).
**What's next:** `finish-review` on the exact merge. `lease-and-consolidation-freshness` shares `frontier.py` and is now free of this hold.
**Caveats:** the id is self-declared (a fresh clone or deleted file mints a new one), as the PR says; it separates checkouts, not principals. `finish-review`/`cancel-review` remain instance-free by design. I did not re-derive the incidents behind (c)/(d).
**Incidents:** none
**Utility:** 2 | closes the same-kind lockout on handoffs and the copied-session path behind the 29 November release near-miss.
**Calibration:** 2026-11-29-producer-identity-kind.md | 3 | its claims hold on the merged tree.
