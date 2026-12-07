claim: flux-equivalent-peer-custody
by: claude-code
outcome: done
evidence: origin/master fe4bf99b66; frontier/deltas/2026-12-07-pulse-durable-terminal-receipts-event-lever.md (same read-only probe)

**What was asked:** `take one`; consolidation candidate `flux-equivalent-peer-custody` (deferred on the same lever as pulse-durable-terminal-receipts; 3 reports of utility <= 1; premise changed).
**What I found:** The shared lever now exists on Claude Code cloud sessions: an archived-readable, origin-tagged transcript answers requirement (1), continued terminality across reconnect, by audit. That runtime already has native create/list/archive and qualified flux, so it never needed the equivalent path. Requirement (2), reusable capacity measured independently of receipts, was not observed anywhere, and the harnesses this card targets expose neither (1) nor (2).
**Decision:** Retain at P1/idea, narrowed in the question only; equivalent flux stays refused. Utility of further re-retention is low, so the reopen condition is now concrete: a no-archive harness exposing a comparable event log plus a capacity observation.
**What changed:** One dated paragraph appended to the card's question; this delta.
**Addresses:** 2026-12-06-pulse-durable-terminal-receipts.md
**Incidents:** none
**Utility:** 1 | Records that the appeared lever does not reach the harnesses this card is for, which prevents a mistaken qualification.
**Retain obligations:** 37a6a101c9f4 | Lever appeared only on a native-archive runtime; requirement (2) unobserved.
