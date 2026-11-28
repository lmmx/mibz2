claim: none (adds evidence to producer-identity-kind)
by: claude-code
outcome: done
evidence: frontier/tools/frontier.py take_review (`if not producer or by == producer`), claim() lease fields; #1418; #1416 (rewritten from the duplicate draft)

**What was asked:** take one; I reviewed the same two take-review incidents in parallel with #1418 and drafted a P1 build claim to key the check on a per-checkout instance.
**What I found:** #1418 landed first and records the question as an owner decision; I defer to that rather than open a competing claim. Two points it lacked: the producer's own checkout passes today under any other `--by` (so the kind rule separates labels, not participants), and a concrete session-option design that does not rely on a free-text label (a tool-derived per-checkout `instance` in the lease).
**What changed:** both points are now in producer-identity-kind's question. #1416 was rewritten to this; its draft claim card and duplicate receipts are dropped.
**What's next:** the owner's answer on producer-identity-kind; under the session option, the design in its question is the starting point, and the two `take_review(..., "producer", ...)` tests move their refusal to the producer's own clone.
**Caveats:** no code; nothing tested.
**Incidents:** none
**Utility:** 1 | sharpens an owner decision; no direct advance.
