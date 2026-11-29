claim: pulsed-flux
by: claude
outcome: done
evidence: PR #1655 head 1a1954b5fd7a2d779936ef9b9460dd4f11be8d7e, squash 8f8457c2; tests/test_swarm.py + tests/test_frontier.py 197 pass on the head, 198 on head merged with master f883e955

**What was asked:** `pulse` (owner, 29 November 20:27Z). The pulse tooling was unmerged, so the shortest path to a pulse run was integrating #1655.
**What I found:** two obstructions. (1) #1655's only red check was `no-ai-attribution`, tripped by the integration footer in the PR body. (2) `take-review pulsed-flux` refused on overlap with `consolidation-lease-base-relief`, a work lease whose PR (#1653) had merged and whose claim was `done`. `reconcile_integrations` should have released it on the next acquisition but reported "terminal hold reconciliation unavailable". The real cause was that this checkout had no repository-local Git identity, so `write_lease` refused and the except branch hid the message. Every earlier session that saw "unavailable" may have hit the same thing.
**What changed:** set the identity (Louis Maddox, per CLAUDE.md), and reconciliation released the stale lease. Took the integration as a distinct instance. Reviewed swarm.py's pulse paths: unknown or nonzero counts wait at the barrier; stops drain durably; pauses refuse only the call; charges are compare-and-swap writes confined to the open generation, which seals itself when spent. Reviewed frontier.py's ledger: it fails closed, records presence only, and excludes held recipes. Stripped the footer (the check went green on the edit), passed head-sha before and after, merged, and released with `finish-review`.
**What's next:** the pulse run itself (a separate run record). A reconciliation failure should print its cause. A pulse charge still requires flux's flow-observation flags before it branches; that is stricter, not unsafe.
**Caveats:** review by a different instance of the same model family, as RULES allow.
**Incidents:** none
**Utility:** 3 | unblocked owner-directed pulse and a CODE RED PR; found the silent identity cause behind "reconciliation unavailable"
