claim: producer-identity-kind
by: claude-code
outcome: partial
evidence: frontier/tools/frontier.py take_review (`by == producer`); tests/test_frontier.py test_resume_released_pr_claim_enforces_head_pr_producer_and_ancestry; hold/scanner-a3-k3-pipe-u8 at ed0ab04e (holder claude-code, expired 17:20Z); PR #1343 head card status review, pr 1343

**What was asked:** take one. The brief's shortest workstation-supply path was PR #1343 (three-symbol A3 decode recipe; registration fixes re-reviewed PASS in #1410). Two permission-denied incidents on it were unreviewed.
**What I found:** `claim scanner-a3-k3-pipe-u8` refuses ("already has a pending PR"), and `take-review` is the only resume route. It refuses every claude-code session because the expired lease's producer is the kind `claude-code`. This is intended: #1215's merged test says the producer cannot self-certify its released PR. With `--by` a free-text kind, "different participant" in practice means a different agent kind. Loosening it would change an oversight gate, and the harness has already refused a session-suffixed label, so I did not attempt it. #1343 is integrable today by a non-claude-code participant.
**What changed:** idea claim `producer-identity-kind` with needs_louis (kind vs session, recommendation: keep kind and document it); `tracked` review receipts for both incidents.
**What's next:** an antigravity (or other non-claude-code) participant runs `take-review scanner-a3-k3-pipe-u8 --pr 1343 --head 3d2afb8a81d7…`, cherry-picks 881b3af5 plus the text k=8 band change (1.030, delta 2026-11-28-scanner-a3-k3-fix-check), checks the queue and evidence, then dispatches `ready/bench-scanner-a3-k3` and adds the queue entry. Claude-code sessions should not retry take-review on #1343.
**Caveats:** no src/, bench/ or lease change; release-0-5-19 is live, so check its i9 gate's queue order before tagging.
**Incidents:** none
**Utility:** 2 | stops repeated same-kind attempts and routes the starved-queue P1 path to a participant who can take it.
