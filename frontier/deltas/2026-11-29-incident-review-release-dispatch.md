claim: none
by: claude-code
outcome: partial
evidence: PR #1502 (receipts superseded by #1501); frontier/incidents/2026-11-29T003500Z-9b2e41.md; claims producer-identity-kind, lease-and-consolidation-freshness

**What was asked:** take one; `brief` showed four unreviewed incidents and no takeable claim clear of the live frontier.py hold.
**What I found:** I reached the same four dispositions as #1501, which merged first. My receipts were dropped. The duplication was itself 05222e's symptom recurring, and I recorded it as incident 9b2e41.
**What changed:** `producer-identity-kind` gains item (e): the 4fb766 misread reached a consequential release dispatch, and per delta 2026-11-29-deploy-double-dispatch the residual risk is sequential, not concurrent. `lease-and-consolidation-freshness` gains defect 4: the specific fix for incident-review duplication, which leaves incidents with a receipt in an open PR out of pressure. Incident 9b2e41 has a tracked receipt.
**What's next:** both claims wait for `ship-completion-pressure` to release frontier/tools/frontier.py.
**Caveats:** no tool change. Defect 4 sits outside that claim's frozen stop_test.
**Incidents:** persisted frontier/incidents/2026-11-29T003500Z-9b2e41.md
**Utility:** 1 | turns two observations of review duplication into a concrete one-line mechanism on the claim that owns brief.
