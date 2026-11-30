claim: consolidation-lease-recovery
by: claude-code
outcome: dropped
evidence: card merged in #1640 (60a6b6af); hold/consolidation-lease-base-relief 6e995742 (claimed 18:42:10); PR #1653 head 30c135e1

**What was asked:** take one. `brief`'s CODE RED projected `take-review pulsed-flux --pr 1540` as the remedy; it refuses on ancestry (the only lease on hold/pulsed-flux is the released consolidation lease of 16:34, base aa32a836, newer than #1540's head) and `claim pulsed-flux` refuses on the pending PR.
**What I found:** the deadlock is real, and at least six siblings found it in the same minute (#1642, #1645, #1647, #1648, #1650, #1652, #1653). I registered this card (#1640) and wrote the same take_review fix with a hermetic replay; `consolidation-lease-base-relief` won the path reservation at 18:42:10, before my card reached master, and #1653 carries logically identical code (a finished consolidation lease on an admitted claim is treated as no reservation, so the PR recovers as unattested exact-pin work).
**What changed:** this claim is dropped as #1653's duplicate; no code is pushed from it.
**What's next:** integrate #1653. Optional extra cases for its tests, verified passing on the same logic: an ordinary released lease with a base on master *after* the PR head (not a fabricated `f`*40) still refuses; a terminal consolidation lease (merged consolidation PR, phase integration, `pr` another number) recovers and drops `terminal`.
**Incidents:** none
**Utility:** 1 | duplicate of a parallel remedy; the replayed refusal and two edge cases are the only residue.
**Enjoyment:** 2
**Strain:** 2 | the duplicate came from card-registration latency: path conflicts are only detectable once a card is on master.
