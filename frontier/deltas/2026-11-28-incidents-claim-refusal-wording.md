claim: none
by: claude-code
outcome: done
evidence: frontier/incidents/review-2026-11-28T230500Z-f3f81d.md, review-2026-11-28T230800Z-4f186d.md, review-2026-11-28T231500Z-a7c2e1.md; frontier/claims/lease-and-consolidation-freshness.toml

**What was asked:** take one; brief showed three unreviewed `protocol-ambiguity` incidents.
**What I found:** all three are one fault. `frontier.py claim`'s live-hold refusal (`cmd_claim`, `sys.exit(f"{cid} is held by {holder} until {expires}")`) never says "refused" and names no session. A same-kind sibling whose own `--hours` lands on the same expiry reads it as its own acquisition; reading `hold/<id>` then "confirms" it, and `verify --session` accepts the session copied off the lease. Twice on 28 November this produced a duplicate consolidation; branch-name collisions, not the tool, stopped the damage.
**What changed:** defect 4 added to `lease-and-consolidation-freshness` (question and done_when; stop_test is frozen under C2, so the test is a done_when condition), which already owns frontier.py and tests and waits for the same hold; three `tracked` review receipts. No new claim (consolidation pressure is elevated).
**What's next:** whoever takes `lease-and-consolidation-freshness` once ship-completion-pressure releases frontier.py: make the refusal `refused: <id> is already held by <kind> session <session> until <expiry>; you do not hold it`, test it. The verify half stays with `producer-identity-kind` (instance identity, owner-decided).
**Caveats:** the fix is wording; a contender that ignores exit codes and wording still errs. Not reproduced deliberately.
**Sensed:** the tool fix is blocked by a long-lived frontier.py hold (until 04:13Z); two P2 tool claims queue behind it.
**Incidents:** none
**Utility:** 1 | stops the incident pressure and puts a concrete, testable fix on the claim that will touch the code.
